// cctest -- lib/netchan's congestion control (cc.rs, NewReno) on a simulated network with a
// bottleneck: a rate, a drop-tail queue, a delay and random loss per direction, shared by netchan's
// connections and TCP flows.  The independent reference is a TCP Reno of the textbook here (RFC
// 5681 slow start and congestion avoidance, RFC 6582 NewReno fast recovery, RFC 6298 RTO with
// go-back-N, a receiver with delayed acks every two segments or 40 ms), not netchan's code.  As RFC
// 6582 3.2 says, only the first partial ack of a fast recovery resets its timer (RFC 3782's
// "Impatient" variant): resetting it on every one, as before the review of #72, left the model
// repairing one hole a round trip for 20 s after a burst of losses.  Only segments sent for the
// first time are timed (Karn), also after a go-back-N, and a segment that fills all or part of a gap
// is acknowledged at once (RFC 5681 4.2).
//
//   alone, netchan's reliable channel fills the link; on a slow link NewReno loses far less than
//   the fixed pace of before; beside a TCP Reno flow each gets a fair share, two netchan flows too;
//   a rate that halves and comes back; 1 % random loss: as much as TCP Reno gets there; a wide link
//   stays within reliable_bytes_per_s and the server's limits; a game's traffic alone does not grow
//   the window and arrives beside a bulk transfer; congestion() and congestion_limits_send; one
//   connection by hand: at most two probes a timeout, a second without an ack is persistent
//   congestion, an ack between the losses is not, a late ack of a packet declared lost sends
//   nothing again, a pacer in debt with room in the window lets no probe past, two losses of two
//   looks are persistent congestion

use alloc::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::{Ordering, Reverse};

use netchan::endpoint::{ClientConfig, ClientCore, Out, Route, ServerConfig, ServerCore, ServerEvent, State};
use netchan::conn::{Conn, Settings};
use netchan::{reliable, Error};
use plat::net::SocketAddr;

use crate::sim::{client_addr, client_cfg, random32, server_cfg};
use crate::{Ctx, Rng};

/// IPv4 and UDP before a datagram on the wire
const UDP_IP: usize = 28;
/// a TCP segment's payload and its size on the wire, an ack's
const MSS: u64 = 1460;
const SEG_WIRE: usize = 1500;
const ACK_WIRE: usize = 40;

// ------------------------------------------------------------------ the network

/// one direction of a bottleneck: packets wait in a drop-tail queue of `cap` bytes, leave at `rate`
/// bytes a second, arrive `delay` µs later; `loss` drops at random after the queue.  A packet's time
/// to leave is reckoned when its turn comes, at the rate of that moment (a change of the rate reaches
/// the packets already waiting; CodeRabbit on #74: it was fixed when they were queued)
struct Pipe {
    rate: f64,
    delay: u64,
    cap: usize,
    loss: f64,
    // when the last packet left
    busy: u64,
    // when the packet at the head leaves: fixed once its turn has come, at the rate of that moment (a
    // rate that rises while it is on the wire does not move it before the change; CodeRabbit on #74)
    head_leaves: Option<u64>,
    // waiting: when queued, size, where to, what
    queue: VecDeque<(u64, usize, Dest, Load)>,
    queued: usize,
    /// bytes that left the queue (the link's use)
    carried: u64,
    admitted: u64,
    dropped: u64,
}

impl Pipe {
    fn new(rate: f64, delay: u64, cap: usize) -> Pipe {
        Pipe { rate, delay, cap, loss: 0.0, busy: 0, head_leaves: None, queue: VecDeque::new(), queued: 0, carried: 0, admitted: 0, dropped: 0 }
    }

    /// the packets that have left by `now` -> (when they arrive, where to, what) into `out`
    fn serve(&mut self, now: u64, rng: &mut Rng, out: &mut Vec<(u64, Dest, Load)>) {
        while let Some(&(at, size, _, _)) = self.queue.front() {
            let start = at.max(self.busy);
            // (not on the wire yet: its time comes when it starts)
            if start > now {
                break;
            }
            let rate = self.rate;
            let leaves = *self.head_leaves.get_or_insert_with(|| start + (size as f64 * 1e6 / rate) as u64);
            if leaves > now {
                break;
            }
            let Some((_, _, dest, load)) = self.queue.pop_front() else { break };
            self.head_leaves = None;
            self.busy = leaves;
            self.queued -= size;
            self.carried += size as u64;
            if !rng.chance(self.loss) {
                out.push((leaves + self.delay, dest, load));
            }
        }
    }

    /// a packet of `size` bytes at `now` (dropped when the queue has no room for it)
    fn admit(&mut self, now: u64, size: usize, dest: Dest, load: Load, rng: &mut Rng, out: &mut Vec<(u64, Dest, Load)>) {
        self.serve(now, rng, out);
        self.admitted += 1;
        if self.queued + size > self.cap {
            self.dropped += 1;
            return;
        }
        self.queue.push_back((now, size, dest, load));
        self.queued += size;
        // (on an empty wire it starts now: its time is fixed at this rate; a later change of the rate
        // before the next serve moved it back; CodeRabbit on #72)
        if self.queue.len() == 1 {
            self.head_leaves = Some(now.max(self.busy) + (size as f64 * 1e6 / self.rate) as u64);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Dest {
    Server(usize),
    Client(usize),
    TcpRx(usize),
    TcpTx(usize),
}

enum Load {
    Bytes(Vec<u8>),
    Num(u64),
}

struct Ev {
    at: u64,
    order: u64,
    dest: Dest,
    load: Load,
}

impl PartialEq for Ev {
    fn eq(&self, o: &Ev) -> bool {
        (self.at, self.order) == (o.at, o.order)
    }
}
impl Eq for Ev {}
impl PartialOrd for Ev {
    fn partial_cmp(&self, o: &Ev) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Ev {
    fn cmp(&self, o: &Ev) -> Ordering {
        (self.at, self.order).cmp(&(o.at, o.order))
    }
}

// ------------------------------------------------------------------ TCP Reno, the reference

/// one TCP flow with endless data: the sender (RFC 5681, 6582, 6298) and the receiver
struct Tcp {
    cwnd: f64,
    ssthresh: f64,
    una: u64,
    nxt: u64,
    // one past the highest segment ever sent (after go-back-N, segments below it go again)
    high: u64,
    // the segment of the last timeout (another timeout of it keeps ssthresh, RFC 5681 3.1)
    timed_out: Option<u64>,
    dup: u32,
    fr: bool,
    recover: i64,
    // a partial ack came in this fast recovery (only the first resets the timer)
    partial: bool,
    srtt: f64,
    rttvar: f64,
    rto: u64,
    deadline: Option<u64>,
    timed: Option<(u64, u64)>,
    out: Vec<u64>,
    rcv_nxt: u64,
    ooo: BTreeSet<u64>,
    unacked: u32,
    ack_at: Option<u64>,
    acks: Vec<u64>,
}

impl Tcp {
    fn new() -> Tcp {
        Tcp {
            cwnd: 10.0,
            ssthresh: 1e9,
            una: 0,
            nxt: 0,
            high: 0,
            timed_out: None,
            dup: 0,
            fr: false,
            recover: -1,
            partial: false,
            srtt: 0.0,
            rttvar: 0.0,
            rto: 1_000_000,
            deadline: None,
            timed: None,
            out: Vec::new(),
            rcv_nxt: 0,
            ooo: BTreeSet::new(),
            unacked: 0,
            ack_at: None,
            acks: Vec::new(),
        }
    }

    /// bytes the receiver has in order
    fn delivered(&self) -> u64 {
        self.rcv_nxt * MSS
    }

    fn send_more(&mut self, now: u64) {
        while self.nxt - self.una < (self.cwnd.max(1.0)) as u64 {
            // (Karn: only a segment sent for the first time is timed; after go-back-N the ones below
            // high go again.  CodeRabbit on #74)
            if self.timed.is_none() && self.nxt >= self.high {
                self.timed = Some((self.nxt, now));
            }
            self.out.push(self.nxt);
            self.nxt += 1;
            self.high = self.high.max(self.nxt);
            if self.deadline.is_none() {
                self.deadline = Some(now + self.rto);
            }
        }
    }

    fn retransmit(&mut self, seg: u64) {
        self.out.push(seg);
        // (Karn: no sample from a segment that went twice)
        if self.timed.is_some_and(|t| t.0 >= seg) {
            self.timed = None;
        }
    }

    fn sample(&mut self, r: f64) {
        if self.srtt == 0.0 {
            self.srtt = r;
            self.rttvar = r / 2.0;
        } else {
            self.rttvar = 0.75 * self.rttvar + 0.25 * (self.srtt - r).abs();
            self.srtt = 0.875 * self.srtt + 0.125 * r;
        }
        self.rto = ((self.srtt + (4.0 * self.rttvar).max(1000.0)) as u64).max(200_000);
    }

    fn on_ack(&mut self, ack: u64, now: u64) {
        if ack > self.una {
            let acked = (ack - self.una) as f64;
            if let Some((s, t)) = self.timed {
                if ack > s {
                    self.sample(now.saturating_sub(t) as f64);
                    self.timed = None;
                }
            }
            self.una = ack;
            if self.nxt < self.una {
                self.nxt = self.una;
            }
            // (RFC 6582 3.2 step 3: only the first partial ack of a fast recovery resets the timer, so
            // a window with many holes ends in a timeout and slow start, not one hole a round trip)
            let mut reset = true;
            if self.fr {
                if ack as i64 > self.recover {
                    self.fr = false;
                    self.cwnd = self.ssthresh;
                } else {
                    // a partial ack: the next hole at once
                    self.retransmit(ack);
                    self.cwnd = (self.cwnd - acked + 1.0).max(1.0);
                    reset = !self.partial;
                    self.partial = true;
                }
            } else if self.cwnd < self.ssthresh {
                // (appropriate byte counting with L = 2 segments, RFC 3465 2.2, which RFC 5681 3.1 names:
                // an ack of two segments opens two.  Deployed stacks count every acknowledged segment
                // (Linux tcp_slow_start: cwnd + acked); the strict one segment an ack of RFC 5681 makes the
                // reference slower than the TCP netchan meets: at 3 MB/s and 80 ms netchan then got 2.19
                // times its share, here 0.55.  Reviews of #72 and #74 asked for one)
                self.cwnd += acked.min(2.0);
            } else {
                self.cwnd += acked / self.cwnd;
            }
            self.dup = 0;
            if reset || self.nxt == self.una {
                self.deadline = (self.nxt > self.una).then_some(now + self.rto);
            }
        } else if ack == self.una && self.nxt > self.una {
            self.dup += 1;
            if self.dup == 3 && !self.fr && self.una as i64 > self.recover {
                let flight = (self.nxt - self.una) as f64;
                self.ssthresh = (flight / 2.0).max(2.0);
                self.recover = self.nxt as i64 - 1;
                self.retransmit(self.una);
                self.cwnd = self.ssthresh + 3.0;
                self.fr = true;
                self.partial = false;
            } else if self.fr {
                self.cwnd += 1.0;
            }
        }
        self.send_more(now);
    }

    fn on_seg(&mut self, seg: u64, now: u64) {
        if seg == self.rcv_nxt {
            self.rcv_nxt += 1;
            // (a segment that fills all or part of a gap is acknowledged at once, RFC 5681 4.2;
            // CodeRabbit on #74: only one that filled up to a buffered segment was)
            let mut filled = !self.ooo.is_empty();
            while self.ooo.remove(&self.rcv_nxt) {
                self.rcv_nxt += 1;
                filled = true;
            }
            self.unacked += 1;
            if filled || self.unacked >= 2 {
                self.ack_now();
            } else if self.ack_at.is_none() {
                self.ack_at = Some(now + 40_000);
            }
        } else {
            if seg > self.rcv_nxt {
                self.ooo.insert(seg);
            }
            self.ack_now();
        }
    }

    fn ack_now(&mut self) {
        self.acks.push(self.rcv_nxt);
        self.unacked = 0;
        self.ack_at = None;
    }

    fn tick(&mut self, now: u64) {
        if self.ack_at.is_some_and(|t| now >= t) {
            self.ack_now();
        }
        if self.deadline.is_some_and(|d| now >= d) {
            // (a second timeout of the same segment keeps ssthresh, RFC 5681 3.1; recover is the
            // highest segment ever sent, RFC 6582; CodeRabbit on #72)
            if self.timed_out != Some(self.una) {
                let flight = (self.nxt - self.una) as f64;
                self.ssthresh = (flight / 2.0).max(2.0);
            }
            self.timed_out = Some(self.una);
            self.cwnd = 1.0;
            self.recover = self.high.max(self.nxt) as i64 - 1;
            self.fr = false;
            self.dup = 0;
            self.rto = (self.rto * 2).min(60_000_000);
            self.timed = None;
            // go back N
            self.out.push(self.una);
            self.nxt = self.una + 1;
            self.deadline = Some(now + self.rto);
        }
    }
}

// ------------------------------------------------------------------ netchan and TCP on one bottleneck

/// what one flow got: its cumulative bytes at every whole second
#[derive(Default)]
struct Flow {
    total: u64,
    at_s: Vec<u64>,
}

impl Flow {
    /// bytes a second between second `a` and `b`
    fn rate(&self, a: usize, b: usize) -> f64 {
        let at = |s: usize| self.at_s.get(s).or(self.at_s.last()).copied().unwrap_or(0);
        (at(b) - at(a)) as f64 / (b - a).max(1) as f64
    }
}

/// a game's unreliable traffic of a client: what went, what came, how long it took
#[derive(Default)]
struct Game {
    sent: u64,
    got: u64,
    delays: Vec<u64>,
    // only packets sent from then on count (the interval a measurement looks at)
    from: u64,
}

struct Net {
    now: u64,
    t0: u64,
    rng: Rng,
    server: ServerCore,
    clients: Vec<(SocketAddr, ClientCore)>,
    ids: BTreeMap<u32, usize>,
    tcp: Vec<Tcp>,
    up: Pipe,
    down: Pipe,
    heap: BinaryHeap<Reverse<Ev>>,
    order: u64,
    /// per client: a bulk transfer on the reliable channel (its queue kept above this), its goodput
    bulk: Vec<usize>,
    flows: Vec<Flow>,
    tcp_flows: Vec<Flow>,
    game: Vec<Game>,
    /// per client: a game's packets every this many µs (0: none) and their size
    game_every: Vec<(u64, usize)>,
    game_next: Vec<u64>,
    step_n: u64,
}

impl Net {
    fn new(seed: u64, rate: f64, delay: u64, cap: usize, scfg: ServerConfig) -> Net {
        let now = 1_000_000_000;
        let mut secret = [0u8; 32];
        secret[..8].copy_from_slice(&seed.to_le_bytes());
        Net {
            now,
            t0: now,
            rng: Rng::new(seed),
            server: ServerCore::new(scfg, secret, now),
            clients: Vec::new(),
            ids: BTreeMap::new(),
            tcp: Vec::new(),
            up: Pipe::new(rate, delay, cap),
            // the way back: ten times as fast, a deep queue
            down: Pipe::new(rate * 10.0, delay, 1 << 22),
            heap: BinaryHeap::new(),
            order: 0,
            bulk: Vec::new(),
            flows: Vec::new(),
            tcp_flows: Vec::new(),
            game: Vec::new(),
            game_every: Vec::new(),
            game_next: Vec::new(),
            step_n: 0,
        }
    }

    fn client(&mut self, cfg: ClientConfig, bulk: usize) -> usize {
        let i = self.clients.len();
        let mut c = ClientCore::new(cfg, random32(self.rng.next_u64()), false);
        c.start(self.now);
        self.clients.push((client_addr(i), c));
        self.bulk.push(bulk);
        self.flows.push(Flow::default());
        self.game.push(Game::default());
        self.game_every.push((0, 0));
        self.game_next.push(0);
        i
    }

    fn add_tcp(&mut self) {
        self.tcp.push(Tcp::new());
        self.tcp_flows.push(Flow::default());
    }

    fn push_all(&mut self, left: Vec<(u64, Dest, Load)>) {
        for (at, dest, load) in left {
            self.order += 1;
            self.heap.push(Reverse(Ev { at, order: self.order, dest, load }));
        }
    }

    // a packet into one direction's queue: up (to the server, TCP's receiver) or down
    fn send(&mut self, up: bool, size: usize, dest: Dest, load: Load) {
        let mut left = Vec::new();
        let pipe = if up { &mut self.up } else { &mut self.down };
        pipe.admit(self.now, size, dest, load, &mut self.rng, &mut left);
        self.push_all(left);
    }

    fn flush_netchan(&mut self) {
        while let Some(o) = self.server.take_out() {
            if let Out::Send(Route::Udp(a), b) = o {
                if let Some(i) = self.clients.iter().position(|c| c.0 == a) {
                    self.send(false, b.len() + UDP_IP, Dest::Client(i), Load::Bytes(b));
                }
            }
        }
        for i in 0..self.clients.len() {
            while let Some(b) = self.clients[i].1.take_out() {
                self.send(true, b.len() + UDP_IP, Dest::Server(i), Load::Bytes(b));
            }
        }
    }

    fn flush_tcp(&mut self) {
        for i in 0..self.tcp.len() {
            for seg in core::mem::take(&mut self.tcp[i].out) {
                self.send(true, SEG_WIRE, Dest::TcpRx(i), Load::Num(seg));
            }
            for ack in core::mem::take(&mut self.tcp[i].acks) {
                self.send(false, ACK_WIRE, Dest::TcpTx(i), Load::Num(ack));
            }
        }
    }

    fn flush(&mut self) {
        // (who meets the queue first alternates)
        if self.step_n % 2 == 0 {
            self.flush_netchan();
            self.flush_tcp();
        } else {
            self.flush_tcp();
            self.flush_netchan();
        }
    }

    /// the clock on by `dt`: what is due arrives, the endpoints tick, bulk queues are topped up
    fn step(&mut self, dt: u64) {
        self.now += dt;
        self.step_n += 1;
        let now = self.now;
        // (what left the queues by now goes on its way)
        let mut left = Vec::new();
        self.up.serve(now, &mut self.rng, &mut left);
        self.down.serve(now, &mut self.rng, &mut left);
        self.push_all(left);
        while self.heap.peek().is_some_and(|e| e.0.at <= now) {
            let Some(Reverse(e)) = self.heap.pop() else { break };
            match (e.dest, e.load) {
                (Dest::Server(i), Load::Bytes(b)) => {
                    let from = self.clients[i].0;
                    self.server.datagram(from, &b, now);
                }
                (Dest::Client(i), Load::Bytes(b)) => self.clients[i].1.packet(&b, now),
                (Dest::TcpRx(i), Load::Num(s)) => self.tcp[i].on_seg(s, now),
                (Dest::TcpTx(i), Load::Num(a)) => self.tcp[i].on_ack(a, now),
                _ => {}
            }
        }
        self.server.tick(now);
        for c in self.clients.iter_mut() {
            c.1.tick(now);
        }
        for t in self.tcp.iter_mut() {
            t.tick(now);
            t.send_more(now);
        }
        while let Some(e) = self.server.poll_event() {
            match e {
                ServerEvent::Connected { id, addr: Some(a), .. } => {
                    if let Some(i) = self.clients.iter().position(|c| c.0 == a) {
                        self.ids.insert(id, i);
                    }
                }
                ServerEvent::Reliable { id, data } => {
                    if let Some(&i) = self.ids.get(&id) {
                        self.flows[i].total += data.len() as u64;
                    }
                }
                ServerEvent::Message { id, data, .. } => {
                    if let Some(&i) = self.ids.get(&id) {
                        let sent = u64::from_le_bytes(data[..8].try_into().unwrap_or([0; 8]));
                        if sent >= self.game[i].from {
                            self.game[i].got += 1;
                            self.game[i].delays.push(now.saturating_sub(sent));
                        }
                    }
                }
                _ => {}
            }
        }
        for i in 0..self.clients.len() {
            while self.clients[i].1.poll_event().is_some() {}
            if self.clients[i].1.state() != State::Connected {
                continue;
            }
            if self.bulk[i] > 0 && (self.clients[i].1.stats().reliable_queued as usize) < self.bulk[i] {
                let _ = self.clients[i].1.send_reliable(&vec![0x42u8; 16 * 1024], now);
            }
            let (every, size) = self.game_every[i];
            if every > 0 && now >= self.game_next[i] {
                self.game_next[i] = now + every;
                let mut m = vec![0u8; size.max(8)];
                m[..8].copy_from_slice(&now.to_le_bytes());
                if self.clients[i].1.send(&m, now).is_ok() && now >= self.game[i].from {
                    self.game[i].sent += 1;
                }
            }
        }
        self.flush();
        // the flows' cumulative bytes at every whole second
        let s = ((now - self.t0) / 1_000_000) as usize;
        for f in self.flows.iter_mut() {
            while f.at_s.len() <= s {
                f.at_s.push(f.total);
            }
        }
        for (k, f) in self.tcp_flows.iter_mut().enumerate() {
            f.total = self.tcp[k].delivered();
            while f.at_s.len() <= s {
                f.at_s.push(f.total);
            }
        }
    }

    /// connect the clients (at most 10 s), then start the clock of the measurement
    fn settle(&mut self) -> bool {
        for _ in 0..40_000 {
            self.step(250);
            if self.clients.iter().all(|c| c.1.state() == State::Connected) {
                break;
            }
        }
        self.t0 = self.now;
        for f in self.flows.iter_mut().chain(self.tcp_flows.iter_mut()) {
            f.at_s.clear();
        }
        self.clients.iter().all(|c| c.1.state() == State::Connected)
    }

    fn run(&mut self, secs: u64, dt: u64) {
        let end = self.t0 + secs * 1_000_000;
        while self.now < end {
            self.step(dt);
        }
    }
}

fn bulk_server() -> ServerConfig {
    ServerConfig { packets_per_s: 1_000_000, bytes_per_s: 1 << 30, timeout_ms: 30_000, max_connections: 64, max_per_ip: 64, ..server_cfg() }
}

fn bulk_client() -> ClientConfig {
    ClientConfig { packets_per_s: 1_000_000, bytes_per_s: 1 << 30, timeout_ms: 30_000, connect_ms: 30_000, reliable_bytes_per_s: 512 << 20, max_reliable_queued: 64 << 20, ..client_cfg() }
}

/// Jain's fairness index of some rates
fn jain(r: &[f64]) -> f64 {
    let s: f64 = r.iter().sum();
    let q: f64 = r.iter().map(|x| x * x).sum();
    if q == 0.0 { 0.0 } else { s * s / (r.len() as f64 * q) }
}

fn sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = x.max(1.0);
    for _ in 0..60 {
        g = 0.5 * (g + x / g);
    }
    g
}

/// the share of a netchan datagram that is payload (a full RELIABLE packet of 1200 bytes)
const PAYLOAD_SHARE: f64 = 1195.0 / (1229.0 + UDP_IP as f64);

// ------------------------------------------------------------------ the checks

/// alone on 1 MB/s, 40 ms, a queue of one BDP: the link full, the window near what it holds
fn alone(c: &mut Ctx, secs: u64) {
    let (rate, delay) = (1e6, 20_000);
    let mut net = Net::new(1, rate, delay, 40_000, bulk_server());
    net.client(bulk_client(), 1 << 20);
    if !c.check(net.settle(), || String::from("alone: no connection")) {
        return;
    }
    net.run(secs, 250);
    let good = net.flows[0].rate(5, secs as usize);
    let g = net.clients[0].1.congestion().unwrap_or_default();
    let dropped = net.server.stats(1).map_or(0, |s| s.dropped);
    c.check(good >= 0.85 * rate * PAYLOAD_SHARE, || format!("alone: {:.0} B/s of 1 MB/s ({:.0} with the headers)", good, good / PAYLOAD_SHARE));
    // what the path holds: the round trip's bytes and the queue
    let holds = rate * 0.04 + 40_000.0;
    c.check(g.window as f64 >= 0.4 * holds && g.window as f64 <= 3.0 * holds, || format!("alone: a window of {} bytes, the path holds {:.0}", g.window, holds));
    c.check(dropped == 0 && !g.slow_start && g.events > 0, || format!("alone: {} dropped by the server, slow start {}, {} events", dropped, g.slow_start, g.events));
    crate::out(&format!(
        "  cc alone: {:.0} kB/s of 1000 (payload), window {} B, {} losses answered, srtt {:.1} ms (min {:.1}), queue drops {} of {}\n",
        good / 1e3,
        g.window,
        g.events,
        g.srtt_ms,
        g.min_rtt_ms,
        net.up.dropped,
        net.up.admitted
    ));
}

/// 64 kB/s, below reliable_bytes_per_s: the fixed pace of before against NewReno
fn slow_link(c: &mut Ctx, secs: u64) {
    let mut out = Vec::new();
    for cc in [false, true] {
        let scfg = ServerConfig { congestion: cc, ..server_cfg() };
        let ccfg = ClientConfig { congestion: cc, ..client_cfg() };
        let mut net = Net::new(2, 64_000.0, 20_000, 12_000, scfg);
        net.client(ccfg, 1 << 20);
        if !c.check(net.settle(), || format!("slow link (congestion {}): no connection", cc)) {
            return;
        }
        net.run(secs, 500);
        // (over the whole run: the fixed pace delivers in bursts, when a chunk lost long ago comes)
        let good = net.flows[0].rate(0, secs as usize);
        let loss = net.up.dropped as f64 / net.up.admitted.max(1) as f64;
        out.push((good, loss, net.clients[0].1.stats().resent));
    }
    let ((g0, l0, r0), (g1, l1, r1)) = (out[0], out[1]);
    c.check(l1 < 0.1 && l1 * 4.0 < l0, || format!("slow link: NewReno lost {:.1} % at the queue, the fixed pace {:.1} %", l1 * 100.0, l0 * 100.0));
    c.check(g1 >= 0.8 * 64_000.0 * PAYLOAD_SHARE && g1 >= g0, || format!("slow link: NewReno {:.0} B/s, the fixed pace {:.0} B/s of 64 000", g1, g0));
    crate::out(&format!(
        "  cc slow link (64 kB/s): fixed pace {:.1} kB/s, {:.1} % lost, {} chunks again; NewReno {:.1} kB/s, {:.1} % lost, {} chunks again\n",
        g0 / 1e3,
        l0 * 100.0,
        r0,
        g1 / 1e3,
        l1 * 100.0,
        r1
    ));
}

/// netchan beside a TCP Reno flow, and two netchan flows: fair shares
fn fairness(c: &mut Ctx, secs: u64) {
    // (3 MB/s: with every overdue chunk sent as a probe, before the review of #72, netchan took 2.7 x
    // TCP's share there)
    for (rate, delay, label) in [(1e6, 20_000u64, "1 MB/s, 40 ms"), (2e6, 40_000, "2 MB/s, 80 ms"), (3e6, 40_000, "3 MB/s, 80 ms")] {
        let bdp = (rate * 2.0 * delay as f64 / 1e6) as usize;
        let mut net = Net::new(3, rate, delay, bdp, bulk_server());
        net.client(bulk_client(), 1 << 20);
        net.add_tcp();
        if !c.check(net.settle(), || format!("fair {}: no connection", label)) {
            return;
        }
        net.run(secs, 250);
        let from = (secs / 3) as usize;
        let (n, t) = (net.flows[0].rate(from, secs as usize), net.tcp_flows[0].rate(from, secs as usize));
        // (netchan's payload against TCP's: both as bytes on the wire)
        let (nw, tw) = (n / PAYLOAD_SHARE, t * SEG_WIRE as f64 / MSS as f64);
        let ratio = nw / tw.max(1.0);
        // (goodput with each packet's headers, resends not counted: the shares of what arrived, not of
        // the link; the link's use is checked on its own below; CodeRabbit on #72)
        c.check((0.5..=2.0).contains(&ratio) && jain(&[nw, tw]) >= 0.9, || format!("fair {}: netchan {:.0} B/s, TCP Reno {:.0} B/s goodput with headers (ratio {:.2})", label, nw, tw, ratio));
        c.check(nw + tw >= 0.8 * rate, || format!("fair {}: together {:.0} of {:.0} B/s", label, nw + tw, rate));
        crate::out(&format!("  cc fair against TCP Reno, {}: netchan {:.0} kB/s, TCP {:.0} kB/s goodput with headers (ratio {:.2}, Jain {:.3})\n", label, nw / 1e3, tw / 1e3, ratio, jain(&[nw, tw])));
    }
    // two netchan flows, the second starting when the first has had the link to itself for 5 s (it
    // must take its share from a flow that holds the window; CodeRabbit on #74: both started at once)
    let mut net = Net::new(4, 1e6, 20_000, 40_000, bulk_server());
    net.client(bulk_client(), 1 << 20);
    if !c.check(net.settle(), || String::from("two flows: no connection")) {
        return;
    }
    net.run(5, 250);
    net.client(bulk_client(), 1 << 20);
    if !c.check(net.settle(), || String::from("two flows: the second did not connect")) {
        return;
    }
    net.run(secs, 250);
    let from = (secs / 3) as usize;
    let (a, b) = (net.flows[0].rate(from, secs as usize), net.flows[1].rate(from, secs as usize));
    c.check(jain(&[a, b]) >= 0.95, || format!("two netchan flows: {:.0} and {:.0} B/s (Jain {:.3})", a, b, jain(&[a, b])));
    // (and together they use the link: fair shares of almost nothing would pass the index; CodeRabbit
    // on #72)
    c.check(a + b >= 0.8 * 1e6 * PAYLOAD_SHARE, || format!("two netchan flows: together {:.0} B/s of payload on 1 MB/s", a + b));
    crate::out(&format!("  cc two netchan flows on 1 MB/s: {:.0} and {:.0} kB/s (Jain {:.3})\n", a / 1e3, b / 1e3, jain(&[a, b])));
}

/// the test's bottleneck: a packet on the wire keeps the time it got when its turn came; a rate
/// that rises meanwhile reaches the next one (CodeRabbit on #74)
fn pipe_rate(c: &mut Ctx) {
    // (no serve before the change: a packet that goes on an empty wire gets its time when it is
    // queued, the one behind it when its turn comes; CodeRabbit on #72)
    let mut rng = Rng::new(1);
    let mut p = Pipe::new(1e6, 5000, 1 << 20);
    let mut out = Vec::new();
    p.admit(0, 10_000, Dest::Server(0), Load::Num(1), &mut rng, &mut out);
    p.rate = 1e7;
    p.admit(1000, 10_000, Dest::Server(0), Load::Num(2), &mut rng, &mut out);
    p.serve(2000, &mut rng, &mut out);
    let early = out.len();
    p.serve(10_000, &mut rng, &mut out);
    p.serve(11_000, &mut rng, &mut out);
    let at: Vec<u64> = out.iter().map(|o| o.0).collect();
    c.check(early == 0 && at == [15_000, 16_000], || format!("pipe: a rate that rises while a packet is on the wire: {} left by 2 ms, arrivals {:?} (15 000 and 16 000 expected)", early, at));
    // a packet already waiting when the rate changes takes the new rate when its turn comes (CodeRabbit
    // on #72: the second packet above is queued after the change)
    let mut p = Pipe::new(1e6, 5000, 1 << 20);
    let mut out = Vec::new();
    p.admit(0, 10_000, Dest::Server(0), Load::Num(1), &mut rng, &mut out);
    p.admit(0, 10_000, Dest::Server(0), Load::Num(2), &mut rng, &mut out);
    p.rate = 1e7;
    p.serve(10_000, &mut rng, &mut out);
    p.serve(11_000, &mut rng, &mut out);
    let at: Vec<u64> = out.iter().map(|o| o.0).collect();
    c.check(at == [15_000, 16_000], || format!("pipe: a packet waiting when the rate rises: arrivals {:?} (15 000 and 16 000 expected)", at));
}

/// the reference TCP itself (CodeRabbit on #72): a second timeout of the same segment keeps ssthresh
/// (RFC 5681 3.1), and recover is the highest segment ever sent (RFC 6582 3.2 step 4): after the
/// go-back-N an ack of the old flight and three duplicates below that segment start no fast recovery
fn tcp_model(c: &mut Ctx) {
    let mut t = Tcp::new();
    t.send_more(0);
    let first = (t.nxt, t.high, t.out.len());
    t.out.clear();
    t.tick(1_000_000);
    let one = (t.ssthresh, t.recover, t.nxt);
    t.out.clear();
    t.tick(3_000_000);
    let two = (t.ssthresh, t.recover, t.nxt);
    // (segments 0 to 4 of the first flight arrive late: an ack of 5, then three duplicates of it)
    t.on_ack(5, 3_100_000);
    for _ in 0..3 {
        t.on_ack(5, 3_100_000);
    }
    c.check(first == (10, 10, 10) && one == (5.0, 9, 1) && two == (5.0, 9, 1) && !t.fr && t.una == 5, || {
        format!("tcp model: 10 sent {:?}, after a timeout {:?}, after a second {:?}, fast recovery after the late ack {}", first, one, two, t.fr)
    });
}

/// the link's rate halves at a third and comes back at two thirds
fn rate_change(c: &mut Ctx, secs: u64) {
    let mut net = Net::new(5, 1e6, 20_000, 40_000, bulk_server());
    net.client(bulk_client(), 1 << 20);
    if !c.check(net.settle(), || String::from("rate change: no connection")) {
        return;
    }
    let third = secs / 3;
    net.run(third, 250);
    net.up.rate = 0.5e6;
    let (d0, a0) = (net.up.dropped, net.up.admitted);
    net.run(2 * third, 250);
    let (d1, a1) = (net.up.dropped, net.up.admitted);
    net.up.rate = 1e6;
    net.run(secs, 250);
    let t = third as usize;
    let (half, back) = (net.flows[0].rate(t + 3, 2 * t), net.flows[0].rate(2 * t + 3, secs as usize));
    let loss = (d1 - d0) as f64 / (a1 - a0).max(1) as f64;
    c.check(half >= 0.75 * 0.5e6 * PAYLOAD_SHARE && half <= 0.5e6, || format!("rate change: {:.0} B/s at 0.5 MB/s", half));
    c.check(back >= 0.75 * 1e6 * PAYLOAD_SHARE, || format!("rate change: {:.0} B/s when 1 MB/s came back", back));
    c.check(loss < 0.05, || format!("rate change: {:.1} % lost at the queue at half the rate", loss * 100.0));
    crate::out(&format!("  cc rate 1 -> 0.5 -> 1 MB/s: {:.0} kB/s at half, {:.0} kB/s after, {:.2} % lost at half\n", half / 1e3, back / 1e3, loss * 100.0));
}

/// 1 % random loss on a link that loss limits: netchan as much as TCP Reno alone there (and both
/// near Mathis' formula)
fn random_loss(c: &mut Ctx, secs: u64) {
    let (rate, delay, p) = (50e6, 20_000, 0.01);
    let mut got = Vec::new();
    for tcp in [false, true] {
        let mut net = Net::new(6, rate, delay, 1 << 22, bulk_server());
        net.up.loss = p;
        if tcp {
            net.add_tcp();
        } else {
            net.client(bulk_client(), 4 << 20);
        }
        if !c.check(net.settle(), || String::from("random loss: no connection")) {
            return;
        }
        net.run(secs, 250);
        let from = (secs / 4) as usize;
        got.push(if tcp { net.tcp_flows[0].rate(from, secs as usize) * SEG_WIRE as f64 / MSS as f64 } else { net.flows[0].rate(from, secs as usize) / PAYLOAD_SHARE });
    }
    let (n, t) = (got[0], got[1]);
    // Mathis et al.: MSS / RTT x sqrt(3 / 2b) / sqrt(p), b = 2 packets an ack
    let mathis = |mss: f64| mss / 0.04 * sqrt(0.75) / sqrt(p);
    c.check(n / t >= 0.5 && n / t <= 2.0, || format!("1 % loss: netchan {:.0} B/s, TCP Reno {:.0} B/s", n, t));
    c.check(n >= 0.3 * mathis(1257.0) && n <= 3.0 * mathis(1257.0), || format!("1 % loss: netchan {:.0} B/s, Mathis {:.0}", n, mathis(1257.0)));
    crate::out(&format!("  cc 1 % random loss, 40 ms: netchan {:.0} kB/s, TCP Reno {:.0} kB/s, Mathis {:.0} / {:.0} kB/s\n", n / 1e3, t / 1e3, mathis(1257.0) / 1e3, mathis(1500.0) / 1e3));
}

/// a wide link: the defaults' reliable_bytes_per_s and the server's limits hold
fn wide_link(c: &mut Ctx, secs: u64) {
    let mut net = Net::new(7, 100e6, 10_000, 1 << 22, server_cfg());
    net.client(client_cfg(), 2 << 20);
    if !c.check(net.settle(), || String::from("wide link: no connection")) {
        return;
    }
    net.run(secs, 500);
    let good = net.flows[0].rate(4, secs as usize);
    let cap = 128.0 * 1024.0;
    let dropped = net.server.stats(1).map_or(u64::MAX, |s| s.dropped);
    c.check(good <= 1.05 * cap && good >= 0.9 * cap, || format!("wide link: {:.0} B/s against reliable_bytes_per_s {:.0}", good, cap));
    c.check(dropped == 0, || format!("wide link: the server dropped {} packets (its limits)", dropped));
    crate::out(&format!("  cc wide link (100 MB/s), the defaults: {:.1} kB/s (reliable_bytes_per_s 131.1), none dropped by the server: {}\n", good / 1e3, dropped == 0));
}

/// a game's traffic: alone it does not grow the window; beside a bulk transfer it arrives
fn game(c: &mut Ctx, secs: u64) {
    // alone: 60 packets of 200 bytes a second
    let mut net = Net::new(8, 1e6, 20_000, 40_000, bulk_server());
    let ci = net.client(bulk_client(), 0);
    net.game_every[ci] = (16_667, 200);
    if !c.check(net.settle(), || String::from("game: no connection")) {
        return;
    }
    let w0 = net.clients[ci].1.congestion().map_or(0, |g| g.window);
    net.run(secs, 500);
    let g = net.clients[ci].1.congestion().unwrap_or_default();
    let gm = &net.game[ci];
    c.check(g.window == w0 && g.events == 0, || format!("game alone: the window went from {} to {} ({} events)", w0, g.window, g.events));
    c.check(gm.got + 2 >= gm.sent && gm.sent >= 50 * secs, || format!("game alone: {} of {} arrived", gm.got, gm.sent));
    // beside a bulk transfer of another client
    let mut net = Net::new(9, 1e6, 20_000, 40_000, bulk_server());
    let gi = net.client(bulk_client(), 0);
    let bi = net.client(bulk_client(), 1 << 20);
    net.game_every[gi] = (16_667, 200);
    if !c.check(net.settle(), || String::from("game beside bulk: no connection")) {
        return;
    }
    // (the game counted over the same time as the transfer, its last two thirds: a stretch without the
    // bulk load moved the median before; CodeRabbit on #74)
    // (one boundary for both sides, set before the run: a packet sent at it counts as sent and as
    // received, or neither; CodeRabbit on #74: the reset dropped its send and kept its arrival.  The
    // counts start afresh after settle: the game ran while the clients connected, with no boundary)
    net.game[gi] = Game { from: net.t0 + (secs / 3) * 1_000_000, ..Game::default() };
    net.run(secs, 250);
    let measured = secs - secs / 3;
    let gm = &mut net.game[gi];
    let loss = 1.0 - gm.got as f64 / gm.sent.max(1) as f64;
    gm.delays.sort_unstable();
    let p50 = gm.delays.get(gm.delays.len() / 2).copied().unwrap_or(0);
    // (NewReno fills the queue: a game's packet waits behind it, at most 40 ms here)
    let sent = gm.sent;
    // (and the bulk transfer keeps the link busy over the same time: a game beside a stalled one proves
    // nothing; CodeRabbit on #74)
    let bulk = net.flows[bi].rate((secs / 3) as usize, secs as usize);
    c.check(sent >= 50 * measured && loss < 0.05 && p50 <= 20_000 + 45_000 && bulk >= 0.7 * 1e6 * PAYLOAD_SHARE, || {
        format!("game beside bulk: {} sent, {:.1} % lost, median {} µs one way, the bulk transfer {:.0} B/s", sent, loss * 100.0, p50, bulk)
    });
    crate::out(&format!("  cc game traffic: alone the window stays at {} B; beside a bulk transfer {:.1} % lost, median {:.1} ms one way (20 ms + the queue)\n", w0, loss * 100.0, p50 as f64 / 1e3));
}

/// congestion() and congestion_limits_send
fn api(c: &mut Ctx) {
    let mut net = Net::new(10, 1e6, 20_000, 40_000, bulk_server());
    let a = net.client(ClientConfig { congestion_limits_send: true, ..bulk_client() }, 0);
    let s = net.client(ClientConfig { congestion_limits_send: true, ..bulk_client() }, 0);
    let b = net.client(ClientConfig { congestion: false, ..bulk_client() }, 0);
    let d = net.client(bulk_client(), 0);
    if !c.check(net.settle(), || String::from("api: no connection")) {
        return;
    }
    let w = net.clients[a].1.congestion();
    c.check(w.is_some_and(|g| g.window > 0 && g.in_flight == 0), || format!("api: congestion() {:?}", w));
    c.check(net.clients[b].1.congestion().is_none(), || String::from("api: congestion() with congestion off"));
    c.check(net.server.congestion(1).is_some(), || String::from("api: the server's congestion(id)"));
    // (connected first: before Connected it is None anyway)
    let mut stream = ClientCore::new(client_cfg(), [7; 32], true);
    let mut ss = ServerCore::new(bulk_server(), [8; 32], 0);
    ss.stream_open(5, Some(client_addr(9)), 0);
    stream.start(0);
    for _ in 0..3 {
        while let Some(b) = stream.take_out() {
            ss.stream_message(5, &b, 0);
        }
        while let Some(o) = ss.take_out() {
            if let Out::Send(_, b) = o {
                stream.packet(&b, 0);
            }
        }
    }
    c.check(stream.state() == State::Connected && stream.congestion().is_none(), || format!("api: congestion() over a connected stream ({:?})", stream.state()));
    // two messages that fit the window together, without an ack between: both go with the option (a
    // limit that refused anything with bytes in flight would pass the check below; CodeRabbit on #74)
    let now = net.now;
    let small = vec![2u8; 1000];
    let one = net.clients[s].1.send(&small, now);
    let flying = net.clients[s].1.congestion().map_or(0, |g| g.in_flight);
    let two = net.clients[s].1.send(&small, now);
    c.check(one.is_ok() && flying > 0 && two.is_ok(), || format!("api: two small sends with the option: {:?}, {} in flight, {:?}", one, flying, two));
    // a full window: Congested with the option, never without
    // (the first, larger than the window, goes with nothing in flight; the second is refused at once and
    // adds nothing to the flight; CodeRabbit on #72: any refusal from the second on passed)
    let big = vec![1u8; 30_000];
    let first = net.clients[a].1.send(&big, now);
    let flying = net.clients[a].1.congestion().map_or(0, |g| g.in_flight);
    let second = net.clients[a].1.send(&big, now);
    let after = net.clients[a].1.congestion().unwrap_or_default();
    let mut refused_d = 0;
    for _ in 0..10 {
        if net.clients[d].1.send(&big, now).is_err() {
            refused_d += 1;
        }
    }
    c.check(first.is_ok() && second == Err(Error::Congested) && flying > 0 && after.in_flight == flying && refused_d == 0, || {
        format!("api: a second send past the window: {:?} then {:?} (window {}, in flight {} -> {}); {} refused without the option", first, second, after.window, flying, after.in_flight, refused_d)
    });
}

/// review of #72: the rules of one connection, its peer played by hand (no network): probes on a
/// timeout are at most two packets, and persistent congestion takes the window to its minimum
fn conn_rules(c: &mut Ctx) {
    let set = Settings { timeout_ms: 60_000, keepalive_ms: 100, packets_per_s: 1_000_000, bytes_per_s: 1 << 30 };
    let mds = 1229;
    let mut out = Vec::new();
    // a round trip of 50 ms, then reliable chunks until the window is full, never an ack
    let mut a = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = a.write_data(b"x", 0, &mut out);
    a.on_data(0, s0, 0, &[], 50_000);
    let _ = a.send_reliable(&vec![1u8; 200_000], 1200 - reliable::CHUNK_HEAD);
    let mut now = 50_000;
    let mut sent = 0;
    while now < 70_000 {
        while a.write_reliable(now, 1200, &mut out).is_some() {
            sent += 1;
        }
        now += 1000;
    }
    let st = a.congestion().unwrap_or_default();
    let full = st.in_flight >= st.window;
    // a timeout passes: at most two probes, however many chunks are overdue; after the next one two more
    let mut probes = [0; 3];
    for (k, p) in probes.iter_mut().enumerate() {
        now += 1_000_000;
        a.tick(now);
        while *p < 100 && a.write_reliable(now, 1200, &mut out).is_some() {
            *p += 1;
        }
        if k == 1 {
            // (and nothing more before the next timeout)
            let early = a.write_reliable(now + 10_000, 1200, &mut out).is_some();
            *p += early as i32 * 100;
        }
    }
    c.check(full && sent >= 10 && probes.iter().all(|&p| (1..=2).contains(&p)), || format!("conn: {} chunks filled the window ({:?}); probes per timeout {:?} (at most two)", sent, st, probes));
    // a second without an ack: 40 packets 25 ms apart, then an ack of the newest: every packet lost over
    // three probe timeouts is persistent congestion, the smallest window (2 x mds)
    let blackout = |acked_mid: bool| {
        let mut b = Conn::new(1, false, set, 0).with_congestion(mds);
        let mut out = Vec::new();
        let s0 = b.write_data(b"x", 0, &mut out);
        b.on_data(0, s0, 0, &[], 50_000);
        let mut last = s0;
        for i in 1..=40u64 {
            last = b.write_data(&[2u8; 100], 50_000 + i * 25_000, &mut out);
        }
        // (acked_mid: the 20th of the 40 acknowledged too: two runs of 450 ms, shorter than the
        // 480 ms of persistent congestion with these round trips)
        b.on_data(1, last, if acked_mid { 1 << 19 } else { 0 }, &[], 50_000 + 41 * 25_000 + 50_000);
        b.congestion().unwrap_or_default()
    };
    let (all, mid) = (blackout(false), blackout(true));
    c.check(all.window == 2 * mds as u64 && all.lost >= 39, || format!("conn: a second without an ack is persistent congestion: {:?}", all));
    c.check(mid.window > 2 * mds as u64 && mid.lost >= 38, || format!("conn: an ack between the losses is no persistent congestion: {:?}", mid));
    // two losses found in two looks, an ack's and a tick's, with no ack between them and over three
    // probe timeouts apart: persistent congestion too (CodeRabbit on #74: each look saw one alone)
    let mut e = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = e.write_data(b"x", 0, &mut out);
    e.on_data(0, s0, 0, &[], 50_000);
    let _ = e.write_data(&[2u8; 100], 100_000, &mut out);
    let _ = e.write_data(&[2u8; 100], 720_000, &mut out);
    let p3 = e.write_data(&[2u8; 100], 730_000, &mut out);
    e.on_data(1, p3, 0, &[], 760_000);
    let one = e.congestion().unwrap_or_default();
    e.tick(800_000);
    let two = e.congestion().unwrap_or_default();
    c.check(one.lost == 1 && two.lost == 2 && two.window == 2 * mds as u64, || format!("conn: losses of two looks: {:?} after the ack, {:?} after the tick", one, two));
    // a loss acknowledged after all is no bound of a period (CodeRabbit on #74): p1 lost alone, its
    // ack comes late, then p2 is lost 620 ms after it
    let mut e = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = e.write_data(b"x", 0, &mut out);
    e.on_data(0, s0, 0, &[], 50_000);
    let _ = e.write_data(&[2u8; 100], 100_000, &mut out);
    let _ = e.write_data(&[2u8; 100], 720_000, &mut out);
    let p3 = e.write_data(&[2u8; 100], 730_000, &mut out);
    e.on_data(1, p3, 0, &[], 760_000);
    e.on_data(2, p3, 0b10, &[], 770_000);
    e.tick(800_000);
    let late = e.congestion().unwrap_or_default();
    c.check(late.window > 2 * mds as u64, || format!("conn: a loss acknowledged late is no bound: {:?}", late));
    // two close losses in one look, a third 620 ms after the first in the next: persistent (the
    // period stays open across looks; CodeRabbit on #74: the first look forgot its two)
    let mut e = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = e.write_data(b"x", 0, &mut out);
    e.on_data(0, s0, 0, &[], 50_000);
    let _ = e.write_data(&[2u8; 100], 100_000, &mut out);
    let _ = e.write_data(&[2u8; 100], 110_000, &mut out);
    let _ = e.write_data(&[2u8; 100], 720_000, &mut out);
    let p4 = e.write_data(&[2u8; 100], 730_000, &mut out);
    e.on_data(1, p4, 0, &[], 760_000);
    let one = e.congestion().unwrap_or_default();
    e.tick(800_000);
    let two = e.congestion().unwrap_or_default();
    c.check(one.lost == 2 && one.window > 2 * mds as u64 && two.lost == 3 && two.window == 2 * mds as u64, || format!("conn: a period over two looks: {:?} after the ack, {:?} after the tick", one, two));
    // a chunk sent again by its timeout: the loss of its older packet does not make it due a third
    // time (CodeRabbit on #74)
    let mut f = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = f.write_data(b"x", 0, &mut out);
    f.on_data(0, s0, 0, &[], 50_000);
    let _ = f.send_reliable(&[4u8; 100], 1200 - reliable::CHUNK_HEAD);
    let a1 = f.write_reliable(60_000, 1200, &mut out);
    let b1 = f.write_reliable(400_000, 1200, &mut out);
    let _ = f.send_reliable(&vec![5u8; 2000], 1200 - reliable::CHUNK_HEAD);
    let (x1, x2) = (f.write_reliable(400_000, 1200, &mut out), f.write_reliable(400_000, 1200, &mut out));
    if let Some(x2) = x2 {
        f.on_data(1, x2, 0b1, &[], 450_000);
    }
    let third = f.write_reliable(450_000, 1200, &mut out);
    c.check(a1.is_some() && b1.is_some() && x1.is_some() && x2.is_some() && third.is_none(), || format!("conn: a chunk sent again by its timeout, its first packet lost: {:?} {:?} {:?} {:?}, a third time {:?}", a1, b1, x1, x2, third));
    // the newest acknowledged number after a long gap: 33 000 packets without an ack, then one names
    // the newest; the three before it behind count as lost (CodeRabbit on #74: by the half circle the
    // old largest stayed and nothing was found again)
    let mut h = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = h.write_data(b"x", 0, &mut out);
    h.on_data(0, s0, 0, &[], 50_000);
    for _ in 0..33_000 {
        let _ = h.write_data(&[], 60_000, &mut out);
    }
    let mut lastp = 0;
    for _ in 0..6 {
        lastp = h.write_data(&[3u8; 100], 60_000, &mut out);
    }
    h.on_data(1, lastp, 0, &[], 100_000);
    let found = h.congestion().map_or(0, |g| g.lost);
    c.check(found == 3, || format!("conn: losses after 33 000 packets without an ack: {} found (3 expected)", found));
    // a full turn of the numbers: after the ack of 0 exactly 65 536 packets, no ack and no tick between,
    // then the ack of the newest: the three behind it are lost (CodeRabbit on #74: the oldest number in
    // flight and the next were equal again, and the look found nothing)
    let mut h = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = h.write_data(b"x", 0, &mut out);
    h.on_data(0, s0, 0, &[], 50_000);
    for _ in 0..65_530 {
        let _ = h.write_data(&[], 60_000, &mut out);
    }
    let mut lastp = 0;
    for _ in 0..6 {
        lastp = h.write_data(&[3u8; 100], 60_000, &mut out);
    }
    h.on_data(1, lastp, 0, &[], 100_000);
    let found = h.congestion().map_or(0, |g| g.lost);
    c.check(lastp == s0 && found == 3, || format!("conn: losses after a full turn of the numbers: the newest {}, {} found (3 expected)", lastp, found));
    // the same turn, then the ack of 65 535, the one before the newest: the newest acknowledged number
    // is that one, so 65 533 two behind it is not lost yet, only 65 531 and 65 532 (CodeRabbit on #74:
    // the ack of 0 stayed the reference after the turn and counted 65 533 lost)
    let mut h = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = h.write_data(b"x", 0, &mut out);
    h.on_data(0, s0, 0, &[], 50_000);
    for _ in 0..65_530 {
        let _ = h.write_data(&[], 60_000, &mut out);
    }
    let mut ps = Vec::new();
    for _ in 0..6 {
        ps.push(h.write_data(&[3u8; 100], 60_000, &mut out));
    }
    h.on_data(1, 65_535, 0, &[], 100_000);
    let found = h.congestion().map_or(0, |g| g.lost);
    c.check(ps == [65_531, 65_532, 65_533, 65_534, 65_535, 0] && found == 2, || format!("conn: the ack of 65 535 after a full turn: {:?} sent, {} found lost (2 expected)", ps, found));
    // an ack after the decision: p1 and p2 pass out of the bits (lost), a late ack of p2 comes, then p34
    // is lost 620 ms after p1: p2 acknowledged is a bound, no persistent congestion (CodeRabbit on #72
    // and #74: the ack of a packet already decided was not kept)
    let late_after = |ack_p2: bool| {
        let mut e = Conn::new(1, false, set, 0).with_congestion(mds);
        let mut out = Vec::new();
        let s0 = e.write_data(b"x", 0, &mut out);
        e.on_data(0, s0, 0, &[], 50_000);
        let p1 = e.write_data(&[2u8; 100], 100_000, &mut out);
        let p2 = e.write_data(&[2u8; 100], 110_000, &mut out);
        for _ in 0..31 {
            let _ = e.write_data(&[], 120_000, &mut out);
        }
        let _ = e.write_data(&[2u8; 100], 720_000, &mut out);
        let p35 = e.write_data(&[2u8; 100], 730_000, &mut out);
        e.on_data(1, p35, 0, &[], 760_000);
        let one = e.congestion().unwrap_or_default();
        if ack_p2 {
            e.on_data(2, p2, 0, &[], 770_000);
        }
        e.tick(800_000);
        (p1, p35, one, e.congestion().unwrap_or_default())
    };
    let ((p1, p35, one, acked), (_, _, _, not)) = (late_after(true), late_after(false));
    c.check(p35.wrapping_sub(p1) == 34 && one.lost == 2 && acked.lost == 3 && acked.window > 2 * mds as u64 && not.window == 2 * mds as u64, || {
        format!("conn: an ack after the decision: {:?} after the ack, {:?} with the late ack of p2, {:?} without", one, acked, not)
    });
    // the oldest slot of the window: next_seq 1025, packet 1 still in its slot; the ack of 1024 decides
    // it lost with 1020 sent 620 ms later: persistent congestion (CodeRabbit on #74: the distance
    // WINDOW counted as gone)
    let mut e = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = e.write_data(b"x", 0, &mut out);
    e.on_data(0, s0, 0, &[], 50_000);
    let q1 = e.write_data(&[2u8; 100], 100_000, &mut out);
    for _ in 2..1020 {
        let _ = e.write_data(&[], 110_000, &mut out);
    }
    let q1020 = e.write_data(&[2u8; 100], 720_000, &mut out);
    let mut q = 0;
    for _ in 1021..=1024 {
        q = e.write_data(&[], 730_000, &mut out);
    }
    e.on_data(1, q, 0, &[], 760_000);
    let edge = e.congestion().unwrap_or_default();
    c.check(q1 == 1 && q1020 == 1020 && q == 1024 && edge.lost == 2 && edge.window == 2 * mds as u64, || format!("conn: losses at the window's oldest slot: {:?}", edge));
    // fast retransmit with the window still full after the loss: ten chunks in flight, the ack of the
    // fourth declares the first lost; one packet goes past the window at once with that chunk alone,
    // then nothing more until an ack (RFC 9002 7.3.2; CodeRabbit on #72: it waited for the probe
    // timeout)
    let fill = || {
        let mut f = Conn::new(1, false, set, 0).with_congestion(mds);
        let mut out = Vec::new();
        let s0 = f.write_data(b"x", 0, &mut out);
        f.on_data(0, s0, 0, &[], 50_000);
        let _ = f.send_reliable(&vec![6u8; 40 * (1200 - reliable::CHUNK_HEAD)], 1200 - reliable::CHUNK_HEAD);
        let mut seqs = Vec::new();
        while let Some(s) = f.write_reliable(60_000, 1200, &mut out) {
            seqs.push(s);
        }
        (f, seqs)
    };
    let (mut f, seqs) = fill();
    let mut out = Vec::new();
    let full = seqs.len() >= 8;
    if let Some(&fourth) = seqs.get(3) {
        f.on_data(1, fourth, 0, &[], 70_000);
    }
    let before = f.stats().resent;
    let again = f.write_reliable(70_000, 1200, &mut out);
    let resent = f.stats().resent - before;
    let more = f.write_reliable(70_000, 1200, &mut out);
    let st = f.congestion().unwrap_or_default();
    c.check(full && st.lost == 1 && again.is_some() && resent == 1 && more.is_none(), || {
        format!("conn: fast retransmit with the window full: {} in flight, {:?}, sent again {:?} ({} chunks), then {:?}", seqs.len(), st, again, resent, more)
    });
    // a recovery period begins with the packets sent after it, by full number: a packet sent in the
    // tick of the loss and lost later halves the window again (CodeRabbit on #74: by time it counted as
    // the old period's)
    let mut r = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = r.write_data(b"x", 0, &mut out);
    r.on_data(0, s0, 0, &[], 50_000);
    let mut q = 0;
    for _ in 0..4 {
        q = r.write_data(&[2u8; 100], 100_000, &mut out);
    }
    r.on_data(1, q, 0, &[], 160_000);
    let first = r.congestion().unwrap_or_default();
    let p5 = r.write_data(&[2u8; 100], 160_000, &mut out);
    let mut p8 = 0;
    for _ in 0..3 {
        p8 = r.write_data(&[2u8; 100], 200_000, &mut out);
    }
    // (the ack of p8 names p6 and p7 in its bits: only p5 is lost)
    r.on_data(2, p8, 0b11, &[], 260_000);
    let second = r.congestion().unwrap_or_default();
    c.check(p8.wrapping_sub(p5) == 3 && first.events == 1 && second.events == 2 && second.window < first.window, || format!("conn: a loss of a packet sent in the tick of the last: {:?}, then {:?}", first, second));
    // persistent congestion answered for one run of losses keeps a later run, after an ack, that has not
    // reached the threshold yet: its next loss makes it persistent too (CodeRabbit on #74: clear()
    // dropped it).  1 and 2 lost 620 ms apart, 3 acknowledged, 4 lost; then four full packets acked
    // grow the window, and the same ack declares 5 lost, sent 570 ms after 4: the smallest window again
    // (without the run kept, the loss only halved the grown window)
    let mut pr = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = pr.write_data(b"x", 0, &mut out);
    pr.on_data(0, s0, 0, &[], 50_000);
    let _ = pr.write_data(&[2u8; 100], 100_000, &mut out);
    let _ = pr.write_data(&[2u8; 100], 720_000, &mut out);
    let _ = pr.write_data(&[2u8; 100], 725_000, &mut out);
    let _ = pr.write_data(&[2u8; 100], 730_000, &mut out);
    let _ = pr.write_data(&[2u8; 100], 1_300_000, &mut out);
    let p6 = pr.write_data(&[2u8; 100], 1_305_000, &mut out);
    // (the ack of 6 names 3 in its bits)
    pr.on_data(1, p6, 1 << 2, &[], 1_310_000);
    let first = pr.congestion().unwrap_or_default();
    let mut g = 0;
    for _ in 0..4 {
        g = pr.write_data(&[3u8; 1200], 1_310_000, &mut out);
    }
    pr.on_data(2, g, 0b111, &[], 1_340_000);
    let again = pr.congestion().unwrap_or_default();
    c.check(first.window == 2 * mds as u64 && again.lost == first.lost + 1 && again.window == 2 * mds as u64, || {
        format!("conn: a later run of losses kept: {:?} after the first, {:?} after 5 was lost", first, again)
    });
    // with_congestion a second time keeps the flight it counts (it began a new count, and an ack of an
    // older packet took the newer one's bytes; CodeRabbit on #74)
    let mut w2 = Conn::new(1, false, set, 0).with_congestion(mds);
    let a1 = w2.write_data(&[3u8; 100], 0, &mut out);
    let mut w2 = w2.with_congestion(mds);
    let _ = w2.write_data(&[3u8; 100], 0, &mut out);
    w2.on_data(0, a1, 0, &[], 50_000);
    let left = w2.congestion().map_or(0, |g| g.in_flight);
    c.check(left > 100, || format!("conn: with_congestion twice, one of two packets acknowledged: {} bytes in flight", left));
    // a recovery period begun by deciding the packet whose slot a new one takes begins with that new
    // packet: lost later, it halves the window again (CodeRabbit on #72: the boundary was the number
    // after it)
    let mut o = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = o.write_data(b"x", 0, &mut out);
    o.on_data(0, s0, 0, &[], 50_000);
    let _ = o.write_data(&[2u8; 100], 100_000, &mut out);
    for _ in 2..=1024 {
        let _ = o.write_data(&[], 100_000, &mut out);
    }
    let taker = o.write_data(&[2u8; 100], 200_000, &mut out);
    let one = o.congestion().unwrap_or_default();
    let mut last = 0;
    for _ in 0..3 {
        last = o.write_data(&[2u8; 100], 210_000, &mut out);
    }
    o.on_data(1, last, 0b11, &[], 260_000);
    let two = o.congestion().unwrap_or_default();
    c.check(taker == 1025 && one.events == 1 && two.events == 2, || format!("conn: the packet that took a lost one's slot, lost too: {:?}, then {:?}", one, two));
    // persistent congestion needs three probe timeouts as the probes count them (reliable::rto_us, at
    // least 50 ms): two losses 130 ms apart at a round trip of 10 ms are not it (CodeRabbit on #72: a
    // threshold of its own, without the floor, made them it)
    let mut lo = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = lo.write_data(b"x", 0, &mut out);
    lo.on_data(0, s0, 0, &[], 10_000);
    let _ = lo.write_data(&[2u8; 100], 20_000, &mut out);
    let _ = lo.write_data(&[2u8; 100], 150_000, &mut out);
    let mut l5 = 0;
    for _ in 0..3 {
        l5 = lo.write_data(&[2u8; 100], 155_000, &mut out);
    }
    lo.on_data(1, l5, 0b11, &[], 165_000);
    let short = lo.congestion().unwrap_or_default();
    c.check(short.lost == 2 && short.window > 2 * mds as u64, || format!("conn: two losses 130 ms apart at 10 ms round trips: {:?}", short));
    // the pause before the next round of probes runs from the last probe: one chunk overdue first, the
    // others 10 ms later (CodeRabbit on #72: it ran from the round's start, and a flush could send a
    // third probe)
    // (all of the first fill acknowledged but its last: that one is overdue first)
    let (mut f, xs) = fill();
    if xs.len() >= 3 {
        let n = xs.len() - 2;
        f.on_data(1, xs[n], (1u32 << n) - 1, &[], 70_000);
    }
    // (the window filled again at the pacer's speed: until 30 ms pass without a packet)
    let (mut now, mut quiet) = (70_000u64, 0);
    while quiet < 30 {
        let mut sent = false;
        while f.write_reliable(now, 1200, &mut out).is_some() {
            sent = true;
        }
        quiet = if sent { 0 } else { quiet + 1 };
        now += 1000;
    }
    let st = f.stats();
    let rto = netchan::reliable::rto_us(st.rtt_ms as f64 * 1000.0, st.rtt_var_ms as f64 * 1000.0);
    let mut probes: Vec<u64> = Vec::new();
    let mut most = 0;
    while now < 70_000 + 8 * rto && probes.len() < 4 {
        now += 1000;
        f.tick(now);
        let mut k = 0;
        while f.write_reliable(now, 1200, &mut out).is_some() {
            probes.push(now);
            k += 1;
        }
        most = most.max(k);
    }
    let gap = probes.get(2).zip(probes.get(1)).map_or(0, |(b, a)| b - a);
    c.check(probes.len() >= 3 && probes[1] > probes[0] && most <= 2 && gap + 1000 >= 2 * rto, || {
        format!("conn: probes at {:?} µs, a timeout of {} µs: the next round two timeouts after the last probe ({} µs), at most {} in one go", probes, rto, gap, most)
    });
    // the probes' backoff: no ack after the window filled; the first round when a chunk is a timeout
    // overdue, the second two timeouts after it, the third four (CodeRabbit on #72: the second came
    // after one)
    let (mut f, _) = fill();
    let rto = netchan::reliable::rto_us(50_000.0, 25_000.0);
    let mut rounds: Vec<u64> = Vec::new();
    let mut now = 60_000u64;
    while now < 60_000 + 10 * rto && rounds.len() < 3 {
        now += 1000;
        f.tick(now);
        let mut sent = false;
        while f.write_reliable(now, 1200, &mut out).is_some() {
            sent = true;
        }
        if sent {
            rounds.push(now);
        }
    }
    let gaps: Vec<u64> = rounds.windows(2).map(|w| w[1] - w[0]).collect();
    c.check(rounds.len() == 3 && rounds[0] - 60_000 >= rto && gaps[0] >= 2 * rto && gaps[1] >= 4 * rto, || {
        format!("conn: probe rounds at {:?} µs (a timeout of {} µs: the second two after the first, the third four)", rounds, rto)
    });
    // a packet sent in the same tick as the first round trip's measure counts for persistent
    // congestion: it and one 670 ms later lost with no ack between (CodeRabbit on #72: the time alone
    // left it out)
    let mut e = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = e.write_data(b"x", 0, &mut out);
    e.on_data(0, s0, 0, &[], 50_000);
    let _ = e.write_data(&[2u8; 100], 50_000, &mut out);
    let _ = e.write_data(&[2u8; 100], 720_000, &mut out);
    let p3 = e.write_data(&[2u8; 100], 730_000, &mut out);
    e.on_data(1, p3, 0, &[], 760_000);
    e.tick(800_000);
    let tick = e.congestion().unwrap_or_default();
    c.check(tick.lost == 2 && tick.window == 2 * mds as u64, || format!("conn: a loss sent in the tick of the first round trip: {:?}", tick));
    // a remembered loss belongs to its packet: after a full turn its slot holds another packet with the
    // same number, and the old loss is no bound of a new period (CodeRabbit on #72)
    let mut e = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = e.write_data(b"x", 0, &mut out);
    e.on_data(0, s0, 0, &[], 50_000);
    let _ = e.write_data(&[2u8; 100], 100_000, &mut out);
    let _ = e.write_data(&[], 100_000, &mut out);
    let _ = e.write_data(&[], 100_000, &mut out);
    let p4 = e.write_data(&[2u8; 100], 700_000, &mut out);
    e.on_data(1, p4, 0, &[], 760_000);
    let first = e.congestion().unwrap_or_default();
    let mut last = 0;
    for _ in 0..65_533 {
        last = e.write_data(&[], 800_000, &mut out);
    }
    let mut q = 0;
    for _ in 0..4 {
        q = e.write_data(&[2u8; 100], 900_000, &mut out);
    }
    e.on_data(2, q, 0, &[], 950_000);
    let turned = e.congestion().unwrap_or_default();
    c.check(first.lost == 1 && last == 1 && q == 5 && turned.lost == 2 && turned.window > 2 * mds as u64, || {
        format!("conn: a loss remembered over a full turn: {:?} first, {:?} after (the old loss must not bound a period)", first, turned)
    });
    // probes used up; a late ack of a packet declared lost early ends them (CodeRabbit on #74: only
    // an ack of a packet still in flight did)
    let mut g = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = g.write_data(b"x", 0, &mut out);
    g.on_data(0, s0, 0, &[], 50_000);
    let _ = g.send_reliable(&vec![6u8; 100_000], 1200 - reliable::CHUNK_HEAD);
    let mut xs = Vec::new();
    while let Some(s) = g.write_reliable(60_000, 1200, &mut out) {
        xs.push(s);
    }
    if let Some(&last) = xs.last() {
        g.on_data(1, last, 0, &[], 110_000);
    }
    while g.write_reliable(110_000, 1200, &mut out).is_some() {}
    let t = 1_200_000;
    g.tick(t);
    let mut probes = 0;
    while probes < 10 && g.write_reliable(t, 1200, &mut out).is_some() {
        probes += 1;
    }
    let blocked = g.write_reliable(t, 1200, &mut out).is_none();
    if let Some(&x0) = xs.first() {
        g.on_data(2, x0, 0, &[], t);
    }
    let freed = g.write_reliable(t, 1200, &mut out).is_some();
    // (the pacer lets ordinary packets go first, then two probes)
    c.check(xs.len() >= 10 && probes >= 2 && blocked && freed, || format!("conn: a late ack of a packet lost early: {} sent, {} probes, blocked {}, a probe again after the ack {}", xs.len(), probes, blocked, freed));
    // the same after the bits passed the packet (decided lost, DONE): its late ack ends the probes too,
    // once (CodeRabbit on #74: only sent_acked was set, and the probes waited for the old backoff)
    let mut g = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = g.write_data(b"x", 0, &mut out);
    g.on_data(0, s0, 0, &[], 50_000);
    let _ = g.send_reliable(&vec![6u8; 100_000], 1200 - reliable::CHUNK_HEAD);
    let mut xs = Vec::new();
    while let Some(s) = g.write_reliable(60_000, 1200, &mut out) {
        xs.push(s);
    }
    let mut e = 0;
    for _ in 0..33 {
        e = g.write_data(&[], 100_000, &mut out);
    }
    g.on_data(1, e, 0, &[], 110_000);
    while g.write_reliable(110_000, 1200, &mut out).is_some() {}
    let t = 1_200_000;
    g.tick(t);
    let mut probes = 0;
    while probes < 10 && g.write_reliable(t, 1200, &mut out).is_some() {
        probes += 1;
    }
    let blocked = g.write_reliable(t, 1200, &mut out).is_none();
    let passed = xs.first().is_some_and(|&x0| e.wrapping_sub(x0) > 32);
    if let Some(&x0) = xs.first() {
        g.on_data(2, x0, 0, &[], t);
    }
    let freed = g.write_reliable(t, 1200, &mut out).is_some();
    c.check(xs.len() >= 10 && passed && probes >= 2 && blocked && freed, || {
        format!("conn: a late ack of a packet the bits passed: {} sent, passed {}, {} probes, blocked {}, a probe again after the ack {}", xs.len(), passed, probes, blocked, freed)
    });
    // a packet declared lost early (three newer acknowledged) whose ack comes after all: its chunks
    // are not sent again (a review of #72: the packet was forgotten, the late ack found nothing)
    let mut b = Conn::new(1, false, set, 0).with_congestion(mds);
    let s0 = b.write_data(b"x", 0, &mut out);
    b.on_data(0, s0, 0, &[], 50_000);
    let _ = b.send_reliable(&vec![2u8; 6000], 1200 - reliable::CHUNK_HEAD);
    let mut seqs = Vec::new();
    while let Some(s) = b.write_reliable(50_000, 1200, &mut out) {
        seqs.push(s);
    }
    let last = seqs.last().copied().unwrap_or(0);
    b.on_data(1, last, 0b111, &[], 100_000);
    let lost = b.congestion().map_or(0, |g| g.lost);
    let open = b.stats().reliable_queued;
    b.on_data(2, last, 0b11111, &[], 101_000);
    let again = b.write_reliable(101_000, 1200, &mut out);
    // (and nothing is left queued: the transfer is done, not only put off; CodeRabbit on #72)
    let left = b.stats().reliable_queued;
    c.check(seqs.len() == 6 && lost == 2 && open > 0 && again.is_none() && left == 0, || format!("conn: a late ack of two packets declared lost: {} packets, {} declared lost, {} -> {} queued, sent again {:?}", seqs.len(), lost, open, left, again));
    // a pacer in debt with room in the window and chunks overdue: no probes past the pacer, the next
    // packet waits for its tokens (at most one packet's worth; two probes made it two or more).  A
    // link without loss and a round trip of 200 ms first (every packet acknowledged a round trip
    // after it went), so the window grows past the pacer's burst
    let limits = reliable::Limits { max_message: 1 << 20, max_queued: 64 << 20, bytes_per_s: 1 << 30 };
    let mut d = Conn::new(1, false, set, 0).with_congestion(mds).with_reliable(limits);
    let rtt = 200_000u64;
    let mut peer = 0u16;
    let s0 = d.write_data(b"x", 0, &mut out);
    d.on_data(peer, s0, 0, &[], rtt);
    peer += 1;
    for _ in 0..4 {
        let _ = d.send_reliable(&vec![3u8; 1 << 20], 1200 - reliable::CHUNK_HEAD);
    }
    let mut t = rtt;
    let mut q: VecDeque<(u64, u16)> = VecDeque::new();
    while t < rtt + 2_000_000 {
        while let Some(s) = d.write_reliable(t, 1200, &mut out) {
            q.push_back((t + rtt, s));
        }
        while q.front().is_some_and(|x| x.0 <= t) {
            if let Some((_, s)) = q.pop_front() {
                d.on_data(peer, s, u32::MAX, &[], t);
                peer = peer.wrapping_add(1);
            }
        }
        t += 1000;
    }
    // what is in flight is acknowledged, nothing new goes; then the link falls silent: two bursts
    // 30 ms apart that are never acknowledged, and well past their timeout one more
    while let Some((at, s)) = q.pop_front() {
        d.on_data(peer, s, u32::MAX, &[], at);
        peer = peer.wrapping_add(1);
        t = t.max(at);
    }
    let mut burst = |d: &mut Conn, t: u64| {
        let mut n = 0;
        while n < 400 && d.write_reliable(t, 1200, &mut out).is_some() {
            n += 1;
        }
        n
    };
    let (n1, n2) = (burst(&mut d, t), burst(&mut d, t + 30_000));
    t += 630_000;
    let at = burst(&mut d, t);
    let g = d.congestion().unwrap_or_default();
    let pkt = 1213.0 * 1e6 / g.rate_bytes_per_s.max(1) as f64;
    let wait = (20..50_000u64).step_by(20).find(|&dt| d.write_reliable(t + dt, 1200, &mut out).is_some());
    c.check(g.in_flight < g.window && at > 0 && wait.is_some_and(|w| (w as f64) < 1.5 * pkt), || {
        format!("conn: a pacer in debt with room in the window: {} + {} overdue, {} sent then, window {} in flight {}, the next after {:?} µs (one packet's tokens: {:.0} µs)", n1, n2, at, g.window, g.in_flight, wait, pkt)
    });
}

pub fn run(quick: bool) -> Ctx {
    let mut c = Ctx::new("cc", quick);
    conn_rules(&mut c);
    tcp_model(&mut c);
    pipe_rate(&mut c);
    let secs = if quick { 20 } else { 45 };
    alone(&mut c, secs);
    slow_link(&mut c, secs);
    fairness(&mut c, if quick { 30 } else { 60 });
    rate_change(&mut c, if quick { 30 } else { 60 });
    random_loss(&mut c, secs);
    wide_link(&mut c, if quick { 15 } else { 30 });
    game(&mut c, if quick { 10 } else { 20 });
    api(&mut c);
    c
}
