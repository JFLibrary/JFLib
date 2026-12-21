// jitter -- packets that arrive early, late, twice, out of order or not at all, played one every 20 ms
//
//   Jitter::new(min, max)                 the delay stays within min ..= max packets
//   j.push(Packet { seq, first, last, data }, now_ns)      as they arrive
//   j.pull() -> Slot                      once every 20 ms of played sound: Packet(bytes), Lost (cover it) or Idle
//   j.delay(), j.queued(), j.talking(), j.stats
//
// Speech comes in spurts (first and last mark their ends); seq counts packets, not time, so it does not jump over
// a pause.  A spurt starts to play once as many packets wait as the network needs: the lateness that 95 of the last
// 100 packets kept to, plus one.  A spurt that runs dry is covered for up to six packets and then over; a
// packet that comes after its turn is counted and dropped, also when its spurt is over by then.  What waits longer
// than it needs to is cut short again.
//
// Bytes from strangers: seq may jump, first and last may lie.  At most 64 packets wait, nothing else grows.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

/// a packet of a speaker
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    /// the speaker counts his packets (wraps around)
    pub seq: u16,
    /// he begins to speak
    pub first: bool,
    /// he stops
    pub last: bool,
    pub data: Vec<u8>,
}

/// what to play next
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    Packet(Vec<u8>),
    /// missing or late: cover it
    Lost,
    /// nobody speaks (or the spurt still waits for its first packets)
    Idle,
}

/// counted since the beginning
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JitterStats {
    pub received: u64,
    pub played: u64,
    /// covered (missing, or not there in time)
    pub lost: u64,
    /// came after their turn
    pub late: u64,
    pub duplicates: u64,
    /// dropped to catch up
    pub skipped: u64,
}

/// packets waiting at most
const CAPACITY: usize = 64;
/// packets whose lateness counts (about 2.5 s of speech)
const WINDOW: usize = 128;
/// a jump of seq this far is another speaker's counting, not a late packet
const JUMP: i32 = 250;
/// packets covered in a row before a spurt counts as over
const PATIENCE: u32 = 6;
/// between spurts, a packet from before the end of the last one is late (or came twice) for this long after the last
/// one that was not; later the speaker counts anew (he came back)
const LATE_NS: u64 = 1_000_000_000;
/// the first packets of a spurt may come together (the beginning of a word, sent once speech was sure): they say
/// nothing about the network
const TOGETHER: u32 = 2;

pub struct Jitter {
    queue: VecDeque<Packet>,
    /// the seq to play next, while a spurt plays
    next: Option<u16>,
    /// the packet played last was its spurt's last one
    over: bool,
    /// between spurts: the seq after the last one's end; when the last packet came that was not late
    passed: Option<u16>,
    came_ns: u64,
    min: usize,
    max: usize,
    delay: usize,
    /// (spurt, how long after its spurt's first packet it came, less 20 ms for each packet between; ms)
    arrivals: VecDeque<(u32, f32)>,
    /// the spurt that arrives: its number, its first packet's seq and time
    spurt: (u32, u16, u64),
    /// pulls a new spurt waited for, packets covered in a row, those covered while nothing was skipped in the count
    waited: usize,
    covered: u32,
    held: u32,
    /// the fewest packets that waited during the last pulls
    fewest: usize,
    pulls: u32,
    pub stats: JitterStats,
}

/// how far b is after a (seq wraps)
fn distance(a: u16, b: u16) -> i32 {
    b.wrapping_sub(a) as i16 as i32
}

impl Jitter {
    /// a delay of min ..= max packets of 20 ms (at least 1)
    pub fn new(min: usize, max: usize) -> Jitter {
        let min = min.clamp(1, CAPACITY / 2);
        Jitter {
            queue: VecDeque::new(),
            next: None,
            over: false,
            passed: None,
            came_ns: 0,
            min,
            max: max.clamp(min, CAPACITY / 2),
            delay: min,
            arrivals: VecDeque::new(),
            spurt: (0, 0, 0),
            waited: 0,
            covered: 0,
            held: 0,
            fewest: usize::MAX,
            pulls: 0,
            stats: JitterStats::default(),
        }
    }

    /// the packets a spurt waits for before it plays
    pub fn delay(&self) -> usize {
        self.delay
    }

    /// packets waiting
    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    /// a spurt is being played
    pub fn talking(&self) -> bool {
        self.next.is_some()
    }

    /// a packet arrived at now_ns (any clock that runs on)
    pub fn push(&mut self, p: Packet, now_ns: u64) {
        self.stats.received += 1;
        if let Some(at) = self.next.or(self.queue.front().map(|q| q.seq)) {
            let d = distance(at, p.seq);
            if d.abs() > JUMP {
                self.queue.clear();
                self.end();
                self.passed = None;
            } else if d < 0 && self.next.is_some() {
                self.stats.late += 1;
                self.learn(&p, now_ns);
                return;
            }
        }
        if self.next.is_none() && self.passed.is_some_and(|at| (-JUMP..0).contains(&distance(at, p.seq))) {
            if now_ns.saturating_sub(self.came_ns) < LATE_NS {
                // (its spurt is over: played now it would be a crumb of a word in the silence, or the same one twice)
                self.stats.late += 1;
                if !p.first {
                    self.learn(&p, now_ns);
                }
                return;
            }
            self.passed = None;
        }
        if self.queue.iter().any(|q| q.seq == p.seq) {
            self.stats.duplicates += 1;
            return;
        }
        self.came_ns = now_ns;
        self.learn(&p, now_ns);
        if self.queue.len() >= CAPACITY {
            self.queue.pop_front();
            self.stats.skipped += 1;
        }
        let at = self.queue.iter().position(|q| distance(p.seq, q.seq) > 0).unwrap_or(self.queue.len());
        self.queue.insert(at, p);
    }

    /// the delay from how late packets come
    fn learn(&mut self, p: &Packet, now_ns: u64) {
        let (n, seq, since) = self.spurt;
        let after = distance(seq, p.seq);
        // (a new spurt, a lost beginning: more than a pause of two seconds cannot be lateness)
        let ms = now_ns.saturating_sub(since) as f32 * 1.0e-6 - after as f32 * 20.0;
        if p.first || n == 0 || after.abs() > JUMP || ms > 2000.0 {
            self.spurt = (n.wrapping_add(1).max(1), p.seq, now_ns);
            return;
        }
        if (0..TOGETHER as i32).contains(&after) {
            return;
        }
        self.arrivals.push_back((n, ms));
        if self.arrivals.len() > WINDOW {
            self.arrivals.pop_front();
        }
        // late is later than the fastest packet of the same spurt
        let mut late: Vec<f32> = Vec::with_capacity(self.arrivals.len());
        let mut fastest = (0u32, 0.0f32);
        for &(n, ms) in &self.arrivals {
            if n != fastest.0 {
                fastest = (n, self.arrivals.iter().filter(|a| a.0 == n).fold(f32::MAX, |m, a| m.min(a.1)));
            }
            late.push(ms - fastest.1);
        }
        late.sort_unstable_by(f32::total_cmp);
        let most = late[(late.len() - 1) * 95 / 100];
        self.delay = ((most / 20.0 + 0.999) as usize + 1).clamp(self.min, self.max);
    }

    /// the spurt is over; what waits belongs to the next one
    fn end(&mut self) {
        self.passed = self.next.take().or(self.passed);
        self.over = false;
        (self.waited, self.covered, self.held) = (0, 0, 0);
        (self.pulls, self.fewest) = (0, usize::MAX);
    }

    /// 20 ms are due
    pub fn pull(&mut self) -> Slot {
        if self.over || self.next.is_some() && self.queue.front().is_some_and(|q| q.first) {
            self.end();
        }
        self.catch_up();
        let Some(want) = self.next else { return self.start() };
        let Some(front) = self.queue.front().map(|q| q.seq) else {
            // dry: cover it for a while without giving the place up
            if self.covered >= PATIENCE {
                self.end();
                return Slot::Idle;
            }
            self.covered += 1;
            self.held += 1;
            self.stats.lost += 1;
            return Slot::Lost;
        };
        let missing = distance(want, front).max(0) as u32;
        if missing <= self.held {
            // the packet itself, or what was covered already stood for the missing ones
            return self.play();
        }
        if self.covered >= PATIENCE {
            // (a packet far ahead waits: the spurt is over all the same, and the waiting one begins the next)
            self.end();
            return self.start();
        }
        self.covered += 1;
        self.stats.lost += 1;
        if self.queue.len() < self.delay && self.held < self.delay as u32 {
            // few wait, so it may still come: the delay grows by the wait
            self.held += 1;
        } else {
            self.next = Some(want.wrapping_add(1));
        }
        Slot::Lost
    }

    /// a spurt begins to play once enough of it waits, all of it is there, or it waited as long as it would take
    fn start(&mut self) -> Slot {
        if self.queue.is_empty() {
            return Slot::Idle;
        }
        self.waited += 1;
        if self.queue.len() < self.delay && self.waited < self.delay && !self.queue.iter().any(|q| q.last) {
            return Slot::Idle;
        }
        self.waited = 0;
        self.play()
    }

    /// more waits than the network needs: drop what is too much at once, else a packet every two seconds
    fn catch_up(&mut self) {
        if self.next.is_none() {
            return;
        }
        self.fewest = self.fewest.min(self.queue.len());
        self.pulls += 1;
        let mut drop = self.queue.len().saturating_sub(self.delay + 4);
        if self.pulls >= 100 {
            drop = drop.max((self.fewest > self.delay + 1) as usize);
            (self.pulls, self.fewest) = (0, usize::MAX);
        }
        for _ in 0..drop {
            // (never over the end of the spurt, nor the packet that marks it)
            if self.queue.front().is_some_and(|q| q.last) || self.queue.get(1).is_none_or(|q| q.first) {
                return;
            }
            self.queue.pop_front();
            self.stats.skipped += 1;
            self.next = self.queue.front().map(|q| q.seq);
            self.held = 0;
        }
    }

    fn play(&mut self) -> Slot {
        let Some(p) = self.queue.pop_front() else { return Slot::Idle };
        self.next = Some(p.seq.wrapping_add(1));
        self.over = p.last;
        (self.covered, self.held) = (0, 0);
        self.stats.played += 1;
        Slot::Packet(p.data)
    }
}
