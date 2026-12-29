// net -- TCP, UDP and Unix domain sockets (IPv4 and IPv6) with timeouts
//
//   IpAddr / SocketAddr: parse ("10.0.0.5:9443", "[::1]:80", "[fe80::1%eth0]:53"), Display,
//             loopback / unspecified; SocketAddr::scope: the IPv6 zone (sin6_scope_id, the
//             interface index of a link-local address; 0 none)
//   ip_scope_parse("fe80::1%eth0") -> (address, interface index): a zone by name (Linux:
//             /sys/class/net/NAME/ifindex, else ioctl SIOCGIFINDEX; Windows: if_nametoindex) or
//             by number ("%2")
//   local_addrs() -> this computer's addresses (port 0, link-local ones with their scope):
//             Windows GetAdaptersAddresses; Linux and Android SIOCGIFCONF (IPv4),
//             /proc/net/if_inet6 (IPv6; an Android app may not read it: then IPv4 only)
//   dns_servers() -> (Windows) the DNS servers of the adapters that are up, with their scope
//             (the well-known site-local fec0:0:0:ffff::1..3 Windows lists without IPv6 DNS
//             are left out); Linux: empty (netio::dns reads /etc/resolv.conf); Android: empty
//             (netd keeps them, names go through getaddrinfo)
//   TcpListener::bind(&addr) / accept() / accept_timeout(ms) / local_addr()
//   TcpStream::connect(&addr, timeout_ms) / read / write / write_all / read_exact,
//             set_read_timeout / set_write_timeout (ms, None = block), set_write_deadline (the end
//             of all writes), set_nodelay,
//             shutdown_write, peer_addr / local_addr, wait_readable(ms), write_now(buf)
//             (what the send buffer takes at once, perhaps nothing)
//   UdpSocket::bind / send_to / recv_from(buf, timeout_ms); answers_to(addr), answer_peers()
//             (the answers a socket net.listen allows may send without net.connect, AnswerSet);
//             bind_shared(addr) (SO_REUSEADDR, on Apple SO_REUSEPORT too: a multicast group's
//             well-known port that other programs hold as well), join_multicast /
//             leave_multicast(group, &Interface), set_multicast_interface(&Interface),
//             set_multicast_hops(n), set_multicast_loop(on); set_recv_interface(on) and
//             recv_from_on(buf, timeout_ms) -> (n, from, Some(the index of the interface it came
//             in by)): IP_PKTINFO / IPV6_RECVPKTINFO with recvmsg (Linux, Android, Apple),
//             WSARecvMsg (Windows)
//   interfaces() -> [Interface { index, name, up, loopback, multicast, addrs: [(ip, prefix)] }]
//             Windows GetAdaptersAddresses (FriendlyName, OnLinkPrefixLength); Linux and
//             Android SIOCGIFCONF / SIOCGIFNETMASK / SIOCGIFFLAGS, IPv6 from /proc/net/if_inet6
//             (Linux) and Bionic's getifaddrs (Android); Apple getifaddrs.
//             Interface::on_link(ip, scope), ipv4(); in_prefix(ip, net, len)
//   MDNS_PORT, MDNS_V4, MDNS_V6, is_mdns_group(addr): mDNS's port and groups
//   UnixListener::bind(path) / accept() / accept_timeout(ms); connect_unix(path, timeout_ms)
//             (bind removes only a socket file nobody listens on; the drop only its own)
//             -> UnixStream (the stream calls of TcpStream; addresses and nodelay do not apply)
//             Linux, and Windows 10 1803 and later (AF_UNIX); not on Android yet (plat::fs, AN3)
//   resolve(host, port): numeric addresses, "localhost" and names under .localhost (the loopback
//             addresses, RFC 6761; with a final dot as well); Windows, macOS, iOS and Android
//             also the system resolver (GetAddrInfoW, getaddrinfo; on Android Bionic's, which asks
//             netd: private DNS, VPNs, the network of the app).  Linux: other names NotFound, since
//             there is no libc here: netio::dns resolves them (/etc/hosts, the name servers).
//   NetError: the kinds callers act on, with the OS code
//
// (G7d) Everywhere: the addresses, NetError and host_port.  The sockets, names and interfaces are
// Windows', Linux's, Apple's and Android's; the browser has WebSocket instead (web_net.rs: the
// page's WebSocket through the JS host, net.connect checked on the URL's host and port).
//
// Android (docs/ANDROID.md AN2) takes the Linux sockets with rt::kernel's numbers, names through
// Bionic's getaddrinfo (there is no /etc/resolv.conf), interfaces without netlink of our own (the IPv6
// addresses through Bionic's getifaddrs) and without MAC addresses.  An app whose manifest lacks
// android.permission.INTERNET gets no IPv4 or IPv6 socket: socket() answers EACCES where the kernel
// checks the group inet, EPERM where netd's eBPF program checks (Android 15 on the emulator).
// Either becomes NetErrorKind::Denied with that code and a word on the manifest
// (NetError::no_internet; a lookup that fails checks for it as well).
//
// The app's permissions (policy.rs, net.connect / net.listen) are checked before connect,
// bind, send_to and a name lookup; Unix sockets follow the file rules (fs.write on the path).
// mDNS is net.mdns's: a datagram to an mDNS group (or a response from port 5353 to an address
// the socket heard from) needs `query` when its QR bit is clear, `announce` when set; a shared
// socket on port 5353 needs `query` (or net.listen).
// A refusal is NetErrorKind::Denied.  A UDP socket whose address net.listen allows may answer
// without net.connect: send_to an address it received a datagram from in the last 60 s
// (AnswerSet, at most 1024 addresses per socket: forged sources cannot grow it).
//
// Timeouts are readiness waits (WSAPoll / poll) before each call, never SO_RCVTIMEO: after a
// timed-out blocking receive Windows leaves the connection in an undefined state.  Sockets are
// not inherited by child processes; sends never raise SIGPIPE.  Every method takes &self, so
// one thread may read while another writes (Arc<TcpStream>).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

// ------------------------------------------------------------------ addresses

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IpAddr {
    V4([u8; 4]),
    V6([u8; 16]),
}

impl IpAddr {
    pub const LOCALHOST_V4: IpAddr = IpAddr::V4([127, 0, 0, 1]);
    pub const UNSPECIFIED_V4: IpAddr = IpAddr::V4([0, 0, 0, 0]);
    pub const LOCALHOST_V6: IpAddr = IpAddr::V6([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);

    pub fn is_loopback(&self) -> bool {
        match self {
            IpAddr::V4(a) => a[0] == 127,
            IpAddr::V6(a) => *a == [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1] || self.mapped_v4().is_some_and(|v| v.is_loopback()),
        }
    }

    pub fn is_unspecified(&self) -> bool {
        match self {
            IpAddr::V4(a) => *a == [0; 4],
            IpAddr::V6(a) => *a == [0; 16],
        }
    }

    /// the IPv4 address inside an IPv4-mapped IPv6 address (::ffff:a.b.c.d)
    pub fn mapped_v4(&self) -> Option<IpAddr> {
        match self {
            IpAddr::V6(a) if a[..10] == [0; 10] && a[10] == 0xff && a[11] == 0xff => Some(IpAddr::V4([a[12], a[13], a[14], a[15]])),
            _ => None,
        }
    }

    /// "192.168.1.2" or "fe80::1" (RFC 5952 shortening)
    pub fn parse(s: &str) -> Option<IpAddr> {
        if s.contains(':') {
            parse_v6(s).map(IpAddr::V6)
        } else {
            parse_v4(s).map(IpAddr::V4)
        }
    }
}

fn parse_v4(s: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut n = 0;
    for part in s.split('.') {
        if n == 4 || part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        out[n] = part.parse::<u16>().ok().filter(|v| *v < 256)? as u8;
        n += 1;
    }
    (n == 4).then_some(out)
}

fn parse_v6(s: &str) -> Option<[u8; 16]> {
    let s = s.split('%').next()?; // a zone suffix is not kept
    let (head, tail) = match s.find("::") {
        Some(i) => (&s[..i], Some(&s[i + 2..])),
        None => (s, None),
    };
    let mut words: Vec<u16> = Vec::new();
    let mut tail_words: Vec<u16> = Vec::new();
    let parse_part = |p: &str, out: &mut Vec<u16>, last: bool| -> Option<()> {
        if p.is_empty() {
            return Some(());
        }
        let parts: Vec<&str> = p.split(':').collect();
        for (i, w) in parts.iter().enumerate() {
            if last && i == parts.len() - 1 && w.contains('.') {
                let v4 = parse_v4(w)?;
                out.push(u16::from_be_bytes([v4[0], v4[1]]));
                out.push(u16::from_be_bytes([v4[2], v4[3]]));
            } else {
                if w.is_empty() || w.len() > 4 || !w.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                out.push(u16::from_str_radix(w, 16).ok()?);
            }
        }
        Some(())
    };
    parse_part(head, &mut words, tail.is_none())?;
    if let Some(t) = tail {
        parse_part(t, &mut tail_words, true)?;
        if words.len() + tail_words.len() > 7 {
            return None;
        }
        words.resize(8 - tail_words.len(), 0);
        words.extend(tail_words);
    }
    if words.len() != 8 {
        return None;
    }
    let mut out = [0u8; 16];
    for (i, w) in words.iter().enumerate() {
        out[i * 2..i * 2 + 2].copy_from_slice(&w.to_be_bytes());
    }
    Some(out)
}

impl fmt::Display for IpAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpAddr::V4(a) => write!(f, "{}.{}.{}.{}", a[0], a[1], a[2], a[3]),
            IpAddr::V6(a) => {
                let w: Vec<u16> = (0..8).map(|i| u16::from_be_bytes([a[i * 2], a[i * 2 + 1]])).collect();
                // the longest run of zero words (at least 2) becomes "::"
                let (mut best, mut best_len, mut i) = (8, 1, 0);
                while i < 8 {
                    if w[i] == 0 {
                        let s = i;
                        while i < 8 && w[i] == 0 {
                            i += 1;
                        }
                        if i - s > best_len {
                            best = s;
                            best_len = i - s;
                        }
                    } else {
                        i += 1;
                    }
                }
                let mut i = 0;
                while i < 8 {
                    if i == best {
                        f.write_str(if i == 0 { "::" } else { ":" })?;
                        i += best_len;
                        continue;
                    }
                    write!(f, "{:x}", w[i])?;
                    if i < 7 {
                        f.write_str(":")?;
                    }
                    i += 1;
                }
                Ok(())
            }
        }
    }
}

/// an IP address and a port
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SocketAddr {
    pub ip: IpAddr,
    pub port: u16,
    /// IPv6: the zone of a link-local (or other scoped) address, the interface index the
    /// socket address carries as sin6_scope_id (0: none)
    pub scope: u32,
}

impl SocketAddr {
    pub const fn new(ip: IpAddr, port: u16) -> SocketAddr {
        SocketAddr { ip, port, scope: 0 }
    }

    /// an IPv6 address with its zone (the interface index; ip_scope_parse)
    pub const fn with_scope(ip: IpAddr, port: u16, scope: u32) -> SocketAddr {
        SocketAddr { ip, port, scope }
    }

    /// "1.2.3.4:80", "[::1]:80", "[fe80::1%eth0]:53" (a zone by name or number)
    pub fn parse(s: &str) -> Option<SocketAddr> {
        let (host, port) = if let Some(rest) = s.strip_prefix('[') {
            let (h, p) = rest.split_once("]:")?;
            (h, p)
        } else {
            s.rsplit_once(':')?
        };
        if !s.starts_with('[') && host.contains(':') {
            return None;
        }
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let (ip, scope) = ip_scope_parse(host)?;
        Some(SocketAddr { ip, port: port.parse().ok()?, scope })
    }
}

impl fmt::Display for SocketAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.ip {
            IpAddr::V4(_) => write!(f, "{}:{}", self.ip, self.port),
            IpAddr::V6(_) if self.scope != 0 => write!(f, "[{}%{}]:{}", self.ip, self.scope, self.port),
            IpAddr::V6(_) => write!(f, "[{}]:{}", self.ip, self.port),
        }
    }
}

/// an IP address with an optional IPv6 zone ("fe80::1%eth0", "fe80::1%2") -> the address and
/// the zone's interface index (0: none).  None: not an address, or a zone that names no
/// interface of this computer (a zone on an IPv4 address too)
pub fn ip_scope_parse(s: &str) -> Option<(IpAddr, u32)> {
    let Some((a, zone)) = s.split_once('%') else { return Some((IpAddr::parse(s)?, 0)) };
    let ip = IpAddr::parse(a)?;
    if !matches!(ip, IpAddr::V6(_)) || zone.is_empty() {
        return None;
    }
    let scope = if zone.bytes().all(|b| b.is_ascii_digit()) { zone.parse::<u32>().ok()? } else { if_index(zone)? };
    Some((ip, scope))
}

/// the index of a network interface by its name (Linux: "eth0"; Windows: the NDIS name, e.g.
/// "ethernet_32769") -> None: there is none
pub fn if_index(name: &str) -> Option<u32> {
    if name.is_empty() || name.len() > 255 || name.bytes().any(|b| b == 0 || b == b'/') || name == "." || name == ".." {
        return None;
    }
    #[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
    {
        sys::if_index(name).filter(|i| *i != 0)
    }
    // (the browser: no interfaces to name; a zone by number still parses)
    #[cfg(not(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android")))]
    {
        None
    }
}

/// this computer's addresses (port 0; link-local IPv6 addresses with their scope), see the top
/// of this file
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub fn local_addrs() -> Vec<SocketAddr> {
    let mut v = sys::local_addrs();
    v.dedup();
    v
}

/// (Windows) the DNS servers of the network adapters that are up (port 53, link-local ones
/// with their scope), in the system's adapter order; Linux: empty (netio::dns reads
/// /etc/resolv.conf); Android: empty (netd keeps them)
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub fn dns_servers() -> Vec<SocketAddr> {
    let mut out: Vec<SocketAddr> = Vec::new();
    for a in sys::dns_servers() {
        // Windows' stand-ins without IPv6 DNS: fec0:0:0:ffff::1, ::2, ::3 (site-local, deprecated)
        let standin = matches!(a.ip, IpAddr::V6(b) if b[..14] == [0xfe, 0xc0, 0, 0, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0] && (1..=3).contains(&b[15]) && b[14] == 0);
        if !standin && !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

/// a network interface (interfaces()): its index (an IPv6 address's scope, what a multicast
/// datagram leaves by), its name, whether it is up (and running), a loopback, able to multicast,
/// and its addresses with their prefix lengths
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Interface {
    pub index: u32,
    pub name: String,
    pub up: bool,
    pub loopback: bool,
    pub multicast: bool,
    pub addrs: Vec<(IpAddr, u8)>,
}

impl Interface {
    /// its first IPv4 address (IPv4 multicast names an interface by one of its addresses)
    pub fn ipv4(&self) -> Option<[u8; 4]> {
        self.addrs.iter().find_map(|(a, _)| match a {
            IpAddr::V4(b) => Some(*b),
            _ => None,
        })
    }

    /// whether ip (received with this IPv6 scope, 0 none) is on this interface's link: inside
    /// the prefix of one of its addresses, or an IPv6 link-local address of its scope
    pub fn on_link(&self, ip: &IpAddr, scope: u32) -> bool {
        if let IpAddr::V6(b) = ip {
            if b[0] == 0xfe && b[1] & 0xc0 == 0x80 {
                return scope == self.index && self.index != 0;
            }
        }
        let ip = ip.mapped_v4().unwrap_or(*ip);
        self.addrs.iter().any(|(net, len)| in_prefix(&ip, net, *len))
    }

    // the entry of a name in a list being built (a new one at its end)
    #[allow(dead_code)]
    fn entry<'a>(list: &'a mut Vec<Interface>, name: &str) -> &'a mut Interface {
        let i = match list.iter().position(|x| x.name == name) {
            Some(i) => i,
            None => {
                list.push(Interface { name: String::from(name), ..Interface::default() });
                list.len() - 1
            }
        };
        &mut list[i]
    }
}

/// whether a is inside the prefix net/len (the same family; len over the address's bits: the
/// whole address)
pub fn in_prefix(a: &IpAddr, net: &IpAddr, len: u8) -> bool {
    let (x, y): (&[u8], &[u8]) = match (a, net) {
        (IpAddr::V4(x), IpAddr::V4(y)) => (x, y),
        (IpAddr::V6(x), IpAddr::V6(y)) => (x, y),
        _ => return false,
    };
    let bits = (len as usize).min(x.len() * 8);
    let (whole, rest) = (bits / 8, bits % 8);
    x[..whole] == y[..whole] && (rest == 0 || (x[whole] ^ y[whole]) >> (8 - rest) == 0)
}

/// this computer's network interfaces (see the top of this file)
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub fn interfaces() -> Vec<Interface> {
    sys::interfaces()
}

/// mDNS (RFC 6762): its port and its groups, 224.0.0.251 and ff02::fb
pub const MDNS_PORT: u16 = 5353;
pub const MDNS_V4: IpAddr = IpAddr::V4([224, 0, 0, 251]);
pub const MDNS_V6: IpAddr = IpAddr::V6([0xff, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xfb]);

/// whether a is an mDNS group on the mDNS port (224.0.0.251 as an IPv4-mapped IPv6 address
/// too: a dual-stack socket sends it to the IPv4 group)
pub fn is_mdns_group(a: &SocketAddr) -> bool {
    let ip = a.ip.mapped_v4().unwrap_or(a.ip);
    a.port == MDNS_PORT && (ip == MDNS_V4 || ip == MDNS_V6)
}

// ------------------------------------------------------------------ errors

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NetErrorKind {
    TimedOut,
    Refused,
    Reset,
    AddrInUse,
    AddrNotAvailable,
    Unreachable,
    NotFound,
    /// the peer closed the connection before all bytes arrived (read_exact)
    Eof,
    /// the app's permissions (apps/NAME/PERMISSIONS) do not allow the address or name; on
    /// Android with code 13 (EACCES) or 1 (EPERM): the app's manifest lacks
    /// android.permission.INTERNET (NetError::no_internet)
    Denied,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetError {
    pub kind: NetErrorKind,
    /// the OS error code (0 when the library detected the condition)
    pub code: i32,
}

/// what socket() answers an Android app without the INTERNET permission: EACCES where the kernel
/// checks the group inet, EPERM where netd's eBPF program does (Android 15 on the emulator)
const EACCES: i32 = 13;
const EPERM: i32 = 1;

impl NetError {
    pub const fn new(kind: NetErrorKind, code: i32) -> NetError {
        NetError { kind, code }
    }

    /// (Android) the app's manifest lacks android.permission.INTERNET: Android refuses it every
    /// IPv4 and IPv6 socket (EACCES or EPERM), and the system's resolver every name.  The manifest
    /// `cargo jflib android` writes has it when the app has no PERMISSIONS or names net.connect
    /// or net.listen there; an own AndroidManifest.xml needs it too.  Always false elsewhere
    pub fn no_internet(&self) -> bool {
        cfg!(target_os = "android") && self.kind == NetErrorKind::Denied && (self.code == EACCES || self.code == EPERM)
    }
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.no_internet() {
            return write!(f, "not allowed: the app's Android manifest lacks android.permission.INTERNET (PERMISSIONS without \
                              net.connect or net.listen, or an own AndroidManifest.xml without it) (os error {})", self.code);
        }
        let what = match self.kind {
            NetErrorKind::TimedOut => "timed out",
            NetErrorKind::Refused => "connection refused",
            NetErrorKind::Reset => "connection reset",
            NetErrorKind::AddrInUse => "address in use",
            NetErrorKind::AddrNotAvailable => "address not available",
            NetErrorKind::Unreachable => "network unreachable",
            NetErrorKind::NotFound => "host not found",
            NetErrorKind::Eof => "connection closed",
            NetErrorKind::Denied => "not allowed by the app's permissions",
            NetErrorKind::Other => "network error",
        };
        if self.code != 0 { write!(f, "{} (os error {})", what, self.code) } else { f.write_str(what) }
    }
}

pub type NetResult<T> = Result<T, NetError>;

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
fn timed_out() -> NetError {
    NetError::new(NetErrorKind::TimedOut, 0)
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
fn denied() -> NetError {
    NetError::new(NetErrorKind::Denied, 0)
}

// ------------------------------------------------------------------ OS layer

#[cfg(windows)]
mod sys {
    use super::{NetError, NetErrorKind, NetResult};
    use core::sync::atomic::{AtomicU8, Ordering};

    pub type Raw = usize;
    const INVALID: Raw = usize::MAX;
    pub const AF_INET: i32 = 2;
    pub const AF_INET6: i32 = 23;
    pub const SOL_SOCKET: i32 = 0xffff;
    pub const SO_REUSEADDR: i32 = -5; // SO_EXCLUSIVEADDRUSE: no other process may share the port
    pub const SO_ERROR: i32 = 0x1007;
    pub const SO_KEEPALIVE: i32 = 8;
    pub const IPPROTO_IPV6: i32 = 41;
    pub const IPV6_V6ONLY: i32 = 27;
    pub const POLLIN: i16 = 0x100; // POLLRDNORM
    pub const POLLOUT: i16 = 0x10; // POLLWRNORM
    pub const SHUT_WR: i32 = 1;

    #[repr(C)]
    pub struct PollFd {
        pub fd: Raw,
        pub events: i16,
        pub revents: i16,
    }

    #[repr(C)]
    struct WsaData {
        b: [u8; 408],
    }

    #[repr(C)]
    struct AddrInfoW {
        flags: i32,
        family: i32,
        socktype: i32,
        protocol: i32,
        addrlen: usize,
        canonname: *mut u16,
        addr: *const u8,
        next: *mut AddrInfoW,
    }

    #[link(name = "ws2_32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn WSAStartup(ver: u16, data: *mut WsaData) -> i32;
        fn WSAGetLastError() -> i32;
        fn WSASocketW(af: i32, ty: i32, proto: i32, info: usize, g: u32, flags: u32) -> Raw;
        fn closesocket(s: Raw) -> i32;
        fn bind(s: Raw, addr: *const u8, len: i32) -> i32;
        fn listen(s: Raw, backlog: i32) -> i32;
        fn accept(s: Raw, addr: *mut u8, len: *mut i32) -> Raw;
        fn connect(s: Raw, addr: *const u8, len: i32) -> i32;
        fn recv(s: Raw, buf: *mut u8, len: i32, flags: i32) -> i32;
        fn send(s: Raw, buf: *const u8, len: i32, flags: i32) -> i32;
        fn recvfrom(s: Raw, buf: *mut u8, len: i32, flags: i32, from: *mut u8, fromlen: *mut i32) -> i32;
        fn sendto(s: Raw, buf: *const u8, len: i32, flags: i32, to: *const u8, tolen: i32) -> i32;
        fn setsockopt(s: Raw, level: i32, name: i32, val: *const u8, len: i32) -> i32;
        fn getsockopt(s: Raw, level: i32, name: i32, val: *mut u8, len: *mut i32) -> i32;
        fn getsockname(s: Raw, addr: *mut u8, len: *mut i32) -> i32;
        fn getpeername(s: Raw, addr: *mut u8, len: *mut i32) -> i32;
        fn shutdown(s: Raw, how: i32) -> i32;
        fn ioctlsocket(s: Raw, cmd: i32, arg: *mut u32) -> i32;
        fn WSAIoctl(s: Raw, code: u32, inb: *const u8, inlen: u32, outb: *mut u8, outlen: u32, ret: *mut u32, ov: usize, done: usize) -> i32;
        fn WSAPoll(fds: *mut PollFd, n: u32, timeout: i32) -> i32;
        fn GetAddrInfoW(node: *const u16, service: *const u16, hints: *const AddrInfoW, res: *mut *mut AddrInfoW) -> i32;
        fn FreeAddrInfoW(ai: *mut AddrInfoW);
    }

    // (ERROR_NOT_SUPPORTED without the DLL)
    crate::win_dll::system_dll! { "iphlpapi.dll" {
        fn GetAdaptersAddresses(family: u32, flags: u32, reserved: usize, buf: *mut u8, size: *mut u32) -> u32 = 50;
        fn if_nametoindex(name: *const u8) -> u32 = 0;
    } }

    static STARTED: AtomicU8 = AtomicU8::new(0);

    /// if_nametoindex (iphlpapi: the NDIS interface name)
    pub fn if_index(name: &str) -> Option<u32> {
        let z: alloc::vec::Vec<u8> = name.bytes().chain(core::iter::once(0)).collect();
        // SAFETY: a NUL-terminated name.
        let i = unsafe { if_nametoindex(z.as_ptr()) };
        (i != 0).then_some(i)
    }

    // the adapters of GetAdaptersAddresses (flags: GAA_FLAG_*) -> f(record) for each one that
    // is up, the record's bytes valid during the call
    fn adapters(flags: u32, f: &mut dyn FnMut(*const u8)) {
        let mut size = 16u32 << 10;
        for _ in 0..4 {
            let mut buf = alloc::vec![0u64; (size as usize).div_ceil(8)];
            // SAFETY: a buffer of `size` bytes (8-aligned); size is updated on overflow.
            let r = unsafe { GetAdaptersAddresses(0, flags, 0, buf.as_mut_ptr() as *mut u8, &mut size) };
            if r == 111 {
                continue; // ERROR_BUFFER_OVERFLOW: size holds what it needs
            }
            if r != 0 {
                return;
            }
            const P: usize = core::mem::size_of::<usize>();
            let mut a = buf.as_ptr() as *const u8;
            while !a.is_null() {
                // SAFETY: IP_ADAPTER_ADDRESSES records inside buf, linked by Next (after the
                // 8-byte Length / IfIndex head); OperStatus after the fixed fields.
                let (up, next) = unsafe { ((a.add(32 + 9 * P) as *const u32).read_unaligned() == 1, (a.add(8) as *const *const u8).read_unaligned()) };
                if up {
                    f(a);
                }
                a = next;
            }
            return;
        }
    }

    // the socket addresses of one list of IP_ADAPTER_*_ADDRESS records (head 8 bytes, Next,
    // SOCKET_ADDRESS { lpSockaddr, iSockaddrLength })
    fn sockaddrs(mut e: *const u8, out: &mut alloc::vec::Vec<super::SocketAddr>, port: u16) {
        const P: usize = core::mem::size_of::<usize>();
        for _ in 0..64 {
            if e.is_null() {
                return;
            }
            // SAFETY: a record of the list GetAdaptersAddresses filled (see adapters).
            let (sa, len, next) = unsafe {
                ((e.add(8 + P) as *const *const u8).read_unaligned(), (e.add(8 + 2 * P) as *const i32).read_unaligned(), (e.add(8) as *const *const u8).read_unaligned())
            };
            if !sa.is_null() && (8..=128).contains(&len) {
                // SAFETY: lpSockaddr points to iSockaddrLength bytes.
                let raw = unsafe { core::slice::from_raw_parts(sa, len as usize) };
                if let Some(mut a) = super::decode_sockaddr(raw) {
                    a.port = port;
                    out.push(a);
                }
            }
            e = next;
        }
    }

    /// the unicast addresses of the adapters that are up
    pub fn local_addrs() -> alloc::vec::Vec<super::SocketAddr> {
        const P: usize = core::mem::size_of::<usize>();
        let mut out = alloc::vec::Vec::new();
        // GAA_FLAG_SKIP_ANYCAST | SKIP_MULTICAST | SKIP_DNS_SERVER | SKIP_FRIENDLY_NAME
        adapters(0x2 | 0x4 | 0x8 | 0x20, &mut |a| {
            // SAFETY: FirstUnicastAddress of the record.
            let first = unsafe { (a.add(8 + 2 * P) as *const *const u8).read_unaligned() };
            sockaddrs(first, &mut out, 0);
        });
        out
    }

    /// the DNS servers of the adapters that are up
    pub fn dns_servers() -> alloc::vec::Vec<super::SocketAddr> {
        const P: usize = core::mem::size_of::<usize>();
        let mut out = alloc::vec::Vec::new();
        // GAA_FLAG_SKIP_UNICAST | SKIP_ANYCAST | SKIP_MULTICAST | SKIP_FRIENDLY_NAME
        adapters(0x1 | 0x2 | 0x4 | 0x20, &mut |a| {
            // SAFETY: FirstDnsServerAddress of the record.
            let first = unsafe { (a.add(8 + 5 * P) as *const *const u8).read_unaligned() };
            sockaddrs(first, &mut out, 53);
        });
        out
    }

    pub const IPPROTO_IP: i32 = 0;
    pub const IP_MULTICAST_IF: i32 = 9;
    pub const IP_MULTICAST_TTL: i32 = 10;
    pub const IP_MULTICAST_LOOP: i32 = 11;
    pub const IP_ADD_MEMBERSHIP: i32 = 12;
    pub const IP_DROP_MEMBERSHIP: i32 = 13;
    pub const IPV6_MULTICAST_IF: i32 = 9;
    pub const IPV6_MULTICAST_HOPS: i32 = 10;
    pub const IPV6_MULTICAST_LOOP: i32 = 11;
    pub const IPV6_JOIN_GROUP: i32 = 12;
    pub const IPV6_LEAVE_GROUP: i32 = 13;
    /// what lets sockets share a port: the real SO_REUSEADDR (SO_REUSEADDR above is
    /// SO_EXCLUSIVEADDRUSE, for sockets that must not be shared)
    pub const SHARE: &[i32] = &[4];
    /// what makes a datagram carry the interface it came in by (recv_msg): IP_PKTINFO,
    /// IPV6_PKTINFO
    pub const IP_PKTINFO: i32 = 19;
    pub const IPV6_RECVPKTINFO: i32 = 19;
    /// the control messages with that interface: IPv4 (type, where IN_PKTINFO has ipi_ifindex:
    /// after the address), IPv6 the types of IN6_PKTINFO (ipi6_ifindex after the address)
    pub const PKTINFO_V4: (i32, usize) = (19, 4);
    pub const PKTINFO_V6: &[i32] = &[19];
    /// WSACMSGHDR: cmsg_len a SIZE_T, the messages aligned to it (WSA_CMSGHDR_ALIGN,
    /// WSA_CMSGDATA_ALIGN)
    pub const CMSG_LEN: usize = core::mem::size_of::<usize>();
    pub const CMSG_ALIGN: usize = core::mem::size_of::<usize>();

    /// WSARecvMsg, an extension function: its address from WSAIoctl (null: not fetched yet)
    static RECVMSG: core::sync::atomic::AtomicPtr<core::ffi::c_void> = core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());
    type RecvMsgFn = unsafe extern "system" fn(s: Raw, msg: *mut WsaMsg, got: *mut u32, ov: usize, done: usize) -> i32;

    #[repr(C)]
    struct WsaBuf {
        len: u32,
        buf: *mut u8,
    }
    #[repr(C)]
    struct WsaMsg {
        name: *mut u8,
        namelen: i32,
        bufs: *mut WsaBuf,
        count: u32,
        control: WsaBuf,
        flags: u32,
    }

    /// WSARecvMsg's address: SIO_GET_EXTENSION_FUNCTION_POINTER with WSAID_WSARECVMSG (the
    /// same for every socket of the TCP/IP provider: fetched once)
    fn recvmsg_fn(s: Raw) -> NetResult<RecvMsgFn> {
        let mut f = RECVMSG.load(Ordering::Acquire);
        if f.is_null() {
            // {f689d7c8-6f1f-436b-8a53-e54fe351c322} as a GUID's bytes in memory
            const WSAID_WSARECVMSG: [u8; 16] = [0xc8, 0xd7, 0x89, 0xf6, 0x1f, 0x6f, 0x6b, 0x43, 0x8a, 0x53, 0xe5, 0x4f, 0xe3, 0x51, 0xc3, 0x22];
            let mut got = 0u32;
            // SAFETY: the GUID in, room for a function pointer out, no overlapped I/O.
            st(unsafe { WSAIoctl(s, 0xc800_0006, WSAID_WSARECVMSG.as_ptr(), 16, (&mut f as *mut *mut core::ffi::c_void).cast(), core::mem::size_of::<usize>() as u32, &mut got, 0, 0) })?;
            if f.is_null() {
                return Err(NetError::new(NetErrorKind::Other, 0));
            }
            RECVMSG.store(f, Ordering::Release);
        }
        // SAFETY: f is the address WSAIoctl gave for WSARecvMsg, of this signature.
        Ok(unsafe { core::mem::transmute::<*mut core::ffi::c_void, RecvMsgFn>(f) })
    }

    pub fn set_opt_bytes(s: Raw, level: i32, name: i32, v: &[u8]) -> NetResult<()> {
        // SAFETY: an option value of its length.
        st(unsafe { setsockopt(s, level, name, v.as_ptr(), v.len() as i32) })
    }

    /// the adapters that are up: IfIndex (Ipv6IfIndex when it has none, IPv4 being off),
    /// FriendlyName, IfType 24 (software loopback), Flags 0x10 (IP_ADAPTER_NO_MULTICAST), the
    /// unicast addresses with OnLinkPrefixLength.  The stack of Vista and later gives an interface
    /// one index for both families (its NET_IFINDEX; Get-NetIPInterface lists IPv4 and IPv6 under
    /// one ifIndex), so where both are set they are the same, and the index IPV6_PKTINFO,
    /// sin6_scope_id and IPV6_JOIN_GROUP use is this one
    pub fn interfaces() -> alloc::vec::Vec<super::Interface> {
        const P: usize = core::mem::size_of::<usize>();
        let mut out = alloc::vec::Vec::new();
        // GAA_FLAG_SKIP_ANYCAST | SKIP_MULTICAST | SKIP_DNS_SERVER (the friendly name kept)
        adapters(0x2 | 0x4 | 0x8, &mut |a| {
            // SAFETY: the fixed fields of an IP_ADAPTER_ADDRESSES record (see adapters).
            let (idx, idx6, flags, iftype, fname, mut e) = unsafe {
                (
                    (a.add(4) as *const u32).read_unaligned(),
                    (a.add(36 + 9 * P) as *const u32).read_unaligned(),
                    (a.add(20 + 9 * P) as *const u32).read_unaligned(),
                    (a.add(28 + 9 * P) as *const u32).read_unaligned(),
                    (a.add(8 + 8 * P) as *const *const u16).read_unaligned(),
                    (a.add(8 + 2 * P) as *const *const u8).read_unaligned(),
                )
            };
            let mut name = alloc::vec::Vec::new();
            if !fname.is_null() {
                for k in 0..256 {
                    // SAFETY: a NUL-terminated wide string of the record.
                    let c = unsafe { fname.add(k).read_unaligned() };
                    if c == 0 {
                        break;
                    }
                    name.push(c);
                }
            }
            // IP_ADAPTER_UNICAST_ADDRESS_LH: head, Next, SOCKET_ADDRESS, then six ULONGs (the
            // origins, DadState, the lifetimes) and OnLinkPrefixLength
            let prefix_at = 8 + P + (P + 4).next_multiple_of(P) + 24;
            let mut addrs = alloc::vec::Vec::new();
            for _ in 0..64 {
                if e.is_null() {
                    break;
                }
                // SAFETY: a record of the unicast list GetAdaptersAddresses filled.
                let (sa, len, prefix, next) = unsafe {
                    (
                        (e.add(8 + P) as *const *const u8).read_unaligned(),
                        (e.add(8 + 2 * P) as *const i32).read_unaligned(),
                        e.add(prefix_at).read(),
                        (e.add(8) as *const *const u8).read_unaligned(),
                    )
                };
                if !sa.is_null() && (8..=128).contains(&len) {
                    // SAFETY: lpSockaddr points to iSockaddrLength bytes.
                    let raw = unsafe { core::slice::from_raw_parts(sa, len as usize) };
                    if let Some(x) = super::decode_sockaddr(raw) {
                        addrs.push((x.ip, prefix.min(if matches!(x.ip, super::IpAddr::V4(_)) { 32 } else { 128 })));
                    }
                }
                e = next;
            }
            out.push(super::Interface {
                index: if idx != 0 { idx } else { idx6 },
                name: alloc::string::String::from_utf16_lossy(&name),
                up: true,
                loopback: iftype == 24,
                multicast: flags & 0x10 == 0,
                addrs,
            });
        });
        out
    }

    fn startup() {
        if STARTED.load(Ordering::Acquire) == 1 {
            return;
        }
        let mut d = WsaData { b: [0; 408] };
        // SAFETY: WSAStartup fills the WSADATA record; repeated calls are reference counted.
        unsafe { WSAStartup(0x0202, &mut d) };
        STARTED.store(1, Ordering::Release);
    }

    pub fn kind(c: i32) -> NetErrorKind {
        match c {
            10060 => NetErrorKind::TimedOut,
            10061 => NetErrorKind::Refused,
            10054 | 10053 | 10058 => NetErrorKind::Reset,
            10048 => NetErrorKind::AddrInUse,
            10049 => NetErrorKind::AddrNotAvailable,
            10051 | 10065 | 10050 => NetErrorKind::Unreachable,
            11001 | 11004 => NetErrorKind::NotFound,
            _ => NetErrorKind::Other,
        }
    }

    fn err() -> NetError {
        // SAFETY: reads the calling thread's last socket error.
        let c = unsafe { WSAGetLastError() };
        NetError::new(kind(c), c)
    }

    /// a status result (0 = success)
    fn st(r: i32) -> NetResult<()> {
        if r == 0 { Ok(()) } else { Err(err()) }
    }

    /// a byte-count result (SOCKET_ERROR = -1)
    fn cnt(r: i32) -> NetResult<usize> {
        if r < 0 { Err(err()) } else { Ok(r as usize) }
    }

    pub fn would_block(e: &NetError) -> bool {
        e.code == 10035 || e.code == 10036
    }

    pub fn socket(af: i32, ty: i32, proto: i32) -> NetResult<Raw> {
        startup();
        // WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT
        // SAFETY: plain socket creation.
        let s = unsafe { WSASocketW(af, ty, proto, 0, 0, 0x01 | 0x80) };
        if s == INVALID { Err(err()) } else { Ok(s) }
    }

    pub fn close(s: Raw) {
        // SAFETY: the caller owns the socket.
        unsafe { closesocket(s) };
    }

    pub fn set_nonblocking(s: Raw, on: bool) -> NetResult<()> {
        let mut v = on as u32;
        // SAFETY: FIONBIO with a valid u32.
        st(unsafe { ioctlsocket(s, 0x8004_667e_u32 as i32, &mut v) })
    }

    pub fn bind_to(s: Raw, a: &[u8]) -> NetResult<()> {
        // SAFETY: a is a complete sockaddr of a.len() bytes.
        st(unsafe { bind(s, a.as_ptr(), a.len() as i32) })
    }
    pub fn listen_on(s: Raw, n: i32) -> NetResult<()> {
        // SAFETY: plain call.
        st(unsafe { listen(s, n) })
    }
    pub fn accept_one(s: Raw, buf: &mut [u8; 128], len: &mut i32) -> NetResult<Raw> {
        // SAFETY: buf has room for any sockaddr; len holds its size.
        let r = unsafe { accept(s, buf.as_mut_ptr(), len) };
        if r == INVALID { Err(err()) } else { Ok(r) }
    }
    pub fn connect_to(s: Raw, a: &[u8]) -> NetResult<()> {
        // SAFETY: a is a complete sockaddr.
        st(unsafe { connect(s, a.as_ptr(), a.len() as i32) })
    }
    pub fn recv_into(s: Raw, b: &mut [u8]) -> NetResult<usize> {
        // SAFETY: b is writable for the given length.
        cnt(unsafe { recv(s, b.as_mut_ptr(), b.len().min(i32::MAX as usize) as i32, 0) })
    }
    pub fn send_from(s: Raw, b: &[u8]) -> NetResult<usize> {
        // SAFETY: b is readable for the given length.
        cnt(unsafe { send(s, b.as_ptr(), b.len().min(i32::MAX as usize) as i32, 0) })
    }
    /// the most send_now hands to Winsock at once.  A non-blocking send there takes all of b
    /// whenever the socket has room, however much: a write of 24 MiB went into the kernel in
    /// one call (a copy of all of it), the next write then waited until the peer had read nearly
    /// all of that -- past its timeout, although the peer kept reading.  In parts the socket holds
    /// its own buffer and a part more, so a wait for room lasts as long as the peer needs for
    /// about a part (on loopback with a reader of 50 MB/s some 20 ms, whole sends 200 ms and more
    /// already at 16 MiB).  How much is in flight is still the socket's choice (its send buffer,
    /// tuned to the connection), so a part only costs a call more per 256 KiB
    const SEND_PART: usize = 256 << 10;
    /// a send that takes only what the socket takes now (WSAEWOULDBLOCK: nothing).  Winsock has no
    /// MSG_DONTWAIT, so the socket is non-blocking (FIONBIO) for the call's time; the caller holds
    /// the stream's SendGate, so no other send sees that mode or ends it.  A recv already
    /// waiting in another thread keeps waiting (the mode counts when a call begins); one that
    /// begins meanwhile may find nothing and say WSAEWOULDBLOCK, which TcpStream::read waits out.
    /// Not SO_SNDTIMEO: a send it ends leaves the socket in an undefined state, says nothing of
    /// the part sent and limits the whole send, not each wait for room.  Not an overlapped send
    /// cancelled at the timeout either: how much of it went is unknown then as well.  At most
    /// SEND_PART of b: see there
    pub fn send_now(s: Raw, b: &[u8]) -> NetResult<usize> {
        set_nonblocking(s, true)?;
        let r = send_from(s, &b[..b.len().min(SEND_PART)]);
        // (cannot fail for a socket without WSAEventSelect; if it did, reads and the writes with a
        // timeout would still wait as they should, only one without would say WSAEWOULDBLOCK)
        let _ = set_nonblocking(s, false);
        r
    }
    pub fn recv_from(s: Raw, b: &mut [u8], from: &mut [u8; 128], len: &mut i32) -> NetResult<usize> {
        // SAFETY: valid buffers.
        cnt(unsafe { recvfrom(s, b.as_mut_ptr(), b.len().min(i32::MAX as usize) as i32, 0, from.as_mut_ptr(), len) })
    }
    pub fn send_to(s: Raw, b: &[u8], to: &[u8]) -> NetResult<usize> {
        // SAFETY: valid buffers.
        cnt(unsafe { sendto(s, b.as_ptr(), b.len().min(i32::MAX as usize) as i32, 0, to.as_ptr(), to.len() as i32) })
    }
    /// recvfrom with the control messages (WSARecvMsg) -> (bytes, control bytes written)
    pub fn recv_msg(s: Raw, b: &mut [u8], from: &mut [u8; 128], len: &mut i32, ctl: &mut [u8]) -> NetResult<(usize, usize)> {
        let f = recvmsg_fn(s)?;
        let mut data = WsaBuf { len: b.len().min(u32::MAX as usize) as u32, buf: b.as_mut_ptr() };
        let control = WsaBuf { len: ctl.len().min(u32::MAX as usize) as u32, buf: ctl.as_mut_ptr() };
        let mut m = WsaMsg { name: from.as_mut_ptr(), namelen: *len, bufs: &mut data, count: 1, control, flags: 0 };
        let mut got = 0u32;
        // SAFETY: the WSAMSG names buffers (the datagram, the address, the control messages) live
        // for the call, each with its length; no overlapped I/O.
        st(unsafe { f(s, &mut m, &mut got, 0, 0) })?;
        *len = m.namelen;
        Ok((got as usize, (m.control.len as usize).min(ctl.len())))
    }
    pub fn set_opt(s: Raw, level: i32, name: i32, v: i32) -> NetResult<()> {
        let b = v.to_ne_bytes();
        // SAFETY: a 4-byte option value.
        st(unsafe { setsockopt(s, level, name, b.as_ptr(), 4) })
    }
    pub fn get_opt(s: Raw, level: i32, name: i32) -> i32 {
        let mut v = 0i32;
        let mut n = 4i32;
        // SAFETY: a 4-byte option value.
        unsafe { getsockopt(s, level, name, &mut v as *mut i32 as *mut u8, &mut n) };
        v
    }
    pub fn peer_uid(_s: Raw) -> Option<u32> {
        None
    }
    pub fn name(s: Raw, peer: bool, buf: &mut [u8; 128], len: &mut i32) -> NetResult<()> {
        // SAFETY: buf has room for any sockaddr.
        st(unsafe { if peer { getpeername(s, buf.as_mut_ptr(), len) } else { getsockname(s, buf.as_mut_ptr(), len) } })
    }
    pub fn shut(s: Raw, how: i32) -> NetResult<()> {
        // SAFETY: plain call.
        st(unsafe { shutdown(s, how) })
    }
    /// -> the sockets ready (Some: no signal interrupts it here)
    pub fn poll(fds: &mut [PollFd], ms: i32) -> NetResult<Option<usize>> {
        // SAFETY: fds is a valid array.
        cnt(unsafe { WSAPoll(fds.as_mut_ptr(), fds.len() as u32, ms) }).map(Some)
    }

    /// the system resolver: the addresses of a host name (port 0; a link-local IPv6 address with
    /// its zone, sin6_scope_id)
    pub fn resolve_system(host: &str) -> NetResult<alloc::vec::Vec<super::SocketAddr>> {
        startup();
        let w: alloc::vec::Vec<u16> = host.encode_utf16().chain(core::iter::once(0)).collect();
        let hints = AddrInfoW { flags: 0, family: 0, socktype: 1, protocol: 6, addrlen: 0, canonname: core::ptr::null_mut(), addr: core::ptr::null(), next: core::ptr::null_mut() };
        let mut res: *mut AddrInfoW = core::ptr::null_mut();
        // SAFETY: valid strings and hints; the result list is freed below.
        let r = unsafe { GetAddrInfoW(w.as_ptr(), core::ptr::null(), &hints, &mut res) };
        if r != 0 {
            return Err(NetError::new(NetErrorKind::NotFound, r));
        }
        let mut out = alloc::vec::Vec::new();
        let mut p = res;
        while !p.is_null() {
            // SAFETY: p walks the list GetAddrInfoW returned.
            let ai = unsafe { &*p };
            if !ai.addr.is_null() && ai.addrlen >= 8 {
                // SAFETY: ai.addr points to ai.addrlen bytes.
                let raw = unsafe { core::slice::from_raw_parts(ai.addr, ai.addrlen) };
                if let Some(a) = super::decode_sockaddr(raw) {
                    let a = super::SocketAddr::with_scope(a.ip, 0, a.scope);
                    if !out.contains(&a) {
                        out.push(a);
                    }
                }
            }
            p = ai.next;
        }
        // SAFETY: the list from GetAddrInfoW, freed once.
        unsafe { FreeAddrInfoW(res) };
        Ok(out)
    }
}

// Linux and Android: the kernel's calls with rt::kernel's numbers (Android: docs/ANDROID.md
// decision 2); Android's names come from Bionic's getaddrinfo (resolve_system)
#[cfg(any(target_os = "linux", target_os = "android"))]
mod sys {
    use super::{NetError, NetErrorKind, NetResult};
    use rt::os::{syscall3, syscall6, O_NONBLOCK, SYS_ACCEPT4, SYS_BIND, SYS_CLOSE, SYS_CONNECT, SYS_FCNTL, SYS_GETPEERNAME, SYS_GETSOCKNAME, SYS_GETSOCKOPT, SYS_IOCTL, SYS_LISTEN, SYS_RECVFROM, SYS_RECVMSG, SYS_SENDTO, SYS_SETSOCKOPT, SYS_SHUTDOWN, SYS_SOCKET};

    pub type Raw = usize;
    pub const AF_INET: i32 = 2;
    pub const AF_INET6: i32 = 10;
    pub const SOL_SOCKET: i32 = 1;
    pub const SO_REUSEADDR: i32 = 2;
    pub const SO_ERROR: i32 = 4;
    pub const SO_KEEPALIVE: i32 = 9;
    pub const IPPROTO_IPV6: i32 = 41;
    pub const IPV6_V6ONLY: i32 = 26;
    pub const POLLIN: i16 = 1;
    pub const POLLOUT: i16 = 4;
    pub const SHUT_WR: i32 = 1;
    const SOCK_CLOEXEC: usize = 0x80000;
    const MSG_NOSIGNAL: usize = 0x4000;
    const MSG_DONTWAIT: usize = 0x40;

    const SIOCGIFCONF: usize = 0x8912;
    const SIOCGIFINDEX: usize = 0x8933;
    const EINTR: isize = 4;

    /// a file of /sys or /proc (Android: the real path, not one of the app's own names)
    fn sys_file(path: &str) -> Option<alloc::vec::Vec<u8>> {
        #[cfg(target_os = "linux")]
        {
            crate::read_file_raw(path)
        }
        #[cfg(target_os = "android")]
        {
            crate::proc_file(&alloc::format!("{path}\0")).map(alloc::string::String::into_bytes)
        }
    }

    /// /sys/class/net/NAME/ifindex, else ioctl SIOCGIFINDEX (struct ifreq: 16 bytes of name,
    /// the index)
    pub fn if_index(name: &str) -> Option<u32> {
        if let Some(b) = sys_file(&alloc::format!("/sys/class/net/{name}/ifindex")) {
            if let Ok(i) = core::str::from_utf8(&b).unwrap_or("").trim().parse::<u32>() {
                return Some(i);
            }
        }
        if name.len() >= 16 {
            return None;
        }
        let s = socket(AF_INET, 2, 0).ok()?;
        let mut req = [0u8; 40];
        req[..name.len()].copy_from_slice(name.as_bytes());
        // SAFETY: an ifreq of 40 bytes with the NUL-terminated name.
        let r = unsafe { syscall3(SYS_IOCTL, s, SIOCGIFINDEX, req.as_mut_ptr() as usize) };
        close(s);
        (r == 0).then(|| u32::from_ne_bytes([req[16], req[17], req[18], req[19]]))
    }

    /// IPv4: SIOCGIFCONF (struct ifreq of 40 bytes: the name, a sockaddr_in); IPv6: inet6
    pub fn local_addrs() -> alloc::vec::Vec<super::SocketAddr> {
        let mut out = alloc::vec::Vec::new();
        if let Ok(s) = socket(AF_INET, 2, 0) {
            let mut buf = alloc::vec![0u8; 40 * 64];
            let mut conf = [0u64; 2]; // struct ifconf { int len; char *buf } (padded)
            conf[0] = buf.len() as u64;
            conf[1] = buf.as_mut_ptr() as u64;
            // SAFETY: an ifconf naming a buffer of its length.
            let r = unsafe { syscall3(SYS_IOCTL, s, SIOCGIFCONF, conf.as_mut_ptr() as usize) };
            close(s);
            if r == 0 {
                let n = (conf[0] as u32 as usize).min(buf.len());
                for req in buf[..n].chunks_exact(40) {
                    if u16::from_ne_bytes([req[16], req[17]]) == AF_INET as u16 {
                        out.push(super::SocketAddr::new(super::IpAddr::V4([req[20], req[21], req[22], req[23]]), 0));
                    }
                }
            }
        }
        for i in inet6() {
            out.push(super::SocketAddr::with_scope(super::IpAddr::V6(i.addr), 0, if i.link { i.index } else { 0 }));
        }
        out
    }

    /// an IPv6 address of an interface
    struct Inet6 {
        name: alloc::string::String,
        index: u32,
        addr: [u8; 16],
        prefix: u8,
        /// a link-local one
        link: bool,
    }

    /// /proc/net/if_inet6 ("address index prefix scope flags name", scope 0x20 = link-local)
    #[cfg(target_os = "linux")]
    fn inet6() -> alloc::vec::Vec<Inet6> {
        let text = sys_file("/proc/net/if_inet6").unwrap_or_default();
        let mut out = alloc::vec::Vec::new();
        for line in core::str::from_utf8(&text).unwrap_or("").lines() {
            let f: alloc::vec::Vec<&str> = line.split_whitespace().collect();
            if f.len() < 6 || f[0].len() != 32 {
                continue;
            }
            let mut addr = [0u8; 16];
            if (0..16).any(|i| u8::from_str_radix(&f[0][2 * i..2 * i + 2], 16).map(|v| addr[i] = v).is_err()) {
                continue;
            }
            out.push(Inet6 {
                name: f[5].into(),
                index: u32::from_str_radix(f[1], 16).unwrap_or(0),
                addr,
                prefix: u8::from_str_radix(f[2], 16).unwrap_or(128).min(128),
                link: u32::from_str_radix(f[3], 16).unwrap_or(0) == 0x20,
            });
        }
        out
    }

    /// Bionic's getifaddrs: an app may not read /proc/net since Android 10, but it may ask this
    #[cfg(target_os = "android")]
    fn inet6() -> alloc::vec::Vec<Inet6> {
        let mut out = alloc::vec::Vec::new();
        let mut list: *mut IfAddrs = core::ptr::null_mut();
        // SAFETY: getifaddrs fills list, freed below.
        if unsafe { getifaddrs(&mut list) } != 0 {
            return out;
        }
        // the address of a sockaddr_in6 (family, port, flowinfo, 16 bytes, scope), None: of another family
        let in6 = |a: *const u8| -> Option<([u8; 16], u32)> {
            // SAFETY: a sockaddr begins with its family; one of AF_INET6 has 28 bytes.
            unsafe {
                if a.is_null() || (a as *const u16).read_unaligned() != AF_INET6 as u16 {
                    return None;
                }
                Some(((a.add(8) as *const [u8; 16]).read_unaligned(), (a.add(24) as *const u32).read_unaligned()))
            }
        };
        let mut p = list;
        while !p.is_null() {
            // SAFETY: p walks the list getifaddrs returned; its names are NUL-terminated.
            let (e, name) = unsafe { (&*p, if (*p).name.is_null() { None } else { core::ffi::CStr::from_ptr((*p).name).to_str().ok() }) };
            if let (Some((addr, scope)), Some(name)) = (in6(e.addr), name) {
                out.push(Inet6 {
                    name: name.into(),
                    index: if scope != 0 { scope } else { if_index(name).unwrap_or(0) },
                    addr,
                    prefix: in6(e.netmask).map_or(128, |(m, _)| u128::from_be_bytes(m).leading_ones() as u8),
                    link: addr[0] == 0xfe && addr[1] & 0xc0 == 0x80,
                });
            }
            p = e.next;
        }
        // SAFETY: the list from getifaddrs, freed once.
        unsafe { freeifaddrs(list) };
        out
    }

    /// (Windows only: Linux names its servers in /etc/resolv.conf, netio::dns; Android's netd
    /// keeps them to itself)
    pub fn dns_servers() -> alloc::vec::Vec<super::SocketAddr> {
        alloc::vec::Vec::new()
    }

    pub const IPPROTO_IP: i32 = 0;
    pub const IP_MULTICAST_IF: i32 = 32;
    pub const IP_MULTICAST_TTL: i32 = 33;
    pub const IP_MULTICAST_LOOP: i32 = 34;
    pub const IP_ADD_MEMBERSHIP: i32 = 35;
    pub const IP_DROP_MEMBERSHIP: i32 = 36;
    pub const IPV6_MULTICAST_IF: i32 = 17;
    pub const IPV6_MULTICAST_HOPS: i32 = 18;
    pub const IPV6_MULTICAST_LOOP: i32 = 19;
    pub const IPV6_JOIN_GROUP: i32 = 20;
    pub const IPV6_LEAVE_GROUP: i32 = 21;
    /// what lets sockets share a port: SO_REUSEADDR (as Avahi binds 5353); not SO_REUSEPORT,
    /// which would spread the unicast datagrams over the sockets
    pub const SHARE: &[i32] = &[2];
    /// what makes a datagram carry the interface it came in by (recv_msg): IP_PKTINFO,
    /// IPV6_RECVPKTINFO
    pub const IP_PKTINFO: i32 = 8;
    pub const IPV6_RECVPKTINFO: i32 = 49;
    /// the control messages with that interface: IPv4 (type, where struct in_pktinfo has
    /// ipi_ifindex), IPv6 the types of struct in6_pktinfo (ipi6_ifindex after the address)
    pub const PKTINFO_V4: (i32, usize) = (8, 0);
    pub const PKTINFO_V6: &[i32] = &[50];
    /// struct cmsghdr: cmsg_len a size_t, the messages aligned to a size_t
    pub const CMSG_LEN: usize = core::mem::size_of::<usize>();
    pub const CMSG_ALIGN: usize = core::mem::size_of::<usize>();
    const SIOCGIFFLAGS: usize = 0x8913;
    const SIOCGIFNETMASK: usize = 0x891b;

    pub fn set_opt_bytes(s: Raw, level: i32, name: i32, v: &[u8]) -> NetResult<()> {
        // SAFETY: an option value of its length.
        call(|| unsafe { syscall6(SYS_SETSOCKOPT, s, level as usize, name as usize, v.as_ptr() as usize, v.len(), 0) }).map(|_| ())
    }

    /// an ioctl on the ifreq of an interface name -> the 24 bytes after the name
    fn if_ioctl(s: Raw, req: usize, name: &[u8]) -> Option<[u8; 24]> {
        if name.is_empty() || name.len() >= 16 {
            return None;
        }
        let mut r = [0u8; 40];
        r[..name.len()].copy_from_slice(name);
        // SAFETY: an ifreq of 40 bytes with the NUL-terminated name.
        let rc = unsafe { syscall3(SYS_IOCTL, s, req, r.as_mut_ptr() as usize) };
        (rc == 0).then(|| {
            let mut o = [0u8; 24];
            o.copy_from_slice(&r[16..40]);
            o
        })
    }

    /// the interfaces: IPv4 addresses of SIOCGIFCONF with SIOCGIFNETMASK, IPv6 ones (inet6) with
    /// their prefix, SIOCGIFFLAGS and the index of each
    pub fn interfaces() -> alloc::vec::Vec<super::Interface> {
        let mut out: alloc::vec::Vec<super::Interface> = alloc::vec::Vec::new();
        let Ok(s) = socket(AF_INET, 2, 0) else { return out };
        let mut buf = alloc::vec![0u8; 40 * 64];
        let mut conf = [0u64; 2];
        conf[0] = buf.len() as u64;
        conf[1] = buf.as_mut_ptr() as u64;
        // SAFETY: an ifconf naming a buffer of its length.
        if unsafe { syscall3(SYS_IOCTL, s, SIOCGIFCONF, conf.as_mut_ptr() as usize) } == 0 {
            let n = (conf[0] as u32 as usize).min(buf.len());
            for req in buf[..n].chunks_exact(40) {
                if u16::from_ne_bytes([req[16], req[17]]) != AF_INET as u16 {
                    continue;
                }
                let label = &req[..req[..16].iter().position(|&c| c == 0).unwrap_or(16)];
                let mask = if_ioctl(s, SIOCGIFNETMASK, label).map_or(32, |o| u32::from_be_bytes([o[4], o[5], o[6], o[7]]).count_ones() as u8);
                // an alias ("eth0:1") is an address of its interface
                let name = core::str::from_utf8(label).unwrap_or("").split(':').next().unwrap_or("");
                super::Interface::entry(&mut out, name).addrs.push((super::IpAddr::V4([req[20], req[21], req[22], req[23]]), mask));
            }
        }
        for i in inet6() {
            let e = super::Interface::entry(&mut out, &i.name);
            e.index = i.index;
            e.addrs.push((super::IpAddr::V6(i.addr), i.prefix));
        }
        for i in out.iter_mut() {
            if let Some(o) = if_ioctl(s, SIOCGIFFLAGS, i.name.as_bytes()) {
                let f = u16::from_ne_bytes([o[0], o[1]]);
                // IFF_UP, IFF_RUNNING, IFF_LOOPBACK, IFF_MULTICAST
                i.up = f & 0x1 != 0 && f & 0x40 != 0;
                i.loopback = f & 0x8 != 0;
                i.multicast = f & 0x1000 != 0;
            }
            if i.index == 0 {
                i.index = if_index(&i.name).unwrap_or(0);
            }
        }
        close(s);
        out
    }

    #[repr(C)]
    pub struct PollFd {
        pub fd: i32,
        pub events: i16,
        pub revents: i16,
    }

    pub fn kind(c: i32) -> NetErrorKind {
        match c {
            110 | 11 => NetErrorKind::TimedOut,
            111 => NetErrorKind::Refused,
            104 | 103 | 32 => NetErrorKind::Reset,
            98 => NetErrorKind::AddrInUse,
            99 => NetErrorKind::AddrNotAvailable,
            101 | 113 => NetErrorKind::Unreachable,
            _ => NetErrorKind::Other,
        }
    }

    /// a syscall result: >= 0 the value, else -errno (calls interrupted by a signal repeat)
    fn call(mut f: impl FnMut() -> isize) -> NetResult<usize> {
        loop {
            let v = f();
            if v == -EINTR {
                continue;
            }
            if v < 0 {
                let c = (-v) as i32;
                return Err(NetError::new(kind(c), c));
            }
            return Ok(v as usize);
        }
    }

    pub fn would_block(e: &NetError) -> bool {
        e.code == 11 || e.code == 115
    }

    pub fn socket(af: i32, ty: i32, proto: i32) -> NetResult<Raw> {
        // SAFETY: plain socket creation.
        let r = call(|| unsafe { syscall3(SYS_SOCKET, af as usize, ty as usize | SOCK_CLOEXEC, proto as usize) });
        // Android: an app without android.permission.INTERNET gets no IPv4 or IPv6 socket --
        // EACCES from the kernel (the group inet) or EPERM from netd's eBPF program
        #[cfg(target_os = "android")]
        if let Err(e) = r {
            if (e.code == super::EACCES || e.code == super::EPERM) && (af == AF_INET || af == AF_INET6) {
                return Err(NetError::new(NetErrorKind::Denied, e.code));
            }
        }
        r
    }

    /// (Android) the refusal of an IPv4 socket when the app lacks android.permission.INTERNET (a
    /// lookup that failed asks: getaddrinfo cannot say so itself)
    #[cfg(target_os = "android")]
    pub fn no_internet() -> Option<NetError> {
        match socket(AF_INET, 2, 0) {
            Ok(s) => {
                close(s);
                None
            }
            Err(e) => e.no_internet().then_some(e),
        }
    }

    pub fn close(s: Raw) {
        // SAFETY: the caller owns the descriptor.
        unsafe { syscall3(SYS_CLOSE, s, 0, 0) };
    }

    pub fn set_nonblocking(s: Raw, on: bool) -> NetResult<()> {
        // SAFETY: F_GETFL on an owned descriptor.
        let fl = call(|| unsafe { syscall3(SYS_FCNTL, s, 3, 0) })?;
        let fl = if on { fl | O_NONBLOCK } else { fl & !O_NONBLOCK };
        // SAFETY: F_SETFL on an owned descriptor.
        call(|| unsafe { syscall3(SYS_FCNTL, s, 4, fl) }).map(|_| ())
    }

    pub fn bind_to(s: Raw, a: &[u8]) -> NetResult<()> {
        // SAFETY: a is a complete sockaddr.
        call(|| unsafe { syscall3(SYS_BIND, s, a.as_ptr() as usize, a.len()) }).map(|_| ())
    }
    pub fn listen_on(s: Raw, n: i32) -> NetResult<()> {
        // SAFETY: plain call.
        call(|| unsafe { syscall3(SYS_LISTEN, s, n as usize, 0) }).map(|_| ())
    }
    pub fn accept_one(s: Raw, buf: &mut [u8; 128], len: &mut i32) -> NetResult<Raw> {
        let (bp, lp) = (buf.as_mut_ptr() as usize, len as *mut i32 as usize);
        // SAFETY: buf has room for any sockaddr.
        call(|| unsafe { syscall6(SYS_ACCEPT4, s, bp, lp, SOCK_CLOEXEC, 0, 0) })
    }
    pub fn connect_to(s: Raw, a: &[u8]) -> NetResult<()> {
        // SAFETY: a is a complete sockaddr.  EINTR: the connection goes on (poll for it).
        let v = unsafe { syscall3(SYS_CONNECT, s, a.as_ptr() as usize, a.len()) };
        if v < 0 {
            let c = if v == -EINTR { 115 } else { (-v) as i32 };
            return Err(NetError::new(kind(c), c));
        }
        Ok(())
    }
    pub fn recv_into(s: Raw, b: &mut [u8]) -> NetResult<usize> {
        let (p, n) = (b.as_mut_ptr() as usize, b.len());
        // SAFETY: b is writable.
        call(|| unsafe { syscall6(SYS_RECVFROM, s, p, n, 0, 0, 0) })
    }
    pub fn send_from(s: Raw, b: &[u8]) -> NetResult<usize> {
        // SAFETY: b is readable; MSG_NOSIGNAL: an error instead of SIGPIPE.
        call(|| unsafe { syscall6(SYS_SENDTO, s, b.as_ptr() as usize, b.len(), MSG_NOSIGNAL, 0, 0) })
    }
    /// a send that takes only what the socket takes now (EAGAIN: nothing); the socket stays blocking
    pub fn send_now(s: Raw, b: &[u8]) -> NetResult<usize> {
        // SAFETY: b is readable; MSG_DONTWAIT: this call alone does not wait for room.
        call(|| unsafe { syscall6(SYS_SENDTO, s, b.as_ptr() as usize, b.len(), MSG_NOSIGNAL | MSG_DONTWAIT, 0, 0) })
    }
    pub fn recv_from(s: Raw, b: &mut [u8], from: &mut [u8; 128], len: &mut i32) -> NetResult<usize> {
        let (p, n, f, l) = (b.as_mut_ptr() as usize, b.len(), from.as_mut_ptr() as usize, len as *mut i32 as usize);
        // SAFETY: valid buffers.
        call(|| unsafe { syscall6(SYS_RECVFROM, s, p, n, 0, f, l) })
    }
    pub fn send_to(s: Raw, b: &[u8], to: &[u8]) -> NetResult<usize> {
        // SAFETY: valid buffers.
        call(|| unsafe { syscall6(SYS_SENDTO, s, b.as_ptr() as usize, b.len(), MSG_NOSIGNAL, to.as_ptr() as usize, to.len()) })
    }
    /// recvfrom with the control messages (recvmsg) -> (bytes, control bytes written)
    pub fn recv_msg(s: Raw, b: &mut [u8], from: &mut [u8; 128], len: &mut i32, ctl: &mut [u8]) -> NetResult<(usize, usize)> {
        #[repr(C)]
        struct MsgHdr {
            name: *mut u8,
            namelen: u32,
            iov: *mut [usize; 2],
            iovlen: usize,
            control: *mut u8,
            controllen: usize,
            flags: i32,
        }
        let mut iov = [b.as_mut_ptr() as usize, b.len()];
        let mut m = MsgHdr { name: from.as_mut_ptr(), namelen: *len as u32, iov: &mut iov, iovlen: 1, control: ctl.as_mut_ptr(), controllen: ctl.len(), flags: 0 };
        let mp = &mut m as *mut MsgHdr as usize;
        // SAFETY: the msghdr names buffers (the datagram, the address, the control messages) live
        // for the call, each with its length.
        let n = call(|| unsafe { syscall3(SYS_RECVMSG, s, mp, 0) })?;
        *len = m.namelen as i32;
        Ok((n, m.controllen.min(ctl.len())))
    }
    pub fn set_opt(s: Raw, level: i32, name: i32, v: i32) -> NetResult<()> {
        let b = v.to_ne_bytes();
        // SAFETY: a 4-byte option value.
        call(|| unsafe { syscall6(SYS_SETSOCKOPT, s, level as usize, name as usize, b.as_ptr() as usize, 4, 0) }).map(|_| ())
    }
    pub fn get_opt(s: Raw, level: i32, name: i32) -> i32 {
        let mut v = 0i32;
        let mut n = 4u32;
        // SAFETY: a 4-byte option value.
        unsafe { syscall6(SYS_GETSOCKOPT, s, level as usize, name as usize, &mut v as *mut i32 as usize, &mut n as *mut u32 as usize, 0) };
        v
    }
    pub fn peer_uid(s: Raw) -> Option<u32> {
        let mut c = [0u32; 3]; // struct ucred: pid, uid, gid
        let mut n = 12u32;
        // SAFETY: a 12-byte option value; SO_PEERCRED = 17.
        let r = unsafe { syscall6(SYS_GETSOCKOPT, s, SOL_SOCKET as usize, 17, c.as_mut_ptr() as usize, &mut n as *mut u32 as usize, 0) };
        (r == 0 && n == 12).then_some(c[1])
    }
    pub fn name(s: Raw, peer: bool, buf: &mut [u8; 128], len: &mut i32) -> NetResult<()> {
        let (bp, lp) = (buf.as_mut_ptr() as usize, len as *mut i32 as usize);
        let nr = if peer { SYS_GETPEERNAME } else { SYS_GETSOCKNAME };
        // SAFETY: buf has room for any sockaddr.
        call(|| unsafe { syscall3(nr, s, bp, lp) }).map(|_| ())
    }
    pub fn shut(s: Raw, how: i32) -> NetResult<()> {
        // SAFETY: plain call.
        call(|| unsafe { syscall3(SYS_SHUTDOWN, s, how as usize, 0) }).map(|_| ())
    }
    /// -> the sockets ready; None: a signal interrupted it (not repeated here: the caller knows how
    /// much of its time is left)
    pub fn poll(fds: &mut [PollFd], ms: i32) -> NetResult<Option<usize>> {
        let (p, n) = (fds.as_mut_ptr() as usize, fds.len());
        // SAFETY: fds is a valid array.
        match unsafe { rt::os::poll(p, n, ms) } {
            v if v == -EINTR => Ok(None),
            v => call(|| v).map(Some),
        }
    }

    // Bionic's struct addrinfo: the BSD order (the canonical name before the address)
    #[cfg(target_os = "android")]
    #[repr(C)]
    struct AddrInfo {
        flags: i32,
        family: i32,
        socktype: i32,
        protocol: i32,
        addrlen: u32,
        canonname: *mut u8,
        addr: *const u8,
        next: *mut AddrInfo,
    }

    // Bionic's struct ifaddrs (netmask: a sockaddr of the address's family)
    #[cfg(target_os = "android")]
    #[repr(C)]
    struct IfAddrs {
        next: *mut IfAddrs,
        name: *const core::ffi::c_char,
        flags: u32,
        addr: *const u8,
        netmask: *const u8,
        dst: *const u8,
        data: *const u8,
    }

    #[cfg(target_os = "android")]
    #[link(name = "c")]
    unsafe extern "C" {
        fn getifaddrs(out: *mut *mut IfAddrs) -> i32;
        fn freeifaddrs(list: *mut IfAddrs);
        fn getaddrinfo(host: *const core::ffi::c_char, service: *const core::ffi::c_char, hints: *const AddrInfo, res: *mut *mut AddrInfo) -> i32;
        fn freeaddrinfo(res: *mut AddrInfo);
    }

    /// (Android) the system resolver: Bionic's getaddrinfo, which asks netd (private DNS, VPNs,
    /// the app's network; port 0, a link-local IPv6 address with its zone).  A failure is
    /// NotFound with the EAI code, or Denied when the app lacks android.permission.INTERNET
    #[cfg(target_os = "android")]
    pub fn resolve_system(host: &str) -> NetResult<alloc::vec::Vec<super::SocketAddr>> {
        let mut z = host.as_bytes().to_vec();
        z.push(0);
        let hints = AddrInfo { flags: 0, family: 0, socktype: 1, protocol: 6, addrlen: 0, canonname: core::ptr::null_mut(),
                               addr: core::ptr::null(), next: core::ptr::null_mut() };
        let mut res: *mut AddrInfo = core::ptr::null_mut();
        // SAFETY: a NUL-terminated name and valid hints; the result list is freed below.
        let r = unsafe { getaddrinfo(z.as_ptr().cast(), core::ptr::null(), &hints, &mut res) };
        if r != 0 {
            // without INTERNET netd answers EAI_NODATA like for a name without addresses
            if let Some(e) = no_internet() {
                return Err(e);
            }
            return Err(NetError::new(NetErrorKind::NotFound, r));
        }
        let mut out = alloc::vec::Vec::new();
        let mut p = res;
        while !p.is_null() {
            // SAFETY: p walks the list getaddrinfo returned.
            let ai = unsafe { &*p };
            if !ai.addr.is_null() && ai.addrlen >= 8 {
                // SAFETY: ai.addr points to ai.addrlen bytes.
                let raw = unsafe { core::slice::from_raw_parts(ai.addr, ai.addrlen as usize) };
                if let Some(a) = super::decode_sockaddr(raw) {
                    let a = super::SocketAddr::with_scope(a.ip, 0, a.scope);
                    if !out.contains(&a) {
                        out.push(a);
                    }
                }
            }
            p = ai.next;
        }
        // SAFETY: the list from getaddrinfo, freed once.
        unsafe { freeaddrinfo(res) };
        Ok(out)
    }
}

// macOS and iOS: BSD sockets through libSystem.  Their sockaddr starts with a length byte and a family
// byte (encode_sockaddr / decode_sockaddr / unix_addr); sends never raise SIGPIPE through SO_NOSIGPIPE,
// set on every socket; names go through the system resolver (getaddrinfo: VPNs, mDNS, the iOS rules).
#[cfg(target_vendor = "apple")]
mod sys {
    use super::{NetError, NetErrorKind, NetResult};
    use core::ffi::{c_char, c_int, c_uint, c_void};

    pub type Raw = i32;
    pub const AF_INET: i32 = 2;
    pub const AF_INET6: i32 = 30;
    pub const SOL_SOCKET: i32 = 0xffff;
    pub const SO_REUSEADDR: i32 = 0x0004;
    pub const SO_ERROR: i32 = 0x1007;
    pub const SO_KEEPALIVE: i32 = 0x0008;
    pub const IPPROTO_IPV6: i32 = 41;
    pub const IPV6_V6ONLY: i32 = 27;
    pub const POLLIN: i16 = 1;
    pub const POLLOUT: i16 = 4;
    pub const SHUT_WR: i32 = 1;
    const SO_NOSIGPIPE: i32 = 0x1022;
    const F_GETFL: c_int = 3;
    const F_SETFL: c_int = 4;
    const F_SETFD: c_int = 2;
    const FD_CLOEXEC: c_int = 1;
    const O_NONBLOCK: c_int = 4;
    const EINTR: i32 = 4;
    const EINPROGRESS: i32 = 36;

    #[repr(C)]
    pub struct PollFd {
        pub fd: i32,
        pub events: i16,
        pub revents: i16,
    }
    #[repr(C)]
    struct AddrInfo {
        flags: c_int,
        family: c_int,
        socktype: c_int,
        protocol: c_int,
        addrlen: u32,
        canonname: *mut c_char,
        addr: *const u8,
        next: *mut AddrInfo,
    }
    #[repr(C)]
    struct IfAddrs {
        next: *mut IfAddrs,
        name: *const c_char,
        flags: c_uint,
        addr: *const u8,
        netmask: *const u8,
        dstaddr: *const u8,
        data: *mut c_void,
    }

    #[link(name = "System")]
    unsafe extern "C" {
        #[link_name = "socket"]
        fn c_socket(domain: c_int, ty: c_int, proto: c_int) -> c_int;
        #[link_name = "close"]
        fn c_close(fd: c_int) -> c_int;
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
        fn bind(fd: c_int, a: *const u8, len: u32) -> c_int;
        fn listen(fd: c_int, n: c_int) -> c_int;
        fn accept(fd: c_int, a: *mut u8, len: *mut u32) -> c_int;
        fn connect(fd: c_int, a: *const u8, len: u32) -> c_int;
        fn recv(fd: c_int, b: *mut c_void, n: usize, flags: c_int) -> isize;
        fn send(fd: c_int, b: *const c_void, n: usize, flags: c_int) -> isize;
        fn recvfrom(fd: c_int, b: *mut c_void, n: usize, flags: c_int, from: *mut u8, len: *mut u32) -> isize;
        fn sendto(fd: c_int, b: *const c_void, n: usize, flags: c_int, to: *const u8, len: u32) -> isize;
        fn recvmsg(fd: c_int, msg: *mut MsgHdr, flags: c_int) -> isize;
        fn setsockopt(fd: c_int, level: c_int, name: c_int, v: *const c_void, len: u32) -> c_int;
        fn getsockopt(fd: c_int, level: c_int, name: c_int, v: *mut c_void, len: *mut u32) -> c_int;
        fn getpeereid(fd: c_int, uid: *mut u32, gid: *mut u32) -> c_int;
        fn getsockname(fd: c_int, a: *mut u8, len: *mut u32) -> c_int;
        fn getpeername(fd: c_int, a: *mut u8, len: *mut u32) -> c_int;
        fn shutdown(fd: c_int, how: c_int) -> c_int;
        #[link_name = "poll"]
        fn c_poll(fds: *mut PollFd, n: c_uint, ms: c_int) -> c_int;
        fn if_nametoindex(name: *const c_char) -> c_uint;
        fn getifaddrs(out: *mut *mut IfAddrs) -> c_int;
        fn freeifaddrs(list: *mut IfAddrs);
        fn getaddrinfo(host: *const c_char, service: *const c_char, hints: *const AddrInfo, res: *mut *mut AddrInfo) -> c_int;
        fn freeaddrinfo(res: *mut AddrInfo);
        fn __error() -> *mut c_int;
    }

    fn errno() -> i32 {
        // SAFETY: the calling thread's errno slot, always valid.
        unsafe { *__error() }
    }

    /// if_nametoindex ("en0")
    pub fn if_index(name: &str) -> Option<u32> {
        let mut z = name.as_bytes().to_vec();
        z.push(0);
        // SAFETY: a NUL-terminated name.
        let i = unsafe { if_nametoindex(z.as_ptr().cast()) };
        (i != 0).then_some(i)
    }

    /// getifaddrs: every interface's IPv4 and IPv6 addresses (link-local ones with their scope)
    pub fn local_addrs() -> alloc::vec::Vec<super::SocketAddr> {
        let mut out = alloc::vec::Vec::new();
        let mut list: *mut IfAddrs = core::ptr::null_mut();
        // SAFETY: getifaddrs fills list, freed below.
        if unsafe { getifaddrs(&mut list) } != 0 {
            return out;
        }
        let mut p = list;
        while !p.is_null() {
            // SAFETY: p walks the list getifaddrs returned; an address is at least its length byte long.
            let (addr, next) = unsafe { ((*p).addr, (*p).next) };
            if !addr.is_null() {
                // SAFETY: a sockaddr whose first byte is its length.
                let raw = unsafe { core::slice::from_raw_parts(addr, (*addr).max(2) as usize) };
                if let Some(a) = super::decode_sockaddr(raw) {
                    out.push(super::SocketAddr::with_scope(a.ip, 0, a.scope));
                }
            }
            p = next;
        }
        // SAFETY: the list from getifaddrs, freed once.
        unsafe { freeifaddrs(list) };
        out
    }

    /// (Windows only: Apple resolves names through getaddrinfo, resolve_system)
    pub fn dns_servers() -> alloc::vec::Vec<super::SocketAddr> {
        alloc::vec::Vec::new()
    }

    pub const IPPROTO_IP: i32 = 0;
    pub const IP_MULTICAST_IF: i32 = 9;
    pub const IP_MULTICAST_TTL: i32 = 10;
    pub const IP_MULTICAST_LOOP: i32 = 11;
    pub const IP_ADD_MEMBERSHIP: i32 = 12;
    pub const IP_DROP_MEMBERSHIP: i32 = 13;
    pub const IPV6_MULTICAST_IF: i32 = 9;
    pub const IPV6_MULTICAST_HOPS: i32 = 10;
    pub const IPV6_MULTICAST_LOOP: i32 = 11;
    pub const IPV6_JOIN_GROUP: i32 = 12;
    pub const IPV6_LEAVE_GROUP: i32 = 13;
    /// what lets sockets share a port: SO_REUSEADDR and SO_REUSEPORT (mDNSResponder holds
    /// 5353 with SO_REUSEPORT, which a second socket must set as well)
    pub const SHARE: &[i32] = &[0x0004, 0x0200];
    /// what makes a datagram carry the interface it came in by (recv_msg): IP_PKTINFO (also
    /// called IP_RECVPKTINFO), IPV6_RECVPKTINFO (RFC 3542's)
    pub const IP_PKTINFO: i32 = 26;
    pub const IPV6_RECVPKTINFO: i32 = 61;
    /// the control messages with that interface: IPv4 (type, where struct in_pktinfo has
    /// ipi_ifindex), IPv6 the types of struct in6_pktinfo: IPV6_PKTINFO, and RFC 2292's
    pub const PKTINFO_V4: (i32, usize) = (26, 0);
    pub const PKTINFO_V6: &[i32] = &[46, 19];
    /// struct cmsghdr: cmsg_len a socklen_t, the messages aligned to 4 bytes (__DARWIN_ALIGN32)
    pub const CMSG_LEN: usize = 4;
    pub const CMSG_ALIGN: usize = 4;

    #[repr(C)]
    struct MsgHdr {
        name: *mut u8,
        namelen: u32,
        iov: *mut IoVec,
        iovlen: c_int,
        control: *mut u8,
        controllen: u32,
        flags: c_int,
    }
    #[repr(C)]
    struct IoVec {
        base: *mut c_void,
        len: usize,
    }

    pub fn set_opt_bytes(s: Raw, level: i32, name: i32, v: &[u8]) -> NetResult<()> {
        // SAFETY: an option value of its length.
        call(|| unsafe { setsockopt(s, level, name, v.as_ptr().cast(), v.len() as u32) } as isize).map(|_| ())
    }

    /// getifaddrs: each interface's name, flags (IFF_UP, IFF_RUNNING, IFF_LOOPBACK,
    /// IFF_MULTICAST 0x8000), addresses and netmasks (a netmask's sockaddr may be cut short:
    /// sa_len covers only the bytes up to its last one), if_nametoindex
    pub fn interfaces() -> alloc::vec::Vec<super::Interface> {
        let mut out: alloc::vec::Vec<super::Interface> = alloc::vec::Vec::new();
        let mut list: *mut IfAddrs = core::ptr::null_mut();
        // SAFETY: getifaddrs fills list, freed below.
        if unsafe { getifaddrs(&mut list) } != 0 {
            return out;
        }
        let mut p = list;
        while !p.is_null() {
            // SAFETY: p walks the list getifaddrs returned.
            let (name, flags, addr, mask, next) = unsafe { ((*p).name, (*p).flags, (*p).addr, (*p).netmask, (*p).next) };
            let mut nb = alloc::vec::Vec::new();
            if !name.is_null() {
                for k in 0..64 {
                    // SAFETY: a NUL-terminated interface name.
                    let c = unsafe { *name.add(k) } as u8;
                    if c == 0 {
                        break;
                    }
                    nb.push(c);
                }
            }
            let n = alloc::string::String::from_utf8_lossy(&nb).into_owned();
            let e = super::Interface::entry(&mut out, &n);
            e.up = flags & 0x1 != 0 && flags & 0x40 != 0;
            e.loopback = flags & 0x8 != 0;
            e.multicast = flags & 0x8000 != 0;
            if !addr.is_null() {
                // SAFETY: a sockaddr whose first byte is its length.
                let raw = unsafe { core::slice::from_raw_parts(addr, (*addr).max(2) as usize) };
                if let Some(a) = super::decode_sockaddr(raw) {
                    let (off, max) = if matches!(a.ip, super::IpAddr::V4(_)) { (4, 32u32) } else { (8, 128) };
                    let bits: u32 = if mask.is_null() {
                        max
                    } else {
                        // SAFETY: the netmask's sockaddr, sa_len bytes long.
                        let m = unsafe { core::slice::from_raw_parts(mask, (*mask) as usize) };
                        m.iter().skip(off).take(max as usize / 8).map(|b| b.count_ones()).sum()
                    };
                    e.addrs.push((a.ip, bits.min(max) as u8));
                }
            }
            p = next;
        }
        // SAFETY: the list from getifaddrs, freed once.
        unsafe { freeifaddrs(list) };
        for i in out.iter_mut() {
            i.index = if_index(&i.name).unwrap_or(0);
        }
        out
    }

    pub fn kind(c: i32) -> NetErrorKind {
        match c {
            60 | 35 => NetErrorKind::TimedOut,
            61 => NetErrorKind::Refused,
            54 | 53 | 32 => NetErrorKind::Reset,
            48 => NetErrorKind::AddrInUse,
            49 => NetErrorKind::AddrNotAvailable,
            51 | 65 => NetErrorKind::Unreachable,
            _ => NetErrorKind::Other,
        }
    }

    /// a libSystem result: >= 0 the value, else errno (calls interrupted by a signal repeat)
    fn call(mut f: impl FnMut() -> isize) -> NetResult<usize> {
        loop {
            let v = f();
            if v >= 0 {
                return Ok(v as usize);
            }
            let c = errno();
            if c != EINTR {
                return Err(NetError::new(kind(c), c));
            }
        }
    }

    pub fn would_block(e: &NetError) -> bool {
        e.code == 35 || e.code == EINPROGRESS
    }

    /// a new socket or an accepted one: not inherited, no SIGPIPE
    fn own(fd: c_int) -> Raw {
        // SAFETY: an owned descriptor; FD_CLOEXEC and SO_NOSIGPIPE take an int.
        unsafe {
            fcntl(fd, F_SETFD, FD_CLOEXEC);
            let one: c_int = 1;
            setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, (&one as *const c_int).cast(), 4);
        }
        fd
    }

    pub fn socket(af: i32, ty: i32, proto: i32) -> NetResult<Raw> {
        // SAFETY: plain socket creation.
        call(|| unsafe { c_socket(af, ty, proto) } as isize).map(|fd| own(fd as c_int))
    }

    pub fn close(s: Raw) {
        // SAFETY: the caller owns the descriptor.
        unsafe { c_close(s) };
    }

    pub fn set_nonblocking(s: Raw, on: bool) -> NetResult<()> {
        // SAFETY: F_GETFL / F_SETFL on an owned descriptor.
        let fl = call(|| unsafe { fcntl(s, F_GETFL) } as isize)? as c_int;
        let fl = if on { fl | O_NONBLOCK } else { fl & !O_NONBLOCK };
        call(|| unsafe { fcntl(s, F_SETFL, fl) } as isize).map(|_| ())
    }

    pub fn bind_to(s: Raw, a: &[u8]) -> NetResult<()> {
        // SAFETY: a is a complete sockaddr.
        call(|| unsafe { bind(s, a.as_ptr(), a.len() as u32) } as isize).map(|_| ())
    }
    pub fn listen_on(s: Raw, n: i32) -> NetResult<()> {
        // SAFETY: plain call.
        call(|| unsafe { listen(s, n) } as isize).map(|_| ())
    }
    pub fn accept_one(s: Raw, buf: &mut [u8; 128], len: &mut i32) -> NetResult<Raw> {
        let lp = len as *mut i32 as *mut u32;
        // SAFETY: buf has room for any sockaddr; len is its size.
        call(|| unsafe { accept(s, buf.as_mut_ptr(), lp) } as isize).map(|fd| own(fd as c_int))
    }
    pub fn connect_to(s: Raw, a: &[u8]) -> NetResult<()> {
        // SAFETY: a is a complete sockaddr.  EINTR: the connection goes on (poll for it).
        if unsafe { connect(s, a.as_ptr(), a.len() as u32) } < 0 {
            let c = errno();
            let c = if c == EINTR { EINPROGRESS } else { c };
            return Err(NetError::new(kind(c), c));
        }
        Ok(())
    }
    pub fn recv_into(s: Raw, b: &mut [u8]) -> NetResult<usize> {
        // SAFETY: b is writable for its length.
        call(|| unsafe { recv(s, b.as_mut_ptr().cast(), b.len(), 0) })
    }
    pub fn send_from(s: Raw, b: &[u8]) -> NetResult<usize> {
        // SAFETY: b is readable for its length.
        call(|| unsafe { send(s, b.as_ptr().cast(), b.len(), 0) })
    }
    /// a send that takes only what the socket takes now (EAGAIN: nothing): O_NONBLOCK for the
    /// call's time, the caller holding the stream's SendGate (no other send sees that mode or ends
    /// it).  MSG_DONTWAIT does not do it here: XNU's sosend waits for room in the send
    /// buffer unless the socket itself is non-blocking (SS_NBIO), the flag spares only the wait for
    /// the buffer's lock.  A recv that begins meanwhile in another thread may find nothing and say
    /// EAGAIN, which TcpStream::read waits out
    pub fn send_now(s: Raw, b: &[u8]) -> NetResult<usize> {
        set_nonblocking(s, true)?;
        let r = send_from(s, b);
        // (F_SETFL on an open descriptor does not fail; if it did, reads and the writes with a
        // timeout would still wait as they should, only one without would say EAGAIN)
        let _ = set_nonblocking(s, false);
        r
    }
    pub fn recv_from(s: Raw, b: &mut [u8], from: &mut [u8; 128], len: &mut i32) -> NetResult<usize> {
        let lp = len as *mut i32 as *mut u32;
        // SAFETY: valid buffers.
        call(|| unsafe { recvfrom(s, b.as_mut_ptr().cast(), b.len(), 0, from.as_mut_ptr(), lp) })
    }
    pub fn send_to(s: Raw, b: &[u8], to: &[u8]) -> NetResult<usize> {
        // SAFETY: valid buffers.
        call(|| unsafe { sendto(s, b.as_ptr().cast(), b.len(), 0, to.as_ptr(), to.len() as u32) })
    }
    /// recvfrom with the control messages (recvmsg) -> (bytes, control bytes written)
    pub fn recv_msg(s: Raw, b: &mut [u8], from: &mut [u8; 128], len: &mut i32, ctl: &mut [u8]) -> NetResult<(usize, usize)> {
        let mut iov = IoVec { base: b.as_mut_ptr().cast(), len: b.len() };
        let mut m = MsgHdr { name: from.as_mut_ptr(), namelen: *len as u32, iov: &mut iov, iovlen: 1, control: ctl.as_mut_ptr(), controllen: ctl.len() as u32, flags: 0 };
        // SAFETY: the msghdr names buffers (the datagram, the address, the control messages) live
        // for the call, each with its length.
        let n = call(|| unsafe { recvmsg(s, &mut m, 0) })?;
        *len = m.namelen as i32;
        Ok((n, (m.controllen as usize).min(ctl.len())))
    }
    pub fn set_opt(s: Raw, level: i32, name: i32, v: i32) -> NetResult<()> {
        // SAFETY: a 4-byte option value.
        call(|| unsafe { setsockopt(s, level, name, (&v as *const i32).cast(), 4) } as isize).map(|_| ())
    }
    pub fn get_opt(s: Raw, level: i32, name: i32) -> i32 {
        let mut v = 0i32;
        let mut n = 4u32;
        // SAFETY: a 4-byte option value.
        unsafe { getsockopt(s, level, name, (&mut v as *mut i32).cast(), &mut n) };
        v
    }
    pub fn peer_uid(s: Raw) -> Option<u32> {
        let (mut uid, mut gid) = (0u32, 0u32);
        // SAFETY: two plain out-parameters.
        (unsafe { getpeereid(s, &mut uid, &mut gid) } == 0).then_some(uid)
    }
    pub fn name(s: Raw, peer: bool, buf: &mut [u8; 128], len: &mut i32) -> NetResult<()> {
        let lp = len as *mut i32 as *mut u32;
        // SAFETY: buf has room for any sockaddr; len is its size.
        call(|| unsafe { if peer { getpeername(s, buf.as_mut_ptr(), lp) } else { getsockname(s, buf.as_mut_ptr(), lp) } } as isize)
            .map(|_| ())
    }
    pub fn shut(s: Raw, how: i32) -> NetResult<()> {
        // SAFETY: plain call.
        call(|| unsafe { shutdown(s, how) } as isize).map(|_| ())
    }
    /// -> the sockets ready; None: a signal interrupted it (not repeated here: the caller knows how
    /// much of its time is left)
    pub fn poll(fds: &mut [PollFd], ms: i32) -> NetResult<Option<usize>> {
        // SAFETY: fds is a valid array of its length.
        let v = unsafe { c_poll(fds.as_mut_ptr(), fds.len() as c_uint, ms) } as isize;
        if v < 0 && errno() == EINTR {
            return Ok(None);
        }
        call(|| v).map(Some)
    }

    /// the system resolver: the addresses of a host name (getaddrinfo; port 0, a link-local IPv6
    /// address with its zone: a name under .local often has one)
    pub fn resolve_system(host: &str) -> NetResult<alloc::vec::Vec<super::SocketAddr>> {
        let mut z = host.as_bytes().to_vec();
        z.push(0);
        let hints = AddrInfo { flags: 0, family: 0, socktype: 1, protocol: 6, addrlen: 0, canonname: core::ptr::null_mut(),
                               addr: core::ptr::null(), next: core::ptr::null_mut() };
        let mut res: *mut AddrInfo = core::ptr::null_mut();
        // SAFETY: a NUL-terminated name and valid hints; the result list is freed below.
        let r = unsafe { getaddrinfo(z.as_ptr().cast(), core::ptr::null(), &hints, &mut res) };
        if r != 0 {
            return Err(NetError::new(NetErrorKind::NotFound, r));
        }
        let mut out = alloc::vec::Vec::new();
        let mut p = res;
        while !p.is_null() {
            // SAFETY: p walks the list getaddrinfo returned.
            let ai = unsafe { &*p };
            if !ai.addr.is_null() && ai.addrlen >= 8 {
                // SAFETY: ai.addr points to ai.addrlen bytes.
                let raw = unsafe { core::slice::from_raw_parts(ai.addr, ai.addrlen as usize) };
                if let Some(a) = super::decode_sockaddr(raw) {
                    let a = super::SocketAddr::with_scope(a.ip, 0, a.scope);
                    if !out.contains(&a) {
                        out.push(a);
                    }
                }
            }
            p = ai.next;
        }
        // SAFETY: the list from getaddrinfo, freed once.
        unsafe { freeaddrinfo(res) };
        Ok(out)
    }
}

// Apple's sockaddr: sa_len, sa_family (one byte each), then the same fields as Linux and Windows
#[cfg(target_vendor = "apple")]
fn encode_sockaddr(a: &SocketAddr) -> Vec<u8> {
    let mut b = match a.ip {
        IpAddr::V4(ip) => {
            let mut b = alloc::vec![0u8; 16];
            b[4..8].copy_from_slice(&ip);
            b
        }
        IpAddr::V6(ip) => {
            let mut b = alloc::vec![0u8; 28];
            b[8..24].copy_from_slice(&ip);
            b[24..28].copy_from_slice(&a.scope.to_ne_bytes()); // sin6_scope_id
            b
        }
    };
    b[0] = b.len() as u8;
    b[1] = family(a) as u8;
    b[2..4].copy_from_slice(&a.port.to_be_bytes());
    b
}

#[cfg(target_vendor = "apple")]
fn decode_sockaddr(b: &[u8]) -> Option<SocketAddr> {
    if b.len() < 8 {
        return None;
    }
    let port = u16::from_be_bytes([b[2], b[3]]);
    match b[1] as i32 {
        sys::AF_INET => Some(SocketAddr::new(IpAddr::V4([b[4], b[5], b[6], b[7]]), port)),
        sys::AF_INET6 if b.len() >= 24 => {
            let mut ip = [0u8; 16];
            ip.copy_from_slice(&b[8..24]);
            let mut scope = if b.len() >= 28 { u32::from_ne_bytes([b[24], b[25], b[26], b[27]]) } else { 0 };
            // the kernel's link-local addresses may carry the interface in their second word (KAME)
            if ip[0] == 0xfe && ip[1] & 0xc0 == 0x80 && (ip[2] | ip[3]) != 0 {
                if scope == 0 {
                    scope = u16::from_be_bytes([ip[2], ip[3]]) as u32;
                }
                (ip[2], ip[3]) = (0, 0);
            }
            Some(SocketAddr::with_scope(IpAddr::V6(ip), port, scope))
        }
        _ => None,
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "android"))]
fn encode_sockaddr(a: &SocketAddr) -> Vec<u8> {
    match a.ip {
        IpAddr::V4(ip) => {
            let mut b = alloc::vec![0u8; 16];
            b[..2].copy_from_slice(&(sys::AF_INET as u16).to_ne_bytes());
            b[2..4].copy_from_slice(&a.port.to_be_bytes());
            b[4..8].copy_from_slice(&ip);
            b
        }
        IpAddr::V6(ip) => {
            let mut b = alloc::vec![0u8; 28];
            b[..2].copy_from_slice(&(sys::AF_INET6 as u16).to_ne_bytes());
            b[2..4].copy_from_slice(&a.port.to_be_bytes());
            b[8..24].copy_from_slice(&ip);
            b[24..28].copy_from_slice(&a.scope.to_ne_bytes()); // sin6_scope_id
            b
        }
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "android"))]
fn decode_sockaddr(b: &[u8]) -> Option<SocketAddr> {
    if b.len() < 8 {
        return None;
    }
    let fam = u16::from_ne_bytes([b[0], b[1]]) as i32;
    let port = u16::from_be_bytes([b[2], b[3]]);
    if fam == sys::AF_INET {
        Some(SocketAddr::new(IpAddr::V4([b[4], b[5], b[6], b[7]]), port))
    } else if fam == sys::AF_INET6 && b.len() >= 24 {
        let mut ip = [0u8; 16];
        ip.copy_from_slice(&b[8..24]);
        let scope = if b.len() >= 28 { u32::from_ne_bytes([b[24], b[25], b[26], b[27]]) } else { 0 };
        Some(SocketAddr::with_scope(IpAddr::V6(ip), port, scope))
    } else {
        None
    }
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
fn family(a: &SocketAddr) -> i32 {
    if matches!(a.ip, IpAddr::V4(_)) { sys::AF_INET } else { sys::AF_INET6 }
}

/// an owned socket
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
struct Sock(sys::Raw);

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
impl Drop for Sock {
    fn drop(&mut self) {
        sys::close(self.0);
    }
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
impl Sock {
    /// wait until readable (or closed) -> false on timeout (0: what is there now); ms None: no wait at
    /// all
    fn wait(&self, events: i16, ms: Option<u32>) -> NetResult<bool> {
        match ms {
            Some(ms) => self.poll_until(events, Some(crate::time_us() + u64::from(ms) * 1000)),
            None => Ok(true),
        }
    }

    /// wait for `events` until `end` (time_us; None: no end) -> false once it passed
    fn wait_until(&self, events: i16, end: Option<u64>) -> NetResult<bool> {
        if passed(end) {
            return Ok(false);
        }
        self.poll_until(events, end)
    }

    /// polls, at least once, until `end` (time_us): the milliseconds the system waits are rounded up (a
    /// rest of less than one is a wait too), and a poll a signal interrupted goes on with what is left
    fn poll_until(&self, events: i16, end: Option<u64>) -> NetResult<bool> {
        let mut fds = [sys::PollFd { fd: self.0 as _, events, revents: 0 }];
        loop {
            let ms = end.map_or(-1, |end| end.saturating_sub(crate::time_us()).div_ceil(1000).min(i32::MAX as u64) as i32);
            if let Some(n) = sys::poll(&mut fds, ms)? {
                return Ok(n > 0);
            }
            // (interrupted with the time over: what is there now came too late, and no more signals are waited out)
            if passed(end) {
                return Ok(false);
            }
        }
    }

    fn name(&self, peer: bool) -> NetResult<SocketAddr> {
        let mut buf = [0u8; 128];
        let mut len = 128i32;
        sys::name(self.0, peer, &mut buf, &mut len)?;
        decode_sockaddr(&buf[..len.max(0) as usize]).ok_or(NetError::new(NetErrorKind::Other, 0))
    }
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
fn ms_opt(v: u32) -> Option<u32> {
    if v == 0 { None } else { Some(v) }
}

// ------------------------------------------------------------------ TCP

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub struct TcpListener {
    s: Sock,
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
impl TcpListener {
    /// listen on an address (port 0: any free port, see local_addr)
    pub fn bind(addr: &SocketAddr) -> NetResult<TcpListener> {
        if !crate::policy::net_listen_allowed(addr) {
            return Err(denied());
        }
        let s = Sock(sys::socket(family(addr), 1, 6)?);
        let _ = sys::set_opt(s.0, sys::SOL_SOCKET, sys::SO_REUSEADDR, 1);
        if matches!(addr.ip, IpAddr::V6(_)) {
            let _ = sys::set_opt(s.0, sys::IPPROTO_IPV6, sys::IPV6_V6ONLY, 1);
        }
        sys::bind_to(s.0, &encode_sockaddr(addr))?;
        sys::listen_on(s.0, 512)?;
        Ok(TcpListener { s })
    }

    pub fn local_addr(&self) -> NetResult<SocketAddr> {
        self.s.name(false)
    }

    /// the next connection (blocks)
    pub fn accept(&self) -> NetResult<(TcpStream, SocketAddr)> {
        let mut buf = [0u8; 128];
        let mut len = 128i32;
        let c = sys::accept_one(self.s.0, &mut buf, &mut len)?;
        let peer = decode_sockaddr(&buf[..len.max(0) as usize]).unwrap_or(SocketAddr::new(IpAddr::UNSPECIFIED_V4, 0));
        Ok((TcpStream::from_raw(c), peer))
    }

    /// the next connection within `ms` milliseconds (None: none came)
    pub fn accept_timeout(&self, ms: u32) -> NetResult<Option<(TcpStream, SocketAddr)>> {
        if !self.s.wait(sys::POLLIN, Some(ms))? {
            return Ok(None);
        }
        self.accept().map(Some)
    }
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub struct TcpStream {
    s: Sock,
    read_ms: AtomicU32,
    write_ms: AtomicU32,
    /// set_write_deadline (time_us; 0: none)
    write_by: AtomicU64,
    #[cfg(any(windows, target_vendor = "apple"))]
    sends: SendGate,
}

/// (Windows, Apple) a stream's sends one at a time.  A write with a timeout makes the socket
/// non-blocking for its send (sys::send_now), and the mode is the socket's, not the call's: a send
/// beside it would find the socket non-blocking (one without a timeout would fail with a
/// would-block) or turn it back to blocking under it (that one could then wait past its timeout).
/// So every send holds the gate, a blocking one for as long as it blocks; a write with a timeout
/// waits for it only until its own end.  (Linux and Android: MSG_DONTWAIT is the call's, the socket
/// stays blocking, no gate; it is built there for send_gate_check only)
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
#[derive(Default)]
struct SendGate {
    /// (a send holds the gate, the sends waiting for it)
    state: crate::sync::Mutex<(bool, u32)>,
    free: crate::sync::Condvar,
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
impl SendGate {
    /// f with the gate held, waited for until `end` at most (time_us; None: as long as it takes)
    /// -> None when `end` passed first
    fn hold<R>(&self, end: Option<u64>, f: impl FnOnce() -> R) -> Option<R> {
        let mut st = self.state.lock();
        while st.0 {
            let left = match end {
                None => None,
                Some(end) => match end.saturating_sub(crate::time_us()) {
                    0 => return None,
                    left => Some(left.div_ceil(1000).min(u64::from(u32::MAX)) as u32),
                },
            };
            st.1 += 1;
            st = self.free.wait_timeout(st, left).0;
            st.1 -= 1;
            // the end passed while it waited: TimedOut, even when the gate came free meanwhile (as a
            // poll that timed out); the wake-up it may have taken goes on to another waiting send
            if passed(end) {
                let pass = !st.0 && st.1 > 0;
                drop(st);
                if pass {
                    self.free.notify_one();
                }
                return None;
            }
        }
        st.0 = true;
        drop(st);
        let r = f();
        let mut st = self.state.lock();
        st.0 = false;
        // (a wake-up only for a waiting send: none is the rule, and it costs a system call)
        let waiting = st.1 > 0;
        drop(st);
        if waiting {
            self.free.notify_one();
        }
        Some(r)
    }
}

/// (coretest) SendGate's end: a send held, one waiting with an end and one without; the lock is
/// held past that end while the gate comes free, so the first wakes to a free gate after its end.
/// -> (the one with the end ran, the one without ran); right: (false, true).  None: the two did
/// not come to wait in time.  Not API
#[doc(hidden)]
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub fn send_gate_check() -> Option<(bool, bool)> {
    use alloc::boxed::Box;
    use alloc::sync::Arc;
    let gate = Arc::new(SendGate::default());
    gate.state.lock().0 = true;
    let ran = Arc::new(AtomicU32::new(0));
    let end = crate::time_us() + 300_000;
    let (g, r) = (gate.clone(), ran.clone());
    let timed = crate::thread_spawn(0, Box::new(move || {
        let _ = g.hold(Some(end), || r.fetch_or(1, Ordering::Relaxed));
    }));
    let (g, r) = (gate.clone(), ran.clone());
    let untimed = crate::thread_spawn(0, Box::new(move || {
        let _ = g.hold(None, || r.fetch_or(2, Ordering::Relaxed));
    }));
    let mut both = false;
    for _ in 0..200 {
        if gate.state.lock().1 == 2 {
            both = true;
            break;
        }
        crate::sleep_ms(1);
    }
    let mut st = gate.state.lock();
    while both && crate::time_us() < end + 50_000 {
        crate::sleep_ms(5);
    }
    st.0 = false;
    let waiting = st.1 > 0;
    drop(st);
    if waiting {
        gate.free.notify_one();
    }
    for h in [timed, untimed].into_iter().flatten() {
        h.join();
    }
    let r = ran.load(Ordering::Relaxed);
    both.then_some((r & 1 != 0, r & 2 != 0))
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
impl TcpStream {
    fn from_raw(s: sys::Raw) -> TcpStream {
        TcpStream {
            s: Sock(s),
            read_ms: AtomicU32::new(0),
            write_ms: AtomicU32::new(0),
            write_by: AtomicU64::new(0),
            #[cfg(any(windows, target_vendor = "apple"))]
            sends: SendGate::default(),
        }
    }

    /// f as the stream's only send (SendGate; Linux and Android need none) -> None when `end`
    /// passed while another send held the socket
    fn sending<R>(&self, end: Option<u64>, f: impl FnOnce() -> R) -> Option<R> {
        #[cfg(any(windows, target_vendor = "apple"))]
        {
            self.sends.hold(end, f)
        }
        #[cfg(not(any(windows, target_vendor = "apple")))]
        {
            let _ = end;
            Some(f())
        }
    }

    /// connect within `timeout_ms` (0: the system's own timeout)
    pub fn connect(addr: &SocketAddr, timeout_ms: u32) -> NetResult<TcpStream> {
        if !crate::policy::net_connect_allowed(addr) {
            return Err(denied());
        }
        let s = Sock(sys::socket(family(addr), 1, 6)?);
        let sa = encode_sockaddr(addr);
        if timeout_ms == 0 {
            sys::connect_to(s.0, &sa)?;
        } else {
            sys::set_nonblocking(s.0, true)?;
            if let Err(e) = sys::connect_to(s.0, &sa) {
                if !sys::would_block(&e) {
                    return Err(e);
                }
                if !s.wait(sys::POLLOUT, Some(timeout_ms))? {
                    return Err(timed_out());
                }
                let code = sys::get_opt(s.0, sys::SOL_SOCKET, sys::SO_ERROR);
                if code != 0 {
                    return Err(NetError::new(sys::kind(code), code));
                }
            }
            sys::set_nonblocking(s.0, false)?;
        }
        let raw = s.0;
        core::mem::forget(s);
        Ok(TcpStream::from_raw(raw))
    }

    /// connect to the first reachable of several addresses
    pub fn connect_any(addrs: &[SocketAddr], timeout_ms: u32) -> NetResult<TcpStream> {
        let mut last = NetError::new(NetErrorKind::NotFound, 0);
        for a in addrs {
            match TcpStream::connect(a, timeout_ms) {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// read timeout in ms for every read (None: block)
    pub fn set_read_timeout(&self, ms: Option<u32>) {
        self.read_ms.store(ms.unwrap_or(0), Ordering::Relaxed);
    }

    /// write timeout in ms (None: block): how long a write waits for room in the send buffer.  It
    /// bounds each wait, not the whole write: a write takes what fits and returns that count, so
    /// write_all waits anew after each part -- a slow peer that keeps reading gets everything, one
    /// that stops reading ends it with TimedOut
    pub fn set_write_timeout(&self, ms: Option<u32>) {
        self.write_ms.store(ms.unwrap_or(0), Ordering::Relaxed);
    }

    /// when every write has ended (time_us; None: no such end), beside the write timeout: a write that
    /// waits for room ends there with TimedOut, and past it none begins -- so write_all keeps to it as
    /// a whole, however steadily a slow peer reads.  write, write_all and write_now keep to it;
    /// write_all_by has a deadline of its own in its place (None: none, whatever this one is)
    pub fn set_write_deadline(&self, by: Option<u64>) {
        self.write_by.store(by.map_or(0, |b| b.max(1)), Ordering::Relaxed);
    }

    /// set_write_deadline's as it is now
    pub fn write_deadline(&self) -> Option<u64> {
        Some(self.write_by.load(Ordering::Relaxed)).filter(|&by| by != 0)
    }

    pub fn set_nodelay(&self, on: bool) -> NetResult<()> {
        sys::set_opt(self.s.0, 6, 1, on as i32)
    }

    pub fn set_keepalive(&self, on: bool) -> NetResult<()> {
        sys::set_opt(self.s.0, sys::SOL_SOCKET, sys::SO_KEEPALIVE, on as i32)
    }

    /// the user id of the process at the other end of a Unix socket, as the kernel recorded it
    /// when it connected or listened (Linux SO_PEERCRED, macOS getpeereid): not what the socket
    /// file's owner claims.  Unix sockets only (TCP has no meaningful answer); None on Windows
    pub fn peer_uid(&self) -> Option<u32> {
        sys::peer_uid(self.s.0)
    }

    /// up to buf.len() bytes; Ok(0) = the peer closed its side
    pub fn read(&self, buf: &mut [u8]) -> NetResult<usize> {
        let ms = self.read_ms.load(Ordering::Relaxed);
        let end = (ms != 0).then(|| crate::time_us() + u64::from(ms) * 1000);
        // with a timeout wait first; without one the recv blocks
        let mut ready = ms == 0 || self.s.wait_until(sys::POLLIN, end)?;
        loop {
            if !ready {
                return Err(timed_out());
            }
            match sys::recv_into(self.s.0, buf) {
                // (Windows, Apple) a write with a timeout makes the socket non-blocking for its send
                // (sys::send_now): a recv that began then may find nothing yet -- wait as it would have
                Err(e) if sys::would_block(&e) => ready = self.s.wait_until(sys::POLLIN, end)?,
                r => return r,
            }
        }
    }

    /// exactly buf.len() bytes (NetErrorKind::Eof if the peer closes first)
    pub fn read_exact(&self, buf: &mut [u8]) -> NetResult<()> {
        let mut done = 0;
        while done < buf.len() {
            let n = self.read(&mut buf[done..])?;
            if n == 0 {
                return Err(NetError::new(NetErrorKind::Eof, 0));
            }
            done += n;
        }
        Ok(())
    }

    /// up to buf.len() bytes.  Without a write timeout the send blocks until the socket took all of
    /// buf; with one (set_write_timeout), or a deadline (set_write_deadline), it takes what fits once
    /// there is room within them -- perhaps a part -- and never waits longer (TimedOut when no room
    /// came), also beside other threads' writes on the same stream
    pub fn write(&self, buf: &[u8]) -> NetResult<usize> {
        self.write_until(buf, self.write_deadline())
    }

    /// write with the end `by` (None: none)
    fn write_until(&self, buf: &[u8], by: Option<u64>) -> NetResult<usize> {
        let ms = self.write_ms.load(Ordering::Relaxed);
        if passed(by) {
            return Err(timed_out());
        }
        if ms == 0 && by.is_none() {
            return self.sending(None, || sys::send_from(self.s.0, buf)).unwrap_or_else(|| Err(timed_out()));
        }
        // a blocking send of more than the free room would wait until the peer took the rest,
        // however long: only what the socket takes now, and back to the poll when that is nothing
        let end = [(ms != 0).then(|| crate::time_us() + u64::from(ms) * 1000), by].into_iter().flatten().min();
        let mut missed = 0u32;
        loop {
            if !self.s.wait_until(sys::POLLOUT, end)? {
                return Err(timed_out());
            }
            // (the deadline once more with the socket this write's: it may have passed since the poll)
            let Some(r) = self.sending(end, || if passed(by) { Err(timed_out()) } else { sys::send_now(self.s.0, buf) }) else {
                return Err(timed_out());
            };
            match r {
                // writable to poll, yet no room for this send: another writer took it (wait with
                // the others again, not after them), or again and again (memory pressure): no
                // busy loop until the end
                Err(e) if sys::would_block(&e) => {
                    missed += 1;
                    if missed < 8 { crate::thread_yield() } else { crate::sleep_ms(1) }
                }
                r => return r,
            }
        }
    }

    pub fn write_all(&self, buf: &[u8]) -> NetResult<()> {
        self.write_all_by(buf, self.write_deadline())
    }

    /// write_all with a deadline of its own (time_us; None: none) in place of set_write_deadline's: another
    /// thread that sets or takes off that one meanwhile changes the writes after this one alone
    pub fn write_all_by(&self, mut buf: &[u8], by: Option<u64>) -> NetResult<()> {
        while !buf.is_empty() {
            let n = self.write_until(buf, by)?;
            if n == 0 {
                return Err(NetError::new(NetErrorKind::Reset, 0));
            }
            buf = &buf[n..];
        }
        Ok(())
    }

    /// whether data (or the end) is waiting, within `ms`
    pub fn wait_readable(&self, ms: u32) -> NetResult<bool> {
        self.s.wait(sys::POLLIN, Some(ms))
    }

    /// as much of buf as the send buffer takes at once -> how much that is, 0 for nothing: it never waits,
    /// whatever the write timeout is (0 as well while another thread's blocking write holds the socket,
    /// and past set_write_deadline's end)
    pub fn write_now(&self, buf: &[u8]) -> NetResult<usize> {
        if passed(self.write_deadline()) {
            return Ok(0);
        }
        match self.sending(Some(crate::time_us()), || sys::send_now(self.s.0, buf)) {
            Some(Err(e)) if sys::would_block(&e) => Ok(0),
            Some(r) => r,
            None => Ok(0),
        }
    }

    /// no more writes from this side (the peer reads the end)
    pub fn shutdown_write(&self) -> NetResult<()> {
        sys::shut(self.s.0, sys::SHUT_WR)
    }

    pub fn peer_addr(&self) -> NetResult<SocketAddr> {
        self.s.name(true)
    }

    pub fn local_addr(&self) -> NetResult<SocketAddr> {
        self.s.name(false)
    }
}

// ------------------------------------------------------------------ UDP

/// an answer's address in an [`AnswerSet`]: the IPv6 form of the address (IPv4 as ::ffff:a.b.c.d, so either spelling
/// matches), the port and the IPv6 zone
type PeerKey = ([u8; 16], u16, u32);

fn peer_key(a: &SocketAddr) -> PeerKey {
    let ip = match a.ip {
        IpAddr::V4(v) => [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, v[0], v[1], v[2], v[3]],
        IpAddr::V6(v) => v,
    };
    (ip, a.port, a.scope)
}

/// (permissions) the peers a UDP socket that `net.listen` allows may answer without a `net.connect` rule: the
/// addresses it received a datagram from in the last [`AnswerSet::KEEP_MS`] (a datagram renews its address; sending
/// to it does not).  At most [`AnswerSet::MAX`] of them: two generations of `MAX / 2`, a full one becomes the old one
/// and the old one goes (so does a generation older than `KEEP_MS`).  Source addresses are not proven: whoever can
/// forge one can open the way to that address for this socket -- as any UDP server answers whoever writes -- but not
/// grow the set past `MAX`; a flood of forged addresses pushes older ones out, and their peers are answered again
/// after their next datagram.  `UdpSocket` keeps one when a manifest restricts the process ([`UdpSocket::bind`]);
/// the times are the caller's (ms of a monotonic clock), so tests drive it directly.
pub struct AnswerSet {
    cur: alloc::collections::BTreeMap<PeerKey, u64>,
    old: alloc::collections::BTreeMap<PeerKey, u64>,
    since_ms: u64,
}

impl AnswerSet {
    /// the most addresses kept (two generations of half)
    pub const MAX: usize = 1024;
    /// how long an address may be answered after its last datagram (ms)
    pub const KEEP_MS: u64 = 60_000;

    pub fn new(now_ms: u64) -> AnswerSet {
        AnswerSet { cur: alloc::collections::BTreeMap::new(), old: alloc::collections::BTreeMap::new(), since_ms: now_ms }
    }

    // a generation as old as KEEP_MS becomes the old one: every entry of the old one has expired by then
    fn age(&mut self, now_ms: u64) {
        if now_ms.saturating_sub(self.since_ms) >= Self::KEEP_MS {
            self.old = core::mem::take(&mut self.cur);
            self.since_ms = now_ms;
        }
    }

    /// a datagram came from `from` (a port of 0 or an unspecified address is no peer)
    pub fn heard(&mut self, from: &SocketAddr, now_ms: u64) {
        if from.port == 0 || from.ip.is_unspecified() {
            return;
        }
        self.age(now_ms);
        let k = peer_key(from);
        if let Some(t) = self.cur.get_mut(&k) {
            *t = now_ms;
            return;
        }
        if self.cur.len() >= Self::MAX / 2 {
            self.old = core::mem::take(&mut self.cur);
            self.since_ms = now_ms;
        }
        self.cur.insert(k, now_ms);
    }

    /// whether `to` sent a datagram within KEEP_MS (and is still kept)
    pub fn may_answer(&mut self, to: &SocketAddr, now_ms: u64) -> bool {
        self.age(now_ms);
        let k = peer_key(to);
        self.cur.get(&k).or_else(|| self.old.get(&k)).is_some_and(|&t| now_ms.saturating_sub(t) < Self::KEEP_MS)
    }

    /// the addresses kept now (expired ones included until their generation goes)
    pub fn len(&self) -> usize {
        self.cur.len() + self.old.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub struct UdpSocket {
    s: Sock,
    /// the address it was bound to (a plugin's scope checks its own net.listen against it)
    bound: SocketAddr,
    /// the peers it heard from: kept for a socket net.listen allows (and for an mDNS socket net.mdns allows), in a
    /// process a manifest (or a plugin's scope) restricts -- without one every datagram may go anyway
    answers: Option<crate::sync::Mutex<AnswerSet>>,
    /// net.listen allows the socket's address: it may answer its peers with any datagram (AnswerSet); an mDNS socket
    /// that net.mdns alone allows answers them only with mDNS responses (send_to)
    listen: bool,
}

/// `end` (time_us; None: none) is over
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
fn passed(end: Option<u64>) -> bool {
    end.is_some_and(|end| crate::time_us() >= end)
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
fn now_ms() -> u64 {
    crate::time_us() / 1000
}

/// room for a received datagram's control messages, aligned as their headers want
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
#[repr(C, align(8))]
struct Control([u8; 256]);

/// the interface index in a received datagram's control messages: struct in_pktinfo's
/// (IPPROTO_IP) or struct in6_pktinfo's (IPPROTO_IPV6); None when neither came or it is 0
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
fn pktinfo_index(ctl: &[u8]) -> Option<u32> {
    let (lw, al) = (sys::CMSG_LEN, sys::CMSG_ALIGN);
    // the header: cmsg_len, cmsg_level, cmsg_type; the data after it, aligned
    let hdr = (lw + 8).next_multiple_of(al);
    let word = |b: &[u8], at: usize| b.get(at..at + 4).map(|x| u32::from_ne_bytes([x[0], x[1], x[2], x[3]]));
    let mut at = 0;
    while ctl.len().saturating_sub(at) >= hdr {
        let c = &ctl[at..];
        let len = if lw == 8 { u64::from_ne_bytes(c.get(..8)?.try_into().ok()?) as usize } else { word(c, 0)? as usize };
        if len < hdr || len > c.len() {
            return None;
        }
        let (level, ty) = (word(c, lw)? as i32, word(c, lw + 4)? as i32);
        let index_at = if level == sys::IPPROTO_IP && ty == sys::PKTINFO_V4.0 {
            Some(sys::PKTINFO_V4.1)
        } else if level == sys::IPPROTO_IPV6 && sys::PKTINFO_V6.contains(&ty) {
            Some(16)
        } else {
            None
        };
        if let Some(i) = index_at.filter(|i| hdr + i + 4 <= len).and_then(|i| word(c, hdr + i)) {
            if i != 0 {
                return Some(i);
            }
        }
        at += len.next_multiple_of(al);
    }
    None
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
impl UdpSocket {
    /// a socket on addr; a fixed port needs net.listen, port 0 (a client's) does not.  A socket whose address
    /// net.listen allows (a fixed port through the check, port 0 when a rule covers it: checked quietly) may answer
    /// the addresses it receives datagrams from without a net.connect rule (an [`AnswerSet`] per socket).  A
    /// client's IPv6 socket (the unspecified address, port 0) is dual-stack on every target, as Linux and Apple
    /// make it by default: it reaches IPv4 addresses too (IPv4-mapped), Windows' too
    pub fn bind(addr: &SocketAddr) -> NetResult<UdpSocket> {
        let listen = if addr.port != 0 {
            if !crate::policy::net_listen_allowed(addr) {
                return Err(denied());
            }
            true
        } else {
            crate::policy::net_listen_granted(addr)
        };
        let s = Sock(sys::socket(family(addr), 2, 17)?);
        // a socket that cannot be made dual-stack is an error, not an IPv6-only one in its place
        if addr.port == 0 && addr.ip == IpAddr::V6([0; 16]) {
            sys::set_opt(s.0, sys::IPPROTO_IPV6, sys::IPV6_V6ONLY, 0)?;
        }
        sys::bind_to(s.0, &encode_sockaddr(addr))?;
        let answers = (listen && crate::policy::net_restricted()).then(|| crate::sync::Mutex::new(AnswerSet::new(now_ms())));
        Ok(UdpSocket { s, bound: *addr, answers, listen })
    }

    /// a socket on addr that shares its port with other sockets and programs (SO_REUSEADDR; on Apple SO_REUSEPORT
    /// too), as a multicast group's well-known port needs (mDNS 5353, which Avahi or mDNSResponder and other programs
    /// hold as well); an IPv6 address gives an IPv6-only socket.  Permissions as bind; the mDNS port is net.mdns's
    /// (or net.listen's)
    pub fn bind_shared(addr: &SocketAddr) -> NetResult<UdpSocket> {
        // (listen: net.listen allows it, the general UDP answers; peers: its senders are kept)
        let (listen, peers) = if addr.port == MDNS_PORT {
            let by_listen = crate::policy::net_listen_granted(addr);
            if !by_listen && !crate::policy::net_mdns_allowed(crate::policy::MDNS_QUERY) {
                return Err(denied());
            }
            (by_listen, true)
        } else if addr.port != 0 {
            if !crate::policy::net_listen_allowed(addr) {
                return Err(denied());
            }
            (true, true)
        } else {
            let l = crate::policy::net_listen_granted(addr);
            (l, l)
        };
        let s = Sock(sys::socket(family(addr), 2, 17)?);
        for o in sys::SHARE {
            sys::set_opt(s.0, sys::SOL_SOCKET, *o, 1)?;
        }
        if matches!(addr.ip, IpAddr::V6(_)) {
            sys::set_opt(s.0, sys::IPPROTO_IPV6, sys::IPV6_V6ONLY, 1)?;
        }
        sys::bind_to(s.0, &encode_sockaddr(addr))?;
        let answers = (peers && crate::policy::net_restricted()).then(|| crate::sync::Mutex::new(AnswerSet::new(now_ms())));
        Ok(UdpSocket { s, bound: *addr, answers, listen })
    }

    /// one datagram to `to`: an answer to an address this socket heard from (see bind), else net.connect decides.
    /// mDNS is net.mdns's: a query (QR clear) to an mDNS group needs `query`, a response (QR set) to one, or from
    /// the mDNS port to an address it heard from, `announce`
    pub fn send_to(&self, buf: &[u8], to: &SocketAddr) -> NetResult<usize> {
        let response = buf.len() > 2 && buf[2] & 0x80 != 0;
        let mdns = is_mdns_group(to) || (self.bound.port == MDNS_PORT && response && self.heard(to));
        if mdns {
            let what = if response { crate::policy::MDNS_ANNOUNCE } else { crate::policy::MDNS_QUERY };
            if !crate::policy::net_mdns_allowed(what) {
                return Err(denied());
            }
        } else if !self.answers_to(to) && !crate::policy::net_connect_allowed(to) {
            return Err(denied());
        }
        sys::send_to(self.s.0, buf, &encode_sockaddr(to))
    }

    // whether this socket received a datagram from `to` lately: only with its AnswerSet as proof (a socket of a
    // process without a manifest keeps none, and its datagrams go by net.connect, which allows them there -- also
    // when a plugin's scope uses the socket later)
    fn heard(&self, to: &SocketAddr) -> bool {
        self.answers.as_ref().is_some_and(|set| set.lock().may_answer(to, now_ms()))
    }

    /// join a multicast group on an interface (IPv4 by its first address, IPv6 by its index)
    pub fn join_multicast(&self, group: &IpAddr, iface: &Interface) -> NetResult<()> {
        self.membership(group, iface, true)
    }

    /// leave a multicast group joined on an interface
    pub fn leave_multicast(&self, group: &IpAddr, iface: &Interface) -> NetResult<()> {
        self.membership(group, iface, false)
    }

    fn membership(&self, group: &IpAddr, iface: &Interface, join: bool) -> NetResult<()> {
        match group {
            IpAddr::V4(g) => {
                let local = iface.ipv4().ok_or(NetError::new(NetErrorKind::Other, 0))?;
                let mut m = [0u8; 8];
                m[..4].copy_from_slice(g);
                m[4..].copy_from_slice(&local);
                sys::set_opt_bytes(self.s.0, sys::IPPROTO_IP, if join { sys::IP_ADD_MEMBERSHIP } else { sys::IP_DROP_MEMBERSHIP }, &m)
            }
            IpAddr::V6(g) => {
                let mut m = [0u8; 20];
                m[..16].copy_from_slice(g);
                m[16..].copy_from_slice(&iface.index.to_ne_bytes());
                sys::set_opt_bytes(self.s.0, sys::IPPROTO_IPV6, if join { sys::IPV6_JOIN_GROUP } else { sys::IPV6_LEAVE_GROUP }, &m)
            }
        }
    }

    /// the interface the socket's multicast datagrams leave by
    pub fn set_multicast_interface(&self, iface: &Interface) -> NetResult<()> {
        if matches!(self.bound.ip, IpAddr::V6(_)) {
            sys::set_opt(self.s.0, sys::IPPROTO_IPV6, sys::IPV6_MULTICAST_IF, iface.index as i32)
        } else {
            let local = iface.ipv4().ok_or(NetError::new(NetErrorKind::Other, 0))?;
            sys::set_opt(self.s.0, sys::IPPROTO_IP, sys::IP_MULTICAST_IF, i32::from_ne_bytes(local))
        }
    }

    /// the IPv4 TTL / IPv6 hop limit of its multicast datagrams (mDNS sends 255, RFC 6762 11)
    pub fn set_multicast_hops(&self, hops: u8) -> NetResult<()> {
        if matches!(self.bound.ip, IpAddr::V6(_)) {
            sys::set_opt(self.s.0, sys::IPPROTO_IPV6, sys::IPV6_MULTICAST_HOPS, hops as i32)
        } else {
            sys::set_opt(self.s.0, sys::IPPROTO_IP, sys::IP_MULTICAST_TTL, hops as i32)
        }
    }

    /// whether its multicast datagrams come back to this host's own sockets of the group
    pub fn set_multicast_loop(&self, on: bool) -> NetResult<()> {
        if matches!(self.bound.ip, IpAddr::V6(_)) {
            sys::set_opt(self.s.0, sys::IPPROTO_IPV6, sys::IPV6_MULTICAST_LOOP, on as i32)
        } else {
            sys::set_opt(self.s.0, sys::IPPROTO_IP, sys::IP_MULTICAST_LOOP, on as i32)
        }
    }

    /// one datagram within `timeout_ms` (0: block)
    pub fn recv_from(&self, buf: &mut [u8], timeout_ms: u32) -> NetResult<(usize, SocketAddr)> {
        if !self.s.wait(sys::POLLIN, ms_opt(timeout_ms))? {
            return Err(timed_out());
        }
        let mut from = [0u8; 128];
        let mut len = 128i32;
        let n = sys::recv_from(self.s.0, buf, &mut from, &mut len)?;
        Ok((n, self.sender(&from, len)))
    }

    /// whether its datagrams carry the interface they came in by, for recv_from_on: IP_PKTINFO,
    /// on an IPv6 socket IPV6_RECVPKTINFO (and IP_PKTINFO where the socket takes IPv4 as well)
    pub fn set_recv_interface(&self, on: bool) -> NetResult<()> {
        if matches!(self.bound.ip, IpAddr::V6(_)) {
            sys::set_opt(self.s.0, sys::IPPROTO_IPV6, sys::IPV6_RECVPKTINFO, on as i32)?;
            // a dual-stack socket's IPv4 datagrams (an IPv6-only socket refuses it or ignores it)
            let _ = sys::set_opt(self.s.0, sys::IPPROTO_IP, sys::IP_PKTINFO, on as i32);
            Ok(())
        } else {
            sys::set_opt(self.s.0, sys::IPPROTO_IP, sys::IP_PKTINFO, on as i32)
        }
    }

    /// one datagram within `timeout_ms` (0: block) with the index of the interface it came in by:
    /// Some after set_recv_interface(true) when the system says (recvmsg, WSARecvMsg), else None.
    /// As recv_from otherwise (its sender kept for answers the same way)
    pub fn recv_from_on(&self, buf: &mut [u8], timeout_ms: u32) -> NetResult<(usize, SocketAddr, Option<u32>)> {
        if !self.s.wait(sys::POLLIN, ms_opt(timeout_ms))? {
            return Err(timed_out());
        }
        let mut from = [0u8; 128];
        let mut len = 128i32;
        let mut ctl = Control([0; 256]);
        let (n, clen) = sys::recv_msg(self.s.0, buf, &mut from, &mut len, &mut ctl.0)?;
        Ok((n, self.sender(&from, len), pktinfo_index(&ctl.0[..clen])))
    }

    // the sender of a datagram received (its sockaddr of len bytes), kept for answers (AnswerSet)
    fn sender(&self, from: &[u8; 128], len: i32) -> SocketAddr {
        let a = decode_sockaddr(&from[..(len.max(0) as usize).min(from.len())]).unwrap_or(SocketAddr::new(IpAddr::UNSPECIFIED_V4, 0));
        if let Some(set) = &self.answers {
            set.lock().heard(&a, now_ms());
        }
        a
    }

    pub fn local_addr(&self) -> NetResult<SocketAddr> {
        self.s.name(false)
    }

    /// (permissions) whether a datagram to `to` is an answer this socket may send without net.connect: it heard from
    /// `to` within AnswerSet::KEEP_MS, and inside a plugin's scope the plugin's net.listen covers the socket's address
    pub fn answers_to(&self, to: &SocketAddr) -> bool {
        self.listen && self.answers.as_ref().is_some_and(|set| set.lock().may_answer(to, now_ms())) && crate::policy::net_answer_scoped(&self.bound)
    }

    /// (permissions, tests) the addresses this socket keeps for answers; None: it keeps none (no manifest, or its
    /// address is not one net.listen allows)
    pub fn answer_peers(&self) -> Option<usize> {
        self.answers.as_ref().map(|set| set.lock().len())
    }
}

// ------------------------------------------------------------------ Unix domain sockets

/// AF_UNIX (1 on Linux, Windows, macOS and iOS)
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
const AF_UNIX: i32 = 1;

/// a connected Unix domain stream socket (the stream calls of TcpStream)
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
pub type UnixStream = TcpStream;

/// sockaddr_un of a socket path on Apple: sun_len, sun_family, sun_path of 104 bytes
#[cfg(target_vendor = "apple")]
fn unix_addr(path: &str) -> NetResult<Vec<u8>> {
    let p = path.as_bytes();
    if p.is_empty() || p.len() >= 104 || p.contains(&0) {
        return Err(NetError::new(NetErrorKind::Other, 0));
    }
    let mut b = alloc::vec![0u8; 2 + 104];
    b[0] = b.len() as u8;
    b[1] = AF_UNIX as u8;
    b[2..2 + p.len()].copy_from_slice(p);
    Ok(b)
}

/// sockaddr_un of a socket path (sun_path holds 108 bytes on both systems)
#[cfg(any(windows, target_os = "linux"))]
fn unix_addr(path: &str) -> NetResult<Vec<u8>> {
    let p = path.as_bytes();
    if p.is_empty() || p.len() >= 108 || p.contains(&0) {
        return Err(NetError::new(NetErrorKind::Other, 0));
    }
    let mut b = alloc::vec![0u8; 2 + 108];
    b[..2].copy_from_slice(&(AF_UNIX as u16).to_ne_bytes());
    b[2..2 + p.len()].copy_from_slice(p);
    Ok(b)
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
pub struct UnixListener {
    s: Sock,
    path: String,
    // the socket file's (device, file id) after the bind: the drop removes only that file
    id: Option<(u64, u64)>,
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
impl UnixListener {
    /// listen on a socket file.  A socket file left at `path` by a listener that is gone (a
    /// connection to it is refused) is removed first; anything else there -- a file, a folder,
    /// a socket that is listened on -- stays, and bind fails (AddrInUse; a folder on Windows:
    /// Other).
    pub fn bind(path: &str) -> NetResult<UnixListener> {
        if !crate::policy::fs_allowed(path, crate::policy::FS_WRITE) {
            return Err(denied());
        }
        let a = unix_addr(path)?;
        let s = Sock(sys::socket(AF_UNIX, 1, 0)?);
        if let Err(e) = sys::bind_to(s.0, &a) {
            if e.kind != NetErrorKind::AddrInUse || !remove_stale(path, &a) {
                return Err(e);
            }
            sys::bind_to(s.0, &a)?;
        }
        sys::listen_on(s.0, 64)?;
        Ok(UnixListener { s, path: String::from(path), id: crate::fs::socket_id(path) })
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn accept(&self) -> NetResult<UnixStream> {
        let mut buf = [0u8; 128];
        let mut len = 128i32;
        let c = sys::accept_one(self.s.0, &mut buf, &mut len)?;
        Ok(TcpStream::from_raw(c))
    }

    /// the next connection within `ms` milliseconds (None: none came)
    pub fn accept_timeout(&self, ms: u32) -> NetResult<Option<UnixStream>> {
        if !self.s.wait(sys::POLLIN, Some(ms))? {
            return Ok(None);
        }
        self.accept().map(Some)
    }
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
impl Drop for UnixListener {
    fn drop(&mut self) {
        // only its own socket file: a name deleted and taken again meanwhile (a file, another
        // listener's socket) stays
        if self.id.is_some() && crate::fs::socket_id(&self.path) == self.id {
            crate::delete_raw(&self.path);
        }
    }
}

// a socket file at path that nobody listens on (a connection is refused at once) -> removed
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
fn remove_stale(path: &str, a: &[u8]) -> bool {
    let Some(id) = crate::fs::socket_id(path) else { return false };
    let refused = match sys::socket(AF_UNIX, 1, 0) {
        Ok(c) => {
            let c = Sock(c);
            // without blocking: a listener with a full backlog would hold a blocking connect
            sys::set_nonblocking(c.0, true).is_ok() && sys::connect_to(c.0, a).is_err_and(|e| e.kind == NetErrorKind::Refused)
        }
        Err(_) => false,
    };
    // still the same file (not replaced meanwhile)
    refused && crate::fs::socket_id(path) == Some(id) && crate::delete_raw(path)
}

/// connect to a socket file within `timeout_ms` (0: block)
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
pub fn connect_unix(path: &str, timeout_ms: u32) -> NetResult<UnixStream> {
    if !crate::policy::fs_allowed(path, crate::policy::FS_WRITE) {
        return Err(denied());
    }
    let a = unix_addr(path)?;
    let s = Sock(sys::socket(AF_UNIX, 1, 0)?);
    if timeout_ms == 0 {
        sys::connect_to(s.0, &a)?;
    } else {
        sys::set_nonblocking(s.0, true)?;
        if let Err(e) = sys::connect_to(s.0, &a) {
            if !sys::would_block(&e) {
                return Err(e);
            }
            if !s.wait(sys::POLLOUT, Some(timeout_ms))? {
                return Err(timed_out());
            }
            let code = sys::get_opt(s.0, sys::SOL_SOCKET, sys::SO_ERROR);
            if code != 0 {
                return Err(NetError::new(sys::kind(code), code));
            }
        }
        sys::set_nonblocking(s.0, false)?;
    }
    let raw = s.0;
    core::mem::forget(s);
    Ok(TcpStream::from_raw(raw))
}

// ------------------------------------------------------------------ names

/// the addresses of a host: numeric forms, "localhost" and names under .localhost, with a final
/// dot as well (both loopback addresses, RFC 6761 6.3, as netio::dns answers them) everywhere;
/// on Windows, macOS, iOS and Android other names through the system resolver, on Linux NotFound
/// for them (no libc here: netio::dns::resolve reads /etc/hosts and asks the name servers).  The
/// addresses of a name are registered with the app's rules (policy::net_resolved), so a rule
/// for the name (app.localhost:8080) covers connections to them
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub fn resolve(host: &str, port: u16) -> NetResult<Vec<SocketAddr>> {
    let h = host.trim_start_matches('[').trim_end_matches(']');
    if let Some((ip, scope)) = ip_scope_parse(h) {
        return Ok(alloc::vec![SocketAddr::with_scope(ip, port, scope)]);
    }
    // the absolute form too (app.localhost.), as the rules compare names
    let bare = h.trim_end_matches('.');
    if bare.eq_ignore_ascii_case("localhost") || bare.to_ascii_lowercase().ends_with(".localhost") {
        let addrs = alloc::vec![SocketAddr::new(IpAddr::LOCALHOST_V4, port), SocketAddr::new(IpAddr::LOCALHOST_V6, port)];
        // no lookup to permit (nothing is asked), but a rule for the name covers its addresses
        crate::policy::net_resolved(h, &addrs);
        return Ok(addrs);
    }
    #[cfg(any(windows, target_vendor = "apple", target_os = "android"))]
    {
        // the system resolver reads the name up to a NUL: a name with control characters would
        // be checked whole but looked up shortened
        if h.bytes().any(|b| b < 0x20 || b == 0x7f) {
            return Err(NetError::new(NetErrorKind::NotFound, 0));
        }
        if !crate::policy::net_name_allowed(h) {
            return Err(denied());
        }
        let found = sys::resolve_system(h)?;
        if found.is_empty() {
            return Err(NetError::new(NetErrorKind::NotFound, 0));
        }
        // the zone stays with a link-local address: without it no connection to it
        let addrs: Vec<SocketAddr> = found.into_iter().map(|a| SocketAddr::with_scope(a.ip, port, a.scope)).collect();
        crate::policy::net_resolved(h, &addrs);
        Ok(addrs)
    }
    #[cfg(target_os = "linux")]
    {
        Err(NetError::new(NetErrorKind::NotFound, 0))
    }
}

/// the host name of this computer
#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
pub fn hostname() -> String {
    #[cfg(windows)]
    {
        crate::env("COMPUTERNAME").map(|s| s.to_lowercase()).unwrap_or_else(|| String::from("localhost"))
    }
    #[cfg(target_os = "linux")]
    {
        crate::read_file_raw("/proc/sys/kernel/hostname")
            .map(|b| String::from(String::from_utf8_lossy(&b).trim()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| String::from("localhost"))
    }
    #[cfg(any(target_vendor = "apple", target_os = "android"))]
    {
        #[cfg_attr(target_vendor = "apple", link(name = "System"))]
        #[cfg_attr(target_os = "android", link(name = "c"))]
        unsafe extern "C" {
            fn gethostname(name: *mut u8, len: usize) -> i32;
        }
        let mut buf = [0u8; 256];
        // SAFETY: buf holds 256 bytes; the name comes back NUL-terminated (or truncated).
        let ok = unsafe { gethostname(buf.as_mut_ptr(), buf.len() - 1) } == 0;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        let name = String::from(String::from_utf8_lossy(&buf[..n]).trim());
        if ok && !name.is_empty() { name } else { String::from("localhost") }
    }
}

/// "host:port" with brackets around IPv6 literals
pub fn host_port(host: &str, port: u16) -> String {
    if host.contains(':') && !host.starts_with('[') { format!("[{}]:{}", host, port) } else { format!("{}:{}", host, port) }
}

// ------------------------------------------------------------------ the browser's WebSocket (G7d)

#[cfg(target_arch = "wasm32")]
#[path = "web_net.rs"]
mod web_net;
#[cfg(target_arch = "wasm32")]
pub use web_net::*;
