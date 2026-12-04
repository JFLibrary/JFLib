// t_map -- the group "map": the baked figure, weapons and shell (.g1m) read back byte for byte with their parts and
// the muzzle; then every map of map::MAPS the same way (docs/GAME1.md, "Tests"):
//
//   file        its bytes back, its parts (something drawn, something to collide with) and markers (only spawn points,
//               way points and viewpoints); broken copies of it (cut, flipped bits, random) never panic the reader
//   spawns      every spawn point free (the standing capsule), on the ground, at least 4 m from the others, a way point
//               in sight within 15 m (a bot finds its way from there)
//   teams       at least six spawn points per team, each nearer to the middle of its own team's points than to the
//               other team's; fair: the mean distance to the nearest enemy spawn point the same for both teams within
//               5 %, and never nearer than 18 m
//   way points  on the ground, each with a neighbour, the graph connected
//   enclosure   from every spawn point and way point, rays in 24 directions at 0.5 to 3.5 m above the feet all meet
//               the map (no gap to the outside a figure could reach)
//   sums        the collision mesh's checksum against the fixed value of its id, a checksum of 20 000 rays (the same
//               numbers on every target; --sums prints both for every map)
//   bots        8 bots for 30 s (sim::Match with the default settings): they leave their start, end each other,
//               nobody inside the map or below its floor, nobody falls out, twice the same; then 8 bots for 30 s in
//               Team: every placement on a point of the figure's own team (the first ones too), four on each side,
//               they end each other and never a team mate, nobody inside the map or below its floor
//
// Every check of a map was once run against a map broken on purpose (docs/GAME1.md, "Tests").

use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::net::predict::Movement;
use game::net::server::RoomSim;
use game1_core::map::{fnv, load, Map, MapInfo, ModelData, FNV0, MAPS, PART_COLLIDE, PART_DRAW, SIDE_ANY, SIDE_BLUE, SIDE_RED};
use game1_core::movement::Mover;
use game1_core::rules::{MODE_FFA, MODE_TEAM, RATE, TEAM_BLUE, TEAM_RED};
use game1_core::sim::{Event, Match, MatchConfig};
use physics::{Filter, Iso, Shape, Vec3};

use crate::{Ctx, Rng};

/// the collision meshes' checksums by map id (docs/GAME1.md, "Prüfsummen"); a new bake changes them on purpose
pub const COLLISION_SUMS: &[(u8, u64)] = &[(0, 0x2eea_d625_e3b8_f4d5), (1, 0x6b51_877c_e286_4666), (2, 0x3b4d_2d09_1dd9_3b03)];

/// the fewest spawn points of each team
const TEAM_MIN: usize = 6;
/// how much the teams' mean distance to the nearest enemy spawn point may differ (of the larger one)
const FAIR: f64 = 0.05;
/// the nearest two spawn points of different teams may be (m)
const ENEMY_MIN: f64 = 18.0;

/// FNV-1a over `n` rays from random points inside the map's box (above its floor) in random directions: hit or not,
/// t, the normal, the triangle
pub fn ray_sum(map: &Map, n: usize) -> u64 {
    let (lo, hi) = game1_core::map::bounds_of(&map.data.collision_soup().0);
    let mut rng = Rng::new(77);
    let mut h = FNV0;
    for _ in 0..n {
        let o = Vec3::new(rng.range(lo[0] as f64 + 1.0, hi[0] as f64 - 1.0), rng.range(lo[1] as f64 + 0.6, lo[1] as f64 + 8.5), rng.range(lo[2] as f64 + 1.0, hi[2] as f64 - 1.0));
        let (sn, cs) = physics::math::sincos(rng.range(-3.2, 3.2));
        let y = rng.range(-0.9, 0.5);
        let d = Vec3::new(sn, y, cs).normalize_or_zero();
        match map.world.ray_cast(o, d, 160.0, &Filter::ALL) {
            Some((_, hit)) => {
                h = fnv(h, &hit.t.to_bits().to_le_bytes());
                for v in [hit.normal.x, hit.normal.y, hit.normal.z] {
                    h = fnv(h, &v.to_bits().to_le_bytes());
                }
                h = fnv(h, &hit.triangle.to_le_bytes());
            }
            None => h = fnv(h, &[0xff]),
        }
    }
    h
}

/// the lines --sums adds for every map after the first (the first one's map and rays are in the line before)
pub fn sums_lines() -> String {
    let mut s = String::new();
    for info in MAPS.iter().skip(1) {
        if let Some(m) = load(info.id) {
            s.push_str(&format!("game1 sums map {} ({}): map={:016x} rays={:016x}\n", info.id, info.name, m.collision_sum(), ray_sum(&m, 20_000)));
        }
    }
    s
}

pub fn run(c: &mut Ctx) {
    let fig = ModelData::decode(crate::look::FIGURE);
    c.check(fig.as_ref().is_ok_and(|f| f.encode() == crate::look::FIGURE), || "figur.g1m does not read back".into());
    if let Ok(f) = &fig {
        for p in ["bein_l", "bein_r", "rumpf", "kopf", "arm_l", "arm_r", "haende", "waffe"] {
            c.check(f.part(p).is_some(), || format!("the figure has no part {}", p));
        }
        c.check(f.marker("muendung").is_some(), || "the figure has no muzzle".into());
        c.check(f.materials.iter().any(|m| m.name == "jacke"), || "the figure has no jacket".into());
    }
    // the weapons and the shell: byte for byte back, a body, a muzzle, what is in the figure's right hand there
    for (k, file) in crate::look::GUN_FILES.iter().chain([&crate::look::SHELL_FILE]).enumerate() {
        let name = ["streuer", "werfer", "praezision", "geschoss"][k];
        let m = ModelData::decode(file);
        c.check(m.as_ref().is_ok_and(|m| m.encode() == *file), || format!("{}.g1m does not read back", name));
        let Ok(m) = m else { continue };
        let box_of = game1_core::map::bounds_of(&m.parts.iter().flat_map(|p| p.positions.iter().copied()).collect::<Vec<_>>());
        if k < 3 {
            let grip = box_of.0[0] < -0.11 && box_of.1[0] > -0.13 && box_of.0[1] < 1.1 && box_of.0[2] < 0.4 && box_of.1[2] > 0.6;
            let muzzle = m.marker("muendung").map(|k| k.centre().z).unwrap_or(0.0);
            c.check(m.part("waffe").is_some() && grip && (muzzle - box_of.1[2] as f64).abs() < 0.06, || format!("{}: box {:?}, muzzle at {:.2}", name, box_of, muzzle));
        } else {
            c.check((0..3).all(|k| box_of.0[k] < -0.05 && box_of.1[k] > 0.05), || format!("{} is not around the origin: {:?}", name, box_of));
        }
    }
    // the list: every map loads under its own id, the ids are unique, the first is the Werft
    c.check(MAPS.first().is_some_and(|m| m.id == 0 && m.data == game1_core::map::WERFT), || "the first map is not the Werft (id 0)".into());
    for (k, info) in MAPS.iter().enumerate() {
        c.check(MAPS[..k].iter().all(|o| o.id != info.id), || format!("map id {} twice", info.id));
    }
    c.check(load(255).is_none() || MAPS.iter().any(|m| m.id == 255), || "a map for an id nobody gave".into());
    // a spawn point's team is the word after its angle ("@spawn 90 rot"): the Werft with its spawns renamed
    if let Ok(mut renamed) = ModelData::decode(game1_core::map::WERFT) {
        for (k, m) in renamed.markers.iter_mut().filter(|m| m.kind() == "spawn").enumerate() {
            let words: Vec<&str> = m.name.split(' ').take(2).collect();
            m.name = format!("{} {}", words.join(" "), ["rot", "blau", "gelb"][k % 3]);
        }
        match Map::new(renamed) {
            Ok(t) => {
                let sides: Vec<u8> = t.spawns.iter().map(|s| s.side).collect();
                let want: Vec<u8> = (0..t.spawns.len()).map(|k| [SIDE_RED, SIDE_BLUE, SIDE_ANY][k % 3]).collect();
                c.check(sides == want, || format!("the spawn points' teams {:?}", sides));
            }
            Err(e) => {
                c.check(false, || format!("the map with teams: {}", e));
            }
        }
    }
    for info in MAPS {
        map_checks(c, info, info.data);
    }
}

/// every check of one map (see the module header); `bytes` is its file (a test may hand in a broken copy)
pub fn map_checks(c: &mut Ctx, info: &MapInfo, bytes: &[u8]) {
    let who = format!("map {} ({})", info.id, info.name);
    // the file: read back byte for byte
    let data = match ModelData::decode(bytes) {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("{}: {}", who, e));
            return;
        }
    };
    c.check(data.encode() == bytes, || format!("{} does not encode back to the same bytes", who));
    let drawn: usize = data.parts.iter().filter(|p| p.flags & PART_DRAW != 0).map(|p| p.indices.len() / 3).sum();
    c.check(drawn > 0 && data.parts.iter().any(|p| p.flags & PART_COLLIDE != 0), || format!("{}: nothing drawn or nothing to collide with", who));
    let odd: Vec<&str> = data.markers.iter().map(|m| m.kind()).filter(|k| !["spawn", "weg", "bild"].contains(k)).collect();
    c.check(odd.is_empty(), || format!("{}: markers of an unknown kind {:?}", who, odd));
    let map = match Map::new(data) {
        Ok(m) => Arc::new(m),
        Err(e) => {
            c.check(false, || format!("{}: {}", who, e));
            return;
        }
    };
    let rays = ray_sum(&map, 20_000);
    c.note(&format!(
        "{}: {} parts, {} drawn and {} collision triangles, {} spawn points ({} red, {} blue), {} way points, {} links, collision={:016x} rays={:016x}",
        who,
        map.data.parts.len(),
        drawn,
        map.triangles(),
        map.spawns.len(),
        map.spawns.iter().filter(|s| s.side == SIDE_RED).count(),
        map.spawns.iter().filter(|s| s.side == SIDE_BLUE).count(),
        map.points.len(),
        map.data.links.len(),
        map.collision_sum(),
        rays
    ));
    match COLLISION_SUMS.iter().find(|s| s.0 == info.id) {
        Some(&(_, want)) => {
            c.check(map.collision_sum() == want, || format!("{}: collision checksum {:016x}, expected {:016x}", who, map.collision_sum(), want));
        }
        None => {
            c.check(false, || format!("{}: no fixed collision checksum", who));
        }
    }
    // every spawn point: the standing capsule free, the ground under the feet, at least 4 m from the others, a way
    // point in sight
    let mover = Mover::default();
    let cap = mover.shape(false);
    let up = Vec3::new(0.0, 1.0, 0.0);
    let down = Vec3::new(0.0, -1.0, 0.0);
    let mut hits = Vec::new();
    for (k, s) in map.spawns.iter().enumerate() {
        let centre = s.feet + up * (0.5 * mover.height(false) + 0.01);
        hits.clear();
        map.world.overlap(&cap, &Iso::at(centre), &Filter::ALL, &mut hits);
        c.check(hits.is_empty(), || format!("{}: spawn {} at {:?} is inside the map", who, k, s.feet));
        let ground = map.world.ray_cast(s.feet + up * 0.2, down, 0.5, &Filter::ALL);
        c.check(ground.is_some_and(|(_, h)| h.t < 0.3), || format!("{}: spawn {} has no ground under it", who, k));
        for (j, o) in map.spawns.iter().enumerate().skip(k + 1) {
            c.check((o.feet - s.feet).length() >= 4.0, || format!("{}: spawns {} and {} are close", who, k, j));
        }
        let seen = map.points.iter().any(|p| Vec3::new(p.x - s.feet.x, 0.0, p.z - s.feet.z).length() <= 15.0 && map.clear(s.feet + up, *p + up));
        c.check(seen, || format!("{}: no way point in sight of spawn {} at {:?}", who, k, s.feet));
    }
    // the teams
    let red: Vec<Vec3> = map.spawns.iter().filter(|s| s.side == SIDE_RED).map(|s| s.feet).collect();
    let blue: Vec<Vec3> = map.spawns.iter().filter(|s| s.side == SIDE_BLUE).map(|s| s.feet).collect();
    c.check(red.len() >= TEAM_MIN && blue.len() >= TEAM_MIN, || format!("{}: {} red and {} blue spawn points", who, red.len(), blue.len()));
    if !red.is_empty() && !blue.is_empty() {
        let mid = |v: &[Vec3]| v.iter().fold(Vec3::ZERO, |a, p| a + *p) * (1.0 / v.len() as f64);
        let (mr, mb) = (mid(&red), mid(&blue));
        let sided = red.iter().all(|p| (*p - mr).length() < (*p - mb).length()) && blue.iter().all(|p| (*p - mb).length() < (*p - mr).length());
        c.check(sided, || format!("{}: a spawn point lies nearer to the other team's", who));
        let nearest = |p: &Vec3, o: &[Vec3]| o.iter().map(|q| (*q - *p).length()).fold(f64::INFINITY, f64::min);
        let dr = red.iter().map(|p| nearest(p, &blue)).sum::<f64>() / red.len() as f64;
        let db = blue.iter().map(|p| nearest(p, &red)).sum::<f64>() / blue.len() as f64;
        let closest = red.iter().map(|p| nearest(p, &blue)).fold(f64::INFINITY, f64::min);
        c.note(&format!("{}: the nearest enemy spawn point on average {:.2} m (red), {:.2} m (blue), at least {:.2} m", who, dr, db, closest));
        c.check((dr - db).abs() <= FAIR * dr.max(db), || format!("{}: unfair spawn points: {:.2} m against {:.2} m", who, dr, db));
        c.check(closest >= ENEMY_MIN, || format!("{}: two enemy spawn points {:.2} m apart", who, closest));
    }
    // the way points: each on the ground with a neighbour, the graph connected
    c.check(map.points.len() >= 20, || format!("{}: {} way points", who, map.points.len()));
    for (k, p) in map.points.iter().enumerate() {
        c.check(!map.neighbours[k].is_empty(), || format!("{}: way point {} at {:?} has no neighbour", who, k, p));
        let ground = map.world.ray_cast(*p + up * 0.3, down, 0.6, &Filter::ALL);
        c.check(ground.is_some(), || format!("{}: way point {} has no ground under it", who, k));
    }
    let mut seen = alloc::vec![false; map.points.len()];
    let mut q = VecDeque::new();
    if !seen.is_empty() {
        seen[0] = true;
        q.push_back(0usize);
    }
    while let Some(k) = q.pop_front() {
        for &n in &map.neighbours[k] {
            if !seen[n] {
                seen[n] = true;
                q.push_back(n);
            }
        }
    }
    let reached = seen.iter().filter(|s| **s).count();
    c.check(reached == map.points.len(), || format!("{}: the way-point graph reaches {} of {} from the first", who, reached, map.points.len()));
    // the enclosure: no ray from where figures stand gets out
    let mut out = 0;
    let mut first = None;
    for p in map.spawns.iter().map(|s| s.feet).chain(map.points.iter().copied()) {
        for h in [0.5, 1.5, 2.5, 3.5] {
            for j in 0..24 {
                let (sn, cs) = physics::math::sincos(j as f64 * core::f64::consts::TAU / 24.0);
                if map.world.ray_cast(p + up * h, Vec3::new(sn, 0.0, cs), 1000.0, &Filter::ALL).is_none() {
                    out += 1;
                    first.get_or_insert((p, h, j));
                }
            }
        }
    }
    c.check(out == 0, || format!("{}: {} rays leave the map, the first from {:?} at {} m in direction {}", who, out, first.map(|f| f.0), first.map_or(0.0, |f| f.1), first.map_or(0, |f| f.2)));
    // broken files: cut, flipped bytes, random; never a panic
    let mut rng = Rng::new(5 + info.id as u64);
    let mut ok = 0;
    for i in 0..c.n(1500) {
        let mut b = bytes.to_vec();
        match i % 3 {
            0 => b.truncate(rng.below(b.len())),
            1 => {
                for _ in 0..1 + rng.below(8) {
                    let k = rng.below(b.len());
                    b[k] ^= 1 << rng.below(8);
                }
            }
            _ => {
                let n = rng.below(4096);
                b = (0..n).map(|_| rng.next_u64() as u8).collect();
                if n > 8 {
                    b[..4].copy_from_slice(b"G1M\x01");
                }
            }
        }
        if ModelData::decode(&b).is_ok_and(|d| Map::new(d).is_ok()) {
            ok += 1;
        }
    }
    c.note(&format!("{}: broken files: {} of {} still read (flipped bits in floats), none panicked", who, ok, c.n(1500)));
    // eight bots
    let ticks = if c.quick { 600 } else { 30 * RATE };
    let a = bot_run(&map, 8, ticks, 11 + info.id as u64, MODE_FFA);
    let b = bot_run(&map, 8, ticks.min(900), 11 + info.id as u64, MODE_FFA);
    let b2 = bot_run(&map, 8, ticks.min(900), 11 + info.id as u64, MODE_FFA);
    c.check(b.hash == b2.hash, || format!("{}: the same bots twice gave other bits", who));
    let far = a.reach.values().filter(|d| **d >= 6.0).count();
    let least = a.reach.values().copied().fold(f64::INFINITY, f64::min);
    c.note(&format!(
        "{}: 8 bots, {} s: {} shots, {} hits, {} kills, {} falls; {} of 8 went 6 m or more from a spawn point (the least {:.1} m); {} times inside the map, {} below its floor",
        who,
        ticks / RATE,
        a.shots,
        a.hits,
        a.kills,
        a.falls,
        far,
        least,
        a.inside,
        a.below
    ));
    c.check(a.reach.len() == 8 && far >= 7, || format!("{}: only {} of {} bots left their start: {:?}", who, far, a.reach.len(), a.reach));
    c.check(a.kills >= 2 && a.shots >= 30, || format!("{}: the bots hardly fought: {} shots, {} kills", who, a.shots, a.kills));
    c.check(a.inside == 0, || format!("{}: {} times a figure inside the map", who, a.inside));
    c.check(a.below == 0 && a.falls == 0, || format!("{}: {} times a figure below the floor, {} fell out", who, a.below, a.falls));
    // eight bots in Team: the map's team spawn points as the room uses them
    let t = bot_run(&map, 8, ticks, 21 + info.id as u64, MODE_TEAM);
    c.note(&format!(
        "{}: 8 bots in Team, {} s: {} shots, {} kills, {} placements ({} red, {} blue), {} on another team's point, {} kills of a team mate",
        who,
        ticks / RATE,
        t.shots,
        t.kills,
        t.placed[0] + t.placed[1],
        t.placed[0],
        t.placed[1],
        t.wrong_side,
        t.team_kills
    ));
    c.check(t.wrong_side == 0 && t.placed[0] >= 4 && t.placed[1] >= 4, || format!("{}: Team: {} of {:?} placements on another team's point", who, t.wrong_side, t.placed));
    c.check(t.team_kills == 0 && t.kills >= 2, || format!("{}: Team: {} kills, {} of them of a team mate", who, t.kills, t.team_kills));
    c.check(t.inside == 0 && t.below == 0, || format!("{}: Team: {} times a figure inside the map, {} below its floor", who, t.inside, t.below));
}

/// what a short match of bots showed
struct BotRun {
    hash: u64,
    shots: u64,
    hits: u64,
    kills: u64,
    falls: u64,
    /// the farthest each bot got from the spawn point of one of its lives (m)
    reach: BTreeMap<u16, f64>,
    /// figures found inside the map or with no floor under them (every half second)
    inside: u32,
    below: u32,
    /// Team: the placements of red and blue figures (the first ones and every return), those on a point of the other
    /// team, the kills of a team mate
    placed: [u32; 2],
    wrong_side: u32,
    team_kills: u32,
}

/// `bots` bots on `map` for `ticks` ticks in `mode`
fn bot_run(map: &Arc<Map>, bots: usize, ticks: u32, seed: u64, mode: u8) -> BotRun {
    let mut m = Match::new(MatchConfig { bots, seed, mode, ..MatchConfig::default() }, map.clone());
    m.set_record(true);
    let mover = Mover::default();
    let dt = 1.0 / RATE as f64;
    let mut run = BotRun { hash: FNV0, shots: 0, hits: 0, kills: 0, falls: 0, reach: BTreeMap::new(), inside: 0, below: 0, placed: [0; 2], wrong_side: 0, team_kills: 0 };
    // (where each bot came first: the room placed them before the events were kept)
    let mut from: BTreeMap<u16, Vec3> = m.figures().iter().map(|(id, f)| (*id, f.state.feet())).collect();
    let place = |run: &mut BotRun, team: u8, side: u8| {
        if team == TEAM_RED || team == TEAM_BLUE {
            run.placed[(team == TEAM_BLUE) as usize] += 1;
            run.wrong_side += (side != team) as u32;
        }
    };
    for (id, feet) in &from {
        // (the point under a first placement: the nearest, within the grid's rounding)
        let k = (0..map.spawns.len()).min_by(|a, b| (map.spawns[*a].feet - *feet).length().total_cmp(&(map.spawns[*b].feet - *feet).length()));
        match k {
            Some(k) if (map.spawns[k].feet - *feet).length() < 0.01 => place(&mut run, m.team_of(*id), map.spawns[k].side),
            _ => run.wrong_side += (mode == MODE_TEAM) as u32,
        }
    }
    let mut fields = [0i32; Mover::FIELDS];
    let mut hits = Vec::new();
    let r = mover.ctrl.params().radius - 0.002;
    for t in 1..=ticks {
        m.step(t, dt, &[]);
        for e in m.take_events() {
            match e {
                Event::Spawn { id, spawn, .. } => {
                    from.insert(id, map.spawns[spawn].feet);
                    place(&mut run, m.team_of(id), map.spawns[spawn].side);
                }
                Event::Kill { killer, victim, .. } if killer != victim && mode == MODE_TEAM && m.team_of(killer) == m.team_of(victim) => run.team_kills += 1,
                _ => {}
            }
        }
        for (id, f) in m.figures() {
            Mover::to_fields(&f.state, &mut fields);
            run.hash = fnv(run.hash, &id.to_le_bytes());
            for v in fields {
                run.hash = fnv(run.hash, &v.to_le_bytes());
            }
            run.hash = fnv(run.hash, &f.health.to_le_bytes());
            if f.state.dead() {
                continue;
            }
            if let Some(s) = from.get(id) {
                let d = Vec3::new(f.state.feet().x - s.x, 0.0, f.state.feet().z - s.z).length();
                let e = run.reach.entry(*id).or_insert(0.0);
                *e = e.max(d);
            }
            if t % 30 == 0 {
                hits.clear();
                let half = 0.5 * mover.height(f.state.crouched()) - mover.ctrl.params().radius;
                map.world.overlap(&Shape::capsule(half, r), &Iso::at(mover.centre(&f.state)), &Filter::ALL, &mut hits);
                if !hits.is_empty() {
                    run.inside += 1;
                }
                if map.world.ray_cast(mover.centre(&f.state), Vec3::new(0.0, -1.0, 0.0), 60.0, &Filter::ALL).is_none() {
                    run.below += 1;
                }
            }
        }
    }
    let st = m.stats();
    run.shots = st.shots;
    run.hits = st.hits;
    run.kills = st.kills;
    run.falls = st.falls;
    run
}
