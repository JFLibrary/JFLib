// play -- a client of game 1 while it plays: the connection (the practice mode in this process, or a server over
// UDP or WebSocket), the controls, the ticks (game::Input's tick -> NetInput -> NetClient::step: prediction), what
// the frame shows (the own figure predicted and blended by the clock's alpha, the others interpolated) and what the
// HUD needs (health, the weapon and its rounds, the hit marker, the kill feed, the scores, the round: mode, time, limit,
// team scores, the winner; name tags over the figures in sight in Team); effects for the scene (muzzle
// flashes, tracers, impacts, bursts, puffs) from the own predicted shots, the others' shot counters and the shells
// (shells.rs).  For a shot comes one Fx::MuzzleOwn or Fx::Muzzle with the weapon (at most one a figure and frame), for a
// burst one Fx::Burst, each with its sound.  The kill feed and the hit marker come
// from the room's events (game::net's reliable events: each once); the own figure is drawn with the decaying rest of
// a correction (NetClient::smoothing); leaving sends LEAVE (the server lets the figure go at once)
//
// The room (round.rs: Follow): every tick is predicted on the map the room plays then and with a neutral input while
// the room stands still (the end of a round), so the prediction stays the server's; the picture shows the map of the
// newest snapshot (it changes with the snapshot that places the own figure anew) and none of the others until their
// interpolated time has reached the round's start.  A client that makes a room sends its creator's choice of map and
// mode once it is in it (EV_SETUP).
//
//   Controls        the actions (ActionMap) and their defaults: WASD by place, Space, Ctrl, Shift, the mouse, R, Tab,
//                   1 to 4 and the wheel for the weapons, the right button for the Praezisionsgewehr's zoom (the
//                   client's alone: a smaller field of view and slower turning; the server knows nothing of it); a
//                   game pad's beside them (wave 4: the sticks walk and look, RT fires, LT zooms, A jumps, B crouches,
//                   X reloads, Y and RB the next weapon, LB the one before, the D-pad the four, LS walks quietly, View
//                   holds the scoreboard; Controls::PAD has the table), pad_defaults for a settings file from before
//   Conn            Local (practice: a server with bots on the simulated network) or Online (NetLink)
//   Play::frame     one frame: the ticks due with the input, the scene's Frame and effects, the HUD's state
//   Play::ears      what to hear (ears.rs): the app takes ears.cues after every frame

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::input::{ActionId, ActionKind, ActionMap, Bind, Input, Source, MOUSE_LEFT, MOUSE_RIGHT};
use game::net::client::{lerp_angle_field, lerp_field, NetClient, Phase, Remote};
use game::net::input::NetInput;
use game::net::link::NetLink;
use game::net::predict::Movement;
use game::net::quant::{angle_f, angle_q, axis_q, pitch_f, pitch_q, POS_STEPS};
use game::net::server::ServerOptions;
use game::net::{tick_diff, RoomCode};
use game::Vec3;
use game1_core::guns::{pellet_dir, Guns};
use game1_core::map::Map;
use game1_core::movement::{MoveState, Mover, F_CROUCH, F_DEAD, F_GROUND};
use game1_core::round::{Follow, MapSet, Room, Setup};
use game1_core::rules::*;
use game1_core::shell::Shell;
use game1_core::sim::MatchConfig;
use physics::Filter;
use plat::{KC_1, KC_2, KC_3, KC_4, KC_A, KC_C, KC_CONTROL_LEFT, KC_D, KC_R, KC_S, KC_SHIFT_LEFT, KC_SPACE, KC_TAB, KC_W};
use plat::{PAD_A, PAD_B, PAD_BACK, PAD_DOWN, PAD_LB, PAD_LEFT, PAD_LS, PAD_LT, PAD_LX, PAD_LY, PAD_RB, PAD_RIGHT, PAD_RT, PAD_RX, PAD_RY, PAD_UP, PAD_X, PAD_Y};

use crate::ears::Ears;
use crate::local::{Local, LOCAL};
use crate::look::{self, GunView, Group, Models, Pose, VmState, KICK_DECAY, PALETTE, TEAM_JACKETS};
use crate::scene::{Frame, Fx};
use crate::shells::Shells;
use crate::sound::Cue;

/// the actions of game 1
#[derive(Clone, Copy, Debug)]
pub struct Controls {
    pub fwd: ActionId,
    pub side: ActionId,
    pub jump: ActionId,
    pub crouch: ActionId,
    pub walk: ActionId,
    pub fire: ActionId,
    pub reload: ActionId,
    /// the weapons 0 ..= 3, the next one and the one before
    pub weapon: [ActionId; WEAPONS],
    pub next_weapon: ActionId,
    pub prev_weapon: ActionId,
    pub zoom: ActionId,
    pub scores: ActionId,
    pub look_x: ActionId,
    pub look_y: ActionId,
}

/// a game pad's button as a binding
const fn pad(b: usize) -> Bind {
    Bind::new(Source::PadButton(b as u8))
}

impl Controls {
    /// a game pad's defaults: (action, its pad bindings); the sticks' axes after lib/game's radial dead zone, the left
    /// stick's up is forward (the pad reports down positive), the right stick turns at PadSettings' rate.  Pausing is
    /// the pad's Menu button, the app's (app.rs): like Esc it is no action
    pub const PAD: [(&'static str, &'static [Bind]); 17] = [
        ("forward", &[Bind::scaled(Source::PadAxis(PAD_LY as u8), -1.0)]),
        ("strafe", &[Bind::new(Source::PadAxis(PAD_LX as u8))]),
        ("jump", &[pad(PAD_A)]),
        ("crouch", &[pad(PAD_B)]),
        ("walk", &[pad(PAD_LS)]),
        ("fire", &[pad(PAD_RT)]),
        ("reload", &[pad(PAD_X)]),
        ("weapon1", &[pad(PAD_UP)]),
        ("weapon2", &[pad(PAD_RIGHT)]),
        ("weapon3", &[pad(PAD_DOWN)]),
        ("weapon4", &[pad(PAD_LEFT)]),
        ("next_weapon", &[pad(PAD_Y), pad(PAD_RB)]),
        ("prev_weapon", &[pad(PAD_LB)]),
        ("zoom", &[pad(PAD_LT)]),
        ("scores", &[pad(PAD_BACK)]),
        ("look_x", &[Bind::new(Source::PadAxis(PAD_RX as u8))]),
        ("look_y", &[Bind::new(Source::PadAxis(PAD_RY as u8))]),
    ];

    /// an action's pad defaults (Controls::PAD)
    pub fn pad_of(name: &str) -> &'static [Bind] {
        Controls::PAD.iter().find(|p| p.0 == name).map_or(&[], |p| p.1)
    }

    /// the action map with its defaults -> (map, ids)
    pub fn map() -> (ActionMap, Controls) {
        let mut m = ActionMap::new();
        // (the keyboard's and the mouse's first, then the pad's: the keys page shows the first two of a line)
        let mut add = |name: &str, kind: ActionKind, own: &[Bind]| {
            let mut all: Vec<Bind> = own.to_vec();
            all.extend_from_slice(Controls::pad_of(name));
            m.add(name, kind, &all)
        };
        let fwd = add("forward", ActionKind::Axis, &[Bind::key(KC_W), Bind::scaled(Source::Key(KC_S), -1.0)]);
        let side = add("strafe", ActionKind::Axis, &[Bind::key(KC_D), Bind::scaled(Source::Key(KC_A), -1.0)]);
        let jump = add("jump", ActionKind::Button, &[Bind::key(KC_SPACE)]);
        let crouch = add("crouch", ActionKind::Button, &[Bind::key(KC_CONTROL_LEFT), Bind::key(KC_C)]);
        let walk = add("walk", ActionKind::Button, &[Bind::key(KC_SHIFT_LEFT)]);
        let fire = add("fire", ActionKind::Button, &[Bind::new(Source::Mouse(MOUSE_LEFT))]);
        let reload = add("reload", ActionKind::Button, &[Bind::key(KC_R)]);
        let weapon = [("weapon1", KC_1), ("weapon2", KC_2), ("weapon3", KC_3), ("weapon4", KC_4)].map(|(n, k)| add(n, ActionKind::Button, &[Bind::key(k)]));
        let next_weapon = add("next_weapon", ActionKind::Button, &[Bind::new(Source::WheelDown)]);
        let prev_weapon = add("prev_weapon", ActionKind::Button, &[Bind::new(Source::WheelUp)]);
        let zoom = add("zoom", ActionKind::Button, &[Bind::new(Source::Mouse(MOUSE_RIGHT))]);
        let scores = add("scores", ActionKind::Button, &[Bind::key(KC_TAB)]);
        let look_x = add("look_x", ActionKind::Motion, &[Bind::new(Source::MouseX)]);
        let look_y = add("look_y", ActionKind::Motion, &[Bind::new(Source::MouseY)]);
        (m, Controls { fwd, side, jump, crouch, walk, fire, reload, weapon, next_weapon, prev_weapon, zoom, scores, look_x, look_y })
    }

    /// (after ActionMap::load) the pads' defaults where a settings file names an action without any pad's source: game
    /// pads came with wave 4 and no page binds them yet, so such a line was written before (or by the keys page, which
    /// keeps the pad's) -> the actions that got them
    pub fn pad_defaults(m: &mut ActionMap) -> usize {
        let mut n = 0;
        let ids: Vec<ActionId> = m.ids().collect();
        for a in ids {
            let pads = Controls::pad_of(m.name(a));
            if pads.is_empty() || m.binds(a).iter().any(|b| b.source.is_pad()) {
                continue;
            }
            let mut binds = m.binds(a).to_vec();
            binds.extend_from_slice(pads);
            n += m.set_binds(a, &binds) as usize;
        }
        n
    }

    /// the weapon wanted after a tick's presses, `want` before them
    pub fn weapon_wanted(&self, t: &game::TickInput, want: u8) -> u8 {
        let n = WEAPONS as u8;
        let w = match (t.pressed(self.next_weapon), t.pressed(self.prev_weapon)) {
            (true, false) => (want + 1) % n,
            (false, true) => (want + n - 1) % n,
            _ => want,
        };
        self.weapon.iter().position(|a| t.pressed(*a)).map_or(w, |k| k as u8)
    }

    /// the NetInput of a tick from the input's tick, the view and the weapon wanted
    pub fn net_input(&self, t: &game::TickInput, yaw: f64, pitch: f64, want: u8) -> NetInput {
        let mut b = want_weapon(want);
        for (a, bit) in [(self.jump, BTN_JUMP), (self.crouch, BTN_CROUCH), (self.walk, BTN_WALK), (self.fire, BTN_FIRE), (self.reload, BTN_RELOAD)] {
            if t.down(a) {
                b |= bit;
            }
        }
        NetInput { buttons: b, move_x: axis_q(t.value(self.side)), move_z: axis_q(t.value(self.fwd)), yaw: angle_q(yaw), pitch: pitch_q(pitch), view: 0 }
    }
}

/// how a client is connected
pub enum Conn {
    /// the practice mode: a server with bots in this process
    Local(Box<Local>),
    /// a server over the network
    Online(Box<NetLink<Mover>>),
}

/// a line of the kill feed
#[derive(Clone, Debug)]
pub struct FeedLine {
    pub at: f64,
    pub killer: String,
    pub victim: String,
    /// the weapon (W_NONE: none, a fall)
    pub weapon: u8,
    pub head: bool,
    pub mine: bool,
    /// a line that is no kill (a player came or went): shown as it is
    pub note: String,
}

/// a row of the scoreboard
#[derive(Clone, Debug)]
pub struct Score {
    pub id: u16,
    pub name: String,
    pub kills: i32,
    pub deaths: i32,
    pub me: bool,
    /// its team (TEAM_NONE in free-for-all)
    pub team: u8,
}

/// a name over a figure in sight (Team): where its head is, its name, its team
#[derive(Clone, Debug)]
pub struct Tag {
    pub at: Vec3,
    pub name: String,
    pub team: u8,
}

/// what the HUD shows
#[derive(Clone, Debug, Default)]
pub struct Hud {
    /// in whole points (rules::health_points)
    pub health: i32,
    /// the weapon asked for, and the rounds of the four
    pub weapon: u8,
    pub rounds: [u32; WEAPONS],
    pub reloading: bool,
    pub dead: bool,
    pub killer: String,
    pub protected: bool,
    /// seconds left of the hit marker (and whether it was a kill or a head shot)
    pub hit: f64,
    pub hit_kill: bool,
    pub hit_head: bool,
    /// seconds left of the red flash after damage
    pub hurt: f64,
    pub feed: Vec<FeedLine>,
    pub room: String,
    pub phase: Option<Phase>,
    pub ping_ms: Option<f64>,
    /// the room's round (mode, map, phase, schedule, team scores, winner) and the own team
    pub round: Option<Room>,
    pub team: u8,
    /// seconds left of the phase (a round: the time limit; its end, the setup: the next round's start)
    pub secs: f64,
    /// the own kills and the most of anybody's this round
    pub kills: i32,
    pub best: i32,
    /// who won the round that ended: a name (free-for-all; "" for a team or a draw), and whether it was the own figure or
    /// team
    pub winner: String,
    pub won: bool,
    /// the names over the figures in sight (Team)
    pub tags: Vec<Tag>,
}

/// a client playing (see the module header)
pub struct Play {
    pub conn: Conn,
    /// what an online client follows of its room (the practice's is the Local's: follow())
    follow: Follow,
    /// the creator's choice, until it is sent
    choice: Option<Setup>,
    pub controls: Controls,
    pub yaw: f64,
    pub pitch: f64,
    pub hud: Hud,
    pub names: BTreeMap<u16, String>,
    /// the effects since the last frame handed to the scene
    pub fx: Vec<Fx>,
    /// what to hear since the app took it
    pub ears: Ears,
    rem: Vec<Remote>,
    shots: BTreeMap<u16, u8>,
    deaths: BTreeMap<u16, i32>,
    healths: BTreeMap<u16, i32>,
    phases: BTreeMap<u16, (f64, Vec3)>,
    last_health: i32,
    feed: VecDeque<FeedLine>,
    vm: VmState,
    /// the weapon in front of the camera (while switching: first the one put away), the one wanted
    vm_gun: u8,
    want: u8,
    guns: [GunView; WEAPONS],
    shells: Shells,
    /// the last tick predicted
    last_tick: Option<u32>,
    /// the zoom under way (0 ..= 1)
    zoom: f64,
    own_phase: f64,
    time: f64,
    last_ns: u64,
    pub ticks: u64,
    /// (--stats, stats.rs) the own shots predicted, the hits and kills the server reported
    pub counts: [u64; 3],
    /// the yaw the server gave the figure when it came back (applied once a life: the round and the deaths)
    spawned: Option<(u32, i32)>,
    /// the practice mode's time not yet run (us)
    carry_us: u64,
}

impl Play {
    /// the practice mode on `map` in free-for-all (see practice_with)
    pub fn practice(name: &str, bots: usize, map: Arc<Map>, seed: u64) -> Play {
        Play::practice_with(name, bots, Setup::default(), Arc::new(MapSet::one(0, map)), seed)
    }

    /// the practice mode: a server with `bots` bots in this process (its room plays the map, the mode and the
    /// difficulty chosen, from the first tick), the player over a millisecond of network
    pub fn practice_with(name: &str, bots: usize, setup: Setup, maps: Arc<MapSet>, seed: u64) -> Play {
        let cfg = MatchConfig { bots, seed, mode: setup.mode, map: setup.map, difficulty: setup.difficulty, ..MatchConfig::default() };
        let mut l = Local::with_maps(seed, ServerOptions::default(), cfg, maps.clone());
        l.add_client(name, false, LOCAL, 0);
        Play::with(Conn::Local(Box::new(l)), maps, None)
    }

    /// a server over the network: UDP (desktop) or a WebSocket ("ws://host:port/game1", in the browser "/game1"); with
    /// no room code it makes one and sends `choice` (the creator's map, mode and difficulty), else it joins and plays the
    /// room's
    pub fn online(ep: netchan::Endpoint, name: &str, room: Option<RoomCode>, choice: Option<Setup>, maps: Arc<MapSet>) -> Result<Play, String> {
        let opts = game::net::client::ClientOptions { name: String::from(name), room, ..Default::default() };
        let nc = NetClient::new(opts, Mover::default(), schema(), game1_core::sim::Match::empty_baseline());
        let cfg = netchan::ClientConfig { protocol: PROTOCOL, ..netchan::ClientConfig::default() };
        let link = NetLink::connect(ep, cfg, nc, WS_PATH).map_err(|e| alloc::format!("{}", e))?;
        Ok(Play::with(Conn::Online(Box::new(link)), maps, if room.is_none() { choice } else { None }))
    }

    fn with(conn: Conn, maps: Arc<MapSet>, choice: Option<Setup>) -> Play {
        let (_, controls) = Controls::map();
        Play {
            conn,
            follow: Follow::new(maps),
            choice,
            controls,
            yaw: 0.0,
            pitch: 0.0,
            hud: Hud::default(),
            names: BTreeMap::new(),
            fx: Vec::new(),
            ears: Ears::default(),
            rem: Vec::new(),
            shots: BTreeMap::new(),
            deaths: BTreeMap::new(),
            healths: BTreeMap::new(),
            phases: BTreeMap::new(),
            last_health: HEALTH,
            feed: VecDeque::new(),
            vm: VmState::default(),
            vm_gun: W_SPARK,
            want: W_SPARK,
            guns: Models::load().views(),
            shells: Shells::default(),
            last_tick: None,
            zoom: 0.0,
            own_phase: 0.0,
            time: 0.0,
            last_ns: 0,
            ticks: 0,
            counts: [0; 3],
            spawned: None,
            carry_us: 0,
        }
    }

    /// the netcode's client
    pub fn client(&self) -> &NetClient<Mover> {
        match &self.conn {
            Conn::Local(l) => &l.clients[0].client,
            Conn::Online(l) => &l.game,
        }
    }

    fn client_mut(&mut self) -> &mut NetClient<Mover> {
        match &mut self.conn {
            Conn::Local(l) => &mut l.clients[0].client,
            Conn::Online(l) => &mut l.game,
        }
    }

    /// the room's code (once in a room)
    pub fn room(&self) -> Option<RoomCode> {
        self.client().welcome().map(|w| w.room)
    }

    /// what the client follows of its room: the map it predicts with, the room's state
    pub fn follow(&self) -> &Follow {
        match &self.conn {
            Conn::Local(l) => &l.clients[0].follow,
            Conn::Online(_) => &self.follow,
        }
    }

    /// the map the client predicts with
    pub fn map(&self) -> Arc<Map> {
        self.follow().map.clone()
    }

    /// the map the picture shows: the newest snapshot's room's
    pub fn shown_map(&self) -> Arc<Map> {
        self.follow().shown().clone()
    }

    /// (practice) the server's room
    pub fn local_match_mut(&mut self) -> Option<&mut game1_core::sim::Match> {
        match &mut self.conn {
            Conn::Local(l) => l.room_match_mut(),
            Conn::Online(_) => None,
        }
    }

    /// leave: LEAVE and the end of the connection (the server lets the figure go at once)
    pub fn close(&mut self) {
        if let Conn::Online(link) = &mut self.conn {
            link.leave();
        }
    }

    /// how much larger the picture is now (1: no zoom)
    pub fn magnification(&self) -> f64 {
        1.0 + (ZOOM - 1.0) * self.zoom
    }

    /// turn the view by mouse motion (radians; the frame's, not the tick's: the camera turns every frame); zoomed in, as
    /// much slower as the picture is larger
    pub fn look(&mut self, dx: f64, dy: f64) {
        let k = 1.0 / self.magnification();
        self.yaw = game::camera::wrap_angle(self.yaw - dx * k);
        self.pitch = (self.pitch - dy * k).clamp(-game::camera::PITCH_LIMIT, game::camera::PITCH_LIMIT);
    }

    /// one frame at now_ns: the ticks due (each takes input.tick()), then the scene's frame
    pub fn frame(&mut self, now_ns: u64, input: &mut Input, playing: bool, fov: f64) -> Frame {
        let dt = if self.last_ns == 0 { 0.0 } else { (now_ns.saturating_sub(self.last_ns)) as f64 * 1e-9 };
        self.last_ns = now_ns;
        self.time += dt.min(0.25);
        let (yaw, pitch, ctl) = (self.yaw, self.pitch, self.controls);
        let zoom_held = playing && input.down(ctl.zoom);
        // the ticks in which the own figure fired: the tick, the state after it
        let mut fired: Vec<(u32, MoveState)> = Vec::new();
        let want = core::cell::Cell::new(self.want);
        let make = |input: &mut Input| -> NetInput {
            let t = input.tick();
            if playing {
                want.set(ctl.weapon_wanted(&t, want.get()));
                ctl.net_input(&t, yaw, pitch, want.get())
            } else {
                NetInput { buttons: want_weapon(want.get()), yaw: angle_q(yaw), pitch: pitch_q(pitch), ..NetInput::default() }
            }
        };
        match &mut self.conn {
            Conn::Local(l) => {
                self.carry_us = (self.carry_us + (dt * 1e6) as u64).min(250_000);
                let ms = self.carry_us / 1000;
                self.carry_us -= ms * 1000;
                for _ in 0..ms {
                    let stepped = l.step_ms(&mut |k, _c| if k == 0 { make(input) } else { NetInput::default() });
                    for (k, t) in stepped {
                        if k == 0 {
                            self.ticks += 1;
                            self.last_tick = Some(t);
                            if let Some(s) = l.clients[0].client.predicted() {
                                if s.fired() {
                                    fired.push((t, s));
                                }
                                self.ears.own_tick(&s);
                            }
                        }
                    }
                }
            }
            Conn::Online(link) => {
                link.pump(self.follow.world(), now_ns);
                self.follow.update(&link.game);
                if let Some(s) = self.choice {
                    if link.game.send_event(EV_SETUP, &s.encode()) {
                        self.choice = None;
                    }
                }
                let n = link.game.advance(now_ns);
                for _ in 0..n {
                    let t = link.game.tick();
                    self.follow.at(t);
                    let i = self.follow.input(t, make(input));
                    let t = link.game.step(self.follow.world(), i);
                    self.ticks += 1;
                    self.last_tick = Some(t);
                    if let Some(s) = link.game.predicted() {
                        if s.fired() {
                            fired.push((t, s));
                        }
                        self.ears.own_tick(&s);
                    }
                }
                link.flush();
                self.hud.ping_ms = Some(link.channel().rtt_ms() as f64);
            }
        }
        self.want = want.get();
        // the zoom: the Praezisionsgewehr in hand and ready
        let ready = self.client().predicted().is_some_and(|s| !s.dead() && s.guns().held == W_RIFLE && s.guns().busy == 0);
        let way = dt * 10.0;
        self.zoom = if zoom_held && ready { (self.zoom + way).min(1.0) } else { (self.zoom - way).max(0.0) };
        let fov = look::zoomed(fov, self.magnification());
        self.after_ticks(&fired, dt, fov)
    }

    fn own(&self) -> Option<(MoveState, MoveState, f64)> {
        let c = self.client();
        let cur = c.predicted()?;
        let prev = c.predicted_prev().unwrap_or(cur);
        Some((prev, cur, c.alpha()))
    }

    fn name_of(&self, id: u16) -> String {
        self.names.get(&id).cloned().unwrap_or_else(|| alloc::format!("#{}", id))
    }

    fn after_ticks(&mut self, fired: &[(u32, MoveState)], dt: f64, fov: f64) -> Frame {
        let mover = Mover::default();
        let own_id = self.client().own_id();
        let (map, shown) = (self.map(), self.shown_map());
        let room = self.follow().room;
        let teams = room.is_some_and(|r| r.mode == MODE_TEAM);
        // (the others are not drawn until their interpolated time reached the round's start: before it they stood on
        // the round before, maybe on another map)
        let before = match (room.filter(|r| r.phase != PHASE_SETUP), self.client().render_time()) {
            (Some(r), Some((rt, frac))) => (tick_diff(rt, r.began) as f64 + frac) < 0.0,
            _ => false,
        };
        // the others, interpolated, and the names
        let mut rem = core::mem::take(&mut self.rem);
        self.client().remotes(&mut rem);
        let mut figures = Vec::new();
        let mut sides = Vec::new();
        for r in &rem {
            if r.a.kind == KIND_TAG {
                let id = r.a.fields[0] as u16;
                if !self.names.contains_key(&id) {
                    self.names.insert(id, fields_name(&r.a.fields[1..]));
                }
                continue;
            }
            if r.a.kind != KIND_FIG {
                continue;
            }
            let f = |i: usize| lerp_field(r.a.fields[i], r.b.fields[i], r.t);
            let near = if r.t < 0.5 { &r.a } else { &r.b };
            // (a figure placed anew is not drawn on the way between: it pops)
            let jump = (0..3).map(|i| (r.b.fields[i] - r.a.fields[i]) as f64 / POS_STEPS).map(|d| d * d).sum::<f64>() > 9.0;
            let feet = if jump { Vec3::new(near.fields[0] as f64, near.fields[1] as f64, near.fields[2] as f64) * (1.0 / POS_STEPS) } else { Vec3::new(f(0) / POS_STEPS, f(1) / POS_STEPS, f(2) / POS_STEPS) };
            let side = if teams { info_team(near.fields[F_INFO]) } else { TEAM_NONE };
            let flags = near.fields[6] as u32;
            let yaw = angle_f(0) + lerp_angle_field(r.a.fields[F_YAW], r.b.fields[F_YAW], r.t) * core::f64::consts::TAU / 65536.0;
            let pitch = pitch_f(lerp_field(r.a.fields[F_PITCH], r.b.fields[F_PITCH], r.t) as i16);
            let vel = Vec3::new(f(3) / POS_STEPS, 0.0, f(5) / POS_STEPS);
            let (ph, _) = self.phases.entry(r.id).or_insert((0.0, feet));
            let speed = vel.length();
            *ph += speed * dt * 2.2;
            let state = Mover::from_fields(&near.fields);
            let guns = Guns::of(&state);
            let pose = Pose { feet, yaw, pitch, crouched: flags & F_CROUCH != 0, grounded: flags & F_GROUND != 0, phase: *ph, swing: (speed / 6.0).min(1.0), weapon: guns.held };
            self.ears.other(r.id, &state, feet, pose.phase);
            // shots: the counter went up
            let shots = guns.shots;
            let last = *self.shots.entry(r.id).or_insert(shots);
            if shots != last && flags & F_DEAD == 0 {
                let muzzle = look::model_point(Group::Arms, &pose, self.guns[guns.held as usize & 3].muzzle);
                let (dir, _, _) = game::camera::basis(yaw, pitch);
                self.fx.push(Fx::Muzzle { at: muzzle, dir, weapon: guns.held });
                self.ears.at(Cue::Shot(guns.held), muzzle);
                let eye = feet + Vec3::new(0.0, mover.height(pose.crouched) - EYE_BELOW_TOP, 0.0);
                self.shot_fx(Some(muzzle), eye, yaw, pitch, guns.held, shots);
            }
            self.shots.insert(r.id, shots);
            // deaths: the counter went up -> a puff where the figure is seen (the feed's line is the event's)
            let deaths = near.fields[F_DEATHS];
            let last = *self.deaths.entry(r.id).or_insert(deaths);
            if deaths > last {
                self.ears.at(Cue::Death, feet + Vec3::new(0.0, 1.0, 0.0));
                let color = if side != TEAM_NONE { TEAM_JACKETS[side as usize - 1] } else { PALETTE[r.id as usize % PALETTE.len()] };
                self.fx.push(Fx::Poof { at: feet + Vec3::new(0.0, 0.9, 0.0), color });
            }
            self.deaths.insert(r.id, deaths);
            // a hit: the health went down
            let health = near.fields[F_HEALTH];
            if self.healths.get(&r.id).is_some_and(|h| health < *h) && health > 0 {
                self.fx.push(Fx::Hit { at: feet + Vec3::new(0.0, if pose.crouched { 0.7 } else { 1.1 }, 0.0) });
            }
            self.healths.insert(r.id, health);
            if flags & F_DEAD == 0 && !before {
                figures.push((r.id, pose));
                if teams {
                    sides.push((r.id, side));
                }
            }
        }
        self.ears.keep(|id| rem.iter().any(|r| r.id == id));
        // the shells: the others' at the render time, the own ones from the predicted shots on
        let alpha = self.client().alpha();
        self.counts[0] += fired.len() as u64;
        for (t, s) in fired.iter().filter(|(_, s)| s.held() == W_LAUNCHER) {
            self.shells.shot(&map.world, Shell::launch(own_id, *t, mover.eye(s), angle_q(self.yaw), pitch_q(self.pitch)));
        }
        let mut shells = Vec::new();
        let now = self.last_tick.map(|t| (t.wrapping_sub(1), alpha));
        let before = self.fx.len();
        self.shells.frame(&rem, own_id, self.client().render_time(), now, &mut shells, &mut self.fx);
        for fx in &self.fx[before..] {
            if let Fx::Burst { at } = fx {
                self.ears.at(Cue::Explosion, *at);
            }
        }
        for s in shells.iter_mut().filter(|s| !s.own && s.muzzle > 0.0) {
            // (another's comes from its weapon)
            if let Some((_, p)) = figures.iter().find(|f| f.0 == s.owner) {
                let eye = p.feet + Vec3::new(0.0, mover.height(p.crouched) - EYE_BELOW_TOP, 0.0);
                s.pos = s.pos + (look::model_point(Group::Arms, p, self.guns[W_LAUNCHER as usize].muzzle) - eye) * s.muzzle;
            }
        }
        self.rem = rem;
        // the room's events: the kill feed, the hit marker, players coming and going
        while let Some(e) = self.client_mut().take_event() {
            match GameEvent::decode(e.channel, &e.data) {
                Some(GameEvent::Kill { killer, victim, weapon, head }) => {
                    self.push_feed(killer, victim, weapon, head, own_id);
                    if victim == own_id {
                        self.hud.killer = if killer == victim { String::new() } else { self.name_of(killer) };
                    }
                }
                Some(GameEvent::Hit { head, kill, .. }) => {
                    self.counts[1] += 1;
                    self.counts[2] += kill as u64;
                    self.hud.hit = 0.25;
                    self.hud.hit_head = head;
                    self.hud.hit_kill = kill;
                    self.ears.own(if kill { Cue::Kill } else if head { Cue::HeadHit } else { Cue::Hit });
                }
                Some(GameEvent::Joined { id, name }) => {
                    self.push_note(alloc::format!("{} ist dabei", name));
                    self.names.insert(id, name);
                }
                Some(GameEvent::Left { name, .. }) => self.push_note(alloc::format!("{} hat den Raum verlassen", name)),
                None => {}
            }
        }
        // the own figure: between the last two ticks, with the decaying rest of a correction
        let newest = self.client().newest().and_then(|s| s.get(own_id)).map(|e| e.state);
        let (prev, cur, alpha) = self.own().unwrap_or_default();
        let a = prev.feet();
        let b = cur.feet();
        let feet = a + (b - a) * alpha + self.client().smoothing();
        let eye_h = mover.height(cur.crouched()) - EYE_BELOW_TOP;
        let prev_h = mover.height(prev.crouched()) - EYE_BELOW_TOP;
        let eye = feet + Vec3::new(0.0, prev_h + (eye_h - prev_h) * alpha, 0.0);
        let round = room.map_or(0, |r| r.round);
        if let Some(st) = newest {
            let f = &st.fields;
            self.hud.team = info_team(f[F_INFO]);
            self.hud.kills = f[F_KILLS];
            self.hud.health = health_points(f[F_HEALTH]);
            if f[F_HEALTH] < self.last_health && f[F_HEALTH] > 0 {
                // (10 points and more the whole frame and the whole sound, a bot's tenth of a hit a faint one)
                let part = ((self.last_health - f[F_HEALTH]) as f64 / (10 * HEALTH_UNIT) as f64).clamp(0.3, 1.0);
                self.hud.hurt = self.hud.hurt.max(0.35 * part);
                self.ears.own_at(Cue::Hurt, part as f32);
            }
            let deaths = f[F_DEATHS];
            self.last_health = f[F_HEALTH];
            self.hud.protected = f[F_INFO] & INFO_PROTECTED != 0;
            // came back: look the way the spawn point looks (once per life)
            if f[F_HEALTH] == HEALTH && cur.flags & F_DEAD == 0 && self.spawned != Some((round, deaths)) {
                self.spawned = Some((round, deaths));
                self.yaw = info_spawn_yaw(f[F_INFO]);
                self.pitch = 0.0;
            }
        }
        let guns = cur.guns();
        self.hud.weapon = guns.held;
        self.hud.rounds = guns.rounds;
        self.hud.reloading = guns.reload() > 0;
        self.hud.dead = cur.dead();
        // the own shots: muzzle flash in front of the camera, a tracer from the muzzle there (the scene knows where the
        // screen shows it) and an impact; the hit is the server's, along the view from the eye
        if let Some((_, s)) = fired.last().filter(|_| !cur.dead()) {
            let g = s.guns();
            self.vm.kick = 1.0;
            self.fx.push(Fx::MuzzleOwn { weapon: g.held });
            self.shot_fx(None, eye, self.yaw, self.pitch, g.held, g.shots);
        }
        // the viewmodel
        let speed = Vec3::new(cur.vel[0] as f64, 0.0, cur.vel[2] as f64).length() / POS_STEPS;
        self.own_phase += speed * dt * 1.6;
        self.vm.bob = self.own_phase;
        self.vm.bob_amount = if cur.grounded() { (speed / 9.0).min(1.0) } else { 0.2 };
        self.vm.kick = (self.vm.kick - dt * KICK_DECAY[self.vm_gun as usize & 3]).max(0.0);
        let want = if guns.reload() > 0 { 1.0 } else { 0.0 };
        self.vm.reload += (want - self.vm.reload) * (dt * 10.0).min(1.0);
        // a switch: the old weapon goes down in its first half, the new one comes up in its second
        let left = guns.drawing() as f64 / SWITCH_TICKS as f64;
        let down = if left > 0.5 && self.vm_gun != guns.held {
            (1.0 - left) * 2.0
        } else {
            if self.vm_gun != guns.held {
                self.vm_gun = guns.held;
                self.vm.kick = 0.0;
            }
            (left * 2.0).min(1.0)
        };
        self.vm.draw += (down - self.vm.draw).clamp(-dt * 8.0, dt * 8.0);
        // timers
        self.hud.hit = (self.hud.hit - dt).max(0.0);
        self.hud.hurt = (self.hud.hurt - dt).max(0.0);
        while self.feed.front().is_some_and(|l| self.time - l.at > 6.0) {
            self.feed.pop_front();
        }
        self.hud.feed = self.feed.iter().cloned().collect();
        self.hud.room = self.room().map(|r| String::from(r.as_str())).unwrap_or_default();
        self.hud.phase = Some(self.client().phase());
        self.round_hud(room, own_id);
        // the names over the figures in sight (Team)
        self.hud.tags.clear();
        if teams {
            for (id, p) in &figures {
                let head = p.feet + Vec3::new(0.0, if p.crouched { 1.55 } else { 2.15 }, 0.0);
                let side = sides.iter().find(|x| x.0 == *id).map_or(TEAM_NONE, |x| x.1);
                if (head - eye).length() < 60.0 && shown.clear(eye, head) {
                    self.hud.tags.push(Tag { at: head, name: self.name_of(*id), team: side });
                }
            }
        }
        // (zoomed in, the weapon would only be in the way)
        let show_vm = !cur.dead() && self.client().predictor().known() && self.zoom < 0.5;
        let own_side = if teams { self.hud.team } else { TEAM_NONE };
        Frame { eye, yaw: self.yaw, pitch: self.pitch, fov, figures, shells, vm: self.vm, gun: self.vm_gun, show_vm, time: self.time, sides, own_side }
    }

    /// the HUD's round: the time left of the phase (at the tick the client predicts: its own figure stands still when it
    /// reaches 0), the kills, the winner
    fn round_hud(&mut self, room: Option<Room>, own_id: u16) {
        self.hud.round = room;
        let Some(r) = room else { return };
        let now = self.client().tick();
        let end = if r.phase == PHASE_PLAY { r.until } else { r.start_at };
        self.hud.secs = (tick_diff(end, now).max(0) as f64 / RATE as f64).max(0.0);
        self.hud.best = self.client().newest().map_or(0, |s| s.ents.iter().filter(|e| e.state.kind == KIND_FIG).map(|e| e.state.fields[F_KILLS]).max().unwrap_or(0));
        let (name, won) = match (r.mode, r.winner) {
            (_, 0) => (String::new(), false),
            (MODE_TEAM, w) => (String::new(), w as u8 == self.hud.team),
            (_, w) => (self.name_of(w), w == own_id),
        };
        self.hud.winner = name;
        self.hud.won = won;
    }

    /// what a shot of `weapon` from `eye` along a view shows: for each ray a tracer from `from` (None: the own muzzle in
    /// front of the camera) to where it meets the map, and the impact there (a shell shows itself)
    fn shot_fx(&mut self, from: Option<Vec3>, eye: Vec3, yaw: f64, pitch: f64, weapon: u8, shots: u8) {
        let rays = match weapon {
            W_LAUNCHER => 0,
            W_SCATTER => PELLETS,
            _ => 1,
        };
        for k in 0..rays {
            let dir = if weapon == W_SCATTER { pellet_dir(yaw, pitch, shots, k) } else { game::camera::basis(yaw, pitch).0 };
            let (to, impact) = match self.follow().shown().world.ray_cast(eye, dir, RANGE, &Filter::ALL) {
                Some((_, hit)) => (eye + dir * hit.t, Some(hit.normal)),
                None => (eye + dir * RANGE, None),
            };
            self.fx.push(match from {
                Some(from) => Fx::Tracer { from, to, weapon },
                None => Fx::TracerOwn { to, weapon },
            });
            if let Some(normal) = impact {
                self.fx.push(Fx::Impact { at: to, normal });
                // (pellets that land close to each other are one sound: sound.rs)
                self.ears.at(Cue::Impact, to);
            }
        }
    }

    fn push_feed(&mut self, killer: u16, victim: u16, weapon: u8, head: bool, own: u16) {
        let line = FeedLine { at: self.time, killer: if killer == victim { String::new() } else { self.name_of(killer) }, victim: self.name_of(victim), weapon, head, mine: killer == own || victim == own, note: String::new() };
        self.push_line(line);
    }

    fn push_note(&mut self, note: String) {
        self.push_line(FeedLine { at: self.time, killer: String::new(), victim: String::new(), weapon: W_NONE, head: false, mine: false, note });
    }

    fn push_line(&mut self, line: FeedLine) {
        self.feed.push_back(line);
        while self.feed.len() > 5 {
            self.feed.pop_front();
        }
    }

    /// the scoreboard: every figure of the newest snapshot, most kills first
    pub fn scores(&self) -> Vec<Score> {
        let own = self.client().own_id();
        let mut v = Vec::new();
        if let Some(s) = self.client().newest() {
            for e in &s.ents {
                if e.state.kind != KIND_FIG {
                    continue;
                }
                let f = &e.state.fields;
                v.push(Score { id: e.id, name: self.name_of(e.id), kills: f[F_KILLS], deaths: f[F_DEATHS], me: e.id == own, team: info_team(f[F_INFO]) });
            }
        }
        v.sort_by(|a, b| b.kills.cmp(&a.kills).then(a.deaths.cmp(&b.deaths)).then(a.id.cmp(&b.id)));
        v
    }
}
