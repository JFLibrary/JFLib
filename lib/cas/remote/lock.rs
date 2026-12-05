// lock -- the lock of a repository in a store that keeps objects by name (S3, WebDAV, SFTP):
// lock objects, written and listed, safe on S3's consistency model
//
//   LockRoom             what the lock needs of a store: list the lock objects with the time
//                        each was written and the server's clock, write one, remove one
//   LockState            shared by a store and its guard: held, lost, the last refresh;
//                        state.check(room) before every write of the store
//   acquire(state, room, times) -> StoreLock   InUse while another holder is fresh
//   LockTimes            stale_s (30 min), refresh_ms (5 min), check_ms (10 min),
//                        lost_ms (25 min); valid(): 0 < refresh_ms < lost_ms, check_ms <=
//                        lost_ms < stale_s (acquire refuses others)
//   Stamp, Clock         the holder's time (LockState::with_clock: another clock, for tests)
//
// Taking it: list the lock objects -- one of another holder that is fresh (written less than
// stale_s ago by the server's clock) means InUse; write our own (a random name); list again --
// ours must be there (the store reads its own writes), and another fresh one means two
// holders started at once: ours is removed again and this one is InUse too.  Of two that run
// at once at least one sees the other, as long as a listing shows every write that returned
// before it (S3 since December 2020, every file system behind WebDAV or SFTP): the later of the
// two second listings shows both locks.  Both may give up; nobody holds the repository twice.
//
// Holding it: a thread writes the lock object again every refresh_ms, so it stays fresh also
// while a long upload runs.  A lock object older than stale_s is one of a holder that is gone
// (a crash, a machine switched off): it is passed over, not removed first, so no two
// newcomers race to remove it (the one that took the repository removes it afterwards).  The
// times are the server's (its Date and the time it gives each object), never the local clock
// against the server's: a machine whose clock is wrong neither takes a fresh lock nor keeps
// out a stale one.
//
// Losing it: the holder finds its lock object gone when it refreshes (removed by hand, or by a
// holder that found it stale) or stale itself by the server's clock (somebody may have found it
// so and taken over; a newcomer's object beside it is no sign of that -- one that gives up
// writes its own before it sees ours), or no refresh succeeded
// for lost_ms (the process slept, the network was gone) -- lost_ms is shorter than stale_s, so
// it gives up before anyone else may take over.  A refresh looks at the time again after its
// listing and after its write: one that ends after lost_ms counts for nothing (somebody may have
// taken the stale lock while the listing or the write was on its way) and the lock is lost.
// From then on every write of the store is InUse.  A write that comes after check_ms without a
// refresh refreshes first itself (a process that was suspended finds out before it writes, not
// at the thread's next turn).  The time since the last refresh is the larger of the monotonic
// clock's and the wall clock's (Stamp): the monotonic clock stands still while the machine
// sleeps (Linux, Apple), the wall clock goes on but may be set back; a wall clock set forward
// only makes the holder refresh sooner or give up.  What remains: a process frozen between that
// check and its write for longer than stale_s - check_ms, or a store that keeps a write back
// that long.  Lock objects are JSON: host, pid, created (the local clock, for people),
// exclusive (true; room for shared locks of several writers later).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use formats::json::{self, Value};
use plat::sync::{Condvar, Mutex};

use crate::store::StoreLock;
use crate::{CasError, CasResult};

/// What the lock needs of a store: the lock objects of the repository by name (a name is
/// lower-case hex, the store adds its folder and suffix), the time each was last written and
/// the server's clock -- both in seconds since 1970 by the server's clock.
pub trait LockRoom: Send + Sync {
    /// the lock objects (name, when written) and the server's clock now
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)>;
    /// write (or rewrite) a lock object
    fn write(&self, name: &str, body: &[u8]) -> CasResult<()>;
    /// remove a lock object; one that is not there is fine
    fn remove(&self, name: &str) -> CasResult<()>;
}

/// how long a lock lives
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockTimes {
    /// a lock object written this long ago (by the server's clock) is a holder that is gone
    pub stale_s: i64,
    /// the holder writes its lock object again this often
    pub refresh_ms: u32,
    /// a write of the store after this long without a refresh refreshes first
    pub check_ms: u32,
    /// no refresh for this long (shorter than stale_s): the lock is lost
    pub lost_ms: u32,
}

impl LockTimes {
    /// Whether the lock is safe with these times: refreshed (refresh_ms > 0) before it is lost,
    /// a write checks before it could be lost (check_ms <= lost_ms), and the holder gives up
    /// before anyone may take it for stale (lost_ms < stale_s).
    pub fn valid(&self) -> bool {
        self.refresh_ms > 0 && self.refresh_ms < self.lost_ms && self.check_ms <= self.lost_ms && i64::from(self.lost_ms) < self.stale_s.saturating_mul(1000)
    }
}

impl Default for LockTimes {
    fn default() -> Self {
        LockTimes { stale_s: 30 * 60, refresh_ms: 5 * 60_000, check_ms: 10 * 60_000, lost_ms: 25 * 60_000 }
    }
}

/// A moment on two clocks: the monotonic one (never goes back, but stands still while the
/// machine sleeps on Linux and Apple) and the wall clock (goes on while it sleeps, but may be
/// set back or forward).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    /// plat::time_us
    pub mono_us: u64,
    /// plat::unix_time_ns
    pub wall_ns: i64,
}

impl Stamp {
    /// this moment on both clocks
    pub fn now() -> Stamp {
        Stamp { mono_us: plat::time_us(), wall_ns: plat::unix_time_ns() }
    }

    /// Microseconds from `earlier` to this one: the larger of the two clocks' differences (a
    /// sleep of the machine counts, a wall clock set back takes nothing away).
    pub fn since(self, earlier: Stamp) -> u64 {
        let mono = self.mono_us.saturating_sub(earlier.mono_us);
        let wall = (self.wall_ns.saturating_sub(earlier.wall_ns).max(0) / 1000) as u64;
        mono.max(wall)
    }
}

/// where a LockState reads the time (Stamp::now)
pub type Clock = fn() -> Stamp;

struct St {
    /// the name of our lock object while it is held
    held: Option<String>,
    lost: bool,
    /// when the last write of it that succeeded began
    last_ok: Stamp,
    stop: bool,
    times: LockTimes,
    body: Vec<u8>,
}

/// The state of a store's lock, shared by the store and the guard acquire hands out: a store
/// calls check before each of its writes.
pub struct LockState {
    st: Mutex<St>,
    cv: Condvar,
    /// one refresh at a time (the thread's and a write's)
    refreshing: Mutex<()>,
    clock: Clock,
}

impl Default for LockState {
    fn default() -> Self {
        LockState { st: Mutex::new(St { held: None, lost: false, last_ok: Stamp::default(), stop: false, times: LockTimes::default(), body: Vec::new() }), cv: Condvar::new(), refreshing: Mutex::new(()), clock: Stamp::now }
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

    /// whether the lock is held and not lost
    pub fn held(&self) -> bool {
        let st = self.st.lock();
        st.held.is_some() && !st.lost
    }

    /// whether the lock was lost (InUse for every write from then on)
    pub fn lost(&self) -> bool {
        self.st.lock().lost
    }

    /// Before a write of the store: InUse once the lock is lost; after check_ms without a
    /// refresh, a refresh first.  A store that never took the lock writes freely (a new
    /// repository's place before Repo takes it, tools).
    pub fn check(&self, room: &dyn LockRoom) -> CasResult<()> {
        let (last_ok, check_ms) = {
            let st = self.st.lock();
            if st.held.is_none() {
                return Ok(());
            }
            if st.lost {
                return Err(CasError::InUse);
            }
            (st.last_ok, st.times.check_ms)
        };
        if (self.clock)().since(last_ok) >= check_ms as u64 * 1000 {
            self.refresh(room)?;
        }
        Ok(())
    }

    fn set_lost(&self, room: &dyn LockRoom) -> CasError {
        let name = {
            let mut st = self.st.lock();
            st.lost = true;
            st.held.clone()
        };
        // (ours, if it is still there: nobody should wait for it)
        if let Some(n) = name {
            let _ = room.remove(&n);
        }
        CasError::InUse
    }

    /// write our lock object again (InUse when it is lost; an error of the store leaves it
    /// held until lost_ms)
    pub fn refresh(&self, room: &dyn LockRoom) -> CasResult<()> {
        let _one = self.refreshing.lock();
        let (name, last_ok, times, body) = {
            let st = self.st.lock();
            match &st.held {
                None => return Ok(()),
                Some(_) if st.lost => return Err(CasError::InUse),
                Some(n) => (n.clone(), st.last_ok, st.times, st.body.clone()),
            }
        };
        let lost_us = times.lost_ms as u64 * 1000;
        let started = (self.clock)();
        if started.since(last_ok) >= lost_us {
            return Err(self.set_lost(room));
        }
        let (locks, now) = room.locks()?;
        // (a listing that ended after lost_ms: ours may have gone stale and been taken meanwhile)
        if (self.clock)().since(last_ok) >= lost_us || !locks.iter().any(|(n, _)| *n == name) {
            return Err(self.set_lost(room));
        }
        // ours stale by the server's clock: somebody may have found it so and taken the
        // repository (another's fresh object beside it is no sign: a newcomer that gives up
        // writes its own before it sees ours)
        if locks.iter().any(|(n, t)| *n == name && !fresh(*t, now, &times)) {
            return Err(self.set_lost(room));
        }
        room.write(&name, &body)?;
        // (a write that landed after lost_ms may have come after somebody took the stale lock)
        if (self.clock)().since(last_ok) >= lost_us {
            return Err(self.set_lost(room));
        }
        let mut st = self.st.lock();
        if st.held.as_deref() == Some(name.as_str()) && !st.lost {
            st.last_ok = started;
        }
        Ok(())
    }
}

/// what acquire hands out: the repository is held until it is dropped (the thread stops, the
/// lock object is removed)
struct Holder {
    state: Arc<LockState>,
    room: Arc<dyn LockRoom>,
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
        let name = {
            let mut st = self.state.st.lock();
            let n = if st.lost { None } else { st.held.clone() };
            st.held = None;
            st.lost = false;
            n
        };
        if let Some(n) = name {
            let _ = self.room.remove(&n);
        }
    }
}

fn fresh(t: i64, now: i64, times: &LockTimes) -> bool {
    now.saturating_sub(t) < times.stale_s
}

/// the body of a lock object
fn lock_body() -> Vec<u8> {
    let v = Value::object([
        ("host", Value::string(plat::net::hostname())),
        ("pid", Value::u64(plat::process_id() as u64)),
        ("created", Value::i64(plat::unix_time_ns().div_euclid(1_000_000_000))),
        ("exclusive", Value::Bool(true)),
    ]);
    json::stringify(&v).map(String::into_bytes).unwrap_or_default()
}

/// Take the repository's lock in `room` (the module header has the protocol): InUse while
/// another holder is fresh or took it at the same moment.  `state` is the store's, which
/// checks it before each write; a second acquire while it is held is InUse.
pub fn acquire(state: &Arc<LockState>, room: Arc<dyn LockRoom>, times: LockTimes) -> CasResult<StoreLock> {
    if !times.valid() {
        return Err(CasError::Io(alloc::format!("lock times that are not safe: {:?} (0 < refresh_ms < lost_ms, check_ms <= lost_ms < stale_s)", times)));
    }
    if state.st.lock().held.is_some() {
        return Err(CasError::InUse);
    }
    let (locks, now) = room.locks()?;
    if locks.iter().any(|(_, t)| fresh(*t, now, &times)) {
        return Err(CasError::InUse);
    }
    let name = crypto::hex(&plat::random_bytes::<16>());
    let body = lock_body();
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
    if locks.iter().any(|(n, t)| *n != name && fresh(*t, now, &times)) {
        let _ = room.remove(&name);
        return Err(CasError::InUse);
    }
    // the stale ones of holders that are gone: no longer needed by anybody
    for (n, _) in locks.iter().filter(|(n, t)| *n != name && !fresh(*t, now, &times)) {
        let _ = room.remove(n);
    }
    {
        let mut st = state.st.lock();
        if st.held.is_some() {
            drop(st);
            let _ = room.remove(&name);
            return Err(CasError::InUse);
        }
        *st = St { held: Some(name.clone()), lost: false, last_ok: started, stop: false, times, body };
    }
    let (s, r) = (state.clone(), room.clone());
    // (a refresh is a whole request: HTTP, TLS, XML -- the stack netio's own such threads get)
    let Some(thread) = plat::thread_spawn(256 * 1024, Box::new(move || refresher(&s, &*r))) else {
        // without the thread the lock would go stale while the guard lives: not taken
        {
            let mut st = state.st.lock();
            st.held = None;
            st.lost = false;
        }
        let _ = room.remove(&name);
        return Err(CasError::Io(String::from("cannot start the thread that keeps the lock fresh")));
    };
    Ok(Box::new(Holder { state: state.clone(), room, thread: Mutex::new(Some(thread)) }))
}

// the holder's thread: refresh every refresh_ms (a quarter of that after a failure) until the
// guard is dropped or the lock is lost
fn refresher(state: &LockState, room: &dyn LockRoom) {
    let mut wait = state.st.lock().times.refresh_ms;
    loop {
        {
            let mut st = state.st.lock();
            if !st.stop {
                st = state.cv.wait_timeout(st, Some(wait)).0;
            }
            if st.stop || st.lost {
                return;
            }
        }
        let every = state.st.lock().times.refresh_ms;
        wait = match state.refresh(room) {
            Ok(()) => every,
            Err(CasError::InUse) => return,
            Err(_) => (every / 4).max(1),
        };
    }
}

/// a lock object's name as the lock writes them (lower-case hex)
pub fn lock_name_ok(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
