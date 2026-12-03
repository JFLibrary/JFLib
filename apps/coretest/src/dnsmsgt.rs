// dnsmsgt -- checks of netpkt::dns: the compression example of RFC 1035 4.1.4 (F.ISI.ARPA at
// offset 20, FOO.F.ISI.ARPA at 40, ARPA at 64, the root at 92), the standard query and answer
// of RFC 1035 6.2.1 (SRI-NIC.ARPA, written by hand following section 4), every record type,
// truncation at 512 bytes, refused names and pointers, the helpers for names and the dissector;
// the newer types (SRV ... CAA: wire and zone-file forms, the root zone's keys and DS records as
// dig printed them, RFC 4034's NSEC example, RFC 9460's SVCB examples and its malformed ones,
// RFC 4648's base32hex vectors) and EDNS(0)

use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};

use netpkt::decode::{self, Proto};
use netpkt::dns::{self, Compressor, DnsErr, Header, Message, RData, Rr, Soa};
use netpkt::eth::{EthHdr, ET_IPV4};
use netpkt::ipv4::{Ipv4Hdr, PROTO_UDP};
use netpkt::pkt::{Pkt, HEADROOM};
use netpkt::udp::UdpHdr;
use netpkt::{Ipv4, Ipv6, Mac};

use crate::T;

pub fn run(t: &mut T) {
    rfc_compression(t);
    rfc_query(t);
    records(t);
    truncation(t);
    refused(t);
    names(t);
    dissect(t);
    newer_types(t);
    svcb(t);
    edns(t);
    dname_end(t);
    nsec_compressed(t);
}

fn rfc_compression(t: &mut T) {
    // RFC 1035 4.1.4: the names written one after another into one message
    let mut b = vec![0u8; 20];
    let mut c = Compressor::new();
    t.check("write F.ISI.ARPA", dns::write_name(&mut b, "F.ISI.ARPA", &mut c));
    b.resize(40, 0);
    t.check("write FOO.F.ISI.ARPA", dns::write_name(&mut b, "FOO.F.ISI.ARPA", &mut c));
    b.resize(64, 0);
    t.check("write ARPA", dns::write_name(&mut b, "ARPA", &mut c));
    b.resize(92, 0);
    t.check("write root", dns::write_name(&mut b, "", &mut c));
    t.eq("F.ISI.ARPA at 20", &b[20..32], &[1, b'F', 3, b'I', b'S', b'I', 4, b'A', b'R', b'P', b'A', 0][..]);
    t.eq("FOO and a pointer to 20", &b[40..46], &[3, b'F', b'O', b'O', 0xC0, 20][..]);
    t.eq("ARPA as a pointer to 26", &b[64..66], &[0xC0, 26][..]);
    t.eq("root", (b.len(), b[92]), (93, 0));
    t.eq("read 20", dns::read_name(&b, 20), Some((String::from("F.ISI.ARPA"), 32)));
    t.eq("read 40", dns::read_name(&b, 40), Some((String::from("FOO.F.ISI.ARPA"), 46)));
    t.eq("read 64", dns::read_name(&b, 64), Some((String::from("ARPA"), 66)));
    t.eq("read 92", dns::read_name(&b, 92), Some((String::new(), 93)));
    // case does not matter for the pointers (RFC 4343)
    let mut d = Vec::new();
    let mut c = Compressor::new();
    dns::write_name(&mut d, "www.Example.com", &mut c);
    dns::write_name(&mut d, "mail.example.COM", &mut c);
    t.eq("case-insensitive pointer", &d[17..], &[4, b'm', b'a', b'i', b'l', 0xC0, 4][..]);
    let mut c = Compressor::new();
    c.off = true;
    let mut d = Vec::new();
    dns::write_name(&mut d, "a.b", &mut c);
    dns::write_name(&mut d, "a.b", &mut c);
    t.eq("compression off", d.len(), 10);
}

/// RFC 1035 6.2.1: a query for SRI-NIC.ARPA, type A, and the authoritative answer with the
/// two addresses 26.0.0.73 and 10.0.0.51 (TTL 86400); id 0x1234
fn sri_nic() -> (Vec<u8>, Vec<u8>) {
    let mut q = vec![0x12, 0x34, 0x00, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    q.extend_from_slice(&[7, b'S', b'R', b'I', b'-', b'N', b'I', b'C', 4, b'A', b'R', b'P', b'A', 0, 0, 1, 0, 1]);
    let mut r = q.clone();
    r[2] = 0x84; // QR, AA
    r[7] = 2;
    for a in [[26, 0, 0, 73], [10, 0, 0, 51]] {
        r.extend_from_slice(&[0xC0, 0x0C, 0, 1, 0, 1, 0x00, 0x01, 0x51, 0x80, 0, 4]);
        r.extend_from_slice(&a);
    }
    (q, r)
}

fn rfc_query(t: &mut T) {
    let (qb, rb) = sri_nic();
    let q = Message::query(0x1234, "SRI-NIC.ARPA", dns::TYPE_A, false);
    t.eq("query bytes", q.to_bytes(), qb.clone());
    t.eq("query parses", Message::parse(&qb), Ok(q.clone()));
    let mut r = Message::reply_to(&q);
    r.header.aa = true;
    r.answers = vec![Rr::new("SRI-NIC.ARPA", 86_400, RData::A(Ipv4([26, 0, 0, 73]))), Rr::new("SRI-NIC.ARPA", 86_400, RData::A(Ipv4([10, 0, 0, 51])))];
    t.eq("answer bytes", r.to_bytes(), rb.clone());
    match Message::parse(&rb) {
        Ok(m) => {
            t.eq("answer header", m.header, Header { id: 0x1234, qr: true, aa: true, ..Header::default() });
            t.eq("answer addresses", m.answers.iter().map(|a| a.data.clone()).collect::<Vec<_>>(), vec![RData::A(Ipv4([26, 0, 0, 73])), RData::A(Ipv4([10, 0, 0, 51]))]);
            t.eq("answer names", m.answers.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["SRI-NIC.ARPA", "SRI-NIC.ARPA"]);
        }
        Err(e) => t.check(&format!("answer parses: {:?}", e), false),
    }
    t.eq("flags", (Header::from_flags(0, 0x8180).flags(), Header::from_flags(0, 0x8180).ra, Header::from_flags(0, 0x8183).rcode), (0x8180, true, dns::RCODE_NXDOMAIN));
}

fn records(t: &mut T) {
    let soa = Soa { mname: String::from("ns.lab"), rname: String::from("hostmaster.lab"), serial: 2026101901, refresh: 3600, retry: 600, expire: 86_400, minimum: 300 };
    let mut m = Message::reply_to(&Message::query(7, "lab", dns::TYPE_ANY, true));
    m.header.aa = true;
    m.header.ra = true;
    m.answers = vec![
        Rr::new("lab", 3600, RData::Soa(soa.clone())),
        Rr::new("lab", 3600, RData::Ns(String::from("ns.lab"))),
        Rr::new("lab", 3600, RData::Mx { pref: 10, host: String::from("mail.lab") }),
        Rr::new("www.lab", 300, RData::Cname(String::from("web.lab"))),
        Rr::new("web.lab", 300, RData::A(Ipv4([10, 0, 2, 20]))),
        Rr::new("web.lab", 300, RData::Aaaa(Ipv6::parse("fd00::20").unwrap_or(Ipv6::UNSPECIFIED))),
        Rr::new("20.2.0.10.in-addr.arpa", 300, RData::Ptr(String::from("web.lab"))),
        Rr::new("lab", 300, RData::Txt(vec![b"v=spf1 -all".to_vec(), b"say \"hi\"".to_vec()])),
        Rr { name: String::from("lab"), rtype: 99, class: dns::CLASS_IN, ttl: 5, data: RData::Other(vec![1, 2, 3]) },
    ];
    m.additional = vec![Rr { name: String::new(), rtype: dns::TYPE_OPT, class: 1232, ttl: 0, data: RData::Other(Vec::new()) }];
    let b = m.to_bytes();
    t.eq("every type round trip", Message::parse(&b), Ok(m.clone()));
    t.eq(
        "text forms",
        m.answers.iter().map(|r| r.data.text()).collect::<Vec<_>>(),
        vec![
            String::from("ns.lab hostmaster.lab 2026101901 3600 600 86400 300"),
            String::from("ns.lab"),
            String::from("10 mail.lab"),
            String::from("web.lab"),
            String::from("10.0.2.20"),
            String::from("fd00::20"),
            String::from("web.lab"),
            String::from("\"v=spf1 -all\" \"say \\\"hi\\\"\""),
            String::from("\\# 3 010203"),
        ],
    );
    t.eq("type names", [dns::type_name(1), dns::type_name(28), dns::type_name(99)], [String::from("A"), String::from("AAAA"), String::from("TYPE99")]);
    t.eq("type by name", [dns::type_by_name("mx"), dns::type_by_name("TYPE99"), dns::type_by_name("bogus")], [Some(dns::TYPE_MX), Some(99), None]);
    t.eq("rcode names", [dns::rcode_name(0), dns::rcode_name(3), dns::rcode_name(5)], ["NOERROR", "NXDOMAIN", "REFUSED"]);
    // compression shrinks the repeated names: "lab" is written once
    let plain = m.answers.iter().filter(|r| r.name == "lab").count();
    t.check("compressed", plain == 5 && b.windows(4).filter(|w| *w == b"\x03lab").count() == 1);
}

fn truncation(t: &mut T) {
    let mut m = Message::reply_to(&Message::query(9, "big.test", dns::TYPE_A, true));
    m.answers = (0..40u8).map(|i| Rr::new("big.test", 60, RData::A(Ipv4([10, 9, 0, i])))).collect();
    let (b, cut) = m.to_bytes_max(dns::UDP_MAX);
    // 12 header + 14 question + 16 per compressed answer: 30 answers fit into 512
    t.eq("truncated", (cut, b.len()), (true, 12 + 14 + 30 * 16));
    match Message::parse(&b) {
        Ok(r) => t.eq("tc and count", (r.header.tc, r.answers.len()), (true, 30)),
        Err(e) => t.check(&format!("truncated parses: {:?}", e), false),
    }
    let (b2, cut2) = m.to_bytes_max(usize::MAX);
    t.eq("whole", (cut2, b2.len()), (false, 12 + 14 + 40 * 16));
    // a record with an invalid name is left out, the others stay
    let mut bad = Message::reply_to(&Message::query(1, "x.test", dns::TYPE_A, false));
    bad.answers = vec![Rr::new("a..b", 1, RData::A(Ipv4([1, 1, 1, 1]))), Rr::new("x.test", 1, RData::Cname(String::from("y.test")))];
    let pb = bad.to_bytes();
    t.eq("invalid record skipped", Message::parse(&pb).map(|m| (m.header.tc, m.answers.len(), m.answers[0].data.clone())), Ok((false, 1, RData::Cname(String::from("y.test")))));
}

fn refused(t: &mut T) {
    let (_, rb) = sri_nic();
    t.eq("short header", Message::parse(&rb[..11]), Err(DnsErr::Short));
    t.eq("cut record", Message::parse(&rb[..rb.len() - 2]), Err(DnsErr::Short));
    // a pointer to itself, a pointer forward, label type 0x80
    let mut l = rb.clone();
    l[30] = 0xC0;
    l[31] = 30;
    t.eq("pointer loop", Message::parse(&l), Err(DnsErr::BadName));
    let mut f = rb.clone();
    f[31] = 50;
    t.eq("pointer forward", Message::parse(&f), Err(DnsErr::BadName));
    let mut e = rb.clone();
    e[12] = 0x87;
    t.eq("extended label", Message::parse(&e), Err(DnsErr::BadName));
    // an A record of five bytes
    let mut a = rb.clone();
    a[41] = 5;
    a.push(0);
    t.eq("bad A length", Message::parse(&a).map(|_| ()), Err(DnsErr::BadRecord));
    // 128 labels of one byte make a name of 257 bytes
    let long: Vec<String> = (0..128).map(|_| String::from("a")).collect();
    t.eq("name too long", dns::labels(&long.join(".")), None);
    let ok: Vec<String> = (0..127).map(|_| String::from("a")).collect();
    t.eq("name of 255", dns::labels(&ok.join(".")).map(|l| l.len()), Some(127));
    t.eq("label of 64", dns::labels(&"x".repeat(64)), None);
    t.eq("empty label", dns::labels("a..b"), None);
    // pointers in a row, each to the one before (the name "a" at 0): 126 are followed, 127 not
    // -- a long chain let every name of a message walk the whole message
    let mut c = vec![1u8, b'a', 0];
    for k in 0..127usize {
        let to = if k == 0 { 0 } else { 3 + 2 * (k - 1) };
        c.extend_from_slice(&[0xC0 | (to >> 8) as u8, to as u8]);
    }
    t.eq("126 pointers in a row", dns::read_name(&c, 3 + 2 * 125).map(|x| x.0), Some(String::from("a")));
    t.eq("127 pointers in a row", dns::read_name(&c, 3 + 2 * 126), None);
}

fn names(t: &mut T) {
    t.eq("escapes", dns::labels("a\\.b.c\\032d.e\\\\"), Some(vec![b"a.b".to_vec(), b"c d".to_vec(), b"e\\".to_vec()]));
    let mut b = Vec::new();
    dns::write_name(&mut b, "a\\.b.c\\032d", &mut Compressor::new());
    t.eq("escaped text back", dns::read_name(&b, 0).map(|x| x.0), Some(String::from("a\\.b.c\\032d")));
    t.eq("final dot", dns::labels("lab."), dns::labels("lab"));
    t.eq("root forms", (dns::labels(""), dns::labels(".")), (Some(Vec::new()), Some(Vec::new())));
    t.check("name eq", dns::name_eq("WWW.Lab.", "www.lab") && !dns::name_eq("www.lab", "ww.lab"));
    t.check("subdomain", dns::is_subdomain("www.lab", "lab") && dns::is_subdomain("lab", "LAB") && dns::is_subdomain("x", "") && !dns::is_subdomain("xlab", "lab") && !dns::is_subdomain("lab", "www.lab"));
    t.eq("parent", (dns::parent("www.lab"), dns::parent("lab"), dns::parent("a\\.b.c")), ("lab", "", "c"));
    t.eq("reverse", dns::reverse_v4(Ipv4([10, 0, 2, 20])), String::from("20.2.0.10.in-addr.arpa"));
    t.eq("parse reverse", (dns::parse_reverse_v4("20.2.0.10.IN-ADDR.ARPA."), dns::parse_reverse_v4("2.0.10.in-addr.arpa")), (Some(Ipv4([10, 0, 2, 20])), None));
}

/// a UDP datagram 10.0.0.1:40000 -> 10.0.0.53:53 (or back) in an Ethernet frame
fn udp_frame(payload: &[u8], reply: bool) -> Vec<u8> {
    let (a, b) = (Ipv4([10, 0, 0, 1]), Ipv4([10, 0, 0, 53]));
    let (src, dst, sp, dp) = if reply { (b, a, 53, 40000) } else { (a, b, 40000, 53) };
    let mut p = Pkt::new(HEADROOM, payload);
    UdpHdr::new(sp, dp).push_v4(&mut p, src, dst);
    Ipv4Hdr::new(src, dst, PROTO_UDP, 64).push_onto(&mut p);
    EthHdr { dst: Mac([2, 0, 0, 0, 0, 2]), src: Mac([2, 0, 0, 0, 0, 1]), ethertype: ET_IPV4 }.push_onto(&mut p);
    p.into_vec()
}

fn dissect(t: &mut T) {
    let (qb, rb) = sri_nic();
    let qf = udp_frame(&qb, false);
    t.eq("query info", decode::info(&qf), (Proto::Dns, String::from("Standard query 0x1234 A SRI-NIC.ARPA")));
    let rf = udp_frame(&rb, true);
    t.eq("answer info", decode::info(&rf), (Proto::Dns, String::from("Standard query response 0x1234 A SRI-NIC.ARPA A 26.0.0.73 A 10.0.0.51")));
    let mut nx = Message::reply_to(&Message::query(0x0042, "nosuch.lab", dns::TYPE_A, true));
    nx.header.rcode = dns::RCODE_NXDOMAIN;
    nx.authority = vec![Rr::new("lab", 300, RData::Soa(Soa { mname: String::from("ns.lab"), rname: String::from("hostmaster.lab"), serial: 1, refresh: 2, retry: 3, expire: 4, minimum: 300 }))];
    t.eq("nxdomain info", decode::info(&udp_frame(&nx.to_bytes(), true)).1, String::from("Standard query response 0x0042 No such name A nosuch.lab SOA ns.lab"));
    let ls = decode::layers(&rf);
    let Some(l) = ls.iter().find(|l| l.proto == Proto::Dns) else {
        t.check("dns layer", false);
        return;
    };
    t.eq("title", l.title.as_str(), "Domain Name System (response)");
    t.check("no problems", l.problems.is_empty());
    let f: Vec<(&str, &str, u32, u32)> = l.fields.iter().map(|x| (x.name, x.value.as_str(), x.off, x.len)).collect();
    t.eq("id and flags", (f[0], f[1].1), (("Transaction ID", "0x1234", 42, 2), "0x8400 Standard query response, No error"));
    t.eq("query field", f[6], ("Query", "SRI-NIC.ARPA: type A, class IN", 54, 18));
    t.eq("answer field", f[7], ("Answer", "SRI-NIC.ARPA: type A, class IN, addr 26.0.0.73, ttl 86400", 72, 16));
    t.eq("second answer", (f[8].2, f[8].3), (88, 16));
    let mut cut = rf.clone();
    cut[44] |= 0x02;
    t.check("tc noted", decode::layers(&cut).iter().any(|l| l.proto == Proto::Dns && l.problems.iter().any(|p| p.contains("truncated"))));
}

/// one record's data on the wire and back: (the data as read, its text)
fn rdata_back(rtype: u16, data: &[u8]) -> Result<(RData, String), DnsErr> {
    let mut m = Message::reply_to(&Message::query(1, "x.test", rtype, true));
    m.answers.push(Rr { name: String::from("x.test"), rtype, class: dns::CLASS_IN, ttl: 60, data: RData::Other(data.to_vec()) });
    let r = Message::parse(&m.to_bytes())?;
    let d = r.answers[0].data.clone();
    let text = d.text();
    Ok((d, text))
}

fn wire_name(n: &str) -> Vec<u8> {
    let mut v = Vec::new();
    let mut c = Compressor::new();
    c.off = true;
    dns::write_name(&mut v, n, &mut c);
    v
}

fn newer_types(t: &mut T) {
    let b64 = |s: &str| crypto::b64::decode(s).unwrap_or_default();
    // the root zone's keys and its DS records, as dig printed them (2026-11-29)
    let ksk2017 = dns::Dnskey { flags: 257, protocol: 3, algorithm: 8, key: b64("AwEAAaz/tAm8yTn4Mfeh5eyI96WSVexTBAvkMgJzkKTOiW1vkIbzxeF3+/4RgWOq7HrxRixHlFlExOLAJr5emLvN7SWXgnLh4+B5xQlNVz8Og8kvArMtNROxVQuCaSnIDdD5LKyWbRd2n9WGe2R8PzgCmr3EgVLrjyBxWezF0jLHwVN8efS3rCj/EWgvIWgb9tarpVUDK/b58Da+sqqls3eNbuv7pr+eoZG+SrDK6nWeL3c6H5Apxz7LjVc1uTIdsIXxuOLYA4/ilBmSVIzuDWfdRUfhHdY6+cn8HFRm+2hM8AnXGXws9555KrUB5qihylGa8subX2Nn6UwNR1AkUTV74bU=") };
    let ksk2024 = dns::Dnskey { flags: 257, protocol: 3, algorithm: 8, key: b64("AwEAAa96jeuknZlaeSrvyAJj6ZHv28hhOKkx3rLGXVaC6rXTsDc449/cidltpkyGwCJNnOAlFNKF2jBosZBU5eeHspaQWOmOElZsjICMQMC3aeHbGiShvZsx4wMYSjH8e7Vrhbu6irwCzVBApESjbUdpWWmEnhathWu1jo+siFUiRAAxm9qyJNg/wOZqqzL/dL/q8PkcRU5oUKEpUge71M3ej2/7CPqpdVwuMoTvoB+ZOT4YeGyxMvHmbrxlFzGOHOijtzN+u1TQNatX2XBuzZNQ1K+s2CXkPIZo7s6JgZyvaBevYtxPvYLw4z9mR7K2vaF18UYH9Z9GNUUeayffKC73PYc=") };
    t.eq("key tags of the root's KSKs (RFC 4034 B)", (ksk2017.key_tag(), ksk2024.key_tag()), (20326, 38696));
    // DS = SHA-256 of the owner (the root: one zero byte) and the key's data (RFC 4034 5.1.4)
    let ds = |k: &dns::Dnskey| {
        let mut d = vec![0u8];
        d.extend_from_slice(&k.rdata());
        crypto::hex(&crypto::sha2::sha256(&d)).to_ascii_uppercase()
    };
    t.eq("the root's DS digests from its keys", (ds(&ksk2017), ds(&ksk2024)),
        (String::from("E06D44B80B8F1D39A95C0B0D7C65D08458E880409BBC683457104237C7F8EC8D"), String::from("683D2D0ACB8C9B712A1948B27F741219298D0A450D612C483AF444A4C0FB2B16")));
    let dsr = RData::Ds(dns::Ds { key_tag: 20326, algorithm: 8, digest_type: 2, digest: crypto::unhex("e06d44b80b8f1d39a95c0b0d7c65d08458e880409bbc683457104237c7f8ec8d").unwrap_or_default() });
    t.eq("DS text as dig prints it", dsr.text(), String::from("20326 8 2 E06D44B80B8F1D39A95C0B0D7C65D08458E880409BBC683457104237C7F8EC8D"));
    t.check("DNSKEY text as dig prints it", RData::Dnskey(ksk2017.clone()).text().starts_with("257 3 8 AwEAAaz/tAm8yTn4") && RData::Dnskey(ksk2017.clone()).text().ends_with("UTV74bU="));
    // RFC 4034 4.3: NSEC of alfa.example.com, A MX RRSIG NSEC TYPE1234
    let mut nsec = wire_name("host.example.com");
    nsec.extend_from_slice(&[0x00, 0x06, 0x40, 0x01, 0x00, 0x00, 0x00, 0x03, 0x04, 0x1b]);
    nsec.extend_from_slice(&[0; 26]);
    nsec.push(0x20);
    t.eq("NSEC of RFC 4034 4.3", rdata_back(dns::TYPE_NSEC, &nsec).map(|x| x.1), Ok(String::from("host.example.com A MX RRSIG NSEC TYPE1234")));
    let back = rdata_back(dns::TYPE_NSEC, &nsec).map(|x| x.0);
    let mut m = Message::default();
    if let Ok(d) = back {
        m.answers.push(Rr::new("alfa.example.com", 86_400, d));
    }
    t.check("NSEC written as RFC 4034 4.3 shows it", m.to_bytes().ends_with(&nsec));
    let mut trailing = nsec.clone();
    trailing.extend_from_slice(&[0x04, 0x01, 0x80]);
    t.eq("NSEC: a window out of order refused", rdata_back(dns::TYPE_NSEC, &trailing).map(|_| ()), Err(DnsErr::BadRecord));
    let mut empty_win = wire_name("a.test");
    empty_win.extend_from_slice(&[0x00, 0x00]);
    t.eq("NSEC: a window of no bytes refused", rdata_back(dns::TYPE_NSEC, &empty_win).map(|_| ()), Err(DnsErr::BadRecord));
    let mut long_win = wire_name("a.test");
    long_win.extend_from_slice(&[0x00, 33]);
    long_win.extend_from_slice(&[0xff; 33]);
    t.eq("NSEC: a window of 33 bytes refused", rdata_back(dns::TYPE_NSEC, &long_win).map(|_| ()), Err(DnsErr::BadRecord));
    // base32hex, RFC 4648 10 (without padding, as NSEC3 writes it)
    t.eq("base32hex vectors",
        ["", "f", "fo", "foo", "foob", "fooba", "foobar"].map(|s| dns::base32hex(s.as_bytes())),
        ["", "CO", "CPNG", "CPNMU", "CPNMUOG", "CPNMUOJ1", "CPNMUOJ1E8"].map(String::from));
    let n3 = RData::Nsec3(dns::Nsec3 { hash: 1, flags: 1, iterations: 12, salt: vec![0xaa, 0xbb, 0xcc, 0xdd], next: b"foobar".to_vec(), types: vec![dns::TYPE_MX, dns::TYPE_RRSIG] });
    t.eq("NSEC3 text", n3.text(), String::from("1 1 12 AABBCCDD CPNMUOJ1E8 MX RRSIG"));
    let n3p = RData::Nsec3Param(dns::Nsec3Param { hash: 1, flags: 0, iterations: 0, salt: Vec::new() });
    t.eq("NSEC3PARAM without salt", n3p.text(), String::from("1 0 0 -"));
    t.eq("NSEC3: a hash of no bytes refused", rdata_back(dns::TYPE_NSEC3, &[1, 0, 0, 0, 0, 0]).map(|_| ()), Err(DnsErr::BadRecord));
    t.eq("NSEC3PARAM: a byte too many refused", rdata_back(dns::TYPE_NSEC3PARAM, &[1, 0, 0, 0, 0, 9]).map(|_| ()), Err(DnsErr::BadRecord));
    let sig = dns::Rrsig { type_covered: dns::TYPE_A, algorithm: 13, labels: 2, original_ttl: 300, expiration: 4_294_967_295, inception: 1_000_000_000, key_tag: 12345,
        signer: String::from("example.com"), signature: vec![1, 2, 3] };
    t.eq("RRSIG text (the times as YYYYMMDDHHmmSS)", RData::Rrsig(sig.clone()).text(), String::from("A 13 2 300 21060207062815 20010909014640 12345 example.com AQID"));
    // the signer's name may not be compressed (RFC 4034 3.1.7)
    let mut cm = Message::reply_to(&Message::query(1, "example.com", dns::TYPE_RRSIG, true));
    cm.answers.push(Rr::new("example.com", 60, RData::Rrsig(sig.clone())));
    let mut cb = cm.to_bytes();
    let at = cb.len() - 3 - 13;
    t.eq("RRSIG signer at its place", &cb[at..at + 13], &wire_name("example.com")[..]);
    cb.splice(at..at + 13, [0xC0, 12]);
    let rd = cb.len() - 3 - 2 - 18 - 2;
    let l = u16::from_be_bytes([cb[rd], cb[rd + 1]]) - 11;
    cb[rd..rd + 2].copy_from_slice(&l.to_be_bytes());
    t.eq("RRSIG: a compressed signer refused", Message::parse(&cb).map(|_| ()), Err(DnsErr::BadRecord));
    // SRV: a compressed target is read (RFC 3597 4) and written without compression
    let mut sm = Message::reply_to(&Message::query(1, "_sip._tcp.example.com", dns::TYPE_SRV, true));
    sm.answers.push(Rr::new("_sip._tcp.example.com", 60, RData::Srv { priority: 10, weight: 60, port: 5060, target: String::from("example.com") }));
    let flat = sm.to_bytes();
    t.check("SRV target written without compression", flat.ends_with(&wire_name("example.com")));
    let mut comp = flat.clone();
    let n = comp.len();
    comp.truncate(n - 13);
    comp.extend_from_slice(&[0xC0, 22]); // "example.com" inside the question's name
    let rd = n - 13 - 6 - 2;
    comp[rd..rd + 2].copy_from_slice(&8u16.to_be_bytes());
    t.eq("SRV with a compressed target", Message::parse(&comp).map(|m| m.answers[0].data.text()), Ok(String::from("10 60 5060 example.com")));
    // CAA: a tag of letters and digits only, at least one (RFC 8659 4.1)
    t.eq("CAA", rdata_back(dns::TYPE_CAA, b"\x00\x05issueletsencrypt.org").map(|x| x.1), Ok(String::from("0 issue \"letsencrypt.org\"")));
    t.eq("CAA: an empty tag refused", rdata_back(dns::TYPE_CAA, b"\x00\x00x").map(|_| ()), Err(DnsErr::BadRecord));
    t.eq("CAA: a hyphen in the tag refused", rdata_back(dns::TYPE_CAA, b"\x00\x06is-sue;").map(|_| ()), Err(DnsErr::BadRecord));
    t.eq("TLSA", rdata_back(dns::TYPE_TLSA, &[3, 1, 1, 0xab, 0xcd]).map(|x| x.1), Ok(String::from("3 1 1 ABCD")));
    t.eq("SSHFP", rdata_back(dns::TYPE_SSHFP, &[4, 2, 0x01, 0xfe]).map(|x| x.1), Ok(String::from("4 2 01FE")));
    t.eq("DNAME", rdata_back(dns::TYPE_DNAME, &wire_name("other.test")).map(|x| x.0), Ok(RData::Dname(String::from("other.test"))));
    t.eq("CDS keeps its type", rdata_back(dns::TYPE_CDS, &[0, 0, 0, 0]).map(|x| x.0.rtype()), Ok(Some(dns::TYPE_CDS)));
    t.eq("a null MX (RFC 7505) shows the root", RData::Mx { pref: 0, host: String::new() }.text(), String::from("0 ."));
    // every newer type in one message and back
    let mut all = Message::reply_to(&Message::query(9, "lab", dns::TYPE_ANY, true));
    all.answers = vec![
        Rr::new("_x._tcp.lab", 60, RData::Srv { priority: 1, weight: 2, port: 3, target: String::from("h.lab") }),
        Rr::new("lab", 60, RData::Caa { flags: 128, tag: String::from("iodef"), value: b"mailto:a@lab".to_vec() }),
        Rr::new("_443._tcp.lab", 60, RData::Tlsa { usage: 3, selector: 1, matching: 1, data: vec![7; 32] }),
        Rr::new("lab", 60, RData::Sshfp { algorithm: 4, fp_type: 2, fingerprint: vec![9; 32] }),
        Rr::new("lab", 60, dsr.clone()),
        Rr::new("lab", 60, RData::Dnskey(ksk2024.clone())),
        Rr::new("lab", 60, RData::Rrsig(sig)),
        Rr::new("lab", 60, RData::Nsec { next: String::from("a.lab"), types: vec![1, 2, 6, 46, 47, 48, 1234] }),
        Rr::new("lab", 60, n3),
        Rr::new("lab", 60, n3p),
        Rr::new("lab", 60, RData::Dname(String::from("other.lab"))),
        Rr::new("lab", 60, RData::Https(dns::Svcb { priority: 1, target: String::new(), params: vec![(dns::SVC_ALPN, b"\x02h2".to_vec()), (dns::SVC_PORT, vec![0, 80])] })),
    ];
    t.eq("every newer type round trip", Message::parse(&all.to_bytes()), Ok(all.clone()));
    t.eq("newer type names", [dns::type_name(65), dns::type_name(52), dns::type_name(257)], [String::from("HTTPS"), String::from("TLSA"), String::from("CAA")]);
    t.eq("type by name", [dns::type_by_name("tlsa"), dns::type_by_name("Https"), dns::type_by_name("TYPE+1"), dns::type_by_name("TYPE")], [Some(52), Some(65), None, None]);
}

fn svcb(t: &mut T) {
    let foo = wire_name("foo.example.com");
    let org = wire_name("foo.example.org");
    let rd = |prio: u16, target: &[u8], params: &[u8]| {
        let mut v = prio.to_be_bytes().to_vec();
        v.extend_from_slice(target);
        v.extend_from_slice(params);
        v
    };
    // RFC 9460 D.1, D.2
    t.eq("alias mode", rdata_back(dns::TYPE_HTTPS, &rd(0, &foo, &[])).map(|x| x.1), Ok(String::from("0 foo.example.com")));
    t.eq("service mode, the owner itself", rdata_back(dns::TYPE_SVCB, &rd(1, &[0], &[])).map(|x| x.1), Ok(String::from("1 .")));
    t.eq("port", rdata_back(dns::TYPE_SVCB, &rd(16, &foo, &[0, 3, 0, 2, 0, 0x35])).map(|x| (x.1, svc(&x.0).port())), Ok((String::from("16 foo.example.com port=53"), Some(53))));
    t.eq("a generic key", rdata_back(dns::TYPE_SVCB, &rd(1, &foo, b"\x02\x9b\x00\x05hello")).map(|x| x.1), Ok(String::from("1 foo.example.com key667=\"hello\"")));
    t.eq("a generic key with a byte to escape", rdata_back(dns::TYPE_SVCB, &rd(1, &foo, b"\x02\x9b\x00\x09hello\xd2qoo")).map(|x| x.1),
        Ok(String::from("1 foo.example.com key667=\"hello\\210qoo\"")));
    let mut v6 = vec![0, 6, 0, 32];
    v6.extend_from_slice(&Ipv6::parse("2001:db8::1").unwrap_or(Ipv6::UNSPECIFIED).0);
    v6.extend_from_slice(&Ipv6::parse("2001:db8::53:1").unwrap_or(Ipv6::UNSPECIFIED).0);
    t.eq("ipv6hint", rdata_back(dns::TYPE_SVCB, &rd(1, &foo, &v6)).map(|x| x.1), Ok(String::from("1 foo.example.com ipv6hint=2001:db8::1,2001:db8::53:1")));
    let mand = b"\x00\x00\x00\x04\x00\x01\x00\x04\x00\x01\x00\x09\x02h2\x05h3-19\x00\x04\x00\x04\xc0\x00\x02\x01";
    let got = rdata_back(dns::TYPE_SVCB, &rd(16, &org, mand));
    t.eq("mandatory, alpn, ipv4hint", got.as_ref().map(|x| x.1.clone()), Ok(String::from("16 foo.example.org mandatory=alpn,ipv4hint alpn=\"h2,h3-19\" ipv4hint=192.0.2.1")));
    t.eq("the parameters read", got.map(|x| (svc(&x.0).alpn(), svc(&x.0).ipv4_hints())), Ok((vec![b"h2".to_vec(), b"h3-19".to_vec()], vec![Ipv4([192, 0, 2, 1])])));
    t.eq("alpn with a backslash and a comma", rdata_back(dns::TYPE_SVCB, &rd(16, &org, b"\x00\x01\x00\x0c\x08f\\oo,bar\x02h2")).map(|x| x.1),
        Ok(String::from("16 foo.example.org alpn=\"f\\\\\\\\oo\\\\,bar,h2\"")));
    // malformed in service mode (RFC 9460 D.3 and 8)
    let bad = |name: &str, params: &[u8], t: &mut T| t.eq(name, rdata_back(dns::TYPE_SVCB, &rd(1, &foo, params)).map(|_| ()), Err(DnsErr::BadRecord));
    bad("keys out of order refused", b"\x00\x03\x00\x02\x00\x35\x00\x01\x00\x03\x02h2", t);
    bad("a key twice refused", b"\x00\x03\x00\x02\x00\x35\x00\x03\x00\x02\x00\x36", t);
    bad("a mandatory key that is missing refused", b"\x00\x00\x00\x02\x00\x01", t);
    bad("mandatory naming itself refused", b"\x00\x00\x00\x02\x00\x00", t);
    bad("mandatory out of order refused", b"\x00\x00\x00\x04\x00\x03\x00\x01\x00\x01\x00\x03\x02h2\x00\x03\x00\x02\x00\x35", t);
    bad("a port of three bytes refused", b"\x00\x03\x00\x03\x00\x00\x35", t);
    bad("an empty alpn id refused", b"\x00\x01\x00\x01\x00", t);
    bad("an ipv4hint of five bytes refused", b"\x00\x04\x00\x05\x01\x02\x03\x04\x05", t);
    bad("no-default-alpn with a value refused", b"\x00\x02\x00\x01\x00", t);
    bad("a value past the end refused", b"\x00\x03\x00\x04\x00\x35", t);
    // alias mode: the parameters are ignored (RFC 9460 2.4.2)
    // about the most keys one record holds (10 000, all mandatory, each present): read in time
    let keys = 10_000u16;
    let mut many = vec![0u8, 0];
    many.extend_from_slice(&(2 * keys).to_be_bytes());
    for k in 0..keys {
        many.extend_from_slice(&(k + 100).to_be_bytes());
    }
    for k in 0..keys {
        many.extend_from_slice(&(k + 100).to_be_bytes());
        many.extend_from_slice(&[0, 0]);
    }
    let t0 = plat::time_us();
    let read = rdata_back(dns::TYPE_SVCB, &rd(1, &[0], &many)).map(|x| svc(&x.0).params.len());
    t.check("10 000 mandatory keys: read, in under a second", read == Ok(keys as usize + 1) && plat::time_us() - t0 < 1_000_000);
    t.check("alias mode with malformed parameters read", rdata_back(dns::TYPE_HTTPS, &rd(0, &foo, b"\x00\x03\x00\x01\x00")).is_ok());
    let mut compressed = rd(1, &[], &[]);
    compressed.extend_from_slice(&[0xC0, 12]);
    t.eq("a compressed target refused", rdata_back(dns::TYPE_SVCB, &compressed).map(|_| ()), Err(DnsErr::BadRecord));
}

fn svc(d: &RData) -> dns::Svcb {
    match d {
        RData::Svcb(s) | RData::Https(s) => s.clone(),
        _ => dns::Svcb { priority: 0, target: String::new(), params: Vec::new() },
    }
}

fn edns(t: &mut T) {
    let mut q = Message::query(5, "example.com", dns::TYPE_A, true);
    t.eq("no OPT, no EDNS", q.edns(), Ok(None));
    let mut e = dns::Edns::new(1232);
    e.dnssec_ok = true;
    e.options.push((dns::OPT_COOKIE, vec![1; 8]));
    q.set_edns(Some(&e));
    let b = q.to_bytes();
    t.eq("OPT on the wire: root, class 1232, DO", &b[b.len() - 23..b.len() - 12], &[0, 0, 41, 0x04, 0xd0, 0, 0, 0x80, 0, 0, 12][..]);
    t.eq("EDNS read back", Message::parse(&b).map(|m| m.edns()), Ok(Ok(Some(e.clone()))));
    q.set_edns(None);
    t.eq("EDNS removed", (q.edns(), q.additional.len()), (Ok(None), 0));
    let mut two = Message::query(5, "example.com", dns::TYPE_A, true);
    two.additional = vec![e.to_rr(), e.to_rr()];
    t.eq("two OPT records are an error", two.edns(), Err(DnsErr::BadRecord));
    let mut named = e.to_rr();
    named.name = String::from("example.com");
    let one = Message { additional: vec![named], ..Message::default() };
    t.eq("OPT not at the root is an error", one.edns(), Err(DnsErr::BadRecord));
    let broken = Rr { data: RData::Other(vec![0, 15, 0, 9, 1]), ..e.to_rr() };
    t.eq("options that do not fit are an error", Message { additional: vec![broken], ..Message::default() }.edns(), Err(DnsErr::BadRecord));
    // the extended RCODE: its upper eight bits in the OPT record
    let mut r = Message::reply_to(&Message::query(5, "example.com", dns::TYPE_A, true));
    let mut ext = dns::Edns::new(1232);
    ext.ext_rcode = 1;
    r.set_edns(Some(&ext));
    t.eq("BADVERS: RCODE 16", Message::parse(&r.to_bytes()).map(|m| m.rcode()), Ok(dns::RCODE_BADVERS));
    let mut ede = dns::Edns::new(1232);
    ede.options.push((dns::OPT_EDE, b"\x00\x12prohibited".to_vec()));
    t.eq("Extended DNS Error (RFC 8914)", ede.ede(), Some((18, String::from("prohibited"))));
}

/// a DNAME's RDATA is its target and nothing after it (RFC 6672 2.1)
fn dname_end(t: &mut T) {
    let msg = |rdata: Vec<u8>| {
        let mut m = Message::query(1, "d.test", dns::TYPE_DNAME, false);
        m.header.qr = true;
        m.answers.push(Rr { name: String::from("d.test"), rtype: dns::TYPE_DNAME, class: dns::CLASS_IN, ttl: 60, data: RData::Other(rdata) });
        m.to_bytes()
    };
    t.check("DNAME to the root", matches!(Message::parse(&msg(vec![0])), Ok(ref m) if matches!(m.answers[0].data, RData::Dname(_))));
    t.eq("DNAME with a byte after its target", Message::parse(&msg(vec![0, 255])).err(), Some(DnsErr::BadRecord));
}

/// an NSEC whose next name is a compression pointer, as Apple's mDNSResponder sends it (RFC 6762
/// 18.14): read, the name expanded; a pointer that leaves the record's data short is refused
fn nsec_compressed(t: &mut T) {
    let msg = |rdata: &[u8]| {
        let mut b = vec![0, 0, 0x84, 0, 0, 0, 0, 2, 0, 0, 0, 0];
        b.extend_from_slice(b"\x04host\x05local\x00");
        b.extend_from_slice(&[0, 1, 0, 1, 0, 0, 0, 120, 0, 4, 10, 0, 0, 1]);
        b.extend_from_slice(&[0xc0, 12, 0, 47, 0, 1, 0, 0, 0, 120, 0, rdata.len() as u8]);
        b.extend_from_slice(rdata);
        b
    };
    let m = Message::parse(&msg(&[0xc0, 12, 0, 1, 0x40]));
    t.check("NSEC with a compressed next name (mDNS)", m.as_ref().is_ok_and(|m| m.answers[1].data == RData::Nsec { next: String::from("host.local"), types: vec![dns::TYPE_A] }));
    t.check("NSEC with a full next name as before", Message::parse(&msg(b"\x04host\x05local\x00\x00\x01\x40")).is_ok_and(|m| matches!(m.answers[1].data, RData::Nsec { ref next, .. } if next == "host.local")));
    t.check("NSEC whose name runs past its data", Message::parse(&msg(&[0xc0])).is_err());
    let mut past = msg(&[0xc0]);
    past.extend_from_slice(&[12, 0, 0]);
    t.check("NSEC whose pointer takes a byte after its data", Message::parse(&past).is_err());
}
