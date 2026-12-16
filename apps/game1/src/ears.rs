// ears -- what a client hears: the cues (sound.rs) of what play.rs sees, collected per frame in `cues`
//
//   own_tick(state)      once for every tick the client stepped anew, with the predicted state after it: the own shot at
//                        once, reloading, another weapon, the trigger without a round, jump, landing, steps, the end and
//                        the return
//   other(id, state, ..) once a frame for every other figure with its state as the frame shows it: steps, jump, landing,
//                        reloading and the return, at its place (its shots, its end come with their effects: play.rs)
//   own(cue), own_at(cue, volume), at(cue, place)   everything else: the hit marker, being hurt, impacts, explosions
//
// A correction never repeats a sound.  The client replays ticks inside NetClient, and own_tick sees only ticks stepped
// anew, so a replay is silent by itself.  But a correction can move a shot from a tick already heard into one still to
// come: then the predicted counter reaches the same number again.  A shot is therefore heard by its number: the same
// number within SAME_SHOT ticks is the same shot (no weapon fires twice that fast), later it is a new one whose
// predecessor the server never had.  Jump, landing, the trigger and reloading keep a pause of as many ticks.
//
// Quiet feet: no step while the walk key is held, while crouched, in the air or slower than QUIET.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game::Vec3;
use game1_core::movement::{MoveState, F_JUMPED, F_LANDED};
use game1_core::rules::{BTN_FIRE, BTN_WALK};

use crate::sound::{Cue, Heard};

/// the same number of shots within this many ticks is the same shot
pub const SAME_SHOT: u64 = 6;
/// slower than this nobody hears a step (m/s: above the walk's 5, below the run's 9)
pub const QUIET: f64 = 6.0;
/// metres per own step (the weapon's bobbing: play.rs, half a turn each)
const STRIDE: f64 = core::f64::consts::PI / 1.6;
/// falling faster than this is a landing to hear (m/s)
const FALL: f64 = 3.5;

/// how loud a figure's steps are now (0: silent)
pub fn step_volume(s: &MoveState) -> f32 {
    let v = Vec3::new(s.vel[0] as f64, 0.0, s.vel[2] as f64).length() / game::net::quant::POS_STEPS;
    if s.dead() || s.crouched() || !s.grounded() || v < QUIET || (s.flags >> 16) & BTN_WALK as u32 != 0 {
        return 0.0;
    }
    (0.55 + (v - QUIET) * 0.15).min(1.0) as f32
}

/// how loud a landing at this fall speed (m/s, positive) is
fn land_volume(fall: f64) -> f32 {
    ((fall - FALL) * 0.12 + 0.4).clamp(0.0, 1.0) as f32
}

/// what is known of another figure
struct Other {
    state: MoveState,
    steps: i64,
}

/// see the module header
#[derive(Default)]
pub struct Ears {
    /// what to hear since the app took it
    pub cues: Vec<Heard>,
    tick: u64,
    last: Option<MoveState>,
    /// the number and the tick of the shot heard last
    shot: Option<(u8, u64)>,
    jump: u64,
    land: u64,
    reload: u64,
    empty: u64,
    walked: f64,
    steps: u8,
    others: BTreeMap<u16, Other>,
}

impl Ears {
    /// the own ear's
    pub fn own(&mut self, cue: Cue) {
        self.hear(cue, None, 1.0);
    }

    /// the own ear's, this loud (1: the cue's level)
    pub fn own_at(&mut self, cue: Cue, volume: f32) {
        self.hear(cue, None, volume);
    }

    /// at a place in the world
    pub fn at(&mut self, cue: Cue, at: Vec3) {
        self.hear(cue, Some(at), 1.0);
    }

    fn hear(&mut self, cue: Cue, at: Option<Vec3>, volume: f32) {
        if volume > 0.0 && self.cues.len() < 256 {
            self.cues.push(Heard { cue, at, volume });
        }
    }

    /// the own figure after a tick stepped anew (see the module header)
    pub fn own_tick(&mut self, s: &MoveState) {
        self.tick += 1;
        let t = self.tick;
        // (at most once per pause: a correction may show the edge twice)
        let due = |last: &mut u64| {
            let yes = *last == 0 || t - *last > SAME_SHOT;
            if yes {
                *last = t;
            }
            yes
        };
        if s.fired() && !self.shot.is_some_and(|(n, at)| n == s.shots() && t - at <= SAME_SHOT) {
            self.shot = Some((s.shots(), t));
            self.hear(Cue::Shot(s.held()), None, 1.0);
        }
        let Some(p) = self.last.replace(*s) else {
            self.hear(Cue::Spawn, None, 1.0);
            return;
        };
        if s.dead() != p.dead() {
            self.hear(if s.dead() { Cue::Death } else { Cue::Spawn }, None, 1.0);
        }
        if s.dead() {
            return;
        }
        if s.flags & F_JUMPED != 0 && due(&mut self.jump) {
            self.hear(Cue::Jump, None, 1.0);
        }
        let fall = -p.velocity().y;
        if s.flags & F_LANDED != 0 && fall > FALL && due(&mut self.land) {
            self.hear(Cue::Land, None, land_volume(fall));
        }
        // (a switch gives a reload up: no end to hear)
        let (now, was, switched) = (reloading(s), reloading(&p), s.held() != p.held());
        if switched && !p.dead() {
            self.hear(Cue::Switch, None, 1.0);
        } else if now != was && !p.dead() && due(&mut self.reload) {
            self.hear(if now { Cue::ReloadStart } else { Cue::ReloadEnd }, None, 1.0);
        }
        // the trigger pulled while there is nothing to fire
        let pressed = (s.flags >> 16) & !(p.flags >> 16) & BTN_FIRE as u32 != 0;
        if pressed && now && due(&mut self.empty) {
            self.hear(Cue::Empty, None, 1.0);
        }
        let k = step_volume(s);
        if k > 0.0 {
            let v = s.velocity();
            self.walked += Vec3::new(v.x, 0.0, v.z).length() / game1_core::rules::RATE as f64;
            if self.walked >= STRIDE {
                self.walked -= STRIDE;
                self.steps ^= 1;
                self.hear(Cue::Step(self.steps), None, k);
            }
        } else {
            // (the first step comes soon after the quiet)
            self.walked = STRIDE * 0.5;
        }
    }

    /// another figure as the frame shows it: its state, its feet, its walk cycle (radians; a step each half turn)
    pub fn other(&mut self, id: u16, s: &MoveState, feet: Vec3, phase: f64) {
        let steps = (phase * core::f64::consts::FRAC_1_PI) as i64;
        let Some(o) = self.others.get_mut(&id) else {
            self.others.insert(id, Other { state: *s, steps });
            return;
        };
        let p = core::mem::replace(&mut o.state, *s);
        let stepped = core::mem::replace(&mut o.steps, steps) != steps;
        if p.dead() && !s.dead() {
            self.at(Cue::Spawn, feet + Vec3::new(0.0, 1.0, 0.0));
            return;
        }
        if s.dead() {
            return;
        }
        if stepped {
            self.hear(Cue::Step((steps & 1) as u8), Some(feet), step_volume(s));
        }
        if p.grounded() && !s.grounded() && s.velocity().y > 2.0 {
            self.at(Cue::Jump, feet);
        }
        let fall = -p.velocity().y;
        if !p.grounded() && s.grounded() && fall > FALL {
            self.hear(Cue::Land, Some(feet), land_volume(fall));
        }
        if reloading(s) != reloading(&p) && s.held() == p.held() {
            self.at(if reloading(s) { Cue::ReloadStart } else { Cue::ReloadEnd }, feet + Vec3::new(0.0, 1.2, 0.0));
        }
    }

    /// figures that are gone
    pub fn keep(&mut self, ids: impl Fn(u16) -> bool) {
        self.others.retain(|id, _| ids(*id));
    }
}

/// a state reloads (a switch is none)
fn reloading(s: &MoveState) -> bool {
    s.reload() > 0
}
