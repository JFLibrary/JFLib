// h2t -- checks of HTTP/2 without I/O: netpkt::h2's client and server through each other
// (requests and answers with bodies, content-length and trailers, 3 MB through windows the
// embedder opens, a head across CONTINUATIONs, GOAWAY), its refusals of a peer's frames made by
// hand (preface, frame size, windows, idle streams, malformed requests, too many streams, the
// HPACK bomb answered 431, Rapid Reset, MadeYouReset, CONTINUATION and PING floods), check_fields;
// and netpkt::hpack against RFC 7541's examples; netio's client and server over HTTP/2 (TLS with
// ALPN h2: bodies both ways, a streamed answer, HEAD, 204, 40 requests from 4 threads on one
// connection, a client of HTTP/1.1 only at the same server, h2c with prior knowledge, a new
// connection after the server's idle GOAWAY); the server against slow peers (h2_clocks) and the
// client's waits and writes (h2_client_waits)
// (integers, Huffman, the requests of C.3 and C.4 with a table of 4096, the responses of C.6 with
// one of 256 and its evictions), the encoder's blocks read back and byte for byte where the RFC's
// choices are its own, the decoder's refusals (index 0 and past the tables, a size update after a
// field or past the announced size or missing after it went down, Huffman padding and EOS, an
// integer too long, a block cut short) and the HPACK bomb (a list too large: refused, the table
// still the peer's)

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use netpkt::h2::{self, Config, Conn, Event, Kind};
use netpkt::hpack::{self, Decoder, Encoder, Field, HpackError, DEFAULT_TABLE};

use crate::T;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0)).collect()
}

fn fields(list: &[(&str, &str)]) -> Vec<Field> {
    list.iter().map(|(n, v)| Field::new(n.as_bytes(), v.as_bytes())).collect()
}

fn show(f: &[Field]) -> String {
    f.iter().map(|x| format!("{}: {}", String::from_utf8_lossy(&x.name), String::from_utf8_lossy(&x.value))).collect::<Vec<_>>().join(", ")
}

pub fn run(t: &mut T) {
    hpack_basics(t);
    hpack_rfc(t);
    hpack_encoder(t);
    hpack_refusals(t);
    h2_exchange(t);
    h2_heads(t);
    h2_statuses(t);
    h2_head_alone(t);
    h2_early_data(t);
    h2_flow(t);
    h2_refusals(t);
    h2_floods(t);
    h2_fields(t);
    h2_netio(t);
    h2_clocks(t);
    h2_client_waits(t);
    h2_server_limits(t);
    let spun = PUMP_SPUN.load(core::sync::atomic::Ordering::Relaxed);
    t.eq("two HTTP/2 cores fed to each other come to rest each time (runs out of their budget)", spun, 0);
}

/// netio's server: past max_requests a request is refused (REFUSED_STREAM, not handled); a 204
/// from a handler with a body goes without it
fn h2_server_limits(t: &mut T) {
    use netio::server::{Server, ServerConfig};
    use plat::net::{IpAddr, SocketAddr};
    let cfg = ServerConfig { threads: 2, max_requests: 1, ..ServerConfig::default() };
    // the handler's calls, by target: the refused request reaches it not at all
    let calls = Arc::new(plat::sync::Mutex::new(Vec::new()));
    let c2 = calls.clone();
    let counting: netio::server::Handler = Arc::new(move |r: &netio::http::Request| {
        c2.lock().push(r.target.clone());
        handler(r)
    });
    // two requests that come in one read (by a script: TCP may part one write): the first handled,
    // the second refused
    let mut c = Conn::client(Config::default());
    c.request(&req("GET", "/proto?first"), true);
    c.request(&req("GET", "/proto?second"), true);
    // request_on speaks HTTP/1.1: a stream that agreed on h2 is an error, nothing is written to it
    let agreed = AgreedH2(Recorded(plat::sync::Mutex::new(Vec::new())));
    let r = netio::Url::parse("https://localhost/").ok_or(netio::client::HttpError::Bad).and_then(|u| netio::client::Client::new().request_on(&agreed, "GET", &u, &netio::http::Headers::new(), &[]));
    let n = agreed.0.0.lock().len();
    t.check(&format!("request_on over a stream that agreed on h2 (ALPN): an error, {n} bytes written ({:?})", r.as_ref().map(|r| r.status).map_err(|e| format!("{e}"))), matches!(r, Err(netio::client::HttpError::Tls(_))) && n == 0);
    let io = Recorded(plat::sync::Mutex::new(Vec::new()));
    netio::h2::serve(&io, SocketAddr::new(IpAddr::LOCALHOST_V4, 1), None, &cfg, &counting, &core::sync::atomic::AtomicBool::new(false), &c.take_out());
    c.push(&io.0.lock());
    let ce = c.take_events();
    let answered = ce.iter().any(|e| matches!(e, Event::Headers { stream: 1, .. }));
    let refused = ce.iter().any(|e| matches!(e, Event::Reset { stream: 3, code: h2::REFUSED_STREAM, .. }));
    let called = calls.lock().clone();
    t.check(&format!("max_requests 1, two requests in one read: the first answered, the second REFUSED_STREAM without its handler (answered {answered}, refused {refused}, {called:?})"), answered && refused && called == alloc::vec![String::from("/proto?first")]);
    let Ok(plain) = Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), ServerConfig { threads: 2, ..ServerConfig::default() }, Arc::new(handler)) else {
        return t.check("HTTP/2 limits: the second server", false);
    };
    let mut h2c = netio::client::Client::new();
    h2c.h2c = true;
    let r = netio::Url::parse(&format!("http://localhost:{}/nocontent", plain.local_addr().port)).ok_or(netio::client::HttpError::Bad).and_then(|u| h2c.get(&u, &netio::http::Headers::new()));
    t.eq("a handler's 204 with a body: 204 without it (no content-length either)", r.map(|r| (r.status, r.body_bytes().len(), r.headers.get("content-length").is_none())).map_err(|e| format!("{}", e)), Ok((204, 0, true)));
    let r = netio::Url::parse(&format!("http://localhost:{}/same", plain.local_addr().port)).ok_or(netio::client::HttpError::Bad).and_then(|u| h2c.get(&u, &netio::http::Headers::new()));
    t.eq("a handler's 304 keeps its content-length, without a body", r.map(|r| (r.status, r.body_bytes().len(), r.headers.get("content-length").map(String::from))).map_err(|e| format!("{}", e)), Ok((304, 0, Some(String::from("123")))));
    // write_ms 0: no limit on a write, as over HTTP/1.1
    if let Ok(free) = Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), ServerConfig { threads: 2, write_ms: 0, ..ServerConfig::default() }, Arc::new(handler)) {
        let r = netio::Url::parse(&format!("http://localhost:{}/big", free.local_addr().port)).ok_or(netio::client::HttpError::Bad).and_then(|u| h2c.get(&u, &netio::http::Headers::new()));
        t.eq("write_ms 0: 2 MB through the windows", r.map(|r| (r.status, r.body_bytes().len())).map_err(|e| format!("{}", e)), Ok((200, 2_000_000)));
        free.stop();
    } else {
        t.check("HTTP/2 limits: the server without a write limit", false);
    }
    let pp = plain.local_addr().port;
    // a streamed answer: its head out before the producer's slow second piece
    if let Some(h) = h2_client(t, pp, 3000) {
        let f = netio::h2::request_fields("GET", "http", "localhost", "/slowstream", &netio::http::Headers::new());
        let deadline = Some(plat::time_us() + 500_000);
        let head = h.open(&f, &[], deadline).and_then(|id| {
            let r = h.head(id, deadline);
            h.finish(id);
            r
        });
        t.check("a streamed answer's head goes before its producer's next piece", head.is_ok_and(|(s, _)| s == 200));
    }
    // a caller's Content-Length that is not the body's: the body's goes
    let mut hd = netio::http::Headers::new();
    hd.add("Content-Length", "8");
    let r = netio::Url::parse(&format!("http://localhost:{}/echo", pp)).ok_or(netio::client::HttpError::Bad).and_then(|u| h2c.request("POST", &u, &hd, b"abc"));
    t.eq("a POST whose Content-Length says 8 for 3 bytes: the body's length goes, echoed", r.map(|r| r.body_bytes().to_vec()).map_err(|e| format!("{}", e)), Ok(b"abc".to_vec()));
    let r = netio::Url::parse(&format!("http://localhost:{}/echo", pp)).ok_or(netio::client::HttpError::Bad).and_then(|u| h2c.request("GET", &u, &hd, b""));
    t.eq("a GET whose Content-Length says 8 without a body: 0 goes, answered", r.map(|r| (r.status, r.body_bytes().len())).map_err(|e| format!("{}", e)), Ok((200, 0)));
    plain.stop();
}

/// how often /slowstream's producer began its slow second piece (its request is open then)
static SLOW_IN: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// set: /slowstream's second piece waits until it is cleared (a test that needs its request
/// open meanwhile; 10 s at most), not a second
static SLOW_HOLD: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// the routes of the HTTP/2 tests and of --h2-serve: /proto (h1 or h2: netio's client sends
/// Connection over HTTP/1.1, HTTP/2 never carries it; curl sends none over either), /echo, /big
/// (2 MB), /stream (1 MiB in pieces), /empty (204)
/// (both servers) /as103, /as600, /as600stream: what is no final answer; /host, /peer: the request's Host
/// in brackets, the port it came from
pub(crate) fn odd_answer(r: &netio::http::Request) -> Option<netio::http::Response> {
    use netio::http::{Body, Headers, Response};
    let of = |body: Body| Response { status: 600, headers: Headers::new(), body };
    Some(match r.path() {
        "/as103" => Response::new(103),
        "/as600" => of(Body::Bytes(b"body".to_vec())),
        "/as600stream" => of(Body::Stream { len: None, next: alloc::boxed::Box::new(|out: &mut Vec<u8>| {
            out.extend_from_slice(b"body");
            false
        }) }),
        "/host" => Response::text(200, &format!("[{}]", r.headers.get("host").unwrap_or("none"))),
        "/peer" => Response::text(200, &format!("{}", r.peer.map_or(0, |p| p.port))),
        _ => return None,
    })
}

pub(crate) fn handler(r: &netio::http::Request) -> netio::http::Response {
    use netio::http::{Body, Headers, Response};
    let proto = if r.headers.get("connection").is_some() { "h1" } else { "h2" };
    if let Some(a) = odd_answer(r) {
        return a;
    }
    match r.path() {
        "/proto" => Response::text(200, proto),
        "/echo" => Response { status: 200, headers: Headers::new(), body: Body::Bytes(r.body.clone()) },
        "/big" => Response { status: 200, headers: Headers::new(), body: Body::Bytes(alloc::vec![b'x'; 2_000_000]) },
        "/stream" => {
            let mut n = 0u32;
            Response { status: 200, headers: Headers::new(), body: Body::Stream { len: None, next: alloc::boxed::Box::new(move |out: &mut Vec<u8>| {
                out.extend(core::iter::repeat_n((n % 251) as u8, 16 * 1024));
                n += 1;
                n < 64
            }) } }
        }
        "/empty" => Response::new(204),
        // a handler that gives a 204 a body: none goes
        "/nocontent" => Response { status: 204, headers: Headers::new(), body: Body::Bytes(b"oops!".to_vec()) },
        // a 304 with the length a 200 would have (RFC 9110 8.6)
        "/same" => {
            let mut h = Headers::new();
            h.set("Content-Length", "123");
            Response { status: 304, headers: h, body: Body::Empty }
        }
        // a streamed answer whose producer takes a second for its second piece: the head and
        // the first piece go before
        "/slowstream" => {
            let mut n = 0u32;
            Response { status: 200, headers: Headers::new(), body: Body::Stream { len: None, next: alloc::boxed::Box::new(move |out: &mut Vec<u8>| {
                n += 1;
                if n == 1 {
                    out.extend_from_slice(b"first");
                    return true;
                }
                SLOW_IN.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
                let t0 = plat::time_us();
                loop {
                    let held = SLOW_HOLD.load(core::sync::atomic::Ordering::SeqCst);
                    let waited = plat::time_us() - t0;
                    if (!held && waited >= 1_000_000) || waited >= 10_000_000 {
                        break;
                    }
                    plat::sleep_ms(10);
                }
                out.extend_from_slice(b"second");
                false
            }) } }
        }
        _ => Response::text(404, "no"),
    }
}

/// --h2-serve PORT [--tls DIR]: the routes of `handler` for curl, Node, h2spec and Python (plain:
/// HTTP/1.1 and HTTP/2 with prior knowledge; --tls: ALPN h2 and http/1.1, the CA to DIR/ca.pem)
#[cfg(not(target_os = "android"))]
pub fn serve(port: u16) -> i32 {
    use netio::server::{Server, ServerConfig, Wrap};
    use plat::net::{IpAddr, SocketAddr, TcpStream};
    let wrap: Option<Wrap> = match plat::arg_value("--tls") {
        Some(dir) => {
            let p = crate::tlst::pki(77);
            if !plat::write_file(&plat::fs::join(&dir, "ca.pem"), netio::pem::encode("CERTIFICATE", &p.ca.der).as_bytes()) {
                return 1;
            }
            let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
            scfg.alpn = alloc::vec![String::from("h2"), String::from("http/1.1")];
            Some(Arc::new(move |tcp: TcpStream| {
                let s = netio::tls::accept(alloc::boxed::Box::new(tcp), scfg.clone()).ok()?;
                Some((alloc::boxed::Box::new(s) as alloc::boxed::Box<dyn netio::Stream>, None))
            }))
        }
        None => None,
    };
    let cfg = ServerConfig { threads: 8, max_body: 8 << 20, ..ServerConfig::default() };
    let Ok(srv) = Server::start_with(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), cfg, Arc::new(handler), wrap) else { return 1 };
    plat::write_stdout(b"ready\n");
    let _ = srv;
    loop {
        plat::sleep_ms(60_000);
    }
}

/// --h2-client URL [--h2c] [--ca FILE] [--post N]: one request (a body of N bytes with --post)
/// -> "status length sha256 proto" of the answer (proto: what TLS agreed on, or h2c / http/1.1)
#[cfg(not(target_os = "android"))]
pub fn client(url: &str) -> i32 {
    use netio::client::{Client, HttpError, Pool};
    use netio::http::Headers;
    use plat::net::TcpStream;
    let Some(u) = netio::Url::parse(url) else { return 2 };
    // --ca FILE: its CA or nothing (a file that does not read or hold one is an error, never
    // Trust::Any); without --ca: Trust::Any
    let ca = match plat::arg_value("--ca") {
        Some(f) => match plat::read_file(&f).and_then(|b| netio::pem::decode_all(&String::from_utf8_lossy(&b), "CERTIFICATE").into_iter().next()).filter(|d| netio::x509::Cert::parse(d).is_some()) {
            Some(der) => Some(der),
            None => {
                plat::write_stdout(format!("error --ca {}: no certificate read\n", f).as_bytes());
                return 2;
            }
        },
        None => None,
    };
    let agreed: Arc<plat::sync::Mutex<String>> = Arc::new(plat::sync::Mutex::new(String::from("http/1.1")));
    let seen = agreed.clone();
    let mut c = Client::new().with_pool(Pool::new()).with_connector(Arc::new(move |url: &netio::Url, tcp: TcpStream| {
        let trust = match &ca {
            Some(der) => match netio::x509::Cert::parse(der) {
                Some(cert) => netio::tls::Trust::Anchors(alloc::vec![cert]),
                None => netio::tls::Trust::Any,
            },
            None => netio::tls::Trust::Any,
        };
        let cfg = netio::tls::ClientConfig { alpn: alloc::vec![String::from("h2"), String::from("http/1.1")], ..netio::tls::ClientConfig::new(trust, &url.host) };
        let s = netio::tls::connect(alloc::boxed::Box::new(tcp), cfg).map_err(|e| HttpError::Tls(format!("{}", e)))?;
        *seen.lock() = s.alpn().unwrap_or_default();
        Ok(alloc::boxed::Box::new(s) as alloc::boxed::Box<dyn netio::Stream>)
    }));
    c.h2c = plat::args().iter().any(|a| a == "--h2c");
    if c.h2c {
        *agreed.lock() = String::from("h2c");
    }
    let post: Option<usize> = plat::arg_value("--post").and_then(|n| n.parse().ok());
    let body: Vec<u8> = post.map_or(Vec::new(), |n| (0..n).map(|i| (i % 251) as u8).collect());
    let r = c.request(if post.is_some() { "POST" } else { "GET" }, &u, &Headers::new(), &body);
    match r {
        Ok(r) => {
            plat::write_stdout(format!("{} {} {} {}\n", r.status, r.body_bytes().len(), crypto::hex(&crypto::sha256(r.body_bytes())), agreed.lock().as_str()).as_bytes());
            0
        }
        Err(e) => {
            plat::write_stdout(format!("error {}\n", e).as_bytes());
            1
        }
    }
}

/// --hpack-tool FILE: HPACK against another implementation; each line of FILE is "d HEX" (a
/// block to decode) or "e N:V,N:V" (names and values in hex, to encode), through one decoder
/// and one encoder (their tables carry over) -> per line "ok N:V,..." / "err KIND" or the block
/// in hex
#[cfg(not(target_os = "android"))]
pub fn hpack_tool(file: &str) -> i32 {
    let Some(text) = plat::read_file(file) else { return 2 };
    let (mut d, mut e) = (Decoder::new(DEFAULT_TABLE, 1 << 20), Encoder::new());
    let hexs = |b: &[u8]| b.iter().map(|x| format!("{:02x}", x)).collect::<String>();
    let mut out = String::new();
    // hex in pairs, every pair hex: else an error for the line, not other bytes
    let strict = |s: &str| -> Option<Vec<u8>> {
        let b = s.as_bytes();
        if b.len() % 2 != 0 {
            return None;
        }
        // two hex digits each (from_str_radix alone would take "+f")
        b.chunks(2).map(|p| if p.iter().all(u8::is_ascii_hexdigit) { core::str::from_utf8(p).ok().and_then(|x| u8::from_str_radix(x, 16).ok()) } else { None }).collect()
    };
    for (n, line) in String::from_utf8_lossy(&text).lines().enumerate() {
        if let Some(h) = line.strip_prefix("d ") {
            let Some(bytes) = strict(h.trim()) else {
                out.push_str(&format!("err hex on line {}\n", n + 1));
                continue;
            };
            match d.decode(&bytes) {
                Ok(f) => out.push_str(&format!("ok {}\n", f.iter().map(|x| format!("{}:{}", hexs(&x.name), hexs(&x.value))).collect::<Vec<_>>().join(","))),
                Err(err) => out.push_str(&format!("err {:?}\n", err)),
            }
        } else if let Some(l) = line.strip_prefix("e ") {
            let list: Option<Vec<Field>> = l.trim().split(',').filter(|x| !x.is_empty()).map(|p| p.split_once(':').and_then(|(a, v)| Some(Field::new(&strict(a)?, &strict(v)?)))).collect();
            let Some(list) = list else {
                out.push_str(&format!("err hex on line {}\n", n + 1));
                continue;
            };
            let mut b = Vec::new();
            e.encode(&list, &mut b);
            out.push_str(&format!("{}\n", hexs(&b)));
        } else if !line.trim().is_empty() {
            // an answer line for every line, the codec untouched
            out.push_str(&format!("err unknown command on line {}\n", n + 1));
        }
    }
    plat::write_stdout(out.as_bytes());
    0
}

fn h2_netio(t: &mut T) {
    use netio::client::{Client, Connector, HttpError, Pool};
    use netio::http::Headers;
    use netio::server::{Server, ServerConfig, Wrap};
    use plat::net::{IpAddr, SocketAddr, TcpStream};
    use plat::sync::Mutex;
    let at = |port: u16, scheme: &str, path: &str| netio::Url::parse(&format!("{}://localhost:{}{}", scheme, port, path));
    let p = crate::tlst::pki(77);
    let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
    scfg.alpn = alloc::vec![String::from("h2"), String::from("http/1.1")];
    let agreed: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = agreed.clone();
    let wrap: Wrap = Arc::new(move |tcp: TcpStream| {
        let s = netio::tls::accept(alloc::boxed::Box::new(tcp), scfg.clone()).ok()?;
        seen.lock().push(s.alpn().unwrap_or_default());
        Some((alloc::boxed::Box::new(s) as alloc::boxed::Box<dyn netio::Stream>, None))
    });
    let cfg = ServerConfig { threads: 4, max_body: 4 << 20, idle_ms: 600, ..ServerConfig::default() };
    let Ok(srv) = Server::start_with(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), cfg, Arc::new(handler), Some(wrap)) else {
        return t.check("netio over HTTP/2: the server", false);
    };
    let port = srv.local_addr().port;
    let connector = |alpn: &[&str]| -> Connector {
        let (ca, alpn): (_, Vec<String>) = (p.ca.clone(), alpn.iter().map(|a| String::from(*a)).collect());
        Arc::new(move |url: &netio::Url, tcp: TcpStream| {
            let cfg = netio::tls::ClientConfig { alpn: alpn.clone(), ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![ca.clone()]), &url.host) };
            netio::tls::connect(alloc::boxed::Box::new(tcp), cfg).map(|s| alloc::boxed::Box::new(s) as alloc::boxed::Box<dyn netio::Stream>).map_err(|e| HttpError::Tls(format!("{}", e)))
        })
    };
    let c = Client::new().with_connector(connector(&["h2", "http/1.1"])).with_pool(Pool::new());
    let get = |c: &Client, path: &str| at(port, "https", path).ok_or(HttpError::Bad).and_then(|u| c.get(&u, &Headers::new()));
    t.eq("TLS agreed on h2: the answer came over HTTP/2", get(&c, "/proto").map(|r| r.body_bytes().to_vec()), Ok(b"h2".to_vec()));
    t.eq("2 MB down", get(&c, "/big").map(|r| r.body_bytes().len()), Ok(2_000_000));
    let up: Vec<u8> = (0..1_500_000u32).map(|i| (i % 253) as u8).collect();
    let echoed = at(port, "https", "/echo").ok_or(HttpError::Bad).and_then(|u| c.request("POST", &u, &Headers::new(), &up));
    t.check("1.5 MB up and back", echoed.is_ok_and(|r| r.body_bytes() == &up[..]));
    let streamed = get(&c, "/stream");
    t.check("a streamed answer of 1 MiB", streamed.is_ok_and(|r| r.body_bytes().len() == 1 << 20 && r.body_bytes()[16 * 1024 * 10] == 10));
    let head = at(port, "https", "/big").ok_or(HttpError::Bad).and_then(|u| c.request("HEAD", &u, &Headers::new(), &[]));
    t.check("HEAD: its length, no body", head.is_ok_and(|r| r.status == 200 && r.body_bytes().is_empty() && r.headers.get("content-length") == Some("2000000")));
    t.eq("204", get(&c, "/empty").map(|r| (r.status, r.body_bytes().len())), Ok((204, 0)));
    // 40 requests from 4 threads, all over the one connection the pool shares
    let mut threads = Vec::new();
    let ok = Arc::new(core::sync::atomic::AtomicUsize::new(0));
    for _ in 0..4 {
        let (c, ok) = (c.clone(), ok.clone());
        let url = at(port, "https", "/big");
        threads.extend(plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
            for _ in 0..10 {
                if url.as_ref().is_some_and(|u| c.get(u, &Headers::new()).is_ok_and(|r| r.body_bytes().len() == 2_000_000)) {
                    ok.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                }
            }
        })));
    }
    for th in threads {
        th.join();
    }
    t.eq("40 requests from 4 threads: all answered, over one TLS connection", (ok.load(core::sync::atomic::Ordering::Relaxed), agreed.lock().clone()), (40, alloc::vec![String::from("h2")]));
    // a client of HTTP/1.1 only at the same server
    let old = Client::new().with_connector(connector(&["http/1.1"]));
    t.eq("a client offering http/1.1 only: HTTP/1.1", get(&old, "/proto").map(|r| r.body_bytes().to_vec()), Ok(b"h1".to_vec()));
    // the server's idle GOAWAY: the next request takes a new connection
    plat::sleep_ms(1200);
    t.eq("after the server's idle GOAWAY: answered on a new connection", get(&c, "/proto").map(|r| r.body_bytes().to_vec()), Ok(b"h2".to_vec()));
    t.eq("... three TLS connections in all", agreed.lock().len(), 3);
    // a Session (HTTP/1.1 only) whose connector offers h2 too: refused before a byte goes
    let r = at(port, "https", "/").ok_or(HttpError::Bad).and_then(|u| netio::client::Session::new(Client::new().with_connector(connector(&["h2", "http/1.1"])), u).request("GET", "/proto", &Headers::new(), &[], 1 << 20));
    t.check("a Session on a connection that agreed on h2: refused (it speaks HTTP/1.1 only)", matches!(r, Err(HttpError::Tls(_))));
    srv.stop();
    // h2c: a plain server takes the preface, a client with h2c sends it
    let Ok(plain) = Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), ServerConfig { threads: 2, ..ServerConfig::default() }, Arc::new(handler)) else {
        return t.check("h2c: the server", false);
    };
    let pp = plain.local_addr().port;
    let mut h2c = Client::new();
    h2c.h2c = true;
    let plain_get = |c: &Client, path: &str| at(pp, "http", path).ok_or(HttpError::Bad).and_then(|u| c.get(&u, &Headers::new()));
    t.eq("h2c with prior knowledge: HTTP/2 on a plain connection", plain_get(&h2c, "/proto").map(|r| r.body_bytes().to_vec()), Ok(b"h2".to_vec()));
    t.eq("... a client without it: HTTP/1.1 at the same server", plain_get(&Client::new(), "/proto").map(|r| r.body_bytes().to_vec()), Ok(b"h1".to_vec()));
    t.eq("h2c: 2 MB down", plain_get(&h2c, "/big").map(|r| r.body_bytes().len()), Ok(2_000_000));
    // a pool of max_idle 1: an HTTP/1.1 socket put back while a request runs on the shared
    // HTTP/2 connection does not push that connection out
    let pool = Pool::with_limits(4, 1, 60_000);
    let mut shared = Client::new().with_pool(pool.clone());
    shared.h2c = true;
    let before = SLOW_IN.load(core::sync::atomic::Ordering::SeqCst);
    // the HTTP/2 request stays open until the pool is looked at, however late this thread runs
    SLOW_HOLD.store(true, core::sync::atomic::Ordering::SeqCst);
    let slow = {
        let (c, url) = (shared.clone(), at(pp, "http", "/slowstream"));
        plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
            let _ = url.map(|u| c.get(&u, &Headers::new()));
        }))
    };
    let start = plat::time_us();
    while SLOW_IN.load(core::sync::atomic::Ordering::SeqCst) == before && plat::time_us() - start < 5_000_000 {
        plat::sleep_ms(5);
    }
    let h1 = Client::new().with_pool(pool.clone());
    t.eq("max_idle 1: an HTTP/1.1 answer while an HTTP/2 request runs", plain_get(&h1, "/proto").map(|r| r.body_bytes().to_vec()), Ok(b"h1".to_vec()));
    t.eq("... its socket is kept beside the busy HTTP/2 connection (2 held, 1 idle)", (pool.connections(), pool.idle()), (2, 1));
    SLOW_HOLD.store(false, core::sync::atomic::Ordering::SeqCst);
    if let Some(th) = slow {
        th.join();
    }
    t.eq("... the next one put back: one without a request stays", (plain_get(&h1, "/proto").is_ok(), pool.connections(), pool.idle()), (true, 1, 1));
    // a pooled HTTP/2 connection taken by a request that waits for a place (the server's limit
    // of streams is 0) has no stream open yet: leased, it is not pushed out for an HTTP/1.1
    // socket put back meanwhile
    if let Some(l) = bound(t, plat::net::TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok()) {
        let zp = l.local_addr().map_or(0, |a| a.port);
        let halt = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let h2 = halt.clone();
        let zero = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            // SETTINGS: MAX_CONCURRENT_STREAMS 0, then silence
            let mut f = alloc::vec![0, 0, 6, 4, 0, 0, 0, 0, 0];
            f.extend_from_slice(&[0, 3, 0, 0, 0, 0]);
            let _ = s.write_all(&f);
            let t0 = plat::time_us();
            while !h2.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 15_000_000 {
                plat::sleep_ms(20);
            }
        }));
        let pool = Pool::with_limits(4, 1, 60_000);
        let zurl = at(zp, "http", "/");
        // the first request opens a stream before the limit is known, is not answered, and
        // leaves the connection in the pool (idle, the limit 0 known by then)
        let mut quick = Client::new().with_pool(pool.clone());
        quick.h2c = true;
        quick.timeout_ms = 400;
        let first = zurl.as_ref().ok_or(HttpError::Bad).and_then(|u| quick.get(u, &Headers::new()));
        // its wait outlasts the check (it holds the lease until the server goes at halt), however
        // late the HTTP/1.1 socket comes back
        let mut patient = Client::new().with_pool(pool.clone());
        patient.h2c = true;
        patient.timeout_ms = 12_000;
        // the first request's connection waits in the pool
        let idle_before = pool.idle();
        let waiter = {
            let (c, u) = (patient.clone(), zurl.clone());
            plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
                let _ = u.map(|u| c.get(&u, &Headers::new()));
            }))
        };
        // the waiter took the pooled connection (leased: no longer idle) and waits for a place
        let t0 = plat::time_us();
        while pool.idle() != 0 && plat::time_us() - t0 < 3_000_000 {
            plat::sleep_ms(2);
        }
        let taken = idle_before == 1 && pool.idle() == 0;
        let h1 = Client::new().with_pool(pool.clone());
        let put_back = plain_get(&h1, "/proto").map(|r| r.body_bytes().to_vec());
        let kept = pool.connections();
        halt.store(true, core::sync::atomic::Ordering::SeqCst);
        if let Some(w) = waiter {
            w.join();
        }
        if let Some(z) = zero {
            z.join();
        }
        t.check(&format!("max_idle 1: a taken HTTP/2 connection waiting for a place stays beside an HTTP/1.1 socket put back ({kept} kept)"), first.is_err() && taken && put_back.as_deref() == Ok(&b"h1"[..]) && kept == 2);
    }
    // per_host 0 keeps nothing, an HTTP/2 connection neither
    let none = Pool::with_limits(0, 8, 60_000);
    let mut unpooled = Client::new().with_pool(none.clone());
    unpooled.h2c = true;
    t.eq("per_host 0: an h2c answer", plain_get(&unpooled, "/proto").map(|r| r.body_bytes().to_vec()), Ok(b"h2".to_vec()));
    t.eq("... and no connection kept", none.idle(), 0);
    plain.stop();
}

/// pumps that ended by their budget (two cores that answer each other without end)
static PUMP_SPUN: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// both connections' bytes to each other until nothing more goes (10,000 rounds at most: counted then,
/// run's last check)
fn pump(c: &mut Conn, s: &mut Conn, ce: &mut Vec<Event>, se: &mut Vec<Event>) {
    for round in 0.. {
        if round == 10_000 {
            PUMP_SPUN.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            break;
        }
        let (a, b) = (c.take_out(), s.take_out());
        if a.is_empty() && b.is_empty() {
            break;
        }
        s.push(&a);
        c.push(&b);
        ce.extend(c.take_events());
        se.extend(s.take_events());
    }
}

fn req(method: &str, path: &str) -> Vec<Field> {
    fields(&[(":method", method), (":scheme", "https"), (":authority", "example.org"), (":path", path)])
}

fn body_of(ev: &[Event], id: u32) -> Vec<u8> {
    ev.iter().filter_map(|e| if let Event::Data { stream, data, .. } = e { (*stream == id).then_some(&data[..]) } else { None }).flatten().copied().collect()
}

fn h2_exchange(t: &mut T) {
    let (mut c, mut s) = (Conn::client(Config::default()), Conn::server(Config::default()));
    let (mut ce, mut se) = (Vec::new(), Vec::new());
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.check("preface and SETTINGS both ways, no event", ce.is_empty() && se.is_empty() && !c.dead() && !s.dead());
    let id = c.request(&req("GET", "/index.html"), true);
    t.eq("the first request: stream 1", id, Some(1));
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.check("the server sees the request", matches!(se.first(), Some(Event::Headers { stream: 1, fields, end: true }) if fields[3].value == b"/index.html"));
    s.respond(1, &fields(&[(":status", "200"), ("content-type", "text/plain"), ("content-length", "11")]), false);
    s.send(1, b"hallo welt\n");
    s.end(1);
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.check("the client gets the answer's head", ce.iter().any(|e| matches!(e, Event::Headers { stream: 1, fields, end: false } if fields[0].value == b"200")));
    t.eq("... and its body", body_of(&ce, 1), b"hallo welt\n".to_vec());
    t.check("both close the stream", ce.iter().any(|e| matches!(e, Event::Closed { stream: 1 })) && se.iter().any(|e| matches!(e, Event::Closed { stream: 1 })) && c.active() == 0 && s.active() == 0);
    // a POST with a body, an answer with trailers
    ce.clear();
    se.clear();
    let mut f = req("POST", "/upload");
    f.push(Field::new(b"content-length", b"5"));
    let id = c.request(&f, false).unwrap_or(0);
    c.send(id, b"12345");
    c.end(id);
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.eq("a POST's body at the server (stream 3)", (id, body_of(&se, 3)), (3, b"12345".to_vec()));
    s.respond(3, &fields(&[(":status", "201")]), false);
    s.send(3, b"ok");
    s.trailers(3, &fields(&[("x-checksum", "abc")]));
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.check("trailers at the client", ce.iter().any(|e| matches!(e, Event::Trailers { stream: 3, fields } if fields[0].name == b"x-checksum")));
    // a head larger than a frame: HEADERS and CONTINUATIONs
    ce.clear();
    se.clear();
    let mut f = req("GET", "/big");
    f.push(Field::new(b"x-big", &alloc::vec![b'q'; 40_000]));
    c.request(&f, true);
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.check("a head of 40 kB across CONTINUATIONs", se.iter().any(|e| matches!(e, Event::Headers { fields, .. } if fields.last().is_some_and(|x| x.value.len() == 40_000))));
    // a 1xx before the answer
    s.informational(5, &fields(&[(":status", "103"), ("link", "</s.css>; rel=preload")]));
    s.respond(5, &fields(&[(":status", "204")]), true);
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.check("103 Early Hints, then 204", ce.iter().any(|e| matches!(e, Event::Informational { stream: 5, .. })) && ce.iter().any(|e| matches!(e, Event::Headers { stream: 5, end: true, .. })));
    // GOAWAY: the client opens no more streams
    s.goaway(h2::NO_ERROR);
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.check("after the server's GOAWAY no new request", ce.iter().any(|e| matches!(e, Event::GoAway { last: 5, code: 0, .. })) && !c.can_request() && c.request(&req("GET", "/"), true).is_none());
}

/// a server's heads: one final head, no 1xx after it; content after HEAD resets the stream
fn h2_heads(t: &mut T) {
    let (mut c, mut s) = (Conn::client(Config::default()), Conn::server(Config::default()));
    let (mut ce, mut se) = (Vec::new(), Vec::new());
    let id = c.request(&req("GET", "/"), true);
    pump(&mut c, &mut s, &mut ce, &mut se);
    let first = s.respond(1, &fields(&[(":status", "200")]), false);
    let again = s.respond(1, &fields(&[(":status", "200")]), false);
    let late = s.informational(1, &fields(&[(":status", "103")]));
    t.check("a second final head, a 1xx after the final one: refused", id == Some(1) && first && !again && !late);
    // (by hand: this side's server core sends none)
    let mut c = Conn::client(Config::default());
    c.request(&req("HEAD", "/"), true);
    c.push(&fr(h2::SETTINGS, 0, 0, &[]));
    c.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &block(&mut Encoder::new(), &fields(&[(":status", "200"), ("content-length", "3")]))));
    c.push(&fr(h2::DATA, h2::END_STREAM, 1, b"abc"));
    let ce = c.take_events();
    let reset = ce.iter().any(|e| matches!(e, Event::Reset { stream: 1, code, .. } if *code == h2::PROTOCOL_ERROR));
    let data = ce.iter().any(|e| matches!(e, Event::Data { stream: 1, data, .. } if !data.is_empty()));
    t.check("content after HEAD: the client resets the stream, no byte of it given on", reset && !data);
}

/// a 1xx is informational's, a final status respond's: the other is refused and changes nothing
fn h2_statuses(t: &mut T) {
    let (mut c, mut s) = (Conn::client(Config::default()), Conn::server(Config::default()));
    let (mut ce, mut se) = (Vec::new(), Vec::new());
    c.request(&req("GET", "/"), true);
    pump(&mut c, &mut s, &mut ce, &mut se);
    let st = |v: &str| fields(&[(":status", v)]);
    let refused = [s.respond(1, &st("103"), true), s.respond(1, &st("100"), false), s.informational(1, &st("200")), s.informational(1, &st("101")), s.informational(1, &st("1xx")), s.informational(1, &[])];
    let silent = s.take_out().is_empty();
    let taken = [s.informational(1, &st("103")), s.respond(1, &st("200"), true)];
    ce.clear();
    pump(&mut c, &mut s, &mut ce, &mut se);
    let order: Vec<u8> = ce.iter().map(|e| match e { Event::Informational { .. } => 1, Event::Headers { .. } => 2, Event::Closed { .. } => 3, _ => 9 }).collect();
    t.check(&format!("a server's core: respond sends no 1xx, informational nothing else ({refused:?}, {taken:?}, {order:?})"), refused == [false; 6] && silent && taken == [true; 2] && order == [1, 2, 3]);
}

/// 204 and 304: no content and no trailers (RFC 9110 15.3.5, 15.4.5), refused both ways
fn h2_head_alone(t: &mut T) {
    for status in ["204", "304", "200"] {
        let (mut c, mut s) = (Conn::client(Config::default()), Conn::server(Config::default()));
        let (mut ce, mut se) = (Vec::new(), Vec::new());
        c.request(&req("GET", "/"), true);
        c.request(&req("GET", "/"), true);
        pump(&mut c, &mut s, &mut ce, &mut se);
        let open = s.respond(1, &fields(&[(":status", status)]), false);
        let whole = s.respond(3, &fields(&[(":status", status)]), true);
        pump(&mut c, &mut s, &mut ce, &mut se);
        // a peer that sends trailers after the head all the same (both blocks by hand: a literal
        // ":status", then "x-t: 1")
        let mut raw = Conn::client(Config::default());
        raw.request(&req("GET", "/"), true);
        raw.push(&fr(h2::SETTINGS, 0, 0, &[]));
        let mut e = Encoder::new();
        let (mut head, mut trail) = (Vec::new(), Vec::new());
        e.encode(&fields(&[(":status", status)]), &mut head);
        e.encode(&fields(&[("x-t", "1")]), &mut trail);
        raw.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &head));
        raw.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &trail));
        let re = raw.take_events();
        let trailers = re.iter().any(|e| matches!(e, Event::Trailers { .. }));
        let reset = re.iter().any(|e| matches!(e, Event::Reset { stream: 1, code: h2::PROTOCOL_ERROR, .. }));
        let body = status == "200";
        // an empty DATA frame with END_STREAM is no content: the answer is whole (RFC 9113 8.1.1 asks
        // for no END_STREAM on the head)
        let mut late = Conn::client(Config::default());
        late.request(&req("GET", "/"), true);
        late.push(&fr(h2::SETTINGS, 0, 0, &[]));
        late.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &block(&mut Encoder::new(), &fields(&[(":status", status)]))));
        late.push(&fr(h2::DATA, h2::END_STREAM, 1, &[]));
        let le = late.take_events();
        let taken = le.iter().any(|e| matches!(e, Event::Data { stream: 1, end: true, .. })) && !le.iter().any(|e| matches!(e, Event::Reset { .. }));
        t.check(&format!("a {status}: a body may follow {open}, whole {whole}; trailers after it {trailers}, the stream reset {reset}; ended by an empty DATA frame it is taken {taken}"), open == body && whole && trailers == body && reset != body && taken);
    }
}

/// a server's data, end and trailers given before its final head: they go behind it; to HEAD no content
/// at all
fn h2_early_data(t: &mut T) {
    for trailers in [false, true] {
        let (mut c, mut s) = (Conn::client(Config::default()), Conn::server(Config::default()));
        let (mut ce, mut se) = (Vec::new(), Vec::new());
        c.request(&req("GET", "/"), true);
        pump(&mut c, &mut s, &mut ce, &mut se);
        s.send(1, b"abc");
        if trailers {
            s.trailers(1, &fields(&[("x-t", "1")]));
        } else {
            s.end(1);
        }
        let early = s.take_out().len();
        // (a 103 goes though the end of the message is given already)
        let sent = s.informational(1, &fields(&[(":status", "103")]));
        ce.clear();
        pump(&mut c, &mut s, &mut ce, &mut se);
        let hints = sent && ce.len() == 1 && matches!(&ce[0], Event::Informational { stream: 1, fields } if fields.iter().any(|f| f.name == b":status" && f.value == b"103"));
        let went = s.respond(1, &fields(&[(":status", "200")]), false);
        ce.clear();
        pump(&mut c, &mut s, &mut ce, &mut se);
        let order: Vec<&str> = ce.iter().map(|e| match e { Event::Headers { .. } => "head", Event::Data { end: true, .. } => "data, end", Event::Data { .. } => "data", Event::Trailers { .. } => "trailers", Event::Closed { .. } => "closed", _ => "other" }).collect();
        let want: &[&str] = if trailers { &["head", "data", "trailers", "closed"] } else { &["head", "data, end", "closed"] };
        t.check(&format!("a server's data before its head waits for it, a 103 does not ({early} bytes before, 103 {hints}, {order:?})"), early == 0 && hints && went && order == want && body_of(&ce, 1) == b"abc");
    }
    let (mut c, mut s) = (Conn::client(Config::default()), Conn::server(Config::default()));
    let (mut ce, mut se) = (Vec::new(), Vec::new());
    c.request(&req("HEAD", "/"), true);
    c.request(&req("PUT", "/"), false);
    pump(&mut c, &mut s, &mut ce, &mut se);
    s.respond(1, &fields(&[(":status", "200"), ("content-length", "3")]), false);
    s.send(1, b"abc");
    s.end(1);
    // (a client's upload waits for no head of its own side)
    c.send(3, b"up");
    ce.clear();
    se.clear();
    pump(&mut c, &mut s, &mut ce, &mut se);
    t.check(&format!("an answer to HEAD carries no content, whatever the server gives ({} events)", ce.len()), ce.iter().any(|e| matches!(e, Event::Headers { stream: 1, .. })) && body_of(&ce, 1).is_empty() && !ce.iter().any(|e| matches!(e, Event::Reset { .. })) && ce.iter().any(|e| matches!(e, Event::Closed { stream: 1 })) && body_of(&se, 3) == b"up");
}

fn h2_flow(t: &mut T) {
    // 3 MB each way through windows the embedder opens as it takes the data
    let mut cfg = Config::default();
    cfg.auto_window = false;
    let (mut c, mut s) = (Conn::client(cfg.clone()), Conn::server(cfg));
    let (mut ce, mut se) = (Vec::new(), Vec::new());
    pump(&mut c, &mut s, &mut ce, &mut se);
    let id = c.request(&req("PUT", "/blob"), false).unwrap_or(0);
    let blob: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 / 3) as u8).collect();
    // `from` sends the blob on the stream, `to` takes it piece by piece
    let through = |from: &mut Conn, to: &mut Conn| {
        let (mut fe, mut te) = (Vec::new(), Vec::new());
        from.send(id, &blob);
        from.end(id);
        let (mut got, mut ended) = (Vec::new(), false);
        for _ in 0..200 {
            pump(from, to, &mut fe, &mut te);
            let mut took = 0;
            for e in te.drain(..) {
                if let Event::Data { stream, data, end } = e {
                    took += data.len();
                    got.extend_from_slice(&data);
                    ended |= end && stream == id;
                }
            }
            if took == 0 && from.pending(id) == 0 {
                break;
            }
            to.consumed(id, took);
        }
        (got, ended)
    };
    let (got, ended) = through(&mut c, &mut s);
    t.check(&format!("3 MB through windows opened as taken, to the stream's end ({} bytes, end {ended})", got.len()), got == blob && ended);
    let answered = s.respond(id, &fields(&[(":status", "200")]), false);
    let (got, ended) = through(&mut s, &mut c);
    t.check(&format!("... and 3 MB back through the client's, opened as it takes them ({} bytes, end {ended})", got.len()), answered && got == blob && ended);
    // without taking: the client stops at the windows (256 KiB a stream)
    let (mut c, mut s) = (Conn::client(Config::default()), Conn::server({
        let mut x = Config::default();
        x.auto_window = false;
        x
    }));
    let (mut ce, mut se) = (Vec::new(), Vec::new());
    pump(&mut c, &mut s, &mut ce, &mut se);
    let id = c.request(&req("PUT", "/blob"), false).unwrap_or(0);
    c.send(id, &blob);
    pump(&mut c, &mut s, &mut ce, &mut se);
    let held: usize = se.iter().map(|e| if let Event::Data { data, .. } = e { data.len() } else { 0 }).sum();
    t.eq("nothing taken: the server holds one window (256 KiB), the rest waits", (held, c.pending(id)), (256 * 1024, 3_000_000 - 256 * 1024));
}

fn fr(ty: u8, flags: u8, id: u32, p: &[u8]) -> Vec<u8> {
    let n = p.len() as u32;
    let mut v = alloc::vec![(n >> 16) as u8, (n >> 8) as u8, n as u8, ty, flags];
    v.extend_from_slice(&id.to_be_bytes());
    v.extend_from_slice(p);
    v
}

/// a server after a client's preface and empty SETTINGS (frames made by hand)
fn raw_server(cfg: Config) -> Conn {
    let mut s = Conn::server(cfg);
    let mut hello = h2::PREFACE.to_vec();
    hello.extend(fr(h2::SETTINGS, 0, 0, &[]));
    s.push(&hello);
    let _ = s.take_out();
    s
}

fn block(e: &mut Encoder, f: &[Field]) -> Vec<u8> {
    let mut b = Vec::new();
    e.encode(f, &mut b);
    b
}

/// the frames of type ty in out
fn count(out: &[u8], ty: u8) -> u32 {
    let (mut n, mut at) = (0, 0);
    while at + 9 <= out.len() {
        n += (out[at + 3] == ty) as u32;
        at += 9 + ((out[at] as usize) << 16 | (out[at + 1] as usize) << 8 | out[at + 2] as usize);
    }
    n
}

/// the code of the GOAWAY a server sent, or of the RST_STREAMs
fn codes(out: &[u8], ty: u8) -> Vec<u32> {
    let mut v = Vec::new();
    let mut at = 0;
    while at + 9 <= out.len() {
        let len = (out[at] as usize) << 16 | (out[at + 1] as usize) << 8 | out[at + 2] as usize;
        if out[at + 3] == ty && at + 9 + len <= out.len() {
            let p = &out[at + 9..at + 9 + len];
            let off = if ty == h2::GOAWAY { 4 } else { 0 };
            v.push(u32::from_be_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]));
        }
        at += 9 + len;
    }
    v
}

/// the last stream id of each GOAWAY a side sent
fn goaway_lasts(out: &[u8]) -> Vec<u32> {
    let mut v = Vec::new();
    let mut at = 0;
    while at + 9 <= out.len() {
        let len = (out[at] as usize) << 16 | (out[at + 1] as usize) << 8 | out[at + 2] as usize;
        if out[at + 3] == h2::GOAWAY && at + 9 + len <= out.len() && len >= 8 {
            let p = &out[at + 9..];
            v.push(u32::from_be_bytes([p[0], p[1], p[2], p[3]]) & 0x7fff_ffff);
        }
        at += 9 + len;
    }
    v
}

/// the frame types in a side's output, in order
fn frame_types(out: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    let mut at = 0;
    while at + 9 <= out.len() {
        let len = (out[at] as usize) << 16 | (out[at + 1] as usize) << 8 | out[at + 2] as usize;
        v.push(out[at + 3]);
        at += 9 + len;
    }
    v
}

fn h2_refusals(t: &mut T) {
    // a GOAWAY (NO_ERROR) after stream 1, stream 3 coming after it (not taken), then a
    // connection error: its GOAWAY keeps the first one's last stream, 1
    let mut s = raw_server(Config::default());
    let mut e = Encoder::new();
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &block(&mut e, &req("GET", "/"))));
    s.goaway(h2::NO_ERROR);
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 3, &block(&mut e, &req("GET", "/late"))));
    s.push(&fr(h2::WINDOW_UPDATE, 0, 0, &[0, 0, 0, 0]));
    let out = s.take_out();
    t.eq("a connection error after a GOAWAY: its last stream stays the first GOAWAY's", goaway_lasts(&out), alloc::vec![1, 1]);
    // after a fatal GOAWAY nothing more goes: an answer to an open stream is refused
    let mut s = raw_server(Config::default());
    let mut e = Encoder::new();
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &block(&mut e, &req("GET", "/"))));
    let _ = s.take_out();
    s.goaway(h2::INTERNAL_ERROR);
    let answered = s.respond(1, &fields(&[(":status", "200")]), true);
    s.send(1, b"late");
    let types = frame_types(&s.take_out());
    t.eq("after a fatal GOAWAY: no answer, nothing after it", (answered, types), (false, alloc::vec![h2::GOAWAY]));
    // a stream past our GOAWAY: its DATA and trailers go without a word (no RST_STREAM, the
    // connection lives for the streams below)
    let mut s = raw_server(Config::default());
    let mut e = Encoder::new();
    s.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &block(&mut e, &req("POST", "/"))));
    s.goaway(h2::NO_ERROR);
    let _ = s.take_out();
    s.push(&fr(h2::HEADERS, h2::END_HEADERS, 3, &block(&mut e, &req("POST", "/late"))));
    s.push(&fr(h2::DATA, 0, 3, b"body"));
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 3, &block(&mut e, &fields(&[("x-trailer", "1")]))));
    let types = frame_types(&s.take_out());
    t.check(&format!("a stream past our GOAWAY: its DATA and trailers dropped, the connection alive ({types:?})"), !s.dead() && !types.contains(&h2::RST_STREAM) && !types.contains(&h2::GOAWAY));
    // a client that reset 200 streams (the server allows 1000 at once): the server's head for
    // the first, under way, is dropped -- not a connection error
    let mut c = Conn::client(Config::default());
    let _ = c.take_out();
    c.push(&fr(h2::SETTINGS, 0, 0, &[0, 3, 0, 0, 0x03, 0xe8]));
    let ids: Vec<u32> = (0..200).filter_map(|i| c.request(&req("GET", &format!("/{}", i)), true)).collect();
    for &id in &ids {
        c.reset(id, h2::CANCEL);
    }
    let _ = c.take_out();
    c.push(&fr(h2::HEADERS, h2::END_HEADERS, ids.first().copied().unwrap_or(1), &block(&mut Encoder::new(), &fields(&[(":status", "200")]))));
    t.check("200 streams reset: a head under way for the first is dropped, no connection error", ids.len() == 200 && !c.dead() && !frame_types(&c.take_out()).contains(&h2::GOAWAY));
    // a stream whose sending side ended at a window of 2^31 - 1: SETTINGS that raise the
    // initial window are no error for it
    let mut c = Conn::client(Config::default());
    let _ = c.take_out();
    c.push(&fr(h2::SETTINGS, 0, 0, &[]));
    // (the window full while the stream still sends, then its end; one that goes on sending is the
    // error)
    let full = |c: &mut Conn, end: bool| {
        let id = c.request(&req("POST", "/"), false).unwrap_or(1);
        c.push(&fr(h2::WINDOW_UPDATE, 0, id, &(0x7fff_ffffu32 - 65_535).to_be_bytes()));
        if end {
            c.end(id);
        }
        let alive = !c.dead() && c.is_open(id);
        c.push(&fr(h2::SETTINGS, 0, 0, &[0, 4, 0, 1, 0, 0]));
        (alive, c.dead())
    };
    let done = full(&mut c, true);
    let mut c = Conn::client(Config::default());
    let _ = c.take_out();
    c.push(&fr(h2::SETTINGS, 0, 0, &[]));
    t.eq("SETTINGS_INITIAL_WINDOW_SIZE past a full window: no FLOW_CONTROL_ERROR for a stream done sending, one for a stream that is not (alive before, dead after)", (done, full(&mut c, false)), ((true, false), (true, true)));
    // an error after a GOAWAY of NO_ERROR: a second GOAWAY, fatal, with the same last stream
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &block(&mut Encoder::new(), &req("GET", "/"))));
    s.goaway(h2::NO_ERROR);
    s.goaway(h2::INTERNAL_ERROR);
    s.goaway(h2::NO_ERROR);
    let out = s.take_out();
    t.eq("GOAWAY NO_ERROR, then INTERNAL_ERROR: both go (the second fatal, last stream kept), a third not", (codes(&out, h2::GOAWAY), goaway_lasts(&out), s.dead()), (alloc::vec![h2::NO_ERROR, h2::INTERNAL_ERROR], alloc::vec![1, 1], true));
    // PRIORITY of 4 bytes: a stream error on an open stream; an idle one takes no RST_STREAM, the
    // connection's error then
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &block(&mut Encoder::new(), &req("POST", "/"))));
    let _ = s.take_out();
    s.push(&fr(h2::PRIORITY, 0, 1, &[0, 0, 0, 0]));
    let out = s.take_out();
    let open = (codes(&out, h2::RST_STREAM), codes(&out, h2::GOAWAY), s.dead());
    s.push(&fr(h2::PRIORITY, 0, 9, &[0, 0, 0, 0]));
    let out = s.take_out();
    t.eq("PRIORITY of 4 bytes: RST_STREAM FRAME_SIZE_ERROR on the open stream, GOAWAY FRAME_SIZE_ERROR for an idle one (no RST_STREAM)", [open, (codes(&out, h2::RST_STREAM), codes(&out, h2::GOAWAY), s.dead())], [(alloc::vec![h2::FRAME_SIZE_ERROR], Vec::new(), false), (Vec::new(), alloc::vec![h2::FRAME_SIZE_ERROR], true)]);
    // a head the client would find malformed is refused before anything of it goes, and another may
    // still go: a status past 599, a field of the connection, a 204 with content-length, a 103 with it
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &block(&mut Encoder::new(), &req("GET", "/"))));
    let _ = s.take_out();
    let refused = [s.respond(1, &fields(&[(":status", "600")]), true), s.respond(1, &fields(&[(":status", "200"), ("connection", "close")]), true), s.respond(1, &fields(&[(":status", "204"), ("content-length", "0")]), true), s.informational(1, &fields(&[(":status", "103"), ("content-length", "0")]))];
    let quiet = s.take_out().is_empty();
    let went = [s.informational(1, &fields(&[(":status", "103"), ("link", "</a>")])), s.respond(1, &fields(&[(":status", "200")]), true)];
    // its content-length too: digits alone, one value, and 0 where nothing follows -- except to HEAD and with
    // a 304 (a GET's length)
    let length = |method: &str, status: &str, l: &[&str], end: bool| {
        let mut s = raw_server(Config::default());
        s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &block(&mut Encoder::new(), &req(method, "/"))));
        let mut f = fields(&[(":status", status)]);
        f.extend(l.iter().map(|v| Field::new(b"content-length", v.as_bytes())));
        s.respond(1, &f, end)
    };
    t.eq("a content-length that is none is refused (+5, two that differ, empty, 5 where nothing follows)", [length("GET", "200", &["+5"], false), length("GET", "200", &["5", "6"], false), length("GET", "200", &[""], false), length("GET", "200", &["5"], true)], [false; 4]);
    t.eq("... one that holds goes (5 before content, twice the same, 0 and the end, a HEAD's, a 304's)", [length("GET", "200", &["5"], false), length("GET", "200", &["5", "5"], false), length("GET", "200", &["0"], true), length("HEAD", "200", &["5"], true), length("GET", "304", &["5"], true)], [true; 5]);
    t.eq("a malformed answer head is refused and nothing goes, then a 103 and a 200 do", (refused, quiet, went, count(&s.take_out(), h2::HEADERS)), ([false; 4], true, [true; 2], 2));
    // PRIORITY on itself: a stream error on an open stream; an idle one takes no RST_STREAM, the
    // connection's error then
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &block(&mut Encoder::new(), &req("POST", "/"))));
    let _ = s.take_out();
    s.push(&fr(h2::PRIORITY, 0, 1, &[0, 0, 0, 1, 16]));
    let open = codes(&s.take_out(), h2::RST_STREAM);
    s.push(&fr(h2::PRIORITY, 0, 9, &[0, 0, 0, 9, 16]));
    let out = s.take_out();
    t.eq("PRIORITY on itself: RST_STREAM PROTOCOL_ERROR on the open stream, GOAWAY PROTOCOL_ERROR for an idle one (no RST_STREAM)", (open, codes(&out, h2::RST_STREAM), codes(&out, h2::GOAWAY)), (alloc::vec![h2::PROTOCOL_ERROR], Vec::new(), alloc::vec![h2::PROTOCOL_ERROR]));
    // a WINDOW_UPDATE for a stream done sending (half-closed local) that would take its unused
    // window past 2^31 - 1: taken without heed, no reset while the request still comes
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &block(&mut Encoder::new(), &req("POST", "/"))));
    let _ = s.respond(1, &fields(&[(":status", "200")]), true);
    let _ = s.take_out();
    let _ = s.take_events();
    s.push(&fr(h2::WINDOW_UPDATE, 0, 1, &0x7fff_ffffu32.to_be_bytes()));
    let out = s.take_out();
    t.eq("a WINDOW_UPDATE past 2^31 - 1 for a stream done sending: no RST_STREAM", (codes(&out, h2::RST_STREAM), s.dead()), (Vec::new(), false));
    // ... and the stream lives on: the request body's end comes through
    s.push(&fr(h2::DATA, h2::END_STREAM, 1, b"rest"));
    let ev = s.take_events();
    t.check(&format!("... the request's last DATA after it reaches the server whole ({} events)", ev.len()), ev.iter().any(|e| matches!(e, Event::Data { stream: 1, data, end: true } if data.as_slice() == b"rest")));
    // after a fatal GOAWAY nothing more is kept to send
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &block(&mut Encoder::new(), &req("POST", "/"))));
    let _ = s.respond(1, &fields(&[(":status", "200")]), false);
    let _ = s.take_out();
    s.goaway(h2::INTERNAL_ERROR);
    let _ = s.take_out();
    let before = s.footprint();
    s.send(1, &[0u8; 100_000]);
    t.check(&format!("after a fatal GOAWAY: data to send is not kept ({} bytes held, {before} before)", s.footprint()), s.dead() && s.footprint() <= before);
    let mut s = Conn::server(Config::default());
    s.push(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n");
    t.eq("HTTP/1.1 instead of the preface: PROTOCOL_ERROR", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::PROTOCOL_ERROR]);
    let mut s = Conn::server(Config::default());
    let mut x = h2::PREFACE.to_vec();
    x.extend(fr(h2::PING, 0, 0, &[0; 8]));
    s.push(&x);
    t.eq("a first frame other than SETTINGS: PROTOCOL_ERROR", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::PROTOCOL_ERROR]);
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::DATA, 0, 1, &alloc::vec![0; 16_385]));
    t.eq("a frame past 16384: FRAME_SIZE_ERROR", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::FRAME_SIZE_ERROR]);
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::DATA, 0, 1, b"x"));
    t.eq("DATA on an idle stream: PROTOCOL_ERROR", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::PROTOCOL_ERROR]);
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::WINDOW_UPDATE, 0, 0, &0x7fff_ffffu32.to_be_bytes()));
    t.eq("the connection's window past 2^31 - 1: FLOW_CONTROL_ERROR", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::FLOW_CONTROL_ERROR]);
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::PUSH_PROMISE, h2::END_HEADERS, 1, &[0, 0, 0, 2]));
    t.eq("PUSH_PROMISE from a client: PROTOCOL_ERROR", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::PROTOCOL_ERROR]);
    let mut e = Encoder::new();
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 2, &block(&mut e, &req("GET", "/"))));
    t.eq("a client's stream with an even id: PROTOCOL_ERROR", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::PROTOCOL_ERROR]);
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &[0x80]));
    t.eq("a header block that does not decode: COMPRESSION_ERROR", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::COMPRESSION_ERROR]);
    // malformed requests: the stream is reset, the connection lives
    let mut e = Encoder::new();
    let mut s = raw_server(Config::default());
    let mut bad = req("GET", "/");
    bad.push(Field::new(b"Upper", b"x"));
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &block(&mut e, &bad)));
    let mut bad2 = req("GET", "/");
    bad2.push(Field::new(b"connection", b"keep-alive"));
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 3, &block(&mut e, &bad2)));
    let mut bad3 = req("POST", "/");
    bad3.push(Field::new(b"content-length", b"3"));
    s.push(&fr(h2::HEADERS, h2::END_HEADERS, 5, &block(&mut e, &bad3)));
    s.push(&fr(h2::DATA, h2::END_STREAM, 5, b"12345"));
    let out = s.take_out();
    t.eq("an uppercase name, a connection field, content-length against the data: three resets", codes(&out, h2::RST_STREAM), alloc::vec![h2::PROTOCOL_ERROR; 3]);
    t.check("... and the connection lives", !s.dead() && codes(&out, h2::GOAWAY).is_empty());
    // a content-length with a sign (1*DIGIT only); HEADERS whose priority names the stream
    // itself (5.3.1: a stream error, the block still decoded so the table stays in step)
    let mut e = Encoder::new();
    let mut s = raw_server(Config::default());
    let mut signed = req("POST", "/");
    signed.push(Field::new(b"content-length", b"+5"));
    s.push(&fr(h2::HEADERS, h2::END_HEADERS, 1, &block(&mut e, &signed)));
    let mut prio = alloc::vec![0, 0, 0, 3, 16];
    let mut indexed = req("GET", "/x");
    indexed.push(Field::new(b"x-kept", b"in the table"));
    prio.extend(block(&mut e, &indexed));
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM | h2::PRIORITY_FLAG, 3, &prio));
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 5, &block(&mut e, &indexed)));
    let out = s.take_out();
    t.eq("content-length +5, a HEADERS depending on its own stream: two resets", codes(&out, h2::RST_STREAM), alloc::vec![h2::PROTOCOL_ERROR; 2]);
    let ev = s.take_events();
    t.check("... the connection lives, the next request (its block naming the table's entries) taken", !s.dead() && codes(&out, h2::GOAWAY).is_empty() && ev.iter().any(|e| matches!(e, Event::Headers { stream: 5, fields, .. } if fields.iter().any(|f| f.value == b"in the table"))));
    // PING ACKs are as much noise as PINGs: a flood of them ends the connection
    let mut cfg = Config::default();
    cfg.noise_budget = 10;
    let mut s = raw_server(cfg);
    for i in 0..20u64 {
        s.push(&fr(h2::PING, 0x01, 0, &i.to_be_bytes()));
    }
    t.eq("a flood of PING ACKs: ENHANCE_YOUR_CALM", codes(&s.take_out(), h2::GOAWAY), alloc::vec![h2::ENHANCE_YOUR_CALM]);
    // SETTINGS ACKs of nothing asked are noise too; the one for this side's SETTINGS is not (a
    // budget of 2, one taken by the client's SETTINGS: the ACK asked for and one more pass, a
    // second one more does not)
    let mut cfg = Config::default();
    cfg.noise_budget = 2;
    let mut s = raw_server(cfg);
    s.push(&fr(h2::SETTINGS, h2::ACK, 0, &[]));
    s.push(&fr(h2::SETTINGS, h2::ACK, 0, &[]));
    let within = codes(&s.take_out(), h2::GOAWAY).is_empty() && !s.dead();
    s.push(&fr(h2::SETTINGS, h2::ACK, 0, &[]));
    let past = codes(&s.take_out(), h2::GOAWAY);
    t.check(&format!("SETTINGS ACKs of nothing asked count as noise, the one asked for does not (within {within}, then {past:?})"), within && past == alloc::vec![h2::ENHANCE_YOUR_CALM]);
    // past max_concurrent: refused
    let mut cfg = Config::default();
    cfg.max_concurrent = 2;
    let mut s = raw_server(cfg);
    let mut e = Encoder::new();
    for id in [1u32, 3, 5] {
        s.push(&fr(h2::HEADERS, h2::END_HEADERS, id, &block(&mut e, &req("POST", "/"))));
    }
    t.eq("a third stream past 2: REFUSED_STREAM", codes(&s.take_out(), h2::RST_STREAM), alloc::vec![h2::REFUSED_STREAM]);
    // the HPACK bomb: one large field named many times -> 431, the connection lives
    let mut cfg = Config::default();
    cfg.max_header_list = 16 * 1024;
    let mut s = raw_server(cfg);
    let mut e = Encoder::new();
    let mut first = req("GET", "/");
    first.push(Field::new(b"x", &alloc::vec![b'b'; 900]));
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &block(&mut e, &first)));
    let mut bomb = block(&mut e, &req("GET", "/"));
    bomb.extend(alloc::vec![0xbe; 1000]);
    s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 3, &bomb));
    let ev = s.take_events();
    let out = s.take_out();
    let mut d = Decoder::new(DEFAULT_TABLE, 1 << 20);
    let answers: Vec<Vec<Field>> = {
        let mut v = Vec::new();
        let mut at = 0;
        while at + 9 <= out.len() {
            let len = (out[at] as usize) << 16 | (out[at + 1] as usize) << 8 | out[at + 2] as usize;
            if out[at + 3] == h2::HEADERS {
                v.extend(d.decode(&out[at + 9..at + 9 + len]).ok());
            }
            at += 9 + len;
        }
        v
    };
    t.check("the HPACK bomb: answered 431, the first request taken, the connection lives", answers.iter().any(|a| a[0].value == b"431") && ev.iter().any(|e| matches!(e, Event::Headers { stream: 1, .. })) && !s.dead());
}

fn h2_floods(t: &mut T) {
    // Rapid Reset: streams opened and reset at once, more than the budget
    let mut s = raw_server(Config::default());
    let mut e = Encoder::new();
    let mut id = 1u32;
    while !s.dead() && id < 1000 {
        s.push(&fr(h2::HEADERS, h2::END_HEADERS, id, &block(&mut e, &req("GET", "/"))));
        s.push(&fr(h2::RST_STREAM, 0, id, &h2::CANCEL.to_be_bytes()));
        id += 2;
    }
    t.check(&format!("Rapid Reset: ENHANCE_YOUR_CALM after {} streams", id / 2), codes(&s.take_out(), h2::GOAWAY) == alloc::vec![h2::ENHANCE_YOUR_CALM] && (id / 2) < 300);
    // ... a request refused for its list's size (431, whole with its head) between two of them earns
    // nothing back: the budget of 4 resets ends the connection all the same, each 431 sent
    let mut cfg = Config::default();
    cfg.reset_budget = 4;
    cfg.max_header_list = 1024;
    let mut s = raw_server(cfg);
    let mut e = Encoder::new();
    let (mut id, mut refused, mut heads) = (1u32, 0, 0);
    while !s.dead() && id < 200 {
        s.push(&fr(h2::HEADERS, h2::END_HEADERS, id, &block(&mut e, &req("GET", "/"))));
        s.push(&fr(h2::RST_STREAM, 0, id, &h2::CANCEL.to_be_bytes()));
        if s.dead() {
            break;
        }
        // (30 of the static table's accept-encoding: 1800 bytes of list in 30)
        let mut large = block(&mut e, &req("GET", "/"));
        large.extend([0x90; 30]);
        s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, id + 2, &large));
        refused += 1;
        heads += count(&s.take_out(), h2::HEADERS);
        id += 4;
    }
    t.check(&format!("Rapid Reset with a request answered 431 after each: those earn no reset back ({refused} refused, {heads} answers)"), codes(&s.take_out(), h2::GOAWAY) == alloc::vec![h2::ENHANCE_YOUR_CALM] && (1..=5).contains(&refused) && heads == refused);
    // withdrawn on a stream still open resets it first: what the core held of it takes none of the window its
    // frames give back, which another stream uses
    let mut c = Conn::client(Config::default());
    // (a server's SETTINGS_INITIAL_WINDOW_SIZE of 1 MiB, its connection's window as it begins)
    c.push(&fr(h2::SETTINGS, 0, 0, &[0, 4, 0, 16, 0, 0]));
    let (a, b) = (c.request(&req("POST", "/a"), false).unwrap_or(0), c.request(&req("POST", "/b"), false).unwrap_or(0));
    let _ = c.take_out();
    c.send(a, &alloc::vec![1; 200_000]);
    c.send(b, &alloc::vec![2; 1000]);
    let sizes = |out: &[u8], id: u32| {
        let (mut n, mut at) = (0, 0);
        while at + 9 <= out.len() {
            let len = (out[at] as usize) << 16 | (out[at + 1] as usize) << 8 | out[at + 2] as usize;
            n += if out[at + 3] == h2::DATA && out[at + 5..at + 9] == id.to_be_bytes() { len } else { 0 };
            at += 9 + len;
        }
        n
    };
    let first = c.take_out();
    c.withdrawn(a, sizes(&first, a), true);
    let then = c.take_out();
    t.eq("Conn::withdrawn of an open stream: its frames and what it held gone, one reset, the window another's (DATA of the two before, after, resets)", ([sizes(&first, a), sizes(&first, b)], [sizes(&then, a), sizes(&then, b)], codes(&then, h2::RST_STREAM)), ([65_535, 0], [0, 1000], alloc::vec![h2::CANCEL]));
    // ... while streams that end normally keep the budget full
    let mut s = raw_server(Config::default());
    let mut e = Encoder::new();
    let mut id = 1u32;
    let mut answered = 0;
    for i in 0..600 {
        s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, id, &block(&mut e, &req("GET", "/"))));
        let taken = s.take_events().iter().any(|e| matches!(e, Event::Headers { stream, .. } if *stream == id));
        if i % 2 == 0 {
            answered += (taken && s.respond(id, &fields(&[(":status", "200")]), true)) as u32;
        } else {
            s.push(&fr(h2::RST_STREAM, 0, id, &h2::CANCEL.to_be_bytes()));
        }
        id += 2;
    }
    t.check(&format!("half of 600 streams cancelled, half taken and answered ({answered}): the connection lives"), answered == 300 && !s.dead());
    // the budget of frames without work used up by the empty CONTINUATION that ends a block: the
    // connection is over, no request comes of the block; with room for it the same block is read
    let ended = |budget: u32| {
        let mut cfg = Config::default();
        cfg.noise_budget = budget;
        let mut s = raw_server(cfg);
        let mut e = Encoder::new();
        s.push(&fr(h2::HEADERS, h2::END_STREAM, 1, &block(&mut e, &req("GET", "/"))));
        s.push(&fr(h2::CONTINUATION, h2::END_HEADERS, 1, &[]));
        let ev = s.take_events();
        (s.dead(), ev.iter().any(|e| matches!(e, Event::Failed { .. })), ev.iter().any(|e| matches!(e, Event::Headers { .. })))
    };
    t.eq("an empty CONTINUATION past the budget of noise: no request of its block; within it, one (over, failed, request)", [ended(1), ended(2)], [(true, true, false), (false, false, true)]);
    // MadeYouReset: the server resets streams for the peer's faults (WINDOW_UPDATE of 0)
    let mut s = raw_server(Config::default());
    let mut e = Encoder::new();
    let mut id = 1u32;
    while !s.dead() && id < 1000 {
        s.push(&fr(h2::HEADERS, h2::END_HEADERS, id, &block(&mut e, &req("POST", "/"))));
        s.push(&fr(h2::WINDOW_UPDATE, 0, id, &0u32.to_be_bytes()));
        id += 2;
    }
    t.check(&format!("MadeYouReset: ENHANCE_YOUR_CALM after {} streams", id / 2), codes(&s.take_out(), h2::GOAWAY).last() == Some(&h2::ENHANCE_YOUR_CALM) && (id / 2) < 300);
    // CONTINUATION flood: a header block that never ends
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, 0, 1, &[0x82]));
    let mut n = 0;
    while !s.dead() && n < 10_000 {
        s.push(&fr(h2::CONTINUATION, 0, 1, &[]));
        n += 1;
    }
    t.check(&format!("CONTINUATION flood: ENHANCE_YOUR_CALM after {} frames", n), codes(&s.take_out(), h2::GOAWAY) == alloc::vec![h2::ENHANCE_YOUR_CALM] && n < 100);
    let mut s = raw_server(Config::default());
    s.push(&fr(h2::HEADERS, 0, 1, &[0x82]));
    let mut n = 0;
    while !s.dead() && n < 100 {
        s.push(&fr(h2::CONTINUATION, 0, 1, &alloc::vec![0x82; 8000]));
        n += 1;
    }
    t.check(&format!("a header block past max_header_list: ENHANCE_YOUR_CALM after {} frames", n), s.dead() && n <= 9);
    // PING flood
    let mut s = raw_server(Config::default());
    let mut n = 0;
    while !s.dead() && n < 10_000 {
        s.push(&fr(h2::PING, 0, 0, &[1; 8]));
        n += 1;
    }
    t.check(&format!("PING flood: ENHANCE_YOUR_CALM after {} frames", n), codes(&s.take_out(), h2::GOAWAY) == alloc::vec![h2::ENHANCE_YOUR_CALM] && n <= 1001);
}

fn h2_fields(t: &mut T) {
    let ok = req("GET", "/");
    t.eq("a plain request", h2::check_fields(&ok, Kind::Request), None);
    let f = |l: &[(&str, &str)], k| h2::check_fields(&fields(l), k).is_some();
    t.check("a pseudo-header after a field", f(&[(":method", "GET"), ("accept", "*/*"), (":scheme", "https"), (":authority", "a"), (":path", "/")], Kind::Request));
    t.check("no :path", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a")], Kind::Request));
    t.check("a :path neither / nor * for OPTIONS", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "x")], Kind::Request));
    t.eq("OPTIONS *", h2::check_fields(&fields(&[(":method", "OPTIONS"), (":scheme", "https"), (":authority", "a"), (":path", "*")]), Kind::Request), None);
    t.eq("CONNECT with :authority only", h2::check_fields(&fields(&[(":method", "CONNECT"), (":authority", "a:443")]), Kind::Request), None);
    let target = |a: &str| f(&[(":method", "CONNECT"), (":authority", a)], Kind::Request);
    let bad = ["a", "a:", ":443", "a:0", "a:65536", "a:99999999999", "a:4 43", "a:+443", "u@a:443", "::1:443", "[]:443", "[::1]", "a/b:443"];
    let good = ["example.com:443", "[::1]:443", "192.0.2.1:65535", "a_b:1"];
    t.check(&format!("CONNECT's target is a host and a port (refused {:?}, taken {:?})", bad.iter().filter(|a| !target(a)).collect::<Vec<_>>(), good.iter().filter(|a| target(a)).collect::<Vec<_>>()), bad.iter().all(|a| target(a)) && !good.iter().any(|a| target(a)));
    t.check("CONNECT with :path", f(&[(":method", "CONNECT"), (":authority", "a:443"), (":path", "/")], Kind::Request));
    t.check("host against :authority", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/"), ("host", "b")], Kind::Request));
    t.check("te: gzip", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/"), ("te", "gzip")], Kind::Request));
    t.eq("te: trailers", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/"), ("te", "trailers")]), Kind::Request), None);
    t.check("a value with LF", f(&[(":status", "200"), ("x", "a\nb")], Kind::Response));
    t.check("a value with a space at its end", f(&[(":status", "200"), ("x", "a ")], Kind::Response));
    t.check(":status of two digits", f(&[(":status", "20")], Kind::Response));
    t.check(":method in a response", f(&[(":status", "200"), (":method", "GET")], Kind::Response));
    t.check("a pseudo-header in trailers", f(&[(":status", "200")], Kind::Trailers));
    t.check("a pseudo-header twice", f(&[(":method", "GET"), (":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/")], Kind::Request));
    t.check("a field name with a parenthesis (not a token)", f(&[(":status", "200"), ("x(y)", "1")], Kind::Response));
    t.eq("te: Trailers (the token in any case)", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/"), ("te", "Trailers")]), Kind::Request), None);
    t.check("te: trailers in an answer", f(&[(":status", "200"), ("te", "trailers")], Kind::Response));
    t.check(":status 600", f(&[(":status", "600")], Kind::Response));
    t.check(":status 099", f(&[(":status", "099")], Kind::Response));
    t.check("https without :authority or host", f(&[(":method", "GET"), (":scheme", "https"), (":path", "/")], Kind::Request));
    t.check("an empty :authority", f(&[(":method", "GET"), (":scheme", "https"), (":authority", ""), (":path", "/")], Kind::Request));
    t.check("a :path with a space", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/a b")], Kind::Request));
    let mut bad = fields(&[(":method", "GET"), (":scheme", "https"), (":authority", "a")]);
    bad.push(Field::new(b":path", b"/\xff"));
    t.check("a :path with a byte past ASCII", h2::check_fields(&bad, Kind::Request).is_some());
    t.eq("a percent-encoded :path", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/a%20b?x=%C3%A4")]), Kind::Request), None);
    t.eq("a :path of every character a path and query may have", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/a-._~!$&'()*+,;=:@/b?q=1&r=/x?")]), Kind::Request), None);
    for (path, what) in [("/%ZZ", "a % before no hex digits"), ("/a%2", "a % cut short"), ("/a%", "a % at the end"), ("/a#b", "a fragment"), ("/a|b", "a | (not encoded)"), ("/a{b}", "braces"), ("/a\"b", "a quote"), ("/a[1]", "brackets"), ("/a\\b", "a backslash")] {
        t.check(&format!("an https :path with {what} ({path})"), f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", path)], Kind::Request));
    }
    t.eq("https with host alone", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("host", "a")]), Kind::Request), None);
    t.check("a :method that is not a token (G ET)", f(&[(":method", "G ET"), (":scheme", "https"), (":authority", "a"), (":path", "/")], Kind::Request));
    t.eq("an extension method, its case kept (PROPFIND)", h2::check_fields(&fields(&[(":method", "PROPFIND"), (":scheme", "https"), (":authority", "a"), (":path", "/")]), Kind::Request), None);
    t.check("a 103 with content-length", f(&[(":status", "103"), ("content-length", "0")], Kind::Response));
    t.check("a 204 with content-length", f(&[(":status", "204"), ("content-length", "0")], Kind::Response));
    t.eq("a 304 with content-length (allowed)", h2::check_fields(&fields(&[(":status", "304"), ("content-length", "10")]), Kind::Response), None);
    t.check("an https :authority with userinfo", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "user@example.test"), (":path", "/")], Kind::Request));
    // http and https name a host, in :authority as in host alone; another scheme's authority is its own
    let named = |scheme: &str, by: &str, a: &str| {
        let mut l = alloc::vec![(":method", "GET"), (":scheme", scheme), (":path", "/")];
        l.insert(if by == "host" { 3 } else { 2 }, (by, a));
        h2::check_fields(&fields(&l), Kind::Request)
    };
    let mut wrong = Vec::new();
    for by in [":authority", "host"] {
        for scheme in ["http", "https"] {
            wrong.extend([":443", ":", "[]", "[]:443", "user@", "user@:443", "user@a"].iter().filter(|a| named(scheme, by, a).is_none()).map(|a| format!("{scheme} {by} {a:?} taken")));
            wrong.extend(["a", "a:443", "a:", "192.0.2.1:80", "[::1]", "[2001:db8::1]:443"].iter().filter(|a| named(scheme, by, a).is_some()).map(|a| format!("{scheme} {by} {a:?} refused")));
        }
    }
    t.check(&format!("an http or https request names a host: none but a port, empty brackets and userinfo refused, names and bracketed addresses taken ({wrong:?})"), wrong.is_empty());
    t.eq("another scheme's :authority without a host (its own rules)", named("x", ":authority", ":443"), None);
    t.check("an empty :scheme", f(&[(":method", "GET"), (":scheme", ""), (":authority", "a"), (":path", "/")], Kind::Request));
    t.check("a :scheme that is not one (1x)", f(&[(":method", "GET"), (":scheme", "1x"), (":authority", "a"), (":path", "/")], Kind::Request));
    t.check("HTTPS in capitals gets the web rules (a fragment refused)", f(&[(":method", "GET"), (":scheme", "HTTPS"), (":authority", "a"), (":path", "/a#b")], Kind::Request));
    t.check("HTTPS in capitals gets the web rules (a | in :path refused)", f(&[(":method", "GET"), (":scheme", "HTTPS"), (":authority", "a"), (":path", "/a|b")], Kind::Request));
    t.eq("Http in mixed case: a percent-encoded path taken as it is", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "Http"), (":authority", "a"), (":path", "/a%7Cb")]), Kind::Request), None);
    // a wait's quiet (10 ms) as things come for its stream while another thread reads: a 103 at
    // 8 ms moves it on to 18, so the head at 15 is in time; a head at 15 with nothing before it,
    // or one at 19 after the 103, came after a quiet of 10 ms (a timeout)
    let steps = |events: &[u64]| {
        let (mut q, mut lapsed) = (Some(10_000u64), false);
        for &e in events {
            let (nq, l) = netio::h2::quiet_step(q, e * 1000, 10_000);
            q = nq;
            lapsed |= l;
        }
        lapsed
    };
    t.check("netio h2: a wait's quiet moves on with each thing that comes (103 at 8 ms, head at 15: in time; head at 15 alone, or at 19 after the 103: lapsed)", !steps(&[8, 15]) && steps(&[15]) && steps(&[8, 19]));
    t.eq("another scheme of the right syntax (coap+tcp)", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "coap+tcp"), (":path", "/x")]), Kind::Request), None);
    // the fields Connection names go with it when HTTP/1.1's headers become HTTP/2's
    let mut hop = netio::http::Headers::new();
    hop.add("Connection", "X-Hop, keep-alive");
    hop.add("X-Hop", "local");
    hop.add("X-Kept", "1");
    let fl2 = netio::h2::request_fields("GET", "https", "a", "/", &hop);
    let mut plain = netio::http::Headers::new();
    plain.add("X-Hop", "local");
    let fl3 = netio::h2::request_fields("GET", "https", "a", "/", &plain);
    t.check("the fields Connection names are left out (x-hop), others kept; without Connection x-hop stays", !fl2.iter().any(|x| x.name == b"x-hop") && fl2.iter().any(|x| x.name == b"x-kept") && fl3.iter().any(|x| x.name == b"x-hop"));
    t.eq("host and :authority the same once normalized (the host's case, https's port 443 written)", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "https"), (":authority", "Example.com"), (":path", "/"), ("host", "example.com:443")]), Kind::Request), None);
    t.check("host and :authority of other hosts", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a.example"), (":path", "/"), ("host", "b.example")], Kind::Request));
    t.check("host and :authority of other ports", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a.example:8443"), (":path", "/"), ("host", "a.example")], Kind::Request));
    let connect = netio::h2::request_fields("CONNECT", "https", "proxy.example", "target.example:443", &netio::http::Headers::new());
    t.eq("netio's CONNECT: :method and :authority alone (the target's authority)", show(&connect), String::from(":method: CONNECT, :authority: target.example:443"));
    t.check("te: trailers in trailers", f(&[("te", "trailers")], Kind::Trailers));
    let mut te = netio::http::Headers::new();
    te.add("TE", "Trailers");
    let fl = netio::h2::request_fields("GET", "https", "a", "/", &te);
    t.check("TE: Trailers goes as the token trailers", fl.iter().any(|x| x.name == b"te" && x.value == b"trailers"));
    // Cookie split into several fields (8.2.3): one field again, where the first stood
    let h = netio::h2::headers_of(&fields(&[(":method", "GET"), ("cookie", "a=1"), ("accept", "*/*"), ("cookie", "sid=xyz"), ("set-cookie", "s=1"), ("set-cookie", "t=2")]));
    let list = h.map(|h| h.0.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join(" | "));
    t.eq("cookie fields joined with \"; \", set-cookie fields kept apart", list.as_deref(), Some("cookie=a=1; sid=xyz | accept=*/* | set-cookie=s=1 | set-cookie=t=2"));
}

fn hpack_basics(t: &mut T) {
    let mut out = Vec::new();
    hpack::huffman_encode(b"www.example.com", &mut out);
    t.eq("Huffman: www.example.com (C.4.1)", out, hex("f1e3c2e5f23a6ba0ab90f4ff"));
    t.eq("Huffman: its length", hpack::huffman_len(b"www.example.com"), 12);
    let all: Vec<u8> = (0..=255u8).chain((0..=255u8).rev()).collect();
    let mut enc = Vec::new();
    hpack::huffman_encode(&all, &mut enc);
    t.eq("Huffman: every byte there and back", hpack::huffman_decode(&enc), Some(all));
    t.eq("Huffman: 8 bits of padding refused", hpack::huffman_decode(&hex("f1e3c2e5f23a6ba0ab90f4ffff")), None);
    t.eq("Huffman: padding of zeros refused", hpack::huffman_decode(&hex("f1e3c2e5f23a6ba0ab90f4fe")), None);
    t.eq("Huffman: EOS refused", hpack::huffman_decode(&hex("ffffffff")), None);
    t.eq("Huffman: nothing", hpack::huffman_decode(&[]), Some(Vec::new()));
    t.eq("the static table: 61 entries, :authority first, www-authenticate last", (hpack::STATIC.len(), hpack::STATIC[0].0, hpack::STATIC[60].0), (61, ":authority", "www-authenticate"));
}

fn hpack_rfc(t: &mut T) {
    let reqs = [
        &[(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "www.example.com")][..],
        &[(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "www.example.com"), ("cache-control", "no-cache")][..],
        &[(":method", "GET"), (":scheme", "https"), (":path", "/index.html"), (":authority", "www.example.com"), ("custom-key", "custom-value")][..],
    ];
    for (name, blocks) in [
        ("C.3 (no Huffman)", ["828684410f7777772e6578616d706c652e636f6d", "828684be58086e6f2d6361636865", "828785bf400a637573746f6d2d6b65790c637573746f6d2d76616c7565"]),
        ("C.4 (Huffman)", ["828684418cf1e3c2e5f23a6ba0ab90f4ff", "828684be5886a8eb10649cbf", "828785bf408825a849e95ba97d7f8925a849e95bb8e8b4bf"]),
    ] {
        let mut d = Decoder::new(DEFAULT_TABLE, 64 * 1024);
        for (i, b) in blocks.iter().enumerate() {
            let got = d.decode(&hex(b));
            t.eq(&format!("{}: request {}", name, i + 1), got.map(|f| show(&f)), Ok(show(&fields(reqs[i]))));
        }
    }
    let date1 = ("date", "Mon, 21 Oct 2013 20:13:21 GMT");
    let loc = ("location", "https://www.example.com");
    let resps = [
        alloc::vec![(":status", "302"), ("cache-control", "private"), date1, loc],
        alloc::vec![(":status", "307"), ("cache-control", "private"), date1, loc],
        alloc::vec![(":status", "200"), ("cache-control", "private"), ("date", "Mon, 21 Oct 2013 20:13:22 GMT"), loc, ("content-encoding", "gzip"), ("set-cookie", "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1")],
    ];
    let blocks = [
        "488264025885aec3771a4b6196d07abe941054d444a8200595040b8166e082a62d1bff6e919d29ad171863c78f0b97c8e9ae82ae43d3",
        "4883640effc1c0bf",
        "88c16196d07abe941054d444a8200595040b8166e084a62d1bffc05a839bd9ab77ad94e7821dd7f2e6c7b335dfdfcd5b3960d5af27087f3672c1ab270fb5291f9587316065c003ed4ee5b1063d5007",
    ];
    let mut d = Decoder::new(256, 64 * 1024);
    for (i, b) in blocks.iter().enumerate() {
        t.eq(&format!("C.6 (a table of 256, evictions): response {}", i + 1), d.decode(&hex(b)).map(|f| show(&f)), Ok(show(&fields(&resps[i]))));
    }
}

fn hpack_encoder(t: &mut T) {
    // the RFC's own choices are this encoder's: C.4's requests byte for byte
    let mut e = Encoder::new();
    let want = ["828684418cf1e3c2e5f23a6ba0ab90f4ff", "828684be5886a8eb10649cbf", "828785bf408825a849e95ba97d7f8925a849e95bb8e8b4bf"];
    let reqs = [
        &[(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "www.example.com")][..],
        &[(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "www.example.com"), ("cache-control", "no-cache")][..],
        &[(":method", "GET"), (":scheme", "https"), (":path", "/index.html"), (":authority", "www.example.com"), ("custom-key", "custom-value")][..],
    ];
    for i in 0..3 {
        let mut out = Vec::new();
        e.encode(&fields(reqs[i]), &mut out);
        t.eq(&format!("encoder: C.4 request {} byte for byte", i + 1), out, hex(want[i]));
    }
    // many blocks through one encoder and one decoder: the tables stay the same
    let (mut e, mut d) = (Encoder::new(), Decoder::new(DEFAULT_TABLE, 1 << 20));
    let mut ok = true;
    let mut first_bad = None;
    let mut updates = None;
    for i in 0..200u32 {
        let list = alloc::vec![
            Field::new(b":method", if i % 3 == 0 { b"POST" } else { b"GET" }),
            Field::new(b":path", format!("/item/{}", i % 17).as_bytes()),
            Field::new(b"x-trace", format!("{:08x}", i.wrapping_mul(2654435761)).as_bytes()),
            Field::new(b"accept", b"text/html,application/xhtml+xml"),
            Field::new(b"x-big", &alloc::vec![b'z'; (i as usize * 37) % 900]),
        ];
        let mut out = Vec::new();
        e.encode(&list, &mut out);
        if i == 101 {
            updates = Some(out.iter().take(5).copied().collect::<Vec<u8>>());
        }
        let got = d.decode(&out);
        ok &= got.is_ok();
        if got.as_deref() != Ok(&list[..]) && first_bad.is_none() {
            first_bad = Some((i, got.err()));
        }
        if i == 100 {
            // the peer allows a smaller table, then a larger one before the next block: both
            // updates go out, the smaller first
            e.set_max_table(100);
            e.set_max_table(2000);
            // the decoder is told both as well: the next block must reach 100 first
            d.set_max_table(100);
            d.set_max_table(2000);
        }
    }
    t.check(&format!("encoder and decoder: 200 blocks, the tables the same, size updates on the way ({:?})", first_bad), ok && first_bad.is_none());
    t.eq("... the block after 100 then 2000 begins with both updates, 100 first", updates, Some(alloc::vec![0x3f, 0x45, 0x3f, 0xb1, 0x0f]));
    // a secret: never indexed, not in the table, passed on so
    let (mut e, mut d) = (Encoder::new(), Decoder::new(DEFAULT_TABLE, 1 << 16));
    let mut out = Vec::new();
    e.encode(&[Field::secret(b"authorization", b"Bearer abc"), Field::secret(b"x-key", b"k")], &mut out);
    t.eq("a secret: a literal never indexed (0001)", out.first().map(|b| b & 0xf0), Some(0x10));
    t.eq("... read back as one: both fields, never indexed", d.decode(&out), Ok(alloc::vec![Field::secret(b"authorization", b"Bearer abc"), Field::secret(b"x-key", b"k")]));
    let mut again = Vec::new();
    e.encode(&[Field::secret(b"authorization", b"Bearer abc")], &mut again);
    t.check("... and not taken from the table the next time", again.first().is_some_and(|b| b & 0x80 == 0));
}

fn hpack_refusals(t: &mut T) {
    let dec = |b: &[u8]| Decoder::new(DEFAULT_TABLE, 1 << 16).decode(b);
    t.eq("index 0", dec(&[0x80]).err(), Some(HpackError::Index));
    t.eq("an index past both tables", dec(&[0xbe]).err(), Some(HpackError::Index));
    t.eq("a size update after a field", dec(&[0x82, 0x3f, 0xe1, 0x1f]).err(), Some(HpackError::TableSize));
    t.eq("a size update past the announced size", dec(&[0x3f, 0xe2, 0x1f]).err(), Some(HpackError::TableSize));
    t.eq("an integer too long", dec(&[0xff, 0xff, 0xff, 0xff, 0xff, 0x0f]).err(), Some(HpackError::Integer));
    t.eq("a string cut short", dec(&hex("400a637573746f6d")).err(), Some(HpackError::Truncated));
    t.eq("a Huffman value with EOS", dec(&hex("4001618400ffffff")).err(), Some(HpackError::Huffman));
    // the announced size went down: the next block must begin with an update within it
    let mut d = Decoder::new(DEFAULT_TABLE, 1 << 16);
    d.set_max_table(100);
    t.eq("smaller announced, no update: refused", d.decode(&[0x82]).err(), Some(HpackError::TableSize));
    let mut d = Decoder::new(DEFAULT_TABLE, 1 << 16);
    d.set_max_table(100);
    t.eq("smaller announced, an update within it first: taken", d.decode(&[0x3f, 0x45, 0x82]).map(|f| f.len()), Ok(1));
    // 100 then 2000 announced before the next block: its first update must still reach 100
    let twice = || {
        let mut d = Decoder::new(DEFAULT_TABLE, 1 << 16);
        d.set_max_table(100);
        d.set_max_table(2000);
        d
    };
    t.eq("100 then 2000 announced, a first update of 2000: refused", twice().decode(&[0x3f, 0xb1, 0x0f, 0x82]).err(), Some(HpackError::TableSize));
    let mut d = twice();
    t.eq("... updates of 100 then 2000: taken", d.decode(&[0x3f, 0x45, 0x3f, 0xb1, 0x0f, 0x82]).map(|f| f.len()), Ok(1));
    t.eq("... the table then of 2000", d.table_size(), 2000);
    t.eq("... an update of 100 alone: taken", twice().decode(&[0x3f, 0x45, 0x82]).map(|f| f.len()), Ok(1));
    t.eq("... updates of 2000 then 100: refused (the first must reach 100)", twice().decode(&[0x3f, 0xb1, 0x0f, 0x3f, 0x45, 0x82]).err(), Some(HpackError::TableSize));
    t.eq("... an empty block while the update is owed: refused", twice().decode(&[]).err(), Some(HpackError::TableSize));
    t.eq("an empty block without an update owed: taken", Decoder::new(DEFAULT_TABLE, 1 << 16).decode(&[]).map(|f| f.len()), Ok(0));
    // the HPACK bomb: one entry of 4000 bytes named 1000 times in a block of 1001 bytes
    let mut d = Decoder::new(DEFAULT_TABLE, 16 * 1024);
    let mut block = Vec::new();
    let mut e = Encoder::new();
    e.encode(&[Field::new(b"x", &alloc::vec![b'b'; 900])], &mut block);
    t.eq("a large field taken in the table", d.decode(&block).map(|f| f.len()), Ok(1));
    // 1000 references to it, then a field for the table after the list passed its size: the
    // block refused, the field still taken (the table stays the peer's)
    let mut bomb = alloc::vec![0xbe; 1000];
    bomb.extend_from_slice(&[0x40, 0x04, b'l', b'a', b't', b'e', 0x01, b'v']);
    t.eq("1000 references to it: past the list's size, refused", d.decode(&bomb).err(), Some(HpackError::ListSize));
    t.eq("... the field inserted after the overflow is index 62 now", d.decode(&[0xbe]).map(|f| f.first().map(|x| (x.name.clone(), x.value.clone()))), Ok(Some((b"late".to_vec(), b"v".to_vec()))));
    t.eq("... and the large one behind it 63: the table is still the peer's", d.decode(&[0xbf]).map(|f| f.first().map(|x| x.value.len())), Ok(Some(900)));
}

/// what watch() saw first
#[derive(Debug, PartialEq)]
enum Seen {
    /// the event looked for, after so many ms
    Event(u64),
    /// the server ended the connection
    End(u64),
    Nothing,
}

/// a raw client (netpkt's core) on a TCP connection to the port: its preface and SETTINGS sent
/// (a connection that fails is a failed check, not a skipped one)
fn raw_client(t: &mut T, port: u16, cfg: Config) -> Option<(plat::net::TcpStream, Conn)> {
    use plat::net::{IpAddr, SocketAddr, TcpStream};
    let mut c = Conn::client(cfg);
    let tcp = TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), 3000).ok().filter(|tcp| tcp.write_all(&c.take_out()).is_ok());
    t.check("HTTP/2 tests: a raw connection to the server", tcp.is_some());
    Some((tcp?, c))
}

/// an H2Client over a plain connection to the port (a failure is a failed check)
fn h2_client(t: &mut T, port: u16, timeout_ms: u32) -> Option<Arc<netio::h2::H2Client>> {
    use plat::net::{IpAddr, SocketAddr, TcpStream};
    let h = TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), 3000).ok().and_then(|s| netio::h2::H2Client::new(alloc::boxed::Box::new(s), timeout_ms).ok());
    t.check("HTTP/2 tests: an H2Client to the server", h.is_some());
    h
}

/// what the server sends, read for up to ms; tick(core, ms) every 100 ms (what the core then
/// has goes out)
fn watch(tcp: &plat::net::TcpStream, c: &mut Conn, ms: u64, tick: &mut dyn FnMut(&mut Conn, u64), until: &dyn Fn(&Event) -> bool) -> Seen {
    let t0 = plat::time_us();
    let mut buf = alloc::vec![0u8; 64 * 1024];
    let mut next = 0u64;
    loop {
        let el = (plat::time_us() - t0) / 1000;
        if el >= ms {
            return Seen::Nothing;
        }
        if el >= next {
            tick(c, el);
            next = el + 100;
        }
        let out = c.take_out();
        if !out.is_empty() && tcp.write_all(&out).is_err() {
            return Seen::End(el);
        }
        tcp.set_read_timeout(Some(20));
        match tcp.read(&mut buf) {
            Ok(0) => return Seen::End(el),
            Ok(n) => {
                c.push(&buf[..n]);
                if c.take_events().iter().any(until) {
                    return Seen::Event(el);
                }
            }
            Err(e) if e.kind == plat::net::NetErrorKind::TimedOut => {}
            Err(_) => return Seen::End(el),
        }
    }
}

/// netio's server against slow peers (frames made by netpkt's core, sent as a test wants them):
/// a HEADERS frame a byte at a time, a body under MIN_BODY_RATE, PINGs on an idle connection,
/// another stream's upload while an answer waits for its window (413 past max_body at once), an
/// answer's window kept closed under PINGs (CANCEL after write_ms)
fn h2_clocks(t: &mut T) {
    use netio::server::{Server, ServerConfig};
    use plat::net::{IpAddr, SocketAddr};
    let cfg = ServerConfig { threads: 6, max_body: 64 * 1024, read_ms: 500, write_ms: 1500, idle_ms: 2500, ..ServerConfig::default() };
    let Ok(srv) = Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), cfg, Arc::new(handler)) else {
        return t.check("HTTP/2 clocks: the server", false);
    };
    let port = srv.local_addr().port;
    let never = |_: &Event| false;
    // a HEADERS frame a byte every 100 ms: the frame must be whole within read_ms
    if let Some((tcp, mut c)) = raw_client(t, port, Config::default()) {
        let mut other = Conn::client(Config::default());
        let _ = other.take_out();
        other.request(&req("GET", "/proto"), true);
        let frame = other.take_out();
        let mut at = 0;
        // from 300 ms on, after the SETTINGS both ways (the core's ACK would land inside it)
        let seen = watch(&tcp, &mut c, 4000, &mut |_, ms| {
            if ms >= 300 && at < frame.len() {
                let _ = tcp.write_all(&frame[at..at + 1]);
                at += 1;
            }
        }, &never);
        t.check("a HEADERS frame a byte every 100 ms: the connection ends after read_ms", matches!(seen, Seen::End(ms) if (700..2100).contains(&ms)));
    }
    // quiet past read_ms (within idle_ms), then a request whose frame comes in two pieces: the
    // frame's clock starts at its first bytes
    if let Some((tcp, mut c)) = raw_client(t, port, Config::default()) {
        let mut rest: Vec<u8> = Vec::new();
        let answered = |e: &Event| matches!(e, Event::Headers { stream: 1, .. });
        let seen = watch(&tcp, &mut c, 3000, &mut |c, ms| {
            if ms >= 1000 && rest.is_empty() && c.active() == 0 {
                c.request(&req("GET", "/proto"), true);
                let f = c.take_out();
                let _ = tcp.write_all(&f[..5]);
                rest = f[5..].to_vec();
            } else if ms >= 1100 && !rest.is_empty() {
                let _ = tcp.write_all(&rest);
                rest.clear();
            }
        }, &answered);
        t.check("quiet past read_ms, then a frame in two pieces 100 ms apart: answered", matches!(seen, Seen::Event(ms) if ms >= 1000));
    }
    // a body past max_body (1 MiB, more than a stream's window: the upload still under way): the
    // server answers 413 and resets the stream (NO_ERROR) in one write; the client takes the
    // answer, not the reset
    let mut h2c = netio::client::Client::new();
    h2c.h2c = true;
    let posted = netio::Url::parse(&format!("http://localhost:{}/echo", port)).ok_or(netio::client::HttpError::Bad).and_then(|u| h2c.request("POST", &u, &netio::http::Headers::new(), &alloc::vec![3u8; 1 << 20]));
    t.eq("a body past max_body: 413, though RST_STREAM (NO_ERROR) follows it", posted.map(|r| r.status).map_err(|e| format!("{}", e)), Ok(413));
    // a handler's answer that is none (a 1xx, a status past 599, with and without a body): the client gets
    // a 500 at once, the connection goes on; a caller's Host goes without the blanks around it
    let mut waits = h2c.clone();
    waits.timeout_ms = 2000;
    let ask = |path: &str, h: &netio::http::Headers| netio::Url::parse(&format!("http://localhost:{}{}", port, path)).ok_or(netio::client::HttpError::Bad).and_then(|u| waits.get(&u, h)).map(|r| (r.status, String::from_utf8_lossy(&r.body_bytes()).into_owned())).map_err(|e| format!("{}", e));
    let plain = netio::http::Headers::new();
    t.eq("h2 server: a handler's 103 or 600 as its final answer is a 500 (an empty one, bytes, a stream)", ["/as103", "/as600", "/as600stream"].map(|p| ask(p, &plain)), [(); 3].map(|_| Ok((500, String::new()))));
    let mut blanks = netio::http::Headers::new();
    blanks.set("Host", " \texample.test:81\t ");
    t.eq("h2 client: a Host with blanks around it is the :authority without them", ask("/host", &blanks), Ok((200, String::from("[example.test:81]"))));
    // a request body of a byte every 100 ms (10 bytes a second)
    if let Some((tcp, mut c)) = raw_client(t, port, Config::default()) {
        let id = c.request(&req("POST", "/echo"), false);
        let mut from = None;
        let seen = watch(&tcp, &mut c, 4000, &mut |c, ms| {
            if let Some(id) = id {
                c.send(id, b"x");
                from.get_or_insert(ms);
            }
        }, &never);
        // read_ms is 500: open until then (a little less: the server's clock starts with the head),
        // counted from the body's first byte
        let open = match (&seen, from) {
            (Seen::End(ms), Some(from)) => Some(ms - from),
            _ => None,
        };
        t.check(&format!("a body of 10 bytes a second: the connection ends after read_ms, not before ({open:?} ms after its first byte)"), open.is_some_and(|ms| (400..1800).contains(&ms)));
    }
    // PINGs do not keep an idle connection
    if let Some((tcp, mut c)) = raw_client(t, port, Config::default()) {
        let seen = watch(&tcp, &mut c, 6000, &mut |c, ms| c.ping(ms.to_be_bytes()), &never);
        t.check("PINGs every 100 ms on an idle connection: it ends after idle_ms all the same", matches!(seen, Seen::End(ms) if (2000..4500).contains(&ms)));
    }
    // an answer waits for its window (the client's least, 64 KiB: Config takes no smaller one,
    // and the client opens no more of it); meanwhile another stream uploads 100 KiB: past
    // max_body, 413 at once (its frames read while the answer waits)
    let mut small = Config::default();
    small.initial_window = 1024; // held to 65,535 by the core
    small.auto_window = false;
    if let Some((tcp, mut c)) = raw_client(t, port, small.clone()) {
        let big = c.request(&req("GET", "/big"), true);
        let mut up = None;
        let status_413 = |e: &Event| matches!(e, Event::Headers { stream: 3, fields, .. } if fields.iter().any(|f| f.name == b":status" && f.value == b"413"));
        let seen = watch(&tcp, &mut c, 4000, &mut |c, ms| {
            if ms >= 200 && up.is_none() {
                up = c.request(&req("POST", "/echo"), false);
                if let Some(id) = up {
                    c.send(id, &alloc::vec![1u8; 100 * 1024]);
                }
            }
            c.ping([7; 8]);
        }, &status_413);
        t.check("an answer waiting for its window, another stream past max_body: 413 at once", big == Some(1) && matches!(seen, Seen::Event(ms) if ms < 1200));
        t.check("... the waiting answer still open", c.is_open(1));
    }
    // the answer's window stays closed, PINGs come every 100 ms: CANCEL after write_ms
    if let Some((tcp, mut c)) = raw_client(t, port, small) {
        c.request(&req("GET", "/big"), true);
        let cancel = |e: &Event| matches!(e, Event::Reset { stream: 1, code: h2::CANCEL, .. });
        let seen = watch(&tcp, &mut c, 5000, &mut |c, _| c.ping([8; 8]), &cancel);
        t.check("an answer's window kept closed under PINGs: CANCEL after write_ms", matches!(seen, Seen::Event(ms) if (1200..3500).contains(&ms)));
    }
    srv.stop();
}

/// netio's H2Client: a silent server (TimedOut after timeout_ms, no deadline), the connection's
/// window back from requests left unread, a server at its limit of streams (usable, open waits,
/// finish frees), a write that blocks (a waiting request keeps its deadline)
/// a listener for a test's own server (one that cannot bind is a failed check, not a skipped one)
fn bound(t: &mut T, l: Option<plat::net::TcpListener>) -> Option<plat::net::TcpListener> {
    t.check("HTTP/2 tests: a listener for a test server", l.is_some());
    l
}

fn h2_client_waits(t: &mut T) {
    use netio::client::{Client, HttpError};
    use netio::h2::request_fields;
    use netio::http::Headers;
    use netio::server::{Server, ServerConfig};
    use plat::net::{IpAddr, NetErrorKind, SocketAddr, TcpListener};
    let local = |port: u16| SocketAddr::new(IpAddr::LOCALHOST_V4, port);
    let timed_out = |e: &HttpError| matches!(e, HttpError::Net(n) if n.kind == NetErrorKind::TimedOut);
    // a server that takes the connection and says nothing
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
            // a client that never connects (it failed before) leaves the thread in 5 s
            if let Ok(Some((s, _))) = l.accept_timeout(5000) {
                plat::sleep_ms(2500);
                drop(s);
            }
        }));
        let mut c = Client::new();
        c.h2c = true;
        c.timeout_ms = 500;
        let t0 = plat::time_us();
        let r = netio::Url::parse(&format!("http://localhost:{}/", port)).ok_or(HttpError::Bad).and_then(|u| c.get(&u, &Headers::new()));
        let ms = (plat::time_us() - t0) / 1000;
        t.check(&format!("a silent server, no deadline: TimedOut after timeout_ms (500: {ms})"), r.as_ref().err().is_some_and(timed_out) && (400..2000).contains(&ms));
        if let Some(th) = th {
            th.join();
        }
    }
    // 40 requests whose answers came only as far as their heads (and the data read with them),
    // then a whole one of 2 MB: the connection's window (1 MiB) came back from each
    let Ok(plain) = Server::start(&local(0), ServerConfig { threads: 2, ..ServerConfig::default() }, Arc::new(handler)) else {
        return t.check("H2Client: the server", false);
    };
    let pp = plain.local_addr().port;
    if let Some(h) = h2_client(t, pp, 3000) {
        let big = request_fields("GET", "http", &format!("localhost:{}", pp), "/big", &Headers::new());
        let mut heads = 0;
        for _ in 0..40 {
            if let Ok(id) = h.open(&big, &[], None) {
                heads += h.head(id, None).is_ok() as usize;
                h.finish(id);
            }
        }
        let deadline = Some(plat::time_us() + 8_000_000);
        let whole = h.open(&big, &[], deadline).map_err(|e| e.0).and_then(|id| {
            let r = h.head(id, deadline).map_err(|e| e.0).and_then(|_| h.body(id, 4 << 20, deadline, &mut |_| true));
            h.finish(id);
            r
        });
        t.eq("40 answers left after their heads, then 2 MB: the connection's window came back", (heads, whole.map_err(|e| format!("{}", e))), (40, Ok(2_000_000)));
    }
    plain.stop();
    // a server of one stream at a time: /now answered, /later never
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let stop = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let halt = stop.clone();
        let th = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            let mut one = Config::default();
            one.max_concurrent = 1;
            let mut core = Conn::server(one);
            let mut buf = alloc::vec![0u8; 32 * 1024];
            let mut bye_at: Option<u64> = None;
            while !halt.load(core::sync::atomic::Ordering::Relaxed) {
                // the GOAWAY 300 ms after /later-bye: the client's next request waits for a place
                // by then
                if bye_at.is_some_and(|t| plat::time_us() >= t) {
                    core.goaway(h2::NO_ERROR);
                    bye_at = None;
                }
                if s.write_all(&core.take_out()).is_err() {
                    break;
                }
                s.set_read_timeout(Some(50));
                match s.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => core.push(&buf[..n]),
                    Err(e) if e.kind == NetErrorKind::TimedOut => {}
                    Err(_) => break,
                }
                for e in core.take_events() {
                    if let Event::Headers { stream, fields, .. } = e {
                        if fields.iter().any(|f| f.name == b":path" && f.value == b"/now") {
                            core.respond(stream, &[Field::new(b":status", b"200")], false);
                            core.send(stream, b"ok");
                            core.end(stream);
                        }
                        // its one stream held, a GOAWAY a little later: no other stream will come
                        if fields.iter().any(|f| f.name == b":path" && f.value == b"/later-bye") {
                            bye_at = Some(plat::time_us() + 300_000);
                        }
                    }
                }
            }
        }));
        if let Some(h) = h2_client(t, port, 3000) {
            let now = request_fields("GET", "http", "localhost", "/now", &Headers::new());
            let later = request_fields("GET", "http", "localhost", "/later", &Headers::new());
            let ask = |deadline: Option<u64>| -> Result<u16, HttpError> {
                let id = h.open(&now, &[], deadline).map_err(|e| e.0)?;
                let r = h.head(id, deadline).map(|(s, _)| s).map_err(|e| e.0);
                let _ = h.body(id, 100, deadline, &mut |_| true);
                h.finish(id);
                r
            };
            t.eq("a server of one stream at a time: answered", ask(None).ok(), Some(200));
            let held = h.open(&later, &[], None);
            t.check("... one stream it does not answer: the connection still usable (for later)", held.is_ok() && h.usable());
            let soon = Some(plat::time_us() + 300_000);
            t.check("... another request waits for the stream, until its deadline", ask(soon).as_ref().err().is_some_and(timed_out));
            if let Ok(id) = held {
                h.finish(id);
            }
            t.eq("... the held stream finished: the next one answered", ask(Some(plat::time_us() + 3_000_000)).ok(), Some(200));
            // the one stream held again, then the server's GOAWAY: a request waiting for a place
            // gives up at once (it may go on a new connection), not after timeout_ms
            let bye = request_fields("GET", "http", "localhost", "/later-bye", &Headers::new());
            match h.open(&bye, &[], None) {
                Ok(id) => {
                    // waiting for the place already when the GOAWAY comes (300 ms on): woken by it
                    let t0 = plat::time_us();
                    let r = h.open(&now, &[], None);
                    let ms = (plat::time_us() - t0) / 1000;
                    t.check(&format!("... a GOAWAY while a request waits for the held stream's place: it gives up then, to go again ({ms} ms)"), matches!(r, Err((_, true))) && (150..1500).contains(&ms));
                    h.finish(id);
                }
                Err(e) => t.check(&format!("... /later-bye opened on the freed stream ({})", e.0), false),
            }
        }
        stop.store(true, core::sync::atomic::Ordering::Relaxed);
        if let Some(th) = th {
            th.join();
        }
    }
    // a server that answers with 103 after 103 and never more: past MAX_INTERIM (16) the
    // stream goes at once (as over HTTP/1.1), not held until a quiet timeout_ms
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let stop = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let halt = stop.clone();
        let th = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            let mut core = Conn::server(Config::default());
            let mut buf = alloc::vec![0u8; 32 * 1024];
            while !halt.load(core::sync::atomic::Ordering::Relaxed) {
                if s.write_all(&core.take_out()).is_err() {
                    break;
                }
                s.set_read_timeout(Some(50));
                match s.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => core.push(&buf[..n]),
                    Err(e) if e.kind == NetErrorKind::TimedOut => {}
                    Err(_) => break,
                }
                for e in core.take_events() {
                    if let Event::Headers { stream, fields, .. } = e {
                        // /plain: the answer at once; /hints16: 16 of them, then (once the
                        // client had time to take them) the answer; else 17 and nothing more
                        let path = |p: &[u8]| fields.iter().any(|f| f.name == b":path" && f.value == p);
                        if path(b"/plain") {
                            core.respond(stream, &[Field::new(b":status", b"200")], true);
                            continue;
                        }
                        let sixteen = path(b"/hints16");
                        for _ in 0..if sixteen { 16 } else { 17 } {
                            let _ = core.informational(stream, &[Field::new(b":status", b"103")]);
                        }
                        if sixteen {
                            let _ = s.write_all(&core.take_out());
                            plat::sleep_ms(100);
                            core.respond(stream, &[Field::new(b":status", b"200")], true);
                        }
                    }
                }
            }
        }));
        if let Some(h) = h2_client(t, port, 3000) {
            let get = |path: &str| {
                let rq = request_fields("GET", "http", "localhost", path, &Headers::new());
                h.open(&rq, &[], None).map_err(|e| e.0).and_then(|id| {
                    let r = h.head(id, None).map(|(s, _)| s).map_err(|e| e.0);
                    h.finish(id);
                    r
                })
            };
            // the control: 16 103s, then 200 -- answered, twice on the connection (the count is
            // each stream's own, the second stream's 103s taken before its answer)
            let r16 = [get("/hints16"), get("/hints16")];
            t.check(&format!("16 103s, then 200: answered, twice on one connection ({:?})", r16.iter().map(|r| r.as_ref().map_err(|e| format!("{}", e))).collect::<Vec<_>>()), r16.iter().all(|r| r.as_ref().ok() == Some(&200)));
            let t0 = plat::time_us();
            let r = get("/hints");
            let ms = (plat::time_us() - t0) / 1000;
            // the request's end alone: the connection goes on (a request answered at once next)
            let after = get("/plain");
            t.check(&format!("a server of 17 103s and no answer: the request ends past 16 of them, the connection lives ({:?}, {ms} ms; then {:?})", r.as_ref().err().map(|e| format!("{}", e)), after.as_ref().map_err(|e| format!("{}", e))), r.as_ref().err().is_some_and(|e| !timed_out(e)) && ms < 1500 && after.as_ref().ok() == Some(&200));
        }
        stop.store(true, core::sync::atomic::Ordering::Relaxed);
        if let Some(th) = th {
            th.join();
        }
    }
    // a server whose limit of streams is 0 and stays: the wait for a place times out, with no
    // hint to go again (a new connection would wait the same)
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            // SETTINGS: MAX_CONCURRENT_STREAMS 0, then silence
            let mut f = alloc::vec![0, 0, 6, 4, 0, 0, 0, 0, 0];
            f.extend_from_slice(&[0, 3, 0, 0, 0, 0]);
            let _ = s.write_all(&f);
            plat::sleep_ms(1500);
        }));
        if let Some(h) = h2_client(t, port, 300) {
            // (a first request goes before the server's SETTINGS are read; its head's short wait
            // reads them: the next request waits for a place)
            let rq = request_fields("GET", "http", "localhost", "/never", &Headers::new());
            let mut r = h.open(&rq, &[], None);
            if let Ok(id) = r {
                let _ = h.head(id, Some(plat::time_us() + 200_000));
                r = h.open(&rq, &[], None);
            }
            t.check(&format!("a server of no streams: the wait for one times out without the hint to go again ({:?})", r.as_ref().err().map(|e| (format!("{}", e.0), e.1))), matches!(&r, Err((e, false)) if timed_out(e)));
        }
        if let Some(th) = th {
            th.join();
        }
    }
    // the same limit of 0, but the first request answered whole: its finish, while another
    // request waits for a place, frees none (its stream closed before) and moves that wait's
    // time on by nothing: timeout_ms (1500) after it began, not after the finish 500 ms in (seen
    // waiting before, done before the wait ended)
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            // SETTINGS: MAX_CONCURRENT_STREAMS 0; then, after the request came, HEADERS on
            // stream 1 with END_STREAM and END_HEADERS: ":status 200" from HPACK's static table
            let mut f = alloc::vec![0, 0, 6, 4, 0, 0, 0, 0, 0];
            f.extend_from_slice(&[0, 3, 0, 0, 0, 0]);
            let _ = s.write_all(&f);
            let mut b = alloc::vec![0u8; 4096];
            s.set_read_timeout(Some(2000));
            let _ = s.read(&mut b);
            plat::sleep_ms(50);
            let _ = s.write_all(&[0, 0, 1, 1, 0x05, 0, 0, 0, 1, 0x88]);
            plat::sleep_ms(3500);
        }));
        if let Some(h) = h2_client(t, port, 1500) {
            let rq = request_fields("GET", "http", "localhost", "/one", &Headers::new());
            let first = h.open(&rq, &[], None).ok().and_then(|id| h.head(id, None).ok().map(|(s, _)| (id, s)));
            let waited = first.map(|(id, status)| {
                let h2 = h.clone();
                // the finish done while the other request waited (it waits again after it)
                let during = Arc::new(core::sync::atomic::AtomicBool::new(false));
                let d2 = during.clone();
                let fin = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
                    let t0 = plat::time_us();
                    while h2.test_places() == 0 && plat::time_us() - t0 < 5_000_000 {
                        plat::sleep_ms(1);
                    }
                    plat::sleep_ms(500);
                    h2.finish(id);
                    d2.store(h2.test_places() == 1, core::sync::atomic::Ordering::SeqCst);
                }));
                let t0 = plat::time_us();
                let r = h.open(&rq, &[], None);
                let ms = (plat::time_us() - t0) / 1000;
                let during = fin.is_some() && during.load(core::sync::atomic::Ordering::SeqCst);
                if let Some(th) = fin {
                    th.join();
                }
                (status, matches!(&r, Err((e, _)) if timed_out(e)), during, ms)
            });
            t.check(&format!("a closed stream's finish while another request waits for a place moves that wait on by nothing ({waited:?})"), matches!(waited, Some((200, true, true, ms)) if (1400..1950).contains(&ms)));
        }
        if let Some(th) = th {
            th.join();
        }
    }
    // a place under the server's limit that comes past the wait's end of quiet (the read comes back
    // late: 700 ms, timeout_ms 400) is not taken: a timeout; one in time (100 ms) is.  A stream's
    // end, a limit that goes up and a GOAWAY alike
    {
        let late = |ms: u32, f: Vec<u8>| -> Option<(Result<u32, (bool, bool)>, u64)> {
            let script = [(0u32, fr(h2::SETTINGS, 0, 0, &[0, 3, 0, 0, 0, 1])), (0, fr(h2::HEADERS, h2::END_HEADERS, 1, &[0x88])), (ms, f)];
            let h = netio::h2::H2Client::new(alloc::boxed::Box::new(LateReads(plat::sync::Mutex::new(script.into_iter().collect()), Default::default())), 400).ok()?;
            let rq = request_fields("GET", "http", "localhost", "/one", &Headers::new());
            let id = h.open(&rq, &[], None).ok()?;
            h.head(id, None).ok()?;
            let t0 = plat::time_us();
            let r = h.open(&rq, &[], None).map_err(|e| (timed_out(&e.0), e.1));
            Some((r, (plat::time_us() - t0) / 1000))
        };
        let ended = || fr(h2::DATA, h2::END_STREAM, 1, b"x");
        let (up, away) = (fr(h2::SETTINGS, 0, 0, &[0, 3, 0, 0, 0, 2]), fr(h2::GOAWAY, 0, 0, &[0, 0, 0, 1, 0, 0, 0, 0]));
        let in_time = late(100, ended());
        let past = [late(700, ended()), late(700, up.clone()), late(700, away)];
        t.check(&format!("a place that comes past the wait's end of quiet is not taken, one in time is ({in_time:?} in time, {past:?} past)"), matches!(in_time, Some((Ok(3), _))) && matches!(late(100, up), Some((Ok(3), _))) && past.iter().all(|r| matches!(r, Some((Err((true, false)), _)))));
    }
    // an upload with a byte more than the window (65,536): the window that lets it go comes past the wait's end of
    // quiet (the read comes back late: 700 ms, timeout_ms 400), the byte does not go any more and the stream is
    // reset; in time (100 ms) the upload ends
    {
        let upload = |ms: u32| -> Option<(bool, usize, bool, usize)> {
            let mut more = fr(h2::WINDOW_UPDATE, 0, 0, &1000u32.to_be_bytes());
            more.extend(fr(h2::WINDOW_UPDATE, 0, 1, &1000u32.to_be_bytes()));
            let script = [(0u32, fr(h2::SETTINGS, 0, 0, &[])), (ms, more), (0, fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &[0x88]))];
            let wrote = Arc::new(plat::sync::Mutex::new(Vec::new()));
            let h = netio::h2::H2Client::new(alloc::boxed::Box::new(LateReads(plat::sync::Mutex::new(script.into_iter().collect()), wrote.clone())), 400).ok()?;
            let id = h.open(&request_fields("POST", "http", "localhost", "/up", &Headers::new()), &alloc::vec![1u8; 65_536], None).ok()?;
            let late = h.head(id, None).as_ref().is_err_and(|e| timed_out(&e.0));
            h.finish(id);
            let all = wrote.lock().clone();
            let of = frames_of(&all, 1);
            Some((late, of.iter().filter(|f| f.0 == h2::DATA).map(|f| f.2).sum(), of.iter().any(|f| f.0 == h2::DATA && f.1 & h2::END_STREAM != 0), of.iter().filter(|f| f.0 == h2::RST_STREAM).count()))
        };
        t.eq("what of an upload a window lets go past the wait's end of quiet does not go (timed out, its bytes, their end, resets)", [upload(700), upload(100)], [Some((true, 65_535, false, 1)), Some((false, 65_536, true, 0))]);
    }
    // a wait judged by the event that brings what it is for: a head in time (8 ms of 10) stays in time
    // whatever comes after it before the waiting thread runs (DATA at 25 ms), one at 25 ms is late;
    // the same for a piece of the body
    {
        let head = || fr(h2::HEADERS, h2::END_HEADERS, 1, &[0x88]);
        let data = || fr(h2::DATA, 0, 1, b"x");
        let judge = |for_head: bool, at: &[(u64, Vec<u8>)]| -> Option<bool> {
            let h = netio::h2::H2Client::new(alloc::boxed::Box::new(LateReads(plat::sync::Mutex::new(Default::default()), Default::default())), 10).ok()?;
            let id = h.open(&request_fields("GET", "http", "localhost", "/one", &Headers::new()), &[], None).ok()?;
            let t0 = plat::time_us();
            // (the head before a wait for the body: in time, taken by its own wait)
            if !for_head {
                let _ = h.test_quiet(id, true, t0 + 10_000, &[(t0, &fr(h2::SETTINGS, 0, 0, &[])), (t0, &head())]);
            }
            let reads: Vec<(u64, &[u8])> = at.iter().map(|(ms, b)| (t0 + ms * 1000, &b[..])).collect();
            h.test_quiet(id, for_head, t0 + 10_000, &reads)
        };
        let set = || fr(h2::SETTINGS, 0, 0, &[]);
        let got = [judge(true, &[(0, set()), (8, head()), (25, data())]), judge(true, &[(0, set()), (25, head())]), judge(false, &[(8, data()), (25, data())]), judge(false, &[(25, data())])];
        t.eq("a wait is late by what it is for, not by what comes after it (head at 8 then DATA at 25, head at 25; DATA at 8 then 25, at 25)", got, [Some(false), Some(true), Some(false), Some(true)]);
    }
    // a wait for a place moves on only when there is one: a stream that ends under a limit of 0 (at 8 ms
    // of 10) gives none, so the place of 15 ms is late; under a limit of 1 the same end gives it in time
    {
        let judge = |limit: u8, up: bool| {
            let h = netio::h2::H2Client::new(alloc::boxed::Box::new(LateReads(plat::sync::Mutex::new(Default::default()), Default::default())), 10).ok()?;
            h.open(&request_fields("GET", "http", "localhost", "/one", &Headers::new()), &[], None).ok()?;
            let t0 = plat::time_us();
            let set = |n: u8| fr(h2::SETTINGS, 0, 0, &[0, 3, 0, 0, 0, n]);
            let (a, b, c) = (set(limit), fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, 1, &[0x88]), set(1));
            let mut reads: Vec<(u64, &[u8])> = alloc::vec![(t0, &a[..]), (t0 + 8000, &b[..])];
            if up {
                reads.push((t0 + 15_000, &c[..]));
            }
            Some(h.test_place(t0 + 10_000, 10_000, &reads))
        };
        t.eq("a wait for a place: a stream's end under a limit of 0 moves it on by nothing (late, a place now)", [judge(0, false), judge(0, true), judge(1, false)], [Some((false, false)), Some((true, true)), Some((false, true))]);
    }
    // a connection made for a request with a deadline: its preface goes within that (a peer that takes
    // nothing: 100 ms, not the connection's 5 s), and later writes have the connection's timeout
    {
        let peer = |takes: Takes| WriteFor { gate: Arc::new((core::sync::atomic::AtomicBool::new(false), core::sync::atomic::AtomicBool::new(true))), say: plat::sync::Mutex::new(Vec::new()), wrote: Arc::new(plat::sync::Mutex::new(Vec::new())), log: Arc::new(plat::sync::Mutex::new(Vec::new())), by: Arc::new(plat::sync::Mutex::new(None)), calls: Arc::new(plat::sync::Mutex::new(Vec::new())), takes };
        let t0 = plat::time_us();
        let r = netio::h2::H2Client::new_by(alloc::boxed::Box::new(peer(Takes::Nothing)), 5000, Some(t0 + 100_000));
        let ms = (plat::time_us() - t0) / 1000;
        let over = netio::h2::H2Client::new_by(alloc::boxed::Box::new(peer(Takes::All)), 5000, Some(plat::time_us()));
        let good = peer(Takes::All);
        let (log, by) = (good.log.clone(), good.by.clone());
        let fine = netio::h2::H2Client::new_by(alloc::boxed::Box::new(good), 5000, Some(plat::time_us() + 1_000_000)).is_ok();
        let (set, left) = (log.lock().clone(), *by.lock());
        // one whose preface went, but after the deadline, is no connection: it goes without a GOAWAY
        // (a write of up to the connection's timeout), as one whose preface never went goes without it;
        // one made in time says it
        let calls_of = |takes: Takes| {
            let p = peer(takes);
            let calls = p.calls.clone();
            let made = netio::h2::H2Client::new_by(alloc::boxed::Box::new(p), 5000, Some(plat::time_us() + 100_000)).is_ok();
            let calls = calls.lock().clone();
            (made, calls)
        };
        t.eq("a connection whose preface went too late writes nothing more as it goes, nor one whose time was over before it, one in time its GOAWAY (made, its calls)", [calls_of(Takes::Late), calls_of(Takes::Over), calls_of(Takes::Nothing), calls_of(Takes::All)], [(false, alloc::vec!["write", "shutdown"]), (false, alloc::vec!["shutdown"]), (false, alloc::vec!["write", "shutdown"]), (true, alloc::vec!["write", "write", "shutdown"])]);
        // a byte each 50 ms: no wait comes near a timeout, all of it would take seconds
        let t1 = plat::time_us();
        let slowly = peer(Takes::Slowly);
        let slow_by = slowly.by.clone();
        let slow = netio::h2::H2Client::new_by(alloc::boxed::Box::new(slowly), 5000, Some(t1 + 200_000));
        let slow_ms = (plat::time_us() - t1) / 1000;
        t.check(&format!("... also where the peer takes it byte by byte ({:?} after {slow_ms} ms)", slow.as_ref().err().map(|e| format!("{e}"))), slow.as_ref().err().is_some_and(&timed_out) && (150..1500).contains(&slow_ms));
        // the deadline goes with the preface on a connection made in time; one that is not keeps it to its
        // end (TLS's goodbye does not wait past it either)
        t.eq("... the deadline taken off a connection made in time, left on one that was not", (left, *slow_by.lock()), (None, Some(t1 + 200_000)));
        // an upload whose deadline passes between two pieces (PAUSE_MS each): the connection let go then writes
        // neither the rest nor a GOAWAY, and its end does not wait
        let p = peer(Takes::Pause);
        let (calls, by) = (p.calls.clone(), p.by.clone());
        if let Ok(c) = netio::h2::H2Client::new(alloc::boxed::Box::new(p), 5000) {
            let deadline = Some(plat::time_us() + PAUSE_MS as u64 * 1700);
            let fields = netio::h2::request_fields("POST", "http", "localhost", "/echo", &netio::http::Headers::new());
            let r = c.open(&fields, &alloc::vec![1u8; 65_000], deadline);
            let head = r.as_ref().ok().map(|id| {
                let h = c.head(*id, deadline).map(|h| h.0);
                c.finish(*id);
                h
            });
            let before = calls.lock().len();
            let t2 = plat::time_us();
            drop(c);
            let ms = (plat::time_us() - t2) / 1000;
            let after = calls.lock().split_off(before);
            let late = r.is_err() || head.is_some_and(|h| h.is_err());
            t.check(&format!("an upload's deadline passed with pieces left: the connection goes without them ({before} writes before, then {after:?} in {ms} ms)"), late && (2..5).contains(&before) && after == ["shutdown"] && ms < PAUSE_MS as u64 && by.lock().is_some());
        } else {
            t.check("an upload's deadline: the connection", false);
        }
        // the same upload on a connection that others share: what of it had not gone when it was given up does
        // not go with the next request, the server learns of it by a reset, and the connection's window has it
        // back (65535 bytes: the server gives none here)
        let p = peer(Takes::Pause);
        let wrote = p.wrote.clone();
        if let Ok(c) = netio::h2::H2Client::new(alloc::boxed::Box::new(p), 5000) {
            let deadline = Some(plat::time_us() + PAUSE_MS as u64 * 1700);
            let fields = |m: &str| netio::h2::request_fields(m, "http", "localhost", "/echo", &netio::http::Headers::new());
            let late = c.open(&fields("POST"), &alloc::vec![1u8; 65_000], deadline).and_then(|id| {
                let h = c.head(id, deadline).map(|h| h.0);
                c.finish(id);
                h
            });
            let given_up = wrote.lock().len();
            let next = c.open(&fields("GET"), &[], None).is_ok();
            let up = c.open(&fields("POST"), &alloc::vec![2u8; 65_000], None).is_ok();
            // (type, stream, length) of each frame behind the preface, and of those after the first was given up
            let all = wrote.lock().clone();
            let (mut frames, mut at) = (Vec::new(), h2::PREFACE.len());
            while at + 9 <= all.len() {
                let len = (all[at] as usize) << 16 | (all[at + 1] as usize) << 8 | all[at + 2] as usize;
                frames.push((all[at + 3], u32::from_be_bytes([all[at + 5], all[at + 6], all[at + 7], all[at + 8]]), len, at >= given_up));
                at += 9 + len;
            }
            let data = |id: u32, after: bool| frames.iter().filter(|f| f.0 == h2::DATA && f.1 == id && (!after || f.3)).map(|f| f.2).sum::<usize>();
            let resets: Vec<u32> = frames.iter().filter(|f| f.0 == h2::RST_STREAM).map(|f| f.1).collect();
            t.check(&format!("an upload given up at its deadline on a shared connection: {} bytes of it went, {} after that, a reset of {resets:?}; the next requests go, an upload with {} bytes", data(1, false), data(1, true), data(5, false)), late.as_ref().is_err_and(|e| timed_out(&e.0)) && next && up && c.usable() && (1..65_000).contains(&data(1, false)) && data(1, true) == 0 && resets == [1] && at == all.len() && data(5, false) == 65_535 - data(1, false));
        } else {
            t.check("a shared connection's upload: the connection", false);
        }
        // the same with a server that lets a stream send more than the connection's window (1 MiB): what the core
        // still holds of the upload does not take the window its frames give back
        let p = peer(Takes::Pause);
        *p.say.lock() = fr(h2::SETTINGS, 0, 0, &[0, 4, 0, 16, 0, 0]);
        let wrote = p.wrote.clone();
        if let Ok(c) = netio::h2::H2Client::new(alloc::boxed::Box::new(p), 5000) {
            let fields = |m: &str| netio::h2::request_fields(m, "http", "localhost", "/echo", &netio::http::Headers::new());
            // (the first request reads the SETTINGS)
            let one = c.open(&fields("GET"), &[], None).is_ok_and(|id| {
                let h = c.head(id, Some(plat::time_us() + PAUSE_MS as u64 * 1700));
                c.finish(id);
                h.is_err()
            });
            let deadline = Some(plat::time_us() + PAUSE_MS as u64 * 1700);
            let late = c.open(&fields("POST"), &alloc::vec![1u8; 300_000], deadline).is_ok_and(|id| {
                let h = c.head(id, deadline);
                c.finish(id);
                h.is_err()
            });
            let given_up = wrote.lock().len();
            let next = c.open(&fields("GET"), &[], None).is_ok();
            let all = wrote.lock().clone();
            let (mut after, mut before, mut at) = (0, 0, h2::PREFACE.len());
            while at + 9 <= all.len() {
                let len = (all[at] as usize) << 16 | (all[at + 1] as usize) << 8 | all[at + 2] as usize;
                if all[at + 3] == h2::DATA && all[at + 8] == 3 {
                    *if at >= given_up { &mut after } else { &mut before } += len;
                }
                at += 9 + len;
            }
            t.check(&format!("an upload of 300 KB given up ({before} bytes went): the window it gives back is not its own again ({after} more with the next request)"), one && late && next && before > 0 && before < 65_535 && after == 0);
        } else {
            t.check("a large upload's connection", false);
        }
        // a request without a body whose head waits behind another's write until its deadline passed: the head
        // goes (HPACK needs it), but as none the server takes; the one after it is read right.  Its thread says so
        // before the write ends, or comes only after it (the writer sees the deadline itself), or its wait ran out
        // before it and it lets go only after it (by its timeout, without a deadline)
        for how in ["given up before the write ended", "its thread late", "its wait over, given up late"] {
            let p = peer(Takes::Held);
            let (wrote, gate) = (p.wrote.clone(), p.gate.clone());
            let Ok(c) = netio::h2::H2Client::new(alloc::boxed::Box::new(p), 5000) else {
                t.check("a head that waits: the connection", false);
                break;
            };
            let fields = |m: &str, path: &str| {
                let mut h = netio::http::Headers::new();
                h.set("x-of", path);
                netio::h2::request_fields(m, "http", "localhost", path, &h)
            };
            use core::sync::atomic::Ordering::SeqCst;
            gate.1.store(false, SeqCst);
            gate.0.store(false, SeqCst);
            let (c2, up) = (c.clone(), fields("POST", "/up"));
            let a = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
                let _ = c2.open(&up, &alloc::vec![1u8; 60_000], None);
            }));
            // (the other thread is in its write, held there: this one's waits in the queue)
            let t2 = plat::time_us();
            while !gate.0.load(SeqCst) && plat::time_us() - t2 < 5_000_000 {
                plat::sleep_ms(2);
            }
            let entered = gate.0.load(SeqCst);
            let deadline = (how != "its wait over, given up late").then(|| plat::time_us() + 10_000);
            let id = c.open_timed(&fields("POST", "/late"), &[], deadline, if deadline.is_some() { 5000 } else { 20 }).unwrap_or(0);
            let over = || c.head(id, deadline).as_ref().is_err_and(|e| timed_out(&e.0));
            plat::sleep_ms(30);
            let mut late = how != "its thread late" && over();
            if how == "given up before the write ended" {
                c.finish(id);
            }
            gate.1.store(true, SeqCst);
            if let Some(a) = a {
                a.join();
            }
            if how == "its thread late" {
                late = over();
            }
            c.finish(id);
            let next = c.open(&fields("GET", "/next"), &[], None).is_ok();
            let mut s = Conn::server(Config::default());
            s.push(&wrote.lock());
            let seen: Vec<(u32, Vec<u8>)> = s.take_events().into_iter().filter_map(|e| if let Event::Headers { stream, fields, .. } = e { Some((stream, fields.iter().find(|f| f.name == b"x-of").map(|f| f.value.clone()).unwrap_or_default())) } else { None }).collect();
            let resets = codes(&s.take_out(), h2::RST_STREAM);
            t.check(&format!("a request whose deadline passed with its head in the queue is none to the server ({how}; the writer held {entered}, {seen:?}, reset {resets:?}), the connection goes on"), entered && late && next && !s.dead() && seen == [(1, b"/up".to_vec()), (5, b"/next".to_vec())] && resets == [h2::PROTOCOL_ERROR]);
        }
        // ... once, though its wait's end and its finish both give it up: a line more at the end of its block, in the
        // block's last frame where that has room (16,384 bytes), else in one of its own
        {
            let late_head = |pad: usize| -> Option<(Vec<(u8, u8, usize)>, usize, bool)> {
                use core::sync::atomic::Ordering::SeqCst;
                let p = peer(Takes::Held);
                let (wrote, gate) = (p.wrote.clone(), p.gate.clone());
                let c = netio::h2::H2Client::new(alloc::boxed::Box::new(p), 5000).ok()?;
                let fields = |m: &str, path: &str, pad: usize| {
                    let mut h = netio::http::Headers::new();
                    h.set("x-pad", &"~".repeat(pad));
                    netio::h2::request_fields(m, "http", "localhost", path, &h)
                };
                gate.1.store(false, SeqCst);
                gate.0.store(false, SeqCst);
                let (c2, up) = (c.clone(), fields("POST", "/up", 1));
                let a = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
                    let _ = c2.open(&up, &alloc::vec![1u8; 60_000], None);
                }));
                let t2 = plat::time_us();
                while !gate.0.load(SeqCst) && plat::time_us() - t2 < 5_000_000 {
                    plat::sleep_ms(2);
                }
                let id = c.open_timed(&fields("POST", "/late", pad), &[], None, 20).unwrap_or(0);
                let late = c.head(id, None).is_err();
                c.finish(id);
                gate.1.store(true, SeqCst);
                if let Some(a) = a {
                    a.join();
                }
                let next = c.open(&fields("GET", "/next", 2), &[], None).is_ok();
                let all = wrote.lock().clone();
                let mut s = Conn::server(Config::default());
                s.push(&all);
                let seen: Vec<u32> = s.take_events().into_iter().filter_map(|e| if let Event::Headers { stream, .. } = e { Some(stream) } else { None }).collect();
                // (the lines "X: 1" in it)
                let lines = all.windows(5).filter(|w| *w == [0, 1, b'X', 1, b'1']).count();
                Some((frames_of(&all, 3).into_iter().filter(|f| f.0 != h2::RST_STREAM).collect(), lines, late && next && !s.dead() && seen == [1, 5]))
            };
            // (what a block of this padding is without the line)
            let base = late_head(16_000).map_or(0, |r| r.0.first().map_or(0, |f| f.2).wrapping_sub(5));
            let pad = |last: usize| 16_000 + last.wrapping_sub(base).min(384);
            let (h, e) = (h2::HEADERS, h2::END_HEADERS);
            t.eq("a head given up twice has one line more, in its last frame or, where that is full, in a second", [late_head(1), late_head(pad(16_379)), late_head(pad(16_380))].map(|r| r.map(|(f, lines, ok)| (f.len(), lines, f.first().map(|f| (f.0, f.1, f.2 > 16_000)), f.last().map(|f| (f.0, f.1, f.2.max(60))), ok))), [
                Some((1, 1, Some((h, e, false)), Some((h, e, 60)), true)),
                Some((1, 1, Some((h, e, true)), Some((h, e, 16_384)), true)),
                Some((2, 1, Some((h, 0, true)), Some((h2::CONTINUATION, e, 60)), true)),
            ]);
        }
        t.check(&format!("a connection's preface keeps to its request's deadline ({:?} after {ms} ms; past it {:?}; in time {fine}, write timeouts {set:?})", r.as_ref().err().map(|e| format!("{e}")), over.as_ref().err().map(|e| format!("{e}"))), r.as_ref().err().is_some_and(&timed_out) && (80..2000).contains(&ms) && over.as_ref().err().is_some_and(&timed_out) && fine && set.len() == 2 && set[0] <= 1000 && set[1] == 5000);
    }
    // a 204 followed by content in the same read is no answer (the head alone would pass: nobody reads on
    // after a 204); one that ends with its head is
    for (what, body, want) in [("with content after it", &b"x"[..], false), ("alone", &b""[..], true)] {
        let end = if body.is_empty() { h2::END_STREAM } else { 0 };
        let mut say = fr(h2::SETTINGS, 0, 0, &[]);
        say.extend(fr(h2::HEADERS, h2::END_HEADERS | end, 1, &block(&mut Encoder::new(), &fields(&[(":status", "204")]))));
        if !body.is_empty() {
            say.extend(fr(h2::DATA, h2::END_STREAM, 1, body));
        }
        let p = WriteFor { say: plat::sync::Mutex::new(say), wrote: Arc::new(plat::sync::Mutex::new(Vec::new())), log: Arc::new(plat::sync::Mutex::new(Vec::new())), by: Arc::new(plat::sync::Mutex::new(None)), calls: Arc::new(plat::sync::Mutex::new(Vec::new())), gate: Default::default(), takes: Takes::All };
        let r = netio::h2::H2Client::new(alloc::boxed::Box::new(p), 3000).map_err(|e| (e, false)).and_then(|c| {
            let id = c.open(&request_fields("GET", "http", "localhost", "/", &Headers::new()), &[], None)?;
            let h = c.head(id, Some(plat::time_us() + 3_000_000)).map(|h| h.0);
            c.finish(id);
            h
        });
        t.check(&format!("h2 client: a 204 {what}: {:?}", r.as_ref().map_err(|e| format!("{}", e.0))), if want { matches!(r, Ok(204)) } else { matches!(r, Err((HttpError::Bad, false))) });
    }
    // a server that answers with one 103 and then ends the connection: no hint to go again (the
    // request reached the server)
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let th = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            let mut core = Conn::server(Config::default());
            let mut buf = alloc::vec![0u8; 32 * 1024];
            let t0 = plat::time_us();
            while plat::time_us() - t0 < 5_000_000 {
                if s.write_all(&core.take_out()).is_err() {
                    break;
                }
                s.set_read_timeout(Some(50));
                match s.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => core.push(&buf[..n]),
                    Err(e) if e.kind == NetErrorKind::TimedOut => continue,
                    Err(_) => break,
                }
                let mut hinted = false;
                for e in core.take_events() {
                    if let Event::Headers { stream, .. } = e {
                        hinted |= core.informational(stream, &[Field::new(b":status", b"103")]);
                    }
                }
                if hinted {
                    let _ = s.write_all(&core.take_out());
                    plat::sleep_ms(200);
                    break;
                }
            }
        }));
        if let Some(h) = h2_client(t, port, 3000) {
            let rq = request_fields("PUT", "http", "localhost", "/hint-then-bye", &Headers::new());
            let r = h.open(&rq, b"x", None).and_then(|id| {
                let r = h.head(id, None).map(|(s, _)| s);
                h.finish(id);
                r
            });
            // the 103 came (the client took it) and the error is the connection's end, not a
            // timeout -- then no hint to go again
            let answers = h.test_answers();
            t.check(&format!("a 103, then the connection's end: an error without the hint to go again ({:?}, {answers} answers)", r.as_ref().err().map(|e| (format!("{}", e.0), e.1))), answers == 1 && matches!(&r, Err((e, false)) if !timed_out(e)));
        }
        if let Some(th) = th {
            th.join();
        }
    }
    // a server that sends DATA on stream 0 (a connection error): the client writes its GOAWAY
    // (PROTOCOL_ERROR) before it gives up the connection
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let saw = Arc::new(plat::sync::Mutex::new(Vec::new()));
        let s2 = saw.clone();
        let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            let _ = s.write_all(&fr(h2::SETTINGS, 0, 0, &[]));
            plat::sleep_ms(100);
            let _ = s.write_all(&fr(h2::DATA, 0, 0, b"x"));
            s.set_read_timeout(Some(100));
            let mut buf = alloc::vec![0u8; 4096];
            let t0 = plat::time_us();
            while plat::time_us() - t0 < 2_000_000 {
                match s.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => s2.lock().extend_from_slice(&buf[..n]),
                    Err(_) => {}
                }
            }
        }));
        if let Some(h) = h2_client(t, port, 2000) {
            let get = request_fields("GET", "http", "localhost", "/", &Headers::new());
            let r = h.open(&get, &[], Some(plat::time_us() + 1_000_000)).and_then(|id| h.head(id, Some(plat::time_us() + 1_000_000)));
            if let Some(th) = th {
                th.join();
            }
            let got = saw.lock().clone();
            // past the preface: the frames the client sent
            let frames = got.get(h2::PREFACE.len()..).map(frame_types).unwrap_or_default();
            t.check(&format!("a connection error from the server's frames: the client sends its GOAWAY ({frames:?})"), r.is_err() && codes(got.get(h2::PREFACE.len()..).unwrap_or(&[]), h2::GOAWAY) == alloc::vec![h2::PROTOCOL_ERROR]);
        } else if let Some(th) = th {
            th.join();
        }
    }
    // a server whose limit of streams is 0 and that sends a PING every 100 ms: a request waits
    // timeout_ms for a stream, however much else comes
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            if s.write_all(&fr(h2::SETTINGS, 0, 0, &[0, 3, 0, 0, 0, 0])).is_err() {
                return;
            }
            for i in 0..30u64 {
                plat::sleep_ms(100);
                if s.write_all(&fr(h2::PING, 0, 0, &i.to_be_bytes())).is_err() {
                    return;
                }
            }
        }));
        if let Some(h) = h2_client(t, port, 500) {
            let get = request_fields("GET", "http", "localhost", "/", &Headers::new());
            // the first goes before the SETTINGS came and is not answered
            if let Ok(id) = h.open(&get, &[], None) {
                let _ = h.head(id, None);
                h.finish(id);
            }
            let t0 = plat::time_us();
            let r = h.open(&get, &[], None);
            let ms = (plat::time_us() - t0) / 1000;
            t.check(&format!("a limit of 0 and PINGs: the next request TimedOut after timeout_ms (500: {ms})"), r.as_ref().err().is_some_and(|e| timed_out(&e.0)) && (400..1500).contains(&ms));
        }
        if let Some(th) = th {
            th.join();
        }
    }
    // one request's upload blocked in its write (a stream whose writes of a body piece stop until
    // released, so it surely blocks): another request keeps its deadline all the same
    if let Some(l) = bound(t, TcpListener::bind(&local(0)).ok()) {
        let port = l.local_addr().map_or(0, |a| a.port);
        let stop = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let halt = stop.clone();
        let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            let _ = s.write_all(&fr(h2::SETTINGS, 0, 0, &[]));
            while !halt.load(core::sync::atomic::Ordering::Relaxed) {
                plat::sleep_ms(20);
            }
            drop(s);
        }));
        let entered = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let open = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let gate = plat::net::TcpStream::connect(&local(port), 3000).ok().map(|tcp| Gate { tcp, entered: entered.clone(), open: open.clone() });
        let h = gate.and_then(|g| netio::h2::H2Client::new(alloc::boxed::Box::new(g), 6000).ok());
        t.check("HTTP/2 tests: an H2Client over the gated stream", h.is_some());
        if let Some(h) = h {
            let up = request_fields("POST", "http", "localhost", "/up", &Headers::new());
            let get = request_fields("GET", "http", "localhost", "/get", &Headers::new());
            let writer = h.clone();
            let a = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || {
                let body = alloc::vec![5u8; 1 << 20];
                if let Ok(id) = writer.open(&up, &body, None) {
                    let _ = writer.head(id, Some(plat::time_us() + 1_000_000));
                    writer.finish(id);
                }
            }));
            // the upload's thread in its blocked write
            let mut waited = 0;
            while !entered.load(core::sync::atomic::Ordering::Relaxed) && waited < 3000 {
                plat::sleep_ms(10);
                waited += 10;
            }
            // a watchdog opens the gate 3 s on, should the second request wait on the upload
            // after all: the suite goes on, and the check fails (the gate opened by it)
            let fired = Arc::new(core::sync::atomic::AtomicBool::new(false));
            let (wo, wf) = (open.clone(), fired.clone());
            let dog = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
                let t0 = plat::time_us();
                while !wo.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 3_000_000 {
                    plat::sleep_ms(10);
                }
                if !wo.swap(true, core::sync::atomic::Ordering::SeqCst) {
                    wf.store(true, core::sync::atomic::Ordering::SeqCst);
                }
            }));
            let blocked = entered.load(core::sync::atomic::Ordering::SeqCst);
            if dog.is_none() || !blocked {
                // no watchdog, or the upload not in its write (nothing to wait on): the second request does
                // not run (it could hang the suite, or time out for another reason)
                t.check(&format!("HTTP/2 tests: the watchdog's thread ({}), the upload in its blocked write ({blocked})", dog.is_some()), false);
                open.store(true, core::sync::atomic::Ordering::SeqCst);
            }
            let t0 = plat::time_us();
            let deadline = Some(t0 + 500_000);
            let r = if dog.is_some() && blocked {
                h.open(&get, &[], deadline).and_then(|id| {
                    let r = h.head(id, deadline);
                    h.finish(id);
                    r
                })
            } else {
                Err((HttpError::Bad, false))
            };
            let ms = (plat::time_us() - t0) / 1000;
            let by_dog = fired.load(core::sync::atomic::Ordering::SeqCst);
            t.check(&format!("one request's write blocked: another keeps its deadline (TimedOut after 500 ms: {ms} ms)"), !by_dog && blocked && r.as_ref().err().is_some_and(|e| timed_out(&e.0)) && (450..1500).contains(&ms));
            open.store(true, core::sync::atomic::Ordering::SeqCst);
            stop.store(true, core::sync::atomic::Ordering::Relaxed);
            if let Some(a) = a {
                a.join();
            }
            if let Some(d) = dog {
                d.join();
            }
        } else {
            stop.store(true, core::sync::atomic::Ordering::Relaxed);
        }
        if let Some(th) = th {
            th.join();
        }
    }
}

/// a peer that says no more and goes: what is written to it is kept
struct Recorded(plat::sync::Mutex<Vec<u8>>);

impl netio::Stream for Recorded {
    fn read(&self, _: &mut [u8]) -> plat::net::NetResult<usize> {
        Ok(0)
    }
    fn write_all(&self, b: &[u8]) -> plat::net::NetResult<()> {
        self.0.lock().extend_from_slice(b);
        Ok(())
    }
    fn set_timeouts(&self, _: Option<u32>, _: Option<u32>) {}
}

/// such a peer over a connection that agreed on h2
struct AgreedH2(Recorded);

impl netio::Stream for AgreedH2 {
    fn read(&self, b: &mut [u8]) -> plat::net::NetResult<usize> {
        self.0.read(b)
    }
    fn write_all(&self, b: &[u8]) -> plat::net::NetResult<()> {
        self.0.write_all(b)
    }
    fn set_timeouts(&self, _: Option<u32>, _: Option<u32>) {}
    fn alpn(&self) -> Option<String> {
        Some(String::from("h2"))
    }
}

/// (type, flags, length) of each frame of a stream in what a client wrote, its preface first
fn frames_of(all: &[u8], stream: u32) -> Vec<(u8, u8, usize)> {
    let (mut of, mut at) = (Vec::new(), h2::PREFACE.len());
    while at + 9 <= all.len() {
        let len = (all[at] as usize) << 16 | (all[at + 1] as usize) << 8 | all[at + 2] as usize;
        if u32::from_be_bytes([all[at + 5], all[at + 6], all[at + 7], all[at + 8]]) == stream {
            of.push((all[at + 3], all[at + 4], len));
        }
        at += 9 + len;
    }
    of
}

/// what a peer takes of a write: all at once (also where 50 ms past the write deadline went by as it was
/// set), all but 50 ms after the write deadline, nothing (the write timeout passes then), or a byte each
/// 50 ms, as TCP's write_all waits anew after each part, up to the write deadline, or each write whole
/// after 60 ms, or once its gate is open
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    All,
    Over,
    Late,
    Nothing,
    Slowly,
    Pause,
    Held,
}

/// how long a peer of Takes::Pause takes for a write.  A deadline of 1.7 times this passes in the second one,
/// also where a system ends each wait 100 ms late
const PAUSE_MS: u32 = 240;

/// such a peer, with what it took, the write timeouts set in turn, the write deadline set now and the calls
/// that write or end
struct WriteFor {
    /// Held: a write came to the gate, the gate is open
    gate: Arc<(core::sync::atomic::AtomicBool, core::sync::atomic::AtomicBool)>,
    /// what it says, once
    say: plat::sync::Mutex<Vec<u8>>,
    wrote: Arc<plat::sync::Mutex<Vec<u8>>>,
    log: Arc<plat::sync::Mutex<Vec<u32>>>,
    by: Arc<plat::sync::Mutex<Option<u64>>>,
    calls: Arc<plat::sync::Mutex<Vec<&'static str>>>,
    takes: Takes,
}

impl netio::Stream for WriteFor {
    fn read(&self, b: &mut [u8]) -> plat::net::NetResult<usize> {
        let said = core::mem::take(&mut *self.say.lock());
        if !said.is_empty() {
            b[..said.len()].copy_from_slice(&said);
            return Ok(said.len());
        }
        Err(plat::net::NetError::new(plat::net::NetErrorKind::TimedOut, 0))
    }
    fn write_all(&self, b: &[u8]) -> plat::net::NetResult<()> {
        let late = || Err(plat::net::NetError::new(plat::net::NetErrorKind::TimedOut, 0));
        self.calls.lock().push("write");
        match self.takes {
            Takes::All | Takes::Over => Ok(()),
            Takes::Late => {
                let by = self.by.lock().unwrap_or(0);
                plat::sleep_ms((by.saturating_sub(plat::time_us()) / 1000) as u32 + 50);
                Ok(())
            }
            Takes::Nothing => {
                let ms = self.log.lock().last().copied().unwrap_or(0);
                plat::sleep_ms(ms.min(8000));
                late()
            }
            Takes::Pause => {
                plat::sleep_ms(PAUSE_MS);
                self.wrote.lock().extend_from_slice(b);
                Ok(())
            }
            Takes::Held => {
                use core::sync::atomic::Ordering::SeqCst;
                self.gate.0.store(true, SeqCst);
                let t0 = plat::time_us();
                while !self.gate.1.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                    plat::sleep_ms(2);
                }
                self.wrote.lock().extend_from_slice(b);
                Ok(())
            }
            Takes::Slowly => {
                for _ in b {
                    if self.by.lock().is_some_and(|by| plat::time_us() >= by) {
                        return late();
                    }
                    plat::sleep_ms(50);
                }
                Ok(())
            }
        }
    }
    fn set_timeouts(&self, _: Option<u32>, write_ms: Option<u32>) {
        self.log.lock().push(write_ms.unwrap_or(u32::MAX));
    }
    fn set_write_deadline(&self, by: Option<u64>) {
        *self.by.lock() = by;
        if let (Takes::Over, Some(by)) = (self.takes, by) {
            plat::sleep_ms((by.saturating_sub(plat::time_us()) / 1000) as u32 + 50);
        }
    }
    fn shutdown(&self) {
        self.calls.lock().push("shutdown");
    }
}

/// a peer by a script: each read takes its time, whatever its timeout (as one whose thread is woken
/// late), then gives the bytes; past the script nothing comes.  It keeps what is written
struct LateReads(plat::sync::Mutex<alloc::collections::VecDeque<(u32, Vec<u8>)>>, Arc<plat::sync::Mutex<Vec<u8>>>);

impl netio::Stream for LateReads {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        let next = self.0.lock().pop_front();
        let Some((ms, b)) = next else {
            plat::sleep_ms(5);
            return Err(plat::net::NetError::new(plat::net::NetErrorKind::TimedOut, 0));
        };
        if ms > 0 {
            plat::sleep_ms(ms);
        }
        let n = b.len().min(buf.len());
        buf[..n].copy_from_slice(&b[..n]);
        Ok(n)
    }
    fn write_all(&self, b: &[u8]) -> plat::net::NetResult<()> {
        self.1.lock().extend_from_slice(b);
        Ok(())
    }
    fn set_timeouts(&self, _: Option<u32>, _: Option<u32>) {}
}

/// a TCP stream whose writes of 8 KiB and more (a body's pieces, not a preface or a head) stop
/// until `open`, saying so in `entered`: a write that surely blocks
struct Gate {
    tcp: plat::net::TcpStream,
    entered: Arc<core::sync::atomic::AtomicBool>,
    open: Arc<core::sync::atomic::AtomicBool>,
}

impl netio::Stream for Gate {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.tcp.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        if buf.len() >= 8 * 1024 {
            self.entered.store(true, core::sync::atomic::Ordering::Relaxed);
            while !self.open.load(core::sync::atomic::Ordering::Relaxed) {
                plat::sleep_ms(5);
            }
        }
        self.tcp.write_all(buf)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.tcp.set_read_timeout(read_ms);
        self.tcp.set_write_timeout(write_ms);
    }
    fn shutdown(&self) {
        let _ = self.tcp.shutdown_write();
    }
}
