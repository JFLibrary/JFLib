# 17. Netzwerkprogramme

JFLib bringt mit, was ein Netzwerkprogramm braucht: HTTP-Server und HTTP-Client, TLS, DNS, E-Mail, SSH, einen
absturzsicheren Datenspeicher und Werkzeuge, die Pakete Byte für Byte lesen und bauen. Du brauchst dieses
Kapitel, wenn du einen Server, einen Agenten oder ein Kommandozeilenprogramm schreibst.

Die Bausteine sind Bibliotheks-Crates, die jedes Programm benutzen kann. Alle sind `no_std` und enthalten keinen
`unsafe`-Code. In einer eigenen App kommen sie über die Crate `jflib`, zum Beispiel als `jflib::netio`.
[API.md](../../API.md) führt jede Funktion auf.

| Du möchtest | Lies |
|---|---|
| HTTP-Anfragen beantworten oder senden | [HTTP-Server](#einen-http-server-schreiben), [HTTP-Client](#http-anfragen-senden) |
| Verbindungen verschlüsseln, Zertifikate bekommen | [TLS](#verbindungen-mit-tls-verschlüsseln), [Let's Encrypt](#zertifikate-von-lets-encrypt-holen) |
| Adressen, Einträge und Dienste finden | [DNS](#namen-mit-dns-auflösen), [lokales Netz](#dienste-im-lokalen-netz-finden-und-anbieten) |
| Mails senden, Befehle anderswo ausführen | [E-Mail](#e-mails-senden), [SSH](#befehle-auf-einem-anderen-rechner-ausführen-mit-ssh) |
| Daten speichern, Backups machen | [Datenbanken und Repositorys](#daten-auf-der-platte-speichern) |
| Daten verschlüsseln, komprimieren oder umwandeln | [Kryptografie](#daten-hashen-signieren-und-verschlüsseln), [Kompression](#daten-komprimieren), [JSON, XML und Zeichenkodierungen](#json-xml-und-zeichenkodierungen-lesen-und-schreiben) |
| mit dem System arbeiten | [Ordner, Prozesse und lokale Sockets](#ordner-überwachen-programme-starten-lokale-sockets-nutzen) |
| messen, zwischenspeichern, Text durchsuchen | [Helfer](#zufallszahlen-messwerte-caches-und-muster) |
| Pakete lesen, bauen oder anzeigen | [Pakete](#pakete-bauen-und-lesen), [Inspektor](#pakete-in-einem-inspektor-anzeigen) |

Die Crate `netpkt` kennt die folgenden Protokolle, ohne selbst auf das Netz zuzugreifen:

| Bereich | Lies |
|---|---|
| Grunddienste | [DHCP, DNS, NTP, syslog](#dhcp-dns-ntp-und-syslog-lesen-und-schreiben) |
| IPv6 | [Pakete und Neighbor Discovery](#ipv6-pakete-lesen-und-schreiben), [Adresse auswählen](#die-beste-adresse-auswählen) |
| Switches und Router | [Spanning Tree](#spanning-tree-frames-lesen-und-schreiben), [RIP](#rip-lesen-und-schreiben), [OSPF](#ospf-lesen-und-schreiben), [BGP](#bgp-lesen-und-schreiben) |
| Dateien und Mail | [TFTP, FTP](#tftp-und-ftp-lesen-und-schreiben), [SMTP, POP3, IMAP](#mail-protokolle-lesen-und-schreiben) |
| Verwaltung | [SNMP](#snmp-lesen-und-schreiben) |
| Anmeldung an einem Netz | [WLAN-Schlüssel](#wlan-schlüssel-frames-lesen-und-schreiben), [EAP](#mit-eap-an-einem-netz-anmelden), [RADIUS](#radius-lesen-und-schreiben) |
| Fernzugriff, Adressen | [Telnet](#telnet-lesen-und-schreiben), [URIs](#webadressen-zerlegen), [SSH](#ssh-ohne-sockets-betreiben) |

## Einen HTTP-Server schreiben

`netio::Server::start` öffnet einen Port und beantwortet jede Anfrage mit einer Funktion von dir, dem Handler:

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

Der Server spricht HTTP/1.1 und hält Verbindungen für weitere Anfragen offen (Keep-Alive). Die Arbeit macht ein
Pool von Worker-Threads. Jeder Worker bedient eine Verbindung zur selben Zeit.

Er spricht auch HTTP/2, wenn TLS sich darauf einigt: Setz „h2“ an die erste Stelle der ALPN-Liste in der
TLS-Konfiguration. `netio::h3::H3Server::start` liefert HTTP/3 mit demselben Handler aus.

> **Hinweis:** Der Handler läuft in einem Worker-Thread und darf nicht in eine Panic laufen. Eine Panic beendet
> den ganzen Prozess.

### Grenzen festlegen

Die Felder von `ServerConfig` begrenzen, was Clients verbrauchen dürfen:

| Feld | Bedeutung | Standard |
|---|---|---|
| `threads` | Worker-Threads, also gleichzeitig bediente Verbindungen | 8 |
| `max_body` | der größte Body einer Anfrage | 64 MiB |
| `idle_ms` | wie lange eine ruhende Verbindung offen bleibt | 30 s |
| `read_ms` | die längste Wartezeit auf die nächsten Bytes einer Anfrage | 30 s |
| `write_ms` | die längste Wartezeit beim Senden einer Antwort | 60 s |
| `max_requests` | Anfragen pro Verbindung | 1000 |

Ein langsamer Client hält einen Worker nur begrenzt auf:

* Der Kopf einer Anfrage muss innerhalb von `read_ms` vollständig sein.
* Ein Body bekommt zuerst noch einmal `read_ms`. Danach muss er im Schnitt `server::MIN_BODY_RATE` liefern, also
  1 KiB pro Sekunde.
* Über TLS kann ein Client Records ohne Daten senden. Das hilft ihm nicht: Das Lesen endet trotzdem nach dem
  Lese-Timeout des Streams.

### Über TLS ausliefern

`start_with` nimmt ein Argument mehr, eine Funktion, die jede neue Verbindung einpackt. Sie legt TLS oder einen
beliebigen anderen Stream unter den Server:

```rust
let wrap: netio::server::Wrap = Arc::new(move |tcp: TcpStream| {
    let s = tls::accept(Box::new(tcp), tls_cfg.clone()).ok()?;   // None: Verbindung verwerfen
    Some((Box::new(s) as Box<dyn Stream>, None))                 // der Stream, die Identität des Clients
});
let server = Server::start_with(&addr, ServerConfig::default(), handler, Some(wrap))?;
```

`tls_cfg` ist eine [TLS-Konfiguration für Server](#verbindungen-mit-tls-verschlüsseln). Der zweite Wert ist die
Identität, die der Client nachgewiesen hat, zum Beispiel mit einem Client-Zertifikat. Der Handler findet sie in
`Request::client_id`.

## HTTP-Anfragen senden

`netio::Client` sendet Anfragen, alle mit Timeouts und Größengrenzen:

```rust
use jflib::netio::{trust, Client, Headers, Url};

let client = Client::new().with_connector(trust::system_connector(Vec::new()));
let Some(url) = Url::parse("https://example.org/status") else { return };
match client.get(&url, &Headers::new()) {
    Ok(answer) => { /* answer.status, answer.body_bytes() */ }
    Err(e) => report(e),    // HttpError: die Adresse, das Netz, TLS, eine kaputte oder zu große Antwort
}
```

`Client::new()` allein spricht http. Der Connector bringt https dazu, hier mit den Zertifizierungsstellen, denen
das Betriebssystem vertraut. `trust::system_connector_h2` bietet auch HTTP/2 an, und `Client::quic` mit
`trust::system_quic` versucht zuerst HTTP/3. Beides gilt nur für `Client`: Eine `Session` (unten) spricht nur
HTTP/1.1, gib ihr also den Connector von oben.

> **Hinweis:** Diese Aufrufe blockieren. In einer App mit Fenster nimmst du `request_async` oder `download`, die
> im Pool für blockierende Arbeit laufen, oder einen eigenen [Thread](09-threads.md).

### Festlegen, was der Client tut

Komprimierte Antworten werden standardmäßig entpackt. Alles andere ist aus, bis du es einschaltest:

| Einstellung | Was sie tut |
|---|---|
| `with_redirects(n)` | folgt bis zu `n` Weiterleitungen, nie von https zu http. Zugangsdaten bleiben bei ihrer Herkunft. `fetch` verrät dir die letzte URL. |
| `with_cookies(jar)` | bewahrt Cookies in einem `netpkt::cookie::Jar` auf. Die Public Suffix List entscheidet, welche Domain eine Site setzen darf. |
| `with_pool(Pool::new())` | hält Verbindungen für die nächsten Anfragen offen (Keep-Alive) |
| `with_proxy(proxy)` | geht über einen HTTP-Proxy, für https mit CONNECT-Tunneln. `netio::proxy::Proxy::from_env()` liest den Proxy aus der Umgebung, samt NO_PROXY. |

Diese Felder enthalten die Grenzen:

| Feld | Bedeutung | Standard |
|---|---|---|
| `connect_ms` | die längste Wartezeit auf eine Verbindung | 5 s |
| `timeout_ms` | die längste Wartezeit beim Lesen oder Schreiben | 30 s |
| `deadline_ms` | eine Grenze für die ganze Anfrage | `0`, keine |
| `max_body` | die größte Antwort, nach dem Entpacken gezählt | 64 MiB |
| `decode` | bittet um gzip und br und entpackt sie. Auch zstd und deflate werden entpackt. | an |

### Viele Anfragen an einen Server senden

`client::Session` hält für alle ihre Anfragen eine Verbindung offen:

```rust
let mut session = client::Session::new(client, url);
let answer = session.request("GET", "/api/jobs", &Headers::new(), b"", 1 << 20)?;   // höchstens 1 MiB
```

### Einem Server mit eigener CA vertrauen

Das Zertifikat eines Firmen- oder Testservers stammt oft von einer eigenen CA (Zertifizierungsstelle). Mit
`with_connector(netio::trust::connector(..))` sagst du dem Client, wem er dann vertraut:

| `ServerTrust` | Bedeutung |
|---|---|
| `Ca(cert)` | nur den Zertifikaten dieser CA, zum Beispiel aus einer CA-Datei |
| `Pin(digest)` | der CA mit diesem Fingerabdruck |
| `Ask` | Vertrauen beim ersten Kontakt: Die Verbindung bricht mit `trust::UNTRUSTED` ab und gibt dir die CA, damit der Benutzer entscheiden kann |

`connector` bekommt das Vertrauen, ein Client-Zertifikat, falls der Server eines verlangt, und den Platz, an den
eine unbekannte CA gelegt wird.

## Verbindungen mit TLS verschlüsseln

`netio::tls` legt TLS 1.3 über einen beliebigen Stream, als Server oder als Client:

```rust
use jflib::netio::tls::{self, ClientConfig, Identity, ServerConfig, Trust};

// der Server: eine Zertifikatskette und ihr Schlüssel, wie eine CA sie ausgibt (PEM)
let identity = Identity::from_pem(&chain_pem, &key_pem)?;
let stream = tls::accept(Box::new(tcp), ServerConfig::new(identity))?;

// der Client: die Zertifizierungsstellen des Systems und der Name, den das Zertifikat tragen muss
let cfg = ClientConfig::new(Trust::System(Vec::new()), "example.org");
let stream = tls::connect(Box::new(tcp), cfg)?;
```

Eine `Identity` ist eine Zertifikatskette zusammen mit ihrem privaten Schlüssel.
`Identity::from_pem(chain, key)` nimmt Schlüssel in den Formaten PKCS #8, SEC 1 und PKCS #1.

### Einstellungen eines Servers

| `ServerConfig` | Bedeutung |
|---|---|
| `identities` | weitere Zertifikate. Der Server wählt nach dem Namen, den der Client verlangt (SNI). |
| `select` | eine Funktion von dir, die das Zertifikat wählt, etwa eines, das im laufenden Betrieb erneuert wurde |
| `client_auth` | verlangt auch vom Client ein Zertifikat (gegenseitige Anmeldung) |
| `alpn` | die Protokolle, die der Server spricht (ALPN), zum Beispiel `http/1.1` |
| `tickets` | [Sitzungen fortsetzen](#eine-sitzung-fortsetzen) |
| `early_data` | [Daten im ersten Paket](#eine-sitzung-fortsetzen) (0-RTT) |
| `ocsp` | [OCSP-Stapling](#nachweisen-dass-ein-zertifikat-nicht-widerrufen-ist) |

### Einstellungen eines Clients

| `ClientConfig` | Bedeutung |
|---|---|
| `trust` | welchen Servern vertraut wird, siehe unten |
| `identity` | das eigene Zertifikat des Clients |
| `alpn` | die angebotenen Protokolle, das bevorzugte zuerst |
| `sessions` | [Sitzungen fortsetzen](#eine-sitzung-fortsetzen) |
| `revocation` | [was eine angeheftete OCSP-Antwort entscheidet](#nachweisen-dass-ein-zertifikat-nicht-widerrufen-ist) |

| `Trust` | Wem vertraut wird |
|---|---|
| `Trust::System(extra)` | den Zertifizierungsstellen des Systems und denen in `extra` |
| `Trust::Anchors(cas)` | nur Zertifikaten dieser CAs |
| `Trust::Pinned(digests)` | genau diesen Zertifikaten, nach ihrem SHA-256 |
| `Trust::Dane(records)` | dem, was das DNS des Servers sagt, siehe [DANE](#antworten-mit-dnssec-prüfen) |

### Mit öffentlichen Servern verbinden

Mit `Trust::System(extra)` spricht ein Client TLS 1.3, oder TLS 1.2 mit ECDHE. Zuerst wird die Zertifikatskette
bis zu einer CA des Systems geprüft. Danach prüft netio das Zertifikat des Servers selbst noch einmal
(`x509::check_leaf`).

| System | Wer die Kette prüft |
|---|---|
| Windows | CryptoAPI, mit der angehefteten OCSP-Antwort |
| macOS, iOS | das Security-Framework, mit der angehefteten OCSP-Antwort |
| Linux | netio, gegen das CA-Bundle der Distribution oder `SSL_CERT_FILE` / `SSL_CERT_DIR` |

Die CAs in `extra`, etwa die einer Firma, werden nach den Regeln des Systems geprüft. Unter Linux zählen sie
dort, wo das Bundle keinen Weg liefert. Für `Client` erledigt `netio::trust::system_connector(extra)` das alles.

Eine Ablehnung nennt ihren Grund: abgelaufen, widerrufen, anderer Name oder unbekannte CA.
`netio::roots::verify_system` liefert ihn als `roots::Reason`.

### Eine Sitzung fortsetzen

Ein Client, der wiederkommt, kann sich die Zertifikate sparen. Der Server gibt dafür Sitzungstickets aus:

| Seite | Einstellung | Wie man sie teilt |
|---|---|---|
| Server | `ServerConfig::tickets` (`Arc<tls::Tickets>`) | eine für alle Verbindungen des Servers |
| Client | `ClientConfig::sessions` (`Arc<tls::Sessions>`) | die Ticketsammlung des Clients |

Bei 0-RTT sendet ein Client Daten schon mit seiner ersten Nachricht. Das geht nur, wenn der Server es mit
`ServerConfig::early_data` erlaubt. Der Client ruft `tls::connect_early` auf, der Server liest mit
`TlsStream::read_early`.

> **Achtung:** Ein Angreifer kann solche frühen Daten aufzeichnen und noch einmal senden. Nimm darin nur
> Anfragen an, die zweimal ausgeführt werden dürfen.

### Nachweisen, dass ein Zertifikat nicht widerrufen ist

Beim OCSP-Stapling schickt der Server mit dem Zertifikat eine signierte Auskunft seiner CA. Lege ein
`Arc<tls::Staples>` in `ServerConfig::ocsp` und halte es aktuell:

```rust
let staples = Arc::new(tls::Staples::new());
let next = netio::ocsp::refresh(&staples, &client, &chain, issuer)?;   // wann der nächste Aufruf fällig ist
```

Ein Client, der gegen CAs prüft, bittet um eine solche Antwort. `ClientConfig::revocation` legt fest, was er
damit macht:

| `Revocation` | Bedeutung |
|---|---|
| `Stapled` | der Standard: lehnt ein Zertifikat ab, das die Antwort widerrufen nennt |
| `Required` | lehnt auch ein Zertifikat ohne gute Antwort ab |
| `Off` | fragt nicht |

Ein Must-Staple-Zertifikat (RFC 7633) braucht immer eine Antwort.

### Eine eigene CA betreiben

`netio::x509` erstellt und prüft die Zertifikate einer privaten CA:

| Element | Zweck |
|---|---|
| `CertBuilder::sign_key` | erstellt und signiert ein Zertifikat, mit jeder Art von Schlüssel |
| `sign_ext` | dasselbe, ergänzt oder ersetzt dazu Erweiterungen, etwa Name Constraints oder die Zwecke einer CA |
| `x509::PrivateKey` | ein privater Schlüssel |
| `x509::CsrBuilder`, `Csr` | schreiben und lesen Zertifikatsanträge |
| `x509::ocsp` | prüft und erstellt OCSP-Antworten |

Die Prüfung einer Kette beachtet Name Constraints. Ein Wildcard-Zertifikat wird nach den Namen beurteilt, für
die es steht. Sie beachtet auch die Extended Key Usage jeder CA auf dem Weg. Eine CA für Client-Zertifikate
beglaubigt also keinen Server.

### Unterstützte Verfahren

| Zweck | Verfahren |
|---|---|
| Verschlüsselung | ChaCha20-Poly1305, AES-GCM |
| Schlüsselaustausch | X25519MLKEM768, X25519, P-256, P-384 |
| Zertifikate und Schlüssel | Ed25519, ECDSA, RSA |

## Zertifikate von Let's Encrypt holen

`netio::acme` holt Zertifikate von Let's Encrypt oder einer anderen CA, die ACME spricht (RFC 8555). Du weist
nach, dass der Name dir gehört, und die CA stellt das Zertifikat aus:

```rust
use jflib::netio::{acme::{self, Acme, Http01, Identifier, NewAccount, OrderOptions}, trust, Client};

let client = Client::new().with_connector(trust::system_connector(Vec::new()));
let ca = Acme::new(client, acme::LETS_ENCRYPT)?;
let account = ca.account(account_key, &NewAccount { terms_agreed: true, ..NewAccount::default() })?;
let mut solver = Http01::new();        // sein Handler muss schon auf Port 80 antworten
let names = [Identifier::parse("example.org")];
let issued = account.issue(&names, &cert_key, &mut solver, &OrderOptions::default())?;
let identity = issued.identity(&cert_key);     // für ServerConfig oder für dessen `select`
```

Der Kontoschlüssel und der Zertifikatsschlüssel sind beide ein `x509::PrivateKey`. Bewahre den Kontoschlüssel
auf (`PrivateKey::to_pkcs8`), er steht für dein Konto bei der CA.

> **Tipp:** Teste zuerst mit `acme::LETS_ENCRYPT_STAGING`. Die Rate Limits von Let's Encrypt sind streng.

### Nachweisen, dass ein Name dir gehört

Ein Solver zeigt der CA den Nachweis, den sie verlangt:

| Solver | Nachweis | Was zu tun ist |
|---|---|---|
| `acme::Http01` | http-01, eine Datei auf Port 80 | starte auf Port 80 einen Server mit `handler(site)`, der alle anderen Anfragen an `site` weitergibt |
| `acme::TlsAlpn01` | tls-alpn-01, ein Zertifikat auf Port 443 | rufe `setup(&mut tls_cfg)` für die Konfiguration deines Servers auf |
| dein eigener `Solver` | dns-01, ein TXT-Eintrag | setze den Eintrag bei deinem DNS-Anbieter, mit `dns01_name` und `dns01_value`. Wildcards brauchen diesen. |
| `Solvers` | mehrere davon | verbindet Solver, jeden für seine Art von Nachweis |

### Ein Zertifikat erneuern

`acme.renewal_info(&cert)` fragt die CA, wann du erneuern sollst (ARI). Gib bei der neuen Bestellung in
`OrderOptions::replaces` den Wert `acme::ari_id(&cert)` an, damit die CA die Erneuerung erkennt. Ein laufender
Server bekommt das neue Zertifikat über `select`.

## Namen mit DNS auflösen

`netio::dns` macht aus Namen Adressen und liest auch jede andere Art von Eintrag:

```rust
use jflib::{netio::dns, netpkt};

let addrs = dns::resolve("example.org", 443)?;                       // Socket-Adressen, fertig zum Verbinden
let mail = dns::lookup("example.org", netpkt::dns::TYPE_MX)?;        // die Mailserver
```

Unter Linux liest `resolve` die Hosts-Datei und `resolv.conf` und fragt die Nameserver über UDP und TCP. Die
anderen Systeme benutzen ihren eigenen Resolver.

`lookup(name, rtype)` nimmt die Art des Eintrags als Konstante `netpkt::dns::TYPE_*`: MX für Mailserver, TXT,
SRV, CAA, TLSA, HTTPS und andere. Zurück kommt ein `Lookup`:

| Feld | Bedeutung |
|---|---|
| `name` | der Name, zu dem die Einträge gehören |
| `aliases` | die Namen davor, wenn Aliase (CNAME) dorthin geführt haben |
| `records` | die Einträge |
| `ttl` | wie viele Sekunden die Antwort aufbewahrt werden darf |
| `security` | was [DNSSEC](#antworten-mit-dnssec-prüfen) sagt |

Für viele Abfragen nimmst du einen `dns::Resolver`. Er behält Antworten so lange, wie ihre TTL sagt. Auch „kein
solcher Eintrag“ wird aufbewahrt, so lange der SOA-Eintrag der Zone es vorgibt.

### Über eine verschlüsselte Verbindung fragen

DNS over TLS und DNS over HTTPS verbergen deine Fragen vor dem Netz. Trage die Server in `Config::secure` ein.
Die einfachen Nameserver werden dann nicht gefragt:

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

### Antworten mit DNSSEC prüfen

DNSSEC weist mit Signaturen nach, dass eine Antwort echt ist. Die Prüfung ist standardmäßig aus.
`Config::dnssec: Some(dns::Dnssec::root())` prüft jede Antwort bis zu den Schlüsseln der Root-Zone:

| Ergebnis | Bedeutung |
|---|---|
| `Secure` in `Lookup::security` | die Antwort ist signiert und stimmt |
| `Insecure` in `Lookup::security` | die Zone ist nicht signiert |
| ein Fehler mit `code == dns::BOGUS` | die Antwort ist gefälscht oder kaputt |

Ein Host kann sein Zertifikat in signierten DNS-Einträgen vom Typ TLSA bekannt geben. Das heißt DANE (RFC 7671).
`netio::dane::trust(&r, host, port)` macht daraus ein `Trust::Dane`, wenn die Einträge sicher sind. Sonst
liefert es das Vertrauen in die CAs des Systems:

```rust
let r = dns::Resolver::new(dns::Config { dnssec: Some(dns::Dnssec::root()), ..dns::Config::system() });
let trust = netio::dane::trust(&r, "www.example.org", 443)?;
let tcp = plat::net::TcpStream::connect(&r.resolve("www.example.org", 443)?[0], 5000)?;
let tls = netio::tls::connect(Box::new(tcp), netio::tls::ClientConfig::new(trust, "www.example.org"));
```

### Link-lokale Nameserver

Eine link-lokale IPv6-Adresse gilt nur an einer Netzwerkschnittstelle und braucht deshalb eine Zone. Eine Zeile
`nameserver fe80::1%eth0` in `resolv.conf` nennt die Schnittstelle beim Namen, `%2` gibt ihre Nummer an. JFLib
bewahrt die Zone in `SocketAddr::scope` auf. Daraus wird `sin6_scope_id` in der Socket-Adresse.

| Funktion | Was sie tut |
|---|---|
| `netio::dns::Config::system()` | liest die Nameserver dieses Computers. Unter Windows sind es die der Adapter, mit ihrem Scope (`plat::net::dns_servers`). |
| `plat::net::ip_scope_parse` | liest eine Adresse mit ihrer Zone |
| `if_index` | die Nummer einer Schnittstelle zu ihrem Namen. Linux liest `/sys/class/net/NAME/ifindex`. |
| `local_addrs` | die eigenen Adressen des Computers |
| `SocketAddr::parse`, `Display` | lesen und schreiben `[fe80::1%2]:53` |

## Dienste im lokalen Netz finden und anbieten

Drucker, Mediaplayer und viele andere Geräte machen sich im lokalen Netz selbst bekannt, ganz ohne Server.
`netio::mdns` findet sie und kündigt eigene Dienste an, mit Multicast DNS und DNS-SD (RFC 6762, 6763).

```rust
use netio::mdns;
for p in mdns::browse("_ipp._tcp", 1500)? {
    plat::write_stdout(format!("{} at {}:{}\n", p.instance, p.host, p.port).as_bytes());
}
```

Das fragt nach Druckern und wartet 1500 ms auf Antworten. Jedes Ergebnis hat den Host, den Port, die Adressen
und die TXT-Einträge, die Einzelheiten als Schlüssel und Wert enthalten.

| Funktion | Was sie tut |
|---|---|
| `mdns::browse` | listet die Instanzen einer Dienstart einmal auf |
| `mdns::Browser` | beobachtet eine Dienstart und meldet Instanzen, die kommen und gehen |
| `mdns::resolve` | findet die Adressen eines Namens unter `.local`. Unter Linux beantwortet auch `dns::resolve` Namen unter `.local` so. |
| `mdns::Responder` | kündigt eigene Dienste an |

### Einen Dienst ankündigen

```rust
let r = mdns::Responder::new()?;
let reg = r.register(&mdns::Service::new("Lab server", "_http._tcp", 8080).txt("path", Some(b"/")))?;
let name = reg.wait(5000)?;   // "Lab server._http._tcp.local", oder "Lab server (2)...", wenn der Name vergeben ist
```

Der Responder fragt zuerst, ob der Name frei ist. Hat ihn schon ein anderes Gerät, heißt der Dienst danach „Name
(2)“. Bewahre die zurückgegebene `Registration` auf. Wenn du sie freigibst, meldet sich der Dienst ab und
verschwindet aus den Listen der anderen.

> **Hinweis:** Das Manifest der App braucht `net.mdns query` zum Fragen und `net.mdns announce` für einen
> Responder.

Port 5353 wird mit dem Responder des Betriebssystems geteilt.

## E-Mails senden

`netio::smtp::send` übergibt eine Nachricht an einen Mailserver. Eine `Mail` hat einen Text und auf Wunsch eine
HTML-Fassung davon. Im Betreff sind alle Zeichen erlaubt (RFC 2047).

```rust
use jflib::netio::smtp::{self, Mail, Security, SmtpConfig};

let cfg = SmtpConfig {
    host: "mail.example.org".into(),
    port: 587,
    security: Security::StartTls,
    username: "ada".into(),
    password,
    helo: "tool.example.org".into(),       // unser eigener Name
    extra_cas: Vec::new(),                 // CAs, denen außer denen des Systems vertraut wird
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

| `Security` | Verbindung | Üblicher Port |
|---|---|---|
| `Security::StartTls` | beginnt unverschlüsselt und wechselt zu TLS (STARTTLS) | 587 |
| `Security::Tls` | von Anfang an TLS | 465 |
| `Security::None` | unverschlüsselt, zu jedem Server, zum Beispiel zu einem Relay im eigenen Netz | 25 |

Die Anmeldung benutzt AUTH PLAIN oder LOGIN, und nur über TLS. Ein Benutzername auf einer unverschlüsselten
Verbindung wird abgelehnt.

## Befehle auf einem anderen Rechner ausführen mit SSH

`netio::ssh::Client` meldet sich an einem Rechner an und führt dort Befehle aus:

```rust
use jflib::netio::ssh::{Client, HostKeyCheck};

let tcp = plat::net::TcpStream::connect(&addr, 5000)?;
let mut ssh = Client::connect(Box::new(tcp), HostKeyCheck::Pinned("SHA256:...".into()))?;
ssh.auth_key("admin", &key)?;                          // oder auth_password
let result = ssh.exec("uname -a", b"", 1 << 20)?;      // status, stdout, stderr
```

`HostKeyCheck` stellt sicher, dass du mit dem richtigen Rechner sprichst. `Pinned` nimmt den Fingerabdruck
seines Schlüssels, wie `ssh-keygen -l` ihn zeigt. `KnownHosts` liest eine known_hosts-Datei.

| Zweck | Verfahren |
|---|---|
| Schlüsselaustausch | mlkem768x25519-sha256, curve25519-sha256, beide mit dem strikten Schlüsselaustausch von OpenSSH |
| Host-Schlüssel | ssh-ed25519, ECDSA, RSA mit SHA-2 |
| Verschlüsselung | chacha20-poly1305, AES-GCM, AES-CTR |

SSH ohne Socket, für einen Simulator oder einen Test, steht unter
[SSH ohne Sockets betreiben](#ssh-ohne-sockets-betreiben).

## Daten auf der Platte speichern

Zwei Crates bewahren Daten sicher auf: `datastore` ist eine kleine Datenbank, `cas` ein Speicher für Backups.

### Datensätze in einer Datenbank halten

Ein `datastore::Store` enthält Sammlungen von JSON-Datensätzen in einem Ordner. Er übersteht einen Absturz oder
einen Stromausfall: Ein Write-Ahead-Log sorgt dafür, dass eine bestätigte Änderung nie verloren geht.

```rust
use jflib::formats::json::Value;
use jflib::datastore::{Store, StoreError};

let store = Store::open("data://db")?;                      // immer nur ein Prozess
store.put("users", "ada", Value::object([("name", Value::string("Ada"))]))?;
store.write(|view, tx| {                                    // eine Transaktion: alle Änderungen oder keine
    if !view.contains("users", "bob")? {
        tx.put("users", "bob", Value::object([("name", Value::string("Bob"))]));
    }
    Ok::<(), StoreError>(())
})?;
```

Die Datensätze liegen in einer Seitendatei, die größer als der Speicher sein darf. Beim Öffnen wird nicht jeder
Datensatz gelesen. Für Protokolle, die nur wachsen, gibt es `Journal`.

Ein Index findet Datensätze über ein Feld, statt alle anzusehen. Er wird mit den Datensätzen gespeichert:

```rust
store.add_index("users", "email", Index::field("email").unique())?;
let ada = store.find_one("users", "email", &Key::from("ada@example.org"))?;
```

| Funktion | Was sie tut |
|---|---|
| `add_index` mit `Index::field` | ein Index über ein Feld |
| `add_index` mit `Index::by` | ein Index über Schlüssel, die eine Funktion von dir berechnet |
| `unique()` | lehnt eine Änderung, durch die zwei Datensätze denselben Schlüssel hätten, mit `StoreError::Conflict` ab |
| `find`, `find_one`, `range` | lesen über einen Index |

`Store::open_encrypted` und `Journal::open_encrypted` verschlüsseln die Dateien mit einem Schlüssel von 32
Bytes. Den nimmst du zum Beispiel aus `plat::secret::secret_get`
([Kapitel 20](20-secrets.md)). `rekey` verschlüsselt einen Speicher, wechselt den
Schlüssel oder entschlüsselt ihn.

### Backups in einem Repository aufbewahren

Ein `cas::Repo` zerlegt Dateien in Stücke (Chunks) und speichert jedes Stück nur einmal, egal in wie vielen
Backups es vorkommt. Alle Daten sind verschlüsselt. Ein Snapshot beschreibt ein Backup und ist signiert.

```rust
use jflib::cas::{Repo, Unlock};

let repo = Repo::open("D:/Backups/repo", Unlock::Passphrase(passphrase))?;
let newest = repo.snapshot_ids().pop();
```

Nur vertrauenswürdige Schlüssel speichern und laden Snapshots. Du nennst sie mit `CreateOptions::signer` oder
`trust_signer`. Jeder andere Schlüssel bekommt `CasError::UntrustedSigner`.

> **Hinweis:** Der Schlüssel des Repositorys schützt die Liste der vertrauenswürdigen Schlüssel. Sie hält also
> niemanden auf, der das Repository öffnen kann.

Ein Repository liegt in einem Ordner (`cas::Folder`, `Repo::open(path, ..)`) oder über `Repo::create_in` und
`open_in` in einem beliebigen anderen `cas::Store`. Ein `Store` bewahrt Objekte nach Art und Namen auf, so wie
S3, SFTP oder WebDAV. Ein eigener Store muss drei Forderungen erfüllen:

* Ein Schreibvorgang ist atomar und dauerhaft.
* Chunks lassen sich in Teilbereichen lesen.
* `Store::lock` lässt immer nur einen Besitzer hinein.

## Daten hashen, signieren und verschlüsseln

Die Crate `crypto` hat die üblichen Bausteine. Dieses Beispiel verschlüsselt einen Text so, dass ihn niemand
lesen oder ändern kann:

```rust
use jflib::{crypto, plat};

let key: [u8; 32] = plat::random_bytes();
let nonce: [u8; 24] = plat::random_bytes();      // 24 Bytes: zufällige Nonces sind hier sicher
let sealed = crypto::aead::x_seal(&key, &nonce, b"header", b"the secret");
let opened = crypto::aead::x_open(&key, &nonce, b"header", &sealed);   // None, wenn etwas verändert wurde
```

| Zweck | Was es gibt |
|---|---|
| Hashes | SHA-2 samt SHA-384, SHA-3, BLAKE2b, BLAKE3 |
| Prüfcodes (MAC), Schlüsselableitung (KDF) | HMAC, HKDF, Argon2id für Passwörter |
| Verschlüsselung (AEAD) | ChaCha20-Poly1305, XChaCha, AES-GCM |
| Schlüsselaustausch | X25519, P-256, P-384, ML-KEM |
| Signaturen | Ed25519, RSA (PKCS#1 v1.5, PSS) und ECDSA P-256 / P-384, Signieren und Prüfen |

### Woher die Zufallsbytes kommen

`crypto` erzeugt nie selbst Zufall, du übergibst ihn. Unter Windows, Linux, macOS, iOS und Android liefert ihn
`plat::random_bytes`. Im Browser hat `plat` keinen Generator des Systems. Eine Webseite nimmt
`crypto.getRandomValues`.

### Alte Verfahren für alte Protokolle

Manche Protokolle sind mit Verfahren festgelegt, die heute zu schwach sind. Für SHA-1 und MD5 lassen sich
Kollisionen finden, neue Entwürfe nehmen deshalb SHA-256.

| Funktion | Was es ist | Für |
|---|---|---|
| `sha1`, `Sha1`, `hmac_sha1` | SHA-1 | WPA2 und WPA3 |
| `pbkdf2::<H>`, `pbkdf2_sha1` | PBKDF2 über einen beliebigen Hash oder SHA-1 | WPA2 und WPA3 |
| `aes_wrap`, `aes_unwrap` | der AES Key Wrap (RFC 3394). `aes_unwrap` prüft den Integritätswert. | WPA2 und WPA3 |
| `cmac_aes` | AES-CMAC (RFC 4493) | WPA2 und WPA3 |
| `md5`, `Md5`, `md5_parts`, `hmac_md5` | MD5 und HMAC-MD5 (RFC 1321, 2104) | RADIUS |

## Daten komprimieren

Die Crate `compress` packt und entpackt die üblichen Formate. Jedes hat ein Paar von Funktionen:

```rust
let packed = compress::zstd::compress(&data, 3);
let back = compress::zstd::decompress(&packed, 64 << 20);     // höchstens 64 MiB, None bei Schäden
```

`decompress` bekommt immer das größte Ergebnis, das du annimmst (`max_out`). So kann eine kleine Datei nicht den
Speicher füllen.

| Format | Funktionen | Stufen |
|---|---|---|
| gzip, zlib, DEFLATE | `compress::gzip::compress(data, level)`, `decompress(data, max_out)` | 0 bis 9 |
| Brotli, das `br` von HTTP | `compress::brotli::compress(data, level)` | 0 bis 11. `LEVEL_DEFAULT` ist 5 und passt für die Antworten eines Webservers, 11 für Dateien, die nur einmal komprimiert werden. |
| LZ4 | `lz4::compress`, `lz4::compress_hc` für kleinere Blöcke | nur `compress_hc` |
| zstd | `compress::zstd::compress(data, level)` | 1 bis 19, Single-Segment-Frames mit Prüfsummen |

Die Crate berechnet auch CRC-32, Adler-32 und xxHash. `Codec` wählt LZ4 oder zstd nach dem Namen.

### Viele kleine Datensätze

Einzeln lassen sich kleine Datensätze schlecht komprimieren. Ein Wörterbuch enthält, was sie gemeinsam haben, im
Format von `zstd --train`:

```rust
let dict = zstd::Dictionary::train(&samples, 16 << 10);       // höchstens 16 KiB
```

`compress_with_dict` benutzt es.

### Daten in Stücken

`compress::stream` ist für Dateien, die größer als der Speicher sind, und für laufende Daten.
`gzip::Decoder::new().decode(input, out)` nimmt die Eingabe, wie sie kommt, und schreibt höchstens `out`. An
Speicher braucht es nur ein Fenster in der Größe, die das Format vorsieht.

| Element | Zweck |
|---|---|
| `gzip::Decoder` | entpackt in Stücken, die anderen Formate haben auch einen |
| `gzip::Encoder`, `zstd::Encoder` | packen in Stücken. `Flush::Sync` gibt alles bisherige heraus, für laufende Daten. |
| `stream::decode_all(dec, read, write, limit)` | schickt eine ganze Datei durch einen Decoder |

## JSON, XML und Zeichenkodierungen lesen und schreiben

Die Crate `formats` ist für Datenformate als Text da und hängt von nichts anderem ab. Mit `record!` beschreibst
du deine Daten als Struct und bekommst das JSON dazu:

```rust
use jflib::formats::{json, record, wire_enum};
use jflib::formats::jmap::Json;

wire_enum! { pub enum Kind { File = "file", Folder = "folder" } }
record! { pub struct Entry { pub name: String, pub kind: Kind, pub size: u64 } }

let v = json::parse(br#"{"name": "notes.txt", "kind": "file", "size": 1234}"#)?;
let e = Entry::from_json(&v).unwrap_or_default();
let text = json::stringify(&e.to_json())?;           // {"name":"notes.txt","kind":"file","size":1234}
```

`record!` gibt dem Struct `to_json` und `from_json`. `wire_enum!` erzeugt ein Enum, das als Text übertragen
wird. Beide gehören zu `formats::jmap`. Ein fehlendes oder falsch typisiertes Feld bekommt seinen Standardwert,
ein unbekanntes wird ignoriert. So lesen alte und neue Programme die Daten voneinander.

| Modul | Was es tut |
|---|---|
| `formats::json` | striktes JSON mit Grenzen. Eine Zahl bleibt genau so erhalten, wie sie geschrieben war. |
| `formats::jmap` | typisierte Datensätze, wie oben |
| `formats::xml` | XML, siehe unten |
| `formats::encoding` | Zeichenkodierungen, siehe unten |

`json::parse_with_limits` setzt eigene Grenzen. `json::stringify_pretty(&v, limits, 2)` schreibt eingerücktes
JSON, für Dateien, die Menschen lesen und vergleichen (die `.jfnet` von JFNetworker).

### XML

| Leser | Wofür |
|---|---|
| `Reader` | striktes XML Stück für Stück, mit Namensräumen und Byte-Positionen |
| `Lenient` | Dateien aus Editoren: verzeiht Fehler |
| `parse` | ein kleiner Baum mit Grenzen. Lehnt DTD, Kommentare und gemischten Inhalt ab. |

### Zeichenkodierungen

`formats::encoding` liest und schreibt striktes UTF-8 und UTF-16 und unterscheidet sie an der Byte Order Mark.
Es kennt auch jede Kodierung des WHATWG Encoding Standard und behandelt sie wie die Browser.

| Element | Was es abdeckt |
|---|---|
| `Charset` | die Ein-Byte-Zeichensätze des Webs und von DOS-Dateien |
| `MultiByte` | Shift_JIS, EUC-JP, ISO-2022-JP, GBK, gb18030, Big5 und EUC-KR, mit `encode` und `encode_html` |
| `label("iso-8859-2")` | findet eine Kodierung über ihr Label, wie der Standard Labels liest |
| `from_code_page(932)` | findet eine Kodierung über die Nummer ihrer Windows-Codepage |
| `decode_label` | dekodiert Bytes nach einem Label |
| `Decoder` | dekodiert Eingaben in Stücken |

Die alten Pfade `agent_core::json`, `agent_core::jmap`, `base::xml` und `base::encoding` führen zu denselben
Modulen.

## Ordner überwachen, Programme starten, lokale Sockets nutzen

Server und Agenten arbeiten oft eng mit dem System zusammen. Die Crate `plat` hat, was sie dafür brauchen.

### Änderungen in Ordnern beobachten

`plat::watch::Watcher` meldet, was sich unter einigen Ordnern ändert, samt allen Unterordnern:

```rust
let w = plat::watch::Watcher::new(&roots)?;
loop {
    let changes = w.take(1000);                  // wartet bis zu 1000 ms
    if changes.overflow { rescan(); }            // Ereignisse gingen verloren: den ganzen Ordner neu ansehen
    for path in &changes.paths { sync(path); }   // dieser Pfad hat sich geändert
}
```

Jede Änderung nach der Rückkehr von `new` wird erkannt. Ein Ordner, der gelöscht oder verschoben wird, wird jede
Sekunde neu versucht. Bis er wieder da ist, ist `watching()` false, und jedes `take` meldet nach seiner
Wartezeit `overflow`. Ein Programm, das bei `overflow` alles neu einliest, arbeitet so lange mit regelmäßigem
Nachsehen weiter. Unter Linux gilt das auch für einen Ordner, der noch nicht überwacht oder gelesen werden
konnte.

| System | Wie es gemacht wird |
|---|---|
| Windows | ReadDirectoryChangesW |
| Linux | inotify |
| Android | inotify, in den Ordnern der App (`/data`, `/documents` ...) |
| macOS | FSEvents |
| iOS | nicht verfügbar |

### Ein anderes Programm starten

```rust
let mut child = plat::process::Command { program: "git", args: &["status"], cwd: None, env: &[] }.spawn()?;
```

| Feld | Bedeutung |
|---|---|
| `program` | ein Pfad oder ein Name, der in PATH gesucht wird. Eine Shell ist nicht beteiligt. |
| `args` | die Argumente |
| `cwd` | der Arbeitsordner, `None` für den aktuellen |
| `env` | Änderungen an der Umgebung. `None` als Wert entfernt eine Variable. |

Das `Child` hat Pipes für Ein- und Ausgabe. `Child::id()` liefert seine Prozess-ID.

> **Achtung:** Wenn du das `Child` freigibst, enden der Prozess und alles, was er gestartet hat.

### Prüfen, ob ein Prozess läuft

`plat::process_alive(pid)` sagt, ob ein Prozess mit dieser ID läuft, zum Beispiel der Besitzer einer Sperrdatei
oder ein früher gestarteter Helfer. Auch ein Prozess eines anderen Benutzers zählt. Es funktioniert auf jedem
Zielsystem, im Browser ist es immer false. `plat::process_id()` ist die ID deines eigenen Prozesses.

IDs werden wieder vergeben, wenn ein Prozess beendet ist. Wo das eine Rolle spielt, sollte eine Sperrdatei mehr
als die ID enthalten.

### Mit einem Programm auf demselben Rechner sprechen

Ein Unix Domain Socket ist eine Verbindung über eine Datei statt über einen Port.
`plat::net::UnixListener::bind(path)` wartet auf Verbindungen, `connect_unix(path, ms)` stellt eine her, und der
Stream hat dieselben Aufrufe wie `TcpStream`. Das geht unter Linux, macOS und Windows 10 ab Version 1803.

`bind` entfernt eine alte Socket-Datei nur, wenn niemand mehr daran wartet. Eine Datei, ein Ordner oder ein
benutzter Socket bleibt, und `bind` schlägt fehl. Ein freigegebener Listener entfernt seine Socket-Datei, aber
keine neue, die ein anderes Programm inzwischen dort angelegt hat.

## Zufallszahlen, Messwerte, Caches und Muster

Die Crate `base` hat kleine Werkzeuge, die Server und Simulatoren brauchen. Sie rechnen auf jedem Zielsystem
gleich.

### Zufallszahlen, die sich wiederholen

`Pcg32` liefert zum selben Startwert (Seed) dieselben Zahlen. So lässt sich ein Test oder eine Simulation
wiederholen:

```rust
let mut rng = base::rng::Pcg32::new(seed, 0);        // ein Seed und ein Stream
let mut one = base::rng::Pcg32::derive(seed, id);    // ein Generator für eines von vielen Objekten
```

Es ist das Referenz-PCG32. Für Schlüssel und Nonces nimmst du `plat::random_bytes`, siehe
[Daten hashen, signieren und verschlüsseln](#daten-hashen-signieren-und-verschlüsseln).

### Antwortzeiten messen

`base::metrics` misst, ohne die einzelnen Werte aufzubewahren:

| Typ | Was er misst |
|---|---|
| `Counter` | eine Zahl, die nur wächst |
| `Gauge` | einen Wert, der steigt und fällt, und sein Maximum |
| `Hist` | eine Verteilung: `quantile(per_mille)`, `p50`, `p95`, `p99`, `merge` |
| `Window` | dasselbe über den letzten Zeitabschnitt |

```rust
let mut w = Window::new(300, 1_000_000_000);         // fünf Minuten: 300 Slots von 1 s, in Nanosekunden
w.record(now, took);
let slow = w.p99(now);                               // über alles, was noch im Fenster ist
```

`per_slot` liefert die Werte für ein Diagramm. `Window::hist_between(from, to)` fasst die Slots eines Zeitraums
zu einem `Hist` zusammen. Eine Zeitreihe nimmt daraus einen Punkt pro Intervall, so wie `jfn_sim::series` von
JFNetworker.

Wie genau ist das? Unter 32 ist `Hist` exakt. Darüber hat es 32 Stufen je Zweierpotenz, ein Quantil weicht also
höchstens 1,6 % ab. Gerechnet wird nur mit ganzen Zahlen. Ein Fenster legt seine Slots erst beim ersten Wert an,
ein unbenutztes belegt also keinen Speicher. `Window::bytes()` sagt, wie viel es belegt. JFNetworker rechnet das
in das Speicherbudget seiner Keyframes ein.

### Schlüssel auf mehrere Server verteilen

`base::hashring` entscheidet, welcher Server welchen Schlüssel aufbewahrt (Consistent Hashing). Kommt ein Server
dazu oder fällt einer weg, ziehen nur die Schlüssel seines eigenen Teils um:

| Funktion | Was sie tut |
|---|---|
| `Ring::add(member, key, vnodes)` | setzt ein Mitglied auf den Ring, mit `vnodes` Tokens aus seinem Schlüssel. Alle Geräte, die die Mitglieder kennen, bauen denselben Ring. |
| `owner(hash64(key))` | das Mitglied zu einem Schlüssel: das mit dem ersten Token ab dem Hash |
| `preference(h, n)` | die nächsten `n` verschiedenen Mitglieder, für Kopien des Schlüssels |
| `preference_by` | dasselbe, überspringt aber Mitglieder, die ausgefallen sind oder geleert werden |
| `shares()` | welchen Anteil am Ring jedes Mitglied hat |

### Die zuletzt benutzten Einträge behalten

`base::lru::Lru` ist eine Map mit einer Grenze für die Zahl der Einträge und für ihr Gewicht in Bytes. Sie
vergisst die Einträge, die am längsten nicht benutzt wurden. `insert` gibt zurück, was weichen musste. `get`
zählt als Benutzung, `peek` nicht. Sie benutzt nur geordnete Maps, ihr Verhalten ist also wiederholbar.

### Dateinamen und Text vergleichen

`base::pattern` hat die Muster von Shells und von grep:

| Funktion | Was sie tut |
|---|---|
| `glob(pat, name)` | vergleicht einen Dateinamen, mit `*`, `?`, `[a-z]`, `[!x]`, `[[:digit:]]` und `\x`. Es gelten die Regeln von fnmatch ohne Flags. |
| `has_glob(word)` | sagt, ob ein Wort einen Platzhalter enthält |
| `Regex::new(pat, syntax, icase)` | übersetzt einen regulären Ausdruck in POSIX-Schreibweise, `Syntax::Basic` oder `Syntax::Extended` |
| `find`, `find_at` | der am weitesten links stehende und längste Treffer, als Byte-Positionen |

`glob` kennt keine Ordner. Vergleiche einen Pfad Teil für Teil und blende versteckte Dateien (mit Punkt am
Anfang) selbst aus.

Ein `Regex` kennt Klassen, Anker, `* + ? {m,n}`, Gruppen, Alternativen und die GNU-Zeichen `\w \s \< \> \b`.
Rückverweise hat er nicht. Er läuft in einer Pike-VM. Deshalb braucht selbst `(a|a)*b` bei einem langen Text nur
lineare Zeit, nicht exponentielle. Ein abgelehntes Muster nennt den Grund in den Worten von GNU grep
(`ReErr::text()`). Die Shell von JFNetworker benutzt dieses Modul, und die Gruppe `pattern` von `apps/coretest`
testet es.

## Pakete bauen und lesen

Die Crate `netpkt` macht aus Bytes Pakete und aus Paketen Bytes. Sie öffnet keine Sockets und liest keine Uhr,
liefert also immer dasselbe Ergebnis. Sie entstand für den Simulator von JFNetworker und passt ebenso gut für
Paketwerkzeuge und Tests.

Ein Paket entsteht von innen nach außen. `Pkt` enthält die Nutzdaten mit freiem Platz davor, und jeder Header
kommt in diesen Platz:

```rust
let mut p = Pkt::new(netpkt::pkt::HEADROOM, b"payload");
UdpHdr::new(40000, 53).push_v4(&mut p, src, dst);
Ipv4Hdr::new(src, dst, ipv4::PROTO_UDP, 64).push_onto(&mut p);
EthHdr { dst: gw_mac, src: my_mac, ethertype: eth::ET_IPV4 }.push_onto(&mut p);
let frame = p.into_vec();
```

Die meisten Protokolle bringen zwei Arten von Typen mit:

| Art | Beispiele | Was sie tut |
|---|---|---|
| View | `EthView`, `Ipv4View`, `TcpView` | prüft die Längen einmal und liest dann Felder, ohne zu kopieren |
| Record | `Ipv4Hdr::push_onto`, `TcpHdr::push_v4` | schreibt einen Header vor die Nutzdaten, mit `Pkt::push` |

### Adressen, Prüfsummen und Grundprotokolle

| Element | Was es ist |
|---|---|
| `Mac`, `Ipv4`, `Ipv6` | Adressen, IPv6 in der Textform von RFC 5952 |
| `Prefix4`, `Prefix6` | Netze |
| `checksum::sum`, `finish`, `verify` | die Internet-Prüfsumme, auch mit den Pseudo-Headern von UDP und TCP |
| `update16` | passt eine Prüfsumme an, nachdem sich ein Feld von 16 Bit geändert hat |
| `checksum::update(ck, old, new)` | dasselbe nach der Änderung beliebig vieler Bytes (RFC 1624) |
| `crc32` | die Prüfsumme eines Ethernet-Frames |
| `Reassembly` | setzt IPv4-Fragmente wieder zusammen |

Dazu kommen 802.1Q-Tags, ARP, IPv4-Fragmentierung und ICMP-Fehler mit dem Paket, das sie zitieren.

### Adressen übersetzen (NAT)

Ein Router mit NAT ersetzt Adressen und Ports in durchlaufenden Paketen. `nat::rewrite` macht das direkt im
Paket und passt jede betroffene Prüfsumme an:

```rust
nat::rewrite(pkt, Side::Src, addr, Some(port));      // Side::Dst für den Rückweg
```

| Funktion | Was sie tut |
|---|---|
| `nat::rewrite` | ändert die Quell- oder Zieladresse, und den Port, wenn du einen angibst |
| `nat::rewrite_quoted` | macht dasselbe mit dem Paket, das ein ICMP-Fehler zitiert, und mit der Prüfsumme des Fehlers selbst (RFC 5508) |
| `nat::Flow::of` | liest, worauf Übersetzung und Filter schauen: Adressen, Ports oder die ICMP-Kennung, Typ und Code, TCP-Flags, Lage des Fragments |
| `Flow::quoted` | liest dasselbe aus einem zitierten Paket |

Was sich ändert, hängt vom Paket ab:

* Die Prüfsummen des IPv4-Headers, von TCP und von UDP ziehen mit, samt Pseudo-Header. Eine UDP-Prüfsumme von 0
  bleibt 0.
* Eine ICMP-Abfrage hat keinen Port. Stattdessen ändert sich ihre Kennung.
* In einem späteren Fragment ändert sich nur die Adresse, denn die Ports stehen im ersten.

### HTTP aus Stücken lesen

`http::Parser` liest HTTP/1.1 aus Stücken beliebiger Größe. Es gelten die Regeln von `netio::http`.

| Funktion | Was sie tut |
|---|---|
| `push` | nimmt Bytes entgegen und liefert das nächste Ereignis |
| `poll` | liefert die Ereignisse danach, bei Pipelining eine Nachricht nach der anderen |
| `finish` | sagt dem Parser, dass der Strom zu Ende ist |
| `http::encode_request`, `encode_response`, `encode_chunked` | schreiben Nachrichten |

Das Ereignis `More` verlangt weitere Bytes. Eine Nachricht kommt dann als ein `Head`, beliebig viele `Data` und
ein `End` an.

## Pakete in einem Inspektor anzeigen

`decode` zerlegt einen Frame so, wie es Mitschnittprogramme tun. Du brauchst es für eine Paketliste, eine
Detailansicht oder einen Filter:

```rust
let (proto, line) = decode::info(&frame);        // das oberste Protokoll und eine Zeile Zusammenfassung
for layer in decode::layers(&frame) { /* layer.title, layer.fields, layer.problems */ }
```

| Funktion | Was sie liefert |
|---|---|
| `decode::info` | eine Zeile über einen Frame |
| `decode::layers(frame)` | jede Schicht mit ihren Feldern, deren Lage in den Bytes und den gefundenen Problemen |
| `decode::proto_mask` | Bits für einen Filter, etwa `decode::P_BGP` |
| `decode::ip_mask`, `decode::stack_ip` | dasselbe für Pakete ohne Link-Header, wie auf seriellen Leitungen |
| `pcapng::Writer`, `pcapng::read` | schreiben und lesen Mitschnittdateien für Wireshark |

### Woran Protokolle erkannt werden

| Protokoll | Erkannt an | Filterbit | Beispiel für eine Zusammenfassung |
|---|---|---|---|
| DHCP | Ports 67 und 68 | `P_DHCP` | „DHCP Discover - Transaction ID 0x3d1d“ |
| DNS | Port 53 | `P_DNS` | „Standard query response 0x1234 A www.lab CNAME web.lab A 10.0.2.20“ |
| STP, RSTP | LLC-Header | `P_STP` | „RST. Root = 4096/0/02:4a:00:00:01:00  Cost = 0  Port = 0x8001“ |
| RIP | Port 520 | `P_RIP` | „RIPv2 Response, 3 routes“, „RIPv1 Request for the whole table“ |
| ICMPv6 | IPv6-Header | `P_ICMPV6` | „Neighbor Advertisement 2001:db8::5 (sol, ovr) is at 02:4a:00:00:01:01“ |
| OSPF | IP-Protokoll 89 | `P_OSPF` | „Hello Packet, DR 10.0.0.2, BDR 10.0.0.1, 3 neighbors“, „LS Update, 2 LSAs“ |
| EAPOL | Ethertype 0x888E | `P_EAPOL` | „Key (Message 2 of 4)“ |
| BGP | Port 179 | `P_BGP` | „OPEN Message, AS 65001, hold time 180, ID 1.1.1.1, KEEPALIVE Message“ |
| TFTP | Port 69, oder die Form zwischen zwei Ports über 1023 | `P_TFTP` | „Data Packet, Block: 3 (last)“ |
| FTP | Port 21, Daten auf Port 20 | `P_FTP` | „Request: USER anna“ |
| SMTP | Ports 25 und 587 | `P_MAIL` | „C: EHLO pc1“, „C: DATA fragment, 345 bytes“ |
| POP3 | Port 110 | `P_MAIL` | „S: +OK 2 messages“ |
| IMAP | Port 143 | `P_MAIL` | |
| SNMP | Ports 161 und 162 | `P_SNMP` | „GetRequest 4660: SNMPv2-MIB::sysName.0“ |
| Telnet | Port 23 | `P_TELNET` | |
| RADIUS | Ports 1812, 1813, 1645, 1646 | `P_RADIUS` | |

Auch NTP und syslog werden zerlegt. Das Protokoll selbst kommt als `Proto` zurück, zum Beispiel `Proto::Ftp`,
`Proto::FtpData`, `Proto::Smtp` oder `Proto::Pop3`.

### Was die Detailansicht zeigt

Jedes Protokoll zeigt alle seine Felder. Diese zeigen außerdem Probleme oder haben eine Besonderheit:

| Protokoll | Was du siehst |
|---|---|
| RIP | Ein Feld je Eintrag. Probleme: ein Feld der Version 1, das null sein muss, Metriken außerhalb von 1 bis 16, Masken mit Lücken, Bytes nach dem letzten Eintrag. |
| OSPF | Jede LSA mit ihren Bytes. Probleme: eine falsche Prüfsumme des Pakets oder einer LSA, eine andere Version, Längen, die nicht aufgehen. |
| EAPOL | Den Titel „802.1X Authentication, EAPOL-Key (Message 3 of 4)“, die Bits von Key Information mit Namen, das RSN-Element und die KDEs unverschlüsselter Schlüsseldaten. |
| BGP | Jede Capability, jedes Attribut, jede zurückgezogene Route und jedes Präfix. Ein Problem ist, was ein Empfänger mit einer NOTIFICATION beantworten würde. Der Rest einer Nachricht aus einem früheren Segment wird als solcher gezeigt. |
| FTP, POP3 | Jede Zeile mit ihrem Befehl, Code oder Status. |
| SMTP | Jede Zeile mit Befehl, Code und erweitertem Code, und die Zeilen einer Nachricht nach DATA. |
| IMAP | Jede Zeile mit Tag, Befehl oder Status und Antwortcode. |
| SNMP | Die Namen der Objekte. Ein BER-Fehler ist ein Problem an seiner Stelle. |
| SNMPv3 | msgFlags, den Benutzer und die Scoped PDU, oder „verschlüsselt“. |
| RADIUS | Jedes Attribut. Ein verborgenes Passwort bleibt verborgen, und EAP ist eine Zeile. |
| EAP | Eine eigene Schicht unter EAPOL. |
| SSH | Die Kennungszeile und Pakete im Klartext, danach „verschlüsselt“. |

## DHCP, DNS, NTP und syslog lesen und schreiben

### DHCP

`dhcp` liest und schreibt die Nachrichten, mit denen ein Gerät seine Adresse bekommt (RFC 2131, 2132):

```rust
let mut m = Dhcp::new(dhcp::OP_REQUEST, xid, mac);
m.set(Opt::MsgType(MsgType::Discover));
m.set(Opt::Params(vec![1, 3, 6, 15]));
let payload = m.to_bytes(dhcp::BOOTP_MIN);
```

| Element | Was es tut |
|---|---|
| `Dhcp` | eine Nachricht mit typisierten Optionen, die ihre Reihenfolge behalten |
| `DhcpView` | liest eine Nachricht aus Bytes |
| `Opt::RelayInfo` | die Option, die ein Relay ergänzt (RFC 3046) |
| `to_bytes(dhcp::BOOTP_MIN)` | schreibt die Nachricht und füllt sie auf die üblichen 300 Bytes auf |

Eine Option, die für ein Feld zu lang ist, wird beim Schreiben geteilt und beim Lesen zusammengefügt (RFC 3396).

### DNS

```rust
let q = dns::Message::query(id, "www.lab", dns::TYPE_A, true).to_bytes();
let answer = dns::Message::parse(&reply)?;          // answers, authority, additional
```

Eine `Message` (RFC 1035) hat einen Header, Fragen und Einträge: A, AAAA, NS, CNAME, PTR, MX, SOA, TXT und
andere. Namen werden beim Schreiben komprimiert und beim Lesen aufgelöst. Eine Schleife darin wird abgelehnt.

| Funktion | Was sie tut |
|---|---|
| `to_bytes_max(512)` | schreibt höchstens 512 Bytes. Sie lässt ganze Einträge weg und setzt dann das Flag TC (abgeschnitten). |
| `reverse_v4` | der Name für eine Rückwärtssuche |
| `is_subdomain` | ob ein Name in einer Zone liegt |

Um einen echten Nameserver zu fragen, nimmst du [`netio::dns`](#namen-mit-dns-auflösen).

### NTP und syslog

| Modul | Was es hat |
|---|---|
| `ntp` | den Header von 48 Bytes, Zeitstempel (`Ts`), die ganze Nanosekunden behalten, und `offset_delay` für den Fehler der Uhr |
| `syslog` | `pri` für die Priorität, die Nachrichtenformen von BSD und IOS, und `parse` |

## IPv6-Pakete lesen und schreiben

`ipv6` ist für Pakete da, `icmpv6` für die Nachrichten, die ein IPv6-Netz am Laufen halten. Dieses Beispiel
fragt nach der MAC-Adresse eines Nachbarn und teilt ein großes Paket:

```rust
let group = target.solicited_node();
let msg = Nd::ns(target, Some(my_mac)).encode(src, group);      // mit der Prüfsumme
let pkt = Ipv6Hdr::new(src, group, ipv6::NH_ICMPV6, 255).packet(&msg);
let nd = Nd::parse(&Icmp6View::parse(body)?).ok()?;            // danach nd.check_ip(src, dst, hops)
let parts = ipv6::fragment(&big, 1280, id)?;                    // 1280 Bytes, dann der Rest
```

### Pakete, Erweiterungsheader und Fragmente

| Element | Was es tut |
|---|---|
| `Ipv6View` | liest ein Paket |
| `ext_headers` | listet seine Erweiterungsheader auf |
| `upper_layer` | findet den Header, der die Nutzdaten trägt |
| `Ipv6Hdr::packet`, `push_onto` | schreiben den festen Header |
| `fragment(packet, mtu, id)` | teilt ein Paket wie ein Absender, in Vielfachen von 8 Bytes (RFC 8200 4.5) |
| `frag` | liest einen Fragment-Header |
| `Reassembly6::add` | fügt Fragmente zusammen, prüft Positionen und Längen und lehnt Überlappungen ab (RFC 5722) |

### ICMPv6 und Neighbor Discovery

Mit Neighbor Discovery (RFC 4861) finden Geräte einander und ihren Router.

| Element | Was es tut |
|---|---|
| `Icmp6` | Echo und die Fehler von RFC 4443, mit der Prüfsumme über den Pseudo-Header |
| `error_quote` | der Teil eines Pakets, den ein Fehler zitiert. Er füllt die kleinste MTU von 1280 Bytes aus. |
| `ns`, `na` | fragen nach einem Nachbarn und antworten |
| `rs` | fragt nach einem Router |
| `Nd` | alle Nachrichten: auch Router Advertisements mit ihren Flags und Lebensdauern sowie Redirects |
| `Nd::parse`, `check_ip` | lesen und prüfen eine Nachricht (RFC 4861 6.1 und 7.1), ein `NdErr` sagt, was falsch ist |

Die Optionen sind die Link-Layer-Adresse von Quelle und Ziel, Präfixinformationen, die MTU und der umgeleitete
Header. Geprüft wird Folgendes:

* Das Hop Limit ist 255 und der Code 0.
* Die Längen der Optionen stimmen.
* Ein Router Advertisement kommt von einer link-lokalen Adresse.
* Die Suche nach doppelten Adressen (DAD) geht nur an eine Solicited-Node-Gruppe.

| Adresshelfer | Was er liefert |
|---|---|
| `Ipv6::solicited_node` | die Gruppe, in der nach einem Nachbarn gefragt wird |
| `Ipv6::link_local_of(mac)`, `eui64_in(prefix, mac)` | eine Adresse aus der MAC (RFC 4291 Anhang A) |
| `Mac::of_ipv6_multicast` | die MAC einer Gruppe |

## Die beste Adresse auswählen

Zu einem Namen gehören oft mehrere Adressen, IPv4 und IPv6. `addrsel` bringt sie in die Reihenfolge, in der ein
Programm sie versuchen sollte (RFC 6724 6):

```rust
let mut d = vec![addrsel::Dest::new(v4, Some(my_v4)), addrsel::Dest::new(v6, Some(my_v6))];
addrsel::sort(&mut d);                              // v6 zuerst: Precedence 40 gegen 35
```

`Dest::new(addr, Some(src))` nimmt ein Ziel und die Quelladresse, von der aus es erreicht würde. `None` steht
für ein Ziel, das nicht erreichbar ist. `src_len` ist die Präfixlänge der Quelle. `src_deprecated` sagt, dass
ihre bevorzugte Lebensdauer abgelaufen ist.

Ein Host mit einer globalen IPv6-Adresse versucht zuerst IPv6. Einer, der nur eine link-lokale IPv6-Adresse hat,
versucht zuerst IPv4.

### Die Regeln in ihrer Reihenfolge

1. Ziele, die nicht erreichbar sind, kommen zuletzt.
2. Quelle und Ziel haben denselben Scope.
3. Die Quelle ist nicht abgelaufen (deprecated).
4. Quelle und Ziel haben dasselbe Label.
5. Die höhere Precedence gewinnt.
6. Der kleinere Scope gewinnt.
7. Zwischen zwei IPv6-Zielen gewinnt das längste gemeinsame Präfix mit der Quelle. Es zählt bis zur Präfixlänge
   der Quelle, wie in glibc.
8. Sonst bleibt die gegebene Reihenfolge, denn `sort` ist stabil.

`scope`, `precedence` und `label` liefern die Werte aus den Abschnitten 3.1 und 3.2 des RFC und aus seiner
Standardtabelle in 2.1. Dort zählt eine IPv4-Adresse als ::ffff:a.b.c.d. Die Regeln 4 und 7 des RFC
(Home-Adressen, nativer Transport) brauchen Mobile IPv6 und Tunnel. Sie fehlen hier.

## Spanning-Tree-Frames lesen und schreiben

Switches vermeiden mit dem Spanning-Tree-Protokoll Schleifen. Sie tauschen BPDUs aus, kleine Frames, die die
Wurzel des Baums und den Weg dorthin nennen. `stp` hat die von STP (802.1D-1998: Configuration und TCN) und RSTP
(802.1D-2004: RST).

```rust
let t = Times { msg_age: 0, max_age: 20, hello: 2, fwd_delay: 15 };     // Sekunden
let me = BridgeId::new(4096, mac);
let b = Bpdu::rst(stp::F_PROPOSAL, me, 0, me, PortId::new(128, 1), t).with_role(Role::Designated);
let frame = b.frame(port_mac);                      // 60 Bytes, aufgefüllt
let back = stp::of_frame(&frame);                   // Some(b)
```

| Element | Was es ist |
|---|---|
| `BridgeId` | die Priorität mit der System-ID-Erweiterung, dann die MAC. Die niedrigere ist die bessere. |
| `PortId` | die Priorität in Schritten von 16 und die Portnummer |
| `Role` | die Rolle eines Ports in einer RST-BPDU |
| `F_PROPOSAL`, `F_AGREEMENT`, ... | die Flags |
| `path_cost(kbps)` | die Kosten eines Links nach 802.1D-2004 Tabelle 17-3: 20 000 für 1G, 2 000 für 10G, 200 für 100G |
| `Bpdu::parse` | liest eine BPDU und prüft Protokollkennung, Typ und Länge (9.3.4). Eine MST-BPDU wird als RST-BPDU gelesen. |
| `Bpdu::frame(src)` | schreibt den 802.3-Frame mit LLC 42 42 03 an 01:80:c2:00:00:00 |
| `stp::of_frame` | liest einen solchen Frame wieder ein |

## RIP lesen und schreiben

RIP ist ein einfaches Routing-Protokoll: Router sagen ihren Nachbarn, welche Netze sie erreichen. `rip` hat
Version 2 (RFC 2453) und Version 1 (RFC 1058).

```rust
let m = rip::Rip::response(2, vec![rip::Rte::v2(net, Ipv4::UNSPECIFIED, 2, 0)]);
let mut p = Pkt::new(netpkt::pkt::HEADROOM, &m.to_bytes());
UdpHdr::new(udp::PORT_RIP, udp::PORT_RIP).push_v4(&mut p, src, rip::GROUP);
let heard = rip::RipView::parse(payload).map(|v| rip::Rip::read(&v));
```

| Zum Schreiben | Was es tut |
|---|---|
| `response` | eine Nachricht mit Routen. Bei `rip::MAX_ENTRIES` teilst du selbst auf. |
| `request_all` | fragt nach der ganzen Tabelle |
| `Rte::v2(prefix, next_hop, metric, tag)` | ein Eintrag der Version 2 |
| `Rte::v1(addr, metric)` | ein Eintrag der Version 1 |
| `Auth::password` | ein Eintrag mit einem Passwort im Klartext |

| Zum Lesen | Was es liefert |
|---|---|
| `RipView` | Befehl, Version und die vollständigen Einträge von je 20 Bytes |
| `routes()` | die Einträge ohne den Authentifizierungseintrag |
| `auth()` | den Authentifizierungseintrag (RFC 2453 4.1), sein Passwort mit `text()`. Keyed MD5 wird erkannt, aber nicht geprüft. |
| `trailing()` | Bytes nach dem letzten Eintrag |
| `Rte::prefix()` | das Ziel eines Eintrags der Version 2. Version 1 hat keine Maske, der Empfänger muss sie selbst bestimmen. |

## OSPF lesen und schreiben

Mit OSPF teilen sich Router eine Karte des ganzen Netzes. `ospf` hat Version 2 (RFC 2328 Anhang A). Die Karte
besteht aus LSAs (Link State Advertisements), jede ein Stück von einem Router.

```rust
let hdr = ospf::Header { kind: ospf::T_HELLO, router: rid, area: 0, autype: ospf::AU_NULL, auth: [0; 8] };
let bytes = ospf::Packet { hdr, body: ospf::Body::Hello(hello) }.to_bytes();
let back = ospf::OspfView::parse(&bytes).filter(|v| v.checksum_ok()).map(|v| ospf::Packet::read(&v));
```

### Pakete

`Packet::to_bytes` trägt Länge und Prüfsumme ein, `Packet::read` macht aus einer View einen Record.

| Element | Was es ist |
|---|---|
| `Header` | die Felder, die alle Pakete gemeinsam haben |
| `Body::Hello` | findet Nachbarn |
| `Dd` | beschreibt die Datenbank |
| `Lsr` | fragt nach LSAs |
| `Lsu` | ein Update mit LSAs, Byte für Byte erhalten |
| `Ack` | bestätigt LSAs |

`OspfView` liest den Header von 24 Bytes: Version, Typ, Länge, Router-ID, Area, Prüfsumme, Art und Feld der
Authentifizierung. `checksum_ok()` prüft die IP-Prüfsumme ohne das Authentifizierungsfeld. `lsu_spans()` findet
die LSAs eines Updates.

### LSAs

```rust
let lsa = ospf::Lsa::new(ospf::LSA_ROUTER, rid, rid, ospf::INITIAL_SEQ, ospf::OPT_E, body).to_bytes();
assert!(ospf::lsa_checksum_ok(&lsa));
```

| Element | Was es tut |
|---|---|
| `Lsa::parse`, `Lsa::new(..).to_bytes()` | lesen und schreiben eine LSA mit ihrem `LsaHeader` |
| `LsaBody::Router`, `Network`, `Summary`, `External`, `Other` | der Inhalt. `Summary` steht für die Typen 3 und 4. |
| `lsa_checksum`, `lsa_checksum_ok` | die Fletcher-Prüfsumme (12.1.7) |
| `set_age` | ändert das Alter, das die Prüfsumme nicht abdeckt |
| `compare` | sagt, welche von zwei Instanzen neuer ist (13.1) |
| `LsaKey` | benennt eine LSA |

Auch die Konstanten aus Anhang B sind da, etwa `MAX_AGE`, `LS_REFRESH_TIME`, `MIN_LS_INTERVAL` und
`MIN_LS_ARRIVAL`. Dazu kommen die Optionsbits, die DD-Flags und die Typen von LSAs und Links.

## BGP lesen und schreiben

BGP verbindet die Netze des Internets. Seine Nachrichten laufen über TCP, du schneidest sie also zuerst aus dem
Bytestrom. `bgp` hat die Nachrichten von BGP-4 (RFC 4271).

```rust
let caps = vec![bgp::Cap::Mp { afi: bgp::AFI_IPV4, safi: bgp::SAFI_UNICAST },
                bgp::Cap::RouteRefresh, bgp::Cap::As4(65001)];
let open = bgp::Message::Open(bgp::Open::new(65001, 180, rid, caps)).to_bytes(true);
while let Some(n) = bgp::frame(&stream)? {                  // Err: die NOTIFICATION, die zu senden ist
    let m = bgp::Message::read(&stream[..n], as4)?;
    stream.drain(..n);
}
```

| Funktion | Was sie tut |
|---|---|
| `frame(stream)` | prüft den Header und liefert die Länge der ersten Nachricht, sobald sie ganz da ist. `Ok(None)` heißt, dass noch Bytes fehlen. |
| `Message::read(bytes, as4)` | liest eine Nachricht |
| `to_bytes(as4)` | schreibt sie zurück, mit denselben Bytes |

`as4` sagt, ob sich beide Seiten auf AS-Nummern von 4 Oktetten geeinigt haben. Ein AS (autonomes System) ist ein
Netz mit einer eigenen Nummer.

### Die Nachrichten

| `Message` | Inhalt |
|---|---|
| `Open` | Version, AS, Hold Time, Kennung und die Capabilities (RFC 5492) |
| `Update` | zurückgezogene Routen, Pfadattribute in ihrer Reihenfolge mit ihren Flags, und die neuen Präfixe (NLRI) |
| `Notification` | ein Fehler, nach dem die Verbindung endet |
| `Keepalive` | zeigt, dass die andere Seite noch da ist |
| `RouteRefresh` | bittet noch einmal um alle Routen (RFC 2918) |

Die Capabilities sind `Cap::Mp`, `RouteRefresh`, `As4` und `Other`. Ein AS über 65535 steht in `Open` als
`AS_TRANS`, die echte Nummer in der 4-Oktett-Capability.

### Pfadattribute

| `AttrVal` | Bedeutung |
|---|---|
| `Origin`, `NextHop`, `Med`, `LocalPref` | die üblichen Attribute |
| `AsPath` | der Weg durch die Netze, als `Segment`e der Arten AS_SEQUENCE und AS_SET, mit Nummern von 2 oder 4 Oktetten |
| `AtomicAggregate`, `Aggregator` | eine zusammengefasste Route |
| `Communities` | Markierungen an einer Route (RFC 1997) |
| `As4Path`, `As4Aggregator` | die 4-Oktett-Form für alte Router |
| `Other` | ein unbekanntes Attribut, Byte für Byte |

`Attr::new(val)` gibt einem Attribut seine üblichen Flags und das Extended-Length-Bit, wenn der Wert es braucht.
`path_len` zählt ein AS_SET als ein AS. `path_text` schreibt einen Pfad als „65002 {65010,65011}“.

### Fehler

Was ein Empfänger ablehnen muss (6.1 bis 6.3), kommt als `BgpErr` zurück. Er enthält Code, Subcode und Daten der
NOTIFICATION, die zu senden ist. `error_name` und `code_name` liefern die Namen, auch die der Cease-Subcodes
(RFC 4486).

| Teil | Was geprüft wird |
|---|---|
| Header | Marker, Länge, Typ |
| `Open` | Version, Hold Time, Kennung, unbekannte Parameter |
| `Update` | Flags und Längen der Attribute, ein fehlendes Pflichtattribut, ORIGIN, AS_PATH, Präfixe |

## TFTP und FTP lesen und schreiben

### TFTP

TFTP ist eine sehr einfache Dateiübertragung, mit der Netzwerkgeräte ihre Konfiguration laden. `tftp` hat ihre
Pakete (RFC 1350) mit Optionen (RFC 2347).

```rust
let rrq = tftp::Packet::Rrq {
    file: "r1-config".into(), mode: "octet".into(),
    opts: vec![("blksize".into(), "1428".into())]
};
let ack = tftp::Packet::parse(payload)?;             // Packet::Ack { block: 1 }
```

| `Packet` | Bedeutung |
|---|---|
| `Rrq`, `Wrq` | will eine Datei lesen oder schreiben, mit Modus und Optionen |
| `Data`, `Ack` | ein Block und seine Bestätigung |
| `Error` | ein Fehler. `error_of(code)` nimmt den Text des RFC. |
| `Oack` | die Optionen, die der Server annimmt |

| Element | Was es tut |
|---|---|
| `TftpView` | liest die Felder mit ihren Positionen, `Bad` sagt, was falsch ist |
| `opt("blksize")` | liest eine Option, Groß- und Kleinschreibung sind gleich |
| `to_netascii`, `from_netascii` | wandeln Zeilenenden um |
| `looks_like` | erkennt ein Paket an seiner Form. Eine Übertragung verlässt Port 69 sofort (RFC 1350 4), der Port hilft also nicht. |

### FTP

`ftp` hat die Steuerverbindung (RFC 959), auf der Befehle und Antworten als Zeilen laufen:

```rust
let mut replies = ftp::ReplyReader::new();
for r in replies.push(&bytes) { /* r.code, r.text() */ }
let (_, port) = ftp::host_port("Passive mode on (10,0,0,9,117,49).").unwrap_or_default();
```

| Element | Was es tut |
|---|---|
| `Command::parse`, `to_line` | lesen und schreiben einen Befehl |
| `Reply`, `to_bytes` | eine Antwort, auch über mehrere Zeilen (4.2) |
| `is_preliminary`, `is_ok`, `is_intermediate` | was der Code einer Antwort bedeutet |
| `Lines`, `ReplyReader` | nehmen Bytes in beliebigen Stücken |
| `host_port`, `fmt_host_port` | die Adresse in PORT und in einer 227-Antwort, wo immer ihre sechs Zahlen stehen |
| `eprt`, `fmt_eprt`, `epsv_port`, `fmt_epsv` | die neueren Formen (RFC 2428) |

## Mail-Protokolle lesen und schreiben

`smtp` bringt Mails zu einem Server, `pop3` und `imap` holen sie ab, und `imf` ist die Nachricht selbst. Um aus
deinem Programm eine Mail zu senden, reicht [`netio::smtp`](#e-mails-senden).

### SMTP als Client

```rust
let mut rd = smtp::ReplyReader::new();
for r in rd.push(&bytes) { /* r.code, r.status(): Some("5.1.1") */ }
```

| Element | Was es tut |
|---|---|
| `Command::parse`, `to_line` | lesen und schreiben einen Befehl (RFC 5321) |
| `parse_path`, `fmt_path` | die Adresse in `MAIL FROM:<a@b> SIZE=345` und `RCPT TO:<..>`. Eine leere Adresse ist der leere Rückweg (Null Reverse Path). |
| `ReplyReader` | liest die Antworten eines Servers aus Bytes in beliebigen Stücken |
| `Ehlo::of_reply` | was ein Server kann: `has("PIPELINING")`, `size_limit()`, `auth("PLAIN")` |
| `stuff` | die Bytes, die nach DATA zu senden sind |
| `auth_plain` | die Anmeldung mit AUTH PLAIN (RFC 4954, 4616) |

Eine `Reply` kann mehrere Zeilen haben. `is_positive`, `is_intermediate`, `is_transient` und `is_permanent`
sagen, was sie bedeutet.

### SMTP als Server

`Stream` ist die Seite des Servers in einer Verbindung:

```rust
let mut st = smtp::Stream::new();
st.push(&bytes);
while let Some(line) = st.line() { answer(&mut st, line); }    // ein Befehl; nach DATA: st.begin_data(max)
if let Some(d) = st.data() { keep(d); }                        // d.body (CRLF, ohne verdoppelte Punkte), d.size, d.over
```

1. `line()` liefert die Befehle in ihrer Reihenfolge, auch wenn mehrere auf einmal kommen.
2. Nach DATA antwortest du 354 und rufst `begin_data(max)` auf.
3. `data()` liefert die Nachricht, sobald die Zeile mit dem einzelnen Punkt da ist. Verdoppelte Punkte sind dann
   zurückgenommen. Was über `max` hinausgeht, wird gezählt, aber nicht aufbewahrt.

`Reply::enh(550, "5.1.1", ..)` setzt den erweiterten Statuscode (RFC 3463) vor den Text, und `status()` liest
ihn wieder. `plain_of`, `LOGIN_USER` und `LOGIN_PASS` sind für AUTH da.

### POP3

| Element (RFC 1939) | Was es tut |
|---|---|
| `Command` | ein Befehl |
| `Response` | eine Antwort: `ok`, `err`, oder `with_body` für eine mit mehreren Zeilen, deren Punkte `to_bytes` verdoppelt |
| `multi_line(&cmd)` | ob eine Antwort mehrere Zeilen hat: LIST und UIDL ohne Argument, RETR, TOP, CAPA |
| `Reader` | liest Antworten. Sag ihm zu jedem Befehl, ob ein Body folgen kann. |

### IMAP

`imap` hat eine Teilmenge von IMAP (RFC 9051 und 3501), vor allem für einen Server:

| Element | Was es tut |
|---|---|
| `LineReader` | macht aus Bytes in Stücken ganze Zeilen mit ihren Literalen. Bei `Read::NeedLiteral` antwortet ein Server „+“. |
| `Command::parse`, `Response::parse` | lesen eine Zeile |
| `tokens` | die Werte einer Zeile, jeder ein `Item`: Atom, Quoted, Literal, Liste oder NIL |
| `ok`, `no`, `bad`, `untagged`, `cont` | schreiben die Zeilen eines Servers |
| `astring`, `quoted` | schreiben Zeichenketten |
| `SeqSet` | eine Menge von Nachrichtennummern |
| `parse_fetch` | was ein Client holen will (`FetchItem`, `Section`) |
| `parse_search` | wonach er sucht (`SearchKey`) |
| `envelope`, `internal_date`, `header_of`, `text_of`, `header_fields` | bauen die Antworten |

### Die Nachricht selbst

`imf` hat das Format einer Mail (RFC 5322) mit dem Teil von MIME, den ein reiner Text braucht. Ein `Draft`
schreibt eine:

```rust
let msg = imf::Draft { from, to, subject, date, id, text, ..Default::default() }.to_bytes(true);
let wire = smtp::stuff(&msg);                            // die Bytes nach 354
```

`Draft::to_bytes(eight_bit)` schreibt UTF-8-Text als 7bit, 8bit oder Quoted-Printable.

| `Message` | Was es tut |
|---|---|
| `Message::parse` | liest eine Mail mit CRLF oder LF und verbindet umbrochene Kopfzeilen |
| `get`, `set`, `prepend` | die Kopfzeilen |
| `subject()`, `from()`, `to()`, `date()` | die üblichen Felder |
| `text()` | der lesbare Text: Quoted-Printable, Base64, der Zeichensatz und der erste Textteil eines Multiparts sind aufgelöst |
| `to_bytes` | schreibt sie, Kopfzeilen bei 78 Spalten umbrochen |

| Helfer | Was er tut |
|---|---|
| `Mailbox` | eine Adresse mit Anzeigenamen, in Anführungszeichen oder als Encoded Words (RFC 2047) |
| `parse_list`, `addr_ok` | lesen eine Adressliste, prüfen eine Adresse |
| `date`, `parse_date`, `message_id` | die gleichnamigen Felder |
| `qp_encode`, `qp_decode`, `b64_encode`, `b64_decode` | Quoted-Printable und Base64 |
| `split_multipart` | die Teile eines Multiparts |

## SNMP lesen und schreiben

SNMP liest Werte aus Netzwerkgeräten, etwa den Namen eines Routers oder den Zustand eines Ports. Jeder Wert hat
eine Nummer, seine OID. `snmp` hat die Nachrichten von SNMPv1 (RFC 1157) und SNMPv2c (RFC 1901, RFC 3416), `mib`
übersetzt OIDs in Namen.

```rust
let oid = mib::lookup("sysName.0").unwrap_or_default();
let get = snmp::Message::new(snmp::Version::V2c, "public",
    snmp::Pdu::new(snmp::Kind::Get, 4660, vec![snmp::VarBind::null(oid)]));
let answer = snmp::Message::parse(&payload)?;               // Err(snmp::Bad), wenn es kein SNMP ist
let lines: Vec<String> =
    answer.varbinds().iter().map(|vb| mib::show(vb.oid.arcs(), &vb.value, false)).collect();
```

`Message::new(version, community, pdu)` erstellt eine Nachricht, `to_bytes` schreibt sie, und `parse` liest
eine.

### Anfragen und Traps

| Element | Was es ist |
|---|---|
| `Pdu` | Get, GetNext, GetBulk, Set, Response, SNMPv2-Trap, Inform und Report |
| `Pdu::bulk` | ein GetBulk mit Non-Repeaters und Max-Repetitions |
| `TrapV1` | der Trap der Version 1 |
| `error_name` | der Name eines Fehlerstatus |
| `v1_error` | der Fehlerstatus für Version 1 (RFC 3584 4.4) |
| `trap_oid`, `generic_of` | wandeln zwischen Traps der Version 1 und Notification-OIDs um (RFC 3584 3.1) |
| `SYS_UPTIME_0`, `SNMP_TRAP_OID_0`, ... | die OIDs, die jede Notification enthält |

### Namen für OIDs

`mib` hat eine kleine MIB (eine Liste bekannter Objekte) eingebaut, mit Syntax, Zugriff und den Namen von
Aufzählungen:

| MIB | Inhalt |
|---|---|
| SNMPv2-MIB | system, snmp, die Notifications |
| IF-MIB | ifTable, ifXTable, linkDown, linkUp |
| IP-MIB | ipAddrTable |
| IP-FORWARD-MIB | ipCidrRouteTable |

| Funktion | Was sie tut |
|---|---|
| `lookup` | liest „sysName.0“, „IF-MIB::ifDescr.2“ oder Zahlen mit Punkten |
| `name_of` | schreibt „SNMPv2-MIB::sysName.0“ |
| `show` | schreibt einen Wert wie net-snmp: „IF-MIB::ifOperStatus.3 = INTEGER: up(1)“ |
| `children` | die Objekte unter einem Knoten, für einen Baum der MIB |

### Die Kodierung: BER

SNMP verpackt seine Werte mit BER (Basic Encoding Rules). `ber` hat sie so, wie SNMP sie benutzt (RFC 3417 8):
nur feste Längen, die einfachen Typen und SEQUENCE.

```rust
let mut w = ber::Writer::new();
w.begin(ber::T_SEQUENCE); w.int(5); w.octets(b"public"); w.end();
```

| Element | Was es tut |
|---|---|
| `Reader` | liest mit `seq`, `int`, `uint`, `octets`, `null`, `oid`, `value` |
| `Writer` | schreibt, immer in der kürzesten Form. `begin(tag)` und `end()` umschließen eine SEQUENCE. |
| `Oid` | eine OID: `parse`, `starts_with`, `child`. Sie sortiert in der lexikografischen Reihenfolge von SNMP. |
| `Value` | jeder Typ von SNMPv2-SMI und die Ausnahmen noSuchObject, noSuchInstance und endOfMibView |

Was der Leser ablehnt, kommt als `ber::Bad` zurück:

* eine unbestimmte Länge oder Bytes nach dem Ende
* ein INTEGER ohne Inhalt oder über 64 Bit, oder ein Wert außerhalb des Bereichs seines Typs
* eine OID, die nicht in ihrer kürzesten Form steht, mehr als 128 Arcs (Teile) hat oder einen Arc über 2^32 - 1

### SNMPv3: mit Passwort

Version 3 bringt Benutzer, Signaturen und Verschlüsselung dazu (USM). `snmpv3` hat die Nachricht von RFC 3412 um
dieselben PDUs herum:

```rust
let kul = snmpv3::localize(AuthProto::Sha1, &snmpv3::password_to_key(AuthProto::Sha1, b"maplesyrup"), &engine);
let mut bytes = message.to_bytes();         // msgAuthenticationParameters: Nullen, tag_len() lang
snmpv3::sign(&mut bytes, AuthProto::Sha1, &kul);
```

| Element | Was es tut |
|---|---|
| `V3`, `Usm`, `ScopedPdu` | die Nachricht und ihre Teile |
| `password_to_key`, `localize` | machen aus einem Passwort den Schlüssel eines Geräts (RFC 3414 A.2) |
| `sign`, `check` | signieren und prüfen, mit HMAC-MD5-96, HMAC-SHA-96 oder den SHA-2-Tags von RFC 7860 |
| `encrypt`, `decrypt` | AES-128-CFB (RFC 3826) |
| `engine_id_mac` | eine Engine-ID, die Nummer eines Geräts, aus seiner MAC |
| `USM_STATS_*`, `report_pdu`, `report_name` | die Zähler in Reports, die einem Client sagen, warum eine Nachricht abgelehnt wurde |

## WLAN-Schlüssel-Frames lesen und schreiben

Wenn ein Gerät mit einem Passwort in ein WLAN geht, einigt es sich mit dem Access Point auf Schlüssel. Das
braucht vier Nachrichten, den 4-Way-Handshake. `eapol` hat diese Frames (IEEE 802.1X-2004, IEEE 802.11-2020
12.7.2). Ihr Ethertype ist `eth::ET_EAPOL`, 0x888E.

```rust
let m1 = eapol::Key {
    info: eapol::KDV_SHA1 | eapol::KI_PAIRWISE | eapol::KI_ACK,
    key_len: 16, replay: 1, nonce: anonce, ..Default::default()
};
let frame = EthHdr { dst: sta, src: bssid, ethertype: eth::ET_EAPOL }.frame(&m1.pdu(eapol::VERSION_2004));
let mut pdu = m2.pdu(1);                       // Nachricht 2 der Station: KI_MIC gesetzt
let mic = crypto::hmac_sha1(&kck, &eapol::mic_input(&pdu).unwrap_or_default());
eapol::set_mic(&mut pdu, mic[..16].try_into().unwrap_or(&[0; 16]));
```

Jede Nachricht außer der ersten trägt einen MIC, eine Prüfsumme, die nur berechnen kann, wer den Schlüssel hat. `eapol` macht
selbst keine Kryptografie. Die Bytes, die der MIC abdeckt, bekommst du von `mic_input`: die Nachricht mit Nullen
im MIC-Feld. Berechne den MIC mit HMAC-SHA1-128 oder AES-CMAC aus `crypto` und trage ihn mit `set_mic` ein.

| Element | Was es tut |
|---|---|
| `EapolView` | liest den Header |
| `Key` | liest und schreibt die Schlüsselnachricht: Bits `KI_*` mit der Descriptor Version, Replay Counter, Nonce, IV, RSC, MIC, Schlüsseldaten |
| `message()` | welche Nachricht des Handshakes es ist, 1 bis 4. `None` bei Nachrichten für Gruppenschlüssel und Anforderungen. |
| `Rsne` | das RSN-Element eines Heimnetzes: CCMP, eines von PSK, PSK-SHA256 oder SAE, und die Bits für geschützte Management-Frames |
| `kde_gtk`, `kde_igtk` | die Gruppenschlüssel in Nachricht 3 |
| `kdes`, `elements` | lesen die Schlüsseldaten |
| `pad_key_data` | füllt sie für den AES Key Wrap auf |

## Mit EAP an einem Netz anmelden

In Firmennetzen meldet sich ein Gerät mit einem Benutzernamen an, bevor ein Switch oder ein Access Point es
hineinlässt (802.1X). Die Anmeldung selbst läuft über EAP (RFC 3748). Die Crate `eapm` hat die Verfahren EAP-MD5
und EAP-PWD als Zustandsautomaten, für beide Seiten:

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
            peer.on_packet(&eap, &mut rnd); // jetzt gilt peer.msk() == msk.as_ref()
            break;
        }
        _ => break,
    }
}
```

`Peer` und `Server` nehmen ein Paket und liefern das nächste. Du beförderst die Bytes, führst die Timer und
übergibst Zufallszahlen. Deshalb ist ein Ablauf jedes Mal Byte für Byte derselbe.

### Die Teile

| Element | Was es ist |
|---|---|
| `eap::Packet` | ein Request, eine Response, Success oder Failure |
| `identity_request`, `identity_response`, `nak` | erstellen solche Pakete |
| `identity()`, `nak_types()` | lesen sie |
| `Md5Data`, `md5_value` | die Daten von EAP-MD5. Die MD5-Funktion leihst du. |
| `Pwd` | die Daten von EAP-PWD: `Id`, `Commit`, `Confirm` |
| `info` | eine Zeile über ein Paket |

Auf einem Kabel reist EAP in EAPOL-Frames. `eapol` schreibt sie mit `start`, `logoff` und `eap_pdu`, und
`PAE_GROUP` ist ihre Adresse. `AKM_8021X` und `AKM_8021X_SHA256` stehen im RSN-Element für Firmennetze. Hinter
dem Switch reist EAP in [RADIUS](#radius-lesen-und-schreiben).

Die Mathematik von EAP-PWD steckt in `crypto::eappwd`. Sie benutzt die Gruppenfunktionen von `crypto::p256`:
`y_for_x`, `mul_point`, `add_points`, `neg_point`, `scalar_add`.

## RADIUS lesen und schreiben

Ein Switch, ein Access Point oder ein VPN fragt einen RADIUS-Server, ob ein Benutzer hinein darf. `radius` hat
die Pakete für Anmeldungen (RFC 2865) und Abrechnung (RFC 2866).

```rust
let hidden = radius::hide_password(b"secret", key, &auth, crypto::md5_parts);
let mut p = radius::Packet::new(radius::ACCESS_REQUEST, id, auth);
p.push(radius::Attr::text(radius::A_USER_NAME, "admin"));
p.push(radius::Attr::bytes(radius::A_USER_PASSWORD, &hidden));
```

| Element | Was es tut |
|---|---|
| `RadiusView`, `Packet` | lesen und schreiben ein Paket. Die Attribute eines Herstellers bleiben Bytes. |
| `A_*`, `attr_name`, `value_name` | Attribute nach Nummer und Name, und die Namen ihrer Werte |
| `hide_password`, `reveal_password` | verbergen das Passwort in User-Password, und zurück (5.2) |
| `accounting_auth`, `response_auth` | die Authenticators von Anfragen und Antworten |

Auch den Message-Authenticator von RFC 3579 gibt es. `radius` berechnet selbst keine Hashes, du leihst ihm
`crypto::md5_parts` und `crypto::hmac_md5`.

Ein RADIUS-Paket kann auch das hier tragen:

| Funktion | Was sie trägt |
|---|---|
| `Packet::push_eap`, `eap` | ein EAP-Paket, in Stücken von 253 Bytes (RFC 3579 3.1) |
| `push_vlan`, `vlan` | das VLAN für den Benutzer (RFC 3580) |
| `push_msk`, `msk` | den Schlüssel, den ein EAP-Verfahren erzeugt hat, verborgen mit `mppe_seal` und `mppe_open` (RFC 2548) |

## Telnet lesen und schreiben

Telnet mischt Daten mit Befehlen. Jeder Befehl beginnt mit dem Byte `IAC`. `telnet` trennt sie (RFC 854):

```rust
let mut r = telnet::Reader::new(true);
for item in r.push(&bytes) { /* Item::Data / Opt / Cmd / Sub */ }
```

| Element | Was es tut |
|---|---|
| `Reader` | macht aus Bytes in Stücken `Item`s: Daten, einen Befehl, eine Aushandlung oder eine Teilaushandlung |
| `parse` | dasselbe für einen einzelnen Puffer |
| `escape`, `to_nvt` | bereiten Daten für das Senden vor |
| `OPT_*` | die Optionen, etwa `ECHO` und `SGA` |
| `Options` | handelt Optionen ohne Endlosschleifen aus (die Q-Methode von RFC 1143). `received` liefert die Antwort, die zu senden ist, `enable_us` und `enable_him` bitten um eine Änderung. |

## Webadressen zerlegen

`uri` liest Adressen so, wie RFC 3986 es vorgibt, und löst relative Links auf:

```rust
let base = Uri::parse("http://example.org/docs/guide.html");
let link = base.join("../images/logo.png");          // http://example.org/images/logo.png
```

| Funktion | Was sie tut |
|---|---|
| `Uri::parse(s)` | nimmt jeden Text: Schema, Authority, Pfad, Query, Fragment, mit `host()` und `port()` |
| `base.join(r)` | löst eine relative Adresse auf. Die Beispiele aus RFC 3986 5.4 sind Tests. |
| `remove_dot_segments` | löst `.` und `..` in einem Pfad auf |
| `u.encoded()` | maskiert, was in einer URI nicht stehen darf |
| `percent_encode`, `percent_decode` | `%20` und dergleichen |
| `form_encode`, `form_decode` | die Daten eines HTML-Formulars (`application/x-www-form-urlencoded`) |
| `http::mime_of(path)` | der Content-Type einer Datei nach ihrem Namen |

## SSH ohne Sockets betreiben

`netpkt::ssh` ist SSH Version 2 ohne Netz, für Simulatoren und Tests. Für echte Rechner nimmst du
[`netio::ssh::Client`](#befehle-auf-einem-anderen-rechner-ausführen-mit-ssh).

Ein `Core` ist eine Seite einer Verbindung. Dieses Beispiel verbindet im selben Programm einen Client mit einem
Server:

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
    // ... die Ereignisse des Servers genauso, bis beide still sind
}
```

| Funktion | Was sie tut |
|---|---|
| `Core::client(cfg, &seed)`, `Core::server(cfg, keys, &seed)` | erstellen eine Seite. Alle Zufallsbytes kommen aus dem Seed, derselbe Seed ergibt also dieselben Bytes. |
| `push` | nimmt, was über die Verbindung kam |
| `take_out` | liefert, was zu senden ist |
| `take_events` | sagt, was passiert ist |

### Entscheidungen, die du triffst

| Ereignis oder Anforderung | Deine Antwort |
|---|---|
| `Event::HostKey` | `host_key_verdict`: Ist das der richtige Rechner? |
| `Event::AuthRequest` | `auth_accept`, `auth_reject` oder `auth_pk_ok`, auch später, wenn erst ein anderer Server gefragt werden muss |
| die andere Seite öffnet einen Kanal | `accept_channel` |
| eine Anforderung in einem Kanal | `reply` |

### Schlüssel

| Element | Was es tut |
|---|---|
| `KeyPair` | erzeugt Schlüssel aus deinen Zufallsbytes, signiert, und liest und schreibt die Schlüsseldateien von OpenSSH, verschlüsselt oder nicht |
| `fingerprint`, `parse_public`, `verify` | arbeiten mit öffentlichen Schlüsseln |
| `crypto::rsa::PrivateKey` | erzeugt RSA-Schlüssel und signiert damit |
| `dissect` | zeigt Pakete, für Inspektoren |

### Unterstützte Verfahren und Anmeldungen

| Zweck | Was es gibt |
|---|---|
| Schlüsselaustausch | mlkem768x25519-sha256, curve25519-sha256 |
| Schlüssel | ssh-ed25519, ecdsa-sha2-nistp256 und nistp384, rsa-sha2-256 und rsa-sha2-512 |
| Verschlüsselung | chacha20-poly1305@openssh.com, aes128-gcm@openssh.com, aes256-gcm@openssh.com |
| Verschlüsselung mit MAC | aes128-ctr und aes256-ctr, jeweils mit hmac-sha2-256 oder hmac-sha2-512 |
| Anmeldungen | none, password, publickey |
| Kanäle | Sessions, mit Fenstern |
