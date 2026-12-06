// crypto -- QUIC's packet protection (RFC 9001 5): the Initial secrets of version 1, the packet
// keys and header protection keys of a TLS secret (AES-128-GCM, AES-256-GCM, ChaCha20-Poly1305),
// the next secret of a key update, the integrity tag of a Retry

use alloc::vec::Vec;

use ::crypto::aes::Aes;
use ::crypto::gcm::AesGcm;
use ::crypto::HashAlg;

pub const TLS_AES_128_GCM_SHA256: u16 = 0x1301;
pub const TLS_AES_256_GCM_SHA384: u16 = 0x1302;
pub const TLS_CHACHA20_POLY1305_SHA256: u16 = 0x1303;

/// the salt of version 1's Initial secrets (RFC 9001 5.2)
const INITIAL_SALT: [u8; 20] = [0x38, 0x76, 0x2c, 0xf7, 0xf5, 0x59, 0x34, 0xb3, 0x4d, 0x17, 0x9a, 0xe6, 0xa4, 0xc8, 0x0c, 0xad, 0xcc, 0xbb, 0x7f, 0x0a];
/// the key and nonce of version 1's Retry integrity tag (RFC 9001 5.8)
const RETRY_KEY: [u8; 16] = [0xbe, 0x0c, 0x69, 0x0b, 0x9f, 0x66, 0x57, 0x5a, 0x1d, 0x76, 0x6b, 0x54, 0xe3, 0x68, 0xc8, 0x4e];
const RETRY_NONCE: [u8; 12] = [0x46, 0x15, 0x99, 0xd3, 0x5d, 0x63, 0x2b, 0xf2, 0x23, 0x98, 0x25, 0xbb];

/// the packets one key may protect (RFC 9001 6.6): AES-GCM's confidentiality limit; a key update
/// comes before it
pub const CONFIDENTIALITY_LIMIT: u64 = 1 << 23;

/// the packets one key of `suite` may protect (RFC 9001 6.6): AES-GCM's 2^23; ChaCha20-Poly1305's
/// is past the packets there can be (2^62), so none
pub fn confidentiality_limit(suite: u16) -> u64 {
    if suite == TLS_CHACHA20_POLY1305_SHA256 {
        u64::MAX
    } else {
        CONFIDENTIALITY_LIMIT
    }
}

/// the hash of a suite (None: not one of QUIC's)
pub fn hash_of(suite: u16) -> Option<HashAlg> {
    match suite {
        TLS_AES_128_GCM_SHA256 | TLS_CHACHA20_POLY1305_SHA256 => Some(HashAlg::Sha256),
        TLS_AES_256_GCM_SHA384 => Some(HashAlg::Sha384),
        _ => None,
    }
}

/// the packets that fail to open before a key is given up (RFC 9001 6.6): AES-GCM 2^52,
/// ChaCha20-Poly1305 2^36
pub fn integrity_limit(suite: u16) -> u64 {
    if suite == TLS_CHACHA20_POLY1305_SHA256 { 1 << 36 } else { 1 << 52 }
}

/// HKDF-Expand-Label(secret, label, "", out.len()) of TLS 1.3 (RFC 8446 7.1) -> false: a length
/// past HKDF's or the label's limit (nothing derived)
pub fn expand_label(h: HashAlg, secret: &[u8], label: &str, out: &mut [u8]) -> bool {
    // HKDF gives at most 255 blocks of the hash (RFC 5869 2.3), the label at most 255 bytes
    // with "tls13 " (RFC 8446 7.1): past either, nothing is derived (out zeroed) and false
    if out.len() > 255 * h.len() || label.len() > 255 - 6 {
        out.fill(0);
        return false;
    }
    let mut info = Vec::with_capacity(10 + label.len());
    info.extend_from_slice(&(out.len() as u16).to_be_bytes());
    info.push(6 + label.len() as u8);
    info.extend_from_slice(b"tls13 ");
    info.extend_from_slice(label.as_bytes());
    info.push(0);
    let mut t: Vec<u8> = Vec::new();
    for (i, part) in out.chunks_mut(h.len()).enumerate() {
        let mut m = core::mem::take(&mut t);
        m.extend_from_slice(&info);
        m.push(i as u8 + 1);
        t = h.hmac(secret, &m);
        ::crypto::zeroize(&mut m);
        part.copy_from_slice(&t[..part.len()]);
    }
    ::crypto::zeroize(&mut t);
    true
}

/// the client's and the server's Initial secrets of a Destination Connection ID (RFC 9001 5.2)
pub fn initial_secrets(dcid: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let h = HashAlg::Sha256;
    let mut initial = h.hmac(&INITIAL_SALT, dcid);
    let mut c = alloc::vec![0u8; 32];
    let mut s = alloc::vec![0u8; 32];
    expand_label(h, &initial, "client in", &mut c);
    expand_label(h, &initial, "server in", &mut s);
    ::crypto::zeroize(&mut initial);
    (c, s)
}

/// the secret after a key update (RFC 9001 6.1): "quic ku"
pub fn next_secret(suite: u16, secret: &[u8]) -> Vec<u8> {
    let h = hash_of(suite).unwrap_or(HashAlg::Sha256);
    let mut out = alloc::vec![0u8; h.len()];
    expand_label(h, secret, "quic ku", &mut out);
    out
}

#[derive(Clone)]
enum Aead {
    Gcm(AesGcm),
    ChaCha([u8; 32]),
}

/// the AEAD key and IV of a secret (RFC 9001 5.1, 5.3)
#[derive(Clone)]
pub struct PacketKey {
    aead: Aead,
    iv: [u8; 12],
    pub suite: u16,
}

impl Drop for PacketKey {
    fn drop(&mut self) {
        ::crypto::zeroize(&mut self.iv);
        if let Aead::ChaCha(k) = &mut self.aead {
            ::crypto::zeroize(k);
        }
    }
}

impl PacketKey {
    /// "quic key" and "quic iv" of the secret (None: a suite QUIC does not use)
    pub fn new(suite: u16, secret: &[u8]) -> Option<PacketKey> {
        let h = hash_of(suite)?;
        let mut iv = [0u8; 12];
        expand_label(h, secret, "quic iv", &mut iv);
        let aead = match suite {
            TLS_CHACHA20_POLY1305_SHA256 => {
                let mut k = [0u8; 32];
                expand_label(h, secret, "quic key", &mut k);
                Aead::ChaCha(k)
            }
            _ => {
                let mut k = alloc::vec![0u8; if suite == TLS_AES_256_GCM_SHA384 { 32 } else { 16 }];
                expand_label(h, secret, "quic key", &mut k);
                let g = AesGcm::new(&k);
                ::crypto::zeroize(&mut k);
                Aead::Gcm(g?)
            }
        };
        Some(PacketKey { aead, iv, suite })
    }

    fn nonce(&self, pn: u64) -> [u8; 12] {
        let mut n = self.iv;
        for (a, b) in n[4..].iter_mut().zip(pn.to_be_bytes()) {
            *a ^= b;
        }
        n
    }

    /// encrypts `data` in place, with the header as the associated data -> the tag
    pub fn seal(&self, pn: u64, header: &[u8], data: &mut [u8]) -> [u8; 16] {
        let n = self.nonce(pn);
        match &self.aead {
            Aead::Gcm(g) => g.seal_in_place(&n, header, data),
            Aead::ChaCha(k) => ::crypto::aead::seal_in_place(k, &n, header, data),
        }
    }

    /// checks the tag and decrypts in place (false: data untouched)
    pub fn open(&self, pn: u64, header: &[u8], data: &mut [u8], tag: &[u8; 16]) -> bool {
        let n = self.nonce(pn);
        match &self.aead {
            Aead::Gcm(g) => g.open_in_place(&n, header, data, tag),
            Aead::ChaCha(k) => ::crypto::aead::open_in_place(k, &n, header, data, tag),
        }
    }
}

/// the header protection key of a secret (RFC 9001 5.4): "quic hp"; it stays across key updates
#[derive(Clone)]
pub enum HeaderKey {
    Aes(Aes),
    ChaCha([u8; 32]),
}

impl Drop for HeaderKey {
    fn drop(&mut self) {
        if let HeaderKey::ChaCha(k) = self {
            ::crypto::zeroize(k);
        }
    }
}

impl HeaderKey {
    pub fn new(suite: u16, secret: &[u8]) -> Option<HeaderKey> {
        let h = hash_of(suite)?;
        match suite {
            TLS_CHACHA20_POLY1305_SHA256 => {
                let mut k = [0u8; 32];
                expand_label(h, secret, "quic hp", &mut k);
                Some(HeaderKey::ChaCha(k))
            }
            _ => {
                let mut k = alloc::vec![0u8; if suite == TLS_AES_256_GCM_SHA384 { 32 } else { 16 }];
                expand_label(h, secret, "quic hp", &mut k);
                let a = Aes::new(&k);
                ::crypto::zeroize(&mut k);
                Some(HeaderKey::Aes(a?))
            }
        }
    }

    /// the 5 bytes of mask of a 16-byte sample (RFC 9001 5.4.3, 5.4.4)
    pub fn mask(&self, sample: &[u8; 16]) -> [u8; 5] {
        match self {
            HeaderKey::Aes(a) => {
                let mut b = *sample;
                a.encrypt(&mut b);
                [b[0], b[1], b[2], b[3], b[4]]
            }
            HeaderKey::ChaCha(k) => {
                let ctr = u32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]);
                let mut n = [0u8; 12];
                n.copy_from_slice(&sample[4..]);
                let b = ::crypto::chacha::block(k, ctr, &n);
                [b[0], b[1], b[2], b[3], b[4]]
            }
        }
    }
}

/// the packet and header keys of a secret
pub struct Keys {
    pub packet: PacketKey,
    pub header: HeaderKey,
}

impl Keys {
    pub fn new(suite: u16, secret: &[u8]) -> Option<Keys> {
        Some(Keys { packet: PacketKey::new(suite, secret)?, header: HeaderKey::new(suite, secret)? })
    }

    /// the Initial keys of a Destination Connection ID: (client's, server's)
    pub fn initial(dcid: &[u8]) -> (Keys, Keys) {
        let (mut c, mut s) = initial_secrets(dcid);
        let k = |x: &[u8]| Keys::new(TLS_AES_128_GCM_SHA256, x).expect("AES-128-GCM keys");
        let r = (k(&c), k(&s));
        ::crypto::zeroize(&mut c);
        ::crypto::zeroize(&mut s);
        r
    }
}

/// the integrity tag of a Retry (RFC 9001 5.8): AES-128-GCM over the pseudo-packet (the client's
/// original Destination Connection ID, then the Retry without its tag)
pub fn retry_tag(odcid: &[u8], retry: &[u8]) -> [u8; 16] {
    let mut pseudo = Vec::with_capacity(1 + odcid.len() + retry.len());
    pseudo.push(odcid.len() as u8);
    pseudo.extend_from_slice(odcid);
    pseudo.extend_from_slice(retry);
    let g = AesGcm::new(&RETRY_KEY).expect("AES-128 key");
    g.seal_in_place(&RETRY_NONCE, &pseudo, &mut [])
}
