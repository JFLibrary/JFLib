// rules -- the numbers of game 1 in one place: the tick, the buttons of NetInput, the four weapons (GUNS and the
// numbers around it), health and respawn, the replicated entities (their kinds and fields), the events (kill feed, hit
// marker, players coming and going: game::net's reliable events), the netchan protocol id, the bots' names.
// The feel of the movement is physics::CharacterParams (movement.rs); everything here is a start value the
// user tunes by hand (docs/GAME1.md lists them).
//
// Damage is whole points; a figure's health counts tenths of a point (HEALTH_UNIT), so that a tenth of any damage
// (BOT_ON_PLAYER_TENTHS: what a bot does to a player) is exact.

use alloc::string::String;
use alloc::vec::Vec;

use game::net::snapshot::Schema;

/// the working name of the game in the UI (the user picks the real one later: GAME_NAME is the one place)
pub const GAME_NAME: &str = "Spiel 1";
/// netchan's protocol id of game 1 ("G1", version 2 since the events of G7e part 2, 3 since the four weapons): a client
/// of another game or version is refused
pub const PROTOCOL: u32 = 0x4731_0003;
/// the WebSocket path of the server (and of the browser's client: the page's own server)
pub const WS_PATH: &str = "/game1";
/// the server's port unless set (UDP and the WebSocket's TCP)
pub const DEFAULT_PORT: u16 = 27_960;

/// ticks a second (the server's and the clients' simulation)
pub const RATE: u32 = 60;
/// the lag compensation's limit in ticks: 300 ms at 60 Hz (ServerOptions::max_rewind_ms, the user's decision of 2026-11-19)
pub const MAX_REWIND: u32 = 18;
/// figures in a room at most (players and bots)
pub const MAX_FIGURES: usize = 16;

/// a button of NetInput: jump (held: again on every landing, the controller's rule)
pub const BTN_JUMP: u16 = 1;
/// a button: walk (the quiet gait; running is the default)
pub const BTN_WALK: u16 = 2;
/// a button: fire (held: as fast as the weapon allows)
pub const BTN_FIRE: u16 = 4;
/// a button: reload (a press)
pub const BTN_RELOAD: u16 = 8;
/// a button: crouch (held)
pub const BTN_CROUCH: u16 = 16;

/// where the weapon wanted sits in the buttons: 3 bits, 0 as it is, 1 ..= 4 the weapon 0 ..= 3 (a level, not a press: a
/// lost input cannot lose a switch)
pub const BTN_WEAPON_SHIFT: u16 = 5;
/// those three bits
pub const BTN_WEAPON: u16 = 7 << BTN_WEAPON_SHIFT;

/// the buttons that ask for weapon w
pub const fn want_weapon(w: u8) -> u16 {
    ((w as u16 + 1) & 7) << BTN_WEAPON_SHIFT
}

/// the weapon the buttons ask for (None: as it is)
pub const fn wanted(buttons: u16) -> Option<u8> {
    let k = (buttons & BTN_WEAPON) >> BTN_WEAPON_SHIFT;
    if k >= 1 && k <= WEAPONS as u16 { Some(k as u8 - 1) } else { None }
}

/// the weapons every figure has from the start
pub const WEAPONS: usize = 4;
/// the Funkenwerfer: the quick hitscan weapon of part 1, for every distance
pub const W_SPARK: u8 = 0;
/// the Streuer: PELLETS at once in a cone, near
pub const W_SCATTER: u8 = 1;
/// the Werfer: flying shells that burst (shell.rs)
pub const W_LAUNCHER: u8 = 2;
/// the Praezisionsgewehr: one strong hitscan shot at a time, far, with a zoom
pub const W_RIFLE: u8 = 3;
/// no weapon: the figure fell out of the map (GameEvent::Kill)
pub const W_NONE: u8 = 7;

/// a weapon's numbers (guns.rs packs them: magazine at most 31, fire_ticks 127, reload_ticks 255)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gun {
    pub name: &'static str,
    /// rounds in the magazine (the reserve has no end)
    pub magazine: u32,
    /// ticks from one shot to the next
    pub fire_ticks: u32,
    /// ticks a reload takes
    pub reload_ticks: u32,
    /// a hit's points on the body (the Streuer: of each pellet; the Werfer: of a shell that meets a figure)
    pub damage: i32,
    /// a hit's points on the head (the capsule's upper half sphere; the same as damage: no head shots)
    pub head: i32,
}

/// the four weapons by id
pub const GUNS: [Gun; WEAPONS] = [
    // 8.6 shots a second, a reload of 1.4 s
    Gun { name: "Funkenwerfer", magazine: 20, fire_ticks: 7, reload_ticks: 84, damage: 18, head: 36 },
    // a shot in 0.9 s, 1.8 s
    Gun { name: "Streuer", magazine: 6, fire_ticks: 54, reload_ticks: 108, damage: 9, head: 9 },
    // a shot in 0.8 s, 2 s
    Gun { name: "Werfer", magazine: 4, fire_ticks: 48, reload_ticks: 120, damage: 70, head: 70 },
    // a shot in 1.25 s, 1.8 s
    Gun { name: "Präzisionsgewehr", magazine: 5, fire_ticks: 75, reload_ticks: 108, damage: 70, head: 140 },
];

/// the weapon of an id (an unknown one: the Funkenwerfer)
pub fn gun_of(w: u8) -> &'static Gun {
    GUNS.get(w as usize).unwrap_or(&GUNS[W_SPARK as usize])
}

/// ticks from asking for another weapon until it can shoot: 0.4 s (the weapon put away keeps its own cooldown, a reload
/// is given up)
pub const SWITCH_TICKS: u32 = 24;
/// how far a hitscan shot reaches (m)
pub const RANGE: f64 = 150.0;
/// the Streuer's pellets a shot, and the cone they lie in: the half angle's tangent (5 degrees to each side)
pub const PELLETS: usize = 8;
pub const PELLET_TAN: f64 = 0.087_488_663_525_924;
/// a shell: its speed (m/s, straight), its radius (m), the ticks it flies at most (4 s: 100 m) and the ticks a burst
/// one stays in the snapshots (0.3 s: every client hears of it without an event)
pub const SHELL_SPEED: f64 = 25.0;
pub const SHELL_RADIUS: f64 = 0.1;
pub const SHELL_LIFE: u32 = 240;
pub const SHELL_SHOW: u32 = 18;
/// a burst: points next to it, falling to 0 at this distance from a figure's capsule (m), not through the map; the
/// figure the shell met takes the weapon's damage instead
pub const SPLASH_DAMAGE: i32 = 60;
pub const SPLASH_RADIUS: f64 = 3.0;
/// tenths of it on the one who shot
pub const SELF_SPLASH_TENTHS: i32 = 5;
/// the Praezisionsgewehr's zoom: how much larger the picture gets (only the client's)
pub const ZOOM: f64 = 3.0;

/// health counts in tenths of a point
pub const HEALTH_UNIT: i32 = 10;
/// a figure's health (100 points)
pub const HEALTH: i32 = 100 * HEALTH_UNIT;
/// what a bot's hit on a player does, in tenths of the damage (10: all of it).  The user's decision of 2026-12-03: one
/// tenth.  Bots among themselves and the players' hits do all of it
pub const BOT_ON_PLAYER_TENTHS: i32 = 1;

/// `points` of damage in health's unit: from a bot or not, to a bot or not, to itself (a burst only)
pub fn damage(points: i32, from_bot: bool, to_bot: bool, own: bool) -> i32 {
    points * if own { SELF_SPLASH_TENTHS } else if from_bot && !to_bot { BOT_ON_PLAYER_TENTHS } else { HEALTH_UNIT }
}

/// a health as the HUD shows it: whole points, rounded up (a figure that stands never shows 0)
pub fn health_points(h: i32) -> i32 {
    (h + HEALTH_UNIT - 1) / HEALTH_UNIT
}

/// ticks a dead figure waits before it comes back: 2 s
pub const RESPAWN_TICKS: u32 = 120;
/// ticks a figure that came back cannot be hurt (until it shoots): 1.5 s
pub const PROTECT_TICKS: u32 = 90;
/// below this height a figure has fallen out of the map (m)
pub const KILL_Y: f64 = -20.0;
/// the eye below the top of the capsule (m)
pub const EYE_BELOW_TOP: f64 = 0.15;

/// the kind of a figure
pub const KIND_FIG: u8 = 1;
/// the kind of a name tag: a figure's name, which never changes while it plays (16 fields, 60 bytes of UTF-8)
pub const KIND_TAG: u8 = 2;
/// the kind of a shell (shell.rs): nothing of it changes while it flies, the clients compute where it is
pub const KIND_SHELL: u8 = 3;
/// a figure's fields: the movement's 9 (movement::MoveState), then F_YAW ..= F_INFO (15 of snapshot::MAX_FIELDS 16)
pub const FIG_FIELDS: usize = 15;
/// a tag's fields: the figure's id, then 15 x 4 bytes of the name
pub const TAG_FIELDS: usize = 16;
/// a shell's fields (shell::Shell)
pub const SHELL_FIELDS: usize = 8;
/// the field of a figure: the view's yaw (quant::angle_q)
pub const F_YAW: usize = 9;
/// the view's pitch (quant::pitch_q)
pub const F_PITCH: usize = 10;
/// health 0 ..= HEALTH (in tenths of a point)
pub const F_HEALTH: usize = 11;
/// figures it ended
pub const F_KILLS: usize = 12;
/// how often it was ended
pub const F_DEATHS: usize = 13;
/// bit 17: it cannot be hurt now (just came back), bits 18-23: the spawn point's direction (hits, kills and who
/// ended whom are events since G7e part 2: EV_KILL, EV_HIT)
pub const F_INFO: usize = 14;
/// a tag's net id: TAG_BASE + the figure's id (figures have 1 ..= 255)
pub const TAG_BASE: u16 = 512;
/// a shell's net id: SHELL_BASE and up, the lowest free one
pub const SHELL_BASE: u16 = 1024;

/// the info field: it cannot be hurt now
pub const INFO_PROTECTED: i32 = 1 << 17;
/// bits 18-23 of the info field: the yaw of the spawn point it came back at, in 64ths of a turn (the client turns
/// its camera that way once per life)
pub const INFO_SPAWN_SHIFT: u32 = 18;

/// the spawn point's yaw of an info field (radians)
pub fn info_spawn_yaw(info: i32) -> f64 {
    let k = (info >> INFO_SPAWN_SHIFT) & 63;
    let a = k as f64 * (core::f64::consts::TAU / 64.0);
    game::camera::wrap_angle(a)
}

/// a yaw (radians) as the 6 bits of the info field
pub fn spawn_dir(yaw: f64) -> i32 {
    let t = yaw / core::f64::consts::TAU * 64.0;
    let k = game::net::quant::round_i64(t);
    (k.rem_euclid(64)) as i32
}

/// the replicated entities of game 1
pub fn schema() -> Schema {
    Schema::new().with(KIND_FIG, FIG_FIELDS).with(KIND_TAG, TAG_FIELDS).with(KIND_SHELL, SHELL_FIELDS)
}

/// the channel of an event: a figure was ended (to everybody in the room)
pub const EV_KILL: u8 = 1;
/// the channel of an event: your shot hit (to the shooter: the hit marker)
pub const EV_HIT: u8 = 2;
/// the channel of an event: a player came or went (to everybody)
pub const EV_ROOM: u8 = 3;

/// game 1's events (game::net::event: each delivered once, in order)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameEvent {
    /// `killer` ended `victim` with `weapon` (killer == victim: its own burst, or with W_NONE: it fell out of the map)
    Kill { killer: u16, victim: u16, weapon: u8, head: bool },
    /// the receiver's shot hit `victim` (on the head; and ended it)
    Hit { victim: u16, head: bool, kill: bool },
    /// a figure came into the room
    Joined { id: u16, name: String },
    /// a figure left the room (or its connection ended)
    Left { id: u16, name: String },
}

impl GameEvent {
    /// the channel and the bytes
    pub fn encode(&self) -> (u8, Vec<u8>) {
        match self {
            GameEvent::Kill { killer, victim, weapon, head } => (EV_KILL, alloc::vec![*killer as u8, *victim as u8, *head as u8 | (*weapon & 7) << 1]),
            GameEvent::Hit { victim, head, kill } => (EV_HIT, alloc::vec![*victim as u8, *head as u8 | (*kill as u8) << 1]),
            GameEvent::Joined { id, name } | GameEvent::Left { id, name } => {
                let mut v = alloc::vec![matches!(self, GameEvent::Left { .. }) as u8, *id as u8];
                let mut cut = name.len().min(60);
                while !name.is_char_boundary(cut) {
                    cut -= 1;
                }
                v.extend_from_slice(&name.as_bytes()[..cut]);
                (EV_ROOM, v)
            }
        }
    }

    /// from a channel and bytes (None: not one of game 1's)
    pub fn decode(channel: u8, d: &[u8]) -> Option<GameEvent> {
        match (channel, d) {
            (EV_KILL, [k, v, f]) if *f < 16 => Some(GameEvent::Kill { killer: *k as u16, victim: *v as u16, weapon: *f >> 1, head: *f & 1 != 0 }),
            (EV_HIT, [v, f]) => Some(GameEvent::Hit { victim: *v as u16, head: f & 1 != 0, kill: f & 2 != 0 }),
            (EV_ROOM, [kind, id, name @ ..]) if *kind <= 1 => {
                let name = String::from_utf8_lossy(name).into_owned();
                Some(if *kind == 0 { GameEvent::Joined { id: *id as u16, name } } else { GameEvent::Left { id: *id as u16, name } })
            }
            _ => None,
        }
    }
}

/// the bots' names: made up, nobody's
pub const BOT_NAMES: [&str; 16] = [
    "Kiesel", "Pfeffer", "Brummer", "Zwirbel", "Knopf", "Wusel", "Socke", "Krümel", "Fussel", "Rübe", "Quirl", "Schnuppe", "Tapsi", "Hummel", "Flitz", "Murmel",
];

/// a name as the 15 fields of a tag (UTF-8, cut at a character's edge to 60 bytes)
pub fn name_fields(name: &str, out: &mut [i32]) {
    let mut cut = name.len().min(60);
    while !name.is_char_boundary(cut) {
        cut -= 1;
    }
    let b = &name.as_bytes()[..cut];
    for (k, o) in out.iter_mut().enumerate().take(15) {
        let mut w = [0u8; 4];
        for (j, x) in w.iter_mut().enumerate() {
            *x = b.get(k * 4 + j).copied().unwrap_or(0);
        }
        *o = i32::from_le_bytes(w);
    }
}

/// the name of a tag's 15 fields (what is not UTF-8 is left out)
pub fn fields_name(f: &[i32]) -> alloc::string::String {
    let mut b = alloc::vec::Vec::with_capacity(60);
    for v in f.iter().take(15) {
        b.extend_from_slice(&v.to_le_bytes());
    }
    while b.last() == Some(&0) {
        b.pop();
    }
    alloc::string::String::from_utf8_lossy(&b).into_owned()
}
