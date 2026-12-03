// pkcs12 -- PKCS #12 files (.p12, .pfx; RFC 7292): a private key with its certificate and chain,
// as CAs hand out certificates for signing documents and as systems export them
//
//   let p = pkcs12::parse(&bytes, "password")?;    // Pkcs12 { key, cert, chain, name, authenticated }
//   let bytes = pkcs12::build(&key, &cert, &chain, "password", Some("name"), &mut rand)?;
//
// Read: the integrity MAC (HMAC with the key of RFC 7292's Appendix B over SHA-1, SHA-256,
// SHA-384 or SHA-512, or PBMAC1 of RFC 9579), the authenticated safe of plain and encrypted
// contents, shrouded and plain key bags and X.509 certificate bags.  Encryption: PBES2 (RFC 8018)
// with PBKDF2 (HMAC-SHA-1, -224, -256, -384, -512) and AES-128, -192 or -256 in CBC.  The key and
// its certificate are paired by localKeyId, else by the public key.  The old schemes of PKCS #12
// itself (3DES, RC2: `openssl pkcs12 -legacy`, older Windows exports) are refused with an error
// that says so; `openssl pkcs12 -in old.p12 -legacy -nodes | openssl pkcs12 -export -out new.p12`
// converts such a file.  At most 2 000 000 iterations are taken, 8 000 000 for all the key
// derivations of a file together (a file asking for more would keep a program busy): the
// MAC's first, then what its encrypted contents ask, all counted before the first of them is
// derived, then the shrouded keys'; 16 MiB, 256 bags, 4 private keys (the first with a
// certificate is taken; a kind not supported is passed over).  A file without a
// MAC is read, and says so (`authenticated` false): nothing protects its certificates then.
//
// Written: the key in a shrouded key bag (PBES2: PBKDF2-HMAC-SHA-256, AES-256-CBC), the
// certificates in plain bags, localKeyId the SHA-1 of the certificate, the MAC HMAC-SHA-256;
// DEFAULT_ITERATIONS for both (build_with takes others).  OpenSSL 3, Windows from 10 1709 and
// Python's cryptography read it.  Passwords: UTF-8 for PBES2 and PBMAC1, the BMPString
// (UTF-16BE with two zero bytes) for the MAC of Appendix B.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crypto::aes::Aes;
use crypto::{Hash, Sha1, Sha224, Sha256, Sha384, Sha512};

use crate::der::{self, Der};
use crate::{Cert, PrivateKey};

const OID_DATA: &[u64] = &[1, 2, 840, 113549, 1, 7, 1];
const OID_ENCRYPTED_DATA: &[u64] = &[1, 2, 840, 113549, 1, 7, 6];
const OID_KEY_BAG: &[u64] = &[1, 2, 840, 113549, 1, 12, 10, 1, 1];
const OID_SHROUDED_KEY_BAG: &[u64] = &[1, 2, 840, 113549, 1, 12, 10, 1, 2];
const OID_CERT_BAG: &[u64] = &[1, 2, 840, 113549, 1, 12, 10, 1, 3];
const OID_SAFE_CONTENTS_BAG: &[u64] = &[1, 2, 840, 113549, 1, 12, 10, 1, 6];
const OID_X509_CERT: &[u64] = &[1, 2, 840, 113549, 1, 9, 22, 1];
const OID_FRIENDLY_NAME: &[u64] = &[1, 2, 840, 113549, 1, 9, 20];
const OID_LOCAL_KEY_ID: &[u64] = &[1, 2, 840, 113549, 1, 9, 21];
const OID_PBES2: &[u64] = &[1, 2, 840, 113549, 1, 5, 13];
const OID_PBKDF2: &[u64] = &[1, 2, 840, 113549, 1, 5, 12];
const OID_PBMAC1: &[u64] = &[1, 2, 840, 113549, 1, 5, 14];
/// pkcs-12PbeIds: pbeWithSHAAnd128BitRC4 .. pbewithSHAAnd40BitRC2-CBC (the legacy schemes)
const OID_PKCS12_PBE: &[u64] = &[1, 2, 840, 113549, 1, 12, 1];
const OID_HMAC_SHA1: &[u64] = &[1, 2, 840, 113549, 2, 7];
const OID_HMAC_SHA224: &[u64] = &[1, 2, 840, 113549, 2, 8];
const OID_HMAC_SHA256: &[u64] = &[1, 2, 840, 113549, 2, 9];
const OID_HMAC_SHA384: &[u64] = &[1, 2, 840, 113549, 2, 10];
const OID_HMAC_SHA512: &[u64] = &[1, 2, 840, 113549, 2, 11];
const OID_AES128_CBC: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 1, 2];
const OID_AES192_CBC: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 1, 22];
const OID_AES256_CBC: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 1, 42];
const OID_SHA1: &[u64] = &[1, 3, 14, 3, 2, 26];
const OID_SHA224: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 2, 4];
const OID_SHA256: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 2, 1];
const OID_SHA384: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 2, 2];
const OID_SHA512: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 2, 3];

/// iterations of build()
pub const DEFAULT_ITERATIONS: u32 = 100_000;
/// the most a file may ask for
pub const MAX_ITERATIONS: u64 = 2_000_000;
const MAX_BAGS: usize = 256;

/// what a PKCS #12 file holds: the private key, its certificate, the other certificates (the
/// chain, as the file lists them), the key's friendly name
#[derive(Clone, Debug)]
pub struct Pkcs12 {
    pub key: PrivateKey,
    pub cert: Cert,
    pub chain: Vec<Cert>,
    pub name: Option<String>,
    /// the file had a MAC and it matched: false for a file without one (openssl -nomac),
    /// whose unencrypted parts (the certificates) anyone may have changed
    pub authenticated: bool,
}

/// the private keys a file may hold (each a PBKDF2 to decrypt)
const MAX_KEYS: usize = 4;

/// the hashes of PBKDF2's PRF, of the MAC and of Appendix B's key
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum H {
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
}

fn hmac_of(o: &[u8]) -> Option<H> {
    [(OID_HMAC_SHA1, H::Sha1), (OID_HMAC_SHA224, H::Sha224), (OID_HMAC_SHA256, H::Sha256), (OID_HMAC_SHA384, H::Sha384), (OID_HMAC_SHA512, H::Sha512)].into_iter().find(|(a, _)| crate::oid_is(o, a)).map(|(_, h)| h)
}

fn digest_of(o: &[u8]) -> Option<H> {
    [(OID_SHA1, H::Sha1), (OID_SHA224, H::Sha224), (OID_SHA256, H::Sha256), (OID_SHA384, H::Sha384), (OID_SHA512, H::Sha512)].into_iter().find(|(a, _)| crate::oid_is(o, a)).map(|(_, h)| h)
}

fn hmac(h: H, key: &[u8], data: &[u8]) -> Vec<u8> {
    fn mac<X: Hash>(key: &[u8], data: &[u8]) -> Vec<u8> {
        let mut m = crypto::Hmac::<X>::new(key);
        m.update(data);
        let mut out = vec![0u8; X::OUT];
        m.finish_into(&mut out);
        out
    }
    match h {
        H::Sha1 => mac::<Sha1>(key, data),
        H::Sha224 => mac::<Sha224>(key, data),
        H::Sha256 => mac::<Sha256>(key, data),
        H::Sha384 => mac::<Sha384>(key, data),
        H::Sha512 => mac::<Sha512>(key, data),
    }
}

fn pbkdf2(h: H, pw: &[u8], salt: &[u8], iterations: u32, out: &mut [u8]) {
    match h {
        H::Sha1 => crypto::pbkdf2::<Sha1>(pw, salt, iterations, out),
        H::Sha224 => crypto::pbkdf2::<Sha224>(pw, salt, iterations, out),
        H::Sha256 => crypto::pbkdf2::<Sha256>(pw, salt, iterations, out),
        H::Sha384 => crypto::pbkdf2::<Sha384>(pw, salt, iterations, out),
        H::Sha512 => crypto::pbkdf2::<Sha512>(pw, salt, iterations, out),
    }
}

/// RFC 7292 Appendix B.2: `n` bytes of key material of purpose `id` (3: the MAC key)
fn kdf(h: H, id: u8, pw: &[u8], salt: &[u8], iterations: u32, n: usize) -> Vec<u8> {
    fn run<X: Hash>(id: u8, pw: &[u8], salt: &[u8], iterations: u32, n: usize) -> Vec<u8> {
        let (u, v) = (X::OUT, X::BLOCK);
        let fill = |s: &[u8]| -> Vec<u8> {
            if s.is_empty() {
                return Vec::new();
            }
            let len = v * s.len().div_ceil(v);
            s.iter().cycle().take(len).copied().collect()
        };
        let d = vec![id; v];
        let mut i: Vec<u8> = fill(salt);
        i.extend(fill(pw));
        let mut out = Vec::with_capacity(n + u);
        while out.len() < n {
            let mut a = vec![0u8; u];
            let mut x = X::new();
            x.update(&d);
            x.update(&i);
            x.finish_into(&mut a);
            for _ in 1..iterations {
                let mut x = X::new();
                x.update(&a);
                x.finish_into(&mut a);
            }
            out.extend_from_slice(&a);
            if out.len() >= n {
                break;
            }
            // I_j = (I_j + B + 1) mod 2^(8v), B = A repeated to v bytes
            let b: Vec<u8> = a.iter().cycle().take(v).copied().collect();
            for chunk in i.chunks_mut(v) {
                let mut carry = 1u16;
                for k in (0..v).rev() {
                    let s = chunk[k] as u16 + b[k] as u16 + carry;
                    chunk[k] = s as u8;
                    carry = s >> 8;
                }
            }
        }
        out.truncate(n);
        out
    }
    match h {
        H::Sha1 => run::<Sha1>(id, pw, salt, iterations, n),
        H::Sha224 => run::<Sha224>(id, pw, salt, iterations, n),
        H::Sha256 => run::<Sha256>(id, pw, salt, iterations, n),
        H::Sha384 => run::<Sha384>(id, pw, salt, iterations, n),
        H::Sha512 => run::<Sha512>(id, pw, salt, iterations, n),
    }
}

fn out_len(h: H) -> usize {
    match h {
        H::Sha1 => 20,
        H::Sha224 => 28,
        H::Sha256 => 32,
        H::Sha384 => 48,
        H::Sha512 => 64,
    }
}

/// a password as a BMPString with its terminator (Appendix B.1)
fn bmp(password: &str) -> Vec<u8> {
    let mut b: Vec<u8> = password.encode_utf16().flat_map(u16::to_be_bytes).collect();
    b.extend_from_slice(&[0, 0]);
    b
}

fn iterations(i: u64) -> Result<u32, String> {
    if i == 0 || i > MAX_ITERATIONS {
        return Err(alloc::format!("{i} iterations (at most {MAX_ITERATIONS} are taken)"));
    }
    Ok(i as u32)
}

/// AES-CBC with PKCS #7 padding
fn cbc_decrypt(key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let aes = Aes::new(key)?;
    if data.is_empty() || data.len() % 16 != 0 || iv.len() != 16 {
        return None;
    }
    let mut prev: [u8; 16] = iv.try_into().ok()?;
    let mut out = Vec::with_capacity(data.len());
    for block in data.chunks_exact(16) {
        let mut b: [u8; 16] = block.try_into().ok()?;
        aes.decrypt(&mut b);
        for k in 0..16 {
            b[k] ^= prev[k];
        }
        prev = block.try_into().ok()?;
        out.extend_from_slice(&b);
    }
    let p = *out.last()? as usize;
    if !(1..=16).contains(&p) || out[out.len() - p..].iter().any(|&c| c as usize != p) {
        return None;
    }
    out.truncate(out.len() - p);
    Some(out)
}

fn cbc_encrypt(key: &[u8], iv: &[u8; 16], data: &[u8]) -> Option<Vec<u8>> {
    let aes = Aes::new(key)?;
    let pad = 16 - data.len() % 16;
    let mut buf = data.to_vec();
    buf.resize(data.len() + pad, pad as u8);
    let mut prev = *iv;
    for block in buf.chunks_exact_mut(16) {
        for k in 0..16 {
            prev[k] ^= block[k];
        }
        aes.encrypt(&mut prev);
        block.copy_from_slice(&prev);
    }
    Some(buf)
}

const LEGACY: &str = "the old encryption of PKCS #12 (3DES or RC2, openssl pkcs12 -legacy): convert the file with `openssl pkcs12 -in old.p12 -legacy -nodes | openssl pkcs12 -export -out new.p12`";

/// what one file's key derivations may ask for together (iterations of PBKDF2 and of the MAC's
/// key): many encrypted contents of MAX_ITERATIONS each would keep a program busy
const MAX_WORK: u64 = 4 * MAX_ITERATIONS;

/// `iterations` taken from what is `left` of MAX_WORK
fn spend(left: &mut u64, iterations: u32) -> Result<(), String> {
    if iterations as u64 > *left {
        return Err(alloc::format!("more than {MAX_WORK} iterations of key derivation in all"));
    }
    *left -= iterations as u64;
    Ok(())
}

/// PBES2's parameters: PBKDF2's salt, iterations and PRF, AES-CBC's key length and IV
struct Pbes2<'a> {
    salt: &'a [u8],
    iter: u32,
    prf: H,
    key_len: usize,
    iv: &'a [u8],
}

impl Pbes2<'_> {
    /// decrypt with the password, its PBKDF2 taken from what is `left` of MAX_WORK
    fn decrypt(&self, data: &[u8], password: &str, left: &mut u64) -> Result<Vec<u8>, String> {
        spend(left, self.iter)?;
        let mut key = vec![0u8; self.key_len];
        pbkdf2(self.prf, password.as_bytes(), self.salt, self.iter, &mut key);
        cbc_decrypt(&key, self.iv, data).ok_or_else(|| String::from("the password is wrong (or the file damaged)"))
    }
}

/// the PBES2 parameters of an AlgorithmIdentifier's content
fn pbes2(alg: &[u8]) -> Result<Pbes2<'_>, String> {
    let mut a = Der::new(alg);
    let o = a.read(der::OID).ok_or("a damaged encryption algorithm")?;
    if o.starts_with(&der::oid_bytes(OID_PKCS12_PBE)) {
        return Err(String::from(LEGACY));
    }
    if !crate::oid_is(o, OID_PBES2) {
        return Err(String::from("an encryption scheme other than PBES2"));
    }
    let damaged = || String::from("damaged PBES2 parameters");
    let mut p = a.seq().ok_or_else(damaged)?;
    let mut kdf_alg = p.seq().ok_or_else(damaged)?;
    if !crate::oid_is(kdf_alg.read(der::OID).ok_or_else(damaged)?, OID_PBKDF2) {
        return Err(String::from("a key derivation other than PBKDF2"));
    }
    let mut kp = kdf_alg.seq().ok_or_else(damaged)?;
    let salt = kp.read(der::OCTET_STRING).ok_or("a PBKDF2 salt that is not given")?;
    let iter = iterations(kp.u64().ok_or_else(damaged)?)?;
    let key_len = if kp.peek_tag() == Some(der::INTEGER) { Some(kp.u64().ok_or_else(damaged)?) } else { None };
    let prf = match kp.optional(der::SEQUENCE) {
        Some(prf) => hmac_of(Der::new(prf).read(der::OID).ok_or_else(damaged)?).ok_or("a PBKDF2 PRF not supported")?,
        None => H::Sha1,
    };
    let mut enc = p.seq().ok_or_else(damaged)?;
    let eo = enc.read(der::OID).ok_or_else(damaged)?;
    let len = if crate::oid_is(eo, OID_AES128_CBC) {
        16
    } else if crate::oid_is(eo, OID_AES192_CBC) {
        24
    } else if crate::oid_is(eo, OID_AES256_CBC) {
        32
    } else {
        return Err(String::from("an encryption other than AES-CBC"));
    };
    if key_len.is_some_and(|k| k != len as u64) {
        return Err(damaged());
    }
    let iv = enc.read(der::OCTET_STRING).ok_or_else(damaged)?;
    Ok(Pbes2 { salt, iter, prf, key_len: len, iv })
}

/// the MAC of the authenticated safe checked (its key's derivation taken from what is `left`
/// of MAX_WORK)
fn check_mac(mac: &[u8], auth_safe: &[u8], password: &str, left: &mut u64) -> Result<(), String> {
    let damaged = || String::from("a damaged MAC");
    let mut m = Der::new(mac);
    let mut digest_info = m.seq().ok_or_else(damaged)?;
    let mut alg = digest_info.seq().ok_or_else(damaged)?;
    let ao = alg.read(der::OID).ok_or_else(damaged)?;
    let expect = digest_info.read(der::OCTET_STRING).ok_or_else(damaged)?;
    let salt = m.read(der::OCTET_STRING).ok_or_else(damaged)?;
    let outer = if m.peek_tag() == Some(der::INTEGER) { m.u64().ok_or_else(damaged)? } else { 1 };
    if !m.is_empty() {
        return Err(damaged());
    }
    let got_ok = |got: &[u8]| got.len() == expect.len() && crypto::ct_eq(got, expect);
    if crate::oid_is(ao, OID_PBMAC1) {
        // RFC 9579: PBKDF2 gives the key, the scheme says the HMAC; MacData's salt and count
        // are not used (nor is the count's limit asked of them)
        let mut p = alg.seq().ok_or_else(damaged)?;
        let mut kdf_alg = p.seq().ok_or_else(damaged)?;
        if !crate::oid_is(kdf_alg.read(der::OID).ok_or_else(damaged)?, OID_PBKDF2) {
            return Err(damaged());
        }
        let mut kp = kdf_alg.seq().ok_or_else(damaged)?;
        let salt = kp.read(der::OCTET_STRING).ok_or_else(damaged)?;
        let it = iterations(kp.u64().ok_or_else(damaged)?)?;
        let key_len = kp.u64().ok_or("PBMAC1 without a key length")?;
        if key_len == 0 || key_len > 64 {
            return Err(damaged());
        }
        let key_len = key_len as usize;
        let prf = match kp.optional(der::SEQUENCE) {
            Some(prf) => hmac_of(Der::new(prf).read(der::OID).ok_or_else(damaged)?).ok_or("a PBKDF2 PRF not supported")?,
            None => H::Sha1,
        };
        let scheme = hmac_of(Der::new(p.read(der::SEQUENCE).ok_or_else(damaged)?).read(der::OID).ok_or_else(damaged)?).ok_or("a MAC not supported")?;
        spend(left, it)?;
        let mut key = vec![0u8; key_len];
        pbkdf2(prf, password.as_bytes(), salt, it, &mut key);
        return if got_ok(&hmac(scheme, &key, auth_safe)) { Ok(()) } else { Err(String::from("the password is wrong (the MAC does not match)")) };
    }
    let h = digest_of(ao).ok_or("a MAC digest not supported")?;
    let iter = iterations(outer)?;
    // the empty password: two zero bytes, or none (programs differ)
    let mut tries = vec![bmp(password)];
    if password.is_empty() {
        tries.push(Vec::new());
    }
    for pw in tries {
        spend(left, iter)?;
        let key = kdf(h, 3, &pw, salt, iter, out_len(h));
        if got_ok(&hmac(h, &key, auth_safe)) {
            return Ok(());
        }
    }
    Err(String::from("the password is wrong (the MAC does not match)"))
}

/// a bag: its type, value, localKeyId, friendlyName
struct Bag<'a> {
    kind: &'a [u8],
    value: &'a [u8],
    key_id: Option<Vec<u8>>,
    name: Option<String>,
}

/// the bags of a SafeContents; `count`: the bags read so far in all of them (a safeContentsBag
/// counts too), at most MAX_BAGS
fn bags<'a>(contents: &'a [u8], out: &mut Vec<Bag<'a>>, depth: u32, count: &mut usize) -> Result<(), String> {
    let damaged = || String::from("a damaged SafeContents");
    let mut list = Der::new(contents).seq().ok_or_else(damaged)?;
    while !list.is_empty() {
        if *count >= MAX_BAGS {
            return Err(String::from("more than 256 bags"));
        }
        *count += 1;
        let mut bag = list.seq().ok_or_else(damaged)?;
        let kind = bag.read(der::OID).ok_or_else(damaged)?;
        let value = bag.read(0xa0).ok_or_else(damaged)?;
        let (mut key_id, mut name) = (None, None);
        if let Some(attrs) = bag.optional(der::SET) {
            let mut a = Der::new(attrs);
            while !a.is_empty() {
                let mut attr = a.seq().ok_or_else(damaged)?;
                let o = attr.read(der::OID).ok_or_else(damaged)?;
                let mut vals = Der::new(attr.read(der::SET).ok_or_else(damaged)?);
                if crate::oid_is(o, OID_LOCAL_KEY_ID) {
                    key_id = vals.read(der::OCTET_STRING).map(<[u8]>::to_vec);
                } else if crate::oid_is(o, OID_FRIENDLY_NAME) {
                    name = vals.read(0x1e).map(|b| {
                        let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                        String::from_utf16_lossy(&units)
                    });
                }
            }
        }
        if crate::oid_is(kind, OID_SAFE_CONTENTS_BAG) {
            if depth > 4 {
                return Err(damaged());
            }
            bags(value, out, depth + 1, count)?;
            continue;
        }
        out.push(Bag { kind, value, key_id, name });
    }
    Ok(())
}

/// the key, its certificate and the others of a PKCS #12 file, opened with `password`
pub fn parse(b: &[u8], password: &str) -> Result<Pkcs12, String> {
    let (d, used) = crate::cms::normalize(b).ok_or("not a PKCS #12 file")?;
    if used != b.len() {
        return Err(String::from("not a PKCS #12 file (bytes after it)"));
    }
    let damaged = || String::from("a damaged PKCS #12 file");
    let mut top = Der::new(&d);
    let mut pfx = top.seq().ok_or("not a PKCS #12 file")?;
    if pfx.u64() != Some(3) {
        return Err(String::from("not a PKCS #12 file of version 3"));
    }
    let mut ci = pfx.seq().ok_or_else(damaged)?;
    if !crate::oid_is(ci.read(der::OID).ok_or_else(damaged)?, OID_DATA) {
        return Err(String::from("a PKCS #12 file signed with a public key (not supported)"));
    }
    let auth_safe = Der::new(ci.read(0xa0).ok_or_else(damaged)?).read(der::OCTET_STRING).ok_or_else(damaged)?;
    // MacData's content: DigestInfo, salt, iterations; anything else there is damage, not a
    // file without a MAC
    let authenticated = !pfx.is_empty();
    let mut left = MAX_WORK;
    if authenticated {
        let mac = pfx.read(der::SEQUENCE).ok_or_else(damaged)?;
        if !pfx.is_empty() || !top.is_empty() {
            return Err(damaged());
        }
        check_mac(mac, auth_safe, password, &mut left)?;
    }
    // BER inside the OCTET STRINGs too (RFC 7292 allows it): made DER once the MAC is checked
    let der_of = |b: &[u8]| -> Result<Vec<u8>, String> {
        match crate::cms::normalize(b) {
            Some((d, used)) if used == b.len() => Ok(d),
            _ => Err(damaged()),
        }
    };
    let auth_safe = der_of(auth_safe)?;
    // the contents: plain, or encrypted with the password.  What the encrypted ones ask of
    // PBKDF2 is counted against MAX_WORK before any key is derived
    let mut contents: Vec<(Option<Pbes2<'_>>, Vec<u8>)> = Vec::new();
    let mut asked = 0u64;
    let mut list = Der::new(&auth_safe).seq().ok_or_else(damaged)?;
    while !list.is_empty() {
        let mut ci = list.seq().ok_or_else(damaged)?;
        let t = ci.read(der::OID).ok_or_else(damaged)?;
        let inner = ci.read(0xa0).ok_or_else(damaged)?;
        if crate::oid_is(t, OID_DATA) {
            contents.push((None, der_of(Der::new(inner).read(der::OCTET_STRING).ok_or_else(damaged)?)?));
        } else if crate::oid_is(t, OID_ENCRYPTED_DATA) {
            let mut ed = Der::new(inner).seq().ok_or_else(damaged)?;
            ed.u64().ok_or_else(damaged)?;
            let mut eci = ed.seq().ok_or_else(damaged)?;
            eci.read(der::OID).ok_or_else(damaged)?;
            let alg = eci.read(der::SEQUENCE).ok_or_else(damaged)?;
            // [0] IMPLICIT OCTET STRING: primitive, or constructed of pieces (BER)
            let data: Vec<u8> = match eci.peek_tag() {
                Some(0x80) => eci.read(0x80).ok_or_else(damaged)?.to_vec(),
                Some(0xa0) => {
                    let mut pieces = Der::new(eci.read(0xa0).ok_or_else(damaged)?);
                    let mut all = Vec::new();
                    while !pieces.is_empty() {
                        all.extend_from_slice(pieces.read(der::OCTET_STRING).ok_or_else(damaged)?);
                    }
                    all
                }
                _ => return Err(damaged()),
            };
            let p = pbes2(alg)?;
            asked += p.iter as u64;
            if asked > left {
                return Err(alloc::format!("more than {MAX_WORK} iterations of key derivation in all"));
            }
            contents.push((Some(p), data));
        } else {
            return Err(String::from("a PKCS #12 content other than data and encrypted data"));
        }
        if contents.len() > MAX_BAGS {
            return Err(damaged());
        }
    }
    let mut plain: Vec<Vec<u8>> = Vec::new();
    for (p, data) in contents {
        plain.push(match p {
            Some(p) => der_of(&p.decrypt(&data, password, &mut left)?)?,
            None => data,
        });
    }
    let mut all = Vec::new();
    let mut count = 0;
    for p in &plain {
        bags(p, &mut all, 0, &mut count)?;
    }
    // the keys (a kind not supported passed over; at most MAX_KEYS, each costs its PBKDF2),
    // then the certificates
    let mut keys: Vec<(PrivateKey, Option<Vec<u8>>, Option<String>)> = Vec::new();
    let mut key_bags = 0;
    let mut certs: Vec<(Cert, Option<Vec<u8>>, Option<String>)> = Vec::new();
    for bag in &all {
        let shrouded = crate::oid_is(bag.kind, OID_SHROUDED_KEY_BAG);
        if shrouded || crate::oid_is(bag.kind, OID_KEY_BAG) {
            key_bags += 1;
            if key_bags > MAX_KEYS {
                return Err(String::from("more than 4 private keys in the file"));
            }
            let pk = if shrouded {
                let mut epki = Der::new(bag.value).seq().ok_or_else(damaged)?;
                let alg = epki.read(der::SEQUENCE).ok_or_else(damaged)?;
                let data = epki.read(der::OCTET_STRING).ok_or_else(damaged)?;
                pbes2(alg)?.decrypt(data, password, &mut left)?
            } else {
                Der::new(bag.value).read_raw(der::SEQUENCE).ok_or_else(damaged)?.to_vec()
            };
            if let Some(k) = PrivateKey::from_der(&pk) {
                keys.push((k, bag.key_id.clone(), bag.name.clone()));
            }
        } else if crate::oid_is(bag.kind, OID_CERT_BAG) {
            let mut cb = Der::new(bag.value).seq().ok_or_else(damaged)?;
            if !crate::oid_is(cb.read(der::OID).ok_or_else(damaged)?, OID_X509_CERT) {
                continue;
            }
            let der = Der::new(cb.read(0xa0).ok_or_else(damaged)?).read(der::OCTET_STRING).ok_or_else(damaged)?;
            let cert = Cert::parse(der).ok_or("a certificate that does not parse")?;
            certs.push((cert, bag.key_id.clone(), bag.name.clone()));
        }
    }
    if keys.is_empty() {
        return Err(String::from(if key_bags > 0 { "a private key of a kind not supported" } else { "no private key in the file" }));
    }
    // the first key that has a certificate: one of its localKeyId first, else any of its
    // public key
    let found = keys.iter().enumerate().find_map(|(k, (key, key_id, _))| {
        let public = key.public_key();
        certs
            .iter()
            .position(|(c, id, _)| key_id.is_some() && id == key_id && c.key == public)
            .or_else(|| certs.iter().position(|(c, _, _)| c.key == public))
            .map(|i| (k, i))
    });
    let (k, i) = found.ok_or("no certificate of a private key in the file")?;
    let (key, _, key_name) = keys.swap_remove(k);
    let (cert, _, cert_name) = certs.remove(i);
    Ok(Pkcs12 { key, cert, chain: certs.into_iter().map(|c| c.0).collect(), name: key_name.or(cert_name), authenticated })
}

fn attr(oid: &[u64], value: &[u8]) -> Vec<u8> {
    der::seq(&[&der::oid(oid), &der::set(&[value])])
}

/// a key with its certificate and chain as a PKCS #12 file, DEFAULT_ITERATIONS
pub fn build(key: &PrivateKey, cert: &Cert, chain: &[Cert], password: &str, name: Option<&str>, random: &mut dyn FnMut(&mut [u8])) -> Option<Vec<u8>> {
    build_with(key, cert, chain, password, name, DEFAULT_ITERATIONS, random)
}

/// build with this many iterations (of PBKDF2 and of the MAC's key); None as well for a chain
/// of more than MAX_BAGS - 2 certificates (parse takes no more bags) and a file of 16 MiB or
/// more (DER's lengths here have three bytes)
pub fn build_with(key: &PrivateKey, cert: &Cert, chain: &[Cert], password: &str, name: Option<&str>, iterations: u32, random: &mut dyn FnMut(&mut [u8])) -> Option<Vec<u8>> {
    if key.public_key() != cert.key || iterations == 0 || iterations as u64 > MAX_ITERATIONS || chain.len() > MAX_BAGS - 2 {
        return None;
    }
    // what goes in, roughly: past 16 MiB nothing is built (the check at the end is exact)
    let input = cert.der.len() + chain.iter().map(|c| c.der.len()).sum::<usize>() + name.map_or(0, |n| 2 * n.len());
    if input >= 1 << 24 {
        return None;
    }
    let local_id = attr(OID_LOCAL_KEY_ID, &der::octets(&crypto::sha1(&cert.der)));
    let friendly = name.map(|n| attr(OID_FRIENDLY_NAME, &der::tlv(0x1e, &n.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>())));
    let mut attrs: Vec<&[u8]> = vec![&local_id];
    if let Some(f) = &friendly {
        attrs.push(f);
    }
    // the key: PBES2 (PBKDF2-HMAC-SHA-256, AES-256-CBC)
    let mut salt = [0u8; 16];
    random(&mut salt);
    let mut iv = [0u8; 16];
    random(&mut iv);
    let mut k = [0u8; 32];
    pbkdf2(H::Sha256, password.as_bytes(), &salt, iterations, &mut k);
    let enc = cbc_encrypt(&k, &iv, &key.to_pkcs8()?)?;
    let prf = der::seq(&[&der::oid(OID_HMAC_SHA256), &[der::NULL, 0]]);
    let kdf_params = der::seq(&[&der::octets(&salt), &der::small_int(iterations as u64), &prf]);
    let pbes2 = der::seq(&[&der::oid(OID_PBES2), &der::seq(&[&der::seq(&[&der::oid(OID_PBKDF2), &kdf_params]), &der::seq(&[&der::oid(OID_AES256_CBC), &der::octets(&iv)])])]);
    let epki = der::seq(&[&pbes2, &der::octets(&enc)]);
    let key_bag = der::seq(&[&der::oid(OID_SHROUDED_KEY_BAG), &der::explicit(0, &epki), &der::set(&attrs)]);
    // the certificates, the key's first
    let cert_bag = |c: &Cert, with: bool| -> Vec<u8> {
        let v = der::seq(&[&der::oid(OID_X509_CERT), &der::explicit(0, &der::octets(&c.der))]);
        let mut parts: Vec<Vec<u8>> = vec![der::oid(OID_CERT_BAG), der::explicit(0, &v)];
        if with {
            parts.push(der::set(&attrs));
        }
        let refs: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
        der::seq(&refs)
    };
    let mut cert_bags = vec![cert_bag(cert, true)];
    cert_bags.extend(chain.iter().map(|c| cert_bag(c, false)));
    let cert_refs: Vec<&[u8]> = cert_bags.iter().map(Vec::as_slice).collect();
    let data_ci = |content: &[u8]| der::seq(&[&der::oid(OID_DATA), &der::explicit(0, &der::octets(content))]);
    let auth_safe = der::seq(&[&data_ci(&der::seq(&[&key_bag])), &data_ci(&der::seq(&cert_refs))]);
    // the MAC: HMAC-SHA-256, the key of Appendix B
    let mut mac_salt = [0u8; 16];
    random(&mut mac_salt);
    let mac_key = kdf(H::Sha256, 3, &bmp(password), &mac_salt, iterations, 32);
    let mac = hmac(H::Sha256, &mac_key, &auth_safe);
    let mac_data = der::seq(&[&der::seq(&[&der::seq(&[&der::oid(OID_SHA256), &[der::NULL, 0]]), &der::octets(&mac)]), &der::octets(&mac_salt), &der::small_int(iterations as u64)]);
    // every element lies in this one: under 16 MiB, none had its length cut by der::tlv
    let parts = [der::small_int(3), data_ci(&auth_safe), mac_data];
    if parts.iter().map(Vec::len).sum::<usize>() >= 1 << 24 {
        return None;
    }
    Some(der::seq(&[&parts[0], &parts[1], &parts[2]]))
}
