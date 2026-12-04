// round -- the rounds of a room of game 1 and what a client follows of them: the room's state as the snapshots carry it
// (one entity of KIND_ROOM: the mode, the map, the phase and its schedule, the team scores, the winner, the bots'
// difficulty), the creator's choice of map, mode and difficulty (a client event), the maps a room may play, and on a
// client the map it predicts each tick with and the input it predicts with
//
//   MapSet    the maps by id: every map of map::MAPS parsed once (a server shares it between its rooms), or a test's own
//   Setup     the creator's choice: a map id, a mode and the bots' difficulty (three bytes on EV_SETUP)
//   Room      the replicated room state: state() / of(); still(t) and map_at(t), the schedule both sides apply
//   still     from `still_from` until `start_at` every input is neutral (no buttons, no axes; the view still turns): the
//             server applies it to every figure, a client that knows the schedule to its own input
//   Follow    a client's side: the room of its newest snapshot, the map for the tick it predicts, the input of a tick
//
// Why a schedule and not a flag in the state: what the server decides alone (the end of a round, the creator's choice)
// would reach a client a round trip after its own figure had gone on, and every client would be corrected.  The room
// decides ROUND_LEAD ticks ahead instead (rules.rs), the time limit is known from the round's start, and a client that
// learned the schedule before it predicts those ticks does the same as the server: standing still costs no correction.
// What a client cannot know stays a correction like a return after a death: where the server places it at the next
// round's start.
//
// The map switch: a room plays the creator's map from round 1 on (Room::next until then).  A client predicts with the
// map of Room::map_at(tick), so it takes the new map with the first tick of the new round, before the snapshot of that
// round comes; the snapshot's reconciliation then replays on the right map.  A snapshot of an older tick that matches
// replays nothing.

use alloc::sync::Arc;
use alloc::vec::Vec;

use game::net::client::NetClient;
use game::net::input::NetInput;
use game::net::snapshot::{tick_diff, NetState, Snapshot};

use crate::map::{load, Map, MAPS};
use crate::movement::Mover;
use crate::rules::*;

/// the maps a room may play, by id (see the module header)
#[derive(Clone)]
pub struct MapSet {
    maps: Vec<(u8, Arc<Map>)>,
}

impl MapSet {
    /// every map the game offers (map::MAPS), each parsed once
    pub fn all() -> MapSet {
        MapSet { maps: MAPS.iter().filter_map(|i| load(i.id).map(|m| (i.id, m))).collect() }
    }

    /// these maps (the first is the default); an empty list is no set
    pub fn new(maps: Vec<(u8, Arc<Map>)>) -> Option<MapSet> {
        (!maps.is_empty()).then_some(MapSet { maps })
    }

    /// one map under this id
    pub fn one(id: u8, map: Arc<Map>) -> MapSet {
        MapSet { maps: alloc::vec![(id, map)] }
    }

    /// the map of an id (None: not in this set)
    pub fn get(&self, id: u8) -> Option<&Arc<Map>> {
        self.maps.iter().find(|m| m.0 == id).map(|m| &m.1)
    }

    /// the default: the first map, and its id
    pub fn first(&self) -> (u8, &Arc<Map>) {
        (self.maps[0].0, &self.maps[0].1)
    }

    /// the ids in order
    pub fn ids(&self) -> impl Iterator<Item = u8> + '_ {
        self.maps.iter().map(|m| m.0)
    }
}

/// the creator's choice of map, mode and the bots' difficulty (EV_SETUP)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub map: u8,
    pub mode: u8,
    /// DIFF_*
    pub difficulty: u8,
}

impl Default for Setup {
    /// map 0, free-for-all, Mittel
    fn default() -> Self {
        Setup { map: 0, mode: MODE_FFA, difficulty: DIFF_MEDIUM }
    }
}

impl Setup {
    pub fn encode(&self) -> [u8; 3] {
        [self.map, self.mode, self.difficulty]
    }

    /// three bytes, a mode and a difficulty the game has (whether the map exists the room decides: its MapSet)
    pub fn decode(d: &[u8]) -> Option<Setup> {
        match d {
            [map, mode, difficulty] if (*mode as usize) < MODES && (*difficulty as usize) < DIFFICULTIES => Some(Setup { map: *map, mode: *mode, difficulty: *difficulty }),
            _ => None,
        }
    }
}

/// the room's state (see the module header): the fields of its entity in this order
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// the mode and the map of the round (MODE_*, a map id)
    pub mode: u8,
    pub map: u8,
    /// PHASE_*
    pub phase: u8,
    /// the round (1, 2, ...; 0 before the first)
    pub round: u32,
    /// the tick the round began
    pub began: u32,
    /// the tick the phase ends: the time limit while a round is played, else the next round's start
    pub until: u32,
    /// from this tick until start_at every input is neutral
    pub still_from: u32,
    /// the tick the next round begins (everybody placed anew, scores 0)
    pub start_at: u32,
    /// the teams' kills this round (Team)
    pub red: i32,
    pub blue: i32,
    /// who won the last round: a figure (free-for-all) or a team (TEAM_*); 0: a draw, or none yet
    pub winner: u16,
    /// the map, the mode and the difficulty of the round that begins at start_at
    pub next: Setup,
    /// the kills that end this round
    pub limit: i32,
    /// the bots' difficulty this round (DIFF_*)
    pub difficulty: u8,
}

impl Default for Room {
    /// before its first tick: setting up, everything 0, Mittel
    fn default() -> Self {
        Room { mode: MODE_FFA, map: 0, phase: PHASE_SETUP, round: 0, began: 0, until: 0, still_from: 0, start_at: 0, red: 0, blue: 0, winner: 0, next: Setup::default(), limit: 0, difficulty: DIFF_MEDIUM }
    }
}

impl Room {
    /// as the replicated entity
    pub fn state(&self) -> NetState {
        let f: [i32; ROOM_FIELDS] = [
            self.mode as i32,
            self.map as i32,
            self.phase as i32,
            self.round as i32,
            self.began as i32,
            self.until as i32,
            self.still_from as i32,
            self.start_at as i32,
            self.red,
            self.blue,
            self.winner as i32,
            self.next.map as i32 | (self.next.mode as i32) << 8 | (self.next.difficulty as i32) << 16,
            self.limit,
            self.difficulty as i32,
        ];
        NetState::new(KIND_ROOM, &f)
    }

    /// of a replicated entity (None: another kind)
    pub fn of(s: &NetState) -> Option<Room> {
        let f = &s.fields;
        (s.kind == KIND_ROOM && f.len() >= ROOM_FIELDS).then(|| Room {
            mode: f[0] as u8,
            map: f[1] as u8,
            phase: f[2] as u8,
            round: f[3] as u32,
            began: f[4] as u32,
            until: f[5] as u32,
            still_from: f[6] as u32,
            start_at: f[7] as u32,
            red: f[8],
            blue: f[9],
            winner: f[10] as u16,
            next: Setup { map: f[11] as u8, mode: (f[11] >> 8) as u8, difficulty: (f[11] >> 16) as u8 },
            limit: f[12],
            difficulty: f[13] as u8,
        })
    }

    /// the room of a snapshot (None: none in it)
    pub fn of_snapshot(s: &Snapshot) -> Option<Room> {
        s.get(ROOM_ID).and_then(|e| Room::of(&e.state))
    }

    /// is every input of tick t neutral (see the module header)
    pub fn still(&self, t: u32) -> bool {
        tick_diff(t, self.still_from) >= 0 && tick_diff(t, self.start_at) < 0
    }

    /// the map tick t is played on: the next round's from its start on
    pub fn map_at(&self, t: u32) -> u8 {
        if tick_diff(t, self.start_at) >= 0 && self.still_from != self.start_at { self.next.map } else { self.map }
    }

    /// the team ahead (0: level), and of free-for-all nothing
    pub fn leader(&self) -> u8 {
        if self.mode != MODE_TEAM || self.red == self.blue {
            TEAM_NONE
        } else if self.red > self.blue {
            TEAM_RED
        } else {
            TEAM_BLUE
        }
    }
}

/// a tick's input standing still: no buttons (no shot, no reload, no switch, no jump, no crouch), no axes; the view stays
pub fn neutral(i: NetInput) -> NetInput {
    NetInput { buttons: 0, move_x: 0, move_z: 0, ..i }
}

/// what a client follows of its room (see the module header)
#[derive(Clone)]
pub struct Follow {
    pub maps: Arc<MapSet>,
    /// the map it predicts with now, and its id
    pub map: Arc<Map>,
    pub id: u8,
    /// the room of the newest snapshot
    pub room: Option<Room>,
    /// the maps it took on since it began (tests)
    pub switches: u32,
}

impl Follow {
    /// with the set's first map until the room says another
    pub fn new(maps: Arc<MapSet>) -> Follow {
        let (id, map) = maps.first();
        let map = map.clone();
        Follow { maps, map, id, room: None, switches: 0 }
    }

    /// the room of the client's newest snapshot (after it decoded what came)
    pub fn update(&mut self, c: &NetClient<Mover>) {
        if let Some(r) = c.newest().and_then(Room::of_snapshot) {
            self.room = Some(r);
        }
    }

    /// the map to predict tick t with (it switches when the room says so; a map this side does not know: it stays)
    pub fn at(&mut self, t: u32) -> &Arc<Map> {
        if let Some(want) = self.room.map(|r| r.map_at(t)).filter(|w| *w != self.id) {
            if let Some(m) = self.maps.get(want) {
                self.map = m.clone();
                self.id = want;
                self.switches += 1;
            }
        }
        &self.map
    }

    /// the input to predict tick t with: neutral before the room is known and while it stands still
    pub fn input(&self, t: u32, i: NetInput) -> NetInput {
        match self.room {
            Some(r) if !r.still(t) => i,
            _ => neutral(i),
        }
    }

    /// the map of the newest snapshot's room (what the picture shows: it changes with the snapshot that places the own
    /// figure anew)
    pub fn shown(&self) -> &Arc<Map> {
        self.room.and_then(|r| self.maps.get(r.map)).unwrap_or(&self.map)
    }
}
