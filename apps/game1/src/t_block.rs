// t_block -- the group "block": figures block each other (game1_core::crowd, Mover::step_among, the room's moves in id
// order, a free place beside an occupied spawn point), on a flat test field and on the three maps
//
//   pairs     on the test field: one runs at a standing one (stops at the contact, the other stays where it is), two run
//             at each other (both stop at the contact and stay there: no jitter), one passes a standing one 0.3 m off its
//             axis (slides around it), one runs at a standing one from 16 sides with 3 offsets; never inside each other
//   group     seven standing shoulder to shoulder, one runs at their middle from 12 sides: never inside one, nobody
//             pushed; a corridor of 1.8 m closed by two standing figures: no way through in 3 s of running, swerving
//             and jumping
//   heads     dropped onto a head (on its axis and off it, standing and crouched), pressing towards the axis with jump
//             held, or doing nothing: off it and on the floor within 40 ticks, never a jump from it, never inside it
//   spawns    every map with 16 bots, free-for-all and Team: the first placements and a round's start (two figures more
//             than spawn points, eight in a team of seven) put nobody within the gap of another (beside a spawn point),
//             everybody on the ground and out of the map
//   bots      16 bots two minutes on every map (20 s with --quick): never two inside each other, nobody in the map,
//             kills, the same twice; the 2-s windows in which a living bot moved less than 1 m (and of those the ones it
//             ended touching another figure), with and without blocking (MatchConfig::block), and the time of a tick
//   predict   over the simulated network: a client that runs at a standing figure again and again and slides along it
//             (clean link) is predicted exactly (every first prediction the server's, not one correction); two clients
//             that run at each other (clean link, typical weather): the corrections counted with their errors, every one
//             smoothed, and none without blocking (room and prediction) on the clean link
//
// The tolerance of "never inside": 2 mm (the controller stops 5 mm before a contact, the grid rounds by half a
// millimetre).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::net::client::{NetClient, Remote};
use game::net::input::NetInput;
use game::net::quant::{angle_q, axis_q};
use game::net::server::{RoomSim, ServerOptions};
use game::net::sim::Weather;
use game1_core::bot::Seen;
use game1_core::crowd::{gap, SPOT_GAP};
use game1_core::map::{fnv, Map, MaterialData, Marker, ModelData, PartData, FNV0, MAPS, PART_COLLIDE, PART_DRAW};
use game1_core::movement::{MoveState, Mover, F_JUMPED};
use game1_core::rules::*;
use game1_core::sim::{Event, Match, MatchConfig};
use physics::{Filter, Iso, Shape, Vec3};

use crate::local::Local;
use crate::t_match::place;
use crate::t_net::{compare, mismatches, record_first, seen_of, ticks_now};
use crate::{look_yaw, Ctx, Rng};

const DT: f64 = 1.0 / RATE as f64;
/// how far two figures may be inside each other and still count as touching only (m; see the module header)
const TOL: f64 = 0.002;
/// nearer than this counts as touching (m: the skin and the grid's rounding)
const TOUCH: f64 = 0.012;

fn quad(p: &mut PartData, c: [[f32; 3]; 4], n: [f32; 3]) {
    let b = p.positions.len() as u32;
    for v in c {
        p.positions.push(v);
        p.normals.push(n);
    }
    p.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
}

/// a flat test field: 40 x 40 m of floor at y = 0 and a corridor 1.8 m wide between two walls 3 m high (x = -0.9 and
/// 0.9, z = 10 to 18); one spawn point in the middle
pub fn field() -> Arc<Map> {
    let mut p = PartData { name: String::from("feld"), material: 0, flags: PART_DRAW | PART_COLLIDE, positions: Vec::new(), normals: Vec::new(), indices: Vec::new() };
    quad(&mut p, [[-20.0, 0.0, -20.0], [-20.0, 0.0, 20.0], [20.0, 0.0, 20.0], [20.0, 0.0, -20.0]], [0.0, 1.0, 0.0]);
    for x in [-0.9f32, 0.9] {
        quad(&mut p, [[x, 0.0, 10.0], [x, 3.0, 10.0], [x, 3.0, 18.0], [x, 0.0, 18.0]], [-x.signum(), 0.0, 0.0]);
    }
    let data = ModelData {
        name: String::from("testfeld"),
        materials: vec![MaterialData { name: String::from("grau"), color: [0.5; 3], flags: 0 }],
        parts: vec![p],
        markers: vec![Marker { name: String::from("spawn 0"), min: [-0.2, 0.0, -0.2], max: [0.2, 0.1, 0.2] }],
        links: Vec::new(),
    };
    match Map::new(data) {
        Ok(m) => Arc::new(m),
        Err(e) => panic!("the test field: {}", e),
    }
}

/// a room without bots on `map` with a player at each place (standing, settled for 20 ticks) -> the room, the ids, the tick
fn room(map: &Arc<Map>, at: &[Vec3]) -> (Match, Vec<u16>, u32) {
    let mut r = Match::new(MatchConfig { bot_fire: false, ..MatchConfig::default() }, map.clone());
    let ids: Vec<u16> = (0..at.len()).map(|k| r.join_player(&format!("F{}", k)).unwrap_or(0)).collect();
    for (id, p) in ids.iter().zip(at) {
        place(&mut r, *id, *p);
    }
    let mut t = 0;
    for _ in 0..20 {
        step(&mut r, &mut t, &ids, &[]);
    }
    (r, ids, t)
}

/// one tick: the figures of `ids` with these inputs, the others of them standing
fn step(r: &mut Match, t: &mut u32, ids: &[u16], inputs: &[(u16, NetInput)]) {
    *t += 1;
    let v: Vec<(u16, NetInput, bool)> = ids.iter().map(|id| (*id, inputs.iter().find(|x| x.0 == *id).map_or(NetInput::default(), |x| x.1), true)).collect();
    r.step(*t, DT, &v);
}

/// the least gap between two living figures of a room (negative: inside each other)
fn closest(r: &Match) -> f64 {
    let states: Vec<MoveState> = r.figures().values().map(|f| f.state).collect();
    crate::t_move::least_gap(r.mover(), &states)
}

/// the gap between two figures of a room
fn between(r: &Match, a: u16, b: u16) -> f64 {
    let (x, y) = (&r.figures()[&a].state, &r.figures()[&b].state);
    gap(r.mover(), x.feet(), x.crouched(), y.feet(), y.crouched())
}

/// running along `yaw` (with BTN_* buttons)
fn run(yaw: f64, buttons: u16) -> NetInput {
    NetInput { buttons, move_z: axis_q(1.0), yaw: angle_q(yaw), ..NetInput::default() }
}

/// the yaw from a to b
fn towards(a: Vec3, b: Vec3) -> f64 {
    look_yaw(b.x - a.x, b.z - a.z)
}

pub fn run_group(c: &mut Ctx) {
    let field = field();
    pairs(c, &field);
    group(c, &field);
    heads(c, &field);
    spawns(c);
    bots(c);
    predict(c, &field);
}

fn pairs(c: &mut Ctx, field: &Arc<Map>) {
    // A runs at B, who stands
    let (mut r, ids, mut t) = room(field, &[Vec3::new(0.0, 0.0, -4.0), Vec3::new(0.0, 0.0, 0.0)]);
    let (a, b) = (ids[0], ids[1]);
    let b0 = r.figures()[&b].state.pos;
    let mut low = f64::INFINITY;
    for _ in 0..60 {
        step(&mut r, &mut t, &ids, &[(a, run(core::f64::consts::PI, 0))]);
        low = low.min(closest(&r));
    }
    let (g, v) = (between(&r, a, b), r.figures()[&a].state.velocity());
    c.check(low >= -TOL && g < TOUCH && v.z.abs() < 0.05 && r.figures()[&b].state.pos == b0, || format!("at a standing one: the least gap {:.4}, at the end {:.4} m, velocity {:?}, B moved {}", low, g, v, r.figures()[&b].state.pos != b0));
    c.note(&format!("one runs at a standing one: it stops {:.1} mm from it (the controller's skin is 5 mm), the other stays", g * 1000.0));
    // both run at each other: both stop at the contact and stay there
    let (mut r, ids, mut t) = room(field, &[Vec3::new(0.0, 0.0, -4.0), Vec3::new(0.0, 0.0, 2.0)]);
    let (a, b) = (ids[0], ids[1]);
    let mut low = f64::INFINITY;
    let mut at50 = ([0; 3], [0; 3]);
    for k in 0..90 {
        step(&mut r, &mut t, &ids, &[(a, run(core::f64::consts::PI, 0)), (b, run(0.0, 0))]);
        low = low.min(closest(&r));
        if k == 59 {
            at50 = (r.figures()[&a].state.pos, r.figures()[&b].state.pos);
        }
    }
    let g = between(&r, a, b);
    let still = at50 == (r.figures()[&a].state.pos, r.figures()[&b].state.pos);
    c.check(low >= -TOL && g < TOUCH && still, || format!("head on: the least gap {:.4}, at the end {:.4} m, the same places over the last 30 ticks {}", low, g, still));
    // A passes B 0.3 m off its axis: it slides around and goes on
    let (mut r, ids, mut t) = room(field, &[Vec3::new(0.3, 0.0, -4.0), Vec3::new(0.0, 0.0, 0.0)]);
    let (a, b) = (ids[0], ids[1]);
    let mut low = f64::INFINITY;
    for _ in 0..90 {
        step(&mut r, &mut t, &ids, &[(a, run(core::f64::consts::PI, 0))]);
        low = low.min(between(&r, a, b));
    }
    let p = r.figures()[&a].state.feet();
    c.check(low >= -TOL && low < TOUCH && p.z > 2.0 && p.x > 0.6, || format!("passing 0.3 m off the axis: the least gap {:.4}, at the end {:?}", low, p));
    // from 16 sides with 3 offsets: never inside, it touches, B stays
    let (mut bad, mut touched) = (0, 0);
    for k in 0..16 {
        let th = k as f64 * core::f64::consts::PI / 8.0;
        let (s, co) = (physics::math::sin(th), physics::math::cos(th));
        for off in [0.0, 0.25, 0.5] {
            let from = Vec3::new(3.0 * s + off * co, 0.0, 3.0 * co - off * s);
            let (mut r, ids, mut t) = room(field, &[from, Vec3::ZERO]);
            let (a, b) = (ids[0], ids[1]);
            let b0 = r.figures()[&b].state.pos;
            let i = run(towards(from, from - Vec3::new(s, 0.0, co)), 0);
            let mut low = f64::INFINITY;
            for _ in 0..50 {
                step(&mut r, &mut t, &ids, &[(a, i)]);
                low = low.min(between(&r, a, b));
            }
            touched += (low < TOUCH) as u32;
            bad += (low < -TOL || r.figures()[&b].state.pos != b0) as u32;
        }
    }
    c.check(bad == 0 && touched == 48, || format!("from 16 sides: {} inside or pushing, {} of 48 touched", bad, touched));
}

fn group(c: &mut Ctx, field: &Arc<Map>) {
    // seven shoulder to shoulder around (0, 0, -6): the middle and six at 0.81 m
    let mid = Vec3::new(0.0, 0.0, -6.0);
    let mut at = vec![mid];
    for k in 0..6 {
        let th = k as f64 * core::f64::consts::PI / 3.0;
        at.push(mid + Vec3::new(0.81 * physics::math::sin(th), 0.0, 0.81 * physics::math::cos(th)));
    }
    let (mut bad, mut touched, mut least) = (0, 0, f64::INFINITY);
    for k in 0..12 {
        let th = (k as f64 + 0.5) * core::f64::consts::PI / 6.0;
        let from = mid + Vec3::new(4.0 * physics::math::sin(th), 0.0, 4.0 * physics::math::cos(th));
        let mut places = vec![from];
        places.extend_from_slice(&at);
        let (mut r, ids, mut t) = room(field, &places);
        let before: Vec<[i32; 3]> = ids[1..].iter().map(|id| r.figures()[id].state.pos).collect();
        let i = run(towards(from, mid), 0);
        let mut low = f64::INFINITY;
        for _ in 0..90 {
            step(&mut r, &mut t, &ids, &[(ids[0], i)]);
            low = low.min(closest(&r));
        }
        let after: Vec<[i32; 3]> = ids[1..].iter().map(|id| r.figures()[id].state.pos).collect();
        let near = ids[1..].iter().map(|id| between(&r, ids[0], *id)).fold(f64::INFINITY, f64::min);
        touched += (near < 0.05) as u32;
        bad += (low < -TOL || before != after) as u32;
        least = least.min(low);
    }
    c.check(bad == 0 && touched == 12, || format!("a group of seven: {} runs inside one or pushing, {} of 12 at the group in the end", bad, touched));
    // a corridor of 1.8 m closed by two at z = 14: no way through
    let (mut r, ids, mut t) = room(field, &[Vec3::new(0.0, 0.0, 11.0), Vec3::new(-0.45, 0.0, 14.0), Vec3::new(0.45, 0.0, 14.0)]);
    let before: Vec<[i32; 3]> = ids[1..].iter().map(|id| r.figures()[id].state.pos).collect();
    let mut rng = Rng::new(5);
    let (mut far, mut low, mut x) = (0.0f64, f64::INFINITY, 0.0);
    for k in 0..180 {
        if k % 12 == 0 {
            x = rng.range(-1.0, 1.0);
        }
        let jump = if rng.f() < 0.1 { BTN_JUMP } else { 0 };
        let i = NetInput { buttons: jump, move_z: axis_q(1.0), move_x: axis_q(x), yaw: angle_q(core::f64::consts::PI), ..NetInput::default() };
        step(&mut r, &mut t, &ids, &[(ids[0], i)]);
        far = far.max(r.figures()[&ids[0]].state.feet().z);
        low = low.min(closest(&r));
    }
    let after: Vec<[i32; 3]> = ids[1..].iter().map(|id| r.figures()[id].state.pos).collect();
    c.check(far < 14.0 - 0.5 && low >= -TOL && before == after, || format!("the closed corridor: got to z {:.3} (the two stand at 14), the least gap {:.4}, they moved {}", far, low, before != after));
    c.note(&format!("a group of seven run at from 12 sides: never nearer than {:.1} mm; a corridor closed by two: 3 s of running and jumping got to {:.2} m before them", least * 1000.0, 14.0 - far));
}

fn heads(c: &mut Ctx, field: &Arc<Map>) {
    let mover = Mover::default();
    let p = Vec3::new(5.0, 0.0, 0.0);
    let mut line = String::new();
    for crouched in [false, true] {
        for off in [0.0, 0.15, 0.35] {
            for press in [true, false] {
                let (mut r, ids, mut t) = room(field, &[Vec3::new(5.0, 0.0, -6.0), p]);
                let (a, b) = (ids[0], ids[1]);
                let hold = NetInput { buttons: if crouched { BTN_CROUCH } else { 0 }, ..NetInput::default() };
                for _ in 0..10 {
                    step(&mut r, &mut t, &ids, &[(b, hold)]);
                }
                let top = r.figures()[&b].state.feet().y + mover.height(crouched);
                place(&mut r, a, p + Vec3::new(off, top - p.y + 0.1, 0.0));
                let b0 = r.figures()[&b].state.pos;
                let (mut low, mut on, mut jumped, mut floor) = (f64::INFINITY, 0, 0, None);
                for k in 0..90 {
                    // (pressing: towards the axis, jump held; else nothing)
                    let me = r.figures()[&a].state.feet();
                    let i = if press { run(towards(me, p), BTN_JUMP) } else { NetInput::default() };
                    step(&mut r, &mut t, &ids, &[(a, i), (b, hold)]);
                    let s = r.figures()[&a].state;
                    low = low.min(between(&r, a, b));
                    let high = s.feet().y > 0.5;
                    on += (high && s.grounded()) as u32;
                    jumped += (high && s.flags & F_JUMPED != 0) as u32;
                    if floor.is_none() && !high && s.grounded() {
                        floor = Some(k + 1);
                    }
                }
                c.check(low >= -TOL && jumped == 0 && floor.is_some_and(|k| k <= 40) && r.figures()[&b].state.pos == b0, || {
                    format!("onto a {} head {} m off its axis{}: the least gap {:.4}, {} ticks on it, {} jumps from it, on the floor after {:?} ticks", if crouched { "crouched" } else { "standing" }, off, if press { ", pressing" } else { "" }, low, on, jumped, floor)
                });
                if press {
                    line += &format!(" {} {} m: {} ticks on it, on the floor after {:?};", if crouched { "crouched" } else { "standing" }, off, on, floor.unwrap_or(0));
                }
            }
        }
    }
    c.note(&format!("dropped onto a head, pressing towards its axis with jump held:{}", line));
}

/// whether a figure's capsule is in the map (deeper than 2 mm, as the group "match" counts)
fn in_map(map: &Map, mover: &Mover, s: &MoveState) -> bool {
    let r = mover.ctrl.params().radius - 0.002;
    let half = 0.5 * mover.height(s.crouched()) - mover.ctrl.params().radius;
    let mut hits = Vec::new();
    map.world.overlap(&Shape::capsule(half, r), &Iso::at(mover.centre(s)), &Filter::ALL, &mut hits);
    !hits.is_empty()
}

/// whether a figure has no ground within 0.5 m under its feet
fn no_ground(map: &Map, s: &MoveState) -> bool {
    map.world.ray_cast(s.feet() + Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.0, -1.0, 0.0), 0.55, &Filter::ALL).is_none()
}

fn spawns(c: &mut Ctx) {
    let mover = Mover::default();
    let mut line = String::new();
    for info in MAPS {
        let Some(map) = game1_core::map::load(info.id) else { continue };
        for mode in [MODE_FFA, MODE_TEAM] {
            let mut r = Match::new(MatchConfig { bots: 16, bot_fire: false, mode, map: info.id, seed: 3, ..MatchConfig::default() }, map.clone());
            // the first placements (as the room was made), then a round's start (everybody placed anew)
            let mut worst = f64::INFINITY;
            let mut wrong = 0;
            let mut beside = 0;
            let mut t = 0u32;
            for round in 0..2 {
                if round == 1 {
                    t += 1;
                    r.step(t, DT, &[]);
                    r.set_record(true);
                    r.end_round();
                    r.room_mut().start_at = t + 1;
                    t += 1;
                    r.step(t, DT, &[]);
                }
                let placed: Vec<MoveState> = r.figures().values().map(|f| MoveState::at(f.was)).collect();
                worst = worst.min(crate::t_move::least_gap(&mover, &placed));
                wrong += placed.iter().filter(|s| in_map(&map, &mover, s) || no_ground(&map, s)).count();
                beside += placed.iter().filter(|s| !map.spawns.iter().any(|sp| game::net::quant::vec_q(sp.feet) == s.pos)).count();
            }
            let starts = r.take_events().iter().filter(|e| matches!(e, Event::Spawn { .. })).count();
            let name = if mode == MODE_TEAM { "Team" } else { "free-for-all" };
            c.check(worst >= SPOT_GAP - TOL && wrong == 0 && beside >= 4 && starts == 16, || format!("{} {}: the least gap after a placement {:.4} m, {} in the map or without ground, {} beside a spawn point, {} placements at the round's start", info.name, name, worst, wrong, beside, starts));
            line += &format!(" {} {}: {} of 32 beside a spawn point, the least gap {:.2} m;", info.name, name, beside, worst);
        }
    }
    c.note(&format!("16 bots placed at the start and at a round's start:{}", line));
}

/// 16 bots for `ticks` ticks on `map` -> (the checksum, the least gap, figures in the map counted every 30 ticks, the
/// 2-s windows in which a living bot moved less than 1 m (and of those the ones it ended touching another figure), kills)
fn bot_run(map: &Arc<Map>, id: u8, block: bool, ticks: u32) -> (u64, f64, u32, (u32, u32), u64) {
    let mut r = Match::new(MatchConfig { bots: 16, seed: 11, map: id, block, ..MatchConfig::default() }, map.clone());
    let mover = Mover::default();
    let (mut h, mut low, mut inside, mut still, mut stuck) = (FNV0, f64::INFINITY, 0, 0, 0);
    let mut window: BTreeMap<u16, (Vec3, i32)> = BTreeMap::new();
    for t in 1..=ticks {
        r.step(t, DT, &[]);
        for (fid, f) in r.figures() {
            h = fnv(h, &fid.to_le_bytes());
            h = crate::t_move::fold(h, &f.state);
        }
        low = low.min(closest(&r));
        if t % 30 == 0 {
            inside += r.figures().values().filter(|f| !f.state.dead() && in_map(map, &mover, &f.state)).count() as u32;
        }
        if t % 120 == 0 {
            for (fid, f) in r.figures() {
                if let Some((p, deaths)) = window.get(fid) {
                    if !f.state.dead() && f.deaths == *deaths && (f.state.feet() - *p).length() < 1.0 {
                        still += 1;
                        let s = &f.state;
                        stuck += r.figures().iter().any(|(o, x)| o != fid && !x.state.dead() && gap(&mover, s.feet(), s.crouched(), x.state.feet(), x.state.crouched()) < 0.05) as u32;
                    }
                }
            }
            window = r.figures().iter().filter(|(_, f)| !f.state.dead()).map(|(fid, f)| (*fid, (f.state.feet(), f.deaths))).collect();
        }
    }
    (h, low, inside, (still, stuck), r.stats().kills)
}

fn bots(c: &mut Ctx) {
    let ticks = if c.quick { 1200 } else { 7200 };
    let mut line = String::new();
    for info in MAPS {
        let Some(map) = game1_core::map::load(info.id) else { continue };
        let t0 = plat::time_us();
        let (_, low, inside, (still, stuck), kills) = bot_run(&map, info.id, true, ticks);
        let t1 = plat::time_us();
        let (_, _, _, (still_ref, _), kills_ref) = bot_run(&map, info.id, false, ticks);
        let t2 = plat::time_us();
        let per_tick = |us: u64| us as f64 / ticks as f64;
        let (h1, ..) = bot_run(&map, info.id, true, 600);
        let (h2, ..) = bot_run(&map, info.id, true, 600);
        let windows = 16 * (ticks / 120 - 1);
        c.check(low >= -TOL && inside == 0 && kills > 0 && h1 == h2, || format!("{}: 16 bots blocking each other: the least gap {:.4}, {} times in the map, {} kills, the same twice {}", info.name, low, inside, kills, h1 == h2));
        // (a measurement: bots that hang on each other in a narrow place; a bound far above what was measured)
        c.check(still <= 3 * still_ref + windows / 20, || format!("{}: {} of {} windows of 2 s in which a living bot moved less than 1 m (without blocking {})", info.name, still, windows, still_ref));
        line += &format!(" {}: {} of {} ({} of them touching another figure; without blocking {}), {} kills ({}), the least gap {:.1} mm, {:.0} us a tick ({:.0});", info.name, still, windows, stuck, still_ref, kills, kills_ref, low * 1000.0, per_tick(t1 - t0), per_tick(t2 - t1));
    }
    c.note(&format!("16 bots, {} s, windows of 2 s in which a living bot moved less than 1 m:{}", ticks / RATE, line));
}

/// client k's input in the predicted runs: run at the other figure (where it sees it) at an angle that changes every 45
/// ticks, every eighth time away from it; nearer than 3.5 m only (else straight back)
fn dance(c: &NetClient<Mover>, mover: &Mover, rem: &mut Vec<Remote>, seen: &mut Vec<Seen>, still: bool) -> NetInput {
    let Some(own) = c.predicted().filter(|_| c.predictor().known() && !still) else { return NetInput::default() };
    seen_of(c, mover, rem, seen);
    let Some(o) = seen.first() else { return NetInput::default() };
    let me = own.feet();
    let to = towards(me, o.centre);
    let phase = (c.tick() / 45) % 8;
    let deg = core::f64::consts::PI / 180.0;
    let far = Vec3::new(o.centre.x - me.x, 0.0, o.centre.z - me.z).length() > 3.5;
    let (yaw, z) = match phase {
        _ if far => (to, 1.0),
        7 => (to, -1.0),
        k => (to + [0.0, 25.0, -25.0, 50.0, -50.0, 75.0, -75.0][k as usize] * deg, 1.0),
    };
    NetInput { move_z: axis_q(z), yaw: angle_q(yaw), ..NetInput::default() }
}

/// what a predicted run counted
#[derive(Default)]
struct Run {
    /// first predictions compared, different
    n: u64,
    bad: u64,
    corrections: u64,
    /// the ticks A touched B on the server
    contact: u32,
    /// the error of the corrections (m): the mean, the largest
    mean: f64,
    max: f64,
    /// how far the drawn figure moved at a correction (m; smoothed: nothing), corrections that snapped
    moved: f64,
    snapped: u64,
}

/// two clients on the test field, A at (0, 0, -3) and B at (0, 0, 0), in weather `w`: A runs at B, B stands (`moving`:
/// B runs at A too), `secs` seconds; `block`: the room and the prediction block
fn predicted(field: &Arc<Map>, moving: bool, block: bool, w: Weather, secs: u64) -> Run {
    let mut l = Local::new(9, ServerOptions::default(), MatchConfig { block, ..MatchConfig::default() }, field.clone());
    l.tick_log = Some(BTreeMap::new());
    l.add_client("A", false, w, 0);
    l.add_client("B", false, w, 100);
    for _ in 0..2500 {
        l.step_ms(&mut |_, _| NetInput::default());
    }
    let ids = [l.clients[0].client.own_id(), l.clients[1].client.own_id()];
    if let Some(m) = l.room_match_mut() {
        for (id, at) in ids.iter().zip([Vec3::new(0.0, 0.0, -3.0), Vec3::ZERO]) {
            if let Some(f) = m.figures_mut().get_mut(id) {
                f.state = MoveState::at(at);
            }
        }
    }
    for _ in 0..1000 {
        l.step_ms(&mut |_, _| NetInput::default());
    }
    let (m0, from) = (mismatches(&l), ticks_now(&l));
    let (moved0, snapped0) = (l.at_correction.len(), l.snapped);
    let mover = Mover::default();
    let (mut rem, mut seen) = (Vec::new(), Vec::new());
    let mut first = BTreeMap::new();
    for _ in 0..secs * 1000 {
        let st = l.step_ms(&mut |k, cl| dance(cl, &mover, &mut rem, &mut seen, k == 1 && !moving));
        record_first(&l, &st, &mut first);
    }
    let (n, bad, _) = compare(&l, &first, &from);
    let corrections: u64 = mismatches(&l).iter().zip(&m0).map(|(a, b)| a - b).sum();
    let errors: Vec<f64> = l.clients.iter().zip(&m0).flat_map(|(c, m)| c.client.predictor().stats().errors.iter().skip(*m as usize).map(|e| *e as f64)).collect();
    let mean = errors.iter().sum::<f64>() / errors.len().max(1) as f64;
    let max = errors.iter().fold(0.0f64, |a, b| a.max(*b));
    let moved = l.at_correction[moved0..].iter().fold(0.0f64, |a, b| a.max(*b));
    let mut contact = 0;
    if let Some(log) = &l.tick_log {
        let start = from.values().copied().min().unwrap_or(0);
        for ((id, t), s) in log.range((ids[0], start)..(ids[0], u32::MAX)) {
            if let Some(o) = log.get(&(ids[1], *t)) {
                contact += (*id == ids[0] && gap(&mover, s.feet(), s.crouched(), o.feet(), o.crouched()) < TOUCH) as u32;
            }
        }
    }
    Run { n, bad, corrections, contact, mean, max, moved, snapped: l.snapped - snapped0 }
}

fn predict(c: &mut Ctx, field: &Arc<Map>) {
    let secs = if c.quick { 4 } else { 12 };
    let r = predicted(field, false, true, Weather::CLEAR, secs);
    c.check(r.n > 200 && r.bad == 0 && r.corrections == 0 && r.contact > 60, || format!("at a standing figure: {} first predictions, {} different, {} corrections, {} ticks in contact", r.n, r.bad, r.corrections, r.contact));
    c.note(&format!("a client runs at a standing figure and slides along it, {} s on a clean link: {} first predictions compared, {} different, {} corrections; {} ticks in contact", secs, r.n, r.bad, r.corrections, r.contact));
    // two that run at each other: corrections (smoothed: the drawn figure does not move at one), none without blocking
    let per_min = |r: &Run| r.corrections as f64 / 2.0 / (secs as f64 / 60.0);
    for w in [Weather::CLEAR, Weather::TYPICAL] {
        let r = predicted(field, true, true, w, secs);
        let r0 = predicted(field, true, false, w, secs);
        let clear = w == Weather::CLEAR;
        c.check(r.n > 200 && r.contact > 30 && r.moved < 1e-9 && r.snapped == 0 && (!clear || (r0.bad == 0 && r0.corrections == 0)), || {
            format!("two running at each other ({}): {} first predictions, {} different, {} corrections, {} ticks in contact, the drawn figure moved {:.2e} m at one, {} snapped; without blocking {} different, {} corrections", if clear { "clear" } else { "typical" }, r.n, r.bad, r.corrections, r.contact, r.moved, r.snapped, r0.bad, r0.corrections)
        });
        c.note(&format!(
            "two clients run at each other, {} s, {}: {} first predictions compared, {} different, {} corrections ({:.0} a minute per client; error {:.0} mm on the average, {:.0} at most; all smoothed), {} ticks in contact; without blocking (room and prediction) {} different, {} corrections ({:.0} a minute)",
            secs,
            if clear { "clean link" } else { "typical weather" },
            r.n,
            r.bad,
            r.corrections,
            per_min(&r),
            r.mean * 1000.0,
            r.max * 1000.0,
            r.contact,
            r0.bad,
            r0.corrections,
            per_min(&r0)
        ));
    }
}
