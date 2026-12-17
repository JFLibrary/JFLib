// ring -- (G7f; engine wave 1: shared by particles.rs and smoke.rs) the records of particles on the GPU: born on the CPU, copied into the
// next places of a ring inside the frame's commands, the oldest overwritten, never read back.  W words a record; a record begins with its
// place, its birth (word 3, microseconds since the epoch), its velocity and its life (word 7, seconds; 0: no particle).
//
// The clock counts microseconds in 32 bits: ages are wrapped differences.  When nothing is alive and the epoch is older than half an hour
// a new one begins (the ring cleared); while something lives, places whose records died long ago are zeroed before their age wraps and
// wakes them.  What a frame sent that never went out is sent again with the next.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use gpu::*;

use crate::particles::{LIFE_MAX, micros};

pub(crate) struct Ring<const W: usize> {
    pub cap: u32,
    pub buf: Buffer,
    /// the ring is new: cleared by the next frame
    pub fresh: bool,
    head: u32,
    /// the records born since the last prepare (from place `first`), those the last prepare sent (sent again when its frame never went out)
    pending: Vec<[u32; W]>,
    first: u32,
    last: Vec<[u32; W]>,
    last_first: u32,
    /// this frame's copies into the ring: (first place, records, where in the frame's upload buffer)
    copies: [(u32, u32, u64); 2],
    pub epoch: f64,
    alive_until: f64,
    /// the records written so far (global numbers: a record's place is its number modulo cap), and the writes of the last LIFE_MAX seconds:
    /// (first number, records, time)
    total: u64,
    writes: VecDeque<(u64, u32, f64)>,
    /// places whose records died LIFE_MAX ago and are still there: zeroed by the next frame (a zero record has life 0)
    zeros: Vec<(u32, u32)>,
    /// those the frame in preparation zeroes (until it went to the GPU)
    zero_frame: Vec<(u32, u32)>,
}

impl<const W: usize> Ring<W> {
    /// bytes of a record
    pub const BYTES: u64 = W as u64 * 4;

    pub fn new(dev: &Device, cap: u32, now: f64) -> Result<Ring<W>> {
        let buf = dev.create_buffer(&BufferDesc { size: cap as u64 * Self::BYTES, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
        Ok(Ring { cap, buf, fresh: true, head: 0, pending: Vec::new(), first: 0, last: Vec::new(), last_first: 0, copies: [(0, 0, 0); 2], epoch: now, alive_until: now,
                  total: 0, writes: VecDeque::new(), zeros: Vec::new(), zero_frame: Vec::new() })
    }

    // (third review) the records last written more than the longest life ago are dead: zero their places before their age in 32-bit
    // microseconds wraps (4295 s) and wakes them; a lasting emitter keeps the epoch, so records the ring never overwrites would come
    // back 71.6 min after their birth
    fn bury(&mut self, now: f64) {
        while let Some(&(g0, n, at)) = self.writes.front() {
            let g1 = g0 + n as u64;
            let held = self.total.saturating_sub(self.cap as u64);
            if g1 <= held {
                // overwritten since
                self.writes.pop_front();
                continue;
            }
            if now - at <= LIFE_MAX as f64 {
                break;
            }
            self.writes.pop_front();
            let (a, b) = (g0.max(held), g1);
            let cap = self.cap as u64;
            let first = (a % cap) as u32;
            let run = (b - a).min(cap - a % cap) as u32;
            self.zeros.push((first, run));
            if ((b - a) as u32) > run {
                self.zeros.push((0, (b - a) as u32 - run));
            }
        }
    }

    // a new ring (cleared by the next frame): nothing written, nothing to zero
    fn reset_log(&mut self) {
        self.writes.clear();
        self.zeros.clear();
    }

    /// the clock moves to t: a new epoch when nothing lives and the old one is long ago, else the long dead zeroed
    pub fn set_time(&mut self, t: f64) {
        if t >= self.alive_until && t - self.epoch > 1800.0 {
            self.epoch = t;
            self.fresh = true;
            self.pending.clear();
            self.reset_log();
        } else {
            self.bury(t);
        }
    }

    /// something may be alive at t
    pub fn alive(&self, t: f64) -> bool {
        t < self.alive_until
    }

    /// `count` records born at `now`, the last of them dead at `until`: make(j, birth) for j in 0 .. count, birth: now in the ring's
    /// microseconds.  More than the ring holds: only the last ones are made
    pub fn births(&mut self, count: u32, now: f64, until: f64, make: &mut dyn FnMut(u32, u32) -> [u32; W]) {
        let birth = micros(now - self.epoch);
        // (more than the ring holds: only the last ones would stay)
        let skip = count.saturating_sub(self.cap);
        if skip > 0 {
            self.pending.clear();
        }
        if self.pending.is_empty() {
            self.first = (self.head + skip) % self.cap;
        }
        for j in skip..count {
            self.pending.push(make(j, birth));
        }
        if count > skip {
            self.writes.push_back((self.total + skip as u64, count - skip, now));
        }
        self.total += count as u64;
        self.head = ((self.head as u64 + count as u64) % self.cap as u64) as u32;
        self.trim();
        self.alive_until = self.alive_until.max(until);
    }

    // (of more pending ones than the ring holds only the last stay)
    fn trim(&mut self) {
        if self.pending.len() > self.cap as usize {
            let drop = self.pending.len() - self.cap as usize;
            self.pending.drain(..drop);
            self.first = ((self.first as u64 + drop as u64) % self.cap as u64) as u32;
        }
    }

    /// all of them die now
    pub fn clear(&mut self, now: f64) {
        self.fresh = true;
        self.pending.clear();
        self.last.clear();
        self.alive_until = now;
        self.reset_log();
    }

    /// (prepare) the last prepare's frame never went out: what it sent is born again
    pub fn again(&mut self) {
        if self.last.is_empty() {
            return;
        }
        let mut again = core::mem::take(&mut self.last);
        self.first = self.last_first;
        again.append(&mut self.pending);
        self.pending = again;
        self.trim();
    }

    /// (prepare) the records born since the last prepare into this frame's upload buffer, and where they go in the ring (two runs at most:
    /// its end, then its start) -> bytes
    pub fn upload(&mut self, dev: &Device, up: &mut Option<Buffer>) -> Result<u64> {
        self.copies = [(0, 0, 0); 2];
        self.last.clear();
        let z = core::mem::take(&mut self.zeros);
        self.zero_frame.extend(z);
        if self.pending.is_empty() {
            return Ok(0);
        }
        let n = self.pending.len() as u64;
        let bytes = n * Self::BYTES;
        if up.as_ref().is_none_or(|b| b.size() < bytes) {
            *up = Some(dev.create_buffer(&BufferDesc { size: bytes.next_power_of_two().max(4096), usage: BufferUsage::NONE, memory: MemoryKind::Upload })?);
        }
        if let Some(b) = up {
            b.write(0, &self.pending)?;
        }
        let first = self.first;
        let run = (self.cap - first).min(n as u32);
        self.copies[0] = (first, run, 0);
        if (run as u64) < n {
            self.copies[1] = (0, n as u32 - run, run as u64 * Self::BYTES);
        }
        self.last_first = first;
        self.last = core::mem::take(&mut self.pending);
        Ok(bytes)
    }

    /// (record, with the frame's copies) a new ring cleared, the long dead zeroed, those born for this frame into it
    pub fn record<'a>(&'a self, e: &mut CommandEncoder<'a>, up: Option<&'a Buffer>) {
        if self.fresh {
            e.fill_buffer(&self.buf, 0, self.buf.size(), 0);
            if self.copies[0].1 > 0 {
                e.barrier(Access::COPY_WRITE, Access::COPY_WRITE);
            }
        } else if !self.zero_frame.is_empty() {
            // (third review) dead records about to wake: their places zeroed (the new records lie elsewhere)
            for &(first, count) in &self.zero_frame {
                e.fill_buffer(&self.buf, first as u64 * Self::BYTES, count as u64 * Self::BYTES, 0);
            }
            if self.copies[0].1 > 0 {
                e.barrier(Access::COPY_WRITE, Access::COPY_WRITE);
            }
        }
        if let Some(up) = up {
            for &(first, count, at) in &self.copies {
                if count > 0 {
                    e.copy_buffer(up, at, &self.buf, first as u64 * Self::BYTES, count as u64 * Self::BYTES);
                }
            }
        }
    }

    /// the frame went out: it cleared a new ring and took those born for it
    pub fn submitted(&mut self) {
        self.fresh = false;
        self.last.clear();
        self.zero_frame.clear();
    }
}
