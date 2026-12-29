// h3t -- checks of QPACK and HTTP/3: netpkt::qpack's encoder and decoder through each other (the
// dynamic table used, a section blocked until its inserts come, evictions, Stream Cancellation)
// and its refusals; netpkt::h3's client and server through each other in memory over
// netpkt::quic (requests with bodies, trailers, HEAD, an interim response, 50 streams at once,
// 1 MB through QUIC's windows, the peer's GOAWAY), its refusals of streams and frames made by hand
// (DATA before HEADERS, no SETTINGS first, a second control stream, a setting of HTTP/2,
// content-length against the body, a field name in uppercase, a closed control stream); netio's
// HTTP/3 client and server over UDP; --h3-serve, --h3-client and --qpack-tool for aioquic and
// pylsqpack (tools/quic_check.py)

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use netpkt::h3::{self, Event};
use netpkt::hpack::Field;
use netpkt::qpack::{self, Decoded, Decoder, Encoder};
use netpkt::quic::endpoint::{self, Action, Policy, Tokens};
use netpkt::quic::{Addr, Config};

use crate::T;

fn f(n: &str, v: &str) -> Field {
    Field::new(n.as_bytes(), v.as_bytes())
}

fn fl(list: &[(&str, &str)]) -> Vec<Field> {
    list.iter().map(|(n, v)| f(n, v)).collect()
}

fn names(fields: &[Field]) -> Vec<(String, String)> {
    fields.iter().map(|x| (String::from_utf8_lossy(&x.name).into_owned(), String::from_utf8_lossy(&x.value).into_owned())).collect()
}

/// simulated networks that ran out of their budget of steps (checked at the end of run)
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
    let parts: [(&str, fn(&mut T)); 5] = [("qpack", qpack_part), ("qpack_refusals", qpack_refusals), ("h3", h3_part), ("h3_refusals", h3_refusals), ("netio", netio_part)];
    let only = plat::arg_value("--part");
    // a part asked for that is none: a failure, not a run that checked nothing
    if let Some(o) = only.as_deref() {
        if !parts.iter().any(|(n, _)| *n == o) {
            return t.check(&format!("h3: --part {} names a part (qpack, qpack_refusals, h3, h3_refusals, netio)", o), false);
        }
    }
    for (name, f) in parts {
        if only.as_deref().is_none_or(|o| o == name) {
            f(t);
        }
    }
    t.eq("h3: no simulated network ran out of its budget of steps", EXHAUSTED.load(core::sync::atomic::Ordering::Relaxed), 0);
}

// ------------------------------------------------------------------ QPACK

fn qpack_part(t: &mut T) {
    let mut e = Encoder::new(4096);
    let mut d = Decoder::new(4096, 16, 64 * 1024);
    e.set_peer(4096, 16);
    let lists = [
        fl(&[(":method", "GET"), (":scheme", "https"), (":authority", "example.com"), (":path", "/"), ("user-agent", "jflib/1"), ("x-custom", "one")]),
        fl(&[(":method", "GET"), (":scheme", "https"), (":authority", "example.com"), (":path", "/a"), ("user-agent", "jflib/1"), ("x-custom", "one")]),
        fl(&[(":method", "POST"), (":scheme", "https"), (":authority", "example.com"), (":path", "/b"), ("user-agent", "jflib/1"), ("x-custom", "two"), ("content-type", "application/json")]),
        fl(&[(":status", "200"), ("server", "jflib"), ("x-custom", "one"), ("cache-control", "no-store")]),
    ];
    let mut ok = true;
    let mut sizes = Vec::new();
    for (i, l) in lists.iter().chain(lists.iter()).enumerate() {
        let stream = i as u64 * 4;
        let mut block = Vec::new();
        e.encode(stream, l, &mut block);
        sizes.push(block.len());
        let ins = e.take_instructions();
        if d.on_encoder(&ins).is_err() {
            ok = false;
        }
        match d.decode(stream, &block) {
            Ok(Decoded::Fields(got)) => ok &= names(&got) == names(l),
            _ => ok = false,
        }
        if e.on_decoder(&d.take_instructions()).is_err() {
            ok = false;
        }
    }
    t.check("qpack: 8 sections through encoder and decoder, the instructions both ways", ok);
    t.check("qpack: the dynamic table was used (entries inserted)", d.insert_count() > 0);
    t.check("qpack: a section again is smaller than the first time", sizes[4] < sizes[0]);
    // blocked: a section before its inserts (a field of a static name is inserted at once and
    // referred to while the peer's blocked streams allow)
    let mut e = Encoder::new(4096);
    let mut d = Decoder::new(4096, 1, 64 * 1024);
    e.set_peer(4096, 1);
    let cap = e.take_instructions();
    let l = fl(&[(":path", "/x"), ("content-type", "text/x-test")]);
    let mut block = Vec::new();
    e.encode(4, &l, &mut block);
    let ins = e.take_instructions();
    let r = d.decode(4, &block);
    t.eq("qpack: a section before its inserts is blocked", r, Ok(Decoded::Blocked));
    let _ = d.on_encoder(&cap);
    let _ = d.on_encoder(&ins);
    t.eq("qpack: ... the inserts unblock it", d.unblocked(), alloc::vec![4]);
    let r = d.decode(4, &[]);
    t.check("qpack: ... and it reads", matches!(&r, Ok(Decoded::Fields(g)) if names(g) == names(&l)));
    // the encoder refers to new entries only while the peer's limit of blocked streams allows
    let mut b2 = Vec::new();
    e.encode(8, &fl(&[("content-type", "text/x-other")]), &mut b2);
    let mut d2 = Decoder::new(4096, 1, 64 * 1024);
    t.check("qpack: a second stream while one is unacknowledged and blocking: no dynamic reference", matches!(d2.decode(8, &b2), Ok(Decoded::Fields(_))));
    // a second blocked stream past SETTINGS_QPACK_BLOCKED_STREAMS (1) at the decoder
    let mut e = Encoder::new(4096);
    let mut d = Decoder::new(4096, 1, 64 * 1024);
    e.set_peer(4096, 2);
    let (mut b1, mut b2) = (Vec::new(), Vec::new());
    e.encode(4, &fl(&[("content-type", "text/x-a")]), &mut b1);
    e.encode(8, &fl(&[("content-type", "text/x-b")]), &mut b2);
    let _ = d.decode(4, &b1);
    let r = d.decode(8, &b2);
    t.check("qpack: a second blocked stream past the limit is QPACK_DECOMPRESSION_FAILED", matches!(r, Err(qpack::QpackError { code: qpack::QPACK_DECOMPRESSION_FAILED, .. })));
    // evictions: many distinct fields through a small table
    let mut e = Encoder::new(256);
    let mut d = Decoder::new(256, 16, 64 * 1024);
    e.set_peer(256, 16);
    let mut ok = true;
    for i in 0..200u64 {
        let l = alloc::vec![f("x-key", &format!("value-{}", i % 7)), f("x-other", &format!("{}", i % 3))];
        let mut b = Vec::new();
        e.encode(i * 4, &l, &mut b);
        ok &= d.on_encoder(&e.take_instructions()).is_ok();
        ok &= matches!(d.decode(i * 4, &b), Ok(Decoded::Fields(g)) if names(&g) == names(&l));
        ok &= e.on_decoder(&d.take_instructions()).is_ok();
    }
    t.check("qpack: 200 sections through a table of 256 bytes (evictions)", ok);
    // never-indexed fields stay literal
    let mut e = Encoder::new(4096);
    e.set_peer(4096, 16);
    let mut b = Vec::new();
    e.encode(0, &[Field::secret(b"authorization", b"Bearer secret"), Field::secret(b"authorization", b"Bearer secret")], &mut b);
    let ins = e.take_instructions();
    t.check("qpack: a secret is never inserted (only the capacity went)", ins.len() <= 3);
    let mut d = Decoder::new(4096, 16, 64 * 1024);
    let r = d.decode(0, &b);
    let want = alloc::vec![Field::secret(b"authorization", b"Bearer secret"), Field::secret(b"authorization", b"Bearer secret")];
    t.check("qpack: ... both come back, marked never-indexed", matches!(&r, Ok(Decoded::Fields(g)) if *g == want));
    // a field that fits the list's limit decoded, though its Huffman code is longer than it
    // (95 tildes: 13 bits each)
    let tildes = fl(&[("x", &"~".repeat(95))]);
    let mut hv = Vec::new();
    netpkt::hpack::huffman_encode(&[b'~'; 95], &mut hv);
    // the section by hand (an encoder would send the shorter literal): no table, a literal name
    // "x", the value Huffman-coded with its length as a 7-bit prefix integer
    let mut sec = alloc::vec![0x00, 0x00, 0x21, b'x'];
    put_prefixed(&mut sec, 0x80, 7, hv.len() as u64);
    sec.extend_from_slice(&hv);
    let mut small = Decoder::new(0, 0, 128);
    t.check(&format!("qpack: a field within the list's limit decoded, its Huffman code longer than that ({} bytes)", sec.len()), sec.len() > 128 && matches!(small.decode(0, &sec), Ok(Decoded::Fields(g)) if names(&g) == names(&tildes)));
    // a second blocked section on a stream would replace the first: refused, the first kept
    let mut e = Encoder::new(4096);
    e.set_peer(4096, 16);
    let mut d = Decoder::new(4096, 16, 64 * 1024);
    let l = fl(&[(":method", "GET"), (":path", "/x"), ("x-blocked", "one")]);
    // the second waits for the same inserts and has a field of its own (never indexed: no
    // insert of its own), so the first is told from it when it comes back
    let mut l2 = l.clone();
    l2.push(Field::secret(b"x-second", b"two"));
    let (mut b1, mut b2) = (Vec::new(), Vec::new());
    e.encode(4, &l, &mut b1);
    let ins = e.take_instructions();
    e.encode(8, &l2, &mut b2);
    let first = d.decode(4, &b1);
    let second = d.decode(4, &b2);
    let _ = d.on_encoder(&ins);
    let back = d.decode(4, &[]);
    t.check("qpack: a second blocked section on a stream is refused, the first (not the second) still read", matches!(first, Ok(Decoded::Blocked)) && second.is_err() && matches!(&back, Ok(Decoded::Fields(g)) if names(g) == names(&l) && names(g) != names(&l2)));
    // nor is one read past it that needs nothing it waits for: its acknowledgment would be taken for the
    // first one's (the encoder's oldest of the stream)
    let mut e = Encoder::new(4096);
    e.set_peer(4096, 16);
    let mut d = Decoder::new(4096, 16, 64 * 1024);
    let (known, l) = (fl(&[("x-known", "1")]), fl(&[("x-late", "1")]));
    // ("x-known" is in both tables: inserted the second time it came, acknowledged)
    for i in 0..3 {
        let mut b = Vec::new();
        e.encode(i * 4, &known, &mut b);
        let _ = d.on_encoder(&e.take_instructions());
        let _ = d.decode(i * 4, &b);
        let _ = e.on_decoder(&d.take_instructions());
    }
    let (mut b0, mut b1, mut b2) = (Vec::new(), Vec::new(), Vec::new());
    e.encode(40, &l, &mut b0);
    e.encode(44, &l, &mut b1);
    let ins = e.take_instructions();
    e.encode(44, &known, &mut b2);
    let held = d.decode(44, &b1);
    let past = d.decode(44, &b2);
    let quiet = d.take_instructions().is_empty();
    let _ = d.on_encoder(&ins);
    let kept = d.decode(44, &[]);
    let then = d.decode(44, &b2);
    t.check(&format!("qpack: a section that needs no insert is not read past a blocked one of its stream (no acknowledgment: {quiet}), but after it"), matches!(held, Ok(Decoded::Blocked)) && b2[0] != 0 && past.is_err() && quiet && matches!(&kept, Ok(Decoded::Fields(g)) if names(g) == names(&l)) && matches!(&then, Ok(Decoded::Fields(g)) if names(g) == names(&known)) && e.on_decoder(&d.take_instructions()).is_ok());
    // a limit of one blocked stream: A's section, readable once its insert came but not taken
    // yet, waits no more -- B may block on the next insert
    let mut e = Encoder::new(4096);
    e.set_peer(4096, 1);
    let mut d = Decoder::new(4096, 1, 64 * 1024);
    let (la, lb) = (fl(&[("x-a", "1")]), fl(&[("x-b", "2")]));
    // (the encoder inserts a field the second time it comes: each list once before, read at once)
    let (mut s0, mut s1, mut sa, mut sb) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    e.encode(0, &la, &mut s0);
    e.encode(12, &lb, &mut s1);
    let _ = (d.decode(0, &s0), d.decode(12, &s1));
    e.encode(4, &la, &mut sa);
    let ia = e.take_instructions();
    let a = d.decode(4, &sa);
    let _ = d.on_encoder(&ia);
    let _ = e.on_decoder(&d.take_instructions());
    e.encode(8, &lb, &mut sb);
    let b = d.decode(8, &sb);
    t.check(&format!("qpack: a blocked section readable but not taken counts no more toward the limit of blocked streams (A {a:?}, B {b:?})"), matches!(a, Ok(Decoded::Blocked)) && matches!(b, Ok(Decoded::Blocked)));
    // a blocked section is kept only within the length the field list's limit allows (a caller
    // of decode without HTTP/3's frame bound): 4 times the limit of 1024 and 64 -- 4000 bytes
    // kept, 5000 refused (a Required Insert Count of 1 ahead of an empty table)
    let mut small = Decoder::new(4096, 16, 1024);
    let section = |n: usize| {
        let mut b = alloc::vec![0x02, 0x00];
        b.resize(n, 0x20);
        b
    };
    let fits = small.decode(0, &section(4000));
    let over = small.decode(4, &section(5000));
    t.check(&format!("qpack: a blocked section longer than the field list's limit allows is refused, not kept ({fits:?}, {over:?})"), matches!(fits, Ok(Decoded::Blocked)) && over.is_err());
    // an insert of a value that fits the table (96 KiB of 128 KiB) Huffman-coded to more than
    // the old bound of what may wait (bytes of 30-bit codes: 360 KiB), in two pieces: taken
    let mut hv = Vec::new();
    netpkt::hpack::huffman_encode(&alloc::vec![0x16u8; 96 << 10], &mut hv);
    let mut ins = Vec::new();
    put_prefixed(&mut ins, 0x20, 5, 128 << 10);
    ins.extend_from_slice(&[0x41, b'x']);
    put_prefixed(&mut ins, 0x80, 7, hv.len() as u64);
    ins.extend_from_slice(&hv);
    let mut big = Decoder::new(128 << 10, 0, 1 << 20);
    let cut = 200 << 10;
    let parts = (big.on_encoder(&ins[..cut]), big.on_encoder(&ins[cut..]));
    t.check(&format!("qpack: an insert Huffman-coded past the old bound ({} bytes) comes in two pieces and is taken ({parts:?}, {} inserted)", ins.len(), big.insert_count()), ins.len() > 300 << 10 && parts.0.is_ok() && parts.1.is_ok() && big.insert_count() == 1);
}

fn qpack_refusals(t: &mut T) {
    let code = |r: Result<Decoded, qpack::QpackError>| r.err().map(|e| e.code);
    let mut d = Decoder::new(4096, 16, 1024);
    t.eq("qpack: a static index past the table", code(d.decode(0, &[0, 0, 0xff, 0x24])), Some(qpack::QPACK_DECOMPRESSION_FAILED));
    t.eq("qpack: a dynamic reference with Required Insert Count 0", code(d.decode(0, &[0, 0, 0x80])), Some(qpack::QPACK_DECOMPRESSION_FAILED));
    t.eq("qpack: a Required Insert Count past 2 MaxEntries", code(d.decode(0, &[0xff, 0x7f, 0x00])), Some(qpack::QPACK_DECOMPRESSION_FAILED));
    let mut d0 = Decoder::new(0, 0, 1024);
    t.eq("qpack: a Required Insert Count without a table", code(d0.decode(0, &[0x02, 0x00, 0x80])), Some(qpack::QPACK_DECOMPRESSION_FAILED));
    // a decoder that acknowledges inserts but no section: the encoder keeps MAX_OPEN_SECTIONS of them at most
    // and writes the ones after with static and literal fields alone; with one acknowledged the table serves
    // again
    {
        let mut e = Encoder::new(4096);
        e.set_peer(4096, 16);
        let mut d = Decoder::new(4096, 16, 64 * 1024);
        let l = fl(&[("x-a", "1"), ("x-b", "2")]);
        let (mut dynamic, mut right, mut after) = (0usize, 0usize, 0usize);
        let total = qpack::MAX_OPEN_SECTIONS + 500;
        let send = |e: &mut Encoder, d: &mut Decoder, i: u64| {
            let mut b = Vec::new();
            e.encode(i * 4, &l, &mut b);
            let _ = d.on_encoder(&e.take_instructions());
            let ok = matches!(d.decode(i * 4, &b), Ok(Decoded::Fields(g)) if names(&g) == names(&l));
            (b[0] != 0, ok, d.take_instructions())
        };
        for i in 0..total as u64 {
            let (named, ok, acks) = send(&mut e, &mut d, i);
            dynamic += named as usize;
            right += ok as usize;
            after += (named && i as usize > qpack::MAX_OPEN_SECTIONS + 10) as usize;
            // (the two inserts are told once, as an Insert Count Increment of 2)
            if i == 1 && named {
                let _ = acks;
                let _ = e.on_decoder(&[0x02]);
            }
        }
        let open = e.open_sections();
        // the acknowledgment of one that waits (its stream's number in a 7-bit prefix)
        let mut ack = Vec::new();
        put_prefixed(&mut ack, 0x80, 7, 100 * 4);
        let acked = e.on_decoder(&ack).is_ok();
        let again = send(&mut e, &mut d, total as u64);
        t.check(&format!("qpack: sections never acknowledged are kept up to {} ({open} open, {dynamic} of {total} named the table, {after} past the limit, {right} read right), one acknowledged lets the next name it again ({acked}, {})", qpack::MAX_OPEN_SECTIONS, again.0), open == qpack::MAX_OPEN_SECTIONS && dynamic == open && after == 0 && right == total && acked && again.0 && again.1);
    }
    // ... and so do the references in them: sections of 100 each go over to literals within the one that
    // reaches MAX_OPEN_REFS
    {
        let mut e = Encoder::new(4096);
        e.set_peer(4096, 16);
        let mut d = Decoder::new(4096, 16, 64 * 1024);
        let one = fl(&[("x-a", "1")]);
        let many: Vec<Field> = (0..100).map(|_| one[0].clone()).collect();
        let (mut most, mut right) = (0, 0);
        for i in 0..200u64 {
            let l = if i < 2 { &one } else { &many };
            let mut b = Vec::new();
            e.encode(i * 4, l, &mut b);
            let _ = d.on_encoder(&e.take_instructions());
            right += matches!(d.decode(i * 4, &b), Ok(Decoded::Fields(g)) if names(&g) == names(l)) as usize;
            most = most.max(e.open_refs());
            if i == 1 {
                let _ = e.on_decoder(&[0x01]);
            }
        }
        t.check(&format!("qpack: references never acknowledged are kept up to {} ({most} at most in {} sections, {right} of 200 read right)", qpack::MAX_OPEN_REFS, e.open_sections()), most == qpack::MAX_OPEN_REFS && right == 200);
    }
    // an integer that goes on after its tenth byte is an error with that byte, no wait for an eleventh; one
    // that ends with it is read (a capacity of 31, the cancellation of stream 63), and nine of it are waited on
    let long = |first: u8, n: usize, last: &[u8]| {
        let mut b = alloc::vec![first];
        b.resize(1 + n, 0x80);
        b.extend_from_slice(last);
        b
    };
    let to_decoder = |b: &[u8]| Decoder::new(4096, 16, 1024).on_encoder(b).is_ok();
    let to_encoder = |b: &[u8]| Encoder::new(4096).on_decoder(b).is_ok();
    t.eq("qpack: an integer of ten bytes more, all going on: an error at once; nine wait, a tenth that ends it is read (to the decoder, to the encoder)", [10, 9, 99].map(|n| if n == 99 { (to_decoder(&long(0x3f, 9, &[0])), to_encoder(&long(0x7f, 9, &[0]))) } else { (to_decoder(&long(0x3f, n, &[])), to_encoder(&long(0x7f, n, &[]))) }), [(false, false), (true, true), (true, true)]);
    t.check("qpack: a capacity above SETTINGS_QPACK_MAX_TABLE_CAPACITY", d.on_encoder(&[0x3f, 0xe2, 0x1f]).err().map(|e| e.code) == Some(qpack::QPACK_ENCODER_STREAM_ERROR));
    let mut d = Decoder::new(64, 16, 1024);
    t.check("qpack: an insert before any capacity was set (an entry larger than the table)", d.on_encoder(&[0x43, b'a', b'b', b'c', 0x03, b'x', b'y', b'z']).is_err());
    let mut d = Decoder::new(4096, 16, 1024);
    t.check("qpack: Duplicate of an entry that does not exist", d.on_encoder(&[0x00]).is_err());
    // the largest section the decoder takes
    let mut e = Encoder::new(0);
    let mut b = Vec::new();
    e.encode(0, &[f("x-big", &"v".repeat(2000))], &mut b);
    t.eq("qpack: a section past its size limit", code(d.decode(0, &b)), Some(qpack::QPACK_DECOMPRESSION_FAILED));
    // Huffman padding that is not all ones
    t.eq("qpack: bad Huffman padding", code(d.decode(0, &[0, 0, 0x5f, 0x1d, 0x81, 0x00])), Some(qpack::QPACK_DECOMPRESSION_FAILED));
    // the encoder's side: an Insert Count Increment past what it inserted
    let mut e = Encoder::new(4096);
    e.set_peer(4096, 16);
    t.check("qpack: an Insert Count Increment past the inserts", e.on_decoder(&[0x01]).err().map(|x| x.code) == Some(qpack::QPACK_DECODER_STREAM_ERROR));
    // a fresh encoder (the one above refuses everything after its error)
    let mut e = Encoder::new(4096);
    e.set_peer(4096, 16);
    t.check("qpack: a Section Acknowledgment of a stream without sections", e.on_decoder(&[0x84]).err().map(|x| x.why) == Some("an acknowledgment of a stream without sections"));
    // the encoder honours a peer without a table: no instruction, literal fields
    let mut e = Encoder::new(4096);
    e.set_peer(0, 0);
    let mut b = Vec::new();
    for _ in 0..3 {
        e.encode(0, &[f("x-again", "same")], &mut b);
    }
    t.check("qpack: no dynamic table when the peer allows none", e.take_instructions().is_empty() && b[0] == 0);
    // a peer's SETTINGS come once: a second set_peer does not change the encoder
    let mut e = Encoder::new(4096);
    t.check("qpack: set_peer counts once", e.set_peer(4096, 16) && !e.set_peer(0, 0));
    // a decoder-stream instruction in two pieces (a Section Acknowledgment of stream 200 is two
    // bytes): taken once whole
    let mut e = Encoder::new(4096);
    e.set_peer(4096, 16);
    let mut b = Vec::new();
    for _ in 0..2 {
        b.clear();
        e.encode(200, &[f("x-again", "same value")], &mut b);
    }
    let _ = e.take_instructions();
    t.check("qpack: a Section Acknowledgment in two pieces", e.on_decoder(&[0xff]).is_ok() && e.on_decoder(&[0x49]).is_ok());
    // an encoder stream with an insert, then a bad instruction: the error, and nothing after it
    // (the insert not taken twice)
    let mut e = Encoder::new(4096);
    e.set_peer(4096, 16);
    for _ in 0..2 {
        b.clear();
        e.encode(0, &[f("x-again", "same value")], &mut b);
    }
    let mut instr = e.take_instructions();
    instr.extend_from_slice(&[0x1f, 0x13]);
    let mut d = Decoder::new(4096, 16, 1 << 16);
    let first = d.on_encoder(&instr).is_err();
    let count = d.insert_count();
    let after = d.on_encoder(&[]).is_err();
    t.check("qpack: after an encoder-stream error nothing is read (the insert before it once)", first && after && count == 1 && d.insert_count() == 1);
    // integers up to 62 bits whatever the prefix (nine bytes after a 5-bit one)
    let mut n = (1u64 << 62) - 1 - 31;
    let mut big = alloc::vec![0x3f];
    while n >= 128 {
        big.push((n & 0x7f) as u8 | 0x80);
        n >>= 7;
    }
    big.push(n as u8);
    let mut d = Decoder::new(4096, 16, 1 << 16);
    t.eq("qpack: a 62-bit integer is read (a capacity too large, not an integer too long)", d.on_encoder(&big).err().map(|x| x.why), Some("a capacity above SETTINGS_QPACK_MAX_TABLE_CAPACITY"));
    // a blocked section keeps the Required Insert Count it was read with: 9 inserts later (the
    // entry it names evicted from a table of 128) it is an error, not another entry
    let mut d = Decoder::new(128, 16, 1 << 16);
    let blocked = d.decode(4, &[0x02, 0x00, 0x80]);
    let mut ins = alloc::vec![0x3f, 0x61];
    for v in b'1'..=b'9' {
        ins.extend_from_slice(&[0x41, b'a', 0x01, v]);
    }
    let fed = d.on_encoder(&ins).is_ok();
    let resumed = d.decode(4, &[]);
    t.check("qpack: a blocked section resumed with its own Required Insert Count (its entry gone: an error)", matches!(blocked, Ok(Decoded::Blocked)) && fed && resumed.as_ref().err().map(|e| e.code) == Some(qpack::QPACK_DECOMPRESSION_FAILED));
    // 70 KB of whole instructions in one call: taken (only an instruction cut short is bounded)
    let mut d = Decoder::new(4096, 16, 1 << 16);
    let mut many = alloc::vec![0x3f, 0xe1, 0x1f, 0x41, b'k', 0x01, b'v'];
    many.extend(core::iter::repeat_n(0x00u8, 70_000));
    t.check("qpack: 70 KB of whole encoder instructions in one call are taken", d.on_encoder(&many).is_ok() && d.insert_count() == 70_001);
}

// ------------------------------------------------------------------ HTTP/3 in memory

trait Side {
    fn recv(&mut self, d: &mut [u8], from: Addr, now: u64);
    fn send(&mut self, buf: &mut [u8], now: u64) -> Option<(usize, Addr)>;
    fn timeout(&self) -> Option<u64>;
    fn on_timeout(&mut self, now: u64);
}

impl Side for h3::Conn {
    fn recv(&mut self, d: &mut [u8], from: Addr, now: u64) {
        h3::Conn::recv(self, d, from, now)
    }
    fn send(&mut self, buf: &mut [u8], now: u64) -> Option<(usize, Addr)> {
        h3::Conn::send(self, buf, now)
    }
    fn timeout(&self) -> Option<u64> {
        h3::Conn::timeout(self)
    }
    fn on_timeout(&mut self, now: u64) {
        h3::Conn::on_timeout(self, now)
    }
}

impl Side for netpkt::quic::Conn {
    fn recv(&mut self, d: &mut [u8], from: Addr, now: u64) {
        netpkt::quic::Conn::recv(self, d, from, now)
    }
    fn send(&mut self, buf: &mut [u8], now: u64) -> Option<(usize, Addr)> {
        netpkt::quic::Conn::send(self, buf, now)
    }
    fn timeout(&self) -> Option<u64> {
        netpkt::quic::Conn::timeout(self)
    }
    fn on_timeout(&mut self, now: u64) {
        netpkt::quic::Conn::on_timeout(self, now)
    }
}

const NOW0: u64 = 5_000_000_000;

fn caddr() -> Addr {
    Addr::v4([10, 1, 0, 1], 40000)
}

fn saddr() -> Addr {
    Addr::v4([10, 1, 0, 2], 443)
}

struct Net<C: Side> {
    c: C,
    s: Option<h3::Conn>,
    now: u64,
    p: crate::tlst::Pki,
    /// the server's transport settings
    scfg: Config,
}

fn quic_client(p: &crate::tlst::Pki, alpn: &str) -> netpkt::quic::Conn {
    let cfg = netio::tls::ClientConfig { alpn: alloc::vec![String::from(alpn)], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
    netpkt::quic::Conn::client(Config::default(), alloc::boxed::Box::new(netio::tls::Conn::quic_client(cfg, false)), saddr(), [7; 32], NOW0)
}

fn h3_client(p: &crate::tlst::Pki) -> h3::Conn {
    h3::Conn::new(quic_client(p, "h3"), h3::Config::default())
}

impl<C: Side> Net<C> {
    fn new(c: C, p: crate::tlst::Pki) -> Net<C> {
        Net { c, s: None, now: NOW0, p, scfg: Config::default() }
    }

    fn run(&mut self, ms: u64) {
        let end = self.now + ms * 1000;
        let mut buf = alloc::vec![0u8; 1500];
        // every send and every step counts against one budget: a side that sends without end
        // at the same simulated time ends the run, counted (EXHAUSTED) instead of hanging
        const BUDGET: u64 = 2_000_000;
        let mut steps = 0u64;
        'steps: for _ in 0..100_000 {
            let mut moved = false;
            while let Some((n, _)) = self.c.send(&mut buf, self.now) {
                steps += 1;
                if steps >= BUDGET {
                    break 'steps;
                }
                moved = true;
                let mut d = buf[..n].to_vec();
                if self.s.is_none() {
                    let tokens = Tokens::new([1; 32]);
                    let policy = Policy { tokens: &tokens, retry: false, reset_key: &[0; 32], may_reset: false };
                    if let Action::Accept(first) = endpoint::unknown(&d, &caddr(), &policy, 0, [2; 32]) {
                        let mut scfg = netio::tls::ServerConfig::new(self.p.server.clone());
                        scfg.alpn = alloc::vec![String::from("h3")];
                        let q = netpkt::quic::Conn::server(self.scfg.clone(), alloc::boxed::Box::new(netio::tls::Conn::quic_server(scfg)), &first, [8; 32], self.now);
                        self.s = Some(h3::Conn::new(q, h3::Config::default()));
                    }
                }
                if let Some(s) = self.s.as_mut() {
                    s.recv(&mut d, caddr(), self.now);
                }
            }
            if let Some(s) = self.s.as_mut() {
                while let Some((n, _)) = s.send(&mut buf, self.now) {
                    steps += 1;
                    if steps >= BUDGET {
                        break 'steps;
                    }
                    moved = true;
                    let mut d = buf[..n].to_vec();
                    self.c.recv(&mut d, saddr(), self.now);
                }
            }
            if moved {
                continue;
            }
            let next = [self.c.timeout(), self.s.as_ref().and_then(|s| s.timeout())].into_iter().flatten().min();
            // a timer step counts too (one that comes at the same time without end)
            steps += 1;
            if steps >= BUDGET {
                break 'steps;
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
        EXHAUSTED.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        plat::write_stdout(format!("h3 Net::run out of its budget at {}\n", self.now).as_bytes());
    }

    fn server(&mut self) -> &mut h3::Conn {
        self.s.as_mut().expect("server")
    }
}

/// a body read to its end from an h3 connection (with the network run between)
fn read_all(n: &mut Net<h3::Conn>, client: bool, stream: u64) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = alloc::vec![0u8; 32 * 1024];
    for _ in 0..10_000 {
        let now = n.now;
        let r = if client { n.c.read_body(stream, &mut buf, now) } else { n.server().read_body(stream, &mut buf, now) };
        match r {
            Ok((k, end)) => {
                out.extend_from_slice(&buf[..k]);
                if end {
                    return Some(out);
                }
                if k == 0 {
                    n.run(5);
                }
            }
            Err(_) => return None,
        }
    }
    None
}

fn request(path: &str, method: &str) -> Vec<Field> {
    fl(&[(":method", method), (":scheme", "https"), (":authority", "localhost"), (":path", path), ("user-agent", "jflib-test")])
}

fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

/// an answer on its way: its stream, its body, how much of it went, and trailers after it
type Pending = (u64, Vec<u8>, usize, bool);

/// the server's side of an exchange: answers every request head that came (echo for POST,
/// pattern(N) for /N, pattern(1000) and trailers for /trailers), as much as the streams take
fn serve_all(n: &mut Net<h3::Conn>, pending: &mut Vec<Pending>) {
    let now = n.now;
    let evs = n.server().take_events();
    for e in evs {
        if let Event::Headers { stream, fields, end } = e {
            let path = fields.iter().find(|x| x.name == b":path").map(|x| String::from_utf8_lossy(&x.value).into_owned()).unwrap_or_default();
            let method = fields.iter().find(|x| x.name == b":method").map(|x| String::from_utf8_lossy(&x.value).into_owned()).unwrap_or_default();
            let body = if method == "POST" && !end {
                n.run(1);
                read_all(n, false, stream).unwrap_or_default()
            } else {
                pattern(if path == "/trailers" { 1000 } else { path.trim_start_matches('/').parse().unwrap_or(0) })
            };
            if path == "/interim" {
                let _ = n.server().informational(stream, &fl(&[(":status", "103"), ("link", "</style.css>; rel=preload")]));
            }
            let head = method == "HEAD";
            let mut rf = fl(&[(":status", "200"), ("content-length", &format!("{}", body.len())), ("server", "jflib")]);
            if path == "/trailers" {
                rf.retain(|x| x.name != b"content-length");
            }
            let _ = n.server().respond(stream, &rf, head || body.is_empty());
            if !head && !body.is_empty() {
                pending.push((stream, body, 0, path == "/trailers"));
            }
        }
    }
    let mut i = 0;
    while i < pending.len() {
        let (stream, ref body, ref mut off, trailers) = pending[i];
        let w = n.server().send_body(stream, &body[*off..], !trailers).unwrap_or(0);
        *off += w;
        if *off == body.len() {
            if trailers {
                let _ = n.server().trailers(stream, &fl(&[("x-checksum", "abc")]));
            }
            pending.remove(i);
        } else {
            i += 1;
        }
    }
    let _ = now;
}

/// a POST of 1 MB and its echo through windows of 64 KiB (stream) and 128 KiB (connection) and send
/// buffers of 32 KiB both ways: each side reads as it comes and sends as there is room, so every window
/// opens again and again
fn h3_upload(t: &mut T) {
    let p = crate::tlst::pki(97);
    let mut small = Config::default();
    (small.stream_window, small.max_data, small.send_buffer) = (64 * 1024, 128 * 1024, 32 * 1024);
    let cfg = netio::tls::ClientConfig { alpn: alloc::vec![String::from("h3")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
    let q = netpkt::quic::Conn::client(small.clone(), alloc::boxed::Box::new(netio::tls::Conn::quic_client(cfg, false)), saddr(), [7; 32], NOW0);
    let mut n = Net::new(h3::Conn::new(q, h3::Config::default()), p);
    n.scfg = small;
    n.run(1000);
    let data = pattern(1_000_000);
    let asked = n.c.request(&request("/echo", "POST"), false);
    let (Some(_), Ok(id)) = (&n.s, &asked) else {
        return t.check(&format!("h3: a POST of 1 MB: the handshake ({}), the request ({asked:?})", n.s.is_some()), false);
    };
    let id = *id;
    let (mut up, mut answered, mut kept, mut whole) = (0, false, Vec::new(), false);
    let (mut echo, mut end, mut rounds, mut most) = (Vec::new(), false, 0, 0);
    let mut buf = alloc::vec![0u8; 16 * 1024];
    while !end && rounds < 20_000 {
        rounds += 1;
        if up < data.len() {
            up += n.c.send_body(id, &data[up..], true).unwrap_or(0);
        }
        n.run(2);
        let now = n.now;
        // the server: what came of the upload, its echo as far as there is room
        let came = n.server().take_events().iter().any(|e| matches!(e, Event::Headers { stream, .. } if *stream == id));
        if came {
            answered = n.server().respond(id, &fl(&[(":status", "200")]), false).is_ok();
        }
        if answered {
            if !whole {
                if let Ok((k, fin)) = n.server().read_body(id, &mut buf, now) {
                    kept.extend_from_slice(&buf[..k]);
                    whole = fin;
                }
            }
            most = most.max(kept.len());
            if !kept.is_empty() || whole {
                let w = n.server().send_body(id, &kept, whole).unwrap_or(0);
                kept.drain(..w);
                // (its end sent with the last bytes: nothing more to give)
                if whole && kept.is_empty() {
                    answered = false;
                }
            }
        }
        n.run(2);
        let now = n.now;
        let _ = n.c.take_events();
        if let Ok((k, fin)) = n.c.read_body(id, &mut buf, now) {
            echo.extend_from_slice(&buf[..k]);
            end = fin;
        }
    }
    t.check(&format!("h3: a POST of 1 MB through windows of 64 KiB, echoed as it comes, to its end ({} bytes back in {rounds} rounds, at most {most} held, end {end})", echo.len()), up == data.len() && echo == data && end);
}

/// a request that comes after the server's GOAWAY went: refused unread, and its field section's references
/// to the server's dynamic table go (RFC 9204 2.2.2.2), so the client may evict those entries
fn h3_goaway_sections(t: &mut T) {
    let mut n = Net::new(h3_client(&crate::tlst::pki(97)), crate::tlst::pki(97));
    n.run(1000);
    let fields = |i: u32| {
        let mut f = request(&format!("/{i}"), "GET");
        f.push(Field::new(b"x-again", b"the same value each time"));
        f
    };
    for i in 0..4 {
        if let Ok(id) = n.c.request(&fields(i), true) {
            n.run(20);
            let _ = n.server().take_events();
            let _ = n.server().respond(id, &fl(&[(":status", "200")]), true);
            n.run(20);
        }
    }
    let _ = n.c.take_events();
    let before = n.c.test_open_sections();
    n.server().goaway();
    let late = n.c.request(&fields(9), true);
    let named = n.c.test_open_sections();
    n.run(200);
    let refused = n.c.take_events().iter().any(|e| matches!(e, Event::Reset { stream, code: h3::H3_REQUEST_REJECTED, .. } if late == Ok(*stream)));
    let seen = n.server().take_events().iter().any(|e| matches!(e, Event::Headers { .. }));
    t.check(&format!("h3: a request past the GOAWAY is refused and its section's references go ({before} open before, {named} with it, {} after; refused {refused}, read {seen})", n.c.test_open_sections()), before == 0 && named == 1 && refused && !seen && n.c.test_open_sections() == 0);
}

/// the time for a request's head counts from its first bytes: stream 4 comes first and opens stream 0 with
/// it, whose request comes after the limit and is taken; one that begins and stops is refused
fn h3_head_begins(t: &mut T) {
    let p = crate::tlst::pki(97);
    let mut n = Net::new(quic_client(&p, "h3"), crate::tlst::pki(97));
    n.run(1000);
    if let Some(s) = n.s.as_mut() {
        s.set_head_timeout(Some(500_000));
        let _ = s.take_events();
    }
    control(&mut n.c, &[]);
    let (a, b) = (n.c.open(true).unwrap_or(9), n.c.open(true).unwrap_or(9));
    let _ = n.c.write(b, &headers_frame(&request("/b", "GET")));
    let _ = n.c.finish(b);
    n.run(800);
    let heads = |e: &[Event]| -> Vec<u64> { e.iter().filter_map(|e| if let Event::Headers { stream, .. } = e { Some(*stream) } else { None }).collect() };
    let first = n.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
    let quiet = n.s.as_ref().map(|s| s.heads_waiting());
    let _ = n.c.write(a, &headers_frame(&request("/a", "GET")));
    let _ = n.c.finish(a);
    n.run(50);
    let second = n.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
    // the first byte of a HEADERS frame alone
    let c = n.c.open(true).unwrap_or(9);
    let _ = n.c.write(c, &[0x01]);
    n.run(50);
    let begun = n.s.as_ref().map(|s| s.heads_waiting().len());
    n.run(800);
    let ce = n.c.take_events();
    let reset = ce.iter().any(|e| matches!(e, netpkt::quic::Event::Reset { id, code: h3::H3_REQUEST_INCOMPLETE } if *id == c));
    let early = ce.iter().any(|e| matches!(e, netpkt::quic::Event::Reset { id, .. } if *id == a));
    t.check(&format!("h3: a request head's time counts from its first bytes, not from a later stream's that opened it (heads {:?}, then {:?}, waiting {quiet:?}, then {begun:?}; the late one reset {early}, one that stopped {reset})", heads(&first), heads(&second)), (a, b) == (0, 4) && heads(&first) == [4] && quiet == Some(Vec::new()) && heads(&second) == [0] && begun == Some(1) && reset && !early);
}

fn h3_part(t: &mut T) {
    h3_goaway_sections(t);
    h3_head_begins(t);
    let p = crate::tlst::pki(97);
    // a request's empty last piece on a connection already closing: Closed (no FIN goes), not Ok
    let mut q = Net::new(h3_client(&p), crate::tlst::pki(97));
    q.run(1000);
    let qid = q.c.request(&request("/up", "POST"), false).unwrap_or(0);
    let now = q.now;
    q.c.close(0x100, b"bye", now);
    t.eq("h3: send_body on a closing connection: Closed", q.c.send_body(qid, &[], true), Err(h3::H3Error::Closed));
    let mut n = Net::new(h3_client(&p), p);
    n.run(1000);
    let ce = n.c.take_events();
    t.check("h3: the connection comes up", ce.iter().any(|e| *e == Event::Connected));
    t.check("h3: the server's SETTINGS came", n.c.peer_settings().is_some_and(|s| s.qpack_max_table_capacity == 4096 && s.max_field_section_size == Some(65536)));
    let mut pending = Vec::new();
    // a GET with a body of 100 KB
    let id = n.c.request(&request("/100000", "GET"), true);
    t.check("h3: a request", id.is_ok());
    let id = id.unwrap_or(0);
    let mut head = None;
    for _ in 0..200 {
        n.run(5);
        serve_all(&mut n, &mut pending);
        for e in n.c.take_events() {
            if let Event::Headers { stream, fields, .. } = e {
                if stream == id {
                    head = Some(fields);
                }
            }
        }
        if head.is_some() {
            break;
        }
    }
    t.check("h3: the response's head with :status 200", head.as_ref().is_some_and(|h| h.iter().any(|x| x.name == b":status" && x.value == b"200")));
    let mut body = Vec::new();
    let mut ended = false;
    for _ in 0..500 {
        n.run(5);
        serve_all(&mut n, &mut pending);
        let mut buf = alloc::vec![0u8; 65536];
        let now = n.now;
        match n.c.read_body(id, &mut buf, now) {
            Ok((k, end)) => {
                body.extend_from_slice(&buf[..k]);
                if end {
                    ended = true;
                    break;
                }
            }
            Err(_) => break,
        }
    }
    t.check("h3: its body of 100 KB, and its end", body == pattern(100_000) && ended);
    // 50 requests at once, the same headers again and again: the dynamic table
    let mut ids = Vec::new();
    for i in 0..50 {
        if let Ok(id) = n.c.request(&request(&format!("/{}", 1000 + i), "GET"), true) {
            ids.push(id);
        }
    }
    let mut done = alloc::collections::BTreeMap::new();
    let mut ends = alloc::collections::BTreeSet::new();
    for _ in 0..2000 {
        n.run(2);
        serve_all(&mut n, &mut pending);
        let _ = n.c.take_events();
        for &id in &ids {
            if ends.contains(&id) {
                continue;
            }
            let mut buf = alloc::vec![0u8; 8192];
            let now = n.now;
            while let Ok((k, end)) = n.c.read_body(id, &mut buf, now) {
                done.entry(id).or_insert_with(Vec::new).extend_from_slice(&buf[..k]);
                if end {
                    ends.insert(id);
                }
                if end || k == 0 {
                    break;
                }
            }
        }
        if ends.len() == ids.len() {
            break;
        }
    }
    let ok = ids.iter().enumerate().all(|(i, id)| done.get(id).is_some_and(|b| *b == pattern(1000 + i)) && ends.contains(id));
    t.check("h3: 50 requests at once, every body right and ended", ids.len() == 50 && ok);
    // each side's SETTINGS offered a table the other's encoder used: entries inserted both ways
    t.check("h3: the dynamic table in use both ways over HTTP/3 (each encoder inserted into the other's table)", n.c.peer_inserts() > 0 && n.server().peer_inserts() > 0);
    n.run(20);
    t.eq("h3: ... the server holds none of these bodiless requests after its answers", n.server().streams(), 0);
    t.check("h3: an interim response's fields are checked as a response's (:status 1ab refused)", matches!(n.server().informational(9999, &fl(&[(":status", "1ab")])), Err(h3::H3Error::Fields(_))));
    t.check("h3: a final response with a 1xx status is refused", matches!(n.server().respond(9999, &fl(&[(":status", "103")]), true), Err(h3::H3Error::Fields(_))));
    // a server's GOAWAY(4) reaching a client that opened 0 and 4: 4 refused at once (it may go
    // again), whatever the server does with it; 0 goes on
    {
        let mut g = Net::new(h3_client(&n.p), crate::tlst::pki(97));
        g.run(1000);
        let a = g.c.request(&request("/10", "GET"), true);
        g.run(50);
        g.server().goaway();
        let b = g.c.request(&request("/20", "GET"), true);
        // only the server's datagrams move: the GOAWAY comes, the request on 4 does not leave
        let mut buf = alloc::vec![0u8; 1500];
        let now = g.now;
        let mut spins = 0u32;
        while let Some((k, _)) = g.server().send(&mut buf, now) {
            if spun(&mut spins) {
                break;
            }
            let mut d = buf[..k].to_vec();
            g.c.recv(&mut d, saddr(), now);
        }
        let ce = g.c.take_events();
        let refused = b.as_ref().is_ok_and(|b| ce.iter().any(|e| matches!(e, Event::Reset { stream, code: h3::H3_REQUEST_REJECTED, .. } if stream == b)));
        let kept = a.as_ref().is_ok_and(|a| !ce.iter().any(|e| matches!(e, Event::Reset { stream, .. } if stream == a)));
        t.check("h3: a GOAWAY below an open request refuses it at once (H3_REQUEST_REJECTED), the one below goes on", a == Ok(0) && b == Ok(4) && refused && kept);
    }
    // content-length with leading zeros is its number (as HTTP/2 reads it)
    let (code, se) = raw(&n.p, &|c| {
        control(c, &[]);
        let id = c.open(true).unwrap_or(0);
        let mut b = headers_frame(&fl(&[(":method", "POST"), (":scheme", "https"), (":authority", "x"), (":path", "/"), ("content-length", "0001")]));
        b.extend_from_slice(&[0x00, 0x01, b'z']);
        let _ = c.write(id, &b);
        let _ = c.finish(id);
    });
    t.check("h3: content-length 0001 is 1: the request taken", code.is_none() && se.iter().any(|e| matches!(e, Event::Headers { .. })) && !se.iter().any(|e| matches!(e, Event::Reset { .. })));
    // a GOAWAY before the control stream could open: it goes after the SETTINGS
    let mut g = Net::new(h3_client(&n.p), crate::tlst::pki(97));
    g.c.goaway();
    g.run(1000);
    let ge = g.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
    t.check("h3: a client's GOAWAY from before its control stream reaches the server", ge.iter().any(|e| matches!(e, Event::GoAway { id: 0 })));
    // a head that fits a stream's send buffer of 128 bytes encoded, though the most it could take does not: it
    // goes; one that does not fit encoded either is refused before a stream opens
    {
        let mut tiny = Config::default();
        tiny.send_buffer = 128;
        let mut m = Net::new(h3::Conn::new(netpkt::quic::Conn::client(tiny, alloc::boxed::Box::new(netio::tls::Conn::quic_client(netio::tls::ClientConfig { alpn: alloc::vec![String::from("h3")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![n.p.ca.clone()]), "localhost") }, false)), saddr(), [9; 32], NOW0), h3::Config::default()), crate::tlst::pki(97));
        m.run(1000);
        let short = fl(&[(":method", "GET"), (":scheme", "https"), (":authority", "localhost"), (":path", "/1")]);
        let mut long = short.clone();
        long.push(f("x-long", &"v".repeat(400)));
        let no = m.c.request(&long, true);
        let yes = m.c.request(&short, true);
        m.run(100);
        let seen = m.server().take_events().into_iter().find_map(|e| if let Event::Headers { stream, fields, .. } = e { Some((stream, names(&fields) == names(&short))) } else { None });
        t.check(&format!("h3: a head within a send buffer of 128 bytes goes ({yes:?}, the server has it {seen:?}), one past it does not ({})", no.is_err()), matches!(no, Err(h3::H3Error::Fields(_))) && yes == Ok(0) && seen == Some((0, true)));
        // a request's content-length as the server would check it: digits, one value, 0 where nothing follows
        let ask = |m: &mut Net<h3::Conn>, l: &[&str], end: bool| {
            let mut q = fl(&[(":method", "POST"), (":scheme", "https"), (":authority", "a"), (":path", "/")]);
            q.extend(l.iter().map(|v| f("content-length", v)));
            m.c.request(&q, end)
        };
        let bad = [ask(&mut m, &["1"], true), ask(&mut m, &["+1"], false), ask(&mut m, &["1", "2"], false)];
        let good = [ask(&mut m, &["0"], true), ask(&mut m, &[], true), ask(&mut m, &["1"], false)];
        t.check(&format!("h3: a request of content-length 1 that ends with its head, or of none that is a length, is refused before a stream opens ({bad:?}), others go ({good:?})"), bad.iter().all(|r| matches!(r, Err(h3::H3Error::Fields(_)))) && good == [Ok(4), Ok(8), Ok(12)]);
    }
    // a server whose send buffer holds 8 bytes: an answer of 5 goes in DATA frames of what fits, to its end
    {
        let mut m = Net::new(h3_client(&crate::tlst::pki(97)), crate::tlst::pki(97));
        m.scfg.send_buffer = 8;
        m.run(1000);
        let id = m.c.request(&fl(&[(":method", "GET"), (":scheme", "https"), (":authority", "a"), (":path", "/")]), true).unwrap_or(0);
        m.run(100);
        let _ = m.server().take_events();
        let head = m.server().respond(id, &fl(&[(":status", "200")]), false);
        let (mut off, mut back, mut end, mut b) = (0, Vec::new(), false, [0u8; 64]);
        for _ in 0..200 {
            if off < 5 {
                off += m.server().send_body(id, &b"hello"[off..], true).unwrap_or(0);
            }
            m.run(30);
            let now = m.now;
            let _ = m.c.take_events();
            if let Ok((k, fin)) = m.c.read_body(id, &mut b, now) {
                back.extend_from_slice(&b[..k]);
                end = fin;
            }
            if end {
                break;
            }
        }
        t.check(&format!("h3: an answer through a send buffer of 8 bytes (head {head:?}, {off} of 5 taken, {:?} read, end {end})", String::from_utf8_lossy(&back)), head.is_ok() && off == 5 && back == b"hello" && end);
    }
    // a head larger than a stream's send buffer can ever hold: refused for good (not Blocked,
    // which a caller would wait on) before the encoder changes (no section left waiting for an
    // acknowledgement), and the stream that was opened for it goes
    let mut small = Config::default();
    small.send_buffer = 300;
    let mut m = Net::new(h3::Conn::new(netpkt::quic::Conn::client(small, alloc::boxed::Box::new(netio::tls::Conn::quic_client(netio::tls::ClientConfig { alpn: alloc::vec![String::from("h3")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![n.p.ca.clone()]), "localhost") }, false)), saddr(), [9; 32], NOW0), h3::Config::default()), crate::tlst::pki(97));
    m.run(1000);
    let mut big = request("/1", "GET");
    big.push(f("x-big", &"v".repeat(400)));
    let before = (m.c.streams(), m.server().peer_inserts());
    let r = m.c.request(&big, true);
    m.run(20);
    t.check("h3: a head past any stream's room: refused (not Blocked), no request stream left, nothing inserted", matches!(r, Err(h3::H3Error::Fields(_))) && (m.c.streams(), m.server().peer_inserts()) == before);
    let mut pend = Vec::new();
    let ok = m.c.request(&request("/10", "GET"), true);
    let mut answered = false;
    for _ in 0..200 {
        m.run(5);
        serve_all(&mut m, &mut pend);
        if m.c.take_events().iter().any(|e| matches!(e, Event::Headers { .. })) {
            answered = true;
            break;
        }
    }
    let got = if answered { ok.ok().and_then(|id| read_all(&mut m, true, id)) } else { None };
    t.eq("h3: ... the next request answered", got, Some(pattern(10)));
    t.eq("h3: ... on the first stream: the refused one used none up (the peer's limit counts them)", ok, Ok(0));
    // an answer to HEAD: the server's core takes no content for it (its length alone)
    let hid = m.c.request(&request("/5", "HEAD"), true).unwrap_or(0);
    let gid = m.c.request(&request("/5", "GET"), true).unwrap_or(0);
    m.run(50);
    let head = fl(&[(":status", "200"), ("content-length", "5")]);
    let opened = (m.server().respond(hid, &head, false).is_ok(), m.server().respond(gid, &head, false).is_ok());
    let gave = (m.server().send_body(hid, b"hello", true), m.server().send_body(gid, b"hello", true));
    let ended = m.server().send_body(hid, &[], true);
    m.run(50);
    let ends = m.c.take_events().iter().filter(|e| matches!(e, Event::Headers { .. })).count();
    let bodies = (read_all(&mut m, true, hid), read_all(&mut m, true, gid));
    t.check(&format!("h3: an answer to HEAD takes no content, one to GET does ({gave:?}, ended {ended:?}, read {bodies:?})"), opened == (true, true) && matches!(gave, (Err(h3::H3Error::Fields(_)), Ok(5))) && ended == Ok(0) && ends == 2 && bodies == (Some(Vec::new()), Some(b"hello".to_vec())));
    // a POST of 1 MB, echoed
    let data = pattern(1_000_000);
    let id = n.c.request(&request("/echo", "POST"), false).unwrap_or(0);
    let mut off = 0;
    let mut echo = Vec::new();
    let mut echo_end = false;
    for _ in 0..5000 {
        if off < data.len() {
            off += n.c.send_body(id, &data[off..], true).unwrap_or(0);
        }
        n.run(2);
        serve_all(&mut n, &mut pending);
        let _ = n.c.take_events();
        let mut buf = alloc::vec![0u8; 65536];
        let now = n.now;
        let mut end = false;
        while let Ok((k, e)) = n.c.read_body(id, &mut buf, now) {
            echo.extend_from_slice(&buf[..k]);
            end = e;
            if e || k == 0 {
                break;
            }
        }
        if end {
            echo_end = true;
            break;
        }
    }
    t.check("h3: a POST of 1 MB, echoed to its end", echo == data && echo_end);
    h3_upload(t);
    // HEAD, an interim response, trailers
    let id = n.c.request(&request("/5000", "HEAD"), true).unwrap_or(0);
    let mut head_end = None;
    let interim_id = n.c.request(&request("/interim", "GET"), true).unwrap_or(0);
    let mut interim = false;
    let mut interim_final = None;
    let mut interim_end = false;
    let tr_id = n.c.request(&request("/trailers", "GET"), true).unwrap_or(0);
    let mut trailers = None;
    let (mut tr_body, mut tr_end) = (Vec::new(), false);
    for _ in 0..300 {
        n.run(5);
        serve_all(&mut n, &mut pending);
        for e in n.c.take_events() {
            match e {
                Event::Headers { stream, end, fields } if stream == id => head_end = Some((end, fields.iter().find(|x| x.name == b"content-length").map(|x| x.value.clone()))),
                Event::Informational { stream, fields } if stream == interim_id && interim_final.is_none() => interim = fields.iter().any(|x| x.value == b"103"),
                Event::Headers { stream, fields, .. } if stream == interim_id => interim_final = fields.iter().find(|x| x.name == b":status").map(|x| x.value.clone()),
                Event::Trailers { stream, fields } if stream == tr_id => trailers = Some(fields),
                _ => {}
            }
        }
        let mut buf = [0u8; 600];
        let now = n.now;
        while let Ok((k, end)) = n.c.read_body(tr_id, &mut buf, now) {
            tr_body.extend_from_slice(&buf[..k]);
            tr_end |= end;
            if k == 0 || end {
                break;
            }
        }
        // (the trailers are told by the read that comes to them)
        for e in n.c.take_events() {
            if let Event::Trailers { stream, fields } = e {
                if stream == tr_id {
                    trailers = Some(fields);
                }
            }
        }
        if let Ok((_, true)) = n.c.read_body(interim_id, &mut buf, now) {
            interim_end = true;
        }
        if head_end.is_some() && interim && interim_end && trailers.is_some() && tr_end {
            break;
        }
    }
    t.eq("h3: HEAD's answer ends with its head (content-length 5000, no body)", head_end, Some((true, Some(b"5000".to_vec()))));
    t.check("h3: an interim response (103), then the final one (200) to its end", interim && interim_final.as_deref() == Some(&b"200"[..]) && interim_end);
    t.check(&format!("h3: a body of 1000 bytes, then its trailers ({} bytes, end {tr_end}, {trailers:?})", tr_body.len()), tr_body == pattern(1000) && tr_end && trailers.as_ref().is_some_and(|t| t.iter().any(|x| x.name == b"x-checksum" && x.value == b"abc")));
    // 204 and 304: no content and no trailers (RFC 9110 15.3.5, 15.4.5): a server's core sends no head
    // of theirs that leaves the stream open, a client's refuses trailers after one; a 304's
    // content-length (of what it does not carry) is none of a body's
    for status in ["204", "304", "200"] {
        let ids = [0; 3].map(|_| n.c.request(&request("/0", "GET"), true).unwrap_or(u64::MAX));
        n.run(20);
        let _ = n.server().take_events();
        let head = if status == "304" { fl(&[(":status", status), ("content-length", "5000")]) } else { fl(&[(":status", status)]) };
        let open = n.server().respond(ids[0], &head, false).is_ok();
        let whole = n.server().respond(ids[1], &head, true).is_ok();
        // trailers behind the head all the same, by hand
        let mut b = headers_frame(&head);
        b.extend_from_slice(&headers_frame(&fl(&[("x-t", "1")])));
        let _ = n.server().q.write(ids[2], &b);
        let _ = n.server().q.finish(ids[2]);
        n.run(50);
        let ce = n.c.take_events();
        let ended = ce.iter().any(|e| matches!(e, Event::Headers { stream, end: true, .. } if *stream == ids[1]));
        let trailers = ce.iter().any(|e| matches!(e, Event::Trailers { stream, .. } if *stream == ids[2]));
        let reset = ce.iter().any(|e| matches!(e, Event::Reset { stream, code: h3::H3_MESSAGE_ERROR, .. } if *stream == ids[2]));
        let body = status == "200";
        t.check(&format!("h3: a {status}: a body may follow {open}, whole {whole} (ended {ended}); trailers after it {trailers}, the stream refused {reset}"), open == body && whole && ended && trailers == body && reset != body);
        for id in ids {
            n.c.release(id, h3::H3_REQUEST_CANCELLED);
            n.server().reset(id, h3::H3_REQUEST_CANCELLED);
        }
    }
    // the server's GOAWAY: no new requests
    n.server().goaway();
    n.run(50);
    let ce = n.c.take_events();
    t.check("h3: the server's GOAWAY reaches the client", ce.iter().any(|e| matches!(e, Event::GoAway { .. })));
    t.eq("h3: ... no new request after it", n.c.request(&request("/1", "GET"), true), Err(h3::H3Error::GoingAway));
    // a malformed request is refused before it goes
    t.check("h3: a request with a field in uppercase is refused", matches!(h3_client(&n.p).request(&fl(&[(":method", "GET"), (":scheme", "https"), (":authority", "x"), (":path", "/"), ("X-Upper", "1")]), true), Err(h3::H3Error::Fields(_))));
}

/// a raw QUIC client with ALPN h3 that writes what it is given, and the code the server closed with
fn raw(p: &crate::tlst::Pki, script: &dyn Fn(&mut netpkt::quic::Conn)) -> (Option<u64>, Vec<Event>) {
    let mut n = Net::new(quic_client(p, "h3"), crate::tlst::pki(97));
    n.p = crate::tlst::pki(97);
    n.run(1000);
    script(&mut n.c);
    n.run(500);
    let mut ce = n.c.take_events();
    let mut se = n.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
    // the server reads the bodies of the requests that came (their ends are checked then)
    let heads: Vec<u64> = se.iter().filter_map(|e| if let Event::Headers { stream, .. } = e { Some(*stream) } else { None }).collect();
    for id in heads {
        let mut buf = [0u8; 256];
        let now = n.now;
        if let Some(s) = n.s.as_mut() {
            for _ in 0..10 {
                match s.read_body(id, &mut buf, now) {
                    Ok((_, false)) => {}
                    _ => break,
                }
            }
            se.extend(s.take_events());
        }
    }
    // a connection error the body reads found goes to the client now: its code with the rest
    n.run(200);
    ce.extend(n.c.take_events());
    se.extend(n.s.as_mut().map(|s| s.take_events()).unwrap_or_default());
    let code = ce.iter().find_map(|e| if let netpkt::quic::Event::Closed { code, by_peer: true, .. } = e { Some(*code) } else { None });
    (code, se)
}

fn control(c: &mut netpkt::quic::Conn, settings: &[u8]) -> u64 {
    let id = c.open(false).unwrap_or(0);
    let mut b = alloc::vec![0x00, 0x04, settings.len() as u8];
    b.extend_from_slice(settings);
    let _ = c.write(id, &b);
    id
}

/// an integer with an n-bit prefix after the bits `first` (RFC 7541 5.1)
fn put_prefixed(out: &mut Vec<u8>, first: u8, n: u32, v: u64) {
    let max = (1u64 << n) - 1;
    if v < max {
        out.push(first | v as u8);
        return;
    }
    out.push(first | max as u8);
    let mut rest = v - max;
    while rest >= 128 {
        out.push((rest % 128) as u8 | 0x80);
        rest /= 128;
    }
    out.push(rest as u8);
}

/// a field section of a request as a HEADERS frame (QPACK's static table only)
fn headers_frame(fields: &[Field]) -> Vec<u8> {
    let mut block = Vec::new();
    Encoder::new(0).encode(0, fields, &mut block);
    let mut out = alloc::vec![0x01];
    netpkt::quic::put_varint(&mut out, block.len() as u64);
    out.extend_from_slice(&block);
    out
}

fn h3_refusals(t: &mut T) {
    let p = crate::tlst::pki(97);
    // a frame cut short by a clean end of its stream: a connection error (RFC 9114 7.1)
    let (code, _) = raw(&p, &|c| {
        control(c, &[]);
        let id = c.open(true).unwrap_or(0);
        let _ = c.write(id, &[0x01, 0x0a, 0x00, 0x00, 0x00]);
        let _ = c.finish(id);
    });
    t.eq("h3: a HEADERS frame cut short by the stream's FIN is H3_FRAME_ERROR (the connection)", code, Some(h3::H3_FRAME_ERROR));
    // DATA, then a frame a request stream must not carry: the read that ends the DATA finds it,
    // and gives an error, not the DATA's bytes
    {
        let mut n = Net::new(quic_client(&p, "h3"), crate::tlst::pki(97));
        n.p = crate::tlst::pki(97);
        n.run(1000);
        control(&mut n.c, &[]);
        let id = n.c.open(true).unwrap_or(0);
        let mut b = headers_frame(&request("/echo", "POST"));
        b.extend_from_slice(&[0x00, 0x05]);
        b.extend_from_slice(b"hello");
        b.extend_from_slice(&[0x04, 0x00]);
        let _ = n.c.write(id, &b);
        n.run(500);
        // the server has the request's head first, then the read finds the SETTINGS behind the
        // DATA: H3Error::Closed, the connection closed with H3_FRAME_UNEXPECTED
        let se = n.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
        let head = se.iter().any(|e| matches!(e, Event::Headers { stream, .. } if *stream == id));
        let (now, mut buf) = (n.now, [0u8; 256]);
        let r = n.s.as_mut().map(|s| s.read_body(id, &mut buf, now));
        n.run(200);
        let closed = n.c.take_events().iter().find_map(|e| if let netpkt::quic::Event::Closed { code, by_peer: true, .. } = e { Some(*code) } else { None });
        t.check(&format!("h3: DATA followed by SETTINGS on a request stream: the read gives Closed, not the DATA, and H3_FRAME_UNEXPECTED ({r:?}, {closed:?})"), head && matches!(r, Some(Err(h3::H3Error::Closed))) && closed == Some(h3::H3_FRAME_UNEXPECTED));
    }
    // a DATA frame of 10 bytes with 5 in it and the stream's end: the read that finds it gives an error, not
    // the 5 bytes (the program would have taken a part of a body for good)
    {
        let mut n = Net::new(quic_client(&p, "h3"), crate::tlst::pki(97));
        n.p = crate::tlst::pki(97);
        n.run(1000);
        control(&mut n.c, &[]);
        let id = n.c.open(true).unwrap_or(0);
        let mut b = headers_frame(&request("/echo", "POST"));
        b.extend_from_slice(&[0x00, 0x0a]);
        b.extend_from_slice(b"hello");
        let _ = n.c.write(id, &b);
        let _ = n.c.finish(id);
        n.run(500);
        let (now, mut buf) = (n.now, [0u8; 256]);
        let r = n.s.as_mut().map(|s| s.read_body(id, &mut buf, now));
        n.run(200);
        let closed = n.c.take_events().iter().find_map(|e| if let netpkt::quic::Event::Closed { code, by_peer: true, .. } = e { Some(*code) } else { None });
        t.check(&format!("h3: a DATA frame cut short by its stream's end: the first read is an error, the connection closed with H3_FRAME_ERROR ({r:?}, {closed:?})"), matches!(r, Some(Err(_))) && closed == Some(h3::H3_FRAME_ERROR));
    }
    // a field of 32 KiB of backslashes, Huffman-coded (19 bits each: about 76 KiB encoded):
    // within the field list's limit of 64 KiB decoded, so the HEADERS frame is read whole and
    // the request taken, not reset for its encoded size
    let (code, se) = raw(&p, &|c| {
        control(c, &[]);
        let id = c.open(true).unwrap_or(0);
        let mut section = Vec::new();
        Encoder::new(0).encode(0, &request("/big-field", "GET"), &mut section);
        // Literal Field Line with Literal Name (RFC 9204 4.5.6): "x-big", its value Huffman-coded
        section.push(0x20 | 5);
        section.extend_from_slice(b"x-big");
        let mut value = Vec::new();
        netpkt::hpack::huffman_encode(&[b'\\'; 32 * 1024], &mut value);
        put_prefixed(&mut section, 0x80, 7, value.len() as u64);
        section.extend_from_slice(&value);
        let mut b = alloc::vec![0x01];
        netpkt::quic::put_varint(&mut b, section.len() as u64);
        b.extend_from_slice(&section);
        let _ = c.write(id, &b);
        let _ = c.finish(id);
    });
    let big = se.iter().find_map(|e| if let Event::Headers { fields, .. } = e { fields.iter().find(|f| f.name == b"x-big").map(|f| f.value.len()) } else { None });
    t.check(&format!("h3: a HEADERS frame past the field list's limit encoded but within it decoded (32 KiB of backslashes Huffman-coded) is read ({big:?}, {code:?})"), big == Some(32 * 1024) && code.is_none());
    // a peer that allows no QPACK decoder stream of ours (2 unidirectional streams: control and
    // encoder): the Section Acknowledgments its requests' sections ask for wait in the decoder
    // and count toward the backlog -- past it H3_EXCESSIVE_LOAD (a limit of 8 bytes here); under
    // the usual limit the connection lives
    for limit in [8usize, 256 * 1024] {
        let mut qc = Config::default();
        qc.max_streams_uni = 2;
        let cfg = netio::tls::ClientConfig { alpn: alloc::vec![String::from("h3")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
        let q = netpkt::quic::Conn::client(qc, alloc::boxed::Box::new(netio::tls::Conn::quic_client(cfg, false)), saddr(), [7; 32], NOW0);
        let mut n = Net::new(h3::Conn::new(q, h3::Config::default()), crate::tlst::pki(97));
        n.p = crate::tlst::pki(97);
        n.run(1000);
        if let Some(s) = n.s.as_mut() {
            s.test_backlog_limit(limit);
        }
        for i in 0..12 {
            let mut f = request(&format!("/{}", i), "GET");
            f.push(Field::new(b"x-repeated", b"the same value each time"));
            let _ = n.c.request(&f, true);
            n.run(50);
        }
        n.run(300);
        let closed = n.c.take_events().iter().find_map(|e| if let Event::Closed { code, by_peer: true, .. } = e { Some(*code) } else { None });
        if limit == 8 {
            t.check(&format!("h3: QPACK acknowledgements held for a decoder stream the peer allows not count toward the backlog: past it H3_EXCESSIVE_LOAD ({closed:?})"), closed == Some(h3::H3_EXCESSIVE_LOAD));
        } else {
            t.check(&format!("h3: ... under the usual limit the connection lives ({closed:?})"), closed.is_none());
        }
    }
    // an unknown frame of 20 KB on the control stream after SETTINGS: dropped as it comes, the
    // GOAWAY behind it read
    let (code, se) = raw(&p, &|c| {
        let ctl = control(c, &[]);
        let mut b = alloc::vec![0x21];
        netpkt::quic::put_varint(&mut b, 20_000);
        b.extend(core::iter::repeat_n(0u8, 20_000));
        b.extend_from_slice(&[0x07, 0x01, 0x00]);
        let _ = c.write(ctl, &b);
    });
    let goaway = se.iter().any(|e| matches!(e, Event::GoAway { id: 0 }));
    t.eq("h3: an unknown control frame of 20 KB after SETTINGS is skipped, the GOAWAY after it read", (code, goaway), (None, true));
    // a control stream that does not begin with SETTINGS is known by the first frame's type: one longer
    // than any control frame may be, one that has not come whole
    let mut gib = alloc::vec![0x00, 0x07];
    netpkt::quic::put_varint(&mut gib, 1 << 30);
    for (what, b) in [("a GOAWAY of 1 GiB", &gib[..]), ("a GOAWAY of 5 bytes none of which came", &[0x00, 0x07, 0x05][..]), ("a reserved frame", &[0x00, 0x21, 0x05][..])] {
        let (code, _) = raw(&p, &|c| {
            let id = c.open(false).unwrap_or(0);
            let _ = c.write(id, b);
        });
        t.eq(&format!("h3: {what} first on the control stream is H3_MISSING_SETTINGS"), code, Some(h3::H3_MISSING_SETTINGS));
    }
    // MAX_PUSH_ID: one push ID, never lower
    let (code, _) = raw(&p, &|c| {
        let ctl = control(c, &[]);
        let _ = c.write(ctl, &[0x0d, 0x00]);
    });
    t.eq("h3: an empty MAX_PUSH_ID is H3_FRAME_ERROR", code, Some(h3::H3_FRAME_ERROR));
    let (code, _) = raw(&p, &|c| {
        let ctl = control(c, &[]);
        let _ = c.write(ctl, &[0x0d, 0x01, 0x05, 0x0d, 0x01, 0x02]);
    });
    t.eq("h3: a MAX_PUSH_ID lower than before is H3_ID_ERROR", code, Some(h3::H3_ID_ERROR));
    // a request head finished only after its time ran out, before the server's timer ran: the
    // bytes that finish it find it late (reset, H3_REQUEST_INCOMPLETE), no request handed on
    let mut n = Net::new(quic_client(&p, "h3"), crate::tlst::pki(97));
    n.p = crate::tlst::pki(97);
    n.run(1000);
    if let Some(s) = n.s.as_mut() {
        s.set_head_timeout(Some(500_000));
        let _ = s.take_events();
    }
    // datagrams both ways at this time, no timer run
    let pump = |n: &mut Net<netpkt::quic::Conn>| {
        let mut buf = alloc::vec![0u8; 1500];
        // every send of both sides counted (a side that sends without end at one time ends it)
        let mut spins = 0u32;
        for _ in 0..50 {
            let mut moved = false;
            while let Some((k, _)) = n.c.send(&mut buf, n.now) {
                if spun(&mut spins) {
                    return;
                }
                moved = true;
                let mut d = buf[..k].to_vec();
                if let Some(s) = n.s.as_mut() {
                    s.recv(&mut d, caddr(), n.now);
                }
            }
            if let Some(s) = n.s.as_mut() {
                while let Some((k, _)) = s.send(&mut buf, n.now) {
                    if spun(&mut spins) {
                        return;
                    }
                    moved = true;
                    let mut d = buf[..k].to_vec();
                    n.c.recv(&mut d, saddr(), n.now);
                }
            }
            if !moved {
                break;
            }
        }
    };
    control(&mut n.c, &[]);
    let late_id = n.c.open(true).unwrap_or(0);
    let whole = headers_frame(&request("/late", "GET"));
    let _ = n.c.write(late_id, &whole[..whole.len() / 2]);
    pump(&mut n);
    n.now += 600_000;
    let _ = n.c.write(late_id, &whole[whole.len() / 2..]);
    pump(&mut n);
    let se = n.s.as_mut().map(|s| s.take_events()).unwrap_or_default();
    let handed = se.iter().any(|e| matches!(e, Event::Headers { stream, .. } if *stream == late_id));
    let reset = se.iter().any(|e| matches!(e, Event::Reset { stream, code: h3::H3_REQUEST_INCOMPLETE, .. } if *stream == late_id));
    t.check(&format!("h3: a request head finished after its time, before the timer ran: reset, not handed on (handed {handed}, reset {reset})"), !handed && reset);
    // CANCEL_PUSH: one push ID and nothing more (else H3_FRAME_ERROR); any ID is past the limit
    // of a connection that allowed no push (H3_ID_ERROR)
    let (code, _) = raw(&p, &|c| {
        let ctl = control(c, &[]);
        let _ = c.write(ctl, &[0x03, 0x00]);
    });
    t.eq("h3: an empty CANCEL_PUSH is H3_FRAME_ERROR", code, Some(h3::H3_FRAME_ERROR));
    let (code, _) = raw(&p, &|c| {
        let ctl = control(c, &[]);
        let _ = c.write(ctl, &[0x03, 0x02, 0x00, 0x00]);
    });
    t.eq("h3: a CANCEL_PUSH with a byte after its ID is H3_FRAME_ERROR", code, Some(h3::H3_FRAME_ERROR));
    let (code, _) = raw(&p, &|c| {
        let ctl = control(c, &[]);
        let _ = c.write(ctl, &[0x03, 0x01, 0x00]);
    });
    t.eq("h3: a CANCEL_PUSH of a push never allowed is H3_ID_ERROR", code, Some(h3::H3_ID_ERROR));
    // an unknown frame of 100 KB before the HEADERS (padding, RFC 9114 7.2.8): dropped as it comes
    let (code, se) = raw(&p, &|c| {
        control(c, &[]);
        let id = c.open(true).unwrap_or(0);
        let mut b = alloc::vec![0x21];
        netpkt::quic::put_varint(&mut b, 100_000);
        b.extend(core::iter::repeat_n(0u8, 100_000));
        b.extend(headers_frame(&request("/1", "GET")));
        let _ = c.write(id, &b);
        let _ = c.finish(id);
    });
    t.check("h3: an unknown frame of 100 KB before the head is skipped, the request taken", code.is_none() && se.iter().any(|e| matches!(e, Event::Headers { .. })));
    let (code, _) = raw(&p, &|c| {
        control(c, &[]);
        let id = c.open(true).unwrap_or(0);
        let _ = c.write(id, &[0x00, 0x02, b'h', b'i']);
    });
    t.eq("h3: DATA before HEADERS is H3_FRAME_UNEXPECTED", code, Some(h3::H3_FRAME_UNEXPECTED));
    let (code, _) = raw(&p, &|c| {
        let id = c.open(false).unwrap_or(0);
        let _ = c.write(id, &[0x00, 0x07, 0x01, 0x00]);
    });
    t.eq("h3: a control stream that does not begin with SETTINGS is H3_MISSING_SETTINGS", code, Some(h3::H3_MISSING_SETTINGS));
    let (code, _) = raw(&p, &|c| {
        control(c, &[]);
        control(c, &[]);
    });
    t.eq("h3: a second control stream is H3_STREAM_CREATION_ERROR", code, Some(h3::H3_STREAM_CREATION_ERROR));
    let (code, _) = raw(&p, &|c| {
        control(c, &[0x04, 0x01]);
    });
    t.eq("h3: a setting of HTTP/2 is H3_SETTINGS_ERROR", code, Some(h3::H3_SETTINGS_ERROR));
    let (code, _) = raw(&p, &|c| {
        control(c, &[0x06, 0x01, 0x06, 0x02]);
    });
    t.eq("h3: a setting twice is H3_SETTINGS_ERROR", code, Some(h3::H3_SETTINGS_ERROR));
    let (code, _) = raw(&p, &|c| {
        let id = control(c, &[]);
        let _ = c.finish(id);
    });
    t.eq("h3: a control stream that ends is H3_CLOSED_CRITICAL_STREAM", code, Some(h3::H3_CLOSED_CRITICAL_STREAM));
    // its end within a frame: the frame cut short (RFC 9114 7.1), an unknown one being skipped too
    let (code, _) = raw(&p, &|c| {
        let id = control(c, &[]);
        let mut b = alloc::vec![0x21];
        netpkt::quic::put_varint(&mut b, 20_000);
        b.extend(core::iter::repeat_n(0u8, 100));
        let _ = c.write(id, &b);
        let _ = c.finish(id);
    });
    t.eq("h3: the control stream's end within an unknown frame being skipped is H3_FRAME_ERROR", code, Some(h3::H3_FRAME_ERROR));
    let (code, _) = raw(&p, &|c| {
        let id = control(c, &[]);
        let _ = c.write(id, &[0x07, 0x02, 0x00]);
        let _ = c.finish(id);
    });
    t.eq("h3: the control stream's end within a GOAWAY is H3_FRAME_ERROR", code, Some(h3::H3_FRAME_ERROR));
    let mut enc0 = Encoder::new(0);
    let mut good = Vec::new();
    enc0.encode(0, &fl(&[(":method", "GET"), (":scheme", "https"), (":authority", "x"), (":path", "/")]), &mut good);
    let (code, _) = raw(&p, &|c| {
        control(c, &[]);
        let id = c.open(true).unwrap_or(0);
        // a request's HEADERS, then a PING frame of HTTP/2
        let mut b = alloc::vec![0x01, good.len() as u8];
        b.extend_from_slice(&good);
        b.extend_from_slice(&[0x06, 0x00]);
        let _ = c.write(id, &b);
    });
    t.eq("h3: a frame type of HTTP/2 is H3_FRAME_UNEXPECTED", code, Some(h3::H3_FRAME_UNEXPECTED));
    // stream errors: the connection lives, the stream is reset
    let mut enc = Encoder::new(0);
    let mut hb = Vec::new();
    enc.encode(0, &fl(&[(":method", "POST"), (":scheme", "https"), (":authority", "x"), (":path", "/"), ("content-length", "10")]), &mut hb);
    let (code, se) = raw(&p, &|c| {
        control(c, &[]);
        let id = c.open(true).unwrap_or(0);
        let mut b = alloc::vec![0x01, hb.len() as u8];
        b.extend_from_slice(&hb);
        b.extend_from_slice(&[0x00, 0x03, b'a', b'b', b'c']);
        let _ = c.write(id, &b);
        let _ = c.finish(id);
    });
    t.check("h3: content-length against fewer bytes: the stream reset with H3_MESSAGE_ERROR, the connection lives", code.is_none() && se.iter().any(|e| matches!(e, Event::Reset { code: h3::H3_MESSAGE_ERROR, .. })));
    let mut hb = Vec::new();
    enc.encode(0, &fl(&[(":method", "GET"), (":scheme", "https"), (":authority", "x"), (":path", "/"), ("X-Upper", "1")]), &mut hb);
    let (code, se) = raw(&p, &|c| {
        control(c, &[]);
        let id = c.open(true).unwrap_or(0);
        let mut b = alloc::vec![0x01, hb.len() as u8];
        b.extend_from_slice(&hb);
        let _ = c.write(id, &b);
        let _ = c.finish(id);
    });
    t.check("h3: a field name in uppercase: the stream reset with H3_MESSAGE_ERROR", code.is_none() && se.iter().any(|e| matches!(e, Event::Reset { code: h3::H3_MESSAGE_ERROR, .. })));
    let (code, _) = raw(&p, &|c| {
        control(c, &[]);
        let id = c.open(false).unwrap_or(0);
        // a QPACK encoder stream that inserts more than the table takes
        let _ = c.write(id, &[0x02, 0x3f, 0xe2, 0x1f]);
    });
    t.eq("h3: an encoder stream past our table is QPACK_ENCODER_STREAM_ERROR", code, Some(qpack::QPACK_ENCODER_STREAM_ERROR));
}

// ------------------------------------------------------------------ netio over UDP

/// the routes of the HTTP/3 tests and of --h3-serve: /N (N bytes of a pattern), /echo, /empty
/// (204), /stream (64 x 16 KiB, Body::Stream)
pub(crate) fn handler(r: &netio::http::Request) -> netio::http::Response {
    use netio::http::{Body, Headers, Response};
    if let Some(a) = crate::h2t::odd_answer(r) {
        return a;
    }
    match r.path() {
        "/echo" => Response { status: 200, headers: Headers::new(), body: Body::Bytes(r.body.clone()) },
        "/empty" => Response::new(204),
        // a 304 with the length a 200 would have (RFC 9110 8.6)
        "/same" => {
            let mut h = Headers::new();
            h.set("Content-Length", "123");
            Response { status: 304, headers: h, body: Body::Empty }
        }
        // a handler that gives a 204 a body: none goes
        "/nocontent" => Response { status: 204, headers: Headers::new(), body: Body::Bytes(b"oops!".to_vec()) },
        "/stream" => {
            let mut left = 64;
            Response { status: 200, headers: Headers::new(), body: Body::Stream { len: None, next: alloc::boxed::Box::new(move |out| {
                out.extend_from_slice(&pattern(16 * 1024));
                left -= 1;
                left > 0
            }) } }
        }
        p => match p.trim_start_matches('/').parse::<usize>() {
            Ok(n) => Response { status: 200, headers: Headers::new(), body: Body::Bytes(pattern(n)) },
            Err(_) => Response::text(404, "no such path"),
        },
    }
}

fn h3_server(p: &crate::tlst::Pki, port: u16) -> Option<netio::h3::H3Server> {
    use plat::net::{IpAddr, SocketAddr};
    let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
    scfg.tickets = Some(Arc::new(netio::tls::Tickets::new()));
    scfg.early_data = 1;
    let cfg = netio::server::ServerConfig { max_body: 4 << 20, ..netio::server::ServerConfig::default() };
    netio::h3::H3Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), scfg, cfg, Arc::new(handler), netio::quic::Options::default()).ok()
}

fn get(c: &netio::h3::H3Client, method: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let h = netio::http::Headers::new();
    let fields = netio::h2::request_fields(method, "https", "localhost", path, &h);
    let deadline = Some(plat::time_us() + 30_000_000);
    let id = c.open(&fields, body, deadline).map_err(|e| format!("open: {}", e.0))?;
    // the stream goes whatever came (an error of head or body too)
    let r = (|| {
        let (status, _) = c.head(id, deadline).map_err(|e| format!("head: {}", e.0))?;
        let mut out = Vec::new();
        c.body(id, 64 << 20, deadline, &mut |b| {
            out.extend_from_slice(b);
            true
        })
        .map_err(|e| format!("body: {}", e))?;
        Ok((status, out))
    })();
    c.finish(id);
    r
}

/// a round of checks that keep to time limits, run again until all of it held, `n` times at most; the last
/// one's result. A busy computer can miss a limit in one round (it takes more for a setup than the client
/// lets pass); what is wrong in the client is wrong in every round
fn rounds<R>(what: &str, n: usize, mut round: impl FnMut() -> R, held: impl Fn(&R) -> bool) -> R {
    let mut r = round();
    for i in 1..n {
        if held(&r) {
            break;
        }
        plat::write_stdout(format!("  h3: {what}: round {i} missed a time limit, once more\n").as_bytes());
        r = round();
    }
    r
}

fn netio_part(t: &mut T) {
    let p = crate::tlst::pki(98);
    // (on a port TCP has free too: a check below listens there. Windows keeps whole ranges from TCP or from
    // UDP alone, so the number UDP is given may be none TCP can have)
    let started = (0..8).find_map(|_| {
        let port = crate::dnst::bind_same_port(plat::net::SocketAddr::new(plat::net::IpAddr::LOCALHOST_V4, 0))?.0.local_addr().ok()?.port;
        h3_server(&p, port)
    });
    let Some(mut srv) = started else { return t.check("h3 netio: the server", false) };
    let addr = srv.local_addr();
    let tls = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let c = match netio::h3::H3Client::connect(&addr, tls, netio::quic::Options::default()) {
        Ok(c) => c,
        Err(e) => return t.check(&format!("h3 netio: connect ({})", e), false),
    };
    let r = get(&c, "GET", "/3000000", &[]);
    t.check("h3 netio: GET of 3 MB", r.as_ref().is_ok_and(|(s, b)| *s == 200 && *b == pattern(3_000_000)));
    let up = pattern(1_500_000);
    let r = get(&c, "POST", "/echo", &up);
    t.check("h3 netio: POST of 1.5 MB, echoed", r.as_ref().is_ok_and(|(s, b)| *s == 200 && *b == up));
    t.check("h3 netio: a streamed answer (Body::Stream)", get(&c, "GET", "/stream", &[]).is_ok_and(|(s, b)| s == 200 && b.len() == 64 * 16 * 1024));
    t.eq("h3 netio: a handler's 103 or 600 as its final answer is a 500 (an empty one, bytes, a stream)", ["/as103", "/as600", "/as600stream"].map(|p| get(&c, "GET", p, &[])), [(); 3].map(|_| Ok((500, Vec::new()))));
    t.check("h3 netio: HEAD", get(&c, "HEAD", "/5000", &[]).is_ok_and(|(s, b)| s == 200 && b.is_empty()));
    t.check("h3 netio: 204", get(&c, "GET", "/empty", &[]).is_ok_and(|(s, b)| s == 204 && b.is_empty()));
    let big = pattern(5 << 20);
    t.check("h3 netio: a body past max_body is 413", get(&c, "POST", "/echo", &big).is_ok_and(|(s, _)| s == 413));
    // 40 requests from 4 threads on the connection
    let ok = Arc::new(plat::sync::Mutex::new(0usize));
    let mut th = Vec::new();
    for k in 0..4 {
        let (c, ok) = (c.clone(), ok.clone());
        th.push(plat::thread_spawn(
            256 * 1024,
            alloc::boxed::Box::new(move || {
                for i in 0..10 {
                    let n = 100 * (k * 10 + i + 1);
                    if get(&c, "GET", &format!("/{}", n), &[]).is_ok_and(|(s, b)| s == 200 && b == pattern(n)) {
                        *ok.lock() += 1;
                    }
                }
            }),
        ));
    }
    for t in th.into_iter().flatten() {
        t.join();
    }
    t.eq("h3 netio: 40 requests from 4 threads on one connection", *ok.lock(), 40);
    t.check("h3 netio: the connection still takes requests", c.usable());
    t.eq("h3 netio: a handler's 204 with a body: 204 without it", get(&c, "GET", "/nocontent", &[]), Ok((204, Vec::new())));
    let same = c.open(&netio::h2::request_fields("GET", "https", "localhost", "/same", &netio::http::Headers::new()), &[], None).ok().and_then(|id| {
        let h = c.head(id, None).ok().map(|(s, h)| (s, h.get("content-length").map(String::from)));
        c.finish(id);
        h
    });
    t.eq("h3 netio: a handler's 304 keeps its content-length", same, Some((304, Some(String::from("123")))));
    // write_ms 0: no limit on a write, as over TCP
    {
        use plat::net::{IpAddr, SocketAddr};
        let free = netio::server::ServerConfig { write_ms: 0, ..netio::server::ServerConfig::default() };
        let r = netio::h3::H3Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), netio::tls::ServerConfig::new(p.server.clone()), free, Arc::new(handler), netio::quic::Options::default()).ok().and_then(|mut s| {
            let tls = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
            let r = netio::h3::H3Client::connect(&s.local_addr(), tls, netio::quic::Options::default()).ok().map(|c| (get(&c, "GET", "/0", &[]), get(&c, "GET", "/300000", &[]).map(|(s, b)| (s, b.len()))));
            s.stop();
            r
        });
        t.eq("h3 netio: write_ms 0: an empty answer and 300 KB", r, Some((Ok((200, Vec::new())), Ok((200, 300_000)))));
    }
    // max_requests 1, two requests on the connection at once: the first answered, the second
    // refused (H3_REQUEST_REJECTED: it may go again), no handler for it
    {
        use plat::net::{IpAddr, SocketAddr};
        let cfg = netio::server::ServerConfig { max_requests: 1, ..netio::server::ServerConfig::default() };
        let scfg = netio::tls::ServerConfig::new(p.server.clone());
        let gate = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let g2 = gate.clone();
        let entered = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let e2 = entered.clone();
        let others = Arc::new(core::sync::atomic::AtomicU32::new(0));
        let o2 = others.clone();
        let gated: netio::server::Handler = Arc::new(move |r: &netio::http::Request| {
            if r.path() != "/gate" {
                o2.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
                return handler(r);
            }
            e2.store(true, core::sync::atomic::Ordering::SeqCst);
            let start = plat::time_us();
            while !g2.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - start < 5_000_000 {
                plat::sleep_ms(2);
            }
            netio::http::Response::text(200, "through")
        });
        match netio::h3::H3Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, cfg, gated, netio::quic::Options::default()) {
            Ok(mut one) => {
                let tls1 = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
                match netio::h3::H3Client::connect(&one.local_addr(), tls1, netio::quic::Options::default()) {
                    Ok(c1) => {
                        // the second request goes once the first's handler runs (within 5 s), which
                        // waits for the gate, opened once the second is open (an error too): that
                        // one comes before the first answer and its GOAWAY; the handler waits 5 s
                        // at most
                        let slow = netio::h2::request_fields("GET", "https", "localhost", "/gate", &netio::http::Headers::new());
                        let rq = netio::h2::request_fields("GET", "https", "localhost", "/10", &netio::http::Headers::new());
                        let a = c1.open(&slow, &[], None);
                        let t0 = plat::time_us();
                        while a.is_ok() && !entered.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 5_000_000 {
                            plat::sleep_ms(2);
                        }
                        let running = entered.load(core::sync::atomic::Ordering::SeqCst);
                        let b = c1.open(&rq, &[], None);
                        // ... and waits at the server (its GOAWAY alone would refuse one still on its
                        // way, whatever the server does with one it has)
                        let t0 = plat::time_us();
                        while b.is_ok() && one.test_waiting().0 == 0 && plat::time_us() - t0 < 3_000_000 {
                            plat::sleep_ms(2);
                        }
                        let queued = one.test_waiting().0;
                        gate.store(true, core::sync::atomic::Ordering::SeqCst);
                        let ha = a.as_ref().ok().map(|id| c1.head(*id, None).map(|(s, _)| s));
                        let hb = b.as_ref().ok().map(|id| c1.head(*id, None).map(|(s, _)| s));
                        // the refusal of the stream (HttpError::Bad), not the connection's end
                        // and its handler not called
                        let called = others.load(core::sync::atomic::Ordering::SeqCst);
                        t.check(&format!("h3 netio: max_requests 1: the first of two answered, the second refused to go again, its handler not called ({called}; the first's running before {running}, the second waiting {queued})"), running && queued == 1 && matches!(ha, Some(Ok(200))) && matches!(hb, Some(Err((netio::client::HttpError::Bad, true)))) && called == 0);
                    }
                    Err(e) => t.check(&format!("h3 netio: a client of the max_requests server ({})", e), false),
                }
                one.stop();
            }
            Err(e) => t.check(&format!("h3 netio: the max_requests server ({})", e), false),
        }
    }
    // a 204 with trailers in the same packet is no answer (the head alone would pass: nobody reads on after
    // a 204); one that ends with its head is
    for (what, trailers, want) in [("with trailers", true, None), ("alone", false, Some(204))] {
        use plat::net::{IpAddr, SocketAddr};
        let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
        scfg.alpn = alloc::vec![String::from("h3")];
        let Ok(raw_srv) = netio::quic::Server::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, netio::quic::Options::default()) else {
            t.check("h3 netio: the server of the 204", false);
            break;
        };
        let at = raw_srv.local_addr();
        let th = plat::thread_spawn(
            256 * 1024,
            alloc::boxed::Box::new(move || {
                let Some(conn) = raw_srv.accept(5000) else { return };
                let _ = conn.wait_connected();
                while let Ok(id) = conn.accept_stream() {
                    if id % 4 == 0 {
                        let mut b = headers_frame(&fl(&[(":status", "204")]));
                        if trailers {
                            b.extend(headers_frame(&fl(&[("x-sum", "1")])));
                        }
                        let _ = conn.write_all(id, &b);
                        let _ = conn.finish(id);
                        conn.wait_closed();
                        return;
                    }
                }
            }),
        );
        let tls3 = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        match netio::h3::H3Client::connect(&at, tls3, netio::quic::Options::default()) {
            Ok(c3) => {
                let rq = netio::h2::request_fields("GET", "https", "localhost", "/", &netio::http::Headers::new());
                let deadline = Some(plat::time_us() + 5_000_000);
                let opened = c3.open(&rq, &[], deadline);
                let ok = opened.is_ok();
                let r = opened.and_then(|id| {
                    // (all of the answer is there before it is asked for)
                    let t0 = plat::time_us();
                    while c3.test_answers() == 0 && plat::time_us() - t0 < 3_000_000 {
                        plat::sleep_ms(2);
                    }
                    plat::sleep_ms(50);
                    let h = c3.head(id, deadline).map(|(s, _)| s);
                    c3.finish(id);
                    h
                });
                // (the malformed message itself, not a timeout nor a request that did not go)
                let right = match want {
                    Some(s) => r.as_ref().ok() == Some(&s),
                    None => matches!(&r, Err((netio::client::HttpError::Bad, false))),
                };
                t.check(&format!("h3 netio: a 204 {what}: opened {ok}, {:?}", r.as_ref().map_err(|e| format!("{}", e.0))), ok && right);
            }
            Err(e) => t.check(&format!("h3 netio: a client of the 204's server ({e})"), false),
        }
        if let Some(th) = th {
            th.join();
        }
    }
    // a server of one connection: its client goes while the handler runs, so the place is free but the worker
    // is not: the next client is turned away and no second thread runs; with the handler done the one after
    // it is served
    {
        use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
        use plat::net::{IpAddr, SocketAddr};
        let (entered, release) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (e2, r2) = (entered.clone(), release.clone());
        let slow: netio::server::Handler = Arc::new(move |r: &netio::http::Request| {
            if r.path() == "/slow" {
                e2.store(true, SeqCst);
                let t0 = plat::time_us();
                while !r2.load(SeqCst) && plat::time_us() - t0 < 15_000_000 {
                    plat::sleep_ms(2);
                }
            }
            netio::http::Response::text(200, "ok")
        });
        let mut o = netio::quic::Options::default();
        o.max_conns = 1;
        match netio::h3::H3Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), netio::tls::ServerConfig::new(p.server.clone()), netio::server::ServerConfig::default(), slow, o) {
            Ok(mut ws) => {
                let connect = || {
                    let mut o = netio::quic::Options::default();
                    o.connect_ms = 3000;
                    netio::h3::H3Client::connect(&ws.local_addr(), netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost"), o)
                };
                let until = |f: &dyn Fn() -> bool| {
                    let t0 = plat::time_us();
                    while !f() && plat::time_us() - t0 < 5_000_000 {
                        plat::sleep_ms(5);
                    }
                    f()
                };
                let rq = netio::h2::request_fields("GET", "https", "localhost", "/slow", &netio::http::Headers::new());
                let first = connect().is_ok_and(|c| c.open(&rq, &[], None).is_ok() && until(&|| entered.load(SeqCst)));
                // (its client is gone, and its place in the table)
                let free = until(&|| ws.connections() == 0);
                let turned: Vec<bool> = (0..3).map(|_| connect().map_err(|e| format!("{e}")).and_then(|c| get(&c, "GET", "/a", &[])).is_err() && until(&|| ws.connections() == 0)).collect();
                let running = ws.test_waiting().1;
                release.store(true, SeqCst);
                until(&|| ws.test_waiting().1 == 0);
                let after = connect().map_err(|e| format!("{e}")).and_then(|c| get(&c, "GET", "/a", &[]));
                ws.stop();
                t.check(&format!("h3 netio: a worker whose client went counts until its handler is done ({first}, the place free {free}): the next clients turned away {turned:?}, {running} worker, then {after:?}"), first && free && turned == [true; 3] && running == 1 && after.as_ref().is_ok_and(|a| a.0 == 200));
            }
            Err(e) => t.check(&format!("h3 netio: the server of one connection ({e})"), false),
        }
    }
    // a request without a body, reset while its client's identity is looked up (the worker has it already): no
    // handler for it, the connection's next one is answered
    {
        use core::sync::atomic::{AtomicBool, Ordering::SeqCst};
        use plat::net::{IpAddr, SocketAddr};
        let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
        scfg.client_auth = Some(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]));
        let (asked, release) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (a2, r2) = (asked.clone(), release.clone());
        let identify: netio::h3::Identify = Arc::new(move |_| {
            a2.store(true, SeqCst);
            let t0 = plat::time_us();
            while !r2.load(SeqCst) && plat::time_us() - t0 < 10_000_000 {
                plat::sleep_ms(2);
            }
            Some(String::from("client"))
        });
        let seen = Arc::new(plat::sync::Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let noting: netio::server::Handler = Arc::new(move |r: &netio::http::Request| {
            s2.lock().push(String::from(r.path()));
            netio::http::Response::text(200, "ok")
        });
        match netio::h3::H3Server::start_with(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, netio::server::ServerConfig::default(), noting, netio::quic::Options::default(), Some(identify)) {
            Ok(mut is) => {
                let mut tls = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
                tls.identity = Some(p.client.clone());
                let r = netio::h3::H3Client::connect(&is.local_addr(), tls, netio::quic::Options::default()).map_err(|e| format!("{e}")).and_then(|c| {
                    let deadline = Some(plat::time_us() + 10_000_000);
                    // (the head and the stream's end in one packet: the server takes it as whole)
                    let ask = |path: &str| c.open(&netio::h2::request_fields("GET", "https", "localhost", path, &netio::http::Headers::new()), &[], deadline).map_err(|e| format!("{}", e.0));
                    let first = ask("/gone")?;
                    let t0 = plat::time_us();
                    while !asked.load(SeqCst) && plat::time_us() - t0 < 5_000_000 {
                        plat::sleep_ms(2);
                    }
                    // given up: the stream goes both ways
                    c.finish(first);
                    let second = ask("/next")?;
                    // the second waits at the server, so the first one's end came before it
                    let t0 = plat::time_us();
                    while is.test_waiting().0 == 0 && plat::time_us() - t0 < 5_000_000 {
                        plat::sleep_ms(2);
                    }
                    release.store(true, SeqCst);
                    let h = c.head(second, deadline).map(|(s, _)| s as usize).map_err(|e| format!("{}", e.0));
                    c.finish(second);
                    h
                });
                release.store(true, SeqCst);
                is.stop();
                let seen = seen.lock().clone();
                t.check(&format!("h3 netio: a request given up while its client is identified reaches no handler, the next one does ({r:?}, {seen:?})"), asked.load(SeqCst) && r == Ok(200) && seen == ["/next"]);
            }
            Err(e) => t.check(&format!("h3 netio: the identifying server ({e})"), false),
        }
    }
    // a server that ends the connection (H3_NO_ERROR) before it answers: the request may go
    // again (the connection's end, not a stream's refusal)
    {
        use plat::net::{IpAddr, SocketAddr};
        let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
        scfg.alpn = alloc::vec![String::from("h3")];
        match netio::quic::Server::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, netio::quic::Options::default()) {
            Ok(raw_srv) => {
                let at = raw_srv.local_addr();
                let raw_srv = Arc::new(raw_srv);
                let s2 = raw_srv.clone();
                let th = plat::thread_spawn(
                    256 * 1024,
                    alloc::boxed::Box::new(move || {
                        let Some(conn) = s2.accept(5000) else { return };
                        let _ = conn.wait_connected();
                        // the client's control and QPACK streams come too: the request's is bidirectional
                        while let Ok(id) = conn.accept_stream() {
                            if id % 4 == 0 {
                                conn.close(h3::H3_NO_ERROR, "bye");
                                conn.wait_closed();
                                return;
                            }
                        }
                    }),
                );
                let tls3 = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
                match netio::h3::H3Client::connect(&at, tls3, netio::quic::Options::default()) {
                    Ok(c3) => {
                        let rq = netio::h2::request_fields("GET", "https", "localhost", "/10", &netio::http::Headers::new());
                        let deadline = Some(plat::time_us() + 5_000_000);
                        // opened first, then the head: the connection's end (a network error, not a
                        // stream's refusal) with the hint to go again
                        let opened = c3.open(&rq, &[], deadline);
                        let r = opened.as_ref().ok().map(|id| c3.head(*id, deadline).map(|(s, _)| s));
                        t.check("h3 netio: the connection's end (H3_NO_ERROR) before the answer: the request may go again", matches!(r, Some(Err((netio::client::HttpError::Net(_), true)))));
                    }
                    Err(e) => t.check(&format!("h3 netio: a client of the closing server ({})", e), false),
                }
                if let Some(th) = th {
                    th.join();
                }
            }
            Err(e) => t.check(&format!("h3 netio: the closing server ({})", e), false),
        }
    }
    // a request head begun and not finished: past read_ms (500 ms here) that stream is reset
    // (H3_REQUEST_INCOMPLETE), though the connection stays busy with other traffic and the
    // connection's worker is held in a handler (a first request that takes 3 s)
    {
        use plat::net::{IpAddr, SocketAddr};
        let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
        scfg.alpn = alloc::vec![String::from("h3")];
        let cfg = netio::server::ServerConfig { read_ms: 500, ..netio::server::ServerConfig::default() };
        // the handler held until the reset was seen (released after, whatever came), and what
        // it said: in, out
        let (entered, release, left) = (Arc::new(core::sync::atomic::AtomicBool::new(false)), Arc::new(core::sync::atomic::AtomicBool::new(false)), Arc::new(core::sync::atomic::AtomicBool::new(false)));
        let (e2, r2, l2) = (entered.clone(), release.clone(), left.clone());
        let slow_handler: netio::server::Handler = Arc::new(move |r: &netio::http::Request| {
            if r.target == "/block" {
                e2.store(true, core::sync::atomic::Ordering::SeqCst);
                let t0 = plat::time_us();
                while !r2.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 10_000_000 {
                    plat::sleep_ms(5);
                }
                l2.store(true, core::sync::atomic::Ordering::SeqCst);
            }
            netio::http::Response::new(200)
        });
        match netio::h3::H3Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, cfg, slow_handler, netio::quic::Options::default()) {
            Ok(mut slow) => {
                let tls3 = netio::tls::ClientConfig { alpn: alloc::vec![String::from("h3")], ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
                // reads that give up after 200 ms (the loop looks again)
                let mut o = netio::quic::Options::default();
                o.timeout_ms = 200;
                let r = netio::quic::Connection::connect(&slow.local_addr(), tls3, o).and_then(|c| {
                    // the control stream with its SETTINGS, then a HEADERS frame cut short
                    let ctl = c.open(false)?;
                    c.write_all(ctl, &[0x00, 0x04, 0x00])?;
                    // the request that holds the worker, whole
                    let held = c.open(true)?;
                    c.write_all(held, &headers_frame(&request("/block", "GET")))?;
                    c.finish(held)?;
                    // the worker in the handler (its signal; none in 3 s fails the check), then the
                    // late head
                    let t0 = plat::time_us();
                    while !entered.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 3_000_000 {
                        plat::sleep_ms(2);
                    }
                    if !entered.load(core::sync::atomic::Ordering::SeqCst) {
                        return Err(netio::quic::QuicError::TimedOut);
                    }
                    let id = c.open(true)?;
                    let whole = headers_frame(&request("/x", "GET"));
                    c.write_all(id, &whole[..whole.len() / 2])?;
                    let t0 = plat::time_us();
                    let mut b = [0u8; 64];
                    let mut res = Err(netio::quic::QuicError::TimedOut);
                    // other traffic meanwhile: a key update now and then
                    while plat::time_us() - t0 < 4_000_000 {
                        c.key_update();
                        match c.read(id, &mut b) {
                            Err(netio::quic::QuicError::TimedOut) => continue,
                            other => {
                                res = other.map(|_| ());
                                break;
                            }
                        }
                    }
                    // the handler still held when the reset came
                    let held = !left.load(core::sync::atomic::Ordering::SeqCst);
                    Ok((res, (plat::time_us() - t0) / 1000, held))
                });
                release.store(true, core::sync::atomic::Ordering::SeqCst);
                slow.stop();
                t.check(&format!("h3 netio: a request head not finished within read_ms: its stream is reset while the handler is still held ({r:?})"), matches!(r, Ok((Err(netio::quic::QuicError::Stream(netpkt::quic::StreamError::Reset(h3::H3_REQUEST_INCOMPLETE))), ms, true)) if ms < 3000));
            }
            Err(e) => t.check(&format!("h3 netio: the server of read_ms 500 ({})", e), false),
        }
    }
    // a server whose handler counts its calls: HEAD with an empty body keeps the handler's
    // content-length (a GET's length); a request buffered while a handler runs is not let through
    // once the connection ended
    {
        use plat::net::{IpAddr, SocketAddr};
        let b_calls = Arc::new(core::sync::atomic::AtomicU32::new(0));
        let (bc, entered, release) = (b_calls.clone(), Arc::new(core::sync::atomic::AtomicBool::new(false)), Arc::new(core::sync::atomic::AtomicBool::new(false)));
        let (e2, r2) = (entered.clone(), release.clone());
        let counting: netio::server::Handler = Arc::new(move |r: &netio::http::Request| {
            // A is held until the server saw the connection's end (released then, or after 10 s)
            if r.target == "/block" {
                e2.store(true, core::sync::atomic::Ordering::SeqCst);
                let t0 = plat::time_us();
                while !r2.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 10_000_000 {
                    plat::sleep_ms(5);
                }
            }
            if r.target == "/b" {
                bc.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
            }
            let mut h = netio::http::Headers::new();
            if r.target == "/len" {
                h.set("Content-Length", "4096");
            }
            netio::http::Response { status: 200, headers: h, body: netio::http::Body::Empty }
        });
        let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
        scfg.alpn = alloc::vec![String::from("h3")];
        match netio::h3::H3Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, netio::server::ServerConfig::default(), counting, netio::quic::Options::default()) {
            Ok(mut cs) => {
                let tls3 = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
                let len = netio::h3::H3Client::connect(&cs.local_addr(), tls3.clone(), netio::quic::Options::default()).ok().and_then(|c3| {
                    let rq = netio::h2::request_fields("HEAD", "https", "localhost", "/len", &netio::http::Headers::new());
                    let id = c3.open(&rq, &[], None).ok()?;
                    let h = c3.head(id, None).ok()?;
                    c3.finish(id);
                    h.1.get("content-length").map(String::from)
                });
                t.eq("h3 netio: HEAD with an empty body keeps the handler's content-length", len.as_deref(), Some("4096"));
                // A holds the worker, B comes whole, then the connection's end
                let tls4 = netio::tls::ClientConfig { alpn: alloc::vec![String::from("h3")], ..tls3 };
                let sent = netio::quic::Connection::connect(&cs.local_addr(), tls4, netio::quic::Options::default()).and_then(|c| {
                    let ctl = c.open(false)?;
                    c.write_all(ctl, &[0x00, 0x04, 0x00])?;
                    let a = c.open(true)?;
                    c.write_all(a, &headers_frame(&request("/block", "GET")))?;
                    c.finish(a)?;
                    let t0 = plat::time_us();
                    while !entered.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 3_000_000 {
                        plat::sleep_ms(2);
                    }
                    // A in its handler before B goes, or this part fails (the gate is released
                    // after it either way)
                    if !entered.load(core::sync::atomic::Ordering::SeqCst) {
                        return Err(netio::quic::QuicError::TimedOut);
                    }
                    let b = c.open(true)?;
                    c.write_all(b, &headers_frame(&request("/b", "GET")))?;
                    c.finish(b)?;
                    // B reached the server (acknowledged) and waits for the worker, or this part
                    // fails
                    c.flush(b)?;
                    let t0 = plat::time_us();
                    while cs.test_waiting().0 == 0 && plat::time_us() - t0 < 3_000_000 {
                        plat::sleep_ms(2);
                    }
                    if cs.test_waiting().0 != 1 {
                        return Err(netio::quic::QuicError::TimedOut);
                    }
                    c.close(0x100, "bye");
                    Ok(())
                });
                // the server saw the end (the connection out of its table: closed there), then A
                // returns and the worker looks for the next request
                let t0 = plat::time_us();
                while cs.connections() > 0 && plat::time_us() - t0 < 5_000_000 {
                    plat::sleep_ms(10);
                }
                let seen_end = cs.connections() == 0;
                let (_, before) = cs.test_waiting();
                release.store(true, core::sync::atomic::Ordering::SeqCst);
                // the worker looks for the next request and ends by itself, before stop tells it to
                let t0 = plat::time_us();
                while cs.test_waiting().1 > 0 && plat::time_us() - t0 < 5_000_000 {
                    plat::sleep_ms(5);
                }
                let decided = before > 0 && cs.test_waiting().1 == 0;
                cs.stop();
                t.check(&format!("h3 netio: a request buffered while a handler ran is not let through after the connection's end ({sent:?}, end seen {seen_end}, the worker ended by itself {decided}, {} calls)", b_calls.load(core::sync::atomic::Ordering::SeqCst)), sent.is_ok() && seen_end && decided && b_calls.load(core::sync::atomic::Ordering::SeqCst) == 0);
            }
            Err(e) => t.check(&format!("h3 netio: the counting server ({})", e), false),
        }
    }
    // an answer that comes while the body goes, then the connection's end: after a 1xx the
    // request reached the server (not to go again); a final head is the answer (open gives the
    // request, head reads it)
    let early = early_answer(&p, headers_frame(&fl(&[(":status", "103")])), false);
    // (the connection's end, not a timeout: with Closed, false comes only after an answer the
    // client took)
    let closed = |e: &netio::client::HttpError| matches!(e, netio::client::HttpError::Net(n) if n.kind == plat::net::NetErrorKind::Reset);
    t.check(&format!("h3 netio: a 103 during the upload (the client took it), then the connection's end: an error, not to go again ({:?})", early.as_ref().map(|e| (e.0.as_ref().err().map(|x| x.1), e.2, e.3))), matches!(&early, Some((Err((e, false)), _, true, 1)) if closed(e)));
    let mut answer = headers_frame(&fl(&[(":status", "200")]));
    answer.extend_from_slice(&[0x00, 0x02, b'o', b'k']);
    let early = early_answer(&p, answer, false);
    t.check(&format!("h3 netio: a final head during the upload, then the connection's end: the answer is read ({:?})", early.as_ref().map(|e| (e.1, e.2))), matches!(early, Some((Ok(_), Some(Ok(200)), true, _))));
    // a 103, then the server's refusal (H3_REQUEST_REJECTED: not processed, after a 1xx too,
    // RFC 9114 4.1.1): it may go again
    let early = early_answer(&p, headers_frame(&fl(&[(":status", "103")])), true);
    // the server sent both; the client took the 103 (its count of answers) and the refusal: open
    // ends with Bad and the hint (only the refusal gives that pair -- the connection's end is a
    // network error), or open gives the request and head ends with the hint
    t.check(&format!("h3 netio: a 103, then H3_REQUEST_REJECTED: the client took both, the request may go again ({:?})", early.as_ref().map(|e| (e.0.as_ref().err().map(|x| (format!("{}", x.0), x.1)), e.1, e.2, e.3))), matches!(early, Some((Err((netio::client::HttpError::Bad, true)), _, true, 1)) | Some((Ok(_), Some(Err(true)), true, 1))));
    // H3Server puts its HTTP/3 settings in the 0-RTT context: a ticket of a QUIC server of the
    // same ALPN and tickets but without them is no 0-RTT there (refused), while a second such
    // QUIC server takes it
    {
        use plat::net::{IpAddr, SocketAddr};
        let tickets = Arc::new(netio::tls::Tickets::new());
        let scfg = || {
            let mut c = netio::tls::ServerConfig::new(p.server.clone());
            c.alpn = alloc::vec![String::from("h3")];
            c.tickets = Some(tickets.clone());
            c.early_data = 1;
            c
        };
        let raw = |sc: netio::tls::ServerConfig| netio::quic::Server::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), sc, netio::quic::Options::default()).ok();
        // a ticket from a raw server, then 0-RTT at `to` -> its outcome
        let early_at = |from: &netio::quic::Server, to: SocketAddr| -> Option<netpkt::quic::Early> {
            let sessions = Arc::new(netio::tls::Sessions::new(4));
            let tls = netio::tls::ClientConfig { alpn: alloc::vec![String::from("h3")], sessions: Some(sessions.clone()), ..netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost") };
            let first = netio::quic::Connection::connect(&from.local_addr(), tls.clone(), netio::quic::Options::default()).ok()?;
            let _held = from.accept(3000);
            let t0 = plat::time_us();
            while sessions.len() == 0 && plat::time_us() - t0 < 3_000_000 {
                plat::sleep_ms(10);
            }
            first.close(0, "");
            let mut o = netio::quic::Options::default();
            o.early = true;
            let c = netio::quic::Connection::connect(&to, tls, o).ok()?;
            let _ = c.wait_connected();
            let early = c.early();
            c.close(0, "");
            Some(early)
        };
        let (a, b) = (raw(scfg()), raw(scfg()));
        let h3s = netio::h3::H3Server::start(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg(), netio::server::ServerConfig::default(), Arc::new(handler), netio::quic::Options::default()).ok();
        let (to_raw, to_h3) = match (&a, &b, &h3s) {
            (Some(a), Some(b), Some(h)) => (early_at(a, b.local_addr()), early_at(a, h.local_addr())),
            _ => (None, None),
        };
        t.check(&format!("h3 netio: H3Server's 0-RTT context holds its HTTP/3 settings: a raw QUIC server's ticket is taken by another such server ({to_raw:?}), refused by H3Server ({to_h3:?})"), to_raw == Some(netpkt::quic::Early::Accepted) && to_h3 == Some(netpkt::quic::Early::Rejected));
        if let Some(mut h) = h3s {
            h.stop();
        }
    }
    // a body the server takes slowly but steadily (8 KB each 150 ms, 128 KiB in all, timeout_ms
    // 1500: a system may end each of those waits 100 ms late): each piece taken begins a new wait, so the
    // upload goes through though it takes longer than timeout_ms in all
    let steady = slow_upload(&p, true);
    t.check(&format!("h3 netio: an upload taken in pieces, each within timeout_ms, all of it past it, goes through whole ({:?})", steady.as_ref().map(|e| (e.0.as_ref().err().map(|x| format!("{}", x.0)), e.1, e.2, e.3))), matches!(&steady, Some((Ok(_), Some(Ok(200)), ms, true)) if *ms > 1700));
    // a final head that came while the upload stalls (the server reads no more, the connection
    // open): after timeout_ms without progress it is the answer, not a timeout
    let stalled = slow_upload(&p, false);
    // (the server keeps the connection open until the client's result: open ends after its
    // timeout_ms of stall, well before any end of the peer's)
    t.check(&format!("h3 netio: a final head that came before the upload stalled for timeout_ms is the answer, after about timeout_ms (1500: {:?})", stalled.as_ref().map(|e| (e.0.as_ref().err().map(|x| format!("{}", x.0)), e.1, e.2))), matches!(&stalled, Some((Ok(_), Some(Ok(200)), ms, _)) if (1400..4000).contains(ms)));
    // the crate's Client over HTTP/3
    let mut client = netio::client::Client::new();
    let ca = p.ca.clone();
    client.quic = Some(Arc::new(move |host: &str, _port: u16| netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![ca.clone()]), host)));
    let url = netio::Url::parse(&format!("https://localhost:{}/200000", addr.port));
    let r = url.as_ref().map(|u| client.get(u, &netio::http::Headers::new()));
    t.check("h3 netio: Client::quic fetches over HTTP/3", r.is_some_and(|r| r.as_ref().is_ok_and(|resp| resp.status == 200 && resp.body_bytes() == pattern(200_000))));
    let mut blanks = netio::http::Headers::new();
    blanks.set("Host", "\t localhost ");
    let host = netio::Url::parse(&format!("https://localhost:{}/host", addr.port)).ok_or(netio::client::HttpError::Bad).and_then(|u| client.get(&u, &blanks)).map(|r| r.body_bytes().to_vec()).map_err(|e| format!("{}", e));
    t.eq("h3 netio: a Host with blanks around it is the :authority without them", host, Ok(b"[localhost]".to_vec()));
    // a client that moves to another port while its request's body comes: the handler sees the address
    // it has then (the head came from the other one)
    {
        let mut tls = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        tls.alpn = alloc::vec![String::from("h3")];
        let moved = netio::quic::Connection::connect(&addr, tls, netio::quic::Options::default()).and_then(|c| {
            let port = |body: &[u8], turn: &dyn Fn() -> bool| {
                let id = c.open(true)?;
                let mut f = request("/peer", "POST");
                f.push(Field::new(b"content-length", format!("{}", body.len()).as_bytes()));
                c.write_all(id, &headers_frame(&f))?;
                c.flush(id)?;
                // the head is at the server, and its thread waits for the body
                let t0 = plat::time_us();
                while srv.test_waiting().0 > 0 && plat::time_us() - t0 < 3_000_000 {
                    plat::sleep_ms(2);
                }
                plat::sleep_ms(50);
                let turned = turn();
                let mut d = alloc::vec![0x00];
                netpkt::quic::put_varint(&mut d, body.len() as u64);
                d.extend_from_slice(body);
                c.write_all(id, &d)?;
                c.finish(id)?;
                let answer = c.read_to_end(id, 4096)?;
                // the body at the end of the answer: a port's digits
                let digits = answer.iter().rev().take_while(|b| b.is_ascii_digit()).count();
                Ok::<_, netio::quic::QuicError>((turned, String::from_utf8_lossy(&answer[answer.len() - digits..]).parse::<u16>().unwrap_or(0)))
            };
            let first = port(b"stay", &|| true)?;
            let second = port(b"move", &|| {
                let before = c.test_moves();
                c.migrate().is_ok() && crate::quict::moved_within(&c, before, 3000)
            })?;
            Ok((first, second))
        });
        t.check(&format!("h3 netio: a client that moved while its body came: the handler has its new address ({moved:?})"), matches!(&moved, Ok(((true, a), (true, b))) if *a != 0 && *b != 0 && a != b));
    }
    // a client that sends 0-RTT: a safe request goes before the handshake is done (here it never is: nobody
    // answers), another waits for its end (RFC 8470 4) -- and goes then
    {
        use plat::net::{IpAddr, SocketAddr, UdpSocket};
        let sessions = Arc::new(netio::tls::Sessions::new(8));
        let tls = || {
            let mut c = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
            c.sessions = Some(sessions.clone());
            c
        };
        // a ticket of the server's for the next connection
        let ticket = || {
            let Ok(c) = netio::h3::H3Client::connect(&addr, tls(), netio::quic::Options::default()) else { return false };
            let _ = get(&c, "GET", "/10", &[]);
            let t0 = plat::time_us();
            while sessions.len() == 0 && plat::time_us() - t0 < 3_000_000 {
                plat::sleep_ms(5);
            }
            sessions.len() > 0
        };
        let mut early = netio::quic::Options::default();
        early.early = true;
        let mute = UdpSocket::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok();
        let nobody = mute.as_ref().and_then(|m| m.local_addr().ok()).unwrap_or(addr);
        let had = ticket();
        let r = netio::h3::H3Client::connect(&nobody, tls(), early.clone()).map(|c| {
            ["POST", "PUT", "X-OWN", "GET"].map(|m| {
                let r = c.open(&netio::h2::request_fields(m, "https", "localhost", "/echo", &netio::http::Headers::new()), &[], Some(plat::time_us() + 150_000));
                match r {
                    Ok(_) => "went",
                    Err((HttpError::Net(e), false)) if e.kind == plat::net::NetErrorKind::TimedOut => "waited",
                    Err(_) => "failed",
                }
            })
        });
        let again = ticket();
        let post = netio::h3::H3Client::connect(&addr, tls(), early).map_err(|e| format!("{e}")).and_then(|c| get(&c, "POST", "/echo", b"late"));
        t.check(&format!("h3 netio: before the handshake's end a safe request alone goes in 0-RTT (a ticket {had}: POST, PUT, X-OWN, GET {:?}), the others after it (a ticket {again}: {post:?})", r.as_ref().map_err(|e| format!("{e}"))), had && again && r.as_ref().is_ok_and(|r| *r == ["waited", "waited", "waited", "went"]) && post == Ok((200, b"late".to_vec())));
    }
    // a QUIC attempt whose time was over before its first datagram went says so (the server had none to
    // answer in, and is not remembered as silent for it), one the server did not answer says it went
    {
        use plat::net::{IpAddr, SocketAddr, UdpSocket};
        let mute = UdpSocket::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok();
        let to = mute.as_ref().and_then(|m| m.local_addr().ok()).unwrap_or(addr);
        let attempt = |setup_ms: u32| {
            let tls = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
            let mut o = netio::quic::Options::default();
            o.connect_by = Some(plat::time_us() + 200_000);
            netio::h3::H3Client::test_connect(&to, tls, o, &|| plat::sleep_ms(setup_ms))
        };
        t.eq("h3 netio: an attempt of 200 ms: whether a datagram went, a setup of 250 ms and none", [attempt(250), attempt(0)], [(Some(netio::quic::QuicError::TimedOut), false), (Some(netio::quic::QuicError::TimedOut), true)]);
    }
    // an address this side may not send to (the broadcast address without leave for it): QUIC says so at
    // once, and the client takes it for nothing the server did -- with a connect_ms within the tolerance
    // too the next request tries QUIC again
    {
        use plat::net::{IpAddr, SocketAddr};
        let tls = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
        let mut o = netio::quic::Options::default();
        o.connect_by = Some(plat::time_us() + 2_000_000);
        let t0 = plat::time_us();
        let (e, went) = netio::h3::H3Client::test_connect(&SocketAddr::new(IpAddr::V4([255, 255, 255, 255]), 4433), tls, o, &|| {});
        let ms = (plat::time_us() - t0) / 1000;
        let calls = Arc::new(core::sync::atomic::AtomicU32::new(0));
        let (n2, ca) = (calls.clone(), p.ca.clone());
        let mut c = netio::client::Client::new();
        c.connect_ms = 40;
        c.quic = Some(Arc::new(move |host: &str, _port: u16| {
            n2.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
            netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![ca.clone()]), host)
        }));
        for _ in 0..2 {
            let _ = netio::Url::parse("https://255.255.255.255:4433/").map(|u| c.get(&u, &netio::http::Headers::new()).is_ok());
        }
        let tried = calls.load(core::sync::atomic::Ordering::SeqCst);
        t.check(&format!("h3 netio: an address nothing can be sent to: an error at once ({e:?} after {ms} ms), tried again by the next request ({tried} attempts)"), matches!(e, Some(netio::quic::QuicError::Net(_))) && !went && ms < 1000 && tried == 2);
    }
    // what counts as the whole of connect_ms: all but 50 ms of setup, but for a short one a quarter
    let whole = [(349, 400), (350, 400), (60, 80), (59, 80), (40, 80)].map(|(had, of)| netio::client::test_whole_time(had, of));
    t.eq("h3 netio: what counts as all of connect_ms (349 and 350 of 400, 60, 59 and 40 of 80)", whole.to_vec(), alloc::vec![false, true, true, false, false]);
    // a connect_ms of which a silent address had the half, the other's settings took the rest: that is not all
    // of it, the next request tries QUIC again
    if let (Ok(mute), Some(a)) = (plat::net::UdpSocket::bind(&plat::net::SocketAddr::new(plat::net::IpAddr::LOCALHOST_V4, 0)), netio::dns::resolve("localhost", 0).ok().filter(|l| l.len() > 1).map(|l| l[0])) {
        let port = mute.local_addr().map_or(0, |a| a.port);
        let round = || {
            let calls = Arc::new(core::sync::atomic::AtomicU32::new(0));
            let (n2, ca) = (calls.clone(), p.ca.clone());
            let mut c = netio::client::Client::new();
            c.connect_ms = 400;
            c.quic = Some(Arc::new(move |host: &str, _port: u16| {
                if n2.fetch_add(1, core::sync::atomic::Ordering::SeqCst) % 2 == 1 {
                    plat::sleep_ms(400);
                }
                netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![ca.clone()]), host)
            }));
            for _ in 0..2 {
                let _ = netio::Url::parse(&format!("https://localhost:{port}/")).map(|u| c.get(&u, &netio::http::Headers::new()).is_ok());
            }
            calls.load(core::sync::atomic::Ordering::SeqCst)
        };
        let n = rounds("half of connect_ms", 8, round, |n| *n == 4);
        t.check(&format!("h3 netio: a silent address that had half of connect_ms is not remembered for all of it ({n} attempts of two requests)"), a.ip == plat::net::IpAddr::LOCALHOST_V4 && n == 4);
    }
    // two addresses, the settings of the first attempt taking more than its half of the time: the second
    // address still has what is left (HTTP/3 alone is there: nobody listens for TCP)
    let locals = netio::dns::resolve("localhost", 0).unwrap_or_default();
    let second = match locals.get(1) {
        Some(a) => netio::h3::H3Server::start(a, netio::tls::ServerConfig::new(p.server.clone()), netio::server::ServerConfig::default(), Arc::new(handler), netio::quic::Options::default()).map_err(|e| format!("{e}")),
        None => Err(String::from("localhost has one address")),
    };
    // (a system without that address family says so to a plain socket too: skipped, and said)
    let family = locals.get(1).is_some_and(|a| plat::net::UdpSocket::bind(a).is_ok());
    if let (Err(e), true) = (&second, family) {
        t.check(&format!("h3 netio: a server at localhost's second address ({e})"), false);
    } else if let Err(e) = &second {
        plat::write_stdout(format!("SKIP h3: the second address of a QUIC wait: no server there ({e})\n").as_bytes());
    }
    if let Ok(mut srv2) = second {
        let calls = Arc::new(core::sync::atomic::AtomicU32::new(0));
        let (n2, ca) = (calls.clone(), p.ca.clone());
        let mut c = netio::client::Client::new();
        c.connect_ms = 1000;
        c.quic = Some(Arc::new(move |host: &str, _port: u16| {
            if n2.fetch_add(1, core::sync::atomic::Ordering::SeqCst) == 0 {
                plat::sleep_ms(530);
            }
            netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![ca.clone()]), host)
        }));
        let r = netio::Url::parse(&format!("https://localhost:{}/10", srv2.local_addr().port)).ok_or(netio::client::HttpError::Bad).and_then(|u| c.get(&u, &netio::http::Headers::new())).map(|r| r.status).map_err(|e| format!("{}", e));
        t.eq("h3 netio: the first address's settings took its share of the time: the second is tried with the rest", (r, calls.load(core::sync::atomic::Ordering::SeqCst)), (Ok(200), 2));
        srv2.stop();
    }
    // an origin that does not answer over QUIC (its UDP port takes datagrams and says nothing):
    // the first request waits connect_ms, then goes over TCP; the next goes over TCP at once (the
    // failure remembered); a fresh client's deadline ends the wait sooner than connect_ms
    use netio::client::HttpError;
    use plat::net::{IpAddr, SocketAddr, TcpStream};
    let scfg = netio::tls::ServerConfig::new(p.server.clone());
    let wrap: netio::server::Wrap = Arc::new(move |tcp: TcpStream| {
        let s = netio::tls::accept(alloc::boxed::Box::new(tcp), scfg.clone()).ok()?;
        Some((alloc::boxed::Box::new(s) as alloc::boxed::Box<dyn netio::Stream>, None))
    });
    let both = (0..8).find_map(|_| {
        let (tcp, mute) = crate::dnst::bind_same_port(SocketAddr::new(IpAddr::LOCALHOST_V4, 0))?;
        let at = tcp.local_addr().ok()?;
        drop(tcp);
        let cfg = netio::server::ServerConfig { threads: 2, ..netio::server::ServerConfig::default() };
        Some((netio::server::Server::start_with(&at, cfg, Arc::new(crate::h2t::handler), Some(wrap.clone())).ok()?, mute))
    });
    let Some((tcp_srv, mute)) = both else {
        return t.check("h3 netio: the TCP server and a silent UDP socket on its port", false);
    };
    let port = tcp_srv.local_addr().port;
    let make = |connect_ms: u32, deadline_ms: u32| {
        let (ca, ca2) = (p.ca.clone(), p.ca.clone());
        let mut c = netio::client::Client::new().with_connector(Arc::new(move |url: &netio::Url, tcp: TcpStream| {
            let cfg = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![ca.clone()]), &url.host);
            netio::tls::connect(alloc::boxed::Box::new(tcp), cfg).map(|s| alloc::boxed::Box::new(s) as alloc::boxed::Box<dyn netio::Stream>).map_err(|e| HttpError::Tls(format!("{}", e)))
        }));
        c.quic = Some(Arc::new(move |host: &str, _port: u16| netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![ca2.clone()]), host)));
        c.connect_ms = connect_ms;
        c.deadline_ms = deadline_ms;
        c
    };
    let url = netio::Url::parse(&format!("https://localhost:{}/proto", port));
    let timed_at = |c: &netio::client::Client, url: &Option<netio::Url>| {
        let t0 = plat::time_us();
        let r = url.as_ref().ok_or(HttpError::Bad).and_then(|u| c.get(u, &netio::http::Headers::new()));
        (r.map(|r| r.status), (plat::time_us() - t0) / 1000)
    };
    let timed = |c: &netio::client::Client| timed_at(c, &url);
    // the datagrams the silent port took (the QUIC attempts), counted and gone
    let drain = |m: &plat::net::UdpSocket| {
        let mut b = alloc::vec![0u8; 2048];
        let mut n = 0;
        while m.recv_from(&mut b, 20).is_ok() {
            n += 1;
        }
        n
    };
    // (each round with a client of its own, so with no failure remembered from the one before)
    let round = || {
        let c = make(400, 0);
        let (r1, ms1) = timed(&c);
        let tried1 = drain(&mute);
        let (r2, _) = timed(&c);
        let tried2 = drain(&mute);
        // a clone (it shares the failures) that would give the origin more time tries QUIC again; then
        // none does that gives it no more, whichever limit is the shorter
        let with = |connect_ms: u32, deadline_ms: u32| {
            let mut k = c.clone();
            k.connect_ms = connect_ms;
            k.deadline_ms = deadline_ms;
            let (r, ms) = timed(&k);
            (r.ok(), ms, drain(&mute) > 0)
        };
        let (shorter, longer) = (with(200, 0), with(800, 0));
        let after = [with(400, 0), with(800, 0), with(60_000, 700)];
        [
            (String::from("h3 netio: an origin silent over QUIC: the first request tries QUIC for connect_ms, then TCP"), r1.as_ref().ok() == Some(&200) && ms1 >= 350 && tried1 > 0),
            (String::from("h3 netio: ... the next goes over TCP without a QUIC attempt (the failure remembered)"), r2.as_ref().ok() == Some(&200) && tried2 == 0),
            (
                format!("h3 netio: ... a clone that gives the origin more time (800 ms) tries QUIC again, one that does not (200 ms) goes over TCP ({shorter:?}, {longer:?})"),
                shorter.0 == Some(200) && !shorter.2 && longer.0 == Some(200) && longer.2 && longer.1 >= 700,
            ),
            (format!("h3 netio: ... after that, none of up to 800 ms tries it (400, 800, a deadline of 700: {after:?})"), after.iter().all(|a| a.0 == Some(200) && !a.2)),
        ]
    };
    for (what, ok) in rounds("an origin silent over QUIC", 8, round, |c| c.iter().all(|c| c.1)) {
        t.check(&what, ok);
    }
    // the silent address beside one this side can send nothing to (as a name's IPv6 address where only IPv4 is), in
    // either order: the silent one has all of connect_ms, so the next request does not wait again
    for (what, silent_first) in [("behind", true), ("before", false)] {
        let (quiet, nowhere) = (SocketAddr::new(IpAddr::LOCALHOST_V4, port), SocketAddr::new(IpAddr::V4([255, 255, 255, 255]), port));
        let round = || {
            let mut c = make(400, 0);
            c.test_quic_addrs = Some(if silent_first { alloc::vec![quiet, nowhere] } else { alloc::vec![nowhere, quiet] });
            let (r1, ms1) = timed(&c);
            let tried1 = drain(&mute) > 0;
            let (r2, _) = timed(&c);
            (r1.ok(), ms1, tried1, r2.ok(), drain(&mute) > 0)
        };
        let held = |r: &(Option<u16>, u64, bool, Option<u16>, bool)| r.0 == Some(200) && r.1 >= 350 && r.2 && r.3 == Some(200) && !r.4;
        let r = rounds("a silent address and one nothing can be sent to", 8, round, held);
        t.check(&format!("h3 netio: an address nothing can be sent to {what} a silent one: the first request waits connect_ms, the next goes over TCP at once ({r:?})"), held(&r));
    }
    // two silent addresses and a system that ends each wait 80 ms late (macOS puts timers together): the first
    // one had that time as well, so the two had all of connect_ms and the next request does not wait
    {
        let round = || {
            let mut c = make(400, 0);
            let quiet = SocketAddr::new(IpAddr::LOCALHOST_V4, port);
            (c.test_quic_addrs, c.test_quic_late_ms) = (Some(alloc::vec![quiet, quiet]), 80);
            let (r1, ms1) = timed(&c);
            let tried1 = drain(&mute) > 0;
            let (r2, _) = timed(&c);
            (r1.ok(), ms1, tried1, r2.ok(), drain(&mute) > 0)
        };
        let held = |r: &(Option<u16>, u64, bool, Option<u16>, bool)| r.0 == Some(200) && r.1 >= 350 && r.2 && r.3 == Some(200) && !r.4;
        let r = rounds("waits that end late", 8, round, held);
        t.check(&format!("h3 netio: two silent addresses, each wait ended 80 ms late: remembered, the next request goes over TCP at once ({r:?})"), held(&r));
    }
    // a server that answers, but more slowly than its half of connect_ms: beside an address nothing can be sent
    // to, and beside a silent one.  It is no silent server: its answer counts (HTTP/3 alone is there, so an
    // answer came over QUIC)
    for what in ["one nothing can be sent to", "a silent one"] {
        let round = || {
            let Some(slow) = SlowPath::start(addr, 650) else { return (Err(String::from("no path")), 0) };
            let (slow_at, quiet) = (SocketAddr::new(IpAddr::LOCALHOST_V4, slow.port), SocketAddr::new(IpAddr::LOCALHOST_V4, port));
            let mut c = make(2000, 0);
            c.test_quic_addrs = Some(alloc::vec![slow_at, if what == "a silent one" { quiet } else { SocketAddr::new(IpAddr::V4([255, 255, 255, 255]), port) }]);
            let (r, ms) = timed_at(&c, &netio::Url::parse(&format!("https://localhost:{}/10", slow.port)));
            (r.map_err(|e| format!("{e}")), ms)
        };
        let r = rounds("a slow server", 4, round, |r| r.0 == Ok(200));
        t.check(&format!("h3 netio: a server that answers after 1300 of 2000 ms beside {what}: its answer counts ({r:?})"), r.0 == Ok(200));
        drain(&mute);
    }
    // such an answer with a certificate this side refuses (another CA for QUIC): that refusal, no fall back to TCP
    {
        let round = || {
            let Some(slow) = SlowPath::start(addr, 650) else { return Err(String::from("no path")) };
            let mut c = make(2000, 0);
            let other = crate::tlst::pki(99).ca;
            c.quic = Some(Arc::new(move |host: &str, _port: u16| netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![other.clone()]), host)));
            c.test_quic_addrs = Some(alloc::vec![SocketAddr::new(IpAddr::LOCALHOST_V4, slow.port), SocketAddr::new(IpAddr::V4([255, 255, 255, 255]), port)]);
            match timed(&c).0 {
                Err(HttpError::Tls(_)) => Ok(()),
                r => Err(format!("{:?}", r.map_err(|e| format!("{e}")))),
            }
        };
        let r = rounds("a slow server refused", 4, round, |r| r.is_ok());
        t.eq("h3 netio: a slow answer with a certificate our TLS refuses is that refusal, not a fall back to TCP", r, Ok(()));
    }
    // (at one address: with a second that this system has no family for, the rest of the deadline is TCP's)
    let (r3, ms3) = timed_at(&make(5000, 300), &netio::Url::parse(&format!("https://127.0.0.1:{port}/proto")));
    let timed_out = matches!(&r3, Err(HttpError::Net(e)) if e.kind == plat::net::NetErrorKind::TimedOut);
    t.check(&format!("h3 netio: ... a deadline of 300 ms ends the QUIC wait (connect_ms 5000): TimedOut after it ({r3:?}, {ms3} ms)"), timed_out && (250..1500).contains(&ms3));
    drop(mute);
    tcp_srv.stop();
    // a QUIC handshake this side's TLS refuses (another CA for QUIC than for TCP): an error, no
    // TCP fall back under the other trust
    {
        // a TCP listener on the same port counts every connection: one of ours first (it is
        // reachable), then none of the client's
        let seen = Arc::new(core::sync::atomic::AtomicU32::new(0));
        let listener = plat::net::TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, addr.port)).ok();
        let watch = listener.map(|l| {
            let s2 = seen.clone();
            plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
                while let Ok(Some(_)) = l.accept_timeout(1500) {
                    s2.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
                }
            }))
        });
        let reachable = TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, addr.port), 1000).is_ok();
        plat::sleep_ms(100);
        let before = seen.load(core::sync::atomic::Ordering::SeqCst);
        let mut strict = netio::client::Client::new();
        let other = crate::tlst::pki(99).ca;
        strict.quic = Some(Arc::new(move |host: &str, _port: u16| netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![other.clone()]), host)));
        let u = netio::Url::parse(&format!("https://localhost:{}/10", addr.port));
        let r = u.as_ref().ok_or(HttpError::Bad).and_then(|u| strict.get(u, &netio::http::Headers::new()));
        if let Some(Some(w)) = watch {
            w.join();
        }
        let after = seen.load(core::sync::atomic::Ordering::SeqCst);
        t.check(&format!("h3 netio: a QUIC handshake our TLS refuses is an error, not a fall back to TCP (a listener there: reachable {reachable}, {before} then {after} connections)"), matches!(r, Err(HttpError::Tls(_))) && reachable && before == 1 && after == 1);
    }
    // stop(): the server holds no connection after it (the clients' handles get its end).  One made now: those
    // of the checks above may be over, idle for too long on a slow computer
    let tls = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let last = netio::h3::H3Client::connect(&addr, tls, netio::quic::Options::default());
    let before = srv.connections();
    srv.stop();
    t.check(&format!("h3 netio: stop() leaves no connection in the server's table ({before} before it, {} after)", srv.connections()), last.is_ok() && before > 0 && srv.connections() == 0);
    drop(last);
    // a raw QUIC server stopped while a handle it gave out lives: its port is free again
    {
        use plat::net::{IpAddr, SocketAddr};
        let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
        scfg.alpn = alloc::vec![String::from("hq-interop")];
        let bound = netio::quic::Server::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, netio::quic::Options::default());
        if bound.is_err() {
            t.check("h3 netio: the raw QUIC server for the port test", false);
        }
        if let Ok(mut raw_srv) = bound {
            let at = raw_srv.local_addr();
            let mut tls = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
            tls.alpn = alloc::vec![String::from("hq-interop")];
            let client = netio::quic::Connection::connect(&at, tls, netio::quic::Options::default());
            let held = raw_srv.accept(3000);
            raw_srv.stop();
            // free once stopped, while the server itself still lives (not only once it goes)
            let rebound = plat::net::UdpSocket::bind(&at).is_ok();
            drop(raw_srv);
            t.check("h3 netio: a stopped QUIC server's port binds again while a handle it gave out lives", client.is_ok() && held.is_some() && rebound);
        }
    }
}

// ------------------------------------------------------------------ tools

/// --h3-serve PORT [--tls DIR]: the routes of `handler` over HTTP/3 for aioquic; the CA to DIR/ca.pem
/// a POST whose body the server never reads (it stays in flow control) against a raw QUIC
/// server that writes `answer` on the request's stream, then (`reject`) refuses the request
/// (H3_REQUEST_REJECTED both ways), then ends the connection -> what open gave, and the head's
/// status when it gave the request
#[allow(clippy::type_complexity)]
fn early_answer(p: &crate::tlst::Pki, answer: Vec<u8>, reject: bool) -> Option<(Result<u64, (netio::client::HttpError, bool)>, Option<Result<u16, bool>>, bool, u64)> {
    use plat::net::{IpAddr, SocketAddr};
    let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
    scfg.alpn = alloc::vec![String::from("h3")];
    // a setup that fails is None (the checks fail on it), not an answer
    let raw_srv = netio::quic::Server::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, netio::quic::Options::default()).ok()?;
    // the server wrote its answer (and refused the request when asked to)
    let sent = Arc::new(core::sync::atomic::AtomicBool::new(false));
    let sent2 = sent.clone();
    let at = raw_srv.local_addr();
    let raw_srv = Arc::new(raw_srv);
    let s2 = raw_srv.clone();
    let th = plat::thread_spawn(
        256 * 1024,
        alloc::boxed::Box::new(move || {
            let Some(conn) = s2.accept(5000) else { return };
            let _ = conn.wait_connected();
            while let Ok(id) = conn.accept_stream() {
                if id % 4 == 0 {
                    let mut ok = conn.write_all(id, &answer).is_ok();
                    // the answer reaches the client first, then the refusal, then the end
                    plat::sleep_ms(300);
                    if reject {
                        ok &= conn.stop(id, h3::H3_REQUEST_REJECTED).is_ok();
                        ok &= conn.reset(id, h3::H3_REQUEST_REJECTED).is_ok();
                        plat::sleep_ms(300);
                    }
                    sent2.store(ok, core::sync::atomic::Ordering::SeqCst);
                    conn.close(h3::H3_NO_ERROR, "bye");
                    conn.wait_closed();
                    return;
                }
            }
        }),
    );
    let tls3 = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    let out = match netio::h3::H3Client::connect(&at, tls3, netio::quic::Options::default()) {
        Ok(c3) => {
            let rq = netio::h2::request_fields("POST", "https", "localhost", "/up", &netio::http::Headers::new());
            let deadline = Some(plat::time_us() + 5_000_000);
            let opened = c3.open(&rq, &alloc::vec![b'u'; 6 << 20], deadline);
            let head = opened.as_ref().ok().map(|id| c3.head(*id, deadline).map(|(s, _)| s).map_err(|e| e.1));
            // the answers the client itself took (the 103, a final head)
            Some((opened, head, c3.test_answers()))
        }
        Err(_) => None,
    };
    if let Some(th) = th {
        th.join();
    }
    out.map(|(o, h, answers)| (o, h, sent.load(core::sync::atomic::Ordering::SeqCst), answers))
}

/// a way to a UDP server on which each datagram takes `ms`, for any number of clients
struct SlowPath {
    port: u16,
    stop: Arc<core::sync::atomic::AtomicBool>,
    thread: Option<plat::Thread>,
}

impl SlowPath {
    fn start(to: plat::net::SocketAddr, ms: u64) -> Option<SlowPath> {
        use plat::net::{IpAddr, SocketAddr, UdpSocket};
        let any = SocketAddr::new(IpAddr::LOCALHOST_V4, 0);
        let front = UdpSocket::bind(&any).ok()?;
        let port = front.local_addr().ok()?.port;
        let stop = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let s2 = stop.clone();
        let thread = plat::thread_spawn(128 * 1024, alloc::boxed::Box::new(move || {
            // (a client's address, the socket that stands for it towards the server)
            let mut clients: Vec<(SocketAddr, UdpSocket)> = Vec::new();
            // (when it goes on, whose it is, to the server, the datagram), in the order they came
            let mut under_way: alloc::collections::VecDeque<(u64, usize, bool, Vec<u8>)> = alloc::collections::VecDeque::new();
            let mut b = alloc::vec![0u8; 2048];
            while !s2.load(core::sync::atomic::Ordering::SeqCst) {
                if let Ok((n, from)) = front.recv_from(&mut b, 2) {
                    let i = clients.iter().position(|c| c.0 == from).or_else(|| {
                        clients.push((from, UdpSocket::bind(&any).ok()?));
                        Some(clients.len() - 1)
                    });
                    under_way.extend(i.map(|i| (plat::time_us() + ms * 1000, i, true, b[..n].to_vec())));
                }
                for (i, c) in clients.iter().enumerate() {
                    while let Ok((n, _)) = c.1.recv_from(&mut b, 1) {
                        under_way.push_back((plat::time_us() + ms * 1000, i, false, b[..n].to_vec()));
                    }
                }
                while under_way.front().is_some_and(|d| plat::time_us() >= d.0) {
                    let Some((_, i, up, d)) = under_way.pop_front() else { break };
                    let _ = if up { clients[i].1.send_to(&d, &to) } else { front.send_to(&d, &clients[i].0) };
                }
            }
        }));
        thread.is_some().then_some(SlowPath { port, stop, thread })
    }
}

impl Drop for SlowPath {
    fn drop(&mut self) {
        self.stop.store(true, core::sync::atomic::Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            t.join();
        }
    }
}

/// a request with a 128 KiB body (a client's send buffer of 8 KB) at a raw server of 8 KB stream
/// windows: `steady`, it reads the body a window every 150 ms and then answers 200; otherwise it
/// answers 200 after the head and reads no more (the upload stalls), the connection kept open
/// until the client has its result -> (open, head, ms open took, steady: the server had the
/// whole body, its DATA all of it and the stream's end)
#[allow(clippy::type_complexity)]
fn slow_upload(p: &crate::tlst::Pki, steady: bool) -> Option<(Result<u64, (netio::client::HttpError, bool)>, Option<Result<u16, bool>>, u64, bool)> {
    use plat::net::{IpAddr, SocketAddr};
    let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
    scfg.alpn = alloc::vec![String::from("h3")];
    let mut so = netio::quic::Options::default();
    so.quic.stream_window = 8192;
    let raw_srv = Arc::new(netio::quic::Server::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), scfg, so).ok()?);
    let at = raw_srv.local_addr();
    let s2 = raw_srv.clone();
    let (whole, done) = (Arc::new(core::sync::atomic::AtomicBool::new(false)), Arc::new(core::sync::atomic::AtomicBool::new(false)));
    let (w2, d2) = (whole.clone(), done.clone());
    let th = plat::thread_spawn(
        256 * 1024,
        alloc::boxed::Box::new(move || {
            let Some(conn) = s2.accept(5000) else { return };
            let _ = conn.wait_connected();
            while let Ok(id) = conn.accept_stream() {
                if id % 4 != 0 {
                    continue;
                }
                let answer = headers_frame(&fl(&[(":status", "200")]));
                let mut b = alloc::vec![0u8; 8192];
                if steady {
                    // the stream's bytes to its end: a HEADERS frame, then DATA frames whose
                    // payloads must be the whole body
                    let (t0, mut got, mut fin) = (plat::time_us(), Vec::new(), false);
                    loop {
                        match conn.read(id, &mut b) {
                            Ok((n, end)) => {
                                got.extend_from_slice(&b[..n]);
                                if end {
                                    fin = true;
                                    break;
                                }
                                plat::sleep_ms(150);
                            }
                            Err(netio::quic::QuicError::TimedOut) if plat::time_us() - t0 < 25_000_000 => {}
                            Err(_) => break,
                        }
                    }
                    let (mut at, mut data, mut ok) = (0usize, Vec::new(), fin);
                    while at < got.len() && ok {
                        let mut r = netpkt::quic::Rd::new(&got[at..]);
                        match (r.varint(), r.varint()) {
                            (Some(ty), Some(len)) if r.b.len() >= len as usize => {
                                let hdr = got.len() - at - r.b.len();
                                if ty == 0x00 {
                                    data.extend_from_slice(&got[at + hdr..at + hdr + len as usize]);
                                }
                                at += hdr + len as usize;
                            }
                            _ => ok = false,
                        }
                    }
                    w2.store(ok && data.len() == 128 << 10 && data.iter().all(|&c| c == b'u'), core::sync::atomic::Ordering::SeqCst);
                } else {
                    // the head (and what came with it), then no more
                    let _ = conn.read(id, &mut b);
                }
                let _ = conn.write_all(id, &answer);
                let _ = conn.finish(id);
                // open until the client has its result (at most 10 s)
                let t0 = plat::time_us();
                while !d2.load(core::sync::atomic::Ordering::SeqCst) && plat::time_us() - t0 < 10_000_000 {
                    plat::sleep_ms(10);
                }
                conn.close(h3::H3_NO_ERROR, "bye");
                conn.wait_closed();
                return;
            }
        }),
    );
    let tls3 = netio::tls::ClientConfig::new(netio::tls::Trust::Anchors(alloc::vec![p.ca.clone()]), "localhost");
    // (a send buffer of 8 KB too: open waits for the server to take the body, not only for the
    // buffer to hold it)
    let mut o = netio::quic::Options::default();
    o.timeout_ms = 1500;
    o.quic.send_buffer = 8192;
    let out = match netio::h3::H3Client::connect(&at, tls3, o) {
        Ok(c3) => {
            let rq = netio::h2::request_fields("POST", "https", "localhost", "/up", &netio::http::Headers::new());
            let deadline = Some(plat::time_us() + 20_000_000);
            let t0 = plat::time_us();
            let opened = c3.open(&rq, &alloc::vec![b'u'; 128 << 10], deadline);
            let ms = (plat::time_us() - t0) / 1000;
            let head = opened.as_ref().ok().map(|id| c3.head(*id, deadline).map(|(s, _)| s).map_err(|e| e.1));
            Some((opened, head, ms))
        }
        Err(_) => None,
    };
    // the server lets go now (also after a failure)
    done.store(true, core::sync::atomic::Ordering::SeqCst);
    if let Some(th) = th {
        th.join();
    }
    out.map(|(o, h, ms)| (o, h, ms, whole.load(core::sync::atomic::Ordering::SeqCst)))
}

pub fn serve(port: u16) -> i32 {
    let p = crate::tlst::pki(79);
    if let Some(dir) = plat::arg_value("--tls") {
        if !plat::write_file(&plat::fs::join(&dir, "ca.pem"), netio::pem::encode("CERTIFICATE", &p.ca.der).as_bytes()) {
            return 1;
        }
    }
    let Some(srv) = h3_server(&p, port) else { return 1 };
    plat::write_stdout(format!("ready {}\n", srv.local_addr().port).as_bytes());
    loop {
        plat::sleep_ms(60_000);
    }
}

/// --h3-client https://host:port/path [more paths] [--ca FILE]: GETs over HTTP/3; prints
/// "path len sha256 status" per answer
pub fn client(url: &str) -> i32 {
    let Some(u) = netio::Url::parse(url) else { return 2 };
    let args = plat::args();
    // the first request's target with its query (path() would drop it)
    let mut paths: Vec<String> = alloc::vec![if u.target.is_empty() { String::from("/") } else { u.target.clone() }];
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
    // the crate's resolver (plat's alone knows only literals and loopback names on Linux)
    let Ok(addrs) = netio::dns::resolve(&u.host, u.port) else { return 3 };
    let Some(addr) = addrs.iter().find(|a| matches!(a.ip, plat::net::IpAddr::V4(_))).or(addrs.first()).copied() else { return 3 };
    let tls = netio::tls::ClientConfig::new(trust, &u.host);
    let c = match netio::h3::H3Client::connect(&addr, tls, netio::quic::Options::default()) {
        Ok(c) => c,
        Err(e) => {
            plat::write_stdout(format!("connect: {}\n", e).as_bytes());
            return 1;
        }
    };
    let mut out = String::new();
    let mut ok = true;
    for p in &paths {
        let h = netio::http::Headers::new();
        let fields = netio::h2::request_fields("GET", "https", &u.authority(), p, &h);
        let deadline = Some(plat::time_us() + 60_000_000);
        let r = c.open(&fields, &[], deadline).map_err(|e| format!("{}", e.0)).and_then(|id| {
            // the stream goes whatever came (an error of head or body too: the next path uses
            // the same connection)
            let r = (|| {
                let (status, _) = c.head(id, deadline).map_err(|e| format!("{}", e.0))?;
                let mut b = Vec::new();
                c.body(id, 64 << 20, deadline, &mut |x| {
                    b.extend_from_slice(x);
                    true
                })
                .map_err(|e| format!("{}", e))?;
                Ok::<_, String>((status, b))
            })();
            c.finish(id);
            r
        });
        match r {
            Ok((s, b)) => out.push_str(&format!("{} {} {} {}\n", p, b.len(), crypto::hex(&crypto::sha256(&b)), s)),
            Err(e) => {
                out.push_str(&format!("{} error {}\n", p, e));
                ok = false;
            }
        }
    }
    plat::write_stdout(out.as_bytes());
    if ok { 0 } else { 1 }
}

fn hexs(b: &[u8]) -> String {
    crypto::hex(b)
}

/// hex as it is, or None (an empty string is no bytes, not an error)
fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.is_empty() { Some(Vec::new()) } else { crypto::unhex(s) }
}

/// "name=value;..." in hex, or None for a field that does not read (an empty value is one)
fn parse_list(s: &str) -> Option<Vec<Field>> {
    s.split(';').filter(|x| !x.is_empty()).map(|p| p.split_once('=').and_then(|(n, v)| Some(Field::new(&unhex(n)?, &unhex(v)?)))).collect()
}

fn show_list(f: &[Field]) -> String {
    f.iter().map(|x| format!("{}={}", hexs(&x.name), hexs(&x.value))).collect::<Vec<_>>().join(";")
}

/// --qpack-tool: lines on stdin, each answered by lines and a "." line, for pylsqpack:
///   settings CAP BLOCKED      our encoder learns the peer's table -> instr HEX
///   encode STREAM LIST        our encoder -> instr HEX, block HEX
///   decoder HEX               the peer decoder's stream into our encoder
///   enc HEX                   the peer encoder's stream into our decoder -> fields of
///                             sections it unblocked, dinstr HEX
///   dec STREAM HEX            our decoder -> fields STREAM LIST | blocked STREAM | error, dinstr HEX
/// LIST: hexname=hexvalue;...
pub fn qpack_tool() -> i32 {
    let mut e = Encoder::new(4096);
    let mut d = Decoder::new(4096, 16, 1 << 20);
    let mut pending = Vec::new();
    let mut buf = [0u8; 65536];
    loop {
        let Some(nl) = pending.iter().position(|b| *b == b'\n') else {
            match plat::read_stdin(&mut buf) {
                Ok(0) if pending.is_empty() => return 0,
                // a last line without its end: read as one
                Ok(0) => {
                    pending.push(b'\n');
                    continue;
                }
                // a broken input is no clean end: the caller sees an error status
                Err(_) => {
                    plat::write_stdout(b"error reading stdin\n");
                    return 1;
                }
                Ok(n) => {
                    pending.extend_from_slice(&buf[..n]);
                    continue;
                }
            }
        };
        let line: Vec<u8> = pending.drain(..=nl).collect();
        // only the line's end goes: "decoder " keeps its empty argument (no bytes)
        let line = String::from(String::from_utf8_lossy(&line).trim_end_matches(['\n', '\r']));
        let w: Vec<&str> = line.split(' ').collect();
        let mut out = String::new();
        match w.as_slice() {
            // input that does not read is an error of the command, the QPACK state untouched
            // (numbers too: none taken as 0)
            ["settings", cap, blocked] => match (cap.parse::<u64>(), blocked.parse::<u64>()) {
                (Ok(c), Ok(b)) => {
                    e.set_peer(c, b);
                    out.push_str(&format!("instr {}\n", hexs(&e.take_instructions())));
                }
                _ => out.push_str("error bad number\n"),
            },
            // a list (empty: none given), nothing after it
            ["encode", _, _, _, ..] => out.push_str("error bad arguments\n"),
            ["encode", stream, rest @ ..] => match (stream.parse::<u64>(), parse_list(rest.first().copied().unwrap_or(""))) {
                (Ok(sid), Some(l)) => {
                    let mut b = Vec::new();
                    e.encode(sid, &l, &mut b);
                    out.push_str(&format!("instr {}\nblock {}\n", hexs(&e.take_instructions()), hexs(&b)));
                }
                (Err(_), _) => out.push_str("error bad number\n"),
                (_, None) => out.push_str("error bad hex\n"),
            },
            ["decoder", h] => match unhex(h) {
                Some(b) => {
                    if let Err(x) = e.on_decoder(&b) {
                        out.push_str(&format!("error {:?}\n", x));
                    }
                }
                None => out.push_str("error bad hex\n"),
            },
            ["enc", h] => match unhex(h) {
                None => out.push_str("error bad hex\n"),
                Some(bytes) => {
                match d.on_encoder(&bytes) {
                    Err(x) => out.push_str(&format!("error {:?}\n", x)),
                    Ok(()) => {
                        for s in d.unblocked() {
                            match d.decode(s, &[]) {
                                Ok(Decoded::Fields(f)) => out.push_str(&format!("fields {} {}\n", s, show_list(&f))),
                                other => out.push_str(&format!("error {:?}\n", other)),
                            }
                        }
                    }
                }
                out.push_str(&format!("dinstr {}\n", hexs(&d.take_instructions())));
                }
            },
            ["dec", stream, h] => {
                let Ok(s) = stream.parse::<u64>() else {
                    out.push_str("error bad number\n.\n");
                    plat::write_stdout(out.as_bytes());
                    continue;
                };
                let Some(bytes) = unhex(h) else {
                    out.push_str("error bad hex\n.\n");
                    plat::write_stdout(out.as_bytes());
                    continue;
                };
                match d.decode(s, &bytes) {
                    Ok(Decoded::Fields(f)) => out.push_str(&format!("fields {} {}\n", s, show_list(&f))),
                    Ok(Decoded::Blocked) => out.push_str(&format!("blocked {}\n", s)),
                    Err(x) => out.push_str(&format!("error {:?}\n", x)),
                }
                out.push_str(&format!("dinstr {}\n", hexs(&d.take_instructions())));
            }
            _ => out.push_str("error unknown command\n"),
        }
        out.push_str(".\n");
        plat::write_stdout(out.as_bytes());
    }
}
