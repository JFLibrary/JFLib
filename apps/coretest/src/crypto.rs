// crypto -- known-answer vectors of lib/crypto (FIPS 180-4 / 197, SP 800-38D, RFC 4231 / 5869 /
// 7693 / 7748 / 7914 / 8032 / 8439 / 9106, draft-irtf-cfrg-xchacha, the BLAKE3 test vectors;
// RSA and ECDSA signatures made by OpenSSL through Python's cryptography) and round trips
// wpa(): what WPA2 and WPA3 build on -- SHA-1 (FIPS 180-4), HMAC-SHA1 (RFC 2202), PBKDF2-HMAC-SHA1
// (RFC 6070, the PSKs of IEEE 802.11 J.4), the AES key wrap (RFC 3394) and AES-CMAC (RFC 4493)
// md5(): what RADIUS builds on -- MD5 (the test suite of RFC 1321 A.5, streaming in pieces) and
// HMAC-MD5 (RFC 2104, the seven cases of RFC 2202)
// ed448(): RFC 8032 7.4's Ed448 vectors (with a context too), strict decoding, S + L, contexts
// blowfish(): Blowfish blocks (Eric Young's set, keys of 8 to 24 bytes, made with Python's
// cryptography) and bcrypt_pbkdf (pyca/bcrypt's vectors, made with Python's bcrypt 5.0.0)

use alloc::string::String;
use alloc::vec::Vec;

use crypto::{aead, argon2, b64, blake2b, blake3, chacha, ed25519, hex, poly1305, sealbox, unhex, x25519};

use crate::T;

fn h(s: &str) -> Vec<u8> {
    unhex(s).expect("hex")
}

fn a32(s: &str) -> [u8; 32] {
    let mut a = [0u8; 32];
    a.copy_from_slice(&h(s));
    a
}

const SUNSCREEN: &[u8] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";

pub fn run(t: &mut T) {
    sha2(t);
    hmac(t);
    blake2(t);
    blake3_vectors(t);
    chacha_poly(t);
    curve(t);
    argon(t);
    misc(t);
    web_pki(t);
    wpa(t);
    md5(t);
    phase2a(t);
    ed448(t);
    blowfish(t);
}

/// Blowfish blocks both ways and bcrypt_pbkdf (OpenSSH's key files)
fn blowfish(t: &mut T) {
    use crypto::blowfish::{bcrypt_pbkdf, Blowfish};
    // (key, plaintext, ciphertext): Python's cryptography (OpenSSL's Blowfish)
    let blocks = [
        ("0000000000000000", "0000000000000000", "4ef997456198dd78"),
        ("ffffffffffffffff", "ffffffffffffffff", "51866fd5b85ecb8a"),
        ("3000000000000000", "1000000000000001", "7d856f9a613063f2"),
        ("0123456789abcdef", "1111111111111111", "61f9c3802281b096"),
        ("fedcba9876543210", "0123456789abcdef", "0aceab0fc6a0a28d"),
        ("f0e1d2c3b4a5968778695a4b3c2d1e0f00112233445566", "fedcba9876543210", "80c7d7d45a5479ad"),
        ("f0e1d2c3b4a5968778695a4b3c2d1e0f0011223344556677", "fedcba9876543210", "05044b62fa52d080"),
    ];
    let mut ok = true;
    for (k, p, c) in blocks {
        let Some(bf) = Blowfish::new(&h(k)) else {
            ok = false;
            continue;
        };
        let mut b = [0u8; 8];
        b.copy_from_slice(&h(p));
        bf.encrypt_block(&mut b);
        ok &= hex(&b) == c;
        bf.decrypt_block(&mut b);
        ok &= hex(&b) == p;
    }
    t.check("blowfish: 7 blocks both ways (keys of 8 to 24 bytes)", ok);
    t.check("blowfish: no empty key, none over 72 bytes", Blowfish::new(&[]).is_none() && Blowfish::new(&[1u8; 73]).is_none() && Blowfish::new(&[1u8; 72]).is_some());
    // (password, salt, rounds, out): Python's bcrypt 5.0.0 (the vectors of pyca/bcrypt and more)
    let kdf = [
        ("70617373776f7264", "73616c74", 4, "5bbf0cc293587f1c3635555c27796598d47e579071bf427e9d8fbe842aba34d9"),
        ("70617373776f7264", "00", 4, "c12b566235eee04c212598970a579a67"),
        ("00", "73616c74", 4, "6051be18c2f4f82cbf0efee5471b4bb9"),
        ("70617373776f726400", "73616c7400", 4, "7410e44cf4fa07bfaac8a928b1727fac001375e7bf7384370f48efd121743050"),
        ("7061737300776f72", "7361006c", 4, "c2bffd9db38f6569efef4372f4de83c0"),
        ("7061737300776f7264", "7361006c74", 4, "4ba4ac3925c0e8d7f0cdb6bb1684a56f"),
        ("70617373776f7264", "73616c74", 8, "e1367ec5151a33faac4cc1c144cd23fa15d5548493ecc99b9b5d9c0d3b27bec76227ea66088b849b20ab7aa478010246e74bba51723fefa9f9474d6508845e8d"),
        ("70617373776f7264", "73616c74", 42, "833cf0dcf56db65608e8f0dc0ce882bd"),
        ("636f727265637420686f727365", "30313233343536373839616263646566", 16, "a1c2879278f7e16f30578823fd9fb40348ed786a6e23033da5c7a193b7732d71bfa8e1cd182c9aa0d87c3ef53911eb76"),
        ("70617373706872617365", "010203", 2, "a9b78a816b3ca4"),
    ];
    let mut bad = Vec::new();
    for (i, (pw, salt, rounds, want)) in kdf.iter().enumerate() {
        let mut out = alloc::vec![0u8; want.len() / 2];
        if !bcrypt_pbkdf(&h(pw), &h(salt), *rounds, &mut out) || hex(&out) != *want {
            bad.push(i);
        }
    }
    t.check(&alloc::format!("bcrypt_pbkdf: 10 vectors of Python's bcrypt (wrong: {:?})", bad), bad.is_empty());
    let mut big = alloc::vec![0u8; 512];
    let ok = bcrypt_pbkdf(b"x", b"y", 1, &mut big);
    t.eq("bcrypt_pbkdf: 512 bytes, one round (its SHA-256)", (ok, hex(&crypto::sha256(&big))), (true, String::from("2dda17dbebac13937fb202c76b636c0a66476eab02787ddcbd08cb099d588c15")));
    let mut o = [7u8; 16];
    let refused = !bcrypt_pbkdf(b"", b"salt", 4, &mut o) && !bcrypt_pbkdf(b"pw", b"", 4, &mut o) && !bcrypt_pbkdf(b"pw", b"salt", 0, &mut o) && !bcrypt_pbkdf(b"pw", b"salt", 4, &mut []) && !bcrypt_pbkdf(b"pw", b"salt", 4, &mut [0u8; 1025]);
    t.check("bcrypt_pbkdf: empty password or salt, no rounds, no or too much output refused (out untouched)", refused && o == [7u8; 16]);
}

/// SHA-224, SHA-3 and SHAKE, AES-192, P-384, ECDSA signing (RFC 6979), P1363 and DER, RSA-PSS
/// signing, ML-KEM: known answers of independent implementations (hashlib, OpenSSL through
/// Python's cryptography, FIPS 197, RFC 6979's keys, Wycheproof's ML-KEM seeds) and the
/// properties around them; tools/wycheproof_check.py and tools/acvp_check.py run the full suites
fn phase2a(t: &mut T) {
    use crypto::ecdsa::{self, Curve};
    use crypto::mlkem::{self, Params};
    use crypto::HashAlg;
    // hashes
    t.eq("sha224 abc", hex(&crypto::sha224(b"abc")), String::from("23097d223405d8228642a477bda255b32aadbce4bda0b3f7e36c9da7"));
    t.eq("sha3-224 abc", hex(&crypto::sha3_224(b"abc")), String::from("e642824c3f8cf24ad09234ee7d3c766fc9a3a5168d0c94ad73b46fdf"));
    t.eq("sha3-256 abc", hex(&crypto::sha3_256(b"abc")), String::from("3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532"));
    t.eq("sha3-384 abc", hex(&crypto::sha3_384(b"abc")), String::from("ec01498288516fc926459f58e2c6ad8df9b473cb0fc08c2596da7cf0e49be4b298d88cea927ac7f539f1edf228376d25"));
    t.eq("sha3-512 empty", hex(&crypto::sha3_512(b"")), String::from("a69f73cca23a9ac5c8b567dc185a756e97c982164fe25859e0d1dcc1475c80a615b2123af1f5f94c11e3e9402c3ac558f500199d95b6d3e301758586281dcd26"));
    let mut o = [0u8; 32];
    crypto::shake128(b"", &mut o);
    t.eq("shake128 empty, 32 bytes", hex(&o), String::from("7f9c2ba4e88f827d616045507605853ed73b8093f6efbc88eb1a6eacfa66ef26"));
    let mut o = [0u8; 64];
    crypto::shake256(b"abc", &mut o);
    t.eq("shake256 abc, 64 bytes", hex(&o), String::from("483366601360a8771c6863080cc4114d8db44530f8f1e1ee4f94ea37e78b5739d5a15bef186a5386c75744c0527e1faa9f8726e462a12a4feb06bd8801e751e4"));
    t.eq("hmac-sha3-256", hex(&HashAlg::Sha3_256.hmac(b"key", b"The quick brown fox jumps over the lazy dog")),
         String::from("8c6e0683409427f8931711b10ca92a506eb1fafa48fadd66d76126f47ac2c333"));
    // streaming: pieces across the rates (136, 168) equal one shot; output read in pieces too
    let data: Vec<u8> = (0..700u32).map(|i| (i * 7 + 3) as u8).collect();
    let mut same = true;
    for n in [0usize, 1, 135, 136, 137, 167, 168, 169, 700] {
        let mut h = crypto::Sha3_256::new();
        for c in data[..n].chunks(13) {
            h.update(c);
        }
        same &= h.finalize() == crypto::sha3_256(&data[..n]);
        let mut x = crypto::Shake128::new();
        x.update(&data[..n]);
        let mut r = x.finalize_xof();
        let mut a = alloc::vec![0u8; 400];
        for c in a.chunks_mut(41) {
            r.read(c);
        }
        let mut b = alloc::vec![0u8; 400];
        crypto::shake128(&data[..n], &mut b);
        same &= a == b;
    }
    t.check("sha3 / shake: pieces in and out equal one shot", same);
    // AES-192 (FIPS 197 C.2) both ways
    let a = crypto::aes::Aes::new(&h("000102030405060708090a0b0c0d0e0f1011121314151617")).expect("aes-192");
    let mut b: [u8; 16] = h("00112233445566778899aabbccddeeff").try_into().unwrap();
    a.encrypt(&mut b);
    t.eq("aes-192 fips197 c.2", hex(&b), String::from("dda97ca4864cdfe06eaf70a0ec0d7191"));
    a.decrypt(&mut b);
    t.eq("aes-192 decrypt", hex(&b), String::from("00112233445566778899aabbccddeeff"));
    t.check("aes: keys of 15, 23, 33 bytes refused", [15usize, 23, 33].iter().all(|&n| crypto::aes::Aes::new(&alloc::vec![0; n]).is_none()));
    // ECDSA with RFC 6979's keys (A.2.5, A.2.6) and the message "sample"
    let x256 = h("c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721");
    let x384 = h("6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba9aa47740787137d896d5724e4c70a825f872c9ea60d2edf5");
    let pub256 = ecdsa::public_key(Curve::P256, &x256).unwrap_or_default();
    t.eq("ecdsa p-256 public key (rfc 6979 a.2.5)", hex(&pub256), String::from("0460fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb67903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299"));
    t.eq("ecdsa p-256 public key = p256::public_key", hex(&pub256), hex(&crypto::p256::public_key(&x256.clone().try_into().unwrap())));
    let sig = ecdsa::sign(Curve::P256, &x256, HashAlg::Sha256, &crypto::sha256(b"sample"), b"").unwrap_or_default();
    t.eq("ecdsa p-256 sha-256 sample (rfc 6979)", hex(&sig), String::from("efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8"));
    let pub384 = ecdsa::public_key(Curve::P384, &x384).unwrap_or_default();
    t.eq("ecdsa p-384 public key (rfc 6979 a.2.6)", hex(&pub384), String::from("04ec3a4e415b4e19a4568618029f427fa5da9a8bc4ae92e02e06aae5286b300c64def8f0ea9055866064a254515480bc138015d9b72d7d57244ea8ef9ac0c621896708a59367f9dfb9f54ca84b3f1c9db1288b231c3ae0d4fe7344fd2533264720"));
    let sig384 = ecdsa::sign(Curve::P384, &x384, HashAlg::Sha384, &crypto::sha384(b"sample"), b"").unwrap_or_default();
    t.eq("ecdsa p-384 sha-384 sample (rfc 6979)", hex(&sig384), String::from("94edbb92a5ecb8aad4736e56c691916b3f88140666ce9fa73d64c4ea95ad133c81a648152e44acf96e36dd1e80fabe4699ef4aeb15f178cea1fe40db2603138f130e740a19624526203b6351d0a3a94fa329c145786e679e7b82c71a38628ac8"));
    t.check("ecdsa: the signatures verify (verify_p1363)", ecdsa::verify_p1363(Curve::P256, &pub256, &crypto::sha256(b"sample"), &sig)
        && ecdsa::verify_p1363(Curve::P384, &pub384, &crypto::sha384(b"sample"), &sig384));
    let hedged = ecdsa::sign(Curve::P256, &x256, HashAlg::Sha256, &crypto::sha256(b"sample"), &[7; 32]).unwrap_or_default();
    t.check("ecdsa: a hedged signature differs and verifies", hedged != sig && ecdsa::verify_p1363(Curve::P256, &pub256, &crypto::sha256(b"sample"), &hedged));
    t.check("ecdsa: a digest of the wrong length, a secret of 0 or n refused",
        ecdsa::sign(Curve::P256, &x256, HashAlg::Sha384, &crypto::sha256(b"sample"), b"").is_none()
            && ecdsa::sign(Curve::P256, &[0; 32], HashAlg::Sha256, &crypto::sha256(b"x"), b"").is_none()
            && ecdsa::sign(Curve::P256, &h("ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551"), HashAlg::Sha256, &crypto::sha256(b"x"), b"").is_none());
    // P1363 <-> DER
    let der = ecdsa::der_from_p1363(&sig).unwrap_or_default();
    t.check("ecdsa: r || s -> DER -> r || s", ecdsa::p1363_from_der(Curve::P256, &der).as_deref() == Some(&sig[..]));
    let mut small = alloc::vec![0u8; 64];
    small[31] = 1;
    small[63] = 0x80;
    t.eq("ecdsa: DER of small r and s (a zero byte before a high bit)", hex(&ecdsa::der_from_p1363(&small).unwrap_or_default()), String::from("3007020101020200 80".replace(' ', "")));
    // the longest halves (125 bytes) with a high bit: 256 bytes of content, two length bytes
    let long = [[0x80u8; 1].as_slice(), &[0x11; 124]].concat().repeat(2);
    let der = ecdsa::der_from_p1363(&long).unwrap_or_default();
    t.check("ecdsa: DER of 256 bytes of content (30 82 01 00) and the lengths around it",
        der.len() == 260 && der[..4] == [0x30, 0x82, 0x01, 0x00] && der[4..7] == [0x02, 0x7e, 0x00]
            && ecdsa::der_from_p1363(&long[1..]).is_none()
            && ecdsa::der_from_p1363(&[long.as_slice(), &[0, 0]].concat()).is_none()
            && ecdsa::der_from_p1363(&[0x7f; 250]).is_some_and(|d| d[..3] == [0x30, 0x81, 0xfe]));
    t.check("ecdsa: non-minimal, negative and trailing DER refused",
        ecdsa::p1363_from_der(Curve::P256, &h("300802020001020200 80".replace(' ', "").as_str())).is_none()
            && ecdsa::p1363_from_der(Curve::P256, &h("3006020181020101")).is_none()
            && ecdsa::p1363_from_der(Curve::P256, &h("300602010102010100")).is_none()
            && ecdsa::p1363_from_der(Curve::P256, &h("30810602010102010 1".replace(' ', "").as_str())).is_none());
    // P-384 Diffie-Hellman: both sides, and OpenSSL's answer for x * (0x1234567 G)
    let mut other = [0u8; 48];
    other[44..].copy_from_slice(&[0x01, 0x23, 0x45, 0x67]);
    let x: [u8; 48] = x384.clone().try_into().unwrap();
    let s1 = crypto::p384::shared(&x, &crypto::p384::public_key(&other));
    t.eq("p384 shared (openssl)", hex(&s1.map(|v| v.to_vec()).unwrap_or_default()), String::from("685517cf1f3ca90069b65fa4ea4ef9d02b0aa4bc9a26924ec3c0bb76fcdc8c9f9214a21fec6f6bf10ac0b995af9b2b51"));
    t.check("p384: both sides agree", s1 == crypto::p384::shared(&other, &crypto::p384::public_key(&x)));
    let mut bad = crypto::p384::public_key(&other);
    bad[96] ^= 1;
    t.check("p384: a point off the curve refused", crypto::p384::shared(&x, &bad).is_none());
    // RSA-PSS signing: verifies, an empty salt is deterministic, a changed digest fails
    let mut st = 0x1234_5678_9abc_def0u64;
    let mut rand = |b: &mut [u8]| {
        for x in b.iter_mut() {
            st ^= st << 13;
            st ^= st >> 7;
            st ^= st << 17;
            *x = st as u8;
        }
    };
    if let Some(k) = crypto::rsa::PrivateKey::generate(2048, &mut rand) {
        let pk = k.public().expect("public");
        let d = crypto::sha256(b"pss");
        let s1 = k.sign_pss(HashAlg::Sha256, &d, &[9; 32]).unwrap_or_default();
        let s0 = k.sign_pss(HashAlg::Sha256, &d, b"").unwrap_or_default();
        t.check("rsa-pss: signatures verify (salt 32 and 0)", pk.verify_pss(HashAlg::Sha256, &d, &s1, Some(32)) && pk.verify_pss(HashAlg::Sha256, &d, &s0, Some(0)));
        t.check("rsa-pss: an empty salt gives the same signature again", k.sign_pss(HashAlg::Sha256, &d, b"").unwrap_or_default() == s0);
        t.check("rsa-pss: another digest does not verify", !pk.verify_pss(HashAlg::Sha256, &crypto::sha256(b"other"), &s1, Some(32)));
        t.check("rsa-pss: sha3-512 with a 64-byte salt", k.sign_pss(HashAlg::Sha3_512, &crypto::sha3_512(b"x"), &[1; 64]).is_some_and(|s| pk.verify_pss(HashAlg::Sha3_512, &crypto::sha3_512(b"x"), &s, Some(64))));
    } else {
        t.check("rsa-pss: a 2048-bit key", false);
    }
    // ML-KEM: Wycheproof's first keygen seed (keygen_seed tcId 1), then the round trip
    let seed: [u8; 64] = h("7c9935a0b07694aa0c6d10e4db6b1add2fd81a25ccb148032dcd739936737f2d8626ed79d451140800e03b59b956f8210e556067407d13dc90fa9e8b872bfb8f").try_into().unwrap();
    for (p, ek_hash, dk_hash) in [
        (Params::MlKem512, "50c8dd152a4531aab560d2fc7ca9a40ad8af25ad1dd08c6d79afe4dd4d1eee5a", "2e08d2c82a07f5f67878b54e06848c924ee7a0929cb6440d06fffd9622687b48"),
        (Params::MlKem768, "f57262661358cde8d3ebf990e5fd1d5b896c992ccfaadb5256b68bbf5943b132", "7deef44965b03d76de543ad6ef9e74a2772fa5a9fa0e761120dac767cf0152ef"),
        (Params::MlKem1024, "ebbe41cd4dea489dedd00e76ae0bcf54aa8550202920eb64d5892ad02b13f2e5", "ecfa369ec7e834204291fccb4d59c3fd1557b0ec3ab2ed7d50c98c01f292612e"),
    ] {
        let (ek, dk) = mlkem::keygen(p, &seed);
        t.eq(&alloc::format!("{:?}: keygen (wycheproof seed 1), sha3-256 of ek", p), hex(&crypto::sha3_256(&ek)), String::from(ek_hash));
        t.eq(&alloc::format!("{:?}: keygen, sha3-256 of dk", p), hex(&crypto::sha3_256(&dk)), String::from(dk_hash));
        t.check(&alloc::format!("{:?}: the lengths", p), ek.len() == p.ek_len() && dk.len() == p.dk_len());
        let (ct, key) = mlkem::encaps(p, &ek, &[0x5a; 32]).expect("encaps");
        t.check(&alloc::format!("{:?}: decaps gives encaps's key", p), ct.len() == p.ct_len() && mlkem::decaps(p, &dk, &ct) == Some(key));
        // a changed ciphertext: the implicit-rejection key J(z || c)
        let mut forged = ct.clone();
        forged[5] ^= 0x10;
        let mut j = crypto::Shake256::new();
        j.update(&dk[dk.len() - 32..]);
        j.update(&forged);
        let mut want = [0u8; 32];
        j.finalize_xof().read(&mut want);
        t.check(&alloc::format!("{:?}: a changed ciphertext gives J(z || c)", p), mlkem::decaps(p, &dk, &forged) == Some(want));
        // FIPS 203 7.2: a coefficient of q or more in ek; 7.3: dk's hash of ek
        let mut big = ek.clone();
        big[0] = 0xff;
        big[1] |= 0x0f;
        t.check(&alloc::format!("{:?}: encaps refuses a coefficient >= q", p), mlkem::encaps(p, &big, &[1; 32]).is_none());
        let mut dk2 = dk.clone();
        let at = dk2.len() - 64;
        dk2[at] ^= 1;
        t.check(&alloc::format!("{:?}: decaps refuses a dk whose hash of ek is wrong", p), mlkem::decaps(p, &dk2, &ct).is_none());
        t.check(&alloc::format!("{:?}: wrong lengths refused", p), mlkem::encaps(p, &ek[1..], &[1; 32]).is_none()
            && mlkem::decaps(p, &dk[1..], &ct).is_none() && mlkem::decaps(p, &dk, &ct[1..]).is_none());
    }
}

/// the inverse cipher: FIPS 197 C.1 / C.3 backwards, then random blocks and keys both ways
fn aes_decrypt(t: &mut T) {
    let mut b = [0u8; 16];
    b.copy_from_slice(&h("69c4e0d86a7b0430d8cdb78070b4c55a"));
    crypto::aes::Aes::new(&h("000102030405060708090a0b0c0d0e0f")).expect("key").decrypt(&mut b);
    t.eq("aes-128 decrypt fips197", hex(&b), String::from("00112233445566778899aabbccddeeff"));
    b.copy_from_slice(&h("8ea2b7ca516745bfeafc49904b496089"));
    crypto::aes::Aes::new(&(0..32u8).collect::<Vec<u8>>()).expect("key").decrypt(&mut b);
    t.eq("aes-256 decrypt fips197", hex(&b), String::from("00112233445566778899aabbccddeeff"));
    let mut g = 0x5EC2E7u64;
    let mut next = || {
        g = g.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (g >> 33) as u8
    };
    let mut ok = true;
    for round in 0..96 {
        let key: Vec<u8> = (0..[16, 24, 32][round % 3]).map(|_| next()).collect();
        let aes = crypto::aes::Aes::new(&key).expect("key");
        let mut blocks = [[0u8; 16]; 4];
        for blk in blocks.iter_mut() {
            blk.iter_mut().for_each(|x| *x = next());
        }
        let plain = blocks;
        aes.encrypt4(&mut blocks);
        let mut one = blocks[1];
        aes.decrypt(&mut one);
        aes.decrypt4(&mut blocks);
        ok &= blocks == plain && one == plain[1];
    }
    t.check("aes decrypt(encrypt(x)) == x (96 random keys, AES-128, AES-192 and AES-256)", ok);
}

/// pow_ct against pow and the Diffie-Hellman of the Secret Service's 1024-bit MODP group
/// (RFC 2409 group 2; the answers from Python's pow)
fn dh_pow(t: &mut T) {
    use crypto::bn::{Mont, from_be, to_be};
    let p = h("ffffffffffffffffc90fdaa22168c234c4c6628b80dc1cd129024e088a67cc74020bbea63b139b22514a08798e3404ddef9519b3cd3a431b302b0a6df25f14374fe1356d6d51c245e485b576625e7ec6f44c42e9a637ed6b0bff5cb6f406b7edee386bfb5a899fa5ae9f24117c4b1fe649286651ece65381ffffffffffffffff");
    let m = Mont::new(&from_be(&p, 16)).expect("odd prime");
    let x: Vec<u8> = (1..=128u8).collect();
    let y: Vec<u8> = (0..128u32).map(|i| (i * 7 + 3) as u8).collect();
    let px = to_be(&m.pow_ct(&[2], &x), 128);
    t.eq("dh-1024 public key (pow_ct)", hex(&px), String::from("52893c96a07492593d36d00328ba21101c0ab104717cf1928b3890e1ecbd76e827e7ba7d589a03ef64f8f5648cea2b077409319013d832c41a04a3793eb4b73ca2a36306241de180ec36f5cfbef207ba2e04a39f1384dce12b8ebe27b54dbf049be0abc80ebd4849976974b2be955c2c87ba11712576887f5b96427a1d8fb2fd"));
    let py = m.pow_ct(&[2], &y);
    let shared = to_be(&m.pow_ct(&py, &x), 128);
    t.eq("dh-1024 shared secret (pow_ct)", hex(&shared), String::from("814cadb994e653363e8ce3837052aa7052cf046dd4f5bab2d561518a660af699fd0858e7cb4b3c1578aa2c0ddcb06553e85115a53e2c2befd6c9f8eeb816e4fd1e547374bc36a934e2e28678d60559984b2c5a4754d60bd105f0459c694131b01a35015470547a2ca6ac16fd5e40a5dd91613391455bc84abb37cbe58a7dea13"));
    t.eq("dh-1024 both sides agree", hex(&to_be(&m.pow_ct(&from_be(&px, 16), &y), 128)), hex(&shared));
    let mut key = [0u8; 16];
    crypto::hkdf_sha256(&[], &shared, &[], &mut key);
    t.eq("dh-ietf1024-sha256 aes key (hkdf, no salt, no info)", hex(&key), String::from("d3f57bcf025af223fe1dcb0b005ab0b1"));
    // random bases and exponents, also short and zero ones
    let mut g = 0xD1F7u64;
    let mut next = || {
        g = g.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (g >> 33) as u8
    };
    let mut ok = true;
    for round in 0..24usize {
        let base: Vec<u8> = (0..127).map(|_| next()).collect();
        let exp: Vec<u8> = (0..[0, 1, 3, 32, 128][round % 5]).map(|_| next()).collect();
        let b = from_be(&base, 16);
        ok &= m.pow_ct(&b, &exp) == m.pow(&b, &exp);
    }
    t.check("pow_ct == pow (random bases, exponents of 0 to 128 bytes)", ok);
}

/// SHA-384, AES, AES-GCM, RSA and ECDSA (the primitives of the general TLS client)
fn web_pki(t: &mut T) {
    t.eq("sha384 abc", hex(&crypto::sha384(b"abc")), String::from("cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"));
    t.eq("sha384 empty", hex(&crypto::sha384(b"")), String::from("38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b"));
    let mut b = [0u8; 16];
    b.copy_from_slice(&h("00112233445566778899aabbccddeeff"));
    crypto::aes::Aes::new(&h("000102030405060708090a0b0c0d0e0f")).expect("key").encrypt(&mut b);
    t.eq("aes-128 fips197", hex(&b), String::from("69c4e0d86a7b0430d8cdb78070b4c55a"));
    b.copy_from_slice(&h("00112233445566778899aabbccddeeff"));
    crypto::aes::Aes::new(&(0..32u8).collect::<Vec<u8>>()).expect("key").encrypt(&mut b);
    t.eq("aes-256 fips197", hex(&b), String::from("8ea2b7ca516745bfeafc49904b496089"));
    aes_decrypt(t);
    dh_pow(t);
    let seal =|key: &[u8], iv: &[u8], p: &[u8], a: &[u8]| {
        let g = crypto::gcm::AesGcm::new(key).expect("key");
        let mut n = [0u8; 12];
        n.copy_from_slice(iv);
        let mut d = p.to_vec();
        let tag = g.seal_in_place(&n, a, &mut d);
        d.extend_from_slice(&tag);
        hex(&d)
    };
    t.eq("gcm case 1", seal(&[0; 16], &[0; 12], &[], &[]), String::from("58e2fccefa7e3061367f1d57a4e7455a"));
    t.eq("gcm case 2", seal(&[0; 16], &[0; 12], &[0; 16], &[]), String::from("0388dace60b6a392f328c2b971b2fe78ab6e47d42cec13bdf53a67b21257bddf"));
    let (k, iv) = (h("feffe9928665731c6d6a8f9467308308"), h("cafebabefacedbaddecaf888"));
    let p = h("d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39");
    let a = h("feedfacedeadbeeffeedfacedeadbeefabaddad2");
    t.eq("gcm case 4", seal(&k, &iv, &p, &a), String::from("42831ec2217774244b7221b784d0d49ce3aa212f2c02a4e035c17e2329aca12e21d514b25466931c7d8f6a5aac84aa051ba30b396a0aac973d58e0915bc94fbc3221a5db94fae95ae7121a47"));
    t.eq("gcm aes-256", seal(&[k.clone(), k.clone()].concat(), &iv, &p, &a), String::from("522dc1f099567d07f47f37a32a84427d643a8cdcbfe5c0c97598a2bd2555d1aa8cb08e48590dbb3da7b08b1056828838c5f61e6393ba7a0abcc9f66276fc6ece0f4e1768cddf8853bb2d551b"));
    // open: authentic, then a flipped bit anywhere
    let g = crypto::gcm::AesGcm::new(&k).expect("key");
    let mut n = [0u8; 12];
    n.copy_from_slice(&iv);
    let ct = h("42831ec2217774244b7221b784d0d49ce3aa212f2c02a4e035c17e2329aca12e21d514b25466931c7d8f6a5aac84aa051ba30b396a0aac973d58e0915bc94fbc3221a5db94fae95ae7121a47");
    let (body, tag) = ct.split_at(ct.len() - 16);
    let mut tg = [0u8; 16];
    tg.copy_from_slice(tag);
    let mut d = body.to_vec();
    t.check("gcm open", g.open_in_place(&n, &a, &mut d, &tg) && d == p);
    let mut d = body.to_vec();
    d[7] ^= 1;
    t.check("gcm forged", !g.open_in_place(&n, &a, &mut d, &tg));
    // RSA-2048 PKCS #1 v1.5 and PSS (SHA-256)
    let key = crypto::rsa::PublicKey::new(&h("e7cf1231eb2b10bde2ee44dec72d68c3831d0bfbac26466c148e3aa15c2641a18c9eea3340bbfde5fd879c83f438c7a622fa06be2ab494879173ee8fc50d63aed04d50ae6f332da0c8d370ff00bcf1ecf48b389ecb0f1be966309f743d2522e4cb85a48df4e5fcc3bb3fff01d5cdb6c61cb863902f079aa467d8f86eeabd105a49664731554098db3b78b568f8ee3786092e197b0b53cc8eeaa20305dcb3cd22a94b001f2c727d3cff4ef6e07af9ab0499e8eb0c164f59868b48eebb645610626f2b7df799a667499702fedf86120ad2cd7b636f0407242fb1e66ee5434e7b7b169d97b9fdc88ef2bd078f2e524fd666e20ae2a6c0d09014239ffe950a1fc8e1"), &[1, 0, 1]).expect("rsa key");
    let digest = h("f962d3b9f84971b47b246530ed8325e89f444ba0a37d6ae088fab0253bb3b82f");
    let (s1, s2) = (h("1493a51afba1a9aceaa1bd8390ba518e51aa16442b63f025d5bbfeec28c83d39805c1037699939b6bb26e1108b050fdad5d95389bcad22242c3b69c95b89722d420cc606749256b17503411bcf419236d638021ead20ae411323d958d6d343cf19331a12c8dee4aa87937587c3ba1ecfe725bcb7e99086c0960bc14eaf82b6a5304a1065a86cfd9d38eecf2c867f798421c45700679051523351e2d2d4ff388f6c48c5933f0d74399a92d093e2e9a518f21bc030dd35b5906e84e80f1861bbdb0c0add8a5f157f7f71f64e722943352cbf58aced19bbe3abbb9c1a9e8f955493c82f2224ea98e1ef4ac09e8debe779c1df1e343f7256e9cda884ccaece5e04b2"), h("1aa2380a1df51dfde54e48ed4fe4770bdc1445a58897efe95ce4eaf748851dbfaf7061420f2bf528da1c99fad1e9a606eafa0846c18d29155a9140a5489fddf568850279fd4730e57375cbd8717fa43d9f9001ff58ad3403c5ef5ce032b8eca7c14ec2da0505ff777dd1873a1f53e2f706225eba392a1109d5d408c378349994ae88a8802ea62389e591ae1eaeb9395ece2c05691d2b16e81012923b846d8448c616f0fafea6a81982194c27a7c75cfa5e8535c99f02111dc1bb155354eff125a3783933b7e7acd4336817071c4b1bf1f8d4205caebe8dddd0010ff98398ae77d52c5b77dc6dd82cff8b13b92b2e7f067b3e1684f2e7d6f8f4fa8799c56c85c6"));
    t.check("rsa pkcs1", key.verify_pkcs1(crypto::HashAlg::Sha256, &digest, &s1));
    t.check("rsa pss", key.verify_pss(crypto::HashAlg::Sha256, &digest, &s2, Some(32)));
    t.check("rsa pss any salt", key.verify_pss(crypto::HashAlg::Sha256, &digest, &s2, None));
    t.check("rsa pss is not pkcs1", !key.verify_pkcs1(crypto::HashAlg::Sha256, &digest, &s2));
    let mut bad = s1.clone();
    bad[100] ^= 4;
    t.check("rsa forged", !key.verify_pkcs1(crypto::HashAlg::Sha256, &digest, &bad));
    let mut other = digest.clone();
    other[0] ^= 1;
    t.check("rsa other digest", !key.verify_pss(crypto::HashAlg::Sha256, &other, &s2, None));
    // ECDSA P-256 / SHA-256 and P-384 / SHA-384
    use crypto::ecdsa::{verify, Curve};
    let (pt, d, r, s) = (h("04699c816344c676847bdfd883e7116078133ba64e5bc59cad4555cc0ef3668cb96be832e8052a2f561c370ff147c17a22607f6d12b42473edf64627624714fbc9"), h("f962d3b9f84971b47b246530ed8325e89f444ba0a37d6ae088fab0253bb3b82f"), h("012d4fd78affc8adbc6260020051f452a40734064fb63b51171e2dcf5afa4caf"), h("4b7cbb8a86b85ca88927cb2739ac2f3c1710c8e0019fbbf6c4327f7c5e527cc4"));
    t.check("ecdsa p-256", verify(Curve::P256, &pt, &d, &r, &s));
    t.check("ecdsa p-256 swapped", !verify(Curve::P256, &pt, &d, &s, &r));
    let mut q = pt.clone();
    q[40] ^= 1;
    t.check("ecdsa p-256 point off the curve", !verify(Curve::P256, &q, &d, &r, &s));
    let (pt, d, r, s) = (h("0478c4a1e180337341664642cbcdb5231281f7dccdfc0b3629fdfa9964e3172aa80b4d7fb3e43c1a2192f4ddecd7163726ba0a521f37144c7c2571e0431a2120a850bdb6639617c9945e184afe4bcd539be9ff3f263e75302fbf34e669a46d705e"), h("3efe56086b5c10a1b314928c3a729175d0380ec7c05f4b7dfbd4a75384f44fc909e1e00e1c513c624c0f72d72c99b0be"), h("ae54f0ba7ea7e93145996f03ab2489876f02e14da8db5975435f88c3a78bde97130bfe66d527ed546ee7ce58365cb63b"), h("701a9080f0214809134d8c673803aec4da3b36a2433ca0600b55150c18c57cf5d69785986685f418b1de138e4b141100"));
    t.check("ecdsa p-384", verify(Curve::P384, &pt, &d, &r, &s));
    let mut d2 = d.clone();
    d2[47] ^= 0x80;
    t.check("ecdsa p-384 other digest", !verify(Curve::P384, &pt, &d2, &r, &s));
}

fn sha2(t: &mut T) {
    t.eq("sha256 empty", hex(&crypto::sha256(b"")), String::from("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"));
    t.eq("sha256 abc", hex(&crypto::sha256(b"abc")), String::from("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    t.eq("sha256 448 bits", hex(&crypto::sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
         String::from("248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"));
    let mut s = crypto::Sha256::new();
    let chunk = [b'a'; 1000];
    for _ in 0..1000 {
        s.update(&chunk);
    }
    t.eq("sha256 million a", hex(&s.finalize()), String::from("cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"));
    t.eq("sha512 empty", hex(&crypto::sha512(b"")), String::from("cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"));
    t.eq("sha512 abc", hex(&crypto::sha512(b"abc")), String::from("ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"));
    t.eq("sha512 896 bits", hex(&crypto::sha512(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu")),
         String::from("8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909"));
    // streaming in odd pieces equals one shot
    let data: Vec<u8> = (0..1000u32).map(|i| (i * 7 + 3) as u8).collect();
    let mut s = crypto::Sha512::new();
    for c in data.chunks(37) {
        s.update(c);
    }
    t.eq("sha512 pieces", s.finalize(), crypto::sha512(&data));
}

fn hmac(t: &mut T) {
    let k = [0x0bu8; 20];
    t.eq("hmac-sha256 rfc4231 1", hex(&crypto::hmac_sha256(&k, b"Hi There")), String::from("b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"));
    t.eq("hmac-sha512 rfc4231 1", hex(&crypto::hmac_sha512(&k, b"Hi There")),
         String::from("87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854"));
    t.eq("hmac-sha256 rfc4231 2", hex(&crypto::hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
         String::from("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"));
    t.eq("hmac-sha512 rfc4231 2", hex(&crypto::hmac_sha512(b"Jefe", b"what do ya want for nothing?")),
         String::from("164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea2505549758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737"));
    // RFC 4231 case 6: a key longer than the block
    let long = [0xaau8; 131];
    t.eq("hmac-sha256 long key", hex(&crypto::hmac_sha256(&long, b"Test Using Larger Than Block-Size Key - Hash Key First")),
         String::from("60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"));
    let mut okm = [0u8; 42];
    crypto::hkdf_sha256(&h("000102030405060708090a0b0c"), &[0x0b; 22], &h("f0f1f2f3f4f5f6f7f8f9"), &mut okm);
    t.eq("hkdf-sha256 rfc5869 1", hex(&okm), String::from("3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"));
    let mut dk = [0u8; 64];
    crypto::pbkdf2_sha256(b"passwd", b"salt", 1, &mut dk);
    t.eq("pbkdf2-sha256 rfc7914 1", hex(&dk),
         String::from("55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783"));
    crypto::pbkdf2_sha256(b"Password", b"NaCl", 80000, &mut dk);
    t.eq("pbkdf2-sha256 rfc7914 2", hex(&dk),
         String::from("4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56a1d425a1225833549adb841b51c9b3176a272bdebba1d078478f62b397f33c8d"));
}

fn blake2(t: &mut T) {
    let mut out = [0u8; 64];
    blake2b::blake2b(&mut out, &[], &[b"abc"]);
    t.eq("blake2b-512 abc", hex(&out),
         String::from("ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"));
    blake2b::blake2b(&mut out, &[], &[b""]);
    t.eq("blake2b-512 empty", hex(&out),
         String::from("786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419d25e1031afee585313896444934eb04b903a685b1448b755d56f701afe9be2ce"));
    // a full last block stays for finalize (exactly 128 and 256 bytes) == split feeding
    let data = [0x5au8; 256];
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    blake2b::blake2b(&mut a, b"key", &[&data]);
    blake2b::blake2b(&mut b, b"key", &[&data[..128], &data[128..]]);
    t.eq("blake2b block boundary", a, b);
}

/// the BLAKE3 test-vector input: bytes 0, 1, .. 250, 0, 1, ..
fn b3_input(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

fn blake3_vectors(t: &mut T) {
    t.eq("blake3 empty", hex(&blake3::hash(b"")), String::from("af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"));
    t.eq("blake3 abc", hex(&blake3::hash(b"abc")), String::from("6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"));
    // official vectors: the first 32 output bytes for chunk and tree boundaries
    for (n, want) in [
        (1024usize, "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7"),
        (1025, "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444"),
        (2048, "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a"),
        (2049, "5f4d72f40d7a5f82b15ca2b2e44b1de3c2ef86c426c95c1af0b6879522563030"),
        (3072, "b98cb0ff3623be03326b373de6b9095218513e64f1ee2edd2525c7ad1e5cffd2"),
        (3073, "7124b49501012f81cc7f11ca069ec9226cecb8a2c850cfe644e327d22d3e1cd3"),
        (4096, "015094013f57a5277b59d8475c0501042c0b642e531b0a1c8f58d2163229e969"),
        (4097, "9b4052b38f1c5fc8b1f9ff7ac7b27cd242487b3d890d15c96a1c25b8aa0fb995"),
        (5120, "9cadc15fed8b5d854562b26a9536d9707cadeda9b143978f319ab34230535833"),
        (31744, "62b6960e1a44bcc1eb1a611a8d6235b6b4b78f32e7abc4fb4c6cdcce94895c47"),
        (102400, "bc3e3d41a1146b069abffad3c0d44860cf664390afce4d9661f7902e7943e085"),
    ] {
        t.eq(&alloc::format!("blake3 len {}", n), hex(&blake3::hash(&b3_input(n))), String::from(want));
    }
    // the 131-byte extended output of the empty input
    let mut x = [0u8; 131];
    blake3::Blake3::new().finalize_xof(&mut x);
    t.eq("blake3 xof empty", hex(&x), String::from(
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262e00f03e7b69af26b7faaf09fcd333050338ddfe085b8cc869ca98b206c08243a26f5487789e8f660afe6c99ef9e0c52b92e7393024a80459cf91f476f9ffdbda7001c22e159b402631f277ca96f2defdf1078282314e763699a31c5363165421cce14d"));
    let mut tail = [0u8; 40];
    blake3::Blake3::new().finalize_xof_at(91, &mut tail);
    t.eq("blake3 xof seek", &tail[..], &x[91..]);
    let key = *b"whats the Elvish word for friend";
    t.eq("blake3 keyed empty", hex(&blake3::keyed_hash(&key, b"")), String::from("92b2b75604ed3c761f9d6f62392c8a9227ad0ea3f09573e783f1498a4ed60d26"));
    t.eq("blake3 derive empty", hex(&blake3::derive_key("BLAKE3 2019-12-27 16:29:52 test vectors context", b"")),
         String::from("2cc39783c223154fea8dfb7c1b1660f2ac2dcbd1c1de8277b0b0dd39b7e50d7d"));
    // feeding in odd pieces across chunk boundaries
    let data = b3_input(9000);
    let mut s = blake3::Blake3::new();
    for c in data.chunks(333) {
        s.update(c);
    }
    t.eq("blake3 pieces", s.finalize(), blake3::hash(&data));
}

fn chacha_poly(t: &mut T) {
    let key: [u8; 32] = core::array::from_fn(|i| i as u8);
    let mut n12 = [0u8; 12];
    n12[7] = 0x4a;
    let mut buf = SUNSCREEN.to_vec();
    chacha::xor(&key, 1, &n12, &mut buf);
    t.eq("chacha20 rfc8439 2.4.2", hex(&buf), String::from(
        "6e2e359a2568f98041ba0728dd0d6981e97e7aec1d4360c20a27afccfd9fae0bf91b65c5524733ab8f593dabcd62b3571639d624e65152ab8f530c359f0861d807ca0dbf500d6a6156a38e088a22b65e52bc514d16ccf806818ce91ab77937365af90bbf74a35be6b40b8eedf2785e42874d"));
    let tag = poly1305::poly1305(&a32("85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b"), b"Cryptographic Forum Research Group");
    t.eq("poly1305 rfc8439 2.5.2", hex(&tag), String::from("a8061dc1305136c6c22b8baf0c0127a9"));
    let akey: [u8; 32] = core::array::from_fn(|i| 0x80 + i as u8);
    let mut anonce = [0u8; 12];
    anonce.copy_from_slice(&h("070000004041424344454647"));
    let aad = h("50515253c0c1c2c3c4c5c6c7");
    let sealed = aead::seal(&akey, &anonce, &aad, SUNSCREEN);
    t.eq("chacha20-poly1305 rfc8439 2.8.2", hex(&sealed), String::from(
        "d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d63dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b3692ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc3ff4def08e4b7a9de576d26586cec64b61161ae10b594f09e26a7e902ecbd0600691"));
    t.eq("chacha20-poly1305 open", aead::open(&akey, &anonce, &aad, &sealed).as_deref(), Some(SUNSCREEN));
    let mut forged = sealed.clone();
    forged[5] ^= 1;
    t.check("chacha20-poly1305 forged", aead::open(&akey, &anonce, &aad, &forged).is_none());
    t.check("chacha20-poly1305 wrong aad", aead::open(&akey, &anonce, b"x", &sealed).is_none());
    let mut hn = [0u8; 16];
    hn.copy_from_slice(&h("000000090000004a0000000031415927"));
    t.eq("hchacha20", hex(&chacha::hchacha20(&key, &hn)), String::from("82413b4227b27bfed30e42508a877d73a0f9e4d58a74a853c12ec41326d3ecdc"));
    let mut xn = [0u8; 24];
    xn.copy_from_slice(&h("404142434445464748494a4b4c4d4e4f5051525354555657"));
    let xs = aead::x_seal(&akey, &xn, &aad, SUNSCREEN);
    t.eq("xchacha20-poly1305 draft", hex(&xs), String::from(
        "bd6d179d3e83d43b9576579493c0e939572a1700252bfaccbed2902c21396cbb731c7f1b0b4aa6440bf3a82f4eda7e39ae64c6708c54c216cb96b72e1213b4522f8c9ba40db5d945b11b69b982c1bb9e3f3fac2bc369488f76b2383565d3fff921f9664c97637da9768812f615c68b13b52ec0875924c1c7987947deafd8780acf49"));
    t.eq("xchacha20-poly1305 open", aead::x_open(&akey, &xn, &aad, &xs).as_deref(), Some(SUNSCREEN));
}

fn curve(t: &mut T) {
    let a = a32("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
    let b = a32("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
    let ap = x25519::public_key(&a);
    let bp = x25519::public_key(&b);
    t.eq("x25519 alice public", hex(&ap), String::from("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a"));
    t.eq("x25519 bob public", hex(&bp), String::from("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f"));
    let s1 = x25519::shared(&a, &bp).unwrap_or_default();
    let s2 = x25519::shared(&b, &ap).unwrap_or_default();
    t.eq("x25519 shared", hex(&s1), String::from("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742"));
    t.eq("x25519 shared both ways", s1, s2);
    t.eq("x25519 rfc7748 5.2", hex(&x25519::x25519(&a32("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4"),
                                                      &a32("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c"))),
         String::from("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552"));
    t.check("x25519 low order rejected", x25519::shared(&a, &[0u8; 32]).is_none());
    for (seed, public, msg, sig) in [
        ("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60", "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a", "",
         "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"),
        ("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb", "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c", "72",
         "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00"),
        ("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7", "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025", "af82",
         "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a"),
    ] {
        let kp = ed25519::Keypair::from_seed(&a32(seed));
        t.eq("ed25519 public", hex(&kp.public), String::from(public));
        let m = h(msg);
        let s = kp.sign(&m);
        t.eq("ed25519 signature", hex(&s), String::from(sig));
        t.check("ed25519 verify", ed25519::verify(&kp.public, &m, &s));
        let mut bad = s;
        bad[10] ^= 4;
        t.check("ed25519 forged R", !ed25519::verify(&kp.public, &m, &bad));
        let mut bad = s;
        bad[40] ^= 1;
        t.check("ed25519 forged S", !ed25519::verify(&kp.public, &m, &bad));
        t.check("ed25519 other message", !ed25519::verify(&kp.public, b"x", &s));
    }
    // S + L (non-canonical) must be rejected
    let kp = ed25519::Keypair::from_seed(&[7u8; 32]);
    let s = kp.sign(b"m");
    let l = h("edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010");
    let mut big = s;
    let mut carry = 0u16;
    for i in 0..32 {
        let v = big[32 + i] as u16 + l[i] as u16 + carry;
        big[32 + i] = v as u8;
        carry = v >> 8;
    }
    t.check("ed25519 S + L rejected", carry == 0 && !ed25519::verify(&kp.public, b"m", &big));
    // a non-canonical public key (y = p) is rejected
    let p = h("edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f");
    let mut pk = [0u8; 32];
    pk.copy_from_slice(&p);
    t.check("ed25519 y = p rejected", !ed25519::valid_public_key(&pk));
    // sealbox
    let rnd: [u8; 56] = core::array::from_fn(|i| (i * 13 + 1) as u8);
    let sealed = sealbox::seal(&bp, &rnd, b"kit", b"repository key").unwrap_or_default();
    t.eq("sealbox open", sealbox::open(&b, b"kit", &sealed).as_deref(), Some(&b"repository key"[..]));
    t.check("sealbox other key", sealbox::open(&a, b"kit", &sealed).is_none());
    t.check("sealbox other aad", sealbox::open(&b, b"x", &sealed).is_none());
}

fn argon(t: &mut T) {
    // RFC 9106 5.3 (4 lanes, 3 passes, secret and associated data)
    let p = argon2::Params { m_kib: 32, t: 3, p: 4, out_len: 32 };
    let mut out = [0u8; 32];
    let ok = argon2::argon2id_ex(&[1u8; 32], &[2u8; 16], &[3u8; 8], &[4u8; 12], &p, &mut out);
    t.check("argon2id parameters", ok);
    t.eq("argon2id rfc9106", hex(&out), String::from("0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659"));
    let small = argon2::Params { m_kib: 64, t: 2, p: 1, out_len: 32 };
    let phc = argon2::hash(b"correct horse battery", b"0123456789abcdef", &small).unwrap_or_default();
    t.check("argon2id phc prefix", phc.starts_with("$argon2id$v=19$m=64,t=2,p=1$"));
    t.check("argon2id verify", argon2::verify(&phc, b"correct horse battery"));
    t.check("argon2id wrong password", !argon2::verify(&phc, b"correct horse batterz"));
    t.check("argon2id bad string", !argon2::verify("$argon2i$v=19$m=64,t=2,p=1$AAAA$AAAA", b"x"));
    // a stored string asking for 4 GiB and 4e9 passes: refused at once (VERIFY_WORK), not run
    let t0 = plat::time_us();
    let huge = "$argon2id$v=19$m=4194304,t=4000000000,p=1$MDEyMzQ1Njc4OWFiY2RlZg$MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY";
    let refused = !argon2::verify(huge, b"x");
    t.check(&alloc::format!("argon2id: a string beyond VERIFY_WORK refused ({} ms)", (plat::time_us() - t0) / 1000), refused && plat::time_us() - t0 < 1_000_000);
}

fn misc(t: &mut T) {
    t.eq("b64", b64::encode(b"foobar"), String::from("Zm9vYmFy"));
    t.eq("b64 pad", b64::encode(b"fo"), String::from("Zm8="));
    t.eq("b64 nopad", b64::encode_nopad(b"f"), String::from("Zg"));
    t.eq("b64 url", b64::encode_url(&[0xfb, 0xff]), String::from("-_8"));
    t.eq("b64 decode", b64::decode("Zm9vYmE=").as_deref(), Some(&b"fooba"[..]));
    t.eq("b64 decode nopad", b64::decode("Zm9vYg").as_deref(), Some(&b"foob"[..]));
    t.check("b64 non-canonical", b64::decode("Zh").is_none());
    t.check("ct_eq", crypto::ct_eq(b"abc", b"abc") && !crypto::ct_eq(b"abc", b"abd") && !crypto::ct_eq(b"ab", b"abc"));
}

/// throughput of the bulk primitives (MB/s, the platform clock)
pub fn bench() {
    let data = alloc::vec![0x42u8; 16 << 20];
    let mb = data.len() as f64 / 1e6;
    let time = |name: &str, f: &mut dyn FnMut()| {
        let t0 = plat::time_us();
        f();
        let dt = (plat::time_us() - t0).max(1) as f64 / 1e6;
        plat::write_stdout(alloc::format!("{:<22} {:>8.0} MB/s\n", name, mb / dt).as_bytes());
    };
    time("blake3", &mut || {
        core::hint::black_box(blake3::hash(&data));
    });
    time("sha256", &mut || {
        core::hint::black_box(crypto::sha256(&data));
    });
    time("sha512", &mut || {
        core::hint::black_box(crypto::sha512(&data));
    });
    let key = [7u8; 32];
    let nonce = [9u8; 24];
    let mut buf = data.clone();
    time("xchacha20-poly1305", &mut || {
        core::hint::black_box(aead::x_seal_in_place(&key, &nonce, b"", &mut buf));
    });
    let gcm = crypto::gcm::AesGcm::new(&key[..16]).expect("key");
    time("aes-128-gcm", &mut || {
        core::hint::black_box(gcm.seal_in_place(&[1; 12], b"", &mut buf));
    });
    let t0 = plat::time_us();
    let mut out = [0u8; 32];
    argon2::argon2id(b"password", b"saltsaltsalt", &argon2::Params::INTERACTIVE, &mut out);
    plat::write_stdout(alloc::format!("argon2id 19 MiB t=2     {:>6} ms\n", (plat::time_us() - t0) / 1000).as_bytes());
    let kp = ed25519::Keypair::from_seed(&key);
    let t0 = plat::time_us();
    let s = kp.sign(b"message");
    let t1 = plat::time_us();
    core::hint::black_box(ed25519::verify(&kp.public, b"message", &s));
    let t2 = plat::time_us();
    plat::write_stdout(alloc::format!("ed25519 sign / verify   {:>6} / {} us\n", t1 - t0, t2 - t1).as_bytes());
    // the public-key checks of a TLS handshake with web PKI certificates
    let n: Vec<u8> = (0..256).map(|i| if i == 0 { 0xC5 } else if i == 255 { 0x0B } else { (i * 37) as u8 }).collect();
    let rk = crypto::rsa::PublicKey::new(&n, &[1, 0, 1]).expect("rsa");
    let t0 = plat::time_us();
    core::hint::black_box(rk.verify_pkcs1(crypto::HashAlg::Sha256, &[0; 32], &[0x11; 256]));
    plat::write_stdout(alloc::format!("rsa-2048 verify         {:>6} us\n", plat::time_us() - t0).as_bytes());
    let g = "046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";
    let t0 = plat::time_us();
    core::hint::black_box(crypto::ecdsa::verify(crypto::ecdsa::Curve::P256, &h(g), &[1; 32], &[2; 32], &[3; 32]));
    plat::write_stdout(alloc::format!("ecdsa p-256 verify      {:>6} us\n", plat::time_us() - t0).as_bytes());
}

/// answer the cases of a vector file (tools/crypto_check.py): one case per line,
/// "alg hex hex ..." -> one line "hex" per case ("-" for None)
/// hash ids of the vector lines: 1 SHA-256, 2 SHA-384, 3 SHA-512, 4 SHA-224, 5..8 SHA3-224 / 256 /
/// 384 / 512
pub fn hash_of(id: Option<&u8>) -> Option<crypto::HashAlg> {
    use crypto::HashAlg::*;
    Some(match id? {
        1 => Sha256,
        2 => Sha384,
        3 => Sha512,
        4 => Sha224,
        5 => Sha3_224,
        6 => Sha3_256,
        7 => Sha3_384,
        8 => Sha3_512,
        _ => return None,
    })
}

/// the vector operations of SHA-224, SHA-3, SHAKE, P-384 and ECDSA signing (None: not one of
/// these, or refused)
fn more(alg: &str, args: &[Vec<u8>]) -> Option<Vec<u8>> {
    let arg = |i: usize| args.get(i).map(|v| v.as_slice()).unwrap_or(&[]);
    match alg {
        "sha224" => Some(crypto::sha224(arg(0)).to_vec()),
        "sha3_224" => Some(crypto::sha3_224(arg(0)).to_vec()),
        "sha3_256" => Some(crypto::sha3_256(arg(0)).to_vec()),
        "sha3_384" => Some(crypto::sha3_384(arg(0)).to_vec()),
        "sha3_512" => Some(crypto::sha3_512(arg(0)).to_vec()),
        "shake128" | "shake256" => {
            // data, output length (2 bytes big-endian)
            let mut o = alloc::vec![0u8; u16::from_be_bytes(arg(1).try_into().ok()?) as usize];
            if alg == "shake128" { crypto::shake128(arg(0), &mut o) } else { crypto::shake256(arg(0), &mut o) }
            Some(o)
        }
        "rsapsssign" => {
            // hash n e d p q digest salt -> RSASSA-PSS signature
            let k = crypto::rsa::PrivateKey::from_parts(arg(1), arg(2), arg(3), arg(4), arg(5))?;
            k.sign_pss(hash_of(arg(0).first())?, arg(6), arg(7))
        }
        "mlkemkeygen" | "mlkemseed" | "mlkemencaps" | "mlkemdecaps" => {
            // params (1 ML-KEM-512, 2 768, 3 1024), then seed (64) -> ek || dk; ek m -> ct || key;
            // dk ct -> key
            use crypto::mlkem::{self, Params};
            let p = match arg(0).first()? {
                1 => Params::MlKem512,
                2 => Params::MlKem768,
                3 => Params::MlKem1024,
                _ => return None,
            };
            match alg {
                "mlkemkeygen" => {
                    let (mut ek, dk) = mlkem::keygen(p, &arg(1).try_into().ok()?);
                    ek.extend_from_slice(&dk);
                    Some(ek)
                }
                "mlkemseed" => {
                    // seed ct -> ek || the key decaps gives with the dk of the seed
                    let (mut ek, dk) = mlkem::keygen(p, &arg(1).try_into().ok()?);
                    ek.extend_from_slice(&mlkem::decaps(p, &dk, arg(2))?);
                    Some(ek)
                }
                "mlkemencaps" => mlkem::encaps(p, arg(1), &arg(2).try_into().ok()?).map(|(mut ct, k)| {
                    ct.extend_from_slice(&k);
                    ct
                }),
                _ => mlkem::decaps(p, arg(1), arg(2)).map(|k| k.to_vec()),
            }
        }
        "aesecb" => {
            // dir (0 encrypt, 1 decrypt) key blocks -> the blocks through AES
            let a = crypto::aes::Aes::new(arg(1))?;
            let mut out = arg(2).to_vec();
            if out.len() % 16 != 0 {
                return None;
            }
            for b in out.chunks_exact_mut(16) {
                let mut x = [0u8; 16];
                x.copy_from_slice(b);
                if arg(0).first() == Some(&1) { a.decrypt(&mut x) } else { a.encrypt(&mut x) }
                b.copy_from_slice(&x);
            }
            Some(out)
        }
        "aesecbmct" => {
            // dir key block -> 100 x (key || input || output): AESAVS 6.4.1, the Monte Carlo test
            let dec = arg(0).first() == Some(&1);
            let mut key = arg(1).to_vec();
            let mut input: [u8; 16] = arg(2).try_into().ok()?;
            let mut out = Vec::new();
            for _ in 0..100 {
                let a = crypto::aes::Aes::new(&key)?;
                out.extend_from_slice(&key);
                out.extend_from_slice(&input);
                let (mut prev, mut last) = ([0u8; 16], input);
                for _ in 0..1000 {
                    prev = last;
                    if dec { a.decrypt(&mut last) } else { a.encrypt(&mut last) }
                }
                out.extend_from_slice(&last);
                let mut tail = Vec::from(&prev[..]);
                tail.extend_from_slice(&last);
                let off = tail.len() - key.len();
                for (k, t) in key.iter_mut().zip(&tail[off..]) {
                    *k ^= t;
                }
                input = last;
            }
            Some(out)
        }
        "hashmct" => {
            // kind (2 SHA-2, 3 SHA-3) hash seed -> the 100 checkpoints of ACVP's standard Monte
            // Carlo test
            let h = hash_of(arg(1).first())?;
            let mut seed = arg(2).to_vec();
            let mut out = Vec::new();
            for _ in 0..100 {
                if arg(0).first() == Some(&3) {
                    for _ in 0..1000 {
                        seed = h.digest(&seed);
                    }
                } else {
                    let (mut a, mut b, mut c) = (seed.clone(), seed.clone(), seed.clone());
                    for _ in 3..1003 {
                        let mut m = a;
                        m.extend_from_slice(&b);
                        m.extend_from_slice(&c);
                        (a, b, c) = (b, c, h.digest(&m));
                    }
                    seed = c;
                }
                out.extend_from_slice(&seed);
            }
            Some(out)
        }
        "p384pub" => {
            let k: [u8; 48] = arg(0).try_into().ok()?;
            crypto::p384::secret_from(&k)?;
            Some(crypto::p384::public_key(&k).to_vec())
        }
        "p384ecdh" => crypto::p384::shared(&arg(0).try_into().ok()?, arg(1)).map(|v| v.to_vec()),
        "ecdsapub" => crypto::ecdsa::public_key(curve_of(arg(0))?, arg(1)),
        // curve point digest r||s -> 01 / 00 (ecdsa::verify_p1363)
        "ecdsap1363" => Some(alloc::vec![crypto::ecdsa::verify_p1363(curve_of(arg(0))?, arg(1), arg(2), arg(3)) as u8]),
        // curve der -> r || s (ecdsa::p1363_from_der); r||s -> der (der_from_p1363)
        "ecdsader" => crypto::ecdsa::p1363_from_der(curve_of(arg(0))?, arg(1)),
        "ecdsatoder" => crypto::ecdsa::der_from_p1363(arg(0)),
        // curve point digest der -> 01 / 00: p1363_from_der, then verify_p1363
        "ecdsaderverify" => {
            let c = curve_of(arg(0))?;
            let ok = crypto::ecdsa::p1363_from_der(c, arg(3)).is_some_and(|sig| crypto::ecdsa::verify_p1363(c, arg(1), arg(2), &sig));
            Some(alloc::vec![ok as u8])
        }
        "ecdsasign" => {
            // curve hash(suitevec's ids) secret digest extra -> r || s
            crypto::ecdsa::sign(curve_of(arg(0))?, arg(2), hash_of(arg(1).first())?, arg(3), arg(4))
        }
        _ => None,
    }
}

/// 1 P-256, 2 P-384
fn curve_of(id: &[u8]) -> Option<crypto::ecdsa::Curve> {
    match id.first()? {
        1 => Some(crypto::ecdsa::Curve::P256),
        2 => Some(crypto::ecdsa::Curve::P384),
        _ => None,
    }
}

pub fn vectors(path: &str) -> i32 {
    let Some(text) = plat::read_file(path) else {
        plat::write_stderr(b"coretest: cannot read the vector file\n");
        return 2;
    };
    let text = String::from_utf8_lossy(&text);
    let mut out = String::new();
    for line in text.lines() {
        let mut f = line.split(' ');
        let alg = f.next().unwrap_or("");
        let args: Vec<Vec<u8>> = f.map(|x| unhex(x).unwrap_or_default()).collect();
        let arg = |i: usize| args.get(i).map(|v| v.as_slice()).unwrap_or(&[]);
        let k32 = |i: usize| -> [u8; 32] {
            let mut k = [0u8; 32];
            let a = arg(i);
            k[..a.len().min(32)].copy_from_slice(&a[..a.len().min(32)]);
            k
        };
        let r: Option<Vec<u8>> = match alg {
            "sha256" => Some(crypto::sha256(arg(0)).to_vec()),
            "sha512" => Some(crypto::sha512(arg(0)).to_vec()),
            "hmac256" => Some(crypto::hmac_sha256(arg(0), arg(1)).to_vec()),
            "hmac512" => Some(crypto::hmac_sha512(arg(0), arg(1)).to_vec()),
            "hkdf256" => {
                let mut o = alloc::vec![0u8; arg(3).first().copied().unwrap_or(32) as usize];
                crypto::hkdf_sha256(arg(0), arg(1), arg(2), &mut o);
                Some(o)
            }
            "blake2b" => {
                let mut o = alloc::vec![0u8; arg(2).first().copied().unwrap_or(64) as usize];
                blake2b::blake2b(&mut o, arg(0), &[arg(1)]);
                Some(o)
            }
            "aead" => {
                let mut n = [0u8; 12];
                n.copy_from_slice(arg(1));
                Some(aead::seal(&k32(0), &n, arg(2), arg(3)))
            }
            "x25519" => Some(x25519::x25519(&k32(0), &k32(1)).to_vec()),
            "ed25519pub" => Some(ed25519::Keypair::from_seed(&k32(0)).public.to_vec()),
            "ed25519sign" => Some(ed25519::Keypair::from_seed(&k32(0)).sign(arg(1)).to_vec()),
            "sha384" => Some(crypto::sha384(arg(0)).to_vec()),
            "aesgcm" => {
                let mut n = [0u8; 12];
                n.copy_from_slice(arg(1));
                crypto::gcm::AesGcm::new(arg(0)).map(|g| {
                    let mut d = arg(3).to_vec();
                    let tag = g.seal_in_place(&n, arg(2), &mut d);
                    d.extend_from_slice(&tag);
                    d
                })
            }
            "aesgcmopen" => {
                let mut n = [0u8; 12];
                n.copy_from_slice(arg(1));
                let ct = arg(3);
                crypto::gcm::AesGcm::new(arg(0)).and_then(|g| {
                    let (body, tag) = ct.split_at(ct.len() - 16);
                    let mut t = [0u8; 16];
                    t.copy_from_slice(tag);
                    let mut d = body.to_vec();
                    g.open_in_place(&n, arg(2), &mut d, &t).then_some(d)
                })
            }
            "rsapkcs1" | "rsapss" => {
                // n e hash(1=256,2=384,3=512) digest sig
                let h = match arg(2).first() {
                    Some(2) => crypto::HashAlg::Sha384,
                    Some(3) => crypto::HashAlg::Sha512,
                    _ => crypto::HashAlg::Sha256,
                };
                let ok = crypto::rsa::PublicKey::new(arg(0), arg(1)).is_some_and(|k| {
                    if alg == "rsapkcs1" { k.verify_pkcs1(h, arg(3), arg(4)) } else { k.verify_pss(h, arg(3), arg(4), Some(h.len())) }
                });
                Some(alloc::vec![ok as u8])
            }
            "p256pub" => Some(crypto::p256::public_key(&k32(0)).to_vec()),
            "p256ecdh" => crypto::p256::shared(&k32(0), arg(1)).map(|v| v.to_vec()),
            "ecdsa" => {
                // curve(1=P-256, 2=P-384) point digest r s
                let c = if arg(0).first() == Some(&2) { crypto::ecdsa::Curve::P384 } else { crypto::ecdsa::Curve::P256 };
                Some(alloc::vec![crypto::ecdsa::verify(c, arg(1), arg(2), arg(3), arg(4)) as u8])
            }
            "ed448verify" => {
                // a signature of another length verifies nothing
                let (mut k, mut s) = ([0u8; 57], [0u8; 114]);
                let ok = arg(0).len() == 57 && arg(2).len() == 114 && {
                    k.copy_from_slice(arg(0));
                    s.copy_from_slice(arg(2));
                    crypto::ed448::verify(&k, arg(1), &s)
                };
                Some(alloc::vec![ok as u8])
            }
            "ed25519verify" => {
                let mut s = [0u8; 64];
                s.copy_from_slice(arg(2));
                Some(alloc::vec![ed25519::verify(&k32(0), arg(1), &s) as u8])
            }
            // the operations of tools/wycheproof_check.py and tools/limbo_check.py
            _ => more(alg, &args).or_else(|| crate::suitevec::op(alg, &args)),
        };
        out.push_str(&r.map_or(String::from("-"), |v| hex(&v)));
        out.push('\n');
    }
    plat::write_stdout(out.as_bytes());
    0
}

/// the primitives of WPA2 / WPA3: SHA-1, HMAC-SHA1, PBKDF2-HMAC-SHA1, AES key wrap, AES-CMAC
fn wpa(t: &mut T) {
    t.eq("sha1 empty", hex(&crypto::sha1(b"")), String::from("da39a3ee5e6b4b0d3255bfef95601890afd80709"));
    t.eq("sha1 abc", hex(&crypto::sha1(b"abc")), String::from("a9993e364706816aba3e25717850c26c9cd0d89d"));
    t.eq("sha1 448 bits", hex(&crypto::sha1(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")), String::from("84983e441c3bd26ebaae4aa1f95129e5e54670f1"));
    let mut s = crypto::Sha1::new();
    let chunk = [b'a'; 1000];
    for _ in 0..1000 {
        s.update(&chunk);
    }
    t.eq("sha1 million a", hex(&s.finalize()), String::from("34aa973cd4c4daa4f61eeb2bdbad27316534016f"));
    // streaming in odd pieces equals one shot (block boundaries, the 56-byte padding edge)
    let data: Vec<u8> = (0..300u32).map(|i| (i * 11 + 5) as u8).collect();
    for n in [55usize, 56, 63, 64, 65, 300] {
        let mut s = crypto::Sha1::new();
        for c in data[..n].chunks(7) {
            s.update(c);
        }
        t.eq(&alloc::format!("sha1 pieces {}", n), s.finalize(), crypto::sha1(&data[..n]));
    }
    t.eq("hmac-sha1 rfc2202 1", hex(&crypto::hmac_sha1(&[0x0b; 20], b"Hi There")), String::from("b617318655057264e28bc0b6fb378c8ef146be00"));
    t.eq("hmac-sha1 rfc2202 2", hex(&crypto::hmac_sha1(b"Jefe", b"what do ya want for nothing?")), String::from("effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"));
    t.eq("hmac-sha1 long key", hex(&crypto::hmac_sha1(&[0xaa; 80], b"Test Using Larger Than Block-Size Key - Hash Key First")), String::from("aa4ae5e15272d00e95705637ce8a3b55ed402112"));
    let mut dk = [0u8; 20];
    for (c, want) in [(1u32, "0c60c80f961f0e71f3a9b524af6012062fe037a6"), (2, "ea6c014dc72d6f8ccd1ed92ace1d41f0d8de8957"), (4096, "4b007901b765489abead49d926f721d065a429c1")] {
        crypto::pbkdf2_sha1(b"password", b"salt", c, &mut dk);
        t.eq(&alloc::format!("pbkdf2-sha1 rfc6070 c={}", c), hex(&dk), String::from(want));
    }
    // the PSK of WPA2-Personal: 4096 rounds, 256 bits (IEEE 802.11-2020 J.4)
    let mut psk = [0u8; 32];
    crypto::pbkdf2_sha1(b"password", b"IEEE", 4096, &mut psk);
    t.eq("psk J.4 1", hex(&psk), String::from("f42c6fc52df0ebef9ebb4b90b38a5f902e83fe1b135a70e23aed762e9710a12e"));
    crypto::pbkdf2_sha1(b"ThisIsAPassword", b"ThisIsASSID", 4096, &mut psk);
    t.eq("psk J.4 2", hex(&psk), String::from("0dc0d6eb90555ed6419756b9a15ec3e3209b63df707dd508d14581f8982721af"));
    // the generic PBKDF2 gives the same as the one of SHA-256 already there
    let (mut a, mut b) = ([0u8; 40], [0u8; 40]);
    crypto::pbkdf2::<crypto::Sha256>(b"pw", b"salty", 3, &mut a);
    crypto::pbkdf2_sha256(b"pw", b"salty", 3, &mut b);
    t.eq("pbkdf2 generic", a, b);
    // RFC 3394 4.1: a 128-bit key under a 128-bit KEK
    let kek = h("000102030405060708090a0b0c0d0e0f");
    let wrapped = crypto::aes_wrap(&kek, &h("00112233445566778899aabbccddeeff"));
    t.eq("aes key wrap rfc3394 4.1", wrapped.as_deref().map(hex), Some(String::from("1fa68b0a8112b447aef34bd8fb5a7b829d3e862371d2cfe5")));
    if let Some(w) = wrapped {
        t.eq("aes key unwrap", crypto::aes_unwrap(&kek, &w).map(|v| hex(&v)), Some(String::from("00112233445566778899aabbccddeeff")));
        let mut bad = w.clone();
        bad[9] ^= 1;
        t.check("aes key unwrap refuses a changed one", crypto::aes_unwrap(&kek, &bad).is_none());
    }
    let long: Vec<u8> = (0..48u8).collect();
    t.eq("aes key wrap round trip", crypto::aes_wrap(&kek, &long).and_then(|w| crypto::aes_unwrap(&kek, &w)), Some(long.clone()));
    t.check("aes key wrap wants whole blocks", crypto::aes_wrap(&kek, &long[..20]).is_none() && crypto::aes_wrap(&kek, &long[..8]).is_none());
    // RFC 4493 4: AES-CMAC with AES-128
    let k = h("2b7e151628aed2a6abf7158809cf4f3c");
    let m = h("6bc1bee22e409f96e93d7e117393172aae2d8a571e03ac9c9eb76fac45af8e5130c81c46a35ce411e5fbc1191a0a52eff69f2445df4f9b17ad2b417be66c3710");
    for (n, want) in [(0usize, "bb1d6929e95937287fa37d129b756746"), (16, "070a16b46b4d4144f79bdd9dd04a287c"), (40, "dfa66747de9ae63030ca32611497c827"), (64, "51f0bebf7e3b9d92fc49741779363cfe")] {
        t.eq(&alloc::format!("aes-cmac rfc4493 {} bytes", n), crypto::cmac_aes(&k, &m[..n]).map(|c| hex(&c)), Some(String::from(want)));
    }
    t.check("aes-cmac wants a 128-bit key", crypto::cmac_aes(&k[..15], b"x").is_none());
}

/// the primitives of RADIUS: MD5 (RFC 1321) and HMAC-MD5 (RFC 2104 / 2202)
fn md5(t: &mut T) {
    // RFC 1321 A.5
    let suite: [(&str, &str); 7] = [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        ("abcdefghijklmnopqrstuvwxyz", "c3fcd3d76192e4007dfb496cca67e13b"),
        ("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789", "d174ab98d277d9f5a5611c2c9f419d9f"),
        ("12345678901234567890123456789012345678901234567890123456789012345678901234567890", "57edf4a22be3c955ac49da2e2107b67a"),
    ];
    for (m, want) in suite {
        t.eq(&alloc::format!("md5 rfc1321 \"{}\"", m), hex(&crypto::md5(m.as_bytes())), String::from(want));
    }
    // streaming in odd pieces equals one shot (block boundaries, the 56-byte padding edge)
    let data: Vec<u8> = (0..300u32).map(|i| (i * 13 + 7) as u8).collect();
    for n in [0usize, 55, 56, 57, 63, 64, 65, 119, 120, 300] {
        let mut s = crypto::Md5::new();
        for c in data[..n].chunks(5) {
            s.update(c);
        }
        t.eq(&alloc::format!("md5 pieces {}", n), s.finalize(), crypto::md5(&data[..n]));
    }
    t.eq("md5 parts", crypto::md5_parts(&[b"message", b" ", b"digest"]), crypto::md5(b"message digest"));
    let mut s = crypto::Md5::new();
    let chunk = [b'a'; 1000];
    for _ in 0..1000 {
        s.update(&chunk);
    }
    t.eq("md5 million a", hex(&s.finalize()), String::from("7707d6ae4e027c70eea2a935c2296f21"));
    // RFC 2202 2: the seven test cases of HMAC-MD5 (case 1 is also the example of RFC 2104)
    let cases: [(Vec<u8>, Vec<u8>, &str); 7] = [
        (alloc::vec![0x0b; 16], b"Hi There".to_vec(), "9294727a3638bb1c13f48ef8158bfc9d"),
        (b"Jefe".to_vec(), b"what do ya want for nothing?".to_vec(), "750c783e6ab0b503eaa86e310a5db738"),
        (alloc::vec![0xaa; 16], alloc::vec![0xdd; 50], "56be34521d144c88dbb8c733f0e8b3f6"),
        ((1..=25u8).collect(), alloc::vec![0xcd; 50], "697eaf0aca3a3aea3a75164746ffaa79"),
        (alloc::vec![0x0c; 16], b"Test With Truncation".to_vec(), "56461ef2342edc00f9bab995690efd4c"),
        (alloc::vec![0xaa; 80], b"Test Using Larger Than Block-Size Key - Hash Key First".to_vec(), "6b1ab7fe4bd7bf8f0b62e6ce61b9d0cd"),
        (alloc::vec![0xaa; 80], b"Test Using Larger Than Block-Size Key and Larger Than One Block-Size Data".to_vec(), "6f630fad67cda0ee1fb1f562db3aa53e"),
    ];
    for (i, (k, d, want)) in cases.iter().enumerate() {
        t.eq(&alloc::format!("hmac-md5 rfc2202 {}", i + 1), hex(&crypto::hmac_md5(k, d)), String::from(*want));
    }
    // the generic HMAC over Md5 is the same
    let mut m = crypto::Hmac::<crypto::Md5>::new(b"Jefe");
    m.update(b"what do ya ");
    m.update(b"want for nothing?");
    let mut out = [0u8; 16];
    m.finish_into(&mut out);
    t.eq("hmac-md5 in pieces", out, crypto::hmac_md5(b"Jefe", b"what do ya want for nothing?"));
}

fn a57(s: &str) -> [u8; 57] {
    let mut a = [0u8; 57];
    a.copy_from_slice(&h(s));
    a
}

/// Ed448 (RFC 8032 5.2): the vectors of 7.4, forgeries, non-canonical encodings, contexts
fn ed448(t: &mut T) {
    use crypto::ed448;
    for (seed, public, msg, ctx, sig) in [
        // Blank
        ("6c82a562cb808d10d632be89c8513ebf6c929f34ddfa8c9f63c9960ef6e348a3528c8a3fcc2f044e39a3fc5b94492f8f032e7549a20098f95b", "5fd7449b59b461fd2ce787ec616ad46a1da1342485a70e1f8a0ea75d80e96778edf124769b46c7061bd6783df1e50f6cd1fa1abeafe8256180",
         "", "",
         "533a37f6bbe457251f023c0d88f976ae2dfb504a843e34d2074fd823d41a591f2b233f034f628281f2fd7a22ddd47d7828c59bd0a21bfd3980ff0d2028d4b18a9df63e006c5d1c2d345b925d8dc00b4104852db99ac5c7cdda8530a113a0f4dbb61149f05a7363268c71d95808ff2e652600"),
        // 1 octet
        ("c4eab05d357007c632f3dbb48489924d552b08fe0c353a0d4a1f00acda2c463afbea67c5e8d2877c5e3bc397a659949ef8021e954e0a12274e", "43ba28f430cdff456ae531545f7ecd0ac834a55d9358c0372bfa0c6c6798c0866aea01eb00742802b8438ea4cb82169c235160627b4c3a9480",
         "03", "",
         "26b8f91727bd62897af15e41eb43c377efb9c610d48f2335cb0bd0087810f4352541b143c4b981b7e18f62de8ccdf633fc1bf037ab7cd779805e0dbcc0aae1cbcee1afb2e027df36bc04dcecbf154336c19f0af7e0a6472905e799f1953d2a0ff3348ab21aa4adafd1d234441cf807c03a00"),
        // 1 octet (with context)
        ("c4eab05d357007c632f3dbb48489924d552b08fe0c353a0d4a1f00acda2c463afbea67c5e8d2877c5e3bc397a659949ef8021e954e0a12274e", "43ba28f430cdff456ae531545f7ecd0ac834a55d9358c0372bfa0c6c6798c0866aea01eb00742802b8438ea4cb82169c235160627b4c3a9480",
         "03", "666f6f",
         "d4f8f6131770dd46f40867d6fd5d5055de43541f8c5e35abbcd001b32a89f7d2151f7647f11d8ca2ae279fb842d607217fce6e042f6815ea000c85741de5c8da1144a6a1aba7f96de42505d7a7298524fda538fccbbb754f578c1cad10d54d0d5428407e85dcbc98a49155c13764e66c3c00"),
        // 11 octets
        ("cd23d24f714274e744343237b93290f511f6425f98e64459ff203e8985083ffdf60500553abc0e05cd02184bdb89c4ccd67e187951267eb328", "dcea9e78f35a1bf3499a831b10b86c90aac01cd84b67a0109b55a36e9328b1e365fce161d71ce7131a543ea4cb5f7e9f1d8b00696447001400",
         "0c3e544074ec63b0265e0c", "",
         "1f0a8888ce25e8d458a21130879b840a9089d999aaba039eaf3e3afa090a09d389dba82c4ff2ae8ac5cdfb7c55e94d5d961a29fe0109941e00b8dbdeea6d3b051068df7254c0cdc129cbe62db2dc957dbb47b51fd3f213fb8698f064774250a5028961c9bf8ffd973fe5d5c206492b140e00"),
        // 12 octets
        ("258cdd4ada32ed9c9ff54e63756ae582fb8fab2ac721f2c8e676a72768513d939f63dddb55609133f29adf86ec9929dccb52c1c5fd2ff7e21b", "3ba16da0c6f2cc1f30187740756f5e798d6bc5fc015d7c63cc9510ee3fd44adc24d8e968b6e46e6f94d19b945361726bd75e149ef09817f580",
         "64a65f3cdedcdd66811e2915", "",
         "7eeeab7c4e50fb799b418ee5e3197ff6bf15d43a14c34389b59dd1a7b1b85b4ae90438aca634bea45e3a2695f1270f07fdcdf7c62b8efeaf00b45c2c96ba457eb1a8bf075a3db28e5c24f6b923ed4ad747c3c9e03c7079efb87cb110d3a99861e72003cbae6d6b8b827e4e6c143064ff3c00"),
        // 13 octets
        ("7ef4e84544236752fbb56b8f31a23a10e42814f5f55ca037cdcc11c64c9a3b2949c1bb60700314611732a6c2fea98eebc0266a11a93970100e", "b3da079b0aa493a5772029f0467baebee5a8112d9d3a22532361da294f7bb3815c5dc59e176b4d9f381ca0938e13c6c07b174be65dfa578e80",
         "64a65f3cdedcdd66811e2915e7", "",
         "6a12066f55331b6c22acd5d5bfc5d71228fbda80ae8dec26bdd306743c5027cb4890810c162c027468675ecf645a83176c0d7323a2ccde2d80efe5a1268e8aca1d6fbc194d3f77c44986eb4ab4177919ad8bec33eb47bbb5fc6e28196fd1caf56b4e7e0ba5519234d047155ac727a1053100"),
        // 64 octets
        ("d65df341ad13e008567688baedda8e9dcdc17dc024974ea5b4227b6530e339bff21f99e68ca6968f3cca6dfe0fb9f4fab4fa135d5542ea3f01", "df9705f58edbab802c7f8363cfe5560ab1c6132c20a9f1dd163483a26f8ac53a39d6808bf4a1dfbd261b099bb03b3fb50906cb28bd8a081f00",
         "bd0f6a3747cd561bdddf4640a332461a4a30a12a434cd0bf40d766d9c6d458e5512204a30c17d1f50b5079631f64eb3112182da3005835461113718d1a5ef944", "",
         "554bc2480860b49eab8532d2a533b7d578ef473eeb58c98bb2d0e1ce488a98b18dfde9b9b90775e67f47d4a1c3482058efc9f40d2ca033a0801b63d45b3b722ef552bad3b4ccb667da350192b61c508cf7b6b5adadc2c8d9a446ef003fb05cba5f30e88e36ec2703b349ca229c2670833900"),
        // 256 octets
        ("2ec5fe3c17045abdb136a5e6a913e32ab75ae68b53d2fc149b77e504132d37569b7e766ba74a19bd6162343a21c8590aa9cebca9014c636df5", "79756f014dcfe2079f5dd9e718be4171e2ef2486a08f25186f6bff43a9936b9bfe12402b08ae65798a3d81e22e9ec80e7690862ef3d4ed3a00",
         "15777532b0bdd0d1389f636c5f6b9ba734c90af572877e2d272dd078aa1e567cfa80e12928bb542330e8409f3174504107ecd5efac61ae7504dabe2a602ede89e5cca6257a7c77e27a702b3ae39fc769fc54f2395ae6a1178cab4738e543072fc1c177fe71e92e25bf03e4ecb72f47b64d0465aaea4c7fad372536c8ba516a6039c3c2a39f0e4d832be432dfa9a706a6e5c7e19f397964ca4258002f7c0541b590316dbc5622b6b2a6fe7a4abffd96105eca76ea7b98816af0748c10df048ce012d901015a51f189f3888145c03650aa23ce894c3bd889e030d565071c59f409a9981b51878fd6fc110624dcbcde0bf7a69ccce38fabdf86f3bef6044819de11", "",
         "c650ddbb0601c19ca11439e1640dd931f43c518ea5bea70d3dcde5f4191fe53f00cf966546b72bcc7d58be2b9badef28743954e3a44a23f880e8d4f1cfce2d7a61452d26da05896f0a50da66a239a8a188b6d825b3305ad77b73fbac0836ecc60987fd08527c1a8e80d5823e65cafe2a3d00"),
        // 1023 octets
        ("872d093780f5d3730df7c212664b37b8a0f24f56810daa8382cd4fa3f77634ec44dc54f1c2ed9bea86fafb7632d8be199ea165f5ad55dd9ce8", "a81b2e8a70a5ac94ffdbcc9badfc3feb0801f258578bb114ad44ece1ec0e799da08effb81c5d685c0c56f64eecaef8cdf11cc38737838cf400",
         "6ddf802e1aae4986935f7f981ba3f0351d6273c0a0c22c9c0e8339168e675412a3debfaf435ed651558007db4384b650fcc07e3b586a27a4f7a00ac8a6fec2cd86ae4bf1570c41e6a40c931db27b2faa15a8cedd52cff7362c4e6e23daec0fbc3a79b6806e316efcc7b68119bf46bc76a26067a53f296dafdbdc11c77f7777e972660cf4b6a9b369a6665f02e0cc9b6edfad136b4fabe723d2813db3136cfde9b6d044322fee2947952e031b73ab5c603349b307bdc27bc6cb8b8bbd7bd323219b8033a581b59eadebb09b3c4f3d2277d4f0343624acc817804728b25ab797172b4c5c21a22f9c7839d64300232eb66e53f31c723fa37fe387c7d3e50bdf9813a30e5bb12cf4cd930c40cfb4e1fc622592a49588794494d56d24ea4b40c89fc0596cc9ebb961c8cb10adde976a5d602b1c3f85b9b9a001ed3c6a4d3b1437f52096cd1956d042a597d561a596ecd3d1735a8d570ea0ec27225a2c4aaff26306d1526c1af3ca6d9cf5a2c98f47e1c46db9a33234cfd4d81f2c98538a09ebe76998d0d8fd25997c7d255c6d66ece6fa56f11144950f027795e653008f4bd7ca2dee85d8e90f3dc315130ce2a00375a318c7c3d97be2c8ce5b6db41a6254ff264fa6155baee3b0773c0f497c573f19bb4f4240281f0b1f4f7be857a4e59d416c06b4c50fa09e1810ddc6b1467baeac5a3668d11b6ecaa901440016f389f80acc4db977025e7f5924388c7e340a732e554440e76570f8dd71b7d640b3450d1fd5f0410a18f9a3494f707c717b79b4bf75c98400b096b21653b5d217cf3565c9597456f70703497a078763829bc01bb1cbc8fa04eadc9a6e3f6699587a9e75c94e5bab0036e0b2e711392cff0047d0d6b05bd2a588bc109718954259f1d86678a579a3120f19cfb2963f177aeb70f2d4844826262e51b80271272068ef5b3856fa8535aa2a88b2d41f2a0e2fda7624c2850272ac4a2f561f8f2f7a318bfd5caf9696149e4ac824ad3460538fdc25421beec2cc6818162d06bbed0c40a387192349db67a118bada6cd5ab0140ee273204f628aad1c135f770279a651e24d8c14d75a6059d76b96a6fd857def5e0b354b27ab937a5815d16b5fae407ff18222c6d1ed263be68c95f32d908bd895cd76207ae726487567f9a67dad79abec316f683b17f2d02bf07e0ac8b5bc6162cf94697b3c27cd1fea49b27f23ba2901871962506520c392da8b6ad0d99f7013fbc06c2c17a569500c8a7696481c1cd33e9b14e40b82e79a5f5db82571ba97bae3ad3e0479515bb0e2b0f3bfcd1fd33034efc6245eddd7ee2086ddae2600d8ca73e214e8c2b0bdb2b047c6a464a562ed77b73d2d841c4b34973551257713b753632efba348169abc90a68f42611a40126d7cb21b58695568186f7e569d2ff0f9e745d0487dd2eb997cafc5abf9dd102e62ff66cba87", "",
         "e301345a41a39a4d72fff8df69c98075a0cc082b802fc9b2b6bc503f926b65bddf7f4c8f1cb49f6396afc8a70abe6d8aef0db478d4c6b2970076c6a0484fe76d76b3a97625d79f1ce240e7c576750d295528286f719b413de9ada3e8eb78ed573603ce30d8bb761785dc30dbc320869e1a00"),    ] {
        let kp = ed448::Keypair::from_seed(&a57(seed));
        t.eq("ed448 public", hex(&kp.public), String::from(public));
        let (m, c) = (h(msg), h(ctx));
        let s = kp.sign_ctx(&m, &c).unwrap_or([0; 114]);
        t.eq("ed448 signature", hex(&s), String::from(sig));
        t.check("ed448 verify", ed448::verify_ctx(&kp.public, &m, &c, &s));
        let mut bad = s;
        bad[10] ^= 4;
        t.check("ed448 forged R", !ed448::verify_ctx(&kp.public, &m, &c, &bad));
        let mut bad = s;
        bad[70] ^= 1;
        t.check("ed448 forged S", !ed448::verify_ctx(&kp.public, &m, &c, &bad));
        t.check("ed448 other message", !ed448::verify_ctx(&kp.public, b"x", &c, &s));
        t.check("ed448 other context", !ed448::verify_ctx(&kp.public, &m, b"bar", &s));
    }
    let kp = ed448::Keypair::from_seed(&[7u8; 57]);
    let s = kp.sign(b"m");
    t.check("ed448 own signature", ed448::verify(&kp.public, b"m", &s));
    t.check("ed448 empty context is the default", kp.sign_ctx(b"m", &[]) == Some(s));
    t.check("ed448 context over 255 bytes", kp.sign_ctx(b"m", &[0u8; 256]).is_none() && !ed448::verify_ctx(&kp.public, b"m", &[0u8; 256], &s));
    // S + L (non-canonical) must be rejected
    let l = h("f34458ab92c27823558fc58d72c26c219036d6ae49db4ec4e923ca7cffffffffffffffffffffffffffffffffffffffffffffffffffffff3f00");
    let mut big = s;
    let mut carry = 0u16;
    for i in 0..57 {
        let v = big[57 + i] as u16 + l[i] as u16 + carry;
        big[57 + i] = v as u8;
        carry = v >> 8;
    }
    t.check("ed448 S + L rejected", carry == 0 && !ed448::verify(&kp.public, b"m", &big));
    // a non-canonical public key (y = p), a key with bits set in the last byte, R the same
    let p = h("fffffffffffffffffffffffffffffffffffffffffffffffffffffffffeffffffffffffffffffffffffffffffffffffffffffffffffffffff00");
    t.check("ed448 y = p rejected", !ed448::valid_public_key(&a57(&hex(&p))));
    let mut pk = kp.public;
    pk[56] |= 1;
    t.check("ed448 key with bit 448 rejected", !ed448::valid_public_key(&pk));
    let mut bad = s;
    bad[56] |= 0x40;
    t.check("ed448 R with bit 454 rejected", !ed448::verify(&kp.public, b"m", &bad));
    // the identity (y = 1) is a valid point; as a key it verifies nothing kp signed
    let mut id = [0u8; 57];
    id[0] = 1;
    t.check("ed448 the identity as key", ed448::valid_public_key(&id) && !ed448::verify(&id, b"m", &s));
}
