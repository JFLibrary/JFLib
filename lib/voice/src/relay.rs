// relay -- the server's side of the voice chat: who hears whom, and no more.  Without I/O: the app hands in what
// its clients sent and sends what comes out
//
//   Relay::new(RelayConfig)
//   relay.join(conn, peer, room, encrypted)    a client takes part, or changes the room; leave(conn), mute(conn, on)
//   relay.message(conn, &data, now_ns, &mut hearing) -> bool      a client's message (false: not one of the voice chat's)
//   relay.take_out() -> Option<Message>        what to send, after a round of messages: until None
//   relay.speaking(conn, now_ns), relay.stats
//
//   Hearing      who hears whom and how loud: the app's rules.  Everyone is the rule without any
//
// The relay never decodes speech, never stores it and never writes it down: a packet goes out in the round it came
// in.  It trusts no client: who speaks is the connection's peer, not a number in the message; a speaker has an
// allowance (50 packets a second, 15 at once after a stall) and a largest packet; a listener gets the loudest
// `voices` at a time, whatever the others send and in whatever order it arrives: which ones they are is settled when
// the round is over.  All voices for one listener in a round share one message.
//
// Every join has a number, and every message names the one it belongs to (wire.rs): speech said for the room before,
// or still on its way from it, reaches nobody after a move on the same connection.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;

use crate::Message;
use crate::codec::MAX_BYTES;
use crate::wire::{self, Head, Status, ToServer};

/// the limits of a Relay
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RelayConfig {
    /// voices a listener gets at a time: the loudest, among equals who spoke first
    pub voices: usize,
    /// the largest packet of speech passed on (codec::MIN_BYTES ..= MAX_BYTES; 60 are 24 kbit/s)
    pub speech_bytes: usize,
    /// the largest message to a client (netchan's payload over UDP is 1200); at least one voice of speech_bytes fits
    /// (Relay::new raises a smaller one)
    pub message_bytes: usize,
    /// let speech over connections that are not encrypted (a local network, a test): to and from a client that allows
    /// it too (ChatConfig::allow_plain)
    pub allow_plain: bool,
}

impl RelayConfig {
    /// 8 voices, any packet, messages of 1100 bytes, encrypted connections only
    pub const DEFAULT: RelayConfig = RelayConfig { voices: 8, speech_bytes: MAX_BYTES, message_bytes: 1100, allow_plain: false };
}

impl Default for RelayConfig {
    fn default() -> Self {
        RelayConfig::DEFAULT
    }
}

/// who hears whom: the app's rules.  Asked for every packet; room and peers are the numbers given to Relay::join (a
/// peer's number says who it is only together with its room)
pub trait Hearing {
    /// may `speaker` of `room` talk into `channel`?
    fn may_speak(&mut self, room: u64, speaker: u16, channel: u8) -> bool {
        let _ = (room, speaker, channel);
        true
    }

    /// how loud `listener` hears `speaker` in `channel`: 0 (not at all, nothing is sent) ..= 1.  Both are in `room`,
    /// and the listener wants to hear the channel and the speaker
    fn volume(&mut self, room: u64, speaker: u16, listener: u16, channel: u8) -> f32 {
        let _ = (room, speaker, listener, channel);
        1.0
    }
}

/// everybody in a room hears everybody
pub struct Everyone;

impl Hearing for Everyone {}

/// counted since the beginning
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelayStats {
    /// packets of speech that came in
    pub received: u64,
    /// those dropped: over the allowance, too large, malformed, from somebody who may not speak, said for the room before
    pub refused: u64,
    /// packets that went out (one for each listener), and their bytes with what the relay adds
    pub sent: u64,
    pub sent_bytes: u64,
}

/// packets a speaker may send at once after a stall of the network
const BURST: f32 = 15.0;
/// and a second: 50 of 20 ms, a tenth more for a clock that runs fast
const PER_SECOND: f32 = 55.0;
/// a voice counts as heard, and somebody as speaking, this long after the last packet
const HOLD_NS: u64 = 200_000_000;

struct Member {
    /// the number of this join (wire.rs)
    id: u16,
    peer: u16,
    room: u64,
    encrypted: bool,
    /// the client allows speech over its connection, which is not encrypted (PLAIN, for this join)
    plain: bool,
    muted: bool,
    /// the channels and peers it wants to hear (a bit for each channel)
    channels: u64,
    unheard: Vec<u16>,
    tokens: f32,
    refilled_ns: u64,
    spoke_ns: Option<u64>,
    /// what it hears lately
    hears: Vec<Voice>,
    /// what came for it in this round: the entries of VOICES messages, without their head
    round: Vec<u8>,
}

struct Voice {
    peer: u16,
    channel: u8,
    volume: f32,
    /// without a pause since
    since_ns: u64,
    last_ns: u64,
}

impl Member {
    fn status(&self, cfg: &RelayConfig) -> Status {
        if !self.encrypted && !cfg.allow_plain {
            Status::Unencrypted
        } else if self.muted {
            Status::Muted
        } else {
            Status::Open
        }
    }

    /// speech may go to and come from this client: the connection is encrypted, or both sides allow it plain
    fn voice(&self, cfg: &RelayConfig) -> bool {
        self.encrypted || cfg.allow_plain && self.plain
    }

    /// take a packet out of the allowance
    fn allow(&mut self, now_ns: u64) -> bool {
        let dt = now_ns.saturating_sub(self.refilled_ns) as f32 * 1.0e-9;
        self.refilled_ns = now_ns;
        self.tokens = (self.tokens + dt * PER_SECOND).min(BURST);
        let ok = self.tokens >= 1.0;
        self.tokens -= ok as u8 as f32;
        ok
    }

    /// a packet of this voice came: is it among the `most` loudest it hears so far?
    fn admits(&mut self, peer: u16, channel: u8, volume: f32, now_ns: u64, most: usize) -> bool {
        self.hears.retain(|v| now_ns.saturating_sub(v.last_ns) < HOLD_NS);
        match self.hears.iter_mut().find(|v| v.peer == peer) {
            Some(v) => (v.channel, v.volume, v.last_ns) = (channel, volume, now_ns),
            None => self.hears.push(Voice { peer, channel, volume, since_ns: now_ns, last_ns: now_ns }),
        }
        self.among(peer, most)
    }

    fn among(&self, peer: u16, most: usize) -> bool {
        let Some(v) = self.hears.iter().find(|v| v.peer == peer) else { return false };
        let ahead = |o: &&Voice| o.volume > v.volume || o.volume == v.volume && (o.since_ns, o.peer) < (v.since_ns, v.peer);
        self.hears.iter().filter(ahead).count() < most
    }

    /// the round is over: its voices as messages, without those that louder ones pushed out after they came (and
    /// without who left or was muted meanwhile)
    fn deal(&mut self, conn: u32, cfg: &RelayConfig, out: &mut VecDeque<Message>, stats: &mut RelayStats) {
        let mut round = core::mem::take(&mut self.round);
        let mut data = Vec::new();
        for (_, entry) in wire::entries(&round).filter(|(peer, _)| self.among(*peer, cfg.voices)) {
            if data.len() + entry.len() > cfg.message_bytes && !data.is_empty() {
                out.push_back(Message { conn, reliable: false, data: core::mem::take(&mut data) });
            }
            if data.is_empty() {
                data.extend(wire::voices(self.id));
            }
            data.extend_from_slice(entry);
            stats.sent += 1;
            stats.sent_bytes += entry.len() as u64;
        }
        if !data.is_empty() {
            out.push_back(Message { conn, reliable: false, data });
        }
        round.clear();
        self.round = round; // (its memory serves the next one)
    }
}

/// the voice chat of a server (see the module header): one for as long as the server runs.  A second one would number
/// its joins from 1 again, and a client that knew the first could take its new room for the old one
pub struct Relay {
    cfg: RelayConfig,
    members: BTreeMap<u32, Member>,
    /// joins so far (wraps around)
    joins: u16,
    out: VecDeque<Message>,
    pub stats: RelayStats,
}

impl Relay {
    pub fn new(mut cfg: RelayConfig) -> Relay {
        cfg.message_bytes = cfg.message_bytes.max(wire::VOICES_HEAD + wire::ENTRY + cfg.speech_bytes.min(MAX_BYTES));
        Relay { cfg, members: BTreeMap::new(), joins: 0, out: VecDeque::new(), stats: RelayStats::default() }
    }

    /// the client of connection `conn` takes part as `peer` in `room`: it hears the others of the room and they hear
    /// it.  `peer` is the number the others see (a room has each only once); `encrypted`: the connection is sealed
    /// (netchan's UDP is, a WebSocket only as wss://).  Called again: another room or peer, or nothing new
    pub fn join(&mut self, conn: u32, peer: u16, room: u64, encrypted: bool) {
        if self.members.get(&conn).is_some_and(|m| (m.peer, m.room, m.encrypted) == (peer, room, encrypted)) {
            return;
        }
        // (who moves keeps the server's mute and what is left of the allowance.  Not PLAIN: the client says it for
        // every join, and until then nothing goes over a connection that is not encrypted)
        let before = self.members.remove(&conn);
        if let Some(m) = &before {
            self.unhear(m.room, m.peer);
        }
        let (muted, tokens, refilled_ns) = before.map_or((false, BURST, 0), |m| (m.muted, m.tokens, m.refilled_ns));
        self.joins = self.joins.wrapping_add(1);
        let m = Member {
            id: self.joins,
            peer,
            room,
            encrypted,
            plain: false,
            muted,
            channels: u64::MAX,
            unheard: Vec::new(),
            tokens,
            refilled_ns,
            spoke_ns: None,
            hears: Vec::new(),
            round: Vec::new(),
        };
        // (speech still waiting for the connection belongs to the room or peer it was before)
        self.out.retain(|o| o.conn != conn || o.reliable);
        self.out.push_back(Message { conn, reliable: true, data: wire::state(m.status(&self.cfg), m.id) });
        self.members.insert(conn, m);
    }

    /// the client is gone, or takes no part any more: it is told, so that it closes its microphone (a message to a
    /// connection that is gone goes nowhere)
    pub fn leave(&mut self, conn: u32) {
        let Some(m) = self.members.remove(&conn) else { return };
        self.unhear(m.room, m.peer);
        self.out.retain(|o| o.conn != conn);
        self.out.push_back(Message { conn, reliable: true, data: wire::state(Status::Left, m.id) });
    }

    /// a voice of the room ended for good: its place among the loudest is free at once
    fn unhear(&mut self, room: u64, peer: u16) {
        for m in self.members.values_mut().filter(|m| m.room == room) {
            m.hears.retain(|v| v.peer != peer);
        }
    }

    /// nobody hears the client until it is unmuted (it is told)
    pub fn mute(&mut self, conn: u32, on: bool) {
        let Some(m) = self.members.get_mut(&conn).filter(|m| m.muted != on) else { return };
        m.muted = on;
        self.out.push_back(Message { conn, reliable: true, data: wire::state(m.status(&self.cfg), m.id) });
        let (room, peer) = (m.room, m.peer);
        if on {
            self.unhear(room, peer);
        }
    }

    /// whether a packet of the client's speech was passed on lately
    pub fn speaking(&self, conn: u32, now_ns: u64) -> bool {
        self.members.get(&conn).and_then(|m| m.spoke_ns).is_some_and(|t| now_ns.saturating_sub(t) < HOLD_NS)
    }

    /// a message of a client -> false: not one of the voice chat's, the app's own
    pub fn message(&mut self, conn: u32, data: &[u8], now_ns: u64, hearing: &mut dyn Hearing) -> bool {
        if data.first() != Some(&wire::TAG) {
            return false;
        }
        let Some(m) = self.members.get_mut(&conn) else { return true };
        match wire::to_server(data) {
            // (outside the allowance: the client says it once, and it costs no more than its arrival.  What it wanted
            // or allowed for the join before says nothing about this one)
            Some((id, ToServer::Hear { channels, muted })) => {
                if id == m.id {
                    // (what it no longer hears gives its place among the loudest up at once)
                    m.hears.retain(|v| channels >> v.channel & 1 != 0 && !muted.contains(&v.peer));
                    (m.channels, m.unheard) = (channels, muted);
                }
            }
            Some((id, ToServer::Plain)) => m.plain |= id == m.id,
            Some((id, ToServer::Say(head, speech))) => {
                let ok = m.allow(now_ns)
                    && id == m.id
                    && speech.len() <= self.cfg.speech_bytes
                    && m.status(&self.cfg) == Status::Open
                    && m.voice(&self.cfg)
                    && hearing.may_speak(m.room, m.peer, head.channel);
                self.stats.received += 1;
                if ok {
                    m.spoke_ns = Some(now_ns);
                    let (peer, room) = (m.peer, m.room);
                    self.pass_on(conn, room, Head { peer, ..head }, speech, now_ns, hearing);
                } else {
                    self.stats.refused += 1;
                }
            }
            None => {
                self.stats.received += 1;
                self.stats.refused += 1;
            }
        }
        true
    }

    fn pass_on(&mut self, from: u32, room: u64, head: Head, speech: &[u8], now_ns: u64, hearing: &mut dyn Hearing) {
        let cfg = &self.cfg;
        for (_, m) in self.members.iter_mut().filter(|(conn, m)| **conn != from && m.room == room) {
            if m.channels >> head.channel & 1 == 0 || m.unheard.contains(&head.peer) || !m.voice(cfg) {
                continue;
            }
            let volume = hearing.volume(room, head.peer, m.peer, head.channel);
            let byte = (volume.clamp(0.0, 1.0) * 255.0 + 0.5) as u8; // (NaN: 0)
            if byte == 0 {
                m.hears.retain(|v| v.peer != head.peer);
                continue;
            }
            // (one that is not will hardly be at the end of the round, and need not wait for it)
            if m.admits(head.peer, head.channel, volume, now_ns, cfg.voices) {
                wire::add_voice(&mut m.round, &Head { volume: byte, ..head }, speech);
            }
        }
    }

    /// the next message to send.  Call it until None once the messages of a round are in: each listener's voices of
    /// the round are one message
    pub fn take_out(&mut self) -> Option<Message> {
        if self.out.is_empty() {
            for (&conn, m) in self.members.iter_mut().filter(|(_, m)| !m.round.is_empty()) {
                m.deal(conn, &self.cfg, &mut self.out, &mut self.stats);
            }
        }
        self.out.pop_front()
    }
}
