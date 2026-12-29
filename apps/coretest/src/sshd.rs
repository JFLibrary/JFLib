// sshd -- checks of netio::ssh: a small test server on netpkt::ssh's core (password and public
// key logins, exec with stdin and exit codes, a terminal and a shell, direct-tcpip), the client
// against it, OpenSSH key files; and --ssh-serve for tools/ssh_interop.py, where OpenSSH's own
// client logs in
//
// Test commands of the server: "echo TEXT" (TEXT and a newline), "sha256" (hex digest and
// length of stdin), "fail" (stderr "boom", exit 3); anything else exits 127.  With --shell
// (Linux, for the SSH push test) every command runs as `sh -c COMMAND` instead.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crypto::ed25519::Keypair;
use netio::ssh::{self, Client, HostKeyCheck, SshError, W};
use netio::Stream;
use plat::net::{IpAddr, SocketAddr, TcpListener, TcpStream};

use crate::T;

/// a key made by ssh-keygen -t ed25519 (a test vector, used nowhere else)
const KEY: &str = concat!(
    "-----BEGIN OPENSSH PRIVATE KEY-----\n",
    "b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW\n",
    "QyNTUxOQAAACD60RnCg8OZDvdZHgvLvR7l2yKg+01chvq+oT2hdvRwLwAAAJDX5tuO1+bb\n",
    "jgAAAAtzc2gtZWQyNTUxOQAAACD60RnCg8OZDvdZHgvLvR7l2yKg+01chvq+oT2hdvRwLw\n",
    "AAAECSjwexJOO9WJ/WNjkFXHTz2Mv6RDbEsp8c43ZxXauvKPrRGcKDw5kO91keC8u9HuXb\n",
    "IqD7TVyG+r6hPaF29HAvAAAACGNvcmV0ZXN0AQIDBAU=\n",
    "-----END OPENSSH PRIVATE KEY-----\n",
);
const KEY_PUB: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIPrRGcKDw5kO91keC8u9HuXbIqD7TVyG+r6hPaF29HAv coretest";
const KEY_FP: &str = "SHA256:qH4NJXwAF64ckBxSLD7cVnVAUSfBFgrxuoJZ/uH8z+o";

pub const USER: &str = "bc";
pub const PASSWORD: &str = "geheim-123";

/// who may log in: the password above, or one of these public key blobs
pub struct Logins {
    pub keys: Vec<Vec<u8>>,
}

fn blob_of(line: &str) -> Option<Vec<u8>> {
    let mut f = line.split_whitespace();
    (f.next()? == "ssh-ed25519").then_some(())?;
    crypto::b64::decode(f.next()?)
}

/// --shell: commands run in sh
static SHELL: AtomicBool = AtomicBool::new(false);

/// `sh -c cmd` with stdin -> stdout, stderr, exit code
fn shell(cmd: &str, stdin: &[u8]) -> (Vec<u8>, Vec<u8>, u32) {
    let c = plat::process::Command { program: "sh", args: &["-c", cmd], cwd: None, env: &[] };
    let Ok(mut ch) = c.spawn() else { return (Vec::new(), b"sh: cannot start\n".to_vec(), 127) };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let (mut sent, mut out_eof, mut err_eof) = (0usize, false, false);
    let mut buf = [0u8; 65536];
    loop {
        let mut busy = false;
        if sent < stdin.len() {
            match ch.write_stdin(&stdin[sent..]) {
                Ok(Some(n)) => {
                    sent += n;
                    busy = true;
                }
                Ok(None) => {}
                Err(_) => sent = stdin.len(),
            }
            if sent == stdin.len() {
                ch.close_stdin();
            }
        } else {
            ch.close_stdin();
        }
        if !out_eof {
            match ch.read_stdout(&mut buf) {
                Ok(Some(0)) | Err(_) => out_eof = true,
                Ok(Some(n)) => {
                    out.extend_from_slice(&buf[..n]);
                    busy = true;
                }
                Ok(None) => {}
            }
        }
        if !err_eof {
            match ch.read_stderr(&mut buf) {
                Ok(Some(0)) | Err(_) => err_eof = true,
                Ok(Some(n)) => {
                    err.extend_from_slice(&buf[..n]);
                    busy = true;
                }
                Ok(None) => {}
            }
        }
        if out_eof && err_eof {
            if let Ok(Some(code)) = ch.try_wait() {
                return (out, err, code as u32);
            }
        }
        if !busy {
            plat::sleep_ms(2);
        }
    }
}

/// the test commands
pub(crate) fn run_command(cmd: &str, stdin: &[u8]) -> (Vec<u8>, Vec<u8>, u32) {
    if SHELL.load(Ordering::Relaxed) {
        return shell(cmd, stdin);
    }
    if let Some(t) = cmd.strip_prefix("echo ") {
        return (format!("{}\n", t).into_bytes(), Vec::new(), 0);
    }
    // "both N": N bytes on stdout and N on stderr (at most 16 MiB)
    if let Some(n) = cmd.strip_prefix("both ").and_then(|n| n.parse::<usize>().ok()) {
        let n = n.min(16 << 20);
        return (alloc::vec![b'o'; n], alloc::vec![b'e'; n], 0);
    }
    match cmd {
        "sha256" => (format!("{} {}\n", crypto::hex(&crypto::sha256(stdin)), stdin.len()).into_bytes(), Vec::new(), 0),
        "fail" => (Vec::new(), b"boom\n".to_vec(), 3),
        _ => (Vec::new(), format!("{}: not found\n", cmd).into_bytes(), 127),
    }
}

/// what a finished command still has to send: stderr that send_ext could not take yet (it does
/// not wait as send's data does), then its exit status
pub(crate) struct Tail {
    pub err: Vec<u8>,
    pub code: u32,
}

/// sends what of a tail's stderr goes now; once all of it went, the exit status, EOF and close
/// -> whether the tail is done
pub(crate) fn send_tail(core: &mut netpkt::ssh::Core, id: u32, t: &mut Tail) -> bool {
    while !t.err.is_empty() {
        let n = core.send_ext(id, 1, &t.err);
        if n == 0 {
            return false;
        }
        t.err.drain(..n);
    }
    core.request(id, &netpkt::ssh::Request::ExitStatus(t.code), false);
    core.eof(id);
    core.close(id);
    true
}

/// one connection of the test server, on netpkt::ssh's core: logins (USER with PASSWORD or a
/// key of `logins`; the user "banners" gets banners without end and no answer), sessions with
/// exec (the test commands; "spew": output without end), a terminal and a shell that echoes
/// what it is sent ("exit" ends it with status 0, a signal ends it with that signal),
/// direct-tcpip to 127.0.0.1 (the bytes relayed both ways)
pub fn serve_conn(s: Box<dyn Stream>, host: &Keypair, logins: &Logins) -> Result<(), SshError> {
    use netpkt::ssh::{AuthMethod, Core, Event, Request};
    let mut cfg = netpkt::ssh::Config::default();
    cfg.ident = String::from("SSH-2.0-coretest_sshd");
    let mut core = Core::server(cfg, alloc::vec![netpkt::ssh::KeyPair::Ed25519(host.clone())], &plat::random_bytes());
    // per channel: the command, its stdin, a shell's line, spewing, what a finished command
    // still sends; relays of direct-tcpip
    struct Ch {
        cmd: Option<String>,
        stdin: Vec<u8>,
        shell: bool,
        line: Vec<u8>,
        spew: bool,
        tail: Option<Tail>,
    }
    let mut chans: alloc::collections::BTreeMap<u32, Ch> = alloc::collections::BTreeMap::new();
    let mut relays: alloc::collections::BTreeMap<u32, TcpStream> = alloc::collections::BTreeMap::new();
    let mut buf = alloc::vec![0u8; 65536];
    loop {
        for e in core.take_events() {
            match e {
                Event::AuthRequest { user, method } => match method {
                    _ if user == "banners" => {
                        for i in 0..4000 {
                            core.banner(&format!("banner {}\n", i));
                        }
                    }
                    AuthMethod::Password(p) if user == USER && p == PASSWORD => core.auth_accept(),
                    AuthMethod::PublicKey { alg, blob, signed, valid } if user == USER && logins.keys.contains(&blob) => {
                        if !signed {
                            core.auth_pk_ok(&alg, &blob);
                        } else if valid {
                            core.auth_accept();
                        } else {
                            core.auth_reject();
                        }
                    }
                    _ => core.auth_reject(),
                },
                Event::ChannelOpen { channel, kind } if kind == "session" => {
                    chans.insert(channel, Ch { cmd: None, stdin: Vec::new(), shell: false, line: Vec::new(), spew: false, tail: None });
                    core.accept_channel(channel);
                }
                Event::ChannelOpen { channel, kind } if kind == "direct-tcpip" => {
                    let target = core.channel_target(channel).map(|(h, p, _, _)| (String::from(h), p));
                    // (a port past 65535 is refused, not cut down to another one)
                    let conn = match target {
                        Some((h, p)) if h == "127.0.0.1" || h == "localhost" => u16::try_from(p).ok().and_then(|p| TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, p), 3000).ok()),
                        _ => None,
                    };
                    match conn {
                        Some(c) => {
                            c.set_read_timeout(Some(1));
                            relays.insert(channel, c);
                            core.accept_channel(channel);
                        }
                        None => core.refuse_channel(channel, 2, "connect failed"),
                    }
                }
                Event::ChannelOpen { channel, .. } => core.refuse_channel(channel, 3, "unknown channel type"),
                Event::ChannelRequest { channel, request, want_reply } => {
                    let ok = match (request, chans.get_mut(&channel)) {
                        (Request::Exec(x), Some(c)) => {
                            c.spew = x == "spew";
                            c.cmd = Some(x);
                            true
                        }
                        (Request::Shell, Some(c)) => {
                            c.shell = true;
                            core.send(channel, b"sshd> ");
                            true
                        }
                        (Request::Pty { .. } | Request::Env { .. } | Request::WindowChange { .. }, Some(_)) => true,
                        (Request::Signal(sig), Some(_)) => {
                            core.request(channel, &Request::ExitSignal(sig), false);
                            core.eof(channel);
                            core.close(channel);
                            true
                        }
                        _ => false,
                    };
                    if want_reply {
                        core.reply(channel, ok);
                    }
                }
                Event::Data { channel, data, .. } => {
                    if let Some(r) = relays.get(&channel) {
                        // the target gone: the channel ends (no byte lost in silence)
                        if r.write_all(&data).is_err() {
                            relays.remove(&channel);
                            core.close(channel);
                        }
                    } else if let Some(c) = chans.get_mut(&channel) {
                        if c.shell {
                            // echo, and a line "exit" ends the shell
                            core.send(channel, &data);
                            c.line.extend_from_slice(&data);
                            while let Some(at) = c.line.iter().position(|&b| b == b'\n' || b == b'\r') {
                                let l: Vec<u8> = c.line.drain(..=at).collect();
                                if l.trim_ascii() == b"exit" {
                                    core.request(channel, &Request::ExitStatus(0), false);
                                    core.eof(channel);
                                    core.close(channel);
                                }
                            }
                        } else {
                            c.stdin.extend_from_slice(&data);
                        }
                    }
                }
                Event::Eof { channel } => {
                    if let Some(r) = relays.get(&channel) {
                        r.shutdown();
                    } else if let Some(c) = chans.get_mut(&channel) {
                        if let (Some(cmd), false, None) = (&c.cmd, c.spew, &c.tail) {
                            let (out, err, code) = run_command(cmd, &c.stdin);
                            core.send(channel, &out);
                            // stderr and the end go below, as the window takes them
                            c.tail = Some(Tail { err, code });
                        }
                    }
                }
                Event::Closed { channel } => {
                    chans.remove(&channel);
                    relays.remove(&channel);
                }
                _ => {}
            }
        }
        // output without end, as the window takes it; finished commands' stderr and end
        for (id, c) in chans.iter_mut() {
            if c.spew && core.channel_pending(*id) < 65536 {
                core.send(*id, &[b'x'; 32768]);
            }
            if c.tail.as_mut().is_some_and(|t| send_tail(&mut core, *id, t)) {
                c.tail = None;
            }
        }
        // what the relayed connections sent
        let mut ended = Vec::new();
        for (id, r) in relays.iter() {
            match r.read(&mut buf) {
                Ok(0) => ended.push(*id),
                Ok(n) => core.send(*id, &buf[..n]),
                Err(e) if e.kind == plat::net::NetErrorKind::TimedOut => {}
                Err(_) => ended.push(*id),
            }
        }
        for id in ended {
            relays.remove(&id);
            core.eof(id);
            core.close(id);
        }
        let out = core.take_out();
        if !out.is_empty() {
            s.write_all(&out)?;
        }
        if core.dead() {
            return Ok(());
        }
        let busy = chans.values().any(|c| c.spew) || !relays.is_empty();
        s.set_timeouts(Some(if busy { 5 } else { 30_000 }), None);
        match s.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => core.push(&buf[..n]),
            Err(e) if e.kind == plat::net::NetErrorKind::TimedOut && busy => {}
            Err(e) => return Err(SshError::Net(e)),
        }
    }
}

fn host_key() -> Keypair {
    Keypair::from_seed(&crypto::sha256(b"coretest ssh host key"))
}

/// the same key for netpkt::ssh
pub(crate) fn host_key_pair() -> netpkt::ssh::KeyPair {
    netpkt::ssh::KeyPair::Ed25519(host_key())
}

/// a test server on a free loopback port for `n` connections -> its port
pub(crate) fn spawn(n: usize, logins: Arc<Logins>) -> u16 {
    let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) else { return 0 };
    let port = l.local_addr().map_or(0, |a| a.port);
    let _ = plat::thread_spawn(256 * 1024, Box::new(move || {
        for _ in 0..n {
            let Ok(Some((s, _))) = l.accept_timeout(10_000) else { return };
            s.set_read_timeout(Some(10_000));
            let _ = serve_conn(Box::new(s), &host_key(), &logins);
        }
    }));
    port
}

pub(crate) fn connect(port: u16, check: HostKeyCheck) -> Result<Client, SshError> {
    let s = TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), 3000)?;
    s.set_read_timeout(Some(10_000));
    Client::connect(Box::new(s), check)
}

pub fn run(t: &mut T) {
    // key files
    let k = ssh::private_key(KEY);
    t.check("OpenSSH private key read", k.is_some());
    let Some(k) = k else { return };
    t.eq("public key line", ssh::public_key_line(&k, "coretest"), String::from(KEY_PUB));
    t.eq("fingerprint like ssh-keygen -l", ssh::fingerprint(&blob_of(KEY_PUB).unwrap_or_default()), String::from(KEY_FP));
    t.check("broken key refused", ssh::private_key(&KEY.replace("IqD7TVyG", "IqD7TVyH")).is_none());
    let enc = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAACmFlczI1Ni1jdHIAAAAGYmNyeXB0AAAAGAAAABA=\n-----END OPENSSH PRIVATE KEY-----\n";
    t.check("encrypted key not read", ssh::private_key(enc).is_none());

    // user keys of the other types (the RSA key from fixed bytes: the same every run)
    let e256 = ssh::KeyPair::ecdsa(crypto::ecdsa::Curve::P256, &crypto::sha256(b"coretest user p256")).expect("p256");
    let mut st = crypto::sha256(b"coretest user rsa");
    let mut rnd = move |b: &mut [u8]| {
        for chunk in b.chunks_mut(32) {
            st = crypto::sha256(&st);
            chunk.copy_from_slice(&st[..chunk.len()]);
        }
    };
    let rsa = ssh::KeyPair::rsa(2048, &mut rnd).expect("rsa");
    let logins = Arc::new(Logins { keys: alloc::vec![blob_of(KEY_PUB).unwrap_or_default(), e256.blob(), rsa.blob()] });
    let port = spawn(24, logins);
    t.check("test server", port != 0);
    let host_fp = ssh::fingerprint(&W::default().str("ssh-ed25519").bytes(&host_key().public).0);

    // 1: learn the key, wrong password, password, commands
    match connect(port, HostKeyCheck::Any) {
        Ok(mut c) => {
            t.eq("host key fingerprint", c.host_key().fingerprint.clone(), host_fp.clone());
            t.eq("wrong password", c.auth_password(USER, "falsch").err(), Some(SshError::Auth));
            t.check("password login", c.auth_password(USER, PASSWORD).is_ok());
            match c.exec("echo hallo welt", b"", 1 << 20) {
                Ok(x) => {
                    t.eq("echo stdout", x.stdout, b"hallo welt\n".to_vec());
                    t.eq("echo status", x.status, Some(0));
                }
                Err(e) => t.check(&format!("echo: {}", e), false),
            }
            let big: Vec<u8> = (0..(3u32 << 20) + 17).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
            match c.exec("sha256", &big, 1 << 20) {
                Ok(x) => t.eq("3 MiB through stdin (windows, chunks)", String::from_utf8_lossy(&x.stdout).into_owned(), format!("{} {}\n", crypto::hex(&crypto::sha256(&big)), big.len())),
                Err(e) => t.check(&format!("sha256: {}", e), false),
            }
            match c.exec("fail", b"", 1 << 20) {
                Ok(x) => {
                    t.eq("exit code", x.status, Some(3));
                    t.eq("stderr", x.stderr, b"boom\n".to_vec());
                }
                Err(e) => t.check(&format!("fail: {}", e), false),
            }
            c.close();
        }
        Err(e) => t.check(&format!("connect: {}", e), false),
    }
    // 2: a pinned key that does not match
    match connect(port, HostKeyCheck::Pinned(String::from("SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"))) {
        Err(SshError::HostKey(fp)) => t.eq("wrong pin refused, key shown", fp, host_fp.clone()),
        Err(e) => t.check(&format!("wrong pin: {}", e), false),
        Ok(_) => t.check("wrong pin refused", false),
    }
    // 3: the pinned key and a public key login
    match connect(port, HostKeyCheck::Pinned(host_fp.clone())) {
        Ok(mut c) => {
            t.check("key login", c.auth_key(USER, &k).is_ok());
            t.eq("after key login", c.exec("echo ok", b"", 64).map(|x| x.stdout).unwrap_or_default(), b"ok\n".to_vec());
            c.close();
        }
        Err(e) => t.check(&format!("pinned: {}", e), false),
    }
    // 4: an unknown key
    match connect(port, HostKeyCheck::Pinned(host_fp)) {
        Ok(mut c) => {
            let other = Keypair::from_seed(&[7u8; 32]);
            t.eq("unknown key refused", c.auth_key(USER, &other).err(), Some(SshError::Auth));
            c.close();
        }
        Err(e) => t.check(&format!("unknown key: {}", e), false),
    }
    // 5: a server that sends banners instead of answering the login: the client stops
    match connect(port, HostKeyCheck::Any) {
        Ok(mut c) => {
            let r = c.auth_password("banners", "x");
            t.check(&format!("endless banners end the login ({:?})", r), matches!(r, Err(SshError::Protocol(_))));
        }
        Err(e) => t.check(&format!("banners: {}", e), false),
    }
    // 6: a command with endless output: the time limit ends exec
    match connect(port, HostKeyCheck::Any) {
        Ok(mut c) => {
            c.set_time_limit(Some(10_000));
            t.check("login within the time limit", c.auth_password(USER, PASSWORD).is_ok());
            c.set_time_limit(Some(1500));
            let t0 = plat::time_us();
            let r = c.exec("spew", b"", 1 << 16);
            let ms = (plat::time_us() - t0) / 1000;
            t.check(&format!("endless output ends at the time limit ({:?}, {} ms)", r.as_ref().err(), ms),
                    matches!(&r, Err(SshError::Net(e)) if e.kind == plat::net::NetErrorKind::TimedOut) && (1400..6000).contains(&ms));
        }
        Err(e) => t.check(&format!("spew: {}", e), false),
    }
    newer(t, port, &k, &e256, &rsa);
}

/// what came on a channel until `until` is in it, the end, or 5 s
fn read_until(ch: &ssh::Channel, until: &[u8]) -> Vec<u8> {
    let mut got = Vec::new();
    let mut buf = [0u8; 4096];
    let end = plat::time_us() + 5_000_000;
    while plat::time_us() < end && !got.windows(until.len().max(1)).any(|w| w == until) {
        match ch.read_timeout(&mut buf, Some(500)) {
            Ok(0) => break,
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(SshError::Net(e)) if e.kind == plat::net::NetErrorKind::TimedOut => {}
            Err(_) => break,
        }
    }
    got
}

/// key files of every type (encrypted too), logins with ECDSA and RSA keys, known_hosts, a
/// terminal and a shell, a signal, direct-tcpip (and a channel as a Stream), a new key exchange
fn newer(t: &mut T, port: u16, ed: &Keypair, e256: &ssh::KeyPair, rsa: &ssh::KeyPair) {
    use ssh::{KeyFileError, KeyPair, KnownHosts, Pty, Run};
    for (name, k) in [("ed25519", KeyPair::Ed25519(ed.clone())), ("ecdsa", e256.clone()), ("rsa", rsa.clone())] {
        let file = k.private_file_encrypted("t", b"pass phrase", &[3u8; 16], 4, 0x0102_0304).unwrap_or_default();
        t.check(&format!("{}: an encrypted key file read back", name), ssh::key_file(&file, Some("pass phrase")).is_ok_and(|b| b.blob() == k.blob()));
        t.eq(&format!("{}: a wrong passphrase", name), ssh::key_file(&file, Some("wrong")).err(), Some(KeyFileError::Passphrase));
        t.eq(&format!("{}: no passphrase", name), ssh::key_file(&file, None).err(), Some(KeyFileError::Passphrase));
        t.check(&format!("{}: the unencrypted file", name), ssh::key_file(&k.private_file("t"), None).is_ok_and(|b| b.blob() == k.blob()));
    }
    let host_blob = W::default().str("ssh-ed25519").bytes(&host_key().public).0;
    let host_fp = ssh::fingerprint(&host_blob);
    for (name, key) in [("ECDSA", e256), ("RSA (rsa-sha2-512 by server-sig-algs)", rsa)] {
        match connect(port, HostKeyCheck::Pinned(host_fp.clone())) {
            Ok(mut c) => {
                t.check(&format!("{} key login", name), c.auth_with(USER, key).is_ok());
                c.close();
            }
            Err(e) => t.check(&format!("{} login: {}", name, e), false),
        }
    }
    // known_hosts: the plain and the hashed line, a changed key, no line, a revoked key
    let plain = KnownHosts::line("127.0.0.1", port, &host_blob, None);
    let hashed = KnownHosts::line("127.0.0.1", port, &host_blob, Some(&[9u8; 20]));
    let other = W::default().str("ssh-ed25519").bytes(&Keypair::from_seed(&[5u8; 32]).public).0;
    let changed = KnownHosts::line("127.0.0.1", port, &other, None);
    let revoked = format!("@revoked * ssh-ed25519 {}\n{}", crypto::b64::encode(&host_blob), plain);
    let kh = |text: &str| HostKeyCheck::KnownHosts { hosts: KnownHosts::parse(text), host: String::from("127.0.0.1"), port };
    t.check("known_hosts: a plain line", connect(port, kh(&plain)).is_ok_and(|c| { c.close(); true }));
    t.check("known_hosts: a hashed line (ssh-keygen -H)", connect(port, kh(&hashed)).is_ok_and(|c| { c.close(); true }));
    t.check("known_hosts: another key of the type is refused", matches!(connect(port, kh(&changed)), Err(SshError::HostKey(fp)) if fp == host_fp));
    t.check("known_hosts: no line: UnknownHost with the key", matches!(connect(port, kh("")), Err(SshError::UnknownHost(k)) if k.fingerprint == host_fp && k.blob == host_blob));
    t.check("known_hosts: a revoked key is refused", matches!(connect(port, kh(&revoked)), Err(SshError::HostKey(_))));
    // one connection: terminal and shell, a signal, forwarding, a new key exchange
    let mut c = match connect(port, HostKeyCheck::Pinned(host_fp.clone())) {
        Ok(c) => c,
        Err(e) => return t.check(&format!("session: {}", e), false),
    };
    t.check("session: login", c.auth_password(USER, PASSWORD).is_ok());
    t.eq("the server's identification", c.server_ident(), String::from("SSH-2.0-coretest_sshd"));
    t.eq("the key exchange: mlkem768x25519-sha256", c.algorithms().kex, String::from("mlkem768x25519-sha256"));
    match c.session(Some(&Pty { term: String::from("xterm-256color"), cols: 80, rows: 24 }), Run::Shell) {
        Ok(ch) => {
            t.check("shell: the prompt", read_until(&ch, b"sshd> ").ends_with(b"sshd> "));
            let _ = ch.write(b"hallo tunnel\n");
            t.check("shell: what was typed comes back", read_until(&ch, b"hallo tunnel\n").ends_with(b"hallo tunnel\n"));
            ch.resize(120, 40);
            let _ = ch.write(b"exit\n");
            let _ = read_until(&ch, b"\x00never");
            t.eq("shell: exit status 0", ch.wait_exit(Some(5000)), Ok(Some(0)));
            // the close may come in a later read than the status and the end of the output:
            // wait_closed reads on past the end
            t.check("shell: closed", ch.wait_closed(Some(5000)).is_ok() && ch.is_closed());
        }
        Err(e) => t.check(&format!("shell: {}", e), false),
    }
    match c.session(None, Run::Shell) {
        Ok(ch) => {
            let _ = read_until(&ch, b"sshd> ");
            ch.signal("TERM");
            let _ = ch.wait_exit(Some(5000));
            t.eq("a signal ends the program (exit-signal)", ch.exit_signal(), Some(String::from("TERM")));
        }
        Err(e) => t.check(&format!("signal: {}", e), false),
    }
    // a short read is not held behind another thread's read of the socket (3000 ms): its deadline counts (a
    // system may end the wait 100 ms late)
    match (c.session(None, Run::Shell), c.session(None, Run::Shell)) {
        (Ok(a), Ok(b)) => {
            let _ = read_until(&a, b"sshd> ");
            let _ = read_until(&b, b"sshd> ");
            let a = Arc::new(a);
            let got: Arc<plat::sync::Mutex<Option<Result<Vec<u8>, SshError>>>> = Arc::new(plat::sync::Mutex::new(None));
            let (a2, got2) = (a.clone(), got.clone());
            let _ = plat::thread_spawn(64 * 1024, Box::new(move || {
                let mut b = [0u8; 64];
                let r = a2.read_timeout(&mut b, Some(3000)).map(|n| b[..n].to_vec());
                *got2.lock() = Some(r);
            }));
            plat::sleep_ms(50);
            let t0 = plat::time_us();
            let r = b.read_timeout(&mut [0u8; 64], Some(20));
            let took = (plat::time_us() - t0) / 1000;
            let timed_out = matches!(r, Err(SshError::Net(e)) if e.kind == plat::net::NetErrorKind::TimedOut);
            t.check(&format!("a 20 ms read while another thread reads: TimedOut after {} ms", took), timed_out && took < 1000);
            let _ = a.write(b"y\n");
            let end = plat::time_us() + 5_000_000;
            while got.lock().is_none() && plat::time_us() < end {
                plat::sleep_ms(10);
            }
            let r = got.lock().clone();
            t.check(&format!("... and the other thread's read ends with its data ({:?})", r), r == Some(Ok(b"y\n".to_vec())));
        }
        _ => t.check("two shells at once", false),
    }
    // direct-tcpip to an echo server on this computer, the second as a netio::Stream
    let echo = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok();
    let echo_port = echo.as_ref().and_then(|l| l.local_addr().ok()).map_or(0, |a| a.port);
    if let Some(l) = echo {
        let _ = plat::thread_spawn(64 * 1024, Box::new(move || {
            for _ in 0..2 {
                let Ok(Some((s, _))) = l.accept_timeout(10_000) else { return };
                let mut b = [0u8; 4096];
                while let Ok(n) = s.read(&mut b) {
                    if n == 0 || s.write_all(&b[..n]).is_err() {
                        break;
                    }
                }
            }
        }));
    }
    match c.forward("127.0.0.1", echo_port) {
        Ok(ch) => {
            let _ = ch.write(b"durch den Tunnel");
            t.check("direct-tcpip: the echo comes back", read_until(&ch, b"Tunnel").ends_with(b"durch den Tunnel"));
            ch.close();
        }
        Err(e) => t.check(&format!("direct-tcpip: {}", e), false),
    }
    match c.forward("127.0.0.1", echo_port) {
        Ok(ch) => {
            let st: Box<dyn Stream> = Box::new(ch);
            let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
            let ok = st.write_all(&big).is_ok();
            let mut back = Vec::new();
            let mut b = [0u8; 65536];
            st.set_timeouts(Some(5000), None);
            while back.len() < big.len() {
                match st.read(&mut b) {
                    Ok(n) if n > 0 => back.extend_from_slice(&b[..n]),
                    _ => break,
                }
            }
            t.check("direct-tcpip as a Stream: 300 kB there and back", ok && back == big);
        }
        Err(e) => t.check(&format!("direct-tcpip stream: {}", e), false),
    }
    t.check("direct-tcpip: a port nobody listens on is refused", matches!(c.forward("127.0.0.1", 1), Err(SshError::Protocol(_))));
    c.rekey();
    t.eq("after a new key exchange", c.exec("echo neu", b"", 64).map(|x| x.stdout).unwrap_or_default(), b"neu\n".to_vec());
    // stderr after more stdout than the window takes: none of it lost, the status after it
    let x = c.exec("both 3000000", b"", 4 << 20);
    t.check(&format!("3 MB on stdout and on stderr: all of both ({:?})", x.as_ref().map(|x| (x.stdout.len(), x.stderr.len(), x.status))),
            x.as_ref().is_ok_and(|x| x.stdout.len() == 3_000_000 && x.stderr.len() == 3_000_000 && x.stderr.iter().all(|&b| b == b'e') && x.status == Some(0)));
    c.close();
    // a socket write that fails is the write's error (not Ok because the core took the bytes)
    let flaky = || Flaky::connect(port).and_then(|(f, k)| Ok((Client::connect(Box::new(f), HostKeyCheck::Pinned(host_fp.clone()))?, k)));
    match flaky() {
        Ok((mut c, k)) => {
            t.check("a socket that breaks: login", c.auth_password(USER, PASSWORD).is_ok());
            match c.session(None, Run::Shell) {
                Ok(ch) => {
                    let _ = read_until(&ch, b"sshd> ");
                    k.broken.store(true, Ordering::Relaxed);
                    t.check("a write whose socket write failed is an error", matches!(ch.write(b"x\n"), Err(SshError::Net(_))));
                    t.check("... and so is the next", ch.write(b"y\n").is_err());
                }
                Err(e) => t.check(&format!("a socket that breaks: {}", e), false),
            }
        }
        Err(e) => t.check(&format!("a socket that breaks: {}", e), false),
    }
    // a socket that takes nothing: the tunnel's write time bounds the socket write too
    let is_timeout = |r: &Result<(), plat::net::NetError>| matches!(r, Err(e) if e.kind == plat::net::NetErrorKind::TimedOut);
    match flaky() {
        Ok((mut c, k)) => {
            let ch = c.auth_password(USER, PASSWORD).and_then(|_| c.session(None, Run::Shell));
            match ch {
                Ok(ch) => {
                    let _ = read_until(&ch, b"sshd> ");
                    let st: &dyn Stream = &ch;
                    st.set_timeouts(None, Some(100));
                    k.stall.store(true, Ordering::Relaxed);
                    let t0 = plat::time_us();
                    let r = st.write_all(b"x\n");
                    let took = (plat::time_us() - t0) / 1000;
                    t.check(&format!("a stalled socket: a write with 100 ms ends TimedOut after {} ms", took), is_timeout(&r) && took < 1000);
                }
                Err(e) => t.check(&format!("a stalled socket: {}", e), false),
            }
        }
        Err(e) => t.check(&format!("a stalled socket: {}", e), false),
    }
    // a socket that takes a little at a time (each partial write waits anew, longer than the
    // write time is): the write time still bounds the write, and the rest goes out in its order,
    // the stream intact
    match flaky() {
        Ok((mut c, k)) => match c.auth_password(USER, PASSWORD).and_then(|_| c.session(None, Run::Shell)) {
            Ok(ch) => {
                let _ = read_until(&ch, b"sshd> ");
                let st: &dyn Stream = &ch;
                st.set_timeouts(Some(5000), Some(200));
                k.trickle.store(true, Ordering::Relaxed);
                let t0 = plat::time_us();
                let r = st.write_all(&alloc::vec![b'a'; 200_000]);
                let took = (plat::time_us() - t0) / 1000;
                t.check(&format!("a socket that takes 4 KiB per 150 ms: 200 kB with 200 ms end TimedOut after {} ms", took), is_timeout(&r) && took < 400);
                k.trickle.store(false, Ordering::Relaxed);
                st.set_timeouts(Some(5000), Some(5000));
                let ok = st.write_all(b"\nweiter\n").is_ok();
                // the shell's echo: every byte once, in order
                let mut want = alloc::vec![b'a'; 200_000];
                want.extend_from_slice(b"\nweiter\n");
                let back = read_until(&ch, b"weiter\n");
                t.check(&format!("... the rest goes out in order, the session intact ({} of {} bytes back)", back.len(), want.len()), ok && back == want);
            }
            Err(e) => t.check(&format!("a slow socket: {}", e), false),
        },
        Err(e) => t.check(&format!("a slow socket: {}", e), false),
    }
    // write_now on a channel: taken at once and echoed, nothing past the write deadline, an error after eof
    match flaky().map(|(c, _)| c).and_then(|mut c| c.auth_password(USER, PASSWORD).and_then(|_| c.session(None, Run::Shell)).map(|ch| (c, ch))) {
        Ok((_c, ch)) => {
            let _ = read_until(&ch, b"sshd> ");
            let st: &dyn Stream = &ch;
            let first = st.write_now(b"jetzt\n");
            let back = read_until(&ch, b"jetzt\n");
            st.set_write_deadline(Some(plat::time_us()));
            let late = st.write_now(b"x");
            st.set_write_deadline(None);
            ch.eof();
            let after = st.write_now(b"x");
            t.check(&format!("a channel's write_now: {first:?}, past the deadline {late:?}, after eof {:?}", after.as_ref().map(|r| r.is_err())), first == Some(Ok(6)) && back == b"jetzt\n" && late == Some(Ok(0)) && matches!(after, Some(Err(_))));
        }
        Err(e) => t.check(&format!("a channel's write_now: {}", e), false),
    }
    // ... to a program that reads nothing: no more than 256 KiB wait for its window, whatever one call brings,
    // and what it said it took beside another thread's eof is what the program got
    write_now_bounds(t, &flaky);
    // the same socket under a write deadline: the write ends by it whatever the write time is, one
    // that begins after it takes nothing, and without it writes go on as before
    match flaky() {
        Ok((mut c, k)) => match c.auth_password(USER, PASSWORD).and_then(|_| c.session(None, Run::Shell)) {
            Ok(ch) => {
                let _ = read_until(&ch, b"sshd> ");
                let st: &dyn Stream = &ch;
                st.set_timeouts(Some(5000), Some(5000));
                k.trickle.store(true, Ordering::Relaxed);
                let t0 = plat::time_us();
                st.set_write_deadline(Some(t0 + 200_000));
                let r = st.write_all(&alloc::vec![b'a'; 200_000]);
                let took = (plat::time_us() - t0) / 1000;
                let late = st.write_all(b"zu spaet");
                k.trickle.store(false, Ordering::Relaxed);
                st.set_write_deadline(None);
                let ok = st.write_all(b"\nweiter\n").is_ok();
                let mut want = alloc::vec![b'a'; 200_000];
                want.extend_from_slice(b"\nweiter\n");
                let back = read_until(&ch, b"weiter\n");
                t.check(&format!("a write deadline of 200 ms on that socket (a write time of 5 s): TimedOut after {took} ms, a write after it takes nothing, without it the next goes on ({} of {} bytes back)", back.len(), want.len()), is_timeout(&r) && (150..1500).contains(&took) && is_timeout(&late) && ok && back == want);
            }
            Err(e) => t.check(&format!("a write deadline: {}", e), false),
        },
        Err(e) => t.check(&format!("a write deadline: {}", e), false),
    }
    // shutdown on a channel whose write waits (the socket takes nothing): the write gives up at
    // once (an SSH connection through the channel ends its writer so)
    match flaky() {
        Ok((mut c, k)) => match c.auth_password(USER, PASSWORD).and_then(|_| c.session(None, Run::Shell)) {
            Ok(ch) => {
                let _ = read_until(&ch, b"sshd> ");
                k.stall.store(true, Ordering::Relaxed);
                let ch = Arc::new(ch);
                let ch2 = ch.clone();
                let _ = plat::thread_spawn(64 * 1024, Box::new(move || {
                    plat::sleep_ms(100);
                    Stream::shutdown(&*ch2);
                }));
                let t0 = plat::time_us();
                let r = ch.write(b"x\n");
                let took = (plat::time_us() - t0) / 1000;
                t.check(&format!("shutdown while a write waits: it gives up after {} ms ({:?})", took, r.as_ref().err()), r.is_err() && took < 1000);
                t.check("... and a write after it fails", ch.write(b"y").is_err());
            }
            Err(e) => t.check(&format!("shutdown during a write: {}", e), false),
        },
        Err(e) => t.check(&format!("shutdown during a write: {}", e), false),
    }
    // a socket write that is stuck holds no caller: a short read ends in time
    match flaky() {
        Ok((mut c, k)) => {
            let chs = c.auth_password(USER, PASSWORD).and_then(|_| Ok((c.session(None, Run::Shell)?, c.session(None, Run::Shell)?)));
            match chs {
                Ok((a, b)) => {
                    let _ = read_until(&a, b"sshd> ");
                    let _ = read_until(&b, b"sshd> ");
                    k.stall.store(true, Ordering::Relaxed);
                    let t0 = plat::time_us();
                    a.eof();
                    plat::sleep_ms(50);
                    let r = b.read_timeout(&mut [0u8; 64], Some(50));
                    let took = (plat::time_us() - t0) / 1000;
                    let timed_out = matches!(r, Err(SshError::Net(e)) if e.kind == plat::net::NetErrorKind::TimedOut);
                    t.check(&format!("eof and a 50 ms read while the socket write is stuck: TimedOut after {} ms", took), timed_out && took < 300);
                    t.check("... and the stuck write ends with the socket's error (the next write gives it)", b.write(b"z").is_err());
                }
                Err(e) => t.check(&format!("a stuck write: {}", e), false),
            }
        }
        Err(e) => t.check(&format!("a stuck write: {}", e), false),
    }
}

/// a channel's write_now takes no more than fits (a window of 2 MiB, then 256 KiB that wait for it), however much a
/// call brings, then nothing; and all it said it took reaches the program, also where another thread ends the
/// input meanwhile
fn write_now_bounds(t: &mut T, flaky: &dyn Fn() -> Result<(Client, Arc<Knobs>), SshError>) {
    use ssh::Run;
    // (the program says how many bytes came)
    let exec = |c: &Client| c.session(None, Run::Exec(String::from("sha256")));
    match flaky() {
        Ok((mut c, k)) => match c.auth_password(USER, PASSWORD).and_then(|_| exec(&c)) {
            Ok(ch) => {
                let st: &dyn Stream = &ch;
                k.stall.store(true, Ordering::Relaxed);
                let part = alloc::vec![b'a'; 3 << 20];
                // (100 calls at most: one that always takes something ends with the last count, no Ok(0))
                let (mut taken, mut last) = (Vec::new(), None);
                while taken.len() < 100 {
                    last = st.write_now(&part);
                    match last {
                        Some(Ok(n @ 1..)) => taken.push(n),
                        _ => break,
                    }
                }
                let (all, most) = (taken.iter().sum::<usize>(), taken.iter().max().copied().unwrap_or(0));
                t.check(&format!("a channel's write_now with a socket that stalls: {all} bytes in {} calls of {most} at most, then {last:?}", taken.len()), last == Some(Ok(0)) && all == (2 << 20) + (256 << 10) && most == 256 << 10);
            }
            Err(e) => t.check(&format!("write_now with a socket that stalls: {}", e), false),
        },
        Err(e) => t.check(&format!("write_now with a socket that stalls: {}", e), false),
    }
    let Ok((mut c, _)) = flaky() else { return t.check("write_now beside an eof: connect", false) };
    let login = c.auth_password(USER, PASSWORD).is_ok();
    // Each round: the writer has had a first call succeed and waits; both go on together, the writer call after
    // call until one is refused, the eof a little later each round.  A round counts as one of both at once when
    // the eof's call and one of the writer's last two (the last that took bytes, the refused one) overlap, from
    // its beginning to its end; rounds until 150 did (the system may run one after the other)
    let (mut runs, mut at_once, mut bad) = (0u32, 0, None);
    while runs < 500 && at_once < 150 && bad.is_none() {
        let Ok(ch) = exec(&c) else {
            bad = Some((false, None, None));
            break;
        };
        let ch = Arc::new(ch);
        let (ready, go) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        // (the bytes taken, when the last call that took some and the refused one began and ended)
        let seen = Arc::new(plat::sync::Mutex::new(None));
        let (c2, r2, g2, s2) = (ch.clone(), ready.clone(), go.clone(), seen.clone());
        let w = plat::thread_spawn(0, Box::new(move || {
            let mut taken = match Stream::write_now(&*c2, &[b'x'; 10]) {
                Some(Ok(n @ 1..)) => n,
                _ => return,
            };
            r2.store(true, Ordering::SeqCst);
            let t0 = plat::time_us();
            while !g2.load(Ordering::SeqCst) && plat::time_us() - t0 < 5_000_000 {
                core::hint::spin_loop();
            }
            let mut last = (0, 0);
            while plat::time_us() - t0 < 5_000_000 {
                let from = plat::time_us();
                let r = Stream::write_now(&*c2, &[b'x'; 10]);
                let to = plat::time_us();
                match r {
                    // (a call that took nothing is no call that took bytes)
                    Some(Ok(0)) => {}
                    Some(Ok(n)) => (taken, last) = (taken + n, (from, to)),
                    _ => {
                        *s2.lock() = Some((taken, last, (from, to)));
                        return;
                    }
                }
            }
        }));
        // (no thread: nothing to wait for)
        let Some(w) = w else {
            bad = Some((false, None, None));
            break;
        };
        let t0 = plat::time_us();
        while !ready.load(Ordering::SeqCst) && plat::time_us() - t0 < 5_000_000 {
            core::hint::spin_loop();
        }
        let first = ready.load(Ordering::SeqCst);
        go.store(true, Ordering::SeqCst);
        let t0 = plat::time_us();
        while plat::time_us() - t0 < (runs % 40) as u64 * 3 {
            core::hint::spin_loop();
        }
        let from = plat::time_us();
        ch.eof();
        let to = plat::time_us();
        w.join();
        let got = String::from_utf8_lossy(&read_until(&ch, b"\n")).trim().rsplit(' ').next().and_then(|n| n.parse::<usize>().ok());
        runs += 1;
        let seen = *seen.lock();
        match seen {
            Some((taken, last, refused)) if first && got == Some(taken) => {
                let meets = |(a, b): (u64, u64)| a <= to && b >= from;
                at_once += (meets(last) || meets(refused)) as u32;
            }
            _ => bad = Some((first, seen.map(|s| s.0), got)),
        }
    }
    t.check(&format!("what a channel's write_now took beside another thread's eof is what the program got ({runs} rounds, {at_once} of both at once; another (first call, taken, got): {bad:?})"), login && at_once == 150 && bad.is_none());
    // a channel kept past the connection's close takes nothing more
    let Ok(ch) = exec(&c) else { return t.check("write_now after the connection's close: a channel", false) };
    c.close();
    let (now, write) = (Stream::write_now(&ch, b"x"), ch.write(b"x"));
    t.check(&format!("a channel after its connection's close: write_now {now:?}, write {:?}", write.as_ref().map_err(|e| format!("{e}"))), matches!(now, Some(Err(_))) && write.is_err());
}

/// a socket that misbehaves when told (Knobs)
struct Flaky {
    s: TcpStream,
    k: Arc<Knobs>,
    /// the write time set (u32::MAX: none)
    write_ms: AtomicU32,
}

#[derive(Default)]
struct Knobs {
    /// writes fail
    broken: AtomicBool,
    /// writes take nothing: TimedOut after the write time (2 s without one)
    stall: AtomicBool,
    /// writes take 4 KiB at a time, each after waiting (its write time, at most 150 ms), as
    /// TcpStream::write_all's partial writes do on a slow link
    trickle: AtomicBool,
}

impl Flaky {
    fn connect(port: u16) -> Result<(Flaky, Arc<Knobs>), SshError> {
        let s = TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), 3000)?;
        let k = Arc::new(Knobs::default());
        Ok((Flaky { s, k: k.clone(), write_ms: AtomicU32::new(u32::MAX) }, k))
    }
}

impl Stream for Flaky {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.s.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        let ms = self.write_ms.load(Ordering::Relaxed);
        if self.k.broken.load(Ordering::Relaxed) {
            return Err(plat::net::NetError::new(plat::net::NetErrorKind::Reset, 0));
        }
        if self.k.stall.load(Ordering::Relaxed) {
            plat::sleep_ms(if ms == u32::MAX { 2000 } else { ms });
            return Err(plat::net::NetError::new(plat::net::NetErrorKind::TimedOut, 0));
        }
        let mut buf = buf;
        while self.k.trickle.load(Ordering::Relaxed) && !buf.is_empty() {
            let n = buf.len().min(4096);
            plat::sleep_ms(ms.min(150));
            self.s.write_all(&buf[..n])?;
            buf = &buf[n..];
        }
        self.s.write_all(buf)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.write_ms.store(write_ms.unwrap_or(u32::MAX), Ordering::Relaxed);
        Stream::set_timeouts(&self.s, read_ms, write_ms)
    }
}

/// --ssh-serve PORT [--authorized FILE] [--hostkey-out FILE] [--shell]: the test server for
/// OpenSSH's client (and, with --shell, for the SSH push of bc-server)
pub fn serve(port: u16) -> i32 {
    SHELL.store(plat::args().iter().any(|a| a == "--shell") && cfg!(target_os = "linux"), Ordering::Relaxed);
    let mut keys = Vec::new();
    if let Some(f) = plat::arg_value("--authorized") {
        for line in String::from_utf8_lossy(&plat::read_file(&f).unwrap_or_default()).lines() {
            if let Some(b) = blob_of(line) {
                keys.push(b);
            }
        }
    }
    if let Some(f) = plat::arg_value("--hostkey-out") {
        plat::write_file(&f, format!("{}\n", ssh::public_key_line(&host_key(), "coretest-host")).as_bytes());
    }
    let logins = Arc::new(Logins { keys });
    let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, port)) else { return 1 };
    plat::write_stdout(b"ready\n");
    loop {
        let Ok(Some((s, _))) = l.accept_timeout(60_000) else { return 0 };
        let lg = logins.clone();
        let _ = plat::thread_spawn(256 * 1024, Box::new(move || {
            s.set_read_timeout(Some(30_000));
            if let Err(e) = serve_conn(Box::new(s), &host_key(), &lg) {
                plat::write_stderr(format!("ssh: {}\n", e).as_bytes());
            }
        }));
    }
}

/// --ssh-key FILE: the public line of an OpenSSH private key file (or exit 1)
pub fn key_line(file: &str) -> i32 {
    match plat::read_file(file).and_then(|b| ssh::private_key(&String::from_utf8_lossy(&b))) {
        Some(k) => {
            plat::write_stdout(format!("{}\n", ssh::public_key_line(&k, "")).as_bytes());
            0
        }
        None => 1,
    }
}

/// --ssh-client PORT --user U --key FILE [--pass P] --known FILE [--kex K] [--cipher C]
/// [--hostkey H] [--mac M] [--forward N]: netio's client against an SSH server on 127.0.0.1 (OpenSSH's
/// sshd in tools/ssh_check.py): known_hosts, a key file (encrypted with P), exec (output, 1 MiB
/// of stdin, exit code, stderr), a terminal, a shell, a signal, direct-tcpip to 127.0.0.1:N (an
/// echo server), a new key exchange; one line a check -> the number that failed
#[cfg(not(target_os = "android"))]
pub fn client_tool(port: u16) -> i32 {
    use ssh::{Config, KnownHosts, Pty, Run};
    let arg = |n: &str| plat::arg_value(n).unwrap_or_default();
    let mut failed = 0;
    let mut check = |ok: bool, what: &str| {
        plat::write_stdout(format!("{} {}\n", if ok { "ok  " } else { "FAIL" }, what).as_bytes());
        failed += !ok as i32;
    };
    let mut cfg = Config::default();
    let one = |v: &str| alloc::vec![String::from(v)];
    if !arg("--kex").is_empty() {
        cfg.ssh.kex = one(&arg("--kex"));
    }
    if !arg("--cipher").is_empty() {
        cfg.ssh.ciphers = one(&arg("--cipher"));
    }
    if !arg("--hostkey").is_empty() {
        cfg.ssh.host_key_algs = one(&arg("--hostkey"));
    }
    if !arg("--mac").is_empty() {
        cfg.ssh.macs = one(&arg("--mac"));
    }
    let known = KnownHosts::parse(&String::from_utf8_lossy(&plat::read_file(&arg("--known")).unwrap_or_default()));
    let pass = plat::arg_value("--pass");
    let key = match ssh::key_file(&String::from_utf8_lossy(&plat::read_file(&arg("--key")).unwrap_or_default()), pass.as_deref()) {
        Ok(k) => k,
        Err(e) => {
            check(false, &format!("key file: {}", e));
            return failed;
        }
    };
    let s = match TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), 3000) {
        Ok(s) => s,
        Err(e) => {
            check(false, &format!("connect: {}", e));
            return failed;
        }
    };
    let mut c = match Client::connect_with(Box::new(s), HostKeyCheck::KnownHosts { hosts: known, host: String::from("127.0.0.1"), port }, &cfg) {
        Ok(c) => c,
        Err(e) => {
            check(false, &format!("key exchange: {}", e));
            return failed;
        }
    };
    let a = c.algorithms();
    check(true, &format!("key exchange {} / {} / {} with {}", a.kex, a.enc_cs, a.host_key, c.server_ident()));
    c.set_time_limit(Some(20_000));
    let r = c.auth_with(&arg("--user"), &key);
    check(r.is_ok(), &format!("login with a {} key ({:?})", key.key_type(), r.err()));
    let x = c.exec("echo hallo von netio", b"", 1 << 16);
    check(x.as_ref().is_ok_and(|x| x.stdout == b"hallo von netio\n" && x.status == Some(0)), &format!("exec ({:?})", x.as_ref().map(|x| String::from_utf8_lossy(&x.stdout).into_owned())));
    let big: Vec<u8> = (0..(1u32 << 20)).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
    let x = c.exec("sha256sum", &big, 1 << 16);
    let want = format!("{}  -\n", crypto::hex(&crypto::sha256(&big)));
    check(x.as_ref().is_ok_and(|x| x.stdout == want.as_bytes()), "1 MiB through stdin (sha256sum)");
    let x = c.exec("echo boom >&2; exit 3", b"", 1 << 16);
    check(x.as_ref().is_ok_and(|x| x.status == Some(3) && x.stderr == b"boom\n"), "exit code and stderr");
    match c.session(Some(&Pty { term: String::from("xterm-256color"), cols: 100, rows: 30 }), Run::Exec(String::from("echo $TERM; stty size; tty"))) {
        Ok(ch) => {
            let out = String::from_utf8_lossy(&read_until(&ch, b"\x00never")).into_owned();
            check(out.contains("xterm-256color") && out.contains("30 100") && out.contains("/dev/pts/"), &format!("a terminal ({:?})", out.trim()));
        }
        Err(e) => check(false, &format!("terminal: {}", e)),
    }
    match c.session(Some(&Pty { term: String::from("xterm"), cols: 80, rows: 24 }), Run::Shell) {
        Ok(ch) => {
            let _ = ch.write(b"echo shell-$((6*7)); exit 0\n");
            let out = String::from_utf8_lossy(&read_until(&ch, b"\x00never")).into_owned();
            let st = ch.wait_exit(Some(5000));
            check(out.contains("shell-42") && st == Ok(Some(0)), &format!("a login shell ({:?}, {:?})", out.lines().last(), st));
        }
        Err(e) => check(false, &format!("shell: {}", e)),
    }
    match c.session(None, Run::Exec(String::from("sleep 30"))) {
        Ok(ch) => {
            plat::sleep_ms(300);
            ch.signal("TERM");
            let st = ch.wait_exit(Some(5000));
            check(ch.exit_signal().as_deref() == Some("TERM"), &format!("a signal (exit-signal {:?}, status {:?})", ch.exit_signal(), st));
        }
        Err(e) => check(false, &format!("signal: {}", e)),
    }
    // no --forward: no tunnel to try; one that is not a port is a failure
    let forward = plat::arg_value("--forward").map(|p| p.parse::<u16>().map_err(|_| p));
    if let Some(Err(p)) = &forward {
        check(false, &format!("--forward {:?}: not a port", p));
    }
    if let Some(Ok(fp)) = forward {
        match c.forward("127.0.0.1", fp) {
            Ok(ch) => {
                let _ = ch.write(b"durch den Tunnel");
                check(read_until(&ch, b"Tunnel").ends_with(b"durch den Tunnel"), "direct-tcpip (ssh -L)");
                ch.close();
            }
            Err(e) => check(false, &format!("direct-tcpip: {}", e)),
        }
    }
    c.rekey();
    let x = c.exec("echo nach rekey", b"", 64);
    check(x.as_ref().is_ok_and(|x| x.stdout == b"nach rekey\n"), "exec after a new key exchange");
    c.close();
    failed
}

