// t_match -- the group "match": a room of game 1 on the server (game1_core::sim::Match) without a network.  Sixteen
// bots play a minute: they move, see, shoot and hit, die and come back at free spawn points, nobody sticks in the map,
// deaths are kills plus falls; a player who joins a full room takes a bot's place, and the bot comes back when the
// player leaves; a shot by hand: body and head damage, the end of a figure after enough hits, its return, the
// protection after it; lag compensation in the room: a shot at where the target was ten ticks ago hits with that
// view and misses without it.  The weapons against second ways to compute them: the Streuer's pellets on a capsule, a
// bot's hits on a player exactly a tenth of everybody else's, shells through the map (sphere tracing over every
// triangle) and against moving capsules (small steps), a burst's damage against the formula written out.  The bots'
// difficulty: Mittel fights bit for bit as the bots before the difficulty and the ways (a duel on a flat map without way
// points against the checksums taken before them), with their numbers and their tenth; Leicht, Mittel and Schwer one
// after the other in hits and damage on a player who strafes in front of them, and on the Werft; a bot's hit on a player
// at each difficulty, on a bot all of it.  Also the determinism line of --sums (map, rays, movement, match, networked
// session).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::net::input::NetInput;
use game::net::quant::{angle_q, axis_q, pitch_q, vec_f};
use game::net::server::RoomSim;
use game1_core::bot::Skill;
use game1_core::guns::{pellet_dir, Guns};
use game1_core::map::{fnv, Map, FNV0};
use game1_core::movement::{MoveState, Mover};
use game1_core::rules::*;
use game1_core::shell::{burst_points, first_hit, Shell, Target};
use game1_core::sim::{Event, Match, MatchConfig};
use physics::{Filter, Iso, Vec3};

use crate::{Ctx, Rng};

const DT: f64 = 1.0 / RATE as f64;

/// a room with `bots` bots for `ticks` ticks -> the checksum (every figure's replicated state every tick) and the room
pub fn bot_match(map: &alloc::sync::Arc<Map>, bots: usize, ticks: u32, seed: u64) -> (u64, Match, Vec<Event>) {
    let mut m = Match::new(MatchConfig { bots, seed, ..MatchConfig::default() }, map.clone());
    m.set_record(true);
    let mut h = FNV0;
    let mut events = Vec::new();
    let mut snap = game::net::snapshot::Snapshot::new(0);
    for t in 1..=ticks {
        m.step(t, DT, &[]);
        m.snapshot(t, &mut snap);
        for e in &snap.ents {
            h = fnv(h, &e.id.to_le_bytes());
            for v in &e.state.fields {
                h = fnv(h, &v.to_le_bytes());
            }
        }
        events.extend(m.take_events());
    }
    (h, m, events)
}

/// the line of --sums: map (collision mesh), rays, move (random figures), match (16 bots, a minute), net (a session
/// over the simulated network)
pub fn sums(quick: bool) -> String {
    let map = game1_core::map::werft();
    let rays = crate::t_map::ray_sum(&map, 20_000);
    let (mv, _) = crate::t_move::random_run(&map, 16, 1200, 9);
    let (mt, m, _) = bot_match(&map, 16, if quick { 1200 } else { 3600 }, 7);
    let st = m.stats();
    let (net, values) = crate::t_net::session_sum(&map, quick);
    format!(
        "map={:016x} rays={:016x} move={:016x} match={:016x} net={:016x} (match: {} shots, {} hits, {} kills; net: {} values)",
        map.collision_sum(),
        rays,
        mv,
        mt,
        net,
        st.shots,
        st.hits,
        st.kills,
        values
    )
}

/// figure `id` at `at` with full health, unprotected, weapon w in hand and ready
pub fn place_with(r: &mut Match, id: u16, at: Vec3, w: u8) {
    if let Some(f) = r.figures_mut().get_mut(&id) {
        f.state = MoveState::with(at, w);
        f.safe_until = 0;
        f.health = HEALTH;
    }
}

pub fn place(r: &mut Match, id: u16, at: Vec3) {
    place_with(r, id, at, W_SPARK)
}

pub fn input_at(yaw: f64, pitch: f64, buttons: u16) -> NetInput {
    NetInput { buttons, yaw: angle_q(yaw), pitch: pitch_q(pitch), ..NetInput::default() }
}

pub fn run(c: &mut Ctx) {
    let map = game1_core::map::werft();
    let mover = Mover::default();
    // sixteen bots, a minute
    let ticks = if c.quick { 1200 } else { 3600 };
    let (h, m, events) = bot_match(&map, 16, ticks, 7);
    let (h2, _, _) = bot_match(&map, 16, ticks.min(600), 7);
    let (h3, _, _) = bot_match(&map, 16, ticks.min(600), 7);
    c.check(h2 == h3, || "the same match twice gave other bits".into());
    let st = m.stats();
    c.note(&format!(
        "16 bots, {} s: {} shots {:?}, {} hits ({} heads), {} kills {:?}, {} falls, {} by their own burst, {} bursts, {} spawns, match={:016x}",
        ticks / RATE,
        st.shots,
        st.shots_by,
        st.hits,
        st.heads,
        st.kills,
        st.kills_by,
        st.falls,
        st.own,
        st.bursts,
        st.spawns,
        h
    ));
    c.check(st.shots_by.iter().all(|n| *n > 0) && st.own * 10 <= st.kills, || format!("the bots' weapons: {:?} shots, {:?} kills, {} ended by their own burst", st.shots_by, st.kills_by, st.own));
    c.check(m.figures().len() == 16, || format!("{} figures", m.figures().len()));
    c.check(st.shots > 100 && st.hits > 20 && st.kills > 3, || format!("too little fighting: {:?}", st));
    let deaths: i32 = m.figures().values().map(|f| f.deaths).sum();
    let kills: i32 = m.figures().values().map(|f| f.kills).sum();
    c.check(deaths as u64 == st.kills + st.falls + st.own && kills as u64 == st.kills || st.rounds > 0, || format!("deaths {} kills {} against {:?}", deaths, kills, st));
    // (the figures count this round's: against the kills since it began)
    let since = events.iter().filter_map(|e| if let Event::Begin { tick, .. } = e { Some(*tick) } else { None }).last().unwrap_or(0);
    let mut wrong = 0;
    for (id, f) in m.figures() {
        let ended = |e: &&Event| matches!(e, Event::Kill { tick, .. } if *tick >= since);
        let k = events.iter().filter(ended).filter(|e| matches!(e, Event::Kill { killer, victim, .. } if killer == id && victim != id)).count() as i32;
        let d = events.iter().filter(ended).filter(|e| matches!(e, Event::Kill { victim, .. } if victim == id)).count() as i32;
        wrong += (f.kills != k || f.deaths != d) as u32;
    }
    c.check(wrong == 0, || format!("{} figures whose kills or deaths are not those of the kill events since tick {}", wrong, since));
    // every bot moved and shot
    let mut moved = alloc::collections::BTreeMap::new();
    let mut fired = alloc::collections::BTreeMap::new();
    for e in &events {
        if let Event::Shot { shooter, from, .. } = e {
            *fired.entry(*shooter).or_insert(0u32) += 1;
            moved.entry(*shooter).or_insert((*from, 0.0f64));
        }
    }
    let quiet: Vec<u16> = m.figures().keys().copied().filter(|id| !fired.contains_key(id)).collect();
    c.check(quiet.len() <= 2, || format!("bots that never fired: {:?}", quiet));
    // nobody inside the map (deeper than 2 mm: a landing may leave the capsule between 0 and its skin, and the grid
    // rounds by half a millimetre; the controller pushes such a figure out), health within its bounds
    let r = mover.ctrl.params().radius - 0.002;
    let mut inside = 0;
    let mut hits = Vec::new();
    for f in m.figures().values() {
        if f.state.dead() {
            continue;
        }
        hits.clear();
        let centre = mover.centre(&f.state);
        let half = 0.5 * mover.height(f.state.crouched()) - mover.ctrl.params().radius;
        map.world.overlap(&physics::Shape::capsule(half, r), &Iso::at(centre), &Filter::ALL, &mut hits);
        if !hits.is_empty() {
            inside += 1;
        }
        c.check((0..=HEALTH).contains(&f.health), || format!("health {}", f.health));
    }
    c.check(inside == 0, || format!("{} figures inside the map", inside));
    // the bots walked: the spread of their positions over the match
    let mut far = 0;
    let first: Vec<Vec3> = events.iter().filter_map(|e| if let Event::Spawn { id, spawn, .. } = e { Some((*id, *spawn)) } else { None }).take(16).map(|(_, s)| map.spawns[s].feet).collect();
    for (f, s) in m.figures().values().zip(first.iter()) {
        if (f.state.feet() - *s).length() > 3.0 {
            far += 1;
        }
    }
    c.check(far >= 8, || format!("only {} of 16 bots away from where they started", far));

    bots(c, &map, &events);

    // a full room: a player takes a bot's place, and leaving brings it back
    let mut full = Match::new(MatchConfig { bots: 16, ..MatchConfig::default() }, map.clone());
    let p = full.join_player("Anna");
    c.check(p.is_some() && full.figures().len() == 16 && full.figures().values().filter(|f| f.is_bot()).count() == 15, || format!("join into a full room: {:?}, {} figures", p, full.figures().len()));
    if let Some(p) = p {
        full.leave(p);
        c.check(full.figures().len() == 16 && full.figures().values().all(|f| f.is_bot()), || "the bot did not come back".into());
    }

    // a shot by hand: A at (-10.5, 0, 8) looks south at B at (-10.5, 0, 17)
    let mut r = Match::new(MatchConfig::default(), map.clone());
    let a = r.join_player("A").unwrap_or(0);
    let b = r.join_player("B").unwrap_or(0);
    let pa = Vec3::new(-10.5, 0.0, 8.0);
    let pb = Vec3::new(-10.5, 0.0, 17.0);
    place(&mut r, a, pa);
    place(&mut r, b, pb);
    let mut tick = 100u32;
    let still = NetInput::default();
    for _ in 0..20 {
        tick += 1;
        r.step(tick, DT, &[(a, still, true), (b, still, true)]);
    }
    let eye = mover.eye(&r.figures()[&a].state);
    let chest = r.figures()[&b].state.feet() + Vec3::new(0.0, 0.9, 0.0);
    let head = r.figures()[&b].state.feet() + Vec3::new(0.0, 1.62, 0.0);
    let aim = |to: Vec3| {
        let d = to - eye;
        (crate::look_yaw(d.x, d.z), physics::math::atan2(d.y, Vec3::new(d.x, 0.0, d.z).length()))
    };
    let (y1, p1) = aim(chest);
    tick += 1;
    r.step(tick, DT, &[(a, input_at(y1, p1, BTN_FIRE), true), (b, still, true)]);
    c.check(r.figures()[&b].health == HEALTH - 180, || format!("a body hit left {} health", r.figures()[&b].health));
    let (y2, p2) = aim(head);
    for _ in 0..GUNS[0].fire_ticks {
        tick += 1;
        r.step(tick, DT, &[(a, input_at(y2, p2, BTN_FIRE), true), (b, still, true)]);
    }
    c.check(r.figures()[&b].health == HEALTH - 180 - 360, || format!("a head shot left {} health", r.figures()[&b].health));
    c.check(rules_hits(&r, a) == 2, || "the shooter's hit counter".into());
    // shoot until B is down
    let mut down_at = None;
    for _ in 0..200 {
        tick += 1;
        r.step(tick, DT, &[(a, input_at(y1, p1, BTN_FIRE), true), (b, still, true)]);
        if r.figures()[&b].state.dead() {
            down_at = Some(tick);
            break;
        }
    }
    c.check(down_at.is_some() && r.figures()[&a].kills == 1 && r.figures()[&b].deaths == 1 && r.figures()[&b].killer == a, || "B was not ended by A".into());
    // B comes back after RESPAWN_TICKS, protected, with full health and magazine
    if let Some(t0) = down_at {
        let mut back = None;
        for _ in 0..RESPAWN_TICKS + 5 {
            tick += 1;
            r.step(tick, DT, &[(a, still, true), (b, still, true)]);
            if back.is_none() && !r.figures()[&b].state.dead() {
                back = Some(tick - t0);
            }
        }
        let f = &r.figures()[&b];
        c.check(back == Some(RESPAWN_TICKS), || format!("back after {:?} ticks", back));
        c.check(f.health == HEALTH && f.state.guns() == Guns::full(W_SPARK) && (f.safe_until.wrapping_sub(tick) as i32) > 0, || "after coming back: health, magazine, protection".into());
    }

    // lag compensation: B runs along x; A shoots at where B was 10 ticks ago with that view (hit) and without (miss)
    let mut r = Match::new(MatchConfig::default(), map.clone());
    r.set_record(true);
    let a = r.join_player("A").unwrap_or(0);
    let b = r.join_player("B").unwrap_or(0);
    place(&mut r, a, pa);
    place(&mut r, b, Vec3::new(-14.0, 0.0, 17.0));
    let run = NetInput { move_z: axis_q(1.0), yaw: angle_q(-core::f64::consts::FRAC_PI_2), ..NetInput::default() }; // along +x
    let mut trail = Vec::new();
    let mut results = Vec::new();
    for k in 0..60 {
        tick += 1;
        let mut ia = still;
        if k == 40 || k == 50 {
            let seen: Vec3 = trail[trail.len() - 10];
            let (y, p) = aim(seen + Vec3::new(0.0, 0.9, 0.0));
            ia = input_at(y, p, BTN_FIRE);
            ia.view = if k == 40 { 10 * 256 } else { 0 };
        }
        r.step(tick, DT, &[(a, ia, true), (b, run, true)]);
        trail.push(r.figures()[&b].state.feet());
        for e in r.take_events() {
            if let Event::Shot { hit, view, .. } = e {
                results.push((view, hit.is_some()));
            }
        }
    }
    c.check(results == [(2560, true), (0, false)], || format!("lag compensated shots (view, hit): {:?}", results));

    weapons(c, &map);
    difficulty(c, &map);
    shells(c, &map);
    bursts(c, &map);
}

/// the duel's checksums of the bots before the difficulty and the ways (taken with the code of f062f200, 2026-12-04):
/// (seed, hash) of duel_run for a minute
const DUEL_BEFORE: [(u64, u64); 3] = [(1, 0xda01_e1d2_37fc_685c), (2, 0xce52_ada4_ae1d_d72e), (3, 0x605c_4d40_34b7_0dc4)];

/// the bots' difficulty (see the module header)
fn difficulty(c: &mut Ctx, map: &alloc::sync::Arc<Map>) {
    // Mittel: the numbers of the bots before, the tenth, the default everywhere
    let m = Skill::of(DIFF_MEDIUM);
    let before = Skill { react: 14, react_spread: 10, error: 0.10, settle: 0.94, jitter: 0.004, turn: 7.0, fire_cone: 0.025, sight: 60.0, fov: 1.2, likes: [7, 5, 4, 4], ..m };
    c.check(m == before && Skill::default() == m && BOT_ON_PLAYER_TENTHS[DIFF_MEDIUM as usize] == 1 && MatchConfig::default().difficulty == DIFF_MEDIUM, || format!("Mittel is not the bot before: {:?}, {} tenths", m, BOT_ON_PLAYER_TENTHS[DIFF_MEDIUM as usize]));
    // the duel: Mittel bit for bit the bot before; hits, damage and kills of each difficulty
    let mut got = [[0u64; 4]; DIFFICULTIES];
    for (seed, want) in DUEL_BEFORE {
        for d in 0..DIFFICULTIES as u8 {
            // (without blocking, as the bots before: at 16 m the two touch only when the player comes back at a spawn
            // point the bot stands on, crowd::free_spot)
            let r = duel_run(MatchConfig { seed, difficulty: d, block: false, ..MatchConfig::default() }, 3600);
            if d == DIFF_MEDIUM {
                c.check(r.hash == want, || format!("the duel of seed {} with Mittel: {:016x}, the bots before gave {:016x} ({:?})", seed, r.hash, want, r));
            }
            for (k, v) in [r.shots, r.hits, r.taken as u64, r.kills].into_iter().enumerate() {
                got[d as usize][k] += v;
            }
        }
    }
    // (hits of the shots: Schwer takes the weapon for the distance and shoots no more often)
    let order = |k: usize| got[0][k] < got[1][k] && got[1][k] < got[2][k];
    let share = |d: usize| got[d][1] as f64 / got[d][0].max(1) as f64;
    c.check(share(0) < share(1) && share(1) < share(2) && order(2) && order(3), || format!("the duel, three minutes (shots, hits, tenths taken, kills): Leicht {:?}, Mittel {:?}, Schwer {:?}", got[0], got[1], got[2]));
    let rate = |d: usize| format!("{} {:.0} hits a minute ({:.0} % of {:.0} shots), {:.1} points of damage, {:.1} kills", DIFF_NAMES[d], got[d][1] as f64 / 3.0, 100.0 * got[d][1] as f64 / got[d][0].max(1) as f64, got[d][0] as f64 / 3.0, got[d][2] as f64 / 3.0 / HEALTH_UNIT as f64, got[d][3] as f64 / 3.0);
    c.note(&format!("a bot against a player who strafes 16 m in front of it, a minute (the mean of three): {}; {}; {}", rate(0), rate(1), rate(2)));
    // on the Werft: three bots of a difficulty and a player who stands in the open (they fight each other too), a minute
    let mut werft = [[0u64; 3]; DIFFICULTIES];
    // (and how often a bot went into cover, hurt or to reload, and the ticks it spent there: Schwer only)
    let mut cover = [[0u64; 2]; DIFFICULTIES];
    for seed in [3u64, 4, 5] {
        for d in 0..DIFFICULTIES as u8 {
            let mut r = Match::new(MatchConfig { bots: 3, seed, difficulty: d, ..MatchConfig::default() }, map.clone());
            let p = r.join_player("Ziel").unwrap_or(0);
            r.set_record(true);
            let still = NetInput::default();
            let mut was: alloc::collections::BTreeMap<u16, bool> = alloc::collections::BTreeMap::new();
            for t in 1..=3600u32 {
                if t == 1 {
                    place(&mut r, p, Vec3::new(0.0, 0.0, 14.5));
                }
                r.step(t, DT, &[(p, still, true)]);
                for (id, f) in r.figures() {
                    let now = f.bot.as_ref().is_some_and(|b| b.cover().is_some());
                    cover[d as usize][0] += (now && !was.get(id).copied().unwrap_or(false)) as u64;
                    cover[d as usize][1] += now as u64;
                    was.insert(*id, now);
                }
                for e in r.take_events() {
                    match e {
                        Event::Hit { victim, taken, .. } if victim == p => {
                            werft[d as usize][0] += 1;
                            werft[d as usize][1] += taken as u64;
                        }
                        Event::Kill { victim, killer, .. } if victim == p && killer != p => werft[d as usize][2] += 1,
                        _ => {}
                    }
                }
            }
        }
    }
    let worder = |k: usize| werft[0][k] < werft[1][k] && werft[1][k] < werft[2][k];
    c.check(worder(0) && worder(1), || format!("three bots and a player on the Werft, three minutes (hits on it, tenths taken, kills): Leicht {:?}, Mittel {:?}, Schwer {:?}", werft[0], werft[1], werft[2]));
    c.check(cover[0][0] == 0 && cover[1][0] == 0 && cover[2][0] > 0, || format!("into cover (times, ticks): Leicht {:?}, Mittel {:?}, Schwer {:?}", cover[0], cover[1], cover[2]));
    let wrate = |d: usize| format!("{} {:.1} hits, {:.1} points, {:.2} kills, into cover {} times ({:.1} s)", DIFF_NAMES[d], werft[d][0] as f64 / 3.0, werft[d][1] as f64 / 3.0 / HEALTH_UNIT as f64, werft[d][2] as f64 / 3.0, cover[d][0], cover[d][1] as f64 / RATE as f64);
    c.note(&format!("three bots and a player who stands in the open on the Werft, a minute (the mean of three): {}; {}; {}", wrate(0), wrate(1), wrate(2)));
    // a bot's hit on a player at each difficulty; on a bot, and a player's, all of it
    let mut line = String::new();
    for d in 0..DIFFICULTIES as u8 {
        let mut r = Match::new(MatchConfig { bots: 2, bot_fire: false, difficulty: d, ..MatchConfig::default() }, map.clone());
        let bots: Vec<u16> = r.figures().keys().copied().collect();
        let p = [r.join_player("P").unwrap_or(0), r.join_player("Q").unwrap_or(0)];
        let mut tick = 100;
        let (on_player, _, _) = duel(&mut r, &mut tick, bots[0], p[0], W_SPARK, 9.0);
        let (on_bot, _, _) = duel(&mut r, &mut tick, bots[0], bots[1], W_SPARK, 9.0);
        let (player, _, _) = duel(&mut r, &mut tick, p[1], p[0], W_SPARK, 9.0);
        let (head, _, _) = duel(&mut r, &mut tick, bots[0], p[1], W_RIFLE, 9.0);
        let tenths = BOT_ON_PLAYER_TENTHS[d as usize];
        c.check(on_player == 18 * tenths && head == 70 * tenths && on_bot == 180 && player == 180, || format!("{}: a bot's hit took {} and {} of a player ({} tenths), {} of a bot, a player's {}", DIFF_NAMES[d as usize], on_player, head, tenths, on_bot, player));
        line += &format!(" {} {} and {} ({} tenths);", DIFF_NAMES[d as usize], on_player, head, tenths);
    }
    c.check(BOT_ON_PLAYER_TENTHS[0] <= BOT_ON_PLAYER_TENTHS[1] && BOT_ON_PLAYER_TENTHS[1] < BOT_ON_PLAYER_TENTHS[2], || format!("the tenths {:?}", BOT_ON_PLAYER_TENTHS));
    c.note(&format!("a bot's hit with the Funkenwerfer and the Praezisionsgewehr on a player in tenths of a point:{} on a bot 180 at each", line));
}

/// the distance from a point to an upright capsule's axis (half: from its centre to the middle of a cap)
pub fn axis_distance(p: Vec3, centre: Vec3, half: f64) -> f64 {
    let y = (p.y - centre.y).clamp(-half, half);
    Vec3::new(p.x - centre.x, p.y - centre.y - y, p.z - centre.z).length()
}

/// does a ray come within r of a capsule's axis: the distance is convex along the ray, so a search by thirds finds its
/// least value
pub fn ray_meets(from: Vec3, dir: Vec3, centre: Vec3, half: f64, r: f64) -> bool {
    let (mut a, mut b) = (0.0, RANGE);
    for _ in 0..200 {
        let (x, y) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
        if axis_distance(from + dir * x, centre, half) < axis_distance(from + dir * y, centre, half) { b = y } else { a = x }
    }
    axis_distance(from + dir * a, centre, half) <= r
}

/// one shot of weapon w by `a` (`gap` metres north of `b`) at b's chest -> the health b lost, the Streuer's pellets that a second
/// computation sees on its capsule, the ticks the shot took to reach it
pub fn duel(r: &mut Match, tick: &mut u32, a: u16, b: u16, w: u8, gap: f64) -> (i32, i32, u32) {
    let mover = Mover::default();
    let others: Vec<u16> = r.figures().keys().copied().collect();
    let still: Vec<(u16, NetInput, bool)> = others.iter().map(|id| (*id, NetInput::default(), true)).collect();
    for (k, id) in others.iter().enumerate() {
        place(r, *id, Vec3::new(20.0, 0.0, -15.0 + 3.0 * k as f64));
    }
    place_with(r, a, Vec3::new(-10.5, 0.0, 8.0), w);
    place(r, b, Vec3::new(-10.5, 0.0, 8.0 + gap));
    for _ in 0..20 {
        *tick += 1;
        r.step(*tick, DT, &still);
    }
    for id in [a, b] {
        if let Some(f) = r.figures_mut().get_mut(&id) {
            f.safe_until = 0;
            f.health = HEALTH;
        }
    }
    let eye = mover.eye(&r.figures()[&a].state);
    let centre = mover.centre(&r.figures()[&b].state);
    let d = centre - eye;
    let i = input_at(crate::look_yaw(d.x, d.z), physics::math::atan2(d.y, Vec3::new(d.x, 0.0, d.z).length()), BTN_FIRE | want_weapon(w));
    let with = |i: NetInput| -> Vec<(u16, NetInput, bool)> { still.iter().map(|s| if s.0 == a { (a, i, true) } else { *s }).collect() };
    *tick += 1;
    // (a bot's own thoughts are not asked: an input given for it comes first)
    r.step(*tick, DT, &with(i));
    let t0 = *tick;
    let shots = r.figures()[&a].state.shots();
    let half = 0.5 * mover.height(false) - mover.ctrl.params().radius;
    let (yaw, pitch) = (game::net::quant::angle_f(i.yaw), game::net::quant::pitch_f(i.pitch));
    let pellets = (0..PELLETS).filter(|k| ray_meets(eye, pellet_dir(yaw, pitch, shots, *k), centre, half, mover.ctrl.params().radius)).count() as i32;
    for _ in 0..60 {
        if r.figures()[&b].health != HEALTH {
            break;
        }
        *tick += 1;
        r.step(*tick, DT, &with(NetInput { buttons: want_weapon(w), ..i }));
    }
    (HEALTH - r.figures()[&b].health, pellets, *tick - t0)
}

/// how the bots used their weapons in a match (its events), and that an empty magazine means another weapon
fn bots(c: &mut Ctx, map: &alloc::sync::Arc<Map>, events: &[Event]) {
    // how far away each weapon's victims stood
    let mut far: [Vec<f64>; WEAPONS] = Default::default();
    let mut close = f64::INFINITY;
    for e in events {
        if let Event::Shot { weapon, from, dir, hit, at, .. } = e {
            if let (Some(_), Some(at)) = (hit, at) {
                far[*weapon as usize].push((*at - *from).length());
            }
            if *weapon == W_LAUNCHER {
                close = close.min(map.world.ray_cast(*from, *dir, RANGE, &Filter::ALL).map_or(RANGE, |(_, h)| h.t));
            }
        }
    }
    let mean = |w: u8| {
        let v = &far[w as usize];
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    let (near, mid, rifle) = (mean(W_SCATTER), mean(W_SPARK), mean(W_RIFLE));
    c.check(near < mid && mid < rifle && near < 9.0 && rifle > 14.0, || format!("hits at {:.1} m with the Streuer, {:.1} m with the Funkenwerfer, {:.1} m with the Praezisionsgewehr", near, mid, rifle));
    // (a bot looks along its view at the start of the tick and shoots at its end: a few centimetres on)
    c.check(close > 4.0, || format!("a bot shot the Werfer at the map {:.2} m away", close));
    // a room where hits do not hurt, so that they shoot until the magazine is empty: then another weapon with rounds,
    // not the reload (but where nobody is left in sight)
    let mut m = Match::new(MatchConfig { bots: 16, seed: 23, damage: false, ..MatchConfig::default() }, map.clone());
    let (mut empty, mut other) = (0, 0);
    let mut before: Vec<(u16, Guns)> = Vec::new();
    for t in 1..=c.n(7200).max(2400) as u32 {
        m.step(t, DT, &[]);
        for (id, f) in m.figures() {
            let Some((_, old)) = before.iter().find(|b| b.0 == *id) else { continue };
            let g = f.state.guns();
            // (another one has rounds; the Werfer does not count, the opponent may stand too near for it)
            let more = (0..WEAPONS as u8).any(|w| w != g.held && w != W_LAUNCHER && g.rounds[w as usize] > 0);
            empty += (g.held == old.held && g.ammo() == 0 && old.ammo() > 0 && more) as u32;
            other += (g.held != old.held && old.ammo() == 0 && g.ammo() > 0) as u32;
        }
        before = m.figures().iter().map(|(id, f)| (*id, f.state.guns())).collect();
    }
    c.check(empty > 30 && other * 10 >= empty * 9, || format!("{} magazines ran out with rounds in another weapon, {} times the bot took another", empty, other));
    c.note(&format!("the bots hit at {:.1} m with the Streuer, {:.1} m with the Funkenwerfer, {:.1} m with the Praezisionsgewehr on the average; {} magazines ran out with rounds in another weapon, {} times they took another; the Werfer never at the map nearer than {:.1} m", near, mid, rifle, empty, other, close));
}

/// every weapon's damage, from a bot or a player to a bot or a player
fn weapons(c: &mut Ctx, map: &alloc::sync::Arc<Map>) {
    let mut r = Match::new(MatchConfig { bots: 2, bot_fire: false, ..MatchConfig::default() }, map.clone());
    let bots: Vec<u16> = r.figures().keys().copied().collect();
    let p = [r.join_player("P").unwrap_or(0), r.join_player("Q").unwrap_or(0)];
    c.check(bots.len() == 2 && p[0] != 0 && p[1] != 0, || "two bots and two players".into());
    let mut tick = 100;
    let mut line = String::new();
    for w in 0..WEAPONS as u8 {
        let (full, n, ticks) = duel(&mut r, &mut tick, p[0], p[1], w, 9.0);
        // tenths of a point, the numbers of docs/GAME1.md
        let want = [180, 90 * n, 700, 700][w as usize];
        c.check(full == want && n > 0, || format!("{}: a player took {} from a player, expected {} ({} pellets)", GUNS[w as usize].name, full, want, n));
        let (bot, n2, _) = duel(&mut r, &mut tick, p[0], bots[0], w, 9.0);
        c.check(bot * n == full * n2 || w != W_SCATTER && bot == full, || format!("{}: a bot took {} from a player, a player {}", GUNS[w as usize].name, bot, full));
        let (among, n3, _) = duel(&mut r, &mut tick, bots[0], bots[1], w, 9.0);
        c.check(if w == W_SCATTER { among == 90 * n3 } else { among == want }, || format!("{}: a bot took {} from a bot, expected all of it ({})", GUNS[w as usize].name, among, want));
        let (tenth, n4, _) = duel(&mut r, &mut tick, bots[0], p[0], w, 9.0);
        c.check(if w == W_SCATTER { tenth == 9 * n4 } else { tenth * 10 == want } && tenth > 0, || format!("{}: a player took {} from a bot, expected a tenth of {}", GUNS[w as usize].name, tenth, want));
        line += &format!(" {} {} ({} from a bot);", GUNS[w as usize].name, full, tenth);
        if w == W_LAUNCHER {
            // 9 m from eye to axis less the capsule's and the ball's radius at 25 m/s
            let way = (9.0 - Mover::default().ctrl.params().radius - SHELL_RADIUS) / SHELL_SPEED * RATE as f64;
            c.check((ticks as f64 - way).abs() <= 1.5, || format!("the shell took {} ticks, expected {:.1}", ticks, way));
        } else {
            c.check(ticks == 0, || format!("{}: the hit came {} ticks after the shot", GUNS[w as usize].name, ticks));
        }
    }
    // the Streuer next to its target: all eight pellets, 72 points
    let (all, n, _) = duel(&mut r, &mut tick, p[0], p[1], W_SCATTER, 2.5);
    let (tenth, _, _) = duel(&mut r, &mut tick, bots[0], p[0], W_SCATTER, 2.5);
    c.check((all, tenth, n) == (720, 72, 8), || format!("the Streuer at 2.5 m: {} from a player, {} from a bot, {} pellets", all, tenth, n));
    c.note(&format!("damage in tenths of a point, player to player and to bot, bot to bot alike:{}", line));
    // the head: 36 and 140, the Streuer and the Werfer know none
    for (w, g) in GUNS.iter().enumerate() {
        let (body, head) = ([18, 9, 70, 70][w], [36, 9, 70, 140][w]);
        c.check((g.damage, g.head) == (body, head), || format!("{}: {:?}", g.name, g));
    }
    let eye_to_head = {
        let (a, b) = (p[0], p[1]);
        duel(&mut r, &mut tick, a, b, W_RIFLE, 9.0);
        for _ in 0..GUNS[W_RIFLE as usize].fire_ticks {
            tick += 1;
            r.step(tick, DT, &[(a, NetInput::default(), true)]);
        }
        let mover = Mover::default();
        let eye = mover.eye(&r.figures()[&a].state);
        place(&mut r, b, Vec3::new(-10.5, 0.0, 17.0));
        let d = r.figures()[&b].state.feet() + Vec3::new(0.0, 1.62, 0.0) - eye;
        tick += 1;
        let i = input_at(crate::look_yaw(d.x, d.z), physics::math::atan2(d.y, Vec3::new(d.x, 0.0, d.z).length()), BTN_FIRE);
        r.step(tick, DT, &[(a, i, true), (b, NetInput::default(), true)]);
        r.figures()[&b].state.dead() && r.figures()[&b].killed_by_head && r.figures()[&b].killer == a
    };
    c.check(eye_to_head, || "a head shot with the Praezisionsgewehr does not end a figure".into());
    // the one that came back holds the weapon it held, full, and its counter of shots went on
    let shots = r.figures()[&p[0]].state.shots();
    let at = r.figures()[&p[0]].state.feet();
    place_with(&mut r, p[0], at - Vec3::new(0.0, 100.0, 0.0), W_RIFLE);
    if let Some(f) = r.figures_mut().get_mut(&p[0]) {
        let mut g = f.state.guns();
        g.shots = shots;
        g.put(&mut f.state);
    }
    r.set_record(true);
    for _ in 0..RESPAWN_TICKS + 2 {
        tick += 1;
        r.step(tick, DT, &[(p[0], NetInput::default(), true)]);
    }
    let g = r.figures()[&p[0]].state.guns();
    c.check(g == Guns { shots, ..Guns::full(W_RIFLE) }, || format!("after coming back: {:?}", g));
    let fell = r.take_events().iter().any(|e| matches!(e, Event::Kill { killer, victim, weapon: W_NONE, .. } if killer == victim && *victim == p[0]));
    c.check(fell, || "a fall is no kill without a weapon".into());
    // a burst at one's own feet: half of it, no hit for the shooter
    let hits = r.stats().hits;
    place_with(&mut r, p[0], Vec3::new(-10.5, 0.0, 8.0), W_LAUNCHER);
    let mut burst = None;
    for k in 0..40 {
        tick += 1;
        let b = if k == 20 { BTN_FIRE } else { 0 };
        r.step(tick, DT, &[(p[0], input_at(0.0, -1.5, b), true)]);
        for e in r.take_events() {
            if let Event::Burst { at, .. } = e {
                burst = Some(at);
            }
        }
    }
    let f = &r.figures()[&p[0]];
    let mover = Mover::default();
    let half = 0.5 * mover.height(false) - mover.ctrl.params().radius;
    let want = burst.map(|at| 5 * ((60.0 * (1.0 - (axis_distance(at, mover.centre(&f.state), half) - mover.ctrl.params().radius).max(0.0) / 3.0) + 0.5) as i32));
    c.check(Some(HEALTH - f.health) == want && f.health < HEALTH && r.stats().hits == hits, || format!("a burst at one's own feet took {}, expected {:?}; hits {} -> {}", HEALTH - f.health, want, hits, r.stats().hits));
}

/// the squared distance from p to a triangle (Ericson's regions written as the nearest of face, edges and corners)
fn triangle_distance(p: Vec3, t: &[Vec3; 3]) -> f64 {
    let (u, v) = (t[1] - t[0], t[2] - t[0]);
    let n = u.cross(v);
    let nn = n.length_sq();
    let mut best = f64::INFINITY;
    if nn > 0.0 {
        let w = p - t[0];
        let (a, b) = (w.cross(v).dot(n) / nn, u.cross(w).dot(n) / nn);
        if a >= 0.0 && b >= 0.0 && a + b <= 1.0 {
            let h = w.dot(n);
            best = h * h / nn;
        }
    }
    for k in 0..3 {
        let (a, e) = (t[k], t[(k + 1) % 3] - t[k]);
        let s = if e.length_sq() > 0.0 { ((p - a).dot(e) / e.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
        best = best.min((p - a - e * s).length_sq());
    }
    best
}

/// every triangle the map collides with
fn soup(map: &Map) -> Vec<[Vec3; 3]> {
    let (p, i) = map.data.collision_soup();
    let v = |k: u32| Vec3::new(p[k as usize][0] as f64, p[k as usize][1] as f64, p[k as usize][2] as f64);
    i.chunks(3).map(|t| [v(t[0]), v(t[1]), v(t[2])]).collect()
}

/// shells against references without lib/physics: through the map, and against capsules that move through the tick
fn shells(c: &mut Ctx, map: &alloc::sync::Arc<Map>) {
    let tris = soup(map);
    let mut rng = Rng::new(91);
    let mover = Mover::default();
    let (mut worst, mut met, mut free) = (0.0f64, 0, 0);
    // through the map: sphere tracing, a step as long as the nearest triangle is away
    for k in 0..c.n(300).max(60) {
        let s = &map.spawns[rng.below(map.spawns.len())];
        let eye = s.feet + Vec3::new(rng.range(-0.3, 0.3), 1.65, rng.range(-0.3, 0.3));
        let (yaw, pitch) = (angle_q(rng.range(-3.1, 3.1)), pitch_q(rng.range(-0.5, 0.35)));
        let mut sh = Shell::launch(1, 7, eye, yaw, pitch);
        if k % 4 == 3 {
            // (ten times as fast: 4 m a tick, the walls are thinner)
            sh.vel = sh.vel.map(|v| v * 10);
        }
        let start = vec_f(sh.pos);
        let vel = vec_f(sh.vel);
        let dir = vel * (1.0 / vel.length());
        let ticks = 80;
        let reach = vel.length() * ticks as f64 * DT;
        let mut t = 0.0;
        let mut want = None;
        while t < reach {
            let d = tris.iter().map(|x| triangle_distance(start + dir * t, x)).fold(f64::INFINITY, f64::min);
            let gap = physics::math::sqrt(d) - SHELL_RADIUS;
            if gap < 1e-5 {
                want = Some(t);
                break;
            }
            t += gap;
        }
        let mut got = None;
        for age in 1..=ticks {
            let (a, b) = (vec_f(sh.place(age - 1)), vec_f(sh.place(age)));
            if let Some((f, None)) = first_hit(&map.world, a, b, 1, &[]) {
                got = Some((a + (b - a) * f - start).length());
                break;
            }
        }
        // (the grid bends the way by half a millimetre at each tick: along a wall at a glancing angle that is centimetres)
        match (got, want) {
            (Some(g), Some(w)) => {
                met += 1;
                worst = worst.max((g - w).abs());
                c.check((g - w).abs() < 0.12, || format!("a shell from {:?} along {:?} met the map after {:.4} m, the reference {:.4}", start, dir, g, w));
            }
            (None, None) => free += 1,
            (g, w) => {
                let end = g.or(w).unwrap_or(0.0);
                c.check(end > reach - 0.3, || format!("a shell from {:?} along {:?}: {:?} against {:?} of {:.1} m", start, dir, g, w, reach));
            }
        }
    }
    c.note(&format!("shells through the map: {} met it where sphere tracing over {} triangles does (within {:.1} mm), {} flew free", met, tris.len(), worst * 1000.0, free));
    // against capsules moving through a tick: 2000 small steps of both
    let empty = physics::World::new();
    let (r, half) = (mover.ctrl.params().radius, 0.5 * mover.height(false) - mover.ctrl.params().radius);
    let (mut hits, mut misses, mut worst) = (0, 0, 0.0f64);
    for _ in 0..c.n(4000) {
        let a = Vec3::new(rng.range(-5.0, 5.0), rng.range(0.0, 2.0), rng.range(-5.0, 5.0));
        let way = Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.4, 0.4), rng.range(-1.0, 1.0)).normalize_or_zero() * rng.range(0.2, 3.0);
        let targets: Vec<Target> = (1..=3u16)
            .map(|id| {
                let from = a + way * rng.range(0.0, 1.0) + Vec3::new(rng.range(-0.9, 0.9), rng.range(-1.2, 1.2), rng.range(-0.9, 0.9));
                Target { id, shape: mover.shape(false), from, to: from + Vec3::new(rng.range(-0.3, 0.3), rng.range(-0.2, 0.2), rng.range(-0.3, 0.3)) }
            })
            .collect();
        let gap = |t: f64, x: &Target| axis_distance(a + way * t, x.from + (x.to - x.from) * t, half) - r - SHELL_RADIUS;
        // (a figure already around the shell at the tick's start: only its way inwards counts, not this test's)
        if targets.iter().any(|x| gap(0.0, x) < 0.01) {
            continue;
        }
        const N: usize = 2000;
        let mut want = None;
        'steps: for k in 1..=N {
            for x in &targets {
                if gap(k as f64 / N as f64, x) <= 0.0 {
                    want = Some((k as f64 / N as f64, x.id));
                    break 'steps;
                }
            }
        }
        let got = first_hit(&empty, a, a + way, 9, &targets);
        let closest = targets.iter().map(|x| (0..=N).map(|k| gap(k as f64 / N as f64, x)).fold(f64::INFINITY, f64::min)).fold(f64::INFINITY, f64::min);
        match (got, want) {
            (Some((t, Some(id))), Some((w, wid))) => {
                hits += 1;
                worst = worst.max((t - w).abs());
                // (two met within a step: either; a glancing touch lasts some steps)
                c.check((t - w).abs() < 0.02 && (id == wid || (t - w).abs() < 0.001), || format!("a shell met {} at {:.5}, the reference {} at {:.5}", id, t, wid, w));
            }
            (None, None) => misses += 1,
            (g, w) => {
                c.check(closest.abs() < 1e-4, || format!("a shell against moving capsules: {:?}, the reference {:?} (the nearest pass {:.6} m)", g, w, closest));
            }
        }
        // its own shooter is never in its way
        if let Some((_, Some(id))) = got {
            let without = first_hit(&empty, a, a + way, id, &targets);
            c.check(without.is_none_or(|x| x.1 != Some(id)), || "a shell met its own shooter".into());
        }
    }
    c.check(hits > 100 && misses > 100, || format!("{} hits and {} misses of moving capsules", hits, misses));
    c.note(&format!("shells against three moving capsules: {} hits and {} misses as in 2000 small steps (within {:.5} of the tick)", hits, misses, worst));
    // the entity there and back, and a place in whole numbers: the same as the exact one rounded
    for _ in 0..c.n(2000) {
        let s = Shell { owner: 1 + rng.below(255) as u16, born: rng.next_u64() as u32, pos: [0; 3].map(|_| rng.below(80_000) as i32 - 40_000), vel: [0; 3].map(|_| rng.below(51_201) as i32 - 25_600), burst: rng.f() < 0.5 };
        let age = rng.below(241) as u32;
        let p = s.place(age);
        let near = (0..3).all(|k| (p[k] as f64 - s.pos[k] as f64 - s.vel[k] as f64 * age as f64 / 60.0).abs() <= 0.5 + 1e-9);
        if !c.check(Shell::of(&s.state()) == Some(s) && near && (s.at(age as f64) - vec_f(p)).length() < 1e-3, || format!("{:?}: {:?} after {} ticks, {:?}", s, p, age, Shell::of(&s.state()))) {
            break;
        }
    }
}

/// a burst's points against the formula written out, with lines of sight over every triangle
fn bursts(c: &mut Ctx, map: &alloc::sync::Arc<Map>) {
    let tris = soup(map);
    let mover = Mover::default();
    let mut rng = Rng::new(92);
    // Moeller and Trumbore's test of a segment against a triangle
    let blocked = |a: Vec3, b: Vec3| {
        let d = b - a;
        tris.iter().any(|t| {
            let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
            let p = d.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-12 {
                return false;
            }
            let s = a - t[0];
            let u = s.dot(p) / det;
            let q = s.cross(e1);
            let v = d.dot(q) / det;
            let w = e2.dot(q) / det;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0 && w > 0.0 && w < 1.0
        })
    };
    let (mut hurt, mut far, mut hidden, mut most) = (0, 0, 0, 0);
    for _ in 0..c.n(4000) {
        let p = map.nav.points[rng.below(map.nav.points.len())];
        let crouched = rng.f() < 0.3;
        let centre = p + Vec3::new(0.0, 0.5 * mover.height(crouched), 0.0);
        let at = centre + Vec3::new(rng.range(-3.6, 3.6), rng.range(-0.8, 2.4), rng.range(-3.6, 3.6));
        let (r, half) = (mover.ctrl.params().radius, 0.5 * mover.height(crouched) - mover.ctrl.params().radius);
        let d = (axis_distance(at, centre, half) - r).max(0.0);
        let points = if d >= 3.0 { 0 } else { (60.0 * (1.0 - d / 3.0) + 0.5) as i32 };
        let seen = [0.0, half, -half].iter().any(|y| !blocked(at, centre + Vec3::new(0.0, *y, 0.0)));
        let want = if seen { points } else { 0 };
        let got = burst_points(map, &mover, at, crouched, centre);
        // (the rounding of exactly half a point may go either way)
        let exact = 60.0 * (1.0 - d / 3.0);
        let edge = (exact - exact as i32 as f64 - 0.5).abs() < 1e-9;
        c.check(got == want || (edge && (got - want).abs() <= 1), || format!("a burst {:.3} m from a capsule (seen {}): {} points, expected {}", d, seen, got, want));
        most = most.max(got);
        if points == 0 {
            far += 1;
        } else if !seen {
            hidden += 1;
        } else {
            hurt += 1;
        }
    }
    c.check(hurt > 100 && far > 100 && hidden > 20 && most <= 60 && most > 50, || format!("bursts: {} hurt, {} too far, {} behind the map, {} points at most", hurt, far, hidden, most));
    c.note(&format!("bursts against the formula: {} hurt, {} too far, {} behind the map", hurt, far, hidden));
}

/// a flat floor of 400 x 400 m without walls and without way points, one spawn point 16 m north of the middle
pub fn flat_map() -> alloc::sync::Arc<Map> {
    use game1_core::map::{Marker, MaterialData, ModelData, PartData, PART_COLLIDE, PART_DRAW};
    let (a, b) = (200.0f32, 0.5f32);
    let positions: Vec<[f32; 3]> = (0..8).map(|k| [if k & 1 == 0 { -a } else { a }, if k & 2 == 0 { -b } else { 0.0 }, if k & 4 == 0 { -a } else { a }]).collect();
    let indices = alloc::vec![2, 6, 7, 2, 7, 3, 0, 1, 5, 0, 5, 4, 0, 4, 6, 0, 6, 2, 1, 3, 7, 1, 7, 5, 0, 2, 3, 0, 3, 1, 4, 5, 7, 4, 7, 6];
    let normals = alloc::vec![[0.0, 1.0, 0.0]; 8];
    let data = ModelData {
        name: String::from("Ebene"),
        materials: alloc::vec![MaterialData { name: String::from("boden"), color: [0.5, 0.5, 0.5], flags: 0 }],
        parts: alloc::vec![PartData { name: String::from("boden"), material: 0, flags: PART_DRAW | PART_COLLIDE, positions, normals, indices }],
        markers: alloc::vec![Marker { name: String::from("spawn 0"), min: [-0.2, 0.0, -16.2], max: [0.2, 0.1, -15.8] }],
        links: Vec::new(),
    };
    match Map::new(data) {
        Ok(m) => alloc::sync::Arc::new(m),
        Err(e) => panic!("the flat map: {}", e),
    }
}

/// what one bot did to a player who strafes in front of it
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DuelRun {
    /// every tick: both figures' states and the player's health
    pub hash: u64,
    pub shots: u64,
    pub hits: u64,
    /// the player's health it took (tenths of a point) and how often it ended the player
    pub taken: i64,
    pub kills: u64,
}

/// a bot (cfg: its room) at the middle of the flat map looking north at a player 16 m away who strafes left and right at
/// full speed (a turn every 0.75 s) and never shoots, for `ticks` ticks; the map has no way points, so what the bot does
/// is its fight alone: noticing, reacting, aiming, tracking, strafing, keeping its distance, its weapons, firing
pub fn duel_run(cfg: MatchConfig, ticks: u32) -> DuelRun {
    let map = flat_map();
    let mut m = Match::new(MatchConfig { bots: 1, ..cfg }, map.clone());
    let bot = m.figures().keys().copied().next().unwrap_or(0);
    let p = m.join_player("Ziel").unwrap_or(0);
    place(&mut m, bot, Vec3::ZERO);
    place(&mut m, p, Vec3::new(0.0, 0.0, -16.0));
    m.set_record(true);
    let mut run = DuelRun { hash: FNV0, ..DuelRun::default() };
    let mut fields = [0i32; 9];
    for t in 1..=ticks {
        let side = if (t / 45) % 2 == 0 { 1.0 } else { -1.0 };
        let i = NetInput { move_x: axis_q(side), yaw: angle_q(core::f64::consts::PI), ..NetInput::default() };
        m.step(t, DT, &[(p, i, true)]);
        for e in m.take_events() {
            match e {
                Event::Shot { shooter, .. } if shooter == bot => run.shots += 1,
                Event::Hit { shooter, victim, taken, .. } if shooter == bot && victim == p => {
                    run.hits += 1;
                    run.taken += taken as i64;
                }
                Event::Kill { killer, victim, .. } if killer == bot && victim == p => run.kills += 1,
                _ => {}
            }
        }
        for (id, f) in m.figures() {
            <Mover as game::net::predict::Movement>::to_fields(&f.state, &mut fields);
            run.hash = fnv(run.hash, &id.to_le_bytes());
            for v in fields {
                run.hash = fnv(run.hash, &v.to_le_bytes());
            }
            run.hash = fnv(run.hash, &f.health.to_le_bytes());
        }
    }
    run
}

fn rules_hits(r: &Match, id: u16) -> u8 {
    r.figures().get(&id).map_or(0, |f| f.hits)
}
