// front -- the microphone's side: speech is told from noise, quiet and loud voices come out alike, rumble goes

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use voice::FRAME;
use voice::front::{Front, FrontConfig, Heard};

use crate::measure::rms;
use crate::{Noise, T, say};

fn each(front: &mut Front, x: &[f32]) -> Vec<(Heard, [f32; FRAME])> {
    let frames = x.as_chunks::<FRAME>().0.iter();
    frames.map(|f| {
        let mut f = *f;
        (front.run(&mut f), f)
    })
    .collect()
}

pub fn run(t: &mut T) {
    for (gain, room) in [(1.0f32, 0.0005f32), (0.1, 0.0005), (0.5, 0.01)] {
        let talk = say::say(&say::MAN, say::HELLO);
        let mut x = vec![0.0f32; 16_000];
        x.extend(talk.iter().map(|v| v * gain));
        x.extend(vec![0.0f32; 24_000]);
        let mut noise = Noise::new(4);
        x.iter_mut().for_each(|v| *v += room * noise.gauss());
        let heard = each(&mut Front::new(FrontConfig::DEFAULT), &x);
        let end = 50 + talk.len() / FRAME;
        let on = |from: usize, to: usize| heard[from..to].iter().filter(|h| h.0.speech).count();
        let (early, during, late) = (on(0, 50), on(50, end), on(end + 20, heard.len()));
        let ok = early <= 2 && late <= 2 && during * 100 > 80 * (end - 50);
        t.check(ok, &format!("front: speech at {gain}, noise at {room}: {during} of {} frames, {early} before, {late} after", end - 50));
    }
    // three voices of different loudness, each after a while
    let mut levels = Vec::new();
    for gain in [0.06f32, 0.3, 1.0] {
        let mut front = Front::new(FrontConfig::DEFAULT);
        let x: Vec<f32> = say::say(&say::MAN, say::HELLO).iter().map(|v| v * gain).collect();
        (0..3).for_each(|_| drop(each(&mut front, &x)));
        let loud: Vec<f32> = each(&mut front, &x).iter().filter(|h| h.0.speech && h.0.output_db > -40.0).map(|h| h.0.output_db).collect();
        // (NaN, no speech at all, is less than nothing: min and max pass over it)
        t.check(!loud.is_empty(), &format!("front: a voice at {gain} is speech ({} frames)", loud.len()));
        levels.push(loud.iter().sum::<f32>() / loud.len().max(1) as f32);
    }
    let (lo, hi) = (levels.iter().fold(0.0f32, |m, v| m.min(*v)), levels.iter().fold(-99.0f32, |m, v| m.max(*v)));
    t.check(hi - lo < 4.0 && hi < -14.0 && lo > -32.0, &format!("front: voices 24 dB apart come out at {lo:.1} to {hi:.1} dB"));
    let mut front = Front::new(FrontConfig { auto_gain: false, ..FrontConfig::DEFAULT });
    let tone = |hz: f64| -> Vec<f32> { (0..16_000).map(|i| (0.5 * rt::x87::sin(core::f64::consts::TAU * hz * i as f64 / 16_000.0)) as f32).collect() };
    let left = |front: &mut Front, hz: f64| rms(&each(front, &tone(hz)).last().map_or([1.0; FRAME], |h| h.1));
    let (rumble, kept) = (left(&mut front, 30.0), left(&mut front, 300.0));
    t.check(rumble < 0.01 && (kept - 0.354).abs() < 0.02, &format!("front: 30 Hz goes ({rumble:.4} of 0.354), 300 Hz stays ({kept:.3})"));
    let mut odd = [f32::NAN; FRAME];
    odd[1] = 1.0e30;
    front.run(&mut odd);
    t.check(odd.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "front: NaN and overload come out as sound");
    // settings that are no number (the app may change them at any time): no panic, and nothing stays NaN after them
    let mut front = Front::new(FrontConfig::DEFAULT);
    let talk = say::say(&say::MAN, say::HELLO);
    front.config = FrontConfig { gain_db: f32::NAN, target_db: f32::NAN, max_gain_db: f32::NAN, ..FrontConfig::DEFAULT };
    let during = each(&mut front, &talk);
    front.config = FrontConfig::DEFAULT;
    let after = each(&mut front, &talk);
    let sane = |v: &[(Heard, [f32; FRAME])]| v.iter().all(|h| h.0.gain_db.is_finite() && h.1.iter().all(|s| s.is_finite()));
    t.check(sane(&during) && sane(&after) && rms(&after.last().map_or([0.0; FRAME], |h| h.1)) > 0.0, "front: settings that are no number count as the defaults");
    // gains go from block to block in a ramp, also where the output is shorter than the voice, or there is none
    let mut ramp = voice::mix::Ramp::default();
    ramp.add(&[1.0], 0.0, 0.0, &mut [0.0; 2]);
    let mut short = [0.0f32; 4];
    ramp.add(&[1.0; 4], 1.0, 1.0, &mut short);
    let mut none = [0.0f32; 0];
    ramp.add(&[1.0; 4], 0.0, 0.0, &mut none);
    let mut next = [0.0f32; 4];
    ramp.add(&[1.0; 2], 1.0, 1.0, &mut next);
    t.check(short == [0.5, 0.5, 1.0, 1.0] && next == [1.0; 4], &format!("front: a voice's gain goes on where the last block ended ({short:?}, {next:?})"));
    let mut huge = [0.0f32; 2];
    huge[0] = f32::MAX;
    huge[1] = -1.0e38;
    voice::mix::finish(&mut huge);
    t.check(huge[0] > 0.99 && huge[0] <= 1.0 && huge[1] < -0.99 && huge[1] >= -1.0, &format!("front: the limit of the mix bends huge numbers too ({:?})", huge));
}
