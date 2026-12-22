// voicetest -- the voice chat's tests (lib/voice, docs/VOICECHAT.md): no microphone, no loudspeaker, speech is
// synthetic (say.rs); exit code = failures
//
//   voicetest --check [--quick]     every group (tests/check.uis)
//   voicetest --test NAME           one group: codec front jitter relay chat net
//   voicetest --bench               what a frame costs to encode, decode and cover, a relay's round
//   voicetest --wav DIR             (by hand, for ears) the test voices as WAV files: as they are, after the codec
//                                   at three rates, with a tenth of the packets lost
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

mod chat;
mod codec;
mod front;
mod jitter;
mod measure;
mod net;
mod relay;
mod say;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

pub fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
}

pub struct T {
    passes: u32,
    fails: u32,
    /// a tenth of the long loops
    pub quick: bool,
}

impl T {
    pub fn check(&mut self, ok: bool, name: &str) {
        (self.passes, self.fails) = (self.passes + ok as u32, self.fails + !ok as u32);
        out(&format!("{} {name}\n", if ok { "PASS" } else { "FAIL" }));
    }

    pub fn info(&self, s: &str) {
        out(&format!("  {s}\n"));
    }
}

/// the same numbers on every target
#[derive(Clone)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Noise {
        Noise(seed.wrapping_mul(0x9E37_79B1) | 1)
    }

    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0.wrapping_mul(0x9E37_79B1)
    }

    pub fn below(&mut self, n: u32) -> u32 {
        (self.next() as u64 * n as u64 >> 32) as u32
    }

    pub fn even(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (2.0 / 16_777_216.0) - 1.0
    }

    /// about Gaussian, variance 1
    pub fn gauss(&mut self) -> f32 {
        (0..6).map(|_| self.even()).sum::<f32>() * core::f32::consts::FRAC_1_SQRT_2
    }

    pub fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| (self.next() >> 24) as u8).collect()
    }
}

/// the test voices: (name, 16 kHz samples), three sentences each with a little noise of the room
pub fn voices() -> Vec<(&'static str, Vec<f32>)> {
    let mut noise = Noise::new(17);
    [("man", say::MAN, 0.0008f32), ("woman", say::WOMAN, 0.0008), ("hoarse", say::HOARSE, 0.0008), ("man in noise", say::MAN, 0.012)]
        .into_iter()
        .map(|(name, who, room)| {
            let mut v = Vec::new();
            for text in [say::HELLO, say::MORNING, say::CATS] {
                v.extend(say::say(&who, text));
            }
            v.iter_mut().for_each(|x| *x += room * noise.gauss());
            (name, v)
        })
        .collect()
}

type Group = (&'static str, fn(&mut T));

const GROUPS: &[Group] = &[
    ("codec", codec::run),
    ("front", front::run),
    ("jitter", jitter::run),
    ("relay", relay::run),
    ("chat", chat::run),
    ("net", net::run),
];

fn voicetest() -> i32 {
    let flag = |name: &str| plat::args().iter().any(|a| a == name);
    let mut t = T { passes: 0, fails: 0, quick: flag("--quick") };
    if flag("--bench") {
        codec::bench();
        relay::bench();
        return 0;
    }
    if let Some(dir) = plat::arg_value("--wav") {
        return codec::wav(&dir);
    }
    let only: Option<String> = plat::arg_value("--test");
    let known = only.as_deref().is_none_or(|o| GROUPS.iter().any(|g| g.0 == o));
    if only.is_none() && !flag("--check") || !known {
        out("usage: voicetest --check [--quick] | --test codec|front|jitter|relay|chat|net | --bench | --wav DIR\n");
        return 2;
    }
    for (name, run) in GROUPS.iter().filter(|g| only.as_deref().is_none_or(|o| o == g.0)) {
        let before = t.passes + t.fails;
        run(&mut t);
        t.info(&format!("{name}: {} checks", t.passes + t.fails - before));
    }
    out(&format!("voicetest: {} passed, {} failure(s)\n", t.passes, t.fails));
    t.fails as i32
}

rt::main!(voicetest());
