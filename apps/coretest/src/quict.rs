// quict -- checks of QUIC without I/O: netpkt::quic against RFC 9001's examples (the Initial
// secrets and keys, a Retry, a short header of ChaCha20-Poly1305), its frames and transport
// parameters read back; then a client and a server of netpkt::quic with netio's TLS in QUIC's mode
// through each other in memory: the handshake, streams both ways with flow control, 1 MB through
// windows, losses, Retry, 0-RTT with a ticket and its refusal, key updates both ways, a client's
// migration and NAT rebinding, connection IDs, the idle timeout, CONNECTION_CLOSE, a stateless
// reset, Version Negotiation; refusals of a peer's frames made by hand

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use netpkt::quic::crypto::{self as qc, HeaderKey, Keys, PacketKey};
use netpkt::quic::endpoint::{self, Action, Policy, Tokens};
use netpkt::quic::frame::{self, Frame};
use netpkt::quic::packet;
use netpkt::quic::params::Params;
use netpkt::quic::{Addr, Config, Conn, Early, Event, Rd, StreamError};

use crate::T;

fn hx(s: &str) -> Vec<u8> {
    crypto::unhex(s).unwrap_or_default()
}

/// Net::run calls that used up their budget of steps without the network coming to rest
static EXHAUSTED: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// a hand-driven send loop's step: past 10,000 at one simulated time it is counted as a run out
/// of its budget (EXHAUSTED) and stops, rather than hang
fn spun(n: &mut u32) -> bool {
    *n += 1;
    if *n > 10_000 {
        EXHAUSTED.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        return true;
    }
    false
}

pub fn run(t: &mut T) {
    let parts: [(&str, fn(&mut T)); 12] = [
        ("vectors", vectors),
        ("frames", frames),
        ("params", params),
        ("handshake", handshake),
        ("streams", streams),
        ("losses", losses),
        ("retry", retry),
        ("zero_rtt", zero_rtt),
        ("key_updates", key_updates),
        ("migration", migration),
        ("closing", closing),
        ("netio", netio_part),
    ];
    // --part NAME runs one of them (one that is none: a failure, not a run that checked nothing)
    let only = plat::arg_value("--part");
    if let Some(o) = only.as_deref() {
        if !parts.iter().any(|(n, _)| *n == o) {
            return t.check(&format!("quic: --part {} names a part", o), false);
        }
    }
    for (name, f) in parts {
        if only.as_deref().is_none_or(|o| o == name) {
            f(t);
        }
    }
    t.eq("quic: no simulated network ran out of its budget of steps", EXHAUSTED.load(core::sync::atomic::Ordering::Relaxed), 0);
}

// ------------------------------------------------------------------ RFC 9001's examples

fn vectors(t: &mut T) {
    // A.1: the Initial secrets of DCID 0x8394c8f03e515708
    let dcid = hx("8394c8f03e515708");
    let (c, s) = qc::initial_secrets(&dcid);
    t.eq("quic A.1: client_initial_secret", crypto::hex(&c), String::from("c00cf151ca5be075ed0ebfb5c80323c42d6b7db67881289af4008f1f6c357aea"));
    t.eq("quic A.1: server_initial_secret", crypto::hex(&s), String::from("3c199828fd139efd216c155ad844cc81fb82fa8d7446fa7d78be803acdda951b"));
    let mut k = [0u8; 16];
    qc::expand_label(crypto::HashAlg::Sha256, &c, "quic key", &mut k);
    t.eq("quic A.1: the client's key", crypto::hex(&k), String::from("1f369613dd76d5467730efcbe3b1a22d"));
    let mut iv = [0u8; 12];
    qc::expand_label(crypto::HashAlg::Sha256, &c, "quic iv", &mut iv);
    t.eq("quic A.1: the client's iv", crypto::hex(&iv), String::from("fa044b2f42a3fd3b46fb255c"));
    qc::expand_label(crypto::HashAlg::Sha256, &c, "quic hp", &mut k);
    t.eq("quic A.1: the client's hp", crypto::hex(&k), String::from("9f50449e04a0e810283a1e9933adedd2"));
    qc::expand_label(crypto::HashAlg::Sha256, &s, "quic key", &mut k);
    t.eq("quic A.1: the server's key", crypto::hex(&k), String::from("cf3a5331653c364c88f0f379b6067e37"));
    qc::expand_label(crypto::HashAlg::Sha256, &s, "quic iv", &mut iv);
    t.eq("quic A.1: the server's iv", crypto::hex(&iv), String::from("0ac1493ca1905853b0bba03e"));
    qc::expand_label(crypto::HashAlg::Sha256, &s, "quic hp", &mut k);
    t.eq("quic A.1: the server's hp", crypto::hex(&k), String::from("c206b8d9b9f0f37644430b490eeaa314"));

    // A.4: a Retry for the client of A.2
    let retry = packet::retry(&dcid, &[], &hx("f067a5502a4262b5"), b"token", 0x0f);
    t.eq("quic A.4: the Retry and its integrity tag", crypto::hex(&retry), String::from("ff000000010008f067a5502a4262b5746f6b656e04a265ba2eff4d829058fb3f0f2496ba"));
    t.check("quic A.4: the tag checks", packet::retry_valid(&retry, &dcid));
    t.check("quic A.4: not for another DCID", !packet::retry_valid(&retry, &hx("8394c8f03e515709")));

    // A.5: a short header of ChaCha20-Poly1305, packet number 654360564, a PING
    let secret = hx("9ac312a7f877468ebe69422748ad00a15443f18203a07d6060f688f30f21632b");
    let mut k32 = [0u8; 32];
    qc::expand_label(crypto::HashAlg::Sha256, &secret, "quic key", &mut k32);
    t.eq("quic A.5: key", crypto::hex(&k32), String::from("c6d98ff3441c3fe1b2182094f69caa2ed4b716b65488960a7a984979fb23e1c8"));
    qc::expand_label(crypto::HashAlg::Sha256, &secret, "quic hp", &mut k32);
    t.eq("quic A.5: hp", crypto::hex(&k32), String::from("25a282b9e82f06f21f488917a4fc8f1b73573685608597d0efcb076b0ab7a7a4"));
    let ku = qc::next_secret(qc::TLS_CHACHA20_POLY1305_SHA256, &secret);
    t.eq("quic A.5: ku", crypto::hex(&ku), String::from("1223504755036d556342ee9361d253421a826c9ecdf3c7148684b36b714881f9"));
    let keys = Keys::new(qc::TLS_CHACHA20_POLY1305_SHA256, &secret);
    t.check("quic A.5: keys", keys.is_some());
    if let Some(keys) = keys {
        let pn = 654_360_564u64;
        let mut p = hx("4200bff4");
        let mut body = alloc::vec![0x01u8];
        let tag = keys.packet.seal(pn, &p, &mut body);
        p.extend_from_slice(&body);
        p.extend_from_slice(&tag);
        packet::protect(&mut p, 1, 3, &keys.header);
        t.eq("quic A.5: the protected packet", crypto::hex(&p), String::from("4cfe4189655e5cd55c41f69080575d7999c25a5bfb"));
        let mut q = p.clone();
        let ql = q.len();
        let un = packet::unprotect(&mut q, 1, ql, &keys.header);
        t.eq("quic A.5: the header unprotected", un, Some((3, 0xbff4)));
        let full = packet::decode_pn(Some(654_360_564 - 1), 0xbff4, 3);
        t.eq("quic A.5: the packet number recovered", full, pn);
    }
    // A.3 of RFC 9000: packet number recovery
    t.eq("quic RFC 9000 A.3: decode_pn", packet::decode_pn(Some(0xa82f30ea), 0x9b32, 2), 0xa82f9b32);
    t.eq("quic RFC 9000 A.2: pn_len of a distance of 2^16 needs 3 bytes", packet::pn_len(0xac5c02, Some(0xabe8b3)), 2);
    t.eq("quic RFC 9000 A.2: pn_len past it", packet::pn_len(0xace8fe, Some(0xabe8b3)), 3);
    // AES header protection and the AEAD both ways
    let hk = HeaderKey::new(qc::TLS_AES_128_GCM_SHA256, &c);
    let pk = PacketKey::new(qc::TLS_AES_256_GCM_SHA384, &hx("00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff"));
    t.check("quic: keys of AES-128 and AES-256", hk.is_some() && pk.is_some());
    if let Some(pk) = pk {
        let mut d = Vec::from(&b"hello quic"[..]);
        let tag = pk.seal(7, b"aad", &mut d);
        let mut bad = d.clone();
        t.check("quic: AES-256-GCM opens what it sealed", pk.open(7, b"aad", &mut d, &tag) && d == b"hello quic");
        t.check("quic: not with another packet number", !pk.open(8, b"aad", &mut bad, &tag));
    }
}

fn frames(t: &mut T) {
    let mut out = Vec::new();
    let ranges = alloc::vec![(90u64, 100u64), (50, 80), (10, 20)];
    frame::put_ack(&mut out, &ranges, 1234);
    t.eq("quic frames: ACK's length as computed", out.len(), frame::ack_len(&ranges, 1234));
    // an ACK of 300 ranges (it fits in a datagram): every one of them is read
    let many: Vec<(u64, u64)> = (0..300u64).rev().map(|i| (i * 3, i * 3)).collect();
    let mut b = Vec::new();
    frame::put_ack(&mut b, &many, 0);
    let read = frame::parse(&mut netpkt::quic::Rd::new(&b));
    t.check("quic frames: an ACK of 300 ranges, all read", matches!(&read, Ok(Frame::Ack { ranges, .. }) if ranges.len() == 300) && b.len() < 1200);
    // loss by time counts from when a packet went: a clock near 0 makes nothing lost early
    let mut sp = netpkt::quic::recovery::Space::default();
    let sent = |time: u64| netpkt::quic::recovery::SentPacket { time, size: 100, ack_eliciting: true, in_flight: true, frames: Vec::new(), cc_gen: 0 };
    sp.on_sent(0, sent(0));
    sp.on_sent(1, sent(200));
    let r = sp.on_ack(&[(1, 1)], 0, 200, &mut netpkt::quic::recovery::Rtt::default(), 0);
    t.check("quic recovery: packet 0 not lost 200 us after it went (time threshold by elapsed time)", r.lost.is_empty());
    // an ACK that names a packet declared lost before: its send time comes back once
    // (Space::take_late), nothing of the packets in flight changes
    let mut sl = netpkt::quic::recovery::Space::default();
    for pn in 0..6u64 {
        sl.on_sent(pn, sent(100 + pn));
    }
    let r = sl.on_ack(&[(4, 5)], 0, 110, &mut netpkt::quic::recovery::Rtt::default(), 0);
    let lost: Vec<u64> = r.lost.iter().map(|(pn, _)| *pn).collect();
    let in_flight = sl.ack_eliciting_in_flight;
    let late = sl.take_late(&[(1, 1)]);
    let again = sl.take_late(&[(1, 1)]);
    t.check(&format!("quic recovery: a late ACK of a lost packet gives its send time, once, and leaves the packets in flight (lost {lost:?}, {late:?} then {again:?}, in flight {in_flight} then {})", sl.ack_eliciting_in_flight), lost.contains(&1) && late == alloc::vec![101] && again.is_empty() && sl.ack_eliciting_in_flight == in_flight);
    // more lost packets than lost_times keeps: the times it lets go are known as a span in
    // which a late ACK may have gone unseen (no run across it judged on that), not forgotten
    let mut so = netpkt::quic::recovery::Space::default();
    let many = netpkt::quic::recovery::MAX_LOST_TIMES as u64 + 10;
    for pn in 0..many + 3 {
        so.on_sent(pn, sent(1000 + pn));
    }
    let r = so.on_ack(&[(many, many + 2)], 0, 1100, &mut netpkt::quic::recovery::Rtt::default(), 0);
    let kept = so.lost_times.len();
    t.check(&format!("quic recovery: past MAX_LOST_TIMES the lost times let go are kept as a span ({} lost, {kept} kept, span {:?}): a late ACK there may break a run", r.lost.len(), so.lost_evicted), r.lost.len() as u64 == many && kept == netpkt::quic::recovery::MAX_LOST_TIMES && so.lost_unknown_between(1000, 1003) && !so.lost_unknown_between(1000 + many, 1000 + many + 5));
    // ... an ACK of one let go (not seen: its time is not kept), then the space's keys go: the
    // span stays, a run of losses of another space across it is still not judged
    let late = so.take_late(&[(2, 2)]);
    let _ = so.discard();
    t.check(&format!("quic recovery: ... the span outlasts the space's keys (an ACK of a packet let go came unseen: {late:?})"), late.is_empty() && so.lost_times.is_empty() && so.lost_unknown_between(1000, 1003));
    // a packet sent under an earlier path's congestion state: acknowledged, no RTT sample for
    // the path in use now
    let mut sg = netpkt::quic::recovery::Space::default();
    sg.on_sent(1, sent(100));
    let mut rtt = netpkt::quic::recovery::Rtt::default();
    let r = sg.on_ack(&[(1, 1)], 0, 50_000, &mut rtt, 1);
    let mut sh = netpkt::quic::recovery::Space::default();
    sh.on_sent(1, sent(100));
    let mut rtt2 = netpkt::quic::recovery::Rtt::default();
    let r2 = sh.on_ack(&[(1, 1)], 0, 50_000, &mut rtt2, 0);
    t.check("quic recovery: a packet of an earlier path is acknowledged without an RTT sample (one of this path samples it)", r.acked.len() == 1 && !r.rtt_sample && rtt.first.is_none() && r2.rtt_sample && rtt2.first.is_some());
    // a stream reset after its FIN was acknowledged: done only once the RESET_STREAM is
    let mut st = netpkt::quic::stream::SendStream::new(1 << 20);
    st.write(&[1u8; 100], 1 << 20);
    st.finish();
    st.on_sent(0, 50, false);
    st.on_sent(50, 50, true);
    st.on_acked(50, 50, true);
    st.do_reset(0);
    let before = st.done();
    st.reset_acked = true;
    t.check("quic streams: a reset stream is done when its RESET_STREAM is acknowledged, not its FIN", !before && st.done());
    // a receive window of one byte: read, it is renewed
    let mut rs = netpkt::quic::stream::RecvStream::new(1);
    let _ = rs.on_data(0, b"a", false);
    let mut one = [0u8; 4];
    let _ = rs.read(&mut one);
    t.check("quic streams: a window of one byte, read: MAX_STREAM_DATA again", rs.max_pending && rs.max == 2);
    // a lost piece of the sending half: what of it was acknowledged since does not go again, the gaps
    // between do, whatever lies before it
    let mut ls = netpkt::quic::stream::SendStream::new(1000);
    ls.write(&[0; 100], 1000);
    while let Some((o, n, f)) = ls.next(100, 1000) {
        ls.on_sent(o, n, f);
    }
    for (a, n) in [(2, 2), (6, 2), (20, 10), (40, 5), (60, 20)] {
        ls.on_acked(a, n, false);
    }
    ls.on_lost(15, 55, false);
    let mut again = Vec::new();
    while let Some((o, n, f)) = ls.next(100, 1000) {
        again.push((o, n));
        ls.on_sent(o, n, f);
    }
    ls.on_lost(22, 5, false);
    t.eq("quic streams: a lost piece goes again but for what was acknowledged since", (again, ls.next(100, 1000)), (alloc::vec![(15, 5), (30, 10), (45, 15)], None));
    // an offset whose end no u64 holds: past our limit, as any other; an empty piece at the limit is none
    let mut far = netpkt::quic::stream::RecvStream::new(100);
    let got = [far.on_data(u64::MAX, b"x", false), far.on_data(u64::MAX, b"", false), far.on_data(100, b"x", false), far.on_data(100, b"", false)];
    t.eq("quic streams: data whose end is past 2^64 is FLOW_CONTROL_ERROR, an empty piece at the limit is taken", got, [Err(netpkt::quic::FLOW_CONTROL_ERROR), Err(netpkt::quic::FLOW_CONTROL_ERROR), Err(netpkt::quic::FLOW_CONTROL_ERROR), Ok(100)]);
    // ACK-only packets the peer never acknowledges do not pile up
    let mut sp = netpkt::quic::recovery::Space::default();
    for pn in 0..(netpkt::quic::recovery::MAX_IN_FLIGHT_PACKETS as u64 + 100) {
        sp.on_sent(pn, netpkt::quic::recovery::SentPacket { time: pn, size: 30, ack_eliciting: false, in_flight: false, frames: Vec::new(), cc_gen: 0 });
    }
    t.check("quic recovery: ACK-only packets kept at most MAX_IN_FLIGHT_PACKETS", sp.sent.len() <= netpkt::quic::recovery::MAX_IN_FLIGHT_PACKETS);
    // persistent congestion over two losses (an ACK's, then a timer's) with none acknowledged
    // between them; an acknowledged one between breaks it
    let lost = |pn: u64, time: u64| alloc::vec![(pn, netpkt::quic::recovery::SentPacket { time, size: 1200, ack_eliciting: true, in_flight: true, frames: Vec::new(), cc_gen: 0 })];
    let mut sp = netpkt::quic::recovery::Space::default();
    let first = sp.persistent_over(&lost(5, 1_000), Some(10), 100_000, &|_, _| false).is_some();
    let second = sp.persistent_over(&lost(9, 200_000), Some(10), 100_000, &|_, _| false).is_some();
    let mut sb = netpkt::quic::recovery::Space::default();
    let _ = sb.persistent_over(&lost(5, 1_000), Some(10), 100_000, &|_, _| false).is_some();
    sb.note_acked(&[(7, 7)], None);
    let broken = sb.persistent_over(&lost(9, 200_000), Some(10), 100_000, &|_, _| false).is_some();
    t.check("quic recovery: persistent congestion over two losses apart, broken by an ACK between them", !first && second && !broken);
    // an RTT sample needs an ack-eliciting packet of the path in use among the newly acknowledged: one
    // of the path before beside an ACK-only packet of this one (the largest) gives none
    let sample = |old_eliciting: bool, new_eliciting: bool, aside: bool| {
        let mut s = netpkt::quic::recovery::Space::default();
        let mut rtt = netpkt::quic::recovery::Rtt::default();
        let mut pkt = |pn: u64, cc_gen: u64, el: bool, aside: bool| s.on_sent(pn, netpkt::quic::recovery::SentPacket { time: 1000, size: 50, ack_eliciting: el, in_flight: el, frames: if aside { alloc::vec![netpkt::quic::recovery::Sent::Aside] } else { Vec::new() }, cc_gen });
        pkt(5, 0, old_eliciting, false);
        pkt(6, 1, new_eliciting, aside);
        s.on_ack(&[(5, 6)], 0, 21_000, &mut rtt, 1).rtt_sample
    };
    t.eq("quic recovery: an RTT sample only from an ack-eliciting packet of the path in use (old one's alone, this one's, one on the path left)", [sample(true, false, false), sample(true, true, false), sample(false, true, false), sample(false, true, true)], [false, true, true, false]);
    // persistent congestion over losses of two packet number spaces (RFC 9002 7.6.2): a Handshake
    // packet of 10 ms and a 1-RTT one of 200 ms, the limit 100 ms, either found first; not with one
    // acknowledged between them, of two congestion states, before the first RTT sample, with an MTU
    // probe, after one space's keys went
    let two = |pn: u64, time: u64| alloc::vec![(pn, netpkt::quic::recovery::SentPacket { time, size: 1200, ack_eliciting: true, in_flight: true, frames: Vec::new(), cc_gen: 0 })];
    let cross = |a: (usize, u64), b: (usize, u64), acked: Option<u64>, change: &dyn Fn(&mut netpkt::quic::recovery::Cross, &mut Vec<(u64, netpkt::quic::recovery::SentPacket)>)| {
        let mut x = netpkt::quic::recovery::Cross::default();
        let broken = |f: u64, t: u64| acked.is_some_and(|k| f < k && k < t);
        let first = x.over(a.0, &two(1, a.1), Some(5), 100_000, &broken);
        let mut l = two(2, b.1);
        change(&mut x, &mut l);
        (first, x.over(b.0, &l, Some(5), 100_000, &broken))
    };
    let same = |_: &mut netpkt::quic::recovery::Cross, _: &mut Vec<(u64, netpkt::quic::recovery::SentPacket)>| {};
    let found = [cross((1, 10_000), (2, 200_000), None, &same), cross((2, 200_000), (1, 10_000), None, &same)];
    t.eq("quic recovery: persistent congestion over losses of two spaces", found, [(None, Some((10_000, 200_000))); 2]);
    let none = [
        cross((1, 10_000), (2, 200_000), Some(50_000), &same),
        cross((1, 10_000), (2, 100_000), None, &same),
        cross((1, 3), (2, 200_000), None, &same),
        cross((1, 10_000), (1, 200_000), None, &same),
        cross((1, 10_000), (2, 200_000), None, &|_, l| l[0].1.cc_gen = 1),
        cross((1, 10_000), (2, 200_000), None, &|_, l| l[0].1.frames = alloc::vec![netpkt::quic::recovery::Sent::MtuProbe(1452, 0)]),
        cross((1, 10_000), (2, 200_000), None, &|x, _| x.drop_space(1)),
        cross((1, 10_000), (2, 200_000), None, &|x, _| x.acked(1, &[(4, 9), (0, 1)])),
    ];
    t.eq("quic recovery: ... not with an ACK between them, within the limit, before the first sample, of one space, of another path, with an MTU probe, after the space's keys went, with the first one acknowledged after all", none, [(None, None); 8]);
    let still = [cross((1, 10_000), (2, 200_000), None, &|x, _| x.acked(2, &[(0, 9)])), cross((1, 10_000), (2, 200_000), None, &|x, _| x.acked(1, &[(2, 9)]))];
    t.eq("quic recovery: ... an ACK of the same number in another space, or of others in its own, takes none away", still, [(None, Some((10_000, 200_000))); 2]);
    // an ACK whose highest packet has no record any more (an ACK-only one let go): it is new all the same,
    // and the packets far below it are lost; again it says nothing
    let mut s = netpkt::quic::recovery::Space::default();
    let mut rtt = netpkt::quic::recovery::Rtt::default();
    // (2: an ACK alone, not in flight: no loss, RFC 9002 6.1; 3: an ACK with padding, in flight)
    for (pn, el, fl) in [(1u64, true, true), (2, false, false), (3, false, true), (9, false, false)] {
        s.on_sent(pn, netpkt::quic::recovery::SentPacket { time: 1000 + pn, size: 50, ack_eliciting: el, in_flight: fl, frames: Vec::new(), cc_gen: 0 });
    }
    s.sent.remove(&9);
    let seen: Vec<(bool, usize, Vec<u64>)> = (0..2).map(|_| s.on_ack(&[(9, 9)], 0, 2000, &mut rtt, 0)).map(|a| (a.new, a.acked.len(), a.lost.iter().map(|l| l.0).collect())).collect();
    t.eq("quic recovery: an ACK of a packet whose record is gone finds the losses below it (new, records, lost)", seen, alloc::vec![(true, 0, alloc::vec![1, 3]), (false, 0, Vec::new())]);
    t.eq("quic recovery: an ACK alone below them is no loss, its record gone, its send time kept for a late ACK", (s.sent.contains_key(&2), s.take_late(&[(2, 2)])), (false, alloc::vec![1002]));
    // nor does one that is still to be acknowledged set the loss timer: a packet in flight does
    let timer = |in_flight: bool| {
        let mut s = netpkt::quic::recovery::Space::default();
        for (pn, fl) in [(1u64, in_flight), (2, true)] {
            s.on_sent(pn, netpkt::quic::recovery::SentPacket { time: 1000, size: 50, ack_eliciting: fl, in_flight: fl, frames: Vec::new(), cc_gen: 0 });
        }
        let lost = s.on_ack(&[(2, 2)], 0, 1100, &mut netpkt::quic::recovery::Rtt::default(), 0).lost.len();
        (lost, s.loss_time.is_some())
    };
    t.eq("quic recovery: the loss timer is for packets in flight (lost, timer; in flight, not)", [timer(true), timer(false)], [(0, true), (0, false)]);
    // a lost MTU probe is neither of the two (RFC 9000 14.4): before a loss, after one; its ACK
    // between two losses parts them as any
    let probe = |pn: u64, time: u64| {
        let mut l = lost(pn, time);
        l[0].1.frames = alloc::vec![netpkt::quic::recovery::Sent::MtuProbe(1452, 0), netpkt::quic::recovery::Sent::Ping];
        l
    };
    let over = |a: &[(u64, netpkt::quic::recovery::SentPacket)], acked: Option<u64>, b: &[(u64, netpkt::quic::recovery::SentPacket)]| {
        let mut s = netpkt::quic::recovery::Space::default();
        let x = s.persistent_over(a, Some(10), 100_000, &|_, _| false);
        if let Some(pn) = acked {
            s.note_acked(&[(pn, pn)], None);
        }
        x.or(s.persistent_over(b, Some(10), 100_000, &|_, _| false))
    };
    let both: Vec<_> = probe(5, 1_000).into_iter().chain(lost(6, 50_000)).chain(probe(9, 200_000)).collect();
    let got = [over(&probe(5, 1_000), None, &lost(9, 200_000)), over(&lost(5, 1_000), None, &probe(9, 200_000)), over(&both, None, &lost(10, 140_000)), over(&lost(5, 1_000), Some(7), &lost(9, 200_000)), over(&lost(5, 1_000), None, &lost(9, 200_000))];
    t.eq("quic recovery: a lost MTU probe is no end of persistent congestion", got, [None, None, None, None, Some((1_000, 200_000))]);
    // the run's first packet (5) acknowledged late: no run begins there, 9 lost later is the
    // start of another, not persistent congestion with 5
    let mut sl5 = netpkt::quic::recovery::Space::default();
    let _ = sl5.persistent_over(&lost(5, 1_000), Some(10), 100_000, &|_, _| false);
    sl5.note_acked(&[(5, 5)], None);
    let late5 = sl5.persistent_over(&lost(9, 200_000), Some(10), 100_000, &|_, _| false).is_some();
    t.check("quic recovery: a run whose first loss is acknowledged late is no run (the next loss begins another)", !late5);
    // 5 and 6 lost (1 and 2 ms), then 5 acknowledged late: the run goes on from 6, and 9 lost at
    // 200 ms is persistent congestion with 6
    let mut s56 = netpkt::quic::recovery::Space::default();
    let five_six: Vec<_> = lost(5, 1_000).into_iter().chain(lost(6, 2_000)).collect();
    let _ = s56.persistent_over(&five_six, Some(10), 100_000, &|_, _| false);
    s56.note_acked(&[(5, 5)], None);
    let from6 = s56.persistent_over(&lost(9, 200_000), Some(10), 100_000, &|_, _| false);
    t.check(&format!("quic recovery: a run's first loss acknowledged late, its next loss begins the run ({from6:?})"), from6 == Some((2_000, 200_000)));
    // 5 lost at 1 ms, 6 at 50 ms (the run's), then an acknowledgement of another space's packet
    // sent at 20 ms comes to be known, and 9 is lost at 160 ms: 5-9 is broken, but 6-9 is not
    // and long enough -- persistent congestion with 6
    let mut sr = netpkt::quic::recovery::Space::default();
    let _ = sr.persistent_over(&lost(5, 1_000), Some(10), 100_000, &|_, _| false);
    let _ = sr.persistent_over(&lost(6, 50_000), Some(10), 100_000, &|_, _| false);
    let later = sr.persistent_over(&lost(9, 160_000), Some(10), 100_000, &|a, b| a < 20_000 && b > 20_000);
    t.check(&format!("quic recovery: a break between the run's start and a loss: its earliest later loss not broken from it begins the run ({later:?})"), later == Some((50_000, 160_000)));
    // 7 acknowledged before the timer finds 5 lost (no run yet): 9 lost later is no run with 5
    let mut sc = netpkt::quic::recovery::Space::default();
    for (pn, time) in [(5u64, 1_000u64), (7, 2_000), (9, 200_000)] {
        sc.on_sent(pn, lost(pn, time).remove(0).1);
    }
    sc.sent.remove(&7);
    sc.note_acked(&[(7, 7)], None);
    sc.sent.remove(&5);
    let a = sc.persistent_over(&lost(5, 1_000), Some(10), 100_000, &|_, _| false).is_some();
    sc.sent.remove(&9);
    let b = sc.persistent_over(&lost(9, 200_000), Some(10), 100_000, &|_, _| false).is_some();
    t.check("quic recovery: an ACK above a loss that came before its run began breaks the run too", !a && !b);
    // 5 and 7 lost by the timer, then a late ACK of 7 (out of `sent` already): it breaks the
    // run too, 9 lost later begins no persistent congestion with 5
    let mut sd = netpkt::quic::recovery::Space::default();
    for (pn, time) in [(5u64, 1_000u64), (7, 2_000), (9, 200_000)] {
        sd.on_sent(pn, lost(pn, time).remove(0).1);
    }
    sd.sent.remove(&5);
    sd.sent.remove(&7);
    let both: Vec<_> = lost(5, 1_000).into_iter().chain(lost(7, 2_000)).collect();
    let a = sd.persistent_over(&both, Some(10), 100_000, &|_, _| false).is_some();
    let late = sd.on_ack(&[(7, 7)], 0, 210_000, &mut netpkt::quic::recovery::Rtt::default(), 0);
    sd.note_acked(&[(7, 7)], None);
    sd.sent.remove(&9);
    let b = sd.persistent_over(&lost(9, 200_000), Some(10), 100_000, &|_, _| false).is_some();
    t.check("quic recovery: a late ACK of a packet declared lost breaks the run as well", !a && late.acked.is_empty() && !b);
    // losses at 1, 200 and 400 ms in one batch, each pair past the duration: an acknowledgement
    // of another space's packet sent at 100 ms breaks the first pair, the search goes on from
    // the second loss (the second pair establishes it); without it the first pair does
    let three: Vec<_> = lost(5, 1_000).into_iter().chain(lost(6, 200_000)).chain(lost(7, 400_000)).collect();
    let cross = |a: u64, b: u64| a < 100_000 && b > 100_000;
    let over = netpkt::quic::recovery::Space::default().persistent_over(&three, Some(10), 100_000, &cross);
    let plain = netpkt::quic::recovery::Space::default().persistent_over(&three, Some(10), 100_000, &|_, _| false);
    t.check(&format!("quic recovery: an ACK of another space breaks the first pair of losses, the next pair still establishes persistent congestion ({over:?}, without it {plain:?})"), over == Some((200_000, 400_000)) && plain == Some((1_000, 200_000)));
    // 5 to 8 lost (1 to 4 ms), then a late ACK of 7: it parts 5 and 6 from what comes after, but
    // not 8, and 9 lost at 200 ms is persistent congestion with 8
    let mut s58 = netpkt::quic::recovery::Space::default();
    let four: Vec<_> = (5..9u64).flat_map(|pn| lost(pn, (pn - 4) * 1000)).collect();
    let early = s58.persistent_over(&four, Some(10), 100_000, &|_, _| false);
    s58.note_acked(&[(7, 7)], None);
    let kept: Vec<u64> = s58.run.keys().copied().collect();
    let from8 = s58.persistent_over(&lost(9, 200_000), Some(10), 100_000, &|_, _| false);
    t.check(&format!("quic recovery: a late ACK within a run leaves the losses above it to pair with the next (kept {kept:?}, {early:?}, then {from8:?})"), early.is_none() && kept == [8] && from8 == Some((4_000, 200_000)));
    // losses at 1 and 90 ms, then an ACK of a packet of another space sent at 50 ms, then one at
    // 200 ms: the pair of 90 and 200 stands; the same with the ACK of one sent at 90 ms itself (not
    // between the two); with the ACK at 95 ms no pair does
    let late_break = |at: u64| {
        let mut s = netpkt::quic::recovery::Space::default();
        let a = s.persistent_over(&lost(5, 1_000), Some(10), 100_000, &|_, _| false);
        let b = s.persistent_over(&lost(6, 90_000), Some(10), 100_000, &|_, _| false);
        (a.or(b), s.persistent_over(&lost(7, 200_000), Some(10), 100_000, &|f, t| f < at && at < t))
    };
    let (at50, at90, at95) = (late_break(50_000), late_break(90_000), late_break(95_000));
    t.check(&format!("quic recovery: an ACK learnt of between two ACKs' losses breaks only the pairs around it (at 50 ms {at50:?}, at 90 ms {at90:?}, at 95 ms {at95:?})"), at50 == (None, Some((90_000, 200_000))) && at90 == at50 && at95 == (None, None));
    // a loss of the congestion state of another path (before a move) pairs with none of this one's
    let mut sg = netpkt::quic::recovery::Space::default();
    let _ = sg.persistent_over(&lost(5, 1_000), Some(10), 100_000, &|_, _| false);
    let mut other = lost(9, 200_000);
    other[0].1.cc_gen = 1;
    let mixed = sg.persistent_over(&other, Some(10), 100_000, &|_, _| false);
    let own = sg.persistent_over(&lost(10, 210_000), Some(10), 100_000, &|_, _| false);
    t.check(&format!("quic recovery: losses pair within one path's congestion state only ({mixed:?}, then its own {own:?})"), mixed.is_none() && own == Some((1_000, 210_000)));
    // the search against every pair looked at by hand: random ACKs (late ones too), losses by ACK
    // and by the timer, and acknowledged send times of another space learnt in any order -- the
    // two agree at every step until a run is persistent, and what is found is such a pair
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    let (mut agree, mut steps, mut persistent, mut largest) = (true, 0u32, 0u32, 0usize);
    for _ in 0..3000 {
        use netpkt::quic::recovery::{Rtt, SentPacket, Space};
        const LONG: u64 = 60_000;
        let (mut s, mut rtt, mut now) = (Space::default(), Rtt::default(), 1_000u64);
        rtt.update(5_000, 0, 0);
        // the packets: send time, lost, acknowledged; the other space's acknowledged times
        let mut sent: Vec<(u64, bool, bool)> = Vec::new();
        let mut cross: Vec<u64> = Vec::new();
        'run: for _ in 0..40 {
            for _ in 0..rnd(4) {
                now += 1 + rnd(12_000);
                s.on_sent(sent.len() as u64, SentPacket { time: now, size: 1200, ack_eliciting: true, in_flight: true, frames: Vec::new(), cc_gen: 0 });
                sent.push((now, false, false));
            }
            if sent.is_empty() {
                continue;
            }
            now += rnd(4_000);
            if rnd(6) == 0 {
                // (the same microsecond as one of this space's now and then)
                cross.push(if rnd(3) == 0 { sent[rnd(sent.len() as u64) as usize].0 } else { now.saturating_sub(rnd(80_000)) });
            }
            let lost = if rnd(3) == 0 {
                s.detect_lost(now, &rtt)
            } else {
                let lo = rnd(sent.len() as u64);
                let hi = (lo + rnd(2)).min(sent.len() as u64 - 1);
                let r = s.on_ack(&[(lo, hi)], 0, now, &mut rtt, 0);
                for pn in lo..=hi {
                    sent[pn as usize].2 = true;
                }
                s.note_acked(&[(lo, hi)], r.lost.iter().map(|l| l.0).min());
                r.lost
            };
            for (pn, _) in &lost {
                sent[*pn as usize].1 = true;
            }
            if lost.is_empty() {
                continue;
            }
            let apart = |a: usize, b: usize| (a + 1..b).any(|i| sent[i].2) || cross.iter().any(|&c| sent[a].0 < c && c < sent[b].0);
            let gone = |i: usize| !sent[i].1 || sent[i].2;
            let pair = |a: usize, b: usize| !gone(a) && !gone(b) && sent[b].0 - sent[a].0 > LONG && !apart(a, b);
            let by_hand = (0..sent.len()).any(|a| (a + 1..sent.len()).any(|b| pair(a, b)));
            let got = s.persistent_over(&lost, Some(0), LONG, &|f, t| cross.iter().any(|&c| f < c && c < t));
            let sound = got.is_none_or(|(f, t)| (0..sent.len()).any(|a| sent[a].0 == f && (a + 1..sent.len()).any(|b| sent[b].0 == t && pair(a, b))));
            agree &= got.is_some() == by_hand && sound;
            steps += 1;
            largest = largest.max(s.run.len());
            if got.is_some() {
                persistent += 1;
                break 'run;
            }
        }
    }
    t.check(&format!("quic recovery: persistent congestion found as by every pair looked at ({steps} steps of losses, {persistent} runs persistent, at most {largest} losses kept)"), agree && steps > 3000 && persistent > 100);
    // a run broken long ago keeps no acknowledgement history below the packets in flight
    let mut se = netpkt::quic::recovery::Space::default();
    se.on_sent(5, lost(5, 1_000).remove(0).1);
    se.sent.remove(&5);
    let _ = se.persistent_over(&lost(5, 1_000), Some(10), 100_000, &|_, _| false).is_some();
    se.note_acked(&[(6, 6)], None);
    se.on_sent(10_000, lost(10_000, 5_000).remove(0).1);
    for i in 0..200u64 {
        se.note_acked(&[(100 + 2 * i, 100 + 2 * i)], None);
    }
    t.check(&format!("quic recovery: after a broken run the ACK history stays bounded ({} ranges)", se.acked_rec.len()), se.acked_rec.len() <= 1);
    // a huge ACK Delay: no overflow, the sample taken as it came
    let mut rtt = netpkt::quic::recovery::Rtt::default();
    rtt.update(500, 0, 1);
    // (1003: a sum or difference that wrapped would show in the eighth)
    rtt.update(1003, u64::MAX, 2);
    t.eq("quic recovery: an ACK Delay of u64::MAX does not overflow the RTT (the sample taken whole)", rtt.smoothed, (7 * 500 + 1003) / 8);
    // a short header read with a connection ID length past 20 (or one that would overflow): none
    t.check("quic packet: parse with a connection ID length of 21 or usize::MAX: none", packet::parse(&[0x40; 40], 21).is_none() && packet::parse(&[0x40; 40], usize::MAX).is_none());
    // ACK_ECN keeps its counts; a Version Negotiation without versions is none
    let ecn = Frame::Ack { ranges: alloc::vec![(5, 9)], delay: 3, ecn: Some([1, 2, 3]) };
    let mut b = Vec::new();
    frame::put(&mut b, &ecn);
    t.check("quic frames: ACK_ECN written with its three counts", frame::parse(&mut netpkt::quic::Rd::new(&b)).as_ref() == Ok(&ecn));
    t.check("quic packets: a Version Negotiation with no version is refused", packet::versions(&[]).is_none() && packet::versions(&[0, 0, 0, 1]).is_some());
    let all = [
        Frame::Ping,
        Frame::ResetStream { id: 4, code: 9, final_size: 1000 },
        Frame::StopSending { id: 8, code: 3 },
        Frame::Crypto { offset: 70000, data: b"hs" },
        Frame::NewToken(b"tok"),
        Frame::Stream { id: 0, offset: 5, data: b"abc", fin: true },
        Frame::Stream { id: 1 << 40, offset: 0, data: b"", fin: false },
        Frame::MaxData(1 << 40),
        Frame::MaxStreamData { id: 2, max: 77 },
        Frame::MaxStreams { bidi: false, max: 3 },
        Frame::DataBlocked(5),
        Frame::StreamDataBlocked { id: 6, limit: 9 },
        Frame::StreamsBlocked { bidi: true, limit: 100 },
        Frame::NewConnectionId { seq: 3, retire_prior_to: 1, cid: &[1, 2, 3, 4, 5, 6, 7, 8], token: [7; 16] },
        Frame::RetireConnectionId(2),
        Frame::PathChallenge([1; 8]),
        Frame::PathResponse([2; 8]),
        Frame::Close { app: false, code: 0xa, frame_type: 0x08, reason: b"why" },
        Frame::Close { app: true, code: 0x100, frame_type: 0, reason: b"" },
        Frame::HandshakeDone,
    ];
    for f in all.iter() {
        frame::put(&mut out, f);
    }
    let mut r = Rd::new(&out);
    let first = frame::parse(&mut r);
    let got_ranges = match &first {
        Ok(Frame::Ack { ranges, delay, .. }) => Some((ranges.clone(), *delay)),
        _ => None,
    };
    t.eq("quic frames: ACK read back", got_ranges, Some((ranges.clone(), 1234)));
    let mut ok = true;
    for f in all.iter() {
        let g = frame::parse(&mut r);
        if g.as_ref() != Ok(f) {
            ok = false;
        }
    }
    t.check("quic frames: every kind written and read back", ok && r.is_empty());
    // refusals
    let bad = |b: &[u8]| frame::parse(&mut Rd::new(b)).err().map(|e| e.code);
    t.eq("quic frames: an unknown type", bad(&[0x21]), Some(netpkt::quic::FRAME_ENCODING_ERROR));
    t.eq("quic frames: a type not in its shortest form", bad(&[0x40, 0x01]), Some(netpkt::quic::PROTOCOL_VIOLATION));
    t.eq("quic frames: an ACK range below 0", bad(&[0x02, 5, 0, 0, 6]), Some(netpkt::quic::FRAME_ENCODING_ERROR));
    t.eq("quic frames: STREAM data cut short", bad(&[0x0a, 0, 5, 1, 2]), Some(netpkt::quic::FRAME_ENCODING_ERROR));
    t.eq("quic frames: MAX_STREAMS past 2^60", bad(&[0x12, 0xd0, 0, 0, 0, 0, 0, 0, 1]), Some(netpkt::quic::FRAME_ENCODING_ERROR));
    t.eq("quic frames: NEW_CONNECTION_ID with retire_prior_to past seq", bad(&[0x18, 1, 2, 1, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), Some(netpkt::quic::FRAME_ENCODING_ERROR));
    t.eq("quic frames: an empty NEW_TOKEN", bad(&[0x07, 0]), Some(netpkt::quic::FRAME_ENCODING_ERROR));
    t.check("quic frames: which packets carry what", frame::allowed(packet::Kind::Initial, &Frame::Ping) && !frame::allowed(packet::Kind::Handshake, &Frame::Stream { id: 0, offset: 0, data: b"", fin: false }) && !frame::allowed(packet::Kind::ZeroRtt, &Frame::Ack { ranges: alloc::vec![(0, 0)], delay: 0, ecn: None }));
}

fn params(t: &mut T) {
    let p = Params {
        original_dcid: Some(hx("0102030405060708")),
        max_idle_timeout: 30000,
        stateless_reset_token: Some([9; 16]),
        initial_max_data: 1 << 20,
        initial_max_streams_bidi: 100,
        max_ack_delay: 20,
        initial_scid: Some(hx("aabb")),
        ..Params::default()
    };
    let b = p.encode(Some(5));
    t.eq("quic params: read back (a reserved one skipped)", Params::decode(&b, true).ok(), Some(p.clone()));
    t.check("quic params: a server's parameter from a client is refused", Params::decode(&b, false).is_err());
    let mut twice = Vec::new();
    twice.extend_from_slice(&[0x01, 0x01, 0x05, 0x01, 0x01, 0x05]);
    t.check("quic params: a parameter twice", Params::decode(&twice, true).is_err());
    t.check("quic params: max_udp_payload_size below 1200", Params::decode(&[0x03, 0x02, 0x44, 0x00], true).is_err());
    t.check("quic params: ack_delay_exponent above 20", Params::decode(&[0x0a, 0x01, 21], true).is_err());
    t.check("quic params: active_connection_id_limit below 2", Params::decode(&[0x0e, 0x01, 1], true).is_err());
    t.check("quic params: an integer with bytes after it", Params::decode(&[0x04, 0x02, 0x01, 0x00], true).is_err());
}

// ------------------------------------------------------------------ in memory

const NOW0: u64 = 1_000_000_000;

fn caddr() -> Addr {
    Addr::v4([10, 0, 0, 1], 50000)
}

fn saddr() -> Addr {
    Addr::v4([10, 0, 0, 2], 443)
}

/// a link-local address by an interface (a client's, seen by a server)
fn ll(zone: u32) -> Addr {
    Addr::v6([0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], 50000).zoned(zone)
}

struct Net {
    c: Conn,
    s: Option<Conn>,
    now: u64,
    tokens: Tokens,
    retry: bool,
    scfg: netio::tls::ServerConfig,
    qcfg: Config,
    /// the client's address as the server sees it (NAT rebinding changes it)
    from: Addr,
    /// datagrams so far each way, and which to drop
    sent_c: usize,
    sent_s: usize,
    drop: fn(bool, usize) -> bool,
    log: Vec<String>,
    /// the client's send buffer, and the lengths of its datagrams that begin with an Initial
    cbuf: usize,
    initials: Vec<usize>,
    /// another address of the server's (its preferred one) that reaches it
    alias: Option<Addr>,
    /// the server's address the client's last datagram came to: its answers come from there; and how
    /// many came from the other
    local: Addr,
    from_alias: usize,
}

fn pki() -> crate::tlst::Pki {
    crate::tlst::pki(91)
}

fn server_cfg(p: &crate::tlst::Pki, tickets: Option<Arc<netio::tls::Tickets>>) -> netio::tls::ServerConfig {
    let mut s = netio::tls::ServerConfig::new(p.server.clone());
    s.alpn = alloc::vec![String::from("hq-interop")];
    s.tickets = tickets;
    s.early_data = 1;
    s
}

fn client_tls(p: &crate::tlst::Pki, sessions: Option<Arc<netio::tls::Sessions>>, early: bool) -> alloc::boxed::Box<dyn netpkt::quic::Handshake> {
    let cfg = netio::tls::ClientConfig { alpn: alloc::vec![String::from("hq-interop")], sessions, ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
    alloc::boxed::Box::new(netio::tls::Conn::quic_client(cfg, early))
}

fn qcfg(f: impl FnOnce(&mut Config)) -> Config {
    let mut c = Config::default();
    f(&mut c);
    c
}

fn seed(n: u8) -> [u8; 32] {
    [n; 32]
}

impl Net {
    fn new(p: &crate::tlst::Pki, qcfg: Config, sessions: Option<Arc<netio::tls::Sessions>>, early: bool, tickets: Option<Arc<netio::tls::Tickets>>) -> Net {
        let c = Conn::client(qcfg.clone(), client_tls(p, sessions, early), saddr(), seed(1), NOW0);
        Net { c, s: None, now: NOW0, tokens: Tokens::new([5; 32]), retry: false, scfg: server_cfg(p, tickets), qcfg, from: caddr(), sent_c: 0, sent_s: 0, drop: |_, _| false, log: Vec::new(), cbuf: 1500, initials: Vec::new(), alias: None, local: saddr(), from_alias: 0 }
    }

    /// datagrams both ways until neither side has anything to send; then the clock moves to
    /// the next timer (at most `ms` milliseconds in all)
    fn run(&mut self, ms: u64) {
        let end = self.now + ms * 1000;
        let mut buf = alloc::vec![0u8; 1500];
        let mut spins = 0u64;
        // every send and every timer counts against one budget: a side that sends at the same
        // simulated time without end ends the run as one out of timers does
        const BUDGET: u64 = 4_000_000;
        'steps: for _ in 0..200_000 {
            let mut moved = false;
            while let Some((n, to)) = self.c.send(&mut buf[..self.cbuf], self.now) {
                if buf[0] & 0xf0 == 0xc0 {
                    self.initials.push(n);
                }
                spins += 1;
                if spins >= BUDGET {
                    break 'steps;
                }
                if spins % 100_000 == 0 {
                    plat::write_stdout(format!("SPIN client sends {} at {} len {} first {:02x} stats {:?}\n", spins, self.now, n, buf[0], self.c.stats()).as_bytes());
                }
                moved = true;
                self.sent_c += 1;
                if to != saddr() && Some(to) != self.alias && self.s.as_ref().is_none_or(|s| to != s.peer()) {
                    continue;
                }
                if (self.drop)(true, self.sent_c) {
                    continue;
                }
                self.local = if Some(to) == self.alias { to } else { saddr() };
                let mut d = buf[..n].to_vec();
                self.to_server(&mut d);
            }
            if let Some(s) = self.s.as_mut() {
                while let Some((n, to)) = s.send(&mut buf, self.now) {
                    spins += 1;
                    if spins >= BUDGET {
                        break 'steps;
                    }
                    if spins % 100_000 == 0 {
                        plat::write_stdout(format!("SPIN server sends {} at {} len {} first {:02x} stats {:?}\n", spins, self.now, n, buf[0], s.stats()).as_bytes());
                    }
                    moved = true;
                    self.sent_s += 1;
                    if (self.drop)(false, self.sent_s) {
                        continue;
                    }
                    if to != self.from {
                        // the old address (a migration): nobody there
                        continue;
                    }
                    let mut d = buf[..n].to_vec();
                    self.from_alias += (Some(self.local) == self.alias) as usize;
                    self.c.recv(&mut d, self.local, self.now);
                }
            }
            if moved {
                continue;
            }
            let next = [self.c.timeout(), self.s.as_ref().and_then(|s| s.timeout())].into_iter().flatten().min();
            spins += 1;
            if spins >= BUDGET {
                break 'steps;
            }
            if spins % 100_000 == 0 {
                plat::write_stdout(format!("SPIN timers {} at {} c {:?} s {:?}\n  c: {}\n  s: {}\n", spins, self.now, self.c.timeout(), self.s.as_ref().and_then(|s| s.timeout()), self.c.debug_state(), self.s.as_ref().map(|s| s.debug_state()).unwrap_or_default()).as_bytes());
            }
            match next {
                Some(at) if at <= end => {
                    self.now = self.now.max(at);
                    self.c.on_timeout(self.now);
                    if let Some(s) = self.s.as_mut() {
                        s.on_timeout(self.now);
                    }
                }
                _ => {
                    self.now = self.now.max(end);
                    return;
                }
            }
        }
        // out of steps: said here (with the timers and state) rather than as a later check's
        // failure, and counted for run()'s last check
        EXHAUSTED.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        plat::write_stdout(format!("quic Net::run out of its budget at {}: c {:?} s {:?}\n  c: {}\n  s: {}\n", self.now, self.c.timeout(), self.s.as_ref().and_then(|s| s.timeout()), self.c.debug_state(), self.s.as_ref().map(|s| s.debug_state()).unwrap_or_default()).as_bytes());
    }

    fn to_server(&mut self, d: &mut [u8]) {
        if self.s.is_none() {
            let policy = Policy { tokens: &self.tokens, retry: self.retry, reset_key: &self.qcfg.reset_key, may_reset: true };
            match endpoint::unknown(d, &self.from, &policy, self.now / 1000, [3; 32]) {
                Action::Accept(first) => {
                    let tls = alloc::boxed::Box::new(netio::tls::Conn::quic_server(self.scfg.clone()));
                    self.s = Some(Conn::server(self.qcfg.clone(), tls, &first, seed(2), self.now));
                    self.log.push(String::from("accept"));
                }
                Action::Answer(mut a) => {
                    self.log.push(format!("answer {}", a.len()));
                    self.c.recv(&mut a, saddr(), self.now);
                    return;
                }
                Action::Drop => {
                    self.log.push(String::from("drop"));
                    return;
                }
            }
        }
        if let Some(s) = self.s.as_mut() {
            s.recv(d, self.from, self.now);
        }
    }

    fn server(&mut self) -> &mut Conn {
        self.s.as_mut().expect("a server connection")
    }

    fn connected(&mut self) -> bool {
        self.c.is_established() && self.s.as_ref().is_some_and(|s| s.is_established())
    }
}

/// the peer's connection IDs a debug_state lists (remote_seqs)
fn seqs(state: &str) -> Vec<u64> {
    state.split("remote_seqs [").nth(1).and_then(|r| r.split(']').next()).map(|l| l.split(", ").filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default()
}

fn has(ev: &[Event], f: impl Fn(&Event) -> bool) -> bool {
    ev.iter().any(f)
}

fn handshake(t: &mut T) {
    let p = pki();
    let mut n = Net::new(&p, Config::default(), None, false, None);
    // in memory no time passes: the handshake needs no timer
    n.run(0);
    let no_timer = n.connected();
    n.run(2000);
    if !n.connected() {
        let ce = n.c.take_events();
        let se = n.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
        plat::write_stdout(format!("DEBUG log {:?}\nclient {:?} {:?}\nserver {:?}\nsent {} {}\n", n.log, ce, n.c.stats(), se, n.sent_c, n.sent_s).as_bytes());
    }
    t.check("quic: the handshake completes on both sides", n.connected());
    let ce = n.c.take_events();
    t.check("quic: the client's Connected", has(&ce, |e| *e == Event::Connected));
    t.check("quic: the handshake is confirmed on both sides", n.c.is_confirmed() && n.s.as_ref().is_some_and(|s| s.is_confirmed()));
    t.eq("quic: ALPN", n.c.alpn(), Some(Vec::from(&b"hq-interop"[..])));
    let se = n.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
    t.check("quic: the server issued connection IDs", se.iter().filter(|e| matches!(e, Event::CidNew(_))).count() >= 3);
    t.check("quic: the client's Initial DCID is no longer routed", has(&se, |e| matches!(e, Event::CidRetired(_))));
    t.check("quic: the handshake needs no timer (no packet lost, none waited for)", no_timer);
    // a Handshake packet proves the address it came from (RFC 9000 8.1): one from another address leaves
    // the server's limit of three times what came from the client's, the client's own lifts it
    {
        let mut m = Net::new(&p, Config::default(), None, false, None);
        let mut buf = alloc::vec![0u8; 1500];
        // (allowance in debug_state: 2^30 once validated)
        let free = |m: &Net| m.s.as_ref().map(|s| s.debug_state().contains(" allowance 1073741824 "));
        let mut spins = 0u32;
        // the client's Initial, the server's flight to the client
        while let Some((k, _)) = m.c.send(&mut buf, m.now) {
            if spun(&mut spins) {
                break;
            }
            m.to_server(&mut buf[..k].to_vec());
        }
        let (from, now) = (m.from, m.now);
        while let Some((k, _)) = m.s.as_mut().and_then(|s| s.send(&mut buf, now)) {
            if spun(&mut spins) {
                break;
            }
            m.c.recv(&mut buf[..k], saddr(), now);
        }
        let before = free(&m);
        // the client's answer has its Handshake packets, all of it from another address
        let other = Addr::v4([10, 0, 0, 77], 4242);
        let mut flight = 0;
        while let Some((k, _)) = m.c.send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            if let Some(s) = m.s.as_mut() {
                s.recv(&mut buf[..k], other, now);
            }
            flight += 1;
        }
        let from_other = free(&m);
        // its next ones come from where its Initial did
        m.run(3000);
        t.check(&format!("quic: a Handshake packet validates the address it came from alone (validated before {before:?}, after {flight} from another address {from_other:?}, then from {from:?} {:?})", free(&m)), flight > 0 && before == Some(false) && from_other == Some(false) && free(&m) == Some(true) && m.connected());
    }
    // a ClientHello with a session id (TLS over TCP's middlebox compatibility) is PROTOCOL_VIOLATION in QUIC
    // (RFC 9001 8.4), one without is taken
    {
        use netpkt::quic::{Handshake, Level};
        let ccfg = netio::tls::ClientConfig { alpn: alloc::vec![String::from("hq-interop")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
        let mut c = netio::tls::Conn::quic_client(ccfg, false);
        let _ = c.start(alloc::vec![0x04, 0x01, 0x10], [0; 32]);
        let hello = c.write(Level::Initial);
        let answer = |h: &[u8]| {
            let mut s = netio::tls::Conn::quic_server(server_cfg(&p, None));
            let _ = s.start(alloc::vec![0x04, 0x01, 0x10], [0; 32]);
            s.read(Level::Initial, h).map_err(|e| e.code())
        };
        // type, length (3), version (2), random (32), the session id's length
        let mut with = hello.clone();
        with.splice(38..39, [2, 7, 7]);
        let len = with.len() - 4;
        with[1..4].copy_from_slice(&(len as u32).to_be_bytes()[1..]);
        t.eq("quic: a ClientHello with a session id is PROTOCOL_VIOLATION, one without is taken", (hello.get(38), answer(&hello), answer(&with)), (Some(&0), Ok(()), Err(netpkt::quic::PROTOCOL_VIOLATION)));
    }
    // a ClientHello that cannot be made (a server name past 64 KB): the connection closes at
    // once, not after a timeout
    let long_name = "a".repeat(70_000);
    let huge = netio::tls::ClientConfig { alpn: alloc::vec![String::from("hq-interop")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), &long_name) };
    let mut c = Conn::client(Config::default(), alloc::boxed::Box::new(netio::tls::Conn::quic_client(huge, false)), saddr(), seed(1), NOW0);
    t.check("quic: a ClientHello that cannot be made closes the connection at once", c.is_closing() && has(&c.take_events(), |e| matches!(e, Event::Closed { by_peer: false, .. })));
    // a buffer under 1200 bytes: no Initial goes into it (its data waits for room)
    let mut m = Net::new(&p, Config::default(), None, false, None);
    m.cbuf = 1199;
    m.run(0);
    let none_small = m.sent_c == 0;
    m.cbuf = 1500;
    m.run(2000);
    t.check("quic: no Initial into a buffer of 1199 bytes, the handshake once there is room", none_small && m.connected() && m.initials.iter().all(|&k| k == 1200));
    // both sides' max_idle_timeout 0: no idle timeout once the handshake is done
    let zero = qcfg(|c| { c.idle_timeout_ms = 0; });
    let mut m = Net::new(&p, zero, None, false, None);
    m.run(2000);
    m.run(120_000);
    t.check("quic: max_idle_timeout 0 on both sides: no idle timeout (alive after 2 minutes, no timer)", m.connected() && m.c.timeout().is_none() && m.s.as_ref().is_some_and(|s| s.timeout().is_none()));
    // the client's Finished (Handshake CRYPTO) held back by the pacer: the pacer's timer is set
    // for it (not only for 1-RTT data), and it goes when that fires
    let mut hp = Net::new(&p, Config::default(), None, false, None);
    let now = hp.now;
    let mut buf = alloc::vec![0u8; 1500];
    let mut spins = 0u32;
    while let Some((k, _)) = hp.c.send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        let mut d = buf[..k].to_vec();
        hp.to_server(&mut d);
    }
    let mut flight = Vec::new();
    let mut spins = 0u32;
    while let Some((k, _)) = hp.server().send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        flight.push(buf[..k].to_vec());
    }
    hp.c.test_hold_pacer(now + 300);
    for d in flight.iter_mut() {
        hp.c.recv(d, saddr(), now);
    }
    // (what goes now has no Finished: the server's handshake is not done by it)
    let mut spins = 0u32;
    while let Some((k, _)) = hp.c.send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        hp.to_server(&mut buf[..k].to_vec());
    }
    let (timer, before) = (hp.c.timeout(), hp.server().is_confirmed());
    // the timer: the Finished goes, the server has it
    hp.now = timer.unwrap_or(now);
    let later = hp.now;
    hp.c.on_timeout(later);
    let mut spins = 0u32;
    while let Some((k, _)) = hp.c.send(&mut buf, later) {
        if spun(&mut spins) {
            break;
        }
        hp.to_server(&mut buf[..k].to_vec());
    }
    let after = hp.server().is_confirmed();
    t.check(&format!("quic: the client's Finished held back by the pacer: the pacer's timer for it ({timer:?}, now {now}), and it goes then (the server's handshake done {before}, then {after})"), timer == Some(now + 300) && !before && after);
    // a client with nothing in flight whose address the server has not validated (it acknowledged the
    // first part of the server's flight, the server's parameters in it, in a Handshake packet, and
    // the rest was lost): its PTO counts from its last packet (RFC 9002 6.2.2.1), with an idle
    // timeout or none.  (a long certificate chain, so that the flight is several datagrams)
    let mut long = pki();
    for _ in 0..8 {
        let ca = long.ca.der.clone();
        long.server.chain.push(ca);
    }
    let mut anchors = Vec::new();
    for idle in [0u64, 30_000] {
        let mut w = Net::new(&long, qcfg(|c| { c.idle_timeout_ms = idle; }), None, false, None);
        let now = w.now;
        let mut spins = 0u32;
        while let Some((k, _)) = w.c.send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            w.to_server(&mut buf[..k].to_vec());
        }
        let mut flight = Vec::new();
        let mut spins = 0u32;
        while let Some((k, _)) = w.server().send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            flight.push(buf[..k].to_vec());
        }
        // 40 ms later all but the last datagram comes
        let at = now + 40_000;
        let n = flight.len().saturating_sub(1);
        for d in flight.iter_mut().take(n) {
            w.c.recv(d, saddr(), at);
        }
        let mut spins = 0u32;
        while w.c.send(&mut buf, at).is_some() {
            if spun(&mut spins) {
                break;
            }
        }
        let st = w.c.debug_state();
        let quiet = st.split(" inflight [").nth(1).and_then(|x| x.split(']').next()).map(String::from);
        let keys = st.split(" keys ").nth(1).and_then(|x| x.split(" acked_times").next()).map(String::from);
        let dur = w.c.timeout().map(|t| t as i64 - at as i64);
        anchors.push((n > 1, quiet, keys, w.c.peer_params().is_some(), dur));
        // (the connection looks at the spaces together: a Handshake packet and a 1-RTT one lost a
        // second apart are persistent congestion, once)
        if idle > 0 {
            let lost = |pn: u64, time: u64| alloc::vec![(pn, netpkt::quic::recovery::SentPacket { time, size: 1200, ack_eliciting: true, in_flight: true, frames: Vec::new(), cc_gen: 0 })];
            let (t1, t2) = (at + 1000, at + 1_001_000);
            let got = [w.c.test_persistent(1, &lost(100, t1)), w.c.test_persistent(2, &lost(100, t2)), w.c.test_persistent(2, &lost(101, t2 + 1000))];
            t.eq("quic: persistent congestion over losses of the Handshake and the 1-RTT space, told once", got, [None, Some((t1, t2)), None]);
        }
    }
    t.check(&format!("quic: a client's PTO with nothing in flight counts from its last packet, whatever the idle timeout ({anchors:?})"), anchors.len() == 2 && anchors[0] == anchors[1] && anchors[0].0 && anchors[0].1.as_deref() == Some("0, 0, 0") && anchors[0].2.as_deref() == Some("ifalse htrue 1rtt false") && anchors[0].3 && anchors[0].4.is_some_and(|d| d > 40_000 && d < 2_000_000));
    // a client's close before the handshake goes in an Initial of 1200 bytes: into a buffer of
    // 512 none, and it stays due for the next call with room
    let mut cl = Conn::client(Config::default(), client_tls(&p, None, false), saddr(), seed(1), NOW0);
    cl.close(0, b"bye", NOW0);
    let mut cb = alloc::vec![0u8; 1500];
    let small = cl.send(&mut cb[..512], NOW0).map(|(k, _)| k);
    let roomy = cl.send(&mut cb, NOW0).map(|(k, _)| k);
    t.check(&format!("quic: a client's close in an Initial waits for 1200 bytes of room ({small:?} into 512, then {roomy:?})"), small.is_none() && roomy.is_some_and(|k| k >= 1200));
    // a link-local IPv6 address has its zone both ways, others none (a global one a system names a
    // zone for); a client that connected by no zone leaves the interface to the system, whatever
    // zone its datagrams come by
    {
        use plat::net::{IpAddr, SocketAddr};
        let (fe80, db8) = (ll(0).ip, [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        let by = |ip: IpAddr, zone: u32| SocketAddr::with_scope(ip, 443, zone);
        let q = netio::quic::to_addr(&by(IpAddr::V6(fe80), 3));
        let g = netio::quic::to_addr(&by(IpAddr::V6(db8), 3));
        let out = [netio::quic::from_addr(&q, true).scope, netio::quic::from_addr(&g, true).scope, netio::quic::from_addr(&Addr::v4([10, 0, 0, 1], 443), true).scope];
        t.check(&format!("quic netio: a link-local peer's zone is part of its address, no other's ({}, {}; out {out:?})", q.zone, g.zone), q.zone == 3 && g.zone == 0 && out == [3, 0, 0]);
        t.check("quic netio: ... another zone is another host, another port is not", !q.same_host(&q.zoned(4)) && q != q.zoned(4) && q.same_host(&Addr { port: 1, ..q }));
        let heard = [None, Some(3), Some(0)].map(|z| netio::quic::heard(&by(IpAddr::V6(fe80), 5), z).zone);
        t.eq("quic netio: the zone a datagram comes by: a server's, a client's that connected by one, by none", heard, [5, 5, 0]);
    }
    // the socket before a move is read within a budget per turn (datagrams that keep coming
    // there leave the current socket, the timers and stop their turn): 100 waiting, 64 a turn
    {
        use plat::net::{IpAddr, SocketAddr, UdpSocket};
        let rx = UdpSocket::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok();
        let tx = UdpSocket::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok();
        let turns = match (rx, tx) {
            (Some(rx), Some(tx)) => {
                let to = rx.local_addr().ok();
                for i in 0..100u8 {
                    if let Some(to) = &to {
                        let _ = tx.send_to(&[i; 20], to);
                    }
                }
                let mut b = alloc::vec![0u8; 64];
                let mut seen = 0u32;
                let mut count = |_: &mut [u8], _: &SocketAddr| seen += 1;
                let a = netio::quic::recv_some(&rx, &mut b, 64, &mut count);
                let b2 = netio::quic::recv_some(&rx, &mut b, 64, &mut count);
                let c = netio::quic::recv_some(&rx, &mut b, 64, &mut count);
                Some((a, b2, c, seen))
            }
            _ => None,
        };
        t.check(&format!("quic netio: the old socket read within a budget per turn (100 waiting: {turns:?})"), turns == Some((64, 36, 0, 100)));
    }
    // a receiving half whose bytes were let go (discard) reads nothing more, no panic
    let mut rd = netpkt::quic::stream::RecvStream::new(100);
    let _ = rd.on_data(0, b"ab", false);
    rd.discard();
    let mut out = [0u8; 8];
    let got = rd.read(&mut out);
    t.check(&format!("quic streams: after discard nothing is ready, a read takes nothing ({}, {got:?})", rd.ready()), rd.ready() == 0 && got == (0, false));
    // an idle timeout of the largest varint: its first deadline saturates (not a wrapped one in
    // the past)
    let big = Conn::client(qcfg(|c| c.idle_timeout_ms = (1 << 62) - 1), client_tls(&p, None, false), saddr(), seed(1), NOW0);
    let state = big.debug_state();
    let idle: Option<u64> = state.split(" idle ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse().ok());
    t.check(&format!("quic: an idle timeout of 2^62 - 1 ms: no idle deadline in the past ({idle:?})"), idle.is_some_and(|at| at >= NOW0));
    t.check("quic: every client datagram with an Initial is exactly 1200 bytes (padding counts the Length field)", !n.initials.is_empty() && n.initials.iter().all(|&k| k == 1200));
    // a client whose buffer is exactly 1200 bytes: the padded datagrams fit
    let mut m = Net::new(&p, Config::default(), None, false, None);
    m.cbuf = 1200;
    m.run(2000);
    t.check("quic: a client sending into 1200 bytes: the handshake completes, its Initials 1200", m.connected() && m.initials.iter().all(|&k| k == 1200));
    // a server without the protocol: no_application_protocol (CRYPTO_ERROR 0x178)
    let mut m = Net::new(&p, Config::default(), None, false, None);
    m.scfg.alpn = alloc::vec![String::from("h3")];
    m.run(2000);
    let ce = m.c.take_events();
    t.check("quic: no ALPN in common is CRYPTO_ERROR 0x178", has(&ce, |e| matches!(e, Event::Closed { code: 0x178, by_peer: true, .. })));
    // a client that does not trust the server: bad certificate / unknown CA from the client
    let other = crate::tlst::pki(93);
    let mut m = Net::new(&other, Config::default(), None, false, None);
    m.scfg = server_cfg(&p, None);
    m.run(2000);
    let ce = m.c.take_events();
    t.check("quic: a certificate the client does not trust ends it (CRYPTO_ERROR)", has(&ce, |e| matches!(e, Event::Closed { code, by_peer: false, .. } if *code > 0x100 && *code < 0x200)));
    let se = m.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
    t.check("quic: ... and the server hears of it", has(&se, |e| matches!(e, Event::Closed { by_peer: true, .. })));
}

fn exchange(n: &mut Net, size: usize) -> (Vec<u8>, bool) {
    let data: Vec<u8> = (0..size).map(|i| (i * 7 % 251) as u8).collect();
    let Some(id) = n.c.open(true) else { return (Vec::new(), false) };
    let mut off = 0;
    let mut got = Vec::new();
    let mut fin = false;
    let mut back = Vec::new();
    let mut back_fin = false;
    let mut echo = Vec::new();
    for _ in 0..100_000 {
        if off < data.len() {
            if let Ok(k) = n.c.write(id, &data[off..]) {
                off += k;
            }
            if off == data.len() {
                let _ = n.c.finish(id);
            }
        }
        n.run(5);
        let s = n.server();
        let mut buf = [0u8; 65536];
        loop {
            match s.read(id, &mut buf) {
                Ok((k, f)) => {
                    got.extend_from_slice(&buf[..k]);
                    if f {
                        fin = true;
                    }
                    if k == 0 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        // the server echoes what came
        if !got.is_empty() || fin {
            let w = s.write(id, &got[back.len()..]).unwrap_or(0);
            back.extend_from_slice(&got[back.len()..back.len() + w]);
            if fin && back.len() == got.len() {
                let _ = s.finish(id);
            }
        }
        loop {
            match n.c.read(id, &mut buf) {
                Ok((k, f)) => {
                    echo.extend_from_slice(&buf[..k]);
                    if f {
                        back_fin = true;
                    }
                    if k == 0 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        if back_fin {
            break;
        }
    }
    // what came back is what went (not only as long)
    (got, fin && back_fin && back.len() == data.len() && echo == data)
}

fn streams(t: &mut T) {
    let p = pki();
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let (got, ok) = exchange(&mut n, 5000);
    let want: Vec<u8> = (0..5000).map(|i| (i * 7 % 251) as u8).collect();
    t.check("quic streams: 5000 bytes there and back on a bidirectional stream", ok && got == want);
    // ... and the connection takes such an ACK's losses: their data goes again
    let mut w = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
    w.run(2000);
    let mut buf = alloc::vec![0u8; 1500];
    let now = w.now;
    let first = w.c.test_next_pn(2);
    let id = w.c.open(true).unwrap_or(0);
    for i in 0..5u8 {
        let _ = w.c.write(id, &[i; 20]);
        let _ = w.c.send(&mut buf, now);
    }
    let top = w.c.test_next_pn(2).saturating_sub(1);
    let lost = w.c.stats().lost_packets;
    w.c.test_forget_sent(2, top);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::Ack { ranges: alloc::vec![(top, top)], delay: 0, ecn: None });
    w.c.test_frames(netpkt::quic::Level::App, &f, now);
    let lost = w.c.stats().lost_packets - lost;
    t.check(&format!("quic streams: an ACK of a packet whose record is gone, the packets below it lost (packets {first} to {top}: {lost} lost)"), top == first + 4 && lost == 2);
    // a stream of a higher number opens the lower ones, of which nothing came; one whose first bytes are
    // missing has begun
    let mut w = Net::new(&p, Config::default(), None, false, None);
    w.run(2000);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::Stream { id: 8, offset: 5, fin: false, data: b"later" });
    let now = w.now;
    w.server().test_frames(netpkt::quic::Level::App, &f, now);
    t.eq("quic streams: what of the peer's streams has begun (0 and 4 opened by 8, its first bytes missing)", [0, 4, 8].map(|id| (w.server().has_stream(id), w.server().stream_begun(id), w.server().readable(id))), [(true, false, 0), (true, false, 0), (true, true, 0)]);
    // a full buffer (Ok(0)), then a write of nothing: the Writable that tells of room still comes
    let mut w = Net::new(&p, qcfg(|c| { c.send_buffer = 1000; }), None, false, None);
    w.run(2000);
    let _ = w.c.take_events();
    let id = w.c.open(true).unwrap_or(0);
    let took = (w.c.write(id, &[1u8; 1500]), w.c.write(id, &[1u8; 10]), w.c.write(id, &[]));
    w.run(100);
    let told = has(&w.c.take_events(), |e| *e == Event::Writable(id));
    t.check(&format!("quic streams: a write of nothing takes no Writable away ({took:?}, told {told})"), took == (Ok(1000), Ok(0), Ok(0)) && told);
    // a reset after everything was acknowledged: delivered, its RESET_STREAM acknowledged or not; one
    // before: not
    let mut all = [None; 2];
    for (i, early) in [false, true].into_iter().enumerate() {
        let id = w.c.open(true).unwrap_or(0);
        let _ = w.c.write(id, b"whole");
        if !early {
            w.run(100);
        }
        let _ = w.c.reset(id, 7);
        all[i] = Some((w.c.stream_sent(id), w.c.stream_aborted(id).is_some()));
    }
    t.eq("quic streams: a reset after everything was acknowledged takes no delivery back, one before does (delivered, aborted)", all, [Some((true, false)), Some((false, true))]);
    // an end that came alone, read into no room: it stays for the next read
    let uni = w.server().open(false).unwrap_or(0);
    let _ = w.server().finish(uni);
    w.run(100);
    let mut one = [0u8; 4];
    let ends = [w.c.read(uni, &mut []), w.c.read(uni, &mut one)];
    t.eq("quic streams: a read into no room leaves the stream's end for the next", ends, [Ok((0, false)), Ok((0, true))]);
    // 1 MB through small windows: the receiver's reads open them
    let cfg = qcfg(|c| { c.stream_window = 64 * 1024; c.max_data = 128 * 1024; });
    let mut n = Net::new(&p, cfg, None, false, None);
    n.run(2000);
    let (got, ok) = exchange(&mut n, 1_000_000);
    t.check("quic streams: 1 MB through windows of 64 KiB (stream) and 128 KiB (connection)", ok && got.len() == 1_000_000);
    // windows of one byte: each byte read opens both again (MAX_STREAM_DATA and MAX_DATA)
    let cfg = qcfg(|c| { c.stream_window = 1; c.max_data = 1; });
    let mut n = Net::new(&p, cfg, None, false, None);
    n.run(2000);
    let id = n.c.open(true).unwrap_or(0);
    let _ = n.c.write(id, b"abc");
    let _ = n.c.finish(id);
    let (mut got, mut pieces, mut end) = (Vec::new(), Vec::new(), false);
    for _ in 0..40 {
        n.run(50);
        let mut b = [0u8; 8];
        if let Ok((k, fin)) = n.server().read(id, &mut b) {
            got.extend_from_slice(&b[..k]);
            if k > 0 {
                pieces.push(k);
            }
            if fin {
                end = true;
                break;
            }
        }
    }
    t.eq("quic streams: windows of one byte (stream and connection): 3 bytes, each in a read of its own, then the end", (got, pieces, end), (b"abc".to_vec(), alloc::vec![1, 1, 1], true));
    // the next piece with no limit on its length, past the first byte: no offset overflows
    let mut far = netpkt::quic::stream::SendStream::new(u64::MAX);
    far.write(b"ab", 10);
    far.on_sent(0, 1, false);
    t.eq("quic streams: the next piece with the largest length there is", far.next(usize::MAX, u64::MAX), Some((1, 1, false)));
    // a unidirectional stream; the peer's stream limit
    let cfg = qcfg(|c| { c.max_streams_uni = 2; c.max_streams_bidi = 3; });
    let mut n = Net::new(&p, cfg, None, false, None);
    n.run(2000);
    let u1 = n.c.open(false);
    let u2 = n.c.open(false);
    let u3 = n.c.open(false);
    t.check("quic streams: two unidirectional streams, the third waits for MAX_STREAMS", u1 == Some(2) && u2 == Some(6) && u3.is_none());
    if let Some(u) = u1 {
        let _ = n.c.write(u, b"one way");
        let _ = n.c.finish(u);
    }
    if let Some(u) = u2 {
        let _ = n.c.finish(u);
    }
    n.run(100);
    let se = n.server().take_events();
    t.check("quic streams: the server sees the streams open", has(&se, |e| *e == Event::Opened(2)) && has(&se, |e| *e == Event::Opened(6)));
    let mut buf = [0u8; 64];
    let r = n.server().read(2, &mut buf);
    t.eq("quic streams: the server reads the unidirectional stream", r, Ok((7, true)));
    t.eq("quic streams: ... it cannot write to it", n.server().write(2, b"x"), Err(StreamError::Unknown));
    let _ = n.server().read(6, &mut buf);
    n.run(100);
    t.check("quic streams: read to the end, the streams go and MAX_STREAMS lets another open", n.c.open(false).is_some());
    // reset and stop
    let id = n.c.open(true).unwrap_or(0);
    let _ = n.c.write(id, b"to be reset");
    n.run(50);
    let _ = n.c.reset(id, 77);
    n.run(50);
    let se = n.server().take_events();
    t.check("quic streams: RESET_STREAM reaches the server with its code", has(&se, |e| *e == Event::Reset { id, code: 77 }));
    t.eq("quic streams: ... a read says so", n.server().read(id, &mut buf), Err(StreamError::Reset(77)));
    let id2 = n.c.open(true).unwrap_or(0);
    let _ = n.c.write(id2, b"hello");
    n.run(50);
    let _ = n.server().stop(id2, 5);
    n.run(50);
    let ce = n.c.take_events();
    t.check("quic streams: STOP_SENDING reaches the client", has(&ce, |e| *e == Event::Stopped { id: id2, code: 5 }));
    t.eq("quic streams: ... its writes fail with the code", n.c.write(id2, b"more"), Err(StreamError::Stopped(5)));
    // the server opens a stream of its own
    let sid = n.server().open(true);
    t.eq("quic streams: the server's first bidirectional stream is 1", sid, Some(1));
    if let Some(sid) = sid {
        let _ = n.server().write(sid, b"push");
        let _ = n.server().finish(sid);
        n.run(50);
        let r = n.c.read(sid, &mut buf);
        t.eq("quic streams: the client reads it", r.map(|(k, f)| (Vec::from(&buf[..k]), f)), Ok((Vec::from(&b"push"[..]), true)));
    }
    // a FIN that came before a piece of the data (offsets 512 to 1024 with the FIN, 0 to 512
    // still missing): stopping the stream still sends STOP_SENDING, the client hears its code
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let cid = n.c.open(true);
    if let Some(id) = cid {
        let mut f = Vec::new();
        frame::put(&mut f, &Frame::Stream { id, offset: 512, data: &[1u8; 512], fin: true });
        let now = n.now;
        n.server().test_frames(netpkt::quic::Level::App, &f, now);
        let _ = n.server().stop(id, 9);
        n.run(100);
    }
    let ce = n.c.take_events();
    t.check("quic streams: stopped with a FIN known and data missing: STOP_SENDING goes (the client hears code 9)", cid.is_some_and(|id| has(&ce, |e| *e == Event::Stopped { id, code: 9 })));
    // the end of a stream before its first piece, the stream stopped, the packet with STOP_SENDING lost:
    // the stream stays until its data or a reset came, so STOP_SENDING goes again (the client hears its
    // code; nothing of the client's arrives meanwhile); the piece that was missing lets it go too
    for lost in [true, false] {
        let mut n = Net::new(&p, Config::default(), None, false, None);
        n.run(2000);
        let id = n.c.open(false).unwrap_or(0);
        let _ = n.c.write(id, &[7u8; 3000]);
        let _ = n.c.finish(id);
        let mut buf = alloc::vec![0u8; 1500];
        let mut data = Vec::new();
        let mut spins = 0u32;
        'flight: for _ in 0..50 {
            while let Some((k, _)) = n.c.send(&mut buf, n.now) {
                if spun(&mut spins) {
                    break 'flight;
                }
                data.push(buf[..k].to_vec());
            }
            n.now += 100;
        }
        if data.len() < 3 {
            t.check(&format!("quic streams: a stream of 3000 bytes in three datagrams ({} went)", data.len()), false);
            continue;
        }
        // all but the first reach the server, which stops the stream; what it sends is lost
        let (from, now) = (n.from, n.now);
        for d in data.iter_mut().skip(1) {
            n.server().recv(d, from, now);
        }
        let _ = n.server().stop(id, 9);
        let mut spins = 0u32;
        while n.server().send(&mut buf, now).is_some() && !spun(&mut spins) {}
        // (a stream that is gone is Unknown to a read)
        let mut one = [0u8; 1];
        let kept = n.server().read(id, &mut one).is_ok();
        let over = if lost {
            n.drop = |from_client, _| from_client;
            n.run(2000);
            has(&n.c.take_events(), |e| *e == Event::Stopped { id, code: 9 })
        } else {
            n.server().recv(&mut data[0], from, now);
            n.server().read(id, &mut one) == Err(StreamError::Unknown)
        };
        t.check(&format!("quic streams: stopped with a FIN before missing data, the stream is kept ({} datagrams, kept {kept}): {} {over}", data.len(), if lost { "a lost STOP_SENDING goes again" } else { "the missing piece lets it go" }), kept && over);
    }
    // a datagram smaller than the path's MTU goes into what the congestion window has left (a path whose
    // address is not validated yet, a small buffer), and nothing larger than that
    {
        let mut n = Net::new(&p, Config::default(), None, false, None);
        n.run(2000);
        let id = n.c.open(true).unwrap_or(0);
        let _ = n.c.write(id, &[7u8; 60_000]);
        let mut buf = alloc::vec![0u8; 1500];
        let room = |c: &Conn| {
            let s = c.debug_state();
            let mut f = s.split(" cc ").nth(1)?.split(' ');
            let (used, window) = (f.next()?.parse::<usize>().ok()?, f.nth(1)?.parse::<usize>().ok()?);
            window.checked_sub(used)
        };
        // full datagrams, then smaller ones near the end: 500 to 1200 bytes left (what the pacer holds
        // back goes a little later, long before a PTO)
        let mut left = room(&n.c).unwrap_or(0);
        for _ in 0..200 {
            if left < 1200 {
                break;
            }
            let _ = n.c.send(&mut buf[..if left >= 2400 { 1200 } else { 700 }], n.now);
            left = room(&n.c).unwrap_or(0);
            n.now += 20;
        }
        let now = n.now;
        let over = n.c.send(&mut buf[..(left + 1).min(1200)], now).map(|r| r.0);
        let fits = n.c.send(&mut buf[..left.min(1200)], now).map(|r| r.0);
        t.check(&format!("quic: {left} bytes of the congestion window left: none larger goes ({over:?}), one of that size does ({fits:?})"), (500..1200).contains(&left) && over.is_none() && fits.is_some_and(|k| k <= left));
    }
    // a stream window of 0 and data written: STREAM_DATA_BLOCKED goes though no byte may (the
    // server learns of the stream from it)
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.qcfg = qcfg(|c| c.stream_window = 0);
    n.run(2000);
    let _ = n.server().take_events();
    let bid = n.c.open(true);
    if let Some(id) = bid {
        let _ = n.c.write(id, &[2u8; 100]);
        n.run(100);
    }
    let se = n.server().take_events();
    t.check("quic streams: a stream window of 0: STREAM_DATA_BLOCKED goes (the server sees the stream open)", bid.is_some_and(|id| has(&se, |e| *e == Event::Opened(id))));
}

fn losses(t: &mut T) {
    let p = pki();
    // every 5th datagram each way lost, from the start: the handshake and 200 KB still go
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.drop = |_, k| k % 5 == 0;
    n.run(10_000);
    t.check("quic losses: the handshake with every 5th datagram lost", n.connected());
    let (got, ok) = exchange(&mut n, 200_000);
    t.check("quic losses: 200 KB there and back with every 5th datagram lost", ok && got.len() == 200_000);
    t.check("quic losses: the client counted losses", n.c.stats().lost_packets > 0);
    // the client's first flight lost twice: PTO with backoff brings it through
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.drop = |c, k| c && k <= 2;
    n.run(10_000);
    t.check("quic losses: the client's Initial lost twice, then the handshake", n.connected());
    // the server's first flight lost: the client's probes make it send again (anti-amplification)
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.drop = |c, k| !c && k <= 3;
    n.run(10_000);
    t.check("quic losses: the server's first datagrams lost, then the handshake", n.connected());
    // one packet lost after the handshake (its run broken by the next ones acknowledged), then
    // 100 exchanges without loss, spread over time (each waits for its acknowledgements): the
    // run's start keeps no history of acknowledgement times
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    n.sent_c = 0;
    // (the 5th: one that elicits ACKs, its loss begins a run)
    n.drop = |c, k| c && k == 5;
    let mut ok = true;
    for _ in 0..100 {
        ok &= exchange(&mut n, 2000).1;
        n.run(100);
    }
    let state = n.c.debug_state();
    let kept: usize = state.split("acked_times ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
    t.check(&format!("quic losses: after a broken run of losses the acknowledgement times kept stay few ({kept}, lost {})", n.c.stats().lost_packets), ok && n.c.stats().lost_packets >= 1 && kept < 16);
    // two losses 2 s apart (A, then B with three after it, an ACK of the last alone): persistent
    // congestion, the window at its minimum -- but not where a space whose keys went (Handshake)
    // let go of lost send times between them (its span outlasts the keys: a late ACK of one may
    // have come unseen)
    let window = |c: &Conn| c.debug_state().split(" cc ").nth(1).and_then(|r| r.split(" probes").next()).and_then(|c| c.split(" / ").nth(1)).and_then(|w| w.trim().parse::<u64>().ok());
    let mut wins = Vec::new();
    for span in [false, true] {
        let mut n = Net::new(&p, Config::default(), None, false, None);
        n.run(2000);
        let mut buf = alloc::vec![0u8; 1500];
        let Some(id) = n.c.open(true) else {
            wins.push(None);
            continue;
        };
        let mut last = None;
        for i in 0..5 {
            if i == 1 {
                if span {
                    let at = n.now + 500_000;
                    n.c.test_evicted_span(1, at, at);
                }
                n.now += 2_000_000;
            }
            let _ = n.c.write(id, &[7u8; 100]);
            let pn = n.c.test_next_pn(2);
            let now = n.now;
            if n.c.send(&mut buf, now).is_some() {
                last = Some(pn);
            }
        }
        if let Some(pn) = last {
            let mut f = Vec::new();
            frame::put(&mut f, &Frame::Ack { ranges: alloc::vec![(pn, pn)], delay: 0, ecn: None });
            let now = n.now;
            n.c.test_frames(netpkt::quic::Level::App, &f, now);
        }
        wins.push(window(&n.c).zip(Some(n.c.path_mtu() as u64)));
    }
    let persistent = wins[0].is_some_and(|(w, mtu)| w <= 2 * mtu);
    let spared = wins[1].is_some_and(|(w, mtu)| w > 2 * mtu);
    t.check(&format!("quic losses: persistent congestion over two losses 2 s apart (window, MTU {:?}), none where a discarded space's span of lost times let go lies between them ({:?})", wins[0], wins[1]), persistent && spared);
}

fn retry(t: &mut T) {
    let p = pki();
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.retry = true;
    n.run(3000);
    t.check("quic Retry: the server sends one, the client comes back with its token", n.log.first().is_some_and(|l| l.starts_with("answer")) && n.log.get(1).map(|s| s.as_str()) == Some("accept"));
    t.check("quic Retry: the handshake completes (retry_source_connection_id checked)", n.connected());
    // a Retry after two PTOs: congestion control and loss recovery begin anew (RFC 9002 6.3): nothing in
    // flight, the next PTO the first one's again (three times 333 ms), no probe due; the packet
    // numbers go on
    let mut r = Net::new(&p, Config::default(), None, false, None);
    r.retry = true;
    let mut buf = alloc::vec![0u8; 1500];
    let ptos = |s: &str| s.split(" pto_count ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse::<u32>().ok());
    for _ in 0..2 {
        let mut spins = 0u32;
        while r.c.send(&mut buf, r.now).is_some() {
            if spun(&mut spins) {
                break;
            }
        }
        r.now = r.c.timeout().unwrap_or(r.now);
        r.c.on_timeout(r.now);
    }
    let before = ptos(&r.c.debug_state());
    let pn = r.c.test_next_pn(0);
    let now = r.now;
    if let Some((k, _)) = r.c.send(&mut buf, now) {
        r.to_server(&mut buf[..k].to_vec());
    }
    // (looked at before anything more goes: the Initial that brought the Retry, and no more)
    let pn_after = r.c.test_next_pn(0);
    let st = r.c.debug_state();
    let (after, flying, probes) = (ptos(&st), st.split(" cc ").nth(1).and_then(|x| x.split(" / ").next()).and_then(|v| v.trim().parse::<u64>().ok()), st.split(" probes [").nth(1).and_then(|x| x.split(']').next()).map(String::from));
    let mut sent = 0;
    let mut spins = 0u32;
    while r.c.send(&mut buf, now).is_some() {
        if spun(&mut spins) {
            break;
        }
        sent += 1;
    }
    let wait = r.c.timeout().and_then(|t| t.checked_sub(now));
    r.run(5000);
    t.check(&format!("quic Retry: after two PTOs the attempt begins anew (pto_count {before:?} -> {after:?}, {flying:?} in flight, probes {probes:?}; {sent} datagrams, the next PTO after {wait:?} us, packet {pn} next before, {pn_after} after the Retry)"), pn_after == pn + 1 && r.log.first().is_some_and(|l| l.starts_with("answer")) && before == Some(2) && after == Some(0) && flying == Some(0) && probes.as_deref() == Some("0, 0, 0") && sent >= 1 && wait == Some(999_000) && r.connected());
    // a client's token from NEW_TOKEN skips the Retry next time
    let tok = n.tokens.new_token(&caddr(), NOW0 / 1000, [1; 12]);
    n.server().send_token(tok);
    n.run(100);
    let ce = n.c.take_events();
    let got = ce.iter().find_map(|e| if let Event::NewToken(t) = e { Some(t.clone()) } else { None });
    t.check("quic Retry: NEW_TOKEN reaches the client", got.is_some());
    let cfg = qcfg(|c| { c.token = got.unwrap_or_default(); });
    let mut m = Net::new(&p, cfg, None, false, None);
    m.retry = true;
    m.run(3000);
    t.check("quic Retry: with the token, no Retry and the handshake", m.log.first().map(|s| s.as_str()) == Some("accept") && m.connected());
    // a token of an earlier connection too large for the first Initial beside the ClientHello
    // (1180 bytes): left out, the handshake goes; one that fits goes in the Initial
    // (each first Initial's token field read: empty for the large one, the token for the small)
    let first_token = |n: &mut Net| -> Option<Vec<u8>> {
        let mut buf = alloc::vec![0u8; 1500];
        let now = n.now;
        let (len, _) = n.c.send(&mut buf, now)?;
        let token = packet::parse(&buf[..len], 8).filter(|h| h.kind == packet::Kind::Initial).map(|h| h.token.to_vec());
        let mut d = buf[..len].to_vec();
        n.to_server(&mut d);
        token
    };
    let big = qcfg(|c| { c.token = alloc::vec![0x5a; 1180]; });
    let mut m = Net::new(&p, big, None, false, None);
    let big_token = first_token(&mut m);
    m.run(3000);
    let small = qcfg(|c| { c.token = alloc::vec![0x5b; 40]; });
    let mut k = Net::new(&p, small, None, false, None);
    let small_token = first_token(&mut k);
    t.check(&format!("quic Retry: a NEW_TOKEN too large for the first Initial is left out (its token field {:?} bytes) and the handshake goes ({}); one that fits is carried as it is ({:?} bytes)", big_token.as_ref().map(|t| t.len()), m.connected(), small_token.as_ref().map(|t| t.len())), m.connected() && big_token == Some(Vec::new()) && small_token == Some(alloc::vec![0x5b; 40]));
    // a token for another address is no good
    let tk = Tokens::new([5; 32]);
    let other = tk.retry_token(&Addr::v4([10, 0, 0, 9], 1), b"12345678", b"abcdefgh", 1000, [0; 12]);
    t.check("quic Retry: a token for another address is refused", tk.check(&other, &caddr(), 1000).is_none());
    // a link-local address's tokens are for its zone (by another interface it is another host)
    let zt = [tk.retry_token(&ll(1), b"12345678", b"abcdefgh", 1000, [0; 12]), tk.new_token(&ll(1), 1000, [0; 12])];
    t.check("quic Retry: a link-local client's tokens hold for its zone alone", zt.iter().all(|z| tk.check(z, &ll(1), 1500).is_some() && tk.check(z, &ll(2), 1500).is_none()));
    t.check("quic Retry: a Retry token after 10 s is refused", tk.check(&tk.retry_token(&caddr(), b"12345678", b"abcdefgh", 1000, [0; 12]), &caddr(), 12_000).is_none());
    t.eq("quic Retry: a token holds the original ID and the Retry's", tk.check(&tk.retry_token(&caddr(), b"12345678", b"abcdefgh", 1000, [0; 12]), &caddr(), 1500), Some(netpkt::quic::endpoint::TokenKind::Retry { odcid: b"12345678".to_vec(), retry_scid: b"abcdefgh".to_vec() }));
    // a second Initial with a good token to another ID than the Retry gave: INVALID_TOKEN
    {
        let mut c = Conn::client(Config::default(), client_tls(&p, None, false), saddr(), seed(9), NOW0);
        let mut buf = alloc::vec![0u8; 1500];
        let first = c.send(&mut buf, NOW0).map(|(k, _)| buf[..k].to_vec()).unwrap_or_default();
        let (dcid, scid) = packet::parse(&first, 8).map(|h| (h.dcid.to_vec(), h.scid.to_vec())).unwrap_or_default();
        let token = tk.retry_token(&caddr(), &dcid, b"retryscd", NOW0 / 1000, [1; 12]);
        // an Initial with a token to an ID of its own choosing, 1200 bytes whole, a PING in it
        let initial_with = |token: &[u8]| {
            let hl = packet::long_header_len(packet::Kind::Initial, 8, scid.len(), token.len(), 1, 1000);
            let mut pkt = Vec::new();
            let pn_off = packet::long_header(&mut pkt, packet::Kind::Initial, b"otherdst", &scid, token, 0, 1, 1200 - hl - 1);
            let hdr = pkt.len();
            pkt.push(1);
            pkt.resize(1200 - 16, 0);
            let (client, _) = netpkt::quic::crypto::Keys::initial(b"otherdst");
            let (aad, body) = pkt.split_at_mut(hdr);
            let tag = client.packet.seal(0, aad, body);
            pkt.extend_from_slice(&tag);
            packet::protect(&mut pkt, pn_off, 1, &client.header);
            pkt
        };
        let policy = Policy { tokens: &tk, retry: true, reset_key: &[0; 32], may_reset: true };
        // the answer an Initial (its CONNECTION_CLOSE with INVALID_TOKEN: the only Initial the
        // endpoint answers with), not a second Retry
        let answered = |pkt: &[u8], at: u64| match endpoint::unknown(pkt, &caddr(), &policy, at, [4; 32]) {
            Action::Answer(a) if packet::parse(&a, 8).is_some_and(|h| h.kind == packet::Kind::Initial) => "refused",
            Action::Answer(_) => "answered",
            Action::Accept(_) => "accepted",
            Action::Drop => "dropped",
        };
        let good = initial_with(&token);
        t.check("quic Retry: a token sent with another ID than the Retry's is INVALID_TOKEN (an Initial's close), not accepted nor a second Retry", !dcid.is_empty() && good.len() == 1200 && answered(&good, NOW0 / 1000) == "refused");
        // ... for an Initial that is valid otherwise (RFC 9000 8.1.2): one whose protection does not hold is
        // dropped, the token for another ID or gone stale
        let mut broken = good.clone();
        broken[1199] ^= 1;
        let late = NOW0 / 1000 + netpkt::quic::endpoint::RETRY_TOKEN_MS + 1000;
        // nor does one that does not open take a connection's place, whatever its token: none, a Retry's for
        // this ID, a NEW_TOKEN's; intact each is accepted (a Retry costs nothing: it is made for either)
        let for_this = tk.retry_token(&caddr(), b"12345678", b"otherdst", NOW0 / 1000, [2; 12]);
        let fresh = tk.new_token(&caddr(), NOW0 / 1000, [3; 12]);
        let open_policy = Policy { tokens: &tk, retry: false, reset_key: &[0; 32], may_reset: true };
        let place = |pol: &Policy, token: &[u8], flip: u8| {
            let mut d = initial_with(token);
            d[1199] ^= flip;
            match endpoint::unknown(&d, &caddr(), pol, NOW0 / 1000, [4; 32]) {
                Action::Accept(f) => (true, f.validated),
                Action::Answer(a) => (packet::parse(&a, 8).is_none_or(|h| h.kind != packet::Kind::Retry), false),
                Action::Drop => (false, false),
            }
        };
        let all = |pol: &Policy, flip: u8| [place(pol, &[], flip), place(pol, &for_this, flip), place(pol, &fresh, flip)];
        t.eq("quic: an Initial that opens is accepted (no token, a Retry's, a NEW_TOKEN's), one that does not is not", [all(&open_policy, 0), all(&open_policy, 1)], [[(true, false), (true, true), (true, true)], [(false, false); 3]]);
        t.eq("quic: ... with Retry asked for a token decides, and none gets a Retry", [all(&policy, 0), all(&policy, 1)], [[(false, false), (true, true), (true, true)], [(false, false); 3]]);
        t.eq("quic Retry: ... only for an Initial that opens (another ID, stale; then the same two with a broken tag)", [answered(&good, NOW0 / 1000), answered(&good, late), answered(&broken, NOW0 / 1000), answered(&broken, late)], ["refused", "refused", "dropped", "dropped"]);
    }
    // a client whose Retry token went stale before its second Initial: INVALID_TOKEN at once
    // (it would ignore a second Retry, RFC 9000 8.1.2)
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.retry = true;
    let mut buf = alloc::vec![0u8; 1500];
    if let Some((k, _)) = n.c.send(&mut buf, n.now) {
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    n.now += (netpkt::quic::endpoint::RETRY_TOKEN_MS + 2000) * 1000;
    let mut spins = 0u32;
    while let Some((k, _)) = n.c.send(&mut buf, n.now) {
        if spun(&mut spins) {
            break;
        }
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    let ce = n.c.take_events();
    t.check("quic Retry: a stale Retry token: INVALID_TOKEN at once, no second Retry", n.log.iter().filter(|l| l.starts_with("answer")).count() == 2 && has(&ce, |e| matches!(e, Event::Closed { code, by_peer: true, .. } if *code == netpkt::quic::INVALID_TOKEN)));
    // a NEW_TOKEN whose packet is lost goes again
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    DROP_S.store(n.sent_s + 1, core::sync::atomic::Ordering::Relaxed);
    // Net::run asks drop(from_client, n): the server's datagram is the one with false
    n.drop = |from_client, k| !from_client && k == DROP_S.load(core::sync::atomic::Ordering::Relaxed) && { DROPPED.fetch_add(1, core::sync::atomic::Ordering::Relaxed); true };
    let tok = n.tokens.new_token(&caddr(), n.now / 1000, [2; 12]);
    n.server().send_token(tok);
    n.run(3000);
    let ce = n.c.take_events();
    t.check("quic: a NEW_TOKEN whose packet was lost reaches the client all the same", has(&ce, |e| matches!(e, Event::NewToken(_))) && DROPPED.load(core::sync::atomic::Ordering::Relaxed) == 1);
}

/// the server datagram a test drops (Net::drop is a plain fn)
static DROP_S: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
/// how many datagrams that drop took (it must have taken the one it aims at)
static DROPPED: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

fn zero_rtt(t: &mut T) {
    let p = pki();
    let sessions = Arc::new(netio::tls::Sessions::new(8));
    let tickets = Arc::new(netio::tls::Tickets::new());
    let mut n = Net::new(&p, Config::default(), Some(sessions.clone()), true, Some(tickets.clone()));
    n.run(2000);
    let (_, ok) = exchange(&mut n, 100);
    t.check("quic 0-RTT: a first connection gets a ticket", ok && sessions.len() > 0);
    // the second connection sends a request in 0-RTT
    let mut m = Net::new(&p, Config::default(), Some(sessions.clone()), true, Some(tickets.clone()));
    t.eq("quic 0-RTT: offered", m.c.early(), Early::Offered);
    let id = m.c.open(true);
    t.check("quic 0-RTT: a stream opens before the handshake", id.is_some());
    if let Some(id) = id {
        let _ = m.c.write(id, b"early request");
        let _ = m.c.finish(id);
    }
    m.run(2000);
    let ce = m.c.take_events();
    t.check("quic 0-RTT: taken", has(&ce, |e| *e == Event::EarlyData(Early::Accepted)) && m.c.resumed());
    let mut buf = [0u8; 64];
    let r = m.server().read(0, &mut buf);
    t.eq("quic 0-RTT: the server reads the early request", r.map(|(k, f)| (Vec::from(&buf[..k]), f)), Ok((Vec::from(&b"early request"[..]), true)));
    // 0-RTT is for the protocol of the ticket's connection (RFC 8446 4.2.10): a client that does not offer it
    // sends none, one that offers it beside another does; the session is resumed either way
    let offers: Vec<(Early, bool)> = [&["h3"][..], &["h3", "hq-interop"][..]].iter().map(|names| {
        let mut m = Net::new(&p, Config::default(), None, true, Some(tickets.clone()));
        m.scfg.alpn = alloc::vec![String::from("hq-interop"), String::from("h3")];
        let cfg = netio::tls::ClientConfig { alpn: names.iter().map(|n| String::from(*n)).collect(), sessions: Some(sessions.clone()), ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
        // (a ticket of "hq-interop" again for each: the connection before took the last)
        let mut first = Net::new(&p, Config::default(), Some(sessions.clone()), false, Some(tickets.clone()));
        first.run(2000);
        m.c = Conn::client(Config::default(), alloc::boxed::Box::new(netio::tls::Conn::quic_client(cfg, true)), saddr(), seed(1), NOW0);
        let offered = m.c.early();
        m.run(2000);
        (offered, m.connected() && m.c.resumed())
    }).collect();
    t.check(&format!("quic 0-RTT: only with the ticket's protocol among those offered (h3 alone, with hq-interop: {offers:?})"), offers.len() == 2 && offers[0].0 != Early::Offered && offers[1].0 == Early::Offered && offers.iter().all(|o| o.1));
    // the Initials acknowledged, 0-RTT packets alone still out, the server's answer lost: no PTO is set for
    // those before the handshake is confirmed, but the client goes on asking (RFC 9002 6.2.2.1), with an
    // Initial of 1200 bytes
    let mut z = Net::new(&p, Config::default(), Some(sessions.clone()), true, Some(tickets.clone()));
    if let Some(id) = z.c.open(true) {
        let _ = z.c.write(id, b"early");
    }
    let mut big = alloc::vec![0u8; 1500];
    let now = z.now;
    let mut spins = 0u32;
    while z.c.send(&mut big, now).is_some() {
        if spun(&mut spins) {
            break;
        }
    }
    let last = z.c.test_next_pn(0).saturating_sub(1);
    let at = now + 20_000;
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::Ack { ranges: alloc::vec![(0, last)], delay: 0, ecn: None });
    z.c.test_frames(netpkt::quic::Level::Initial, &f, at);
    let out = z.c.debug_state().split(" inflight [").nth(1).and_then(|x| x.split(']').next()).map(String::from).unwrap_or_default();
    let pto = z.c.timeout();
    let late = pto.unwrap_or(at);
    z.c.on_timeout(late);
    let probe = z.c.send(&mut big, late).map(|(k, _)| (k, packet::parse(&big[..k], 8).map(|h| h.kind)));
    t.check(&format!("quic 0-RTT: with 0-RTT packets alone in flight ({out}) the client's PTO still asks for the handshake (after {:?} us: {probe:?})", pto.and_then(|p| p.checked_sub(at))), out.starts_with("0, 0, ") && !out.ends_with(" 0") && pto.is_some_and(|p| p > at && p < at + 2_000_000) && matches!(probe, Some((k, Some(packet::Kind::Initial))) if k >= 1200));
    // a server whose parameters changed refuses 0-RTT; the data goes again under 1-RTT
    let cfg = qcfg(|c| { c.max_streams_bidi = 50; });
    let mut m = Net::new(&p, Config::default(), Some(sessions.clone()), true, Some(tickets.clone()));
    m.qcfg = cfg;
    if let Some(id) = m.c.open(true) {
        let _ = m.c.write(id, b"again");
        let _ = m.c.finish(id);
    }
    m.run(2000);
    let ce = m.c.take_events();
    t.check("quic 0-RTT: refused when the server's parameters changed", has(&ce, |e| *e == Event::EarlyData(Early::Rejected)) && m.connected());
    let r = m.server().read(0, &mut buf);
    t.eq("quic 0-RTT: ... and the data came under 1-RTT", r.map(|(k, f)| (Vec::from(&buf[..k]), f)), Ok((Vec::from(&b"again"[..]), true)));
    // HTTP/3's settings in the server's 0-RTT context (h3::Config::early_context, as netio's
    // H3Server puts them there): a ticket made under them is taken by a server with the same,
    // refused by one whose settings changed (RFC 9114 7.2.4.2)
    let with = |cap: usize| {
        let mut h = netpkt::h3::Config::default();
        h.qpack_capacity = cap;
        let ctx = h.early_context();
        qcfg(move |c| c.app_context = ctx)
    };
    let mut seen = Vec::new();
    for cap in [4096usize, 0] {
        let s2 = Arc::new(netio::tls::Sessions::new(8));
        let mut n = Net::new(&p, Config::default(), Some(s2.clone()), true, Some(tickets.clone()));
        n.qcfg = with(4096);
        n.run(2000);
        let _ = exchange(&mut n, 100);
        let mut m = Net::new(&p, Config::default(), Some(s2.clone()), true, Some(tickets.clone()));
        m.qcfg = with(cap);
        if let Some(id) = m.c.open(true) {
            let _ = m.c.write(id, b"e");
            let _ = m.c.finish(id);
        }
        m.run(2000);
        let ce = m.c.take_events();
        seen.push(if has(&ce, |e| *e == Event::EarlyData(Early::Accepted)) {
            "taken"
        } else if has(&ce, |e| *e == Event::EarlyData(Early::Rejected)) {
            "refused"
        } else {
            "none"
        });
    }
    let differ = with(4096).app_context != with(0).app_context;
    t.check(&format!("quic 0-RTT: the HTTP/3 settings in the server's context: the same taken, changed refused ({seen:?}, contexts differ {differ})"), seen == ["taken", "refused"] && differ);
    // a server whose limits went down (1 stream, 4 KB) refuses 0-RTT that used the remembered
    // ones (100 streams, 16 MiB): the client keeps to the new ones (no STREAM_LIMIT_ERROR, no
    // FLOW_CONTROL_ERROR), its data goes as the server lets it
    let cfg = qcfg(|c| {
        c.max_streams_bidi = 1;
        c.max_data = 4096;
    });
    let mut m = Net::new(&p, Config::default(), Some(sessions.clone()), true, Some(tickets.clone()));
    m.qcfg = cfg;
    let mut opened = Vec::new();
    for _ in 0..3 {
        if let Some(id) = m.c.open(true) {
            let _ = m.c.write(id, &alloc::vec![b'z'; 3000]);
            let _ = m.c.finish(id);
            opened.push(id);
        }
    }
    let mut got = alloc::collections::BTreeMap::new();
    let mut ce = Vec::new();
    let mut big = alloc::vec![0u8; 8192];
    for _ in 0..40 {
        m.run(200);
        ce.extend(m.c.take_events());
        if m.s.is_none() {
            continue;
        }
        for &id in &opened {
            while let Ok((k, fin)) = m.server().read(id, &mut big) {
                got.entry(id).or_insert_with(Vec::new).extend_from_slice(&big[..k]);
                if fin {
                    // the answer's end: the stream is done both ways, the server lets the next
                    let _ = m.server().finish(id);
                }
                if k == 0 || fin {
                    break;
                }
            }
        }
    }
    t.check("quic 0-RTT: a server whose limits went down refuses it, and the connection lives", has(&ce, |e| *e == Event::EarlyData(Early::Rejected)) && m.connected());
    t.check("quic 0-RTT: ... the three streams' data came within the new limits", opened.len() == 3 && opened.iter().all(|id| got.get(id).map(|v: &Vec<u8>| v.len()) == Some(3000)));
    // a stream reset under 0-RTT that the server refuses: its final size is 0 then (not the
    // 3000 bytes 0-RTT had sent, past the server's new window of 1024); the bytes go in 0-RTT
    // first, the reset after them
    let cfg = qcfg(|c| {
        c.stream_window = 1024;
        c.max_streams_bidi = 10;
    });
    let mut m = Net::new(&p, Config::default(), Some(sessions.clone()), true, Some(tickets.clone()));
    m.qcfg = cfg;
    let mut rid = None;
    if let Some(id) = m.c.open(true) {
        let _ = m.c.write(id, &alloc::vec![b'r'; 3000]);
        let mut buf = alloc::vec![0u8; 1500];
        let mut spins = 0u32;
        while let Some((k, _)) = m.c.send(&mut buf, m.now) {
            if spun(&mut spins) {
                break;
            }
            let mut d = buf[..k].to_vec();
            m.to_server(&mut d);
        }
        let _ = m.c.reset(id, 7);
        rid = Some(id);
    }
    // the Initial carries the ClientHello in 1200 bytes: past 3000 the stream's went in 0-RTT
    let sent_early = m.c.stats().sent_bytes > 3000;
    m.run(3000);
    let ce = m.c.take_events();
    let se = m.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
    let reset_seen = rid.is_some_and(|id| has(&se, |e| *e == Event::Reset { id, code: 7 }));
    t.check("quic 0-RTT: a stream reset after its bytes went in refused 0-RTT: final size 0, the reset (7) reaches the server, the connection lives", sent_early && has(&ce, |e| *e == Event::EarlyData(Early::Rejected)) && reset_seen && m.connected());
    // streams above a lowered limit (the server keeps its one stream open): nothing of them can
    // go until MAX_STREAMS, so they set no pacer timer and the connection stays quiet
    let cfg = qcfg(|c| c.max_streams_bidi = 1);
    let mut m = Net::new(&p, Config::default(), Some(sessions.clone()), true, Some(tickets.clone()));
    m.qcfg = cfg;
    let mut opened = 0;
    for _ in 0..3 {
        if let Some(id) = m.c.open(true) {
            let _ = m.c.write(id, &[b'w'; 100]);
            let _ = m.c.finish(id);
            opened += 1;
        }
    }
    m.run(3000);
    let now = m.now;
    m.c.test_hold_pacer(now + 5000);
    let mut buf = alloc::vec![0u8; 1500];
    let quiet = m.c.send(&mut buf, now).is_none();
    let timer = m.c.timeout();
    t.check(&format!("quic 0-RTT: streams above a lowered limit set no pacer timer (next timer {timer:?}, now {now})"), opened == 3 && m.connected() && quiet && timer.is_none_or(|at| at > now + 5000));
    // the server's transport parameters raise its stream window (8192 against the ticket's
    // 1024) while the client still sends 0-RTT: 0-RTT keeps to the remembered window (RFC 9000
    // 7.4.1), the rest goes under 1-RTT.  (A resumed handshake's EncryptedExtensions and
    // Finished come in one packet here, so the parameters come through a hook; this server's
    // window stays 1024, and 0-RTT past it would be its FLOW_CONTROL_ERROR)
    let (sess2, tick2) = (Arc::new(netio::tls::Sessions::new(8)), Arc::new(netio::tls::Tickets::new()));
    let mut n = Net::new(&p, qcfg(|c| c.stream_window = 1024), Some(sess2.clone()), true, Some(tick2.clone()));
    n.run(2000);
    let (_, first) = exchange(&mut n, 100);
    let mut m = Net::new(&p, Config::default(), Some(sess2.clone()), true, Some(tick2.clone()));
    m.qcfg = qcfg(|c| c.stream_window = 1024);
    let (mut total, mut fin) = (0, false);
    if let Some(id) = m.c.open(true) {
        let _ = m.c.write(id, &[b'e'; 5000]);
        let _ = m.c.finish(id);
        m.c.test_take_limits(8192);
        let mut b = alloc::vec![0u8; 8192];
        for _ in 0..10 {
            m.run(500);
            if m.s.is_some() {
                while let Ok((k, f)) = m.server().read(id, &mut b) {
                    total += k;
                    fin |= f;
                    if k == 0 || f {
                        break;
                    }
                }
            }
        }
    }
    let ce = m.c.take_events();
    let closed = ce.iter().find_map(|e| if let Event::Closed { code, .. } = e { Some(*code) } else { None });
    t.check(&format!("quic 0-RTT: raised limits that come while 0-RTT goes wait for 1-RTT: the server's window kept ({total} of 5000 bytes, fin {fin}, {:?}, closed {closed:?})", m.c.early()), first && has(&ce, |e| *e == Event::EarlyData(Early::Accepted)) && closed.is_none() && total == 5000 && fin && m.connected());
}

fn key_updates(t: &mut T) {
    let p = pki();
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    n.c.key_update();
    let (_, ok1) = exchange(&mut n, 50_000);
    t.check("quic key update: the client's, data goes on", ok1 && n.c.stats().key_updates == 1 && n.server().stats().key_updates == 1);
    n.server().key_update();
    let (_, ok2) = exchange(&mut n, 50_000);
    t.check("quic key update: then the server's", ok2 && n.server().stats().key_updates == 2 && n.c.stats().key_updates == 2);
    let cfg = qcfg(|c| { c.key_update_packets = 20; });
    let mut n = Net::new(&p, cfg, None, false, None);
    n.run(2000);
    let (_, ok) = exchange(&mut n, 300_000);
    t.check("quic key update: every 20 packets during 300 KB", ok && n.c.stats().key_updates >= 3);
    // a key at its confidentiality limit with no key update possible (none of its packets
    // acknowledged yet): the connection closes with AEAD_LIMIT_REACHED while the key has room
    // for that; a key used up seals nothing more, a close neither (RFC 9001 6.6)
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let _ = n.c.take_events();
    let limit = n.c.test_key_use(0, false);
    let _ = n.c.test_key_use(limit.saturating_sub(50), false);
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, b"one more");
    }
    let mut buf = alloc::vec![0u8; 1500];
    let now = n.now;
    let close_sent = n.c.send(&mut buf, now).is_some();
    let closed = has(&n.c.take_events(), |e| matches!(e, Event::Closed { code: netpkt::quic::AEAD_LIMIT_REACHED, by_peer: false, .. }));
    let _ = n.c.test_key_use(limit, false);
    // the server, not told yet, sends: the client's close is due again, and goes not
    let mut from_server = Vec::new();
    if let Some(s) = n.s.as_mut() {
        if let Some(id) = s.open(true) {
            let _ = s.write(id, b"still here");
        }
        let mut b2 = alloc::vec![0u8; 1500];
        let mut spins = 0u32;
        while let Some((k, _)) = s.send(&mut b2, now) {
            if spun(&mut spins) {
                break;
            }
            from_server.push(b2[..k].to_vec());
        }
    }
    let came = !from_server.is_empty();
    for mut d in from_server {
        n.c.recv(&mut d, saddr(), now);
    }
    let quiet = n.c.send(&mut buf, now).is_none();
    t.check(&format!("quic key update: a key at its confidentiality limit, no update possible: closed with AEAD_LIMIT_REACHED (close sent {close_sent}, closed {closed}); used up, nothing more goes (the peer's packets came {came}, quiet {quiet})"), limit > 0 && close_sent && closed && came && quiet);
    // ... where a key update can go (its packets acknowledged, the phases alike), it goes there
    // instead and the connection lives
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let limit = n.c.test_key_use(0, false);
    let _ = n.c.test_key_use(limit.saturating_sub(900), true);
    let (_, ok) = exchange(&mut n, 20_000);
    t.check(&format!("quic key update: near the limit with an update possible: the update, no close ({} updates)", n.c.stats().key_updates), ok && !n.c.is_closed() && n.c.stats().key_updates == 1);
}

fn migration(t: &mut T) {
    let p = pki();
    // NAT rebinding: the client's port changes under it
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let _ = n.server().take_events();
    n.from = Addr::v4([10, 0, 0, 1], 50001);
    let (_, ok) = exchange(&mut n, 20_000);
    let se = n.server().take_events();
    t.check("quic migration: NAT rebinding, the server validates the new address and moves", ok && has(&se, |e| *e == Event::Migrated(Addr::v4([10, 0, 0, 1], 50001))) && n.server().peer() == n.from);
    // eight PATH_CHALLENGEs in 100 bytes from an address off the path (a forged source): one
    // datagram of answers there, within 3 times 100 bytes (RFC 9000 8.1)
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let victim = Addr::v4([192, 0, 2, 7], 4444);
    let mut f = Vec::new();
    for i in 0..8u8 {
        frame::put(&mut f, &Frame::PathChallenge([i; 8]));
    }
    let now = n.now;
    n.server().test_frames_from(netpkt::quic::Level::App, &f, victim, 100, now);
    let mut buf = alloc::vec![0u8; 1500];
    let (mut to_victim, mut dgrams) = (0, 0);
    for _ in 0..20 {
        match n.server().send(&mut buf, now) {
            Some((k, to)) if to == victim => {
                to_victim += k;
                dgrams += 1;
            }
            Some(_) => {}
            None => break,
        }
    }
    t.check(&format!("quic migration: PATH_CHALLENGEs from an address off the path: answers within 3 times what came ({to_victim} bytes in {dgrams})"), dgrams == 1 && to_victim <= 300);
    // ... with the server's congestion window full (data sent, nothing acknowledged yet): the
    // answer waits for room, and goes once acknowledgements free it
    let mut n = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
    n.run(2000);
    let mut at = n.now;
    if let Some(sid) = n.server().open(true) {
        let _ = n.server().write(sid, &alloc::vec![7u8; 400_000]);
    }
    let mut kept = Vec::new();
    let mut idle = 0;
    for _ in 0..2000 {
        at += 10_000;
        match n.server().send(&mut buf, at) {
            Some((k, _)) => {
                kept.push(buf[..k].to_vec());
                idle = 0;
            }
            None => {
                idle += 1;
                if idle >= 2 {
                    break;
                }
            }
        }
    }
    let full = n.server().debug_state();
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::PathChallenge([9; 8]));
    n.server().test_frames_from(netpkt::quic::Level::App, &f, victim, 1200, at);
    let early = matches!(n.server().send(&mut buf, at), Some((_, to)) if to == victim);
    // the client takes what was sent and acknowledges it
    for d in kept.iter_mut() {
        n.c.recv(d, saddr(), at);
    }
    n.now = at;
    let mut spins = 0u32;
    while let Some((k, _)) = n.c.send(&mut buf, at) {
        if spun(&mut spins) {
            break;
        }
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    let mut later = false;
    for _ in 0..200 {
        match n.server().send(&mut buf, at) {
            Some((_, to)) if to == victim => {
                later = true;
                break;
            }
            Some(_) => {}
            None => break,
        }
    }
    let cc = full.split(" cc ").nth(1).and_then(|r| r.split(" probes").next()).unwrap_or("");
    t.check(&format!("quic migration: a PATH_RESPONSE off the path waits while the congestion window is full (cc {cc}: sent at once {early}), and goes once it has room ({later})"), !kept.is_empty() && !early && later);
    // an Initial with a token injected into a client's connection (its ID seen on the path):
    // dropped, the connection lives
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let cid = n.c.local_cids().first().cloned().unwrap_or_default();
    let mut pkt = Vec::new();
    packet::long_header(&mut pkt, packet::Kind::Initial, &cid, b"attacker", &[1], 0, 1, 40);
    pkt.resize(pkt.len() + 40, 0x5a);
    let now = n.now;
    n.c.recv(&mut pkt, saddr(), now);
    let (_, ok) = exchange(&mut n, 2000);
    t.check("quic: an Initial with a token injected into a client's connection is dropped, the connection lives", !n.c.is_closed() && ok);
    // a client that moves itself may be in another network though the server's address is the same: its
    // path begins at 1200 bytes with the initial window of those, and its MTU search runs again
    {
        let window = |c: &Conn| c.debug_state().split(" cc ").nth(1).and_then(|x| x.split(' ').nth(2)).and_then(|v| v.parse::<u64>().ok());
        let mut n = Net::new(&p, Config::default(), None, false, None);
        n.run(3000);
        let (_, sent) = exchange(&mut n, 400_000);
        let before = (n.c.path_mtu(), window(&n.c));
        let now = n.now;
        let asked = n.c.migrate(now);
        let at_once = (n.c.path_mtu(), window(&n.c));
        n.from = Addr::v4([10, 0, 0, 1], 50077);
        let (_, ok) = exchange(&mut n, 20_000);
        n.run(3000);
        t.check(&format!("quic migration: a client's own move begins with 1200 bytes and their window ({before:?} before, then {at_once:?}), its MTU search runs again ({})", n.c.path_mtu()), sent && asked && before.0 == 1452 && before.1 > Some(12_000) && at_once == (1200, Some(12_000)) && ok && n.server().peer() == n.from && n.c.path_mtu() == 1452);
    }
    // the client's address moves to another host: the server's path there begins at 1200
    // bytes and its MTU search runs again
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(3000);
    let before = n.server().path_mtu();
    n.from = Addr::v4([10, 9, 9, 9], 50003);
    let (_, ok) = exchange(&mut n, 20_000);
    n.run(3000);
    let after = n.server().path_mtu();
    t.eq("quic migration: the MTU search found 1452, and again on a path to another host", (before, ok, n.server().peer() == n.from, after), (1452, true, true, 1452));
    // the server's MTU search found 1452 on the old path; a new path to another host begins at
    // 1200 and its congestion window at 1200's initial one (12000), not 1452's
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(3000);
    let mtu_before = n.server().path_mtu();
    n.from = Addr::v4([10, 9, 9, 8], 50006);
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, b"from elsewhere");
    }
    let mut buf = alloc::vec![0u8; 1500];
    let now = n.now;
    if let Some((k, _)) = n.c.send(&mut buf, now) {
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    let win = n.server().debug_state().split(" cc ").nth(1).and_then(|r| r.split(" probes").next()).and_then(|c| c.split(" / ").nth(1)).and_then(|w| w.trim().parse::<u64>().ok());
    t.check(&format!("quic migration: a path to another host starts with the congestion window of 1200 bytes ({win:?}; the old path's MTU {mtu_before})"), mtu_before == 1452 && n.server().peer() == n.from && win == Some(12_000));
    // a path whose address alone was validated (its 1200-byte check still running), then a move
    // to a third host that fails: back to the path whose check was done, not that one
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let _ = n.server().take_events();
    let bp = Addr::v4([10, 7, 7, 7], 50030);
    n.from = bp;
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, &[1u8; 100]);
    }
    let now = n.now;
    if let Some((k, _)) = n.c.send(&mut buf[..300], now) {
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    let mut spins = 0u32;
    while n.server().send(&mut buf, now).is_some() {
        if spun(&mut spins) {
            break;
        }
    }
    let small = n.server().test_challenges().iter().find(|t| !t.1).map(|t| t.0);
    if let Some(d) = small {
        let mut f = Vec::new();
        frame::put(&mut f, &Frame::PathResponse(d));
        n.server().test_frames_from(netpkt::quic::Level::App, &f, bp, 100, now);
    }
    let on_b = n.server().peer() == bp && n.server().debug_state().contains("challenge Some");
    let cp = Addr::v4([10, 6, 6, 6], 50031);
    n.from = cp;
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, &[2u8; 100]);
    }
    if let Some((k, _)) = n.c.send(&mut buf, now) {
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    // the server took C as its peer before C goes silent (else nothing of C is checked)
    let on_c = n.server().peer() == cp;
    n.drop = |c, _| c;
    // C's check fails: PathFailed names the path it is back on -- A, not B
    let mut failed = None;
    for _ in 0..100 {
        n.run(100);
        if let Some(a) = n.server().take_events().iter().find_map(|e| if let Event::PathFailed(a) = e { Some(*a) } else { None }) {
            failed = Some(a);
            break;
        }
    }
    let back = n.server().peer();
    t.check(&format!("quic migration: a third host's path fails back to the checked path A, not B whose check still ran (small answered {}, on B {on_b}, on C {on_c}, failed back to {failed:?}, peer {back:?})", small.is_some()), small.is_some() && on_b && on_c && failed == Some(caddr()) && back == caddr());
    // the client seen at another host once, then silent: the server's check of that path fails,
    // and it is back on the old one with its congestion window as it was (not the new path's
    // initial one)
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let (_, grown) = exchange(&mut n, 300_000);
    n.run(500);
    let window = |s: &str| -> Option<u64> { s.split(" cc ").nth(1).and_then(|r| r.split(" probes").next()).and_then(|c| c.split(" / ").nth(1)).and_then(|w| w.trim().parse().ok()) };
    let before = window(&n.server().debug_state());
    let _ = n.server().take_events();
    n.from = Addr::v4([10, 9, 9, 9], 50004);
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, b"from elsewhere");
    }
    let mut buf = alloc::vec![0u8; 1500];
    let now = n.now;
    if let Some((k, _)) = n.c.send(&mut buf, now) {
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    let moved = n.server().peer() == n.from;
    let cc_gen_of = |s: &str| -> Option<u64> { s.split(" cc_gen ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.trim().parse().ok()) };
    let gen_b = cc_gen_of(&n.server().debug_state());
    n.drop = |c, _| c;
    let mut failed = false;
    for _ in 0..100 {
        n.run(100);
        if has(&n.server().take_events(), |e| matches!(e, Event::PathFailed(_))) {
            failed = true;
            break;
        }
    }
    let after = window(&n.server().debug_state());
    t.check(&format!("quic migration: a failed move to another host goes back with the old path's congestion window ({before:?} before, {after:?} after; moved {moved}, failed {failed})"), grown && moved && failed && n.server().peer() == caddr() && before.is_some_and(|w| w > 16_000) && after == before);
    // ... and the next move to a third host takes a congestion state of its own, not the failed
    // path's again (whose packets in flight must move nothing of it)
    let gen_a = cc_gen_of(&n.server().debug_state());
    n.drop = |_, _| false;
    n.from = Addr::v4([10, 8, 8, 8], 50005);
    let (_, ok_c) = exchange(&mut n, 5000);
    let gen_c = cc_gen_of(&n.server().debug_state());
    t.check(&format!("quic migration: ... the next move takes a congestion state none had before (A {gen_a:?}, failed B {gen_b:?}, C {gen_c:?})"), ok_c && n.server().peer() == n.from && gen_c.is_some() && gen_c != gen_b && gen_c != gen_a);
    // A (its window grown) -> B, a new port of the same host (one congestion state still) -> C,
    // another host, before B's check is done; C fails: back on A with A's state (window and
    // generation), not C's
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let (_, grown) = exchange(&mut n, 300_000);
    n.run(500);
    let st = n.server().debug_state();
    let before = (window(&st), cc_gen_of(&st));
    let _ = n.server().take_events();
    let (b_addr, c_addr) = (Addr::v4([10, 0, 0, 1], 50040), Addr::v4([10, 9, 9, 7], 50041));
    let mut on_b = false;
    for (i, at) in [b_addr, c_addr].into_iter().enumerate() {
        n.from = at;
        if let Some(id) = n.c.open(true) {
            let _ = n.c.write(id, &[i as u8; 50]);
        }
        let now = n.now;
        if let Some((k, _)) = n.c.send(&mut buf, now) {
            let mut d = buf[..k].to_vec();
            n.to_server(&mut d);
        }
        // the server on B (the new port) before the move to C
        if i == 0 {
            on_b = n.server().peer() == b_addr;
        }
    }
    // (the core names the path it would go back to: A, not B)
    let on_c = n.server().peer() == c_addr && n.server().fallback() == Some(caddr());
    n.drop = |c, _| c;
    // C's check fails, back on A (PathFailed names the path it is back on)
    let mut failed = false;
    for _ in 0..100 {
        n.run(100);
        if has(&n.server().take_events(), |e| *e == Event::PathFailed(caddr())) {
            failed = true;
            break;
        }
    }
    let st = n.server().debug_state();
    let after = (window(&st), cc_gen_of(&st));
    t.check(&format!("quic migration: a new port, then another host before its check: the failure goes back with the first path's state ({before:?} before, {after:?} after; on B {on_b}, on C {on_c}, failed {failed})"), grown && on_b && on_c && failed && n.server().peer() == caddr() && before.0.is_some_and(|w| w > 16_000) && after == before);
    // the server's packets on B (another host) in flight when the move to C (a third) comes: a
    // late ACK of one of them takes no RTT sample and grows nothing of C's state, and their loss
    // shrinks nothing of it
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let rtt_of = |s: &str| -> Option<u64> { s.split(" rtt ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.trim().parse().ok()) };
    // the client's 3 KB from an address, the server's 4 KB there (within 3 times what came)
    let visit = |n: &mut Net, at: Addr| -> (u64, u64) {
        n.from = at;
        let mut buf = alloc::vec![0u8; 1500];
        if let Some(id) = n.c.open(true) {
            let _ = n.c.write(id, &[1u8; 3000]);
        }
        let now = n.now;
        let mut spins = 0u32;
        while let Some((k, _)) = n.c.send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            let mut d = buf[..k].to_vec();
            n.to_server(&mut d);
        }
        let first = n.server().test_next_pn(2);
        if let Some(id) = n.server().open(true) {
            let _ = n.server().write(id, &[2u8; 4000]);
        }
        let mut spins = 0u32;
        while n.server().send(&mut buf, now).is_some() {
            if spun(&mut spins) {
                break;
            }
        }
        (first, n.server().test_next_pn(2).saturating_sub(1))
    };
    let (b_first, b_last) = visit(&mut n, Addr::v4([10, 7, 7, 1], 50050));
    n.now += 10_000;
    let c_addr = Addr::v4([10, 7, 7, 2], 50051);
    let (c_first, c_last) = visit(&mut n, c_addr);
    let st = n.server().debug_state();
    let (w0, r0) = (window(&st), rtt_of(&st));
    n.now += 20_000;
    let now = n.now;
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::Ack { ranges: alloc::vec![(b_first, b_first)], delay: 0, ecn: None });
    n.server().test_frames_from(netpkt::quic::Level::App, &f, c_addr, 60, now);
    let st = n.server().debug_state();
    let (w1, r1) = (window(&st), rtt_of(&st));
    let lost_before = n.server().stats().lost_packets;
    let mut f = Vec::new();
    // (every packet of C's acknowledged: B's alone are lost, three and more below the largest)
    frame::put(&mut f, &Frame::Ack { ranges: alloc::vec![(c_first, c_last)], delay: 0, ecn: None });
    n.server().test_frames_from(netpkt::quic::Level::App, &f, c_addr, 60, now);
    let lost = n.server().stats().lost_packets - lost_before;
    let w2 = window(&n.server().debug_state());
    t.check(&format!("quic migration: B's packets after the move to C: a late ACK moves neither C's window nor its RTT ({w0:?}/{r0:?} -> {w1:?}/{r1:?}), their loss ({lost} lost) shrinks nothing ({w2:?}; B {b_first}..{b_last}, C up to {c_last})"), b_last >= b_first + 3 && c_last >= b_last + 3 && w0.is_some() && w1 == w0 && r1 == r0 && lost >= 2 && w2.is_some_and(|w| w >= w0.unwrap_or(u64::MAX)));
    // a copy of the client's packet comes first from elsewhere -- a link-local client's by another
    // interface (its IPv6 zone is part of its address), a client's with a forged source --, the
    // packet itself after it, a duplicate.  The server asks both: what the client answers on the
    // path it never left brings the connection back at once with that path's state, the copy's
    // address unchecked (RFC 9000 9.3, 9.3.2, 9.3.3)
    for (what, a, b) in [("another interface", ll(1), ll(2)), ("another host", caddr(), Addr::v4([10, 9, 9, 6], 50042)), ("another port", caddr(), Addr::v4([10, 0, 0, 1], 50043))] {
        let mut n = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
        n.from = a;
        n.run(2000);
        let (_, grown) = exchange(&mut n, 300_000);
        n.run(500);
        let state = |n: &mut Net| {
            let st = n.server().debug_state();
            (window(&st), cc_gen_of(&st), rtt_of(&st), st.split("dcid_seq ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse::<u64>().ok()))
        };
        let mut buf = alloc::vec![0u8; 1500];
        // the connection ID the server uses on the client's path (8 bytes after the first)
        if let Some(id) = n.server().open(false) {
            let _ = n.server().write(id, b"one datagram");
        }
        let now = n.now;
        let cid = n.server().send(&mut buf, now).map(|(k, _)| buf[..k].to_vec());
        if let Some(mut d) = cid.clone() {
            n.c.recv(&mut d, saddr(), now);
        }
        n.run(500);
        let cid = cid.map(|d| d[1..9].to_vec());
        let before = state(&mut n);
        let _ = n.server().take_events();
        let id = n.c.open(true);
        if let Some(id) = id {
            let _ = n.c.write(id, b"seen on its way");
        }
        let now = n.now;
        let d = n.c.send(&mut buf, now).map(|(k, _)| buf[..k].to_vec()).unwrap_or_default();
        n.from = b;
        n.to_server(&mut d.clone());
        n.from = a;
        n.to_server(&mut d.clone());
        let moved = n.server().peer() == b && n.server().fallback() == Some(a);
        // what the server sends now: the copy's address within three times the copy, under another
        // connection ID; the path left in 1200 bytes under its own
        let mut spins = 0u32;
        let (mut to_a, mut to_b, mut apart) = (Vec::new(), 0, true);
        while let Some((k, to)) = n.server().send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            if to == a {
                to_a.push(buf[..k].to_vec());
            } else {
                to_b += k;
                apart &= cid.as_deref() != Some(&buf[1..9]);
            }
        }
        let asked = to_a.len() == 1 && to_a[0].len() >= 1200 && cid.as_deref() == Some(&to_a[0][1..9]) && apart;
        // nothing comes of the copy's address; the client answers on its path, no time passing
        for mut d in to_a {
            n.c.recv(&mut d, saddr(), now);
        }
        let mut spins = 0u32;
        while let Some((k, _)) = n.c.send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            n.to_server(&mut buf[..k].to_vec());
        }
        let ev = n.server().take_events();
        let back = n.server().peer() == a && n.server().fallback().is_none() && has(&ev, |e| *e == Event::PathFailed(a)) && !has(&ev, |e| matches!(e, Event::Migrated(_)));
        let after = state(&mut n);
        let mut got = [0u8; 64];
        let read = id.and_then(|id| n.server().read(id, &mut got).ok()).map(|r| r.0);
        let (_, ok) = exchange(&mut n, 20_000);
        n.run(3000);
        let quiet = !has(&n.server().take_events(), |e| matches!(e, Event::Migrated(_) | Event::PathFailed(_)));
        t.check(&format!("quic migration: a copy of the client's packet by {what} first: both paths asked, back on the one it never left ({to_b} bytes there of {} allowed; moved {moved}, asked {asked}, back {back}, {before:?} -> {after:?}, read {read:?}, goes on {ok}, quiet {quiet})", 3 * d.len()), grown && moved && asked && to_b > 0 && to_b <= 3 * d.len() && back && before == after && before.0.is_some_and(|w| w > 16_000) && read == Some(15) && ok && quiet);
        // the client there itself: the new path is validated, the one left is asked no more
        n.from = b;
        let (_, ok) = exchange(&mut n, 20_000);
        n.run(3000);
        let ev = n.server().take_events();
        t.check(&format!("quic migration: ... the client at {what} itself: the server moves there"), ok && n.server().peer() == b && has(&ev, |e| *e == Event::Migrated(b)) && !has(&ev, |e| matches!(e, Event::PathFailed(_))));
    }
    // ... with more in flight (20 KB) than a new path's congestion window (12 KB): what is out on the
    // path left counts there alone, so the new one's check goes at once, in 1200 bytes (3 KB came from
    // there), and the path left is asked within its own window.  An ACK of the old path's packets
    // frees room there, none on the new one; back on the old path its count goes on
    let mut n = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
    n.run(2000);
    let (_, grown) = exchange(&mut n, 300_000);
    n.run(500);
    if let Some(id) = n.server().open(false) {
        let _ = n.server().write(id, &alloc::vec![5u8; 20_000]);
    }
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, &[6u8; 3000]);
    }
    let now = n.now;
    let first = n.server().test_next_pn(2);
    let mut lens = Vec::new();
    let mut spins = 0u32;
    while let Some((k, _)) = n.server().send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        lens.push(k as u64);
    }
    let last = n.server().test_next_pn(2).saturating_sub(1);
    let counted = |s: &str| -> Option<u64> { s.split(" cc ").nth(1).and_then(|r| r.split(" / ").next()).and_then(|v| v.trim().parse().ok()) };
    let out_a = counted(&n.server().debug_state()).unwrap_or(0);
    let b = Addr::v4([10, 9, 9, 5], 50045);
    n.from = b;
    let mut spins = 0u32;
    while let Some((k, _)) = n.c.send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        n.to_server(&mut buf[..k].to_vec());
    }
    let moved = n.server().peer() == b;
    let mut to = Vec::new();
    let mut spins = 0u32;
    while let Some((k, a)) = n.server().send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        to.push((k, a));
    }
    let asked = to.iter().filter(|d| d.1 == caddr() && d.0 >= 1200).count();
    let there = to.iter().filter(|d| d.1 == b && d.0 >= 1200).count();
    let out_b = counted(&n.server().debug_state()).unwrap_or(0);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::Ack { ranges: alloc::vec![(first, first + 1)], delay: 0, ecn: None });
    n.server().test_frames_from(netpkt::quic::Level::App, &f, b, 60, now);
    let acked_b = counted(&n.server().debug_state()).unwrap_or(0);
    // (two of its packets acknowledged; what asks it counts there)
    let two = lens.iter().take(2).sum::<u64>();
    let Some(rest) = out_a.checked_sub(two) else {
        return t.check(&format!("quic migration: what is in flight counts on its path: {out_a} bytes out, less than the first two packets ({two})"), false);
    };
    let mut want = rest + to.iter().filter(|d| d.1 == caddr()).map(|d| d.0 as u64).sum::<u64>();
    let mut back = None;
    for _ in 0..100 {
        let at = n.server().timeout().unwrap_or(n.now);
        n.now = n.now.max(at);
        let t = n.now;
        n.server().on_timeout(t);
        if has(&n.server().take_events(), |e| *e == Event::PathFailed(caddr())) {
            back = counted(&n.server().debug_state());
            break;
        }
        let mut spins = 0u32;
        while let Some((k, a)) = n.server().send(&mut buf, t) {
            if spun(&mut spins) {
                break;
            }
            want += if a == caddr() { k as u64 } else { 0 };
        }
    }
    t.check(&format!("quic migration: what is in flight counts on its path: {out_a} bytes out on the old one (packets {first}..{last}), the new one's check at once ({there} of 1200 bytes there, {out_b} in flight, {acked_b} after an ACK of the old one's), the old one asked ({asked}); back on it with its own ({back:?}, {want} out there)"), grown && moved && out_a > 20_000 && asked == 1 && there >= 1 && out_b >= 1200 && out_b <= 12_000 && acked_b == out_b && back == Some(want));
    // the copy of a packet (9) moved the server to B; then a packet of probing frames alone (11) and
    // the client's next (10) from A, where it is: the highest with more than probing frames says
    // where the peer is (RFC 9000 9.3), so the server is back on A
    let mut n = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
    n.run(2000);
    let _ = n.server().take_events();
    let now = n.now;
    let mut three = Vec::new();
    for i in 0..2u8 {
        if let Some(id) = n.c.open(true) {
            let _ = n.c.write(id, &[i; 50]);
        }
        three.extend(n.c.send(&mut buf, now).map(|(k, _)| buf[..k].to_vec()));
    }
    // (a PATH_RESPONSE off the path goes alone)
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::PathChallenge([6; 8]));
    n.c.test_frames_from(netpkt::quic::Level::App, &f, Addr::v4([10, 0, 0, 77], 443), 1200, now);
    let probe = n.c.send(&mut buf, now).map(|(k, to)| (buf[..k].to_vec(), to));
    let alone = probe.as_ref().is_some_and(|d| d.1 != saddr());
    three.extend(probe.map(|d| d.0));
    let b = Addr::v4([10, 9, 9, 4], 50046);
    let mut at = Vec::new();
    for (i, from) in [(0usize, b), (2, b), (1, caddr())] {
        n.from = from;
        if let Some(d) = three.get(i) {
            n.to_server(&mut d.clone());
        }
        at.push(n.server().peer());
    }
    let back = has(&n.server().take_events(), |e| *e == Event::PathFailed(caddr()));
    let (_, ok) = exchange(&mut n, 5000);
    t.check(&format!("quic migration: a probing packet of a higher number keeps the server from no way back (the probe alone {alone}, at {at:?}, back {back}, then {ok})"), three.len() == 3 && alone && at == [b, b, caddr()] && back && ok && n.server().peer() == caddr());
    // the client's own move, the server's PATH_CHALLENGE on the path left: it comes on the old
    // socket and is answered there (RFC 9000 8.2.2), alone, in 1200 bytes, under that path's ID;
    // the server goes on with the new path, and asks the old one no more
    let mut n = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
    n.run(2000);
    let _ = n.server().take_events();
    let now = n.now;
    let cid0 = n.server().local_cids().first().cloned().unwrap_or_default();
    let moved = n.c.migrate(now);
    // (data with it: probing frames alone move no server)
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, b"from the new port");
    }
    let newp = Addr::v4([10, 0, 0, 1], 50047);
    n.from = newp;
    let mut spins = 0u32;
    while let Some((k, _)) = n.c.send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        n.to_server(&mut buf[..k].to_vec());
    }
    let (mut old, mut new) = (Vec::new(), Vec::new());
    let mut spins = 0u32;
    while let Some((k, to)) = n.server().send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        if to == caddr() { old.push(buf[..k].to_vec()) } else { new.push(buf[..k].to_vec()) }
    }
    let asked = old.len();
    let none = n.c.send_old(&mut buf, now).is_none();
    for mut d in old {
        n.c.next_on_old_socket();
        n.c.recv(&mut d, saddr(), now);
    }
    let answer = n.c.send_old(&mut buf, now).map(|(k, to)| (buf[..k].to_vec(), to));
    let once = n.c.send_old(&mut buf, now).is_none();
    let fits = answer.as_ref().is_some_and(|(d, to)| d.len() >= 1200 && *to == saddr() && d[1..9] == cid0[..]);
    // the answer reaches the server from the old port: the challenge is answered, and nothing else
    // in it says the client is there
    n.from = caddr();
    if let Some((mut d, _)) = answer {
        n.to_server(&mut d);
    }
    let on_new = n.server().peer() == newp && n.server().fallback() == Some(caddr());
    n.from = newp;
    n.now += 200_000;
    let later = n.now;
    n.server().on_timeout(later);
    let mut again = 0;
    let mut spins = 0u32;
    while let Some((_, to)) = n.server().send(&mut buf, later) {
        if spun(&mut spins) {
            break;
        }
        again += (to == caddr()) as u32;
    }
    for mut d in new {
        n.c.recv(&mut d, saddr(), later);
    }
    let (_, ok) = exchange(&mut n, 5000);
    let ev = n.server().take_events();
    t.check(&format!("quic migration: a PATH_CHALLENGE on the path a client leaves is answered on its old socket (moved {moved}, asked {asked}, none before {none}, fits {fits}, once {once}, the server stays on the new path {on_new}, asks again {again}, then {ok})"), moved && asked == 1 && none && fits && once && on_new && again == 0 && ok && has(&ev, |e| *e == Event::Migrated(newp)) && !has(&ev, |e| matches!(e, Event::PathFailed(_))));
    // ... the move fails before the answer goes: the old socket is the one in use again, and the
    // answer goes as any on the path
    let mut n = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
    n.run(2000);
    let _ = n.c.take_events();
    let now = n.now;
    let moved = n.c.migrate(now);
    let mut spins = 0u32;
    while n.c.send(&mut buf, now).is_some() {
        if spun(&mut spins) {
            break;
        }
    }
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::PathChallenge([4; 8]));
    n.c.test_frames_on_old(&f, now);
    let mut failed = false;
    for _ in 0..50 {
        let Some(at) = n.c.timeout() else { break };
        n.now = n.now.max(at);
        n.c.on_timeout(n.now);
        if has(&n.c.take_events(), |e| matches!(e, Event::PathFailed(_))) {
            failed = true;
            break;
        }
    }
    let now = n.now;
    let by_old = n.c.send_old(&mut buf, now).is_some();
    let waits = n.c.test_responses();
    t.check(&format!("quic migration: ... the move failed first: the answer waits for the path in use (moved {moved}, failed {failed}, by the old socket {by_old}, {waits} waiting)"), moved && failed && !by_old && waits == 1);
    // the new path's PATH_CHALLENGE acknowledged, its PATH_RESPONSE lost: it goes again a PTO later with
    // data of its own, and the path is validated by that one's answer, not given up (RFC 9000 8.2.4)
    let mut n = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
    n.run(2000);
    let _ = n.server().take_events();
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, &[8u8; 3000]);
    }
    let b = Addr::v4([10, 9, 9, 3], 50048);
    n.from = b;
    let now = n.now;
    let mut spins = 0u32;
    while let Some((k, _)) = n.c.send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        n.to_server(&mut buf[..k].to_vec());
    }
    let first = n.server().test_next_pn(2);
    let mut spins = 0u32;
    while n.server().send(&mut buf, now).is_some() {
        if spun(&mut spins) {
            break;
        }
    }
    let last = n.server().test_next_pn(2).saturating_sub(1);
    let one: Vec<[u8; 8]> = n.server().test_challenges().iter().map(|c| c.0).collect();
    // (the ACK alone: the client's answer was lost)
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::Ack { ranges: alloc::vec![(first, last)], delay: 0, ecn: None });
    n.server().test_frames_from(netpkt::quic::Level::App, &f, b, 60, now);
    let at = n.server().timeout().unwrap_or(0);
    n.now = at.max(now);
    let later = n.now;
    n.server().on_timeout(later);
    let mut spins = 0u32;
    while let Some((k, to)) = n.server().send(&mut buf, later) {
        if spun(&mut spins) {
            break;
        }
        if to == b {
            n.c.recv(&mut buf[..k].to_vec(), saddr(), later);
        }
    }
    let two: Vec<[u8; 8]> = n.server().test_challenges().iter().map(|c| c.0).collect();
    n.run(50);
    let ev = n.server().take_events();
    t.check(&format!("quic migration: a PATH_CHALLENGE whose answer was lost goes again before the path is given up ({} sent, then {} after {} us)", one.len(), two.len(), at.saturating_sub(now)), one.len() == 1 && two.len() == 2 && two[0] == one[0] && two[1] != one[0] && at > now && at < now + 1_000_000 && has(&ev, |e| *e == Event::Migrated(b)) && !has(&ev, |e| matches!(e, Event::PathFailed(_))));
    // a client whose port changed under it (the old one dead): the old path's PATH_CHALLENGEs are
    // lost, and that is no congestion of the path in use, whose state the same host kept
    let mut n = Net::new(&p, qcfg(|c| c.mtu_discovery = false), None, false, None);
    n.run(2000);
    let (_, grown) = exchange(&mut n, 300_000);
    n.run(500);
    let before = window(&n.server().debug_state());
    let lost_before = n.server().stats().lost_packets;
    n.from = Addr::v4([10, 0, 0, 1], 50044);
    let (_, ok) = exchange(&mut n, 2000);
    n.run(3000);
    let after = window(&n.server().debug_state());
    let lost = n.server().stats().lost_packets - lost_before;
    t.check(&format!("quic migration: the PATH_CHALLENGE lost on the path left is no congestion of the new one ({lost} lost, window {before:?} -> {after:?})"), grown && ok && n.server().peer() == n.from && lost > 0 && before.is_some() && after >= before);
    // a client does not follow a copy of its server's packet from elsewhere, nor before the
    // handshake is confirmed a server the client's
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.from = ll(1);
    let mut buf = alloc::vec![0u8; 1500];
    let mut spins = 0u32;
    let mut early = true;
    for _ in 0..10 {
        let now = n.now;
        while let Some((k, _)) = n.c.send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            if n.s.is_some() {
                let confirmed = n.server().is_confirmed();
                n.from = ll(2);
                n.to_server(&mut buf[..k].to_vec());
                n.from = ll(1);
                early &= confirmed || n.server().peer() == ll(1);
            }
            n.to_server(&mut buf[..k].to_vec());
        }
        let mut back = Vec::new();
        while let Some((k, to)) = n.server().send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            if to == ll(1) {
                back.push(buf[..k].to_vec());
            }
        }
        for d in back {
            n.c.recv(&mut d.clone(), ll(7), now);
            n.c.recv(&mut d.clone(), saddr(), now);
        }
    }
    n.run(3000);
    let (_, ok) = exchange(&mut n, 5000);
    t.check(&format!("quic: copies by another interface first, all through the handshake: each side stays with its peer (before it was confirmed {early}, then {ok})"), early && ok && n.c.peer() == saddr() && n.server().peer() == ll(1));
    // short packets from a new address that came before the server's 1-RTT keys: kept, and when
    // the keys come their move credits their datagrams' lengths to the new path (three times them
    // the server may send there), not the length of the datagram that brought the keys -- the
    // second one's too, though it comes from the path in use by the time it is read
    for take in [1usize, 2] {
        let mut n = Net::new(&p, Config::default(), None, false, None);
        let mut buf = alloc::vec![0u8; 1500];
        let now = n.now;
        // the handshake up to the client's 1-RTT keys (the server's Finished in), its own Finished
        // not sent yet
        let mut spins = 0u32;
        for _ in 0..10 {
            while let Some((k, _)) = n.c.send(&mut buf, now) {
                if spun(&mut spins) {
                    break;
                }
                let mut d = buf[..k].to_vec();
                n.to_server(&mut d);
            }
            let mut back = Vec::new();
            if let Some(s) = n.s.as_mut() {
                while let Some((k, _)) = s.send(&mut buf, now) {
                    if spun(&mut spins) {
                        break;
                    }
                    back.push(buf[..k].to_vec());
                }
            }
            for mut d in back {
                n.c.recv(&mut d, saddr(), now);
            }
            if n.c.debug_state().contains(" 1rtt true") {
                break;
            }
        }
        if let Some(id) = n.c.open(true) {
            let _ = n.c.write(id, &[3u8; 4000]);
        }
        // the client's packets apart: its short ones each a datagram of its own, the long ones of a
        // datagram together
        let (mut shorts, mut longs) = (Vec::new(), Vec::new());
        let mut spins = 0u32;
        while let Some((k, _)) = n.c.send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            let (mut at, mut long) = (0, Vec::new());
            while at < k {
                let Some(h) = packet::parse(&buf[at..k], 8) else { break };
                let end = at + h.end;
                if h.long() {
                    long.extend_from_slice(&buf[at..end]);
                } else {
                    shorts.push(buf[at..end].to_vec());
                }
                at = end;
            }
            if !long.is_empty() {
                longs.push(long);
            }
        }
        let x = Addr::v4([10, 0, 0, 1], 50060);
        let xlen = shorts.iter().take(take).map(|d| d.len() as u64).sum::<u64>();
        for mut d in shorts.iter().take(take).cloned() {
            n.from = x;
            n.to_server(&mut d);
        }
        n.from = caddr();
        for mut d in longs {
            n.to_server(&mut d);
        }
        let st = n.server().debug_state();
        let allowance = st.split(" allowance ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse::<u64>().ok());
        t.check(&format!("quic migration: {take} short packets kept for their keys move the server with their own datagrams' lengths, each once (allowance {allowance:?}, {xlen} bytes, {} short packets in all)", shorts.len()), shorts.len() >= take && n.server().peer() == x && allowance == Some(3 * xlen));
    }
    // the client moves itself (a new local address): a new connection ID, the path validated
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let moved = n.c.migrate(n.now);
    n.from = Addr::v4([10, 0, 0, 7], 40000);
    let (_, ok) = exchange(&mut n, 20_000);
    let state = n.c.debug_state();
    t.check(&format!("quic migration: the client's own move to another address, the connection ID of the old path retired once the new one is validated ({:?})", seqs(&state)), moved && ok && n.server().peer() == n.from && state.contains("dcid_seq 1 ") && !seqs(&state).contains(&0));
    // a NAT's new port: the server's first PATH_CHALLENGE there goes small (3 times the 300 bytes
    // that came), the next, after more came, in 1200 bytes with data of its own; the answer to
    // the small one validates the address but does not end the check (the MTU unproven), the
    // answer to the full one does
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let _ = n.server().take_events();
    let newp = Addr::v4([10, 0, 0, 1], 50021);
    n.from = newp;
    let sid = n.c.open(true).unwrap_or(0);
    let _ = n.c.write(sid, &[1u8; 100]);
    let mut buf = alloc::vec![0u8; 1500];
    let now = n.now;
    if let Some((k, _)) = n.c.send(&mut buf[..300], now) {
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    let mut spins = 0u32;
    while n.server().send(&mut buf, now).is_some() {
        if spun(&mut spins) {
            break;
        }
    }
    let _ = n.c.write(sid, &[2u8; 3000]);
    let mut spins = 0u32;
    while let Some((k, _)) = n.c.send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    n.server().test_rechallenge();
    let mut spins = 0u32;
    while n.server().send(&mut buf, now).is_some() {
        if spun(&mut spins) {
            break;
        }
    }
    let tokens = n.server().test_challenges();
    let (small, full) = (tokens.iter().find(|t| !t.1).map(|t| t.0), tokens.iter().find(|t| t.1).map(|t| t.0));
    let mut moved_small = false;
    if let Some(d) = small {
        let mut f = Vec::new();
        frame::put(&mut f, &Frame::PathResponse(d));
        n.server().test_frames_from(netpkt::quic::Level::App, &f, newp, 100, now);
        moved_small = has(&n.server().take_events(), |e| matches!(e, Event::Migrated(_)));
    }
    let mut moved_full = false;
    if let Some(d) = full {
        let mut f = Vec::new();
        frame::put(&mut f, &Frame::PathResponse(d));
        n.server().test_frames_from(netpkt::quic::Level::App, &f, newp, 100, now);
        moved_full = has(&n.server().take_events(), |e| matches!(e, Event::Migrated(_)));
    }
    t.check(&format!("quic migration: each PATH_CHALLENGE its own data: the answer to the small one does not end the check, the one to 1200 bytes does ({} sent, small {}, full {}, moved {moved_small} then {moved_full})", tokens.len(), small.is_some(), full.is_some()), small.is_some() && full.is_some() && small != full && !moved_small && moved_full);
    // two moves before the first is decided: the second is refused; nothing of the new path
    // reaches the server, the first fails, and the client is back on the path it came from
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let first = n.c.migrate(n.now);
    let second = n.c.migrate(n.now);
    n.drop = |from_client, _| from_client;
    n.run(5000);
    let ce = n.c.take_events();
    let failed = has(&ce, |e| matches!(e, Event::PathFailed(_)));
    // back on the old path with its own connection ID (0), the failed path's (1) retired: no ID
    // goes from two addresses
    let back = n.c.debug_state();
    n.drop = |_, _| false;
    let (_, ok) = exchange(&mut n, 20_000);
    let again = n.c.migrate(n.now);
    t.check(&format!("quic migration: a second move before the first is decided is refused; the first fails back to the old path and its connection ID (first {first}, second {second}, failed {failed}, IDs {:?} in use {}, then {ok}, a move later {again})", seqs(&back), back.contains("dcid_seq 0 ")), first && !second && failed && back.contains("dcid_seq 0 ") && !seqs(&back).contains(&1) && ok && again);
    // the old path's connection ID retired by the peer while the move is undecided (Retire Prior
    // To 1): when the move fails, the client takes another unused ID, not the failed path's
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let first = n.c.migrate(n.now);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: 31, retire_prior_to: 1, cid: &[7; 8], token: [3; 16] });
    let now = n.now;
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    n.drop = |from_client, _| from_client;
    n.run(5000);
    let failed = has(&n.c.take_events(), |e| matches!(e, Event::PathFailed(_)));
    let back = n.c.debug_state();
    let in_use: Option<u64> = back.split("dcid_seq ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse().ok());
    t.check(&format!("quic migration: the old ID retired during the move, the move failed: another unused ID in use ({in_use:?}, IDs {:?}), the failed path's retired", seqs(&back)), first && failed && in_use.is_some_and(|s| s != 0 && s != 1) && !seqs(&back).contains(&1) && !seqs(&back).contains(&0));
    // a server that forbids it: migrate says no
    let cfg = qcfg(|c| { c.disable_migration = true; });
    let mut n = Net::new(&p, cfg.clone(), None, false, None);
    n.run(2000);
    t.check("quic migration: refused when the peer sent disable_active_migration", !n.c.migrate(n.now));
    // ... the port a NAT changed under the client is no move of its own: that path is validated
    // and followed; packets from another host are dropped (the server stays where it was)
    let mut n = Net::new(&p, cfg.clone(), None, false, None);
    n.run(2000);
    let _ = n.server().take_events();
    n.from = Addr::v4([10, 0, 0, 1], 50009);
    let (_, ok) = exchange(&mut n, 20_000);
    let se = n.server().take_events();
    t.check("quic migration: a server that forbids moves still follows a NAT's new port (the path validated)", ok && has(&se, |e| *e == Event::Migrated(Addr::v4([10, 0, 0, 1], 50009))) && n.server().peer() == n.from);
    let mut n = Net::new(&p, cfg.clone(), None, false, None);
    n.run(2000);
    let before = n.server().stats().recv_packets;
    n.from = Addr::v4([10, 9, 9, 9], 50009);
    let (_, ok) = exchange(&mut n, 20_000);
    t.check(&format!("quic migration: ... and drops the packets of another host (exchange {ok}, packets taken {})", n.server().stats().recv_packets - before), !ok && n.server().peer() == caddr() && n.server().stats().recv_packets == before);
    // the client moves from a new port: the server answers on the new path at once (its
    // PATH_CHALLENGE), the datagram from there counted for its limit
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    n.from = Addr::v4([10, 0, 0, 1], 50002);
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, b"from elsewhere");
    }
    let mut buf = alloc::vec![0u8; 1500];
    let mut sent = false;
    if let Some((k, _)) = n.c.send(&mut buf, n.now) {
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
        sent = true;
    }
    let now = n.now;
    // (the path left is asked too)
    let mut to = Vec::new();
    let mut spins = 0u32;
    while let Some((_, a)) = n.server().send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        to.push(a);
    }
    t.check(&format!("quic migration: the server answers on the new path before the client's next datagram ({} datagrams)", to.len()), sent && to.contains(&n.from) && to.iter().all(|a| *a == n.from || *a == caddr()));
    // the server's preferred address: asked for before the handshake is confirmed, no (and it
    // stays for later); once confirmed, the move
    let pref = qcfg(|c| {
        c.preferred_address = Some((Some(([10, 0, 0, 9], 4433)), None));
    });
    // the preferred address's connection ID counts toward the client's limit of 8: with it 8 in
    // all are taken, one more is CONNECTION_ID_LIMIT_ERROR
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    n.run(2000);
    let _ = n.c.take_events();
    let have = seqs(&n.c.debug_state()).len();
    let now = n.now;
    let mut f = Vec::new();
    // (more held than leaves room for the preferred one: the check below fails, no frames made)
    for i in 0..(7usize.saturating_sub(have)) as u64 {
        frame::put(&mut f, &Frame::NewConnectionId { seq: 40 + i, retire_prior_to: 0, cid: &[0x60 + i as u8; 8], token: [i as u8; 16] });
    }
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    let full = !has(&n.c.take_events(), |e| matches!(e, Event::Closed { .. }));
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: 60, retire_prior_to: 0, cid: &[0x7f; 8], token: [9; 16] });
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    let over = has(&n.c.take_events(), |e| matches!(e, Event::Closed { code: netpkt::quic::CONNECTION_ID_LIMIT_ERROR, by_peer: false, .. }));
    t.check(&format!("quic migration: the preferred address's connection ID counts toward the limit ({have} held besides it: 8 in all taken {full}, one more refused {over})"), have < 7 && full && over);
    // the highest ID of the server's retired by the client (as after a failed move), then its
    // NEW_CONNECTION_ID again with a Retire Prior To of its own number: every other ID goes, the
    // one in use among them, and none is left.  Nothing goes under an old one (RFC 9000 5.1.2):
    // no stream data, retirement, MTU probe (the client's buffer was too small for one before),
    // PATH_RESPONSE or ACK, at whatever timer, and no timer comes again and again for them.  All
    // of it goes once a new ID of the server's comes, under that one, the old ones retired
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.cbuf = 1300;
    n.run(2000);
    let held = seqs(&n.c.debug_state());
    let top = held.iter().copied().max().unwrap_or(0);
    let olds = n.server().local_cids();
    let mut buf = alloc::vec![0u8; 1500];
    // (a datagram of the server's on its way: it will ask for an ACK)
    let now = n.now;
    let _ = n.server().open(true).map(|id| n.server().write(id, b"from the server"));
    let due = n.server().send(&mut buf, now).map(|(k, _)| buf[..k].to_vec());
    // (a datagram of the client's in flight: its PTO would come)
    let lost = n.c.open(true).map(|id| n.c.write(id, b"lost on its way")).is_some() && n.c.send(&mut buf, now).is_some();
    // (the ID and its token as the server gave them: the same frame again but for Retire Prior To)
    let given = n.c.test_remote_cid(top);
    let (gcid, gtoken) = given.clone().unwrap_or_default();
    n.c.test_retire(top);
    let id = n.c.open(true);
    if let Some(id) = id {
        let _ = n.c.write(id, b"held back");
        let _ = n.c.finish(id);
    }
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: top, retire_prior_to: top, cid: &gcid, token: gtoken });
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    let none_left = given.is_some() && seqs(&n.c.debug_state()).is_empty() && !n.c.is_closing();
    // what would send something now: the server's datagram, challenges on the path and off it
    if let Some(mut d) = due.clone() {
        n.c.recv(&mut d, saddr(), now);
    }
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::PathChallenge([7; 8]));
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    n.c.test_frames_from(netpkt::quic::Level::App, &f, Addr::v4([10, 0, 0, 77], 443), 1200, now);
    // ten seconds of the client's timers: how many, and what goes
    let (mut timers, mut gone) = (0, 0);
    for _ in 0..1000 {
        gone += n.c.send(&mut buf, n.now).is_some() as u32;
        match n.c.timeout().filter(|at| *at <= now + 10_000_000) {
            Some(at) => {
                timers += 1;
                n.now = n.now.max(at);
                n.c.on_timeout(n.now);
            }
            None => break,
        }
    }
    n.now = now + 10_000_000;
    // (a timer of the caller's own: no PTO counts up while nothing can go)
    n.c.on_timeout(n.now);
    let pto = n.c.debug_state().split(" pto_count ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse::<u32>().ok());
    t.check(&format!("quic migration: Retire Prior To takes every ID held ({held:?}, {top} retired before): nothing goes under an old one ({gone} datagrams in 10 s, {timers} timers, pto_count {pto:?})"), held.len() > 1 && due.is_some() && lost && none_left && gone == 0 && timers < 10 && pto == Some(0) && !n.c.is_closed());
    // the server hears of the one retired (as by a packet before): its new one, and all goes
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::RetireConnectionId(top));
    let now = n.now;
    n.server().test_frames(netpkt::quic::Level::App, &f, now);
    let mut back = Vec::new();
    let mut spins = 0u32;
    while let Some((k, _)) = n.server().send(&mut buf, now) {
        if spun(&mut spins) {
            break;
        }
        back.push(buf[..k].to_vec());
    }
    for mut d in back {
        n.c.recv(&mut d, saddr(), now);
    }
    let first = n.c.send(&mut buf, now).map(|(k, _)| buf[..k].to_vec()).unwrap_or_default();
    let fresh = first.len() > 9 && !olds.iter().any(|c| c.as_slice() == &first[1..9]);
    n.to_server(&mut first.clone());
    n.run(3000);
    let mut got = [0u8; 64];
    let later = id.and_then(|id| n.server().read(id, &mut got).ok()).map(|(k, fin)| (Vec::from(&got[..k]), fin));
    let in_use = n.c.debug_state().split("dcid_seq ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse::<u64>().ok());
    let retired = !olds.is_empty() && !n.server().local_cids().iter().any(|c| olds.contains(c));
    t.check(&format!("quic migration: ... and all of it once a new one came, under that one, the old ones retired (under a new one {fresh}, {later:?}, ID in use {in_use:?}, old ones retired {retired})"), fresh && later == Some((b"held back".to_vec(), true)) && in_use.is_some_and(|s| s > top) && retired);
    // a close has no ID to go under either: the connection ends on this side all the same
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let top = seqs(&n.c.debug_state()).into_iter().max().unwrap_or(0);
    let given = n.c.test_remote_cid(top);
    let (gcid, gtoken) = given.clone().unwrap_or_default();
    n.c.test_retire(top);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: top, retire_prior_to: top, cid: &gcid, token: gtoken });
    let now = n.now;
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    // (the frame itself ended nothing: the close does)
    let open = given.is_some() && seqs(&n.c.debug_state()).is_empty() && !n.c.is_closing();
    n.c.close(0, b"bye", now);
    let sent = n.c.send(&mut buf, now).is_some();
    let at = n.c.timeout();
    if let Some(at) = at {
        n.c.on_timeout(at);
    }
    t.check(&format!("quic migration: ... a close without a connection ID goes nowhere, the connection ends (open before {open}, sent {sent}, at {at:?})"), top > 0 && open && !sent && n.c.is_closed());
    // ... but the preferred address's ID (1), not used yet, is as good on any path (RFC 9000 9.6.3):
    // with Retire Prior To 1 and all others retired before, the connection goes on under it, the
    // offer ends (no probe under an ID in use elsewhere)
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    n.run(2000);
    let held = seqs(&n.c.debug_state());
    let top = held.iter().copied().max().unwrap_or(0);
    let offer = n.c.preferred_address().map(|a| a.cid.clone());
    let given = n.c.test_remote_cid(top);
    let (gcid, gtoken) = given.clone().unwrap_or_default();
    for seq in held.iter().filter(|s| **s > 1) {
        n.c.test_retire(*seq);
    }
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: top, retire_prior_to: 1, cid: &gcid, token: gtoken });
    let now = n.now;
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    let (after, offered) = (seqs(&n.c.debug_state()), n.c.preferred_address().is_some());
    if let Some(id) = n.c.open(true) {
        let _ = n.c.write(id, b"goes on");
    }
    let first = n.c.send(&mut buf, now).map(|(k, _)| buf[..k].to_vec()).unwrap_or_default();
    let under = first.len() > 9 && offer.as_deref() == Some(&first[1..9]);
    n.to_server(&mut first.clone());
    let probed = n.c.migrate_to_preferred(Addr::v4([10, 0, 0, 9], 4433), now);
    let (_, ok) = exchange(&mut n, 5000);
    t.check(&format!("quic migration: Retire Prior To leaves the preferred address's ID alone: the connection goes on under it, the offer ends ({held:?} held before, {after:?} after; under it {under}, offered still {offered}, probed {probed}, then {ok})"), given.is_some() && top > 1 && !held.contains(&1) && after == [1] && under && !offered && !probed && ok);
    // a connection ID of the server's that the client retired (sequence number 0, after a move
    // of its own): its NEW_CONNECTION_ID again (late, or sent again) is not taken back
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let cid0 = n.server().local_cids().first().cloned().unwrap_or_default();
    let moved = n.c.migrate(n.now);
    n.run(3000);
    let retired = !seqs(&n.c.debug_state()).contains(&0);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: 0, retire_prior_to: 0, cid: &cid0, token: [0; 16] });
    let now = n.now;
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    let after = seqs(&n.c.debug_state());
    t.check(&format!("quic migration: a retired connection ID's NEW_CONNECTION_ID again is not taken back (moved {moved}, retired {retired}, then {after:?})"), moved && retired && !cid0.is_empty() && !after.contains(&0) && !n.c.is_closed());
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    let mut buf = alloc::vec![0u8; 1500];
    let mut spins = 0u32;
    while let Some((k, _)) = n.c.send(&mut buf, n.now) {
        if spun(&mut spins) {
            break;
        }
        let mut d = buf[..k].to_vec();
        n.to_server(&mut d);
    }
    let now = n.now;
    if let Some(s) = n.s.as_mut() {
        let mut spins = 0u32;
        while let Some((k, _)) = s.send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            let mut d = buf[..k].to_vec();
            n.c.recv(&mut d, saddr(), now);
        }
    }
    let unconfirmed = !n.c.is_confirmed();
    let early = n.c.migrate_to_preferred(Addr::v4([10, 0, 0, 9], 4433), n.now);
    n.run(2000);
    let later = n.c.is_confirmed() && n.c.migrate_to_preferred(Addr::v4([10, 0, 0, 9], 4433), n.now);
    t.check("quic migration: the preferred address asked for too early: no, and it stays for later", unconfirmed && !early && later);
    // one move at a time: while the preferred address is probed, migrate says no; while a move
    // of migrate is undecided the preferred address waits, and the offer stays for later
    let alias = Addr::v4([10, 0, 0, 9], 4433);
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    n.alias = Some(alias);
    n.run(2000);
    let now = n.now;
    let probing = n.c.migrate_to_preferred(alias, now);
    let refused = !n.c.migrate(now);
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    n.alias = Some(alias);
    n.run(2000);
    let now = n.now;
    let moving = n.c.migrate(now);
    let waits = !n.c.migrate_to_preferred(alias, now);
    n.run(3000);
    let now = n.now;
    let later = n.c.migrate_to_preferred(alias, now);
    t.check(&format!("quic migration: one move at a time (probing {probing}, migrate refused {refused}; moving {moving}, the preferred address waits {waits}, later taken {later})"), probing && refused && moving && waits && later);
    // the preferred address is probed first: where it answers, the connection moves there; where
    // it does not, the connection stays (no move in between) and data goes on
    for answers in [true, false] {
        let mut n = Net::new(&p, pref.clone(), None, false, None);
        if answers {
            n.alias = Some(Addr::v4([10, 0, 0, 9], 4433));
        }
        n.run(2000);
        let _ = n.c.take_events();
        let started = n.c.migrate_to_preferred(Addr::v4([10, 0, 0, 9], 4433), n.now);
        n.run(3000);
        let probed = n.from_alias;
        let (_, ok) = exchange(&mut n, 10_000);
        let data = n.from_alias - probed;
        let ce = n.c.take_events();
        let moved = has(&ce, |e| *e == Event::Migrated(Addr::v4([10, 0, 0, 9], 4433)));
        if answers {
            t.check(&format!("quic migration: the preferred address answers its probe: the connection moves there, both ways ({probed} datagrams from it, then {data})"), started && ok && moved && n.c.peer() == Addr::v4([10, 0, 0, 9], 4433) && probed > 0 && data >= 10_000 / 1200);
        } else {
            t.check("quic migration: the preferred address silent: no move at any time, data goes on", started && ok && probed + data == 0 && !has(&ce, |e| matches!(e, Event::Migrated(_))) && n.c.peer() == saddr());
        }
    }
    // the client's MTU search found 1452 on the old path; the preferred address's path begins
    // at 1200 and its congestion window at 1200's initial one (12000), read as the move happens
    // (the server's datagrams one at a time: no ACK of the new path counted yet)
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    n.alias = Some(Addr::v4([10, 0, 0, 9], 4433));
    n.run(3000);
    let _ = n.c.take_events();
    let mtu_before = n.c.path_mtu();
    let started = n.c.migrate_to_preferred(Addr::v4([10, 0, 0, 9], 4433), n.now);
    let window = |c: &Conn| c.debug_state().split(" cc ").nth(1).and_then(|r| r.split(" probes").next()).and_then(|c| c.split(" / ").nth(1)).and_then(|w| w.trim().parse::<u64>().ok());
    let (mut win, mut spins) = (None, 0u32);
    let mut buf = alloc::vec![0u8; 1500];
    'moved: for _ in 0..64 {
        while let Some((k, _)) = n.c.send(&mut buf, n.now) {
            if spun(&mut spins) {
                break 'moved;
            }
            let mut d = buf[..k].to_vec();
            n.to_server(&mut d);
        }
        let now = n.now;
        let mut answers = Vec::new();
        if let Some(s) = n.s.as_mut() {
            while let Some((k, _)) = s.send(&mut buf, now) {
                if spun(&mut spins) {
                    break;
                }
                answers.push(buf[..k].to_vec());
            }
        }
        for mut d in answers {
            n.c.recv(&mut d, saddr(), now);
            if has(&n.c.take_events(), |e| matches!(e, Event::Migrated(_))) {
                win = window(&n.c);
                break 'moved;
            }
        }
        // nothing to send: the next timer (the probe's own among them)
        match [n.c.timeout(), n.s.as_ref().and_then(|s| s.timeout())].into_iter().flatten().min() {
            Some(at) => {
                n.now = n.now.max(at);
                let now = n.now;
                n.c.on_timeout(now);
                if let Some(s) = n.s.as_mut() {
                    s.on_timeout(now);
                }
            }
            None => break,
        }
    }
    t.check(&format!("quic migration: the preferred address's path starts with the congestion window of 1200 bytes ({win:?}; the old path's MTU {mtu_before})"), started && mtu_before == 1452 && win == Some(12_000) && n.c.peer() == Addr::v4([10, 0, 0, 9], 4433));
    // the probe's connection ID retired by the server meanwhile: the probe ends, no move to it
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    n.alias = Some(Addr::v4([10, 0, 0, 9], 4433));
    n.run(2000);
    let _ = n.c.take_events();
    let started = n.c.migrate_to_preferred(Addr::v4([10, 0, 0, 9], 4433), n.now);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: 30, retire_prior_to: 2, cid: &[8; 8], token: [2; 16] });
    let now = n.now;
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    n.run(2000);
    let ce = n.c.take_events();
    t.check("quic migration: the probe's connection ID retired meanwhile: no move to it", started && !has(&ce, |e| *e == Event::Migrated(Addr::v4([10, 0, 0, 9], 4433))));
    let (_, ok) = exchange(&mut n, 5000);
    t.check("quic migration: ... the connection stays on its path and carries data", ok && n.c.peer() == saddr() && !n.c.is_closed());
    // Retire Prior To 1 while the probe runs: the path in use moves to another ID than the
    // probe's, which the probe's answer then takes (not an ID retired meanwhile)
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    n.alias = Some(Addr::v4([10, 0, 0, 9], 4433));
    n.run(2000);
    let _ = n.c.take_events();
    let started = n.c.migrate_to_preferred(Addr::v4([10, 0, 0, 9], 4433), n.now);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: 31, retire_prior_to: 1, cid: &[7; 8], token: [3; 16] });
    let now = n.now;
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    let during = n.c.debug_state();
    n.run(3000);
    let ce = n.c.take_events();
    let state = n.c.debug_state();
    let moved = has(&ce, |e| *e == Event::Migrated(Addr::v4([10, 0, 0, 9], 4433)));
    let (_, ok) = exchange(&mut n, 5000);
    t.check("quic migration: Retire Prior To 1 during the probe: the path in use takes no probe ID", started && !during.starts_with("dcid_seq 1 "));
    t.check("quic migration: ... the probe's answer moves the connection to its ID, still the peer's", moved && state.starts_with("dcid_seq 1 ") && state.contains("remote_seqs [") && state.split("remote_seqs [").nth(1).is_some_and(|r| r.split(']').next().is_some_and(|l| l.split(", ").any(|x| x == "1"))) && ok);
    // Retire Prior To past 1 before the move is asked for: the offer is gone, its ID not used
    let mut n = Net::new(&p, pref.clone(), None, false, None);
    n.alias = Some(Addr::v4([10, 0, 0, 9], 4433));
    n.run(2000);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::NewConnectionId { seq: 32, retire_prior_to: 2, cid: &[6; 8], token: [4; 16] });
    let now = n.now;
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    let offered = n.c.preferred_address().is_some();
    let asked = n.c.migrate_to_preferred(Addr::v4([10, 0, 0, 9], 4433), n.now);
    t.check("quic migration: the preferred address's ID retired before the move: no offer, no move", !offered && !asked);
    // a NEW_CONNECTION_ID sent again with a higher Retire Prior To: the IDs below it go
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let mut f1 = Vec::new();
    frame::put(&mut f1, &Frame::NewConnectionId { seq: 20, retire_prior_to: 0, cid: &[9; 8], token: [1; 16] });
    let mut f2 = Vec::new();
    frame::put(&mut f2, &Frame::NewConnectionId { seq: 20, retire_prior_to: 15, cid: &[9; 8], token: [1; 16] });
    let now = n.now;
    n.c.test_frames(netpkt::quic::Level::App, &f1, now);
    n.c.test_frames(netpkt::quic::Level::App, &f2, now);
    let state = n.c.debug_state();
    t.check("quic: a known connection ID again with Retire Prior To 15: the ones below go", state.contains("dcid_seq 20 remote_seqs [20]"));
    // a PATH_RESPONSE alone, held back by the pacer: the pacer's timer is set for it, and it
    // goes when that fires (not only with the next packet of something else)
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let now = n.now;
    n.c.test_hold_pacer(now + 5000);
    let mut f = Vec::new();
    frame::put(&mut f, &Frame::PathChallenge([3; 8]));
    n.c.test_frames(netpkt::quic::Level::App, &f, now);
    let mut buf = alloc::vec![0u8; 1500];
    let held = n.c.send(&mut buf, now).is_none();
    let timer = n.c.timeout();
    n.c.on_timeout(now + 5000);
    let went = n.c.send(&mut buf, now + 5000).map(|(k, _)| k);
    t.check(&format!("quic: a PATH_RESPONSE held back by the pacer: the pacer's timer ({timer:?}), then it goes ({went:?} bytes)"), held && timer == Some(now + 5000) && went.is_some_and(|k| k >= 1200));
    // the same for the client's own PATH_CHALLENGE (a migration)
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    let now = n.now;
    let moved = n.c.migrate(now);
    n.c.test_hold_pacer(now + 5000);
    let held = n.c.send(&mut buf, now).is_none();
    let timer = n.c.timeout();
    n.c.on_timeout(now + 5000);
    let went = n.c.send(&mut buf, now + 5000).map(|(k, _)| k);
    t.check(&format!("quic: a migration's PATH_CHALLENGE held back by the pacer: the pacer's timer ({timer:?}), then it goes ({went:?} bytes)"), moved && held && timer == Some(now + 5000) && went.is_some_and(|k| k >= 1200));
}

fn closing(t: &mut T) {
    let p = pki();
    let mut n = Net::new(&p, Config::default(), None, false, None);
    n.run(2000);
    n.c.close(0x101, b"done", n.now);
    n.run(100);
    let se = n.server().take_events();
    t.check("quic close: the server hears the application's code and reason", has(&se, |e| *e == Event::Closed { app: true, code: 0x101, reason: String::from("done"), by_peer: true }));
    n.run(5000);
    t.check("quic close: both sides are closed after the draining period", n.c.is_closed() && n.server().is_closed());
    // the idle timeout
    let cfg = qcfg(|c| { c.idle_timeout_ms = 1000; });
    let mut n = Net::new(&p, cfg, None, false, None);
    n.run(500);
    n.run(3000);
    let ce = n.c.take_events();
    t.check("quic close: the idle timeout ends a silent connection", n.c.is_closed() && has(&ce, |e| matches!(e, Event::Closed { by_peer: false, .. })));
    // no reset_key given: the connection's own (from its seed), so an endpoint's zero key does
    // not forge a reset of it
    let mut z = Net::new(&p, Config::default(), None, false, None);
    z.run(2000);
    let _ = z.c.take_events();
    z.s = None;
    let id = z.c.open(true).unwrap_or(0);
    let _ = z.c.write(id, b"anyone?");
    let mut buf = alloc::vec![0u8; 1500];
    let mut delivered = false;
    if let Some((len, _)) = z.c.send(&mut buf, z.now) {
        let policy = Policy { tokens: &z.tokens, retry: false, reset_key: &[0; 32], may_reset: true };
        if let Action::Answer(mut a) = endpoint::unknown(&buf[..len], &caddr(), &policy, 0, [8; 32]) {
            // a stateless reset: a short header (form bit 0, fixed bit 1), 21 bytes at least
            delivered = a.len() >= 21 && a[0] & 0xc0 == 0x40;
            z.c.recv(&mut a, saddr(), z.now);
        }
    }
    t.check("quic: no reset_key given: a reset made with the zero key, delivered, is not taken", delivered && !z.c.is_closed() && !has(&z.c.take_events(), |e| matches!(e, Event::Closed { .. })));
    // a stateless reset from a server that lost the connection (its connections' reset key the
    // endpoint's too, as a server sets it: the default is a key of each connection's own)
    let mut n = Net::new(&p, qcfg(|c| { c.reset_key = [7; 32]; }), None, false, None);
    n.run(2000);
    let _ = n.c.take_events();
    n.s = None; // the server forgot it; its endpoint answers with a reset
    let id = n.c.open(true).unwrap_or(0);
    let _ = n.c.write(id, b"anyone?");
    let mut buf = alloc::vec![0u8; 1500];
    let mut reset = None;
    if let Some((len, _)) = n.c.send(&mut buf, n.now) {
        let policy = Policy { tokens: &n.tokens, retry: false, reset_key: &n.qcfg.reset_key, may_reset: true };
        if let Action::Answer(a) = endpoint::unknown(&buf[..len], &caddr(), &policy, 0, [8; 32]) {
            reset = Some(a);
        }
    }
    t.check("quic close: the endpoint answers a short header it does not know with a stateless reset", reset.as_ref().is_some_and(|r| r.len() >= packet::MIN_RESET && r[0] & 0x80 == 0));
    if let Some(mut r) = reset {
        n.c.recv(&mut r, saddr(), n.now);
    }
    let ce = n.c.take_events();
    t.check("quic close: the client takes the stateless reset", has(&ce, |e| matches!(e, Event::Closed { reason, .. } if reason == "stateless reset")));
    // Version Negotiation for a version we do not speak
    let mut d = alloc::vec![0u8; 1200];
    d[0] = 0xc0;
    d[1..5].copy_from_slice(&0x1a2a_3a4au32.to_be_bytes());
    d[5] = 8;
    d[14] = 0;
    let policy = Policy { tokens: &Tokens::new([1; 32]), retry: false, reset_key: &[0; 32], may_reset: false };
    let vn = endpoint::unknown(&d, &caddr(), &policy, 0, [4; 32]);
    let ok = match &vn {
        Action::Answer(a) => packet::parse(a, 8).is_some_and(|h| h.kind == packet::Kind::VersionNegotiation && packet::versions(h.token).is_some_and(|v| v.contains(&1))),
        _ => false,
    };
    t.check("quic: Version Negotiation lists version 1 for an unknown version", ok);
}

// ------------------------------------------------------------------ over UDP (netio::quic)

/// the answer of the HTTP/0.9 of the interop runner ("hq-interop"): a file of DIR, or for
/// /N (a number) N bytes of a pattern
/// the largest body /N gives (more than any interop transfer asks for)
const HQ_MAX_BODY: usize = 64 << 20;

/// a thread told to stop (its flag) and joined when this goes
struct StopJoin(Arc<core::sync::atomic::AtomicBool>, Option<plat::Thread>);

impl Drop for StopJoin {
    fn drop(&mut self) {
        self.0.store(true, core::sync::atomic::Ordering::SeqCst);
        if let Some(t) = self.1.take() {
            t.join();
        }
    }
}

fn hq_body(path: &str, www: Option<&str>) -> Option<Vec<u8>> {
    let p = path.trim_start_matches('/');
    if let Some(dir) = www {
        if p.is_empty() || p.contains('\\') {
            return None;
        }
        // a file inside the folder only: no "..", no link on the way (one may lead out of it)
        let mut at = String::from(dir);
        for part in p.split('/') {
            if part.is_empty() || part == "." || part == ".." {
                return None;
            }
            at = plat::fs::join(&at, part);
            if plat::fs::lstat(&at).is_none_or(|m| m.is_symlink()) {
                return None;
            }
        }
        return plat::read_file(&at);
    }
    // a size past the limit is refused before anything is allocated
    let n: usize = p.parse().ok().filter(|n| *n <= HQ_MAX_BODY)?;
    Some((0..n).map(|i| (i % 251) as u8).collect())
}

/// a UDP relay on loopback in front of `server`: datagrams of its client go there, the
/// server's back -- held while `hold` is set (and sent when it is cleared) -> its address, the
/// hold and halt flags, its thread
#[allow(clippy::type_complexity)]
fn relay(server: plat::net::SocketAddr) -> Option<(plat::net::SocketAddr, Arc<core::sync::atomic::AtomicBool>, Arc<core::sync::atomic::AtomicBool>, Option<plat::Thread>)> {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use plat::net::{IpAddr, SocketAddr, UdpSocket};
    let front = UdpSocket::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok()?;
    let back = UdpSocket::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok()?;
    let at = front.local_addr().ok()?;
    let (hold, halt) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (h2, s2) = (hold.clone(), halt.clone());
    let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
        let mut buf = alloc::vec![0u8; 2048];
        let mut client: Option<SocketAddr> = None;
        let mut held: Vec<Vec<u8>> = Vec::new();
        let t0 = plat::time_us();
        while !s2.load(SeqCst) && plat::time_us() - t0 < 60_000_000 {
            // (1 ms each: 0 would wait for ever)
            if let Ok((n, from)) = front.recv_from(&mut buf, 1) {
                client = Some(from);
                let _ = back.send_to(&buf[..n], &server);
            }
            if let Ok((n, _)) = back.recv_from(&mut buf, 1) {
                held.push(buf[..n].to_vec());
            }
            if !h2.load(SeqCst) {
                if let Some(c) = client {
                    for d in held.drain(..) {
                        let _ = front.send_to(&d, &c);
                    }
                }
            }
        }
    }));
    Some((at, hold, halt, th))
}

/// a UDP relay on loopback in front of `server` for a client that moves to a second port, each of its
/// ports by a socket of its own (so the server sees the move).  What the server sends to the
/// second port is held until the client answered from the first (700 ms at most: a move waits
/// for a second) -> its address, the lengths of what came from the first port after the second was
/// seen, the halt flag, its thread
#[allow(clippy::type_complexity)]
fn two_ports(server: plat::net::SocketAddr) -> Option<(plat::net::SocketAddr, Arc<plat::sync::Mutex<Vec<usize>>>, Arc<core::sync::atomic::AtomicBool>, Option<plat::Thread>)> {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use plat::net::{IpAddr, SocketAddr, UdpSocket};
    let local = SocketAddr::new(IpAddr::LOCALHOST_V4, 0);
    let front = UdpSocket::bind(&local).ok()?;
    let at = front.local_addr().ok()?;
    let backs = [UdpSocket::bind(&local).ok()?, UdpSocket::bind(&local).ok()?];
    let (seen, halt) = (Arc::new(plat::sync::Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)));
    let (s2, h2) = (seen.clone(), halt.clone());
    let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
        let mut buf = alloc::vec![0u8; 2048];
        let mut clients: Vec<SocketAddr> = Vec::new();
        let mut held: Vec<Vec<u8>> = Vec::new();
        let (t0, mut moved) = (plat::time_us(), 0);
        while !h2.load(SeqCst) && plat::time_us() - t0 < 60_000_000 {
            // (1 ms each: 0 would wait for ever)
            if let Ok((n, from)) = front.recv_from(&mut buf, 1) {
                if !clients.contains(&from) && clients.len() < 2 {
                    clients.push(from);
                    moved = plat::time_us();
                }
                if let Some(i) = clients.iter().position(|c| *c == from) {
                    if i == 0 && clients.len() == 2 {
                        s2.lock().push(n);
                    }
                    let _ = backs[i].send_to(&buf[..n], &server);
                }
            }
            if let (Ok((n, _)), Some(c)) = (backs[0].recv_from(&mut buf, 1), clients.first()) {
                let _ = front.send_to(&buf[..n], c);
            }
            if let Ok((n, _)) = backs[1].recv_from(&mut buf, 1) {
                held.push(buf[..n].to_vec());
            }
            if let Some(c) = clients.get(1).filter(|_| !s2.lock().is_empty() || plat::time_us() - moved > 700_000) {
                for d in held.drain(..) {
                    let _ = front.send_to(&d, c);
                }
            }
        }
    }));
    Some((at, seen, halt, th))
}

/// 80 KB by write_all (timeout_ms 1500, a send buffer of 4 KB) to a peer with a window of 8 KB that reads
/// 4 KB each 150 ms, or nothing -> its result and how long it took in ms
fn slow_reader(p: &crate::tlst::Pki, steady: bool) -> Option<(Result<(), netio::quic::QuicError>, u64)> {
    use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let mut so = netio::quic::Options::default();
    so.quic.stream_window = 8192;
    let (srv, _) = hq_server(0, p, so)?;
    let addr = srv.local_addr();
    let done = Arc::new(AtomicBool::new(false));
    let d2 = done.clone();
    let th = plat::thread_spawn(128 * 1024, alloc::boxed::Box::new(move || {
        let Some(c) = srv.accept(5000) else { return };
        let Ok(id) = c.accept_stream() else { return };
        let t0 = plat::time_us();
        let mut b = alloc::vec![0u8; 4096];
        while !d2.load(SeqCst) && plat::time_us() - t0 < 20_000_000 {
            plat::sleep_ms(150);
            if steady && !matches!(c.read(id, &mut b), Ok((_, false))) {
                break;
            }
        }
    }));
    let mut o = netio::quic::Options::default();
    o.timeout_ms = 1500;
    o.connect_ms = 5000;
    o.quic.send_buffer = 4096;
    let tls = netio::tls::ClientConfig { alpn: alloc::vec![String::from("hq-interop")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
    let r = netio::quic::Connection::connect(&addr, tls, o).ok().and_then(|c| {
        let id = c.open(true).ok()?;
        let t0 = plat::time_us();
        let r = c.write_all(id, &alloc::vec![7u8; 80_000]);
        let ms = (plat::time_us() - t0) / 1000;
        let _ = c.finish(id);
        Some((r, ms))
    });
    done.store(true, SeqCst);
    if let Some(th) = th {
        th.join();
    }
    r
}

/// a move begun after `before` (Connection::test_moves then) validated within `ms`: its
/// Migrated -- not its failure back to the old path (PathFailed), which leaves no challenge either
pub(crate) fn moved_within(c: &netio::quic::Connection, before: (u32, u32), ms: u64) -> bool {
    let t0 = plat::time_us();
    loop {
        let (moved, failed) = c.test_moves();
        if failed > before.1 {
            return false;
        }
        if moved > before.0 {
            return true;
        }
        if plat::time_us() - t0 > ms * 1000 {
            return false;
        }
        plat::sleep_ms(5);
    }
}

/// serves one connection's streams, each in a thread of its own: "GET /path\r\n", the body; `say`: a line
/// for each request that came in 0-RTT
fn hq_conn(c: Arc<netio::quic::Connection>, www: Option<String>, say: bool) {
    while let Ok(id) = c.accept_stream() {
        let c2 = c.clone();
        let www = www.clone();
        let _ = plat::thread_spawn(
            128 * 1024,
            alloc::boxed::Box::new(move || {
                // a request that does not come whole: both halves end, or the client would wait
                let Ok(req) = c2.read_to_end(id, 4096) else {
                    let _ = c2.reset(id, 0x10d);
                    let _ = c2.stop(id, 0x10d);
                    return;
                };
                let line = String::from_utf8_lossy(&req).into_owned();
                let path = line.strip_prefix("GET ").map(|p| p.trim().split(' ').next().unwrap_or("")).unwrap_or("");
                // (--quic-serve) a request whose bytes came in 0-RTT packets, for tools/quic_check.py
                if say && c2.stats().early_bytes >= req.len() as u64 {
                    plat::write_stdout(format!("early {path}\n").as_bytes());
                }
                match hq_body(path, www.as_deref()) {
                    Some(b) => {
                        // the end only after all of it: a part followed by a FIN would read as
                        // the whole answer
                        let _ = if c2.write_all(id, &b).is_ok() { c2.finish(id) } else { c2.reset(id, 0x10c) };
                    }
                    None => {
                        let _ = c2.reset(id, 0x10c);
                    }
                }
            }),
        );
    }
}

fn hq_server(port: u16, p: &crate::tlst::Pki, options: netio::quic::Options) -> Option<(netio::quic::Server, Arc<plat::sync::Mutex<bool>>)> {
    use plat::net::{IpAddr, SocketAddr};
    let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
    scfg.alpn = alloc::vec![String::from("hq-interop")];
    scfg.tickets = Some(Arc::new(netio::tls::Tickets::new()));
    scfg.early_data = 1;
    let srv = netio::quic::Server::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), scfg, options).ok()?;
    Some((srv, Arc::new(plat::sync::Mutex::new(false))))
}

fn hq_get(c: &netio::quic::Connection, path: &str) -> Result<Vec<u8>, netio::quic::QuicError> {
    let id = c.open(true)?;
    c.write_all(id, format!("GET {}\r\n", path).as_bytes())?;
    c.finish(id)?;
    c.read_to_end(id, 64 << 20)
}

fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

pub fn netio_part(t: &mut T) {
    use netio::quic::{Connection, Options};
    let p = crate::tlst::pki(95);
    let Some((srv, _)) = hq_server(0, &p, Options::default()) else {
        return t.check("quic netio: the server", false);
    };
    let srv = Arc::new(plat::sync::Mutex::new(srv));
    let addr = srv.lock().local_addr();
    let s2 = srv.clone();
    let done = Arc::new(core::sync::atomic::AtomicBool::new(false));
    let d2 = done.clone();
    let acceptor = plat::thread_spawn(
        128 * 1024,
        alloc::boxed::Box::new(move || {
            while !d2.load(core::sync::atomic::Ordering::SeqCst) {
                let c = s2.lock().accept(200);
                if let Some(c) = c {
                    let c = Arc::new(c);
                    let _ = plat::thread_spawn(128 * 1024, alloc::boxed::Box::new(move || hq_conn(c, None, false)));
                }
            }
        }),
    );
    // the acceptor stopped and joined however this part returns (its server and socket go)
    let _acceptor = StopJoin(done, acceptor);
    let sessions = Arc::new(netio::tls::Sessions::new(8));
    let tls = netio::tls::ClientConfig { alpn: alloc::vec![String::from("hq-interop")], sessions: Some(sessions.clone()), ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
    let c = match Connection::connect(&addr, tls.clone(), Options::default()) {
        Ok(c) => c,
        Err(e) => return t.check(&format!("quic netio: connect ({})", e), false),
    };
    t.eq("quic netio: connected with hq-interop", c.alpn(), Some(String::from("hq-interop")));
    let got = hq_get(&c, "/3000000");
    if let Err(e) = &got {
        plat::write_stdout(format!("DEBUG 3MB: {} stats {:?}\n{}\n", e, c.stats(), c.debug_state()).as_bytes());
    }
    t.check("quic netio: 3 MB over loopback", got.as_ref().is_ok_and(|b| *b == pattern(3_000_000)));
    // flush on a stream kept open: done once its bytes are acknowledged (no FIN needed)
    let t0 = plat::time_us();
    // (3000 bytes: under what the server reads of a request before it stops the stream)
    let flushed = c.open(true).and_then(|id| c.write_all(id, &[1u8; 3000]).and_then(|_| c.flush(id)));
    t.check("quic netio: flush on a stream kept open returns once its bytes are acknowledged", flushed.is_ok() && plat::time_us() - t0 < 5_000_000);
    // a stream reset before its bytes were acknowledged: flush says so, not success; one reset
    // after they were: Ok.  Through a relay that holds what the server sends (its ACKs) while
    // the first stream is written and reset; 100 bytes without the request's end (the server
    // neither stops nor answers it)
    if let Some((raddr, hold, halt, th)) = relay(addr) {
        let rc = Connection::connect(&raddr, netio::tls::ClientConfig { sessions: None, ..tls.clone() }, Options::default());
        if let Ok(rc) = rc {
            hold.store(true, core::sync::atomic::Ordering::SeqCst);
            let setup = rc.open(true).and_then(|id| rc.write_all(id, &[2u8; 100]).and_then(|_| rc.reset(id, 5)).map(|_| id));
            hold.store(false, core::sync::atomic::Ordering::SeqCst);
            let reset = setup.as_ref().ok().map(|id| rc.flush(*id));
            t.check(&format!("quic netio: flush of a stream reset before its bytes were acknowledged (the ACKs held) is an error (setup {:?}, flush {:?})", setup.as_ref().err(), reset), setup.is_ok() && matches!(reset, Some(Err(netio::quic::QuicError::Stream(StreamError::Reset(5))))));
            let after = rc.open(true).and_then(|id| rc.write_all(id, &[3u8; 100]).and_then(|_| rc.flush(id)).and_then(|_| rc.reset(id, 6)).and_then(|_| rc.flush(id)));
            t.check(&format!("quic netio: ... reset after its bytes were acknowledged: flush Ok ({after:?})"), after.is_ok());
        } else {
            t.check("quic netio: a connection through the relay", false);
        }
        halt.store(true, core::sync::atomic::Ordering::SeqCst);
        if let Some(th) = th {
            th.join();
        }
    } else {
        t.check("quic netio: the relay", false);
    }
    // a stream never opened: flush says so, no delivery claimed
    let never = c.flush(1 << 20);
    t.check(&format!("quic netio: flush of a stream never opened is an error ({never:?})"), matches!(never, Err(netio::quic::QuicError::Stream(StreamError::Unknown))));
    // aborts it no longer remembers (memory of 1): a stream the connection still has (the server
    // keeps its half open) says from its own state that it was reset, after its RESET_STREAM was
    // acknowledged too; a lower stream gone after a whole delivery is not taken for a forgotten
    // one
    // (through a relay that holds the server's ACKs while both streams are written and reset:
    // none of their bytes acknowledged before the reset, so the first one's abort is noted and
    // the second's pushes it out of the memory)
    if let Some((raddr, hold, halt, th)) = relay(addr) {
        match Connection::connect(&raddr, netio::tls::ClientConfig { sessions: None, ..tls.clone() }, Options::default()) {
            Ok(rc) => {
                rc.test_abort_memory(1);
                let whole = rc.open(true).and_then(|id| rc.write_all(id, b"GET /10\r\n").and_then(|_| rc.finish(id)).and_then(|_| rc.read_to_end(id, 100)).map(|b| (id, b)));
                hold.store(true, core::sync::atomic::Ordering::SeqCst);
                let aborted = rc.open(true).and_then(|id| rc.write_all(id, &[3u8; 100]).and_then(|_| rc.reset(id, 5)).map(|_| id));
                let other = rc.open(true).and_then(|id| rc.write_all(id, &[3u8; 100]).and_then(|_| rc.reset(id, 6)));
                hold.store(false, core::sync::atomic::Ordering::SeqCst);
                // the acknowledgements of the FIN and the resets come now (the whole stream goes)
                plat::sleep_ms(300);
                let fw = whole.as_ref().ok().map(|(id, b)| (rc.flush(*id), b.len()));
                let fa = aborted.as_ref().ok().map(|id| rc.flush(*id));
                t.check(&format!("quic netio: an abort forgotten by the memory: flush of the stream still there says Reset ({fa:?}), of a lower one delivered whole Ok ({fw:?})"), other.is_ok() && matches!(fa, Some(Err(netio::quic::QuicError::Stream(StreamError::Reset(5))))) && matches!(fw, Some((Ok(()), 10))));
            }
            Err(e) => t.check(&format!("quic netio: a connection through the relay for the abort memory ({e})"), false),
        }
        halt.store(true, core::sync::atomic::Ordering::SeqCst);
        if let Some(th) = th {
            th.join();
        }
    } else {
        t.check("quic netio: the relay for the abort memory", false);
    }
    // a server that stops: its accepted connections' wait_closed ends
    if let Some((mut s3, _)) = hq_server(0, &p, Options::default()) {
        let a3 = s3.local_addr();
        // without the session cache (its ticket is for the 0-RTT check further on)
        let cl = Connection::connect(&a3, netio::tls::ClientConfig { sessions: None, ..tls.clone() }, Options::default());
        let acc = s3.accept(3000).map(Arc::new);
        s3.stop();
        // wait_closed in a thread of its own, looked at for 2 s: a regression that never ends it
        // fails here instead of holding the run (that thread is left then, not joined)
        let t0 = plat::time_us();
        let done = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let waiter = acc.clone().and_then(|a| {
            let d = done.clone();
            plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
                a.wait_closed();
                d.store(true, core::sync::atomic::Ordering::SeqCst);
            }))
        });
        while !done.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 2_000_000 {
            plat::sleep_ms(5);
        }
        let ended = done.load(core::sync::atomic::Ordering::SeqCst);
        if let Some(w) = waiter.filter(|_| ended) {
            w.join();
        }
        t.check(&format!("quic netio: a stopped server: wait_closed of its connections ends ({} ms)", (plat::time_us() - t0) / 1000), cl.is_ok() && acc.is_some() && ended);
    } else {
        t.check("quic netio: the server to stop", false);
    }
    // 20 streams at once from 4 threads
    let c = Arc::new(c);
    let ok = Arc::new(plat::sync::Mutex::new(0usize));
    let mut threads = Vec::new();
    for k in 0..4 {
        let (c, ok) = (c.clone(), ok.clone());
        threads.push(plat::thread_spawn(
            256 * 1024,
            alloc::boxed::Box::new(move || {
                for i in 0..5 {
                    let n = 1000 * (k * 5 + i + 1);
                    if hq_get(&c, &format!("/{}", n)).is_ok_and(|b| b == pattern(n)) {
                        *ok.lock() += 1;
                    }
                }
            }),
        ));
    }
    for th in threads.into_iter().flatten() {
        th.join();
    }
    t.eq("quic netio: 20 requests from 4 threads on one connection", *ok.lock(), 20);
    c.key_update();
    t.check("quic netio: a key update, then 500 KB", hq_get(&c, "/500000").is_ok_and(|b| b.len() == 500_000) && c.stats().key_updates >= 1);
    // the move confirmed (the server answered the new path's PATH_CHALLENGE there) before the
    // transfer: not only begun, which a failed move would leave on the old port
    let before = c.test_moves();
    let moved = c.migrate();
    let confirmed = moved.is_ok() && moved_within(&c, before, 2000);
    t.check(&format!("quic netio: the client moves to a new port, confirmed ({confirmed}), then 200 KB"), confirmed && hq_get(&c, "/200000").is_ok_and(|b| b.len() == 200_000));
    // the server asks the port left too while the move is checked: the answer comes from that port,
    // not from the new one (RFC 9000 8.2.2), and the move goes on
    if let Some((raddr, seen, halt, th)) = two_ports(addr) {
        let r = Connection::connect(&raddr, netio::tls::ClientConfig { sessions: None, ..tls.clone() }, Options::default()).ok().map(|c| {
            let first = hq_get(&c, "/1000").is_ok_and(|b| b.len() == 1000);
            let before = c.test_moves();
            let moved = c.migrate().is_ok() && moved_within(&c, before, 3000);
            (first, moved, hq_get(&c, "/100000").is_ok_and(|b| b.len() == 100_000))
        });
        halt.store(true, core::sync::atomic::Ordering::SeqCst);
        if let Some(th) = th {
            th.join();
        }
        let from_old = seen.lock().clone();
        t.check(&format!("quic netio: a PATH_CHALLENGE on the port a client leaves is answered from it ({r:?}, datagrams from it after the move {from_old:?})"), r == Some((true, true, true)) && !from_old.is_empty() && from_old.iter().all(|n| *n >= 1200));
    } else {
        t.check("quic netio: the relay of two ports", false);
    }
    let tokens = c.tokens();
    t.check("quic netio: a NEW_TOKEN token came", !tokens.is_empty());
    c.close(0, "bye");
    // a wait past its deadline on a connection that ended by then gets that end, not TimedOut (a refused
    // certificate is no silence of the server's)
    let t0 = plat::time_us();
    while c.closed().is_none() && plat::time_us() - t0 < 3_000_000 {
        plat::sleep_ms(2);
    }
    let past = c.test_wait_by(plat::time_us());
    t.check(&format!("quic netio: a wait past its deadline on a connection that ended is that end ({past:?})"), c.closed().is_some() && past.as_ref().is_err_and(|e| *e != netio::quic::QuicError::TimedOut));
    drop(c);
    // resumption with 0-RTT
    let opts = { let mut o = Options::default(); o.early = true; o.quic.token = tokens.first().cloned().unwrap_or_default(); o };
    match Connection::connect(&addr, tls.clone(), opts) {
        Ok(c2) => {
            let early = c2.early();
            let got = hq_get(&c2, "/1000");
            t.check("quic netio: 0-RTT offered on the second connection", early == Early::Offered);
            t.check("quic netio: ... taken, the answer came", got.is_ok_and(|b| b.len() == 1000) && c2.early() == Early::Accepted && c2.resumed());
        }
        Err(e) => t.check(&format!("quic netio: the second connection ({})", e), false),
    }
    // connect_by passed: no connection, with 0-RTT to go neither (a session is there); in time 0-RTT is
    // a success at once
    let by = |us: i64| { let mut o = Options::default(); o.early = true; o.connect_by = Some(plat::time_us().saturating_add_signed(us)); Connection::connect(&addr, tls.clone(), o).map(|c| { let e = c.early(); c.close(0, ""); e }) };
    let (late, in_time) = (by(-1), by(5_000_000));
    // a certificate this side refused while its thread ran, found as connect_by passed: that refusal, not
    // TimedOut (h3_for would take that for a silent server and fall back to TCP)
    let refused = {
        let strict = netio::tls::ClientConfig { alpn: alloc::vec![String::from("hq-interop")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![crate::tlst::pki(99).ca]), "localhost") };
        let mut o = Options::default();
        o.connect_by = Some(plat::time_us() + 100_000);
        o.test_after_start_ms = 400;
        Connection::connect(&addr, strict, o).map(|_| ())
    };
    t.check(&format!("quic netio: a refused certificate found as connect_by passed is that refusal ({refused:?})"), matches!(&refused, Err(netio::quic::QuicError::Closed { by_peer: false, app: false, code, .. }) if (0x100..0x200).contains(code)));
    t.check(&format!("quic netio: connect_by holds with 0-RTT too ({:?} past it, {:?} before)", late.as_ref().map_err(|e| format!("{e}")), in_time.as_ref().map_err(|e| format!("{e}"))), late == Err(netio::quic::QuicError::TimedOut) && matches!(in_time, Ok(Early::Offered | Early::Accepted)));
    // one socket serves one address: a preferred one is refused, not offered to nobody's answer
    let opts = { let mut o = Options::default(); o.quic.preferred_address = Some((Some(([127, 0, 0, 1], 4434)), None)); o };
    t.check("quic netio: a server refuses a preferred address it would not serve", hq_server(0, &p, opts).is_none());
    // a body the peer takes slowly (4 KB each 150 ms, 80 KB in all, timeout_ms 1500: a system may end each of
    // those waits 100 ms late): each piece the stream takes gives write_all the whole time again; a peer that takes nothing ends it
    for steady in [true, false] {
        let r = slow_reader(&p, steady);
        if steady {
            t.check(&format!("quic netio: write_all goes on as long as the stream takes some ({r:?})"), matches!(r, Some((Ok(()), ms)) if ms > 1700));
        } else {
            t.check(&format!("quic netio: ... and ends timeout_ms after it took the last ({r:?})"), matches!(r, Some((Err(netio::quic::QuicError::TimedOut), ms)) if (1400..4500).contains(&ms)));
        }
    }
    // a server with Retry
    let opts = { let mut o = Options::default(); o.retry = true; o };
    if let Some((srv2, _)) = hq_server(0, &p, opts) {
        let addr2 = srv2.local_addr();
        let srv2 = Arc::new(plat::sync::Mutex::new(srv2));
        let s3 = srv2.clone();
        let _ = plat::thread_spawn(
            128 * 1024,
            alloc::boxed::Box::new(move || {
                if let Some(c) = s3.lock().accept(5000) {
                    hq_conn(Arc::new(c), None, false);
                }
            }),
        );
        let tls2 = netio::tls::ClientConfig { sessions: None, ..tls.clone() };
        let r = Connection::connect(&addr2, tls2, Options::default()).and_then(|c| hq_get(&c, "/5000"));
        t.check("quic netio: through a server's Retry", r.is_ok_and(|b| b.len() == 5000));
    } else {
        t.check("quic netio: the server with Retry", false);
    }
}

/// --quic-serve PORT [--tls DIR] [--retry] [--www DIR]: HTTP/0.9 over QUIC (hq-interop) for
/// aioquic and the interop runner; the CA to DIR/ca.pem (main.rs: not on Android)
#[cfg(not(target_os = "android"))]
pub fn serve(port: u16) -> i32 {
    let p = crate::tlst::pki(78);
    if let Some(dir) = plat::arg_value("--tls") {
        if !plat::write_file(&plat::fs::join(&dir, "ca.pem"), netio::pem::encode("CERTIFICATE", &p.ca.der).as_bytes()) {
            return 1;
        }
    }
    let mut options = netio::quic::Options::default();
    options.retry = plat::args().iter().any(|a| a == "--retry");
    let www = plat::arg_value("--www");
    let Some((srv, _)) = hq_server(port, &p, options) else { return 1 };
    plat::write_stdout(format!("ready {}\n", srv.local_addr().port).as_bytes());
    loop {
        if let Some(c) = srv.accept(0) {
            let c = Arc::new(c);
            let w = www.clone();
            let _ = plat::thread_spawn(256 * 1024, alloc::boxed::Box::new(move || hq_conn(c, w, true)));
        }
    }
}

/// --quic-client https://host:port/path [more paths] [--ca FILE] [--resume] [--early]
/// [--keyupdate] [--migrate]: hq-interop requests; prints "path len sha256" per answer, and with
/// --keyupdate "key_updates N" per connection (the key updates that went: the core only notes
/// one asked for until it may go)
pub fn client(url: &str) -> i32 {
    use netio::quic::{Connection, Options};
    let Some(u) = netio::Url::parse(url) else { return 2 };
    let args = plat::args();
    let mut paths: Vec<String> = alloc::vec![if u.path().is_empty() { String::from("/") } else { String::from(u.path()) }];
    paths.extend(args.iter().skip_while(|a| a.as_str() != url).skip(1).take_while(|a| a.starts_with('/')).cloned());
    // --ca FILE: its CA or nothing (a file that does not read or hold one is an error, never
    // Trust::Any); without --ca: Trust::Any
    let trust = match plat::arg_value("--ca") {
        Some(f) => match plat::read_file(&f).and_then(|b| netio::pem::decode_all(&String::from_utf8_lossy(&b), "CERTIFICATE").into_iter().next().and_then(|d| netio::x509::Cert::parse(&d))) {
            Some(ca) => netio::tls::Trust::Anchors(alloc::vec![ca]),
            None => {
                plat::write_stdout(format!("error --ca {}: no certificate read\n", f).as_bytes());
                return 2;
            }
        },
        None => netio::tls::Trust::Any,
    };
    // the crate's resolver (plat's alone knows only literals and loopback names on Linux); the
    // TLS settings keep the host name
    let Ok(addrs) = netio::dns::resolve(&u.host, u.port) else { return 3 };
    let Some(addr) = addrs.first().copied() else { return 3 };
    let sessions = Arc::new(netio::tls::Sessions::new(4));
    let tls = netio::tls::ClientConfig { alpn: alloc::vec![String::from("hq-interop")], sessions: Some(sessions.clone()), ..netio::tls::ClientConfig::new(trust, &u.host) };
    let has = |f: &str| args.iter().any(|a| a == f);
    let resume = has("--resume") || has("--early");
    // resumption and 0-RTT go on a second connection: they need a second path
    if resume && paths.len() < 2 {
        plat::write_stdout(b"error --resume / --early: a second path for the second connection\n");
        return 2;
    }
    let mut options = Options::default();
    let first_batch = if resume { 1 } else { paths.len() };
    let mut out = String::new();
    let fetch = |c: &Connection, list: &[String], out: &mut String| -> bool {
        for (i, p) in list.iter().enumerate() {
            if i == list.len() / 2 && has("--keyupdate") {
                c.key_update();
            }
            // the move begun and confirmed (its new path answered) before the next transfer
            if i == list.len() / 2 && has("--migrate") {
                // (the count before the move: one validated at once counts)
                let before = c.test_moves();
                if c.migrate().is_err() || !moved_within(c, before, 3000) {
                    out.push_str("migrate: not confirmed\n");
                    return false;
                }
            }
            match hq_get(c, p) {
                Ok(b) => out.push_str(&format!("{} {} {}\n", p, b.len(), crypto::hex(&crypto::sha256(&b)))),
                Err(e) => {
                    out.push_str(&format!("{} error {}\n", p, e));
                    return false;
                }
            }
        }
        true
    };
    let c = match Connection::connect(&addr, tls.clone(), options.clone()) {
        Ok(c) => c,
        Err(e) => {
            plat::write_stdout(format!("connect: {}\n", e).as_bytes());
            return 1;
        }
    };
    let mut ok = fetch(&c, &paths[..first_batch], &mut out);
    if has("--keyupdate") {
        out.push_str(&format!("key_updates {}\n", c.stats().key_updates));
    }
    let tokens = c.tokens();
    if resume {
        // a ticket may come after the answer: a moment for it
        for _ in 0..20 {
            if sessions.len() > 0 {
                break;
            }
            plat::sleep_ms(10);
        }
        out.push_str(&format!("tickets {}\n", sessions.len()));
    }
    c.close(0, "");
    drop(c);
    if ok && resume && paths.len() > 1 {
        options.early = has("--early");
        options.quic.token = tokens.first().cloned().unwrap_or_default();
        match Connection::connect(&addr, tls, options) {
            Ok(c) => {
                ok = fetch(&c, &paths[1..], &mut out);
                if has("--keyupdate") {
                    out.push_str(&format!("key_updates {}\n", c.stats().key_updates));
                }
                out.push_str(&format!("resumed {} early {:?}\n", c.resumed(), c.early()));
            }
            Err(e) => {
                out.push_str(&format!("connect again: {}\n", e));
                ok = false;
            }
        }
    }
    plat::write_stdout(out.as_bytes());
    if ok { 0 } else { 1 }
}
