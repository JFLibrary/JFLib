// h3 -- HTTP/3 without I/O (RFC 9114) on top of netpkt::quic: the control streams with SETTINGS
// and GOAWAY, QPACK's encoder and decoder streams (netpkt::qpack, with a dynamic table both
// ways), request streams with HEADERS, DATA and trailers, interim responses
//
//   Conn::new(quic, cfg)                  over a QUIC connection whose ALPN is "h3" (client or
//                                         server as the QUIC connection is)
//   recv / send / timeout / on_timeout    as netpkt::quic::Conn's, with HTTP/3's work between
//   request(fields, end) -> stream        a client's request (HEADERS)
//   respond / informational / trailers    a server's answer
//   send_body(stream, data, end) -> n     DATA frames as the stream takes them
//   read_body(stream, buf) -> (n, end)    a body as its DATA frames come
//   take_events / reset / goaway / close
//
// Every frame and stream is checked as RFC 9114 says: the first frame of the control stream is
// SETTINGS and no setting of HTTP/2 or twice, one control stream and one QPACK stream of each
// kind per side and none of them closed, no DATA before HEADERS or after trailers, no frame of
// HTTP/2, no push (no MAX_PUSH_ID is sent), content-length against the DATA that came, the
// fields of requests and responses as HTTP/2 checks them (netpkt::h2::check_fields), the size of
// a field section and of a control frame bounded.  Connection errors close the QUIC connection
// with the H3_ code; stream errors reset the stream.

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::string::String;
use alloc::vec::Vec;

use crate::h2::{check_fields, Kind};
use crate::hpack::Field;
use crate::qpack::{Decoded, Decoder, Encoder};
use crate::quic::{self, put_varint, varint_len, Addr, Rd, StreamError};

pub const H3_NO_ERROR: u64 = 0x100;
pub const H3_GENERAL_PROTOCOL_ERROR: u64 = 0x101;
pub const H3_INTERNAL_ERROR: u64 = 0x102;
pub const H3_STREAM_CREATION_ERROR: u64 = 0x103;
pub const H3_CLOSED_CRITICAL_STREAM: u64 = 0x104;
pub const H3_FRAME_UNEXPECTED: u64 = 0x105;
pub const H3_FRAME_ERROR: u64 = 0x106;
pub const H3_EXCESSIVE_LOAD: u64 = 0x107;
pub const H3_ID_ERROR: u64 = 0x108;
pub const H3_SETTINGS_ERROR: u64 = 0x109;
pub const H3_MISSING_SETTINGS: u64 = 0x10a;
pub const H3_REQUEST_REJECTED: u64 = 0x10b;
pub const H3_REQUEST_CANCELLED: u64 = 0x10c;
pub const H3_REQUEST_INCOMPLETE: u64 = 0x10d;
pub const H3_MESSAGE_ERROR: u64 = 0x10e;
pub const H3_CONNECT_ERROR: u64 = 0x10f;
pub const H3_VERSION_FALLBACK: u64 = 0x110;

// frame types (RFC 9114 7.2)
pub const DATA: u64 = 0x00;
pub const HEADERS: u64 = 0x01;
pub const CANCEL_PUSH: u64 = 0x03;
pub const SETTINGS: u64 = 0x04;
pub const PUSH_PROMISE: u64 = 0x05;
pub const GOAWAY: u64 = 0x07;
pub const MAX_PUSH_ID: u64 = 0x0d;

/// what our unidirectional streams may hold back past what QUIC took (a peer that gives no
/// credit for them while its requests make QPACK feedback): past it the connection ends
/// (H3_EXCESSIVE_LOAD) rather than grow, or cut an instruction
const MAX_UNI_BACKLOG: usize = 256 * 1024;

// unidirectional stream types (6.2)
pub const STREAM_CONTROL: u64 = 0x00;
pub const STREAM_PUSH: u64 = 0x01;
pub const STREAM_QPACK_ENCODER: u64 = 0x02;
pub const STREAM_QPACK_DECODER: u64 = 0x03;

// settings (7.2.4.1, RFC 9204 5, RFC 9220)
pub const SETTINGS_QPACK_MAX_TABLE_CAPACITY: u64 = 0x01;
pub const SETTINGS_MAX_FIELD_SECTION_SIZE: u64 = 0x06;
pub const SETTINGS_QPACK_BLOCKED_STREAMS: u64 = 0x07;
pub const SETTINGS_ENABLE_CONNECT_PROTOCOL: u64 = 0x08;
pub const SETTINGS_H3_DATAGRAM: u64 = 0x33;

/// the ALPN name
pub const ALPN: &str = "h3";

/// the name of an HTTP/3 or QPACK error code
pub fn error_name(code: u64) -> &'static str {
    match code {
        H3_NO_ERROR => "H3_NO_ERROR",
        H3_GENERAL_PROTOCOL_ERROR => "H3_GENERAL_PROTOCOL_ERROR",
        H3_INTERNAL_ERROR => "H3_INTERNAL_ERROR",
        H3_STREAM_CREATION_ERROR => "H3_STREAM_CREATION_ERROR",
        H3_CLOSED_CRITICAL_STREAM => "H3_CLOSED_CRITICAL_STREAM",
        H3_FRAME_UNEXPECTED => "H3_FRAME_UNEXPECTED",
        H3_FRAME_ERROR => "H3_FRAME_ERROR",
        H3_EXCESSIVE_LOAD => "H3_EXCESSIVE_LOAD",
        H3_ID_ERROR => "H3_ID_ERROR",
        H3_SETTINGS_ERROR => "H3_SETTINGS_ERROR",
        H3_MISSING_SETTINGS => "H3_MISSING_SETTINGS",
        H3_REQUEST_REJECTED => "H3_REQUEST_REJECTED",
        H3_REQUEST_CANCELLED => "H3_REQUEST_CANCELLED",
        H3_REQUEST_INCOMPLETE => "H3_REQUEST_INCOMPLETE",
        H3_MESSAGE_ERROR => "H3_MESSAGE_ERROR",
        H3_CONNECT_ERROR => "H3_CONNECT_ERROR",
        H3_VERSION_FALLBACK => "H3_VERSION_FALLBACK",
        crate::qpack::QPACK_DECOMPRESSION_FAILED => "QPACK_DECOMPRESSION_FAILED",
        crate::qpack::QPACK_ENCODER_STREAM_ERROR => "QPACK_ENCODER_STREAM_ERROR",
        crate::qpack::QPACK_DECODER_STREAM_ERROR => "QPACK_DECODER_STREAM_ERROR",
        _ => "unknown",
    }
}

/// a reserved frame or stream type or setting (0x1f * N + 0x21, 7.2.8): ignored
pub fn reserved(t: u64) -> bool {
    t >= 0x21 && (t - 0x21) % 0x1f == 0
}

/// the settings of a connection
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Config {
    /// the largest field section we take (SETTINGS_MAX_FIELD_SECTION_SIZE)
    pub max_field_section: usize,
    /// our QPACK decoder's table and blocked streams (SETTINGS_QPACK_*)
    pub qpack_capacity: usize,
    pub qpack_blocked: usize,
    /// what our QPACK encoder uses at most of the peer's table
    pub encoder_capacity: usize,
    /// the largest frame on the control stream
    pub max_control_frame: usize,
    /// a reserved setting and a reserved frame on the control stream (7.2.4.1, 7.2.8)
    pub grease: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { max_field_section: 64 * 1024, qpack_capacity: 4096, qpack_blocked: 16, encoder_capacity: 4096, max_control_frame: 16 * 1024, grease: true }
    }
}

impl Config {
    /// a server: what 0-RTT depends on of these settings, for quic::Config::app_context -- a
    /// ticket is taken for 0-RTT only under the same ones (RFC 9114 7.2.4.2: a client keeps to
    /// the settings it remembers, which must not be past the server's current ones)
    pub fn early_context(&self) -> Vec<u8> {
        let mut v = b"h3 settings ".to_vec();
        for x in [self.max_field_section, self.qpack_capacity, self.qpack_blocked] {
            put_varint(&mut v, x as u64);
        }
        v
    }
}

/// the peer's settings
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub qpack_max_table_capacity: u64,
    /// None: no limit announced
    pub max_field_section_size: Option<u64>,
    pub qpack_blocked_streams: u64,
    pub connect_protocol: bool,
    pub datagram: bool,
}

/// what happened, for the program
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// the head of a request (a server) or of the final response (a client); `end`: no body
    Headers { stream: u64, fields: Vec<Field>, end: bool },
    /// an interim response (1xx) at a client
    Informational { stream: u64, fields: Vec<Field> },
    /// a body has data or its end to read (read_body)
    Data { stream: u64 },
    Trailers { stream: u64, fields: Vec<Field> },
    /// the peer reset the stream, or asked us to stop sending on it, or the message was
    /// malformed (we reset it): the code
    Reset { stream: u64, code: u64, by_peer: bool },
    /// the peer's GOAWAY: the first stream (a server's) it will not take
    GoAway { id: u64 },
    /// the QUIC handshake completed (requests of 1-RTT may go)
    Connected,
    /// a QUIC event the embedder may want (connection IDs, migration, tokens, 0-RTT)
    Quic(quic::Event),
    Closed { app: bool, code: u64, reason: String, by_peer: bool },
}

/// why a call failed
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum H3Error {
    /// the stream's buffer cannot take the frame now: later
    Blocked,
    /// no such stream, or the call does not fit its state
    Stream,
    /// fields that make a malformed message
    Fields(&'static str),
    /// the peer's GOAWAY: no new requests
    GoingAway,
    /// QUIC's limit of streams: later
    StreamLimit,
    /// the peer asked us to stop sending (a server that answered before the whole request
    /// came): the answer may still be read
    Stopped,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum In {
    Head,
    Body,
    Done,
}

/// a request stream
struct Req {
    inbuf: Vec<u8>,
    fin: bool,
    phase: In,
    /// when its first bytes came (a server's request stream; None: none yet, or ours)
    since: Option<u64>,
    data_left: u64,
    blocked: bool,
    content_length: Option<u64>,
    body: u64,
    /// a client's HEAD request, or a 204 or 304: the response has no body
    head: bool,
    /// a 204 or 304: the message ends with its head, no trailers either (RFC 9110 15.3.5, 15.4.5)
    head_alone: bool,
    /// a server: the request is HEAD, its answer has no content (RFC 9110 9.3.2)
    to_head: bool,
    told_data: bool,
    /// our side: the head went, the end went
    sent_head: bool,
    sent_end: bool,
    /// the program was told of the end (Data), and it read the end (read_body)
    told_end: bool,
    read_end: bool,
    /// bytes of an unknown frame still to drop (they are not buffered)
    skip: u64,
}

impl Req {
    fn new() -> Req {
        Req { inbuf: Vec::new(), fin: false, phase: In::Head, since: None, data_left: 0, blocked: false, content_length: None, body: 0, head: false, head_alone: false, to_head: false, told_data: false, sent_head: false, sent_end: false, told_end: false, read_end: false, skip: 0 }
    }
}

/// a peer's unidirectional stream
enum Uni {
    /// its type not yet read
    Unknown(Vec<u8>),
    Control(Vec<u8>),
    Encoder,
    Decoder,
}

/// an HTTP/3 connection
pub struct Conn {
    pub q: quic::Conn,
    server: bool,
    cfg: Config,
    enc: Encoder,
    dec: Decoder,
    control: Option<u64>,
    enc_stream: Option<u64>,
    dec_stream: Option<u64>,
    peer_control: Option<u64>,
    peer_enc: Option<u64>,
    peer_dec: Option<u64>,
    peer_settings: Option<Settings>,
    /// a server: the request streams opened of which nothing came yet
    unbegun: BTreeSet<u64>,
    /// a server's limit for a request head (set_head_timeout)
    head_timeout: Option<u64>,
    uni: BTreeMap<u64, Uni>,
    streams: BTreeMap<u64, Req>,
    events: VecDeque<Event>,
    goaway_sent: Option<u64>,
    /// what our unidirectional streams (control, QPACK) still have to send, in order: QUIC took
    /// less than all of it; and control bytes before the control stream could open (a GOAWAY)
    uni_out: BTreeMap<u64, Vec<u8>>,
    /// uni_out went past MAX_UNI_BACKLOG: the connection ends at the next step that may close it
    backlog_over: bool,
    /// MAX_UNI_BACKLOG (tests set another)
    backlog_limit: usize,
    control_out: Vec<u8>,
    /// a client's MAX_PUSH_ID (never lower than before, RFC 9114 7.2.7)
    max_push: Option<u64>,
    /// bytes of an unknown frame on the peer's control stream still to drop
    ctl_skip: u64,
    goaway_recv: Option<u64>,
    /// the largest request stream a server has seen (for its GOAWAY)
    max_request: Option<u64>,
    started: bool,
    failed: bool,
}

/// a frame's header in `b` -> (type, length, header bytes); None: not whole yet
fn frame_header(b: &[u8]) -> Option<(u64, u64, usize)> {
    let mut r = Rd::new(b);
    let t = r.varint()?;
    let l = r.varint()?;
    Some((t, l, b.len() - r.b.len()))
}

fn put_frame(out: &mut Vec<u8>, t: u64, payload: &[u8]) {
    put_varint(out, t);
    put_varint(out, payload.len() as u64);
    out.extend_from_slice(payload);
}

impl Conn {
    /// HTTP/3 over a QUIC connection (its ALPN "h3"); `server` as the QUIC connection's side
    pub fn new(q: quic::Conn, cfg: Config) -> Conn {
        let server = q.is_server();
        let dec = Decoder::new(cfg.qpack_capacity, cfg.qpack_blocked, cfg.max_field_section);
        let enc = Encoder::new(cfg.encoder_capacity);
        let mut c = Conn {
            q,
            server,
            cfg,
            enc,
            dec,
            control: None,
            enc_stream: None,
            dec_stream: None,
            peer_control: None,
            peer_enc: None,
            peer_dec: None,
            peer_settings: None,
            unbegun: BTreeSet::new(),
            head_timeout: None,
            uni: BTreeMap::new(),
            streams: BTreeMap::new(),
            events: VecDeque::new(),
            goaway_sent: None,
            uni_out: BTreeMap::new(),
            backlog_over: false,
            backlog_limit: MAX_UNI_BACKLOG,
            control_out: Vec::new(),
            max_push: None,
            ctl_skip: 0,
            goaway_recv: None,
            max_request: None,
            started: false,
            failed: false,
        };
        c.start();
        c
    }

    pub fn is_server(&self) -> bool {
        self.server
    }

    /// the peer's SETTINGS, once they came
    pub fn peer_settings(&self) -> Option<Settings> {
        self.peer_settings
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        self.events.drain(..).collect()
    }

    pub fn has_events(&self) -> bool {
        !self.events.is_empty()
    }

    /// the request streams that exist now
    pub fn streams(&self) -> usize {
        self.streams.len()
    }

    /// a request stream is still open (not both ways done, not reset)
    pub fn is_open(&self, stream: u64) -> bool {
        self.streams.contains_key(&stream)
    }

    /// (tests) the sections sent that name the peer's dynamic table and are neither acknowledged nor
    /// cancelled
    #[doc(hidden)]
    pub fn test_open_sections(&self) -> usize {
        self.enc.open_sections()
    }

    /// the entries the peer's QPACK encoder has inserted into this side's table so far
    pub fn peer_inserts(&self) -> u64 {
        self.dec.insert_count()
    }

    // ------------------------------------------------------------------ QUIC's calls

    pub fn recv(&mut self, d: &mut [u8], from: Addr, now: u64) {
        self.q.recv(d, from, now);
        // heads late by now go before what came is read (bytes that finish one after its time
        // do not save it, whenever the timer would have run)
        self.expire_heads(now);
        self.process(now);
    }

    pub fn send(&mut self, buf: &mut [u8], now: u64) -> Option<(usize, Addr)> {
        self.start();
        self.flush_qpack();
        self.check_backlog(now);
        self.q.send(buf, now)
    }

    /// when on_timeout should run: the transport's timer, or a request head's time running out
    /// (set_head_timeout)
    pub fn timeout(&self) -> Option<u64> {
        let head = self.head_timeout.and_then(|to| self.heads_waiting().iter().map(|(_, since)| since.saturating_add(to)).min());
        [self.q.timeout(), head].into_iter().flatten().min()
    }

    pub fn on_timeout(&mut self, now: u64) {
        self.q.on_timeout(now);
        self.expire_heads(now);
        self.process(now);
    }

    /// request heads not whole in time: those streams go (the connection stays)
    fn expire_heads(&mut self, now: u64) {
        if let Some(to) = self.head_timeout {
            let late: Vec<u64> = self.heads_waiting().into_iter().filter(|(_, since)| now >= since.saturating_add(to)).map(|(id, _)| id).collect();
            for id in late {
                self.stream_error(id, H3_REQUEST_INCOMPLETE, now);
            }
        }
    }

    /// a server: microseconds a request stream's head may take from the stream's first bytes until
    /// its fields are read (None: no limit): its HEADERS whole and, when they name dynamic
    /// entries not inserted yet, those inserts (the peer's encoder stream) -- past it the stream
    /// is reset with H3_REQUEST_INCOMPLETE at on_timeout, whatever the program is doing
    pub fn set_head_timeout(&mut self, us: Option<u64>) {
        self.head_timeout = us;
    }

    pub fn close(&mut self, code: u64, reason: &[u8], now: u64) {
        self.q.close(code, reason, now);
        self.process(now);
    }

    fn fail(&mut self, code: u64, why: &'static str, now: u64) {
        if !self.failed {
            self.failed = true;
            self.q.close(code, why.as_bytes(), now);
        }
    }

    // ------------------------------------------------------------------ our streams

    /// our control stream with SETTINGS first, then the QPACK streams, each as soon as QUIC lets
    /// it open (a peer that allows one unidirectional stream at first gets the SETTINGS)
    fn start(&mut self) {
        if self.started {
            return;
        }
        if self.control.is_none() && self.q.can_open(false) > 0 {
            if let Some(c) = self.q.open(false) {
                self.control = Some(c);
                self.send_settings(c);
            }
        }
        if self.control.is_some() && self.enc_stream.is_none() && self.q.can_open(false) > 0 {
            if let Some(e) = self.q.open(false) {
                self.enc_stream = Some(e);
                self.uni_write(e, &[STREAM_QPACK_ENCODER as u8]);
            }
        }
        if self.enc_stream.is_some() && self.dec_stream.is_none() && self.q.can_open(false) > 0 {
            if let Some(d) = self.q.open(false) {
                self.dec_stream = Some(d);
                self.uni_write(d, &[STREAM_QPACK_DECODER as u8]);
            }
        }
        self.started = self.dec_stream.is_some();
    }

    /// the control stream's type, SETTINGS, and what control bytes waited for it (a GOAWAY)
    fn send_settings(&mut self, c: u64) {
        let mut s = Vec::new();
        for (id, v) in [
            (SETTINGS_QPACK_MAX_TABLE_CAPACITY, self.cfg.qpack_capacity as u64),
            (SETTINGS_MAX_FIELD_SECTION_SIZE, self.cfg.max_field_section as u64),
            (SETTINGS_QPACK_BLOCKED_STREAMS, self.cfg.qpack_blocked as u64),
        ] {
            put_varint(&mut s, id);
            put_varint(&mut s, v);
        }
        if self.cfg.grease {
            put_varint(&mut s, 0x1f * 7 + 0x21);
            put_varint(&mut s, 0);
        }
        let mut out = Vec::new();
        put_varint(&mut out, STREAM_CONTROL);
        put_frame(&mut out, SETTINGS, &s);
        if self.cfg.grease {
            put_frame(&mut out, 0x1f * 3 + 0x21, b"jflib");
        }
        // a GOAWAY of before the stream could open follows the SETTINGS
        out.append(&mut self.control_out);
        self.uni_write(c, &out);
    }

    /// bytes for one of our unidirectional streams: after what still waits there, and what QUIC
    /// does not take now waits for the next flush (a cut instruction or frame would break the
    /// peer's state)
    fn uni_write(&mut self, id: u64, data: &[u8]) {
        let mut buf = self.uni_out.remove(&id).unwrap_or_default();
        buf.extend_from_slice(data);
        let n = self.q.write(id, &buf).unwrap_or(0);
        if n < buf.len() {
            self.uni_out.insert(id, buf.split_off(n));
            if self.uni_out.values().map(|b| b.len()).sum::<usize>() > self.backlog_limit {
                self.backlog_over = true;
            }
        }
    }

    /// the backlog of our unidirectional streams past its limit ends the connection
    fn check_backlog(&mut self, now: u64) {
        if self.backlog_over && !self.failed {
            self.fail(H3_EXCESSIVE_LOAD, "our unidirectional streams' backlog past its limit", now);
        }
    }

    /// what waits on our unidirectional streams goes now, as far as QUIC takes it
    fn uni_flush(&mut self) {
        let ids: Vec<u64> = self.uni_out.keys().copied().collect();
        for id in ids {
            self.uni_write(id, &[]);
        }
    }

    /// the QPACK instructions both ways, each taken only once its stream is open (until then
    /// they wait in the encoder or decoder, none lost)
    fn flush_qpack(&mut self) {
        self.uni_flush();
        if let Some(id) = self.enc_stream {
            let e = self.enc.take_instructions();
            if !e.is_empty() {
                self.uni_write(id, &e);
            }
        }
        if let Some(id) = self.dec_stream {
            let d = self.dec.take_instructions();
            if !d.is_empty() {
                self.uni_write(id, &d);
            }
        }
        // instructions whose stream is not open yet (the peer allows no more unidirectional
        // streams) wait in the encoder or decoder: they count toward the backlog too, as many
        // requests' Section Acknowledgments would grow without end
        let held = if self.enc_stream.is_none() { self.enc.waiting() } else { 0 } + if self.dec_stream.is_none() { self.dec.waiting() } else { 0 };
        if held > 0 && self.uni_out.values().map(|b| b.len()).sum::<usize>() + held > self.backlog_limit {
            self.backlog_over = true;
        }
    }

    /// (tests) the limit of what our unidirectional streams keep unsent (MAX_UNI_BACKLOG)
    #[doc(hidden)]
    pub fn test_backlog_limit(&mut self, n: usize) {
        self.backlog_limit = n;
    }

    /// a field section that can go at all: within what the peer takes and what a stream's send buffer
    /// ever holds -> the most its frame takes, and the block where only that estimate is too large: made
    /// of static and literal fields alone, so its size is known and the encoder's state stays
    fn section_fits(&self, fields: &[Field]) -> Result<(usize, Option<Vec<u8>>), H3Error> {
        if let Some(max) = self.peer_settings.and_then(|s| s.max_field_section_size) {
            let size: u64 = fields.iter().map(|f| (f.name.len() + f.value.len() + 32) as u64).sum();
            if size > max {
                return Err(H3Error::Fields("a field section larger than the peer takes"));
            }
        }
        // room for the frame at its largest before the encoder's state changes: encoded and then
        // not sent, its section would wait for an acknowledgement forever (the table's entries it
        // names never evicted, a blocked stream counted).  A field line is at most its name and
        // value and three integers of 10 bytes, the section's prefix two, the frame's header 9
        let worst = fields.iter().map(|f| f.name.len() + f.value.len() + 32).sum::<usize>() + 32;
        // larger than a stream's send buffer can ever hold: not Blocked (it would never go)
        if worst <= self.q.send_capacity() {
            return Ok((worst, None));
        }
        let mut block = Vec::new();
        Encoder::new(0).encode(0, fields, &mut block);
        let size = varint_len(HEADERS) + varint_len(block.len() as u64) + block.len();
        if size > self.q.send_capacity() {
            return Err(H3Error::Fields("a field section larger than a stream's send buffer"));
        }
        Ok((size, Some(block)))
    }

    /// a field section as a HEADERS frame on the stream (whole or not at all)
    fn write_headers(&mut self, id: u64, fields: &[Field]) -> Result<(), H3Error> {
        let (size, made) = self.section_fits(fields)?;
        if self.q.writable(id) < size {
            return Err(H3Error::Blocked);
        }
        let block = made.unwrap_or_else(|| {
            let mut block = Vec::new();
            self.enc.encode(id, fields, &mut block);
            block
        });
        let mut out = Vec::new();
        put_frame(&mut out, HEADERS, &block);
        self.flush_qpack();
        self.q.write(id, &out).map_err(|_| H3Error::Stream)?;
        Ok(())
    }

    /// a client's request -> its stream
    pub fn request(&mut self, fields: &[Field], end: bool) -> Result<u64, H3Error> {
        if self.server {
            return Err(H3Error::Stream);
        }
        if self.goaway_recv.is_some() {
            return Err(H3Error::GoingAway);
        }
        if self.q.is_closing() {
            return Err(H3Error::Closed);
        }
        if let Some(why) = check_fields(fields, Kind::Request) {
            return Err(H3Error::Fields(why));
        }
        // a content-length of digits, the same in every field, and 0 where no content follows: the server
        // would find the request malformed
        if !crate::h2::content_length(fields).is_ok_and(|l| !end || l.is_none_or(|l| l == 0)) {
            return Err(H3Error::Fields("a content-length that is none, or of content where none follows"));
        }
        // (before a stream opens: one the peer allows is used up by it, sent or not)
        self.section_fits(fields)?;
        self.start();
        let id = self.q.open(true).ok_or(H3Error::StreamLimit)?;
        let mut r = Req::new();
        r.head = fields.iter().any(|f| f.name == b":method" && f.value == b"HEAD");
        r.sent_head = true;
        self.streams.insert(id, r);
        if let Err(e) = self.write_headers(id, fields) {
            // nothing of it went: the stream goes, here and in QUIC
            self.reset(id, H3_REQUEST_CANCELLED);
            return Err(e);
        }
        if end {
            self.end_stream(id);
        }
        Ok(id)
    }

    /// a server's final response (`end`: no body; a 204 or 304 has none, nor trailers: without `end`
    /// it is refused)
    pub fn respond(&mut self, stream: u64, fields: &[Field], end: bool) -> Result<(), H3Error> {
        if let Some(why) = check_fields(fields, Kind::Response) {
            return Err(H3Error::Fields(why));
        }
        // the final answer: 1xx goes through informational
        if fields.iter().any(|f| f.name == b":status" && f.value.first() == Some(&b'1')) {
            return Err(H3Error::Fields("a final response with a 1xx status"));
        }
        if !end && crate::h2::head_alone(fields) {
            return Err(H3Error::Fields("a 204 or 304 response ends with its head"));
        }
        let r = self.streams.get(&stream).ok_or(H3Error::Stream)?;
        if !self.server || r.sent_head {
            return Err(H3Error::Stream);
        }
        if !crate::h2::length_holds(fields, end, r.to_head) {
            return Err(H3Error::Fields("a content-length that is none, or of content where none follows"));
        }
        self.write_headers(stream, fields)?;
        if let Some(r) = self.streams.get_mut(&stream) {
            r.sent_head = true;
        }
        if end {
            self.end_stream(stream);
        }
        Ok(())
    }

    /// an interim response (1xx, not 101)
    pub fn informational(&mut self, stream: u64, fields: &[Field]) -> Result<(), H3Error> {
        // the checks of a response (three digits among them), then 1xx other than 101
        if let Some(why) = check_fields(fields, Kind::Response) {
            return Err(H3Error::Fields(why));
        }
        let status = fields.iter().find(|f| f.name == b":status").map(|f| f.value.clone()).unwrap_or_default();
        if status.len() != 3 || status[0] != b'1' || status == b"101" {
            return Err(H3Error::Fields("an interim response is 1xx other than 101"));
        }
        let r = self.streams.get(&stream).ok_or(H3Error::Stream)?;
        if !self.server || r.sent_head {
            return Err(H3Error::Stream);
        }
        self.write_headers(stream, fields)
    }

    /// body bytes as DATA frames -> how many the stream took (0: its buffer is full, later); an answer
    /// to HEAD takes none (an error)
    pub fn send_body(&mut self, stream: u64, data: &[u8], end: bool) -> Result<usize, H3Error> {
        let r = self.streams.get(&stream).ok_or(H3Error::Stream)?;
        if !r.sent_head || r.sent_end {
            return Err(H3Error::Stream);
        }
        if r.to_head && !data.is_empty() {
            return Err(H3Error::Fields("content in an answer to HEAD"));
        }
        // asked to stop: the answer may still be read; the connection ending: nothing goes, a
        // FIN neither (no Ok for an empty last piece)
        match self.q.write(stream, &[]) {
            Err(StreamError::Stopped(_)) => return Err(H3Error::Stopped),
            Err(StreamError::Closed) => return Err(H3Error::Closed),
            _ => {}
        }
        let room = self.q.writable(stream);
        let mut n = 0;
        if !data.is_empty() {
            // the frame's header, then what fits behind it; a piece of a few bytes only where the stream's
            // buffer never has room for more
            let mut take = data.len().min(room.saturating_sub(2));
            while take > 0 && 1 + varint_len(take as u64) + take > room {
                take -= 1;
            }
            if take == 0 || (take < data.len() && room <= 9 && self.q.send_capacity() > 9) {
                return Ok(0);
            }
            let mut out = Vec::with_capacity(take + 9);
            put_varint(&mut out, DATA);
            put_varint(&mut out, take as u64);
            out.extend_from_slice(&data[..take]);
            let w = self.q.write(stream, &out).map_err(|_| H3Error::Stream)?;
            if w != out.len() {
                return Err(H3Error::Stream);
            }
            n = take;
        }
        if end && n == data.len() {
            self.end_stream(stream);
        }
        Ok(n)
    }

    /// trailers, which end the stream
    pub fn trailers(&mut self, stream: u64, fields: &[Field]) -> Result<(), H3Error> {
        if let Some(why) = check_fields(fields, Kind::Trailers) {
            return Err(H3Error::Fields(why));
        }
        let r = self.streams.get(&stream).ok_or(H3Error::Stream)?;
        if !r.sent_head || r.sent_end {
            return Err(H3Error::Stream);
        }
        self.write_headers(stream, fields)?;
        self.end_stream(stream);
        Ok(())
    }

    fn end_stream(&mut self, id: u64) {
        let _ = self.q.finish(id);
        if let Some(r) = self.streams.get_mut(&id) {
            r.sent_end = true;
        }
        self.gc(id);
    }

    /// a stream the program is done with: dropped when its answer came whole, else cancelled
    /// both ways with `code`
    pub fn release(&mut self, stream: u64, code: u64) {
        match self.streams.get(&stream) {
            Some(r) if r.phase == In::Done && r.fin && r.inbuf.is_empty() && r.data_left == 0 => {
                if !r.sent_end {
                    let _ = self.q.reset(stream, code);
                }
                self.streams.remove(&stream);
            }
            // this side's message went whole (a server's early answer): only the rest of the
            // peer's stops -- STOP_SENDING, H3_NO_ERROR from a server (RFC 9114 4.1.1) -- and the
            // answer is not reset
            Some(r) if r.sent_end => {
                let c = if self.server { H3_NO_ERROR } else { code };
                let _ = self.q.stop(stream, c);
                self.forget(stream);
                self.flush_qpack();
            }
            Some(_) => self.reset(stream, code),
            None => {}
        }
    }

    /// a server: the request streams whose head has begun and not been read yet (not whole, or whole
    /// and blocked on QPACK inserts), with when its first bytes came (set_head_timeout's limit counts
    /// from there)
    pub fn heads_waiting(&self) -> Vec<(u64, u64)> {
        if !self.server {
            return Vec::new();
        }
        self.streams.iter().filter(|(_, r)| r.phase == In::Head).filter_map(|(id, r)| r.since.map(|s| (*id, s))).collect()
    }

    /// cancels a request stream both ways
    pub fn reset(&mut self, stream: u64, code: u64) {
        let _ = self.q.reset(stream, code);
        let _ = self.q.stop(stream, code);
        self.forget(stream);
        self.flush_qpack();
    }

    /// a request stream given up: a field section of it the decoder has not finished (blocked,
    /// or not even come) gets a Stream Cancellation (RFC 9204 2.2.2.2), so the peer's encoder
    /// does not keep the entries it may refer to
    fn forget(&mut self, id: u64) {
        self.unbegun.remove(&id);
        if let Some(r) = self.streams.remove(&id) {
            if r.blocked || r.phase != In::Done {
                self.dec.cancel(id);
            }
        }
    }

    /// a server's GOAWAY (no request streams past those it has); a client's says it takes no push
    pub fn goaway(&mut self) {
        let id = if self.server { self.max_request.map_or(0, |m| m + 4) } else { 0 };
        if self.goaway_sent.is_some_and(|g| g <= id) {
            return;
        }
        self.goaway_sent = Some(id);
        let mut p = Vec::new();
        put_varint(&mut p, id);
        let mut out = Vec::new();
        put_frame(&mut out, GOAWAY, &p);
        // whole, after what waits; before the control stream could open: after its SETTINGS
        match self.control {
            Some(c) => self.uni_write(c, &out),
            None => self.control_out.extend_from_slice(&out),
        }
    }

    /// a stream whose both sides are done goes
    fn gc(&mut self, id: u64) {
        if self.streams.get(&id).is_some_and(|r| r.sent_end && r.read_end) {
            self.streams.remove(&id);
        }
    }

    // ------------------------------------------------------------------ what comes

    fn process(&mut self, now: u64) {
        self.start();
        let events = self.q.take_events();
        let mut readable = Vec::new();
        for e in events {
            match e {
                quic::Event::Connected => self.events.push_back(Event::Connected),
                quic::Event::Opened(id) => {
                    if quic::stream::is_uni(id) {
                        self.uni.insert(id, Uni::Unknown(Vec::new()));
                    } else if self.server {
                        if self.goaway_sent.is_some_and(|g| id >= g) {
                            // past our GOAWAY: refused, the client may retry it; its head is not read, so
                            // its encoder hears that its section's references go (RFC 9204 2.2.2.2)
                            let _ = self.q.reset(id, H3_REQUEST_REJECTED);
                            let _ = self.q.stop(id, H3_REQUEST_REJECTED);
                            self.dec.cancel(id);
                            continue;
                        }
                        self.max_request = Some(self.max_request.map_or(id, |m| m.max(id)));
                        self.streams.insert(id, Req::new());
                        self.unbegun.insert(id);
                    } else {
                        // servers open no bidirectional streams (6.1)
                        self.fail(H3_STREAM_CREATION_ERROR, "a bidirectional stream opened by the server", now);
                    }
                    readable.push(id);
                }
                quic::Event::Readable(id) => readable.push(id),
                // a server that answered early stops the request's body with H3_NO_ERROR: the
                // answer is still read (RFC 9114 4.1.1)
                quic::Event::Stopped { id, code: H3_NO_ERROR } if !self.server && self.streams.contains_key(&id) => {}
                quic::Event::Reset { id, code } | quic::Event::Stopped { id, code } => {
                    // a critical stream of the peer's reset, or one of ours stopped (6.2.1)
                    if [self.peer_control, self.peer_enc, self.peer_dec, self.control, self.enc_stream, self.dec_stream].contains(&Some(id)) {
                        self.fail(H3_CLOSED_CRITICAL_STREAM, "a critical stream reset or stopped", now);
                    } else if self.streams.contains_key(&id) {
                        self.events.push_back(Event::Reset { stream: id, code, by_peer: true });
                        // both halves go: the reset read (or the rest stopped) in QUIC too, so
                        // the stream's place comes free there
                        let _ = self.q.reset(id, H3_REQUEST_CANCELLED);
                        let _ = self.q.stop(id, H3_REQUEST_CANCELLED);
                        self.forget(id);
                    } else if quic::stream::is_uni(id) && self.uni.remove(&id).is_some() {
                        // another unidirectional stream of the peer's that ended in a reset
                        let _ = self.q.stop(id, H3_NO_ERROR);
                    }
                }
                quic::Event::Closed { app, code, reason, by_peer } => self.events.push_back(Event::Closed { app, code, reason, by_peer }),
                other => self.events.push_back(Event::Quic(other)),
            }
        }
        // a request begins with its first bytes, not with the stream's opening: QUIC opens the lower
        // streams with a higher one, and theirs may come later
        if !self.unbegun.is_empty() {
            let begun: Vec<u64> = self.unbegun.iter().copied().filter(|id| self.q.stream_begun(*id)).collect();
            for id in begun {
                self.unbegun.remove(&id);
                if let Some(r) = self.streams.get_mut(&id) {
                    r.since = Some(now);
                }
            }
        }
        readable.sort_unstable();
        readable.dedup();
        for id in readable {
            if self.q.is_closing() {
                break;
            }
            if quic::stream::is_uni(id) {
                self.read_uni(id, now);
            } else if self.streams.contains_key(&id) {
                self.pull(id, now);
            }
        }
        // sections the encoder stream unblocked -- none once the connection failed (a bad
        // instruction after the insert that unblocked them)
        for id in self.dec.unblocked() {
            if self.failed {
                break;
            }
            if let Some(r) = self.streams.get_mut(&id) {
                r.blocked = false;
                self.headers(id, &[], now);
                self.pull(id, now);
            }
        }
        self.flush_qpack();
        self.check_backlog(now);
    }

    fn read_uni(&mut self, id: u64, now: u64) {
        let mut buf = [0u8; 4096];
        loop {
            let (n, fin) = match self.q.read(id, &mut buf) {
                Ok(r) => r,
                Err(StreamError::Reset(_)) => {
                    if [self.peer_control, self.peer_enc, self.peer_dec].contains(&Some(id)) {
                        self.fail(H3_CLOSED_CRITICAL_STREAM, "a critical stream reset", now);
                    }
                    self.uni.remove(&id);
                    return;
                }
                Err(_) => return,
            };
            if n > 0 {
                self.uni_bytes(id, &buf[..n], now);
            }
            if fin {
                // a control frame cut short by the clean end is a frame error (RFC 9114 7.1),
                // the end at a frame's border the critical stream's
                let cut = Some(id) == self.peer_control && (self.ctl_skip > 0 || matches!(self.uni.get(&id), Some(Uni::Control(b)) if !b.is_empty()));
                if cut {
                    self.fail(H3_FRAME_ERROR, "a control frame cut short by the stream's end", now);
                } else if [self.peer_control, self.peer_enc, self.peer_dec].contains(&Some(id)) {
                    self.fail(H3_CLOSED_CRITICAL_STREAM, "a critical stream ended", now);
                }
                self.uni.remove(&id);
                return;
            }
            if n == 0 || self.q.is_closing() {
                return;
            }
        }
    }

    fn uni_bytes(&mut self, id: u64, b: &[u8], now: u64) {
        let Some(u) = self.uni.get_mut(&id) else { return };
        match u {
            Uni::Unknown(pre) => {
                pre.extend_from_slice(b);
                let mut r = Rd::new(pre);
                let Some(t) = r.varint() else { return };
                let rest = Vec::from(r.b);
                match t {
                    STREAM_CONTROL => {
                        if self.peer_control.is_some() {
                            return self.fail(H3_STREAM_CREATION_ERROR, "a second control stream", now);
                        }
                        self.peer_control = Some(id);
                        self.uni.insert(id, Uni::Control(Vec::new()));
                    }
                    STREAM_QPACK_ENCODER => {
                        if self.peer_enc.is_some() {
                            return self.fail(H3_STREAM_CREATION_ERROR, "a second QPACK encoder stream", now);
                        }
                        self.peer_enc = Some(id);
                        self.uni.insert(id, Uni::Encoder);
                    }
                    STREAM_QPACK_DECODER => {
                        if self.peer_dec.is_some() {
                            return self.fail(H3_STREAM_CREATION_ERROR, "a second QPACK decoder stream", now);
                        }
                        self.peer_dec = Some(id);
                        self.uni.insert(id, Uni::Decoder);
                    }
                    STREAM_PUSH => {
                        // a client allows no push (no MAX_PUSH_ID); a server gets none
                        let code = if self.server { H3_STREAM_CREATION_ERROR } else { H3_ID_ERROR };
                        return self.fail(code, "a push stream", now);
                    }
                    _ => {
                        // unknown and reserved types: not read (6.2); QUIC takes care of the
                        // rest of the stream, nothing of it is kept here
                        let _ = self.q.stop(id, H3_STREAM_CREATION_ERROR);
                        self.uni.remove(&id);
                        return;
                    }
                }
                if !rest.is_empty() {
                    self.uni_bytes(id, &rest, now);
                }
            }
            Uni::Control(buf) => {
                buf.extend_from_slice(b);
                self.control_frames(id, now);
            }
            Uni::Encoder => {
                if let Err(e) = self.dec.on_encoder(b) {
                    self.fail(e.code, e.why, now);
                }
            }
            Uni::Decoder => {
                if let Err(e) = self.enc.on_decoder(b) {
                    self.fail(e.code, e.why, now);
                }
            }
        }
    }

    fn control_frames(&mut self, id: u64, now: u64) {
        loop {
            // the rest of an unknown frame: dropped as it comes
            if self.ctl_skip > 0 {
                let Some(Uni::Control(b)) = self.uni.get_mut(&id) else { return };
                let n = self.ctl_skip.min(b.len() as u64);
                b.drain(..n as usize);
                self.ctl_skip -= n;
                if self.ctl_skip > 0 {
                    return;
                }
            }
            let Some(Uni::Control(buf)) = self.uni.get(&id) else { return };
            let Some((t, len, h)) = frame_header(buf) else {
                if buf.len() > 16 {
                    self.fail(H3_FRAME_ERROR, "a control frame header that cannot be read", now);
                }
                return;
            };
            // after SETTINGS an unknown or reserved frame of any length is dropped as it comes
            // (7.2.8); the size limit holds for the frames this side reads
            let known = [SETTINGS, GOAWAY, MAX_PUSH_ID, CANCEL_PUSH, DATA, HEADERS, PUSH_PROMISE, 0x02, 0x06, 0x08, 0x09].contains(&t);
            if !known && self.peer_settings.is_some() {
                let n = (buf.len() - h).min(len.min(usize::MAX as u64) as usize);
                if let Some(Uni::Control(b)) = self.uni.get_mut(&id) {
                    b.drain(..h + n);
                }
                self.ctl_skip = len - n as u64;
                continue;
            }
            // the first frame is SETTINGS (6.2.1), known by its type, whatever its length
            let first = self.peer_settings.is_none();
            if first && t != SETTINGS {
                return self.fail(H3_MISSING_SETTINGS, "the control stream does not begin with SETTINGS", now);
            }
            if len > self.cfg.max_control_frame as u64 {
                return self.fail(H3_EXCESSIVE_LOAD, "a control frame too large", now);
            }
            if (buf.len() as u64) < h as u64 + len {
                return;
            }
            let payload: Vec<u8> = buf[h..h + len as usize].to_vec();
            if let Some(Uni::Control(b)) = self.uni.get_mut(&id) {
                b.drain(..h + len as usize);
            }
            match t {
                SETTINGS if first => {
                    if let Err(why) = self.settings(&payload) {
                        return self.fail(H3_SETTINGS_ERROR, why, now);
                    }
                }
                SETTINGS | DATA | HEADERS | PUSH_PROMISE | 0x02 | 0x06 | 0x08 | 0x09 => {
                    return self.fail(H3_FRAME_UNEXPECTED, "a frame the control stream must not carry", now);
                }
                GOAWAY => {
                    let mut r = Rd::new(&payload);
                    let Some(g) = r.varint().filter(|_| r.is_empty()) else { return self.fail(H3_FRAME_ERROR, "GOAWAY", now) };
                    // a server's: a client's bidirectional stream ID, never larger than before
                    if !self.server && (g % 4 != 0) {
                        return self.fail(H3_ID_ERROR, "GOAWAY with an ID that is no request stream", now);
                    }
                    if self.goaway_recv.is_some_and(|p| g > p) {
                        return self.fail(H3_ID_ERROR, "GOAWAY with a larger ID than before", now);
                    }
                    self.goaway_recv = Some(g);
                    self.events.push_back(Event::GoAway { id: g });
                    // a client's requests at or past it are not processed (RFC 9114 5.2): refused,
                    // to go again; those below it go on
                    if !self.server {
                        let gone: Vec<u64> = self.streams.keys().copied().filter(|s| *s >= g).collect();
                        for s in gone {
                            self.events.push_back(Event::Reset { stream: s, code: H3_REQUEST_REJECTED, by_peer: true });
                            let _ = self.q.reset(s, H3_REQUEST_CANCELLED);
                            let _ = self.q.stop(s, H3_REQUEST_CANCELLED);
                            self.forget(s);
                        }
                    }
                }
                MAX_PUSH_ID => {
                    if !self.server {
                        return self.fail(H3_FRAME_UNEXPECTED, "MAX_PUSH_ID from a server", now);
                    }
                    // one push ID, never lower than before (RFC 9114 7.2.7), though no push goes
                    let mut r = Rd::new(&payload);
                    let Some(m) = r.varint().filter(|_| r.is_empty()) else { return self.fail(H3_FRAME_ERROR, "MAX_PUSH_ID", now) };
                    if self.max_push.is_some_and(|p| m < p) {
                        return self.fail(H3_ID_ERROR, "MAX_PUSH_ID lower than before", now);
                    }
                    self.max_push = Some(m);
                }
                CANCEL_PUSH => {
                    // one push ID and nothing more (else the frame is malformed); no push was
                    // ever allowed: any ID is past the limit
                    let mut r = Rd::new(&payload);
                    if r.varint().filter(|_| r.is_empty()).is_none() {
                        return self.fail(H3_FRAME_ERROR, "CANCEL_PUSH", now);
                    }
                    return self.fail(H3_ID_ERROR, "CANCEL_PUSH without push", now);
                }
                _ => {} // unknown and reserved frames are ignored
            }
        }
    }

    fn settings(&mut self, b: &[u8]) -> Result<(), &'static str> {
        let mut s = Settings::default();
        let mut seen = BTreeSet::new();
        let mut r = Rd::new(b);
        while !r.is_empty() {
            let id = r.varint().ok_or("a setting cut short")?;
            let v = r.varint().ok_or("a setting cut short")?;
            if !seen.insert(id) {
                return Err("a setting twice");
            }
            match id {
                0x02..=0x05 => return Err("a setting of HTTP/2"),
                SETTINGS_QPACK_MAX_TABLE_CAPACITY => s.qpack_max_table_capacity = v,
                SETTINGS_MAX_FIELD_SECTION_SIZE => s.max_field_section_size = Some(v),
                SETTINGS_QPACK_BLOCKED_STREAMS => s.qpack_blocked_streams = v,
                SETTINGS_ENABLE_CONNECT_PROTOCOL => {
                    if v > 1 {
                        return Err("SETTINGS_ENABLE_CONNECT_PROTOCOL other than 0 or 1");
                    }
                    s.connect_protocol = v == 1;
                }
                SETTINGS_H3_DATAGRAM => {
                    if v > 1 {
                        return Err("SETTINGS_H3_DATAGRAM other than 0 or 1");
                    }
                    s.datagram = v == 1;
                }
                _ => {}
            }
        }
        self.enc.set_peer(s.qpack_max_table_capacity, s.qpack_blocked_streams);
        self.peer_settings = Some(s);
        Ok(())
    }

    /// reads a request stream's frames up to the next DATA payload (or a HEADERS that waits for
    /// QPACK, or the end)
    fn pull(&mut self, id: u64, now: u64) {
        loop {
            if self.q.is_closing() {
                return;
            }
            let Some(r) = self.streams.get_mut(&id) else { return };
            if r.blocked {
                return;
            }
            if r.data_left > 0 {
                if !r.told_data {
                    r.told_data = true;
                    self.events.push_back(Event::Data { stream: id });
                }
                return;
            }
            // the rest of an unknown frame: dropped as it comes
            if r.skip > 0 {
                let n = r.skip.min(r.inbuf.len() as u64);
                r.inbuf.drain(..n as usize);
                r.skip -= n;
                if r.skip > 0 {
                    let want = r.skip.min(4096) as usize;
                    if self.fill(id, want) == 0 {
                        return self.end_of(id, now);
                    }
                }
                continue;
            }
            // a frame header (read more when it is not whole)
            let header = frame_header(&r.inbuf);
            let Some((t, len, h)) = header else {
                if r.inbuf.len() >= 16 {
                    return self.stream_error(id, H3_FRAME_ERROR, now);
                }
                if self.fill(id, 16) == 0 {
                    return self.end_of(id, now);
                }
                continue;
            };
            match t {
                DATA => {
                    let r = self.streams.get_mut(&id).expect("stream");
                    if r.phase != In::Body {
                        return self.fail(H3_FRAME_UNEXPECTED, "DATA before HEADERS or after trailers", now);
                    }
                    r.inbuf.drain(..h);
                    r.data_left = len;
                    r.body += len;
                    if r.content_length.is_some_and(|c| r.body > c) {
                        return self.stream_error(id, H3_MESSAGE_ERROR, now);
                    }
                    if r.head && !self.server && len > 0 {
                        return self.stream_error(id, H3_MESSAGE_ERROR, now);
                    }
                }
                HEADERS => {
                    // the encoded section's bound, from the largest field list this side takes
                    // (names and values 32 each, decoded): a Huffman code takes up to 30 bits a
                    // byte, a field line's prefixes fewer bytes than its 32 -- 4 times it and the
                    // section's prefix; QPACK checks the decoded size
                    if len > (self.cfg.max_field_section as u64).saturating_mul(4).saturating_add(64) {
                        return self.stream_error(id, H3_EXCESSIVE_LOAD, now);
                    }
                    // (a length a 32-bit target cannot index: past any limit, the same refusal)
                    let Some(need) = usize::try_from(len).ok().and_then(|l| l.checked_add(h)) else {
                        return self.stream_error(id, H3_EXCESSIVE_LOAD, now);
                    };
                    if self.streams.get(&id).is_some_and(|r| r.inbuf.len() < need) {
                        if self.fill(id, need) == 0 {
                            return self.end_of(id, now);
                        }
                        continue;
                    }
                    let section: Vec<u8> = {
                        let r = self.streams.get_mut(&id).expect("stream");
                        let s = r.inbuf[h..need].to_vec();
                        r.inbuf.drain(..need);
                        s
                    };
                    self.headers(id, &section, now);
                }
                CANCEL_PUSH | SETTINGS | GOAWAY | MAX_PUSH_ID | 0x02 | 0x06 | 0x08 | 0x09 => {
                    return self.fail(H3_FRAME_UNEXPECTED, "a frame a request stream must not carry", now);
                }
                PUSH_PROMISE => {
                    // a server's push was never allowed; a client sends none
                    let code = if self.server { H3_FRAME_UNEXPECTED } else { H3_ID_ERROR };
                    return self.fail(code, "PUSH_PROMISE", now);
                }
                _ => {
                    // unknown and reserved frames (padding among them, RFC 9114 7.2.8) are
                    // dropped as they come, of any length: what is here now, the rest counted
                    // off as it comes (Req::skip)
                    let r = self.streams.get_mut(&id).expect("stream");
                    let have = (r.inbuf.len() - h) as u64;
                    let n = have.min(len);
                    r.inbuf.drain(..h + n as usize);
                    r.skip = len - n;
                }
            }
        }
    }

    /// reads more of the stream into its buffer, until it holds `want` bytes (or no more come
    /// now, or the end) -> the bytes read
    fn fill(&mut self, id: u64, want: usize) -> usize {
        let mut buf = [0u8; 4096];
        let mut got = 0;
        loop {
            let Some(r) = self.streams.get_mut(&id) else { return got };
            if r.inbuf.len() >= want || r.fin {
                return got;
            }
            let room = (want - r.inbuf.len()).min(buf.len());
            match self.q.read(id, &mut buf[..room]) {
                Ok((n, fin)) => {
                    let r = self.streams.get_mut(&id).expect("stream");
                    r.inbuf.extend_from_slice(&buf[..n]);
                    r.fin |= fin;
                    got += n;
                    if n == 0 && !fin {
                        return got;
                    }
                }
                Err(_) => return got,
            }
        }
    }

    /// the stream has no more frames now: its end, if it came
    fn end_of(&mut self, id: u64, now: u64) {
        let Some(r) = self.streams.get_mut(&id) else { return };
        if !r.fin {
            return;
        }
        // a frame cut short by a clean end of the stream: a connection error (RFC 9114 7.1)
        if !r.inbuf.is_empty() || r.skip > 0 {
            return self.fail(H3_FRAME_ERROR, "a frame cut short by its stream's end", now);
        }
        match r.phase {
            In::Head => {
                if self.server {
                    // a request without a head
                    return self.stream_error(id, H3_REQUEST_INCOMPLETE, now);
                }
                return self.stream_error(id, H3_MESSAGE_ERROR, now);
            }
            In::Body | In::Done => {
                if r.content_length.is_some_and(|c| c != r.body) && !(r.head && !self.server) {
                    return self.stream_error(id, H3_MESSAGE_ERROR, now);
                }
                r.phase = In::Done;
                if !r.told_end {
                    r.told_end = true;
                    self.events.push_back(Event::Data { stream: id });
                }
                self.gc(id);
            }
        }
    }

    fn stream_error(&mut self, id: u64, code: u64, _now: u64) {
        self.reset(id, code);
        self.events.push_back(Event::Reset { stream: id, code, by_peer: false });
    }

    /// a HEADERS frame's field section (empty: the one QPACK kept, now unblocked)
    fn headers(&mut self, id: u64, section: &[u8], now: u64) {
        let decoded = match self.dec.decode(id, section) {
            Ok(d) => d,
            Err(e) => return self.fail(e.code, e.why, now),
        };
        let fields = match decoded {
            Decoded::Blocked => {
                if let Some(r) = self.streams.get_mut(&id) {
                    r.blocked = true;
                }
                return;
            }
            Decoded::Fields(f) => f,
        };
        let server = self.server;
        let Some(r) = self.streams.get_mut(&id) else { return };
        match r.phase {
            In::Head => {
                let kind = if server { Kind::Request } else { Kind::Response };
                if check_fields(&fields, kind).is_some() {
                    return self.stream_error(id, H3_MESSAGE_ERROR, now);
                }
                r.to_head = server && fields.iter().any(|f| f.name == b":method" && f.value == b"HEAD");
                if !server {
                    let status = fields.iter().find(|f| f.name == b":status").map(|f| f.value.clone()).unwrap_or_default();
                    if status.len() != 3 || !status.iter().all(|c| c.is_ascii_digit()) {
                        return self.stream_error(id, H3_MESSAGE_ERROR, now);
                    }
                    if status[0] == b'1' {
                        if status == b"101" {
                            return self.stream_error(id, H3_MESSAGE_ERROR, now);
                        }
                        self.events.push_back(Event::Informational { stream: id, fields });
                        return;
                    }
                    if crate::h2::head_alone(&fields) {
                        r.head = true; // no body, content-length not checked
                        r.head_alone = true;
                    }
                }
                // by value, as HTTP/2's (leading zeros, the same number repeated)
                match crate::h2::content_length(&fields) {
                    Ok(v) => r.content_length = v,
                    Err(()) => return self.stream_error(id, H3_MESSAGE_ERROR, now),
                }
                r.phase = In::Body;
                let end = r.fin && r.inbuf.is_empty() && self.q.readable(id) == 0;
                if end {
                    // no body: the end is told with the head (read_body gives it)
                    if r.content_length.is_some_and(|c| c != 0) && !r.head {
                        return self.stream_error(id, H3_MESSAGE_ERROR, now);
                    }
                    // the end came with the head.  A server's request without a body is read with
                    // it: the stream goes once the answer went (nothing calls read_body for it); a
                    // client's answer still gives its end through read_body (or release)
                    r.phase = In::Done;
                    r.told_end = true;
                    r.read_end = self.server;
                }
                self.events.push_back(Event::Headers { stream: id, fields, end });
            }
            In::Body => {
                if r.head_alone || check_fields(&fields, Kind::Trailers).is_some() {
                    return self.stream_error(id, H3_MESSAGE_ERROR, now);
                }
                r.phase = In::Done;
                self.events.push_back(Event::Trailers { stream: id, fields });
            }
            In::Done => self.fail(H3_FRAME_UNEXPECTED, "HEADERS after trailers", now),
        }
    }

    /// reads a body -> (bytes, the end reached: no more data, trailers came before if any)
    pub fn read_body(&mut self, stream: u64, buf: &mut [u8], now: u64) -> Result<(usize, bool), H3Error> {
        // a failed connection gives no body, nor its end (a frame cut short made it fail)
        if self.failed {
            return Err(H3Error::Closed);
        }
        // no room to read into: nothing read, nothing judged (a DATA frame is not cut short
        // because the caller's buffer is empty)
        if buf.is_empty() {
            return Ok((0, false));
        }
        loop {
            if self.failed {
                return Err(H3Error::Closed);
            }
            let r = self.streams.get_mut(&stream).ok_or(H3Error::Stream)?;
            r.told_data = false;
            if r.phase == In::Done && r.data_left == 0 && r.fin && r.inbuf.is_empty() {
                r.read_end = true;
                self.gc(stream);
                return Ok((0, true));
            }
            if r.data_left > 0 {
                // the smaller of the two in u64 first (a DATA frame past 4 GiB on a 32-bit target)
                let want = r.data_left.min(buf.len() as u64) as usize;
                let mut n = r.inbuf.len().min(want);
                buf[..n].copy_from_slice(&r.inbuf[..n]);
                r.inbuf.drain(..n);
                if n < want && r.inbuf.is_empty() && !r.fin {
                    match self.q.read(stream, &mut buf[n..want]) {
                        Ok((k, fin)) => {
                            n += k;
                            if fin {
                                if let Some(r) = self.streams.get_mut(&stream) {
                                    r.fin = true;
                                }
                            }
                        }
                        Err(StreamError::Reset(c)) => {
                            self.forget(stream);
                            self.events.push_back(Event::Reset { stream, code: c, by_peer: true });
                            return Err(H3Error::Stream);
                        }
                        Err(_) => return Err(H3Error::Stream),
                    }
                }
                let r = self.streams.get_mut(&stream).ok_or(H3Error::Stream)?;
                r.data_left -= n as u64;
                if r.fin && r.inbuf.is_empty() && r.data_left > 0 {
                    // a DATA frame cut short by the stream's end (RFC 9114 7.1): its last bytes, read just
                    // now, do not count either
                    self.fail(H3_FRAME_ERROR, "a DATA frame cut short by its stream's end", now);
                    return Err(H3Error::Stream);
                }
                if r.data_left == 0 {
                    self.pull(stream, now);
                    // the frame after it failed the connection: these bytes do not count either
                    if self.failed {
                        return Err(H3Error::Closed);
                    }
                }
                if n > 0 {
                    self.flush_qpack();
                    return Ok((n, false));
                }
                return Ok((0, false));
            }
            // between frames: the next one
            let before = (r.phase, r.inbuf.len(), r.fin);
            self.pull(stream, now);
            if self.failed {
                return Err(H3Error::Closed);
            }
            let Some(r) = self.streams.get(&stream) else {
                return Err(H3Error::Stream);
            };
            if r.data_left == 0 && (r.phase, r.inbuf.len(), r.fin) == before {
                if r.phase == In::Done && r.fin && r.inbuf.is_empty() {
                    continue;
                }
                return Ok((0, false));
            }
        }
    }
}
