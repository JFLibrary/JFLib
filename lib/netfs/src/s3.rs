// s3 -- a bucket of Amazon S3 or of a service with its API (MinIO, Ceph RGW, Garage, Cloudflare
// R2, rclone serve s3, ...), signed with SigV4
//
//   Config::aws(region, bucket, credentials)   https://BUCKET.s3.REGION.amazonaws.com (path
//                                              style for bucket names with a '.': TLS)
//   Config::path_style(endpoint, region, bucket, credentials)   ENDPOINT/BUCKET/KEY
//   Bucket::new(config, client) / .with_retry(Retry) / .with_page(max_keys)
//   bucket.get(key) -> Option<bytes>           None: no such key
//   bucket.get_range(key, off, len) -> bytes   fewer only where the object ends; NotFound
//   bucket.head(key) -> Option<Object>         size, modification time, ETag
//   bucket.put(key, data)                      one PUT; the body's SHA-256 is signed, so a body
//                                              cut short on the way is refused by the server
//   bucket.delete(key)                         a key that is not there is fine
//   bucket.list(prefix, delimiter) -> Listing  ListObjectsV2, every page: objects (key, size,
//                                              time, ETag), common prefixes, the server's clock
//
// What S3 promises and this relies on: a PUT is atomic (a reader sees the old object or the
// whole new one, never a part) and S3 has strong read-after-write consistency for PUT, DELETE
// and LIST since December 2020 (a listing after a PUT or a DELETE that returned shows it).
//
// Answers are checked: a GET body must have its length (Content-Length or chunked, never "up
// to the end of the connection"), a 206 must carry the Content-Range asked for (shorter only
// where the object's length it names ends), a 416 that names a length must name one the range
// starts after, a 200 to a ranged GET (a server that ignores Range) is cut here; a listing's
// every key must start with the prefix (and hold no delimiter beyond it), IsTruncated must be
// there, a KeyCount must match the entries, a truncated page must name a continuation token
// that no page before named -- anything else is Error::Protocol,
// never a listing that only looks whole.  404 is NotFound for objects, but NoSuchBucket is an
// error (a bucket that is gone is not an empty one).
//
// Time: requests carry x-amz-date from the local clock.  A server that refuses it
// (RequestTimeTooSkewed) gives its own in Date; the bucket keeps the difference and tries again.
// Transient failures are tried again by the bucket's Retry (all of its requests are idempotent:
// GET, HEAD, PUT of the same bytes, DELETE).

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use formats::xml;
use netio::client::Client;
use netio::http::{Headers, Response};
use netio::url::Url;
use plat::sync::Mutex;

use crate::sigv4::{self, Credentials};
use crate::{http_time, protocol, status_text, Error, Result, Retry};

/// where a bucket is and how to sign for it
#[derive(Clone, Debug)]
pub struct Config {
    /// the service: scheme, host and port ("https://s3.eu-central-1.amazonaws.com",
    /// "http://127.0.0.1:9000"); its path is not used
    pub endpoint: Url,
    /// the region signed for ("us-east-1" where the service has no regions)
    pub region: String,
    pub bucket: String,
    /// ENDPOINT/BUCKET/KEY; false: BUCKET.ENDPOINT/KEY (virtual-hosted)
    pub path_style: bool,
    pub credentials: Credentials,
}

impl Config {
    /// A bucket of Amazon S3 in a region.  None for a region that is not lower-case letters,
    /// digits and '-' or a bucket name outside S3's rules (3 to 63 lower-case letters, digits,
    /// '.' and '-'): both go into the host name, and anything else could send the signed
    /// requests elsewhere.
    pub fn aws(region: &str, bucket: &str, credentials: Credentials) -> Option<Config> {
        let label = |s: &str, dot: bool| s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || (dot && b == b'.'));
        if region.is_empty() || !label(region, false) || !(3..=63).contains(&bucket.len()) || !label(bucket, true) {
            return None;
        }
        let endpoint = Url::parse(&format!("https://s3.{}.amazonaws.com/", region))?;
        // a bucket name with a dot does not match the wildcard certificate as a host name
        Some(Config { endpoint, region: String::from(region), bucket: String::from(bucket), path_style: bucket.contains('.'), credentials })
    }

    /// a bucket addressed as ENDPOINT/BUCKET/KEY (MinIO, Ceph, Garage, local test servers)
    pub fn path_style(endpoint: Url, region: &str, bucket: &str, credentials: Credentials) -> Config {
        Config { endpoint, region: String::from(region), bucket: String::from(bucket), path_style: true, credentials }
    }
}

/// an object as a listing or a HEAD shows it
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Object {
    pub key: String,
    pub size: u64,
    /// when it was written, seconds since 1970 by the server's clock
    pub modified: i64,
    pub etag: String,
}

/// what list found
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub objects: Vec<Object>,
    /// the common prefixes (with a delimiter: the "folders" below the prefix)
    pub prefixes: Vec<String>,
    /// the server's clock when the last page was answered (its Date), seconds since 1970
    pub server_time: Option<i64>,
}

/// what an answer's XML may hold at most (a page of 1000 keys is about 300 KB)
const LIST_LIMITS: xml::Limits = xml::Limits { bytes: 64 << 20, nodes: 2_000_000, depth: 16 };

/// a request as the bucket sends it
struct Call<'a> {
    method: &'a str,
    /// None: the bucket itself
    key: Option<&'a str>,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: &'a [u8],
}

impl<'a> Call<'a> {
    fn new(method: &'a str, key: Option<&'a str>) -> Call<'a> {
        Call { method, key, query: Vec::new(), headers: Vec::new(), body: &[] }
    }
}

/// a bucket: every call is a signed request over the client
pub struct Bucket {
    cfg: Config,
    client: Client,
    retry: Retry,
    /// max-keys of a listing's page (0: the server's own, 1000 on S3)
    page: u32,
    /// seconds the server's clock is ahead of ours (learnt from RequestTimeTooSkewed)
    skew: Mutex<i64>,
}

impl Bucket {
    /// a bucket over `client` (its redirects and its decoding of Content-Encoding are turned
    /// off; TLS, proxy, pool, timeouts and max_body stay the caller's)
    pub fn new(cfg: Config, mut client: Client) -> Bucket {
        client.redirects = 0;
        client.decode = false;
        Bucket { cfg, client, retry: Retry::default(), page: 0, skew: Mutex::new(0) }
    }

    pub fn with_retry(mut self, r: Retry) -> Bucket {
        self.retry = r;
        self
    }

    /// the keys a page of a listing asks for (0: the server's choice)
    pub fn with_page(mut self, max_keys: u32) -> Bucket {
        self.page = max_keys;
        self
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// "s3://bucket" (for messages)
    pub fn location(&self) -> String {
        format!("s3://{}", self.cfg.bucket)
    }

    // the host and the encoded path of a key (None: the bucket)
    fn place(&self, key: Option<&str>) -> (String, String) {
        let e = &self.cfg.endpoint;
        let key = key.map(|k| sigv4::uri_encode(k, true));
        if self.cfg.path_style {
            let b = sigv4::uri_encode(&self.cfg.bucket, false);
            (e.host.clone(), match key {
                Some(k) => format!("/{}/{}", b, k),
                None => format!("/{}", b),
            })
        } else {
            (format!("{}.{}", self.cfg.bucket, e.host), format!("/{}", key.unwrap_or_default()))
        }
    }

    // one try of a call
    fn once(&self, c: &Call, payload: &str) -> Result<Response> {
        let (host, path) = self.place(c.key);
        let url = Url { scheme: self.cfg.endpoint.scheme.clone(), host, port: self.cfg.endpoint.port, target: String::new() };
        let now = plat::unix_time_ns().div_euclid(1_000_000_000).saturating_add(*self.skew.lock());
        let date = sigv4::amz_date(now);
        let mut h: Vec<(String, String)> = vec![
            (String::from("Host"), url.host_header()),
            (String::from("x-amz-content-sha256"), String::from(payload)),
            (String::from("x-amz-date"), date.clone()),
        ];
        if let Some(t) = &self.cfg.credentials.session_token {
            h.push((String::from("x-amz-security-token"), t.clone()));
        }
        h.extend(c.headers.iter().cloned());
        let req = sigv4::Request { method: c.method, path: &path, query: &c.query, headers: &h, payload_hash: payload };
        let auth = sigv4::sign(&self.cfg.credentials, &req, &date, &self.cfg.region, "s3");
        let mut headers = Headers::new();
        for (n, v) in &h {
            headers.set(n, v);
        }
        headers.set("Authorization", &auth);
        let q = sigv4::canonical_query(&c.query);
        let url = Url { target: if q.is_empty() { path } else { format!("{}?{}", path, q) }, ..url };
        Ok(self.client.request(c.method, &url, &headers, c.body)?)
    }

    // a call with its tries again
    fn send(&self, c: &Call) -> Result<Response> {
        let payload = if c.body.is_empty() { String::from(sigv4::EMPTY_SHA256) } else { crypto::hex(&crypto::sha256(c.body)) };
        let mut tries = 0;
        let mut clock_fixed = false;
        loop {
            tries += 1;
            let r = self.once(c, &payload);
            let mut wait = true;
            let again = match &r {
                Err(Error::Http(e)) => Retry::net_transient(e),
                Err(_) => false,
                Ok(resp) if Retry::status_transient(resp.status) => true,
                Ok(resp) if resp.status == 400 => error_of(resp).0 == "RequestTimeout",
                Ok(resp) if resp.status == 403 && !clock_fixed && error_of(resp).0 == "RequestTimeTooSkewed" => {
                    // the server's time from its answer; once, and not counted as a try
                    match resp.headers.get("date").and_then(http_time) {
                        Some(t) => {
                            *self.skew.lock() = t - plat::unix_time_ns().div_euclid(1_000_000_000);
                            clock_fixed = true;
                            tries -= 1;
                            wait = false;
                            true
                        }
                        None => false,
                    }
                }
                Ok(_) => false,
            };
            if !again || tries >= self.retry.attempts.max(1) {
                return r;
            }
            if wait {
                plat::sleep_ms(self.retry.wait_ms(tries));
            }
        }
    }

    /// the whole object; None when there is no such key
    pub fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let r = self.send(&Call::new("GET", Some(key)))?;
        match r.status {
            200 => body_of(r).map(Some),
            404 => missing(&r).map(|_| None),
            _ => Err(fail(&r)),
        }
    }

    /// `len` bytes from `off` on, fewer only where the object ends; NotFound when there is no
    /// such key
    pub fn get_range(&self, key: &str, off: u64, len: usize) -> Result<Vec<u8>> {
        if len == 0 {
            return self.head(key)?.map(|_| Vec::new()).ok_or(Error::NotFound);
        }
        let last = off.saturating_add(len as u64 - 1);
        let mut c = Call::new("GET", Some(key));
        c.headers.push((String::from("Range"), format!("bytes={}-{}", off, last)));
        let r = self.send(&c)?;
        match r.status {
            206 => {
                let (start, end, total) = content_range(r.headers.get("content-range")).ok_or_else(|| Error::Protocol(String::from("206 without a valid Content-Range")))?;
                let body = body_of(r)?;
                // the range asked for, shorter only where the object ends (its length named)
                let whole = end == last || (end < last && total == Some(end + 1));
                if start != off || end > last || !whole || body.len() as u64 != end - start + 1 {
                    return protocol("the range answered is not the one asked for");
                }
                Ok(body)
            }
            // a server that ignores Range sends the whole object
            200 => {
                let body = body_of(r)?;
                let s = usize::try_from(off).unwrap_or(usize::MAX).min(body.len());
                let e = s.saturating_add(len).min(body.len());
                Ok(Vec::from(&body[s..e]))
            }
            // the range starts at or after the end: nothing there -- unless the length the
            // server names says it starts inside
            416 => match r.headers.get("content-range") {
                None => Ok(Vec::new()),
                Some(v) => match unsatisfied(v) {
                    Some(n) if off >= n => Ok(Vec::new()),
                    _ => protocol("a 416 whose Content-Range does not put the range after the end"),
                },
            },
            404 => missing(&r).and(Err(Error::NotFound)),
            _ => Err(fail(&r)),
        }
    }

    /// size, time and ETag of an object; None when there is no such key
    pub fn head(&self, key: &str) -> Result<Option<Object>> {
        let r = self.send(&Call::new("HEAD", Some(key)))?;
        match r.status {
            200 => {
                let size = r.headers.content_length().ok().flatten().ok_or_else(|| Error::Protocol(String::from("HEAD without Content-Length")))?;
                let modified = r.headers.get("last-modified").and_then(http_time).unwrap_or(0);
                let etag = String::from(r.headers.get("etag").unwrap_or(""));
                Ok(Some(Object { key: String::from(key), size, modified, etag }))
            }
            // (a HEAD has no body that could name the bucket)
            404 => Ok(None),
            _ => Err(fail(&r)),
        }
    }

    /// store an object (replacing one of the same key)
    pub fn put(&self, key: &str, data: &[u8]) -> Result<()> {
        let mut c = Call::new("PUT", Some(key));
        c.headers.push((String::from("Content-Type"), String::from("application/octet-stream")));
        c.body = data;
        let r = self.send(&c)?;
        match r.status {
            200 | 201 | 204 => Ok(()),
            _ => Err(fail(&r)),
        }
    }

    /// remove an object; one that is not there is fine
    pub fn delete(&self, key: &str) -> Result<()> {
        let r = self.send(&Call::new("DELETE", Some(key)))?;
        match r.status {
            200 | 202 | 204 => Ok(()),
            404 => missing(&r),
            _ => Err(fail(&r)),
        }
    }

    /// every object whose key starts with `prefix`; with a delimiter ("/") only those with no
    /// delimiter after the prefix, the others as common prefixes
    pub fn list(&self, prefix: &str, delimiter: Option<&str>) -> Result<Listing> {
        let mut out = Listing::default();
        let mut token: Option<String> = None;
        let mut seen: BTreeSet<String> = BTreeSet::new();
        loop {
            let (page, next) = self.list_page(prefix, delimiter, self.page, token.as_deref())?;
            out.objects.extend(page.objects);
            out.prefixes.extend(page.prefixes);
            out.server_time = page.server_time.or(out.server_time);
            let Some(t) = next else { return Ok(out) };
            if !seen.insert(t.clone()) {
                return protocol("listing: the same continuation token twice");
            }
            token = Some(t);
        }
    }

    /// One page of a listing (`max_keys` 0: the server's choice) and the token of the next one
    /// (None: this was the last).  The page is checked as list checks it.
    pub fn list_page(&self, prefix: &str, delimiter: Option<&str>, max_keys: u32, token: Option<&str>) -> Result<(Listing, Option<String>)> {
        let mut c = Call::new("GET", None);
        c.query.push((String::from("list-type"), String::from("2")));
        c.query.push((String::from("prefix"), String::from(prefix)));
        if let Some(d) = delimiter {
            c.query.push((String::from("delimiter"), String::from(d)));
        }
        if max_keys > 0 {
            c.query.push((String::from("max-keys"), format!("{}", max_keys)));
        }
        if let Some(t) = token {
            c.query.push((String::from("continuation-token"), String::from(t)));
        }
        let r = self.send(&c)?;
        if r.status != 200 {
            return Err(fail(&r));
        }
        let mut out = Listing { server_time: r.headers.get("date").and_then(http_time), ..Listing::default() };
        let page = parse_list(r.body_bytes())?;
        for o in page.objects {
            let rest = o.key.strip_prefix(prefix).ok_or_else(|| Error::Protocol(format!("listing: key {:?} outside the prefix {:?}", o.key, prefix)))?;
            if delimiter.is_some_and(|d| !d.is_empty() && rest.contains(d)) {
                return protocol("listing: a key with the delimiter after the prefix");
            }
            out.objects.push(o);
        }
        for p in page.prefixes {
            let ok = p.strip_prefix(prefix).is_some_and(|rest| delimiter.is_some_and(|d| !d.is_empty() && rest.ends_with(d)));
            if !ok {
                return protocol("listing: a common prefix that is none of this listing");
            }
            out.prefixes.push(p);
        }
        if !page.truncated {
            return Ok((out, None));
        }
        let t = page.next.filter(|t| !t.is_empty()).ok_or_else(|| Error::Protocol(String::from("listing cut short: IsTruncated without NextContinuationToken")))?;
        if token == Some(t.as_str()) {
            return protocol("listing: the same continuation token twice");
        }
        Ok((out, Some(t)))
    }
}

/// a page of ListObjectsV2
struct Page {
    objects: Vec<Object>,
    prefixes: Vec<String>,
    truncated: bool,
    next: Option<String>,
}

fn child<'a>(n: &'a xml::Node, local: &str) -> Option<&'a xml::Node> {
    n.children.iter().find(|c| c.name.local == local)
}

fn parse_list(body: &[u8]) -> Result<Page> {
    let text = core::str::from_utf8(body).map_err(|_| Error::Protocol(String::from("listing: not UTF-8")))?;
    let root = xml::parse_with(text, LIST_LIMITS).map_err(|e| Error::Protocol(format!("listing: XML {:?}", e)))?;
    if root.name.local != "ListBucketResult" {
        return protocol("listing: no ListBucketResult");
    }
    let truncated = match child(&root, "IsTruncated").map(|n| n.text.trim()) {
        Some("true") => true,
        Some("false") => false,
        _ => return protocol("listing: no IsTruncated"),
    };
    let key_count = match child(&root, "KeyCount") {
        None => None,
        Some(n) => Some(n.text.trim().parse::<usize>().map_err(|_| Error::Protocol(String::from("listing: KeyCount is no number")))?),
    };
    let mut page = Page { objects: Vec::new(), prefixes: Vec::new(), truncated, next: child(&root, "NextContinuationToken").map(|n| n.text.clone()) };
    for n in &root.children {
        match n.name.local.as_str() {
            "Contents" => {
                let key = child(n, "Key").map(|k| k.text.clone()).ok_or_else(|| Error::Protocol(String::from("listing: an object without Key")))?;
                let size = child(n, "Size").and_then(|s| s.text.trim().parse::<u64>().ok()).ok_or_else(|| Error::Protocol(format!("listing: {:?} without a valid Size", key)))?;
                let modified = child(n, "LastModified").and_then(|t| datetime::parse_rfc3339(&t.text)).ok_or_else(|| Error::Protocol(format!("listing: {:?} without a valid LastModified", key)))?.secs;
                let etag = child(n, "ETag").map(|e| e.text.clone()).unwrap_or_default();
                page.objects.push(Object { key, size, modified, etag });
            }
            "CommonPrefixes" => {
                let p = child(n, "Prefix").map(|p| p.text.clone()).ok_or_else(|| Error::Protocol(String::from("listing: CommonPrefixes without Prefix")))?;
                page.prefixes.push(p);
            }
            _ => {}
        }
    }
    // a page that names more entries than it holds lost some on the way (KeyCount counts keys
    // and common prefixes, as S3 does; a server that counts the keys alone is taken too)
    if let Some(k) = key_count {
        let (o, p) = (page.objects.len(), page.prefixes.len());
        if k != o + p && !(p > 0 && k == o) {
            return Err(Error::Protocol(format!("listing: KeyCount {} but {} keys and {} common prefixes", k, o, p)));
        }
    }
    Ok(page)
}

/// (code, message) of an S3 error answer ("" when the body is none)
fn error_of(r: &Response) -> (String, String) {
    let Ok(text) = core::str::from_utf8(r.body_bytes()) else { return (String::new(), String::new()) };
    let Ok(root) = xml::parse(text) else { return (String::new(), String::new()) };
    if root.name.local != "Error" {
        return (String::new(), String::new());
    }
    let get = |n: &str| child(&root, n).map(|c| String::from(c.text.trim())).unwrap_or_default();
    (get("Code"), get("Message"))
}

fn fail(r: &Response) -> Error {
    let (code, message) = error_of(r);
    match r.status {
        401 | 403 => Error::Denied(if code.is_empty() { status_text(r.status) } else { code }),
        status => Error::Server { status, code, message: if message.is_empty() { String::from(netio::http::reason(status)) } else { message } },
    }
}

/// a 404 for an object: fine, unless the bucket is what is missing
fn missing(r: &Response) -> Result<()> {
    if error_of(r).0 == "NoSuchBucket" { Err(fail(r)) } else { Ok(()) }
}

/// the body of a GET, which must have come with its length
fn body_of(r: Response) -> Result<Vec<u8>> {
    let framed = r.headers.content_length().ok().flatten().is_some() || r.headers.has_token("transfer-encoding", "chunked");
    if !framed {
        return protocol("a body without Content-Length (it may have ended early)");
    }
    match r.body {
        netio::http::Body::Bytes(b) => Ok(b),
        _ => Ok(Vec::new()),
    }
}

/// "bytes START-END/TOTAL" -> (START, END, TOTAL; None for "*", a length the server does not
/// know); END must lie before TOTAL
fn content_range(v: Option<&str>) -> Option<(u64, u64, Option<u64>)> {
    let v = v?.trim().strip_prefix("bytes ")?;
    let (range, total) = v.split_once('/')?;
    let (s, e) = range.split_once('-')?;
    let (s, e) = (s.trim().parse::<u64>().ok()?, e.trim().parse::<u64>().ok()?);
    let total = match total.trim() {
        "*" => None,
        t => Some(t.parse::<u64>().ok()?),
    };
    (s <= e && total.is_none_or(|n| e < n)).then_some((s, e, total))
}

/// the Content-Range of a 416, "bytes */TOTAL" -> TOTAL
fn unsatisfied(v: &str) -> Option<u64> {
    v.trim().strip_prefix("bytes */")?.trim().parse::<u64>().ok()
}
