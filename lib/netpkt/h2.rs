// h2 -- HTTP/2 without I/O (RFC 9113): a connection's frames and state for a client or a server,
// flow control both ways, and HPACK (hpack.rs) for its header blocks
//
//   PREFACE, frame types (DATA ... CONTINUATION), flags, SETTINGS_*, error codes (NO_ERROR ...),
//   error_name(code), frame_name(type)
//   Config               what this side announces and takes: max_concurrent, initial_window,
//                        conn_window, max_frame, max_header_list, header_table, auto_window, and
//                        the budgets against floods (reset_budget, noise_budget)
//   Conn::client(cfg) / Conn::server(cfg)
//     push(bytes)        what the connection brought (any split); take_out() the bytes to send;
//                        take_events() what happened (Event); dead(): nothing more goes or comes
//     request(fields, end) -> stream   a client's request (None: no stream may open now: the
//                        peer's limit of streams, its GOAWAY, the ids used up); can_request()
//     respond(stream, fields, end), informational(stream, fields)   a server's answers
//     send(stream, data) (what the windows do not take waits), end(stream),
//     trailers(stream, fields), reset(stream, code), goaway(code), ping(data)
//     withdrawn(stream, n, rst)   DATA that take_out gave and the embedder did not send
//     consumed(stream, n)  auto_window false: the windows open as the embedder takes the data
//     pending(stream), is_open(stream), active(), footprint()
//     frames_read(), partial(), in_block()   how far the input got (an embedder's clocks for
//                        slow peers: a frame or a header block left unfinished)
//     takes_requests()   a client's connection lives for requests (now or once a stream ends)
//   check_fields(fields, Kind)   RFC 9113 8.2 and 8.3 on decoded fields (a request's, a
//                        response's, trailers): what makes a message malformed
//
// What a peer cannot do: send a frame past SETTINGS_MAX_FRAME_SIZE (FRAME_SIZE_ERROR), data past a
// window (FLOW_CONTROL_ERROR), a header block that does not decode (COMPRESSION_ERROR), open a
// stream with an id not above the last or of the wrong parity, push (it is off: PUSH_PROMISE is
// PROTOCOL_ERROR), interleave frames in a header block; a header block (HEADERS and its
// CONTINUATIONs, compressed) is at most max_header_list bytes and 64 frames (CONTINUATION flood),
// a decoded list past max_header_list is refused per stream (a server answers 431).  A message
// that breaks 8.2 / 8.3 (uppercase names, connection-specific fields, pseudo-header rules, CR LF NUL
// in values, content-length against the data) resets its stream (PROTOCOL_ERROR).  Past
// max_concurrent a new stream is refused (REFUSED_STREAM).  Two budgets end a connection that
// makes this side work for nothing (ENHANCE_YOUR_CALM): reset_budget counts streams the peer
// opened and reset (Rapid Reset, CVE-2023-44487) and streams this side reset for the peer's faults
// (MadeYouReset, CVE-2025-8671), refused ones too; noise_budget counts frames that carry no work
// (PING, SETTINGS, PRIORITY, empty DATA and CONTINUATION, unknown types).  A stream that ends
// normally (not one answered 431) and data that comes earn them back.  Without a clock: rates are
// the embedder's.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::String;
use alloc::vec::Vec;

use crate::hpack::{Decoder, Encoder, Field, HpackError, DEFAULT_TABLE};

/// what a client sends first (3.4)
pub const PREFACE: &[u8; 24] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

pub const DATA: u8 = 0;
pub const HEADERS: u8 = 1;
pub const PRIORITY: u8 = 2;
pub const RST_STREAM: u8 = 3;
pub const SETTINGS: u8 = 4;
pub const PUSH_PROMISE: u8 = 5;
pub const PING: u8 = 6;
pub const GOAWAY: u8 = 7;
pub const WINDOW_UPDATE: u8 = 8;
pub const CONTINUATION: u8 = 9;

pub const END_STREAM: u8 = 0x1;
pub const ACK: u8 = 0x1;
pub const END_HEADERS: u8 = 0x4;
pub const PADDED: u8 = 0x8;
pub const PRIORITY_FLAG: u8 = 0x20;

pub const SETTINGS_HEADER_TABLE_SIZE: u16 = 1;
pub const SETTINGS_ENABLE_PUSH: u16 = 2;
pub const SETTINGS_MAX_CONCURRENT_STREAMS: u16 = 3;
pub const SETTINGS_INITIAL_WINDOW_SIZE: u16 = 4;
pub const SETTINGS_MAX_FRAME_SIZE: u16 = 5;
pub const SETTINGS_MAX_HEADER_LIST_SIZE: u16 = 6;
pub const SETTINGS_ENABLE_CONNECT_PROTOCOL: u16 = 8;

pub const NO_ERROR: u32 = 0;
pub const PROTOCOL_ERROR: u32 = 1;
pub const INTERNAL_ERROR: u32 = 2;
pub const FLOW_CONTROL_ERROR: u32 = 3;
pub const SETTINGS_TIMEOUT: u32 = 4;
pub const STREAM_CLOSED: u32 = 5;
pub const FRAME_SIZE_ERROR: u32 = 6;
pub const REFUSED_STREAM: u32 = 7;
pub const CANCEL: u32 = 8;
pub const COMPRESSION_ERROR: u32 = 9;
pub const CONNECT_ERROR: u32 = 0xa;
pub const ENHANCE_YOUR_CALM: u32 = 0xb;

/// the largest SETTINGS_HEADER_TABLE_SIZE this side announces (Config::header_table is held to it)
pub const MAX_HEADER_TABLE: u32 = (1 << 28) - 1;
pub const INADEQUATE_SECURITY: u32 = 0xc;
pub const HTTP_1_1_REQUIRED: u32 = 0xd;

/// the largest window (6.9.1)
pub const MAX_WINDOW: i64 = (1 << 31) - 1;
/// a window and a frame size until SETTINGS say otherwise (6.5.2)
pub const DEFAULT_WINDOW: u32 = 65_535;
pub const DEFAULT_FRAME: u32 = 16_384;
/// the largest SETTINGS_MAX_FRAME_SIZE
pub const MAX_FRAME_LIMIT: u32 = (1 << 24) - 1;
/// a header block's frames at most (HEADERS and CONTINUATIONs)
const MAX_BLOCK_FRAMES: usize = 64;
/// stream ids this side reset lately: frames that were under way for them are dropped
const RECENT: usize = 128;
/// a GOAWAY's debug data kept at most
const MAX_DEBUG: usize = 1024;

pub fn error_name(code: u32) -> &'static str {
    match code {
        NO_ERROR => "NO_ERROR",
        PROTOCOL_ERROR => "PROTOCOL_ERROR",
        INTERNAL_ERROR => "INTERNAL_ERROR",
        FLOW_CONTROL_ERROR => "FLOW_CONTROL_ERROR",
        SETTINGS_TIMEOUT => "SETTINGS_TIMEOUT",
        STREAM_CLOSED => "STREAM_CLOSED",
        FRAME_SIZE_ERROR => "FRAME_SIZE_ERROR",
        REFUSED_STREAM => "REFUSED_STREAM",
        CANCEL => "CANCEL",
        COMPRESSION_ERROR => "COMPRESSION_ERROR",
        CONNECT_ERROR => "CONNECT_ERROR",
        ENHANCE_YOUR_CALM => "ENHANCE_YOUR_CALM",
        INADEQUATE_SECURITY => "INADEQUATE_SECURITY",
        HTTP_1_1_REQUIRED => "HTTP_1_1_REQUIRED",
        _ => "unknown",
    }
}

pub fn frame_name(t: u8) -> &'static str {
    match t {
        DATA => "DATA",
        HEADERS => "HEADERS",
        PRIORITY => "PRIORITY",
        RST_STREAM => "RST_STREAM",
        SETTINGS => "SETTINGS",
        PUSH_PROMISE => "PUSH_PROMISE",
        PING => "PING",
        GOAWAY => "GOAWAY",
        WINDOW_UPDATE => "WINDOW_UPDATE",
        CONTINUATION => "CONTINUATION",
        _ => "unknown",
    }
}

/// what this side announces and takes
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Config {
    /// streams the peer may have open at once (SETTINGS_MAX_CONCURRENT_STREAMS)
    pub max_concurrent: u32,
    /// each stream's window for the peer's data (SETTINGS_INITIAL_WINDOW_SIZE, at least 65535)
    pub initial_window: u32,
    /// the connection's window for the peer's data, all streams together (at least 65535): what
    /// the embedder may hold unread
    pub conn_window: u32,
    /// the largest frame this side takes (SETTINGS_MAX_FRAME_SIZE, 16384 to 2^24 - 1)
    pub max_frame: u32,
    /// the largest header list (SETTINGS_MAX_HEADER_LIST_SIZE: names, values and 32 each), and
    /// the largest header block as it came (compressed)
    pub max_header_list: u32,
    /// the HPACK table the peer may fill (SETTINGS_HEADER_TABLE_SIZE)
    pub header_table: u32,
    /// true: a window opens again as data comes (the embedder buffers what it is given); false:
    /// only as the embedder says it took the data (consumed), so a peer cannot send faster than
    /// it is read
    pub auto_window: bool,
    /// resets for nothing a connection may cost before it ends (ENHANCE_YOUR_CALM)
    pub reset_budget: u32,
    /// frames without work a connection may send before it ends (ENHANCE_YOUR_CALM)
    pub noise_budget: u32,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            max_concurrent: 100,
            initial_window: 256 * 1024,
            conn_window: 1 << 20,
            max_frame: DEFAULT_FRAME,
            max_header_list: 64 * 1024,
            header_table: DEFAULT_TABLE as u32,
            auto_window: true,
            reset_budget: 200,
            noise_budget: 1000,
        }
    }
}

/// which message a header block is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Request,
    Response,
    Trailers,
}

/// what happened on a connection
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// a request's head (server) or a final response's (client); end: no body follows
    Headers { stream: u32, fields: Vec<Field>, end: bool },
    /// a 1xx response's head (client)
    Informational { stream: u32, fields: Vec<Field> },
    Data { stream: u32, data: Vec<u8>, end: bool },
    Trailers { stream: u32, fields: Vec<Field> },
    /// the stream ended before its end: the peer reset it (by_peer), or this side did for a
    /// fault of the peer's or the peer's GOAWAY left it out (REFUSED_STREAM: it may be sent again)
    Reset { stream: u32, code: u32, by_peer: bool },
    /// the stream is done both ways (or reset): what the embedder holds for it may go
    Closed { stream: u32 },
    /// the peer's GOAWAY: no stream above last was or will be taken
    GoAway { last: u32, code: u32, debug: Vec<u8> },
    /// the answer to this side's PING
    Pong([u8; 8]),
    /// the connection ended for a fault of the peer's: the GOAWAY this side sent (code, why)
    Failed { code: u32, why: String },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Client,
    Server,
}

struct Stream {
    send_win: i64,
    /// what the peer may still send (this side's window as the peer sees it)
    recv_win: i64,
    /// taken by the embedder since the last WINDOW_UPDATE
    freed: u32,
    pending: VecDeque<u8>,
    end_after: bool,
    trailers_after: Option<Vec<Field>>,
    /// this side sent END_STREAM / the peer did
    local_end: bool,
    remote_end: bool,
    /// the peer's message: its (final) head came, its content-length, the data so far
    head_got: bool,
    length: Option<u64>,
    got: u64,
    /// a client's HEAD request, or a response without content: content-length is not checked,
    /// and DATA with any byte in it resets the stream
    no_content: bool,
    /// a 204 or 304 response: no trailers either
    head_alone: bool,
    peer_opened: bool,
    /// a server's final head went (no other may follow, nor a 1xx; no data before it)
    head_sent: bool,
    /// a HEAD request's stream at a server: its answer has no content (RFC 9110 9.3.2)
    to_head: bool,
    /// a request this side refused with an answer of its own (431): its end is no work done
    refused: bool,
}

impl Stream {
    fn new(send_win: i64, recv_win: i64, peer_opened: bool) -> Stream {
        Stream {
            send_win,
            recv_win,
            freed: 0,
            pending: VecDeque::new(),
            end_after: false,
            trailers_after: None,
            local_end: false,
            remote_end: false,
            head_got: false,
            length: None,
            got: 0,
            no_content: false,
            head_alone: false,
            head_sent: false,
            to_head: false,
            refused: false,
            peer_opened,
        }
    }
}

/// a header block arriving in pieces
struct Block {
    stream: u32,
    bytes: Vec<u8>,
    end: bool,
    frames: usize,
    /// its HEADERS gave the stream itself as the one it depends on (a stream error, 5.3.1)
    self_dep: bool,
}

/// one HTTP/2 connection, either side
pub struct Conn {
    role: Role,
    cfg: Config,
    rx: Vec<u8>,
    tx: Vec<u8>,
    events: VecDeque<Event>,
    enc: Encoder,
    dec: Decoder,
    streams: BTreeMap<u32, Stream>,
    preface_seen: bool,
    settings_seen: bool,
    settings_unacked: u32,
    peer_max_frame: u32,
    peer_initial: i64,
    peer_max_concurrent: u32,
    conn_send: i64,
    conn_recv: i64,
    conn_freed: u32,
    next_own: u32,
    last_peer: u32,
    block: Option<Block>,
    recent: VecDeque<u32>,
    goaway_got: Option<u32>,
    goaway_sent: Option<u32>,
    resets_left: i64,
    noise_left: i64,
    dead: bool,
    /// frames read whole, header blocks begun
    frames: u64,
    blocks: u64,
}

/// a frame's bytes
fn frame(out: &mut Vec<u8>, ty: u8, flags: u8, stream: u32, payload: &[u8]) {
    let n = payload.len() as u32;
    out.extend_from_slice(&[(n >> 16) as u8, (n >> 8) as u8, n as u8, ty, flags]);
    out.extend_from_slice(&(stream & 0x7fff_ffff).to_be_bytes());
    out.extend_from_slice(payload);
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

/// the payload without its padding (6.1): None when the padding is as long as the payload
fn unpad(flags: u8, p: &[u8]) -> Option<&[u8]> {
    if flags & PADDED == 0 {
        return Some(p);
    }
    let pad = *p.first()? as usize;
    if pad >= p.len() {
        return None;
    }
    Some(&p[1..p.len() - pad])
}

fn get<'a>(fields: &'a [Field], name: &[u8]) -> Option<&'a [u8]> {
    fields.iter().find(|f| f.name == name).map(|f| &f.value[..])
}

/// RFC 9113 8.2 and 8.3: why the fields make a malformed message (None: they do not)
pub fn check_fields(fields: &[Field], kind: Kind) -> Option<&'static str> {
    let mut regular = false;
    let mut seen: [bool; 5] = [false; 5];
    let pseudo = [&b":method"[..], b":scheme", b":authority", b":path", b":status"];
    for f in fields {
        if f.name.is_empty() {
            return Some("an empty field name");
        }
        if let Some(rest) = f.name.strip_prefix(b":") {
            if regular {
                return Some("a pseudo-header after a field");
            }
            let Some(i) = pseudo.iter().position(|p| &p[1..] == rest) else {
                return Some("an unknown pseudo-header");
            };
            let fits = match kind {
                Kind::Request => i < 4,
                Kind::Response => i == 4,
                Kind::Trailers => false,
            };
            if !fits {
                return Some("a pseudo-header that does not belong here");
            }
            if seen[i] {
                return Some("a pseudo-header twice");
            }
            seen[i] = true;
        } else {
            regular = true;
            // a token of lowercase tchar (RFC 9110 5.1, 5.6.2; RFC 9113 8.2.1)
            if f.name.is_empty() || !f.name.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"!#$%&'*+-.^_`|~".contains(&c)) {
                return Some("a field name with uppercase or other characters it may not have");
            }
            if [&b"connection"[..], b"proxy-connection", b"keep-alive", b"transfer-encoding", b"upgrade"].contains(&&f.name[..]) {
                return Some("a connection-specific field");
            }
            // in a request the token trailers in any case (RFC 9110 5.6.2: tokens are
            // case-insensitive); an answer or trailers carry no te (RFC 9113 8.2.2)
            if f.name == b"te" && (!matches!(kind, Kind::Request) || !f.value.eq_ignore_ascii_case(b"trailers")) {
                return Some("te other than trailers in a request");
            }
        }
        if f.value.iter().any(|&c| c == 0 || c == b'\r' || c == b'\n') {
            return Some("a field value with NUL, CR or LF");
        }
        if f.value.first().is_some_and(|&c| c == b' ' || c == b'\t') || f.value.last().is_some_and(|&c| c == b' ' || c == b'\t') {
            return Some("a field value with white space at its ends");
        }
    }
    match kind {
        Kind::Request => {
            let method = get(fields, b":method");
            let Some(method) = method else { return Some("a request without :method") };
            // a scheme of RFC 3986's syntax (3.1); http and https in any case get the rules of
            // web requests below
            let scheme = get(fields, b":scheme");
            if scheme.is_some_and(|s| !s.first().is_some_and(u8::is_ascii_alphabetic) || !s.iter().all(|&c| c.is_ascii_alphanumeric() || b"+-.".contains(&c))) {
                return Some("a :scheme that is not one");
            }
            let https = scheme.is_some_and(|s| s.eq_ignore_ascii_case(b"https"));
            let web = https || scheme.is_some_and(|s| s.eq_ignore_ascii_case(b"http"));
            // a token (RFC 9110 9.1, 5.6.2), its case kept
            if method.is_empty() || !method.iter().all(|&c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)) {
                return Some("a :method that is not a token");
            }
            if method == b"CONNECT" {
                if seen[1] || seen[3] || !seen[2] {
                    return Some("CONNECT with :scheme or :path, or without :authority");
                }
                if !host_and_port(get(fields, b":authority").unwrap_or(b"")) {
                    return Some("CONNECT with an :authority that is no host and port");
                }
            } else {
                let path = get(fields, b":path").unwrap_or(b"");
                if !seen[1] || path.is_empty() {
                    return Some("a request without :scheme or :path");
                }
                if path[0] != b'/' && !(path == b"*" && method == b"OPTIONS") && web {
                    return Some("a :path that is neither absolute nor * for OPTIONS");
                }
                // visible ASCII only (RFC 3986: what is not is percent-encoded): no byte that
                // would not read as the target given
                if !path.iter().all(|&c| (0x21..=0x7e).contains(&c)) {
                    return Some("a :path with a byte no URI has");
                }
                // an http or https target: path and query, no fragment (RFC 9113 8.3.1, RFC
                // 9114 4.3.1), of the characters RFC 3986 lets them have (pchar, / and ?:
                // unreserved, sub-delims, : and @; everything else percent-encoded), every %
                // followed by two hex digits (2.1)
                if web {
                    if path.contains(&b'#') {
                        return Some("a :path with a fragment");
                    }
                    if !(path == b"*" && method == b"OPTIONS") && !path.iter().all(|&c| c.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/?%".contains(&c)) {
                        return Some("a :path with a character a URI's path and query do not have");
                    }
                    let bad_pct = path.iter().enumerate().any(|(i, &c)| c == b'%' && !(path.get(i + 1).is_some_and(u8::is_ascii_hexdigit) && path.get(i + 2).is_some_and(u8::is_ascii_hexdigit)));
                    if bad_pct {
                        return Some("a :path with a % not followed by two hex digits");
                    }
                }
            }
            // the same authority, normalized (RFC 9113 8.3.1, RFC 3986 6.2): the host in any
            // case, the scheme's default port written or not
            if let (Some(a), Some(h)) = (get(fields, b":authority"), get(fields, b"host")) {
                let default = if https {
                    &b":443"[..]
                } else if web {
                    &b":80"[..]
                } else {
                    &b""[..]
                };
                let norm = |x: &[u8]| -> Vec<u8> {
                    let x = if !default.is_empty() { x.strip_suffix(default).unwrap_or(x) } else { x };
                    x.to_ascii_lowercase()
                };
                if norm(a) != norm(h) {
                    return Some("host and :authority differ");
                }
            }
            // http and https name a host: :authority or host, not empty (RFC 9113 8.3.1, RFC 9114
            // 4.3.1)
            if web {
                let authority = get(fields, b":authority").or_else(|| get(fields, b"host"));
                if authority.is_none_or(|a| a.is_empty()) || get(fields, b":authority").is_some_and(|a| a.is_empty()) {
                    return Some("an http or https request without an authority");
                }
                // no userinfo (RFC 9113 8.3.1, RFC 9114 4.3.1; host has none either, RFC 9110 7.2):
                // host and port alone
                if authority.is_some_and(|a| a.contains(&b'@')) {
                    return Some("an http or https authority with userinfo");
                }
                // a port alone names no host (RFC 9110 4.2.1, 4.2.2)
                if authority.is_some_and(|a| a.starts_with(b":") || a.starts_with(b"[]")) {
                    return Some("an http or https authority with an empty host");
                }
            }
        }
        Kind::Response => {
            // three digits from 100 to 599 (RFC 9110 15)
            let status = get(fields, b":status").unwrap_or(b"");
            if status.len() != 3 || !status.iter().all(u8::is_ascii_digit) || !(b'1'..=b'5').contains(&status[0]) {
                return Some("a response without a :status of three digits from 100 to 599");
            }
            // a 1xx or a 204 carries no content-length (RFC 9110 8.6); HEAD's and 304's may
            if (status[0] == b'1' || status == b"204") && get(fields, b"content-length").is_some() {
                return Some("a content-length in a 1xx or 204 response");
            }
        }
        Kind::Trailers => {}
    }
    None
}

/// a CONNECT's target (RFC 9113 8.5, RFC 9110 9.3.6): a host and a port from 1 to 65535, nothing else
fn host_and_port(a: &[u8]) -> bool {
    let Some(i) = a.iter().rposition(|&c| c == b':') else { return false };
    let (host, port) = (&a[..i], &a[i + 1..]);
    // an IPv6 address in brackets; a name or an IPv4 address without a colon (or userinfo)
    let host_ok = match host {
        [b'[', inner @ .., b']'] => !inner.is_empty() && inner.iter().all(|&c| c.is_ascii_alphanumeric() || b":.%-_~".contains(&c)),
        h => !h.is_empty() && h.iter().all(|&c| c.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=%".contains(&c)),
    };
    let n = port.iter().try_fold(0u32, |n, &c| c.is_ascii_digit().then(|| (n * 10 + (c - b'0') as u32).min(100_000)));
    host_ok && !port.is_empty() && n.is_some_and(|n| (1..=65_535).contains(&n))
}

/// a 1xx response
fn interim(fields: &[Field]) -> bool {
    matches!(get(fields, b":status"), Some([b'1', a, b]) if a.is_ascii_digit() && b.is_ascii_digit())
}

/// a response that ends with its head: 204 and 304 have no content and no trailers (RFC 9110 15.3.5,
/// 15.4.5)
pub(crate) fn head_alone(fields: &[Field]) -> bool {
    matches!(get(fields, b":status"), Some(b"204" | b"304"))
}

/// the fields' content-length: 1*DIGIT each, as numbers all the same (01 and 1 too), within u64
/// -> its value (None: none); Err: one that is no length, or two that differ
pub(crate) fn content_length(fields: &[Field]) -> Result<Option<u64>, ()> {
    let mut v = None;
    for f in fields.iter().filter(|f| f.name == b"content-length") {
        // 1*DIGIT (RFC 9110 8.6): no sign, no space, nothing else
        if f.value.is_empty() || !f.value.iter().all(u8::is_ascii_digit) {
            return Err(());
        }
        let s = core::str::from_utf8(&f.value).map_err(|_| ())?;
        let n: u64 = s.parse().map_err(|_| ())?;
        if v.is_some_and(|o| o != n) {
            return Err(());
        }
        v = Some(n);
    }
    Ok(v)
}

/// a response head's content-length as the client checks it: digits, the same in every field, and with the
/// stream's end 0 -- except an answer to HEAD and a 304, whose length is a GET's (RFC 9110 8.6)
pub(crate) fn length_holds(fields: &[Field], end: bool, to_head: bool) -> bool {
    content_length(fields).is_ok_and(|l| !end || to_head || head_alone(fields) || l.is_none_or(|l| l == 0))
}

/// a DATA frame's content at most, whatever the peer takes: an embedder's write of one frame is short, and
/// what it has not written yet can be taken back by the frame (withdrawn)
const MAX_DATA: i64 = 16 * 1024;

impl Conn {
    pub fn client(cfg: Config) -> Conn {
        let mut c = Conn::new(Role::Client, cfg);
        c.tx.extend_from_slice(PREFACE);
        c.hello();
        c
    }

    pub fn server(cfg: Config) -> Conn {
        let mut c = Conn::new(Role::Server, cfg);
        c.hello();
        c
    }

    fn new(role: Role, mut cfg: Config) -> Conn {
        // a table size the decoder's integers can read in a size update (RFC 7541 5.1: ours stop
        // at 28 bits past the prefix): more is never announced
        cfg.header_table = cfg.header_table.min(MAX_HEADER_TABLE);
        cfg.initial_window = cfg.initial_window.clamp(DEFAULT_WINDOW, MAX_WINDOW as u32);
        cfg.conn_window = cfg.conn_window.clamp(DEFAULT_WINDOW, MAX_WINDOW as u32);
        cfg.max_frame = cfg.max_frame.clamp(DEFAULT_FRAME, MAX_FRAME_LIMIT);
        let dec = Decoder::new(DEFAULT_TABLE, cfg.max_header_list as usize);
        let (resets, noise) = (cfg.reset_budget as i64, cfg.noise_budget as i64);
        Conn {
            role,
            enc: Encoder::new(),
            dec,
            rx: Vec::new(),
            tx: Vec::new(),
            events: VecDeque::new(),
            streams: BTreeMap::new(),
            preface_seen: role == Role::Client,
            settings_seen: false,
            settings_unacked: 0,
            peer_max_frame: DEFAULT_FRAME,
            peer_initial: DEFAULT_WINDOW as i64,
            peer_max_concurrent: u32::MAX,
            conn_send: DEFAULT_WINDOW as i64,
            conn_recv: cfg.conn_window as i64,
            conn_freed: 0,
            next_own: if role == Role::Client { 1 } else { 2 },
            last_peer: 0,
            block: None,
            recent: VecDeque::new(),
            goaway_got: None,
            goaway_sent: None,
            resets_left: resets,
            noise_left: noise,
            dead: false,
            frames: 0,
            blocks: 0,
            cfg,
        }
    }

    /// this side's SETTINGS and the connection's larger window
    fn hello(&mut self) {
        let mut p = Vec::new();
        let mut put = |id: u16, v: u32| {
            p.extend_from_slice(&id.to_be_bytes());
            p.extend_from_slice(&v.to_be_bytes());
        };
        if self.role == Role::Client {
            put(SETTINGS_ENABLE_PUSH, 0);
        }
        put(SETTINGS_MAX_CONCURRENT_STREAMS, self.cfg.max_concurrent);
        put(SETTINGS_INITIAL_WINDOW_SIZE, self.cfg.initial_window);
        if self.cfg.max_frame != DEFAULT_FRAME {
            put(SETTINGS_MAX_FRAME_SIZE, self.cfg.max_frame);
        }
        put(SETTINGS_MAX_HEADER_LIST_SIZE, self.cfg.max_header_list);
        if self.cfg.header_table as usize != DEFAULT_TABLE {
            put(SETTINGS_HEADER_TABLE_SIZE, self.cfg.header_table);
        }
        self.put(SETTINGS, 0, 0, &p);
        self.settings_unacked += 1;
        let more = self.cfg.conn_window - DEFAULT_WINDOW;
        if more > 0 {
            self.put(WINDOW_UPDATE, 0, 0, &more.to_be_bytes());
        }
    }

    // ------------------------------------------------------------ state

    pub fn take_out(&mut self) -> Vec<u8> {
        core::mem::take(&mut self.tx)
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        self.events.drain(..).collect()
    }

    /// nothing more goes or comes (a GOAWAY with an error was sent or came)
    pub fn dead(&self) -> bool {
        self.dead
    }

    /// streams open now
    pub fn active(&self) -> usize {
        self.streams.len()
    }

    pub fn is_open(&self, stream: u32) -> bool {
        self.streams.contains_key(&stream)
    }

    /// data of a stream waiting for the windows
    pub fn pending(&self, stream: u32) -> usize {
        self.streams.get(&stream).map_or(0, |s| s.pending.len())
    }

    /// the bytes held: what came and was not a whole frame yet, what waits to go
    pub fn footprint(&self) -> usize {
        self.rx.len() + self.tx.len() + self.block.as_ref().map_or(0, |b| b.bytes.len()) + self.streams.values().map(|s| s.pending.len() + 128).sum::<usize>() + 1024
    }

    /// a client may open a stream now (the peer's limit, its GOAWAY, the ids)
    pub fn can_request(&self) -> bool {
        let own = self.streams.values().filter(|s| !s.peer_opened).count() as u32;
        self.takes_requests() && own < self.peer_max_concurrent
    }

    /// a client's connection takes requests, now or once one of its streams ends: it lives, no
    /// GOAWAY came, ids are left (the peer's limit of streams aside)
    pub fn takes_requests(&self) -> bool {
        self.role == Role::Client && !self.dead && self.goaway_got.is_none() && self.next_own < (1 << 31)
    }

    /// frames read whole so far (the preface not counted)
    pub fn frames_read(&self) -> u64 {
        self.frames
    }

    /// a server: the client's preface came whole (a client: true)
    pub fn preface_done(&self) -> bool {
        self.preface_seen
    }

    /// the input ends inside a frame (or the preface): bytes wait for the rest of it
    pub fn partial(&self) -> bool {
        !self.rx.is_empty()
    }

    /// a header block waits for its CONTINUATIONs
    pub fn in_block(&self) -> bool {
        self.block.is_some()
    }

    /// the stream of the header block that waits for its CONTINUATIONs, and how many header
    /// blocks began before it (a new block has another count, even on the same stream)
    pub fn block_id(&self) -> Option<(u32, u64)> {
        self.block.as_ref().map(|b| (b.stream, self.blocks))
    }

    fn is_own(&self, id: u32) -> bool {
        (id % 2 == 1) == (self.role == Role::Client)
    }

    /// a stream id never used yet
    fn is_idle(&self, id: u32) -> bool {
        if self.is_own(id) { id >= self.next_own } else { id > self.last_peer }
    }

    // ------------------------------------------------------------ errors and budgets

    /// a connection error: GOAWAY with the code, nothing more after it
    fn fail(&mut self, code: u32, why: &str) {
        if self.dead {
            return;
        }
        // the last stream of a GOAWAY sent before stays the limit: a stream that came after it
        // was not taken and must not seem processed now
        let last = self.goaway_sent.unwrap_or(self.last_peer);
        let mut p = Vec::new();
        p.extend_from_slice(&last.to_be_bytes());
        p.extend_from_slice(&code.to_be_bytes());
        p.extend_from_slice(why.as_bytes());
        frame(&mut self.tx, GOAWAY, 0, 0, &p);
        self.dead = true;
        self.events.push_back(Event::Failed { code, why: String::from(why) });
    }

    /// a frame to send -- none after a connection error (its GOAWAY is the last thing that goes;
    /// a GOAWAY with NO_ERROR does not end the connection, its streams go on)
    fn put(&mut self, ty: u8, flags: u8, id: u32, p: &[u8]) {
        if !self.dead {
            frame(&mut self.tx, ty, flags, id, p);
        }
    }

    /// a stream error for the peer's fault: RST_STREAM, the stream gone, the budget charged
    fn stream_error(&mut self, id: u32, code: u32) {
        self.put(RST_STREAM, 0, id, &code.to_be_bytes());
        self.remember(id);
        if self.streams.remove(&id).is_some() {
            self.events.push_back(Event::Reset { stream: id, code, by_peer: false });
            self.events.push_back(Event::Closed { stream: id });
        }
        self.charge_reset();
    }

    /// a stream of the peer's above the last stream of our GOAWAY: not taken, its frames go
    /// without a word (their header blocks still decoded, their data still counted)
    fn past_goaway(&self, id: u32) -> bool {
        !self.is_own(id) && self.goaway_sent.is_some_and(|g| id > g)
    }

    /// a stream this side ended (RST_STREAM): the peer's frames for it under way are dropped --
    /// remembered for twice the streams that may be open at once either way (at least RECENT,
    /// at most 8192), so a burst of resets does not push one out while its frames still come
    fn remember(&mut self, id: u32) {
        // (bounded before it doubles: no overflow on a 32-bit target)
        let cap = (self.cfg.max_concurrent.max(self.peer_max_concurrent).min(4096) as usize * 2).clamp(RECENT, 8192);
        if self.recent.len() >= cap {
            self.recent.pop_front();
        }
        self.recent.push_back(id);
    }

    fn charge_reset(&mut self) {
        self.resets_left -= 1;
        if self.resets_left < 0 {
            self.fail(ENHANCE_YOUR_CALM, "too many streams reset");
        }
    }

    fn noise(&mut self) {
        self.noise_left -= 1;
        if self.noise_left < 0 {
            self.fail(ENHANCE_YOUR_CALM, "too many frames without work");
        }
    }

    /// work came: the budgets fill again
    fn earn(&mut self, resets: i64, noise: i64) {
        self.resets_left = (self.resets_left + resets).min(self.cfg.reset_budget as i64);
        self.noise_left = (self.noise_left + noise).min(self.cfg.noise_budget as i64);
    }

    // ------------------------------------------------------------ what came

    pub fn push(&mut self, data: &[u8]) {
        if self.dead {
            return;
        }
        self.rx.extend_from_slice(data);
        if !self.preface_seen {
            let n = self.rx.len().min(PREFACE.len());
            if self.rx[..n] != PREFACE[..n] {
                self.fail(PROTOCOL_ERROR, "not the HTTP/2 preface");
                return;
            }
            if self.rx.len() < PREFACE.len() {
                return;
            }
            self.rx.drain(..PREFACE.len());
            self.preface_seen = true;
        }
        let mut at = 0;
        while !self.dead && self.rx.len() - at >= 9 {
            let h = &self.rx[at..at + 9];
            let len = (h[0] as usize) << 16 | (h[1] as usize) << 8 | h[2] as usize;
            let (ty, flags, id) = (h[3], h[4], be32(&h[5..9]) & 0x7fff_ffff);
            if len > self.cfg.max_frame as usize {
                self.fail(FRAME_SIZE_ERROR, "a frame larger than SETTINGS_MAX_FRAME_SIZE");
                break;
            }
            if self.rx.len() - at < 9 + len {
                break;
            }
            let p = self.rx[at + 9..at + 9 + len].to_vec();
            at += 9 + len;
            self.frames += 1;
            self.on_frame(ty, flags, id, &p);
        }
        self.rx.drain(..at.min(self.rx.len()));
    }

    fn on_frame(&mut self, ty: u8, flags: u8, id: u32, p: &[u8]) {
        if let Some(b) = &self.block {
            if ty != CONTINUATION || id != b.stream {
                return self.fail(PROTOCOL_ERROR, "a frame inside a header block");
            }
        }
        if !self.settings_seen {
            if ty != SETTINGS || flags & ACK != 0 {
                return self.fail(PROTOCOL_ERROR, "the first frame is not SETTINGS");
            }
            self.settings_seen = true;
        }
        match ty {
            DATA => self.on_data(flags, id, p),
            HEADERS => self.on_headers(flags, id, p),
            PRIORITY => {
                if id == 0 {
                    return self.fail(PROTOCOL_ERROR, "PRIORITY on stream 0");
                }
                // of another length: a stream error (RFC 9113 6.3); an idle stream takes no
                // RST_STREAM (5.1): the connection's error then (5.4.1)
                if p.len() != 5 {
                    self.noise();
                    if self.is_idle(id) {
                        return self.fail(FRAME_SIZE_ERROR, "PRIORITY of another length than 5 on an idle stream");
                    }
                    return self.stream_error(id, FRAME_SIZE_ERROR);
                }
                self.noise();
                // priorities are not acted on (RFC 9113 5.3.2), but a stream may not depend on
                // itself (5.3.1)
                if be32(p) & 0x7fff_ffff == id {
                    // an idle stream takes no RST_STREAM (5.1): the connection's error then
                    if self.is_idle(id) {
                        return self.fail(PROTOCOL_ERROR, "PRIORITY of an idle stream on itself");
                    }
                    self.stream_error(id, PROTOCOL_ERROR);
                }
            }
            RST_STREAM => self.on_rst(id, p),
            SETTINGS => self.on_settings(flags, id, p),
            PUSH_PROMISE => self.fail(PROTOCOL_ERROR, "PUSH_PROMISE (push is off)"),
            PING => self.on_ping(flags, id, p),
            GOAWAY => self.on_goaway(id, p),
            WINDOW_UPDATE => self.on_window(id, p),
            CONTINUATION => self.on_continuation(flags, id, p),
            // other types are ignored (5.5)
            _ => self.noise(),
        }
    }

    fn on_data(&mut self, flags: u8, id: u32, p: &[u8]) {
        if id == 0 {
            return self.fail(PROTOCOL_ERROR, "DATA on stream 0");
        }
        // flow control counts the payload with its padding
        let n = p.len() as i64;
        if n > self.conn_recv {
            return self.fail(FLOW_CONTROL_ERROR, "DATA past the connection's window");
        }
        self.conn_recv -= n;
        let Some(body) = unpad(flags, p) else {
            return self.fail(PROTOCOL_ERROR, "padding as long as the frame");
        };
        let (body_len, end) = (body.len(), flags & END_STREAM != 0);
        let Some(s) = self.streams.get_mut(&id) else {
            // its window comes back at once; frames under way for a stream this side reset go,
            // and those of a stream past our GOAWAY (not taken: no action on it)
            self.free_conn(n as u32);
            if self.is_idle(id) {
                return self.fail(PROTOCOL_ERROR, "DATA on an idle stream");
            }
            if !self.recent.contains(&id) && !self.past_goaway(id) {
                self.stream_error(id, STREAM_CLOSED);
            }
            return;
        };
        if s.remote_end {
            self.free_conn(n as u32);
            return self.stream_error(id, STREAM_CLOSED);
        }
        if !s.head_got {
            self.free_conn(n as u32);
            return self.stream_error(id, PROTOCOL_ERROR);
        }
        if n > s.recv_win {
            self.free_conn(n as u32);
            return self.stream_error(id, FLOW_CONTROL_ERROR);
        }
        s.recv_win -= n;
        s.got += body_len as u64;
        // content after HEAD, 204 or 304 (RFC 9113 8.1.1; an empty DATA with END_STREAM is no content)
        let content_where_none = s.no_content && body_len > 0;
        let wrong_length = content_where_none || (!s.no_content && s.length.is_some_and(|l| s.got > l || (end && s.got != l)));
        if wrong_length {
            self.free_conn(n as u32);
            return self.stream_error(id, PROTOCOL_ERROR);
        }
        // the padding's share of the windows comes back at once, the data's as it is taken
        let auto = self.cfg.auto_window;
        let back = (n as usize - body_len) + if auto { body_len } else { 0 };
        if end {
            s.remote_end = true;
        }
        self.events.push_back(Event::Data { stream: id, data: body.to_vec(), end });
        if back > 0 {
            self.give_back(id, back as u32);
        }
        if body_len == 0 && !end {
            self.noise();
        } else if body_len > 0 {
            self.earn(0, 1);
        }
        self.maybe_close(id);
    }

    fn on_headers(&mut self, flags: u8, id: u32, p: &[u8]) {
        if id == 0 {
            return self.fail(PROTOCOL_ERROR, "HEADERS on stream 0");
        }
        let Some(mut b) = unpad(flags, p) else {
            return self.fail(PROTOCOL_ERROR, "padding as long as the frame");
        };
        let mut self_dep = false;
        if flags & PRIORITY_FLAG != 0 {
            if b.len() < 5 {
                return self.fail(FRAME_SIZE_ERROR, "HEADERS too short for its priority");
            }
            // a stream that depends on itself: a stream error (5.3.1), once its block is decoded
            // (the HPACK table stays in step)
            self_dep = be32(b) & 0x7fff_ffff == id;
            b = &b[5..];
        }
        let block = Block { stream: id, bytes: b.to_vec(), end: flags & END_STREAM != 0, frames: 1, self_dep };
        self.blocks += 1;
        if block.bytes.len() > self.cfg.max_header_list as usize {
            return self.fail(ENHANCE_YOUR_CALM, "a header block larger than allowed");
        }
        if flags & END_HEADERS != 0 {
            self.on_block(block);
        } else {
            self.block = Some(block);
        }
    }

    fn on_continuation(&mut self, flags: u8, id: u32, p: &[u8]) {
        let Some(mut b) = self.block.take() else {
            return self.fail(PROTOCOL_ERROR, "CONTINUATION without a header block");
        };
        let _ = id;
        b.bytes.extend_from_slice(p);
        b.frames += 1;
        if b.bytes.len() > self.cfg.max_header_list as usize || b.frames > MAX_BLOCK_FRAMES {
            return self.fail(ENHANCE_YOUR_CALM, "a header block larger than allowed (CONTINUATION flood)");
        }
        if p.is_empty() {
            self.noise();
            // (past the budget: the connection is over, the block goes nowhere)
            if self.dead {
                return;
            }
        }
        if flags & END_HEADERS != 0 {
            self.on_block(b);
        } else {
            self.block = Some(b);
        }
    }

    /// a whole header block: decoded first in any case (the HPACK table is the connection's)
    fn on_block(&mut self, b: Block) {
        let (id, end) = (b.stream, b.end);
        let fields = match self.dec.decode(&b.bytes) {
            Ok(f) => Some(f),
            Err(HpackError::ListSize) => None,
            Err(_) => return self.fail(COMPRESSION_ERROR, "a header block that does not decode"),
        };
        if self.streams.contains_key(&id) {
            if b.self_dep {
                return self.stream_error(id, PROTOCOL_ERROR);
            }
            return self.on_more_headers(id, fields, end);
        }
        if !self.is_idle(id) {
            // a closed stream: frames under way for one this side reset go, and a stream's
            // trailers past our GOAWAY (its head was decoded, the stream not taken)
            if !self.recent.contains(&id) && !self.past_goaway(id) {
                self.fail(STREAM_CLOSED, "HEADERS on a closed stream");
            }
            return;
        }
        if self.is_own(id) || self.role == Role::Client {
            return self.fail(PROTOCOL_ERROR, "HEADERS that open a stream of the wrong side");
        }
        // a new request
        self.last_peer = id;
        if self.goaway_sent.is_some() {
            // above the last stream of this side's GOAWAY: not taken
            return;
        }
        if b.self_dep {
            self.remember(id);
            self.put(RST_STREAM, 0, id, &PROTOCOL_ERROR.to_be_bytes());
            return self.charge_reset();
        }
        let open = self.streams.values().filter(|s| s.peer_opened).count() as u32;
        if open >= self.cfg.max_concurrent {
            self.remember(id);
            self.put(RST_STREAM, 0, id, &REFUSED_STREAM.to_be_bytes());
            return self.charge_reset();
        }
        let mut s = Stream::new(self.peer_initial, self.cfg.initial_window as i64, true);
        s.remote_end = end;
        s.head_got = true;
        let Some(fields) = fields else {
            // past max_header_list: 431, and no more of it is wanted
            s.refused = true;
            self.streams.insert(id, s);
            self.respond(id, &[Field::new(b":status", b"431")], true);
            if !end {
                self.stream_error(id, NO_ERROR);
            }
            return;
        };
        let length = content_length(&fields);
        if check_fields(&fields, Kind::Request).is_some() || length.is_err() {
            self.remember(id);
            self.put(RST_STREAM, 0, id, &PROTOCOL_ERROR.to_be_bytes());
            return self.charge_reset();
        }
        s.length = length.unwrap_or(None);
        if end && s.length.is_some_and(|l| l != 0) {
            self.remember(id);
            self.put(RST_STREAM, 0, id, &PROTOCOL_ERROR.to_be_bytes());
            return self.charge_reset();
        }
        s.to_head = get(&fields, b":method") == Some(b"HEAD");
        self.streams.insert(id, s);
        self.events.push_back(Event::Headers { stream: id, fields, end });
        self.earn(0, 10);
        self.maybe_close(id);
    }

    /// a header block on a stream that is open: a client's response (1xx or final), trailers
    fn on_more_headers(&mut self, id: u32, fields: Option<Vec<Field>>, end: bool) {
        let role = self.role;
        let Some(s) = self.streams.get_mut(&id) else { return };
        if s.remote_end {
            return self.stream_error(id, STREAM_CLOSED);
        }
        let Some(fields) = fields else {
            return self.stream_error(id, PROTOCOL_ERROR);
        };
        if role == Role::Client && !s.head_got {
            let status = get(&fields, b":status").unwrap_or(b"");
            if check_fields(&fields, Kind::Response).is_some() {
                return self.stream_error(id, PROTOCOL_ERROR);
            }
            if status[0] == b'1' {
                // 1xx: never the end, never 101 (8.6)
                if end || status == b"101" {
                    return self.stream_error(id, PROTOCOL_ERROR);
                }
                self.events.push_back(Event::Informational { stream: id, fields });
                return;
            }
            let Ok(length) = content_length(&fields) else {
                return self.stream_error(id, PROTOCOL_ERROR);
            };
            s.head_got = true;
            s.head_alone = head_alone(&fields);
            s.no_content |= s.head_alone;
            s.length = length;
            if end && !s.no_content && s.length.is_some_and(|l| l != 0) {
                return self.stream_error(id, PROTOCOL_ERROR);
            }
            s.remote_end = end;
            self.events.push_back(Event::Headers { stream: id, fields, end });
            return self.maybe_close(id);
        }
        // trailers: the end of the message, no pseudo-headers; none after a 204 or 304
        if !end || s.head_alone || check_fields(&fields, Kind::Trailers).is_some() {
            return self.stream_error(id, PROTOCOL_ERROR);
        }
        if !s.no_content && s.length.is_some_and(|l| l != s.got) {
            return self.stream_error(id, PROTOCOL_ERROR);
        }
        s.remote_end = true;
        self.events.push_back(Event::Trailers { stream: id, fields });
        self.maybe_close(id);
    }

    fn on_rst(&mut self, id: u32, p: &[u8]) {
        if id == 0 {
            return self.fail(PROTOCOL_ERROR, "RST_STREAM on stream 0");
        }
        if p.len() != 4 {
            return self.fail(FRAME_SIZE_ERROR, "RST_STREAM not of 4 bytes");
        }
        if self.is_idle(id) {
            return self.fail(PROTOCOL_ERROR, "RST_STREAM on an idle stream");
        }
        let code = be32(p);
        if let Some(s) = self.streams.remove(&id) {
            self.events.push_back(Event::Reset { stream: id, code, by_peer: true });
            self.events.push_back(Event::Closed { stream: id });
            // a stream the peer opened and reset before it was done: work for nothing
            if s.peer_opened {
                self.charge_reset();
            }
        }
    }

    fn on_settings(&mut self, flags: u8, id: u32, p: &[u8]) {
        if id != 0 {
            return self.fail(PROTOCOL_ERROR, "SETTINGS on a stream");
        }
        if flags & ACK != 0 {
            if !p.is_empty() {
                return self.fail(FRAME_SIZE_ERROR, "SETTINGS ACK with a payload");
            }
            if self.settings_unacked > 0 {
                self.settings_unacked -= 1;
                // the peer has this side's settings now
                self.dec.set_max_table(self.cfg.header_table as usize);
            } else {
                // an ACK of nothing asked: work for no one, as much noise as a PING
                self.noise();
            }
            return;
        }
        if p.len() % 6 != 0 {
            return self.fail(FRAME_SIZE_ERROR, "SETTINGS not of 6-byte entries");
        }
        self.noise();
        for e in p.chunks(6) {
            let (key, v) = (u16::from_be_bytes([e[0], e[1]]), be32(&e[2..6]));
            match key {
                SETTINGS_HEADER_TABLE_SIZE => self.enc.set_max_table(v as usize),
                SETTINGS_ENABLE_PUSH => {
                    if v > 1 || (self.role == Role::Client && v != 0) {
                        return self.fail(PROTOCOL_ERROR, "SETTINGS_ENABLE_PUSH other than 0 from a server, or past 1");
                    }
                }
                SETTINGS_MAX_CONCURRENT_STREAMS => self.peer_max_concurrent = v,
                SETTINGS_INITIAL_WINDOW_SIZE => {
                    if v as i64 > MAX_WINDOW {
                        return self.fail(FLOW_CONTROL_ERROR, "SETTINGS_INITIAL_WINDOW_SIZE past 2^31 - 1");
                    }
                    let delta = v as i64 - self.peer_initial;
                    self.peer_initial = v as i64;
                    // a stream whose sending side ended sends nothing more: its window is left
                    // as it is (RFC 9113 6.9.2 is about windows still used), as WINDOW_UPDATE
                    // leaves it
                    for s in self.streams.values_mut() {
                        if s.local_end {
                            continue;
                        }
                        s.send_win += delta;
                        if s.send_win > MAX_WINDOW {
                            return self.fail(FLOW_CONTROL_ERROR, "a window past 2^31 - 1");
                        }
                    }
                }
                SETTINGS_MAX_FRAME_SIZE => {
                    if !(DEFAULT_FRAME..=MAX_FRAME_LIMIT).contains(&v) {
                        return self.fail(PROTOCOL_ERROR, "SETTINGS_MAX_FRAME_SIZE out of range");
                    }
                    self.peer_max_frame = v;
                }
                SETTINGS_ENABLE_CONNECT_PROTOCOL if v > 1 => {
                    return self.fail(PROTOCOL_ERROR, "SETTINGS_ENABLE_CONNECT_PROTOCOL past 1");
                }
                _ => {}
            }
        }
        self.put(SETTINGS, ACK, 0, &[]);
        self.flush_all();
    }

    fn on_ping(&mut self, flags: u8, id: u32, p: &[u8]) {
        if id != 0 {
            return self.fail(PROTOCOL_ERROR, "PING on a stream");
        }
        if p.len() != 8 {
            return self.fail(FRAME_SIZE_ERROR, "PING not of 8 bytes");
        }
        let mut d = [0u8; 8];
        d.copy_from_slice(p);
        // an ACK is as much noise as a PING (it carries no work either): both count
        self.noise();
        if self.dead {
            return;
        }
        if flags & ACK != 0 {
            self.events.push_back(Event::Pong(d));
        } else {
            self.put(PING, ACK, 0, &d);
        }
    }

    fn on_goaway(&mut self, id: u32, p: &[u8]) {
        if id != 0 {
            return self.fail(PROTOCOL_ERROR, "GOAWAY on a stream");
        }
        if p.len() < 8 {
            return self.fail(FRAME_SIZE_ERROR, "GOAWAY shorter than 8 bytes");
        }
        let (last, code) = (be32(p) & 0x7fff_ffff, be32(&p[4..8]));
        let last = self.goaway_got.map_or(last, |l| l.min(last));
        self.goaway_got = Some(last);
        let debug = p[8..p.len().min(8 + MAX_DEBUG)].to_vec();
        self.events.push_back(Event::GoAway { last, code, debug });
        // this side's streams above last were not taken: they may be sent again
        let gone: Vec<u32> = self.streams.iter().filter(|(i, s)| !s.peer_opened && **i > last).map(|(&i, _)| i).collect();
        for i in gone {
            self.streams.remove(&i);
            self.events.push_back(Event::Reset { stream: i, code: REFUSED_STREAM, by_peer: true });
            self.events.push_back(Event::Closed { stream: i });
        }
        if code != NO_ERROR {
            self.dead = true;
        }
    }

    fn on_window(&mut self, id: u32, p: &[u8]) {
        if p.len() != 4 {
            return self.fail(FRAME_SIZE_ERROR, "WINDOW_UPDATE not of 4 bytes");
        }
        let inc = (be32(p) & 0x7fff_ffff) as i64;
        if id == 0 {
            if inc == 0 {
                return self.fail(PROTOCOL_ERROR, "WINDOW_UPDATE of 0 for the connection");
            }
            self.conn_send += inc;
            if self.conn_send > MAX_WINDOW {
                return self.fail(FLOW_CONTROL_ERROR, "the connection's window past 2^31 - 1");
            }
            return self.flush_all();
        }
        if self.is_idle(id) {
            return self.fail(PROTOCOL_ERROR, "WINDOW_UPDATE on an idle stream");
        }
        let Some(s) = self.streams.get_mut(&id) else { return };
        if inc == 0 {
            return self.stream_error(id, PROTOCOL_ERROR);
        }
        // a stream done sending (half-closed local) may take late updates without heed (RFC
        // 9113 5.1): its window is used no more, so no overflow of it is an error either
        if s.local_end {
            return;
        }
        s.send_win += inc;
        if s.send_win > MAX_WINDOW {
            return self.stream_error(id, FLOW_CONTROL_ERROR);
        }
        self.flush(id);
    }

    // ------------------------------------------------------------ windows

    /// n bytes of the connection's window come back
    fn free_conn(&mut self, n: u32) {
        self.conn_freed = self.conn_freed.saturating_add(n);
        if self.conn_freed >= self.cfg.conn_window / 2 && !self.dead {
            let n = self.conn_freed;
            self.conn_freed = 0;
            self.conn_recv += n as i64;
            self.put(WINDOW_UPDATE, 0, 0, &n.to_be_bytes());
        }
    }

    /// n bytes of a stream's data were taken: its window and the connection's open again
    fn give_back(&mut self, id: u32, n: u32) {
        self.free_conn(n);
        let half = self.cfg.initial_window / 2;
        let Some(s) = self.streams.get_mut(&id) else { return };
        s.freed = s.freed.saturating_add(n);
        if s.freed >= half && !s.remote_end {
            let n = s.freed;
            s.freed = 0;
            s.recv_win += n as i64;
            self.put(WINDOW_UPDATE, 0, id, &n.to_be_bytes());
        }
    }

    /// with auto_window false: the embedder took n bytes of a stream's data
    pub fn consumed(&mut self, stream: u32, n: usize) {
        if !self.dead {
            self.give_back(stream, n as u32);
        }
    }

    // ------------------------------------------------------------ what goes

    /// a header block as HEADERS and CONTINUATIONs
    fn send_block(&mut self, id: u32, fields: &[Field], end: bool) {
        let mut block = Vec::new();
        self.enc.encode(fields, &mut block);
        let max = self.peer_max_frame as usize;
        let mut chunks = block.chunks(max).peekable();
        let first = chunks.next().unwrap_or(&[]);
        let one = chunks.peek().is_none();
        let flags = if end { END_STREAM } else { 0 } | if one { END_HEADERS } else { 0 };
        self.put(HEADERS, flags, id, first);
        while let Some(c) = chunks.next() {
            let flags = if chunks.peek().is_none() { END_HEADERS } else { 0 };
            self.put(CONTINUATION, flags, id, c);
        }
    }

    /// a client's request on a new stream -> its id (None: no stream may open now)
    pub fn request(&mut self, fields: &[Field], end: bool) -> Option<u32> {
        if !self.can_request() {
            return None;
        }
        let id = self.next_own;
        self.next_own += 2;
        let mut s = Stream::new(self.peer_initial, self.cfg.initial_window as i64, false);
        s.local_end = end;
        s.no_content = get(fields, b":method") == Some(b"HEAD");
        self.streams.insert(id, s);
        self.send_block(id, fields, end);
        Some(id)
    }

    /// a server's final answer head on a stream (end: no body; a 204 or 304 has none, nor trailers:
    /// without `end` it is refused, and so is a 1xx: informational's, and a head the client would
    /// find malformed: check_fields) -> whether it went (refused: another may still go)
    pub fn respond(&mut self, stream: u32, fields: &[Field], end: bool) -> bool {
        if self.dead || (!end && head_alone(fields)) || interim(fields) || check_fields(fields, Kind::Response).is_some() {
            return false;
        }
        let Some(s) = self.streams.get_mut(&stream) else { return false };
        if self.role != Role::Server || s.local_end || s.head_sent || !length_holds(fields, end, s.to_head) {
            return false;
        }
        s.head_sent = true;
        s.local_end = end;
        if end {
            // (what was given to send before goes with a body alone)
            s.pending.clear();
        }
        self.send_block(stream, fields, end);
        // what was given to send before the head goes behind it now
        self.flush(stream);
        self.maybe_close(stream);
        true
    }

    /// a server's 1xx head (103 Early Hints, 100 Continue; no 101, which HTTP/2 has not) -> whether it
    /// went; another status is refused (respond's), and so is a malformed head
    pub fn informational(&mut self, stream: u32, fields: &[Field]) -> bool {
        if !interim(fields) || get(fields, b":status") == Some(b"101") || check_fields(fields, Kind::Response).is_some() {
            return false;
        }
        if self.dead || self.role != Role::Server || self.streams.get(&stream).is_none_or(|s| s.local_end || s.head_sent) {
            return false;
        }
        self.send_block(stream, fields, false);
        true
    }

    /// data on a stream (what the windows do not take waits, and at a server what comes before its
    /// final head; an answer to HEAD takes none)
    pub fn send(&mut self, stream: u32, data: &[u8]) {
        // a dead connection sends nothing more: nothing is kept for it either
        if self.dead {
            return;
        }
        if let Some(s) = self.streams.get_mut(&stream) {
            if !s.local_end && !s.end_after && !s.to_head {
                s.pending.extend(data);
                self.flush(stream);
            }
        }
    }

    /// the end of this side's message on a stream, after what waits
    pub fn end(&mut self, stream: u32) {
        if let Some(s) = self.streams.get_mut(&stream) {
            s.end_after = true;
            self.flush(stream);
        }
    }

    /// trailers, the end of this side's message, after what waits
    pub fn trailers(&mut self, stream: u32, fields: &[Field]) {
        if let Some(s) = self.streams.get_mut(&stream) {
            if !s.local_end && !s.end_after {
                s.trailers_after = Some(fields.to_vec());
                s.end_after = true;
                self.flush(stream);
            }
        }
    }

    /// DATA frames of a client's request that take_out gave and that went nowhere (an embedder's queue let
    /// go of them: the request is given up), `bytes` of content in all: they count for the connection's
    /// window no more, which is the other streams' then.  A stream still open is reset first (CANCEL: what
    /// the core holds of it goes too); where the last of those frames ended it here, `rst` tells the server so
    /// (not one that reset the stream itself)
    pub fn withdrawn(&mut self, stream: u32, bytes: usize, rst: bool) {
        if self.dead {
            return;
        }
        if self.streams.contains_key(&stream) {
            self.reset(stream, CANCEL);
        } else if rst {
            self.put(RST_STREAM, 0, stream, &CANCEL.to_be_bytes());
            self.remember(stream);
        }
        self.conn_send += bytes as i64;
        self.flush_all();
    }

    /// a stream ended from this side (CANCEL, NO_ERROR after a whole answer, ...)
    pub fn reset(&mut self, stream: u32, code: u32) {
        if self.streams.remove(&stream).is_some() {
            self.put(RST_STREAM, 0, stream, &code.to_be_bytes());
            self.remember(stream);
            self.events.push_back(Event::Closed { stream });
        }
    }

    /// GOAWAY: no stream above the peer's last is taken; NO_ERROR lets the open ones finish
    pub fn goaway(&mut self, code: u32) {
        // a second NO_ERROR says nothing new; an error after one ends the connection, with the
        // last stream that one announced
        if self.dead || (self.goaway_sent.is_some() && code == NO_ERROR) {
            return;
        }
        let last = self.goaway_sent.unwrap_or(self.last_peer);
        let mut p = Vec::new();
        p.extend_from_slice(&last.to_be_bytes());
        p.extend_from_slice(&code.to_be_bytes());
        frame(&mut self.tx, GOAWAY, 0, 0, &p);
        self.goaway_sent = Some(last);
        if code != NO_ERROR {
            self.dead = true;
        }
    }

    pub fn ping(&mut self, data: [u8; 8]) {
        if !self.dead {
            self.put(PING, 0, 0, &data);
        }
    }

    /// what waits on a stream goes as far as the windows let it; the end and trailers after it
    fn flush(&mut self, id: u32) {
        if self.dead {
            return;
        }
        let max = (self.peer_max_frame as i64).min(MAX_DATA);
        let server = self.role == Role::Server;
        let Some(s) = self.streams.get_mut(&id) else { return };
        if s.local_end || (server && !s.head_sent) {
            return;
        }
        while !s.pending.is_empty() && s.send_win > 0 && self.conn_send > 0 {
            let n = (s.pending.len() as i64).min(max).min(s.send_win).min(self.conn_send) as usize;
            let chunk: Vec<u8> = s.pending.drain(..n).collect();
            let last = s.pending.is_empty() && s.end_after && s.trailers_after.is_none();
            frame(&mut self.tx, DATA, if last { END_STREAM } else { 0 }, id, &chunk);
            s.send_win -= n as i64;
            self.conn_send -= n as i64;
            if last {
                s.local_end = true;
            }
        }
        if s.pending.is_empty() && s.end_after && !s.local_end {
            s.local_end = true;
            match s.trailers_after.take() {
                Some(t) => self.send_block(id, &t, true),
                None => frame(&mut self.tx, DATA, END_STREAM, id, &[]),
            }
        }
        self.maybe_close(id);
    }

    /// every stream's waiting data, in turn, as the windows let it
    fn flush_all(&mut self) {
        let ids: Vec<u32> = self.streams.iter().filter(|(_, s)| !s.pending.is_empty() || (s.end_after && !s.local_end)).map(|(&i, _)| i).collect();
        for id in ids {
            self.flush(id);
        }
    }

    /// a stream done both ways goes, and a stream that ended normally earns its budget back (not one
    /// whose request was refused: a peer would pay for its resets with them)
    fn maybe_close(&mut self, id: u32) {
        if self.streams.get(&id).is_some_and(|s| s.local_end && s.remote_end && s.pending.is_empty()) {
            let refused = self.streams.remove(&id).is_some_and(|s| s.refused);
            self.events.push_back(Event::Closed { stream: id });
            if !refused {
                self.earn(1, 0);
            }
        }
    }
}
