// frame -- QUIC's frames (RFC 9000 12.4, 19): reading them out of a packet's payload with the
// checks of each (lengths, limits of values, the shortest frame type), writing them, and which
// packets may carry which

use alloc::vec::Vec;

use super::{put_varint, varint_len, Rd, MAX_CID_LEN, MAX_VARINT};

pub const PADDING: u64 = 0x00;
pub const PING: u64 = 0x01;
pub const ACK: u64 = 0x02;
pub const ACK_ECN: u64 = 0x03;
pub const RESET_STREAM: u64 = 0x04;
pub const STOP_SENDING: u64 = 0x05;
pub const CRYPTO: u64 = 0x06;
pub const NEW_TOKEN: u64 = 0x07;
pub const STREAM: u64 = 0x08;
pub const MAX_DATA: u64 = 0x10;
pub const MAX_STREAM_DATA: u64 = 0x11;
pub const MAX_STREAMS_BIDI: u64 = 0x12;
pub const MAX_STREAMS_UNI: u64 = 0x13;
pub const DATA_BLOCKED: u64 = 0x14;
pub const STREAM_DATA_BLOCKED: u64 = 0x15;
pub const STREAMS_BLOCKED_BIDI: u64 = 0x16;
pub const STREAMS_BLOCKED_UNI: u64 = 0x17;
pub const NEW_CONNECTION_ID: u64 = 0x18;
pub const RETIRE_CONNECTION_ID: u64 = 0x19;
pub const PATH_CHALLENGE: u64 = 0x1a;
pub const PATH_RESPONSE: u64 = 0x1b;
pub const CONNECTION_CLOSE: u64 = 0x1c;
pub const CONNECTION_CLOSE_APP: u64 = 0x1d;
pub const HANDSHAKE_DONE: u64 = 0x1e;

/// the most streams of one kind (2^60, RFC 9000 4.6)
pub const MAX_STREAMS: u64 = 1 << 60;

/// a frame of a packet's payload
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame<'a> {
    /// a run of PADDING bytes
    Padding(usize),
    Ping,
    /// the ranges acknowledged [low, high], highest first; the ACK Delay field (not yet scaled);
    /// the ECN counts of ACK_ECN
    Ack { ranges: Vec<(u64, u64)>, delay: u64, ecn: Option<[u64; 3]> },
    ResetStream { id: u64, code: u64, final_size: u64 },
    StopSending { id: u64, code: u64 },
    Crypto { offset: u64, data: &'a [u8] },
    NewToken(&'a [u8]),
    Stream { id: u64, offset: u64, data: &'a [u8], fin: bool },
    MaxData(u64),
    MaxStreamData { id: u64, max: u64 },
    MaxStreams { bidi: bool, max: u64 },
    DataBlocked(u64),
    StreamDataBlocked { id: u64, limit: u64 },
    StreamsBlocked { bidi: bool, limit: u64 },
    NewConnectionId { seq: u64, retire_prior_to: u64, cid: &'a [u8], token: [u8; 16] },
    RetireConnectionId(u64),
    PathChallenge([u8; 8]),
    PathResponse([u8; 8]),
    /// `app`: the application's (0x1d, no frame type); else a transport error and the frame
    /// type that caused it
    Close { app: bool, code: u64, frame_type: u64, reason: &'a [u8] },
    HandshakeDone,
}

impl Frame<'_> {
    /// it makes the peer acknowledge (RFC 9002 2: all but ACK, PADDING, CONNECTION_CLOSE)
    pub fn ack_eliciting(&self) -> bool {
        !matches!(self, Frame::Padding(_) | Frame::Ack { .. } | Frame::Close { .. })
    }

    /// a probing frame (RFC 9000 9.1): a packet of these alone does not move the connection
    pub fn probing(&self) -> bool {
        matches!(self, Frame::Padding(_) | Frame::PathChallenge(_) | Frame::PathResponse(_) | Frame::NewConnectionId { .. })
    }

    /// the frame's type
    pub fn ty(&self) -> u64 {
        match self {
            Frame::Padding(_) => PADDING,
            Frame::Ping => PING,
            Frame::Ack { ecn, .. } => if ecn.is_some() { ACK_ECN } else { ACK },
            Frame::ResetStream { .. } => RESET_STREAM,
            Frame::StopSending { .. } => STOP_SENDING,
            Frame::Crypto { .. } => CRYPTO,
            Frame::NewToken(_) => NEW_TOKEN,
            // the type put writes: LEN always, OFF and FIN as they are
            Frame::Stream { offset, fin, .. } => STREAM | 0x02 | if *offset > 0 { 0x04 } else { 0 } | *fin as u64,
            Frame::MaxData(_) => MAX_DATA,
            Frame::MaxStreamData { .. } => MAX_STREAM_DATA,
            Frame::MaxStreams { bidi, .. } => if *bidi { MAX_STREAMS_BIDI } else { MAX_STREAMS_UNI },
            Frame::DataBlocked(_) => DATA_BLOCKED,
            Frame::StreamDataBlocked { .. } => STREAM_DATA_BLOCKED,
            Frame::StreamsBlocked { bidi, .. } => if *bidi { STREAMS_BLOCKED_BIDI } else { STREAMS_BLOCKED_UNI },
            Frame::NewConnectionId { .. } => NEW_CONNECTION_ID,
            Frame::RetireConnectionId(_) => RETIRE_CONNECTION_ID,
            Frame::PathChallenge(_) => PATH_CHALLENGE,
            Frame::PathResponse(_) => PATH_RESPONSE,
            Frame::Close { app, .. } => if *app { CONNECTION_CLOSE_APP } else { CONNECTION_CLOSE },
            Frame::HandshakeDone => HANDSHAKE_DONE,
        }
    }
}

/// a frame that cannot be read: FRAME_ENCODING_ERROR (or the code given) and its type
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameError {
    pub code: u64,
    pub frame_type: u64,
}

fn bad(ty: u64) -> FrameError {
    FrameError { code: super::FRAME_ENCODING_ERROR, frame_type: ty }
}

/// the next frame of a payload
pub fn parse<'a>(r: &mut Rd<'a>) -> Result<Frame<'a>, FrameError> {
    let (ty, shortest) = r.varint_min().ok_or(bad(0))?;
    if !shortest {
        return Err(FrameError { code: super::PROTOCOL_VIOLATION, frame_type: ty });
    }
    let e = || bad(ty);
    let v = |r: &mut Rd<'a>| r.varint().ok_or(bad(ty));
    let f = match ty {
        PADDING => {
            let n = r.b.iter().take_while(|b| **b == 0).count();
            r.take(n);
            Frame::Padding(n + 1)
        }
        PING => Frame::Ping,
        ACK | ACK_ECN => {
            let largest = v(r)?;
            let delay = v(r)?;
            let count = v(r)?;
            let first = v(r)?;
            if first > largest {
                return Err(e());
            }
            let mut ranges = Vec::new();
            let mut low = largest - first;
            ranges.push((low, largest));
            for _ in 0..count {
                let gap = v(r)?;
                let len = v(r)?;
                // the next range ends gap + 2 below the last one's low end
                let high = low.checked_sub(gap + 2).ok_or(e())?;
                low = high.checked_sub(len).ok_or(e())?;
                // every range counts (a dropped one would leave packets it acknowledges to be
                // declared lost); the payload bounds their number, two bytes each at least
                ranges.push((low, high));
            }
            let ecn = if ty == ACK_ECN { Some([v(r)?, v(r)?, v(r)?]) } else { None };
            Frame::Ack { ranges, delay, ecn }
        }
        RESET_STREAM => Frame::ResetStream { id: v(r)?, code: v(r)?, final_size: v(r)? },
        STOP_SENDING => Frame::StopSending { id: v(r)?, code: v(r)? },
        CRYPTO => {
            let offset = v(r)?;
            let n = v(r)?;
            if offset.checked_add(n).is_none_or(|end| end > MAX_VARINT) {
                return Err(FrameError { code: super::FRAME_ENCODING_ERROR, frame_type: ty });
            }
            let data = r.take(usize::try_from(n).map_err(|_| e())?).ok_or(e())?;
            Frame::Crypto { offset, data }
        }
        NEW_TOKEN => {
            let n = v(r)?;
            let t = r.take(usize::try_from(n).map_err(|_| e())?).ok_or(e())?;
            if t.is_empty() {
                return Err(e());
            }
            Frame::NewToken(t)
        }
        0x08..=0x0f => {
            let id = v(r)?;
            let offset = if ty & 0x04 != 0 { v(r)? } else { 0 };
            let data = if ty & 0x02 != 0 {
                let n = v(r)?;
                r.take(usize::try_from(n).map_err(|_| e())?).ok_or(e())?
            } else {
                let all = r.b;
                r.take(all.len());
                all
            };
            // the end of a stream's data stays within 2^62 - 1 (19.8)
            if offset.checked_add(data.len() as u64).is_none_or(|end| end > MAX_VARINT) {
                return Err(FrameError { code: super::FRAME_ENCODING_ERROR, frame_type: ty });
            }
            Frame::Stream { id, offset, data, fin: ty & 0x01 != 0 }
        }
        MAX_DATA => Frame::MaxData(v(r)?),
        MAX_STREAM_DATA => Frame::MaxStreamData { id: v(r)?, max: v(r)? },
        MAX_STREAMS_BIDI | MAX_STREAMS_UNI => {
            let max = v(r)?;
            if max > MAX_STREAMS {
                return Err(e());
            }
            Frame::MaxStreams { bidi: ty == MAX_STREAMS_BIDI, max }
        }
        DATA_BLOCKED => Frame::DataBlocked(v(r)?),
        STREAM_DATA_BLOCKED => Frame::StreamDataBlocked { id: v(r)?, limit: v(r)? },
        STREAMS_BLOCKED_BIDI | STREAMS_BLOCKED_UNI => {
            let limit = v(r)?;
            if limit > MAX_STREAMS {
                return Err(e());
            }
            Frame::StreamsBlocked { bidi: ty == STREAMS_BLOCKED_BIDI, limit }
        }
        NEW_CONNECTION_ID => {
            let seq = v(r)?;
            let retire_prior_to = v(r)?;
            let n = r.u8().ok_or(e())? as usize;
            if n == 0 || n > MAX_CID_LEN || retire_prior_to > seq {
                return Err(e());
            }
            let cid = r.take(n).ok_or(e())?;
            let mut token = [0u8; 16];
            token.copy_from_slice(r.take(16).ok_or(e())?);
            Frame::NewConnectionId { seq, retire_prior_to, cid, token }
        }
        RETIRE_CONNECTION_ID => Frame::RetireConnectionId(v(r)?),
        PATH_CHALLENGE | PATH_RESPONSE => {
            let mut d = [0u8; 8];
            d.copy_from_slice(r.take(8).ok_or(e())?);
            if ty == PATH_CHALLENGE { Frame::PathChallenge(d) } else { Frame::PathResponse(d) }
        }
        CONNECTION_CLOSE | CONNECTION_CLOSE_APP => {
            let code = v(r)?;
            let frame_type = if ty == CONNECTION_CLOSE { v(r)? } else { 0 };
            let n = v(r)?;
            let reason = r.take(usize::try_from(n).map_err(|_| e())?).ok_or(e())?;
            Frame::Close { app: ty == CONNECTION_CLOSE_APP, code, frame_type, reason }
        }
        HANDSHAKE_DONE => Frame::HandshakeDone,
        _ => return Err(e()),
    };
    Ok(f)
}

/// may a packet of this kind carry the frame (RFC 9000 12.4, table 3): Initial and Handshake
/// carry PADDING, PING, ACK, CRYPTO and the transport's CONNECTION_CLOSE; 0-RTT neither ACK,
/// CRYPTO, HANDSHAKE_DONE, NEW_TOKEN, PATH_RESPONSE nor RETIRE_CONNECTION_ID
pub fn allowed(kind: super::packet::Kind, f: &Frame) -> bool {
    use super::packet::Kind;
    match kind {
        Kind::Initial | Kind::Handshake => matches!(f, Frame::Padding(_) | Frame::Ping | Frame::Ack { .. } | Frame::Crypto { .. } | Frame::Close { app: false, .. }),
        Kind::ZeroRtt => !matches!(f, Frame::Ack { .. } | Frame::Crypto { .. } | Frame::HandshakeDone | Frame::NewToken(_) | Frame::PathResponse(_) | Frame::RetireConnectionId(_)),
        _ => true,
    }
}

// ------------------------------------------------------------------ writing

/// an ACK frame of these ranges [low, high] (highest first), the delay already scaled
pub fn put_ack(out: &mut Vec<u8>, ranges: &[(u64, u64)], delay: u64) {
    let Some(&(low, high)) = ranges.first() else { return };
    put_varint(out, ACK);
    put_varint(out, high);
    put_varint(out, delay);
    put_varint(out, ranges.len() as u64 - 1);
    put_varint(out, high - low);
    let mut prev_low = low;
    for &(l, h) in &ranges[1..] {
        put_varint(out, prev_low - h - 2);
        put_varint(out, h - l);
        prev_low = l;
    }
}

/// the bytes of an ACK frame of these ranges
pub fn ack_len(ranges: &[(u64, u64)], delay: u64) -> usize {
    let Some(&(low, high)) = ranges.first() else { return 0 };
    let mut n = 1 + varint_len(high) + varint_len(delay) + varint_len(ranges.len() as u64 - 1) + varint_len(high - low);
    let mut prev_low = low;
    for &(l, h) in &ranges[1..] {
        n += varint_len(prev_low - h - 2) + varint_len(h - l);
        prev_low = l;
    }
    n
}

/// a CRYPTO frame's header (the data follows)
pub fn put_crypto_header(out: &mut Vec<u8>, offset: u64, len: usize) {
    put_varint(out, CRYPTO);
    put_varint(out, offset);
    put_varint(out, len as u64);
}

pub fn crypto_header_len(offset: u64, len: usize) -> usize {
    1 + varint_len(offset) + varint_len(len as u64)
}

/// a STREAM frame's header with its offset and length (the data follows)
pub fn put_stream_header(out: &mut Vec<u8>, id: u64, offset: u64, len: usize, fin: bool) {
    let mut ty = STREAM | 0x02;
    if offset > 0 {
        ty |= 0x04;
    }
    if fin {
        ty |= 0x01;
    }
    put_varint(out, ty);
    put_varint(out, id);
    if offset > 0 {
        put_varint(out, offset);
    }
    put_varint(out, len as u64);
}

pub fn stream_header_len(id: u64, offset: u64, len: usize) -> usize {
    1 + varint_len(id) + if offset > 0 { varint_len(offset) } else { 0 } + varint_len(len as u64)
}

/// a whole frame, any of them: ACK and ACK_ECN with their ranges and counts, CRYPTO and STREAM
/// with their data (a header alone, the data written apart: put_crypto_header,
/// put_stream_header)
pub fn put(out: &mut Vec<u8>, f: &Frame) {
    match f {
        Frame::Padding(n) => out.resize(out.len() + n, 0),
        Frame::Ping => put_varint(out, PING),
        Frame::Ack { ranges, delay, ecn } => {
            // ACK_ECN with its three counts when it has them (this side sends none of its own)
            match ecn {
                Some(c) => {
                    let mut b = Vec::new();
                    put_ack(&mut b, ranges, *delay);
                    if !b.is_empty() {
                        put_varint(out, ACK_ECN);
                        out.extend_from_slice(&b[1..]);
                        for v in c {
                            put_varint(out, *v);
                        }
                    }
                }
                None => put_ack(out, ranges, *delay),
            }
        }
        Frame::ResetStream { id, code, final_size } => {
            put_varint(out, RESET_STREAM);
            put_varint(out, *id);
            put_varint(out, *code);
            put_varint(out, *final_size);
        }
        Frame::StopSending { id, code } => {
            put_varint(out, STOP_SENDING);
            put_varint(out, *id);
            put_varint(out, *code);
        }
        Frame::Crypto { offset, data } => {
            put_crypto_header(out, *offset, data.len());
            out.extend_from_slice(data);
        }
        Frame::NewToken(t) => {
            put_varint(out, NEW_TOKEN);
            put_varint(out, t.len() as u64);
            out.extend_from_slice(t);
        }
        Frame::Stream { id, offset, data, fin } => {
            put_stream_header(out, *id, *offset, data.len(), *fin);
            out.extend_from_slice(data);
        }
        Frame::MaxData(m) => {
            put_varint(out, MAX_DATA);
            put_varint(out, *m);
        }
        Frame::MaxStreamData { id, max } => {
            put_varint(out, MAX_STREAM_DATA);
            put_varint(out, *id);
            put_varint(out, *max);
        }
        Frame::MaxStreams { bidi, max } => {
            put_varint(out, if *bidi { MAX_STREAMS_BIDI } else { MAX_STREAMS_UNI });
            put_varint(out, *max);
        }
        Frame::DataBlocked(l) => {
            put_varint(out, DATA_BLOCKED);
            put_varint(out, *l);
        }
        Frame::StreamDataBlocked { id, limit } => {
            put_varint(out, STREAM_DATA_BLOCKED);
            put_varint(out, *id);
            put_varint(out, *limit);
        }
        Frame::StreamsBlocked { bidi, limit } => {
            put_varint(out, if *bidi { STREAMS_BLOCKED_BIDI } else { STREAMS_BLOCKED_UNI });
            put_varint(out, *limit);
        }
        Frame::NewConnectionId { seq, retire_prior_to, cid, token } => {
            put_varint(out, NEW_CONNECTION_ID);
            put_varint(out, *seq);
            put_varint(out, *retire_prior_to);
            out.push(cid.len() as u8);
            out.extend_from_slice(cid);
            out.extend_from_slice(token);
        }
        Frame::RetireConnectionId(s) => {
            put_varint(out, RETIRE_CONNECTION_ID);
            put_varint(out, *s);
        }
        Frame::PathChallenge(d) => {
            put_varint(out, PATH_CHALLENGE);
            out.extend_from_slice(d);
        }
        Frame::PathResponse(d) => {
            put_varint(out, PATH_RESPONSE);
            out.extend_from_slice(d);
        }
        Frame::Close { app, code, frame_type, reason } => {
            put_varint(out, if *app { CONNECTION_CLOSE_APP } else { CONNECTION_CLOSE });
            put_varint(out, *code);
            if !*app {
                put_varint(out, *frame_type);
            }
            put_varint(out, reason.len() as u64);
            out.extend_from_slice(reason);
        }
        Frame::HandshakeDone => put_varint(out, HANDSHAKE_DONE),
    }
}

/// the bytes a frame takes when written
pub fn len(f: &Frame) -> usize {
    let mut v = Vec::new();
    put(&mut v, f);
    v.len()
}

/// the name of a frame type
pub fn name(ty: u64) -> &'static str {
    match ty {
        PADDING => "PADDING",
        PING => "PING",
        ACK | ACK_ECN => "ACK",
        RESET_STREAM => "RESET_STREAM",
        STOP_SENDING => "STOP_SENDING",
        CRYPTO => "CRYPTO",
        NEW_TOKEN => "NEW_TOKEN",
        0x08..=0x0f => "STREAM",
        MAX_DATA => "MAX_DATA",
        MAX_STREAM_DATA => "MAX_STREAM_DATA",
        MAX_STREAMS_BIDI | MAX_STREAMS_UNI => "MAX_STREAMS",
        DATA_BLOCKED => "DATA_BLOCKED",
        STREAM_DATA_BLOCKED => "STREAM_DATA_BLOCKED",
        STREAMS_BLOCKED_BIDI | STREAMS_BLOCKED_UNI => "STREAMS_BLOCKED",
        NEW_CONNECTION_ID => "NEW_CONNECTION_ID",
        RETIRE_CONNECTION_ID => "RETIRE_CONNECTION_ID",
        PATH_CHALLENGE => "PATH_CHALLENGE",
        PATH_RESPONSE => "PATH_RESPONSE",
        CONNECTION_CLOSE | CONNECTION_CLOSE_APP => "CONNECTION_CLOSE",
        HANDSHAKE_DONE => "HANDSHAKE_DONE",
        _ => "unknown",
    }
}
