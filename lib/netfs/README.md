# jflib-netfs

Clients for files on servers, part of [JFLib](https://jflib.org): Amazon S3 and the many services
that speak its API (MinIO, Ceph, Garage, Cloudflare R2 and others), with AWS Signature Version 4,
WebDAV (Nextcloud, ownCloud, Apache, nginx, a NAS) and SFTP (OpenSSH and every server that speaks
its version 3).
It is plain Rust, without the standard library and without a line of `unsafe` code, on top of
JFLib's own HTTP client, so TLS, proxies, connection pools and timeouts are set in one place.
Backups (JFLib's `cas` keeps whole repositories on all three with it), uploads, sync tools and
anything else that keeps data on a server can use it.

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

A WebDAV server is a base folder and a login:

```rust
use jflib::netfs::dav::{Config as DavConfig, Dav};
use jflib::netio::client::Client;

let client = Client::new().with_connector(jflib::netio::trust::system_connector(Vec::new()));
let cfg = DavConfig::new("https://cloud.example.org/remote.php/dav/files/anna/", "anna", &password).ok_or("bad URL")?;
let dav = Dav::new(cfg, client);
dav.mkcol("Backups")?;
dav.put("Backups/notes.txt", b"...")?;
for e in dav.list("Backups")?.entries {
    println!("{} {} bytes{}", e.path, e.size, if e.dir { " (folder)" } else { "" });
}
dav.move_to("Backups/notes.txt", "Backups/old.txt", false)?;   // Exists if old.txt is there
```

It reads files whole or in ranges, writes, makes folders, moves with or without overwriting,
deletes, lists a folder (PROPFIND with Depth 1) and takes, renews and gives up exclusive locks on
servers with class 2; `Lock::timeout_s` is the time the server says it granted, which may be less
than asked (RFC 4918 10.7).

SFTP runs over any of JFLib's streams; over SSH that is a channel of `netio::ssh`. That channel
runs sftp-server as a command for now (`Run::Exec` with its path, `/usr/lib/openssh/sftp-server`
on Debian and Ubuntu): `netio::ssh` does not send the `subsystem` request yet, so accounts that
allow SFTP alone (`ForceCommand internal-sftp`) refuse it. With a connector the client makes a
new session whenever a connection breaks and tries the operation again:

```rust
use jflib::netfs::sftp::{connector, Sftp, Write};

let sftp = Sftp::connect(connector(move || open_channel()))?;   // an SSH channel with sftp-server
sftp.write_file("backups/notes.txt", b"...", Write { exclusive: true, fsync: true })?;
let head = sftp.read_range("backups/notes.txt", 0, 100)?;
sftp.rename("backups/notes.txt", "backups/old.txt", true)?;   // posix-rename: atomic replace
```

Reads and writes keep several requests in flight, and a read that the server answers short is
asked for again. `sftp::proto` is the protocol without I/O for both sides, for tests and servers.

## What it checks

Nothing a server answers is taken on trust beyond what can be checked. A body must come with its
length, so a connection that drops in the middle is an error and never a shorter object. A ranged
read must return the range asked for, shorter only where the object ends by the length the
server names, and a 416 that names a length must name one the range starts after; a server that
ignores `Range` is handled by cutting the whole object. A listing is read page by page, and
every page must come with its length, name the prefix asked for (where it names one), hold only
keys below it, as many entries as its
`KeyCount` says, say whether more follow and name a continuation token no page before named: a
listing that is cut short, loops or does not parse is an error, never a part of the objects that
looks like all of them. Gaps remain where a server counts less: a page -- any, not only the
last -- that leaves keys out and has no `KeyCount` to count them, and a page whose `KeyCount`
counts the keys alone and leaves a common prefix out. S3 always sends `KeyCount` with both
counted, but some servers leave it out (rclone's on an empty listing) or count only the keys, so
both have to be taken; a listing from such a server is as whole as the server makes it. A common
prefix more than one level below the prefix (the delimiter right after it, `reports//`, is one
level), a `Last-Modified` that is no date and a 416 for a
range that starts inside the object (asked again by its size where the 416 names none) are
errors, and so is a key a listing names twice. A PROPFIND answer must name the folder asked for
itself, or it says nothing about it; one that leaves members out cannot be found out, as Depth 1
says nothing of how many there are. Keys come URL-encoded, so a key with characters XML
cannot carry still lists. A missing bucket is an error, not an empty one. A PROPFIND answer must list only
entries directly in the folder asked for, each once, give every file its size and time and carry
no error status; anything else is an error too. SFTP's packets are bounded and the server's limits kept, a folder's listing
must make progress, name each entry once and every name in UTF-8 (a name changed on the way could stand for
another file), a file written must have its size afterwards, told by the server, and its CLOSE must succeed, and an answer to no request or more data than
asked for ends the session.

Transient failures (the connection, 500, 502, 503, 504, 429 and S3's `SlowDown`) are tried again
with waits that double and carry a random part (`Retry`); every request of a `Bucket` is safe to
repeat on its own, and of a `Dav` every one but taking a lock and MOVE. A MOVE the server carried
out whose answer was lost would find its source gone on a second try, so the caller tries again
itself and looks at source and target to know (`Dav::retry` gives the waits). A repeated write is
safe only while nobody else writes the same name: a put whose answer was lost, sent again,
replaces what another wrote meanwhile, and a delete sent again removes an object made since.
`Retry::NONE` and a client without a pool send every request once -- an answer lost then still
leaves open whether it was carried out. `put_if` and `delete_if` ask the caller before every try,
the first too (`Error::Stopped` before the first, the error of the try before after a failed
one), so a write it may no longer make (its lock lost meanwhile) is
not made -- but a client with a connection pool sends an unanswered request once more by itself
when a kept connection turns out closed (netio, for PUT and DELETE too), so a caller whose writes
must not be repeated after its check gives the store a client without a pool, as `Client::new`
is. `Dav` sends Basic authentication over https (the scheme `https`, the one netio
opens TLS for: an `HTTPS` set by hand counts as http), or over http only to this
machine (by netio's own rule for going past a proxy: a loopback address, `localhost`): to
another machine the password would go in the clear, and every request is refused. A `Bucket`
does the same for its signed requests, judged by the host a request goes to (a bucket's name
before a loopback endpoint is another host): SigV4 keeps the secret key, not the access key, a
session token or the objects, so plain http goes only to this machine unless `Config::plain_http`
says otherwise. A DELETE that a server only accepted (202) counts once the object is gone. A server that refuses the local clock
(`RequestTimeTooSkewed`) gives its own time, and the bucket signs with that from then on.

## Platforms

Wherever JFLib has sockets: Windows, Linux, macOS, iOS and Android. In the browser `jflib` leaves it
out.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::netfs`. All of JFLib's crates share one
version and are released together.

## What's new in 0.2.2

The crate is new: S3 with SigV4 (get, ranges, head, put, delete, listings in pages), checked against
AWS's own signing examples, WebDAV (files, folders, PROPFIND, MOVE, locks) and SFTP (files in
flight, fsync, atomic rename, new sessions after a broken connection); all against test servers
that break their answers on purpose, and against rclone and OpenSSH. It comes with the next release;
the [changelog](https://docs.rs/crate/jflib-netfs/latest/source/CHANGELOG.md) has the details.

## Documentation

- [API reference](https://github.com/JFLibrary/JFLib/blob/main/docs/API.md#netfs): every public item
  of `netfs`, also on [docs.rs](https://docs.rs/jflib-netfs)

## License

MIT or Apache-2.0, at your choice.
