// run -- the engine on plat's sockets: port 5353 shared, both groups joined on every interface,
// one thread per family that receives and runs the timers (see mod.rs)

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use netpkt::dns::{self as wire, RData, Rr, TYPE_A, TYPE_AAAA, TYPE_PTR, TYPE_SRV, TYPE_TXT};
use plat::net::{Interface, IpAddr, NetError, NetErrorKind, NetResult, SocketAddr, UdpSocket, MDNS_PORT, MDNS_V4, MDNS_V6};
use plat::sync::Mutex;

use super::engine::{self, Engine, Event, Out, Service, To};
use super::{arrival_link, first_label, split_interfaces, txt_entries, Found};

/// how often the interfaces are read again (ms)
const IFACE_MS: u64 = 10_000;
/// events kept for the owner at most
const MAX_EVENTS: usize = 4096;

struct Shared {
    engine: Mutex<Engine>,
    v4: Option<UdpSocket>,
    v6: Option<UdpSocket>,
    /// held from the engine's poll to the last datagram sent: what one poll gave goes out before
    /// what a later one gives (a goodbye after the answers polled before it), and multicast sends
    /// set the outgoing interface first, one at a time.  Taken before the engine's lock
    send: Mutex<()>,
    stop: AtomicBool,
    /// the engine's events for the owner, in the order it gave them (put here under the send
    /// lock); taken after the engine's lock
    events: Mutex<Vec<Event>>,
    /// events were dropped (more than MAX_EVENTS waited): a Browser compares what it reported
    /// with the cache
    overflow: AtomicBool,
    /// the interfaces the sockets joined the groups on (index, family IPv6)
    joined: Mutex<Vec<(u32, bool)>>,
    /// the loopback interfaces (loopback_indices): this host's own datagrams come by them.  Taken
    /// before the engine's lock
    loopback: Mutex<Vec<u32>>,
}

fn now_ms() -> u64 {
    plat::time_us() / 1000
}

impl Shared {
    fn start(host: Option<&str>) -> NetResult<(Arc<Shared>, Vec<plat::Thread>)> {
        let (ifaces, loopback) = split_interfaces(plat::net::interfaces());
        let v4 = UdpSocket::bind_shared(&SocketAddr::new(IpAddr::UNSPECIFIED_V4, MDNS_PORT));
        let v6 = UdpSocket::bind_shared(&SocketAddr::new(IpAddr::V6([0; 16]), MDNS_PORT));
        if let (Err(e), Err(_)) = (&v4, &v6) {
            return Err(e.clone());
        }
        for s in [&v4, &v6].into_iter().flatten() {
            let _ = s.set_multicast_hops(255);
            let _ = s.set_multicast_loop(true);
            // each datagram with the interface it came in by, where the system says (serve)
            let _ = s.set_recv_interface(true);
        }
        let s = Arc::new(Shared {
            engine: Mutex::new(Engine::new(host, Vec::new(), plat::random_u64())),
            v4: v4.ok(),
            v6: v6.ok(),
            send: Mutex::new(()),
            stop: AtomicBool::new(false),
            events: Mutex::new(Vec::new()),
            overflow: AtomicBool::new(false),
            joined: Mutex::new(Vec::new()),
            loopback: Mutex::new(Vec::new()),
        });
        s.update(ifaces, loopback, now_ms());
        let mut threads: Vec<plat::Thread> = Vec::new();
        // the interfaces are read again by one of the threads: IPv4's, else IPv6's
        let refresher = s.v4.is_none();
        for v6 in [false, true] {
            if (if v6 { &s.v6 } else { &s.v4 }).is_none() {
                continue;
            }
            let sh = s.clone();
            let refresh = v6 == refresher;
            let Some(t) = plat::thread_spawn(128 * 1024, Box::new(move || sh.serve(v6, refresh))) else {
                // the thread started before this one stops (nothing is returned that could stop it)
                s.stop.store(true, Ordering::Release);
                for t in threads.drain(..) {
                    t.join();
                }
                return Err(NetError::new(NetErrorKind::Other, 0));
            };
            threads.push(t);
        }
        Ok((s, threads))
    }

    /// new interfaces (and the loopback's indices): the groups joined on the new ones, the engine
    /// told (under the send lock: not between a poll and what its sends gave)
    fn update(&self, ifaces: Vec<Interface>, loopback: Vec<u32>, now: u64) {
        let _g = self.send.lock();
        *self.loopback.lock() = loopback;
        let mut joined = self.joined.lock();
        for i in &ifaces {
            if i.ipv4().is_some() && !joined.contains(&(i.index, false)) {
                if let Some(s) = &self.v4 {
                    if s.join_multicast(&MDNS_V4, i).is_ok() {
                        joined.push((i.index, false));
                    }
                }
            }
            if i.addrs.iter().any(|(a, _)| matches!(a, IpAddr::V6(_))) && !joined.contains(&(i.index, true)) {
                if let Some(s) = &self.v6 {
                    if s.join_multicast(&MDNS_V6, i).is_ok() {
                        joined.push((i.index, true));
                    }
                }
            }
        }
        // only the links the sockets joined (a family without a socket, or whose join failed, is
        // left out: its answers could not be heard)
        let usable: Vec<Interface> = ifaces.into_iter().filter(|i| joined.iter().any(|(x, _)| *x == i.index)).collect();
        let links = joined.clone();
        drop(joined);
        self.engine.lock().set_links(usable, links, now);
    }

    /// one family's loop: receive (up to the engine's next timer), hand it over, send what is due
    fn serve(&self, v6: bool, refresh: bool) {
        let Some(sock) = (if v6 { &self.v6 } else { &self.v4 }) else { return };
        let mut buf = alloc::vec![0u8; 9000];
        let mut ifaces_at = now_ms();
        while !self.stop.load(Ordering::Acquire) {
            let now = now_ms();
            let wake = self.engine.lock().next_wake(now);
            let wait = wake.saturating_sub(now).clamp(1, 200) as u32;
            if let Ok((n, from, index)) = sock.recv_from_on(&mut buf, wait) {
                let loopback = self.loopback.lock();
                let mut e = self.engine.lock();
                if let Some(iface) = arrival_link(e.interfaces(), &from, index, &loopback) {
                    e.handle(&buf[..n], from, iface, now_ms());
                }
            }
            if refresh && now_ms().saturating_sub(ifaces_at) >= IFACE_MS {
                ifaces_at = now_ms();
                let (ifaces, loopback) = split_interfaces(plat::net::interfaces());
                self.update(ifaces, loopback, ifaces_at);
            }
            self.flush();
        }
    }

    /// what the engine has due: sent; its events kept for the owner (with_engine)
    fn flush(&self) {
        self.with_engine(|e, now| (e.poll(now), ()));
    }

    /// f on the engine -> the datagrams it gave, sent before anything another call gives (the send
    /// lock held from f to the last one) -> f's other result
    fn with_engine<R>(&self, f: impl FnOnce(&mut Engine, u64) -> (Vec<Out>, R)) -> R {
        let _g = self.send.lock();
        let (outs, r, ifaces) = {
            let mut e = self.engine.lock();
            let (outs, r) = f(&mut e, now_ms());
            (outs, r, e.interfaces().to_vec())
        };
        let failed = self.send_all(&outs, &ifaces);
        // what did not go out counts as not sent (no probe, announcement or refresh there), then
        // the events are taken (an announcement that went nowhere gives no Ready) and queued in
        // the engine's order before the send lock is let go (a later poll's come after)
        let events = {
            let mut e = self.engine.lock();
            if !failed.is_empty() {
                e.send_failed(&failed, now_ms());
            }
            e.events()
        };
        if !events.is_empty() {
            let mut q = self.events.lock();
            q.extend(events);
            let over = q.len().saturating_sub(MAX_EVENTS);
            if over > 0 {
                q.drain(..over);
                self.overflow.store(true, Ordering::Release);
            }
        }
        r
    }

    /// (the send lock held) the datagrams out -> the links a multicast datagram could not go on
    fn send_all(&self, outs: &[Out], ifaces: &[Interface]) -> Vec<(u32, bool)> {
        let mut failed: Vec<(u32, bool)> = Vec::new();
        for o in outs {
            match &o.to {
                To::Group { iface, v6 } => {
                    let sent = match (if *v6 { &self.v6 } else { &self.v4 }, ifaces.iter().find(|i| i.index == *iface)) {
                        (Some(sock), Some(i)) => sock.set_multicast_interface(i).is_ok() && sock.send_to(&o.data, &SocketAddr::new(if *v6 { MDNS_V6 } else { MDNS_V4 }, MDNS_PORT)).is_ok(),
                        _ => false,
                    };
                    if !sent && !failed.contains(&(*iface, *v6)) {
                        failed.push((*iface, *v6));
                    }
                }
                To::Unicast(a) => {
                    let v6 = matches!(a.ip, IpAddr::V6(_)) && a.ip.mapped_v4().is_none();
                    if let Some(sock) = if v6 { &self.v6 } else { &self.v4 } {
                        let _ = sock.send_to(&o.data, a);
                    }
                }
            }
        }
        failed
    }

    /// the events and whether some were dropped before them, taken together (an overflow after
    /// this is the next take's)
    fn take_events(&self) -> (Vec<Event>, bool) {
        let mut q = self.events.lock();
        let events = core::mem::take(&mut *q);
        (events, self.overflow.swap(false, Ordering::AcqRel))
    }

    fn shut(&self, threads: &mut Vec<plat::Thread>) {
        self.with_engine(|e, now| (e.goodbye_all(now), ()));
        self.stop.store(true, Ordering::Release);
        for t in threads.drain(..) {
            t.join();
        }
    }
}

/// answers for this host and the services it registers (see mod.rs)
pub struct Responder {
    s: Arc<Shared>,
    threads: Vec<plat::Thread>,
}

impl Responder {
    /// for this computer's host name (plat::net::hostname, its first label, under .local)
    pub fn new() -> NetResult<Responder> {
        Responder::with_host(&plat::net::hostname())
    }

    /// for a host name of the program's choice ("lab-printer" -> lab-printer.local)
    pub fn with_host(host: &str) -> NetResult<Responder> {
        if !plat::policy::net_mdns_allowed(plat::policy::MDNS_ANNOUNCE) {
            return Err(NetError::new(NetErrorKind::Denied, 0));
        }
        let label = host.trim_end_matches('.').split('.').next().unwrap_or("");
        if label.is_empty() || wire::labels(label).is_none_or(|l| l.len() != 1 || l[0].len() > 63) {
            return Err(NetError::new(NetErrorKind::Other, 0));
        }
        let (s, threads) = Shared::start(Some(label))?;
        Ok(Responder { s, threads })
    }

    /// the host name it answers for now ("thinkpad.local"; "thinkpad-2.local" when taken)
    pub fn host(&self) -> String {
        String::from(self.s.engine.lock().host())
    }

    /// announce a service (probed first; its name may change, Registration::name).  Denied
    /// without net.mdns announce where it is called (a plugin's scope too): the responder's threads
    /// announce it later outside that scope
    pub fn register(&self, svc: &Service) -> NetResult<Registration> {
        if !plat::policy::net_mdns_allowed(plat::policy::MDNS_ANNOUNCE) {
            return Err(NetError::new(NetErrorKind::Denied, 0));
        }
        if svc.instance.is_empty() || svc.instance.len() > 63 || !svc.service.starts_with('_') {
            return Err(NetError::new(NetErrorKind::Other, 0));
        }
        if svc.txt.iter().any(|t| t.len() > 255) {
            return Err(NetError::new(NetErrorKind::Other, 0));
        }
        // its probe and each of its records must fit a datagram (MAX_PACKET)
        if !self.s.engine.lock().fits(svc) {
            return Err(NetError::new(NetErrorKind::Other, 0));
        }
        let id = self.s.engine.lock().register(svc, now_ms());
        self.s.flush();
        Ok(Registration { s: self.s.clone(), id })
    }
}

impl Drop for Responder {
    fn drop(&mut self) {
        self.s.shut(&mut self.threads);
    }
}

/// a registered service; dropping it withdraws it (goodbye)
pub struct Registration {
    s: Arc<Shared>,
    id: u64,
}

impl Registration {
    /// its name now ("My Printer._ipp._tcp.local"; "My Printer (2)..." once the first was taken)
    pub fn name(&self) -> String {
        self.s.engine.lock().name(self.id).unwrap_or_default()
    }

    /// whether it passed its probes and was announced (read once the datagrams of the last poll
    /// went out or failed: the send lock)
    pub fn ready(&self) -> bool {
        let _g = self.s.send.lock();
        self.s.engine.lock().ready(self.id)
    }

    /// wait until it is announced (about 1.5 s; longer after a conflict) -> its name;
    /// TimedOut when that took longer than ms
    pub fn wait(&self, ms: u32) -> NetResult<String> {
        let end = now_ms() + ms as u64;
        loop {
            // ready and its name read together (a Responder dropped meanwhile withdraws it), once
            // what the last poll sent went out or failed (the send lock: a failed announcement
            // is not counted)
            {
                let _g = self.s.send.lock();
                let e = self.s.engine.lock();
                if let (true, Some(n)) = (e.ready(self.id), e.name(self.id)) {
                    return Ok(n);
                }
            }
            let now = now_ms();
            if now >= end {
                return Err(NetError::new(NetErrorKind::TimedOut, 0));
            }
            plat::sleep_ms(end.saturating_sub(now).min(20) as u32);
        }
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        // the goodbye goes after any answer a thread polled before (the send lock)
        let id = self.id;
        self.s.with_engine(|e, now| {
            e.unregister(id, now);
            (e.poll(now), ())
        });
    }
}

/// what a Browser saw
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Browse {
    /// an instance on a link, resolved (again when its SRV, TXT or addresses changed)
    Found(Found),
    /// an instance on a link said goodbye, its records ran out, or its host has no address
    /// left (Found again when it comes back)
    Lost { name: String, iface: u32 },
}

/// an instance on a link
struct Instance {
    name: String,
    iface: u32,
    last: Option<Found>,
}

/// the asks for one name (an instance's SRV and TXT, a target's addresses)
struct Asked {
    name: String,
    ids: Vec<u64>,
}

struct State {
    insts: Vec<Instance>,
    asked: Vec<Asked>,
    out: Vec<Browse>,
}

/// watches a service type on the link (see mod.rs)
pub struct Browser {
    s: Arc<Shared>,
    threads: Vec<plat::Thread>,
    service: String,
    ask: u64,
    state: Mutex<State>,
}

impl Browser {
    /// "_http._tcp" (or "_printer._sub._ipp._tcp": a subtype).  Denied without net.mdns query
    /// where it is called (a plugin's scope too): its threads send the queries outside that scope
    pub fn new(service: &str) -> NetResult<Browser> {
        if !plat::policy::net_mdns_allowed(plat::policy::MDNS_QUERY) {
            return Err(NetError::new(NetErrorKind::Denied, 0));
        }
        let service = engine::local(service);
        let (s, threads) = Shared::start(None)?;
        let ask = s.engine.lock().ask(&service, TYPE_PTR, now_ms());
        Ok(Browser { s, threads, service, ask, state: Mutex::new(State { insts: Vec::new(), asked: Vec::new(), out: Vec::new() }) })
    }

    /// a Browser without sockets or threads on these interfaces, fed by hand (feed, push_event;
    /// tests): what it would send fails, as a link that cannot send
    #[doc(hidden)]
    pub fn offline(service: &str, ifaces: Vec<Interface>) -> Browser {
        let service = engine::local(service);
        let s = Arc::new(Shared {
            engine: Mutex::new(Engine::new(None, ifaces, 1)),
            v4: None,
            v6: None,
            send: Mutex::new(()),
            stop: AtomicBool::new(false),
            events: Mutex::new(Vec::new()),
            overflow: AtomicBool::new(false),
            joined: Mutex::new(Vec::new()),
            loopback: Mutex::new(Vec::new()),
        });
        let ask = s.engine.lock().ask(&service, TYPE_PTR, now_ms());
        Browser { s, threads: Vec::new(), service, ask, state: Mutex::new(State { insts: Vec::new(), asked: Vec::new(), out: Vec::new() }) }
    }

    /// a datagram as if it came in on an interface (offline Browsers; tests)
    #[doc(hidden)]
    pub fn feed(&self, data: &[u8], from: SocketAddr, iface: u32) {
        self.s.engine.lock().handle(data, from, iface, now_ms());
    }

    /// an event into the queue, as the engine's would come (tests: one taken before an overflow)
    #[doc(hidden)]
    pub fn push_event(&self, ev: Event) {
        self.s.events.lock().push(ev);
    }

    /// the next thing seen within ms (0: what is there now) -> None when nothing came
    pub fn next(&self, ms: u32) -> Option<Browse> {
        let end = now_ms() + ms as u64;
        loop {
            self.s.flush();
            self.digest();
            if let Some(b) = {
                let mut st = self.state.lock();
                (!st.out.is_empty()).then(|| st.out.remove(0))
            } {
                return Some(b);
            }
            let now = now_ms();
            if now >= end {
                return None;
            }
            plat::sleep_ms(end.saturating_sub(now).min(20) as u32);
        }
    }

    /// ask for these types at a name, once (kept while an instance needs it)
    fn ask_for(&self, asked: &mut Vec<Asked>, name: &str, types: &[u16]) {
        if asked.iter().any(|a| engine::same_name(&a.name, name)) {
            return;
        }
        let mut e = self.s.engine.lock();
        let now = now_ms();
        let ids = types.iter().map(|t| e.ask(name, *t, now)).collect();
        asked.push(Asked { name: String::from(name), ids });
    }

    /// the engine's events -> instances per link asked for, resolved, lost
    fn digest(&self) {
        let (events, dropped) = self.s.take_events();
        let mut st = self.state.lock();
        let st = &mut *st;
        let mut touched: Vec<(String, u32)> = Vec::new();
        // an instance gone: its asks may end (prune)
        let mut gone_any = false;
        for ev in events {
            match ev {
                Event::Added { rr, iface } if rr.rtype == TYPE_PTR && engine::same_name(&rr.name, &self.service) => {
                    let RData::Ptr(inst) = rr.data else { continue };
                    if !st.insts.iter().any(|i| i.iface == iface && engine::same_name(&i.name, &inst)) {
                        st.insts.push(Instance { name: inst.clone(), iface, last: None });
                    }
                    self.ask_for(&mut st.asked, &inst, &[TYPE_SRV, TYPE_TXT]);
                    touched.push((inst, iface));
                }
                Event::Removed { rr, iface } if rr.rtype == TYPE_PTR && engine::same_name(&rr.name, &self.service) => {
                    let RData::Ptr(inst) = rr.data else { continue };
                    // gone on this link only when the link has it no more
                    let still = self.s.engine.lock().cached(&self.service, TYPE_PTR, now_ms()).iter().any(|(r, i)| *i == iface && r.data == RData::Ptr(inst.clone()));
                    if still {
                        continue;
                    }
                    if let Some(k) = st.insts.iter().position(|i| i.iface == iface && engine::same_name(&i.name, &inst)) {
                        let gone = st.insts.remove(k);
                        gone_any = true;
                        if gone.last.is_some() {
                            st.out.push(Browse::Lost { name: gone.name, iface });
                        }
                    }
                }
                Event::Added { rr, iface } | Event::Removed { rr, iface } => {
                    let now = now_ms();
                    for i in st.insts.iter().filter(|i| i.iface == iface) {
                        let target = i.last.as_ref().map(|f| f.host.clone()).or_else(|| {
                            self.s.engine.lock().cached(&i.name, TYPE_SRV, now).into_iter().find(|(_, x)| *x == iface).and_then(|(r, _)| match r.data {
                                RData::Srv { target, .. } => Some(target),
                                _ => None,
                            })
                        });
                        if engine::same_name(&rr.name, &i.name) || target.is_some_and(|t| engine::same_name(&rr.name, &t)) {
                            touched.push((i.name.clone(), iface));
                        }
                    }
                }
                _ => {}
            }
        }
        // events were dropped before these: what was reported is compared with the cache
        // (instances whose PTR went are lost, new ones found, the others resolved again)
        if dropped {
            let ptrs = self.s.engine.lock().cached(&self.service, TYPE_PTR, now_ms());
            let has = |name: &str, iface: u32| ptrs.iter().any(|(r, i)| *i == iface && matches!(&r.data, RData::Ptr(t) if engine::same_name(t, name)));
            let mut k = 0;
            while k < st.insts.len() {
                if has(&st.insts[k].name, st.insts[k].iface) {
                    touched.push((st.insts[k].name.clone(), st.insts[k].iface));
                    k += 1;
                } else {
                    let gone = st.insts.remove(k);
                    gone_any = true;
                    if gone.last.is_some() {
                        st.out.push(Browse::Lost { name: gone.name, iface: gone.iface });
                    }
                }
            }
            for (r, iface) in ptrs {
                let RData::Ptr(inst) = r.data else { continue };
                if !st.insts.iter().any(|i| i.iface == iface && engine::same_name(&i.name, &inst)) {
                    st.insts.push(Instance { name: inst.clone(), iface, last: None });
                    self.ask_for(&mut st.asked, &inst, &[TYPE_SRV, TYPE_TXT]);
                    touched.push((inst, iface));
                }
            }
        }
        touched.sort();
        touched.dedup();
        let any_touched = !touched.is_empty();
        // an instance is reported only while its PTR is in the cache: an Added whose Removed came
        // before it, or was dropped, finds none
        let ptrs = self.s.engine.lock().cached(&self.service, TYPE_PTR, now_ms());
        let listed = |name: &str, iface: u32| ptrs.iter().any(|(r, i)| *i == iface && matches!(&r.data, RData::Ptr(t) if engine::same_name(t, name)));
        for (name, iface) in touched {
            let Some(k) = st.insts.iter().position(|i| i.iface == iface && engine::same_name(&i.name, &name)) else { continue };
            if !listed(&name, iface) {
                let gone = st.insts.remove(k);
                gone_any = true;
                if gone.last.is_some() {
                    st.out.push(Browse::Lost { name: gone.name, iface });
                }
                continue;
            }
            let found = self.resolve(&mut st.asked, &st.insts[k].name, iface);
            let i = &mut st.insts[k];
            match found {
                Some(f) if i.last.as_ref() != Some(&f) => {
                    i.last = Some(f.clone());
                    st.out.push(Browse::Found(f));
                }
                Some(_) => {}
                // no SRV, TXT or address left on this link: lost until they come back
                None => {
                    if i.last.take().is_some() {
                        st.out.push(Browse::Lost { name: i.name.clone(), iface });
                    }
                }
            }
        }
        if gone_any || any_touched {
            self.prune(st);
        }
    }

    /// the asks no instance needs any more ended: an instance's SRV and TXT once it is gone from
    /// every link, a host's addresses once no instance's SRV names it (gone, or its target changed)
    fn prune(&self, st: &mut State) {
        let now = now_ms();
        let mut e = self.s.engine.lock();
        let mut needed: Vec<String> = Vec::new();
        for i in &st.insts {
            needed.push(i.name.clone());
            for (r, x) in e.cached(&i.name, TYPE_SRV, now) {
                if let (true, RData::Srv { target, .. }) = (x == i.iface, r.data) {
                    needed.push(target);
                }
            }
        }
        st.asked.retain(|a| {
            let keep = needed.iter().any(|n| engine::same_name(n, &a.name));
            if !keep {
                for id in &a.ids {
                    e.unask(*id);
                }
            }
            keep
        });
    }

    /// drop the events that wait, as an overflow of the queue would (tests)
    #[doc(hidden)]
    pub fn drop_events(&self) {
        let mut q = self.s.events.lock();
        q.clear();
        self.s.overflow.store(true, Ordering::Release);
    }

    /// the names asked for now (the instances' and their hosts')
    #[doc(hidden)]
    pub fn asked(&self) -> Vec<String> {
        self.state.lock().asked.iter().map(|a| a.name.clone()).collect()
    }

    /// an instance on a link from the cache: its SRV, TXT (none: empty) and the target's addresses,
    /// all of that link (the target's addresses asked for)
    fn resolve(&self, asked: &mut Vec<Asked>, name: &str, iface: u32) -> Option<Found> {
        let now = now_ms();
        let srv = |e: &Engine| {
            e.cached(name, TYPE_SRV, now).into_iter().filter(|(_, i)| *i == iface).find_map(|(r, _)| match r.data {
                RData::Srv { target, port, .. } => Some((target, port)),
                _ => None,
            })
        };
        let (mut target, _) = srv(&self.s.engine.lock())?;
        // the target's addresses asked for (the lock let go meanwhile): the SRV read again with
        // them, so port and addresses come from what the cache holds together
        let mut tries = 0;
        let (e, port, now) = loop {
            self.ask_for(asked, &target, &[TYPE_A, TYPE_AAAA]);
            let e = self.s.engine.lock();
            // the time read again with the lock: a record that ran out meanwhile does not count
            let now = now_ms();
            let srv = |e: &Engine| {
                e.cached(name, TYPE_SRV, now).into_iter().filter(|(_, i)| *i == iface).find_map(|(r, _)| match r.data {
                    RData::Srv { target, port, .. } => Some((target, port)),
                    _ => None,
                })
            };
            let (t, port) = srv(&e)?;
            if engine::same_name(&t, &target) {
                break (e, port, now);
            }
            tries += 1;
            if tries >= 3 {
                return None;
            }
            target = t;
        };
        // no TXT (yet): an empty list (RFC 6763 6 wants one, a responder may still be without);
        // when it comes, the instance is Found again with it
        let txt = e
            .cached(name, TYPE_TXT, now)
            .into_iter()
            .filter(|(_, i)| *i == iface)
            .find_map(|(r, _)| match r.data {
                RData::Txt(s) => Some(txt_entries(&s)),
                _ => None,
            })
            .unwrap_or_default();
        let mut addrs: Vec<SocketAddr> = Vec::new();
        for (r, i) in e.cached(&target, TYPE_A, now).into_iter().chain(e.cached(&target, TYPE_AAAA, now)) {
            if i != iface {
                continue;
            }
            if let Some(a) = addr_of(&r, i, port).filter(|a| !addrs.contains(a)) {
                addrs.push(a);
            }
        }
        drop(e);
        if addrs.is_empty() {
            return None;
        }
        addrs.sort_by_key(|a| matches!(a.ip, IpAddr::V6(_)));
        Some(Found { name: String::from(name), instance: first_label(name), service: self.service.clone(), host: target, port, txt, addrs, iface })
    }
}

fn addr_of(r: &Rr, iface: u32, port: u16) -> Option<SocketAddr> {
    match &r.data {
        RData::A(a) if r.rtype == TYPE_A => Some(SocketAddr::new(IpAddr::V4(a.0), port)),
        RData::Aaaa(a) if r.rtype == TYPE_AAAA => {
            let link = a.0[0] == 0xfe && a.0[1] & 0xc0 == 0x80;
            Some(SocketAddr::with_scope(IpAddr::V6(a.0), port, if link { iface } else { 0 }))
        }
        _ => None,
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.s.engine.lock().unask(self.ask);
        self.s.shut(&mut self.threads);
    }
}
