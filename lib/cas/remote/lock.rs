// lock -- the lock of a repository in a store that keeps objects by name (S3, WebDAV, SFTP):
// lock objects, written and listed, safe on S3's consistency model; or a lock the server keeps
// itself (WebDAV LOCK), held and checked the same way
//
//   LockRoom             what the lock objects need of a store: list them with the time each
//                        was written and the server's clock, write one, remove one
//   acquire(state, room, times) -> StoreLock   by lock objects; InUse while another holder is
//                        fresh
//   LockKeeper           how a lock that is held is renewed and given up (lock objects: written
//                        again; WebDAV: LOCK with its token)
//   hold(state, keeper, token, times) -> StoreLock   a lock taken another way, kept like those
//   LockState            shared by a store and its guard: held, lost, the last renewal;
//                        state.check() before every write of the store
//   LockTimes            stale_s (30 min), refresh_ms (5 min), check_ms (10 min),
//                        lost_ms (25 min); valid(): 0 < refresh_ms < lost_ms, check_ms <=
//                        lost_ms < stale_s * 1000, stale_s at most a day (acquire and hold
//                        refuse others)
//   Stamp, Clock         the holder's time (LockState::with_clock: another clock, for tests)
//
// Taking it by lock objects: list them -- one of another holder that is fresh (written no more
// than its lease ago by the server's clock) means InUse; write our own (a random name); list
// again -- ours must be there (the store reads its own writes), and another fresh one means two
// holders started at once: ours is removed again and this one is InUse too.  Of two that run
// at once at least one sees the other, as long as a listing shows every write that returned
// before it (S3 since December 2020, every file system behind WebDAV or SFTP): the later of the
// two second listings shows both locks.  Both may give up; nobody holds the repository twice.
//
// Holding it: a thread renews it every refresh_ms (a lock object is written again), so it
// stays fresh also while a long upload runs.  A lock object older than its lease is one of a
// holder that is gone (a crash, a machine switched off): it is passed over, not removed first,
// so no two newcomers race to remove it (the one that took the repository removes it
// afterwards).  The times are the server's (its Date and the time it gives each object), never
// the local clock against the server's: a machine whose clock is wrong neither takes a fresh
// lock nor keeps out a stale one.  The lease is the longer of the newcomer's stale_s and the
// holder's, which its object's name carries (8 hex digits before the random part; a name
// without them counts as LockTimes::default's 30 minutes): a newcomer with shorter times does
// not take a lock its holder still keeps by its own.  The server's times are whole seconds, each
// cut down, so an age of N seconds may be N - 1 and a bit: an object is stale once its age is
// more than the lease, never at it.  A server's own lock (WebDAV) has its timeout instead.
//
// Losing it: the holder finds its lock gone when it renews it (a lock object removed by hand or
// by a holder that found it stale, our lock object stale itself by the server's clock --
// somebody may have found it so and taken over; a newcomer's object beside it is no sign of
// that, one that gives up writes its own before it sees ours --, a WebDAV lock the server let
// go), or no renewal succeeded for lost_ms (the process slept, the network was gone) -- lost_ms
// is shorter than stale_s and than a server lock's timeout, so it gives up before anyone else
// may take over.  A renewal looks at the time again between its steps (lock objects: after the
// listing) and after them: one that ends after lost_ms counts for nothing (somebody may have
// taken the stale lock while it was on its way) and the lock is lost.  From then on every write
// of the store is InUse.  A write that comes after check_ms without a renewal renews first
// itself (a process that was suspended finds out before it writes, not at the thread's next
// turn).  The time since the last renewal is the largest of three clocks' (Stamp): the
// monotonic clock (stands still while the machine sleeps on Linux and Android), the clock since
// boot (plat::boot_time_us: counts the sleep and is never set back -- but on an Android kernel
// without CLOCK_BOOTTIME it is the monotonic clock, and in the browser the page's) and the wall
// clock (goes on, but may be set back: where the clock since boot does not count the sleep, a
// sleep with the wall clock set back meanwhile goes uncounted); a clock that runs ahead only
// makes the holder renew sooner or give up.
// A lock whose taking itself took lost_ms (a slow LOCK or listing) is given up, not handed out.
// A renewal that comes back after its lock was given up (and another taken by the same state)
// changes nothing of the new one: each lock taken has its own generation, and a guard that is
// dropped waits for a renewal on its way.  A write never starts while a renewal is on its way
// (the server may grant less, or have let the lock go: the write waits for its answer), nor
// after a renewal that failed (whether the lock still holds is not known) before one succeeds.
// A write takes its ticket in the same step as its check (LockState::begin), and its tries again
// go only under that lock (still, guard): a lock given up meanwhile, or another taken -- also for
// a write that began without one -- stops them, and an earlier lock's ticket never renews a later
// lock.  A lock is handed to the state only once its thread runs.  The times are the server's:
// a server whose clock jumps ahead by more than the lease lets a newcomer take a lock its holder
// still keeps (the holder finds out at its next renewal) -- no store here has a clock or a lock
// of its own the protocol could go by instead.  What remains: a
// write already on its way when the lock is lost -- a process frozen between that check and its
// write for longer than stale_s - check_ms, a request that takes that long, a store that keeps a
// write back that long, or a client with a connection pool that sends a PUT or DELETE once more
// by itself when a kept connection turns out closed (netio; give such stores a client without a
// pool).  None of these stores can refuse the writes of a holder that lost its lock (no fencing
// token on S3, WebDAV or SFTP): the lock keeps holders that follow the protocol apart, it does
// not stop one that froze.  Lock objects are JSON: host, pid, created (the local clock, for
// people), stale_s, exclusive (true; room for shared locks of several writers later).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use formats::json::{self, Value};
use plat::sync::{Condvar, Mutex};

use crate::store::StoreLock;
use crate::{CasError, CasResult};

/// What the lock objects need of a store: the lock objects of the repository by name (a name
/// is lower-case hex, the store adds its folder and suffix), the time each was last written and
/// the server's clock -- both in seconds since 1970 by the server's clock.
pub trait LockRoom: Send + Sync {
    /// the lock objects (name, when written) and the server's clock now
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)>;
    /// write (or rewrite) a lock object
    fn write(&self, name: &str, body: &[u8]) -> CasResult<()>;
    /// write, tried again after a transient failure only while `go` says so (a renewal: not
    /// after lost_ms, when the lock may have been taken); a store whose writes are not tried
    /// again keeps the default
    fn write_if(&self, name: &str, body: &[u8], go: &dyn Fn() -> bool) -> CasResult<()> {
        let _ = go;
        self.write(name, body)
    }
    /// remove a lock object; one that is not there is fine
    fn remove(&self, name: &str) -> CasResult<()>;
}

/// How a lock that is held is kept: renewed while it is held, given up at the end.
pub trait LockKeeper: Send + Sync {
    /// Renew the lock `token` -> Ok(true) it is still ours, Ok(false) it is gone (or another's);
    /// an error: the server could not be asked (the lock stays held until lost_ms).  A keeper
    /// of several steps asks `in_time` between them and gives Ok(false) when it says no (the
    /// renewal came too late to count); the state asks it again after renew.
    fn renew(&self, token: &str, in_time: &dyn Fn() -> bool) -> CasResult<bool>;
    /// give it up (as far as the server can be reached)
    fn release(&self, token: &str);
}

/// the longest lease a lock object's name may say (a day): one that says more counts as a day
pub const MAX_STALE_S: i64 = 86_400;

/// how long a lock lives
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockTimes {
    /// a lock object written longer ago than this (by the server's clock, and by the holder's
    /// own stale_s if that is longer) is a holder that is gone; a server's own lock (WebDAV) is
    /// asked for this long; at most MAX_STALE_S
    pub stale_s: i64,
    /// the holder renews its lock this often
    pub refresh_ms: u32,
    /// a write of the store after this long without a renewal renews first
    pub check_ms: u32,
    /// no renewal for this long (shorter than stale_s): the lock is lost
    pub lost_ms: u32,
}

impl LockTimes {
    /// Whether the lock is safe with these times: refreshed (refresh_ms > 0) before it is lost,
    /// a write checks before it could be lost (check_ms <= lost_ms), the holder gives up before
    /// anyone may take it for stale (lost_ms < stale_s * 1000), and its name can carry stale_s
    /// (at most MAX_STALE_S).
    pub fn valid(&self) -> bool {
        self.refresh_ms > 0 && self.refresh_ms < self.lost_ms && self.check_ms <= self.lost_ms && i64::from(self.lost_ms) < self.stale_s.saturating_mul(1000) && self.stale_s <= MAX_STALE_S
    }
}

impl Default for LockTimes {
    fn default() -> Self {
        LockTimes { stale_s: 30 * 60, refresh_ms: 5 * 60_000, check_ms: 10 * 60_000, lost_ms: 25 * 60_000 }
    }
}

/// A moment on three clocks: the monotonic one (never goes back, but stands still while the
/// machine sleeps on Linux and Android), the one since boot (counts the sleep, never goes back
/// -- except on an Android kernel without CLOCK_BOOTTIME, where it is the monotonic one, and in
/// the browser, where it is the page's clock) and the wall clock (goes on while it sleeps, but
/// may be set back or forward).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    /// plat::time_us
    pub mono_us: u64,
    /// plat::boot_time_us
    pub boot_us: u64,
    /// plat::unix_time_ns
    pub wall_ns: i64,
}

impl Stamp {
    /// this moment on all three clocks
    pub fn now() -> Stamp {
        Stamp { mono_us: plat::time_us(), boot_us: plat::boot_time_us(), wall_ns: plat::unix_time_ns() }
    }

    /// Microseconds from `earlier` to this one: the largest of the three clocks' differences (a
    /// sleep of the machine counts, also with the wall clock set back meanwhile -- where the
    /// clock since boot counts the sleep: on an Android kernel without CLOCK_BOOTTIME and in the
    /// browser a sleep with the wall clock set back meanwhile goes uncounted).
    pub fn since(self, earlier: Stamp) -> u64 {
        let mono = self.mono_us.saturating_sub(earlier.mono_us);
        let boot = self.boot_us.saturating_sub(earlier.boot_us);
        let wall = (self.wall_ns.saturating_sub(earlier.wall_ns).max(0) / 1000) as u64;
        mono.max(boot).max(wall)
    }
}

/// where a LockState reads the time (Stamp::now)
pub type Clock = fn() -> Stamp;

/// The lock a write began under (LockState::begin): its generation, and whether one was held.
/// A write without a lock gets one too -- a lock taken meanwhile changes the generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub generation: u64,
    pub held: bool,
}

struct St {
    /// the token (a lock object's name, a server's lock token) while it is held
    held: Option<String>,
    keeper: Option<Arc<dyn LockKeeper>>,
    lost: bool,
    /// when the last renewal that succeeded began
    last_ok: Stamp,
    stop: bool,
    times: LockTimes,
    /// which lock taken this is (a renewal of an earlier one changes nothing of it)
    generation: u64,
    /// the last renewal failed (the server could not be asked, or its answer was lost): whether
    /// the lock still holds is not known, so no write starts before one succeeds
    unsure: bool,
}

/// The state of a store's lock, shared by the store and the guard acquire / hold hand out: a
/// store calls check before each of its writes.
pub struct LockState {
    st: Mutex<St>,
    cv: Condvar,
    /// one renewal at a time (the thread's and a write's)
    renewing: Mutex<()>,
    clock: Clock,
}

impl Default for LockState {
    fn default() -> Self {
        LockState { st: Mutex::new(St { held: None, keeper: None, lost: false, last_ok: Stamp::default(), stop: false, times: LockTimes::default(), generation: 0, unsure: false }), cv: Condvar::new(), renewing: Mutex::new(()), clock: Stamp::now }
    }
}

impl LockState {
    pub fn new() -> Arc<LockState> {
        Arc::new(LockState::default())
    }

    /// a state that reads the time from `clock` (tests: a machine that sleeps, a slow server)
    pub fn with_clock(clock: Clock) -> Arc<LockState> {
        Arc::new(LockState { clock, ..LockState::default() })
    }

    /// the time on this state's clock (what hold's `started` is measured on)
    pub fn now(&self) -> Stamp {
        (self.clock)()
    }

    /// whether the lock is held and not lost
    pub fn held(&self) -> bool {
        let st = self.st.lock();
        st.held.is_some() && !st.lost
    }

    /// whether the lock was lost (InUse for every write from then on)
    pub fn lost(&self) -> bool {
        self.st.lock().lost
    }

    /// Begin a write: the check (as check) and the lock it starts under, taken in one step (a
    /// lock given up and another taken between the two would else hand the write the other's
    /// ticket).  `still(ticket)` before every try again of that write.
    pub fn begin(&self) -> CasResult<Ticket> {
        let _one = self.renewing.lock();
        self.check_locked(None)
    }

    /// Whether the lock a write began under (`ticket`) is still the state's lock: the same
    /// generation, held as it was then -- no network, no renewal.
    pub fn same(&self, ticket: Ticket) -> bool {
        let st = self.st.lock();
        st.generation == ticket.generation && st.held.is_some() == ticket.held && !st.lost
    }

    /// Whether a write that began with `ticket` may try again: under the same lock, still held
    /// and checked (renewed first where due -- never a later lock's renewal for an earlier
    /// ticket); a write without a lock, while still none is held and none was taken meanwhile.
    pub fn still(&self, ticket: Ticket) -> bool {
        let _one = self.renewing.lock();
        self.check_locked(Some(ticket)).is_ok()
    }

    /// `still(ticket)` as a result: InUse when no more
    pub fn guard(&self, ticket: Ticket) -> CasResult<()> {
        if self.still(ticket) { Ok(()) } else { Err(CasError::InUse) }
    }

    /// Before a write of the store: InUse once the lock is lost; after check_ms without a
    /// renewal, or after a renewal that failed, a renewal first (its error is the write's); and
    /// never while a renewal is on its way (the server may grant less than before, or have
    /// let the lock go): the write waits for it.  A store that never took the lock writes freely
    /// (a new repository's place before Repo takes it, tools).
    pub fn check(&self) -> CasResult<()> {
        self.begin().map(|_| ())
    }

    // check, `renewing` held: for `want` only the lock it names (InUse for another), renewed
    // where due; the ticket of the lock checked
    fn check_locked(&self, want: Option<Ticket>) -> CasResult<Ticket> {
        let (last_ok, check_ms, unsure, ticket) = {
            let st = self.st.lock();
            let ticket = Ticket { generation: st.generation, held: st.held.is_some() };
            if want.is_some_and(|w| w != ticket) {
                return Err(CasError::InUse);
            }
            if st.held.is_none() {
                return Ok(ticket);
            }
            if st.lost {
                return Err(CasError::InUse);
            }
            (st.last_ok, st.times.check_ms, st.unsure, ticket)
        };
        if unsure || (self.clock)().since(last_ok) >= check_ms as u64 * 1000 {
            self.renew_now()?;
            if !self.same(ticket) {
                return Err(CasError::InUse);
            }
        }
        Ok(ticket)
    }

    // the lock of generation `generation` lost (a later one of this state stays as it is)
    fn set_lost(&self, generation: u64) -> CasError {
        let (token, keeper) = {
            let mut st = self.st.lock();
            if st.generation != generation || st.held.is_none() {
                return CasError::InUse;
            }
            st.lost = true;
            (st.held.clone(), st.keeper.clone())
        };
        // (ours, if it is still there: nobody should wait for it)
        if let (Some(t), Some(k)) = (token, keeper) {
            k.release(&t);
        }
        CasError::InUse
    }

    /// renew the lock now (InUse when it is lost; an error of the store leaves it held until
    /// lost_ms, but no write starts before a renewal succeeds)
    pub fn refresh(&self) -> CasResult<()> {
        let _one = self.renewing.lock();
        self.renew_now()
    }

    // a renewal, `renewing` held
    fn renew_now(&self) -> CasResult<()> {
        let (token, keeper, last_ok, times, generation) = {
            let st = self.st.lock();
            match (&st.held, &st.keeper) {
                (None, _) | (_, None) => return Ok(()),
                _ if st.lost => return Err(CasError::InUse),
                (Some(t), Some(k)) => (t.clone(), k.clone(), st.last_ok, st.times, st.generation),
            }
        };
        let lost_us = times.lost_ms as u64 * 1000;
        let started = (self.clock)();
        if started.since(last_ok) >= lost_us {
            return Err(self.set_lost(generation));
        }
        // asked by the keeper between its steps and here after them: a renewal that ends after
        // lost_ms counts for nothing (the lock may have gone stale and been taken meanwhile)
        let in_time = || (self.clock)().since(last_ok) < lost_us;
        let renewed = match keeper.renew(&token, &in_time) {
            Ok(r) => r,
            // (failed in time: held until lost_ms, but unsure -- failed after: lost)
            Err(e) if in_time() => {
                let mut st = self.st.lock();
                if st.generation == generation {
                    st.unsure = true;
                }
                return Err(e);
            }
            Err(_) => return Err(self.set_lost(generation)),
        };
        if !renewed || !in_time() {
            return Err(self.set_lost(generation));
        }
        let mut st = self.st.lock();
        if st.generation == generation && st.held.as_deref() == Some(token.as_str()) && !st.lost {
            st.last_ok = started;
            st.unsure = false;
        }
        Ok(())
    }
}

/// what acquire and hold hand out: the repository is held until it is dropped (the thread stops,
/// the lock is given up)
struct Holder {
    state: Arc<LockState>,
    thread: Mutex<Option<plat::Thread>>,
}

impl Drop for Holder {
    fn drop(&mut self) {
        {
            let mut st = self.state.st.lock();
            st.stop = true;
        }
        self.state.cv.notify_all();
        if let Some(t) = self.thread.lock().take() {
            t.join();
        }
        // (a renewal of a write on its way finishes first: it might write the lock object
        // again after it was given up; one that starts later finds nothing held)
        let _one = self.state.renewing.lock();
        let (token, keeper) = {
            let mut st = self.state.st.lock();
            let t = if st.lost { None } else { st.held.clone() };
            st.held = None;
            st.lost = false;
            (t, st.keeper.take())
        };
        if let (Some(t), Some(k)) = (token, keeper) {
            k.release(&t);
        }
    }
}

/// A lock object's name: the holder's stale_s (8 hex digits) before 16 random bytes.
fn lock_name(stale_s: i64) -> String {
    alloc::format!("{:08x}{}", stale_s.clamp(1, MAX_STALE_S), crypto::hex(&plat::random_bytes::<16>()))
}

/// The lease of the lock object `name`: the longer of `own` and the stale_s its name carries (a
/// name without it: LockTimes::default's), that at most MAX_STALE_S.
pub fn lease(name: &str, own: i64) -> i64 {
    let theirs = if name.len() == 40 { name.get(..8).and_then(|h| i64::from_str_radix(h, 16).ok()) } else { None };
    theirs.unwrap_or(LockTimes::default().stale_s).min(MAX_STALE_S).max(own)
}

/// Whether the lock object `name`, written at `t`, is still its holder's at `now` (both whole
/// seconds of the server's clock, each cut down: an age of N may be N - 1 and a bit, so stale
/// only once the age is more than the lease).
fn fresh(name: &str, t: i64, now: i64, times: &LockTimes) -> bool {
    now.saturating_sub(t) <= lease(name, times.stale_s)
}

/// "host H, process P": who holds a lock, for people (the owner of a WebDAV lock)
pub fn owner() -> String {
    alloc::format!("{} (process {})", plat::net::hostname(), plat::process_id())
}

/// the body of a lock object
fn lock_body(stale_s: i64) -> Vec<u8> {
    let v = Value::object([
        ("host", Value::string(plat::net::hostname())),
        ("pid", Value::u64(plat::process_id() as u64)),
        ("created", Value::i64(plat::unix_time_ns().div_euclid(1_000_000_000))),
        ("stale_s", Value::i64(stale_s)),
        ("exclusive", Value::Bool(true)),
    ]);
    json::stringify(&v).map(String::into_bytes).unwrap_or_default()
}

/// lock objects as a LockKeeper: renewed by writing the object again once it is seen listed and
/// fresh
struct Objects {
    room: Arc<dyn LockRoom>,
    body: Vec<u8>,
    stale_s: i64,
}

impl LockKeeper for Objects {
    fn renew(&self, token: &str, in_time: &dyn Fn() -> bool) -> CasResult<bool> {
        let (locks, now) = self.room.locks()?;
        // (a listing that ended too late: ours may have gone stale and been taken meanwhile;
        // written again it might keep out the one that took over)
        if !in_time() || !locks.iter().any(|(n, _)| n == token) {
            return Ok(false);
        }
        // ours stale by the server's clock (by the rule a newcomer goes by): somebody may have
        // found it so and taken the repository (another's fresh object beside it is no sign: a
        // newcomer that gives up writes its own before it sees ours)
        if locks.iter().any(|(n, t)| n == token && !fresh(n, *t, now, &LockTimes { stale_s: self.stale_s, ..LockTimes::default() })) {
            return Ok(false);
        }
        // (tried again only in time: one after lost_ms might keep out the one that took over)
        self.room.write_if(token, &self.body, in_time)?;
        Ok(true)
    }

    fn release(&self, token: &str) {
        let _ = self.room.remove(token);
    }
}

fn unsafe_times(times: &LockTimes) -> CasError {
    CasError::Io(alloc::format!("lock times that are not safe: {:?} (0 < refresh_ms < lost_ms, check_ms <= lost_ms < stale_s * 1000, stale_s <= {})", times, MAX_STALE_S))
}

/// Take the repository's lock in `room` by lock objects (the module header has the protocol):
/// InUse while another holder is fresh or took it at the same moment.  `state` is the store's,
/// which checks it before each write; a second acquire while it is held is InUse.
pub fn acquire(state: &Arc<LockState>, room: Arc<dyn LockRoom>, times: LockTimes) -> CasResult<StoreLock> {
    if !times.valid() {
        return Err(unsafe_times(&times));
    }
    if state.st.lock().held.is_some() {
        return Err(CasError::InUse);
    }
    let (locks, now) = room.locks()?;
    if locks.iter().any(|(n, t)| fresh(n, *t, now, &times)) {
        return Err(CasError::InUse);
    }
    let name = lock_name(times.stale_s);
    let body = lock_body(times.stale_s);
    let started = (state.clock)();
    // (a write that failed may still have reached the server -- an answer lost, then a try
    // that failed: no object of nobody's may keep the repository locked for stale_s)
    if let Err(e) = room.write(&name, &body) {
        let _ = room.remove(&name);
        return Err(e);
    }
    let (locks, now) = match room.locks() {
        Ok(l) => l,
        Err(e) => {
            let _ = room.remove(&name);
            return Err(e);
        }
    };
    if !locks.iter().any(|(n, _)| *n == name) {
        let _ = room.remove(&name);
        return Err(CasError::Io(String::from("the lock object is not listed after it was written (the store does not show its own writes)")));
    }
    if locks.iter().any(|(n, t)| *n != name && fresh(n, *t, now, &times)) {
        let _ = room.remove(&name);
        return Err(CasError::InUse);
    }
    // the stale ones of holders that are gone: no longer needed by anybody
    for (n, _) in locks.iter().filter(|(n, t)| *n != name && !fresh(n, *t, now, &times)) {
        let _ = room.remove(n);
    }
    // (held meanwhile by another thread of this store: start gives ours up again)
    let keeper: Arc<dyn LockKeeper> = Arc::new(Objects { room, body, stale_s: times.stale_s });
    start(state, keeper, name, started, times)
}

/// Hold a lock taken another way (a WebDAV LOCK and its token, asked for at `started`,
/// `state.now()`): renewed, checked and lost as lock objects are.  InUse when `state` holds one
/// already (the keeper gives the new one up).
pub fn hold(state: &Arc<LockState>, keeper: Arc<dyn LockKeeper>, token: String, started: Stamp, times: LockTimes) -> CasResult<StoreLock> {
    if !times.valid() {
        keeper.release(&token);
        return Err(unsafe_times(&times));
    }
    start(state, keeper, token, started, times)
}

fn start(state: &Arc<LockState>, keeper: Arc<dyn LockKeeper>, token: String, started: Stamp, times: LockTimes) -> CasResult<StoreLock> {
    // (taking it took lost_ms already: it may be stale on the server -- not handed out)
    if (state.clock)().since(started) >= u64::from(times.lost_ms) * 1000 {
        keeper.release(&token);
        return Err(CasError::Io(String::from("taking the lock took longer than lost_ms (a slow server): given up")));
    }
    // (the state stays locked while the thread starts: nobody renews or writes under a lock
    // that is given up again because its thread did not start; the thread waits for it)
    let mut st = state.st.lock();
    if st.held.is_some() {
        drop(st);
        keeper.release(&token);
        return Err(CasError::InUse);
    }
    let generation = st.generation.wrapping_add(1);
    *st = St { held: Some(token.clone()), keeper: Some(keeper.clone()), lost: false, last_ok: started, stop: false, times, generation, unsure: false };
    let s = state.clone();
    // (a renewal is a whole request: HTTP, TLS, XML -- the stack netio's own such threads get)
    let Some(thread) = plat::thread_spawn(256 * 1024, Box::new(move || refresher(&s))) else {
        // without the thread the lock would go stale while the guard lives: not taken
        st.held = None;
        st.keeper = None;
        st.lost = false;
        drop(st);
        keeper.release(&token);
        return Err(CasError::Io(String::from("cannot start the thread that keeps the lock fresh")));
    };
    drop(st);
    Ok(Box::new(Holder { state: state.clone(), thread: Mutex::new(Some(thread)) }))
}

// the holder's thread: renew every refresh_ms (a quarter of that after a failure) until the
// guard is dropped or the lock is lost.  A wake-up alone makes no renewal due: a Condvar may wake
// for no reason (WaitOnAddress does, on a machine with more threads ready than processors), and
// a renewal nobody needs is requests to the server and, where it fails, a lock that is unsure
fn refresher(state: &LockState) {
    let mut wait = state.st.lock().times.refresh_ms;
    loop {
        // (the next renewal refresh_ms after the last one that began, not after it ended)
        {
            let st = state.st.lock();
            let since_ms = (state.clock)().since(st.last_ok) / 1000;
            if wait == st.times.refresh_ms {
                wait = u32::try_from(u64::from(wait).saturating_sub(since_ms)).unwrap_or(0).max(1);
            }
        }
        {
            let mut st = state.st.lock();
            let began = plat::time_us();
            let mut left = wait;
            while !st.stop && !st.lost && left > 0 {
                let (g, timed_out) = state.cv.wait_timeout(st, Some(left));
                st = g;
                let waited_ms = plat::time_us().saturating_sub(began) / 1000;
                left = if timed_out { 0 } else { u32::try_from(u64::from(wait).saturating_sub(waited_ms)).unwrap_or(0) };
            }
            if st.stop || st.lost {
                return;
            }
        }
        let every = state.st.lock().times.refresh_ms;
        wait = match state.refresh() {
            Ok(()) => every,
            Err(CasError::InUse) => return,
            Err(_) => (every / 4).max(1),
        };
    }
}

/// a lock object's name as the lock writes them (lower-case hex: 8 digits of the holder's stale_s,
/// 32 random ones)
pub fn lock_name_ok(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
