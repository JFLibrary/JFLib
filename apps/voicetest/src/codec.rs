// codec -- the codec's tests: its size, what is left of speech at three rates, what losses do, the tables, hostile
// bytes; --bench and --wav

use alloc::format;
use alloc::vec::Vec;

use voice::FRAME;
use voice::codec::{Codec, DELAY, MAX_BYTES, MIN_BYTES};

use crate::measure::{distance, likeness, rms, snr};
use crate::{Noise, T, out, voices};

/// speech through the codec; lost(i): packet i is missing.  Lined up with the original
fn through(codec: &Codec, x: &[f32], bytes: usize, mut lost: impl FnMut(usize) -> bool) -> Vec<f32> {
    let (mut e, mut d) = (codec.encoder(bytes), codec.decoder());
    let mut y = Vec::with_capacity(x.len() + FRAME);
    let mut frame = [0.0f32; FRAME];
    for (i, f) in x.as_chunks::<FRAME>().0.iter().enumerate() {
        let p = e.encode(f);
        if lost(i) {
            d.conceal(&mut frame);
        } else {
            d.decode(&p, &mut frame);
        }
        y.extend_from_slice(&frame);
    }
    y.drain(..DELAY);
    y
}

/// every nth of a hundred packets is missing
fn percent(n: u32) -> impl FnMut(usize) -> bool {
    let mut r = Noise::new(3 + n);
    move |_| r.below(100) < n
}

/// the checksum of the distributions (docs/VOICECHAT.md): another one is another bit stream
const FINGERPRINT: u32 = 0x301c_b529;

pub fn run(t: &mut T) {
    let codec = Codec::new();
    t.check(codec.fingerprint() == FINGERPRINT, &format!("codec: the tables are those of version 1 ({:#010x})", codec.fingerprint()));
    let voices = voices();
    sizes(t, &codec, &voices[0].1);
    for (name, x) in &voices {
        for (bytes, like, far, noise) in [(80, 0.97f32, 2.0f32, 11.0f32), (60, 0.95, 2.5, 8.5), (40, 0.92, 3.5, 5.0)] {
            let y = through(&codec, x, bytes, |_| false);
            let (l, d, s) = (likeness(x, &y), distance(x, &y), snr(x, &y));
            t.check(l > like && d < far && s > noise, &format!("codec: {name}, {} kbit/s: likeness {l:.3}, spectra {d:.2} dB apart, {s:.1} dB over the noise", bytes * 8 / 20));
        }
        for (n, least) in [(5u32, 0.88f32), (10, 0.82), (20, 0.70)] {
            let covered = likeness(x, &through(&codec, x, 60, percent(n)));
            let mut holes = through(&codec, x, 60, |_| false);
            let mut lost = percent(n);
            for (i, f) in holes.chunks_mut(FRAME).enumerate() {
                if lost(i) {
                    f.fill(0.0);
                }
            }
            let holes = likeness(x, &holes);
            t.check(covered > least && covered > holes, &format!("codec: {name}, {n} % lost: likeness {covered:.3} (silence instead: {holes:.3})"));
        }
    }
    let x = &voices[0].1;
    let y = through(&codec, x, 60, |i| (40..70).contains(&i));
    let gone = rms(&y[48 * FRAME..68 * FRAME]);
    let back = likeness(&x[72 * FRAME..], &y[72 * FRAME..]);
    t.check(gone < 0.001 && back > 0.95, &format!("codec: 30 packets lost in a row fade out ({gone:.5}), the next ones are heard as before ({back:.3})"));
    let again = through(&codec, x, 60, percent(10));
    let same = through(&codec, x, 60, percent(10)).iter().zip(&again).all(|(a, b)| a.to_bits() == b.to_bits());
    t.check(same, "codec: the same packets give the same samples");
    let silence = through(&codec, &alloc::vec![0.0; 100 * FRAME], 60, |_| false);
    t.check(rms(&silence) < 1.0e-5, "codec: silence stays silent");
    hostile(t, &codec);
}

fn sizes(t: &mut T, codec: &Codec, x: &[f32]) {
    for bytes in [MIN_BYTES, 33, 60, MAX_BYTES] {
        let mut e = codec.encoder(bytes);
        let ok = x.as_chunks::<FRAME>().0.iter().all(|f| e.encode(f).len() == bytes);
        t.check(ok && e.bytes() == bytes, &format!("codec: every packet has {bytes} bytes"));
    }
    t.check(codec.encoder(0).bytes() == MIN_BYTES && codec.encoder(1000).bytes() == MAX_BYTES, "codec: sizes out of range are cut to it");
    // samples no microphone gives
    let (mut e, mut d, mut y) = (codec.encoder(60), codec.decoder(), [0.0f32; FRAME]);
    let ok = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e30, f32::MIN_POSITIVE].iter().all(|bad| {
        let p = e.encode(&[*bad; FRAME]);
        p.len() == 60 && d.decode(&p, &mut y) && y.iter().all(|v| v.is_finite())
    });
    t.check(ok, "codec: NaN, infinity and overload are encoded as sound");
}

/// bytes from strangers: random ones, damaged packets, every length
fn hostile(t: &mut T, codec: &Codec) {
    let mut r = Noise::new(99);
    let mut d = codec.decoder();
    let mut y = [0.0f32; FRAME];
    let (mut tame, mut taken) = (true, 0);
    let n = if t.quick { 2000 } else { 20_000 };
    let mut e = codec.encoder(60);
    for k in 0..n {
        let mut p = match k % 4 {
            0 => r.bytes(60),
            1 => {
                let n = r.below(200) as usize;
                r.bytes(n)
            }
            _ => {
                let hiss: [f32; FRAME] = core::array::from_fn(|_| 0.3 * r.gauss());
                let mut p = e.encode(&hiss);
                for _ in 0..r.below(4) {
                    let i = r.below(p.len() as u32) as usize;
                    p[i] ^= 1 << r.below(8);
                }
                p
            }
        };
        if let Some(b) = p.first_mut().filter(|_| k % 3 == 0) {
            *b &= 0x7F; // (the version's bit)
        }
        taken += d.decode(&p, &mut y) as u32;
        tame &= y.iter().all(|v| v.is_finite() && v.abs() <= 1.5);
    }
    t.check(tame, &format!("codec: {n} made-up and damaged packets give finite samples within 1.5 ({taken} were taken for packets)"));
    t.check(!d.decode(&[], &mut y) && !d.decode(&[0x80; 60], &mut y), "codec: no bytes and a later version are no packet");
}

/// the median of what f costs (microseconds): 200 times ten calls
pub fn cost(mut f: impl FnMut(usize)) -> f64 {
    let mut v: Vec<u64> = (0..200)
        .map(|i| {
            let from = plat::time_us();
            (0..10).for_each(|k| f(i * 10 + k));
            plat::time_us() - from
        })
        .collect();
    v.sort_unstable();
    v[100] as f64 / 10.0
}

pub fn bench() {
    let codec = Codec::new();
    let x = &voices()[0].1;
    let frames = x.as_chunks::<FRAME>().0;
    let (mut e, mut d, mut y) = (codec.encoder(60), codec.decoder(), [0.0f32; FRAME]);
    let packets: Vec<Vec<u8>> = frames.iter().map(|f| e.encode(f)).collect();
    let encode = cost(|i| {
        e.encode(&frames[i % frames.len()]);
    });
    let decode = cost(|i| {
        d.decode(&packets[i % packets.len()], &mut y);
    });
    let both = cost(|i| {
        d.decode(&packets[i % packets.len()], &mut y);
        d.conceal(&mut y);
    });
    let tables = cost(|_| {
        core::hint::black_box(Codec::new());
    });
    out(&format!("codec, 20 ms at 24 kbit/s: encode {encode:.1} us, decode {decode:.1} us, cover a loss {:.1} us; the tables, once, {tables:.0} us\n", both - decode));
}

/// the voices as files, for ears
pub fn wav(dir: &str) -> i32 {
    let codec = Codec::new();
    for (name, x) in voices() {
        let save = |what: &str, v: Vec<f32>| {
            let wav = plat::audio::Sound::new(voice::RATE, 1, v).map(|s| s.to_wav());
            let file = format!("{dir}/{name} {what}.wav");
            let ok = wav.is_ok_and(|w| plat::write_file(&file, &w));
            out(&format!("{} {file}\n", if ok { "wrote" } else { "cannot write" }));
        };
        save("0 original", x.clone());
        for bytes in [80, 60, 40] {
            save(&format!("{} kbit", bytes * 8 / 20), through(&codec, &x, bytes, |_| false));
        }
        save("24 kbit, 10 % lost", through(&codec, &x, 60, percent(10)));
    }
    0
}
