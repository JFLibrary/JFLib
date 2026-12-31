//! android_pad -- Android's game pads as the standard layout (pad.rs has the part every platform shares)
//!
//!   AndroidPad::new(axes, standard)   a pad by the axes it has (1 << APAD_*); standard: it has the buttons A, B, ..
//!                                     (else a joystick with numbered buttons: as they come, mapped false)
//!   AndroidPad::key(code, down) -> bool   a KeyEvent of the pad; false: no button of the layout, the system's
//!   AndroidPad::axes(&values)         a joystick MotionEvent: getAxisValue of every APAD_* axis
//!   AndroidPad::rest()                nothing held (the app lost the focus)
//!   AndroidPad::state() -> PadState
//!
//! Android's key layout files name the buttons by their places as the layout does (BUTTON_A is the bottom
//! one on Sony's and Nintendo's pads too), and give a pad they know the axes the documentation asks for:
//! the right stick Z / RZ, the triggers LTRIGGER / RTRIGGER (some pads BRAKE / GAS).  A pad that only the
//! general file (Generic.kl) knows keeps the kernel's names: with RX / RY that is the right stick, and
//! Z / RZ are the triggers, -1 at rest.  A pad without analog triggers has L2 / R2 as buttons.
//!
//! The Android side (android/GalleryPads.java, below `mod host`) watches the devices while the app wants
//! pads (pad_watch) and hands over what belongs to them; Android gives input to the window with the focus
//! only, so no other app's pad is ever seen.

use crate::{PAD_A, PAD_AXES, PAD_B, PAD_BACK, PAD_BUTTONS, PAD_DOWN, PAD_HOME, PAD_LB, PAD_LEFT, PAD_LS, PAD_LT, PAD_LX, PAD_RB, PAD_RIGHT, PAD_RS,
            PAD_RT, PAD_RX, PAD_START, PAD_TRIGGER_PRESS, PAD_UP, PAD_X, PAD_Y, PadState};

/// the axes GalleryPads.java reads, in its order (MotionEvent.AXIS_X ..)
pub const APAD_X: usize = 0;
pub const APAD_Y: usize = 1;
pub const APAD_Z: usize = 2;
pub const APAD_RZ: usize = 3;
pub const APAD_RX: usize = 4;
pub const APAD_RY: usize = 5;
pub const APAD_HAT_X: usize = 6;
pub const APAD_HAT_Y: usize = 7;
pub const APAD_LTRIGGER: usize = 8;
pub const APAD_RTRIGGER: usize = 9;
pub const APAD_BRAKE: usize = 10;
pub const APAD_GAS: usize = 11;
/// how many
pub const APAD_AXES: usize = 12;

/// KeyEvent.KEYCODE_* and the layout's button
const KEYS: [(u32, usize); 17] = [
    (96, PAD_A),
    (97, PAD_B),
    (99, PAD_X),
    (100, PAD_Y),
    (102, PAD_LB),
    (103, PAD_RB),
    (104, PAD_LT),
    (105, PAD_RT),
    (106, PAD_LS),
    (107, PAD_RS),
    (108, PAD_START),
    (109, PAD_BACK),
    (110, PAD_HOME),
    (19, PAD_UP),
    (20, PAD_DOWN),
    (21, PAD_LEFT),
    (22, PAD_RIGHT),
];
/// KEYCODE_BUTTON_1 .. BUTTON_16
const NUMBERED: core::ops::RangeInclusive<u32> = 188..=203;

/// where the triggers' values come from
#[derive(Clone, Copy, Debug, PartialEq)]
enum Triggers {
    /// two axes from 0 to 1
    Axes(usize, usize),
    /// two axes from -1 (at rest) to 1
    Centred(usize, usize),
    /// the buttons L2 and R2 alone
    Keys,
}

/// one pad: how its axes map, what it holds
#[derive(Clone, Debug)]
pub struct AndroidPad {
    standard: bool,
    right: Option<(usize, usize)>,
    triggers: Triggers,
    /// the buttons its keys hold (bit PAD_*), the directional pad as an axis
    keys: u32,
    hat: u32,
    trigger: [f32; 2],
    sticks: [f32; PAD_AXES],
}

impl AndroidPad {
    pub fn new(axes: u32, standard: bool) -> AndroidPad {
        let has = |a: usize, b: usize| axes >> a & 1 != 0 && axes >> b & 1 != 0;
        let (z, r) = (has(APAD_Z, APAD_RZ), has(APAD_RX, APAD_RY));
        let own = if has(APAD_LTRIGGER, APAD_RTRIGGER) {
            Some(Triggers::Axes(APAD_LTRIGGER, APAD_RTRIGGER))
        } else if has(APAD_BRAKE, APAD_GAS) {
            Some(Triggers::Axes(APAD_BRAKE, APAD_GAS))
        } else {
            None
        };
        let (right, triggers) = match own {
            Some(t) => (if z { Some((APAD_Z, APAD_RZ)) } else if r { Some((APAD_RX, APAD_RY)) } else { None }, t),
            None if r => (Some((APAD_RX, APAD_RY)), if z { Triggers::Centred(APAD_Z, APAD_RZ) } else { Triggers::Keys }),
            None => (if z { Some((APAD_Z, APAD_RZ)) } else { None }, Triggers::Keys),
        };
        AndroidPad { standard, right, triggers, keys: 0, hat: 0, trigger: [0.0; 2], sticks: [0.0; PAD_AXES] }
    }

    /// another set of axes (the system read the device anew): what is held stays
    pub fn remap(&mut self, axes: u32, standard: bool) {
        let n = AndroidPad::new(axes, standard);
        *self = AndroidPad { keys: self.keys, hat: self.hat, trigger: self.trigger, sticks: self.sticks, ..n };
    }

    /// a key of the pad goes down or up -> it is a button of the layout
    pub fn key(&mut self, code: u32, down: bool) -> bool {
        let b = match KEYS.iter().find(|k| k.0 == code) {
            Some(&(_, b)) => b,
            // (a joystick's buttons as they are numbered, as the browser does)
            None if !self.standard && NUMBERED.contains(&code) => (code - NUMBERED.start()) as usize,
            None => return false,
        };
        if down {
            self.keys |= 1 << b;
        } else {
            self.keys &= !(1 << b);
        }
        true
    }

    /// the axes' values now
    pub fn axes(&mut self, v: &[f32; APAD_AXES]) {
        let num = |a: usize| if v[a].is_finite() { v[a] } else { 0.0 };
        (self.sticks[PAD_LX], self.sticks[PAD_LX + 1]) = (num(APAD_X), num(APAD_Y));
        if let Some((x, y)) = self.right {
            (self.sticks[PAD_RX], self.sticks[PAD_RX + 1]) = (num(x), num(y));
        }
        self.trigger = match self.triggers {
            Triggers::Axes(l, r) => [num(l), num(r)],
            Triggers::Centred(l, r) => [(num(l) + 1.0) / 2.0, (num(r) + 1.0) / 2.0],
            Triggers::Keys => [0.0; 2],
        };
        self.hat = 0;
        for (v, less, more) in [(num(APAD_HAT_X), PAD_LEFT, PAD_RIGHT), (num(APAD_HAT_Y), PAD_UP, PAD_DOWN)] {
            if v < -0.5 {
                self.hat |= 1 << less;
            } else if v > 0.5 {
                self.hat |= 1 << more;
            }
        }
    }

    /// nothing held, the sticks in the middle
    pub fn rest(&mut self) {
        (self.keys, self.hat, self.trigger, self.sticks) = (0, 0, [0.0; 2], [0.0; PAD_AXES]);
    }

    pub fn state(&self) -> PadState {
        let mut st = PadState { axes: self.sticks, pressed: self.keys | self.hat, ..PadState::NEUTRAL };
        for b in 0..PAD_BUTTONS {
            if st.pressed & 1 << b != 0 {
                st.buttons[b] = 1.0;
            }
        }
        if self.triggers != Triggers::Keys {
            // (many pads send L2 / R2 beside the axis: the axis has the value)
            for (b, v) in [(PAD_LT, self.trigger[0]), (PAD_RT, self.trigger[1])] {
                st.buttons[b] = v.clamp(0.0, 1.0);
                if v > PAD_TRIGGER_PRESS {
                    st.pressed |= 1 << b;
                } else {
                    st.pressed &= !(1 << b);
                }
            }
        }
        st
    }
}

/// the pads GalleryPads.java tells of, a slot each
#[cfg(target_os = "android")]
pub(crate) mod host {
    use alloc::string::String;

    use rt::sync::SpinLock;

    use super::{APAD_AXES, AndroidPad};
    use crate::{PAD_MAX, pad_connect, pad_disconnect, pad_style, pad_update};

    const NONE: Option<(i32, AndroidPad)> = None;
    /// Android's device id and the pad of each slot
    static SLOTS: SpinLock<[Option<(i32, AndroidPad)>; PAD_MAX]> = SpinLock::new([NONE; PAD_MAX]);

    /// pad_watch: the host tells of the pads there now and of those that come and go, or stops
    pub(crate) fn watch(on: bool) -> bool {
        let ok = crate::web::android_pad_watch(on);
        if !on {
            *SLOTS.lock() = [NONE; PAD_MAX];
        }
        ok || !on
    }

    /// f of the pad with this id, its new state to the app -> what f says
    fn with(id: i32, f: impl FnOnce(&mut AndroidPad) -> bool) -> bool {
        let mut s = SLOTS.lock();
        let Some((i, pad)) = s.iter_mut().enumerate().find_map(|(i, p)| p.as_mut().filter(|p| p.0 == id).map(|p| (i, &mut p.1))) else { return false };
        let r = f(pad);
        let st = pad.state();
        drop(s);
        pad_update(i, &st);
        r
    }

    /// (Android) a pad is there (flags 1; 2: it has the buttons A, B, ..) or went (0): the device's id, its
    /// USB vendor, the axes it has (1 << APAD_*), its name (UTF-8)
    ///
    /// # Safety
    /// name points to len bytes
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn jfgui_pad_device(id: i32, vendor: u32, axes: u32, flags: u32, name: *const u8, len: usize) {
        let mut s = SLOTS.lock();
        let known = s.iter().position(|p| p.as_ref().is_some_and(|p| p.0 == id));
        if flags & 1 == 0 {
            if let Some(i) = known {
                s[i] = None;
                drop(s);
                pad_disconnect(i);
            }
            return;
        }
        let standard = flags & 2 != 0;
        if let Some(i) = known {
            if let Some(p) = &mut s[i] {
                p.1.remap(axes, standard);
            }
            return;
        }
        let Some(i) = s.iter().position(Option::is_none) else { return };
        s[i] = Some((id, AndroidPad::new(axes, standard)));
        drop(s);
        // SAFETY: the caller's promise; null with no bytes for no name.
        let name = if name.is_null() { &[][..] } else { unsafe { core::slice::from_raw_parts(name, len.min(400)) } };
        let name: String = String::from_utf8_lossy(name).chars().take(200).collect();
        pad_connect(i, &name, pad_style(vendor as u16, &name), standard);
    }

    /// (Android) a key of pad id -> 1: a button of the layout
    #[unsafe(no_mangle)]
    pub extern "C" fn jfgui_pad_key(id: i32, code: u32, down: u32) -> u32 {
        with(id, |p| p.key(code, down != 0)) as u32
    }

    /// (Android) the axes of pad id
    ///
    /// # Safety
    /// v points to APAD_AXES floats
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn jfgui_pad_axes(id: i32, v: *const f32) {
        // SAFETY: the caller's promise.
        let v = unsafe { &*v.cast::<[f32; APAD_AXES]>() };
        with(id, |p| {
            p.axes(v);
            true
        });
    }

    /// (Android) the app lost the focus: nothing is held any more
    #[unsafe(no_mangle)]
    pub extern "C" fn jfgui_pads_rest() {
        for i in 0..PAD_MAX {
            let id = SLOTS.lock()[i].as_ref().map(|p| p.0);
            if let Some(id) = id {
                with(id, |p| {
                    p.rest();
                    true
                });
            }
        }
    }
}
