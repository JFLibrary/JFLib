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
use super::{first_label, link_interfaces, link_of, txt_entries, Found};

/// how often the interfaces are read again (ms)
const IFACE_MS: u64 = 10_000;
/// events kept for the owner at most
const MAX_EVENTS: usize = 4096;

struct Shared {
    engine: Mutex<Engine>,
    v4: Option<UdpSocket>,
    v6: Option<UdpSocket>,
    /// multicast sends set the outgoing interface first: one at a time
    send: Mutex<()>,
    stop: AtomicBool,
    events: Mutex<Vec<Event>>,
    /// the interfaces the sockets joined the groups on (index, family IPv6)
    joined: Mutex<Vec<(u32, bool)>>,
}

fn now_ms() -> u64 {
    plat::time_us() / 1000
}

impl Shared {
    fn start(host: Option<&str>) -> NetResult<(Arc<Shared>, Vec<plat::Thread>)> {
        let ifaces = link_interfaces();
        let v4 = UdpSocket::bind_shared(&SocketAddr::new(IpAddr::UNSPECIFIED_V4, MDNS_PORT));
        let v6 = UdpSocket::bind_shared(&SocketAddr::new(IpAddr::V6([0; 16]), MDNS_PORT));
        if let (Err(e), Err(_)) = (&v4, &v6) {
            return Err(e.clone());
        }
        for s in [&v4, &v6].into_iter().flatten() {
            let _ = s.set_multicast_hops(255);
            let _ = s.set_multicast_loop(true);
        }
        let s = Arc::new(Shared {
            engine: Mutex::new(Engine::new(host, Vec::new(), plat::random_u64())),
            v4: v4.ok(),
            v6: v6.ok(),
            send: Mutex::new(()),
            stop: AtomicBool::new(false),
            events: Mutex::new(Vec::new()),
            joined: Mutex::new(Vec::new()),
        });
        s.update(ifaces, now_ms());
        let mut threads = Vec::new();
        for v6 in [false, true] {
            if (if v6 { &s.v6 } else { &s.v4 }).is_none() {
                continue;
            }
            let sh = s.clone();
            let t = plat::thread_spawn(128 * 1024, Box::new(move || sh.serve(v6))).ok_or(NetError::new(NetErrorKind::Other, 0))?;
            threads.push(t);
        }
        Ok((s, threads))
    }

    /// new interfaces: the groups joined on the new ones, the engine told
    fn update(&self, ifaces: Vec<Interface>, now: u64) {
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
        // only the links the sockets joined (a family without a socket is left out)
        let usable: Vec<Interface> = ifaces.into_iter().filter(|i| joined.iter().any(|(x, _)| *x == i.index)).collect();
        drop(joined);
        self.engine.lock().set_interfaces(usable, now);
    }

    /// one family's loop: receive (up to the engine's next timer), hand it over, send what is due
    fn serve(&self, v6: bool) {
        let Some(sock) = (if v6 { &self.v6 } else { &self.v4 }) else { return };
        let mut buf = alloc::vec![0u8; 9000];
        let mut ifaces_at = now_ms();
        while !self.stop.load(Ordering::Acquire) {
            let now = now_ms();
            let wake = self.engine.lock().next_wake(now);
            let wait = wake.saturating_sub(now).clamp(1, 200) as u32;
            if let Ok((n, from)) = sock.recv_from(&mut buf, wait) {
                let ifaces = self.engine.lock().interfaces().to_vec();
                if let Some(iface) = link_of(&ifaces, &from) {
                    self.engine.lock().handle(&buf[..n], from, iface, now_ms());
                }
            }
            if !v6 && now_ms().saturating_sub(ifaces_at) >= IFACE_MS {
                ifaces_at = now_ms();
                self.update(link_interfaces(), ifaces_at);
            }
            self.flush();
        }
    }

    /// what the engine has due: sent; its events kept for the owner
    fn flush(&self) {
        let (outs, events) = {
            let mut e = self.engine.lock();
            let o = e.poll(now_ms());
            (o, e.events())
        };
        self.send_all(&outs);
        if !events.is_empty() {
            let mut q = self.events.lock();
            q.extend(events);
            let over = q.len().saturating_sub(MAX_EVENTS);
            q.drain(..over);
        }
    }

    fn send_all(&self, outs: &[Out]) {
        let ifaces = self.engine.lock().interfaces().to_vec();
        let _g = self.send.lock();
        for o in outs {
            match &o.to {
                To::Group { iface, v6 } => {
                    let (Some(sock), Some(i)) = (if *v6 { &self.v6 } else { &self.v4 }, ifaces.iter().find(|i| i.index == *iface)) else { continue };
                    if sock.set_multicast_interface(i).is_ok() {
                        let _ = sock.send_to(&o.data, &SocketAddr::new(if *v6 { MDNS_V6 } else { MDNS_V4 }, MDNS_PORT));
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
    }

    fn take_events(&self) -> Vec<Event> {
        core::mem::take(&mut *self.events.lock())
    }

    fn shut(&self, threads: &mut Vec<plat::Thread>) {
        let outs = self.engine.lock().goodbye_all(now_ms());
        self.send_all(&outs);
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

    /// announce a service (probed first; its name may change, Registration::name)
    pub fn register(&self, svc: &Service) -> NetResult<Registration> {
        if svc.instance.is_empty() || svc.instance.len() > 63 || !svc.service.starts_with('_') {
            return Err(NetError::new(NetErrorKind::Other, 0));
        }
        if svc.txt.iter().any(|t| t.len() > 255) {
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

    /// whether it passed its probes and was announced
    pub fn ready(&self) -> bool {
        self.s.engine.lock().ready(self.id)
    }

    /// wait until it is announced (about 1.5 s; longer after a conflict) -> its name;
    /// TimedOut when that took longer than ms
    pub fn wait(&self, ms: u32) -> NetResult<String> {
        let end = now_ms() + ms as u64;
        loop {
            if self.ready() {
                return Ok(self.name());
            }
            if now_ms() >= end {
                return Err(NetError::new(NetErrorKind::TimedOut, 0));
            }
            plat::sleep_ms(20);
        }
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let mut e = self.s.engine.lock();
        e.unregister(self.id, now_ms());
        let outs = e.poll(now_ms());
        drop(e);
        self.s.send_all(&outs);
    }
}

/// what a Browser saw
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Browse {
    /// an instance, resolved (again when its SRV, TXT or addresses changed)
    Found(Found),
    /// an instance said goodbye or its records ran out (its full name)
    Lost(String),
}

struct Instance {
    name: String,
    asks: Vec<u64>,
    /// the target the address asks are for
    target: String,
    last: Option<Found>,
}

/// watches a service type on the link (see mod.rs)
pub struct Browser {
    s: Arc<Shared>,
    threads: Vec<plat::Thread>,
    service: String,
    ask: u64,
    state: Mutex<(Vec<Instance>, Vec<Browse>)>,
}

impl Browser {
    /// "_http._tcp" (or "_printer._sub._ipp._tcp": a subtype)
    pub fn new(service: &str) -> NetResult<Browser> {
        let service = engine::local(service);
        let (s, threads) = Shared::start(None)?;
        let ask = s.engine.lock().ask(&service, TYPE_PTR, now_ms());
        Ok(Browser { s, threads, service, ask, state: Mutex::new((Vec::new(), Vec::new())) })
    }

    /// the next thing seen within ms (0: what is there now) -> None when nothing came
    pub fn next(&self, ms: u32) -> Option<Browse> {
        let end = now_ms() + ms as u64;
        loop {
            self.s.flush();
            self.digest();
            if let Some(b) = {
                let mut st = self.state.lock();
                (!st.1.is_empty()).then(|| st.1.remove(0))
            } {
                return Some(b);
            }
            if now_ms() >= end {
                return None;
            }
            plat::sleep_ms(20);
        }
    }

    /// the engine's events -> instances asked for, resolved, lost
    fn digest(&self) {
        let events = self.s.take_events();
        let mut st = self.state.lock();
        let (insts, outq) = &mut *st;
        let mut touched: Vec<String> = Vec::new();
        for ev in events {
            match ev {
                Event::Added { rr, .. } if rr.rtype == TYPE_PTR && engine::same_name(&rr.name, &self.service) => {
                    let RData::Ptr(inst) = rr.data else { continue };
                    if !insts.iter().any(|i| engine::same_name(&i.name, &inst)) {
                        let mut e = self.s.engine.lock();
                        let now = now_ms();
                        let asks = alloc::vec![e.ask(&inst, TYPE_SRV, now), e.ask(&inst, TYPE_TXT, now)];
                        drop(e);
                        insts.push(Instance { name: inst.clone(), asks, target: String::new(), last: None });
                    }
                    touched.push(inst);
                }
                Event::Removed { rr, .. } if rr.rtype == TYPE_PTR && engine::same_name(&rr.name, &self.service) => {
                    let RData::Ptr(inst) = rr.data else { continue };
                    // gone only when no interface has it any more
                    let still = self.s.engine.lock().cached(&self.service, TYPE_PTR, now_ms()).iter().any(|(r, _)| r.data == RData::Ptr(inst.clone()));
                    if still {
                        continue;
                    }
                    if let Some(i) = insts.iter().position(|i| engine::same_name(&i.name, &inst)) {
                        let gone = insts.remove(i);
                        let mut e = self.s.engine.lock();
                        for a in gone.asks {
                            e.unask(a);
                        }
                        if gone.last.is_some() {
                            outq.push(Browse::Lost(gone.name));
                        }
                    }
                }
                Event::Added { rr, .. } | Event::Removed { rr, .. } => {
                    for i in insts.iter() {
                        let about = engine::same_name(&rr.name, &i.name) || (!i.target.is_empty() && engine::same_name(&rr.name, &i.target));
                        if about {
                            touched.push(i.name.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        touched.dedup();
        for name in touched {
            let Some(i) = insts.iter_mut().find(|i| engine::same_name(&i.name, &name)) else { continue };
            let now = now_ms();
            let mut e = self.s.engine.lock();
            let srv = e.cached(&i.name, TYPE_SRV, now).into_iter().find_map(|(r, _)| match r.data {
                RData::Srv { target, port, .. } => Some((target, port)),
                _ => None,
            });
            let Some((target, port)) = srv else { continue };
            if !engine::same_name(&target, &i.target) {
                i.target = target.clone();
                let a = e.ask(&target, TYPE_A, now);
                let b = e.ask(&target, TYPE_AAAA, now);
                i.asks.push(a);
                i.asks.push(b);
            }
            let txt = e.cached(&i.name, TYPE_TXT, now).into_iter().find_map(|(r, _)| match r.data {
                RData::Txt(s) => Some(txt_entries(&s)),
                _ => None,
            });
            let mut addrs: Vec<SocketAddr> = Vec::new();
            for (r, iface) in e.cached(&target, TYPE_A, now).into_iter().chain(e.cached(&target, TYPE_AAAA, now)) {
                let a = addr_of(&r, iface, port);
                if let Some(a) = a.filter(|a| !addrs.contains(a)) {
                    addrs.push(a);
                }
            }
            drop(e);
            addrs.sort_by_key(|a| matches!(a.ip, IpAddr::V6(_)));
            let (Some(txt), false) = (txt, addrs.is_empty()) else { continue };
            let found = Found { name: i.name.clone(), instance: first_label(&i.name), service: self.service.clone(), host: target, port, txt, addrs };
            if i.last.as_ref() != Some(&found) {
                i.last = Some(found.clone());
                outq.push(Browse::Found(found));
            }
        }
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
