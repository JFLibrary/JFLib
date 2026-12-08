// stream -- the two halves of a QUIC stream (RFC 9000 2, 3, 4): what is sent (the data kept until
// it is acknowledged, the ranges still to send, new and lost ones, the peer's limit, RESET_STREAM)
// and what is received (out of order into place, the final size and its checks, our limit and
// its updates); the CRYPTO stream of a level uses the receiving half too

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use super::{Ranges, FINAL_SIZE_ERROR, FLOW_CONTROL_ERROR, PROTOCOL_VIOLATION};

/// the pieces of a stream's data received out of order and not yet read (more: the peer is
/// refused, no honest one cuts a window into that many)
pub const MAX_PIECES: usize = 4096;

/// stream IDs (RFC 9000 2.1): bit 0 the side that opened it (1: the server), bit 1 one way
pub fn is_uni(id: u64) -> bool {
    id & 2 != 0
}

pub fn by_server(id: u64) -> bool {
    id & 1 != 0
}

/// the sending half
#[derive(Default)]
pub struct SendStream {
    /// the data from `base` on (below it everything is acknowledged)
    buf: VecDeque<u8>,
    base: u64,
    /// the ranges still to send (new data, and data of lost packets)
    pending: Ranges,
    /// acknowledged ranges above base
    acked: Ranges,
    /// the program ended the stream
    pub fin: bool,
    fin_pending: bool,
    pub fin_acked: bool,
    /// the highest offset sent so far (bytes past it count against the connection's window)
    pub sent_max: u64,
    /// the peer's limit (MAX_STREAM_DATA)
    pub max: u64,
    /// we reset the stream: the code and the final size; acknowledged
    pub reset: Option<(u64, u64)>,
    pub reset_pending: bool,
    pub reset_acked: bool,
    /// every byte written (and a FIN written) was acknowledged when the reset came: nothing lost
    pub delivered_at_reset: bool,
    /// the reset answered the peer's STOP_SENDING (not one of the program's)
    pub reset_by_stop: bool,
    /// the peer asked us to stop (STOP_SENDING): its code
    pub stopped: Option<u64>,
    /// the limit a STREAM_DATA_BLOCKED was sent at
    pub blocked_at: Option<u64>,
    pub blocked_pending: bool,
}

impl SendStream {
    pub fn new(max: u64) -> SendStream {
        SendStream { max, ..Default::default() }
    }

    /// the bytes written so far (the next offset)
    pub fn written(&self) -> u64 {
        self.base + self.buf.len() as u64
    }

    /// the bytes kept (written and not acknowledged)
    pub fn buffered(&self) -> usize {
        self.buf.len()
    }

    /// takes up to `room` bytes of data from the program -> how many
    pub fn write(&mut self, data: &[u8], room: usize) -> usize {
        if self.fin || self.reset.is_some() {
            return 0;
        }
        let n = data.len().min(room);
        let at = self.written();
        self.buf.extend(&data[..n]);
        self.pending.insert(at, at + n as u64);
        n
    }

    pub fn finish(&mut self) {
        if !self.fin && self.reset.is_none() {
            self.fin = true;
            self.fin_pending = true;
        }
    }

    /// something to send: data, a FIN, a reset
    pub fn wants_send(&self) -> bool {
        self.reset.is_none() && (self.fin_pending || self.pending.list.first().is_some_and(|r| r.0 < self.max))
    }

    /// data waits and the peer's limit holds it back
    pub fn pending_blocked(&self) -> bool {
        self.reset.is_none() && self.pending.list.first().is_some_and(|r| r.0 >= self.max)
    }

    /// the next piece to send: at most `max_len` bytes, within the peer's limit and, for bytes
    /// past sent_max, within `conn_credit` -> (offset, len, fin)
    pub fn next(&self, max_len: usize, conn_credit: u64) -> Option<(u64, usize, bool)> {
        if self.reset.is_some() {
            return None;
        }
        let written = self.written();
        if let Some(&(s, e)) = self.pending.list.first() {
            let mut end = e.min(self.max).min(s.saturating_add(max_len as u64));
            if end > self.sent_max {
                // bytes never sent before need the connection's credit
                end = end.min(self.sent_max.max(s).saturating_add(conn_credit));
            }
            if end > s {
                return Some((s, (end - s) as usize, self.fin_pending && end == written));
            }
            return None; // blocked by a limit
        }
        // a FIN alone (all data sent)
        if self.fin_pending {
            return Some((written, 0, true));
        }
        None
    }

    /// the bytes of [offset, offset + len)
    pub fn data(&self, offset: u64, len: usize, out: &mut Vec<u8>) {
        let start = (offset - self.base) as usize;
        let (a, b) = self.buf.as_slices();
        for i in start..start + len {
            out.push(if i < a.len() { a[i] } else { b[i - a.len()] });
        }
    }

    /// a piece went out
    pub fn on_sent(&mut self, offset: u64, len: usize, fin: bool) {
        let end = offset + len as u64;
        self.pending.remove(offset, end);
        self.sent_max = self.sent_max.max(end);
        if fin {
            self.fin_pending = false;
        }
    }

    pub fn on_lost(&mut self, offset: u64, len: u64, fin: bool) {
        if self.reset.is_some() {
            return;
        }
        let start = offset.max(self.base);
        let end = offset + len;
        // only what is not acknowledged since
        let mut s = start;
        while s < end {
            if self.acked.contains(s) {
                let next = self.acked.list.iter().find(|r| r.0 <= s && s < r.1).map(|r| r.1).unwrap_or(s + 1);
                s = next;
                continue;
            }
            let next_acked = self.acked.list.iter().find(|r| r.0 > s).map(|r| r.0).unwrap_or(end);
            let e = end.min(next_acked);
            self.pending.insert(s, e);
            s = e;
        }
        if fin && !self.fin_acked {
            self.fin_pending = true;
        }
    }

    /// a piece was acknowledged -> bytes freed from the buffer
    pub fn on_acked(&mut self, offset: u64, len: u64, fin: bool) -> usize {
        if fin {
            self.fin_acked = true;
        }
        let end = offset + len;
        if fin {
            self.fin_pending = false;
        }
        self.pending.remove(offset, end);
        if end <= self.base {
            return 0;
        }
        self.acked.insert(offset.max(self.base), end);
        let mut freed = 0;
        if let Some(&(s, e)) = self.acked.list.first() {
            if s <= self.base {
                let n = (e - self.base) as usize;
                self.buf.drain(..n);
                self.base = e;
                self.acked.pop_first();
                freed = n;
            }
        }
        freed
    }

    /// every byte and the FIN acknowledged; a reset stream: its RESET_STREAM acknowledged (a
    /// FIN acknowledged before the reset says nothing then: earlier bytes may still have been
    /// out)
    pub fn done(&self) -> bool {
        if self.reset.is_some() {
            self.reset_acked
        } else {
            self.fin && self.fin_acked && self.buf.is_empty()
        }
    }

    /// every byte written so far acknowledged, the FIN too when it was written (a stream kept
    /// open counts once its bytes are); a reset stream: its RESET_STREAM acknowledged
    pub fn all_acked(&self) -> bool {
        if self.reset.is_some() {
            // (a reset after everything was acknowledged takes nothing back)
            self.delivered_at_reset || self.reset_acked
        } else {
            self.buf.is_empty() && (!self.fin || self.fin_acked)
        }
    }

    /// resets the stream with `code` -> the final size
    pub fn do_reset(&mut self, code: u64) -> u64 {
        let fs = self.sent_max;
        if self.reset.is_none() {
            self.delivered_at_reset = self.all_acked();
            self.reset = Some((code, fs));
            self.reset_pending = true;
            self.pending = Ranges::new();
            self.fin_pending = false;
            // (its memory too: the stream may stay for its other half)
            self.buf = VecDeque::new();
            self.base = fs;
        }
        self.reset.map_or(fs, |r| r.1)
    }
}

/// the receiving half (and a level's CRYPTO stream)
#[derive(Default)]
pub struct RecvStream {
    /// the bytes from `read` on, gaps as zeros
    buf: VecDeque<u8>,
    have: Ranges,
    /// what the program has read
    pub read: u64,
    /// the highest offset received (it counts against the connection's window)
    pub highest: u64,
    pub final_size: Option<u64>,
    /// our limit (MAX_STREAM_DATA) and the window it moves by
    pub max: u64,
    pub window: u64,
    pub max_pending: bool,
    /// the peer reset the stream: its code
    pub reset: Option<u64>,
    /// we asked the peer to stop (STOP_SENDING): our code; where the program had read to then
    pub stop: Option<u64>,
    pub stop_at: u64,
    pub stop_pending: bool,
    /// the program read the FIN or the reset
    pub done_read: bool,
}

impl RecvStream {
    pub fn new(window: u64) -> RecvStream {
        RecvStream { max: window, window, ..Default::default() }
    }

    /// data at `offset` -> how far `highest` moved (for the connection's window), or the error
    /// code (FLOW_CONTROL_ERROR past our limit, FINAL_SIZE_ERROR against a known final size)
    pub fn on_data(&mut self, offset: u64, data: &[u8], fin: bool) -> Result<u64, u64> {
        let end = offset.checked_add(data.len() as u64).ok_or(FLOW_CONTROL_ERROR)?;
        if let Some(f) = self.final_size {
            if end > f || (fin && end != f) {
                return Err(FINAL_SIZE_ERROR);
            }
        }
        if fin && end < self.highest {
            return Err(FINAL_SIZE_ERROR);
        }
        if end > self.max {
            return Err(FLOW_CONTROL_ERROR);
        }
        // the buffer's offsets as usize before anything changes (a window past what a 32-bit
        // target can hold is a flow-control error, not a cut offset)
        let keep = self.reset.is_none() && self.stop.is_none() && end > self.read;
        let (skip, at, need) = if keep {
            let skip = usize::try_from(self.read.saturating_sub(offset)).map_err(|_| FLOW_CONTROL_ERROR)?;
            let at = usize::try_from(offset.max(self.read) - self.read).map_err(|_| FLOW_CONTROL_ERROR)?;
            let need = usize::try_from(end - self.read).map_err(|_| FLOW_CONTROL_ERROR)?;
            (skip, at, need)
        } else {
            (0, 0, 0)
        };
        if fin {
            self.final_size = Some(end);
        }
        let grew = end.saturating_sub(self.highest);
        self.highest = self.highest.max(end);
        // after a reset: counted, not kept; after a stop what came is known too (all_in), its bytes
        // not kept
        if self.reset.is_none() && self.stop.is_some() && end > offset.max(self.stop_at) {
            self.have.insert(offset.max(self.stop_at), end);
            if self.have.len() > MAX_PIECES {
                return Err(PROTOCOL_VIOLATION);
            }
        }
        // the part not read yet
        if keep {
            let s = offset.max(self.read);
            if self.buf.len() < need {
                self.buf.resize(need, 0);
            }
            for (i, b) in data[skip..].iter().enumerate() {
                self.buf[at + i] = *b;
            }
            self.have.insert(s, end);
            if self.have.len() > MAX_PIECES {
                return Err(PROTOCOL_VIOLATION);
            }
        }
        Ok(grew)
    }

    /// RESET_STREAM -> how far `highest` moved, or FINAL_SIZE_ERROR
    pub fn on_reset(&mut self, code: u64, final_size: u64) -> Result<u64, u64> {
        if let Some(f) = self.final_size {
            if f != final_size {
                return Err(FINAL_SIZE_ERROR);
            }
        }
        if final_size < self.highest {
            return Err(FINAL_SIZE_ERROR);
        }
        if final_size > self.max {
            return Err(FLOW_CONTROL_ERROR);
        }
        let grew = final_size - self.highest;
        self.highest = final_size;
        self.final_size = Some(final_size);
        if self.reset.is_none() {
            self.reset = Some(code);
        }
        // the bytes go, their memory too (the connection's credit came back at once)
        self.buf = VecDeque::new();
        self.have = Ranges::new();
        Ok(grew)
    }

    /// bytes ready in order
    pub fn ready(&self) -> usize {
        // never past what the buffer holds (bytes let go by discard are known, not kept)
        match self.have.list.first() {
            Some(&(s, e)) if s == self.read => ((e - s) as usize).min(self.buf.len()),
            _ => 0,
        }
    }

    /// data or the end to read
    pub fn readable(&self) -> bool {
        !self.done_read && (self.ready() > 0 || self.reset.is_some() || self.final_size == Some(self.read))
    }

    /// reads in order -> (bytes, the FIN reached); a reset stream reads nothing
    pub fn read(&mut self, out: &mut [u8]) -> (usize, bool) {
        let n = self.ready().min(out.len());
        for (i, b) in self.buf.drain(..n).enumerate() {
            out[i] = b;
        }
        if n > 0 {
            self.have.remove(self.read, self.read + n as u64);
            self.read += n as u64;
        }
        let fin = self.final_size == Some(self.read) && self.reset.is_none();
        if fin {
            self.done_read = true;
        }
        // the limit moves when half of the window is read (a window of one byte: when it is used
        // up; a window of 0 never)
        if self.final_size.is_none() && self.max - self.read < (self.window / 2).max(self.window.min(1)) {
            self.max = self.read + self.window;
            self.max_pending = true;
        }
        (n, fin)
    }

    /// every byte up to the final size came, read or not (after a stop too, though none is kept), or
    /// the peer reset the stream -- a STOP_SENDING says nothing more then
    pub fn all_in(&self) -> bool {
        let from = if self.stop.is_some() { self.stop_at } else { self.read };
        self.reset.is_some() || self.final_size.is_some_and(|f| self.have.covers(from, f))
    }

    /// the program stopped reading (STOP_SENDING): the bytes kept go with their memory; what
    /// came stays known (all_in)
    pub fn discard(&mut self) {
        self.buf = VecDeque::new();
    }

    /// the whole stream arrived (data and FIN) or was reset
    pub fn complete(&self) -> bool {
        self.reset.is_some() || self.final_size.is_some_and(|f| self.have.covers(self.read, f) || self.read == f)
    }

    /// the bytes ready in order, taken out (a CRYPTO stream's)
    pub fn take_ready(&mut self) -> Vec<u8> {
        let n = self.ready();
        let v: Vec<u8> = self.buf.drain(..n).collect();
        if n > 0 {
            self.have.remove(self.read, self.read + n as u64);
            self.read += n as u64;
        }
        v
    }
}
