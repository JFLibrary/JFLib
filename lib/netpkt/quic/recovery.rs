// recovery -- loss detection and congestion control of QUIC (RFC 9002): the RTT estimate, the
// packets in flight of each packet number space, losses by packet and time threshold, the probe
// timeout with its backoff, NewReno with slow start, recovery periods and persistent congestion,
// and a pacer
//
// Times are microseconds of the caller's monotonic clock.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

/// the packet number spaces (RFC 9000 12.3)
pub const INITIAL: usize = 0;
pub const HANDSHAKE: usize = 1;
pub const APP: usize = 2;

/// RFC 9002 6.1.1: kPacketThreshold
const PACKET_THRESHOLD: u64 = 3;
/// kGranularity (1 ms)
pub const GRANULARITY: u64 = 1_000;
/// kInitialRtt (333 ms)
pub const INITIAL_RTT: u64 = 333_000;
/// kPersistentCongestionThreshold
const PERSISTENT_THRESHOLD: u64 = 3;
/// the packets of a space kept in flight at most (more ack-eliciting packets wait)
pub const MAX_IN_FLIGHT_PACKETS: usize = 16_384;

/// what a packet carried that is sent again when it is lost (or done when it is acknowledged)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    Crypto { level: usize, offset: u64, len: u64 },
    Stream { id: u64, offset: u64, len: u64, fin: bool },
    ResetStream(u64),
    StopSending(u64),
    MaxData,
    MaxStreamData(u64),
    MaxStreams(bool),
    DataBlocked,
    StreamDataBlocked(u64),
    StreamsBlocked(bool),
    NewConnectionId(u64),
    RetireConnectionId(u64),
    HandshakeDone,
    /// a NEW_TOKEN's token (sent again when its packet is lost)
    NewToken(Vec<u8>),
    /// the largest packet number its ACK frame acknowledged (ACKs of ACKs prune the ranges)
    Ack(u64),
    Ping,
    /// a probe of a larger datagram size (its loss is no congestion)
    MtuProbe(usize),
    PathChallenge,
}

/// a packet sent and not yet acknowledged or lost
#[derive(Clone, Debug)]
pub struct SentPacket {
    pub time: u64,
    pub size: usize,
    pub ack_eliciting: bool,
    pub in_flight: bool,
    pub frames: Vec<Sent>,
}

/// one packet number space's packets in flight
#[derive(Default)]
pub struct Space {
    pub sent: BTreeMap<u64, SentPacket>,
    pub largest_acked: Option<u64>,
    pub loss_time: Option<u64>,
    pub last_ack_eliciting: Option<u64>,
    pub ack_eliciting_in_flight: usize,
}

/// what an ACK frame did
#[derive(Default)]
pub struct Acked {
    pub acked: Vec<(u64, SentPacket)>,
    pub lost: Vec<(u64, SentPacket)>,
    /// the RTT was sampled
    pub rtt_sample: bool,
}

/// the RTT estimate (RFC 9002 5)
#[derive(Clone, Copy, Debug)]
pub struct Rtt {
    pub latest: u64,
    pub smoothed: u64,
    pub var: u64,
    pub min: u64,
    pub first: Option<u64>,
}

impl Default for Rtt {
    fn default() -> Rtt {
        Rtt { latest: 0, smoothed: INITIAL_RTT, var: INITIAL_RTT / 2, min: 0, first: None }
    }
}

impl Rtt {
    /// a sample: `ack_delay` (already limited by max_ack_delay once the handshake is confirmed)
    pub fn update(&mut self, latest: u64, ack_delay: u64, now: u64) {
        self.latest = latest;
        if self.first.is_none() {
            self.first = Some(now);
            self.min = latest;
            self.smoothed = latest;
            self.var = latest / 2;
            return;
        }
        self.min = self.min.min(latest);
        let mut adjusted = latest;
        if latest >= self.min + ack_delay {
            adjusted = latest - ack_delay;
        }
        let diff = self.smoothed.abs_diff(adjusted);
        self.var = (3 * self.var + diff) / 4;
        self.smoothed = (7 * self.smoothed + adjusted) / 8;
    }

    /// the PTO's base (RFC 9002 6.2.1): smoothed_rtt + max(4 * rttvar, kGranularity)
    pub fn pto_base(&self) -> u64 {
        self.smoothed + (4 * self.var).max(GRANULARITY)
    }
}

/// NewReno (RFC 9002 7) with a pacer
pub struct Congestion {
    pub max_datagram: usize,
    pub window: usize,
    pub in_flight: usize,
    pub ssthresh: usize,
    pub recovery_start: Option<u64>,
    acked_bytes: usize,
    /// the pacer: when the next packet may leave, and its credit in bytes
    pace_next: u64,
}

impl Congestion {
    pub fn new(max_datagram: usize) -> Congestion {
        Congestion { max_datagram, window: initial_window(max_datagram), in_flight: 0, ssthresh: usize::MAX, recovery_start: None, acked_bytes: 0, pace_next: 0 }
    }

    pub fn minimum(&self) -> usize {
        2 * self.max_datagram
    }

    /// back to the initial values (a new path, RFC 9000 9.4)
    pub fn reset(&mut self) {
        let in_flight = self.in_flight;
        *self = Congestion::new(self.max_datagram);
        self.in_flight = in_flight;
    }

    pub fn can_send(&self, bytes: usize) -> bool {
        self.in_flight + bytes <= self.window
    }

    fn in_recovery(&self, sent: u64) -> bool {
        self.recovery_start.is_some_and(|r| sent <= r)
    }

    pub fn on_sent(&mut self, bytes: usize, now: u64, rtt: &Rtt) {
        self.in_flight += bytes;
        // pacing (RFC 9002 7.7): the window over the smoothed RTT, times 5/4; bursts of 10
        // datagrams pass at once
        let rate_den = (self.window as u64 * 5 / 4).max(1);
        let interval = rtt.smoothed * bytes as u64 / rate_den;
        let burst = rtt.smoothed * (10 * self.max_datagram) as u64 / rate_den;
        self.pace_next = self.pace_next.max(now.saturating_sub(burst)) + interval;
    }

    /// when the pacer lets the next packet go (now or earlier: at once)
    pub fn pace_at(&self) -> u64 {
        self.pace_next
    }

    pub fn on_acked(&mut self, p: &SentPacket) {
        if !p.in_flight {
            return;
        }
        self.in_flight = self.in_flight.saturating_sub(p.size);
        if self.in_recovery(p.time) {
            return;
        }
        if self.window < self.ssthresh {
            self.window += p.size;
        } else {
            // congestion avoidance: one datagram per window acknowledged
            self.acked_bytes += p.size;
            if self.acked_bytes >= self.window {
                self.acked_bytes -= self.window;
                self.window += self.max_datagram;
            }
        }
    }

    /// a congestion event of a packet sent at `sent`
    pub fn on_congestion(&mut self, sent: u64, now: u64) {
        if self.in_recovery(sent) {
            return;
        }
        self.recovery_start = Some(now);
        self.ssthresh = (self.window / 2).max(self.minimum());
        self.window = self.ssthresh;
        self.acked_bytes = 0;
    }

    pub fn on_lost(&mut self, p: &SentPacket) {
        if p.in_flight {
            self.in_flight = self.in_flight.saturating_sub(p.size);
        }
    }

    pub fn on_persistent(&mut self) {
        self.window = self.minimum();
        self.recovery_start = None;
        self.acked_bytes = 0;
    }

    /// a packet that left the count without being acknowledged or lost (keys dropped)
    pub fn on_discarded(&mut self, p: &SentPacket) {
        if p.in_flight {
            self.in_flight = self.in_flight.saturating_sub(p.size);
        }
    }
}

/// RFC 9002 7.2: min(10 * max_datagram_size, max(14720, 2 * max_datagram_size))
pub fn initial_window(max_datagram: usize) -> usize {
    (10 * max_datagram).min(14_720.max(2 * max_datagram))
}

impl Space {
    pub fn on_sent(&mut self, pn: u64, p: SentPacket) {
        if p.ack_eliciting {
            self.last_ack_eliciting = Some(p.time);
            self.ack_eliciting_in_flight += 1;
        }
        self.sent.insert(pn, p);
    }

    /// an ACK frame's ranges [low, high] (highest first) -> the packets newly acknowledged, and
    /// the RTT sample when the largest of them is new and ack-eliciting
    pub fn on_ack(&mut self, ranges: &[(u64, u64)], ack_delay: u64, now: u64, rtt: &mut Rtt) -> Acked {
        let mut out = Acked::default();
        let Some(&(_, largest)) = ranges.first() else { return out };
        if self.largest_acked.is_none_or(|l| largest > l) {
            self.largest_acked = Some(largest);
        }
        for &(low, high) in ranges {
            let pns: Vec<u64> = self.sent.range(low..=high).map(|(k, _)| *k).collect();
            for pn in pns {
                if let Some(p) = self.sent.remove(&pn) {
                    if p.ack_eliciting {
                        self.ack_eliciting_in_flight -= 1;
                    }
                    out.acked.push((pn, p));
                }
            }
        }
        if out.acked.is_empty() {
            return out;
        }
        out.acked.sort_by_key(|(pn, _)| *pn);
        // the RTT: the largest acknowledged is newly acknowledged and one of them elicits ACKs
        if let Some((pn, p)) = out.acked.last() {
            if *pn == largest && out.acked.iter().any(|(_, p)| p.ack_eliciting) {
                rtt.update(now.saturating_sub(p.time), ack_delay, now);
                out.rtt_sample = true;
            }
        }
        out.lost = self.detect_lost(now, rtt);
        out
    }

    /// the packets lost by packet threshold or time threshold (RFC 9002 6.1); sets loss_time to
    /// when the next packet would be
    pub fn detect_lost(&mut self, now: u64, rtt: &Rtt) -> Vec<(u64, SentPacket)> {
        self.loss_time = None;
        let Some(largest) = self.largest_acked else { return Vec::new() };
        // kTimeThreshold 9/8 of the larger of the latest and the smoothed RTT, at least 1 ms
        let delay = ((rtt.latest.max(rtt.smoothed) * 9) / 8).max(GRANULARITY);
        let mut lost = Vec::new();
        let candidates: Vec<u64> = self.sent.range(..=largest).map(|(k, _)| *k).collect();
        for pn in candidates {
            let Some(p) = self.sent.get(&pn) else { continue };
            // the time it has been out (a clock that starts near 0 does not make every packet
            // of its first milliseconds lost)
            if now.saturating_sub(p.time) >= delay || largest >= pn + PACKET_THRESHOLD {
                if let Some(p) = self.sent.remove(&pn) {
                    if p.ack_eliciting {
                        self.ack_eliciting_in_flight -= 1;
                    }
                    lost.push((pn, p));
                }
            } else {
                let t = p.time + delay;
                self.loss_time = Some(self.loss_time.map_or(t, |l| l.min(t)));
            }
        }
        lost
    }

    /// every packet, gone (the space's keys are dropped)
    pub fn discard(&mut self) -> Vec<SentPacket> {
        self.loss_time = None;
        self.last_ack_eliciting = None;
        self.ack_eliciting_in_flight = 0;
        core::mem::take(&mut self.sent).into_values().collect()
    }
}

/// persistent congestion (RFC 9002 7.6): ack-eliciting packets lost over a period longer than
/// (smoothed + max(4 var, 1 ms) + max_ack_delay) * 3 with none acknowledged between them, all
/// sent after the first RTT sample
pub fn persistent(lost: &[(u64, SentPacket)], acked_pns: &[u64], rtt: &Rtt, max_ack_delay: u64) -> bool {
    let Some(first_sample) = rtt.first else { return false };
    let el: Vec<&(u64, SentPacket)> = lost.iter().filter(|(_, p)| p.ack_eliciting && p.time > first_sample).collect();
    if el.len() < 2 {
        return false;
    }
    let duration = (rtt.pto_base() + max_ack_delay) * PERSISTENT_THRESHOLD;
    // the longest run of lost packets with no acknowledged one between them
    let mut start = 0;
    for i in 1..el.len() {
        let broken = acked_pns.iter().any(|a| *a > el[i - 1].0 && *a < el[i].0);
        if broken {
            start = i;
            continue;
        }
        if el[i].1.time - el[start].1.time > duration {
            return true;
        }
    }
    false
}
