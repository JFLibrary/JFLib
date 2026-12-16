// ssh -- SSH version 2 without I/O (RFC 4250 to 4254, 4344, 5647, 5656, 8308, 8332, 8709, 8731,
// draft-ietf-sshm-mlkem-hybrid-kex): the codec and
// a core for both sides of a connection: feed it the bytes that came, take the bytes to send and
// the events; no sockets, no clock.  Random bytes come from a seed the caller passes in, so a
// connection is the same byte for byte for the same seed
//
//   PORT                     22
//   MSG_*, msg_name(code)    the message numbers and their names
//   DISC_*, reason_name(c)   the reason codes of SSH_MSG_DISCONNECT
//   W, R                     writing and reading the wire types (byte, boolean, uint32, string,
//                            mpint, name-list)
//   KeyPair                  Ed25519, ECDSA (P-256, P-384) or RSA: generate from the caller's
//                            random bytes, blob(), key_type() ("ssh-ed25519", "ecdsa-sha2-nistp256",
//                            "ssh-rsa"), alg() / algs() (RSA: rsa-sha2-512, rsa-sha2-256),
//                            sign(data) / sign_with(alg, data), bits(), public_line(comment),
//                            private_file(comment), private_file_encrypted(comment, passphrase,
//                            salt, rounds, check) and parse_private(text) / parse_private_with(text,
//                            passphrase) (OpenSSH's "OPENSSH PRIVATE KEY" format; encrypted with
//                            bcrypt_pbkdf and AES-CTR or -CBC as ssh-keygen writes it) -> KeyFileError
//   KnownHosts::parse(text) / check(host, port, blob) -> HostStatus (Known, Changed, Revoked,
//                            Unknown) / line(host, port, blob, salt): known_hosts with patterns,
//                            negations, [host]:port, hashed names (|1|...) and @revoked
//   verify(alg, blob, data, sig) (RSA keys under 2048 bits refused), fingerprint(blob) ("SHA256:..."),
//   blob_type(blob), blob_bits(blob),
//   parse_public(line) -> PublicLine { key_type, blob, comment }  (authorized_keys, known_hosts)
//   KexInit                  parse / to_payload; negotiate(client, server) -> Algos
//   exchange_hash(...), derive_key(k, h, letter, session_id, len)   RFC 4253 7.2, RFC 5656 4;
//                            exchange_hash_enc / derive_key_enc with K encoded already (a string
//                            for mlkem768x25519-sha256)
//   Cipher                   one direction's protection: make(name, key, iv, mac) / make_mac(name,
//                            mac name, ..), key_len(name), mac_len(mac), padding(n), seal(seq,
//                            payload, pad), open(seq, rx, head)
//   Config                   ident ("SSH-2.0-..."), kex, ciphers, MACs, host key algorithms, the
//                            methods a failed login names, rekey_bytes, auto_window
//   Core::client(cfg, seed) / Core::server(cfg, keys, seed)
//     push(bytes)            what the connection brought; take_out() the bytes to send;
//     take_events()          what happened (Event); dead(): nothing more will come or go
//     host_key_verdict(ok)   the client's answer to Event::HostKey (the exchange waits for it)
//     auth_none / auth_password / auth_key(user, ..)   the client's logins (after Event::AuthReady)
//     auth_accept / auth_reject / auth_pk_ok(alg, blob) / banner(text)   the server's answers to
//                            Event::AuthRequest (they may come later: a RADIUS server may be asked)
//     open_session() -> id, open_direct_tcpip(host, port, from, from_port) -> id,
//     accept_channel(id) / refuse_channel(id, reason, text), channel_target(id) (a direct-tcpip
//     request's), request(id, Request, want_reply), reply(id, ok), send(id, bytes),
//     send_ext(id, 1, bytes) -> what went (it does not wait), eof(id), close(id), consumed(id, n)
//     (auto_window false: the window opens as the embedder takes the data)
//                            channels, with windows both ways (what the window does not take
//                            waits; data past ours, or before a channel is open, ends the
//                            connection); at most 64 the peer opens
//     rekey()                a new key exchange, as either side may start one (it starts by
//                            itself after rekey_bytes either way (0: not by bytes) or 2^31 packets)
//     disconnect(reason, text)
//     algos() / session_id() / peer_ident() / authenticated() / encrypted() / footprint() /
//     noise() (messages skipped in a row) / server_sig_algs()
//   Event                    PeerIdent, Algos, HostKey, Encrypted, AuthReady, Banner, AuthSuccess,
//                            AuthFailure, AuthRequest, ChannelOpen, ChannelOpened, ChannelRefused,
//                            ChannelRequest, ChannelReply, Data, Eof, Closed, Debug, Unimplemented,
//                            Rekeyed, Disconnected, Failed
//   Part, dissect(segment)   what a dissector sees in a TCP segment: the identification line,
//                            packets in the clear with their fields, or bytes that are no packet
//                            in the clear (encrypted, or the rest of one)
//
// Algorithms: key exchange mlkem768x25519-sha256 (ML-KEM-768 with X25519, OpenSSH 10's default)
// and curve25519-sha256 (also under the name @libssh.org); host and user keys ssh-ed25519,
// ecdsa-sha2-nistp256 / -nistp384, rsa-sha2-512 and rsa-sha2-256; ciphers
// chacha20-poly1305@openssh.com, aes256-gcm@openssh.com, aes128-gcm@openssh.com, aes256-ctr and
// aes128-ctr with hmac-sha2-256-etm@openssh.com, hmac-sha2-512-etm@openssh.com (encrypt-then-MAC,
// preferred), hmac-sha2-256 or hmac-sha2-512; compression none.  RFC 8308: a client offers
// ext-info-c and reads the server's server-sig-algs (an RSA key logs in with rsa-sha2-512 when it
// is named), a server sends its server-sig-algs.  Not here: the older ssh-rsa with SHA-1, DSA,
// certificates, remote forwarding (a channel of another type is the embedder's to refuse).
// OpenSSH's strict key exchange (kex-strict-c/s-v00@openssh.com, against the Terrapin prefix
// truncation, CVE-2023-48795) is offered in the first KEXINIT and kept when the peer offers it
// too: the peer's KEXINIT must be its first packet, nothing but key exchange messages may come
// during the first exchange, and each direction counts its packets from 0 again after a NEWKEYS.
//
// The embedder decides what the protocol leaves open: which host key to trust, who logs in, which
// channels and requests to take.  A protocol error from the peer sends SSH_MSG_DISCONNECT and
// ends in Event::Failed.  netio::ssh is the other SSH of the library, a blocking client on real
// sockets.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crypto::aes::Aes;
use crypto::gcm::AesGcm;
use crypto::ecdsa::{self, Curve};
use crypto::ed25519;
use crypto::rsa;
use crypto::mlkem::{self, Params as Kem};
use crypto::{chacha, poly1305, x25519, HashAlg};

/// the well-known port
pub const PORT: u16 = 22;

pub const MSG_DISCONNECT: u8 = 1;
pub const MSG_IGNORE: u8 = 2;
pub const MSG_UNIMPLEMENTED: u8 = 3;
pub const MSG_DEBUG: u8 = 4;
pub const MSG_SERVICE_REQUEST: u8 = 5;
pub const MSG_SERVICE_ACCEPT: u8 = 6;
pub const MSG_EXT_INFO: u8 = 7;
pub const MSG_KEXINIT: u8 = 20;
pub const MSG_NEWKEYS: u8 = 21;
pub const MSG_KEX_ECDH_INIT: u8 = 30;
pub const MSG_KEX_ECDH_REPLY: u8 = 31;
pub const MSG_USERAUTH_REQUEST: u8 = 50;
pub const MSG_USERAUTH_FAILURE: u8 = 51;
pub const MSG_USERAUTH_SUCCESS: u8 = 52;
pub const MSG_USERAUTH_BANNER: u8 = 53;
pub const MSG_USERAUTH_PK_OK: u8 = 60;
pub const MSG_GLOBAL_REQUEST: u8 = 80;
pub const MSG_REQUEST_SUCCESS: u8 = 81;
pub const MSG_REQUEST_FAILURE: u8 = 82;
pub const MSG_CHANNEL_OPEN: u8 = 90;
pub const MSG_CHANNEL_OPEN_CONFIRMATION: u8 = 91;
pub const MSG_CHANNEL_OPEN_FAILURE: u8 = 92;
pub const MSG_CHANNEL_WINDOW_ADJUST: u8 = 93;
pub const MSG_CHANNEL_DATA: u8 = 94;
pub const MSG_CHANNEL_EXTENDED_DATA: u8 = 95;
pub const MSG_CHANNEL_EOF: u8 = 96;
pub const MSG_CHANNEL_CLOSE: u8 = 97;
pub const MSG_CHANNEL_REQUEST: u8 = 98;
pub const MSG_CHANNEL_SUCCESS: u8 = 99;
pub const MSG_CHANNEL_FAILURE: u8 = 100;

/// the name of a message number (RFC 4250 4.1)
pub fn msg_name(code: u8) -> &'static str {
    match code {
        MSG_DISCONNECT => "SSH_MSG_DISCONNECT",
        MSG_IGNORE => "SSH_MSG_IGNORE",
        MSG_UNIMPLEMENTED => "SSH_MSG_UNIMPLEMENTED",
        MSG_DEBUG => "SSH_MSG_DEBUG",
        MSG_SERVICE_REQUEST => "SSH_MSG_SERVICE_REQUEST",
        MSG_SERVICE_ACCEPT => "SSH_MSG_SERVICE_ACCEPT",
        MSG_EXT_INFO => "SSH_MSG_EXT_INFO",
        MSG_KEXINIT => "SSH_MSG_KEXINIT",
        MSG_NEWKEYS => "SSH_MSG_NEWKEYS",
        MSG_KEX_ECDH_INIT => "SSH_MSG_KEX_ECDH_INIT",
        MSG_KEX_ECDH_REPLY => "SSH_MSG_KEX_ECDH_REPLY",
        MSG_USERAUTH_REQUEST => "SSH_MSG_USERAUTH_REQUEST",
        MSG_USERAUTH_FAILURE => "SSH_MSG_USERAUTH_FAILURE",
        MSG_USERAUTH_SUCCESS => "SSH_MSG_USERAUTH_SUCCESS",
        MSG_USERAUTH_BANNER => "SSH_MSG_USERAUTH_BANNER",
        MSG_USERAUTH_PK_OK => "SSH_MSG_USERAUTH_PK_OK",
        MSG_GLOBAL_REQUEST => "SSH_MSG_GLOBAL_REQUEST",
        MSG_REQUEST_SUCCESS => "SSH_MSG_REQUEST_SUCCESS",
        MSG_REQUEST_FAILURE => "SSH_MSG_REQUEST_FAILURE",
        MSG_CHANNEL_OPEN => "SSH_MSG_CHANNEL_OPEN",
        MSG_CHANNEL_OPEN_CONFIRMATION => "SSH_MSG_CHANNEL_OPEN_CONFIRMATION",
        MSG_CHANNEL_OPEN_FAILURE => "SSH_MSG_CHANNEL_OPEN_FAILURE",
        MSG_CHANNEL_WINDOW_ADJUST => "SSH_MSG_CHANNEL_WINDOW_ADJUST",
        MSG_CHANNEL_DATA => "SSH_MSG_CHANNEL_DATA",
        MSG_CHANNEL_EXTENDED_DATA => "SSH_MSG_CHANNEL_EXTENDED_DATA",
        MSG_CHANNEL_EOF => "SSH_MSG_CHANNEL_EOF",
        MSG_CHANNEL_CLOSE => "SSH_MSG_CHANNEL_CLOSE",
        MSG_CHANNEL_REQUEST => "SSH_MSG_CHANNEL_REQUEST",
        MSG_CHANNEL_SUCCESS => "SSH_MSG_CHANNEL_SUCCESS",
        MSG_CHANNEL_FAILURE => "SSH_MSG_CHANNEL_FAILURE",
        _ => "unknown message",
    }
}

pub const DISC_HOST_NOT_ALLOWED: u32 = 1;
pub const DISC_PROTOCOL_ERROR: u32 = 2;
pub const DISC_KEY_EXCHANGE_FAILED: u32 = 3;
pub const DISC_MAC_ERROR: u32 = 5;
pub const DISC_SERVICE_NOT_AVAILABLE: u32 = 7;
pub const DISC_VERSION_NOT_SUPPORTED: u32 = 8;
pub const DISC_HOST_KEY_NOT_VERIFIABLE: u32 = 9;
pub const DISC_CONNECTION_LOST: u32 = 10;
pub const DISC_BY_APPLICATION: u32 = 11;
pub const DISC_TOO_MANY_CONNECTIONS: u32 = 12;
pub const DISC_AUTH_CANCELLED: u32 = 13;
pub const DISC_NO_MORE_AUTH_METHODS: u32 = 14;

/// the name of a disconnect reason (RFC 4250 4.2.2)
pub fn reason_name(c: u32) -> &'static str {
    match c {
        DISC_HOST_NOT_ALLOWED => "host not allowed to connect",
        DISC_PROTOCOL_ERROR => "protocol error",
        DISC_KEY_EXCHANGE_FAILED => "key exchange failed",
        4 => "reserved",
        DISC_MAC_ERROR => "MAC error",
        6 => "compression error",
        DISC_SERVICE_NOT_AVAILABLE => "service not available",
        DISC_VERSION_NOT_SUPPORTED => "protocol version not supported",
        DISC_HOST_KEY_NOT_VERIFIABLE => "host key not verifiable",
        DISC_CONNECTION_LOST => "connection lost",
        DISC_BY_APPLICATION => "by application",
        DISC_TOO_MANY_CONNECTIONS => "too many connections",
        DISC_AUTH_CANCELLED => "authentication cancelled by user",
        DISC_NO_MORE_AUTH_METHODS => "no more authentication methods available",
        15 => "illegal user name",
        _ => "unknown reason",
    }
}

const MAX_PACKET: usize = 256 * 1024;
/// our receive window and the largest channel data packet we send or take
const WINDOW: u32 = 2 << 20;
const CHUNK: u32 = 32 * 1024;

const CHACHA: &str = "chacha20-poly1305@openssh.com";
const GCM128: &str = "aes128-gcm@openssh.com";
const GCM256: &str = "aes256-gcm@openssh.com";
const AES128: &str = "aes128-ctr";
const AES256: &str = "aes256-ctr";
const HMAC256: &str = "hmac-sha2-256";
/// encrypt-then-MAC (OpenSSH's PROTOCOL 1.7): the length in the clear, the MAC over the
/// ciphertext, checked before anything is decrypted
const HMAC256_ETM: &str = "hmac-sha2-256-etm@openssh.com";
const HMAC512_ETM: &str = "hmac-sha2-512-etm@openssh.com";
const HMAC512: &str = "hmac-sha2-512";

/// the length of a MAC's key and tag (32 for SHA-256, 64 for SHA-512)
pub fn mac_len(mac: &str) -> usize {
    if mac == HMAC512 || mac == HMAC512_ETM { 64 } else { 32 }
}
const KEX: &str = "curve25519-sha256";
const KEX_OLD: &str = "curve25519-sha256@libssh.org";
/// ML-KEM-768 with X25519, SHA-256 (draft-ietf-sshm-mlkem-hybrid-kex; OpenSSH 10's default)
const KEX_MLKEM: &str = "mlkem768x25519-sha256";
/// RFC 8308's markers: the client takes SSH_MSG_EXT_INFO (server-sig-algs)
const EXT_INFO_C: &str = "ext-info-c";
/// how many channels a peer may have open at once
const MAX_CHANNELS: usize = 64;
/// the bytes either way after which a new key exchange starts (RFC 4344 3; OpenSSH's 1 GiB
/// for ChaCha20, AES's limit is far higher), and the packets (the 32-bit sequence numbers)
const REKEY_BYTES: u64 = 1 << 30;
const REKEY_PACKETS: u64 = 1 << 31;
/// the most bcrypt rounds a key file may ask for (ssh-keygen writes 16; private_file_encrypted
/// writes no more, parse_private_with reads no more)
pub const MAX_BCRYPT_ROUNDS: u32 = 10_000;
/// the strict key exchange's markers in the kex lists (OpenSSH's PROTOCOL 1.10)
const KEX_STRICT_C: &str = "kex-strict-c-v00@openssh.com";
const KEX_STRICT_S: &str = "kex-strict-s-v00@openssh.com";
const ED25519: &str = "ssh-ed25519";
const RSA_SHA2: &str = "rsa-sha2-256";
const RSA_SHA512: &str = "rsa-sha2-512";
const RSA_TYPE: &str = "ssh-rsa";
const ECDSA256: &str = "ecdsa-sha2-nistp256";
const ECDSA384: &str = "ecdsa-sha2-nistp384";
/// the signature algorithms a login or a host key may use, in order of preference
const SIG_ALGS: [&str; 5] = [ED25519, ECDSA256, ECDSA384, RSA_SHA512, RSA_SHA2];

// ---------------------------------------------------------------- the wire types

/// a message under construction
#[derive(Clone, Debug, Default)]
pub struct W(pub Vec<u8>);

impl W {
    pub fn msg(t: u8) -> W {
        W(alloc::vec![t])
    }
    pub fn u8(mut self, v: u8) -> W {
        self.0.push(v);
        self
    }
    pub fn u32(mut self, v: u32) -> W {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }
    pub fn bool(self, v: bool) -> W {
        self.u8(v as u8)
    }
    pub fn bytes(mut self, v: &[u8]) -> W {
        self.0.extend_from_slice(&(v.len() as u32).to_be_bytes());
        self.0.extend_from_slice(v);
        self
    }
    pub fn str(self, v: &str) -> W {
        self.bytes(v.as_bytes())
    }
    /// an unsigned big-endian number as mpint (no leading zeros but the one a set top bit asks for)
    pub fn mpint(self, v: &[u8]) -> W {
        let at = v.iter().position(|&b| b != 0).unwrap_or(v.len());
        let v = &v[at..];
        if v.first().is_some_and(|b| b & 0x80 != 0) {
            let mut t = alloc::vec![0u8];
            t.extend_from_slice(v);
            self.bytes(&t)
        } else {
            self.bytes(v)
        }
    }
    pub fn raw(mut self, v: &[u8]) -> W {
        self.0.extend_from_slice(v);
        self
    }
}

/// reading a message
#[derive(Clone, Debug)]
pub struct R<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> R<'a> {
    pub fn new(b: &'a [u8]) -> R<'a> {
        R { b, p: 0 }
    }
    pub fn u8(&mut self) -> Option<u8> {
        let v = *self.b.get(self.p)?;
        self.p += 1;
        Some(v)
    }
    pub fn u32(&mut self) -> Option<u32> {
        let s = self.b.get(self.p..self.p.checked_add(4)?)?;
        self.p += 4;
        Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    pub fn bool(&mut self) -> Option<bool> {
        self.u8().map(|v| v != 0)
    }
    pub fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        let s = self.b.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }
    pub fn str(&mut self) -> Option<&'a str> {
        core::str::from_utf8(self.bytes()?).ok()
    }
    /// a name-list
    pub fn names(&mut self) -> Option<Vec<String>> {
        Some(self.str()?.split(',').filter(|x| !x.is_empty()).map(String::from).collect())
    }
    pub fn skip(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }
    pub fn rest(&self) -> &'a [u8] {
        &self.b[self.p.min(self.b.len())..]
    }
    /// how many bytes were read
    pub fn pos(&self) -> usize {
        self.p
    }
}

// ---------------------------------------------------------------- keys

/// a key pair of a host or a user
#[derive(Clone)]
#[non_exhaustive]
pub enum KeyPair {
    Ed25519(ed25519::Keypair),
    Rsa(Box<rsa::PrivateKey>),
    /// ecdsa-sha2-nistp256 / -nistp384: the curve, the secret scalar, the public point 04 || x || y
    Ecdsa { curve: Curve, secret: EcSecret, public: Vec<u8> },
}

/// an ECDSA key's secret scalar (big-endian, the curve's size), wiped when dropped (KeyPair has no
/// Drop of its own, so its variants can still be taken apart)
#[derive(Clone, PartialEq, Eq)]
pub struct EcSecret(Vec<u8>);

impl EcSecret {
    pub fn new(scalar: Vec<u8>) -> EcSecret {
        EcSecret(scalar)
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for EcSecret {
    fn drop(&mut self) {
        crypto::zeroize(&mut self.0);
    }
}

impl core::fmt::Debug for EcSecret {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("EcSecret(..)")
    }
}

/// the curve's name in blobs ("nistp256") and the key type of a curve
fn curve_names(c: Curve) -> (&'static str, &'static str) {
    if c == Curve::P256 { ("nistp256", ECDSA256) } else { ("nistp384", ECDSA384) }
}

/// the curve of an ECDSA key type
fn curve_of(key_type: &str) -> Option<Curve> {
    match key_type {
        ECDSA256 => Some(Curve::P256),
        ECDSA384 => Some(Curve::P384),
        _ => None,
    }
}

/// the hash an ECDSA curve signs with (RFC 5656 6.2.1)
fn curve_hash(c: Curve) -> HashAlg {
    if c == Curve::P256 { HashAlg::Sha256 } else { HashAlg::Sha384 }
}

/// a number of a key file or a signature as `n` bytes, big-endian (an mpint's leading zero
/// gone, short ones padded) -> None when it does not fit
fn fixed(x: &[u8], n: usize) -> Option<Vec<u8>> {
    let x = &x[x.iter().position(|&b| b != 0).unwrap_or(x.len())..];
    if x.len() > n {
        return None;
    }
    let mut v = alloc::vec![0u8; n - x.len()];
    v.extend_from_slice(x);
    Some(v)
}

impl fmt::Debug for KeyPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "KeyPair({})", fingerprint(&self.blob()))
    }
}

impl KeyPair {
    /// a new Ed25519 key from 32 random bytes
    pub fn ed25519(seed: &[u8; 32]) -> KeyPair {
        KeyPair::Ed25519(ed25519::Keypair::from_seed(seed))
    }
    /// a new RSA key of `bits` bits (see rsa::PrivateKey::generate)
    pub fn rsa(bits: usize, rand: &mut dyn FnMut(&mut [u8])) -> Option<KeyPair> {
        rsa::PrivateKey::generate(bits, rand).map(|k| KeyPair::Rsa(Box::new(k)))
    }
    /// a new ECDSA key from curve.bytes() random bytes (None: they are no scalar, draw again)
    pub fn ecdsa(curve: Curve, random: &[u8]) -> Option<KeyPair> {
        if curve != Curve::P256 && curve != Curve::P384 {
            return None;
        }
        let secret = EcSecret(ecdsa::secret_from(curve, random)?);
        let public = ecdsa::public_key(curve, secret.as_bytes())?;
        Some(KeyPair::Ecdsa { curve, secret, public })
    }
    /// the type of the key in blobs and files
    pub fn key_type(&self) -> &'static str {
        match self {
            KeyPair::Ed25519(_) => ED25519,
            KeyPair::Rsa(_) => RSA_TYPE,
            KeyPair::Ecdsa { curve, .. } => curve_names(*curve).1,
        }
    }
    /// the algorithm it signs with by default (RSA: rsa-sha2-256)
    pub fn alg(&self) -> &'static str {
        match self {
            KeyPair::Ed25519(_) => ED25519,
            KeyPair::Rsa(_) => RSA_SHA2,
            KeyPair::Ecdsa { curve, .. } => curve_names(*curve).1,
        }
    }
    /// every algorithm it can sign with, preferred first (RSA: rsa-sha2-512, rsa-sha2-256)
    pub fn algs(&self) -> &'static [&'static str] {
        match self {
            KeyPair::Ed25519(_) => &[ED25519],
            KeyPair::Rsa(_) => &[RSA_SHA512, RSA_SHA2],
            KeyPair::Ecdsa { curve, .. } if *curve == Curve::P256 => &[ECDSA256],
            KeyPair::Ecdsa { .. } => &[ECDSA384],
        }
    }
    /// the public key as the protocol carries it
    pub fn blob(&self) -> Vec<u8> {
        match self {
            KeyPair::Ed25519(k) => W::default().str(ED25519).bytes(&k.public).0,
            KeyPair::Rsa(k) => W::default().str(RSA_TYPE).mpint(k.e()).mpint(&k.n()).0,
            KeyPair::Ecdsa { curve, public, .. } => {
                let (name, ty) = curve_names(*curve);
                W::default().str(ty).str(name).bytes(public).0
            }
        }
    }
    pub fn bits(&self) -> u32 {
        match self {
            KeyPair::Ed25519(_) => 256,
            KeyPair::Rsa(k) => k.bits() as u32,
            KeyPair::Ecdsa { curve, .. } => curve.bytes() as u32 * 8,
        }
    }
    /// a signature as the protocol carries it, by the default algorithm
    pub fn sign(&self, data: &[u8]) -> Vec<u8> {
        self.sign_with(self.alg(), data)
    }
    /// a signature by one of algs() (another: the default algorithm's)
    pub fn sign_with(&self, alg: &str, data: &[u8]) -> Vec<u8> {
        match self {
            KeyPair::Ed25519(k) => W::default().str(ED25519).bytes(&k.sign(data)).0,
            KeyPair::Rsa(k) => {
                let (hash, name, digest) = if alg == RSA_SHA512 { (HashAlg::Sha512, RSA_SHA512, Vec::from(&crypto::sha512(data)[..])) } else { (HashAlg::Sha256, RSA_SHA2, Vec::from(&crypto::sha256(data)[..])) };
                let sig = k.sign_pkcs1(hash, &digest).unwrap_or_default();
                W::default().str(name).bytes(&sig).0
            }
            KeyPair::Ecdsa { curve, secret, .. } => {
                let hash = curve_hash(*curve);
                let digest = hash.digest(data);
                let rs = ecdsa::sign(*curve, secret.as_bytes(), hash, &digest, &[]).unwrap_or_default();
                let n = curve.bytes();
                let inner = W::default().mpint(rs.get(..n).unwrap_or(&[])).mpint(rs.get(n..).unwrap_or(&[])).0;
                W::default().str(curve_names(*curve).1).bytes(&inner).0
            }
        }
    }
    /// "ssh-ed25519 AAAA... comment"
    pub fn public_line(&self, comment: &str) -> String {
        public_line(self.key_type(), &self.blob(), comment)
    }
    /// the private part of a key file: its type and numbers (OpenSSH's PROTOCOL.key)
    fn private_fields(&self, mut p: W) -> W {
        p = p.str(self.key_type());
        match self {
            KeyPair::Ed25519(k) => {
                let mut sk = Vec::from(&k.seed()[..]);
                sk.extend_from_slice(&k.public);
                p = p.bytes(&k.public).bytes(&sk);
                crypto::zeroize(&mut sk);
            }
            KeyPair::Rsa(k) => {
                p = p.mpint(&k.n()).mpint(k.e()).mpint(k.d()).mpint(&k.iqmp()).mpint(k.p()).mpint(k.q());
            }
            KeyPair::Ecdsa { curve, secret, public } => {
                p = p.str(curve_names(*curve).0).bytes(public).mpint(secret.as_bytes());
            }
        }
        p
    }

    /// the private section of a key file: the check numbers, the key, its comment, padded to
    /// whole blocks of `block` bytes
    fn private_section(&self, comment: &str, check: u32, block: usize) -> Vec<u8> {
        let mut p = self.private_fields(W::default().u32(check).u32(check)).str(comment);
        let mut i = 1u8;
        while p.0.len() % block != 0 {
            p = p.u8(i);
            i += 1;
        }
        p.0
    }

    /// the key file in OpenSSH's format, unencrypted
    pub fn private_file(&self, comment: &str) -> String {
        let blob = self.blob();
        let seed = crypto::sha256(&blob);
        let check = u32::from_be_bytes([seed[0], seed[1], seed[2], seed[3]]);
        let mut sec = self.private_section(comment, check, 8);
        let file = W(Vec::from(&b"openssh-key-v1\0"[..])).str("none").str("none").str("").u32(1).bytes(&blob).bytes(&sec).0;
        crypto::zeroize(&mut sec);
        armor(&file)
    }

    /// the key file in OpenSSH's format, encrypted as ssh-keygen does it: aes256-ctr with key
    /// and IV from bcrypt_pbkdf(passphrase, salt, rounds) (ssh-keygen: 16 rounds, 16 random
    /// bytes of salt; `check` random too) -> None for an empty passphrase, no rounds or more than
    /// MAX_BCRYPT_ROUNDS (a file parse_private_with would refuse)
    pub fn private_file_encrypted(&self, comment: &str, passphrase: &[u8], salt: &[u8; 16], rounds: u32, check: u32) -> Option<String> {
        let mut kiv = [0u8; 48];
        if rounds > MAX_BCRYPT_ROUNDS || !crypto::blowfish::bcrypt_pbkdf(passphrase, salt, rounds, &mut kiv) {
            return None;
        }
        let blob = self.blob();
        let mut sec = self.private_section(comment, check, 16);
        let aes = Aes::new(&kiv[..32])?;
        let mut ctr = [0u8; 16];
        ctr.copy_from_slice(&kiv[32..]);
        crypto::zeroize(&mut kiv);
        ctr_xor(&aes, &mut ctr, &mut sec);
        let opts = W::default().bytes(salt).u32(rounds).0;
        let file = W(Vec::from(&b"openssh-key-v1\0"[..])).str("aes256-ctr").str("bcrypt").bytes(&opts).u32(1).bytes(&blob).bytes(&sec).0;
        Some(armor(&file))
    }

    /// a key from a file in OpenSSH's format, unencrypted -> the key and its comment
    pub fn parse_private(text: &str) -> Option<(KeyPair, String)> {
        KeyPair::parse_private_with(text, None).ok()
    }

    /// a key from a file in OpenSSH's format, encrypted (bcrypt with aes128/192/256-ctr or -cbc,
    /// as ssh-keygen writes them) or not -> the key and its comment
    pub fn parse_private_with(text: &str, passphrase: Option<&[u8]>) -> Result<(KeyPair, String), KeyFileError> {
        let body: String = text.lines().filter(|l| !l.starts_with("-----")).map(|l| l.trim()).collect();
        let b = crypto::b64::decode(&body).ok_or(KeyFileError::Malformed)?;
        let mut r = R::new(b.strip_prefix(b"openssh-key-v1\0").ok_or(KeyFileError::Malformed)?);
        let (cipher, kdf, opts) = (r.str().ok_or(KeyFileError::Malformed)?, r.str().ok_or(KeyFileError::Malformed)?, r.bytes().ok_or(KeyFileError::Malformed)?);
        match r.u32().ok_or(KeyFileError::Malformed)? {
            1 => {}
            0 => return Err(KeyFileError::Malformed),
            _ => return Err(KeyFileError::Unsupported(String::from("more than one key"))),
        }
        let blob = r.bytes().ok_or(KeyFileError::Malformed)?;
        let enc = r.bytes().ok_or(KeyFileError::Malformed)?;
        let mut sec = Vec::from(enc);
        match (cipher, kdf) {
            ("none", "none") => {}
            (_, "bcrypt") => {
                let pass = passphrase.filter(|p| !p.is_empty()).ok_or(KeyFileError::Passphrase)?;
                let mut o = R::new(opts);
                let (salt, rounds) = (o.bytes().ok_or(KeyFileError::Malformed)?, o.u32().ok_or(KeyFileError::Malformed)?);
                // ssh-keygen's rounds are 16 by default; more is a file that asks too much
                if rounds == 0 || rounds > MAX_BCRYPT_ROUNDS {
                    return Err(KeyFileError::Unsupported(format!("bcrypt with {} rounds", rounds)));
                }
                let (klen, cbc) = match cipher {
                    "aes128-ctr" => (16, false),
                    "aes192-ctr" => (24, false),
                    "aes256-ctr" => (32, false),
                    "aes128-cbc" => (16, true),
                    "aes192-cbc" => (24, true),
                    "aes256-cbc" => (32, true),
                    c => return Err(KeyFileError::Unsupported(String::from(c))),
                };
                if sec.is_empty() || sec.len() % 16 != 0 {
                    return Err(KeyFileError::Malformed);
                }
                let mut kiv = alloc::vec![0u8; klen + 16];
                if !crypto::blowfish::bcrypt_pbkdf(pass, salt, rounds, &mut kiv) {
                    return Err(KeyFileError::Malformed);
                }
                let aes = Aes::new(&kiv[..klen]).ok_or(KeyFileError::Malformed)?;
                let mut iv = [0u8; 16];
                iv.copy_from_slice(&kiv[klen..]);
                crypto::zeroize(&mut kiv);
                if cbc {
                    for chunk in sec.chunks_mut(16) {
                        let mut blk = [0u8; 16];
                        blk.copy_from_slice(chunk);
                        let next = blk;
                        aes.decrypt(&mut blk);
                        for (b, v) in blk.iter_mut().zip(iv) {
                            *b ^= v;
                        }
                        chunk.copy_from_slice(&blk);
                        iv = next;
                    }
                } else {
                    ctr_xor(&aes, &mut iv, &mut sec);
                }
            }
            (c, k) => return Err(KeyFileError::Unsupported(format!("{} / {}", c, k))),
        }
        let out = KeyPair::read_private(&sec, blob, cipher != "none");
        crypto::zeroize(&mut sec);
        out
    }

    /// the private section (decrypted) -> the key, which must be the file's public one
    fn read_private(sec: &[u8], blob: &[u8], encrypted: bool) -> Result<(KeyPair, String), KeyFileError> {
        let mut p = R::new(sec);
        // the two check numbers differ: the passphrase was wrong (or the file damaged)
        if p.u32().ok_or(KeyFileError::Malformed)? != p.u32().ok_or(KeyFileError::Malformed)? {
            return Err(if encrypted { KeyFileError::Passphrase } else { KeyFileError::Malformed });
        }
        let key = match p.str().ok_or(KeyFileError::Malformed)? {
            ED25519 => {
                let public = p.bytes().ok_or(KeyFileError::Malformed)?;
                let secret = p.bytes().ok_or(KeyFileError::Malformed)?;
                if public.len() != 32 || secret.len() != 64 || &secret[32..] != public {
                    return Err(KeyFileError::Malformed);
                }
                let mut seed = [0u8; 32];
                seed.copy_from_slice(&secret[..32]);
                // a value of its own: the compiler may not read the seed through the file's buffer,
                // whose place follows from the file's length fields (ct_check, memcheck)
                let mut seed = core::hint::black_box(seed);
                let k = ed25519::Keypair::from_seed(&seed);
                crypto::zeroize(&mut seed);
                if k.public[..] != *public {
                    return Err(KeyFileError::Malformed);
                }
                KeyPair::Ed25519(k)
            }
            RSA_TYPE => {
                let n = p.bytes().ok_or(KeyFileError::Malformed)?;
                let e = p.bytes().ok_or(KeyFileError::Malformed)?;
                let d = p.bytes().ok_or(KeyFileError::Malformed)?;
                p.bytes().ok_or(KeyFileError::Malformed)?;
                let pp = p.bytes().ok_or(KeyFileError::Malformed)?;
                let q = p.bytes().ok_or(KeyFileError::Malformed)?;
                KeyPair::Rsa(Box::new(rsa::PrivateKey::from_parts(n, e, d, pp, q).ok_or(KeyFileError::Malformed)?))
            }
            ty @ (ECDSA256 | ECDSA384) => {
                let curve = curve_of(ty).ok_or(KeyFileError::Malformed)?;
                if p.str() != Some(curve_names(curve).0) {
                    return Err(KeyFileError::Malformed);
                }
                let public = Vec::from(p.bytes().ok_or(KeyFileError::Malformed)?);
                let secret = EcSecret(fixed(p.bytes().ok_or(KeyFileError::Malformed)?, curve.bytes()).ok_or(KeyFileError::Malformed)?);
                if ecdsa::public_key(curve, secret.as_bytes()).as_deref() != Some(&public[..]) {
                    return Err(KeyFileError::Malformed);
                }
                KeyPair::Ecdsa { curve, secret, public }
            }
            t => return Err(KeyFileError::Unsupported(String::from(t))),
        };
        let comment = String::from(p.str().ok_or(KeyFileError::Malformed)?);
        if key.blob() != blob {
            return Err(KeyFileError::Malformed);
        }
        // whole blocks (the cipher's, 8 bytes unencrypted), padded with 1, 2, 3 ... as OpenSSH
        // checks it too
        let block = if encrypted { 16 } else { 8 };
        let pad = p.rest();
        if sec.len() % block != 0 || pad.len() >= block || pad.iter().enumerate().any(|(i, &b)| b as usize != i + 1) {
            return Err(KeyFileError::Malformed);
        }
        Ok((key, comment))
    }
}

/// why a key file could not be read
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyFileError {
    /// not a key file of OpenSSH's format, or damaged
    Malformed,
    /// encrypted: no passphrase was given, or it is not the right one
    Passphrase,
    /// a cipher, KDF or key type not read here (its name)
    Unsupported(String),
}

impl fmt::Display for KeyFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeyFileError::Malformed => f.write_str("not an OpenSSH key file"),
            KeyFileError::Passphrase => f.write_str("wrong or missing passphrase"),
            KeyFileError::Unsupported(w) => write!(f, "unsupported key file: {}", w),
        }
    }
}

/// a key file's bytes in its armor, 70 Base64 characters a line
fn armor(file: &[u8]) -> String {
    let b64 = crypto::b64::encode(file);
    let mut s = String::from("-----BEGIN OPENSSH PRIVATE KEY-----\n");
    for line in b64.as_bytes().chunks(70) {
        s.push_str(core::str::from_utf8(line).unwrap_or(""));
        s.push('\n');
    }
    s.push_str("-----END OPENSSH PRIVATE KEY-----\n");
    s
}

/// "SHA256:<base64 without padding>" of a public key blob
pub fn fingerprint(blob: &[u8]) -> String {
    format!("SHA256:{}", crypto::b64::encode_nopad(&crypto::sha256(blob)))
}

/// the first string of a public key blob ("ssh-ed25519", "ssh-rsa")
pub fn blob_type(blob: &[u8]) -> &str {
    R::new(blob).str().unwrap_or("")
}

/// the bits of a public key blob
pub fn blob_bits(blob: &[u8]) -> u32 {
    let mut r = R::new(blob);
    match r.str() {
        Some(ED25519) => 256,
        Some(ECDSA256) => 256,
        Some(ECDSA384) => 384,
        Some(RSA_TYPE) => {
            r.bytes();
            match r.bytes() {
                Some(n) => {
                    let at = n.iter().position(|&b| b != 0).unwrap_or(n.len());
                    let n = &n[at..];
                    n.first().map_or(0, |t| (n.len() as u32 - 1) * 8 + (8 - t.leading_zeros()))
                }
                None => 0,
            }
        }
        _ => 0,
    }
}

/// a public key line: "TYPE BASE64 [COMMENT]"
pub fn public_line(key_type: &str, blob: &[u8], comment: &str) -> String {
    let mut s = format!("{} {}", key_type, crypto::b64::encode(blob));
    if !comment.is_empty() {
        s.push(' ');
        s.push_str(comment);
    }
    s
}

/// a line of a public key file, authorized_keys or (after the host names) known_hosts
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicLine {
    pub key_type: String,
    pub blob: Vec<u8>,
    pub comment: String,
}

/// reads "TYPE BASE64 [COMMENT]"
pub fn parse_public(line: &str) -> Option<PublicLine> {
    let mut w = line.trim().splitn(3, char::is_whitespace);
    let key_type = String::from(w.next()?);
    let blob = crypto::b64::decode(w.next()?)?;
    if blob_type(&blob) != key_type {
        return None;
    }
    Some(PublicLine { key_type, blob, comment: String::from(w.next().unwrap_or("").trim()) })
}

/// whether a signature algorithm is one for keys of this type
fn alg_fits(alg: &str, key_type: &str) -> bool {
    match alg {
        RSA_SHA2 | RSA_SHA512 => key_type == RSA_TYPE,
        a => a == key_type,
    }
}

/// a signature blob over `data` is good for the public key blob, by the algorithm `alg`
pub fn verify(alg: &str, blob: &[u8], data: &[u8], sig: &[u8]) -> bool {
    let mut s = R::new(sig);
    if s.str() != Some(alg) {
        return false;
    }
    let Some(sig) = s.bytes() else {
        return false;
    };
    let mut r = R::new(blob);
    match (alg, r.str()) {
        (ED25519, Some(ED25519)) => {
            let (Some(p), true) = (r.bytes(), sig.len() == 64) else {
                return false;
            };
            if p.len() != 32 {
                return false;
            }
            let mut pk = [0u8; 32];
            pk.copy_from_slice(p);
            let mut sg = [0u8; 64];
            sg.copy_from_slice(sig);
            ed25519::verify(&pk, data, &sg)
        }
        (RSA_SHA2 | RSA_SHA512, Some(RSA_TYPE)) => {
            let (Some(e), Some(n)) = (r.bytes(), r.bytes()) else {
                return false;
            };
            // RSA keys below 2048 bits are refused (OpenSSH's RequiredRSASize; keys of 1024 bits
            // can be factored by those with the means)
            if blob_bits(blob) < 2048 {
                return false;
            }
            let ok = |k: rsa::PublicKey| if alg == RSA_SHA512 { k.verify_pkcs1(HashAlg::Sha512, &crypto::sha512(data), sig) } else { k.verify_pkcs1(HashAlg::Sha256, &crypto::sha256(data), sig) };
            rsa::PublicKey::new(n, e).is_some_and(ok)
        }
        (ECDSA256 | ECDSA384, Some(t)) if t == alg => {
            let Some(curve) = curve_of(alg) else { return false };
            let (Some(name), Some(q)) = (r.str(), r.bytes()) else {
                return false;
            };
            if name != curve_names(curve).0 {
                return false;
            }
            // the signature: mpint r, mpint s
            let mut rs = R::new(sig);
            let (Some(rr), Some(ss)) = (rs.bytes(), rs.bytes()) else {
                return false;
            };
            if !rs.rest().is_empty() {
                return false;
            }
            let hash = curve_hash(curve);
            ecdsa::verify(curve, q, &hash.digest(data), rr, ss)
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- known_hosts

/// what a known_hosts file says about a host's key
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HostStatus {
    /// a line for this host has this key
    Known,
    /// lines for this host have keys of this type but not this one: the key changed, or someone
    /// sits in between (OpenSSH: "REMOTE HOST IDENTIFICATION HAS CHANGED")
    Changed,
    /// the key is marked @revoked
    Revoked,
    /// no line for this host has a key of this type
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum KnownMarker {
    None,
    Revoked,
    /// a CA for certificates (not used here: certificates are not taken)
    CertAuthority,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum KnownNames {
    /// "|1|salt|HMAC-SHA1(salt, name)" (ssh-keygen -H, HashKnownHosts)
    Hashed { salt: Vec<u8>, hash: Vec<u8> },
    /// patterns separated by commas: * and ?, ! before one excludes, "[host]:port" for another
    /// port than 22
    Patterns(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct KnownLine {
    marker: KnownMarker,
    names: KnownNames,
    key_type: String,
    blob: Vec<u8>,
}

/// the lines of a known_hosts file (the format of sshd(8), "SSH_KNOWN_HOSTS FILE FORMAT");
/// lines that cannot be read are skipped, as OpenSSH skips them
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KnownHosts {
    lines: Vec<KnownLine>,
}

/// the name a host has in known_hosts: lower case, "[host]:port" for a port other than 22
pub fn known_host_name(host: &str, port: u16) -> String {
    let h = host.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    if port == PORT { h } else { format!("[{}]:{}", h, port) }
}

/// a glob with * and ? against a name (both lower case already)
fn wildmatch(pat: &[u8], name: &[u8]) -> bool {
    // the last * and where the name was when it was met (backtracking without recursion)
    let (mut p, mut n) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        if p < pat.len() && (pat[p] == b'?' || pat[p] == name[n]) {
            p += 1;
            n += 1;
        } else if p < pat.len() && pat[p] == b'*' {
            star = Some((p, n));
            p += 1;
        } else if let Some((sp, sn)) = star {
            p = sp + 1;
            n = sn + 1;
            star = Some((sp, sn + 1));
        } else {
            return false;
        }
    }
    while p < pat.len() && pat[p] == b'*' {
        p += 1;
    }
    p == pat.len()
}

impl KnownNames {
    fn matches(&self, name: &str) -> bool {
        match self {
            KnownNames::Hashed { salt, hash } => crypto::ct_eq(&crypto::hmac_sha1(salt, name.as_bytes()), hash),
            KnownNames::Patterns(pats) => {
                let mut hit = false;
                for p in pats {
                    match p.strip_prefix('!') {
                        Some(neg) => {
                            if wildmatch(neg.as_bytes(), name.as_bytes()) {
                                return false;
                            }
                        }
                        None => hit |= wildmatch(p.as_bytes(), name.as_bytes()),
                    }
                }
                hit
            }
        }
    }
}

impl KnownHosts {
    /// reads the text of a known_hosts file
    pub fn parse(text: &str) -> KnownHosts {
        let mut lines = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut w = line.split_whitespace();
            let Some(mut first) = w.next() else { continue };
            let marker = match first {
                "@revoked" => KnownMarker::Revoked,
                "@cert-authority" => KnownMarker::CertAuthority,
                _ => KnownMarker::None,
            };
            if marker != KnownMarker::None {
                let Some(n) = w.next() else { continue };
                first = n;
            }
            let (Some(key_type), Some(b64)) = (w.next(), w.next()) else { continue };
            let Some(blob) = crypto::b64::decode(b64) else { continue };
            if blob_type(&blob) != key_type {
                continue;
            }
            let names = if let Some(rest) = first.strip_prefix("|1|") {
                let mut parts = rest.splitn(2, '|');
                let (Some(salt), Some(hash)) = (parts.next().and_then(crypto::b64::decode), parts.next().and_then(crypto::b64::decode)) else { continue };
                if hash.len() != 20 {
                    continue;
                }
                KnownNames::Hashed { salt, hash }
            } else {
                KnownNames::Patterns(first.split(',').filter(|p| !p.is_empty()).map(|p| p.to_ascii_lowercase()).collect())
            };
            lines.push(KnownLine { marker, names, key_type: String::from(key_type), blob });
        }
        KnownHosts { lines }
    }

    /// how many lines it read
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// no lines
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// what the file says about this key of host:port
    pub fn check(&self, host: &str, port: u16, blob: &[u8]) -> HostStatus {
        if self.lines.iter().any(|l| l.marker == KnownMarker::Revoked && l.blob == blob) {
            return HostStatus::Revoked;
        }
        let name = known_host_name(host, port);
        let ty = blob_type(blob);
        let mut same_type = false;
        for l in self.lines.iter().filter(|l| l.marker == KnownMarker::None && l.names.matches(&name)) {
            if l.blob == blob {
                return HostStatus::Known;
            }
            same_type |= l.key_type == ty;
        }
        if same_type { HostStatus::Changed } else { HostStatus::Unknown }
    }

    /// a line for this key of host:port to add to the file: the name in the clear, or hashed
    /// with this salt (20 random bytes) as ssh-keygen -H writes it
    pub fn line(host: &str, port: u16, blob: &[u8], salt: Option<&[u8; 20]>) -> String {
        let name = known_host_name(host, port);
        let names = match salt {
            Some(salt) => format!("|1|{}|{}", crypto::b64::encode(salt), crypto::b64::encode(&crypto::hmac_sha1(salt, name.as_bytes()))),
            None => name,
        };
        format!("{} {} {}", names, blob_type(blob), crypto::b64::encode(blob))
    }
}

// ---------------------------------------------------------------- key exchange

/// what a side offers in SSH_MSG_KEXINIT
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KexInit {
    pub cookie: [u8; 16],
    pub kex: Vec<String>,
    pub host_key: Vec<String>,
    pub enc_cs: Vec<String>,
    pub enc_sc: Vec<String>,
    pub mac_cs: Vec<String>,
    pub mac_sc: Vec<String>,
    pub comp_cs: Vec<String>,
    pub comp_sc: Vec<String>,
    pub lang_cs: Vec<String>,
    pub lang_sc: Vec<String>,
    pub follows: bool,
}

impl KexInit {
    /// reads the message (with its number)
    pub fn parse(p: &[u8]) -> Option<KexInit> {
        let mut r = R::new(p);
        if r.u8()? != MSG_KEXINIT {
            return None;
        }
        let mut cookie = [0u8; 16];
        cookie.copy_from_slice(r.skip(16)?);
        Some(KexInit {
            cookie,
            kex: r.names()?,
            host_key: r.names()?,
            enc_cs: r.names()?,
            enc_sc: r.names()?,
            mac_cs: r.names()?,
            mac_sc: r.names()?,
            comp_cs: r.names()?,
            comp_sc: r.names()?,
            lang_cs: r.names()?,
            lang_sc: r.names()?,
            follows: r.bool()?,
        })
    }
    /// the message
    pub fn to_payload(&self) -> Vec<u8> {
        let j = |v: &[String]| v.join(",");
        W::msg(MSG_KEXINIT)
            .raw(&self.cookie)
            .str(&j(&self.kex))
            .str(&j(&self.host_key))
            .str(&j(&self.enc_cs))
            .str(&j(&self.enc_sc))
            .str(&j(&self.mac_cs))
            .str(&j(&self.mac_sc))
            .str(&j(&self.comp_cs))
            .str(&j(&self.comp_sc))
            .str(&j(&self.lang_cs))
            .str(&j(&self.lang_sc))
            .bool(self.follows)
            .u32(0)
            .0
    }
}

/// what two KEXINITs agree on
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Algos {
    pub kex: String,
    pub host_key: String,
    pub enc_cs: String,
    pub enc_sc: String,
    /// "" where the cipher authenticates by itself
    pub mac_cs: String,
    pub mac_sc: String,
    pub comp_cs: String,
    pub comp_sc: String,
}

/// the first name of the client's list the server has too (RFC 4253 7.1)
fn first_common(client: &[String], server: &[String]) -> Option<String> {
    client.iter().find(|c| server.contains(c)).cloned()
}

/// RFC 4253 7.1: the client's preference decides -> None when a list has nothing in common
pub fn negotiate(c: &KexInit, s: &KexInit) -> Option<Algos> {
    let mac = |enc: &str, cl: &[String], sv: &[String]| -> Option<String> {
        if aead(enc) { Some(String::new()) } else { first_common(cl, sv) }
    };
    let enc_cs = first_common(&c.enc_cs, &s.enc_cs)?;
    let enc_sc = first_common(&c.enc_sc, &s.enc_sc)?;
    // markers in the kex lists (strict key exchange, RFC 8308's ext-info) are no methods
    let marker = |k: &String| k.starts_with("kex-strict-") || k.starts_with("ext-info-");
    Some(Algos {
        kex: c.kex.iter().find(|k| !marker(k) && s.kex.contains(k)).cloned()?,
        host_key: first_common(&c.host_key, &s.host_key)?,
        mac_cs: mac(&enc_cs, &c.mac_cs, &s.mac_cs)?,
        mac_sc: mac(&enc_sc, &c.mac_sc, &s.mac_sc)?,
        enc_cs,
        enc_sc,
        comp_cs: first_common(&c.comp_cs, &s.comp_cs)?,
        comp_sc: first_common(&c.comp_sc, &s.comp_sc)?,
    })
}

/// the exchange hash of curve25519-sha256 (RFC 8731, RFC 5656 4): `k` the shared secret as a
/// big-endian number
#[allow(clippy::too_many_arguments)]
pub fn exchange_hash(v_c: &str, v_s: &str, i_c: &[u8], i_s: &[u8], k_s: &[u8], q_c: &[u8], q_s: &[u8], k: &[u8]) -> [u8; 32] {
    exchange_hash_enc(v_c, v_s, i_c, i_s, k_s, q_c, q_s, &W::default().mpint(k).0)
}

/// the exchange hash with the shared secret encoded already: an mpint for curve25519-sha256, a
/// string for mlkem768x25519-sha256
#[allow(clippy::too_many_arguments)]
pub fn exchange_hash_enc(v_c: &str, v_s: &str, i_c: &[u8], i_s: &[u8], k_s: &[u8], q_c: &[u8], q_s: &[u8], kenc: &[u8]) -> [u8; 32] {
    crypto::sha256(&W::default().str(v_c).str(v_s).bytes(i_c).bytes(i_s).bytes(k_s).bytes(q_c).bytes(q_s).raw(kenc).0)
}

/// HASH(K || H || letter || session_id), extended as RFC 4253 7.2 says to `len` bytes
pub fn derive_key(k: &[u8], h: &[u8], letter: u8, sid: &[u8], len: usize) -> Vec<u8> {
    derive_key_enc(&W::default().mpint(k).0, h, letter, sid, len)
}

/// derive_key with the shared secret encoded already (exchange_hash_enc)
pub fn derive_key_enc(kenc: &[u8], h: &[u8], letter: u8, sid: &[u8], len: usize) -> Vec<u8> {
    let kk = Vec::from(kenc);
    let mut first = kk.clone();
    first.extend_from_slice(h);
    first.push(letter);
    first.extend_from_slice(sid);
    let mut out = Vec::from(&crypto::sha256(&first)[..]);
    while out.len() < len {
        let mut more = kk.clone();
        more.extend_from_slice(h);
        more.extend_from_slice(&out);
        out.extend_from_slice(&crypto::sha256(&more));
    }
    out.truncate(len);
    out
}

// ---------------------------------------------------------------- the packet ciphers

/// the protection of one direction of a connection: nothing before the first NEWKEYS, then a
/// cipher with its keys
#[derive(Clone)]
pub enum Cipher {
    None,
    /// chacha20-poly1305@openssh.com: the packet's key and the length's key
    ChaCha { main: [u8; 32], header: [u8; 32] },
    /// aes128-ctr or aes256-ctr with an HMAC: SHA-256 or SHA-512 (sha512), over the plaintext or
    /// encrypt-then-MAC over the ciphertext with the length in the clear (etm)
    AesCtr { aes: Box<Aes>, ctr: [u8; 16], mac: Vec<u8>, sha512: bool, etm: bool },
    /// aes128-gcm@openssh.com / aes256-gcm@openssh.com (RFC 5647 as OpenSSH has it): the packet
    /// length in the clear as the additional data, the nonce the IV's 4 fixed bytes and an
    /// 8-byte counter that goes up by one a packet
    AesGcm { gcm: Box<AesGcm>, iv: [u8; 12] },
}

/// the cipher authenticates the packets itself (no MAC is negotiated for it)
fn aead(enc: &str) -> bool {
    matches!(enc, CHACHA | GCM128 | GCM256)
}

/// the next GCM nonce: the counter in the last 8 bytes up by one
fn gcm_next(iv: &mut [u8; 12]) {
    let mut c = u64::from_be_bytes([iv[4], iv[5], iv[6], iv[7], iv[8], iv[9], iv[10], iv[11]]);
    c = c.wrapping_add(1);
    iv[4..].copy_from_slice(&c.to_be_bytes());
}

impl Cipher {
    /// from a cipher's name and the keys derive_key gave (key_len(enc), 16 and 32 bytes), with
    /// hmac-sha2-256 for a cipher that needs a MAC
    pub fn make(enc: &str, key: &[u8], iv: &[u8], mac: &[u8]) -> Cipher {
        Cipher::make_mac(enc, HMAC256, key, iv, mac)
    }

    /// the same with the MAC's name (hmac-sha2-256 / -512, their -etm@openssh.com forms; its key
    /// mac_len(mac_name) bytes)
    pub fn make_mac(enc: &str, mac_name: &str, key: &[u8], iv: &[u8], mac: &[u8]) -> Cipher {
        match enc {
            CHACHA => {
                let mut main = [0u8; 32];
                let mut header = [0u8; 32];
                main.copy_from_slice(&key[..32]);
                header.copy_from_slice(&key[32..64]);
                Cipher::ChaCha { main, header }
            }
            GCM128 | GCM256 => {
                let mut n = [0u8; 12];
                n.copy_from_slice(&iv[..12]);
                match AesGcm::new(key) {
                    Some(gcm) => Cipher::AesGcm { gcm: Box::new(gcm), iv: n },
                    None => Cipher::None,
                }
            }
            _ => {
                let mut ctr = [0u8; 16];
                ctr.copy_from_slice(&iv[..16]);
                let m = Vec::from(&mac[..mac_len(mac_name).min(mac.len())]);
                let (sha512, etm) = (mac_name == HMAC512 || mac_name == HMAC512_ETM, mac_name == HMAC256_ETM || mac_name == HMAC512_ETM);
                match Aes::new(key) {
                    Some(aes) => Cipher::AesCtr { aes: Box::new(aes), ctr, mac: m, sha512, etm },
                    None => Cipher::None,
                }
            }
        }
    }

    /// how many padding bytes a payload takes (RFC 4253 6: at least 4, whole blocks)
    pub fn padding(&self, payload: usize) -> usize {
        let (block, counted) = match self {
            Cipher::None => (8, 5 + payload),
            Cipher::ChaCha { .. } => (8, 1 + payload),
            // encrypt-then-MAC: the length stays in the clear, so it does not count
            Cipher::AesCtr { etm: true, .. } => (16, 1 + payload),
            Cipher::AesCtr { .. } => (16, 5 + payload),
            // the length is not encrypted and not counted
            Cipher::AesGcm { .. } => (16, 1 + payload),
        };
        let pad = block - counted % block;
        if pad < 4 { pad + block } else { pad }
    }

    /// one binary packet: `pad` the padding bytes (self.padding(payload.len()) of them)
    pub fn seal(&mut self, seq: u32, payload: &[u8], pad: &[u8]) -> Vec<u8> {
        let plen = 1 + payload.len() + pad.len();
        let mut pkt = Vec::with_capacity(4 + plen + 32);
        pkt.extend_from_slice(&(plen as u32).to_be_bytes());
        pkt.push(pad.len() as u8);
        pkt.extend_from_slice(payload);
        pkt.extend_from_slice(pad);
        match self {
            Cipher::None => {}
            Cipher::ChaCha { main, header } => {
                let n = cha_nonce(seq);
                chacha::xor(header, 0, &n, &mut pkt[..4]);
                chacha::xor(main, 1, &n, &mut pkt[4..]);
                let b = chacha::block(main, 0, &n);
                let mut pk = [0u8; 32];
                pk.copy_from_slice(&b[..32]);
                let tag = poly1305::poly1305(&pk, &pkt);
                pkt.extend_from_slice(&tag);
            }
            Cipher::AesCtr { aes, ctr, mac, sha512, etm } => {
                // encrypt-then-MAC: the length in the clear, the MAC over the ciphertext
                if *etm {
                    ctr_xor(aes, ctr, &mut pkt[4..]);
                }
                let mut m = Vec::with_capacity(4 + pkt.len());
                m.extend_from_slice(&seq.to_be_bytes());
                m.extend_from_slice(&pkt);
                let tag = hmac(mac, *sha512, &m);
                if !*etm {
                    ctr_xor(aes, ctr, &mut pkt);
                }
                pkt.extend_from_slice(&tag);
            }
            Cipher::AesGcm { gcm, iv } => {
                let (len, rest) = pkt.split_at_mut(4);
                let tag = gcm.seal_in_place(iv, len, rest);
                pkt.extend_from_slice(&tag);
                gcm_next(iv);
            }
        }
        pkt
    }

    /// the next packet of `rx`: its payload when it is here whole and good (the bytes go), None
    /// when more must come; Err: a reason code and a text.  `head` keeps a first block
    /// decrypted already (AES-CTR) between two calls
    pub fn open(&mut self, seq: u32, rx: &mut Vec<u8>, head: &mut Option<[u8; 16]>) -> Result<Option<Vec<u8>>, (u32, &'static str)> {
        // (the length and what follows it beyond the 4 length bytes: the MAC or tag; the sum is
        // made only after the length is checked, an overflow on 32-bit targets otherwise)
        let (len, tag) = match self {
            Cipher::None => {
                if rx.len() < 4 {
                    return Ok(None);
                }
                let l = u32::from_be_bytes([rx[0], rx[1], rx[2], rx[3]]) as usize;
                (l, 0)
            }
            Cipher::ChaCha { header, .. } => {
                if rx.len() < 4 {
                    return Ok(None);
                }
                let mut h = [rx[0], rx[1], rx[2], rx[3]];
                chacha::xor(header, 0, &cha_nonce(seq), &mut h);
                let l = u32::from_be_bytes(h) as usize;
                (l, 16)
            }
            Cipher::AesCtr { etm: true, sha512, .. } => {
                if rx.len() < 4 {
                    return Ok(None);
                }
                let l = u32::from_be_bytes([rx[0], rx[1], rx[2], rx[3]]) as usize;
                if l % 16 != 0 {
                    return Err((DISC_PROTOCOL_ERROR, "bad packet length"));
                }
                (l, if *sha512 { 64 } else { 32 })
            }
            Cipher::AesCtr { aes, ctr, sha512, .. } => {
                if head.is_none() {
                    if rx.len() < 16 {
                        return Ok(None);
                    }
                    let mut h = [0u8; 16];
                    h.copy_from_slice(&rx[..16]);
                    ctr_xor(aes, ctr, &mut h);
                    *head = Some(h);
                }
                let h = head.unwrap_or([0; 16]);
                let l = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
                // (4 + l a multiple of 16)
                if l % 16 != 12 {
                    return Err((DISC_PROTOCOL_ERROR, "bad packet length"));
                }
                (l, if *sha512 { 64 } else { 32 })
            }
            Cipher::AesGcm { .. } => {
                if rx.len() < 4 {
                    return Ok(None);
                }
                let l = u32::from_be_bytes([rx[0], rx[1], rx[2], rx[3]]) as usize;
                if l % 16 != 0 {
                    return Err((DISC_PROTOCOL_ERROR, "bad packet length"));
                }
                (l, 16)
            }
        };
        if !(5..=MAX_PACKET).contains(&len) {
            return Err((DISC_PROTOCOL_ERROR, "bad packet length"));
        }
        let total = 4 + len + tag;
        if rx.len() < total {
            return Ok(None);
        }
        let mut body: Vec<u8> = rx.drain(..total).collect();
        // the plain packet: length, padding length, payload, padding
        match self {
            Cipher::None => {}
            Cipher::ChaCha { main, .. } => {
                let n = cha_nonce(seq);
                let b = chacha::block(main, 0, &n);
                let mut pk = [0u8; 32];
                pk.copy_from_slice(&b[..32]);
                let tag = poly1305::poly1305(&pk, &body[..4 + len]);
                if !crypto::ct_eq(&tag, &body[4 + len..]) {
                    return Err((DISC_MAC_ERROR, "packet authentication failed"));
                }
                chacha::xor(main, 1, &n, &mut body[4..4 + len]);
            }
            Cipher::AesCtr { aes, ctr, mac, sha512, etm: true } => {
                // the MAC first, over the ciphertext: nothing is decrypted before it is good
                let mut m = Vec::with_capacity(4 + 4 + len);
                m.extend_from_slice(&seq.to_be_bytes());
                m.extend_from_slice(&body[..4 + len]);
                if !crypto::ct_eq(&hmac(mac, *sha512, &m), &body[4 + len..]) {
                    return Err((DISC_MAC_ERROR, "packet authentication failed"));
                }
                ctr_xor(aes, ctr, &mut body[4..4 + len]);
            }
            Cipher::AesCtr { aes, ctr, mac, sha512, .. } => {
                let h = head.take().unwrap_or([0; 16]);
                body[..16].copy_from_slice(&h);
                ctr_xor(aes, ctr, &mut body[16..4 + len]);
                let mut m = Vec::with_capacity(4 + 4 + len);
                m.extend_from_slice(&seq.to_be_bytes());
                m.extend_from_slice(&body[..4 + len]);
                if !crypto::ct_eq(&hmac(mac, *sha512, &m), &body[4 + len..]) {
                    return Err((DISC_MAC_ERROR, "packet authentication failed"));
                }
            }
            Cipher::AesGcm { gcm, iv } => {
                let mut tag = [0u8; 16];
                tag.copy_from_slice(&body[4 + len..]);
                let (head, rest) = body.split_at_mut(4);
                if !gcm.open_in_place(iv, head, &mut rest[..len], &tag) {
                    return Err((DISC_MAC_ERROR, "packet authentication failed"));
                }
                gcm_next(iv);
            }
        }
        let pad = body[4] as usize;
        if pad < 4 || pad + 1 >= len {
            return Err((DISC_PROTOCOL_ERROR, "bad padding"));
        }
        Ok(Some(body[5..4 + len - pad].to_vec()))
    }
}

/// HMAC-SHA-256 or HMAC-SHA-512 of a packet
fn hmac(key: &[u8], sha512: bool, data: &[u8]) -> Vec<u8> {
    if sha512 { Vec::from(&crypto::hmac_sha512(key, data)[..]) } else { Vec::from(&crypto::hmac_sha256(key, data)[..]) }
}

/// the length of the key of a cipher
pub fn key_len(enc: &str) -> usize {
    match enc {
        CHACHA => 64,
        AES128 | GCM128 => 16,
        _ => 32,
    }
}

/// the original ChaCha20's nonce, the 64-bit sequence number (it equals the IETF form whose
/// first nonce word is zero, as long as the block counter stays below 2^32)
fn cha_nonce(seq: u32) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[8..].copy_from_slice(&seq.to_be_bytes());
    n
}

/// CTR over whole blocks
fn ctr_xor(aes: &Aes, ctr: &mut [u8; 16], data: &mut [u8]) {
    for block in data.chunks_mut(16) {
        let mut ks = *ctr;
        aes.encrypt(&mut ks);
        for (b, k) in block.iter_mut().zip(ks) {
            *b ^= k;
        }
        for x in ctr.iter_mut().rev() {
            *x = x.wrapping_add(1);
            if *x != 0 {
                break;
            }
        }
    }
}

/// the random numbers of a connection: ChaCha20 from the caller's seed
#[derive(Clone)]
struct Drbg {
    key: [u8; 32],
    ctr: u64,
}

impl Drbg {
    fn fill(&mut self, out: &mut [u8]) {
        let mut n = [0u8; 12];
        for part in out.chunks_mut(64) {
            n[4..].copy_from_slice(&self.ctr.to_be_bytes());
            let b = chacha::block(&self.key, 0, &n);
            part.copy_from_slice(&b[..part.len()]);
            self.ctr += 1;
        }
    }
}

// ---------------------------------------------------------------- what the embedder sees

/// how a login attempt came
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AuthMethod {
    /// "none": a client asks which methods there are
    None,
    Password(String),
    /// "publickey": `signed` false is a question (auth_pk_ok answers it); else `valid` says the
    /// signature is good for this key
    PublicKey { alg: String, blob: Vec<u8>, signed: bool, valid: bool },
}

/// a channel request
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Request {
    Pty { term: String, cols: u32, rows: u32 },
    Shell,
    Exec(String),
    Env { name: String, value: String },
    WindowChange { cols: u32, rows: u32 },
    ExitStatus(u32),
    ExitSignal(String),
    /// a signal for the process ("INT", "TERM", ... without SIG; RFC 4254 6.9)
    Signal(String),
    /// any other request by its name
    Other(String),
}

/// what happened on a connection
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// the peer's identification line came
    PeerIdent(String),
    /// the algorithms are agreed
    Algos(Algos),
    /// client: the server's key signed the exchange; host_key_verdict goes on (or does not)
    HostKey { alg: String, blob: Vec<u8> },
    /// new keys are in force both ways
    Encrypted,
    /// client: the service ssh-userauth is there, a login may start
    AuthReady,
    /// client: a text from the server to show before the login
    Banner(String),
    /// client: logged in
    AuthSuccess,
    /// client: that failed; the methods that can go on
    AuthFailure { methods: Vec<String>, partial: bool },
    /// server: a login attempt; auth_accept, auth_reject or (for a question) auth_pk_ok answer
    AuthRequest { user: String, method: AuthMethod },
    /// a peer asks for a channel: accept_channel or refuse_channel
    ChannelOpen { channel: u32, kind: String },
    /// the peer took the channel of open_session
    ChannelOpened { channel: u32 },
    ChannelRefused { channel: u32, reason: u32, text: String },
    ChannelRequest { channel: u32, request: Request, want_reply: bool },
    /// the answer to a request with want_reply
    ChannelReply { channel: u32, ok: bool },
    /// data on a channel (ext: Some(1) is stderr)
    Data { channel: u32, ext: Option<u32>, data: Vec<u8> },
    Eof { channel: u32 },
    /// both sides closed the channel
    Closed { channel: u32 },
    /// SSH_MSG_DEBUG with display set
    Debug(String),
    /// the peer does not know our packet of that number
    Unimplemented(u32),
    /// a later key exchange is done (the keys changed, the session goes on)
    Rekeyed,
    /// the peer ended the connection
    Disconnected { reason: u32, text: String },
    /// the peer broke the protocol, the MAC was wrong or no algorithms are common: we told it so
    Failed { reason: u32, text: String },
}

/// what a connection is about
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Client,
    Server,
}

/// the settings of a connection (Config::default() and change what differs)
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Config {
    /// the identification line without its line end ("SSH-2.0-...")
    pub ident: String,
    /// the key exchange methods in order of preference (mlkem768x25519-sha256, curve25519-sha256
    /// and its @libssh.org name)
    pub kex: Vec<String>,
    /// in order of preference
    pub ciphers: Vec<String>,
    /// the MACs of ciphers that need one (AES-CTR), in order of preference
    pub macs: Vec<String>,
    /// client: the host key algorithms it takes
    pub host_key_algs: Vec<String>,
    /// server: what a failed login names ("publickey,password")
    pub methods: String,
    /// a new key exchange after this many bytes either way (and after 2^31 packets); 0: none by
    /// bytes (the packets' limit stays)
    pub rekey_bytes: u64,
    /// true: a channel's window opens again as data comes (the embedder buffers what it is
    /// given); false: only as the embedder says it took the data (consumed), so a peer cannot
    /// send faster than it is read
    pub auto_window: bool,
}

impl Default for Config {
    fn default() -> Config {
        let v = |l: &[&str]| l.iter().map(|s| String::from(*s)).collect::<Vec<String>>();
        Config {
            ident: String::from("SSH-2.0-netpkt"),
            kex: v(&[KEX_MLKEM, KEX, KEX_OLD]),
            ciphers: v(&[CHACHA, GCM256, GCM128, AES256, AES128]),
            macs: v(&[HMAC256_ETM, HMAC512_ETM, HMAC256, HMAC512]),
            host_key_algs: v(&SIG_ALGS),
            methods: String::from("publickey,password"),
            rekey_bytes: REKEY_BYTES,
            auto_window: true,
        }
    }
}

// ---------------------------------------------------------------- the core

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kex {
    /// no exchange runs
    Idle,
    /// waiting for the peer's KEXINIT
    Init,
    /// waiting for the ECDH message
    Ecdh,
    /// client: waiting for host_key_verdict
    Verdict,
    /// waiting for the peer's NEWKEYS
    NewKeys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// waiting for the identification line
    Ident,
    /// the first key exchange
    Kex,
    /// client: SSH_MSG_SERVICE_ACCEPT comes; server: SSH_MSG_SERVICE_REQUEST
    Service,
    /// logins
    Auth,
    /// logged in: channels
    Open,
    Dead,
}

#[derive(Clone, Debug)]
struct Chan {
    remote: u32,
    /// the peer took it (or we took it)
    open: bool,
    /// the peer opened it (MAX_CHANNELS counts these)
    incoming: bool,
    /// direct-tcpip: where the peer wants to connect, and where it came from
    target: Option<(String, u32, String, u32)>,
    win_out: u64,
    max_out: u32,
    /// bytes the peer sent since the window last opened (what of our window it used)
    consumed: u32,
    /// of those, what the embedder took (the window opens by them)
    freed: u32,
    pending: Vec<u8>,
    eof_want: bool,
    eof_sent: bool,
    close_want: bool,
    close_sent: bool,
    close_got: bool,
}

impl Chan {
    fn new() -> Chan {
        Chan { remote: 0, open: false, incoming: false, target: None, win_out: 0, max_out: CHUNK, consumed: 0, freed: 0, pending: Vec::new(), eof_want: false, eof_sent: false, close_want: false, close_sent: false, close_got: false }
    }
}

/// one side of an SSH connection
#[derive(Clone)]
pub struct Core {
    role: Role,
    cfg: Config,
    rng: Drbg,
    keys: Vec<KeyPair>,
    phase: Phase,
    kex: Kex,
    rx: Vec<u8>,
    /// the first block of a packet under AES-CTR, decrypted already
    rx_head: Option<[u8; 16]>,
    tx: Vec<u8>,
    events: VecDeque<Event>,
    seq_in: u32,
    seq_out: u32,
    enc: Cipher,
    dec: Cipher,
    /// the MAC and cipher to use when the peer's NEWKEYS comes
    next_dec: Option<Cipher>,
    peer_ident: String,
    /// the KEXINIT payloads of this exchange
    ours: Vec<u8>,
    theirs: Vec<u8>,
    /// a wrongly guessed first key exchange packet of the peer is to be skipped
    skip_guess: bool,
    /// both sides offered the strict key exchange in the first KEXINIT
    strict: bool,
    /// server: the client takes SSH_MSG_EXT_INFO; client: the server's server-sig-algs
    peer_ext_info: bool,
    server_sig_algs: Vec<String>,
    secret: [u8; 32],
    /// client, mlkem768x25519-sha256: the ML-KEM decapsulation key and the C_INIT it sent
    kem_dk: Vec<u8>,
    kem_init: Vec<u8>,
    /// bytes and packets each way since the last new keys (rekey_bytes, REKEY_PACKETS)
    bytes_in: u64,
    bytes_out: u64,
    packets_in: u64,
    packets_out: u64,
    /// messages skipped in a row (ignore, debug, global requests, ...): noise()
    noise: u32,
    algos: Algos,
    session_id: Vec<u8>,
    /// client: the host key it was told to take
    host_blob: Vec<u8>,
    /// client: the exchange waits for the verdict: H, the shared secret
    wait_h: Vec<u8>,
    wait_k: Vec<u8>,
    /// messages held back while a later key exchange runs
    held: Vec<Vec<u8>>,
    /// client: the key of the login that runs, and its user
    auth_key: Option<KeyPair>,
    auth_user: String,
    chans: BTreeMap<u32, Chan>,
    /// the channel id the peer's numbers map to, ours
    next_chan: u32,
    authed: bool,
}

impl fmt::Debug for Core {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Core({:?} {:?} {:?} in {} out {} rx {} tx {} ev {} ch {:?})", self.role, self.phase, self.kex, self.seq_in, self.seq_out, self.rx.len(), self.tx.len(), self.events.len(), self.chans)
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        crypto::zeroize(&mut self.secret);
        crypto::zeroize(&mut self.wait_k);
        crypto::zeroize(&mut self.kem_dk);
        crypto::zeroize(&mut self.rng.key);
    }
}

impl Core {
    fn new(role: Role, cfg: Config, keys: Vec<KeyPair>, seed: &[u8; 32]) -> Core {
        let mut c = Core {
            role,
            cfg,
            rng: Drbg { key: *seed, ctr: 0 },
            keys,
            phase: Phase::Ident,
            kex: Kex::Idle,
            rx: Vec::new(),
            rx_head: None,
            tx: Vec::new(),
            events: VecDeque::new(),
            seq_in: 0,
            seq_out: 0,
            enc: Cipher::None,
            dec: Cipher::None,
            next_dec: None,
            peer_ident: String::new(),
            ours: Vec::new(),
            theirs: Vec::new(),
            skip_guess: false,
            strict: false,
            peer_ext_info: false,
            server_sig_algs: Vec::new(),
            secret: [0; 32],
            kem_dk: Vec::new(),
            kem_init: Vec::new(),
            bytes_in: 0,
            bytes_out: 0,
            packets_in: 0,
            packets_out: 0,
            noise: 0,
            algos: Algos::default(),
            session_id: Vec::new(),
            host_blob: Vec::new(),
            wait_h: Vec::new(),
            wait_k: Vec::new(),
            held: Vec::new(),
            auth_key: None,
            auth_user: String::new(),
            chans: BTreeMap::new(),
            next_chan: 0,
            authed: false,
        };
        c.tx.extend_from_slice(c.cfg.ident.as_bytes());
        c.tx.extend_from_slice(b"\r\n");
        c
    }
    /// a client: what it sends starts with its identification line
    pub fn client(cfg: Config, seed: &[u8; 32]) -> Core {
        Core::new(Role::Client, cfg, Vec::new(), seed)
    }
    /// a server with its host keys
    pub fn server(cfg: Config, keys: Vec<KeyPair>, seed: &[u8; 32]) -> Core {
        Core::new(Role::Server, cfg, keys, seed)
    }

    /// the bytes to send
    pub fn take_out(&mut self) -> Vec<u8> {
        core::mem::take(&mut self.tx)
    }
    /// what happened since the last call
    pub fn take_events(&mut self) -> Vec<Event> {
        self.events.drain(..).collect()
    }
    /// nothing more will come or go (after the last take_out)
    pub fn dead(&self) -> bool {
        self.phase == Phase::Dead
    }
    /// keys are in force both ways
    pub fn encrypted(&self) -> bool {
        !matches!(self.enc, Cipher::None) && !matches!(self.dec, Cipher::None)
    }
    /// a login succeeded
    pub fn authenticated(&self) -> bool {
        self.authed
    }
    /// the algorithms of the last exchange
    pub fn algos(&self) -> &Algos {
        &self.algos
    }
    /// the session's identifier: H of the first exchange
    pub fn session_id(&self) -> &[u8] {
        &self.session_id
    }
    /// the peer's identification line
    pub fn peer_ident(&self) -> &str {
        &self.peer_ident
    }
    /// messages skipped in a row (ignore, debug, global requests, banners after the login,
    /// ext-info): an embedder waiting for an answer may end a connection whose peer sends only
    /// those
    pub fn noise(&self) -> u32 {
        self.noise
    }
    /// client: the signature algorithms the server named in server-sig-algs (RFC 8308)
    pub fn server_sig_algs(&self) -> &[String] {
        &self.server_sig_algs
    }
    /// the bytes it holds (a simulator's memory budget)
    pub fn footprint(&self) -> usize {
        self.rx.len() + self.tx.len() + self.ours.len() + self.theirs.len() + self.keys.len() * 512 + self.chans.values().map(|c| c.pending.len() + 96).sum::<usize>() + self.held.iter().map(|h| h.len() + 24).sum::<usize>() + 1024
    }

    // ------------------------------------------------------------ packets out

    fn random_cookie(&mut self) -> [u8; 16] {
        let mut c = [0u8; 16];
        self.rng.fill(&mut c);
        c
    }

    /// a message, or held back while a key exchange runs (what belongs to the exchange goes)
    fn send_msg(&mut self, payload: Vec<u8>) {
        if self.phase == Phase::Dead {
            return;
        }
        let t = payload.first().copied().unwrap_or(0);
        let transport = t <= MSG_DEBUG || (MSG_KEXINIT..=49).contains(&t);
        if self.kex != Kex::Idle && !transport {
            self.held.push(payload);
            return;
        }
        self.send_packet(&payload);
        self.rekey_if_due();
    }

    fn send_packet(&mut self, payload: &[u8]) {
        let n = self.enc.padding(payload.len());
        let mut padding = [0u8; 32];
        self.rng.fill(&mut padding[..n]);
        let pkt = self.enc.seal(self.seq_out, payload, &padding[..n]);
        self.seq_out = self.seq_out.wrapping_add(1);
        self.bytes_out += pkt.len() as u64;
        self.packets_out += 1;
        self.tx.extend_from_slice(&pkt);
    }

    /// a new key exchange when the keys carried enough either way (RFC 4344 3)
    fn rekey_if_due(&mut self) {
        let by_bytes = self.cfg.rekey_bytes != 0 && (self.bytes_out >= self.cfg.rekey_bytes || self.bytes_in >= self.cfg.rekey_bytes);
        let due = by_bytes || self.packets_out >= REKEY_PACKETS || self.packets_in >= REKEY_PACKETS;
        if due {
            self.rekey();
        }
    }

    /// ends the connection from our side
    pub fn disconnect(&mut self, reason: u32, text: &str) {
        if self.phase == Phase::Dead {
            return;
        }
        // (a disconnect goes out even during an exchange: it is a transport message)
        self.send_packet(&W::msg(MSG_DISCONNECT).u32(reason).str(text).str("").0);
        self.phase = Phase::Dead;
    }

    fn fail(&mut self, reason: u32, text: &str) {
        if self.phase == Phase::Dead {
            return;
        }
        if self.phase == Phase::Ident {
            // no packets yet: a line says it
            self.tx.extend_from_slice(text.as_bytes());
            self.tx.extend_from_slice(b"\r\n");
            self.phase = Phase::Dead;
        } else {
            self.disconnect(reason, text);
        }
        self.events.push_back(Event::Failed { reason, text: String::from(text) });
    }

    // ------------------------------------------------------------ bytes in

    /// what the connection brought
    pub fn push(&mut self, bytes: &[u8]) {
        if self.phase == Phase::Dead {
            return;
        }
        self.rx.extend_from_slice(bytes);
        self.pump();
    }

    fn pump(&mut self) {
        if self.phase == Phase::Ident && !self.read_ident() {
            return;
        }
        // (a client's exchange waits for the verdict: what came meanwhile stays)
        while self.phase != Phase::Dead && self.kex != Kex::Verdict {
            match self.read_packet() {
                Some(p) => {
                    self.on_packet(&p);
                    self.rekey_if_due();
                }
                None => break,
            }
        }
    }

    /// the identification line: lines before it are skipped (RFC 4253 4.2) -> it is here
    fn read_ident(&mut self) -> bool {
        loop {
            let Some(at) = self.rx.iter().position(|&b| b == b'\n') else {
                if self.rx.len() > 8192 {
                    self.fail(DISC_PROTOCOL_ERROR, "no identification line");
                }
                return false;
            };
            let mut line: Vec<u8> = self.rx.drain(..=at).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            if !line.starts_with(b"SSH-") {
                continue;
            }
            let v = String::from_utf8_lossy(&line).into_owned();
            if !(v.starts_with("SSH-2.0-") || v.starts_with("SSH-1.99-")) {
                self.fail(DISC_VERSION_NOT_SUPPORTED, "Protocol major versions differ.");
                return false;
            }
            self.events.push_back(Event::PeerIdent(v.clone()));
            self.peer_ident = v;
            self.phase = Phase::Kex;
            self.start_kex();
            return true;
        }
    }

    /// the next packet's payload, when it is here whole and good
    fn read_packet(&mut self) -> Option<Vec<u8>> {
        let before = self.rx.len();
        match self.dec.open(self.seq_in, &mut self.rx, &mut self.rx_head) {
            Ok(Some(p)) => {
                self.seq_in = self.seq_in.wrapping_add(1);
                self.bytes_in += (before - self.rx.len()) as u64;
                self.packets_in += 1;
                Some(p)
            }
            Ok(None) => None,
            Err((reason, text)) => {
                self.fail(reason, text);
                None
            }
        }
    }

    fn on_packet(&mut self, p: &[u8]) {
        let t = p.first().copied().unwrap_or(0);
        let mut r = R::new(p.get(1..).unwrap_or(&[]));
        // strict: nothing but the key exchange during the first one
        if self.strict && self.phase == Phase::Kex && !matches!(t, MSG_KEXINIT | MSG_NEWKEYS | MSG_KEX_ECDH_INIT | MSG_KEX_ECDH_REPLY | MSG_DISCONNECT) {
            self.fail(DISC_PROTOCOL_ERROR, "strict key exchange: a message that has no place in the first key exchange");
            return;
        }
        // ignore, debug, unimplemented, ext-info, global requests and banners count as noise
        // (noise()); anything else ends a run of them
        let noisy = matches!(t, MSG_IGNORE | MSG_DEBUG | MSG_UNIMPLEMENTED | MSG_EXT_INFO | MSG_GLOBAL_REQUEST | MSG_REQUEST_SUCCESS | MSG_REQUEST_FAILURE) || t == MSG_USERAUTH_BANNER;
        self.noise = if noisy { self.noise.saturating_add(1) } else { 0 };
        match t {
            MSG_DISCONNECT => {
                let reason = r.u32().unwrap_or(0);
                let text = String::from(r.str().unwrap_or(""));
                self.events.push_back(Event::Disconnected { reason, text });
                self.phase = Phase::Dead;
                return;
            }
            MSG_IGNORE => return,
            MSG_EXT_INFO => {
                // RFC 8308: the server's signature algorithms for logins, only from a message
                // under keys (after the first NEWKEYS; one before it could come from anyone on
                // the path) and before the login succeeded; a later one replaces the list whole
                if self.role == Role::Client && !matches!(self.dec, Cipher::None) && !self.authed {
                    self.server_sig_algs.clear();
                    let n = r.u32().unwrap_or(0).min(64);
                    for _ in 0..n {
                        let (Some(name), Some(value)) = (r.str(), r.bytes()) else { break };
                        if name == "server-sig-algs" {
                            self.server_sig_algs = core::str::from_utf8(value).unwrap_or("").split(',').filter(|a| !a.is_empty()).map(String::from).collect();
                        }
                    }
                }
                return;
            }
            MSG_DEBUG => {
                if r.bool() == Some(true) {
                    self.events.push_back(Event::Debug(String::from(r.str().unwrap_or(""))));
                }
                return;
            }
            MSG_UNIMPLEMENTED => {
                self.events.push_back(Event::Unimplemented(r.u32().unwrap_or(0)));
                return;
            }
            MSG_KEXINIT => {
                self.on_kexinit(p);
                return;
            }
            MSG_NEWKEYS | MSG_KEX_ECDH_INIT | MSG_KEX_ECDH_REPLY => {
                self.on_kex_msg(t, p);
                return;
            }
            _ => {}
        }
        // (a later exchange: what the peer sent before it saw our KEXINIT still counts)
        if self.kex != Kex::Idle && (self.phase == Phase::Kex || self.kex != Kex::Init) {
            self.fail(DISC_PROTOCOL_ERROR, "a message that has no place in a key exchange");
            return;
        }
        match self.phase {
            Phase::Service => self.on_service(t, p),
            Phase::Auth => self.on_auth(t, p),
            Phase::Open => self.on_conn(t, p),
            _ => self.unimplemented(),
        }
    }

    fn unimplemented(&mut self) {
        let s = self.seq_in.wrapping_sub(1);
        self.send_msg(W::msg(MSG_UNIMPLEMENTED).u32(s).0);
    }

    // ------------------------------------------------------------ the key exchange

    fn our_kexinit(&mut self) -> KexInit {
        let v = |l: &[&str]| l.iter().map(|s| String::from(*s)).collect::<Vec<String>>();
        let host_key = match self.role {
            Role::Client => self.cfg.host_key_algs.clone(),
            Role::Server => self.keys.iter().flat_map(|k| k.algs().iter().map(|a| String::from(*a))).collect(),
        };
        // the strict key exchange (and the client's ext-info) are offered in the first KEXINIT only
        let known = [KEX_MLKEM, KEX, KEX_OLD];
        let mut kex: Vec<String> = self.cfg.kex.iter().filter(|k| known.contains(&k.as_str())).cloned().collect();
        if self.session_id.is_empty() {
            kex.push(String::from(if self.role == Role::Client { KEX_STRICT_C } else { KEX_STRICT_S }));
            if self.role == Role::Client {
                kex.push(String::from(EXT_INFO_C));
            }
        }
        // only names this core speaks (a configuration's others are left out)
        let only = |list: &[String], known: &[&str]| list.iter().filter(|x| known.contains(&x.as_str())).cloned().collect::<Vec<String>>();
        let ciphers = only(&self.cfg.ciphers, &[CHACHA, GCM256, GCM128, AES256, AES128]);
        let macs = only(&self.cfg.macs, &[HMAC256_ETM, HMAC512_ETM, HMAC256, HMAC512]);
        KexInit {
            cookie: self.random_cookie(),
            kex,
            host_key,
            enc_cs: ciphers.clone(),
            enc_sc: ciphers,
            mac_cs: macs.clone(),
            mac_sc: macs,
            comp_cs: v(&["none"]),
            comp_sc: v(&["none"]),
            lang_cs: Vec::new(),
            lang_sc: Vec::new(),
            follows: false,
        }
    }

    /// our KEXINIT goes out; the peer's is awaited
    fn start_kex(&mut self) {
        let k = self.our_kexinit();
        self.ours = k.to_payload();
        self.kex = Kex::Init;
        let p = self.ours.clone();
        self.send_packet(&p);
    }

    /// starts a new key exchange (either side may)
    pub fn rekey(&mut self) {
        if self.kex == Kex::Idle && !matches!(self.phase, Phase::Ident | Phase::Kex | Phase::Dead) {
            self.start_kex();
        }
    }

    fn on_kexinit(&mut self, p: &[u8]) {
        if !matches!(self.kex, Kex::Idle | Kex::Init) {
            self.fail(DISC_PROTOCOL_ERROR, "a second KEXINIT during a key exchange");
            return;
        }
        if self.kex == Kex::Idle {
            self.start_kex();
        }
        let Some(peer) = KexInit::parse(p) else {
            self.fail(DISC_PROTOCOL_ERROR, "a KEXINIT that cannot be read");
            return;
        };
        let Some(me) = KexInit::parse(&self.ours) else {
            return;
        };
        self.theirs = Vec::from(p);
        if self.session_id.is_empty() {
            self.strict = peer.kex.iter().any(|k| k == if self.role == Role::Client { KEX_STRICT_S } else { KEX_STRICT_C });
            self.peer_ext_info = self.role == Role::Server && peer.kex.iter().any(|k| k == EXT_INFO_C);
            // strict: the peer's KEXINIT is its first packet (an IGNORE slipped in before it
            // would shift the sequence numbers: Terrapin)
            if self.strict && self.seq_in != 1 {
                self.fail(DISC_PROTOCOL_ERROR, "strict key exchange: KEXINIT was not the first packet");
                return;
            }
        }
        let (c, s) = if self.role == Role::Client { (&me, &peer) } else { (&peer, &me) };
        let Some(a) = negotiate(c, s) else {
            self.fail(DISC_KEY_EXCHANGE_FAILED, "no matching algorithms");
            return;
        };
        if a.comp_cs != "none" || a.comp_sc != "none" {
            self.fail(DISC_KEY_EXCHANGE_FAILED, "no matching algorithms");
            return;
        }
        // RFC 4253 7: a guess of the peer that was wrong: its next exchange packet does not count
        self.skip_guess = peer.follows && (peer.kex.first() != Some(&a.kex) || peer.host_key.first() != Some(&a.host_key));
        self.events.push_back(Event::Algos(a.clone()));
        self.algos = a;
        self.rng.fill(&mut self.secret);
        self.kex = Kex::Ecdh;
        if self.role == Role::Client {
            let q = x25519::public_key(&self.secret);
            if self.algos.kex == KEX_MLKEM {
                // C_INIT: the ML-KEM-768 encapsulation key, then the X25519 public key
                let mut seed = [0u8; 64];
                self.rng.fill(&mut seed);
                let (ek, dk) = mlkem::keygen(Kem::MlKem768, &seed);
                crypto::zeroize(&mut seed);
                crypto::zeroize(&mut self.kem_dk);
                self.kem_dk = dk;
                let mut init = ek;
                init.extend_from_slice(&q);
                self.send_packet(&W::msg(MSG_KEX_ECDH_INIT).bytes(&init).0);
                self.kem_init = init;
            } else {
                self.send_packet(&W::msg(MSG_KEX_ECDH_INIT).bytes(&q).0);
            }
        }
    }

    fn on_kex_msg(&mut self, t: u8, p: &[u8]) {
        if self.skip_guess && t != MSG_NEWKEYS {
            self.skip_guess = false;
            return;
        }
        match (t, self.kex, self.role) {
            (MSG_KEX_ECDH_INIT, Kex::Ecdh, Role::Server) => self.on_ecdh_init(p),
            (MSG_KEX_ECDH_REPLY, Kex::Ecdh, Role::Client) => self.on_ecdh_reply(p),
            (MSG_NEWKEYS, Kex::NewKeys, _) => self.on_newkeys(),
            _ => self.fail(DISC_PROTOCOL_ERROR, "a key exchange message out of order"),
        }
    }

    fn on_ecdh_init(&mut self, p: &[u8]) {
        let mut r = R::new(&p[1..]);
        let hybrid = self.algos.kex == KEX_MLKEM;
        let want = if hybrid { Kem::MlKem768.ek_len() + 32 } else { 32 };
        let Some(q_c) = r.bytes().filter(|q| q.len() == want) else {
            self.fail(DISC_KEY_EXCHANGE_FAILED, "a bad ECDH value");
            return;
        };
        let mut q = [0u8; 32];
        q.copy_from_slice(&q_c[want - 32..]);
        let Some(mut shared) = x25519::shared(&self.secret, &q) else {
            self.fail(DISC_KEY_EXCHANGE_FAILED, "a bad ECDH value");
            return;
        };
        let x_pub = x25519::public_key(&self.secret);
        crypto::zeroize(&mut self.secret);
        // S_REPLY and K: ML-KEM's ciphertext with the X25519 key, K = SHA-256(K_PQ || K_CL) as
        // a string; or the X25519 key, K the shared value as an mpint
        let (q_s, mut kenc) = if hybrid {
            let mut m = [0u8; 32];
            self.rng.fill(&mut m);
            let enc = mlkem::encaps(Kem::MlKem768, &q_c[..want - 32], &m);
            crypto::zeroize(&mut m);
            let Some((ct, mut k_pq)) = enc else {
                crypto::zeroize(&mut shared);
                self.fail(DISC_KEY_EXCHANGE_FAILED, "a bad ML-KEM key");
                return;
            };
            let mut both = Vec::from(&k_pq[..]);
            both.extend_from_slice(&shared);
            let k = crypto::sha256(&both);
            crypto::zeroize(&mut both);
            crypto::zeroize(&mut k_pq);
            let mut reply = ct;
            reply.extend_from_slice(&x_pub);
            (reply, W::default().bytes(&k).0)
        } else {
            (Vec::from(&x_pub[..]), W::default().mpint(&shared).0)
        };
        crypto::zeroize(&mut shared);
        let alg = self.algos.host_key.clone();
        let Some(key) = self.keys.iter().find(|k| k.algs().contains(&alg.as_str())).cloned() else {
            crypto::zeroize(&mut kenc);
            self.fail(DISC_KEY_EXCHANGE_FAILED, "no host key of that algorithm");
            return;
        };
        let k_s = key.blob();
        let h = exchange_hash_enc(&self.peer_ident, &self.cfg.ident, &self.theirs, &self.ours, &k_s, q_c, &q_s, &kenc);
        let sig = key.sign_with(&alg, &h);
        self.send_packet(&W::msg(MSG_KEX_ECDH_REPLY).bytes(&k_s).bytes(&q_s).bytes(&sig).0);
        self.send_newkeys(&kenc, &h);
        crypto::zeroize(&mut kenc);
    }

    fn on_ecdh_reply(&mut self, p: &[u8]) {
        let mut r = R::new(&p[1..]);
        let hybrid = self.algos.kex == KEX_MLKEM;
        let want = if hybrid { Kem::MlKem768.ct_len() + 32 } else { 32 };
        let (Some(blob), Some(q_s), Some(sig)) = (r.bytes(), r.bytes().filter(|q| q.len() == want), r.bytes()) else {
            self.fail(DISC_KEY_EXCHANGE_FAILED, "an ECDH reply that cannot be read");
            return;
        };
        let mut q = [0u8; 32];
        q.copy_from_slice(&q_s[want - 32..]);
        let Some(mut shared) = x25519::shared(&self.secret, &q) else {
            self.fail(DISC_KEY_EXCHANGE_FAILED, "a bad ECDH value");
            return;
        };
        let x_pub = x25519::public_key(&self.secret);
        crypto::zeroize(&mut self.secret);
        let (q_c, mut kenc) = if hybrid {
            let dec = mlkem::decaps(Kem::MlKem768, &self.kem_dk, &q_s[..want - 32]);
            crypto::zeroize(&mut self.kem_dk);
            self.kem_dk = Vec::new();
            let Some(mut k_pq) = dec else {
                crypto::zeroize(&mut shared);
                self.fail(DISC_KEY_EXCHANGE_FAILED, "a bad ML-KEM ciphertext");
                return;
            };
            let mut both = Vec::from(&k_pq[..]);
            both.extend_from_slice(&shared);
            let k = crypto::sha256(&both);
            crypto::zeroize(&mut both);
            crypto::zeroize(&mut k_pq);
            (core::mem::take(&mut self.kem_init), W::default().bytes(&k).0)
        } else {
            (Vec::from(&x_pub[..]), W::default().mpint(&shared).0)
        };
        crypto::zeroize(&mut shared);
        let h = exchange_hash_enc(&self.cfg.ident, &self.peer_ident, &self.ours, &self.theirs, blob, &q_c, q_s, &kenc);
        let alg = self.algos.host_key.clone();
        if !verify(&alg, blob, &h, sig) {
            self.fail(DISC_KEY_EXCHANGE_FAILED, "the host key did not sign the exchange");
            return;
        }
        // a later exchange with the key of the first needs no second verdict
        if self.host_blob == blob {
            self.send_newkeys(&kenc, &h);
            crypto::zeroize(&mut kenc);
            return;
        }
        self.host_blob = Vec::from(blob);
        self.wait_h = Vec::from(&h[..]);
        self.wait_k = kenc;
        self.kex = Kex::Verdict;
        self.events.push_back(Event::HostKey { alg, blob: Vec::from(blob) });
    }

    /// the client's answer to Event::HostKey: the exchange goes on, or the connection ends
    pub fn host_key_verdict(&mut self, ok: bool) {
        if self.kex != Kex::Verdict {
            return;
        }
        if !ok {
            self.kex = Kex::Idle;
            self.disconnect(DISC_HOST_KEY_NOT_VERIFIABLE, "host key verification failed");
            return;
        }
        let k = core::mem::take(&mut self.wait_k);
        let h = core::mem::take(&mut self.wait_h);
        self.send_newkeys(&k, &h);
        let mut k = k;
        crypto::zeroize(&mut k);
        self.pump();
    }

    /// NEWKEYS goes out and our direction changes keys; the peer's waits for its NEWKEYS
    fn send_newkeys(&mut self, k: &[u8], h: &[u8]) {
        if self.session_id.is_empty() {
            self.session_id = Vec::from(h);
        }
        let sid = self.session_id.clone();
        let a = self.algos.clone();
        let (ci, si) = (derive_key_enc(k, h, b'A', &sid, 16), derive_key_enc(k, h, b'B', &sid, 16));
        let (ce, se) = (derive_key_enc(k, h, b'C', &sid, key_len(&a.enc_cs)), derive_key_enc(k, h, b'D', &sid, key_len(&a.enc_sc)));
        let (cm, sm) = (derive_key_enc(k, h, b'E', &sid, mac_len(&a.mac_cs)), derive_key_enc(k, h, b'F', &sid, mac_len(&a.mac_sc)));
        let cs = Cipher::make_mac(&a.enc_cs, &a.mac_cs, &ce, &ci, &cm);
        let sc = Cipher::make_mac(&a.enc_sc, &a.mac_sc, &se, &si, &sm);
        let (mine, peer) = if self.role == Role::Client { (cs, sc) } else { (sc, cs) };
        let first = self.phase == Phase::Kex;
        self.send_packet(&[MSG_NEWKEYS]);
        if self.strict {
            self.seq_out = 0;
        }
        self.enc = mine;
        self.next_dec = Some(peer);
        self.kex = Kex::NewKeys;
        self.bytes_out = 0;
        self.packets_out = 0;
        // RFC 8308 2.4: the server's EXT_INFO is the next packet after its first NEWKEYS
        if first && self.role == Role::Server && self.peer_ext_info {
            let algs = SIG_ALGS.join(",");
            self.send_packet(&W::msg(MSG_EXT_INFO).u32(1).str("server-sig-algs").str(&algs).0);
        }
    }

    fn on_newkeys(&mut self) {
        if let Some(d) = self.next_dec.take() {
            self.dec = d;
        }
        self.bytes_in = 0;
        self.packets_in = 0;
        if self.strict {
            self.seq_in = 0;
        }
        self.kex = Kex::Idle;
        self.ours.clear();
        self.theirs.clear();
        if self.phase == Phase::Kex {
            self.events.push_back(Event::Encrypted);
            self.phase = Phase::Service;
            if self.role == Role::Client {
                self.send_msg(W::msg(MSG_SERVICE_REQUEST).str("ssh-userauth").0);
            }
        } else {
            self.events.push_back(Event::Rekeyed);
        }
        // in their order, each counted toward the next new keys: when one makes them due, the
        // rest waits again
        for m in core::mem::take(&mut self.held) {
            self.send_msg(m);
        }
    }

    // ------------------------------------------------------------ the service and logins

    fn on_service(&mut self, t: u8, p: &[u8]) {
        let mut r = R::new(&p[1..]);
        match (t, self.role) {
            (MSG_SERVICE_REQUEST, Role::Server) => {
                let name = String::from(r.str().unwrap_or(""));
                if name != "ssh-userauth" {
                    self.disconnect(DISC_SERVICE_NOT_AVAILABLE, "no such service");
                    return;
                }
                self.send_msg(W::msg(MSG_SERVICE_ACCEPT).str(&name).0);
                self.phase = Phase::Auth;
            }
            (MSG_SERVICE_ACCEPT, Role::Client) => {
                self.phase = Phase::Auth;
                self.events.push_back(Event::AuthReady);
            }
            _ => self.fail(DISC_PROTOCOL_ERROR, "a message before the service"),
        }
    }

    fn on_auth(&mut self, t: u8, p: &[u8]) {
        let mut r = R::new(&p[1..]);
        match (t, self.role) {
            (MSG_USERAUTH_REQUEST, Role::Server) => self.on_auth_request(p),
            (MSG_GLOBAL_REQUEST, _) => self.on_global(p),
            (MSG_USERAUTH_SUCCESS, Role::Client) => {
                self.authed = true;
                self.auth_key = None;
                self.phase = Phase::Open;
                self.events.push_back(Event::AuthSuccess);
            }
            (MSG_USERAUTH_FAILURE, Role::Client) => {
                self.auth_key = None;
                let methods = r.names().unwrap_or_default();
                let partial = r.bool().unwrap_or(false);
                self.events.push_back(Event::AuthFailure { methods, partial });
            }
            (MSG_USERAUTH_BANNER, Role::Client) => {
                self.events.push_back(Event::Banner(String::from(r.str().unwrap_or(""))));
            }
            (MSG_USERAUTH_PK_OK, Role::Client) => {
                // the server would take the key: now with a signature
                let Some(key) = self.auth_key.clone() else {
                    return;
                };
                let user = self.auth_user.clone();
                self.send_key_auth(&user, &key, true);
            }
            _ => self.unimplemented(),
        }
    }

    fn on_auth_request(&mut self, p: &[u8]) {
        let mut r = R::new(&p[1..]);
        let (Some(user), Some(service), Some(method)) = (r.str(), r.str(), r.str()) else {
            self.fail(DISC_PROTOCOL_ERROR, "a login request that cannot be read");
            return;
        };
        let (user, service, method) = (String::from(user), String::from(service), String::from(method));
        if service != "ssh-connection" {
            self.disconnect(DISC_SERVICE_NOT_AVAILABLE, "no such service");
            return;
        }
        let m = match method.as_str() {
            "none" => AuthMethod::None,
            "password" => {
                // a password change (the flag) is not offered here
                if r.bool() != Some(false) {
                    self.auth_reject();
                    return;
                }
                AuthMethod::Password(String::from(r.str().unwrap_or("")))
            }
            "publickey" => {
                let signed = r.bool().unwrap_or(false);
                let (alg, blob) = (String::from(r.str().unwrap_or("")), Vec::from(r.bytes().unwrap_or(&[])));
                // a signature algorithm we speak, for a key of its type
                if !SIG_ALGS.contains(&alg.as_str()) || !alg_fits(&alg, blob_type(&blob)) {
                    self.auth_reject();
                    return;
                }
                let valid = signed
                    && r.bytes().is_some_and(|sig| {
                        let data = W::default().bytes(&self.session_id).u8(MSG_USERAUTH_REQUEST).str(&user).str(&service).str("publickey").bool(true).str(&alg).bytes(&blob).0;
                        verify(&alg, &blob, &data, sig)
                    });
                AuthMethod::PublicKey { alg, blob, signed, valid }
            }
            _ => {
                self.auth_reject();
                return;
            }
        };
        self.events.push_back(Event::AuthRequest { user, method: m });
    }

    /// server: the login is good: channels may open
    pub fn auth_accept(&mut self) {
        if self.role == Role::Server && self.phase == Phase::Auth {
            self.send_msg(alloc::vec![MSG_USERAUTH_SUCCESS]);
            self.authed = true;
            self.phase = Phase::Open;
        }
    }
    /// server: the login failed; the client may try another
    pub fn auth_reject(&mut self) {
        if self.role == Role::Server && self.phase == Phase::Auth {
            let m = self.cfg.methods.clone();
            self.send_msg(W::msg(MSG_USERAUTH_FAILURE).str(&m).bool(false).0);
        }
    }
    /// server: the answer to a question about a key: it would be taken
    pub fn auth_pk_ok(&mut self, alg: &str, blob: &[u8]) {
        if self.role == Role::Server && self.phase == Phase::Auth {
            self.send_msg(W::msg(MSG_USERAUTH_PK_OK).str(alg).bytes(blob).0);
        }
    }
    /// server: a text for the client before a login
    pub fn banner(&mut self, text: &str) {
        if self.role == Role::Server && self.phase == Phase::Auth {
            self.send_msg(W::msg(MSG_USERAUTH_BANNER).str(text).str("").0);
        }
    }
    /// server: the methods a failed login names from now on
    pub fn set_methods(&mut self, methods: &str) {
        self.cfg.methods = String::from(methods);
    }

    /// client: a login without credentials (it asks which methods there are)
    pub fn auth_none(&mut self, user: &str) {
        self.send_msg(W::msg(MSG_USERAUTH_REQUEST).str(user).str("ssh-connection").str("none").0);
    }
    /// client: a login with a password
    pub fn auth_password(&mut self, user: &str, password: &str) {
        self.send_msg(W::msg(MSG_USERAUTH_REQUEST).str(user).str("ssh-connection").str("password").bool(false).str(password).0);
    }
    /// client: a login with a key: first the question, the signature when the server would
    /// take it
    pub fn auth_key(&mut self, user: &str, key: &KeyPair) {
        self.auth_key = Some(key.clone());
        self.auth_user = String::from(user);
        self.send_key_auth(user, key, false);
    }
    /// the algorithm a key logs in with: an RSA key rsa-sha2-512 when the server names it in
    /// server-sig-algs, else rsa-sha2-256
    fn login_alg(&self, key: &KeyPair) -> &'static str {
        key.algs().iter().copied().find(|a| self.server_sig_algs.iter().any(|s| s == a)).unwrap_or(key.alg())
    }

    fn send_key_auth(&mut self, user: &str, key: &KeyPair, sign: bool) {
        let alg = self.login_alg(key);
        let m = W::msg(MSG_USERAUTH_REQUEST).str(user).str("ssh-connection").str("publickey").bool(sign).str(alg).bytes(&key.blob());
        if sign {
            let data = W::default().bytes(&self.session_id).raw(&m.0).0;
            let sig = key.sign_with(alg, &data);
            self.send_msg(m.bytes(&sig).0);
        } else {
            self.send_msg(m.0);
        }
    }

    // ------------------------------------------------------------ channels

    fn on_global(&mut self, p: &[u8]) {
        let mut r = R::new(&p[1..]);
        r.str();
        if r.bool() == Some(true) {
            self.send_msg(alloc::vec![MSG_REQUEST_FAILURE]);
        }
    }

    fn on_conn(&mut self, t: u8, p: &[u8]) {
        let mut r = R::new(&p[1..]);
        match t {
            MSG_GLOBAL_REQUEST => self.on_global(p),
            MSG_REQUEST_SUCCESS | MSG_REQUEST_FAILURE => {}
            MSG_USERAUTH_BANNER | MSG_USERAUTH_SUCCESS => {}
            MSG_CHANNEL_OPEN => {
                let (Some(kind), Some(remote), Some(win), Some(max)) = (r.str(), r.u32(), r.u32(), r.u32()) else {
                    self.fail(DISC_PROTOCOL_ERROR, "a channel request that cannot be read");
                    return;
                };
                let kind = String::from(kind);
                // a peer that opens channels without end: refused past MAX_CHANNELS of its own,
                // open or not yet answered (reason 4, resource shortage); ours do not count
                if self.chans.values().filter(|c| c.incoming).count() >= MAX_CHANNELS {
                    self.send_msg(W::msg(MSG_CHANNEL_OPEN_FAILURE).u32(remote).u32(4).str("too many channels").str("").0);
                    return;
                }
                let target = if kind == "direct-tcpip" {
                    let (Some(h), Some(pt), Some(fh), Some(fp)) = (r.str(), r.u32(), r.str(), r.u32()) else {
                        self.fail(DISC_PROTOCOL_ERROR, "a channel request that cannot be read");
                        return;
                    };
                    Some((String::from(h), pt, String::from(fh), fp))
                } else {
                    None
                };
                let id = self.next_chan;
                self.next_chan += 1;
                let mut c = Chan::new();
                c.incoming = true;
                c.remote = remote;
                c.target = target;
                c.win_out = win as u64;
                c.max_out = max.clamp(1, CHUNK);
                self.chans.insert(id, c);
                self.events.push_back(Event::ChannelOpen { channel: id, kind });
            }
            MSG_CHANNEL_OPEN_CONFIRMATION => {
                let (Some(local), Some(remote), Some(win), Some(max)) = (r.u32(), r.u32(), r.u32(), r.u32()) else {
                    self.fail(DISC_PROTOCOL_ERROR, "a confirmation that cannot be read");
                    return;
                };
                if let Some(c) = self.chans.get_mut(&local) {
                    c.remote = remote;
                    c.win_out = win as u64;
                    c.max_out = max.clamp(1, CHUNK);
                    c.open = true;
                    self.events.push_back(Event::ChannelOpened { channel: local });
                    self.flush_chan(local);
                }
            }
            MSG_CHANNEL_OPEN_FAILURE => {
                let (Some(local), Some(reason)) = (r.u32(), r.u32()) else {
                    return;
                };
                let text = String::from(r.str().unwrap_or(""));
                self.chans.remove(&local);
                self.events.push_back(Event::ChannelRefused { channel: local, reason, text });
            }
            MSG_CHANNEL_WINDOW_ADJUST => {
                let (Some(local), Some(n)) = (r.u32(), r.u32()) else {
                    return;
                };
                if let Some(c) = self.chans.get_mut(&local) {
                    c.win_out += n as u64;
                    self.flush_chan(local);
                }
            }
            MSG_CHANNEL_DATA | MSG_CHANNEL_EXTENDED_DATA => {
                let Some(local) = r.u32() else {
                    return;
                };
                let ext = if t == MSG_CHANNEL_EXTENDED_DATA { r.u32() } else { None };
                let Some(d) = r.bytes() else {
                    return;
                };
                let n = d.len() as u32;
                // on a channel not open yet (the peer's before we took it: its window was not
                // granted yet), past the window we granted, or larger than our largest packet:
                // the peer broke the flow control (RFC 4254 5.1, 5.2), which would let it fill
                // our memory
                if self.chans.get(&local).is_some_and(|c| !c.open) {
                    self.fail(DISC_PROTOCOL_ERROR, "channel data before the channel is open");
                    return;
                }
                if n > CHUNK || self.chans.get(&local).is_some_and(|c| c.consumed as u64 + n as u64 > WINDOW as u64) {
                    self.fail(DISC_PROTOCOL_ERROR, "channel data past the window");
                    return;
                }
                let auto = self.cfg.auto_window;
                if let Some(c) = self.chans.get_mut(&local) {
                    c.consumed = c.consumed.saturating_add(n);
                    if auto {
                        c.freed = c.freed.saturating_add(n);
                    }
                    self.events.push_back(Event::Data { channel: local, ext, data: Vec::from(d) });
                    self.open_window(local);
                }
            }
            MSG_CHANNEL_EOF => {
                if let Some(local) = r.u32() {
                    self.events.push_back(Event::Eof { channel: local });
                }
            }
            MSG_CHANNEL_CLOSE => {
                let Some(local) = r.u32() else {
                    return;
                };
                if let Some(c) = self.chans.get_mut(&local) {
                    c.close_got = true;
                    c.close_want = true;
                    c.pending.clear();
                    self.flush_chan(local);
                }
            }
            MSG_CHANNEL_REQUEST => self.on_chan_request(&mut r),
            MSG_CHANNEL_SUCCESS | MSG_CHANNEL_FAILURE => {
                if let Some(local) = r.u32() {
                    self.events.push_back(Event::ChannelReply { channel: local, ok: t == MSG_CHANNEL_SUCCESS });
                }
            }
            _ => self.unimplemented(),
        }
    }

    fn on_chan_request(&mut self, r: &mut R) {
        let (Some(local), Some(name), Some(want)) = (r.u32(), r.str(), r.bool()) else {
            self.fail(DISC_PROTOCOL_ERROR, "a channel request that cannot be read");
            return;
        };
        let request = match name {
            "pty-req" => {
                let term = String::from(r.str().unwrap_or(""));
                let (cols, rows) = (r.u32().unwrap_or(80), r.u32().unwrap_or(24));
                Request::Pty { term, cols, rows }
            }
            "shell" => Request::Shell,
            "exec" => Request::Exec(String::from(r.str().unwrap_or(""))),
            "env" => Request::Env { name: String::from(r.str().unwrap_or("")), value: String::from(r.str().unwrap_or("")) },
            "window-change" => Request::WindowChange { cols: r.u32().unwrap_or(80), rows: r.u32().unwrap_or(24) },
            "exit-status" => Request::ExitStatus(r.u32().unwrap_or(0)),
            "exit-signal" => Request::ExitSignal(String::from(r.str().unwrap_or(""))),
            // a signal without its name (RFC 4254 6.9 asks for one): refused, no event
            "signal" => match r.str() {
                Some(sig) if !sig.is_empty() => Request::Signal(String::from(sig)),
                _ => {
                    if want {
                        self.reply(local, false);
                    }
                    return;
                }
            },
            other => Request::Other(String::from(other)),
        };
        self.events.push_back(Event::ChannelRequest { channel: local, request, want_reply: want });
    }

    /// the peer's window on a channel opens by what the embedder took, once that is half of it
    fn open_window(&mut self, id: u32) {
        let Some(c) = self.chans.get_mut(&id) else { return };
        if c.freed >= WINDOW / 2 && !c.close_sent {
            let (remote, n) = (c.remote, c.freed);
            c.consumed -= n;
            c.freed = 0;
            self.send_msg(W::msg(MSG_CHANNEL_WINDOW_ADJUST).u32(remote).u32(n).0);
        }
    }

    /// with auto_window false: the embedder took n bytes of a channel's data, the peer may send
    /// that much more (at most what it sent)
    pub fn consumed(&mut self, id: u32, n: usize) {
        if let Some(c) = self.chans.get_mut(&id) {
            c.freed = c.freed.saturating_add(n.min(u32::MAX as usize) as u32).min(c.consumed);
        }
        self.open_window(id);
    }

    /// what the window allows goes out, then EOF and CLOSE when they are due
    fn flush_chan(&mut self, id: u32) {
        let mut msgs = Vec::new();
        let mut gone = false;
        if let Some(c) = self.chans.get_mut(&id) {
            if !c.open && !c.close_got {
                return;
            }
            while !c.pending.is_empty() && c.win_out > 0 {
                let n = c.pending.len().min(c.win_out as usize).min(c.max_out as usize);
                let part: Vec<u8> = c.pending.drain(..n).collect();
                c.win_out -= n as u64;
                msgs.push(W::msg(MSG_CHANNEL_DATA).u32(c.remote).bytes(&part).0);
            }
            if c.pending.is_empty() {
                if c.eof_want && !c.eof_sent && !c.close_got {
                    c.eof_sent = true;
                    msgs.push(W::msg(MSG_CHANNEL_EOF).u32(c.remote).0);
                }
                if c.close_want && !c.close_sent {
                    c.close_sent = true;
                    msgs.push(W::msg(MSG_CHANNEL_CLOSE).u32(c.remote).0);
                }
            }
            gone = c.close_sent && c.close_got;
        }
        for m in msgs {
            self.send_msg(m);
        }
        if gone {
            self.chans.remove(&id);
            self.events.push_back(Event::Closed { channel: id });
        }
    }

    /// client: asks for a session channel -> its id (Event::ChannelOpened or ChannelRefused)
    pub fn open_session(&mut self) -> u32 {
        let id = self.next_chan;
        self.next_chan += 1;
        self.chans.insert(id, Chan::new());
        self.send_msg(W::msg(MSG_CHANNEL_OPEN).str("session").u32(id).u32(WINDOW).u32(CHUNK).0);
        id
    }
    /// client: asks for a TCP connection from the server to host:port (direct-tcpip, RFC 4254
    /// 7.2; from: the address the connection came from on this side) -> its id
    pub fn open_direct_tcpip(&mut self, host: &str, port: u32, from_host: &str, from_port: u32) -> u32 {
        let id = self.next_chan;
        self.next_chan += 1;
        self.chans.insert(id, Chan::new());
        self.send_msg(W::msg(MSG_CHANNEL_OPEN).str("direct-tcpip").u32(id).u32(WINDOW).u32(CHUNK).str(host).u32(port).str(from_host).u32(from_port).0);
        id
    }
    /// server: where a direct-tcpip channel the peer asked for wants to connect: (host, port,
    /// from host, from port)
    pub fn channel_target(&self, id: u32) -> Option<(&str, u32, &str, u32)> {
        self.chans.get(&id).and_then(|c| c.target.as_ref()).map(|(h, p, fh, fp)| (h.as_str(), *p, fh.as_str(), *fp))
    }
    /// takes a channel the peer asked for
    pub fn accept_channel(&mut self, id: u32) {
        let Some(c) = self.chans.get_mut(&id) else {
            return;
        };
        c.open = true;
        let remote = c.remote;
        self.send_msg(W::msg(MSG_CHANNEL_OPEN_CONFIRMATION).u32(remote).u32(id).u32(WINDOW).u32(CHUNK).0);
    }
    /// refuses a channel the peer asked for (reason 1: administratively prohibited, 3: unknown
    /// channel type)
    pub fn refuse_channel(&mut self, id: u32, reason: u32, text: &str) {
        let Some(c) = self.chans.remove(&id) else {
            return;
        };
        self.send_msg(W::msg(MSG_CHANNEL_OPEN_FAILURE).u32(c.remote).u32(reason).str(text).str("").0);
    }
    /// sends a channel request
    pub fn request(&mut self, id: u32, req: &Request, want_reply: bool) {
        let Some(remote) = self.chans.get(&id).map(|c| c.remote) else {
            return;
        };
        let m = W::msg(MSG_CHANNEL_REQUEST).u32(remote);
        let m = match req {
            Request::Pty { term, cols, rows } => m.str("pty-req").bool(want_reply).str(term).u32(*cols).u32(*rows).u32(0).u32(0).bytes(&[0]),
            Request::Shell => m.str("shell").bool(want_reply),
            Request::Exec(c) => m.str("exec").bool(want_reply).str(c),
            Request::Env { name, value } => m.str("env").bool(want_reply).str(name).str(value),
            Request::WindowChange { cols, rows } => m.str("window-change").bool(false).u32(*cols).u32(*rows).u32(0).u32(0),
            Request::ExitStatus(n) => m.str("exit-status").bool(false).u32(*n),
            Request::ExitSignal(s) => m.str("exit-signal").bool(false).str(s).bool(false).str("").str(""),
            Request::Signal(s) => m.str("signal").bool(false).str(s),
            Request::Other(n) => m.str(n).bool(want_reply),
        };
        self.send_msg(m.0);
    }
    /// answers a request with want_reply
    pub fn reply(&mut self, id: u32, ok: bool) {
        let Some(remote) = self.chans.get(&id).map(|c| c.remote) else {
            return;
        };
        self.send_msg(W::msg(if ok { MSG_CHANNEL_SUCCESS } else { MSG_CHANNEL_FAILURE }).u32(remote).0);
    }
    /// data on a channel (what its window does not take waits); dropped where channel_sends says no
    pub fn send(&mut self, id: u32, data: &[u8]) {
        if !self.channel_sends(id) {
            return;
        }
        if let Some(c) = self.chans.get_mut(&id) {
            c.pending.extend_from_slice(data);
            self.flush_chan(id);
        }
    }
    /// stderr data on a channel, as much as the window and one packet take now -> the bytes that
    /// went.  Unlike send's data, the rest does not wait: nothing goes while send's data waits
    /// or the channel is not open (or ends, or the connection is over); the embedder sends the rest later or drops it
    pub fn send_ext(&mut self, id: u32, code: u32, data: &[u8]) -> usize {
        if !self.channel_sends(id) {
            return 0;
        }
        let Some(c) = self.chans.get_mut(&id) else {
            return 0;
        };
        if !c.pending.is_empty() || !c.open {
            return 0;
        }
        let n = data.len().min(c.win_out as usize).min(c.max_out as usize);
        if n == 0 {
            return 0;
        }
        c.win_out -= n as u64;
        let remote = c.remote;
        self.send_msg(W::msg(MSG_CHANNEL_EXTENDED_DATA).u32(remote).u32(code).bytes(&data[..n]).0);
        n
    }
    /// no more data from us on this channel
    pub fn eof(&mut self, id: u32) {
        if let Some(c) = self.chans.get_mut(&id) {
            c.eof_want = true;
            self.flush_chan(id);
        }
    }
    /// closes the channel when what waits went out
    pub fn close(&mut self, id: u32) {
        if let Some(c) = self.chans.get_mut(&id) {
            c.close_want = true;
            self.flush_chan(id);
        }
    }
    /// the channel is still there
    pub fn channel_open(&self, id: u32) -> bool {
        self.chans.contains_key(&id)
    }
    /// send takes data on it: there, and neither its end nor its close asked for, nor the connection over
    /// (send drops it then)
    pub fn channel_sends(&self, id: u32) -> bool {
        self.phase != Phase::Dead && self.chans.get(&id).is_some_and(|c| !c.eof_want && !c.close_want)
    }
    /// bytes that wait for a channel's window
    pub fn channel_pending(&self, id: u32) -> usize {
        self.chans.get(&id).map_or(0, |c| c.pending.len())
    }
}

// ---------------------------------------------------------------- for dissectors

/// what is in a TCP segment of an SSH connection
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// an identification line (without its line end)
    Ident { at: usize, len: usize, line: String },
    /// a packet in the clear; `len` its bytes here (fewer than 4 + packet_length when it goes on
    /// in the next segment)
    Packet { at: usize, len: usize, packet_length: u32, padding: u8, code: u8 },
    /// bytes that are no packet in the clear: encrypted, or the rest of a packet
    Opaque { at: usize, len: usize },
}

/// a segment's parts.  A packet in the clear has a length that fits, a padding of at least 4
/// and a known message number; what does not look like one is opaque (an encrypted length
/// looks like one only by rare chance)
pub fn dissect(b: &[u8]) -> Vec<Part> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < b.len() {
        let rest = &b[at..];
        if rest.starts_with(b"SSH-") {
            let end = rest.iter().position(|&c| c == b'\n').map_or(rest.len(), |e| e + 1);
            let line = String::from_utf8_lossy(&rest[..end]).trim_end().into();
            out.push(Part::Ident { at, len: end, line });
            at += end;
            continue;
        }
        if rest.len() >= 6 {
            let plen = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]);
            let (pad, code) = (rest[4], rest[5]);
            let known = msg_name(code) != "unknown message";
            if (2..=MAX_PACKET as u32).contains(&plen) && pad >= 4 && (pad as u32 + 1) < plen && (plen + 4) % 8 == 0 && known {
                let n = (plen as usize + 4).min(rest.len());
                out.push(Part::Packet { at, len: n, packet_length: plen, padding: pad, code });
                at += n;
                continue;
            }
        }
        out.push(Part::Opaque { at, len: rest.len() });
        break;
    }
    out
}
