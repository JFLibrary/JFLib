// sftp -- an SFTP client (version 3, what OpenSSH's sftp-server speaks) over any netio::Stream:
// the channel of an SSH session (netio::ssh::Client::session) or a test's socket
//
//   Sftp::new(stream) / Sftp::connect(connector)   one session; or sessions from a connector,
//                                    made again when a connection breaks (Retry)
//   .with_retry(Retry) / .with_timeout(ms) / .with_window(n)
//   sftp.extensions() / has(name)    what the server named in VERSION
//   sftp.stat(path) -> Option<Attrs>
//   sftp.read_file(path) -> Option<bytes>        sftp.read_range(path, off, len)
//   sftp.write_file(path, data, Write { exclusive, fsync }) -> synced
//   sftp.write_file_if(.., go)       tried again after a broken connection only while go() says so
//                                    -- an exclusive write not once its OPEN is sent (it may
//                                    have made the file: the connection's error, the caller
//                                    takes a new name); new sessions before that follow Retry
//   sftp.list(dir) -> Vec<Name>      (without "." and ".."; NotFound)
//   sftp.mkdir(path) -> bool         false: a folder is there already
//   sftp.remove(path) / rmdir(path)  one that is not there is fine
//   sftp.remove_if(path, go)         tried again after a broken connection only while go() says so
//   sftp.rename(from, to, replace)   replace: posix-rename@openssh.com (rename(2), atomic);
//                                    without: the protocol's RENAME, which refuses a target;
//                                    not tried again after a broken connection (sftp.retry())
//   sftp.realpath(path)
//   proto                            the protocol without I/O (both sides)
//
// Reads and writes keep `window` requests in flight (16 of up to 64 KiB, less where the server
// names smaller limits with limits@openssh.com).  A READ may answer fewer bytes than asked
// without being at the end: the rest is asked for again; data after an EOF, more data than
// asked, an answer to no request, a packet over proto::MAX_PACKET are protocol errors.  A
// write is checked: the file's size afterwards must be the bytes written, and CLOSE must
// succeed (a server reports a failed write there too).  Statuses: NO_SUCH_FILE is NotFound,
// PERMISSION_DENIED Denied, the others Server { status: the code, code: its name, message }.
//
// One operation at a time per Sftp (a Mutex; threads wait for each other).  A connection that
// breaks (the stream ends or a read waits longer than the timeout) is Error::Connection; with a
// connector the operation is tried again on a new session, as Retry says -- every operation but
// rename, which is not idempotent: tried again after one the server did carry out (its answer
// lost), it would find its source gone (NotFound), so it is the caller's to try again
// (Sftp::retry); and an exclusive write once its OPEN is sent (that OPEN may have made the file,
// and a second one with EXCL would be refused by it: the caller takes a new name).  New sessions
// that could not be made before an operation went out follow Retry for every one.  A protocol error ends the session too, without a second try.

pub mod proto;

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use netio::Stream;
use plat::sync::Mutex;

use self::proto::{codes, open, Attrs, Framer, Name, Reply, Request};
use crate::{protocol, Error, Result, Retry};

/// makes the stream of a new session (an SSH channel with sftp-server on it)
pub type Connector = Box<dyn Fn() -> Result<Box<dyn Stream>> + Send + Sync>;

/// how write_file writes
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Write {
    /// refuse a file that is there (OPEN with EXCL)
    pub exclusive: bool,
    /// fsync@openssh.com before CLOSE, where the server has it
    pub fsync: bool,
}

/// the largest READ / WRITE asked for (the server's limits may be smaller)
const CHUNK: u64 = 64 * 1024;
/// entries of a folder at most
const MAX_ENTRIES: usize = 10_000_000;
/// a file read whole at most
const MAX_FILE: u64 = 4 << 30;

fn conn(e: impl core::fmt::Display) -> Error {
    Error::Connection(format!("{}", e))
}

fn status_err(code: u32, message: &str) -> Error {
    match code {
        codes::NO_SUCH_FILE => Error::NotFound,
        codes::PERMISSION_DENIED => Error::Denied(format!("{} {}", codes::name(code), message)),
        _ => Error::Server { status: code.min(u16::MAX as u32) as u16, code: String::from(codes::name(code)), message: String::from(message) },
    }
}

fn status_ok(r: Reply) -> Result<()> {
    match r {
        Reply::Status { code: codes::OK, .. } => Ok(()),
        Reply::Status { code, message } => Err(status_err(code, &message)),
        _ => protocol("SFTP: another answer where a status was due"),
    }
}

struct Session {
    stream: Box<dyn Stream>,
    framer: Framer,
    next: u32,
    /// ids sent and not answered yet
    pending: BTreeSet<u32>,
    /// answers that came before they were waited for
    early: BTreeMap<u32, Reply>,
    ext: Vec<(String, Vec<u8>)>,
    read_len: u64,
    write_len: u64,
    window: usize,
    /// the server's packet limit (limits@openssh.com; 0: none named): a WRITE's data and a
    /// READ's answer must fit in it with their headers
    packet_max: u64,
    /// the stream broke or an answer broke the protocol (also in a CLOSE or while a pipeline
    /// drained, behind another error): op_with drops the session after this operation
    broken: bool,
}

impl Session {
    fn start(stream: Box<dyn Stream>, timeout_ms: u32, window: usize) -> Result<Session> {
        stream.set_timeouts(Some(timeout_ms), Some(timeout_ms));
        stream.write_all(&proto::init(proto::VERSION)).map_err(conn)?;
        let mut s = Session { stream, framer: Framer::new(proto::MAX_PACKET), next: 1, pending: BTreeSet::new(), early: BTreeMap::new(), ext: Vec::new(), read_len: CHUNK, write_len: CHUNK, window: window.max(1), packet_max: 0, broken: false };
        let (v, ext) = proto::parse_version(&s.packet()?)?;
        if v < proto::VERSION {
            return Err(Error::Protocol(format!("SFTP: the server speaks version {}", v)));
        }
        s.ext = ext;
        if s.has(proto::EXT_LIMITS) {
            if let Reply::Extended(d) = s.call(Request::Extended { name: String::from(proto::EXT_LIMITS), data: Vec::new() })? {
                let (packet, read, write, _) = proto::parse_limits(&d)?;
                // (0: no limit named; every other limit is kept, never raised -- a server that
                // enforces it would refuse more; the packet limit is applied per request, as a
                // WRITE's header holds its handle)
                if read > 0 {
                    s.read_len = s.read_len.min(read);
                }
                if write > 0 {
                    s.write_len = s.write_len.min(write);
                }
                s.packet_max = packet;
            }
        }
        Ok(s)
    }

    fn has(&self, name: &str) -> bool {
        self.ext.iter().any(|(n, _)| n == name)
    }

    // the next whole packet from the stream
    fn packet(&mut self) -> Result<Vec<u8>> {
        let mut buf = alloc::vec![0u8; 64 * 1024];
        loop {
            if let Some(b) = self.framer.next()? {
                return Ok(b);
            }
            match self.stream.read(&mut buf) {
                Ok(0) => return Err(Error::Connection(String::from("the SFTP server ended the session"))),
                Ok(n) => self.framer.push(&buf[..n]),
                Err(e) => return Err(conn(e)),
            }
        }
    }

    fn send(&mut self, r: &Request) -> Result<u32> {
        let id = self.next;
        self.next = self.next.wrapping_add(1).max(1);
        if let Err(e) = self.stream.write_all(&proto::request(id, r)) {
            self.broken = true;
            return Err(conn(e));
        }
        self.pending.insert(id);
        Ok(id)
    }

    fn wait(&mut self, id: u32) -> Result<Reply> {
        if let Some(r) = self.early.remove(&id) {
            return Ok(r);
        }
        loop {
            let (rid, rep) = match self.packet().and_then(|p| proto::parse_reply(&p)) {
                Ok(x) => x,
                Err(e) => {
                    self.broken = true;
                    return Err(e);
                }
            };
            if !self.pending.remove(&rid) {
                self.broken = true;
                return protocol("SFTP: an answer to no request");
            }
            if rid == id {
                return Ok(rep);
            }
            self.early.insert(rid, rep);
        }
    }

    fn call(&mut self, r: Request) -> Result<Reply> {
        let id = self.send(&r)?;
        self.wait(id)
    }

    // the answers still due (after an error in the middle of a pipeline), thrown away; a stream
    // that breaks or an answer that breaks the protocol on the way marks the session broken
    // (op_with drops it after the operation, whose first error stays its answer)
    // (each id with what its request asks for: Some(n) a READ of n bytes -- DATA of 1..=n bytes
    // or a status -- None a status alone; another answer breaks the protocol, and the session)
    fn drain(&mut self, ids: impl Iterator<Item = (u32, Option<u64>)>) -> Result<()> {
        for (id, read) in ids {
            let rep = self.wait(id)?;
            let fits = match (&rep, read) {
                (Reply::Status { .. }, _) => true,
                (Reply::Data(d), Some(n)) => !d.is_empty() && d.len() as u64 <= n,
                _ => false,
            };
            if !fits {
                self.broken = true;
                return protocol("SFTP: an answer of another kind than its request, in a pipeline drained");
            }
        }
        Ok(())
    }

    fn open(&mut self, path: &str, flags: u32, attrs: Attrs) -> Result<Vec<u8>> {
        match self.call(Request::Open { path: String::from(path), flags, attrs })? {
            Reply::Handle(h) => Ok(h),
            r => status_ok(r).and_then(|_| protocol("SFTP: OPEN without a handle")),
        }
    }

    fn close(&mut self, handle: Vec<u8>) -> Result<()> {
        let r = self.call(Request::Close { handle })?;
        // (another answer than a status breaks the protocol: the session is not kept, also where
        // this error stays behind another one)
        let r = status_ok(r);
        if matches!(r, Err(Error::Protocol(_))) {
            self.broken = true;
        }
        r
    }

    fn fstat(&mut self, handle: &[u8]) -> Result<Attrs> {
        match self.call(Request::Fstat(Vec::from(handle)))? {
            Reply::Attrs(a) => Ok(a),
            r => status_ok(r).and_then(|_| protocol("SFTP: FSTAT without attributes")),
        }
    }

    // `len` bytes from `off` (fewer where the file ends), READs in flight
    fn read_at(&mut self, handle: &[u8], off: u64, len: u64) -> Result<Vec<u8>> {
        let end = off.saturating_add(len);
        let mut next = off;
        let mut inflight: VecDeque<(u32, u64, u64)> = VecDeque::new();
        let mut got: BTreeMap<u64, Vec<u8>> = BTreeMap::new();
        let mut eof: Option<u64> = None;
        loop {
            while inflight.len() < self.window && next < end && eof.is_none() {
                // (the answer's DATA must fit in a packet: type, id and the length before it)
                let room = if self.packet_max > 0 { self.packet_max.saturating_sub(13) } else { u64::MAX };
                if room == 0 {
                    return protocol("SFTP: the server's packet limit leaves no room for a READ's data");
                }
                let n = self.read_len.min(room).min(end - next);
                let id = self.send(&Request::Read { handle: Vec::from(handle), off: next, len: n as u32 })?;
                inflight.push_back((id, next, n));
                next += n;
            }
            let Some((id, o, n)) = inflight.pop_front() else { break };
            let r = self.wait(id);
            let r = match r {
                Ok(Reply::Data(d)) if d.len() as u64 > n => Err(Error::Protocol(String::from("SFTP: more data than asked for"))),
                Ok(Reply::Data(d)) => {
                    let k = d.len() as u64;
                    if k == 0 {
                        Err(Error::Protocol(String::from("SFTP: an empty DATA")))
                    } else {
                        if k < n {
                            // a short read that is not the end: the rest again
                            match self.send(&Request::Read { handle: Vec::from(handle), off: o + k, len: (n - k) as u32 }) {
                                Ok(id2) => inflight.push_back((id2, o + k, n - k)),
                                Err(e) => return Err(e),
                            }
                        }
                        got.insert(o, d);
                        Ok(())
                    }
                }
                Ok(Reply::Status { code: codes::EOF, .. }) => {
                    eof = Some(eof.map_or(o, |e| e.min(o)));
                    Ok(())
                }
                Ok(r) => status_ok(r).and_then(|_| protocol("SFTP: READ answered with OK")),
                Err(e) => Err(e),
            };
            if let Err(e) = r {
                if !matches!(e, Error::Connection(_) | Error::Protocol(_)) {
                    // (a drain that breaks marks the session broken -- op_with drops it -- and the
                    // first error stays the answer)
                    let _ = self.drain(inflight.iter().map(|x| (x.0, Some(x.2))).collect::<Vec<_>>().into_iter());
                }
                return Err(e);
            }
        }
        let mut out = Vec::new();
        let mut pos = off;
        for (o, d) in got {
            if eof.is_some_and(|e| o >= e) {
                return protocol("SFTP: data after the end of the file");
            }
            if o != pos {
                return protocol("SFTP: a gap in the data read");
            }
            pos += d.len() as u64;
            out.extend_from_slice(&d);
        }
        Ok(out)
    }

    // the bytes at `off`, WRITEs in flight, each answered with OK
    fn write_at(&mut self, handle: &[u8], data: &[u8]) -> Result<()> {
        let mut pos = 0usize;
        let mut inflight: VecDeque<u32> = VecDeque::new();
        loop {
            while inflight.len() < self.window && pos < data.len() {
                // (the request must fit in a packet: type, id, the handle, offset and length)
                let room = if self.packet_max > 0 { self.packet_max.saturating_sub(21 + handle.len() as u64) } else { u64::MAX };
                if room == 0 {
                    return protocol("SFTP: the server's packet limit leaves no room for a WRITE's data");
                }
                let n = (self.write_len.min(room) as usize).min(data.len() - pos);
                let id = self.send(&Request::Write { handle: Vec::from(handle), off: pos as u64, data: Vec::from(&data[pos..pos + n]) })?;
                inflight.push_back(id);
                pos += n;
            }
            let Some(id) = inflight.pop_front() else { return Ok(()) };
            if let Err(e) = self.wait(id).and_then(status_ok) {
                if !matches!(e, Error::Connection(_) | Error::Protocol(_)) {
                    // (as in read_at: the first error stays the answer, a broken session is dropped)
                    let _ = self.drain(inflight.iter().map(|id| (*id, None)).collect::<Vec<_>>().into_iter());
                }
                return Err(e);
            }
        }
    }
}

/// an SFTP client: one session, or sessions from a connector
pub struct Sftp {
    connect: Option<Connector>,
    s: Mutex<Option<Session>>,
    retry: Retry,
    timeout_ms: u32,
    window: usize,
}

impl Sftp {
    /// a session over `stream` (its INIT and VERSION now); no second session when it breaks
    pub fn new(stream: Box<dyn Stream>) -> Result<Sftp> {
        let s = Session::start(stream, 30_000, 16)?;
        Ok(Sftp { connect: None, s: Mutex::new(Some(s)), retry: Retry::default(), timeout_ms: 30_000, window: 16 })
    }

    /// sessions from `connect`: the first now, another one whenever a connection broke
    pub fn connect(connect: Connector) -> Result<Sftp> {
        let s = Session::start(connect()?, 30_000, 16)?;
        Ok(Sftp { connect: Some(connect), s: Mutex::new(Some(s)), retry: Retry::default(), timeout_ms: 30_000, window: 16 })
    }

    /// the tries of this client (for a caller that tries a rename again itself)
    pub fn retry(&self) -> Retry {
        self.retry
    }

    /// tries of an operation whose connection broke (with a connector)
    pub fn with_retry(mut self, r: Retry) -> Sftp {
        self.retry = r;
        self
    }

    /// the longest a read or write of the stream waits (30 s); for the sessions made from here on
    /// and the one there is
    pub fn with_timeout(mut self, ms: u32) -> Sftp {
        self.timeout_ms = ms;
        if let Some(s) = self.s.get_mut().as_ref() {
            s.stream.set_timeouts(Some(ms), Some(ms));
        }
        self
    }

    /// READs and WRITEs in flight (16)
    pub fn with_window(mut self, n: usize) -> Sftp {
        self.window = n.max(1);
        if let Some(s) = self.s.get_mut().as_mut() {
            s.window = n.max(1);
        }
        self
    }

    // an operation on the session, on a new one after a broken connection
    fn op<T>(&self, f: impl FnMut(&mut Session) -> Result<T>) -> Result<T> {
        self.op_with(&|| true, &|| true, f)
    }

    // `again`: whether an operation cut off by a broken connection is tried again in a new
    // session, asked when it broke (not for one that is not idempotent: rename; not for an
    // exclusive write whose file is made).  `go` is asked before every try, once
    // its session is there (after new sessions that could not be made, or a slow handshake) and
    // with nothing held -- `go` may use this client itself (cas renews a lock object through
    // it) -- and the session is taken right after it: one busy with another caller's operation
    // is waited for and `go` asked again, so no try goes out on an answer of `go` grown old.
    // Stopped before the first try, the error before after a failed one.  A session that broke
    // in an operation (also behind another error: a CLOSE, a pipeline drained) is dropped.
    fn op_with<T>(&self, again: &dyn Fn() -> bool, go: &dyn Fn() -> bool, mut f: impl FnMut(&mut Session) -> Result<T>) -> Result<T> {
        let mut tries = 0;
        let mut last: Option<Error> = None;
        loop {
            tries += 1;
            {
                let mut g = self.s.lock();
                if g.is_none() {
                    let Some(c) = &self.connect else { return Err(Error::Connection(String::from("the SFTP session has ended"))) };
                    match c().and_then(|st| Session::start(st, self.timeout_ms, self.window)) {
                        Ok(s) => *g = Some(s),
                        Err(e) => {
                            if matches!(e, Error::Connection(_)) && tries < self.retry.attempts {
                                drop(g);
                                plat::sleep_ms(self.retry.wait_ms(tries));
                                last = Some(e);
                                continue;
                            }
                            return Err(e);
                        }
                    }
                }
            }
            if !go() {
                return Err(last.unwrap_or(Error::Stopped));
            }
            let Some(mut g) = self.s.try_lock() else {
                // (busy: waited for at the top, `go` asked again -- not counted as a try)
                tries -= 1;
                plat::sleep_ms(1);
                continue;
            };
            let Some(s) = g.as_mut() else {
                tries -= 1;
                continue;
            };
            let r = f(s);
            if g.as_ref().is_some_and(|s| s.broken) {
                *g = None;
            }
            match r {
                Err(e @ Error::Connection(_)) => {
                    *g = None;
                    if again() && self.connect.is_some() && tries < self.retry.attempts {
                        drop(g);
                        plat::sleep_ms(self.retry.wait_ms(tries));
                        last = Some(e);
                        continue;
                    }
                    return Err(e);
                }
                Err(e @ Error::Protocol(_)) => {
                    *g = None;
                    return Err(e);
                }
                r => return r,
            }
        }
    }

    /// the extensions the server named
    pub fn extensions(&self) -> Result<Vec<String>> {
        self.op(|s| Ok(s.ext.iter().map(|(n, _)| n.clone()).collect()))
    }

    pub fn has(&self, name: &str) -> Result<bool> {
        self.op(|s| Ok(s.has(name)))
    }

    /// a file's or folder's attributes (following a link); None when it is not there
    pub fn stat(&self, path: &str) -> Result<Option<Attrs>> {
        self.op(|s| match s.call(Request::Stat(String::from(path)))? {
            Reply::Attrs(a) => Ok(Some(a)),
            r => match status_ok(r) {
                Err(Error::NotFound) => Ok(None),
                Err(e) => Err(e),
                Ok(()) => protocol("SFTP: STAT without attributes"),
            },
        })
    }

    /// a whole file; None when it is not there
    pub fn read_file(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.op(|s| {
            let h = match s.open(path, open::READ, Attrs::default()) {
                Ok(h) => h,
                Err(Error::NotFound) => return Ok(None),
                Err(e) => return Err(e),
            };
            let r = (|| {
                // (the size FSTAT names is a hint: the file is read to its end, a READ that comes
                // back short or empty -- one that grew since is never cut off and taken for whole)
                let mut out = match s.fstat(&h)?.size {
                    Some(n) if n > MAX_FILE => return Err(Error::Protocol(format!("SFTP: a file of {} bytes to read whole", n))),
                    Some(n) => s.read_at(&h, 0, n)?,
                    None => Vec::new(),
                };
                loop {
                    let part = s.read_at(&h, out.len() as u64, 1 << 20)?;
                    // (over the limit: refused as a file of a size named over it is, before
                    // anything more is kept; one of exactly MAX_FILE bytes ends with an empty read)
                    if (out.len() + part.len()) as u64 > MAX_FILE {
                        return Err(Error::Protocol(format!("SFTP: a file of more than {} bytes to read whole", MAX_FILE)));
                    }
                    let done = part.len() < 1 << 20;
                    out.extend_from_slice(&part);
                    if done {
                        return Ok(out);
                    }
                }
            })();
            match r {
                Ok(b) => s.close(h).map(|_| Some(b)),
                Err(e @ (Error::Connection(_) | Error::Protocol(_))) => Err(e),
                Err(e) => {
                    let _ = s.close(h);
                    Err(e)
                }
            }
        })
    }

    /// `len` bytes from `off`, fewer only where the file ends; NotFound when it is not there
    pub fn read_range(&self, path: &str, off: u64, len: usize) -> Result<Vec<u8>> {
        self.op(|s| {
            let h = s.open(path, open::READ, Attrs::default())?;
            match s.read_at(&h, off, len as u64) {
                Ok(b) => s.close(h).map(|_| b),
                Err(e @ (Error::Connection(_) | Error::Protocol(_))) => Err(e),
                Err(e) => {
                    let _ = s.close(h);
                    Err(e)
                }
            }
        })
    }

    /// Write a file (made or emptied first; `exclusive`: refused when it is there) -> whether it
    /// was synced (fsync@openssh.com asked for and offered).  Its size afterwards must be the
    /// bytes written, and CLOSE must succeed.  An exclusive write is not tried again after a
    /// connection that broke once its OPEN was sent, whatever Retry allows: the OPEN may have made
    /// the file (also where the answer was lost), and whose file the name holds then cannot be
    /// told -- the connection's error is the answer, and a caller that tries again takes a new
    /// name.  New sessions that could not be made before the OPEN follow Retry as for any call.
    pub fn write_file(&self, path: &str, data: &[u8], how: Write) -> Result<bool> {
        self.write_file_if(path, data, how, &|| true)
    }

    /// write_file, asking `go` before every try, the first too (Stopped before the first), and
    /// before it is tried again after a broken connection (the connection's error then; a renewal
    /// of a lock object: not after lost_ms)
    pub fn write_file_if(&self, path: &str, data: &[u8], how: Write, go: &dyn Fn() -> bool) -> Result<bool> {
        // (an exclusive write is not tried again once its OPEN is sent: the OPEN may have made the
        // file, its answer lost or not -- with EXCL a second OPEN would be refused by that file,
        // and without it the name may by then be another's file, which SFTP cannot tell apart;
        // the connection's error goes to the caller, which chooses a new name)
        self.op_with(&|| !how.exclusive, go, |s| {
            let flags = open::WRITE | open::CREAT | open::TRUNC | if how.exclusive { open::EXCL } else { 0 };
            let h = s.open(path, flags, Attrs { perm: Some(0o600), ..Attrs::default() })?;
            let r = (|| {
                s.write_at(&h, data)?;
                let synced = how.fsync && s.has(proto::EXT_FSYNC);
                if synced {
                    status_ok(s.call(Request::Extended { name: String::from(proto::EXT_FSYNC), data: proto::ext_handle(&h) })?)?;
                }
                // (the size the server holds must be told and be the bytes written: a write that
                // cannot be checked is no write that succeeded)
                match s.fstat(&h)?.size {
                    Some(n) if n == data.len() as u64 => Ok(synced),
                    Some(n) => Err(Error::Server { status: codes::FAILURE as u16, code: String::from("short write"), message: format!("the server holds {} of {} bytes", n, data.len()) }),
                    None => Err(Error::Server { status: codes::FAILURE as u16, code: String::from("no size"), message: String::from("the server tells no size of the file written, so the write cannot be checked") }),
                }
            })();
            match r {
                Ok(synced) => s.close(h).map(|_| synced),
                Err(e @ (Error::Connection(_) | Error::Protocol(_))) => Err(e),
                Err(e) => {
                    let _ = s.close(h);
                    Err(e)
                }
            }
        })
    }

    /// the entries of a folder, without "." and ".."; NotFound when it is not there
    pub fn list(&self, dir: &str) -> Result<Vec<Name>> {
        self.op(|s| {
            let d = if dir.is_empty() { "." } else { dir };
            let h = match s.call(Request::Opendir(String::from(d)))? {
                Reply::Handle(h) => h,
                r => return status_ok(r).and_then(|_| protocol("SFTP: OPENDIR without a handle")),
            };
            let mut out: Vec<Name> = Vec::new();
            // (a name given twice stands in for one left out; "." and ".." too, which are passed
            // over: a listing that only repeats them would never end)
            let mut names: BTreeSet<String> = BTreeSet::new();
            // (after OPENDIR the folder is there: a NotFound now is no missing folder -- a caller
            // would take it for an empty one)
            let there = |e: Error| match e {
                Error::NotFound => Error::Server { status: codes::NO_SUCH_FILE as u16, code: String::from("SSH_FX_NO_SUCH_FILE"), message: String::from("the folder's listing broke off after OPENDIR") },
                e => e,
            };
            loop {
                match s.call(Request::Readdir(h.clone()))? {
                    // (an empty NAME is no progress: a server answering so would keep the listing
                    // going for ever)
                    Reply::Name(list) if list.is_empty() => {
                        let _ = s.close(h);
                        return protocol("SFTP: an empty NAME answer to READDIR");
                    }
                    Reply::Name(list) => {
                        for n in list {
                            if n.name == "." || n.name == ".." {
                                if !names.insert(n.name.clone()) {
                                    let _ = s.close(h);
                                    return Err(Error::Protocol(format!("SFTP: the folder entry {:?} named twice", n.name)));
                                }
                                continue;
                            }
                            if n.name.is_empty() || n.name.contains('/') {
                                return protocol("SFTP: a folder entry with no name or a '/'");
                            }
                            if !names.insert(n.name.clone()) {
                                return Err(Error::Protocol(format!("SFTP: the folder entry {:?} named twice", n.name)));
                            }
                            out.push(n);
                        }
                        if out.len() > MAX_ENTRIES {
                            return protocol("SFTP: more entries in a folder than taken");
                        }
                    }
                    Reply::Status { code: codes::EOF, .. } => break,
                    r => {
                        let e = status_ok(r).and_then(|_| protocol::<()>("SFTP: READDIR answered with OK"));
                        let _ = s.close(h);
                        return e.map(|_| Vec::new()).map_err(there);
                    }
                }
            }
            s.close(h).map_err(there)?;
            Ok(out)
        })
    }

    /// make a folder (only the owner's) -> false when a folder is there already
    pub fn mkdir(&self, path: &str) -> Result<bool> {
        self.op(|s| {
            let r = s.call(Request::Mkdir { path: String::from(path), attrs: Attrs { perm: Some(0o700), ..Attrs::default() } })?;
            match status_ok(r) {
                Ok(()) => Ok(true),
                // (another answer than a status breaks the protocol: no STAT after it)
                Err(e @ Error::Protocol(_)) => Err(e),
                Err(e) => match s.call(Request::Stat(String::from(path)))? {
                    Reply::Attrs(a) if a.is_dir() => Ok(false),
                    _ => Err(e),
                },
            }
        })
    }

    /// remove a file; one that is not there is fine
    pub fn remove(&self, path: &str) -> Result<()> {
        self.remove_if(path, &|| true)
    }

    /// remove, asking `go` before every try, the first too: a removal the caller may no longer
    /// make (cas: its lock lost meanwhile) is not sent (Stopped) or not tried again after a
    /// broken connection (the failure is the answer)
    pub fn remove_if(&self, path: &str, go: &dyn Fn() -> bool) -> Result<()> {
        self.op_with(&|| true, go, |s| match status_ok(s.call(Request::Remove(String::from(path)))?) {
            Err(Error::NotFound) => Ok(()),
            r => r,
        })
    }

    /// remove an empty folder; one that is not there is fine
    pub fn rmdir(&self, path: &str) -> Result<()> {
        self.op(|s| match status_ok(s.call(Request::Rmdir(String::from(path)))?) {
            Err(Error::NotFound) => Ok(()),
            r => r,
        })
    }

    /// Rename a file.  `replace`: posix-rename@openssh.com, which replaces a target atomically
    /// (Server { SSH_FX_OP_UNSUPPORTED } where the server has not got it); without: RENAME,
    /// which the server refuses when the target is there.  Not tried again after a broken
    /// connection: a rename the server carried out whose answer was lost would find its source
    /// gone (NotFound); Sftp::retry for a caller's own tries.
    pub fn rename(&self, from: &str, to: &str, replace: bool) -> Result<()> {
        self.rename_if(from, to, replace, &|| true)
    }

    /// rename, asking `go` once the session is there, right before it is sent (Stopped: not
    /// sent) -- a caller that may lose its right to rename meanwhile (cas: its lock, while a new
    /// session is made) sends nothing then.  Not tried again, as rename.
    pub fn rename_if(&self, from: &str, to: &str, replace: bool, go: &dyn Fn() -> bool) -> Result<()> {
        self.op_with(&|| false, go, |s| {
            let req = if replace {
                if !s.has(proto::EXT_POSIX_RENAME) {
                    return Err(status_err(codes::OP_UNSUPPORTED, "the server has no posix-rename@openssh.com"));
                }
                Request::Extended { name: String::from(proto::EXT_POSIX_RENAME), data: proto::ext_paths(from, to) }
            } else {
                Request::Rename { from: String::from(from), to: String::from(to) }
            };
            status_ok(s.call(req)?)
        })
    }

    /// the server's absolute form of a path ("." : the folder the session starts in)
    pub fn realpath(&self, path: &str) -> Result<String> {
        self.op(|s| match s.call(Request::Realpath(String::from(path)))? {
            Reply::Name(mut list) if list.len() == 1 => Ok(list.swap_remove(0).name),
            r => status_ok(r).and_then(|_| protocol("SFTP: REALPATH without one name")),
        })
    }
}

impl core::fmt::Debug for Sftp {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Sftp").field("reconnects", &self.connect.is_some()).finish_non_exhaustive()
    }
}

/// the box of a connector (for Sftp::connect)
pub fn connector(f: impl Fn() -> Result<Box<dyn Stream>> + Send + Sync + 'static) -> Connector {
    Box::new(f)
}
