// guns -- the four weapons of a figure as a part of its predicted state: which one it holds, the rounds of each, the
// cooldown of each, a reload or the switch to another weapon, the counter of shots; and where the Streuer's pellets
// go.  Everything is whole numbers packed into three integers of movement::MoveState, so the client predicts its
// shots, reloads and switches bit for bit what the server computes
//
//   Guns            the weapons unpacked: of(state) / put(state); full() all magazines full; step() one tick
//   F_DRAW          the flag of MoveState that says what the counter `busy` is: a switch (else a reload)
//   pellet          pellet k of a shot: a point of the unit disc, from the shot counter alone
//   pellet_dir      its direction
//
// The packing (a delta of a snapshot is cheap when few and low bits change; docs/NETCODE.md "Schnappschuesse"):
//   flags  bits 8-15   the counter of shots (wraps)
//   gun    7 bits each the cooldowns in ticks, the weapon held first, then the next ones round (so that the one that
//          mostly counts down sits in the lowest bits), then 2 bits the weapon held
//   mags   8 bits      busy: ticks left of the reload or the switch, then 5 bits each the rounds of weapon 0 ..= 3
//
// A tick (step): every cooldown counts down, also of the weapons put away (switching away and back gains nothing).
// Asked for another weapon, the figure holds it at once, a reload is given up, and SWITCH_TICKS go by before it can do
// anything.  Else a reload or a switch goes on; else a press of R or an empty magazine starts a reload; else, fire held
// and the weapon cool, it fires: a round less, its cooldown, the counter up.

use physics::math::{sincos, sqrt};
use physics::Vec3;

use crate::movement::MoveState;
use crate::rules::{wanted, BTN_FIRE, BTN_RELOAD, GUNS, PELLETS, PELLET_TAN, SWITCH_TICKS, WEAPONS};

/// a flag of MoveState: the counter `busy` is the switch to the weapon held (not a reload)
pub const F_DRAW: u32 = 64;
/// where the counter of shots sits in the flags
const SHOTS_SHIFT: u32 = 8;

// what the bits hold
const _: () = {
    assert!(WEAPONS == 4 && SWITCH_TICKS > 0 && SWITCH_TICKS <= 255);
    let mut k = 0;
    while k < WEAPONS {
        let g = &GUNS[k];
        assert!(g.magazine >= 1 && g.magazine <= 31 && g.fire_ticks >= 1 && g.fire_ticks <= 127 && g.reload_ticks >= 1 && g.reload_ticks <= 255);
        k += 1;
    }
};

/// the weapons of a figure (see the module header)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Guns {
    /// the weapon in hand (0 ..= 3)
    pub held: u8,
    /// busy counts a switch (else a reload)
    pub draw: bool,
    /// ticks left of the reload or the switch (0: ready)
    pub busy: u32,
    /// shots fired, of any weapon (wraps at 256)
    pub shots: u8,
    /// the ticks until each weapon can fire again
    pub cool: [u32; WEAPONS],
    /// the rounds in each magazine
    pub rounds: [u32; WEAPONS],
}

impl Guns {
    /// all magazines full, `held` in hand and ready
    pub fn full(held: u8) -> Guns {
        let mut rounds = [0; WEAPONS];
        for (r, g) in rounds.iter_mut().zip(&GUNS) {
            *r = g.magazine;
        }
        Guns { held: held & 3, rounds, ..Guns::default() }
    }

    /// the weapons of a state
    pub fn of(s: &MoveState) -> Guns {
        let mut g = Guns { held: (s.gun >> 28) as u8 & 3, draw: s.flags & F_DRAW != 0, busy: s.mags & 255, shots: (s.flags >> SHOTS_SHIFT) as u8, ..Guns::default() };
        for k in 0..WEAPONS {
            g.cool[(g.held as usize + k) % WEAPONS] = (s.gun >> (7 * k)) & 127;
            g.rounds[k] = (s.mags >> (8 + 5 * k)) & 31;
        }
        g
    }

    /// into a state (the rest of it stays)
    pub fn put(&self, s: &mut MoveState) {
        s.flags = (s.flags & !(F_DRAW | 255 << SHOTS_SHIFT)) | (self.shots as u32) << SHOTS_SHIFT | if self.draw { F_DRAW } else { 0 };
        s.gun = (self.held as u32 & 3) << 28;
        s.mags = self.busy & 255;
        for k in 0..WEAPONS {
            s.gun |= (self.cool[(self.held as usize + k) % WEAPONS] & 127) << (7 * k);
            s.mags |= (self.rounds[k] & 31) << (8 + 5 * k);
        }
    }

    /// one tick with these buttons held, the ones of the tick before in `prev` -> whether the weapon in hand fired
    pub fn step(&mut self, buttons: u16, prev: u16) -> bool {
        for c in &mut self.cool {
            *c = c.saturating_sub(1);
        }
        if let Some(w) = wanted(buttons).filter(|w| *w != self.held) {
            self.held = w;
            self.draw = true;
            self.busy = SWITCH_TICKS;
            return false;
        }
        let w = self.held as usize;
        if self.busy > 0 {
            self.busy -= 1;
            if self.busy == 0 {
                if !self.draw {
                    self.rounds[w] = GUNS[w].magazine;
                }
                self.draw = false;
            }
            return false;
        }
        if (buttons & BTN_RELOAD != 0 && prev & BTN_RELOAD == 0 && self.rounds[w] < GUNS[w].magazine) || self.rounds[w] == 0 {
            self.busy = GUNS[w].reload_ticks;
            return false;
        }
        if buttons & BTN_FIRE == 0 || self.cool[w] > 0 {
            return false;
        }
        self.rounds[w] -= 1;
        self.cool[w] = GUNS[w].fire_ticks;
        self.shots = self.shots.wrapping_add(1);
        true
    }

    /// the rounds of the weapon in hand
    pub fn ammo(&self) -> u32 {
        self.rounds[self.held as usize & 3]
    }

    /// ticks left of a reload (0: none)
    pub fn reload(&self) -> u32 {
        if self.draw { 0 } else { self.busy }
    }

    /// ticks left of the switch to the weapon in hand (0: it is in hand)
    pub fn drawing(&self) -> u32 {
        if self.draw { self.busy } else { 0 }
    }
}

/// pellet k of the shot with this counter (MoveState::shots after it): a point of the unit disc.  The pellets lie on a
/// sunflower's spiral (one near the middle, the same area for each), which every shot turns by the golden section: the
/// same on every target, and the pattern can be learned
pub fn pellet(shots: u8, k: usize) -> (f64, f64) {
    const GOLDEN_TURN: f64 = 0.618_033_988_749_895;
    let r = sqrt((k as f64 + 0.5) / PELLETS as f64);
    let turns = (k as f64 + shots as f64) * GOLDEN_TURN;
    let (s, c) = sincos((turns - turns as i64 as f64) * core::f64::consts::TAU);
    (r * c, r * s)
}

/// the direction of pellet k for a view (unit length)
pub fn pellet_dir(yaw: f64, pitch: f64, shots: u8, k: usize) -> Vec3 {
    let (dir, right, up) = game::camera::basis(yaw, pitch);
    let (x, y) = pellet(shots, k);
    (dir + right * (x * PELLET_TAN) + up * (y * PELLET_TAN)).normalize_or_zero()
}
