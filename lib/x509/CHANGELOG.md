# Changelog of jflib-x509

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

### Added

- CMS and time stamps (U24b): `cms::SignedDataBuilder` (detached or attached content, signed attributes contentType / messageDigest / signingCertificateV2 / signingTime as DER, `signed_attrs` and `finish` for signers elsewhere, `sign` with a `PrivateKey`; RSA PKCS #1 v1.5, RSA-PSS, ECDSA, Ed25519), `cms::SignedData::parse` (BER normalized in place, bounded, zero bytes after it taken) with `SignerInfo::verify` (contentType, messageDigest, ESS v1 and v2, the signature) and the attributes, `cms::timestamp_request`, `TimeStampResp`, `TstInfo`, `verify_timestamp`, `TimeStampBuilder` for a private TSA, `revocation_info_archival` (Adobe's attribute). Digests other than SHA-256/384/512 have no OID here: `digest_alg_id`, `timestamp_request` and `TimeStampBuilder::tst_info` give None for them; `finish` refuses a digest that is not the signature algorithm's (Ed25519: SHA-512, RFC 8419, also when read); the certificates are a sorted SET OF; `cms::time` (signingTime a UTCTime from 1950 to 2049); `SignerInfo::verify` wants contentType and messageDigest once with one value and checks both ESS attributes when both are there; `TstInfo::accuracy_ms` takes the microseconds, rounded up; `TimeStampBuilder::respond` follows certReq and rejects with a failInfo (badRequest, badAlg, unacceptedPolicy, unacceptedExtension); `Verified::path`; `normalize` stays under 16 MiB as it writes; the TSA answers a request's nonce with its sign, and rejects one that is no DER INTEGER (empty, a needless first byte: badRequest).
- PKCS #12 (U24b): `pkcs12::parse` (the MAC of RFC 7292 Appendix B over SHA-1 or SHA-2, PBMAC1 of RFC 9579; PBES2 with PBKDF2 and AES-128/192/256-CBC; shrouded and plain key bags, certificate bags, nested safe contents; key and certificate paired by localKeyId or key; the legacy 3DES / RC2 schemes refused with how to convert; at most 2 000 000 iterations) and `pkcs12::build` / `build_with` (AES-256-CBC, PBKDF2-HMAC-SHA-256, MAC SHA-256). Something other than MacData after the content, or anything after MacData, is refused (not taken for a file without a MAC); every bag counts against the 256, a safeContentsBag too; BER inside AuthenticatedSafe and SafeContents is read (the MAC over the bytes as they came); PBMAC1 ignores MacData's iteration count; a localKeyId pairs only a certificate of the key; `build_with` refuses more than 254 certificates in the chain and a file of 16 MiB. `Pkcs12::authenticated` says whether a MAC was checked (a file without one is read); up to 4 private keys are read, a kind not supported passed over, and the first that has a certificate is taken. All the key derivations of a file together take at most 8 000 000 iterations (MAC, encrypted contents, shrouded keys); what the encrypted contents ask is counted before the first is derived.
- `Usage::Document` and `Usage::TimeStamp` for `verify_chain` and `check_leaf` (RFC 3161 2.3: exactly timeStamping, critical; key usage nonRepudiation counts for both), `Cert::eku_critical`, `KU_NON_REPUDIATION`.

## [0.2.2] - 2026-12-02

### Added

- The crate: netio's X.509 and DER code (`netio::x509`, `netio::der`, which stay as paths), with
  its own `IpAddr` (the octets of an address, `parse`, the text form of RFC 5952, `from_octets`,
  `octets`), and what netpkt's certificates had: the subject's organization and the issuer's
  names, `fingerprint_bytes`, `fingerprint_text`, `self_signed`, `ed25519_key`, `name_list`,
  `bytes`. netpkt's own certificate parser is gone; `netpkt::x509` is this crate.
- `PrivateKey`: Ed25519, ECDSA (P-256 / P-384) and RSA keys from PKCS #8, SEC 1 and PKCS #1 DER (ECDSA without a branch on the secret, checked to be in [1, n - 1] and against a stored public key), written as PKCS #8; `public_key`, `spki`, `sign(alg, data, random)` (ECDSA as DER with RFC 6979 and `random` mixed in, RSA PKCS #1 v1.5 or PSS), `cert_alg`, `can`; `spki_of(&PubKey)`. `CertBuilder::spki` and `CertBuilder::sign_key`: certificates of any of these keys, signed with any of them (ECDSA with SHA-256 / SHA-384, RSA PKCS #1 v1.5 with SHA-256, Ed25519)
- `ocsp`: OCSP of RFC 6960 and RFC 5019 -- `CertId` (SHA-1, or SHA-256 and longer), `request`, `Request::parse` (for a responder), `check(der, &cert, &issuer, now)` (signed by the issuer or a responder it delegated to with id-kp-OCSPSigning and, when it has a key usage, digitalSignature -- each certificate the ResponderID names is tried --, about this certificate, current within 5 minutes of clock skew; a response without nextUpdate for a day; unknown critical extensions refused) -> `Response` (`Status::Good` / `Revoked { time, reason }` / `Unknown`, `expires` and `refresh_at`, which end with a delegated responder's certificate: `responder_until`; `next_fetch(now)`: a minute away at the earliest, before the response expires), `ResponseBuilder` (a private CA's responder; the key must be the signer's), `error_response`, `CertId::encode`; `Request::parse` refuses unknown critical extensions, a request's and each certificate's. `csr`: certificate requests (PKCS #10, RFC 2986) -- `CsrBuilder` (DNS names, addresses, must-staple; signed with any `PrivateKey`, RSA from 2048 bits), `Csr::parse` (the signature checked; an extension twice, an empty subject alternative name and bytes after a TLS feature refused). `Cert`: `aki`, `ocsp_urls`, `ca_issuers`, `tls_features` (RFC 7633), `ocsp_nocheck`, `spki()`, `must_staple()`, `ocsp_signer()`; `CertBuilder`: `ocsp_urls`, `must_staple`, `ocsp_signing`; `der::ENUMERATED`
- `check_leaf(leaf, now, name, usage)`: the checks of `verify_chain` that concern the leaf alone (no unknown critical extension, valid at the time, the extended key usage, digitalSignature, no keyCertSign or name constraints on a certificate that is no CA, the name), for a path a system's verifier decided (netio::roots); `Cert::eku_allows` is public
- `verify_path(chain, anchors, now, name, usage) -> Result<Vec<Cert>, String>`: `verify_chain`, and the path it found (the leaf, the intermediates it went through in their order up, the anchor)

### Changed

- `PubKey::Rsa` holds n and e without leading zero bytes, as `PrivateKey::public_key` gives them (a certificate's INTEGER kept its sign byte)
- A certificate with a critical or malformed authority information access (bytes after its list, an access location that is no GeneralName among them), a malformed TLS feature extension (bytes after its list too) or an id-pkix-ocsp-nocheck that is not NULL is refused (x509-limbo webpki::malformed-aia now passes)

