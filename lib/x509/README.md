# jflib-x509

X.509 certificates for [JFLib](https://jflib.org), in plain Rust, without the standard library
and without a line of `unsafe` code. It is the one certificate code of the library: netio's TLS
and https (`netio::x509`) and netpkt's TLS core and simulators (`netpkt::x509`) are this crate.
It has no I/O and no clock; the caller passes the time.

## What's in it

- **Parsing, strictly:** `Cert::parse` reads DER (RFC 5280) with Ed25519, RSA and ECDSA P-256 /
  P-384 keys and signatures. Malformed or ambiguous encodings are refused: non-minimal integers
  and signature values, an empty extended key usage, subject alternative names that are empty,
  of an unknown form or not in the preferred name syntax, name constraints without subtrees,
  critical key identifiers, unknown critical extensions.
- **Path validation:** `verify_chain` builds a path from the leaf through the given
  intermediates (in any order) to a trust anchor: validity, CA flags, key usage, extended key
  usage of the CAs on the path, path length (self-issued intermediates not counted) and name
  constraints for DNS names, IP addresses, e-mail addresses, URIs and directory names, applied to
  the leaf and the intermediates. A constrained name form it does not process refuses the
  certificates below. RSA keys under 2048 bits are not taken.
- **Names:** `Cert::names(host)` checks a DNS name (one wildcard label at the left) or an IP
  address against the subject alternative names; the common name does not count.
- **A private CA:** `CertBuilder` builds and signs certificates, CAs and leaves with names, key
  usages and further extensions: Ed25519 ones with `sign` / `sign_ext`, ones of any key with
  `sign_key` (the subject's key as `spki`, signed with Ed25519, ECDSA or RSA).
- **OCSP:** `ocsp::check` takes a response (RFC 6960) about a certificate only when its issuer or
  a responder the issuer delegated to signed it, it names that certificate and it is current;
  `ocsp::request` and `CertId` ask a responder, `ResponseBuilder` and `Request::parse` make a
  private CA's responder. `Cert` reads the responders and the CA's address of the authority
  information access and the TLS features (must-staple, RFC 7633).
- **Certificate requests:** `CsrBuilder` writes and signs a PKCS #10 request with names,
  addresses and must-staple (what an ACME CA wants); `Csr::parse` reads one and checks its
  signature, for a private CA that signs it with `CertBuilder`.
- **Private keys:** `PrivateKey` holds an Ed25519, ECDSA (P-256 / P-384) or RSA key, reads PKCS #8,
  SEC 1 and PKCS #1 (the DER inside the PEM files of OpenSSL and the CAs), writes PKCS #8, gives
  the public key and its SubjectPublicKeyInfo and signs; netio's TLS signs its handshakes with it.
- **Dialogs and tools:** fingerprints (`fingerprint`, `fingerprint_bytes`, `fingerprint_text`),
  `name_list`, the subject's and issuer's names, `self_signed`.
- **Signatures of documents (CMS, RFC 5652):** `cms::SignedDataBuilder` signs a digest (detached
  content, as PDF signatures have it) or attached content, with the signed attributes CAdES and
  PAdES want (contentType, messageDigest, the ESS signingCertificateV2 of RFC 5035), in two steps
  for a signer elsewhere (a smartcard, an HSM); `cms::SignedData::parse` reads DER and BER and
  `SignerInfo::verify` checks contentType, messageDigest, the ESS attribute and the signature
  (RSA PKCS #1 v1.5 and PSS, ECDSA, Ed25519; SHA-256 to SHA-512).
- **Time stamps (RFC 3161):** requests, responses, TSTInfo, `cms::verify_timestamp` (the
  imprint, the TSA's signature and ESS, its chain), and `cms::TimeStampBuilder` for a private TSA.
- **PKCS #12:** `pkcs12::parse` reads .p12 / .pfx files with PBES2 (PBKDF2, AES-CBC) and the MAC
  of RFC 7292 or PBMAC1 (RFC 9579), as OpenSSL 3, Windows and Python's cryptography write them;
  the old 3DES / RC2 ones are refused with how to convert them. `pkcs12::build` writes one.
- **Usages:** `Usage::Document` (document signing, e-mail protection, Adobe's and Microsoft's
  purposes; non-repudiation is enough) and `Usage::TimeStamp` (exactly timeStamping, critical)
  next to TLS servers and clients.
- **DER:** the bounded reader and the writer certificates need (`x509::der`).

Checked against x509-limbo and Wycheproof's ECDSA DER cases
([docs/EXTERNAL_SUITES.md](https://github.com/JFLibrary/JFLib/blob/main/docs/EXTERNAL_SUITES.md)).

## What's new in 0.2.2

The crate is new: netio's certificate code on its own, which netpkt now uses as well instead of a
parser of its own. It processes name constraints for every name form and applies them to
intermediates too, and refuses short RSA keys, malformed subject alternative names and non-minimal
ECDSA signatures. New are `PrivateKey` (Ed25519, ECDSA and RSA), `ocsp`, `check_leaf` and
`verify_path`. Everything is in the
[changelog](https://docs.rs/crate/jflib-x509/latest/source/CHANGELOG.md).

## Not here

CRLs, certificate policies, fetching missing intermediates (AIA); fetching OCSP responses is
netio's (`netio::ocsp`). In CMS: other content types than data and TSTInfo, several signers in
one SignedData built, SHA-1 digests (read, refused), attribute certificates.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::x509` (and `jflib::netio::x509`). All of
JFLib's crates share one version and are released together. It runs on every platform JFLib
supports.

## License

MIT or Apache-2.0, at your choice.
