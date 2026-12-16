// sim -- a room of game 1 on the server: game::net's RoomSim for free-for-all or two teams, in rounds, with four weapons
// (rules::GUNS)
//
//   MatchConfig   bots, figures at most, the seed, the lag compensation's limit, whether bots shoot; the mode, the map
//                 and the bots' difficulty of the first round, the setup phase (how long a room waits for its creator's
//                 choice)
//   Match         the RoomSim: join (a figure at the spawn point farthest from the others, in Team of its own team, which
//                 is the smaller one; a bot makes room), leave (a bot takes the place again, the teams stay even), step,
//                 snapshot (figures, their name tags, the room entity, the shells), priority, on_event (the choice)
//   Figure        a figure's state on the server: movement (movement::MoveState), view, health, kills, deaths, team,
//                 the hits counter, who ended it, when it comes back, how long it cannot be hurt, a bot's mind
//   Event         what happened in a tick (shots, hits, bursts, kills, spawns, rounds): for tests and measurements
//   events        what the players learn reliably (game::net's events, rules::GameEvent): every kill to everybody
//                 (the kill feed), every hit to its shooter (the hit marker), players coming and going
//
// A tick (step): the room's phase (round.rs: a round ends at the kill limit or the time limit, the next one begins
// after END_TICKS: scores 0, every figure at a spawn point, full health and magazines, the creator's map, mode and
// difficulty once: every bot takes the difficulty's Skill); figures whose time has come are back at a spawn point (not
// while a round is over); every bot thinks (from the state at the start of the tick); every figure moves with its
// input in id order (Mover::step_among: body and weapons; a neutral input while the room stands still, round.rs), among
// the others where they are at that moment (crowd.rs: they block each other); the hit volumes after the tick are
// remembered (standing and
// crouched capsules apart); then every shot of the tick (F_FIRED) in id order: the Funkenwerfer and the
// Praezisionsgewehr cast a ray, the Streuer one per pellet (guns::pellet_dir), the others rewound to the shooter's view
// time (game::net::lagcomp, at most MAX_REWIND ticks; bots see without lag), against the map and the capsules, the
// nearest hit counts; a hit on the upper half sphere is a head shot.  The Werfer sends off a shell.  Then every shell
// that was already under way flies its piece of the tick (shell.rs, without lag compensation) and bursts at the first
// contact.  Damage (hurt) is rules::damage of whole points: a bot does a tenth of it to a player (two at Schwer: the
// room's difficulty); only while a round is played.  A figure at 0 health is dead (F_DEAD in its movement state: its client predicts it standing still) and
// comes back after RESPAWN_TICKS with the weapon it held.  Falling below KILL_Y ends a figure too.
//
// Blocking (MatchConfig::block): the room's crowd (crowd.rs) holds every figure's capsule in a clone of the map's world.
// At the moves every figure is put there as it stands; then each one moves in id order, leaving out its own capsule, and
// is put where its step ended, so the ones after it meet it there: no two end a tick inside each other, and the result
// is the same on every target.  A dead figure is in no layer (it blocks nobody).  A figure placed at a spawn point
// another one stands on goes beside it (crowd::free_spot).  Shots, shells and the lag compensation never ask the crowd.
//
// Teams (MODE_TEAM): a team mate is not there for a figure's shots, pellets and shells (they pass it, it takes nothing,
// no hit marker), its burst spares the team mates (its own half stays), a bot never sees a team mate as a target.  A
// kill counts for the killer's team.  A figure comes back at a spawn point of its team (the one farthest from the
// enemies, not where a team mate stands); a map without points for that team gives all of them.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::Vec3;

use game::net::input::NetInput;
use game::net::lagcomp::{hitscan, view_time, Hit, HitHistory};
use game::net::predict::Movement;
use game::net::quant::{angle_f, angle_q, pitch_f, vec_f};
use game::net::server::{RoomEvent, RoomSim, To};
use game::net::snapshot::{Ent, NetState, Schema, Snapshot};

use game::net::event::NetEvent;
use game::net::snapshot::tick_diff;

use crate::bot::{Brain, Seen, Skill};
use crate::crowd::{free_spot, Crowd};
use crate::guns::pellet_dir;
use crate::map::Map;
use crate::movement::{MoveState, Mover, F_DEAD};
use crate::round::{neutral, MapSet, Room, Setup};
use crate::rules::*;
use crate::shell::{burst_points, first_hit, Shell, Target};

/// a room's settings
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchConfig {
    /// bots while the room has space (they make room for players)
    pub bots: usize,
    /// figures at most (players and bots)
    pub max_figures: usize,
    /// the bots' randomness
    pub seed: u64,
    /// the lag compensation's limit (ticks)
    pub max_rewind: u32,
    /// bots shoot
    pub bot_fire: bool,
    /// ticks a second
    pub rate: u32,
    /// hits hurt (false: they are counted and nothing else; the lag compensation's test)
    pub damage: bool,
    /// the mode (MODE_*), the map (an id of the room's maps) and the bots' difficulty (DIFF_*) of the first round: the
    /// server's defaults, the practice's choice
    pub mode: u8,
    pub map: u8,
    pub difficulty: u8,
    /// ticks a room waits for its creator's choice before round 1 (0: no setup phase, round 1 from the first tick: the
    /// practice, the tests; a server's room: SETUP_TICKS)
    pub setup: u32,
    /// the figures block each other, and one placed at an occupied spawn point goes beside it (false: they pass through
    /// each other as before part 2's wave 3; a measurement's reference)
    pub block: bool,
}

impl Default for MatchConfig {
    fn default() -> Self {
        MatchConfig { bots: 0, max_figures: MAX_FIGURES, seed: 1, max_rewind: MAX_REWIND, bot_fire: true, rate: RATE, damage: true, mode: MODE_FFA, map: 0, difficulty: DIFF_MEDIUM, setup: 0, block: true }
    }
}

/// a figure on the server (see the module header)
#[derive(Clone, Debug)]
pub struct Figure {
    pub name: String,
    pub state: MoveState,
    /// the feet at the start of the tick (a shell meets a figure on its way)
    pub was: Vec3,
    pub yaw: u16,
    pub pitch: i16,
    pub health: i32,
    pub kills: i32,
    pub deaths: i32,
    /// hits it scored and head shots (counters that wrap at 256)
    pub hits: u8,
    pub heads: u8,
    /// who ended it last (0: nobody), and whether by a head shot
    pub killer: u16,
    pub killed_by_head: bool,
    pub generation: u8,
    /// the tick it comes back (while dead)
    pub back_at: u32,
    /// it cannot be hurt before this tick
    pub safe_until: u32,
    /// the yaw of the spawn point it came back at (rules::spawn_dir)
    pub spawn_dir: i32,
    /// its team (TEAM_*; TEAM_NONE in free-for-all)
    pub team: u8,
    /// the mind of a bot (None: a player)
    pub bot: Option<Brain>,
}

impl Figure {
    pub fn is_bot(&self) -> bool {
        self.bot.is_some()
    }
}

/// what happened in a tick
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// a shot: who, with which weapon, from where, along what (the view), and what it hit first (a figure, whether on
    /// the head) where; a shell's shot hits nothing yet
    Shot { tick: u32, shooter: u16, weapon: u8, from: Vec3, dir: Vec3, hit: Option<(u16, bool)>, at: Option<Vec3>, view: u16 },
    /// a figure was hurt by another or by its own burst: `points` of damage, `taken` from its health (HEALTH_UNIT; 0 in
    /// a room where hits do not hurt).  Of one shot or burst at most one for each figure
    Hit { tick: u32, shooter: u16, victim: u16, weapon: u8, points: i32, taken: i32, head: bool, kill: bool },
    /// a shell burst: whose, the tick it was shot in, where, and the figure it met
    Burst { tick: u32, owner: u16, born: u32, at: Vec3, met: Option<u16> },
    /// a figure was ended (by itself with its own burst, or with W_NONE when it fell out of the map)
    Kill { tick: u32, killer: u16, victim: u16, weapon: u8, head: bool },
    /// a figure came (back) at a spawn point
    Spawn { tick: u32, id: u16, spawn: usize },
    /// a round began (on this map, in this mode)
    Begin { tick: u32, round: u32, map: u8, mode: u8 },
    /// a round ended: who won (a figure, a team; 0: a draw), and whether the time ran out
    Round { tick: u32, round: u32, winner: u16, by_time: bool },
}

/// what a match counted
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchStats {
    pub shots: u64,
    /// figures hurt by another's shot or burst (one for each figure and shot)
    pub hits: u64,
    pub heads: u64,
    pub kills: u64,
    pub falls: u64,
    /// figures ended by their own burst
    pub own: u64,
    pub spawns: u64,
    pub bursts: u64,
    /// shots and kills of each weapon
    pub shots_by: [u64; WEAPONS],
    pub kills_by: [u64; WEAPONS],
    /// shots whose view lay further back than the limit (clamped)
    pub clamped: u64,
    /// rounds that ended
    pub rounds: u64,
    /// the creator's choices taken, and the choices refused (not the creator, not the setup phase, a map or mode the room
    /// does not have, a second one)
    pub choices: u64,
    pub refused: u64,
}

/// a room of game 1 (see the module header)
pub struct Match {
    cfg: MatchConfig,
    maps: Arc<MapSet>,
    map: Arc<Map>,
    /// the room's state: mode, map, phase, schedule, scores, difficulty (the replicated room entity)
    room: Room,
    /// the first step came (the room's clock began)
    started: bool,
    /// the room's creator (its first player: id and generation), and whether its choice was taken; a choice waiting for
    /// the next step
    creator: Option<(u16, u8)>,
    chosen: bool,
    pending: Option<Setup>,
    mover: Mover,
    /// the map's world with every figure's capsule: what the moves block on (crowd.rs)
    crowd: Crowd,
    schema: Schema,
    baseline: Snapshot,
    figs: BTreeMap<u16, Figure>,
    /// the shells by net id and, once burst, the tick they leave the snapshots
    shells: BTreeMap<u16, (Shell, u32)>,
    gens: BTreeMap<u16, u8>,
    stand: HitHistory,
    crouch: HitHistory,
    spawned: u32,
    bot_names: u32,
    tick: u32,
    stats: MatchStats,
    /// events of the ticks since the last take_events (kept only when record is on)
    events: Vec<Event>,
    record: bool,
    /// the rewound figures of a shot: standing and crouched
    scratch: [Vec<(u16, Vec3)>; 2],
    seen: Vec<Seen>,
    /// the players' events until the server takes them (take_events)
    net: Vec<RoomEvent>,
}

impl Match {
    /// a room on `map` (under the id cfg.map, the only map it may play) with these settings; its bots come at once
    pub fn new(cfg: MatchConfig, map: Arc<Map>) -> Match {
        Match::with_maps(cfg, Arc::new(MapSet::one(cfg.map, map)))
    }

    /// a room that may play these maps, the first round on cfg.map (not in the set: the set's first); its bots come at once
    pub fn with_maps(cfg: MatchConfig, maps: Arc<MapSet>) -> Match {
        let cap = cfg.max_rewind as usize + 8;
        let (id, map) = match maps.get(cfg.map) {
            Some(m) => (cfg.map, m.clone()),
            None => (maps.first().0, maps.first().1.clone()),
        };
        let mode = if (cfg.mode as usize) < MODES { cfg.mode } else { MODE_FFA };
        let difficulty = if (cfg.difficulty as usize) < DIFFICULTIES { cfg.difficulty } else { DIFF_MEDIUM };
        let room = Room { mode, map: id, next: Setup { map: id, mode, difficulty }, limit: KILL_LIMIT[mode as usize], difficulty, ..Room::default() };
        let mover = Mover::default();
        let crowd = Crowd::new(&map, &mover);
        let mut m = Match {
            cfg,
            maps,
            map,
            room,
            started: false,
            creator: None,
            chosen: false,
            pending: None,
            mover,
            crowd,
            schema: schema(),
            baseline: Snapshot::new(0),
            figs: BTreeMap::new(),
            shells: BTreeMap::new(),
            gens: BTreeMap::new(),
            stand: HitHistory::new(cap),
            crouch: HitHistory::new(cap),
            spawned: 0,
            bot_names: 0,
            tick: 0,
            stats: MatchStats::default(),
            events: Vec::new(),
            record: false,
            scratch: [Vec::new(), Vec::new()],
            seen: Vec::new(),
            net: Vec::new(),
        };
        m.fill_bots();
        m
    }

    /// the map's baseline: empty (part 1 replicates no props; every client builds the same)
    pub fn empty_baseline() -> Snapshot {
        Snapshot::new(0)
    }

    pub fn config(&self) -> &MatchConfig {
        &self.cfg
    }

    /// the map played now
    pub fn map(&self) -> &Arc<Map> {
        &self.map
    }

    /// the maps the room may play
    pub fn maps(&self) -> &Arc<MapSet> {
        &self.maps
    }

    /// the room's state (the replicated room entity)
    pub fn room(&self) -> &Room {
        &self.room
    }

    /// the room's state, to change (tests: the scores, the schedule)
    pub fn room_mut(&mut self) -> &mut Room {
        &mut self.room
    }

    /// the room's creator (its first player), while it plays
    pub fn creator(&self) -> Option<u16> {
        self.creator.filter(|(id, g)| self.figs.get(id).is_some_and(|f| f.generation == *g)).map(|c| c.0)
    }

    pub fn mover(&self) -> &Mover {
        &self.mover
    }

    /// the figures by net id
    pub fn figures(&self) -> &BTreeMap<u16, Figure> {
        &self.figs
    }

    /// the figures, to change (tests: place a figure, end its protection)
    pub fn figures_mut(&mut self) -> &mut BTreeMap<u16, Figure> {
        &mut self.figs
    }

    /// the shells by net id (the burst ones still in the snapshots too)
    pub fn shells(&self) -> impl Iterator<Item = (u16, &Shell)> {
        self.shells.iter().map(|(id, s)| (*id, &s.0))
    }

    pub fn stats(&self) -> MatchStats {
        self.stats
    }

    /// keep the events of every tick (take_events hands them out)
    pub fn set_record(&mut self, on: bool) {
        self.record = on;
        self.events.clear();
    }

    /// whether it keeps the events (set_record)
    pub fn recording(&self) -> bool {
        self.record
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        core::mem::take(&mut self.events)
    }

    /// the tick of the last step
    pub fn tick(&self) -> u32 {
        self.tick
    }

    // an event for the players (kept until the server takes it; a room without a server keeps the last 1024)
    fn tell(&mut self, to: To, e: GameEvent) {
        let (channel, data) = e.encode();
        if self.net.len() >= 1024 {
            self.net.remove(0);
        }
        self.net.push(RoomEvent { to, channel, data });
    }

    fn free_id(&self) -> Option<u16> {
        (1..=255u16).find(|i| !self.figs.contains_key(i))
    }

    /// the generation of a net id given out anew
    fn next_generation(&mut self, id: u16) -> u8 {
        let g = self.gens.get(&id).map_or(0, |g| g.wrapping_add(1));
        self.gens.insert(id, g);
        g
    }

    fn bots(&self) -> usize {
        self.figs.values().filter(|f| f.is_bot()).count()
    }

    /// the team of a figure (TEAM_NONE: free-for-all, or no such figure)
    pub fn team_of(&self, id: u16) -> u8 {
        self.figs.get(&id).map_or(TEAM_NONE, |f| f.team)
    }

    /// are two figures team mates (Team; a figure is not its own)
    pub fn mates(&self, a: u16, b: u16) -> bool {
        let t = self.team_of(a);
        self.room.mode == MODE_TEAM && a != b && t != TEAM_NONE && t == self.team_of(b)
    }

    /// the figures and the players of each team (by TEAM_*)
    fn team_counts(&self) -> [(usize, usize); 3] {
        let mut n = [(0, 0); 3];
        for f in self.figs.values() {
            let c = &mut n[(f.team as usize).min(2)];
            c.0 += 1;
            c.1 += !f.is_bot() as usize;
        }
        n
    }

    /// the team a new figure goes to: the one with fewer figures, then the one with fewer players, then red (free-for-all:
    /// none)
    fn pick_team(&self) -> u8 {
        if self.room.mode != MODE_TEAM {
            return TEAM_NONE;
        }
        let n = self.team_counts();
        let (r, b) = (n[TEAM_RED as usize], n[TEAM_BLUE as usize]);
        if b.0 < r.0 || (b.0 == r.0 && b.1 < r.1) { TEAM_BLUE } else { TEAM_RED }
    }

    /// every figure a team anew (the mode changed): the players first, each to the smaller team, then the bots
    fn assign_teams(&mut self) {
        let mut order: Vec<(bool, u16)> = self.figs.iter().map(|(id, f)| (f.is_bot(), *id)).collect();
        order.sort_unstable();
        for f in self.figs.values_mut() {
            f.team = TEAM_NONE;
        }
        for (_, id) in order {
            let t = self.pick_team();
            if let Some(f) = self.figs.get_mut(&id) {
                f.team = t;
            }
        }
    }

    /// (Team) while one team has two figures more and a bot among them, that bot goes over (and to a spawn point of its
    /// new team)
    fn balance(&mut self) {
        while self.room.mode == MODE_TEAM {
            let n = self.team_counts();
            let (r, b) = (n[TEAM_RED as usize].0, n[TEAM_BLUE as usize].0);
            let (from, to) = if r >= b + 2 { (TEAM_RED, TEAM_BLUE) } else if b >= r + 2 { (TEAM_BLUE, TEAM_RED) } else { return };
            let Some(id) = self.figs.iter().rev().find(|(_, f)| f.is_bot() && f.team == from).map(|(id, _)| *id) else { return };
            if let Some(f) = self.figs.get_mut(&id) {
                f.team = to;
            }
            if self.figs.get(&id).is_some_and(|f| !f.state.dead()) {
                self.place(id);
            }
        }
    }

    /// the spawn point for `me`: in free-for-all the one farthest from every living figure; in Team one of its team's
    /// (none: all of them), farthest from the living enemies and, where it can be, not where a team mate stands (ties:
    /// the next in turn).  The figures in `skip` do not count (not yet placed at a round's start)
    fn pick_spawn(&mut self, me: u16, skip: &[u16]) -> usize {
        let n = self.map.spawns.len();
        let team = if self.room.mode == MODE_TEAM { self.team_of(me) } else { TEAM_NONE };
        let own: Vec<usize> = if team == TEAM_NONE { Vec::new() } else { (0..n).filter(|&k| self.map.spawns[k].side == team).collect() };
        let cands: Vec<usize> = if own.is_empty() { (0..n).collect() } else { own };
        self.spawned = self.spawned.wrapping_add(1);
        let start = self.spawned as usize % cands.len();
        // (free of team mates first, then farthest)
        let mut best = (false, f64::NEG_INFINITY, cands[start]);
        for j in 0..cands.len() {
            let k = cands[(start + j) % cands.len()];
            let p = self.map.spawns[k].feet;
            let (mut near, mut free) = (f64::INFINITY, true);
            for (id, f) in &self.figs {
                if *id == me || f.state.dead() || skip.contains(id) {
                    continue;
                }
                let d = (f.state.feet() - p).length_sq();
                if team != TEAM_NONE && f.team == team {
                    free &= d >= 4.0;
                    continue;
                }
                near = near.min(d);
            }
            let better = match (free, best.0) {
                (true, false) => true,
                (false, true) => false,
                _ => near > best.1,
            };
            if better {
                best = (free, near, k);
            }
        }
        best.2
    }

    fn place(&mut self, id: u16) {
        self.place_skipping(id, &[]);
    }

    /// everybody at a spawn point, one after the other in id order (a round's start)
    fn place_all(&mut self) {
        let ids: Vec<u16> = self.figs.keys().copied().collect();
        for (k, id) in ids.iter().enumerate() {
            self.place_skipping(*id, &ids[k + 1..]);
        }
    }

    fn place_skipping(&mut self, id: u16, skip: &[u16]) {
        let k = self.pick_spawn(id, skip);
        let sp = self.map.spawns[k];
        let tick = self.tick;
        let rate = self.cfg.rate;
        // (beside the spawn point when another living figure stands there; the ones in `skip` are not placed yet)
        let feet = if self.cfg.block {
            let others: Vec<(Vec3, bool)> = self.figs.iter().filter(|(o, f)| **o != id && !f.state.dead() && !skip.contains(o)).map(|(_, f)| (f.state.feet(), f.state.crouched())).collect();
            free_spot(&self.map, &self.mover, sp.feet, sp.yaw, &others)
        } else {
            sp.feet
        };
        if let Some(f) = self.figs.get_mut(&id) {
            // (with the weapon it held, and the counter of shots goes on: to the others a step of it is a shot)
            let old = f.state.guns();
            f.state = MoveState::with(feet, old.held);
            let mut guns = f.state.guns();
            guns.shots = old.shots;
            guns.put(&mut f.state);
            f.was = feet;
            f.health = HEALTH;
            f.yaw = angle_q(sp.yaw);
            f.pitch = 0;
            f.safe_until = tick.wrapping_add(PROTECT_TICKS * rate / RATE);
            f.spawn_dir = spawn_dir(sp.yaw);
            if let Some(b) = &mut f.bot {
                b.respawned(sp.yaw);
            }
        }
        self.stats.spawns += 1;
        if self.record {
            self.events.push(Event::Spawn { tick, id, spawn: k });
        }
    }

    fn add_figure(&mut self, name: String, bot: Option<Brain>) -> Option<u16> {
        let id = self.free_id()?;
        let generation = self.next_generation(id);
        let team = self.pick_team();
        let f = Figure {
            name,
            state: MoveState::default(),
            was: Vec3::ZERO,
            yaw: 0,
            pitch: 0,
            health: HEALTH,
            kills: 0,
            deaths: 0,
            hits: 0,
            heads: 0,
            killer: 0,
            killed_by_head: false,
            generation,
            back_at: 0,
            safe_until: 0,
            spawn_dir: 0,
            team,
            bot,
        };
        self.figs.insert(id, f);
        self.place(id);
        Some(id)
    }

    /// bots up to cfg.bots while there is space
    fn fill_bots(&mut self) {
        while self.bots() < self.cfg.bots && self.figs.len() < self.cfg.max_figures {
            let k = self.bot_names;
            self.bot_names += 1;
            let name = format!("Bot {}", BOT_NAMES[k as usize % BOT_NAMES.len()]);
            let seed = self.cfg.seed.wrapping_mul(0x2545_f491).wrapping_add(k as u64 * 7919 + 1);
            let brain = Brain::new(seed, Skill::of(self.room.difficulty), 0.0, self.cfg.rate);
            if self.add_figure(name, Some(brain)).is_none() {
                break;
            }
        }
    }

    /// a bot leaves for a player (the one with the highest id; in Team one of the team with fewer players, else of the
    /// one with more figures, else red's) -> whether there was one
    fn drop_bot(&mut self) -> bool {
        let mut team = None;
        if self.room.mode == MODE_TEAM {
            let n = self.team_counts();
            let has = |t: u8| self.figs.values().any(|f| f.is_bot() && f.team == t);
            // (fewer players, then more figures, then red)
            team = [TEAM_RED, TEAM_BLUE].into_iter().filter(|t| has(*t)).min_by_key(|t| (n[*t as usize].1, usize::MAX - n[*t as usize].0, *t));
        }
        let Some(id) = self.figs.iter().rev().find(|(_, f)| f.is_bot() && team.is_none_or(|t| f.team == t)).map(|(id, _)| *id) else { return false };
        self.remove(id);
        true
    }

    /// a figure goes, and its shells with it (the next figure under its id has nothing to do with them)
    fn remove(&mut self, id: u16) -> Option<Figure> {
        self.shells.retain(|_, s| s.0.owner != id);
        self.crowd.remove(id);
        self.figs.remove(&id)
    }

    /// add a player directly (tests): as RoomSim::join
    pub fn join_player(&mut self, name: &str) -> Option<u16> {
        self.join(name)
    }

    fn kill(&mut self, victim: u16, killer: u16, weapon: u8, head: bool) {
        let tick = self.tick;
        let back = tick.wrapping_add(RESPAWN_TICKS * self.cfg.rate / RATE);
        if let Some(v) = self.figs.get_mut(&victim) {
            v.state = v.state.killed();
            v.health = 0;
            v.deaths += 1;
            v.killer = killer;
            v.killed_by_head = head;
            v.back_at = back;
        }
        let mut limit = None;
        if killer != victim {
            let mut kills = 0;
            if let Some(k) = self.figs.get_mut(&killer) {
                k.kills += 1;
                kills = k.kills;
            }
            self.stats.kills += 1;
            if let Some(n) = self.stats.kills_by.get_mut(weapon as usize) {
                *n += 1;
            }
            // the round: the figure's kills, in Team its team's
            let team = self.team_of(killer);
            let r = &mut self.room;
            if r.phase == PHASE_PLAY {
                if r.mode == MODE_TEAM {
                    let score = if team == TEAM_RED { &mut r.red } else { &mut r.blue };
                    if team != TEAM_NONE {
                        *score += 1;
                        if *score >= r.limit {
                            limit = Some(team as u16);
                        }
                    }
                } else if kills >= r.limit {
                    limit = Some(killer);
                }
            }
        } else if weapon == W_NONE {
            self.stats.falls += 1;
        } else {
            self.stats.own += 1;
        }
        self.tell(To::All, GameEvent::Kill { killer, victim, weapon, head });
        if self.record {
            self.events.push(Event::Kill { tick, killer, victim, weapon, head });
        }
        if let Some(w) = limit {
            self.finish(tick, w, false);
        }
    }

    /// the round is over in tick t: `winner` (a figure, a team, 0: a draw); damage ends now, the figures stand still
    /// ROUND_LEAD later (the time limit: at once, known since the round began), the next round begins END_TICKS later
    fn finish(&mut self, t: u32, winner: u16, by_time: bool) {
        let rate = self.cfg.rate;
        let r = &mut self.room;
        r.phase = PHASE_END;
        r.winner = winner;
        let still = t.wrapping_add(ROUND_LEAD * rate / RATE);
        if tick_diff(still, r.still_from) < 0 {
            r.still_from = still;
        }
        r.start_at = t.wrapping_add(END_TICKS * rate / RATE);
        r.until = r.start_at;
        let round = r.round;
        self.stats.rounds += 1;
        if self.record {
            self.events.push(Event::Round { tick: t, round, winner, by_time });
        }
    }

    /// who leads now: the figure with the most kills (free-for-all), the team with more (Team); 0: level
    fn leader(&self) -> u16 {
        if self.room.mode == MODE_TEAM {
            return self.room.leader() as u16;
        }
        let most = self.figs.values().map(|f| f.kills).max().unwrap_or(0);
        let mut at = self.figs.iter().filter(|(_, f)| f.kills == most);
        match (at.next(), at.next()) {
            (Some((id, _)), None) if most > 0 => *id,
            _ => 0,
        }
    }

    /// the round ends now as at the kill limit, the one ahead wins (tests, a script's pictures)
    pub fn end_round(&mut self) {
        if self.room.phase == PHASE_PLAY {
            let w = self.leader();
            self.finish(self.tick, w, false);
        }
    }

    /// a round begins in tick t: the map, the mode and the difficulty of Room::next (every bot takes its Skill), scores 0,
    /// the shells gone; with `place` every figure at a spawn point with full health and magazines (the first round without
    /// a setup phase: they stand where they came)
    fn begin(&mut self, t: u32, place: bool) {
        let next = self.room.next;
        if next.map != self.room.map {
            if let Some(m) = self.maps.get(next.map) {
                self.map = m.clone();
                self.room.map = next.map;
                self.crowd.set_map(&self.map);
            }
        }
        let changed = next.mode != self.room.mode;
        if next.difficulty != self.room.difficulty && (next.difficulty as usize) < DIFFICULTIES {
            for b in self.figs.values_mut().filter_map(|f| f.bot.as_mut()) {
                b.set_skill(Skill::of(next.difficulty));
            }
        }
        let difficulty = if (next.difficulty as usize) < DIFFICULTIES { next.difficulty } else { self.room.difficulty };
        let rate = self.cfg.rate;
        let until = t.wrapping_add(ROUND_TICKS * rate / RATE);
        self.room = Room {
            mode: next.mode,
            map: self.room.map,
            phase: PHASE_PLAY,
            round: self.room.round + 1,
            began: t,
            until,
            still_from: until,
            start_at: until.wrapping_add(END_TICKS * rate / RATE),
            red: 0,
            blue: 0,
            winner: 0,
            next: Setup { map: self.room.map, mode: next.mode, difficulty },
            limit: KILL_LIMIT[next.mode as usize % MODES],
            difficulty,
        };
        self.shells.clear();
        let cap = self.cfg.max_rewind as usize + 8;
        self.stand = HitHistory::new(cap);
        self.crouch = HitHistory::new(cap);
        for f in self.figs.values_mut() {
            f.kills = 0;
            f.deaths = 0;
        }
        if changed {
            self.assign_teams();
        }
        if place {
            self.place_all();
        }
        if self.record {
            self.events.push(Event::Begin { tick: t, round: self.room.round, map: self.room.map, mode: self.room.mode });
        }
    }

    /// the room's clock begins in tick t: the setup phase, or round 1 at once
    fn start(&mut self, t: u32) {
        if self.cfg.setup == 0 {
            self.begin(t, false);
            return;
        }
        let r = &mut self.room;
        r.phase = PHASE_SETUP;
        r.still_from = t;
        r.start_at = t.wrapping_add(self.cfg.setup);
        r.until = r.start_at;
    }

    /// the creator's choice in tick t: round 1 plays it, ROUND_LEAD from now (only in the setup phase)
    fn choose(&mut self, t: u32, s: Setup) {
        if self.room.phase != PHASE_SETUP || self.chosen {
            self.stats.refused += 1;
            return;
        }
        self.chosen = true;
        self.stats.choices += 1;
        let r = &mut self.room;
        r.next = s;
        r.start_at = t.wrapping_add(ROUND_LEAD * self.cfg.rate / RATE);
        r.until = r.start_at;
    }

    /// `points` of damage by a shot or a burst of `shooter` to `victim` (itself: its own burst), all of that shot or
    /// burst at once -> false when it cannot be hurt (dead, protected, gone)
    fn hurt(&mut self, victim: u16, shooter: u16, weapon: u8, points: i32, head: bool) -> bool {
        // (only while a round is played; never a team mate)
        if self.room.phase != PHASE_PLAY || self.mates(shooter, victim) {
            return false;
        }
        let tick = self.tick;
        let from_bot = self.figs.get(&shooter).is_some_and(|s| s.is_bot());
        let own = victim == shooter;
        let hurts = self.cfg.damage;
        let difficulty = self.room.difficulty;
        let Some(v) = self.figs.get_mut(&victim).filter(|v| !v.state.dead() && (tick.wrapping_sub(v.safe_until) as i32) >= 0) else { return false };
        let taken = if hurts { damage(points, from_bot, v.is_bot(), own, difficulty) } else { 0 };
        v.health -= taken;
        let kill = v.health <= 0;
        if !own {
            self.stats.hits += 1;
            self.stats.heads += head as u64;
            if let Some(s) = self.figs.get_mut(&shooter) {
                s.hits = s.hits.wrapping_add(1);
                s.heads = s.heads.wrapping_add(head as u8);
            }
            self.tell(To::Player(shooter), GameEvent::Hit { victim, head, kill });
        }
        if self.record {
            self.events.push(Event::Hit { tick, shooter, victim, weapon, points, taken, head, kill });
        }
        if kill {
            self.kill(victim, shooter, weapon, head);
        }
        true
    }

    /// the nearest thing on a ray among the map and the rewound figures (standing, crouched): a figure (and whether on
    /// the head) or nothing of them, and where the ray ends
    fn trace(&self, sets: &[Vec<(u16, Vec3)>; 2], shooter: u16, from: Vec3, dir: Vec3) -> (Option<(u16, bool)>, Option<Vec3>) {
        let mut best: Option<(f64, u16, Vec3, bool)> = None;
        let mut wall: Option<f64> = None;
        for (crouched, figs) in [false, true].into_iter().zip(sets) {
            let shape = self.mover.shape(crouched);
            match hitscan(&self.map.world, figs, &shape, shooter, from, dir, RANGE) {
                Some(Hit::Figure { id, t, point }) => {
                    if best.is_none_or(|b| t < b.0 || (t == b.0 && id < b.1)) {
                        let c = figs.iter().find(|x| x.0 == id).map_or(point, |x| x.1);
                        best = Some((t, id, point, self.mover.head(crouched, c, point)));
                    }
                }
                Some(Hit::World { t, .. }) => wall = Some(t),
                None => {}
            }
        }
        match best.filter(|b| wall.is_none_or(|w| b.0 <= w)) {
            Some((_, id, point, head)) => (Some((id, head)), Some(point)),
            None => (None, wall.map(|w| from + dir * w)),
        }
    }

    fn shoot(&mut self, shooter: u16, view: u16) {
        let tick = self.tick;
        let Some(f) = self.figs.get_mut(&shooter) else { return };
        f.safe_until = tick; // shooting ends the protection
        let from = self.mover.eye(&f.state);
        let guns = f.state.guns();
        let (weapon, gun) = (guns.held, gun_of(guns.held));
        let (yaw, pitch) = (f.yaw, f.pitch);
        let (dir, _, _) = game::camera::basis(angle_f(yaw), pitch_f(pitch));
        self.stats.shots += 1;
        self.stats.shots_by[weapon as usize & 3] += 1;
        if weapon == W_LAUNCHER {
            let id = (SHELL_BASE..).find(|i| !self.shells.contains_key(i)).unwrap_or(SHELL_BASE);
            self.next_generation(id);
            self.shells.insert(id, (Shell::launch(shooter, tick, from, yaw, pitch), 0));
            if self.record {
                self.events.push(Event::Shot { tick, shooter, weapon, from, dir, hit: None, at: None, view });
            }
            return;
        }
        if view as u32 > self.cfg.max_rewind * 256 {
            self.stats.clamped += 1;
        }
        let (vt, frac) = view_time(tick, view, self.cfg.max_rewind);
        let mut sets = core::mem::take(&mut self.scratch);
        self.stand.rewind(vt, frac, &mut sets[0]);
        self.crouch.rewind(vt, frac, &mut sets[1]);
        // (the team mates are not there for the shot: it passes them)
        if self.room.mode == MODE_TEAM {
            for set in sets.iter_mut() {
                set.retain(|x| !self.mates(shooter, x.0));
            }
        }
        // every ray, then the damage: what one shot does to a figure counts together
        let mut struck: Vec<(u16, i32, bool)> = Vec::new();
        let (mut first, mut end) = (None, None);
        for k in 0..if weapon == W_SCATTER { PELLETS } else { 1 } {
            let d = if weapon == W_SCATTER { pellet_dir(angle_f(yaw), pitch_f(pitch), guns.shots, k) } else { dir };
            let (hit, at) = self.trace(&sets, shooter, from, d);
            if k == 0 {
                end = at;
            }
            let Some((victim, head)) = hit else { continue };
            let head = head && gun.head > gun.damage;
            let points = if head { gun.head } else { gun.damage };
            match struck.iter_mut().find(|s| s.0 == victim) {
                Some(s) => {
                    s.1 += points;
                    s.2 |= head;
                }
                None => struck.push((victim, points, head)),
            }
        }
        self.scratch = sets;
        let at = self.events.len();
        for (victim, points, head) in struck {
            if self.hurt(victim, shooter, weapon, points, head) && first.is_none() {
                first = Some((victim, head));
            }
        }
        if self.record {
            // (before what it did)
            self.events.insert(at, Event::Shot { tick, shooter, weapon, from, dir, hit: first, at: end, view });
        }
    }

    /// the figures in the shells' way through this tick
    fn targets(&self) -> Vec<Target> {
        let mut v = Vec::new();
        for (id, f) in self.figs.iter().filter(|(_, f)| !f.state.dead()) {
            let to = self.mover.centre(&f.state);
            let way = f.state.feet() - f.was;
            v.push(Target { id: *id, shape: self.mover.shape(f.state.crouched()), from: to - way, to });
        }
        v
    }

    /// every shell that was already under way flies its piece of this tick and bursts at the first contact; the burst
    /// ones leave the snapshots after SHELL_SHOW ticks
    fn fly(&mut self) {
        let tick = self.tick;
        self.shells.retain(|_, s| !s.0.burst || (tick.wrapping_sub(s.1) as i32) < 0);
        if self.shells.is_empty() {
            return;
        }
        let ids: Vec<u16> = self.shells.iter().filter(|(_, s)| !s.0.burst && s.0.born != tick).map(|(id, _)| *id).collect();
        for id in ids {
            let Some(shell) = self.shells.get(&id).map(|s| s.0) else { continue };
            let age = tick.wrapping_sub(shell.born);
            let (a, b) = (vec_f(shell.place(age - 1)), vec_f(shell.place(age)));
            // (anew for each: the burst of one may have ended a figure; the shooter's team mates are not in its way)
            let targets: Vec<Target> = self.targets().into_iter().filter(|x| !self.mates(shell.owner, x.id)).collect();
            let hit = first_hit(&self.map.world, a, b, shell.owner, &targets);
            if let Some((t, met)) = hit {
                self.burst(id, a + (b - a) * t, met);
            } else if age >= SHELL_LIFE {
                self.burst(id, b, None);
            }
        }
    }

    /// a shell bursts: the weapon's damage to the figure it met, burst_points to the others and to its own shooter
    fn burst(&mut self, id: u16, at: Vec3, met: Option<u16>) {
        let tick = self.tick;
        let Some(s) = self.shells.get_mut(&id) else { return };
        s.0 = s.0.burst_at(at);
        s.1 = tick.wrapping_add(SHELL_SHOW);
        let (owner, born, at) = (s.0.owner, s.0.born, vec_f(s.0.pos));
        self.stats.bursts += 1;
        if self.record {
            self.events.push(Event::Burst { tick, owner, born, at, met });
        }
        let mut points: Vec<(u16, i32)> = Vec::new();
        // (a team mate is in the list too: hurt spares it)
        for (fid, f) in self.figs.iter().filter(|(_, f)| !f.state.dead()) {
            let p = if met == Some(*fid) { gun_of(W_LAUNCHER).damage } else { burst_points(&self.map, &self.mover, at, f.state.crouched(), self.mover.centre(&f.state)) };
            if p > 0 {
                points.push((*fid, p));
            }
        }
        for (victim, p) in points {
            self.hurt(victim, owner, W_LAUNCHER, p, false);
        }
    }

    /// a figure's replicated state
    pub fn figure_state(&self, f: &Figure) -> NetState {
        let mut fields = [0i32; FIG_FIELDS];
        Mover::to_fields(&f.state, &mut fields);
        fields[F_YAW] = f.yaw as i32;
        fields[F_PITCH] = f.pitch as i32;
        fields[F_HEALTH] = f.health;
        fields[F_KILLS] = f.kills;
        fields[F_DEATHS] = f.deaths;
        let mut info = (f.spawn_dir & 63) << INFO_SPAWN_SHIFT | (f.team as i32 & 3) << INFO_TEAM_SHIFT;
        if (self.tick.wrapping_sub(f.safe_until) as i32) < 0 {
            info |= INFO_PROTECTED;
        }
        fields[F_INFO] = info;
        NetState::new(KIND_FIG, &fields)
    }
}

impl RoomSim for Match {
    fn schema(&self) -> &Schema {
        &self.schema
    }

    fn baseline(&self) -> &Snapshot {
        &self.baseline
    }

    fn join(&mut self, name: &str) -> Option<u16> {
        if self.figs.len() >= self.cfg.max_figures && !self.drop_bot() {
            return None;
        }
        let id = self.add_figure(String::from(name), None)?;
        if self.creator.is_none() {
            self.creator = self.figs.get(&id).map(|f| (id, f.generation));
        }
        self.tell(To::AllBut(id), GameEvent::Joined { id, name: String::from(name) });
        Some(id)
    }

    fn leave(&mut self, player: u16) {
        if let Some(f) = self.remove(player) {
            self.tell(To::All, GameEvent::Left { id: player, name: f.name });
        }
        self.fill_bots();
        self.balance();
    }

    /// the creator's choice of map, mode and difficulty (EV_SETUP), taken at the next step: only from the creator, only in
    /// the setup phase, once, a map of the room's set, a mode and a difficulty the game has; anything else is refused and
    /// the room keeps its own
    fn on_event(&mut self, player: u16, e: &NetEvent) {
        if e.channel != EV_SETUP {
            return;
        }
        let from_creator = self.creator() == Some(player);
        match Setup::decode(&e.data).filter(|s| self.maps.get(s.map).is_some()) {
            Some(s) if from_creator && self.room.phase == PHASE_SETUP && !self.chosen && self.pending.is_none() => self.pending = Some(s),
            _ => self.stats.refused += 1,
        }
    }

    fn take_events(&mut self, out: &mut Vec<RoomEvent>) {
        out.append(&mut self.net);
    }

    fn step(&mut self, tick: u32, dt: f64, inputs: &[(u16, NetInput, bool)]) {
        self.tick = tick;
        // the room's phase: its clock begins, the creator's choice, a round ends by the time, the next one begins
        if !self.started {
            self.started = true;
            self.start(tick);
        }
        if let Some(s) = self.pending.take() {
            self.choose(tick, s);
        }
        match self.room.phase {
            PHASE_PLAY if tick_diff(tick, self.room.until) >= 0 => {
                let w = self.leader();
                self.finish(tick, w, true);
            }
            PHASE_SETUP | PHASE_END if tick_diff(tick, self.room.start_at) >= 0 => self.begin(tick, true),
            _ => {}
        }
        let still = self.room.still(tick);
        // back from the dead (while a round is played: the next one places everybody)
        let due: Vec<u16> = if self.room.phase == PHASE_PLAY {
            self.figs.iter().filter(|(_, f)| f.state.dead() && (tick.wrapping_sub(f.back_at) as i32) >= 0).map(|(id, _)| *id).collect()
        } else {
            Vec::new()
        };
        for id in due {
            self.place(id);
        }
        for f in self.figs.values_mut() {
            f.was = f.state.feet();
        }
        // the bots think (from the state at the start of the tick; standing still, they only keep their view)
        let mut bot_inputs: Vec<(u16, NetInput)> = Vec::new();
        let ids: Vec<u16> = self.figs.iter().filter(|(_, f)| f.is_bot()).map(|(id, _)| *id).collect();
        for id in ids {
            if still {
                if let Some(b) = self.figs.get(&id).and_then(|f| f.bot.as_ref()) {
                    let (yaw, pitch) = b.view();
                    bot_inputs.push((id, NetInput { yaw: angle_q(yaw), pitch: game::net::quant::pitch_q(pitch), ..NetInput::default() }));
                }
                continue;
            }
            self.seen.clear();
            let team = if self.room.mode == MODE_TEAM { self.team_of(id) } else { TEAM_NONE };
            for (oid, o) in &self.figs {
                // (a team mate is nobody to shoot at)
                if *oid == id || (team != TEAM_NONE && o.team == team) {
                    continue;
                }
                let hittable = !o.state.dead() && (tick.wrapping_sub(o.safe_until) as i32) >= 0;
                self.seen.push(Seen { id: *oid, centre: self.mover.centre(&o.state), vel: o.state.velocity(), hittable });
            }
            let fire = self.cfg.bot_fire;
            let (map, mover, seen) = (&self.map, &self.mover, &self.seen);
            if let Some(f) = self.figs.get_mut(&id) {
                if let Some(b) = &mut f.bot {
                    let mut i = b.think(tick, &f.state, f.health, mover, map, seen);
                    if !fire {
                        i.buttons &= !BTN_FIRE;
                    }
                    bot_inputs.push((id, i));
                }
            }
        }
        // every figure moves (id order), each among the others where they are at that moment: the crowd holds every
        // figure as it begins the tick, and each step puts its figure where it ended (crowd.rs)
        let figs = &self.figs;
        self.crowd.retain(|id| figs.contains_key(&id));
        for (id, f) in &self.figs {
            self.crowd.put(*id, &f.state);
        }
        let ids: Vec<u16> = self.figs.keys().copied().collect();
        let mut views: Vec<(u16, u16)> = Vec::new();
        for id in ids {
            let input = inputs.iter().find(|x| x.0 == id).map(|x| x.1).or_else(|| bot_inputs.iter().find(|x| x.0 == id).map(|x| x.1));
            let Some(input) = input else { continue };
            let input = if still { neutral(input) } else { input };
            let (map, mover, crowd, block) = (&self.map, &self.mover, &mut self.crowd, self.cfg.block);
            let Some(f) = self.figs.get_mut(&id) else { continue };
            if !f.state.dead() {
                f.yaw = input.yaw;
                f.pitch = input.pitch;
            }
            f.state = if block { mover.step_among(crowd.world(), crowd.body(id), &f.state, &input, dt) } else { mover.step(&map.world, &f.state, &input, dt) };
            crowd.put(id, &f.state);
            if f.state.fired() {
                views.push((id, input.view));
            }
        }
        // out of the map
        let fallen: Vec<u16> = self.figs.iter().filter(|(_, f)| !f.state.dead() && f.state.feet().y < KILL_Y).map(|(id, _)| *id).collect();
        for id in fallen {
            self.kill(id, id, W_NONE, false);
        }
        // the hit volumes after the tick
        let (mut s, mut c) = (Vec::new(), Vec::new());
        for (id, f) in &self.figs {
            if f.state.flags & F_DEAD != 0 {
                continue;
            }
            let p = self.mover.centre(&f.state);
            if f.state.crouched() { c.push((*id, p)) } else { s.push((*id, p)) }
        }
        self.stand.record(tick, &s);
        self.crouch.record(tick, &c);
        // the shots of the tick
        for (id, view) in views {
            let alive = self.figs.get(&id).is_some_and(|f| !f.state.dead());
            if alive {
                self.shoot(id, view);
            }
        }
        self.fly();
    }

    fn snapshot(&self, tick: u32, out: &mut Snapshot) {
        out.tick = tick;
        out.ents.clear();
        for (id, f) in &self.figs {
            out.ents.push(Ent { id: *id, generation: f.generation, state: self.figure_state(f) });
        }
        for (id, f) in &self.figs {
            let mut fields = [0i32; TAG_FIELDS];
            fields[0] = *id as i32;
            name_fields(&f.name, &mut fields[1..]);
            out.ents.push(Ent { id: TAG_BASE + *id, generation: f.generation, state: NetState::new(KIND_TAG, &fields) });
        }
        out.ents.push(Ent { id: ROOM_ID, generation: 0, state: self.room.state() });
        for (id, s) in &self.shells {
            out.ents.push(Ent { id: *id, generation: self.gens.get(id).copied().unwrap_or(0), state: s.0.state() });
        }
    }

    fn priority(&self, _viewer: u16, e: &Ent) -> u32 {
        match e.state.kind {
            // (it changes seldom, and when it does every client needs it at once: the schedule)
            KIND_ROOM => 1000,
            KIND_FIG => 64,
            KIND_SHELL => 48,
            _ => 4,
        }
    }
}
