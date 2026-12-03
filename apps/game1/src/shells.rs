// shells -- the Werfer's shells in a client's picture.  The server's entity (game1_core::shell) says where a shell
// started, how fast it flies and, once burst, where; the place at the moment a frame shows is computed here
//
//   Shells::shot    the own figure fired the Werfer in a predicted tick: its shell shows at once (the server's comes a
//                   round trip and the interpolation's 100 ms later)
//   Shells::frame   the shells of a frame (ShellView) and a burst's effect (Fx::Burst), each once
//
// The others' shells are shown at the render time, like the figures they fly between.  The own one starts in the
// predicted time, ahead of it, and falls back to the render time over its first BLEND ticks or so (it flies a little
// slower meanwhile), so that its burst, the server's word at the render time, finds it there; until then it waits at the
// first wall in its way.  An own shell the server never had (a correction) goes after a second.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game::net::client::Remote;
use game::net::quant::vec_f;
use game::net::snapshot::tick_diff;
use game::Vec3;
use game1_core::rules::{KIND_SHELL, SHELL_LIFE};
use game1_core::shell::{first_hit, Shell};

use crate::scene::Fx;

/// ticks over which an own shell falls back to the render time (at least; twice the lag when that is more)
const BLEND: f64 = 30.0;
/// ticks over which a shell comes from the muzzle to its line from the eye
pub const FROM_MUZZLE: f64 = 14.0;

/// a shell in a frame
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellView {
    /// the same from frame to frame (its trail goes on)
    pub key: u32,
    pub pos: Vec3,
    pub dir: Vec3,
    /// how much of the way from its line to the muzzle it was shot from is left (1 ..= 0), and whose that is: the own one
    /// is in front of the camera (the scene knows where), another's is `owner`'s
    pub muzzle: f64,
    pub own: bool,
    pub owner: u16,
}

struct Own {
    shell: Shell,
    /// the ticks until it meets the map
    wall: f64,
    /// the server's entity was there
    seen: bool,
}

/// the shells a client shows (see the module header)
#[derive(Default)]
pub struct Shells {
    own: Vec<Own>,
    /// the server's shells whose burst was shown, by net id and generation
    shown: BTreeMap<(u16, u8), bool>,
}

/// how many ticks a shell takes to the first thing of the map in its way (SHELL_LIFE: none)
pub fn flight(world: &physics::World, s: &Shell) -> f64 {
    for age in 1..=SHELL_LIFE {
        if let Some((t, _)) = first_hit(world, vec_f(s.place(age - 1)), vec_f(s.place(age)), s.owner, &[]) {
            return (age - 1) as f64 + t;
        }
    }
    SHELL_LIFE as f64
}

/// how far a shell flew in `age` ticks, at most to where it burst
fn upto(s: &Shell, from: &Shell, age: f64) -> (Vec3, bool) {
    let p = from.at(age.max(0.0));
    if !s.burst {
        return (p, false);
    }
    let end = vec_f(s.pos);
    let start = vec_f(from.pos);
    if (p - start).length_sq() >= (end - start).length_sq() { (end, true) } else { (p, false) }
}

impl Shells {
    /// the own figure fired the Werfer: the shell as the server will have it
    pub fn shot(&mut self, world: &physics::World, shell: Shell) {
        self.own.push(Own { wall: flight(world, &shell), shell, seen: false });
    }

    /// the shells of a frame: `rem` at the render time, the own figure's predicted time `now` (a tick and the fraction)
    pub fn frame(&mut self, rem: &[Remote], own_id: u16, render: Option<(u32, f64)>, now: Option<(u32, f64)>, out: &mut Vec<ShellView>, fx: &mut Vec<Fx>) {
        let Some((rt, rf)) = render else { return };
        let since = |t: u32, at: (u32, f64)| tick_diff(at.0, t) as f64 + at.1;
        let mut there = BTreeMap::new();
        for r in rem.iter().filter(|r| r.a.kind == KIND_SHELL) {
            let (Some(a), Some(b)) = (Shell::of(&r.a), Shell::of(&r.b)) else { continue };
            let mut shown = self.shown.get(&(r.id, r.generation)).copied().unwrap_or(false);
            // (burst in either snapshot around the render time: it flies on until it is there)
            let last = if b.burst { b } else { a };
            let own = self.own.iter_mut().find(|o| a.owner == own_id && o.shell.born == a.born);
            let age = since(a.born, (rt, rf));
            let there_now = if a.burst { true } else { upto(&last, &a, age).1 };
            if there_now && !shown {
                shown = true;
                fx.push(Fx::Burst { at: vec_f(last.pos) });
            }
            there.insert((r.id, r.generation), shown);
            if let Some(o) = own {
                o.seen = true;
                if shown {
                    o.wall = -1.0; // gone
                }
            } else if !shown {
                out.push(ShellView { key: r.id as u32 | (r.generation as u32) << 16, pos: upto(&last, &a, age).0, dir: vec_f(a.vel).normalize_or_zero(), muzzle: (1.0 - age / FROM_MUZZLE).clamp(0.0, 1.0), own: false, owner: a.owner });
            }
        }
        self.shown = there;
        // the own ones
        let Some(now) = now else {
            self.own.clear();
            return;
        };
        let lag = (tick_diff(now.0, rt) as f64 + now.1 - rf).max(0.0);
        self.own.retain(|o| {
            let t = since(o.shell.born, now);
            o.wall >= 0.0 && t >= -60.0 && t < SHELL_LIFE as f64 + lag + 60.0 && (o.seen || t < lag + 60.0)
        });
        for o in &self.own {
            let t = since(o.shell.born, now).max(0.0);
            let age = (t - lag * (t / BLEND.max(2.0 * lag)).min(1.0)).clamp(0.0, o.wall);
            out.push(ShellView { key: 1 << 31 | (o.shell.born & 0xff_ffff), pos: o.shell.at(age), dir: vec_f(o.shell.vel).normalize_or_zero(), muzzle: (1.0 - age / FROM_MUZZLE).clamp(0.0, 1.0), own: true, owner: own_id });
        }
    }
}
