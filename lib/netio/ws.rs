// ws -- WebSocket (RFC 6455): the frame codec, the server side in netio's HTTP server, a client (G7d);
// permessage-deflate (RFC 7692)
//
//   Acceptor::new(Limits) [.origins(..)] [.protocols(..)] [.deflate(Deflate)]   shared by a Server's
//                                     handler
//   acceptor.accept(&req, |ws| ..) -> Response    101 with the upgrade (on_open runs on a thread
//                                     of its own until it returns), or 400 / 403 / 426 / 503
//   connect(url, &ClientConfig) -> WebSocket       ws://host[:port]/path (wss:// with a connector);
//                                     ClientConfig::deflate offers permessage-deflate
//   WebSocket: recv() / recv_timeout(ms) -> Message; send_text / send_binary / ping / close(code,
//              reason); &self everywhere: one thread reads while others send (Arc<WebSocket>);
//              deflate() -> what was agreed
//   Decoder: untrusted bytes -> Frame events, no I/O (the fuzzing in apps/nettest drives it);
//            Decoder::with_deflate reads compressed messages too, next_charged checks each
//            compressed frame's growth (bytes_per_s)
//   encode_frame(out, opcode, fin, payload, mask)
//   Deflate::offer() / accept(values) / agreed(answer)   permessage-deflate's negotiation
//
// Limits: a frame's and a message's size, frames per message, messages and bytes a second
// (token buckets with a burst of two seconds), idle and handshake timeouts, connections per
// Acceptor.  A malformed or excessive peer gets the close code RFC 6455 gives it (1002 protocol,
// 1007 bad UTF-8 in text, 1008 rate, 1009 too big) and the connection ends; nothing panics, no
// allocation goes past the limits.
//
// permessage-deflate is off unless both sides turn it on (Deflate::enabled).  The client offers
// it, the Acceptor takes the first offer it can meet; an unknown, repeated or invalid parameter
// declines an offer (server) or fails the handshake (client), a header that is no extension
// list is 400.  Windows of 8 to 15 bits and
// context takeover are negotiated both ways: the encoder (compress::deflate::Encoder::
// with_window) keeps to the window agreed, the inflater reads any.  RSV1 marks the first frame of
// a compressed message (on any other frame, or without the extension: 1002); control frames go
// uncompressed.  max_message counts the inflated bytes (inflating stops there: 1009), max_frame
// and max_fragments the frames as they come, bytes_per_s also what each frame grew by when
// inflated, as it comes (1008); damaged DEFLATE data is 1007.  Memory per connection: the
// inflater (about 150 KB) from the first compressed message received, the deflater (about 330 KB
// and buffers that grow with the largest message sent) from the first one sent.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

use compress::deflate;
use compress::stream::{Decode, Encode, Flush, Status};
use plat::net::{NetError, NetErrorKind, SocketAddr, TcpStream};
use plat::sync::Mutex;

use crate::client::Connector;
use crate::http::{self, Body, Headers, Reader, Request, Response, Upgrade, Upgraded};
use crate::url::Url;
use crate::Stream;

/// the GUID RFC 6455 appends to Sec-WebSocket-Key
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// a continuation frame
pub const OP_CONT: u8 = 0x0;
/// a text frame (UTF-8)
pub const OP_TEXT: u8 = 0x1;
/// a binary frame
pub const OP_BINARY: u8 = 0x2;
/// a close frame
pub const OP_CLOSE: u8 = 0x8;
/// a ping
pub const OP_PING: u8 = 0x9;
/// a pong
pub const OP_PONG: u8 = 0xA;

/// close code: normal end
pub const CLOSE_NORMAL: u16 = 1000;
/// close code: the endpoint goes away (server stop, idle)
pub const CLOSE_GOING_AWAY: u16 = 1001;
/// close code: a protocol error
pub const CLOSE_PROTOCOL: u16 = 1002;
/// close code: a kind of data the endpoint does not take
pub const CLOSE_UNSUPPORTED: u16 = 1003;
/// (never sent) a close frame without a code
pub const CLOSE_NO_STATUS: u16 = 1005;
/// (never sent) the connection ended without a close frame
pub const CLOSE_ABNORMAL: u16 = 1006;
/// close code: a text message that is not UTF-8
pub const CLOSE_BAD_DATA: u16 = 1007;
/// close code: a policy was violated (rate limits)
pub const CLOSE_POLICY: u16 = 1008;
/// close code: a frame or message over the limits
pub const CLOSE_TOO_BIG: u16 = 1009;
/// close code: the server failed
pub const CLOSE_INTERNAL: u16 = 1011;

/// the most a feed may bring beyond one frame (a read of the stream)
const FEED_SLACK: usize = 64 * 1024;
/// RSV1: the first frame of a compressed message (permessage-deflate)
const RSV1: u8 = 0x40;
/// the empty stored block a sender takes off the end of a compressed message and the receiver
/// puts back (RFC 7692 7.2.1)
const TAIL: [u8; 4] = [0, 0, 0xff, 0xff];
/// the read slice: stop flags, pings and deadlines are looked at this often
const SLICE_MS: u32 = 250;

// ------------------------------------------------------------------ limits and errors

/// the limits of one connection
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// the largest message (all its frames together; a compressed one inflated)
    pub max_message: usize,
    /// the largest frame (a compressed one as it comes)
    pub max_frame: usize,
    /// frames per message
    pub max_fragments: usize,
    /// outgoing messages longer than this go as several frames
    pub send_frame: usize,
    /// messages (and control frames) a second from the peer, on average; bursts of two seconds
    pub messages_per_s: u32,
    /// bytes a second from the peer, on average; bursts of two seconds (with permessage-deflate
    /// also what each compressed frame grew by when inflated, as it comes; that may go past the
    /// level while the bucket is at least half full, a debt the rate pays off)
    pub bytes_per_s: u32,
    /// nothing received for this long ends the connection (1001)
    pub idle_ms: u32,
    /// a ping goes out after this long without anything received (0: none)
    pub ping_ms: u32,
    /// (client) the connection and the server's answer within this long
    pub handshake_ms: u32,
    /// the longest a send waits for the peer to take bytes
    pub write_ms: u32,
    /// (Acceptor) connections at once
    pub max_connections: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_message: 1 << 20,
            max_frame: 1 << 20,
            max_fragments: 4096,
            send_frame: 64 * 1024,
            messages_per_s: 2000,
            bytes_per_s: 16 << 20,
            idle_ms: 60_000,
            ping_ms: 20_000,
            handshake_ms: 10_000,
            write_ms: 10_000,
            max_connections: 1024,
        }
    }
}

/// why a WebSocket call failed
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WsError {
    /// not a ws:// or wss:// URL, or wss:// without a connector
    Url(String),
    /// the network (connect, read, write)
    Net(NetError),
    /// the TLS layer refused (certificate, handshake)
    Tls(String),
    /// the server's answer was not the upgrade (its status, a missing or wrong header)
    Handshake(String),
    /// the connection ended: the peer's close code and reason (1005: its close frame had no
    /// code, 1006: no close frame came)
    Closed(u16, String),
    /// this side ended it: the peer broke the protocol or a limit (the close code sent)
    Protocol(u16),
    /// a message to send over max_message, or a control payload over 125 bytes
    TooLarge,
    /// nothing came within idle_ms (the connection is closed), or the handshake took too long
    TimedOut,
}

impl core::fmt::Display for WsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WsError::Url(s) => write!(f, "invalid address: {}", s),
            WsError::Net(e) => write!(f, "{}", e),
            WsError::Tls(s) => write!(f, "TLS: {}", s),
            WsError::Handshake(s) => write!(f, "no WebSocket upgrade: {}", s),
            WsError::Closed(c, r) if r.is_empty() => write!(f, "closed ({})", c),
            WsError::Closed(c, r) => write!(f, "closed ({}: {})", c, r),
            WsError::Protocol(c) => write!(f, "protocol error, closed with {}", c),
            WsError::TooLarge => f.write_str("message too large"),
            WsError::TimedOut => f.write_str("timed out"),
        }
    }
}

impl From<NetError> for WsError {
    fn from(e: NetError) -> Self {
        WsError::Net(e)
    }
}

/// a whole message
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// a text message (UTF-8, checked)
    Text(String),
    /// a binary message
    Binary(Vec<u8>),
}

impl Message {
    /// the payload's bytes
    pub fn bytes(&self) -> &[u8] {
        match self {
            Message::Text(s) => s.as_bytes(),
            Message::Binary(b) => b,
        }
    }
}

/// whether a close code may appear in a close frame (RFC 6455 7.4: 1000-1003, 1007-1014 and the
/// ranges 3000-4999 for libraries and applications)
pub fn close_code_valid(code: u16) -> bool {
    matches!(code, 1000..=1003 | 1007..=1014 | 3000..=4999)
}

// ------------------------------------------------------------------ the frame codec

/// which side a decoder reads for: a server reads masked frames from clients, a client
/// unmasked frames from servers
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// reads a client's frames: masked
    Server,
    /// reads a server's frames: unmasked
    Client,
}

/// one event of the incoming frames
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    /// a whole message (its fragments put together)
    Message(Message),
    /// a ping with its payload (at most 125 bytes)
    Ping(Vec<u8>),
    /// a pong with its payload
    Pong(Vec<u8>),
    /// a close frame: its code and reason (None: it had no code)
    Close(Option<(u16, String)>),
}

/// xor `data` with the mask, starting at byte `offset` of the payload
pub fn apply_mask(data: &mut [u8], mask: [u8; 4], offset: usize) {
    let k = (offset & 3) as u32;
    let m = u32::from_le_bytes(mask).rotate_right(8 * k);
    let m8 = (m as u64) | ((m as u64) << 32);
    let mut chunks = data.chunks_exact_mut(8);
    for c in &mut chunks {
        let v = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]) ^ m8;
        c.copy_from_slice(&v.to_le_bytes());
    }
    let mb = m.to_le_bytes();
    for (i, b) in chunks.into_remainder().iter_mut().enumerate() {
        *b ^= mb[i & 3];
    }
}

/// append one frame to `out`: header, the mask key (a client's frames), the payload (masked)
pub fn encode_frame(out: &mut Vec<u8>, op: u8, fin: bool, payload: &[u8], mask: Option<[u8; 4]>) {
    out.push(if fin { 0x80 } else { 0 } | (op & 0x0f));
    let m = if mask.is_some() { 0x80 } else { 0 };
    let n = payload.len();
    if n < 126 {
        out.push(m | n as u8);
    } else if n <= 0xffff {
        out.push(m | 126);
        out.extend_from_slice(&(n as u16).to_be_bytes());
    } else {
        out.push(m | 127);
        out.extend_from_slice(&(n as u64).to_be_bytes());
    }
    let start = out.len() + if mask.is_some() { 4 } else { 0 };
    if let Some(k) = mask {
        out.extend_from_slice(&k);
    }
    out.extend_from_slice(payload);
    if let Some(k) = mask {
        apply_mask(&mut out[start..], k, 0);
    }
}

/// the frames of untrusted bytes: feed what arrives, take events until next() says it needs
/// more.  Memory stays below two frames (max_frame: the one buffered and its payload's copy)
/// plus one feed (64 KiB) plus one message (max_message), with permessage-deflate plus the
/// inflater (about 150 KB, from the first compressed message on); a feed beyond that, or
/// anything malformed, is an error with the close code
pub struct Decoder {
    role: Role,
    lim: Limits,
    buf: Vec<u8>,
    pos: usize,
    // the message in progress: its opcode (0: none), its bytes, its frames, whether it is
    // compressed
    op: u8,
    msg: Vec<u8>,
    frames: usize,
    comp: bool,
    done: bool,
    // permessage-deflate (None: RSV1 is a protocol error)
    pmd: Option<Inflater>,
    // what inflating grew compressed frames by, not taken yet (take_inflated)
    grown: u64,
}

/// the receiving side of permessage-deflate
struct Inflater {
    // the peer starts every message with an empty window
    reset: bool,
    // made at the first compressed message
    dec: Option<deflate::Decoder>,
    // the data so far ended right after a final block (RFC 7692 7.2.3.4)
    ended: bool,
}

/// what a compressed frame grew by is charged to: next_charged's check, or take_inflated's count
type Charge<'a> = Option<&'a mut dyn FnMut(u64) -> bool>;

impl Decoder {
    /// a decoder for frames a `role` reads, within `lim`
    pub fn new(role: Role, lim: Limits) -> Decoder {
        Decoder { role, lim, buf: Vec::new(), pos: 0, op: 0, msg: Vec::new(), frames: 0, comp: false, done: false, pmd: None, grown: 0 }
    }

    /// a decoder for a connection with permessage-deflate as agreed in `p`: RSV1 on the first
    /// frame of a message marks it compressed, max_message counts its inflated bytes (inflating
    /// stops there, 1009), max_frame the compressed bytes of a frame; damaged DEFLATE data is
    /// 1007
    pub fn with_deflate(role: Role, lim: Limits, p: DeflateParams) -> Decoder {
        let mut d = Decoder::new(role, lim);
        d.pmd = Some(Inflater { reset: p.peer_no_context_takeover, dec: None, ended: false });
        d
    }

    /// the bytes compressed frames grew by when inflated, each frame on its own (its inflated
    /// bytes less its compressed bytes; a frame that shrank gives no credit to later ones), as
    /// they come -- also of a message not complete yet, and of the frame that failed one: the
    /// work is done -- counted once, since the last call.  (next() counts here, next_charged()
    /// hands each frame's growth to its check instead)
    pub fn take_inflated(&mut self) -> u64 {
        core::mem::take(&mut self.grown)
    }

    /// bytes from the peer; Err(1009) when that would buffer more than one frame and a feed
    /// (the caller fed again before next() asked for more)
    pub fn feed(&mut self, data: &[u8]) -> Result<(), u16> {
        if self.pos > 0 {
            self.buf.drain(..self.pos);
            self.pos = 0;
        }
        if self.buf.len().saturating_add(data.len()) > self.lim.max_frame.saturating_add(14 + FEED_SLACK) {
            return Err(CLOSE_TOO_BIG);
        }
        self.buf.extend_from_slice(data);
        Ok(())
    }

    /// bytes fed but not decoded yet
    pub fn buffered(&self) -> usize {
        self.buf.len() - self.pos
    }

    /// whether a close frame came (nothing is decoded after it)
    pub fn closed(&self) -> bool {
        self.done
    }

    /// the next event: Ok(None) when more bytes are needed, Err(close code) for a malformed or
    /// excessive stream (the decoder takes nothing more then)
    pub fn next(&mut self) -> Result<Option<Frame>, u16> {
        self.next_with(None)
    }

    /// next(), with each compressed frame's growth (see take_inflated) handed to `charge` as
    /// soon as the frame is inflated, before the next frame is looked at: false ends the
    /// stream with 1008 (a rate a caller keeps frame by frame, whatever arrived together)
    pub fn next_charged(&mut self, charge: &mut dyn FnMut(u64) -> bool) -> Result<Option<Frame>, u16> {
        self.next_with(Some(charge))
    }

    fn next_with(&mut self, mut charge: Charge<'_>) -> Result<Option<Frame>, u16> {
        let r = self.step(&mut charge);
        if r.is_err() {
            self.done = true;
            self.buf = Vec::new();
            self.msg = Vec::new();
            self.pos = 0;
            if let Some(i) = &mut self.pmd {
                i.dec = None;
            }
        }
        r
    }

    fn step(&mut self, charge: &mut Charge<'_>) -> Result<Option<Frame>, u16> {
        loop {
            if self.done {
                return Ok(None);
            }
            let b = &self.buf[self.pos..];
            if b.len() < 2 {
                return Ok(None);
            }
            let (b0, b1) = (b[0], b[1]);
            let fin = b0 & 0x80 != 0;
            let op = b0 & 0x0f;
            let rsv1 = b0 & RSV1 != 0;
            if b0 & 0x30 != 0 {
                return Err(CLOSE_PROTOCOL); // RSV2, RSV3: no extension defines them
            }
            if !matches!(op, OP_CONT | OP_TEXT | OP_BINARY | OP_CLOSE | OP_PING | OP_PONG) {
                return Err(CLOSE_PROTOCOL);
            }
            let control = op >= 8;
            // RSV1 only with permessage-deflate, and there only on a message's first frame
            if rsv1 && (self.pmd.is_none() || control || op == OP_CONT) {
                return Err(CLOSE_PROTOCOL);
            }
            let masked = b1 & 0x80 != 0;
            let len7 = (b1 & 0x7f) as usize;
            if control && (!fin || len7 > 125) {
                return Err(CLOSE_PROTOCOL);
            }
            if masked != (self.role == Role::Server) {
                return Err(CLOSE_PROTOCOL); // clients mask every frame, servers none
            }
            let ext = match len7 {
                126 => 2,
                127 => 8,
                _ => 0,
            };
            let hlen = 2 + ext + if masked { 4 } else { 0 };
            if b.len() < hlen {
                return Ok(None);
            }
            let len: u64 = match ext {
                2 => {
                    let n = u16::from_be_bytes([b[2], b[3]]) as u64;
                    if n < 126 {
                        return Err(CLOSE_PROTOCOL); // not the shortest form
                    }
                    n
                }
                8 => {
                    let n = u64::from_be_bytes([b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9]]);
                    if n >> 63 != 0 || n <= 0xffff {
                        return Err(CLOSE_PROTOCOL);
                    }
                    n
                }
                _ => len7 as u64,
            };
            if len > self.lim.max_frame as u64 {
                return Err(CLOSE_TOO_BIG);
            }
            let len = len as usize;
            // (a compressed message: its inflated size counts, see inflate)
            let comp = if op == OP_CONT { self.comp } else { rsv1 };
            if !control && !comp && (self.msg.len() + len > self.lim.max_message) {
                return Err(CLOSE_TOO_BIG);
            }
            if b.len() - hlen < len {
                return Ok(None);
            }
            let mask = if masked { Some([b[hlen - 4], b[hlen - 3], b[hlen - 2], b[hlen - 1]]) } else { None };
            let start = self.pos + hlen;
            self.pos = start + len;
            let mut payload = self.buf[start..start + len].to_vec();
            if let Some(k) = mask {
                apply_mask(&mut payload, k, 0);
            }
            match op {
                OP_PING => return Ok(Some(Frame::Ping(payload))),
                OP_PONG => return Ok(Some(Frame::Pong(payload))),
                OP_CLOSE => {
                    self.done = true;
                    if payload.is_empty() {
                        return Ok(Some(Frame::Close(None)));
                    }
                    if payload.len() < 2 {
                        return Err(CLOSE_PROTOCOL);
                    }
                    let code = u16::from_be_bytes([payload[0], payload[1]]);
                    if !close_code_valid(code) {
                        return Err(CLOSE_PROTOCOL);
                    }
                    let reason = String::from_utf8(payload[2..].to_vec()).map_err(|_| CLOSE_BAD_DATA)?;
                    return Ok(Some(Frame::Close(Some((code, reason)))));
                }
                OP_CONT => {
                    if self.op == 0 {
                        return Err(CLOSE_PROTOCOL); // a continuation of nothing
                    }
                    self.frames += 1;
                    if self.frames > self.lim.max_fragments {
                        return Err(CLOSE_POLICY);
                    }
                    if self.comp {
                        self.inflate(&payload, fin, charge)?;
                    } else {
                        self.msg.extend_from_slice(&payload);
                    }
                }
                _ => {
                    if self.op != 0 {
                        return Err(CLOSE_PROTOCOL); // a new message inside a fragmented one
                    }
                    self.op = op;
                    self.frames = 1;
                    self.comp = rsv1;
                    if rsv1 {
                        self.inflate(&payload, fin, charge)?;
                    } else if fin {
                        self.op = 0;
                        return Self::message(op, payload).map(Some);
                    } else {
                        self.msg = payload;
                    }
                }
            }
            if fin {
                let op = core::mem::replace(&mut self.op, 0);
                let msg = core::mem::take(&mut self.msg);
                self.comp = false;
                return Self::message(op, msg).map(Some);
            }
        }
    }

    // a frame of a compressed message through the inflater into msg; the last one with the
    // empty stored block put back (RFC 7692 7.2.2), after which the inflater must be between
    // two blocks.  After a final block (7.2.3.4) the data goes on as a new stream that may reach
    // back into the window; a message that ends right after a final block needs no empty block
    //
    // The frame's growth (its output less its compressed bytes, at least 0) goes to `charge`
    // (or take_inflated's count) right after it, also when inflating it failed
    fn inflate(&mut self, data: &[u8], fin: bool, charge: &mut Charge<'_>) -> Result<(), u16> {
        let max = self.lim.max_message;
        let Some(inf) = self.pmd.as_mut() else { return Err(CLOSE_PROTOCOL) };
        let d = inf.dec.get_or_insert_with(deflate::Decoder::new);
        let before = self.msg.len();
        let r = (|| {
            if !data.is_empty() {
                inf.ended = streams(d, data, &mut self.msg, max)?;
            }
            if fin && !inf.ended && !streams(d, &TAIL, &mut self.msg, max)? && !d.between_blocks() {
                return Err(CLOSE_BAD_DATA); // the message ends inside a block
            }
            Ok(())
        })();
        let growth = (self.msg.len().saturating_sub(before)).saturating_sub(data.len()) as u64;
        let paid = match charge {
            Some(f) => growth == 0 || f(growth),
            None => {
                self.grown = self.grown.saturating_add(growth);
                true
            }
        };
        r?;
        if !paid {
            return Err(CLOSE_POLICY);
        }
        if fin {
            inf.ended = false;
            if inf.reset {
                d.reset();
            }
        }
        Ok(())
    }

    fn message(op: u8, bytes: Vec<u8>) -> Result<Frame, u16> {
        if op == OP_TEXT {
            String::from_utf8(bytes).map(|s| Frame::Message(Message::Text(s))).map_err(|_| CLOSE_BAD_DATA)
        } else {
            Ok(Frame::Message(Message::Binary(bytes)))
        }
    }
}

// inflate `input` into msg, at most `max` bytes in all; after a final block a new stream that
// keeps the window -> whether a final block ended the input
fn streams(d: &mut deflate::Decoder, mut input: &[u8], msg: &mut Vec<u8>, max: usize) -> Result<bool, u16> {
    loop {
        match pump(d, input, msg, max)? {
            None => return Ok(false),
            Some(rest) => {
                d.restart();
                if rest.is_empty() {
                    return Ok(true);
                }
                input = rest;
            }
        }
    }
}

// inflate `input` into msg, at most `max` bytes in all -> None when all of it was taken,
// Some(the input after it) when a final block ended the stream
fn pump<'a>(d: &mut deflate::Decoder, mut input: &'a [u8], msg: &mut Vec<u8>, max: usize) -> Result<Option<&'a [u8]>, u16> {
    // the room offered (zeroed first): in step with the input, twice as much each time it fills
    let mut chunk = input.len().saturating_mul(4).clamp(256, 16 * 1024);
    loop {
        let len = msg.len();
        // one byte past max tells a message that is too big
        let room = (max - len).min(chunk) + 1;
        msg.resize(len + room, 0);
        let step = d.decode(input, &mut msg[len..]);
        let Ok(s) = step else {
            msg.truncate(len);
            return Err(CLOSE_BAD_DATA);
        };
        msg.truncate(len + s.written);
        if msg.len() > max {
            return Err(CLOSE_TOO_BIG);
        }
        input = &input[s.read..];
        match s.status {
            Status::Input => return Ok(None),
            Status::End => return Ok(Some(input)),
            Status::Output => chunk = chunk.saturating_mul(2).min(256 * 1024),
        }
    }
}

// ------------------------------------------------------------------ rate buckets

/// a token bucket: `rate` a second, at most two seconds' worth saved up; owe() may leave a debt
#[derive(Clone, Copy)]
struct Bucket {
    rate: i64,
    // tokens in millionths (below 0: a debt)
    level: i64,
    last_us: u64,
}

impl Bucket {
    fn new(rate: u32, now: u64) -> Bucket {
        let rate = rate.max(1) as i64;
        Bucket { rate, level: rate * 2 * 1_000_000, last_us: now }
    }

    // the level now, refilled; (the cap, what n takes)
    fn fill(&mut self, n: u64, now: u64) -> (i64, i64) {
        let cap = self.rate * 2 * 1_000_000;
        let dt = now.saturating_sub(self.last_us).min(i64::MAX as u64) as i64;
        self.last_us = now;
        self.level = self.level.saturating_add(dt.saturating_mul(self.rate)).min(cap);
        (cap, (n.min(i64::MAX as u64) as i64).saturating_mul(1_000_000))
    }

    /// n tokens if they are there
    fn take(&mut self, n: u64, now: u64) -> bool {
        let (_, need) = self.fill(n, now);
        if self.level < need {
            return false;
        }
        self.level -= need;
        true
    }

    /// n tokens, past the level while the bucket is at least half full: a debt the rate pays
    /// off (what inflating a frame grew by, which may be more than the bucket holds)
    fn owe(&mut self, n: u64, now: u64) -> bool {
        let (cap, need) = self.fill(n, now);
        if self.level < need && self.level < cap / 2 {
            return false;
        }
        self.level = self.level.saturating_sub(need);
        true
    }
}

// ------------------------------------------------------------------ the connection

const OPEN: u8 = 0;
const CLOSE_SENT: u8 = 1;
const CLOSED: u8 = 2;

struct ReadSide {
    dec: Decoder,
    scratch: Vec<u8>,
    msgs: Bucket,
    bytes: Bucket,
    last_rx_us: u64,
    ping_out: bool,
    // how it ended (the error recv returns from then on)
    end: Option<WsError>,
}

struct WriteSide {
    buf: Vec<u8>,
    // client masks: random bytes taken four at a time, refilled from the system's generator
    rand: [u8; 256],
    rpos: usize,
    // permessage-deflate (None: off)
    def: Option<Deflater>,
}

/// the sending side of permessage-deflate
struct Deflater {
    level: u8,
    bits: u8,
    // this side starts every message with an empty window
    reset: bool,
    threshold: usize,
    // made at the first compressed message
    enc: Option<Box<deflate::Encoder>>,
    // the compressed bytes of the message
    out: Vec<u8>,
}

impl Deflater {
    // `data` compressed into out: DEFLATE up to a sync flush, its 00 00 ff ff taken off (RFC
    // 7692 7.2.1); an empty message is the single byte 00 (7.2.3.6)
    fn compress(&mut self, data: &[u8]) -> Result<(), WsError> {
        let (level, bits) = (self.level as i32, self.bits);
        let enc = self.enc.get_or_insert_with(|| Box::new(deflate::Encoder::with_window(level, bits)));
        let out = &mut self.out;
        out.clear();
        let mut read = 0;
        loop {
            let len = out.len();
            out.resize(len + (data.len() - read) / 2 + 1024, 0);
            let step = enc.encode(&data[read..], &mut out[len..], Flush::Sync);
            let Ok(s) = step else {
                return Err(WsError::Protocol(CLOSE_INTERNAL));
            };
            out.truncate(len + s.written);
            read += s.read;
            if s.status == Status::Input && read == data.len() {
                break;
            }
        }
        if out.ends_with(&TAIL) {
            out.truncate(out.len() - TAIL.len());
        }
        if out.is_empty() {
            out.push(0);
        }
        if self.reset {
            enc.reset();
        }
        Ok(())
    }
}

impl WriteSide {
    fn mask(&mut self) -> [u8; 4] {
        if self.rpos + 4 > self.rand.len() {
            plat::fill_random(&mut self.rand);
            self.rpos = 0;
        }
        let k = [self.rand[self.rpos], self.rand[self.rpos + 1], self.rand[self.rpos + 2], self.rand[self.rpos + 3]];
        self.rpos += 4;
        k
    }
}

/// one end of a WebSocket connection.  `&self` everywhere: one thread may block in recv while
/// others send (`Arc<WebSocket>`).  Dropping it closes the connection (1000) if it is open
pub struct WebSocket {
    s: Box<dyn Stream>,
    role: Role,
    lim: Limits,
    rd: Mutex<ReadSide>,
    wr: Mutex<WriteSide>,
    state: AtomicU8,
    stop: Option<Arc<AtomicBool>>,
    peer: Option<SocketAddr>,
    protocol: Option<String>,
    deflate: Option<DeflateParams>,
    _slot: Option<Slot>,
}

/// permessage-deflate as a connection starts with it: what was agreed, this side's settings
#[derive(Clone, Copy)]
struct Pmd {
    agreed: DeflateParams,
    level: u8,
    threshold: usize,
}

/// an Acceptor's count of its open connections, one down when the connection goes
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl WebSocket {
    #[allow(clippy::too_many_arguments)]
    fn new(s: Box<dyn Stream>, role: Role, lim: Limits, buffered: &[u8], stop: Option<Arc<AtomicBool>>, peer: Option<SocketAddr>, protocol: Option<String>, slot: Option<Slot>, pmd: Option<Pmd>) -> Result<WebSocket, WsError> {
        let now = plat::time_us();
        let mut dec = match pmd {
            Some(p) => Decoder::with_deflate(role, lim, p.agreed),
            None => Decoder::new(role, lim),
        };
        dec.feed(buffered).map_err(WsError::Protocol)?;
        s.set_timeouts(Some(lim.write_ms.max(SLICE_MS)), Some(lim.write_ms));
        let rd = ReadSide {
            dec,
            scratch: alloc::vec![0u8; 16 * 1024],
            msgs: Bucket::new(lim.messages_per_s, now),
            bytes: Bucket::new(lim.bytes_per_s, now),
            last_rx_us: now,
            ping_out: false,
            end: None,
        };
        let def = pmd.map(|p| Deflater { level: p.level.min(9), bits: p.agreed.window_bits, reset: p.agreed.no_context_takeover, threshold: p.threshold, enc: None, out: Vec::new() });
        let wr = WriteSide { buf: Vec::new(), rand: [0u8; 256], rpos: 256, def };
        Ok(WebSocket { s, role, lim, rd: Mutex::new(rd), wr: Mutex::new(wr), state: AtomicU8::new(OPEN), stop, peer, protocol, deflate: pmd.map(|p| p.agreed), _slot: slot })
    }

    /// the peer's address (server side)
    pub fn peer(&self) -> Option<SocketAddr> {
        self.peer
    }

    /// the subprotocol both sides agreed on (Sec-WebSocket-Protocol)
    pub fn protocol(&self) -> Option<&str> {
        self.protocol.as_deref()
    }

    /// the limits of this connection
    pub fn limits(&self) -> &Limits {
        &self.lim
    }

    /// permessage-deflate as both sides agreed on it (None: messages go uncompressed)
    pub fn deflate(&self) -> Option<DeflateParams> {
        self.deflate
    }

    /// whether the connection is open (no close sent or received)
    pub fn is_open(&self) -> bool {
        self.state.load(Ordering::Acquire) == OPEN
    }

    /// the next message, waiting as long as it takes (pings are answered, the peer's close is
    /// returned as Err(Closed))
    pub fn recv(&self) -> Result<Message, WsError> {
        loop {
            if let Some(m) = self.recv_timeout(Some(60_000))? {
                return Ok(m);
            }
        }
    }

    /// the next message within `ms` (None: wait as long as it takes) -> Ok(None) when none came
    pub fn recv_timeout(&self, ms: Option<u32>) -> Result<Option<Message>, WsError> {
        let deadline = ms.map(|m| plat::time_us() + m as u64 * 1000);
        let mut rd = self.rd.lock();
        loop {
            if let Some(e) = &rd.end {
                return Err(e.clone());
            }
            let now = plat::time_us();
            // what each compressed frame grew by counts against bytes_per_s too, frame by frame
            let ReadSide { dec, bytes, .. } = &mut *rd;
            let next = dec.next_charged(&mut |g| bytes.owe(g, now));
            match next {
                Err(code) => return Err(self.fail(&mut rd, code)),
                Ok(Some(frame)) => {
                    if !rd.msgs.take(1, now) {
                        return Err(self.fail(&mut rd, CLOSE_POLICY));
                    }
                    match frame {
                        Frame::Ping(p) => {
                            let _ = self.send_frame(OP_PONG, &p);
                        }
                        Frame::Pong(_) => rd.ping_out = false,
                        Frame::Close(c) => {
                            let (code, reason) = c.unwrap_or((CLOSE_NO_STATUS, String::new()));
                            if self.state.swap(CLOSED, Ordering::AcqRel) == OPEN {
                                // answer with the same code (none for a close without one)
                                let mut p = Vec::new();
                                if code != CLOSE_NO_STATUS {
                                    p.extend_from_slice(&code.to_be_bytes());
                                }
                                let _ = self.write_frame(OP_CLOSE, &p);
                            }
                            self.s.shutdown();
                            let e = WsError::Closed(code, reason);
                            rd.end = Some(e.clone());
                            return Err(e);
                        }
                        Frame::Message(m) => return Ok(Some(m)),
                    }
                    continue;
                }
                Ok(None) => {}
            }
            if deadline.is_some_and(|d| now >= d) {
                return Ok(None);
            }
            let quiet_ms = now.saturating_sub(rd.last_rx_us) / 1000;
            if quiet_ms >= self.lim.idle_ms as u64 {
                self.fail(&mut rd, CLOSE_GOING_AWAY);
                rd.end = Some(WsError::TimedOut);
                return Err(WsError::TimedOut);
            }
            if self.lim.ping_ms > 0 && quiet_ms >= self.lim.ping_ms as u64 && !rd.ping_out {
                rd.ping_out = true;
                let _ = self.send_frame(OP_PING, b"jf");
            }
            if self.stop.as_ref().is_some_and(|s| s.load(Ordering::Relaxed)) {
                self.fail(&mut rd, CLOSE_GOING_AWAY);
                let e = WsError::Closed(CLOSE_GOING_AWAY, String::from("server stops"));
                rd.end = Some(e.clone());
                return Err(e);
            }
            let mut wait = SLICE_MS as u64;
            if let Some(d) = deadline {
                wait = wait.min(d.saturating_sub(now).div_ceil(1000));
            }
            wait = wait.min((self.lim.idle_ms as u64).saturating_sub(quiet_ms).max(1));
            if !self.s.wait_readable(wait.max(1) as u32) {
                continue;
            }
            let ReadSide { scratch, .. } = &mut *rd;
            let got = self.s.read(scratch);
            match got {
                Ok(0) => {
                    self.state.store(CLOSED, Ordering::Release);
                    let e = WsError::Closed(CLOSE_ABNORMAL, String::new());
                    rd.end = Some(e.clone());
                    return Err(e);
                }
                Ok(n) => {
                    let now = plat::time_us();
                    rd.last_rx_us = now;
                    rd.ping_out = false;
                    if !rd.bytes.take(n as u64, now) {
                        return Err(self.fail(&mut rd, CLOSE_POLICY));
                    }
                    let ReadSide { scratch, dec, .. } = &mut *rd;
                    if let Err(code) = dec.feed(&scratch[..n]) {
                        return Err(self.fail(&mut rd, code));
                    }
                }
                Err(e) if e.kind == NetErrorKind::TimedOut => {}
                Err(e) => {
                    self.state.store(CLOSED, Ordering::Release);
                    rd.end = Some(WsError::Net(e));
                    return Err(WsError::Net(e));
                }
            }
        }
    }

    // the peer broke the protocol or a limit: our close with `code`, the end
    fn fail(&self, rd: &mut ReadSide, code: u16) -> WsError {
        if self.state.swap(CLOSED, Ordering::AcqRel) == OPEN {
            let _ = self.write_frame(OP_CLOSE, &code.to_be_bytes());
        }
        self.s.shutdown();
        let e = WsError::Protocol(code);
        rd.end = Some(e.clone());
        e
    }

    /// send a text message
    pub fn send_text(&self, s: &str) -> Result<(), WsError> {
        self.send_frame(OP_TEXT, s.as_bytes())
    }

    /// send a binary message
    pub fn send_binary(&self, b: &[u8]) -> Result<(), WsError> {
        self.send_frame(OP_BINARY, b)
    }

    /// send a ping (at most 125 bytes); the peer's pong is taken by recv
    pub fn ping(&self, payload: &[u8]) -> Result<(), WsError> {
        self.send_frame(OP_PING, payload)
    }

    /// send a message as frames of exactly `frame` bytes (tests of the peer's reassembly)
    pub fn send_fragmented(&self, op: u8, payload: &[u8], frame: usize) -> Result<(), WsError> {
        if op != OP_TEXT && op != OP_BINARY {
            return Err(WsError::Protocol(CLOSE_PROTOCOL));
        }
        self.send_frames(op, payload, frame.max(1))
    }

    fn send_frame(&self, op: u8, payload: &[u8]) -> Result<(), WsError> {
        if op >= 8 {
            if payload.len() > 125 {
                return Err(WsError::TooLarge);
            }
            return self.write_frame(op, payload);
        }
        self.send_frames(op, payload, self.lim.send_frame.max(1))
    }

    fn send_frames(&self, op: u8, payload: &[u8], frame: usize) -> Result<(), WsError> {
        if payload.len() > self.lim.max_message {
            return Err(WsError::TooLarge);
        }
        let mut wr = self.wr.lock();
        if self.state.load(Ordering::Acquire) != OPEN {
            return Err(self.ended());
        }
        let mut buf = core::mem::take(&mut wr.buf);
        buf.clear();
        // permessage-deflate: the compressed bytes go out, RSV1 on the first frame.  The
        // deflater's stream and the wire keep one order: both under this lock
        let mut def = wr.def.take();
        let comp = match def.as_mut() {
            Some(d) if payload.len() >= d.threshold => {
                if let Err(e) = d.compress(payload) {
                    wr.def = def;
                    return Err(e);
                }
                true
            }
            _ => false,
        };
        let data: &[u8] = match (&def, comp) {
            (Some(d), true) => &d.out,
            _ => payload,
        };
        let mut chunks = data.chunks(frame).peekable();
        let mut first = true;
        if data.is_empty() {
            let m = if self.role == Role::Client { Some(wr.mask()) } else { None };
            encode_frame(&mut buf, op, true, &[], m);
        }
        while let Some(c) = chunks.next() {
            let m = if self.role == Role::Client { Some(wr.mask()) } else { None };
            let at = buf.len();
            encode_frame(&mut buf, if first { op } else { OP_CONT }, chunks.peek().is_none(), c, m);
            if first && comp {
                buf[at] |= RSV1;
            }
            first = false;
        }
        let r = self.s.write_all(&buf);
        if buf.capacity() <= 256 * 1024 {
            wr.buf = buf;
        }
        if let Some(d) = &mut def {
            if d.out.capacity() > 256 * 1024 {
                d.out = Vec::new();
            }
        }
        wr.def = def;
        r.map_err(|e| {
            self.state.store(CLOSED, Ordering::Release);
            WsError::Net(e)
        })
    }

    // one frame now (control frames, close): also while closing
    fn write_frame(&self, op: u8, payload: &[u8]) -> Result<(), WsError> {
        let mut wr = self.wr.lock();
        if op != OP_CLOSE && self.state.load(Ordering::Acquire) == CLOSED {
            return Err(self.ended());
        }
        let m = if self.role == Role::Client { Some(wr.mask()) } else { None };
        let mut buf = Vec::with_capacity(payload.len() + 14);
        encode_frame(&mut buf, op, true, payload, m);
        self.s.write_all(&buf).map_err(WsError::Net)
    }

    fn ended(&self) -> WsError {
        match self.rd.try_lock().and_then(|r| r.end.clone()) {
            Some(e) => e,
            None => WsError::Closed(CLOSE_NORMAL, String::new()),
        }
    }

    /// close the connection: our close frame with `code` (1000, 3000-4999 ...) and a reason of at
    /// most 123 bytes, then (when no other thread reads) wait up to a second for the peer's close
    pub fn close(&self, code: u16, reason: &str) {
        if self.state.compare_exchange(OPEN, CLOSE_SENT, Ordering::AcqRel, Ordering::Acquire).is_err() {
            return;
        }
        let code = if close_code_valid(code) { code } else { CLOSE_NORMAL };
        let mut p = Vec::from(code.to_be_bytes());
        let mut r = reason;
        while r.len() > 123 {
            let mut k = 123;
            while !r.is_char_boundary(k) {
                k -= 1;
            }
            r = &r[..k];
        }
        p.extend_from_slice(r.as_bytes());
        if self.write_frame(OP_CLOSE, &p).is_err() {
            self.state.store(CLOSED, Ordering::Release);
            return;
        }
        // the peer's close ends it; a reader on another thread takes it itself
        if let Some(mut rd) = self.rd.try_lock() {
            let end = plat::time_us() + 1_000_000;
            while rd.end.is_none() && plat::time_us() < end {
                match rd.dec.next() {
                    Ok(Some(Frame::Close(c))) => {
                        let (code, reason) = c.unwrap_or((CLOSE_NO_STATUS, String::new()));
                        rd.end = Some(WsError::Closed(code, reason));
                        break;
                    }
                    Ok(Some(_)) => continue,
                    Err(_) => break,
                    Ok(None) => {}
                }
                if !self.s.wait_readable(100) {
                    continue;
                }
                let ReadSide { scratch, dec, .. } = &mut *rd;
                match self.s.read(scratch) {
                    Ok(n) if n > 0 => {
                        if dec.feed(&scratch[..n]).is_err() {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            if rd.end.is_none() {
                rd.end = Some(WsError::Closed(code, String::from(r)));
            }
        }
        self.state.store(CLOSED, Ordering::Release);
        self.s.shutdown();
    }
}

impl Drop for WebSocket {
    fn drop(&mut self) {
        if self.state.load(Ordering::Acquire) == OPEN {
            self.close(CLOSE_NORMAL, "");
        }
    }
}

// ------------------------------------------------------------------ permessage-deflate

/// permessage-deflate (RFC 7692): messages compressed with DEFLATE.  Off unless `enabled`; a
/// client offers it with these settings (ClientConfig::deflate), an Acceptor takes the first
/// offer it can meet (Acceptor::deflate).  Memory per connection while it is on: the inflater
/// (about 150 KB) from the first compressed message received, the deflater from the first one
/// sent: about 330 KB, and buffers that grow with the largest message (its input in pieces of
/// up to 288 KiB, the output of a piece, the compressed message and its frames)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deflate {
    /// offer it (client) or accept offers (server); false: neither, the default
    pub enabled: bool,
    /// the compression level of what this side sends (0..=9; 0: stored blocks)
    pub level: u8,
    /// messages shorter than this go uncompressed
    pub threshold: usize,
    /// the largest window this side compresses with, 8..=15 bits: a client offers
    /// client_max_window_bits with it, a server answers server_max_window_bits with it
    pub window_bits: u8,
    /// the largest window asked of the peer, 8..=15 bits: a client offers
    /// server_max_window_bits with it, a server answers client_max_window_bits with it when the
    /// client offered that parameter.  This side reads any window; a smaller one only spares
    /// the peer memory
    pub peer_window_bits: u8,
    /// this side starts every message with an empty window (client_no_context_takeover /
    /// server_no_context_takeover of its own): no message's bytes depend on earlier ones, a
    /// stream of similar messages compresses worse
    pub no_context_takeover: bool,
    /// ask the peer to start every message with an empty window
    pub peer_no_context_takeover: bool,
}

impl Default for Deflate {
    fn default() -> Self {
        Deflate { enabled: false, level: 6, threshold: 0, window_bits: 15, peer_window_bits: 15, no_context_takeover: false, peer_no_context_takeover: false }
    }
}

/// permessage-deflate as both sides agreed on it (WebSocket::deflate)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeflateParams {
    /// the window this side compresses with (bits, 8..=15)
    pub window_bits: u8,
    /// this side starts every message with an empty window
    pub no_context_takeover: bool,
    /// the largest window the peer said it compresses with (15: it did not say)
    pub peer_window_bits: u8,
    /// the peer starts every message with an empty window (so does this side's inflater)
    pub peer_no_context_takeover: bool,
}

impl Deflate {
    /// on, with the other defaults (level 6, every message, 32 KiB windows, context takeover)
    pub fn on() -> Deflate {
        Deflate { enabled: true, ..Deflate::default() }
    }

    /// (client) the offer: the value of Sec-WebSocket-Extensions.  client_max_window_bits is
    /// always in it (without a value for 15), so a server may ask for a smaller window
    pub fn offer(&self) -> String {
        let mut s = String::from("permessage-deflate; client_max_window_bits");
        let w = self.window_bits.clamp(8, 15);
        if w < 15 {
            s.push_str(&format!("={}", w));
        }
        let p = self.peer_window_bits.clamp(8, 15);
        if p < 15 {
            s.push_str(&format!("; server_max_window_bits={}", p));
        }
        if self.no_context_takeover {
            s.push_str("; client_no_context_takeover");
        }
        if self.peer_no_context_takeover {
            s.push_str("; server_no_context_takeover");
        }
        s
    }

    /// (server) the first permessage-deflate offer in a request's Sec-WebSocket-Extensions
    /// values (several offers, several header lines) that this side takes -> Ok(what was agreed
    /// and the value of the answer's header), Ok(None) when it is off or nothing it can meet
    /// was offered, Err when a header line is not a valid extension list (RFC 6455 9.1: the
    /// handshake fails, also while this is off).  An offer with an unknown, repeated or invalid
    /// parameter is declined and the next one looked at (RFC 7692 5, 7.1).  Every valid offer
    /// is met: the window the client allows this side, its server_no_context_takeover, and this
    /// side's own settings
    pub fn accept(&self, values: &[&str]) -> Result<Option<(DeflateParams, String)>, String> {
        let mut lists = Vec::new();
        for v in values {
            lists.push(parse_extensions(v).ok_or_else(|| String::from("malformed Sec-WebSocket-Extensions"))?);
        }
        if !self.enabled {
            return Ok(None);
        }
        for elems in lists {
            for (name, params) in elems {
                if !name.eq_ignore_ascii_case("permessage-deflate") {
                    continue;
                }
                let Ok(o) = pmd_params(&params, true) else { continue };
                let tx = self.window_bits.clamp(8, 15).min(o.smwb.unwrap_or(15));
                let tx_reset = o.snct || self.no_context_takeover;
                let rx_reset = o.cnct || self.peer_no_context_takeover;
                let mut s = String::from("permessage-deflate");
                if tx_reset {
                    s.push_str("; server_no_context_takeover");
                }
                if rx_reset {
                    s.push_str("; client_no_context_takeover");
                }
                if o.smwb.is_some() || tx < 15 {
                    s.push_str(&format!("; server_max_window_bits={}", tx));
                }
                // client_max_window_bits only answers an offer that has it (with a value, the
                // client keeps to that value even without an answer)
                let mut rx = 15;
                if let Some(c) = o.cmwb {
                    rx = self.peer_window_bits.clamp(8, 15).min(c.unwrap_or(15));
                    if rx < 15 {
                        s.push_str(&format!("; client_max_window_bits={}", rx));
                    }
                }
                return Ok(Some((DeflateParams { window_bits: tx, no_context_takeover: tx_reset, peer_window_bits: rx, peer_no_context_takeover: rx_reset }, s)));
            }
        }
        Ok(None)
    }

    /// (client) the server's answer to offer(), when it has Sec-WebSocket-Extensions at all:
    /// its values joined with commas -> what was agreed, or why the connection fails (RFC 7692
    /// 7.1): an empty list, an extension that was not offered (any while this is off), more
    /// than one, an unknown, repeated or invalid parameter, a window larger than offered, a
    /// server_no_context_takeover that was asked for and is missing
    pub fn agreed(&self, answer: &str) -> Result<DeflateParams, String> {
        let elems = parse_extensions(answer).ok_or_else(|| String::from("malformed Sec-WebSocket-Extensions"))?;
        let (name, params) = match &elems[..] {
            [] => return Err(String::from("an empty Sec-WebSocket-Extensions")),
            [one] => one,
            _ => return Err(String::from("more than one extension")),
        };
        if !self.enabled || !name.eq_ignore_ascii_case("permessage-deflate") {
            return Err(format!("an extension nobody asked for: {}", name));
        }
        let a = pmd_params(params, false)?;
        let w = self.window_bits.clamp(8, 15);
        let p = self.peer_window_bits.clamp(8, 15);
        if self.peer_no_context_takeover && !a.snct {
            return Err(String::from("server_no_context_takeover was asked for"));
        }
        if p < 15 && a.smwb.is_none_or(|b| b > p) {
            return Err(format!("server_max_window_bits above the {} offered", p));
        }
        let tx = match a.cmwb {
            Some(Some(b)) if b > w => return Err(format!("client_max_window_bits above the {} offered", w)),
            Some(Some(b)) => b,
            _ => w,
        };
        Ok(DeflateParams { window_bits: tx, no_context_takeover: a.cnct || self.no_context_takeover, peer_window_bits: a.smwb.unwrap_or(15), peer_no_context_takeover: a.snct })
    }
}

/// the parameters of one permessage-deflate element
struct PmdParams {
    snct: bool,
    cnct: bool,
    smwb: Option<u8>,
    // None: absent, Some(None): without a value (only in an offer)
    cmwb: Option<Option<u8>>,
}

const PMD_PARAMS: [&str; 4] = ["server_no_context_takeover", "client_no_context_takeover", "server_max_window_bits", "client_max_window_bits"];

// the parameters of an offer or an answer -> Err for an unknown, repeated or invalid one
fn pmd_params(params: &[(&str, Option<String>)], offer: bool) -> Result<PmdParams, String> {
    let mut p = PmdParams { snct: false, cnct: false, smwb: None, cmwb: None };
    let mut seen = [false; 4];
    for (name, val) in params {
        let Some(k) = PMD_PARAMS.iter().position(|n| n.eq_ignore_ascii_case(name)) else {
            return Err(format!("unknown parameter {}", name));
        };
        if core::mem::replace(&mut seen[k], true) {
            return Err(format!("{} twice", PMD_PARAMS[k]));
        }
        let bits = match val.as_deref() {
            None => None,
            Some(v) => Some(window_bits(v).ok_or_else(|| format!("{}={:?}", PMD_PARAMS[k], v))?),
        };
        match (k, bits) {
            (0, None) => p.snct = true,
            (1, None) => p.cnct = true,
            (0 | 1, Some(_)) => return Err(format!("{} with a value", PMD_PARAMS[k])),
            (2, Some(b)) => p.smwb = Some(b),
            (3, Some(b)) => p.cmwb = Some(Some(b)),
            (3, None) if offer => p.cmwb = Some(None),
            _ => return Err(format!("{} without a value", PMD_PARAMS[k])),
        }
    }
    Ok(p)
}

// a window size: "8" to "15", without a leading zero (RFC 7692 7.1.2)
fn window_bits(v: &str) -> Option<u8> {
    if v.is_empty() || v.len() > 2 || v.starts_with('0') || !v.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    v.parse::<u8>().ok().filter(|b| (8..=15).contains(b))
}

fn is_tchar(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)
}

fn ext_token<'a>(v: &'a str, i: &mut usize) -> Option<&'a str> {
    let b = v.as_bytes();
    let start = *i;
    while *i < b.len() && is_tchar(b[*i]) {
        *i += 1;
    }
    (*i > start).then(|| &v[start..*i])
}

fn ext_ows(b: &[u8], i: &mut usize) {
    while *i < b.len() && (b[*i] == b' ' || b[*i] == b'\t') {
        *i += 1;
    }
}

/// one element of Sec-WebSocket-Extensions: the extension and its parameters
type ExtElem<'a> = (&'a str, Vec<(&'a str, Option<String>)>);

// the elements of a Sec-WebSocket-Extensions value (RFC 6455 9.1: extension *( ";" param
// [ "=" ( token / quoted-string ) ] ), a quoted value a token once unescaped; separated by
// commas, empty elements are skipped as RFC 9110 5.6.1 says) -> None when it is malformed
fn parse_extensions(v: &str) -> Option<Vec<ExtElem<'_>>> {
    let b = v.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    loop {
        ext_ows(b, &mut i);
        if i == b.len() {
            return Some(out);
        }
        if b[i] == b',' {
            i += 1;
            continue;
        }
        let name = ext_token(v, &mut i)?;
        let mut params = Vec::new();
        loop {
            ext_ows(b, &mut i);
            if i == b.len() || b[i] == b',' {
                break;
            }
            if b[i] != b';' {
                return None;
            }
            i += 1;
            ext_ows(b, &mut i);
            let p = ext_token(v, &mut i)?;
            ext_ows(b, &mut i);
            let mut val = None;
            if i < b.len() && b[i] == b'=' {
                i += 1;
                ext_ows(b, &mut i);
                if b.get(i) == Some(&b'"') {
                    i += 1;
                    let mut q = String::new();
                    loop {
                        let c = *b.get(i)?;
                        i += 1;
                        match c {
                            b'"' => break,
                            b'\\' => {
                                q.push(*b.get(i)? as char);
                                i += 1;
                            }
                            0..=8 | 10..=31 | 127 => return None,
                            c => q.push(c as char),
                        }
                    }
                    // unescaped, a quoted value must be a token as well (RFC 6455 9.1)
                    if q.is_empty() || !q.bytes().all(is_tchar) {
                        return None;
                    }
                    val = Some(q);
                } else {
                    val = Some(String::from(ext_token(v, &mut i)?));
                }
            }
            params.push((p, val));
        }
        out.push((name, params));
    }
}

// ------------------------------------------------------------------ the server side

/// the server side's check of upgrade requests, shared by a Server's handler: limits for its
/// connections, the origins and subprotocols it takes, the count of open connections
pub struct Acceptor {
    lim: Limits,
    origins: Vec<String>,
    protocols: Vec<String>,
    deflate: Deflate,
    live: Arc<AtomicUsize>,
}

impl Acceptor {
    /// connections with these limits (max_connections at once)
    pub fn new(lim: Limits) -> Acceptor {
        Acceptor { lim, origins: Vec::new(), protocols: Vec::new(), deflate: Deflate::default(), live: Arc::new(AtomicUsize::new(0)) }
    }

    /// permessage-deflate: with `d.enabled` the first offer this side takes is accepted (see
    /// Deflate::accept); off by default
    pub fn deflate(mut self, d: Deflate) -> Acceptor {
        self.deflate = d;
        self
    }

    /// take only requests with one of these Origin headers ("https://game.example.org"; a page
    /// on another site cannot open a connection with its visitor's cookies then).  Empty: any
    pub fn origins(mut self, list: &[&str]) -> Acceptor {
        self.origins = list.iter().map(|s| String::from(*s)).collect();
        self
    }

    /// the subprotocols this side speaks, preferred first; the first the client offers is chosen
    pub fn protocols(mut self, list: &[&str]) -> Acceptor {
        self.protocols = list.iter().map(|s| String::from(*s)).collect();
        self
    }

    /// connections open now
    pub fn connections(&self) -> usize {
        self.live.load(Ordering::Acquire)
    }

    /// answer an upgrade request: 101 with `on_open` running on a thread of the server's own
    /// once the answer is out (the connection ends when it returns), or 400 (not a WebSocket
    /// request, a malformed Sec-WebSocket-Extensions), 403 (an origin not on the list), 426
    /// (another version) or 503 (max_connections)
    pub fn accept(&self, req: &Request, on_open: impl FnOnce(WebSocket) + Send + 'static) -> Response {
        let h = &req.headers;
        if req.method != "GET" || !h.has_token("upgrade", "websocket") || !h.has_token("connection", "upgrade") {
            return Response::text(400, "not a WebSocket request");
        }
        if h.get("sec-websocket-version").map(str::trim) != Some("13") {
            return Response::text(426, "WebSocket version 13 only").header("Sec-WebSocket-Version", "13");
        }
        let Some(key) = h.get("sec-websocket-key").map(str::trim) else {
            return Response::text(400, "no Sec-WebSocket-Key");
        };
        if key.len() != 24 || crypto::b64::decode(key).map(|k| k.len()) != Some(16) {
            return Response::text(400, "bad Sec-WebSocket-Key");
        }
        if !self.origins.is_empty() && !h.get("origin").is_some_and(|o| self.origins.iter().any(|a| a.eq_ignore_ascii_case(o.trim()))) {
            return Response::text(403, "origin not allowed");
        }
        let ext: Vec<&str> = h.0.iter().filter(|(k, _)| k.eq_ignore_ascii_case("sec-websocket-extensions")).map(|(_, v)| v.as_str()).collect();
        let Ok(pmd) = self.deflate.accept(&ext) else {
            return Response::text(400, "malformed Sec-WebSocket-Extensions");
        };
        // a slot first: a burst of requests cannot pass the limit between check and count
        if self.live.fetch_add(1, Ordering::AcqRel) >= self.lim.max_connections {
            self.live.fetch_sub(1, Ordering::AcqRel);
            return Response::text(503, "too many connections");
        }
        let slot = Slot(self.live.clone());
        let offered: Vec<&str> = h.0.iter().filter(|(k, _)| k.eq_ignore_ascii_case("sec-websocket-protocol")).flat_map(|(_, v)| v.split(',')).map(str::trim).collect();
        let protocol = self.protocols.iter().find(|p| offered.contains(&p.as_str())).cloned();
        let mut r = Response::new(101);
        r.headers.set("Upgrade", "websocket");
        r.headers.set("Connection", "Upgrade");
        r.headers.set("Sec-WebSocket-Accept", &accept_key(key));
        if let Some(p) = &protocol {
            r.headers.set("Sec-WebSocket-Protocol", p);
        }
        if let Some((_, answer)) = &pmd {
            r.headers.set("Sec-WebSocket-Extensions", answer);
        }
        let lim = self.lim;
        let pmd = pmd.map(|(agreed, _)| Pmd { agreed, level: self.deflate.level, threshold: self.deflate.threshold });
        r.body = Body::Upgrade(Upgrade::new(move |up: Upgraded| {
            if let Ok(ws) = WebSocket::new(up.stream, Role::Server, lim, &up.buffered, Some(up.stop), up.peer, protocol, Some(slot), pmd) {
                on_open(ws);
            }
        }));
        r
    }
}

/// Sec-WebSocket-Accept for a key: base64 of SHA-1 over the key and the GUID
pub fn accept_key(key: &str) -> String {
    let mut s = String::with_capacity(key.len() + GUID.len());
    s.push_str(key);
    s.push_str(GUID);
    crypto::b64::encode(&crypto::sha1::sha1(s.as_bytes()))
}

// ------------------------------------------------------------------ the client

/// how a client connects
#[derive(Clone)]
pub struct ClientConfig {
    /// the connection's limits (handshake_ms for the whole handshake)
    pub limits: Limits,
    /// the TCP connection within this long (the handshake has limits.handshake_ms in all)
    pub connect_ms: u32,
    /// subprotocols to offer (Sec-WebSocket-Protocol)
    pub protocols: Vec<String>,
    /// an Origin header (a browser always sends one; servers with an origin list check it)
    pub origin: Option<String>,
    /// further headers of the upgrade request (Authorization, cookies)
    pub headers: Headers,
    /// the TLS layer for wss:// (the same as Client::with_connector's)
    pub connector: Option<Connector>,
    /// permessage-deflate: offered with `deflate.enabled` (off by default)
    pub deflate: Deflate,
}

impl Default for ClientConfig {
    fn default() -> Self {
        ClientConfig { limits: Limits::default(), connect_ms: 5000, protocols: Vec::new(), origin: None, headers: Headers::new(), connector: None, deflate: Deflate::default() }
    }
}

/// a ws:// or wss:// URL as netio's Url (scheme http / https)
pub fn parse_url(url: &str) -> Option<Url> {
    let (scheme, rest) = url.split_once("://")?;
    let http = if scheme.eq_ignore_ascii_case("ws") {
        "http"
    } else if scheme.eq_ignore_ascii_case("wss") {
        "https"
    } else {
        return None;
    };
    Url::parse(&format!("{}://{}", http, rest))
}

/// connect to a WebSocket server: TCP (and TLS for wss:// through `cfg.connector`), the upgrade
/// request, the server's 101 with the right Sec-WebSocket-Accept, all within handshake_ms.
/// Sec-WebSocket-Extensions is cfg.deflate's: in cfg.headers it is refused (Handshake) before
/// anything is sent
pub fn connect(url: &str, cfg: &ClientConfig) -> Result<WebSocket, WsError> {
    let u = parse_url(url).ok_or_else(|| WsError::Url(String::from(url)))?;
    if cfg.headers.0.iter().any(|(k, _)| k.eq_ignore_ascii_case("sec-websocket-extensions")) {
        return Err(WsError::Handshake(String::from("Sec-WebSocket-Extensions comes from ClientConfig::deflate, not ClientConfig::headers")));
    }
    let lim = cfg.limits;
    let t0 = plat::time_us();
    let addrs = crate::dns::resolve(&u.host, u.port)?;
    let tcp = TcpStream::connect_any(&addrs, cfg.connect_ms.min(lim.handshake_ms))?;
    let _ = tcp.set_nodelay(true);
    let s: Box<dyn Stream> = if u.is_https() {
        let c = cfg.connector.as_ref().ok_or_else(|| WsError::Url(String::from("wss:// needs a TLS connector")))?;
        tcp.set_read_timeout(Some(lim.handshake_ms));
        tcp.set_write_timeout(Some(lim.handshake_ms));
        c(&u, tcp).map_err(|e| match e {
            crate::HttpError::Net(n) => WsError::Net(n),
            crate::HttpError::Tls(t) => WsError::Tls(t),
            other => WsError::Tls(format!("{}", other)),
        })?
    } else {
        Box::new(tcp)
    };
    let left = (lim.handshake_ms as u64 * 1000).saturating_sub(plat::time_us() - t0) / 1000;
    if left == 0 {
        return Err(WsError::TimedOut);
    }
    s.set_timeouts(Some(left as u32), Some(left as u32));
    let mut kb = [0u8; 16];
    plat::fill_random(&mut kb);
    let key = crypto::b64::encode(&kb);
    let mut h = Headers::new();
    let default_port = if u.is_https() { 443 } else { 80 };
    let host = if u.host.contains(':') { format!("[{}]", u.host) } else { u.host.clone() };
    h.set("Host", &if u.port == default_port { host } else { format!("{}:{}", host, u.port) });
    h.set("Upgrade", "websocket");
    h.set("Connection", "Upgrade");
    h.set("Sec-WebSocket-Key", &key);
    h.set("Sec-WebSocket-Version", "13");
    h.set("User-Agent", "JFLib-netio");
    if let Some(o) = &cfg.origin {
        h.set("Origin", o);
    }
    if !cfg.protocols.is_empty() {
        h.set("Sec-WebSocket-Protocol", &cfg.protocols.join(", "));
    }
    if cfg.deflate.enabled {
        h.set("Sec-WebSocket-Extensions", &cfg.deflate.offer());
    }
    for (k, v) in &cfg.headers.0 {
        h.set(k, v);
    }
    if !http::write_request(&*s, "GET", &u.target, &h, &[]) {
        return Err(WsError::Net(NetError::new(NetErrorKind::Reset, 0)));
    }
    let mut rd = Reader::new(&*s);
    rd.set_deadline(Some(t0 + lim.handshake_ms as u64 * 1000));
    let (start, headers) = match rd.head() {
        Ok(x) => x,
        Err(http::ReadError::Net(e)) if e.kind == NetErrorKind::TimedOut => return Err(WsError::TimedOut),
        Err(http::ReadError::Net(e)) => return Err(WsError::Net(e)),
        Err(_) => return Err(WsError::Handshake(String::from("malformed answer"))),
    };
    let mut parts = start.splitn(3, ' ');
    let (version, status) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if !version.starts_with("HTTP/1.") || status != "101" {
        return Err(WsError::Handshake(format!("status {}", status)));
    }
    if !headers.has_token("upgrade", "websocket") || !headers.has_token("connection", "upgrade") {
        return Err(WsError::Handshake(String::from("no Upgrade: websocket")));
    }
    if headers.get("sec-websocket-accept").map(str::trim) != Some(accept_key(&key).as_str()) {
        return Err(WsError::Handshake(String::from("wrong Sec-WebSocket-Accept")));
    }
    // (no field: no extension; a field, even an empty one, must be what was offered)
    let ext: Vec<&str> = headers.0.iter().filter(|(k, _)| k.eq_ignore_ascii_case("sec-websocket-extensions")).map(|(_, v)| v.as_str()).collect();
    let pmd = if ext.is_empty() {
        None
    } else {
        let agreed = cfg.deflate.agreed(&ext.join(",")).map_err(WsError::Handshake)?;
        Some(Pmd { agreed, level: cfg.deflate.level, threshold: cfg.deflate.threshold })
    };
    let protocol = headers.get("sec-websocket-protocol").map(|p| String::from(p.trim()));
    if let Some(p) = &protocol {
        if !cfg.protocols.iter().any(|o| o == p) {
            return Err(WsError::Handshake(format!("subprotocol {} was not offered", p)));
        }
    }
    let buffered = rd.take_buffered();
    drop(rd);
    let peer = addrs.first().copied();
    WebSocket::new(s, Role::Client, lim, &buffered, None, peer, protocol, None, pmd)
}
