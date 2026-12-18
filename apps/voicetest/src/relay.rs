// relay -- the server's side: who gets what, limits, clients that lie

use alloc::format;
use alloc::vec::Vec;

use voice::codec::MAX_BYTES;
use voice::{Everyone, Hearing, Message, Relay, RelayConfig, TAG};

use crate::{Noise, T, codec, out};

const MS: u64 = 1_000_000;

/// what a client sends to speak (docs/VOICECHAT.md): channel, marks, seq, then the codec's packet
pub fn say(channel: u8, seq: u16, bytes: usize) -> Vec<u8> {
    let s = seq.to_le_bytes();
    let mut v = alloc::vec![TAG, 1, channel, s[0], s[1]];
    v.resize(5 + bytes, seq as u8);
    v
}

/// what a client sends to choose what it hears
fn hear(channels: u64, muted: &[u16]) -> Vec<u8> {
    let mut v = alloc::vec![TAG, 2];
    v.extend(channels.to_le_bytes());
    v.extend(muted.iter().flat_map(|p| p.to_le_bytes()));
    v
}

/// everything that goes out now
fn flush(r: &mut Relay) -> Vec<Message> {
    core::iter::from_fn(|| r.take_out()).collect()
}

/// the voices in a message: (peer, volume, channel, seq)
fn voices(m: &Message) -> Vec<(u16, u8, u8, u16)> {
    let mut v = Vec::new();
    let mut b = if m.data[..2] == [TAG, 3] { &m.data[2..] } else { &[] };
    while let [n, p0, p1, volume, channel, s0, s1, rest @ ..] = b {
        v.push((u16::from_le_bytes([*p0, *p1]), *volume, *channel, u16::from_le_bytes([*s0, *s1])));
        b = &rest[*n as usize..];
    }
    v
}

/// who got a voice: the connections
fn to(out: &[Message]) -> Vec<u32> {
    out.iter().filter(|m| !voices(m).is_empty()).map(|m| m.conn).collect()
}

/// a relay with these (conn, peer, room), what it says at the beginning thrown away
fn relay(cfg: RelayConfig, members: &[(u32, u16, u64)]) -> Relay {
    let mut r = Relay::new(cfg);
    members.iter().for_each(|&(conn, peer, room)| r.join(conn, peer, room, true));
    flush(&mut r);
    r
}

pub fn run(t: &mut T) {
    let mut r = Relay::new(RelayConfig::DEFAULT);
    r.join(10, 1, 0, true);
    r.join(11, 2, 0, false);
    let hello = flush(&mut r);
    let ok = hello.len() == 2 && hello.iter().all(|m| m.reliable) && hello[0].data == [TAG, 4, 0x80] && hello[1].data == [TAG, 4, 0x82];
    t.check(ok, "relay: who joins is told how it stands, without encryption: no voice");
    r.join(10, 1, 0, true);
    t.check(r.take_out().is_none(), "relay: joining the same room again changes nothing");

    // rooms, channels, mutes
    let mut r = relay(RelayConfig::DEFAULT, &[(10, 1, 0), (11, 2, 0), (12, 3, 0), (20, 4, 7)]);
    t.check(r.message(10, &say(5, 0, 60), 0, &mut Everyone), "relay: a voice message is taken");
    let o = flush(&mut r);
    t.check(to(&o) == [11, 12] && o.iter().all(|m| !m.reliable && voices(m) == [(1, 255, 5, 0)]), "relay: everybody else in the room hears it, the other room and the speaker do not");
    r.message(11, &hear(!(1 << 5), &[]), MS, &mut Everyone);
    r.message(12, &hear(u64::MAX, &[1, 9]), MS, &mut Everyone);
    r.message(10, &say(5, 1, 60), 20 * MS, &mut Everyone);
    r.message(10, &say(6, 2, 60), 20 * MS, &mut Everyone);
    let o = flush(&mut r);
    t.check(o.len() == 1 && o[0].conn == 11 && voices(&o[0]) == [(1, 255, 6, 2)], "relay: a channel not listened to and a muted peer are not sent");
    r.mute(10, true);
    r.message(10, &say(6, 3, 60), 40 * MS, &mut Everyone);
    let o = flush(&mut r);
    t.check(o.len() == 1 && o[0].conn == 10 && o[0].data == [TAG, 4, 1] && !r.speaking(10, 900 * MS), "relay: whom the server mutes is told, and nobody hears it");
    r.mute(10, false);
    r.message(10, &say(6, 4, 60), 60 * MS, &mut Everyone);
    t.check(to(&flush(&mut r)) == [11] && r.speaking(10, 100 * MS) && !r.speaking(10, 300 * MS), "relay: ... until it is unmuted; speaking() follows");
    r.join(12, 3, 7, true); // another room
    r.message(20, &say(0, 0, 60), 80 * MS, &mut Everyone);
    let o = flush(&mut r);
    t.check(o[0].data == [TAG, 4, 0x80] && to(&o) == [12], "relay: a new room: told, what it wanted to hear forgotten, heard there");
    r.leave(12);
    r.message(20, &say(0, 1, 60), 100 * MS, &mut Everyone);
    t.check(flush(&mut r).is_empty() && !r.message(20, &[4, 1, 2], 0, &mut Everyone) && r.message(99, &say(0, 0, 60), 0, &mut Everyone), "relay: nobody left to hear; the app's own message is not taken");

    rules(t);
    limits(t);
    hostile(t);
}

/// the app's word: who may speak where, how loud
fn rules(t: &mut T) {
    struct Rules;
    impl Hearing for Rules {
        fn may_speak(&mut self, speaker: u16, channel: u8) -> bool {
            channel != 1 || speaker == 1
        }

        fn volume(&mut self, speaker: u16, listener: u16, _channel: u8) -> f32 {
            match speaker.abs_diff(listener) {
                1 => 0.5,
                2 => 0.001,
                _ => f32::NAN,
            }
        }
    }
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0), (3, 3, 0), (4, 4, 0)]);
    r.message(2, &say(1, 0, 60), 0, &mut Rules);
    t.check(flush(&mut r).is_empty() && r.stats.refused == 1, "relay: Hearing::may_speak refuses a channel");
    r.message(1, &say(1, 0, 60), 0, &mut Rules);
    let o = flush(&mut r);
    t.check(o.len() == 1 && voices(&o[0]) == [(1, 128, 1, 0)], "relay: Hearing::volume: half as loud; next to nothing and NaN are not sent");
}

fn limits(t: &mut T) {
    // a speaker: 50 packets a second, a few more at once
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0)]);
    for k in 0..3000u64 {
        r.message(1, &say(0, k as u16, 60), k * 2 * MS, &mut Everyone); // ten times too fast for 6 s
    }
    let passed = r.stats.sent;
    t.check((300..=350).contains(&passed) && r.stats.refused == 3000 - passed, &format!("relay: 500 packets a second for 6 s: {passed} pass"));
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0)]);
    (0..500u64).for_each(|k| _ = r.message(1, &say(0, k as u16, 60), k * 20 * MS, &mut Everyone));
    t.check(r.stats.refused == 0, "relay: 50 a second: every one");
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0)]);
    (0..30u64).for_each(|k| _ = r.message(1, &say(0, k as u16, 60), MS, &mut Everyone));
    r.message(1, &hear(1 << 3, &[]), MS, &mut Everyone);
    flush(&mut r);
    (0..2u8).for_each(|k| _ = r.message(2, &say(3 * k, k as u16, 60), MS, &mut Everyone));
    let o = flush(&mut r);
    t.check(r.stats.refused > 0 && o.len() == 1 && voices(&o[0]) == [(2, 255, 3, 1)], "relay: what a client wants to hear counts, also when its allowance is used up");
    let mut r = relay(RelayConfig { speech_bytes: 40, ..RelayConfig::DEFAULT }, &[(1, 1, 0), (2, 2, 0)]);
    r.message(1, &say(0, 0, 40), 0, &mut Everyone);
    r.message(1, &say(0, 1, 41), 0, &mut Everyone);
    t.check(r.stats.sent == 1 && r.stats.refused == 1, "relay: packets above the server's bitrate are refused");

    // a listener: the loudest voices, among equals those that spoke first
    let members: Vec<(u32, u16, u64)> = (0..41).map(|i| (i, i as u16, 0)).collect();
    struct Loud;
    impl Hearing for Loud {
        fn volume(&mut self, speaker: u16, _: u16, channel: u8) -> f32 {
            if channel == 0 { 1.0 } else { speaker as f32 / 40.0 }
        }
    }
    for (channel, want, what) in [(0u8, [1u16, 2, 3, 4], "equally loud, the first four"), (1, [37, 38, 39, 40], "the four loudest")] {
        let mut r = relay(RelayConfig { voices: 4, ..RelayConfig::DEFAULT }, &members);
        let (mut got, mut most) = (Vec::new(), 0);
        for k in 0..50u64 {
            (1..41).for_each(|c| _ = r.message(c, &say(channel, k as u16, 60), (k * 20) * MS + c as u64, &mut Loud));
            let o = flush(&mut r);
            let v: Vec<u16> = o.iter().filter(|m| m.conn == 0).flat_map(voices).map(|v| v.0).collect();
            if k > 0 {
                most = most.max(v.len());
                got = v;
            }
        }
        got.sort_unstable();
        // (while voices get louder than the ones before them, a round may hold one or two more)
        t.check(want.iter().all(|w| got.contains(w)) && (channel != 0 || got == want), &format!("relay: 40 speak at once, a listener gets {what} ({got:?}, at most {most})"));
    }
    // one message for all voices of a round, split where it would be too long
    let mut r = relay(RelayConfig { voices: 40, ..RelayConfig::DEFAULT }, &members);
    (1..41).for_each(|c| _ = r.message(c, &say(0, 0, 60), c as u64, &mut Everyone));
    let o: Vec<Message> = flush(&mut r).into_iter().filter(|m| m.conn == 0).collect();
    let all: usize = o.iter().map(|m| voices(m).len()).sum();
    t.check(all == 40 && o.len() == 3 && o.iter().all(|m| m.data.len() <= 1100), &format!("relay: 40 voices of a round in {} messages", o.len()));
}

/// bytes no Chat sends
fn hostile(t: &mut T) {
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0)]);
    let mut now = 0;
    let mut send = |r: &mut Relay, b: &[u8]| {
        now += 100 * MS;
        r.message(1, b, now, &mut Everyone)
    };
    for bad in [&[TAG][..], &[TAG, 1], &[TAG, 9, 0, 0, 0], &[TAG, 3, 60, 1, 0, 255, 0, 0, 0], &[TAG, 2, 1], &say(0, 0, 19), &say(0, 0, MAX_BYTES + 1), &hear(0, &[0; 256])] {
        send(&mut r, bad);
    }
    t.check(r.stats.refused == 8 && flush(&mut r).is_empty(), "relay: malformed messages are refused");
    let mut noise = Noise::new(5);
    let n = if t.quick { 5000 } else { 100_000 };
    let mut sane = true;
    for _ in 0..n {
        let len = noise.below(700) as usize;
        let mut b = noise.bytes(len);
        if let [tag, kind, ..] = b.as_mut_slice() {
            (*tag, *kind) = (TAG, *kind % 5);
        }
        send(&mut r, &b);
        sane &= flush(&mut r).iter().all(|m| m.conn == 2 && m.data.len() <= 1100 && voices(m).iter().all(|v| v.0 == 1));
    }
    t.check(sane, &format!("relay: {n} messages of random bytes: what comes out is well formed and names the true speaker"));
}

pub fn bench() {
    // 64 in a room, 8 speak: what 20 ms of it cost the server
    let members: Vec<(u32, u16, u64)> = (0..64).map(|i| (i, i as u16, 0)).collect();
    let mut r = relay(RelayConfig::DEFAULT, &members);
    let us = codec::cost(|k| {
        (0..8).for_each(|c| _ = r.message(c, &say(0, k as u16, 60), k as u64 * 20 * MS, &mut Everyone));
        core::hint::black_box(flush(&mut r));
    });
    out(&format!("relay, 64 people in a room, 8 of them speak: {us:.1} us for 20 ms of it, {} bytes a listener and second\n", r.stats.sent_bytes / r.stats.sent * 8 * 50));
}
