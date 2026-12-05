# jflib-netfs

Clients for files on servers, part of [JFLib](https://jflib.org): Amazon S3 and the many services
that speak its API (MinIO, Ceph, Garage, Cloudflare R2 and others), with AWS Signature Version 4.
It is plain Rust, without the standard library and without a line of `unsafe` code, on top of
JFLib's own HTTP client, so TLS, proxies, connection pools and timeouts are set in one place.
Backups (JFLib's `cas` keeps whole repositories in a bucket with it), uploads, sync tools and
anything else that keeps data in object storage can use it.

## How it is used

A `Bucket` is a configuration and an HTTP client. Every call is one signed request (a listing is
as many as it has pages), tried again after a transient failure.

```rust
use jflib::netfs::s3::{Bucket, Config};
use jflib::netfs::sigv4::Credentials;
use jflib::netio::client::Client;

let creds = Credentials::new(&access_key, &secret_key);
let cfg = Config::aws("eu-central-1", "my-backups", creds).ok_or("no such region")?;
let client = Client::new().with_connector(jflib::netio::trust::system_connector(Vec::new()));
let bucket = Bucket::new(cfg, client);

bucket.put("reports/2026-12.pdf", &pdf)?;
let first_kb = bucket.get_range("reports/2026-12.pdf", 0, 1024)?;
for o in bucket.list("reports/", Some("/"))?.objects {
    println!("{} {} bytes", o.key, o.size);
}
```

`Config::path_style(endpoint, region, bucket, credentials)` addresses a bucket as
`ENDPOINT/BUCKET/KEY`, the way MinIO and most self-hosted services expect it. Temporary
credentials carry their session token in `Credentials::session_token`.

## What it checks

Nothing a server answers is taken on trust beyond what can be checked. A body must come with its
length, so a connection that drops in the middle is an error and never a shorter object. A ranged
read must return the range asked for, shorter only where the object ends by the length the
server names, and a 416 that names a length must name one the range starts after; a server that
ignores `Range` is handled by cutting the whole object. A listing is read page by page, and
every page must hold only keys below the prefix, as many entries as its `KeyCount` says, say
whether more follow and name a continuation token no page before named: a listing
that is cut short, loops or does not parse is an error, never a part of the objects that looks
like all of them. A missing bucket is an error, not an empty one.

Transient failures (the connection, 500, 502, 503, 504, 429 and S3's `SlowDown`) are tried again
with waits that double and carry a random part (`Retry`); every request of a `Bucket` is safe to
repeat. A server that refuses the local clock (`RequestTimeTooSkewed`) gives its own time, and the
bucket signs with that from then on.

## Platforms

Wherever JFLib has sockets: Windows, Linux, macOS, iOS and Android. In the browser `jflib` leaves it
out.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::netfs`. All of JFLib's crates share one
version and are released together.

## What's new in 0.2.2

The crate is new: S3 with SigV4 (get, ranges, head, put, delete, listings in pages), checked against
AWS's own signing examples, a test server that breaks its answers on purpose, MinIO and rclone. It
comes with the next release; the
[changelog](https://docs.rs/crate/jflib-netfs/latest/source/CHANGELOG.md) has the details.

## Documentation

- [API reference](https://github.com/JFLibrary/JFLib/blob/main/docs/API.md#netfs): every public item
  of `netfs`, also on [docs.rs](https://docs.rs/jflib-netfs)

## License

MIT or Apache-2.0, at your choice.
