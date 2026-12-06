// frag -- unreliable messages over one payload (docs/TRANSPORT.md "Unzuverlässige Nachrichten in
// Stücken"), without I/O
//
//   pieces(len, room) -> Option<count>        how many FRAGMENT packets a message takes (2 ..= MAX_PIECES)
//   header(payload) -> Option<(index, count)>  a FRAGMENT payload's head, checked
//   wire_len(len, room)                       its bytes on a stream (DATA or its pieces)
//   largest(room, max) / largest_within(budget, room)   the largest message send takes; the largest
//                                             whose bytes on a stream fit a queue of `budget`
//   Reassembly::new(max_message)              the receiver's table of messages being put together
//   reassembly.take(seq, payload, latest, now) -> Err(protocol) / Ok(Some((first, message))) / Ok(None)
//   reassembly.check_copy(seq, payload, latest, now) -> Err(protocol)   a piece the window dropped
//   reassembly.expire(latest, now)            drops what waited too long
//
// A message over one payload goes as 2 to MAX_PIECES FRAGMENT packets, written in one go by
// Conn::write_fragments, so they carry consecutive sequence numbers.  Each payload starts with
// index u8 and count u8, then a piece of `room - FRAG_HEAD` bytes (the last one shorter).  The
// receiver knows a message by the sequence number of its first piece, seq - index, and needs no id
// of its own; the receive window of conn.rs has already dropped duplicates, so every (message,
// index) comes at most once.  A message is handed out whole or not at all: a piece that is lost
// leaves it incomplete, and it goes after FRAG_TIMEOUT_US (over UDP: a stream loses nothing, and its
// messages wait for their pieces, on_stream), once its first number falls behind the
// window, or when newer ones need its room.
//
// Limits per connection (a hostile peer floods within the rate limits and no more): at most SLOTS
// messages under way, at most 4 x max_message bytes held (counted as the pieces come: nothing is
// reserved for what `count` promises), a message over max_message dropped as a whole (both sides
// must agree on max_unreliable, as on max_message; there is no negotiation).  An honest sender cuts
// equal pieces but the last, so a piece before the last that says the message will be over
// max_message drops it at once.  The oldest message under way goes first when there is no room.  A
// message dropped is remembered (the last GONE of them, until its last possible piece fell behind
// the receive window): its later pieces are dropped without starting it
// again, and it is counted once.  A piece whose message began behind the receive window (its first
// piece never came, the window moved on) starts nothing either: the message is counted as dropped
// and remembered at once.  A malformed head (index >= count, count < 2, an
// empty piece) or a count that differs from the message's other pieces breaks the protocol: an
// honest sender never writes one, and the caller ends the connection.  A copy or a stale piece that
// the receive window drops is held to the same count while this side still knows its message (under
// way, or remembered as dropped); a message already handed out is not remembered.

use alloc::vec::Vec;

use crate::conn::WINDOW;

/// the bytes before a piece: index u8, count u8
pub const FRAG_HEAD: usize = 2;
/// the most pieces a message has
pub const MAX_PIECES: usize = 255;
/// messages under way per connection
pub const SLOTS: usize = 16;
/// how long the receiver waits for a message's last piece (µs)
pub const FRAG_TIMEOUT_US: u64 = 1_000_000;
/// the messages dropped whose later pieces are recognised (while a piece of them can still come)
pub const GONE: usize = 64;

/// the number of FRAGMENT packets a message of `len` bytes takes with payloads of `room` bytes
/// (None: it fits one packet, or it needs more than MAX_PIECES)
pub fn pieces(len: usize, room: usize) -> Option<usize> {
    let piece = room.checked_sub(FRAG_HEAD).filter(|&p| p > 0)?;
    let n = len.div_ceil(piece);
    (len > room && (2..=MAX_PIECES).contains(&n)).then_some(n)
}

/// the bytes a message of `len` takes on a stream with payloads of `room` bytes: one DATA packet,
/// or its FRAGMENT packets (the WebSocket's backlog counts them before they are written)
pub fn wire_len(len: usize, room: usize) -> usize {
    match pieces(len, room) {
        Some(n) => len.saturating_add(n * (crate::packet::DATA_HEADER + FRAG_HEAD)),
        None => len.saturating_add(crate::packet::DATA_HEADER),
    }
}

/// the largest unreliable message with payloads of `room` bytes and a limit of `max`: one payload at
/// least, above it at most MAX_PIECES pieces (saturating: no overflow for any room, also on 32 bits)
pub fn largest(room: usize, max: usize) -> usize {
    room.max(max.min(MAX_PIECES.saturating_mul(room.saturating_sub(FRAG_HEAD))))
}

/// the largest message whose bytes on a stream (wire_len) fit `budget`, with payloads of `room` (0:
/// none fits)
pub fn largest_within(budget: usize, room: usize) -> usize {
    // (only up to what MAX_PIECES carry: above it wire_len counts one DATA packet, not monotonic)
    let (mut lo, mut hi) = (0usize, budget.min(largest(room, usize::MAX)));
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if wire_len(mid, room) <= budget {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// a FRAGMENT payload's index and count: None when the head is malformed (short, an empty piece,
/// count < 2, index >= count)
pub fn header(payload: &[u8]) -> Option<(u8, u8)> {
    if payload.len() <= FRAG_HEAD {
        return None;
    }
    let (index, count) = (payload[0], payload[1]);
    (count >= 2 && index < count).then_some((index, count))
}

// whether a piece numbered `last` can still come (`latest`: the newest number received): by the
// real distance, at most MAX_PIECES ahead or under the window behind
fn alive(last: u16, latest: u16) -> bool {
    (last.wrapping_sub(latest) as usize) <= MAX_PIECES || (latest.wrapping_sub(last) as usize) < WINDOW
}

struct Partial {
    first: u16,
    count: u8,
    started: u64,
    size: usize,
    pieces: Vec<(u8, Vec<u8>)>,
}

/// the receiver's messages under way (see the top of this file)
pub struct Reassembly {
    max_message: usize,
    max_bytes: usize,
    partial: Vec<Partial>,
    bytes: usize,
    // messages dropped lately: their first number, the number of their last piece, when
    gone: Vec<(u16, u16, u64)>,
    // how long a message under way may wait for a piece (u64::MAX: for good, a stream)
    timeout_us: u64,
    /// messages put together
    pub completed: u64,
    /// messages dropped: incomplete past the timeout or the window, pushed out for room, over
    /// max_message
    pub dropped: u64,
}

impl Reassembly {
    /// a table for messages of at most `max_message` bytes (0: every piece is dropped)
    pub fn new(max_message: usize) -> Reassembly {
        Reassembly { max_message, max_bytes: max_message.saturating_mul(4), partial: Vec::new(), bytes: 0, gone: Vec::new(), timeout_us: FRAG_TIMEOUT_US, completed: 0, dropped: 0 }
    }

    /// over a stream (a WebSocket) nothing is lost and the pieces come in order: a message under way
    /// waits for its next piece as long as it takes (a slow link may take more than FRAG_TIMEOUT_US
    /// between two; dropped, the sender's acks counted it delivered: CodeRabbit on #72)
    pub fn on_stream(mut self, stream: bool) -> Reassembly {
        if stream {
            self.timeout_us = u64::MAX;
        }
        self
    }

    /// bytes of pieces held now
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// messages under way now
    pub fn under_way(&self) -> usize {
        self.partial.len()
    }

    fn remove(&mut self, i: usize, latest: u16, now: u64) {
        // (remove, not swap_remove: the table keeps the order of arrival, which decides between equal
        // times; swap_remove put the newest first and pushed it out next; CodeRabbit on #74)
        let p = self.partial.remove(i);
        self.bytes -= p.size;
        self.forget(p.first, p.count, latest, now);
    }

    // a message dropped: counted once, its later pieces recognised while one can still come
    // (`latest`: the newest number received)
    fn forget(&mut self, first: u16, count: u8, latest: u16, now: u64) {
        self.dropped += 1;
        let last = first.wrapping_add(count as u16 - 1);
        // (one whose last piece is behind the window takes no place: it pushed out one whose pieces
        // can still come, and a late piece of that started it again; CodeRabbit on #70)
        if !alive(last, latest) {
            return;
        }
        if self.gone.len() >= GONE {
            self.gone.retain(|g| alive(g.1, latest));
        }
        if self.gone.len() >= GONE {
            self.gone.remove(0);
        }
        self.gone.push((first, last, now));
    }

    // whether a piece's count agrees with what this side knows of its message (under way, or
    // remembered as dropped)
    fn agrees(&self, first: u16, count: u8) -> bool {
        let last = first.wrapping_add(count as u16 - 1);
        self.gone.iter().filter(|g| g.0 == first).all(|g| g.1 == last) && self.partial.iter().filter(|p| p.first == first).all(|p| p.count == count)
    }

    /// a FRAGMENT piece that the receive window dropped as a copy or as stale (its head already
    /// checked) -> Err when its count differs from what this side still knows of its message: the
    /// same protocol break as for a new piece.  Nothing is stored
    #[allow(clippy::result_unit_err)]
    pub fn check_copy(&mut self, seq: u16, payload: &[u8], latest: u16, now: u64) -> Result<(), ()> {
        let (index, count) = header(payload).ok_or(())?;
        self.expire(latest, now);
        if self.agrees(seq.wrapping_sub(index as u16), count) { Ok(()) } else { Err(()) }
    }

    /// drop the messages that waited FRAG_TIMEOUT_US, and those whose first number fell behind the
    /// receive window (`latest`: the newest number received)
    pub fn expire(&mut self, latest: u16, now: u64) {
        let mut i = 0;
        while i < self.partial.len() {
            let p = &self.partial[i];
            if now.saturating_sub(p.started) >= self.timeout_us || latest.wrapping_sub(p.first) as usize >= WINDOW {
                self.remove(i, latest, now);
            } else {
                i += 1;
            }
        }
        // (kept while a piece of it can still come: its last number not yet behind the window, also
        // past the timeout; a review of #72 found a late piece starting the message again after a
        // second, counted twice and pushing out one under way)
        // (by the real distance, not the half circle: a last number at most MAX_PIECES ahead, or
        // under the window behind; after a jump of the numbers an old one looked like a future one
        // and dropped a new message with its first number, CodeRabbit on #74)
        self.gone.retain(|g| alive(g.1, latest));
    }

    /// the piece of a FRAGMENT packet with sequence number `seq` (authentic, new to the receive
    /// window; `latest` the newest number received) -> Err when it breaks the protocol, the whole
    /// message (with the number of its first piece) when this was its last missing piece
    #[allow(clippy::result_unit_err)]
    pub fn take(&mut self, seq: u16, payload: &[u8], latest: u16, now: u64) -> Result<Option<(u16, Vec<u8>)>, ()> {
        let (index, count) = header(payload).ok_or(())?;
        let data = &payload[FRAG_HEAD..];
        let first = seq.wrapping_sub(index as u16);
        self.expire(latest, now);
        // (the count must agree with the message's other pieces, also of one dropped)
        if !self.agrees(first, count) {
            return Err(());
        }
        if self.gone.iter().any(|g| g.0 == first) {
            return Ok(None);
        }
        // its first piece behind the window: it can never be whole (expire took any part of it)
        if latest.wrapping_sub(first) as usize >= WINDOW {
            self.forget(first, count, latest, now);
            return Ok(None);
        }
        // a piece before the last: the message has at least count - 1 pieces of its size (in u64: no
        // overflow on 32 bits)
        let least = if index + 1 < count { (count as u64 - 1) * data.len() as u64 + 1 } else { data.len() as u64 };
        let max = self.max_message as u64;
        let at = self.partial.iter().position(|p| p.first == first);
        match at {
            Some(i) => {
                let p = &self.partial[i];
                if p.pieces.iter().any(|(k, _)| *k == index) {
                    // (the window drops copies before they get here)
                    return Ok(None);
                }
                if p.size + data.len() > self.max_message || least > max {
                    self.remove(i, latest, now);
                    return Ok(None);
                }
            }
            None if least > max => {
                self.forget(first, count, latest, now);
                return Ok(None);
            }
            None => {}
        }
        // room: the oldest other messages go (max_bytes >= max_message: the message itself fits)
        while self.bytes + data.len() > self.max_bytes || (at.is_none() && self.partial.len() >= SLOTS) {
            let Some(old) = self.partial.iter().enumerate().filter(|(_, p)| p.first != first).min_by_key(|(_, p)| p.started).map(|(i, _)| i) else { break };
            self.remove(old, latest, now);
        }
        let i = match self.partial.iter().position(|p| p.first == first) {
            Some(i) => i,
            None => {
                self.partial.push(Partial { first, count, started: now, size: 0, pieces: Vec::new() });
                self.partial.len() - 1
            }
        };
        let p = &mut self.partial[i];
        p.size += data.len();
        p.pieces.push((index, Vec::from(data)));
        self.bytes += data.len();
        if p.pieces.len() < count as usize {
            return Ok(None);
        }
        let mut p = self.partial.remove(i);
        self.bytes -= p.size;
        p.pieces.sort_unstable_by_key(|(k, _)| *k);
        let mut msg = Vec::with_capacity(p.size);
        for (_, b) in &p.pieces {
            msg.extend_from_slice(b);
        }
        self.completed += 1;
        Ok(Some((first, msg)))
    }
}
