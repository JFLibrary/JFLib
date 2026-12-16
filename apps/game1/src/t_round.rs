// t_round -- the group "round": the rounds, the modes and the teams of a room (game1_core::sim::Match, round.rs),
// without a network and over game::net's simulated network (local.rs).  The references are written out here: the
// kills counted from the room's events, the ticks of the schedule, Mover::step with the neutral input, a spawn point
// found by its own loop, angles to every figure, a game without the room entity.
//
//   schedule   the room entity there and back, still(t) and map_at(t) at their edges (also across the wrap of u32), the
//              choice's three bytes, the neutral input
//   limits     free-for-all: a round ends with the 20th kill, in Team with the team's 40th, and at the time limit (a draw,
//              a leader) in both; kills count for the team, one's own end does not; the end phase: a shot does nothing,
//              from still_from every input is the neutral one (against Mover::step with it: the view turns, nothing else),
//              no shot; the next round: scores 0, full health and magazines, everybody (the dead too) at a spawn point
//   teams      through joins and leaves with bots: even (a bot goes over when it must), a bot makes room for a player of
//              the team that needs it and comes back when it leaves; no damage between team mates with every weapon, the
//              pellets and a burst, a shot and a shell pass a team mate and hit the enemy behind it, the damage to the
//              other team as in free-for-all, no hit for the hit marker; sixteen bots in Team never aim at a team mate;
//              spawn points of the own team, the one farthest from the enemies and not where a team mate stands, all of
//              them on a map without the team's
//   choice     only the creator, only in the setup phase, once; a map the room lacks, a mode or a difficulty the game
//              lacks, the two bytes of protocol 4: refused; without a choice the defaults; round 1 on the chosen map in the
//              chosen mode with the chosen difficulty (every bot's Skill, a bot's tenths on a player), the teams dealt
//   network    the creator chooses a mirrored Werft, Team and Schwer; a map switch and three round starts (the choice, the kill
//              limit's way, the time limit) on a clean line: every first prediction outside the ticks a placement takes
//              to arrive equals the server's, the only corrections are the placements, none in the frozen end phase
//              (but next to another figure that moves, t_net::near_other: counted apart, since figures block); a
//              late joiner (typical weather) learns mode, map, phase, schedule, scores, the winner and the difficulty; the practice's HUD,
//              scoreboard and picture in Team
//   sizes      snapshots with 16 figures in Team and free-for-all against the same game without the room entity and the
//              team bits (what the snapshots carried before the rounds), and the largest snapshot of a session

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::net::client::NetClient;
use game::net::input::NetInput;
use game::net::predict::Movement;
use game::net::quant::{angle_q, axis_q, pitch_q, vec_q};
use game::net::server::{RoomEvent, RoomSim, ServerOptions};
use game::net::sim::Weather;
use game::net::snapshot::{full_bits, tick_diff, Snapshot};
use game::net::NetEvent;
use game1_core::bot::Skill;
use game1_core::guns::Guns;
use game1_core::map::{Map, SIDE_ANY, SIDE_BLUE, SIDE_RED};
use game1_core::movement::{MoveState, Mover};
use game1_core::round::{neutral, MapSet, Room, Setup};
use game1_core::rules::*;
use game1_core::sim::{Event, Match, MatchConfig};
use physics::Vec3;

use crate::local::Local;
use crate::play::Play;
use crate::t_match::{duel, input_at, place, place_with};
use crate::t_net::{near_other, Drivers};
use crate::{look_yaw, Ctx, Rng};

const DT: f64 = 1.0 / RATE as f64;

pub fn run(c: &mut Ctx) {
    let werft = game1_core::map::werft();
    schedule(c);
    limits(c, &werft);
    balance(c, &werft);
    friendly(c, &werft);
    bots(c, &werft);
    spawns(c, &werft);
    choice(c, &werft);
    network(c, &werft);
    late_joiners(c, &werft);
    practice(c, &werft);
    sizes(c, &werft);
}

/// the Werft changed: mirrored (x -> -x) or not, lifted by `lift` metres, each spawn point's team by the side of the yard it
/// stands on (`side` of its x: "rot", "blau" or "")
pub fn variant(map: &Map, mirror: bool, lift: f32, side: impl Fn(f64) -> &'static str) -> Option<Arc<Map>> {
    let mut d = map.data.clone();
    for p in d.parts.iter_mut() {
        for v in p.positions.iter_mut() {
            v[1] += lift;
        }
    }
    for m in d.markers.iter_mut() {
        m.min[1] += lift;
        m.max[1] += lift;
    }
    if mirror {
        for p in d.parts.iter_mut() {
            for v in p.positions.iter_mut() {
                v[0] = -v[0];
            }
            for n in p.normals.iter_mut() {
                n[0] = -n[0];
            }
            // (the winding turns with the mirror: the normals stay outside)
            for t in p.indices.chunks_mut(3) {
                t.swap(1, 2);
            }
        }
        for m in d.markers.iter_mut() {
            let (lo, hi) = (-m.max[0], -m.min[0]);
            m.min[0] = lo;
            m.max[0] = hi;
        }
    }
    for m in d.markers.iter_mut().filter(|m| m.kind() == "spawn") {
        // (yaw 0 looks along -Z: the mirror turns it the other way)
        let yaw = if mirror { -m.arg() } else { m.arg() };
        let tag = side(m.foot().x);
        m.name = if tag.is_empty() { format!("spawn {}", yaw) } else { format!("spawn {} {}", yaw, tag) };
    }
    Map::new(d).ok().map(Arc::new)
}

/// a bot's or a player's view at a point from its eye: the input's yaw and pitch
fn aim(mover: &Mover, s: &MoveState, at: Vec3) -> (f64, f64) {
    let d = at - mover.eye(s);
    (look_yaw(d.x, d.z), physics::math::atan2(d.y, Vec3::new(d.x, 0.0, d.z).length()))
}

fn schedule(c: &mut Ctx) {
    let mut rng = Rng::new(3);
    let mut bad = 0;
    for _ in 0..c.n(2000) {
        let mut u = || rng.next_u64() as u32;
        let r = Room {
            mode: (u() % 2) as u8,
            map: u() as u8,
            phase: (u() % 3) as u8,
            round: u(),
            began: u(),
            until: u(),
            still_from: u(),
            start_at: u(),
            red: (u() % 2000) as i32 - 50,
            blue: (u() % 2000) as i32 - 50,
            winner: u() as u16,
            next: Setup { map: u() as u8, mode: (u() % 2) as u8, difficulty: (u() % 3) as u8 },
            limit: (u() % 100) as i32,
            difficulty: (u() % 3) as u8,
        };
        bad += (Room::of(&r.state()) != Some(r)) as u32;
    }
    c.check(bad == 0, || format!("{} room states did not come back from their entity", bad));
    // the schedule at its edges, also where the ticks wrap
    for base in [5u32, u32::MAX - 3] {
        let r = Room { map: 1, still_from: base, start_at: base.wrapping_add(10), next: Setup { map: 2, mode: MODE_TEAM, ..Setup::default() }, ..Room::default() };
        let still: Vec<bool> = [-1i32, 0, 9, 10].iter().map(|d| r.still(base.wrapping_add(*d as u32))).collect();
        let maps: Vec<u8> = [-1i32, 9, 10, 400].iter().map(|d| r.map_at(base.wrapping_add(*d as u32))).collect();
        c.check(still == [false, true, true, false] && maps == [1, 1, 2, 2], || format!("from {}: still {:?}, maps {:?}", base, still, maps));
    }
    c.check(!Room::default().still(0) && !Room::default().still(123_456) && Room::default().map_at(99) == 0, || "a room before its first tick stands still".into());
    for d in 0..DIFFICULTIES as u8 {
        let s = Setup { map: 7, mode: MODE_TEAM, difficulty: d };
        c.check(Setup::decode(&s.encode()) == Some(s) && s.encode() == [7, MODE_TEAM, d], || format!("the choice's bytes: {:?}", s.encode()));
    }
    let bad: [&[u8]; 5] = [&[1], &[1, 1], &[1, MODES as u8, 1], &[1, 1, DIFFICULTIES as u8], &[1, 1, 1, 1]];
    c.check(bad.iter().all(|b| Setup::decode(b).is_none()), || "the choice's bytes: one, two (protocol 4), an unknown mode or difficulty, four".into());
    c.check(Room::default().difficulty == DIFF_MEDIUM && Room::default().next == Setup::default(), || format!("a room's defaults: {:?}", Room::default()));
    let i = NetInput { buttons: 0xffff, move_x: 127, move_z: -127, yaw: 1234, pitch: -55, view: 99 };
    c.check(neutral(i) == NetInput { yaw: 1234, pitch: -55, view: 99, ..NetInput::default() }, || format!("neutral: {:?}", neutral(i)));
}

/// one step of a room with these inputs (the others without any)
fn step(r: &mut Match, tick: &mut u32, inputs: &[(u16, NetInput)]) -> Vec<Event> {
    *tick += 1;
    let v: Vec<(u16, NetInput, bool)> = inputs.iter().map(|(id, i)| (*id, *i, true)).collect();
    r.step(*tick, DT, &v);
    r.take_events()
}

/// a until the round's time runs out (exclusive of its last tick) -> the events
fn run_until(r: &mut Match, tick: &mut u32, until: u32, inputs: &[(u16, NetInput)]) -> Vec<Event> {
    let mut ev = Vec::new();
    while tick_diff(tick.wrapping_add(1), until) < 0 {
        ev.extend(step(r, tick, inputs));
    }
    ev
}

/// A ends B with one head shot of the Praezisionsgewehr from 9 m -> the events
fn head_shot(r: &mut Match, tick: &mut u32, a: u16, b: u16) -> Vec<Event> {
    let mover = Mover::default();
    let (pa, pb) = (Vec3::new(-10.5, 0.0, 8.0), Vec3::new(-10.5, 0.0, 17.0));
    place_with(r, a, pa, W_RIFLE);
    place(r, b, pb);
    let (y, p) = aim(&mover, &r.figures()[&a].state, pb + Vec3::new(0.0, 1.62, 0.0));
    step(r, tick, &[(a, input_at(y, p, BTN_FIRE | want_weapon(W_RIFLE))), (b, NetInput::default())])
}

fn round_of(ev: &[Event]) -> Option<(u32, u16, bool)> {
    ev.iter().find_map(|e| if let Event::Round { tick, winner, by_time, .. } = e { Some((*tick, *winner, *by_time)) } else { None })
}

/// every figure at the start of a round: scores 0, full, alive, at a spawn point (its feet at the start of the tick)
fn fresh(c: &mut Ctx, r: &Match, what: &str) {
    for (id, f) in r.figures() {
        let g = f.state.guns();
        let at = r.map().spawns.iter().any(|s| vec_q(s.feet) == vec_q(f.was));
        c.check(f.kills == 0 && f.deaths == 0 && f.health == HEALTH && !f.state.dead() && g == Guns { shots: g.shots, ..Guns::full(g.held) } && at, || format!("{}: figure {} at the round's start: {:?}, kills {} deaths {} health {}, at a spawn point {}", what, id, g, f.kills, f.deaths, f.health, at));
    }
}

fn limits(c: &mut Ctx, werft: &Arc<Map>) {
    let mover = Mover::default();
    let still = NetInput::default();
    // free-for-all: A ends B again and again, the 20th kill ends the round
    let mut r = Match::new(MatchConfig::default(), werft.clone());
    r.set_record(true);
    let (a, b) = (r.join_player("A").unwrap_or(0), r.join_player("B").unwrap_or(0));
    let mut tick = 0u32;
    for _ in 0..10 {
        step(&mut r, &mut tick, &[(a, still), (b, still)]);
    }
    let began = r.room().began;
    c.check(r.room().phase == PHASE_PLAY && r.room().round == 1 && r.room().until == began + ROUND_TICKS && r.room().limit == KILL_LIMIT[0], || format!("round 1: {:?}", r.room()));
    let (mut kills, mut end) = (0, None);
    for _ in 0..40 {
        let ev = head_shot(&mut r, &mut tick, a, b);
        kills += ev.iter().filter(|e| matches!(e, Event::Kill { killer, victim, .. } if *killer == a && *victim == b)).count() as i32;
        if let Some(x) = round_of(&ev) {
            end = Some((x, kills));
            break;
        }
    }
    let room = *r.room();
    c.check(end == Some(((tick, a, false), KILL_LIMIT[0])), || format!("free-for-all: the round ended {:?}, expected with kill {} in tick {}", end, KILL_LIMIT[0], tick));
    c.check(room.phase == PHASE_END && room.winner == a && room.still_from == tick + ROUND_LEAD && room.start_at == tick + END_TICKS && room.until == room.start_at, || format!("the end: {:?} (tick {})", room, tick));
    // before the figures stand still: a shot does nothing (B stands there anew, full)
    let k = r.figures()[&a].kills;
    let ev = head_shot(&mut r, &mut tick, a, b);
    let shot = ev.iter().any(|e| matches!(e, Event::Shot { shooter, .. } if *shooter == a));
    c.check(shot && r.figures()[&b].health == HEALTH && r.figures()[&a].kills == k && round_of(&ev).is_none(), || format!("a shot in the end phase: fired {}, health {}, kills {} -> {}", shot, r.figures()[&b].health, k, r.figures()[&a].kills));
    // from still_from: every input the neutral one (the view turns), no shot
    run_until(&mut r, &mut tick, room.still_from, &[(a, still), (b, still)]);
    let go = NetInput { buttons: BTN_FIRE | BTN_JUMP | BTN_RELOAD | want_weapon(W_SCATTER), move_z: axis_q(1.0), move_x: axis_q(-1.0), yaw: angle_q(0.7), pitch: pitch_q(0.1), view: 0 };
    let (mut same, mut shots) = (0, 0);
    for _ in 0..60 {
        let want = [a, b].map(|id| mover.step(&r.map().world, &r.figures()[&id].state, &neutral(go), DT));
        let ev = step(&mut r, &mut tick, &[(a, go), (b, go)]);
        same += (r.figures()[&a].state == want[0] && r.figures()[&b].state == want[1] && r.figures()[&a].yaw == go.yaw) as u32;
        shots += ev.iter().filter(|e| matches!(e, Event::Shot { .. })).count();
    }
    c.check(same == 60 && shots == 0 && r.room().phase == PHASE_END, || format!("standing still: {} of 60 ticks as with the neutral input, {} shots", same, shots));
    // the next round: B dead, A hurt and empty: everybody at a spawn point, full, scores 0
    run_until(&mut r, &mut tick, room.start_at, &[(a, still), (b, still)]);
    if let Some(f) = r.figures_mut().get_mut(&b) {
        f.state = f.state.killed();
        f.health = 0;
    }
    if let Some(f) = r.figures_mut().get_mut(&a) {
        f.health = 300;
        let mut g = f.state.guns();
        g.rounds = [0; WEAPONS];
        g.put(&mut f.state);
    }
    let ev = step(&mut r, &mut tick, &[(a, still), (b, still)]);
    let room2 = *r.room();
    let spawned = ev.iter().filter(|e| matches!(e, Event::Spawn { .. })).count();
    c.check(tick == room.start_at && room2.phase == PHASE_PLAY && room2.round == 2 && room2.began == tick && room2.until == tick + ROUND_TICKS && room2.winner == 0 && spawned == 2, || format!("round 2: {:?} in tick {} ({} placed)", room2, tick, spawned));
    fresh(c, &r, "free-for-all");
    // the time limit: nobody ahead is a draw; in the tick of the limit the figures stand still
    let walk = NetInput { move_z: axis_q(1.0), yaw: angle_q(1.0), ..NetInput::default() };
    let mut ev = run_until(&mut r, &mut tick, room2.until.wrapping_sub(1), &[(a, still), (b, still)]);
    let want = mover.step(&r.map().world, &r.figures()[&a].state, &walk, DT);
    ev.extend(step(&mut r, &mut tick, &[(a, walk), (b, still)]));
    let walked = r.figures()[&a].state == want;
    let want = mover.step(&r.map().world, &r.figures()[&a].state, &neutral(walk), DT);
    ev.extend(step(&mut r, &mut tick, &[(a, walk), (b, still)]));
    c.check(walked && r.figures()[&a].state == want && round_of(&ev) == Some((room2.until, 0, true)), || format!("the time limit: walked {}, then still {}, the end {:?} (limit {})", walked, r.figures()[&a].state == want, round_of(&ev), room2.until));
    // the time limit with A ahead
    let start = r.room().start_at;
    run_until(&mut r, &mut tick, start.wrapping_add(1), &[(a, still), (b, still)]);
    if let Some(f) = r.figures_mut().get_mut(&a) {
        f.kills = 3;
    }
    if let Some(f) = r.figures_mut().get_mut(&b) {
        f.kills = 1;
    }
    let until = r.room().until;
    let ev = run_until(&mut r, &mut tick, until.wrapping_add(1), &[(a, still), (b, still)]);
    c.check(round_of(&ev).map(|x| x.1) == Some(a), || format!("the time limit with A ahead: {:?}", round_of(&ev)));

    // Team: the two players on two teams; kills count for the team, one's own end does not; 40 end it
    let mut r = Match::new(MatchConfig { mode: MODE_TEAM, ..MatchConfig::default() }, werft.clone());
    r.set_record(true);
    let (a, b) = (r.join_player("A").unwrap_or(0), r.join_player("B").unwrap_or(0));
    let mut tick = 0u32;
    step(&mut r, &mut tick, &[(a, still), (b, still)]);
    c.check(r.team_of(a) == TEAM_RED && r.team_of(b) == TEAM_BLUE && r.room().limit == KILL_LIMIT[1], || format!("Team: A {} B {}, limit {}", r.team_of(a), r.team_of(b), r.room().limit));
    head_shot(&mut r, &mut tick, b, a);
    let after_kill = (r.room().red, r.room().blue);
    // A falls out of the map: no point for anybody
    place(&mut r, a, Vec3::new(-10.5, KILL_Y - 5.0, 8.0));
    let ev = step(&mut r, &mut tick, &[(a, still), (b, still)]);
    let fell = ev.iter().any(|e| matches!(e, Event::Kill { killer, victim, weapon: W_NONE, .. } if *killer == a && *victim == a));
    c.check(after_kill == (0, 1) && fell && (r.room().red, r.room().blue) == (0, 1), || format!("Team: after B's kill {:?}, A fell {}, now {:?}", after_kill, fell, (r.room().red, r.room().blue)));
    r.room_mut().red = KILL_LIMIT[1] - 1;
    let ev = head_shot(&mut r, &mut tick, a, b);
    c.check(round_of(&ev) == Some((tick, TEAM_RED as u16, false)) && r.room().red == KILL_LIMIT[1] && r.room().phase == PHASE_END, || format!("Team: the 40th kill: {:?}, {:?}", round_of(&ev), r.room()));
    // the time limit in Team: the team ahead, then level
    let start = r.room().start_at;
    run_until(&mut r, &mut tick, start.wrapping_add(1), &[(a, still), (b, still)]);
    fresh(c, &r, "Team");
    c.check(r.room().round == 2 && (r.room().red, r.room().blue) == (0, 0), || format!("Team: round 2 {:?}", r.room()));
    r.room_mut().red = 5;
    r.room_mut().blue = 3;
    let until = r.room().until;
    let ev = run_until(&mut r, &mut tick, until.wrapping_add(1), &[(a, still), (b, still)]);
    let ahead = round_of(&ev);
    let start = r.room().start_at;
    run_until(&mut r, &mut tick, start.wrapping_add(1), &[(a, still), (b, still)]);
    let until = r.room().until;
    let ev = if c.quick { Vec::new() } else { run_until(&mut r, &mut tick, until.wrapping_add(1), &[(a, still), (b, still)]) };
    c.check(ahead.map(|x| (x.1, x.2)) == Some((TEAM_RED as u16, true)) && (c.quick || round_of(&ev).map(|x| x.1) == Some(0)), || format!("Team at the time limit: red ahead {:?}, level {:?}", ahead, round_of(&ev)));
    c.note(&format!("a round ends with kill {} (free-for-all) or {} (Team) or after {} s; the end phase {} s, standing still {} ms after the kill limit", KILL_LIMIT[0], KILL_LIMIT[1], ROUND_TICKS / RATE, END_TICKS / RATE, ROUND_LEAD * 1000 / RATE));
}

/// the figures and the bots of each team
fn counts(r: &Match) -> [(usize, usize); 3] {
    let mut n = [(0, 0); 3];
    for f in r.figures().values() {
        let k = (f.team as usize).min(2);
        n[k].0 += 1;
        n[k].1 += f.is_bot() as usize;
    }
    n
}

fn balance(c: &mut Ctx, werft: &Arc<Map>) {
    let mut r = Match::new(MatchConfig { mode: MODE_TEAM, bots: 7, ..MatchConfig::default() }, werft.clone());
    let n = counts(&r);
    c.check(n[1] == (4, 4) && n[2] == (3, 3) && n[0].0 == 0, || format!("seven bots: {:?}", n));
    let mut rng = Rng::new(17);
    let mut players: Vec<u16> = Vec::new();
    let (mut joins, mut leaves, mut swaps, mut refused, mut bad) = (0, 0, 0, 0, 0);
    for k in 0..c.n(600).max(200) {
        let before = counts(&r);
        let full = r.figures().len() >= MAX_FIGURES;
        if players.len() < 3 || (rng.f() < 0.55 && players.len() < 17) {
            match r.join_player(&format!("P{}", k)) {
                Some(id) => {
                    joins += 1;
                    players.push(id);
                    let t = r.team_of(id) as usize;
                    let after = counts(&r);
                    if full {
                        // a bot made room, of the team with fewer players (then the one with more figures, then red), and
                        // the player took its place: that team has as many figures as before
                        swaps += 1;
                        let players = |k: usize| before[k].0 - before[k].1;
                        let want = [1usize, 2].into_iter().filter(|k| before[*k].1 > 0).min_by_key(|k| (players(*k), usize::MAX - before[*k].0, *k));
                        bad += (Some(t) != want || after[t].0 != before[t].0 || after[t].1 + 1 != before[t].1) as u32;
                    } else {
                        // the smaller team (both counted), else the one with fewer players, else red
                        let (r_, b_) = (before[1], before[2]);
                        let want = if b_.0 < r_.0 || (b_.0 == r_.0 && b_.0 - b_.1 < r_.0 - r_.1) { 2 } else { 1 };
                        bad += (t != want) as u32;
                    }
                }
                None => {
                    refused += 1;
                    bad += (players.len() != MAX_FIGURES) as u32;
                }
            }
        } else {
            let id = players.remove(rng.below(players.len()));
            r.leave(id);
            leaves += 1;
        }
        let n = counts(&r);
        let bots = n[1].1 + n[2].1;
        let even = n[1].0.abs_diff(n[2].0) <= 1 || (n[1].0 > n[2].0 && n[1].1 == 0) || (n[2].0 > n[1].0 && n[2].1 == 0);
        if !c.check(even && bots == 7.min(MAX_FIGURES - players.len()) && n[0].0 == 0 && bad == 0, || format!("step {}: {} players, teams {:?}, {} wrong", k, players.len(), n, bad)) {
            break;
        }
    }
    c.check(swaps > 10 && refused > 0 && leaves > 50, || format!("{} joins ({} into a full room), {} refused, {} leaves", joins, swaps, refused, leaves));
    c.note(&format!("teams through {} joins ({} took a bot's place) and {} leaves with seven bots: even all the time", joins, swaps, leaves));
}

fn friendly(c: &mut Ctx, werft: &Arc<Map>) {
    let mover = Mover::default();
    // two bots (one red, one blue), two players (P red, Q blue)
    let mut r = Match::new(MatchConfig { mode: MODE_TEAM, bots: 2, bot_fire: false, ..MatchConfig::default() }, werft.clone());
    let (p, q) = (r.join_player("P").unwrap_or(0), r.join_player("Q").unwrap_or(0));
    let mate_of = |r: &Match, id: u16| r.figures().iter().find(|(o, f)| **o != id && f.team == r.team_of(id)).map_or(0, |(o, _)| *o);
    let (pm, qm) = (mate_of(&r, p), mate_of(&r, q));
    c.check(r.team_of(p) == TEAM_RED && r.team_of(q) == TEAM_BLUE && pm != 0 && qm != 0 && r.figures()[&pm].is_bot(), || format!("teams: P {} Q {}, mates {} {}", r.team_of(p), r.team_of(q), pm, qm));
    let mut tick = 100;
    let mut line = String::new();
    for w in 0..WEAPONS as u8 {
        let hits = r.stats().hits;
        let (mate, _, _) = duel(&mut r, &mut tick, p, pm, w, 9.0);
        let (bot_mate, _, _) = duel(&mut r, &mut tick, qm, q, w, 9.0);
        c.check(mate == 0 && bot_mate == 0 && r.stats().hits == hits, || format!("{}: a team mate took {} from a player, {} from a bot; hits {} -> {}", GUNS[w as usize].name, mate, bot_mate, hits, r.stats().hits));
        let (enemy, n, _) = duel(&mut r, &mut tick, p, q, w, 9.0);
        let want = [180, 90 * n, 700, 700][w as usize];
        c.check(enemy == want && n > 0, || format!("{}: the other team took {}, expected {} as in free-for-all", GUNS[w as usize].name, enemy, want));
        line += &format!(" {} {} / 0;", GUNS[w as usize].name, enemy);
    }
    let (near, _, _) = duel(&mut r, &mut tick, p, pm, W_SCATTER, 2.5);
    c.check(near == 0, || format!("all eight pellets on a team mate took {}", near));
    // a shot and a shell pass the team mate in between and meet the enemy behind it
    for w in 0..WEAPONS as u8 {
        let others: Vec<u16> = r.figures().keys().copied().filter(|id| ![p, pm, q].contains(id)).collect();
        for (k, id) in others.iter().enumerate() {
            place(&mut r, *id, Vec3::new(20.0, 0.0, -15.0 + 3.0 * k as f64));
        }
        place_with(&mut r, p, Vec3::new(-10.5, 0.0, 8.0), w);
        place(&mut r, pm, Vec3::new(-10.5, 0.0, 11.0));
        place(&mut r, q, Vec3::new(-10.5, 0.0, 17.0));
        let (y, pi) = aim(&mover, &r.figures()[&p].state, mover.centre(&r.figures()[&q].state));
        let i = input_at(y, pi, BTN_FIRE | want_weapon(w));
        // (the team mate stands: an input given for a bot comes before its own thoughts)
        let still = NetInput::default();
        step(&mut r, &mut tick, &[(p, i), (pm, still)]);
        for _ in 0..60 {
            if r.figures()[&q].health != HEALTH {
                break;
            }
            step(&mut r, &mut tick, &[(p, NetInput { buttons: want_weapon(w), ..i }), (pm, still)]);
        }
        let (m, e) = (HEALTH - r.figures()[&pm].health, HEALTH - r.figures()[&q].health);
        c.check(m == 0 && e > 0, || format!("{} through a team mate: the mate took {}, the enemy behind it {}", GUNS[w as usize].name, m, e));
    }
    // a burst between a team mate and an enemy: the enemy takes its points, the mate nothing; the own half stays
    place_with(&mut r, p, Vec3::new(-10.5, 0.0, 6.0), W_LAUNCHER);
    place(&mut r, pm, Vec3::new(-12.0, 0.0, 15.0));
    place(&mut r, q, Vec3::new(-9.0, 0.0, 15.0));
    let spot = Vec3::new(-10.5, 0.0, 15.0);
    let (y, pi) = aim(&mover, &r.figures()[&p].state, spot);
    r.set_record(true);
    let mut burst = None;
    let still = NetInput::default();
    let mut ev = step(&mut r, &mut tick, &[(p, input_at(y, pi, BTN_FIRE | want_weapon(W_LAUNCHER))), (pm, still)]);
    for _ in 0..60 {
        ev.extend(step(&mut r, &mut tick, &[(p, NetInput { buttons: want_weapon(W_LAUNCHER), ..NetInput::default() }), (pm, still)]));
    }
    for e in &ev {
        if let Event::Burst { at, .. } = e {
            burst = Some(*at);
        }
    }
    let want = burst.map(|at| game1_core::shell::burst_points(r.map(), &mover, at, false, mover.centre(&r.figures()[&q].state)) * HEALTH_UNIT);
    let (m, e) = (HEALTH - r.figures()[&pm].health, HEALTH - r.figures()[&q].health);
    c.check(burst.is_some() && m == 0 && Some(e) == want && e > 0, || format!("a burst between them at {:?}: the mate took {}, the enemy {} of {:?}", burst, m, e, want));
    place_with(&mut r, p, Vec3::new(-10.5, 0.0, 8.0), W_LAUNCHER);
    let mut ev = Vec::new();
    for k in 0..40 {
        let b = if k == 20 { BTN_FIRE } else { 0 };
        ev.extend(step(&mut r, &mut tick, &[(p, input_at(0.0, -1.5, b | want_weapon(W_LAUNCHER)))]));
    }
    let own = ev.iter().find_map(|e| if let Event::Hit { shooter, victim, points, taken, .. } = e { (*shooter == p && *victim == p).then_some((*points, *taken)) } else { None });
    c.check(own.is_some_and(|(pts, taken)| taken == pts * SELF_SPLASH_TENTHS && taken > 0), || format!("the own burst in Team: {:?}", own));
    // the hit marker: no hit event for a team mate
    let mut out: Vec<RoomEvent> = Vec::new();
    RoomSim::take_events(&mut r, &mut out);
    let marks: Vec<GameEvent> = out.iter().filter_map(|e| GameEvent::decode(e.channel, &e.data)).filter(|g| matches!(g, GameEvent::Hit { .. })).collect();
    let on_mates = marks.iter().filter(|g| matches!(g, GameEvent::Hit { victim, .. } if *victim == pm || *victim == p)).count();
    c.check(!marks.is_empty() && on_mates == 0, || format!("{} hit markers, {} of them on a team mate", marks.len(), on_mates));
    c.note(&format!("damage in tenths, to the other team / to a team mate:{}", line));
}

fn bots(c: &mut Ctx, werft: &Arc<Map>) {
    let mut m = Match::new(MatchConfig { bots: 16, seed: 29, mode: MODE_TEAM, ..MatchConfig::default() }, werft.clone());
    m.set_record(true);
    let mover = Mover::default();
    let ticks = if c.quick { 1800 } else { 3600 };
    let (mut shots, mut at_mates, mut at_enemies, mut mate_hits, mut kills, mut targets, mut on_mates) = (0u32, 0u32, 0u32, 0u32, [0u32; 3], 0u32, 0u32);
    let deg = core::f64::consts::PI / 180.0;
    // (a figure: id, team, its centre a little up (where a bot aims at it), its velocity)
    let at = |m: &Match| -> Vec<(u16, u8, Vec3, Vec3, bool)> {
        m.figures().iter().map(|(id, f)| (*id, f.team, mover.centre(&f.state) + Vec3::new(0.0, 0.25, 0.0), f.state.velocity(), f.state.dead())).collect()
    };
    for t in 1..=ticks {
        // (what the bots saw: the figures at the start of the tick; a target may end in the same tick)
        let before = at(&m);
        m.step(t, DT, &[]);
        let after = at(&m);
        for f in m.figures().values() {
            if let Some(e) = f.bot.as_ref().and_then(|b| b.enemy()) {
                targets += 1;
                on_mates += (m.team_of(e) == f.team) as u32;
            }
        }
        for e in m.take_events() {
            match e {
                Event::Shot { shooter, from, dir, .. } => {
                    shots += 1;
                    let team = m.team_of(shooter);
                    let angle = |p: Vec3| {
                        let d = p - from;
                        physics::math::atan2(d.cross(dir).length(), d.dot(dir))
                    };
                    // (where a bot aims at a figure: its centre, with the Werfer its legs where the shell's flight time takes
                    // them, as bot.rs leads)
                    let aims = |c: Vec3, v: Vec3| [c, c + Vec3::new(v.x, 0.0, v.z) * ((c - from).length() / SHELL_SPEED) - Vec3::new(0.0, 0.8, 0.0)];
                    let best = |mates: bool| {
                        before.iter().chain(&after).filter(|x| x.0 != shooter && !x.4 && (x.1 == team) == mates).flat_map(|x| aims(x.2, x.3)).map(angle).fold(f64::INFINITY, f64::min)
                    };
                    let (mate, enemy) = (best(true), best(false));
                    at_enemies += (enemy < 12.0 * deg) as u32;
                    at_mates += (mate < 3.0 * deg && enemy > 12.0 * deg) as u32;
                }
                Event::Hit { shooter, victim, .. } if shooter != victim && m.team_of(shooter) == m.team_of(victim) => mate_hits += 1,
                Event::Kill { killer, victim, .. } if killer != victim => kills[m.team_of(killer) as usize % 3] += 1,
                _ => {}
            }
        }
    }
    c.check(targets > 1000 && on_mates == 0, || format!("16 bots in Team: {} of {} targets (bot and tick) a team mate", on_mates, targets));
    c.check(shots > 100 && at_mates == 0 && mate_hits == 0 && at_enemies * 10 >= shots * 9 && kills[1] > 0 && kills[2] > 0, || format!("16 bots in Team: {} shots, {} aimed at a team mate, {} at an enemy, {} hits on team mates, kills red {} blue {}", shots, at_mates, at_enemies, mate_hits, kills[1], kills[2]));
    c.note(&format!("16 bots in Team, {} s: {} targets (bot and tick), none a team mate; {} shots, {} of them within 12 degrees of an enemy, none at a team mate alone; kills red {} blue {}; rounds ended {}", ticks / RATE, targets, shots, at_enemies, kills[1], kills[2], m.stats().rounds));
}

fn spawns(c: &mut Ctx, werft: &Arc<Map>) {
    let sided = variant(werft, false, 0.0, |x| if x < -1.0 { "rot" } else if x > 1.0 { "blau" } else { "" });
    let red_only = variant(werft, false, 0.0, |x| if x < -1.0 { "rot" } else { "" });
    let (Some(sided), Some(red_only)) = (sided, red_only) else {
        c.check(false, || "the Werft with team spawn points did not build".into());
        return;
    };
    // (what the sides of the yard give: west red, east blue, the middle line nobody's)
    let sides = |m: &Map| [SIDE_ANY, SIDE_RED, SIDE_BLUE].map(|s| m.spawns.iter().filter(|x| x.side == s).count());
    let side_of = |x: f64| if x < -1.0 { 1 } else if x > 1.0 { 2 } else { 0 };
    let mut want = [0usize; 3];
    for s in &werft.spawns {
        want[side_of(s.feet.x)] += 1;
    }
    c.check(sides(&sided) == want && sides(&red_only) == [want[0] + want[2], want[1], 0] && want[1] > 0 && want[2] > 0, || format!("spawn points: {:?} and {:?}, by the yard's sides {:?}", sides(&sided), sides(&red_only), want));
    // a minute of 14 bots and 2 players: every spawn of a figure on its team's points (the map without blue ones: blue on
    // any)
    for (name, map) in [("both teams' points", &sided), ("only red points", &red_only)] {
        let mut r = Match::new(MatchConfig { mode: MODE_TEAM, bots: 14, seed: 41, ..MatchConfig::default() }, map.clone());
        r.set_record(true);
        let mut wrong = 0;
        let mut used = [[0u32; 3]; 3];
        let joined = [r.join_player("A").unwrap_or(0), r.join_player("B").unwrap_or(0)];
        let mut events: Vec<Event> = r.take_events();
        let ticks = if c.quick { 1200 } else { 3600 };
        for t in 1..=ticks {
            r.step(t, DT, &[(joined[0], NetInput::default(), true), (joined[1], NetInput::default(), true)]);
            events.extend(r.take_events());
        }
        for e in &events {
            if let Event::Spawn { id, spawn, .. } = e {
                let (team, side) = (r.team_of(*id), map.spawns[*spawn].side);
                used[team as usize % 3][side as usize % 3] += 1;
                let own = map.spawns.iter().any(|s| s.side == team);
                wrong += (own && side != team) as u32;
            }
        }
        let spawned: u32 = used.iter().flatten().sum();
        c.check(wrong == 0 && spawned > 30 && used[2].iter().sum::<u32>() > 10, || format!("{}: {} of {} spawns not on the team's points, by team and side {:?}", name, wrong, spawned, used));
        c.note(&format!("{}: {} spawns, by team (none, red, blue) and the point's side (any, red, blue): {:?}", name, spawned, used));
    }
    // the one farthest from the enemies, not where a team mate stands: R2 stands on the farthest (a reference loop over the
    // red points), so R1 must take the next one
    let mut r = Match::new(MatchConfig { mode: MODE_TEAM, ..MatchConfig::default() }, sided.clone());
    let ids: Vec<u16> = ["R1", "B1", "R2", "B2"].iter().map(|n| r.join_player(n).unwrap_or(0)).collect();
    let mut tick = 0;
    step(&mut r, &mut tick, &[]);
    let teams: Vec<u8> = ids.iter().map(|id| r.team_of(*id)).collect();
    c.check(teams == [TEAM_RED, TEAM_BLUE, TEAM_RED, TEAM_BLUE], || format!("four players' teams: {:?}", teams));
    let reds: Vec<usize> = (0..sided.spawns.len()).filter(|k| sided.spawns[*k].side == SIDE_RED).collect();
    let mut checked = 0;
    for case in 0..6 {
        // the enemies somewhere, R2 on one of the red points
        let mut rng = Rng::new(70 + case);
        let b1 = Vec3::new(rng.range(-20.0, 20.0), 0.0, rng.range(-14.0, 14.0));
        let b2 = Vec3::new(rng.range(-20.0, 20.0), 0.0, rng.range(-14.0, 14.0));
        let far = |k: usize| {
            let p = sided.spawns[k].feet;
            (b1 - p).length_sq().min((b2 - p).length_sq())
        };
        let farthest = |skip: Option<usize>| reds.iter().copied().filter(|k| Some(*k) != skip).fold(None, |best: Option<usize>, k| if best.is_none_or(|b| far(k) > far(b)) { Some(k) } else { best });
        let mate = farthest(None).unwrap_or(reds[0]);
        place(&mut r, ids[1], b1);
        place(&mut r, ids[3], b2);
        place(&mut r, ids[2], sided.spawns[mate].feet);
        let want = farthest(Some(mate));
        if let Some(f) = r.figures_mut().get_mut(&ids[0]) {
            f.state = f.state.killed();
            f.back_at = tick + 1;
        }
        r.set_record(true);
        let ev = step(&mut r, &mut tick, &[]);
        let got = ev.iter().find_map(|e| if let Event::Spawn { id, spawn, .. } = e { (*id == ids[0]).then_some(*spawn) } else { None });
        checked += c.check(got.is_some() && got == want, || format!("case {}: R1 came back at {:?}, the farthest red point from the enemies without R2 on it is {:?}", case, got, want)) as u32;
    }
    c.note(&format!("a red figure came back at the red point farthest from the enemies, not on its team mate's, {} of 6 times", checked));
}

fn choice(c: &mut Ctx, werft: &Arc<Map>) {
    let Some(other) = variant(werft, true, 0.0, |_| "") else {
        c.check(false, || "the mirrored Werft did not build".into());
        return;
    };
    let maps = Arc::new(MapSet::new(vec![(0, werft.clone()), (1, other.clone())]).unwrap_or_else(|| MapSet::one(0, werft.clone())));
    let cfg = MatchConfig { setup: SETUP_TICKS, bots: 3, ..MatchConfig::default() };
    let ev = |ch: u8, d: &[u8]| NetEvent::new(0, ch, d);
    let mut r = Match::with_maps(cfg, maps.clone());
    let (a, b) = (r.join_player("A").unwrap_or(0), r.join_player("B").unwrap_or(0));
    let mut tick = 0;
    for _ in 0..10 {
        step(&mut r, &mut tick, &[]);
    }
    let room = *r.room();
    c.check(room.phase == PHASE_SETUP && room.still(tick) && room.start_at == 1 + SETUP_TICKS && r.creator() == Some(a), || format!("the setup phase: {:?}, creator {:?}", room, r.creator()));
    let team = Setup { map: 1, mode: MODE_TEAM, difficulty: DIFF_HARD };
    for (who, e) in [(b, ev(EV_SETUP, &team.encode())), (a, ev(EV_SETUP, &[9, MODE_TEAM, 1])), (a, ev(EV_SETUP, &[1, 7, 1])), (a, ev(EV_SETUP, &[1])), (a, ev(EV_SETUP, &[1, MODE_TEAM, 3])), (a, ev(EV_SETUP, &[1, MODE_TEAM]))] {
        r.on_event(who, &e);
    }
    step(&mut r, &mut tick, &[]);
    c.check(r.stats().refused == 6 && r.stats().choices == 0 && r.room().next == Setup::default(), || format!("refused {} (another player, map 9, mode 7, one byte, difficulty 3, two bytes), taken {}: next {:?}", r.stats().refused, r.stats().choices, r.room().next));
    // the creator's: round 1 ROUND_LEAD later on the mirrored map in Team; a second one is refused
    r.on_event(a, &ev(EV_SETUP, &team.encode()));
    step(&mut r, &mut tick, &[]);
    let chose = tick;
    r.on_event(a, &ev(EV_SETUP, &Setup::default().encode()));
    r.on_event(a, &ev(EV_KILL, &[1, 2, 3]));
    step(&mut r, &mut tick, &[]);
    let medium = r.figures().values().filter_map(|f| f.bot.as_ref()).all(|b| b.skill() == Skill::of(DIFF_MEDIUM));
    c.check(r.stats().choices == 1 && r.stats().refused == 7 && r.room().next == team && r.room().difficulty == DIFF_MEDIUM && medium && r.room().start_at == chose + ROUND_LEAD && r.room().phase == PHASE_SETUP, || format!("the choice: {:?}, taken {} refused {}", r.room(), r.stats().choices, r.stats().refused));
    r.set_record(true);
    let start = r.room().start_at;
    let ev1 = run_until(&mut r, &mut tick, start.wrapping_add(1), &[]);
    let begun = ev1.iter().find_map(|e| if let Event::Begin { tick, map, mode, .. } = e { Some((*tick, *map, *mode)) } else { None });
    let n = counts(&r);
    c.check(begun == Some((start, 1, MODE_TEAM)) && Arc::ptr_eq(r.map(), &other) && r.room().map == 1 && r.room().mode == MODE_TEAM && n[1].0 == 3 && n[2].0 == 2 && r.team_of(a) != r.team_of(b), || format!("round 1: {:?}, teams {:?}, A {} B {}", begun, n, r.team_of(a), r.team_of(b)));
    fresh(c, &r, "round 1 on the chosen map");
    // the difficulty: every bot's Skill (what a bot's hit does at each difficulty: the group match)
    let hard = r.figures().values().filter_map(|f| f.bot.as_ref()).all(|b| b.skill() == Skill::of(DIFF_HARD));
    let bots = r.figures().values().filter(|f| f.is_bot()).count();
    c.check(r.room().difficulty == DIFF_HARD && r.room().next.difficulty == DIFF_HARD && hard && bots == 3, || format!("round 1 is Schwer: {:?}, every bot's skill {} ({} bots)", r.room(), hard, bots));
    // after the setup phase: refused, the room keeps its own
    r.on_event(a, &ev(EV_SETUP, &Setup::default().encode()));
    step(&mut r, &mut tick, &[]);
    c.check(r.stats().refused == 8 && r.room().map == 1 && r.room().mode == MODE_TEAM && r.room().difficulty == DIFF_HARD, || format!("a choice in round 1: {:?}", r.room()));
    // nobody chooses: round 1 after SETUP_TICKS with the defaults (the server's --difficulty: Leicht); a room without a
    // setup phase takes no choice
    let mut r = Match::with_maps(MatchConfig { mode: MODE_TEAM, map: 1, difficulty: DIFF_EASY, ..cfg }, maps.clone());
    r.set_record(true);
    let a = r.join_player("A").unwrap_or(0);
    let mut tick = 0;
    let ev2 = run_until(&mut r, &mut tick, SETUP_TICKS + 2, &[(a, NetInput::default())]);
    let begun = ev2.iter().find_map(|e| if let Event::Begin { tick, map, mode, .. } = e { Some((*tick, *map, *mode)) } else { None });
    let mut s = Match::with_maps(MatchConfig::default(), maps.clone());
    let sa = s.join_player("A").unwrap_or(0);
    s.on_event(sa, &ev(EV_SETUP, &team.encode()));
    let mut st = 0;
    step(&mut s, &mut st, &[]);
    let easy = r.figures().values().filter_map(|f| f.bot.as_ref()).all(|b| b.skill() == Skill::of(DIFF_EASY));
    c.check(begun == Some((1 + SETUP_TICKS, 1, MODE_TEAM)) && r.room().difficulty == DIFF_EASY && easy && s.stats().refused == 1 && s.room().mode == MODE_FFA && s.room().difficulty == DIFF_MEDIUM && s.room().phase == PHASE_PLAY, || format!("no choice: {:?} {:?}; no setup phase: refused {}, {:?}", begun, r.room(), s.stats().refused, s.room()));
}

/// the first prediction of every tick a client stepped
fn record(l: &Local, stepped: &[(usize, u32)], first: &mut BTreeMap<(usize, u32), MoveState>) {
    for &(k, t) in stepped {
        if let Some(s) = l.clients[k].client.predicted() {
            first.insert((k, t), s);
        }
    }
}

fn network(c: &mut Ctx, werft: &Arc<Map>) {
    // (mirrored and a metre higher: a tick predicted on the wrong map is wrong at once, also where the figures are placed)
    let Some(other) = variant(werft, true, 1.0, |_| "") else {
        c.check(false, || "the mirrored Werft did not build".into());
        return;
    };
    let two = |other: &Arc<Map>| Arc::new(MapSet::new(vec![(0, werft.clone()), (1, other.clone())]).unwrap_or_else(|| MapSet::one(0, werft.clone())));
    network_to(c, two(&other), [1, 1, 1], "a mirrored Werft");
    // and to the game's second map (map::MAPS), with its own team spawn points
    if let Some(info) = game1_core::map::MAPS.get(1) {
        match game1_core::map::load(info.id) {
            Some(second) => network_to(c, two(&second), [1, 1, 1], info.name),
            None => {
                c.check(false, || format!("map {} does not load", info.id));
            }
        }
    }
    // the game's maps: from the Werft of the setup to Steinbruch, round 2 on Gassen, round 3 on Steinbruch again (wave 4:
    // the switches to Steinbruch and between Gassen and Steinbruch)
    network_to(c, Arc::new(MapSet::all()), [2, 1, 2], "Werft, Steinbruch, Gassen, Steinbruch");
}

/// the network's rounds with switches: the setup on the set's first map, then rounds 1, 2 and 3 on the maps `rounds`
/// (ids of the set)
fn network_to(c: &mut Ctx, maps: Arc<MapSet>, rounds: [u8; 3], name: &str) {
    // a server's room: it waits for its creator's choice; three bots that do not shoot, four clients that walk
    let cfg = MatchConfig { bots: 3, bot_fire: false, setup: SETUP_TICKS, seed: 61, ..MatchConfig::default() };
    let mut l = Local::with_maps(61, ServerOptions::default(), cfg, maps.clone());
    l.tick_log = Some(BTreeMap::new());
    for k in 0..4 {
        l.add_client(&format!("Runde {}", k + 1), k == 3, Weather::CLEAR, k as u64 * 100);
    }
    let mut d = Drivers::new(5, 61, false);
    let mut first: BTreeMap<(usize, u32), MoveState> = BTreeMap::new();
    let nav = |c: &NetClient<Mover>| -> Arc<Map> {
        let id = c.newest().and_then(Room::of_snapshot).map_or(0, |r| r.map_at(c.tick()));
        maps.get(id).unwrap_or_else(|| maps.first().1).clone()
    };
    let mut run = |l: &mut Local, ms: u32, first: &mut BTreeMap<(usize, u32), MoveState>| {
        for _ in 0..ms {
            let st = l.step_ms(&mut |k, cl| {
                let m = nav(cl);
                d.input(&m, k, cl)
            });
            record(l, &st, first);
            if let Some(m) = l.room_match_mut() {
                if !m.recording() {
                    m.set_record(true);
                }
            }
        }
    };
    let mism = |l: &Local| -> Vec<u64> { l.clients.iter().take(4).map(|c| c.client.predictor().stats().mismatches).collect() };
    run(&mut l, 700, &mut first);
    c.check(l.playing() == 4 && l.room_match().is_some_and(|m| m.room().phase == PHASE_SETUP), || format!("{} of 4 in the room, {:?}", l.playing(), l.room_match().map(|m| *m.room())));
    let from: BTreeMap<usize, u32> = l.clients.iter().enumerate().map(|(k, c)| (k, c.client.tick())).collect();
    let m0 = mism(&l);
    // the creator chooses the mirrored Werft, Team and Schwer: round 1 begins there
    l.choose(0, Setup { map: rounds[0], mode: MODE_TEAM, difficulty: DIFF_HARD });
    run(&mut l, 3000, &mut first);
    let room = l.room_match().map(|m| *m.room()).unwrap_or_default();
    let follows: Vec<(u8, u32)> = l.clients.iter().map(|c| (c.follow.id, c.follow.switches)).collect();
    let told: Vec<Option<u8>> = l.clients.iter().map(|c| c.follow.room.map(|r| r.difficulty)).collect();
    let first_map = maps.first().0;
    c.check(room.round == 1 && room.map == rounds[0] && room.mode == MODE_TEAM && room.difficulty == DIFF_HARD && follows.iter().all(|f| *f == (rounds[0], (rounds[0] != first_map) as u32)) && told.iter().all(|d| *d == Some(DIFF_HARD)), || format!("{}: the switch: {:?}, the clients' maps (id, switches) {:?}, their difficulty {:?}", name, room, follows, told));
    // round 1 ends as at the kill limit (red ahead), a late joiner comes in the end phase
    if let Some(m) = l.room_match_mut() {
        m.room_mut().red = 7;
        m.room_mut().blue = 5;
        m.end_round();
        m.room_mut().next.map = rounds[1];
    }
    let ended = mism(&l);
    let late = l.add_client("Spät", false, Weather::TYPICAL, 0);
    run(&mut l, 2500, &mut first);
    let server = l.room_match().map(|m| *m.room());
    let knows = l.clients[late].follow.room;
    let own = l.clients[late].client.own_id();
    let team = l.clients[late].client.newest().and_then(|s| s.get(own)).map_or(0, |e| info_team(e.state.fields[F_INFO]));
    let want_team = l.room_match().map_or(9, |m| m.team_of(own));
    c.check(server.is_some() && knows == server && knows.is_some_and(|r| r.phase == PHASE_END && r.winner == TEAM_RED as u16 && (r.red, r.blue) == (7, 5) && r.map == rounds[0] && r.mode == MODE_TEAM && r.difficulty == DIFF_HARD) && l.clients[late].follow.id == rounds[0] && team == want_team && team != 0, || format!("{}: the late joiner knows {:?}, the server {:?}; its map {}, its team {} of {}", name, knows, server, l.clients[late].follow.id, team, want_team));
    let start = server.map_or(0, |r| r.start_at);
    // the rest of the end phase (until a second before round 2), round 2; its time runs out three seconds on (the
    // clients learn it in time), round 3
    while l.room_match().is_some() && tick_diff(l.server.tick(), start.wrapping_sub(RATE)) < 0 {
        run(&mut l, 50, &mut first);
    }
    let before_start = mism(&l);
    run(&mut l, 2500, &mut first);
    let in_r2: Vec<u8> = l.clients.iter().map(|c| c.follow.id).collect();
    c.check(in_r2.iter().all(|id| *id == rounds[1]), || format!("{}: round 2 on map {}, the clients predict on {:?}", name, rounds[1], in_r2));
    if let Some(m) = l.room_match_mut() {
        let now = m.tick();
        let r = m.room_mut();
        r.until = now.wrapping_add(180);
        r.still_from = r.until;
        r.start_at = r.until.wrapping_add(END_TICKS);
        r.next.map = rounds[2];
    }
    run(&mut l, 3500, &mut first);
    let end_phase = mism(&l);
    run(&mut l, 8000, &mut first);
    let last = mism(&l);
    // every client on the map of round 3 (the late joiner too), with as many switches as the maps changed
    let mut want = 0u32;
    let mut was = first_map;
    for r in rounds {
        want += (r != was) as u32;
        was = r;
    }
    let fl: Vec<(u8, u32)> = l.clients.iter().map(|c| (c.follow.id, c.follow.switches)).collect();
    c.check(fl.len() == 5 && fl.iter().all(|f| *f == (rounds[2], want)), || format!("{}: round 3 on map {}: the clients' maps (id, switches) {:?}, want {} switches", name, rounds[2], fl, want));
    // the server's round starts, and the first predictions against the server's states outside the ticks a placement
    // takes to reach a client
    let rec = l.room_match_mut().map(|m| m.take_events()).unwrap_or_default();
    let starts: Vec<u32> = rec.iter().filter_map(|e| if let Event::Begin { tick, .. } = e { Some(*tick) } else { None }).collect();
    let rounds: Vec<(u32, bool)> = rec.iter().filter_map(|e| if let Event::Round { tick, by_time, .. } = e { Some((*tick, *by_time)) } else { None }).collect();
    let (mut n, mut bad, mut near) = (0u64, 0u64, 0u64);
    // each client's corrections: its placement at each round start (the snapshot of that tick or the next), others next to
    // another figure, others
    let (mut placed, mut beside, mut other) = (vec![[0u32; 3]; 4], 0u32, vec![0u32; 4]);
    if let Some(log) = &l.tick_log {
        for ((k, t), s) in &first {
            if *k >= 4 || from.get(k).is_none_or(|f| tick_diff(*t, *f) < 0) || starts.iter().any(|r| (0..30).contains(&tick_diff(*t, *r))) {
                continue;
            }
            let own = l.clients[*k].client.own_id();
            if let Some(srv) = log.get(&(own, *t)) {
                n += 1;
                bad += (srv != s) as u64;
                near += (srv != s && near_other(log, own, *t)) as u64;
            }
        }
        for (k, t) in l.corrected_at.iter().filter(|(k, t)| *k < 4 && from.get(k).is_some_and(|f| tick_diff(*t, *f) >= 0)) {
            match starts.iter().position(|r| (0..6).contains(&tick_diff(*t, *r))) {
                Some(i) if i < 3 => placed[*k][i] += 1,
                _ if near_other(log, l.clients[*k].client.own_id(), *t) => beside += 1,
                _ => other[*k] += 1,
            }
        }
    }
    let diff = |a: &[u64], b: &[u64]| -> Vec<u64> { a.iter().zip(b).map(|(x, y)| x - y).collect() };
    let (setup_r1, r1_end, end_r2, r2_end3, rest) = (diff(&ended, &m0), diff(&before_start, &ended), diff(&end_phase, &before_start), diff(&last, &end_phase), last.iter().sum::<u64>());
    c.check(starts.len() == 3 && rounds.len() == 2 && rounds[1].1, || format!("{}: round starts {:?}, ends {:?}", name, starts, rounds));
    c.check(n > 3000 && bad == near, || format!("{}: across the rounds: {} first predictions compared, {} different ({} next to another figure)", name, n, bad, near));
    // each client: one correction at each round start (its placement), none elsewhere but next to another figure (`other`
    // counts the rest; the end phase too: its first ROUND_LEAD the figures still run, and among the bots' new ways two
    // that touch then cost a correction like at any other time)
    c.check(placed.iter().all(|p| *p == [1; 3]) && other == [0; 4], || {
        format!("{}: corrections per client: setup and round 1 {:?}, the end phase {:?}, round 2 and the time running out {:?}, the end phase and round 3 {:?}; at the round starts {:?}, next to another figure {}, others {:?}", name, setup_r1, r1_end, end_r2, r2_end3, placed, beside, other)
    });
    c.note(&format!(
        "rounds on a clean line (the switch to {}, the kill limit's way, the time limit): {} first predictions compared, {} different ({} next to another figure); corrections at the {} round starts ({} over 4 clients), {} next to another figure",
        name,
        n,
        bad,
        near,
        starts.len(),
        rest - m0.iter().sum::<u64>() - beside as u64,
        beside
    ));
}

/// late joiners into a room on each of the game's maps (the creator chose it; the set's first is the Werft) and on a
/// Werft one metre higher: what their first snapshots cost.  Four join one after another in round 1 (at different
/// phases of the snapshots), over a LAN (a millisecond each way), on a clean line (20 ms) and in typical weather;
/// counted are each one's corrections in the 30 ticks after its first snapshot and their error, and its resets.  A
/// client predicts on the set's first map until its first snapshot names the room's; that snapshot resets the
/// prediction (in the old world), and so does every one older than the first tick it predicted (round.rs): at least
/// one of those comes after the room is known, so the first comparison is on the room's map
fn late_joiners(c: &mut Ctx, werft: &Arc<Map>) {
    let all = Arc::new(MapSet::all());
    // (and a Werft one metre higher as the room's map: the first map's floor is not where the joiner stands)
    let lifted = variant(werft, false, 1.0, |x| if x < 0.0 { "rot" } else { "blau" }).map(|m| Arc::new(MapSet::new(vec![(0, werft.clone()), (1, m)]).unwrap_or_else(|| MapSet::one(0, werft.clone()))));
    let mut rooms: Vec<(Arc<MapSet>, u8, &str)> = all.ids().map(|id| (all.clone(), id, game1_core::map::MAPS.iter().find(|m| m.id == id).map_or("?", |m| m.name))).collect();
    if let Some(l) = lifted {
        rooms.push((l, 1, "der Werft 1 m höher"));
    }
    for (maps, id, name) in &rooms {
        let (id, name) = (*id, *name);
        for (wname, weather) in [("LAN", crate::local::LOCAL), ("klar", Weather::CLEAR), ("typisch", Weather::TYPICAL)] {
            {
                let (joined, corr, near, err, resets) = late_run(maps, id, weather);
                c.check(joined == 4, || format!("late joiners on {} ({}): {} of 4 got a snapshot", name, wname, joined));
                if weather != Weather::TYPICAL {
                    c.check(corr == near && resets >= 8, || format!("late joiners on {} ({}): {} corrections after the first snapshot ({} next to another figure, error up to {:.3} m), {} resets", name, wname, corr, near, err, resets));
                }
                c.note(&format!(
                    "late joiners on {} ({}): 4 joined, corrections in the 30 ticks after the first snapshot {} ({} next to another figure), error up to {:.3} m; resets of the prediction {}",
                    name, wname, corr, near, err, resets
                ));
            }
        }
    }
}

/// one room of late_joiners -> (joiners with a snapshot, corrections after it, of those next to another figure, the
/// largest error, the joiners' resets of their prediction)
fn late_run(maps: &Arc<MapSet>, id: u8, weather: Weather) -> (usize, u32, u32, f64, u64) {
    let cfg = MatchConfig { bots: 3, bot_fire: false, setup: SETUP_TICKS, seed: 71, ..MatchConfig::default() };
    let mut l = Local::with_maps(71, ServerOptions::default(), cfg, maps.clone());
    l.tick_log = Some(BTreeMap::new());
    l.add_client("Ersteller", false, Weather::CLEAR, 0);
    l.choose(0, Setup { map: id, mode: MODE_FFA, difficulty: DIFF_MEDIUM });
    for k in 0..4u64 {
        l.add_client(&format!("Spät {}", k + 1), k == 3, weather, 3000 + k * 1517);
    }
    let mut d = Drivers::new(5, 71, false);
    let nav = |cl: &NetClient<Mover>| -> Arc<Map> {
        let m = cl.newest().and_then(Room::of_snapshot).map_or(maps.first().0, |r| r.map_at(cl.tick()));
        maps.get(m).unwrap_or_else(|| maps.first().1).clone()
    };
    let mut first: Vec<Option<u32>> = vec![None; 5];
    for _ in 0..10_500 {
        l.step_ms(&mut |k, cl| {
            let m = nav(cl);
            d.input(&m, k, cl)
        });
        if let Some(m) = l.room_match_mut() {
            if !m.recording() {
                m.set_record(true);
            }
        }
        for (k, f) in first.iter_mut().enumerate().skip(1) {
            if f.is_none() {
                *f = l.clients[k].client.newest().map(|s| s.tick);
            }
        }
    }
    let (mut corr, mut near, mut err, mut resets) = (0u32, 0u32, 0.0f64, 0u64);
    for (k, f) in first.iter().enumerate().skip(1) {
        let Some(f) = *f else { continue };
        let cl = &l.clients[k];
        resets += cl.client.predictor().stats().resets;
        let mine: Vec<u32> = l.corrected_at.iter().filter(|(j, t)| *j == k && (0..30).contains(&tick_diff(*t, f))).map(|(_, t)| *t).collect();
        corr += mine.len() as u32;
        if let Some(log) = &l.tick_log {
            near += mine.iter().filter(|t| near_other(log, cl.client.own_id(), **t)).count() as u32;
        }
        // (its first corrections are these: none came before its first snapshot)
        err = cl.client.predictor().stats().errors.iter().take(mine.len()).fold(err, |a, e| a.max(*e as f64));
    }
    (first.iter().skip(1).filter(|f| f.is_some()).count(), corr, near, err, resets)
}

/// the practice in Team: the HUD, the scoreboard by team, the jackets of both teams in the picture
fn practice(c: &mut Ctx, werft: &Arc<Map>) {
    use game::input::Input;
    let (amap, _) = crate::play::Controls::map();
    let mut input = Input::new(amap);
    input.set_require_lock(false);
    let mut p = Play::practice_with("Ich", 7, Setup { map: 0, mode: MODE_TEAM, ..Setup::default() }, Arc::new(MapSet::one(0, werft.clone())), 9);
    let mut now = 1_000_000_000u64;
    let mut sides = [0u32; 3];
    for _ in 0..240 {
        now += 16_666_667;
        let f = p.frame(now, &mut input, true, 1.0);
        input.end_frame();
        p.fx.clear();
        for (_, s) in &f.sides {
            sides[*s as usize % 3] += 1;
        }
    }
    let rows = p.scores();
    let by = |t: u8| rows.iter().filter(|r| r.team == t).count();
    let hud = p.hud.clone();
    c.check(hud.round.is_some_and(|r| r.mode == MODE_TEAM && r.phase == PHASE_PLAY && r.round == 1) && (hud.team == TEAM_RED || hud.team == TEAM_BLUE) && by(TEAM_RED) == 4 && by(TEAM_BLUE) == 4, || format!("the practice in Team: {:?}, own team {}, scoreboard red {} blue {}", hud.round, hud.team, by(TEAM_RED), by(TEAM_BLUE)));
    c.check(sides[1] > 0 && sides[2] > 0 && sides[0] == 0 && (hud.secs - (ROUND_TICKS / RATE) as f64).abs() < 6.0, || format!("the picture's teams {:?}, {:.1} s left", sides, hud.secs));
    if let Some(m) = p.local_match_mut() {
        m.room_mut().red = 0;
        m.room_mut().blue = 2;
        m.end_round();
    }
    // (the fire held all the time: from the standing still on, and the others' 100 ms later, no shot shows)
    input.button(game::input::MOUSE_LEFT, true);
    let mut late = 0;
    for k in 0..90 {
        now += 16_666_667;
        p.frame(now, &mut input, true, 1.0);
        input.end_frame();
        if k >= 50 {
            late += p.fx.iter().filter(|x| matches!(x, crate::scene::Fx::Muzzle { .. } | crate::scene::Fx::MuzzleOwn { .. } | crate::scene::Fx::Tracer { .. } | crate::scene::Fx::TracerOwn { .. })).count();
        }
        p.fx.clear();
    }
    input.button(game::input::MOUSE_LEFT, false);
    let hud = &p.hud;
    let won = hud.team == TEAM_BLUE;
    c.check(hud.round.is_some_and(|r| r.phase == PHASE_END && r.winner == TEAM_BLUE as u16) && hud.won == won && hud.secs > 5.0 && hud.secs < 8.0, || format!("the end in the practice: {:?}, won {} ({} s)", hud.round, hud.won, hud.secs));
    c.check(late == 0, || format!("{} shots shown in the practice 0.8 s after the round's end", late));
}

/// a snapshot as it was before the rounds: no room entity, no team in the info field
fn old_layout(s: &Snapshot) -> Snapshot {
    let mut o = s.clone();
    o.remove(ROOM_ID);
    for e in o.ents.iter_mut().filter(|e| e.state.kind == KIND_FIG) {
        e.state.fields[F_INFO] &= !(3 << INFO_TEAM_SHIFT);
    }
    o
}

fn sizes(c: &mut Ctx, werft: &Arc<Map>) {
    let schema = schema();
    let base = Match::empty_baseline();
    let ticks = if c.quick { 1200 } else { 3600 };
    let mut line = String::new();
    for (name, mode) in [("free-for-all", MODE_FFA), ("Team", MODE_TEAM)] {
        let mut m = Match::new(MatchConfig { bots: 16, seed: 7, mode, ..MatchConfig::default() }, werft.clone());
        let (mut prev, mut prev_old): (Option<Snapshot>, Option<Snapshot>) = (None, None);
        let (mut sum, mut sum_old, mut most, mut most_old, mut n) = (0usize, 0usize, 0usize, 0usize, 0usize);
        let (mut full, mut full_old) = (0, 0);
        for t in 1..=ticks {
            m.step(t, DT, &[]);
            if t % 2 != 0 {
                continue;
            }
            let mut snap = Snapshot::new(t);
            m.snapshot(t, &mut snap);
            let old = old_layout(&snap);
            if let (Some(p), Some(po)) = (&prev, &prev_old) {
                let (b, bo) = (full_bits(&schema, Some(p), &snap, Some(&base)).div_ceil(8), full_bits(&schema, Some(po), &old, Some(&base)).div_ceil(8));
                sum += b;
                sum_old += bo;
                most = most.max(b);
                most_old = most_old.max(bo);
                n += 1;
            }
            full = full_bits(&schema, Some(&base), &snap, Some(&base)).div_ceil(8);
            full_old = full_bits(&schema, Some(&base), &old, Some(&base)).div_ceil(8);
            prev = Some(snap);
            prev_old = Some(old);
        }
        let n = n.max(1);
        c.check(most < 1100 && full < 1100 && sum <= sum_old + 4 * n, || format!("{}: snapshots up to {} bytes (before {}), {:.1} on the average (before {:.1}), the full state {} (before {})", name, most, most_old, sum as f64 / n as f64, sum_old as f64 / n as f64, full, full_old));
        line += &format!(" {}: deltas {:.1} bytes on the average, up to {} (without the room entity and the team bits {:.1}, up to {}), the full state {} ({});", name, sum as f64 / n as f64, most, sum_old as f64 / n as f64, most_old, full, full_old);
    }
    c.note(&format!("snapshots of 16 bots every 2 ticks for {} s, the entities' bytes:{}", ticks / RATE, line));
    // a session: 12 bots on the server and 4 clients, typical weather, Team: the largest snapshot sent
    for (name, mode) in [("free-for-all", MODE_FFA), ("Team", MODE_TEAM)] {
        let mut l = Local::new(19, ServerOptions::default(), MatchConfig { bots: 12, seed: 19, mode, ..MatchConfig::default() }, werft.clone());
        for k in 0..4 {
            l.add_client(&format!("Größe {}", k + 1), k == 3, Weather::TYPICAL, k as u64 * 80);
        }
        let mut d = Drivers::new(4, 19, true);
        for _ in 0..if c.quick { 4000 } else { 10_000 } {
            l.step_ms(&mut |k, cl| d.input(werft, k, cl));
        }
        let ss = l.server.stats();
        c.check(l.playing() == 4 && ss.max_snapshot <= 1200, || format!("{}: {} playing, a snapshot of {} bytes", name, l.playing(), ss.max_snapshot));
        c.note(&format!("a session of 16 figures in {}: snapshots up to {} bytes, {:.0} on the average", name, ss.max_snapshot, ss.snapshot_bytes as f64 / ss.snapshots.max(1) as f64));
    }
}
