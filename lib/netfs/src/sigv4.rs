// sigv4 -- AWS Signature Version 4 in the Authorization header (S3 and the services that sign
// the same way); no presigned URLs, no chunked payload signing
//
//   Credentials { access_key, secret_key, session_token }   (Debug leaves the secret out)
//   sign(&Credentials, &Request, amz_date, region, service) -> the Authorization value
//   canonical_request(&Request) / string_to_sign(..) / signing_key(..)   its steps
//   uri_encode(text, keep_slash)   RFC 3986's unreserved characters stay, every other byte is
//                                  %XX in upper-case hex (a space is %20, never '+')
//   amz_date(unix seconds) -> "20130524T000000Z"
//   EMPTY_SHA256                   the payload hash of an empty body
//
// The path is taken as it goes on the wire (encoded once by the caller): S3 signs it that way,
// the other services encode it a second time for the signature, which the caller does then.
// The query is given decoded and encoded here, sorted by name and value.  Header names are
// signed in lower case, sorted, values trimmed with runs of spaces made one; a header named
// twice is signed as one with its values joined by ','.  The derived keys are zeroed after use.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crypto::hmac::hmac_sha256;

/// the hex SHA-256 of nothing (the payload hash of a request without a body)
pub const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// an access key, its secret and, for temporary credentials (STS), the session token
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub access_key: String,
    pub secret_key: String,
    pub session_token: Option<String>,
}

impl Credentials {
    pub fn new(access_key: &str, secret_key: &str) -> Credentials {
        Credentials { access_key: String::from(access_key), secret_key: String::from(secret_key), session_token: None }
    }
}

impl core::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Credentials").field("access_key", &self.access_key).field("session_token", &self.session_token.is_some()).finish_non_exhaustive()
    }
}

/// a request as it is signed
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub method: &'a str,
    /// the path as it goes on the wire, encoded ("/bucket/a%20b")
    pub path: &'a str,
    /// the query's pairs, decoded
    pub query: &'a [(String, String)],
    /// the headers to sign (host and x-amz-date at least), names in any case
    pub headers: &'a [(String, String)],
    /// the hex SHA-256 of the body, or "UNSIGNED-PAYLOAD"
    pub payload_hash: &'a str,
}

/// RFC 3986's unreserved characters as they are, every other byte %XX (upper hex); '/' too
/// unless `keep_slash` (a path)
pub fn uri_encode(s: &str, keep_slash: bool) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') || (keep_slash && b == b'/') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 15) as usize] as char);
        }
    }
    out
}

/// the query as it is signed and sent: names and values encoded, sorted, "a=1&b=2"
pub fn canonical_query(query: &[(String, String)]) -> String {
    let mut q: Vec<(String, String)> = query.iter().map(|(k, v)| (uri_encode(k, false), uri_encode(v, false))).collect();
    q.sort();
    let mut out = String::new();
    for (i, (k, v)) in q.iter().enumerate() {
        if i > 0 {
            out.push('&');
        }
        out.push_str(k);
        out.push('=');
        out.push_str(v);
    }
    out
}

// (signed header names joined by ';', the canonical header lines)
fn canonical_headers(headers: &[(String, String)]) -> (String, String) {
    let mut h: Vec<(String, String)> = Vec::new();
    for (n, v) in headers {
        let name = n.to_ascii_lowercase();
        let value = v.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
        match h.iter_mut().find(|(k, _)| *k == name) {
            Some((_, old)) => {
                old.push(',');
                old.push_str(&value);
            }
            None => h.push((name, value)),
        }
    }
    h.sort();
    let signed = h.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(";");
    let mut lines = String::new();
    for (n, v) in &h {
        lines.push_str(n);
        lines.push(':');
        lines.push_str(v);
        lines.push('\n');
    }
    (signed, lines)
}

/// the canonical request (task 1 of the signature)
pub fn canonical_request(r: &Request) -> String {
    let (signed, lines) = canonical_headers(r.headers);
    format!("{}\n{}\n{}\n{}\n{}\n{}", r.method, r.path, canonical_query(r.query), lines, signed, r.payload_hash)
}

/// the string to sign (task 2): the date of `amz_date` and the scope date/region/service
pub fn string_to_sign(canonical: &str, amz_date: &str, region: &str, service: &str) -> String {
    let day = amz_date.get(..8).unwrap_or("");
    format!("AWS4-HMAC-SHA256\n{}\n{}/{}/{}/aws4_request\n{}", amz_date, day, region, service, crypto::hex(&crypto::sha256(canonical.as_bytes())))
}

/// the signing key of a day ("20130524"), region and service (task 3)
pub fn signing_key(secret: &str, day: &str, region: &str, service: &str) -> [u8; 32] {
    let mut k0 = Vec::with_capacity(4 + secret.len());
    k0.extend_from_slice(b"AWS4");
    k0.extend_from_slice(secret.as_bytes());
    let mut k_date = hmac_sha256(&k0, day.as_bytes());
    crypto::zeroize(&mut k0);
    let mut k_region = hmac_sha256(&k_date, region.as_bytes());
    let mut k_service = hmac_sha256(&k_region, service.as_bytes());
    let key = hmac_sha256(&k_service, b"aws4_request");
    crypto::zeroize(&mut k_date);
    crypto::zeroize(&mut k_region);
    crypto::zeroize(&mut k_service);
    key
}

/// the value of the Authorization header for a request (its headers must include host and
/// x-amz-date with `amz_date`, and x-amz-security-token when there is a session token)
pub fn sign(c: &Credentials, r: &Request, amz_date: &str, region: &str, service: &str) -> String {
    let (signed, _) = canonical_headers(r.headers);
    let sts = string_to_sign(&canonical_request(r), amz_date, region, service);
    let day = amz_date.get(..8).unwrap_or("");
    let mut key = signing_key(&c.secret_key, day, region, service);
    let sig = crypto::hex(&hmac_sha256(&key, sts.as_bytes()));
    crypto::zeroize(&mut key);
    format!("AWS4-HMAC-SHA256 Credential={}/{}/{}/{}/aws4_request, SignedHeaders={}, Signature={}", c.access_key, day, region, service, signed, sig)
}

/// "YYYYMMDDTHHMMSSZ" of a time in seconds since 1970 (UTC)
pub fn amz_date(unix: i64) -> String {
    let c = datetime::Civil::from_unix(unix);
    format!("{:04}{:02}{:02}T{:02}{:02}{:02}Z", c.year, c.month, c.day, c.hour, c.minute, c.second)
}
