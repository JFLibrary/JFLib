# External test suites -- Wycheproof, ACVP, x509-limbo, tlsfuzzer, TLS-Anvil, Pebble, Brotli's test data, http-state, DNS against dig and Unbound, DNSSEC and DANE against delv and OpenSSL, mDNS against Avahi, SSH against OpenSSH and ssh-audit, HTTP/2 against curl, Node, Python's hpack and h2spec, QUIC and HTTP/3 against aioquic, OpenSSL and pylsqpack, WebSocket against Node's ws, Python's websockets and the Autobahn|Testsuite, SerenityOS's images

Four adversarial suites that found bugs in OpenSSL, Go, Java, BouncyCastle, GnuTLS, NSS and
others, and NIST's conformance vectors (ACVP, which FIPS validations are tested with), run
against JFLib's own crypto (`lib/crypto`), certificate code (`lib/x509`, the crate jflib-x509)
and TLS (`lib/netio/tls`). None is in git: each tool fetches its pinned commit on the first run,
Wycheproof, ACVP and limbo into `build/vectors/` (`tools/suite_fetch.py`, read as JSON only),
tlsfuzzer into `build/tlsfuzzer/`, TLS-Anvil with its Java and Maven into `build/tlsanvil/`.

```
python build_rs.py app coretest --target linux
python tools/wycheproof_check.py      # C2SP/wycheproof @ 65ca494727a5: 79 files, 24 MB
python tools/acvp_check.py            # usnistgov/ACVP-Server @ 975de31eb83d: 11 files, 15 MB
python tools/limbo_check.py           # C2SP/x509-limbo @ b12423782a88: limbo.json, 42 MB
python tools/limbo_check.py --system  # ... through the system's checks (Windows, macOS; Linux: verify_chain)
python tools/tls_web_check.py --internet-only   # badssl.com through Trust::System
python tools/tlsfuzzer_check.py       # tlsfuzzer @ 51aad6e9ae42, tlslite-ng @ 7e95ea1a86c0: netio's TLS 1.3 server
python tools/tlsanvil_check.py        # TLS-Anvil @ c1762f4 (Temurin 21, Maven 3.9.9; 850 MB): netio's TLS client
python tools/tlsanvil_check.py --server   # ... netio's TLS 1.3 server (RSA certificate)
python tools/pebble_check.py          # Pebble v2.10.1 (Let's Encrypt's ACME test server; 7 MB): netio::acme
python tools/brotli_check.py --vectors   # google/brotli @ 717514a67b3f: tests/testdata without bb.binast, 3.4 MB
python tools/cookie_check.py          # abarth/http-state @ 155e45c6168e: 222 cookie tests (28 KB) through netio's client
python tools/dns_check.py             # netio::dns against dig: systemd-resolved, public DoT/DoH, a local Unbound
python tools/dnssec_check.py          # DNSSEC against delv (zones of the internet; zones signed by BIND and ldns, also against Unbound), DANE against openssl s_client
python tools/mdns_check.py            # netio::mdns against Avahi (getent through nss-mdns; avahi-browse, avahi-publish)
python tools/ssh_check.py             # netio::ssh's client against OpenSSH's sshd, OpenSSH's ssh against netpkt::ssh's core, ssh-audit 3.9 (PyPI, 0.3 MB)
python tools/h2_check.py              # netio's HTTP/2 against curl, Node's http2 (both ways), Python's hpack (PyPI, 0.1 MB), h2spec (Docker, 32 MB)
python tools/quic_check.py            # netio's QUIC and HTTP/3 against aioquic 1.9.2 (both ways; PyPI with pylsqpack 1.1.3, pinned, into build/py-aioquic-VERSIONS-PLATFORM-PYTHON: delete that folder for a fresh install; 14 MB), OpenSSL 3.5's s_client -quic (without it, or built without -trace, left out and named as known: --only openssl asks for it), pylsqpack (QPACK both ways)
python tools/ws_check.py --autobahn   # netio::ws (permessage-deflate on) against Node's ws, Python's websockets, the Autobahn|Testsuite 25.10.1 (Docker, 390 MB)
python tools/jp2_check.py             # SerenityOS @ 835d22663feb: its JPEG 2000 test images (49 files, 1.4 MB): lib/img_jp2
python tools/jbig2_check.py           # SerenityOS @ 835d22663feb: its JBIG2 test files (111 + 5 images, 2.4 MB): lib/img_jbig2
```

Wycheproof, ACVP and limbo turn each case into a `coretest --vectors` line (the operations are
in `apps/coretest/src/suitevec.rs` and `crypto.rs`) and exit with 1 on a failure. Options: `--only` / `--id` to
filter, `--acceptable` (Wycheproof), `--list` and `--show ID` (limbo), `--target win`.
tlsfuzzer and TLS-Anvil talk to `coretest` over TCP (sections below).

## Results (2026-11-24; Linux x86-64)

| Suite | Cases | Pass | Fail | Skipped | Time |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wycheproof (2026-11-29: Ed448) | 18 900 | 18 619 | 0 | 281 | 15 s |
| ACVP | 13 199 | 3 608 | 0 | 9 591 | 2 s |
| x509-limbo | 9 807 | 9 721 | 27 (+14 optional) | 45 | 10 s |
| tlsfuzzer | 57 scripts | 43 scripts (2 903 probes, 530 failing as expected) | 0 | 14 scripts | 63 s |
| TLS-Anvil (client) | 232 tests | 192 | 2 (TLS-Anvil's own) | 38 | 85 s |
| TLS-Anvil (server) | 289 tests | 123 | 0 | 166 | 9 min |
| Pebble (ACME) | 29 checks | 29 | 0 | 0 | 40 s |
| Brotli's test data (2026-11-27) | 45 streams, 23 originals | 68 | 0 | 0 | 26 s |
| http-state cookies (2026-11-28) | 222 | 217 | 0 (5 known) | 0 | 9 s |
| DNS against dig and Unbound (2026-11-29) | 70 | 70 | 0 | 0 | 7 s |
| DNSSEC and DANE against delv and OpenSSL (2026-11-29) | 42 of the internet, 864 of 108 signed zones | 867 | 0 | 39 known | 3 min |
| mDNS against Avahi (2026-12-03) | 16 | 16 | 0 | 0 | 40 s |
| SSH against OpenSSH 10.2 and ssh-audit (2026-12-03) | 181 | 181 | 0 | 0 | 5 min |
| HTTP/2 against curl 8.18, Node 22, Python's hpack and h2spec (2026-12-05) | 25, h2spec 146 + 146 | 25, h2spec 146 + 145 | 0 | 1 known | 40 s |
| QUIC and HTTP/3 against aioquic 1.9.2, OpenSSL 3.5 and pylsqpack (2026-12-05) | 35 (QPACK: 1 600 lists) | 35 | 0 | 0 | 2 min |
| WebSocket against Node's ws and Python's websockets (2026-12-03) | 34 pairs of settings, 68 checks | 68 | 0 | 0 | 3 s |
| Autobahn\|Testsuite (2026-12-03): netio's server, netio's client | 517 + 517 | 510 + 510 (4 + 4 non-strict, 3 + 3 informational) | 0 | 0 | 13 + 8 min |

Not one primitive in `lib/crypto` failed. The 15 Wycheproof failures of the first run were all
in netio's DER decoding of ECDSA signatures and are fixed (below). The limbo failures that changed what netio accepts (17 in
the first run) are fixed too; what is left are RFC 5280 / CA/B profile checks that netio does
not do, two deliberate differences and two resource limits (below).

Negative control (first run): with every expected result inverted, all non-acceptable cases flip (Wycheproof
10 133 fail, limbo 9 690 fail), so the harnesses do detect differences.

## Wycheproof

Each case goes through the API JFLib's programs call:

| Family | Path |
| --- | --- |
| X25519 (incl. low-order points) | `x25519::shared` |
| Ed25519 (strict) | `x509::Cert::verify` -> `ed25519::verify` |
| Ed448 (strict; 87 cases) | `ed448::verify` (X.509 has no Ed448 keys) |
| ECDSA P-256 / P-384, DER (SHA-2 and SHA-3) | `x509::Cert::verify` (netio decodes Ecdsa-Sig-Value) -> `ecdsa::verify`; and `ecdsa::p1363_from_der` -> `verify_p1363`, which must give the same answer |
| ECDSA P-256 / P-384, P1363 | `ecdsa::verify_p1363` (a signature of another length is refused there) |
| ECDH P-256 / P-384 (raw points) | `p256::shared` / `p384::shared` |
| AES-GCM | `gcm::AesGcm` seal and open (12-byte nonce, 16-byte tag, AES-128 / 192 / 256) |
| ChaCha20-Poly1305, XChaCha20-Poly1305 | `aead::seal` / `open`, `x_seal` / `x_open` |
| RSA PKCS #1 v1.5 (SHA-224, SHA-2, SHA-3) | `x509::Cert::verify` -> `rsa::PublicKey::verify_pkcs1`; signing: `rsa::PrivateKey::sign_pkcs1` |
| RSA-PSS | `x509::Cert::verify` -> `verify_pss` with the group's salt length |
| HKDF, HMAC (SHA-1 / 224 / 256 / 384 / 512, SHA3-224 / 256 / 384 / 512) | `hmac::hkdf_extract` / `hkdf_expand`, `Hmac<H>` |
| ML-KEM-512 / 768 / 1024 | `mlkem::keygen` from the seed, `encaps` (with FIPS 203's modulus check), `decaps` (the expanded key's hash check, implicit rejection) |

### Fixed: ECDSA DER decoding in netio (the 15 failures of the first run)

`netio::x509::Cert::verify` decodes the signature of certificates and of TLS
CertificateVerify. It accepted two non-DER encodings of a valid signature, in all five DER
files; it now refuses bytes after the SEQUENCE and in it after s, and takes r and s only in the
shortest form of a non-negative INTEGER (`der_unsigned`, now in `lib/x509/lib.rs`). The first
run's lines (in `lib/netio/x509.rs`, where the code was then):

| Wycheproof comment | tcId | Responsible |
| --- | --- | --- |
| appending unused 0's to sequence [r, s] | 25 (P-384/SHA-512: 26) | `x509.rs:486`: `Der::new(sig).seq()?` never checks that nothing follows the SEQUENCE |
| prepending 0's to r | 84 (P-384/SHA-512: 85) | `x509.rs:489` checks only the sign bit of r and s; a non-minimal INTEGER (`00` before a byte < 0x80) passes, and `unsigned()` (`x509.rs:348`) strips any number of zeros |
| prepending 0's to s | 128 (P-384/SHA-256: 127) | the same |

What this meant: a signature could be changed without the key (malleability), but nothing could be
forged. A certificate's signature value is not covered by its signature, so anyone could re-encode
a CA-signed certificate into copies that still validated but had other fingerprints. Pinning by
fingerprint then failed closed. `crypto::ecdsa::verify` itself is correct: the P1363 files fed
straight into it pass.

### Acceptable cases (either answer passes)

| Family | Count | lib/crypto |
| --- | ---: | --- |
| X25519 low-order points, all-zero secret | 31 | refused (`shared` -> None) |
| X25519 twist / non-canonical public keys | 223 | accepted, with the expected secret |
| Ed25519 small- / mixed-order public keys | 29 | accepted |
| RSA PKCS #1 "MissingNull" (DigestInfo without NULL) | 12 | accepted (`rsa.rs:73` tries both forms on purpose) |
| RSA sig_gen: 1024- / 1536-bit moduli, e = 3 | 46 | signed and verified (`rsa.rs:35` accepts 1024..8192 bits) |

The 12 invalid HKDF cases ask for more than 255 x HashLen bytes. `hkdf_expand` asserts that
limit (`hmac.rs:87`, documented: it panics), and the coretest operation checks it before the
call. These cases pass the documented contract; the API has no error return for them.

### Skipped (281): inputs the API cannot take

| Count | Reason |
| ---: | --- |
| 119 | AES-GCM nonces other than 12 bytes (0 to 257 bytes): the API takes `[u8; 12]` |
| 18 | ChaCha20 / XChaCha20 nonces of the other length (`[u8; 12]` / `[u8; 24]`) |
| 2 | ECDH with a compressed public point: `shared` takes 04 \|\| x \|\| y |
| 16 | RSA sig_gen with SHA-1: `HashAlg` has no SHA-1 |
| 126 | rsa_pss_misc with SHA-1, or an MGF1 hash other than the message hash |

Until 2026-11-23 there were 453: AES-192 (103), P1363 signatures of another length (80, no
decoder then) and SHA-224 / SHA-3 (172) were skipped as well; Phase 2a of the security plan
added them to the API, and they all pass.

Every tag in the AEAD files is 16 bytes, so none was skipped for its tag size.

## ACVP

NIST's Automated Cryptographic Validation Protocol vectors (`gen-val/json-files`, the
`internalProjection.json` of each algorithm: inputs and the expected answers):

| Family | Path | Run |
| --- | --- | --- |
| SHA2-224, SHA3-224 / 256 / 384 / 512 | `sha224`, `sha3_*` | AFT and the standard Monte Carlo test (100 x 1000 hashes, in coretest) |
| SHAKE-128 / 256 | `shake128` / `shake256` | AFT and VOT |
| AES-ECB 128 / 192 / 256 | `aes::Aes` both ways | GFSBox, KeySBox, VarTxt, VarKey, MMT and the Monte Carlo test (AESAVS 6.4.1) |
| ML-KEM-512 / 768 / 1024 | `mlkem::keygen`, `encaps`, `decaps` | keyGen, encapsulation, decapsulation (valid and modified ciphertexts), both key checks |
| DetECDSA P-256 / P-384 | `ecdsa::sign` with no extra bytes (RFC 6979) | SHA2-224 to SHA2-512, SHA3-224 to SHA3-512 |

Skipped (9 591): bit-oriented messages and outputs (7 105: the API hashes whole bytes), the
gigabyte messages of the LDT (20), SHAKE's Monte Carlo test (2), and of DetECDSA the other
curves (2 200), SHA2-512/224 and /256 (88) and the groups with SP 800-106's randomized hashing
of the message (176, which OpenSSL "fails" the same way: they are not plain ECDSA).

## x509-limbo

Each testcase goes to `verify_chain` the way the TLS client does it. The leaf and the
intermediates are parsed with `Cert::parse`; if one of them cannot be read, the chain is
refused, as `tls/conn.rs` does. Trust anchors that cannot be read are left out, as
`roots::system_anchors` does. Then the harness calls `verify_chain(chain, anchors,
validation_time, expected_peer_name, Server | Client)`, and `verify_chain` checks the name with
`Cert::names`.

| Group | Pass | Fail | Skip |
| --- | ---: | ---: | ---: |
| bettertls | 9 572 | 0 | 0 |
| rfc5280 | 86 | 12 | 11 |
| webpki | 30 | 26 | 0 |
| pathlen, pathological, cve, online, invalid | 33 | 3 | 6 |
| crl, rfc9881 | 0 | 0 | 28 |

Fail counts include the 14 optional failures.

### Fixed: the failures that changed the answer (17 in the first run)

| Cause in the first run | Testcases | Now |
| --- | --- | --- |
| Name constraints of forms netio did not process (rfc822Name, URI, otherName) were dropped; RFC 5280 4.2.1.10 says such a constraint MUST be processed or the certificate refused | rfc5280::nc::nc-permits-email-domain-rejects-subdomain, -email-subdomains-rejects-apex, -uri-host-rejects-subdomain, -uri-subdomains-rejects-apex, nc-forbids-othername | rfc822Name, URI (the host) and directoryName (a byte-wise prefix of the RDNs) are processed; a constrained form netio does not process (otherName, x400Address, ediPartyName, registeredID) refuses a certificate below that has a name of that form |
| RSA-1024 and RSA-2052 trust anchors accepted | webpki::forbidden-weak-rsa-key-in-root, -rsa-not-divisible-by-8-in-root | `Cert::verify` takes RSA keys of 2048 bits and more, in whole bytes (`rsa_key`); `crypto::rsa` keeps 1024 for simulators |
| Unknown critical extension in a trust anchor not refused | rfc5280::unknown-critical-extension-root | refused, as in leaves and intermediates |
| An EKU extension with no purposes counted as no EKU | rfc5280::eku::ee-eku-empty | `Cert::parse` refuses it (KeyPurposeId SEQUENCE SIZE (1..MAX)) |
| Malformed SAN entries dropped or not syntax-checked | rfc5280::nc::nc-permits-invalid-ip-san, nc-permits-invalid-dns-san, rfc5280::san::underscore-dns | `Cert::parse` refuses a SAN with an iPAddress of another length, a dNSName outside the preferred name syntax (`dns_name_ok`: letters, digits, inner hyphens, `*` only as the first label), an unknown form or no entry |
| Name constraints checked against the leaf's names only | rfc5280::nc::intermediate-with-san-rejected-by-intermediate-nc, -by-root-nc | they apply to the leaf and every intermediate below the CA that is not self-issued (`ca_admits`) |
| NameConstraints without subtrees taken as "no constraint" | webpki::nc::intermediate-permitted-excluded-subtrees-both-null, -both-empty-sequences | refused: one of the two must be present, and present ones must not be empty |
| Self-issued intermediates counted against pathLenConstraint | pathlen::self-issued-certs-pathlen | not counted (RFC 5280 6.1.4 (l)) |
| A malformed authority information access taken (it was not read; phase 2b, part 3) | webpki::malformed-aia | `Cert::parse` reads it (the OCSP responders and caIssuers URIs) and refuses one that is malformed, empty or critical |

Also: a TLS Certificate message may hold 20 certificates (it was 10), and an intermediate in it
that cannot be read is left out instead of failing the handshake (`tls/conn.rs`, `push_cert`);
only the peer's own certificate must be readable. The path search keeps its own limits (nine
deep, 64 signature checks).

### Profile checks

Done now, beyond what changed answers: name constraints only in CA certificates, keyCertSign only
with cA (both for the leaf), AKI and SKI must not be critical, a CA must not have an empty
subject.

Not done; these are CA-side MUSTs of RFC 5280 and the CA/B Baseline Requirements that do not
change which names or keys netio trusts:

| Check | Testcases | Why not |
| --- | --- | --- |
| AKI / SKI presence | rfc5280::aki::leaf-missing-aki, intermediate-missing-aki; rfc5280::ski::root-missing-ski, intermediate-missing-ski; webpki::aki::root-with-aki-* (5) | path building does not use them; browsers do not require them either |
| BasicConstraints marked critical in a root | rfc5280::root-non-critical-basic-constraints | old trusted roots have it non-critical |
| Leaf with cA true | webpki::ee-basicconstraints-ca | RFC 5280 allows it (rfc5280::ca-as-leaf expects SUCCESS); the profiles disagree |
| DNS name constraint with a leading period | rfc5280::nc::invalid-dnsname-leading-period | netio reads `.example.com` as "subdomains only" on purpose, as other verifiers do |
| Subject / SAN consistency | rfc5280::san::noncritical-with-empty-subject, webpki::san::san-critical-with-nonempty-subject | the SAN's criticality changes no name netio matches |
| CN is a copy of a SAN entry | webpki::cn::* (9) | `Cert::names` uses the SAN only, so the CN cannot make a name match |

### Not defects

- rfc5280::ca-as-leaf and pathlen::validation-ignores-pathlen-in-leaf: the leaf is a CA
  certificate whose keyUsage has keyCertSign only, and `verify_chain` refuses it for lacking
  digitalSignature. TLS 1.3 requires that bit whenever keyUsage is present (RFC 8446 4.4.2.2).
  Limbo's testcases ask for no key usage at all, so the refusal is right for netio's use.
- pathological::nc-dos-1 and -2: 2048 constraints against 2048 names. netio finishes in under
  0.5 s and gives the RFC-correct SUCCESS. Limbo expects a refusal as a resource limit.

### Optional failures (14, pedantic features)

- Serial number zero, or longer than 20 octets.
- Four EKU checks: anyExtendedKeyUsage in the leaf, a critical EKU, a missing EKU, an EKU in the
  root.
- Public-suffix wildcards `*.co.uk` and `*.s3.amazonaws.com`: a wildcard's base only has to
  contain a dot; there is no Public Suffix List.
- P-192, DSA, RSA-1024 and RSA-2052 leaf keys: `verify_chain` does not look at the leaf's key; a
  handshake fails later, at CertificateVerify (`Cert::verify` refuses those keys).
- A non-critical NameConstraints (RFC 5280 wants it critical; the web PKI's profile allows it).
- A cross-signed root without AKI.

### Skipped (45): what netio states it lacks

| Count | Reason |
| ---: | --- |
| 22 | CRLs are not checked (`lib/x509/lib.rs` header; OCSP is `x509::ocsp`, which limbo does not test) |
| 10 | `expected_peer_names` (a server checking a client's names): `verify_chain` has no such check |
| 6 | `max_chain_depth`: `verify_chain` has a fixed limit of its own |
| 6 | ML-DSA keys |
| 1 | Certificate policies (`lib/x509/lib.rs` header) |

The 5 testcases with directory-name constraints, skipped before netio processed them, are run
and pass.

### Through the system's checks (`--system`)

`Trust::System` lets the system decide on Windows and macOS (`lib/plat/certs.rs`), so limbo
runs through those checks too: `python tools/limbo_check.py --system` hands each server
testcase to `netio::roots::verify_system_roots` (coretest's `--vectors` operation `x509system`).
Windows CryptoAPI gets the testcase's trusted certificates as the only roots of a chain engine
of its own, Apple's Security framework as its only anchors, with the validation time and the
peer name; nothing is fetched and no revocation is asked. After the system's yes, netio checks the
leaf's name itself, as `Trust::System` does. On Linux the path is `verify_chain`.

Each answer is held against limbo's and against netio's own (`x509chain`):

- **pass:** the system answers as limbo expects.
- **same:** the system and netio answer alike, otherwise than limbo. These are netio's
  differences above.
- **known:** the system answers otherwise than netio and limbo. `SYSTEM_KNOWN` in the tool lists
  these per system with the reason.
- **fail:** a difference that is not listed. The tool exits with 1.

`.github/workflows/system-trust.yml` runs this on Windows, macOS and Linux runners, together with
coretest's group `systrust` and badssl.com (below), on every change of the trust code and on
Mondays: the systems' checks change with their updates.

| System | Pass | Same | Known | Fail | Skipped |
| --- | ---: | ---: | ---: | ---: | ---: |
| Linux (`verify_chain`) | 9 721 | 41 | 0 | 0 | 45 |
| Windows (windows-latest, CryptoAPI) | 9 621 | 39 | 102 | 0 | 45 |
| macOS (macos-15, Security framework) | 9 708 | 32 | 22 | 0 | 45 |

(2026-11-27, PR #45.) What the leaf alone decides, netio checks after the system says yes
(`x509::check_leaf`). The first run showed CryptoAPI taking several such leaves: a CA's
certificate as a server's, keyCertSign or name constraints in a leaf, and an explicit curve.
They are now refused on every system and need no entry. The known differences are:

- **Windows, stricter:** CryptoAPI applies a CA's DNS name constraints to the subject's CN when
  the leaf names only an IP address (88 bettertls cases).
- **Windows, more lenient:**
  - SHA-1 signatures are taken below a root of one's own (6).
  - The trust anchor itself is not judged (6).
- **macOS, stricter:**
  - limbo's saved chains of public servers fail as "not standards compliant" when their public
    roots are the only anchors (17). The same kind of chain passes live through
    `Trust::System`.
  - Name constraints of forms Apple does not take are refused (2), and so is a leaf with an AIA
    extension (1).
- **macOS, more lenient:** the trust anchor itself is not judged (2).
- **Both systems:** an excluded name is not applied to a wildcard (CVE-2025-61727, 2 each).

### badssl.com through `Trust::System`

`python tools/tls_web_check.py --internet-only [--target linux|win|mac|android]` connects with
`coretest --tls-web` (`Trust::System`) to public hosts. For `android` it runs on a device or
emulator by adb, from `adb shell` and in the test APK (docs/ANDROID.md, AN2):

- **Must work:** www.google.com, github.com, and badssl.com's TLS 1.2-only, RSA-2048/4096 and
  P-256/384 hosts.
- **Must fail, with the reason:** expired and sha384 ("certificate expired"), wrong.host
  ("certificate for another name"), self-signed and untrusted-root ("certificate not
  trusted").
- **Shown, not counted:** revoked and incomplete-chain. The answers differ by system:
  - Revocation: Windows reads its cache and the staple, Apple works without network access,
    Linux and Android see only a staple, and badssl's server sends none. On the 2026-11-27 runs
    all four systems took revoked.badssl.com.
  - A missing intermediate: Windows fetches it and takes incomplete-chain; macOS, Linux and
    Android refuse it as "not trusted".

badssl's known-bad roots (superfish and the like) serve expired certificates, so netio says
"expired" before it asks about the root. They are not in the list.

## tlsfuzzer

`tools/tlsfuzzer_check.py` starts four `coretest --tls-serve` servers (netio's TLS 1.3 server,
HTTP behind it) with certificates of coretest's PKI: RSA-2048 (most scripts), ECDSA P-256 and
P-384 (both, chosen by the client's signature schemes), Ed25519, and RSA asking for a client
certificate it does not require (the scripts get the PKI's client key and certificate); all of
them send two session tickets after each handshake (`--tickets`).
`coretest --tls-echo` (every line back in one record) serves test-tls13-lengths, which checks the
length of what comes back. `--list` prints what is expected of each script and why; `--only`
runs some. Until phase 2b the server had an Ed25519 certificate only, and a sitecustomize in
front of tlslite added ed25519 to the scripts' signature lists; that patch is gone.

All 43 scripts that apply give the expected answer to every probe (2 903 probes, 530 failing as
expected, two more that may). What fails as expected is a feature netio's server does not have: the CCM suites; the
groups secp521r1, x448, FFDHE and brainpool; TLS 1.2 (a ClientHello without supported_versions,
or one falling back, and the TLS 1.2 tickets of test-tls13-session-resumption); Ed448; a
certificate with an RSASSA-PSS key (rsa_pss_pss_*); KeyUpdates the server starts by itself.
test-tls13-session-resumption runs with `--client-pke psk_dhe_ke`: the server takes a ticket only
with a fresh key exchange (psk_ke would give up forward secrecy). Three more:

- a client that lists obsolete groups is not refused (netio takes a group it has from the list);
- test-tls13-no-unknown-groups' range of "unknown" groups (4356 to 4611) holds the three ML-KEM
  hybrids, which the server has: a HelloRetryRequest for the first instead of handshake_failure;
- test-tls13-finished's Finished padded to 192 KiB and 16 MiB: the server refuses it at its
  header, sends decode_error and closes while tlslite still sends; when that send fails first,
  tlsfuzzer's runner skips the expected alert (runner.py, a socket error on send) and then reports
  it as unexpected. Either answer can come, so both are taken.

Not applicable (14 scripts):

| Scripts | Reason |
| ---: | --- |
| 3 | FFDHE and brainpool groups |
| 2 | external PSKs (test-tls13-psk_dhe_ke, test-tls13-psk_ke; resumption with tickets runs) |
| 2 | certificate compression (RFC 8879) |
| 2 | client certificates with an ECDSA or Ed25519 key for tlsfuzzer (the tool hands it the PKI's RSA client) |
| 1 | brainpool curves in CertificateVerify |
| 1 | ML-KEM: needs kyber-py, which the tool does not fetch yet (the hybrids are checked against OpenSSL 3.5 by `tools/tls_interop.py`) |
| 1 | ML-DSA |
| 1 | post-handshake authentication |
| 1 | for servers without TLS 1.3 |

### Fixed in netio's server

Every place where netio's server answered otherwise than RFC 8446 says is fixed (the changelog
of jflib-netio has each):

| Area | What the server did | Now |
| --- | --- | --- |
| Mandatory algorithms (9.1) | ChaCha20-Poly1305 and X25519 only | also TLS_AES_128_GCM_SHA256 and P-256, with a HelloRetryRequest for the client's first group it has |
| Middlebox compatibility (D.4) | no change_cipher_spec | the dummy change_cipher_spec to a client with a legacy session id; a second one, or one before the first ClientHello, is unexpected_message |
| Record layer (5.1, 5.2, 5.4) | an empty alert, a record of padding only, a plaintext record over 2^14 bytes or a protected one over 2^14 + 1 bytes of inner plaintext answered otherwise | unexpected_message, unexpected_message, record_overflow |
| Records between handshake fragments (5.1) | application data inside a KeyUpdate split over records was delivered (test-tls13-keyupdate); an empty application_data record between the parts of a ClientHello was skipped as 0-RTT data and the handshake waited (test-tls13-zero-length-data) | unexpected_message; 0-RTT data is skipped only after a whole ClientHello that offered early data |
| ClientHello checks (4.1.2, 4.2.8, 4.2.11) | legacy_version below 0x0303, supported_groups without key_share, pre_shared_key before other extensions taken | protocol_version, missing_extension, illegal_parameter |
| HelloRetryRequest (4.1.2, 4.2.10) | a second ClientHello with new pre_shared_key binders refused (test-tls13-0rtt-garbage); records that did not decrypt after it skipped as 0-RTT data | the binders and ticket ages may change; after the second ClientHello nothing is skipped (bad_record_mac) |
| 0-RTT (4.2.10) | early data ended the handshake | skipped (up to 64 KiB), as a server that takes none must |
| Finished, alerts (4.4.4, 6) | a Finished of the wrong length was decrypt_error; a plaintext alert during the handshake was unexpected_message | decode_error; the alert ends the connection |
| Extension bodies (4.2) | an extension whose inner list was shorter than the extension was taken, the bytes after it ignored (test-tls13-signature-algorithms, phase 2b) | decode_error |
| Empty lists (4.2.3, 4.2.7) | an empty signature_algorithms or supported_groups list was handshake_failure | decode_error |
| Message size | a ClientHello over 64 KiB (32 715 signature schemes, which RFC 8446 allows) was refused | up to 128 KiB, as OpenSSL takes |

coretest's tls suite keeps the cases that need no encryption (`server_records` in
`apps/coretest/src/tlst.rs`: a record between two parts of a ClientHello, pre_shared_key's
place); the others stay with tlsfuzzer.

## TLS-Anvil

`tools/tlsanvil_check.py` runs TLS-Anvil's client tests by default: TLS-Anvil plays the server and
starts `coretest --tls-anvil-client PORT` for each handshake (netio's web client: TLS 1.3 with the
TLS 1.2 fallback; a `Trust::Custom` that takes TLS-Anvil's made-up certificates, in the test
program only). The client writes how each connection ended to `build/tlsanvil/run/client.log`.
`--server` runs the server tests against `coretest --tls-serve --key rsa --tickets --early 16384`
(netio's TLS 1.3 server with an RSA-2048 certificate, session tickets and 0-RTT; `--key p256` and
the others also work, but TLS-Scanner's probes offer no Ed25519). Strength 1 (each pair of parameters at least once), 4 tests at a time. The tool
starts TLS-Anvil with `-ignoreCache`: TLS-Anvil fails to save a scan whose peer offered ML-KEM key
shares (NotSerializableException of MlKemPublicKey), and the cache is of no use in a run folder
that starts empty.

Of TLS-Anvil's 452 test templates, 220 are for servers and some for both sides. Of the 232 client
tests, 192 succeed strictly; 38 are disabled for features the client does not offer (versions
before TLS 1.2, max_fragment_length, Encrypt-then-MAC, cipher suites and groups beyond its own,
PSK, compression, legacy RSA signatures) or that TLS-Anvil does not check in clients; 2 fail
through defects of TLS-Anvil itself (KNOWN in the script):

- ClientAuthentication.serverSendsCertificateRequestWithNonZeroPostHandshakeAuthInHandshake: the
  test sets a context in its CertificateRequest, but the change does not reach the message. All 13
  CertificateRequests of the package came with an empty context (logged in netio's client), which
  the client rightly takes; one with a context it refuses (illegal_parameter).
- Fragmentation.recordFragmentationSupported: TLS-Scanner's probe runs its handshakes with
  TLS-Attacker's default configuration, not with what the client offers, and reports "no
  fragmentation" when that handshake fails. netio's client takes records of 1, 50 and 111 bytes
  in TLS 1.3 and 1.2 (against tlslite-ng's server; coretest's tls suite: a ServerHello in records
  of one byte).

The server tests ran for the first time with phase 2b (before it the server had an Ed25519
certificate only, which TLS-Scanner's probes do not offer). With session tickets and 0-RTT (phase
2b, part 2), all 123 of the 289 tests for servers and for both sides that apply pass (110 before
tickets); among them the tests of PreSharedKey (the binder's identity, psk_dhe_ke, a ticket of
another suite's hash, pre_shared_key without psk_key_exchange_modes), PSKKeyExchangeModes,
NewSessionTicket and EarlyData.sendEndOfEarlyUnprompted. TLS-Scanner finds the server's 0-RTT. 166
are disabled: 119 for TLS 1.2 and older versions (its session resumption by ID among them), 21 for
cipher suites, groups and signatures beyond the test server's (FFDHE, CCM, DSA, RC4 ...), 8 that TLS-Anvil
marks `@Disabled` itself (five of them of 0-RTT: an invalid tag or ciphertext, another version or
suite, the first identity), one for psk_ke (left out on purpose) and one for servers without
0-RTT, the rest for Encrypt-then-MAC, max_fragment_length, rules TLS-Anvil does not expect a
server to enforce and client authentication (the test server asks for no client certificate).
Two answers were wrong and are fixed: the server ended a
connection the client had closed without its own close_notify (AlertProtocol.sendsCloseNotify,
RFC 8446 6.1: `netio::Server` now answers it), and one combination of
ClientHello.sendStatusRequestExtension timed out because `coretest --tls-serve` had two workers
while TLS-Anvil keeps several connections open (it has 16 now; a test program's setting).

### Fixed in netio's client

| Test | What the client did | Now |
| --- | --- | --- |
| ServerInitiatedExtensionPoints (RFC 8701 4): a GREASE extension in ServerHello or EncryptedExtensions | took it | an extension the ClientHello did not offer is unsupported_extension, one it offered in a message that does not answer it illegal_parameter (RFC 8446 4.2, RFC 5246 7.4.1.4); netpkt's TLS core the same |
| AlertProtocol.closeNotifyPostHandshake (TLS 1.2) | did not answer the server's close_notify | answers with its own (RFC 5246 7.2.1) |
| RecordLayer.zeroLengthRecord_Finished | took an empty protected handshake record | unexpected_message, protected or not (RFC 8446 5.1) |
| SupportedVersions.invalidLegacyVersion | refused a TLS 1.3 ServerHello whose legacy_version was not 0x0303 | ignores it, as RFC 8446 4.2.1 says; netpkt's TLS core the same |

Two more were the test client's: it closed without close_notify (AlertProtocol.sendsCloseNotify,
KeyUpdate.appDataUnderNewKeysSucceeds); it now ends with `shutdown()`, as a program should (RFC
8446 6.1).

### netio's server

`--server` points TLS-Anvil at `coretest --tls-serve --key rsa` (an RSA-2048 certificate; `--key
p256`, `p384` and `rsa` all work, Ed25519 does not, since TLS-Scanner's probes offer none). Its
results are above: all 123 server tests that apply pass, and tlsfuzzer tests the server with every
kind of key besides.

## Brotli's test data

`python tools/brotli_check.py --vectors` fetches the files of google/brotli's `tests/testdata`
at a pinned commit (`tools/suite_fetch.py`). It leaves out `bb.binast`, an encoder input of
12 MB that has no stream beside it.

- **45 streams** (`*.compressed*`) must decode to their originals, both through `decompress()`
  and through the stream decoder (`coretest --stream brotli d1` / `d`). They come from the
  reference encoder at every quality and window size, and include empty streams of every window
  size, metadata blocks, a back reference of exactly 64 KiB and the static dictionary's
  transforms.
- **23 originals** must come back through `compress()` at levels 0, 5, 9 and 11 and through the
  stream encoder at level 5. No libbrotli is needed, so the check runs on every system.

All pass. The streams are also seeds of the fuzz targets `brotli` and `stream_brotli`:
`tools/net_fuzz.py` copies them into its seed folder once they have been fetched.

## http-state's cookie tests

`python tools/cookie_check.py` takes the parser tests of abarth/http-state, the suite Adam Barth
wrote with RFC 6265 and the browsers took up (`tests/data/parser`, 222 cases of 2011 to 2017,
fetched at a pinned commit with `tools/suite_fetch.py`). Each case runs the way http-state's own
server has it: a fresh netio `Client` with a cookie jar (`netpkt::cookie` with the public suffix
list) asks for `http://home.example.org:8888/cookie-parser?NAME`, gets a 302 with the case's
Set-Cookie lines, follows it to `/cookie-parser-result?NAME` (or the case's own Location, other
paths and names included), and the Cookie header that arrives there must be the case's. The
server in the tool is that test server run as the client's HTTP proxy (requests in absolute
form), so the suite's host names need no `/etc/hosts`; each case goes through `coretest
--http-get URL --proxy .. --redirects 5 --cookies`. So one run tests the jar, the redirects and
the proxy of the client together.

217 cases pass. The first run had 11 differences, of which:

- **2 were a bug, fixed**: `Domain=home.example.org.` (and `..`), a Domain with a dot at the
  end, was taken for the host; RFC 6265 5.2.3 takes off a leading dot only, so such a Domain
  matches no host and the cookie goes (domain0014, domain0015).
- **4 were the tool's**: Python's `http.server` reads header lines as Latin-1, the client had sent
  the UTF-8 of the charset cases correctly.
- **5 are known** (`KNOWN` in the tool, each with its reason): three cookies expire in 2019, a
  date that has passed since the suite was written (0002, comma0006, comma0007); two cases the
  suite has disabled itself, because browsers part there: `%6F` in a request path is not
  decoded for path matching (disabled-path0029, RFC 6265 5.1.4 compares the paths as written),
  and a NUL in a header line makes netio refuse the whole answer (disabled-chromium0022; RFC 9110
  5.5 allows rejecting such a field).

A known case that comes out right is reported as well, so the list stays true.

## Pebble

`tools/pebble_check.py` runs netio's ACME client (`coretest --acme-pebble`) against
[Pebble](https://github.com/letsencrypt/pebble), the small ACME server Let's Encrypt keeps for
client tests: the same protocol as its production CA, with its checks made stricter on purpose
(it refuses good nonces at random, sends Retry-After). The run sets the refusals to 1 %
(`--nonce-reject`; Pebble's own 5 % would now and then refuse one request three times in a row)
and turns the reuse of authorizations down (`PEBBLE_AUTHZREUSE=0`; Pebble may still reuse one about
once in a hundred). The check of an IP address by tls-alpn-01, which follows one by http-01, orders
on an account of its own, so no authorization of the first can stand in, and counts the challenges
the solver set up. The release
binaries of Pebble and pebble-challtestsrv come into `build/pebble/v2.10.1` once (`gh release
download`). The tool writes Pebble a config of the run: its https certificate is the server
certificate of `coretest --tls-pki DIR --key p256` (the client trusts that CA), the challenge
ports are those of the client's own servers in coretest (an HTTP server with `acme::Http01`, a TLS
server set up with `acme::TlsAlpn01`), Retry-After is a second. challtestsrv is Pebble's DNS
server: every name is 127.0.0.1, and the client sets the dns-01 TXT records through its management
API. A second Pebble that requires an external account binding checks EAB.

| Checked | Result |
| --- | --- |
| http-01 (two names), tls-alpn-01, dns-01 with a wildcard and http-01 beside it, an IP address by http-01 and by tls-alpn-01 (RFC 8738's reverse name) | issued; every chain verifies to Pebble's root (its management API) for every name |
| the profile shortlived | a certificate of under 10 days |
| a wrong key authorization | the authorization ends invalid, with Pebble's problem |
| account keys ES256, ES384, RS256 | accounts and certificates; EdDSA: badSignatureAlgorithm (Pebble, like Let's Encrypt, takes RS256 and ES256 to ES512 only) |
| renewal information (RFC 9773) | a window within the certificate's validity; an order with `replaces` is issued |
| revocation | by the account (superseded), again: alreadyRevoked; by the certificate's own key (keyCompromise) |
| key change, contact, deactivation | the new key orders, the old one finds no account; a deactivated account orders nothing |
| external account binding | the directory asks for it; refused before a request without one; HS256 with the key id and MAC key; a wrong MAC key refused |

The client's checks of what a CA sends back (a chain for another key or without a name, a token
outside base64url, an http URL, rate limits, a CA that never decides) cannot be made with Pebble,
which behaves; coretest's ACME server (`apps/coretest/src/acmesrv.rs`, suite `acme`) makes them.

## DNS against dig, systemd-resolved, public resolvers and Unbound

`python tools/dns_check.py` asks the same names and types through netio's resolver
(`coretest --dns-tool NAME TYPE [--server ADDR] [--tls ADDR NAME] [--https URL] [--ca PEM]`) and
through dig (BIND 9.20), and compares the records as sets: TTLs and order aside, names in lower case
without the final dot, the quotes of SVCB values left out. A difference is asked again once (a
CDN's answers change between two queries).

| Part | Against | Cases |
| --- | --- | --- |
| this computer's resolver | systemd-resolved at 127.0.0.53, dig over UDP to it | A, AAAA, MX, SRV, CAA, HTTPS, TLSA, NS, SOA, DS, DNSKEY (the root's too), TXT, a CNAME chain, NXDOMAIN, NODATA (17) |
| DNS over TLS | Cloudflare (1.1.1.1), Google (8.8.8.8), Quad9 (9.9.9.9), dig over UDP to the same provider | A, MX, HTTPS, DNSKEY, NXDOMAIN, each (15) |
| DNS over HTTPS | Cloudflare and Google over HTTP/1.1 | the same (10) |
| a local Unbound 1.24 | plain and DNS over TLS (a test CA of openssl, the certificate checked for its name), dig over UDP to it | its local zone jf.test: MX, TXT with quotes, SRV, CAA, HTTPS in service and alias mode, TLSA, SSHFP, A, AAAA, NXDOMAIN, NODATA, each over both; refused: the certificate for another name, the system's CAs (28) |

Every case gave the same records and the same RCODE. What the runs found:

- **Quad9's DNS over HTTPS speaks HTTP/2 only:** it answers HTTP/1.1 with 505. Unbound's DoH is
  HTTP/2 only too (nghttp2). At the time of this run netio's client spoke HTTP/1.1 alone; since
  phase 3 of the security plan its DNS over HTTPS offers h2 first, so these servers answer it (see
  HTTP/2 below). A server's answer that does not count is a failure of the server (`Other`), not a
  timeout.
- **Unbound under AppArmor:** Ubuntu's profile of `/usr/sbin/unbound` reads only `/etc/unbound`
  and `/var/lib/unbound`. The tool writes its configuration, key and certificates to
  `/tmp/jf-unbound-*`, which one line in the profile's local part allows:

  ```
  echo 'owner /tmp/jf-unbound-*/** r,' | sudo tee -a /etc/apparmor.d/local/usr.sbin.unbound
  sudo apparmor_parser -r /etc/apparmor.d/usr.sbin.unbound
  ```

  The Unbound service itself need not run (`systemctl disable --now unbound` after installing it,
  so it does not take port 53 beside systemd-resolved); the tool starts its own on ports 55353
  and 55853 and ends it.
- **Ending that Unbound without a signal:** the profile takes signals from the label
  `unconfined` alone (`abstractions/base`). A process under an application's profile with
  `flags=(unconfined)`, such as an IDE's terminal, carries that profile's label, and its SIGTERM
  is refused (EPERM). The tool therefore gives Unbound a remote control on 127.0.0.1:55953
  without certificates and ends it with `unbound-control stop`; a signal is the fallback. Before
  it starts, it checks that none of the three ports is taken, so that it does not test an
  Unbound left from an earlier run.

## DNSSEC and DANE against delv and OpenSSL

`python tools/dnssec_check.py` asks names of the internet through netio's validating resolver
(`coretest --dns-tool NAME TYPE --server 127.0.0.53 --dnssec`: the root zone's KSK-2017 and
KSK-2024 as anchors) and through delv (BIND 9.20) over the same systemd-resolved, which passes the
signatures through to queries with DO and CD, and compares the verdicts: secure, insecure,
NXDOMAIN, NODATA secure or insecure, bogus. For DANE it connects with `coretest --dane-tool HOST`
(`netio::dane::trust`, then a TLS handshake) and with `openssl s_client -dane_tlsa_domain`, given
the TLSA records dig finds when delv calls them secure.

| Part | Cases |
| --- | --- |
| secure | ietf.org A (ECDSA), isc.org AAAA, the root's DNSKEY (RSA), example.com A, cloudflare.com HTTPS, mail.ietf.org's TLSA, nlnetlabs.nl A, org DS, extended-dns-errors.com's valid, ed25519, ed448, rsasha512 and nsec3-iter-1 (13) |
| insecure | github.com A, www.github.com A (a CNAME), amazon.com A; www.freebsd.org AAAA: its CNAME secure, the target below an unsigned delegation (4) |
| negative | NXDOMAIN in NSEC3 and NSEC zones, NODATA secure and insecure (5); ietf.org's compact answer: 1 known |
| bogus | dnssec-failed.org; extended-dns-errors.com's signatures expired or not yet valid, no ZSK or KSK, a DS of another tag, a wrong ZSK or KSK (9) |
| RSA/SHA-1 | rsasha1 and ds-bad-key-algo with `--sha1`: as delv (2); by default insecure (RFC 9905), delv secure and bogus: 2 known |
| DANE (port 443) | nlnetlabs.nl, torproject.org, www.torproject.org, www.freebsd.org, www.huque.com: DANE-EE matched by both; github.com without TLSA: PKIX by both (6); huque.com's DANE test hosts give no TLS: not counted |

39 the same, 3 known differences, all on purpose:

- **RFC 9905:** netio treats RSA/SHA-1 (algorithms 5 and 7) as unsupported unless
  `Dnssec::sha1` turns them on, so a zone signed only with them is insecure (rsasha1), and a DS
  of algorithm 7 that names no key leaves the zone insecure instead of bogus (ds-bad-key-algo).
  delv still validates them. With `--sha1` both agree.
- **RFC 9824:** ietf.org answers a name that does not exist with NOERROR and an NSEC whose types
  are RRSIG, NSEC and NXNAME (a compact answer); netio reports it as NXDOMAIN, delv shows the
  NOERROR the server sent.

Found while building it: systemd-resolved cuts an answer that does not fit the 1232 bytes the query
offers in the middle of a record and sets TC. netio's resolver took the message, which does not
parse, for one that does not fit the query and waited until its timeout; it now reads the header
and the question of such a message and asks again over TCP (a DNSKEY RRset with its signatures is
often that large).

The validator's own tests (coretest groups `dnssec` and `dnsval`) check what the internet cannot
show on demand: RFC 8080's Ed25519 and Ed448 examples -- whose RRSIGs are wrong in the RFC; JFLib
makes the signatures of its verified Errata ID 4935 byte for byte --, RFC 6605's ECDSA, RFC 5702's
RSA/SHA-512, RFC 5155's NSEC3 hashes and proofs, and zones signed in the test with each case of
secure, insecure and bogus.

### Zones signed by BIND and by ldns

The same script signs one zone 108 ways and serves the copies from Unbound 1.24's auth-zone on
loopback (port 55354). netio validates each answer with the zone's DS as its anchor and is
compared with delv (same anchor) and with a second, validating Unbound (port 55355, the zones' DS
as trust anchors). It needs `bind9-dnsutils` (delv), `bind9-utils` (dnssec-signzone),
`ldnsutils` (ldns-signzone) and `unbound`; `--no-internet` runs this part alone.

| Part | Cases |
| --- | --- |
| signers | `dnssec-signzone` (BIND 9.20), `ldns-signzone` (ldns 1.8.4) |
| algorithms | RSA/SHA-256, RSA/SHA-512 (2048 bits with ldns), ECDSA P-256 and P-384, Ed25519, Ed448 |
| denial | NSEC; NSEC3 (no salt, 0 iterations); NSEC3 with opt-out |
| names (10 per zone) | A and TXT, a CNAME, a wildcard's A and its NODATA, an empty non-terminal, NODATA, NXDOMAIN, the apex's DNSKEY and SOA |
| broken copies | signatures that expired 10 days ago; one base64 letter of host's A signature changed |

828 the same, 36 known differences, all on purpose:

- **A wildcard's NSEC (24):** in an NSEC zone, Unbound's auth-zone answers a name below the
  wildcard with the wildcard's NSEC expanded to that name (`x.wild NSEC`, signed as `*.wild`).
  RFC 4592 4.7 says such a synthesized NSEC is never used for a negative response. netio and
  delv refuse it (bogus). Unbound's validator turns it back into `*.wild`'s own NSEC and uses it
  (secure).
- **A wildcard's NODATA with opt-out (12):** the NSEC3 that covers the next closer name has
  opt-out set, so an unsigned delegation could be there; RFC 5155 8.7 does not say what then.
  netio and Unbound call the answer insecure, delv secure.

Found with it:

- **A security bug in netio:** netio took such an expanded NSEC as the name's own. Signed as it
  is, it would have proven NODATA for any name below the wildcard, so an attacker on the path
  could deny the types of a name that has them (`dnsval` checks it now: a name with an MX denied
  with the wildcard's NSEC). Now it proves nothing.
- **Unbound answers `test.` itself:** the auth-zones need `local-zone: "test." nodefault`, since
  `test.` is one of RFC 6761's names.
- **A pipe nobody reads:** Unbound stops in a write to a full one, then gives no answers and
  takes no `unbound-control stop`. The script reads its log as it comes.

## mDNS against Avahi

`python tools/mdns_check.py` runs `coretest --mdns-tool` (netio::mdns: one-shot queries, a
Responder of its own) beside the system's Avahi on the same computer and link, and checks what
Avahi makes of it:

| Part | Cases |
| --- | --- |
| host | coretest resolves this computer's name under .local as `getent ahostsv4` (nss-mdns through Avahi) does |
| responder | coretest's Responder (a host name and a service of its own): `getent` resolves its name to this computer through Avahi; [avahi-utils] `avahi-browse -r` finds the service with its port, TXT and host |
| goodbye | once the Responder stops, Avahi no longer resolves its name |
| services, browse | [avahi-utils] the service types and, per type, the instances `avahi-browse` finds |
| conflict | [avahi-utils] a service name `avahi-publish` holds: coretest's Responder takes "NAME (2)" |

Result here (2026-12-02, Avahi 0.8, Ubuntu, a network with a Mac, an iPhone and a Google Cast
device): 16 of 16 the same. Avahi answers from its cache as well: an instance of a host that
answers neither dig's legacy query nor ping (an iPhone or a Mac asleep) counts as known when
coretest does not find it; in the last runs there was none.  Again on 2026-12-03, once mDNS read
the interface each datagram came in by (`UdpSocket::recv_from_on`): 16 of 16 and 15 of 15 the
same in two runs (the number follows the service types on the network), with three instances of
hosts asleep counted as known in the first.

Found with it:

- **Apple compresses NSEC.** Apple's mDNSResponder writes the next name of the NSEC records it
  adds to every answer as a compression pointer, which RFC 6762 18.14 allows for mDNS. netpkt
  read NSEC names only in full (RFC 3597 4) and refused those answers as a whole: no service of
  a Mac was found. netpkt now reads a compressed NSEC name; DNSSEC is not affected (it takes
  NSEC's data as the bytes it was signed as, so a compressed one still fails its signature).
- **iOS leaves legacy queries unanswered.** An iPhone answered no query from a port other than
  5353 (dig's either) in these runs, although RFC 6762 6.7 asks a responder to answer a legacy
  query by unicast to its port, whenever it last multicast the record (the rule of the last
  multicast, 5.4, is QU's: a QU question gets a unicast answer when the record went by
  multicast within a quarter of its TTL, else a multicast one). The one-shot queries now go from port 5353 too (shared, the group
  joined: the answers come by multicast) besides the port of their own.
- **avahi-browse names types by its database** ("SSH-Fernzugriff" for _ssh._tcp) unless `-k`.

Found while building it: a Responder's answer to a shared question waits 20-120 ms (RFC 6762 6);
one that was waiting when its service was withdrawn went out after the goodbye and announced the
service again for 75 minutes. A waiting answer now carries only what is still the Responder's.
coretest's `mdns` group checks that on the simulated link (the service withdrawn between the
question and its delayed answer); on the real link it checks that a Browser that found the
service sees it go after the goodbye (Lost), which shows the goodbye taken, not a waiting answer
held back.

## SSH against OpenSSH and ssh-audit

`python tools/ssh_check.py` tests both sides of SSH against OpenSSH (here 10.2p1) without
installing anything or changing a setting: `sshd` runs as the user on a free port of 127.0.0.1
with its own configuration and host keys in a temporary folder.

| Part | Cases |
| --- | --- |
| client | netio::ssh's client (`coretest --ssh-client`) against `sshd`: each key exchange (mlkem768x25519-sha256, curve25519-sha256 and its @libssh.org name) with each cipher (chacha20-poly1305, aes256-gcm, aes128-gcm, aes256-ctr, aes128-ctr) and host key algorithm (ssh-ed25519, ecdsa-sha2-nistp256 / 384, rsa-sha2-512 / 256), 75 runs; each MAC (hmac-sha2-256 / 512 and their -etm forms) with AES-CTR; the host keys checked against a known_hosts file that `ssh-keygen -H` hashed; logins with user keys of ssh-keygen of every type, two encrypted with a passphrase (bcrypt); each run: exec with output, 1 MiB of stdin, exit code and stderr, a terminal (TERM, `stty size`, a pts), a login shell, a signal, direct-tcpip to an echo server, a new key exchange; a wrong passphrase refused |
| server | OpenSSH's `ssh` against netpkt::ssh's core (`coretest --ssh-core-serve`, host keys of every type): the same 75 combinations and the MACs, each a SHA-256 of 200 kB of stdin; user keys of every type (an RSA key signs with rsa-sha2-512, which the core names in server-sig-algs); `ssh -vvv` sees the fingerprint the library shows, uses the strict key exchange, no post-quantum warning |
| audit | ssh-audit (`pip install --target build/ssh-audit`) against the core server: no algorithm it fails but the NIST curves |

Result (2026-12-03): 181 of 181 the same. ssh-audit fails ecdsa-sha2-nistp256 and -nistp384 on
principle ("suspected as being backdoored"; OpenSSH ships them, and the test server offers them
because it has a key of every type) and warns about curve25519 without a post-quantum part, the
2048-bit RSA test key, and hmac-sha2-256 / 512 in encrypt-and-MAC mode (kept for older peers; the
-etm forms come first). Its notes about the DHEat flood and Terrapin with unpatched peers are the
embedding server's to answer (connection limits; the core offers the strict key exchange).

Found with it and on the way:

- **Encrypt-and-MAC only.** ssh-audit's first run warned that the core had nothing but
  hmac-sha2-256 over the plaintext. The core now speaks hmac-sha2-256-etm@openssh.com and
  hmac-sha2-512-etm@openssh.com (the MAC over the ciphertext, checked before anything is
  decrypted) and prefers them.
- **The window opened as data came.** The core sent a window adjust as soon as data arrived,
  whatever the program had read, so a server could fill a slow reader's memory. With
  `Config::auto_window` false (netio's setting) the window opens only as the embedder takes the
  data (`Core::consumed`).
- **Exit status after the end.** OpenSSH sends a channel's EOF before its exit-status (or
  exit-signal); a program that asks for the status at the end of the output finds none yet.
  `Channel::wait_exit` waits for it.
- **netio's own transport.** netio::ssh was a second SSH implementation beside netpkt's core,
  with Ed25519 and curve25519 only. It now runs on the core, so there is one protocol to harden,
  fuzz (ssh_server, ssh_client, ssh_files) and check.

## HTTP/2 against curl, Node, Python's hpack and h2spec

`python tools/h2_check.py` runs netio's HTTP/2 (netpkt::h2 and netpkt::hpack under netio's client
and server) against other implementations, without installing anything on the system: the
servers are `coretest --h2-serve` on free ports of 127.0.0.1, plain and with TLS (a test CA).

| Part | Cases |
| --- | --- |
| curl | curl 8.18 (nghttp2) against netio's server, h2c with prior knowledge and TLS with ALPN h2: the protocol curl used, 2 MB down, 1.5 MB up and back, a streamed answer of 1 MiB, HEAD with the length, and HTTP/1.1 on the same ports |
| node | Node 22's http2 client against netio's server (the protocol, 2 MB down, 700 kB up and back, 50 streamed answers at once, 204), h2c and TLS; Node's http2 server against netio's client (`coretest --h2-client`: 3 MB down, 1 MB up and back), h2c and TLS (an Ed25519 certificate) |
| hpack | 300 random header lists (values of printable ASCII 0x20-0x7e and bytes 0x80-0xff -- no control bytes: HTTP/2 refuses them in values, but for HTAB (0x09) inside a value, which this part leaves out --, long ones that evict, repeats the dynamic table takes): Python's hpack 4.2 encodes, netpkt::hpack decodes (`coretest --hpack-tool`), and the other way round, each through one table |
| h2spec | h2spec (`summerwind/h2spec` in Docker) against netio's server over TLS with `-P /big` (so 6.9.2's negative window has a body to run on) and over h2c |

Results (2026-12-06): 25 of 25 the same; h2spec 146 of 146 over TLS, 145 of 146 over h2c. The one
h2c case is known: 3.5's invalid preface (h2spec 2.6.0 sends "INVALID CONNECTION PREFACE\r\n\r\n")
reaches a plain port that speaks HTTP/1.1 as well, to which it is a whole HTTP/1.1 head of the
version "PREFACE": the server answers 505 at once, where h2spec waits for a GOAWAY; over TLS,
where ALPN made the connection HTTP/2, the same case gets PROTOCOL_ERROR at once.

Found with it and on the way:

- **The encoder's two size updates.** When the peer's table went down and up again before the
  next block, the encoder sent both updates (the smaller first, as RFC 7541 4.2 asks) but evicted
  only down to the larger one, so its table and the peer's parted. coretest's 200-block round
  trip found it; the encoder now evicts to each size it announces.
- **PRIORITY that depends on itself.** Priorities are not acted on (RFC 9113 5.3.2), and the
  core only checked the frame's length; h2spec 5.3.1 wants the stream error RFC 9113 still asks
  for. On an open stream it is a stream error now; on an idle stream the core sends GOAWAY with
  PROTOCOL_ERROR (a connection error: an idle stream takes no RST_STREAM).
- **curl sends no Connection header** over HTTP/1.1, so the check of which protocol curl used
  asks curl itself (`%{http_version}`) instead of the test server's guess from that header.
- **Quad9's and Unbound's DNS over HTTPS** (found in 2f) answer only HTTP/2; netio's DNS over
  HTTPS now offers h2 first.

## QUIC and HTTP/3 against aioquic, OpenSSL and pylsqpack

`python tools/quic_check.py` runs netio's QUIC (netpkt::quic with netio's TLS in QUIC's mode) and
HTTP/3 (netpkt::h3, netpkt::qpack) against other implementations. aioquic 1.9.2 and pylsqpack 1.1.3
come from PyPI into `build/py-aioquic-aioquic-1.9.2-pylsqpack-1.1.3-` and the platform and Python they
are for (wheels only; another version or another Python has a folder of its own) and run with
`python -I`; the servers are
`coretest --quic-serve` (HTTP/0.9 over QUIC, the interop runner's "hq-interop") and
`coretest --h3-serve` on free UDP ports of 127.0.0.1, aioquic's on others.

| Part | Cases |
| --- | --- |
| aioquic | aioquic's client against netio's server: 5 MB, 1 byte and 100 KB; 20 streams at once; a resumption; 0-RTT (taken, the request seen to come in 0-RTT packets); a key update after the first answer (its packets seen to go out under the next key phase), then 2 MB under the new keys; a new connection ID after the first answer (checked that it changed), then 500 KB on it; ChaCha20-Poly1305 only; through a server that sends a Retry first (aioquic's count of those it took is checked: one, and none without it) only the plain transfer (5 MB, 1 byte, 100 KB). aioquic's server against netio's client (`coretest --quic-client`): 5 MB, a resumption, 0-RTT (taken, the request seen to come before the handshake's end), a key update, a migration to a new local port; through aioquic's Retry only a plain transfer (100 KB, 1 KB) -- resumption, 0-RTT, key updates and migration run without Retry |
| openssl | OpenSSL 3.5's `s_client -quic -adv -trace` against netio's server: QUICv1 with ALPN hq-interop, the certificate checked, `GET /1000` with the stream's FIN (`{fin}`) and exactly its 1000 bytes back up to the answer's FIN (seen in `-trace`, read through a pseudo-terminal while the session runs; stdin stays open until then), then `{quit}`: `s_client` must end by itself with status 0 -- one the script has to kill after 5 s fails (`--only openssl` without OpenSSL, or without `-trace`, fails) |
| h3 | aioquic's HTTP/3 client against netio's HTTP/3 server (3 MB, an empty body, 100 B, 50 KB; headers of 300 bytes that QPACK's dynamic table takes); aioquic's HTTP/3 server against netio's client (2 MB, an empty body, 777 B); both times aioquic's encoder uses the dynamic table netio offers (netio's decoder acknowledges on its decoder stream) -- the other way cannot show with aioquic 1.9.2, which offers no table of its own (capacity 0, no blocked streams): netio's encoder is checked against pylsqpack (qpack) and against netio over HTTP/3 (coretest) |
| qpack | pylsqpack and netpkt::qpack through each other (`coretest --qpack-tool`, line by line), a table of 4096 bytes and 16 blocked streams, 400 random header lists each way and seed: repeats, long values that evict, sections that come before their inserts, the decoder's acknowledgments back to the encoder; from pylsqpack to netpkt also in shuffled order, every section that names the table acknowledged (the other way they come in the order they were made) |

Results (2026-12-09): 45 of 45. Found with it and on the way:

- **The QPACK encoder evicted an entry it had just referred to.** A field of a section was
  sent as a reference to an entry, and inserting a later field of the same section evicted that
  entry, because the encoder counted a section's references only when the section was done;
  pylsqpack refused the section. References count at once now.
- **psk_key_exchange_modes only with a ticket.** netio's client listed psk_dhe_ke only when it
  offered a session, so aioquic's server, which follows RFC 8446 4.2.9, never sent it a ticket
  and resumption with aioquic never happened. A client that keeps sessions lists it in every
  ClientHello now, and netio's server sends tickets only to a client that lists it.
- **In memory first.** Before any of this ran, coretest's `quic` group took the core through
  itself without a clock or sockets; it found that a stream's credit of unlimited size (the CRYPTO
  stream's) overflowed, that a server whose Handshake keys went when the handshake was confirmed
  still wanted to acknowledge the packet that confirmed it (its ACK timer fired with nothing to
  send), and that netio sent nothing after a write the stream took only part of.
- **The interop runner** (quic-interop-runner with its network simulator) has not run yet: it
  needs Docker Compose and tshark, which this machine does not have.

## WebSocket against Node's ws, Python's websockets and the Autobahn|Testsuite

`python tools/ws_check.py` runs netio's WebSocket through `nettest` (`--ws-echo PORT`, an echo
server; `--ws-peer URL`, a client that sends 64 messages and wants them back the same;
`--autobahn URL`, the client of Autobahn's fuzzing server; `apps/nettest/src/interop.rs`) against
other implementations, with permessage-deflate (RFC 7692) on. `--deflate SPEC` sets netio's side
(`on,level=N,window=N,peer_window=N,nct,peer_nct,threshold=N`), the peers get their own settings.

| Part | Cases |
| --- | --- |
| python-server, python-client | websockets 15.0.1's echo server against netio's client with 10 pairs of settings, websockets' client against netio's echo server with 8: the defaults, windows of 8 to 12 bits asked by either side, no context takeover asked by either side, levels 0, 1 and 9, a threshold, one side without the extension |
| node-server, node-client | the same with ws 8.19.0 (Node), 9 and 7 pairs |
| autobahn | `--autobahn`: the AutobahnTestSuite 25.10.1 in Docker (`crossbario/autobahn-testsuite`, pinned by digest): its fuzzing client against `nettest --ws-echo --deflate on`, its fuzzing server against `nettest --autobahn --deflate on`, every case: framing, pings, reserved bits, opcodes, fragments, UTF-8, the close, limits and performance, and 12 and 13, permessage-deflate with every parameter it knows |

Each pair checks that every message comes back (text with umlauts, empty messages, noise, 1 MiB
of zeros, a match 23 KB back, frames of 7 and 1000 bytes, 50 similar JSON messages through the
shared window, noise repeated in the next message 3000, 600 and 200 bytes back), and that both
ends saw the same agreement: nettest prints what netio agreed on, the peer what the server
answered in Sec-WebSocket-Extensions, netio stayed within what each side asked for, and the
extension was agreed exactly when both sides had it on (a quiet fall back to uncompressed echoes
fails). Autobahn's verdicts: a case fails when its behaviour or its close is FAILED, UNCLEAN or
FAILED BY CLIENT (NON-STRICT, WRONG CODE and INFORMATIONAL do not), and in 12 and 13 also when
it is UNIMPLEMENTED (the extension was not agreed, so the case did not run); each report must hold exactly
the ids of the image's own case set (517, read from it with `pypy -c`: its index lists only the
cases that were recorded).

Results here (2026-12-03, Linux x86-64; again after both rounds of CodeRabbit's review of PR #67,
with the stricter checks above): Node and Python 68 of 68. Autobahn: 517 cases against
netio's server and 517 against its client, none failed; on each side 510 OK, 3 informational
(7.1.6, a 256 KiB message, the close and a ping after it; 7.13.1 and 7.13.2, close codes 5000
and 65535, which netio refuses with 1002) and 4 non-strict (below). Cases 12 and 13 (216 on each side) all negotiated
the extension and passed: as a server netio took Autobahn's offers with client_no_context_takeover,
server_no_context_takeover, server_max_window_bits 9 and 15 and three offers in one header (the
first that it can meet); as a client it was answered with client_max_window_bits 9 and 15 and
client_no_context_takeover, and kept to them.

- **Non-strict: UTF-8 is checked when a text message ends** (6.4.1 to 6.4.4). A text message
  whose second fragment makes it invalid UTF-8 gets 1007 when its last fragment comes, not as
  soon as the bad one does ("fail fast"). That is the frame decoder's behaviour since G7d, not
  permessage-deflate's; RFC 6455 8.1 allows either.
- **zlib keeps the agreed window only between calls.** Inflating with windowBits 10, zlib takes
  a match 23 KB back inside one call (it reaches back into its own output) and refuses one into
  the data of an earlier call ("invalid distance too far back"). websockets and ws inflate each
  frame in a call of its own, so a window netio exceeded shows only where a message reaches back
  into an earlier one; the messages include such noise for that. Negative control: with the
  encoder's window at 32 KiB whatever was agreed, 12 of the 34 pairs fail, websockets with 1002
  ("decompression failed"), ws with 1007.
- **Found while building it:** the encoder's kept history and its match distance must shrink
  together: with only the history at 2^bits, a match into what was dropped panics
  (`deflate::Encoder::with_window` sets both).

## SerenityOS's JPEG 2000 images

SerenityOS keeps the JPEG 2000 files its own decoder is tested with in
`Tests/LibGfx/test-inputs/jpeg2000` (BSD-2-Clause). `tools/jp2_check.py` fetches 48 of them,
`ref.png` and the licence once, at commit 835d22663feb, into `build/vectors/serenity-835d22663feb/`.
They are written by three encoders, so they cover what OpenJPEG through Pillow cannot write here:

- **JasPer:** every code-block style alone and combined (bypass, reset, terminate-all,
  vertically causal, predictable termination, segmentation symbols).
- **Kakadu:** CMYK, CMYKA, CIELab, ICC profiles, alpha and 16 bits.
- **OpenJPEG:** ROI, PLT, TLM, SOP, EPH, empty packets, a palette, 4 bits, BGRA channel definitions
  and all five progressions in tiled files of three layers.

How each file is checked:

- **Against Pillow's decode** (OpenJPEG 2.5): lossless files exactly, lossy files within 1.
- **Against `ref.png`:** where Pillow does something else. It ignores channel definitions, scales
  4 and 16 bits its own way, and cannot open two of the files (one with five components, one with
  an overflowing tile-part index).

| Files | Pass | Fail |
| --- | ---: | ---: |
| 48 | 48 | 0 |

The same tool also checks 284 decodes of files OpenJPEG writes here, img_all's codec, 6000 damaged
copies and the speed of a large page. Those need no download.

## SerenityOS's JBIG2 files

SerenityOS keeps the JBIG2 files its own decoder is tested with in
`Tests/LibGfx/test-inputs/jbig2` (BSD-2-Clause). `tools/jbig2_check.py` fetches all 111, five of the
reference images in `json/` and the licence once, at commit 835d22663feb, into
`build/vectors/serenity-835d22663feb/`. They cover:

- **Generic regions:** every template, adaptive pixels and TPGDON, MMR.
- **Refinement:** both templates, with TPGRON.
- **Symbol dictionaries and text regions:**
  - arithmetic and Huffman coding: standard tables, custom ones, 262 144 symbols
  - refinement and aggregate coding, retained contexts
  - every reference corner, transposed or not
- **Halftones:** with skip, at angles, with 10 bits per pixel.
- **Pages:** stripes and pages of unknown height, every combination operator.
- **Files:** the random-access organisation, and the example of Annex H.

Each file is checked against jbig2dec (through Ghostscript) and Poppler (`pdfimages`), with its
first page embedded in a PDF the way PDF embeds JBIG2. JBIG2 is lossless, so ours must equal
theirs bit for bit.

The two do not always agree:

- **Ghostscript** draws a blank page for 26 files (refinement regions, refined Huffman text
  regions, retained contexts) and decodes 4 others differently.
- **Poppler** draws a blank page for 8 files (halftones with skip, two Huffman tables) and decodes
  12 others differently.

In each of those cases ours equals the other decoder or SerenityOS's reference image. Ghostscript
and Poppler never agree against ours.

| Files | Pass | Fail |
| --- | ---: | ---: |
| 111 | 111 | 0 |

The same PDFs drawn by lib/pdf equal the decode. Four files go through img_all, and 8000 damaged
copies decode without a crash.

## Adobe's CMaps of East Asia

`tools/cidmap_gen.py` makes `lib/cidmap/data/cidmap.bin` (in git) from Adobe's files, BSD-3-Clause,
fetched once into `build/vectors/`:

- **The 59 CMaps** of ISO 32000-1 Table 118, from
  [adobe-type-tools/cmap-resources](https://github.com/adobe-type-tools/cmap-resources) at commit
  f5cf3bca7fdf (2.3 MB), with each collection's `cid2code.txt` (about 7.7 MB, for `--check` only)
  and the licence.
- **The CID → Unicode tables** Adobe-GB1-UCS2, -CNS1-UCS2, -Japan1-UCS2 and -Korea1-UCS2 (Adobe's,
  2023). The repository no longer holds them; they come from the poppler-data 0.4.12 release tarball
  (4.5 MB, pinned by its SHA-256).

`--check` compares the file with what the sources give. It also compares every code of every CMap,
and every CID of every table, as `pdftest --cidmap NAME` decodes them, with Adobe's files: 63 of 63
agree. Only reported:

- the copies of poppler-data and Ghostscript installed here differ in 288 codes of GBK2K and
  UniGB-UTF16 (Adobe-GB1-6 is newer)
- a few hundred CIDs per collection have another first value in `cid2code.txt`'s UTF-32 column

`tools/cjk_check.py` downloads nothing. It makes a PDF per CMap (57: CNS-EUC has no Python codec)
with a line encoded by Python's codecs, in a font that is not embedded and without a ToUnicode.

| Check | Pass | Fail |
| --- | ---: | ---: |
| text read by pdftest as the original | 57 | 0 |
| drawn as `pdftoppm` draws it (at most 5 % of the inked pixels differ) | 57 | 0 |

Poppler's `pdftotext` gives the same text for 39: for vertical writing it gives the vertical
presentation forms (︑ for 、), and for GB-EUC and GBK-EUC full-width Latin letters.
