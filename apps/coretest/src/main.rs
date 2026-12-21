// coretest -- self-checks of the foundation crates (datetime, crypto, compress, datastore,
// cas with its stores on servers, netfs (S3 against a test server of its own, s3srv.rs), netio incl. TLS and SSH, netpkt incl. DHCP, DNS, NTP, syslog, RIP and OSPF, base::rng,
// base::metrics, base::cmdtree, base::hashring, base::lru, agent_core::jmap, the BPDUs of netpkt::stp, ICMPv6 and Neighbor Discovery of
// netpkt::icmpv6, the address selection of netpkt::addrsel, the BGP messages of netpkt::bgp,
// TFTP and FTP of netpkt::tftp and netpkt::ftp, BER, SNMP and the MIB of netpkt::ber, snmp and
// mib, RADIUS and Telnet of netpkt::radius and netpkt::telnet): known-answer vectors, round
// trips, edge cases.
// The group mail checks netpkt::smtp, netpkt::pop3 and netpkt::imf (mailt.rs).
// The group sshcore checks netpkt::ssh and netpkt::snmpv3 (sshcoret.rs, snmpv3t.rs).
// The group eap checks netpkt::eap, the EAP parts of netpkt::eapol and netpkt::radius, crypto::eappwd
// and the crate eapm (eapt.rs), and netpkt::imap (imapt.rs).
// The group cookie checks netpkt::cookie (cookiet.rs), the group tlscore netpkt::tls and netpkt::x509
// against netio::tls (tlscoret.rs).
// The group pattern checks base::pattern: wildcards and regular expressions (patternt.rs).
// The group ini fuzzes base::ini and base::settings with a fixed seed (inifuzz.rs, U25).
// JFScript's checks (script, its VM, standard library, language services, modules) are its program
// scripttest (https://github.com/JFLibrary/JFScript).
// Console program; exit code 1 when a check fails.
//
//   python build_rs.py app coretest
//   build/win/coretest.exe [--only NAME] [--bench] [--vectors FILE]  (FILE: tools/crypto_check.py,
//                                     tools/wycheproof_check.py, tools/limbo_check.py)
//   build/linux/coretest --ds-crash-child DIR SEED / --ds-crash-verify DIR SEED LAST   (dstool.rs,
//                                     driven by tools/ds_crash.py)
//   build/linux/coretest --ds-bench DIR [--load] [--records N]   lib/datastore with many records
//                                     (dsbench.rs)
//   (build_rs.py test runs it through tests/all.uis; --script is ignored)
//   build/linux/coretest --s3-serve PORT | --netfs-against s3 ...   tools/netfs_interop.py (netfsx.rs)
//   Android (docs/ANDROID.md, AN0): a program without a UI, python tools/android_console.py coretest;
//   the groups and parts that need what plat lacks there so far (processes: ssh) say "not on
//   Android yet" instead (the network groups since AN2; fs, watch, datastore and cas since AN3)
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

use alloc::format;
use alloc::string::String;

mod cast;
mod lzfuzz;
mod casdavt;
mod casremt;
mod cassftpt;
mod cmst;
mod crypto;
mod dhcpt;
mod dnsmsgt;
mod dnsrt;
mod dnssecrt;
mod mdnst;
mod dnssect;
mod dnst;
mod dt;
mod httpt;
mod httpclientt;
mod charsett;
mod jmapt;
mod xmlt;
mod inifuzz;
mod lz;
mod lzs;
mod metricst;
mod davsrv;
mod netfsdavt;
mod netfssftpt;
mod netfst;
mod netfsx;
mod netpktt;
mod ntpt;
mod platx;
mod rngt;
mod s3srv;
mod sftpsrv;
#[cfg(not(target_os = "android"))]
mod sshd;
mod dsbench;
mod dstool;
mod store;
mod store2;
mod store3;
mod tlst;
mod tlsweb;
mod systrust;
mod ocspt;
mod acmesrv;
mod acmet;
mod tlsres;
mod suitevec;
mod sshcoret;
mod cookiet;
mod tlscoret;
mod snmpv3t;
mod cmdtreet;
mod httpmsgt;
mod h2t;
mod quict;
mod h3t;
mod hashringt;
mod lrut;
mod stpt;
mod ript;
mod icmpv6t;
mod ospft;
mod addrselt;
mod bgpt;
mod tftpt;
mod ftpt;
mod mailt;
mod snmpt;
mod radiust;
mod patternt;
mod eapt;
mod imapt;

/// a group that needs what plat lacks on Android so far: processes (ssh) -> (name, None) there
#[cfg(not(target_os = "android"))]
macro_rules! native {
    ($name:literal, $f:path) => {
        ($name, Some($f as fn(&mut T)))
    };
}
#[cfg(target_os = "android")]
macro_rules! native {
    ($name:literal, $f:path) => {
        ($name, None)
    };
}

/// the result collector of a check group
pub struct T {
    pub group: &'static str,
    pub ok: u32,
    pub failed: u32,
}

impl T {
    pub fn check(&mut self, name: &str, cond: bool) {
        if cond {
            self.ok += 1;
        } else {
            self.failed += 1;
            plat::write_stdout(format!("FAIL {}: {}\n", self.group, name).as_bytes());
        }
    }
    pub fn eq<A: PartialEq + core::fmt::Debug>(&mut self, name: &str, got: A, want: A) {
        if got == want {
            self.ok += 1;
        } else {
            self.failed += 1;
            plat::write_stdout(format!("FAIL {}: {}: got {:?}, want {:?}\n", self.group, name, got, want).as_bytes());
        }
    }    /// (Android) a part of the group that needs what plat lacks there so far (docs/ANDROID.md)
    #[cfg(target_os = "android")]
    pub fn later(&self, what: &str) {
        plat::write_stdout(format!("SKIP {}: {}: not on Android yet\n", self.group, what).as_bytes());
    }
}

fn run() -> i32 {
    let args = plat::args();
    // the datastore tools when their flag is the first argument, before any other mode: the
    // arguments after it are theirs (a flag where their folder belongs is refused, never a
    // second mode -- `--ds-bench --bench` is no crypto benchmark)
    match args.get(1).map(String::as_str) {
        Some("--ds-crash-child") => return dstool::crash_child(),
        Some("--ds-crash-verify") => return dstool::crash_verify(),
        Some("--ds-bench") => return dsbench::bench(),
        _ => {}
    }
    let only = plat::arg_value("--only").map(String::from);
    if let Some(f) = plat::arg_value("--vectors") {
        return crypto::vectors(&f);
    }
    if args.iter().any(|a| a == "--bench") {
        crypto::bench();
        return 0;
    }
    if let Some(op) = plat::arg_value("--lz4") {
        let rest: alloc::vec::Vec<String> = args.iter().skip_while(|a| a.as_str() != "--lz4").skip(2).cloned().collect();
        return match rest.as_slice() {
            [i, o, ..] => lz::file_mode(&op, i, o),
            _ => 2,
        };
    }
    if let Some(fmt) = plat::arg_value("--stream") {
        let rest: alloc::vec::Vec<String> = args.iter().skip_while(|a| a.as_str() != "--stream").skip(2).cloned().collect();
        return match rest.as_slice() {
            [op, i, o, l, ..] => lzs::file_mode(&fmt, op, i, o, l.parse().unwrap_or(6)),
            [op, i, o] => lzs::file_mode(&fmt, op, i, o, match fmt.as_str() {
                "zstd" => 3,
                "brotli" => compress::brotli::LEVEL_DEFAULT,
                _ => 6,
            }),
            _ => 2,
        };
    }
    if let Some(op) = plat::arg_value("--zstd") {
        let rest: alloc::vec::Vec<String> = args.iter().skip_while(|a| a.as_str() != "--zstd").skip(2).cloned().collect();
        return lz::zstd_args(&op, &rest);
    }
    if args.iter().any(|a| a == "--encoding") {
        let Some(op) = plat::arg_value("--encoding") else { return 2 };
        let rest: alloc::vec::Vec<String> = args.iter().skip_while(|a| a.as_str() != "--encoding").skip(2).cloned().collect();
        return charsett::cli(&op, &rest);
    }
    if let Some(code) = server_modes(&args) {
        return code;
    }
    let groups: &[(&'static str, Option<fn(&mut T)>)] = &[
        ("datetime", Some(dt::run)),
        ("crypto", Some(crypto::run)),
        ("compress", Some(lz::run)),
        ("stream", Some(lzs::run)),
        ("plat", Some(platx::run)),
        ("datastore", Some(store::run)),
        ("http", Some(httpt::run)),
        ("httpclient", Some(httpclientt::run)),
        ("cas", Some(cast::run)),
        ("netfs", Some(netfst::run)),
        ("tls", Some(tlst::run)),
        ("tlsweb", Some(tlsweb::run)),
        ("systrust", Some(systrust::run)),
        ("tlsres", Some(tlsres::run)),
        ("ocsp", Some(ocspt::run)),
        ("acme", Some(acmet::run)),
        ("cms", Some(cmst::run)),
        native!("ssh", sshd::run),
        ("dns", Some(dnst::run)),
        ("netpkt", Some(netpktt::run)),
        ("rng", Some(rngt::run)),
        ("jmap", Some(jmapt::run)),
        ("charsets", Some(charsett::run)),
        ("xml", Some(xmlt::run)),
        ("ini", Some(inifuzz::run)),
        ("dhcp", Some(dhcpt::run)),
        ("dnsmsg", Some(dnsmsgt::run)),
        ("dnsres", Some(dnsrt::run)),
        ("dnssec", Some(dnssect::run)),
        ("dnsval", Some(dnssecrt::run)),
        ("mdns", Some(mdnst::run)),
        ("ntp", Some(ntpt::run)),
        ("metrics", Some(metricst::run)),
        ("cmdtree", Some(cmdtreet::run)),
        ("httpmsg", Some(httpmsgt::run)),
        ("h2", Some(h2t::run)),
        ("quic", Some(quict::run)),
        ("h3", Some(h3t::run)),
        ("hashring", Some(hashringt::run)),
        ("lru", Some(lrut::run)),
        ("stp", Some(stpt::run)),
        ("rip", Some(ript::run)),
        ("icmpv6", Some(icmpv6t::run)),
        ("ospf", Some(ospft::run)),
        ("addrsel", Some(addrselt::run)),
        ("bgp", Some(bgpt::run)),
        ("tftp", Some(tftpt::run)),
        ("ftp", Some(ftpt::run)),
        ("mail", Some(mailt::run)),
        ("snmp", Some(snmpt::run)),
        ("radius", Some(radiust::run)),
        ("pattern", Some(patternt::run)),
        ("sshcore", Some(sshcoret::run)),
        ("eap", Some(eapt::run)),
        ("cookie", Some(cookiet::run)),
        ("tlscore", Some(tlscoret::run)),
    ];
    let mut failed = 0;
    let mut total = 0;
    for &(name, f) in groups {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let Some(f) = f else {
            plat::write_stdout(format!("{:<10} not on Android yet\n", name).as_bytes());
            continue;
        };
        let mut t = T { group: name, ok: 0, failed: 0 };
        f(&mut t);
        plat::write_stdout(format!("{:<10} {} ok, {} failed\n", name, t.ok, t.failed).as_bytes());
        failed += t.failed;
        total += t.ok + t.failed;
    }
    plat::write_stdout(format!("coretest: {} of {} checks passed\n", total - failed, total).as_bytes());
    if failed == 0 { 0 } else { 1 }
}

/// the servers and clients of other programs' tests (tools/tls_check.py, tools/ssh_interop.py ...;
/// Android: without the SSH ones)
/// the port after a mode's flag: None without the flag; Err (printed) when no port follows it
fn port_arg(args: &[String], flag: &str) -> Option<Result<u16, ()>> {
    if !args.iter().any(|a| a == flag) {
        return None;
    }
    let v = plat::arg_value(flag).unwrap_or_default();
    Some(v.parse().map_err(|_| plat::write_stderr(format!("{}: not a port: {:?}\n", flag, v).as_bytes())))
}

fn server_modes(args: &[String]) -> Option<i32> {
    if let Some(d) = plat::arg_value("--tls-pki") {
        return Some(tlst::write_pki(&d));
    }
    if let Some(p) = port_arg(args, "--tls-serve") {
        let Ok(p) = p else { return Some(2) };
        return Some(tlst::serve(p, args.iter().any(|a| a == "--mtls")));
    }
    if let Some(p) = port_arg(args, "--tls-echo") {
        let Ok(p) = p else { return Some(2) };
        return Some(tlst::echo(p));
    }
    if let Some(p) = port_arg(args, "--tls-get") {
        let Ok(p) = p else { return Some(2) };
        return Some(tlst::get(&plat::arg_value("--host").unwrap_or_else(|| String::from("localhost")), p, args.iter().any(|a| a == "--mtls")));
    }
    if let Some(p) = port_arg(args, "--tls-anvil-client") {
        let Ok(p) = p else { return Some(2) };
        return Some(tlst::anvil_client(p));
    }
    if plat::arg_value("--acme-pebble").is_some() {
        return Some(acmet::pebble());
    }
    if args.iter().any(|a| a == "--dane-tool") {
        return Some(dnsrt::dane_tool(args));
    }
    if let Some(p) = port_arg(args, "--s3-serve") {
        let Ok(p) = p else { return Some(2) };
        return Some(netfsx::serve(p));
    }
    if args.iter().any(|a| a == "--lock-nothread") {
        return Some(casremt::nothread());
    }
    if args.iter().any(|a| a == "--lock-deep-stack") {
        return Some(casremt::deep_stack());
    }
    if args.iter().any(|a| a == "--netfs-against") {
        let Some(k) = plat::arg_value("--netfs-against") else {
            plat::write_stdout(b"--netfs-against needs a kind (s3, dav)\n");
            return Some(2);
        };
        return Some(netfsx::against(&k));
    }
    if args.iter().any(|a| a == "--mdns-tool") {
        return Some(mdnst::tool(args));
    }
    if args.iter().any(|a| a == "--dns-tool") {
        return Some(dnsrt::tool(args));
    }
    if args.iter().any(|a| a == "--ocsp-tool") {
        return Some(ocspt::tool(args));
    }
    if let Some(u) = plat::arg_value("--http-get") {
        return Some(httpclientt::get_mode(&u));
    }
    if let Some(u) = plat::arg_value("--tls-web") {
        return Some(tlst::web(&u, plat::arg_value("--ca").as_deref()));
    }
    if let Some(d) = plat::arg_value("--tls-core-pki") {
        return Some(tlscoret::write_pki(&d));
    }
    if let Some(p) = port_arg(args, "--tls-core-serve") {
        let Ok(p) = p else { return Some(2) };
        return Some(tlscoret::serve(p));
    }
    if let Some(p) = port_arg(args, "--tls-core-get") {
        let Ok(p) = p else { return Some(2) };
        return Some(tlscoret::get(p));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(p) = port_arg(args, "--h2-serve") {
        let Ok(p) = p else { return Some(2) };
        return Some(h2t::serve(p));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(f) = plat::arg_value("--hpack-tool") {
        return Some(h2t::hpack_tool(&f));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(p) = port_arg(args, "--quic-serve") {
        let Ok(p) = p else { return Some(2) };
        return Some(quict::serve(p));
    }
    if let Some(p) = port_arg(args, "--h3-serve") {
        let Ok(p) = p else { return Some(2) };
        return Some(h3t::serve(p));
    }
    // a client mode without its URL: said so, status 2 (not the default groups' run)
    for flag in ["--h3-client", "--quic-client", "--h2-client"] {
        if args.iter().any(|a| a == flag) && plat::arg_value(flag).is_none() {
            plat::write_stdout(format!("{} needs a URL\n", flag).as_bytes());
            return Some(2);
        }
    }
    if let Some(u) = plat::arg_value("--h3-client") {
        return Some(h3t::client(&u));
    }
    if args.iter().any(|a| a == "--qpack-tool") {
        return Some(h3t::qpack_tool());
    }
    if let Some(u) = plat::arg_value("--quic-client") {
        return Some(quict::client(&u));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(u) = plat::arg_value("--h2-client") {
        return Some(h2t::client(&u));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(p) = port_arg(args, "--ssh-serve") {
        let Ok(p) = p else { return Some(2) };
        return Some(sshd::serve(p));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(p) = port_arg(args, "--ssh-core-serve") {
        let Ok(p) = p else { return Some(2) };
        return Some(sshcoret::serve(p));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(p) = port_arg(args, "--ssh-client") {
        let Ok(p) = p else { return Some(2) };
        return Some(sshd::client_tool(p));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(f) = plat::arg_value("--ssh-key") {
        return Some(sshd::key_line(&f));
    }
    None
}

rt::main!(run());
