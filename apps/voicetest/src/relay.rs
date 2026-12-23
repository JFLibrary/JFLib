// relay -- the server's side: who gets what, limits, clients that lie

use alloc::format;
use alloc::vec::Vec;

use voice::codec::MAX_BYTES;
use voice::{Everyone, Hearing, Message, Relay, RelayConfig, TAG};

use crate::{Noise, T, codec, out};

const MS: u64 = 1_000_000;

/// what a client sends to speak (docs/VOICECHAT.md): the join it belongs to (the server's how manieth), channel, marks,
/// seq, then the codec's packet
pub fn say(member: u16, channel: u8, seq: u16, bytes: usize) -> Vec<u8> {
    let (m, s) = (member.to_le_bytes(), seq.to_le_bytes());
    let mut v = alloc::vec![TAG, 1, m[0], m[1], channel, s[0], s[1]];
    v.resize(7 + bytes, seq as u8);
    v
}

/// what a client sends to choose what it hears
fn hear(member: u16, channels: u64, muted: &[u16]) -> Vec<u8> {
    let m = member.to_le_bytes();
    let mut v = alloc::vec![TAG, 2, m[0], m[1]];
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
    let mut b = if m.data[..2] == [TAG, 3] { &m.data[4..] } else { &[] };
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

/// a relay with these (conn, peer, room), what it says at the beginning thrown away; they are its joins 1, 2, ..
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
    let ok = hello.len() == 2 && hello.iter().all(|m| m.reliable) && hello[0].data == [TAG, 4, 0, 1, 0] && hello[1].data == [TAG, 4, 2, 2, 0];
    t.check(ok, "relay: who joins is told how it stands, without encryption: no voice");
    r.join(10, 1, 0, true);
    t.check(r.take_out().is_none(), "relay: joining the same room again changes nothing");

    // rooms, channels, mutes
    let mut r = relay(RelayConfig::DEFAULT, &[(10, 1, 0), (11, 2, 0), (12, 3, 0), (20, 4, 7)]);
    t.check(r.message(10, &say(1, 5, 0, 60), 0, &mut Everyone), "relay: a voice message is taken");
    let o = flush(&mut r);
    t.check(to(&o) == [11, 12] && o.iter().all(|m| !m.reliable && voices(m) == [(1, 255, 5, 0)]), "relay: everybody else in the room hears it, the other room and the speaker do not");
    r.message(11, &hear(2, !(1 << 5), &[]), MS, &mut Everyone);
    r.message(12, &hear(3, u64::MAX, &[1, 9]), MS, &mut Everyone);
    r.message(10, &say(1, 5, 1, 60), 20 * MS, &mut Everyone);
    r.message(10, &say(1, 6, 2, 60), 20 * MS, &mut Everyone);
    let o = flush(&mut r);
    t.check(o.len() == 1 && o[0].conn == 11 && voices(&o[0]) == [(1, 255, 6, 2)], "relay: a channel not listened to and a muted peer are not sent");
    r.mute(10, true);
    r.message(10, &say(1, 6, 3, 60), 40 * MS, &mut Everyone);
    let o = flush(&mut r);
    t.check(o.len() == 1 && o[0].conn == 10 && o[0].data == [TAG, 4, 1, 1, 0] && !r.speaking(10, 900 * MS), "relay: whom the server mutes is told, and nobody hears it");
    r.mute(10, false);
    r.message(10, &say(1, 6, 4, 60), 60 * MS, &mut Everyone);
    t.check(to(&flush(&mut r)) == [11] && r.speaking(10, 100 * MS) && !r.speaking(10, 300 * MS), "relay: ... until it is unmuted; speaking() follows");
    r.join(12, 3, 7, true); // another room
    r.message(20, &say(4, 0, 0, 60), 80 * MS, &mut Everyone);
    let o = flush(&mut r);
    t.check(o[0].data == [TAG, 4, 0, 5, 0] && to(&o) == [12], "relay: a new room: told, what it wanted to hear forgotten, heard there");
    r.leave(12);
    r.leave(12);
    r.message(20, &say(4, 0, 1, 60), 100 * MS, &mut Everyone);
    let o = flush(&mut r);
    t.check(o.len() == 1 && o[0].conn == 12 && o[0].reliable && o[0].data == [TAG, 4, 3, 5, 0], "relay: who is taken out is told once, and hears nothing more");
    t.check(!r.message(20, &[4, 1, 2], 0, &mut Everyone) && r.message(99, &say(1, 0, 0, 60), 0, &mut Everyone), "relay: the app's own message is not taken");

    moves(t);
    places(t);
    rules(t);
    limits(t);
    hostile(t);
}

/// a move on the same connection: what was said, wanted and allowed for the join before arrives late and counts for
/// nothing in the new room
fn moves(t: &mut T) {
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0), (3, 3, 7)]);
    r.join(1, 1, 7, true); // the fourth join
    flush(&mut r);
    r.message(1, &say(1, 0, 0, 60), MS, &mut Everyone);
    let late = flush(&mut r);
    r.message(1, &hear(1, 0, &[3]), 2 * MS, &mut Everyone);
    r.message(3, &say(3, 0, 0, 60), 3 * MS, &mut Everyone);
    let hears = to(&flush(&mut r));
    r.message(1, &say(4, 0, 1, 60), 4 * MS, &mut Everyone);
    let o = flush(&mut r);
    t.check(late.is_empty() && r.stats.refused == 1, "relay: speech for the room before that arrives after the move reaches nobody");
    t.check(hears == [1], "relay: ... nor do the mutes and channels of the room before count in the new one");
    t.check(to(&o) == [3] && o.iter().all(|m| m.data[2..4] == [3, 0]), "relay: ... what is said for the new room is heard there, and names the listener's join");
    // gone and back on the same connection: another join too
    r.leave(1);
    r.join(1, 1, 7, true);
    flush(&mut r);
    r.message(1, &say(4, 0, 2, 60), 5 * MS, &mut Everyone);
    t.check(flush(&mut r).is_empty(), "relay: ... nor does what was said before leaving and joining again");
    // a connection without encryption: the client's yes is for one join
    let mut r = Relay::new(RelayConfig { allow_plain: true, ..RelayConfig::DEFAULT });
    r.join(1, 1, 0, false);
    r.join(2, 2, 7, true);
    let heard = |r: &mut Relay, member: u16, now: u64| {
        r.message(1, &say(member, 0, now as u16, 60), now * MS, &mut Everyone);
        to(&flush(r)).len()
    };
    flush(&mut r);
    r.message(1, &[TAG, 5, 1, 0], 0, &mut Everyone);
    r.join(1, 1, 7, false); // the third join
    let before = heard(&mut r, 3, 1);
    r.message(1, &[TAG, 5, 1, 0], 2 * MS, &mut Everyone); // the first join's, late
    let late = heard(&mut r, 3, 3);
    r.message(1, &[TAG, 5, 3, 0], 4 * MS, &mut Everyone);
    let after = heard(&mut r, 3, 5);
    t.check((before, late, after) == (0, 0, 1), &format!("relay: ... and speech without encryption waits for the client's yes to the new room ({before}, {late}, {after})"));
}

/// one place for a voice: who is not heard any more gives it up at once, not after HOLD_NS
fn places(t: &mut T) {
    /// peer 1 until it is far away
    struct Far(bool);
    impl Hearing for Far {
        fn volume(&mut self, _room: u64, speaker: u16, _listener: u16, _channel: u8) -> f32 {
            if self.0 && speaker == 1 { 0.0 } else { 1.0 }
        }
    }
    type Change = fn(&mut Relay, &mut Far);
    let changes: [(&str, Change); 6] = [
        ("the listener muted", |r, far| _ = r.message(3, &hear(3, u64::MAX, &[1]), 2 * MS, far)),
        ("in a channel no longer listened to", |r, far| _ = r.message(3, &hear(3, !(1 << 5), &[]), 2 * MS, far)),
        ("the app no longer lets through", |r, far| {
            far.0 = true;
            r.message(1, &say(1, 5, 1, 60), 2 * MS, far);
        }),
        ("the server muted", |r, _| r.mute(1, true)),
        ("who moved", |r, _| r.join(1, 1, 9, true)),
        ("who left", |r, _| r.leave(1)),
    ];
    for (what, change) in changes {
        let mut r = relay(RelayConfig { voices: 1, ..RelayConfig::DEFAULT }, &[(1, 1, 0), (2, 2, 0), (3, 3, 0)]);
        let mut far = Far(false);
        r.message(1, &say(1, 5, 0, 60), 0, &mut far);
        r.message(2, &say(2, 0, 0, 60), MS, &mut far);
        let first: Vec<u16> = flush(&mut r).iter().filter(|m| m.conn == 3).flat_map(voices).map(|v| v.0).collect();
        change(&mut r, &mut far);
        r.message(2, &say(2, 0, 1, 60), 3 * MS, &mut far);
        let then: Vec<u16> = flush(&mut r).iter().filter(|m| m.conn == 3).flat_map(voices).map(|v| v.0).collect();
        t.check(first == [1] && then == [2], &format!("relay: one voice at a time: the next one is heard at once after one {what} ({first:?}, {then:?})"));
    }
}

/// the app's word: who may speak where, how loud
fn rules(t: &mut T) {
    struct Rules;
    impl Hearing for Rules {
        fn may_speak(&mut self, room: u64, speaker: u16, channel: u8) -> bool {
            channel != 1 || speaker == 1 && room == 0
        }

        fn volume(&mut self, room: u64, speaker: u16, listener: u16, _channel: u8) -> f32 {
            if room != 0 {
                return 1.0;
            }
            match speaker.abs_diff(listener) {
                1 => 0.5,
                2 => 0.001,
                _ => f32::NAN,
            }
        }
    }
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0), (3, 3, 0), (4, 4, 0)]);
    r.message(2, &say(2, 1, 0, 60), 0, &mut Rules);
    t.check(flush(&mut r).is_empty() && r.stats.refused == 1, "relay: Hearing::may_speak refuses a channel");
    r.message(1, &say(1, 1, 0, 60), 0, &mut Rules);
    let o = flush(&mut r);
    t.check(o.len() == 1 && voices(&o[0]) == [(1, 128, 1, 0)], "relay: Hearing::volume: half as loud; next to nothing and NaN are not sent");
    // the same numbers in another room are other people
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 5), (2, 2, 5)]);
    r.message(1, &say(1, 1, 0, 60), 0, &mut Rules);
    r.message(1, &say(1, 0, 1, 60), 0, &mut Rules);
    let o = flush(&mut r);
    t.check(o.len() == 1 && voices(&o[0]) == [(1, 255, 0, 1)] && r.stats.refused == 1, "relay: Hearing is told the room: a number in another room is somebody else");
}

fn limits(t: &mut T) {
    // a speaker: 50 packets a second, a few more at once
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0)]);
    for k in 0..3000u64 {
        r.message(1, &say(1, 0, k as u16, 60), k * 2 * MS, &mut Everyone); // ten times too fast for 6 s
    }
    flush(&mut r);
    let passed = r.stats.sent;
    t.check((300..=350).contains(&passed) && r.stats.refused == 3000 - passed, &format!("relay: 500 packets a second for 6 s: {passed} pass"));
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0)]);
    (0..500u64).for_each(|k| _ = r.message(1, &say(1, 0, k as u16, 60), k * 20 * MS, &mut Everyone));
    t.check(r.stats.refused == 0, "relay: 50 a second: every one");
    let mut r = relay(RelayConfig::DEFAULT, &[(1, 1, 0), (2, 2, 0)]);
    (0..30u64).for_each(|k| _ = r.message(1, &say(1, 0, k as u16, 60), MS, &mut Everyone));
    r.message(1, &hear(1, 1 << 3, &[]), MS, &mut Everyone);
    flush(&mut r);
    (0..2u8).for_each(|k| _ = r.message(2, &say(2, 3 * k, k as u16, 60), MS, &mut Everyone));
    let o = flush(&mut r);
    t.check(r.stats.refused > 0 && o.len() == 1 && voices(&o[0]) == [(2, 255, 3, 1)], "relay: what a client wants to hear counts, also when its allowance is used up");
    let mut r = relay(RelayConfig { speech_bytes: 40, ..RelayConfig::DEFAULT }, &[(1, 1, 0), (2, 2, 0)]);
    r.message(1, &say(1, 0, 0, 40), 0, &mut Everyone);
    r.message(1, &say(1, 0, 1, 41), 0, &mut Everyone);
    flush(&mut r);
    t.check(r.stats.sent == 1 && r.stats.refused == 1, "relay: packets above the server's bitrate are refused");

    // a listener: the loudest voices, among equals those that spoke first
    let members: Vec<(u32, u16, u64)> = (0..41).map(|i| (i, i as u16, 0)).collect();
    struct Loud;
    impl Hearing for Loud {
        fn volume(&mut self, _: u64, speaker: u16, _: u16, channel: u8) -> f32 {
            if channel == 0 { 1.0 } else { speaker as f32 / 40.0 }
        }
    }
    for (channel, want, what) in [(0u8, [1u16, 2, 3, 4], "equally loud, the first four"), (1, [37, 38, 39, 40], "the four loudest")] {
        let mut r = relay(RelayConfig { voices: 4, ..RelayConfig::DEFAULT }, &members);
        let (mut first, mut got, mut most) = (Vec::new(), Vec::new(), 0);
        for k in 0..50u64 {
            (1..41).for_each(|c| _ = r.message(c, &say(c as u16 + 1, channel, k as u16, 60), (k * 20) * MS + c as u64, &mut Loud));
            let o = flush(&mut r);
            let v: Vec<u16> = o.iter().filter(|m| m.conn == 0).flat_map(voices).map(|v| v.0).collect();
            if k == 0 {
                first = v.clone();
            }
            most = most.max(v.len());
            got = v;
        }
        // (from the first round on, in which each voice of channel 1 is louder than all that came before it)
        t.check(first == want && got == want && most == 4, &format!("relay: 40 speak at once, a listener gets {what} ({first:?}, {got:?}, at most {most})"));
    }
    // one message for all voices of a round, split where it would be too long
    let mut r = relay(RelayConfig { voices: 40, ..RelayConfig::DEFAULT }, &members);
    (1..41).for_each(|c| _ = r.message(c, &say(c as u16 + 1, 0, 0, 60), c as u64, &mut Everyone));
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
    for bad in [
        &[TAG][..],
        &[TAG, 1],
        &[TAG, 1, 1],
        &[TAG, 9, 1, 0, 0, 0],
        &[TAG, 3, 1, 0, 60, 1, 0, 255, 0, 0, 0],
        &[TAG, 2, 1, 0, 1],
        &[TAG, 5, 1, 0, 0],
        &say(1, 0, 0, 19),
        &say(1, 0, 0, MAX_BYTES + 1),
        &hear(1, 0, &[0; 256]),
    ] {
        send(&mut r, bad);
    }
    t.check(r.stats.refused == 10 && flush(&mut r).is_empty(), "relay: malformed messages are refused");
    let mut noise = Noise::new(5);
    let n = if t.quick { 5000 } else { 100_000 };
    let mut sane = true;
    for _ in 0..n {
        let len = noise.below(700) as usize;
        let mut b = noise.bytes(len);
        if let [tag, kind, member, high, ..] = b.as_mut_slice() {
            (*tag, *kind, *member, *high) = (TAG, *kind % 6, *member % 3, 0);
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
        (0..8).for_each(|c| _ = r.message(c, &say(c as u16 + 1, 0, k as u16, 60), k as u64 * 20 * MS, &mut Everyone));
        core::hint::black_box(flush(&mut r));
    });
    out(&format!("relay, 64 people in a room, 8 of them speak: {us:.1} us for 20 ms of it, {} bytes a listener and second\n", r.stats.sent_bytes / r.stats.sent * 8 * 50));
}
