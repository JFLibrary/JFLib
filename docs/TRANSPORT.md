# TRANSPORT -- Netz für Spiele

Der Transport der Spiel-Engine ([GAME.md](GAME.md), Stufe G7d, Entscheidungen E6 und E8): Spiel 1 hat Mehrspieler im
Browser und auf dem Desktop, im Browser trägt WebSocket das Netz. Drei Teile:

1. **WebSocket in `netio`** (RFC 6455): die Server-Seite im HTTP-Server (der Handschlag, dann ein eigener Thread je
   Verbindung), ein Client für Tests und Desktop-Werkzeuge, der Rahmen-Parser für unsichere Bytes, Grenzen wie überall
   in `netio`.
2. **Der WebSocket des Browsers in `plat`**: `plat::net::WebSocket` über den JS-Host. Den Socket hält der Web-Worker,
   der auch die App ausführt; Rahmen gehen nie über die Seite. Die Berechtigungen der App (`net.connect`) gelten.
3. **Der Kanal für `lib/game`** im neuen Crate `lib/netchan` (`jflib-netchan`, in der Fassade `jflib::netchan`):
   Nachrichten mit Folgenummern und Bestätigungen, unzuverlässig und ungeordnet über UDP, zuverlässig über WebSocket,
   dieselbe Kopfzeile auf beiden. Ein Server nimmt UDP- und WebSocket-Clients in eine Tabelle.

Stand: G7d Teil 1. Teil 2: `wss:` über das TLS 1.3 von `netio` geprüft, Messungen zwischen Rechnern und
über ein echtes Netz, die Grenzen nach diesen Messungen ([Für Teil 2](#für-teil-2)). Seit dem 21.11.2026 (Paket U3 aus
Abschnitt 13 der ROADMAP) ist der Kanal über UDP verschlüsselt und authentisiert ([Verschlüsselung](#verschlüsselung)).
Seit dem 22.11.2026 (U10) hat er neben den Paketen einen zuverlässigen, geordneten Teilkanal für Nachrichten jeder Größe
bis 1 MiB, in Stücken über UDP ([Zuverlässige Nachrichten](#zuverlässige-nachrichten)). Seit dem 05.12.2026 (U28a)
nimmt `send` auch unzuverlässige Nachrichten über einer Nutzlast, bis 64 KiB, in Stücken, die ganz oder gar nicht ankommen
([Unzuverlässige Nachrichten in Stücken](#unzuverlässige-nachrichten-in-stücken)), über UDP richtet sich der
Kanal mit NewReno nach dem Netz (U28b, [Staukontrolle](#staukontrolle)), und zwei Spieler hinter NATs treffen sich über
einen netchan-Server als Rendezvous direkt oder über ihn weitergeleitet (U28c, [NAT-Traversal](#nat-traversal)).

| Teil | Wo |
| --- | --- |
| WebSocket: Codec, Verbindung, Acceptor, Client | [`lib/netio/ws.rs`](../lib/netio/ws.rs); die Übergabe der Verbindung: `Body::Upgrade` in [`http.rs`](../lib/netio/http.rs), [`server.rs`](../lib/netio/server.rs) |
| Der WebSocket des Browsers | [`lib/plat/web_net.rs`](../lib/plat/web_net.rs), [`web/worker.js`](../web/worker.js) (Anfrage 32, `jfgui_ws`); die Prüfung: `net_host_allowed` in [`policy.rs`](../lib/plat/policy.rs) |
| Paketformat | [`lib/netchan/src/packet.rs`](../lib/netchan/src/packet.rs) |
| Folgenummern, Bestätigungen, Umlaufzeit | [`lib/netchan/src/conn.rs`](../lib/netchan/src/conn.rs) |
| Handschlag, Server und Client ohne Ein- und Ausgabe | [`lib/netchan/src/endpoint.rs`](../lib/netchan/src/endpoint.rs) |
| Schlüssel des Handschlags, Siegel der Pakete | [`lib/netchan/src/seal.rs`](../lib/netchan/src/seal.rs) |
| Zuverlässige Nachrichten: Stücke, Wiederholung, Zusammensetzen | [`lib/netchan/src/reliable.rs`](../lib/netchan/src/reliable.rs) |
| Unzuverlässige Nachrichten in Stücken: die Stücke, das Zusammensetzen beim Empfänger | [`lib/netchan/src/frag.rs`](../lib/netchan/src/frag.rs) |
| Staukontrolle: NewReno, Pacing; die Verlusterkennung in `conn.rs` | [`lib/netchan/src/cc.rs`](../lib/netchan/src/cc.rs) |
| NAT-Traversal: Kontrollnachrichten, Stanzen, Weiterleitung, ein Socket für beides (`HostCore`) | [`lib/netchan/src/rendezvous.rs`](../lib/netchan/src/rendezvous.rs), mit Socket [`host.rs`](../lib/netchan/src/host.rs) |
| Server und Client mit Sockets, ein WebSocket-Typ für alle Ziele | [`server.rs`](../lib/netchan/src/server.rs), [`client.rs`](../lib/netchan/src/client.rs), [`ws.rs`](../lib/netchan/src/ws.rs) |
| Tests, Fuzzing, Messung, Browser-Test | [`apps/nettest`](../apps/nettest/README.md) |

Was auf dem Kanal fährt, entscheidet die App; in JFLib sind es der Netcode von `lib/game` ([NETCODE.md](NETCODE.md)) und der
Sprachchat von `lib/voice` ([VOICECHAT.md](VOICECHAT.md)), auch beide zusammen auf einer Verbindung.

## Ein Beispiel

```rust
use jflib::netchan::{Client, ClientConfig, ClientEvent, Endpoint, Server, ServerConfig, ServerEvent};

// der Server: Desktop-Spieler über UDP, Browser-Spieler über WebSocket, in einer Tabelle
let mut server = Server::new(ServerConfig { protocol: SPIEL1, ..Default::default() });
server.bind_udp(&udp_adresse)?;
server.listen_ws(&http_adresse, "/spiel")?;          // oder ws_endpoint() im eigenen netio-Handler
loop {
    server.wait(5);                                   // ohne eigenen Takt: schlafen, bis etwas kommt
    while let Some(e) = server.poll() {
        match e {
            ServerEvent::Connected { id, transport, .. } => {}
            ServerEvent::Message { id, seq, data } => { let _ = server.send(id, &data); }
            ServerEvent::Delivered { id, seq } => {}  // der Client hat das Paket seq
            ServerEvent::Lost { id, seq } => {}       // (UDP) es kam nicht an
            ServerEvent::Disconnected { id, reason } => {}
        }
    }
}

// der Client, jedes Bild: im Browser "/spiel" (der eigene Server der Seite), auf dem Desktop auch UDP
let mut client = Client::connect(Endpoint::WebSocket("/spiel".into()), ClientConfig { protocol: SPIEL1, ..Default::default() })?;
while let Some(e) = client.poll() {
    if let ClientEvent::Message { seq, data } = e { /* ein Schnappschuss */ }
}
let seq = client.send(&eingaben)?;
```

## API-Überblick

**`netio::ws`** (Windows, Linux, macOS, iOS)

- `Acceptor::new(Limits)`, `.origins(&[..])` (nur diese `Origin`, gegen fremde Seiten mit den Cookies des Besuchers),
  `.protocols(&[..])` (Unterprotokolle, das erste vom Client angebotene gewinnt), `.deflate(Deflate)`
  (permessage-deflate, [unten](#permessage-deflate)), `.connections()`.
- `acceptor.accept(&req, |ws| ..) -> Response` im Handler eines `Server`: 101 und `on_open` auf einem eigenen Thread, bis
  er zurückkehrt; sonst 400 (kein WebSocket-Request), 403 (fremder Origin), 426 (andere Version, mit
  `Sec-WebSocket-Version: 13`), 503 (`max_connections`).
- `connect(url, &ClientConfig) -> WebSocket`: `ws://`, `wss://` über einen Connector wie bei `Client::with_connector`;
  `Sec-WebSocket-Accept` wird geprüft, nicht angebotene Erweiterungen und Unterprotokolle abgelehnt; alles innerhalb von
  `handshake_ms`. `ClientConfig::deflate` bietet permessage-deflate an.
- `WebSocket`: `recv()`, `recv_timeout(ms)`, `send_text`, `send_binary`, `send_fragmented(op, bytes, frame)`, `ping`,
  `close(code, reason)`, `peer`, `protocol`, `deflate` (was ausgehandelt wurde), `is_open`. Alles mit `&self`: ein
  Thread liest, andere senden
  (`Arc<WebSocket>`). Ein Ende des Gegenübers kommt als `Err(WsError::Closed(code, reason))`, ein eigenes Ende wegen
  eines Fehlers des Gegenübers als `Err(WsError::Protocol(code))`.
- `Decoder::new(Role, Limits)`, `Decoder::with_deflate(Role, Limits, DeflateParams)`, `feed`, `next() -> Frame`
  (Nachricht, Ping, Pong, Close) oder der Close-Code, `next_charged(prüfung)` (das Wachstum jedes komprimierten
  Rahmens gleich nach ihm an eine Prüfung, nein heißt 1008), `take_inflated`; `encode_frame`, `apply_mask`, `accept_key`,
  `close_code_valid`.
- `Deflate` (aus, solange `enabled` nicht gesetzt ist; `Deflate::on()`): Stufe, Schwelle, die eigenen Fensterbits und
  die vom Gegenüber erbetenen, Kontextübernahme beider Seiten. `offer()`, `accept(werte)`, `agreed(antwort)` sind die
  Aushandlung als Zeichenketten; `DeflateParams` ist ihr Ergebnis.
- `http::Body::Upgrade(Upgrade)`: das allgemeine Stück darunter. Eine Antwort mit 101 und diesem Body schickt der Server
  so, wie der Handler sie baute, und übergibt die Verbindung (`Upgraded`: Stream, schon gelesene Bytes, Adresse,
  Stopp-Flag) einem eigenen Thread. `Server::stop` wartet auch auf diese Threads.

**`plat::net`** (auf allen Zielen: Adressen und Fehler überall, Sockets überall außer im Browser, seit AN2 auch auf Android)

- Im Browser `WebSocket::connect(url)` / `connect_with(url, WsLimits)`, `state()` (Connecting, Open, Closing, Closed),
  `send_text`, `send_binary`, `recv()` ohne zu warten, `close(code, reason)`, `close_info()`, `protocol()`, `pending()`.
  URLs `ws://`, `wss://` und `/pfad` für den eigenen Server der Seite (ws oder wss wie http oder https der Seite).

**`netchan`**

- `Client::connect(Endpoint::Udp(addr) | Endpoint::WebSocket(url), ClientConfig)`, `poll() -> ClientEvent`,
  `send(payload) -> seq`, `state()`, `reliable()`, `max_payload()`, `stats()`, `rtt_ms()`, `disconnect()`.
- Der zuverlässige Teilkanal: `Client::send_reliable(message)`, `Server::send_reliable(id, message)` (auch an den
  Kernen), beim Empfänger `ClientEvent::Reliable(data)` und `ServerEvent::Reliable { id, data }`; die Grenzen
  `max_message`, `max_reliable_queued`, `reliable_bytes_per_s` in `ServerConfig` und `ClientConfig`.
- Unzuverlässige Nachrichten über einer Nutzlast: `send` wie immer, bis `max_unreliable` (`ServerConfig`, `ClientConfig`,
  64 KiB); `Client::max_unreliable()`, `Server::max_unreliable(id)` (auch an den Kernen) sagen, was `send` nimmt;
  `Stats::fragmented`, `reassembled`, `fragments_dropped`, `reassembly_bytes`.
- Die Staukontrolle über UDP: `Client::congestion()`, `Server::congestion(id)` (auch an den Kernen) ->
  `Congestion { window, in_flight, rate_bytes_per_s, srtt_ms, min_rtt_ms, slow_start, events, lost }`; in den Configs
  `congestion` (an) und `congestion_limits_send` (aus; an: `send` sagt `Error::Congested`).
- NAT-Traversal: `Host::bind(addr, HostConfig)` (ein UDP-Socket, der annimmt und verbindet), `connect`, `register`,
  `whoami`, `poll() -> HostEvent` (`Server`, `Link`, `Introduced`, `Punched`, `Peer`), `send`, `send_to_peer`, `core()`;
  am Server `introduce(host, guest) -> intro`, `ServerConfig::relay_bytes_per_s`, `ServerStats::relayed`,
  `relay_dropped`, `intros`; am Client `ClientCore::whoami`, `register`, `send_relayed`, die Ereignisse `Seen`,
  `Introduced`, `Relayed`; ohne Socket `rendezvous::HostCore`, `Control`, `Intro`, `punch_mac`, `relay_addr`.
- `Server::new(ServerConfig)`, `bind_udp`, `listen_ws(addr, pfad)`, `ws_endpoint()` (`WsEndpoint::accept(&req)` im eigenen
  Handler, etwa neben den Dateien der Seite), `poll() -> ServerEvent`, `wait(ms)`, `send(id, payload) -> seq`,
  `disconnect(id)`, `connections()`, `ids()`, `stats(id)`, `peer(id)`, `server_stats()`.
- Der statische Schlüssel: `Server::set_static_key(secret)` und `public_key()` (auch an `ServerCore`), beim Client
  `ClientConfig::server_key: Option<[u8; 32]>`; ein Server ohne ihn oder mit einem anderen: `Reason::ServerKey`.
- `WebSocket`: ein Client-Typ für alle Ziele, der nie wartet (im Browser der von `plat`, sonst der von `netio` auf zwei
  Threads); `unsent()`.
- Ohne Ein- und Ausgabe: `endpoint::ServerCore`, `endpoint::ClientCore` (Zeit und Zufall kommen vom Aufrufer:
  `ClientCore::new(cfg, random: [u8; 32], stream)`), `conn::Conn` (`with_keys`, `open`, `write_disconnect`),
  `seal` (`derive`, `confirm_tag`, `full_pn`, `Keys`, `Generator`), `packet::parse`, `Packet::write`, `seq_newer`,
  `frag` (`pieces`, `header`, `Reassembly`), `Conn::write_fragments`, `on_fragment`, `expire_fragments`, `cc::NewReno`,
  `Conn::with_congestion`, `congestion`, `window_full`, `tick`.

## Entscheidungen

### Ein eigenes Crate für den Kanal

Der Kanal liegt in `lib/netchan`, nicht in `netio` und nicht in `lib/game`:

- `netio` ist im Browser nicht gebaut (dort hat `plat` keine Sockets; TLS, Zertifikate, SSH brauchen sie). Der Client
  des Kanals muss aber im Browser laufen.
- Der eine WebSocket-Typ, den `lib/game` überall nimmt, braucht auf dem Desktop `netio` (Namen unter Linux gehen über
  `netio::dns`, `plat` allein löst dort nur Zahlen und `localhost` auf) und im Browser den JS-Host von `plat`. Das kann
  nur ein Crate über beiden je Ziel wählen: `netchan` hängt an `plat`, `crypto` und auf Windows, Linux, macOS und iOS an
  `netio`.
- `lib/game` entsteht in derselben Welle (G7b), und im Transport steckt kein Spiel. So bleibt `lib/game` ohne `cfg` für
  das Netz.

### WebSocket im HTTP-Server

Der Server von `netio` hat einen Pool von Workern, jeder bedient eine Verbindung zur Zeit. Eine WebSocket-Verbindung
lebt lange; hielte sie einen Worker, wären nach `threads` Spielern keine HTTP-Anfragen mehr möglich. Deshalb übergibt der
Server eine Antwort mit 101 und `Body::Upgrade` an einen eigenen Thread (256 KiB Stack) und ist sofort frei. `Body` ist
`#[non_exhaustive]`, die neue Variante bricht keine App. Der Acceptor zählt seine Verbindungen schon in `accept` (vor
dem Thread), damit ein Schwall von Anfragen die Grenze nicht zwischen Prüfung und Zählung überholt. Über
`Server::start_with` liegt TLS darunter, `wss:` kommt also ohne neuen Code; geprüft wird es in Teil 2.

Lesen: in Scheiben von 250 ms (`wait_readable`), damit das Stopp-Flag des Servers, der Ping nach `ping_ms` und das Ende
nach `idle_ms` ohne zweiten Thread gesehen werden. Schreiben: eine Nachricht wird in einem Stück kodiert und unter
einer Sperre geschrieben, Nachrichten über `send_frame` (64 KiB) in mehreren Rahmen. Masken des Clients aus 256 Bytes
des Zufallsgenerators des Systems, nachgefüllt alle 64 Rahmen.

### permessage-deflate

Seit 2h des Sicherheitsplans (RFC 7692). Aus, solange nicht beide Seiten es einschalten: der Client mit
`ClientConfig::deflate`, der Server mit `Acceptor::deflate`. Eine Verbindung braucht es nicht, ein Spiel mit kleinen
Binärnachrichten gewinnt wenig; es ist für Text und JSON, und weil Browser es immer anbieten.

**Aushandlung.** Der Client bietet einmal an: `permessage-deflate; client_max_window_bits` (mit Wert, wenn das eigene
Fenster kleiner als 15 Bits ist), dazu `server_max_window_bits`, `client_no_context_takeover` und
`server_no_context_takeover` nach seinen Einstellungen. Der Server nimmt aus allen Kopfzeilen das erste Angebot, das er
erfüllen kann: sein Fenster höchstens so groß, wie der Client erlaubt, `server_no_context_takeover`, wenn der Client es
will, dazu die eigenen Wünsche (`client_max_window_bits` nur, wenn das Angebot den Parameter hat). Ein Angebot mit
unbekanntem, doppeltem oder ungültigem Parameter (Fensterbits außer 8 bis 15, führende Null, Wert an einem
Schalter) lehnt er ab und sieht das nächste an (RFC 7692 5, 7.1); nimmt er keines, kommt die Verbindung ohne
Kompression zustande. Eine Kopfzeile, die gar keine Liste von Erweiterungen ist, beantwortet er mit 400 (RFC 6455 9.1),
auch ohne die Erweiterung. Der Client dagegen bricht den Handschlag ab, wenn die Antwort ein leeres Feld, eine nicht
angebotene Erweiterung, mehr als eine, einen unbekannten, doppelten oder ungültigen Parameter, ein größeres Fenster als
angeboten oder ein fehlendes, aber erbetenes `server_no_context_takeover` hat; ohne das Feld gibt es keine Kompression.
Das Feld gehört `ClientConfig::deflate`: steht es in `ClientConfig::headers`, lehnt `connect` ab, bevor etwas geschickt
wird. Werte in Anführungszeichen und Namen in jeder Schreibweise gehen durch; ein Wert in Anführungszeichen muss ohne
sie ein Token sein (RFC 6455 9.1: `""` oder `"a b"` sind 400, auch bei fremden Erweiterungen).

**Die Daten.** RSV1 auf dem ersten Rahmen heißt: die Nachricht ist komprimiert. RSV1 ohne die Erweiterung, auf einer
Fortsetzung oder einem Steuerrahmen ist 1002, RSV2 und RSV3 bleiben es immer. Gesendet wird DEFLATE bis zu einem
Sync-Flush, ohne die abschließenden `00 00 ff ff`; eine leere Nachricht ist das eine Byte `00` (RFC 7692 7.2.3.6). Beim
Empfang läuft jeder Rahmen gleich durch den Inflater (die komprimierten Bytes werden nicht gesammelt), am letzten
kommen `00 00 ff ff` dazu; danach muss der Inflater zwischen zwei Blöcken stehen, sonst endete die Nachricht mitten in
einem Block (1007). Nach einem Block mit BFINAL (7.2.3.4) geht es als neuer Strom weiter, der in das Fenster
zurückreichen darf, im selben Rahmen, im nächsten oder in der nächsten Nachricht; endet eine Nachricht genau nach einem
solchen Block, braucht sie keinen leeren Block mehr. Mit Kontextübernahme bleibt das Fenster
von Nachricht zu Nachricht, ohne wird es je Richtung nach jeder Nachricht geleert, wie ausgehandelt. Steuerrahmen gehen
nie komprimiert, Nachrichten unter `threshold` auch nicht (die Vorgabe 0 komprimiert alle). Kaputte DEFLATE-Daten sind
1007 wie bei Node; Python nimmt 1002.

**Grenzen gegen Bomben.** `max_message` zählt die entpackten Bytes: Der Inflater schreibt höchstens ein Byte über die
Grenze, dann ist Schluss (1009), ein MiB Nullen in einem KiB kostet also 4 KiB Speicher, nicht ein MiB. `max_frame` und
`max_fragments` zählen die Rahmen, wie sie kommen. `bytes_per_s` zählt auch, um wie viel jeder Rahmen beim Entpacken
wuchs, sobald er entpackt ist, jeder für sich (seine Ausgabe weniger seiner Bytes; ein Rahmen, der schrumpft, schreibt
späteren nichts gut) und geprüft, bevor der nächste drankommt, auch wenn mehrere zusammen ankamen
(`Decoder::next_charged`; DEFLATE packt bis gut 1000 : 1, ohne das wäre die Byte-Rate gegen Rechenarbeit
wirkungslos); wer mehr schickt, bekommt 1008. Das Wachstum eines Rahmens darf über den Stand des Eimers gehen, solange
er mindestens halb voll ist (eine Schuld, die die Rate abträgt): Eine Nachricht, die größer ist als der Eimer, scheitert
so nicht an sich selbst, und Rahmen, die im Mittel unter der Rate kommen, gehen durch. Bis zum Review galt das Wachstum
erst am Ende der Nachricht, auf einmal; eine Nachricht, die mehr als zwei Sekunden der Rate wuchs, scheiterte dann
immer. In der zweiten Runde wurde aus der Summe je Nachricht die Rechnung je Rahmen: vorher minderten die Bytes eines
frühen Rahmens ohne Ausgabe (leere Blöcke) die Rechnung eines späteren. Speicher je Verbindung: der Inflater (128 KiB Fenster, zusammen etwa 150 KB) ab der ersten komprimierten
Nachricht, die ankommt, der Deflater (etwa 330 KB Zustand, dazu Puffer, die mit der größten Nachricht wachsen: ihre
Eingabe in Stücken bis 288 KiB, die Ausgabe eines Stücks, die komprimierte Nachricht und ihre Rahmen) ab der ersten,
die geht. Ohne die Erweiterung keines von beiden.

**Fenster.** Der Strom-Encoder von `compress` hatte ein festes Fenster von 32 KiB. Er hat jetzt
`deflate::Encoder::with_window(level, bits)`: kein Treffer weiter als 2^bits Bytes zurück, und nur so viel Eingabe
bleibt liegen; so hält `netio` jedes ausgehandelte Fenster von 8 bis 15 Bits ein und lehnt kein Angebot ab. Der Decoder
liest mit seinen 32 KiB jedes kleinere Fenster. Die Suche nach Treffern wurde dadurch nicht langsamer (40 MB Text in
Stufe 1, 6 und 9 gleich schnell, dieselben Bytes), und der Ausgabepuffer des Encoders wächst jetzt mit dem größten
Stück, statt von Anfang an 256 KiB zu haben.

Gefunden im Review (Copilot): Ohne Kontextübernahme ruft jede Nachricht `Encoder::reset()`, und das schiebt die
Positionen des Encoders um 64 KiB weiter. Nach gut 32 766 kurzen Nachrichten basiert er die Positionen um; alte
Einträge der Hash-Ketten stehen dann nahe vor der neuen Eingabe, und ein Treffer dorthin las vor ihren Anfang: ein
Absturz, den ein Gegenüber mit `server_no_context_takeover` und einem Echo-Server auslösen konnte. Der Fehler steckte
schon vorher in `reset()`, erst WebSocket machte ihn von außen erreichbar. Jetzt reicht kein Treffer weiter zurück als
bis zum Anfang der Eingabe (dieselben Bytes, dasselbe Tempo); coretest und `nettest --test deflate` schicken 40 000 und
33 500 kurze Nachrichten mit Reset.

### Der Browser: der Worker hält die Sockets

Die App läuft im Browser in einem Web-Worker, und WebSocket gibt es in Workern. Deshalb behandelt `web/worker.js` die
Anfrage 32 (`REQUEST_WEBSOCKET`, die Id des Sockets als Id der Anfrage, ein Op-Byte: öffnen, Text, Binär, schließen)
selbst und schickt sie nicht zur Seite: ein Weg weniger. Die Ereignisse des Browsers gehen über einen eigenen Export
`jfgui_ws(id, art, länge)` mit den Bytes im Eingangspuffer nach Rust (`jfgui_event` nimmt keine Typen über `E_DROP`).
Ein Schwall von Nachrichten endet in einem `input()` über einen `MessageChannel` (kein Timer, also keine Drosselung auf
4 ms), und `plat::wake` lässt den Lauf der UI eine Runde drehen (`E_WAKE`). Ein eigener Ereignistyp war nicht nötig.

Eine URL `/pfad` meint den eigenen Server der Seite: Der Worker setzt beim Start `jfgui_PAGE_ORIGIN`, Rust baut daraus
`ws://` oder `wss://`. Die Berechtigung prüft `policy::net_host_allowed(host, port)` vor der Anfrage an den Host: der
Host so, wie er in der URL steht (ein Name, `localhost`, eine Adresse), gegen die Regeln von `net.connect`. Der
eigene Server der Seite (Host und Port ihres Ursprungs) braucht keine Regel, er hat die App ausgeliefert (vom Nutzer
entschieden am 18.11.2026); als Ursprung gilt, was der Worker beim Start meldet, ein `setenv` der App ändert ihn nicht. Der
Browser löst Namen selbst auf, es gibt also keinen Schritt dazwischen, den `plat` sehen könnte. Was ein Socket für die
App aufhebt, ist begrenzt (`WsLimits`: 1 MiB je Nachricht, 8 MiB in der Warteschlange); mehr schließt ihn, die App sieht
1009 in `close_info`.

Grenzen des Browsers: Eine Seite darf nur mit 1000 oder 3000 bis 4999 schließen. Wie viel der Browser noch zu senden
hat (`bufferedAmount`), sieht Rust nicht; `netchan` begrenzt deshalb, was das Spiel schickt, und nicht der Socket. Die
Sockets gehören dem Thread der App: Die Rechen-Worker des Builds mit Threads erreichen sie nicht.

### Antworten über UDP ohne `net.connect`

Ein Server über UDP antwortet Clients, deren Adressen er vorher nicht kennt. Bis zum 24.11.2026 prüfte `plat` jedes
`UdpSocket::send_to` gegen `net.connect`; ein Server mit PERMISSIONS brauchte `net.connect *:*`, nur um zu antworten, und
durfte damit auch überall hin verbinden (gefunden mit G7e Teil 2, unten). Jetzt gilt ([PERMISSIONS.md](PERMISSIONS.md),
„Network rules“): Ein UDP-Socket, dessen Adresse `net.listen` erlaubt, darf an jede Adresse senden, von der er in den
letzten 60 s ein Datagramm empfangen hat, ohne Regel in `net.connect`. Jede andere Adresse prüft weiter `net.connect`.
Ohne PERMISSIONS ändert sich nichts (alles ist erlaubt, der Socket führt keine Liste).

- **Welche Sockets.** Ein fester Port geht ohnehin durch die Prüfung von `net.listen`; ein Socket auf Port 0 braucht
  keine Regel (der eines Clients), antwortet aber nur, wenn eine Regel von `net.listen` seine Adresse mit Port 0 oder `*`
  deckt (still geprüft: keine Frage, kein PERMDENY). Der Client von `netchan` bindet `0.0.0.0:0` oder `[::]:0` und
  braucht keine Antworten: Er schreibt nur an seinen Server (`net.connect`).
- **Die Liste je Socket** (`plat::net::AnswerSet`): die Absender mit der Zeit ihres letzten Datagramms, in zwei
  Generationen zu je 512 Adressen. Ist die neue voll oder 60 s alt, wird sie die alte, die alte fällt weg. Eine Adresse
  gilt 60 s nach ihrem letzten Datagramm; Senden verlängert nichts. Höchstens 1024 Adressen, rund 50 KB.
- **Gefälschte Absender.** UDP beweist den Absender nicht: Wer Datagramme mit fremder Absenderadresse schicken kann, öffnet
  diesem Socket den Weg an diese Adresse, so wie jeder UDP-Server dem antwortet, der schreibt. Größer als 1024 Adressen
  wird die Liste dadurch nicht; eine Flut schiebt ältere Einträge hinaus, ihre Clients bekommen nach ihrem nächsten
  Datagramm wieder Antwort (ein Client von Spiel 1 schickt 60 je Sekunde, eine Flut müsste also über 1000 gefälschte
  Absender in 16 ms schicken, um ihn für einen Moment zu verdrängen). Dass die Antworten auf einen fremden Absender nicht
  größer sind als die Anfrage, sorgt der Handschlag von `netchan` (zustandsloses Cookie, [Handschlag über
  UDP](#handschlag-über-udp)).
- **Plugins.** Im Bereich eines Plugins (`policy::on_behalf`) braucht eine Antwort zusätzlich das `net.listen` des
  Plugins für die Adresse des Sockets.
- **Ziele.** Der Code liegt im gemeinsamen Teil von `net.rs` und gilt auf Windows, Linux, macOS, iOS und Android (dort seit
  AN2 mit dem Linux-Teil); der Browser hat kein UDP.

`apps/game1-server/PERMISSIONS` hat seitdem nur `net.listen *:*` und `net.connect localhost:*` (der eigene Client von
`--check`).

### Paketformat

Byte 0 ist `VERSION << 4 | Art` (Version 2 seit U3; Version 1 ohne Schlüssel liest niemand mehr), danach Little-Endian:

| Art | Richtung | Inhalt | Bytes |
| --- | --- | --- | ---: |
| CONNECT | Client → Server | Protokoll-Id u32, Nonce u64, größte Nutzlast des Clients u32 | 17, über UDP auf 96 aufgefüllt |
| CHALLENGE | Server → Client | Nonce u64, Zeit u32, MAC [16] | 29 (nur UDP) |
| RESPONSE | Client → Server | Protokoll-Id, Nonce, Zeit, MAC, Flags u8, Schlüssel [32], größte Nutzlast des Clients u32 | 70, auf 96 aufgefüllt (nur UDP) |
| ACCEPT | Server → Client | Nonce, Token u32, größte Nutzlast u16, Schlüssel [32], Bestätigung [16] | 63 |
| DENY | Server → Client | Nonce, Grund u8 (voll, Protokoll, Adresse, Schlüssel) | 10 |
| DATA | beide | Token u32, Folgenummer u16, Ack u16, Ack-Bits u32, Nutzlast | 13 + n, über UDP + 16 |
| RELIABLE | beide | wie DATA; die Nutzlast: Stücke des zuverlässigen Teilkanals (Id u16, Flags u8, Länge u16, Bytes) | 13 + n, über UDP + 16 |
| FRAGMENT | beide | wie DATA; die Nutzlast: Index u8, Anzahl u8, ein Stück einer unzuverlässigen Nachricht | 15 + n, über UDP + 16 |
| PUNCH | Peer → Peer | Intro u64, Flags u8 (vom Gastgeber, Antwort), MAC [16] unter dem Stanzschlüssel | 26 (nur UDP, nicht versiegelt) |
| RELAYED | Client ↔ Server | wie DATA; die Nutzlast: Intro u64, ein Paket der Verbindung zweier Peers | 21 + n, über UDP + 16 |
| DISCONNECT | beide | Token u32, Folgenummer u16, Grund u8 | 8, über UDP + 16 |

Eine Nachricht ist ein Paket: Der Kopf von DATA kostet 13 Bytes, über UDP kommt das Siegel mit 16 Bytes dazu, die
Nutzlast ist höchstens 1200 Bytes über UDP (einstellbar bis 1400: 1400 + 13 + 16 + 8 + 40 bleiben unter den 1500 von
Ethernet auch mit IPv6) und 64 KiB über WebSocket. Über WebSocket trägt jede binäre Nachricht ein Paket, das Token ist 0,
Schlüssel und Bestätigung des ACCEPT sind Nullen, nichts ist versiegelt. `packet::parse` liest genaue Größen, ohne
Allokation und ohne Panik; über UDP ist die Nutzlast von DATA, wie `parse` sie liefert, der Geheimtext mit dem Siegel.
RELIABLE (seit U10) teilt Folgenummern, Acks und Siegel mit DATA; DATA selbst blieb gleich, ein Kanal ohne zuverlässige
Nachrichten schreibt dieselben Bytes wie vorher (`gametest --netsum` blieb gleich). FRAGMENT (seit U28a, Art 9) ebenso;
eine Nachricht bis zu einer Nutzlast geht weiter als ein DATA, `gametest --netsum` blieb `4118995e45c0c067`.

Die größte Nutzlast des Clients in CONNECT und RESPONSE kam mit dem dritten Review: Der Server schickte bis zu seiner
eigenen Grenze, ein Client mit kleinerer verwarf das, und zuverlässige Stücke gingen ewig wieder (über WebSocket schloss
der Socket mit 1009). Jetzt schickt der Server einer Verbindung höchstens das Kleinere von beidem
(`ServerCore::max_payload(id)`). Das Feld steht hinter den Feldern von vorher, wo ein Client von vorher seine Auffüllung
(Nullen) oder nichts hat: 0 heißt „nicht angegeben“, der Server schickt dann wie vorher bis zu seiner Grenze.

### Handschlag über UDP

CONNECT (aufgefüllt) → CHALLENGE mit einem zustandslosen Cookie: die ersten 16 Bytes von HMAC-SHA256 über Adresse und
Port des Clients, seine Nonce und die Zeit in Sekunden, mit einem Schlüssel des Servers → RESPONSE (aufgefüllt) mit dem
Cookie und dem flüchtigen X25519-Schlüssel des Clients → ACCEPT mit einem Token, dem flüchtigen Schlüssel des Servers
und der Bestätigung, dass er dieselben Schlüssel abgeleitet hat ([Verschlüsselung](#verschlüsselung)). Für eine Adresse
merkt sich der Server nichts, bevor ihre RESPONSE beweist, dass sie dort empfängt; ein Cookie gilt 10 Sekunden und nur
für seine Adresse. Jede Antwort vor dem ACCEPT und das ACCEPT selbst sind kleiner als die Anfrage, die sie auslöste (29,
63 und 10 Bytes gegen 96): Ein gefälschter Absender bekommt weniger zurück, als geschickt wurde. `challenges_per_s`
(2000) begrenzt die Schlüsselarbeit: zwei X25519 je ACCEPT (drei mit statischem Schlüssel; gemessen 94 und 132 µs,
[Messwerte](#messwerte)), für alle Adressen zusammen und je Präfix (IPv4 /24, IPv6 /48) ein Sechzehntel davon. Gezählt
wird erst, wenn das Cookie stimmt, und erst nach den Grenzen für Verbindungen und Adressen; ein CONNECT kostet nichts
davon (eine HMAC, und zurück geht weniger, als kam). Bis zum dritten Review zählten CONNECT und RESPONSE zusammen
gegen ein Budget für alle: Eine Flut gefälschter CONNECTs drosselte neue Spieler. Eine neue RESPONSE von einer Adresse
mit Verbindung ersetzt die alte nur, wenn diese ruhig ist (eine Sekunde nichts Echtes von ihr, höchstens `timeout_ms`:
der Client hat neu gestartet); sonst bleibt sie ohne Antwort (`ServerStats::kept`). Vorher ersetzte jede gültige
RESPONSE die Verbindung, und wer auf dem Weg ein CHALLENGE für die Adresse sah, konnte sie beenden. Eine verlorene ACCEPT
wird auf die wiederholte RESPONSE (dieselbe Nonce, derselbe Schlüssel) noch einmal geschickt, als dieselben Bytes und
ohne neue Rechnung. Der Client
wiederholt CONNECT oder RESPONSE alle 100 ms bis `connect_ms`.

Über WebSocket schickt der Client CONNECT, der Server antwortet ACCEPT oder DENY; TCP hat die Adresse bewiesen. Eine
Verbindung ohne CONNECT schließt der Server nach `handshake_ms`.

### Verschlüsselung

Über UDP ist jedes DATA und DISCONNECT nach dem Handschlag mit ChaCha20-Poly1305 versiegelt (RFC 8439, `crypto::aead`):
die Nutzlast verschlüsselt, der Kopf davor (Art, Token, Folgenummer, Acks; bei DISCONNECT der Grund) mit ihr
authentisiert, das Siegel mit 16 Bytes dahinter. Auch Keep-alives sind versiegelt, denn ihre Acks entscheiden
`Delivered` und `Lost`. Entschieden am 18.11.2026 (immer verschlüsselt, flüchtige Schlüssel) und am 21.11.2026 (dazu ein
optionaler statischer Schlüssel des Servers).

- **Schlüssel:** Beide Seiten haben für jede Verbindung einen flüchtigen X25519-Schlüssel. Der Hash des Handschlags ist
  SHA-256 über eine Marke, die Protokoll-Id, die Nonce, die Flags und die öffentlichen Schlüssel (des Clients, der
  flüchtige des Servers, der statische, falls benutzt). Daraus und aus dh1 (flüchtig mit flüchtig) und dh2 (der
  flüchtige des Clients mit dem statischen des Servers) leitet HKDF-SHA256 je 32 Bytes ab: Client → Server, Server →
  Client und den Schlüssel der Bestätigung. Die Bestätigung im ACCEPT sind die ersten 16 Bytes von HMAC-SHA256 darüber
  über das ACCEPT davor (Nonce, Token, Nutzlast, Schlüssel des Servers); der Client nimmt kein ACCEPT, dessen
  Bestätigung nicht stimmt.
- **Statischer Schlüssel (wie Noise NK):** `ClientConfig::server_key` nennt den öffentlichen Schlüssel des Servers
  (`Server::set_static_key`, `public_key`). Dann setzt der Client `FLAG_STATIC_KEY`, dh2 geht in die Schlüssel ein,
  und nur wer das Geheimnis hat, kann ein stimmendes ACCEPT schicken: Ein anderer Server oder jemand auf dem Weg an
  seiner Stelle endet mit `Reason::ServerKey`, ein Server ohne statischen Schlüssel antwortet `DENY_KEY` (ebenso
  `ServerKey`). Ohne `server_key` schützen die flüchtigen Schlüssel gegen jeden, der nur mitliest, und gegen blinde
  Absender, aber nicht gegen jemanden auf dem Weg, der den Handschlag selbst beantwortet (in `nettest --test sim`
  geprüft: mit Schlüssel abgelehnt, ohne angenommen).
- **Nonce:** Jedes versiegelte Paket nimmt die nächste Paketnummer seiner Richtung (u64 ab 0; DISCONNECT eine eigene),
  die Folgenummer sind ihre unteren 16 Bit. Der Empfänger nimmt die Nummer, die der nach der größten bisher
  authentisierten am nächsten liegt (wie QUIC mit gekürzten Nummern, RFC 9000 A.3). So wiederholt sich unter einem
  Schlüssel keine Nonce, und ein altes Paket, das noch einmal kommt, scheitert am Siegel oder fällt dem Empfangsfenster
  von `conn.rs` als Duplikat oder zu alt zum Opfer, aber erst nach der Prüfung des Siegels.
- **Was mit falschen Paketen geschieht:** Ein Paket mit dem Token der Verbindung, dessen Siegel nicht stimmt, wird
  verworfen und gezählt (`Stats::forged`), sonst ändert sich nichts: keine Nachricht, kein Ack, keine Zeit, kein
  Trennen. Die Rate wird vorher geprüft, damit falsche Pakete nicht mehr Arbeit kosten als echte.
- **Vorwärtssicherheit:** Die flüchtigen Geheimnisse des Servers kommen aus einem Generator, dessen Zustand nach jedem
  Schlüssel durch einen Hash seiner selbst ersetzt wird (`seal::Generator`); das Geheimnis von `ServerCore::new` wird
  nicht behalten, nur ein Schlüssel für Cookies und Tokens, aus dem sich der Generator nicht ableiten lässt. Was später
  aus dem Speicher dringt, öffnet also keine früher aufgezeichnete Verbindung; auch der statische Schlüssel nicht (dh1
  bleibt). Schlüssel, Generator und flüchtige Geheimnisse werden beim Verwerfen genullt.
- **Was nicht geschützt ist:** Die Clients sind nicht authentisiert (das ist das Login des Spiels); wer auf dem Weg ist,
  kann Pakete verwerfen oder ein DENY fälschen. Über WebSocket hat der Kanal keine eigene Verschlüsselung; dort ist es
  `wss://`.

### Folgenummern und Bestätigungen

Jedes DATA-Paket hat eine eigene Folgenummer (u16, umlaufend) und bestätigt die neueste empfangene Nummer und die 32
davor als Bits. Beide Seiten merken sich 1024 Nummern zurück.

- **Empfangen (UDP):** Eine Nummer, die schon kam, oder eine, die älter als das Fenster ist, wird verworfen; alles Neue
  wird sofort geliefert, in der Reihenfolge des Eintreffens. Der Netcode sortiert selbst nach der Nummer.
- **Bestätigt:** `Delivered(seq)`, sobald ein Ack das Paket nennt; `Lost(seq)`, sobald die Acks mehr als 32 Nummern
  darüber hinaus sind, ohne es zu nennen. Jedes gesendete Paket endet genau einmal so (die geprüfte Bilanz in
  `nettest --test sim`). Ein Paket, das noch kommt, nachdem die Acks 32 weiter sind (Umordnung um mehr als 32 Pakete),
  heißt `Lost` und wird trotzdem geliefert. Läuft über UDP das Fenster von 1024 ohne Antwort voll, gilt das älteste
  offene Paket als verloren, auch ohne dass ein Ack an ihm vorbeizog (über WebSocket als geliefert, unten).
- **Ack-Pflicht:** Eine Seite, die nur empfängt, würde Pakete an den Bits vorbeiziehen lassen. Deshalb schickt eine
  UDP-Verbindung nach 16 empfangenen Paketen ohne eigenes sofort ein leeres DATA (`ACK_EVERY`). Ohne diese Regel kamen
  in der Simulation am Ende eines Schwalls falsche `Lost`.
- **Zuverlässig (WebSocket):** Der Transport ordnet und verliert nichts, also bestätigt ein Ack von n alles bis n.
  Nie `Lost`. Läuft das Fenster von 1024 ohne Antwort voll, gilt das älteste Paket als geliefert.
- **Umlaufzeit:** nur aus dem neuesten Ack (die Bits nennen ältere Pakete, deren Warten doppelt zählte), geglättet wie
  bei TCP (RFC 6298: 7/8 und 1/8, die Schwankung mit 3/4 und 1/4). Ein Ack reitet auf dem nächsten Paket der Gegenseite:
  Bei 60 Hz in beide Richtungen kommen bis zu 16 ms dazu.
- **Keep-alive:** ein leeres DATA nach `keepalive_ms` (100) ohne Senden; es trägt die Acks. Nichts empfangen seit
  `timeout_ms` (5000) beendet die Verbindung.

### Zuverlässige Nachrichten

Neben den Paketen, die der Netcode selbst bestätigt bekommt (`send`, `Delivered`, `Lost`), trägt der Kanal einen
zuverlässigen, geordneten Teilkanal ([`reliable.rs`](../lib/netchan/src/reliable.rs)): für große, seltene Daten (die
Karte, der volle Stand beim Beitritt), Chat, Ereignisse, die ankommen müssen. `send_reliable(message)` nimmt jede Größe
bis `max_message` (1 MiB); beim Empfänger kommt jede Nachricht genau einmal, ganz und in der Reihenfolge des Sendens
(`Reliable`), über UDP wie über WebSocket.

- **Stücke:** Eine Nachricht wird in Stücke von höchstens einer Nutzlast geschnitten, jedes mit einer eigenen Nummer (u16,
  umlaufend) und dem Flag „es folgt mehr“. Ein RELIABLE-Paket trägt eines oder mehrere; der Empfänger hält Stücke, die
  zu früh kommen (höchstens 512 KiB), und gibt ganze Nachrichten in Reihenfolge heraus.
- **Bestätigt:** über die Acks der Pakete. Ein Stück ist fertig, wenn ein Paket, das es trug, `Delivered` ist. Über UDP
  geht es wieder, wenn dieses Paket `Lost` ist oder bis zur Zeitgrenze kein Ack kam: Umlaufzeit, vierfache Schwankung
  (mindestens 10 ms) und die Ack-Verzögerung des Gegenübers wie die Probe-Zeitgrenze von QUIC, je Wiederholung
  verdoppelt, höchstens 1 s. Über WebSocket nie: Der Transport verliert nichts.
- **Acks kommen schneller:** Wer RELIABLE-Pakete empfängt, bestätigt nach zwei Stück oder spätestens nach 10 ms
  (`ACK_DELAY_US`), wie TCPs verzögertes Ack. Mit nur den Keep-alives (100 ms) lief die Zeitgrenze vor den Acks ab: Ein
  MiB ging ohne jeden Verlust 528 Stücke doppelt und brauchte 10,9 statt 6 s.
- **Tempo:** Die Stücke gehen aus einem Token-Eimer mit `reliable_bytes_per_s` (128 KiB/s, Stöße von zwei Sekunden),
  unter den 256 KiB/s, die der Server in der Vorgabe von einem Client nimmt. Höchstens 256 Stücke nach dem ältesten
  offenen sind unterwegs. Ein MiB braucht so 6 s, ohne dass der Server ein Paket verwirft. Ein Stück, das größer ist als
  der Eimer (unter 32 KiB/s mit Stücken von 64 KiB über WebSocket), geht, wenn der Eimer voll ist, und hinterlässt eine
  Schuld, die die Rate abträgt; bis zum dritten Review stand der Kanal dann für immer.
- **Grenzen:** `send_reliable` sagt `Size` (leer oder über `max_message`) und `Backlog` (mehr als
  `max_reliable_queued`, 4 MiB, warteten). Ein Gegenüber, das das Protokoll bricht (ein Stück, das nicht stimmt, eine
  Nachricht über `max_message`, zu viele Stücke vor ihrer Zeit), wird getrennt (`Reason::Protocol`). `max_message` muss
  auf beiden Seiten passen.
- **Was der Netcode davon sieht:** RELIABLE-Pakete haben Folgenummern wie Keep-alives; ihre `Delivered` und `Lost`
  kommen als Ereignisse wie deren. Unzuverlässige Nachrichten über einer Nutzlast gibt es seit U28a (unten); der Netcode
  von Spiel 1 schneidet seine Schnappschüsse weiter auf eine Nutzlast zu, er weiß, was davon fehlen darf.

### Unzuverlässige Nachrichten in Stücken

Seit U28a (05.12.2026, [`frag.rs`](../lib/netchan/src/frag.rs)). Entschieden am 05.12.2026: transparent in `send`, wie
ENet und GameNetworkingSockets es machen, keine eigene Methode.

- **Senden:** `send(message)` nimmt bis `max_unreliable` (Vorgabe 64 KiB, in `ServerConfig` und `ClientConfig`; 0 oder
  höchstens eine Nutzlast schaltet Stücke ab). Bis zu einer Nutzlast bleibt es ein DATA-Paket wie bisher; die Stücke
  richten sich nach der Nutzlast, die der Client nannte (`max_payload(id)`), auch wenn sie kleiner ist als der Platz, den
  ein Stück des zuverlässigen Teilkanals braucht. Darüber geht die
  Nachricht als 2 bis 255 FRAGMENT-Pakete (Art 9), jedes mit dem Kopf, den Folgenummern, Acks und dem Siegel von DATA, in
  der Nutzlast Index u8 und Anzahl u8, dann ein Stück von `Nutzlast − 2` Bytes (das letzte kürzer). Über UDP mit 1200
  Bytes sind das bis 305 490 Bytes je Nachricht, wenn `max_unreliable` so groß ist; bei kleiner Nutzlast begrenzen die 255
  Stücke vor `max_unreliable` (bei 600 Bytes 152 490, wenn `max_unreliable` mindestens so groß ist; mit den 64 KiB der
  Vorgabe gilt diese). Darüber hinaus sagt `send` `Size`, ebenso für eine leere
  Nachricht; bis U28a war es jede Nachricht über einer Nutzlast. `max_unreliable()` sagt, was `send` tatsächlich nimmt.
  Eine Nachricht bis zu einer Nutzlast geht als DATA, auch wenn `max_unreliable` kleiner ist; der Empfänger prüft sie nicht
  dagegen. `max_unreliable` begrenzt die Nachrichten in Stücken.
- **Eine Nachricht, ein Ereignis:** Die Stücke einer Nachricht werden in einem Zug geschrieben und haben deshalb
  aufeinanderfolgende Folgenummern; `send` gibt die des ersten zurück. Unter ihr kommen `Delivered` (wenn jedes Stück
  als geliefert gilt) oder `Lost` (sobald der Sender irgendeines der Stücke als verloren zählt, danach nichts mehr),
  genau eins je Nachricht, immer unter der Nummer des ersten Stücks; die Nummern der übrigen Stücke nennt kein Ereignis.
  Beides ist die Entscheidung des Senders über die Acks, keine Empfangsbestätigung der App: `Delivered` heißt, jedes
  Stück ist bestätigt oder, nur über WebSocket, mit vollem Fenster als geliefert entschieden (unten); die Grenzen des
  Gegenübers (unten) können die Nachricht trotzdem verworfen haben. `Lost` heißt, die Acks zogen an einem Stück vorbei
  oder, nur über UDP, das Fenster lief voll; gingen nur Acks verloren, hat der Empfänger die Nachricht trotzdem. Läuft
  das Fenster von 1024 ohne Antwort voll, gilt wie für einzelne Pakete ein offenes Stück ohne Ack als entschieden: über
  UDP als verloren, über WebSocket als geliefert (der Strom trägt es, solange die Verbindung hält). Endet die
  Verbindung vorher, endet die Nachricht ohne beides (`Disconnected`), wie ein einzelnes Paket, das noch offen war.
- **Empfangen:** Der Empfänger erkennt die Nachricht an der Folgenummer des ersten Stücks (Folgenummer − Index) und
  braucht keine eigene Id; Duplikate hat das Empfangsfenster schon verworfen. Fehlt ein Stück, fehlt die Nachricht: Sie
  kommt ganz als ein `Message` unter der Nummer des ersten Stücks oder gar nicht. Eine Nachricht aus n Stücken kommt also
  bei unabhängigem Verlust mit der n-ten Potenz der Chance eines Pakets an, solange alle Stücke binnen des Zeitlimits von
  einer Sekunde kommen und die Grenzen des Empfängers (unten) keine verdrängen (geprüft: die Zahl ganzer Nachrichten folgt (1 − p)^n, mit höchstens 10 Nachrichten in Stücken je
  Sekunde; kommen Stücke von mehr als 16 Nachrichten durcheinander, weicht eine, auch ohne Verlust).
- **Grenzen je Verbindung:** höchstens 16 Nachrichten im Bau und 4 × `max_unreliable` Bytes an Stücken, gezählt nach
  dem, was kam (für die angekündigte Anzahl wird nichts reserviert). Die älteste weicht, wenn eine neue keinen Platz hat;
  eine unvollständige Nachricht geht über UDP nach einer Sekunde (über WebSocket wartet sie, unten) oder sobald ihre
  erste Nummer hinter das Fenster von 1024 fällt
  (geprüft, sobald die neueste Nummer vorrückt, auch durch DATA: sonst traf nach einem Sprung der Nummern um mehr als das
  Fenster ein Rest von einst eine neue Nachricht mit derselben ersten Nummer, und beide mischten sich). Eine Nachricht über dem eigenen `max_unreliable` fällt ganz weg: ein ehrlicher Sender schneidet gleiche Stücke
  bis auf das letzte, also verrät schon ein Stück vor dem letzten, wie groß sie mindestens wird. Ausgehandelt wird
  nichts (das ACCEPT hat keinen Platz, und das Feld im CONNECT änderte den Handschlag); `max_unreliable` muss wie
  `max_message` auf beiden Seiten passen. Eine verworfene Nachricht merkt sich der Empfänger, aber begrenzt: die letzten
  64, bis ihr letztes mögliches Stück hinter das Fenster fällt (auch über das Zeitlimit hinaus: Stücke können bei 60
  Paketen je Sekunde noch 17 s später im Fenster kommen). Solange fallen ihre späteren Stücke weg, ohne sie neu
  anzufangen, und sie zählt einmal (`Stats::fragments_dropped`); ein Stück, das erst kommt, wenn 64 neuere verworfen
  sind, kann sie neu anfangen und ein zweites Mal zählen lassen. Ein Stück mit einer anderen Anzahl als die
  gemerkte bricht auch hier das Protokoll. Ein Stück einer Nachricht, deren erstes schon hinter dem Fenster liegt, fängt
  nichts an: Sie zählt sofort als verworfen.
- **Über WebSocket:** Passen die Stücke einer Nachricht nicht einmal in eine leere Warteschlange (`WsOptions::max_unsent`
  beim Client, `LINK_UNSENT` beim Server), sagt `send` `Size`, geprüft vor `Backlog`, zusammen mit leeren Nachrichten und
  denen über `max_unreliable()`; `Backlog` heißt nur noch, dass Wartendes im Weg ist und ein späterer Versuch passt.
  Vor `Connected` sagt `Client::send` `NotConnected` und prüft nichts davon (die Grenzen kommen mit der Verbindung).
  `max_unreliable()` sagt, was in eine leere passt. Dabei bleibt `CONTROL_ROOM` frei (64 KiB, höchstens ein Viertel der
  Warteschlange) für netchans eigene Pakete: Keep-alives, Acks, zuverlässige Stücke. Ein Paket davon, das nicht mehr in
  die Warteschlange passt, beendet die Verbindung; eine Nachricht, die sie bis aufs letzte Byte füllte, schloss sie beim
  nächsten Keep-alive. Im Browser sagt `unsent()` 0: Der WebSocket der Seite puffert selbst und meldet nichts, also
  kommt dort kein `Backlog`, und ein Schwall von Stücken wartet im Browser.
- **Kein Zeitlimit auf einem Strom:** Über WebSocket geht nichts verloren, und die Stücke kommen in Reihenfolge; eine
  Nachricht im Bau wartet auf ihr nächstes Stück, so lange es dauert (eine langsame Leitung kann mehr als eine Sekunde
  zwischen zwei brauchen). Vorher fiel sie nach einer Sekunde weg, und der Sender sah trotzdem `Delivered`. Vor der Prüfung geht beim Server, was der
  Kern schon für die Verbindung hält (etwa ein ACCEPT aus `wait()`), in die Warteschlange. Läuft ein Paket des Servers
  über die Raten oder die Nutzlast des Clients, beendet der Client die Verbindung (`RateLimit`, `Protocol`), wie der
  Server es mit einem Client tut: Ein still verworfenes Paket hinterließe eine Lücke, die die Acks des Stroms als
  geliefert zählen.
- **Und die Raten des Empfängers:** Jedes Stück zählt gegen `packets_per_s` und `bytes_per_s` des Empfängers, und ein
  dort verworfenes Stück verliert die Nachricht. Mit den Vorgaben des Servers (300 Pakete und 256 KiB je Sekunde, Stöße
  von 2 s) sind 64 KiB 55 Stücke und rund 67 KB, also höchstens etwa vier je Sekunde (geprüft: eine je Sekunde kommt an,
  acht je Sekunde verlieren Nachrichten). Über WebSocket beenden Stücke, die schneller kommen, als das Budget des
  Empfängers Platz hat (Stöße von 2 × `bytes_per_s` und 2 × `packets_per_s`, mit diesen Raten nachgefüllt; bei 600
  Bytes Nutzlast und 50 Paketen je Sekunde sind 64 KiB 110 Stücke gegen 100, wenn sie auf einmal kommen), die
  Verbindung; die Zahl der Stücke allein entscheidet das nicht; vor U28a bekam dieselbe Nachricht `Size`. Wer große Nachrichten schickt,
  hebt die Raten des Empfängers mit an.
- **Ältere Gegenüber:** FRAGMENT ist neu. Ein Gegenüber auf 0.2.2 verwirft die Stücke über UDP, also geht eine Nachricht
  über der Nutzlast, die dort vorher `Size` bekam, jetzt verloren; der Sender zählt sie, sobald die Acks an den Stücken
  vorbeiziehen (oder das Fenster volläuft), als `Lost`. Über WebSocket beendet ein Server auf 0.2.2 die Verbindung
  (`Protocol`), und die offene Sendung endet ohne beides; ein Client auf 0.2.2 verwirft die Stücke still und bleibt
  verbunden, ein späteres Ack kann die Nachricht beim neuen Server als `Delivered` zählen. Eine neue VERSION hätte jedes DATA
  geändert, und ausgehandelt wird nichts; Client und Server eines Spiels kommen aus derselben Version.
- **Gefunden im Review (CodeRabbit, Copilot):** Die Stücke an einen Client mit sehr kleiner Nutzlast richteten sich nach dem Platz
  des zuverlässigen Teilkanals (mindestens 6 Bytes) und wurden verworfen; der Rest einer Nachricht, deren erstes Stück
  hinter das Fenster fiel, fing sie neu an und zählte sie zweimal; über WebSocket bekam eine Nachricht, die nie passen
  konnte, für immer `Backlog`; die Kapazität `255 × Stück` lief auf 32 Bit über. In der zweiten Runde: Ein Stück mit
  anderer Anzahl als eine gemerkte, verworfene Nachricht trennte nicht; die Mindestgröße `(Anzahl − 1) × Stück` lief auf
  32 Bit über (jetzt in u64); `largest_within` suchte über die 255 Stücke hinaus, wo `wire_len` nicht monoton ist, und
  `max_unreliable()` nannte über WebSocket eine Größe, die `send` ablehnte; ein Rest einer Nachricht mischte sich nach
  einem Sprung der Nummern mit einer neuen; `Backlog` kam vor `Size`. In der dritten: Eine Kopie oder ein veraltetes
  Stück mit anderer Anzahl verwarf das Empfangsfenster, ohne die Anzahl zu prüfen; über WebSocket sagte `send` vor
  `Connected` für eine Nachricht über der leeren Warteschlange `Backlog` statt `NotConnected`; der Grenztest in `wschan`
  verwarf beim Wiederholen die Ereignisse des Servers. In der vierten (github-actions): Ein Client über WebSocket
  verwarf Pakete über seinen Raten still, und der Server zählte sie als geliefert; die Erinnerung an eine verworfene
  Nachricht endete schon mit dem Zeitlimit, und ein spätes Stück fing sie neu an. Danach (CodeRabbit auf #74): Die
  Erinnerung verglich Nummern auf dem Halbkreis, und nach einem Sprung der Nummern sah eine alte wie eine künftige aus
  und verwarf eine neue Nachricht mit derselben ersten Nummer; jetzt zählt der wirkliche Abstand (höchstens 255 voraus,
  unter dem Fenster zurück). Jedes, was sich auf 64 Bit nachstellen lässt, hat
  eine Prüfung in `frag` oder `wschan`, die ohne die Behebung scheitert.
- **Feindliche Gegenüber:** Ein Kopf, den kein ehrlicher Sender schreibt (Index ≥ Anzahl, Anzahl < 2, ein leeres Stück)
  oder eine Anzahl, die nicht zu den übrigen Stücken der Nachricht passt, bricht das Protokoll: getrennt
  (`Reason::Protocol`), wie beim zuverlässigen Teilkanal. Das gilt auch für eine Kopie oder ein veraltetes Stück, das das
  Empfangsfenster verwirft, solange der Empfänger die Nachricht kennt (im Bau oder als gemerkte verworfene; eine
  ausgegebene merkt er sich nicht). Eine Flut erster Stücke kostet höchstens die 16 Plätze und den
  Speicher oben, innerhalb der Raten des Servers.
- **Wofür:** Zustände, die selten kommen und veralten dürfen (ein großer Stand zwischendurch, ein Bild einer Kamera),
  ohne die Wartezeit des zuverlässigen Teilkanals. Für Schnappschüsse jedes Ticks ist eine Nutzlast weiter besser: Ein
  verlorenes Paket kostet dann einen Schnappschuss, nicht eine Nachricht aus vielen.

### Staukontrolle

Seit U28b (05.12.2026, [`cc.rs`](../lib/netchan/src/cc.rs), die Verlusterkennung in [`conn.rs`](../lib/netchan/src/conn.rs)),
über UDP; über WebSocket macht es TCP. Entschieden am 05.12.2026: NewReno wie in QUIC (RFC 9002 §7), für `send` nur
beratend, Durchsetzen als Option.

- **Bis U28b** sandte der zuverlässige Teilkanal mit festem Tempo (`reliable_bytes_per_s`, 128 KiB/s). Auf einer
  Leitung mit 64 kB/s gingen so 56 % seiner Pakete an der Warteschlange verloren (in `nettest --test cc` nachgestellt).
- **Fenster:** Jedes Paket mit Nutzlast (DATA, RELIABLE, FRAGMENT) zählt als unterwegs, bis ein Ack es nennt oder es als
  verloren gilt; leere DATA (Keep-alives, Acks) zählen nicht, wie die reinen Ack-Pakete von QUIC. Das Fenster beginnt mit
  min(10 × größtes Datagramm, max(14 720, 2 × größtes Datagramm)) Bytes (bei 1200 Bytes Nutzlast 12 290). Im Slow Start
  wächst es um jedes bestätigte Byte, danach um ein Datagramm je Fenster. Ein Verlust halbiert es, einmal je Erholungsphase
  (nur ein Paket, das nach ihrem Beginn ging, halbiert es wieder), nie unter zwei Datagramme. Gingen über drei
  Probe-Zeitgrenzen alle Pakete verloren und kam dazwischen kein Ack, ist das anhaltender Stau: das kleinste Fenster,
  dann wieder Slow Start bis zur Schwelle, die bleibt (wie RFC 9002 B.8; ist sie selbst das kleinste Fenster, wächst es
  von dort durch Congestion Avoidance). Ein einzelner Verlust wartet dafür auf einen zweiten, auch aus einem späteren
  Ack oder Tick. Es wächst nur, solange es den Sender begrenzt (RFC 9002 §7.8): Die 60 Pakete je Sekunde eines
  Spiels lassen es, wie es ist (geprüft).
- **Verlust:** Für die Staukontrolle und den zuverlässigen Teilkanal gilt ein Paket als verloren, wenn es hinter dem
  neuesten bestätigten Paket liegt und entweder drei Nummern oder mehr dahinter ist oder vor mehr als 9/8 der Umlaufzeit
  ging (sein Alter zur Zeit des Acks oder Ticks, der nachsieht; ohne ein neueres Ack gilt keines als verloren; RFC 9002
  §6.1); seine Stücke gehen sofort wieder (Fast Retransmit, vorher erst nach 32 Paketen oder der Zeitgrenze). Ist das
  Fenster danach noch voll, darf ein Paket mit genau diesen Stücken daran vorbei (RFC 9002 §7.3.2), neue warten. Kommt das Ack eines so verlorenen
  Pakets doch noch, gelten seine Stücke als angekommen. Das `Lost` der App bleibt, wie es war
  (die Acks 32 weiter): Für den Netcode ändert sich nichts. Ist bei vollem Fenster das Ack eines Stücks überfällig,
  gehen höchstens zwei Pakete als Proben daran vorbei (die Probe-Zeitgrenze von QUIC, RFC 9002 §6.2.4), dann keine bis
  zur nächsten Zeitgrenze, die sich verdoppelt, solange kein Ack kommt. Nur ein volles Fenster lässt Proben durch: Hat
  das Fenster Platz und ist nur der Pacer im Minus, wartet das nächste Paket auf seine Marken.
- **Umlaufzeit:** wie bisher geglättet, dazu die kleinste und die neueste Messung. Die Ack-Verzögerung des Gegenübers
  steckt darin (DATA hat kein Feld für sie, und das Format bleibt).
- **Pacing:** Der zuverlässige Teilkanal verteilt das Fenster über die Umlaufzeit, mit 1,25 × Fenster / Umlaufzeit (das N
  von QUIC), in Stößen bis 10 Datagramme plus 25 ms der Rate (und ein Paket darüber: wer noch Marken hat, darf senden):
  Wer 60-mal je Sekunde abfragt, erreicht die Rate trotzdem.
  Nur seine Pakete verbrauchen die Marken; `send` geht sofort.
- **Unzuverlässiges daneben:** DATA und FRAGMENT zählen ins Fenster, der zuverlässige Teilkanal weicht ihnen. Er behält
  aber immer die Hälfte des Fensters: Eine App, die mehr unzuverlässig schickt, als das Fenster erlaubt (`send` berät nur),
  hungert ihn nicht aus. Im ersten Entwurf stand er im Sturm (50 % Verlust) still, weil 600 Pakete je Sekunde des Tests das
  geschrumpfte Fenster allein füllten und nur noch Proben durchkamen.
- **Gefunden im Review (Copilot):** Bei vollem Fenster ging jedes überfällige Stück als Probe, also ein ganzes Fenster
  in einem Stoß. Anhaltender Stau griff nie: Der Test verlangte, dass das neueste bestätigte Paket vor dem ersten
  verlorenen ging, und es ging immer danach. Jetzt zählen alle Verluste seit dem letzten Blick (auch die, an denen die
  Acks vorbeizogen), und zwischen zweien darf kein bestätigtes Paket liegen. Beides hat eine Prüfung in `cc`, die ohne
  die Behebung scheitert. Die Behebung der Proben zeigte eine Lücke im TCP Reno des Tests: Es setzte seine Zeitgrenze bei
  jedem teilweisen Ack neu statt nur beim ersten (RFC 6582 3.2) und reparierte nach einem Schwall von Verlusten 20 s lang
  ein Loch je Umlauf; netchans Stöße hatten das verdeckt. Mit der Regel des RFC liegt netchan neben TCP auf sieben
  Leitungen von 0,5 bis 3 MB/s zwischen 0,84 und 1,23 (mit den alten Proben bei 3 MB/s 2,7). Seit beide Seiten genauer
  sind (netchan schickt ein Stück nicht wieder, weil ein älterer Versuch verloren ist; das TCP des Tests bestätigt ein
  Segment, das eine Lücke teilweise schließt, sofort), streut es auf neun Leitungen von 0,5 bis 4 MB/s zwischen 0,55 und
  1,79: Zwei Flüsse an einer Drop-Tail-Warteschlange ohne SACK hängen stark von der Phase ab, in der ihre Verluste
  fallen. Mit dem Paket am vollen Fenster vorbei und der Erholungsphase nach Paketnummern (Reviews von #72 und #74)
  gemessen auf 0,5 MB/s / 20 und 40 ms, 1 MB/s / 20, 40 und 80 ms, 2 MB/s / 40 und 80 ms, 3 und 4 MB/s / 80 ms: 3,59,
  1,40, 1,46, 1,00, 1,22, 1,05, 0,90, 0,77 und 0,90 (davor 3,23, 1,65, 1,61, 1,05, 1,25, 0,94, 0,70, 0,55 und 1,30). Die
  kleinste Leitung (ein Puffer von 20 KB, 13 Segmente) liegt schon vorher außerhalb des Bandes [0,5; 2], netchan nimmt
  dort mehr als TCP Reno; geprüft werden die drei Leitungen der Tabelle.
- **Gefunden im Review (github-actions):** Ein Paket, das früh als verloren galt, vergaß der zuverlässige Teilkanal; kam
  sein Ack doch noch, schickte er die Stücke trotzdem wieder (bei Umordnung ständig). Proben gingen auch an einem Pacer
  im Minus vorbei, nicht nur an einem vollen Fenster. Beides hat eine Prüfung in `cc`, die ohne die Behebung scheitert.
- **Gefunden im Review (CodeRabbit, auf #74):** Ein einzelner Verlust eines Acks und einer eines späteren Ticks trafen
  sich nie, also kein anhaltender Stau (geprüft: zwei Blicke, ein Verlust je Blick). Das TCP Reno des Tests maß nach
  einem Go-back-N die Umlaufzeit an wiederholten Segmenten, gegen die Regel von Karn; es misst jetzt nur Segmente, die
  zum ersten Mal gehen. In der nächsten Runde: Eine Prüfung mit zwei nahen Verlusten vergaß sie, und ein dritter später
  fand keinen Anfang mehr; ein Verlust, dessen Ack spät kam, blieb Grenze eines Zeitraums; ein spätes Ack eines früh
  verlorenen Pakets beendete die Proben nicht; der Verlust eines älteren Versuchs machte ein Stück noch einmal fällig,
  das sein Zeitlimit schon wieder geschickt hatte. Jedes hat eine Prüfung in `cc`, die ohne die Behebung scheitert. Das
  TCP des Tests bestätigt ein Segment, das eine Lücke teilweise schließt, jetzt sofort (RFC 5681 4.2), und der zweite
  netchan-Fluss beginnt erst, wenn der erste 5 s allein war. Danach im TCP des Tests: Ein zweites Ablaufen der
  Zeitgrenze für dasselbe Segment senkte die Schwelle erneut, und `recover` fiel nach dem Go-back-N zurück (RFC 5681
  3.1, RFC 6582); der Test des späten Acks prüft auch die leere Warteschlange, das Fuzzing die Invarianten des Fensters
  nach jedem Schritt. Danach: Nach einer langen Lücke ohne Acks (33 000 Pakete)
  blieben das neueste bestätigte Paket und der Anfang der Suche auf dem Halbkreis stehen, und Verluste wurden nicht mehr
  gefunden; beide gehen jetzt höchstens ein Fenster zurück. Danach: Nach genau 65 536 Paketen ohne Ack und ohne Tick
  waren der Anfang der Suche und die nächste Nummer wieder gleich (er wird jetzt schon beim Schreiben höchstens ein
  Fenster zurück gehalten); ein Ack eines Pakets, das schon als verloren entschieden war, galt nicht als Grenze eines
  Zeitraums; ein Verlust am ältesten Platz des Fensters (genau 1024 hinter der nächsten Nummer) fiel aus der Suche nach
  anhaltendem Stau. Jedes hat eine Prüfung in `cc`, die ohne die Behebung scheitert. Im Test: Der Engpass rechnet die
  Abgangszeit eines Pakets erst, wenn es an der Reihe ist (ein Ratenwechsel trifft auch die wartenden), das TCP des Tests
  hat eine eigene Prüfung für zwei Zeitgrenzen und ein spätes Ack, zwei netchan-Flüsse müssen zusammen die Leitung
  nutzen, das Spiel neben einem Transfer verlangt auch dessen Rate, und `reltest` misst bis zur letzten ersten
  Zustellung. Ein Slow Start mit höchstens einem Segment je Ack (RFC 5681 streng) brachte bei 3 MB/s und 80 ms das
  Verhältnis 2,19 statt 0,55; das TCP des Tests bleibt bei der Byte-Zählung mit L = 2 Segmenten (RFC 3465 2.2), wie
  verbreitete Stacks zählen. Danach: Nach einem Verlust bei vollem Fenster ging das verlorene Stück erst mit der
  Zeitgrenze einer Probe wieder (jetzt ein Paket an dem Fenster vorbei); die zweite Runde von Proben kam schon nach einer
  Zeitgrenze statt nach zweien; ein Paket, das im Tick der ersten Messung der Umlaufzeit ging, zählte nicht für
  anhaltenden Stau (die Grenze ist jetzt die volle Paketnummer); ein gemerkter Verlust galt nach einem Umlauf auch für
  ein anderes Paket derselben Nummer (er gehört jetzt zu seiner vollen Nummer); das späte Ack eines Pakets, das die Bits
  schon als verloren entschieden hatten, beendete die Proben nicht; die Erholungsphase unterschied Pakete nach der Zeit,
  ein Paket im Tick ihres Beginns zählte zur alten (jetzt nach der vollen Paketnummer); ein zweites `with_congestion`
  begann eine neue Zählung der Bytes unterwegs. Danach: Das Paket, das den Platz eines entschiedenen übernahm, gehörte
  zur Erholungsphase, die diese Entscheidung begann (die Grenze war die Nummer danach); die Schwelle für anhaltenden Stau
  hatte eine eigene Formel ohne die Untergrenze der Probe-Timeouts (jetzt 3 × `reliable::rto_us`); die Pause vor der
  nächsten Runde von Proben lief ab dem Beginn der Runde statt ab der letzten Probe; war ein Lauf von Verlusten anhaltender
  Stau, fiel ein späterer Lauf (nach einem bestätigten Paket) mit weg, der die Schwelle noch nicht erreicht hatte. Jedes
  hat eine Prüfung in `cc`. Ein Platz, den ein neues Paket übernimmt, legt keinen Verlust für den anhaltenden Stau mehr an
  (der Eintrag passte nie und wuchs bis zum nächsten Blick). Die
  Fairness misst den Goodput mit den Köpfen der Pakete, Wiederholungen zählen nicht. Danach: Das neueste bestätigte Paket blieb nach einem vollen Umlauf der Bezugspunkt (ein
  Ack von 65 535 zählte 65 533 zu früh als verloren; es verfällt jetzt beim Schreiben, sobald es das Fenster verlässt).
  Im Test: Ein Paket auf der Leitung behält die Abgangszeit, die es bekam, als es an der Reihe war (eigene Prüfung), und
  das Spiel neben dem Transfer zählt im selben Zeitraum wie der Transfer.
- **Was die App sieht:** `congestion()` am Client und `congestion(id)` am Server: Fenster, Bytes unterwegs, die Rate des
  Pacings, Umlaufzeit und kleinste Umlaufzeit, Slow Start, Zahl der beantworteten Verluste und der verlorenen Pakete. Ein
  Spiel kann daran die Größe oder Rate seiner Schnappschüsse ausrichten. `congestion_limits_send` (Vorgabe aus) lässt
  `send` `Error::Congested` sagen, wenn die Nachricht das Fenster überschreiten würde und schon etwas unterwegs ist (eine
  allein darf größer sein als das Fenster). Standardmäßig verweigert `send` nie: Zufälliger Verlust (rauer Funk) ließe
  das Fenster schrumpfen und das Spiel Eingaben verlieren; so bleibt auch `gametest --netsum` `4118995e45c0c067`.
- **Grenzen bleiben:** Über allem gilt `reliable_bytes_per_s` (die Grenzen des Servers, Vorgabe 128 KiB/s unter seinen
  256 KiB/s je Client) und das Fenster von 256 Stücken (der Puffer des Empfängers). `congestion: false` in den Configs
  schaltet die Staukontrolle ab und lässt nur das feste Tempo von vorher (für ein bekanntes LAN, und zum Vergleich in den
  Tests).
- **Zufälliger Verlust:** NewReno nimmt jeden Verlust als Stau, wie TCP. Bei 20 % Verlust schafft der Teilkanal so einige
  kB/s, im Test gleich viel wie ein TCP Reno; vorher ging dort das feste Tempo durch. Wo Verlust nicht Stau bedeutet und die
  Leitung bekannt ist, bleibt `congestion: false`.

### NAT-Traversal

Seit U28c (05.12.2026, [`rendezvous.rs`](../lib/netchan/src/rendezvous.rs), [`host.rs`](../lib/netchan/src/host.rs)).
Entschieden am 05.12.2026: Stanzen und Weiterleiten über einen netchan-Server als Rendezvous (wie ICE mit TURN, aber ohne
SDP und ohne fremde Server), kein STUN nach RFC 8489.

- **Ein Socket für alles:** `Host` (ohne Ein- und Ausgabe `HostCore`) hat einen UDP-Socket mit einem `ServerCore` für
  Gegenüber, die kommen, und `ClientCore`s für Verbindungen, die gehen: zum Rendezvous und zu einem Peer. Weil es derselbe
  Socket ist, gilt die Zuordnung des NAT, die das Rendezvous sieht, auch für den Peer, solange das NAT unabhängig vom Ziel
  zuordnet; ein symmetrisches NAT gibt dem Peer eine andere, die das beantwortete PUNCH findet (unten). Ein PUNCH geht ans
  Stanzen. Sonst entscheiden Art und Token unter den Verbindungen der Absenderadresse, die nicht geendet haben:
  CHALLENGE, ACCEPT und DENY an die mit der Nonce des Handschlags (sonst die neueste), ein Paket mit Token an die mit
  diesem Token; CONNECT, RESPONSE und fremde Token an den Server. So
  verbindet eine neue Verbindung zur selben Adresse, und ein Peer, der von der Adresse einer ausgehenden Verbindung kommt,
  erreicht den Server. `Host::flush` schickt auch, was über `core()` an eine Verbindung oder den Server ging
  (`HostCore::pump`), und der Lese-Thread nimmt jedes Datagramm bis zur Größe eines Pakets. `Host::register` meldet die
  Adresse des Sockets, an 0.0.0.0 oder :: die Adressen der Schnittstellen (`Host::lan_addrs`, ohne Loopback und
  IPv6-Link-Local, höchstens vier). Eine Verbindung, die endet, geht nach ihrem letzten Ereignis (`link(id)` ist dann
  None); eine, die die App selbst beendet, fällt nicht auf das Rendezvous zurück. Eine direkte Verbindung behält die
  Nutzlast aus `HostConfig::peer`, nur die weitergeleitete hält sich an den Raum aus dem INTRO (der Test schickt hinter
  einem Rendezvous von 300 Bytes direkt 1000 Bytes in einem Paket, ohne Stücke, und bei einem Host, der weiterleiten
  darf, 1200 Bytes direkt). Eine WHOAMI, deren SEEN nicht in die Warteschlange passt, wird beantwortet, sobald sie Platz
  hat; eine, deren SEEN nie passen kann (größer als `reliable::CONTROL_MAX` oder `max_reliable_queued`, oder der Client nimmt
  nichts über den Kopf eines Stücks), wird aufgegeben und in `ServerStats::unanswered` gezählt. Ein INTRO, das nicht in
  die ganze Warteschlange passt, ist `Unsupported`. RELAYED über einen Strom ist `Unsupported` (der Server beendet einen
  Strom, der eines trägt). Ein gültiges PUNCH nach `punch_ms` führt zur Weiterleitung, auch wenn es vor dem Tick kommt,
  der darüber entschiede. Ein direkter Versuch, der noch verbindet, behält seinen Eintrag gegen neue Vorstellungen, damit
  der Rückfall auf das Rendezvous ihn findet; ein Eintrag gilt erst als beschäftigt, wenn `send_relayed` ein Paket
  angenommen hat. Kontrollnachrichten (INTRO, SEEN, REGISTER) haben auf beiden Seiten eine eigene Grenze
  (`reliable::CONTROL_MAX`, 1 KiB) statt `max_message` der App: Ein Client mit `max_message` 32 beendete die Verbindung
  beim INTRO (`Protocol`). Das Budget eines Paars zahlt nur für Pakete, die weitergehen (ein zu großes nahm es vorher).
  Der erste PUNCH geht sofort, auch kurz nach dem Nullpunkt der Uhr (er wartete 50 ms ab null und verpasste eine kurze
  `punch_ms`). Geprüft auch: ein falscher Schlüssel auf direktem Weg ohne Weiterleitung (`ServerKey`, nie verbunden),
  das Aufräumen der Vorstellungen je Rolle. Ein Rendezvous auf 0.2.2 nimmt den Handschlag eines neuen Clients, beendet
  die Verbindung aber bei der ersten Kontrollnachricht (WHOAMI, REGISTER: `Protocol`): erst das Rendezvous
  aktualisieren. WHOAMI bei 5 Bytes Nutzlast ist auch über einen Strom
  `Unsupported`. Ein Eintrag einer Vorstellung, deren Rendezvous-Verbindung endete, macht Platz für eine neue, auch wenn
  er gerade weitergeleitet hat; ein RELAYED, das ein Peer verwirft (der Gast hat nur eine direkte Verbindung), hält den
  Eintrag nicht beschäftigt und zählt nicht als `relayed_in`. In der Matrix werden die Nachrichten Byte für Byte mit
  den gesendeten verglichen, und jede zuverlässige muss genau einmal kommen; hinter einem NAT müssen sich die Peers über
  ihre LAN-Adressen treffen.
- **Kontrollnachrichten** laufen über die bestehende Verbindung zum Server (über UDP versiegelt; über einen WebSocket
  nicht von netchan, dort schützt sie nur TLS, wenn die Verbindung `wss://` ist), als zuverlässige Nachrichten mit
  dem neuen Flag 2 an jedem Stück. Sie sind geordnet, wiederholt und unter der Staukontrolle, die App sieht sie nicht.
  Eine Nachricht, deren Stücke beim Flag nicht übereinstimmen, bricht das Protokoll; eine unbekannte Art wird
  übergangen (für spätere Versionen).
  - WHOAMI → SEEN: die Adresse, die der Server sieht, wie STUN. Nimmt eine Seite keine Nutzlast über den Kopf eines
    Stücks hinaus (5 Bytes und weniger), sagt der Client `Unsupported`, und der Server reiht kein SEEN ein, das nie
    ankäme; ebenso eines über `reliable::CONTROL_MAX` oder `max_reliable_queued` (nicht `max_message`: Kontrollnachrichten
    haben ihre eigene Grenze).
  - REGISTER: bis zu vier LAN-Adressen und der öffentliche statische Schlüssel des Gastgebers.
  - INTRO: die Id der Vorstellung, die Rolle, ein frischer Stanzschlüssel, der Raum für eine weitergeleitete Verbindung,
    die öffentliche und die LAN-Adressen des anderen, für den Gast dazu der Schlüssel des Gastgebers.
- **Vorstellen:** Wer wen trifft, entscheidet die App des Servers (eine Lobby): `ServerCore::introduce(host, guest)`
  oder `Server::introduce`. Nur zwei UDP-Clients; ein WebSocket kann nicht stanzen (`Unsupported`). Ein Client ist in
  höchstens acht Vorstellungen zugleich: Eine neue verdrängt seine älteste untätige. Untätig ist eine, die älter ist als
  `intro_grace_ms` (Vorgabe 10 s: so lange kann der Gast noch auf das Rendezvous zurückfallen; die Frist zählt ab der
  Vorstellung, das Fenster des Gasts ab dem Eintreffen des INTRO, sie soll also über `punch_ms` plus `connect_ms` des
  Gasts und der Laufzeit liegen, mit den Vorgaben 3 s + 5 s) und, falls sie je etwas
  weiterleitete, seit 5 s nichts mehr; eine, die nie etwas weiterleitete, ist es also schon nach `intro_grace_ms`. Ist
  keine untätig, sagt `introduce` `Backlog`. Als weitergeleitet zählt nur ein Paket, das der
  Server tatsächlich weitergab. Reicht die Nutzlast eines der beiden oder des Rendezvous nicht für einen weitergeleiteten
  Handschlag (`MIN_RELAY_PAYLOAD`, 104 Bytes) oder für ein Stück des INTRO, oder passt das INTRO nie (größer als
  `reliable::CONTROL_MAX` oder `max_reliable_queued`; `max_message` begrenzt es nicht), sagt `introduce` `Unsupported`.
  Hat die Warteschlange eines der beiden gerade keinen Platz dafür, sagt es `Backlog` (später noch einmal versuchen):
  Dann bekommt keiner eines. Getrennt verliert ein Client alle (`ServerCore::intros` zählt, was der Server hält). Der Host
  hält höchstens 64 Vorstellungen und verdrängt dabei keine, über die gerade weitergeleitet wird.
- **Stanzen:** Beide schicken alle 50 ms ein PUNCH (26 Bytes, die MAC sind die ersten 16 Bytes von HMAC-SHA256 unter
  dem Stanzschlüssel über die Id und die Flags) an jede Adresse des anderen. Ein PUNCH, das ankommt, wird einmal dorthin
  beantwortet, woher es kam: an eine Zuordnung, die der Server nicht sehen konnte, die eines symmetrischen NAT für diesen
  Peer, wie ein peer-reflexiver Kandidat in ICE. Jede Seite öffnet ihr NAT mit ihren eigenen PUNCH. Der Gast nimmt die
  erste Adresse, von der ein gültiges PUNCH kommt, und verbindet sich dort mit dem gewöhnlichen Handschlag. Dabei ist der
  statische Schlüssel des Gastgebers gepinnt, ein anderer an dieser Adresse endet mit `ServerKey`.
- **Weiterleiten (wie TURN):** Kommt binnen `punch_ms` (3 s) kein PUNCH, oder endet die direkte Verbindung, bevor sie
  stand (ein wiederholtes PUNCH führte den Gast woandershin, der Schlüssel stimmte nicht, die Zuordnung änderte sich),
  verbindet sich der Gast einmal über den Server, sofern `HostConfig::relay` an ist und seine Verbindung zum Rendezvous
  noch besteht (sonst bleibt es bei keiner Verbindung). Seine Pakete fahren in RELAYED auf seiner eigenen Verbindung zum
  Server, mit deren Siegel, Folgenummern und Acks. Der Server prüft, dass die Vorstellung die des Absenders ist, und
  schickt sie auf der Verbindung des anderen weiter, unter `relay_bytes_per_s` je Vorstellung (Vorgabe 64 KiB/s, 0 heißt
  keine Weiterleitung) und den Raten der Clients. Darin liegt die Verbindung der Peers selbst, Ende zu Ende versiegelt
  unter Schlüsseln, die der Server nicht hat, sofern der Gast den Schlüssel des Gastgebers pinnt. Dieser Schlüssel kommt
  selbst im INTRO des Rendezvous: Gegen ein Rendezvous, das lügt, schützt die Weiterleitung nichts, und ein Gast ohne
  Schlüssel (kein REGISTER) traut ihm ganz. Der `ServerCore` des Gastgebers sieht den Gast unter `relay_addr(intro)`,
  einer Adresse aus 100::/64 (RFC 6666, nur zum Verwerfen): nie eine echte. RELAYED kostet 37 Bytes (Id, Kopf und Siegel
  der Verbindung zum Server); eine weitergeleitete Verbindung hält sich deshalb an den Raum aus dem INTRO: Der Gast
  bietet dem Server des Gastgebers höchstens diesen Raum an und sendet höchstens ihn, auch wenn der Server mehr nimmt.
  Direkte Verbindungen und der Server des Gastgebers behalten ihre Nutzlast (bis zum Review deckelte ein Host, der
  weiterleiten darf, alle auf 1163 Bytes). Ein Peer nimmt RELAYED einer Vorstellung nur vom Rendezvous an, das sie gemacht hat. Für das
  Budget der Handschläge ist jede Adresse aus 100::/64 ein eigenes Präfix, sonst teilten sich alle weitergeleiteten Gäste
  eines; ein Datagramm aus dem Netz mit einer solchen Adresse ist gefälscht und fällt weg.
- **Was ein NAT daraus macht** (RFC 4787, geprüft in `nettest --test nat`): Mit unabhängiger Zuordnung (Full Cone,
  Restricted, Port-Restricted) treffen sich die Peers immer direkt. Ein symmetrisches NAT trifft ein Full Cone oder
  Restricted über das beantwortete PUNCH, ein Port-Restricted oder ein zweites symmetrisches nur über den Server. Hinter
  demselben NAT treffen sie sich über die LAN-Adressen, mit und ohne Hairpinning.
- **Was es schützt und was nicht:** Ein PUNCH beweist, dass sein Absender den Schlüssel der Vorstellung hat. Ein
  aufgezeichnetes, von woanders wiederholtes PUNCH kann den Gast nur an die falsche Adresse führen; dort scheitert der
  gepinnte Schlüssel, und der Gast nimmt den Weg über den Server (geprüft mit jemandem in der Mitte, der einen eigenen
  Schlüssel hat). Ohne REGISTER des Schlüssels verbindet sich der Gast nur über das Rendezvous: Eine direkte Verbindung
  könnte den Gastgeber nicht pinnen, und ein wiederholtes PUNCH führte ihn zu jedem. Dann schützt, dass er dem
  Rendezvous traut. Der `server_key` aus `HostConfig::peer` gilt für Peers nicht (oft ist es der des Rendezvous).
- **Berechtigungen:** Der Gastgeber stanzt an Adressen, die ihm noch nicht schrieben. `plat::net` lässt das ohne
  `net.connect` nicht zu ([Antworten über UDP ohne `net.connect`](#antworten-über-udp-ohne-netconnect)); eine App mit
  PERMISSIONS, die Peers verbindet, braucht deshalb `net.connect` für sie (in der Regel `*:*`). Eine Regel „vom
  Rendezvous vorgestellte Adressen“ wäre Sache von `plat::policy` und ist nicht gebaut.
- **Gefunden im Review (Copilot):** RELAYED einer Vorstellung kam auch über einen anderen Server an, der ihre Id kannte.
  Ein Datagramm ging an die erste Verbindung seiner Adresse, auch an eine geendete, und das CONNECT eines Peers von der
  Adresse einer ausgehenden Verbindung an diese. Hinter einem Rendezvous mit kleiner Nutzlast sandte der weitergeleitete
  Gast größere Pakete, als es tragen konnte, und `send_relayed` verwarf sie. Der Lese-Thread von `Host` verwarf Antworten
  auf eine Verbindung, deren `max_payload` größer war als die Configs des Hosts, und `flush` schickte nicht, was über
  `core()` gesendet war. Der Test der gefälschten PUNCH schickte sie vor dem INTRO, wo jedes PUNCH ohne Prüfung der MAC
  wegfällt. Jedes hat eine Prüfung in `nat` oder `udp`, die ohne die Behebung scheitert.
- **Gefunden im Review (CodeRabbit, auf #74):** Ein Schlüssel, den die App später am Server des Hosts setzte, wurde nicht
  gemeldet (eine Kopie aus `new`). Antworten auf einen Handschlag gingen an die neueste Verbindung der Adresse statt an
  die mit ihrer Nonce. Eine direkte Verbindung hielt sich an den Raum des Rendezvous. Eine Verbindung, die die App
  beendete, fiel auf das Rendezvous zurück, und beendete Verbindungen blieben für immer. Ein SEEN, das nicht in die
  Warteschlange passte, fiel weg. Eine Vorstellung galt schon als weiterleitend, wenn der Server das Paket danach
  verwarf. Ein Rendezvous mit zu kleiner Nutzlast stellte vor, und dann kam nichts. Jedes hat eine Prüfung in `nat`, die
  ohne die Behebung scheitert; dazu ein falscher, gemeldeter Schlüssel, an dem die weitergeleitete Verbindung scheitert.
  In der nächsten Runde: Kontrollnachrichten bei einer Nutzlast, die kein Stück trägt (der Client meldete `Ok`, das SEEN
  kam nie); dazu schärfere Prüfungen (beide Seiten sehen denselben Weg, doppelte Nachrichten scheitern, die verworfenen
  RELAYED sind gezählt, 103 Bytes geben genau `Unsupported`, die LAN-Adressen gehören einer Schnittstelle).
- **Gefunden im Review (github-actions):** Eine neue Vorstellung verdrängte eine, über die ein Spiel lief (beim Server
  nach acht, beim Host nach 64). `introduce` konnte dem Gastgeber sein INTRO schicken und dann für den Gast scheitern.
  Die Ids der Vorstellungen getrennter Clients blieben in einer Liste, die ohne Grenze wuchs. Ein Gast ohne Schlüssel
  des Gastgebers verband sich direkt und ungepinnt. Alle weitergeleiteten Gäste teilten sich ein Präfix im Budget der
  Handschläge. An 0.0.0.0 meldete `register` keine LAN-Adresse. Auch hier scheitert jede Prüfung ohne die Behebung.

### Grenzen

| Grenze | Vorgabe | wo |
| --- | --- | --- |
| Rahmen, Nachricht (WebSocket) | 1 MiB, 1 MiB; 4096 Rahmen je Nachricht | `ws::Limits` |
| Nachrichten und Bytes je Sekunde (WebSocket) | 2000, 16 MiB; Stöße von zwei Sekunden | `ws::Limits` |
| Leerlauf, Ping, Handschlag, Schreiben | 60 s, 20 s, 10 s, 10 s | `ws::Limits` |
| permessage-deflate (WebSocket) | aus; `max_message` zählt entpackt, `bytes_per_s` auch das Wachstum beim Entpacken; Fenster 8 bis 15 Bits | `ws::Deflate`, `ws::Limits` |
| Verbindungen je Acceptor | 1024 | `ws::Limits` |
| Nutzlast UDP / WebSocket | 1200 (höchstens 1400) / 64 KiB | `ServerConfig`, `ClientConfig` |
| Zuverlässige Nachricht, Wartendes, Tempo | 1 MiB, 4 MiB, 128 KiB/s | `ServerConfig`, `ClientConfig` (`max_message`, `max_reliable_queued`, `reliable_bytes_per_s`) |
| Stücke unterwegs, früh gekommene beim Empfänger | 256, 512 KiB | `reliable::WINDOW`, `reliable::EARLY_MAX` |
| Unzuverlässige Nachricht in Stücken | 64 KiB (`max_unreliable`), höchstens 255 Stücke | `ServerConfig`, `ClientConfig`, `frag::MAX_PIECES` |
| Nachrichten im Bau beim Empfänger, ihr Speicher, ihr Zeitlimit | 16, 4 × `max_unreliable`, 1 s (nur UDP) | `frag::SLOTS`, `frag::FRAG_TIMEOUT_US` |
| Rendezvous: weitergeleitete Bytes je Vorstellung, Vorstellungen je Client, LAN-Adressen, Stanzen | 64 KiB/s (`relay_bytes_per_s`), 8, 4, alle 50 ms bis `punch_ms` (3 s) | `ServerConfig`, `rendezvous.rs`, `HostConfig` |
| Staukontrolle (UDP): Anfangsfenster, kleinstes Fenster, Pacing | 10 Datagramme (höchstens 14 720 Bytes), 2 Datagramme, 1,25 × Fenster / Umlaufzeit; an (`congestion`), `send` nur beratend (`congestion_limits_send`) | `cc.rs`, `ServerConfig`, `ClientConfig` |
| Pakete und Bytes je Sekunde je Client | 300, 256 KiB (UDP: verworfen; WebSocket: getrennt) | `ServerConfig` |
| Verbindungen je Server, je Adresse | 64, 16 | `ServerConfig` |
| Schlüsselarbeit der Handschläge je Sekunde | 2000, je Präfix (/24, /48) ein Sechzehntel (ein ACCEPT: zwei oder drei X25519; CHALLENGE ohne Budget) | `ServerConfig` |
| Zeitlimit, Keep-alive, CONNECT über WebSocket | 5 s, 100 ms, 5 s | `ServerConfig` |
| Ungesendetes je WebSocket-Client des Servers | 1 MiB (`send`: `Backlog`; die eigenen Pakete darüber: getrennt) | `server::LINK_UNSENT` |
| Ungesendetes des Desktop-WebSockets | 4 MiB (`send`: `Backlog`, nichts gesendet) | `WsOptions` |
| Warteschlange der lesenden Threads des Servers | 8192 Einträge (UDP verwirft, WebSocket wartet); ein Datagramm über einem Paket verwirft der Thread vorher (bis zum dritten Review: bis 512 MiB) | `server.rs`, `packet::max_datagram` |
| Browser: Nachricht, Warteschlange, Sockets | 1 MiB, 8 MiB, 64 | `WsLimits`, `WS_MAX_SOCKETS` |
| Antworten eines UDP-Sockets ohne `net.connect` (nur mit PERMISSIONS) | 1024 Absender, 60 s nach dem letzten Datagramm | `plat::net::AnswerSet` |

Die Vorgaben sind geschätzt; Teil 2 stellt sie nach Messungen ein. Ein Spiel mit 60 Hz Eingaben und Bestätigungen
braucht rund 70 Pakete je Sekunde je Client, 300 lassen Luft für Stöße.

## Tests

`apps/nettest` ([README](../apps/nettest/README.md)), `--check` mit allen Gruppen, auch `python build_rs.py test nettest`:

| Gruppe | Prüfungen | was |
| --- | ---: | --- |
| codec | 162 | Längen an ihren Grenzen (0, 125, 126, 65535, 65536), Masken an jedem Versatz gegen die einfache Schleife, Bytes einzeln, Steuerrahmen zwischen Fragmenten, jeder Close-Code 0 bis 5100, die Grenze des Decoders |
| ws | 63 | Echo (Text, Binär, leer, 1 MiB in 16 Rahmen), Text in Rahmen von 3 Bytes (UTF-8 über Rahmen geteilt), Server → Client in Rahmen von 1000, Ping und Pong (auch zwischen Fragmenten), Close in beide Richtungen, Unterprotokolle; 14 kaputte Rahmen mit ihrem Close-Code (unmaskiert, RSV, Opcodes, fragmentierter Ping, Fortsetzung ohne Anfang, neue Nachricht mitten in einer, UTF-8, Close-Codes, Close mit einem Byte) und 5 kaputte Köpfe (zu langer Ping, Längen nicht in kürzester Form, oberstes Bit, 4 GiB angekündigt); die Grenzen (Rahmen 1009 vor der Nutzlast, Nachricht 1009, Fragmente 1008, Nachrichten- und Byte-Rate 1008, Leerlauf 1001 nach 300 ms, Ping nach 200 ms); Fehler im Handschlag (ohne Schlüssel, kurzer Schlüssel, POST, ohne Upgrade, fremder und fehlender Origin, Version 8 mit 426, `max_connections` mit 503, Pfad ohne WebSocket) und beim Client (falsches Accept, keine Antwort in `handshake_ms`); Stopp des Servers mit offenen Verbindungen (1001); 32 Clients gleichzeitig mit je 200 Echos; Senden von einem zweiten Thread |
| deflate | 173 | permessage-deflate (seit 2h): die Aushandlung als Zeichenketten (15 Angebote, die der Server nimmt, 14, die er ablehnt, 7 Kopfzeilen, die keine Liste sind; 9 Antworten, die der Client nimmt, 15, die er ablehnt; 1152 Paare von Einstellungen, bei denen beide Seiten dieselbe Einigung sehen), die Beispiele aus RFC 7692 7.2 (BFINAL, auch mit Daten danach im selben und im nächsten Rahmen, zwei Blöcke, leere Nachricht, zwei Rahmen, ein Ping dazwischen) in Stücken von 1, 3 und 1000 Bytes, RSV-Fehler (1002) und kaputte DEFLATE-Daten (1007), 64 Ströme mit je 40 Nachrichten über alle Fenster von 8 bis 15 Bits, Stufen und mit und ohne Kontextübernahme, die Grenzen (genau `max_message` entpackt, ein Byte darüber, 1 MiB Nullen in einem und in vier Rahmen, `max_frame`, `max_fragments`, `take_inflated`); auf Loopback netio gegen sich mit mehreren Einstellungen, ein Client von Hand (die Hellos aus RFC 7692 kommen komprimiert zurück, eine kaputte Kopfzeile bekommt 400, Bomben gegen `max_message` und `bytes_per_s`, Rahmen unter der Rate, die zusammen mehr als der Eimer wachsen, `threshold`), das Wachstum je Rahmen ohne Gutschrift, `next_charged` nach jedem Rahmen einer Lieferung und das Wachstum des Rahmens über `max_message`; 33 500 Nachrichten ohne Kontextübernahme (über das Umbasieren der Positionen des Encoders hinaus) und ein Server von Hand (Antworten, die der Client ablehnt, auch ein leeres Feld; RSV1 auf einem Ping und ohne Aushandlung); `Sec-WebSocket-Extensions` in `ClientConfig::headers` |
| sim | 233 | der Kanal auf einem simulierten Netz mit virtueller Uhr (siehe unten) |
| reliable | 53 | der zuverlässige Teilkanal auf demselben simulierten Netz (seit U10, siehe unten) |
| frag | 170 | unzuverlässige Nachrichten in Stücken auf demselben simulierten Netz (seit U28a, siehe unten) |
| cc | 73 | die Staukontrolle an einem Engpass gegen ein TCP Reno (seit U28b, siehe unten) |
| nat | 68 | NAT-Traversal in einem simulierten Internet mit NATs (seit U28c, siehe unten) |
| udp | 35 | Kanal über UDP auf Loopback (IPv4, IPv6): 2000 Echos bis 1200 Bytes, alle geliefert, Grenzen der Nutzlast, 12 zuverlässige Nachrichten bis 100 KB hin und zurück, 40 unzuverlässige von 1201 Bytes bis 64 KiB in Stücken hin und zurück, zwei `Host`s, die sich über einen `Server` als Rendezvous treffen (direkt und weitergeleitet, je eine Nachricht hin und zurück und 20 000 Bytes zuverlässig), ein `Host` mit kleinen Configs und einer Verbindung von 1400 Bytes (1000 Bytes kommen an, `core()` und `flush()` senden, an 0.0.0.0 die LAN-Adressen der Schnittstellen), Trennen, Stopp des Servers (`BYE_SHUTDOWN`), Clients ohne `poll` laufen ab, `max_connections`, fremde Protokoll-Id, der statische Schlüssel (der richtige verbindet und hat ein Echo, ein anderer endet mit `ServerKey`), niemand da (`ConnectTimeout`), die Berechtigungen (192.0.2.1 und 0.0.0.0:45678 abgelehnt) |
| wschan | 26 | Kanal über WebSocket: 2000 Echos bis 8000 Bytes in Reihenfolge, 60 KB am Stück, 12 zuverlässige Nachrichten hin und zurück, Trennen; Nachrichten in Stücken an der Grenze der Warteschlangen (`NotConnected` vor `Connected` und nach dem Ende des WebSockets, bevor `poll` es meldet, `Size` statt `Backlog`, die größte passende hin und zurück); 12 UDP- und 12 WebSocket-Clients an einem Server mit je 200 Echos; falscher Pfad; Berechtigungen; der WebSocket-Typ von `netchan` gegen den Echo-Server von `netio` |
| fuzz | 11 | 2,57 Mio. Fälle mit festem Seed (siehe unten) |

Die Simulation (`sim`) ist die unabhängige Referenz für den Kanal: Ein Hauptbuch je Richtung hält fest, was unter
welcher Nummer gesendet wurde, was ankam und was die Acks behaupteten. Geprüft unter klarem Wetter, rauem Wetter (20 %
Verlust, 10 % doppelt, 20 % bis 30 ms später, 20 ms ± 5 ms; sechs Seeds), Sturm (50 % Verlust, 20 % doppelt, 30 % bis
60 ms später, 40 ms ± 20 ms), nur Duplikaten, und über den Umlauf der Nummern (70 000 Pakete): jede Nachricht höchstens
einmal und unverändert, `Delivered` nur für Pakete, die ankamen, jedes Paket genau einmal entschieden, falsche `Lost`
nur bei Umordnung (höchstens 2 %, ohne Umordnung keine), die Umlaufzeit gleich der des Netzes, zuverlässige Ströme
vollständig in Reihenfolge. Dazu: Handschlag unter 40 % Verlust (30 Seeds), keine Antwort vor ACCEPT größer als ihre
Anfrage, Keep-alives halten eine stille Verbindung 3 s (30 Pakete), ein durchgeschnittenes Kabel beendet beide Seiten
nach `timeout_ms`, die Obergrenzen, die Protokoll-Id, `ConnectTimeout`, die Rate über UDP (1000 Pakete gegen 100 je
Sekunde: rund 200 genommen, 800 verworfen, die Verbindung bleibt), gefälschte Cookies (fremde Adresse, 11 s alt), falsches
Token, CONNECT ohne Auffüllung, ein neu startender Client, Ströme ohne CONNECT, zu schnell, zu groß.

Der zuverlässige Teilkanal (`reliable`, seit U10): Ein eigenes Hauptbuch je Richtung hält fest, was `send_reliable`
in welcher Reihenfolge nahm; dagegen steht, was beim anderen herauskam. Unter klarem Wetter, rauem Wetter (drei Seeds),
Sturm und nur Duplikaten je 600 Nachrichten in beide Richtungen (1 Byte bis 200 KB, auch genau an den Grenzen der
Stücke; seit U28b unter Verlust mit Staukontrolle bis 20 KB, im Sturm 200 Nachrichten bis 3000 Bytes, und rau und
stürmisch noch einmal mit festem Tempo in voller Größe), unzuverlässiger Verkehr daneben: jede genau einmal, ganz, in Reihenfolge, auch 10 s danach keine doppelt;
Wiederholungen nur, wo Pakete verloren gingen; danach nichts mehr wartend. Das Tempo: ein MiB mit den Grenzen der
Vorgabe in 6,05 s, kein Stück doppelt, kein Paket vom Server verworfen. `Size`, `Backlog`, `NotConnected`; über einen
Strom in Reihenfolge, nie wiederholt, kein Paket über `max_stream_payload`; feindliche Gegenüber über einen Strom (ein
abgeschnittenes Stück, ein unbekanntes Flag, ein leeres Stück, eine Nachricht über `max_message`, Stücke vor ihrer Zeit
über 512 KiB: getrennt; ein Stück jenseits des Fensters: verworfen); 70 000 Nachrichten über den Umlauf der Nummern bei
5 % Verlust.

Die Stücke (`frag`, seit U28a): Ein Hauptbuch je Richtung hält fest, unter welchen Nummern jede Nachricht ging (die des
ersten Stücks, die der übrigen), was ankam und was die Acks meldeten. Unter klarem Wetter (Nachrichten bis 55 Stücke),
rauem Wetter (drei Seeds, bis 6 Stücke), Sturm (bis 3) und nur Duplikaten je 1500 Nachrichten in beide Richtungen, ein
Drittel davon ein Paket: jede höchstens einmal, ganz und unter der Nummer von `send`; jede genau einmal entschieden,
`Delivered` nur für angekommene, kein Ereignis für die Nummer eines anderen Stücks; die Zahl ganzer Nachrichten innerhalb
von vier Standardabweichungen um die Summe von (1 − p)^n, bei klarem Wetter alle; danach nichts mehr im Speicher. Die
Grenzen: 1200 Bytes als DATA, 1201 als zwei Stücke, 255 Stücke, eines mehr `Size`, `max_unreliable` und ein Byte mehr,
`max_unreliable` 0, vor `Connected`; ein Server mit kleinerem `max_unreliable` verwirft die größere Nachricht des Clients
einmal gezählt und bleibt verbunden; über einen Strom bis 60 000 Bytes in Reihenfolge, jedes `send` genau einmal
`Delivered`. Feindliche Gegenüber über einen Strom: Stücke außer der Reihe, eine Flut von 10 000 ersten Stücken (höchstens
16 im Bau), erste Stücke von 60 000 Bytes gegen 4 × `max_unreliable` (danach kommt eine ganze Nachricht durch), ein Stück,
das mehr verspricht als erlaubt (sofort verworfen, einmal gezählt), eine unvollständige Nachricht (über UDP nach 1 s
weg, an der Tabelle selbst geprüft; über den Strom kommen Stücke im Abstand von 1,1 s noch an), eine verworfene Nachricht,
deren letztes Stück schon hinter dem Fenster liegt, neben 64 gemerkten (sie verdrängt keine), erste Stücke von 18
Nachrichten zur selben Zeit (die beiden ältesten weichen, die Reihenfolge der Ankunft entscheidet), Ende zu Ende vom
Server zum Client das erste Stück, 1,1 s nichts, dann der Rest (ganz und `Delivered`), eine über `max_unreliable`, `max_unreliable` 0, sechs kaputte Köpfe und Anzahlen (getrennt). Das Fuzzing nimmt
FRAGMENT und RELIABLE in den Paketen und zufällige Stücke in die Verbindung (nie mehr als 4 × `max_unreliable` im
Speicher).

Die Staukontrolle (`cc`, seit U28b): ein eigenes Netz mit einem Engpass je Richtung (Rate, Warteschlange mit Drop-Tail,
Laufzeit, zufälliger Verlust hinter der Warteschlange; 28 Bytes IP und UDP je Datagramm), auf dem netchans Kerne und
TCP-Flüsse sich die Leitung teilen. Die unabhängige Referenz ist ein TCP Reno aus dem Lehrbuch im Test: Slow Start und
Congestion Avoidance nach RFC 5681 (im Slow Start Byte-Zählung mit L = 2 Segmenten je Ack, RFC 3465 2.2), Fast Recovery nach RFC 6582 (die Zeitgrenze nur beim ersten teilweisen Ack neu,
3.2), Zeitgrenze nach RFC 6298 mit Go-back-N (die Umlaufzeit nach Karn nur an Segmenten, die zum ersten Mal gehen; ein
zweites Ablaufen für dasselbe Segment lässt die Schwelle, RFC 5681 3.1; `recover` ist das höchste je gesendete Segment,
RFC 6582), ein Empfänger,
der jedes zweite Segment oder nach 40 ms bestätigt, ein Segment außer der Reihe oder eines, das eine Lücke ganz oder
teilweise schließt, sofort (RFC 5681 4.2). Gemessen (je 45 bis 60 s simuliert):

| Fall | Ergebnis |
| --- | --- |
| allein, 1 MB/s, 40 ms, Puffer 1 BDP | 946 kB/s Nutzlast (die Leitung voll), Fenster um 65 KB, keine Pakete vom Server verworfen |
| 64 kB/s mit den Vorgaben | festes Tempo: 56 % an der Warteschlange verloren, 56 kB/s; NewReno: 2,7 %, 60 kB/s |
| neben TCP Reno, 1 MB/s / 40 ms, 2 MB/s / 80 ms, 3 MB/s / 80 ms | Verhältnis 1,00, 0,90 und 0,77 im Goodput mit den Köpfen, ohne Wiederholungen (Jain 1,000, 0,997 und 0,983) |
| zwei netchan-Flüsse, 1 MB/s, der zweite 5 s später | 486 und 460 kB/s (Jain 0,999) |
| Rate 1 → 0,5 → 1 MB/s | 475 kB/s bei der Hälfte (0,3 % Verlust), 945 kB/s danach |
| 1 % zufälliger Verlust, 40 ms | netchan 378 kB/s, TCP Reno allein 392 kB/s (die Formel von Mathis: 272 bis 325) |
| 100 MB/s mit den Vorgaben | 130 kB/s (`reliable_bytes_per_s` 131), nichts vom Server verworfen |
| Spielverkehr (60 Pakete je s) | allein bleibt das Fenster bei 12 290; neben einer großen Übertragung 0,3 % verloren, im Median 41 ms in eine Richtung (20 ms und die Warteschlange) |

Geprüft wird: die Leitung zu mindestens 85 % voll, auf der langsamen Leitung unter 10 % Verlust und einem Viertel des
festen Tempos, Verhältnisse zu TCP in [0,5; 2] und Jain ≥ 0,9, zwei Flüsse Jain ≥ 0,95, nach jedem Wechsel der Rate 75 %
davon, bei 1 % Verlust höchstens Faktor 2 zu TCP Reno, `reliable_bytes_per_s` auf breiter Leitung gehalten, dazu
`congestion()`, `congestion: false` und `congestion_limits_send`; an einer Verbindung von Hand höchstens zwei Proben je
Zeitgrenze, anhaltender Stau nach einer Sekunde ohne Ack (das kleinste Fenster) und keiner, wenn dazwischen ein Ack kam.
NewReno füllt den Puffer des Engpasses, also warten
Spielpakete neben einer großen Übertragung so lange wie die Warteschlange (hier 40 ms); ein BBR-artiges Verfahren hielte
sie kürzer, war aber gegen TCP schwer fair zu halten (Entscheidung vom 05.12.2026).

Das NAT-Traversal (`nat`, seit U28c): ein simuliertes Internet mit einem Rendezvous (`ServerCore`) auf einer
öffentlichen Adresse und zwei Peers (`HostCore`) auf privaten Adressen hinter NATs. Die NATs sind die Referenz, nach RFC
4787 nachgebaut: Zuordnung unabhängig vom Ziel (Full Cone, Restricted, Port-Restricted) oder abhängig von Adresse und
Port (symmetrisch), Filter unabhängig, nach Adresse oder nach Adresse und Port, Hairpinning an oder aus, private
Adressen aus dem Internet nicht erreichbar. Geprüft:
- WHOAMI liefert die Zuordnung des NAT.
- Alle 25 Paare aus ohne NAT, Full Cone, Restricted, Port-Restricted und symmetrisch treffen sich: direkt, wo ein NAT es
  zulässt, über den Server bei symmetrisch gegen Port-Restricted oder symmetrisch, jedes Mal wie erwartet. Je 20
  Nachrichten in beide Richtungen und eine zuverlässige kommen an. Die Tabelle (Zeilen Gastgeber, Spalten Gast, D direkt,
  R weitergeleitet): `DDDDD DDDDD DDDDD DDDDR DDDRR`.
- Hinter einem NAT (Port-Restricted und symmetrisch ohne, Full Cone mit Hairpinning) treffen sich die Peers direkt über
  das LAN.
- Feindlich:
  - drei PUNCH mit falscher MAC, nachdem der Gast das INTRO hat: gezählt, der Gast folgt ihnen nicht;
  - jemand in der Mitte wiederholt das erste PUNCH des Gastgebers von seiner Adresse und beantwortet den Handschlag mit
    eigenem Schlüssel: der gepinnte Schlüssel lehnt ihn ab (`ServerKey`), der Gast geht über den Server und trifft den
    Gastgeber dort;
  - RELAYED zu einer fremden Vorstellung: nicht weitergeleitet;
  - Vorstellungen mit einem getrennten Client oder mit sich selbst;
  - eine Flut über den Server gegen 4000 B/s: was durchkommt, bleibt in der Rate, der Rest wird verworfen;
  - RELAYED einer Vorstellung über einen zweiten Server mit demselben Geheimnis (dieselbe Id): verworfen.
- Eine Verbindung, die endet, und eine neue zur selben Adresse; zwei Hosts mit einer Verbindung in jede Richtung zwischen
  denselben Sockets, Nachrichten auf beiden; ein Rendezvous mit 600 Bytes Nutzlast (der Gast sendet in Stücken von 563).
- Vorstellungen: Ein Gastgeber mit acht weitergeleiteten Gästen bekommt keine neunte (`Backlog`), die acht laufen
  weiter; einer mit einem weitergeleiteten Gast und 64 späteren Vorstellungen behält ihn; getrennte Clients nehmen ihre
  Vorstellungen mit; eine volle Warteschlange des Gasts: kein INTRO an beide; ohne REGISTER des Schlüssels geht der Gast
  über den Server, obwohl die NATs direkt erlaubten; zwölf weitergeleitete Gäste zugleich ohne Drosselung; eine
  Adresse aus 100::/64 aus dem Netz fällt weg.

Dazu in `udp` zwei echte `Host`s auf Loopback an einem `Server`, direkt und weitergeleitet (`punch_ms` 0). Ein echtes NAT
lässt sich auf Loopback ohne Root-Rechte nicht dazwischen setzen; die Arten der NATs prüft die Simulation. Das Fuzzing
nimmt PUNCH und RELAYED in die Pakete, die Kontrollnachrichten (zufällige Bytes, Rundreisen gültiger) und einen
`HostCore` mit zufälligen Datagrammen und PUNCH.

Das Siegel (seit U3, in derselben Gruppe wie `sim`): Wer mitliest, findet von einer Nachricht in beide Richtungen keine 8 Bytes am
Stück auf der Leitung, und jedes DATA trägt sein Siegel. Jedes Byte eines echten Pakets einmal gekippt (Kopf, Nutzlast,
Siegel), ein gefälschtes DATA und zwei gefälschte DISCONNECT mit dem Token der Verbindung: keine Nachricht, keine
Trennung, genau so viele `forged` wie erwartet (ein gekipptes Byte in Art oder Token ist kein Paket dieser Verbindung);
das echte Paket danach kommt einmal an, zweimal geschickt ist es ein Duplikat; 1100 Pakete später noch einmal geschickt
kommt es nicht an. Ein gefälschtes DISCONNECT an den Client trennt nicht. Eine RESPONSE mit einem Schlüssel ohne
gemeinsames Geheimnis (lauter Nullen) gibt keine Verbindung. Der statische Schlüssel: der richtige verbindet, ein
falscher und ein Server ohne endet mit `ServerKey`, ein Server mit einem, den der Client nicht nennt, verbindet; ein
Server in der Mitte mit eigenen Schlüsseln wird mit `server_key` abgelehnt und ohne angenommen.

Fuzzing (`fuzz`, eigener Korpus aus einem festen Seed, keine fremden Fuzzer): 200 000 Byte-Folgen für den Rahmen-Decoder
(halb zufällig, halb gültige Ströme mit Mutationen, beide Rollen, in zufälligen Stücken gefüttert; die Hälfte mit
permessage-deflate: komprimierte Nachrichten in allen Fenstern von 8 bis 15 Bits, mit und ohne Kontextübernahme, neben einfachen und
Steuerrahmen; kein Puffer über einen Rahmen und 64 KiB, keine Nachricht über ihre Grenze, auch nicht entpackt, nur die
vier erlaubten Close-Codes), 1,5 Mio. für den
Paket-Parser (zufällig, gültig mit Rundreise `parse` ∘ `write`, mutiert), 300 000 Datagramme und Strom-Nachrichten an
einen `ServerCore` (zufällige Adressen, nie über `max_connections`), 100 000 Läufe eines `ClientCore` in allen Phasen
(die Hälfte der UDP-Clients nach einem echten Handschlag, mit mutierten Kopien der versiegelten Pakete des Servers),
20 000 Läufe einer Verbindung mit zufälligen Nummern, Acks und Bits (nie mehr entschieden als gesendet; seit U28 mit
Stücken, zufälligen Köpfen von FRAGMENT und zur Hälfte mit Staukontrolle: das Fenster nie unter zwei Datagrammen, nie mehr
unterwegs als gesendet), 50 000 versiegelte Pakete (DATA und DISCONNECT), von denen jedes echte sich zu dem öffnet, was
gesendet wurde, und keines mit einem geänderten, fehlenden oder zusätzlichen Byte; seit U28c 100 000 Kontrollnachrichten
des Rendezvous (zufällige Bytes, Rundreisen gültiger, mutierte) und 50 000 Datagramme und PUNCH an einen `HostCore`. Die
Pakete des Parsers und der Kerne umfassen FRAGMENT, RELIABLE, PUNCH und RELAYED. Nichts stürzt ab.

Der Browser-Test (`tests/web.mjs`, Playwright über `tools/tests/playwright.mjs`): `nettest --serve` liefert die Seite des
Web-Builds, einen Echo-WebSocket auf `/ws` und den Kanal auf `/chan` (UDP auf derselben Portnummer, mit Ausweichen auf
ein zufälliges Paar, weil Windows Ports der Reihe nach vergibt). Die Seite öffnet `/ws` über `plat::net::WebSocket`,
prüft Echos (Text, 100 000 Bytes), 200 000 Bytes vom Server in Rahmen von 1000, misst 500 Umläufe und den Durchsatz,
schließt mit 1000, prüft, dass ein Host ohne Regel abgelehnt wird und es kein UDP gibt, und tauscht 300 Umläufe über
den Kanal auf `/chan`. Danach erreicht `nettest --client` denselben Server über UDP und WebSocket: Desktop und Browser
am selben Server, das „Fertig, wenn" von G7d.

Gegen andere Implementierungen (`tools/ws_check.py`, seit 2h; [EXTERNAL_SUITES.md](EXTERNAL_SUITES.md#websocket-against-nodes-ws-pythons-websockets-and-the-autobahntestsuite)):
`nettest --ws-echo` und `nettest --ws-peer` gegen Server und Client von Node's ws 8.19 und Python's websockets 15.0.1,
je mit mehreren Einstellungen beider Seiten (Fenster 8 bis 15, ohne Kontextübernahme, Stufe 0 und 9, Schwelle, eine
Seite ohne Erweiterung): 64 Nachrichten zurück, darunter Rauschen, das in der nächsten Nachricht wiederkommt (3000, 600
und 200 Bytes zurück: zlib behält über Nachrichten nur das ausgehandelte Fenster, ein Treffer weiter zurück lässt das
Gegenüber scheitern; ohne die Fenstergrenze im Encoder scheiterten 12 der 34 Fälle, Python mit 1002, Node mit 1007), und
beide Seiten sahen dieselbe Einigung: 68 von 68. Dazu die Autobahn|Testsuite 25.10.1 in Docker (`--autobahn`): je 517
Fälle gegen den Server und den Client von `netio`, keiner gescheitert, je 510 OK, 3 informativ und 4 nicht streng
(6.4.1 bis 6.4.4: kaputtes UTF-8 in einem Fragment wird erst am Ende der Nachricht mit 1007 beantwortet, wie seit G7d);
die 216 Fälle zu permessage-deflate (12 und 13) handelten es auf jeder Seite aus und bestanden.

Bestanden (18.11.2026): `--check` mit allen 475 Prüfungen auf Windows 11 (Ryzen 5 3600), Linux (WSL2, das statische
Programm ohne libc; `python build_rs.py test nettest` auf beiden) und macOS 27.2 (M2); der Browser-Test mit 11 Prüfungen
in Chrome 157 und Firefox 153 (Playwright, headless), danach der Desktop-Client am selben Server. Mit dem Siegel
(21.11.2026): `--check` mit 496 Prüfungen und `python build_rs.py test nettest` unter Linux (Ubuntu 26.04, i7-1165G7); Windows,
macOS und der Browser-Test sind mit Version 2 nicht gelaufen. Mit permessage-deflate (03.12.2026, nach dem Review): `--check`
mit 725 Prüfungen unter Linux (Ubuntu 26.04, i7-1165G7), `--test deflate` (173) auch im Windows-Build unter Wine.

## Messwerte

Loopback, Ryzen 5 3600, Windows 11, `nettest --bench --n 2000` (Release). Beide Enden fragen ohne Pause ab, der Server
auf einem eigenen Thread; die Zahlen enthalten den Sprung vom lesenden Thread zu `poll()`, aber keinen Takt eines Spiels.

| Messung | Median | p99 | Durchsatz |
| --- | ---: | ---: | --- |
| Kanal über UDP, 32 Bytes hin und zurück | 0,046 bis 0,066 ms | 0,8 bis 4,4 ms | |
| Kanal über UDP, Flut mit 1200 Bytes | | | 8 bis 45 MB/s beim Server, 0 bis 0,9 % verloren |
| Kanal über WebSocket, 32 Bytes | 0,096 bis 0,102 ms | 0,8 bis 2,8 ms | |
| Kanal über WebSocket, Flut mit 16 KiB | | | 12 bis 232 MB/s beim Server |
| WebSocket von `netio`, 32 Bytes | 0,072 bis 0,090 ms | 0,17 bis 0,27 ms | |
| WebSocket von `netio`, Server → Client (64 KiB) | | | 761 bis 827 MB/s |
| WebSocket von `netio`, Echo (64 KiB) | | | 164 bis 253 MB/s je Richtung |

Drei Läufe; der Rechner war mit parallelen Builds anderer Sitzungen geteilt, deshalb die Spannen. Die Mediane der
Umlaufzeit sind stabil, die Fluten schwanken stark (beide Enden drehen ohne Pause auf einem geteilten Prozessor). Über
UDP gehen bei einer Flut wenige Prozent verloren (der Puffer des Sockets läuft über), über WebSocket nichts: `send`
meldet `Backlog`, bevor die Warteschlange voll ist.

Im Browser (dieselbe Maschine, Seite und Server auf Loopback, `web.mjs`; die Zeit der Seite ist in Chrome auf 0,1 ms,
in Firefox auf 1 ms gerundet):

| Messung | Chrome 157 | Firefox 153 |
| --- | --- | --- |
| WebSocket von `plat`, 32 Bytes hin und zurück (500) | Median 0,30 bis 0,40 ms, p99 1,8 bis 1,9 ms | Median 1,0 ms, p99 36 ms |
| Server → Browser, 16 MiB in Nachrichten von 64 KiB | 60 bis 88 MB/s | 85 MB/s |
| Browser → Server → Browser, 8 MiB Echo | 57 bis 69 MB/s je Richtung | 21 MB/s je Richtung |
| Kanal über WebSocket, 32 Bytes hin und zurück (300) | Median 0,40 ms, p99 2,2 ms | Median 1,0 ms, p99 3,0 ms |

Der Server dabei ist `nettest --serve` (Entwicklungs-Build), der zwischen zwei Runden mit `Server::wait` schläft; die
Seite ist der skalare Web-Build. Danach erreichte `nettest --client` denselben Server: über UDP Median 0,095 ms (p99
0,73 ms), über WebSocket 0,166 ms (p99 0,88 ms), je 500 Umläufe. Ein erster Lauf mit `plat::sleep_ms(1)` statt
`wait` im Server ergab 16 bis 45 ms: der Timer-Tick von Windows.

Auf dem Mac mini (M2, macOS 27.2, Release, dieselben Läufe):

| Messung | Median | p99 | Durchsatz |
| --- | ---: | ---: | --- |
| Kanal über UDP, 32 Bytes hin und zurück | 0,041 ms | 0,072 ms | |
| Kanal über UDP, Flut mit 1200 Bytes | | | 155 MB/s beim Server, 0,0 % verloren |
| Kanal über WebSocket, 32 Bytes | 0,045 ms | 0,108 ms | |
| Kanal über WebSocket, Flut mit 16 KiB | | | 1419 MB/s beim Server |
| WebSocket von `netio`, 32 Bytes | 0,022 ms | 0,074 ms | |
| WebSocket von `netio`, Server → Client (64 KiB) | | | 3310 MB/s |
| WebSocket von `netio`, Echo (64 KiB) | | | 2469 MB/s je Richtung |

Unter Linux in WSL2 (Ubuntu 24.04 auf demselben Ryzen, eine virtuelle Maschine, Release):

| Messung | Median | p99 | Durchsatz |
| --- | ---: | ---: | --- |
| Kanal über UDP, 32 Bytes | 0,106 ms | 16,7 ms | |
| Kanal über UDP, Flut mit 1200 Bytes | | | 23 MB/s, 15 % verloren |
| Kanal über WebSocket, 32 Bytes | 0,216 ms | 15,7 ms | |
| Kanal über WebSocket, Flut mit 16 KiB | | | 91 MB/s |
| WebSocket von `netio`, 32 Bytes | 0,107 ms | 2,1 ms | |
| WebSocket von `netio`, Server → Client, Echo | | | 184 MB/s, 109 MB/s je Richtung |

Die p99 um 16 ms sind Planungslücken der virtuellen Maschine; Linux auf echter Hardware (Fedora, ThinkPad) misst Teil 2.

Unter Linux auf echter Hardware (Ubuntu 26.04, Intel i7-1165G7, Release, `nettest --bench --n 2000`, drei Läufe), vor und
nach dem Siegel (U3, 21.11.2026):

| Messung | ohne Siegel | mit Siegel |
| --- | ---: | ---: |
| Kanal über UDP, 32 Bytes hin und zurück (Median) | 0,009 bis 0,010 ms | 0,011 bis 0,015 ms |
| Kanal über UDP, Flut mit 1200 Bytes | 452 bis 471 MB/s, bis 0,5 % verloren | 199 bis 200 MB/s, 0,0 % verloren |
| DATA mit 1200 Bytes im Speicher, versiegelt und geöffnet | | 198 MB/s |
| Der Server je RESPONSE (das ACCEPT), flüchtige Schlüssel / mit statischem | | 94 / 132 µs |
| Der Client je ACCEPT, flüchtige Schlüssel / mit statischem | | 49 / 87 µs |

Das Siegel halbiert, was ein Kern über UDP durchsetzt (das ChaCha20-Poly1305 von `crypto` rechnet skalar); ein Spiel mit
64 Clients und je 60 Paketen von 1200 Bytes je Sekunde braucht davon unter 3 %. Der WebSocket ist unverändert.

### Zwischen zwei Rechnern (gemessen mit G7e Teil 2)

Der Kanal unter dem Netcode von Spiel 1 (`game1 --client`, NETCODE.md „Echtes Netz“): der Server auf dem Mac mini (WLAN),
die Clients auf dem Windows-Rechner (Kabel), je 40 bis 60 s mit 60 Paketen je Sekunde hinauf und 30 herunter. Über UDP:
netchans Umlauf im Mittel 17 ms, p99 34 bis 51 ms (darin bis 17 ms, bis der Ack mitfährt; ICMP-Ping: Median 3 ms, p90 57 ms,
Spitzen 122 ms, weil das WLAN des Mac Strom spart), kein verlorenes Paket in keiner Richtung, keine Umordnung, die
Schwankung der Ankunft 3 ms. Über WebSocket: Umlauf 16 bis 28 ms, p99 39 bis 89 ms; was einem verlorenen Segment folgt,
wartet auf dessen Wiederholung, und dann kommen Eingaben in Schüben (der Netcode hält deshalb über WebSocket einen Tick mehr
Vorlauf). Fedora als Server und weitere Rechner waren nicht erreichbar.

Dabei gefunden: Ein Server mit UDP brauchte in seinen PERMISSIONS `net.connect` für die Adressen seiner Clients, weil `plat`
jedes `UdpSocket::send_to` gegen diese Regel prüfte; `game1-server` hatte nur `localhost` und schickte Clients im LAN keine
CHALLENGE (PERMDENY). Seit dem 24.11.2026 darf ein Socket, den `net.listen` erlaubt, denen antworten, die ihm schrieben
([Antworten über UDP ohne `net.connect`](#antworten-über-udp-ohne-netconnect)).

## Was nicht getestet ist

- `wss:` (TLS darunter): verdrahtet (Server über `start_with`, Client über `ClientConfig::connector`), nicht geprüft
  (Teil 2).
- Ein echtes Netz: die Messungen oben sind auf Loopback; zwischen zwei Rechnern lief der Kanal nur unter dem Netcode (G7e
  Teil 2: Windows ↔ Mac über WLAN, oben), nicht mit `nettest --bench`.
- Safari und der Build mit Threads im Browser (die Sockets gehören dem Thread der App; aus einem Rechen-Worker gerufen
  bleiben sie stumm).
- Viele Clients mit echter Last: 24 gleichzeitig im Test, 32 am rohen WebSocket; 16 Spieler je Raum misst G7e.
- Firefox' 1-ms-Takt verdeckt Umlaufzeiten darunter.

## Was nicht gebaut ist

- Die Authentisierung der Clients (das Login ist Sache des Spiels) und ein Schutz gegen jemanden auf dem Weg, wenn der
  Client den statischen Schlüssel des Servers nicht kennt ([Verschlüsselung](#verschlüsselung)).
- Ein Wechsel des statischen Schlüssels, den der Server ankündigt (heute: neuer Schlüssel, neue Konfiguration der
  Clients).
- Der Netcode von Spiel 1 nutzt weder die Stücke (U28a) noch den zuverlässigen Teilkanal (U10): Er schneidet seine
  Schnappschüsse auf eine Nutzlast zu und baut seine zuverlässigen Ereignisse selbst auf seinen Paketen (G7e Teil 2,
  NETCODE.md „Zuverlässige Ereignisse“); beides ist für Apps daneben.
- Eine Staukontrolle, die die Warteschlange am Engpass leer hält (BBR-artig): NewReno füllt sie (siehe
  [Staukontrolle](#staukontrolle)). Und keine Messung zwischen echten Rechnern mit ihr.
- STUN nach RFC 8489 gegen fremde Server und TURN nach RFC 8656: Das Rendezvous ist ein netchan-Server
  ([NAT-Traversal](#nat-traversal)). Eine Erlaubnis in `plat::policy` für Adressen, die das Rendezvous vorstellt, gibt es
  nicht (Apps mit PERMISSIONS brauchen `net.connect` für ihre Peers).
- Android: `netchan` antwortet dort noch `Error::Unsupported`. `plat` hat seit AN2 Sockets und `netio` läuft dort
  ([ANDROID.md](ANDROID.md)); was fehlt, ist `netchan` mit ihnen zu bauen und auf einem
  Gerät zu prüfen (AND10 in [ROADMAP.md](ROADMAP.md)).
- WebTransport (E8; QUIC und HTTP/3 hat `netio` inzwischen).
- Ein `wait` für den Client (Spiele fragen jedes Bild ab).

## Für G7e

- **Delta gegen den bestätigten Stand:** `Delivered(seq)` sagt, welcher Schnappschuss beim Client ist; über WebSocket
  kommt alles in Reihenfolge an, dort darf gegen den zuletzt gesendeten Stand kodiert werden.
- **Reihenfolge über UDP:** Nachrichten kommen in der Reihenfolge des Eintreffens; ein älterer Schnappschuss nach einem
  neueren ist an der Folgenummer (oder besser an der Tick-Nummer in der Nutzlast) zu erkennen und zu verwerfen.
- **Bestätigungen brauchen Gegenverkehr:** Die Ack-Pflicht nach 16 Paketen deckt eine Seite ab, die nur empfängt; bei
  Umordnung um mehr als 32 Pakete meldet der Kanal `Lost` für Pakete, die noch kommen.
- **Größe:** 1200 Bytes je UDP-Paket; `client.max_payload()` sagt die Grenze des Servers, `ServerCore::max_payload(id)`
  die eines Clients (seine `ClientConfig::max_payload`, wenn sie kleiner ist). Über WebSocket bis 64 KiB, aber dieselbe
  Grenze für beide hält den Netcode einfach. Größere unzuverlässige Nachrichten gehen seit U28a in Stücken
  (`max_unreliable()`), kommen aber nur ganz an.
- **Rate:** 300 Pakete je Sekunde je Client in der Vorgabe; Bots in einem Prozess brauchen `max_per_ip` und
  `packets_per_s` passend.
- **Der Server ohne Takt:** `server.wait(ms)` schläft, bis etwas kommt; mit festem Takt genügt `poll()` je Tick. Ein
  Schlaf mit `plat::sleep_ms(1)` kostet unter Windows einen Timer-Tick (15,6 ms).
- **Zeit:** `endpoint::ServerCore` und `ClientCore` nehmen die Zeit vom Aufrufer; die simulierte Leitung von G7e kann
  `nettest/src/sim.rs` als Vorlage nehmen.

## Für Teil 2

- `wss:` mit dem TLS von `netio` prüfen (Server mit eigener CA, Client mit `trust::connector`; im Browser gegen ein
  Zertifikat, dem der Browser traut).
- Messen zwischen Rechnern (Windows ↔ Fedora, ThinkPad, Mac mini) und über WLAN; Verlust und Schwankung echter Netze (für
  den Netcode zwischen Windows und dem Mac mit G7e Teil 2 geschehen, oben).
- Die Grenzen nach diesen Messungen einstellen; prüfen, ob 1200 Bytes und 300 Pakete je Sekunde zu Spiel 1 passen.
- `bufferedAmount` des Browsers an Rust melden, wenn der Netcode im Browser Gegendruck braucht.
