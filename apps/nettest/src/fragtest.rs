// fragtest -- lib/netchan's unreliable messages over one payload (frag.rs) on the simulated network
// of sim.rs.  The reference is the bookkeeping here: each message's number, length and pieces,
// against what arrived and what the acks claimed.
//
//   a message arrives at most once, whole and unchanged, or not at all, under the number send gave
//   it; every send is decided exactly once (Delivered only for a message that arrived, no event for
//   the numbers of its other pieces); with loss the share of whole messages follows (1 - p)^pieces;
//   the borders (one payload goes as DATA, one byte more as two pieces, 255 pieces, max_unreliable
//   and a byte more, max_unreliable 0); a receiver with a smaller max_unreliable drops what is over
//   it and keeps the connection; over a stream in order, each Delivered once; hostile peers: a flood
//   of first pieces, pieces that fill the memory, pieces that never complete, malformed heads and
//   counts that differ

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use netchan::endpoint::{ClientConfig, ClientCore, ClientEvent, Out, Route, ServerConfig, ServerCore, ServerEvent, State};
use netchan::frag::{FRAG_HEAD, MAX_PIECES, SLOTS};
use netchan::packet::{self, Packet};
use netchan::{Error, Reason, Stats};

use crate::reltest::{body, number};
use crate::sim::{client_addr, client_cfg, server_cfg, Sim, Weather, CLEAR};
use crate::{Ctx, Rng};

fn generous(s: ServerConfig) -> ServerConfig {
    ServerConfig { packets_per_s: 1_000_000, bytes_per_s: 1 << 30, timeout_ms: 30_000, ..s }
}

fn generous_client(c: ClientConfig) -> ClientConfig {
    ClientConfig { packets_per_s: 1_000_000, bytes_per_s: 1 << 30, timeout_ms: 30_000, connect_ms: 30_000, ..c }
}

/// a connected client on a sim -> (sim, client index, server id)
fn connect(seed: u64, w: Weather, scfg: ServerConfig, ccfg: ClientConfig) -> Option<(Sim, usize, u32)> {
    let mut sim = Sim::new(seed, w, scfg);
    // (the numbers of empty DATA from the first packet on: the ledgers know keep-alives by them)
    sim.empty = Some(Default::default());
    let ci = sim.add_client(client_addr(0), ccfg);
    sim.settle(30_000);
    let sid = sim.server_events().iter().find_map(|e| if let ServerEvent::Connected { id, .. } = e { Some(*id) } else { None })?;
    (sim.clients[ci].1.state() == State::Connected).then_some((sim, ci, sid))
}

/// the bookkeeping of one direction: what went out under which numbers, what came, what the acks said
#[derive(Default)]
struct Book {
    /// the first piece's number -> the message
    sent: BTreeMap<u16, u64>,
    /// the numbers of the other pieces (no event may name them)
    others: BTreeSet<u16>,
    /// each message's pieces (1: DATA) and its length as sent
    pieces: BTreeMap<u64, usize>,
    lens: BTreeMap<u64, usize>,
    arrived: BTreeSet<u64>,
    delivered: BTreeSet<u64>,
    lost: BTreeSet<u64>,
    bad: u64,
    // decisions for a number that went neither in a message nor as empty DATA
    unknown: u64,
    false_delivered: u64,
    twice: u64,
    other_events: u64,
}

impl Book {
    fn on_send(&mut self, seq: u16, id: u64, pieces: usize, len: usize) {
        self.lens.insert(id, len);
        // (a number comes again after 65536 packets: what went out 49152 numbers ago is forgotten)
        for k in 0..pieces as u16 {
            let far = seq.wrapping_add(16384).wrapping_add(k);
            self.sent.remove(&far);
            self.others.remove(&far);
        }
        self.sent.insert(seq, id);
        for k in 1..pieces as u16 {
            self.others.insert(seq.wrapping_add(k));
        }
        self.pieces.insert(id, pieces);
    }

    fn on_arrive(&mut self, seq: u16, data: &[u8]) {
        // (the bytes as sent: its number and the length it went with, not the length it claims)
        match number(data) {
            Some(id) if self.sent.get(&seq) == Some(&id) && self.lens.get(&id).is_some_and(|&l| body(id, l) == data) => {
                if !self.arrived.insert(id) {
                    self.bad += 1;
                }
            }
            _ => self.bad += 1,
        }
    }

    fn on_decided(&mut self, seq: u16, delivered: bool, empty: &BTreeSet<u16>) {
        if self.others.contains(&seq) {
            self.other_events += 1;
            return;
        }
        // (a number neither in a message nor of an empty DATA is an error; CodeRabbit on #72)
        let Some(&id) = self.sent.get(&seq) else {
            self.unknown += !empty.contains(&seq) as u64;
            return;
        };
        if delivered && !self.arrived.contains(&id) {
            self.false_delivered += 1;
        }
        let first = if delivered { !self.lost.contains(&id) && self.delivered.insert(id) } else { !self.delivered.contains(&id) && self.lost.insert(id) };
        if !first {
            self.twice += 1;
        }
    }
}

/// the pieces of a message of `len` bytes with payloads of `room` (1: one DATA packet)
fn pieces_of(len: usize, room: usize) -> usize {
    if len <= room { 1 } else { len.div_ceil(room - FRAG_HEAD) }
}

/// `n` unreliable messages each way under `w`, one every `every_us`, of at most `max_pieces`
/// pieces (a third of them single packets)
fn exchange(c: &mut Ctx, name: &str, seed: u64, w: Weather, n: usize, every_us: u64, max_pieces: usize) {
    let Some((mut sim, ci, sid)) = connect(seed, w, generous(server_cfg()), generous_client(client_cfg())) else {
        c.check(false, || format!("{}: no connection", name));
        return;
    };
    let room = sim.clients[ci].1.max_payload();
    let piece = room - FRAG_HEAD;
    let most = sim.clients[ci].1.max_unreliable();
    let mut rng = Rng::new(seed ^ 0xf4a6);
    let (mut up, mut down) = (Book::default(), Book::default());
    let (mut next_up, mut next_down) = (0u64, 1u64 << 40);
    let mut refused = 0u32;
    let t0 = sim.now;
    let mut t_next = sim.now;
    let end_send = t0 + n as u64 * every_us;
    let size = |rng: &mut Rng| {
        if rng.below(3) == 0 {
            12 + rng.below(room - 11)
        } else {
            let k = 2 + rng.below(max_pieces - 1);
            (piece * (k - 1) + 1 + rng.below(piece)).min(most)
        }
    };
    // sending, then eight seconds more: every piece is acknowledged or passed by
    while sim.now < end_send + 8_000_000 {
        if sim.now >= t_next && sim.now < end_send {
            t_next += every_us;
            let len = size(&mut rng);
            match sim.clients[ci].1.send(&body(next_up, len), sim.now) {
                Ok(seq) => up.on_send(seq, next_up, pieces_of(len.max(12), room), len),
                Err(_) => refused += 1,
            }
            next_up += 1;
            let len = size(&mut rng);
            match sim.server.send(sid, &body(next_down, len), sim.now) {
                Ok(seq) => down.on_send(seq, next_down, pieces_of(len.max(12), room), len),
                Err(_) => refused += 1,
            }
            next_down += 1;
            sim.flush();
        }
        sim.step(500);
        let none = BTreeSet::new();
        let evs = sim.server_events();
        let empty_down = sim.empty.as_ref().map_or(&none, |e| &e[1]);
        for e in evs {
            match e {
                ServerEvent::Message { seq, data, .. } => up.on_arrive(seq, &data),
                ServerEvent::Delivered { seq, .. } => down.on_decided(seq, true, empty_down),
                ServerEvent::Lost { seq, .. } => down.on_decided(seq, false, empty_down),
                ServerEvent::Disconnected { reason, .. } => {
                    c.check(false, || format!("{}: the server lost the client: {:?}", name, reason));
                }
                _ => {}
            }
        }
        let evs = sim.client_events(ci);
        let empty_up = sim.empty.as_ref().map_or(&none, |e| &e[0]);
        for e in evs {
            match e {
                ClientEvent::Message { seq, data } => down.on_arrive(seq, &data),
                ClientEvent::Delivered(seq) => up.on_decided(seq, true, empty_up),
                ClientEvent::Lost(seq) => up.on_decided(seq, false, empty_up),
                ClientEvent::Disconnected(r) => {
                    c.check(false, || format!("{}: the client was disconnected: {:?}", name, r));
                }
                _ => {}
            }
        }
    }
    c.check(refused == 0, || format!("{}: {} sends refused", name, refused));
    let mut whole = 0usize;
    for (dir, b) in [("up", &up), ("down", &down)] {
        let decided = b.delivered.len() + b.lost.len();
        c.check(b.bad == 0, || format!("{} {}: {} messages damaged, under a wrong number or twice", name, dir, b.bad));
        c.check(b.false_delivered == 0, || format!("{} {}: {} Delivered for messages that never arrived", name, dir, b.false_delivered));
        c.check(b.twice == 0, || format!("{} {}: {} messages decided twice", name, dir, b.twice));
        c.check(b.other_events == 0, || format!("{} {}: {} events named a piece other than the first", name, dir, b.other_events));
        c.check(b.unknown == 0, || format!("{} {}: {} events named a number that went neither in a message nor as empty DATA", name, dir, b.unknown));
        c.check(decided == b.pieces.len(), || format!("{} {}: {} of {} messages decided", name, dir, decided, b.pieces.len()));
        // whole messages against (1 - p)^pieces: within four standard deviations
        let (mut want, mut var) = (0.0f64, 0.0f64);
        for &k in b.pieces.values() {
            let q = libm_pow(1.0 - w.loss, k as i32);
            want += q;
            var += q * (1.0 - q);
        }
        let got = b.arrived.len() as f64;
        let slack = 4.0 * sqrt(var) + 2.0;
        c.check((got - want).abs() <= slack, || format!("{} {}: {} whole messages, {:.1} expected (± {:.1})", name, dir, got, want, slack));
        if w.loss == 0.0 {
            c.check(b.arrived.len() == b.pieces.len() && b.lost.is_empty(), || format!("{} {}: {} of {} arrived, {} lost without loss", name, dir, b.arrived.len(), b.pieces.len(), b.lost.len()));
        }
        whole += b.arrived.len();
    }
    let (cs, ss) = (sim.clients[ci].1.stats(), sim.server.stats(sid).unwrap_or_default());
    c.check(cs.fragmented > 0 && ss.fragmented > 0, || format!("{}: nothing sent in pieces ({} / {})", name, cs.fragmented, ss.fragmented));
    c.check(cs.reassembly_bytes == 0 && ss.reassembly_bytes == 0, || format!("{}: {} / {} bytes still held after the timeout", name, cs.reassembly_bytes, ss.reassembly_bytes));
    crate::out(&format!(
        "  frag {}: {} messages each way up to {} pieces, {} whole, {} + {} put together, {} + {} dropped incomplete\n",
        name,
        n,
        max_pieces,
        whole,
        cs.reassembled,
        ss.reassembled,
        cs.fragments_dropped,
        ss.fragments_dropped
    ));
}

fn libm_pow(x: f64, n: i32) -> f64 {
    let mut r = 1.0;
    for _ in 0..n {
        r *= x;
    }
    r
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

/// the kinds of the datagrams the client put on the wire since the tap was set
fn kinds(sim: &mut Sim) -> Vec<u8> {
    sim.tap.replace(Vec::new()).unwrap_or_default().iter().filter_map(|b| b.first().map(|k| k & 0x0f)).collect()
}

/// the borders: one payload, one byte more, 255 pieces, max_unreliable, 0
fn borders(c: &mut Ctx) {
    let big = MAX_PIECES * (1200 - FRAG_HEAD);
    let scfg = ServerConfig { max_unreliable: big + 1000, ..generous(server_cfg()) };
    let ccfg = ClientConfig { max_unreliable: big + 1000, ..generous_client(client_cfg()) };
    let Some((mut sim, ci, sid)) = connect(90, CLEAR, scfg, ccfg) else {
        c.check(false, || String::from("borders: no connection"));
        return;
    };
    let room = sim.clients[ci].1.max_payload();
    c.check(room == 1200, || format!("borders: the payload is {}", room));
    c.check(sim.clients[ci].1.max_unreliable() == big && sim.server.max_unreliable(sid) == Some(big), || {
        format!("borders: max_unreliable {} / {:?}, {} expected", sim.clients[ci].1.max_unreliable(), sim.server.max_unreliable(sid), big)
    });
    let cases: [(usize, usize, u8); 4] = [(1200, 1, packet::KIND_DATA), (1201, 2, packet::KIND_FRAGMENT), (2 * 1198 + 1, 3, packet::KIND_FRAGMENT), (big, MAX_PIECES, packet::KIND_FRAGMENT)];
    for (k, &(len, n, kind)) in cases.iter().enumerate() {
        sim.tap = Some(Vec::new());
        let msg = body(k as u64, len);
        let seq = sim.clients[ci].1.send(&msg, sim.now);
        sim.flush();
        let wire = kinds(&mut sim);
        let ours: Vec<u8> = wire.iter().copied().filter(|&x| x == packet::KIND_DATA || x == packet::KIND_FRAGMENT).collect();
        c.check(ours.len() == n && ours.iter().all(|&x| x == kind), || format!("borders: {} bytes went as {:?}, {} of kind {} expected", len, ours, n, kind));
        let mut got = Vec::new();
        let mut decided = Vec::new();
        for _ in 0..4000 {
            sim.step(1000);
            for e in sim.server_events() {
                if let ServerEvent::Message { seq, data, .. } = e {
                    got.push((seq, data));
                }
            }
            for e in sim.client_events(ci) {
                match e {
                    ClientEvent::Delivered(s) if Ok(s) == seq => decided.push(true),
                    ClientEvent::Lost(s) if Ok(s) == seq => decided.push(false),
                    _ => {}
                }
            }
        }
        c.check(got.len() == 1 && Ok(got[0].0) == seq && got[0].1 == msg, || format!("borders: {} bytes arrived {} times (once, whole, under the number of send expected)", len, got.len()));
        c.check(decided == [true], || format!("borders: {} bytes decided {:?} (Delivered once expected, nothing lost)", len, decided));
    }
    let now = sim.now;
    c.check(sim.clients[ci].1.send(&body(9, big + 1), now) == Err(Error::Size), || String::from("borders: more than 255 pieces is Size"));
    c.check(sim.server.send(sid, &body(9, big + 1), now) == Err(Error::Size), || String::from("borders: the server's more than 255 pieces is Size"));
    // max_unreliable itself and a byte more; 0: no pieces
    let Some((mut sim, ci, sid)) = connect(91, CLEAR, generous(server_cfg()), generous_client(client_cfg())) else {
        c.check(false, || String::from("borders: no second connection"));
        return;
    };
    let now = sim.now;
    let max = netchan::conn::MAX_UNRELIABLE;
    c.check(sim.clients[ci].1.send(&body(1, max), now).is_ok(), || String::from("borders: max_unreliable goes"));
    c.check(sim.clients[ci].1.send(&body(1, max + 1), now) == Err(Error::Size), || String::from("borders: max_unreliable + 1 is Size"));
    c.check(sim.server.send(sid, &body(1, max + 1), now) == Err(Error::Size), || String::from("borders: the server's max_unreliable + 1 is Size"));
    c.check(sim.clients[ci].1.send(&[], now) == Err(Error::Size), || String::from("borders: empty is Size"));
    let Some((mut sim, ci, sid)) = connect(92, CLEAR, ServerConfig { max_unreliable: 0, ..generous(server_cfg()) }, ClientConfig { max_unreliable: 0, ..generous_client(client_cfg()) }) else {
        c.check(false, || String::from("borders: no third connection"));
        return;
    };
    let now = sim.now;
    c.check(sim.clients[ci].1.send(&body(1, 1201), now) == Err(Error::Size) && sim.clients[ci].1.send(&body(1, 1200), now).is_ok(), || String::from("borders: max_unreliable 0 takes one payload, no more"));
    c.check(sim.server.send(sid, &body(1, 1201), now) == Err(Error::Size), || String::from("borders: the server's max_unreliable 0"));
    let mut fresh = ClientCore::new(client_cfg(), [1; 32], false);
    c.check(fresh.send(&body(1, 5000), 0) == Err(Error::NotConnected) && fresh.max_unreliable() == 0, || String::from("borders: before Connected"));
}

/// a client with a larger max_unreliable than the server's: the server drops it whole and stays
fn mismatch(c: &mut Ctx) {
    let Some((mut sim, ci, sid)) = connect(93, CLEAR, ServerConfig { max_unreliable: 20_000, ..generous(server_cfg()) }, ClientConfig { max_unreliable: 80_000, ..generous_client(client_cfg()) }) else {
        c.check(false, || String::from("mismatch: no connection"));
        return;
    };
    let ok = sim.clients[ci].1.send(&body(1, 50_000), sim.now).is_ok() && sim.clients[ci].1.send(&body(2, 15_000), sim.now).is_ok();
    let mut got = Vec::new();
    let mut gone = false;
    for _ in 0..2000 {
        sim.step(1000);
        for e in sim.server_events() {
            match e {
                ServerEvent::Message { data, .. } => got.push(data),
                ServerEvent::Disconnected { .. } => gone = true,
                _ => {}
            }
        }
    }
    let st = sim.server.stats(sid).unwrap_or_default();
    c.check(ok && got.len() == 1 && got[0] == body(2, 15_000) && !gone, || format!("mismatch: the server got {:?} (disconnected {})", got.iter().map(|d| (number(d), d.len())).collect::<Vec<_>>(), gone));
    c.check(st.fragments_dropped == 1 && st.reassembly_bytes == 0, || format!("mismatch: {} dropped, {} bytes held", st.fragments_dropped, st.reassembly_bytes));
}

/// review of #70: the pieces go in the client's max_payload as it gave it (a reliable chunk needs
/// more, and its room once let pieces of 6 bytes go to a client of 3); the capacity saturates
fn small_client(c: &mut Ctx) {
    let Some((mut sim, ci, sid)) = connect(94, CLEAR, generous(server_cfg()), ClientConfig { max_payload: 3, ..generous_client(client_cfg()) }) else {
        c.check(false, || String::from("small client: no connection"));
        return;
    };
    let now = sim.now;
    let sent = sim.server.send(sid, &[9u8; 7], now);
    let mut got = Vec::new();
    for _ in 0..500 {
        sim.step(1000);
        for e in sim.client_events(ci) {
            if let ClientEvent::Message { data, .. } = e {
                got.push(data);
            }
        }
    }
    let dropped = sim.clients[ci].1.stats().dropped;
    c.check(sim.server.max_payload(sid) == Some(3) && sent.is_ok() && got == [alloc::vec![9u8; 7]] && dropped == 0, || {
        format!("small client: max_payload {:?}, 7 bytes {:?}, came {:?}, {} dropped (pieces of one byte each)", sim.server.max_payload(sid), sent, got, dropped)
    });
    let Some((mut sim, _ci, sid)) = connect(95, CLEAR, generous(server_cfg()), ClientConfig { max_payload: 2, ..generous_client(client_cfg()) }) else {
        c.check(false, || String::from("small client: no second connection"));
        return;
    };
    let now = sim.now;
    c.check(sim.server.send(sid, &[9u8; 3], now) == Err(Error::Size) && sim.server.send(sid, &[9u8; 2], now).is_ok(), || String::from("small client: a payload of 2 has no room for pieces"));
    c.check(netchan::frag::largest(usize::MAX / 2, usize::MAX) == usize::MAX && netchan::frag::largest(1200, 0) == 1200, || String::from("frag::largest: saturating, not wrapping"));
    let w = netchan::frag::largest_within(1 << 20, 8192);
    c.check(netchan::frag::wire_len(w, 8192) <= 1 << 20 && netchan::frag::wire_len(w + 1, 8192) > 1 << 20, || format!("frag::largest_within: {}", w));
    // (a budget above what 255 pieces carry: wire_len is not monotonic there, the answer stays within
    // the pieces; 67 987 came back, whose pieces take 68 595 bytes)
    let w = netchan::frag::largest_within(68_000, 256);
    // (253 pieces of 254 bytes and their 15 of head each: 64 205 is the most, CodeRabbit on #74)
    c.check(w == 64_205 && w <= netchan::frag::largest(256, usize::MAX) && netchan::frag::wire_len(w, 256) <= 68_000, || format!("frag::largest_within(68 000, 256): {} ({} on the stream)", w, netchan::frag::wire_len(w, 256)));
}

/// pieces over a stream (WebSocket): in order, each Delivered once, never Lost
fn stream(c: &mut Ctx, n: usize) {
    let scfg = ServerConfig { max_stream_payload: 8192, ..generous(server_cfg()) };
    let mut server = ServerCore::new(scfg, [3u8; 32], 0);
    let mut cl = ClientCore::new(generous_client(client_cfg()), [98; 32], true);
    let mut now = 1_000_000u64;
    server.stream_open(7, Some(client_addr(0)), now);
    cl.start(now);
    let mut rng = Rng::new(61);
    let (mut sent, mut got, mut sid) = (Vec::new(), Vec::new(), None);
    let mut decided: BTreeMap<u16, u32> = BTreeMap::new();
    let (mut lost, mut max_packet) = (0u32, 0usize);
    for step in 0..400_000u32 {
        now += 250;
        while let Some(b) = cl.take_out() {
            server.stream_message(7, &b, now);
        }
        while let Some(o) = server.take_out() {
            if let Out::Send(Route::Stream(7), b) = o {
                max_packet = max_packet.max(b.len());
                cl.packet(&b, now);
            }
        }
        server.tick(now);
        cl.tick(now);
        while let Some(e) = server.poll_event() {
            match e {
                ServerEvent::Connected { id, .. } => sid = Some(id),
                ServerEvent::Delivered { seq, .. } => *decided.entry(seq).or_default() += 1,
                ServerEvent::Lost { .. } => lost += 1,
                _ => {}
            }
        }
        while let Some(e) = cl.poll_event() {
            if let ClientEvent::Message { seq, data } = e {
                got.push((seq, data));
            }
        }
        if let Some(id) = sid {
            if step % 8 == 0 && sent.len() < n {
                let len = 1 + rng.below(60_000);
                if let Ok(seq) = server.send(id, &body(sent.len() as u64, len), now) {
                    sent.push((seq, len));
                }
            }
        }
        if got.len() == n && step % 1000 == 0 && sent.iter().all(|s| decided.contains_key(&s.0)) {
            break;
        }
    }
    // each in order, under the number send gave it, with the bytes it went with
    let in_order = got.len() == sent.len() && got.iter().zip(sent.iter()).enumerate().all(|(i, ((gs, d), (ss, len)))| gs == ss && *d == body(i as u64, *len));
    c.check(got.len() == n && in_order, || format!("stream: {} of {} messages, in order and unchanged {}", got.len(), n, in_order));
    // (and none for the numbers of the other pieces, CodeRabbit on #74; keep-alives may have theirs)
    let others: BTreeSet<u16> = sent.iter().flat_map(|&(s, len)| (1..netchan::frag::pieces(len, 8192).unwrap_or(1)).map(move |k| s.wrapping_add(k as u16))).collect();
    let stray = decided.keys().filter(|s| others.contains(s)).count();
    c.check(lost == 0 && stray == 0 && sent.iter().all(|s| decided.get(&s.0) == Some(&1)), || format!("stream: {} lost, {} sends not Delivered once, {} Delivered for other pieces", lost, sent.iter().filter(|s| decided.get(&s.0) != Some(&1)).count(), stray));
    c.check(max_packet <= 8192 + packet::DATA_HEADER, || format!("stream: a packet of {} bytes over max_stream_payload 8192", max_packet));
}

/// a client on a stream that writes what it likes, and the server under it
struct Rogue {
    server: ServerCore,
    sid: u32,
    now: u64,
    gone: Option<Reason>,
    messages: Vec<(u16, Vec<u8>)>,
}

impl Rogue {
    fn new(scfg: ServerConfig) -> Rogue {
        let mut server = ServerCore::new(scfg, [3u8; 32], 0);
        let mut cl = ClientCore::new(client_cfg(), [5; 32], true);
        let now = 1_000_000;
        server.stream_open(9, Some(client_addr(1)), now);
        cl.start(now);
        while let Some(b) = cl.take_out() {
            server.stream_message(9, &b, now);
        }
        while server.take_out().is_some() {}
        let sid = core::iter::from_fn(|| server.poll_event()).find_map(|e| if let ServerEvent::Connected { id, .. } = e { Some(id) } else { None }).unwrap_or(0);
        Rogue { server, sid, now, gone: None, messages: Vec::new() }
    }

    fn raw(&mut self, seq: u16, payload: &[u8]) {
        self.now += 10;
        let b = Packet::Fragment { token: 0, seq, ack: 0xffff, bits: 0, payload }.to_vec(false);
        self.server.stream_message(9, &b, self.now);
        self.take();
    }

    /// an empty DATA packet (it moves the receive window)
    fn data(&mut self, seq: u16) {
        self.now += 10;
        let b = Packet::Data { token: 0, seq, ack: 0xffff, bits: 0, payload: &[] }.to_vec(false);
        self.server.stream_message(9, &b, self.now);
        self.take();
    }

    fn piece(&mut self, seq: u16, index: u8, count: u8, data: &[u8]) {
        let mut p = Vec::with_capacity(FRAG_HEAD + data.len());
        p.push(index);
        p.push(count);
        p.extend_from_slice(data);
        self.raw(seq, &p);
    }

    fn take(&mut self) {
        while self.server.take_out().is_some() {}
        while let Some(e) = self.server.poll_event() {
            match e {
                ServerEvent::Message { seq, data, .. } => self.messages.push((seq, data)),
                ServerEvent::Disconnected { reason, .. } => self.gone = Some(reason),
                _ => {}
            }
        }
    }

    fn wait(&mut self, us: u64) {
        self.now += us;
        self.server.tick(self.now);
        self.take();
    }

    fn stats(&self) -> Stats {
        self.server.stats(self.sid).unwrap_or_default()
    }
}

fn hostile(c: &mut Ctx) {
    let scfg = ServerConfig { max_stream_payload: 64 * 1024, max_unreliable: 1 << 20, ..generous(server_cfg()) };
    // a good message, its pieces out of order: whole under its first number
    let mut r = Rogue::new(scfg);
    let msg = body(7, 2500);
    r.piece(12, 2, 3, &msg[2000..]);
    r.piece(10, 0, 3, &msg[..1000]);
    r.piece(11, 1, 3, &msg[1000..2000]);
    c.check(r.messages == [(10, msg.clone())] && r.gone.is_none(), || format!("hostile: three pieces out of order gave {} messages (gone {:?})", r.messages.len(), r.gone));
    // a flood of first pieces: at most SLOTS under way, the connection stays
    let mut r = Rogue::new(scfg);
    let piece = [0x5au8; 1000];
    let mut worst = 0u64;
    let n = c.n(10_000).max(1000);
    for k in 0..n {
        r.piece(100 + k as u16, 0, 255, &piece);
        worst = worst.max(r.stats().reassembly_bytes);
    }
    let st = r.stats();
    c.check(worst <= (SLOTS * 1000) as u64 && r.gone.is_none(), || format!("hostile: a flood of {} first pieces held up to {} bytes (gone {:?})", n, worst, r.gone));
    c.check(st.fragments_dropped as usize == n - SLOTS && r.messages.is_empty(), || format!("hostile: {} of {} dropped, {} messages", st.fragments_dropped, n, r.messages.len()));
    // pieces that fill the memory: never more than 4 x max_unreliable; a whole message still gets through
    let scfg2 = ServerConfig { max_unreliable: 100_000, ..scfg };
    let mut r = Rogue::new(scfg2);
    let big = alloc::vec![0x33u8; 60_000];
    let mut worst = 0u64;
    let mut seq = 500u16;
    for _ in 0..c.n(400).max(80) {
        // the first of two pieces of 60 000 each time, the second never
        r.piece(seq, 0, 2, &big);
        seq = seq.wrapping_add(2);
        worst = worst.max(r.stats().reassembly_bytes);
    }
    c.check(worst <= 400_000 && worst >= 300_000 && r.gone.is_none() && r.messages.is_empty(), || format!("hostile: first pieces of 60 000 held up to {} bytes (at most 400 000; gone {:?})", worst, r.gone));
    let whole = body(3, 99_000);
    r.piece(seq, 0, 2, &whole[..60_000]);
    r.piece(seq.wrapping_add(1), 1, 2, &whole[60_000..]);
    c.check(r.messages.len() == 1 && r.messages[0] == (seq, whole), || String::from("hostile: a message of 99 000 after the flood did not arrive"));
    // a piece before the last that says the message is over max_unreliable: dropped at once, its
    // later pieces too, counted once
    let mut r = Rogue::new(scfg2);
    for k in 0..5u8 {
        r.piece(800 + k as u16, k, 200, &big);
    }
    let st = r.stats();
    c.check(st.fragments_dropped == 1 && st.reassembly_bytes == 0 && r.gone.is_none(), || format!("hostile: 200 pieces of 60 000 promised: {} dropped, {} bytes held", st.fragments_dropped, st.reassembly_bytes));
    // never complete, over UDP (a stream waits, below): gone after a second; a late piece of it more
    // than a second after the drop, still inside the receive window, starts nothing and the message
    // counts once (a review of #72: the memory of a dropped message ended with the timeout too).  The
    // reassembly itself, as a UDP connection has it
    let mut ra = netchan::frag::Reassembly::new(1 << 20);
    let piece = |i: u8, n: u8, d: &[u8]| {
        let mut p = alloc::vec![i, n];
        p.extend_from_slice(d);
        p
    };
    let t0 = 1_000_000u64;
    let first = ra.take(40, &piece(0, 3, &[1u8; 500]), 40, t0);
    ra.expire(40, t0 + 500_000);
    let held = ra.bytes();
    ra.expire(40, t0 + 1_100_000);
    let (after, dropped) = (ra.bytes(), ra.dropped);
    c.check(first == Ok(None) && held == 500 && after == 0 && dropped == 1, || format!("hostile: an incomplete message held {} bytes after 0.5 s, {} after 1.1 s, {} dropped", held, after, dropped));
    let late = ra.take(41, &piece(1, 3, &[1u8; 500]), 41, t0 + 2_200_000);
    let held = ra.bytes();
    ra.expire(41, t0 + 3_300_000);
    c.check(late == Ok(None) && held == 0 && ra.dropped == 1, || format!("hostile: a late piece after the timeout: {:?}, {} bytes held, {} dropped", late, held, ra.dropped));
    // first pieces of 18 messages at the same time: the 17th pushes out the first, the 18th the second
    // (the oldest by arrival, also between equal times); the 16th still completes (swap_remove put it
    // first in the table, and the 18th pushed it out; CodeRabbit on #74)
    let mut ro = netchan::frag::Reassembly::new(1000);
    for k in 0..18u16 {
        let _ = ro.take(100 + 2 * k, &piece(0, 2, &[k as u8; 10]), 100 + 2 * k, t0);
    }
    let pushed = ro.dropped;
    let sixteenth = ro.take(131, &piece(1, 2, &[15u8; 10]), 135, t0);
    let second = ro.take(103, &piece(1, 2, &[1u8; 10]), 135, t0);
    c.check(pushed == 2 && sixteenth == Ok(Some((130, alloc::vec![15u8; 20]))) && second == Ok(None), || {
        format!("hostile: 18 first pieces at one time: {} pushed out, the 16th {:?}, the second {:?}", pushed, sixteenth.as_ref().map(|m| m.as_ref().map(|x| x.0)), second.as_ref().map(|m| m.as_ref().map(|x| x.0)))
    });
    // third review of #70: a message dropped when its last piece is already behind the window takes
    // no place among the remembered ones; with them full of messages whose pieces can still come,
    // none of those is pushed out, and a late piece of the oldest counts nothing again
    let mut rg = netchan::frag::Reassembly::new(1000);
    let s = 5000u16;
    let p0 = rg.take(s, &piece(0, 2, &[1u8; 10]), s, t0);
    for k in 0..netchan::frag::GONE as u16 {
        // (255 pieces of 10 bytes promised: over 1000, dropped at once, remembered)
        let _ = rg.take(s + 900 + k, &piece(0, 255, &[2u8; 10]), s + 900 + k, t0);
    }
    let full = rg.dropped;
    let l = s + 1025;
    let _ = rg.take(l, &piece(0, 2, &[3u8; 10]), l, t0);
    let stale = rg.dropped;
    let late = rg.take(s + 901, &piece(1, 255, &[2u8; 10]), l, t0);
    c.check(p0 == Ok(None) && full == netchan::frag::GONE as u64 && stale == full + 1 && late == Ok(None) && rg.dropped == stale, || {
        format!("hostile: a stale message beside {} remembered: {} dropped, {} after the stale one, {} after a late piece ({:?})", netchan::frag::GONE, full, stale, rg.dropped, late)
    });
    // a message over max_unreliable: dropped whole, the connection stays
    let mut r = Rogue::new(ServerConfig { max_unreliable: 10_000, ..scfg });
    r.piece(60, 0, 2, &[2u8; 6000]);
    r.piece(61, 1, 2, &[2u8; 6000]);
    let st = r.stats();
    c.check(r.messages.is_empty() && st.fragments_dropped == 1 && st.reassembly_bytes == 0 && r.gone.is_none(), || format!("hostile: over max_unreliable: {} messages, {} dropped", r.messages.len(), st.fragments_dropped));
    // max_unreliable 0: every piece dropped
    let mut r = Rogue::new(ServerConfig { max_unreliable: 0, ..scfg });
    r.piece(60, 0, 2, &[2u8; 10]);
    r.piece(61, 1, 2, &[2u8; 10]);
    c.check(r.messages.is_empty() && r.stats().fragments_dropped == 1 && r.stats().reassembly_bytes == 0 && r.gone.is_none(), || String::from("hostile: max_unreliable 0 drops every piece (the message counted once)"));
    // review of #70: a message whose first piece fell behind the window while later ones are still in
    // it: counted once, nothing started again (pieces 1 and 2 come after DATA 1024)
    let mut r = Rogue::new(scfg);
    r.piece(0, 0, 3, &[4u8; 300]);
    r.data(1024);
    r.piece(1, 1, 3, &[4u8; 300]);
    r.piece(2, 2, 3, &[4u8; 300]);
    let held = r.stats().reassembly_bytes;
    r.wait(1_100_000);
    let st = r.stats();
    c.check(held == 0 && st.fragments_dropped == 1 && r.gone.is_none(), || format!("hostile: the rest of a message past the window: {} bytes held, {} dropped", held, st.fragments_dropped));
    // its first piece never came and the window moved past it: the later ones start nothing
    let mut r = Rogue::new(scfg);
    r.data(1124);
    r.piece(101, 1, 3, &[5u8; 300]);
    r.piece(102, 2, 3, &[5u8; 300]);
    let held = r.stats().reassembly_bytes;
    r.wait(1_100_000);
    let st = r.stats();
    c.check(held == 0 && st.fragments_dropped == 1 && r.gone.is_none(), || format!("hostile: pieces of a message begun behind the window: {} bytes held, {} dropped", held, st.fragments_dropped));
    // second review of #70: a count that differs from a dropped message's breaks the protocol too
    let mut r = Rogue::new(ServerConfig { max_unreliable: 10, ..scfg });
    r.piece(60, 0, 3, &[6u8; 6]);
    let kept = r.gone.is_none();
    r.piece(61, 1, 4, &[6u8; 6]);
    c.check(kept && r.gone == Some(Reason::Protocol), || format!("hostile: a count that differs from a dropped message's: {:?}", r.gone));
    // third review of #70: a copy or a stale piece that the window drops is held to its message's
    // count too (under way, remembered as dropped, behind the window); a true copy changes nothing
    let mut r = Rogue::new(scfg);
    r.piece(20, 0, 3, b"AAA");
    r.piece(20, 0, 3, b"AAA");
    r.piece(21, 1, 3, b"BBB");
    r.piece(21, 1, 3, b"BBB");
    r.piece(22, 2, 3, b"CCC");
    let st = r.stats();
    c.check(r.messages == [(20, b"AAABBBCCC".to_vec())] && st.duplicates == 2 && r.gone.is_none(), || format!("hostile: true copies of pieces: {} messages, {} copies (gone {:?})", r.messages.len(), st.duplicates, r.gone));
    let mut r = Rogue::new(scfg);
    r.piece(20, 0, 3, b"AAA");
    let kept = r.gone.is_none();
    r.piece(20, 0, 4, b"AAA");
    c.check(kept && r.gone == Some(Reason::Protocol), || format!("hostile: a copy whose count differs from a message under way: {:?}", r.gone));
    let mut r = Rogue::new(ServerConfig { max_unreliable: 10, ..scfg });
    r.piece(60, 0, 3, &[6u8; 6]);
    let kept = r.gone.is_none() && r.stats().fragments_dropped == 1;
    r.piece(60, 0, 4, &[6u8; 6]);
    c.check(kept && r.gone == Some(Reason::Protocol), || format!("hostile: a copy whose count differs from a dropped message's: {:?}", r.gone));
    let mut r = Rogue::new(scfg);
    r.piece(0, 0, 3, b"AAA");
    r.data(1024);
    r.piece(0, 0, 3, b"AAA");
    let kept = r.gone.is_none() && r.stats().fragments_dropped == 1 && r.stats().stale == 1;
    r.piece(0, 0, 4, b"AAA");
    c.check(kept && r.gone == Some(Reason::Protocol), || format!("hostile: a stale piece whose count differs from its dropped message's: {:?} (kept before: {})", r.gone, kept));
    // over a stream a message under way waits for its next piece as long as it takes: 1.1 s between
    // two (CodeRabbit on #72: it was dropped after a second, and the sender saw Delivered)
    let mut r = Rogue::new(scfg);
    r.piece(10, 0, 2, b"slow ");
    r.wait(1_100_000);
    r.piece(11, 1, 2, b"link");
    c.check(r.messages == [(10, b"slow link".to_vec())] && r.stats().fragments_dropped == 0 && r.gone.is_none(), || format!("hostile: a stream's pieces 1.1 s apart: {:?}", r.messages.iter().map(|m| String::from_utf8_lossy(&m.1).into_owned()).collect::<Vec<_>>()));
    // a dropped message remembered, then the numbers jump forward twice (32 767 and 31 233) until they
    // come round: a new message with the old first number arrives (the memory went with the window,
    // CodeRabbit on #74: by the half circle the old last number looked like a future one)
    let mut r = Rogue::new(ServerConfig { max_unreliable: 10, ..scfg });
    r.piece(0, 0, 3, &[6u8; 6]);
    let dropped = r.stats().fragments_dropped;
    r.data(1000);
    r.data(33_767);
    r.data(65_000);
    r.piece(0, 0, 3, b"abc");
    r.piece(1, 1, 3, b"def");
    r.piece(2, 2, 3, b"ghi");
    c.check(dropped == 1 && r.messages == [(0, b"abcdefghi".to_vec())] && r.gone.is_none(), || format!("hostile: a new message after the numbers came round: {:?} (gone {:?})", r.messages.iter().map(|m| m.1.len()).collect::<Vec<_>>(), r.gone));
    // the numbers jump past the window twice and wrap: an old part of a message must not join a new
    // one with the same first number (AAA + DDD EEE was handed out once)
    let mut r = Rogue::new(scfg);
    r.piece(0, 0, 3, b"AAA");
    r.data(30_000);
    r.data(60_000);
    r.piece(0, 0, 3, b"CCC");
    r.piece(1, 1, 3, b"DDD");
    r.piece(2, 2, 3, b"EEE");
    c.check(r.messages == [(0, b"CCCDDDEEE".to_vec())] && r.gone.is_none(), || format!("hostile: after the numbers wrapped: {:?}", r.messages.iter().map(|m| String::from_utf8_lossy(&m.1).into_owned()).collect::<Vec<_>>()));
    // malformed heads and differing counts break the protocol
    let bad: [(&str, &[(u16, &[u8])]); 6] = [
        ("count 1", &[(1, &[0, 1, 9])]),
        ("count 0", &[(1, &[0, 0, 9])]),
        ("index = count", &[(1, &[3, 3, 9])]),
        ("an empty piece", &[(1, &[0, 3])]),
        ("one byte", &[(1, &[0])]),
        ("counts that differ", &[(20, &[0, 3, 9]), (21, &[1, 4, 9])]),
    ];
    for (what, packets) in bad {
        let mut r = Rogue::new(scfg);
        for &(seq, p) in packets {
            r.raw(seq, p);
        }
        c.check(r.gone == Some(Reason::Protocol), || format!("hostile: {} did not end the connection ({:?})", what, r.gone));
    }
}

/// review of #70: messages in pieces against the defaults' rate limits (the server takes 300 packets
/// and 256 KiB a second, bursts of 2 s): one of 64 KiB a second gets through; eight a second run past
/// them, and a piece dropped there loses its message (the configs' docs and TRANSPORT.md say so)
fn defaults(c: &mut Ctx) {
    let Some((mut sim, ci, _)) = connect(71, CLEAR, server_cfg(), client_cfg()) else {
        c.check(false, || String::from("defaults: no connection"));
        return;
    };
    let big = sim.clients[ci].1.max_unreliable().min(64 * 1024);
    let run = |sim: &mut Sim, per_s: u64, secs: u64| -> (usize, usize) {
        let (mut sent, mut got) = (0, 0);
        let end = sim.now + secs * 1_000_000;
        let mut next = sim.now;
        while sim.now < end + 2_000_000 {
            if sim.now >= next && sim.now < end {
                next += 1_000_000 / per_s;
                sent += sim.clients[ci].1.send(&alloc::vec![9u8; big], sim.now).is_ok() as usize;
                sim.flush();
            }
            sim.step(1000);
            got += sim.server_events().iter().filter(|e| matches!(e, ServerEvent::Message { data, .. } if data.len() == big)).count();
            let _ = sim.client_events(ci);
        }
        (sent, got)
    };
    let (s1, g1) = run(&mut sim, 1, 5);
    let (s8, g8) = run(&mut sim, 8, 6);
    c.check(big == 64 * 1024 && s1 == 5 && g1 == 5 && s8 == 48 && g8 < s8, || format!("defaults: 64 KiB once a second: {} of {} arrived; eight a second: {} of {} (fewer: the server's rate limits)", g1, s1, g8, s8));
}

/// review of #70: over a WebSocket the client ends a connection whose packets run past its limits
/// (RateLimit), as the server does, instead of dropping pieces that the server's acks then count as
/// delivered
fn stream_rate(c: &mut Ctx) {
    let scfg = ServerConfig { max_stream_payload: 1000, ..generous(server_cfg()) };
    let mut server = ServerCore::new(scfg, [3u8; 32], 0);
    let mut cl = ClientCore::new(ClientConfig { packets_per_s: 5, ..generous_client(client_cfg()) }, [97; 32], true);
    let mut now = 1_000_000u64;
    server.stream_open(7, Some(client_addr(0)), now);
    cl.start(now);
    let (mut sid, mut seq, mut delivered, mut got, mut gone) = (None, None, false, false, None);
    for _ in 0..4000 {
        now += 500;
        while let Some(b) = cl.take_out() {
            server.stream_message(7, &b, now);
        }
        while let Some(o) = server.take_out() {
            if let Out::Send(Route::Stream(7), b) = o {
                cl.packet(&b, now);
            }
        }
        server.tick(now);
        cl.tick(now);
        while let Some(e) = server.poll_event() {
            match e {
                ServerEvent::Connected { id, .. } => sid = Some(id),
                ServerEvent::Delivered { seq: s, .. } => delivered |= Some(s) == seq,
                _ => {}
            }
        }
        while let Some(e) = cl.poll_event() {
            match e {
                // (any message: the server sends only this one, a shortened one counts too; CodeRabbit
                // on #72)
                ClientEvent::Message { .. } => got = true,
                ClientEvent::Disconnected(r) => gone = Some(r),
                _ => {}
            }
        }
        if let (Some(id), None) = (sid, seq) {
            seq = server.send(id, &body(1, 20_000), now).ok();
        }
    }
    c.check(seq.is_some() && gone == Some(Reason::RateLimit) && !got && !delivered, || format!("stream: 21 pieces to a client of 5 packets a second: it ended {:?}, the server saw Delivered {}, the client got the message {}", gone, delivered, got));
}

/// end to end over a stream, server to client: the first piece, then 1.1 s with nothing, then the
/// rest; the client gets the message whole and the server sees it Delivered (the other way the hostile
/// tests send pieces 1.1 s apart; CodeRabbit on #72)
fn stream_pause(c: &mut Ctx) {
    let mut server = ServerCore::new(ServerConfig { max_stream_payload: 1000, ..generous(server_cfg()) }, [96; 32], 0);
    let mut cl = ClientCore::new(generous_client(client_cfg()), [95; 32], true);
    let mut now = 1_000_000u64;
    server.stream_open(7, Some(client_addr(0)), now);
    cl.start(now);
    let (mut sid, mut seq, mut delivered, mut got, mut gone, mut held) = (None, None, false, None, None, Vec::new());
    let (mut hold_from, mut released) = (None, false);
    for _ in 0..6000u32 {
        now += 500;
        while let Some(b) = cl.take_out() {
            server.stream_message(7, &b, now);
        }
        while let Some(o) = server.take_out() {
            if let Out::Send(Route::Stream(7), b) = o {
                // (the first piece goes, everything after it waits 1.1 s: the stream keeps the order)
                let first_piece = b.first().is_some_and(|k| k & 0x0f == packet::KIND_FRAGMENT) && b.get(packet::DATA_HEADER) == Some(&0);
                if hold_from.is_some() && !released {
                    held.push(b);
                } else {
                    if first_piece {
                        hold_from = Some(now);
                    }
                    cl.packet(&b, now);
                }
            }
        }
        if hold_from.is_some_and(|t| !released && now >= t + 1_100_000) {
            released = true;
            for b in held.drain(..) {
                cl.packet(&b, now);
            }
        }
        server.tick(now);
        cl.tick(now);
        while let Some(e) = server.poll_event() {
            match e {
                ServerEvent::Connected { id, .. } => sid = Some(id),
                ServerEvent::Delivered { seq: s, .. } => delivered |= Some(s) == seq,
                _ => {}
            }
        }
        while let Some(e) = cl.poll_event() {
            match e {
                ClientEvent::Message { data, .. } => got = Some(data),
                ClientEvent::Disconnected(r) => gone = Some(r),
                _ => {}
            }
        }
        if let (Some(id), None) = (sid, seq) {
            seq = server.send(id, &body(2, 3000), now).ok();
        }
        if delivered && got.is_some() {
            break;
        }
    }
    c.check(seq.is_some() && released && got.as_deref() == Some(&body(2, 3000)[..]) && delivered && gone.is_none(), || {
        format!("stream: pieces to a client after 1.1 s: sent {:?}, held back {}, whole {}, Delivered {}, ended {:?}", seq, released, got.is_some(), delivered, gone)
    });
}

pub fn run(quick: bool) -> Ctx {
    let mut c = Ctx::new("frag", quick);
    defaults(&mut c);
    stream_rate(&mut c);
    stream_pause(&mut c);
    let n = c.n(1500).max(200);
    exchange(&mut c, "clear", 1, CLEAR, n, 10_000, 55);
    let rough = Weather { loss: 0.2, dup: 0.1, reorder: 0.2, extra_us: 30_000, delay_us: 20_000, jitter_us: 5_000 };
    for seed in 0..if quick { 1 } else { 3 } {
        exchange(&mut c, "rough", 10 + seed, rough, n, 100_000, 6);
    }
    let storm = Weather { loss: 0.5, dup: 0.2, reorder: 0.3, extra_us: 60_000, delay_us: 40_000, jitter_us: 20_000 };
    exchange(&mut c, "storm", 30, storm, n / 2, 100_000, 3);
    exchange(&mut c, "duplicates", 31, Weather { dup: 0.5, ..CLEAR }, n, 10_000, 20);
    borders(&mut c);
    mismatch(&mut c);
    small_client(&mut c);
    let ns = c.n(400).max(60);
    stream(&mut c, ns);
    hostile(&mut c);
    c
}
