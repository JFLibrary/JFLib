// t_net -- the groups "netsim" and "lagcomp": game 1's clients and server over game::net's simulated network
// (local.rs), the clients driven by the bots' minds from what each client sees (its predicted figure, the others
// interpolated).  The reference of a prediction is the server itself: its state of every figure in every tick.
// Since the figures block each other (crowd.rs) a client's figure that touches or passes close to another one that
// moves may be predicted wrong (it predicts against where its newest snapshot had that one): such a difference or
// correction counts apart, "next to another figure" (near_other), and is reported; every other one must not happen.
//
//   netsim    a clean link: after joining, every first prediction of every client equals the server's state, not one
//             correction (but next to another figure); typical weather (30 ms +- 5, 1 % loss) for 10 s, then clear: after 2 s every prediction exact
//             again, the corrections in the bad weather bounded; a match with shooting (four bots on the server, four
//             clients, one over WebSocket): everybody plays, every snapshot decodes against a base it has, none over
//             1200 bytes, figures are ended and come back; every kill reaches every client once and in order (the kill
//             feed: game::net's events), every hit its shooter (the hit marker); a client that leaves is gone on the
//             server in the tick after its LEAVE, and the others hear it; at a correction the drawn figure stays put;
//             on a clean link four clients shooting with all weapons, switching and reloading at random while shells
//             fly (a room where hits do not hurt): every first prediction exact, every shell the server sends off as
//             its client predicted it; the own shell in a client's picture (Play in the practice mode): there in the
//             frame after the shot, never jumping, one muzzle flash, one burst, where the server says
//   lagcomp   a client shoots at another that strafes at full speed, aiming at where it sees it, at round trips of
//             50 to 250 ms: with the lag compensation (300 ms) nearly every shot hits, without it most miss
//   session_sum   the checksum of a recorded session for --sums

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use game::net::client::{lerp_field, NetClient, Remote};
use game::net::input::NetInput;
use game::net::quant::{angle_q, pitch_q, POS_STEPS};
use game::net::server::ServerOptions;
use game::net::sim::Weather;
use game::net::NetEvent;
use game1_core::bot::{Brain, Seen, Skill};
use game1_core::crowd::gap;
use game1_core::map::{fnv, Map, FNV0};
use game1_core::movement::{MoveState, Mover, F_CROUCH, F_DEAD};
use game1_core::rules::*;
use game1_core::shell::Shell;
use game1_core::sim::{Event, MatchConfig};
use physics::Vec3;

use crate::local::Local;
use crate::play::{Conn, Play};
use crate::scene::Fx;
use crate::{Ctx, Rng};

/// the other figures as a client sees them (interpolated), for a bot's mind
pub fn seen_of(c: &NetClient<Mover>, mover: &Mover, rem: &mut Vec<Remote>, out: &mut Vec<Seen>) {
    c.remotes(rem);
    out.clear();
    for r in rem.iter() {
        if r.a.kind != KIND_FIG {
            continue;
        }
        let f = |i: usize| lerp_field(r.a.fields[i], r.b.fields[i], r.t) / POS_STEPS;
        let near = if r.t < 0.5 { &r.a } else { &r.b };
        let flags = near.fields[6] as u32;
        let feet = Vec3::new(f(0), f(1), f(2));
        let centre = feet + Vec3::new(0.0, 0.5 * mover.height(flags & F_CROUCH != 0), 0.0);
        let hittable = flags & F_DEAD == 0 && near.fields[F_INFO] & INFO_PROTECTED == 0;
        out.push(Seen { id: r.id, centre, vel: Vec3::new(f(3), f(4), f(5)), hittable });
    }
}

/// the minds of a Local's clients (index = client)
pub struct Drivers {
    pub brains: Vec<Brain>,
    pub fire: bool,
    rem: Vec<Remote>,
    seen: Vec<Seen>,
    mover: Mover,
    /// the map each mind walked last (another one: it forgets its way points)
    maps: Vec<usize>,
}

impl Drivers {
    pub fn new(n: usize, seed: u64, fire: bool) -> Drivers {
        Drivers { brains: (0..n).map(|k| Brain::new(seed.wrapping_mul(31).wrapping_add(k as u64 + 1), Skill::default(), 0.0, RATE)).collect(), fire, rem: Vec::new(), seen: Vec::new(), mover: Mover::default(), maps: alloc::vec![0; n] }
    }

    /// the input of client k's tick from what it sees on `map`
    pub fn input(&mut self, map: &Map, k: usize, c: &NetClient<Mover>) -> NetInput {
        let Some(own) = c.predicted().filter(|_| c.predictor().known()) else { return NetInput::default() };
        let at = map as *const Map as usize;
        if self.maps[k] != at {
            self.maps[k] = at;
            let yaw = self.brains[k].view().0;
            self.brains[k].respawned(yaw);
        }
        seen_of(c, &self.mover, &mut self.rem, &mut self.seen);
        // (its health from the newest snapshot: the minds' cover; Mittel's takes none)
        let health = c.newest().and_then(|s| s.get(c.own_id())).map_or(HEALTH, |e| e.state.fields[F_HEALTH]);
        let mut i = self.brains[k].think(c.tick(), &own, health, &self.mover, map, &self.seen);
        if !self.fire {
            i.buttons &= !BTN_FIRE;
        }
        i
    }
}

/// every client's first prediction of each tick, from the steps of a millisecond
pub fn record_first(l: &Local, stepped: &[(usize, u32)], first: &mut BTreeMap<(usize, u32), MoveState>) {
    for &(k, t) in stepped {
        if let Some(s) = l.clients[k].client.predicted() {
            first.insert((k, t), s);
        }
    }
}

/// a client's figure counts as next to another one at a tick when it came within NEAR_GAP of another living figure in
/// the NEAR_TICKS ticks up to it on the server (m): a client predicts against the others where its newest snapshot had
/// them, a round trip, the margin and up to a snapshot's interval before the tick, and a running figure is up to a metre
/// further on by then
pub const NEAR_GAP: f64 = 1.0;
pub const NEAR_TICKS: u32 = 15;

/// whether figure `id` was next to another living figure at tick t (see NEAR_GAP), by the server's log of every figure
pub fn near_other(log: &BTreeMap<(u16, u32), MoveState>, id: u16, t: u32) -> bool {
    let mover = Mover::default();
    (0..=NEAR_TICKS).any(|back| {
        let tt = t.wrapping_sub(back);
        let Some(me) = log.get(&(id, tt)) else { return false };
        (1..=255u16).filter(|o| *o != id).filter_map(|o| log.get(&(o, tt))).any(|o| !o.dead() && !me.dead() && gap(&mover, me.feet(), me.crouched(), o.feet(), o.crouched()) < NEAR_GAP)
    })
}

/// first predictions from `from_tick` on against the server's states -> (compared, different, of those next to another
/// figure)
pub fn compare(l: &Local, first: &BTreeMap<(usize, u32), MoveState>, from: &BTreeMap<usize, u32>) -> (u64, u64, u64) {
    let Some(log) = &l.tick_log else { return (0, 0, 0) };
    let (mut n, mut bad, mut near) = (0, 0, 0);
    for ((k, t), s) in first {
        let Some(f) = from.get(k) else { continue };
        if (t.wrapping_sub(*f) as i32) < 0 {
            continue;
        }
        let own = l.clients[*k].client.own_id();
        if let Some(srv) = log.get(&(own, *t)) {
            n += 1;
            if srv != s {
                bad += 1;
                near += near_other(log, own, *t) as u64;
            }
        }
    }
    (n, bad, near)
}

/// the corrections of the clients from their tick in `from` on -> (all of them, of those next to another figure)
pub fn corrections(l: &Local, from: &BTreeMap<usize, u32>) -> (u64, u64) {
    let Some(log) = &l.tick_log else { return (0, 0) };
    let (mut all, mut near) = (0, 0);
    for (k, t) in &l.corrected_at {
        if from.get(k).is_some_and(|f| (t.wrapping_sub(*f) as i32) >= 0) {
            all += 1;
            near += near_other(log, l.clients[*k].client.own_id(), *t) as u64;
        }
    }
    (all, near)
}

pub fn mismatches(l: &Local) -> Vec<u64> {
    l.clients.iter().map(|c| c.client.predictor().stats().mismatches).collect()
}

pub fn ticks_now(l: &Local) -> BTreeMap<usize, u32> {
    l.clients.iter().enumerate().map(|(k, c)| (k, c.client.tick())).collect()
}

/// a Local with `players` bot-driven clients (every fourth over WebSocket) and `bots` bots on the server
fn session(map: &alloc::sync::Arc<Map>, seed: u64, players: usize, bots: usize, w: Weather) -> Local {
    let mut l = Local::new(seed, ServerOptions::default(), MatchConfig { bots, seed, ..MatchConfig::default() }, map.clone());
    l.tick_log = Some(BTreeMap::new());
    l.got = Some(Vec::new());
    for k in 0..players {
        l.add_client(&format!("Test {}", k + 1), k % 4 == 3, w, k as u64 * 100);
    }
    l
}

fn run_for(l: &mut Local, d: &mut Drivers, map: &Map, ms: u64, first: &mut BTreeMap<(usize, u32), MoveState>) {
    for _ in 0..ms {
        let st = l.step_ms(&mut |k, c| d.input(map, k, c));
        record_first(l, &st, first);
        // (the room records its events from the moment it exists: before the first kill can happen)
        if let Some(m) = l.room_match_mut() {
            if !m.recording() {
                m.set_record(true);
            }
        }
    }
}

/// a client's events of one kind as game events
fn game_events(l: &Local, k: usize) -> Vec<(u32, GameEvent)> {
    let none = Vec::new();
    let got: &Vec<NetEvent> = l.got.as_ref().and_then(|g| g.get(k)).unwrap_or(&none);
    got.iter().filter_map(|e| GameEvent::decode(e.channel, &e.data).map(|g| (e.tick, g))).collect()
}

pub fn netsim(c: &mut Ctx) {
    let map = game1_core::map::werft();
    // a clean link: not one correction after joining
    let mut l = session(&map, 21, 4, 0, Weather::CLEAR);
    let mut d = Drivers::new(4, 21, false);
    let mut first = BTreeMap::new();
    run_for(&mut l, &mut d, &map, 2500, &mut first);
    c.check(l.playing() == 4, || format!("{} of 4 clients play: {}", l.playing(), l.describe(0)));
    let m0 = mismatches(&l);
    let from = ticks_now(&l);
    first.clear();
    run_for(&mut l, &mut d, &map, c.n(6000).max(2000) as u64, &mut first);
    let (n, bad, near) = compare(&l, &first, &from);
    let m1 = mismatches(&l);
    let corrected: u64 = m1.iter().zip(&m0).map(|(a, b)| a - b).sum();
    let (_, corrected_near) = corrections(&l, &from);
    c.check(n > 400 && bad == near && corrected == corrected_near, || format!("clear: {} predictions compared, {} different ({} next to another figure), {} corrections ({})", n, bad, near, corrected, corrected_near));
    c.note(&format!("clear: {} first predictions compared, {} different, {} corrections (next to another figure: {} and {})", n, bad, corrected, near, corrected_near));
    // typical weather, then clear: exact again after 2 s
    for k in 0..4 {
        l.set_weather(k, Weather::TYPICAL);
    }
    let m0 = mismatches(&l);
    let from = ticks_now(&l);
    let secs = if c.quick { 4 } else { 10 };
    run_for(&mut l, &mut d, &map, secs * 1000, &mut first);
    let m1 = mismatches(&l);
    let corrected: u64 = m1.iter().zip(&m0).map(|(a, b)| a - b).sum();
    let per_min = corrected as f64 / 4.0 / (secs as f64 / 60.0);
    // (the weather's own corrections: those next to another figure apart, since figures block and a late input of one
    // moves the figure it touches too; t_block measures those)
    let (_, near_typ) = corrections(&l, &from);
    let far_min = corrected.saturating_sub(near_typ) as f64 / 4.0 / (secs as f64 / 60.0);
    c.check(far_min < 60.0, || format!("typical: {:.1} corrections a minute per client ({:.1} not next to another figure)", per_min, far_min));
    c.note(&format!("typical {} s: {} of the corrections next to another figure", secs, near_typ));
    let errs: Vec<f32> = l.clients.iter().flat_map(|c| c.client.predictor().stats().errors.iter().copied()).collect();
    let max_err = errs.iter().fold(0.0f32, |a, b| a.max(*b));
    c.note(&format!("typical {} s: {} corrections ({:.1} a minute per client), largest error {:.3} m", secs, corrected, per_min, max_err));
    for k in 0..4 {
        l.set_weather(k, Weather::CLEAR);
    }
    run_for(&mut l, &mut d, &map, 2000, &mut first);
    let from = ticks_now(&l);
    first.clear();
    run_for(&mut l, &mut d, &map, 3000, &mut first);
    let (n, bad, near) = compare(&l, &first, &from);
    c.check(n > 300 && bad == near, || format!("after the weather: {} compared, {} different ({} next to another figure)", n, bad, near));
    for k in 0..4 {
        c.check(l.clients[k].client.stats().no_base == 0 && l.clients[k].client.stats().bad == 0, || l.describe(k));
    }
    // the corrections of the typical weather: the drawn figure did not move at any of them
    let worst = l.at_correction.iter().fold(0.0f64, |a, b| a.max(*b));
    c.check(!l.at_correction.is_empty() && worst < 1e-9, || format!("smoothing: {} corrections, the drawn figure moved up to {:.2e} m at one", l.at_correction.len(), worst));
    c.note(&format!("smoothing: {} corrections smoothed (the drawn figure moved {:.1e} m at most at one), {} snapped", l.at_correction.len(), worst, l.snapped));
    // client 3 leaves: gone on the server in the tick after its LEAVE, the others hear it once
    let gone_id = l.clients[3].client.own_id();
    l.leave(3);
    let t0 = l.net.now_us;
    let mut gone_ms = None;
    for _ in 0..400 {
        let st = l.step_ms(&mut |k, cl| d.input(&map, k, cl));
        record_first(&l, &st, &mut first);
        if gone_ms.is_none() && l.room_match().is_some_and(|m| !m.figures().contains_key(&gone_id)) {
            gone_ms = Some((l.net.now_us - t0) / 1000);
        }
    }
    let heard: Vec<usize> = (0..3).map(|k| game_events(&l, k).iter().filter(|e| matches!(&e.1, GameEvent::Left { id, .. } if *id == gone_id)).count()).collect();
    c.check(gone_ms.is_some_and(|ms| ms <= 25) && heard == [1, 1, 1], || format!("leave: gone after {:?} ms, the others heard it {:?} times", gone_ms, heard));
    c.check(l.clients[3].client.phase() == game::net::client::Phase::Left, || format!("leave: phase {:?}", l.clients[3].client.phase()));
    c.note(&format!("leave: the figure gone on the server {} ms after the LEAVE was sent (20 ms each way)", gone_ms.unwrap_or(0)));
    // shooting: four bots on the server, four clients
    let mut l = session(&map, 33, 4, 4, Weather::TYPICAL);
    let mut d = Drivers::new(4, 33, true);
    let mut first = BTreeMap::new();
    let secs = if c.quick { 6 } else { 15 };
    run_for(&mut l, &mut d, &map, secs * 1000, &mut first);
    c.check(l.playing() == 4, || format!("{} of 4 clients play", l.playing()));
    let st = l.room_match().map(|m| m.stats()).unwrap_or_default();
    c.check(st.kills > 0 && st.spawns > 8, || format!("no fighting in {} s: {:?}", secs, st));
    let ss = l.server.stats();
    c.check(ss.max_snapshot <= 1200, || format!("a snapshot of {} bytes", ss.max_snapshot));
    for k in 0..4 {
        let cs = l.clients[k].client.stats();
        c.check(cs.no_base == 0 && cs.bad == 0 && cs.snapshots > (secs as u64 * 20), || l.describe(k));
    }
    let corr: u64 = mismatches(&l).iter().sum();
    c.note(&format!(
        "shooting {} s, typical: {} shots {:?}, {} hits, {} kills, {} bursts; snapshots up to {} bytes; {} corrections over 4 clients (deaths and returns count)",
        secs, st.shots, st.shots_by, st.hits, st.kills, st.bursts, ss.max_snapshot, corr
    ));
    // the events: let the weather clear so every acknowledgement comes back, then compare with the room's record
    for k in 0..4 {
        l.set_weather(k, Weather::CLEAR);
    }
    run_for(&mut l, &mut d, &map, 1500, &mut first);
    let rec = l.room_match_mut().map(|m| m.take_events()).unwrap_or_default();
    // (what happened in the last ticks is still on its way)
    let end = l.server.tick().wrapping_sub(12);
    let arrived = |t: u32| (end.wrapping_sub(t) as i32) >= 0;
    let (mut kills_seen, mut hits_seen) = (0, 0);
    for k in 0..4 {
        let since = l.clients[k].client.welcome().map_or(0, |w| w.tick);
        let own = l.clients[k].client.own_id();
        let after = |t: u32| (t.wrapping_sub(since) as i32) >= 0 && arrived(t);
        let want_kills: Vec<(u32, u16, u16, u8, bool)> = rec.iter().filter_map(|e| if let Event::Kill { tick, killer, victim, weapon, head } = e { after(*tick).then_some((*tick, *killer, *victim, *weapon, *head)) } else { None }).collect();
        let want_hits: Vec<(u32, u16, bool)> = rec.iter().filter_map(|e| if let Event::Hit { tick, shooter, victim, head, .. } = e { (*shooter == own && victim != shooter && after(*tick)).then_some((*tick, *victim, *head)) } else { None }).collect();
        let ev = game_events(&l, k);
        let got_kills: Vec<(u32, u16, u16, u8, bool)> = ev.iter().filter_map(|(t, g)| if let GameEvent::Kill { killer, victim, weapon, head } = g { arrived(*t).then_some((*t, *killer, *victim, *weapon, *head)) } else { None }).collect();
        let got_hits: Vec<(u32, u16, bool)> = ev.iter().filter_map(|(t, g)| if let GameEvent::Hit { victim, head, .. } = g { arrived(*t).then_some((*t, *victim, *head)) } else { None }).collect();
        c.check(!want_kills.is_empty() && got_kills == want_kills, || format!("kill feed: client {} got {} kills, the room had {} since it joined", k, got_kills.len(), want_kills.len()));
        c.check(got_hits == want_hits, || format!("hit marker: client {} got {} hits, it scored {}", k, got_hits.len(), want_hits.len()));
        c.check(l.clients[k].client.events_in().gaps == 0, || format!("events: client {} {:?}", k, l.clients[k].client.events_in()));
        kills_seen += got_kills.len();
        hits_seen += got_hits.len();
    }
    c.note(&format!("events: {} kills and {} hits delivered over 4 clients, each once and in order", kills_seen, hits_seen));
    weapons(c, &map);
    own_shell(c, &map);
}

/// four clients on a clean link that shoot all the time with another weapon every second or so and press R now and then,
/// in a room where hits do not hurt: predicted exactly, and every shell as its client predicted it
fn weapons(c: &mut Ctx, map: &alloc::sync::Arc<Map>) {
    let cfg = MatchConfig { damage: false, seed: 51, ..MatchConfig::default() };
    let mut l = Local::new(51, ServerOptions::default(), cfg, map.clone());
    l.tick_log = Some(BTreeMap::new());
    for k in 0..4 {
        l.add_client(&format!("Test {}", k + 1), k == 3, Weather::CLEAR, k as u64 * 100);
    }
    let mut d = Drivers::new(4, 51, true);
    let mut rng = Rng::new(51);
    let mut want = [W_SPARK; 4];
    let mut first = BTreeMap::new();
    let mut shells: BTreeMap<(u16, u32), Shell> = BTreeMap::new();
    let mut flown: BTreeMap<(u16, u32), Shell> = BTreeMap::new();
    let mover = Mover::default();
    let mut from = BTreeMap::new();
    let mut m0 = Vec::new();
    let (mut switches, mut reloads) = (0u32, 0u32);
    let secs = c.n(12_000).max(5000);
    for ms in 0..2500 + secs {
        let mut inputs = [NetInput::default(); 4];
        let st = l.step_ms(&mut |k, cl| {
            let mut i = d.input(map, k, cl);
            if rng.f() < 0.016 {
                want[k] = rng.below(WEAPONS) as u8;
            }
            i.buttons = (i.buttons & !(BTN_WEAPON | BTN_RELOAD)) | want_weapon(want[k]) | BTN_FIRE;
            if rng.f() < 0.008 {
                i.buttons |= BTN_RELOAD;
            }
            inputs[k] = i;
            i
        });
        if ms == 2500 {
            from = ticks_now(&l);
            m0 = mismatches(&l);
        }
        record_first(&l, &st, &mut first);
        for (k, t) in st {
            let Some(s) = l.clients[k].client.predicted().filter(|_| l.clients[k].client.predictor().known()) else { continue };
            let g = s.guns();
            switches += (g.drawing() == SWITCH_TICKS) as u32;
            reloads += (g.reload() > 0 && g.reload() == gun_of(g.held).reload_ticks) as u32;
            if ms > 2500 && s.fired() && s.held() == W_LAUNCHER {
                let own = l.clients[k].client.own_id();
                shells.insert((own, t), Shell::launch(own, t, mover.eye(&s), inputs[k].yaw, inputs[k].pitch));
            }
        }
        if let Some(m) = l.room_match() {
            for (_, s) in m.shells().filter(|(_, s)| !s.burst) {
                flown.insert((s.owner, s.born), *s);
            }
        }
    }
    let (n, bad, near) = compare(&l, &first, &from);
    let corrected: u64 = mismatches(&l).iter().zip(&m0).map(|(a, b)| a - b).sum();
    let (_, corrected_near) = corrections(&l, &from);
    let st = l.room_match().map(|m| m.stats()).unwrap_or_default();
    c.check(n > 1000 && bad == near && corrected == corrected_near, || format!("all weapons, clear: {} predictions compared, {} different ({} next to another figure), {} corrections ({})", n, bad, near, corrected, corrected_near));
    // (the last ones are still on their way to the server)
    let last = l.server.tick().wrapping_sub(2);
    let due: Vec<&Shell> = shells.values().filter(|s| (last.wrapping_sub(s.born) as i32) >= 0).collect();
    let same = due.iter().filter(|s| flown.get(&(s.owner, s.born)) == Some(**s)).count();
    c.check(due.len() > 5 && same == due.len(), || format!("shells: {} predicted, {} of them as the server had them", due.len(), same));
    c.check(st.shots_by.iter().all(|n| *n > 5) && switches > 20 && reloads > 5 && st.bursts > 5, || format!("all weapons: {:?} shots, {} switches, {} reloads, {} bursts", st.shots_by, switches, reloads, st.bursts));
    c.note(&format!("all weapons, clear: {} first predictions compared, {} different, {} corrections (next to another figure: {} and {}); shots {:?}, {} switches, {} reloads; {} shells as predicted", n, bad, corrected, near, corrected_near, st.shots_by, switches, reloads, same));
}

/// the own shell in the picture of the practice mode, over a minute's worth of frames of 1/60 s
fn own_shell(c: &mut Ctx, map: &alloc::sync::Arc<Map>) {
    use game::input::{Input, MOUSE_LEFT};
    let (amap, _) = crate::play::Controls::map();
    let mut input = Input::new(amap);
    input.set_require_lock(false);
    let mut p = Play::practice("Werfer", 0, map.clone(), 5);
    let fov = 1.0;
    let mut now = 1_000_000_000u64;
    let frame = |p: &mut Play, input: &mut Input, now: &mut u64| {
        *now += 16_666_667;
        let f = p.frame(*now, input, true, fov);
        input.end_frame();
        let fx: Vec<Fx> = p.fx.drain(..).collect();
        (f, fx)
    };
    for _ in 0..120 {
        frame(&mut p, &mut input, &mut now);
    }
    if let Conn::Local(l) = &mut p.conn {
        if let Some(m) = l.room_match_mut() {
            m.set_record(true);
        }
    }
    // the weapon by its key
    input.key(plat::KC_3, true);
    frame(&mut p, &mut input, &mut now);
    input.key(plat::KC_3, false);
    for _ in 0..40 {
        frame(&mut p, &mut input, &mut now);
    }
    c.check(p.hud.weapon == W_LAUNCHER && p.hud.rounds == GUNS.map(|g| g.magazine), || format!("the key 3: weapon {} rounds {:?}", p.hud.weapon, p.hud.rounds));
    // one shot
    input.button(MOUSE_LEFT, true);
    let (mut flashes, mut bursts, mut seen, mut first, mut jump) = (0, Vec::new(), 0, None, 0.0f64);
    let mut last: Option<Vec3> = None;
    for k in 0..180 {
        let (f, fx) = frame(&mut p, &mut input, &mut now);
        if k == 1 {
            input.button(MOUSE_LEFT, false);
        }
        let shot = fx.iter().filter(|x| matches!(x, Fx::MuzzleOwn { weapon: W_LAUNCHER })).count();
        flashes += shot;
        if shot > 0 {
            first = Some((k, f.shells.len()));
        }
        bursts.extend(fx.iter().filter_map(|x| if let Fx::Burst { at } = x { Some(*at) } else { None }));
        c.check(f.shells.len() <= 1, || format!("frame {}: {} shells", k, f.shells.len()));
        if let Some(s) = f.shells.first() {
            seen += 1;
            if let Some(l) = last {
                jump = jump.max((s.pos - l).length());
                c.check((s.pos - l).dot(s.dir) >= -1e-9, || format!("frame {}: the shell went back", k));
            }
            last = Some(s.pos);
        } else {
            last = None;
        }
    }
    let rec = if let Conn::Local(l) = &mut p.conn { l.room_match_mut().map(|m| m.take_events()).unwrap_or_default() } else { Vec::new() };
    let want: Vec<Vec3> = rec.iter().filter_map(|e| if let Event::Burst { at, .. } = e { Some(*at) } else { None }).collect();
    c.check(flashes == 1 && first.is_some_and(|f| f.1 == 1) && seen > 5, || format!("the own shell: {} flashes, shown at once {:?}, in {} frames", flashes, first, seen));
    // (25 m/s are 0.417 m a frame; it falls back to the render time, so never faster; a frame may hold a tick more)
    c.check(jump < 0.9, || format!("the own shell jumped {:.2} m between two frames", jump));
    c.check(want.len() == 1 && bursts == want, || format!("bursts shown {:?}, the server's {:?}", bursts, want));
    c.check(p.hud.rounds[W_LAUNCHER as usize] == GUNS[W_LAUNCHER as usize].magazine - 1, || format!("rounds after a shot: {:?}", p.hud.rounds));
    // the wheel: two notches down, one up; the zoom with the Praezisionsgewehr: the picture ZOOM times larger, turning as
    // much slower
    for n in [-1.0, -1.0, 1.0] {
        input.wheel(n);
        frame(&mut p, &mut input, &mut now);
    }
    c.check(p.hud.weapon == W_RIFLE, || format!("the wheel: weapon {}", p.hud.weapon));
    for _ in 0..40 {
        frame(&mut p, &mut input, &mut now);
    }
    input.button(game::input::MOUSE_RIGHT, true);
    let mut f = frame(&mut p, &mut input, &mut now).0;
    for _ in 0..20 {
        f = frame(&mut p, &mut input, &mut now).0;
    }
    let tan = |a: f64| physics::math::sin(a * 0.5) / physics::math::cos(a * 0.5);
    let yaw = p.yaw;
    p.look(0.3, 0.0);
    let turned = game::camera::wrap_angle(yaw - p.yaw);
    c.check((tan(fov) / tan(f.fov) - ZOOM).abs() < 1e-9 && (turned - 0.3 / ZOOM).abs() < 1e-9 && !f.show_vm, || format!("zoom: the field of view {} -> {}, a turn of 0.3 is {}", fov, f.fov, turned));
    input.button(game::input::MOUSE_RIGHT, false);
    for _ in 0..20 {
        f = frame(&mut p, &mut input, &mut now).0;
    }
    c.check((f.fov - fov).abs() < 1e-12 && f.show_vm, || format!("after the zoom: field of view {}", f.fov));
    c.note(&format!("the own shell in the practice mode: {} frames, {:.2} m at most from one to the next, one burst where the server's is", seen, jump));
}

/// one lag compensation run: a shooter and a target that strafes, `rtt_ms` round trip -> (shots, hits, the mean view
/// lag in ms, shots clamped to the limit)
pub fn lag_run(map: &alloc::sync::Arc<Map>, rtt_ms: u64, compensate: bool, secs: u64) -> (u32, u32, f64, u64) {
    let back = if compensate { MAX_REWIND } else { 0 };
    let opts = ServerOptions { max_rewind_ms: back * 1000 / RATE, ..ServerOptions::default() };
    let mut l = Local::new(5, opts, MatchConfig { damage: false, max_rewind: back, ..MatchConfig::default() }, map.clone());
    let w = Weather { loss: 0.0, dup: 0.0, reorder: 0.0, extra_us: 0, delay_us: rtt_ms * 500, jitter_us: 0 };
    l.add_client("Schütze", false, w, 0);
    l.add_client("Ziel", false, w, 100);
    let mover = Mover::default();
    let mut tick_k = 0u32;
    let mut rem = Vec::new();
    let mut seen = Vec::new();
    let still = |_: usize, _: &NetClient<Mover>| NetInput::default();
    // join, then put both in place
    for _ in 0..2500 {
        l.step_ms(&mut { still });
    }
    let shooter = l.clients[0].client.own_id();
    let target = l.clients[1].client.own_id();
    if let Some(m) = l.room_match_mut() {
        m.set_record(true);
        for (id, at) in [(shooter, Vec3::new(-10.5, 0.0, 8.0)), (target, Vec3::new(-12.0, 0.0, 17.0))] {
            if let Some(f) = m.figures_mut().get_mut(&id) {
                f.state = MoveState::at(at);
                f.safe_until = 0;
            }
        }
    }
    for _ in 0..1500 {
        l.step_ms(&mut { still });
    }
    if let Some(m) = l.room_match_mut() {
        m.take_events();
    }
    let (mut shots, mut hits, mut view) = (0u32, 0u32, 0u64);
    let clamped0 = l.room_match().map_or(0, |m| m.stats().clamped);
    for _ in 0..secs * 1000 {
        let mut input = |k: usize, c: &NetClient<Mover>| -> NetInput {
            if k == 1 {
                // the target strafes left and right at full speed, 0.6 s each way
                tick_k += 1;
                let dir = if (tick_k / 36) % 2 == 0 { 127 } else { -127 };
                return NetInput { move_x: dir, yaw: angle_q(0.0), ..NetInput::default() };
            }
            let Some(own) = c.predicted() else { return NetInput::default() };
            seen_of(c, &mover, &mut rem, &mut seen);
            let Some(t) = seen.iter().find(|s| s.id == target) else { return NetInput::default() };
            let eye = mover.eye(&own);
            let d = t.centre - eye;
            let yaw = crate::look_yaw(d.x, d.z);
            let pitch = physics::math::atan2(d.y, Vec3::new(d.x, 0.0, d.z).length());
            NetInput { buttons: BTN_FIRE, yaw: angle_q(yaw), pitch: pitch_q(pitch), ..NetInput::default() }
        };
        l.step_ms(&mut input);
        if let Some(m) = l.room_match_mut() {
            for e in m.take_events() {
                if let Event::Shot { shooter: s, hit, view: v, .. } = e {
                    if s == shooter {
                        shots += 1;
                        view += v as u64;
                        if hit.is_some_and(|h| h.0 == target) {
                            hits += 1;
                        }
                    }
                }
            }
        }
    }
    let clamped = l.room_match().map_or(0, |m| m.stats().clamped) - clamped0;
    (shots, hits, view as f64 / shots.max(1) as f64 / 256.0 * 1000.0 / RATE as f64, clamped)
}

pub fn lagcomp(c: &mut Ctx) {
    let map = game1_core::map::werft();
    let secs = if c.quick { 3 } else { 6 };
    let mut line = alloc::string::String::new();
    for rtt in [50u64, 100, 150, 200, 250] {
        let (s, h, view, clamped) = lag_run(&map, rtt, true, secs);
        let rate = h as f64 / s.max(1) as f64;
        let (s2, h2, _, _) = lag_run(&map, rtt, false, secs);
        let rate2 = h2 as f64 / s2.max(1) as f64;
        c.check(rate2 < 0.6, || format!("{} ms round trip, not compensated: {} of {} shots hit", rtt, h2, s2));
        // (the view lags about the round trip and 150 ms behind the tick: the interpolation's 100 ms, the margin of 2
        // ticks, the snapshot's age; up to 200 ms it fits the limit of 300 ms, at 250 ms it is clamped and a strafing
        // target is mostly missed: the user's limit, docs/NETCODE.md)
        if view <= (MAX_REWIND * 1000 / RATE) as f64 {
            c.check(s > 20 && rate >= 0.9 && clamped == 0, || format!("{} ms round trip, compensated: {} of {} shots hit, view {:.0} ms, {} clamped", rtt, h, s, view, clamped));
        } else {
            c.check(s > 20 && clamped > 0 && rate >= rate2, || format!("{} ms round trip beyond the limit: {} of {} hit, {} clamped", rtt, h, s, clamped));
        }
        line += &format!(" {} ms: {:.0} % (view {:.0} ms{}; {:.0} % without);", rtt, rate * 100.0, view, if clamped > 0 { ", clamped" } else { "" }, rate2 * 100.0);
    }
    c.note(&format!("hits on a target strafing at 9 m/s:{}", line));
}

/// the checksum of a recorded session (--sums): four bots on the server and three clients (one over WebSocket) that
/// shoot, rough weather then clear; folded: every client's first prediction of every tick, the server's state of
/// every figure in every tick, the clients' counters at the end -> (checksum, values folded)
pub fn session_sum(map: &alloc::sync::Arc<Map>, quick: bool) -> (u64, u64) {
    let mut l = Local::new(77, ServerOptions::default(), MatchConfig { bots: 4, seed: 77, ..MatchConfig::default() }, map.clone());
    l.tick_log = Some(BTreeMap::new());
    l.got = Some(Vec::new());
    for k in 0..3 {
        l.add_client(&format!("Summe {}", k + 1), k == 2, Weather::ROUGH, k as u64 * 120);
    }
    let mut d = Drivers::new(3, 77, true);
    let mut first = BTreeMap::new();
    let ms = if quick { 4000 } else { 8000 };
    run_for(&mut l, &mut d, map, ms, &mut first);
    for k in 0..3 {
        l.set_weather(k, Weather::CLEAR);
    }
    run_for(&mut l, &mut d, map, ms / 2, &mut first);
    let mut h = FNV0;
    let mut n = 0u64;
    for ((k, t), s) in &first {
        h = fnv(h, &(*k as u32).to_le_bytes());
        h = fnv(h, &t.to_le_bytes());
        h = crate::t_move::fold(h, s);
        n += 1;
    }
    if let Some(log) = &l.tick_log {
        for ((id, t), s) in log {
            h = fnv(h, &id.to_le_bytes());
            h = fnv(h, &t.to_le_bytes());
            h = crate::t_move::fold(h, s);
            n += 1;
        }
    }
    for c in &l.clients {
        let st = c.client.stats();
        for v in [st.snapshots, st.bytes_in, st.inputs_sent, st.bytes_out, c.client.predictor().stats().mismatches] {
            h = fnv(h, &v.to_le_bytes());
            n += 1;
        }
    }
    // the events every client got (the kill feed, the hit marker)
    if let Some(got) = &l.got {
        for (k, evs) in got.iter().enumerate() {
            for e in evs {
                h = fnv(h, &(k as u32).to_le_bytes());
                h = fnv(h, &e.tick.to_le_bytes());
                h = fnv(h, &[e.channel]);
                h = fnv(h, &e.data);
                n += 1;
            }
        }
    }
    (h, n)
}
