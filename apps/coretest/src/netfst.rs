// netfst -- lib/netfs (WebDAV: netfsdavt.rs, SFTP: netfssftpt.rs): SigV4 against the four examples of AWS's S3 documentation (GET with a
// range, PUT, a sub-resource, a listing with a query), then netfs::s3::Bucket against s3srv:
// objects with keys of any letter, ranges (also past the end and empty), HEAD, DELETE, listings
// in pages with a delimiter -- and the faults: a body cut short (tried again; without tries an
// error, never short data), an answer without length, a PUT left unanswered, SlowDown, a
// server that stays down (tried as often as Retry says), a range ignored or wrong, listings
// cut short, looping, broken, outside their prefix or without IsTruncated, a last page without
// Date, a clock an hour off (RequestTimeTooSkewed, then the server's time, kept), a wrong secret,
// a bucket that is not there (also for HEAD); keys URL-encoded in listings (a control character
// lists); HTTP dates read strictly.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use netfs::s3::{Bucket, Config};
use netfs::sigv4::{self, Credentials};
use netfs::{Error, Retry};
use netio::client::Client;

use crate::s3srv::{Fault, S3Srv, ACCESS, BUCKET, SECRET};
use crate::T;

pub fn run(t: &mut T) {
    vectors(t);
    let Some(srv) = S3Srv::start() else {
        t.check("s3: the test server starts", false);
        return;
    };
    objects(t, &srv);
    listings(t, &srv);
    faults(t, &srv);
    drop(srv);
    crate::netfsdavt::run(t);
    crate::netfssftpt::run(t);
}

fn hs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(n, v)| (String::from(*n), String::from(*v))).collect()
}

// AWS's examples (Signature Version 4, "transferring payload in a single chunk"): the bucket
// examplebucket, the documented key pair, 2013-05-24, us-east-1
fn vectors(t: &mut T) {
    let c = Credentials::new("AKIAIOSFODNN7EXAMPLE", "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY");
    let date = "20130524T000000Z";
    let host = "examplebucket.s3.amazonaws.com";
    let sig = |a: &str| String::from(a.rsplit("Signature=").next().unwrap_or(""));
    // GET /test.txt with a range
    let h = hs(&[("Host", host), ("Range", "bytes=0-9"), ("x-amz-content-sha256", sigv4::EMPTY_SHA256), ("x-amz-date", date)]);
    let r = sigv4::Request { method: "GET", path: "/test.txt", query: &[], headers: &h, payload_hash: sigv4::EMPTY_SHA256 };
    t.eq(
        "sigv4: the canonical request of GET Object",
        sigv4::canonical_request(&r),
        format!("GET\n/test.txt\n\nhost:{}\nrange:bytes=0-9\nx-amz-content-sha256:{}\nx-amz-date:{}\n\nhost;range;x-amz-content-sha256;x-amz-date\n{}", host, sigv4::EMPTY_SHA256, date, sigv4::EMPTY_SHA256),
    );
    let a = sigv4::sign(&c, &r, date, "us-east-1", "s3");
    t.eq("sigv4: GET Object", sig(&a), String::from("f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"));
    t.check("sigv4: the Authorization header's other parts", a.starts_with("AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, Signature="));
    // PUT /test$file.text (the path encoded once), a Date header and a storage class signed too
    let body = b"Welcome to Amazon S3.";
    let payload = crypto::hex(&crypto::sha256(body));
    t.eq("sigv4: the payload hash of PUT Object", payload.as_str(), "44ce7dd67c959e0d3524ffac1771dfbba87d2b6b4b4e99e42034a8b803f8b072");
    let path = format!("/{}", sigv4::uri_encode("test$file.text", true));
    let h = hs(&[("Host", host), ("Date", "Fri, 24 May 2013 00:00:00 GMT"), ("x-amz-date", date), ("x-amz-storage-class", "REDUCED_REDUNDANCY"), ("x-amz-content-sha256", &payload)]);
    let r = sigv4::Request { method: "PUT", path: &path, query: &[], headers: &h, payload_hash: &payload };
    t.eq("sigv4: PUT Object", sig(&sigv4::sign(&c, &r, date, "us-east-1", "s3")), String::from("98ad721746da40c64f1a55b78f14c238d841ea1380cd77a1b5971af0ece108bd"));
    // GET /?lifecycle: a query parameter without a value
    let h = hs(&[("Host", host), ("x-amz-date", date), ("x-amz-content-sha256", sigv4::EMPTY_SHA256)]);
    let q = [(String::from("lifecycle"), String::new())];
    let r = sigv4::Request { method: "GET", path: "/", query: &q, headers: &h, payload_hash: sigv4::EMPTY_SHA256 };
    t.eq("sigv4: GET Bucket lifecycle", sig(&sigv4::sign(&c, &r, date, "us-east-1", "s3")), String::from("fea454ca298b7da1c68078a5d1bdbfbbe0d65c699e0f91ac7a200a0136783543"));
    // GET /?max-keys=2&prefix=J: given out of order, signed sorted
    let q = [(String::from("prefix"), String::from("J")), (String::from("max-keys"), String::from("2"))];
    let r = sigv4::Request { method: "GET", path: "/", query: &q, headers: &h, payload_hash: sigv4::EMPTY_SHA256 };
    t.eq("sigv4: GET Bucket (list objects)", sig(&sigv4::sign(&c, &r, date, "us-east-1", "s3")), String::from("34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"));
    t.eq("sigv4: the query sorted and encoded", sigv4::canonical_query(&[(String::from("b"), String::from("x y/z")), (String::from("a"), String::from("1+1"))]), String::from("a=1%2B1&b=x%20y%2Fz"));
    t.eq("sigv4: amz_date", sigv4::amz_date(1_369_353_600), String::from("20130524T000000Z"));
    t.eq("sigv4: a path keeps its slashes, encodes the rest", sigv4::uri_encode("a b/ü~.-_", true), String::from("a%20b/%C3%BC~.-_"));
    t.check("sigv4: Debug leaves the secret out", !format!("{:?}", c).contains("wJalr"));
}

/// a bucket of the test server (`page`: keys a listing asks for per page, 0 the server's)
pub fn bucket(srv: &S3Srv, secret: &str, retry: Retry) -> Bucket {
    let mut c = Client::new();
    c.timeout_ms = 5000;
    let cfg = Config::path_style(srv.endpoint(), "us-east-1", BUCKET, Credentials::new(ACCESS, secret));
    Bucket::new(cfg, c).with_retry(retry)
}

fn quick() -> Retry {
    Retry { attempts: 4, first_ms: 10, max_ms: 40 }
}

fn objects(t: &mut T, srv: &S3Srv) {
    let b = bucket(srv, SECRET, quick());
    let data: Vec<u8> = (0..100_000u32).map(|i| (i * 7 + i / 251) as u8).collect();
    t.check("s3: put", b.put("a/one.bin", &data).is_ok());
    t.eq("s3: stored as sent", srv.object("a/one.bin").map(|o| o.len()), Some(data.len()));
    t.eq("s3: get", b.get("a/one.bin").ok().flatten(), Some(data.clone()));
    t.eq("s3: get of a key that is not there", b.get("a/none"), Ok(None));
    t.eq("s3: a range", b.get_range("a/one.bin", 1000, 50).ok(), Some(Vec::from(&data[1000..1050])));
    t.eq("s3: a range past the end is shorter", b.get_range("a/one.bin", 99_990, 50).ok(), Some(Vec::from(&data[99_990..])));
    t.eq("s3: a range after the end is empty", b.get_range("a/one.bin", 100_000, 10), Ok(Vec::new()));
    t.eq("s3: an empty range", b.get_range("a/one.bin", 5, 0), Ok(Vec::new()));
    t.eq("s3: a range of a key that is not there", b.get_range("a/none", 0, 10), Err(Error::NotFound));
    let h = b.head("a/one.bin");
    t.check("s3: head", h.as_ref().is_ok_and(|o| o.as_ref().is_some_and(|o| o.size == 100_000 && (o.modified - srv.now()).abs() < 5 && !o.etag.is_empty())));
    t.eq("s3: head of a key that is not there", b.head("a/none"), Ok(None));
    // keys with spaces, '+', '%', letters beyond ASCII: signed and stored as they are
    let odd = "a/b c+d%20€ ü/x.bin";
    t.check("s3: a key of any letter", b.put(odd, b"odd").is_ok() && srv.object(odd).as_deref() == Some(&b"odd"[..]) && b.get(odd).ok().flatten().as_deref() == Some(&b"odd"[..]));
    t.check("s3: ... and listed as it is", b.list("a/b", None).is_ok_and(|l| l.objects.iter().any(|o| o.key == odd)));
    // XML 1.0 cannot carry a control character: the listing asks for URL-encoded keys
    let ctl = "a/ctl\u{1}key";
    let stored = b.put(ctl, b"c").is_ok();
    let l = b.list("a/ctl", None);
    t.check(&format!("s3: a key with a control character: listed, URL-encoded on the way ({:?})", l.as_ref().err()), stored && l.is_ok_and(|l| l.objects.len() == 1 && l.objects[0].key == ctl));
    t.check("s3: an empty object", b.put("a/empty", b"").is_ok() && b.get("a/empty") == Ok(Some(Vec::new())) && b.get_range("a/empty", 0, 10) == Ok(Vec::new()));
    t.check("s3: delete", b.delete("a/empty").is_ok() && srv.object("a/empty").is_none());
    t.check("s3: delete of a key that is not there", b.delete("a/empty").is_ok());
    t.check("s3: replace", b.put("a/one.bin", b"new").is_ok() && b.get("a/one.bin") == Ok(Some(b"new".to_vec())));
}

fn listings(t: &mut T, srv: &S3Srv) {
    let b = bucket(srv, SECRET, quick());
    for i in 0..7 {
        let _ = b.put(&format!("l/k{}", i), b"x");
    }
    for d in ["l/d1/a", "l/d1/b", "l/d2/c"] {
        let _ = b.put(d, b"yy");
    }
    srv.set_page(2);
    let before = srv.lists();
    let l = b.list("l/", None);
    let keys = |l: &netfs::s3::Listing| {
        let mut k: Vec<String> = l.objects.iter().map(|o| o.key.clone()).collect();
        k.sort();
        k
    };
    let all: Vec<String> = ["l/d1/a", "l/d1/b", "l/d2/c", "l/k0", "l/k1", "l/k2", "l/k3", "l/k4", "l/k5", "l/k6"].iter().map(|k| String::from(*k)).collect();
    t.check("s3: a listing in pages of 2", l.as_ref().is_ok_and(|l| keys(l) == all && l.prefixes.is_empty()));
    t.eq("s3: ... five pages", srv.lists() - before, 5);
    t.check("s3: ... sizes and times", l.as_ref().is_ok_and(|l| l.objects.iter().all(|o| (o.size == 1 || o.size == 2) && (o.modified - srv.now()).abs() < 5)));
    t.check("s3: ... the server's clock", l.as_ref().is_ok_and(|l| l.server_time.is_some_and(|s| (s - srv.now()).abs() < 5)));
    let l = b.list("l/", Some("/"));
    t.check("s3: with a delimiter: keys and common prefixes", l.as_ref().is_ok_and(|l| keys(l) == all[3..] && l.prefixes == ["l/d1/", "l/d2/"]));
    srv.fault(Fault::DeepPrefix);
    t.check("s3: a common prefix two levels down is refused", matches!(b.list("l/", Some("/")), Err(Error::Protocol(_))));
    // a delimiter right after the prefix: S3 groups up to the first one after it ("dd//")
    let _ = b.put("dd//a", b"a");
    let l = b.list("dd/", Some("/"));
    t.check(&format!("s3: a delimiter right after the prefix gives a common prefix of its own ({:?})", l), l.as_ref().is_ok_and(|l| l.prefixes == ["dd//"] && l.objects.is_empty()));
    let _ = b.delete("dd//a");
    srv.fault(Fault::DupInPage);
    t.check("s3: a page that names a key twice (KeyCount counting both): an error", matches!(b.list_page("l/", None, 0, None), Err(Error::Protocol(_))));
    // a later page that names a key of the page before again (in place of one it leaves out):
    // an error, though every page's KeyCount matches
    srv.sticky(Fault::DupLater);
    let r = b.list("l/", None);
    srv.clear();
    t.check(&format!("s3: a key named twice across pages: an error ({:?})", r.as_ref().err()), matches!(r, Err(Error::Protocol(_))));
    // an object whose key is the prefix itself, ending with the delimiter, on a page of its own:
    // the keys after it are still listed
    let _ = b.put("q/", b"q");
    let _ = b.put("q/b", b"b");
    srv.set_page(1);
    let r = b.list("q/", Some("/"));
    srv.set_page(2);
    t.check(&format!("s3: an object named as the prefix, then one below it, in pages of 1 ({:?})", r.as_ref().map(|l| l.objects.len())), r.is_ok_and(|l| l.objects.len() == 2));
    t.check("s3: a prefix nothing has", b.list("nothing/", None).is_ok_and(|l| l.objects.is_empty()));
    srv.set_page(2);
    srv.sticky(Fault::NoDateLater);
    let l = b.list("l/", None);
    srv.clear();
    t.check(&format!("s3: the last page without Date: no server time (not the first page's) ({:?})", l.as_ref().map(|l| l.server_time)), l.as_ref().is_ok_and(|l| l.server_time.is_none()));
    // HTTP dates as a sender must write them; a field out of range is no time
    let good = netfs::http_time("Sun, 06 Nov 1994 08:49:37 GMT");
    t.eq("s3: an HTTP date", good, Some(784_111_777));
    // (the two older forms a recipient reads too, RFC 9110 5.6.7)
    t.eq("s3: an HTTP date in RFC 850's form", netfs::http_time("Sunday, 06-Nov-94 08:49:37 GMT"), Some(784_111_777));
    t.eq("s3: an HTTP date in asctime's form", netfs::http_time("Sun Nov  6 08:49:37 1994"), Some(784_111_777));
    for bad in ["Sun, 06 Nov 1994 9223372036854775807:00:00 GMT", "Sun, 06 Nov 99999999999999999999 08:49:37 GMT", "Sun, 06 Nov 1994 24:00:00 GMT", "Sun, 06 Nov 1994 08:60:00 GMT", "Sun, 06 Nov 1994 08:49:60 GMT", "Mon, 30 Feb 2026 08:00:00 GMT", "Sunday, 06-Nov-94 24:49:37 GMT", "Sun Nov 31 08:49:37 1994", "Sun Nov  6 08:49:37 19940", "Sun, 6 Nov 1994 08:49:37 GMT", "Sun, 06 Nov 1994 08:49:37 +0100"] {
        t.eq(&format!("s3: no HTTP date: {:?}", bad), netfs::http_time(bad), None);
    }
    let first = b.list_page("l/", None, 3, None);
    t.check("s3: one page and the token of the next", first.as_ref().is_ok_and(|(l, n)| l.objects.len() == 2 && n.is_some()));
    srv.set_page(1000);
}

fn faults(t: &mut T, srv: &S3Srv) {
    let b = bucket(srv, SECRET, quick());
    let none = bucket(srv, SECRET, Retry::NONE);
    let data: Vec<u8> = (0..50_000u32).map(|i| (i % 253) as u8).collect();
    let _ = b.put("f/obj", &data);
    srv.fault(Fault::CutGet);
    t.eq("faults: a body cut short is tried again", b.get("f/obj").ok().flatten(), Some(data.clone()));
    srv.fault(Fault::CutGet);
    t.check("faults: ... without tries: an error, not short data", matches!(none.get("f/obj"), Err(Error::Http(_))));
    srv.fault(Fault::NoLength);
    t.check("faults: an answer without length (it may have ended early) is refused", matches!(b.get("f/obj"), Err(Error::Protocol(_))));
    srv.fault(Fault::NoLength);
    t.check("faults: ... also a range", matches!(b.get_range("f/obj", 100, 10), Err(Error::Protocol(_))));
    // a 416 without its length: the object's size decides (inside: an error, past it: nothing)
    srv.fault(Fault::No416Length);
    t.check("faults: a 416 without its length for a range inside the object: an error", matches!(b.get_range("f/obj", 100, 10), Err(Error::Protocol(_))));
    srv.fault(Fault::No416Length);
    t.eq("faults: ... for a range past its end: nothing", b.get_range("f/obj", 60_000, 10), Ok(Vec::new()));
    srv.fault(Fault::BadModified);
    t.check("faults: a HEAD whose Last-Modified is no date: an error, not 1970", matches!(b.head("f/obj"), Err(Error::Protocol(_))));
    // a 404 with no body says nothing of which is missing, the key or the bucket: an error
    srv.fault(Fault::Bare404);
    t.check("faults: a GET answered 404 without an error code: an error, not 'no such key'", matches!(b.get("f/none"), Err(Error::Server { status: 404, .. })));
    srv.fault(Fault::Bare404);
    t.check("faults: ... a DELETE too", matches!(b.delete("f/none"), Err(Error::Server { status: 404, .. })));
    // a DELETE only accepted (202) with the object still there: not taken for done
    let _ = b.put("f/acc", b"a");
    srv.fault(Fault::DeleteAccepted);
    let r = b.delete("f/acc");
    t.check(&format!("faults: a DELETE answered 202 with the object still there: an error ({:?})", r), matches!(r, Err(Error::Server { status: 202, .. })) && srv.object("f/acc").is_some());
    // a write whose caller says no before the first try (cas: its lock lost while the body was
    // hashed) is not sent at all
    let before = srv.requests();
    let p = b.put_if("f/stop", b"s", &|| false);
    let dl = b.delete_if("f/acc", &|| false);
    t.check(&format!("faults: put_if and delete_if whose go says no before the first try: Stopped, nothing sent ({:?}, {:?}, {} requests)", p, dl, srv.requests() - before), p == Err(Error::Stopped) && dl == Err(Error::Stopped) && srv.requests() == before && srv.object("f/stop").is_none() && srv.object("f/acc").is_some());
    // signed requests over plain http to another machine are refused before they are sent (a
    // connection to 192.0.2.1, a documentation address, would time out instead)
    let mut c = Client::new();
    c.timeout_ms = 2000;
    let far = netio::url::Url::parse("http://192.0.2.1:9000/").map(|e| Bucket::new(Config::path_style(e, "us-east-1", "b", Credentials::new(ACCESS, SECRET)), c).with_retry(Retry::NONE));
    let r = far.as_ref().map(|f| f.get("x"));
    t.check(&format!("faults: a signed request over http to another machine: refused before it is sent ({:?})", r), matches!(r, Some(Err(Error::Http(netio::client::HttpError::Url(_))))));
    // an "HTTPS" set by hand: netio opens TLS for "https" alone, so it would go in the clear --
    // refused as plain http (sent, it would time out at the documentation address)
    let mut c = Client::new();
    c.timeout_ms = 2000;
    let shout = netio::url::Url::parse("https://192.0.2.1:9000/").map(|mut e| {
        e.scheme = String::from("HTTPS");
        Bucket::new(Config::path_style(e, "us-east-1", "b", Credentials::new(ACCESS, SECRET)), c).with_retry(Retry::NONE)
    });
    let r = shout.as_ref().map(|f| f.get("x"));
    t.check(&format!("faults: a signed request to an endpoint whose scheme is \"HTTPS\" (by hand): refused as plain http ({:?})", r), matches!(r, Some(Err(Error::Http(netio::client::HttpError::Url(_))))));
    // a bucket addressed by host before a loopback endpoint: the request goes to
    // "b.127.0.0.1", no host of this machine (a proxy would take it) -- refused
    let mut cfg = Config::path_style(srv.endpoint(), "us-east-1", "b", Credentials::new(ACCESS, SECRET));
    cfg.path_style = false;
    let r = Bucket::new(cfg, Client::new()).with_retry(Retry::NONE).get("x");
    t.check(&format!("faults: a bucket by host before a loopback endpoint over http: refused (the request's host is not this machine) ({:?})", r), matches!(r, Err(Error::Http(netio::client::HttpError::Url(_)))));
    srv.fault(Fault::DropPut);
    t.check("faults: a PUT left unanswered is tried again", b.put("f/p1", b"p1").is_ok() && srv.object("f/p1").as_deref() == Some(&b"p1"[..]));
    srv.fault(Fault::DropPut);
    t.check("faults: ... without tries: an error, nothing stored", none.put("f/p2", b"p2").is_err() && srv.object("f/p2").is_none());
    srv.fault(Fault::SlowDown);
    srv.fault(Fault::SlowDown);
    t.check("faults: SlowDown twice, then the answer", b.get("f/obj").ok().flatten().as_deref() == Some(&data[..]) && srv.faults_used());
    srv.sticky(Fault::Down);
    let before = srv.requests();
    let r = b.get("f/obj");
    t.check(&format!("faults: a server that stays down: the error after 4 tries ({:?}, {})", r, srv.requests() - before), matches!(&r, Err(Error::Server { status: 500, code, .. }) if code == "InternalError") && srv.requests() - before == 4);
    srv.clear();
    srv.fault(Fault::IgnoreRange);
    t.eq("faults: a server that ignores Range: the range cut here", b.get_range("f/obj", 100, 10).ok(), Some(Vec::from(&data[100..110])));
    srv.fault(Fault::WrongRange);
    t.check("faults: a range that is not the one asked for is refused", matches!(b.get_range("f/obj", 100, 10), Err(Error::Protocol(_))));
    srv.fault(Fault::ShortRange);
    t.check("faults: a range answered short before the object ends (bytes 100-104/50000) is refused", matches!(b.get_range("f/obj", 100, 10), Err(Error::Protocol(_))));
    t.eq("faults: ... short where the object ends is fine", b.get_range("f/obj", 49_995, 10).ok(), Some(Vec::from(&data[49_995..])));
    srv.fault(Fault::EchoRange);
    t.eq("faults: a range that ends at u64::MAX, answered exactly: taken (as the request asked for it)", b.get_range("f/obj", u64::MAX - 9, 10).map(|d| d.len()), Ok(10));
    srv.fault(Fault::Bad416);
    t.check("faults: a 416 that names a length past the range's start is refused, not taken for the end", matches!(b.get_range("f/obj", 100, 10), Err(Error::Protocol(_))));
    for i in 0..5 {
        let _ = b.put(&format!("g/{}", i), b"g");
    }
    srv.set_page(2);
    for (f, what) in [
        (Fault::NoToken, "IsTruncated without a token"),
        (Fault::CutXml, "XML that ends in the middle"),
        (Fault::Outside, "a key outside the prefix"),
        (Fault::NoTruncated, "no IsTruncated"),
        (Fault::ShortCount, "a KeyCount that counts an entry it left out"),
        (Fault::ListNoLength, "no Content-Length (whole, but nothing says so)"),
        (Fault::OtherPrefix, "an empty page for another prefix"),
    ] {
        srv.fault(f);
        t.check(&format!("faults: a listing with {}: an error, not a part of it", what), matches!(b.list("g/", None), Err(Error::Protocol(_))));
    }
    t.check("faults: ... an empty listing of its own prefix is fine", b.list("nothing/", None).is_ok_and(|l| l.objects.is_empty() && l.prefixes.is_empty()));
    let _ = b.put("elsewhere/x", b"x");
    srv.fault(Fault::OtherPrefix);
    t.check("faults: ... a page for another prefix also where the prefix asked for is \"elsewhere/\"", matches!(b.list("elsewhere/", None), Err(Error::Protocol(_))));
    let _ = b.delete("elsewhere/x");
    // the last page, where nothing says there is more: KeyCount is all that tells
    srv.set_page(1000);
    srv.fault(Fault::ShortCount);
    t.check("faults: a single page whose KeyCount counts an entry it left out: an error", matches!(b.list("g/", None), Err(Error::Protocol(_))));
    srv.fault(Fault::ShortCount);
    t.check("faults: ... also with a delimiter (KeyCount counts the common prefixes too)", matches!(b.list("", Some("/")), Err(Error::Protocol(_))));
    t.check("faults: ... and a whole one with a delimiter is fine", b.list("", Some("/")).is_ok_and(|l| !l.prefixes.is_empty()));
    srv.set_page(2);
    srv.sticky(Fault::SameToken);
    t.check("faults: a listing that names the same token again: an error, not a loop", matches!(b.list("g/", None), Err(Error::Protocol(_))));
    srv.clear();
    srv.set_page(1000);
    t.check("faults: the listing whole again", b.list("g/", None).is_ok_and(|l| l.objects.len() == 5));
    // the clock: the server an hour ahead refuses the time, gives its own, the bucket goes on
    srv.set_clock(3600);
    let skew = bucket(srv, SECRET, Retry::NONE);
    t.eq("faults: a clock an hour off: the server's time taken (RequestTimeTooSkewed)", skew.get("f/obj").ok().flatten().map(|d| d.len()), Some(data.len()));
    let before = srv.requests();
    t.check("faults: ... and kept for the next request (one request, not refused first)", skew.put("f/clock", b"c").is_ok() && srv.requests() - before == 1);
    srv.set_clock(0);
    // Config::aws puts region and bucket into the host name: anything else is refused, or the
    // signed requests could go elsewhere
    let creds = || Credentials::new(ACCESS, SECRET);
    t.check("faults: Config::aws: a region and a bucket as S3 names them", Config::aws("eu-central-1", "my-backups.2026", creds()).is_some_and(|c| c.endpoint.host == "s3.eu-central-1.amazonaws.com"));
    for (region, bucket) in [("evil.example/x", "b-ok"), ("x@host", "b-ok"), ("EU-1", "b-ok"), ("", "b-ok"), ("eu-1", "a/b"), ("eu-1", "u@h"), ("eu-1", "ab"), ("eu-1", "Upper"), ("eu-1", "a..bc"), ("eu-1", "-abc"), ("eu-1", "abc-"), ("eu-1", "192.168.1.1")] {
        t.check(&format!("faults: Config::aws({:?}, {:?}): refused", region, bucket), Config::aws(region, bucket, creds()).is_none());
    }
    let wrong = bucket(srv, "not the secret", quick());
    t.check("faults: a wrong secret: Denied", matches!(wrong.get("f/obj"), Err(Error::Denied(c)) if c == "SignatureDoesNotMatch"));
    let mut c = Client::new();
    c.timeout_ms = 5000;
    let gone = Bucket::new(Config::path_style(srv.endpoint(), "us-east-1", "other", Credentials::new(ACCESS, SECRET)), c).with_retry(quick());
    t.check("faults: a bucket that is not there: an error for get, delete and list, not 'no object'", matches!(gone.get("x"), Err(Error::Server { status: 404, .. })) && gone.delete("x").is_err() && gone.list("", None).is_err());
    t.check(&format!("faults: ... and for head and an empty range ({:?})", gone.head("x")), matches!(gone.head("x"), Err(Error::Server { status: 404, .. })) && matches!(gone.get_range("x", 0, 0), Err(Error::Server { status: 404, .. })));
    // HEAD's 404 asked again by a GET that fails: an error, never "no such key"
    let mut c = Client::new();
    c.timeout_ms = 5000;
    let gone_once = Bucket::new(Config::path_style(srv.endpoint(), "us-east-1", "other", Credentials::new(ACCESS, SECRET)), c).with_retry(Retry::NONE);
    srv.fault(Fault::GetBusy);
    let r = gone_once.head("x");
    t.check(&format!("faults: HEAD's 404, the GET asking again answered 503: an error ({:?})", r), matches!(r, Err(Error::Server { status: 503, .. })));
}
