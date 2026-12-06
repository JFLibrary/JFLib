// host -- one UDP socket that accepts and connects (U28c, docs/TRANSPORT.md "NAT-Traversal"):
// rendezvous::HostCore on a socket
//
//   Host::bind(&addr, HostConfig) -> Result<Host, Error>     the socket and its reading thread
//   host.connect(addr, ClientConfig) -> link                 a link out (a rendezvous, a server)
//   host.register(link) / host.whoami(link)                  the rendezvous: LAN address and key,
//                                                            the address the server sees
//   host.poll() -> Option<HostEvent>                         every frame until None
//   host.send(link, payload) / host.send_to_peer(id, payload) / host.core() + host.flush() (flush
//                                                            sends what went to the cores too)
//   host.local_addr()
//
// A game that lets its players meet without a server of its own between them: both run a Host,
// connect it to the same rendezvous (a netchan Server, which introduces them), and once
// HostEvent::Introduced came, punching and the connection go by themselves (rendezvous.rs): the
// host sees its guest as HostEvent::Server(ServerEvent::Connected), the guest gets
// HostEvent::Peer and then its link's Connected.  Nothing blocks; the reading thread keeps at
// most UDP_QUEUE datagrams of up to a packet's size (each core keeps to its own limit) and wakes the
// UI (plat::wake), as the client's does.

use alloc::collections::VecDeque;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use plat::net::{IpAddr, SocketAddr, UdpSocket};

use crate::endpoint::ClientConfig;
use crate::rendezvous::{HostConfig, HostCore, HostEvent};
use crate::Error;

/// datagrams the reading thread keeps until poll takes them
const UDP_QUEUE: usize = 8192;

type Inbox = Arc<plat::sync::Mutex<VecDeque<(SocketAddr, Vec<u8>)>>>;

/// one UDP socket that accepts and connects (see the top of this file).  Dropping it stops it
pub struct Host {
    core: HostCore,
    sock: Arc<UdpSocket>,
    inbox: Inbox,
    stop: Arc<AtomicBool>,
}

fn now() -> u64 {
    plat::time_us()
}

fn reader(sock: Arc<UdpSocket>, inbox: Inbox, stop: Arc<AtomicBool>, max: usize) {
    let mut buf = alloc::vec![0u8; 65536];
    while !stop.load(Ordering::Acquire) {
        match sock.recv_from(&mut buf, 100) {
            // (larger than a packet can be: dropped before the queue)
            Ok((n, from)) if n <= max => {
                let mut q = inbox.lock();
                if q.len() < UDP_QUEUE {
                    q.push_back((from, buf[..n].to_vec()));
                }
                drop(q);
                plat::wake();
            }
            Ok(_) => {}
            Err(e) if e.kind == plat::net::NetErrorKind::TimedOut => {}
            Err(_) => plat::sleep_ms(5),
        }
    }
}

impl Host {
    /// a socket on `addr` (port 0: a free one) with its reading thread
    pub fn bind(addr: &SocketAddr, cfg: HostConfig) -> Result<Host, Error> {
        let sock = Arc::new(UdpSocket::bind(addr)?);
        let inbox: Inbox = Arc::new(plat::sync::Mutex::new(VecDeque::new()));
        let stop = Arc::new(AtomicBool::new(false));
        // (what any packet can be: a link connect() makes may take more than the configs here; a
        // review of #74 found its replies dropped; each core keeps to its own limit)
        let max = crate::packet::max_datagram(crate::packet::MAX_UDP_PAYLOAD);
        let (s, i, st) = (sock.clone(), inbox.clone(), stop.clone());
        if !crate::reap::spawn(128 * 1024, move || reader(s, i, st, max)) {
            return Err(Error::Net(plat::net::NetError::new(plat::net::NetErrorKind::Other, 0)));
        }
        let core = HostCore::new(cfg, plat::random_bytes::<32>(), now());
        Ok(Host { core, sock, inbox, stop })
    }

    /// the socket's address
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.sock.local_addr().ok()
    }

    /// the protocol under it, to send and read (call flush() after what sends)
    pub fn core(&mut self) -> &mut HostCore {
        &mut self.core
    }

    /// send what the protocol has queued, also what went to a link or the server through core()
    pub fn flush(&mut self) {
        self.core.pump(now());
        while let Some((to, b)) = self.core.take_out() {
            let _ = self.sock.send_to(&b, &to);
        }
    }

    /// a link to `addr`: a rendezvous, or any netchan server over UDP -> its id
    pub fn connect(&mut self, addr: SocketAddr, cfg: ClientConfig) -> u32 {
        // (a PERMISSIONS file without net.connect for it refuses each send: ConnectTimeout)
        let id = self.core.connect(addr, cfg, now());
        self.flush();
        id
    }

    /// this socket's addresses on the LAN: its own, or bound to 0.0.0.0 / :: the addresses of the
    /// interfaces that are up (not loopback, not IPv6 link-local), of its family, at its port; at
    /// most rendezvous::MAX_LOCALS
    pub fn lan_addrs(&self) -> Vec<SocketAddr> {
        let Some(me) = self.local_addr() else { return Vec::new() };
        if !unspecified(&me.ip) {
            return alloc::vec![me];
        }
        // (a review of #74: bound to 0.0.0.0 a host told the rendezvous no LAN address, and two
        // players behind one NAT without hairpinning were always relayed)
        let v4 = matches!(me.ip, IpAddr::V4(_));
        let mut out = Vec::new();
        for i in plat::net::interfaces().into_iter().filter(|i| i.up && !i.loopback) {
            for (ip, _) in i.addrs {
                let ok = match ip {
                    IpAddr::V4(_) => v4,
                    IpAddr::V6(b) => !v4 && !(b[0] == 0xfe && b[1] & 0xc0 == 0x80),
                };
                let a = SocketAddr::new(ip, me.port);
                if ok && !unspecified(&ip) && !out.contains(&a) && out.len() < crate::rendezvous::MAX_LOCALS {
                    out.push(a);
                }
            }
        }
        out
    }

    /// tell the rendezvous of `link` this socket's LAN addresses (lan_addrs) and the static key of
    /// the host's server
    pub fn register(&mut self, link: u32) -> Result<(), Error> {
        let locals = self.lan_addrs();
        self.core.register(link, &locals, now())?;
        self.flush();
        Ok(())
    }

    /// ask the server of `link` which address it sees (HostEvent::Link with ClientEvent::Seen)
    pub fn whoami(&mut self, link: u32) -> Result<(), Error> {
        self.core.whoami(link, now())?;
        self.flush();
        Ok(())
    }

    /// send a message on a link -> its sequence number
    pub fn send(&mut self, link: u32, payload: &[u8]) -> Result<u16, Error> {
        let t = now();
        let seq = self.core.link(link).ok_or(Error::NotConnected)?.send(payload, t)?;
        self.flush();
        Ok(seq)
    }

    /// send a message to a peer that connected to this host's server -> its sequence number
    pub fn send_to_peer(&mut self, id: u32, payload: &[u8]) -> Result<u16, Error> {
        let t = now();
        let seq = self.core.server().ok_or(Error::NotConnected)?.send(id, payload, t)?;
        self.flush();
        Ok(seq)
    }

    /// the next event; call it until None every frame (it reads, punches, sends keep-alives)
    pub fn poll(&mut self) -> Option<HostEvent> {
        if let Some(e) = self.core.poll_event() {
            return Some(e);
        }
        let t = now();
        let got: Vec<(SocketAddr, Vec<u8>)> = self.inbox.lock().drain(..).collect();
        for (from, d) in got {
            self.core.datagram(from, &d, t);
        }
        self.core.tick(t);
        self.flush();
        self.core.poll_event()
    }
}

fn unspecified(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => *a == [0; 4],
        IpAddr::V6(a) => *a == [0; 16],
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
