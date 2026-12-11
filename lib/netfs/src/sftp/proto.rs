// proto -- the SFTP protocol, version 3 (draft-ietf-secsh-filexfer-02, what OpenSSH speaks), as
// bytes and back, without I/O, for both sides
//
//   init(version) / version_packet(version, extensions)   the first packet of each side
//   request(id, &Request) / reply(id, &Reply)              packets, with their length
//   parse_init / parse_version / parse_request / parse_reply   a packet's body (after its
//                                                         length) -> what it says
//   Framer          bytes from the stream -> whole packets (MAX_PACKET at most)
//   Attrs           size, uid / gid, permissions, access and modification time, extensions
//   codes::*           status codes; open::*  flags of OPEN; EXT_*  the OpenSSH extensions used
//
// Everything a peer sends is bounded: a packet's length (MAX_PACKET), every string by what is
// left of its packet, the entries of a NAME and the extensions by the bytes they need at least;
// a packet with bytes left over or too few is an error.  Names are bytes on the wire; paths and
// file names are UTF-8, and one that is not is refused, never changed (U+FFFD for a byte that is
// no letter could stand for another file); other text (messages, long names) is read leniently.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{protocol, Error, Result};

/// the version this speaks
pub const VERSION: u32 = 3;
/// a packet longer than this is refused (OpenSSH's sftp-server takes 256 KiB)
pub const MAX_PACKET: usize = 1 << 20;

/// the packet type SSH_FXP_INIT
pub const INIT: u8 = 1;
/// the packet type SSH_FXP_VERSION
pub const VERSION_PACKET: u8 = 2;
/// the packet type SSH_FXP_OPEN
pub const OPEN: u8 = 3;
/// the packet type SSH_FXP_CLOSE
pub const CLOSE: u8 = 4;
/// the packet type SSH_FXP_READ
pub const READ: u8 = 5;
/// the packet type SSH_FXP_WRITE
pub const WRITE: u8 = 6;
/// the packet type SSH_FXP_LSTAT
pub const LSTAT: u8 = 7;
/// the packet type SSH_FXP_FSTAT
pub const FSTAT: u8 = 8;
/// the packet type SSH_FXP_SETSTAT
pub const SETSTAT: u8 = 9;
/// the packet type SSH_FXP_FSETSTAT
pub const FSETSTAT: u8 = 10;
/// the packet type SSH_FXP_OPENDIR
pub const OPENDIR: u8 = 11;
/// the packet type SSH_FXP_READDIR
pub const READDIR: u8 = 12;
/// the packet type SSH_FXP_REMOVE
pub const REMOVE: u8 = 13;
/// the packet type SSH_FXP_MKDIR
pub const MKDIR: u8 = 14;
/// the packet type SSH_FXP_RMDIR
pub const RMDIR: u8 = 15;
/// the packet type SSH_FXP_REALPATH
pub const REALPATH: u8 = 16;
/// the packet type SSH_FXP_STAT
pub const STAT: u8 = 17;
/// the packet type SSH_FXP_RENAME
pub const RENAME: u8 = 18;
/// the packet type SSH_FXP_STATUS
pub const STATUS: u8 = 101;
/// the packet type SSH_FXP_HANDLE
pub const HANDLE: u8 = 102;
/// the packet type SSH_FXP_DATA
pub const DATA: u8 = 103;
/// the packet type SSH_FXP_NAME
pub const NAME: u8 = 104;
/// the packet type SSH_FXP_ATTRS
pub const ATTRS: u8 = 105;
/// the packet type SSH_FXP_EXTENDED
pub const EXTENDED: u8 = 200;
/// the packet type SSH_FXP_EXTENDED_REPLY
pub const EXTENDED_REPLY: u8 = 201;

/// rename that replaces the target atomically (rename(2))
pub const EXT_POSIX_RENAME: &str = "posix-rename@openssh.com";
/// fsync of an open file
pub const EXT_FSYNC: &str = "fsync@openssh.com";
/// the server's limits: packet, read and write lengths, open handles
pub const EXT_LIMITS: &str = "limits@openssh.com";

/// status codes
pub mod codes {
    /// the status SSH_FX_OK
    pub const OK: u32 = 0;
    /// the status SSH_FX_EOF
    pub const EOF: u32 = 1;
    /// the status SSH_FX_NO_SUCH_FILE
    pub const NO_SUCH_FILE: u32 = 2;
    /// the status SSH_FX_PERMISSION_DENIED
    pub const PERMISSION_DENIED: u32 = 3;
    /// the status SSH_FX_FAILURE
    pub const FAILURE: u32 = 4;
    /// the status SSH_FX_BAD_MESSAGE
    pub const BAD_MESSAGE: u32 = 5;
    /// the status SSH_FX_NO_CONNECTION
    pub const NO_CONNECTION: u32 = 6;
    /// the status SSH_FX_CONNECTION_LOST
    pub const CONNECTION_LOST: u32 = 7;
    /// the status SSH_FX_OP_UNSUPPORTED
    pub const OP_UNSUPPORTED: u32 = 8;

    /// "SSH_FX_FAILURE" for messages
    pub fn name(code: u32) -> &'static str {
        match code {
            OK => "SSH_FX_OK",
            EOF => "SSH_FX_EOF",
            NO_SUCH_FILE => "SSH_FX_NO_SUCH_FILE",
            PERMISSION_DENIED => "SSH_FX_PERMISSION_DENIED",
            FAILURE => "SSH_FX_FAILURE",
            BAD_MESSAGE => "SSH_FX_BAD_MESSAGE",
            NO_CONNECTION => "SSH_FX_NO_CONNECTION",
            CONNECTION_LOST => "SSH_FX_CONNECTION_LOST",
            OP_UNSUPPORTED => "SSH_FX_OP_UNSUPPORTED",
            _ => "SSH_FX_?",
        }
    }
}

/// flags of OPEN
pub mod open {
    /// OPEN: SSH_FXF_READ
    pub const READ: u32 = 0x01;
    /// OPEN: SSH_FXF_WRITE
    pub const WRITE: u32 = 0x02;
    /// OPEN: SSH_FXF_APPEND
    pub const APPEND: u32 = 0x04;
    /// OPEN: SSH_FXF_CREAT
    pub const CREAT: u32 = 0x08;
    /// OPEN: SSH_FXF_TRUNC
    pub const TRUNC: u32 = 0x10;
    /// OPEN: SSH_FXF_EXCL
    pub const EXCL: u32 = 0x20;
}

const A_SIZE: u32 = 0x01;
const A_UIDGID: u32 = 0x02;
const A_PERMISSIONS: u32 = 0x04;
const A_ACMODTIME: u32 = 0x08;
const A_EXTENDED: u32 = 0x8000_0000;

/// the attributes of a file
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attrs {
    pub size: Option<u64>,
    pub uid_gid: Option<(u32, u32)>,
    /// the mode with the file type (0o040000: a folder)
    pub perm: Option<u32>,
    /// (access, modification) in seconds since 1970
    pub times: Option<(u32, u32)>,
    pub ext: Vec<(String, Vec<u8>)>,
}

impl Attrs {
    /// whether the mode says folder
    pub fn is_dir(&self) -> bool {
        self.perm.is_some_and(|p| p & 0o170000 == 0o040000)
    }

    /// whether the mode says regular file (no mode: taken for one)
    pub fn is_file(&self) -> bool {
        self.perm.is_none_or(|p| p & 0o170000 == 0o100000)
    }

    /// the modification time, seconds since 1970
    pub fn mtime(&self) -> Option<i64> {
        self.times.map(|(_, m)| m as i64)
    }

    fn put(&self, w: &mut W) {
        let mut flags = 0;
        if self.size.is_some() {
            flags |= A_SIZE;
        }
        if self.uid_gid.is_some() {
            flags |= A_UIDGID;
        }
        if self.perm.is_some() {
            flags |= A_PERMISSIONS;
        }
        if self.times.is_some() {
            flags |= A_ACMODTIME;
        }
        if !self.ext.is_empty() {
            flags |= A_EXTENDED;
        }
        w.u32(flags);
        if let Some(s) = self.size {
            w.u64(s);
        }
        if let Some((u, g)) = self.uid_gid {
            w.u32(u);
            w.u32(g);
        }
        if let Some(p) = self.perm {
            w.u32(p);
        }
        if let Some((a, m)) = self.times {
            w.u32(a);
            w.u32(m);
        }
        if !self.ext.is_empty() {
            w.u32(self.ext.len() as u32);
            for (t, d) in &self.ext {
                w.str(t.as_bytes());
                w.str(d);
            }
        }
    }

    fn get(r: &mut R) -> Result<Attrs> {
        let flags = r.u32()?;
        let mut a = Attrs::default();
        if flags & A_SIZE != 0 {
            a.size = Some(r.u64()?);
        }
        if flags & A_UIDGID != 0 {
            a.uid_gid = Some((r.u32()?, r.u32()?));
        }
        if flags & A_PERMISSIONS != 0 {
            a.perm = Some(r.u32()?);
        }
        if flags & A_ACMODTIME != 0 {
            a.times = Some((r.u32()?, r.u32()?));
        }
        if flags & A_EXTENDED != 0 {
            let n = r.count(8)?;
            for _ in 0..n {
                a.ext.push((r.string()?, r.bytes()?));
            }
        }
        Ok(a)
    }
}

/// what a client asks
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Open { path: String, flags: u32, attrs: Attrs },
    Close { handle: Vec<u8> },
    Read { handle: Vec<u8>, off: u64, len: u32 },
    Write { handle: Vec<u8>, off: u64, data: Vec<u8> },
    Lstat(String),
    Fstat(Vec<u8>),
    Setstat { path: String, attrs: Attrs },
    Fsetstat { handle: Vec<u8>, attrs: Attrs },
    Opendir(String),
    Readdir(Vec<u8>),
    Remove(String),
    Mkdir { path: String, attrs: Attrs },
    Rmdir(String),
    Realpath(String),
    Stat(String),
    Rename { from: String, to: String },
    /// an extension by its name and its own bytes
    Extended { name: String, data: Vec<u8> },
}

/// an entry of a NAME answer
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Name {
    pub name: String,
    /// as `ls -l` would show it
    pub long: String,
    pub attrs: Attrs,
}

/// what a server answers
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Status { code: u32, message: String },
    Handle(Vec<u8>),
    Data(Vec<u8>),
    Name(Vec<Name>),
    Attrs(Attrs),
    /// an extension's answer, its own bytes
    Extended(Vec<u8>),
}

// ------------------------------------------------------------------ writing

struct W(Vec<u8>);

impl W {
    fn new(kind: u8) -> W {
        W(alloc::vec![0, 0, 0, 0, kind])
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn str(&mut self, s: &[u8]) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s);
    }
    fn done(mut self) -> Vec<u8> {
        let n = (self.0.len() - 4) as u32;
        self.0[..4].copy_from_slice(&n.to_be_bytes());
        self.0
    }
}

/// a client's INIT
pub fn init(version: u32) -> Vec<u8> {
    let mut w = W::new(INIT);
    w.u32(version);
    w.done()
}

/// a server's VERSION with its extensions
pub fn version_packet(version: u32, ext: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut w = W::new(VERSION_PACKET);
    w.u32(version);
    for (n, d) in ext {
        w.str(n.as_bytes());
        w.str(d);
    }
    w.done()
}

/// a request as a packet (with its length)
pub fn request(id: u32, r: &Request) -> Vec<u8> {
    let kind = match r {
        Request::Open { .. } => OPEN,
        Request::Close { .. } => CLOSE,
        Request::Read { .. } => READ,
        Request::Write { .. } => WRITE,
        Request::Lstat(_) => LSTAT,
        Request::Fstat(_) => FSTAT,
        Request::Setstat { .. } => SETSTAT,
        Request::Fsetstat { .. } => FSETSTAT,
        Request::Opendir(_) => OPENDIR,
        Request::Readdir(_) => READDIR,
        Request::Remove(_) => REMOVE,
        Request::Mkdir { .. } => MKDIR,
        Request::Rmdir(_) => RMDIR,
        Request::Realpath(_) => REALPATH,
        Request::Stat(_) => STAT,
        Request::Rename { .. } => RENAME,
        Request::Extended { .. } => EXTENDED,
    };
    let mut w = W::new(kind);
    w.u32(id);
    match r {
        Request::Open { path, flags, attrs } => {
            w.str(path.as_bytes());
            w.u32(*flags);
            attrs.put(&mut w);
        }
        Request::Close { handle } | Request::Fstat(handle) | Request::Readdir(handle) => w.str(handle),
        Request::Read { handle, off, len } => {
            w.str(handle);
            w.u64(*off);
            w.u32(*len);
        }
        Request::Write { handle, off, data } => {
            w.str(handle);
            w.u64(*off);
            w.str(data);
        }
        Request::Lstat(p) | Request::Opendir(p) | Request::Remove(p) | Request::Rmdir(p) | Request::Realpath(p) | Request::Stat(p) => w.str(p.as_bytes()),
        Request::Setstat { path, attrs } | Request::Mkdir { path, attrs } => {
            w.str(path.as_bytes());
            attrs.put(&mut w);
        }
        Request::Fsetstat { handle, attrs } => {
            w.str(handle);
            attrs.put(&mut w);
        }
        Request::Rename { from, to } => {
            w.str(from.as_bytes());
            w.str(to.as_bytes());
        }
        Request::Extended { name, data } => {
            w.str(name.as_bytes());
            w.0.extend_from_slice(data);
        }
    }
    w.done()
}

/// an answer as a packet (with its length)
pub fn reply(id: u32, r: &Reply) -> Vec<u8> {
    let kind = match r {
        Reply::Status { .. } => STATUS,
        Reply::Handle(_) => HANDLE,
        Reply::Data(_) => DATA,
        Reply::Name(_) => NAME,
        Reply::Attrs(_) => ATTRS,
        Reply::Extended(_) => EXTENDED_REPLY,
    };
    let mut w = W::new(kind);
    w.u32(id);
    match r {
        Reply::Status { code, message } => {
            w.u32(*code);
            w.str(message.as_bytes());
            w.str(b"");
        }
        Reply::Handle(h) | Reply::Data(h) => w.str(h),
        Reply::Name(list) => {
            w.u32(list.len() as u32);
            for n in list {
                w.str(n.name.as_bytes());
                w.str(n.long.as_bytes());
                n.attrs.put(&mut w);
            }
        }
        Reply::Attrs(a) => a.put(&mut w),
        Reply::Extended(d) => w.0.extend_from_slice(d),
    }
    w.done()
}

/// the bytes of the OpenSSH extensions' requests: two paths (posix-rename), a handle (fsync)
pub fn ext_paths(a: &str, b: &str) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.str(a.as_bytes());
    w.str(b.as_bytes());
    w.0
}

pub fn ext_handle(h: &[u8]) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.str(h);
    w.0
}

/// limits@openssh.com's answer: (max packet, max read, max write, max open handles)
pub fn ext_limits(v: (u64, u64, u64, u64)) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.u64(v.0);
    w.u64(v.1);
    w.u64(v.2);
    w.u64(v.3);
    w.0
}

pub fn parse_limits(d: &[u8]) -> Result<(u64, u64, u64, u64)> {
    let mut r = R(d);
    let v = (r.u64()?, r.u64()?, r.u64()?, r.u64()?);
    r.end()?;
    Ok(v)
}

/// (the two paths of posix-rename) or (the handle of fsync) from an extension's bytes
pub fn parse_ext_paths(d: &[u8]) -> Result<(String, String)> {
    let mut r = R(d);
    let v = (r.name()?, r.name()?);
    r.end()?;
    Ok(v)
}

pub fn parse_ext_handle(d: &[u8]) -> Result<Vec<u8>> {
    let mut r = R(d);
    let h = r.bytes()?;
    r.end()?;
    Ok(h)
}

// ------------------------------------------------------------------ reading

struct R<'a>(&'a [u8]);

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.0.len() < n {
            return protocol("SFTP: a packet ends early");
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Result<u64> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_be_bytes(a))
    }
    fn bytes(&mut self) -> Result<Vec<u8>> {
        let n = self.u32()? as usize;
        Ok(Vec::from(self.take(n)?))
    }
    fn string(&mut self) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.bytes()?).into_owned())
    }
    // a path or file name (of a request, of a NAME answer): UTF-8, or refused -- a name changed
    // on the way (U+FFFD for a byte that is no letter) could stand for another file
    fn name(&mut self) -> Result<String> {
        String::from_utf8(self.bytes()?).map_err(|_| Error::Protocol(String::from("SFTP: a file name that is not UTF-8 (refused, not changed)")))
    }
    // a count of entries, each at least `min` bytes: no more than the packet can hold
    fn count(&mut self, min: usize) -> Result<usize> {
        let n = self.u32()? as usize;
        if n.saturating_mul(min) > self.0.len() {
            return protocol("SFTP: more entries than the packet holds");
        }
        Ok(n)
    }
    fn end(&self) -> Result<()> {
        if self.0.is_empty() { Ok(()) } else { protocol("SFTP: bytes left over in a packet") }
    }
}

/// INIT's version (a server's side)
pub fn parse_init(body: &[u8]) -> Result<u32> {
    let mut r = R(body);
    if r.u8()? != INIT {
        return protocol("SFTP: no INIT");
    }
    let v = r.u32()?;
    // (extensions of a client may follow, each a name and its data: read whole, none taken --
    // bytes that are no whole pair are an error)
    while !r.0.is_empty() {
        r.string()?;
        r.bytes()?;
    }
    Ok(v)
}

/// VERSION's version and extensions
pub fn parse_version(body: &[u8]) -> Result<(u32, Vec<(String, Vec<u8>)>)> {
    let mut r = R(body);
    if r.u8()? != VERSION_PACKET {
        return protocol("SFTP: no VERSION");
    }
    let v = r.u32()?;
    let mut ext = Vec::new();
    while !r.0.is_empty() {
        ext.push((r.string()?, r.bytes()?));
    }
    Ok((v, ext))
}

/// a request (a server's side)
pub fn parse_request(body: &[u8]) -> Result<(u32, Request)> {
    let mut r = R(body);
    let kind = r.u8()?;
    let id = r.u32()?;
    let req = match kind {
        OPEN => Request::Open { path: r.name()?, flags: r.u32()?, attrs: Attrs::get(&mut r)? },
        CLOSE => Request::Close { handle: r.bytes()? },
        READ => Request::Read { handle: r.bytes()?, off: r.u64()?, len: r.u32()? },
        WRITE => Request::Write { handle: r.bytes()?, off: r.u64()?, data: r.bytes()? },
        LSTAT => Request::Lstat(r.name()?),
        FSTAT => Request::Fstat(r.bytes()?),
        SETSTAT => Request::Setstat { path: r.name()?, attrs: Attrs::get(&mut r)? },
        FSETSTAT => Request::Fsetstat { handle: r.bytes()?, attrs: Attrs::get(&mut r)? },
        OPENDIR => Request::Opendir(r.name()?),
        READDIR => Request::Readdir(r.bytes()?),
        REMOVE => Request::Remove(r.name()?),
        MKDIR => Request::Mkdir { path: r.name()?, attrs: Attrs::get(&mut r)? },
        RMDIR => Request::Rmdir(r.name()?),
        REALPATH => Request::Realpath(r.name()?),
        STAT => Request::Stat(r.name()?),
        RENAME => Request::Rename { from: r.name()?, to: r.name()? },
        EXTENDED => {
            let name = r.string()?;
            let data = Vec::from(r.0);
            r.0 = &[];
            Request::Extended { name, data }
        }
        k => return Err(Error::Protocol(alloc::format!("SFTP: request type {}", k))),
    };
    r.end()?;
    Ok((id, req))
}

/// an answer (a client's side)
pub fn parse_reply(body: &[u8]) -> Result<(u32, Reply)> {
    let mut r = R(body);
    let kind = r.u8()?;
    let id = r.u32()?;
    let rep = match kind {
        STATUS => {
            let code = r.u32()?;
            // (servers of version 3 before the draft's last revisions end after the code)
            let message = if r.0.is_empty() { String::new() } else { r.string()? };
            if !r.0.is_empty() {
                let _lang = r.bytes()?;
            }
            Reply::Status { code, message }
        }
        HANDLE => {
            // (a handle is at most 256 bytes, SFTP v3)
            let h = r.bytes()?;
            if h.len() > 256 {
                return protocol("SFTP: a handle of more than 256 bytes");
            }
            Reply::Handle(h)
        }
        DATA => Reply::Data(r.bytes()?),
        NAME => {
            let n = r.count(12)?;
            let mut list = Vec::with_capacity(n);
            for _ in 0..n {
                list.push(Name { name: r.name()?, long: r.string()?, attrs: Attrs::get(&mut r)? });
            }
            Reply::Name(list)
        }
        ATTRS => Reply::Attrs(Attrs::get(&mut r)?),
        EXTENDED_REPLY => {
            let d = Vec::from(r.0);
            r.0 = &[];
            Reply::Extended(d)
        }
        k => return Err(Error::Protocol(alloc::format!("SFTP: answer type {}", k))),
    };
    r.end()?;
    Ok((id, rep))
}

/// Bytes from a stream into whole packets: push what came, take packets (their bodies, after
/// the length) while there are; a length over `max` is an error.
pub struct Framer {
    buf: Vec<u8>,
    max: usize,
}

impl Framer {
    pub fn new(max: usize) -> Framer {
        Framer { buf: Vec::new(), max }
    }

    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// the next whole packet's body, if one is there
    pub fn next(&mut self) -> Result<Option<Vec<u8>>> {
        if self.buf.len() < 4 {
            return Ok(None);
        }
        let n = u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
        if n == 0 || n > self.max {
            return Err(Error::Protocol(alloc::format!("SFTP: a packet of {} bytes", n)));
        }
        if self.buf.len() < 4 + n {
            return Ok(None);
        }
        let body = Vec::from(&self.buf[4..4 + n]);
        self.buf.drain(..4 + n);
        Ok(Some(body))
    }

    /// bytes that came and are no whole packet yet
    pub fn pending(&self) -> usize {
        self.buf.len()
    }
}
