# jflib-netchan

Message channels for games, part of [JFLib](https://jflib.org): the same channel over UDP and over
a WebSocket, so a game server takes desktop players over UDP and browser players over a WebSocket
in one table. Every packet has a sequence number and acknowledges the newest 33 packets it
received, so the netcode learns which packets arrived over either transport. It is plain Rust,
without the standard library and without a line of `unsafe` code.

- **UDP** (Windows, Linux, macOS): unreliable and unordered, and encrypted. A connection
  handshake with a stateless cookie (nothing is kept for an address before it proved that it
  receives there, and no answer is larger than its request) agrees on keys of this connection
  alone (X25519); every packet after it is sealed with ChaCha20-Poly1305. Keep-alives and
  timeouts.
- **WebSocket** (everywhere, and the browser's only way): reliable and ordered, over the browser's
  own WebSocket (`plat::net::WebSocket` through the page's host) or netio's on the desktop.
- **Reliable messages** on both, beside the packets: any size up to 1 MiB, in order and exactly
  once, over UDP in chunks that are sent again until they arrive.
- **Large unreliable messages:** `send` takes up to 64 KiB; over one payload it goes in pieces that
  arrive whole or not at all, with bounded memory at the receiver.
- **Congestion control** over UDP: NewReno as QUIC has it, with pacing, for the reliable channel
  (beside TCP on the tests' links, see below); for the game's own packets it advises (`congestion()`).
- **NAT traversal:** two players behind NATs meet through a netchan server as rendezvous: directly
  by hole punching, or through the server when their NATs do not allow it.
- **Limits:** the payload of a packet (1200 bytes over UDP, 64 KiB over a WebSocket), the largest
  unreliable message, packets and bytes a second per connection, connections per server and per
  address, handshake answers a second, the size, queue and pace of reliable messages, the
  receiver's memory for pieces.

## How it is used

```rust
use jflib::netchan::{Client, ClientConfig, ClientEvent, Endpoint};

// desktop: Endpoint::Udp(addr); the browser: a WebSocket, "/game" on the page's own server
let mut client = Client::connect(Endpoint::WebSocket("/game".into()), ClientConfig { protocol: 0x47414d45, ..Default::default() })?;
// every frame
while let Some(event) = client.poll() {
    match event {
        ClientEvent::Connected => {}
        ClientEvent::Message { seq, data } => { /* a snapshot of the server */ }
        ClientEvent::Delivered(seq) => { /* the server has our packet seq */ }
        ClientEvent::Lost(seq) => {}
        ClientEvent::Reliable(data) => { /* a message of the reliable channel */ }
        ClientEvent::Disconnected(reason) => {}
        _ => {}
    }
}
let seq = client.send(&input_bytes)?;
```

```rust
use jflib::netchan::{Server, ServerConfig, ServerEvent};

let mut server = Server::new(ServerConfig { protocol: 0x47414d45, ..Default::default() });
server.bind_udp(&udp_addr)?;            // desktop players
server.listen_ws(&http_addr, "/game")?; // browser players (or ws_endpoint() in an own netio handler)
while let Some(event) = server.poll() {
    if let ServerEvent::Message { id, data, .. } = event {
        server.send(id, &data)?;
    }
}
```

## Reliable messages

`send` puts a message into one packet, or into pieces when it is larger (below): it may arrive late
or not at all, never twice. The `Delivered` and `Lost` of its sequence number are the sender's
decision from the acks (the packets were acknowledged, or the acks passed them by; a packet a whole
window of 1024 passed without an answer is decided then: lost over UDP, delivered over a WebSocket),
not a receipt of what the other app took; a connection that ends first ends a send without either. For what must arrive (the
map, the full state when a player joins, chat, events), `send_reliable(message)` on the client
and `send_reliable(id, message)` on the server take messages of any size up to `max_message`
(1 MiB). The other side gets each one exactly once, whole and in the order it was sent, as
`ClientEvent::Reliable(data)` or `ServerEvent::Reliable { id, data }`.

```rust
server.send_reliable(id, &map_bytes)?;              // 300 KB: about 250 packets over UDP
while let Some(event) = client.poll() {
    if let ClientEvent::Reliable(map) = event { /* the whole map */ }
}
```

Over UDP a message is cut into chunks of a packet each, in packets of their own kind that share
the sequence numbers and acks of the others. A chunk goes again when its packet was lost or no
ack came within a timeout from the measured round-trip time. The receiver acknowledges these
packets within 10 ms, and keeps chunks that come early until their turn. The chunks go out at
`reliable_bytes_per_s` (128 KiB a second), below what a server takes from one client by
default, so 1 MiB takes about six seconds. `send_reliable` refuses a message over `max_message`
(`Error::Size`) and one that would make more than `max_reliable_queued` (4 MiB) wait
(`Error::Backlog`). A peer that breaks the protocol of this channel is disconnected. Over a
WebSocket the same messages go in the same chunks and are never sent twice.

## Large unreliable messages

A message over one payload (1200 bytes over UDP) goes in pieces when it is at most `max_unreliable`
(64 KiB by default, in `ServerConfig` and `ClientConfig`; at most 255 pieces). Nothing changes for
the caller: `send` returns one sequence number, the first piece's, and `Delivered` or `Lost` name it
once for the whole message. `Delivered` comes when every piece was acknowledged or, over a WebSocket
only, a full window decided it delivered (as for one packet, above); the receiver may still drop the
message for its limits (below). `Lost` comes as soon as the sender counts any piece lost (the
receiver may still have it all when only acks were lost). Both come under the first piece's number;
a connection that ends first ends the message without either. The other side gets the message as one
`Message` under that number, whole or not at all: a lost piece drops the message, so
with independent losses a message of n pieces arrives with the n-th power of the chance of one
packet, as long as every piece comes within a second and the receiver's limits push none out (more
than 16 messages waiting for pieces at once). At most 255 pieces: with small payloads that limits before `max_unreliable` does, and
`max_unreliable()` tells the actual limit.

```rust
let seq = client.send(&big_state)?;          // 20 KB: 17 pieces over UDP
client.max_unreliable();                     // what send takes: 65536
```

The pieces are a packet kind of their own (FRAGMENT) with the sequence numbers, acks and seal of
the others; a message of one payload still goes as one DATA packet, byte for byte as before. The
receiver holds at most 16 messages under way per connection and 4 × `max_unreliable` bytes of
pieces, over UDP drops a message that is not whole within a second (over a WebSocket it waits, below), and drops a message in pieces over its
own `max_unreliable` whole (both sides must agree; a message of one payload goes as DATA and is not
checked against it; `Stats::fragments_dropped` counts them, once while the receiver remembers the
message: the last 64, until its last piece falls behind the receive window). A peer whose pieces
break the format is disconnected, also for a copy whose count differs from its message's while the
receiver still knows the message (under way, or remembered as dropped; one handed out is not
remembered). Every piece counts against the receiver's `packets_per_s` and `bytes_per_s`, and one
dropped there loses the message: with the server's defaults (300 packets and 256 KiB a second,
bursts of 2 s) a message of 64 KiB is 55 pieces and about 67 KB, so about four a second at most;
over a WebSocket pieces that come faster than the receiver's budget has room for (bursts of 2 ×
`bytes_per_s` and 2 × `packets_per_s`, refilled at those rates; the number of pieces alone does not
decide it) end the connection. Over a WebSocket a message under way waits for its next piece
as long as it takes (nothing is lost there; over UDP a second). Pieces are new in this version and
nothing is negotiated: a peer on 0.2.2 drops them over UDP (the sender counts the message `Lost`
once the acks pass it by); over a WebSocket a 0.2.2 server ends the connection (`Protocol`, the open
send ends without either), while a 0.2.2 client drops them and stays, so a later ack may count the
message `Delivered`. Client and server should come from the same version. Over a WebSocket,
unreliable sends leave `endpoint::CONTROL_ROOM` free for netchan's own packets (64 KiB, at most a
quarter of the queue); in the browser the page's WebSocket buffers by itself and tells netchan
nothing, so no `Backlog` comes there. For game state that changes every tick, a snapshot that
fits one packet is still the better choice: one lost packet then costs one snapshot, not a whole
message of many.

## Congestion control

Over UDP every packet with a payload counts as in flight until it is acknowledged or declared lost
(behind the newest acknowledged packet and three numbers or more behind it, or sent more than 9/8
of the round trip ago; without a newer ack none is), and NewReno (RFC 9002) keeps a
congestion window: slow start, half the window on a loss once per round trip, one datagram more per
window after that. The reliable channel sends within the window, paced over the round trip, and
resends a lost chunk at once; with the window full and an ack overdue, at most two packets go past it
as probes per timeout; `reliable_bytes_per_s` stays its upper limit. Beside a TCP Reno flow of
the textbook on the tests' simulated bottleneck, netchan's goodput against TCP's was 1.00, 0.90 and
0.77 at 1 MB/s / 40 ms, 2 MB/s / 80 ms and 3 MB/s / 80 ms, between 0.77 and 1.46 on nine links from
0.5 to 4 MB/s, and 3.59 on the smallest of them (0.5 MB/s, 20 ms: netchan takes more there).

`send` is not held back: a game's 60 packets a second do not grow the window, and random loss on a
radio link would shrink it and drop inputs. The game reads it instead and sizes what it sends:

```rust
if let Some(c) = client.congestion() {
    // c.window, c.in_flight, c.rate_bytes_per_s, c.srtt_ms, c.min_rtt_ms
}
```

`congestion_limits_send: true` (with `congestion` on) in the config makes `send` refuse a message that would go past the
window (`Error::Congested`), except when nothing is in flight: then a message larger than the window
still goes, all its pieces at once, so that it is not held back for good; `congestion: false` keeps the fixed pace of `reliable_bytes_per_s`
alone, for a link that is known. Over a WebSocket TCP does all of it.

## Players meeting through their NATs

A `Host` is one UDP socket that both accepts connections and makes them. Two players each run one
and connect it to the same netchan `Server`, which serves as rendezvous; the server's app decides
who meets whom and introduces them. The rest happens by itself.

```rust
use jflib::netchan::{ClientConfig, ClientEvent, Host, HostConfig, HostEvent, ServerEvent};

let mut host = Host::bind(&any_addr, HostConfig::default())?;
let rv = host.connect(rendezvous_addr, ClientConfig { protocol: GAME, ..Default::default() });
// every frame (poll is None until something has come):
while let Some(e) = host.poll() {
    match e {
        HostEvent::Link { link, event: ClientEvent::Connected } if link == rv => {
            host.register(rv)?;      // the LAN addresses and the key the guest will pin
            host.whoami(rv)?;        // answered once the REGISTER is in
        }
        HostEvent::Link { link, event: ClientEvent::Seen(_) } if link == rv => {
            // tell the rendezvous's app, which then calls server.introduce(host_id, guest_id)
        }
        HostEvent::Server(ServerEvent::Connected { id, .. }) => { /* the guest came (we host) */ }
        HostEvent::Peer { link, addr, .. } => { /* our link to the host; addr None: relayed */ }
        _ => {}
    }
}
```

Both send small PUNCH packets to each other's public and LAN addresses, so each NAT opens for the
other, and a punch that arrives is answered to where it came from (the mapping a symmetric NAT made
for this peer). The guest connects to the first address a valid punch came from, with the host's
static key pinned. Without a punch within three seconds, or if that direct connection fails before it
is up (with `relay` on and the link to the rendezvous still there; a direct link that ends later, or
one the app ends, does not fall back), the guest connects through the rendezvous: its packets are forwarded inside its own sealed connection to the
server, and the peers' connection inside is sealed end to end as long as the guest pins the
host's key (which itself comes through the rendezvous: the relay keeps nothing from a rendezvous
that lies). The rendezvous's app introduces once the host's REGISTER is in (a WHOAMI after it
answers once it is). Simulated against every kind of NAT
(RFC 4787), the pairs meet directly unless one is symmetric and the other port-restricted or
symmetric; those are relayed. Without `register` (the host's key) the guest connects only through
the rendezvous: it could not pin the host on a direct link. A host that sends punches needs
`net.connect` for its peers when the app has a `PERMISSIONS` file.

## Security over UDP

Someone who listens reads nothing, and a packet that was changed, forged or sent again is dropped
before the game sees it: the payload is encrypted, the header with the sequence number and the
acks is authenticated with it, and the nonce is the packet's full 64-bit number, so a replay
fails its tag or is found by the receive window. The keys are new for every connection (ephemeral
X25519 on both sides), so a key that leaks later does not open what was recorded before.

Ephemeral keys alone do not tell the client who answered: someone on the path could take the
server's place. Against that the server can have a static key, whose public half the client
knows (shipped with the game, or from its server list):

```rust
// once, kept by the server's operator: 32 random bytes
server.set_static_key(secret);
let public = server.public_key();       // give this to the clients

// the client: only the holder of the secret can finish the handshake
let cfg = ClientConfig { protocol: 0x47414d45, server_key: Some(public_key), ..Default::default() };
```

A client with the wrong key, or a server without one, ends with `Reason::ServerKey`. What stays
open: clients are not authenticated (that is the game's login), and someone on the path can always
drop packets. Over a WebSocket the channel has no encryption of its own; `wss://` is it.

`netchan::endpoint` has the protocol of both sides without I/O (`ServerCore`, `ClientCore`, the time
comes from the caller), for tests on a simulated network and for other transports; `netchan::packet`
the wire format, `netchan::conn` the sequence numbers and acks, `netchan::seal` the keys and the
seal.

## Platforms

Windows, Linux, macOS and iOS; the client in the browser (over a WebSocket only). Not on Android
yet: every call gives `Error::Unsupported` there. The server needs netio's HTTP server: not in the browser.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::netchan`. All of JFLib's crates share one
version and are released together. Its sockets go through the platform layer, so the network rules
of an app's `PERMISSIONS` file apply (`net.connect` for the server's address, `net.listen` for a
server's sockets; in the browser `net.connect` on the WebSocket URL's host and port).

## What's new in 0.2.3

**Peers on 0.2.2 and 0.2.3:** messages larger than a packet go out in pieces, which 0.2.2 does not
understand. Update servers and the rendezvous first, or set `max_unreliable` to 0. `ServerConfig`
and `ClientConfig` have new fields.

New are congestion control over UDP and connections between players behind routers: a netchan server
introduces them, and relays where no direct way opens. Everything is in the
[changelog](https://docs.rs/crate/jflib-netchan/latest/source/CHANGELOG.md), what an app has to
change in the [upgrade guide](https://github.com/JFLibrary/JFLib/blob/main/docs/UPGRADING.md).

## Documentation

- [Transport for games](https://github.com/JFLibrary/JFLib/blob/main/docs/TRANSPORT.md) (German):
  the design, the wire format, the limits, the tests and the measurements
- [API reference](https://github.com/JFLibrary/JFLib/blob/main/docs/API.md#netchan): every public
  item of `netchan`, also on [docs.rs](https://docs.rs/jflib-netchan)

## License

MIT or Apache-2.0, at your choice.
