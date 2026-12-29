// casremt -- cas::remote: a repository's whole life (cast::store) in an S3Store against s3srv,
// the layout of a folder (a folder repository copied object by object opens from the bucket),
// and the lock of a remote store: lock objects under locks/, a second holder kept out, a stale
// lock passed over and removed, the server's clock (not the local one) saying what is stale,
// two that take it at once never both get it, a lock removed behind the holder's back is lost
// (by the thread and by a write that checks first), a server down for longer than lost_ms
// loses it too and it stays lost, a listing without the server's time takes no lock.  The lock
// on a clock of the test (lock objects in memory): a machine that slept counts the sleep, a
// refresh whose listing or write ends after lost_ms and our own lock object stale by the
// server's clock lose it (a newcomer's object beside ours does not), a lock write that failed
// leaves no object, unsafe times are refused, the refresher has room for a deep refresh
// (coretest --lock-deep-stack), a refresher thread that cannot start takes no lock (coretest
// --lock-nothread under prlimit), and one that wakes for no reason does not renew.  Then faults under a repository: a listing that breaks while gc lists stops gc with
// nothing removed, a dropped PUT and a body cut short in the middle of a backup are tried again.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};

use cas::remote::lock::{self as rlock, LockRoom, LockState, LockTimes, Stamp};
use cas::remote::S3Store;
use cas::store::{Kind, Store};
use cas::{CasError, CasResult, Repo, Unlock};
use plat::sync::Mutex;
use crypto::ed25519::Keypair;
use netfs::Retry;

use crate::cast::{content, dir_of, file, opts, put, rm, snap, store, tmp, Rng};
use crate::netfst::bucket;
use crate::s3srv::{Fault, S3Srv, SECRET};
use crate::T;

fn quick() -> Retry {
    Retry { attempts: 4, first_ms: 10, max_ms: 40 }
}

fn s3(srv: &S3Srv, prefix: &str) -> S3Store {
    S3Store::new(bucket(srv, SECRET, quick()), prefix)
}

/// times for the lock checks: a thread that refreshes every 100 ms, lost after 800 ms without
pub fn short() -> LockTimes {
    LockTimes { stale_s: 1800, refresh_ms: 100, check_ms: 600, lost_ms: 800 }
}

pub fn run(t: &mut T) {
    let Some(srv) = S3Srv::start() else {
        t.check("s3: the test server starts", false);
        return;
    };
    store(t, "s3", &|| Box::new(s3(&srv, "repos/one")));
    layout(t, &srv);
    locks(t, &srv);
    lock_clock(t);
    no_thread(t);
    deep_stack_check(t);
    faults(t, &srv);
    drop(srv);
    // the WebDAV and SFTP stores
    crate::casdavt::run(t);
    crate::cassftpt::run(t);
}

// the clocks of lock_clock, moved by hand: the holder's monotonic clock, its clock since boot
// and its wall clock, the server's
static MONO_US: AtomicU64 = AtomicU64::new(0);
static BOOT_US: AtomicU64 = AtomicU64::new(0);
static WALL_NS: AtomicI64 = AtomicI64::new(0);
static SERVER_S: AtomicI64 = AtomicI64::new(0);

fn fake_clock() -> Stamp {
    Stamp { mono_us: MONO_US.load(Ordering::SeqCst), boot_us: BOOT_US.load(Ordering::SeqCst), wall_ns: WALL_NS.load(Ordering::SeqCst) }
}

/// time goes by: every clock moves
fn pass_ms(ms: u64) {
    MONO_US.fetch_add(ms * 1000, Ordering::SeqCst);
    BOOT_US.fetch_add(ms * 1000, Ordering::SeqCst);
    WALL_NS.fetch_add(ms as i64 * 1_000_000, Ordering::SeqCst);
    SERVER_S.fetch_add(ms as i64 / 1000, Ordering::SeqCst);
}

/// the holder's machine sleeps: its monotonic clock stands still (Linux, Android), the clock
/// since boot goes on
fn sleep_ms(ms: u64) {
    BOOT_US.fetch_add(ms * 1000, Ordering::SeqCst);
    WALL_NS.fetch_add(ms as i64 * 1_000_000, Ordering::SeqCst);
    SERVER_S.fetch_add(ms as i64 / 1000, Ordering::SeqCst);
}

/// lock objects in memory, timed by SERVER_S; a listing and a write may take time (the write
/// lands at its end)
#[derive(Default)]
struct MemRoom {
    objs: Mutex<BTreeMap<String, i64>>,
    list_ms: AtomicU64,
    write_ms: AtomicU64,
    writes: AtomicU32,
    /// a write that stores the object, then fails (its answer lost, a try after it failed)
    fail_write: AtomicBool,
    /// a listing that fails (the server cannot be reached)
    fail_list: AtomicBool,
    /// write_if: the first try fails for the moment, the next only after go() says so
    flaky_write: AtomicBool,
}

impl MemRoom {
    fn time_of(&self, name: &str) -> Option<i64> {
        self.objs.lock().get(name).copied()
    }

    /// the holder's lock object (40 hex digits: its stale_s, 16 random bytes; the other
    /// holder's of the check has 8)
    fn ours(&self) -> Option<String> {
        self.objs.lock().keys().find(|k| k.len() == 40).cloned()
    }
}

impl LockRoom for MemRoom {
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)> {
        let l: Vec<(String, i64)> = self.objs.lock().iter().map(|(n, t)| (n.clone(), *t)).collect();
        let now = SERVER_S.load(Ordering::SeqCst);
        pass_ms(self.list_ms.load(Ordering::SeqCst));
        if self.fail_list.load(Ordering::SeqCst) {
            return Err(CasError::Io(String::from("the listing failed")));
        }
        Ok((l, now))
    }

    fn write_if(&self, name: &str, body: &[u8], go: &dyn Fn() -> bool) -> CasResult<()> {
        if self.flaky_write.load(Ordering::SeqCst) {
            pass_ms(self.write_ms.load(Ordering::SeqCst));
            if !go() {
                return Err(CasError::Io(String::from("503, and not tried again")));
            }
        }
        self.write(name, body)
    }

    fn write(&self, name: &str, _body: &[u8]) -> CasResult<()> {
        pass_ms(self.write_ms.load(Ordering::SeqCst));
        self.writes.fetch_add(1, Ordering::SeqCst);
        self.objs.lock().insert(String::from(name), SERVER_S.load(Ordering::SeqCst));
        if self.fail_write.load(Ordering::SeqCst) {
            return Err(CasError::Io(String::from("the answer was lost, the next try failed")));
        }
        Ok(())
    }

    fn remove(&self, name: &str) -> CasResult<()> {
        self.objs.lock().remove(name);
        Ok(())
    }
}

/// the default times, but a thread that never comes round during the check (it waits on the
/// real clock, the check moves the fake one)
fn clock_times() -> LockTimes {
    LockTimes { refresh_ms: 24 * 60_000, ..LockTimes::default() }
}

fn lock_clock(t: &mut T) {
    MONO_US.store(5_000_000, Ordering::SeqCst);
    BOOT_US.store(9_000_000, Ordering::SeqCst);
    WALL_NS.store(1_800_000_000_000_000_000, Ordering::SeqCst);
    SERVER_S.store(1_800_000_000, Ordering::SeqCst);
    let take = || {
        let room = Arc::new(MemRoom::default());
        let state = LockState::with_clock(fake_clock);
        let g = rlock::acquire(&state, room.clone(), clock_times());
        (room, state, g)
    };
    // the machine sleeps 40 minutes right after a refresh; somebody may have taken the stale
    // lock meanwhile, so the next write must not go
    let (room, state, g) = take();
    pass_ms(1000);
    sleep_ms(40 * 60_000);
    t.check("lock clock: asleep for 40 minutes (the monotonic clock stood still): the next write is InUse", g.is_ok() && matches!(state.check(), Err(CasError::InUse)));
    t.check("lock clock: ... and its lock object removed", room.ours().is_none());
    drop(g);
    // asleep 40 minutes, and the wall clock set back 40 minutes meanwhile: the clock since boot
    // still counts the sleep
    let (_room, state, g) = take();
    pass_ms(1000);
    sleep_ms(40 * 60_000);
    WALL_NS.fetch_sub(40 * 60 * 1_000_000_000, Ordering::SeqCst);
    t.check("lock clock: asleep 40 minutes with the wall clock set back as long: the next write is InUse", g.is_ok() && matches!(state.check(), Err(CasError::InUse)));
    drop(g);
    // taking the lock itself took longer than lost_ms (a second listing of 26 minutes): not
    // handed out, its lock object given up
    let room = Arc::new(MemRoom::default());
    let state = LockState::with_clock(fake_clock);
    room.list_ms.store(26 * 60_000, Ordering::SeqCst);
    let g = rlock::acquire(&state, room.clone(), clock_times());
    t.check(&format!("lock clock: taking the lock took longer than lost_ms: refused, no object left ({:?})", g.as_ref().err()), matches!(g, Err(CasError::Io(_))) && room.objs.lock().is_empty() && !state.held());
    drop(g);
    let (room, state, g) = take();
    let before = room.ours().and_then(|n| room.time_of(&n));
    sleep_ms(12 * 60_000);
    let ok = state.check().is_ok();
    let after = room.ours().and_then(|n| room.time_of(&n));
    t.check(&format!("lock clock: asleep for 12 minutes: the next write refreshes first ({:?} -> {:?})", before, after), g.is_ok() && ok && before.is_some() && after.is_some_and(|a| a >= before.unwrap_or(0) + 720));
    drop(g);
    // a wall clock set back an hour: the monotonic clock still counts the 11 minutes
    let (room, state, g) = take();
    let before = room.ours().and_then(|n| room.time_of(&n));
    WALL_NS.fetch_sub(3_600_000_000_000, Ordering::SeqCst);
    pass_ms(11 * 60_000);
    let ok = state.check().is_ok();
    let after = room.ours().and_then(|n| room.time_of(&n));
    t.check("lock clock: the wall clock set back an hour: 11 minutes on the monotonic clock still refresh", g.is_ok() && ok && after.is_some_and(|a| a >= before.unwrap_or(0) + 660));
    drop(g);
    // a refresh at 24 minutes whose listing takes 7: it ends after lost_ms, when the lock may
    // have gone stale (30 minutes) and been taken
    let (room, state, g) = take();
    pass_ms(24 * 60_000);
    room.list_ms.store(7 * 60_000, Ordering::SeqCst);
    let writes = room.writes.load(Ordering::SeqCst);
    t.check("lock clock: a refresh whose listing ends after lost_ms: lost", g.is_ok() && matches!(state.refresh(), Err(CasError::InUse)) && state.lost());
    t.check("lock clock: ... without writing its lock object again (it might keep out the one that took over)", room.writes.load(Ordering::SeqCst) == writes && room.ours().is_none());
    drop(g);
    let (room, state, g) = take();
    pass_ms(24 * 60_000);
    room.write_ms.store(2 * 60_000, Ordering::SeqCst);
    t.check("lock clock: a refresh whose write lands after lost_ms: lost", g.is_ok() && matches!(state.refresh(), Err(CasError::InUse)) && state.lost());
    drop(g);
    let (_room, state, g) = take();
    pass_ms(24 * 60_000);
    t.check("lock clock: a refresh at 24 minutes that gets through in time: held", g.is_ok() && state.refresh().is_ok() && state.held());
    pass_ms(20 * 60_000);
    t.check("lock clock: ... and the time counts from that refresh", state.check().is_ok() && state.held());
    drop(g);
    // a newcomer's lock object beside ours (it listed before ours was there, wrote its own,
    // will see ours and give up): no sign of a takeover, the holder keeps the lock
    let (room, state, g) = take();
    room.objs.lock().insert(String::from("00aa11bb"), SERVER_S.load(Ordering::SeqCst));
    pass_ms(6 * 60_000);
    t.check("lock clock: a newcomer's lock object beside ours (one that gives up): still held", g.is_ok() && state.refresh().is_ok() && state.held() && room.ours().is_some());
    drop(g);
    // ours stale by the server's clock (its clock jumped ahead): somebody may have taken it
    let (room, state, g) = take();
    SERVER_S.fetch_add(31 * 60, Ordering::SeqCst);
    pass_ms(6 * 60_000);
    t.check("lock clock: our own lock object stale by the server's clock: lost", g.is_ok() && matches!(state.refresh(), Err(CasError::InUse)) && state.lost() && room.ours().is_none());
    drop(g);
    // a lock write that reached the server but failed: no object of nobody's is left
    let room = Arc::new(MemRoom::default());
    room.fail_write.store(true, Ordering::SeqCst);
    let g = rlock::acquire(&LockState::with_clock(fake_clock), room.clone(), clock_times());
    t.check(&format!("lock clock: a lock write that reached the server, then failed: not taken, no object left ({} left)", room.objs.lock().len()), g.is_err() && room.objs.lock().is_empty());
    drop(g);
    // times that are not safe are refused before anything is written
    let unsafe_times = [
        ("lost_ms not before stale_s", LockTimes { stale_s: 60, refresh_ms: 1000, check_ms: 1000, lost_ms: 60_000 }),
        ("check_ms after lost_ms", LockTimes { stale_s: 1800, refresh_ms: 100, check_ms: 60_000, lost_ms: 800 }),
        ("refresh_ms 0", LockTimes { stale_s: 1800, refresh_ms: 0, check_ms: 600, lost_ms: 800 }),
        ("refresh_ms not before lost_ms", LockTimes { stale_s: 1800, refresh_ms: 900, check_ms: 600, lost_ms: 800 }),
    ];
    // a lock object's name carries its holder's stale_s; a newcomer with shorter times waits for
    // the longer of both (else it would take a lock its holder still keeps)
    let room = Arc::new(MemRoom::default());
    let a = rlock::acquire(&LockState::with_clock(fake_clock), room.clone(), clock_times());
    let name = room.ours().unwrap_or_default();
    let quick = LockTimes { stale_s: 2, refresh_ms: 250, check_ms: 500, lost_ms: 1500 };
    SERVER_S.fetch_add(3, Ordering::SeqCst);
    let b = rlock::acquire(&LockState::with_clock(fake_clock), room.clone(), quick);
    t.check(&format!("lock lease: the holder's 30 minutes in its name ({}), a newcomer with 2 s kept out after 3 s", name), a.is_ok() && name.starts_with("00000708") && matches!(b, Err(CasError::InUse)));
    SERVER_S.fetch_add(1797, Ordering::SeqCst);
    let b = rlock::acquire(&LockState::with_clock(fake_clock), room.clone(), quick);
    t.check("lock lease: ... still at the holder's 30 minutes", matches!(b, Err(CasError::InUse)));
    SERVER_S.fetch_add(1, Ordering::SeqCst);
    let b = rlock::acquire(&LockState::with_clock(fake_clock), room.clone(), quick);
    t.check("lock lease: ... and taken after them", b.is_ok());
    drop(b);
    drop(a);
    t.check("lock lease: a name without it counts 30 minutes, a longer own stale_s counts", rlock::lease("00aa11bb", 2) == 1800 && rlock::lease(&name, 3600) == 3600 && rlock::lease("ffffffff00000000000000000000000000000000", 2) == rlock::MAX_STALE_S);
    // whole seconds, each cut down: an object written at 100.9 is "100", at 101.0 it may be
    // "101" -- an age of stale_s is not yet stale, only more than it
    let room = Arc::new(MemRoom::default());
    let other = format!("{:08x}{}", 60, "ab".repeat(16));
    room.objs.lock().insert(other.clone(), SERVER_S.load(Ordering::SeqCst));
    let sixty = LockTimes { stale_s: 60, refresh_ms: 1000, check_ms: 1000, lost_ms: 50_000 };
    SERVER_S.fetch_add(60, Ordering::SeqCst);
    let at = rlock::acquire(&LockState::with_clock(fake_clock), room.clone(), sixty);
    t.check("lock seconds: an age of exactly stale_s (60 s) still keeps out", matches!(at, Err(CasError::InUse)));
    SERVER_S.fetch_add(1, Ordering::SeqCst);
    let at = rlock::acquire(&LockState::with_clock(fake_clock), room.clone(), sixty);
    t.check("lock seconds: ... 61 s is stale", at.is_ok() && room.time_of(&other).is_none());
    drop(at);
    // a renewal that fails in time leaves the lock held but unsure: no write goes before a
    // renewal succeeds (the server may have let it go, or granted it for less)
    let (room, state, g) = take();
    pass_ms(60_000);
    room.fail_list.store(true, Ordering::SeqCst);
    let failed = state.refresh();
    let write = state.check();
    room.fail_list.store(false, Ordering::SeqCst);
    let again = state.check();
    t.check(&format!("lock clock: a renewal that failed: held, but the next write waits for a renewal that succeeds ({:?}, {:?}, {:?})", failed, write, again), g.is_ok() && matches!(failed, Err(CasError::Io(_))) && matches!(write, Err(CasError::Io(_))) && again.is_ok() && state.held());
    drop(g);
    // a renewal that fails only after lost_ms: lost, not merely failed
    let (room, state, g) = take();
    pass_ms(24 * 60_000);
    room.list_ms.store(2 * 60_000, Ordering::SeqCst);
    room.fail_list.store(true, Ordering::SeqCst);
    let r = state.refresh();
    t.check(&format!("lock clock: a renewal that fails after lost_ms: lost ({:?})", r), g.is_ok() && matches!(r, Err(CasError::InUse)) && state.lost());
    drop(g);
    // our own lock object exactly stale_s old by the server's whole seconds: still fresh by the
    // rule newcomers go by, so still ours
    let (room, state, g) = take();
    let t0 = room.ours().and_then(|n| room.time_of(&n)).unwrap_or(0);
    pass_ms(60_000);
    SERVER_S.store(t0 + 1800, Ordering::SeqCst);
    let r = state.refresh();
    t.check(&format!("lock clock: our own lock object exactly stale_s old: still held ({:?})", r), g.is_ok() && r.is_ok() && state.held() && room.ours().is_some());
    drop(g);
    // the rewrite of a renewal is tried again only in time: a 503 that ends after lost_ms is
    // not followed by a second PUT that might keep out the one that took over
    let (room, state, g) = take();
    pass_ms(24 * 60_000);
    room.write_ms.store(2 * 60_000, Ordering::SeqCst);
    room.flaky_write.store(true, Ordering::SeqCst);
    let writes = room.writes.load(Ordering::SeqCst);
    let r = state.refresh();
    t.check(&format!("lock clock: a renewal's write that failed until after lost_ms: not tried again, lost ({:?})", r), g.is_ok() && matches!(r, Err(CasError::InUse)) && room.writes.load(Ordering::SeqCst) == writes);
    drop(g);
    let unsafe_times = [unsafe_times.as_slice(), &[("stale_s longer than a day", LockTimes { stale_s: rlock::MAX_STALE_S + 1, refresh_ms: 1000, check_ms: 1000, lost_ms: 60_000 })]].concat();
    for (what, times) in unsafe_times {
        let room = Arc::new(MemRoom::default());
        let g = rlock::acquire(&LockState::new(), room.clone(), times);
        t.check(&format!("lock times: {}: refused, nothing written", what), matches!(g, Err(CasError::Io(_))) && room.writes.load(Ordering::SeqCst) == 0);
    }
    t.check("lock times: the defaults and short() are valid", LockTimes::default().valid() && short().valid() && clock_times().valid());
    generations(t);
}

/// lock objects in memory whose listing waits while `hold` is set (a slow renewal)
#[derive(Default)]
struct SlowRoom {
    room: MemRoom,
    /// a listing waits while set
    hold: AtomicBool,
    inside: AtomicBool,
    /// a write waits while set (after its listing saw the object)
    hold_write: AtomicBool,
    writing: AtomicBool,
}

impl LockRoom for SlowRoom {
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)> {
        self.inside.store(true, Ordering::SeqCst);
        while self.hold.load(Ordering::SeqCst) {
            plat::sleep_ms(5);
        }
        self.room.locks()
    }

    fn write(&self, name: &str, body: &[u8]) -> CasResult<()> {
        self.writing.store(true, Ordering::SeqCst);
        while self.hold_write.load(Ordering::SeqCst) {
            plat::sleep_ms(5);
        }
        self.room.write(name, body)
    }

    fn remove(&self, name: &str) -> CasResult<()> {
        self.room.remove(name)
    }
}

/// lock objects in memory whose writes take `write_ms` on the real clock (a slow renewal)
struct DelayRoom {
    room: MemRoom,
    write_ms: u32,
}

impl LockRoom for DelayRoom {
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)> {
        self.room.locks()
    }

    fn write(&self, name: &str, body: &[u8]) -> CasResult<()> {
        plat::sleep_ms(self.write_ms);
        self.room.write(name, body)
    }

    fn remove(&self, name: &str) -> CasResult<()> {
        self.room.remove(name)
    }
}

/// wait (at most 2 s) until `flag` is set
fn until(flag: &AtomicBool) -> bool {
    for _ in 0..400 {
        if flag.load(Ordering::SeqCst) {
            return true;
        }
        plat::sleep_ms(5);
    }
    false
}

// A renewal of lock A on its way while A's guard is dropped: the guard waits for it (it would
// else write A again after A was given up, and A would keep everyone out until stale), and lock
// B taken after that is left alone.  A write that comes while a renewal is on its way waits for
// it: one that finds the lock gone makes the write InUse.
fn generations(t: &mut T) {
    let times = LockTimes { stale_s: 1800, refresh_ms: 600_000, check_ms: 600_000, lost_ms: 900_000 };
    let room_a = Arc::new(SlowRoom::default());
    let state = LockState::new();
    let a = rlock::acquire(&state, room_a.clone(), times);
    room_a.writing.store(false, Ordering::SeqCst);
    room_a.hold_write.store(true, Ordering::SeqCst);
    let st = state.clone();
    let renewal = plat::thread_spawn(256 * 1024, Box::new(move || {
        let _ = st.refresh();
    }));
    // (the renewal has listed A and waits to write it again)
    let entered = until(&room_a.writing);
    let dropper = plat::thread_spawn(256 * 1024, Box::new(move || drop(a)));
    plat::sleep_ms(100);
    let a_left_while_renewing = room_a.room.objs.lock().len();
    room_a.hold_write.store(false, Ordering::SeqCst);
    let started = renewal.is_some() && dropper.is_some();
    for th in [renewal, dropper].into_iter().flatten() {
        th.join();
    }
    let a_left = room_a.room.objs.lock().len();
    t.check(&format!("lock generations: a renewal on its way when the guard is dropped: the guard waits, no lock object of A is left ({} while renewing, {} after)", a_left_while_renewing, a_left), entered && started && a_left_while_renewing == 1 && a_left == 0);
    let room_b = Arc::new(MemRoom::default());
    let b = rlock::acquire(&state, room_b.clone(), times);
    t.check("lock generations: ... and the next lock of the state is held, its object there", b.is_ok() && state.held() && !state.lost() && room_b.objs.lock().len() == 1);
    drop(b);
    // a write while a renewal is on its way waits for it: the renewal finds the lock gone (the
    // server let it go), the write is InUse
    let room_c = Arc::new(SlowRoom::default());
    let state = LockState::new();
    let c = rlock::acquire(&state, room_c.clone(), times);
    room_c.inside.store(false, Ordering::SeqCst);
    room_c.hold.store(true, Ordering::SeqCst);
    let st = state.clone();
    let renewal = plat::thread_spawn(256 * 1024, Box::new(move || {
        let _ = st.refresh();
    }));
    let entered = until(&room_c.inside);
    room_c.room.objs.lock().clear();
    let rc = room_c.clone();
    let releaser = plat::thread_spawn(256 * 1024, Box::new(move || {
        plat::sleep_ms(150);
        rc.hold.store(false, Ordering::SeqCst);
    }));
    // (no releaser: the renewal is let go here, the check counts as failed -- never a hang)
    let w = if releaser.is_some() { state.check() } else {
        room_c.hold.store(false, Ordering::SeqCst);
        Ok(())
    };
    for th in [renewal, releaser].into_iter().flatten() {
        th.join();
    }
    t.check(&format!("lock generations: a write while a renewal is on its way waits for it, InUse when it finds the lock gone ({:?})", w), entered && c.is_ok() && matches!(w, Err(CasError::InUse)));
    drop(c);
    // a write without a lock began under no lock: a lock taken (and given up) meanwhile ends its
    // tries again -- it might remove what was written under that lock
    let state = LockState::new();
    let none = state.begin();
    let room = Arc::new(MemRoom::default());
    drop(rlock::acquire(&state, room.clone(), times));
    t.check(&format!("lock tickets: a write begun without a lock, a lock taken and given up meanwhile: no more tries ({:?})", none), none.as_ref().is_ok_and(|t| !t.held && !state.still(*t)));
    // an earlier lock's ticket never renews a later lock (a renewal it cannot stand behind)
    let every = LockTimes { stale_s: 1800, refresh_ms: 600_000, check_ms: 0, lost_ms: 900_000 };
    let state = LockState::new();
    let room_a = Arc::new(MemRoom::default());
    let a = rlock::acquire(&state, room_a.clone(), every);
    let ta = state.begin();
    drop(a);
    let room_b = Arc::new(MemRoom::default());
    let b = rlock::acquire(&state, room_b.clone(), every);
    let writes = room_b.writes.load(Ordering::SeqCst);
    let still = ta.as_ref().is_ok_and(|t| state.still(*t));
    t.check(&format!("lock tickets: an earlier lock's ticket: no more tries, and no renewal of the later lock ({} writes before, {} after)", writes, room_b.writes.load(Ordering::SeqCst)), b.is_ok() && ta.is_ok() && !still && room_b.writes.load(Ordering::SeqCst) == writes);
    drop(b);
    // the next renewal comes refresh_ms after the last one began, not after it ended: renewals
    // that take 400 ms each, every 1000 ms, stay within lost_ms (1700) for 4 s
    let room = Arc::new(DelayRoom { room: MemRoom::default(), write_ms: 400 });
    let state = LockState::new();
    let g = rlock::acquire(&state, room.clone(), LockTimes { stale_s: 1800, refresh_ms: 1000, check_ms: 1700, lost_ms: 1700 });
    plat::sleep_ms(4000);
    t.check(&format!("lock timing: renewals of 400 ms every 1000 ms keep the lock (lost_ms 1700) ({} writes)", room.room.writes.load(Ordering::SeqCst)), g.is_ok() && state.held() && !state.lost());
    drop(g);
    idle_wakes(t);
}

// A renewal comes when it is due, not when the refresher's thread wakes: WaitOnAddress returns for
// no reason where more threads are ready than there are processors (80 to 250 of the 3200
// locks taken like this were renewed at once).  Many locks at a time, the next renewal 24 minutes
// away: each lock object is written once.
fn idle_wakes(t: &mut T) {
    let threads = plat::cpu_count() + 8;
    let (taken, writes) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
    let hs: Vec<_> = (0..threads).filter_map(|k| {
        let (taken, writes) = (taken.clone(), writes.clone());
        plat::thread_spawn(256 * 1024, Box::new(move || {
            for _ in 0..100 {
                let room = Arc::new(MemRoom::default());
                let state = LockState::new();
                let g = rlock::acquire(&state, room.clone(), clock_times());
                for _ in 0..20 {
                    let _ = state.check();
                }
                // (every other one held until its thread waits, the others keep the processors busy)
                if k % 2 == 0 {
                    plat::sleep_ms(1);
                }
                taken.fetch_add(u32::from(g.is_ok()), Ordering::SeqCst);
                drop(g);
                writes.fetch_add(room.writes.load(Ordering::SeqCst), Ordering::SeqCst);
            }
        }))
    }).collect();
    let started = hs.len() as u32;
    for h in hs {
        h.join();
    }
    let (taken, writes) = (taken.load(Ordering::SeqCst), writes.load(Ordering::SeqCst));
    t.check(&format!("lock timing: a refresher that wakes for no reason does not renew ({} locks, {} writes)", taken, writes), started > 0 && taken == started * 100 && writes == taken);
}

/// lock objects in memory whose listing takes 160 KiB of stack (as a TLS handshake and an XML
/// listing on the refresher thread may)
#[derive(Default)]
struct DeepRoom(MemRoom);

impl LockRoom for DeepRoom {
    fn locks(&self) -> CasResult<(Vec<(String, i64)>, i64)> {
        let mut deep = [0u8; 160 * 1024];
        core::hint::black_box(&mut deep);
        deep[deep.len() - 1] = deep[0].wrapping_add(1);
        core::hint::black_box(&deep);
        self.0.locks()
    }

    fn write(&self, name: &str, body: &[u8]) -> CasResult<()> {
        self.0.write(name, body)
    }

    fn remove(&self, name: &str) -> CasResult<()> {
        self.0.remove(name)
    }
}

/// coretest --lock-deep-stack (run by deep_stack): the refresher thread has room for a refresh
/// that takes 160 KiB of stack (it had 64 KiB, and a stack overflow ends the process)
pub fn deep_stack() -> i32 {
    let room = Arc::new(DeepRoom::default());
    let state = LockState::new();
    let g = rlock::acquire(&state, room.clone(), LockTimes { stale_s: 1800, refresh_ms: 50, check_ms: 1000, lost_ms: 60_000 });
    plat::sleep_ms(400);
    let writes = room.0.writes.load(Ordering::SeqCst);
    let ok = g.is_ok() && writes >= 3 && state.held();
    drop(g);
    plat::write_stdout(format!("deepstack: {} ({} writes)\n", if ok { "ok" } else { "FAILED" }, writes).as_bytes());
    if ok { 0 } else { 1 }
}

/// run coretest itself (`args` after the program) -> its exit code and what it wrote
fn run_self(prefix: &[&str], args: &[&str]) -> Option<(Option<i32>, String)> {
    let me = plat::args().first().cloned().unwrap_or_default();
    let mut all: Vec<&str> = prefix.to_vec();
    all.push(&me);
    all.extend_from_slice(args);
    let (program, rest) = all.split_first()?;
    let c = plat::process::Command { program, args: rest, cwd: None, env: &[] };
    let mut ch = c.spawn().ok()?;
    let (mut out, mut buf) = (Vec::new(), [0u8; 4096]);
    let mut code = None;
    for _ in 0..2000 {
        while let Ok(Some(n)) = ch.read_stdout(&mut buf) {
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        if let Ok(Some(c)) = ch.try_wait() {
            code = Some(c);
            while let Ok(Some(n)) = ch.read_stdout(&mut buf) {
                if n == 0 {
                    break;
                }
                out.extend_from_slice(&buf[..n]);
            }
            break;
        }
        plat::sleep_ms(10);
    }
    Some((code, String::from(String::from_utf8_lossy(&out).trim())))
}

// the refresher thread does a whole request per refresh: room for 160 KiB of stack (in a child,
// as an overflow ends the process)
fn deep_stack_check(t: &mut T) {
    if cfg!(target_os = "android") {
        plat::write_stdout(b"SKIP cas: the refresher's stack: needs a child process (none on Android)\n");
        return;
    }
    let r = run_self(&[], &["--lock-deep-stack"]);
    t.check(&format!("lock: the refresher thread has room for a deep refresh (160 KiB of stack) ({:?})", r), r.as_ref().is_some_and(|(code, text)| *code == Some(0) && text.contains("deepstack: ok")));
}

/// coretest --lock-nothread (run by no_thread under prlimit --nproc=1, where no thread can
/// start): the lock is not taken and leaves no lock object behind
pub fn nothread() -> i32 {
    // (root, CAP_SYS_ADMIN or CAP_SYS_RESOURCE: the kernel does not hold such a process to
    // RLIMIT_NPROC -- a thread that starts says the check cannot be made here)
    if let Some(th) = plat::thread_spawn(64 * 1024, Box::new(|| {})) {
        th.join();
        plat::write_stdout(b"nothread: skip (threads start under the limit here)\n");
        return 0;
    }
    let room = Arc::new(MemRoom::default());
    let state = LockState::new();
    let g = rlock::acquire(&state, room.clone(), LockTimes::default());
    let left = room.objs.lock().len();
    let ok = matches!(g, Err(CasError::Io(_))) && left == 0 && !state.held();
    plat::write_stdout(format!("nothread: {} ({:?}, {} lock objects left)\n", if ok { "ok" } else { "FAILED" }, g.as_ref().err(), left).as_bytes());
    if ok { 0 } else { 1 }
}

// the refresher thread cannot start (prlimit lets the process start no thread): no lock
fn no_thread(t: &mut T) {
    if !cfg!(target_os = "linux") || plat::process::find("prlimit").is_none() {
        plat::write_stdout(b"SKIP cas: lock without its thread: needs prlimit (Linux)\n");
        return;
    }
    let Some((code, text)) = run_self(&["prlimit", "--nproc=1:1", "--"], &["--lock-nothread"]) else {
        t.check("lock without its thread: prlimit starts", false);
        return;
    };
    if code == Some(0) && text.contains("nothread: skip") {
        plat::write_stdout(b"SKIP cas: lock without its thread: the thread limit does not hold for this process (root or its capabilities)\n");
        return;
    }
    t.check(&format!("lock without its thread (prlimit --nproc=1): not taken, no lock object left ({:?}: {})", code, text), code == Some(0) && text.contains("nothread: ok"));
}

fn layout(t: &mut T, srv: &S3Srv) {
    let keys = srv.keys("repos/one/");
    t.check(&format!("s3 layout: the objects of a folder ({} keys)", keys.len()), keys.iter().any(|k| k == "repos/one/repo.json") && keys.iter().any(|k| k.starts_with("repos/one/snapshots/") && k.ends_with(".snap")) && keys.iter().any(|k| k.starts_with("repos/one/index/") && k.ends_with(".idx")) && keys.iter().all(|k| !k.starts_with("repos/one/locks/")));
    let packs: Vec<&String> = keys.iter().filter(|k| k.starts_with("repos/one/data/")).collect();
    t.check("s3 layout: packs below their first two characters", !packs.is_empty() && packs.iter().all(|k| k.len() > 23 && k[15..17] == k[18..20] && &k[17..18] == "/" && k.ends_with(".pack")));
    // a folder repository copied object by object (as rclone or aws s3 sync would) opens there
    let dir = tmp("cas-s3-copy");
    let signer = Keypair::from_seed(&[3u8; 32]);
    let master = [1u8; 32];
    let data = Rng(12).bytes(300_000);
    let made = Repo::create(&dir, &opts(master, None, &signer)).ok().and_then(|r| {
        let mut w = r.writer();
        let ids = put(&mut w, &data);
        let tid = w.put_tree(&cas::Tree { nodes: alloc::vec![file("c.bin", &ids, data.len())] }).ok()?;
        w.finish().ok()?;
        r.save_snapshot(&snap("c1", alloc::vec![dir_of(tid)], 0), &signer).ok()?;
        Some(ids)
    });
    let mut copied = 0;
    copy(srv, &dir, "", "copied/", &mut copied);
    let opened = Repo::open_in(s3(srv, "copied"), Unlock::Master(&master));
    t.check(&format!("s3 layout: a folder repository copied to the bucket ({} files) opens there", copied), made.as_ref().is_some_and(|ids| opened.as_ref().is_ok_and(|r| r.load_snapshot("c1").is_ok() && content(r, ids) == data)));
    t.check("s3 layout: ... the folder's LOCK file is no object", opened.as_ref().is_ok_and(|r| r.store().list(Kind::Config).is_ok_and(|l| l.len() == 1)));
    drop(opened);
    rm(&dir);
}

// the files below dir/rel into the bucket under prefix
fn copy(srv: &S3Srv, dir: &str, rel: &str, prefix: &str, n: &mut u32) {
    let here = if rel.is_empty() { String::from(dir) } else { plat::fs::join(dir, rel) };
    for e in plat::fs::read_dir(&here).unwrap_or_default() {
        let r = if rel.is_empty() { e.name.clone() } else { format!("{}/{}", rel, e.name) };
        if e.kind == plat::fs::FileKind::Dir {
            copy(srv, dir, &r, prefix, n);
        } else if let Some(b) = plat::read_file(&plat::fs::join(dir, &r)) {
            srv.set_object(&format!("{}{}", prefix, r), &b);
            *n += 1;
        }
    }
}

fn lock_keys(srv: &S3Srv, prefix: &str) -> Vec<String> {
    srv.keys(&format!("{}/locks/", prefix))
}

fn locks(t: &mut T, srv: &S3Srv) {
    let p = "repos/lock";
    let a = s3(srv, p).with_lock_times(short());
    let g = a.lock();
    t.check("lock: taken, one lock object", g.is_ok() && lock_keys(srv, p).len() == 1);
    t.check("lock: a second handle is kept out", matches!(s3(srv, p).lock(), Err(CasError::InUse)));
    t.check("lock: the same handle twice too", matches!(a.lock(), Err(CasError::InUse)));
    let body = lock_keys(srv, p).first().and_then(|k| srv.object(k)).unwrap_or_default();
    let text = String::from_utf8_lossy(&body);
    t.check(&format!("lock: the object names host, process and that it is exclusive ({})", text), text.contains("\"host\"") && text.contains("\"pid\"") && text.contains("\"exclusive\":true"));
    // refreshed while held: written again (its time moves) without anything else to do
    let k = lock_keys(srv, p).first().cloned().unwrap_or_default();
    srv.age(&k, 600);
    plat::sleep_ms(400);
    let fresh = b_modified(srv, p, &k);
    t.check(&format!("lock: the thread writes it again ({} s old)", fresh), fresh < 5);
    drop(g);
    t.check("lock: dropped, the object is gone", lock_keys(srv, p).is_empty());
    // a lock object of another holder: fresh keeps out, stale (by the server's clock) is passed over
    let other = format!("{}/locks/00aa11bb.lock", p);
    srv.set_object(&other, b"{\"host\":\"elsewhere\"}");
    t.check("lock: another holder's fresh lock keeps out", matches!(s3(srv, p).lock(), Err(CasError::InUse)));
    srv.age(&other, 1700);
    t.check("lock: ... also at 28 minutes", matches!(s3(srv, p).lock(), Err(CasError::InUse)));
    srv.age(&other, 1900);
    let g = s3(srv, p).lock();
    t.check("lock: a stale lock (32 minutes) is passed over", g.is_ok());
    t.check("lock: ... and removed by the one that took it", srv.object(&other).is_none() && lock_keys(srv, p).len() == 1);
    drop(g);
    // the server's clock decides, not the local one: a server two hours behind writes a lock
    // that the local clock would take for two hours old
    srv.set_clock(-7200);
    srv.set_object(&other, b"{}");
    t.check("lock: a server two hours behind: its fresh lock still keeps out", matches!(s3(srv, p).lock(), Err(CasError::InUse)));
    srv.age(&other, 1900);
    let g = s3(srv, p).lock();
    t.check("lock: ... and its stale one is passed over", g.is_ok());
    drop(g);
    // listings without Date: the local clock against the server's times would take this fresh
    // lock (two hours old by the local clock) for stale -- no lock without the server's time
    srv.set_object(&other, b"{}");
    srv.set_list_date(false);
    let g = s3(srv, p).lock();
    srv.set_list_date(true);
    t.check(&format!("lock: listings without the server's time (Date): no lock ({:?})", g.as_ref().err()), matches!(g, Err(CasError::Io(_))));
    t.check("lock: ... and the other holder's lock object left alone", srv.object(&other).is_some() && lock_keys(srv, p).len() == 1);
    drop(g);
    srv.remove(&other);
    srv.set_clock(0);
    // the locks listed in pages: each lock object aged by its own page's Date -- a later page
    // answered an hour later (by the server's clock) must not make a fresh one look stale
    let other2 = format!("{}/locks/00ffffff.lock", p);
    srv.set_object(&other, b"{}");
    srv.set_object(&other2, b"{}");
    srv.set_page(1);
    srv.sticky(Fault::DateAheadLater);
    let g = s3(srv, p).lock();
    srv.clear();
    srv.set_page(1000);
    t.check(&format!("lock: locks listed in pages, the second an hour later: the fresh one on the first page keeps out ({:?})", g.as_ref().err()), matches!(g, Err(CasError::InUse)) && srv.object(&other).is_some());
    drop(g);
    // a broken listing that names a stale lock on two pages, in place of the fresh one it leaves
    // out (each page alone is fine): an error, no lock beside the fresh one it did not list
    srv.set_object(&other, b"{}");
    srv.age(&other, 1900);
    srv.set_object(&other2, b"{}");
    srv.set_page(1);
    srv.set_fault_prefix(Some(&format!("{}/locks/", p)));
    srv.sticky(Fault::DupLater);
    let g = s3(srv, p).lock();
    srv.clear();
    srv.set_fault_prefix(None);
    srv.set_page(1000);
    t.check(&format!("lock: a listing that names a stale lock on two pages and leaves a fresh one out: an error, no lock ({:?})", g.as_ref().err()), matches!(g, Err(CasError::Io(_))) && lock_keys(srv, p).len() == 2);
    drop(g);
    srv.remove(&other);
    srv.remove(&other2);
    // a PUT answered 503 while the caller gives its lock up: not tried again (under no lock, or
    // another, it might overwrite what the next holder wrote)
    let a = s3(srv, p).with_lock_times(short());
    let guard: Arc<Mutex<Option<cas::store::StoreLock>>> = Arc::new(Mutex::new(a.lock().ok()));
    let held = guard.lock().is_some();
    let gl = guard.clone();
    srv.set_hook(Box::new(move || {
        let g = gl.lock().take();
        drop(g);
    }));
    srv.fault(Fault::PutBusyHook);
    let r = a.put(Kind::Snapshot, "h1", b"1");
    t.check(&format!("lock: a PUT answered 503 while its lock was given up: not tried again ({:?})", r.as_ref().err()), held && matches!(r, Err(CasError::InUse)) && srv.faults_used() && srv.object(&format!("{}/snapshots/h1.snap", p)).is_none());
    drop(guard);
    for k in lock_keys(srv, p) {
        srv.remove(&k);
    }
    // a create that crashed between its lock and repo.json: its stale lock object does not make
    // the place "not empty" forever -- the lock passes over it; a fresh one keeps the create out
    let pc = "repos/stalecreate";
    let signer = Keypair::from_seed(&[3u8; 32]);
    let stale = format!("{}/locks/{:08x}{}.lock", pc, 1800, "cd".repeat(16));
    srv.set_object(&stale, b"{}");
    srv.age(&stale, 1900);
    let made = Repo::create_in(s3(srv, pc), &opts([1u8; 32], None, &signer));
    t.check(&format!("create: a stale lock object of a create that crashed is passed over ({:?})", made.as_ref().err()), made.is_ok() && srv.object(&stale).is_none());
    drop(made);
    let pf = "repos/freshcreate";
    srv.set_object(&format!("{}/locks/{:08x}{}.lock", pf, 1800, "ef".repeat(16)), b"{}");
    t.check("create: ... a fresh one keeps it out", matches!(Repo::create_in(s3(srv, pf), &opts([1u8; 32], None, &signer)), Err(CasError::InUse)));
    for k in srv.keys(pc).into_iter().chain(srv.keys(pf)) {
        srv.remove(&k);
    }
    // three that take it at once, each trying again after a random wait: never two at a time
    let (holding, twice, taken) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
    let mut unstarted = 0;
    for round in 0..8 {
        let mut threads = Vec::new();
        let gate = Arc::new(AtomicU32::new(0));
        // (a thread that does not start: the others are let go without racing)
        let off = Arc::new(AtomicBool::new(false));
        for _ in 0..3 {
            let st = s3(srv, &format!("repos/race{}", round));
            let (holding, twice, taken, gate, off) = (holding.clone(), twice.clone(), taken.clone(), gate.clone(), off.clone());
            threads.push(plat::thread_spawn(256 * 1024, Box::new(move || {
                gate.fetch_add(1, Ordering::SeqCst);
                while gate.load(Ordering::SeqCst) < 3 && !off.load(Ordering::SeqCst) {
                    plat::thread_yield();
                }
                if off.load(Ordering::SeqCst) {
                    return;
                }
                for _ in 0..8 {
                    if let Ok(l) = st.lock() {
                        if holding.fetch_add(1, Ordering::SeqCst) > 0 {
                            twice.fetch_add(1, Ordering::SeqCst);
                        }
                        plat::sleep_ms(60);
                        holding.fetch_sub(1, Ordering::SeqCst);
                        drop(l);
                        taken.fetch_add(1, Ordering::SeqCst);
                        return;
                    }
                    plat::sleep_ms((plat::random_u64() % 80) as u32);
                }
            })));
        }
        if threads.iter().any(Option::is_none) {
            off.store(true, Ordering::SeqCst);
            unstarted += 1;
        }
        for th in threads.into_iter().flatten() {
            th.join();
        }
    }
    let (twice, taken) = (twice.load(Ordering::SeqCst), taken.load(Ordering::SeqCst));
    t.check(&format!("lock: three at once, 8 times: never two at a time (taken {} times of 24, {} times two, {} rounds whose threads did not all start)", taken, twice, unstarted), twice == 0 && taken > 0 && unstarted == 0);
    // a lock removed behind the holder's back: the thread finds out, every write is InUse
    let a = s3(srv, p).with_lock_times(short());
    let g = a.lock();
    t.check("lost: held, writes go", g.is_ok() && a.put(Kind::Snapshot, "w1", b"1").is_ok());
    for k in lock_keys(srv, p) {
        srv.remove(&k);
    }
    plat::sleep_ms(400);
    t.check("lost: removed behind its back: the next write is InUse", matches!(a.put(Kind::Snapshot, "w2", b"2"), Err(CasError::InUse)) && matches!(a.delete(Kind::Snapshot, "w1"), Err(CasError::InUse)));
    t.check("lost: ... nothing written, reads still go", srv.object(&format!("{}/snapshots/w2.snap", p)).is_none() && a.get(Kind::Snapshot, "w1").is_ok_and(|b| b.is_some()));
    t.check("lost: ... and the lock object not written again", lock_keys(srv, p).is_empty());
    drop(g);
    // a write that comes after check_ms without a refresh checks first (the thread sleeps long)
    let a = s3(srv, p).with_lock_times(LockTimes { stale_s: 1800, refresh_ms: 600_000, check_ms: 0, lost_ms: 900_000 });
    let g = a.lock();
    for k in lock_keys(srv, p) {
        srv.remove(&k);
    }
    t.check("lost: a write checks first: InUse at once", g.is_ok() && matches!(a.put(Kind::Snapshot, "w3", b"3"), Err(CasError::InUse)));
    drop(g);
    // a write tried again after a transient failure asks the lock again first: a PUT answered
    // 503 while somebody took the lock (its objects gone) is not tried again
    let every = LockTimes { stale_s: 1800, refresh_ms: 600_000, check_ms: 0, lost_ms: 900_000 };
    let a = s3(srv, p).with_lock_times(every);
    let g = a.lock();
    srv.fault(Fault::PutLost);
    let r = a.put(Kind::Snapshot, "w5", b"5");
    t.check(&format!("lost: a PUT answered 503 while the lock was taken: not tried again, InUse ({:?})", r.as_ref().err()), g.is_ok() && matches!(r, Err(CasError::InUse)) && srv.faults_used() && srv.object(&format!("{}/snapshots/w5.snap", p)).is_none());
    drop(g);
    let w6 = format!("{}/snapshots/w6.snap", p);
    srv.set_object(&w6, b"6");
    let a = s3(srv, p).with_lock_times(every);
    let g = a.lock();
    srv.fault(Fault::DeleteLost);
    let r = a.delete(Kind::Snapshot, "w6");
    t.check(&format!("lost: a DELETE answered 503 while the lock was taken: not tried again, InUse ({:?})", r.as_ref().err()), g.is_ok() && matches!(r, Err(CasError::InUse)) && srv.faults_used() && srv.object(&w6).is_some());
    drop(g);
    srv.remove(&w6);
    for k in lock_keys(srv, p) {
        srv.remove(&k);
    }
    // a server down for longer than lost_ms: lost, and it stays lost when the server is back
    let a = s3(srv, p).with_lock_times(short());
    let g = a.lock();
    srv.sticky(Fault::Down);
    plat::sleep_ms(1300);
    srv.clear();
    let k = lock_keys(srv, p);
    t.check(&format!("lost: no refresh for longer than lost_ms: InUse, also with the server back ({} lock objects)", k.len()), g.is_ok() && matches!(a.put(Kind::Snapshot, "w4", b"4"), Err(CasError::InUse)));
    drop(g);
    // (its object could not be removed while the server was down: it goes stale; when the loss was seen late,
    // with the server back, it is gone)
    let k = lock_keys(srv, p);
    t.check("lost: its lock object keeps the next holder out until it is stale", k.is_empty() || matches!(s3(srv, p).lock(), Err(CasError::InUse)));
    for key in &k {
        srv.age(key, 1900);
    }
    t.check("lost: the next holder takes it", s3(srv, p).lock().is_ok());
    for k in lock_keys(srv, p) {
        srv.remove(&k);
    }
}

/// an S3Store whose init finds nothing (as another create that looked at the same moment) and
/// whose put of repo.json may report an error after it went through (its answer lost)
struct Wrapped {
    inner: S3Store,
    skip_init: bool,
    lose_cfg_answer: Arc<AtomicBool>,
    // (a write of repo.json whose answer is lost waits while `hold_cfg`, `in_cfg` set)
    hold_cfg: Arc<AtomicBool>,
    in_cfg: Arc<AtomicBool>,
    // (a delete of a snapshot waits while `hold_delete`, `in_delete` set)
    hold_delete: Arc<AtomicBool>,
    in_delete: Arc<AtomicBool>,
    // (set by a read of a snapshot: a deletion has loaded the one it deletes)
    read_snap: Arc<AtomicBool>,
    // (set by a read of repo.json: a change of it holds the lock of repo.json)
    read_cfg: Arc<AtomicBool>,
}

impl Wrapped {
    fn new(inner: S3Store, skip_init: bool) -> Wrapped {
        let f = || Arc::new(AtomicBool::new(false));
        Wrapped { inner, skip_init, lose_cfg_answer: f(), hold_cfg: f(), in_cfg: f(), hold_delete: f(), in_delete: f(), read_snap: f(), read_cfg: f() }
    }
}

impl Store for Wrapped {
    fn location(&self) -> String {
        self.inner.location()
    }
    fn init(&self) -> CasResult<()> {
        if self.skip_init { Ok(()) } else { self.inner.init() }
    }
    fn lock(&self) -> CasResult<cas::store::StoreLock> {
        self.inner.lock()
    }
    fn get(&self, kind: Kind, name: &str) -> CasResult<Option<Vec<u8>>> {
        let r = self.inner.get(kind, name);
        match kind {
            Kind::Snapshot => self.read_snap.store(true, Ordering::SeqCst),
            Kind::Config => self.read_cfg.store(true, Ordering::SeqCst),
            _ => {}
        }
        r
    }
    fn get_range(&self, kind: Kind, name: &str, off: u64, len: usize) -> CasResult<Vec<u8>> {
        self.inner.get_range(kind, name, off, len)
    }
    fn put(&self, kind: Kind, name: &str, data: &[u8]) -> CasResult<()> {
        let r = self.inner.put(kind, name, data);
        if r.is_ok() && kind == Kind::Config && self.lose_cfg_answer.swap(false, Ordering::SeqCst) {
            self.in_cfg.store(true, Ordering::SeqCst);
            while self.hold_cfg.load(Ordering::SeqCst) {
                plat::sleep_ms(5);
            }
            return Err(CasError::Io(String::from("the answer was lost")));
        }
        r
    }
    fn delete(&self, kind: Kind, name: &str) -> CasResult<()> {
        if kind == Kind::Snapshot && self.hold_delete.load(Ordering::SeqCst) {
            self.in_delete.store(true, Ordering::SeqCst);
            while self.hold_delete.load(Ordering::SeqCst) {
                plat::sleep_ms(5);
            }
        }
        self.inner.delete(kind, name)
    }
    fn list(&self, kind: Kind) -> CasResult<Vec<(String, u64)>> {
        self.inner.list(kind)
    }
}

// the age in seconds the server gives an object
fn b_modified(srv: &S3Srv, prefix: &str, key: &str) -> i64 {
    let b = bucket(srv, SECRET, quick());
    let l = b.list(&format!("{}/locks/", prefix), None).unwrap_or_default();
    l.objects.iter().find(|o| o.key == key).map_or(i64::MAX, |o| srv.now() - o.modified)
}

fn faults(t: &mut T, srv: &S3Srv) {
    let p = "repos/faults";
    let signer = Keypair::from_seed(&[3u8; 32]);
    let master = [1u8; 32];
    t.check("s3 faults: create where something lies: NotEmpty", {
        srv.set_object(&format!("{}/stray", p), b"x");
        let r = matches!(Repo::create_in(s3(srv, p), &opts(master, None, &signer)), Err(CasError::NotEmpty));
        srv.remove(&format!("{}/stray", p));
        r
    });
    let Ok(repo) = Repo::create_in(s3(srv, p), &opts(master, None, &signer)) else {
        t.check("s3 faults: create", false);
        return;
    };
    // another create that found the place empty before the first wrote repo.json (and let the
    // lock go): under the lock it finds repo.json and leaves it, never writing one of a new key
    let pr = "repos/racecreate";
    drop(Repo::create_in(s3(srv, pr), &opts(master, None, &signer)));
    let before = srv.object(&format!("{}/repo.json", pr));
    let second = Repo::create_in(Wrapped::new(s3(srv, pr), true), &opts(master, None, &signer));
    t.check(&format!("s3 faults: a second create that saw the place empty: NotEmpty under the lock, repo.json kept ({:?})", second.as_ref().err()), before.is_some() && matches!(second, Err(CasError::NotEmpty)) && srv.object(&format!("{}/repo.json", pr)) == before);
    drop(second);
    let mut r = Rng(31);
    let data = r.bytes(600_000);
    // a PUT dropped and a body cut short in the middle of a backup: tried again
    srv.fault(Fault::DropPut);
    srv.fault(Fault::CutGet);
    let mut w = repo.writer();
    let ids = put(&mut w, &data);
    let tid = w.put_tree(&cas::Tree { nodes: alloc::vec![file("f.bin", &ids, data.len())] }).unwrap_or([0; 32]);
    let fin = w.finish();
    t.check("s3 faults: a backup through a dropped PUT", fin.is_ok() && repo.save_snapshot(&snap("f1", alloc::vec![dir_of(tid)], 0), &signer).is_ok() && repo.save_snapshot(&snap("f2", alloc::vec![dir_of(tid)], 0), &signer).is_ok());
    t.check("s3 faults: ... and a body cut short on the way back", content(&repo, &ids) == data && srv.faults_used());
    srv.clear();
    // garbage, then a gc whose listing breaks after its first page (a whole page, then one cut
    // short): it stops, nothing goes
    let mut w = repo.writer();
    let _ = put(&mut w, &r.bytes(200_000));
    let _ = w.finish();
    let before = srv.keys(p);
    // (pages of one key, the faults only for the listing of the snapshots: its two snapshots list
    // in two pages, the second cut short)
    srv.set_page(1);
    srv.set_fault_prefix(Some(&format!("{}/snapshots/", p)));
    srv.sticky(Fault::NoTokenLater);
    let g = repo.gc(&mut |_, _| true);
    t.check(&format!("s3 faults: gc whose listing is cut short stops ({:?})", g.as_ref().err()), g.is_err());
    t.check("s3 faults: ... and removed nothing", srv.keys(p) == before);
    srv.clear();
    srv.sticky(Fault::SameToken);
    t.check("s3 faults: a listing that loops stops gc too", repo.gc(&mut |_, _| true).is_err() && srv.keys(p) == before);
    srv.clear();
    srv.set_fault_prefix(None);
    srv.set_page(1000);
    let g = repo.gc(&mut |_, _| true);
    t.check("s3 faults: with the listing whole: gc takes the garbage only", g.is_ok_and(|g| g.packs_deleted > 0) && content(&repo, &ids) == data);
    t.check("s3 faults: the check", repo.check(true, &mut |_, _| true).is_ok_and(|c| c.ok() && c.snapshots == 2));
    drop(repo);
    // a change of repo.json whose write went through but reported an error (its answer lost):
    // the next change builds on what is stored, not on the state in memory, and keeps it
    let w = Wrapped::new(s3(srv, p), false);
    let lose = w.lose_cfg_answer.clone();
    if let Ok(repo) = Repo::open_in(w, Unlock::Master(&master)) {
        lose.store(true, Ordering::SeqCst);
        let first = repo.set_immutable_days(30);
        // (a deletion right after goes by what is stored: 30 days, not the 0 in memory)
        let early = repo.delete_snapshot("f1", 1_800_000_000 + 86_400);
        let other = Keypair::from_seed(&[9u8; 32]);
        let second = repo.trust_signer(&other.public);
        drop(repo);
        let back = Repo::open_in(s3(srv, p), Unlock::Master(&master));
        let saved = back.as_ref().is_ok_and(|r| r.save_snapshot(&snap("f9", alloc::vec![], 0), &other).is_ok());
        t.check(&format!("s3 faults: a config change whose answer was lost: a deletion after it goes by the stored retention ({:?})", early.as_ref().err()), first.is_err() && matches!(early, Err(CasError::Immutable(_))));
        t.check(&format!("s3 faults: ... then another change: both kept, the new signer saves ({:?}, {:?})", first.as_ref().err(), second.as_ref().err()), second.is_ok() && back.as_ref().is_ok_and(|r| r.immutable_days() == 30) && saved);
    } else {
        t.check("s3 faults: reopen through the wrapper", false);
    }
    retention_race(t, srv, &signer, master);
}

// Whether the lock of repo.json is held: a reader of it (immutable_days) started now has not
// come back after a while.  The thread is joined once what holds the lock is let go.
fn cfg_held(repo: &Arc<Repo>) -> (bool, Option<plat::Thread>) {
    let done = Arc::new(AtomicBool::new(false));
    let (r, d) = (repo.clone(), done.clone());
    let th = plat::thread_spawn(
        256 * 1024,
        Box::new(move || {
            let _ = r.immutable_days();
            d.store(true, Ordering::SeqCst);
        }),
    );
    plat::sleep_ms(200);
    (th.is_some() && !done.load(Ordering::SeqCst), th)
}

// A deletion that starts while a change of repo.json is on its way (a raise of the retention
// that goes through, its answer lost): it waits for the change and goes by what is stored, never
// by the 0 days in memory it would have read before the change reported its error.
fn retention_race(t: &mut T, srv: &S3Srv, signer: &Keypair, master: [u8; 32]) {
    let p = "repos/cfgrace";
    let made = Repo::create_in(s3(srv, p), &opts(master, None, signer)).is_ok_and(|r| r.save_snapshot(&snap("r1", alloc::vec![], 0), signer).is_ok());
    let w = Wrapped::new(s3(srv, p), false);
    let (lose, hold, inside) = (w.lose_cfg_answer.clone(), w.hold_cfg.clone(), w.in_cfg.clone());
    let (hold_d, in_d, read_snap, read_cfg) = (w.hold_delete.clone(), w.in_delete.clone(), w.read_snap.clone(), w.read_cfg.clone());
    let Ok(repo) = Repo::open_in(w, Unlock::Master(&master)).map(Arc::new) else {
        t.check("s3 faults: retention race: open through the wrapper", false);
        return;
    };
    lose.store(true, Ordering::SeqCst);
    hold.store(true, Ordering::SeqCst);
    let raised: Arc<Mutex<Option<CasResult<()>>>> = Arc::new(Mutex::new(None));
    let deleted: Arc<Mutex<Option<CasResult<()>>>> = Arc::new(Mutex::new(None));
    let (r1, out1) = (repo.clone(), raised.clone());
    let raise = plat::thread_spawn(256 * 1024, Box::new(move || *out1.lock() = Some(r1.set_immutable_days(30))));
    // (repo.json with 30 days is stored, the answer not yet back -- the raise holds the lock of
    // repo.json through its write: a reader of it waits)
    let stored = until(&inside);
    let (held_in_put, probe1) = cfg_held(&repo);
    read_snap.store(false, Ordering::SeqCst);
    let (r2, out2) = (repo.clone(), deleted.clone());
    let delete = plat::thread_spawn(256 * 1024, Box::new(move || *out2.lock() = Some(r2.delete_snapshot("r1", 1_800_000_000 + 86_400))));
    // (the deletion has loaded its snapshot while the raise's PUT is held -- its last step before
    // the lock of repo.json, which the raise holds; no signal within the time: the check fails)
    let reached = until(&read_snap);
    plat::sleep_ms(100);
    let undecided = deleted.lock().is_none();
    hold.store(false, Ordering::SeqCst);
    let started = raise.is_some() && delete.is_some();
    for th in [raise, delete, probe1].into_iter().flatten() {
        th.join();
    }
    let raised = raised.lock().take();
    let deleted = deleted.lock().take();
    t.check("s3 faults: ... the raise holds the lock of repo.json through its write (a reader waits)", held_in_put);
    t.check(&format!("s3 faults: a deletion while a raise of the retention is on its way (its answer lost) goes by the stored 30 days ({:?}, {:?})", raised, deleted), made && stored && reached && undecided && started && matches!(raised, Some(Err(_))) && matches!(deleted, Some(Err(CasError::Immutable(_)))));
    t.check("s3 faults: ... the snapshot is kept", repo.snapshot_ids().iter().any(|s| s == "r1"));
    // the other way round: a raise that comes while a deletion it would forbid is on its way
    // waits until the snapshot is deleted (the deletion went by the days before, and so does
    // what is stored when it ends: no repo.json of 60 days beside a deletion of 30)
    let deletable = repo.save_snapshot(&snap("r2", alloc::vec![], 0), signer).is_ok();
    let raised2: Arc<Mutex<Option<CasResult<()>>>> = Arc::new(Mutex::new(None));
    let deleted2: Arc<Mutex<Option<CasResult<()>>>> = Arc::new(Mutex::new(None));
    let config = format!("{}/repo.json", p);
    let before = srv.object(&config);
    hold_d.store(true, Ordering::SeqCst);
    let (r3, out3) = (repo.clone(), deleted2.clone());
    let delete = plat::thread_spawn(256 * 1024, Box::new(move || *out3.lock() = Some(r3.delete_snapshot("r2", 1_800_000_000 + 40 * 86_400))));
    let deleting = until(&in_d);
    // (the deletion holds the lock of repo.json through its DELETE: a reader of it waits)
    let (held_in_delete, probe2) = cfg_held(&repo);
    read_cfg.store(false, Ordering::SeqCst);
    let raise_go = Arc::new(AtomicBool::new(false));
    let (r4, out4, go4) = (repo.clone(), raised2.clone(), raise_go.clone());
    let raise = plat::thread_spawn(
        256 * 1024,
        Box::new(move || {
            go4.store(true, Ordering::SeqCst);
            *out4.lock() = Some(r4.set_immutable_days(60));
        }),
    );
    // (the raise has started: its next step is the lock of repo.json, its first under it the
    // read of repo.json -- which it must not reach while the DELETE is held; no start within the
    // wait: the DELETE is let go for the join, and the check fails)
    let raising = until(&raise_go);
    plat::sleep_ms(200);
    let raised_meanwhile = raised2.lock().is_some() || read_cfg.load(Ordering::SeqCst) || srv.object(&config) != before;
    hold_d.store(false, Ordering::SeqCst);
    let started = delete.is_some() && raise.is_some();
    for th in [delete, raise, probe2].into_iter().flatten() {
        th.join();
    }
    t.check("s3 faults: ... the deletion holds the lock of repo.json through its DELETE (a reader waits)", held_in_delete);
    let deleted = deleted2.lock().take();
    let raised = raised2.lock().take();
    t.check(&format!("s3 faults: a raise while a deletion is on its way waits for the delete ({:?}, {:?}, raised meanwhile {})", deleted, raised, raised_meanwhile), deletable && deleting && raising && started && !raised_meanwhile && matches!(deleted, Some(Ok(()))) && matches!(raised, Some(Ok(()))) && repo.immutable_days() == 60);
}
