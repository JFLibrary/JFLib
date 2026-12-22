// net -- one real connection for everything: game::net's snapshots and inputs, the app's own messages and the voices,
// over UDP and over a WebSocket on localhost, in real time.  The order of calls is the one of an app

use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;

use game::net::arena::{self, Arena, ArenaConfig};
use game::net::client::{ClientOptions, NetClient, Phase};
use game::net::link::{NetLink, serve_with};
use game::net::proto;
use game::net::server::{NetServer, ServerOptions};
use game::net::walker::Walker;
use game::net::{NetInput, RoomCode};
use netchan::{ClientConfig, ClientEvent, Endpoint, Server, ServerConfig, ServerEvent, Transport};
use plat::net::{IpAddr, SocketAddr};
use voice::{Chat, ChatConfig, Everyone, Relay, RelayConfig, Status, TAG, Talk};

use crate::chat::found;
use crate::{T, say};

const PROTOCOL: u32 = 0x564F_0001;

/// the voice chat's room for a room of the game
fn room_of(code: &RoomCode) -> u64 {
    code.0.iter().fold(0, |n, b| n << 8 | *b as u64)
}

struct Player {
    link: NetLink<Walker>,
    chat: Chat,
    mic: Vec<f32>,
    heard: Vec<f32>,
    /// samples of 1/16 ms recorded and played so far
    at: u64,
    /// answers to the app's own messages
    echoes: u32,
}

/// the app's messages to the voice chat, then to the server
fn send(link: &mut NetLink<Walker>, chat: &mut Chat) {
    while let Some(m) = chat.take_out() {
        let _ = if m.reliable { link.send_reliable(&m.data) } else { link.send(&m.data).map(drop) };
    }
}

pub fn run(t: &mut T) {
    // byte 0: the netcode's are 1 ..= 8 with proto::EXT or without, the voice chat's is none of them
    let netcode = |b: u8| (proto::MSG_HELLO..=proto::MSG_LEAVE).contains(&(b & !proto::EXT));
    let theirs: alloc::vec::Vec<u8> = (0..=255u8).filter(|&b| netcode(b)).collect();
    t.check(theirs.len() == 16 && theirs.contains(&0x85) && !netcode(TAG) && !netcode(0x89), "net: byte 0 of the netcode is 1 ..= 8 and 0x81 ..= 0x88, the voice chat's is another");
    // (the relay's and the clients' allow_plain)
    for (relay_plain, chat_plain, ms) in [(true, true, 6500), (false, false, 1500), (true, false, 1500)] {
        if let Err(e) = play(t, relay_plain, chat_plain, ms) {
            t.check(false, &format!("net: sockets on localhost: {e}"));
        }
    }
}

/// a server and two players, one over UDP, one over a WebSocket, for `ms`
fn play(t: &mut T, relay_plain: bool, chat_plain: bool, ms: u64) -> Result<(), netchan::Error> {
    let allow_plain = relay_plain && chat_plain;
    let mut server = Server::new(ServerConfig { protocol: PROTOCOL, ..ServerConfig::default() });
    let any = SocketAddr::new(IpAddr::LOCALHOST_V4, 0);
    let udp = server.bind_udp(&any)?;
    let ws = server.listen_ws(&any, "/game")?;
    let world = ArenaConfig { props: 40, moving: 10, ..ArenaConfig::default() };
    let mut game = NetServer::new(ServerOptions::default(), 7, Box::new(move |_| Arena::new(world)));
    let mut relay = Relay::new(RelayConfig { allow_plain: relay_plain, ..RelayConfig::DEFAULT });
    let map = arena::map(&world);
    let mut players: Vec<Player> = Vec::new();
    let speech = say::say(&say::WOMAN, say::HELLO);
    // the time of the game and of the voices: it stands still while the machine does not get to this test, which then
    // takes longer (else everything of a second that was slept through would come at once, more than anybody may say)
    let (mut now_us, mut looked) = (0, plat::time_us());
    loop {
        let t_us = plat::time_us();
        now_us += (t_us - looked).min(20_000);
        looked = t_us;
        let now = now_us * 1000;
        if now_us > ms * 1000 {
            break;
        }
        // the second player comes to the first one's room
        let room = players.first().and_then(|p| p.link.game.welcome()).map(|w| w.room);
        if players.len() < 2 && (players.is_empty() || room.is_some()) {
            let sealed = players.is_empty();
            let to = if sealed { Endpoint::Udp(udp) } else { Endpoint::WebSocket(format!("ws://{ws}/game")) };
            let opts = ClientOptions { name: format!("Player {}", players.len() + 1), room, ..ClientOptions::default() };
            let client = NetClient::new(opts, Walker::default(), arena::schema(), arena::baseline(&world));
            let link = NetLink::connect(to, ClientConfig { protocol: PROTOCOL, ..ClientConfig::default() }, client, "/game")?;
            let mut chat = Chat::new(ChatConfig { talk: Talk::Open, allow_plain: chat_plain, ..ChatConfig::DEFAULT });
            chat.connect(sealed);
            players.push(Player { link, chat, mic: Vec::new(), heard: Vec::new(), at: now_us * 16 / 1000, echoes: 0 });
        }

        // the server
        let mut echo = Vec::new();
        serve_with(&mut server, &mut game, now, |e| match e {
            ServerEvent::Message { id, data, .. } | ServerEvent::Reliable { id, data } => {
                // (the game removes the player at once: nothing more of it goes to the others, whatever else of it
                // still waits in this round)
                if proto::is_leave(data) {
                    relay.leave(*id);
                    return false;
                }
                if data.first() == Some(&b'A') {
                    echo.push((*id, data.clone()));
                    return true;
                }
                relay.message(*id, data, now, &mut Everyone)
            }
            ServerEvent::Disconnected { id, .. } => {
                relay.leave(*id);
                false
            }
            _ => false,
        });
        // who plays takes part (a call for somebody who does already changes nothing)
        for code in game.rooms() {
            for (id, peer, _) in game.players(&code) {
                relay.join(id, peer, room_of(&code), server.peer(id).is_some_and(|p| p.0 == Transport::Udp));
            }
        }
        while let Some(m) = relay.take_out() {
            let _ = if m.reliable { server.send_reliable(m.conn, &m.data) } else { server.send(m.conn, &m.data).map(drop) };
        }
        for (id, data) in echo {
            let _ = server.send(id, &data);
        }

        // the players
        for p in &mut players {
            let (chat, echoes) = (&mut p.chat, &mut p.echoes);
            p.link.pump_with(&map, now, |e| match e {
                ClientEvent::Message { data, .. } if data.first() == Some(&b'A') => {
                    *echoes += 1;
                    true
                }
                ClientEvent::Message { data, .. } | ClientEvent::Reliable(data) => chat.message(data, now),
                _ => false,
            });
            for _ in 0..p.link.game.advance(now) {
                p.link.game.step(&map, NetInput::default());
                if p.link.game.phase() == Phase::Playing {
                    let _ = p.link.send(b"A message of the app's own");
                }
            }
            p.link.flush();
            // 10 ms of the microphone and the loudspeakers at a time
            while p.at + 160 < now_us * 16 / 1000 {
                p.at += 160;
                let n = p.mic.len().min(160);
                let mut samples: Vec<f32> = p.mic.drain(..n).collect();
                samples.resize(160, 0.0);
                p.chat.record(&samples);
                let mut out = [0.0f32; 320];
                p.chat.play(&mut out);
                p.heard.extend(out.iter().step_by(2));
            }
            while p.chat.poll(now).is_some() {}
            send(&mut p.link, &mut p.chat);
        }
        // each speaks once both are there (and knows how the server sees it)
        if players.len() == 2 && relay.stats.sent + relay.stats.refused == 0 && players.iter().all(|p| p.chat.status().is_some()) && players[0].mic.is_empty() {
            players.iter_mut().for_each(|p| p.mic = speech.clone());
        }
        server.wait(1);
    }

    for (p, name) in players.iter().zip(["UDP", "WebSocket"]) {
        let g = &p.link.game;
        let ok = g.phase() == Phase::Playing && g.stats().bad == 0 && g.stats().no_base == 0 && g.stats().snapshots > ms / 1000 * 15;
        t.check(ok, &format!("net: {name}: the game goes on beside the voices ({} snapshots)", g.stats().snapshots));
        t.check(p.echoes as u64 > ms / 1000 * 30, &format!("net: {name}: the app's own messages come through ({} answers)", p.echoes));
        if allow_plain {
            let (l, at) = found(&speech, &p.heard);
            t.check(l > 0.8, &format!("net: {name}: the other one's speech is heard ({l:.3}, from {at} ms on)"));
        }
    }
    if !allow_plain {
        let is = |i: usize, s| players.get(i).is_some_and(|p| p.chat.status() == Some(s));
        let silent = players.iter().all(|p| p.heard.iter().all(|s| *s == 0.0));
        let spoke = relay.stats.received > 0;
        let what = if relay_plain { "the server allows it, the client does not" } else { "neither allows it" };
        t.check(is(0, Status::Open) && is(1, Status::Unencrypted) && spoke && silent && relay.stats.sent == 0, &format!("net: {what}: no speech to or from a ws:// connection ({} packets said over UDP)", relay.stats.received));
    }
    Ok(())
}
