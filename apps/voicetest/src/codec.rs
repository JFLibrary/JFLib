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

/// the checksum of the distributions and of the table that picks one (docs/VOICECHAT.md): another one is another bit
/// stream
const FINGERPRINT: u32 = 0x7bf7_b7d0;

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
            // (lined up, frame i is the end of what packet i gave and the beginning of what packet i + 1 gave; most of
            // it is the later one's)
            let mut lost = percent(n);
            lost(0);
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
    leaps(t, &codec);
}

/// where the codec's 22 bands begin (codec.rs EDGES)
const EDGES: [usize; 23] = [0, 4, 8, 12, 16, 20, 24, 28, 32, 38, 44, 52, 60, 70, 82, 96, 112, 130, 152, 178, 208, 244, 300];

/// sound whose spectrum leaps up and down from band to band: in each frame one coefficient of every second band (at a
/// place and with a sign of chance, so that nothing predicts it along the frequency), none in the others, put together
/// from the lapped cosine transform's basis (transform.rs).  At 20 bytes the levels alone need more than the packet
/// (21 steps of 15: 268 bits of 160): the packets have to be whole all the same, with the bands' levels coarser.  Each
/// decoded frame is taken apart with the same basis: every band of the second kind stays below its neighbour
fn leaps(t: &mut T, codec: &Codec) {
    use core::f64::consts::PI;
    use rt::x87::{cos, sin};
    const N: usize = FRAME;
    let frames = 40;
    let scale = rt::fx::sqrtd(2.0 / N as f64);
    let basis: Vec<Vec<f32>> = (0..N)
        .map(|k| (0..2 * N).map(|n| (sin(PI * (n as f64 + 0.5) / (2 * N) as f64) * scale * cos(PI / N as f64 * (n as f64 + 0.5 + N as f64 / 2.0) * (k as f64 + 0.5))) as f32).collect())
        .collect();
    let mut x = alloc::vec![0.0f32; (frames + 1) * N];
    let mut r = Noise::new(31);
    for f in 0..frames {
        for b in (0..22).step_by(2) {
            let width = EDGES[b + 1] - EDGES[b];
            let k = EDGES[b] + r.below(width as u32) as usize;
            let a = rt::fx::sqrt(width as f32) / 64.0 * if r.below(2) == 0 { 1.0 } else { -1.0 };
            for (v, p) in x[f * N..(f + 2) * N].iter_mut().zip(&basis[k]) {
                *v += a * p;
            }
        }
    }
    let x = &x[N..frames * N];
    let (mut e, mut d, mut y) = (codec.encoder(MIN_BYTES), codec.decoder(), [0.0f32; FRAME]);
    let mut out = Vec::new();
    for f in x.as_chunks::<FRAME>().0 {
        d.decode(&e.encode(f), &mut y);
        out.extend_from_slice(&y);
    }
    out.drain(..DELAY);
    // the bands of frame i, from what was decoded: (i - 1) N .. (i + 1) N
    let (mut apart, mut frames_seen) = (true, 0);
    for i in 2..out.len() / N - 1 {
        let block = &out[(i - 1) * N..(i + 1) * N];
        let energy = |b: usize| -> f32 { (EDGES[b]..EDGES[b + 1]).map(|k| block.iter().zip(&basis[k]).map(|(s, p)| s * p).sum::<f32>()).map(|c| c * c).sum::<f32>() / (EDGES[b + 1] - EDGES[b]) as f32 };
        apart &= (0..22).step_by(2).all(|b| energy(b) > 4.0 * energy(b + 1));
        frames_seen += 1;
    }
    t.check(apart && frames_seen > 30, &format!("codec: a spectrum that leaps from band to band, 8 kbit/s: the packets are whole, every band keeps its place ({frames_seen} frames)"));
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

/// the voices as files, for ears; how many could not be written
pub fn wav(dir: &str) -> i32 {
    let codec = Codec::new();
    let mut failed = 0;
    for (name, x) in voices() {
        let mut save = |what: &str, v: Vec<f32>| {
            let wav = plat::audio::Sound::new(voice::RATE, 1, v).map(|s| s.to_wav());
            let file = format!("{dir}/{name} {what}.wav");
            let ok = wav.is_ok_and(|w| plat::write_file(&file, &w));
            failed += !ok as i32;
            out(&format!("{} {file}\n", if ok { "wrote" } else { "cannot write" }));
        };
        save("0 original", x.clone());
        for bytes in [80, 60, 40] {
            save(&format!("{} kbit", bytes * 8 / 20), through(&codec, &x, bytes, |_| false));
        }
        save("24 kbit, 10 % lost", through(&codec, &x, 60, percent(10)));
    }
    failed
}
