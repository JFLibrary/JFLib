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
    /// the ranges its ACK frame reported (an ACK of it: they need no ACK any more)
    Ack(Vec<(u64, u64)>),
    Ping,
    /// a probe of a larger datagram size (its loss is no congestion), and the path it went on
    /// (Conn's path generation: an ACK after a move is not the new path's)
    MtuProbe(usize, u64),
    PathChallenge,
    /// a PATH_RESPONSE (not sent again when lost: the peer's challenge comes again)
    PathResponse,
}

/// a packet sent and not yet acknowledged or lost
#[derive(Clone, Debug)]
pub struct SentPacket {
    pub time: u64,
    pub size: usize,
    pub ack_eliciting: bool,
    pub in_flight: bool,
    pub frames: Vec<Sent>,
    /// the congestion state it went under (the connection counts them: a new path to another
    /// host starts one): a packet of an earlier one is delivered and repaired as any other,
    /// but samples no RTT and moves no window of the path in use now
    pub cc_gen: u64,
}

/// one packet number space's packets in flight
#[derive(Default)]
pub struct Space {
    pub sent: BTreeMap<u64, SentPacket>,
    pub largest_acked: Option<u64>,
    pub loss_time: Option<u64>,
    pub last_ack_eliciting: Option<u64>,
    pub ack_eliciting_in_flight: usize,
    /// persistent congestion across the losses of several ACKs and timers (RFC 9002 7.6.2):
    /// the first ack-eliciting packet of the current run of lost ones (its number, when it
    /// went), and the lowest packet acknowledged since that is above it (it breaks the run for
    /// any loss above it)
    pub run: Option<(u64, u64)>,
    pub run_acked: Option<u64>,
    /// the run's later ack-eliciting losses (number -> send time) not acknowledged since: where
    /// its first is acknowledged late, the next of them begins the run (at most MAX_LOST_TIMES)
    pub run_rest: BTreeMap<u64, u64>,
    /// the packets acknowledged, as ranges, down to the lowest that may still be lost or begin a
    /// run: a run that begins later is broken by one acknowledged above its first packet
    /// before it began too
    pub acked_rec: super::Ranges,
    /// the send times of packets declared lost (by number): an ACK that names one late still
    /// breaks a run of losses of another space between (Conn's acknowledged send times); the
    /// latest MAX_LOST_TIMES, pruned with those times
    pub lost_times: BTreeMap<u64, u64>,
    /// the earliest and latest send time of lost packets lost_times let go (past its limit): a
    /// late ACK of one of them is not seen, so a run of losses across them is not judged -- kept
    /// past the space's keys (discard) until the connection's floor passes it
    pub lost_evicted: Option<(u64, u64)>,
}

/// the lost packets' send times a space keeps for late ACKs
pub const MAX_LOST_TIMES: usize = 4096;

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
        // latest - min (never negative now) against the delay: no sum that could overflow
        if latest - self.min >= ack_delay {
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
#[derive(Clone)]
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

    /// (tests) no packet before `until`
    #[doc(hidden)]
    pub fn test_hold(&mut self, until: u64) {
        self.pace_next = until;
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
        } else if self.sent.len() >= MAX_IN_FLIGHT_PACKETS {
            // ACK-only packets are kept only for the ACKs of ACKs: a peer that acknowledges
            // none of them does not make them pile up -- the oldest goes (ack-eliciting ones
            // are bounded before they are built; a padded one stays, its bytes in flight)
            if let Some(old) = self.sent.iter().find(|(_, q)| !q.ack_eliciting && !q.in_flight).map(|(k, _)| *k) {
                self.sent.remove(&old);
            }
        }
        self.sent.insert(pn, p);
    }

    /// an ACK frame's ranges [low, high] -- every packet it names, one declared lost before
    /// too (a late acknowledgement breaks a run as well, RFC 9002 7.6.2) -- and the lowest packet
    /// the same ACK found lost (out of `sent` already, its run not begun yet): a run of losses is
    /// broken above the lowest of them, a run that begins later too
    pub fn note_acked(&mut self, ranges: &[(u64, u64)], lowest_lost: Option<u64>) {
        for &(lo, hi) in ranges {
            self.acked_rec.insert(lo, hi.saturating_add(1));
        }
        // the run's later losses acknowledged late are none of it any more
        for &(lo, hi) in ranges {
            let gone: Vec<u64> = self.run_rest.range(lo..=hi).map(|(pn, _)| *pn).collect();
            for pn in gone {
                self.run_rest.remove(&pn);
            }
        }
        if let Some((p0, _)) = self.run {
            // the run's first packet acknowledged late: it was not lost (RFC 9002 7.6.2 counts
            // lost packets), so the run begins at its next loss not acknowledged -- none: the
            // next loss begins another
            if ranges.iter().any(|r| r.0 <= p0 && p0 <= r.1) {
                self.run = self.run_rest.pop_first();
                self.run_acked = self.run.and_then(|(pn, _)| self.acked_above(pn));
            } else if let Some(a) = ranges.iter().filter(|r| r.1 > p0).map(|r| r.0.max(p0 + 1)).min() {
                self.run_acked = Some(self.run_acked.map_or(a, |r| r.min(a)));
            }
        }
        // a run begins at a packet lost later (in `sent` now, or this ACK's), or is the one
        // there is while nothing broke it (a broken one keeps its break in run_acked): what is
        // acknowledged below all of them counts no more
        let run_floor = self.run.filter(|_| self.run_acked.is_none()).map(|r| r.0);
        match [self.sent.keys().next().copied(), run_floor, lowest_lost].into_iter().flatten().min() {
            Some(floor) => self.acked_rec.remove(0, floor),
            None => self.acked_rec = super::Ranges::new(),
        }
    }

    /// when the current run of losses began, while a later loss can still extend it: unbroken,
    /// or broken above packets of it still in flight (a run broken below every packet in flight
    /// is over: the next loss begins another)
    pub fn live_run_time(&self) -> Option<u64> {
        let (p0, t0) = self.run?;
        match self.run_acked {
            None => Some(t0),
            Some(a) => (a > p0.saturating_add(1) && self.sent.range(p0 + 1..a).next().is_some()).then_some(t0),
        }
    }

    /// an ACK's ranges [low, high] -> the send times of packets among them that were declared
    /// lost before (taken out of lost_times: an ACK names them late); nothing of the bytes in
    /// flight changes (they left the count when lost)
    pub fn take_late(&mut self, ranges: &[(u64, u64)]) -> Vec<u64> {
        let mut out = Vec::new();
        for &(lo, hi) in ranges {
            let late: Vec<u64> = self.lost_times.range(lo..=hi).map(|(pn, _)| *pn).collect();
            for pn in late {
                out.extend(self.lost_times.remove(&pn));
            }
        }
        out
    }

    /// a lost packet whose send time lies between `from` and `to` may have been acknowledged
    /// late without it being seen (its time let go past MAX_LOST_TIMES): no run of losses
    /// between them is judged persistent on what is not known
    pub fn lost_unknown_between(&self, from: u64, to: u64) -> bool {
        self.lost_evicted.is_some_and(|(lo, hi)| hi > from && lo < to)
    }

    /// the lowest packet acknowledged above pn
    fn acked_above(&self, pn: u64) -> Option<u64> {
        let l = &self.acked_rec.list;
        l.get(l.partition_point(|r| r.1 <= pn.saturating_add(1))).map(|&(s, _)| s.max(pn + 1))
    }

    /// lost packets (of one ACK or one timer) -> persistent congestion over this and earlier
    /// losses (RFC 9002 7.6): two ack-eliciting packets sent after the first RTT sample more
    /// than `duration` apart, none acknowledged between them
    /// -> the send times of the two that establish it.  `broken(from, to)`: a packet of any
    /// space sent between the two send times was acknowledged (RFC 9002 7.6.2: across all
    /// spaces) -- a run so broken begins anew at the loss after the break, so a later pair
    /// may still establish it
    pub fn persistent_over(&mut self, lost: &[(u64, SentPacket)], first_sample: Option<u64>, duration: u64, broken: &dyn Fn(u64, u64) -> bool) -> Option<(u64, u64)> {
        let first = first_sample?;
        let mut el: Vec<(u64, u64)> = lost.iter().filter(|(_, p)| p.ack_eliciting && p.time > first).map(|(pn, p)| (*pn, p.time)).collect();
        el.sort_unstable();
        for (pn, time) in el {
            match self.run {
                Some((p0, t0)) if pn > p0 && self.run_acked.is_none_or(|a| a > pn) => {
                    if broken(t0, time) {
                        self.run = Some((pn, time));
                        self.run_acked = self.acked_above(pn);
                        self.run_rest.clear();
                    } else if time.saturating_sub(t0) > duration {
                        self.run = None;
                        self.run_acked = None;
                        self.run_rest.clear();
                        return Some((t0, time));
                    } else {
                        // a later loss of the run: it begins the run where the first turns out
                        // acknowledged
                        self.run_rest.insert(pn, time);
                        if self.run_rest.len() > MAX_LOST_TIMES {
                            self.run_rest.pop_last();
                        }
                    }
                }
                Some((p0, _)) if pn <= p0 => {}
                _ => {
                    self.run = Some((pn, time));
                    self.run_acked = self.acked_above(pn);
                    self.run_rest.clear();
                }
            }
        }
        None
    }

    /// an ACK frame's ranges [low, high] (highest first) -> the packets newly acknowledged, and
    /// the RTT sample when the largest of them is new, sent under congestion state `cc_gen` (the
    /// path in use) and ack-eliciting
    pub fn on_ack(&mut self, ranges: &[(u64, u64)], ack_delay: u64, now: u64, rtt: &mut Rtt, cc_gen: u64) -> Acked {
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
            if *pn == largest && p.cc_gen == cc_gen && out.acked.iter().any(|(_, p)| p.ack_eliciting) {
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
                    self.lost_times.insert(pn, p.time);
                    if self.lost_times.len() > MAX_LOST_TIMES {
                        if let Some((_, t)) = self.lost_times.pop_first() {
                            self.lost_evicted = Some(self.lost_evicted.map_or((t, t), |(lo, hi)| (lo.min(t), hi.max(t))));
                        }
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
        // no ACK of the space comes any more: its lost packets' times say nothing either; the span
        // of those it let go stays (an ACK of one may have come before, unseen) until the
        // connection's floor passes it
        self.lost_times.clear();
        core::mem::take(&mut self.sent).into_values().collect()
    }
}

/// persistent congestion (RFC 9002 7.6): ack-eliciting packets lost over a period longer than
/// (smoothed + max(4 var, 1 ms) + max_ack_delay) * 3 with none acknowledged between them, all
/// sent after the first RTT sample
pub fn persistent_duration(rtt: &Rtt, max_ack_delay: u64) -> u64 {
    (rtt.pto_base() + max_ack_delay) * PERSISTENT_THRESHOLD
}

/// as persistent_over, within one batch of losses; `acked`: the packets acknowledged, this ACK's
/// and the earlier ones still kept (Space::acked_rec) -- one between two losses breaks their run,
/// as one of another space between their send times does (`broken`), and the next run begins
/// at the loss after it
/// -> the send times of the two that establish it
pub fn persistent(lost: &[(u64, SentPacket)], acked: &super::Ranges, rtt: &Rtt, max_ack_delay: u64, broken: &dyn Fn(u64, u64) -> bool) -> Option<(u64, u64)> {
    let first_sample = rtt.first?;
    let el: Vec<&(u64, SentPacket)> = lost.iter().filter(|(_, p)| p.ack_eliciting && p.time > first_sample).collect();
    if el.len() < 2 {
        return None;
    }
    let duration = (rtt.pto_base() + max_ack_delay) * PERSISTENT_THRESHOLD;
    // the longest run of lost packets with no acknowledged one between them
    let mut start = 0;
    for i in 1..el.len() {
        let (lo, hi) = (el[i - 1].0, el[i].0);
        let l = &acked.list;
        let cut = l.get(l.partition_point(|r| r.1 <= lo.saturating_add(1))).is_some_and(|&(s, _)| s.max(lo + 1) < hi) || broken(el[i - 1].1.time, el[i].1.time);
        if cut {
            start = i;
            continue;
        }
        if el[i].1.time - el[start].1.time > duration {
            return Some((el[start].1.time, el[i].1.time));
        }
    }
    None
}
