// client -- a game client's channel to its server (G7d)
//
//   Client::connect(Endpoint, ClientConfig) -> Result<Client, Error>    Connecting at once
//   client.poll() -> Option<ClientEvent>    every frame until None: reads, keep-alives, timeouts
//   client.send(payload) -> Result<u16, Error>    the message's sequence number
//   client.send_reliable(message) -> Result<(), Error>    the reliable channel (ClientEvent::Reliable
//                                           on the other side); poll() sends what is due
//   client.state() / reliable() / max_payload() / max_unreliable() / congestion() / stats() / rtt_ms()
//   / disconnect()
//
// Nothing blocks.  UDP (Windows, Linux, Apple): a thread of its own reads the socket, keeps only
// the server's datagrams (a bounded queue) and wakes the UI (plat::wake); sends go out at once.
// WebSocket: netchan::ws (the browser's own, or netio's on threads); a packet of the client's own
// that it cannot queue (max_unsent bytes waiting) ends the connection, Disconnected(Closed(1011)).
// In the browser only Endpoint::WebSocket exists; on Android nothing yet (Unsupported).

use alloc::string::String;

use crate::endpoint::{ClientConfig, ClientCore, ClientEvent, State};
use crate::packet::DATA_HEADER;
use crate::ws::{WebSocket, WsMessage, WsOptions, WsState};
use crate::{Error, Stats};

#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
use alloc::{collections::VecDeque, sync::Arc, vec::Vec};
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
use core::sync::atomic::{AtomicBool, Ordering};

/// datagrams the UDP thread keeps until poll takes them
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
const UDP_QUEUE: usize = 4096;

/// the close code when the WebSocket cannot take the client's own packets (RFC 6455: an
/// unexpected condition); Disconnected(Closed(1011)) tells the app
const CLOSE_BACKLOG: u16 = 1011;

/// where a client connects to
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    /// a server's UDP socket (not in the browser)
    Udp(plat::net::SocketAddr),
    /// a server's WebSocket: ws://host:port/path, wss://..., in the browser also "/path"
    WebSocket(String),
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
struct Udp {
    sock: Arc<plat::net::UdpSocket>,
    server: plat::net::SocketAddr,
    inbox: Arc<plat::sync::Mutex<VecDeque<Vec<u8>>>>,
    stop: Arc<AtomicBool>,
}

enum Io {
    #[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
    Udp(Udp),
    Ws { ws: WebSocket, started: bool, max_unsent: usize },
}

/// a client's channel (see the top of this file)
pub struct Client {
    core: ClientCore,
    io: Io,
}

fn now() -> u64 {
    plat::time_us()
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
fn udp_reader(sock: Arc<plat::net::UdpSocket>, server: plat::net::SocketAddr, inbox: Arc<plat::sync::Mutex<VecDeque<Vec<u8>>>>, stop: Arc<AtomicBool>, max: usize) {
    let mut buf = alloc::vec![0u8; 65536];
    while !stop.load(Ordering::Acquire) {
        match sock.recv_from(&mut buf, 100) {
            // (larger than a packet of the server can be: dropped before the queue, which held up to
            // 256 MiB of them)
            Ok((n, from)) if from == server && n <= max => {
                let mut q = inbox.lock();
                if q.len() < UDP_QUEUE {
                    q.push_back(buf[..n].to_vec());
                }
                drop(q);
                plat::wake();
            }
            Ok(_) => {}
            Err(e) if e.kind == plat::net::NetErrorKind::TimedOut => {}
            // (Windows reports an ICMP port unreachable of an earlier send as a reset)
            Err(_) => plat::sleep_ms(5),
        }
    }
}

impl Client {
    /// connect: the handshake starts at once (UDP) or once the WebSocket is open; poll() reports
    /// Connected or Disconnected(reason)
    pub fn connect(ep: Endpoint, cfg: ClientConfig) -> Result<Client, Error> {
        match ep {
            Endpoint::Udp(addr) => {
                #[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
                {
                    use plat::net::{IpAddr, SocketAddr, UdpSocket};
                    if !plat::policy::net_connect_allowed(&addr) {
                        return Err(Error::Net(plat::net::NetError::new(plat::net::NetErrorKind::Denied, 0)));
                    }
                    let any = if matches!(addr.ip, IpAddr::V4(_)) { IpAddr::UNSPECIFIED_V4 } else { IpAddr::V6([0; 16]) };
                    let sock = Arc::new(UdpSocket::bind(&SocketAddr::new(any, 0))?);
                    let inbox = Arc::new(plat::sync::Mutex::new(VecDeque::new()));
                    let stop = Arc::new(AtomicBool::new(false));
                    let (s, i, st) = (sock.clone(), inbox.clone(), stop.clone());
                    let max = crate::packet::max_datagram(cfg.max_payload.clamp(1, crate::packet::MAX_UDP_PAYLOAD));
                    if !crate::reap::spawn(128 * 1024, move || udp_reader(s, addr, i, st, max)) {
                        return Err(Error::Net(plat::net::NetError::new(plat::net::NetErrorKind::Other, 0)));
                    }
                    let mut core = ClientCore::new(cfg, plat::random_bytes::<32>(), false);
                    core.start(now());
                    let mut c = Client { core, io: Io::Udp(Udp { sock, server: addr, inbox, stop }) };
                    c.flush();
                    Ok(c)
                }
                #[cfg(not(any(windows, target_os = "linux", target_vendor = "apple")))]
                {
                    let _ = (addr, cfg);
                    Err(Error::Unsupported)
                }
            }
            Endpoint::WebSocket(url) => {
                let o = WsOptions { max_message: cfg.max_payload + DATA_HEADER, connect_ms: cfg.connect_ms, idle_ms: cfg.timeout_ms.saturating_mul(2), ping_ms: 0, ..WsOptions::default() };
                let ws = WebSocket::connect_with(&url, o)?;
                Ok(Client { core: ClientCore::new(cfg, ws_random(), true), io: Io::Ws { ws, started: false, max_unsent: o.max_unsent } })
            }
        }
    }

    // what came, the clock, what is to send
    fn pump(&mut self) {
        let t = now();
        match &mut self.io {
            #[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
            Io::Udp(u) => {
                let got: Vec<Vec<u8>> = u.inbox.lock().drain(..).collect();
                for d in got {
                    self.core.packet(&d, t);
                }
            }
            Io::Ws { ws, started, .. } => {
                if !*started && ws.state() == WsState::Open {
                    *started = true;
                    self.core.start(t);
                }
                while let Some(m) = ws.recv() {
                    if let WsMessage::Binary(b) = m {
                        self.core.packet(&b, t);
                    }
                }
                if ws.state() == WsState::Closed {
                    let code = ws.close_info().map(|c| c.0).unwrap_or(1006);
                    self.core.transport_closed(code);
                }
            }
        }
        self.core.tick(t);
        self.flush();
    }

    fn flush(&mut self) {
        while let Some(b) = self.core.take_out() {
            match &self.io {
                #[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
                Io::Udp(u) => {
                    let _ = u.sock.send_to(&b, &u.server);
                }
                Io::Ws { ws, .. } => match ws.send_binary(&b) {
                    Ok(()) => {}
                    // over a stream an ack says that everything before it came: a packet that is
                    // not sent may not leave a gap (Delivered for it, the server waiting for a
                    // chunk forever).  One the WebSocket cannot queue (WsOptions::max_unsent
                    // bytes waiting: the reliable channel, acks, keep-alives) ends the
                    // connection, as the server ends one that does not take what it is sent
                    Err(Error::Backlog) => {
                        ws.close(CLOSE_BACKLOG, "backlog");
                        self.core.transport_closed(CLOSE_BACKLOG);
                        while self.core.take_out().is_some() {}
                        return;
                    }
                    // (not open: it is ending, and pump reports how; nothing after it goes out)
                    Err(_) => {
                        while self.core.take_out().is_some() {}
                        return;
                    }
                },
            }
        }
    }

    /// the next event; call it until None every frame (it reads, sends keep-alives, notices
    /// timeouts)
    pub fn poll(&mut self) -> Option<ClientEvent> {
        if let Some(e) = self.core.poll_event() {
            return Some(e);
        }
        self.pump();
        self.core.poll_event()
    }

    /// send a message -> its sequence number (Delivered / Lost name it later; over max_payload in
    /// pieces up to max_unreliable(), whole or not at all: the first piece's number).  Size: empty,
    /// or over max_unreliable() (ClientConfig::max_unreliable, 255 pieces, over a WebSocket what an
    /// empty queue takes, endpoint::CONTROL_ROOM left free): it can never go.  Backlog: the WebSocket
    /// has bytes waiting and the message does not fit beside them, nothing was sent; it fits an empty
    /// queue, send it again later.  In the browser no Backlog comes: the page's WebSocket buffers what
    /// it is given and does not say how much waits (unsent() is 0 there), so an app that sends faster
    /// than the link carries fills the browser's memory.
    /// NotConnected before Connected (nothing else checked: the limits come with the connection)
    /// and after the end, also when the WebSocket has closed and poll has not reported it yet
    pub fn send(&mut self, payload: &[u8]) -> Result<u16, Error> {
        if let Io::Ws { ws, max_unsent, .. } = &self.io
            && self.core.state() == State::Connected
        {
            // (before the core numbers it: flush drops what a closed WebSocket does not take, and
            // the number was Ok for a message nobody sent; CodeRabbit on #70)
            if ws.state() != WsState::Open {
                return Err(Error::NotConnected);
            }
            // (Size before Backlog: a message that can never go is not one to send again later)
            if payload.is_empty() || payload.len() > self.max_unreliable() {
                return Err(Error::Size);
            }
            let wire = crate::frag::wire_len(payload.len(), self.core.max_payload());
            // (room left for netchan's own packets: one of them that cannot be queued ends it.  In the
            // browser unsent() is 0: the page's WebSocket buffers by itself and does not tell, so no
            // Backlog comes there and a burst of pieces waits in the browser; CodeRabbit on #72)
            if ws.unsent() + wire > crate::endpoint::stream_send_budget(*max_unsent) {
                return Err(Error::Backlog);
            }
        }
        let seq = self.core.send(payload, now())?;
        self.flush();
        Ok(seq)
    }

    /// send a message on the reliable channel: any size up to ClientConfig::max_message, in
    /// order, over UDP sent again until the server has it (endpoint::ClientCore::send_reliable).
    /// It goes out at reliable_bytes_per_s, the rest with the next polls
    pub fn send_reliable(&mut self, payload: &[u8]) -> Result<(), Error> {
        self.core.send_reliable(payload, now())?;
        self.flush();
        Ok(())
    }

    /// where it stands
    pub fn state(&self) -> State {
        self.core.state()
    }

    /// whether the transport is reliable and ordered (a WebSocket)
    pub fn reliable(&self) -> bool {
        self.core.reliable()
    }

    /// the largest payload the server takes (0 before Connected)
    pub fn max_payload(&self) -> usize {
        self.core.max_payload()
    }

    /// the largest unreliable message send takes: one payload, more in pieces up to
    /// ClientConfig::max_unreliable (0 before Connected)
    pub fn max_unreliable(&self) -> usize {
        match &self.io {
            // (over a WebSocket also what an empty queue takes: WsOptions::max_unsent, CONTROL_ROOM
            // left free)
            Io::Ws { max_unsent, .. } => self.core.max_unreliable().min(crate::frag::largest_within(crate::endpoint::stream_send_budget(*max_unsent), self.core.max_payload())),
            #[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
            Io::Udp(_) => self.core.max_unreliable(),
        }
    }

    /// the connection's counts
    pub fn stats(&self) -> Stats {
        self.core.stats()
    }

    /// the congestion control over UDP: window, bytes in flight, pacing rate (None before
    /// Connected, over a WebSocket, or with ClientConfig::congestion off).  A game can size what it
    /// sends by it; send refuses only with ClientConfig::congestion_limits_send (Error::Congested)
    pub fn congestion(&self) -> Option<crate::Congestion> {
        self.core.congestion()
    }

    /// the smoothed round-trip time in ms (0 before the first ack)
    pub fn rtt_ms(&self) -> f32 {
        self.core.stats().rtt_ms
    }

    /// end the connection (DISCONNECT goes out; Disconnected(Local) follows)
    pub fn disconnect(&mut self) {
        self.core.disconnect();
        self.flush();
        match &self.io {
            Io::Ws { ws, .. } => ws.close(1000, ""),
            #[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
            Io::Udp(_) => {}
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if self.core.state() == State::Connected {
            self.disconnect();
        }
        #[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
        if let Io::Udp(u) = &self.io {
            u.stop.store(true, Ordering::Release);
        }
    }
}

// the random bytes of a WebSocket attempt (only its nonce comes from them): random where the
// system has a generator; the browser's needs none that is secret (TCP proved the address, and a
// WebSocket has no keys of its own)
fn ws_random() -> [u8; 32] {
    #[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
    {
        plat::random_bytes::<32>()
    }
    #[cfg(not(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android")))]
    {
        let mut r = [0u8; 32];
        r[..8].copy_from_slice(&(plat::time_us() ^ 0x9e37_79b9_7f4a_7c15).to_le_bytes());
        r
    }
}
