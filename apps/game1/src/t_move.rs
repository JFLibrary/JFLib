// t_move -- the group "move": the figure's movement and weapons (game1_core::movement, guns) against the rules written out:
// the state survives the trip through the fields, the same inputs give the same bits (and a run continued from the
// fields of its middle gives the second half again: what a client does after a reconciliation), random figures stay
// inside the map and above the floor and never inside each other (they block: crowd.rs), running and walking reach their speeds, a jump lands, crouching lowers the
// eye, every weapon fires every fire_ticks, an empty magazine reloads for reload_ticks, R reloads, a switch takes
// SWITCH_TICKS, gives up a reload and does not shorten the cooldown of the weapon put away, random buttons against a
// book of the weapons in absolute ticks, the Streuer's pattern, a dead figure stands

use alloc::format;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::net::input::NetInput;
use game::net::predict::Movement;
use game::net::quant::{angle_q, axis_q};
use game1_core::crowd::{free_spot, gap, Crowd};
use game1_core::map::{fnv, Map, FNV0};
use game1_core::guns::{pellet, pellet_dir, Guns};
use game1_core::movement::{MoveState, Mover, F_DEAD, F_FIRED, F_JUMPED, F_LANDED};
use game1_core::rules::*;
use physics::Vec3;

use crate::{Ctx, Rng};

const DT: f64 = 1.0 / RATE as f64;

/// a random input (buttons, axes, view)
pub fn random_input(rng: &mut Rng, yaw: &mut f64) -> NetInput {
    *yaw += rng.range(-0.15, 0.15);
    let mut b = 0u16;
    for (bit, p) in [(BTN_JUMP, 0.04), (BTN_WALK, 0.15), (BTN_FIRE, 0.3), (BTN_RELOAD, 0.01), (BTN_CROUCH, 0.08)] {
        if rng.f() < p {
            b |= bit;
        }
    }
    // (now and then another weapon: a press of one tick, the state keeps it)
    if rng.f() < 0.02 {
        b |= want_weapon(rng.below(WEAPONS) as u8);
    }
    NetInput { buttons: b, move_x: axis_q(rng.range(-1.0, 1.0)), move_z: axis_q(rng.range(-0.3, 1.0)), yaw: angle_q(*yaw), pitch: 0, view: 0 }
}

/// FNV over a state's fields
pub fn fold(h: u64, s: &MoveState) -> u64 {
    let mut f = [0i32; Mover::FIELDS];
    Mover::to_fields(s, &mut f);
    let mut h = h;
    for v in f {
        h = fnv(h, &v.to_le_bytes());
    }
    h
}

/// `figures` random figures over `ticks` ticks from the spawn points (one beside a spawn point another stands on, as the
/// room places them: crowd::free_spot) -> the checksum, and every state.  They move as the room moves its figures: one
/// after the other, each among the others where they are at that moment (crowd.rs)
pub fn random_run(map: &Arc<Map>, figures: usize, ticks: usize, seed: u64) -> (u64, Vec<Vec<MoveState>>) {
    let mover = Mover::default();
    let mut rng = Rng::new(seed);
    let mut st: Vec<MoveState> = Vec::new();
    for k in 0..figures {
        let sp = map.spawns[k % map.spawns.len()];
        let others: Vec<(Vec3, bool)> = st.iter().map(|s| (s.feet(), s.crouched())).collect();
        st.push(MoveState::at(free_spot(map, &mover, sp.feet, sp.yaw, &others)));
    }
    let mut yaw: Vec<f64> = (0..figures).map(|k| map.spawns[k % map.spawns.len()].yaw).collect();
    let mut crowd = Crowd::new(map, &mover);
    for (k, s) in st.iter().enumerate() {
        crowd.put(k as u16, s);
    }
    let mut all = Vec::new();
    let mut h = FNV0;
    for _ in 0..ticks {
        for k in 0..figures {
            let i = random_input(&mut rng, &mut yaw[k]);
            st[k] = mover.step_among(crowd.world(), crowd.body(k as u16), &st[k], &i, DT);
            crowd.put(k as u16, &st[k]);
            h = fold(h, &st[k]);
        }
        all.push(st.clone());
    }
    (h, all)
}

/// the least gap between two of these figures' capsules (negative: inside each other)
pub fn least_gap(mover: &Mover, st: &[MoveState]) -> f64 {
    let mut least = f64::INFINITY;
    for (k, a) in st.iter().enumerate() {
        for b in &st[k + 1..] {
            if !a.dead() && !b.dead() {
                least = least.min(gap(mover, a.feet(), a.crouched(), b.feet(), b.crouched()));
            }
        }
    }
    least
}

fn on_floor(map: &Map, at: Vec3) -> MoveState {
    let mover = Mover::default();
    let mut s = MoveState::at(at);
    for _ in 0..30 {
        s = mover.step(&map.world, &s, &NetInput::default(), DT);
    }
    s
}

pub fn run(c: &mut Ctx) {
    let map = game1_core::map::werft();
    let mover = Mover::default();
    let mut rng = Rng::new(3);
    // the fields: every state comes back the same
    for _ in 0..c.n(20_000) {
        let s = MoveState {
            pos: [rng.next_u64() as i32, rng.next_u64() as i32, rng.next_u64() as i32],
            vel: [rng.next_u64() as i32, rng.next_u64() as i32, rng.next_u64() as i32],
            flags: rng.next_u64() as u32,
            gun: rng.next_u64() as u32,
            mags: rng.next_u64() as u32,
        };
        let mut f = [0i32; Mover::FIELDS];
        Mover::to_fields(&s, &mut f);
        if !c.check(Mover::from_fields(&f) == s, || format!("fields of {:?}", s)) {
            break;
        }
    }
    // the weapons: every one of their values comes back the same from the packed state, and the rest of it stays
    for _ in 0..c.n(20_000) {
        let mut g = Guns { held: rng.below(WEAPONS) as u8, draw: rng.f() < 0.5, busy: rng.below(256) as u32, shots: rng.next_u64() as u8, ..Guns::default() };
        for k in 0..WEAPONS {
            g.cool[k] = rng.below(128) as u32;
            g.rounds[k] = rng.below(32) as u32;
        }
        let other = rng.next_u64() as u32;
        let mut s = MoveState { flags: other, gun: rng.next_u64() as u32, mags: rng.next_u64() as u32, ..MoveState::default() };
        g.put(&mut s);
        let mask = 0xffff_00bf; // all but the switch's flag and the counter of shots
        if !c.check(s.guns() == g && s.shots() == g.shots && s.flags & mask == other & mask, || format!("weapons {:?} came back as {:?}", g, s.guns())) {
            break;
        }
    }
    // determinism: the same run twice; the second half again from the fields of the middle
    let (figs, ticks) = (16, c.n(1200).max(240));
    let (h1, a) = random_run(&map, figs, ticks, 9);
    let (h2, _) = random_run(&map, figs, ticks, 9);
    c.check(h1 == h2, || format!("two runs differ: {:016x} {:016x}", h1, h2));
    c.note(&format!("{} figures x {} ticks: move={:016x}", figs, ticks, h1));
    // (the same inputs again from the middle: replay the generator to the middle, then continue from the fields)
    let half = ticks / 2;
    let mut rng2 = Rng::new(9);
    let mut yaw: Vec<f64> = (0..figs).map(|k| map.spawns[k % map.spawns.len()].yaw).collect();
    let mut inputs = Vec::new();
    for _ in 0..ticks {
        let row: Vec<NetInput> = (0..figs).map(|k| random_input(&mut rng2, &mut yaw[k])).collect();
        inputs.push(row);
    }
    let mut st: Vec<MoveState> = a[half - 1].iter().map(|s| {
        let mut f = [0i32; Mover::FIELDS];
        Mover::to_fields(s, &mut f);
        Mover::from_fields(&f)
    }).collect();
    // (a new crowd: its bodies come in another order than in the run, which must not matter)
    let mut crowd = Crowd::new(&map, &mover);
    for (k, s) in st.iter().enumerate().rev() {
        crowd.put(k as u16, s);
    }
    let mut same = true;
    for (t, row) in inputs.iter().enumerate().skip(half) {
        for k in 0..figs {
            st[k] = mover.step_among(crowd.world(), crowd.body(k as u16), &st[k], &row[k], DT);
            crowd.put(k as u16, &st[k]);
        }
        same &= st == a[t];
    }
    c.check(same, || "the run continued from the fields of its middle differs".into());
    // never inside each other (by more than the grid's rounding and a little: the skin is 5 mm)
    let least = a.iter().map(|row| least_gap(&mover, row)).fold(f64::INFINITY, f64::min);
    c.check(least > -0.002, || format!("two random figures {:.4} m inside each other", -least));
    c.note(&format!("{} random figures blocking each other: the least gap between two {:.4} m", figs, least));
    // inside the map, above the floor
    let mut out = 0;
    for row in &a {
        for s in row {
            let p = s.feet();
            if !(p.y > -0.05 && p.x.abs() < 28.0 && p.z.abs() < 20.0) {
                out += 1;
            }
        }
    }
    c.check(out == 0, || format!("{} states outside the yard or under the floor", out));
    // speeds on open ground (west of the platform, along z): run 9 m/s, walk 5
    let start = Vec3::new(-20.0, 0.0, -2.0);
    for (walk, want) in [(false, 9.0), (true, 5.0)] {
        let mut s = on_floor(&map, start);
        let i = NetInput { buttons: if walk { BTN_WALK } else { 0 }, move_z: axis_q(1.0), yaw: angle_q(core::f64::consts::PI), ..NetInput::default() };
        for _ in 0..40 {
            s = mover.step(&map.world, &s, &i, DT);
        }
        let v = s.velocity();
        let speed = Vec3::new(v.x, 0.0, v.z).length();
        c.check((speed - want).abs() < 0.01, || format!("{} at {:.3} m/s, expected {}", if walk { "walking" } else { "running" }, speed, want));
    }
    // a jump: off at once, back on the floor within a second
    let mut s = on_floor(&map, start);
    let jump = NetInput { buttons: BTN_JUMP, ..NetInput::default() };
    s = mover.step(&map.world, &s, &jump, DT);
    c.check(s.flags & F_JUMPED != 0, || "no jump".into());
    let mut landed = None;
    for t in 1..120 {
        s = mover.step(&map.world, &s, &NetInput::default(), DT);
        if s.flags & F_LANDED != 0 {
            landed = Some(t);
            break;
        }
    }
    c.check(landed.is_some_and(|t| (38..=45).contains(&t)), || format!("landed after {:?} ticks", landed));
    // crouching lowers the eye by 0.6 m
    let s0 = on_floor(&map, start);
    let mut s1 = s0;
    for _ in 0..3 {
        s1 = mover.step(&map.world, &s1, &NetInput { buttons: BTN_CROUCH, ..NetInput::default() }, DT);
    }
    c.check(s1.crouched() && (mover.eye(&s0).y - mover.eye(&s1).y - 0.6).abs() < 1e-3, || format!("crouched eye {:?} -> {:?}", mover.eye(&s0), mover.eye(&s1)));
    weapons(c, &map, start);
    // a dead figure stands still and does not fire
    let mut d = on_floor(&map, start).killed();
    let before = d.pos;
    for _ in 0..30 {
        d = mover.step(&map.world, &d, &NetInput { buttons: BTN_FIRE | BTN_JUMP, move_z: 127, ..NetInput::default() }, DT);
    }
    c.check(d.pos == before && d.flags & F_DEAD != 0 && d.flags & F_FIRED == 0, || format!("dead figure moved or fired: {:?}", d));
    let held = d.guns();
    d = mover.step(&map.world, &d, &NetInput { buttons: want_weapon(W_RIFLE), ..NetInput::default() }, DT);
    c.check(d.guns() == held, || "a dead figure took another weapon".into());
}

/// a figure on the floor with weapon w in hand, ready
fn armed(map: &Map, at: Vec3, w: u8) -> MoveState {
    let mut s = on_floor(map, at);
    Guns::full(w).put(&mut s);
    s
}

/// the weapons of a book in absolute ticks: when each may fire again, until when the one in hand is busy (a second way
/// to write the rules of guns.rs)
struct Book {
    held: usize,
    next: [u32; WEAPONS],
    rounds: [u32; WEAPONS],
    until: Option<u32>,
    reloading: bool,
}

impl Book {
    fn tick(&mut self, t: u32, want: Option<usize>, reload_press: bool, fire: bool) -> bool {
        if let Some(w) = want.filter(|w| *w != self.held) {
            (self.held, self.until, self.reloading) = (w, Some(t + SWITCH_TICKS), false);
            return false;
        }
        let (w, g) = (self.held, &GUNS[self.held]);
        if let Some(end) = self.until {
            if t == end {
                if self.reloading {
                    self.rounds[w] = g.magazine;
                }
                self.until = None;
            }
            return false;
        }
        if self.rounds[w] == 0 || (reload_press && self.rounds[w] < g.magazine) {
            (self.until, self.reloading) = (Some(t + g.reload_ticks), true);
            return false;
        }
        if !fire || t < self.next[w] {
            return false;
        }
        self.rounds[w] -= 1;
        self.next[w] = t + g.fire_ticks;
        true
    }
}

fn weapons(c: &mut Ctx, map: &Map, start: Vec3) {
    let mover = Mover::default();
    let step = |s: &MoveState, buttons: u16| mover.step(&map.world, s, &NetInput { buttons, ..NetInput::default() }, DT);
    for (w, g) in GUNS.iter().enumerate() {
        let w = w as u8;
        // fire held from a full magazine: a shot every fire_ticks, then the reload, then the next one
        let mut s = armed(map, start, w);
        let mut shots = Vec::new();
        for t in 0..g.magazine * g.fire_ticks + g.reload_ticks + 2 * g.fire_ticks {
            s = step(&s, BTN_FIRE);
            if s.flags & F_FIRED != 0 {
                shots.push(t);
            }
        }
        let mut want: Vec<u32> = (0..g.magazine).map(|k| k * g.fire_ticks).collect();
        let empty = (g.magazine - 1) * g.fire_ticks;
        want.push(empty + 1 + g.reload_ticks + 1);
        c.check(shots.len() > want.len() - 1 && shots[..want.len()] == want[..] && s.shots() as usize == shots.len(), || format!("{}: shots at {:?}, expected {:?} first; counter {}", g.name, &shots[..shots.len().min(24)], want, s.shots()));
        // R reloads a magazine that is not full, then it is full again
        let mut s = armed(map, start, w);
        let mut guns = s.guns();
        guns.rounds[w as usize] = g.magazine - 1;
        guns.put(&mut s);
        s = step(&s, BTN_RELOAD);
        let started = s.guns().reload() == g.reload_ticks;
        for _ in 0..g.reload_ticks {
            s = step(&s, BTN_RELOAD);
        }
        c.check(started && s.ammo() == g.magazine && s.reload() == 0, || format!("{}: reload: started {}, then {:?}", g.name, started, s.guns()));
        // the switch to it from another: in hand at once, the first shot SWITCH_TICKS + 1 ticks after the press
        let other = (w + 1) % WEAPONS as u8;
        let mut s = armed(map, start, other);
        let mut first = None;
        for t in 0..SWITCH_TICKS + 40 {
            s = step(&s, BTN_FIRE | want_weapon(w));
            c.check(s.guns().held == w && (s.guns().drawing() > 0) == (t < SWITCH_TICKS), || format!("{}: switch at tick {}: {:?}", g.name, t, s.guns()));
            if s.fired() && first.is_none() {
                first = Some(t);
            }
        }
        c.check(first == Some(SWITCH_TICKS + 1), || format!("{}: first shot {:?} ticks after asking for it", g.name, first));
        // fire, away and back at once: the cooldown went on, no shorter and no longer
        let mut s = armed(map, start, w);
        s = step(&s, BTN_FIRE);
        let fired = s.fired();
        let mut again = None;
        for t in 1..400u32 {
            let want = if t <= 2 { other } else { w };
            s = step(&s, BTN_FIRE | want_weapon(want));
            if s.fired() && again.is_none() {
                again = Some((t, s.guns().held));
            }
        }
        // (back asked for at tick 3)
        let expect = g.fire_ticks.max(3 + SWITCH_TICKS + 1);
        c.check(fired && again == Some((expect, w)), || format!("{}: fired again after away and back: {:?}, expected tick {}", g.name, again, expect));
        // a reload given up by a switch: the rounds stay as they were
        let mut s = armed(map, start, w);
        let mut guns = s.guns();
        guns.rounds[w as usize] = g.magazine - 1;
        guns.put(&mut s);
        s = step(&s, BTN_RELOAD);
        for _ in 0..g.reload_ticks - 1 {
            s = step(&s, 0);
        }
        s = step(&s, want_weapon(other));
        for _ in 0..SWITCH_TICKS + 2 {
            s = step(&s, 0);
        }
        c.check(s.guns().rounds[w as usize] == g.magazine - 1 && s.guns().held == other, || format!("{}: a reload given up: {:?}", g.name, s.guns()));
    }
    // random buttons against the book: every shot, weapon and round of every tick
    let mut rng = Rng::new(17);
    let mut same = true;
    let mut shots = [0u32; WEAPONS];
    for run in 0..c.n(40) {
        let mut s = armed(map, start, W_SPARK);
        let mut book = Book { held: 0, next: [0; WEAPONS], rounds: GUNS.map(|g| g.magazine), until: None, reloading: false };
        let (mut fire, mut want, mut prev) = (false, None, 0u16);
        for t in 0..3000u32 {
            if rng.f() < 0.02 {
                fire = !fire;
            }
            if rng.f() < 0.012 {
                want = Some(rng.below(WEAPONS));
            }
            let mut b = want.map_or(0, |w| want_weapon(w as u8));
            if fire {
                b |= BTN_FIRE;
            }
            if rng.f() < 0.01 {
                b |= BTN_RELOAD;
            }
            s = step(&s, b);
            let shot = book.tick(t, want, b & BTN_RELOAD != 0 && prev & BTN_RELOAD == 0, fire);
            prev = b;
            let g = s.guns();
            if shot {
                shots[book.held] += 1;
            }
            if s.fired() != shot || g.held as usize != book.held || g.rounds != book.rounds {
                same = c.check(false, || format!("run {} tick {}: fired {} against {}, {:?} against held {} rounds {:?}", run, t, s.fired(), shot, g, book.held, book.rounds));
                break;
            }
        }
        if !same {
            break;
        }
    }
    c.check(same && shots.iter().all(|n| *n > 20), || format!("the book of the weapons: {:?} shots", shots));
    c.note(&format!("random buttons against the weapons' book: {:?} shots of the four weapons, each in its tick", shots));
    // the Streuer's pattern: every pellet within the cone, spread over it (no two close, the middle of all near the
    // axis, half of them in the inner half of the area), another picture with every shot, the same for the same counter
    let (mut widest, mut closest, mut off) = (0.0f64, f64::INFINITY, 0.0f64);
    let mut inner = true;
    let mut other = true;
    for n in 0..=255u8 {
        let p: Vec<(f64, f64)> = (0..PELLETS).map(|k| pellet(n, k)).collect();
        let (mut x, mut y) = (0.0, 0.0);
        for (k, a) in p.iter().enumerate() {
            (x, y) = (x + a.0 / PELLETS as f64, y + a.1 / PELLETS as f64);
            let d = pellet_dir(0.7, -0.2, n, k);
            let axis = game::camera::basis(0.7, -0.2).0;
            let angle = physics::math::atan2(axis.cross(d).length(), axis.dot(d));
            widest = widest.max(angle);
            c.check((d.length() - 1.0).abs() < 1e-12, || format!("pellet {} of shot {} has length {}", k, n, d.length()));
            for b in &p[k + 1..] {
                closest = closest.min(Vec3::new(a.0 - b.0, a.1 - b.1, 0.0).length());
            }
        }
        off = off.max(Vec3::new(x, y, 0.0).length());
        inner &= p.iter().filter(|a| a.0 * a.0 + a.1 * a.1 < 0.5).count() == PELLETS / 2;
        other &= (0..PELLETS).all(|k| pellet(n, k) != pellet(n.wrapping_add(1), k));
    }
    let deg = 180.0 / core::f64::consts::PI;
    c.check(widest * deg < 5.0 && widest * deg > 4.5 && closest > 0.3 && off < 0.15 && inner && other, || {
        format!("the pattern: widest {:.2} degrees, the closest two {:.3} apart, the middle {:.3} off, half inside {}, another each shot {}", widest * deg, closest, off, inner, other)
    });
    c.note(&format!("the Streuer's pattern over 256 shots: up to {:.2} degrees off the view, two pellets at least {:.2} of the cone's radius apart", widest * deg, closest));
}
