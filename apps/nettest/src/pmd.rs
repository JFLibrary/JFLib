// pmd -- permessage-deflate (RFC 7692) in netio's WebSocket: the negotiation strings both ways
// (offers, answers, malformed and repeated parameters, every pair of settings agreeing), the
// frame codec with RFC 7692's examples, round trips with and without context takeover in every
// window, the limits on inflated bytes, RSV1 where it is a protocol error; then on loopback:
// netio against itself with several settings, a client by hand against the server (bombs,
// rates, broken frames) and a server by hand against the client (answers it must refuse)

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use compress::deflate;
use compress::stream::{Encode, Flush, Status};
use netio::ws::{self, ClientConfig, Decoder, Deflate, DeflateParams, Frame, Limits, Message, Role, WsError};
use plat::net::{IpAddr, SocketAddr, TcpListener};

use crate::raw;
use crate::wstest::{echo_server, Log};
use crate::{pattern, Ctx, Rng};

const TAIL: [u8; 4] = [0, 0, 0xff, 0xff];

pub fn params(window_bits: u8, no_context_takeover: bool, peer_window_bits: u8, peer_no_context_takeover: bool) -> DeflateParams {
    DeflateParams { window_bits, no_context_takeover, peer_window_bits, peer_no_context_takeover }
}

/// a sender's compressor as RFC 7692 7.2.1 has it: DEFLATE up to a sync flush, the 00 00 ff ff
/// taken off; the window emptied after each message when `reset`
pub struct Pmc {
    enc: deflate::Encoder,
    reset: bool,
}

impl Pmc {
    pub fn new(level: i32, bits: u8, reset: bool) -> Pmc {
        Pmc { enc: deflate::Encoder::with_window(level, bits), reset }
    }

    pub fn msg(&mut self, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut buf = alloc::vec![0u8; 4096];
        let mut read = 0;
        loop {
            let s = self.enc.encode(&data[read..], &mut buf, Flush::Sync).expect("encode");
            out.extend_from_slice(&buf[..s.written]);
            read += s.read;
            if s.status == Status::Input && read == data.len() {
                break;
            }
        }
        if out.ends_with(&TAIL) {
            out.truncate(out.len() - 4);
        }
        if out.is_empty() {
            out.push(0);
        }
        if self.reset {
            self.enc.reset();
        }
        out
    }
}

/// a compressed message as frames: cut at `cuts` (offsets into the compressed bytes), RSV1 on
/// the first, masked for a server
pub fn frames(out: &mut Vec<u8>, op: u8, comp: &[u8], cuts: &[usize], mask: bool) {
    let mut at = 0;
    let mut first = true;
    let mut ends: Vec<usize> = cuts.iter().copied().filter(|&c| c > 0 && c < comp.len()).collect();
    ends.sort_unstable();
    ends.dedup();
    ends.push(comp.len());
    for e in ends {
        let start = out.len();
        ws::encode_frame(out, if first { op } else { ws::OP_CONT }, e == comp.len(), &comp[at..e], if mask { Some([0x11, 0x22, 0x33, 0x44]) } else { None });
        if first {
            out[start] |= 0x40;
        }
        first = false;
        at = e;
    }
}

/// every frame of `data` (pieces of `step` bytes) through a decoder -> the events or the close
/// code
fn decode(dec: &mut Decoder, data: &[u8], step: usize) -> Result<Vec<Frame>, u16> {
    let mut out = Vec::new();
    for piece in data.chunks(step.max(1)) {
        dec.feed(piece)?;
        while let Some(f) = dec.next()? {
            out.push(f);
        }
    }
    Ok(out)
}

fn client_dec(lim: Limits, peer_reset: bool) -> Decoder {
    Decoder::with_deflate(Role::Client, lim, params(15, false, 15, peer_reset))
}

fn text(s: &str) -> Frame {
    Frame::Message(Message::Text(String::from(s)))
}

fn negotiation(c: &mut Ctx) {
    let on = Deflate::on();
    c.check(on.offer() == "permessage-deflate; client_max_window_bits", || format!("default offer: {}", on.offer()));
    let all = Deflate { window_bits: 10, peer_window_bits: 12, no_context_takeover: true, peer_no_context_takeover: true, ..Deflate::on() };
    let want = "permessage-deflate; client_max_window_bits=10; server_max_window_bits=12; client_no_context_takeover; server_no_context_takeover";
    c.check(all.offer() == want, || format!("offer with every parameter: {}", all.offer()));

    // the server: what it agrees to and answers
    c.check(Deflate::default().accept(&["permessage-deflate"]) == Ok(None), || String::from("an Acceptor without deflate takes no offer"));
    c.check(Deflate::default().accept(&["permessage-deflate;;"]).is_err(), || String::from("a malformed header fails the handshake also without deflate"));
    let srv = Deflate { window_bits: 12, peer_window_bits: 11, no_context_takeover: true, peer_no_context_takeover: true, ..Deflate::on() };
    let ok: &[(&str, Deflate, &[&str], DeflateParams, &str)] = &[
        ("plain", on, &["permessage-deflate"], params(15, false, 15, false), "permessage-deflate"),
        ("client_max_window_bits bare", on, &["permessage-deflate; client_max_window_bits"], params(15, false, 15, false), "permessage-deflate"),
        ("server_max_window_bits=10", on, &["permessage-deflate; server_max_window_bits=10"], params(10, false, 15, false), "permessage-deflate; server_max_window_bits=10"),
        ("client_max_window_bits=9", on, &["permessage-deflate; client_max_window_bits=9"], params(15, false, 9, false), "permessage-deflate; client_max_window_bits=9"),
        ("both no_context_takeover", on, &["permessage-deflate; server_no_context_takeover; client_no_context_takeover"], params(15, true, 15, true), "permessage-deflate; server_no_context_takeover; client_no_context_takeover"),
        ("the server's own settings", srv, &["permessage-deflate; client_max_window_bits"], params(12, true, 11, true), "permessage-deflate; server_no_context_takeover; client_no_context_takeover; server_max_window_bits=12; client_max_window_bits=11"),
        ("the server's own, no client_max_window_bits offered", srv, &["permessage-deflate"], params(12, true, 15, true), "permessage-deflate; server_no_context_takeover; client_no_context_takeover; server_max_window_bits=12"),
        ("the smaller of both", srv, &["permessage-deflate; server_max_window_bits=9; client_max_window_bits=13"], params(9, true, 11, true), "permessage-deflate; server_no_context_takeover; client_no_context_takeover; server_max_window_bits=9; client_max_window_bits=11"),
        ("the second offer when the first is unknown", on, &["permessage-deflate; foo, permessage-deflate; server_max_window_bits=9"], params(9, false, 15, false), "permessage-deflate; server_max_window_bits=9"),
        ("the first of two valid offers", on, &["permessage-deflate; server_max_window_bits=10, permessage-deflate"], params(10, false, 15, false), "permessage-deflate; server_max_window_bits=10"),
        ("after another extension", on, &["x-webkit-deflate-frame; no_context_takeover, permessage-deflate"], params(15, false, 15, false), "permessage-deflate"),
        ("a quoted value on a second header line", on, &["permessage-deflate; foo", "permessage-deflate; client_max_window_bits=\"10\""], params(15, false, 10, false), "permessage-deflate; client_max_window_bits=10"),
        ("names in any case", on, &["PerMessage-Deflate; Server_Max_Window_Bits=10"], params(10, false, 15, false), "permessage-deflate; server_max_window_bits=10"),
        ("white space around the parts", on, &["  permessage-deflate ;\tclient_max_window_bits = 10 "], params(15, false, 10, false), "permessage-deflate; client_max_window_bits=10"),
        ("empty list elements", on, &[" , permessage-deflate ,, "], params(15, false, 15, false), "permessage-deflate"),
    ];
    for (name, cfg, offer, p, answer) in ok {
        let got = cfg.accept(offer);
        c.check(got == Ok(Some((*p, String::from(*answer)))), || format!("accept {}: {:?}", name, got));
    }
    let declined: &[&str] = &[
        "permessage-deflate; foo",
        "permessage-deflate; server_max_window_bits=10; server_max_window_bits=10",
        "permessage-deflate; client_no_context_takeover; client_no_context_takeover",
        "permessage-deflate; client_max_window_bits; client_max_window_bits=10",
        "permessage-deflate; server_max_window_bits=7",
        "permessage-deflate; server_max_window_bits=16",
        "permessage-deflate; server_max_window_bits=08",
        "permessage-deflate; server_max_window_bits=1a",
        "permessage-deflate; server_max_window_bits",
        "permessage-deflate; server_no_context_takeover=1",
        "permessage-deflate; client_no_context_takeover=\"x\"",
        "x-other",
        "",
    ];
    for offer in declined {
        let got = on.accept(&[offer]);
        c.check(got == Ok(None), || format!("declined {:?}: {:?}", offer, got));
    }
    // not an extension list at all (RFC 6455 9.1): the handshake fails, whatever else came
    let malformed: &[&str] = &[
        "permessage-deflate; server_max_window_bits=",
        "permessage-deflate; client_max_window_bits=\"10",
        "permessage-deflate x",
        "permessage-deflate;",
        "permessage-deflate;;",
        "permessage-deflate; =9",
        "permessage-deflate; client_max_window_bits=1\u{1}",
        "permessage-deflate; client_max_window_bits=\"\"",
        "permessage-deflate; client_no_context_takeover=\"\"",
        "x-other; p=\"a b\"",
        "x-other; p=\"a,b\"",
    ];
    for offer in malformed {
        let got = on.accept(&["permessage-deflate", offer]);
        c.check(got.is_err(), || format!("malformed {:?}: {:?}", offer, got));
    }

    // the client: what the server's answer gives, and the answers that fail the connection
    let ans: &[(&str, Deflate, &str, DeflateParams)] = &[
        ("plain", on, "permessage-deflate", params(15, false, 15, false)),
        ("empty elements beside it", on, " , permessage-deflate ,", params(15, false, 15, false)),
        ("the server resets, the client's window 10", on, "permessage-deflate; server_no_context_takeover; client_max_window_bits=10", params(10, false, 15, true)),
        ("the client must reset, the server's window 9", on, "permessage-deflate; client_no_context_takeover; server_max_window_bits=9", params(15, true, 9, false)),
        ("offered window 10, answer 9", Deflate { window_bits: 10, ..on }, "permessage-deflate; client_max_window_bits=9", params(9, false, 15, false)),
        ("offered window 10, no answer", Deflate { window_bits: 10, ..on }, "permessage-deflate", params(10, false, 15, false)),
        ("asked the server for 10, it gives 8", Deflate { peer_window_bits: 10, ..on }, "permessage-deflate; server_max_window_bits=8", params(15, false, 8, false)),
        ("asked the server to reset", Deflate { peer_no_context_takeover: true, ..on }, "permessage-deflate; server_no_context_takeover", params(15, false, 15, true)),
        ("resets by itself", Deflate { no_context_takeover: true, ..on }, "permessage-deflate", params(15, true, 15, false)),
    ];
    for (name, cfg, answer, want) in ans {
        let got = cfg.agreed(answer);
        c.check(got == Ok(*want), || format!("answer {}: {:?}", name, got));
    }
    let refused: &[(&str, Deflate, &str)] = &[
        ("an empty field", on, ""),
        ("empty elements only", on, " , "),
        ("an empty field while off", Deflate::default(), ""),
        ("two extensions", on, "permessage-deflate, permessage-deflate"),
        ("one not offered", on, "x-foo"),
        ("an unknown parameter", on, "permessage-deflate; foo"),
        ("client_max_window_bits without a value", on, "permessage-deflate; client_max_window_bits"),
        ("a window of 16", on, "permessage-deflate; server_max_window_bits=16"),
        ("a repeated parameter", on, "permessage-deflate; server_no_context_takeover; server_no_context_takeover"),
        ("malformed", on, "permessage-deflate;"),
        ("a larger client window than offered", Deflate { window_bits: 10, ..on }, "permessage-deflate; client_max_window_bits=12"),
        ("no server window although asked", Deflate { peer_window_bits: 10, ..on }, "permessage-deflate"),
        ("a larger server window than asked", Deflate { peer_window_bits: 10, ..on }, "permessage-deflate; server_max_window_bits=11"),
        ("no server_no_context_takeover although asked", Deflate { peer_no_context_takeover: true, ..on }, "permessage-deflate"),
        ("deflate while off", Deflate::default(), "permessage-deflate"),
    ];
    for (name, cfg, answer) in refused {
        let got = cfg.agreed(answer);
        c.check(got.is_err(), || format!("refused {}: {:?}", name, got));
    }

    // every pair of settings: the server takes the client's offer, the client its answer, and
    // both sides see the same agreement from their ends
    let mut pairs = 0;
    let mut bad = 0;
    for cw in [8u8, 9, 12, 15] {
        for cp in [8u8, 11, 15] {
            for sw in [8u8, 10, 15] {
                for sp in [9u8, 15] {
                    for flags in 0..16u8 {
                        let cl = Deflate { window_bits: cw, peer_window_bits: cp, no_context_takeover: flags & 1 != 0, peer_no_context_takeover: flags & 2 != 0, ..on };
                        let sv = Deflate { window_bits: sw, peer_window_bits: sp, no_context_takeover: flags & 4 != 0, peer_no_context_takeover: flags & 8 != 0, ..on };
                        pairs += 1;
                        let Ok(Some((s, answer))) = sv.accept(&[&cl.offer()]) else {
                            bad += 1;
                            continue;
                        };
                        let Ok(k) = cl.agreed(&answer) else {
                            bad += 1;
                            continue;
                        };
                        let same = k.window_bits == s.peer_window_bits && k.peer_window_bits == s.window_bits && k.no_context_takeover == s.peer_no_context_takeover && k.peer_no_context_takeover == s.no_context_takeover;
                        let within = k.window_bits <= cw && k.window_bits <= sp && s.window_bits <= sw && s.window_bits <= cp;
                        let resets = k.no_context_takeover == (cl.no_context_takeover || sv.peer_no_context_takeover) && s.no_context_takeover == (sv.no_context_takeover || cl.peer_no_context_takeover);
                        if !(same && within && resets) {
                            bad += 1;
                        }
                    }
                }
            }
        }
    }
    c.check(bad == 0, || format!("{} pairs of settings: {} do not agree", pairs, bad));
}

fn codec(c: &mut Ctx, rng: &mut Rng) {
    let lim = Limits { max_frame: 1 << 20, max_message: 1 << 20, ..Limits::default() };
    // RFC 7692 7.2.3's examples (a server's frames, unmasked)
    let hello = [0xc1, 0x07, 0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00];
    let again = [0xc1, 0x05, 0xf2, 0x00, 0x11, 0x00, 0x00];
    let examples: &[(&str, Vec<u8>, Vec<Frame>)] = &[
        ("7.2.3.1 Hello", hello.to_vec(), alloc::vec![text("Hello")]),
        ("7.2.3.2 the window shared", [&hello[..], &again[..]].concat(), alloc::vec![text("Hello"), text("Hello")]),
        ("7.2.3.3 a stored block", alloc::vec![0xc1, 0x0b, 0x00, 0x05, 0x00, 0xfa, 0xff, 0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x00], alloc::vec![text("Hello")]),
        ("7.2.3.4 BFINAL set", alloc::vec![0xc1, 0x08, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0x00], alloc::vec![text("Hello")]),
        ("7.2.3.4 BFINAL, then a message that reaches back", [&[0xc1, 0x08, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0x00][..], &again[..]].concat(), alloc::vec![text("Hello"), text("Hello")]),
        ("BFINAL right at the end, no empty block after it", alloc::vec![0xc1, 0x07, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00], alloc::vec![text("Hello")]),
        ("BFINAL, then a block with data in the same frame", [&[0xc1, 0x0e, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00][..], &hello[2..]].concat(), alloc::vec![text("HelloHello")]),
        ("BFINAL, then a block with data in the next frame", [&[0x41, 0x07, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0x80, 0x07][..], &hello[2..]].concat(), alloc::vec![text("HelloHello")]),
        ("BFINAL, then a block that reaches back into the first stream", [&[0xc1, 0x0c, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00][..], &again[2..]].concat(), alloc::vec![text("HelloHello")]),
        ("7.2.3.5 two blocks", alloc::vec![0xc1, 0x0d, 0xf2, 0x48, 0x05, 0x00, 0x00, 0x00, 0xff, 0xff, 0xca, 0xc9, 0xc9, 0x07, 0x00], alloc::vec![text("Hello")]),
        ("7.2.3.6 an empty message", alloc::vec![0xc1, 0x01, 0x00], alloc::vec![text("")]),
        ("7.2.2 in two frames", alloc::vec![0x41, 0x03, 0xf2, 0x48, 0xcd, 0x80, 0x04, 0xc9, 0xc9, 0x07, 0x00], alloc::vec![text("Hello")]),
        ("an uncompressed message beside them", [&hello[..], &[0x81, 0x02, b'h', b'i'][..], &again[..]].concat(), alloc::vec![text("Hello"), text("hi"), text("Hello")]),
        ("a ping inside a compressed message", alloc::vec![0x41, 0x03, 0xf2, 0x48, 0xcd, 0x89, 0x01, b'p', 0x80, 0x04, 0xc9, 0xc9, 0x07, 0x00], alloc::vec![Frame::Ping(alloc::vec![b'p']), text("Hello")]),
    ];
    for (name, bytes, want) in examples {
        for step in [1usize, 3, 1000] {
            let got = decode(&mut client_dec(lim, false), bytes, step);
            c.check(got.as_ref() == Ok(want), || format!("{}, step {}: {:?}", name, step, got));
        }
    }
    // the peer resets its window: the second Hello of 7.2.3.2 reaches before the start
    let got = decode(&mut client_dec(lim, true), &[&hello[..], &again[..]].concat(), 1000);
    c.check(got == Err(ws::CLOSE_BAD_DATA), || format!("no context takeover: the window is emptied after a message ({:?})", got));

    // RSV bits where they are a protocol error
    let errors: &[(&str, bool, Vec<u8>, u16)] = &[
        ("RSV1 without the extension", false, hello.to_vec(), ws::CLOSE_PROTOCOL),
        ("RSV1 on a continuation", true, alloc::vec![0x41, 0x03, 0xf2, 0x48, 0xcd, 0xc0, 0x04, 0xc9, 0xc9, 0x07, 0x00], ws::CLOSE_PROTOCOL),
        ("RSV1 on the continuation of an uncompressed message", true, alloc::vec![0x01, 0x01, b'h', 0xc0, 0x01, 0x00], ws::CLOSE_PROTOCOL),
        ("RSV1 on a ping", true, alloc::vec![0xc9, 0x00], ws::CLOSE_PROTOCOL),
        ("RSV1 on a close", true, alloc::vec![0xc8, 0x00], ws::CLOSE_PROTOCOL),
        ("RSV2", true, alloc::vec![0xa1, 0x01, 0x00], ws::CLOSE_PROTOCOL),
        ("RSV3", true, alloc::vec![0x91, 0x01, 0x00], ws::CLOSE_PROTOCOL),
        ("a block of type 3", true, alloc::vec![0xc1, 0x02, 0xff, 0xff], ws::CLOSE_BAD_DATA),
        ("a message that ends inside a block", true, alloc::vec![0xc1, 0x03, 0xf2, 0x48, 0xcd], ws::CLOSE_BAD_DATA),
        ("the 00 00 ff ff left on", true, alloc::vec![0xc1, 0x0b, 0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0x00, 0x00, 0xff, 0xff], ws::CLOSE_BAD_DATA),
        ("an empty payload", true, alloc::vec![0xc1, 0x00], ws::CLOSE_BAD_DATA),
    ];
    for (name, on, bytes, code) in errors {
        let mut d = if *on { client_dec(lim, false) } else { Decoder::new(Role::Client, lim) };
        let got = decode(&mut d, bytes, 1000);
        c.check(got == Err(*code), || format!("{}: {:?}, want {}", name, got, code));
    }
    let mut p = Pmc::new(6, 15, false);
    let mut b = Vec::new();
    frames(&mut b, ws::OP_TEXT, &p.msg(&[b'a', 0xff, 0xfe]), &[], false);
    let got = decode(&mut client_dec(lim, false), &b, 1000);
    c.check(got == Err(ws::CLOSE_BAD_DATA), || format!("inflated text that is not UTF-8: {:?}", got));

    // round trips: every window, context kept or not, the levels, frames cut anywhere, fed in
    // random pieces (a server reads masked frames)
    let mut shapes: Vec<Vec<u8>> = alloc::vec![Vec::new(), alloc::vec![7], b"Hello".to_vec(), pattern(3000), alloc::vec![0u8; 100_000], rng.bytes(5000)];
    shapes.push("Würfel ✓ ".repeat(500).into_bytes());
    shapes.push([&pattern(2000)[..], &rng.bytes(300)[..], &pattern(2000)[..]].concat());
    let mut bad = 0;
    let mut runs = 0;
    for bits in 8u8..=15 {
        for reset in [false, true] {
            for level in [0, 1, 6, 9] {
                let mut p = Pmc::new(level, bits, reset);
                let mut wire = Vec::new();
                let mut want = Vec::new();
                for k in 0..c.n(40).max(12) {
                    let m = shapes[(k * 7 + bits as usize) % shapes.len()].clone();
                    let comp = p.msg(&m);
                    let cuts: Vec<usize> = (0..rng.below(4)).map(|_| rng.below(comp.len() + 1)).collect();
                    frames(&mut wire, ws::OP_BINARY, &comp, &cuts, true);
                    want.push(Frame::Message(Message::Binary(m)));
                }
                let mut d = Decoder::with_deflate(Role::Server, lim, params(15, false, bits, reset));
                let got = decode(&mut d, &wire, 1 + rng.below(3000));
                runs += 1;
                if got.as_ref() != Ok(&want) {
                    bad += 1;
                    c.check(false, || format!("round trip window {} reset {} level {}: {:?}", bits, reset, level, got.as_ref().map(|v| v.len())));
                }
            }
        }
    }
    c.check(bad == 0, || format!("{} round trips, {} failed", runs, bad));
    // no context takeover after every short message: past 32 766 resets the encoder's positions
    // are rebased (a match before its input panicked there); every message still reads back
    let mut p = Pmc::new(6, 15, true);
    let mut d = client_dec(lim, true);
    let mut ok = true;
    for i in 0..33_500u32 {
        let comp = p.msg(b"Hello");
        if i > 32_700 && i < 32_900 {
            let mut b = Vec::new();
            frames(&mut b, ws::OP_TEXT, &comp, &[], false);
            ok &= decode(&mut d, &b, usize::MAX) == Ok(alloc::vec![text("Hello")]);
        }
    }
    c.check(ok, || String::from("33 500 messages without context takeover: the encoder's rebase"));
    // context takeover shares the window, without it every message is alone
    let m = rng.bytes(2000);
    let mut keep = Pmc::new(6, 15, false);
    let (k1, k2) = (keep.msg(&m), keep.msg(&m));
    let mut fresh = Pmc::new(6, 15, true);
    let (f1, f2) = (fresh.msg(&m), fresh.msg(&m));
    c.check(k2.len() * 20 < k1.len() && f1 == f2 && k1 == f1, || format!("context takeover: {} then {} bytes; without: {} and {}", k1.len(), k2.len(), f1.len(), f2.len()));

    // the limits: max_message counts inflated bytes, max_frame and max_fragments the frames
    let small = Limits { max_frame: 2048, max_message: 4096, max_fragments: 4, ..Limits::default() };
    let one = |data: &[u8], cuts: &[usize]| {
        let mut b = Vec::new();
        frames(&mut b, ws::OP_BINARY, &Pmc::new(6, 15, false).msg(data), cuts, false);
        decode(&mut client_dec(small, false), &b, 700)
    };
    c.check(one(&[1u8; 4096], &[]) == Ok(alloc::vec![Frame::Message(Message::Binary(alloc::vec![1u8; 4096]))]), || String::from("exactly max_message inflated"));
    c.check(one(&[1u8; 4097], &[]) == Err(ws::CLOSE_TOO_BIG), || String::from("one byte over max_message inflated: 1009"));
    c.check(one(&alloc::vec![0u8; 1 << 20], &[]) == Err(ws::CLOSE_TOO_BIG), || String::from("a megabyte of zeros in a kilobyte: 1009"));
    c.check(one(&alloc::vec![0u8; 1 << 20], &[100, 300, 600]) == Err(ws::CLOSE_TOO_BIG), || String::from("the same in four frames: 1009"));
    let noise = rng.bytes(3000);
    c.check(one(&noise, &[]) == Err(ws::CLOSE_TOO_BIG), || String::from("a compressed frame over max_frame: 1009"));
    c.check(one(&noise[..2000], &[1, 2, 3, 4, 5]) == Err(ws::CLOSE_POLICY), || String::from("compressed frames over max_fragments: 1008"));
    let mut b = Vec::new();
    let z = Pmc::new(6, 15, false).msg(&alloc::vec![0u8; 100_000]);
    frames(&mut b, ws::OP_BINARY, &z, &[], false);
    let mut d = client_dec(lim, false);
    let ok = decode(&mut d, &b, 1000).is_ok_and(|f| f.len() == 1);
    let grown = d.take_inflated();
    c.check(ok && grown == (100_000 - z.len()) as u64 && d.take_inflated() == 0, || format!("take_inflated: {} for 100000 bytes in {}", grown, z.len()));
    // each frame on its own: 100 bytes of empty stored blocks (no output) give the next frame
    // no credit
    let empty: Vec<u8> = (0..20).flat_map(|_| [0u8, 0, 0, 0xff, 0xff]).collect();
    let z = Pmc::new(6, 15, false).msg(&alloc::vec![0u8; 10_000]);
    let mut b = Vec::new();
    ws::encode_frame(&mut b, ws::OP_BINARY, false, &empty, None);
    b[0] |= 0x40;
    ws::encode_frame(&mut b, ws::OP_CONT, true, &z, None);
    let mut d = client_dec(lim, false);
    let ok = decode(&mut d, &b, usize::MAX).is_ok_and(|f| f == alloc::vec![Frame::Message(Message::Binary(alloc::vec![0u8; 10_000]))]);
    let grown = d.take_inflated();
    c.check(ok && grown == (10_000 - z.len()) as u64, || format!("take_inflated per frame, no credit from a frame that shrank: {} (want {})", grown, 10_000 - z.len()));
    // next_charged: the check after each frame, also when both came in one feed; false is 1008
    let parts = alloc::vec![alloc::vec![1u8; 5000], alloc::vec![2u8; 7000]];
    let comp = sync_pieces(&parts);
    let mut b = Vec::new();
    ws::encode_frame(&mut b, ws::OP_BINARY, false, &comp[0], None);
    b[0] |= 0x40;
    ws::encode_frame(&mut b, ws::OP_CONT, true, &comp[1], None);
    let want = [(5000 - comp[0].len()) as u64, (7000 - comp[1].len()) as u64];
    let mut seen = Vec::new();
    let mut d = client_dec(lim, false);
    let fed = d.feed(&b).is_ok();
    let r = d.next_charged(&mut |g| {
        seen.push(g);
        true
    });
    c.check(fed && r.as_ref().is_ok_and(|f| f.is_some()) && seen == want, || format!("next_charged: one check per frame {:?}, want {:?} ({:?})", seen, want, r.map(|f| f.is_some())));
    let mut calls = 0;
    let mut d = client_dec(lim, false);
    let _ = d.feed(&b);
    let r = d.next_charged(&mut |_| {
        calls += 1;
        calls < 2
    });
    c.check(r == Err(ws::CLOSE_POLICY) && calls == 2, || format!("next_charged: a check that says no on the second frame: {:?} after {} calls", r, calls));
    // the frame that goes past max_message counts too
    let z = Pmc::new(6, 15, false).msg(&alloc::vec![3u8; 5000]);
    let mut b = Vec::new();
    frames(&mut b, ws::OP_BINARY, &z, &[], false);
    let mut d = client_dec(small, false);
    let r = decode(&mut d, &b, usize::MAX);
    let grown = d.take_inflated();
    c.check(r == Err(ws::CLOSE_TOO_BIG) && grown == (4097 - z.len()) as u64, || format!("the growth of the frame past max_message: {} (want {}, {:?})", grown, 4097 - z.len(), r));
}

/// a server by hand: answers the upgrade with `ext` as Sec-WebSocket-Extensions (None: none),
/// then sends `then`
fn fake_server(answers: Vec<(Option<&'static str>, Vec<u8>)>) -> (SocketAddr, Option<plat::Thread>) {
    let l = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).expect("listener");
    let la = l.local_addr().expect("addr");
    let t = plat::thread_spawn(64 * 1024, Box::new(move || {
        for (ext, then) in answers {
            let Ok(Some((s, _))) = l.accept_timeout(3000) else { return };
            let mut req = Vec::new();
            let mut b = [0u8; 2048];
            while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                match s.read(&mut b) {
                    Ok(n) if n > 0 => req.extend_from_slice(&b[..n]),
                    _ => break,
                }
            }
            let req = String::from_utf8_lossy(&req).into_owned();
            let key = req.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).unwrap_or("").trim();
            let mut head = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n", ws::accept_key(key));
            if let Some(e) = ext {
                head.push_str(&format!("Sec-WebSocket-Extensions: {}\r\n", e));
            }
            head.push_str("\r\n");
            let _ = s.write_all(head.as_bytes());
            let _ = s.write_all(&then);
            plat::sleep_ms(300);
        }
    }));
    (la, t)
}

/// an upgraded connection by hand with `extra` header lines; a failed upgrade is a failed check
fn upgraded(c: &mut Ctx, addr: &SocketAddr, extra: &str, what: &str) -> Option<raw::Raw> {
    match raw::open(addr, &raw::request("/echo", extra)) {
        Some((101, _, r)) => Some(r),
        other => {
            c.check(false, || format!("{}: no upgrade ({:?})", what, other.map(|x| x.0)));
            None
        }
    }
}

/// one message compressed in pieces, a sync point after each: the payloads of its frames
fn sync_pieces(parts: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut enc = deflate::Encoder::new(6);
    let mut buf = alloc::vec![0u8; 4096];
    let mut out = Vec::new();
    for part in parts {
        let mut f = Vec::new();
        let mut read = 0;
        loop {
            let s = enc.encode(&part[read..], &mut buf, Flush::Sync).expect("encode");
            f.extend_from_slice(&buf[..s.written]);
            read += s.read;
            if s.status == Status::Input && read == part.len() {
                break;
            }
        }
        out.push(f);
    }
    if let Some(last) = out.last_mut() {
        if last.ends_with(&TAIL) {
            last.truncate(last.len() - 4);
        }
    }
    out
}

fn sockets(c: &mut Ctx, quick: bool) {
    let log: Log = alloc::sync::Arc::new(plat::sync::Mutex::new(Vec::new()));
    let url = |a: &SocketAddr| format!("ws://{}/echo", a);
    let on = Deflate::on();
    let with = |d: Deflate| ClientConfig { deflate: d, ..ClientConfig::default() };

    // netio against itself
    let (server, _, addr) = echo_server(Limits::default(), |a| a.deflate(on), log.clone());
    match ws::connect(&url(&addr), &with(on)) {
        Ok(w) => {
            let mut rng = Rng::new(17);
            c.check(w.deflate() == Some(params(15, false, 15, false)), || format!("agreed: {:?}", w.deflate()));
            let bin = rng.bytes(1000);
            let noise = rng.bytes(1 << 20);
            let txt = "Grüße aus dem Würfelspiel – ✓✓✓ ".repeat(20_000);
            let txt = txt.as_str();
            c.check(w.send_text("hallo Würfel ✓").is_ok() && w.recv() == Ok(Message::Text(String::from("hallo Würfel ✓"))), || String::from("compressed text echo"));
            c.check(w.send_binary(&bin).is_ok() && w.recv() == Ok(Message::Binary(bin.clone())), || String::from("compressed binary echo"));
            c.check(w.send_binary(&[]).is_ok() && w.recv() == Ok(Message::Binary(Vec::new())), || String::from("compressed empty binary"));
            c.check(w.send_text("").is_ok() && w.recv() == Ok(Message::Text(String::new())), || String::from("compressed empty text"));
            c.check(w.send_binary(&noise).is_ok() && w.recv().is_ok_and(|m| m == Message::Binary(noise.clone())), || String::from("1 MiB of noise (larger compressed)"));
            c.check(w.send_text(txt).is_ok() && w.recv().is_ok_and(|m| m == Message::Text(String::from(txt))), || String::from("800 KB of text"));
            let short = "Grüße ✓ ".repeat(40);
            c.check(w.send_fragmented(ws::OP_TEXT, short.as_bytes(), 3).is_ok() && w.recv() == Ok(Message::Text(short.clone())), || String::from("compressed text in frames of 3 bytes"));
            c.check(w.send_text("frag:100000").is_ok() && w.recv() == Ok(Message::Binary(pattern(100000))), || String::from("server -> client compressed in frames of 1000"));
            c.check(w.ping(b"p").is_ok() && w.send_text("after ping").is_ok() && w.recv() == Ok(Message::Text(String::from("after ping"))), || String::from("ping beside compressed messages"));
            let mut ok = true;
            for i in 0..c.n(300).max(30) {
                let m = format!("{{\"zug\": {}, \"spieler\": \"Anna\", \"würfel\": [{}, {}]}}", i, i % 6 + 1, (i * 7) % 6 + 1);
                ok &= w.send_text(&m).is_ok() && w.recv() == Ok(Message::Text(m));
            }
            c.check(ok, || String::from("a stream of similar messages through the shared windows"));
            w.close(1000, "bye");
        }
        Err(e) => {
            c.check(false, || format!("connect with deflate: {}", e));
        }
    }
    drop(server);

    // smaller windows and no context takeover, set by either side
    let sv = Deflate { window_bits: 9, no_context_takeover: true, level: 9, ..on };
    let cl = Deflate { window_bits: 10, peer_window_bits: 11, peer_no_context_takeover: true, level: 1, ..on };
    let (server, _, addr) = echo_server(Limits::default(), |a| a.deflate(sv), log.clone());
    match ws::connect(&url(&addr), &with(cl)) {
        Ok(w) => {
            c.check(w.deflate() == Some(params(10, false, 9, true)), || format!("agreed with small windows: {:?}", w.deflate()));
            let mut rng = Rng::new(23);
            let mut ok = true;
            for i in 0..c.n(200).max(20) {
                let m = match i % 4 {
                    0 => pattern(1 + rng.below(5000)),
                    1 => rng.some_bytes(0, 2000),
                    2 => [&pattern(700)[..], &rng.bytes(600)[..], &pattern(700)[..]].concat(),
                    _ => alloc::vec![(i % 256) as u8; rng.below(70_000)],
                };
                ok &= w.send_binary(&m).is_ok() && w.recv() == Ok(Message::Binary(m));
            }
            c.check(ok, || String::from("echoes with windows of 9 and 10 bits, no context takeover"));
        }
        Err(e) => {
            c.check(false, || format!("connect with small windows: {}", e));
        }
    }
    drop(server);

    // one side without it
    let (server, _, addr) = echo_server(Limits::default(), |a| a, log.clone());
    let w = ws::connect(&url(&addr), &with(on));
    c.check(w.as_ref().is_ok_and(|w| w.deflate().is_none() && w.send_text("x").is_ok() && w.recv() == Ok(Message::Text(String::from("x")))), || String::from("a server without deflate: uncompressed"));
    drop(w);
    drop(server);
    let (server, _, addr) = echo_server(Limits::default(), |a| a.deflate(on), log.clone());
    let w = ws::connect(&url(&addr), &ClientConfig::default());
    c.check(w.as_ref().is_ok_and(|w| w.deflate().is_none() && w.send_text("x").is_ok() && w.recv() == Ok(Message::Text(String::from("x")))), || String::from("a client without deflate: uncompressed"));
    drop(w);

    // a client by hand against the server
    let offer = "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\n";
    match raw::open(&addr, &raw::request("/echo", offer)) {
        Some((101, h, mut r)) => {
            c.check(h.get("sec-websocket-extensions") == Some("permessage-deflate"), || format!("the server's answer: {:?}", h.get("sec-websocket-extensions")));
            let mut d = client_dec(Limits::default(), false);
            r.frame(0xc1, &[0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00], true);
            let a = r.read_frame(2000);
            r.frame(0xc1, &[0xf2, 0x00, 0x11, 0x00, 0x00], true);
            let b = r.read_frame(2000);
            let mut back = Vec::new();
            for f in [&a, &b].into_iter().flatten() {
                let at = back.len();
                ws::encode_frame(&mut back, f.0 & 0x0f, true, &f.1, None);
                back[at] = f.0;
            }
            let got = decode(&mut d, &back, 1000);
            let compressed = a.as_ref().is_some_and(|f| f.0 == 0xc1) && b.as_ref().is_some_and(|f| f.0 == 0xc1 && f.1.len() < 7);
            c.check(compressed && got == Ok(alloc::vec![text("Hello"), text("Hello")]), || format!("RFC 7692's Hellos echoed compressed: {:?} {:?} -> {:?}", a, b, got));
        }
        other => {
            c.check(false, || format!("raw upgrade with deflate: {:?}", other.map(|x| x.0)));
        }
    }
    let hand: &[(&str, Vec<(u8, Vec<u8>)>, u16)] = &[
        ("RSV1 on a continuation", alloc::vec![(0x41, alloc::vec![0xf2, 0x48, 0xcd]), (0xc0, alloc::vec![0xc9, 0xc9, 0x07, 0x00])], ws::CLOSE_PROTOCOL),
        ("RSV1 on a ping", alloc::vec![(0xc9, alloc::vec![1])], ws::CLOSE_PROTOCOL),
        ("damaged DEFLATE data", alloc::vec![(0xc1, alloc::vec![0xff, 0xff, 0x00])], ws::CLOSE_BAD_DATA),
        ("RSV2", alloc::vec![(0xa1, alloc::vec![0x00])], ws::CLOSE_PROTOCOL),
    ];
    for (name, fs, code) in hand {
        let Some(mut r) = upgraded(c, &addr, offer, name) else { continue };
        for (b0, p) in fs {
            r.frame(*b0, p, true);
        }
        let got = r.close_code(3000);
        c.check(got == Some(*code), || format!("{}: close {:?}, want {}", name, got, code));
    }
    if let Some(mut r) = upgraded(c, &addr, "", "RSV1 when the client offered nothing") {
        r.frame(0xc1, &[0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00], true);
        c.check(r.close_code(3000) == Some(ws::CLOSE_PROTOCOL), || String::from("RSV1 when the client offered nothing: 1002"));
    }
    // not an extension list: 400, with deflate on and off
    let bad = "Sec-WebSocket-Extensions: permessage-deflate; =9\r\n";
    let got = raw::open(&addr, &raw::request("/echo", bad)).map(|x| x.0);
    c.check(got == Some(400), || format!("a malformed Sec-WebSocket-Extensions: {:?}, want 400", got));
    drop(server);
    let (server, _, addr) = echo_server(Limits::default(), |a| a, log.clone());
    let got = raw::open(&addr, &raw::request("/echo", bad)).map(|x| x.0);
    c.check(got == Some(400), || format!("a malformed Sec-WebSocket-Extensions without deflate: {:?}, want 400", got));
    drop(server);
    // the bombs: max_message counts inflated bytes, bytes_per_s too
    let lim = Limits { max_message: 4096, ..Limits::default() };
    let (server, _, addr) = echo_server(lim, |a| a.deflate(on), log.clone());
    if let Some(mut r) = upgraded(c, &addr, offer, "the max_message bomb") {
        let z = Pmc::new(9, 15, false).msg(&alloc::vec![0u8; 1 << 20]);
        r.frame(0xc2, &z, true);
        let got = r.close_code(3000);
        c.check(got == Some(ws::CLOSE_TOO_BIG), || format!("1 MiB of zeros in {} bytes against max_message 4096: {:?}", z.len(), got));
    }
    drop(server);
    // bytes_per_s takes a frame's growth as it comes, past the level while the bucket is at
    // least half full: one message larger than the bucket passes, a second at once does not;
    // a message whose frames come within the rate passes although it is larger than the bucket
    let lim = Limits { bytes_per_s: 10_000, ..Limits::default() };
    let (server, _, addr) = echo_server(lim, |a| a.deflate(on), log.clone());
    if let Some(mut r) = upgraded(c, &addr, offer, "the bytes_per_s bomb") {
        let mut p = Pmc::new(9, 15, false);
        let (z1, z2) = (p.msg(&alloc::vec![0u8; 60_000]), p.msg(&alloc::vec![0u8; 60_000]));
        r.frame(0xc2, &z1, true);
        r.frame(0xc2, &z2, true);
        let got = r.close_code(3000);
        c.check(got == Some(ws::CLOSE_POLICY), || format!("twice 60 KB inflated from {} bytes at once against 10 KB a second: {:?}", z1.len() + z2.len(), got));
    }
    if let Some(mut r) = upgraded(c, &addr, offer, "frames within the rate") {
        let parts: Vec<Vec<u8>> = (0..4u8).map(|i| alloc::vec![i; 7000]).collect();
        let comp = sync_pieces(&parts);
        let t0 = plat::time_us();
        for (i, f) in comp.iter().enumerate() {
            if i > 0 {
                plat::sleep_ms(700);
            }
            let b0 = if i == 0 { 0x42 } else { 0x00 } | if i == comp.len() - 1 { 0x80 } else { 0 };
            r.frame(b0, f, true);
        }
        let back = r.read_frame(3000);
        let ms = (plat::time_us() - t0) / 1000;
        c.check(back.as_ref().is_some_and(|f| f.0 & 0x0f == ws::OP_BINARY), || format!("28 KB inflated in four frames 0.7 s apart against 10 KB a second ({} ms): {:?}", ms, back.map(|f| (f.0, f.1.len()))));
    }
    drop(server);
    // threshold: short messages go uncompressed
    let (server, _, addr) = echo_server(Limits::default(), |a| a.deflate(Deflate { threshold: 100, ..on }), log.clone());
    if let Some(mut r) = upgraded(c, &addr, offer, "threshold") {
        r.frame(0x81, b"hi", true);
        let a = r.read_frame(2000);
        r.frame(0x82, &pattern(2000), true);
        let b = r.read_frame(2000);
        c.check(a.as_ref().is_some_and(|f| f.0 == 0x81) && b.as_ref().is_some_and(|f| f.0 == 0xc2 && f.1.len() < 2000), || format!("threshold 100: {:?} {:?}", a.map(|f| f.0), b.map(|f| (f.0, f.1.len()))));
    }
    drop(server);
    // Sec-WebSocket-Extensions is ClientConfig::deflate's
    let mut cfg = with(on);
    cfg.headers.set("Sec-WebSocket-Extensions", "x-example");
    let got = ws::connect("ws://127.0.0.1:9/echo", &cfg);
    c.check(matches!(got, Err(WsError::Handshake(_))), || format!("Sec-WebSocket-Extensions in ClientConfig::headers: {:?}", got.err()));

    // a server by hand against the client: answers it refuses, frames it reads
    let answers = alloc::vec![
        (Some(""), Vec::new()),
        (Some("x-foo"), Vec::new()),
        (Some("permessage-deflate; client_max_window_bits=12"), Vec::new()),
        (Some("permessage-deflate; server_max_window_bits=7"), Vec::new()),
        (Some("permessage-deflate"), alloc::vec![0xc1, 0x07, 0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0xc9, 0x00]),
        (Some("permessage-deflate"), alloc::vec![0xc2, 0x0d, 0x62, 0x60, 0x18, 0x05, 0xa3, 0x60, 0x14, 0x8c, 0x02, 0x2a, 0x00, 0x00, 0x00]),
        (None, alloc::vec![0xc1, 0x07, 0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00]),
    ];
    let (la, t) = fake_server(answers);
    let small = Deflate { window_bits: 10, ..on };
    let r0 = ws::connect(&url(&la), &with(on));
    c.check(matches!(r0, Err(WsError::Handshake(_))), || format!("an empty Sec-WebSocket-Extensions: {:?}", r0.as_ref().err()));
    let r1 = ws::connect(&url(&la), &with(on));
    c.check(matches!(r1, Err(WsError::Handshake(_))), || format!("an extension not offered: {:?}", r1.as_ref().err()));
    let r2 = ws::connect(&url(&la), &with(small));
    c.check(matches!(r2, Err(WsError::Handshake(_))), || format!("a larger client window than offered: {:?}", r2.as_ref().err()));
    let r3 = ws::connect(&url(&la), &with(on));
    c.check(matches!(r3, Err(WsError::Handshake(_))), || format!("a window of 7: {:?}", r3.as_ref().err()));
    match ws::connect(&url(&la), &with(on)) {
        Ok(w) => {
            let a = w.recv();
            let b = w.recv();
            c.check(a == Ok(Message::Text(String::from("Hello"))) && b == Err(WsError::Protocol(ws::CLOSE_PROTOCOL)), || format!("the client reads a compressed Hello, then RSV1 on a ping is 1002: {:?} {:?}", a, b));
        }
        Err(e) => {
            c.check(false, || format!("connect to the hand server: {}", e));
        }
    }
    let lim = Limits { max_message: 1000, ..Limits::default() };
    match ws::connect(&url(&la), &ClientConfig { limits: lim, deflate: on, ..ClientConfig::default() }) {
        Ok(w) => {
            // (1101 zeros as zlib compresses them)
            let a = w.recv();
            c.check(a == Err(WsError::Protocol(ws::CLOSE_TOO_BIG)), || format!("the client's max_message counts inflated bytes: {:?}", a));
        }
        Err(e) => {
            c.check(false, || format!("connect to the hand server: {}", e));
        }
    }
    match ws::connect(&url(&la), &with(on)) {
        Ok(w) => {
            c.check(w.deflate().is_none() && w.recv() == Err(WsError::Protocol(ws::CLOSE_PROTOCOL)), || String::from("RSV1 without the extension agreed: the client closes with 1002"));
        }
        Err(e) => {
            c.check(false, || format!("connect to the hand server: {}", e));
        }
    }
    if let Some(t) = t {
        t.join();
    }
    let _ = quick;
}

pub fn run(quick: bool) -> Ctx {
    let mut c = Ctx::new("deflate", quick);
    let mut rng = Rng::new(0x706d_6431);
    negotiation(&mut c);
    codec(&mut c, &mut rng);
    sockets(&mut c, quick);
    c
}
