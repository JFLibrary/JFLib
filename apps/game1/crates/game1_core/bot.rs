// bot -- a player of game 1 that the program plays (the server fills rooms with them; the tests' clients are played by
// them too): it goes its ways over the map (nav.rs), notices a figure it can see within its field of view, reacts after
// a delay, turns towards it with an aiming error that shrinks over a few tenths of a second, strafes and shoots while it
// can see it.  It reads the true state of the room (the server's) but only what a line of sight through the map allows;
// all its randomness comes from its seed, so a match with bots is the same on every target
//
//   Skill        how good a bot is, by the difficulty (Skill::of, rules::DIFF_*): reaction (ticks), aiming error at
//                first (radians) and how fast it shrinks, turn rate, the angle within which it fires, how far it sees,
//                which weapons it likes, how often it goes up to high ground and how long it holds it, whether it goes
//                after an enemy it lost from sight, whether it takes cover (hurt, or to reload)
//   SUITS        from which to which distance a bot uses each weapon, KEEP the distance it seeks with it
//   Brain::think the input of one tick (NetInput, as a client would send it; view 0: no lag to compensate) from its
//                state and health
//
// Weapons: for every opponent it likes one of the four (Skill::likes; none at Schwer), and takes that while the distance
// suits it and it has rounds, else what is best at that distance (near the Streuer, far the Praezisionsgewehr); an empty
// magazine means another weapon.  With the Streuer it comes closer, with the Praezisionsgewehr it keeps away.  With the
// Werfer it aims at where the figure's legs will be when the shell gets there, and it does not shoot while the map is
// nearer along its view than a burst reaches (from its eye now and after the tick's step).  In quiet moments it fills
// its magazines and goes back to the Funkenwerfer.
//
// Ways (the map's nav: way points and links of a kind, walk, stairs, ramp, drop): it has a destination and goes there
// by the shortest way, asking Nav::next at every way point it reaches.  A new destination is a high place Skill::high
// times of 100 (a place at random, then one of its points), else any way point.  At a high place it stands Skill::hold
// ticks and up to as long again and looks at way points it can see.  Half a second after it lost an enemy from sight it
// takes the nearest way point in sight anew (a fight leaves it anywhere), and its destination is the way point nearest
// to where it saw the enemy last (Skill::chase; not when the enemy died).  In a fight with an enemy 5 m away or more
// (Skill::cover), hurt below COVER_HEALTH (once a life) or reloading, it goes to the nearest way point (by way, at most
// COVER_WAY) from which the enemy cannot be seen, still aiming, and waits there: COVER_TICKS, a reload until it is over.
// Stuck (it barely moved for 0.75 s while it wanted to):
// it jumps and takes the nearest way point in sight anew; stuck again at once, a neighbour of its next point at random.
// On a map without way points it walks towards the middle.  Mittel fights bit for bit as the bots before the ways
// (t_match: the duel on a map without way points).

use alloc::vec::Vec;

use physics::math::{atan2, sqrt};
use physics::Vec3;

use game::net::input::NetInput;
use game::net::quant::{angle_q, axis_q, pitch_q};

use crate::guns::Guns;
use crate::map::Map;
use crate::movement::{MoveState, Mover};
use crate::nav::{axes, Nav};
use crate::rules::{want_weapon, BTN_FIRE, BTN_JUMP, BTN_RELOAD, DIFF_EASY, DIFF_HARD, DIFF_MEDIUM, GUNS, HEALTH, SHELL_SPEED, SPLASH_RADIUS, WEAPONS, W_LAUNCHER, W_RIFLE, W_SCATTER, W_SPARK};

/// the distances (m) at which a bot keeps each weapon: the Funkenwerfer, the Streuer, the Werfer (never so near that
/// its own burst reaches it), the Praezisionsgewehr
const SUITS: [(f64, f64); WEAPONS] = [(0.0, 34.0), (0.0, 13.0), (5.5, 26.0), (14.0, 200.0)];
/// the distances (m) it seeks in a fight with each: nearer it goes back, further away it comes closer
const KEEP: [(f64, f64); WEAPONS] = [(8.0, 18.0), (2.5, 5.0), (9.0, 18.0), (18.0, 40.0)];
/// the nearest the map may be along the view for a shot with the Werfer (m)
const CLEAR_AHEAD: f64 = SPLASH_RADIUS + 1.5;
/// no weapon liked (Skill::likes all 0): the best for the distance
const NO_LIKE: u8 = u8::MAX;
/// ticks after it lost an enemy from sight that it plans its way anew (and goes after the enemy)
const LOST_TICKS: u32 = 30;
/// the farthest a bot goes for cover (m, by way), the closest enemy it leaves for it (m), the longest it stays (ticks),
/// the health under which it goes there (of HEALTH: 40 points)
const COVER_WAY: f64 = 16.0;
const COVER_NEAR: f64 = 5.0;
const COVER_TICKS: u32 = 180;
const COVER_HEALTH: i32 = HEALTH * 2 / 5;
/// the eye over a way point (m): what it sees from there
const EYE_UP: f64 = 1.65;

/// how good a bot is (see the module header)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    /// ticks from seeing a figure to reacting, at least and the random part on top
    pub react: u32,
    pub react_spread: u32,
    /// the aiming error when it starts aiming (radians, yaw; pitch half of it), and the factor it shrinks by a tick
    pub error: f64,
    pub settle: f64,
    /// a small error on top every tick (radians)
    pub jitter: f64,
    /// the fastest turn (radians a second)
    pub turn: f64,
    /// it fires when its aim is this close to the target (radians)
    pub fire_cone: f64,
    /// how far it sees (m), and half its field of view for noticing (radians)
    pub sight: f64,
    pub fov: f64,
    /// how many of its opponents it likes each weapon for (all 0: none, the best for the distance)
    pub likes: [u64; WEAPONS],
    /// of 100 new destinations, how many are a high place
    pub high: u64,
    /// the ticks it holds a high place at least (and up to as long again)
    pub hold: u32,
    /// it goes where it lost an enemy from sight
    pub chase: bool,
    /// it takes cover: hurt, or to reload
    pub cover: bool,
}

impl Skill {
    /// the skill of a difficulty (rules::DIFF_*; another number: Mittel).  Mittel's reaction, aim, turn, cone, sight,
    /// field of view and weapons are those of the bots before the difficulty (part 1 and wave 2); everything else is a
    /// start value (docs/GAME1.md, "Bots")
    pub fn of(difficulty: u8) -> Skill {
        match difficulty {
            DIFF_EASY => Skill { react: 24, react_spread: 16, error: 0.16, settle: 0.96, jitter: 0.008, turn: 4.5, fire_cone: 0.035, sight: 45.0, fov: 1.0, likes: [12, 4, 2, 2], high: 15, hold: 60, chase: false, cover: false },
            DIFF_HARD => Skill { react: 9, react_spread: 6, error: 0.07, settle: 0.91, jitter: 0.003, turn: 10.0, fire_cone: 0.02, sight: 70.0, fov: 1.4, likes: [0; WEAPONS], high: 50, hold: 180, chase: true, cover: true },
            _ => Skill { react: 14, react_spread: 10, error: 0.10, settle: 0.94, jitter: 0.004, turn: 7.0, fire_cone: 0.025, sight: 60.0, fov: 1.2, likes: [7, 5, 4, 4], high: 35, hold: 120, chase: true, cover: false },
        }
    }
}

impl Default for Skill {
    /// Mittel
    fn default() -> Self {
        Skill::of(DIFF_MEDIUM)
    }
}

/// what a bot knows of another figure
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub id: u16,
    /// the centre of its hit volume
    pub centre: Vec3,
    /// its velocity (m/s)
    pub vel: Vec3,
    /// alive and not protected: worth shooting at
    pub hittable: bool,
}

/// a bot's mind (see the module header)
#[derive(Clone, Debug)]
pub struct Brain {
    skill: Skill,
    rng: u64,
    rate: f64,
    yaw: f64,
    pitch: f64,
    /// the way point it goes to next, the one it reached last, its destination
    goal: Option<usize>,
    from: Option<usize>,
    dest: Option<usize>,
    /// it holds a high place until this tick, looking along `look` (a new way at look_until)
    hold: Option<u32>,
    look: f64,
    look_until: u32,
    /// the way point it takes cover at, the tick it leaves it at the latest, whether it leaves when its reload is over;
    /// whether it was there hurt in this life
    cover: Option<(usize, u32, bool)>,
    hurt_cover: bool,
    anchor: Vec3,
    anchor_tick: u32,
    enemy: Option<u16>,
    last_seen: u32,
    /// where it saw its enemy last (the point it aimed at)
    seen_at: Vec3,
    react_at: u32,
    err_yaw: f64,
    err_pitch: f64,
    strafe: i8,
    strafe_until: u32,
    jump: bool,
    reload_press: bool,
    /// the weapon it asks for, and the one it likes for this opponent (NO_LIKE: none)
    want: u8,
    likes: u8,
    /// how often it was stuck, how often in a row now, the most in a row
    stuck: u32,
    streak: u32,
    longest: u32,
}

fn wrap(a: f64) -> f64 {
    game::camera::wrap_angle(a)
}

/// is tick a at or after tick b (across the wrap of u32)
fn reached_tick(a: u32, b: u32) -> bool {
    (a.wrapping_sub(b) as i32) >= 0
}

/// the yaw that looks along (dx, dz) (yaw 0 looks along -Z, positive turns left)
pub fn yaw_to(dx: f64, dz: f64) -> f64 {
    atan2(-dx, -dz)
}

impl Brain {
    /// a bot with this seed and skill, facing `yaw`
    pub fn new(seed: u64, skill: Skill, yaw: f64, rate: u32) -> Brain {
        Brain {
            skill,
            rng: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            rate: rate as f64,
            yaw,
            pitch: 0.0,
            goal: None,
            from: None,
            dest: None,
            hold: None,
            look: yaw,
            look_until: 0,
            cover: None,
            hurt_cover: false,
            anchor: Vec3::ZERO,
            anchor_tick: 0,
            enemy: None,
            last_seen: 0,
            seen_at: Vec3::ZERO,
            react_at: 0,
            err_yaw: 0.0,
            err_pitch: 0.0,
            strafe: 0,
            strafe_until: 0,
            jump: false,
            reload_press: false,
            want: W_SPARK,
            likes: W_SPARK,
            stuck: 0,
            streak: 0,
            longest: 0,
        }
    }

    fn rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// uniform in [0, 1)
    fn unit(&mut self) -> f64 {
        (self.rand() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    /// uniform in [-1, 1)
    fn signed(&mut self) -> f64 {
        self.unit() * 2.0 - 1.0
    }

    /// the bot came back somewhere else: forget where it went and whom it saw
    pub fn respawned(&mut self, yaw: f64) {
        self.yaw = yaw;
        self.pitch = 0.0;
        self.goal = None;
        self.from = None;
        self.dest = None;
        self.hold = None;
        self.cover = None;
        self.hurt_cover = false;
        self.enemy = None;
        self.streak = 0;
    }

    /// how good it is
    pub fn skill(&self) -> Skill {
        self.skill
    }

    /// another difficulty from now on (the room's next round)
    pub fn set_skill(&mut self, s: Skill) {
        self.skill = s;
    }

    /// the yaw and pitch it looks along
    pub fn view(&self) -> (f64, f64) {
        (self.yaw, self.pitch)
    }

    /// the figure it fights now (None: nobody in sight for a second)
    pub fn enemy(&self) -> Option<u16> {
        self.enemy
    }

    /// the way point it reached last and the one it goes to next (indices of the map's nav.points)
    pub fn leg(&self) -> (Option<usize>, Option<usize>) {
        (self.from, self.goal)
    }

    /// its destination
    pub fn dest(&self) -> Option<usize> {
        self.dest
    }

    /// it holds a high place now
    pub fn holding(&self) -> bool {
        self.hold.is_some()
    }

    /// the way point it takes cover at
    pub fn cover(&self) -> Option<usize> {
        self.cover.map(|c| c.0)
    }

    /// how often it was stuck, and the most times in a row
    pub fn stuck(&self) -> (u32, u32) {
        (self.stuck, self.longest)
    }

    /// (tests) go to way point k from where it stands, by the shortest way
    pub fn go_to(&mut self, k: usize) {
        self.dest = Some(k);
        self.goal = None;
        self.hold = None;
        self.cover = None;
    }

    /// a way point near `at` that a figure standing there sees (its eye 1 m up; height counts three times), else the
    /// nearest at all
    fn nearest_point(map: &Map, at: Vec3) -> Option<usize> {
        let pts = &map.nav.points;
        let eye = at + Vec3::new(0.0, 1.0, 0.0);
        let far = |p: Vec3| {
            let d = p - at;
            d.x * d.x + d.z * d.z + 9.0 * d.y * d.y
        };
        let mut best: Option<(f64, usize)> = None;
        for (k, p) in pts.iter().enumerate() {
            let d = far(*p);
            if best.is_some_and(|b| b.0 <= d) {
                continue;
            }
            if map.clear(eye, *p + Vec3::new(0.0, 1.0, 0.0)) {
                best = Some((d, k));
            }
        }
        best.map(|b| b.1).or_else(|| (0..pts.len()).min_by(|&a, &b| far(pts[a]).total_cmp(&far(pts[b]))))
    }

    /// the way point nearest to `at` (height counts three times), seen or not
    fn nearest_any(nav: &Nav, at: Vec3) -> Option<usize> {
        let far = |p: Vec3| {
            let d = p - at;
            d.x * d.x + d.z * d.z + 9.0 * d.y * d.y
        };
        (0..nav.points.len()).min_by(|&a, &b| far(nav.points[a]).total_cmp(&far(nav.points[b])))
    }

    /// a new destination from way point `at` (see the module header)
    fn pick_dest(&mut self, nav: &Nav, at: usize) -> usize {
        let n = nav.points.len();
        if n < 2 {
            return at;
        }
        if !nav.places.is_empty() && self.rand() % 100 < self.skill.high {
            let p = &nav.places[(self.rand() % nav.places.len() as u64) as usize];
            let k = p.points[(self.rand() % p.points.len() as u64) as usize];
            if k != at {
                return k;
            }
        }
        let k = (self.rand() % (n as u64 - 1)) as usize;
        if k >= at { k + 1 } else { k }
    }

    /// a way point near `feet` (by way) from which `threat` cannot be seen (None: none within COVER_WAY)
    fn find_cover(map: &Map, feet: Vec3, threat: Vec3) -> Option<usize> {
        let nav = &map.nav;
        let a = Brain::nearest_point(map, feet)?;
        let (dist, _) = nav.costs(a);
        let mut order: Vec<usize> = (0..nav.points.len()).filter(|k| dist[*k] <= COVER_WAY).collect();
        order.sort_by(|x, y| dist[*x].total_cmp(&dist[*y]).then(x.cmp(y)));
        order.into_iter().find(|k| !map.clear(nav.points[*k] + Vec3::new(0.0, EYE_UP, 0.0), threat))
    }

    /// a way to look while it holds a high place: at a way point it can see from `eye`, 4 m away or more (six tries),
    /// else a turn at random
    fn pick_look(&mut self, map: &Map, eye: Vec3) -> f64 {
        let n = map.nav.points.len() as u64;
        for _ in 0..6 {
            let p = map.nav.points[(self.rand() % n) as usize];
            let d = p - eye;
            if d.x * d.x + d.z * d.z >= 16.0 && map.clear(eye, p + Vec3::new(0.0, EYE_UP, 0.0)) {
                return yaw_to(d.x, d.z);
            }
        }
        wrap(self.look + self.signed() * 1.5)
    }

    /// where to run this tick (None: stand: it holds a high place, or waits in cover) -- see the module header
    fn way(&mut self, map: &Map, feet: Vec3, tick: u32, reloading: bool) -> Option<Vec3> {
        let nav = &map.nav;
        if let Some((_, until, reload)) = self.cover {
            if (reload && !reloading) || reached_tick(tick, until) {
                self.cover = None;
            }
        }
        if let Some(until) = self.hold {
            if !reached_tick(tick, until) && self.cover.is_none() {
                return None;
            }
            self.hold = None;
        }
        let goal = match self.goal {
            Some(g) => g,
            None => {
                let g = Brain::nearest_point(map, feet).unwrap_or(0);
                self.goal = Some(g);
                g
            }
        };
        if !nav.reached(goal, feet) {
            return Some(nav.points[goal]);
        }
        self.from = Some(goal);
        if let Some((k, _, _)) = self.cover {
            if k == goal {
                return None;
            }
            let next = nav.next(goal, k).unwrap_or(k);
            self.goal = Some(next);
            return Some(nav.points[next]);
        }
        if self.dest == Some(goal) {
            self.dest = None;
            if nav.high(goal) {
                let h = self.skill.hold;
                self.hold = Some(tick.wrapping_add(h + (self.rand() % (h as u64 + 1)) as u32));
                self.look_until = tick;
                return None;
            }
        }
        let dest = match self.dest {
            Some(d) if d != goal => d,
            _ => {
                let d = self.pick_dest(nav, goal);
                self.dest = Some(d);
                d
            }
        };
        let next = match nav.next(goal, dest) {
            Some(k) => k,
            None => {
                // (no way there: the map's graph is not one; a neighbour, else it stays)
                self.dest = None;
                nav.links[goal].first().map_or(goal, |l| l.to)
            }
        };
        self.goal = Some(next);
        Some(nav.points[next])
    }

    /// the weapon for an opponent at `dist` metres (see the module header)
    fn choose(&self, g: &Guns, dist: f64) -> u8 {
        let has = |w: u8| (w as usize) < WEAPONS && g.rounds[w as usize] > 0 && !(w == g.held && g.reload() > 0);
        let suits = |w: u8| (w as usize) < WEAPONS && dist >= SUITS[w as usize].0 && dist <= SUITS[w as usize].1;
        if has(self.likes) && suits(self.likes) {
            return self.likes;
        }
        // (the one asked for, so that it does not change its mind at the edge of a distance)
        if has(self.want) && suits(self.want) {
            return self.want;
        }
        let order = if dist < 7.0 {
            [W_SCATTER, W_SPARK, W_RIFLE, W_LAUNCHER]
        } else if dist > 24.0 {
            [W_RIFLE, W_SPARK, W_LAUNCHER, W_SCATTER]
        } else {
            [W_SPARK, W_LAUNCHER, W_RIFLE, W_SCATTER]
        };
        // the Werfer too near only hurts itself: then rather the weapon in hand, reloading
        let near = |w: u8| w == W_LAUNCHER && dist < SUITS[w as usize].0;
        order.into_iter().find(|w| has(*w) && suits(*w)).or_else(|| order.into_iter().find(|w| has(*w) && !near(*w))).unwrap_or(g.held)
    }

    /// the weapon in a quiet moment, and whether to reload it: the first with less than half its rounds, the one in
    /// hand before the others, then the Funkenwerfer
    fn tidy(&self, g: &Guns) -> (u8, bool) {
        if g.busy > 0 {
            return (g.held, false);
        }
        let low = |w: u8| g.rounds[w as usize] * 2 < GUNS[w as usize].magazine;
        if low(g.held) {
            return (g.held, true);
        }
        ((0..WEAPONS as u8).find(|w| low(*w)).unwrap_or(W_SPARK), false)
    }

    /// the input of one tick (see the module header)
    pub fn think(&mut self, tick: u32, me: &MoveState, health: i32, mover: &Mover, map: &Map, others: &[Seen]) -> NetInput {
        let s = self.skill;
        let feet = me.feet();
        let eye = mover.eye(me);
        let guns = me.guns();
        if me.dead() {
            return NetInput { buttons: want_weapon(guns.held), yaw: angle_q(self.yaw), pitch: pitch_q(self.pitch), ..NetInput::default() };
        }
        // whom it sees: the nearest hittable figure in sight (and, for a new one, in its field of view)
        let mut target: Option<(u16, Vec3, f64, Vec3)> = None;
        for o in others {
            if !o.hittable {
                continue;
            }
            let aim = o.centre + Vec3::new(0.0, 0.25, 0.0);
            let d = aim - eye;
            let dist = d.length();
            if dist > s.sight || target.is_some_and(|t| t.2 <= dist) {
                continue;
            }
            let known = self.enemy == Some(o.id);
            if !known {
                let off = wrap(yaw_to(d.x, d.z) - self.yaw).abs();
                if off > s.fov {
                    continue;
                }
            }
            if map.clear(eye, aim) {
                target = Some((o.id, aim, dist, o.vel));
            }
        }
        let mut buttons = 0u16;
        let (mut want_yaw, mut want_pitch) = (self.yaw, 0.0);
        let mut fight = None;
        match target {
            Some((id, mut aim, dist, vel)) => {
                if self.enemy != Some(id) {
                    // a new one: react after a delay, aim off at first; the weapon it likes for it
                    self.enemy = Some(id);
                    let total: u64 = s.likes.iter().sum();
                    self.likes = NO_LIKE;
                    if total > 0 {
                        let mut r = self.rand() % total;
                        self.likes = W_SPARK;
                        for (w, n) in s.likes.iter().enumerate() {
                            if r < *n {
                                self.likes = w as u8;
                                break;
                            }
                            r -= n;
                        }
                    }
                    self.react_at = tick.wrapping_add(s.react + (self.rand() % (s.react_spread as u64 + 1)) as u32);
                    self.err_yaw = self.signed() * s.error;
                    self.err_pitch = self.signed() * s.error * 0.5;
                }
                self.last_seen = tick;
                self.seen_at = aim;
                self.want = self.choose(&guns, dist);
                if self.want == W_LAUNCHER {
                    // where its legs will be
                    aim = aim + Vec3::new(vel.x, 0.0, vel.z) * (dist / SHELL_SPEED) - Vec3::new(0.0, 0.8, 0.0);
                }
                let d = aim - eye;
                want_yaw = yaw_to(d.x, d.z);
                want_pitch = atan2(d.y, sqrt(d.x * d.x + d.z * d.z));
                fight = Some(dist);
            }
            None => {
                if self.enemy.is_some() && tick.wrapping_sub(self.last_seen) > 60 {
                    self.enemy = None;
                }
            }
        }
        let reacting = fight.is_some() && (tick.wrapping_sub(self.react_at) as i32) >= 0;
        let ways = !map.nav.points.is_empty();
        // lost from sight: its way anew from where the fight left it, after the enemy (unless it died or came back
        // somewhere else: protected)
        if ways && fight.is_none() && self.enemy.is_some() && tick.wrapping_sub(self.last_seen) == LOST_TICKS {
            self.goal = None;
            self.hold = None;
            let gone = others.iter().any(|o| Some(o.id) == self.enemy && !o.hittable);
            if s.chase && !gone {
                self.dest = Brain::nearest_any(&map.nav, self.seen_at - Vec3::new(0.0, 1.15, 0.0));
            }
        }
        // hurt or reloading in a fight: cover (Skill::cover)
        let reloading = guns.reload() > 0;
        let hurt = health < COVER_HEALTH && !self.hurt_cover;
        if ways && s.cover && reacting && self.cover.is_none() && (reloading || hurt) && fight.is_some_and(|d| d >= COVER_NEAR) {
            if let Some(k) = Brain::find_cover(map, feet, self.seen_at) {
                self.cover = Some((k, tick.wrapping_add(COVER_TICKS), !hurt));
                self.hurt_cover |= hurt;
                self.goal = None;
                self.hold = None;
            }
        }
        // where to go: its way (standing: it holds a high place or waits in cover)
        let mut standing = false;
        let go = if !ways {
            Vec3::new(-feet.x, 0.0, -feet.z)
        } else {
            match self.way(map, feet, tick, reloading) {
                Some(p) => Vec3::new(p.x - feet.x, 0.0, p.z - feet.z),
                None => {
                    standing = true;
                    Vec3::ZERO
                }
            }
        };
        // stuck: barely moved for 0.75 s while it wanted to go
        if tick.wrapping_sub(self.anchor_tick) >= (self.rate * 0.75) as u32 {
            let moved = (feet - self.anchor).length();
            if moved < 0.4 && fight.is_none() && !standing {
                self.jump = true;
                self.stuck += 1;
                self.streak += 1;
                self.longest = self.longest.max(self.streak);
                if let Some(g) = self.goal {
                    if self.streak >= 2 {
                        let n = &map.nav.links[g];
                        if !n.is_empty() {
                            let k = (self.rand() % n.len() as u64) as usize;
                            self.from = Some(g);
                            self.goal = Some(n[k].to);
                        }
                    } else {
                        self.goal = None;
                    }
                }
            } else {
                self.streak = 0;
            }
            self.anchor = feet;
            self.anchor_tick = tick;
        }
        if fight.is_none() {
            if standing && self.hold.is_some() {
                // holding a high place: it looks about
                if reached_tick(tick, self.look_until) {
                    self.look = self.pick_look(map, eye);
                    self.look_until = tick.wrapping_add((self.rate * (0.8 + 0.8 * self.unit())) as u32);
                }
                want_yaw = self.look;
            } else if standing {
                // in cover: where the enemy was
                let d = self.seen_at - eye;
                want_yaw = yaw_to(d.x, d.z);
            } else if go.length_sq() > 1e-6 {
                want_yaw = yaw_to(go.x, go.z);
            }
            want_pitch = 0.0;
        }
        // aim: towards the target plus an error that settles
        if reacting {
            self.err_yaw = self.err_yaw * s.settle + self.signed() * s.jitter;
            self.err_pitch = self.err_pitch * s.settle + self.signed() * s.jitter * 0.5;
            want_yaw = wrap(want_yaw + self.err_yaw);
            want_pitch += self.err_pitch;
        } else if fight.is_some() {
            // (not yet: it keeps looking where it went)
            want_yaw = self.yaw;
            want_pitch = self.pitch;
        }
        let max = s.turn / self.rate;
        self.yaw = wrap(self.yaw + wrap(want_yaw - self.yaw).clamp(-max, max));
        self.pitch = (self.pitch + (want_pitch - self.pitch).clamp(-max, max)).clamp(-1.4, 1.4);
        // move: towards the goal, or in a fight strafe and keep a distance (or to cover)
        let (mx, mz): (f64, f64);
        match fight {
            Some(dist) if reacting => {
                if self.cover.is_some() {
                    (mx, mz) = axes(self.yaw, go);
                } else {
                    if tick.wrapping_sub(self.strafe_until) as i32 >= 0 {
                        self.strafe = if self.rand() % 2 == 0 { -1 } else { 1 };
                        self.strafe_until = tick.wrapping_add((self.rate * (0.4 + 0.8 * self.unit())) as u32);
                        if self.rand() % 5 == 0 {
                            self.jump = true;
                        }
                    }
                    mx = self.strafe as f64;
                    let keep = KEEP[guns.held as usize];
                    mz = if dist > keep.1 { 1.0 } else if dist < keep.0 { -1.0 } else { 0.0 };
                }
                let aim_err = wrap(want_yaw - self.yaw).abs().max((want_pitch - self.pitch).abs());
                // (the Praezisionsgewehr has one shot: it waits for a better aim)
                let cone = if guns.held == W_RIFLE { s.fire_cone * 0.5 } else { s.fire_cone };
                let ready = (self.err_yaw.abs() + self.err_pitch.abs()) < cone * 2.0;
                let (view, _, _) = game::camera::basis(self.yaw, self.pitch);
                // (also from where the eye is after this tick's step, where the shell starts: from a footbridge the view
                // grazes its railing)
                let next = eye + me.velocity() * (1.0 / self.rate);
                let room = guns.held != W_LAUNCHER || (dist >= SUITS[W_LAUNCHER as usize].0 && map.clear(eye, eye + view * CLEAR_AHEAD) && map.clear(next, next + view * CLEAR_AHEAD));
                if aim_err < cone && ready && room {
                    buttons |= BTN_FIRE;
                }
            }
            _ => {
                (mx, mz) = axes(self.yaw, go);
                // in a quiet moment (nobody seen for a second) the magazines
                if self.enemy.is_none() {
                    let (w, reload) = self.tidy(&guns);
                    self.want = w;
                    if reload {
                        self.reload_press = !self.reload_press;
                        if self.reload_press {
                            buttons |= BTN_RELOAD;
                        }
                    }
                }
            }
        }
        if self.jump {
            buttons |= BTN_JUMP;
            self.jump = false;
        }
        buttons |= want_weapon(self.want);
        NetInput { buttons, move_x: axis_q(mx), move_z: axis_q(mz), yaw: angle_q(self.yaw), pitch: pitch_q(self.pitch), view: 0 }
    }
}
