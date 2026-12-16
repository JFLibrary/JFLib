// encrypted name servers: DNS over TLS (RFC 7858) and over HTTPS (RFC 8484)

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use plat::net::{NetError, NetErrorKind, NetResult, SocketAddr, TcpStream};
use plat::sync::Mutex;

use super::resolver::{framed_write, make_query, stream_reply, Answer, Reply};
use crate::client::{Client, HttpError, Pool};
use crate::http::{Body, Headers};
use crate::tls::{self, ClientConfig, Sessions, Trust};
use crate::url::Url;
use crate::Stream;

/// an encrypted name server
#[derive(Clone)]
#[non_exhaustive]
pub enum Server {
    /// DNS over TLS at `addr` (port 853 as a rule); `tls.server_name` is the name its
    /// certificate must carry (a DNS name or the IP address)
    Tls { addr: SocketAddr, tls: ClientConfig },
    /// DNS over HTTPS: POST to `url`; its host by dns::resolve, or at `addrs` when there are
    /// any (bootstrap addresses); `tls.server_name` the URL's host
    Https { url: Url, addrs: Vec<SocketAddr>, tls: ClientConfig },
}

impl fmt::Debug for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Server::Tls { addr, tls } => write!(f, "Tls({}, {})", addr, tls.server_name),
            Server::Https { url, addrs, .. } => write!(f, "Https({}, {:?})", url, addrs),
        }
    }
}

impl Server {
    /// DNS over TLS to `addr` whose certificate names `name`, checked against the system's CAs;
    /// sessions resumed
    pub fn tls(addr: SocketAddr, name: &str) -> Server {
        Server::Tls { addr, tls: ClientConfig { sessions: Some(Arc::new(Sessions::default())), ..ClientConfig::new(Trust::System(Vec::new()), name) } }
    }
    /// DNS over HTTPS to an https URL ("https://dns.example/dns-query"), the system's CAs; None
    /// when it is not one.  HTTP/2 when the server takes it (RFC 8484 5.2 recommends it; over TCP,
    /// Quad9's and Unbound's DNS over HTTPS take no HTTP/1.1), HTTP/1.1 otherwise
    pub fn https(url: &str) -> Option<Server> {
        let u = Url::parse(url).filter(Url::is_https)?;
        let tls = ClientConfig {
            alpn: vec![String::from("h2"), String::from("http/1.1")],
            sessions: Some(Arc::new(Sessions::default())),
            ..ClientConfig::new(Trust::System(Vec::new()), &u.host)
        };
        Some(Server::Https { url: u, addrs: Vec::new(), tls })
    }
    /// the same server at these addresses (DNS over HTTPS without a lookup of its host)
    pub fn at(self, addrs: Vec<SocketAddr>) -> Server {
        match self {
            Server::Https { url, tls, .. } => Server::Https { url, addrs, tls },
            s => s,
        }
    }
}

/// a server with what the resolver keeps for it: the TLS connection, the HTTPS client and pool
/// (and a client of the same settings that keeps no connection: a query asked again goes on a
/// new one)
pub(super) struct Up {
    server: Server,
    ms: u32,
    conn: Mutex<Option<Box<dyn Stream>>>,
    client: Option<Client>,
    fresh: Option<Client>,
}

/// a handshake that failed (a certificate refused, a protocol error)
fn tls_error(_: tls::TlsError) -> NetError {
    NetError::new(NetErrorKind::Other, 0)
}

impl Up {
    pub(super) fn new(server: Server, ms: u32) -> Up {
        let make = |pool: Arc<Pool>| match &server {
            Server::Https { tls, .. } => {
                let cfg = tls.clone();
                let mut c = Client::new()
                    .with_pool(pool)
                    .with_redirects(0)
                    .with_connector(Arc::new(move |_url: &Url, tcp: TcpStream| {
                        tls::connect(Box::new(tcp), cfg.clone()).map(|s| Box::new(s) as Box<dyn Stream>).map_err(|e| HttpError::Tls(format!("{}", e)))
                    }));
                c.connect_ms = ms;
                c.timeout_ms = ms;
                c.deadline_ms = ms.saturating_mul(2);
                c.max_body = 65_535;
                Some(c)
            }
            _ => None,
        };
        // per_host 0: no connection kept, each request on a new one
        let (client, fresh) = (make(Pool::new()), make(Pool::with_limits(0, 0, 0)));
        Up { server, ms, conn: Mutex::new(None), client, fresh }
    }

    /// one name and type
    pub(super) fn ask(&self, name: &str, rtype: u16, dnssec: bool) -> NetResult<Answer> {
        match &self.server {
            Server::Tls { addr, tls } => self.over_tls(addr, tls, name, rtype, dnssec),
            Server::Https { url, addrs, .. } => self.over_https(url, addrs, name, rtype, dnssec),
        }
    }

    fn over_tls(&self, addr: &SocketAddr, cfg: &ClientConfig, name: &str, rtype: u16, dnssec: bool) -> NetResult<Answer> {
        let q = make_query(u16::from_le_bytes(plat::random_bytes()), name, rtype, true, true, dnssec).ok_or(NetError::new(NetErrorKind::NotFound, 0))?;
        // another thread's query holds the kept connection: one of its own
        let mut own = None;
        let mut guard = self.conn.try_lock();
        let slot = match guard.as_deref_mut() {
            Some(s) => s,
            None => &mut own,
        };
        // a kept connection the server closed meanwhile: once more over a new one
        let kept = slot.is_some();
        for again in [false, true] {
            if again && !kept {
                break;
            }
            if slot.is_none() {
                let tcp = TcpStream::connect(addr, self.ms)?;
                Stream::set_timeouts(&tcp, Some(self.ms), Some(self.ms));
                *slot = Some(Box::new(tls::connect(Box::new(tcp), cfg.clone()).map_err(tls_error)?));
            }
            let Some(s) = slot.as_deref() else { break };
            s.set_timeouts(Some(self.ms), Some(self.ms));
            let r = if framed_write(s, &q) { stream_reply(s, &q) } else { None };
            match r {
                Some(r) => return Ok(r),
                None => *slot = None,
            }
        }
        Err(NetError::new(NetErrorKind::TimedOut, 0))
    }

    fn over_https(&self, url: &Url, addrs: &[SocketAddr], name: &str, rtype: u16, dnssec: bool) -> NetResult<Answer> {
        let (Some(client), Some(fresh)) = (&self.client, &self.fresh) else { return Err(NetError::new(NetErrorKind::Other, 0)) };
        // Server::Https can be built without Server::https: nothing goes out unencrypted
        if !url.is_https() {
            return Err(NetError::new(NetErrorKind::Other, 0));
        }
        // id 0: the answers of a cache in between stay the same (RFC 8484 4.1)
        let q = make_query(0, name, rtype, true, true, dnssec).ok_or(NetError::new(NetErrorKind::NotFound, 0))?;
        let mut h = Headers::new();
        h.set("Content-Type", "application/dns-message");
        h.set("Accept", "application/dns-message");
        let targets: Vec<Url> = if addrs.is_empty() {
            vec![url.clone()]
        } else {
            h.set("Host", &url.host_header());
            // a link-local address keeps its zone ("fe80::1%2"), which dns::resolve reads back
            addrs.iter().map(|a| Url { host: if a.scope != 0 { format!("{}%{}", a.ip, a.scope) } else { format!("{}", a.ip) }, port: a.port, ..url.clone() }).collect()
        };
        let mut last = NetError::new(NetErrorKind::TimedOut, 0);
        // a pooled connection the server closed meanwhile (HTTP/2 sees it only when the POST
        // fails on it), or a stream it refused (REFUSED_STREAM: the connection may still be
        // usable, and the pool would hand it out again): a DNS query is safe to ask again, once,
        // on a new connection of its own -- the pool and the client's rule for other POSTs stay
        // as they are
        let ask = |u: &Url| match client.request("POST", u, &h, &q) {
            Err(HttpError::Bad) | Err(HttpError::Net(NetError { kind: NetErrorKind::Reset | NetErrorKind::Eof, .. })) => fresh.request("POST", u, &h, &q),
            r => r,
        };
        for u in &targets {
            match ask(u) {
                Ok(resp) => {
                    let ctype = resp.headers.get("content-type").unwrap_or("");
                    let ok = resp.status == 200 && ctype.split(';').next().is_some_and(|t| t.trim().eq_ignore_ascii_case("application/dns-message"));
                    let Body::Bytes(body) = resp.body else { return Ok(Answer { reply: Reply::Bad, raw: Vec::new() }) };
                    if !ok {
                        return Ok(Answer { reply: Reply::Bad, raw: Vec::new() });
                    }
                    let reply = match super::read_reply(&body, &q) {
                        Reply::Truncated => Reply::Bad,
                        r => r,
                    };
                    return Ok(Answer { reply, raw: body });
                }
                Err(HttpError::Net(e)) => last = e,
                Err(_) => last = NetError::new(NetErrorKind::Refused, 0),
            }
        }
        Err(last)
    }
}
