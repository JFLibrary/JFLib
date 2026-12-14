// netfs -- remote files: clients for S3 and the other object stores that speak its API (SigV4)
// and for WebDAV, on netio's HTTP client, and for SFTP over any netio::Stream (an SSH channel)
//
//   dav        Dav::new(Config, netio::client::Client): get, get_range, put, mkcol, move_to,
//              delete (delete_if), list (PROPFIND Depth 1, checked like S3's listings), stat,
//              lock / refresh / unlock, options (its classes); Basic authentication (over https
//              or to this machine, never in the clear to another)
//   sftp       Sftp::new(stream) / Sftp::connect(connector): stat, read_file, read_range,
//              write_file (in flight, fsync, its size checked), list, mkdir, remove (remove_if),
//              rmdir, rename (posix-rename: atomic replace), realpath; new sessions after a
//              broken connection; sftp::proto, the protocol without I/O for both sides
//   s3         Bucket::new(Config, netio::client::Client): get, get_range, head, put, delete
//              (put_if / delete_if), list (ListObjectsV2, every page; a listing found broken
//              is an error, never a part of one -- one whose server counts less in KeyCount
//              than S3 can leave keys out unseen, s3's header), the server's clock;
//              Config::aws(region, bucket, credentials) or Config::path_style(endpoint, ..)
//              for MinIO, Ceph, Garage, R2 ...
//   sigv4      AWS Signature Version 4 on the headers: Credentials, sign, its steps
//   Error      what a call of this crate ends with (NotFound, Exists, Locked, Denied, Server,
//              Protocol, Http, Connection, Stopped)
//   Retry      how often an idempotent request is tried again after a transient failure (the
//              connection, 500 / 502 / 503 / 504, 429, S3's SlowDown) and how long it waits;
//              the _if calls ask the caller before every try, the first too (a write it may no
//              longer make, its lock lost meanwhile, is not made: Stopped before the first try,
//              the error of the try before after a failed one) -- except netio's own resend
//              on a pooled connection: such callers want a client without a pool.  A repeated
//              write is safe only without another writer of the same name: a put whose answer
//              was lost and is sent again replaces what another wrote meanwhile (Retry::NONE
//              and a client without a pool send every request once; its answer lost, what
//              happened is still not known)
//   http_time  an HTTP date in the three forms a recipient reads (IMF-fixdate, RFC 850,
//              asctime), every field in range
//
// The client is the caller's: TLS trust (netio::trust::system_connector), proxies, the
// connection pool and the timeouts and deadline of each request are set there.  A client of
// this crate turns off its redirects and the decoding of Content-Encoding (bytes stay as they
// are stored) and keeps its max_body: an answer larger than that is Error::Http(TooLarge).
//
// Nothing a server answers is trusted further than it is checked: lengths against
// Content-Length and Content-Range, every page of a listing against the prefix asked for and the
// tokens before it, every entry of a PROPFIND against the folder asked for, sizes and times
// parsed strictly.  A body that ends early, a range that is
// not the one asked for and a listing that is cut short where it can be seen are errors (an S3
// page without KeyCount, or one counting the keys alone, can leave entries out unseen).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod dav;
pub mod s3;
pub mod sftp;
pub mod sigv4;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use netio::client::HttpError;
use netio::http::Response;

/// how a call of this crate fails
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// the object (file) is not there
    NotFound,
    /// what is to be made is there already (WebDAV: MOVE without overwriting, 412)
    Exists,
    /// another holds a lock on it (WebDAV 423)
    Locked,
    /// the credentials were refused or do not allow this (401, 403: the server's code)
    Denied(String),
    /// any other refusal of the server: its status and, where it sent them, its error code and
    /// message
    Server { status: u16, code: String, message: String },
    /// an answer that breaks the protocol: a listing cut short, a range that is not the one
    /// asked for, a length that does not match, XML that does not parse
    Protocol(String),
    /// the connection, TLS, the HTTP layer (netio's error)
    Http(HttpError),
    /// a connection that is not HTTP broke (SFTP: the channel ended, a read timed out)
    Connection(String),
    /// the caller's `go` said no before the first try: nothing was sent
    Stopped,
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::NotFound => f.write_str("not found"),
            Error::Exists => f.write_str("already there"),
            Error::Locked => f.write_str("locked by another"),
            Error::Denied(c) => write!(f, "access denied ({})", c),
            Error::Server { status, code, message } if code.is_empty() => write!(f, "server error {} {}", status, message),
            Error::Server { status, code, message } => write!(f, "server error {} {}: {}", status, code, message),
            Error::Protocol(s) => write!(f, "protocol: {}", s),
            Error::Http(e) => write!(f, "{}", e),
            Error::Connection(s) => write!(f, "connection: {}", s),
            Error::Stopped => f.write_str("stopped by the caller before it was sent"),
        }
    }
}

impl From<HttpError> for Error {
    fn from(e: HttpError) -> Self {
        Error::Http(e)
    }
}

pub type Result<T> = core::result::Result<T, Error>;

pub(crate) fn protocol<T>(what: &str) -> Result<T> {
    Err(Error::Protocol(String::from(what)))
}

/// Tries of an idempotent request after a transient failure: the connection (refused, reset,
/// timed out, an answer cut short), 500, 502, 503, 504, 429 and the codes a server names for
/// it (S3: SlowDown, InternalError, RequestTimeout).  The waits double from `first_ms` up to
/// `max_ms`, with a random part of up to a quarter, so clients that failed together do not
/// come back together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retry {
    /// tries in all (1: none again)
    pub attempts: u32,
    pub first_ms: u32,
    pub max_ms: u32,
}

impl Default for Retry {
    fn default() -> Self {
        Retry { attempts: 4, first_ms: 250, max_ms: 4000 }
    }
}

impl Retry {
    /// no second try
    pub const NONE: Retry = Retry { attempts: 1, first_ms: 0, max_ms: 0 };

    /// the wait before try `n` (1 for the second one)
    pub fn wait_ms(&self, n: u32) -> u32 {
        let base = self.first_ms.saturating_mul(1u32 << n.saturating_sub(1).min(16)).min(self.max_ms);
        base.saturating_add((plat::random_u64() % (base as u64 / 4 + 1)) as u32)
    }

    /// whether a failure of the connection is worth a second try
    pub fn net_transient(e: &HttpError) -> bool {
        // (TooLarge, Url, Tls, Redirect, Proxy, File, Cancelled come back the same way)
        matches!(e, HttpError::Net(_) | HttpError::Bad)
    }

    /// whether a status is worth a second try
    pub fn status_transient(status: u16) -> bool {
        matches!(status, 429 | 500 | 502 | 503 | 504)
    }
}

/// "NNN" of a status line for messages
pub(crate) fn status_text(status: u16) -> String {
    format!("{} {}", status, netio::http::reason(status))
}

/// The seconds since 1970 of an HTTP date in one of the three forms a recipient reads (RFC 9110
/// 5.6.7): IMF-fixdate ("Sun, 06 Nov 1994 08:49:37 GMT"), RFC 850 ("Sunday, 06-Nov-94 08:49:37
/// GMT", the year in 1970..2069) and asctime ("Sun Nov  6 08:49:37 1994").  None for anything
/// else -- also for a field out of range ("24:00:00", "30 Feb"), which would else count as a
/// moment after it.  Every field is read by its fixed width, so no number of any length reaches
/// any arithmetic; the weekday's name is not checked against the date.
pub fn http_time(s: &str) -> Option<i64> {
    let s = s.trim();
    let b = s.as_bytes();
    let num = |r: core::ops::Range<usize>| -> Option<i64> {
        let d = b.get(r)?;
        d.iter().all(u8::is_ascii_digit).then(|| d.iter().fold(0i64, |n, c| n * 10 + i64::from(c - b'0')))
    };
    let month = |r: core::ops::Range<usize>| -> Option<i64> {
        const M: [&[u8]; 12] = [b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov", b"Dec"];
        M.iter().position(|m| b.get(r.clone()) == Some(*m)).map(|i| i as i64 + 1)
    };
    let alpha = |r: core::ops::Range<usize>| b.get(r).is_some_and(|d| !d.is_empty() && d.iter().all(u8::is_ascii_alphabetic));
    // (day, month, year, hour, minute, second)
    let f = if b.len() == 29 && b[3] == b',' {
        // Sun, 06 Nov 1994 08:49:37 GMT
        (alpha(0..3) && b[4] == b' ' && b[7] == b' ' && b[11] == b' ' && b[16] == b' ' && b[19] == b':' && b[22] == b':' && &b[25..] == b" GMT").then_some(())?;
        (num(5..7)?, month(8..11)?, num(12..16)?, num(17..19)?, num(20..22)?, num(23..25)?)
    } else if b.len() == 24 && b[3] == b' ' {
        // Sun Nov  6 08:49:37 1994 (the day padded with a space)
        (alpha(0..3) && b[7] == b' ' && b[10] == b' ' && b[13] == b':' && b[16] == b':' && b[19] == b' ').then_some(())?;
        let day = if b[8] == b' ' { num(9..10)? } else { num(8..10)? };
        (day, month(4..7)?, num(20..24)?, num(11..13)?, num(14..16)?, num(17..19)?)
    } else {
        // Sunday, 06-Nov-94 08:49:37 GMT
        let comma = s.find(", ")?;
        let r = comma + 2;
        (b.len() == r + 22 && alpha(0..comma) && b[r + 2] == b'-' && b[r + 6] == b'-' && b[r + 9] == b' ' && b[r + 12] == b':' && b[r + 15] == b':' && &b[r + 18..] == b" GMT").then_some(())?;
        let yy = num(r + 7..r + 9)?;
        (num(r..r + 2)?, month(r + 3..r + 6)?, if yy < 70 { 2000 + yy } else { 1900 + yy }, num(r + 10..r + 12)?, num(r + 13..r + 15)?, num(r + 16..r + 18)?)
    };
    let (d, m, y, hh, mm, ss) = f;
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days_in = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) as usize];
    if !(1..=days_in).contains(&d) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    // days since 1970 of a civil date (Howard Hinnant's days_from_civil)
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// the body of an answer that must have come with its length (Content-Length or chunked, never
/// "up to the end of the connection", which a connection that drops would cut unseen)
pub(crate) fn body_of(r: Response) -> Result<Vec<u8>> {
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
pub(crate) fn content_range(v: Option<&str>) -> Option<(u64, u64, Option<u64>)> {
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

/// The answer of a ranged GET as the range asked for (`len` bytes from `off`, fewer only where
/// the object ends): a 206 must carry exactly that range, shorter only where the object's length
/// it names ends; a 200 (a server that ignores Range) is the whole object and cut here; a 416 is
/// a range at or after the end (nothing), unless the length it names says the range starts
/// inside.  Other statuses are the caller's (Err(response)), and so is a 416 that names no length
/// (the caller asks for the object's size: it may lie inside).
pub(crate) fn ranged(r: Response, off: u64, len: usize) -> core::result::Result<Result<Vec<u8>>, Response> {
    // (as the callers ask for it: off + len - 1, up to u64::MAX)
    let last = off.saturating_add((len as u64).saturating_sub(1));
    Ok(match r.status {
        206 => {
            let Some((start, end, total)) = content_range(r.headers.get("content-range")) else { return Ok(protocol("206 without a valid Content-Range")) };
            body_of(r).and_then(|body| {
                let whole = end == last || (end < last && total == Some(end + 1));
                if start != off || end > last || !whole || body.len() as u64 != end - start + 1 {
                    return protocol("the range answered is not the one asked for");
                }
                Ok(body)
            })
        }
        200 => body_of(r).map(|body| {
            let s = usize::try_from(off).unwrap_or(usize::MAX).min(body.len());
            let e = s.saturating_add(len).min(body.len());
            Vec::from(&body[s..e])
        }),
        416 => match r.headers.get("content-range") {
            None => return Err(r),
            Some(v) => match unsatisfied(v) {
                Some(n) if off >= n => Ok(Vec::new()),
                _ => protocol("a 416 whose Content-Range does not put the range after the end"),
            },
        },
        _ => return Err(r),
    })
}

/// what a 416 without a length means once the object's `size` is known: nothing for a range from
/// `off` at or past its end, an error for one that starts inside
pub(crate) fn past_end(off: u64, size: u64) -> Result<Vec<u8>> {
    if off >= size { Ok(Vec::new()) } else { protocol("a 416 for a range that starts inside the object") }
}

/// A request tried again after transient failures (the connection, Retry::status_transient),
/// each try, the first too, after `go` says so: a write the caller may no longer make (cas: its
/// lock lost meanwhile) is not sent (Stopped) or not tried again (the failure before is the
/// answer).
pub(crate) fn with_retry(retry: &Retry, go: &dyn Fn() -> bool, mut once: impl FnMut() -> Result<Response>) -> Result<Response> {
    if !go() {
        return Err(Error::Stopped);
    }
    let mut tries = 0;
    loop {
        tries += 1;
        let r = once();
        let again = match &r {
            Err(Error::Http(e)) => Retry::net_transient(e),
            Err(_) => false,
            Ok(resp) => Retry::status_transient(resp.status),
        };
        if !again || tries >= retry.attempts.max(1) {
            return r;
        }
        plat::sleep_ms(retry.wait_ms(tries));
        if !go() {
            return r;
        }
    }
}

/// `go` of a call that may always be tried again
pub(crate) fn always() -> bool {
    true
}

/// Whether a host is this machine (a loopback address, localhost), where plain http does not
/// leave it -- by netio's own rule for going past a proxy (netio::proxy::Proxy::bypass, written
/// the same: a host it would send through a proxy is never this machine here).
pub(crate) fn this_machine(host: &str) -> bool {
    let h = host.trim_end_matches('.');
    plat::net::IpAddr::parse(h.split('%').next().unwrap_or(h)).is_some_and(|a| a.is_loopback()) || h == "localhost" || h.ends_with(".localhost")
}
