// sftpsrv -- a small SFTP server (version 3) for the checks of netfs::sftp and
// cas::remote::SftpStore: a tree in memory, over TCP on 127.0.0.1 (the protocol is the same
// over an SSH channel; OpenSSH's sftp-server over ssh is tools/netfs_interop.py's), with the
// extensions posix-rename, fsync and limits (each can be left out).  It decodes with
// netfs::sftp::proto itself; the independent server is OpenSSH's.  Faults: the connection
// closes at a READ or a READDIR, READs answer half of what was asked (legal, the client asks
// again), a WRITE fails or is stored by half (never one of a lock object: a renewal is no write a
// check means), an answer carries another id, a packet longer
// than allowed, DATA longer than asked, a RENAME that closes the connection unanswered (before or
// after it is done) or fails (RenamePass lets one through, so the next fault hits the rename
// after it), names of a READDIR without their times, a rename or a REMOVE cut off while the lock
// objects go, a REMOVE in tmp/ that fails, a clock that jumps while locks/ is listed; a writer
// that finishes a replacement just when tmp/ is opened (on_tmp_list).  Its clock can be put forward, files aged or given a time.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use netfs::sftp::proto::{self, codes, open, Attrs, Framer, Name, Reply, Request};
use netio::Stream;
use plat::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use plat::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// a READ: the connection closes instead of the answer
    CutRead,
    /// a READDIR: the connection closes instead of the answer
    CutReaddir,
    /// every READ: half of what was asked (at least one byte)
    ShortRead,
    /// a WRITE: SSH_FX_FAILURE
    WriteFail,
    /// a WRITE: OK, but half of it stored
    ShortStore,
    /// an answer with another id
    BadId,
    /// an answer whose length is over the limit
    BigPacket,
    /// a READ: DATA longer than asked
    LongData,
    /// a RENAME (the protocol's): the connection closes, nothing renamed
    DropRename,
    /// a READDIR: names without their times (STAT still tells them)
    NoDirTimes,
    /// a rename (RENAME or posix-rename): carried out, then the connection closes unanswered
    RenameDone,
    /// a RENAME (the protocol's): carried out as asked (the fault after it hits the next one)
    RenamePass,
    /// a RENAME (the protocol's): SSH_FX_FAILURE, nothing renamed
    RenameFail,
    /// a rename (RENAME or posix-rename): nothing renamed, every lock object removed (somebody
    /// took the stale lock), the connection closes unanswered
    RenameLost,
    /// a REMOVE of a file that is no lock object and no clock probe: as RenameLost, nothing
    /// removed
    RemoveLost,
    /// a REMOVE of a file in tmp/ that is no clock probe: SSH_FX_FAILURE, nothing removed
    RemoveFailTmp,
    /// an OPENDIR of a locks/ folder: the server's clock jumps an hour ahead (a listing that took
    /// that long)
    ClockJumpLocks,
    /// an OPENDIR: its last entry answered as the one before it (one name twice, the other left
    /// out)
    DupEntry,
    /// a WRITE: nothing stored, the connection closes instead of the answer
    CutWrite,
    /// a WRITE: SSH_FX_FAILURE, nothing stored, and the connection ends after that answer (the
    /// rest of a pipeline is read and never answered)
    WriteFailCut,
    /// a CLOSE: the connection closes instead of the answer
    CutClose,
    /// an FSTAT: the attributes without the size
    NoFstatSize,
    /// a READ: `slow_in` set, then answered once `slow_hold` is cleared (an operation that keeps
    /// its session busy for as long as the test wants)
    SlowRead,
    /// a READDIR: an empty NAME (no progress)
    EmptyName,
    /// an OPENDIR: "." among its entries twice
    DotTwice,
    /// a READDIR: SSH_FX_NO_SUCH_FILE (after the OPENDIR found the folder)
    ReaddirGone,
    /// a CLOSE: answered with ATTRS where a status is due
    CloseWrongType,
    /// a WRITE: answered with ATTRS where a status is due, nothing stored
    WriteWrongType,
    /// an FSTAT: half the file's size (the size a hint the file has outgrown)
    SmallFstat,
    /// an OPEN: carried out (the file made), the connection closes instead of the answer
    CutOpen,
    /// a MKDIR: answered with the ATTRS of a folder where a status is due, nothing made
    MkdirWrongType,
}

struct Node {
    dir: bool,
    data: Vec<u8>,
    mtime: i64,
}

enum Open {
    File { path: String, write: bool },
    Dir { path: String, entries: Vec<Name>, done: bool },
}

struct Shared {
    /// paths without '/' at either end ("" is the session's folder)
    nodes: Mutex<BTreeMap<String, Node>>,
    clock: Mutex<i64>,
    once: Mutex<Vec<Fault>>,
    sticky: Mutex<Vec<Fault>>,
    posix_rename: AtomicBool,
    fsync: AtomicBool,
    stop: AtomicBool,
    connections: AtomicU32,
    fsyncs: AtomicU32,
    /// the connection closes once the answer now on its way is sent
    close_after: AtomicBool,
    /// (packet, read, write) as limits@openssh.com names them, and enforced (0: none)
    limits: Mutex<(u64, u64, u64)>,
    /// SlowRead: set when the READ came, the answer held while `slow_hold` is set
    slow_in: AtomicBool,
    slow_hold: AtomicBool,
    /// READDIR faults (CutReaddir) only for folders below this path, where set
    readdir_path: Mutex<Option<String>>,
    /// (from, to, gone): when a tmp/ folder is opened next, `from` moved to `to`, `gone` removed
    on_tmp_list: Mutex<Option<(String, String, String)>>,
}

/// the server; stopped when dropped
pub struct SftpSrv {
    pub port: u16,
    st: Arc<Shared>,
}

impl SftpSrv {
    pub fn start() -> Option<SftpSrv> {
        let l = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok()?;
        let port = l.local_addr().ok()?.port;
        let mut nodes = BTreeMap::new();
        nodes.insert(String::new(), Node { dir: true, data: Vec::new(), mtime: 0 });
        let st = Arc::new(Shared {
            nodes: Mutex::new(nodes),
            clock: Mutex::new(0),
            once: Mutex::new(Vec::new()),
            sticky: Mutex::new(Vec::new()),
            posix_rename: AtomicBool::new(true),
            fsync: AtomicBool::new(true),
            stop: AtomicBool::new(false),
            connections: AtomicU32::new(0),
            fsyncs: AtomicU32::new(0),
            close_after: AtomicBool::new(false),
            limits: Mutex::new((256 * 1024, 32 * 1024, 32 * 1024)),
            slow_in: AtomicBool::new(false),
            slow_hold: AtomicBool::new(false),
            readdir_path: Mutex::new(None),
            on_tmp_list: Mutex::new(None),
        });
        let s2 = st.clone();
        plat::thread_spawn(64 * 1024, Box::new(move || {
            while !s2.stop.load(Ordering::SeqCst) {
                let Ok(Some((c, _))) = l.accept_timeout(100) else { continue };
                s2.connections.fetch_add(1, Ordering::SeqCst);
                let s3 = s2.clone();
                let _ = plat::thread_spawn(256 * 1024, Box::new(move || serve(&s3, c)));
            }
        }))?;
        Some(SftpSrv { port, st })
    }

    /// a new connection's stream
    pub fn stream(&self) -> netfs::Result<Box<dyn Stream>> {
        let s = TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, self.port), 5000).map_err(|e| netfs::Error::Connection(format!("{}", e)))?;
        Ok(Box::new(s))
    }

    pub fn fault(&self, f: Fault) {
        self.st.once.lock().push(f);
    }

    pub fn sticky(&self, f: Fault) {
        self.st.sticky.lock().push(f);
    }

    pub fn clear(&self) {
        self.st.once.lock().clear();
        self.st.sticky.lock().clear();
    }

    pub fn faults_used(&self) -> bool {
        self.st.once.lock().is_empty()
    }

    /// whether VERSION names posix-rename@openssh.com / fsync@openssh.com (for new sessions)
    /// SlowRead's answer held (`true`) or let go; whether its READ has come
    pub fn hold_slow(&self, on: bool) {
        self.st.slow_hold.store(on, Ordering::SeqCst);
    }

    pub fn slow_read_in(&self) -> bool {
        self.st.slow_in.load(Ordering::SeqCst)
    }

    /// READDIR faults only for folders below `p` (None: all)
    pub fn set_readdir_path(&self, p: Option<&str>) {
        *self.st.readdir_path.lock() = p.map(String::from);
    }

    /// the limits named by limits@openssh.com and enforced: a READ or WRITE over them, or a
    /// request or answer over the packet limit, is answered with SSH_FX_FAILURE (0: none)
    pub fn set_limits(&self, packet: u64, read: u64, write: u64) {
        *self.st.limits.lock() = (packet, read, write);
    }

    pub fn set_extensions(&self, posix_rename: bool, fsync: bool) {
        self.st.posix_rename.store(posix_rename, Ordering::SeqCst);
        self.st.fsync.store(fsync, Ordering::SeqCst);
    }

    pub fn connections(&self) -> u32 {
        self.st.connections.load(Ordering::SeqCst)
    }

    pub fn fsyncs(&self) -> u32 {
        self.st.fsyncs.load(Ordering::SeqCst)
    }

    /// the next opening of a tmp/ folder first moves `from` to `to` and removes `gone` (a writer
    /// finishing a replacement between a reader's two looks)
    pub fn on_tmp_list(&self, from: &str, to: &str, gone: &str) {
        *self.st.on_tmp_list.lock() = Some((String::from(from), String::from(to), String::from(gone)));
    }

    pub fn set_clock(&self, ahead_s: i64) {
        *self.st.clock.lock() = ahead_s;
    }

    pub fn now(&self) -> i64 {
        now(&self.st)
    }

    pub fn files(&self, under: &str) -> Vec<String> {
        let u = under.trim_matches('/');
        self.st.nodes.lock().iter().filter(|(p, n)| !n.dir && (u.is_empty() || p.starts_with(&format!("{}/", u)))).map(|(p, _)| p.clone()).collect()
    }

    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.st.nodes.lock().get(path.trim_matches('/')).filter(|n| !n.dir).map(|n| n.data.clone())
    }

    pub fn set_file(&self, path: &str, data: &[u8]) {
        let p = path.trim_matches('/');
        let t = self.now();
        let mut nodes = self.st.nodes.lock();
        let parts: Vec<&str> = p.split('/').collect();
        let mut at = String::new();
        for part in &parts[..parts.len().saturating_sub(1)] {
            if !at.is_empty() {
                at.push('/');
            }
            at.push_str(part);
            nodes.entry(at.clone()).or_insert(Node { dir: true, data: Vec::new(), mtime: t });
        }
        nodes.insert(String::from(p), Node { dir: false, data: Vec::from(data), mtime: t });
    }

    pub fn remove(&self, path: &str) {
        self.st.nodes.lock().remove(path.trim_matches('/'));
    }

    /// a file's time, seconds since 1970 by the server's clock
    pub fn set_mtime(&self, path: &str, t: i64) {
        if let Some(n) = self.st.nodes.lock().get_mut(path.trim_matches('/')) {
            n.mtime = t;
        }
    }

    pub fn age(&self, path: &str, secs: i64) {
        let t = self.now() - secs;
        if let Some(n) = self.st.nodes.lock().get_mut(path.trim_matches('/')) {
            n.mtime = t;
        }
    }
}

impl Drop for SftpSrv {
    fn drop(&mut self) {
        self.st.stop.store(true, Ordering::SeqCst);
    }
}

fn now(st: &Shared) -> i64 {
    plat::unix_time_ns().div_euclid(1_000_000_000) + *st.clock.lock()
}

// every lock object gone (somebody took the stale lock meanwhile)
fn lose_locks(st: &Shared) {
    st.nodes.lock().retain(|k, n| n.dir || !k.contains("locks/"));
}

fn fault_for(st: &Shared, wanted: &[Fault]) -> Option<Fault> {
    let mut once = st.once.lock();
    if let Some(i) = once.iter().position(|f| wanted.contains(f)) {
        return Some(once.remove(i));
    }
    st.sticky.lock().iter().copied().find(|f| wanted.contains(f))
}

// a path as the tree keeps it ("./a/b/" -> "a/b", "/" and "." -> "")
fn norm(p: &str) -> String {
    let parts: Vec<&str> = p.split('/').filter(|x| !x.is_empty() && *x != ".").collect();
    parts.join("/")
}

fn parent(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |(d, _)| d)
}

fn attrs(n: &Node) -> Attrs {
    let t = n.mtime.clamp(0, u32::MAX as i64) as u32;
    Attrs { size: Some(n.data.len() as u64), uid_gid: Some((1000, 1000)), perm: Some(if n.dir { 0o040700 } else { 0o100600 }), times: Some((t, t)), ext: Vec::new() }
}

fn status(code: u32) -> Reply {
    Reply::Status { code, message: String::from(codes::name(code)) }
}

fn serve(st: &Shared, s: TcpStream) {
    s.set_timeouts(Some(30_000), Some(30_000));
    let mut framer = Framer::new(proto::MAX_PACKET);
    let mut buf = alloc::vec![0u8; 64 * 1024];
    let mut handles: BTreeMap<Vec<u8>, Open> = BTreeMap::new();
    let mut next_handle = 1u32;
    let mut started = false;
    loop {
        let body = loop {
            match framer.next() {
                Ok(Some(b)) => break b,
                Ok(None) => {}
                Err(_) => return,
            }
            match s.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => framer.push(&buf[..n]),
            }
        };
        if !started {
            if proto::parse_init(&body).is_err() {
                return;
            }
            started = true;
            let mut ext = Vec::new();
            if st.posix_rename.load(Ordering::SeqCst) {
                ext.push((String::from(proto::EXT_POSIX_RENAME), Vec::from(&b"1"[..])));
            }
            if st.fsync.load(Ordering::SeqCst) {
                ext.push((String::from(proto::EXT_FSYNC), Vec::from(&b"1"[..])));
            }
            ext.push((String::from(proto::EXT_LIMITS), Vec::from(&b"1"[..])));
            if s.write_all(&proto::version_packet(3, &ext)).is_err() {
                return;
            }
            continue;
        }
        let Ok((id, req)) = proto::parse_request(&body) else { return };
        let Some(reply) = answer(st, &mut handles, &mut next_handle, &req) else { return };
        let mut out = proto::reply(id, &reply);
        match fault_for(st, &[Fault::BadId, Fault::BigPacket]) {
            Some(Fault::BadId) => out = proto::reply(id.wrapping_add(1000), &reply),
            Some(Fault::BigPacket) => out[..4].copy_from_slice(&((proto::MAX_PACKET + 1) as u32).to_be_bytes()),
            _ => {}
        }
        let last = st.close_after.swap(false, Ordering::SeqCst);
        if s.write_all(&out).is_err() {
            return;
        }
        if last {
            hang_up(&s, &mut buf);
            return;
        }
    }
}

// the connection ended behind an answer that must arrive: no more is sent, and what the client
// still sends (the rest of its pipeline) is read and thrown away until it closes too, or sends
// nothing for 2 s.  A socket closed with bytes unread resets the connection, and on Windows the
// client then loses what it received and has not read yet -- the answer
fn hang_up(s: &TcpStream, buf: &mut [u8]) {
    let _ = s.shutdown_write();
    s.set_timeouts(Some(2_000), Some(2_000));
    while s.read(buf).is_ok_and(|n| n > 0) {}
}

// the answer to a request; None: the connection closes
fn answer(st: &Shared, handles: &mut BTreeMap<Vec<u8>, Open>, next: &mut u32, req: &Request) -> Option<Reply> {
    let t = now(st);
    let mut new_handle = |o: Open, handles: &mut BTreeMap<Vec<u8>, Open>| {
        let h = format!("h{}", *next).into_bytes();
        *next += 1;
        handles.insert(h.clone(), o);
        Reply::Handle(h)
    };
    Some(match req {
        Request::Open { path, flags, .. } => {
            let p = norm(path);
            let mut nodes = st.nodes.lock();
            let exists = nodes.get(&p).map(|n| n.dir);
            // (carried out, its answer lost: the file made, the connection closed)
            if exists.is_none() && flags & open::CREAT != 0 && nodes.get(parent(&p)).is_some_and(|n| n.dir) && fault_for(st, &[Fault::CutOpen]).is_some() {
                nodes.insert(p, Node { dir: false, data: Vec::new(), mtime: t });
                return None;
            }
            match exists {
                Some(true) => status(codes::FAILURE),
                Some(false) if flags & open::CREAT != 0 && flags & open::EXCL != 0 => status(codes::FAILURE),
                None if flags & open::CREAT == 0 => status(codes::NO_SUCH_FILE),
                _ => {
                    if !nodes.get(parent(&p)).is_some_and(|n| n.dir) {
                        return Some(status(codes::NO_SUCH_FILE));
                    }
                    if exists.is_none() || flags & open::TRUNC != 0 {
                        nodes.insert(p.clone(), Node { dir: false, data: Vec::new(), mtime: t });
                    }
                    drop(nodes);
                    new_handle(Open::File { path: p, write: flags & open::WRITE != 0 }, handles)
                }
            }
        }
        Request::Close { handle } => {
            match fault_for(st, &[Fault::CutClose, Fault::CloseWrongType]) {
                Some(Fault::CutClose) => return None,
                Some(Fault::CloseWrongType) => {
                    handles.remove(handle);
                    return Some(Reply::Attrs(Attrs::default()));
                }
                _ => {}
            }
            match handles.remove(handle) {
                Some(_) => status(codes::OK),
                None => status(codes::FAILURE),
            }
        }
        Request::Read { handle, off, len } => {
            let Some(Open::File { path, .. }) = handles.get(handle) else { return Some(status(codes::FAILURE)) };
            let (packet, rmax, _) = *st.limits.lock();
            if (rmax > 0 && *len as u64 > rmax) || (packet > 0 && 13 + *len as u64 > packet) {
                return Some(status(codes::FAILURE));
            }
            match fault_for(st, &[Fault::CutRead, Fault::ShortRead, Fault::LongData, Fault::SlowRead]) {
                Some(Fault::CutRead) => return None,
                Some(Fault::SlowRead) => {
                    st.slow_in.store(true, Ordering::SeqCst);
                    while st.slow_hold.load(Ordering::SeqCst) {
                        plat::sleep_ms(5);
                    }
                    let nodes = st.nodes.lock();
                    let Some(n) = nodes.get(path) else { return Some(status(codes::NO_SUCH_FILE)) };
                    let o = (*off as usize).min(n.data.len());
                    let e = (o + *len as usize).min(n.data.len());
                    if o >= n.data.len() { status(codes::EOF) } else { Reply::Data(Vec::from(&n.data[o..e])) }
                }
                f => {
                    let nodes = st.nodes.lock();
                    let Some(n) = nodes.get(path) else { return Some(status(codes::NO_SUCH_FILE)) };
                    let off = *off as usize;
                    if off >= n.data.len() {
                        return Some(status(codes::EOF));
                    }
                    let mut len = (*len as usize).min(n.data.len() - off);
                    if f == Some(Fault::ShortRead) {
                        len = (len / 2).max(1);
                    }
                    let mut d = Vec::from(&n.data[off..off + len]);
                    if f == Some(Fault::LongData) {
                        d.extend_from_slice(b"extra");
                        d.extend_from_slice(&[0u8; 70_000]);
                    }
                    Reply::Data(d)
                }
            }
        }
        Request::Write { handle, off, data } => {
            let Some(Open::File { path, write: true }) = handles.get(handle) else { return Some(status(codes::PERMISSION_DENIED)) };
            let (packet, _, wmax) = *st.limits.lock();
            if (wmax > 0 && data.len() as u64 > wmax) || (packet > 0 && 21 + (handle.len() + data.len()) as u64 > packet) {
                return Some(status(codes::FAILURE));
            }
            // (a lock object's WRITE takes no fault: it is left for the file the check means)
            let f = if path.contains("locks/") { None } else { fault_for(st, &[Fault::WriteFail, Fault::ShortStore, Fault::CutWrite, Fault::WriteFailCut, Fault::WriteWrongType]) };
            if f == Some(Fault::WriteFail) {
                return Some(status(codes::FAILURE));
            }
            if f == Some(Fault::WriteWrongType) {
                return Some(Reply::Attrs(Attrs::default()));
            }
            if f == Some(Fault::CutWrite) {
                return None;
            }
            if f == Some(Fault::WriteFailCut) {
                st.close_after.store(true, Ordering::SeqCst);
                return Some(status(codes::FAILURE));
            }
            let mut nodes = st.nodes.lock();
            let Some(n) = nodes.get_mut(path) else { return Some(status(codes::NO_SUCH_FILE)) };
            let data = if f == Some(Fault::ShortStore) { &data[..data.len() / 2] } else { &data[..] };
            let off = *off as usize;
            if n.data.len() < off + data.len() {
                n.data.resize(off + data.len(), 0);
            }
            n.data[off..off + data.len()].copy_from_slice(data);
            n.mtime = t;
            status(codes::OK)
        }
        Request::Fstat(handle) => match handles.get(handle) {
            Some(Open::File { path, .. }) => match st.nodes.lock().get(path) {
                Some(n) if fault_for(st, &[Fault::NoFstatSize]).is_some() => Reply::Attrs(Attrs { size: None, ..attrs(n) }),
                Some(n) if fault_for(st, &[Fault::SmallFstat]).is_some() => Reply::Attrs(Attrs { size: Some(n.data.len() as u64 / 2), ..attrs(n) }),
                Some(n) => Reply::Attrs(attrs(n)),
                None => status(codes::NO_SUCH_FILE),
            },
            _ => status(codes::FAILURE),
        },
        Request::Stat(path) | Request::Lstat(path) => match st.nodes.lock().get(&norm(path)) {
            Some(n) => Reply::Attrs(attrs(n)),
            None => status(codes::NO_SUCH_FILE),
        },
        Request::Setstat { .. } | Request::Fsetstat { .. } => status(codes::OK),
        Request::Opendir(path) => {
            let p = norm(path);
            if p == "tmp" || p.ends_with("/tmp") {
                if let Some((from, to, gone)) = st.on_tmp_list.lock().take() {
                    let mut nodes = st.nodes.lock();
                    nodes.remove(&gone);
                    if let Some(n) = nodes.remove(&from) {
                        nodes.insert(to, n);
                    }
                }
            }
            if (p == "locks" || p.ends_with("/locks")) && fault_for(st, &[Fault::ClockJumpLocks]).is_some() {
                *st.clock.lock() += 3600;
            }
            let nodes = st.nodes.lock();
            if !nodes.get(&p).is_some_and(|n| n.dir) {
                return Some(status(codes::NO_SUCH_FILE));
            }
            let sub = if p.is_empty() { String::new() } else { format!("{}/", p) };
            let mut entries = alloc::vec![Name { name: String::from("."), long: String::new(), attrs: attrs(&nodes[&p]) }];
            if fault_for(st, &[Fault::DotTwice]).is_some() {
                entries.push(entries[0].clone());
            }
            for (k, n) in nodes.range(sub.clone()..) {
                let Some(rest) = k.strip_prefix(&sub) else { break };
                if rest.is_empty() || rest.contains('/') {
                    continue;
                }
                entries.push(Name { name: String::from(rest), long: String::from(rest), attrs: attrs(n) });
            }
            drop(nodes);
            if entries.len() >= 3 && fault_for(st, &[Fault::DupEntry]).is_some() {
                let n = entries.len();
                entries[n - 1] = entries[n - 2].clone();
            }
            new_handle(Open::Dir { path: p.clone(), entries, done: false }, handles)
        }
        Request::Readdir(handle) => {
            // (READDIR faults only below the path set, where one is)
            let here = match (handles.get(handle), st.readdir_path.lock().as_deref()) {
                (Some(Open::Dir { path, .. }), Some(fp)) => path.starts_with(fp),
                _ => true,
            };
            let f = if here { fault_for(st, &[Fault::CutReaddir, Fault::EmptyName, Fault::ReaddirGone]) } else { None };
            match f {
                Some(Fault::CutReaddir) => return None,
                Some(Fault::EmptyName) => return Some(Reply::Name(Vec::new())),
                Some(Fault::ReaddirGone) => return Some(status(codes::NO_SUCH_FILE)),
                _ => {}
            }
            match handles.get_mut(handle) {
                Some(Open::Dir { entries, done, .. }) => {
                    if *done || entries.is_empty() {
                        *done = true;
                        status(codes::EOF)
                    } else {
                        // three at a time, so a listing takes several answers
                        let n = entries.len().min(3);
                        let mut names: Vec<Name> = entries.drain(..n).collect();
                        if fault_for(st, &[Fault::NoDirTimes]).is_some() {
                            for nm in &mut names {
                                nm.attrs.times = None;
                            }
                        }
                        Reply::Name(names)
                    }
                }
                _ => status(codes::FAILURE),
            }
        }
        Request::Remove(path) => {
            let p = norm(path);
            if !p.contains("locks/") && !p.contains("tmp/clock.") && fault_for(st, &[Fault::RemoveLost]).is_some() {
                lose_locks(st);
                return None;
            }
            if p.contains("tmp/") && !p.contains("tmp/clock.") && fault_for(st, &[Fault::RemoveFailTmp]).is_some() {
                return Some(status(codes::FAILURE));
            }
            let mut nodes = st.nodes.lock();
            match nodes.get(&p) {
                Some(n) if !n.dir => {
                    nodes.remove(&p);
                    status(codes::OK)
                }
                Some(_) => status(codes::FAILURE),
                None => status(codes::NO_SUCH_FILE),
            }
        }
        Request::Mkdir { path, .. } => {
            let p = norm(path);
            let mut nodes = st.nodes.lock();
            if let (Some(n), Some(_)) = (nodes.get(&p), fault_for(st, &[Fault::MkdirWrongType])) {
                return Some(Reply::Attrs(attrs(n)));
            }
            if nodes.contains_key(&p) {
                return Some(status(codes::FAILURE));
            }
            if !nodes.get(parent(&p)).is_some_and(|n| n.dir) {
                return Some(status(codes::NO_SUCH_FILE));
            }
            nodes.insert(p, Node { dir: true, data: Vec::new(), mtime: t });
            status(codes::OK)
        }
        Request::Rmdir(path) => {
            let p = norm(path);
            let mut nodes = st.nodes.lock();
            let sub = format!("{}/", p);
            if nodes.keys().any(|k| k.starts_with(&sub)) {
                return Some(status(codes::FAILURE));
            }
            match nodes.remove(&p) {
                Some(_) => status(codes::OK),
                None => status(codes::NO_SUCH_FILE),
            }
        }
        Request::Realpath(path) => Reply::Name(alloc::vec![Name { name: format!("/{}", norm(path)), long: String::new(), attrs: Attrs::default() }]),
        Request::Rename { from, to } => {
            if fault_for(st, &[Fault::DropRename]).is_some() {
                return None;
            }
            match fault_for(st, &[Fault::RenamePass, Fault::RenameFail, Fault::RenameLost]) {
                Some(Fault::RenameFail) => return Some(status(codes::FAILURE)),
                Some(Fault::RenameLost) => {
                    lose_locks(st);
                    return None;
                }
                _ => {}
            }
            let r = rename(st, &norm(from), &norm(to), false);
            if fault_for(st, &[Fault::RenameDone]).is_some() {
                return None;
            }
            r
        }
        Request::Extended { name, data } => match name.as_str() {
            proto::EXT_POSIX_RENAME if st.posix_rename.load(Ordering::SeqCst) => match proto::parse_ext_paths(data) {
                Ok((a, b)) => {
                    if fault_for(st, &[Fault::RenameLost]).is_some() {
                        lose_locks(st);
                        return None;
                    }
                    let r = rename(st, &norm(&a), &norm(&b), true);
                    if fault_for(st, &[Fault::RenameDone]).is_some() {
                        return None;
                    }
                    r
                }
                Err(_) => status(codes::BAD_MESSAGE),
            },
            proto::EXT_FSYNC if st.fsync.load(Ordering::SeqCst) => match proto::parse_ext_handle(data).ok().and_then(|h| handles.get(&h).map(|_| ())) {
                Some(()) => {
                    st.fsyncs.fetch_add(1, Ordering::SeqCst);
                    status(codes::OK)
                }
                None => status(codes::FAILURE),
            },
            proto::EXT_LIMITS => {
                let (p, r, w) = *st.limits.lock();
                Reply::Extended(proto::ext_limits((p, r, w, 64)))
            }
            _ => status(codes::OP_UNSUPPORTED),
        },
    })
}

fn rename(st: &Shared, from: &str, to: &str, replace: bool) -> Reply {
    let mut nodes = st.nodes.lock();
    if !nodes.contains_key(from) {
        return status(codes::NO_SUCH_FILE);
    }
    if !nodes.get(parent(to)).is_some_and(|n| n.dir) {
        return status(codes::NO_SUCH_FILE);
    }
    if nodes.contains_key(to) && !replace {
        return status(codes::FAILURE);
    }
    if nodes.get(to).is_some_and(|n| n.dir) {
        return status(codes::FAILURE);
    }
    let Some(n) = nodes.remove(from) else { return status(codes::NO_SUCH_FILE) };
    nodes.insert(String::from(to), n);
    status(codes::OK)
}
