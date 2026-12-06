// chantest -- lib/netchan on real loopback sockets: the UDP channel and the channel over a
// WebSocket, one server for both, echoes, acks, disconnects, timeouts, caps, the protocol id, the
// app's permissions; the reliable channel there and back (large messages in chunks, in order);
// unreliable messages over one payload there and back in pieces (UDP); two Hosts introduced by a
// Server as rendezvous, directly and relayed (U28c); netchan's own WebSocket client type against
// netio's echo server

use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use netchan::endpoint::{ClientConfig, ClientEvent, ServerConfig, ServerEvent, State};
use netchan::{packet, server, Client, Endpoint, Error, Reason, Server, Transport, WebSocket, WsMessage, WsState};
use plat::net::{IpAddr, NetErrorKind, SocketAddr};
use plat::sync::Mutex;

use crate::{Ctx, Rng, PROTOCOL};

fn lo4() -> SocketAddr {
    SocketAddr::new(IpAddr::LOCALHOST_V4, 0)
}

pub fn scfg() -> ServerConfig {
    ServerConfig { protocol: PROTOCOL, packets_per_s: 100_000, bytes_per_s: 1 << 28, max_per_ip: 256, ..ServerConfig::default() }
}

pub fn ccfg() -> ClientConfig {
    ClientConfig { protocol: PROTOCOL, ..ClientConfig::default() }
}

/// a client's events so far
#[derive(Default)]
pub struct Seen {
    pub connected: bool,
    pub msgs: Vec<(u16, Vec<u8>)>,
    pub delivered: usize,
    pub lost: usize,
    pub end: Option<Reason>,
}

/// echoes a server could not send yet (Backlog: a busy machine, the client's link full), with the
/// server's address: sent in order before newer ones, also by the next pump of that server
static ECHO: Mutex<VecDeque<(usize, u32, Vec<u8>)>> = Mutex::new(VecDeque::new());
/// the echoes the server sent: its number for each and a hash of the bytes (frag_echo compares the
/// number its client got with it)
static ECHOED: Mutex<Vec<(u16, u64)>> = Mutex::new(Vec::new());

fn fnv(d: &[u8]) -> u64 {
    d.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

// echo `d` to client `id` -> false: Backlog (try again later)
fn echo(server: &mut Server, id: u32, d: &[u8]) -> bool {
    match server.send(id, d) {
        Err(Error::Backlog) => false,
        Ok(seq) => {
            if d.len() > 1200 {
                ECHOED.lock().push((seq, fnv(d)));
            }
            true
        }
        Err(_) => true,
    }
}

/// poll the server (echoing every message back to its sender) and the clients for `ms`, or until
/// `done` holds
pub fn pump(server: &mut Server, clients: &mut [Client], seen: &mut [Seen], ms: u64, done: impl Fn(&[Seen]) -> bool) -> Vec<ServerEvent> {
    let end = plat::time_us() + ms * 1000;
    let mut events = Vec::new();
    let me = server as *const Server as usize;
    loop {
        {
            // (the echo dropped what got Backlog: 1945 of 2000 came back under load)
            let mut q = ECHO.lock();
            q.retain(|e| e.0 == me);
            while let Some((_, id, d)) = q.front() {
                if !echo(server, *id, d) {
                    break;
                }
                q.pop_front();
            }
        }
        while let Some(e) = server.poll() {
            if let ServerEvent::Message { id, data, .. } = &e {
                let mut q = ECHO.lock();
                if !q.is_empty() || !echo(server, *id, data) {
                    q.push_back((me, *id, data.clone()));
                }
            }
            events.push(e);
        }
        for (c, s) in clients.iter_mut().zip(seen.iter_mut()) {
            while let Some(e) = c.poll() {
                match e {
                    ClientEvent::Connected => s.connected = true,
                    ClientEvent::Message { seq, data } => s.msgs.push((seq, data)),
                    ClientEvent::Delivered(_) => s.delivered += 1,
                    ClientEvent::Lost(_) => s.lost += 1,
                    ClientEvent::Disconnected(r) => s.end = Some(r),
                    _ => {}
                }
            }
        }
        if done(seen) || plat::time_us() >= end {
            return events;
        }
        plat::sleep_ms(1);
    }
}

/// connect, echo `n` messages of random sizes up to `max`, check each came back unchanged
fn echo_run(c: &mut Ctx, name: &str, server: &mut Server, ep: Endpoint, n: usize, max: usize) -> Option<Client> {
    let cl = match Client::connect(ep, ccfg()) {
        Ok(cl) => cl,
        Err(e) => {
            c.check(false, || format!("{}: connect: {}", name, e));
            return None;
        }
    };
    let mut cls = [cl];
    let mut seen = [Seen::default()];
    pump(server, &mut cls, &mut seen, 3000, |s| s[0].connected || s[0].end.is_some());
    if !c.check(seen[0].connected, || format!("{}: not connected ({:?})", name, seen[0].end)) {
        return None;
    }
    let mut rng = Rng::new(n as u64 ^ max as u64);
    let mut sent = Vec::new();
    for _ in 0..n {
        let b = rng.some_bytes(1, max);
        match cls[0].send(&b) {
            Ok(_) => sent.push(b),
            Err(e) => {
                c.check(false, || format!("{}: send: {}", name, e));
                break;
            }
        }
        if sent.len() % 32 == 0 {
            pump(server, &mut cls, &mut seen, 1, |_| false);
        }
    }
    let want = sent.len();
    pump(server, &mut cls, &mut seen, 5000, |s| s[0].msgs.len() >= want && s[0].delivered >= want);
    let back: Vec<Vec<u8>> = seen[0].msgs.iter().map(|m| m.1.clone()).collect();
    if cls[0].reliable() {
        let all = back.len() == sent.len() && sent.iter().all(|s| back.contains(s));
        c.check(all, || format!("{}: {} of {} came back unchanged", name, back.len(), sent.len()));
        c.check(seen[0].delivered >= want && seen[0].lost == 0, || format!("{}: delivered {}, lost {} of {}", name, seen[0].delivered, seen[0].lost, want));
        c.check(back == sent, || format!("{}: the WebSocket keeps the order", name));
    } else {
        // UDP may drop even on loopback when the machine is busy (a full socket buffer: the parallel
        // suite, WSL): every message that came back is one that was sent, unchanged and once; at least
        // 98 % came back; every send was acknowledged or reported lost, and few were lost
        let (mut s_sorted, mut b_sorted) = (sent.clone(), back.clone());
        s_sorted.sort();
        b_sorted.sort();
        // what came back is part of what was sent (a sub-multiset): each unchanged, none more often than sent
        let mut j = 0;
        let sub = b_sorted.iter().all(|b| {
            while j < s_sorted.len() && s_sorted[j] < *b {
                j += 1;
            }
            let hit = j < s_sorted.len() && s_sorted[j] == *b;
            j += hit as usize;
            hit
        });
        c.check(sub && back.len() * 100 >= want * 98, || format!("{}: {} of {} came back (each unchanged and once: {})", name, back.len(), want, sub));
        let (d, l) = (seen[0].delivered, seen[0].lost);
        c.check(d + l >= want && l * 100 <= want * 2, || format!("{}: delivered {}, lost {} of {}", name, d, l, want));
    }
    let [cl] = cls;
    Some(cl)
}

/// messages on the reliable channel, sent back by the server: whole and in the order they went
fn reliable_echo(c: &mut Ctx, name: &str, server: &mut Server, cl: &mut Client) {
    let sizes = [100_000usize, 17, 1500, 30_000];
    let msgs: Vec<Vec<u8>> = (0..12).map(|i| (0..sizes[i % 4]).map(|k| (k * 7 + i * 13) as u8).collect()).collect();
    for m in &msgs {
        if let Err(e) = cl.send_reliable(m) {
            c.check(false, || format!("{}: send_reliable: {}", name, e));
            return;
        }
    }
    let mut back: Vec<Vec<u8>> = Vec::new();
    let end = plat::time_us() + 20_000_000;
    while back.len() < msgs.len() && plat::time_us() < end {
        while let Some(e) = server.poll() {
            if let ServerEvent::Reliable { id, data } = e {
                let _ = server.send_reliable(id, &data);
            }
        }
        while let Some(e) = cl.poll() {
            if let ClientEvent::Reliable(d) = e {
                back.push(d);
            }
        }
        plat::sleep_ms(1);
    }
    let bytes: usize = msgs.iter().map(|m| m.len()).sum();
    c.check(back == msgs, || format!("{}: reliable: {} of {} messages ({} bytes) back whole and in order", name, back.len(), msgs.len(), bytes));
}

/// unreliable messages over one payload (in pieces, FRAGMENT), echoed by the server: each back whole
/// and unchanged, under the number of its first piece's send at the server's side
fn frag_echo(c: &mut Ctx, name: &str, server: &mut Server, cl: &mut Client) {
    let sizes = [1201usize, 5000, 30_000, netchan::conn::MAX_UNRELIABLE];
    let msgs: Vec<Vec<u8>> = (0..40).map(|i| (0..sizes[i % 4]).map(|k| (k * 11 + i * 3) as u8).collect()).collect();
    let mut seen = [Seen::default()];
    ECHOED.lock().clear();
    for m in &msgs {
        if let Err(e) = cl.send(m) {
            c.check(false, || format!("{}: send of {} bytes: {}", name, m.len(), e));
            return;
        }
        pump(server, core::slice::from_mut(cl), &mut seen, 5, |_| false);
    }
    pump(server, core::slice::from_mut(cl), &mut seen, 5000, |s| s[0].msgs.len() >= 40);
    let back: Vec<&Vec<u8>> = seen[0].msgs.iter().map(|m| &m.1).collect();
    let mut once = true;
    for m in &msgs {
        once &= back.iter().filter(|b| **b == m).count() <= 1;
    }
    let known = back.iter().all(|b| msgs.contains(b));
    // each under the number the server's send gave its echo: its first piece's (CodeRabbit on #74)
    let echoed = ECHOED.lock().clone();
    let numbered = seen[0].msgs.iter().all(|(seq, d)| echoed.contains(&(*seq, fnv(d))));
    // (loopback drops when the machine is busy, and a message is lost with any of its pieces)
    c.check(known && once && numbered && back.len() >= 36, || format!("{}: {} of 40 messages in pieces came back (each unchanged {}, once {}, under the number of the echo's send {})", name, back.len(), known, once, numbered));
    let st = cl.stats();
    c.check(st.fragmented >= 40 && st.reassembled as usize == back.len(), || format!("{}: {} sent in pieces, {} put together", name, st.fragmented, st.reassembled));
}

/// review of #74: a Host's reading thread takes what any of its links may get (a link of 1400 on a
/// Host whose configs say 100: its replies were dropped), and flush() sends what went to a link
/// through core() (it waited for the next poll)
fn host_limits(c: &mut Ctx) {
    use netchan::{Host, HostConfig, HostEvent};
    let mut server = Server::new(ServerConfig { max_payload: 1400, ..scfg() });
    let Ok(sa) = server.bind_udp(&lo4()) else {
        c.check(false, || String::from("host limits: bind_udp"));
        return;
    };
    let hcfg = HostConfig { server: None, peer: ClientConfig { max_payload: 100, ..ccfg() }, punch_ms: 3000, relay: false };
    let Ok(mut h) = Host::bind(&lo4(), hcfg) else {
        c.check(false, || String::from("host limits: Host::bind"));
        return;
    };
    let l = h.connect(sa, ClientConfig { max_payload: 1400, ..ccfg() });
    let mut ev: Vec<HostEvent> = Vec::new();
    let mut sid = None;
    let end = plat::time_us() + 3_000_000;
    while plat::time_us() < end && !(sid.is_some() && ev.iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Connected } if *link == l))) {
        while let Some(e) = server.poll() {
            if let ServerEvent::Connected { id, .. } = e {
                sid = Some(id);
            }
        }
        while let Some(e) = h.poll() {
            ev.push(e);
        }
        plat::sleep_ms(1);
    }
    let Some(sid) = sid else {
        c.check(false, || String::from("host limits: not connected"));
        return;
    };
    let sent = server.send(sid, &[7u8; 1000]);
    let big = |ev: &[HostEvent]| ev.iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Message { data, .. } } if *link == l && data.len() == 1000));
    let end = plat::time_us() + 2_000_000;
    while plat::time_us() < end && !big(&ev) {
        while server.poll().is_some() {}
        while let Some(e) = h.poll() {
            ev.push(e);
        }
        plat::sleep_ms(1);
    }
    c.check(sent.is_ok() && big(&ev), || format!("host limits: 1000 bytes to a link of 1400 on a Host of 100: sent {:?}, arrived {}", sent, big(&ev)));
    // through core() and flush(), the host not polled after it
    let t = plat::time_us();
    let s = h.core().link(l).map(|k| k.send(b"through core", t));
    h.flush();
    let mut came = false;
    let end = plat::time_us() + 1_000_000;
    while plat::time_us() < end && !came {
        while let Some(e) = server.poll() {
            came |= matches!(&e, ServerEvent::Message { data, .. } if data == b"through core");
        }
        plat::sleep_ms(1);
    }
    c.check(s.as_ref().is_some_and(|s| s.is_ok()) && came, || format!("host limits: a send through core() and flush(): {:?}, the server got it {}", s, came));
    // bound to 0.0.0.0: the LAN addresses are the interfaces' (up, not loopback, IPv4), at the port
    let any = SocketAddr::new(IpAddr::V4([0, 0, 0, 0]), 0);
    if let Ok(h0) = Host::bind(&any, hcfg) {
        let port = h0.local_addr().map_or(0, |a| a.port);
        let lan = h0.lan_addrs();
        // (each one an address of an interface that is up and not loopback, CodeRabbit on #74)
        let eligible: Vec<IpAddr> = plat::net::interfaces().into_iter().filter(|i| i.up && !i.loopback).flat_map(|i| i.addrs.into_iter().map(|(ip, _)| ip)).filter(|ip| matches!(ip, IpAddr::V4(b) if *b != [0; 4])).collect();
        let has_v4 = !eligible.is_empty();
        let fine = lan.iter().all(|a| a.port == port && eligible.contains(&a.ip));
        c.check(fine && (lan.is_empty() != has_v4) && lan.len() <= 4, || format!("host limits: the LAN addresses of a socket on 0.0.0.0: {:?} (an interface with IPv4: {})", lan, has_v4));
    } else {
        c.check(false, || String::from("host limits: bind 0.0.0.0"));
    }
}

/// two Hosts on loopback meet through a Server as rendezvous: directly, or relayed (punch_ms 0: no
/// punch is waited for); a message each way and a reliable one
fn host_meet(c: &mut Ctx, relayed: bool) {
    use netchan::{Host, HostConfig, HostEvent};
    let name = if relayed { "host relayed" } else { "host direct" };
    let mut rv = Server::new(ServerConfig { relay_bytes_per_s: 1 << 20, ..scfg() });
    let Ok(rv_addr) = rv.bind_udp(&lo4()) else {
        c.check(false, || format!("{}: bind_udp", name));
        return;
    };
    let hcfg = HostConfig { server: Some(scfg()), peer: ccfg(), punch_ms: if relayed { 0 } else { 3000 }, relay: true };
    let (Ok(mut a), Ok(mut b)) = (Host::bind(&lo4(), hcfg), Host::bind(&lo4(), hcfg)) else {
        c.check(false, || format!("{}: Host::bind", name));
        return;
    };
    let (la, lb) = (a.connect(rv_addr, ccfg()), b.connect(rv_addr, ccfg()));
    let (mut ea, mut eb): (Vec<HostEvent>, Vec<HostEvent>) = (Vec::new(), Vec::new());
    let mut ids: Vec<(u32, Option<SocketAddr>)> = Vec::new();
    let pump = |rv: &mut Server, a: &mut Host, b: &mut Host, ea: &mut Vec<HostEvent>, eb: &mut Vec<HostEvent>, ids: &mut Vec<(u32, Option<SocketAddr>)>| {
        while let Some(e) = rv.poll() {
            if let ServerEvent::Connected { id, addr, .. } = e {
                ids.push((id, addr));
            }
        }
        while let Some(e) = a.poll() {
            ea.push(e);
        }
        while let Some(e) = b.poll() {
            eb.push(e);
        }
        plat::sleep_ms(1);
    };
    let up = |ev: &[HostEvent], l: u32| ev.iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Connected } if *link == l));
    let end = plat::time_us() + 5_000_000;
    while plat::time_us() < end && !(up(&ea, la) && up(&eb, lb) && ids.len() >= 2) {
        pump(&mut rv, &mut a, &mut b, &mut ea, &mut eb, &mut ids);
    }
    let (ra, rb) = (a.register(la), b.register(lb));
    let id_of = |h: &Host| ids.iter().find(|(_, ad)| *ad == h.local_addr()).map(|x| x.0);
    let (Some(ia), Some(ib)) = (id_of(&a), id_of(&b)) else {
        c.check(false, || format!("{}: the hosts did not reach the rendezvous ({:?})", name, ids));
        return;
    };
    // (the REGISTERs first, so the guest knows the host's key: a WHOAMI after each, on the same
    // ordered channel, and its SEEN says the REGISTER was taken; CodeRabbit on #74)
    if !c.check(ra.is_ok() && rb.is_ok(), || format!("{}: register {:?} {:?}", name, ra, rb)) {
        return;
    }
    let (wa, wb) = (a.whoami(la), b.whoami(lb));
    let seen = |ev: &[HostEvent], l: u32| ev.iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Seen(_) } if *link == l));
    let end = plat::time_us() + 3_000_000;
    while plat::time_us() < end && !(seen(&ea, la) && seen(&eb, lb)) {
        pump(&mut rv, &mut a, &mut b, &mut ea, &mut eb, &mut ids);
    }
    if !c.check(wa.is_ok() && wb.is_ok() && seen(&ea, la) && seen(&eb, lb), || format!("{}: no SEEN after the REGISTERs", name)) {
        return;
    }
    let intro = rv.introduce(ia, ib);
    let peer = |eb: &[HostEvent]| eb.iter().rev().find_map(|e| if let HostEvent::Peer { link, addr, .. } = e { Some((*link, *addr)) } else { None });
    let end = plat::time_us() + 8_000_000;
    while plat::time_us() < end && !(peer(&eb).is_some_and(|(l, _)| up(&eb, l)) && ea.iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Connected { .. })))) {
        pump(&mut rv, &mut a, &mut b, &mut ea, &mut eb, &mut ids);
    }
    let Some((pl, addr)) = peer(&eb) else {
        c.check(false, || format!("{}: no link to the peer (intro {:?}, register {:?} {:?})", name, intro, ra, rb));
        return;
    };
    let sid = ea.iter().find_map(|e| if let HostEvent::Server(ServerEvent::Connected { id, .. }) = e { Some(*id) } else { None });
    c.check(sid.is_some() && up(&eb, pl) && addr.is_some() != relayed, || format!("{}: met {}, link up {}, straight to {:?}", name, sid.is_some(), up(&eb, pl), addr));
    let Some(sid) = sid else { return };
    let (s1, s2) = (b.send(pl, b"to the host"), a.send_to_peer(sid, b"to the guest"));
    let _ = a.core().server().map(|s| s.send_reliable(sid, &[3u8; 20_000], plat::time_us()));
    a.flush();
    let got = |ea: &[HostEvent], eb: &[HostEvent]| {
        let x = ea.iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Message { data, .. }) if data == b"to the host"));
        let y = eb.iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Message { data, .. } } if *link == pl && data == b"to the guest"));
        let z = eb.iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Reliable(d) } if *link == pl && *d == [3u8; 20_000]));
        x && y && z
    };
    let end = plat::time_us() + 5_000_000;
    while plat::time_us() < end && !got(&ea, &eb) {
        pump(&mut rv, &mut a, &mut b, &mut ea, &mut eb, &mut ids);
    }
    c.check(s1.is_ok() && s2.is_ok() && got(&ea, &eb), || format!("{}: a message each way and 20 000 bytes reliably (sent {:?} {:?})", name, s1, s2));
    if relayed {
        let st = rv.server_stats();
        c.check(st.relayed > 0 && st.intros == 1, || format!("{}: the rendezvous forwarded {} packets", name, st.relayed));
    }
}

pub fn run_udp(quick: bool) -> Ctx {
    let mut c = Ctx::new("udp", quick);
    let n = c.n(2000).max(100);
    let mut server = Server::new(scfg());
    let addr = match server.bind_udp(&lo4()) {
        Ok(a) => a,
        Err(e) => {
            c.check(false, || format!("bind_udp: {}", e));
            return c;
        }
    };
    if let Some(mut cl) = echo_run(&mut c, "udp", &mut server, Endpoint::Udp(addr), n, 1200) {
        c.check(!cl.reliable() && cl.max_payload() == 1200, || format!("udp: reliable {}, max_payload {}", cl.reliable(), cl.max_payload()));
        let over = alloc::vec![0u8; netchan::conn::MAX_UNRELIABLE + 1];
        c.check(cl.send(&over) == Err(Error::Size) && cl.send(&[]) == Err(Error::Size) && cl.max_unreliable() == netchan::conn::MAX_UNRELIABLE, || String::from("udp: messages over max_unreliable and empty ones are refused"));
        // (measured, not timed: pump sleeps a timer tick between rounds, the tail has keep-alives only)
        c.check(cl.rtt_ms() > 0.0 && cl.rtt_ms() < 250.0, || format!("udp: rtt {} ms on loopback", cl.rtt_ms()));
        let id = server.ids().first().copied().unwrap_or(0);
        c.check(server.peer(id).is_some_and(|p| p.0 == Transport::Udp), || String::from("udp: the server's peer is UDP"));
        reliable_echo(&mut c, "udp", &mut server, &mut cl);
        frag_echo(&mut c, "udp", &mut server, &mut cl);
        cl.disconnect();
        let mut none: [Client; 0] = [];
        let ev = pump(&mut server, &mut none, &mut [], 1000, |_| false);
        c.check(ev.iter().any(|e| matches!(e, ServerEvent::Disconnected { reason: Reason::Peer(packet::BYE_NORMAL), .. })), || format!("udp: the server saw the disconnect: {:?}", ev));
        // (the hosts after the disconnect: they do not poll this link, and a long run timed it out
        // before its bye was seen; CodeRabbit on #74)
        host_meet(&mut c, false);
        host_meet(&mut c, true);
        host_limits(&mut c);
    }
    // IPv6 loopback, where there is one
    let mut s6 = Server::new(scfg());
    match s6.bind_udp(&SocketAddr::new(IpAddr::LOCALHOST_V6, 0)) {
        Ok(a6) => {
            echo_run(&mut c, "udp ipv6", &mut s6, Endpoint::Udp(a6), n / 4, 600);
        }
        Err(e) => crate::out(&format!("udp: no IPv6 loopback ({}), skipped\n", e)),
    }
    drop(s6);
    // the server stops: its clients hear it
    {
        let cl = Client::connect(Endpoint::Udp(addr), ccfg()).ok();
        if let Some(cl) = cl {
            let mut cls = [cl];
            let mut seen = [Seen::default()];
            pump(&mut server, &mut cls, &mut seen, 3000, |s| s[0].connected);
            drop(server);
            let mut dummy = Server::new(scfg());
            pump(&mut dummy, &mut cls, &mut seen, 2000, |s| s[0].end.is_some());
            c.check(seen[0].end == Some(Reason::Peer(packet::BYE_SHUTDOWN)), || format!("udp: server stop: {:?}", seen[0].end));
        }
    }
    // a client that stops polling times out on the server; the caps; another protocol id
    let mut server = Server::new(ServerConfig { timeout_ms: 500, max_connections: 2, ..scfg() });
    let addr = server.bind_udp(&lo4()).unwrap_or(lo4());
    let mut cls: Vec<Client> = (0..3).filter_map(|_| Client::connect(Endpoint::Udp(addr), ccfg()).ok()).collect();
    let mut seen: Vec<Seen> = (0..cls.len()).map(|_| Seen::default()).collect();
    pump(&mut server, &mut cls, &mut seen, 3000, |s| s.iter().all(|x| x.connected || x.end.is_some()));
    let full = seen.iter().filter(|s| s.end == Some(Reason::Full)).count();
    c.check(server.connections() == 2 && full == 1, || format!("udp: max_connections 2 of 3: {} in, {} full", server.connections(), full));
    let t0 = plat::time_us();
    let mut none: [Client; 0] = [];
    let ev = pump(&mut server, &mut none, &mut [], 2000, |_| false);
    let gone = ev.iter().filter(|e| matches!(e, ServerEvent::Disconnected { reason: Reason::Timeout, .. })).count();
    c.check(gone == 2, || format!("udp: clients that stop polling time out: {} after {} ms", gone, (plat::time_us() - t0) / 1000));
    drop(cls);
    let other = Client::connect(Endpoint::Udp(addr), ClientConfig { protocol: PROTOCOL + 1, ..ccfg() });
    if let Ok(cl) = other {
        let mut cls = [cl];
        let mut seen = [Seen::default()];
        pump(&mut server, &mut cls, &mut seen, 2000, |s| s[0].end.is_some());
        c.check(seen[0].end == Some(Reason::Protocol), || format!("udp: another protocol id: {:?}", seen[0].end));
    }
    // a static key: the client that pins it connects and echoes, one with another key is refused
    let mut keyed = Server::new(scfg());
    keyed.set_static_key(plat::random_bytes::<32>());
    let kaddr = keyed.bind_udp(&lo4()).unwrap_or(lo4());
    let public = keyed.public_key();
    let pinned = Client::connect(Endpoint::Udp(kaddr), ClientConfig { server_key: public, ..ccfg() });
    let wrong = Client::connect(Endpoint::Udp(kaddr), ClientConfig { server_key: Some([9; 32]), ..ccfg() });
    if let (Ok(a), Ok(b)) = (pinned, wrong) {
        let mut cls = [a, b];
        let mut seen = [Seen::default(), Seen::default()];
        pump(&mut keyed, &mut cls, &mut seen, 3000, |s| s[0].connected && s[1].end.is_some());
        let _ = cls[0].send(b"pinned echo");
        pump(&mut keyed, &mut cls, &mut seen, 3000, |s| !s[0].msgs.is_empty());
        let echoed = seen[0].msgs.iter().any(|(_, d)| d == b"pinned echo");
        c.check(seen[0].connected && echoed, || format!("udp: a client with the server's static key: connected {}, echo {}", seen[0].connected, echoed));
        c.check(seen[1].end == Some(Reason::ServerKey), || format!("udp: a client with another static key: {:?}", seen[1].end));
    } else {
        c.check(false, || String::from("udp: no clients for the static key"));
    }
    drop(keyed);
    // nobody listens: ConnectTimeout
    let dead = SocketAddr::new(IpAddr::LOCALHOST_V4, addr.port.wrapping_add(7).max(1024));
    if let Ok(cl) = Client::connect(Endpoint::Udp(dead), ClientConfig { connect_ms: 400, ..ccfg() }) {
        let mut cls = [cl];
        let mut seen = [Seen::default()];
        pump(&mut server, &mut cls, &mut seen, 2000, |s| s[0].end.is_some());
        c.check(seen[0].end == Some(Reason::ConnectTimeout), || format!("udp: nobody there: {:?}", seen[0].end));
    }
    // the app's permissions: net.connect and net.listen name localhost only
    let far = SocketAddr::new(IpAddr::V4([192, 0, 2, 1]), 9);
    let r = Client::connect(Endpoint::Udp(far), ccfg());
    c.check(matches!(r, Err(Error::Net(ref e)) if e.kind == NetErrorKind::Denied), || format!("udp: a client to 192.0.2.1 is refused: {:?}", r.err()));
    let mut s2 = Server::new(scfg());
    let r = s2.bind_udp(&SocketAddr::new(IpAddr::UNSPECIFIED_V4, 45678));
    c.check(r.as_ref().err().is_some_and(|e| e.kind == NetErrorKind::Denied), || format!("udp: a server on 0.0.0.0:45678 is refused: {:?}", r));
    c
}

/// a server that stops reading (it is not polled: its queue fills, then the sockets), and the
/// client's reliable chunks past what its WebSocket queues (max_unsent): they were dropped and
/// counted as sent, the server would have waited for them forever.  The connection ends now
fn ws_backlog(c: &mut Ctx) {
    let mut server = Server::new(ServerConfig { max_stream_payload: 256 << 10, ..scfg() });
    let Ok(wa) = server.listen_ws(&lo4(), "/chan") else {
        c.check(false, || String::from("ws backlog: listen_ws"));
        return;
    };
    let cfg = ClientConfig { reliable_bytes_per_s: u32::MAX, max_reliable_queued: 64 << 20, ..ccfg() };
    let Ok(cl) = Client::connect(Endpoint::WebSocket(format!("ws://{}/chan", wa)), cfg) else {
        c.check(false, || String::from("ws backlog: connect"));
        return;
    };
    let mut cls = [cl];
    let mut seen = [Seen::default()];
    pump(&mut server, &mut cls, &mut seen, 3000, |s| s[0].connected || s[0].end.is_some());
    if !c.check(seen[0].connected, || format!("ws backlog: not connected ({:?})", seen[0].end)) {
        return;
    }
    // more than the server's queue holds, while it is not polled
    for i in 0..9000u32 {
        let _ = cls[0].send(&i.to_le_bytes());
    }
    // 40 MB on the reliable channel, chunks of 256 KiB at no pace
    let msg = alloc::vec![5u8; 1_000_000];
    for _ in 0..40 {
        if cls[0].send_reliable(&msg).is_err() {
            break;
        }
    }
    let end = plat::time_us() + 1_000_000;
    while seen[0].end.is_none() && plat::time_us() < end {
        while let Some(e) = cls[0].poll() {
            if let ClientEvent::Disconnected(r) = e {
                seen[0].end = Some(r);
            }
        }
        plat::sleep_ms(5);
    }
    c.check(seen[0].end == Some(Reason::Closed(1011)), || format!("ws backlog: chunks the WebSocket cannot queue end the connection: {:?}", seen[0].end));
    drop(cls);
    drop(server);
}

/// review of #70: a message in pieces that could never fit the WebSocket's queue is Size, not
/// Backlog (waiting would not help), and max_unreliable() says what fits an empty one; the largest
/// that fits goes through, both ways
fn ws_limits(c: &mut Ctx) {
    let big = 8 << 20;
    let mut server = Server::new(ServerConfig { max_stream_payload: 32 * 1024, max_unreliable: big, ..scfg() });
    let Ok(wa) = server.listen_ws(&lo4(), "/chan") else {
        c.check(false, || String::from("ws limits: listen_ws"));
        return;
    };
    let cfg = ClientConfig { max_payload: 32 * 1024, max_unreliable: big, ..ccfg() };
    let Ok(mut cl) = Client::connect(Endpoint::WebSocket(format!("ws://{}/chan", wa)), cfg) else {
        c.check(false, || String::from("ws limits: connect"));
        return;
    };
    // third review of #70: before Connected send says NotConnected, also for a message that an empty
    // queue could never take (it was Backlog, as if a later send could help); the server has not
    // polled yet, so the client cannot be connected
    let early = (cl.state(), cl.send(&alloc::vec![1u8; 4 << 20]), cl.send(&[1u8; 10]));
    c.check(early.0 != State::Connected && early.1 == Err(Error::NotConnected) && early.2 == Err(Error::NotConnected), || format!("ws limits: send before Connected: {:?}", early));
    let mut cls = [cl];
    let mut seen = [Seen::default()];
    let ev = pump(&mut server, &mut cls, &mut seen, 3000, |s| s[0].connected || s[0].end.is_some());
    let Some(id) = ev.iter().find_map(|e| if let ServerEvent::Connected { id, .. } = e { Some(*id) } else { None }) else {
        c.check(false, || String::from("ws limits: not connected"));
        return;
    };
    let cmax = cls[0].max_unreliable();
    let smax = server.max_unreliable(id).unwrap_or(0);
    // (WsOptions::max_unsent 4 MiB and LINK_UNSENT 1 MiB, with 15 bytes of head per piece of 32 KiB;
    // CONTROL_ROOM stays free for keep-alives and chunks: a message that filled the queue to the
    // last byte closed it at the next keep-alive, CodeRabbit on #70)
    let fits = |len: usize, budget: usize| netchan::frag::wire_len(len, 32 * 1024) <= budget;
    let (cb, sb) = (netchan::endpoint::stream_send_budget(4 << 20), netchan::endpoint::stream_send_budget(server::LINK_UNSENT));
    c.check(cb == (4 << 20) - netchan::endpoint::CONTROL_ROOM && fits(cmax, cb) && !fits(cmax + 1, cb) && cmax < big, || format!("ws limits: the client's max_unreliable {}", cmax));
    c.check(sb == server::LINK_UNSENT - netchan::endpoint::CONTROL_ROOM && fits(smax, sb) && !fits(smax + 1, sb), || format!("ws limits: the server's max_unreliable {}", smax));
    let over_c = cls[0].send(&alloc::vec![1u8; cmax + 1]);
    let over_s = server.send(id, &alloc::vec![2u8; smax + 1]);
    c.check(over_c == Err(Error::Size) && over_s == Err(Error::Size), || format!("ws limits: one byte over what an empty queue takes: client {:?}, server {:?}", over_c, over_s));
    // the largest that fits: through, whole, both ways (the pump's echo of the client's 4 MB cannot
    // fit the server's link: Size, dropped; the server's event is what counts)
    // (the server's needs all of LINK_UNSENT: a keep-alive still waiting there is Backlog, sent again;
    // the client's message may arrive meanwhile, so those events count too)
    // (the client's too: a keep-alive in its queue is Backlog for it; Backlog sent nothing)
    let mut a = cls[0].send(&alloc::vec![3u8; cmax]);
    let mut b = server.send(id, &alloc::vec![4u8; smax]);
    let mut up = false;
    let is_up = |e: &ServerEvent| matches!(e, ServerEvent::Message { data, .. } if data.len() == cmax && data.iter().all(|&x| x == 3));
    let end = plat::time_us() + 5_000_000;
    while (a == Err(Error::Backlog) || b == Err(Error::Backlog)) && plat::time_us() < end {
        up |= pump(&mut server, &mut cls, &mut seen, 5, |_| false).iter().any(is_up);
        if a == Err(Error::Backlog) {
            a = cls[0].send(&alloc::vec![3u8; cmax]);
        }
        if b == Err(Error::Backlog) {
            b = server.send(id, &alloc::vec![4u8; smax]);
        }
    }
    let end = plat::time_us() + 20_000_000;
    while plat::time_us() < end && !(up && seen[0].msgs.iter().any(|m| m.1.len() == smax)) && seen[0].end.is_none() {
        up |= pump(&mut server, &mut cls, &mut seen, 50, |_| false).iter().any(is_up);
    }
    let whole = up && seen[0].msgs.iter().any(|m| m.1.len() == smax && m.1.iter().all(|&x| x == 4));
    c.check(a.is_ok() && b.is_ok() && whole && seen[0].end.is_none(), || format!("ws limits: the largest that fit: sent {:?} {:?}, back whole {}, ended {:?}", a, b, whole, seen[0].end));
    // the WebSocket closed and poll has not seen it yet: send says NotConnected before the core
    // numbers a message (in pieces it was Ok, the pieces dropped by flush; CodeRabbit on #70)
    // (waits for the transport, not a fixed time: one byte over cmax is Size while the WebSocket is
    // open and sends nothing, NotConnected once it is not; poll would end the core; CodeRabbit on #72)
    drop(server);
    let end = plat::time_us() + 5_000_000;
    let mut closed = false;
    while !closed && plat::time_us() < end {
        closed = cls[0].send(&alloc::vec![5u8; cmax + 1]) == Err(Error::NotConnected);
        if !closed {
            plat::sleep_ms(10);
        }
    }
    let late = (cls[0].state(), cls[0].send(&alloc::vec![5u8; 40_000]), cls[0].send(&[5u8; 10]));
    c.check(closed && late.0 == State::Connected && late.1 == Err(Error::NotConnected) && late.2 == Err(Error::NotConnected), || format!("ws limits: send after the WebSocket closed, before poll: seen closed {}, {:?}", closed, late));
}

pub fn run_ws(quick: bool) -> Ctx {
    let mut c = Ctx::new("wschan", quick);
    let n = c.n(2000).max(100);
    let mut server = Server::new(scfg());
    let wa = match server.listen_ws(&lo4(), "/chan") {
        Ok(a) => a,
        Err(e) => {
            c.check(false, || format!("listen_ws: {}", e));
            return c;
        }
    };
    let ua = server.bind_udp(&lo4()).unwrap_or(lo4());
    let url = format!("ws://{}/chan", wa);
    if let Some(mut cl) = echo_run(&mut c, "ws", &mut server, Endpoint::WebSocket(url.clone()), n, 8000) {
        c.check(cl.reliable(), || String::from("ws: reliable"));
        let big = alloc::vec![7u8; 60_000];
        c.check(cl.send(&big).is_ok(), || String::from("ws: 60 KB in one message"));
        reliable_echo(&mut c, "ws", &mut server, &mut cl);
        cl.disconnect();
        let mut none: [Client; 0] = [];
        let ev = pump(&mut server, &mut none, &mut [], 1000, |_| false);
        c.check(ev.iter().any(|e| matches!(e, ServerEvent::Disconnected { reason: Reason::Peer(packet::BYE_NORMAL), .. })), || format!("ws: the server saw the disconnect: {:?}", ev));
    }
    ws_limits(&mut c);
    // UDP and WebSocket clients together on one server
    let k = if quick { 4 } else { 12 };
    let mut cls: Vec<Client> = Vec::new();
    for i in 0..2 * k {
        let ep = if i % 2 == 0 { Endpoint::Udp(ua) } else { Endpoint::WebSocket(url.clone()) };
        if let Ok(cl) = Client::connect(ep, ccfg()) {
            cls.push(cl);
        }
    }
    let mut seen: Vec<Seen> = (0..cls.len()).map(|_| Seen::default()).collect();
    pump(&mut server, &mut cls, &mut seen, 5000, |s| s.iter().all(|x| x.connected || x.end.is_some()));
    let ids = server.ids();
    let (udp, ws) = ids.iter().fold((0, 0), |(u, w), id| match server.peer(*id).map(|p| p.0) {
        Some(Transport::Udp) => (u + 1, w),
        Some(Transport::WebSocket) => (u, w + 1),
        None => (u, w),
    });
    c.check(udp == k && ws == k, || format!("mixed: {} UDP and {} WebSocket clients (want {} each)", udp, ws, k));
    let rounds = c.n(200).max(20);
    for r in 0..rounds {
        for (i, cl) in cls.iter_mut().enumerate() {
            let _ = cl.send(format!("{}:{}", i, r).as_bytes());
        }
        pump(&mut server, &mut cls, &mut seen, 1, |_| false);
    }
    pump(&mut server, &mut cls, &mut seen, 5000, |s| s.iter().all(|x| x.msgs.len() >= rounds));
    let ok = seen.iter().enumerate().filter(|(i, s)| s.msgs.len() == rounds && s.msgs.iter().all(|m| m.1.starts_with(format!("{}:", i).as_bytes()))).count();
    c.check(ok == cls.len(), || format!("mixed: {} of {} clients got their {} echoes", ok, cls.len(), rounds));
    drop(cls);
    // a path without the channel: the handshake fails, the client ends
    if let Ok(cl) = Client::connect(Endpoint::WebSocket(format!("ws://{}/nothing", wa)), ccfg()) {
        let mut cls = [cl];
        let mut seen = [Seen::default()];
        pump(&mut server, &mut cls, &mut seen, 3000, |s| s[0].end.is_some());
        c.check(matches!(seen[0].end, Some(Reason::Closed(_))), || format!("ws: a wrong path: {:?}", seen[0].end));
    }
    c.check(matches!(Client::connect(Endpoint::WebSocket(String::from("ws://example.org/chan")), ccfg()), Err(Error::Net(ref e)) if e.kind == NetErrorKind::Denied), || String::from("ws: example.org is not in the permissions"));
    c.check(matches!(Client::connect(Endpoint::WebSocket(String::from("http://x/")), ccfg()), Err(Error::Url(_))), || String::from("ws: http:// is refused"));
    drop(server);
    ws_backlog(&mut c);

    // netchan's WebSocket against netio's echo server: connect, messages, close
    let log = Arc::new(Mutex::new(Vec::new()));
    let (es, _, ea) = crate::wstest::echo_server(netio::ws::Limits::default(), |a| a, log);
    match WebSocket::connect(&format!("ws://{}/echo", ea)) {
        Ok(w) => {
            let end = plat::time_us() + 3_000_000;
            while w.state() == WsState::Connecting && plat::time_us() < end {
                plat::sleep_ms(1);
            }
            c.check(w.state() == WsState::Open, || format!("netchan WebSocket: {:?}", w.state()));
            let _ = w.send_text("hallo");
            let _ = w.send_binary(&[1, 2, 3]);
            let mut got = Vec::new();
            let end = plat::time_us() + 3_000_000;
            while got.len() < 2 && plat::time_us() < end {
                if let Some(m) = w.recv() {
                    got.push(m);
                } else {
                    plat::sleep_ms(1);
                }
            }
            c.check(got == [WsMessage::Text(String::from("hallo")), WsMessage::Binary(alloc::vec![1, 2, 3])], || format!("netchan WebSocket echo: {:?}", got));
            w.close(4000, "fertig");
            let end = plat::time_us() + 3_000_000;
            while w.state() != WsState::Closed && plat::time_us() < end {
                plat::sleep_ms(1);
            }
            c.check(w.close_info().is_some_and(|i| i.0 == 4000), || format!("netchan WebSocket close: {:?} {:?}", w.state(), w.close_info()));
            c.check(w.send_text("late") == Err(Error::NotConnected), || String::from("netchan WebSocket: no send after the close"));
        }
        Err(e) => {
            c.check(false, || format!("netchan WebSocket connect: {}", e));
        }
    }
    let r = WebSocket::connect("ws://127.0.0.1:1/");
    if let Ok(w) = r {
        let end = plat::time_us() + 3_000_000;
        while w.state() != WsState::Closed && plat::time_us() < end {
            plat::sleep_ms(1);
        }
        c.check(w.close_info().is_some_and(|i| i.0 == 1006), || format!("netchan WebSocket to a closed port: {:?}", w.close_info()));
    }
    drop(es);
    c
}
