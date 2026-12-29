// netchan -- message channels for games (G7d, docs/TRANSPORT.md)
//
//   Client::connect(Endpoint::Udp(addr) | Endpoint::WebSocket(url), ClientConfig)
//            poll() -> ClientEvent (Connected, Message { seq, data }, Reliable(data),
//            Delivered(seq), Lost(seq), Disconnected(reason)), send(payload) -> seq,
//            send_reliable(message), state, reliable, max_payload, stats; send takes messages
//            up to max_unreliable (64 KiB), over one payload in pieces (FRAGMENT)
//   Server::new(ServerConfig) [.bind_udp(addr)] [.listen_ws(addr, path) | .ws_endpoint()]
//            poll() -> ServerEvent, send(id, payload) -> seq, send_reliable(id, message),
//            disconnect(id), stats(id)
//            (Windows, Linux, Apple: it needs netio's HTTP server)
//   Host::bind(addr, HostConfig): one UDP socket that accepts and connects; with a Server as
//            rendezvous (introduce) two players meet directly through their NATs, or relayed
//   WebSocket::connect(url): one non-blocking client type for the browser and the desktop
//   packet / conn / endpoint / seal / reliable / frag: the wire format, the sequence numbers and
//            acks, the handshake, its keys, the reliable channel, the pieces of large unreliable
//            messages -- without I/O, for tests on a simulated network and for other transports
//
// The same channel over two transports: unreliable and unordered over UDP (a handshake with a
// stateless cookie and X25519 keys, every packet after it sealed with ChaCha20-Poly1305,
// keep-alives and timeouts; optionally a static server key the client pins), reliable and
// ordered over a WebSocket (the browser's only way, docs/GAME.md E8; wss:// encrypts it).  Both carry the same header: a
// sequence number per packet and acks of the newest 33 received, so the netcode (G7e) learns
// which packets arrived over either.  Beside the packets, a reliable, ordered channel on both
// (send_reliable, reliable.rs): messages up to max_message (1 MiB), over UDP in chunks of a
// packet, resent until acknowledged, paced by the congestion control below over UDP (at most
// reliable_bytes_per_s; a fixed pace with ServerConfig/ClientConfig::congestion off), over a
// WebSocket at that fixed pace.  Unreliable messages over one payload go
// in pieces (frag.rs) and arrive whole or not at all.  Limits everywhere: payload sizes,
// packets and bytes a second per connection, connections per server and per address, handshake
// answers a second, the reliable channel's message size, queue and pace.  Over UDP NewReno (cc.rs)
// counts what is in flight and paces the reliable channel to the network; send it only advises.
//
// Why a crate of its own and not netio: netio is not built for the browser (plat has no sockets
// there), and the client side must run in the browser; the WebSocket client type
// needs netio on the desktop (names on Linux go through netio::dns) and plat's JS host in the
// browser, which only a crate above both can choose per target.  Not lib/game either (G7b builds
// it at the same time; the transport has no game in it).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::String;

/// congestion control of a UDP connection: NewReno with pacing
pub mod cc;
/// a game client's channel to its server (UDP or WebSocket, never blocking)
pub mod client;
/// one connection's sequence numbers, acks, keep-alives and round-trip time, without I/O
pub mod conn;
/// the server's and the client's protocol without I/O (the caller's clock)
pub mod endpoint;
/// unreliable messages over one payload: their pieces and the receiver's reassembly
pub mod frag;
/// the wire format
pub mod packet;
/// the reliable, ordered channel beside the packets: chunks, their resends, the reassembly
pub mod reliable;
/// NAT traversal: a server as rendezvous, hole punching, relaying; one socket that accepts and connects
pub mod rendezvous;
/// the handshake's keys and the sealing of UDP packets
pub mod seal;
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
/// one UDP socket that accepts and connects: hole punching and relaying through a rendezvous
pub mod host;
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
mod reap;
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
/// a game server's channels: UDP and WebSocket clients in one table
pub mod server;
/// one WebSocket client type for every target
pub mod ws;

pub use cc::Congestion;
pub use client::{Client, Endpoint};
pub use conn::Stats;
pub use endpoint::{ClientConfig, ClientEvent, ServerConfig, ServerEvent, State};
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
pub use host::Host;
pub use rendezvous::{HostConfig, HostEvent};
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
pub use server::{Server, WsEndpoint};
pub use ws::{WebSocket, WsMessage, WsOptions, WsState};

/// which transport a connection runs over
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// UDP: unreliable, unordered
    Udp,
    /// a WebSocket: reliable, ordered
    WebSocket,
}

/// why a connection ended
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// this side ended it
    Local,
    /// the peer sent DISCONNECT with this code (packet::BYE_*)
    Peer(u8),
    /// nothing came for timeout_ms
    Timeout,
    /// the handshake did not finish within connect_ms
    ConnectTimeout,
    /// the server refused: it is full (or the address has max_per_ip connections)
    Full,
    /// the server speaks another protocol id
    Protocol,
    /// the peer broke the rate limits (the server ended it)
    RateLimit,
    /// the WebSocket under it closed with this code (1006: without a close frame)
    Closed(u16),
    /// the same address made a new handshake
    Replaced,
    /// the server did not prove the static key of ClientConfig::server_key: it has none (DENY),
    /// or its ACCEPT did not check (another server, or someone on the path in its place)
    ServerKey,
}

/// why a call failed
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// not on this target: UDP in the browser; everything on Android for now (plat and netio have
    /// their sockets there, this crate does not use them yet)
    Unsupported,
    /// the network; NetErrorKind::Denied: the app's permissions (net.connect / net.listen)
    Net(plat::net::NetError),
    /// not a ws:// or wss:// URL (or "/path" in the browser)
    Url(String),
    /// an empty payload, or one over the limit of the connection
    Size,
    /// more waits to be sent than the WebSocket's queue takes (WsOptions::max_unsent)
    Backlog,
    /// not connected (yet, or any more)
    NotConnected,
    /// the message would go past the congestion window (only with congestion_limits_send)
    Congested,
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::Unsupported => f.write_str("not supported on this target"),
            Error::Net(e) => write!(f, "{}", e),
            Error::Url(u) => write!(f, "not a WebSocket URL: {}", u),
            Error::Size => f.write_str("payload empty or too large"),
            Error::Backlog => f.write_str("too much waits to be sent"),
            Error::NotConnected => f.write_str("not connected"),
            Error::Congested => f.write_str("the congestion window is full"),
        }
    }
}

impl From<plat::net::NetError> for Error {
    fn from(e: plat::net::NetError) -> Self {
        Error::Net(e)
    }
}
