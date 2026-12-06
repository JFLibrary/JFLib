// machine -- a state machine of motions: states play a clip or a 1D blend space; transitions fire on conditions
// (parameters above or below a value, flags, the state's motion played through, seconds in the state) and fade over
// a duration; clip events and state changes come out as Events, root motion as the blend of the playing states'.
//
//   Machine        the definition, shared by every figure that moves this way: states, transitions, the start
//   Runtime        one figure's playback: the current state and its time, the state it fades from (or the pose
//                  frozen when a fade was interrupted), the fade; scratch poses, so a step and a pose allocate nothing
//   step           transitions first (the first whose conditions hold, in the order given), then the times advance by
//                  dt: events, root motion; then the fade
//   pose           the current state's pose, faded with the one before (weight: the fade's seconds / its duration)
//
// A blend space plays its clips at one phase (normalised time): the cycle lasts the weighted mean of their durations,
// so a walk and a run of different lengths stay in step; below its first value (above its last) the end's clip plays
// at the rate value / that value, so its root motion matches the parameter (a speed).  A transition during a fade freezes the blended pose of
// that moment and fades from it: no jump.  Deterministic like the rest: + - * / and lib/physics' math only.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::blend::{BlendSpace1D, blend_into};
use crate::clip::{Clip, RootMotion, Wrap};
use crate::skeleton::{Pose, Skeleton};
use crate::Error;

/// what a state plays
#[derive(Clone, Debug, PartialEq)]
pub enum Motion {
    /// a clip (an index into the clips given to step and pose), `speed` times as fast as authored
    Clip { clip: usize, wrap: Wrap, speed: f64 },
    /// a 1D blend space over parameter `param`, its clips looping at one phase
    Blend { space: BlendSpace1D, param: usize },
}

/// a state: a name and what it plays
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub name: String,
    pub motion: Motion,
}

impl State {
    /// a state that plays a clip
    pub fn clip(name: &str, clip: usize, wrap: Wrap, speed: f64) -> State {
        State { name: String::from(name), motion: Motion::Clip { clip, wrap, speed } }
    }

    /// a state that plays a blend space over a parameter
    pub fn blend(name: &str, space: BlendSpace1D, param: usize) -> State {
        State { name: String::from(name), motion: Motion::Blend { space, param } }
    }
}

/// a condition of a transition (parameters are numbers; a flag is set when it is not 0)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cond {
    /// parameter p > x
    Above(usize, f64),
    /// parameter p < x
    Below(usize, f64),
    /// parameter p is not 0
    Set(usize),
    /// parameter p is 0
    Unset(usize),
    /// the state's motion played through once (a clip's duration, a blend space's cycle)
    Ended,
    /// at least this many seconds in the state
    After(f64),
}

/// from a state (None: from any other) to a state when every condition holds, fading over `duration` seconds
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub from: Option<usize>,
    pub to: usize,
    pub when: Vec<Cond>,
    pub duration: f64,
}

impl Transition {
    /// a transition
    pub fn new(from: Option<usize>, to: usize, when: &[Cond], duration: f64) -> Transition {
        Transition { from, to, when: when.to_vec(), duration }
    }
}

/// what a step reports
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// a clip's event (ClipEvent::id) passed in a state; weight: the state's share of the pose at the step's end
    Clip { state: usize, clip: usize, id: u32, weight: f64 },
    /// a transition began: the state entered, the one left
    Enter { state: usize, from: usize },
}

/// the definition: states, transitions, the state to start in, the number of parameters
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    states: Vec<State>,
    transitions: Vec<Transition>,
    start: usize,
    params: usize,
}

/// a playing state
#[derive(Clone, Copy, Debug, PartialEq)]
struct Play {
    state: usize,
    /// clip states: the clip time (seconds times speed, not wrapped); blend spaces: the phase in cycles (not wrapped)
    time: f64,
    /// seconds in the state
    elapsed: f64,
    /// blend spaces: the two points and the weight of the second, as the last step found them
    mix: (usize, usize, f64),
}

/// one figure's playback of a Machine
#[derive(Clone, Debug)]
pub struct Runtime {
    cur: Play,
    /// the state faded from, while it plays
    from: Option<Play>,
    /// the fade starts from `frozen` (a fade was interrupted)
    frozen_from: bool,
    fade: f64,
    fade_len: f64,
    frozen: Pose,
    a: Pose,
    b: Pose,
    s: Pose,
    t: Pose,
}

impl Runtime {
    /// the current state
    pub fn state(&self) -> usize {
        self.cur.state
    }

    /// its clip time (blend spaces: the phase in cycles), not wrapped
    pub fn time(&self) -> f64 {
        self.cur.time
    }

    /// seconds in the current state
    pub fn elapsed(&self) -> f64 {
        self.cur.elapsed
    }

    /// while a fade runs: the current state's weight (0 ..= 1)
    pub fn fading(&self) -> Option<f64> {
        if self.from.is_some() || self.frozen_from { Some(self.weight()) } else { None }
    }

    fn weight(&self) -> f64 {
        if self.fade_len > 0.0 { physics::math::clamp(self.fade / self.fade_len, 0.0, 1.0) } else { 1.0 }
    }
}

impl Machine {
    /// a machine -> Err when a transition or the start names a state that is not there, a clip state's speed or a
    /// transition's duration is not finite or below 0, a condition names a parameter beyond `params`
    pub fn new(states: Vec<State>, transitions: Vec<Transition>, start: usize, params: usize) -> Result<Machine, Error> {
        if start >= states.len() {
            return Err(Error::Machine(format!("the start state {start} of {}", states.len())));
        }
        for (i, s) in states.iter().enumerate() {
            match &s.motion {
                Motion::Clip { speed, .. } if !(speed.is_finite() && *speed >= 0.0) => {
                    return Err(Error::Machine(format!("state {i} ({}): speed {speed}", s.name)));
                }
                Motion::Blend { param, .. } if *param >= params => {
                    return Err(Error::Machine(format!("state {i} ({}): parameter {param} of {params}", s.name)));
                }
                _ => {}
            }
        }
        for (i, t) in transitions.iter().enumerate() {
            if t.to >= states.len() || t.from.is_some_and(|f| f >= states.len()) {
                return Err(Error::Machine(format!("transition {i}: a state that is not there")));
            }
            if !(t.duration.is_finite() && t.duration >= 0.0) {
                return Err(Error::Machine(format!("transition {i}: a duration of {}", t.duration)));
            }
            for c in &t.when {
                let p = match *c {
                    Cond::Above(p, _) | Cond::Below(p, _) | Cond::Set(p) | Cond::Unset(p) => Some(p),
                    Cond::After(s) if !s.is_finite() => return Err(Error::Machine(format!("transition {i}: After({s})"))),
                    _ => None,
                };
                if p.is_some_and(|p| p >= params) {
                    return Err(Error::Machine(format!("transition {i}: parameter {} of {params}", p.unwrap_or(0))));
                }
            }
        }
        Ok(Machine { states, transitions, start, params })
    }

    pub fn states(&self) -> &[State] {
        &self.states
    }

    pub fn transitions(&self) -> &[Transition] {
        &self.transitions
    }

    /// the number of parameters
    pub fn params(&self) -> usize {
        self.params
    }

    /// the first state of this name
    pub fn find(&self, name: &str) -> Option<usize> {
        self.states.iter().position(|s| s.name == name)
    }

    /// a figure's playback, in the start state at time 0 (its poses sized for the skeleton)
    pub fn runtime(&self, sk: &Skeleton) -> Runtime {
        let p = Pose::rest(sk);
        Runtime {
            cur: Play { state: self.start, time: 0.0, elapsed: 0.0, mix: (0, 0, 0.0) },
            from: None,
            frozen_from: false,
            fade: 0.0,
            fade_len: 0.0,
            frozen: p.clone(),
            a: p.clone(),
            b: p.clone(),
            s: p.clone(),
            t: p,
        }
    }

    fn holds(&self, c: &Cond, play: &Play, clips: &[Clip], params: &[f64]) -> bool {
        let p = |i: usize| params.get(i).copied().unwrap_or(0.0);
        match *c {
            Cond::Above(i, x) => p(i) > x,
            Cond::Below(i, x) => p(i) < x,
            Cond::Set(i) => p(i) != 0.0,
            Cond::Unset(i) => p(i) == 0.0,
            Cond::After(s) => play.elapsed >= s,
            Cond::Ended => match &self.states[play.state].motion {
                Motion::Clip { clip, .. } => clips.get(*clip).is_none_or(|c| play.time >= c.duration()),
                Motion::Blend { .. } => play.time >= 1.0,
            },
        }
    }

    /// one step of dt seconds: a transition (the first that may fire), the times, the fade -> the root motion of the
    /// step (the playing states' by their weights).  Events are added to `events` (cleared by the caller)
    pub fn step(&self, rt: &mut Runtime, sk: &Skeleton, clips: &[Clip], params: &[f64], dt: f64, events: &mut Vec<Event>) -> RootMotion {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let cur = rt.cur.state;
        let fire = self
            .transitions
            .iter()
            .find(|t| t.to != cur && t.from.is_none_or(|f| f == cur) && t.when.iter().all(|c| self.holds(c, &rt.cur, clips, params)));
        if let Some(t) = fire {
            if rt.from.is_some() || rt.frozen_from {
                // interrupted: the blended pose of this moment is where the new fade starts
                let mut now = core::mem::take(&mut rt.t);
                self.pose(rt, sk, clips, &mut now);
                core::mem::swap(&mut rt.frozen, &mut now);
                rt.t = now;
                rt.frozen_from = true;
                rt.from = None;
            } else {
                rt.from = Some(rt.cur);
            }
            rt.cur = Play { state: t.to, time: 0.0, elapsed: 0.0, mix: (0, 0, 0.0) };
            rt.fade = 0.0;
            rt.fade_len = t.duration;
            if t.duration <= 0.0 {
                rt.from = None;
                rt.frozen_from = false;
            }
            events.push(Event::Enter { state: t.to, from: cur });
        }
        rt.fade += dt;
        let w = rt.weight();
        let mut motion = self.advance(&mut rt.cur, clips, params, dt, w, events).weighted(w);
        if let Some(mut f) = rt.from {
            motion = motion.plus(&self.advance(&mut f, clips, params, dt, 1.0 - w, events).weighted(1.0 - w));
            rt.from = Some(f);
        }
        if w >= 1.0 {
            rt.from = None;
            rt.frozen_from = false;
        }
        motion
    }

    /// a playing state's times advanced by dt: its events (at `weight`) and root motion
    fn advance(&self, play: &mut Play, clips: &[Clip], params: &[f64], dt: f64, weight: f64, events: &mut Vec<Event>) -> RootMotion {
        play.elapsed += dt;
        let state = play.state;
        match &self.states[state].motion {
            Motion::Clip { clip, wrap, speed } => {
                let (t0, t1) = (play.time, play.time + dt * speed);
                play.time = t1;
                let Some(c) = clips.get(*clip) else { return RootMotion::NONE };
                c.events_in(t0, t1, *wrap, &mut |e, _| events.push(Event::Clip { state, clip: *clip, id: e.id, weight }));
                c.root_motion(t0, t1, *wrap)
            }
            Motion::Blend { space, param } => {
                let x = params.get(*param).copied().unwrap_or(0.0);
                let (i, j, w) = space.weights(x);
                play.mix = (i, j, w);
                let (ci, cj) = (space.clip(i), space.clip(j));
                let (Some(a), Some(b)) = (clips.get(ci), clips.get(cj)) else { return RootMotion::NONE };
                // the cycle: the weighted mean of the two durations; the phase advances by dt over it, beyond an end
                // at the rate value / the end's value (a walk at half its speed plays at half its rate)
                let cycle = a.duration() * (1.0 - w) + b.duration() * w;
                if !(cycle > 0.0) {
                    return RootMotion::NONE;
                }
                let (lo, hi) = (space.points()[0].0, space.points()[space.points().len() - 1].0);
                let rate = if x < lo && lo > 0.0 {
                    physics::math::max(x, 0.0) / lo
                } else if x > hi && hi > 0.0 {
                    x / hi
                } else {
                    1.0
                };
                let (p0, p1) = (play.time, play.time + dt * rate / cycle);
                play.time = p1;
                let mut motion = RootMotion::NONE;
                for (c, k, ck) in [(a, 1.0 - w, ci), (b, w, cj)] {
                    if k == 0.0 {
                        continue;
                    }
                    let d = c.duration();
                    c.events_in(p0 * d, p1 * d, Wrap::Loop, &mut |e, _| events.push(Event::Clip { state, clip: ck, id: e.id, weight: weight * k }));
                    motion = motion.plus(&c.root_motion(p0 * d, p1 * d, Wrap::Loop).weighted(k));
                }
                motion
            }
        }
    }

    /// a playing state's pose into `out` (`s`: scratch)
    fn eval(&self, play: &Play, sk: &Skeleton, clips: &[Clip], out: &mut Pose, s: &mut Pose) {
        match &self.states[play.state].motion {
            Motion::Clip { clip, wrap, .. } => match clips.get(*clip) {
                Some(c) => c.sample(sk, play.time, *wrap, out),
                None => out.set_rest(sk),
            },
            Motion::Blend { space, .. } => {
                let (i, j, w) = play.mix;
                let (ci, cj) = (space.clip(i), space.clip(j));
                match clips.get(ci) {
                    Some(a) => a.sample(sk, play.time * a.duration(), Wrap::Loop, out),
                    None => out.set_rest(sk),
                }
                if w > 0.0 {
                    if let Some(b) = clips.get(cj) {
                        b.sample(sk, play.time * b.duration(), Wrap::Loop, s);
                        blend_into(out, s, w);
                    }
                }
            }
        }
    }

    /// the figure's pose now: the current state's, faded with the state (or the frozen pose) it comes from
    pub fn pose(&self, rt: &mut Runtime, sk: &Skeleton, clips: &[Clip], out: &mut Pose) {
        let w = rt.weight();
        let (mut a, mut s) = (core::mem::take(&mut rt.a), core::mem::take(&mut rt.s));
        self.eval(&rt.cur, sk, clips, &mut a, &mut s);
        if rt.frozen_from && w < 1.0 {
            out.copy_from(&rt.frozen);
            blend_into(out, &a, w);
        } else if let (Some(f), true) = (rt.from, w < 1.0) {
            let mut b = core::mem::take(&mut rt.b);
            self.eval(&f, sk, clips, &mut b, &mut s);
            out.copy_from(&b);
            blend_into(out, &a, w);
            rt.b = b;
        } else {
            out.copy_from(&a);
        }
        rt.a = a;
        rt.s = s;
    }
}
