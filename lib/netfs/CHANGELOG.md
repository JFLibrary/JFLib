# Changelog of jflib-netfs

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

First release on crates.io.

### Added

- `netfs::s3::Bucket`: a bucket of Amazon S3 or a service with its API over JFLib's HTTP client (`Config::aws`, virtual-hosted, None for a region or bucket name outside S3's rules, or `Config::path_style` for MinIO, Ceph, Garage and the like): `get`, `get_range` (206 checked against the range asked for, shorter only where the object's length it names ends; a 416 must name a length the range starts after; a 200 to a ranged request is cut here), `head`, `put` (the body's SHA-256 signed, so a body cut short is refused by the server), `delete` (a missing key is fine, a missing bucket an error), `list` and `list_page` (ListObjectsV2 with continuation tokens and a delimiter, keys URL-encoded on the way so that any key lists; a page without its length, with keys outside the prefix, without `IsTruncated`, with fewer entries than its `KeyCount`, truncated without a token or with a token named before, or XML that does not parse is an error, never a partial listing -- a last page that leaves keys out without a `KeyCount` cannot be found out, as a server may leave KeyCount out; `list_page` compares a token only with the one it was asked with, a caller going through the pages keeps the tokens before), the server's clock from the last page of a listing (None when that page had no Date). A server that refuses the local time (`RequestTimeTooSkewed`) gives its own and the bucket signs with that. `put_if` and `delete_if` try again only while the caller says so (a lock lost meanwhile). A 404 to `head` is asked again with a GET, so a missing bucket is an error there too
- `netfs::sigv4`: AWS Signature Version 4 in the Authorization header (`sign` and its steps `canonical_request`, `string_to_sign`, `signing_key`; `uri_encode`, `canonical_query`, `amz_date`); `Credentials` with an optional session token, whose `Debug` leaves the secret out
- `netfs::dav::Dav`: a WebDAV client (RFC 4918) below a base folder with Basic authentication (over https or to this machine; over http to another machine every request is refused before the password would go out in the clear): `options` (the classes; `Caps::locks`), `get`, `get_range` (checked as S3's), `put`, `mkcol`, `move_to` (with or without overwriting; `Error::Exists`; not tried again, as a MOVE done whose answer was lost would find its source gone; `Dav::retry` for a caller's own tries), `delete` (`delete_if`: tried again only while the caller says so), `delete_dir`, `list` (PROPFIND with Depth 1: entries outside the folder or below its members, files without size or time, entries or property blocks with an error status, XML that does not parse are errors, never a partial listing; hrefs as paths or URLs, encoded or not), `stat` (Depth 0; "dir/" asks for a folder with its '/'), `lock` / `refresh` / `unlock` (exclusive write locks with a timeout; `lock` and `refresh` give a `Lock` with the time the server granted, which may be less than asked, from its lockdiscovery; `Error::Locked`; taking a lock is not tried again)
- `netfs::Error` (NotFound, Exists, Locked, Denied, Server, Protocol, Http) and `netfs::Retry`: transient failures (the connection, 500, 502, 503, 504, 429, S3's SlowDown) are tried again with doubling waits and a random part. `netfs::http_time` reads HTTP dates as a sender must write them (IMF-fixdate) and refuses a field out of range ("24:00:00" is no time, not the next day)

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...HEAD
