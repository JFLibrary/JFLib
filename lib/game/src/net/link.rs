// link -- the netcode on real sockets: netchan's Server and Client under NetServer and NetClient
//
//   serve(server, game, now_ns)   one round of a server's loop: netchan's events into the game, the ticks
//                                 due, the game's messages out, the connections it ends closed (Windows,
//                                 Linux, Apple: netchan::Server needs netio)
//   NetLink<M>                    a client's channel and, when WELCOME asks for it, the fetch's WebSocket
//                                 (ws://host:port/path of the server's UDP address); pump(map, now) reads
//                                 both, flush() sends what the game queued, leave() ends it cleanly (LEAVE,
//                                 then netchan's DISCONNECT: the server removes the figure at once)
//
// An app with messages of its own on the same connections (lib/voice's, a lobby's) calls serve_with and pump_with:
// its closure sees netchan's events first and keeps its messages; NetLink::send and send_reliable send them.  Byte 0
// tells them apart: the netcode's are 1 ..= 8 and 0x81 ..= 0x88 (bit 7 is proto::EXT), any other is the app's.
//
// A server's loop: serve(..) then server.wait(ms to the next tick) (never plat::sleep_ms(1) on Windows:
// docs/TRANSPORT.md).  A client's frame: link.pump(map, now), n = link.game.advance(now), n times
// link.game.step(map, input), link.flush().

use alloc::format;
use alloc::string::String;

use netchan::{Client, ClientConfig, Endpoint};

use super::client::NetClient;
use super::predict::Movement;

/// one round of a server's loop (see the module header) -> the ticks run
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
pub fn serve<S: super::server::RoomSim>(server: &mut netchan::Server, game: &mut super::server::NetServer<S>, now_ns: u64) -> u32 {
    serve_with(server, game, now_ns, |_| false)
}

/// serve for an app that has messages of its own on these connections: `own` sees every event first, and a message
/// (Message, Reliable) it returns true for is the app's, the game does not get it.  The app sends its own with
/// netchan's Server::send and send_reliable
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
pub fn serve_with<S: super::server::RoomSim>(
    server: &mut netchan::Server,
    game: &mut super::server::NetServer<S>,
    now_ns: u64,
    mut own: impl FnMut(&netchan::ServerEvent) -> bool,
) -> u32 {
    use netchan::ServerEvent::{Message, Reliable};
    while let Some(e) = server.poll() {
        if !own(&e) || !matches!(e, Message { .. } | Reliable { .. }) {
            game.on_event(&e);
        }
    }
    let n = game.advance(now_ns);
    while let Some((id, b)) = game.take_out() {
        let _ = server.send(id, &b);
    }
    while let Some(id) = game.take_close() {
        server.disconnect(id);
    }
    n
}

/// a client's channels (see the module header)
pub struct NetLink<M: Movement> {
    /// the game's client
    pub game: NetClient<M>,
    chan: Client,
    fetch: Option<Client>,
    cfg: ClientConfig,
    host: Option<String>,
    path: String,
    /// sends netchan refused (Size, Backlog, NotConnected)
    pub send_errors: u64,
}

impl<M: Movement> NetLink<M> {
    /// connect to `ep`; `path` is the server's WebSocket path (for a fetch of a UDP client)
    pub fn connect(ep: Endpoint, cfg: ClientConfig, game: NetClient<M>, path: &str) -> Result<NetLink<M>, netchan::Error> {
        let mut game = game;
        game.set_reliable(matches!(ep, Endpoint::WebSocket(_)));
        let host = match &ep {
            Endpoint::Udp(a) => Some(match a.ip {
                plat::net::IpAddr::V4(b) => format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]),
                plat::net::IpAddr::V6(_) => format!("[{}]", a.ip),
            }),
            Endpoint::WebSocket(_) => None,
        };
        let chan = Client::connect(ep, cfg)?;
        Ok(NetLink { game, chan, fetch: None, cfg, host, path: String::from(path), send_errors: 0 })
    }

    /// read the channels, feed the game, open the fetch when asked
    pub fn pump(&mut self, map: &physics::World, now_ns: u64) {
        self.pump_with(map, now_ns, |_| false);
    }

    /// pump for an app that has messages of its own on the main channel: `own` sees its every event first, and a
    /// message (Message, Reliable) it returns true for is the app's, the game does not get it
    pub fn pump_with(&mut self, map: &physics::World, now_ns: u64, mut own: impl FnMut(&netchan::ClientEvent) -> bool) {
        use netchan::ClientEvent::{Message, Reliable};
        while let Some(e) = self.chan.poll() {
            if !own(&e) || !matches!(e, Message { .. } | Reliable(_)) {
                self.game.on_event(map, &e, now_ns);
            }
        }
        if let Some((port, _)) = self.game.fetch_request() {
            if let Some(h) = &self.host {
                let url = format!("ws://{}:{}{}", h, port, self.path);
                let cfg = ClientConfig { max_payload: 64 * 1024, ..self.cfg };
                self.fetch = Client::connect(Endpoint::WebSocket(url), cfg).ok();
            }
        }
        let mut done = false;
        if let Some(f) = &mut self.fetch {
            while let Some(e) = f.poll() {
                done |= matches!(e, netchan::ClientEvent::Disconnected(_));
                self.game.on_fetch_event(map, &e, now_ns);
            }
        }
        if done {
            self.fetch = None;
        }
        self.flush();
    }

    /// send what the game queued
    pub fn flush(&mut self) {
        while let Some(b) = self.game.take_out() {
            if self.chan.send(&b).is_err() {
                self.send_errors += 1;
            }
        }
        while let Some(b) = self.game.take_fetch_out() {
            match &mut self.fetch {
                Some(f) => {
                    if f.send(&b).is_err() {
                        self.send_errors += 1;
                    }
                }
                None => self.send_errors += 1,
            }
        }
    }

    /// send a message of the app's own over the main channel (netchan's Client::send); byte 0 must not be one of the
    /// netcode's (see the module header)
    pub fn send(&mut self, payload: &[u8]) -> Result<u16, netchan::Error> {
        self.chan.send(payload)
    }

    /// the same over the channel's reliable one (netchan's Client::send_reliable), which the netcode does not use
    pub fn send_reliable(&mut self, payload: &[u8]) -> Result<(), netchan::Error> {
        self.chan.send_reliable(payload)
    }

    /// leave the room: LEAVE (the server removes the figure at once), then netchan's DISCONNECT (over UDP three
    /// times) and the end of a fetch's WebSocket.  Dropping a NetLink only does the last two
    pub fn leave(&mut self) {
        self.game.leave();
        self.flush();
        self.chan.disconnect();
        if let Some(f) = &mut self.fetch {
            f.disconnect();
        }
        self.fetch = None;
    }

    /// the main channel (its state, stats, round-trip time)
    pub fn channel(&self) -> &Client {
        &self.chan
    }

    /// a fetch's WebSocket is open
    pub fn fetching(&self) -> bool {
        self.fetch.is_some()
    }
}
