// interop -- netio's WebSocket against other implementations and the Autobahn|Testsuite
// (tools/ws_check.py):
//
//   nettest --ws-echo PORT [--deflate SPEC]   an echo server on 127.0.0.1:PORT (0: any) at every
//                                             path; prints "nettest ws-echo PORT", then one
//                                             "agreed ..." line per connection; GET /quit ends it
//   nettest --ws-peer URL [--deflate SPEC]    a client against an echo server: messages of many
//                                             shapes, whole and in frames, must come back the
//                                             same; prints "agreed ..." and "ok N"
//   nettest --autobahn URL [--agent A] [--deflate SPEC]   the client of the Autobahn fuzzing
//                                             server: /getCaseCount, every /runCase?case=N&agent=A
//                                             echoed, /updateReports
//
// SPEC: on[,level=N][,window=N][,peer_window=N][,nct][,peer_nct][,threshold=N] (netio::ws::Deflate);
// without --deflate the extension is off.  The limits are wide (64 MiB messages, a million
// fragments, no rates to speak of): the suites send large and many messages on purpose.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use netio::ws::{self, Acceptor, ClientConfig, Deflate, DeflateParams, Limits, Message, WsError};
use netio::{Request, Response, ServerConfig};
use plat::net::{IpAddr, SocketAddr};

use crate::{out, pattern, Rng};

/// the limits of the suites' connections
fn wide() -> Limits {
    Limits {
        max_message: 64 << 20,
        max_frame: 64 << 20,
        max_fragments: 1 << 20,
        messages_per_s: 1_000_000,
        bytes_per_s: u32::MAX,
        idle_ms: 60_000,
        ping_ms: 0,
        ..Limits::default()
    }
}

/// SPEC (see the top) -> the settings; None when it is malformed
pub fn parse_spec(spec: &str) -> Option<Deflate> {
    let mut d = Deflate::on();
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        // (a flag takes no value: "nct=false" is refused, not taken as nct)
        let (k, v) = match part.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (part, None),
        };
        let n = || v.and_then(|v| v.parse::<usize>().ok());
        match (k, v) {
            ("on", None) => {}
            ("off", None) => d.enabled = false,
            ("nct", None) => d.no_context_takeover = true,
            ("peer_nct", None) => d.peer_no_context_takeover = true,
            ("level", Some(_)) => d.level = n()?.min(9) as u8,
            ("window", Some(_)) => d.window_bits = n()?.clamp(8, 15) as u8,
            ("peer_window", Some(_)) => d.peer_window_bits = n()?.clamp(8, 15) as u8,
            ("threshold", Some(_)) => d.threshold = n()?,
            _ => return None,
        }
    }
    Some(d)
}

/// "agreed none" or "agreed window=W nct=0|1 peer_window=P peer_nct=0|1"
pub fn agreed_line(p: Option<DeflateParams>) -> String {
    match p {
        None => String::from("agreed none"),
        Some(p) => format!("agreed window={} nct={} peer_window={} peer_nct={}", p.window_bits, p.no_context_takeover as u8, p.peer_window_bits, p.peer_no_context_takeover as u8),
    }
}

/// the echo loop of the suites: every message back as it came, until the connection ends
fn echo(w: ws::WebSocket) {
    loop {
        let r = match w.recv() {
            Ok(Message::Text(t)) => w.send_text(&t),
            Ok(Message::Binary(b)) => w.send_binary(&b),
            Err(_) => return,
        };
        if r.is_err() {
            return;
        }
    }
}

/// --ws-echo PORT -> exit code
pub fn echo_server(port: u16, d: Deflate) -> i32 {
    let quit = Arc::new(AtomicBool::new(false));
    let q = quit.clone();
    let acc = Arc::new(Acceptor::new(Limits { max_connections: 256, ..wide() }).deflate(d));
    let handler: netio::server::Handler = Arc::new(move |req: &Request| {
        if req.path() == "/quit" {
            q.store(true, Ordering::Release);
            return Response::text(200, "bye");
        }
        acc.accept(req, |w| {
            out(&format!("{}\n", agreed_line(w.deflate())));
            echo(w);
        })
    });
    let cfg = ServerConfig { threads: 64, read_ms: 10_000, idle_ms: 10_000, ..ServerConfig::default() };
    let s = match netio::Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), cfg, handler) {
        Ok(s) => s,
        Err(e) => {
            out(&format!("nettest ws-echo: no server on port {}: {}\n", port, e));
            return 1;
        }
    };
    out(&format!("nettest ws-echo {}\n", s.local_addr().port));
    while !quit.load(Ordering::Acquire) {
        plat::sleep_ms(50);
    }
    s.stop();
    0
}

/// the messages --ws-peer sends: (name, binary, bytes, frame size for send_fragmented or 0)
fn shapes() -> Vec<(&'static str, bool, Vec<u8>, usize)> {
    let mut rng = Rng::new(0x7773_7065);
    let noise = rng.bytes(3000);
    // the same noise again 20 000 bytes later: a match only a 32 KiB window reaches
    let far = [&noise[..], &alloc::vec![0x2a; 20_000][..], &noise[..]].concat();
    let near = [&noise[..300], &rng.bytes(200)[..], &noise[..300]].concat();
    let mut v = alloc::vec![
        ("Hello", false, b"Hello".to_vec(), 0),
        ("empty text", false, Vec::new(), 0),
        ("empty binary", true, Vec::new(), 0),
        ("one byte", true, alloc::vec![0x42], 0),
        ("text with umlauts", false, "Grüße aus dem Würfelspiel – ✓ ".repeat(300).into_bytes(), 0),
        ("noise 1000", true, rng.bytes(1000), 0),
        ("pattern 100 KB", true, pattern(100_000), 0),
        ("noise 300 KB", true, rng.bytes(300_000), 0),
        ("a match 23 KB back", true, far.clone(), 0),
        ("a match 500 bytes back", true, near, 0),
        ("zeros 1 MiB", true, alloc::vec![0u8; 1 << 20], 0),
        ("text in frames of 7", false, "Würfel ✓ ".repeat(200).into_bytes(), 7),
        ("a match 23 KB back in frames of 1000", true, far, 1000),
    ];
    // noise again in the next message, 3000, 600 and 200 bytes back: across messages the peer's
    // zlib keeps only the agreed window, so a reference farther back fails there
    for n in [3000, 600, 200] {
        let b = rng.bytes(n);
        v.push(("noise", true, b.clone(), 0));
        v.push(("the same noise in the next message", true, b, 0));
    }
    for i in 0..50 {
        let m = format!("{{\"zug\": {}, \"spieler\": \"Anna\", \"würfel\": [{}, {}]}}", i, i % 6 + 1, (i * 5) % 6 + 1);
        v.push(("a stream of similar messages", false, m.into_bytes(), 0));
    }
    v.push(("Hello again", false, b"Hello".to_vec(), 0));
    v
}

/// --ws-peer URL -> exit code
pub fn peer(url: &str, d: Deflate) -> i32 {
    let cfg = ClientConfig { limits: wide(), deflate: d, ..ClientConfig::default() };
    let w = match ws::connect(url, &cfg) {
        Ok(w) => w,
        Err(e) => {
            out(&format!("FAIL connect: {}\n", e));
            return 1;
        }
    };
    out(&format!("{}\n", agreed_line(w.deflate())));
    let mut n = 0;
    for (name, binary, bytes, frame) in shapes() {
        let op = if binary { ws::OP_BINARY } else { ws::OP_TEXT };
        let sent = if frame > 0 {
            w.send_fragmented(op, &bytes, frame)
        } else if binary {
            w.send_binary(&bytes)
        } else {
            w.send_text(core::str::from_utf8(&bytes).unwrap_or(""))
        };
        if let Err(e) = sent {
            out(&format!("FAIL {}: send: {}\n", name, e));
            return 1;
        }
        let want = if binary { Message::Binary(bytes) } else { Message::Text(String::from_utf8(bytes).unwrap_or_default()) };
        match w.recv_timeout(Some(10_000)) {
            Ok(Some(m)) if m == want => n += 1,
            Ok(Some(m)) => {
                out(&format!("FAIL {}: {} bytes came back different\n", name, m.bytes().len()));
                return 1;
            }
            Ok(None) => {
                out(&format!("FAIL {}: no echo within 10 s\n", name));
                return 1;
            }
            Err(e) => {
                out(&format!("FAIL {}: {}\n", name, e));
                return 1;
            }
        }
    }
    w.close(1000, "done");
    out(&format!("ok {}\n", n));
    0
}

/// one connection to the fuzzing server: echo until it ends -> the first text message it sent
/// (/getCaseCount's count; nothing else is kept, a case sends a thousand messages of 128 KiB)
fn autobahn_conn(url: &str, cfg: &ClientConfig) -> Result<Option<String>, WsError> {
    let w = ws::connect(url, cfg)?;
    let mut first = None;
    loop {
        let r = match w.recv() {
            Ok(Message::Text(t)) => {
                let r = w.send_text(&t);
                if first.is_none() {
                    first = Some(t);
                }
                r
            }
            Ok(Message::Binary(b)) => w.send_binary(&b),
            Err(WsError::Closed(..)) => return Ok(first),
            Err(e) => return Err(e),
        };
        if r.is_err() {
            return Ok(first);
        }
    }
}

/// --autobahn URL -> exit code (the verdicts are in the suite's report)
pub fn autobahn(base: &str, agent: &str, d: Deflate) -> i32 {
    let base = base.trim_end_matches('/');
    let cfg = ClientConfig { limits: wide(), deflate: d, ..ClientConfig::default() };
    // (the count comes as a text message the client echoes before the server closes)
    let count = match autobahn_conn(&format!("{}/getCaseCount", base), &cfg) {
        Ok(t) => match t.as_deref().and_then(|s| s.trim().parse::<usize>().ok()).filter(|&n| n > 0) {
            Some(n) => n,
            None => {
                out(&format!("FAIL getCaseCount: no case count in {:?}\n", t));
                return 1;
            }
        },
        Err(e) => {
            out(&format!("FAIL getCaseCount: {}\n", e));
            return 1;
        }
    };
    out(&format!("nettest autobahn: {} cases\n", count));
    for i in 1..=count {
        let r = autobahn_conn(&format!("{}/runCase?case={}&agent={}", base, i, agent), &cfg);
        if let Err(e) = r {
            // (the cases that break the protocol end here on purpose)
            out(&format!("case {}: {}\n", i, e));
        }
    }
    match autobahn_conn(&format!("{}/updateReports?agent={}", base, agent), &cfg) {
        Ok(_) => {
            out("nettest autobahn: reports updated\n");
            0
        }
        Err(e) => {
            out(&format!("FAIL updateReports: {}\n", e));
            1
        }
    }
}
