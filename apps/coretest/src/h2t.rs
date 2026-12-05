// h2t -- checks of HTTP/2 without I/O: netpkt::h2's client and server through each other
// (requests and answers with bodies, content-length and trailers, 3 MB through windows the
// embedder opens, a head across CONTINUATIONs, GOAWAY), its refusals of a peer's frames made by
// hand (preface, frame size, windows, idle streams, malformed requests, too many streams, the
// HPACK bomb answered 431, Rapid Reset, MadeYouReset, CONTINUATION and PING floods), check_fields;
// and netpkt::hpack against RFC 7541's examples; netio's client and server over HTTP/2 (TLS with
// ALPN h2: bodies both ways, a streamed answer, HEAD, 204, 40 requests from 4 threads on one
// connection, a client of HTTP/1.1 only at the same server, h2c with prior knowledge, a new
// connection after the server's idle GOAWAY)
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
    h2_flow(t);
    h2_refusals(t);
    h2_floods(t);
    h2_fields(t);
    h2_netio(t);
}

/// the routes of the HTTP/2 tests and of --h2-serve: /proto (h1 or h2: netio's client sends
/// Connection over HTTP/1.1, HTTP/2 never carries it; curl sends none over either), /echo, /big
/// (2 MB), /stream (1 MiB in pieces), /empty (204)
pub(crate) fn handler(r: &netio::http::Request) -> netio::http::Response {
    use netio::http::{Body, Headers, Response};
    let proto = if r.headers.get("connection").is_some() { "h1" } else { "h2" };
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
    let ca = plat::arg_value("--ca").and_then(|f| plat::read_file(&f)).and_then(|b| netio::pem::decode_all(&String::from_utf8_lossy(&b), "CERTIFICATE").into_iter().next());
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
    for line in String::from_utf8_lossy(&text).lines() {
        if let Some(h) = line.strip_prefix("d ") {
            match d.decode(&hex(h.trim())) {
                Ok(f) => out.push_str(&format!("ok {}\n", f.iter().map(|x| format!("{}:{}", hexs(&x.name), hexs(&x.value))).collect::<Vec<_>>().join(","))),
                Err(err) => out.push_str(&format!("err {:?}\n", err)),
            }
        } else if let Some(l) = line.strip_prefix("e ") {
            let list: Vec<Field> = l.trim().split(',').filter(|x| !x.is_empty()).filter_map(|p| p.split_once(':')).map(|(n, v)| Field::new(&hex(n), &hex(v))).collect();
            let mut b = Vec::new();
            e.encode(&list, &mut b);
            out.push_str(&format!("{}\n", hexs(&b)));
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
    plain.stop();
}

/// both connections' bytes to each other until nothing more goes
fn pump(c: &mut Conn, s: &mut Conn, ce: &mut Vec<Event>, se: &mut Vec<Event>) {
    loop {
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

fn h2_flow(t: &mut T) {
    // 3 MB each way through windows the embedder opens as it takes the data
    let mut cfg = Config::default();
    cfg.auto_window = false;
    let (mut c, mut s) = (Conn::client(cfg.clone()), Conn::server(cfg));
    let (mut ce, mut se) = (Vec::new(), Vec::new());
    pump(&mut c, &mut s, &mut ce, &mut se);
    let id = c.request(&req("PUT", "/blob"), false).unwrap_or(0);
    let blob: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 / 3) as u8).collect();
    c.send(id, &blob);
    c.end(id);
    let mut got = Vec::new();
    for _ in 0..200 {
        pump(&mut c, &mut s, &mut ce, &mut se);
        let mut took = 0;
        for e in se.drain(..) {
            if let Event::Data { data, .. } = e {
                took += data.len();
                got.extend_from_slice(&data);
            }
        }
        if took == 0 && c.pending(id) == 0 {
            break;
        }
        s.consumed(id, took);
    }
    t.check(&format!("3 MB through windows opened as taken ({} bytes)", got.len()), got == blob);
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

fn h2_refusals(t: &mut T) {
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
    // ... while streams that end normally keep the budget full
    let mut s = raw_server(Config::default());
    let mut e = Encoder::new();
    let mut id = 1u32;
    for i in 0..600 {
        s.push(&fr(h2::HEADERS, h2::END_HEADERS | h2::END_STREAM, id, &block(&mut e, &req("GET", "/"))));
        let _ = s.take_events();
        if i % 2 == 0 {
            s.respond(id, &fields(&[(":status", "200")]), true);
        } else {
            s.push(&fr(h2::RST_STREAM, 0, id, &h2::CANCEL.to_be_bytes()));
        }
        id += 2;
    }
    t.check("half of 600 streams cancelled, half answered: the connection lives", !s.dead());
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
    t.check("a pseudo-header after a field", f(&[(":method", "GET"), ("accept", "*/*"), (":scheme", "https"), (":path", "/")], Kind::Request));
    t.check("no :path", f(&[(":method", "GET"), (":scheme", "https")], Kind::Request));
    t.check("a :path neither / nor * for OPTIONS", f(&[(":method", "GET"), (":scheme", "https"), (":path", "x")], Kind::Request));
    t.eq("OPTIONS *", h2::check_fields(&fields(&[(":method", "OPTIONS"), (":scheme", "https"), (":path", "*")]), Kind::Request), None);
    t.eq("CONNECT with :authority only", h2::check_fields(&fields(&[(":method", "CONNECT"), (":authority", "a:443")]), Kind::Request), None);
    t.check("CONNECT with :path", f(&[(":method", "CONNECT"), (":authority", "a:443"), (":path", "/")], Kind::Request));
    t.check("host against :authority", f(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/"), ("host", "b")], Kind::Request));
    t.check("te: gzip", f(&[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("te", "gzip")], Kind::Request));
    t.eq("te: trailers", h2::check_fields(&fields(&[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("te", "trailers")]), Kind::Request), None);
    t.check("a value with LF", f(&[(":status", "200"), ("x", "a\nb")], Kind::Response));
    t.check("a value with a space at its end", f(&[(":status", "200"), ("x", "a ")], Kind::Response));
    t.check(":status of two digits", f(&[(":status", "20")], Kind::Response));
    t.check(":method in a response", f(&[(":status", "200"), (":method", "GET")], Kind::Response));
    t.check("a pseudo-header in trailers", f(&[(":status", "200")], Kind::Trailers));
    t.check("a pseudo-header twice", f(&[(":method", "GET"), (":method", "GET"), (":scheme", "https"), (":path", "/")], Kind::Request));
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
            d.set_max_table(2000);
        }
    }
    t.check(&format!("encoder and decoder: 200 blocks, the tables the same, size updates on the way ({:?})", first_bad), ok && first_bad.is_none());
    // a secret: never indexed, not in the table, passed on so
    let (mut e, mut d) = (Encoder::new(), Decoder::new(DEFAULT_TABLE, 1 << 16));
    let mut out = Vec::new();
    e.encode(&[Field::secret(b"authorization", b"Bearer abc"), Field::secret(b"x-key", b"k")], &mut out);
    t.eq("a secret: a literal never indexed (0001)", out.first().map(|b| b & 0xf0), Some(0x10));
    t.eq("... read back as one", d.decode(&out).map(|f| f.iter().all(|x| x.never_index)), Ok(true));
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
    // the HPACK bomb: one entry of 4000 bytes named 1000 times in a block of 1001 bytes
    let mut d = Decoder::new(DEFAULT_TABLE, 16 * 1024);
    let mut block = Vec::new();
    let mut e = Encoder::new();
    e.encode(&[Field::new(b"x", &alloc::vec![b'b'; 900])], &mut block);
    t.eq("a large field taken in the table", d.decode(&block).map(|f| f.len()), Ok(1));
    let bomb = alloc::vec![0xbe; 1000];
    t.eq("1000 references to it: past the list's size, refused", d.decode(&bomb).err(), Some(HpackError::ListSize));
    t.eq("... and the table is still the peer's", d.decode(&[0xbe]).map(|f| f.first().map(|x| x.value.len())), Ok(Some(900)));
}
