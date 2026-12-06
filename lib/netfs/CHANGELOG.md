# Changelog of jflib-netfs

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

First release on crates.io.

### Added

- `netfs::s3::Bucket`: a bucket of Amazon S3 or a service with its API over JFLib's HTTP client (`Config::aws`, virtual-hosted, None for a region or bucket name outside S3's rules, or `Config::path_style` for MinIO, Ceph, Garage and the like): `get`, `get_range` (206 checked against the range asked for, shorter only where the object's length it names ends; a 416 must name a length the range starts after; a 200 to a ranged request is cut here), `head`, `put` (the body's SHA-256 signed, so a body cut short is refused by the server), `delete` (a missing key is fine, a missing bucket an error), `list` and `list_page` (ListObjectsV2 with continuation tokens and a delimiter; a page with keys outside the prefix, without `IsTruncated`, with fewer entries than its `KeyCount`, truncated without a token or with a token named before, or XML that does not parse is an error, never a partial listing), the server's clock from each listing. A server that refuses the local time (`RequestTimeTooSkewed`) gives its own and the bucket signs with that
- `netfs::sigv4`: AWS Signature Version 4 in the Authorization header (`sign` and its steps `canonical_request`, `string_to_sign`, `signing_key`; `uri_encode`, `canonical_query`, `amz_date`); `Credentials` with an optional session token, whose `Debug` leaves the secret out
- `netfs::dav::Dav`: a WebDAV client (RFC 4918) below a base folder with Basic authentication: `options` (the classes; `Caps::locks`), `get`, `get_range` (checked as S3's), `put`, `mkcol`, `move_to` (with or without overwriting; `Error::Exists`; not tried again, as a MOVE done whose answer was lost would find its source gone; `Dav::retry` for a caller's own tries), `delete`, `delete_dir`, `list` (PROPFIND with Depth 1: entries outside the folder or below its members, files without size or time, entries or property blocks with an error status, XML that does not parse are errors, never a partial listing; hrefs as paths or URLs, encoded or not), `stat` (Depth 0), `lock` / `refresh` / `unlock` (exclusive write locks with a timeout; `lock` and `refresh` give a `Lock` with the time the server granted, which may be less than asked, from its lockdiscovery; `Error::Locked`; taking a lock is not tried again)
- `netfs::sftp::Sftp`: an SFTP client (version 3) over any `netio::Stream`, an SSH channel of `netio::ssh` among them: `stat`, `read_file`, `read_range` (READs in flight; a short answer is asked for again; more data than asked, data after the end, an answer to no request are protocol errors), `write_file` (WRITEs in flight, `fsync@openssh.com` where offered, the size afterwards and CLOSE checked; exclusive creation), `list`, `mkdir`, `remove`, `rmdir`, `rename` (`posix-rename@openssh.com` for an atomic replace), `realpath`; the server's limits (`limits@openssh.com`); with `Sftp::connect` a new session after a broken connection and the operation again (Retry; not a rename, which is not idempotent: `Sftp::retry` for the caller's own tries). `netfs::sftp::proto`: the protocol without I/O for both sides, every packet bounded
- `netfs::Error` (NotFound, Exists, Locked, Denied, Server, Protocol, Http, Connection) and `netfs::Retry`: transient failures (the connection, 500, 502, 503, 504, 429, S3's SlowDown) are tried again with doubling waits and a random part

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...HEAD
