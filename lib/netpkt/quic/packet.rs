// packet -- QUIC's packets (RFC 9000 17): long headers (Initial, 0-RTT, Handshake, Retry),
// short headers, Version Negotiation; packet numbers, their truncation and recovery (A.2, A.3);
// header protection on and off (RFC 9001 5.4); the Retry and the stateless reset

use alloc::vec::Vec;

use super::crypto::{retry_tag, HeaderKey};
use super::{put_varint, varint_len, Rd, MAX_CID_LEN, VERSION};

/// the kinds of packets
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Initial,
    ZeroRtt,
    Handshake,
    Retry,
    /// a short header (1-RTT)
    Short,
    VersionNegotiation,
    /// a long header of a version we do not speak (its connection IDs are read)
    Unsupported,
}

/// a packet's header as read before its protection comes off
#[derive(Clone, Debug)]
pub struct Header<'a> {
    pub kind: Kind,
    pub version: u32,
    pub dcid: &'a [u8],
    pub scid: &'a [u8],
    /// an Initial's token, a Retry's token; a Version Negotiation's list of versions
    pub token: &'a [u8],
    /// where the packet number begins
    pub pn_offset: usize,
    /// where this packet ends in its datagram (a short header: the datagram's end)
    pub end: usize,
}

impl Header<'_> {
    pub fn long(&self) -> bool {
        !matches!(self.kind, Kind::Short)
    }
}

/// the header of the packet at the start of `d`; `short_dcid` is the length of our connection
/// IDs (short headers do not carry it).  None: not a QUIC packet we can read (cut short, the fixed
/// bit clear, a connection ID longer than 20 bytes)
pub fn parse(d: &[u8], short_dcid: usize) -> Option<Header<'_>> {
    // a length no connection ID may have (and no sum below may overflow)
    if short_dcid > super::MAX_CID_LEN {
        return None;
    }
    let first = *d.first()?;
    if first & 0x80 == 0 {
        // short header (RFC 9000 17.3): the fixed bit must be set
        if first & 0x40 == 0 || d.len() < 1 + short_dcid {
            return None;
        }
        return Some(Header { kind: Kind::Short, version: VERSION, dcid: &d[1..1 + short_dcid], scid: &[], token: &[], pn_offset: 1 + short_dcid, end: d.len() });
    }
    let mut r = Rd::new(&d[1..]);
    let version = r.u32()?;
    let n = r.u8()? as usize;
    let dcid = r.take(n)?;
    let n = r.u8()? as usize;
    let scid = r.take(n)?;
    if version == 0 {
        // Version Negotiation (17.2.1): the rest is versions
        return Some(Header { kind: Kind::VersionNegotiation, version, dcid, scid, token: r.b, pn_offset: d.len(), end: d.len() });
    }
    if version != VERSION {
        return Some(Header { kind: Kind::Unsupported, version, dcid, scid, token: &[], pn_offset: d.len(), end: d.len() });
    }
    if dcid.len() > MAX_CID_LEN || scid.len() > MAX_CID_LEN || first & 0x40 == 0 {
        return None;
    }
    let kind = match (first >> 4) & 3 {
        0 => Kind::Initial,
        1 => Kind::ZeroRtt,
        2 => Kind::Handshake,
        _ => Kind::Retry,
    };
    if kind == Kind::Retry {
        // the token, then the 16 bytes of the integrity tag
        if r.b.len() < 16 {
            return None;
        }
        let token = &r.b[..r.b.len() - 16];
        return Some(Header { kind, version, dcid, scid, token, pn_offset: d.len(), end: d.len() });
    }
    let token = if kind == Kind::Initial {
        let n = r.varint()?;
        r.take(usize::try_from(n).ok()?)?
    } else {
        &[]
    };
    let len = usize::try_from(r.varint()?).ok()?;
    let pn_offset = d.len() - r.b.len();
    let end = pn_offset.checked_add(len)?;
    if end > d.len() {
        return None;
    }
    Some(Header { kind, version, dcid, scid, token, pn_offset, end })
}

/// removes header protection in place (RFC 9001 5.4.1): the first byte and the packet number
/// unmasked -> (packet number length, the truncated packet number).  None: too short to sample
pub fn unprotect(d: &mut [u8], pn_offset: usize, end: usize, hp: &HeaderKey) -> Option<(usize, u64)> {
    // the sample within the packet, the sums checked (any offset given: None, never a panic)
    if end > d.len() || end.checked_sub(pn_offset).is_none_or(|room| room < 20) {
        return None;
    }
    let s = pn_offset + 4;
    let mut sample = [0u8; 16];
    sample.copy_from_slice(&d[s..s + 16]);
    let mask = hp.mask(&sample);
    d[0] ^= mask[0] & if d[0] & 0x80 != 0 { 0x0f } else { 0x1f };
    let n = (d[0] & 3) as usize + 1;
    let mut pn = 0u64;
    for i in 0..n {
        d[pn_offset + i] ^= mask[1 + i];
        pn = pn << 8 | d[pn_offset + i] as u64;
    }
    Some((n, pn))
}

/// puts header protection on a packet whose packet number of `pn_len` bytes begins at
/// `pn_offset` (the payload sealed, at least 4 bytes after the packet number's start besides
/// the 16 sampled)
pub fn protect(p: &mut [u8], pn_offset: usize, pn_len: usize, hp: &HeaderKey) {
    let s = pn_offset + 4;
    let mut sample = [0u8; 16];
    sample.copy_from_slice(&p[s..s + 16]);
    let mask = hp.mask(&sample);
    p[0] ^= mask[0] & if p[0] & 0x80 != 0 { 0x0f } else { 0x1f };
    for i in 0..pn_len {
        p[pn_offset + i] ^= mask[1 + i];
    }
}

/// the full packet number of a truncated one (RFC 9000 A.3); `largest` is the largest received
/// in its space
pub fn decode_pn(largest: Option<u64>, truncated: u64, pn_len: usize) -> u64 {
    let expected = largest.map_or(0, |l| l + 1);
    let win = 1u64 << (pn_len * 8);
    let hwin = win / 2;
    let mask = win - 1;
    let candidate = (expected & !mask) | truncated;
    if candidate + hwin <= expected && candidate < (1u64 << 62) - win {
        candidate + win
    } else if candidate > expected + hwin && candidate >= win {
        candidate - win
    } else {
        candidate
    }
}

/// the bytes a packet number takes, given the largest the peer acknowledged (RFC 9000 A.2):
/// twice the distance must fit
pub fn pn_len(pn: u64, largest_acked: Option<u64>) -> usize {
    let range = 2 * (pn - largest_acked.map_or(0, |l| l.min(pn)) + if largest_acked.is_none() { 1 } else { 0 });
    if range < 1 << 8 {
        1
    } else if range < 1 << 16 {
        2
    } else if range < 1 << 24 {
        3
    } else {
        4
    }
}

/// the long header type bits
pub fn long_type(kind: Kind) -> u8 {
    match kind {
        Kind::Initial => 0,
        Kind::ZeroRtt => 1,
        Kind::Handshake => 2,
        _ => 3,
    }
}

/// a long header (Initial, 0-RTT, Handshake) up to its packet number, for a payload (sealed, the
/// tag included) of `payload` bytes -> the offset of the packet number
#[allow(clippy::too_many_arguments)]
pub fn long_header(out: &mut Vec<u8>, kind: Kind, dcid: &[u8], scid: &[u8], token: &[u8], pn: u64, pn_len: usize, payload: usize) -> usize {
    out.push(0xc0 | long_type(kind) << 4 | (pn_len as u8 - 1));
    out.extend_from_slice(&VERSION.to_be_bytes());
    out.push(dcid.len() as u8);
    out.extend_from_slice(dcid);
    out.push(scid.len() as u8);
    out.extend_from_slice(scid);
    if kind == Kind::Initial {
        put_varint(out, token.len() as u64);
        out.extend_from_slice(token);
    }
    put_length(out, (pn_len + payload) as u64);
    let at = out.len();
    put_pn(out, pn, pn_len);
    at
}

/// a long header's Length: two bytes up to 16383 (QUIC takes a varint longer than it needs, RFC
/// 9000 16), so a packet padded byte by byte grows byte by byte (a minimal Length would jump from
/// one byte to two at 64 and overshoot a datagram's 1200)
fn put_length(out: &mut Vec<u8>, n: u64) {
    if n < 16384 {
        out.extend_from_slice(&(0x4000 | n as u16).to_be_bytes());
    } else {
        put_varint(out, n);
    }
}

fn length_len(n: u64) -> usize {
    if n < 16384 { 2 } else { varint_len(n) }
}

/// the bytes of a long header before its packet number
pub fn long_header_len(kind: Kind, dcid: usize, scid: usize, token: usize, pn_len: usize, payload: usize) -> usize {
    let t = if kind == Kind::Initial { varint_len(token as u64) + token } else { 0 };
    1 + 4 + 1 + dcid + 1 + scid + t + length_len((pn_len + payload) as u64)
}

/// a short header up to its packet number -> the offset of the packet number
pub fn short_header(out: &mut Vec<u8>, dcid: &[u8], key_phase: bool, pn: u64, pn_len: usize) -> usize {
    out.push(0x40 | (key_phase as u8) << 2 | (pn_len as u8 - 1));
    out.extend_from_slice(dcid);
    let at = out.len();
    put_pn(out, pn, pn_len);
    at
}

fn put_pn(out: &mut Vec<u8>, pn: u64, n: usize) {
    out.extend_from_slice(&pn.to_be_bytes()[8 - n..]);
}

/// a Version Negotiation packet (RFC 9000 17.2.1) answering a client's long header: its
/// connection IDs swapped, our versions; `random` fills the unused bits
pub fn version_negotiation(client_dcid: &[u8], client_scid: &[u8], versions: &[u32], random: u8) -> Vec<u8> {
    let mut p = Vec::new();
    p.push(0x80 | (random & 0x7f) | 0x40);
    p.extend_from_slice(&0u32.to_be_bytes());
    p.push(client_scid.len() as u8);
    p.extend_from_slice(client_scid);
    p.push(client_dcid.len() as u8);
    p.extend_from_slice(client_dcid);
    for v in versions {
        p.extend_from_slice(&v.to_be_bytes());
    }
    p
}

/// the versions of a Version Negotiation packet's list (None: not a whole number of them)
pub fn versions(list: &[u8]) -> Option<Vec<u32>> {
    // at least one version, whole ones (an empty list is no Version Negotiation)
    if list.is_empty() || list.len() % 4 != 0 {
        return None;
    }
    Some(list.chunks(4).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]])).collect())
}

/// a Retry (RFC 9000 17.2.5) to a client whose Initial came with `client_dcid` and
/// `client_scid`: the new connection ID the client sends to, the token, the integrity tag
pub fn retry(client_dcid: &[u8], client_scid: &[u8], new_scid: &[u8], token: &[u8], random: u8) -> Vec<u8> {
    let mut p = Vec::new();
    p.push(0xc0 | 3 << 4 | (random & 0x0f));
    p.extend_from_slice(&VERSION.to_be_bytes());
    p.push(client_scid.len() as u8);
    p.extend_from_slice(client_scid);
    p.push(new_scid.len() as u8);
    p.extend_from_slice(new_scid);
    p.extend_from_slice(token);
    let tag = retry_tag(client_dcid, &p);
    p.extend_from_slice(&tag);
    p
}

/// a Retry's integrity tag is right for the Destination Connection ID the client sent first
pub fn retry_valid(p: &[u8], odcid: &[u8]) -> bool {
    if p.len() < 16 + 7 {
        return false;
    }
    let (body, tag) = p.split_at(p.len() - 16);
    ::crypto::ct_eq(&retry_tag(odcid, body), tag)
}

/// the shortest stateless reset (RFC 9000 10.3): 5 bytes that look random, the 16 of the token
pub const MIN_RESET: usize = 21;

/// a stateless reset: what looks like a short header with random bytes, the token last;
/// `random` gives the bytes before the token -- at least MIN_RESET - 16 (5) of them, or what
/// comes out is shorter than a reset may be and the peer does not take it as one
pub fn stateless_reset(token: &[u8; 16], random: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(random.len() + 16);
    p.extend_from_slice(random);
    if let Some(f) = p.first_mut() {
        *f = 0x40 | (*f & 0x3f);
    }
    p.extend_from_slice(token);
    p
}
