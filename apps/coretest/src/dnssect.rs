// dnssect -- netpkt::dnssec against what others computed: the examples of RFC 8080 (Ed25519,
// Ed448: keys from their seeds, key tags, DS digests, the signatures of Errata ID 4935 made
// again), RFC 6605
// (ECDSA P-256 and P-384), RFC 5702 (RSA/SHA-512; the 512-bit RSA/SHA-256 key is below what
// crypto takes), RFC 5155 (NSEC3 hashes of Appendix A, the proofs of the responses of Appendix
// B), the policy of RFC 9905, the canonical order of RFC 4034 6.1 and the limits

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crypto::{b64, hex, unhex};
use netpkt::dns::{self as wire, Dnskey, Ds, Message, Nsec3, RData, Rr, Rrsig};
use netpkt::dnssec::{self as sec, Denial, DsDenial, Policy, Record};

use crate::T;

pub fn run(t: &mut T) {
    rfc8080(t);
    rfc6605(t);
    rfc5702(t);
    nsec3_hashes(t);
    rfc5155_proofs(t);
    order_and_names(t);
    policy(t);
    keytrap(t);
}

/// a record as dnssec::records reads it from a message
pub fn rec(owner: &str, ttl: u32, data: RData) -> Record {
    let mut m = Message::query(1, owner, data.rtype().unwrap_or(0), false);
    m.header.qr = true;
    m.answers.push(Rr::new(owner, ttl, data));
    let b = m.to_bytes();
    sec::records(&b).expect("message").answers.remove(0)
}

fn b64d(s: &str) -> Vec<u8> {
    b64::decode(&s.split_whitespace().collect::<String>()).expect("base64")
}

/// YYYYMMDDHHmmSS as seconds since 1970
pub fn time(s: &str) -> u32 {
    let n = |a: usize, b: usize| s[a..b].parse::<i64>().unwrap_or(0);
    let (y, m, d) = (n(0, 4), n(4, 6), n(6, 8));
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    (days * 86400 + n(8, 10) * 3600 + n(10, 12) * 60 + n(12, 14)) as u32
}

fn dnskey(owner: &str, flags: u16, alg: u8, key: Vec<u8>) -> Record {
    rec(owner, 3600, RData::Dnskey(Dnskey { flags, protocol: 3, algorithm: alg, key }))
}

#[allow(clippy::too_many_arguments)]
fn rrsig(owner: &str, covered: u16, alg: u8, labels: u8, exp: u32, inc: u32, tag: u16, signer: &str, sig: Vec<u8>) -> (Record, Rrsig) {
    let s = Rrsig { type_covered: covered, algorithm: alg, labels, original_ttl: 3600, expiration: exp, inception: inc, key_tag: tag, signer: String::from(signer), signature: sig };
    (rec(owner, 3600, RData::Rrsig(s.clone())), s)
}

/// one example: the key's tag and DS digest, its RRSIG over the RRset verified (and not with a
/// changed signature, not outside its time)
#[allow(clippy::too_many_arguments)]
fn example(t: &mut T, what: &str, key: &Record, tag: u16, ds: Option<(u8, &str)>, set: &[&Record], sig: &(Record, Rrsig), now: u32) {
    let RData::Dnskey(k) = &key.data else { return };
    t.eq(&alloc::format!("{} key tag", what), k.key_tag(), tag);
    if let Some((dt, digest)) = ds {
        let d = Ds { key_tag: tag, algorithm: k.algorithm, digest_type: dt, digest: unhex(digest).unwrap_or_default() };
        t.check(&alloc::format!("{} DS matches", what), sec::ds_matches(&d, key));
        let mut other = d.clone();
        other.digest[0] ^= 1;
        t.check(&alloc::format!("{} DS of another digest", what), !sec::ds_matches(&other, key));
    }
    let p = Policy::new();
    let sigs = [(&sig.0, &sig.1)];
    let mut budget = 8;
    t.check(&alloc::format!("{} RRSIG verifies", what), sec::verify_rrset(set, &sigs, &[key], now, &p, &mut budget).is_ok());
    let mut bad = sig.1.clone();
    bad.signature[5] ^= 0x10;
    let bad_rec = rec(&sig.0.name, 3600, RData::Rrsig(bad.clone()));
    t.eq(&alloc::format!("{} changed signature", what), sec::verify_rrset(set, &[(&bad_rec, &bad)], &[key], now, &p, &mut budget).err(), Some(sec::Fail::Signature));
    t.eq(&alloc::format!("{} after its expiration", what), sec::verify_rrset(set, &sigs, &[key], sig.1.expiration + 90_000, &p, &mut budget).err(), Some(sec::Fail::Time));
}

fn rfc8080(t: &mut T) {
    // (seed, DNSKEY key, tag, DS digest, RRSIG signature): RFC 8080 6.1 and 6.2 with the RRSIGs
    // of its verified Errata ID 4935 (the RFC's own lack the algorithm and counted the root as a
    // label: "MX 3 3600", so they verify nothing)
    let ed25519 = [
        ("ODIyNjAzODQ2MjgwODAxMjI2NDUxOTAyMDQxNDIyNjI=", "l02Woi0iS8Aa25FQkUd9RMzZHJpBoRQwAQEX1SxZJA4=", 3613u16,
         "3aa5ab37efce57f737fc1627013fee07bdf241bd10f3b1964ab55c78e79a304b",
         "oL9krJun7xfBOIWcGHi7mag5/hdZrKWw15jPGrHpjQeRAvTdszaPD+QLs3fx8A4M3e23mRZ9VrbpMngwcrqNAg=="),
        ("DSSF3o0s0f+ElWzj9E/Osxw8hLpk55chkmx0LYN5WiY=", "zPnZ/QwEe7S8C5SPz2OfS5RR40ATk2/rYnE9xHIEijs=", 35217,
         "401781b934e392de492ec77ae2e15d70f6575a1c0bc59c5275c04ebe80c6614c",
         "zXQ0bkYgQTEFyfLyi9QoiY6D8ZdYo4wyUhVioYZXFdT410QPRITQSqJSnzQoSm5poJ7gD7AQR0O7KuI5k2pcBg=="),
    ];
    let ed448 = [
        ("xZ+5Cgm463xugtkY5B0Jx6erFTXp13rYegst0qRtNsOYnaVpMx0Z/c5EiA9x8wWbDDct/U3FhYWA",
         "3kgROaDjrh0H2iuixWBrc8g2EpBBLCdGzHmn+G2MpTPhpj/OiBVHHSfPodx1FYYUcJKm1MDpJtIA", 9713u16,
         "6ccf18d5bc5d7fc2fceb1d59d17321402f2aa8d368048db93dd811f5cb2b19c7",
         "3cPAHkmlnxcDHMyg7vFC34l0blBhuG1qpwLmjInI8w1CMB29FkEAIJUA0amxWndkmnBZ6SKiwZSAxGILn/NBtOXft0+Gj7FSvOKxE/07+4RQvE581N3Aj/JtIyaiYVdnYtyMWbSNyGEY2213WKsJlwEA"),
        ("WEykD3ht3MHkU8iH4uVOLz8JLwtRBSqiBoM6fF72+Mrp/u5gjxuB1DV6NnPO2BlZdz4hdSTkOdOA",
         "kkreGWoccSDmUBGAe7+zsbG6ZAFQp+syPmYUurBRQc3tDjeMCJcVMRDmgcNLp5HlHAMy12VoISsA", 38353,
         "645ff078b3568f5852b70cb60e8e696cc77b75bfaaffc118cf79cbda1ba28af4",
         "E1/oLjSGIbmLny/4fcgM1z4oL6aqo+izT3urCyHyvEp4Sp8Syg1eI+lJ57CSnZqjJP41O/9l4m0AsQ4f7qI1gVnML8vWWiyW2KXhT9kuAICUSxv5OWbf81Rq7Yu60npabODB0QFPb/rkW3kUZmQ0YQUA"),
    ];
    let mx = rec("example.com", 3600, RData::Mx { pref: 10, host: String::from("mail.example.com") });
    let now = 1_439_000_000;
    for (i, (seed, key, tag, ds, sig)) in ed25519.iter().enumerate() {
        let mut s = [0u8; 32];
        s.copy_from_slice(&b64d(seed));
        let kp = crypto::ed25519::Keypair::from_seed(&s);
        t.eq("rfc8080 ed25519 key from its seed", b64::encode(&kp.public), String::from(*key));
        let k = dnskey("example.com", 257, sec::ALG_ED25519, b64d(key));
        let rs = rrsig("example.com", wire::TYPE_MX, sec::ALG_ED25519, 2, 1_440_021_600, 1_438_207_200, *tag, "example.com", b64d(sig));
        example(t, &alloc::format!("rfc8080 ed25519 {}", i + 1), &k, *tag, Some((2, ds)), &[&mx], &rs, now);
        // Ed25519 is deterministic: the same signature again
        let input = sec::signing_input(&[&mx], &rs.1).unwrap_or_default();
        t.eq("rfc8080 ed25519 signed again", b64::encode(&kp.sign(&input)), String::from(*sig));
    }
    for (i, (seed, key, tag, ds, sig)) in ed448.iter().enumerate() {
        let mut s = [0u8; 57];
        s.copy_from_slice(&b64d(seed));
        let kp = crypto::ed448::Keypair::from_seed(&s);
        t.eq("rfc8080 ed448 key from its seed", b64::encode(&kp.public), String::from(*key));
        let k = dnskey("example.com", 257, sec::ALG_ED448, b64d(key));
        let rs = rrsig("example.com", wire::TYPE_MX, sec::ALG_ED448, 2, 1_440_021_600, 1_438_207_200, *tag, "example.com", b64d(sig));
        example(t, &alloc::format!("rfc8080 ed448 {}", i + 1), &k, *tag, Some((2, ds)), &[&mx], &rs, now);
        let input = sec::signing_input(&[&mx], &rs.1).unwrap_or_default();
        t.eq("rfc8080 ed448 signed again", b64::encode(&kp.sign(&input)), String::from(*sig));
    }
}

fn rfc6605(t: &mut T) {
    use crypto::ecdsa::{self, Curve};
    let a = rec("www.example.net", 3600, RData::A(netpkt::Ipv4([192, 0, 2, 1])));
    // P-256 (6.1)
    let key = b64d("GojIhhXUN/u4v54ZQqGSnyhWJwaubCvTmeexv7bR6edbkrSqQpF64cYbcB7wNcP+e+MAnLr+Wi9xMWyQLc8NAA==");
    let public = ecdsa::public_key(Curve::P256, &b64d("GU6SnQ/Ou+xC5RumuIUIuJZteXT2z0O/ok1s38Et6mQ=")).unwrap_or_default();
    t.eq("rfc6605 p256 key from its private key", hex(public.get(1..).unwrap_or(&[])), hex(&key));
    let k = dnskey("example.net", 257, sec::ALG_ECDSAP256SHA256, key);
    let rs = rrsig("www.example.net", wire::TYPE_A, 13, 3, time("20100909100439"), time("20100812100439"), 55648, "example.net",
                   b64d("qx6wLYqmh+l9oCKTN6qIc+bw6ya+KJ8oMz0YP107epXAyGmt+3SNruPFKG7tZoLBLlUzGGus7ZwmwWep666VCw=="));
    example(t, "rfc6605 p256", &k, 55648, Some((2, "b4c8c1fe2e7477127b27115656ad6256f424625bf5c1e2770ce6d6e37df61d17")), &[&a], &rs, time("20100820000000"));
    // P-384 (6.2): its DS of SHA-384
    let key = b64d("xKYaNhWdGOfJ+nPrL8/arkwf2EY3MDJ+SErKivBVSum1w/egsXvSADtNJhyem5RCOpgQ6K8X1DRSEkrbYQ+OB+v8/uX45NBwY8rp65F6Glur8I/mlVNgF6W/qTI37m40");
    let public = ecdsa::public_key(Curve::P384, &b64d("WURgWHCcYIYUPWgeLmiPY2DJJk02vgrmTfitxgqcL4vwW7BOrbawVmVe0d9V94SR")).unwrap_or_default();
    t.eq("rfc6605 p384 key from its private key", hex(public.get(1..).unwrap_or(&[])), hex(&key));
    let k = dnskey("example.net", 257, sec::ALG_ECDSAP384SHA384, key);
    let rs = rrsig("www.example.net", wire::TYPE_A, 14, 3, time("20100909102025"), time("20100812102025"), 10771, "example.net",
                   b64d("/L5hDKIvGDyI1fcARX3z65qrmPsVz73QD1Mr5CEqOiLP95hxQouuroGCeZOvzFaxsT8Glr74hbavRKayJNuydCuzWTSSPdz7wnqXL5bdcJzusdnI0RSMROxxwGipWcJm"));
    example(t, "rfc6605 p384", &k, 10771, Some((4, "72d7b62976ce06438e9c0bf319013cf801f09ecc84b8d7e9495f27e305c6a9b0563a9b5f4d288405c3008a946df983d6")), &[&a], &rs, time("20100820000000"));
}

fn rfc5702(t: &mut T) {
    let a = rec("www.example.net", 3600, RData::A(netpkt::Ipv4([192, 0, 2, 91])));
    // RSA/SHA-512, 1024 bits (6.2)
    let k = dnskey("example.net", 256, sec::ALG_RSASHA512, b64d("AwEAAdHoNTOW+et86KuJOWRDp1pndvwb6Y83nSVXXyLA3DLroROUkN6X0O6pnWnjJQujX/AyhqFDxj13tOnD9u/1kTg7cV6rklMrZDtJCQ5PCl/D7QNPsgVsMu1J2Q8gpMpztNFLpPBz1bWXjDtaR7ZQBlZ3PFY12ZTSncorffcGmhOL"));
    let rs = rrsig("www.example.net", wire::TYPE_A, 10, 3, time("20300101000000"), time("20000101000000"), 3740, "example.net",
                   b64d("tsb4wnjRUDnB1BUi+t6TMTXThjVnG+eCkWqjvvjhzQL1d0YRoOe0CbxrVDYd0xDtsuJRaeUw1ep94PzEWzr0iGYgZBWm/zpq+9fOuagYJRfDqfReKBzMweOLDiNa8iP5g9vMhpuv6OPlvpXwm9Sa9ZXIbNl1MBGk0fthPgxdDLw="));
    example(t, "rfc5702 rsasha512", &k, 3740, None, &[&a], &rs, time("20261129000000"));
    // RSA/SHA-256, 512 bits (6.1): its tag; a key below 1024 bits verifies nothing here
    let k = dnskey("example.net", 256, sec::ALG_RSASHA256, b64d("AwEAAcFcGsaxxdgiuuGmCkVImy4h99CqT7jwY3pexPGcnUFtR2Fh36BponcwtkZ4cAgtvd4Qs8PkxUdp6p/DlUmObdk="));
    let RData::Dnskey(dk) = &k.data else { return };
    t.eq("rfc5702 rsasha256 key tag", dk.key_tag(), 9033);
    let rs = rrsig("www.example.net", wire::TYPE_A, 8, 3, time("20300101000000"), time("20000101000000"), 9033, "example.net",
                   b64d("kRCOH6u7l0QGy9qpC9l1sLncJcOKFLJ7GhiUOibu4teYp5VE9RncriShZNz85mwlMgNEacFYK/lPtPiVYP4bwg=="));
    let mut budget = 4;
    t.check("rfc5702 a 512-bit RSA key is refused", sec::verify_rrset(&[&a], &[(&rs.0, &rs.1)], &[&k], time("20261129000000"), &Policy::new(), &mut budget).is_err());
}

fn nsec3_hashes(t: &mut T) {
    // RFC 5155 Appendix A: salt aabbccdd, 12 iterations
    let salt = unhex("aabbccdd").unwrap_or_default();
    for (name, h) in [
        ("example", "0p9mhaveqvm6t7vbl5lop2u3t2rp3tom"),
        ("a.example", "35mthgpgcu1qg68fab165klnsnk3dpvl"),
        ("ai.example", "gjeqe526plbf1g8mklp59enfd789njgi"),
        ("ns1.example", "2t7b4g4vsa5smi47k61mv5bv1a22bojr"),
        ("ns2.example", "q04jkcevqvmu85r014c7dkba38o0ji5r"),
        ("w.example", "k8udemvp1j2f7eg6jebps17vp3n8i58h"),
        ("*.w.example", "r53bq7cc2uvmubfu5ocmm6pers9tk9en"),
        ("x.w.example", "b4um86eghhds6nea196smvmlo4ors995"),
        ("y.w.example", "ji6neoaepv8b5o6k4ev33abha8ht9fgc"),
        ("x.y.w.example", "2vptu5timamqttgl4luu9kg21e0aor3s"),
        ("xx.example", "t644ebqk9bibcna874givr6joj62mlhv"),
        // case does not matter: the name is hashed in lower case
        ("XX.Example", "t644ebqk9bibcna874givr6joj62mlhv"),
    ] {
        let w = sec::wire(name).unwrap_or_default();
        t.eq(&alloc::format!("rfc5155 H({})", name), wire::base32hex(&sec::nsec3_hash(&w, &salt, 12)).to_ascii_lowercase(), String::from(h));
    }
    t.eq("base32hex back", sec::unbase32hex(b"0p9mhaveqvm6t7vbl5lop2u3t2rp3tom").map(|v| v.len()), Some(20));
    t.check("base32hex: a letter past v", sec::unbase32hex(b"0p9mhaveqvm6t7vbl5lop2u3t2rp3toz").is_none());
}

/// the NSEC3 records of RFC 5155 Appendix B: (owner hash, flags, next hash, types)
type N3 = (&'static str, u8, &'static str, &'static str);

fn n3(h: &str, flags: u8, next: &str, types: &str) -> Record {
    let ts: Vec<u16> = types.split_whitespace().filter_map(wire::type_by_name).collect();
    let n = Nsec3 { hash: 1, flags, iterations: 12, salt: unhex("aabbccdd").unwrap_or_default(), next: sec::unbase32hex(next.as_bytes()).unwrap_or_default(), types: ts };
    rec(&alloc::format!("{}.example", h), 3600, RData::Nsec3(n))
}

fn rfc5155_proofs(t: &mut T) {
    let cases: [(&str, &str, &str, &[N3]); 7] = [
        ("B.1", "a.c.x.w.example", "A", &[("0p9mhaveqvm6t7vbl5lop2u3t2rp3tom", 1, "2t7b4g4vsa5smi47k61mv5bv1a22bojr", "MX DNSKEY NS SOA NSEC3PARAM RRSIG"), ("b4um86eghhds6nea196smvmlo4ors995", 1, "gjeqe526plbf1g8mklp59enfd789njgi", "MX RRSIG"), ("35mthgpgcu1qg68fab165klnsnk3dpvl", 1, "b4um86eghhds6nea196smvmlo4ors995", "NS DS RRSIG")]),
        ("B.2", "ns1.example", "MX", &[("2t7b4g4vsa5smi47k61mv5bv1a22bojr", 1, "2vptu5timamqttgl4luu9kg21e0aor3s", "A RRSIG")]),
        ("B.2.1", "y.w.example", "A", &[("ji6neoaepv8b5o6k4ev33abha8ht9fgc", 1, "k8udemvp1j2f7eg6jebps17vp3n8i58h", "")]),
        ("B.3", "mc.c.example", "MX", &[("35mthgpgcu1qg68fab165klnsnk3dpvl", 1, "b4um86eghhds6nea196smvmlo4ors995", "NS DS RRSIG"), ("0p9mhaveqvm6t7vbl5lop2u3t2rp3tom", 1, "2t7b4g4vsa5smi47k61mv5bv1a22bojr", "MX DNSKEY NS SOA NSEC3PARAM RRSIG")]),
        ("B.4", "a.z.w.example", "MX", &[("q04jkcevqvmu85r014c7dkba38o0ji5r", 1, "r53bq7cc2uvmubfu5ocmm6pers9tk9en", "A RRSIG")]),
        ("B.5", "a.z.w.example", "AAAA", &[("k8udemvp1j2f7eg6jebps17vp3n8i58h", 1, "kohar7mbb8dc2ce8a9qvl8hon4k53uhi", ""), ("q04jkcevqvmu85r014c7dkba38o0ji5r", 1, "r53bq7cc2uvmubfu5ocmm6pers9tk9en", "A RRSIG"), ("r53bq7cc2uvmubfu5ocmm6pers9tk9en", 1, "t644ebqk9bibcna874givr6joj62mlhv", "MX RRSIG")]),
        ("B.6", "example", "DS", &[("0p9mhaveqvm6t7vbl5lop2u3t2rp3tom", 1, "2t7b4g4vsa5smi47k61mv5bv1a22bojr", "MX DNSKEY NS SOA NSEC3PARAM RRSIG")]),    ];
    let zone = sec::wire("example").unwrap_or_default();
    // (what each proves: the example zone's NSEC3 all have opt-out, so an NXDOMAIN or a
    // wildcard's proof is insecure, as Unbound has it; NODATA and the empty non-terminal hold)
    let want = [Some(Denial::OptOut), Some(Denial::NoData), Some(Denial::NoData), Some(Denial::OptOut), None, Some(Denial::OptOut), Some(Denial::NoData)];
    for (i, (case, qname, qtype, recs)) in cases.iter().enumerate() {
        let rs: Vec<Record> = recs.iter().map(|(h, f, n, ty)| n3(h, *f, n, ty)).collect();
        let refs: Vec<&Record> = rs.iter().collect();
        let q = sec::wire(qname).unwrap_or_default();
        let qt = wire::type_by_name(qtype).unwrap_or(0);
        match *case {
            // a referral: the DS of c.example is denied by opt-out
            "B.3" => {
                let c = sec::wire("c.example").unwrap_or_default();
                t.eq("rfc5155 B.3 deny_ds", sec::deny_ds(&c, &refs, &zone), Ok(DsDenial::OptOut));
                t.eq("rfc5155 B.3 DS of c.example", sec::deny_nsec3(&c, wire::TYPE_DS, &refs, &zone), Ok(Denial::OptOut));
            }
            // a wildcard's answer: the next closer name z.w.example is covered (opt-out)
            "B.4" => {
                let ce = sec::wire("w.example").unwrap_or_default();
                t.eq("rfc5155 B.4 wildcard", sec::wildcard_nsec3(&q, &ce, &refs, &zone), Ok(Some(Denial::OptOut)));
                let other = sec::wire("x.example").unwrap_or_default();
                t.check("rfc5155 B.4 another encloser does not prove", sec::wildcard_nsec3(&q, &other, &refs, &zone).is_err());
            }
            _ => t.eq(&alloc::format!("rfc5155 {} {} {}", case, qname, qtype), sec::deny_nsec3(&q, qt, &refs, &zone), want[i].ok_or(sec::Fail::Proof)),
        }
        // one record less proves nothing (B.6 and the referral aside, which need one)
        if refs.len() > 1 {
            let fewer = &refs[1..];
            t.check(&alloc::format!("rfc5155 {} without its first NSEC3", case), sec::deny_nsec3(&q, qt, fewer, &zone) != want[i].ok_or(sec::Fail::Proof) || *case == "B.3");
        }
    }
    // B.2 asked for A (which ns1.example has) proves nothing
    let ns1 = sec::wire("ns1.example").unwrap_or_default();
    let r = n3("2t7b4g4vsa5smi47k61mv5bv1a22bojr", 1, "2vptu5timamqttgl4luu9kg21e0aor3s", "A RRSIG");
    t.eq("rfc5155 B.2 for a type that is there", sec::deny_nsec3(&ns1, wire::TYPE_A, &[&r], &zone), Err(sec::Fail::Proof));
    // more than 50 iterations: insecure without hashing
    let mut many = r.clone();
    if let RData::Nsec3(n) = &mut many.data {
        n.iterations = 51;
    }
    t.eq("nsec3 51 iterations", sec::deny_nsec3(&ns1, wire::TYPE_MX, &[&many], &zone), Ok(Denial::Iterations));
}

fn order_and_names(t: &mut T) {
    // RFC 4034 6.1's example, in canonical order
    let names = ["example", "a.example", "yljkjljk.a.example", "Z.a.example", "zABC.a.EXAMPLE", "z.example", "\\001.z.example", "*.z.example", "\\200.z.example"];
    let w: Vec<Vec<u8>> = names.iter().map(|n| sec::wire(n).unwrap_or_default()).collect();
    let mut sorted = w.clone();
    sorted.sort_by(|a, b| sec::canonical_cmp(a, b));
    t.eq("rfc4034 6.1 canonical order", sorted == w, true);
    t.eq("label count without the wildcard", sec::label_count(&sec::wire("*.z.example").unwrap_or_default()), 2);
    t.check("below or equal", sec::is_below_or_eq(&w[2], &w[1]) && sec::is_below_or_eq(&w[1], &w[1]) && !sec::is_below_or_eq(&w[1], &w[2]));
    t.check("no suffix match inside a label", !sec::is_below_or_eq(&sec::wire("xa.example").unwrap_or_default(), &w[1]));
    t.eq("wire and text", sec::text(&sec::wire("Www.Example.COM").unwrap_or_default()), String::from("www.example.com"));
    t.eq("the root", sec::text(&sec::wire(".").unwrap_or_default()), String::from("."));
    // the canonical RDATA: an MX's name in lower case; an NSEC's next name as it is (RFC 6840 5.1)
    let mx = rec("x.example", 60, RData::Mx { pref: 1, host: String::from("Mail.Example") });
    t.eq("canonical MX", hex(&mx.rdata), hex(&[&[0u8, 1][..], &sec::wire("mail.example").unwrap_or_default()].concat()));
    let nsec = rec("x.example", 60, RData::Nsec { next: String::from("Y.example"), types: vec![wire::TYPE_A] });
    t.check("canonical NSEC keeps the case", nsec.rdata.starts_with(b"\x01Y\x07example\x00"));
    let sig = rrsig("x.example", wire::TYPE_A, 13, 2, 2, 1, 7, "EXAMPLE", vec![1, 2, 3]).0;
    t.check("canonical RRSIG has its signer in lower case", sig.rdata[18..].starts_with(b"\x07example\x00"));
}

fn policy(t: &mut T) {
    let p = Policy::new();
    t.check("RFC 9905: RSA/SHA-1 not supported", !sec::alg_supported(sec::ALG_RSASHA1, &p) && !sec::alg_supported(sec::ALG_RSASHA1_NSEC3_SHA1, &p));
    let mut on = Policy::new();
    on.sha1 = true;
    t.check("RSA/SHA-1 with the switch", sec::alg_supported(sec::ALG_RSASHA1, &on) && sec::alg_supported(sec::ALG_RSASHA1_NSEC3_SHA1, &on));
    t.check("the others supported", [8, 10, 13, 14, 15, 16].iter().all(|&a| sec::alg_supported(a, &p)));
    t.check("DSA, RSA/MD5, GOST and unknown ones not", [1, 3, 6, 12, 17, 253, 254].iter().all(|&a| !sec::alg_supported(a, &on)));
    t.check("DS digests: SHA-1 still checked (RFC 9905), SHA-256, SHA-384; GOST not", sec::digest_supported(1) && sec::digest_supported(2) && sec::digest_supported(4) && !sec::digest_supported(3));
}

/// KeyTrap (CVE-2023-50387): many keys of one tag and many signatures cost the budget, not hours
fn keytrap(t: &mut T) {
    let mx = rec("example.com", 3600, RData::Mx { pref: 10, host: String::from("mail.example.com") });
    let keys: Vec<Record> = (0..40u8).map(|i| dnskey("example.com", 257, sec::ALG_ED25519, crypto::ed25519::Keypair::from_seed(&[i; 32]).public.to_vec())).collect();
    // all of one tag would be the attack; the budget counts every computation either way
    let tag = |k: &Record| match &k.data {
        RData::Dnskey(d) => d.key_tag(),
        _ => 0,
    };
    let sigs: Vec<(Record, Rrsig)> = keys.iter().take(20).map(|k| rrsig("example.com", wire::TYPE_MX, 15, 2, u32::MAX / 2, 1, tag(k), "example.com", vec![0; 64])).collect();
    let refs: Vec<&Record> = keys.iter().collect();
    let sigs: Vec<(&Record, &Rrsig)> = sigs.iter().map(|(r, s)| (r, s)).collect();
    let mut budget = 10;
    let start = plat::time_us();
    let r = sec::verify_rrset(&[&mx], &sigs, &refs, 1_000_000_000, &Policy::new(), &mut budget);
    t.eq("keytrap: the budget runs out", (r.err(), budget), (Some(sec::Fail::Budget), 0));
    // an RRSIG of no labels (a wildcard at the root) over a name of two: checked, not a panic
    // (net_fuzz found it)
    let zero = rrsig("example.com", wire::TYPE_MX, 15, 0, u32::MAX / 2, 1, tag(&keys[0]), "example.com", vec![0; 64]);
    let mut budget = 4;
    t.eq("an RRSIG of 0 labels", sec::verify_rrset(&[&mx], &[(&zero.0, &zero.1)], &refs, 1_000_000_000, &Policy::new(), &mut budget).err(), Some(sec::Fail::Signature));
    t.check("keytrap: quickly", plat::time_us() - start < 2_000_000);
}
