# Changelog of jflib-netpkt

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

### Added

- `dns::Message::parse` reads an NSEC whose next name is compressed, as Multicast DNS allows (RFC 6762 18.14) and Apple's mDNSResponder sends it; every response of an Apple device that carried such an NSEC was refused as a whole
- `dns::rdata_wire(&Rr)`: a record's data with its names in full (what mDNS compares, RFC 6762 8.2)
- SSH (security plan 2g): the key exchange `mlkem768x25519-sha256` (ML-KEM-768 with X25519, OpenSSH 10's default, preferred), ECDSA host and user keys (`ecdsa-sha2-nistp256` / `-nistp384`, `KeyPair::ecdsa`), `rsa-sha2-512` (`KeyPair::algs`, `sign_with`), the ciphers `aes256-gcm@openssh.com` / `aes128-gcm@openssh.com`, the MACs `hmac-sha2-256-etm@openssh.com` / `hmac-sha2-512-etm@openssh.com` (encrypt-then-MAC, preferred) and `hmac-sha2-512`; RFC 8308's ext-info (a client reads `server-sig-algs`, an RSA key logs in with rsa-sha2-512 when named; a server sends it); a new key exchange after `Config::rekey_bytes` (1 GiB; 0: not by bytes) either way or 2^31 packets (RFC 4344); encrypted OpenSSH key files read (`KeyPair::parse_private_with(text, passphrase)`: bcrypt with aes128/192/256-ctr or -cbc, `KeyFileError`) and written (`private_file_encrypted`), with at most `MAX_BCRYPT_ROUNDS` (10000) either way; `KnownHosts` (patterns, negations, `[host]:port`, hashed names, `@revoked`; `check` -> `HostStatus`, `line`); `open_direct_tcpip` and `channel_target` (ssh -L), `Request::Signal`; `Config::auto_window` false with `consumed(id, n)`: a channel's window opens as the embedder takes the data; `noise()`, `server_sig_algs()`
- HTTP/2 without I/O (security plan 3a): `hpack` (RFC 7541: `Decoder` with limits on integers, Huffman padding and EOS, table size updates (the smallest of several announcements is the one the next block's first update must reach, an empty block refused while it is owed) and the decoded list's size, which reads a block past it to its end so the table stays the peer's; `Encoder` with never-indexed `Field::secret`, Huffman when shorter, both size updates when the peer's table went down and up; `huffman_encode`/`huffman_decode`, `STATIC`) and `h2` (RFC 9113: `Conn::client`/`server`, push / take_out / take_events, `request`, `respond`, `informational`, `send`, `end`, `trailers`, `reset`, `goaway`, `ping`, `consumed` with `Config::auto_window` false, `takes_requests`, and for an embedder's clocks `frames_read`, `partial`, `in_block`; flow control both ways, SETTINGS, PING, GOAWAY with REFUSED_STREAM for streams it left out, header blocks across CONTINUATION, `check_fields` after 8.2 and 8.3, content-length only as digits, a stream that depends on itself a stream error (its block still decoded), a field name only as a token of lowercase tchar, one final head per stream (no 1xx after it), content after HEAD, 204 or 304 a stream error, TE trailers in any case, PING ACKs counted as noise, `block_id`; push is off). Against a hostile peer: frames past SETTINGS_MAX_FRAME_SIZE, data past a window, a header block of more than max_header_list bytes or 64 frames (CONTINUATION flood), a decoded list past it (a server answers 431), malformed messages (stream reset), streams past max_concurrent (REFUSED_STREAM); two budgets end a connection with ENHANCE_YOUR_CALM: resets for nothing (Rapid Reset, CVE-2023-44487, and MadeYouReset, CVE-2025-8671) and frames without work (PING, SETTINGS, PRIORITY, empty DATA and CONTINUATION floods), earned back by streams that end and data that comes
- QUIC, QPACK and HTTP/3 without I/O (security plan 3b): `quic` (RFC 9000, 9001, 9002: `Conn::client`/`server` with recv / send / timeout / on_timeout, streams (`open`, `write`, `read`, `finish`, `reset`, `stop`) and `take_events`, over the trait `Handshake` that netio's TLS implements; Initial keys of version 1, AES-128-GCM, AES-256-GCM and ChaCha20-Poly1305 with their header protection, key updates both ways; frames with the checks of each and which packets may carry them; transport parameters; loss detection by packet and time threshold, the PTO with its backoff, NewReno with persistent congestion and a pacer; flow control of streams and connection; connection IDs issued and retired; path validation and migration (a client's own move, a server following a peer or NAT rebinding, the old path back when the new one fails); the anti-amplification limit (a server's move to a peer's new address credits the datagram that brought it); Retry with its integrity tag, Version Negotiation, stateless resets; 0-RTT with remembered parameters and the server's refusal (its own limits then, the flow-control counts anew, a stream above the new limit waiting for MAX_STREAMS); idle timeout, closing and draining; path MTU probes up to 1452 bytes; a long header's Length in two bytes, so an Initial's datagram is padded to exactly 1200 (and none goes into a buffer under 1200); a reset stream kept until its RESET_STREAM is acknowledged, a stopped one until the peer's end came; a known connection ID's raised Retire Prior To counts; both max_idle_timeouts 0: no idle timeout; lost NEW_TOKENs go again; a server's 0-RTT keys go three PTOs after the first 1-RTT packet; the preferred address probed before the move (data stays on the path in use until it answers); every ACK range counted; loss by time from a packet's age; a stale Retry token answered with INVALID_TOKEN; `send_capacity`; `crypto::expand_label` refuses lengths past HKDF's; a one-byte receive window renewed, receive offsets checked before use; ACK-only packets capped at MAX_IN_FLIGHT_PACKETS; persistent congestion over several losses; the ranges a peer acknowledged tracked (a late packet still reported); an MTU probe's ACK counted for its own path; a refused 0-RTT reset's final size 0; a probe whose connection ID is retired ends; a server's 0-RTT keys dropped by their timer; CONNECTION_CLOSE within the anti-amplification budget; ACK_ECN written with its counts; no Version Negotiation without versions; INVALID_TOKEN for a stale Retry token whatever the policy; Config::reset_key all zeros: a key of the connection's own from its seed; `stream_sent` true once a stream kept open has its bytes acknowledged; `Handshake::peer_certs`; `endpoint`: a server's datagrams before a connection, Retry and NEW_TOKEN tokens, reset tokens), `qpack` (RFC 9204: `Encoder` and `Decoder` with dynamic tables, blocked streams within the peer's limit, evictions only of acknowledged entries no section refers to, never-indexed secrets; integers up to 62 bits, decoder instructions in any pieces, `set_peer` once, nothing read after a stream's error, a blocked section's Required Insert Count kept, only an instruction cut short bounded) and `h3` (RFC 9114: `Conn` over `quic::Conn` with the control and QPACK streams, SETTINGS, GOAWAY, `request`, `respond`, `informational`, `send_body`, `read_body`, `trailers`, `release`, `peer_inserts`; a HEADERS frame that does not fit is refused before QPACK's state changes (one larger than a stream's buffer for good), a server's request without a body goes with its answer; the unidirectional streams' bytes kept until QUIC takes them (a GOAWAY before the control stream follows its SETTINGS), a Stream Cancellation for every stream given up before its sections were read, a frame cut short by a clean end a connection error, MAX_PUSH_ID checked, unknown frames of any length dropped as they come, 1xx fields checked as a response's (and refused in `respond`), `release` after a whole answer stops only the reading half; no field section after a QPACK error, no body end after a frame error, unknown control frames of any length skipped, `read_body` into an empty buffer reads nothing; the checks of streams, frames, settings and fields as RFC 9114 gives them, content-length against the body, a server that answers early and stops the request's body)

### Changed

- SSH: `ssh::Config`, `Event`, `Request`, `AuthMethod` and `KeyPair` are `#[non_exhaustive]`; `Config` has the fields `kex`, `macs`, `rekey_bytes` and `auto_window` (build it from `Config::default()`); the default key exchange is mlkem768x25519-sha256, the default MAC hmac-sha2-256-etm@openssh.com; `Cipher::AesCtr` carries its MAC's hash and mode (`Cipher::make_mac`); `KeyPair::Ecdsa`'s scalar is an `EcSecret`, wiped when dropped (KeyPair has no Drop, so its variants can be taken apart); `Core::send_ext` returns the bytes that went (stderr data does not wait as `send`'s does)

### Security

- SSH: channel data past the window granted (or larger than our largest packet) ends the connection, a peer may have at most 64 channels of its own open at once (the rest refused, reason 4; ours do not count), `verify` refuses RSA keys under 2048 bits; a client takes server-sig-algs only from an EXT_INFO under keys and before the login (one before NEWKEYS could come from anyone on the path), a later one replacing the list; channel data before a channel is open ends the connection; a packet length is checked before the MAC or tag is added to it (no overflow on 32-bit targets); messages held during a key exchange count toward the next one as they go; a signal request without its name is refused; a key file's count of keys (missing, 0) and its padding (1, 2, 3 ... to whole blocks) are checked

## [0.2.2] - 2026-12-02

### Added

- `dnssec` (new): DNSSEC's checks without I/O (RFC 4033-4035, 5155, 6840, 9276, 9824, 9905): `records(&msg)` -> `Signed` with each `Record`'s owner and RDATA in canonical form (RFC 4034 6.2 with RFC 6840 5.1), taken from the message's bytes (a record written again from its parsed form need not be the same bytes); `rrset`, `sigs`; `verify_rrset(set, sigs, keys, now, &Policy, &mut budget)` -> `Checked { ttl, signer, wildcard }` (the RRSIG's fields, its time with a tenth of its span as skew, the key's tag, algorithm, zone flag and REVOKE bit; its TTL no longer than the RRset's, the RRSIG's own, its original TTL and its time left, RFC 4035 5.3.3; every signature computed counts against the caller's budget); `signing_input` (the bytes an RRSIG signs, for a signer as for the check); `verify_sig` for RSA/SHA-256 (8), RSA/SHA-512 (10), ECDSA P-256 (13) and P-384 (14), Ed25519 (15), Ed448 (16), RSA/SHA-1 (5, 7) only with `Policy::sha1` (RFC 9905); `ds_digest` / `ds_matches` (SHA-1, SHA-256, SHA-384); `key_usable`; the proofs of denial: `deny_nsec`, `deny_nsec3` -> `Denial` (NoName, RFC 9824's NXNAME too; NoData, empty non-terminals and wildcards too; OptOut; Iterations above `NSEC3_MAX_ITERATIONS`, 50), `deny_ds` -> `DsDenial` (a delegation without DS, no delegation, opt-out), `wildcard_nsec` / `wildcard_nsec3`; `nsec3_hash`, `canonical_cmp` (RFC 4034 6.1), `label_count`, `parent_of`, `is_below_or_eq`, `wire` / `text`, `unbase32hex`
- `psl`: the Public Suffix List (ICANN and private sections, 10 507 rules as of 2026-11-27): `public_suffix`, `registrable_domain`, `is_public_suffix`, `LIST_COMMIT`, `LIST_DATE`. The table `psl_data.rs` is generated by `tools/psl_gen.py` from publicsuffix/list at a pinned commit and stands under the MPL-2.0 (`licenses/PSL-LICENSE.txt`)
- `dns`: SRV, DNAME, DS, CDS, SSHFP, RRSIG, NSEC, DNSKEY, CDNSKEY, NSEC3, NSEC3PARAM, TLSA, SVCB, HTTPS and CAA as typed `RData` (`Ds`, `Dnskey` with `key_tag()` and `rdata()`, `Rrsig`, `Nsec3`, `Nsec3Param`, `Svcb` with `param`, `alpn`, `port`, `ipv4_hints`, `ipv6_hints`, `ech`, `is_alias`) and their zone-file text as dig prints it; names in their data written without compression and read only so, but an SRV target (RFC 3597 4); malformed data refused (`DnsErr::BadRecord`): SVCB / HTTPS in service mode by RFC 9460 2.2 and 8 (keys out of order or twice, a mandatory key missing, a known key's value of the wrong form), a CAA tag that is empty or not letters and digits, a type bitmap's windows out of order or of 0 or over 32 bytes. EDNS(0): `Edns` (`udp_size`, `ext_rcode`, `version`, `dnssec_ok`, `options`; `ede()` for RFC 8914), `Message::edns` (several OPT records or a malformed one: an error), `set_edns`, `rcode()` with the extended bits; `OPT_*`, `SVC_*`, the new `TYPE_*`, `RCODE_BADVERS`, `base32hex`

### Changed

- `dns::RData` is `#[non_exhaustive]` and has variants for the new types (records of them were `RData::Other`; a match over it needs a `_` arm); `RData::text` writes the root as "." in names (a null MX: "0 ."); `type_by_name` takes "TYPE" only with digits after it
- `netpkt::x509` is the crate jflib-x509 (one parser for the library, with its strict checks): `CertSpec` is `x509::CertBuilder` (with `server_auth` / `client_auth`), `Cert::fingerprint` is the hex text (the bytes: `fingerprint_bytes`), the Ed25519 key is `ed25519_key()` instead of the field `key`, addresses are `x509::IpAddr`; `check_chain` and the F_* fault bits stay
- cookies: a Domain attribute that is a public suffix by the list ("co.uk", "github.io") makes a host-only cookie when it is the host's own name and is refused otherwise (6265bis 5.6); `site_of` is the registrable domain by the list instead of the last two labels. The crate's licence is "(MIT OR Apache-2.0) AND MPL-2.0" for the list's table

### Fixed

- `dns`: a DNAME record with bytes after its target is refused (BadRecord); the bytes were lost when the message was written again
- `eapol::Rsne::parse` reads the AKM count: the capabilities come after every AKM suite (they were read as if there were always one), no AKM suite is no element.
- `tls::Core` as a client: an extension in the ServerHello or EncryptedExtensions that the ClientHello did not offer (an unknown type, a GREASE value) is refused with unsupported_extension (`tls::AL_UNSUPPORTED_EXTENSION`), one it offered in a message that does not answer it with illegal_parameter (RFC 8446 4.2, RFC 8701 4); they were ignored, as in netio's client, where TLS-Anvil found it
- `tls::Core` as a client ignores the ServerHello's legacy_version, which RFC 8446 4.2.1 says a client must (anything but 0x0303 was protocol_version); supported_versions says the version
- cookies: a Domain attribute with a dot at the end ("example.org.") matched the host without it; it now matches no host and the cookie is not stored (RFC 6265 5.2.3; http-state domain0014, domain0015)

### Security

- `dns::read_name` (and so `Message::parse` and the dissector) follows at most 126 compression pointers per name, as Go's resolver. A chain of pointers, each one step back, let every name of a message walk the whole message (quadratic in its size).
- `ssh`: the strict key exchange of OpenSSH (kex-strict-c/s-v00@openssh.com) against the Terrapin prefix truncation (CVE-2023-48795): offered in the first KEXINIT and used when the peer offers it too (its KEXINIT first, nothing else during the first exchange, sequence numbers from 0 after each NEWKEYS). OpenSSH uses it with the core.
- `radius`: Response, Accounting and Message-Authenticator compared in constant time (`crypto::ct_eq`), not with `==`; `tls::Core` overwrites its handshake and traffic secrets when it is dropped.
- cookies: without a public suffix list any Domain with a dot was taken, so evil.github.io could set a cookie for github.io and every site below it (cookie tossing); the Public Suffix List now decides

## [0.2.1] - 2026-11-16

### Fixed

- IMAP `tokens` nests lists at most 64 deep and takes the rest of the line as one atom. A line of `(` ran the stack out.

### Security

- imf::fold, Message::header_bytes and Draft::to_bytes no longer let CR, LF or NUL in a field start a new field (header injection), and the FTP, SMTP, POP3 and IMAP command builders (to_line, fmt_path, imap::line, imap::quoted) leave out CR, LF and NUL so an argument cannot start another command; fmt_path also drops angle brackets from the address and blanks from parameters

## [0.2.0] - 2026-11-14

### Fixed

- pcapng block and packet lengths are checked without wrapping a 32-bit usize: on wasm32 a block length near 4 GB looped forever and a captured length past its block cut a bad slice.

### Security

- `decode::layers` and `decode::info` no longer panic on packets from the network: the TLS hello
  and its server name stop at the end of the segment (a ClientHello split across segments was
  read up to its declared length, past the segment), the text of an FTP or POP3 reply is taken
  from the bytes after byte 4 (a character across byte 4 was cut inside it), and the fields of
  SMTP, POP3, FTP and IMAP lines with bytes that are no UTF-8 stay inside their line.
- `smtp::parse_path` compares the keyword as bytes and no longer cuts an argument inside a
  character.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...HEAD
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0
