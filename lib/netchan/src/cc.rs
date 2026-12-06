// cc -- congestion control of a UDP connection (docs/TRANSPORT.md "Staukontrolle"), without I/O:
// NewReno as QUIC has it (RFC 9002 §7, Appendix B), with pacing (§7.7)
//
//   NewReno::new(mds, now)                 mds: the largest datagram (header, payload, tag)
//   cc.on_sent(bytes, paced, now, srtt_us) -> limited   a packet counted in flight (paced: the
//                                          reliable channel's, which takes the pacer's tokens); whether the window was what
//                                          limited the sender then (only such packets grow it)
//   cc.on_acked(bytes, full, limited)      an ack of a packet in flight (`full`: its full packet
//                                          number, seal::full_pn's, not a time)
//   cc.on_lost(bytes) / congestion(full, next) / persistent()   a packet declared lost, the window's
//                                          answer once per recovery period (by full numbers: `next`
//                                          the number the next packet gets), persistent congestion
//   cc.can_send(now, srtt_us, own)         the window has room (or `own`, the reliable channel's
//                                          bytes in flight, is under half of it) and the pacer a token
//   cc.state(srtt_us, min_rtt_us) -> Congestion   what the app may read (Conn::congestion)
//
// The window starts at min(10 x mds, max(14720, 2 x mds)) bytes and grows by every byte acked in slow
// start, by one datagram per window acked after it (congestion avoidance).  A loss ends slow start:
// the window halves, once per recovery period (only a packet sent after the period began halves it
// again), never below 2 x mds; persistent congestion (every packet over three probe timeouts lost)
// takes it to that minimum, and slow start begins again up to the threshold, which it keeps (none
// when the threshold is the minimum too).  The window grows only while it is what limits the
// sender (§7.8): a game's 60 packets a second leave it as it is.  The pacer spreads the window over
// the round trip at 1.25 x window / srtt (QUIC's N), bursts up to 10 x mds plus 25 ms of the rate
// (and one packet over: a sender with tokens left may send): a caller that polls 60 times a second
// still reaches the rate; only the reliable channel's packets take its tokens (send goes at once).  Bytes in flight are those of packets with
// a payload (DATA, RELIABLE, FRAGMENT); empty DATA (keep-alives and acks) do not count, as QUIC's
// ack-only packets do not.  Unreliable packets take room from the reliable channel, but never more
// than half the window: an app that sends more than the window allows (it only advises send) does
// not starve the reliable channel, which then keeps to half of it.  conn.rs declares losses (a packet behind
// the newest acknowledged one, three numbers or more behind it or sent more than 9/8 of the round trip
// ago; without a newer ack none is) and reports them here; the reliable channel sends what the
// window and the pacer allow, under its own reliable_bytes_per_s as before.

/// what the congestion control of a UDP connection says (Conn::congestion, Client::congestion)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Congestion {
    /// the congestion window: bytes that may be in flight
    pub window: u64,
    /// bytes in flight now (packets with a payload, neither acknowledged nor declared lost)
    pub in_flight: u64,
    /// the pacing rate, 1.25 x window / smoothed round trip (0 before the first round trip)
    pub rate_bytes_per_s: u64,
    /// the smoothed round-trip time (0 before the first)
    pub srtt_ms: f32,
    /// the smallest round-trip time seen
    pub min_rtt_ms: f32,
    /// whether the connection is in slow start (window below the threshold)
    pub slow_start: bool,
    /// losses the window answered (at most one per round trip)
    pub events: u64,
    /// packets declared lost (behind the newest acknowledged one, and three numbers or more behind
    /// it or sent more than 9/8 of the round trip ago)
    pub lost: u64,
}

/// the pacer's multiple of window / srtt (RFC 9002 §7.7)
const PACING_GAIN: f64 = 1.25;
/// the pacer's burst in time of its rate (µs)
const BURST_US: f64 = 25_000.0;

/// NewReno with pacing (see the top of this file)
pub struct NewReno {
    mds: u64,
    cwnd: u64,
    ssthresh: u64,
    in_flight: u64,
    // bytes acked in congestion avoidance since the window last grew
    acked: u64,
    // a packet sent at or before this time (µs) is of the current recovery period
    // the full number of the first packet sent in the current recovery period
    recovery_start: Option<u64>,
    // the pacer's tokens (bytes, below 0: a debt) and when they were last filled
    tokens: f64,
    last_us: u64,
    events: u64,
    lost: u64,
}

impl NewReno {
    /// the control of a connection whose largest datagram has `mds` bytes
    pub fn new(mds: usize, now: u64) -> NewReno {
        let mds = mds.max(64) as u64;
        let cwnd = (10 * mds).min(14_720u64.max(2 * mds));
        NewReno { mds, cwnd, ssthresh: u64::MAX, in_flight: 0, acked: 0, recovery_start: None, tokens: (10 * mds) as f64, last_us: now, events: 0, lost: 0 }
    }

    fn min_window(&self) -> u64 {
        2 * self.mds
    }

    /// the window in bytes
    pub fn window(&self) -> u64 {
        self.cwnd
    }

    /// bytes in flight
    pub fn in_flight(&self) -> u64 {
        self.in_flight
    }

    /// whether `bytes` more would go past the window (with nothing in flight never: a message larger
    /// than the window still goes, alone)
    pub fn full(&self, bytes: u64) -> bool {
        self.in_flight > 0 && self.in_flight.saturating_add(bytes) > self.cwnd
    }

    fn rate(&self, srtt_us: f64) -> f64 {
        // bytes a µs
        if srtt_us > 0.0 { PACING_GAIN * self.cwnd as f64 / srtt_us } else { 0.0 }
    }

    fn refill(&mut self, now: u64, srtt_us: f64) {
        let r = self.rate(srtt_us);
        let dt = now.saturating_sub(self.last_us) as f64;
        self.last_us = now.max(self.last_us);
        if r > 0.0 {
            let cap = (10 * self.mds) as f64 + r * BURST_US;
            let cap = cap.max((10 * self.mds) as f64);
            self.tokens = (self.tokens + r * dt).min(cap);
        } else {
            // no round trip yet: the window alone limits
            self.tokens = (10 * self.mds) as f64;
        }
    }

    /// whether a reliable packet may go now: the window has room (it may go past it by this one
    /// packet), or `own` (the reliable channel's bytes in flight) is under half of it; and the pacer
    /// has a token
    pub fn can_send(&mut self, now: u64, srtt_us: f64, own: u64) -> bool {
        self.refill(now, srtt_us);
        self.window_open(own) && self.tokens >= 0.0
    }

    /// whether the window has room for the reliable channel (its own bytes in flight `own`), the
    /// pacer aside
    pub fn window_open(&self, own: u64) -> bool {
        self.in_flight < self.cwnd || own < self.cwnd / 2
    }

    /// a packet of `bytes` counted in flight (`paced`: the reliable channel's, which takes the
    /// pacer's tokens) -> whether the window was what limited the sender (slow start: half of it in
    /// flight; after it: within a datagram of it)
    pub fn on_sent(&mut self, bytes: u64, paced: bool, now: u64, srtt_us: f64) -> bool {
        self.refill(now, srtt_us);
        if paced {
            self.tokens -= bytes as f64;
        }
        self.in_flight = self.in_flight.saturating_add(bytes);
        if self.cwnd < self.ssthresh { self.in_flight * 2 >= self.cwnd } else { self.in_flight + self.mds > self.cwnd }
    }

    // (by the packets' full numbers, not their times: a packet sent in the tick a recovery period began
    // belongs to it, one before it with the same time does not; CodeRabbit on #74)
    fn in_recovery(&self, full: u64) -> bool {
        self.recovery_start.is_some_and(|first| full < first)
    }

    /// a packet in flight was acknowledged: `full` its full number, `limited` what on_sent said
    pub fn on_acked(&mut self, bytes: u64, full: u64, limited: bool) {
        self.in_flight = self.in_flight.saturating_sub(bytes);
        if !limited || self.in_recovery(full) {
            return;
        }
        if self.cwnd < self.ssthresh {
            self.cwnd = self.cwnd.saturating_add(bytes);
        } else {
            self.acked += bytes;
            if self.acked >= self.cwnd {
                self.acked -= self.cwnd;
                self.cwnd += self.mds;
            }
        }
    }

    /// a packet in flight was declared lost (its bytes leave the flight; congestion() answers)
    pub fn on_lost(&mut self, bytes: u64) {
        self.in_flight = self.in_flight.saturating_sub(bytes);
        self.lost += 1;
    }

    /// a loss of the packet with full number `full` (`next`: the full number the next packet gets) ->
    /// whether a recovery period began: the window halves, unless that packet went before the current
    /// period began
    pub fn congestion(&mut self, full: u64, next: u64) -> bool {
        if self.in_recovery(full) {
            return false;
        }
        self.events += 1;
        self.recovery_start = Some(next);
        self.ssthresh = (self.cwnd / 2).max(self.min_window());
        self.cwnd = self.ssthresh;
        self.acked = 0;
        true
    }

    /// persistent congestion: the smallest window, slow start up to the threshold again (RFC 9002
    /// B.8 keeps the threshold: when it is the smallest window too, the window grows by congestion
    /// avoidance from there)
    pub fn persistent(&mut self) {
        self.cwnd = self.min_window();
        self.recovery_start = None;
        self.acked = 0;
    }

    /// what the app may read
    pub fn state(&self, srtt_us: f64, min_rtt_us: f64) -> Congestion {
        Congestion {
            window: self.cwnd,
            in_flight: self.in_flight,
            rate_bytes_per_s: (self.rate(srtt_us) * 1e6) as u64,
            srtt_ms: (srtt_us / 1000.0) as f32,
            min_rtt_ms: (min_rtt_us / 1000.0) as f32,
            slow_start: self.cwnd < self.ssthresh,
            events: self.events,
            lost: self.lost,
        }
    }
}
