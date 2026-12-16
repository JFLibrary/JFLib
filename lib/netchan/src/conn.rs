// conn -- one connection's sequence numbers and acks, without I/O (docs/TRANSPORT.md "Folgenummern")
//
//   Conn::new(token, reliable, Settings, now_us)
//   conn.write_data(payload, now, &mut out) -> seq     a DATA packet (empty payload: keep-alive)
//   conn.on_data(seq, ack, bits, payload, now)         a DATA packet that came (token checked by
//                                                      the caller)
//   conn.take_event() -> Message / Delivered / Lost    conn.rate_ok(bytes, now), keepalive_due,
//                                                      timed_out, stats, rtt_ms
//   Conn::new(..).with_keys(Keys)                      sealed (UDP): write_data and
//                                                      write_disconnect seal, open(wire, head,
//                                                      seq) checks and decrypts what came
//   conn.send_reliable(message, chunk_max)             the reliable channel (reliable.rs):
//   conn.write_reliable(now, room, &mut out) -> seq    RELIABLE packets of the chunks due,
//   conn.on_reliable(seq, ack, bits, payload, now)     what came (Event::Reliable: whole
//                                                      messages in order); with_reliable(Limits)
//   conn.write_fragments(message, room, now, &mut out)  an unreliable message over one payload as
//   conn.on_fragment(seq, ack, bits, payload, now)     FRAGMENT packets (frag.rs) -> the first's
//                                                      seq; what came (Event::Message once whole);
//                                                      with_fragments(max), expire_fragments(now)
//   Conn::new(..).with_congestion(mds)                 UDP: NewReno (cc.rs) over the packets with a
//   conn.congestion() / window_full(bytes) / tick(now)   payload; the reliable channel sends within
//                                                      its window and pacing; tick: losses by time
//
// Every DATA packet has its own sequence number (u16, wrapping) and acknowledges the newest
// number received plus the 32 before it as bits.  Unreliable (UDP): packets may come late, twice
// or not at all; a number seen before (1024 back) is dropped, older ones too; whatever arrives
// new is delivered at once, in the order it came.  A sent packet is Delivered when an ack names
// it, Lost when the acks have moved more than 32 past it without naming it.  Reliable (WebSocket):
// the transport keeps order and loses nothing, so an ack of n delivers everything up to n.
// A peer that only receives (or sends less than one packet per 32 received) would let packets
// pass the bits unacknowledged: after ACK_EVERY packets without one of its own, an unreliable
// connection owes an empty DATA packet at once (ack_due).  RELIABLE packets are acknowledged
// sooner, after two or within ACK_DELAY_US: their sender times its resends by the acks.
// The round-trip time comes from the newest ack only (bits name older packets, whose wait would
// count twice), smoothed as TCP does (RFC 6298).
// Sealed (seal.rs): each packet sent takes the next packet number (u64; its low 16 bits are the
// sequence number), the nonce of ChaCha20-Poly1305; open() takes the number nearest the largest
// authenticated one and leaves the state alone when the tag does not check (Stats::forged).  The
// receive window above then drops a replayed packet as a duplicate or stale: only after the tag.
// RELIABLE packets take numbers and acks from the same sequence as DATA; their Delivered and
// Lost come as events like those of keep-alives, and tell the reliable sender which chunks the
// peer has.  FRAGMENT packets too, but the pieces of one message are one send: the message gets one
// event under the number of its first piece, Delivered once every piece is, Lost as soon as this
// side counts any piece lost (and nothing after it), none for the other pieces' numbers.  Delivered
// says every piece was acknowledged, or over a reliable transport decided as delivered by a full
// window (below); the peer's reassembly may still have dropped the message for its limits (frag.rs,
// Stats::fragments_dropped on that side).  A connection that ends (Disconnected)
// ends what is still open without an event of its own, a single packet as a message in pieces.
// Delivered and Lost are this side's decision from the acks, not a receipt: a packet still open when
// its slot is written again (a whole WINDOW without an answer) is decided then, delivered over a
// reliable transport (the stream carries it unless the connection ends), lost over UDP; and over UDP
// Lost can name a packet that arrived but whose acks were lost.
// Congestion control (UDP, with_congestion): every packet with a payload counts in flight (cc.rs)
// until an ack names it or it is declared lost.  Declared lost, for the window and the reliable
// channel only, is a packet behind the newest acknowledged one that is three numbers or more behind
// it, or that went more than 9/8 of the round trip before the look (an ack or a tick; the packet's
// age, not its distance in time to the acknowledged one; RFC 9002 §6.1); its reliable chunks go again
// at once (fast retransmit), a full window letting one packet with them past (§7.3.2).  With
// the window full and a chunk's ack overdue, at most PROBES packets go past it per probe timeout,
// which doubles while no ack comes (RFC 9002 §6.2.4).  Persistent congestion (§7.6): two losses three
// probe timeouts apart, sent after the first round trip was measured, with no acknowledged packet
// between them (persistent_congestion).  The app's Lost stays as it was (the acks 32 past): what the
// netcode sees does not change.  The round
// trip's smallest sample and the newest one join the smoothed one; the peer's ack delay stays in
// them (DATA has no field for it).

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

use alloc::collections::BTreeMap;

use crate::cc::{Congestion, NewReno};
use crate::frag::{self, Reassembly, FRAG_HEAD};
use crate::packet::{seq_newer, Packet, DATA_HEADER, DISCONNECT_HEADER, KIND_DATA, KIND_FRAGMENT, KIND_RELAYED, KIND_RELIABLE, TAG};
use crate::reliable::{self, Limits, Receiver, Sender};
use crate::seal::{self, Keys};
use crate::Error;

/// how far back sequence numbers are remembered (sent and received)
pub const WINDOW: usize = 1024;
/// (unreliable) packets received without sending one, after which an ack is due (half the bits)
pub const ACK_EVERY: u32 = 16;
/// (unreliable) RELIABLE packets received without sending one, after which an ack is due: the
/// peer waits for it to free its window and to send nothing twice (as TCP's delayed ack)
pub const ACK_EVERY_RELIABLE: u32 = 2;
/// (unreliable) the longest a RELIABLE packet waits for its ack (keepalive_due then holds)
pub const ACK_DELAY_US: u64 = 10_000;
/// (congestion control) a packet this many numbers behind the newest acknowledged one is lost
pub const LOSS_PACKETS: u16 = 3;
/// (congestion control) packets the reliable channel may send past a full window when a chunk's ack
/// is overdue, per probe timeout (RFC 9002 §6.2.4: one or two)
pub const PROBES: u8 = 2;

/// the timing and limits of a connection
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// nothing received for this long ends the connection
    pub timeout_ms: u32,
    /// an empty DATA packet goes out when nothing was sent for this long (it carries the acks)
    pub keepalive_ms: u32,
    /// packets a second from the peer, on average (bursts of two seconds)
    pub packets_per_s: u32,
    /// bytes a second from the peer, on average (bursts of two seconds)
    pub bytes_per_s: u32,
}

/// what a connection counted
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// packets sent with a number: DATA (keep-alives included), RELIABLE and every FRAGMENT piece
    /// (a message in pieces counts each; delivered and lost count it once: not a ratio of these)
    pub sent: u64,
    /// packets taken in (duplicates and stale ones not counted), every piece too
    pub received: u64,
    /// sent packets an ack named, over a reliable transport also those a whole window passed
    /// without an answer (a message in pieces: once, when every piece is)
    pub delivered: u64,
    /// sent packets the acks passed by, over UDP also those a whole window passed without an answer
    /// (a message in pieces: once, as soon as any piece is counted lost)
    pub lost: u64,
    /// packets that came a second time
    pub duplicates: u64,
    /// packets older than the window
    pub stale: u64,
    /// packets dropped for the rate limits or their size
    pub dropped: u64,
    /// sealed packets with this connection's token whose tag did not check (forged or damaged;
    /// nothing else was done with them)
    pub forged: u64,
    /// bytes of numbered packets sent: DATA, RELIABLE and FRAGMENT (headers and seal included)
    pub bytes_sent: u64,
    /// bytes of numbered packets taken in: DATA, RELIABLE and FRAGMENT (headers and seal included)
    pub bytes_received: u64,
    /// chunks of the reliable channel sent again (UDP: lost, or no ack within the timeout)
    pub resent: u64,
    /// bytes of reliable messages the peer does not have yet
    pub reliable_queued: u64,
    /// unreliable messages sent in pieces (FRAGMENT)
    pub fragmented: u64,
    /// unreliable messages of the peer put together from pieces
    pub reassembled: u64,
    /// unreliable messages of the peer dropped before they were whole: a piece did not come in
    /// time, newer ones needed the room, or the message was over max_unreliable
    pub fragments_dropped: u64,
    /// bytes of pieces held now for messages under way
    pub reassembly_bytes: u64,
    /// the smoothed round-trip time (0 before the first sample)
    pub rtt_ms: f32,
    /// its variation
    pub rtt_var_ms: f32,
}

/// what a connection reports
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// a message of the peer with its sequence number
    Message { seq: u16, data: Vec<u8> },
    /// a message of the peer's reliable channel, whole and in order
    Reliable(Vec<u8>),
    /// a control message of the peer's netchan on the reliable channel (rendezvous.rs)
    Control(Vec<u8>),
    /// this side counts a packet delivered: an ack named it (over a reliable transport also: a
    /// whole window went without an answer)
    Delivered(u16),
    /// this side counts a packet lost: the peer's acks passed it by, or over UDP a whole window went
    /// without an answer (it may still have arrived)
    Lost(u16),
}

/// a token bucket: `rate` a second, two seconds' worth saved up at most.  A take larger than the bucket goes
/// when the bucket is full and leaves a debt the rate pays back (a reliable chunk of 64 KiB at 16 KiB/s stood
/// for good: the bucket never held what it needed); the rate holds on average
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bucket {
    rate: i64,
    // in millionths (µs × rate); below 0: a debt
    level: i64,
    last_us: u64,
}

impl Bucket {
    pub(crate) fn new(rate: u32, now: u64) -> Bucket {
        let rate = rate.max(1) as i64;
        Bucket { rate, level: rate * 2_000_000, last_us: now }
    }

    pub(crate) fn take(&mut self, n: u64, now: u64) -> bool {
        let cap = self.rate * 2_000_000;
        let dt = now.saturating_sub(self.last_us).min(i64::MAX as u64) as i64;
        self.last_us = now.max(self.last_us);
        self.level = self.level.saturating_add(dt.saturating_mul(self.rate)).min(cap);
        let need = (n.min(i64::MAX as u64) as i64).saturating_mul(1_000_000);
        if self.level < need.min(cap) {
            return false;
        }
        self.level = self.level.saturating_sub(need);
        true
    }

    /// whether the bucket has filled up again (nothing taken lately)
    pub(crate) fn full(&self, now: u64) -> bool {
        let dt = now.saturating_sub(self.last_us).min(i64::MAX as u64) as i64;
        self.level.saturating_add(dt.saturating_mul(self.rate)) >= self.rate * 2_000_000
    }
}

const EMPTY: u8 = 0;
const WAITING: u8 = 1;
const DONE: u8 = 2;

/// the unreliable messages of the reassembly's default (max_unreliable of the configs)
pub const MAX_UNRELIABLE: usize = 64 * 1024;

// a message sent in pieces: the pieces not decided yet, whether one was lost (its event went)
struct Group {
    open: u16,
    lost: bool,
}

/// the state of one connection (see the top of this file)
pub struct Conn {
    token: u32,
    reliable: bool,
    set: Settings,
    keys: Option<Keys>,
    // the packet number the next sealed packet takes (its low bits: next_seq)
    sent_pn: u64,
    // the largest packet number authenticated
    rx_pn: Option<u64>,
    next_seq: u16,
    sent_seq: Vec<u16>,
    sent_time: Vec<u64>,
    sent_state: Vec<u8>,
    // the first piece's number of a FRAGMENT packet sent (None: a packet of its own)
    sent_group: Vec<Option<u16>>,
    // (congestion control) the bytes a packet counts in flight (0: none, or no longer), and whether
    // the window limited the sender when it went
    sent_bytes: Vec<u32>,
    sent_limited: Vec<bool>,
    // whether a packet in flight is the reliable channel's, and their bytes in flight
    sent_rel: Vec<bool>,
    // whether the packet was counted in flight when it went (a late ack of one declared lost early
    // still ends the probes)
    sent_counted: Vec<bool>,
    rel_flight: u64,
    // whether an ack named the packet (persistent congestion needs none between two losses)
    sent_acked: Vec<bool>,
    // the packet's full number (seal::full_pn's), which a slot written again after a turn does not share
    sent_full: Vec<u64>,
    // a recovery period has begun and its one packet past a full window has not gone yet
    recovery_send: bool,
    cc: Option<NewReno>,
    // the newest number an ack named; the oldest that may still be in flight
    largest_acked: Option<u16>,
    cc_oldest: u16,
    // the full number of the first packet sent after the first round trip was measured; the packets in
    // flight declared lost since the last look for persistent congestion (number, when it went, full
    // number)
    rtt_since: Option<u64>,
    lost_now: Vec<(u16, u64, u64)>,
    // probes past a full window: when the current allowance began, the packets sent under it, the
    // allowances in a row without an ack (each waits twice as long)
    probe_from: u64,
    probes: u8,
    probe_rounds: u32,
    latest_rtt_us: f64,
    min_rtt_us: f64,
    groups: BTreeMap<u16, Group>,
    // the oldest sent number whose fate is open
    oldest: u16,
    recv_seq: Vec<u16>,
    recv_have: Vec<bool>,
    latest: u16,
    any: bool,
    last_send_us: u64,
    last_recv_us: u64,
    // packets received since this side last sent one
    unacked_rx: u32,
    // RELIABLE packets among them, and when the first came
    unacked_rel: u32,
    rel_since_us: u64,
    srtt_us: f64,
    rttvar_us: f64,
    stats: Stats,
    packets: Bucket,
    bytes: Bucket,
    events: VecDeque<Event>,
    rel_tx: Sender,
    rel_rx: Receiver,
    frag_rx: Reassembly,
}

impl Conn {
    /// a connection with the token both sides put into DATA (0 over a WebSocket)
    pub fn new(token: u32, reliable: bool, set: Settings, now_us: u64) -> Conn {
        Conn {
            token,
            reliable,
            set,
            keys: None,
            sent_pn: 0,
            rx_pn: None,
            next_seq: 0,
            sent_seq: vec![0; WINDOW],
            sent_time: vec![0; WINDOW],
            sent_state: vec![EMPTY; WINDOW],
            sent_group: vec![None; WINDOW],
            sent_bytes: vec![0; WINDOW],
            sent_limited: vec![false; WINDOW],
            sent_rel: vec![false; WINDOW],
            sent_counted: vec![false; WINDOW],
            rel_flight: 0,
            sent_acked: vec![false; WINDOW],
            sent_full: vec![0; WINDOW],
            recovery_send: false,
            cc: None,
            largest_acked: None,
            cc_oldest: 0,
            rtt_since: None,
            lost_now: Vec::new(),
            probe_from: 0,
            probes: 0,
            probe_rounds: 0,
            latest_rtt_us: 0.0,
            min_rtt_us: 0.0,
            groups: BTreeMap::new(),
            oldest: 0,
            recv_seq: vec![0; WINDOW],
            recv_have: vec![false; WINDOW],
            latest: 0,
            any: false,
            last_send_us: now_us,
            last_recv_us: now_us,
            unacked_rx: 0,
            unacked_rel: 0,
            rel_since_us: 0,
            srtt_us: 0.0,
            rttvar_us: 0.0,
            stats: Stats::default(),
            packets: Bucket::new(set.packets_per_s, now_us),
            bytes: Bucket::new(set.bytes_per_s, now_us),
            events: VecDeque::new(),
            rel_tx: Sender::new(Limits::default(), now_us),
            rel_rx: Receiver::new(Limits::default().max_message),
            frag_rx: Reassembly::new(MAX_UNRELIABLE).on_stream(reliable),
        }
    }

    /// congestion control (UDP): NewReno for datagrams of at most `mds` bytes (header, payload and
    /// tag); the reliable channel then sends within its window and pacing (cc.rs)
    pub fn with_congestion(mut self, mds: usize) -> Conn {
        // (once: a second call keeps the control and the flight it counts; it began a new count, and an
        // ack of an older packet took a newer one's bytes.  CodeRabbit on #74)
        if !self.reliable && self.cc.is_none() {
            self.cc = Some(NewReno::new(mds, self.last_send_us));
        }
        self
    }

    /// what the congestion control says (None: a WebSocket, or without with_congestion)
    pub fn congestion(&self) -> Option<Congestion> {
        self.cc.as_ref().map(|c| c.state(self.srtt_us, self.min_rtt_us))
    }

    /// whether `bytes` more in flight would go past the congestion window (false without one, and
    /// with nothing in flight)
    pub fn window_full(&self, bytes: usize) -> bool {
        self.cc.as_ref().is_some_and(|c| c.full(bytes as u64))
    }

    /// what the clock does to a connection: messages under way that waited too long for a piece,
    /// packets lost by time (congestion control)
    pub fn tick(&mut self, now: u64) {
        self.expire_fragments(now);
        self.detect_losses(now);
    }

    /// unreliable messages of the peer up to `max` bytes put together from pieces (instead of
    /// MAX_UNRELIABLE; 0: none, every piece is dropped)
    pub fn with_fragments(mut self, max: usize) -> Conn {
        self.frag_rx = Reassembly::new(max).on_stream(self.reliable);
        self
    }

    /// the reliable channel with these limits (instead of Limits::default())
    pub fn with_reliable(mut self, limits: Limits) -> Conn {
        self.rel_tx = Sender::new(limits, self.last_send_us);
        self.rel_rx = Receiver::new(limits.max_message);
        self
    }

    /// the connection sealed with these keys (UDP after the handshake): every packet written is
    /// encrypted and authenticated, every packet taken in must pass open()
    pub fn with_keys(mut self, keys: Keys) -> Conn {
        self.keys = Some(keys);
        self
    }

    /// whether its packets are sealed
    pub fn sealed(&self) -> bool {
        self.keys.is_some()
    }

    /// the token of DATA and DISCONNECT packets
    pub fn token(&self) -> u32 {
        self.token
    }

    // the next packet number and its sequence number
    fn take_pn(&mut self) -> (u64, u16) {
        let pn = self.sent_pn;
        self.sent_pn = pn.wrapping_add(1);
        let seq = self.next_seq;
        self.next_seq = seq.wrapping_add(1);
        // (the oldest number the congestion control may still have in flight stays within a window of
        // the next: a full turn of the numbers without an ack or a tick made the two equal, and the
        // look for losses found nothing; CodeRabbit on #74)
        if self.next_seq.wrapping_sub(self.cc_oldest) as usize > WINDOW {
            self.cc_oldest = self.next_seq.wrapping_sub(WINDOW as u16);
        }
        // (and the newest acknowledged number is forgotten once it leaves the window: after a full turn
        // the old one looked current again, and an ack just behind it moved nothing; CodeRabbit on #74)
        if self.largest_acked.is_some_and(|l| self.next_seq.wrapping_sub(l) as usize > WINDOW) {
            self.largest_acked = None;
        }
        (pn, seq)
    }

    // seal out[start..]: the first `head` bytes authenticated, the rest encrypted, the tag after it
    fn seal_tail(&self, pn: u64, out: &mut Vec<u8>, start: usize, head: usize) {
        if let Some(k) = &self.keys {
            let (aad, body) = out[start..].split_at_mut(head);
            let tag = crypto::aead::seal_in_place(&k.send, &seal::nonce(pn), aad, body);
            out.extend_from_slice(&tag);
        }
    }

    /// check and decrypt a packet that came: `wire` the whole packet, `head` the bytes before its
    /// payload (DATA_HEADER, DISCONNECT_HEADER), `seq` its sequence number -> the payload
    /// (unsealed connections: the bytes after the header as they are).  None: too short or a
    /// wrong tag (counted as forged); the connection's state is not touched then
    pub fn open(&mut self, wire: &[u8], head: usize, seq: u16) -> Option<Vec<u8>> {
        let Some(k) = &self.keys else { return wire.get(head..).map(|b| b.to_vec()) };
        if wire.len() < head + TAG {
            self.stats.forged += 1;
            return None;
        }
        let pn = seal::full_pn(self.rx_pn, seq);
        let (body, tag) = wire[head..].split_at(wire.len() - head - TAG);
        let mut t = [0u8; TAG];
        t.copy_from_slice(tag);
        let mut plain = body.to_vec();
        if !crypto::aead::open_in_place(&k.recv, &seal::nonce(pn), &wire[..head], &mut plain, &t) {
            self.stats.forged += 1;
            return None;
        }
        // authentic: a newer number moves the reference of the next reconstruction
        self.rx_pn = Some(self.rx_pn.map_or(pn, |l| l.max(pn)));
        Some(plain)
    }

    /// whether the transport is reliable (a WebSocket)
    pub fn reliable(&self) -> bool {
        self.reliable
    }

    /// the newest number received and the bits of the 32 before it (0xffff, 0 before any)
    pub fn ack_fields(&self) -> (u16, u32) {
        if !self.any {
            return (0xffff, 0);
        }
        let mut bits = 0u32;
        for i in 0..32u16 {
            let s = self.latest.wrapping_sub(1 + i);
            let k = s as usize % WINDOW;
            if self.recv_have[k] && self.recv_seq[k] == s {
                bits |= 1 << i;
            }
        }
        (self.latest, bits)
    }

    /// append a DATA packet with `payload` (empty: a keep-alive), sealed if the connection is
    /// -> its sequence number
    pub fn write_data(&mut self, payload: &[u8], now: u64, out: &mut Vec<u8>) -> u16 {
        self.write_packet(KIND_DATA, payload, None, now, out)
    }

    /// an unreliable message over one payload as FRAGMENT packets of at most `room` bytes of
    /// payload, one datagram each in `out`, sealed if the connection is -> the sequence number of
    /// the first piece (Delivered / Lost name it once for the whole message).  None: it fits one
    /// packet or needs more than frag::MAX_PIECES (nothing written)
    pub fn write_fragments(&mut self, msg: &[u8], room: usize, now: u64, out: &mut Vec<Vec<u8>>) -> Option<u16> {
        let count = frag::pieces(msg.len(), room)?;
        let first = self.next_seq;
        // (every slot is decided before it is used again, so no group of 65536 numbers ago is open)
        self.groups.insert(first, Group { open: count as u16, lost: false });
        let mut payload = Vec::with_capacity(room);
        for (i, piece) in msg.chunks(room - FRAG_HEAD).enumerate() {
            payload.clear();
            payload.push(i as u8);
            payload.push(count as u8);
            payload.extend_from_slice(piece);
            let mut b = Vec::with_capacity(DATA_HEADER + payload.len() + TAG);
            self.write_packet(KIND_FRAGMENT, &payload, Some(first), now, &mut b);
            out.push(b);
        }
        self.stats.fragmented += 1;
        Some(first)
    }

    // the bytes of the packet in slot k leave the flight: acknowledged, or lost (the window answers)
    fn settle(&mut self, k: usize, acked: bool) {
        let b = self.take_flight(k);
        self.sent_acked[k] = acked;
        // (an ack of a packet that was in flight, also one declared lost early: the probes start
        // afresh; CodeRabbit on #74)
        if acked && core::mem::take(&mut self.sent_counted[k]) {
            self.probes = 0;
            self.probe_rounds = 0;
        }
        let Some(cc) = self.cc.as_mut().filter(|_| b > 0) else { return };
        if acked {
            cc.on_acked(b, self.sent_full[k], self.sent_limited[k]);
        } else {
            cc.on_lost(b);
            self.recovery_send |= cc.congestion(self.sent_full[k], self.sent_pn);
            self.lost_now.push((self.sent_seq[k], self.sent_time[k], self.sent_full[k]));
        }
    }

    // the bytes slot k has in flight, taken out of it (and out of the reliable channel's)
    fn take_flight(&mut self, k: usize) -> u64 {
        let b = core::mem::take(&mut self.sent_bytes[k]) as u64;
        if self.sent_rel[k] {
            self.rel_flight = self.rel_flight.saturating_sub(b);
        }
        b
    }

    // (congestion control) the packets in flight behind the newest acknowledged one that are lost:
    // LOSS_PACKETS numbers behind it, or sent 9/8 of the round trip before now.  Their reliable chunks
    // go again; the window answers once; then the look for persistent congestion
    fn detect_losses(&mut self, now: u64) {
        let Some(largest) = self.largest_acked.filter(|_| self.cc.is_some()) else {
            self.lost_now.clear();
            return;
        };
        // (the oldest number that may be in flight is at most a window back: older ones were decided
        // when their slot was written again; after a long gap without acks the half circle kept an
        // old one, and the scan below never ran, CodeRabbit on #74)
        if self.next_seq.wrapping_sub(self.cc_oldest) as usize > WINDOW {
            self.cc_oldest = self.next_seq.wrapping_sub(WINDOW as u16);
        }
        let delay = (1.125 * self.srtt_us.max(self.latest_rtt_us)).max(1000.0) as u64;
        let mut last = None::<u64>;
        let mut s = self.cc_oldest;
        while s != self.next_seq && seq_newer(largest, s) {
            let k = s as usize % WINDOW;
            if self.sent_seq[k] == s && self.sent_bytes[k] > 0 {
                if largest.wrapping_sub(s) < LOSS_PACKETS && now.saturating_sub(self.sent_time[k]) < delay {
                    // (newer ones are nearer still and went later)
                    break;
                }
                let b = self.take_flight(k);
                if let Some(cc) = self.cc.as_mut() {
                    cc.on_lost(b);
                }
                last = Some(last.map_or(self.sent_full[k], |l| l.max(self.sent_full[k])));
                self.lost_now.push((s, self.sent_time[k], self.sent_full[k]));
                // (its chunks go again; a late ack of the packet still marks them done)
                self.rel_tx.mark_lost(s);
            }
            s = s.wrapping_add(1);
        }
        self.advance_cc_oldest();
        if let (Some(last), Some(cc)) = (last, self.cc.as_mut()) {
            self.recovery_send |= cc.congestion(last, self.sent_pn);
        }
        if self.persistent_congestion() {
            if let Some(cc) = self.cc.as_mut() {
                cc.persistent();
            }
        }
    }

    // (congestion control) persistent congestion (RFC 9002 §7.6): two of the packets declared lost
    // since the last look (by the acks passing them, or here), both sent after the first round trip was
    // measured, three probe timeouts apart, with no packet sent between them acknowledged.  A review of
    // #72 found that the test before (the newest ack sent before the first loss) could never hold
    fn persistent_congestion(&mut self) -> bool {
        let mut lost = core::mem::take(&mut self.lost_now);
        // (before the first round trip nothing counts; by full number: a packet sent in the tick of the
        // measure counts, one before it with the same time does not; CodeRabbit on #72)
        let Some(since) = self.rtt_since else { return false };
        // (the losses of the period still open wait for later looks, while their numbers are in the
        // window: the acknowledged ones between them are still known; one acknowledged after all is
        // no bound of a period.  CodeRabbit on #74: one loss of an ack and one of a tick never met, a
        // look with two close losses forgot them, a late ack left a bound)
        let next = self.next_seq;
        let acked = |c: &Conn, s: u16| {
            let j = s as usize % WINDOW;
            c.sent_seq[j] == s && c.sent_acked[j]
        };
        // (the oldest slot too, a window behind next_seq: written again only with next_seq; CodeRabbit on
        // #74)
        // (a loss belongs to its packet: its slot must still hold that full number, not another packet of
        // the same number a turn later; CodeRabbit on #72)
        lost.retain(|&(s, _, full)| (next.wrapping_sub(s) as usize) <= WINDOW && self.sent_full[s as usize % WINDOW] == full && full >= since && !acked(self, s));
        // (oldest first: the farthest behind next_seq)
        lost.sort_unstable_by_key(|&(s, _, _)| core::cmp::Reverse(next.wrapping_sub(s)));
        // (three probe timeouts as the probes count them, reliable::rto_us with its floor: a threshold of
        // its own without the floor made two losses 130 ms apart at 10 ms round trips persistent
        // congestion; CodeRabbit on #72)
        let pc = 3 * reliable::rto_us(self.srtt_us, self.rttvar_us);
        // (found: the start of the run that reached the threshold)
        let (mut run, mut found) = (0usize, None);
        for i in 0..lost.len() {
            if i > 0 {
                // (an acknowledged packet between this loss and the one before starts a new period)
                let mut q = lost[i - 1].0.wrapping_add(1);
                while q != lost[i].0 {
                    if acked(self, q) {
                        run = i;
                        break;
                    }
                    q = q.wrapping_add(1);
                }
            }
            if lost[i].1 - lost[run].1 >= pc {
                found = Some(run);
            }
        }
        // (the run that reached it is answered; a later one, after an acknowledged packet, waits for
        // later looks while it has not; CodeRabbit on #74: clear() dropped it too)
        match found {
            Some(f) if run <= f => lost.clear(),
            _ => drop(lost.drain(..run)),
        }
        self.lost_now = lost;
        found.is_some()
    }

    // past the numbers no longer in flight
    fn advance_cc_oldest(&mut self) {
        while self.cc_oldest != self.next_seq {
            let k = self.cc_oldest as usize % WINDOW;
            if self.sent_seq[k] == self.cc_oldest && self.sent_bytes[k] > 0 {
                break;
            }
            self.cc_oldest = self.cc_oldest.wrapping_add(1);
        }
    }

    // the fate of the packet in slot k: the event, and the reliable chunks it carried; a piece of a
    // message counts towards the message's one event
    fn decide(&mut self, k: usize, delivered: bool) {
        self.settle(k, delivered);
        let seq = self.sent_seq[k];
        if let Some(first) = self.sent_group[k] {
            let Some(g) = self.groups.get_mut(&first) else { return };
            g.open = g.open.saturating_sub(1);
            if !delivered && !g.lost {
                g.lost = true;
                self.stats.lost += 1;
                self.events.push_back(Event::Lost(first));
            }
            if g.open == 0 {
                let lost = g.lost;
                self.groups.remove(&first);
                if !lost {
                    self.stats.delivered += 1;
                    self.events.push_back(Event::Delivered(first));
                }
            }
            return;
        }
        if delivered {
            self.stats.delivered += 1;
            self.events.push_back(Event::Delivered(seq));
            self.rel_tx.delivered(seq);
        } else {
            self.stats.lost += 1;
            self.events.push_back(Event::Lost(seq));
            self.rel_tx.lost(seq);
        }
    }

    // a DATA, RELIABLE or FRAGMENT packet (KIND_*) with the next number and the acks; `group`: the
    // first piece's number of a FRAGMENT
    fn write_packet(&mut self, kind: u8, payload: &[u8], group: Option<u16>, now: u64, out: &mut Vec<u8>) -> u16 {
        // a whole window without an answer: the packet in this slot is decided now, before the new one
        // takes its number, so that a recovery period this begins starts with the new one (CodeRabbit on
        // #72: the boundary was the number after it, and its own loss counted as the old period's)
        let k = self.next_seq as usize % WINDOW;
        if self.sent_state[k] == WAITING {
            self.sent_state[k] = DONE;
            let old = self.sent_full[k];
            self.decide(k, self.reliable);
            // (no loss record for persistent congestion: the slot is written again at once, and the
            // record would never match; the list grew with every such slot until the next look.
            // CodeRabbit on #74)
            if self.lost_now.last().is_some_and(|e| e.2 == old) {
                self.lost_now.pop();
            }
        }
        let (pn, seq) = self.take_pn();
        self.sent_group[k] = group;
        self.sent_seq[k] = seq;
        self.sent_bytes[k] = 0;
        self.sent_counted[k] = false;
        self.sent_acked[k] = false;
        self.sent_full[k] = pn;
        self.sent_time[k] = now;
        self.sent_state[k] = WAITING;
        self.advance_oldest();
        let (ack, bits) = self.ack_fields();
        let before = out.len();
        let token = self.token;
        let p = match kind {
            KIND_RELIABLE => Packet::Reliable { token, seq, ack, bits, payload },
            KIND_FRAGMENT => Packet::Fragment { token, seq, ack, bits, payload },
            KIND_RELAYED => Packet::Relayed { token, seq, ack, bits, payload },
            _ => Packet::Data { token, seq, ack, bits, payload },
        };
        p.write(out, false);
        self.seal_tail(pn, out, before, DATA_HEADER);
        // (a packet with a payload counts in flight; keep-alives and acks do not)
        if !payload.is_empty() {
            let size = (out.len() - before) as u64;
            if let Some(cc) = self.cc.as_mut() {
                let rel = kind == KIND_RELIABLE;
                self.sent_limited[k] = cc.on_sent(size, rel, now, self.srtt_us);
                self.sent_bytes[k] = size as u32;
                self.sent_counted[k] = true;
                self.sent_rel[k] = rel;
                if rel {
                    self.rel_flight += size;
                }
            }
        }
        self.last_send_us = now;
        self.unacked_rx = 0;
        self.unacked_rel = 0;
        self.stats.sent += 1;
        self.stats.bytes_sent += (out.len() - before) as u64;
        seq
    }

    /// append a DISCONNECT with `reason` (BYE_*), sealed if the connection is; it takes a
    /// sequence number of its own, so its seal never shares a nonce with a DATA packet
    pub fn write_disconnect(&mut self, reason: u8, out: &mut Vec<u8>) {
        let (pn, seq) = self.take_pn();
        let before = out.len();
        Packet::Disconnect { token: self.token, seq, reason, tag: &[] }.write(out, false);
        self.seal_tail(pn, out, before, DISCONNECT_HEADER);
    }

    /// whether a packet of `bytes` from the peer stays within the rate limits (false: drop it,
    /// or end a reliable connection)
    pub fn rate_ok(&mut self, bytes: usize, now: u64) -> bool {
        let ok = self.packets.take(1, now) && self.bytes.take(bytes as u64, now);
        if !ok {
            self.stats.dropped += 1;
        }
        ok
    }

    /// count a packet dropped by the caller (its size)
    pub fn count_dropped(&mut self) {
        self.stats.dropped += 1;
    }

    /// queue a message on the reliable channel, cut into chunks of at most `chunk_max` bytes
    /// (the room of a packet less reliable::CHUNK_HEAD); Size: empty or over Limits::max_message,
    /// Backlog: more than Limits::max_queued would wait
    pub fn send_reliable(&mut self, msg: &[u8], chunk_max: usize) -> Result<(), Error> {
        self.rel_tx.push(msg, chunk_max)
    }

    /// queue a control message of netchan itself on the reliable channel (rendezvous.rs): in order
    /// with the app's messages, taken by the peer's netchan (Event::Control)
    pub fn send_control(&mut self, msg: &[u8], chunk_max: usize) -> Result<(), Error> {
        self.rel_tx.push_control(msg, chunk_max)
    }

    /// whether the reliable channel would queue a message of `len` bytes now
    pub fn reliable_fits(&self, len: usize) -> bool {
        self.rel_tx.fits(len)
    }

    /// whether the reliable channel would queue a control message of `len` bytes now
    /// (reliable::CONTROL_MAX, not max_message)
    pub fn control_fits(&self, len: usize) -> bool {
        self.rel_tx.fits_control(len)
    }

    /// append a RELIABLE packet with the chunks that are due (new ones, and over UDP those whose
    /// packet was lost or went unacknowledged past the timeout), at most `room` bytes of
    /// payload -> its sequence number; None: nothing due now (or the rate of the channel spent)
    pub fn write_reliable(&mut self, now: u64, room: usize, out: &mut Vec<u8>) -> Option<u16> {
        let rto = reliable::rto_us(self.srtt_us, self.rttvar_us);
        // within the window and the pacing; when a chunk's ack is overdue, up to PROBES packets go past
        // them as probes (QUIC's PTO), then none until the next timeout, which doubles while no ack
        // comes (a review of #72: every overdue chunk went, the whole window again in a burst)
        let (srtt, own) = (self.srtt_us, self.rel_flight);
        let (mut probe, mut recovery) = (false, false);
        if let Some(cc) = self.cc.as_mut()
            && !cc.can_send(now, srtt, own)
        {
            if self.recovery_send && !cc.window_open(own) && self.rel_tx.lost_due() {
                // (a loss that began a recovery period lets one packet with the chunks declared lost
                // past a full window, RFC 9002 7.3.2: the fast retransmit waited for a probe timeout;
                // new chunks and further ones wait for the window.  CodeRabbit on #72)
                recovery = true;
            } else if cc.window_open(own) || !self.rel_tx.probe_due(now, rto) {
                // (only a full window lets probes past: a pacer in debt waits for its tokens; a review
                // of #72 found probes going past the pacer with room in the window)
                return None;
            } else {
                if self.probes >= PROBES {
                    // (each round waits twice as long as the one before it, the first's wait already
                    // two timeouts; CodeRabbit on #72: the second round came after one)
                    let wait = rto.saturating_mul(1 << (self.probe_rounds + 1).min(6)).min(reliable::RTO_MAX_US);
                    if now.saturating_sub(self.probe_from) < wait {
                        return None;
                    }
                    self.probe_rounds += 1;
                    self.probes = 0;
                }
                // (the pause before the next round runs from the last probe: from the round's start, a
                // second probe sent late let a new round begin in the same flush; CodeRabbit on #72)
                self.probe_from = now;
                probe = true;
            }
        }
        let mut payload = Vec::new();
        let ids = if recovery { self.rel_tx.fill_lost(now, room, &mut payload) } else { self.rel_tx.fill(now, rto, !self.reliable, room, &mut payload) };
        if ids.is_empty() {
            return None;
        }
        // (a reliable packet went: the recovery period's one past the window, or the lost chunks within it)
        self.recovery_send = false;
        if probe {
            self.probes += 1;
        }
        let seq = self.write_packet(KIND_RELIABLE, &payload, None, now, out);
        self.rel_tx.sent(seq, ids);
        Some(seq)
    }

    /// whether the reliable channel has chunks the peer does not have yet
    pub fn reliable_pending(&self) -> bool {
        self.rel_tx.pending()
    }

    /// a DATA packet of the peer (its token already checked)
    pub fn on_data(&mut self, seq: u16, ack: u16, bits: u32, payload: &[u8], now: u64) {
        if self.take_in(seq, ack, bits, payload.len(), now) && !payload.is_empty() {
            self.events.push_back(Event::Message { seq, data: payload.to_vec() });
        }
    }

    /// a RELIABLE packet of the peer (its token checked, opened) -> false when its chunks break
    /// the protocol (malformed, a message over max_message): the caller ends the connection
    pub fn on_reliable(&mut self, seq: u16, ack: u16, bits: u32, payload: &[u8], now: u64) -> bool {
        if !self.take_in(seq, ack, bits, payload.len(), now) {
            return true;
        }
        if self.unacked_rel == 0 {
            self.rel_since_us = now;
        }
        self.unacked_rel += 1;
        if self.rel_rx.take(payload).is_err() {
            return false;
        }
        while let Some((control, m)) = self.rel_rx.message() {
            self.events.push_back(if control { Event::Control(m) } else { Event::Reliable(m) });
        }
        true
    }

    /// append a RELAYED packet (rendezvous.rs: intro u64, then a packet between two peers), sealed
    /// if the connection is -> its sequence number (Delivered / Lost name it as a keep-alive's)
    pub fn write_relayed(&mut self, payload: &[u8], now: u64, out: &mut Vec<u8>) -> u16 {
        self.write_packet(KIND_RELAYED, payload, None, now, out)
    }

    /// a RELAYED packet of the peer (its token checked, opened) into the receive window -> whether
    /// it was new (the caller then forwards or takes its payload)
    pub fn on_relayed(&mut self, seq: u16, ack: u16, bits: u32, payload_len: usize, now: u64) -> bool {
        self.take_in(seq, ack, bits, payload_len, now)
    }

    /// a FRAGMENT packet of the peer (its token checked, opened) -> false when its head breaks the
    /// protocol (malformed, a count that differs from the message's other pieces, also in a copy
    /// the receive window drops while the message is still known: under way, or remembered as
    /// dropped; a message already handed out is not remembered): the caller ends the connection.  The message comes as
    /// Event::Message under its first piece's number once every piece is there
    pub fn on_fragment(&mut self, seq: u16, ack: u16, bits: u32, payload: &[u8], now: u64) -> bool {
        if frag::header(payload).is_none() {
            return false;
        }
        if !self.take_in(seq, ack, bits, payload.len(), now) {
            return self.frag_rx.check_copy(seq, payload, self.latest, now).is_ok();
        }
        match self.frag_rx.take(seq, payload, self.latest, now) {
            Err(()) => false,
            Ok(Some((first, data))) => {
                self.events.push_back(Event::Message { seq: first, data });
                true
            }
            Ok(None) => true,
        }
    }

    /// drop the peer's messages under way that waited too long for a piece (frag::FRAG_TIMEOUT_US)
    pub fn expire_fragments(&mut self, now: u64) {
        self.frag_rx.expire(self.latest, now);
    }

    // a packet of the peer into the receive window and its acks -> whether it was new
    fn take_in(&mut self, seq: u16, ack: u16, bits: u32, payload_len: usize, now: u64) -> bool {
        let k = seq as usize % WINDOW;
        if self.any {
            if seq_newer(seq, self.latest) {
                let gap = seq.wrapping_sub(self.latest) as usize;
                if gap >= WINDOW {
                    self.recv_have.iter_mut().for_each(|h| *h = false);
                } else {
                    for i in 1..gap {
                        self.recv_have[self.latest.wrapping_add(i as u16) as usize % WINDOW] = false;
                    }
                }
                self.latest = seq;
                // (pieces under way whose first number the window passed go now, before a new message
                // with the same first number can meet them after the numbers wrapped)
                self.frag_rx.expire(self.latest, now);
            } else {
                let age = self.latest.wrapping_sub(seq) as usize;
                if age >= WINDOW {
                    self.stats.stale += 1;
                    return false;
                }
                if self.recv_have[k] && self.recv_seq[k] == seq {
                    self.stats.duplicates += 1;
                    return false;
                }
            }
        } else {
            self.any = true;
            self.latest = seq;
        }
        self.recv_have[k] = true;
        self.recv_seq[k] = seq;
        self.last_recv_us = now;
        self.unacked_rx = self.unacked_rx.saturating_add(1);
        self.stats.received += 1;
        self.stats.bytes_received += (DATA_HEADER + payload_len + if self.keys.is_some() { TAG } else { 0 }) as u64;
        self.on_ack(ack, bits, now);
        true
    }

    // the entry of a number this side sent and is still remembered
    fn mine(&self, s: u16) -> Option<usize> {
        let k = s as usize % WINDOW;
        (self.sent_state[k] != EMPTY && self.sent_seq[k] == s && !seq_newer(s, self.next_seq.wrapping_sub(1))).then_some(k)
    }

    fn deliver(&mut self, k: usize) {
        if self.sent_state[k] == WAITING {
            self.sent_state[k] = DONE;
            self.decide(k, true);
        } else {
            // (an ack after the decision: no event, its bytes have left the flight, but the packet
            // arrived and bounds a period of persistent congestion; CodeRabbit on #72 and #74)
            self.sent_acked[k] = true;
            // (and the first such ack of a packet that was in flight ends the probes, as settle does;
            // an ack of an empty DATA or a repeated one does not.  CodeRabbit on #74)
            if core::mem::take(&mut self.sent_counted[k]) {
                self.probes = 0;
                self.probe_rounds = 0;
            }
        }
    }

    fn on_ack(&mut self, ack: u16, bits: u32, now: u64) {
        // an ack of a number this side never sent (or forgot) says nothing
        let Some(k) = self.mine(ack) else { return };
        // (one no longer remembered, past the window, counts as older: after a long gap without acks
        // the half circle kept an old largest for good, CodeRabbit on #74)
        if self.largest_acked.is_none_or(|l| seq_newer(ack, l) || self.next_seq.wrapping_sub(l) as usize > WINDOW) {
            self.largest_acked = Some(ack);
        }
        if self.sent_state[k] == WAITING {
            let sample = now.saturating_sub(self.sent_time[k]) as f64;
            self.latest_rtt_us = sample;
            self.min_rtt_us = if self.min_rtt_us == 0.0 { sample.max(1.0) } else { self.min_rtt_us.min(sample.max(1.0)) };
            if self.srtt_us == 0.0 {
                self.rtt_since = Some(self.sent_pn);
                self.srtt_us = sample.max(1.0);
                self.rttvar_us = sample / 2.0;
            } else {
                let d = if self.srtt_us > sample { self.srtt_us - sample } else { sample - self.srtt_us };
                self.rttvar_us = 0.75 * self.rttvar_us + 0.25 * d;
                self.srtt_us = 0.875 * self.srtt_us + 0.125 * sample;
            }
            self.stats.rtt_ms = (self.srtt_us / 1000.0) as f32;
            self.stats.rtt_var_ms = (self.rttvar_us / 1000.0) as f32;
        }
        self.deliver(k);
        for i in 0..32u16 {
            if bits & (1 << i) != 0 {
                if let Some(k) = self.mine(ack.wrapping_sub(1 + i)) {
                    self.deliver(k);
                }
            }
        }
        // the open ones behind the ack: reliable delivered, else lost once the bits passed them
        let edge = if self.reliable { ack.wrapping_add(1) } else { ack.wrapping_sub(32) };
        while self.oldest != self.next_seq && seq_newer(edge, self.oldest) {
            let k = self.oldest as usize % WINDOW;
            if self.sent_state[k] == WAITING && self.sent_seq[k] == self.oldest {
                self.sent_state[k] = DONE;
                self.decide(k, self.reliable);
            }
            self.oldest = self.oldest.wrapping_add(1);
        }
        self.advance_oldest();
        self.detect_losses(now);
    }

    // past the numbers already decided
    fn advance_oldest(&mut self) {
        while self.oldest != self.next_seq {
            let k = self.oldest as usize % WINDOW;
            if self.sent_state[k] == WAITING && self.sent_seq[k] == self.oldest {
                break;
            }
            self.oldest = self.oldest.wrapping_add(1);
        }
    }

    /// the next event (messages, deliveries, losses in the order they happened)
    pub fn take_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    /// (unreliable) whether an empty DATA packet is due at once: ACK_EVERY packets came without
    /// one of this side's, so the older ones would pass the bits unacknowledged (or
    /// ACK_EVERY_RELIABLE RELIABLE packets, whose sender waits for the acks)
    pub fn ack_due(&self) -> bool {
        !self.reliable && (self.unacked_rx >= ACK_EVERY || self.unacked_rel >= ACK_EVERY_RELIABLE)
    }

    /// whether a keep-alive is due (nothing sent for keepalive_ms; unreliable: or a RELIABLE
    /// packet waited ACK_DELAY_US for its ack)
    pub fn keepalive_due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_send_us) >= self.set.keepalive_ms as u64 * 1000
            || (!self.reliable && self.unacked_rel > 0 && now.saturating_sub(self.rel_since_us) >= ACK_DELAY_US)
    }

    /// µs since the last packet of the peer that passed (authentic over UDP)
    pub fn quiet_for(&self, now: u64) -> u64 {
        now.saturating_sub(self.last_recv_us)
    }

    /// whether nothing came for timeout_ms
    pub fn timed_out(&self, now: u64) -> bool {
        now.saturating_sub(self.last_recv_us) >= self.set.timeout_ms as u64 * 1000
    }

    /// what the connection counted
    pub fn stats(&self) -> Stats {
        Stats {
            resent: self.rel_tx.resent,
            reliable_queued: self.rel_tx.queued() as u64,
            reassembled: self.frag_rx.completed,
            fragments_dropped: self.frag_rx.dropped,
            reassembly_bytes: self.frag_rx.bytes() as u64,
            ..self.stats
        }
    }

    /// the smoothed round-trip time in ms (0 before the first ack)
    pub fn rtt_ms(&self) -> f32 {
        self.stats.rtt_ms
    }

    /// the sequence number the next packet gets
    pub fn next_seq(&self) -> u16 {
        self.next_seq
    }
}
