// The standard security handler (ISO 32000-1, 7.6.3; ISO 32000-2, 7.6.4): RC4 with 40 to 128
// bit keys (revisions 2 to 4), AES-128 through crypt filters (revision 4, AESV2), AES-256
// (revision 6 of PDF 2.0, and revision 5 of Adobe's extension level 3).  The password is tried
// as the owner password, then as the user password (so one that is both opens as the owner);
// the empty password opens what most files with only permissions set.  Passwords of revisions 5
// and 6 are UTF-8, its first 127 bytes (SASLprep is not applied: passwords with characters it
// changes need the form it gives), older ones PDFDocEncoding, as qpdf and Acrobat convert them
// (characters it does not have become "?"; "€" is 0xA0, a no-break space has no code), their first
// 32 bytes.
//
// An incremental update (pdf::edit) encrypts what it adds with the document's key: RC4 as it
// is, AES-CBC with PKCS#7 padding behind an IV that a hash of the key, the object and the data
// gives (the same update always gives the same bytes; equal data in one object is all it shows).
// create() makes the handler of a file being written (pdf::Encryption, encrypt.rs): revision 6
// (Algorithms 8 to 10 of ISO 32000-2: /U, /UE, /O, /OE, /Perms over a random file key) or
// revision 4 with AESV2 (Algorithms 3 and 5: /O and /U, the key from the user password).

use super::object::{Dict, Name, Object, Ref};
use super::Error;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use crypto::aes::Aes;

const PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08, 0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53,
    0x69, 0x7A,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    None,
    Rc4,
    Aes128,
    Aes256,
}

pub(crate) struct Crypt {
    key: Vec<u8>,
    strings: Method,
    streams: Method,
    files: Method,
    filters: BTreeMap<Name, Method>,
    pub encrypt_metadata: bool,
    /// the /P permissions, and whether the owner password opened the file
    pub permissions: u32,
    pub owner: bool,
    pub revision: u8,
}

fn rc4(key: &[u8], data: &mut [u8]) {
    if key.is_empty() {
        return;
    }
    let mut s: [u8; 256] = core::array::from_fn(|i| i as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    for b in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[i as usize]);
        s.swap(i as usize, j as usize);
        *b ^= s[s[i as usize].wrapping_add(s[j as usize]) as usize];
    }
}

fn aes_cbc_decrypt(key: &[u8], iv: &[u8; 16], data: &mut [u8]) -> Option<()> {
    let aes = Aes::new(key)?;
    let mut prev = *iv;
    for block in data.chunks_exact_mut(16) {
        let mut b: [u8; 16] = block.try_into().ok()?;
        let save = b;
        aes.decrypt(&mut b);
        for k in 0..16 {
            block[k] = b[k] ^ prev[k];
        }
        prev = save;
    }
    Some(())
}

fn aes_cbc_encrypt(aes: &Aes, iv: &[u8], data: &mut [u8]) {
    let mut prev: [u8; 16] = iv.try_into().unwrap_or([0; 16]);
    for block in data.chunks_exact_mut(16) {
        for k in 0..16 {
            prev[k] ^= block[k];
        }
        aes.encrypt(&mut prev);
        block.copy_from_slice(&prev);
    }
}

/// encrypt with AES-CBC and PKCS#7 padding, the IV in front (from a hash of the key, the
/// object and the data)
fn aes_seal(key: &[u8], r: Ref, data: &[u8]) -> Vec<u8> {
    let Some(aes) = Aes::new(key) else { return data.to_vec() };
    let mut h = crypto::Sha256::new();
    h.update(key);
    h.update(&r.num.to_le_bytes());
    h.update(&r.generation.to_le_bytes());
    h.update(data);
    let iv = h.finalize();
    let pad = 16 - data.len() % 16;
    let mut body = Vec::with_capacity(16 + data.len() + pad);
    body.extend_from_slice(&iv[..16]);
    body.extend_from_slice(data);
    body.resize(16 + data.len() + pad, pad as u8);
    let (head, rest) = body.split_at_mut(16);
    aes_cbc_encrypt(&aes, head, rest);
    body
}

/// decrypt with AES-CBC, the IV in front, PKCS#7 padding removed when it is valid
fn aes_open(key: &[u8], data: &[u8]) -> Vec<u8> {
    if data.len() < 16 {
        return Vec::new();
    }
    let iv: [u8; 16] = data[..16].try_into().unwrap_or([0; 16]);
    let mut out = data[16..16 + (data.len() - 16) / 16 * 16].to_vec();
    if aes_cbc_decrypt(key, &iv, &mut out).is_none() {
        return Vec::new();
    }
    if let Some(&p) = out.last() {
        let p = p as usize;
        if (1..=16).contains(&p) && p <= out.len() && out[out.len() - p..].iter().all(|&c| c as usize == p) {
            out.truncate(out.len() - p);
        }
    }
    out
}

fn bytes(d: &Dict, k: &str) -> Vec<u8> {
    d.get(k).and_then(Object::as_bytes).map(<[u8]>::to_vec).unwrap_or_default()
}

/// ISO 32000-2 Algorithm 2.B: the hash of revision 6 (revision 5: one SHA-256)
fn hash6(pw: &[u8], salt: &[u8], udata: &[u8], r: u8) -> [u8; 32] {
    let mut first = Vec::with_capacity(pw.len() + salt.len() + udata.len());
    first.extend_from_slice(pw);
    first.extend_from_slice(salt);
    first.extend_from_slice(udata);
    let mut k: Vec<u8> = crypto::sha256(&first).to_vec();
    if r == 6 {
        let mut round = 0u32;
        loop {
            let unit = pw.len() + k.len() + udata.len();
            let mut e = Vec::with_capacity(unit * 64);
            for _ in 0..64 {
                e.extend_from_slice(pw);
                e.extend_from_slice(&k);
                e.extend_from_slice(udata);
            }
            let Some(aes) = Aes::new(&k[..16]) else { break };
            aes_cbc_encrypt(&aes, &k[16..32], &mut e);
            let n = e[..16].iter().map(|&c| c as u32).sum::<u32>() % 3;
            k = match n {
                0 => crypto::sha256(&e).to_vec(),
                1 => crypto::sha384(&e).to_vec(),
                _ => crypto::sha512(&e).to_vec(),
            };
            round += 1;
            if round >= 64 && (*e.last().unwrap_or(&0) as u32) <= round - 32 {
                break;
            }
        }
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&k[..32]);
    out
}

fn method_of(cf: Option<&Dict>) -> Method {
    match cf.and_then(|d| d.name("CFM")) {
        Some(b"V2") => Method::Rc4,
        Some(b"AESV2") => Method::Aes128,
        Some(b"AESV3") => Method::Aes256,
        _ => Method::None,
    }
}

/// the key of revisions 2 to 4 for a user password (Algorithm 2)
fn key_r4(pw: &[u8], o: &[u8], p: u32, id0: &[u8], r: u8, n: usize, meta: bool) -> Vec<u8> {
    let mut m = crypto::Md5::new();
    let mut padded = [0u8; 32];
    let l = pw.len().min(32);
    padded[..l].copy_from_slice(&pw[..l]);
    padded[l..].copy_from_slice(&PAD[..32 - l]);
    m.update(&padded);
    m.update(&o[..o.len().min(32)]);
    m.update(&p.to_le_bytes());
    m.update(id0);
    if r >= 4 && !meta {
        m.update(&[0xFF; 4]);
    }
    let mut h = m.finalize();
    if r >= 3 {
        for _ in 0..50 {
            h = crypto::md5(&h[..n]);
        }
    }
    h[..n].to_vec()
}

/// Algorithms 4 and 5: does `key` give /U
fn user_ok(key: &[u8], u: &[u8], id0: &[u8], r: u8) -> bool {
    if r == 2 {
        let mut x = PAD;
        rc4(key, &mut x);
        return u.len() >= 32 && x[..] == u[..32];
    }
    let mut x = crypto::md5_parts(&[&PAD[..], id0]);
    rc4(key, &mut x);
    for i in 1..=19u8 {
        let k: Vec<u8> = key.iter().map(|&c| c ^ i).collect();
        rc4(&k, &mut x);
    }
    u.len() >= 16 && x[..] == u[..16]
}

/// a password of revisions 5 and 6: its UTF-8 bytes, the first 127 (ISO 32000-2, 7.6.4.3.3:
/// cut at the byte, also inside a character, as qpdf and Acrobat do)
fn utf8_password(password: &str) -> &[u8] {
    &password.as_bytes()[..password.len().min(127)]
}

/// a password of revisions 2 to 4 padded to 32 bytes (Algorithm 2, step a)
fn padded(pw: &[u8]) -> [u8; 32] {
    let mut p = [0u8; 32];
    let l = pw.len().min(32);
    p[..l].copy_from_slice(&pw[..l]);
    p[l..].copy_from_slice(&PAD[..32 - l]);
    p
}

/// the PDFDocEncoding code of a character (ISO 32000-1, Annex D.2), None when it has none
fn pdfdoc_code(c: char) -> Option<u8> {
    let u = c as u32;
    (0..256usize).find(|&i| super::tables::PDFDOC[i] as u32 == u && (u != 0 || i == 0)).map(|i| i as u8)
}

/// a password of revisions 2 to 4 in PDFDocEncoding (what open() takes), None when a character
/// has no code there
fn pdfdoc(s: &str) -> Option<Vec<u8>> {
    s.chars().map(pdfdoc_code).collect()
}

/// 32 bytes encrypted with AES-256-CBC under `key`, a zero IV and no padding (/UE, /OE)
fn wrap32(key: &[u8; 32], data: &[u8; 32]) -> Vec<u8> {
    let mut out = data.to_vec();
    if let Some(aes) = Aes::new(key) {
        aes_cbc_encrypt(&aes, &[0; 16], &mut out);
    }
    out
}

impl Crypt {
    /// a new standard security handler for `e` (writing): its key and its /Encrypt dictionary.
    /// `seed` gives the key and the salts (encrypt.rs), `id0` is the file's first /ID string
    pub(crate) fn create(e: &crate::Encryption, seed: &[u8; 32], id0: &[u8]) -> Result<(Crypt, Dict), Error> {
        use crate::encrypt::derive;
        let p = e.permissions.p();
        let meta = e.encrypt_metadata;
        let mut d = Dict::new();
        d.insert("Filter", Object::name("Standard"));
        let mut cf = Dict::new();
        cf.insert("AuthEvent", Object::name("DocOpen"));
        let (key, method) = match e.cipher {
            crate::Cipher::Aes256 => {
                let (u_pw, o_pw) = (utf8_password(&e.user), utf8_password(&e.owner));
                // two passwords the cut makes one: the user's would open as the owner's
                if u_pw == o_pw && e.user != e.owner {
                    return Err(Error::Invalid("user and owner passwords that differ only after their first 127 bytes"));
                }
                let salts = derive(seed, b"salts");
                let key = derive(seed, b"file key");
                let mut u = hash6(u_pw, &salts[0..8], &[], 6).to_vec();
                u.extend_from_slice(&salts[0..16]);
                let ue = wrap32(&hash6(u_pw, &salts[8..16], &[], 6), &key);
                let mut o = hash6(o_pw, &salts[16..24], &u, 6).to_vec();
                o.extend_from_slice(&salts[16..32]);
                let oe = wrap32(&hash6(o_pw, &salts[24..32], &u, 6), &key);
                // Algorithm 10: /P, four 0xFF, T or F for EncryptMetadata, "adb", four random bytes
                let mut perms = [0u8; 16];
                perms[..4].copy_from_slice(&p.to_le_bytes());
                perms[4..8].copy_from_slice(&[0xFF; 4]);
                perms[8] = if meta { b'T' } else { b'F' };
                perms[9..12].copy_from_slice(b"adb");
                perms[12..].copy_from_slice(&derive(seed, b"perms")[..4]);
                Aes::new(&key).ok_or(Error::Invalid("the encryption key"))?.encrypt(&mut perms);
                d.insert("V", Object::Int(5));
                d.insert("R", Object::Int(6));
                d.insert("Length", Object::Int(256));
                d.insert("O", Object::String(o));
                d.insert("U", Object::String(u));
                d.insert("OE", Object::String(oe));
                d.insert("UE", Object::String(ue));
                d.insert("Perms", Object::String(perms.to_vec()));
                cf.insert("CFM", Object::name("AESV3"));
                cf.insert("Length", Object::Int(32));
                (key.to_vec(), Method::Aes256)
            }
            crate::Cipher::Aes128 => {
                let user = pdfdoc(&e.user).ok_or(Error::Invalid("an AES-128 password with characters PDFDocEncoding does not have"))?;
                let owner = pdfdoc(&e.owner).ok_or(Error::Invalid("an AES-128 password with characters PDFDocEncoding does not have"))?;
                // only the first 32 bytes count: two passwords that share them are one
                if padded(&user) == padded(&owner) && e.user != e.owner {
                    return Err(Error::Invalid("user and owner passwords that differ only after their first 32 bytes (AES-128)"));
                }
                // Algorithm 3: /O from the owner password
                let mut h = crypto::md5(&padded(&owner));
                for _ in 0..50 {
                    h = crypto::md5(&h);
                }
                let mut o = padded(&user).to_vec();
                for i in 0..=19u8 {
                    let k: Vec<u8> = h.iter().map(|&c| c ^ i).collect();
                    rc4(&k, &mut o);
                }
                let key = key_r4(&user, &o, p, id0, 4, 16, meta);
                // Algorithm 5: /U, then 16 bytes of padding
                let mut u = crypto::md5_parts(&[&PAD[..], id0]).to_vec();
                for i in 0..=19u8 {
                    let k: Vec<u8> = key.iter().map(|&c| c ^ i).collect();
                    rc4(&k, &mut u);
                }
                u.extend_from_slice(&derive(seed, b"u padding")[..16]);
                d.insert("V", Object::Int(4));
                d.insert("R", Object::Int(4));
                d.insert("Length", Object::Int(128));
                d.insert("O", Object::String(o));
                d.insert("U", Object::String(u));
                cf.insert("CFM", Object::name("AESV2"));
                cf.insert("Length", Object::Int(16));
                (key, Method::Aes128)
            }
        };
        let mut cfs = Dict::new();
        cfs.insert("StdCF", Object::Dict(cf));
        d.insert("CF", Object::Dict(cfs));
        d.insert("StmF", Object::name("StdCF"));
        d.insert("StrF", Object::name("StdCF"));
        d.insert("P", Object::Int(p as i32 as i64));
        if !meta {
            d.insert("EncryptMetadata", Object::Bool(false));
        }
        let mut filters = BTreeMap::new();
        filters.insert(Name(b"StdCF".to_vec()), method);
        let revision = if method == Method::Aes256 { 6 } else { 4 };
        Ok((Crypt { key, strings: method, streams: method, files: method, filters, encrypt_metadata: meta, permissions: p, owner: true, revision }, d))
    }

    /// the handler of an /Encrypt dictionary (references resolved), with the first /ID string
    pub fn open(enc: &Dict, id0: &[u8], password: &str) -> Result<Crypt, Error> {
        if !enc.is("Filter", "Standard") {
            return Err(Error::Unsupported("a security handler other than the standard one"));
        }
        let v = enc.int("V").unwrap_or(0);
        let r = enc.int("R").unwrap_or(2).clamp(0, 255) as u8;
        let p = enc.int("P").unwrap_or(-1) as u32;
        let meta = enc.get("EncryptMetadata").and_then(Object::as_bool).unwrap_or(true);
        let (o, u) = (bytes(enc, "O"), bytes(enc, "U"));
        let cfs = enc.get("CF").and_then(Object::as_dict);
        let named = |k: &str| -> Method {
            match enc.name(k) {
                Some(b"Identity") => Method::None,
                Some(n) => method_of(cfs.and_then(|c| c.get_bytes(n)).and_then(Object::as_dict)),
                None => Method::None,
            }
        };
        let (strings, streams, files) = match v {
            1 | 2 => (Method::Rc4, Method::Rc4, Method::Rc4),
            4 | 5 => {
                let s = named("StmF");
                let f = if enc.contains("EFF") { named("EFF") } else { s };
                (named("StrF"), s, f)
            }
            _ => return Err(Error::Unsupported("this encryption version")),
        };
        let mut filters = BTreeMap::new();
        if let Some(c) = cfs {
            for (k, d) in c.iter() {
                filters.insert(k.clone(), method_of(d.as_dict()));
            }
        }
        let mut c = Crypt { key: Vec::new(), strings, streams, files, filters, encrypt_metadata: meta, permissions: p, owner: false, revision: r };
        if r >= 5 {
            let pw = utf8_password(password);
            let (oe, ue) = (bytes(enc, "OE"), bytes(enc, "UE"));
            if o.len() < 48 || u.len() < 48 || oe.len() < 32 || ue.len() < 32 {
                return Err(Error::Damaged("the encryption dictionary"));
            }
            let file_key = |h: [u8; 32], wrapped: &[u8]| -> Vec<u8> {
                let mut k = wrapped[..32].to_vec();
                let _ = aes_cbc_decrypt(&h, &[0; 16], &mut k);
                k
            };
            // the owner first: a password that is both is the owner's
            if hash6(pw, &o[32..40], &u[..48], r) == o[..32] {
                c.key = file_key(hash6(pw, &o[40..48], &u[..48], r), &oe);
                c.owner = true;
            } else if hash6(pw, &u[32..40], &[], r) == u[..32] {
                c.key = file_key(hash6(pw, &u[40..48], &[], r), &ue);
            } else {
                return Err(Error::Password);
            }
            return Ok(c);
        }
        // revisions 2 to 4: PDFDocEncoding, Latin-1 as far as it goes
        let pw: Vec<u8> = password.chars().map(|ch| pdfdoc_code(ch).unwrap_or(b'?')).collect();
        let n = if r == 2 { 5 } else {
            let mut bits = enc.int("Length").unwrap_or(40);
            if v == 4 {
                if let Some(l) = cfs.and_then(|c| c.get("StdCF")).and_then(Object::as_dict).and_then(|d| d.int("Length")) {
                    bits = if l <= 32 { l * 8 } else { l };
                } else {
                    bits = 128;
                }
            }
            (bits / 8).clamp(5, 16) as usize
        };
        if o.len() < 32 {
            return Err(Error::Damaged("the encryption dictionary"));
        }
        // Algorithm 7 first: the owner password gives the user password (a password that is both
        // is the owner's), then the password as the user's
        let mut h = crypto::md5(&padded(&pw));
        if r >= 3 {
            for _ in 0..50 {
                h = crypto::md5(&h[..n]);
            }
        }
        let okey = &h[..n];
        let mut user = o[..32].to_vec();
        if r == 2 {
            rc4(okey, &mut user);
        } else {
            for i in (0..=19u8).rev() {
                let k: Vec<u8> = okey.iter().map(|&c| c ^ i).collect();
                rc4(&k, &mut user);
            }
        }
        let key = key_r4(&user, &o, p, id0, r, n, meta);
        if user_ok(&key, &u, id0, r) {
            c.key = key;
            c.owner = true;
            return Ok(c);
        }
        let key = key_r4(&pw, &o, p, id0, r, n, meta);
        if user_ok(&key, &u, id0, r) {
            c.key = key;
            return Ok(c);
        }
        Err(Error::Password)
    }

    fn object_key(&self, r: Ref, aes: bool) -> Vec<u8> {
        let mut m = crypto::Md5::new();
        m.update(&self.key);
        m.update(&r.num.to_le_bytes()[..3]);
        m.update(&r.generation.to_le_bytes());
        if aes {
            m.update(b"sAlT");
        }
        let h = m.finalize();
        h[..(self.key.len() + 5).min(16)].to_vec()
    }

    fn run(&self, method: Method, r: Ref, data: &[u8]) -> Vec<u8> {
        match method {
            Method::None => data.to_vec(),
            Method::Rc4 => {
                let mut out = data.to_vec();
                rc4(&self.object_key(r, false), &mut out);
                out
            }
            Method::Aes128 => aes_open(&self.object_key(r, true), data),
            Method::Aes256 => aes_open(&self.key, data),
        }
    }

    pub fn string(&self, r: Ref, data: &[u8]) -> Vec<u8> {
        self.run(self.strings, r, data)
    }

    fn seal(&self, method: Method, r: Ref, data: &[u8]) -> Vec<u8> {
        match method {
            Method::None => data.to_vec(),
            Method::Rc4 => {
                let mut out = data.to_vec();
                rc4(&self.object_key(r, false), &mut out);
                out
            }
            Method::Aes128 => aes_seal(&self.object_key(r, true), r, data),
            Method::Aes256 => aes_seal(&self.key, r, data),
        }
    }

    /// encrypt a string of object r
    pub fn seal_string(&self, r: Ref, data: &[u8]) -> Vec<u8> {
        self.seal(self.strings, r, data)
    }

    /// encrypt the data of stream r (encoded by its filters, without a /Crypt filter); `file`
    /// an embedded file
    pub fn seal_stream(&self, r: Ref, data: &[u8], file: bool) -> Vec<u8> {
        self.seal(if file { self.files } else { self.streams }, r, data)
    }

    /// encrypt the strings of an object written as r (not a signature's /Contents)
    pub fn seal_strings(&self, r: Ref, o: &mut Object) {
        self.each_string(r, o, 0, &|s| *s = self.seal_string(r, s));
    }

    /// a stream's data: `filter` is the name of a /Crypt filter of the stream, `file` an
    /// embedded file (EFF)
    pub fn stream(&self, r: Ref, data: &[u8], filter: Option<&[u8]>, file: bool) -> Vec<u8> {
        self.run(self.stream_method(filter, file), r, data)
    }

    fn stream_method(&self, filter: Option<&[u8]>, file: bool) -> Method {
        match filter {
            Some(b"Identity") => Method::None,
            Some(n) => self.filters.get(n).copied().unwrap_or(self.streams),
            None if file => self.files,
            None => self.streams,
        }
    }

    /// as stream(), but None for bytes AES cannot have made: shorter than the IV and a padded
    /// block (an empty stream encrypted is 32 bytes), or not whole blocks (stream() gives what it
    /// can of those, an empty stream for the IV alone; what is written again in full must not lose
    /// them unnoticed).  No bytes at all are an empty stream, as viewers read them (files write
    /// empty streams so, encrypted or not)
    pub fn stream_checked(&self, r: Ref, data: &[u8], filter: Option<&[u8]>, file: bool) -> Option<Vec<u8>> {
        let aes = matches!(self.stream_method(filter, file), Method::Aes128 | Method::Aes256);
        if aes && !data.is_empty() && (data.len() < 32 || data.len() % 16 != 0) {
            return None;
        }
        Some(self.stream(r, data, filter, file))
    }

    /// whether the streams are encrypted wherever the strings are: then the objects of an
    /// object stream keep the protection of their strings
    pub fn streams_cover_strings(&self) -> bool {
        self.strings == Method::None || (self.streams != Method::None && self.files != Method::None)
    }

    /// decrypt the strings of an object loaded from the file (not those of a signature's
    /// /Contents, which are never encrypted)
    pub fn strings_in(&self, r: Ref, o: &mut Object, depth: u32) {
        self.each_string(r, o, depth, &|s| *s = self.string(r, s));
    }

    fn each_string(&self, r: Ref, o: &mut Object, depth: u32, f: &dyn Fn(&mut Vec<u8>)) {
        if depth > super::lex::MAX_DEPTH {
            return;
        }
        match o {
            Object::String(s) => f(s),
            Object::Array(a) => a.iter_mut().for_each(|v| self.each_string(r, v, depth + 1, f)),
            Object::Dict(d) => self.dict_strings(r, d, depth, f),
            Object::Stream(s) => self.dict_strings(r, &mut s.dict, depth, f),
            _ => {}
        }
    }

    fn dict_strings(&self, r: Ref, d: &mut Dict, depth: u32, f: &dyn Fn(&mut Vec<u8>)) {
        let sig = d.contains("ByteRange") && (d.is("Type", "Sig") || d.is("Type", "DocTimeStamp") || d.contains("SubFilter"));
        for (k, v) in d.map_mut().iter_mut() {
            if sig && k.as_bytes() == b"Contents" {
                continue;
            }
            self.each_string(r, v, depth + 1, f);
        }
    }
}
