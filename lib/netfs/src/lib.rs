// netfs -- remote files: clients for S3 and the other object stores that speak its API (SigV4),
// on netio's HTTP client
//
//   s3         Bucket::new(Config, netio::client::Client): get, get_range, head, put, delete,
//              list (ListObjectsV2, every page, a broken listing is an error, never a part of
//              one), the server's clock; Config::aws(region, bucket, credentials) or
//              Config::path_style(endpoint, ..) for MinIO, Ceph, Garage, R2 ...
//   sigv4      AWS Signature Version 4 on the headers: Credentials, sign, its steps
//   Error      what a call of this crate ends with (NotFound, Denied, Server, Protocol, Http, ..)
//   Retry      how often an idempotent request is tried again after a transient failure (the
//              connection, 500 / 502 / 503 / 504, 429, S3's SlowDown) and how long it waits
//
// The client is the caller's: TLS trust (netio::trust::system_connector), proxies, the
// connection pool and the timeouts and deadline of each request are set there.  A client of
// this crate turns off its redirects and the decoding of Content-Encoding (bytes stay as they
// are stored) and keeps its max_body: an answer larger than that is Error::Http(TooLarge).
//
// Nothing a server answers is trusted further than it is checked: lengths against
// Content-Length and Content-Range, every page of a listing against the prefix asked for and the
// tokens before it, sizes and times parsed strictly.  A body that ends early, a range that is
// not the one asked for and a listing that is cut short are errors.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod s3;
pub mod sigv4;

use alloc::format;
use alloc::string::String;

use netio::client::HttpError;

/// how a call of this crate fails
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// the object (file) is not there
    NotFound,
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
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::NotFound => f.write_str("not found"),
            Error::Denied(c) => write!(f, "access denied ({})", c),
            Error::Server { status, code, message } if code.is_empty() => write!(f, "server error {} {}", status, message),
            Error::Server { status, code, message } => write!(f, "server error {} {}: {}", status, code, message),
            Error::Protocol(s) => write!(f, "protocol: {}", s),
            Error::Http(e) => write!(f, "{}", e),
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

/// the seconds since 1970 of an HTTP date ("Sun, 06 Nov 1994 08:49:37 GMT")
pub fn http_time(s: &str) -> Option<i64> {
    netpkt::imf::parse_date(s.trim())
}
