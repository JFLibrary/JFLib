// chat -- Chat and Relay together: several clients on a simulated network (delay, jitter, loss), speech from say.rs;
// what is heard is compared with what was said

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::format;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use voice::codec::Codec;
use voice::{Chat, ChatConfig, Event, Everyone, FRAME, Relay, RelayConfig, Status, TAG, Talk};

use crate::measure::{likeness, rms};
use crate::{Noise, T, say};

const MS: u64 = 1_000_000;

struct Client {
    chat: Chat,
    /// the microphone's sound from now on
    mic: Vec<f32>,
    /// the loudspeakers' so far (left and right in turns), and what happened: (ms, event)
    heard: Vec<f32>,
    events: Vec<(u64, Event)>,
}

impl Client {
    /// the times (ms) at which peer began and ended to speak
    fn spoke(&self, who: u16) -> Vec<(u64, bool)> {
        self.events.iter().filter_map(|e| if let Event::Speaking { peer, on, .. } = e.1 { (peer == who).then_some((e.0, on)) } else { None }).collect()
    }

    fn left(&self) -> Vec<f32> {
        self.heard.iter().step_by(2).copied().collect()
    }

    fn right(&self) -> Vec<f32> {
        self.heard.iter().skip(1).step_by(2).copied().collect()
    }
}

/// a server and its clients (conn = peer = index) on a network: delay .. delay + jitter ms, a share of the packets
/// lost; a millisecond a step, the app's frame every 16 ms
struct World {
    relay: Relay,
    clients: Vec<Client>,
    /// (arrival ms, conn, to the server, data)
    flying: VecDeque<(u64, u32, bool, Vec<u8>)>,
    ms: u64,
    net: (u64, u32, u32),
    noise: Noise,
}

impl World {
    fn new(cfgs: &[ChatConfig], net: (u64, u32, u32)) -> World {
        let relay = Relay::new(RelayConfig::DEFAULT);
        let mut w = World { relay, clients: Vec::new(), flying: VecDeque::new(), ms: 0, net, noise: Noise::new(77) };
        cfgs.iter().for_each(|cfg| w.join(*cfg));
        w
    }

    fn join(&mut self, cfg: ChatConfig) {
        let i = self.clients.len();
        self.relay.join(i as u32, i as u16, 0, true);
        let mut chat = Chat::new(cfg);
        chat.connect(true);
        self.clients.push(Client { chat, mic: Vec::new(), heard: Vec::new(), events: Vec::new() });
    }

    fn fly(&mut self, conn: u32, up: bool, reliable: bool, data: Vec<u8>) {
        let (delay, jitter, loss) = self.net;
        if !reliable && self.noise.below(100) < loss {
            return;
        }
        let at = self.ms + delay + if reliable { 0 } else { self.noise.below(jitter + 1) as u64 };
        self.flying.push_back((at, conn, up, data));
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms {
            self.ms += 1;
            let now = self.ms * MS;
            for (at, conn, up, data) in core::mem::take(&mut self.flying) {
                if at > self.ms {
                    self.flying.push_back((at, conn, up, data));
                } else if up {
                    self.relay.message(conn, &data, now, &mut Everyone);
                } else {
                    self.clients[conn as usize].chat.message(&data, now);
                }
            }
            while let Some(m) = self.relay.take_out() {
                self.fly(m.conn, false, m.reliable, m.data);
            }
            if self.ms % 16 != 0 {
                continue;
            }
            for i in 0..self.clients.len() {
                let c = &mut self.clients[i];
                // 16 ms of microphone, 16 ms of loudspeaker
                let n = c.mic.len().min(256);
                let mut samples: Vec<f32> = c.mic.drain(..n).collect();
                samples.resize(256, 0.0);
                c.chat.record(&samples);
                let mut out = [0.0f32; 512];
                c.chat.play(&mut out);
                c.heard.extend_from_slice(&out);
                while let Some(e) = c.chat.poll(now) {
                    c.events.push((self.ms, e));
                }
                let send: Vec<_> = core::iter::from_fn(|| c.chat.take_out()).collect();
                send.into_iter().for_each(|m| self.fly(i as u32, true, m.reliable, m.data));
            }
        }
    }
}

/// how like x is to what was heard, wherever in it: (likeness, delay in ms)
pub fn found(x: &[f32], heard: &[f32]) -> (f32, usize) {
    let mut best = (f32::MIN, 0);
    for at in (0..heard.len().saturating_sub(x.len())).step_by(4) {
        let c: f32 = x.iter().zip(&heard[at..]).step_by(5).map(|(a, b)| a * b).sum();
        if c > best.0 {
            best = (c, at);
        }
    }
    (likeness(x, &heard[best.1..]), best.1 / 16)
}

const OPEN: ChatConfig = ChatConfig { talk: Talk::Open, ..ChatConfig::DEFAULT };

/// the server's word (docs/VOICECHAT.md): open, and which of its joins this is
fn state(member: u16) -> [u8; 5] {
    let m = member.to_le_bytes();
    [TAG, 4, 0, m[0], m[1]]
}

/// a voice as the server sends it, alone in its message; mark: 0x40 the first of a spurt, 0x80 the last
fn voice(member: u16, peer: u16, volume: u8, channel: u8, seq: u16, speech: &[u8]) -> Vec<u8> {
    let (m, p, s) = (member.to_le_bytes(), peer.to_le_bytes(), seq.to_le_bytes());
    [&[TAG, 3, m[0], m[1], speech.len() as u8, p[0], p[1], volume, channel, s[0], s[1]], speech].concat()
}

/// a chat the server let in
fn joined(cfg: ChatConfig) -> Chat {
    let mut c = Chat::new(cfg);
    c.connect(true);
    c.message(&state(1), 0);
    c
}

/// how many packets of speech wait to go out (they are taken)
fn packets(c: &mut Chat) -> usize {
    core::iter::from_fn(|| c.take_out()).filter(|m| !m.reliable).count()
}

pub fn run(t: &mut T) {
    heard_by_all(t);
    modes(t);
    people(t);
    states(t);
    unsaid(t);
    ends(t);
    queue(t);
    waiting(t);
    hostile(t);
}

/// what the microphone heard while nothing may go out goes nowhere later: half frames, the beginnings of words
fn unsaid(t: &mut T) {
    const HALF: usize = FRAME / 2;
    let loud = [0.3f32; HALF];
    // half a frame before and half a frame after are no frame; a whole one after is
    let halves = |cfg: ChatConfig, before: &dyn Fn(&mut Chat), change: &dyn Fn(&mut Chat)| {
        let mut c = joined(cfg);
        before(&mut c);
        c.record(&loud);
        change(&mut c);
        let _ = packets(&mut c);
        c.record(&loud);
        let after_half = packets(&mut c);
        c.record(&loud);
        (after_half, packets(&mut c))
    };
    let unmuted = halves(OPEN, &|c| c.mute_self(true), &|c| c.mute_self(false));
    t.check(unmuted == (0, 1), &format!("chat: half a frame from before the mute ended is not sent {unmuted:?}"));
    let pushed = halves(ChatConfig::DEFAULT, &|_| {}, &|c| c.talk(true));
    t.check(pushed == (0, 1), &format!("chat: ... nor one from before the key went down {pushed:?}"));
    let moved = halves(OPEN, &|_| {}, &|c| _ = c.message(&state(2), 0));
    t.check(moved == (0, 1), &format!("chat: ... nor one said for the room before {moved:?}"));
    let channel = halves(OPEN, &|_| {}, &|c| c.set_channel(4));
    t.check(channel == (0, 1), &format!("chat: ... nor one said for the channel before {channel:?}"));
    // voice activation keeps the frames before the one that is speech: none from before the mute ended
    let voice = ChatConfig { talk: Talk::Voice, ..ChatConfig::DEFAULT };
    let x = say::say(&say::MAN, say::HELLO);
    let mut spurts = Vec::new();
    for muted in [false, true] {
        let mut c = joined(voice);
        c.mute_self(muted);
        c.record(&vec![0.0; 50 * FRAME]);
        // (up to the frame that is the first of speech)
        let first = x.as_chunks::<FRAME>().0.iter().position(|f| {
            c.record(f);
            c.heard().is_some_and(|h| h.speech)
        });
        let meter = c.heard().is_some_and(|h| h.speech);
        let before = packets(&mut c);
        c.mute_self(false);
        c.record(&x[(first.unwrap_or(0) + 1) * FRAME..][..FRAME]);
        spurts.push((before, packets(&mut c), meter));
    }
    let ok = spurts[0].0 > 1 && spurts[0].1 == 1 && spurts[1] == (0, 1, true);
    t.check(ok, &format!("chat: voice activation: a word's beginning said while muted is not sent, the meter shows it all the same {spurts:?}"));
    // a mode that needs no beginnings keeps none for the one that does
    let mut c = joined(ChatConfig::DEFAULT);
    c.record(&x[..FRAME * (x.len() / FRAME)]);
    c.set_mode(Talk::Voice);
    c.record(&x[8000..8000 + 40 * FRAME]);
    let all = packets(&mut c);
    t.check(all <= 40, &format!("chat: ... nor one said while the key was up, before the mode changed ({all} packets for 40 frames)"));
}

/// a spurt is over when its reason is, whether the microphone still gives samples or not
fn ends(t: &mut T) {
    type Change = fn(&mut Chat);
    let changes: [(&str, Change); 4] = [
        ("the key goes up", |c| c.talk(false)),
        ("another mode needs the key", |c| {
            c.talk(false);
            c.set_mode(Talk::Open);
            c.record(&[0.3; FRAME]);
            c.set_mode(Talk::Push);
        }),
        ("the user mutes himself", |c| c.mute_self(true)),
        ("the server mutes", |c| _ = c.message(&[TAG, 4, 1, 1, 0], 0)),
    ];
    for (what, change) in changes {
        let mut c = joined(ChatConfig::DEFAULT);
        c.talk(true);
        c.record(&[0.3; 3 * FRAME]);
        let on = c.talking() == Some(0) && c.wants_microphone();
        change(&mut c);
        t.check(on && c.talking().is_none() && !c.wants_microphone(), &format!("chat: {what}: the speech is over without another sample of the microphone"));
    }
    // voice activation: a word that begins one frame after the last one ended brings that frame along, not the ones
    // that went out with the word before
    let mut c = joined(ChatConfig { talk: Talk::Voice, ..ChatConfig::DEFAULT });
    c.record(&vec![0.0; 50 * FRAME]);
    let x = say::say(&say::MAN, say::HELLO);
    let mut frames = x.as_chunks::<FRAME>().0.iter();
    let speech = |c: &Chat| c.heard().is_some_and(|h| h.speech);
    let word = frames.by_ref().take(30).map(|f| c.record(f)).count();
    let said = speech(&c);
    while speech(&c) {
        c.record(&[0.0; FRAME]);
    }
    packets(&mut c);
    // (loud enough for the first frame of it to be speech)
    let loudest = x.as_chunks::<FRAME>().0.iter().max_by(|a, b| rms(*a).total_cmp(&rms(*b)));
    c.record(loudest.unwrap_or(&[0.0; FRAME]));
    let (again, sent) = (speech(&c), packets(&mut c));
    t.check(word == 30 && said && again && sent == 2, &format!("chat: voice activation: no frame goes out twice when two words are close ({sent} packets for two frames)"));
}

/// an app that sends too little: the oldest speech goes, not what the server has to know
fn queue(t: &mut T) {
    let mut c = Chat::new(ChatConfig { allow_plain: true, ..OPEN });
    c.connect(false);
    c.message(&state(1), 0);
    for peer in 0..100u16 {
        c.mute(peer / 2, peer % 2 == 0); // (on, off, on ..)
    }
    c.mute(7, true);
    c.record(&vec![0.1; 100 * FRAME]);
    let out: Vec<_> = core::iter::from_fn(|| c.take_out()).collect();
    let first = out.first().map(|m| m.data.clone());
    let reliable: Vec<&[u8]> = out.iter().filter(|m| m.reliable).map(|m| m.data.as_slice()).collect();
    let ok = first == Some(vec![TAG, 5, 1, 0]) && reliable.len() == 2 && reliable[1][..4] == [TAG, 2, 1, 0] && reliable[1][12..] == [7, 0];
    // (the last packet is the hundredth's)
    let last = out.last().map(|m| m.data[5]);
    t.check(ok && out.len() == 64 && last == Some(99), &format!("chat: 2 s nobody sent: {} messages wait, among them the yes to a plain connection and the last word on who is muted ({} reliable)", out.len(), reliable.len()));
}

/// what waits in the jitter buffer sounds as it was sent: in its channel, at its volume, whatever came after it
fn waiting(t: &mut T) {
    let codec = Codec::new();
    let mut encoder = codec.encoder(60);
    let mut hiss = Noise::new(12);
    let mut speech = || encoder.encode(&core::array::from_fn(|_| 0.2 * hiss.even()));
    let mut c = joined(ChatConfig::DEFAULT);
    // (which channel the filter was told, a digit a frame)
    let seen = Arc::new(AtomicU32::new(0));
    let tell = seen.clone();
    c.set_filter(7, Some(Box::new(move |_: &mut [f32; FRAME], channel| tell.store(tell.load(Relaxed) * 10 + channel as u32, Relaxed))));
    for k in 0..6u16 {
        let (channel, volume) = if k < 3 { (1, 255) } else { (2, 25) };
        c.message(&voice(1, 7, volume, channel | if k == 0 { 0x40 } else { 0 }, k, &speech()), 0);
    }
    let levels: Vec<f32> = (0..6)
        .map(|_| {
            let mut out = [0.0f32; 2 * FRAME];
            c.play(&mut out);
            rms(&out)
        })
        .collect();
    let (heard, now) = (seen.load(Relaxed), c.speakers().next().map(|s| s.channel));
    t.check(heard == 111_222 && now == Some(2), &format!("chat: a filter is told the channel of the frame it gets, not of the last one that came ({heard})"));
    t.check(levels[2] > 0.02 && levels[5] < 0.2 * levels[2], &format!("chat: ... and the server's volume is the frame's own ({levels:.3?})"));
    // a channel given up while its speech waits: down with the next 20 ms, silent after them; another channel goes on
    let mut c = joined(ChatConfig::DEFAULT);
    for k in 0..10u16 {
        c.message(&voice(1, 7, 255, 1 | if k == 0 { 0x40 } else { 0 }, k, &speech()), 0);
        c.message(&voice(1, 8, 255, 2 | if k == 0 { 0x40 } else { 0 }, k, &speech()), 0);
    }
    c.place(7, 1.0, 0.0);
    c.place(8, 0.0, 1.0);
    let sides = |c: &mut Chat, frames: usize| {
        let mut out = alloc::vec![0.0f32; 2 * FRAME * frames];
        c.play(&mut out);
        let side = |s: usize| rms(&out.iter().skip(s).step_by(2).copied().collect::<Vec<f32>>());
        (side(0), side(1), out[out.len() - 2])
    };
    let before = sides(&mut c, 3);
    c.listen(1 << 2);
    let (down, after) = (sides(&mut c, 1), sides(&mut c, 4));
    t.check(before.0 > 0.02 && before.1 > 0.02 && down.2 == 0.0 && after.0 == 0.0, &format!("chat: a channel given up falls silent at once, whatever of it waits ({before:.3?}, {down:.3?}, {after:.3?})"));
    t.check(after.1 > 0.02, "chat: ... the others go on");
    // speech for the join before, overtaken by the server's word of the new one
    let mut c = joined(ChatConfig::DEFAULT);
    c.message(&state(2), 0);
    c.message(&voice(1, 7, 255, 0x40, 0, &speech()), 0);
    let late = c.speakers().count();
    c.message(&voice(2, 7, 255, 0x40, 0, &speech()), 0);
    t.check(late == 0 && c.speakers().count() == 1, "chat: a voice of the room before that arrives after the move is not heard");
    // the same join once more (muted by the server, say) drops nobody
    c.message(&state(2), 0);
    t.check(c.speakers().count() == 1, "chat: ... the server's word about the same room leaves the voices alone");
}

fn heard_by_all(t: &mut T) {
    for (net, least, what) in [((20, 0, 0), 0.93f32, "20 ms"), ((60, 40, 3), 0.80, "60 to 100 ms, 3 % lost")] {
        let mut w = World::new(&[OPEN, ChatConfig::DEFAULT, ChatConfig::DEFAULT], net);
        w.run(200);
        let x = say::say(&say::WOMAN, say::HELLO);
        w.clients[0].mic = x.clone();
        w.run(x.len() as u64 / 16 + 600);
        for i in [1, 2] {
            let (l, at) = found(&x, &w.clients[i].left());
            let v = w.clients[i].chat.speakers().next();
            t.check(l > least && v.is_some_and(|v| v.peer == 0), &format!("chat: {what}: client {i} hears what was said ({l:.3}), {} ms after it, {} ms of them for the network's sake", at as i64 - 200, v.map_or(0, |v| v.delay_ms)));
        }
        t.check(rms(&w.clients[0].heard) == 0.0, &format!("chat: {what}: nobody hears himself"));
    }
    // a listener who comes in the middle of a word
    let mut w = World::new(&[OPEN], (20, 0, 0));
    w.run(100);
    let x = say::say(&say::MAN, say::HELLO);
    w.clients[0].mic = x.clone();
    w.run(1000);
    w.join(ChatConfig::DEFAULT);
    w.run(x.len() as u64 / 16);
    let (l, at) = found(&x[17_600..], &w.clients[1].left());
    let spoke = w.clients[1].spoke(0);
    t.check(l > 0.93 && spoke.len() == 1 && spoke[0].1, &format!("chat: who comes in the middle of a word hears the rest of it ({l:.3}, from {at} ms on)"));
}

fn modes(t: &mut T) {
    // voice activation: a spurt for each sentence, the soft beginnings in it
    let voice = ChatConfig { talk: Talk::Voice, ..ChatConfig::DEFAULT };
    let mut w = World::new(&[voice, ChatConfig::DEFAULT], (20, 0, 0));
    let x = say::say(&say::MAN, say::HELLO);
    w.clients[0].mic = [&vec![0.0; 16_000][..], &x, &[0.0; 16_000], &x, &[0.0; 16_000]].concat();
    w.run(w.clients[0].mic.len() as u64 / 16 + 500);
    let spoke = w.clients[1].spoke(0);
    let on = spoke.iter().filter(|s| s.1).count();
    let (first, last) = (spoke.first().map_or(0, |s| s.0), spoke.last().map_or((0, true), |s| *s));
    t.check((2..=4).contains(&on) && first >= 1000 && first < 1250 && !last.1, &format!("chat: voice activation: two sentences are {on} spurts, from {first} ms to {} ms", last.0));
    let sent = w.relay.stats.received;
    t.check(sent < (2 * x.len() / FRAME + 40) as u64, &format!("chat: ... and silence is not sent ({sent} packets)"));
    let (l, _) = found(&x, &w.clients[1].left());
    t.check(l > 0.85, &format!("chat: ... what was said is heard ({l:.3}; its level was evened out)"));

    // push to talk: between down and up, and the microphone wanted only then
    let mut w = World::new(&[ChatConfig::DEFAULT; 2], (20, 0, 0));
    w.run(100);
    let mut tone = Noise::new(3);
    w.clients[0].mic = (0..32_000).map(|_| 0.2 * tone.even()).collect();
    let wants = |w: &World| w.clients[0].chat.wants_microphone();
    let before = wants(&w);
    w.run(400);
    let quiet = w.relay.stats.received;
    w.clients[0].chat.talk(true);
    let down = wants(&w);
    w.run(500);
    let talking = w.clients[0].chat.talking();
    w.clients[0].chat.talk(false);
    w.run(40);
    let (sent, up) = (w.relay.stats.received, wants(&w));
    w.run(500);
    let spoke = w.clients[1].spoke(0);
    let ok = !before && quiet == 0 && down && talking == Some(0) && !up && (24..=27).contains(&sent) && w.relay.stats.received == sent;
    t.check(ok, &format!("chat: push to talk: {sent} packets for 500 ms, the microphone is wanted only meanwhile"));
    t.check(spoke.len() == 2 && spoke[0].1 && (450..750).contains(&(spoke[1].0 - spoke[0].0)), &format!("chat: ... the listener sees it begin and end ({spoke:?})"));

    // another channel while speaking, muted by oneself
    let c = &mut w.clients[0].chat;
    c.set_mode(Talk::Open);
    w.run(100);
    w.clients[0].chat.set_channel(9);
    w.run(100);
    t.check(w.clients[0].chat.talking() == Some(9) && w.clients[1].chat.speakers().all(|s| s.channel == 9), "chat: another channel in the middle of a word");
    w.clients[0].chat.mute_self(true);
    w.run(300);
    t.check(w.clients[0].chat.talking().is_none() && !wants(&w) && w.clients[1].spoke(0).last().is_some_and(|s| !s.1), "chat: muted by oneself: nothing goes out");
}

/// volume, mute, place and filter of a speaker
fn people(t: &mut T) {
    let mut w = World::new(&[OPEN, ChatConfig::DEFAULT, ChatConfig::DEFAULT], (20, 0, 0));
    w.run(100);
    let mut noise = Noise::new(3);
    let mut hiss = |level: f32| -> Vec<f32> { (0..160_000).map(|_| level * noise.even()).collect() };
    w.clients[0].mic = hiss(0.2);
    w.run(1500);
    // the level (left, right) of the last 200 ms after a change
    let level = |w: &mut World, f: &dyn Fn(&mut Chat)| {
        f(&mut w.clients[2].chat);
        w.run(400);
        let c = &w.clients[2];
        let tail = |v: Vec<f32>| rms(&v[v.len() - 3200..]);
        (tail(c.left()), tail(c.right()))
    };
    let full = level(&mut w, &|_| {});
    t.check(full.0 > 0.02 && full.0 == full.1, &format!("chat: a voice without a place sounds in the middle ({:.3})", full.0));
    let half = level(&mut w, &|c| c.set_volume(0, 0.5));
    t.check((half.0 / full.0 - 0.5).abs() < 0.06 && w.clients[2].chat.volume(0) == 0.5, "chat: a speaker at half the volume");
    let side = level(&mut w, &|c| {
        c.set_volume(0, 1.0);
        c.place(0, 0.1, 0.9);
    });
    t.check(side.1 / side.0 > 8.0 && side.1 / side.0 < 10.0, "chat: a speaker's place: the gains left and right");
    let filtered = level(&mut w, &|c| {
        c.place(0, 1.0, 1.0);
        c.set_filter(0, Some(Box::new(|frame: &mut [f32; FRAME], channel| frame.iter_mut().for_each(|s| *s *= 0.25 + channel as f32))));
    });
    t.check((filtered.0 / full.0 - 0.25).abs() < 0.06, "chat: a speaker's filter is applied");
    let sent = w.relay.stats.sent;
    let gone = level(&mut w, &|c| c.mute(0, true));
    let after = w.relay.stats.sent - sent;
    t.check(gone == (0.0, 0.0) && w.clients[2].chat.muted(0), "chat: a muted speaker is silent");
    // (client 1 still gets it: 20 packets in 400 ms; a few more while the mute is on its way)
    t.check((20..28).contains(&after), &format!("chat: ... and the server sends it no more ({after} packets, 20 of them to the other listener)"));
    let back = level(&mut w, &|c| {
        c.set_filter(0, None);
        c.mute(0, false);
    });
    t.check((back.0 / full.0 - 1.0).abs() < 0.1, "chat: ... until it is wanted again");
    level(&mut w, &|c| c.listen(0b10));
    let other = level(&mut w, &|_| {});
    t.check(other == (0.0, 0.0), "chat: a channel nobody listens to is silent");
}

fn states(t: &mut T) {
    let mut w = World::new(&[OPEN, ChatConfig::DEFAULT], (20, 0, 0));
    w.run(100);
    let status = |w: &World, s| w.clients[0].events.iter().any(|e| e.1 == Event::Status(s)) && w.clients[0].chat.status() == Some(s);
    t.check(status(&w, Status::Open), "chat: the server's word arrives: open");
    w.relay.mute(0, true);
    w.run(100);
    let sent = w.relay.stats.received;
    w.run(200);
    t.check(status(&w, Status::Muted) && w.relay.stats.received == sent && !w.clients[0].chat.wants_microphone(), "chat: muted by the server: told, and it sends nothing");
    w.relay.mute(0, false);
    w.run(300);
    t.check(w.relay.stats.received > sent && w.clients[1].chat.speakers().any(|s| s.speaking), "chat: unmuted: heard again");
    // taken out by the server, the connection stays: no microphone for nobody; let in again, all as before
    w.relay.leave(0);
    w.run(100);
    let sent = w.relay.stats.received;
    w.run(200);
    t.check(status(&w, Status::Left) && w.relay.stats.received == sent && !w.clients[0].chat.wants_microphone(), "chat: taken out by the server: told, it sends nothing and wants no microphone");
    w.clients[0].chat.mute(9, true);
    w.relay.join(0, 0, 0, true);
    w.run(300);
    t.check(status(&w, Status::Open) && w.relay.stats.received > sent && w.clients[1].chat.speakers().any(|s| s.speaking), "chat: ... let in again: heard");
    w.clients[1].chat.disconnect();
    let c = &mut w.clients[1].chat;
    let end = c.poll(0);
    t.check(matches!(end, Some(Event::Speaking { peer: 0, on: false, .. })) && c.speakers().count() == 0 && c.status().is_none(), "chat: the connection is gone: every voice ends");
    // without encryption neither side speaks, unless both allow it
    let open = |encrypted: bool, allow_plain: bool| {
        let mut relay = Relay::new(RelayConfig { allow_plain, ..RelayConfig::DEFAULT });
        relay.join(0, 0, 0, encrypted);
        let mut c = Chat::new(ChatConfig { allow_plain, ..OPEN });
        c.connect(encrypted);
        while let Some(m) = relay.take_out() {
            c.message(&m.data, 0);
        }
        c.record(&[0.1; 4 * FRAME]);
        (c.status(), packets(&mut c) > 0)
    };
    let ok = open(false, false) == (Some(Status::Unencrypted), false) && open(false, true) == (Some(Status::Open), true) && open(true, false) == (Some(Status::Open), true);
    t.check(ok, "chat: no speech over a connection that is not encrypted, unless the app allows it");
    let mut c = Chat::new(ChatConfig { allow_plain: false, ..OPEN });
    c.connect(false);
    c.message(&state(1), 0); // a server that thinks it is
    c.record(&[0.1; 4 * FRAME]);
    t.check(c.status() == Some(Status::Unencrypted) && c.take_out().is_none(), "chat: ... whatever the server says");
    // and none to it: a server that allows it sends speech over such a connection only to a client that does too
    let (sent, heard) = plain(true, false, false);
    t.check(sent == 0 && heard == 0.0, &format!("chat: the server allows a connection without encryption, the client does not: no speech goes to it ({sent} packets)"));
    let (sent, heard) = plain(true, true, false);
    t.check(sent > 0 && heard == 0.0, &format!("chat: ... and what comes all the same is not heard ({sent} packets, {heard:.3})"));
    let (sent, heard) = plain(true, false, true);
    t.check(sent > 0 && heard > 0.02, &format!("chat: ... both allow it: heard ({sent} packets, {heard:.3})"));
    moved(t);
}

/// a speaker on a sealed connection and a listener whose connection the relay takes for sealed or not, whose app knows
/// it is not; both sides allow speech without encryption or not -> what the relay sent the listener, the loudest it heard
fn plain(relay_plain: bool, sealed_for_relay: bool, listener_plain: bool) -> (u64, f32) {
    let mut relay = Relay::new(RelayConfig { allow_plain: relay_plain, ..RelayConfig::DEFAULT });
    relay.join(0, 0, 0, true);
    relay.join(1, 1, 0, sealed_for_relay);
    let mut chats = [Chat::new(OPEN), Chat::new(ChatConfig { allow_plain: listener_plain, ..ChatConfig::DEFAULT })];
    chats[0].connect(true);
    chats[1].connect(false);
    let (mut hiss, mut heard) = (Noise::new(5), 0.0f32);
    for k in 0..100u64 {
        let now = k * 20 * MS;
        while let Some(m) = relay.take_out() {
            chats[m.conn as usize].message(&m.data, now);
        }
        let mic: Vec<f32> = (0..FRAME).map(|_| 0.2 * hiss.even()).collect();
        chats[0].record(&mic);
        let mut out = [0.0f32; 2 * FRAME];
        chats[1].play(&mut out);
        heard = heard.max(rms(&out));
        for (i, c) in chats.iter_mut().enumerate() {
            while let Some(m) = c.take_out() {
                relay.message(i as u32, &m.data, now, &mut Everyone);
            }
        }
    }
    (relay.stats.sent, heard)
}

/// another room on the same connection: speech of the room before stays behind on both sides
fn moved(t: &mut T) {
    let mut c = Chat::new(OPEN);
    c.connect(true);
    c.message(&state(1), 0);
    c.record(&[0.1; 4 * FRAME]);
    c.message(&state(2), 0); // the server put it into another room
    let left: Vec<_> = core::iter::from_fn(|| c.take_out()).collect();
    t.check(left.iter().all(|m| m.reliable) && c.talking().is_none(), &format!("chat: another room: what the microphone said for the room before is not sent ({} messages left)", left.len()));
    // the relay: voices already queued for a listener who moves stay behind
    let mut relay = Relay::new(RelayConfig { message_bytes: 0, ..RelayConfig::DEFAULT }); // (one voice a message)
    let mut speakers = [Chat::new(OPEN), Chat::new(OPEN)];
    for i in 0..3u32 {
        relay.join(i, i as u16, 0, true);
    }
    while relay.take_out().is_some() {}
    for (i, c) in speakers.iter_mut().enumerate() {
        c.connect(true);
        c.message(&state(1), 0);
        c.record(&[0.1; FRAME]);
        while let Some(m) = c.take_out() {
            relay.message(i as u32, &m.data, 0, &mut Everyone);
        }
    }
    relay.join(2, 2, 7, true);
    let out: Vec<_> = core::iter::from_fn(|| relay.take_out()).filter(|m| m.conn == 2).collect();
    t.check(out.len() == 1 && out[0].reliable, &format!("chat: ... nor what the relay had queued for it ({} messages)", out.len()));
}

/// a server's bytes: random, damaged, hundreds of speakers
fn hostile(t: &mut T) {
    let mut c = Chat::new(ChatConfig::DEFAULT);
    c.connect(true);
    c.message(&state(1), 0);
    t.check(!c.message(b"GET /", 0) && !c.message(&[], 0), "chat: the app's own messages are not taken");
    let mut r = Noise::new(8);
    let (mut most, mut sane, n) = (0, true, if t.quick { 2000 } else { 20_000 });
    let mut out = [0.0f32; 1000];
    for k in 0..n as u64 {
        let mut b = vec![TAG, 3, 1, 0];
        if k % 5 == 0 {
            let len = r.below(1200) as usize;
            b.extend(r.bytes(len));
        } else {
            for _ in 0..r.below(6) {
                let mut v = r.bytes(7 + 60);
                v[0] = 60;
                v[2] &= 1;
                v[7] &= 0x7F;
                b.extend(v);
            }
        }
        c.message(&b, k * 4 * MS);
        c.play(&mut out);
        sane &= out.iter().all(|s| s.is_finite() && s.abs() <= 1.0);
        while c.poll(k * 4 * MS).is_some() {}
        most = most.max(c.speakers().count());
    }
    t.check(sane && most <= 32, &format!("chat: {n} messages of nonsense: sound within 1, at most {most} voices"));
    // a speaker who changes the channel with every packet, an app that does not look
    let mut c = Chat::new(ChatConfig::DEFAULT);
    c.connect(true);
    c.message(&state(1), 0);
    for k in 0..2000u64 {
        c.message(&voice(1, 1, 255, k as u8 & 1, k as u16, &[0; 60]), k * MS);
    }
    let events = core::iter::from_fn(|| c.poll(2000 * MS)).count();
    t.check((200..=256).contains(&events), &format!("chat: {events} events are kept for an app that does not ask"));
}
