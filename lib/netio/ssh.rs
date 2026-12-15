// ssh -- an SSH-2 client on a socket, on netpkt::ssh's core (RFC 4251 to 4254, 8308, 8709, 8731,
// 5656, 5647 as OpenSSH has it, draft-ietf-sshm-mlkem-hybrid-kex)
//
//   Client::connect(stream, HostKeyCheck) / connect_with(stream, HostKeyCheck, &Config)
//                                         version, key exchange, host key check
//   client.host_key()                     type, blob, "SHA256:..." fingerprint
//   client.auth_password(user, pw) / auth_key(user, &Keypair) (Ed25519) /
//          auth_with(user, &KeyPair)      any key netpkt::ssh reads (Ed25519, ECDSA, RSA)
//   client.exec(command, stdin, max_out) -> Exec { status, stdout, stderr }
//   client.session(pty, Run::Shell | Run::Exec(command)) -> Channel   an interactive shell or a
//                                         command whose input and output stream
//   client.forward(host, port) -> Channel   a TCP connection the server makes (direct-tcpip, ssh -L)
//   Channel: read / read_stderr / write / eof / resize / signal / wait_exit / wait_closed /
//            exit_status / close;
//            it is a netio::Stream too (HTTP through a tunnel; set_timeouts bounds its reads and
//            its writes' wait for the window and the socket); &self everywhere, threads may share
//            it
//   client.set_time_limit(Some(ms))       auth_*, exec, session and forward end with TimedOut
//                                         after ms in all; None: no limit
//   client.rekey(), client.close()
//   HostKeyCheck::Pinned("SHA256:...") / KnownHosts { hosts, host, port } / Any
//   key_file(text, passphrase) -> KeyPair   an OpenSSH key file of any type, encrypted (bcrypt)
//                                         or not
//   private_key(text) -> Keypair          an unencrypted Ed25519 key
//   public_key_line(&Keypair, comment) -> "ssh-ed25519 AAAA... comment" (authorized_keys)
//   fingerprint(blob) -> "SHA256:..." the way ssh-keygen -l shows it
//
// The protocol is netpkt::ssh::Core's (key exchanges mlkem768x25519-sha256 and curve25519-sha256
// with OpenSSH's strict key exchange against Terrapin; host keys ssh-ed25519, ecdsa-sha2-nistp256
// / 384, rsa-sha2-512 / 256; ciphers chacha20-poly1305@openssh.com, aes256-gcm / aes128-gcm
// @openssh.com, aes256-ctr / aes128-ctr with hmac-sha2-256-etm@openssh.com /
// hmac-sha2-512-etm@openssh.com / hmac-sha2-256 / hmac-sha2-512; a new key exchange after 1 GiB
// or an hour).  This file feeds it the socket: one thread at a time reads (the others wait for
// it, within their deadline, and find their data in their channel's buffer); what the core
// makes is queued in its order and a thread of the connection's own writes it, so a socket that
// takes nothing (or a little at a time) holds no caller past its deadline.  A channel's window opens only as its data is
// read (Config's auto_window is always off here), so a server cannot fill memory faster than the
// program reads; a dropped Channel's buffer goes once the server closed it too.  While an answer
// is due (a login, a channel opening, exec's command), a server that sends only messages to skip
// (ignore, debug, global requests) ends the session after MAX_SKIPPED of them in a row.  Not
// here: certificates, agent forwarding, X11, remote forwarding (ssh -R), compression,
// keyboard-interactive logins.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::sync::{Arc, Weak};
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use crypto::ed25519::Keypair;
use netpkt::ssh::{Core, Event, Request};
use plat::net::{NetError, NetErrorKind, NetResult};
use plat::sync::{Condvar, Mutex};

use crate::Stream;

pub use netpkt::ssh::{fingerprint, known_host_name, HostStatus, KeyFileError, KeyPair, KnownHosts, R, W};

/// messages to skip in a row while an answer is due (login, opening a channel, exec): a server
/// that sends only those held the client forever
const MAX_SKIPPED: u32 = 1024;
/// a new key exchange after this long (OpenSSH's RekeyLimit time; the core counts the bytes)
const REKEY_US: u64 = 3_600_000_000;
/// how long one read of the socket waits before the deadline, a stop and the rekey time are
/// looked at again
const SLICE_MS: u32 = 200;
/// data a channel's write may leave waiting for the peer's window before it blocks
const WRITE_QUEUE: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SshError {
    Net(NetError),
    /// the peer broke the protocol or offers nothing we speak
    Protocol(String),
    /// the host key is not the expected one (the fingerprint it showed); for KnownHosts: a
    /// different key of a type the file has for the host, or one marked @revoked
    HostKey(String),
    /// KnownHosts: the file has no key of this type for the host (the key, to ask the user and
    /// add it with KnownHosts::line)
    UnknownHost(HostKey),
    /// the user name / password / key was refused
    Auth,
    /// the peer ended the session (its reason)
    Disconnected(String),
}

impl core::fmt::Display for SshError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SshError::Net(e) => write!(f, "{}", e),
            SshError::Protocol(s) => write!(f, "SSH: {}", s),
            SshError::HostKey(fp) => write!(f, "SSH: unexpected host key {}", fp),
            SshError::UnknownHost(k) => write!(f, "SSH: unknown host key {} {}", k.key_type, k.fingerprint),
            SshError::Auth => f.write_str("SSH: authentication refused"),
            SshError::Disconnected(s) => write!(f, "SSH: disconnected: {}", s),
        }
    }
}

impl From<NetError> for SshError {
    fn from(e: NetError) -> Self {
        SshError::Net(e)
    }
}

fn proto<T>(s: &str) -> Result<T, SshError> {
    Err(SshError::Protocol(String::from(s)))
}

fn timed_out() -> SshError {
    SshError::Net(NetError::new(NetErrorKind::TimedOut, 0))
}

fn passed(deadline_us: Option<u64>) -> bool {
    deadline_us.is_some_and(|d| plat::time_us() >= d)
}

/// "ssh-ed25519 AAAA... comment"
pub fn public_key_line(k: &Keypair, comment: &str) -> String {
    KeyPair::Ed25519(k.clone()).public_line(comment)
}

/// an unencrypted Ed25519 key ("OPENSSH PRIVATE KEY"); key_file reads every type
pub fn private_key(text: &str) -> Option<Keypair> {
    match &KeyPair::parse_private(text)?.0 {
        KeyPair::Ed25519(k) => Some(k.clone()),
        _ => None,
    }
}

/// an OpenSSH key file of any type netpkt::ssh reads, encrypted with a passphrase (bcrypt and
/// AES, as ssh-keygen writes them) or not
pub fn key_file(text: &str, passphrase: Option<&str>) -> Result<KeyPair, KeyFileError> {
    KeyPair::parse_private_with(text, passphrase.map(str::as_bytes)).map(|(k, _)| k)
}

/// the host key a server showed
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostKey {
    pub key_type: String,
    pub blob: Vec<u8>,
    pub fingerprint: String,
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum HostKeyCheck {
    /// exactly this key ("SHA256:...")
    Pinned(String),
    /// the lines of a known_hosts file for this host and port: Known goes on, Changed and Revoked
    /// are SshError::HostKey, Unknown is SshError::UnknownHost
    KnownHosts { hosts: KnownHosts, host: String, port: u16 },
    /// any key (to read its fingerprint for a decision)
    Any,
}

/// the settings of a client (Config::default() and change what differs)
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Config {
    /// the core's settings: key exchanges, ciphers, host key algorithms in order of preference,
    /// the bytes after which keys change (auto_window is turned off whatever it says: the window
    /// opens as the program reads)
    pub ssh: netpkt::ssh::Config,
    /// how long connect waits for the key exchange (ms)
    pub connect_ms: u32,
}

impl Default for Config {
    fn default() -> Config {
        let mut ssh = netpkt::ssh::Config::default();
        ssh.ident = String::from("SSH-2.0-JFLib_netio");
        ssh.auto_window = false;
        Config { ssh, connect_ms: 30_000 }
    }
}

/// what exec gives back
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exec {
    /// the exit code (None: it ended by a signal or the server did not say)
    pub status: Option<u32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// a terminal for a session (pty-req)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pty {
    /// TERM ("xterm-256color")
    pub term: String,
    pub cols: u32,
    pub rows: u32,
}

/// what a session runs
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Run {
    /// the user's login shell
    Shell,
    /// a command
    Exec(String),
}

// ------------------------------------------------------------------ the connection

/// a channel's side of what came
#[derive(Default)]
struct Buf {
    /// the peer's answer to the opening: Ok, or its reason
    opened: Option<Result<(), String>>,
    out: VecDeque<u8>,
    err: VecDeque<u8>,
    eof: bool,
    closed: bool,
    status: Option<u32>,
    signal: Option<String>,
    /// answers to requests with want_reply, in order
    replies: VecDeque<bool>,
    /// no Channel holds it any more (dropped, or its opening given up): what comes is dropped,
    /// the channel closed once open, the buffer gone once the server closed it too
    dropped: bool,
}

struct St {
    core: Core,
    chans: BTreeMap<u32, Buf>,
    /// how the connection ended (every call gives it from then on)
    err: Option<SshError>,
    check: HostKeyCheck,
    host_key: Option<HostKey>,
    auth_ready: bool,
    auth: Option<bool>,
    /// when keys last changed (REKEY_US)
    kex_us: u64,
    /// a thread reads the socket (one at a time; the others wait on Inner::cv)
    reading: bool,
    /// the core's bytes not yet given to the socket, in its order (the writer thread takes them)
    wbuf: VecDeque<u8>,
    /// bytes queued and written since the start (a caller's bytes went out once written reaches
    /// what queued was after them)
    queued: u64,
    written: u64,
    /// a socket write failed: nothing more goes out
    write_failed: bool,
}

/// keys older than an hour change (the bytes are the core's to count)
fn rekey_by_time(st: &mut St) {
    if st.err.is_none() && st.kex_us != 0 && plat::time_us().saturating_sub(st.kex_us) >= REKEY_US {
        st.kex_us = plat::time_us();
        st.core.rekey();
    }
}

/// a channel nobody holds any more: closed once open, its buffer gone once the server closed it
/// too (or refused it)
fn abandon(st: &mut St, id: u32) {
    let Some(b) = st.chans.get_mut(&id) else { return };
    let (gone, open) = match b.opened {
        None => (false, false),
        Some(Err(_)) => (true, false),
        Some(Ok(())) => (b.closed, !b.closed),
    };
    if gone {
        st.chans.remove(&id);
        return;
    }
    b.dropped = true;
    b.out = VecDeque::new();
    b.err = VecDeque::new();
    if open {
        st.core.close(id);
    }
}

struct Inner {
    /// the socket, shared with the writer thread (which holds no Inner while it writes)
    s: Arc<dyn Stream>,
    st: Mutex<St>,
    /// a read or a write ended (St::reading, St::written): the waiting look again
    cv: Condvar,
    /// wakes the writer thread
    ob: Arc<Outbox>,
}

/// the writer thread's signal: (bytes queued, the connection gone)
#[derive(Default)]
struct Outbox {
    m: Mutex<(bool, bool)>,
    cv: Condvar,
}

impl Drop for Inner {
    /// nobody holds the connection any more: the writer thread ends, and a write of it the
    /// socket does not take ends too
    fn drop(&mut self) {
        self.ob.m.lock().1 = true;
        self.ob.cv.notify_all();
        self.s.shutdown();
    }
}

/// the connection's writer thread: what is queued goes to the socket in its order, with no
/// deadline of its own (callers wait for it within theirs: a socket that takes nothing holds only
/// this thread).  It ends when the connection is gone or a write failed.
fn writer(w: Weak<Inner>, s: Arc<dyn Stream>, ob: Arc<Outbox>) {
    loop {
        {
            let mut g = ob.m.lock();
            while !g.0 && !g.1 {
                g = ob.cv.wait(g);
            }
            if g.1 {
                return;
            }
            g.0 = false;
        }
        loop {
            let Some(inner) = w.upgrade() else { return };
            let out: Vec<u8> = {
                let mut st = inner.st.lock();
                if st.write_failed {
                    return;
                }
                st.wbuf.drain(..).collect()
            };
            drop(inner);
            if out.is_empty() {
                break;
            }
            let r = s.write_all(&out);
            let Some(inner) = w.upgrade() else { return };
            {
                let mut st = inner.st.lock();
                match r {
                    Ok(()) => st.written += out.len() as u64,
                    Err(e) => {
                        st.write_failed = true;
                        st.err.get_or_insert(SshError::Net(e));
                    }
                }
            }
            inner.cv.notify_all();
        }
    }
}

/// a thread's turn at reading the socket: given back (and the others woken) when it ends, a
/// panic included
struct Turn<'a>(&'a Inner);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.st.lock().reading = false;
        self.0.cv.notify_all();
    }
}

impl Inner {
    /// what the core made joins the queue, in its order, and the writer thread is woken -> the
    /// mark St::written reaches once it went out
    fn queue(&self, st: &mut St) -> u64 {
        let out = st.core.take_out();
        if !out.is_empty() && !st.write_failed {
            st.queued += out.len() as u64;
            st.wbuf.extend(&out);
            self.ob.m.lock().0 = true;
            self.ob.cv.notify_one();
        }
        st.queued
    }

    /// waits (without reading the socket) until the writer thread wrote up to `mark` (Ok at once
    /// when it did), the deadline passed, or `stop` says to give up (the connection's error, or
    /// Reset)
    fn wait_written(&self, mark: u64, deadline_us: Option<u64>, stop: &dyn Fn(&St) -> bool) -> Result<(), SshError> {
        let mut st = self.st.lock();
        loop {
            if st.written >= mark {
                return Ok(());
            }
            if stop(&st) {
                return Err(st.err.clone().unwrap_or_else(|| SshError::Net(NetError::new(NetErrorKind::Reset, 0))));
            }
            let left_ms = match deadline_us {
                Some(d) => {
                    let now = plat::time_us();
                    if now >= d {
                        return Err(timed_out());
                    }
                    Some(((d - now) / 1000) as u32)
                }
                None => None,
            };
            st = self.cv.wait_timeout(st, Some(left_ms.map_or(SLICE_MS, |l| l.clamp(1, SLICE_MS)))).0;
        }
    }

    /// the core's events into the channels' buffers, the host key checked
    fn events(&self, st: &mut St) {
        for e in st.core.take_events() {
            match e {
                Event::HostKey { alg: _, blob } => {
                    let key = HostKey { key_type: String::from(netpkt::ssh::blob_type(&blob)), fingerprint: fingerprint(&blob), blob };
                    // a later key exchange showing another key than the first: refused whatever the rule
                    let verdict = match (&st.host_key, &st.check) {
                        (Some(first), _) if first.blob != key.blob => Err(SshError::HostKey(key.fingerprint.clone())),
                        (_, HostKeyCheck::Pinned(fp)) if *fp != key.fingerprint => Err(SshError::HostKey(key.fingerprint.clone())),
                        (_, HostKeyCheck::KnownHosts { hosts, host, port }) => match hosts.check(host, *port, &key.blob) {
                            HostStatus::Known => Ok(()),
                            HostStatus::Unknown => Err(SshError::UnknownHost(key.clone())),
                            _ => Err(SshError::HostKey(key.fingerprint.clone())),
                        },
                        _ => Ok(()),
                    };
                    let ok = verdict.is_ok();
                    match verdict {
                        Ok(()) => st.host_key = Some(key),
                        Err(e) => st.err = Some(e),
                    }
                    st.core.host_key_verdict(ok);
                }
                Event::Encrypted | Event::Rekeyed => st.kex_us = plat::time_us(),
                Event::AuthReady => st.auth_ready = true,
                Event::AuthSuccess => st.auth = Some(true),
                Event::AuthFailure { .. } => st.auth = Some(false),
                Event::ChannelOpened { channel } => {
                    let b = st.chans.entry(channel).or_default();
                    b.opened = Some(Ok(()));
                    if b.dropped {
                        st.core.close(channel);
                    }
                }
                Event::ChannelRefused { channel, text, .. } => {
                    let b = st.chans.entry(channel).or_default();
                    if b.dropped {
                        st.chans.remove(&channel);
                    } else {
                        b.opened = Some(Err(text));
                    }
                }
                Event::ChannelReply { channel, ok } => st.chans.entry(channel).or_default().replies.push_back(ok),
                Event::ChannelRequest { channel, request, want_reply } => {
                    let b = st.chans.entry(channel).or_default();
                    match request {
                        Request::ExitStatus(n) => b.status = Some(n),
                        Request::ExitSignal(s) => b.signal = Some(s),
                        _ => {}
                    }
                    // nothing else a server asks of a client is done here
                    if want_reply {
                        st.core.reply(channel, false);
                    }
                }
                Event::ChannelOpen { channel, .. } => st.core.refuse_channel(channel, 1, "not taken by this client"),
                Event::Data { channel, ext, data } => {
                    let b = st.chans.entry(channel).or_default();
                    if b.dropped {
                        // nobody reads it
                    } else if ext.is_some() {
                        b.err.extend(data)
                    } else {
                        b.out.extend(data)
                    }
                }
                Event::Eof { channel } => st.chans.entry(channel).or_default().eof = true,
                Event::Closed { channel } => {
                    let b = st.chans.entry(channel).or_default();
                    if b.dropped {
                        st.chans.remove(&channel);
                    } else {
                        b.closed = true;
                        b.eof = true;
                    }
                }
                Event::Disconnected { text, .. } => {
                    st.err.get_or_insert(SshError::Disconnected(text));
                }
                Event::Failed { text, .. } => {
                    st.err.get_or_insert(SshError::Protocol(text));
                }
                _ => {}
            }
        }
        if st.core.dead() && st.err.is_none() {
            st.err = Some(SshError::Disconnected(String::from("connection ended")));
        }
    }

    /// reads the socket until `done` says so (true), the deadline passes, or the connection ends.
    /// `due`: an answer is due, so a run of messages to skip ends it (MAX_SKIPPED).  While another
    /// thread reads, this one waits for that read's end (it may bring what we wait for), within
    /// the deadline too.
    fn wait(&self, deadline_us: Option<u64>, due: bool, done: &mut dyn FnMut(&mut St) -> bool) -> Result<(), SshError> {
        let mut buf = alloc::vec![0u8; 32 * 1024];
        loop {
            let mut st = self.st.lock();
            let left_ms = loop {
                if done(&mut st) {
                    return Ok(());
                }
                if let Some(e) = &st.err {
                    return Err(e.clone());
                }
                let left_ms = match deadline_us {
                    Some(d) => {
                        let now = plat::time_us();
                        if now >= d {
                            return Err(timed_out());
                        }
                        Some(((d - now) / 1000) as u32)
                    }
                    None => None,
                };
                if !st.reading {
                    break left_ms;
                }
                st = self.cv.wait_timeout(st, Some(left_ms.map_or(SLICE_MS, |l| l.clamp(1, SLICE_MS)))).0;
            };
            st.reading = true;
            drop(st);
            let turn = Turn(self);
            // (the writer thread's writes have no time of their own: None)
            self.s.set_timeouts(Some(left_ms.map_or(SLICE_MS, |l| l.clamp(1, SLICE_MS))), None);
            let got = self.s.read(&mut buf);
            let mut st = self.st.lock();
            match got {
                Ok(0) => {
                    st.err.get_or_insert(SshError::Disconnected(String::from("connection closed")));
                }
                Ok(n) => {
                    st.core.push(&buf[..n]);
                    self.events(&mut st);
                    if due && st.core.noise() > MAX_SKIPPED && st.err.is_none() {
                        st.err = Some(SshError::Protocol(String::from("the server sends only messages to skip")));
                    }
                }
                Err(e) if e.kind == NetErrorKind::TimedOut => {}
                Err(e) => {
                    st.err.get_or_insert(SshError::Net(e));
                }
            }
            rekey_by_time(&mut st);
            self.queue(&mut st);
            drop(st);
            drop(turn);
        }
    }

    /// f on the core, then what it made goes to the writer thread
    fn with<X>(&self, f: impl FnOnce(&mut St) -> X) -> X {
        self.with_mark(f).0
    }

    /// f on the core, then what it made goes to the writer thread -> f's result and the mark
    /// St::written reaches once its bytes went out
    fn with_mark<X>(&self, f: impl FnOnce(&mut St) -> X) -> (X, u64) {
        let mut st = self.st.lock();
        // a connection that only sends changes keys after an hour too (before what f sends)
        rekey_by_time(&mut st);
        let x = f(&mut st);
        let mark = self.queue(&mut st);
        (x, mark)
    }
}

/// an SSH connection to a server
pub struct Client {
    inner: Arc<Inner>,
    /// the server's key (a later key exchange with another one is refused)
    host_key: HostKey,
    /// ms for each auth_* / exec / channel opening in all (set_time_limit)
    limit_ms: Option<u32>,
}

impl Client {
    pub fn connect(s: Box<dyn Stream>, check: HostKeyCheck) -> Result<Client, SshError> {
        Client::connect_with(s, check, &Config::default())
    }

    pub fn connect_with(s: Box<dyn Stream>, check: HostKeyCheck, cfg: &Config) -> Result<Client, SshError> {
        let seed: [u8; 32] = plat::random_bytes();
        let mut ssh = cfg.ssh.clone();
        // the window opens as the program reads (with it on, a server would fill the buffers)
        ssh.auto_window = false;
        let core = Core::client(ssh, &seed);
        let st = St {
            core,
            chans: BTreeMap::new(),
            err: None,
            check,
            host_key: None,
            auth_ready: false,
            auth: None,
            kex_us: 0,
            reading: false,
            wbuf: VecDeque::new(),
            queued: 0,
            written: 0,
            write_failed: false,
        };
        let s: Arc<dyn Stream> = Arc::from(s);
        let ob = Arc::new(Outbox::default());
        let inner = Arc::new(Inner { s: s.clone(), st: Mutex::new(st), cv: Condvar::new(), ob: ob.clone() });
        let w = Arc::downgrade(&inner);
        if plat::thread_spawn(256 * 1024, Box::new(move || writer(w, s, ob))).is_none() {
            return Err(SshError::Net(NetError::new(NetErrorKind::Other, 0)));
        }
        let deadline = plat::time_us().saturating_add(cfg.connect_ms as u64 * 1000);
        inner.with(|_| ());
        inner.wait(Some(deadline), true, &mut |st| st.auth_ready && st.host_key.is_some())?;
        let host_key = inner.st.lock().host_key.clone().ok_or(SshError::Protocol(String::from("no host key")))?;
        Ok(Client { inner, host_key, limit_ms: None })
    }

    /// Each following `auth_*`, `exec`, `session` and `forward` ends with `SshError::Net`
    /// (TimedOut) when it takes longer than `ms` in all; `None` (the default): no limit.  The
    /// stream's read timeout does not bound these calls (the socket is read in slices): a server
    /// that keeps sending held them forever.  After a TimedOut the session is in an unknown
    /// state: close it.
    pub fn set_time_limit(&mut self, ms: Option<u32>) {
        self.limit_ms = ms;
    }

    fn deadline(&self) -> Option<u64> {
        self.limit_ms.map(|ms| plat::time_us().saturating_add(ms as u64 * 1000))
    }

    pub fn host_key(&self) -> &HostKey {
        &self.host_key
    }

    /// the server's identification line ("SSH-2.0-OpenSSH_10.2")
    pub fn server_ident(&self) -> String {
        String::from(self.inner.st.lock().core.peer_ident())
    }

    /// the algorithms the last key exchange agreed on
    pub fn algorithms(&self) -> netpkt::ssh::Algos {
        self.inner.st.lock().core.algos().clone()
    }

    fn login(&self, start: impl FnOnce(&mut Core)) -> Result<(), SshError> {
        let d = self.deadline();
        self.inner.wait(d, true, &mut |st| st.auth_ready)?;
        self.inner.with(|st| {
            st.auth = None;
            start(&mut st.core);
        });
        self.inner.wait(d, true, &mut |st| st.auth.is_some())?;
        if self.inner.st.lock().auth == Some(true) { Ok(()) } else { Err(SshError::Auth) }
    }

    pub fn auth_password(&mut self, user: &str, password: &str) -> Result<(), SshError> {
        self.login(|c| c.auth_password(user, password))
    }

    /// a login with an Ed25519 key (auth_with takes every type)
    pub fn auth_key(&mut self, user: &str, key: &Keypair) -> Result<(), SshError> {
        self.auth_with(user, &KeyPair::Ed25519(key.clone()))
    }

    /// a login with a key of any type (an RSA key signs with rsa-sha2-512 when the server
    /// names it in server-sig-algs)
    pub fn auth_with(&mut self, user: &str, key: &KeyPair) -> Result<(), SshError> {
        self.login(|c| c.auth_key(user, key))
    }

    /// opens a channel (start: its opening on the core) and waits for the server's answer until
    /// the deadline `d`
    fn open(&self, d: Option<u64>, start: impl FnOnce(&mut Core) -> u32) -> Result<Channel, SshError> {
        if passed(d) {
            return Err(timed_out());
        }
        let id = self.inner.with(|st| {
            let id = start(&mut st.core);
            st.chans.insert(id, Buf::default());
            id
        });
        if let Err(e) = self.inner.wait(d, true, &mut |st| st.chans.get(&id).is_none_or(|b| b.opened.is_some())) {
            // given up: closed should the server open it still
            self.inner.with(|st| abandon(st, id));
            return Err(e);
        }
        let opened = self.inner.st.lock().chans.get(&id).and_then(|b| b.opened.clone());
        match opened {
            Some(Ok(())) => Ok(Channel { inner: self.inner.clone(), id, read_ms: Mutex::new(None), write_ms: Mutex::new(None), write_by: Mutex::new(None), shut: AtomicBool::new(false) }),
            Some(Err(text)) => {
                self.inner.st.lock().chans.remove(&id);
                Err(SshError::Protocol(format!("channel refused: {}", text)))
            }
            None => proto("the channel went away"),
        }
    }

    /// a request on a channel, waiting for its answer until the deadline `d` -> whether the
    /// server did it
    fn ask(&self, d: Option<u64>, ch: &Channel, req: Request) -> Result<bool, SshError> {
        if passed(d) {
            return Err(timed_out());
        }
        let id = ch.id;
        self.inner.with(|st| st.core.request(id, &req, true));
        self.inner.wait(d, true, &mut |st| st.chans.get(&id).is_none_or(|b| !b.replies.is_empty() || b.closed))?;
        let mut st = self.inner.st.lock();
        Ok(st.chans.get_mut(&id).and_then(|b| b.replies.pop_front()).unwrap_or(false))
    }

    /// run a command, feed it `stdin`, collect at most `max_out` bytes of each output (the rest
    /// is read and dropped until the command ends: set_time_limit bounds a command that does not)
    pub fn exec(&mut self, command: &str, stdin: &[u8], max_out: usize) -> Result<Exec, SshError> {
        // one deadline for all of it: the opening, the request, the output
        let d = self.deadline();
        let ch = self.open(d, |c| c.open_session())?;
        if !self.ask(d, &ch, Request::Exec(String::from(command)))? {
            return proto("the server refused to run the command");
        }
        if passed(d) {
            return Err(timed_out());
        }
        let id = ch.id;
        self.inner.with(|st| {
            st.core.send(id, stdin);
            st.core.eof(id);
        });
        let mut out = Exec::default();
        loop {
            // what came goes into out (within max_out), the window opens by all of it
            let closed = self.inner.with(|st| {
                let Some(b) = st.chans.get_mut(&id) else { return true };
                let n = b.out.len() + b.err.len();
                for (src, dst) in [(&mut b.out, &mut out.stdout), (&mut b.err, &mut out.stderr)] {
                    let room = max_out.saturating_sub(dst.len());
                    dst.extend(src.drain(..).take(room));
                    src.clear();
                }
                let closed = b.closed;
                if closed {
                    out.status = b.status;
                    if let Some(sig) = &b.signal {
                        out.status = None;
                        let note = format!("\n(signal {})", sig);
                        let room = max_out.saturating_sub(out.stderr.len());
                        out.stderr.extend_from_slice(&note.as_bytes()[..note.len().min(room)]);
                    }
                    st.chans.remove(&id);
                }
                st.core.consumed(id, n);
                closed
            });
            if closed {
                break;
            }
            self.inner.wait(d, false, &mut |st| st.chans.get(&id).is_none_or(|b| b.closed || !b.out.is_empty() || !b.err.is_empty()))?;
        }
        drop(ch);
        Ok(out)
    }

    /// a session: a terminal when `pty` is given (interactive programs), then the shell or a
    /// command; its input and output stream through the Channel
    pub fn session(&self, pty: Option<&Pty>, run: Run) -> Result<Channel, SshError> {
        let d = self.deadline();
        let ch = self.open(d, |c| c.open_session())?;
        if let Some(p) = pty {
            if !self.ask(d, &ch, Request::Pty { term: p.term.clone(), cols: p.cols, rows: p.rows })? {
                return proto("the server refused the terminal");
            }
        }
        let req = match run {
            Run::Shell => Request::Shell,
            Run::Exec(c) => Request::Exec(c),
        };
        if !self.ask(d, &ch, req)? {
            return proto("the server refused to start the session");
        }
        Ok(ch)
    }

    /// a TCP connection from the server to host:port (direct-tcpip, as ssh -L): its bytes go
    /// through the Channel
    pub fn forward(&self, host: &str, port: u16) -> Result<Channel, SshError> {
        self.open(self.deadline(), |c| c.open_direct_tcpip(host, port as u32, "127.0.0.1", 0))
    }

    /// a new key exchange now.  They come by themselves after Config::ssh.rekey_bytes either way
    /// (1 GiB by default; 0: not by bytes) and when a call finds the keys an hour old: the
    /// time is looked at as the connection is used, so keys of one that rests may be older
    pub fn rekey(&self) {
        self.inner.with(|st| st.core.rekey());
    }

    pub fn close(self) {
        let (_, mark) = self.inner.with_mark(|st| st.core.disconnect(netpkt::ssh::DISC_BY_APPLICATION, "bye"));
        // the goodbye reaches the socket before it closes (at most 2 s; the connection's end as
        // the reader saw it does not stop it)
        let _ = self.inner.wait_written(mark, Some(plat::time_us().saturating_add(2_000_000)), &|st| st.write_failed);
    }
}

// ------------------------------------------------------------------ channels

/// a channel of a Client: a session or a forwarded connection
pub struct Channel {
    inner: Arc<Inner>,
    id: u32,
    /// Stream::set_timeouts: how long a read waits (None: until data or the end)
    read_ms: Mutex<Option<u32>>,
    /// Stream::set_timeouts: how long a write waits for the window (None: until it opens)
    write_ms: Mutex<Option<u32>>,
    /// Stream::set_write_deadline: when every write has ended
    write_by: Mutex<Option<u64>>,
    /// eof or shutdown came: writes fail, and one that waits gives up (an SSH connection through
    /// this channel ends its writer so)
    shut: AtomicBool,
}

impl Channel {
    /// reads from one of the channel's streams (stderr: the extended data); Ok(0) at its end
    fn read_from(&self, buf: &mut [u8], stderr: bool, ms: Option<u32>) -> Result<usize, SshError> {
        let id = self.id;
        let deadline = ms.map(|m| plat::time_us().saturating_add(m as u64 * 1000));
        let pick = |b: &Buf| if stderr { b.err.len() } else { b.out.len() };
        loop {
            self.inner.wait(deadline, false, &mut |st| st.chans.get(&id).is_none_or(|b| pick(b) > 0 || b.eof))?;
            // Ok(0) only at the end: another thread reading this channel may have taken what
            // was there, and then this one waits again (within the same deadline)
            let got = self.inner.with(|st| {
                let Some(b) = st.chans.get_mut(&id) else { return Some(0) };
                let eof = b.eof;
                let src = if stderr { &mut b.err } else { &mut b.out };
                if src.is_empty() {
                    return if eof || buf.is_empty() { Some(0) } else { None };
                }
                let n = buf.len().min(src.len());
                for (d, s) in buf.iter_mut().zip(src.drain(..n)) {
                    *d = s;
                }
                st.core.consumed(id, n);
                Some(n)
            });
            if let Some(n) = got {
                return Ok(n);
            }
        }
    }

    /// the program's output (or the forwarded connection's bytes); Ok(0) at the end
    pub fn read(&self, buf: &mut [u8]) -> Result<usize, SshError> {
        let ms = *self.read_ms.lock();
        self.read_from(buf, false, ms)
    }

    /// within ms (None: until data or the end) -> Err TimedOut when nothing came
    pub fn read_timeout(&self, buf: &mut [u8], ms: Option<u32>) -> Result<usize, SshError> {
        self.read_from(buf, false, ms)
    }

    /// the program's error output; Ok(0) at the end
    pub fn read_stderr(&self, buf: &mut [u8]) -> Result<usize, SshError> {
        let ms = *self.read_ms.lock();
        self.read_from(buf, true, ms)
    }

    /// sends data.  Ok means taken, not delivered: the packets the core made of it at once (as far
    /// as the server's window let it) reached the socket through the connection's writer thread,
    /// and at most WRITE_QUEUE (256 KiB) still waits in the core for the window.  What waits
    /// becomes packets as the window opens, and the writer thread writes them in their order
    /// without this call waiting for them.  It blocks until then, at most set_timeouts' write
    /// time and until set_write_deadline's end (TimedOut: the data stays queued all the same; past
    /// that end already as it begins: TimedOut, nothing taken).  After eof or shutdown: Err (Reset),
    /// and a write waiting then gives up
    pub fn write(&self, data: &[u8]) -> Result<(), SshError> {
        let by = *self.write_by.lock();
        self.write_until(data, by)
    }

    /// write with the end `by` (None: none)
    fn write_until(&self, data: &[u8], by: Option<u64>) -> Result<(), SshError> {
        let id = self.id;
        let reset = || SshError::Net(NetError::new(NetErrorKind::Reset, 0));
        if self.shut.load(Ordering::Relaxed) {
            return Err(reset());
        }
        let within = self.write_ms.lock().map(|m| plat::time_us().saturating_add(m as u64 * 1000));
        let deadline = [within, by].into_iter().flatten().min();
        // (looked at with the connection locked, right before the core takes it: another channel may hold it
        // past the deadline, and a connection this side closed would drop it)
        let (took, mark) = self.inner.with_mark(|st| match &st.err {
            Some(e) => Err(e.clone()),
            None if st.core.dead() => Err(reset()),
            None if passed(by) => Err(timed_out()),
            None => {
                st.core.send(id, data);
                Ok(())
            }
        });
        took?;
        // what the core made of it reached the socket (the writer thread writes it; a socket
        // write that failed is the error, though the core took the data), then the window takes
        // the rest down to WRITE_QUEUE
        let shut = &self.shut;
        self.inner.wait_written(mark, deadline, &|st| st.err.is_some() || shut.load(Ordering::Relaxed))?;
        self.inner.wait(deadline, false, &mut |st| {
            st.err.is_some() || shut.load(Ordering::Relaxed) || !st.core.channel_open(id) || st.core.channel_pending(id) <= WRITE_QUEUE || st.chans.get(&id).is_none_or(|b| b.closed)
        })?;
        if let Some(e) = &self.inner.st.lock().err {
            return Err(e.clone());
        }
        if shut.load(Ordering::Relaxed) { Err(reset()) } else { Ok(()) }
    }

    /// no more input from this side (the program sees the end of its input)
    pub fn eof(&self) {
        let id = self.id;
        self.shut.store(true, Ordering::Relaxed);
        self.inner.with(|st| st.core.eof(id));
        // a write waiting on this channel gives up (Err)
        self.inner.cv.notify_all();
    }

    /// the terminal's new size (window-change)
    pub fn resize(&self, cols: u32, rows: u32) {
        let id = self.id;
        self.inner.with(|st| st.core.request(id, &Request::WindowChange { cols, rows }, false));
    }

    /// a signal for the program ("INT", "TERM", "KILL", ...: the name without SIG); OpenSSH's
    /// server acts on it since 8.9
    pub fn signal(&self, name: &str) {
        let id = self.id;
        self.inner.with(|st| st.core.request(id, &Request::Signal(String::from(name)), false));
    }

    /// waits until the program ended (its exit status or signal came, or the channel closed) or
    /// ms passed (None: no limit) -> the exit status (None: it ended by a signal, see
    /// exit_signal, or the server did not say).  The status and the end of the output (a read's
    /// Ok(0)) are separate: either may be seen first.
    pub fn wait_exit(&self, ms: Option<u32>) -> Result<Option<u32>, SshError> {
        let id = self.id;
        let deadline = ms.map(|m| plat::time_us().saturating_add(m as u64 * 1000));
        self.inner.wait(deadline, false, &mut |st| st.chans.get(&id).is_none_or(|b| b.status.is_some() || b.signal.is_some() || b.closed))?;
        Ok(self.exit_status())
    }

    /// the program's exit code once the server told it (None before, or after a signal)
    pub fn exit_status(&self) -> Option<u32> {
        self.inner.st.lock().chans.get(&self.id).and_then(|b| b.status)
    }

    /// the signal that ended the program, once the server told it
    pub fn exit_signal(&self) -> Option<String> {
        self.inner.st.lock().chans.get(&self.id).and_then(|b| b.signal.clone())
    }

    /// waits until both sides closed the channel (the server's close came), reading on after the
    /// end of the output, or ms passed (None: no limit; TimedOut)
    pub fn wait_closed(&self, ms: Option<u32>) -> Result<(), SshError> {
        let id = self.id;
        let deadline = ms.map(|m| plat::time_us().saturating_add(m as u64 * 1000));
        self.inner.wait(deadline, false, &mut |st| st.chans.get(&id).is_none_or(|b| b.closed))
    }

    /// whether both sides closed the channel
    pub fn is_closed(&self) -> bool {
        self.inner.st.lock().chans.get(&self.id).is_none_or(|b| b.closed)
    }

    /// closes the channel and waits (at most 5 s) for the server to close it too
    pub fn close(self) {
        let id = self.id;
        let d = plat::time_us().saturating_add(5_000_000);
        self.inner.with(|st| st.core.close(id));
        let _ = self.inner.wait(Some(d), false, &mut |st| st.chans.get(&id).is_none_or(|b| b.closed));
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        let id = self.id;
        self.inner.with(|st| abandon(st, id));
    }
}

fn net(e: SshError) -> NetError {
    match e {
        SshError::Net(n) => n,
        SshError::Disconnected(_) => NetError::new(NetErrorKind::Reset, 0),
        _ => NetError::new(NetErrorKind::Other, 0),
    }
}

/// a forwarded connection (or a session) as a stream: HTTP, TLS and the rest of netio go
/// through the tunnel
impl Stream for Channel {
    fn read(&self, buf: &mut [u8]) -> NetResult<usize> {
        Channel::read(self, buf).map_err(net)
    }
    fn write_all(&self, buf: &[u8]) -> NetResult<()> {
        Channel::write(self, buf).map_err(net)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        *self.read_ms.lock() = read_ms;
        *self.write_ms.lock() = write_ms;
    }
    fn set_write_deadline(&self, by: Option<u64>) {
        *self.write_by.lock() = by;
    }
    fn write_deadline(&self) -> Option<u64> {
        *self.write_by.lock()
    }
    fn write_all_by(&self, buf: &[u8], by: Option<u64>) -> NetResult<()> {
        self.write_until(buf, by).map_err(net)
    }
    fn shutdown(&self) {
        self.eof();
    }
    fn wait_readable(&self, ms: u32) -> bool {
        let id = self.id;
        let d = plat::time_us().saturating_add(ms as u64 * 1000);
        self.inner.wait(Some(d), false, &mut |st| st.chans.get(&id).is_none_or(|b| !b.out.is_empty() || b.eof)).is_ok()
    }
    fn write_now(&self, buf: &[u8]) -> Option<NetResult<usize>> {
        let (id, by) = (self.id, *self.write_by.lock());
        // the core takes it behind what waits there, as much as is left of WRITE_QUEUE; the connection's writer
        // thread sends it.  All is looked at with the connection locked, right before that: another thread's
        // eof, or the connection's close, would have the core drop what this says it took, and another
        // channel may hold the connection past the deadline
        Some(self.inner.with(|st| match &st.err {
            Some(e) => Err(net(e.clone())),
            None if !st.core.channel_sends(id) => Err(NetError::new(NetErrorKind::Reset, 0)),
            None if passed(by) => Ok(0),
            None => {
                let n = buf.len().min(WRITE_QUEUE.saturating_sub(st.core.channel_pending(id)));
                st.core.send(id, &buf[..n]);
                Ok(n)
            }
        }))
    }
}
