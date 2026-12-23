// chat -- a client's side of the voice chat: from its microphone to messages, from messages to the loudspeakers.
// Without I/O: the app hands in samples and messages and takes both out again
//
//   Chat::new(ChatConfig)
//   connect(encrypted), disconnect()       the connection to the server stands / is gone
//   message(&data, now_ns) -> bool         a message of the server (false: the app's own)
//   take_out() -> Option<Message>          what to send (until None)
//   record(&samples)                       the microphone: 16 kHz mono, any number of samples
//   play(&mut samples)                     the loudspeakers: 16 kHz stereo, any number of frames
//   talk(on), set_mode(Talk), set_channel(u8), mute_self(on), wants_microphone(), talking(), heard()
//   listen(channels)                       the channels heard, a bit each
//   set_volume(peer, v), mute(peer, on), place(peer, left, right), set_filter(peer, f)
//   poll(now_ns) -> Option<Event>          who speaks, how the server sees this client; speakers()
//
// Talk says when the microphone's sound goes out: while a key is held (Push), while somebody speaks (Voice), always
// (Open).  wants_microphone() is false while nothing would: the app closes its capture then, so the microphone is
// open only when it has to be.  What record() gets all the same while nothing may go out (muted, the key up, no room)
// moves the meter (heard) and nothing else: not a sample of it is sent later, not even as the beginning of a word.
//
// place() is the voice's place in stereo: the gains of game::audio::gains for a speaker in the game's world, or any
// other; 1, 1 (everybody in the middle) until the app says more.  set_filter() lets the app change a speaker's sound
// before it is mixed (a wall between, a telephone).
//
// What it holds for others is bounded: 32 voices, 64 packets each, 64 messages to send, 256 events.

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::codec::{Codec, Decoder, Encoder};
use crate::front::{Front, FrontConfig, Heard};
use crate::jitter::{Jitter, Packet, Slot};
use crate::mix::{self, Ramp};
use crate::wire::{self, CHANNELS, Head, Status, ToClient};
use crate::{FRAME, Message};

/// when the microphone's sound goes out
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Talk {
    /// while the app holds talk(true): push to talk
    Push,
    /// while somebody speaks (front.rs decides)
    Voice,
    /// always
    Open,
}

/// the settings of a Chat
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChatConfig {
    pub talk: Talk,
    /// bytes a packet of 20 ms (codec::MIN_BYTES ..= MAX_BYTES; 60 are 24 kbit/s)
    pub speech_bytes: usize,
    /// the microphone's level and what counts as speech
    pub front: FrontConfig,
    /// packets a voice waits before it plays, at least and at most: the delay adapts to the network between them
    pub min_delay: usize,
    pub max_delay: usize,
    /// speak over a connection that is not encrypted (a local network, a test); the server has to allow it too
    pub allow_plain: bool,
}

impl ChatConfig {
    /// push to talk, 24 kbit/s, 40 to 300 ms, encrypted connections only
    pub const DEFAULT: ChatConfig =
        ChatConfig { talk: Talk::Push, speech_bytes: 60, front: FrontConfig::DEFAULT, min_delay: 2, max_delay: 15, allow_plain: false };
}

impl Default for ChatConfig {
    fn default() -> Self {
        ChatConfig::DEFAULT
    }
}

/// what Chat::poll reports
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// somebody begins or ends to speak
    Speaking { peer: u16, channel: u8, on: bool },
    /// how this client stands with the server's voice chat
    Status(Status),
}

/// a voice that was heard lately
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speaker {
    pub peer: u16,
    pub channel: u8,
    pub speaking: bool,
    /// the loudest sample of the last moments (0 ..= 1, falling), before any volume
    pub level: f32,
    /// how loud the server lets it through (0 ..= 1)
    pub server_volume: f32,
    /// what it waits for the network (ms), and the packets that had to be covered so far
    pub delay_ms: u32,
    pub lost: u64,
}

/// changes a speaker's 20 ms before they are mixed (and the channel they came through)
pub type Filter = Box<dyn FnMut(&mut [f32; FRAME], u8) + Send>;

/// voices kept (the ones silent longest go first)
const VOICES: usize = 32;
/// messages kept for an app that does not send, events for one that does not poll: then the oldest go
const OUT: usize = 64;
const EVENTS: usize = 256;
/// frames before the first one that is speech (the soft beginning of a word)
const BEFORE: usize = 2;
/// nobody speaks any more: after a spurt's last packet, after one that never came
const ENDED_NS: u64 = 100_000_000;
const MISSING_NS: u64 = 300_000_000;

/// what the app says about a peer
struct Person {
    peer: u16,
    volume: f32,
    muted: bool,
    place: (f32, f32),
    filter: Option<Filter>,
}

struct Voice {
    peer: u16,
    /// as the last packet that came says
    channel: u8,
    server_volume: f32,
    /// as the frame that plays says (what waits in the jitter buffer carries its own)
    playing: (u8, f32),
    jitter: Jitter,
    decoder: Decoder,
    ramp: Ramp,
    /// a spurt sounds
    sounding: bool,
    level: f32,
    speaking: bool,
    /// nothing more until then: it stopped
    quiet_ns: u64,
}

fn put(events: &mut VecDeque<Event>, e: Event) {
    if events.len() >= EVENTS {
        events.pop_front();
    }
    events.push_back(e);
}

/// a client's voice chat (see the module header)
pub struct Chat {
    cfg: ChatConfig,
    codec: Codec,
    /// the connection: Some(encrypted)
    link: Option<bool>,
    status: Option<Status>,
    /// the number of the server's join (wire.rs): every message names it, both ways
    member: u16,
    out: VecDeque<Message>,
    events: VecDeque<Event>,
    // speaking
    encoder: Encoder,
    front: Front,
    heard: Option<Heard>,
    /// wants_microphone as settle saw it last: samples and before hold nothing from the other side of a change
    might: bool,
    /// the beginning of the next frame
    samples: Vec<f32>,
    /// (Talk::Voice) the last frames that were no speech: not sent, the beginning of the next word
    before: VecDeque<[f32; FRAME]>,
    pushed: bool,
    muted: bool,
    channel: u8,
    /// a spurt goes out, into channel
    spurt: bool,
    seq: u16,
    // listening
    channels: u64,
    people: Vec<Person>,
    voices: Vec<Voice>,
    /// what is mixed and not played yet, the next sample
    mixed: [f32; 2 * FRAME],
    at: usize,
}

impl Chat {
    pub fn new(cfg: ChatConfig) -> Chat {
        let codec = Codec::new();
        Chat {
            cfg,
            encoder: codec.encoder(cfg.speech_bytes),
            codec,
            link: None,
            status: None,
            member: 0,
            out: VecDeque::new(),
            events: VecDeque::new(),
            front: Front::new(cfg.front),
            heard: None,
            might: false,
            samples: Vec::new(),
            before: VecDeque::new(),
            pushed: false,
            muted: false,
            channel: 0,
            spurt: false,
            seq: 0,
            channels: u64::MAX,
            people: Vec::new(),
            voices: Vec::new(),
            mixed: [0.0; 2 * FRAME],
            at: 2 * FRAME,
        }
    }

    // ------------------------------------------------------------ the connection

    /// the app is connected to its server; `encrypted`: the connection is sealed (netchan's UDP is, a WebSocket
    /// only as wss://).  Nothing goes out before the server says that it has a voice chat (Event::Status)
    pub fn connect(&mut self, encrypted: bool) {
        self.disconnect();
        self.link = Some(encrypted);
    }

    /// the connection is gone: every voice ends, and nothing the microphone heard so far goes over the next one
    pub fn disconnect(&mut self) {
        (self.link, self.status) = (None, None);
        self.settle();
        self.out.clear();
        self.drop_voices();
    }

    /// what the microphone heard so far and nobody was sent stays here
    fn forget_heard(&mut self) {
        self.samples.clear();
        self.before.clear();
    }

    /// how the server sees this client (None: it said nothing, it may have no voice chat)
    pub fn status(&self) -> Option<Status> {
        self.status
    }

    /// a message from the server -> false: not one of the voice chat's, the app's own
    pub fn message(&mut self, data: &[u8], now_ns: u64) -> bool {
        if data.first() != Some(&wire::TAG) {
            return false;
        }
        match wire::to_client(data) {
            // (of the join before, overtaken by the server's word of the new one: not for here)
            Some(ToClient::Voices(member, _)) if member != self.member => {}
            Some(ToClient::Voices(_, v)) => {
                for (head, speech) in v {
                    self.arrived(&head, speech, now_ns);
                }
            }
            Some(ToClient::State { status, member }) if self.link.is_some() => {
                // the server's word and what this side knows itself
                let plain = self.link == Some(false) && !self.cfg.allow_plain && status != Status::Left;
                let status = if plain { Status::Unencrypted } else { status };
                let fresh = !self.takes_part() || self.member != member;
                self.member = member;
                if self.status.replace(status) != Some(status) {
                    put(&mut self.events, Event::Status(status));
                }
                if fresh || status == Status::Left {
                    // another room or peer, or none any more: what the microphone said for the one before stays here
                    self.spurt = false;
                    self.out.clear();
                    self.forget_heard();
                    self.drop_voices();
                }
                self.settle();
                if fresh && self.takes_part() {
                    if self.link == Some(false) && self.cfg.allow_plain {
                        // (the server sends speech over a connection that is not encrypted only to a client that says so)
                        self.send(true, wire::plain(member));
                    }
                    if self.channels != u64::MAX || self.people.iter().any(|p| p.muted) {
                        self.tell();
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// the next message to send to the server; until None
    pub fn take_out(&mut self) -> Option<Message> {
        self.out.pop_front()
    }

    fn send(&mut self, reliable: bool, data: Vec<u8>) {
        // (the oldest speech goes: what is reliable the server has to know, and there are two of it at most)
        if self.out.len() >= OUT
            && let Some(i) = self.out.iter().position(|m| !m.reliable)
        {
            self.out.remove(i);
        }
        self.out.push_back(Message { conn: 0, reliable, data });
    }

    /// the server counts this client among a room's
    fn takes_part(&self) -> bool {
        self.status.is_some_and(|s| s != Status::Left)
    }

    /// tell the server what this client wants to hear (instead of what it wanted, where that still waits)
    fn tell(&mut self) {
        if self.takes_part() {
            self.out.retain(|m| m.data[1] != wire::HEAR);
            let muted: Vec<u16> = self.people.iter().filter(|p| p.muted).map(|p| p.peer).collect();
            self.send(true, wire::hear(self.member, self.channels, &muted));
        }
    }

    // ------------------------------------------------------------ speaking

    /// push to talk: the key went down or up
    pub fn talk(&mut self, on: bool) {
        self.pushed = on;
        self.settle();
    }

    pub fn set_mode(&mut self, talk: Talk) {
        if self.cfg.talk != talk {
            self.cfg.talk = talk;
            self.before.clear(); // (no other mode sends it)
            self.settle();
        }
    }

    pub fn mode(&self) -> Talk {
        self.cfg.talk
    }

    /// the channel spoken into (0 ..= 63)
    pub fn set_channel(&mut self, channel: u8) {
        let channel = channel & (CHANNELS - 1);
        if self.channel != channel {
            self.end_spurt();
            self.forget_heard(); // (said for the channel before)
            self.channel = channel;
        }
    }

    /// say nothing, whatever the mode
    pub fn mute_self(&mut self, on: bool) {
        self.muted = on;
        self.settle();
    }

    /// the mute, the key, the mode or the server's word may have changed: no frame holds sound of both sides of it, and
    /// a spurt ends at once, without another frame of the microphone (which may be gone)
    fn settle(&mut self) {
        if self.might != self.wants_microphone() {
            self.might = !self.might;
            self.forget_heard();
            self.end_spurt();
        }
    }

    /// the microphone's level control and what counts as speech (may be changed at any time)
    pub fn front(&mut self) -> &mut FrontConfig {
        &mut self.front.config
    }

    /// whether what the microphone hears now may go out (with Talk::Voice: if it is speech): the app opens or starts its
    /// capture when this becomes true and pauses or drops it when it becomes false
    pub fn wants_microphone(&self) -> bool {
        self.status == Some(Status::Open) && !self.muted && (self.cfg.talk != Talk::Push || self.pushed)
    }

    /// the channel this client's speech goes into right now
    pub fn talking(&self) -> Option<u8> {
        self.spurt.then_some(self.channel)
    }

    /// what the last 20 ms of the microphone were like (a meter; None: nothing recorded yet)
    pub fn heard(&self) -> Option<Heard> {
        self.heard
    }

    /// the microphone's samples, as they come: 16 kHz, mono
    pub fn record(&mut self, samples: &[f32]) {
        let mut rest = samples;
        while !rest.is_empty() {
            let (now, later) = rest.split_at(rest.len().min(FRAME - self.samples.len()));
            self.samples.extend_from_slice(now);
            rest = later;
            if let Ok(mut frame) = <[f32; FRAME]>::try_from(self.samples.as_slice()) {
                self.samples.clear();
                let heard = self.front.run(&mut frame);
                self.heard = Some(heard);
                self.speak(frame, heard.speech);
            }
        }
    }

    fn speak(&mut self, frame: [f32; FRAME], speech: bool) {
        if !self.might {
            return;
        }
        if self.cfg.talk == Talk::Voice && !speech {
            self.end_spurt();
            if self.before.len() == BEFORE {
                self.before.pop_front();
            }
            self.before.push_back(frame);
            return;
        }
        let mut first = !core::mem::replace(&mut self.spurt, true);
        if first {
            self.encoder.reset();
        }
        for f in core::mem::take(&mut self.before).iter().chain([&frame]) {
            self.say(f, core::mem::take(&mut first), false);
        }
    }

    /// the spurt that goes out ends here, with silence: nothing more of the microphone goes with it
    fn end_spurt(&mut self) {
        if core::mem::take(&mut self.spurt) && self.status == Some(Status::Open) {
            self.say(&[0.0; FRAME], false, true);
        }
    }

    fn say(&mut self, frame: &[f32; FRAME], first: bool, last: bool) {
        let speech = self.encoder.encode(frame);
        let head = Head { peer: 0, volume: 0, channel: self.channel, first, last, seq: self.seq };
        self.seq = self.seq.wrapping_add(1);
        self.send(false, wire::say(self.member, &head, &speech));
    }

    // ------------------------------------------------------------ listening

    /// the channels heard: a bit each (u64::MAX, all of them, until the app says otherwise).  What waits of a channel
    /// that is no longer heard falls silent with the next 20 ms, as with mute
    pub fn listen(&mut self, channels: u64) {
        if self.channels != channels {
            self.channels = channels;
            self.tell();
        }
    }

    fn person(&mut self, peer: u16) -> &mut Person {
        let i = self.people.iter().position(|p| p.peer == peer).unwrap_or_else(|| {
            self.people.push(Person { peer, volume: 1.0, muted: false, place: (1.0, 1.0), filter: None });
            self.people.len() - 1
        });
        &mut self.people[i]
    }

    /// how loud this user wants the peer (0 ..= 4, 1 is as it came)
    pub fn set_volume(&mut self, peer: u16, volume: f32) {
        self.person(peer).volume = if volume.is_finite() { volume.clamp(0.0, 4.0) } else { 0.0 };
    }

    pub fn volume(&self, peer: u16) -> f32 {
        self.people.iter().find(|p| p.peer == peer).map_or(1.0, |p| p.volume)
    }

    /// do not hear the peer (the server is told and sends nothing of it; of more than 255 muted peers it is told the
    /// first 255, the others it still sends, and they count among the voices it sends at most)
    pub fn mute(&mut self, peer: u16, on: bool) {
        if self.muted(peer) != on {
            self.person(peer).muted = on;
            self.tell();
        }
    }

    pub fn muted(&self, peer: u16) -> bool {
        self.people.iter().any(|p| p.peer == peer && p.muted)
    }

    /// the peer's place in stereo: the gains left and right (game::audio::gains; they glide from one to the next)
    pub fn place(&mut self, peer: u16, left: f32, right: f32) {
        self.person(peer).place = (left, right);
    }

    /// what is done to the peer's sound before it is mixed (None: nothing)
    pub fn set_filter(&mut self, peer: u16, filter: Option<Filter>) {
        self.person(peer).filter = filter;
    }

    /// forget what was said about a peer: it left (a mute too: the server is told, a newcomer with its number is heard)
    pub fn forget(&mut self, peer: u16) {
        let muted = self.muted(peer);
        self.people.retain(|p| p.peer != peer);
        if muted {
            self.tell();
        }
    }

    /// the voices heard lately, in the order they were first heard
    pub fn speakers(&self) -> impl Iterator<Item = Speaker> + '_ {
        self.voices.iter().map(|v| Speaker {
            peer: v.peer,
            channel: v.channel,
            speaking: v.speaking,
            level: v.level,
            server_volume: v.server_volume,
            delay_ms: v.jitter.delay() as u32 * crate::FRAME_MS,
            lost: v.jitter.stats.lost,
        })
    }

    /// what happened since the last call; until None
    pub fn poll(&mut self, now_ns: u64) -> Option<Event> {
        for v in self.voices.iter_mut().filter(|v| v.speaking && now_ns >= v.quiet_ns) {
            v.speaking = false;
            put(&mut self.events, Event::Speaking { peer: v.peer, channel: v.channel, on: false });
        }
        self.events.pop_front()
    }

    fn drop_voices(&mut self) {
        self.at = self.mixed.len(); // (nor the rest of their last 20 ms)
        for v in self.voices.drain(..).filter(|v| v.speaking) {
            put(&mut self.events, Event::Speaking { peer: v.peer, channel: v.channel, on: false });
        }
    }

    /// a packet of a peer's speech
    fn arrived(&mut self, h: &Head, speech: &[u8], now_ns: u64) {
        // (Unencrypted: whatever a server sends over a connection that is not encrypted, it is not heard here)
        if !matches!(self.status, Some(Status::Open | Status::Muted)) || self.channels >> h.channel & 1 == 0 || self.muted(h.peer) {
            return;
        }
        let i = match self.voices.iter().position(|v| v.peer == h.peer) {
            Some(i) => i,
            None => {
                if self.voices.len() >= VOICES {
                    let Some(i) = (0..VOICES).filter(|&i| now_ns >= self.voices[i].quiet_ns).min_by_key(|&i| self.voices[i].quiet_ns) else { return };
                    let v = self.voices.remove(i);
                    if v.speaking {
                        put(&mut self.events, Event::Speaking { peer: v.peer, channel: v.channel, on: false });
                    }
                }
                self.voices.push(Voice {
                    peer: h.peer,
                    channel: h.channel,
                    server_volume: 1.0,
                    playing: (h.channel, 1.0),
                    jitter: Jitter::new(self.cfg.min_delay, self.cfg.max_delay),
                    decoder: self.codec.decoder(),
                    ramp: Ramp::default(),
                    sounding: false,
                    level: 0.0,
                    speaking: false,
                    quiet_ns: 0,
                });
                self.voices.len() - 1
            }
        };
        let v = &mut self.voices[i];
        if !v.speaking || v.channel != h.channel {
            if v.speaking {
                put(&mut self.events, Event::Speaking { peer: v.peer, channel: v.channel, on: false });
            }
            put(&mut self.events, Event::Speaking { peer: h.peer, channel: h.channel, on: true });
        }
        (v.speaking, v.channel, v.server_volume) = (true, h.channel, h.volume as f32 / 255.0);
        v.quiet_ns = now_ns + if h.last { ENDED_NS } else { MISSING_NS };
        // (the channel and the volume wait with the speech they belong to)
        v.jitter.push(Packet { seq: h.seq, first: h.first, last: h.last, data: [&[h.channel, h.volume], speech].concat() }, now_ns);
    }

    /// the loudspeakers' next samples: 16 kHz, left and right in turns.  The voices move on by what is taken here, so
    /// an app without a loudspeaker calls it too (or hears no more of them than who speaks)
    pub fn play(&mut self, out: &mut [f32]) {
        for s in out {
            if self.at == self.mixed.len() {
                self.mix();
                self.at = 0;
            }
            *s = self.mixed[self.at];
            self.at += 1;
        }
    }

    fn mix(&mut self) {
        self.mixed = [0.0; 2 * FRAME];
        for v in &mut self.voices {
            v.level = (v.level - 0.06).max(0.0);
            let mut frame = [0.0f32; FRAME];
            match v.jitter.pull() {
                Slot::Packet(p) => {
                    if let [channel, volume, speech @ ..] = p.as_slice() {
                        v.playing = (*channel, *volume as f32 / 255.0);
                        v.decoder.decode(speech, &mut frame);
                    }
                    v.sounding = true;
                }
                Slot::Lost => v.decoder.conceal(&mut frame),
                Slot::Idle if v.sounding => {
                    v.decoder.end(&mut frame);
                    v.sounding = false;
                }
                Slot::Idle => continue,
            }
            v.level = frame.iter().fold(v.level, |m, s| m.max(s.abs())).min(1.0);
            let (channel, mut gain) = v.playing;
            let mut place = (1.0, 1.0);
            if let Some(p) = self.people.iter_mut().find(|p| p.peer == v.peer) {
                if let Some(filter) = &mut p.filter {
                    filter(&mut frame, channel);
                }
                gain *= if p.muted { 0.0 } else { p.volume };
                place = p.place;
            }
            // (it came while the channel was heard; the ramp takes it out without a click)
            if self.channels >> channel & 1 == 0 {
                gain = 0.0;
            }
            v.ramp.add(&frame, place.0 * gain, place.1 * gain, &mut self.mixed);
        }
        mix::finish(&mut self.mixed);
    }
}
