// room -- a room with a voice chat: the connection, the microphone, the loudspeakers and, for the one who opens
// it, the server; everything an app needs around lib/voice
//
//   Door::Host(addr) / Door::Join(addr, key)   be the server of a room at addr / go to the one there
//   Room::open(door, name, silent)         a thread of its own keeps the room going (step) until the Room is dropped,
//                                          whatever the window does
//   room.invitation()                      (the host's) where the room is and its key, as Door::parse takes them
//   room.lock() -> Inner                   chat (lib/voice's Chat), people, me, mic(), error, stranger: what the window
//                                          shows and sets
//
// The host's key: a server makes an X25519 key for each room; ADDRESS#KEY (64 hexadecimal digits) names both.  Who
// joins with the key talks to this host or to nobody (netchan's ClientConfig::server_key); with the address alone,
// whoever answers there is taken for the host.
//
// The room's own messages go over the reliable channel: the client's is `N` and its name, the server's `P`, the
// client's number and everybody's numbers and names.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use netchan::{Client, ClientConfig, ClientEvent, Endpoint, Reason, Server, ServerConfig, ServerEvent};
use plat::audio::{AudioError, Capture, CaptureConfig, CaptureState, Config, Stream};
use plat::net::{IpAddr, NetError, NetErrorKind, SocketAddr};
use plat::sync::{Mutex, MutexGuard};
use voice::{Chat, ChatConfig, Everyone, Relay, RelayConfig};

const PROTOCOL: u32 = 0x5643_0001;
/// the longest name (bytes)
const NAME: usize = 40;

/// how one gets into a room
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    Host(SocketAddr),
    /// the host's address and, where it is known, its key
    Join(SocketAddr, Option<[u8; 32]>),
}

/// why a text is no invitation
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadDoor {
    Address,
    Key,
}

impl Door {
    /// ADDRESS or ADDRESS#KEY, the way into somebody's room
    pub fn parse(s: &str) -> Result<Door, BadDoor> {
        let (addr, key) = s.trim().split_once('#').map_or((s.trim(), None), |(a, k)| (a, Some(k)));
        let addr = SocketAddr::parse(addr).ok_or(BadDoor::Address)?;
        // (a key that is none is never taken for a missing one: the user counts on it)
        let key = key.map(|k| parse_key(k).ok_or(BadDoor::Key)).transpose()?;
        Ok(Door::Join(addr, key))
    }
}

fn parse_key(s: &str) -> Option<[u8; 32]> {
    let (digits, rest) = s.as_bytes().as_chunks::<2>();
    let digit = |b: u8| (b as char).to_digit(16);
    let mut key = [0u8; 32];
    if digits.len() != key.len() || !rest.is_empty() {
        return None;
    }
    for (k, [high, low]) in key.iter_mut().zip(digits) {
        *k = (digit(*high)? << 4 | digit(*low)?) as u8;
    }
    Some(key)
}

pub struct Room {
    inner: Arc<Mutex<Inner>>,
    stop: Arc<AtomicBool>,
    thread: Option<plat::Thread>,
}

pub struct Inner {
    host: Option<Host>,
    client: Client,
    pub chat: Chat,
    mic: Option<Result<Capture, AudioError>>,
    speakers: Option<Stream>,
    name: String,
    /// this client's number and everybody's, as the server counts them
    pub me: u16,
    pub people: Vec<(u16, String)>,
    /// what went wrong: no sound, the connection is gone
    pub error: String,
    /// somebody without the key answers at the address
    pub stranger: bool,
    samples: Vec<f32>,
}

/// the server's side
struct Host {
    server: Server,
    relay: Relay,
    /// connection, number, name
    people: Vec<(u32, u16, String)>,
    last: u16,
}

impl Room {
    /// silent: without loudspeakers (tests)
    pub fn open(door: Door, name: &str, silent: bool) -> Result<Room, netchan::Error> {
        let (host, addr, server_key) = match door {
            Door::Host(addr) => {
                let (host, own) = Host::open(addr)?;
                let key = host.server.public_key();
                (Some(host), own, key)
            }
            Door::Join(addr, key) => (None, addr, key),
        };
        let client = Client::connect(Endpoint::Udp(addr), ClientConfig { protocol: PROTOCOL, server_key, ..ClientConfig::default() })?;
        let sound = Config { rate: voice::RATE, channels: 2, latency_ms: 60, name: "" };
        let mut error = String::new();
        let speakers = if silent { None } else { Stream::open(&sound).map_err(|e| error = format!("{e}")).ok() };
        let inner = Inner {
            host,
            client,
            chat: Chat::new(ChatConfig::DEFAULT),
            mic: None,
            speakers,
            name: String::from(name),
            me: 0,
            people: Vec::new(),
            error,
            stranger: false,
            samples: Vec::new(),
        };
        let (inner, stop) = (Arc::new(Mutex::new(inner)), Arc::new(AtomicBool::new(false)));
        let (i, s) = (inner.clone(), stop.clone());
        let thread = plat::thread_spawn(0, alloc::boxed::Box::new(move || {
            while !s.load(Ordering::Relaxed) {
                i.lock().step(plat::time_us() * 1000);
                plat::sleep_ms(5);
            }
        }));
        if thread.is_none() {
            // (nobody would keep the room going)
            return Err(NetError::new(NetErrorKind::Other, 0).into());
        }
        Ok(Room { inner, stop, thread })
    }

    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock()
    }

    /// where the room can be joined, if this is its server
    pub fn addr(&self) -> Option<SocketAddr> {
        self.lock().host.as_ref().and_then(|h| h.server.udp_addr())
    }

    /// ... with the key, for the others (Door::parse).  On every address (0.0.0.0) they need this computer's own instead
    pub fn invitation(&self) -> Option<String> {
        let (addr, key) = (self.addr()?, self.lock().host.as_ref().and_then(|h| h.server.public_key())?);
        let mut s = format!("{addr}#");
        key.iter().for_each(|b| s.push_str(&format!("{b:02x}")));
        Some(s)
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join();
        }
        self.lock().client.disconnect();
    }
}

impl Inner {
    fn step(&mut self, now_ns: u64) {
        if let Some(h) = &mut self.host {
            h.step(now_ns);
        }
        while let Some(e) = self.client.poll() {
            match e {
                ClientEvent::Connected => {
                    self.chat.connect(true); // (netchan seals what goes over UDP)
                    let _ = self.client.send_reliable(&[b"N", self.name.as_bytes()].concat());
                }
                ClientEvent::Message { data, .. } | ClientEvent::Reliable(data) => {
                    if !self.chat.message(&data, now_ns)
                        && let Some((me, people)) = read_people(&data)
                    {
                        (self.me, self.people) = (me, people);
                    }
                }
                ClientEvent::Disconnected(reason) => {
                    self.chat.disconnect();
                    self.people.clear();
                    self.stranger = reason == Reason::ServerKey;
                    self.error = if self.stranger { String::new() } else { format!("{reason:?}") };
                }
                _ => {}
            }
        }
        self.listen();
        while let Some(m) = self.chat.take_out() {
            let _ = if m.reliable { self.client.send_reliable(&m.data) } else { self.client.send(&m.data).map(drop) };
        }
        if let Some(s) = &mut self.speakers {
            self.samples.resize(s.writable() * 2, 0.0);
            self.chat.play(&mut self.samples);
            s.write(&self.samples);
        }
        while self.chat.poll(now_ns).is_some() {} // (the window asks chat.speakers() itself)
    }

    /// the microphone: opened when it is needed first, recording only while the chat wants it
    fn listen(&mut self) {
        let want = self.chat.wants_microphone();
        if want && self.mic.is_none() {
            self.mic = Some(Capture::open(&CaptureConfig { voice: true, ..CaptureConfig::new(voice::RATE, 1) }));
        }
        let Some(Ok(mic)) = &mut self.mic else { return };
        if !want {
            mic.pause();
        } else if mic.state() == CaptureState::Paused {
            mic.clear(); // (nothing from before the key, the mute or the room)
            mic.start();
        }
        self.samples.resize(mic.readable(), 0.0);
        let n = mic.read(&mut self.samples);
        self.chat.record(&self.samples[..n]);
    }

    /// what the microphone does (None: it was not needed yet)
    pub fn mic(&self) -> Option<Result<CaptureState, AudioError>> {
        self.mic.as_ref().map(|m| m.as_ref().map(|c| c.state()).map_err(|e| *e))
    }
}

impl Host {
    fn open(addr: SocketAddr) -> Result<(Host, SocketAddr), netchan::Error> {
        let mut server = Server::new(ServerConfig { protocol: PROTOCOL, ..ServerConfig::default() });
        server.set_static_key(plat::random_bytes());
        let at = server.bind_udp(&addr)?;
        // (a room on every address is joined at this computer's own; at keeps an IPv6 address's scope)
        let own = match addr.ip {
            ip if !ip.is_unspecified() => at,
            IpAddr::V4(_) => SocketAddr::new(IpAddr::LOCALHOST_V4, at.port),
            IpAddr::V6(_) => SocketAddr::new(IpAddr::LOCALHOST_V6, at.port),
        };
        Ok((Host { server, relay: Relay::new(RelayConfig::DEFAULT), people: Vec::new(), last: 0 }, own))
    }

    fn step(&mut self, now_ns: u64) {
        while let Some(e) = self.server.poll() {
            match e {
                ServerEvent::Message { id, data, .. } | ServerEvent::Reliable { id, data } => {
                    if !self.relay.message(id, &data, now_ns, &mut Everyone) {
                        self.named(id, &data);
                    }
                }
                ServerEvent::Disconnected { id, .. } => {
                    self.relay.leave(id);
                    self.people.retain(|p| p.0 != id);
                    self.tell();
                }
                _ => {}
            }
        }
        while let Some(m) = self.relay.take_out() {
            let _ = if m.reliable { self.server.send_reliable(m.conn, &m.data) } else { self.server.send(m.conn, &m.data).map(drop) };
        }
    }

    /// a client says its name: it takes part
    fn named(&mut self, conn: u32, data: &[u8]) {
        let Some(name) = data.strip_prefix(b"N").filter(|n| n.len() <= NAME).and_then(|n| core::str::from_utf8(n).ok()) else { return };
        if self.people.iter().all(|p| p.0 != conn)
            && let Some(number) = next_number(self.last, |n| self.people.iter().any(|p| p.1 == n))
        {
            self.last = number;
            self.people.push((conn, number, String::from(name)));
            self.relay.join(conn, number, 0, true);
            self.tell();
        }
    }

    /// everybody hears who is here
    fn tell(&mut self) {
        let mut all = Vec::new();
        for (_, number, name) in &self.people {
            all.extend(number.to_le_bytes());
            all.push(name.len() as u8);
            all.extend(name.as_bytes());
        }
        for (conn, number, _) in &self.people {
            let _ = self.server.send_reliable(*conn, &[b"P", &number.to_le_bytes()[..], &all].concat());
        }
    }
}

/// the number after last that nobody has (it wraps around: the first people of a long evening may still be here)
pub fn next_number(last: u16, taken: impl Fn(u16) -> bool) -> Option<u16> {
    (1..=u16::MAX).map(|k| last.wrapping_add(k)).find(|n| !taken(*n))
}

fn read_people(data: &[u8]) -> Option<(u16, Vec<(u16, String)>)> {
    let (me, mut rest) = data.strip_prefix(b"P")?.split_first_chunk::<2>()?;
    let mut people = Vec::new();
    while let Some((head, after)) = rest.split_first_chunk::<3>() {
        let (name, after) = after.split_at_checked(head[2] as usize)?;
        people.push((u16::from_le_bytes([head[0], head[1]]), String::from_utf8_lossy(name).into_owned()));
        rest = after;
    }
    Some((u16::from_le_bytes(*me), people))
}
