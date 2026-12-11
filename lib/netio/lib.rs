// netio -- network protocols on top of plat::net
//
//   dns        host names to addresses (Linux: /etc/hosts, resolv.conf, UDP / TCP queries;
//              Windows: the system resolver); records of any type, a cache, DNS over TLS and
//              HTTPS, DNSSEC validation (Config::dnssec, Lookup::security)
//   dane       TLSA records (DNSSEC-secure) for a TLS server: lookup, trust -> Trust::Dane
//              (RFC 6698, 7671)
//   mdns       Multicast DNS and DNS-SD on the local link (RFC 6762, 6763): .local names,
//              browsing services, a Responder that registers its own (net.mdns)
//   url        Url::parse("https://host:9443/api?x=1"), percent_encode / percent_decode,
//              query_pairs
//   http       Request, Response, Body (bytes or a stream sent chunked), Headers, status texts;
//              the HTTP/1.1 wire format (bounded parsing, chunked transfer, keep-alive)
//   server     Server::start(addr, ServerConfig, handler): accept thread + worker pool; HTTP/2
//              when TLS agrees on h2 or a plain connection begins with its preface
//   client     Client::request(...): blocking, timeouts, size limits; Content-Encoding decoded,
//              redirects, cookies (netpkt::cookie), a connection pool, proxies; HTTP/2 when the
//              connector agrees on h2 (one connection an origin's requests share), h2c; HTTP/3
//              first with Client::quic
//   h2         HTTP/2 over a Stream on netpkt::h2: the client's shared connection, the server's
//              loop
//   quic       QUIC over UDP on netpkt::quic with this crate's TLS: Connection (a client's, with
//              its thread), Server (one socket, its connections by connection ID, Retry, Version
//              Negotiation, stateless resets); streams in calls that wait; migration, key updates,
//              resumption and 0-RTT
//   h3         HTTP/3 on netpkt::h3 over quic: H3Client (requests share a connection),
//              H3Server (requests through a server Handler)
//   proxy      HTTP proxies (absolute form, CONNECT tunnels), NO_PROXY, from the environment
//   tls        TLS 1.3 servers and clients (ChaCha20-Poly1305, AES-GCM; X25519MLKEM768,
//              X25519, P-256, P-384; Ed25519, ECDSA, RSA keys; SNI, ALPN, mutual auth;
//              resumption with tickets, 0-RTT where the server allows it, OCSP stapling) and the TLS 1.2
//              fallback for public servers: connect / accept -> TlsStream (a Stream)
//   x509 / der the crate jflib-x509 (re-exported): certificates (parse, build with any key,
//              verify chains) of a private CA and of the web PKI; PrivateKey (PKCS #8 ...);
//              OCSP responses and certificate requests
//   ocsp       a certificate's status from its CA's responder; the stapled responses of a TLS
//              server kept current (tls::Staples)
//   acme       certificates from an ACME CA (RFC 8555: Let's Encrypt, ...): accounts, orders,
//              http-01 / tls-alpn-01 / dns-01, renewal information, revocation
//   pem        PEM blocks
//   roots      the system's certificate authorities (Windows: CryptoAPI; Linux: the bundle)
//   ssh        SSH-2 client (curve25519, ssh-ed25519, chacha20-poly1305): run commands with
//              stdin; the server side of the transport for tests
//   trust      https to a server with its own CA: known CA, pinned fingerprint or trust on
//              first use (the presented CA comes back for the user's decision); https to
//              public servers with the system's CAs
//   smtp       sending mail: STARTTLS / TLS, AUTH PLAIN / LOGIN, UTF-8 messages
//   ws         WebSocket (RFC 6455): ws::Acceptor in a Server's handler (the upgrade, a thread
//              per connection), ws::connect for clients, the frame codec for untrusted bytes
//   Stream     what HTTP runs over (plat::net::TcpStream, tls::TlsStream)
//
// Everything is blocking with timeouts and size limits on every read; a malformed peer gets an
// error answer or a closed connection, never a panic.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod acme;
pub mod client;
pub mod dane;
pub mod dns;
pub mod h2;
pub mod quic;
pub mod h3;
pub mod http;
pub mod mdns;
pub mod ocsp;
pub mod pem;
pub mod proxy;
pub mod roots;
pub mod server;
pub mod smtp;
pub mod ssh;
pub mod tls;
pub mod trust;
pub mod url;
pub mod ws;

/// certificates and their DER: the crate jflib-x509, which netpkt uses as well (netio::x509 and
/// netio::der stay the paths they were)
pub use x509;
pub use x509::der;

pub use client::{Client, Fetched, HttpError, Part, Pool};
pub use proxy::Proxy;
pub use http::{Body, Headers, Request, Response};
pub use server::{Server, ServerConfig};
pub use url::Url;

use alloc::string::String;

use plat::net::{NetResult, TcpStream};

/// a byte stream HTTP runs over (shared between a reader and a writer: &self methods)
pub trait Stream: Send + Sync {
    /// up to buf.len() bytes; Ok(0) at the end
    fn read(&self, buf: &mut [u8]) -> NetResult<usize>;
    fn write_all(&self, buf: &[u8]) -> NetResult<()>;
    /// timeouts for the following reads / writes (None: block)
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>);
    /// when the following writes have ended (plat::time_us; None: no such end), beside the write
    /// timeout, which a write_all in many parts may begin again and again.  TCP, an SSH channel and TLS
    /// over them keep to it.  TimedOut says that not all of it went in time, not that nothing arrives: what
    /// the stream had taken by then may still go (TCP's send buffer; an SSH channel queues a write whole).
    /// The default does nothing: a stream of one's own without it has the write
    /// timeout alone, and nobody else can end its write_all, so a call with a deadline over it
    /// (Client::deadline_ms, h2::H2Client::new_by) may return after it, with TimedOut then
    fn set_write_deadline(&self, _by: Option<u64>) {}
    /// set_write_deadline's as it is now (the default, and a stream without one: None).  TLS begins with that
    /// of the stream it is put over: a stream of one's own that keeps a deadline and has write_all_by says it
    /// here too
    fn write_deadline(&self) -> Option<u64> {
        None
    }
    /// write_all with a deadline of its own in place of set_write_deadline's (which another thread may change
    /// meanwhile, for the writes after this one).  The default has set_write_deadline's as it is then
    fn write_all_by(&self, buf: &[u8], _by: Option<u64>) -> NetResult<()> {
        self.write_all(buf)
    }
    /// no more writes from this side
    fn shutdown(&self) {}
    /// whether bytes (or the end) can be read within `ms`
    fn wait_readable(&self, _ms: u32) -> bool {
        true
    }
    /// as much of buf as goes without waiting -> how much (0: nothing now); None: this stream cannot do
    /// that (the default).  TLS sends with it what a read has to answer (a KeyUpdate), so that a peer that
    /// takes nothing does not hold the read; over a stream without it such an answer goes with the next
    /// write
    fn write_now(&self, _buf: &[u8]) -> Option<NetResult<usize>> {
        None
    }
    /// after read gave Ok(0): whether the peer ended the stream in order.  TLS: only after its
    /// close_notify -- a TCP end without one may be an attacker cutting a body that runs to the
    /// end of the connection (HTTP without a length).  Plain streams: always
    fn end_is_clean(&self) -> bool {
        true
    }
    /// the protocol TLS agreed on (ALPN: "h2", "http/1.1"), None without TLS or without one
    fn alpn(&self) -> Option<String> {
        None
    }
}

impl Stream for TcpStream {
    fn read(&self, buf: &mut [u8]) -> NetResult<usize> {
        TcpStream::read(self, buf)
    }
    fn write_all(&self, buf: &[u8]) -> NetResult<()> {
        TcpStream::write_all(self, buf)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.set_read_timeout(read_ms);
        self.set_write_timeout(write_ms);
    }
    fn set_write_deadline(&self, by: Option<u64>) {
        TcpStream::set_write_deadline(self, by);
    }
    fn write_deadline(&self) -> Option<u64> {
        TcpStream::write_deadline(self)
    }
    fn write_all_by(&self, buf: &[u8], by: Option<u64>) -> NetResult<()> {
        TcpStream::write_all_by(self, buf, by)
    }
    fn shutdown(&self) {
        let _ = self.shutdown_write();
    }
    fn wait_readable(&self, ms: u32) -> bool {
        TcpStream::wait_readable(self, ms).unwrap_or(true)
    }
    fn write_now(&self, buf: &[u8]) -> Option<NetResult<usize>> {
        Some(TcpStream::write_now(self, buf))
    }
}
