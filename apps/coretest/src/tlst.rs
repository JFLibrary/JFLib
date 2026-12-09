// tlst -- netio's TLS 1.3 subset and X.509: the key schedule against RFC 8448, certificates
// built, parsed and checked, mutual TLS over loopback (large data both ways), refusals (other
// CA, no client certificate, wrong name, wrong pin, expired), HTTPS through netio
//
// Also the --tls-* file modes for tools/tls_interop.py (OpenSSL in WSL).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crypto::ed25519::Keypair;
use netio::tls::{self, ClientConfig, Identity, ServerConfig, TlsError, Trust};
use netio::x509::{verify_chain, Cert, CertBuilder, Usage};
use netio::Stream;
use plat::net::{IpAddr, SocketAddr, TcpListener, TcpStream};

use crate::T;

const NOW: i64 = 1_791_000_000;

fn hx(s: &str) -> Vec<u8> {
    crypto::unhex(s).unwrap_or_default()
}

pub struct Pki {
    pub ca: Cert,
    pub server: Identity,
    pub client: Identity,
}

/// a CA, a server certificate (localhost, 127.0.0.1) and a client certificate
pub fn pki(seed: u8) -> Pki {
    let ca_key = Keypair::from_seed(&[seed; 32]);
    let ca_der = CertBuilder {
        serial: [seed; 16],
        cn: format!("Test CA {}", seed),
        org: String::from("JFLib"),
        not_before: NOW - 86_400,
        not_after: NOW + 3650 * 86_400,
        public_key: ca_key.public,
        is_ca: true,
        ..CertBuilder::default()
    }
    .sign(None, &ca_key);
    let ca = Cert::parse(&ca_der).unwrap_or_default();
    let issue = |s: u8, cn: &str, server: bool| {
        let key = Keypair::from_seed(&[s; 32]);
        let der = CertBuilder {
            serial: [s; 16],
            cn: String::from(cn),
            not_before: NOW - 3600,
            not_after: NOW + 365 * 86_400,
            public_key: key.public,
            dns: if server { alloc::vec![String::from("localhost")] } else { Vec::new() },
            ips: if server { alloc::vec![netio::x509::IpAddr::LOCALHOST_V4] } else { Vec::new() },
            server_auth: server,
            client_auth: !server,
            ..CertBuilder::default()
        }
        .sign(Some(&ca), &ca_key);
        Identity { chain: alloc::vec![der], key: key.into() }
    };
    Pki { server: issue(seed + 1, "localhost", true), client: issue(seed + 2, "agent-1", false), ca }
}

pub fn run(t: &mut T) {
    schedule(t);
    certs(t);
    restricted_cas(t);
    loopback(t);
    empty_records(t);
    answers_behind_a_writer(t);
    answers_of_two_readers(t);
    writer_results_apart(t);
    writer_carried_by_another(t);
    writers_sealed_together(t);
    writer_waits_for_its_turn(t);
    empty_write(t);
    write_deadline(t);
    write_after_the_deadline(t);
    deadline_behind_a_writer(t);
    turn_after_the_deadline(t);
    deadline_goes_along(t);
    deadline_taken_off_meanwhile(t);
    deadline_before_its_turn(t);
    transport_deadline_kept(t);
    many_requests_one_answer(t);
    finished_that_does_not_go(t);
    last_word(t);
    half_close(t);
    end_beside_a_shutdown(t);
    shutdown_beside_a_writer(t);
    nothing_after_a_fatal_error(t);
    shutdown_beside_a_read(t);
    read_time_after_a_try(t);
    answer_without_room(t);
    fatal_error_ends_the_transport(t);
    nothing_sealed_after_an_error(t);
    nothing_left_behind_an_error(t);
    server_records(t);
    client_extensions(t);
    https(t);
}

/// a CA certificate below `root` (None: its own root) with further extensions
fn ca_with(seed: u8, root: Option<(&Cert, &Keypair)>, extra: &[Vec<u8>]) -> (Cert, Keypair) {
    let key = Keypair::from_seed(&[seed; 32]);
    let b = CertBuilder {
        serial: [seed; 16],
        cn: format!("Restricted CA {}", seed),
        not_before: NOW - 86_400,
        not_after: NOW + 3650 * 86_400,
        public_key: key.public,
        is_ca: true,
        ..CertBuilder::default()
    };
    let der = match root {
        Some((c, k)) => b.sign_ext(Some(c), k, extra),
        None => b.sign_ext(None, &key, extra),
    };
    (Cert::parse(&der).unwrap_or_default(), key)
}

/// a server certificate for `dns`, issued by `ca`
fn leaf_of(seed: u8, dns: &str, ca: &Cert, ca_key: &Keypair) -> Cert {
    let key = Keypair::from_seed(&[seed; 32]);
    let der = CertBuilder {
        serial: [seed; 16],
        cn: String::from(dns),
        not_before: NOW - 3600,
        not_after: NOW + 365 * 86_400,
        public_key: key.public,
        dns: alloc::vec![String::from(dns)],
        server_auth: true,
        ..CertBuilder::default()
    }
    .sign(Some(ca), ca_key);
    Cert::parse(&der).unwrap_or_default()
}

/// name constraints with wildcards (a wildcard stands for every name one label below it, so
/// an excluded name among them refuses it) and the purposes of CAs on the path
fn restricted_cas(t: &mut T) {
    use netio::der;
    use netio::x509::extension;
    const NAME_CONSTRAINTS: &[u64] = &[2, 5, 29, 30];
    const EKU: &[u64] = &[2, 5, 29, 37];
    let subtrees = |tag: u8, names: &[&str]| {
        let parts: Vec<Vec<u8>> = names.iter().map(|n| der::seq(&[&der::tlv(0x82, n.as_bytes())])).collect();
        der::tlv(tag, &parts.concat())
    };
    let ok = |leaf: &Cert, ca: &Cert, host: &str| verify_chain(core::slice::from_ref(leaf), core::slice::from_ref(ca), NOW, Some(host), Usage::Server).is_ok();
    // excluded: the host secret.example.com and every subdomain of example.net
    let nc = extension(NAME_CONSTRAINTS, true, &der::seq(&[&subtrees(0xa1, &["secret.example.com", ".example.net"])]));
    let (ca, ck) = ca_with(60, None, &[nc]);
    t.check("constraints: an excluded host is refused", !ok(&leaf_of(61, "secret.example.com", &ca, &ck), &ca, "secret.example.com"));
    t.check("constraints: another host passes", ok(&leaf_of(62, "www.example.com", &ca, &ck), &ca, "www.example.com"));
    t.check("constraints: a wildcard that stands for an excluded host is refused", !ok(&leaf_of(63, "*.example.com", &ca, &ck), &ca, "www.example.com"));
    t.check("constraints: a wildcard below excluded subdomains is refused", !ok(&leaf_of(64, "*.example.net", &ca, &ck), &ca, "www.example.net"));
    t.check("constraints: a wildcard elsewhere passes", ok(&leaf_of(65, "*.example.org", &ca, &ck), &ca, "www.example.org"));
    // permitted: example.com and its subdomains
    let nc = extension(NAME_CONSTRAINTS, true, &der::seq(&[&subtrees(0xa0, &["example.com"])]));
    let (pca, pk) = ca_with(66, None, &[nc]);
    t.check("constraints: a wildcard inside a permitted tree passes", ok(&leaf_of(67, "*.example.com", &pca, &pk), &pca, "a.example.com"));
    t.check("constraints: a wildcard outside it is refused", !ok(&leaf_of(68, "*.example.org", &pca, &pk), &pca, "a.example.org"));
    // an intermediate CA for client certificates only cannot certify a server (the root's
    // basic constraints without a path length: the builder's CAs have path length 0)
    let unbounded = extension(&[2, 5, 29, 19], true, &der::seq(&[&der::boolean(true)]));
    let (root, rk) = ca_with(70, None, &[unbounded]);
    let eku = |oids: &[&[u64]]| {
        let parts: Vec<Vec<u8>> = oids.iter().map(|o| der::oid(o)).collect();
        let refs: Vec<&[u8]> = parts.iter().map(|v| v.as_slice()).collect();
        extension(EKU, false, &der::seq(&refs))
    };
    let path_ok = |inter: &(Cert, Keypair), seed: u8| {
        let leaf = leaf_of(seed, "srv.lab", &inter.0, &inter.1);
        verify_chain(&[leaf, inter.0.clone()], core::slice::from_ref(&root), NOW, Some("srv.lab"), Usage::Server).is_ok()
    };
    let client_only = ca_with(71, Some((&root, &rk)), &[eku(&[&[1, 3, 6, 1, 5, 5, 7, 3, 2]])]);
    t.check("purpose: an intermediate for client certificates cannot certify a server", !path_ok(&client_only, 72));
    let server = ca_with(73, Some((&root, &rk)), &[eku(&[&[1, 3, 6, 1, 5, 5, 7, 3, 1]])]);
    t.check("purpose: an intermediate for servers can", path_ok(&server, 74));
    let any = ca_with(75, Some((&root, &rk)), &[eku(&[&[2, 5, 29, 37, 0]])]);
    t.check("purpose: an intermediate for any purpose can", path_ok(&any, 76));
    let plain = ca_with(77, Some((&root, &rk)), &[]);
    t.check("purpose: an intermediate without the extension can", path_ok(&plain, 78));
    // a trusted CA restricted to clients does not anchor a server
    let (anchor, ak) = ca_with(79, None, &[eku(&[&[1, 3, 6, 1, 5, 5, 7, 3, 2]])]);
    t.check("purpose: a trusted CA for client certificates does not anchor a server", !ok(&leaf_of(80, "srv.lab", &anchor, &ak), &anchor, "srv.lab"));
}

/// records without data (empty application data records) do not keep a read going past the
/// stream's read timeout (an HTTP deadline is checked between reads)
fn empty_records(t: &mut T) {
    let p = pki(50);
    let scfg = ServerConfig::new(p.server.clone());
    let (addr, th) = server(scfg, |r| {
        if let Ok(s) = r {
            for _ in 0..60 {
                if s.test_send_empty_record().is_err() {
                    break;
                }
                plat::sleep_ms(50);
            }
            s.shutdown();
        }
    });
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    match client(&addr, ccfg) {
        Ok(c) => {
            c.set_timeouts(Some(300), None);
            let t0 = plat::time_us();
            let mut b = [0u8; 16];
            let r = c.read(&mut b);
            let ms = (plat::time_us() - t0) / 1000;
            t.check(&format!("empty records: a read ends with its timeout ({ms} ms)"),
                    r.is_err_and(|e| e.kind == plat::net::NetErrorKind::TimedOut) && ms < 1500);
        }
        Err(e) => t.check(&format!("empty records: handshake: {}", e), false),
    }
    th.join();
}

/// a KeyUpdate's answer that a reader seals while another thread is stuck writing (the reader
/// does not wait on it, nor the writer on the answer): the reader's next read sends it once the
/// writer left, not some later write.  The
/// client's transport (Gate) holds a large write until released and says when one entered, so
/// the writer is surely in its write when the server asks
fn answers_behind_a_writer(t: &mut T) {
    use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
    const BIG: usize = 4 << 20;
    let p = pki(53);
    let (go, ask) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let seen = Arc::new(AtomicU32::new(0));
    let (g2, a2, s2) = (go.clone(), ask.clone(), seen.clone());
    let wait = |f: &AtomicBool| {
        let t0 = plat::time_us();
        while !f.load(SeqCst) && plat::time_us() - t0 < 10_000_000 {
            plat::sleep_ms(2);
        }
    };
    let (addr, th) = server(ServerConfig::new(p.server.clone()), move |r| {
        let Ok(s) = r else { return };
        // the client's writer is in its write by now: its keys are asked to change, then a few
        // bytes of data follow (the client's reader returns them while the writer is held)
        wait(&a2);
        let _ = s.test_key_update(true);
        let _ = s.write_all(b"ping");
        wait(&g2);
        let mut b = alloc::vec![0u8; 64 * 1024];
        let mut total = 0;
        while total < BIG {
            match s.read(&mut b) {
                Ok(0) | Err(_) => break,
                Ok(n) => total += n,
            }
        }
        // the client's answer comes after its data: a read past them takes it (and times out,
        // no data following)
        s.set_timeouts(Some(1000), None);
        let _ = s.read(&mut b);
        s2.store(if total == BIG { s.test_key_updates() } else { 0 }, SeqCst);
        s.shutdown();
    });
    let (armed, entered, open) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(Gate { tcp, armed: armed.clone(), entered: entered.clone(), open: open.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        go.store(true, SeqCst);
        ask.store(true, SeqCst);
        th.join();
        return t.check("answers behind a writer: handshake", false);
    };
    armed.store(true, SeqCst);
    let c = Arc::new(c);
    let (cw, cr) = (c.clone(), c.clone());
    let wrote = Arc::new(plat::sync::Mutex::new(None));
    let w2 = wrote.clone();
    let writer = plat::thread_spawn(0, Box::new(move || {
        *w2.lock() = Some(cw.write_all(&alloc::vec![0x55u8; BIG]).is_ok());
    }));
    let (got, read) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (got2, read2) = (got.clone(), read.clone());
    let reader = plat::thread_spawn(0, Box::new(move || {
        let mut b = [0u8; 256];
        while let Ok(n) = cr.read(&mut b) {
            if n == 0 {
                break;
            }
            got2.store(true, SeqCst);
        }
        read2.store(true, SeqCst);
    }));
    // the writer in the transport's write (held there), then the server asks
    wait(&entered);
    let stuck = entered.load(SeqCst);
    ask.store(true, SeqCst);
    // the reader took the request and sealed the answer, owed apart from the writer's records
    // (the look that saw it counts: the next may find the connection locked)
    let t0 = plat::time_us();
    let sealed = loop {
        if c.test_now().is_some_and(|n| n.1) {
            break true;
        }
        if plat::time_us() - t0 >= 5_000_000 {
            break false;
        }
        plat::sleep_ms(5);
    };
    // the reader went on past its answer (it read the data after the KeyUpdate) while the
    // writer is still held: it did not wait on the writer to send its answer
    wait(&got);
    let progressed = got.load(SeqCst);
    // the gate opens whatever came (a join that waits on it would hang)
    open.store(true, SeqCst);
    go.store(true, SeqCst);
    if !ended(alloc::vec![writer], &|| wrote.lock().is_some()) {
        return t.check("answers behind a writer: the writer ends once its write went", false);
    }
    // the reader, in a read that waits for bytes, sends it soon after
    let t0 = plat::time_us();
    while c.test_unsent() > 0 && plat::time_us() - t0 < 2_000_000 {
        plat::sleep_ms(2);
    }
    let left = c.test_unsent();
    th.join();
    if !ended(alloc::vec![reader], &|| read.load(SeqCst)) {
        return t.check("answers behind a writer: the reader ends with the server", false);
    }
    let ok = *wrote.lock();
    let got = seen.load(SeqCst);
    t.check(&format!("answers behind a writer: a KeyUpdate's answer sealed during a held write goes after it with the reader, which was not held (stuck {stuck}, sealed {sealed}, read on {progressed}, write {ok:?}, {left} bytes left, the server took {got})"), stuck && sealed && progressed && ok == Some(true) && left == 0 && got >= 1);
}

/// two reads that seal answers with a writer's records between them (two reader threads and a
/// writer can do that before the first reader sends): the second answer does not stretch the
/// first's owed range over the writer's records -- a reader sends only the answer at the front,
/// the writer's flush the rest, all in order.  The steps go one by one through the stream's
/// test hooks (threads could not be made to take them in this order)
fn answers_of_two_readers(t: &mut T) {
    use core::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    const DATA: usize = 3000;
    let p = pki(54);
    let got = Arc::new(AtomicUsize::new(0));
    let g2 = got.clone();
    let (addr, th) = server(ServerConfig::new(p.server.clone()), move |r| {
        let Ok(s) = r else { return };
        let mut b = alloc::vec![0u8; 16 * 1024];
        let (mut total, mut good) = (0, true);
        while total < DATA + 1 {
            match s.read(&mut b) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    good &= b[..n].iter().all(|&x| x == 0x66);
                    total += n;
                }
            }
        }
        g2.store(if good { total } else { 0 }, SeqCst);
        s.shutdown();
    });
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let Ok(c) = client(&addr, ccfg) else {
        th.join();
        return t.check("answers of two readers: handshake", false);
    };
    // reader A seals its answer; a writer seals data; reader B seals its answer; then a reader
    // sends what it owes
    let mut steps = c.test_read_seal().is_ok();
    let front = c.test_unsent();
    let sealed = c.test_seal(&[0x66; DATA]).ok();
    steps = steps && sealed.is_some();
    let written = c.test_unsent();
    steps = steps && c.test_read_seal().is_ok();
    let all = c.test_unsent();
    steps = steps && c.test_read_flush().is_ok();
    let left = c.test_unsent();
    // the writer's flush sends the rest in order: the server reads the data under the keys both
    // answers moved to (a thread of its own: a flush that waits without end fails the check, the
    // run does not hang)
    let c = Arc::new(c);
    let (cc, wrote) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
    let w2 = wrote.clone();
    let tw = plat::thread_spawn(0, Box::new(move || *w2.lock() = Some(sealed.is_some_and(|end| cc.test_send(end).is_ok()) && cc.write_all(&[0x66]).is_ok())));
    if !ended(alloc::vec![tw], &|| wrote.lock().is_some()) {
        return t.check("answers of two readers: the writer's flush ends", false);
    }
    steps = steps && *wrote.lock() == Some(true);
    th.join();
    let total = got.load(SeqCst);
    t.check(&format!("answers of two readers: a reader sends only the answer at the front, the writer's records and the answer behind them go with the writer ({left} of {all} bytes left after the reader, the first answer {front}; the server read {total})"), steps && front > 0 && written > front + DATA && all > written && left == all - front && total == DATA + 1);
}

/// threads that are to end, `done` once each has its result: joined within 10 s -> whether they were.
/// One that does not end (a writer nobody wakes) is left with what it holds: the caller's check fails
/// then, the run does not hang
fn ended(ths: Vec<Option<plat::Thread>>, done: &dyn Fn() -> bool) -> bool {
    let t0 = plat::time_us();
    while !done() && plat::time_us() - t0 < 10_000_000 {
        plat::sleep_ms(2);
    }
    if !done() {
        return false;
    }
    for th in ths.into_iter().flatten() {
        th.join();
    }
    true
}

/// a server that keeps every byte it reads until the end (for the writer tests' checks)
fn reading_server(p: &crate::tlst::Pki) -> (SocketAddr, plat::Thread, Arc<plat::sync::Mutex<Vec<u8>>>) {
    let got = Arc::new(plat::sync::Mutex::new(Vec::new()));
    let g2 = got.clone();
    let (addr, th) = server(ServerConfig::new(p.server.clone()), move |r| {
        let Ok(s) = r else { return };
        let mut b = alloc::vec![0u8; 64 * 1024];
        while let Ok(n) = s.read(&mut b) {
            if n == 0 {
                break;
            }
            g2.lock().extend_from_slice(&b[..n]);
        }
    });
    (addr, th, got)
}

/// two writers: A's write held, B seals meanwhile; A's write lets through and A is done (B's
/// records are B's to send), B's own write then fails -- A succeeds, B fails, and the peer has
/// A's bytes alone
fn writer_results_apart(t: &mut T) {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    const BIG: usize = 128 << 10;
    let p = pki(55);
    let (addr, th, got) = reading_server(&p);
    let (armed, entered, open, fail) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(FailGate { gate: Gate { tcp, armed: armed.clone(), entered: entered.clone(), open: open.clone() }, fail: fail.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("writer results: handshake", false);
    };
    armed.store(true, SeqCst);
    let c = Arc::new(c);
    let wait = |f: &dyn Fn() -> bool| {
        let t0 = plat::time_us();
        while !f() && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        f()
    };
    let (ra, rb) = (Arc::new(plat::sync::Mutex::new(None)), Arc::new(plat::sync::Mutex::new(None)));
    let (ca, ra2) = (c.clone(), ra.clone());
    let a = plat::thread_spawn(0, Box::new(move || {
        *ra2.lock() = Some(ca.write_all(&alloc::vec![0x41u8; BIG]).is_ok());
    }));
    let held = wait(&|| entered.load(SeqCst));
    let (cb, rb2) = (c.clone(), rb.clone());
    let b = plat::thread_spawn(0, Box::new(move || {
        *rb2.lock() = Some(cb.write_all(&[0x42u8; 100]).is_ok());
    }));
    // B's records sealed, waiting behind A's held write
    let sealed = wait(&|| c.test_now().is_some_and(|n| n.0 > 0));
    fail.store(true, SeqCst);
    open.store(true, SeqCst);
    if !ended(alloc::vec![a, b], &|| ra.lock().is_some() && rb.lock().is_some()) {
        return t.check(&format!("writer results: both writers end (A {:?}, B {:?})", *ra.lock(), *rb.lock()), false);
    }
    c.shutdown();
    th.join();
    let (a_ok, b_ok) = (*ra.lock(), *rb.lock());
    let peer = got.lock().clone();
    t.check(&format!("writer results: A's records went, B's own write failed: A Ok, B an error, the peer has A's bytes alone (held {held}, sealed {sealed}, A {a_ok:?}, B {b_ok:?}, {} bytes)", peer.len()), held && sealed && a_ok == Some(true) && b_ok == Some(false) && peer == alloc::vec![0x41u8; BIG]);
}

/// writer A's held write; B seals and waits; A's write lets through: A is done while B's own
/// write is held (no later write of B's records waited for); C seals meanwhile, B lets through
/// and is done, C's write fails -- the peer has A's bytes, then B's
fn writer_carried_by_another(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(56);
    let (addr, th, got) = reading_server(&p);
    let gate = SeqGateState::new(2);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("writers in turn: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let wait = |f: &dyn Fn() -> bool| {
        let t0 = plat::time_us();
        while !f() && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        f()
    };
    let write = |data: Vec<u8>| {
        let (cc, r) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
        let r2 = r.clone();
        (plat::thread_spawn(0, Box::new(move || *r2.lock() = Some(cc.write_all(&data).is_ok()))), r)
    };
    let (ta, ra) = write(alloc::vec![0x41u8; 4096]);
    let first = wait(&|| gate.entered[0].load(SeqCst));
    let (tb, rb) = write(alloc::vec![0x42u8; 100]);
    let b_sealed = wait(&|| c.test_now().is_some_and(|n| n.0 > 0));
    gate.open[0].store(true, SeqCst);
    let second = wait(&|| gate.entered[1].load(SeqCst));
    // A is done while B's write is held
    let a_done = wait(&|| ra.lock().is_some());
    let a_early = a_done && !gate.open[1].load(SeqCst);
    let (tc, rc) = write(alloc::vec![0x43u8; 100]);
    let c_sealed = wait(&|| c.test_now().is_some_and(|n| n.0 > 0));
    gate.open[1].store(true, SeqCst);
    if !ended(alloc::vec![ta, tb, tc], &|| ra.lock().is_some() && rb.lock().is_some() && rc.lock().is_some()) {
        return t.check(&format!("writers in turn: all three end (A {:?}, B {:?}, C {:?})", *ra.lock(), *rb.lock(), *rc.lock()), false);
    }
    c.shutdown();
    th.join();
    let (a, b, cr) = (*ra.lock(), *rb.lock(), *rc.lock());
    let mut want = alloc::vec![0x41u8; 4096];
    want.extend_from_slice(&[0x42u8; 100]);
    let peer = got.lock().clone();
    // the transport's calls in turn: A's record (4096 bytes and its overhead), B's, then C's (100
    // bytes each) -- each writer's records in a call of their own, in the order sealed
    let lens = gate.lens.lock().clone();
    let calls = lens.len() == 3 && lens[0] > 4096 && lens[0] < 4200 && lens[1..].iter().all(|&l| l > 100 && l < 200);
    t.check(&format!("writers in turn: A done while B's own write is held, B done, C an error, the peer has A's then B's bytes (steps {first} {b_sealed} {second} {c_sealed}, A early {a_early}; A {a:?}, B {b:?}, C {cr:?}, {} bytes; calls {lens:?})", peer.len()), first && b_sealed && second && c_sealed && a_early && a == Some(true) && b == Some(true) && cr == Some(false) && peer == want && calls && !gate.expired.load(SeqCst));
}

/// Z's write held; A seals and waits, then B seals and waits: whichever of the two wakes first, the next
/// call is A's with its records alone (Z done meanwhile), and A is done once they went, while B's are
/// held or fail in the call after -- A succeeds, B has the outcome of its own records
fn writers_sealed_together(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(57);
    for fail in [false, true] {
        let mut bad = Vec::new();
        // (several times: A or B may be the one to wake first; writer_waits_for_its_turn has B come first)
        for round in 0..6 {
            let (addr, th, got) = reading_server(&p);
            let gate = SeqGateState::new(if fail { 2 } else { 3 });
            let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
            let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
                tcp.set_read_timeout(Some(5000));
                tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
            });
            let Some(c) = c else {
                th.join();
                bad.push(format!("{round}: no handshake"));
                continue;
            };
            gate.armed.store(true, SeqCst);
            let c = Arc::new(c);
            let wait = |f: &dyn Fn() -> bool| {
                let t0 = plat::time_us();
                while !f() && plat::time_us() - t0 < 5_000_000 {
                    plat::sleep_ms(1);
                }
                f()
            };
            let write = |data: Vec<u8>| {
                let (cc, r) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
                let r2 = r.clone();
                (plat::thread_spawn(0, Box::new(move || *r2.lock() = Some(cc.write_all(&data).is_ok()))), r)
            };
            let (tz, rz) = write(alloc::vec![0x5au8; 100]);
            let z_held = wait(&|| gate.entered[0].load(SeqCst));
            let (ta, ra) = write(alloc::vec![0x41u8; 4096]);
            // A's length as the look that saw its records had it (None: not sealed in time)
            let a_len = core::cell::Cell::new(None);
            let a_sealed = wait(&|| {
                a_len.set(a_len.get().or_else(|| c.test_now().map(|n| n.0).filter(|&n| n >= 4096)));
                a_len.get().is_some()
            });
            let a_len = a_len.get();
            let (tb, rb) = write(alloc::vec![0x42u8; 100]);
            let b_sealed = wait(&|| a_len.is_some_and(|a| c.test_now().is_some_and(|n| n.0 > a)));
            gate.open[0].store(true, SeqCst);
            // the call with A's records held: Z's are through, Z is done
            let a_held = wait(&|| gate.entered[1].load(SeqCst));
            let z_done = wait(&|| rz.lock().is_some());
            gate.open[1].store(true, SeqCst);
            // the call with B's held (or failed): A's are through, A is done
            let b_held = fail || wait(&|| gate.entered[2].load(SeqCst));
            let a_done = wait(&|| ra.lock().is_some());
            gate.open[2].store(true, SeqCst);
            if !ended(alloc::vec![tz, ta, tb], &|| rz.lock().is_some() && ra.lock().is_some() && rb.lock().is_some()) {
                bad.push(format!("{round}: not all writers end (Z {:?}, A {:?}, B {:?})", *rz.lock(), *ra.lock(), *rb.lock()));
                break;
            }
            c.shutdown();
            th.join();
            let results = (*rz.lock(), *ra.lock(), *rb.lock());
            let mut want = alloc::vec![0x5au8; 100];
            want.extend_from_slice(&[0x41u8; 4096]);
            if !fail {
                want.extend_from_slice(&[0x42u8; 100]);
            }
            let lens = gate.lens.lock().clone();
            let calls = lens.len() >= 3 && (101..200).contains(&lens[0]) && Some(lens[1]) == a_len && (101..200).contains(&lens[2]);
            let peer = got.lock().clone();
            if !(z_held && a_sealed && b_sealed && a_held && z_done && b_held && a_done && calls && !gate.expired.load(SeqCst) && results == (Some(true), Some(true), Some(!fail)) && peer == want) {
                bad.push(format!("{round}: steps {z_held} {a_sealed} {b_sealed} {a_held} {z_done} {b_held} {a_done}, calls {lens:?} (A's {a_len:?}), results {results:?}, peer {} bytes", peer.len()));
            }
        }
        t.check(&format!("writers sealed together, B's records {}: each call holds one writer's, A is done with its own ({bad:?})", if fail { "failing" } else { "held" }), bad.is_empty());
    }
}

/// A's records sealed, A not at the transport yet: B, sealed behind it, waits for A and makes no call of its own;
/// A comes, its call has its own deadline and its records alone, and A is done while B's own call is held
fn writer_waits_for_its_turn(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(58);
    let (addr, th, got) = reading_server(&p);
    let gate = SeqGateState::new(2);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("a writer waits for its turn: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    gate.bys.lock().clear();
    let c = Arc::new(c);
    let wait = |f: &dyn Fn() -> bool| {
        let t0 = plat::time_us();
        while !f() && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        f()
    };
    let end = c.test_seal(&[0x41u8; 4096]).ok();
    let a_len = c.test_unsent();
    let run = |f: Box<dyn FnOnce(&tls::TlsStream) -> bool + Send>| {
        let (cc, r) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
        let r2 = r.clone();
        (plat::thread_spawn(0, Box::new(move || *r2.lock() = Some(f(&cc)))), r)
    };
    let of_b = Some(plat::time_us() + 9_000_000);
    let (tb, rb) = run(Box::new(move |c| c.write_all_by(&[0x42u8; 100], of_b).is_ok()));
    // B asleep, with no call made
    let b_waits = wait(&|| c.test_now().is_some_and(|n| n.2 == 1)) && !gate.entered[0].load(SeqCst);
    let of_a = Some(plat::time_us() + 8_000_000);
    c.set_write_deadline(of_a);
    let (ta, ra) = run(Box::new(move |c| end.is_some_and(|e| c.test_send(e).is_ok())));
    let a_own = wait(&|| gate.entered[0].load(SeqCst));
    gate.open[0].store(true, SeqCst);
    let b_own = wait(&|| gate.entered[1].load(SeqCst));
    let a_done = wait(&|| ra.lock().is_some()) && rb.lock().is_none();
    gate.open[1].store(true, SeqCst);
    if !ended(alloc::vec![ta, tb], &|| ra.lock().is_some() && rb.lock().is_some()) {
        return t.check(&format!("a writer waits for its turn: both end (A {:?}, B {:?})", *ra.lock(), *rb.lock()), false);
    }
    c.set_write_deadline(None);
    let bys = gate.bys.lock().clone();
    c.shutdown();
    th.join();
    let mut want = alloc::vec![0x41u8; 4096];
    want.extend_from_slice(&[0x42u8; 100]);
    let (lens, peer) = (gate.lens.lock().clone(), got.lock().clone());
    let (a, b) = (*ra.lock(), *rb.lock());
    t.check(&format!("a TLS writer waits until the one before it sent its records, each with its own deadline (steps {b_waits} {a_own} {b_own} {a_done}, A {a:?}, B {b:?}, calls {lens:?}, A's {a_len}, {} with their deadlines, the peer {} bytes)", bys.len(), peer.len()), b_waits && a_own && b_own && a_done && a == Some(true) && b == Some(true) && bys == [of_a, of_b] && lens.len() >= 2 && lens[0] == a_len && (101..200).contains(&lens[1]) && peer == want && !gate.expired.load(SeqCst));
}

/// a write of nothing has nothing to wait for: it ends at once beside a writer held in the transport, with a
/// deadline that is over too, and leaves the stream whole; on a broken one it says so
fn empty_write(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(71);
    let (addr, th, got) = reading_server(&p);
    let gate = SeqGateState::new(2);
    gate.open[1].store(true, SeqCst);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("a write of nothing: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let (ca, ra) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
    let ra2 = ra.clone();
    let ta = plat::thread_spawn(0, Box::new(move || *ra2.lock() = Some(ca.write_all(&[1u8; 100]).map_err(|e| e.kind))));
    let t0 = plat::time_us();
    while !gate.entered[0].load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
        plat::sleep_ms(2);
    }
    let held = gate.entered[0].load(SeqCst);
    let t0 = plat::time_us();
    let nothing = [Some(t0 + 100_000), Some(t0), None].map(|by| c.write_all_by(&[], by).map_err(|e| e.kind));
    let ms = (plat::time_us() - t0) / 1000;
    gate.open[0].store(true, SeqCst);
    if !ended(alloc::vec![ta], &|| ra.lock().is_some()) {
        return t.check("a write of nothing: the other writer ends", false);
    }
    let next = c.write_all(&[2u8; 100]).map_err(|e| e.kind);
    // (the third call fails)
    let broken = c.write_all(&[3u8; 100]).is_err() && c.write_all(&[]).is_err();
    c.shutdown();
    drop(c);
    th.join();
    let (a, n) = (*ra.lock(), got.lock().len());
    t.check(&format!("a TLS write of nothing beside a held writer ends at once and breaks nothing ({nothing:?} in {ms} ms, the writer {a:?}, then {next:?}, broken {broken}, the peer read {n} bytes)"), held && nothing == [Ok(()); 3] && ms < 80 && a == Some(Ok(())) && next == Ok(()) && broken && n == 200);
}

/// a writer with a deadline does not wait past it for another's write (without one, held in the transport):
/// TimedOut, and the stream is broken for writers after it (its records are sealed and cannot be taken out
/// of their sequence); the one before it, whose records go, succeeds
fn deadline_behind_a_writer(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(63);
    let (addr, th, got) = reading_server(&p);
    let gate = SeqGateState::new(1);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("a deadline behind a writer: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let write = |byte: u8| {
        let (cc, r) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
        let r2 = r.clone();
        let th = plat::thread_spawn(0, Box::new(move || {
            let t0 = plat::time_us();
            let w = cc.write_all(&[byte; 100]).map_err(|e| e.kind);
            *r2.lock() = Some((w, (plat::time_us() - t0) / 1000));
        }));
        (th, r)
    };
    let (ta, ra) = write(1);
    let t0 = plat::time_us();
    while !gate.entered[0].load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
        plat::sleep_ms(2);
    }
    c.set_write_deadline(Some(plat::time_us() + 200_000));
    let (tb, rb) = write(2);
    let b_ends = ended(alloc::vec![tb], &|| rb.lock().is_some());
    let held = ra.lock().is_none();
    gate.open[0].store(true, SeqCst);
    if !ended(alloc::vec![ta], &|| ra.lock().is_some()) {
        return t.check("a deadline behind a writer: A ends", false);
    }
    c.set_write_deadline(None);
    let after = c.write_all(&[3u8; 100]).map_err(|e| e.kind);
    // (it did not reach the transport, whose second call would fail of itself)
    let calls = gate.lens.lock().len();
    c.shutdown();
    drop(c);
    th.join();
    let (a, b, peer) = (*ra.lock(), *rb.lock(), got.lock().clone());
    t.check(&format!("a TLS writer waits for another's write until its deadline (200 ms: {b:?}, the other held meanwhile {held}, then {a:?}), and the stream takes nothing more ({after:?}, {calls} call, the peer read {} bytes)", peer.len()), calls == 1 && b_ends && held && matches!(b, Some((Err(plat::net::NetErrorKind::TimedOut), 150..=1500))) && matches!(a, Some((Ok(()), _))) && after.is_err() && peer == [1u8; 100]);
}

/// a writer whose turn comes after its deadline makes no call to the transport (which may know no deadline, or
/// another one by then)
fn turn_after_the_deadline(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(64);
    let (addr, th, got) = reading_server(&p);
    let gate = SeqGateState::new(1);
    gate.open[0].store(true, SeqCst);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("a turn after the deadline: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let sealed = c.test_seal(&[1u8; 100]);
    c.set_write_deadline(Some(plat::time_us()));
    let r = sealed.and_then(|end| c.test_send(end)).map_err(|e| e.kind);
    let calls = gate.lens.lock().len();
    c.shutdown();
    drop(c);
    th.join();
    t.check(&format!("a TLS writer whose turn comes after its deadline sends nothing ({r:?}, {calls} calls, the peer read {} bytes)", got.lock().len()), r == Err(plat::net::NetErrorKind::TimedOut) && calls == 0 && got.lock().is_empty());
}

/// a writer that waits for another's write calls the transport with the deadline it began with, though it was
/// taken off the stream meanwhile
fn deadline_goes_along(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(69);
    let (addr, th, got) = reading_server(&p);
    let gate = SeqGateState::new(2);
    gate.open[1].store(true, SeqCst);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("a deadline goes along: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    gate.bys.lock().clear();
    let c = Arc::new(c);
    let write = |byte: u8| {
        let (cc, r) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
        let r2 = r.clone();
        (plat::thread_spawn(0, Box::new(move || *r2.lock() = Some(cc.write_all(&[byte; 100]).is_ok()))), r)
    };
    let wait = |f: &dyn Fn() -> bool| {
        let t0 = plat::time_us();
        while !f() && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        f()
    };
    let (ta, ra) = write(1);
    let held = wait(&|| gate.entered[0].load(SeqCst));
    let by = Some(plat::time_us() + 8_000_000);
    c.set_write_deadline(by);
    let (tb, rb) = write(2);
    let waits = wait(&|| c.test_now().is_some_and(|n| n.2 == 1));
    c.set_write_deadline(None);
    gate.open[0].store(true, SeqCst);
    if !ended(alloc::vec![ta, tb], &|| ra.lock().is_some() && rb.lock().is_some()) {
        return t.check("a deadline goes along: both writers end", false);
    }
    let bys = gate.bys.lock().clone();
    c.shutdown();
    drop(c);
    th.join();
    t.check(&format!("a TLS writer's call to the transport has the deadline it began with ({held} {waits}, {:?}, the peer read {} bytes)", bys.iter().map(|b| *b == by).collect::<Vec<_>>(), got.lock().len()), held && waits && bys == [None, by] && *rb.lock() == Some(true) && got.lock().len() == 200);
}

/// the deadline a write_all began with is its own: taken off by another thread while it goes on (a peer that reads
/// slowly, no write timeout) it ends that write all the same -- over TLS and TCP alone
fn deadline_taken_off_meanwhile(t: &mut T) {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let p = pki(67);
    for over_tls in [true, false] {
        let hold = Arc::new(AtomicBool::new(true));
        let read = Arc::new(AtomicBool::new(false));
        let (h2, r2, scfg) = (hold.clone(), read.clone(), ServerConfig::new(p.server.clone()));
        let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) else { return t.check("a deadline taken off: the port", false) };
        let addr = l.local_addr().unwrap_or(SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
        let th = plat::thread_spawn(0, Box::new(move || {
            let Ok(Some((tcp, _))) = l.accept_timeout(5000) else { return };
            tcp.set_read_timeout(Some(5000));
            let s: Option<Box<dyn Stream>> = if over_tls { tls::accept(Box::new(tcp), scfg).ok().map(|s| Box::new(s) as Box<dyn Stream>) } else { Some(Box::new(tcp)) };
            let (t0, mut b) = (plat::time_us(), alloc::vec![0u8; 64 << 10]);
            while let Some(s) = s.as_ref().filter(|_| h2.load(SeqCst) && plat::time_us() - t0 < 20_000_000) {
                if !matches!(s.read(&mut b), Ok(1..)) {
                    break;
                }
                r2.store(true, SeqCst);
                plat::sleep_ms(5);
            }
        }));
        let c: Option<Arc<dyn Stream>> = if over_tls {
            client(&addr, ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost")).ok().map(|s| Arc::new(s) as Arc<dyn Stream>)
        } else {
            TcpStream::connect(&addr, 2000).ok().map(|s| Arc::new(s) as Arc<dyn Stream>)
        };
        let Some(c) = c else {
            hold.store(false, SeqCst);
            if let Some(th) = th {
                th.join();
            }
            return t.check("a deadline taken off: the connection", false);
        };
        c.set_timeouts(None, None);
        let msg = alloc::vec![7u8; 64 << 20];
        let (cw, r) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
        let r2 = r.clone();
        let t0 = plat::time_us();
        c.set_write_deadline(Some(t0 + 3_000_000));
        let w = plat::thread_spawn(0, Box::new(move || {
            let e = cw.write_all(&msg).map_err(|e| e.kind);
            *r2.lock() = Some((e, (plat::time_us() - t0) / 1000));
        }));
        // (the peer has read of it: the write began, and with it took its deadline)
        while !read.load(SeqCst) && plat::time_us() - t0 < 2_700_000 {
            plat::sleep_ms(2);
        }
        let under_way = read.load(SeqCst) && r.lock().is_none();
        c.set_write_deadline(None);
        let ends = {
            let t1 = plat::time_us();
            while r.lock().is_none() && plat::time_us() - t1 < 8_000_000 {
                plat::sleep_ms(5);
            }
            *r.lock()
        };
        // (a write that did not end: the peer's end does)
        hold.store(false, SeqCst);
        for th in [w, th].into_iter().flatten() {
            th.join();
        }
        t.check(&format!("a write's deadline taken off while it goes on ends it all the same ({}: under way {under_way}, {ends:?} of 3000 ms)", if over_tls { "TLS" } else { "TCP" }), under_way && matches!(ends, Some((Err(plat::net::NetErrorKind::TimedOut), 2900..=6000))));
    }
}

/// a writer whose turn does not come by its deadline (A sealed before it, without one, and is not at the transport
/// yet) ends there, not by A's; its records are lost with the stream, which A learns as it comes: no call is made
fn deadline_before_its_turn(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    use plat::net::NetErrorKind::TimedOut;
    let p = pki(70);
    let (addr, th, got) = reading_server(&p);
    let gate = SeqGateState::new(0);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("a deadline before its turn: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let a = c.test_seal(&[1u8; 100]);
    let (cb, rb) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
    let rb2 = rb.clone();
    let tb = plat::thread_spawn(0, Box::new(move || {
        let t0 = plat::time_us();
        let r = cb.write_all_by(&[2u8; 100], Some(t0 + 200_000)).map_err(|e| e.kind);
        *rb2.lock() = Some((r, (plat::time_us() - t0) / 1000));
    }));
    if !ended(alloc::vec![tb], &|| rb.lock().is_some()) {
        return t.check("a deadline before its turn: the writer ends", false);
    }
    let a = a.and_then(|end| c.test_send(end)).map_err(|e| e.kind);
    let calls = gate.lens.lock().len();
    c.shutdown();
    drop(c);
    th.join();
    let (b, n) = (*rb.lock(), got.lock().len());
    t.check(&format!("a TLS writer's own deadline ends its wait for its turn ({b:?} of 200 ms, then the one before it {a:?}, {calls} calls, the peer read {n} bytes)"), matches!(b, Some((Err(TimedOut), 150..=1500))) && a == Err(TimedOut) && calls == 0 && n == 0);
}

/// the write deadline a TCP stream came with holds for the handshake over it: past it no ClientHello goes; one
/// still to come lets it be made
fn transport_deadline_kept(t: &mut T) {
    let p = pki(72);
    let made = [true, false].map(|past| {
        let l = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok()?;
        let addr = l.local_addr().ok()?;
        let n = Arc::new(plat::sync::Mutex::new(None));
        let (n2, scfg) = (n.clone(), ServerConfig::new(p.server.clone()));
        let th = plat::thread_spawn(0, Box::new(move || {
            let Ok(Some((tcp, _))) = l.accept_timeout(5000) else { return };
            tcp.set_read_timeout(Some(5000));
            *n2.lock() = if past { tcp.read(&mut [0u8; 4096]).ok() } else { tls::accept(Box::new(tcp), scfg).ok().map(|_| 1) };
        }));
        let r = TcpStream::connect(&addr, 2000).ok().map(|tcp| {
            tcp.set_read_timeout(Some(5000));
            tcp.set_write_deadline(Some(plat::time_us() + if past { 0 } else { 8_000_000 }));
            tls::connect(Box::new(tcp), ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost")).map(|_| ()).map_err(|e| matches!(e, TlsError::Net(e) if e.kind == plat::net::NetErrorKind::TimedOut))
        });
        if let Some(th) = th {
            th.join();
        }
        let n = *n.lock();
        r.map(|r| (r, n))
    });
    t.eq("a TLS handshake keeps to the write deadline its transport came with (past it: TimedOut, the server reads nothing; before it: made)", made, [Some((Err(true), Some(0))), Some((Ok(()), Some(1)))]);
}

/// a peer that asks for new keys again and again and takes nothing has one answer waiting, not one each (two where
/// a part of the first went); once it takes them, data goes both ways with the right keys
fn many_requests_one_answer(t: &mut T) {
    use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
    let p = pki(73);
    for (room, want) in [(0usize, 1u32), (10, 2)] {
        let ask = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(plat::sync::Mutex::new((0, Vec::new())));
        let narrow = (Arc::new(plat::sync::Mutex::new(Some(usize::MAX))), Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let (a2, s2, left) = (ask.clone(), seen.clone(), narrow.0.clone());
        let (addr, th) = server(ServerConfig::new(p.server.clone()), move |r| {
            let Ok(s) = r else { return };
            s.set_timeouts(Some(5000), None);
            let t0 = plat::time_us();
            while !a2.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                plat::sleep_ms(2);
            }
            let first = s.test_key_update(true).is_ok();
            // (what there is room for of the first one's answer went, before the next is asked for)
            while *left.lock() != Some(0) && plat::time_us() - t0 < 5_000_000 {
                plat::sleep_ms(2);
            }
            let asked = first && (0..200).all(|_| s.test_key_update(true).is_ok()) && s.write_all(b"asked").is_ok();
            let mut b = [0u8; 256];
            let n = s.read(&mut b).unwrap_or(0);
            *s2.lock() = (asked as u32, b[..n].to_vec());
            s.shutdown();
        });
        let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| tls::connect(Box::new(Narrow { tcp, room: narrow.0.clone(), stuck: narrow.1.clone(), now: narrow.2.clone(), all: narrow.3.clone() }), ccfg).ok());
        let Some(c) = c else {
            ask.store(true, SeqCst);
            th.join();
            return t.check("many requests for new keys: handshake", false);
        };
        c.set_timeouts(Some(5000), None);
        *narrow.0.lock() = Some(room);
        ask.store(true, SeqCst);
        let mut b = [0u8; 64];
        let got = c.read(&mut b).map(|n| b[..n].to_vec()).unwrap_or_default();
        let waits = c.test_unsent();
        *narrow.0.lock() = Some(usize::MAX);
        let after = c.write_all(b"after them").is_ok();
        let left = c.test_unsent();
        drop(c);
        th.join();
        let (asked, data) = seen.lock().clone();
        // (a KeyUpdate's record: header 5, message 5, its type 1, tag 16)
        t.check(&format!("201 requests for new keys with room for {room} bytes: {waits} bytes of answers wait, then {left}, data both ways ({}, {})", got.len(), data.len()), asked == 1 && got == b"asked" && waits == want as usize * 27 - room && after && left == 0 && data == b"after them");
    }
}

/// a transport whose write number `last` (from 1) fails
struct FailAt {
    tcp: TcpStream,
    last: u32,
    n: core::sync::atomic::AtomicU32,
}

impl Stream for FailAt {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.tcp.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        if self.n.fetch_add(1, core::sync::atomic::Ordering::SeqCst) + 1 >= self.last {
            return Err(plat::net::NetError::new(plat::net::NetErrorKind::Reset, 0));
        }
        self.tcp.write_all(buf)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.tcp.set_read_timeout(read_ms);
        self.tcp.set_write_timeout(write_ms);
    }
}

/// a handshake whose last write (the client's Finished) does not go is no connection: the first one fails, the
/// second one, and with both gone it is one
fn finished_that_does_not_go(t: &mut T) {
    let p = pki(68);
    let made = [1u32, 2, 3].map(|last| {
        let (addr, th) = server(ServerConfig::new(p.server.clone()), |r| drop(r));
        let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        let r = TcpStream::connect(&addr, 2000).ok().map(|tcp| {
            tcp.set_read_timeout(Some(3000));
            tls::connect(Box::new(FailAt { tcp, last, n: Default::default() }), ccfg).map(|_| ()).map_err(|e| matches!(e, TlsError::Net(_)))
        });
        th.join();
        r
    });
    t.eq("a TLS handshake whose ClientHello or Finished does not go is an error of the transport, one whose both went is made", made, [Some(Err(true)), Some(Err(true)), Some(Ok(()))]);
}

/// a transport whose write_now takes what `room` says (none: it has no write_now), and whose write_all does not
/// come back while `stuck`; the calls of both are counted
struct Narrow {
    tcp: TcpStream,
    room: Arc<plat::sync::Mutex<Option<usize>>>,
    stuck: Arc<core::sync::atomic::AtomicBool>,
    now: Arc<core::sync::atomic::AtomicU32>,
    all: Arc<core::sync::atomic::AtomicU32>,
}

impl Stream for Narrow {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.tcp.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        use core::sync::atomic::Ordering::SeqCst;
        self.all.fetch_add(1, SeqCst);
        let t0 = plat::time_us();
        while self.stuck.load(SeqCst) && plat::time_us() - t0 < 10_000_000 {
            plat::sleep_ms(2);
        }
        self.tcp.write_all(buf)
    }
    fn write_now(&self, buf: &[u8]) -> Option<plat::net::NetResult<usize>> {
        let mut room = self.room.lock();
        let n = (*room)?.min(buf.len());
        self.now.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
        let r = if n == 0 { Ok(0) } else { self.tcp.write_now(&buf[..n]) };
        // (what TCP took of it)
        if let Ok(k) = r {
            *room = room.map(|left| left - k);
        }
        Some(r)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.tcp.set_read_timeout(read_ms);
        self.tcp.set_write_timeout(write_ms);
    }
    fn wait_readable(&self, ms: u32) -> bool {
        self.tcp.wait_readable(ms).unwrap_or(true)
    }
    fn shutdown(&self) {
        let _ = self.tcp.shutdown_write();
    }
}

/// a read that has to answer a KeyUpdate never waits for the transport, though its write_all would not come back:
/// it ends with its timeout, with nothing of the answer gone, a part of the record, or no way to write without
/// waiting.  What is left goes first with what comes next: a read once there is room, or a write, whose data
/// the server reads right after the answer
fn answer_without_room(t: &mut T) {
    use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
    let p = pki(65);
    // (the room of write_now at first, then: a read with all the room, or a write)
    for (what, room, then_read) in [("no room, then a read", Some(0), true), ("no room, then a write", Some(0), false), ("room for 10 bytes, then a read", Some(10), true), ("room for 10 bytes, then a write", Some(10), false), ("no write_now, then a write", None, false)] {
        let ask = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(plat::sync::Mutex::new((0, Vec::new())));
        let (a2, s2) = (ask.clone(), seen.clone());
        let (addr, th) = server(ServerConfig::new(p.server.clone()), move |r| {
            let Ok(s) = r else { return };
            let t0 = plat::time_us();
            while !a2.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                plat::sleep_ms(2);
            }
            let _ = s.test_key_update(true);
            s.set_timeouts(Some(1500), None);
            let mut b = [0u8; 256];
            let mut data = Vec::new();
            // (the keys' change is counted until data comes after it)
            let mut updates = 0;
            if let Ok(n @ 1..) = s.read(&mut b) {
                data.extend_from_slice(&b[..n]);
                updates = 1;
            }
            *s2.lock() = (updates.max(s.test_key_updates()), data);
            s.shutdown();
        });
        let narrow = (Arc::new(plat::sync::Mutex::new(Some(usize::MAX))), Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| tls::connect(Box::new(Narrow { tcp, room: narrow.0.clone(), stuck: narrow.1.clone(), now: narrow.2.clone(), all: narrow.3.clone() }), ccfg).ok());
        let Some(c) = c else {
            ask.store(true, SeqCst);
            th.join();
            return t.check("an answer without room: handshake", false);
        };
        *narrow.0.lock() = room;
        narrow.1.store(true, SeqCst);
        narrow.3.store(0, SeqCst);
        c.set_timeouts(Some(400), None);
        ask.store(true, SeqCst);
        let t0 = plat::time_us();
        let r = c.read(&mut [0u8; 64]).map_err(|e| e.kind);
        let ms = (plat::time_us() - t0) / 1000;
        let (calls, waits) = (narrow.3.load(SeqCst), c.test_unsent());
        narrow.1.store(false, SeqCst);
        if then_read {
            *narrow.0.lock() = Some(usize::MAX);
            c.set_timeouts(Some(3000), None);
            let _ = c.read(&mut [0u8; 64]);
        } else {
            let _ = c.write_all(b"after it");
        }
        let left = c.test_unsent();
        drop(c);
        th.join();
        let (updates, data) = seen.lock().clone();
        let want: &[u8] = if then_read { b"" } else { b"after it" };
        t.check(&format!("a read's own answer does not hold it ({what}): {r:?} after {ms} ms of 400, {calls} blocking writes, {waits} bytes of the answer wait, then {left} (the server took {updates}, {} bytes of data)", data.len()), r == Err(plat::net::NetErrorKind::TimedOut) && (350..1200).contains(&ms) && calls == 0 && waits > 0 && left == 0 && updates == 1 && data == want);
    }
}

/// a TcpStream two hold: TLS over it, and a test that writes to it past TLS
struct Both(Arc<TcpStream>);

impl Stream for Both {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.0.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        self.0.write_all(buf)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.0.set_read_timeout(read_ms);
        self.0.set_write_timeout(write_ms);
    }
    fn shutdown(&self) {
        let _ = self.0.shutdown_write();
    }
}

/// a record of the peer's that does not open: the read is an error, and the peer gets the alert and the end of the
/// connection though the program keeps the stream -- from the read itself, or where a writer was in its
/// way from that one as it leaves (the read does not wait for it); over a transport without write_now too
fn fatal_error_ends_the_transport(t: &mut T) {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let p = pki(66);
    for (writer, plain) in [(false, false), (true, false), (false, true)] {
        let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) else { return t.check("a fatal error: the port", false) };
        let addr = l.local_addr().unwrap_or(SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
        let (go, end) = (Arc::new(AtomicBool::new(false)), Arc::new(plat::sync::Mutex::new(None)));
        let (g2, e2, scfg) = (go.clone(), end.clone(), ServerConfig::new(p.server.clone()));
        let th = plat::thread_spawn(0, Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            s.set_read_timeout(Some(5000));
            let tcp = Arc::new(s);
            let Ok(s) = tls::accept(Box::new(Both(tcp.clone())), scfg) else { return };
            let t0 = plat::time_us();
            while !g2.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                plat::sleep_ms(2);
            }
            // a record no key sealed
            let mut bad = alloc::vec![23u8, 3, 3, 0, 40];
            bad.extend([0x5a; 40]);
            let _ = tcp.write_all(&bad);
            // what the client sends until its alert, then the end of the connection
            let mut b = [0u8; 4096];
            // (data that came in one segment with the alert is read after it)
            let (mut total, mut errors) = (0, 0);
            while errors < 2 {
                match s.read(&mut b) {
                    Ok(0) => break,
                    Ok(n) => total += n,
                    Err(_) => errors += 1,
                }
            }
            let alert = s.last_error();
            tcp.set_read_timeout(Some(3000));
            let eof = matches!(tcp.read(&mut b), Ok(0));
            *e2.lock() = Some((total, alert, eof));
        }));
        let gate = SeqGateState::new(3);
        (1..3).for_each(|i| gate.open[i].store(true, SeqCst));
        let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
            tcp.set_read_timeout(Some(5000));
            let inner: Box<dyn Stream> = if plain { Box::new(Both(Arc::new(tcp))) } else { Box::new(SeqGate { tcp, s: gate.clone() }) };
            tls::connect(inner, ccfg).ok()
        });
        let Some(c) = c else {
            go.store(true, SeqCst);
            if let Some(th) = th {
                th.join();
            }
            return t.check("a fatal error: handshake", false);
        };
        let c = Arc::new(c);
        let wrote = Arc::new(plat::sync::Mutex::new(None));
        let mut a = None;
        if writer {
            gate.armed.store(true, SeqCst);
            let (cw, w2) = (c.clone(), wrote.clone());
            a = plat::thread_spawn(0, Box::new(move || *w2.lock() = Some(cw.write_all(&[1u8; 100]).is_ok())));
            let t0 = plat::time_us();
            while !gate.entered[0].load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                plat::sleep_ms(2);
            }
        }
        go.store(true, SeqCst);
        let t0 = plat::time_us();
        let r = c.read(&mut [0u8; 64]).map_err(|e| e.kind);
        let ms = (plat::time_us() - t0) / 1000;
        let held = !writer || wrote.lock().is_none();
        gate.open[0].store(true, SeqCst);
        if writer && !ended(alloc::vec![a], &|| wrote.lock().is_some()) {
            return t.check("a fatal error: the writer ends", false);
        }
        // (the stream is kept until the server has seen the end)
        if !ended(alloc::vec![th], &|| end.lock().is_some()) {
            return t.check("a fatal error: the peer sees an end", false);
        }
        let seen = end.lock().clone();
        drop(c);
        let want = if writer { 100 } else { 0 };
        t.check(&format!("a fatal error of a read {}: the peer gets the alert and the end, the stream kept ({r:?} after {ms} ms, {seen:?})", if writer { "beside a held writer" } else if plain { "over a transport without write_now" } else { "alone" }), r.is_err() && held && ms < 3000 && matches!(&seen, Some((n, Some(TlsError::PeerAlert(tls::conn::AL_BAD_RECORD_MAC)), true)) if *n == want));
    }
}

/// a transport without write_now and deadlines whose writes, once `armed`, take a byte each `each` ms, the write
/// timeout it has (10 s without one) beginning again with each, as it is 5 ms into the call; one longer than
/// that takes nothing
struct Stalls {
    tcp: TcpStream,
    each: u32,
    armed: Arc<core::sync::atomic::AtomicBool>,
    write_ms: core::sync::atomic::AtomicU32,
    pause: Option<Arc<Pause>>,
}

/// Stalls' set_timeouts, once `armed`: the first call that takes the write timeout off (`held`) waits in it for another
/// call (`other`, which goes on) or 500 ms, then does what it came for
#[derive(Default)]
struct Pause {
    armed: core::sync::atomic::AtomicBool,
    held: core::sync::atomic::AtomicBool,
    other: core::sync::atomic::AtomicBool,
}

impl Stream for Stalls {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.tcp.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        use core::sync::atomic::Ordering::SeqCst;
        if !self.armed.load(SeqCst) {
            return self.tcp.write_all(buf);
        }
        for b in buf.chunks(1) {
            plat::sleep_ms(5);
            let ms = self.write_ms.load(SeqCst).min(10_000);
            plat::sleep_ms(ms.min(self.each));
            if ms < self.each {
                return Err(plat::net::NetError::new(plat::net::NetErrorKind::TimedOut, 0));
            }
            self.tcp.write_all(b)?;
        }
        Ok(())
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        use core::sync::atomic::Ordering::SeqCst;
        if let Some(p) = self.pause.as_ref().filter(|p| p.armed.load(SeqCst)) {
            if write_ms.is_none() && !p.held.swap(true, SeqCst) {
                let t0 = plat::time_us();
                while !p.other.load(SeqCst) && plat::time_us() - t0 < 500_000 {
                    plat::sleep_ms(1);
                }
            } else if write_ms.is_some() {
                p.other.store(true, SeqCst);
            }
        }
        self.write_ms.store(write_ms.unwrap_or(u32::MAX), SeqCst);
        self.tcp.set_read_timeout(read_ms);
    }
    fn wait_readable(&self, ms: u32) -> bool {
        self.tcp.wait_readable(ms).unwrap_or(true)
    }
    fn shutdown(&self) {
        let _ = self.tcp.shutdown_write();
    }
}

/// a connection's last word, then the transport's end, by the read that ended it, while the program only keeps the
/// stream: the answer to the close_notify of a TLS 1.2 peer over a transport with write_now, one without and
/// beside a held writer; over one that takes nothing the end alone, soon (1 s, or what the read has left), for
/// that and for a fatal error's alert, and over one that takes a byte at a time what went by then
fn last_word(t: &mut T) {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let p = pki(74);
    // (a record of 2 bytes: header 5, type 1, tag 16; the writer's of 100 before it)
    const ALERT: usize = 24;
    for (what, close, over, read_ms, want, ms) in [
        ("TCP", true, "tcp", None, ALERT..=ALERT, 0..700),
        ("a transport without write_now", true, "both", None, ALERT..=ALERT, 0..700),
        ("a held writer before it", true, "gate", None, 122 + ALERT..=122 + ALERT, 0..700),
        ("a transport that takes a byte each 90 ms", true, "slow", None, 3..=15, 900..1600),
        ("a transport that takes a byte each 90 ms", false, "slow", None, 3..=15, 900..1600),
        ("a transport that takes nothing", true, "stalls", None, 0..=0, 900..2500),
        ("a transport that takes nothing, a write timeout of 100 ms", true, "stalls 100", None, 0..=0, 80..700),
        ("a transport that takes nothing, its timeouts taken off meanwhile", false, "stalls lifted", None, 0..=0, 900..2500),
        ("a transport that takes nothing, a call that takes its timeouts off held in it", false, "stalls paused", None, 0..=0, 900..1300),
        ("a transport that takes nothing, a write deadline of 200 ms", true, "stalls by", None, 0..=0, 100..800),
        ("a transport that takes nothing", false, "stalls", None, 0..=0, 900..2500),
        ("a transport that takes nothing, a read of 300 ms", false, "stalls", Some(300), 0..=0, 150..800),
    ] {
        let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) else { return t.check("a last word: the port", false) };
        let addr = l.local_addr().unwrap_or(SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
        let (go, end) = (Arc::new(AtomicBool::new(false)), Arc::new(plat::sync::Mutex::new(None)));
        let (g2, e2, scfg) = (go.clone(), end.clone(), ServerConfig::new(p.server.clone()));
        let th = plat::thread_spawn(0, Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            s.set_read_timeout(Some(5000));
            let tcp = Arc::new(s);
            let Ok(s) = tls::accept(Box::new(Both(tcp.clone())), scfg) else { return };
            let t0 = plat::time_us();
            while !g2.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                plat::sleep_ms(2);
            }
            if close {
                s.shutdown();
            } else {
                let mut bad = alloc::vec![23u8, 3, 3, 0, 40];
                bad.extend([0x5a; 40]);
                let _ = tcp.write_all(&bad);
            }
            // the bytes that come, and whether the end does
            let (mut b, mut n) = ([0u8; 4096], 0);
            tcp.set_read_timeout(Some(4000));
            let eof = loop {
                match tcp.read(&mut b) {
                    Ok(0) => break true,
                    Ok(k) => n += k,
                    Err(_) => break false,
                }
            };
            *e2.lock() = Some((n, eof));
        }));
        let gate = SeqGateState::new(3);
        (1..3).for_each(|i| gate.open[i].store(true, SeqCst));
        let armed = Arc::new(AtomicBool::new(false));
        let pause = (over == "stalls paused").then(|| Arc::new(Pause::default()));
        let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
            tcp.set_read_timeout(Some(5000));
            let inner: Box<dyn Stream> = match over {
                "tcp" => Box::new(tcp),
                "both" => Box::new(Both(Arc::new(tcp))),
                "gate" => Box::new(SeqGate { tcp, s: gate.clone() }),
                _ => Box::new(Stalls { tcp, each: if over == "slow" { 90 } else { u32::MAX }, armed: armed.clone(), write_ms: core::sync::atomic::AtomicU32::new(u32::MAX), pause: pause.clone() }),
            };
            tls::connect(inner, ccfg).ok()
        });
        let Some(c) = c else {
            go.store(true, SeqCst);
            if let Some(th) = th {
                th.join();
            }
            return t.check("a last word: handshake", false);
        };
        if close {
            c.test_close_as_v12();
        }
        armed.store(true, SeqCst);
        c.set_timeouts(read_ms, (over == "stalls 100").then_some(100));
        if over == "stalls by" {
            c.set_write_deadline(Some(plat::time_us() + 200_000));
        }
        let c = Arc::new(c);
        let (wrote, mut w) = (Arc::new(plat::sync::Mutex::new(None)), None);
        if over == "gate" {
            gate.armed.store(true, SeqCst);
            let (cw, w2) = (c.clone(), wrote.clone());
            w = plat::thread_spawn(0, Box::new(move || *w2.lock() = Some(cw.write_all(&[1u8; 100]).is_ok())));
            let t0 = plat::time_us();
            while !gate.entered[0].load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                plat::sleep_ms(2);
            }
        }
        // (another thread's call that takes the timeouts off held in the transport, after it passed whatever
        // the stream looks at, while the read comes to its last word: 500 ms of its second go by meanwhile)
        let held = pause.as_ref().map(|p| {
            p.armed.store(true, SeqCst);
            let cp = c.clone();
            let th = plat::thread_spawn(0, Box::new(move || cp.set_timeouts(None, None)));
            let t0 = plat::time_us();
            while !p.held.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                plat::sleep_ms(1);
            }
            th
        });
        // (another thread takes the stream's timeouts off again and again while the word goes)
        let lifting = Arc::new(AtomicBool::new(over == "stalls lifted"));
        let lifter = lifting.load(SeqCst).then(|| {
            let (cl, l2) = (c.clone(), lifting.clone());
            plat::thread_spawn(0, Box::new(move || {
                while l2.load(SeqCst) {
                    cl.set_timeouts(None, None);
                    plat::sleep_ms(1);
                }
            }))
        });
        go.store(true, SeqCst);
        // (in a thread of its own: a read that does not come back fails the check, the run does not hang)
        let (cr, read) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
        let r2 = read.clone();
        let tr = plat::thread_spawn(0, Box::new(move || {
            let t0 = plat::time_us();
            let r = cr.read(&mut [0u8; 64]).map_err(|e| e.kind);
            *r2.lock() = Some((r, (plat::time_us() - t0) / 1000));
        }));
        let came = ended(alloc::vec![tr], &|| read.lock().is_some());
        lifting.store(false, SeqCst);
        if let Some(Some(l)) = lifter {
            l.join();
        }
        if let Some(Some(h)) = held {
            h.join();
        }
        let held = over != "gate" || wrote.lock().is_none();
        gate.open[0].store(true, SeqCst);
        if !came || over == "gate" && !ended(alloc::vec![w], &|| wrote.lock().is_some()) {
            return t.check(&format!("a last word over {what}: the read and the writer end"), false);
        }
        // (the stream is kept until the server has seen the end)
        if !ended(alloc::vec![th], &|| end.lock().is_some()) {
            return t.check(&format!("a last word over {what}: the peer ends"), false);
        }
        let (seen, r) = (*end.lock(), *read.lock());
        drop(c);
        let right = r.is_some_and(|(r, took)| (if close { r == Ok(0) } else { r.is_err() }) && ms.contains(&took));
        t.check(&format!("a connection's last word over {what} ({}): the peer gets it and the end ({r:?}, {seen:?} of {want:?} bytes)", if close { "the answer to a TLS 1.2 close_notify" } else { "a fatal error's alert" }), right && held && seen.is_some_and(|(n, eof)| eof && want.contains(&n)));
    }
}

/// a TLS 1.3 peer's close_notify ends its side alone (RFC 8446 6.1): after the end a read sees, this side still
/// writes, and its own shutdown ends the connection then -- over TCP and over a transport without write_now
fn half_close(t: &mut T) {
    let p = pki(75);
    for plain in [false, true] {
        let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) else { return t.check("a half-close: the port", false) };
        let addr = l.local_addr().unwrap_or(SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
        let (seen, scfg) = (Arc::new(plat::sync::Mutex::new(None)), ServerConfig::new(p.server.clone()));
        let s2 = seen.clone();
        let th = plat::thread_spawn(0, Box::new(move || {
            let Ok(Some((s, _))) = l.accept_timeout(5000) else { return };
            s.set_read_timeout(Some(5000));
            let tcp = Arc::new(s);
            let Ok(s) = tls::accept(Box::new(Both(tcp.clone())), scfg) else { return };
            let _ = s.write_all(b"all of it");
            s.shutdown();
            let (mut b, mut n) = ([0u8; 4096], 0);
            let eof = loop {
                match tcp.read(&mut b) {
                    Ok(0) => break true,
                    Ok(k) => n += k,
                    Err(_) => break false,
                }
            };
            *s2.lock() = Some((n, eof));
        }));
        let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
            tcp.set_read_timeout(Some(5000));
            let inner: Box<dyn Stream> = if plain { Box::new(Both(Arc::new(tcp))) } else { Box::new(tcp) };
            tls::connect(inner, ccfg).ok()
        });
        // (the client is kept until the server is through: the end it sees is the client's shutdown)
        let r = c.as_ref().map(|c| {
            let (mut b, mut got) = ([0u8; 64], Vec::new());
            let end = loop {
                match c.read(&mut b) {
                    Ok(0) => break true,
                    Ok(n) => got.extend_from_slice(&b[..n]),
                    Err(_) => break false,
                }
            };
            // (the end the peer said, not the transport's alone)
            let said = Stream::end_is_clean(c);
            let wrote = [c.write_all(&[1u8; 100]), c.write_all(&[2u8; 100])].map(|r| r.map_err(|e| e.kind));
            c.shutdown();
            (got == b"all of it" && end && said, wrote)
        });
        if let Some(th) = th {
            th.join();
        }
        drop(c);
        // (two records of 100 bytes and the close_notify)
        t.eq(&format!("a TLS 1.3 peer closed its side: this one reads the end and still writes{} (read, written, what the peer got)", if plain { ", without write_now" } else { "" }), (r, *seen.lock()), (Some((true, [Ok(()); 2])), Some((2 * 122 + 24, true))));
    }
}

/// the transport's end a read does while another thread's shutdown is in its call with the close_notify (it took
/// the word): that one ends it as it leaves, the read does not cut its call short -- the peer gets the record
/// and the end
fn end_beside_a_shutdown(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(76);
    // (over a transport that has write_now, and over one known to have none, where an answer the shutdown takes
    // along waits)
    for no_now in [false, true] {
    // (the server reads to the end: whether the client said it, and the bytes of data before)
    let seen = Arc::new(plat::sync::Mutex::new(None));
    let s2 = seen.clone();
    let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) else { return t.check("an end beside a shutdown: the port", false) };
    let addr = l.local_addr().unwrap_or(SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
    let scfg = ServerConfig::new(p.server.clone());
    let th = plat::thread_spawn(0, Box::new(move || {
        let Ok(Some((tcp, _))) = l.accept_timeout(5000) else { return };
        tcp.set_read_timeout(Some(3000));
        let tcp = Arc::new(tcp);
        let Ok(s) = tls::accept(Box::new(Both(tcp.clone())), scfg) else { return };
        let (mut b, mut n) = (alloc::vec![0u8; 4096], 0);
        let clean = loop {
            match s.read(&mut b) {
                Ok(0) => break Stream::end_is_clean(&s),
                Ok(k) => n += k,
                Err(_) => break false,
            }
        };
        // (and the transport's end behind it)
        let eof = matches!(tcp.read(&mut b), Ok(0));
        *s2.lock() = Some((n, clean, eof));
    }));
    let gate = SeqGateState::new(1);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        if let Some(th) = th {
            th.join();
        }
        return t.check("an end beside a shutdown: handshake", false);
    };
    if no_now {
        gate.no_now.store(true, SeqCst);
        let _ = c.test_read_seal();
        let _ = c.test_read_flush();
    }
    // (not by write_now: the shutdown's flush writes)
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let (cs, done) = (c.clone(), Arc::new(core::sync::atomic::AtomicBool::new(false)));
    let d2 = done.clone();
    let ts = plat::thread_spawn(0, Box::new(move || {
        cs.shutdown();
        d2.store(true, SeqCst);
    }));
    let t0 = plat::time_us();
    while !gate.entered[0].load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
        plat::sleep_ms(2);
    }
    let held = gate.entered[0].load(SeqCst);
    let t1 = plat::time_us();
    c.test_end();
    let ms = (plat::time_us() - t1) / 1000;
    gate.open[0].store(true, SeqCst);
    if !ended(alloc::vec![ts], &|| done.load(SeqCst)) {
        return t.check("an end beside a shutdown: the shutdown ends", false);
    }
    if !ended(alloc::vec![th], &|| seen.lock().is_some()) {
        return t.check("an end beside a shutdown: the server ends", false);
    }
    let (seen, lens) = (*seen.lock(), gate.lens.lock().clone());
    drop(c);
    // (the answer of 27 bytes before the close_notify where it waited)
    let want = if no_now { 27 + 24 } else { 24 };
    t.check(&format!("a TLS transport's end beside another thread's shutdown in its call{}: that one ends it as it leaves, the end does not wait for it ({ms} ms), the peer gets its close_notify (held {held}, calls {lens:?}; data, a clean end, the transport's: {seen:?})", if no_now { ", without write_now" } else { "" }), held && ms < 300 && lens == [want] && seen == Some((0, true, true)));
    }
}

/// a shutdown whose flush fails (another writer's deadline broke the stream) while a writer is in its call does not
/// cut that call short: the writer ends the transport as it leaves, its records went
fn shutdown_beside_a_writer(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(77);
    // (the server reads the data to the end, then wants the transport's end too)
    let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) else { return t.check("a shutdown beside a writer: the port", false) };
    let addr = l.local_addr().unwrap_or(SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
    let (seen, scfg) = (Arc::new(plat::sync::Mutex::new(None)), ServerConfig::new(p.server.clone()));
    let s2 = seen.clone();
    let th = plat::thread_spawn(0, Box::new(move || {
        let Ok(Some((tcp, _))) = l.accept_timeout(5000) else { return };
        tcp.set_read_timeout(Some(4000));
        let tcp = Arc::new(tcp);
        let Ok(s) = tls::accept(Box::new(Both(tcp.clone())), scfg) else { return };
        let (mut b, mut got) = (alloc::vec![0u8; 4096], Vec::new());
        while let Ok(k @ 1..) = s.read(&mut b) {
            got.extend_from_slice(&b[..k]);
        }
        let eof = matches!(tcp.read(&mut b), Ok(0));
        *s2.lock() = Some((got, eof));
    }));
    let gate = SeqGateState::new(1);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        if let Some(th) = th {
            th.join();
        }
        return t.check("a shutdown beside a writer: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let (ca, ra) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
    let ra2 = ra.clone();
    let ta = plat::thread_spawn(0, Box::new(move || *ra2.lock() = Some(ca.write_all(&[1u8; 100]).map_err(|e| e.kind))));
    let t0 = plat::time_us();
    while !gate.entered[0].load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
        plat::sleep_ms(2);
    }
    // B's deadline passes while it waits: the stream is broken for writes; then B's shutdown
    let b = c.write_all_by(&[2u8; 100], Some(plat::time_us() + 100_000)).map_err(|e| e.kind);
    let t1 = plat::time_us();
    c.shutdown();
    let ms = (plat::time_us() - t1) / 1000;
    let held = ra.lock().is_none();
    gate.open[0].store(true, SeqCst);
    if !ended(alloc::vec![ta], &|| ra.lock().is_some()) {
        return t.check("a shutdown beside a writer: the writer ends", false);
    }
    // (the client is kept until the server is through: the end it sees is the writer's)
    if !ended(alloc::vec![th], &|| seen.lock().is_some()) {
        return t.check("a shutdown beside a writer: the peer ends", false);
    }
    let (a, seen) = (*ra.lock(), seen.lock().clone());
    drop(c);
    t.check(&format!("a TLS shutdown whose flush failed does not cut another writer's call short (B {b:?}, the shutdown {ms} ms while A was held {held}, A {a:?}, the peer read {:?} bytes, the transport's end {:?})", seen.as_ref().map(|s| s.0.len()), seen.as_ref().map(|s| s.1)), b == Err(plat::net::NetErrorKind::TimedOut) && ms < 500 && held && a == Some(Ok(())) && seen == Some((alloc::vec![1u8; 100], true)));
}

/// a fatal error a read finds while A is in its call and B has sealed and waits for its turn: A's call ends as it
/// ends, B's records do not go (nothing more after a fatal error, RFC 8446 6.2), nor the alert behind them; A ends
/// the transport as it leaves.  The peer gets A's record and the end
fn nothing_after_a_fatal_error(t: &mut T) {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let p = pki(79);
    let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) else { return t.check("nothing after a fatal error: the port", false) };
    let addr = l.local_addr().unwrap_or(SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
    let (go, seen) = (Arc::new(AtomicBool::new(false)), Arc::new(plat::sync::Mutex::new(None)));
    let (g2, s2, scfg) = (go.clone(), seen.clone(), ServerConfig::new(p.server.clone()));
    let th = plat::thread_spawn(0, Box::new(move || {
        let Ok(Some((tcp, _))) = l.accept_timeout(5000) else { return };
        tcp.set_read_timeout(Some(4000));
        let tcp = Arc::new(tcp);
        let Ok(_s) = tls::accept(Box::new(Both(tcp.clone())), scfg) else { return };
        let t0 = plat::time_us();
        while !g2.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        let mut bad = alloc::vec![23u8, 3, 3, 0, 40];
        bad.extend([0x5a; 40]);
        let _ = tcp.write_all(&bad);
        // the bytes that come, and whether the end does
        let (mut b, mut n) = ([0u8; 4096], 0);
        let eof = loop {
            match tcp.read(&mut b) {
                Ok(0) => break true,
                Ok(k) => n += k,
                Err(_) => break false,
            }
        };
        *s2.lock() = Some((n, eof));
    }));
    // (a second call would go: B's, as far as the transport is concerned)
    let gate = SeqGateState::new(2);
    gate.open[1].store(true, SeqCst);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        go.store(true, SeqCst);
        if let Some(th) = th {
            th.join();
        }
        return t.check("nothing after a fatal error: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let write = |byte: u8| {
        let (cc, r) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
        let r2 = r.clone();
        (plat::thread_spawn(0, Box::new(move || *r2.lock() = Some(cc.write_all(&[byte; 100]).map_err(|e| e.kind)))), r)
    };
    let wait = |f: &dyn Fn() -> bool| {
        let t0 = plat::time_us();
        while !f() && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        f()
    };
    let (ta, ra) = write(1);
    let a_held = wait(&|| gate.entered[0].load(SeqCst));
    let (tb, rb) = write(2);
    let b_waits = wait(&|| c.test_now().is_some_and(|n| n.2 == 1));
    go.store(true, SeqCst);
    let r = c.read(&mut [0u8; 64]).map_err(|e| e.kind);
    gate.open[0].store(true, SeqCst);
    if !ended(alloc::vec![ta, tb], &|| ra.lock().is_some() && rb.lock().is_some()) {
        return t.check("nothing after a fatal error: both writers end", false);
    }
    if !ended(alloc::vec![th], &|| seen.lock().is_some()) {
        return t.check("nothing after a fatal error: the peer ends", false);
    }
    let (a, b, lens, seen) = (*ra.lock(), *rb.lock(), gate.lens.lock().clone(), *seen.lock());
    drop(c);
    // (A's record: 100 bytes, header 5, type 1, tag 16)
    t.check(&format!("after a fatal error a writer whose turn had not come sends nothing, nor the alert behind it ({a_held} {b_waits}, the read {r:?}; A {a:?}, B {b:?}, calls {lens:?}, the peer got {seen:?})"), a_held && b_waits && r.is_err() && a == Some(Ok(())) && b.is_some_and(|b| b.is_err()) && lens == [122] && seen == Some((122, true)));
}

/// a local shutdown while a read waits in the transport and writers' records wait: what comes for the read then is
/// no end the peer made, the shutdown's own end goes on -- B's records, then the close_notify, in order
fn shutdown_beside_a_read(t: &mut T) {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let p = pki(80);
    let (go, seen) = (Arc::new(AtomicBool::new(false)), Arc::new(plat::sync::Mutex::new(None)));
    let (g2, s2) = (go.clone(), seen.clone());
    let (addr, th) = server(ServerConfig::new(p.server.clone()), move |r| {
        let Ok(s) = r else { return };
        let t0 = plat::time_us();
        while !g2.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        let _ = s.write_all(b"for the read");
        s.set_timeouts(Some(5000), None);
        let (mut b, mut got) = (alloc::vec![0u8; 4096], Vec::new());
        let clean = loop {
            match s.read(&mut b) {
                Ok(0) => break Stream::end_is_clean(&s),
                Ok(k) => got.extend_from_slice(&b[..k]),
                Err(_) => break false,
            }
        };
        *s2.lock() = Some((got, clean));
    });
    // (A's call held, then B's and the close_notify's)
    let gate = SeqGateState::new(3);
    (1..3).for_each(|k| gate.open[k].store(true, SeqCst));
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok());
    let Some(c) = c else {
        go.store(true, SeqCst);
        th.join();
        return t.check("a shutdown beside a read: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let wait = |f: &dyn Fn() -> bool| {
        let t0 = plat::time_us();
        while !f() && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        f()
    };
    let run = |f: Box<dyn FnOnce(&tls::TlsStream) -> bool + Send>| {
        let (cc, r) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
        let r2 = r.clone();
        (plat::thread_spawn(0, Box::new(move || *r2.lock() = Some(f(&cc)))), r)
    };
    // the read waits in the transport; A in its call, B sealed behind it; then the shutdown
    let reads = gate.reads.load(SeqCst);
    let (tr, rr) = run(Box::new(|c| c.read(&mut [0u8; 64]).is_err()));
    let reading = wait(&|| gate.reads.load(SeqCst) > reads);
    let (ta, ra) = run(Box::new(|c| c.write_all(&[1u8; 100]).is_ok()));
    let a_held = wait(&|| gate.entered[0].load(SeqCst));
    let (tb, rb) = run(Box::new(|c| c.write_all(&[2u8; 100]).is_ok()));
    let b_waits = wait(&|| c.test_now().is_some_and(|n| n.2 == 1));
    let (ts, rs) = run(Box::new(|c| {
        c.shutdown();
        true
    }));
    let both_wait = wait(&|| c.test_now().is_some_and(|n| n.2 == 2));
    // what the peer sends now comes to the read
    go.store(true, SeqCst);
    let read_ends = wait(&|| rr.lock().is_some());
    gate.open[0].store(true, SeqCst);
    if !ended(alloc::vec![tr, ta, tb, ts], &|| rr.lock().is_some() && ra.lock().is_some() && rb.lock().is_some() && rs.lock().is_some()) {
        return t.check("a shutdown beside a read: all end", false);
    }
    if !ended(alloc::vec![Some(th)], &|| seen.lock().is_some()) {
        return t.check("a shutdown beside a read: the peer ends", false);
    }
    let (a, b, seen) = (*ra.lock(), *rb.lock(), seen.lock().clone());
    drop(c);
    let mut want = alloc::vec![1u8; 100];
    want.extend([2u8; 100]);
    t.check(&format!("a local shutdown while a read waits: what comes for the read is no end of the peer's, the writers' records and the close_notify go in order (steps {reading} {a_held} {b_waits} {both_wait} {read_ends}; A {a:?}, B {b:?}, the peer got {} bytes, a clean end {:?})", seen.as_ref().map_or(0, |s| s.0.len()), seen.as_ref().map(|s| s.1)), reading && a_held && b_waits && both_wait && read_ends && *rr.lock() == Some(true) && a == Some(true) && b == Some(true) && seen == Some((want, true)));
}

/// a transport whose write_now takes nothing and `slow` ms to say so; it notes when each write_now ended, and when
/// each wait for bytes began and how long it was
struct SlowNow {
    tcp: TcpStream,
    slow: u32,
    nows: Arc<plat::sync::Mutex<Vec<u64>>>,
    waits: Arc<plat::sync::Mutex<Vec<(u64, u32)>>>,
}

impl Stream for SlowNow {
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.tcp.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        self.tcp.write_all(buf)
    }
    fn write_now(&self, _: &[u8]) -> Option<plat::net::NetResult<usize>> {
        plat::sleep_ms(self.slow);
        self.nows.lock().push(plat::time_us());
        Some(Ok(0))
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.tcp.set_read_timeout(read_ms);
        self.tcp.set_write_timeout(write_ms);
    }
    fn wait_readable(&self, ms: u32) -> bool {
        self.waits.lock().push((plat::time_us(), ms));
        self.tcp.wait_readable(ms).unwrap_or(true)
    }
}

/// a read with an answer to send that the transport takes slowly (120 ms a try, 200 ms for the read): each wait for
/// bytes ends by the read's end, also after a try that took time, and the read ends with TimedOut soon after it
fn read_time_after_a_try(t: &mut T) {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let p = pki(78);
    let ask = Arc::new(AtomicBool::new(false));
    let a2 = ask.clone();
    let (addr, th) = server(ServerConfig::new(p.server.clone()), move |r| {
        let Ok(s) = r else { return };
        let t0 = plat::time_us();
        while !a2.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        let _ = s.test_key_update(true);
        s.set_timeouts(Some(2000), None);
        let _ = s.read(&mut [0u8; 64]);
    });
    let (nows, waits) = (Arc::new(plat::sync::Mutex::new(Vec::new())), Arc::new(plat::sync::Mutex::new(Vec::new())));
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| tls::connect(Box::new(SlowNow { tcp, slow: 120, nows: nows.clone(), waits: waits.clone() }), ccfg).ok());
    let Some(c) = c else {
        ask.store(true, SeqCst);
        th.join();
        return t.check("the read's time after a try: handshake", false);
    };
    c.set_timeouts(Some(200), None);
    ask.store(true, SeqCst);
    (nows.lock().clear(), waits.lock().clear());
    let t0 = plat::time_us();
    let r = c.read(&mut [0u8; 64]).map_err(|e| e.kind);
    let ms = (plat::time_us() - t0) / 1000;
    // Each wait is reckoned after the try before it ended: it may be as long as what was left of the read's 200 ms
    // then (a millisecond more for the rounding), whenever the system lets the thread go on to the wait.  One that
    // reckons with the time before the try waits 120 ms too long
    let (nows, waits) = (nows.lock().clone(), waits.lock().clone());
    let over: Vec<i64> = waits.iter().map(|&(at, w)| {
        let since = nows.iter().copied().filter(|&n| n <= at).max().unwrap_or(t0).saturating_sub(t0) / 1000;
        w as i64 - (201 - since as i64)
    }).collect();
    drop(c);
    th.join();
    t.check(&format!("a read whose answer the transport takes slowly keeps to its time ({r:?} after {ms} ms of 200; each wait longer than what was left after the try before it by {over:?} ms)"), r == Err(plat::net::NetErrorKind::TimedOut) && over.iter().all(|&o| o <= 0) && ms < 1500);
}

/// a write deadline over TLS is the transport's: a peer that reads on, slowly, and write_all ends at it
fn write_deadline(t: &mut T) {
    let p = pki(61);
    let read = Arc::new(core::sync::atomic::AtomicUsize::new(0));
    let r2 = read.clone();
    let (addr, th) = server(ServerConfig::new(p.server.clone()), move |r| {
        let Ok(s) = r else { return };
        let mut b = alloc::vec![0u8; 16 * 1024];
        while let Ok(n @ 1..) = s.read(&mut b) {
            r2.fetch_add(n, core::sync::atomic::Ordering::SeqCst);
            plat::sleep_ms(5);
        }
    });
    let Ok(c) = client(&addr, ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost")) else {
        th.join();
        return t.check("write deadline: handshake", false);
    };
    c.set_timeouts(Some(5000), Some(5000));
    // one write (one after the deadline would end at once, whatever the transport does): 32 MB, ten
    // seconds and more for a reader of 3 MB a second, also with what the sockets hold; sealed before the
    // deadline begins, so that it ends a write that is under way
    let sealed = c.test_seal(&alloc::vec![7u8; 32 << 20]);
    let t0 = plat::time_us();
    c.set_write_deadline(Some(t0 + 300_000));
    let r = sealed.and_then(|end| c.test_send(end));
    let ms = (plat::time_us() - t0) / 1000;
    // (some of it went: the peer reads on for a moment after the end)
    let t1 = plat::time_us();
    while read.load(core::sync::atomic::Ordering::SeqCst) == 0 && plat::time_us() - t1 < 3_000_000 {
        plat::sleep_ms(2);
    }
    let some = read.load(core::sync::atomic::Ordering::SeqCst);
    t.check(&format!("a write deadline over TLS: a slow reader's write_all ends at it ({:?} after {ms} ms of 300), under way (the peer has read {some} bytes)", r.as_ref().map_err(|e| e.kind)), matches!(&r, Err(e) if e.kind == plat::net::NetErrorKind::TimedOut) && (250..2500).contains(&ms) && some > 0);
    drop(c);
    th.join();
}

/// a write that begins after the write deadline seals nothing: TimedOut, the stream whole, and without the
/// deadline the next write goes (the peer reads its bytes alone)
fn write_after_the_deadline(t: &mut T) {
    let p = pki(62);
    let (addr, th, got) = reading_server(&p);
    let Ok(c) = client(&addr, ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost")) else {
        th.join();
        return t.check("a write after the deadline: handshake", false);
    };
    c.set_timeouts(Some(5000), Some(5000));
    c.set_write_deadline(Some(plat::time_us()));
    let late = c.write_all(&[1u8; 100]).map_err(|e| e.kind);
    let sealed = c.test_unsent();
    c.set_write_deadline(None);
    let next = c.write_all(&[2u8; 100]).map_err(|e| e.kind);
    c.shutdown();
    drop(c);
    th.join();
    let peer = got.lock().clone();
    t.check(&format!("a TLS write after its deadline seals nothing and leaves the stream whole ({late:?}, {sealed} bytes sealed, then {next:?}, the peer read {} bytes)", peer.len()), late == Err(plat::net::NetErrorKind::TimedOut) && sealed == 0 && next.is_ok() && peer == [2u8; 100]);
}

/// a writer after the stream broke seals nothing (nothing that would only pile up)
fn nothing_sealed_after_an_error(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(59);
    let (addr, th, _) = reading_server(&p);
    let gate = SeqGateState::new(0);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("nothing sealed after an error: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let first = c.write_all(&[1u8; 100]).is_err();
    let second = c.test_seal(&[2u8; 100_000]).is_err();
    let left = c.test_unsent();
    t.check(&format!("a write's error breaks the stream: later data is not sealed ({first} {second}, {left} bytes)"), first && second && left == 0);
    c.shutdown();
    drop(c);
    th.join();
}

/// A is done once its records went, though an answer a read sealed meanwhile is still to go: that one is a
/// reader's to send.  The reader's call fails while B has sealed: nothing sealed stays behind, B has the
/// error
fn nothing_left_behind_an_error(t: &mut T) {
    use core::sync::atomic::Ordering::SeqCst;
    let p = pki(60);
    let (addr, th, _) = reading_server(&p);
    let gate = SeqGateState::new(2);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = TcpStream::connect(&addr, 2000).ok().and_then(|tcp| {
        tcp.set_read_timeout(Some(5000));
        tls::connect(Box::new(SeqGate { tcp, s: gate.clone() }), ccfg).ok()
    });
    let Some(c) = c else {
        th.join();
        return t.check("nothing left behind an error: handshake", false);
    };
    gate.armed.store(true, SeqCst);
    let c = Arc::new(c);
    let wait = |f: &dyn Fn() -> bool| {
        let t0 = plat::time_us();
        while !f() && plat::time_us() - t0 < 5_000_000 {
            plat::sleep_ms(2);
        }
        f()
    };
    let (ca, ra) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
    let ra2 = ra.clone();
    let a = plat::thread_spawn(0, Box::new(move || *ra2.lock() = Some(ca.write_all(&[1u8; 100]).is_ok())));
    // A's own call held: an answer is owed behind it
    let own = wait(&|| gate.entered[0].load(SeqCst));
    let owed = c.test_read_seal().is_ok();
    gate.open[0].store(true, SeqCst);
    // A leaves without the answer (a call with it would be held)
    if !ended(alloc::vec![a], &|| ra.lock().is_some()) {
        return t.check("nothing left behind an error: A ends", false);
    }
    let (a_ok, waits) = (*ra.lock(), c.test_unsent());
    let free = !gate.entered[1].load(SeqCst) && waits > 0;
    t.check(&format!("a writer is done once its records went: an answer sealed behind them does not hold it (A {a_ok:?}, {waits} bytes wait)"), own && owed && a_ok == Some(true) && free);
    // the reader's call with the answer held: B seals (and does not come to send yet), then the call fails
    let (cr, rr) = (c.clone(), Arc::new(plat::sync::Mutex::new(None)));
    let rr2 = rr.clone();
    let r = plat::thread_spawn(0, Box::new(move || *rr2.lock() = Some(cr.test_read_flush().is_ok())));
    let answer = wait(&|| gate.entered[1].load(SeqCst));
    let b = c.test_seal(&[2u8; 50_000]).ok();
    let sealed = c.test_now().map_or(0, |n| n.0);
    gate.broken.store(true, SeqCst);
    gate.open[1].store(true, SeqCst);
    if !ended(alloc::vec![r], &|| rr.lock().is_some()) {
        return t.check("nothing left behind an error: the reader ends", false);
    }
    let left = c.test_unsent();
    let b_err = b.is_some_and(|e| c.test_send(e).is_err());
    t.check(&format!("a call's error drops what was sealed meanwhile ({own} {owed} {answer}, {sealed} bytes sealed, {left} left; A {a_ok:?}, B an error {b_err})"), own && owed && answer && sealed > 50_000 && left == 0 && a_ok == Some(true) && b_err);
    c.shutdown();
    drop(c);
    th.join();
}

/// what SeqGate's writes wait for: the first `gates` each until its `open` (10 s at most: the write
/// fails then, `expired` says so), saying so in `entered`; every later one fails
struct SeqGateState {
    gates: usize,
    armed: core::sync::atomic::AtomicBool,
    writes: core::sync::atomic::AtomicU32,
    entered: [core::sync::atomic::AtomicBool; 3],
    open: [core::sync::atomic::AtomicBool; 3],
    expired: core::sync::atomic::AtomicBool,
    /// a held call let through fails
    broken: core::sync::atomic::AtomicBool,
    /// the length of each call once armed (the failed ones too)
    lens: plat::sync::Mutex<Vec<usize>>,
    /// the deadlines write_all_by was called with
    bys: plat::sync::Mutex<Vec<Option<u64>>>,
    /// write_now is not there (None)
    no_now: core::sync::atomic::AtomicBool,
    /// the reads that began
    reads: core::sync::atomic::AtomicU32,
}

impl SeqGateState {
    fn new(gates: usize) -> Arc<SeqGateState> {
        Arc::new(SeqGateState { gates, armed: Default::default(), writes: Default::default(), entered: Default::default(), open: Default::default(), expired: Default::default(), broken: Default::default(), lens: plat::sync::Mutex::new(Vec::new()), bys: plat::sync::Mutex::new(Vec::new()), no_now: Default::default(), reads: Default::default() })
    }
}

struct SeqGate {
    tcp: TcpStream,
    s: Arc<SeqGateState>,
}

impl SeqGate {
    /// a call waits at its gate
    fn pass(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        use core::sync::atomic::Ordering::SeqCst;
        if self.s.armed.load(SeqCst) {
            self.s.lens.lock().push(buf.len());
            let k = self.s.writes.fetch_add(1, SeqCst) as usize;
            if k >= self.s.gates {
                return Err(plat::net::NetError::new(plat::net::NetErrorKind::Reset, 0));
            }
            self.s.entered[k].store(true, SeqCst);
            let t0 = plat::time_us();
            while !self.s.open[k].load(SeqCst) {
                if plat::time_us() - t0 > 10_000_000 {
                    self.s.expired.store(true, SeqCst);
                    return Err(plat::net::NetError::new(plat::net::NetErrorKind::TimedOut, 0));
                }
                plat::sleep_ms(2);
            }
            if self.s.broken.load(SeqCst) {
                return Err(plat::net::NetError::new(plat::net::NetErrorKind::Reset, 0));
            }
        }
        Ok(())
    }
}

impl Stream for SeqGate {
    fn wait_readable(&self, ms: u32) -> bool {
        self.tcp.wait_readable(ms).unwrap_or(true)
    }
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.s.reads.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
        self.tcp.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        self.pass(buf)?;
        self.tcp.write_all(buf)
    }
    fn write_now(&self, buf: &[u8]) -> Option<plat::net::NetResult<usize>> {
        if self.s.no_now.load(core::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        Some(self.pass(buf).and_then(|_| self.tcp.write_now(buf)))
    }
    fn write_all_by(&self, buf: &[u8], by: Option<u64>) -> plat::net::NetResult<()> {
        self.s.bys.lock().push(by);
        self.write_all(buf)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.tcp.set_read_timeout(read_ms);
        self.tcp.set_write_timeout(write_ms);
    }
    fn shutdown(&self) {
        let _ = self.tcp.shutdown_write();
    }
}

/// a Gate whose writes fail once `fail` is set (but for the held one, which then goes)
struct FailGate {
    gate: Gate,
    fail: Arc<core::sync::atomic::AtomicBool>,
}

impl Stream for FailGate {
    fn wait_readable(&self, ms: u32) -> bool {
        self.gate.wait_readable(ms)
    }
    fn write_now(&self, buf: &[u8]) -> Option<plat::net::NetResult<usize>> {
        Some(self.write_all(buf).map(|_| buf.len()))
    }
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.gate.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        use core::sync::atomic::Ordering::SeqCst;
        let held = self.gate.armed.load(SeqCst) && buf.len() >= 64 * 1024;
        if !held && self.fail.load(SeqCst) {
            return Err(plat::net::NetError::new(plat::net::NetErrorKind::Reset, 0));
        }
        self.gate.write_all(buf)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.gate.set_timeouts(read_ms, write_ms);
    }
    fn shutdown(&self) {
        self.gate.shutdown();
    }
}

/// a client transport whose writes of 64 KiB and more wait, once armed, until `open` (saying
/// so in `entered`)
struct Gate {
    tcp: TcpStream,
    armed: Arc<core::sync::atomic::AtomicBool>,
    entered: Arc<core::sync::atomic::AtomicBool>,
    open: Arc<core::sync::atomic::AtomicBool>,
}

impl Stream for Gate {
    fn wait_readable(&self, ms: u32) -> bool {
        self.tcp.wait_readable(ms).unwrap_or(true)
    }
    fn write_now(&self, buf: &[u8]) -> Option<plat::net::NetResult<usize>> {
        Some(self.tcp.write_now(buf))
    }
    fn read(&self, buf: &mut [u8]) -> plat::net::NetResult<usize> {
        self.tcp.read(buf)
    }
    fn write_all(&self, buf: &[u8]) -> plat::net::NetResult<()> {
        use core::sync::atomic::Ordering::SeqCst;
        if self.armed.load(SeqCst) && buf.len() >= 64 * 1024 {
            self.entered.store(true, SeqCst);
            while !self.open.load(SeqCst) {
                plat::sleep_ms(2);
            }
        }
        self.tcp.write_all(buf)
    }
    fn set_timeouts(&self, read_ms: Option<u32>, write_ms: Option<u32>) {
        self.tcp.set_read_timeout(read_ms);
        self.tcp.set_write_timeout(write_ms);
    }
    fn shutdown(&self) {
        let _ = self.tcp.shutdown_write();
    }
}

/// netio's server fed hand-made records around a real ClientHello (RFC 8446, what tlsfuzzer
/// checks): records between the parts of a handshake message, pre_shared_key's place
fn server_records(t: &mut T) {
    let p = pki(51);
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let ch_rec = tls::Conn::client(ccfg).take_out();
    let ch = ch_rec[5..].to_vec();
    let record = |ty: u8, b: &[u8]| {
        let mut r = alloc::vec![ty, 3, 1, (b.len() >> 8) as u8, b.len() as u8];
        r.extend_from_slice(b);
        r
    };
    let feed = |bytes: &[u8]| {
        let mut s = tls::Conn::server(ServerConfig::new(p.server.clone()));
        let r = s.feed(bytes);
        (r, s.take_out())
    };
    let alert = |r: &Result<(), TlsError>| match r {
        Err(TlsError::Alert(a, _)) => Some(*a),
        _ => None,
    };
    let whole = feed(&record(22, &ch));
    t.check("server records: the ClientHello as it is gets a ServerHello", whole.0.is_ok() && whole.1.first() == Some(&22));
    let mut split = record(22, &ch[..2]);
    split.extend(record(22, &ch[2..]));
    t.check("server records: a ClientHello in two records is taken", feed(&split).0.is_ok());
    // an empty application_data record between its parts is no 0-RTT data (there is no
    // ClientHello yet) and is not skipped: unexpected_message (RFC 8446 5.1)
    let mut between = record(22, &ch[..2]);
    between.extend(record(23, &[]));
    between.extend(record(22, &ch[2..]));
    t.check("server records: an empty application_data record inside the ClientHello is refused", alert(&feed(&between).0) == Some(tls::conn::AL_UNEXPECTED_MESSAGE));
    // pre_shared_key (an identity, a binder) must be the last extension (RFC 8446 4.2.11), and
    // comes with psk_key_exchange_modes (4.2.9, 9.2)
    let modes = [0u8, 45, 0, 2, 1, 1];
    let mut psk = alloc::vec![0, 41, 0, 45, 0, 8, 0, 2, b'i', b'd', 0, 0, 0, 0, 0, 33, 32];
    psk.extend_from_slice(&[7u8; 32]);
    let with_psk = |first: bool, with_modes: bool| {
        // legacy_version, random, session id, suites, compression, then the extensions
        let sid = 4 + 2 + 32;
        let suites = sid + 1 + ch[sid] as usize;
        let comp = suites + 2 + ((ch[suites] as usize) << 8 | ch[suites + 1] as usize);
        let exts = comp + 1 + ch[comp] as usize;
        let mut m = ch[..exts + 2].to_vec();
        if first {
            m.extend_from_slice(&psk);
            m.extend_from_slice(&ch[exts + 2..]);
        } else {
            m.extend_from_slice(&ch[exts + 2..]);
            if with_modes {
                m.extend_from_slice(&modes);
            }
            m.extend_from_slice(&psk);
        }
        let ext_len = m.len() - exts - 2;
        m[exts..exts + 2].copy_from_slice(&(ext_len as u16).to_be_bytes());
        let body = m.len() - 4;
        m[1..4].copy_from_slice(&(body as u32).to_be_bytes()[1..]);
        record(22, &m)
    };
    t.check("server records: pre_shared_key as the last extension is taken (a ticket not ours: ignored)", feed(&with_psk(false, true)).0.is_ok());
    t.check("server records: pre_shared_key before another extension is refused", alert(&feed(&with_psk(true, true)).0) == Some(tls::conn::AL_ILLEGAL_PARAMETER));
    t.check("server records: pre_shared_key without psk_key_exchange_modes is missing_extension", alert(&feed(&with_psk(false, false)).0) == Some(tls::conn::AL_MISSING_EXTENSION));
    // early_data in a ClientHello is empty (RFC 8446 4.2.10)
    let with_ext = |x: &[u8]| {
        let sid = 4 + 2 + 32;
        let suites = sid + 1 + ch[sid] as usize;
        let comp = suites + 2 + ((ch[suites] as usize) << 8 | ch[suites + 1] as usize);
        let exts = comp + 1 + ch[comp] as usize;
        let mut m = ch.to_vec();
        m.extend_from_slice(x);
        let ext_len = m.len() - exts - 2;
        m[exts..exts + 2].copy_from_slice(&(ext_len as u16).to_be_bytes());
        let body = m.len() - 4;
        m[1..4].copy_from_slice(&(body as u32).to_be_bytes()[1..]);
        record(22, &m)
    };
    t.check("server records: an empty early_data is taken (and the 0-RTT skipped)", feed(&with_ext(&[0, 42, 0, 0])).0.is_ok());
    t.check("server records: early_data with a body is decode_error", alert(&feed(&with_ext(&[0, 42, 0, 1, 7])).0) == Some(tls::conn::AL_DECODE_ERROR));
}

/// a server's first flight with one extension more in its ServerHello (the first record, put
/// before the others; the lengths of the extensions, the message and the record follow)
pub fn sh_with_ext(flight: &[u8], extension: &[u8]) -> Vec<u8> {
    let n = 5 + ((flight[3] as usize) << 8 | flight[4] as usize);
    let sh = &flight[5..n];
    // type and length, legacy_version, random, session id, suite, compression, extensions
    let at = 4 + 2 + 32 + 1 + sh[38] as usize + 2 + 1;
    let mut m = sh[..at].to_vec();
    let old = (sh[at] as usize) << 8 | sh[at + 1] as usize;
    m.extend_from_slice(&((old + extension.len()) as u16).to_be_bytes());
    m.extend_from_slice(extension);
    m.extend_from_slice(&sh[at + 2..]);
    let body = m.len() - 4;
    m[1..4].copy_from_slice(&(body as u32).to_be_bytes()[1..]);
    let mut out = alloc::vec![flight[0], flight[1], flight[2]];
    out.extend_from_slice(&(m.len() as u16).to_be_bytes());
    out.extend_from_slice(&m);
    out.extend_from_slice(&flight[n..]);
    out
}

/// a ClientHello's first record with one more extension at the head of its list
pub fn ch_with_ext(rec: &[u8], extension: &[u8]) -> Vec<u8> {
    let n = 5 + ((rec[3] as usize) << 8 | rec[4] as usize);
    let ch = &rec[5..n];
    // type and length, legacy_version, random, session id, suites, compression, extensions
    let mut at = 4 + 2 + 32;
    at += 1 + ch[at] as usize;
    at += 2 + ((ch[at] as usize) << 8 | ch[at + 1] as usize);
    at += 1 + ch[at] as usize;
    let old = (ch[at] as usize) << 8 | ch[at + 1] as usize;
    let mut m = ch[..at].to_vec();
    m.extend_from_slice(&((old + extension.len()) as u16).to_be_bytes());
    m.extend_from_slice(extension);
    m.extend_from_slice(&ch[at + 2..]);
    let body = m.len() - 4;
    m[1..4].copy_from_slice(&(body as u32).to_be_bytes()[1..]);
    let mut out = alloc::vec![rec[0], rec[1], rec[2]];
    out.extend_from_slice(&(m.len() as u16).to_be_bytes());
    out.extend_from_slice(&m);
    out.extend_from_slice(&rec[n..]);
    out
}

/// netio's client takes in a ServerHello only the extensions it offered that belong there (RFC
/// 8446 4.2): a GREASE value (RFC 8701 4: TLS-Anvil's finding) is unsupported_extension,
/// server_name (offered, but EncryptedExtensions answers it) illegal_parameter
fn client_extensions(t: &mut T) {
    let p = pki(52);
    let answer = |extension: &[u8]| {
        let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        let mut c = tls::Conn::client(ccfg);
        let mut s = tls::Conn::server(ServerConfig::new(p.server.clone()));
        let _ = s.feed(&c.take_out());
        let flight = s.take_out();
        let r = c.feed(&if extension.is_empty() { flight } else { sh_with_ext(&flight, extension) });
        match r {
            Ok(()) => Some(0),
            Err(TlsError::Alert(a, _)) => Some(a),
            Err(_) => None,
        }
    };
    t.check("client extensions: the server's flight as it is is taken", answer(&[]) == Some(0));
    t.check("client extensions: a GREASE extension in the ServerHello is refused", answer(&[0x0a, 0x0a, 0, 1, 0]) == Some(tls::conn::AL_UNSUPPORTED_EXTENSION));
    t.check("client extensions: server_name in the ServerHello is refused", answer(&[0, 0, 0, 0]) == Some(tls::conn::AL_ILLEGAL_PARAMETER));
    // quic_transport_parameters in a ClientHello over TCP: unsupported_extension (RFC 9001 8.2)
    let hello = |extension: &[u8]| {
        let mut c = tls::Conn::client(ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost"));
        let mut s = tls::Conn::server(ServerConfig::new(p.server.clone()));
        let ch = c.take_out();
        match s.feed(&if extension.is_empty() { ch } else { ch_with_ext(&ch, extension) }) {
            Ok(()) => Some(0),
            Err(TlsError::Alert(a, _)) => Some(a),
            Err(_) => None,
        }
    };
    t.check("server extensions: the ClientHello as it is is taken", hello(&[]) == Some(0));
    t.check("server extensions: a GREASE extension in the ClientHello is ignored", hello(&[0x0a, 0x0a, 0, 1, 0]) == Some(0));
    t.check("server extensions: quic_transport_parameters over TCP is unsupported_extension", hello(&[0, 57, 0, 2, 1, 0]) == Some(tls::conn::AL_UNSUPPORTED_EXTENSION));
    // the ServerHello in records of one byte each (TLS-Scanner's fragmentation probe could not
    // tell; tlslite-ng's server with records of 1, 50 and 111 bytes was taken)
    let ccfg = ClientConfig::new(Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let mut c = tls::Conn::client(ccfg);
    let mut s = tls::Conn::server(ServerConfig::new(p.server.clone()));
    let _ = s.feed(&c.take_out());
    let flight = s.take_out();
    let n = 5 + ((flight[3] as usize) << 8 | flight[4] as usize);
    let mut bytes = Vec::new();
    for b in &flight[5..n] {
        bytes.extend_from_slice(&[22, 3, 3, 0, 1, *b]);
    }
    bytes.extend_from_slice(&flight[n..]);
    let r = c.feed(&bytes);
    let _ = s.feed(&c.take_out());
    t.check("client records: a ServerHello in records of one byte is taken", r.is_ok() && c.established() && s.established());
}

fn schedule(t: &mut T) {
    // RFC 8448, "Simple 1-RTT Handshake"
    let mut ecdhe = [0u8; 32];
    ecdhe.copy_from_slice(&hx("8bd4054fb55b9d63fdfbacf9f04b9f0d35e6d63f537563efd46272900f89492d"));
    let s = tls::keysched::Schedule::new(crypto::HashAlg::Sha256, None, &ecdhe);
    t.eq("handshake secret", crypto::hex(&s.handshake), String::from("1dc826e93606aa6fdc0aadc12f741b01046aa6b99f691ed221a9f0ca043fbeac"));
    t.eq("master secret", crypto::hex(&s.master), String::from("18df06843d13a08bf2a449844c5f8a478001bc4d4c627984d5a41da8d0402919"));
    let mut h = [0u8; 32];
    h.copy_from_slice(&hx("860c06edc07858ee8e78f0e7428c58edd6b43f2ca3e6e95f02ed063cf0e1cad8"));
    t.eq("c hs traffic", crypto::hex(&tls::keysched::derive(crypto::HashAlg::Sha256, &s.handshake, "c hs traffic", &h)), String::from("b3eddb126e067f35a780b3abf45e2d8f3b1a950738f52e9600746a0e27a55a21"));
    t.eq("s hs traffic", crypto::hex(&tls::keysched::derive(crypto::HashAlg::Sha256, &s.handshake, "s hs traffic", &h)), String::from("b67b7d690cc16c4e75e54213cb2d37b4e9c912bcded9105d42befd59d391ad38"));
    // HKDF-Expand-Label up to its limit, 255 blocks of the hash (the counter's last value),
    // the same as crypto's HKDF-Expand of the HkdfLabel (RFC 8446 7.1)
    for (alg, n) in [(crypto::HashAlg::Sha256, 255 * 32), (crypto::HashAlg::Sha384, 255 * 48)] {
        let mut ours = alloc::vec![0u8; n];
        tls::keysched::expand_label(alg, &s.handshake, "long", b"ctx", &mut ours);
        let info = [&(n as u16).to_be_bytes()[..], &[10], b"tls13 long", &[3], b"ctx"].concat();
        let mut want = alloc::vec![0u8; n];
        match alg {
            crypto::HashAlg::Sha384 => crypto::hmac::hkdf_expand::<crypto::Sha384>(&s.handshake, &info, &mut want),
            _ => crypto::hmac::hkdf_expand::<crypto::Sha256>(&s.handshake, &info, &mut want),
        }
        t.check(&format!("HKDF-Expand-Label: 255 blocks of {:?}", alg), ours == want);
    }
}

fn certs(t: &mut T) {
    let p = pki(10);
    t.check("CA parses", p.ca.is_ca && p.ca.subject == p.ca.issuer && p.ca.signed_by(&p.ca));
    let leaf = Cert::parse(&p.server.chain[0]).unwrap_or_default();
    t.check("leaf parses", leaf.subject_cn == "localhost" && leaf.names("LOCALHOST") && leaf.names("127.0.0.1") && !leaf.names("example.org") && leaf.signed_by(&p.ca));
    t.check("chain ok", verify_chain(&[leaf.clone()], &[p.ca.clone()], NOW, Some("localhost"), Usage::Server).is_ok());
    t.check("wrong name", verify_chain(&[leaf.clone()], &[p.ca.clone()], NOW, Some("other"), Usage::Server).is_err());
    t.check("wrong usage", verify_chain(&[leaf.clone()], &[p.ca.clone()], NOW, None, Usage::Client).is_err());
    t.check("expired", verify_chain(&[leaf.clone()], &[p.ca.clone()], NOW + 400 * 86_400, None, Usage::Server).is_err());
    let other = pki(20);
    t.check("other CA", verify_chain(&[leaf.clone()], &[other.ca.clone()], NOW, None, Usage::Server).is_err());
    let mut bad = p.server.chain[0].clone();
    let n = bad.len();
    bad[n - 10] ^= 1; // the signature
    t.check("bad signature", Cert::parse(&bad).is_some_and(|c| !c.signed_by(&p.ca)));
    t.check("garbage refused", Cert::parse(b"\x30\x03\x02\x01\x00").is_none() && Cert::parse(&p.server.chain[0][..100]).is_none());
    let pem = netio::pem::encode("CERTIFICATE", &p.server.chain[0]);
    t.eq("pem round trip", netio::pem::decode(&pem, "CERTIFICATE"), Some(p.server.chain[0].clone()));
    let k8 = netio::x509::ed25519_pkcs8(&[7u8; 32]);
    t.eq("pkcs8 round trip", netio::x509::ed25519_from_pkcs8(&k8), Some([7u8; 32]));
}

/// one TLS server connection on a free port; `serve` gets the stream
fn server(cfg: ServerConfig, serve: impl FnOnce(Result<tls::TlsStream, TlsError>) + Send + 'static) -> (SocketAddr, plat::Thread) {
    let l = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok().expect("bind");
    let addr = l.local_addr().unwrap_or(SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
    let th = plat::thread_spawn(0, Box::new(move || {
        if let Ok(Some((s, _))) = l.accept_timeout(5000) {
            s.set_read_timeout(Some(5000));
            serve(tls::accept(Box::new(s), cfg));
        }
    }))
    .expect("thread");
    (addr, th)
}

fn client(addr: &SocketAddr, cfg: ClientConfig) -> Result<tls::TlsStream, TlsError> {
    let s = TcpStream::connect(addr, 2000).map_err(TlsError::Net)?;
    s.set_read_timeout(Some(5000));
    tls::connect(Box::new(s), cfg)
}

fn loopback(t: &mut T) {
    let p = pki(30);
    let anchors = Trust::Anchors(alloc::vec![p.ca.clone()]);
    // mutual TLS, 1 MB each way, an echo
    let scfg = ServerConfig { client_auth: Some(anchors.clone()), ..ServerConfig::new(p.server.clone()) };
    let seen = Arc::new(plat::sync::Mutex::new(String::new()));
    let seen2 = seen.clone();
    let (addr, th) = server(scfg, move |r| {
        if let Ok(s) = r {
            *seen2.lock() = s.peer_certs().first().map(|c| c.subject_cn.clone()).unwrap_or_default();
            let mut buf = alloc::vec![0u8; 65536];
            let mut total = 0;
            while total < 1_000_000 {
                match s.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        total += n;
                        let _ = s.write_all(&buf[..n]);
                    }
                }
            }
            s.shutdown();
        }
    });
    let ccfg = ClientConfig { identity: Some(p.client.clone()), ..ClientConfig::new(anchors.clone(), "localhost") };
    match client(&addr, ccfg) {
        Ok(c) => {
            let data: Vec<u8> = (0..1_000_000u32).map(|i| (i * 13) as u8).collect();
            let c = Arc::new(c);
            let w = c.clone();
            let d2 = data.clone();
            let writer = plat::thread_spawn(0, Box::new(move || {
                let _ = w.write_all(&d2);
            }));
            let mut got = Vec::new();
            let mut buf = alloc::vec![0u8; 65536];
            while got.len() < data.len() {
                match c.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                }
            }
            if let Some(w) = writer {
                w.join();
            }
            t.check("mTLS echo 1 MB", got == data);
            t.check("server certificate seen", c.peer_certs().first().is_some_and(|x| x.subject_cn == "localhost"));
        }
        Err(e) => t.check(&format!("mTLS handshake: {}", e), false),
    }
    th.join();
    t.eq("client certificate seen", seen.lock().clone(), String::from("agent-1"));

    // refusals
    let refuse = |t: &mut T, what: &str, scfg: ServerConfig, ccfg: ClientConfig| {
        let (addr, th) = server(scfg, |r| {
            if let Ok(s) = r {
                let mut b = [0u8; 16];
                let _ = s.read(&mut b);
            }
        });
        let r: Result<(), TlsError> = client(&addr, ccfg).and_then(|c| {
            // a server refusal of the client certificate arrives with the first read
            c.write_all(b"x").map_err(TlsError::Net)?;
            let mut b = [0u8; 4];
            match c.read(&mut b) {
                Ok(_) => Err(c.last_error().unwrap_or(TlsError::Closed)),
                Err(_) => Err(c.last_error().unwrap_or(TlsError::Closed)),
            }
        });
        th.join();
        t.check(what, r.is_err());
    };
    let other = pki(40);
    refuse(t, "unknown CA", ServerConfig::new(other.server.clone()),
           ClientConfig::new(anchors.clone(), "localhost"));
    refuse(t, "client certificate required", ServerConfig { client_auth: Some(anchors.clone()), ..ServerConfig::new(p.server.clone()) },
           ClientConfig::new(anchors.clone(), "localhost"));
    refuse(t, "client certificate of another CA", ServerConfig { client_auth: Some(anchors.clone()), client_auth_optional: true, ..ServerConfig::new(p.server.clone()) },
           ClientConfig { identity: Some(other.client.clone()), ..ClientConfig::new(anchors.clone(), "localhost") });
    refuse(t, "wrong name", ServerConfig::new(p.server.clone()),
           ClientConfig::new(anchors.clone(), "backup.example"));
    refuse(t, "wrong pin", ServerConfig::new(p.server.clone()),
           ClientConfig::new(Trust::Pinned(alloc::vec![[0u8; 32]]), ""));
    // the right pin
    let pin = crypto::sha256(&p.server.chain[0]);
    let (addr, th) = server(ServerConfig::new(p.server.clone()), |r| {
        if let Ok(s) = r {
            let _ = s.write_all(b"pinned ok");
            s.shutdown();
        }
    });
    let ok = client(&addr, ClientConfig::new(Trust::Pinned(alloc::vec![pin]), "")).map(|c| {
        let mut b = [0u8; 16];
        let n = c.read(&mut b).unwrap_or(0);
        Vec::from(&b[..n])
    });
    th.join();
    t.check("right pin", ok.as_deref() == Ok(&b"pinned ok"[..]));
}

fn https(t: &mut T) {
    use netio::http::{Headers, Request, Response};
    let p = pki(50);
    let scfg = ServerConfig { client_auth: Some(Trust::Anchors(alloc::vec![p.ca.clone()])), client_auth_optional: true, ..ServerConfig::new(p.server.clone()) };
    let wrap: netio::server::Wrap = Arc::new(move |tcp: TcpStream| {
        let s = tls::accept(Box::new(tcp), scfg.clone()).ok()?;
        Some((Box::new(s) as Box<dyn Stream>, None))
    });
    let srv = netio::Server::start_with(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), netio::ServerConfig { threads: 2, ..netio::ServerConfig::default() },
                                        Arc::new(|r: &Request| Response::text(200, &format!("über TLS: {}", r.path()))), Some(wrap));
    let Ok(srv) = srv else {
        t.check("https server", false);
        return;
    };
    let ca = p.ca.clone();
    let connector: netio::client::Connector = Arc::new(move |url: &netio::Url, tcp: TcpStream| {
        let cfg = ClientConfig::new(Trust::Anchors(alloc::vec![ca.clone()]), &url.host);
        tls::connect(Box::new(tcp), cfg).map(|s| Box::new(s) as Box<dyn Stream>).map_err(|e| netio::HttpError::Tls(format!("{}", e)))
    });
    let c = netio::Client::new().with_connector(connector);
    let url = netio::Url::parse(&format!("https://localhost:{}/hallo", srv.local_addr().port));
    let r = url.map(|u| c.get(&u, &Headers::new()));
    t.check("https GET", matches!(r, Some(Ok(ref x)) if x.status == 200 && x.body_bytes() == "über TLS: /hallo".as_bytes()));
    srv.stop();
}

// ------------------------------------------------------------------ interop modes

/// the PKI of the --tls-* modes: Ed25519, or the keys of --key p256 / p384 / rsa (the first of
/// a list: `--key p256,p384`)
fn mode_pki() -> Pki {
    let first = plat::arg_value("--key").and_then(|k| k.split(',').next().and_then(crate::tlsweb::Kind::parse));
    match first {
        Some(k) if k != crate::tlsweb::Kind::Ed25519 => {
            let w = crate::tlsweb::pki(60, k);
            Pki { ca: w.ca, server: w.server, client: w.client }
        }
        _ => pki(60),
    }
}

/// the servers' further identities: those of the other kinds of `--key a,b,c` (each of a CA of
/// its own), for the choice by the client's signature schemes
fn mode_more() -> Vec<Identity> {
    let kinds = plat::arg_value("--key").unwrap_or_default();
    kinds.split(',').skip(1).filter_map(crate::tlsweb::Kind::parse).enumerate().map(|(i, k)| crate::tlsweb::pki(61 + i as u8, k).server).collect()
}

/// --alpn a,b: the protocols of the --tls-* modes
fn mode_alpn() -> Vec<String> {
    plat::arg_value("--alpn").map(|a| a.split(',').filter(|p| !p.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// --tls-pki DIR [--key KIND]: write ca.pem, server.pem / server.key, client.pem / client.key
/// (PKCS #8)
pub fn write_pki(dir: &str) -> i32 {
    let p = mode_pki();
    let w = |name: &str, s: String| plat::write_file(&plat::fs::join(dir, name), s.as_bytes());
    let key = |id: &Identity| netio::pem::encode("PRIVATE KEY", &id.key.to_pkcs8().unwrap_or_default());
    let ok = w("ca.pem", netio::pem::encode("CERTIFICATE", &p.ca.der))
        && w("server.pem", netio::pem::encode("CERTIFICATE", &p.server.chain[0]))
        && w("server.key", key(&p.server))
        && w("client.pem", netio::pem::encode("CERTIFICATE", &p.client.chain[0]))
        && w("client.key", key(&p.client));
    if ok { 0 } else { 1 }
}

/// --tickets [--early N]: session tickets of the --tls-* server modes, and 0-RTT of up to N bytes
fn mode_tickets() -> (Option<Arc<tls::Tickets>>, u32) {
    let on = plat::args().iter().any(|a| a == "--tickets");
    let early = plat::arg_value("--early").and_then(|n| n.parse().ok()).unwrap_or(0);
    (on.then(|| Arc::new(tls::Tickets::new())), early)
}

/// --ocsp FILE: the OCSP response (DER) the --tls-serve server staples for its certificate
fn mode_ocsp(p: &Pki) -> Result<Option<Arc<tls::Staples>>, String> {
    let Some(f) = plat::arg_value("--ocsp") else { return Ok(None) };
    let der = plat::read_file(&f).ok_or_else(|| format!("cannot read {}", f))?;
    let st = Arc::new(tls::Staples::new());
    st.set(&p.server.chain, Some(&p.ca), der)?;
    Ok(Some(st))
}

/// --tls-serve PORT [--mtls] [--tickets [--early N]] [--ocsp FILE]: answer one HTTPS request per
/// connection (for curl / openssl)
pub fn serve(port: u16, mtls: bool) -> i32 {
    let p = mode_pki();
    let ocsp = match mode_ocsp(&p) {
        Ok(o) => o,
        Err(e) => {
            plat::write_stderr(format!("--ocsp: {}\n", e).as_bytes());
            return 1;
        }
    };
    // --mtls-optional: a client certificate asked for, not required
    let optional = plat::args().iter().any(|a| a == "--mtls-optional");
    let client_auth = if mtls || optional { Some(Trust::Anchors(alloc::vec![p.ca.clone()])) } else { None };
    let (tickets, early_data) = mode_tickets();
    let scfg = ServerConfig {
        client_auth,
        client_auth_optional: optional,
        alpn: mode_alpn(),
        identities: mode_more(),
        tickets,
        early_data,
        ocsp,
        ..ServerConfig::new(p.server.clone())
    };
    // the answer names the client certificate and a resumption: "JFLib tls ok agent-1 resumed"
    let wrap: netio::server::Wrap = Arc::new(move |tcp: TcpStream| match tls::accept(Box::new(tcp), scfg.clone()) {
        Ok(s) => {
            let mut who = s.peer_certs().first().map(|c| c.subject_cn.clone());
            if s.resumed() {
                who = Some(format!("{} resumed", who.unwrap_or_default()).trim_start().into());
            }
            Some((Box::new(s) as Box<dyn Stream>, who))
        }
        Err(e) => {
            plat::write_stderr(format!("handshake: {}\n", e).as_bytes());
            None
        }
    });
    let h = |r: &netio::http::Request| netio::http::Response::text(200, &format!("JFLib tls ok {}\n", r.client_id.clone().unwrap_or_default()));
    match netio::Server::start_with(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), netio::ServerConfig { threads: 16, ..netio::ServerConfig::default() }, Arc::new(h), Some(wrap)) {
        Ok(_srv) => loop {
            plat::sleep_ms(1000);
        },
        Err(_) => 1,
    }
}

/// --tls-echo PORT: netio's TLS server sending every line back as it came, in one write (one
/// record up to 2^14 bytes); tlsfuzzer's test-tls13-lengths expects that of its server (it names
/// `openssl s_server -rev`, which keeps the length too).  Four threads take the connections
pub fn echo(port: u16) -> i32 {
    let p = mode_pki();
    let (tickets, early_data) = mode_tickets();
    let scfg = ServerConfig { tickets, early_data, ..ServerConfig::new(p.server.clone()) };
    let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, port)) else { return 1 };
    let l = Arc::new(l);
    let mut threads = Vec::new();
    for _ in 0..4 {
        let (l, scfg) = (l.clone(), scfg.clone());
        threads.extend(plat::thread_spawn(256 * 1024, Box::new(move || loop {
            let Ok(Some((tcp, _))) = l.accept_timeout(1000) else { continue };
            tcp.set_read_timeout(Some(10_000));
            let Ok(s) = tls::accept(Box::new(tcp), scfg.clone()) else { continue };
            let (mut line, mut b) = (Vec::new(), [0u8; 4096]);
            while let Ok(n) = s.read(&mut b) {
                if n == 0 {
                    break;
                }
                for &c in &b[..n] {
                    line.push(c);
                    if c == b'\n' {
                        let _ = s.write_all(&line);
                        line.clear();
                    }
                }
            }
        })));
    }
    for t in threads {
        t.join();
    }
    1
}

/// --tls-get HOST PORT [--mtls] [--resume N [--early]] [--revocation off|stapled|required]
/// [--web] [--show-ocsp]: one HTTPS GET against an OpenSSL server -> the body on stdout.
/// --resume N: N connections one after another, sharing their tickets, each body after a line
/// "--- connection I: resumed R, early E" (E: the bytes of the request the server took as
/// 0-RTT); --early sends the request as 0-RTT when a ticket allows.  --web: Trust::System with
/// the CA (TLS 1.2 too); --show-ocsp: a line "--- ocsp: N bytes stapled" (0: none)
pub fn get(host: &str, port: u16, mtls: bool) -> i32 {
    let p = mode_pki();
    let runs: usize = plat::arg_value("--resume").and_then(|n| n.parse().ok()).unwrap_or(0);
    let early = plat::args().iter().any(|a| a == "--early");
    let show_ocsp = plat::args().iter().any(|a| a == "--show-ocsp");
    let sessions = (runs > 0).then(|| Arc::new(tls::Sessions::default()));
    let revocation = match plat::arg_value("--revocation").as_deref() {
        Some("off") => tls::Revocation::Off,
        Some("required") => tls::Revocation::Required,
        _ => tls::Revocation::Stapled,
    };
    let trust = if plat::args().iter().any(|a| a == "--web") { Trust::System(alloc::vec![p.ca.clone()]) } else { Trust::Anchors(alloc::vec![p.ca.clone()]) };
    let cfg = ClientConfig {
        identity: if mtls { Some(p.client.clone()) } else { None },
        alpn: mode_alpn(),
        sessions,
        revocation,
        ..ClientConfig::new(trust, host)
    };
    let req = format!("GET / HTTP/1.0\r\nHost: {}\r\n\r\n", host);
    for i in 0..runs.max(1) {
        let Ok(tcp) = TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), 3000) else { return 3 };
        tcp.set_read_timeout(Some(5000));
        let r = if early { tls::connect_early(Box::new(tcp), cfg.clone(), req.as_bytes()) } else { tls::connect(Box::new(tcp), cfg.clone()).map(|s| (s, 0)) };
        match r {
            Ok((s, taken)) => {
                let _ = s.write_all(&req.as_bytes()[taken..]);
                let mut out = Vec::new();
                let mut b = [0u8; 4096];
                while let Ok(n) = s.read(&mut b) {
                    if n == 0 {
                        break;
                    }
                    out.extend_from_slice(&b[..n]);
                }
                // close_notify: OpenSSL forgets a session that ends without it
                s.shutdown();
                if runs > 0 {
                    plat::write_stdout(format!("--- connection {}: resumed {}, early {}\n", i + 1, s.resumed(), taken).as_bytes());
                }
                if show_ocsp {
                    plat::write_stdout(format!("--- ocsp: {} bytes stapled, {}\n", s.ocsp_response().map_or(0, |o| o.len()), s.version().0).as_bytes());
                }
                plat::write_stdout(&out);
            }
            Err(e) => {
                plat::write_stderr(format!("tls: {}\n", e).as_bytes());
                return 1;
            }
        }
    }
    0
}

/// --tls-anvil-client PORT: one connection of netio's web client (TLS 1.3 and the TLS 1.2
/// fallback, the public suites) to TLS-Anvil on 127.0.0.1:PORT, the trigger of
/// tools/tlsanvil_check.py.  TLS-Anvil makes its certificates up for every test, so the check is
/// a Trust::Custom that takes every chain (in this test program only); TLS-Anvil judges the
/// client by what it sends.  An HTTP GET, read until the end or 5 s, then close_notify as a
/// program closes a connection (RFC 8446 6.1); how it ended goes to stderr, one line
pub fn anvil_client(port: u16) -> i32 {
    let accept_all: netio::tls::Verifier = Arc::new(|_, _, _| Ok(()));
    let cfg = ClientConfig::new(Trust::Custom(accept_all), "localhost");
    let Ok(tcp) = TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), 3000) else { return 3 };
    tcp.set_read_timeout(Some(5000));
    match tls::connect(Box::new(tcp), cfg) {
        Ok(s) => {
            let _ = s.write_all(b"GET / HTTP/1.0\r\nHost: localhost\r\n\r\n");
            let (mut b, mut got) = ([0u8; 4096], 0);
            let end = loop {
                match s.read(&mut b) {
                    Ok(0) => break String::from(if s.end_is_clean() { "close_notify" } else { "end without close_notify" }),
                    Ok(n) => got += n,
                    Err(e) => break format!("read: {}", e),
                }
            };
            s.shutdown();
            plat::write_stderr(format!("{}: {} bytes, {}\n", s.version().0, got, end).as_bytes());
            0
        }
        Err(e) => {
            plat::write_stderr(format!("handshake: {}\n", e).as_bytes());
            1
        }
    }
}

/// --tls-web URL [--ca FILE]: an HTTPS GET with the system's CAs (and FILE's): prints
/// "VERSION SUITE STATUS BYTES" (tools/tls_web_check.py) or the error
pub fn web(url: &str, ca: Option<&str>) -> i32 {
    let extra: Vec<netio::x509::Cert> = ca
        .and_then(plat::read_file)
        .map(|b| netio::pem::decode_all(&String::from_utf8_lossy(&b), "CERTIFICATE").iter().filter_map(|d| netio::x509::Cert::parse(d)).collect())
        .unwrap_or_default();
    let Some(u) = netio::Url::parse(url) else { return 2 };
    let seen: Arc<plat::sync::Mutex<(&'static str, u16, u16, usize)>> = Arc::new(plat::sync::Mutex::new(("", 0, 0, 0)));
    let s2 = seen.clone();
    // --revocation required: a stapled OCSP response must be there and say good
    let required = plat::arg_value("--revocation").as_deref() == Some("required");
    let connector: netio::client::Connector = Arc::new(move |url: &netio::Url, tcp: TcpStream| {
        let mut cfg = ClientConfig::new(Trust::System(extra.clone()), &url.host);
        if required {
            cfg.revocation = tls::Revocation::Required;
        }
        let s = tls::connect(Box::new(tcp), cfg).map_err(|e| netio::HttpError::Tls(format!("{}", e)))?;
        let (v, suite) = s.version();
        *s2.lock() = (v, suite, s.group(), s.ocsp_response().map_or(0, |o| o.len()));
        Ok(Box::new(s) as Box<dyn Stream>)
    });
    let c = netio::Client::new().with_connector(connector);
    match c.get(&u, &netio::http::Headers::new()) {
        Ok(r) => {
            let (v, suite, group, staple) = *seen.lock();
            plat::write_stdout(format!("{} 0x{:04X} {} {} group 0x{:04X} ocsp {}\n", v, suite, r.status, r.body_bytes().len(), group, staple).as_bytes());
            0
        }
        Err(e) => {
            plat::write_stdout(format!("error {}\n", e).as_bytes());
            1
        }
    }
}
