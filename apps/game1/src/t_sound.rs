// t_sound -- the group "sound": the synthesiser, the player and the ears (sound.rs, ears.rs), without a device: voices
// play through plat::audio::MixTest, the mixer of the speakers without speakers.  Nothing here can be heard.
//
//   cues       every cue: within its length, not silent, its loudest sample 1 and none above, from 0 and to 0 without a
//              click, no offset; a fixed checksum of all samples
//   different  every two cues (the two feet aside) sound different: 10 ms slices of 400 ms in 20 bands from 100 Hz to
//              10 kHz, the distance of their magnitudes (0 the same, 1.41 nothing in common) at least DIFFERENT
//   crowd      16 figures that fight around the listener, also crowded within 6 m: the mix stays below CEILING, never
//              more voices than allowed, the own shot keeps 0.2, and without the bound it would clip
//   places     from the left louder on the left, the mirror image on the right, far quieter than near, own in the middle
//   muted      volume 0, effects 0, menu 0, no output: zeros, and no voice started; turned down while something plays
//   device     a mixer that refuses: a few tries a minute, nothing sounds late; one that stands and moves again: not all at
//              once
//   replay     a client whose server disagrees with it all the time while it fires: every shot is heard once
//   feet       steps by speed: running, walking and crouching (silent), standing
//   weapons    in the practice: each weapon's switch, shot, impact and burst heard once; among bots every muzzle flash
//              and every burst of the picture has its sound, of the right weapon

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::audio::{AudioError, Mixer, Voice};
use game::input::{Input, MOUSE_LEFT};
use game::net::input::NetInput;
use game::net::predict::Movement;
use game::net::quant::axis_q;
use game::net::sim::Weather;
use game1_core::guns::Guns;
use game1_core::map::{fnv, FNV0};
use game1_core::movement::{MoveState, Mover, F_FIRED};
use game1_core::rules::*;
use physics::Vec3;
use plat::audio::{MixTest, Sound};
use plat::{KC_1, KC_2, KC_3, KC_4, KC_A, KC_D};

use crate::ears::{Ears, SAME_SHOT};
use crate::play::{Conn, Controls, Play};
use crate::scene::Fx;
use crate::sound::{Bank, Cue, Fight, Heard, Player, CEILING, MAX_OWN, MAX_WORLD, RATE as HZ};
use crate::{Ctx, Rng};

/// the samples of every cue in Cue::ALL's order, as bits (the same on every target; a change of a sound changes it)
const SOUND_SUM: u64 = 0xf491_0ff8_0534_3cc0;
/// two cues are at least this far apart (see the module header)
const DIFFERENT: f64 = 0.45;

const DT: f64 = 1.0 / 60.0;

pub fn run(c: &mut Ctx) {
    let bank = Bank::render();
    cues(c, &bank);
    different(c, &bank);
    crowd(c);
    places(c);
    muted(c);
    device(c);
    stands(c);
    replay(c);
    feet(c);
    weapons(c);
}

fn peak(s: &[f32]) -> f32 {
    s.iter().fold(0.0, |m, x| m.max(x.abs()))
}

fn power(s: &[f32]) -> f64 {
    physics::math::sqrt(s.iter().map(|x| *x as f64 * *x as f64).sum::<f64>() / s.len().max(1) as f64)
}

fn cues(c: &mut Ctx, bank: &Bank) {
    let mut h = FNV0;
    let mut frames = 0;
    for q in Cue::ALL {
        let s = q.spec();
        let v = bank.sound(q).samples();
        frames += v.len();
        for x in v {
            h = fnv(h, &x.to_bits().to_le_bytes());
        }
        let n = v.len();
        c.check(n == (s.ms * HZ / 1000) as usize && (40..=1200).contains(&s.ms), || format!("{}: {} samples for {} ms", s.name, n, s.ms));
        c.check(v.iter().all(|x| x.is_finite()) && (0.9999..=1.0).contains(&peak(v)), || format!("{}: the loudest sample is {}", s.name, peak(v)));
        // not silent: the loudest 10 ms
        let loud = v.chunks(480).map(power).fold(0.0, f64::max);
        c.check(loud > 0.2, || format!("{}: its loudest 10 ms have {:.3}", s.name, loud));
        // a click: the first or the last sample away from 0, a jump within the last 2 ms
        let jump = v[n - 96..].windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
        c.check(v[0] == 0.0 && v[n - 1] == 0.0 && peak(&v[n - 96..]) < 0.01 && jump < 0.002, || format!("{}: starts at {}, ends at {}, {:.4} within the last 2 ms, jumps of {:.4}", s.name, v[0], v[n - 1], peak(&v[n - 96..]), jump));
        let mean = v.iter().map(|x| *x as f64).sum::<f64>() / n as f64;
        c.check(mean.abs() < 0.004, || format!("{}: an offset of {:.4}", s.name, mean));
    }
    c.check(h == SOUND_SUM, || format!("the samples' checksum is {:016x}, not {:016x}", h, SOUND_SUM));
    c.note(&format!("{} cues, {:.2} s in all, checksum {:016x}", Cue::ALL.len(), frames as f64 / HZ as f64, h));
}

/// what a cue sounds like: the magnitudes of 40 slices of 10 ms in 20 bands (weighted as ears do: half at 400 Hz, less
/// below), together of length 1; its centroid (Hz) and when nine tenths of its energy are over (ms)
fn look(v: &[f32]) -> (Vec<f64>, f64, f64) {
    let mut m = Vec::new();
    let (mut sum, mut at) = (0.0, 0.0);
    for k in 0..40 {
        let mut f = 100.0f64;
        for _ in 0..20 {
            let s = v.get(k * 480..((k + 1) * 480).min(v.len())).unwrap_or(&[]);
            let a = if s.len() < 96 { 0.0 } else { plat::audio::level(s, 1, 0, HZ, f as f32) as f64 } * f * f / (f * f + 400.0 * 400.0);
            m.push(a);
            sum += a * a;
            at += a * a * f;
            f *= 1.274_274_985_703_132; // 100 to 10 000 in 19 steps
        }
    }
    let k = 1.0 / physics::math::sqrt(sum);
    for x in &mut m {
        *x *= k;
    }
    let all: f64 = v.iter().map(|x| *x as f64 * *x as f64).sum();
    let mut run = 0.0;
    let t = v.iter().position(|x| {
        run += *x as f64 * *x as f64;
        run >= 0.9 * all
    });
    (m, at / sum, t.unwrap_or(0) as f64 / HZ as f64 * 1000.0)
}

fn different(c: &mut Ctx, bank: &Bank) {
    let looks: Vec<(Vec<f64>, f64, f64)> = Cue::ALL.iter().map(|q| look(bank.sound(*q).samples())).collect();
    let mut close = (f64::INFINITY, String::new());
    for a in 0..looks.len() {
        for b in a + 1..looks.len() {
            let d = physics::math::sqrt(looks[a].0.iter().zip(&looks[b].0).map(|(x, y)| (x - y) * (x - y)).sum::<f64>());
            let (qa, qb) = (Cue::ALL[a], Cue::ALL[b]);
            let names = format!("{} and {}", qa.spec().name, qb.spec().name);
            if matches!((qa, qb), (Cue::Step(_), Cue::Step(_))) {
                // the two feet: alike, not the same
                c.check(d > 0.05, || format!("{}: {:.2} apart", names, d));
                continue;
            }
            c.check(d >= DIFFERENT, || format!("{}: {:.2} apart (centroids {:.0} and {:.0} Hz, nine tenths over after {:.0} and {:.0} ms)", names, d, looks[a].1, looks[b].1, looks[a].2, looks[b].2));
            if d < close.0 {
                close = (d, names);
            }
        }
    }
    c.note(&format!("the closest pair is {:.2} apart: {} (at least {})", close.0, close.1, DIFFERENT));
    let shots: Vec<String> = (0..4).map(|k| format!("{:.0} Hz {:.0} ms", looks[k].1, looks[k].2)).collect();
    c.note(&format!("the four shots (centroid, nine tenths of the energy): {}", shots.join(", ")));
}

fn crowd(c: &mut Ctx) {
    for (name, scale, secs) in [("3 to 24 m", 1.0, 20), ("within 6 m", 0.25, 20)] {
        let mut p = Player::new();
        p.vol = crate::sound::Volumes { all: 100, effects: 100, menu: 100 };
        let mut mix = MixTest::new();
        let mut f = Fight::new(16);
        f.scale = scale;
        let (mut top, mut bound, mut most, mut duck, mut own_duck, mut sum) = (0.0f32, 0.0f64, (0, 0), 1.0f64, 1.0f64, 0.0);
        let frames = c.n(secs * 60);
        for _ in 0..frames {
            f.frame(&mut p);
            p.update(DT, &f.view, Some(&mut mix));
            let out = mix.render(800);
            top = top.max(peak(&out));
            sum += power(&out);
            let s = p.stats;
            bound = bound.max(s.bound + s.own_bound);
            most = (most.0.max(s.world), most.1.max(s.own));
            duck = duck.min(s.duck);
            own_duck = own_duck.min(s.own_duck);
        }
        let shot = Cue::Shot(0).spec();
        c.check(top < CEILING as f32 + 0.002 && top > 0.15, || format!("{}: the loudest sample of the mix is {}", name, top));
        c.check(most.0 <= MAX_WORLD && most.1 <= MAX_OWN && most.0 > 8, || format!("{}: up to {} voices in the world, {} own", name, most.0, most.1));
        c.check(bound > 1.0, || format!("{}: the voices together reach {:.2} only: the bound is not tested", name, bound));
        // (not drowned: the own shot keeps a fifth of the scale, the whole is no whisper)
        c.check(shot.own as f64 * own_duck > 0.2 && sum / frames as f64 > 0.02, || format!("{}: the own shot at {:.2}, the mix at {:.3}", name, shot.own as f64 * own_duck, sum / frames as f64));
        let st = p.stats;
        c.note(&format!("16 figures {}: loudest {:.3}, mean {:.3}; the voices' gains would reach {:.2}, the world's master down to {:.2}, the own one's to {:.2}; up to {} + {} voices, {} started, {} gave way, {} left out", name, top, sum / frames as f64, bound, duck, own_duck, most.0, most.1, st.started, st.replaced, st.left_out));
    }
}

/// the two channels' power of a cue at a place, the listener at the origin looking along -Z
fn heard(cue: Cue, at: Option<Vec3>) -> (f64, f64) {
    let mut p = Player::new();
    let mut mix = MixTest::new();
    p.play(cue, at);
    p.update(DT, &Fight::new(0).view, Some(&mut mix));
    let out = mix.render(4800);
    let l: Vec<f32> = out.iter().step_by(2).copied().collect();
    let r: Vec<f32> = out.iter().skip(1).step_by(2).copied().collect();
    (power(&l), power(&r))
}

fn places(c: &mut Ctx) {
    for q in [Cue::Shot(0), Cue::Shot(3), Cue::Explosion, Cue::Step(0), Cue::Impact] {
        let at = |x: f64, z: f64| Some(Vec3::new(x, 1.65, z));
        let name = q.spec().name;
        let (l, r) = heard(q, at(-6.0, -2.0));
        c.check(l > 2.0 * r && l > 0.0, || format!("{} from the left: {:.4} left, {:.4} right", name, l, r));
        let (ml, mr) = heard(q, at(6.0, -2.0));
        c.check((ml - r).abs() < 1e-9 && (mr - l).abs() < 1e-9, || format!("{} from the right is not the mirror image: {:.4} {:.4}", name, ml, mr));
        let (fl, fr) = heard(q, at(0.0, -6.0));
        c.check((fl - fr).abs() < 1e-9, || format!("{} from ahead: {:.4} {:.4}", name, fl, fr));
        let far = heard(q, at(0.0, -18.0));
        c.check(far.0 < 0.6 * fl && far.0 > 0.0, || format!("{}: {:.4} at 18 m, {:.4} at 6 m", name, far.0, fl));
        let own = heard(q, None);
        c.check(own.0 == own.1 && own.0 > 0.0, || format!("{} at the own ear: {:.4} {:.4}", name, own.0, own.1));
    }
    // the pellets of one shot: one impact, one hit marker; two shots at two places are two
    let mut p = Player::new();
    let mut mix = MixTest::new();
    for k in 0..8 {
        p.play(Cue::Impact, Some(Vec3::new(0.1 * k as f64, 1.0, -8.0)));
        p.play(Cue::Hit, None);
    }
    p.update(DT, &Fight::new(0).view, Some(&mut mix));
    c.check(mix.voices() == 2 && p.stats.left_out == 14, || format!("eight pellets: {} voices", mix.voices()));
    p.play(Cue::Impact, Some(Vec3::new(6.0, 1.0, -8.0)));
    p.update(DT, &Fight::new(0).view, Some(&mut mix));
    c.check(mix.voices() == 3, || format!("an impact elsewhere: {} voices", mix.voices()));
    // nobody hears a step from 25 m, and no voice is spent on it
    let mut p = Player::new();
    let mut mix = MixTest::new();
    p.play(Cue::Step(0), Some(Vec3::new(0.0, 0.0, -25.0)));
    p.update(DT, &Fight::new(0).view, Some(&mut mix));
    c.check(mix.voices() == 0 && p.stats.left_out == 1, || format!("a step at 25 m: {} voices", mix.voices()));
}

fn muted(c: &mut Ctx) {
    let cases = [("all 0", (0, 100, 100), false, false), ("effects 0", (100, 0, 100), false, true), ("menu 0", (100, 100, 0), true, false), ("all on", (100, 100, 100), true, true)];
    for (name, (all, effects, menu), fx_on, menu_on) in cases {
        let vol = crate::sound::Volumes { all, effects, menu };
        for (what, cue, at, on) in [("a shot", Cue::Shot(0), None, fx_on), ("a shot over there", Cue::Shot(0), Some(Vec3::new(1.0, 1.0, -4.0)), fx_on), ("a click", Cue::Click, None, menu_on)] {
            let mut p = Player::new();
            p.vol = vol;
            p.keep = !on;
            let mut mix = MixTest::new();
            p.play(cue, at);
            p.update(DT, &Fight::new(0).view, Some(&mut mix));
            // (the voice that keeps the device open runs while effects are on: gain 0)
            let keeps = (p.keep && all > 0 && effects > 0) as usize;
            let voices = mix.voices();
            let zero = mix.render(4800).iter().all(|x| *x == 0.0);
            c.check(zero != on && voices == on as usize + keeps, || format!("{}: {} is {} with {} voices", name, what, if zero { "silent" } else { "heard" }, voices));
        }
    }
    // turned down while it plays: the next buffer is silent
    let mut p = Player::new();
    let mut mix = MixTest::new();
    p.play(Cue::Explosion, Some(Vec3::new(2.0, 0.0, -2.0)));
    p.play(Cue::Kill, None);
    p.update(DT, &Fight::new(0).view, Some(&mut mix));
    let before = peak(&mix.render(800));
    p.vol.all = 0;
    p.update(DT, &Fight::new(0).view, Some(&mut mix));
    let after = peak(&mix.render(800));
    c.check(before > 0.05 && after == 0.0, || format!("turned down: {} before, {} after", before, after));
    // no output: nothing is started, what played ends
    p.vol.all = 100;
    p.play(Cue::Kill, None);
    p.update(DT, &Fight::new(0).view, Some(&mut mix));
    p.play(Cue::Explosion, None);
    p.update(DT, &Fight::new(0).view, None);
    let silent = peak(&mix.render(800)) == 0.0 && mix.voices() == 0;
    c.check(silent && p.stats.started == 3, || format!("without an output: {} voices, {} started", mix.voices(), p.stats.started));
}

/// a mixer without a device
struct Refuse(u32);

impl Mixer for Refuse {
    fn play(&mut self, _s: &Sound, _l: f32, _r: f32) -> Result<Voice, AudioError> {
        self.0 += 1;
        Err(AudioError::Unavailable)
    }
}

fn device(c: &mut Ctx) {
    let mut p = Player::new();
    p.keep = true;
    let mut m = Refuse(0);
    let mut f = Fight::new(4);
    let mut tries = 0;
    for _ in 0..60 * 60 {
        f.frame(&mut p);
        let before = m.0;
        p.update(DT, &f.view, Some(&mut m));
        tries += (m.0 > before) as u32;
    }
    c.check((2..=5).contains(&tries) && p.stats.started == 0 && p.stats.own == 0, || format!("without a device: {} tries in a minute, {} started, {} voices", tries, p.stats.started, p.stats.own));
    // the device comes: the player plays again, and only what is new
    let mut mix = MixTest::new();
    let mut heard_at = None;
    for k in 0..60 * 61 {
        if k % 60 == 0 {
            p.play(Cue::Shot(0), None);
        }
        p.update(DT, &f.view, Some(&mut mix));
        if heard_at.is_none() && peak(&mix.render(800)) > 0.0 {
            heard_at = Some((k / 60, p.stats.own));
        }
    }
    c.check(heard_at.is_some_and(|(s, n)| s <= 60 && n == 1), || format!("the device came: {:?} (the second, the own voices)", heard_at));
    // a mixer that does not move (the browser before the first press): what should be over is dropped, never heard late
    let mut p = Player::new();
    let mut mix = MixTest::new();
    for k in 0..240 {
        if k < 120 {
            p.play(Cue::Shot(0), None);
        }
        p.update(DT, &f.view, Some(&mut mix));
    }
    let out = mix.render(800);
    c.check(peak(&out) == 0.0 && p.stats.own == 0, || format!("sounds of two seconds ago: {} in the mix, {} voices", peak(&out), p.stats.own));
}

// what these tests know of how a state packs its weapon
/// a standing state after `n` shots, fired in this tick or not
fn shot_state(fired: bool, n: u32) -> MoveState {
    let mut s = MoveState { flags: if fired { F_FIRED } else { 0 }, ..MoveState::at(Vec3::ZERO) };
    let mut g = Guns::full(W_SPARK);
    g.shots = n as u8;
    g.rounds[W_SPARK as usize] -= n;
    g.put(&mut s);
    s
}

/// the state reloads
fn reload_state(mut s: MoveState) -> MoveState {
    let mut g = s.guns();
    g.rounds[g.held as usize] = 0;
    g.busy = 50;
    g.put(&mut s);
    s
}

/// the weapon's pause `ticks` longer, if it has one now, rounds enough and is not reloading -> its counter of shots
fn nudge(s: &mut MoveState, ticks: u32) -> Option<u32> {
    let mut g = s.guns();
    let cool = &mut g.cool[g.held as usize];
    if g.busy > 0 || *cool == 0 {
        return None;
    }
    *cool += ticks;
    if g.ammo() <= 2 {
        return None;
    }
    g.put(s);
    Some(g.shots as u32)
}

/// a device that stands for three seconds in the middle of a fight and moves again
fn stands(c: &mut Ctx) {
    let mut p = Player::new();
    p.vol = crate::sound::Volumes { all: 100, effects: 100, menu: 100 };
    p.keep = true;
    let mut mix = MixTest::new();
    let mut f = Fight::new(16);
    f.scale = 0.25;
    let (mut top, mut back) = (0.0f32, None);
    for k in 0..10 * 60 {
        f.frame(&mut p);
        p.update(DT, &f.view, Some(&mut mix));
        if (180..360).contains(&k) {
            continue;
        }
        let x = peak(&mix.render(800));
        top = top.max(x);
        if k >= 360 && x > 0.02 && back.is_none() {
            back = Some(k - 360);
        }
    }
    c.check(top < CEILING as f32 + 0.002 && back.is_some_and(|b| b <= 75), || format!("a device that stood for 3 s: the loudest sample {}, sound again after {:?} frames", top, back));
}

/// the own shots among what was heard
fn own_shots(v: &[Heard]) -> usize {
    v.iter().filter(|h| matches!(h.cue, Cue::Shot(_)) && h.at.is_none()).count()
}

fn replay(c: &mut Ctx) {
    // by hand: the ears hear a shot by its number
    let mut e = Ears::default();
    let feed = |e: &mut Ears, v: &[(bool, u32)]| {
        for (f, n) in v {
            e.own_tick(&shot_state(*f, *n));
        }
        let k = own_shots(&e.cues);
        e.cues.clear();
        k
    };
    let n = feed(&mut e, &[(false, 0), (true, 1), (false, 1)]);
    c.check(n == 1, || format!("a shot: heard {} times", n));
    // a correction took it back and it comes two ticks later: the same shot
    let n = feed(&mut e, &[(false, 0), (true, 1), (false, 1)]);
    c.check(n == 0, || format!("the same shot after a correction: heard {} times more", n));
    // the server never had it: the next shot carries the same number, a weapon's pause later
    let late: Vec<(bool, u32)> = (0..SAME_SHOT).map(|_| (false, 0)).chain([(true, 1)]).collect();
    let n = feed(&mut e, &late);
    c.check(n == 1, || format!("a new shot of the same number: heard {} times", n));
    let n = feed(&mut e, &[(false, 1), (true, 2), (false, 2), (true, 3)]);
    c.check(n == 2, || format!("two shots: heard {} times", n));
    // a client that fires and walks over a network with delay while its server keeps changing its weapon's pause: every
    // correction replays shots and moves others into ticks to come
    let map = game1_core::map::werft();
    let mut p = Play::practice("Ohr", 0, map, 5);
    let (amap, _) = Controls::map();
    let mut input = Input::new(amap);
    input.set_require_lock(false);
    let mut rng = Rng::new(17);
    let mut now = 1_000_000u64;
    let mut heard = 0usize;
    let mut started = None;
    let frames = c.n(60 * 60);
    let shots_of = |p: &Play| match &p.conn {
        Conn::Local(l) => l.room_match().and_then(|m| m.figures().values().next().map(|f| f.state.shots())),
        Conn::Online(_) => None,
    };
    let (mut server, mut last, mut nudges, mut nudged) = (0u64, 0u8, 0u32, u32::MAX);
    for k in 0..frames + 120 {
        if k == 60 {
            if let Conn::Local(l) = &mut p.conn {
                l.set_weather(0, Weather { delay_us: 30_000, ..crate::local::LOCAL });
            }
            input.button(MOUSE_LEFT, true);
        }
        // (no shot in the last second: what is on the way arrives)
        if k == frames + 60 {
            input.button(MOUSE_LEFT, false);
        }
        if k > 60 && k < frames + 40 && rng.f() < 0.08 {
            if let Conn::Local(l) = &mut p.conn {
                if let Some(f) = l.room_match_mut().and_then(|m| m.figures_mut().values_mut().next()) {
                    // (each shot at most once: it comes 1 to 3 ticks later than the client thought)
                    if f.state.shots() as u32 != nudged {
                        if let Some(n) = nudge(&mut f.state, 1 + rng.below(3) as u32) {
                            nudged = n;
                            nudges += 1;
                        }
                    }
                }
            }
        }
        input.key(KC_D, k / 40 % 2 == 0);
        input.key(KC_A, k / 40 % 2 == 1);
        now += 16_666_667;
        let _ = p.frame(now, &mut input, true, 1.2);
        input.end_frame();
        heard += own_shots(&p.ears.cues);
        p.ears.cues.clear();
        if let Some(n) = shots_of(&p) {
            if started.is_none() {
                started = Some(k);
                last = n;
            }
            server += n.wrapping_sub(last) as u64;
            last = n;
        }
    }
    let fixed = p.client().predictor().stats().mismatches;
    c.check(fixed as usize > frames / 60 && server as usize > frames / 14, || format!("the session: {} corrections, {} shots on the server", fixed, server));
    c.check(heard as u64 == server, || format!("{} shots of the server, {} heard ({} corrections, {} nudges)", server, heard, fixed, nudges));
    c.note(&format!("{} shots under {} corrections, each heard once", server, fixed));
}

/// the steps heard per second of a figure that runs along with these buttons, and their volume
fn steps(buttons: u16, forward: bool) -> (f64, f32) {
    let map = game1_core::map::werft();
    let mover = Mover::default();
    let mut e = Ears::default();
    let mut s = MoveState::at(map.spawns[0].feet);
    let yaw = game::net::quant::angle_q(map.spawns[0].yaw);
    let (mut n, mut vol) = (0, 0.0f32);
    for k in 0..180 {
        // (one second forth, one back: inside the yard)
        let z = if forward { if k / 60 % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 };
        s = mover.step(&map.world, &s, &NetInput { buttons, move_x: 0, move_z: axis_q(z), yaw, pitch: 0, view: 0 }, DT);
        e.own_tick(&s);
        for h in e.cues.drain(..) {
            if matches!(h.cue, Cue::Step(_)) {
                n += 1;
                vol = vol.max(h.volume);
            }
        }
    }
    (n as f64 / 3.0, vol)
}

fn weapons(c: &mut Ctx) {
    let map = game1_core::map::werft();
    // alone: each weapon by its key and one shot
    let mut p = Play::practice("Ohr", 0, map.clone(), 6);
    let mut input = Input::new(Controls::map().0);
    input.set_require_lock(false);
    let mut now = 1_000_000u64;
    let mut run = |p: &mut Play, input: &mut Input, frames: usize, seen: &mut Vec<Heard>| {
        for _ in 0..frames {
            now += 16_666_667;
            let _ = p.frame(now, input, true, 1.2);
            input.end_frame();
            seen.append(&mut p.ears.cues);
            p.fx.clear();
        }
    };
    let mut seen = Vec::new();
    run(&mut p, &mut input, 120, &mut seen);
    for (w, key) in [(W_SCATTER, KC_2), (W_LAUNCHER, KC_3), (W_RIFLE, KC_4), (W_SPARK, KC_1)] {
        seen.clear();
        input.key(key, true);
        run(&mut p, &mut input, 2, &mut seen);
        input.key(key, false);
        run(&mut p, &mut input, 40, &mut seen);
        input.button(MOUSE_LEFT, true);
        run(&mut p, &mut input, 2, &mut seen);
        input.button(MOUSE_LEFT, false);
        run(&mut p, &mut input, 260, &mut seen);
        let n = |f: &dyn Fn(&Heard) -> bool| seen.iter().filter(|h| f(h)).count();
        let (switch, shot, other) = (n(&|h| h.cue == Cue::Switch), n(&|h| h.cue == Cue::Shot(w) && h.at.is_none()), n(&|h| matches!(h.cue, Cue::Shot(_))));
        let (burst, impact) = (n(&|h| h.cue == Cue::Explosion && h.at.is_some()), n(&|h| h.cue == Cue::Impact && h.at.is_some()));
        let shell = w == W_LAUNCHER;
        let rays = match w {
            W_LAUNCHER => 0..=0,
            W_SCATTER => 1..=PELLETS,
            _ => 1..=1,
        };
        c.check(switch == 1 && shot == 1 && other == 1 && burst == shell as usize && rays.contains(&impact), || {
            format!("{}: {} switches, {} shots ({} of any weapon), {} bursts, {} impacts", gun_of(w).name, switch, shot, other, burst, impact)
        });
    }
    // among bots: what the picture shows of their weapons is heard, in the same frame, at the same place
    let mut p = Play::practice("Ohr", 7, map, 7);
    let mut input = Input::new(Controls::map().0);
    let (mut shots, mut bursts, mut wrong) = ([0usize; WEAPONS], 0usize, 0usize);
    let mut now = 1_000_000u64;
    for _ in 0..c.n(60 * 60) {
        now += 16_666_667;
        let _ = p.frame(now, &mut input, false, 1.2);
        input.end_frame();
        let cues: Vec<Heard> = p.ears.cues.drain(..).collect();
        for fx in p.fx.drain(..) {
            let want = match fx {
                Fx::Muzzle { at, weapon, .. } => {
                    shots[weapon as usize & 3] += 1;
                    (Cue::Shot(weapon), at)
                }
                Fx::Burst { at } => {
                    bursts += 1;
                    (Cue::Explosion, at)
                }
                _ => continue,
            };
            wrong += (cues.iter().filter(|h| h.cue == want.0 && h.at == Some(want.1)).count() != 1) as usize;
        }
    }
    c.check(wrong == 0 && shots.iter().all(|n| *n > 0) && bursts > 0, || format!("among bots: {} effects without their one sound, shots {:?}, {} bursts", wrong, shots, bursts));
    c.note(&format!("among bots: {:?} shots of the four weapons and {} bursts, each with its sound", shots, bursts));
}

fn feet(c: &mut Ctx) {
    let (run, vol) = steps(0, true);
    c.check((2.5..5.0).contains(&run) && vol > 0.8, || format!("running: {:.1} steps a second at {:.2}", run, vol));
    for (name, b, go) in [("walking", BTN_WALK, true), ("crouching", BTN_CROUCH, true), ("standing", 0, false)] {
        let (n, _) = steps(b, go);
        c.check(n == 0.0, || format!("{}: {:.1} steps a second", name, n));
    }
    // another figure: a step each half turn of its walk cycle, at its place; jump, landing, reload and return too
    let mut e = Ears::default();
    let fast = MoveState { vel: [9 * 1024, 0, 0], flags: 2, ..MoveState::at(Vec3::ZERO) };
    for k in 0..60 {
        e.other(3, &fast, Vec3::new(k as f64 * 0.15, 0.0, 0.0), k as f64 * 0.33);
    }
    let v: Vec<Heard> = e.cues.drain(..).collect();
    c.check(v.len() == 6 && v.iter().all(|h| matches!(h.cue, Cue::Step(_)) && h.at.is_some()), || format!("another figure running: {:?}", v.len()));
    let quiet = MoveState { flags: 2 | (BTN_WALK as u32) << 16, ..fast };
    for k in 0..60 {
        e.other(3, &quiet, Vec3::ZERO, 20.0 + k as f64 * 0.33);
    }
    c.check(e.cues.is_empty(), || format!("another figure walking: {:?}", e.cues));
    // (crouched at full speed, as right after a jump)
    let low = MoveState { flags: 2 | 1, ..fast };
    for k in 0..60 {
        e.other(3, &low, Vec3::ZERO, 60.0 + k as f64 * 0.33);
    }
    c.check(e.cues.is_empty(), || format!("another figure crouched: {:?}", e.cues));
    let air = |vy: i32| MoveState { vel: [0, vy * 1024, 0], flags: 0, ..fast };
    let stand = MoveState { vel: [0; 3], flags: 2, ..fast };
    let empty = reload_state(stand);
    for s in [stand, air(6), air(-6), stand, empty, stand, stand.killed(), stand] {
        e.other(3, &s, Vec3::ZERO, 0.0);
    }
    let got: Vec<Cue> = e.cues.iter().map(|h| h.cue).collect();
    c.check(got == vec![Cue::Jump, Cue::Land, Cue::ReloadStart, Cue::ReloadEnd, Cue::Spawn], || format!("another figure: {:?}", got));
    c.note(&format!("running {:.1} steps a second, walking, crouching and standing none", run));
}
