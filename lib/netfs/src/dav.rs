// dav -- a WebDAV client (RFC 4918) on netio's HTTP client: files and folders below a base URL
// (Nextcloud, ownCloud, Apache mod_dav, nginx, rclone serve webdav, a NAS, ...)
//
//   Config::new(base, user, password)  Basic authentication when user is not empty: over https,
//                                      or http to this machine (loopback, localhost); to another
//                                      machine over http every request is refused unsent
//                                      (https by netio's own test: "HTTPS" set by hand is http)
//   Dav::new(config, client) / .with_retry(Retry)
//   dav.options() -> Caps              the classes of the DAV header (2: locks), the methods
//   dav.get(path) -> Option<bytes>     dav.get_range(path, off, len)   dav.put(path, data)
//   dav.mkcol(path) -> bool            false: there already (true: made, or a server that does
//                                      not say)
//   dav.move_to(from, to, overwrite)   Exists when not overwriting and `to` is there; not tried
//                                      again (a MOVE done whose answer was lost would find its
//                                      source gone); dav.retry() for a caller's own tries
//   dav.delete(path) / delete_dir(path)   one that is not there is fine; a folder with all in it
//   dav.delete_if(path, go)            sent only while go() says so (before every try, the
//                                      first too: Stopped before the first, the error of the
//                                      try before after a failed one) -- not netio's own resend
//                                      of an unanswered DELETE on a pooled connection
//   dav.list(dir) -> Listing           PROPFIND Depth 1: the members of a folder (name, folder or
//                                      not, size, time, ETag) and the server's clock; NotFound
//   dav.stat(path) -> Option<Entry>    PROPFIND Depth 0 ("dir/": a folder, asked with its '/')
//   dav.lock(path, timeout_s, owner) -> Lock   an exclusive write lock (Depth 0): its token and
//                                      the time the server granted; Locked while another holds one
//   dav.refresh(path, token, timeout_s) -> Option<Lock>  None: the server no longer has it
//   dav.unlock(path, token)
//
// Paths are relative to the base ("data/ab/x.pack"), letters of any kind, encoded here; the
// base is a folder (a missing '/' at its end is added).  Folders are addressed with a '/' at the
// end (servers answer the plain name of one with a redirect, which is not followed).
//
// Answers are checked as netfs checks S3's: a body must come with its length, a range must be the
// one asked for; a PROPFIND's every entry must lie in the folder asked for and directly in it
// (a server that answers Depth 1 with deeper entries, or with entries elsewhere, is an error), a
// file without its size or time, a name the answer gives twice, an entry or a property block with
// an error status, an answer without the folder itself, or XML that does not parse are errors.  What no check can find: an
// answer that leaves members out (Depth 1 says nothing of how many there are) -- a listing is as
// whole as the server makes it, and a caller that removes what it does not find (gc) relies on
// that.  The folder asked for must come back as a collection by its resourcetype (an href's '/'
// is no proof); a status code must be three digits; an absolute href must name the base's
// server; a property block with 404 is a property the entry does not have (an error only where
// size or time of a file are among them).  A DELETE answered 202 (accepted, not done) counts once
// the file or folder is gone.  A lockdiscovery's time counts only for the lock's own token (or an
// only active lock that names none).  put_if, delete_if and refresh_if ask before every try, the
// first too -- but a client with a connection pool sends an unanswered PUT or DELETE once more by
// itself (netio; never a LOCK): a store whose writes check a lock wants a client without one.  The server's clock is the
// Date of the answer.  Transient failures are tried again (Retry); LOCK and MOVE are the
// exceptions (a second try after a first that the server did carry out would find its own lock in
// the way, or the source of the move gone and its target there).  On servers with RFC 2518
// lock-null resources (Apache mod_dav_fs) a LOCK on a name that is not there makes a resource that
// PROPFIND lists without size or time, which a listing refuses: lock a file that is there.
// A server may grant a lock for less time than asked (RFC 4918 10.7; nginx's dav-ext keeps its
// own timeout, a minute unless set): Lock::timeout_s is what its lockdiscovery says it granted.
//
// What WebDAV does not promise: a MOVE that overwrites removes the target first (RFC 4918
// 9.9.3), so it is atomic only onto a name that is free; a PUT may write in place.  A store on
// top of this has to keep that in mind (cas::remote::DavStore does).

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use formats::xml;
use netio::client::Client;
use netio::http::{Headers, Response};
use netio::url::Url;

use netio::client::HttpError;

use crate::{always, body_of, http_time, protocol, ranged, status_text, this_machine, with_retry, Error, Result, Retry};

/// where the files are and who logs in
#[derive(Clone)]
pub struct Config {
    /// a folder ("https://cloud.example.org/remote.php/dav/files/anna/Backups/")
    pub base: Url,
    /// Basic authentication when not empty: over https, or http to this machine (a loopback
    /// address, localhost) -- over http to anywhere else every request is refused before it is
    /// sent (the password would go in the clear)
    pub user: String,
    pub password: String,
}

impl Config {
    /// a base URL ("https://host/dav/"); None when it is no http(s) URL (a user over http to
    /// another machine is refused by Dav, request by request)
    pub fn new(base: &str, user: &str, password: &str) -> Option<Config> {
        let mut base = Url::parse(base)?;
        let (path, _) = netio::url::split_target(&base.target);
        let mut path = String::from(path);
        if !path.ends_with('/') {
            path.push('/');
        }
        base.target = path;
        Some(Config { base, user: String::from(user), password: String::from(password) })
    }
}

impl core::fmt::Debug for Config {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Config").field("base", &format!("{}", self.base)).field("user", &self.user).finish_non_exhaustive()
    }
}

/// what OPTIONS tells of a server
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// the classes of the DAV header ("1", "2", "3", URIs)
    pub classes: Vec<String>,
    /// the methods of the Allow header
    pub methods: Vec<String>,
}

impl Caps {
    /// class 2: LOCK and UNLOCK
    pub fn locks(&self) -> bool {
        self.classes.iter().any(|c| c == "2")
    }
}

/// a file or folder as PROPFIND shows it
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// relative to the base, without a '/' at the end
    pub path: String,
    pub dir: bool,
    /// bytes (0 for a folder)
    pub size: u64,
    /// seconds since 1970 by the server's clock (0 for a folder that does not say)
    pub modified: i64,
    pub etag: String,
}

impl Entry {
    /// the last part of the path
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or("")
    }
}

/// the members of a folder
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// the server's clock (the answer's Date), seconds since 1970
    pub server_time: Option<i64>,
}

/// a lock the server granted
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    /// its token (opaquelocktoken:..., without the angle brackets)
    pub token: String,
    /// how long the server keeps it without a refresh, in seconds (u32::MAX: Infinite); None
    /// when its answer does not say (a server may grant less than asked, RFC 4918 10.7)
    pub timeout_s: Option<u32>,
}

/// what a LOCK answer may hold at most
const LOCK_LIMITS: xml::Limits = xml::Limits { bytes: 1 << 20, nodes: 10_000, depth: 16 };

/// what a PROPFIND answer may hold at most
const PROPFIND_LIMITS: xml::Limits = xml::Limits { bytes: 64 << 20, nodes: 4_000_000, depth: 32 };

const PROPFIND: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:propfind xmlns:D=\"DAV:\"><D:prop><D:resourcetype/><D:getcontentlength/><D:getlastmodified/><D:getetag/></D:prop></D:propfind>";

/// a WebDAV server below a base folder
pub struct Dav {
    cfg: Config,
    client: Client,
    retry: Retry,
    /// the base's path, decoded ("/remote.php/dav/files/anna/")
    base_path: String,
    auth: Option<String>,
    /// Basic authentication over http to another machine: every request refused
    clear: bool,
}


impl Dav {
    /// a server over `client` (its redirects and its decoding of Content-Encoding are turned
    /// off; TLS, proxy, pool, timeouts and max_body stay the caller's)
    pub fn new(cfg: Config, mut client: Client) -> Dav {
        client.redirects = 0;
        client.decode = false;
        let base_path = netio::url::percent_decode(cfg.base.path(), false);
        let auth = (!cfg.user.is_empty()).then(|| format!("Basic {}", crypto::b64::encode(format!("{}:{}", cfg.user, cfg.password).as_bytes())));
        // (TLS by netio's own test, is_https: "https" alone -- an "HTTPS" set by hand in the
        // public Config would go in the clear)
        let clear = auth.is_some() && !cfg.base.is_https() && !this_machine(&cfg.base.host);
        Dav { cfg, client, retry: Retry::default(), base_path, auth, clear }
    }

    /// the tries of this client (for a caller that tries a MOVE again itself)
    pub fn retry(&self) -> Retry {
        self.retry
    }

    pub fn with_retry(mut self, r: Retry) -> Dav {
        self.retry = r;
        self
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// the base URL (for messages)
    pub fn location(&self) -> String {
        format!("{}", self.cfg.base)
    }

    // the URL of a path (a folder with '/' at the end)
    fn url(&self, path: &str, dir: bool) -> Url {
        let p = path.trim_matches('/');
        let mut target = format!("{}{}", self.cfg.base.path(), crate::sigv4::uri_encode(p, true));
        if dir && !p.is_empty() {
            target.push('/');
        }
        self.cfg.base.with_target(&target)
    }

    fn headers(&self, extra: &[(&str, &str)]) -> Headers {
        let mut h = Headers::new();
        if let Some(a) = &self.auth {
            h.set("Authorization", a);
        }
        for (n, v) in extra {
            h.set(n, v);
        }
        h
    }

    fn once(&self, method: &str, url: &Url, extra: &[(&str, &str)], body: &[u8]) -> Result<Response> {
        if self.clear {
            return Err(Error::Http(HttpError::Url(String::from("Basic authentication over http to another machine (the password would go in the clear: use https)"))));
        }
        Ok(self.client.request(method, url, &self.headers(extra), body)?)
    }

    fn send(&self, method: &str, url: &Url, extra: &[(&str, &str)], body: &[u8]) -> Result<Response> {
        self.send_if(method, url, extra, body, &always)
    }

    fn send_if(&self, method: &str, url: &Url, extra: &[(&str, &str)], body: &[u8], go: &dyn Fn() -> bool) -> Result<Response> {
        with_retry(&self.retry, go, || self.once(method, url, extra, body))
    }

    /// the server's classes and methods (OPTIONS on the base)
    pub fn options(&self) -> Result<Caps> {
        let r = self.send("OPTIONS", &self.url("", true), &[], &[])?;
        if !(200..300).contains(&r.status) {
            return Err(fail(&r));
        }
        let split = |v: Option<&str>| v.unwrap_or("").split(',').map(|s| String::from(s.trim())).filter(|s| !s.is_empty()).collect::<Vec<_>>();
        let dav: Vec<&str> = r.headers.0.iter().filter(|(n, _)| n.eq_ignore_ascii_case("dav")).map(|(_, v)| v.as_str()).collect();
        Ok(Caps { classes: dav.iter().flat_map(|v| split(Some(v))).collect(), methods: split(r.headers.get("allow")) })
    }

    /// a whole file; None when there is none
    pub fn get(&self, path: &str) -> Result<Option<Vec<u8>>> {
        let r = self.send("GET", &self.url(path, false), &[], &[])?;
        match r.status {
            200 => body_of(r).map(Some),
            404 => Ok(None),
            _ => Err(fail(&r)),
        }
    }

    /// `len` bytes from `off` on, fewer only where the file ends; NotFound when there is none
    pub fn get_range(&self, path: &str, off: u64, len: usize) -> Result<Vec<u8>> {
        if len == 0 {
            return self.stat(path)?.filter(|e| !e.dir).map(|_| Vec::new()).ok_or(Error::NotFound);
        }
        let range = format!("bytes={}-{}", off, off.saturating_add(len as u64 - 1));
        match ranged(self.send("GET", &self.url(path, false), &[("Range", &range)], &[])?, off, len) {
            Ok(r) => r,
            Err(r) if r.status == 404 => Err(Error::NotFound),
            // (a 416 without the length: the file's size says whether the range lies past it)
            Err(r) if r.status == 416 => match self.stat(path)? {
                Some(e) if !e.dir => crate::past_end(off, e.size),
                _ => Err(Error::NotFound),
            },
            Err(r) => Err(fail(&r)),
        }
    }

    /// store a file (its folder must be there)
    pub fn put(&self, path: &str, data: &[u8]) -> Result<()> {
        self.put_if(path, data, &always)
    }

    /// put, asking `go` before every try, the first too: a write the caller may no longer make
    /// (cas: its lock lost meanwhile) is not sent (Stopped) or not tried again (the failure
    /// before is the answer).  Not asked: a client with a connection pool sends a request once
    /// more by itself when a kept connection turns out closed before any answer (netio, PUT
    /// among them), so a caller that must not have a write repeated after its check gives the
    /// server a client without a pool, as Client::new is.
    pub fn put_if(&self, path: &str, data: &[u8], go: &dyn Fn() -> bool) -> Result<()> {
        let r = self.send_if("PUT", &self.url(path, false), &[("Content-Type", "application/octet-stream")], data, go)?;
        match r.status {
            200 | 201 | 204 => Ok(()),
            _ => Err(fail(&r)),
        }
    }

    /// make a folder (its parent must be there) -> false when the server says it is there already
    /// (405; some answer 201 again, rclone serve webdav 1.76 among them: true is no proof it was new)
    pub fn mkcol(&self, path: &str) -> Result<bool> {
        let r = self.send("MKCOL", &self.url(path, true), &[], &[])?;
        match r.status {
            200 | 201 | 204 => Ok(true),
            405 => Ok(false),
            _ => Err(fail(&r)),
        }
    }

    /// Move a file (onto a free name it is atomic; overwriting removes the target first).  Not
    /// tried again: after a MOVE the server carried out but whose answer was lost, a second try
    /// would find the source gone (NotFound) or the target there (Exists).
    pub fn move_to(&self, from: &str, to: &str, overwrite: bool) -> Result<()> {
        let dest = format!("{}", self.url(to, false));
        let r = self.once("MOVE", &self.url(from, false), &[("Destination", &dest), ("Overwrite", if overwrite { "T" } else { "F" })], &[])?;
        match r.status {
            201 | 204 => Ok(()),
            412 => Err(Error::Exists),
            404 => Err(Error::NotFound),
            423 => Err(Error::Locked),
            _ => Err(fail(&r)),
        }
    }

    /// remove a file; one that is not there is fine
    pub fn delete(&self, path: &str) -> Result<()> {
        self.delete_if(path, &always)
    }

    /// delete, asking `go` before every try, the first too: a removal the caller may no longer
    /// make (cas: its lock lost meanwhile) is not sent (Stopped) or not tried again (the failure
    /// before is the answer).  Not asked: netio's own resend on a pooled connection, DELETE
    /// among them (as put_if: a client without a pool where that matters).
    pub fn delete_if(&self, path: &str, go: &dyn Fn() -> bool) -> Result<()> {
        let r = self.send_if("DELETE", &self.url(path, false), &[], &[], go)?;
        match r.status {
            200 | 204 | 404 => Ok(()),
            // (accepted, not done: done only once the file is gone)
            202 => match self.stat(path)? {
                None => Ok(()),
                Some(_) => Err(Error::Server { status: 202, code: String::new(), message: String::from("the removal was accepted, not done") }),
            },
            423 => Err(Error::Locked),
            _ => Err(fail(&r)),
        }
    }

    /// remove a folder with everything in it; one that is not there is fine
    pub fn delete_dir(&self, path: &str) -> Result<()> {
        let r = self.send("DELETE", &self.url(path, true), &[], &[])?;
        match r.status {
            200 | 204 | 404 => Ok(()),
            // (accepted, not done: done only once the folder is gone)
            202 => match self.stat(&format!("{}/", path.trim_matches('/')))? {
                None => Ok(()),
                Some(_) => Err(Error::Server { status: 202, code: String::new(), message: String::from("the removal was accepted, not done") }),
            },
            423 => Err(Error::Locked),
            _ => Err(fail(&r)),
        }
    }

    /// the members of a folder (not the folder itself); NotFound when it is not there
    pub fn list(&self, dir: &str) -> Result<Listing> {
        let r = self.send("PROPFIND", &self.url(dir, true), &[("Depth", "1"), ("Content-Type", "application/xml; charset=utf-8")], PROPFIND.as_bytes())?;
        match r.status {
            207 => {}
            404 => return Err(Error::NotFound),
            _ => return Err(fail(&r)),
        }
        let server_time = r.headers.get("date").and_then(http_time);
        let dir = dir.trim_matches('/');
        let mut entries = Vec::new();
        // (the folder itself must be in the answer: a multistatus without it, empty or not, says
        // nothing about the folder -- never taken for an empty one)
        let mut me = false;
        // (a name the answer gives twice stands in for one it left out)
        let mut names: BTreeSet<String> = BTreeSet::new();
        for (e, typed) in self.multistatus_typed(r)? {
            if !names.insert(e.path.clone()) {
                return Err(Error::Protocol(format!("PROPFIND of {:?}: {:?} answered twice", dir, e.path)));
            }
            if e.path == dir {
                // (its resourcetype read back as a collection: an href's '/' is no proof)
                if !typed {
                    return Err(Error::Protocol(format!("PROPFIND of {:?}: the folder itself is not answered as a collection", dir)));
                }
                me = true;
                continue;
            }
            let rest = if dir.is_empty() { Some(e.path.as_str()) } else { e.path.strip_prefix(dir).and_then(|r| r.strip_prefix('/')) };
            match rest {
                Some(r) if !r.is_empty() && !r.contains('/') => entries.push(e),
                _ => return Err(Error::Protocol(format!("PROPFIND of {:?}: an entry that is not in it ({:?})", dir, e.path))),
            }
        }
        if !me {
            return Err(Error::Protocol(format!("PROPFIND of {:?}: the answer leaves the folder itself out", dir)));
        }
        Ok(Listing { entries, server_time })
    }

    /// a file or folder; None when it is not there ("dir/" asks for a folder as one, with the '/'
    /// a server would else answer with a redirect)
    pub fn stat(&self, path: &str) -> Result<Option<Entry>> {
        let p = path.trim_matches('/');
        let r = self.send("PROPFIND", &self.url(p, path.ends_with('/')), &[("Depth", "0"), ("Content-Type", "application/xml; charset=utf-8")], PROPFIND.as_bytes())?;
        match r.status {
            207 => {}
            404 => return Ok(None),
            _ => return Err(fail(&r)),
        }
        let mut all = self.multistatus(r)?;
        match all.iter().position(|e| e.path == p) {
            Some(i) if all.len() == 1 => Ok(Some(all.swap_remove(i))),
            _ => protocol("PROPFIND with Depth 0: not one entry, the one asked for"),
        }
    }

    /// Take an exclusive write lock on a file (Depth 0; one that is not there is made, empty --
    /// or, on servers with lock-null resources, made as one that listings refuse: lock a file that
    /// is there) for `timeout_s` -> its token and the time the server granted (which may be less).
    /// Locked while another holds one.  Not tried again.
    pub fn lock(&self, path: &str, timeout_s: u32, owner: &str) -> Result<Lock> {
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:lockinfo xmlns:D=\"DAV:\"><D:lockscope><D:exclusive/></D:lockscope><D:locktype><D:write/></D:locktype><D:owner>{}</D:owner></D:lockinfo>",
            xml::escape(owner).unwrap_or_default()
        );
        let timeout = format!("Second-{}", timeout_s);
        let r = self.once("LOCK", &self.url(path, false), &[("Timeout", &timeout), ("Depth", "0"), ("Content-Type", "application/xml; charset=utf-8")], body.as_bytes())?;
        match r.status {
            200 | 201 => {
                let t = r.headers.get("lock-token").map(|t| t.trim().trim_start_matches('<').trim_end_matches('>')).unwrap_or("");
                if t.is_empty() || t.bytes().any(|b| b <= b' ' || b == b'<' || b == b'>' || b == b'(' || b == b')') {
                    return protocol("LOCK without a valid Lock-Token");
                }
                let token = String::from(t);
                let timeout_s = granted(r.body_bytes(), &token);
                Ok(Lock { token, timeout_s })
            }
            423 => Err(Error::Locked),
            _ => Err(fail(&r)),
        }
    }

    /// renew a lock for `timeout_s` -> the time the server granted now; None when it no longer
    /// has the lock
    pub fn refresh(&self, path: &str, token: &str, timeout_s: u32) -> Result<Option<Lock>> {
        self.refresh_if(path, token, timeout_s, &always)
    }

    /// refresh, asking `go` before every try, the first too (a holder whose time is up does not
    /// renew the server's lock for another timeout: Stopped before the first try, the failure
    /// before after a failed one).  netio does not send a LOCK again
    /// by itself on a pooled connection (it is not among the methods netio takes for
    /// idempotent), so here `go` is asked before every request that goes out.
    pub fn refresh_if(&self, path: &str, token: &str, timeout_s: u32, go: &dyn Fn() -> bool) -> Result<Option<Lock>> {
        let timeout = format!("Second-{}", timeout_s);
        let cond = format!("(<{}>)", token);
        let r = self.send_if("LOCK", &self.url(path, false), &[("Timeout", &timeout), ("If", &cond)], &[], go)?;
        match r.status {
            200 | 201 => Ok(Some(Lock { token: String::from(token), timeout_s: granted(r.body_bytes(), token) })),
            404 | 409 | 412 | 423 => Ok(None),
            _ => Err(fail(&r)),
        }
    }

    /// give a lock up (one the server no longer has is fine)
    pub fn unlock(&self, path: &str, token: &str) -> Result<()> {
        let t = format!("<{}>", token);
        let r = self.send("UNLOCK", &self.url(path, false), &[("Lock-Token", &t)], &[])?;
        match r.status {
            200 | 204 | 404 | 409 | 412 => Ok(()),
            _ => Err(fail(&r)),
        }
    }

    // the entries of a 207 multistatus, relative to the base, checked
    fn multistatus(&self, r: Response) -> Result<Vec<Entry>> {
        Ok(self.multistatus_typed(r)?.into_iter().map(|(e, _)| e).collect())
    }

    // multistatus with, for each entry, whether its resourcetype came back as a collection (not
    // only an href ending with '/')
    fn multistatus_typed(&self, r: Response) -> Result<Vec<(Entry, bool)>> {
        let body = body_of(r)?;
        let text = core::str::from_utf8(&body).map_err(|_| Error::Protocol(String::from("PROPFIND: not UTF-8")))?;
        let root = xml::parse_with(text, PROPFIND_LIMITS).map_err(|e| Error::Protocol(format!("PROPFIND: XML {:?}", e)))?;
        if !root.is("DAV:", "multistatus") {
            return protocol("PROPFIND: no multistatus");
        }
        let mut out = Vec::new();
        for resp in root.children.iter().filter(|c| c.is("DAV:", "response")) {
            let href = child(resp, "href").map(|h| h.text.trim()).ok_or_else(|| Error::Protocol(String::from("PROPFIND: a response without href")))?;
            let path = self.relative(href)?;
            if let Some(s) = child(resp, "status") {
                if !status_ok(&s.text) {
                    return Err(Error::Protocol(format!("PROPFIND: {:?} answered {:?}", path, s.text.trim())));
                }
            }
            let mut e = Entry { path: String::from(path.trim_end_matches('/')), dir: href.ends_with('/'), ..Entry::default() };
            let (mut size, mut modified, mut typed) = (None, None, false);
            for ps in resp.children.iter().filter(|c| c.is("DAV:", "propstat")) {
                let st = child(ps, "status").map(|s| s.text.as_str()).unwrap_or("");
                if status_code(st) == Some(404) {
                    continue; // (properties it does not have)
                }
                if !status_ok(st) {
                    return Err(Error::Protocol(format!("PROPFIND: properties of {:?} answered {:?}", e.path, st.trim())));
                }
                let Some(prop) = child(ps, "prop") else { continue };
                for p in &prop.children {
                    if p.name.ns != "DAV:" {
                        continue;
                    }
                    match p.name.local.as_str() {
                        "resourcetype" => {
                            e.dir = p.children.iter().any(|c| c.is("DAV:", "collection"));
                            typed = e.dir;
                        }
                        "getcontentlength" => size = Some(p.text.trim().parse::<u64>().map_err(|_| Error::Protocol(format!("PROPFIND: a size of {:?} that is no number", e.path)))?),
                        "getlastmodified" => modified = Some(http_time(&p.text).ok_or_else(|| Error::Protocol(format!("PROPFIND: a time of {:?} that is no date", e.path)))?),
                        "getetag" => e.etag = String::from(p.text.trim()),
                        _ => {}
                    }
                }
            }
            if !e.dir {
                e.size = size.ok_or_else(|| Error::Protocol(format!("PROPFIND: the file {:?} without its size", e.path)))?;
                e.modified = modified.ok_or_else(|| Error::Protocol(format!("PROPFIND: the file {:?} without its time", e.path)))?;
            } else {
                e.modified = modified.unwrap_or(0);
            }
            out.push((e, typed));
        }
        Ok(out)
    }

    // an href (a path or a URL, encoded) relative to the base; an error outside it -- a URL of
    // another origin (scheme, host, port) too, whatever its path
    fn relative(&self, href: &str) -> Result<String> {
        let path = match href.split_once("://") {
            Some(_) => {
                let u = Url::parse(href).ok_or_else(|| Error::Protocol(format!("PROPFIND: an href that is no URL ({:?})", href)))?;
                let b = &self.cfg.base;
                if !u.scheme.eq_ignore_ascii_case(&b.scheme) || !u.host.eq_ignore_ascii_case(&b.host) || u.port != b.port {
                    return Err(Error::Protocol(format!("PROPFIND: an entry of another server ({:?})", href)));
                }
                let (p, _) = netio::url::split_target(&u.target);
                String::from(p)
            }
            None => String::from(href),
        };
        let path = path.as_str();
        let path = netio::url::percent_decode(path, false);
        let rel = path.strip_prefix(self.base_path.as_str()).or_else(|| (path.as_str() == self.base_path.trim_end_matches('/')).then_some(""));
        match rel {
            Some(r) => Ok(String::from(r)),
            None => Err(Error::Protocol(format!("PROPFIND: an entry outside the base ({:?})", path))),
        }
    }
}

fn child<'a>(n: &'a xml::Node, local: &str) -> Option<&'a xml::Node> {
    n.children.iter().find(|c| c.is("DAV:", local))
}

/// The time a LOCK answer's lockdiscovery says the server granted the lock `token` (the active
/// lock with that token, or the only one); None when it does not say.
fn granted(body: &[u8], token: &str) -> Option<u32> {
    let root = xml::parse_with(core::str::from_utf8(body).ok()?, LOCK_LIMITS).ok()?;
    let disc = if root.is("DAV:", "prop") { child(&root, "lockdiscovery")? } else { return None };
    let active: Vec<&xml::Node> = disc.children.iter().filter(|c| c.is("DAV:", "activelock")).collect();
    let token_of = |a: &xml::Node| child(a, "locktoken").and_then(|t| child(t, "href")).map(|h| String::from(h.text.trim()));
    let ours = active.iter().find(|a| token_of(a).as_deref() == Some(token));
    // (the only active lock, but only where it names no token: one that names another's is not
    // this lock's time)
    let a = match ours {
        Some(a) => *a,
        None if active.len() == 1 && token_of(active[0]).is_none() => active[0],
        None => return None,
    };
    timeout_value(&child(a, "timeout")?.text)
}

/// "Second-N" -> N (at most u32::MAX - 1), "Infinite" -> u32::MAX (RFC 4918 10.7; the first of a
/// list)
fn timeout_value(v: &str) -> Option<u32> {
    let v = v.split(',').next()?.trim();
    if v.eq_ignore_ascii_case("infinite") {
        return Some(u32::MAX);
    }
    let digits = v.get(..7).filter(|p| p.eq_ignore_ascii_case("second-")).map(|_| &v[7..])?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(digits.parse::<u64>().map_or(u32::MAX - 1, |n| n.min(u64::from(u32::MAX - 1)) as u32))
}

/// the code of "HTTP/1.1 NNN reason": three digits
fn status_code(s: &str) -> Option<u16> {
    let c = s.split_whitespace().nth(1)?;
    (c.len() == 3 && c.bytes().all(|b| b.is_ascii_digit())).then(|| c.parse().ok()).flatten()
}

/// "HTTP/1.1 2xx ..." with a code of three digits from 200 to 299
fn status_ok(s: &str) -> bool {
    status_code(s).is_some_and(|c| (200..300).contains(&c))
}

fn fail(r: &Response) -> Error {
    match r.status {
        401 | 403 => Error::Denied(status_text(r.status)),
        404 => Error::NotFound,
        423 => Error::Locked,
        status => Error::Server { status, code: String::new(), message: String::from(netio::http::reason(status)) },
    }
}
