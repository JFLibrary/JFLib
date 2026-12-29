# 17. Network programs

JFLib brings what a network program needs: an HTTP server and client, TLS, DNS, mail, SSH, a crash-safe store,
and tools that read and build packets byte for byte. You need this chapter when you write a server, an agent or
a command-line client.

The building blocks are library crates that any program can use. All of them are `no_std` and contain no
`unsafe` code. In an app of your own they come through the crate `jflib`, for example as `jflib::netio`.
[API.md](../API.md) lists every function.

| You want to | Read |
|---|---|
| answer or send HTTP requests | [HTTP server](#write-an-http-server), [HTTP client](#send-http-requests) |
| encrypt connections, get certificates | [TLS](#encrypt-connections-with-tls), [Let's Encrypt](#get-certificates-from-lets-encrypt) |
| find addresses, records and services | [DNS](#look-up-names-with-dns), [local network](#find-and-announce-services-in-the-local-network) |
| send mail, run commands elsewhere | [E-mail](#send-e-mail), [SSH](#run-commands-on-another-machine-with-ssh) |
| store data, make backups | [Databases and repositories](#store-data-on-the-disk) |
| encrypt, compress or convert data | [Cryptography](#hash-sign-and-encrypt-data), [compression](#compress-data), [JSON, XML and encodings](#read-and-write-json-xml-and-text-encodings) |
| work with the system | [Folders, processes and local sockets](#watch-folders-start-programs-use-local-sockets) |
| measure, cache, search text | [Helpers](#random-numbers-measurements-caches-and-patterns) |
| read, build or show packets | [Packets](#build-and-read-packets), [inspector](#show-packets-in-an-inspector) |

The crate `netpkt` knows these protocols without any network access of its own:

| Area | Read |
|---|---|
| Basic services | [DHCP, DNS, NTP, syslog](#read-and-write-dhcp-dns-ntp-and-syslog) |
| IPv6 | [Packets and Neighbor Discovery](#read-and-write-ipv6-packets), [choosing an address](#choose-the-best-address) |
| Switches and routers | [Spanning tree](#read-and-write-spanning-tree-frames), [RIP](#read-and-write-rip), [OSPF](#read-and-write-ospf), [BGP](#read-and-write-bgp) |
| Files and mail | [TFTP, FTP](#read-and-write-tftp-and-ftp), [SMTP, POP3, IMAP](#read-and-write-mail-protocols) |
| Management | [SNMP](#read-and-write-snmp) |
| Logging in to a network | [WLAN keys](#read-and-write-wlan-key-frames), [EAP](#log-in-to-a-network-with-eap), [RADIUS](#read-and-write-radius) |
| Remote access, addresses | [Telnet](#read-and-write-telnet), [URIs](#take-web-addresses-apart), [SSH](#run-ssh-without-sockets) |

## Write an HTTP server

`netio::Server::start` opens a port and answers every request with a function of yours, the handler:

```rust
use alloc::sync::Arc;
use jflib::netio::{Request, Response, Server, ServerConfig};
use jflib::plat::net::SocketAddr;

let Some(addr) = SocketAddr::parse("127.0.0.1:8080") else { return };
let handler = Arc::new(|req: &Request| match req.path() {
    "/hello" => Response::text(200, "hello"),
    _ => Response::new(404),
});
let server = Server::start(&addr, ServerConfig::default(), handler);   // NetResult<Server>
```

The server speaks HTTP/1.1 and keeps connections open for further requests (keep-alive). A pool of worker
threads does the work. Each worker serves one connection at a time.

It speaks HTTP/2 too, where TLS agrees on it: put "h2" first in the ALPN list of the TLS configuration.
`netio::h3::H3Server::start` serves HTTP/3 with the same handler.

> **Note:** The handler runs on a worker thread and must not panic. A panic ends the whole process.

### Set the limits

The fields of `ServerConfig` limit what clients may use:

| Field | Meaning | Default |
|---|---|---|
| `threads` | worker threads, so connections served at once | 8 |
| `max_body` | the largest request body | 64 MiB |
| `idle_ms` | how long an idle connection stays open | 30 s |
| `read_ms` | the longest wait for the next bytes of a request | 30 s |
| `write_ms` | the longest wait while an answer is sent | 60 s |
| `max_requests` | requests per connection | 1000 |

A slow client holds a worker only so long:

* The head of a request must be complete within `read_ms`.
* A body has a first `read_ms` of its own. After that it must bring `server::MIN_BODY_RATE` on average, which is
  1 KiB a second.
* Over TLS a client can send records without data. They do not help it: the read still ends after the stream's
  read timeout.

### Serve over TLS

`start_with` takes one more argument, a function that wraps every new connection. It puts TLS, or any other
stream, under the server:

```rust
let wrap: netio::server::Wrap = Arc::new(move |tcp: TcpStream| {
    let s = tls::accept(Box::new(tcp), tls_cfg.clone()).ok()?;   // None: drop the connection
    Some((Box::new(s) as Box<dyn Stream>, None))                 // the stream, the client's identity
});
let server = Server::start_with(&addr, ServerConfig::default(), handler, Some(wrap))?;
```

`tls_cfg` is a [TLS server configuration](#encrypt-connections-with-tls). The second value is the identity the
client proved, for example with a client certificate. The handler finds it in `Request::client_id`.

## Send HTTP requests

`netio::Client` sends requests, with timeouts and size limits on everything:

```rust
use jflib::netio::{trust, Client, Headers, Url};

let client = Client::new().with_connector(trust::system_connector(Vec::new()));
let Some(url) = Url::parse("https://example.org/status") else { return };
match client.get(&url, &Headers::new()) {
    Ok(answer) => { /* answer.status, answer.body_bytes() */ }
    Err(e) => report(e),    // HttpError: the address, the network, TLS, a malformed or too large answer
}
```

`Client::new()` alone speaks http. The connector adds https, here with the certificate authorities the operating
system trusts. `trust::system_connector_h2` offers HTTP/2 as well, and `Client::quic` with `trust::system_quic` tries
HTTP/3 first. Both are for `Client` alone: a `Session` (below) speaks HTTP/1.1 only, so give it the connector above.

> **Note:** These calls block. In an app with a window use `request_async` or `download`, which run on the pool
> for blocking work, or a [thread](09-threads.md) of your own.

### Choose what the client does

Compressed answers are decoded by default. Everything else is off until you switch it on:

| Setting | What it does |
|---|---|
| `with_redirects(n)` | follows up to `n` redirects, never from https to http. Credentials stay with their origin. `fetch` tells you the last URL. |
| `with_cookies(jar)` | keeps cookies in a `netpkt::cookie::Jar`. The public suffix list decides which Domain a site may set. |
| `with_pool(Pool::new())` | keeps connections open for the next requests (keep-alive) |
| `with_proxy(proxy)` | goes through an HTTP proxy, with CONNECT tunnels for https. `netio::proxy::Proxy::from_env()` reads the proxy from the environment, NO_PROXY included. |

These fields hold the limits:

| Field | Meaning | Default |
|---|---|---|
| `connect_ms` | the longest wait for a connection | 5 s |
| `timeout_ms` | the longest wait for any read or write | 30 s |
| `deadline_ms` | a limit for the whole request | `0`, none |
| `max_body` | the largest answer, counted after decoding | 64 MiB |
| `decode` | asks for gzip and br and decodes them. zstd and deflate are decoded too. | on |

### Send many requests to one server

`client::Session` keeps one connection alive for all its requests:

```rust
let mut session = client::Session::new(client, url);
let answer = session.request("GET", "/api/jobs", &Headers::new(), b"", 1 << 20)?;   // at most 1 MiB
```

### Trust a server with its own CA

The certificate of a company or test server often comes from a CA (certificate authority) of its own.
`with_connector(netio::trust::connector(..))` tells the client what to trust then:

| `ServerTrust` | Meaning |
|---|---|
| `Ca(cert)` | the certificates of this CA only, for example from a CA file |
| `Pin(digest)` | the CA with this fingerprint |
| `Ask` | trust on first use: the connection stops with `trust::UNTRUSTED` and hands you the CA, so that the user can decide |

`connector` takes the trust, a client certificate if the server wants one, and the place where an unknown CA is
put.

## Encrypt connections with TLS

`netio::tls` puts TLS 1.3 over any stream, as a server or as a client:

```rust
use jflib::netio::tls::{self, ClientConfig, Identity, ServerConfig, Trust};

// the server: a certificate chain and its key, as a CA hands them out (PEM)
let identity = Identity::from_pem(&chain_pem, &key_pem)?;
let stream = tls::accept(Box::new(tcp), ServerConfig::new(identity))?;

// the client: the system's certificate authorities, and the name the certificate must carry
let cfg = ClientConfig::new(Trust::System(Vec::new()), "example.org");
let stream = tls::connect(Box::new(tcp), cfg)?;
```

An `Identity` is a certificate chain together with its private key. `Identity::from_pem(chain, key)` takes keys in
the formats PKCS #8, SEC 1 and PKCS #1.

### Settings of a server

| `ServerConfig` | Meaning |
|---|---|
| `identities` | more certificates. The server picks by the name the client asks for (SNI). |
| `select` | a function of yours that picks the certificate, for one renewed while the server runs |
| `client_auth` | asks clients for a certificate too (mutual authentication) |
| `alpn` | the protocols the server speaks (ALPN), for example `http/1.1` |
| `tickets` | [resumed sessions](#resume-a-session) |
| `early_data` | [data in the first packet](#resume-a-session) (0-RTT) |
| `ocsp` | [OCSP stapling](#prove-that-a-certificate-is-not-revoked) |

### Settings of a client

| `ClientConfig` | Meaning |
|---|---|
| `trust` | which servers are trusted, see below |
| `identity` | the client's own certificate |
| `alpn` | the protocols to offer, the preferred one first |
| `sessions` | [resumed sessions](#resume-a-session) |
| `revocation` | [what a stapled OCSP response decides](#prove-that-a-certificate-is-not-revoked) |

| `Trust` | Who is trusted |
|---|---|
| `Trust::System(extra)` | the system's certificate authorities, and the ones in `extra` |
| `Trust::Anchors(cas)` | certificates of these CAs only |
| `Trust::Pinned(digests)` | exactly these certificates, by their SHA-256 |
| `Trust::Dane(records)` | what the server's DNS says, see [DANE](#check-answers-with-dnssec) |

### Connect to public servers

With `Trust::System(extra)` a client speaks TLS 1.3, or TLS 1.2 with ECDHE. First the chain of certificates is
checked up to a CA of the system. Then netio checks the server's own certificate once more (`x509::check_leaf`).

| System | Who checks the chain |
|---|---|
| Windows | CryptoAPI, with the stapled OCSP response |
| macOS, iOS | the Security framework, with the stapled OCSP response |
| Linux | netio, against the distribution's CA bundle, or `SSL_CERT_FILE` / `SSL_CERT_DIR` |

The CAs in `extra`, such as a company's CA, are checked under the system's own policy. On Linux they count where
the bundle gives no path. For `Client`, `netio::trust::system_connector(extra)` does all this.

A refusal names its reason: expired, revoked, another name, or an unknown CA. `netio::roots::verify_system`
gives it as a `roots::Reason`.

### Resume a session

A client that comes back can skip the certificates. The server hands out session tickets for that:

| Side | Setting | How to share it |
|---|---|---|
| Server | `ServerConfig::tickets` (`Arc<tls::Tickets>`) | one for all connections of the server |
| Client | `ClientConfig::sessions` (`Arc<tls::Sessions>`) | the client's collection of tickets |

With 0-RTT a client sends data together with its first message. It works only where the server allows it with
`ServerConfig::early_data`. The client calls `tls::connect_early`, the server reads with
`TlsStream::read_early`.

> **Warning:** An attacker can record early data and send it again. Accept only requests in it that may run
> twice.

### Prove that a certificate is not revoked

With OCSP stapling the server sends a signed statement of its CA along with the certificate. Put an
`Arc<tls::Staples>` into `ServerConfig::ocsp` and keep it current:

```rust
let staples = Arc::new(tls::Staples::new());
let next = netio::ocsp::refresh(&staples, &client, &chain, issuer)?;   // when to call it again
```

A client that checks against CAs asks for such a response. `ClientConfig::revocation` says what it does with it:

| `Revocation` | Meaning |
|---|---|
| `Stapled` | the default: refuses a certificate that the response calls revoked |
| `Required` | also refuses a certificate without a good response |
| `Off` | does not ask |

A must-staple certificate (RFC 7633) always needs a response.

### Run your own CA

`netio::x509` builds and checks the certificates of a private CA:

| Item | Use |
|---|---|
| `CertBuilder::sign_key` | builds and signs a certificate, with any kind of key |
| `sign_ext` | the same, and adds or replaces extensions, such as name constraints or a CA's purposes |
| `x509::PrivateKey` | a private key |
| `x509::CsrBuilder`, `Csr` | write and read certificate requests |
| `x509::ocsp` | checks and builds OCSP responses |

The check of a chain honours name constraints. A wildcard certificate is judged by the names it stands for. It
also honours the extended key usage of every CA on the path, so a CA for client certificates certifies no
server.

### Supported algorithms

| Purpose | Algorithms |
|---|---|
| Encryption | ChaCha20-Poly1305, AES-GCM |
| Key exchange | X25519MLKEM768, X25519, P-256, P-384 |
| Certificates and keys | Ed25519, ECDSA, RSA |

## Get certificates from Let's Encrypt

`netio::acme` gets certificates from Let's Encrypt or another CA that speaks ACME (RFC 8555). You prove that the
name is yours, and the CA issues the certificate:

```rust
use jflib::netio::{acme::{self, Acme, Http01, Identifier, NewAccount, OrderOptions}, trust, Client};

let client = Client::new().with_connector(trust::system_connector(Vec::new()));
let ca = Acme::new(client, acme::LETS_ENCRYPT)?;
let account = ca.account(account_key, &NewAccount { terms_agreed: true, ..NewAccount::default() })?;
let mut solver = Http01::new();        // its handler must already answer on port 80
let names = [Identifier::parse("example.org")];
let issued = account.issue(&names, &cert_key, &mut solver, &OrderOptions::default())?;
let identity = issued.identity(&cert_key);     // for ServerConfig, or for its `select`
```

The account key and the certificate key are both an `x509::PrivateKey`. Keep the account key
(`PrivateKey::to_pkcs8`), it stands for your account at the CA.

> **Tip:** Test against `acme::LETS_ENCRYPT_STAGING` first. The rate limits of Let's Encrypt are strict.

### Prove that a name is yours

A solver shows the CA the proof it asks for:

| Solver | Proof | What to do |
|---|---|---|
| `acme::Http01` | http-01, a file on port 80 | start a server on port 80 with its `handler(site)`, which hands all other requests to `site` |
| `acme::TlsAlpn01` | tls-alpn-01, a certificate on port 443 | call `setup(&mut tls_cfg)` on your server's configuration |
| your own `Solver` | dns-01, a TXT record | set the record at your DNS provider, with `dns01_name` and `dns01_value`. Wildcards need this one. |
| `Solvers` | several of them | combines solvers, each for its kind of proof |

### Renew a certificate

`acme.renewal_info(&cert)` asks the CA when to renew (ARI). Place the new order with `OrderOptions::replaces`
set to `acme::ari_id(&cert)`, so that the CA sees it is a renewal. A running server takes the new certificate
through `select`.

## Look up names with DNS

`netio::dns` turns names into addresses, and reads any other kind of record:

```rust
use jflib::{netio::dns, netpkt};

let addrs = dns::resolve("example.org", 443)?;                       // socket addresses, ready to connect
let mail = dns::lookup("example.org", netpkt::dns::TYPE_MX)?;        // the mail servers
```

On Linux `resolve` reads the hosts file and `resolv.conf` and asks the name servers over UDP and TCP. The other
systems use their own resolver.

`lookup(name, rtype)` takes the type of record as a constant `netpkt::dns::TYPE_*`: MX for mail servers, TXT,
SRV, CAA, TLSA, HTTPS and others. It returns a `Lookup`:

| Field | Meaning |
|---|---|
| `name` | the name the records belong to |
| `aliases` | the names before it, when aliases (CNAME) led there |
| `records` | the records |
| `ttl` | how many seconds the answer may be kept |
| `security` | what [DNSSEC](#check-answers-with-dnssec) says |

For many lookups use a `dns::Resolver`. It keeps answers as long as their TTL says. "No such record" is kept
too, as long as the zone's SOA record says.

### Ask over an encrypted connection

DNS over TLS and DNS over HTTPS hide your questions from the network. Put the servers into `Config::secure`. The
plain name servers are not asked then:

```rust
let cfg = dns::Config {
    secure: vec![dns::Server::tls(SocketAddr::new(IpAddr::V4([1, 1, 1, 1]), 853), "cloudflare-dns.com")],
    ..dns::Config::default()
};
let r = dns::Resolver::new(cfg);
for rr in r.lookup("gmail.com", netpkt::dns::TYPE_MX)?.records {
    plat::write_stdout(format!("{}\n", rr.data.text()).as_bytes());   // "5 gmail-smtp-in.l.google.com"
}
```

### Check answers with DNSSEC

DNSSEC proves with signatures that an answer is genuine. The check is off by default.
`Config::dnssec: Some(dns::Dnssec::root())` checks every answer up to the keys of the root zone:

| Result | Meaning |
|---|---|
| `Secure` in `Lookup::security` | the answer is signed and correct |
| `Insecure` in `Lookup::security` | the zone is not signed |
| an error with `code == dns::BOGUS` | the answer is forged or broken |

A host can publish its certificate in signed DNS records of the type TLSA. This is called DANE (RFC 7671).
`netio::dane::trust(&r, host, port)` makes a `Trust::Dane` of them when they are secure. Otherwise it returns
the trust in the system's CAs:

```rust
let r = dns::Resolver::new(dns::Config { dnssec: Some(dns::Dnssec::root()), ..dns::Config::system() });
let trust = netio::dane::trust(&r, "www.example.org", 443)?;
let tcp = plat::net::TcpStream::connect(&r.resolve("www.example.org", 443)?[0], 5000)?;
let tls = netio::tls::connect(Box::new(tcp), netio::tls::ClientConfig::new(trust, "www.example.org"));
```

### Link-local name servers

An IPv6 link-local address is valid on one network interface only, so it needs a zone. A line
`nameserver fe80::1%eth0` in `resolv.conf` names the interface, `%2` gives its number. JFLib keeps the zone in
`SocketAddr::scope`, which becomes `sin6_scope_id` of the socket address.

| Function | What it does |
|---|---|
| `netio::dns::Config::system()` | reads this computer's name servers. On Windows it takes those of the adapters, with their scope (`plat::net::dns_servers`). |
| `plat::net::ip_scope_parse` | reads an address with its zone |
| `if_index` | the number of an interface by its name. Linux reads `/sys/class/net/NAME/ifindex`. |
| `local_addrs` | the computer's own addresses |
| `SocketAddr::parse`, `Display` | read and write `[fe80::1%2]:53` |

## Find and announce services in the local network

Printers, media players and many other devices announce themselves in the local network, without a server.
`netio::mdns` finds them and announces services of your own, with Multicast DNS and DNS-SD (RFC 6762, 6763).

```rust
use netio::mdns;
for p in mdns::browse("_ipp._tcp", 1500)? {
    plat::write_stdout(format!("{} at {}:{}\n", p.instance, p.host, p.port).as_bytes());
}
```

This asks for printers and waits 1500 ms for answers. Each result has the host, the port, the addresses and the
TXT entries, which hold details as key and value.

| Function | What it does |
|---|---|
| `mdns::browse` | lists the instances of a service type once |
| `mdns::Browser` | watches a service type and reports instances that come and go |
| `mdns::resolve` | finds the addresses of a name under `.local`. On Linux `dns::resolve` answers `.local` this way too. |
| `mdns::Responder` | announces services of your own |

### Announce a service

```rust
let r = mdns::Responder::new()?;
let reg = r.register(&mdns::Service::new("Lab server", "_http._tcp", 8080).txt("path", Some(b"/")))?;
let name = reg.wait(5000)?;   // "Lab server._http._tcp.local", or "Lab server (2)..." when taken
```

The responder first asks whether the name is free. If another device holds it, the service is renamed to "Name
(2)". Keep the returned `Registration`. When you drop it, the service says goodbye and disappears from the lists
of the others.

> **Note:** The app's manifest needs `net.mdns query` for asking and `net.mdns announce` for a responder.

Port 5353 is shared with the responder of the operating system.

## Send e-mail

`netio::smtp::send` hands a message to a mail server. A `Mail` has a text and, if you like, an HTML version of
it. Subjects may contain any character (RFC 2047).

```rust
use jflib::netio::smtp::{self, Mail, Security, SmtpConfig};

let cfg = SmtpConfig {
    host: "mail.example.org".into(),
    port: 587,
    security: Security::StartTls,
    username: "ada".into(),
    password,
    helo: "tool.example.org".into(),       // our own name
    extra_cas: Vec::new(),                 // CAs trusted besides the system's
    timeout_ms: 30_000,
};
let mail = Mail {
    from: "ada@example.org".into(),
    to: vec!["bob@example.org".into()],
    subject: "Report".into(),
    text,
    ..Mail::default()
};
smtp::send(&cfg, &mail)?;
```

| `Security` | Connection | Usual port |
|---|---|---|
| `Security::StartTls` | starts plain and switches to TLS (STARTTLS) | 587 |
| `Security::Tls` | TLS from the start | 465 |
| `Security::None` | plain, to any server, for example a relay inside a network | 25 |

The login uses AUTH PLAIN or LOGIN, only over TLS. A user name on a plain connection is refused.

## Run commands on another machine with SSH

`netio::ssh::Client` logs in to a machine and runs commands there:

```rust
use jflib::netio::ssh::{Client, HostKeyCheck};

let tcp = plat::net::TcpStream::connect(&addr, 5000)?;
let mut ssh = Client::connect(Box::new(tcp), HostKeyCheck::Pinned("SHA256:...".into()))?;
ssh.auth_key("admin", &key)?;                          // or auth_password
let result = ssh.exec("uname -a", b"", 1 << 20)?;      // status, stdout, stderr
```

`HostKeyCheck` makes sure that you talk to the right machine. `Pinned` takes the fingerprint of its key, as
`ssh-keygen -l` shows it. `KnownHosts` reads a known_hosts file.

| Purpose | Algorithms |
|---|---|
| Key exchange | mlkem768x25519-sha256, curve25519-sha256, both with OpenSSH's strict key exchange |
| Host keys | ssh-ed25519, ECDSA, RSA with SHA-2 |
| Encryption | chacha20-poly1305, AES-GCM, AES-CTR |

For SSH without a socket, in a simulator or a test, see [Run SSH without sockets](#run-ssh-without-sockets).

## Store data on the disk

Two crates keep data safely: `datastore` is a small database, `cas` a store for backups.

### Keep records in a database

A `datastore::Store` holds collections of JSON records in one folder. It survives a crash or a power cut: a
write-ahead log makes sure that a confirmed change is never lost.

```rust
use jflib::formats::json::Value;
use jflib::datastore::{Store, StoreError};

let store = Store::open("data://db")?;                      // one process at a time
store.put("users", "ada", Value::object([("name", Value::string("Ada"))]))?;
store.write(|view, tx| {                                    // a transaction: all changes or none
    if !view.contains("users", "bob")? {
        tx.put("users", "bob", Value::object([("name", Value::string("Bob"))]));
    }
    Ok::<(), StoreError>(())
})?;
```

The records lie in a page file, which may be larger than memory. Opening the store does not read every record.
For logs that only grow use `Journal`.

An index finds records by a field instead of looking at all of them. It is stored with the records:

```rust
store.add_index("users", "email", Index::field("email").unique())?;
let ada = store.find_one("users", "email", &Key::from("ada@example.org"))?;
```

| Function | What it does |
|---|---|
| `add_index` with `Index::field` | an index over a field |
| `add_index` with `Index::by` | an index over keys that a function of yours computes |
| `unique()` | refuses a change that would give two records the same key, with `StoreError::Conflict` |
| `find`, `find_one`, `range` | read through an index |

`Store::open_encrypted` and `Journal::open_encrypted` encrypt the files with a key of 32 bytes. Take it for
example from `plat::secret::secret_get` ([chapter 20](20-secrets.md)). `rekey` encrypts a
store, changes the key, or decrypts it.

### Keep backups in a repository

A `cas::Repo` cuts files into chunks and stores every chunk once, however many backups contain it. All data is
encrypted. A snapshot describes one backup and is signed.

```rust
use jflib::cas::{Repo, Unlock};

let repo = Repo::open("D:/Backups/repo", Unlock::Passphrase(passphrase))?;
let newest = repo.snapshot_ids().pop();
```

Only trusted keys save and load snapshots. You name them with `CreateOptions::signer` or `trust_signer`. Any
other key gets `CasError::UntrustedSigner`.

> **Note:** The repository key protects the list of trusted keys. So the list does not keep out someone who can
> open the repository.

A repository lives in a folder (`cas::Folder`, `Repo::open(path, ..)`) or in any other `cas::Store`, through
`Repo::create_in` and `open_in`. A `Store` keeps objects by kind and name, the way S3, SFTP or WebDAV do. A
store of your own must meet three demands:

* A write is atomic and durable.
* Chunks can be read in ranges.
* `Store::lock` lets one holder in at a time.

## Hash, sign and encrypt data

The crate `crypto` has the usual building blocks. This example encrypts a text so that nobody can read or change
it:

```rust
use jflib::{crypto, plat};

let key: [u8; 32] = plat::random_bytes();
let nonce: [u8; 24] = plat::random_bytes();      // 24 bytes: random nonces are safe here
let sealed = crypto::aead::x_seal(&key, &nonce, b"header", b"the secret");
let opened = crypto::aead::x_open(&key, &nonce, b"header", &sealed);   // None if anything changed
```

| Purpose | What there is |
|---|---|
| Hashes | SHA-2 including SHA-384, SHA-3, BLAKE2b, BLAKE3 |
| Message codes (MAC), key derivation (KDF) | HMAC, HKDF, Argon2id for passwords |
| Encryption (AEAD) | ChaCha20-Poly1305, XChaCha, AES-GCM |
| Key exchange | X25519, P-256, P-384, ML-KEM |
| Signatures | Ed25519, RSA (PKCS#1 v1.5, PSS) and ECDSA P-256 / P-384, signing and verification |

### Where the random bytes come from

`crypto` never makes randomness itself, you pass it in. `plat::random_bytes` gives it on Windows, Linux, macOS,
iOS and Android. The browser has no system generator in `plat`. A web page takes `crypto.getRandomValues`.

### Old algorithms for old protocols

Some protocols are defined with algorithms that are too weak today. SHA-1 and MD5 are broken for collisions, so
new designs take SHA-256.

| Function | What it is | For |
|---|---|---|
| `sha1`, `Sha1`, `hmac_sha1` | SHA-1 | WPA2 and WPA3 |
| `pbkdf2::<H>`, `pbkdf2_sha1` | PBKDF2 over any hash, or SHA-1 | WPA2 and WPA3 |
| `aes_wrap`, `aes_unwrap` | the AES key wrap (RFC 3394). `aes_unwrap` checks the integrity value. | WPA2 and WPA3 |
| `cmac_aes` | AES-CMAC (RFC 4493) | WPA2 and WPA3 |
| `md5`, `Md5`, `md5_parts`, `hmac_md5` | MD5 and HMAC-MD5 (RFC 1321, 2104) | RADIUS |

## Compress data

The crate `compress` packs and unpacks the usual formats. Each has a pair of functions:

```rust
let packed = compress::zstd::compress(&data, 3);
let back = compress::zstd::decompress(&packed, 64 << 20);     // at most 64 MiB, None when damaged
```

`decompress` always takes the largest result you accept (`max_out`), so a small file cannot fill the memory.

| Format | Functions | Levels |
|---|---|---|
| gzip, zlib, DEFLATE | `compress::gzip::compress(data, level)`, `decompress(data, max_out)` | 0 to 9 |
| Brotli, the `br` of HTTP | `compress::brotli::compress(data, level)` | 0 to 11. `LEVEL_DEFAULT` is 5 and suits a web server's answers, 11 files that are compressed once. |
| LZ4 | `lz4::compress`, `lz4::compress_hc` for smaller blocks | only `compress_hc` |
| zstd | `compress::zstd::compress(data, level)` | 1 to 19, single-segment frames with checksums |

The crate also computes CRC-32, Adler-32 and xxHash. `Codec` picks LZ4 or zstd by name.

### Many small records

Small records compress badly one by one. A dictionary holds what they have in common, in the format of
`zstd --train`:

```rust
let dict = zstd::Dictionary::train(&samples, 16 << 10);       // at most 16 KiB
```

`compress_with_dict` uses it.

### Data in pieces

`compress::stream` handles files larger than memory and live data. `gzip::Decoder::new().decode(input, out)`
takes input as it comes and writes at most `out`. Its only memory is a window of the format's size.

| Item | Use |
|---|---|
| `gzip::Decoder` | unpacks in pieces, the other formats have one too |
| `gzip::Encoder`, `zstd::Encoder` | pack in pieces. `Flush::Sync` sends out all data so far, for live data. |
| `stream::decode_all(dec, read, write, limit)` | pumps a whole file through a decoder |

## Read and write JSON, XML and text encodings

The crate `formats` handles data formats as text and depends on nothing else. With `record!` you describe your
data as a struct and get the JSON for it:

```rust
use jflib::formats::{json, record, wire_enum};
use jflib::formats::jmap::Json;

wire_enum! { pub enum Kind { File = "file", Folder = "folder" } }
record! { pub struct Entry { pub name: String, pub kind: Kind, pub size: u64 } }

let v = json::parse(br#"{"name": "notes.txt", "kind": "file", "size": 1234}"#)?;
let e = Entry::from_json(&v).unwrap_or_default();
let text = json::stringify(&e.to_json())?;           // {"name":"notes.txt","kind":"file","size":1234}
```

`record!` gives the struct `to_json` and `from_json`, `wire_enum!` makes an enum that travels as a string. Both
belong to `formats::jmap`. A missing or mistyped member reads as its default, an unknown one is ignored. So old
and new programs read each other's data.

| Module | What it does |
|---|---|
| `formats::json` | strict JSON with limits. A number is kept exactly as it was written. |
| `formats::jmap` | typed records, as above |
| `formats::xml` | XML, see below |
| `formats::encoding` | text encodings, see below |

`json::parse_with_limits` sets limits of your own. `json::stringify_pretty(&v, limits, 2)` writes indented JSON,
for files that people read and compare (JFNetworker's `.jfnet`).

### XML

| Reader | For |
|---|---|
| `Reader` | strict XML piece by piece, with namespaces and byte offsets |
| `Lenient` | files from editors: forgives errors |
| `parse` | a small tree with limits. Refuses a DTD, comments and mixed content. |

### Text encodings

`formats::encoding` reads and writes strict UTF-8 and UTF-16, told apart by their byte-order mark. It also knows
every encoding of the WHATWG Encoding Standard, and treats them as browsers do.

| Item | What it covers |
|---|---|
| `Charset` | the single-byte sets of the web and of DOS files |
| `MultiByte` | Shift_JIS, EUC-JP, ISO-2022-JP, GBK, gb18030, Big5 and EUC-KR, with `encode` and `encode_html` |
| `label("iso-8859-2")` | finds an encoding by its label, as the standard reads labels |
| `from_code_page(932)` | finds an encoding by the number of its Windows code page |
| `decode_label` | decodes bytes by a label |
| `Decoder` | decodes input in pieces |

The old paths `agent_core::json`, `agent_core::jmap`, `base::xml` and `base::encoding` lead to the same modules.

## Watch folders, start programs, use local sockets

Servers and agents often work closely with the system. The crate `plat` has what they need.

### Watch folders for changes

`plat::watch::Watcher` reports what changes below some folders, with all their subfolders:

```rust
let w = plat::watch::Watcher::new(&roots)?;
loop {
    let changes = w.take(1000);                  // waits up to 1000 ms
    if changes.overflow { rescan(); }            // events were lost: look at the whole folder again
    for path in &changes.paths { sync(path); }   // this path changed
}
```

Every change after `new` returned is seen. A folder that is deleted or moved away is tried again every second.
Until it is back, `watching()` is false and every `take` reports `overflow` after its wait. A program that
rescans on `overflow` therefore goes on by polling. On Linux this also holds for a folder that could not be
watched or listed yet.

| System | How it is done |
|---|---|
| Windows | ReadDirectoryChangesW |
| Linux | inotify |
| Android | inotify, on the app's folders (`/data`, `/documents` ...) |
| macOS | FSEvents |
| iOS | not available |

### Start another program

```rust
let mut child = plat::process::Command { program: "git", args: &["status"], cwd: None, env: &[] }.spawn()?;
```

| Field | Meaning |
|---|---|
| `program` | a path, or a name to find in PATH. No shell is involved. |
| `args` | the arguments |
| `cwd` | the working folder, `None` for the current one |
| `env` | changes to the environment. `None` as a value removes a variable. |

The `Child` has pipes for input and output. `Child::id()` gives its process id.

> **Warning:** Dropping the `Child` ends the process and everything it started.

### Check whether a process runs

`plat::process_alive(pid)` tells whether a process with this id runs, for example the owner of a lock file or a
helper started earlier. A process of another user counts too. It works on every target, in the browser it is
always false. `plat::process_id()` is the id of your own process.

Ids are used again once a process has ended. Where that matters, a lock file should hold more than the id.

### Talk to a program on the same machine

A Unix domain socket is a connection through a file instead of a port. `plat::net::UnixListener::bind(path)`
listens, `connect_unix(path, ms)` connects, and the stream has the same calls as `TcpStream`. It works on Linux,
macOS and Windows 10 from version 1803.

`bind` removes an old socket file only when nobody listens on it any more. A file, a folder or a socket in use
stays, and `bind` fails. A dropped listener removes its socket file, but not a new one that another program has
put there meanwhile.

## Random numbers, measurements, caches and patterns

The crate `base` has small tools that servers and simulators need. They compute the same result on every target.

### Random numbers that repeat

`Pcg32` gives the same numbers for the same seed, which makes a test or a simulation repeatable:

```rust
let mut rng = base::rng::Pcg32::new(seed, 0);        // a seed and a stream
let mut one = base::rng::Pcg32::derive(seed, id);    // a generator for one of many objects
```

It is the reference PCG32. For keys and nonces use `plat::random_bytes`, see
[Hash, sign and encrypt data](#hash-sign-and-encrypt-data).

### Measure response times

`base::metrics` measures without keeping the single values:

| Type | What it measures |
|---|---|
| `Counter` | a number that only grows |
| `Gauge` | a value that goes up and down, and its maximum |
| `Hist` | a distribution: `quantile(per_mille)`, `p50`, `p95`, `p99`, `merge` |
| `Window` | the same over the last stretch of time |

```rust
let mut w = Window::new(300, 1_000_000_000);         // five minutes: 300 slots of 1 s, in nanoseconds
w.record(now, took);
let slow = w.p99(now);                               // over what is still in the window
```

`per_slot` gives the values for a chart. `Window::hist_between(from, to)` merges the slots of a time span into
one `Hist`. A time series takes a point per interval from it, as JFNetworker's `jfn_sim::series` does.

How exact is it? `Hist` is exact below 32. Above that it has 32 steps per power of two, so a quantile is at most
1.6 % off. All arithmetic is with integers. A window makes its slots with the first value, so an unused one
holds no memory. `Window::bytes()` tells what it holds, which JFNetworker counts into the memory budget of its
keyframes.

### Spread keys over several servers

`base::hashring` decides which server keeps which key (consistent hashing). When a server comes or goes, only
the keys of its own part move:

| Function | What it does |
|---|---|
| `Ring::add(member, key, vnodes)` | puts a member on the ring, with `vnodes` tokens made from its key. All devices that know the members build the same ring. |
| `owner(hash64(key))` | the member for a key: the one of the first token at or after the hash |
| `preference(h, n)` | the next `n` different members, for copies of the key |
| `preference_by` | the same, but skips members that are down or draining |
| `shares()` | how much of the ring each member has |

### Keep the entries used last

`base::lru::Lru` is a map with a limit on its number of entries and on their weight in bytes. It forgets the
least recently used ones. `insert` returns what had to go. `get` counts as a use, `peek` does not. It uses
ordered maps only, so its behaviour repeats.

### Match file names and text

`base::pattern` has the patterns of shells and of grep:

| Function | What it does |
|---|---|
| `glob(pat, name)` | matches a file name, with `*`, `?`, `[a-z]`, `[!x]`, `[[:digit:]]` and `\x`. The rules are those of fnmatch without flags. |
| `has_glob(word)` | tells whether a word contains a wildcard |
| `Regex::new(pat, syntax, icase)` | compiles a regular expression in POSIX's `Syntax::Basic` or `Syntax::Extended` |
| `find`, `find_at` | the leftmost and longest match, as byte offsets |

`glob` does not know folders. Match a path part by part, and hide dot files yourself.

A `Regex` knows classes, anchors, `* + ? {m,n}`, groups, alternatives and GNU's `\w \s \< \> \b`. It has no
back-references. It runs a Pike VM, so even `(a|a)*b` against a long text takes linear time, not exponential. A
refused pattern says why in the words of GNU grep (`ReErr::text()`). JFNetworker's shell uses this module, and
the group `pattern` of `apps/coretest` tests it.

## Build and read packets

The crate `netpkt` turns bytes into packets and packets into bytes. It opens no sockets and reads no clock, so
it always gives the same result. It was written for JFNetworker's simulator and suits packet tools and tests as
well.

A packet is built from the inside out. `Pkt` holds the payload with free room in front of it, and every header
goes into that room:

```rust
let mut p = Pkt::new(netpkt::pkt::HEADROOM, b"payload");
UdpHdr::new(40000, 53).push_v4(&mut p, src, dst);
Ipv4Hdr::new(src, dst, ipv4::PROTO_UDP, 64).push_onto(&mut p);
EthHdr { dst: gw_mac, src: my_mac, ethertype: eth::ET_IPV4 }.push_onto(&mut p);
let frame = p.into_vec();
```

Most protocols come with two kinds of types:

| Kind | Examples | What it does |
|---|---|---|
| View | `EthView`, `Ipv4View`, `TcpView` | checks the lengths once and then reads fields without copying |
| Record | `Ipv4Hdr::push_onto`, `TcpHdr::push_v4` | writes a header in front of a payload, with `Pkt::push` |

### Addresses, checksums and basic protocols

| Item | What it is |
|---|---|
| `Mac`, `Ipv4`, `Ipv6` | addresses, IPv6 in the text form of RFC 5952 |
| `Prefix4`, `Prefix6` | networks |
| `checksum::sum`, `finish`, `verify` | the Internet checksum, also with the pseudo headers of UDP and TCP |
| `update16` | adapts a checksum after one field of 16 bits changed |
| `checksum::update(ck, old, new)` | the same after any run of bytes changed (RFC 1624) |
| `crc32` | the checksum of an Ethernet frame |
| `Reassembly` | puts IPv4 fragments together again |

The crate also has 802.1Q tags, ARP, IPv4 fragmentation, and ICMP errors with the packet they quote.

### Translate addresses (NAT)

A router with NAT replaces addresses and ports in passing packets. `nat::rewrite` does it in place and adapts
every checksum it touches:

```rust
nat::rewrite(pkt, Side::Src, addr, Some(port));      // Side::Dst for the way back
```

| Function | What it does |
|---|---|
| `nat::rewrite` | changes the source or destination address, and the port if you give one |
| `nat::rewrite_quoted` | does the same to the packet that an ICMP error quotes, and to the error's own checksum (RFC 5508) |
| `nat::Flow::of` | reads what translation and filters look at: addresses, ports or the ICMP identifier, type and code, TCP flags, fragment position |
| `Flow::quoted` | reads the same from a quoted packet |

What changes depends on the packet:

* The checksums of the IPv4 header, TCP and UDP follow, with the pseudo header. A UDP checksum of 0 stays 0.
* An ICMP query has no port. Its identifier changes instead.
* In a later fragment only the address changes, because the ports are in the first one.

### Read HTTP from pieces

`http::Parser` reads HTTP/1.1 from pieces of any size. The rules are those of `netio::http`.

| Function | What it does |
|---|---|
| `push` | adds bytes and gives the next event |
| `poll` | gives the events after it, pipelined messages one after the other |
| `finish` | tells the parser that the stream has ended |
| `http::encode_request`, `encode_response`, `encode_chunked` | write messages |

The event `More` asks for more bytes. A message then arrives as one `Head`, any number of `Data` and an `End`.

## Show packets in an inspector

`decode` takes a frame apart the way capture tools do. You need it for a packet list, a detail view or a filter:

```rust
let (proto, line) = decode::info(&frame);        // the topmost protocol and a one-line summary
for layer in decode::layers(&frame) { /* layer.title, layer.fields, layer.problems */ }
```

| Function | What it gives |
|---|---|
| `decode::info` | one line about a frame |
| `decode::layers(frame)` | every layer with its fields, their position in the bytes and the problems found |
| `decode::proto_mask` | bits for a filter, such as `decode::P_BGP` |
| `decode::ip_mask`, `decode::stack_ip` | the same for packets without a link header, as on serial lines |
| `pcapng::Writer`, `pcapng::read` | write and read capture files for Wireshark |

### How protocols are recognised

| Protocol | Recognised by | Filter bit | Example of a summary |
|---|---|---|---|
| DHCP | ports 67 and 68 | `P_DHCP` | "DHCP Discover - Transaction ID 0x3d1d" |
| DNS | port 53 | `P_DNS` | "Standard query response 0x1234 A www.lab CNAME web.lab A 10.0.2.20" |
| STP, RSTP | LLC header | `P_STP` | "RST. Root = 4096/0/02:4a:00:00:01:00  Cost = 0  Port = 0x8001" |
| RIP | port 520 | `P_RIP` | "RIPv2 Response, 3 routes", "RIPv1 Request for the whole table" |
| ICMPv6 | IPv6 header | `P_ICMPV6` | "Neighbor Advertisement 2001:db8::5 (sol, ovr) is at 02:4a:00:00:01:01" |
| OSPF | IP protocol 89 | `P_OSPF` | "Hello Packet, DR 10.0.0.2, BDR 10.0.0.1, 3 neighbors", "LS Update, 2 LSAs" |
| EAPOL | ethertype 0x888E | `P_EAPOL` | "Key (Message 2 of 4)" |
| BGP | port 179 | `P_BGP` | "OPEN Message, AS 65001, hold time 180, ID 1.1.1.1, KEEPALIVE Message" |
| TFTP | port 69, or its shape between two ports above 1023 | `P_TFTP` | "Data Packet, Block: 3 (last)" |
| FTP | port 21, data on port 20 | `P_FTP` | "Request: USER anna" |
| SMTP | ports 25 and 587 | `P_MAIL` | "C: EHLO pc1", "C: DATA fragment, 345 bytes" |
| POP3 | port 110 | `P_MAIL` | "S: +OK 2 messages" |
| IMAP | port 143 | `P_MAIL` | |
| SNMP | ports 161 and 162 | `P_SNMP` | "GetRequest 4660: SNMPv2-MIB::sysName.0" |
| Telnet | port 23 | `P_TELNET` | |
| RADIUS | ports 1812, 1813, 1645, 1646 | `P_RADIUS` | |

NTP and syslog are taken apart as well. The protocol itself comes back as a `Proto`, for example `Proto::Ftp`,
`Proto::FtpData`, `Proto::Smtp` or `Proto::Pop3`.

### What the detail view shows

Every protocol shows all its fields. These also show problems, or have something special:

| Protocol | What you see |
|---|---|
| RIP | One field per entry. Problems: a field of version 1 that must be zero, metrics outside 1 to 16, masks with gaps, bytes after the last entry. |
| OSPF | Every LSA with its bytes. Problems: a wrong checksum of the packet or an LSA, another version, lengths that do not add up. |
| EAPOL | The title "802.1X Authentication, EAPOL-Key (Message 3 of 4)", the bits of Key Information by name, the RSN element and the KDEs of plain key data. |
| BGP | Each capability, attribute, withdrawn route and prefix. A problem is what a receiver would answer with a NOTIFICATION. The rest of a message from an earlier segment is shown as such. |
| FTP, POP3 | Each line with its command, code or status. |
| SMTP | Each line with its command, code and enhanced code, and the lines of a message after DATA. |
| IMAP | Each line with its tag, command or status and response code. |
| SNMP | The names of the objects. A BER error is a problem at its place. |
| SNMPv3 | msgFlags, the user and the scoped PDU, or "verschlüsselt" (German for encrypted). |
| RADIUS | Every attribute. A hidden password stays hidden, and EAP is one line. |
| EAP | A layer of its own under EAPOL. |
| SSH | The identification line and packets in the clear, after that "verschlüsselt". |

## Read and write DHCP, DNS, NTP and syslog

### DHCP

`dhcp` reads and writes the messages with which a device gets its address (RFC 2131, 2132):

```rust
let mut m = Dhcp::new(dhcp::OP_REQUEST, xid, mac);
m.set(Opt::MsgType(MsgType::Discover));
m.set(Opt::Params(vec![1, 3, 6, 15]));
let payload = m.to_bytes(dhcp::BOOTP_MIN);
```

| Item | What it does |
|---|---|
| `Dhcp` | a message with typed options, which keep their order |
| `DhcpView` | reads a message from bytes |
| `Opt::RelayInfo` | the option a relay adds (RFC 3046) |
| `to_bytes(dhcp::BOOTP_MIN)` | writes the message and pads it to the usual 300 bytes |

An option that is too long for one field is split when written and joined when read (RFC 3396).

### DNS

```rust
let q = dns::Message::query(id, "www.lab", dns::TYPE_A, true).to_bytes();
let answer = dns::Message::parse(&reply)?;          // answers, authority, additional
```

A `Message` (RFC 1035) has a header, questions and records: A, AAAA, NS, CNAME, PTR, MX, SOA, TXT and more.
Names are compressed when written and expanded when read. A loop in them is refused.

| Function | What it does |
|---|---|
| `to_bytes_max(512)` | writes at most 512 bytes. It leaves out whole records and then sets the flag TC (truncated). |
| `reverse_v4` | the name for a reverse lookup |
| `is_subdomain` | whether a name lies in a zone |

To ask a real name server, use [`netio::dns`](#look-up-names-with-dns).

### NTP and syslog

| Module | What it has |
|---|---|
| `ntp` | the header of 48 bytes, timestamps (`Ts`) that keep whole nanoseconds, and `offset_delay` for the clock's error |
| `syslog` | `pri` for the priority, the message forms of BSD and IOS, and `parse` |

## Read and write IPv6 packets

`ipv6` handles packets, `icmpv6` the messages that keep an IPv6 network running. This asks for the MAC address
of a neighbour and splits a large packet:

```rust
let group = target.solicited_node();
let msg = Nd::ns(target, Some(my_mac)).encode(src, group);      // with the checksum
let pkt = Ipv6Hdr::new(src, group, ipv6::NH_ICMPV6, 255).packet(&msg);
let nd = Nd::parse(&Icmp6View::parse(body)?).ok()?;            // then nd.check_ip(src, dst, hops)
let parts = ipv6::fragment(&big, 1280, id)?;                    // 1280 bytes, then the rest
```

### Packets, extension headers and fragments

| Item | What it does |
|---|---|
| `Ipv6View` | reads a packet |
| `ext_headers` | lists its extension headers |
| `upper_layer` | finds the header that carries the payload |
| `Ipv6Hdr::packet`, `push_onto` | write the fixed header |
| `fragment(packet, mtu, id)` | splits a packet as a sender does, in multiples of 8 bytes (RFC 8200 4.5) |
| `frag` | reads a fragment header |
| `Reassembly6::add` | joins fragments, checks offsets and lengths, and refuses overlaps (RFC 5722) |

### ICMPv6 and Neighbor Discovery

With Neighbor Discovery (RFC 4861) devices find each other and their router.

| Item | What it does |
|---|---|
| `Icmp6` | echo and the errors of RFC 4443, with the checksum over the pseudo header |
| `error_quote` | the part of a packet that an error quotes. It fills the minimum MTU of 1280 bytes. |
| `ns`, `na` | ask for a neighbour, and answer |
| `rs` | asks for a router |
| `Nd` | all messages: also router advertisements with their flags and lifetimes, and redirects |
| `Nd::parse`, `check_ip` | read and check a message (RFC 4861 6.1 and 7.1), an `NdErr` says what is wrong |

The options are the link-layer address of source and target, prefix information, the MTU and the redirected
header. The checks are these:

* The hop limit is 255 and the code is 0.
* The lengths of the options are right.
* A router advertisement comes from a link-local address.
* Duplicate address detection (DAD) goes only to a solicited-node group.

| Address helper | What it gives |
|---|---|
| `Ipv6::solicited_node` | the group in which a neighbour is asked |
| `Ipv6::link_local_of(mac)`, `eui64_in(prefix, mac)` | an address made from the MAC (RFC 4291 appendix A) |
| `Mac::of_ipv6_multicast` | the MAC of a group |

## Choose the best address

A name often leads to several addresses, IPv4 and IPv6. `addrsel` puts them in the order in which a program
should try them (RFC 6724 6):

```rust
let mut d = vec![addrsel::Dest::new(v4, Some(my_v4)), addrsel::Dest::new(v6, Some(my_v6))];
addrsel::sort(&mut d);                              // v6 first: precedence 40 against 35
```

`Dest::new(addr, Some(src))` takes a destination and the source address it would be reached from. `None` stands
for one that cannot be reached. `src_len` is the length of the source's prefix. `src_deprecated` says that its
preferred lifetime has ended.

A host with a global IPv6 address tries IPv6 first. One with only a link-local IPv6 address tries IPv4 first.

### The rules in their order

1. Destinations that cannot be reached come last.
2. Source and destination have the same scope.
3. The source is not deprecated.
4. Source and destination have the same label.
5. The higher precedence wins.
6. The smaller scope wins.
7. Between two IPv6 destinations the longest common prefix with the source wins. It counts up to the length of
   the source's prefix, as in glibc.
8. Otherwise the given order stays, because `sort` is stable.

`scope`, `precedence` and `label` give the values of the RFC's sections 3.1, 3.2 and its default table in 2.1.
There an IPv4 address counts as ::ffff:a.b.c.d. The RFC's rules 4 and 7 (home addresses, native transport) need
Mobile IPv6 and tunnels. They are left out.

## Read and write spanning tree frames

Switches use the spanning tree protocol to avoid loops. They exchange BPDUs, small frames that name the root of
the tree and the way to it. `stp` has those of STP (802.1D-1998: Configuration and TCN) and RSTP (802.1D-2004:
RST).

```rust
let t = Times { msg_age: 0, max_age: 20, hello: 2, fwd_delay: 15 };     // seconds
let me = BridgeId::new(4096, mac);
let b = Bpdu::rst(stp::F_PROPOSAL, me, 0, me, PortId::new(128, 1), t).with_role(Role::Designated);
let frame = b.frame(port_mac);                      // 60 bytes, padded
let back = stp::of_frame(&frame);                   // Some(b)
```

| Item | What it is |
|---|---|
| `BridgeId` | priority with the system ID extension, then the MAC. The lower one is better. |
| `PortId` | priority in steps of 16, and the port number |
| `Role` | the role of a port in an RST BPDU |
| `F_PROPOSAL`, `F_AGREEMENT`, ... | the flags |
| `path_cost(kbps)` | the cost of a link after 802.1D-2004 Table 17-3: 20 000 for 1G, 2 000 for 10G, 200 for 100G |
| `Bpdu::parse` | reads a BPDU and checks the protocol identifier, type and length (9.3.4). An MST BPDU reads as an RST BPDU. |
| `Bpdu::frame(src)` | writes the 802.3 frame with LLC 42 42 03 to 01:80:c2:00:00:00 |
| `stp::of_frame` | reads such a frame back |

## Read and write RIP

RIP is a simple routing protocol: routers tell their neighbours which networks they reach. `rip` has version 2
(RFC 2453) and version 1 (RFC 1058).

```rust
let m = rip::Rip::response(2, vec![rip::Rte::v2(net, Ipv4::UNSPECIFIED, 2, 0)]);
let mut p = Pkt::new(netpkt::pkt::HEADROOM, &m.to_bytes());
UdpHdr::new(udp::PORT_RIP, udp::PORT_RIP).push_v4(&mut p, src, rip::GROUP);
let heard = rip::RipView::parse(payload).map(|v| rip::Rip::read(&v));
```

| To write | What it does |
|---|---|
| `response` | a message with routes. You split at `rip::MAX_ENTRIES` yourself. |
| `request_all` | asks for the whole table |
| `Rte::v2(prefix, next_hop, metric, tag)` | an entry of version 2 |
| `Rte::v1(addr, metric)` | an entry of version 1 |
| `Auth::password` | an entry with a password in plain text |

| To read | What it gives |
|---|---|
| `RipView` | command, version and the complete entries of 20 bytes |
| `routes()` | the entries without the authentication entry |
| `auth()` | the authentication entry (RFC 2453 4.1), its password with `text()`. Keyed MD5 is recognised, not checked. |
| `trailing()` | bytes after the last entry |
| `Rte::prefix()` | the destination of a version 2 entry. Version 1 has no mask, the receiver has to work it out. |

## Read and write OSPF

With OSPF routers share a map of the whole network. `ospf` has version 2 (RFC 2328 appendix A). The map consists
of LSAs (link state advertisements), each a piece from one router.

```rust
let hdr = ospf::Header { kind: ospf::T_HELLO, router: rid, area: 0, autype: ospf::AU_NULL, auth: [0; 8] };
let bytes = ospf::Packet { hdr, body: ospf::Body::Hello(hello) }.to_bytes();
let back = ospf::OspfView::parse(&bytes).filter(|v| v.checksum_ok()).map(|v| ospf::Packet::read(&v));
```

### Packets

`Packet::to_bytes` fills in the length and the checksum, `Packet::read` turns a view into a record.

| Item | What it is |
|---|---|
| `Header` | the fields all packets share |
| `Body::Hello` | finds neighbours |
| `Dd` | describes the database |
| `Lsr` | asks for LSAs |
| `Lsu` | an update with LSAs, kept byte for byte |
| `Ack` | confirms LSAs |

`OspfView` reads the header of 24 bytes: version, type, length, router ID, area, checksum, authentication type
and field. `checksum_ok()` checks the IP checksum without the authentication field. `lsu_spans()` finds the LSAs
of an update.

### LSAs

```rust
let lsa = ospf::Lsa::new(ospf::LSA_ROUTER, rid, rid, ospf::INITIAL_SEQ, ospf::OPT_E, body).to_bytes();
assert!(ospf::lsa_checksum_ok(&lsa));
```

| Item | What it does |
|---|---|
| `Lsa::parse`, `Lsa::new(..).to_bytes()` | read and write an LSA, with its `LsaHeader` |
| `LsaBody::Router`, `Network`, `Summary`, `External`, `Other` | the contents. `Summary` stands for the types 3 and 4. |
| `lsa_checksum`, `lsa_checksum_ok` | the Fletcher checksum (12.1.7) |
| `set_age` | changes the age, which the checksum does not cover |
| `compare` | tells which of two instances is more recent (13.1) |
| `LsaKey` | names an LSA |

The constants of appendix B are there too, such as `MAX_AGE`, `LS_REFRESH_TIME`, `MIN_LS_INTERVAL` and
`MIN_LS_ARRIVAL`. So are the option bits, the DD flags and the types of LSAs and links.

## Read and write BGP

BGP connects the networks of the Internet. Its messages run over TCP, so you first cut them out of the byte
stream. `bgp` has the messages of BGP-4 (RFC 4271).

```rust
let caps = vec![bgp::Cap::Mp { afi: bgp::AFI_IPV4, safi: bgp::SAFI_UNICAST },
                bgp::Cap::RouteRefresh, bgp::Cap::As4(65001)];
let open = bgp::Message::Open(bgp::Open::new(65001, 180, rid, caps)).to_bytes(true);
while let Some(n) = bgp::frame(&stream)? {                  // Err: the NOTIFICATION to send
    let m = bgp::Message::read(&stream[..n], as4)?;
    stream.drain(..n);
}
```

| Function | What it does |
|---|---|
| `frame(stream)` | checks the header and gives the length of the first message once all of it is there. `Ok(None)` means that more bytes are needed. |
| `Message::read(bytes, as4)` | reads a message |
| `to_bytes(as4)` | writes it back, the same bytes |

`as4` says whether both sides agreed on AS numbers of 4 octets. An AS (autonomous system) is one network with
its own number.

### The messages

| `Message` | Contents |
|---|---|
| `Open` | version, AS, hold time, identifier and the capabilities (RFC 5492) |
| `Update` | withdrawn routes, path attributes in their order with their flags, and the new prefixes (NLRI) |
| `Notification` | an error, after which the connection ends |
| `Keepalive` | shows that the other side is still there |
| `RouteRefresh` | asks for all routes again (RFC 2918) |

The capabilities are `Cap::Mp`, `RouteRefresh`, `As4` and `Other`. An AS above 65535 stands as `AS_TRANS` in
`Open`, the real number in the 4-octet capability.

### Path attributes

| `AttrVal` | Meaning |
|---|---|
| `Origin`, `NextHop`, `Med`, `LocalPref` | the usual attributes |
| `AsPath` | the way through the networks, as `Segment`s of the kinds AS_SEQUENCE and AS_SET, with numbers of 2 or 4 octets |
| `AtomicAggregate`, `Aggregator` | a summarised route |
| `Communities` | marks on a route (RFC 1997) |
| `As4Path`, `As4Aggregator` | the 4-octet form for old routers |
| `Other` | an unknown attribute, byte for byte |

`Attr::new(val)` gives an attribute its usual flags, and the extended length bit when the value needs it.
`path_len` counts an AS_SET as one AS. `path_text` writes a path as "65002 {65010,65011}".

### Errors

What a receiver must refuse (6.1 to 6.3) comes back as a `BgpErr`. It holds the code, subcode and data of the
NOTIFICATION to send. `error_name` and `code_name` give the names, also of the Cease subcodes (RFC 4486).

| Part | What is checked |
|---|---|
| Header | marker, length, type |
| `Open` | version, hold time, identifier, unknown parameters |
| `Update` | flags and lengths of attributes, a missing well-known attribute, ORIGIN, AS_PATH, prefixes |

## Read and write TFTP and FTP

### TFTP

TFTP is a very simple file transfer, used by network devices to load their configuration. `tftp` has its packets
(RFC 1350) with options (RFC 2347).

```rust
let rrq = tftp::Packet::Rrq {
    file: "r1-config".into(), mode: "octet".into(),
    opts: vec![("blksize".into(), "1428".into())]
};
let ack = tftp::Packet::parse(payload)?;             // Packet::Ack { block: 1 }
```

| `Packet` | Meaning |
|---|---|
| `Rrq`, `Wrq` | asks to read or write a file, with a mode and options |
| `Data`, `Ack` | one block, and its confirmation |
| `Error` | an error. `error_of(code)` takes the text of the RFC. |
| `Oack` | the options the server accepts |

| Item | What it does |
|---|---|
| `TftpView` | reads the fields with their offsets, `Bad` says what is wrong |
| `opt("blksize")` | reads an option, upper and lower case are the same |
| `to_netascii`, `from_netascii` | convert line ends |
| `looks_like` | recognises a packet by its shape. A transfer leaves port 69 at once (RFC 1350 4), so the port does not help. |

### FTP

`ftp` has the control connection (RFC 959), on which commands and replies travel as lines:

```rust
let mut replies = ftp::ReplyReader::new();
for r in replies.push(&bytes) { /* r.code, r.text() */ }
let (_, port) = ftp::host_port("Passive mode on (10,0,0,9,117,49).").unwrap_or_default();
```

| Item | What it does |
|---|---|
| `Command::parse`, `to_line` | read and write a command |
| `Reply`, `to_bytes` | a reply, also over several lines (4.2) |
| `is_preliminary`, `is_ok`, `is_intermediate` | what the code of a reply means |
| `Lines`, `ReplyReader` | take bytes in any pieces |
| `host_port`, `fmt_host_port` | the address in PORT and in a 227 reply, wherever its six numbers stand |
| `eprt`, `fmt_eprt`, `epsv_port`, `fmt_epsv` | the newer forms (RFC 2428) |

## Read and write mail protocols

`smtp` carries mail to a server, `pop3` and `imap` fetch it, and `imf` is the message itself. To send a mail
from your program, [`netio::smtp`](#send-e-mail) is enough.

### SMTP as a client

```rust
let mut rd = smtp::ReplyReader::new();
for r in rd.push(&bytes) { /* r.code, r.status(): Some("5.1.1") */ }
```

| Item | What it does |
|---|---|
| `Command::parse`, `to_line` | read and write a command (RFC 5321) |
| `parse_path`, `fmt_path` | the address in `MAIL FROM:<a@b> SIZE=345` and `RCPT TO:<..>`. An empty address is the null reverse path. |
| `ReplyReader` | reads a server's replies from bytes in any pieces |
| `Ehlo::of_reply` | what a server can do: `has("PIPELINING")`, `size_limit()`, `auth("PLAIN")` |
| `stuff` | the bytes to send after DATA |
| `auth_plain` | the login with AUTH PLAIN (RFC 4954, 4616) |

A `Reply` may have several lines. `is_positive`, `is_intermediate`, `is_transient` and `is_permanent` tell what
it means.

### SMTP as a server

`Stream` is the server's side of a connection:

```rust
let mut st = smtp::Stream::new();
st.push(&bytes);
while let Some(line) = st.line() { answer(&mut st, line); }    // a command; after DATA: st.begin_data(max)
if let Some(d) = st.data() { keep(d); }                        // d.body (CRLF, unstuffed), d.size, d.over
```

1. `line()` gives the commands in their order, also when several come at once.
2. After DATA you answer 354 and call `begin_data(max)`.
3. `data()` gives the message once the line with the single dot has come. Doubled dots are undone. What exceeds
   `max` is counted but not kept.

`Reply::enh(550, "5.1.1", ..)` puts the enhanced status code (RFC 3463) before the text, and `status()` reads it
back. `plain_of`, `LOGIN_USER` and `LOGIN_PASS` serve AUTH.

### POP3

| Item (RFC 1939) | What it does |
|---|---|
| `Command` | a command |
| `Response` | an answer: `ok`, `err`, or `with_body` for one with several lines, whose dots `to_bytes` doubles |
| `multi_line(&cmd)` | whether an answer has several lines: LIST and UIDL without an argument, RETR, TOP, CAPA |
| `Reader` | reads answers. Tell it for each command whether a body may follow. |

### IMAP

`imap` has a subset of IMAP (RFC 9051 and 3501), mainly for a server:

| Item | What it does |
|---|---|
| `LineReader` | turns bytes in pieces into whole lines with their literals. At `Read::NeedLiteral` a server answers "+". |
| `Command::parse`, `Response::parse` | read a line |
| `tokens` | the values of a line, each an `Item`: atom, quoted, literal, list or NIL |
| `ok`, `no`, `bad`, `untagged`, `cont` | write a server's lines |
| `astring`, `quoted` | write strings |
| `SeqSet` | a set of message numbers |
| `parse_fetch` | what a client wants to fetch (`FetchItem`, `Section`) |
| `parse_search` | what it searches for (`SearchKey`) |
| `envelope`, `internal_date`, `header_of`, `text_of`, `header_fields` | build the answers |

### The message itself

`imf` has the format of a mail (RFC 5322) with the MIME that a plain text needs. A `Draft` writes one:

```rust
let msg = imf::Draft { from, to, subject, date, id, text, ..Default::default() }.to_bytes(true);
let wire = smtp::stuff(&msg);                            // the bytes after 354
```

`Draft::to_bytes(eight_bit)` writes UTF-8 text as 7bit, 8bit or quoted-printable.

| `Message` | What it does |
|---|---|
| `Message::parse` | reads a mail with CRLF or LF, and joins folded header fields |
| `get`, `set`, `prepend` | the header fields |
| `subject()`, `from()`, `to()`, `date()` | the usual fields |
| `text()` | the readable text: quoted-printable, base64, the charset and the first text part of a multipart are undone |
| `to_bytes` | writes it, header fields folded at 78 columns |

| Helper | What it does |
|---|---|
| `Mailbox` | an address with a display name, quoted or as encoded words (RFC 2047) |
| `parse_list`, `addr_ok` | read a list of addresses, check one |
| `date`, `parse_date`, `message_id` | the fields of the same name |
| `qp_encode`, `qp_decode`, `b64_encode`, `b64_decode` | quoted-printable and base64 |
| `split_multipart` | the parts of a multipart |

## Read and write SNMP

SNMP reads values from network devices, such as the name of a router or the state of a port. Every value has a
number, its OID. `snmp` has the messages of SNMPv1 (RFC 1157) and SNMPv2c (RFC 1901, RFC 3416), `mib` translates
OIDs into names.

```rust
let oid = mib::lookup("sysName.0").unwrap_or_default();
let get = snmp::Message::new(snmp::Version::V2c, "public",
    snmp::Pdu::new(snmp::Kind::Get, 4660, vec![snmp::VarBind::null(oid)]));
let answer = snmp::Message::parse(&payload)?;               // Err(snmp::Bad) for what is no SNMP
let lines: Vec<String> =
    answer.varbinds().iter().map(|vb| mib::show(vb.oid.arcs(), &vb.value, false)).collect();
```

`Message::new(version, community, pdu)` makes a message, `to_bytes` writes it and `parse` reads one.

### Requests and traps

| Item | What it is |
|---|---|
| `Pdu` | Get, GetNext, GetBulk, Set, Response, SNMPv2-Trap, Inform and Report |
| `Pdu::bulk` | a GetBulk with non-repeaters and max-repetitions |
| `TrapV1` | the trap of version 1 |
| `error_name` | the name of an error status |
| `v1_error` | the error status for version 1 (RFC 3584 4.4) |
| `trap_oid`, `generic_of` | convert between traps of version 1 and notification OIDs (RFC 3584 3.1) |
| `SYS_UPTIME_0`, `SNMP_TRAP_OID_0`, ... | the OIDs every notification carries |

### Names for OIDs

`mib` has a small MIB (a list of known objects) built in, with syntax, access and the names of enumerations:

| MIB | Contents |
|---|---|
| SNMPv2-MIB | system, snmp, the notifications |
| IF-MIB | ifTable, ifXTable, linkDown, linkUp |
| IP-MIB | ipAddrTable |
| IP-FORWARD-MIB | ipCidrRouteTable |

| Function | What it does |
|---|---|
| `lookup` | reads "sysName.0", "IF-MIB::ifDescr.2" or dotted numbers |
| `name_of` | writes "SNMPv2-MIB::sysName.0" |
| `show` | writes a value as net-snmp does: "IF-MIB::ifOperStatus.3 = INTEGER: up(1)" |
| `children` | the objects below a node, for a tree of the MIB |

### The encoding: BER

SNMP packs its values with BER (Basic Encoding Rules). `ber` has them as SNMP uses them (RFC 3417 8): only
definite lengths, the simple types and SEQUENCE.

```rust
let mut w = ber::Writer::new();
w.begin(ber::T_SEQUENCE); w.int(5); w.octets(b"public"); w.end();
```

| Item | What it does |
|---|---|
| `Reader` | reads with `seq`, `int`, `uint`, `octets`, `null`, `oid`, `value` |
| `Writer` | writes, always in the shortest form. `begin(tag)` and `end()` enclose a SEQUENCE. |
| `Oid` | an OID: `parse`, `starts_with`, `child`. It sorts in SNMP's lexicographic order. |
| `Value` | every type of SNMPv2-SMI, and the exceptions noSuchObject, noSuchInstance and endOfMibView |

What the reader refuses comes back as `ber::Bad`:

* an indefinite length, or bytes after the end
* an INTEGER without contents or beyond 64 bits, or a value outside the range of its type
* an OID that is not in its shortest form, has more than 128 arcs (parts), or an arc above 2^32 - 1

### SNMPv3: with a password

Version 3 adds users, signatures and encryption (USM). `snmpv3` has the message of RFC 3412 around the same
PDUs:

```rust
let kul = snmpv3::localize(AuthProto::Sha1, &snmpv3::password_to_key(AuthProto::Sha1, b"maplesyrup"), &engine);
let mut bytes = message.to_bytes();         // msgAuthenticationParameters: zeros of tag_len()
snmpv3::sign(&mut bytes, AuthProto::Sha1, &kul);
```

| Item | What it does |
|---|---|
| `V3`, `Usm`, `ScopedPdu` | the message and its parts |
| `password_to_key`, `localize` | make the key of one device from a password (RFC 3414 A.2) |
| `sign`, `check` | sign and check, with HMAC-MD5-96, HMAC-SHA-96 or the SHA-2 tags of RFC 7860 |
| `encrypt`, `decrypt` | AES-128-CFB (RFC 3826) |
| `engine_id_mac` | an engine ID, the number of a device, from its MAC |
| `USM_STATS_*`, `report_pdu`, `report_name` | the counters in reports, which tell a client why a message was refused |

## Read and write WLAN key frames

When a device joins a WLAN with a password, it agrees on keys with the access point. This takes four messages,
the 4-way handshake. `eapol` has these frames (IEEE 802.1X-2004, IEEE 802.11-2020 12.7.2). Their ethertype is
`eth::ET_EAPOL`, 0x888E.

```rust
let m1 = eapol::Key {
    info: eapol::KDV_SHA1 | eapol::KI_PAIRWISE | eapol::KI_ACK,
    key_len: 16, replay: 1, nonce: anonce, ..Default::default()
};
let frame = EthHdr { dst: sta, src: bssid, ethertype: eth::ET_EAPOL }.frame(&m1.pdu(eapol::VERSION_2004));
let mut pdu = m2.pdu(1);                       // message 2 of the station: KI_MIC set
let mic = crypto::hmac_sha1(&kck, &eapol::mic_input(&pdu).unwrap_or_default());
eapol::set_mic(&mut pdu, mic[..16].try_into().unwrap_or(&[0; 16]));
```

Every message but the first carries a MIC, a checksum that only the owner of the key can compute. `eapol` does no cryptography
itself. You get the bytes the MIC covers from `mic_input`: the message with its MIC field zeroed. Compute the
MIC with HMAC-SHA1-128 or AES-CMAC from `crypto`, then put it in with `set_mic`.

| Item | What it does |
|---|---|
| `EapolView` | reads the header |
| `Key` | reads and writes the key message: `KI_*` bits with the descriptor version, replay counter, nonce, IV, RSC, MIC, key data |
| `message()` | which message of the handshake it is, 1 to 4. `None` for group key messages and requests. |
| `Rsne` | the RSN element of a home network: CCMP, one of PSK, PSK-SHA256 or SAE, and the bits for protected management frames |
| `kde_gtk`, `kde_igtk` | the group keys in message 3 |
| `kdes`, `elements` | read the key data |
| `pad_key_data` | pads it for the AES key wrap |

## Log in to a network with EAP

In company networks a device logs in with a user name before a switch or an access point lets it in (802.1X).
The login itself runs over EAP (RFC 3748). The crate `eapm` has the methods EAP-MD5 and EAP-PWD as state
machines, for both sides:

```rust
let mut peer = eapm::Peer::new("anna", "secret", eapm::Method::Pwd);
let mut server = eapm::Server::new("radius", &[eapm::Method::Pwd]);
let lookup = |user: &str| (user == "anna").then(|| String::from("secret"));
let mut request = eap::Packet::identity_request(1, "").to_bytes();
loop {
    let eapm::PeerOut::Send(response) = peer.on_packet(&request, &mut rnd) else { break };
    match server.on_packet(&response, &lookup, &mut rnd) {
        eapm::ServerOut::Send(next) => request = next,
        eapm::ServerOut::Success { eap, msk, .. } => {
            peer.on_packet(&eap, &mut rnd); // now peer.msk() == msk.as_ref()
            break;
        }
        _ => break,
    }
}
```

`Peer` and `Server` take a packet and give the next one. You carry the bytes, keep the timers and pass in random
numbers. So a run is the same byte for byte every time.

### The parts

| Item | What it is |
|---|---|
| `eap::Packet` | a Request, Response, Success or Failure |
| `identity_request`, `identity_response`, `nak` | make such packets |
| `identity()`, `nak_types()` | read them |
| `Md5Data`, `md5_value` | the data of EAP-MD5. You lend the MD5 function. |
| `Pwd` | the data of EAP-PWD: `Id`, `Commit`, `Confirm` |
| `info` | one line about a packet |

On a cable EAP travels in EAPOL frames. `eapol` writes them with `start`, `logoff` and `eap_pdu`, and
`PAE_GROUP` is their address. `AKM_8021X` and `AKM_8021X_SHA256` stand for company networks in the RSN element.
Behind the switch EAP travels in [RADIUS](#read-and-write-radius).

The mathematics of EAP-PWD is in `crypto::eappwd`. It uses the group functions of `crypto::p256`: `y_for_x`,
`mul_point`, `add_points`, `neg_point`, `scalar_add`.

## Read and write RADIUS

A switch, an access point or a VPN asks a RADIUS server whether to let a user in. `radius` has the packets for
logins (RFC 2865) and accounting (RFC 2866).

```rust
let hidden = radius::hide_password(b"secret", key, &auth, crypto::md5_parts);
let mut p = radius::Packet::new(radius::ACCESS_REQUEST, id, auth);
p.push(radius::Attr::text(radius::A_USER_NAME, "admin"));
p.push(radius::Attr::bytes(radius::A_USER_PASSWORD, &hidden));
```

| Item | What it does |
|---|---|
| `RadiusView`, `Packet` | read and write a packet. A vendor's attributes stay bytes. |
| `A_*`, `attr_name`, `value_name` | attributes by number and name, and the names of their values |
| `hide_password`, `reveal_password` | hide the password in User-Password, and back (5.2) |
| `accounting_auth`, `response_auth` | the authenticators of requests and responses |

The Message-Authenticator of RFC 3579 is there too. `radius` computes no digests itself, you lend it
`crypto::md5_parts` and `crypto::hmac_md5`.

A RADIUS packet can also carry these:

| Function | What it carries |
|---|---|
| `Packet::push_eap`, `eap` | an EAP packet, in pieces of 253 bytes (RFC 3579 3.1) |
| `push_vlan`, `vlan` | the VLAN for the user (RFC 3580) |
| `push_msk`, `msk` | the key an EAP method made, hidden with `mppe_seal` and `mppe_open` (RFC 2548) |

## Read and write Telnet

Telnet mixes data with commands. Every command starts with the byte `IAC`. `telnet` separates them (RFC 854):

```rust
let mut r = telnet::Reader::new(true);
for item in r.push(&bytes) { /* Item::Data / Opt / Cmd / Sub */ }
```

| Item | What it does |
|---|---|
| `Reader` | turns bytes in pieces into `Item`s: data, a command, a negotiation or a subnegotiation |
| `parse` | the same for one buffer |
| `escape`, `to_nvt` | prepare data for sending |
| `OPT_*` | the options, such as `ECHO` and `SGA` |
| `Options` | negotiates options without endless loops (the Q method of RFC 1143). `received` gives the answer to send, `enable_us` and `enable_him` ask for a change. |

## Take web addresses apart

`uri` reads addresses as RFC 3986 does, and resolves relative links:

```rust
let base = Uri::parse("http://example.org/docs/guide.html");
let link = base.join("../images/logo.png");          // http://example.org/images/logo.png
```

| Function | What it does |
|---|---|
| `Uri::parse(s)` | takes any text: scheme, authority, path, query, fragment, with `host()` and `port()` |
| `base.join(r)` | resolves a relative address. The examples of RFC 3986 5.4 are tests. |
| `remove_dot_segments` | resolves `.` and `..` in a path |
| `u.encoded()` | escapes what a URI cannot hold |
| `percent_encode`, `percent_decode` | `%20` and the like |
| `form_encode`, `form_decode` | the data of an HTML form (`application/x-www-form-urlencoded`) |
| `http::mime_of(path)` | the Content-Type of a file by its name |

## Run SSH without sockets

`netpkt::ssh` is SSH version 2 without a network, for simulators and tests. For real machines take
[`netio::ssh::Client`](#run-commands-on-another-machine-with-ssh).

A `Core` is one side of a connection. This example connects a client with a server in the same program:

```rust
let mut client = ssh::Core::client(ssh::Config::default(), &seed_a);
let mut server = ssh::Core::server(ssh::Config::default(), vec![ssh::KeyPair::ed25519(&key)], &seed_b);
loop {
    server.push(&client.take_out());
    client.push(&server.take_out());
    for e in client.take_events() {
        match e {
            ssh::Event::HostKey { blob, .. } => client.host_key_verdict(ssh::fingerprint(&blob) == pinned),
            ssh::Event::AuthReady => client.auth_password("admin", "secret"),
            ssh::Event::AuthSuccess => { client.open_session(); }
            _ => {}
        }
    }
    // ... the server's events the same way, until both are quiet
}
```

| Function | What it does |
|---|---|
| `Core::client(cfg, &seed)`, `Core::server(cfg, keys, &seed)` | make one side. All random bytes come from the seed, so the same seed gives the same bytes. |
| `push` | takes what the connection brought |
| `take_out` | gives what to send |
| `take_events` | tells what happened |

### Decisions you make

| Event or request | Your answer |
|---|---|
| `Event::HostKey` | `host_key_verdict`: is this the right machine? |
| `Event::AuthRequest` | `auth_accept`, `auth_reject` or `auth_pk_ok`, also later if another server must be asked first |
| the other side opens a channel | `accept_channel` |
| a request on a channel | `reply` |

### Keys

| Item | What it does |
|---|---|
| `KeyPair` | makes keys from your random bytes, signs, and reads and writes OpenSSH's key files, encrypted or not |
| `fingerprint`, `parse_public`, `verify` | work with public keys |
| `crypto::rsa::PrivateKey` | generates RSA keys and signs with them |
| `dissect` | shows packets, for inspectors |

### Supported algorithms and logins

| Purpose | What there is |
|---|---|
| Key exchange | mlkem768x25519-sha256, curve25519-sha256 |
| Keys | ssh-ed25519, ecdsa-sha2-nistp256 and nistp384, rsa-sha2-256 and rsa-sha2-512 |
| Encryption | chacha20-poly1305@openssh.com, aes128-gcm@openssh.com, aes256-gcm@openssh.com |
| Encryption with a MAC | aes128-ctr and aes256-ctr, each with hmac-sha2-256 or hmac-sha2-512 |
| Logins | none, password, publickey |
| Channels | sessions, with windows |
