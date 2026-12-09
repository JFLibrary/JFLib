// endpoint -- what a QUIC server does with a datagram no connection takes (RFC 9000 5.2.2, 6, 8.1,
// 10.3, 17.2.5): a Version Negotiation for a version it does not speak, a Retry or a new
// connection for a client's first Initial (with its token checked), a stateless reset for a short
// header of a connection it no longer has; the tokens of Retry and NEW_TOKEN, sealed with a key
// of the server's; the stateless reset tokens of connection IDs

use alloc::vec::Vec;

use super::conn::First;
use super::packet::{self, Kind};
use super::{crypto, frame};
use super::{Addr, CID_LEN, INVALID_TOKEN, MIN_DATAGRAM, VERSION};

/// the stateless reset token of one of our connection IDs (RFC 9000 10.3.2): HMAC-SHA256 under
/// the endpoint's key, so a server that lost the connection still knows it
pub fn reset_token(key: &[u8; 32], cid: &[u8]) -> [u8; 16] {
    let mut m = Vec::with_capacity(6 + cid.len());
    m.extend_from_slice(b"reset ");
    m.extend_from_slice(cid);
    let h = ::crypto::hmac_sha256(key, &m);
    let mut t = [0u8; 16];
    t.copy_from_slice(&h[..16]);
    t
}

/// what a token proved
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// of our Retry: the client's original Destination Connection ID, and the Source
    /// Connection ID the Retry gave (the second Initial's Destination)
    Retry { odcid: Vec<u8>, retry_scid: Vec<u8> },
    /// of NEW_TOKEN on an earlier connection
    New,
}

const TOKEN_FORMAT: u8 = 2;
/// a Retry token lasts 10 seconds, a NEW_TOKEN token a day
pub const RETRY_TOKEN_MS: u64 = 10_000;
pub const NEW_TOKEN_MS: u64 = 86_400_000;

/// a server's tokens (RFC 9000 8.1.3, 8.1.4): sealed with ChaCha20-Poly1305 under its key, bound
/// to the client's address (a Retry token to its port too), with the time they were made
pub struct Tokens {
    key: [u8; 32],
}

impl Drop for Tokens {
    fn drop(&mut self) {
        ::crypto::zeroize(&mut self.key);
    }
}

fn aad(addr: &Addr, with_port: bool) -> Vec<u8> {
    let mut a = Vec::from(&addr.ip[..]);
    if with_port {
        a.extend_from_slice(&addr.port.to_be_bytes());
    }
    // (a link-local address's: on another link it is another host's)
    if addr.zone != 0 {
        a.extend_from_slice(&addr.zone.to_be_bytes());
    }
    a
}

impl Tokens {
    pub fn new(key: [u8; 32]) -> Tokens {
        Tokens { key }
    }

    fn seal(&self, kind: u8, addr: &Addr, odcid: &[u8], rscid: &[u8], now_ms: u64, nonce: [u8; 12]) -> Vec<u8> {
        let mut plain = Vec::new();
        plain.push(TOKEN_FORMAT);
        plain.push(kind);
        plain.extend_from_slice(&now_ms.to_be_bytes());
        plain.push(odcid.len() as u8);
        plain.extend_from_slice(odcid);
        plain.push(rscid.len() as u8);
        plain.extend_from_slice(rscid);
        let sealed = ::crypto::aead::seal(&self.key, &nonce, &aad(addr, kind == b'R'), &plain);
        let mut t = Vec::with_capacity(12 + sealed.len());
        t.push(kind);
        t.extend_from_slice(&nonce);
        t.extend_from_slice(&sealed);
        t
    }

    /// a Retry's token for a client at `addr` whose first Initial went to `odcid`, the Retry
    /// giving it `retry_scid` (its second Initial must go to that one)
    /// `nonce`: 12 bytes never used before with this key (random ones; a second token under the same
    /// nonce gives both away and lets others be forged)
    pub fn retry_token(&self, addr: &Addr, odcid: &[u8], retry_scid: &[u8], now_ms: u64, nonce: [u8; 12]) -> Vec<u8> {
        self.seal(b'R', addr, odcid, retry_scid, now_ms, nonce)
    }

    /// a token for NEW_TOKEN (its next connections from the same address skip the Retry)
    /// `nonce`: 12 bytes never used before with this key (random ones; a second token under the same
    /// nonce gives both away and lets others be forged)
    pub fn new_token(&self, addr: &Addr, now_ms: u64, nonce: [u8; 12]) -> Vec<u8> {
        self.seal(b'N', addr, &[], &[], now_ms, nonce)
    }

    /// a token of ours, fresh, for this address (None: not one, another address, too old)
    pub fn check(&self, token: &[u8], addr: &Addr, now_ms: u64) -> Option<TokenKind> {
        if token.len() < 1 + 12 + 16 {
            return None;
        }
        let kind = token[0];
        if kind != b'R' && kind != b'N' {
            return None;
        }
        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&token[1..13]);
        let plain = ::crypto::aead::open(&self.key, &nonce, &aad(addr, kind == b'R'), &token[13..])?;
        if plain.len() < 11 || plain[0] != TOKEN_FORMAT || plain[1] != kind {
            return None;
        }
        let at = u64::from_be_bytes(plain[2..10].try_into().ok()?);
        let n = plain[10] as usize;
        let odcid = plain.get(11..11 + n)?;
        let m = *plain.get(11 + n)? as usize;
        let rscid = plain.get(12 + n..12 + n + m)?;
        let life = if kind == b'R' { RETRY_TOKEN_MS } else { NEW_TOKEN_MS };
        if now_ms < at.saturating_sub(1000) || now_ms - at.min(now_ms) > life {
            return None;
        }
        Some(if kind == b'R' { TokenKind::Retry { odcid: Vec::from(odcid), retry_scid: Vec::from(rscid) } } else { TokenKind::New })
    }
}

/// a server's Initial with CONNECTION_CLOSE `code` to a client's first Initial: under the Initial
/// keys of the client's Destination Connection ID, to its Source Connection ID
fn initial_close(client_dcid: &[u8], client_scid: &[u8], our_scid: &[u8], code: u64) -> Vec<u8> {
    let (_, server) = crypto::Keys::initial(client_dcid);
    let mut payload = Vec::new();
    frame::put(&mut payload, &frame::Frame::Close { app: false, code, frame_type: 0, reason: &[] });
    // room for header protection's sample (RFC 9001 5.4.2): PADDING
    while payload.len() < 20 {
        payload.push(0);
    }
    let mut out = Vec::new();
    let pn_off = packet::long_header(&mut out, Kind::Initial, client_scid, our_scid, &[], 0, 1, payload.len() + 16);
    let hdr_len = out.len();
    out.extend_from_slice(&payload);
    let (hdr, body) = out.split_at_mut(hdr_len);
    let tag = server.packet.seal(0, hdr, body);
    out.extend_from_slice(&tag);
    packet::protect(&mut out, pn_off, 1, &server.header);
    out
}

/// whether a client's Initial opens under the keys of its Destination Connection ID (RFC 9001 5.2;
/// after a Retry that is the ID the Retry gave, or whichever the client chose instead)
fn opens(d: &[u8], h: &packet::Header) -> bool {
    let (client, _) = crypto::Keys::initial(h.dcid);
    let Some(mut p) = d.get(..h.end).map(Vec::from) else { return false };
    let Some((pn_len, pn)) = packet::unprotect(&mut p, h.pn_offset, h.end, &client.header) else { return false };
    let hdr = h.pn_offset + pn_len;
    if h.end < hdr + 16 {
        return false;
    }
    let (aad, rest) = p.split_at_mut(hdr);
    let (body, tag) = rest.split_at_mut(h.end - hdr - 16);
    // (the first packets of a connection: their number is the truncated one)
    <[u8; 16]>::try_from(&*tag).is_ok_and(|tag| client.packet.open(pn, aad, body, &tag))
}

/// what to do with a datagram no connection took
#[derive(Debug)]
pub enum Action {
    /// a client's first Initial: make a connection (Conn::server), then give it the datagram
    Accept(First),
    /// send this datagram back to the sender
    Answer(Vec<u8>),
    Drop,
}

/// the settings of the decision
pub struct Policy<'a> {
    pub tokens: &'a Tokens,
    /// every client without a valid token gets a Retry first (its address proven before work)
    pub retry: bool,
    /// the key of stateless resets (as Config::reset_key)
    pub reset_key: &'a [u8; 32],
    /// a stateless reset may go (the caller limits their rate)
    pub may_reset: bool,
}

/// the Destination Connection ID a datagram is for (to look its connection up); None: not a
/// QUIC packet a server reads
pub fn dcid_of(d: &[u8]) -> Option<&[u8]> {
    packet::parse(d, CID_LEN).map(|h| h.dcid)
}

/// a datagram from `from` that no connection took; `random` gives the unpredictable bytes
pub fn unknown(d: &[u8], from: &Addr, policy: &Policy, now_ms: u64, random: [u8; 32]) -> Action {
    let Some(h) = packet::parse(d, CID_LEN) else { return Action::Drop };
    match h.kind {
        // a version we do not speak, in a datagram as long as a client's first must be: the
        // versions we do (RFC 9000 6.1), with a reserved one (0x?a?a?a?a, 15)
        Kind::Unsupported if d.len() >= MIN_DATAGRAM => {
            let grease = (u32::from_be_bytes([random[0], random[1], random[2], random[3]]) & 0xf0f0_f0f0) | 0x0a0a_0a0a;
            Action::Answer(packet::version_negotiation(h.dcid, h.scid, &[VERSION, grease], random[4]))
        }
        Kind::Initial => {
            // the client's first Initial travels in 1200 bytes and has a DCID of 8 or more (7.2)
            if d.len() < MIN_DATAGRAM || h.dcid.len() < 8 {
                return Action::Drop;
            }
            let checked = if h.token.is_empty() { None } else { policy.tokens.check(h.token, from, now_ms) };
            // the refusal of a token is for an Initial that is valid otherwise (RFC 9000 8.1.2): one
            // that does not open is no client's, and dropped
            let refuse = || if opens(d, &h) { Action::Answer(initial_close(h.dcid, h.scid, &random[8..8 + CID_LEN], INVALID_TOKEN)) } else { Action::Drop };
            // ... and takes no connection's place either, whatever its token says
            let accept = |odcid: &[u8], retried: bool, validated: bool| {
                if !opens(d, &h) {
                    return Action::Drop;
                }
                Action::Accept(First { dcid: Vec::from(h.dcid), scid: Vec::from(h.scid), odcid: Vec::from(odcid), retried, validated, from: *from })
            };
            match checked {
                // the second Initial goes to the ID the Retry gave (RFC 9000 7.3: that ID becomes
                // retry_source_connection_id); another with the token is refused
                Some(TokenKind::Retry { odcid, retry_scid }) if retry_scid == h.dcid => accept(&odcid, true, true),
                Some(TokenKind::Retry { .. }) => refuse(),
                Some(TokenKind::New) => accept(h.dcid, false, true),
                // a Retry token that does not hold (expired, another address): the client took a
                // Retry already and would ignore a second one -- INVALID_TOKEN at once instead
                // of its handshake timing out (RFC 9000 8.1.2), whatever the policy says now (a
                // server that asked for Retry when its table was full may not now)
                None if h.token.first() == Some(&b'R') => refuse(),
                // (a Retry costs no state: it is made without opening the packet)
                None if policy.retry => {
                    let mut scid = [0u8; CID_LEN];
                    scid.copy_from_slice(&random[8..8 + CID_LEN]);
                    let mut nonce = [0u8; 12];
                    nonce.copy_from_slice(&random[16..28]);
                    let token = policy.tokens.retry_token(from, h.dcid, &scid, now_ms, nonce);
                    Action::Answer(packet::retry(h.dcid, h.scid, &scid, &token, random[5]))
                }
                None => accept(h.dcid, false, false),
            }
        }
        // a short header of a connection we no longer have: a stateless reset, shorter than what
        // came so that two endpoints never answer each other in a loop (10.3.3)
        Kind::Short if policy.may_reset && d.len() > packet::MIN_RESET => {
            let token = reset_token(policy.reset_key, h.dcid);
            let n = (d.len() - 1).clamp(packet::MIN_RESET, 43);
            let mut fill = Vec::with_capacity(n - 16);
            let mut seed = random;
            while fill.len() < n - 16 {
                let take = (n - 16 - fill.len()).min(32);
                fill.extend_from_slice(&seed[..take]);
                seed = ::crypto::sha256(&seed);
            }
            Action::Answer(packet::stateless_reset(&token, &fill))
        }
        _ => Action::Drop,
    }
}
