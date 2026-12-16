// tls -- TLS 1.3 servers and clients, and TLS 1.2 towards public servers (RFC 8446, 5246)
//
//   Both sides: TLS 1.3 · ChaCha20-Poly1305, AES-128-GCM, AES-256-GCM · X25519MLKEM768
//   (post-quantum hybrid), X25519, P-256, P-384 · certificates and keys of Ed25519, ECDSA
//   (P-256 / P-384) and RSA (the web PKI or a CA of one's own) · mutual authentication ·
//   HelloRetryRequest · KeyUpdate · resumption with session tickets (psk_dhe_ke) · 0-RTT with
//   replay protection (opt-in) · OCSP stapling (status_request, RFC 6066 8 / RFC 8446 4.4.2.1).
//   Public servers (client side, Trust::System / Custom): also TLS 1.2 with ECDHE and AEAD suites.
//   Not here: external PSKs, psk_ke, TLS 1.2 resumption, renegotiation, OCSP or CRLs fetched by
//   the client itself.
//
//   connect(stream, ClientConfig) -> TlsStream     accept(stream, ServerConfig) -> TlsStream
//   TlsStream implements Stream (HTTP runs over it unchanged); peer_certs() after the handshake
//   Resumption: ServerConfig::tickets (Tickets: keys, lifetime), ClientConfig::sessions
//   (Sessions: a client's tickets per server); TlsStream::resumed()
//   0-RTT: ServerConfig::early_data (bytes; 0 = none), connect_early(stream, cfg, data) ->
//   (TlsStream, bytes taken), TlsStream::read_early (a server: data that may be a replay)
//   OCSP: ServerConfig::ocsp (Staples: the responses to staple, netio::ocsp::refresh fetches
//   them); ClientConfig::revocation (Revocation::Stapled by default: a stapled response is
//   checked, a revoked certificate refused); TlsStream::ocsp_response
//   Identity::new(chain, key) / Identity::from_pem(certs, key): a chain and its key (PrivateKey:
//   Ed25519, ECDSA, RSA; PKCS #8, SEC 1, PKCS #1)
//   Trust::Anchors(CAs) / Pinned(SHA-256 of the leaf) / Any (trust on first use: the caller
//   shows the fingerprint and pins it) / System(extra CAs) (the operating system's check, the
//   extra CAs under its policy) / Dane(TLSA records) (RFC 6698, 7671: crate::dane)
//
// conn.rs is the I/O-free core (feed bytes, take bytes); this file drives it over a Stream.

pub mod conn;
pub mod keysched;
pub mod kx;
pub mod record;
pub mod session;
pub mod staple;

use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use plat::net::{NetError, NetErrorKind, NetResult};
use plat::sync::{Condvar, Mutex};

use crate::x509::{Cert, PrivateKey};
use crate::Stream;

pub use conn::Conn;
pub use session::{ReplayCheck, Sessions, Tickets};
pub use staple::Staples;

/// a certificate chain (DER, leaf first) and the leaf's private key (Ed25519, ECDSA, RSA)
#[derive(Clone)]
pub struct Identity {
    pub chain: Vec<Vec<u8>>,
    pub key: PrivateKey,
}

impl Identity {
    /// a chain (DER, leaf first) and its key (an ed25519::Keypair or an x509::PrivateKey)
    pub fn new(chain: Vec<Vec<u8>>, key: impl Into<PrivateKey>) -> Identity {
        Identity { chain, key: key.into() }
    }

    /// from PEM: the certificates (leaf first, as a CA hands them out) and the key ("PRIVATE
    /// KEY", "EC PRIVATE KEY" or "RSA PRIVATE KEY"; not an encrypted one); the key must be the
    /// leaf's
    pub fn from_pem(certs: &str, key: &str) -> Result<Identity, String> {
        let chain = crate::pem::decode_all(certs, "CERTIFICATE");
        let leaf = chain.first().and_then(|c| Cert::parse(c)).ok_or_else(|| String::from("no certificate"))?;
        let der = ["PRIVATE KEY", "EC PRIVATE KEY", "RSA PRIVATE KEY"].iter().find_map(|l| crate::pem::decode(key, l));
        let Some(mut der) = der else {
            return Err(String::from(if key.contains("ENCRYPTED") { "an encrypted key (decrypt it first)" } else { "no private key" }));
        };
        let k = PrivateKey::from_der(&der);
        crypto::zeroize(&mut der);
        let k = k.ok_or_else(|| String::from("a private key of a kind not taken here"))?;
        if k.public_key() != leaf.key {
            return Err(String::from("the key is not the certificate's"));
        }
        Ok(Identity { chain, key: k })
    }
}

#[derive(Clone)]
#[non_exhaustive]
pub enum Trust {
    /// certificates issued by one of these CAs
    Anchors(Vec<Cert>),
    /// exactly these leaf certificates (SHA-256 of the DER)
    Pinned(Vec<[u8; 32]>),
    /// anything (only to read the fingerprint for a trust decision)
    Any,
    /// the operating system's certificate authorities, and these as well (a company CA): the
    /// system checks the chain (Windows CryptoAPI, Apple's Security framework with the stapled
    /// OCSP response; on Linux the distribution's bundle: crate::roots), these under its own
    /// policy (Windows with them as its roots where its own give no path, Apple as anchors
    /// beside its own; Linux where the bundle gives no path); the alert follows its reason
    /// (expired, revoked, another name or usage, unknown CA).  Allows TLS 1.2 and the public
    /// suites
    System(Vec<Cert>),
    /// a check the program brings (a PKI of its own, keys pinned by their SPKI, Certificate
    /// Transparency, the platform's verifier, a test peer); a client offers with it what it
    /// offers with System (TLS 1.2, the public suites)
    Custom(Verifier),
    /// DANE: the server's TLSA records, from a lookup DNSSEC found secure (crate::dane::lookup,
    /// dane::trust): DANE-EE the server's key itself, DANE-TA a CA of its chain, PKIX-TA /
    /// PKIX-EE with the system's check (crate::dane::check, RFC 7671); without a usable record
    /// the system's check alone.  Revocation and the stapled response count where the system's
    /// check decides, as with System, not for DANE-EE and DANE-TA.  Allows TLS 1.2 and the
    /// public suites, as System
    Dane(Vec<crate::dane::Tlsa>),
}

/// the check of Trust::Custom: the certificates the peer sent that could be read (leaf first),
/// the name the client asked for ("" for a client's certificate) and the time (Unix seconds) ->
/// Ok, or why they are refused (the handshake ends with bad_certificate)
pub type Verifier = Arc<dyn Fn(&[Cert], &str, i64) -> Result<(), String> + Send + Sync>;

/// a client's side: `ClientConfig { identity: Some(id), ..ClientConfig::new(trust, "host") }`
#[derive(Clone)]
pub struct ClientConfig {
    pub trust: Trust,
    pub identity: Option<Identity>,
    /// the name the certificate must carry (DNS name or IP address); may be empty only with
    /// Trust::Pinned / Trust::Any, which do not check it
    pub server_name: String,
    /// the application protocols to offer (ALPN, RFC 7301: "h2", "http/1.1", "acme-tls/1"),
    /// in order of preference; the server's choice is TlsStream::alpn.  An empty name or one
    /// over 255 bytes is left out, and the names after the first 8 KiB of them; none left: no
    /// ALPN offered
    pub alpn: Vec<String>,
    /// session tickets to resume with (TLS 1.3): the connection offers one of this server and
    /// keeps the ones it gets.  Several configs may share a cache: it keeps the tickets by
    /// server name, trust and client identity.  None: no resumption
    pub sessions: Option<Arc<Sessions>>,
    /// what a stapled OCSP response decides (with Trust::Anchors, System and Custom; a pinned
    /// certificate or Trust::Any asks for none)
    pub revocation: Revocation,
}

impl ClientConfig {
    /// this trust and server name; no client certificate, no ALPN, no resumption; stapled OCSP
    /// responses checked (Revocation::Stapled)
    pub fn new(trust: Trust, server_name: &str) -> ClientConfig {
        ClientConfig { trust, identity: None, server_name: String::from(server_name), alpn: Vec::new(), sessions: None, revocation: Revocation::Stapled }
    }
}

/// the OCSP response a client asks the server to staple (status_request): a usable one is
/// signed by the issuer of the server's certificate (in the chain or an anchor) or a responder
/// it named, about that certificate, and current (RFC 6960; x509::ocsp::check)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Revocation {
    /// none asked for
    Off,
    /// asked for and checked: a certificate a usable response calls revoked is refused
    /// (certificate_revoked); without a usable response the handshake goes on, unless the
    /// certificate must be stapled (RFC 7633, Cert::must_staple)
    Stapled,
    /// a usable response that says good is required (bad_certificate_status_response without one)
    Required,
}

/// what a ClientHello asks for: the program's ServerConfig::select picks the identity by it
#[derive(Clone, Debug)]
pub struct Hello {
    /// the name of server_name (SNI), lower case; empty: none
    pub server_name: String,
    /// the application protocols offered (ALPN), as the client sent them: byte strings
    /// (RFC 7301 3.1), b"h2", b"http/1.1"
    pub alpn: Vec<Vec<u8>>,
    /// the signature schemes the client takes (TLS code points)
    pub sig_algs: Vec<u16>,
}

/// ServerConfig::select: the identity for a ClientHello, or None for the configured ones
pub type Select = Arc<dyn Fn(&Hello) -> Option<Identity> + Send + Sync>;

/// a server's side: `ServerConfig { client_auth: Some(trust), ..ServerConfig::new(identity) }`
#[derive(Clone)]
pub struct ServerConfig {
    pub identity: Identity,
    /// more certificates (SNI: other names; or other key types for the same name, as an ECDSA
    /// and an RSA certificate): the server shows the first of these and then `identity` that
    /// names the server_name the client asked for and whose key makes a signature the client
    /// takes; without such one `identity`, or the first whose key fits when its key does not
    pub identities: Vec<Identity>,
    /// a choice of the program's own, asked before the lists (certificates renewed while the
    /// server runs, ACME's tls-alpn-01 challenge); None from it: the lists decide
    pub select: Option<Select>,
    /// ask for a client certificate trusted like this
    pub client_auth: Option<Trust>,
    /// a client without a certificate is accepted too (one that sends one must pass the
    /// check); for a port that consoles and agents share
    pub client_auth_optional: bool,
    /// the application protocols the server speaks (ALPN), in its order of preference; a
    /// client that offers protocols, none of them these, is refused (no_application_protocol,
    /// RFC 7301 3.2).  Empty: ALPN is not answered.  "acme-tls/1" (RFC 8737, acme::TlsAlpn01)
    /// counts only for a client that offers it alone
    pub alpn: Vec<String>,
    /// session tickets (TLS 1.3 resumption): sent after each handshake and taken back for a
    /// handshake without certificates.  A resumed connection keeps the client certificates of
    /// its first handshake (peer_certs) for up to 7 days, while the same client_auth trust asks
    /// for them and takes them again (each resumption checks them).  None: no tickets
    pub tickets: Option<Arc<Tickets>>,
    /// 0-RTT (needs tickets): the most bytes of early data a client may send with a ticket; 0
    /// (the default): none.  In QUIC any other value turns it on and is no limit in bytes (its tickets say
    /// 0xffffffff, RFC 9001 4.6.1; QUIC's flow control bounds the data).  A ticket that allows more than the server takes now is resumed
    /// without 0-RTT.  Early data can be replayed by an attacker (RFC 8446 8, E.5): the
    /// server takes it only from a ClientHello within 10 seconds of the ticket's age and the
    /// first time it comes (Tickets::replay_check), and over TCP keeps it apart (TlsStream::read_early)
    /// and hands it to read() only once the handshake is done; with 0-RTT taken, accept returns
    /// after the server's flight, before the client's Finished.  In QUIC early data comes in the streams
    /// like the rest (Stats::early_bytes counts it): h3::H3Server hands a request that came in 0-RTT to
    /// its handler with no mark, so a server that takes 0-RTT does only what may be done twice on any
    /// request.  The register of what came is the process's own unless Tickets::replay_check gives a shared
    /// one: servers that share tickets without it take the same early data once each
    pub early_data: u32,
    /// the OCSP responses to staple for the certificates shown, to clients that ask for one
    /// (netio::ocsp::refresh keeps them current).  None: no stapling
    pub ocsp: Option<Arc<Staples>>,
}

impl ServerConfig {
    /// this identity; no client certificates, no ALPN, no tickets
    pub fn new(identity: Identity) -> ServerConfig {
        ServerConfig {
            identity,
            identities: Vec::new(),
            select: None,
            client_auth: None,
            client_auth_optional: false,
            alpn: Vec::new(),
            tickets: None,
            early_data: 0,
            ocsp: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TlsError {
    /// we ended the connection with this alert
    Alert(u8, &'static str),
    /// the peer ended it with this alert
    PeerAlert(u8),
    Net(NetError),
    Closed,
}

impl core::fmt::Display for TlsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            TlsError::Alert(a, why) => write!(f, "{} (alert {})", why, a),
            TlsError::PeerAlert(a) => write!(f, "{} (von der Gegenseite)", alert_name(*a)),
            TlsError::Net(e) => write!(f, "{}", e),
            TlsError::Closed => f.write_str("Verbindung geschlossen"),
        }
    }
}

pub fn alert_name(a: u8) -> String {
    String::from(match a {
        conn::AL_HANDSHAKE_FAILURE => "Handshake abgelehnt",
        conn::AL_BAD_CERTIFICATE => "Zertifikat abgelehnt",
        conn::AL_UNKNOWN_CA => "unbekannte Zertifizierungsstelle",
        conn::AL_CERTIFICATE_EXPIRED => "Zertifikat abgelaufen",
        conn::AL_CERTIFICATE_REQUIRED => "Client-Zertifikat erforderlich",
        conn::AL_DECRYPT_ERROR => "Prüfsumme falsch",
        conn::AL_PROTOCOL_VERSION => "TLS-Version nicht unterstützt",
        conn::AL_NO_APPLICATION_PROTOCOL => "kein gemeinsames Anwendungsprotokoll (ALPN)",
        _ => return format!("TLS-Alert {}", a),
    })
}

fn to_net(e: TlsError) -> NetError {
    match e {
        TlsError::Net(n) => n,
        _ => NetError::new(NetErrorKind::Reset, 0),
    }
}

/// how long a read waits for bytes at a time while an answer of its side waits for a writer to leave
const OWED_TURN_MS: u32 = 20;

/// what a read offers the transport at a time of what it sends without waiting
const NOW_PIECE: usize = 16 * 1024;

/// the longest a connection's last word (end_dying) waits for a transport that cannot write without waiting
const LAST_WORD_MS: u32 = 1000;

/// TLS over a stream
pub struct TlsStream {
    inner: Box<dyn Stream>,
    conn: Mutex<Conn>,
    /// a write of inner ended (Conn::writing): who waits to write, or for its records to have
    /// gone, looks again
    wrote: Condvar,
    /// a write of inner failed: the stream is broken for every writer (records may have gone
    /// in part, nothing is written again)
    werr: Mutex<Option<NetError>>,
    last_error: Mutex<Option<TlsError>>,
    /// the read timeout of set_timeouts (u32::MAX: none): records that carry no data (empty
    /// ones, KeyUpdates) end a read with TimedOut after it, as silence would
    read_ms: core::sync::atomic::AtomicU32,
    /// the write timeout of set_timeouts (u32::MAX: none), kept when a read shortens inner's
    /// read timeout
    write_ms: core::sync::atomic::AtomicU32,
    /// set_write_deadline, inner's too (the two change together, under this lock): a write that begins
    /// after it seals nothing, one that waits for another thread's write gives up at it.  At first the one
    /// inner came with
    write_by: Mutex<Option<u64>>,
    /// the read timeout inner has now (u32::MAX: none)
    inner_read_ms: core::sync::atomic::AtomicU32,
    /// inner cannot write without waiting (Stream::write_now said so): reads send nothing
    no_now: core::sync::atomic::AtomicBool,
    /// end_dying writes the last word with timeouts of its own on inner: nobody else sets them meanwhile
    /// (looked at and inner's timeouts set with this lock held, end_dying's too)
    last_word: Mutex<bool>,
}

/// a thread in the transport's write (Conn::writing).  One that leaves it by a panic the program catches
/// (panic = "unwind") gives the turn back all the same: how much went is not known, so the stream is
/// broken, what is sealed goes nowhere, and those who wait are woken to learn it; the transport's end a
/// read left to it (Conn::dying) comes then
struct Writing<'a> {
    s: &'a TlsStream,
    upto: Option<u64>,
    over: bool,
}

impl Drop for Writing<'_> {
    fn drop(&mut self) {
        if self.over {
            return;
        }
        let ends = {
            let mut c = self.s.conn.lock();
            *self.s.werr.lock() = Some(NetError::new(NetErrorKind::Other, 0));
            c.discard_out();
            c.writing = false;
            if let Some(end) = self.upto {
                c.writer_done(end);
            }
            self.s.wrote.notify_all();
            // (the transport's end a read left to this call: nothing more goes, nobody else would do it)
            core::mem::take(&mut c.dying)
        };
        if ends {
            self.s.inner.shutdown();
        }
    }
}

impl TlsStream {
    fn new(inner: Box<dyn Stream>, conn: Conn) -> TlsStream {
        let none = || core::sync::atomic::AtomicU32::new(u32::MAX);
        let by = inner.write_deadline();
        TlsStream { inner, conn: Mutex::new(conn), wrote: Condvar::new(), werr: Mutex::new(None), last_error: Mutex::new(None), read_ms: none(), write_ms: none(), write_by: Mutex::new(by), inner_read_ms: none(), no_now: core::sync::atomic::AtomicBool::new(false), last_word: Mutex::new(false) }
    }

    /// Before the next read of inner in a read with a timeout (read_ms, begun at t0): past it,
    /// TimedOut; otherwise the time it has left, as long as the wait for bytes and as inner's read
    /// timeout (for a stream whose wait_readable does not wait).  Records without data, or a
    /// record that comes in pieces, then do not keep a read going past its timeout
    fn before_inner_read(&self, t0: u64, read_ms: u32) -> NetResult<()> {
        use core::sync::atomic::Ordering::Relaxed;
        if read_ms == u32::MAX {
            return Ok(());
        }
        let spent = plat::time_us().saturating_sub(t0) / 1000;
        if spent >= read_ms as u64 {
            return Err(NetError::new(NetErrorKind::TimedOut, 0));
        }
        let rest = (read_ms as u64 - spent) as u32;
        if self.inner_read_ms.swap(rest, Relaxed) != rest {
            let last = self.last_word.lock();
            if !*last {
                let w = self.write_ms.load(Relaxed);
                self.inner.set_timeouts(Some(rest), (w != u32::MAX).then_some(w));
            }
        }
        if !self.inner.wait_readable(rest) {
            return Err(NetError::new(NetErrorKind::TimedOut, 0));
        }
        Ok(())
    }

    /// (tests) send an application data record without data
    #[doc(hidden)]
    pub fn test_send_empty_record(&self) -> NetResult<()> {
        self.conn.lock().write_empty().map_err(to_net)?;
        self.flush().map_err(to_net)
    }

    /// (tests) a KeyUpdate of our own, `request`: the peer's keys too
    #[doc(hidden)]
    pub fn test_key_update(&self, request: bool) -> NetResult<()> {
        self.conn.lock().test_key_update(request).map_err(to_net)?;
        self.flush().map_err(to_net)
    }

    /// (tests) from here on this connection closes by TLS 1.2's rules
    #[doc(hidden)]
    pub fn test_close_as_v12(&self) {
        self.conn.lock().test_close_as_v12();
    }

    /// (tests) as a read that takes a KeyUpdate and seals the answer: owed, not sent yet
    #[doc(hidden)]
    pub fn test_read_seal(&self) -> NetResult<()> {
        let mut c = self.conn.lock();
        let before = c.unsent();
        c.test_key_update(false).map_err(to_net)?;
        c.owe(before);
        Ok(())
    }

    /// (tests) as a write before its flush: `data` sealed, not sent yet
    #[doc(hidden)]
    pub fn test_write_seal(&self, data: &[u8]) -> NetResult<()> {
        self.conn.lock().write_plain(data).map_err(to_net)
    }

    /// (tests) what a reader sends after its read (try_flush: the owed bytes at the front)
    #[doc(hidden)]
    pub fn test_read_flush(&self) -> NetResult<()> {
        self.try_flush().map_err(to_net)
    }

    /// (tests) the bytes sealed and not sent yet
    #[doc(hidden)]
    pub fn test_unsent(&self) -> usize {
        self.conn.lock().unsent()
    }

    /// (tests) the peer's KeyUpdates this side took since the last application data
    #[doc(hidden)]
    pub fn test_key_updates(&self) -> u32 {
        self.conn.lock().test_key_updates()
    }

    /// (tests) as it is now, None while the connection is locked (a test that holds the transport's write
    /// must not wait for a lock that write may hold): the bytes sealed and not sent, whether a read
    /// sealed some of them (a KeyUpdate's answer), the threads that wait for the write to end
    #[doc(hidden)]
    pub fn test_now(&self) -> Option<(usize, bool, usize)> {
        let c = self.conn.try_lock()?;
        Some((c.unsent(), c.owed.is_some() && c.unsent() > 0, c.waiting))
    }

    /// a writer's records sealed -> where they end (its result is theirs, not that of records sealed
    /// after them); `by`: its write deadline
    fn seal(&self, data: &[u8], by: Option<u64>) -> NetResult<u64> {
        let mut c = self.conn.lock();
        // the stream broke on a write before (looked at with the connection locked, under which an
        // error is noted): nothing more is sealed
        if let Some(e) = self.werr.lock().clone() {
            return Err(e);
        }
        // past the write deadline nothing is sealed either (and no record number used): the
        // transport would take none of it, which is an error of the stream's for good, while a write
        // that has not begun leaves it whole
        if by.is_some_and(|by| plat::time_us() >= by) {
            return Err(NetError::new(NetErrorKind::TimedOut, 0));
        }
        c.write_plain(data).map_err(to_net)?;
        Ok(c.writer_sealed())
    }

    /// (tests) the two steps of a write apart: its records sealed -> where they end, then sent (by the
    /// deadline that is set then; the writers after it and a flush wait for that)
    #[doc(hidden)]
    pub fn test_seal(&self, data: &[u8]) -> NetResult<u64> {
        let by = *self.write_by.lock();
        self.seal(data, by)
    }

    #[doc(hidden)]
    pub fn test_send(&self, end: u64) -> NetResult<()> {
        // (copied first: the guard would live as long as the call)
        let by = *self.write_by.lock();
        self.send_out(false, Some(end), by).map_err(to_net)
    }

    /// sends what the connection has sealed
    fn flush(&self) -> Result<(), TlsError> {
        let by = *self.write_by.lock();
        self.send_out(false, None, by)
    }

    /// after a read that sealed something (a KeyUpdate's answer, an alert): owed to the peer,
    /// sent now unless another thread is writing -- a reader never waits on a writer that
    /// blocks (its deadline would pass), and that writer leaves once its own records went; a read
    /// sends it then (owed_turn), or the next write or the end of the stream does, still in order.
    /// (A KeyUpdate's answer has to go before the next application data alone, RFC 8446 4.6.3.)  Only
    /// what the transport takes at once (Stream::write_now), perhaps a part of a record: the rest stays
    /// where it is, at the front, and goes before all else -- a read does not wait for a peer that takes
    /// nothing
    fn try_flush(&self) -> Result<(), TlsError> {
        self.send_out(true, None, None)
    }

    /// Before a read of inner: what reads sealed while a writer wrote goes now if that one left; while
    /// it has not, bytes are waited for in short turns, so it goes soon after -> false: none came in
    /// this turn (look again).  (A stream of inner whose wait_readable does not wait: with its next
    /// bytes; one without write_now: with the next write)
    fn owed_turn(&self, t0: u64, read_ms: u32) -> NetResult<bool> {
        let no_now = || self.no_now.load(core::sync::atomic::Ordering::Relaxed);
        if no_now() || !self.conn.lock().owing() {
            return Ok(true);
        }
        let spent = plat::time_us().saturating_sub(t0) / 1000;
        if read_ms != u32::MAX && spent >= read_ms as u64 {
            return Err(NetError::new(NetErrorKind::TimedOut, 0));
        }
        let _ = self.try_flush();
        if no_now() || !self.conn.lock().owing() {
            return Ok(true);
        }
        // (the time once more: the try may have taken some)
        let spent = plat::time_us().saturating_sub(t0) / 1000;
        if read_ms != u32::MAX && spent >= read_ms as u64 {
            return Err(NetError::new(NetErrorKind::TimedOut, 0));
        }
        let rest = if read_ms == u32::MAX { OWED_TURN_MS } else { OWED_TURN_MS.min((read_ms as u64 - spent) as u32) };
        Ok(self.inner.wait_readable(rest))
    }

    /// One thread writes at a time (Conn::writing, looked at and set with the connection locked,
    /// so records leave in the order of their sequence numbers), and after each write it looks
    /// again: a flush (`upto` None) sends what is no writer's until nothing is sealed; a reader only what
    /// reads sealed (a writer's records are that writer's to send, and what is owed behind them waits for
    /// those -- the reader neither reorders records nor waits on a writer's).
    /// A writer, whose records end at `upto`, sends them itself, with what is sealed before them and no
    /// writer's, once it is its turn (those who sealed before it come to send theirs: write_all does nothing
    /// between the two), and is done then.  So each call has the deadline of its own thread, and a
    /// transport that stalls on one writer's holds that one and those behind it, not one whose records
    /// are through -- nor does what is owed behind the last writer's hold that one (a read's to send,
    /// owed_turn).  A failed write breaks the stream for every writer (werr): what is sealed then
    /// goes nowhere, nothing more is; a writer whose records went before succeeds all the same.
    /// So does a writer whose records have not gone by its write deadline (`by`, as it was when it
    /// sealed them), waiting for its turn or with it come after that: its records cannot be taken out of
    /// their sequence, and nobody sends them in its place.  (What a call that timed out gave the transport
    /// may still arrive, as Stream::set_write_deadline says.)
    /// A connection a read ended (Conn::dying): whoever leaves last ends the transport (end_dying).
    fn send_out(&self, reader: bool, upto: Option<u64>, by: Option<u64>) -> Result<(), TlsError> {
        // (its own deadline, as it was sealed with: another thread may change the stream's meanwhile)
        self.send_with(reader, upto, by, false, &|out| self.inner.write_all_by(out, by))
    }

    /// send_out, a writer's and a flush's call to the transport by `write`; a flush that `hands over` does not
    /// wait for another thread's call: that one is to end the transport as it leaves (Conn::dying)
    fn send_with(&self, reader: bool, upto: Option<u64>, by: Option<u64>, hands_over: bool, write: &dyn Fn(&[u8]) -> NetResult<()>) -> Result<(), TlsError> {
        let mut c = self.conn.lock();
        let r = loop {
            if upto.is_some_and(|end| c.sent_ok() >= end) {
                break Ok(());
            }
            // (before the look whether anything is left: a flush whose own write failed has nothing left
            // either, and is no success -- the handshake's last one least of all)
            if let Some(e) = self.werr.lock().clone() {
                c.discard_out();
                break Err(TlsError::Net(e));
            }
            // a read found the connection over while writers' records wait (Conn::dying): none of them goes, nor
            // what is sealed behind them -- after a fatal error nothing more (RFC 8446 6.2), after a TLS 1.2
            // peer's close_notify its pending writes are discarded (RFC 5246 7.2.1), and the last word cannot
            // skip their record numbers.  A call under way ends as it ends
            if c.dying && !c.writing && !hands_over {
                *self.werr.lock() = Some(to_net(TlsError::Closed));
                c.discard_out();
                self.wrote.notify_all();
                continue;
            }
            if c.unsent() == 0 && upto.is_none() && !c.writing {
                break Ok(());
            }
            let left_ms = by.map(|by| by.saturating_sub(plat::time_us()).div_ceil(1000).min(u32::MAX as u64) as u32);
            if left_ms == Some(0) {
                *self.werr.lock() = Some(NetError::new(NetErrorKind::TimedOut, 0));
                c.discard_out();
                self.wrote.notify_all();
                break Err(TlsError::Net(NetError::new(NetErrorKind::TimedOut, 0)));
            }
            // another thread's call, or (not for a reader) another writer's turn, who comes to send
            let next = c.next_writer();
            if c.writing || !reader && next.is_some() && next != upto {
                if reader {
                    break Ok(());
                }
                if hands_over && c.writing {
                    c.dying = true;
                    break Ok(());
                }
                c.waiting += 1;
                c = self.wrote.wait_timeout(c, left_ms).0;
                c.waiting -= 1;
                continue;
            }
            let take = match next {
                Some(end) if !reader => ((end - c.taken()) as usize).min(c.unsent()),
                _ if reader && c.writer_to_come() => c.owed.filter(|o| o.0 == 0).map_or(0, |o| o.1),
                _ => c.unsent(),
            };
            if take == 0 {
                break Ok(());
            }
            if reader {
                // what goes at once, a piece at a time (a copy, made again for each try); the bytes leave the
                // queue by what the transport took of them
                let (out, start) = (c.peek_front(take.min(NOW_PIECE)), c.taken());
                c.writing = true;
                drop(c);
                let mut held = Writing { s: self, upto, over: false };
                let r = self.inner.write_now(&out);
                held.over = true;
                c = self.conn.lock();
                c.peeked();
                c.writing = false;
                self.wrote.notify_all();
                match r {
                    None => {
                        self.no_now.store(true, core::sync::atomic::Ordering::Relaxed);
                        break Ok(());
                    }
                    Some(Ok(n)) => {
                        let n = n.min(out.len());
                        c.take_front(n);
                        c.note_sent(start + n as u64);
                        if n < out.len() {
                            break Ok(());
                        }
                    }
                    Some(Err(e)) => {
                        *self.werr.lock() = Some(e);
                        c.discard_out();
                    }
                }
                continue;
            }
            let out = c.take_front(take);
            let end = c.taken();
            c.writing = true;
            drop(c);
            let mut held = Writing { s: self, upto, over: false };
            let r = write(&out);
            held.over = true;
            c = self.conn.lock();
            c.writing = false;
            match r {
                Ok(()) => c.note_sent(end),
                // what was sealed meanwhile goes nowhere either, whoever looks next
                Err(e) => {
                    *self.werr.lock() = Some(e);
                    c.discard_out();
                }
            }
            self.wrote.notify_all();
        };
        if let Some(end) = upto {
            c.writer_done(end);
        }
        let last = !c.writing && !c.writer_to_come() && core::mem::take(&mut c.dying);
        drop(c);
        if last {
            self.end_dying(by);
        }
        r
    }

    /// a connection's last word -- a fatal error's alert (RFC 8446 6.2), the answer to a TLS 1.2 peer's
    /// close_notify (RFC 5246 7.2.1) -- then the transport's end, by the read that ended it or the writer
    /// that was in its way and leaves last, also where the program only keeps the stream then.  The word
    /// goes if the transport has room for it: a peer that takes nothing gets the end alone.  A transport
    /// without write_now is written to, for LAST_WORD_MS at most, no longer than `by` (the end of the
    /// read or write that does it, a millisecond at least) and than its write timeout and deadline: a byte
    /// at a time, each with the time that is left as its timeout, so that the whole ends by then also over
    /// one that knows no deadline and whose timeout begins again with each part it takes -- unless another
    /// thread's call is under way: that one ends the transport as it leaves, this one does not wait for it.
    /// Then the transport's end (end_transport)
    fn end_dying(&self, by: Option<u64>) {
        use core::sync::atomic::Ordering::Relaxed;
        let _ = self.try_flush();
        if self.no_now.load(Relaxed) {
            let (now, set) = (plat::time_us(), *self.write_by.lock());
            let most = now + self.write_ms.load(Relaxed).clamp(1, LAST_WORD_MS) as u64 * 1000;
            let end = [by.map(|by| by.max(now + 1000)), set].into_iter().flatten().fold(most, u64::min);
            let _ = self.send_with(false, None, Some(end), true, &|out| {
                out.chunks(1).try_for_each(|b| {
                    // (the last timeouts inner gets: another thread's would lift the limit; the time left is
                    // reckoned with the lock, which such a thread may have held a while)
                    let mut last = self.last_word.lock();
                    *last = true;
                    let left = end.saturating_sub(plat::time_us());
                    if left == 0 {
                        return Err(NetError::new(NetErrorKind::TimedOut, 0));
                    }
                    let ms = Some(left.div_ceil(1000) as u32);
                    self.inner.set_timeouts(ms, ms);
                    drop(last);
                    self.inner.write_all_by(b, Some(end))
                })
            });
        }
        self.end_transport();
    }

    /// the transport's end, by end_dying or shutdown: where another thread's call is under way then (a
    /// writer's own, a shutdown's flush that took the word), that one ends it as it leaves, this one does
    /// not wait for it nor cut it short; otherwise no call begins after the end
    fn end_transport(&self) {
        {
            let mut c = self.conn.lock();
            if c.writing {
                c.dying = true;
                return;
            }
            self.werr.lock().get_or_insert(to_net(TlsError::Closed));
            c.discard_out();
        }
        self.inner.shutdown();
    }

    /// (tests) the transport's end as a read that ended the connection does it
    #[doc(hidden)]
    pub fn test_end(&self) {
        self.end_dying(None);
    }

    /// run until the handshake is done
    fn handshake(&self) -> Result<(), TlsError> {
        let mut buf = alloc::vec![0u8; 16 * 1024 + 512];
        // the stream's timeout counts each read: a peer sending a byte at a time must not hold
        // the connection (a server worker) forever
        let deadline = plat::time_us() + 60_000_000;
        loop {
            self.flush()?;
            {
                let c = self.conn.lock();
                if c.ready() {
                    return Ok(());
                }
                if c.closed() {
                    return Err(TlsError::Closed);
                }
            }
            if plat::time_us() > deadline {
                return Err(TlsError::Net(NetError::new(NetErrorKind::TimedOut, 0)));
            }
            let n = self.inner.read(&mut buf).map_err(TlsError::Net)?;
            if n == 0 {
                return Err(TlsError::Closed);
            }
            let r = self.conn.lock().feed(&buf[..n]);
            if let Err(e) = r {
                let _ = self.flush();
                return Err(e);
            }
        }
    }

    /// the peer's certificate chain (leaf first)
    pub fn peer_certs(&self) -> Vec<Cert> {
        Vec::from(self.conn.lock().peer_certs())
    }

    pub fn last_error(&self) -> Option<TlsError> {
        *self.last_error.lock()
    }

    /// "TLS 1.3" / "TLS 1.2" and the cipher suite number
    pub fn version(&self) -> (&'static str, u16) {
        let c = self.conn.lock();
        (c.version(), c.suite())
    }

    /// the key exchange group (kx: X25519_MLKEM768, X25519, SECP256R1 ...)
    pub fn group(&self) -> u16 {
        self.conn.lock().group()
    }

    /// the application protocol both sides agreed on (ALPN), if any
    pub fn alpn(&self) -> Option<String> {
        self.conn.lock().alpn().map(String::from)
    }

    /// a server: the name the client asked for (SNI, lower case; empty: none)
    pub fn server_name(&self) -> String {
        String::from(self.conn.lock().server_name())
    }

    /// the handshake resumed a session (a ticket instead of certificates)
    pub fn resumed(&self) -> bool {
        self.conn.lock().resumed()
    }

    /// a client: the OCSP response the server stapled for its certificate (DER), when it sent
    /// one; whether it was usable decided ClientConfig::revocation
    pub fn ocsp_response(&self) -> Option<Vec<u8>> {
        self.conn.lock().ocsp_response().map(Vec::from)
    }

    /// a server that took 0-RTT: the client's early data as it comes, before the handshake is
    /// done; Ok(0) at its end (or when none was taken).  An attacker may have replayed it
    /// (RFC 8446 8): act on it only where twice does no harm (RFC 8470).  What is not read here
    /// comes first from read() once the handshake is done
    pub fn read_early(&self, buf: &mut [u8]) -> NetResult<usize> {
        let mut raw = alloc::vec![0u8; 16 * 1024 + 512];
        let t0 = plat::time_us();
        let read_ms = self.read_ms.load(core::sync::atomic::Ordering::Relaxed);
        loop {
            {
                let mut c = self.conn.lock();
                if c.has_early() {
                    return Ok(c.read_early(buf));
                }
                if !c.in_early() || c.closed() {
                    return Ok(0);
                }
            }
            // records without data (empty ones) do not keep it going past the timeout, as read
            self.before_inner_read(t0, read_ms)?;
            let n = self.inner.read(&mut raw)?;
            if n == 0 {
                return Ok(0);
            }
            let r = self.conn.lock().feed(&raw[..n]);
            let _ = self.flush();
            if let Err(e) = r {
                *self.last_error.lock() = Some(e);
                return Err(to_net(e));
            }
        }
    }
}

/// client side: handshake over `inner`
pub fn connect(inner: Box<dyn Stream>, cfg: ClientConfig) -> Result<TlsStream, TlsError> {
    let s = TlsStream::new(inner, Conn::client(cfg));
    s.handshake()?;
    Ok(s)
}

/// client side with 0-RTT: `early` goes right after the ClientHello when a ticket of
/// cfg.sessions allows early data (as much as the ticket takes).  -> the stream and the bytes of
/// `early` the server took: 0 when none went (no such ticket) or the server refused them; the
/// caller sends the rest with write_all, if it still applies (TlsStream::alpn may differ: RFC
/// 8446 4.2.10).  Early data can be replayed by an attacker: only for requests that do no harm
/// twice
pub fn connect_early(inner: Box<dyn Stream>, cfg: ClientConfig, early: &[u8]) -> Result<(TlsStream, usize), TlsError> {
    let s = TlsStream::new(inner, Conn::client_early(cfg, early));
    s.handshake()?;
    let n = s.conn.lock().early_taken();
    Ok((s, n))
}

/// server side: handshake over `inner`
pub fn accept(inner: Box<dyn Stream>, cfg: ServerConfig) -> Result<TlsStream, TlsError> {
    let s = TlsStream::new(inner, Conn::server(cfg));
    s.handshake()?;
    Ok(s)
}

impl Stream for TlsStream {
    fn read(&self, buf: &mut [u8]) -> NetResult<usize> {
        let mut raw = alloc::vec![0u8; 16 * 1024 + 512];
        let t0 = plat::time_us();
        let read_ms = self.read_ms.load(core::sync::atomic::Ordering::Relaxed);
        loop {
            {
                let mut c = self.conn.lock();
                if c.has_plain() {
                    return Ok(c.read_plain(buf));
                }
                if c.closed() {
                    return Ok(0);
                }
            }
            if !self.owed_turn(t0, read_ms)? {
                continue;
            }
            // records without data, or a record that comes in pieces, do not keep a read going
            // past the timeout: the next bytes are waited for only as long as it has left
            self.before_inner_read(t0, read_ms)?;
            let n = self.inner.read(&mut raw)?;
            if n == 0 {
                return Ok(0);
            }
            let (r, ends) = {
                let mut c = self.conn.lock();
                let (before, was) = (c.unsent(), c.over());
                let r = c.feed(&raw[..n]);
                // what the read sealed is owed (marked with the connection locked: see send_out)
                c.owe(before);
                // the records were wrong, or a TLS 1.2 peer closed the connection (this side with it): it
                // ends, here unless a writer is in the way (it does it as it leaves: this read does not
                // wait on it).  A TLS 1.3 peer's close_notify ends its side alone (RFC 8446 6.1), and a
                // connection this side closed before (its shutdown: what was sealed goes, close_notify last)
                // is that shutdown's to end
                let over = !was && (r.is_err() || c.over());
                let busy = c.writing || c.writer_to_come();
                c.dying |= over && busy;
                (r, over && !busy)
            };
            if let Err(e) = &r {
                *self.last_error.lock() = Some(*e);
            }
            if ends {
                self.end_dying((read_ms != u32::MAX).then(|| t0 + read_ms as u64 * 1000));
            }
            r.map_err(to_net)?;
            let _ = self.try_flush(); // KeyUpdate answers (not waiting on a writer)
        }
    }

    fn write_all(&self, data: &[u8]) -> NetResult<()> {
        let by = *self.write_by.lock();
        self.write_all_by(data, by)
    }

    fn write_all_by(&self, data: &[u8], by: Option<u64>) -> NetResult<()> {
        // nothing to seal is nothing to wait for either, nor to break the stream by its deadline for (a
        // connection that is closed or broken says so)
        if data.is_empty() {
            let mut c = self.conn.lock();
            return match self.werr.lock().clone() {
                Some(e) => Err(e),
                None => c.write_plain(data).map_err(to_net),
            };
        }
        let end = self.seal(data, by)?;
        self.send_out(false, Some(end), by).map_err(to_net)
    }

    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        use core::sync::atomic::Ordering::Relaxed;
        self.read_ms.store(read_ms.unwrap_or(u32::MAX), Relaxed);
        self.write_ms.store(write_ms.unwrap_or(u32::MAX), Relaxed);
        self.inner_read_ms.store(read_ms.unwrap_or(u32::MAX), Relaxed);
        // (not while the last word goes with timeouts of its own: the stream is over anyway)
        let last = self.last_word.lock();
        if !*last {
            self.inner.set_timeouts(read_ms, write_ms);
        }
    }

    fn set_write_deadline(&self, by: Option<u64>) {
        // (both under the lock: calls of two threads at once leave one deadline in both)
        let mut own = self.write_by.lock();
        *own = by;
        self.inner.set_write_deadline(by);
    }

    fn write_deadline(&self) -> Option<u64> {
        *self.write_by.lock()
    }

    fn shutdown(&self) {
        self.conn.lock().close();
        // (a flush that fails -- another writer's deadline broke the stream -- may leave a writer in its call)
        let _ = self.flush();
        self.end_transport();
    }

    fn end_is_clean(&self) -> bool {
        self.conn.lock().peer_closed()
    }

    fn wait_readable(&self, ms: u32) -> bool {
        if self.conn.lock().has_plain() {
            return true;
        }
        self.inner.wait_readable(ms)
    }

    fn alpn(&self) -> Option<String> {
        TlsStream::alpn(self)
    }
}
