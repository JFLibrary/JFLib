# VOICECHAT -- Sprachchat für mehrere Personen

`lib/voice` (`jflib-voice`, in der Fassade `jflib::voice`) ist ein Sprachchat für Spiele und Programme: ein Codec für
Sprache, ein Jitterpuffer, der Verluste verdeckt, Sprachaktivierung und Pegelregelung, ein Client (`Chat`) und die Seite
des Servers (`Relay`) für Räume und Kanäle. Das Crate hat keine Ein- und Ausgabe und keine Uhr (`#![no_std]`,
`#![forbid(unsafe_code)]`, nur `rt`), wie die Kerne von [`lib/netchan`](TRANSPORT.md) und [`game::net`](NETCODE.md):
Abtastwerte und Nachrichten gehen durch gewöhnliche Funktionen hinein und heraus. Das Mikrofon und die Lautsprecher sind die
von [`plat::audio`](GUIDE.md#33-sound-streams-short-sounds-the-systems-sounds-the-microphone) (`Capture`, `Stream`), die
Verbindung irgendeine, die Nachrichten trägt. Mit `netchan` teilt er sich **eine** Verbindung mit den Nachrichten der App und
mit `game::net`.

| Teil | Wo |
| --- | --- |
| Der Client: Sprechen, Hören, wer spricht | [`chat.rs`](../lib/voice/src/chat.rs) |
| Der Server: wer wen hört, Grenzen | [`relay.rs`](../lib/voice/src/relay.rs) |
| Das Format auf der Leitung | [`wire.rs`](../lib/voice/src/wire.rs) |
| Der Codec | [`codec.rs`](../lib/voice/src/codec.rs), seine Transformation [`transform.rs`](../lib/voice/src/transform.rs), die arithmetische Kodierung [`entropy.rs`](../lib/voice/src/entropy.rs), die Tonhöhe beim Verdecken [`pitch.rs`](../lib/voice/src/pitch.rs) |
| Pegel und Sprachaktivierung des Mikrofons | [`front.rs`](../lib/voice/src/front.rs) |
| Der Jitterpuffer | [`jitter.rs`](../lib/voice/src/jitter.rs) |
| Der Mischer | [`mix.rs`](../lib/voice/src/mix.rs) |
| Die Naht zu `game::net` | `serve_with`, `NetLink::pump_with` in [`link.rs`](../lib/game/src/net/link.rs) |
| Tests und Messung | [`apps/voicetest`](../apps/voicetest/README.md) |
| Das Beispiel: ein Raum in einem Fenster | [`apps/voicechat`](../apps/voicechat/README.md) |

## Ein Beispiel

```rust
use jflib::netchan::{Client, ClientEvent, Server, ServerEvent};
use jflib::plat::audio::{Capture, CaptureConfig, CaptureState, Config, Stream};
use jflib::voice::{self, Chat, ChatConfig, Everyone, Relay, RelayConfig};

// ---- der Client
let mut chat = Chat::new(ChatConfig::DEFAULT);                    // Sprechtaste, 24 kbit/s
let mut boxen = Stream::open(&Config { rate: voice::RATE, channels: 2, latency_ms: 60, name: "" })?;
let mut mikrofon = None;

// jedes Bild (oder alle paar Millisekunden auf einem Thread, wie in apps/voicechat)
while let Some(e) = client.poll() {
    match e {
        ClientEvent::Connected => chat.connect(true),             // true: verschlüsselt (UDP von netchan ist es)
        ClientEvent::Message { data, .. } | ClientEvent::Reliable(data) => {
            if !chat.message(&data, jetzt_ns) { /* eine Nachricht der App */ }
        }
        ClientEvent::Disconnected(_) => chat.disconnect(),
        _ => {}
    }
}
chat.talk(taste_gedrückt);
if chat.wants_microphone() && mikrofon.is_none() {                // erst jetzt fragt das System den Benutzer
    mikrofon = Some(Capture::open(&CaptureConfig { voice: true, ..CaptureConfig::new(voice::RATE, 1) })?);
}
if let Some(m) = &mut mikrofon {
    if chat.wants_microphone() { m.start() } else { m.pause() }   // sonst steht es still
    let n = m.read(&mut puffer);                                  // auch dann lesen: was noch wartet, fällt in record weg
    chat.record(&puffer[..n]);
    if m.state() == CaptureState::Denied { /* der Benutzer oder das System sagt nein: zeigen, wie man es erlaubt */ }
}
while let Some(m) = chat.take_out() {
    if m.reliable { client.send_reliable(&m.data)?; } else { client.send(&m.data)?; }
}
ton.resize(boxen.writable() * 2, 0.0);
chat.play(&mut ton);
boxen.write(&ton);
while let Some(e) = chat.poll(jetzt_ns) { /* wer spricht, der Stand; auch wer es nicht braucht, holt es ab */ }

// ---- der Server
let mut relay = Relay::new(RelayConfig::DEFAULT);
while let Some(e) = server.poll() {
    match e {
        ServerEvent::Message { id, data, .. } | ServerEvent::Reliable { id, data } => {
            if !relay.message(id, &data, jetzt_ns, &mut Everyone) { /* eine Nachricht der App, etwa der Name: */
                relay.join(id, spieler, raum, true);
            }
        }
        ServerEvent::Disconnected { id, .. } => relay.leave(id),
        _ => {}
    }
}
while let Some(m) = relay.take_out() {
    if m.reliable { server.send_reliable(m.conn, &m.data)?; } else { server.send(m.conn, &m.data)?; }
}
```

## Das Modell

- **Raum, Nummer, Kanal.** Der Server nimmt mit `relay.join(conn, peer, room, encrypted)` auf: `conn` ist die Verbindung,
  `peer` die Nummer, unter der die anderen die Person sehen (u16; bei `game::net` die Netz-Id der Figur), `room` irgendeine
  Zahl (u64; ein Raumcode passt hinein). Wer im selben Raum ist, kann sich hören. Ein Raum hat 64 **Kanäle**: Man spricht in
  einen (`chat.set_channel`) und hört beliebig viele (`chat.listen(bits)`), etwa 0 für alle und 1 für die eigene Mannschaft.
- **Wer wen hört, sagt die App** mit dem Merkmal `Hearing`: `may_speak(raum, sprecher, kanal)` und `volume(raum, sprecher,
  hörer, kanal)` von 0 (nichts geht hinaus) bis 1. Eine Nummer sagt nur zusammen mit ihrem Raum, wer jemand ist. `Everyone`
  erlaubt alles. Damit sind Mannschaften, ein Vortrag (nur einer spricht) und
  Reichweite in einer Spielwelt je ein paar Zeilen (unten).
- **Wann gesprochen wird** (`Talk`): `Push`, solange die App `talk(true)` hält, `Voice`, solange jemand spricht, `Open`
  immer. Jedes zusammenhängende Stück ist ein **Schub** mit einem ersten und einem letzten Paket.
- **Je Sprecher** stellt der Hörer ein: Lautstärke (0 bis 4), stumm (der Server wird es gesagt und schickt nichts mehr),
  den Ort im Stereobild (`place(peer, links, rechts)`) und einen eigenen Filter (`set_filter`), der die 20 ms vor dem Mischen
  verändern darf (eine Wand dazwischen, ein Telefon). Kanal und Lautstärke gehören zum einzelnen Paket: Was im Jitterpuffer
  wartet, klingt so, wie es gesendet wurde. Nur was nicht mehr gehört werden soll (`mute`, ein mit `listen` abgewählter
  Kanal), verstummt mit den nächsten 20 ms, auch wenn davon noch etwas wartet.
- **Der Server** kann jemanden stumm schalten (`relay.mute`); der Client erfährt es (`Status::Muted`) und sendet nichts mehr,
  und täte er es doch, ginge es nicht weiter. `relay.leave` nimmt jemanden ganz heraus, auch wenn die Verbindung steht
  (`Status::Left`); ein `join` lässt ihn wieder ein. Ein Server hat einen `Relay`, solange er läuft: Er zählt die Aufnahmen
  ([unten](#dem-client-nicht-trauen)).

### Räumlich hören

Der Server entscheidet mit der Entfernung, wer etwas bekommt; der Client setzt die Stimme dorthin, wo er die Figur zeichnet:

```rust
// der Server: hörbar bis 40 m, im Kanal 1 überall
struct Nähe<'a> { orte: &'a BTreeMap<u16, Vec3> }
impl Hearing for Nähe<'_> {
    fn volume(&mut self, _raum: u64, sprecher: u16, hörer: u16, kanal: u8) -> f32 {
        if kanal == 1 { return 1.0; }
        match (self.orte.get(&sprecher), self.orte.get(&hörer)) {
            (Some(a), Some(b)) if (*a - *b).length() < 40.0 => 1.0,
            _ => 0.0,
        }
    }
}

// der Client, jedes Bild: Dämpfung und Seite wie jeder andere Klang (game::audio)
for s in chat.speakers().map(|s| s.peer).collect::<Vec<_>>() {
    let g = game::audio::gains(&hörer, ort_der_figur(s), 1.0, &Attenuation { near: 2.0, far: 40.0, rolloff: Rolloff::Linear });
    chat.place(s, g.left, g.right);
}
```

Der Server darf auch selbst leiser machen (ein Wert zwischen 0 und 1); dann braucht der Client keine Orte. Mehr als
`RelayConfig::voices` Stimmen zugleich (8, wenn die App nichts sagt) hört niemand: Es gewinnen die lautesten, unter gleich lauten
die, die zuerst sprachen. Wer das ist, steht am Ende einer Runde fest: Kommt nach einer Stimme noch eine lautere, geht die
leisere nicht mehr hinaus.

### Mit `game::net` auf einer Verbindung

`game::net` besitzt die Schleife über die Ereignisse von netchan. Damit eine App eigene Nachrichten auf derselben Verbindung
haben kann, zeigen `link::serve_with` und `NetLink::pump_with` jedes Ereignis zuerst der App; eine Nachricht, für die sie `true`
antwortet, bekommt der Netcode nicht. Byte 0 trennt sie: Der Netcode hat 1 bis 8 (auch mit Bit 7), der Sprachchat `V`, alles
andere gehört der App. Der Server kennt Raum und Nummer aus `NetServer::players` oder `player_of(conn)`:

```rust
link::serve_with(&mut server, &mut spiel, jetzt_ns, |e| match e {
    // LEAVE (NetLink::leave schickt es über den gewöhnlichen Kanal, also Message): der Netcode nimmt die Figur sofort
    // heraus, der Sprachchat auch, vor allem, was in dieser Runde noch kommt
    ServerEvent::Message { id, data, .. } | ServerEvent::Reliable { id, data } if proto::is_leave(data) => { relay.leave(*id); false }
    ServerEvent::Message { id, data, .. } | ServerEvent::Reliable { id, data } => relay.message(*id, data, jetzt_ns, &mut regeln),
    ServerEvent::Disconnected { id, .. } => { relay.leave(*id); false }
    _ => false,
});
for code in spiel.rooms() {                               // wer spielt, nimmt teil (noch einmal ändert nichts)
    for (conn, id, _) in spiel.players(&code) { relay.join(conn, id, raum(&code), ist_udp(conn)); }
}

net.pump_with(&karte, jetzt_ns, |e| match e {
    ClientEvent::Message { data, .. } | ClientEvent::Reliable(data) => chat.message(data, jetzt_ns),
    _ => false,
});
while let Some(m) = chat.take_out() { if m.reliable { net.send_reliable(&m.data)?; } else { net.send(&m.data)?; } }
```

Die vollständige Fassung steht in [`apps/voicetest/src/net.rs`](../apps/voicetest/src/net.rs).

## API-Überblick

- **`Chat`**: `new(ChatConfig)`; die Verbindung `connect(encrypted)`, `disconnect()`, `message(&data, now_ns) -> bool`,
  `take_out()`, `status()`; das Sprechen `talk(on)`, `set_mode(Talk)`, `set_channel(u8)`, `mute_self(on)`, `record(&samples)`,
  `wants_microphone()`, `talking()`, `heard()` (Pegel), `front()` (Pegelregelung und Schwelle); das Hören `listen(bits)`,
  `set_volume`, `mute`, `place`, `set_filter`, `forget` je Sprecher, `play(&mut samples)`; `speakers()` (wer, welcher Kanal,
  spricht er, wie laut, Verzögerung, verdeckte Pakete) und `poll(now_ns) -> Event` (`Speaking`, `Status`).
- **`ChatConfig`**: `talk`, `speech_bytes` (20 bis 80 Bytes je 20 ms), `front`, `min_delay` und `max_delay` des
  Jitterpuffers in Paketen, `allow_plain`.
- **`Relay`**: `join(conn, peer, room, encrypted)`, `leave(conn)`, `mute(conn, on)`, `message(conn, &data, now_ns, &mut dyn
  Hearing) -> bool`, `take_out()`, `speaking(conn, now_ns)`, `stats`. **`RelayConfig`**: `voices`, `speech_bytes`,
  `message_bytes`, `allow_plain`.
- **Einzeln benutzbar**: `codec::Codec` mit `Encoder` und `Decoder`, `front::Front`, `jitter::Jitter`, `mix::Ramp` und
  `mix::finish`.

## Entscheidungen

### Ein eigener Codec

JFLib hat keine fremden Crates, also auch kein Opus. Der Codec ist ein Transformationscodec für 16 kHz und 20 ms: eine MDCT
(Sinusfenster, 640 Werte auf 320 Koeffizienten, 25 Hz Abstand, benutzt bis 7,5 kHz), der Pegel von 22 Bändern in Schritten von
3 dB, ein Quantisierer, dessen Schrittweiten dem halben Pegel des Bandes folgen (Rauschen versteckt sich unter lauten
Bändern), arithmetische Kodierung mit berechneten, nicht trainierten Verteilungen, und Rauschen an den Stellen, die null wurden.
Bei einem Einsatz mitten im Fenster sagt ein Prädiktor vierter Ordnung die Koeffizienten entlang der Frequenz voraus; das
Quantisierungsrauschen folgt dann dem Verlauf der Lautstärke (das bekannte Temporal Noise Shaping).

- **Alle Pakete sind gleich groß.** Die Größen verschlüsselter Pakete eines Codecs mit wechselnder Rate verraten etwas über
  das Gesagte; bei konstanter Größe bleibt nur, wann jemand spricht.
- **Jedes Paket steht für sich**: Ein Verlust kostet seine 20 ms, und wer mitten im Wort dazukommt, hört ab dem nächsten Paket.
  Vorhersage über Pakete hinweg sparte Bits, vererbte aber Verluste.
- **Auf allen Zielen dieselben Werte**: Tabellen und Dekoder rechnen mit `rt`s portabler Mathematik. `Codec::fingerprint()` ist die
  Prüfsumme der Verteilungen und der Tabelle, die eine davon wählt: **0x7bf7b7d0** in Version 1.

### Weiterleiten statt mischen

Der Server mischt nicht und dekodiert nicht. Das hält ihn billig (unten), erlaubt jedem Hörer eigene Lautstärken, Orte und
Filter, und der Server enthält keine Stelle, an der Sprache im Klartext liegt oder gespeichert wird. Der Preis ist Bandbreite
je Hörer; `voices` deckelt sie.

### Dem Client nicht trauen

Der Server nimmt als Sprecher immer die Nummer der Verbindung, nie eine aus der Nachricht. Ein Sprecher hat ein Kontingent (55
Pakete je Sekunde, 15 auf einmal nach einem Stau) und eine größte Paketgröße. Alles andere fällt weg und zählt in
`RelayStats::refused`; nur was ein Client hören will (HEAR), geht nicht vom Kontingent ab.

**Jede Aufnahme hat eine Nummer.** Zieht eine Verbindung in einen anderen Raum, ist unterwegs noch, was für den Raum davor
gesagt, gehört oder erlaubt wurde. Der Server zählt deshalb jedes `join`, STATE nennt dem Client die Nummer, und jede Nachricht
trägt die, zu der sie gehört; was eine andere trägt, verwerfen beide Seiten.

Umgekehrt ist der Client gegen den Server gebunden: höchstens 32 Stimmen, 64 Pakete je Stimme, 64 Nachrichten in der Schlange
(holt die App sie nicht ab, fällt die älteste Sprache weg, nie eine zuverlässige Nachricht); jede Folge von Bytes ergibt
endliche Werte.

### Nur verschlüsselt

Über UDP versiegelt netchan jedes Paket; über einen WebSocket tut es `wss://`. Die App sagt beiden Seiten, ob die Verbindung
verschlüsselt ist; ist sie es nicht, geht keine Sprache hinaus und keine hinein (`Status::Unencrypted`), außer **beide** Seiten
setzen `allow_plain` (ein Test, ein lokales Netz). Der Server erfährt das vom Client (PLAIN) und schickt ihm vorher über eine
solche Verbindung keine Sprache; was trotzdem kommt, verwirft der Client bei `Unencrypted`.

Verschlüsselt heißt nicht, dass der Server der ist, den die App meint: Ein Client, der nur eine Adresse kennt (wie
`apps/voicechat` ohne den Schlüssel der Einladung), spricht mit dem, der dort antwortet, auch mit jemandem auf dem Weg dorthin.
Was dagegen hilft, hängt vom Weg ab:

- **UDP**: Kennt die App den Schlüssel ihres Servers (`Server::set_static_key`, `public_key`), bindet `ClientConfig::server_key`
  von netchan die Verbindung an ihn. `apps/voicechat` schreibt ihn in die Einladung (`ADRESSE#SCHLÜSSEL`).
- **WebSocket**: `server_key` bewirkt hier nichts. Wer der Server ist, sagt bei `wss://` sein Zertifikat, das der Client (oder
  der Browser) gegen den Namen in der URL prüft. `ws://` sagt es niemandem.

### Das Mikrofon

`wants_microphone()` ist nur wahr, solange etwas hinausgehen könnte: verbunden, nicht stumm, und bei `Push` die Taste gedrückt.
Die App öffnet ihr `Capture` beim ersten Mal (dann erst fragt das System den Benutzer) und hält es sonst an; das Zeichen des
Systems für ein Mikrofon in Benutzung geht mit aus. Was `record` trotzdem bekommt, solange nichts hinausgehen darf (stumm, die
Taste oben, kein Raum), bewegt den Pegel (`heard`) und sonst nichts: Nichts davon wird später gesendet, auch nicht als halber
Rahmen oder als leiser Anfang eines Wortes. Ein Schub endet auch gleich mit der Taste, der Art zu sprechen, dem Kanal oder dem
Stummschalten, nicht erst mit dem nächsten Stück aus dem Mikrofon: Es steht dann schon still. Bei `Voice` muss es offen sein,
damit es Sprache erkennen kann.
Echounterdrückung und Rauschminderung sind Sache des Systems (`CaptureConfig::voice`); `front.rs` nimmt Rumpeln unter 90 Hz weg,
bringt leise und laute Stimmen auf einen Pegel und erkennt Sprache an ihrem Abstand zum Hintergrund und an ihrer Lage im
Spektrum.

Rechte einer App mit `PERMISSIONS` ([PERMISSIONS.md](PERMISSIONS.md)): `audio.input`, `audio.output` und `net.connect`, der
Server `net.listen`.

## Das Format auf der Leitung

Zahlen mit dem niedrigsten Byte zuerst. Byte 0 ist `V` (0x56), Byte 1 die Art, dann die Nummer der Aufnahme (u16, bei STATE nach
dem Stand), zu der die Nachricht gehört. Danach:

| Art | Richtung | Weg | Inhalt |
| --- | --- | --- | --- |
| 1 SAY | Client → Server | unzuverlässig | Kanal u8, seq u16, das Paket des Codecs (20 bis 80 Bytes) |
| 2 HEAR | Client → Server | zuverlässig | die gehörten Kanäle u64 (ein Bit je Kanal), dann die nicht gehörten Nummern, je u16, höchstens 255 |
| 3 VOICES | Server → Client | unzuverlässig | je Stimme: Länge des Pakets u8, Nummer u16, Lautstärke u8 (255 ist ganz), Kanal u8, seq u16, das Paket |
| 4 STATE | Server → Client | zuverlässig | Stand u8: 0 offen, 1 stumm, 2 nicht verschlüsselt, 3 nicht mehr dabei; die Nummer der Aufnahme u16. Eine andere als bisher: ein neuer Raum oder eine neue Nummer der Person, die Stimmen bisher sind vorbei |
| 5 PLAIN | Client → Server | zuverlässig | nichts: Sprache darf über diese unverschlüsselte Verbindung gehen (`ChatConfig::allow_plain`), nach jedem STATE mit einer neuen Nummer |

Das Kanal-Byte: Bits 0 bis 5 der Kanal, Bit 6 das erste, Bit 7 das letzte Paket eines Schubs. `seq` zählt Pakete, nicht Zeit, und
läuft um. Ein Client sendet nichts, bevor STATE kam: Ein Server ohne Sprachchat bekommt also nie etwas davon. HEAR schickt er
nach jedem STATE mit einer neuen Nummer, wenn er nicht alles hören will; was er bis dahin für den Raum davor sagen wollte,
schickt er nicht mehr, und der Server wirft weg, was für die Verbindung noch wartete. Was da schon unterwegs war, trägt die alte
Nummer und gilt nicht mehr: SAY, HEAR und PLAIN beim Server, VOICES beim Client. VOICES fasst alle Stimmen zusammen, die in einer Runde des Servers (bis
`take_out` `None` sagt) für einen Hörer kamen, bis `message_bytes` (1100).

**Das Paket des Codecs** ist ein Strom der arithmetischen Kodierung (32 Bit breites Intervall, höchstes Bit zuerst, hinten mit
Nullen aufgefüllt), auch die gleich wahrscheinlichen Bits gehen durch sie:

| Feld | Bits | Bedeutung |
| --- | --- | --- |
| Version | 1 | 0; eine spätere Version beginnt mit 1, ein Dekoder dieser verdeckt sie wie einen Verlust |
| Form | 1, dann 4 × 4 | ob der Prädiktor entlang der Frequenz (ab 700 Hz) an ist, seine Reflexionskoeffizienten |
| Verstärkung | 7 + 5 | die Schrittweite in Vierteloktaven, und wie viele der unteren Bänder eine Stufe feiner sind |
| Pegel | 6, dann je Band ein Symbol | der Pegel des ersten Bandes, dann die Unterschiede (höchstens ±15 halbe Oktaven) |
| Koeffizienten | der Rest | Betrag 0 bis 14 oder 15 und mehr (Elias-Gamma), dann das Vorzeichen; die Verteilung wählen der Pegel des Bandes und die zwei Beträge davor |

Ändert sich daran etwas, ändern sich das Versionsbit oder der Fingerabdruck; der Test `codec` hält beide fest.

## Grenzen

| Was | Wert |
| --- | --- |
| Abtastrate, Rahmen | 16 kHz, 20 ms (hörbar bis 7,5 kHz) |
| Sprache | 20 bis 80 Bytes je Paket, 8 bis 32 kbit/s; Voreinstellung 60 (24 kbit/s); unter 40 wird es hörbar rau |
| Was über UDP dazukommt | je Paket 57 Bytes (IP, UDP, netchan) und 7 (SAY) oder 4 + 7 je Stimme (VOICES) |
| Eine Person spricht, 24 kbit/s | 50 kbit/s zum Server, 51 kbit/s zu jedem Hörer |
| Ein Hörer mit 8 Stimmen | höchstens 410 kbit/s, 239 kbit/s, wenn der Server sie in einer Runde zusammenfasst |
| Verzögerung von Lippe zu Ohr | Netz + 40 ms (ein Rahmen, die Überlappung der Transformation) + 40 bis 300 ms Jitterpuffer (nach dem Netz) + die Puffer von Mikrofon und Lautsprechern |
| Verdeckte Verluste | ein Verlust klingt bis 110 ms aus; nach 6 fehlenden Paketen gilt ein Schub als zu Ende |
| Je Client | 32 Stimmen, 64 wartende Pakete je Stimme, 64 Nachrichten und 256 Ereignisse, die die App nicht abholt |
| Je Server | keine feste Zahl; je Paket ein Gang durch die Mitglieder des Servers |

## Datenschutz

- Das Mikrofon ist nur offen, solange die App aufnimmt; der Sprachchat sagt ihr, wann das nötig ist.
- Der Server leitet weiter, was in derselben Runde kam, und hält keine Sprache. Er hat keine Funktion zum Dekodieren, Mitschneiden
  oder Mithören.
- **Nicht Ende zu Ende verschlüsselt**: Die Verbindungen sind es, der Server sieht die Pakete. Wer ihn betreibt, könnte sie mit
  anderem Code dekodieren.
- Dass jemand einen Sprecher stumm geschaltet hat, erfährt der Server, nicht der Betroffene.
- Eine App, die aufnimmt oder mitschneidet, muss das selbst sagen; in `lib/voice` gibt es dafür nichts.

## Tests

`python build_rs.py test voicetest` (Windows, Linux, macOS; kein Mikrofon, kein Lautsprecher; die Sprache ist berechnet,
[`say.rs`](../apps/voicetest/src/say.rs)). Wie viel von Sprache übrig bleibt, sagen drei Maße
([`measure.rs`](../apps/voicetest/src/measure.rs)): die **Ähnlichkeit** der Lautstärkeverläufe in 15 Terzbändern über je eine
Viertelsekunde (0 bis 1, die Idee der veröffentlichten Maße für Kurzzeit-Verständlichkeit, mit eigener Rechnung), der Abstand der
Spektren und der Abstand zum Rauschen je 20 ms. Sie sagen, ob etwas kaputt ist und welche von zwei Fassungen besser ist; Ohren
ersetzen sie nicht. `voicetest --wav DIR` schreibt die Stimmen vor und nach dem Codec als Dateien.

| Gruppe | Prüfungen | Was |
| --- | --- | --- |
| `codec` | 37 | gleich große Pakete, vier Stimmen mit 16, 24 und 32 kbit/s und mit 5, 10 und 20 % Verlust, der Fingerabdruck, 20 000 erfundene und beschädigte Pakete |
| `front` | 12 | Sprache gegen Rauschen, Pegel, Rumpeln, NaN, die Übergänge der Lautstärke beim Mischen |
| `jitter` | 14 | Verluste, Schwankungen, Pausen, Verspätetes und Doppeltes nach dem Ende, ein Stau, Umläufe von `seq`, 200 000 sinnlose Pakete |
| `relay` | 33 | Räume, Umzüge mit Paketen unterwegs, Kanäle, Stummschalten, `Hearing`, Kontingente, die lautesten Stimmen, 100 000 zufällige Nachrichten |
| `chat` | 56 | Clients und Server auf einem simulierten Netz: Gesagtes kommt an, auch mit Verlusten und mitten im Wort; die drei Arten zu sprechen, was einen Schub beendet, eine Schlange, die niemand leert, nichts von dem, was niemand hören soll, alles je Sprecher, keine Verschlüsselung, 20 000 zufällige Nachrichten |
| `net` | 17 | `game::net`, Nachrichten der App und Stimmen auf einer echten Verbindung, über UDP und WebSocket auf localhost |

`apps/voicechat`: das Fenster im Skript und zwei Personen in einem Raum (`--test room`), das Mikrofon dabei `jfgui_AUDIO_INPUT=silence`.

## Messwerte

Gemessen am 2026-12-17 mit `voicetest` (Release-Build, die Werte der Qualität aus `--check`; die Werte in Klammern am
2026-12-22, seit die Stille genau an der Stelle der verlorenen Pakete steht).

Was von berechneter Sprache übrig bleibt (Ähnlichkeit / Abstand der Spektren / Abstand zum Rauschen; je drei Sätze):

| Stimme | 32 kbit/s | 24 kbit/s | 16 kbit/s |
| --- | --- | --- | --- |
| Mann | 0,993 / 0,7 dB / 20,8 dB | 0,986 / 1,0 dB / 17,0 dB | 0,970 / 1,4 dB / 12,3 dB |
| Frau | 0,971 / 0,9 dB / 21,7 dB | 0,951 / 1,3 dB / 18,0 dB | 0,920 / 2,0 dB / 13,0 dB |
| heisere, langsame Stimme | 0,989 / 0,8 dB / 19,5 dB | 0,980 / 1,1 dB / 15,9 dB | 0,963 / 1,6 dB / 11,2 dB |
| Mann in einem lauten Raum | 0,975 / 0,9 dB / 12,7 dB | 0,954 / 1,2 dB / 9,7 dB | 0,925 / 1,5 dB / 6,9 dB |

Verlorene Pakete bei 24 kbit/s, Ähnlichkeit mit Verdecken (in Klammern: Stille an ihrer Stelle):

| Stimme | 5 % | 10 % | 20 % |
| --- | --- | --- | --- |
| Mann | 0,973 (0,962) | 0,947 (0,911) | 0,918 (0,851) |
| Frau | 0,928 (0,900) | 0,906 (0,866) | 0,873 (0,810) |
| heisere, langsame Stimme | 0,961 (0,945) | 0,951 (0,913) | 0,921 (0,865) |
| Mann in einem lauten Raum | 0,936 (0,920) | 0,912 (0,867) | 0,886 (0,808) |

Rechenzeit (ein Kern, der Median von 200 Messungen):

| | Windows 11, Ryzen 9 5900X | Linux, Xeon E5-2680 v4 (2,4 GHz) |
| --- | --- | --- |
| 20 ms kodieren | 17 bis 20 µs | 47 bis 50 µs |
| 20 ms dekodieren | 10 bis 14 µs | 28 bis 31 µs |
| einen Verlust verdecken (nur der erste einer Reihe sucht die Tonhöhe) | 183 µs | 328 bis 337 µs |
| die Tabellen, einmal | 0,2 ms | 0,4 ms |
| der Server: 20 ms eines Raums mit 64 Personen, von denen 8 sprechen | 21 bis 39 µs | 56 bis 73 µs |

Verzögerung auf dem simulierten Netz (Anwendung mit 60 Bildern je Sekunde): bei 20 ms Netz kommt das Gesagte 92 ms nach dem
Mikrofon aus `play`, bei 60 bis 100 ms Netz und 3 % Verlust nach 232 bis 251 ms. Dazu kommen die Puffer von Mikrofon und
Lautsprechern, die niemand gemessen hat.

## Was nicht getestet ist

- **Echte Mikrofone, echte Lautsprecher, echte Stimmen.** Alles oben lief mit berechneter Sprache. Wie der Codec klingt, hat mit
  dieser Fassung niemand mit Ohren verglichen; wie gut die Echounterdrückung der Systeme ist, auch nicht.
- **Ein echtes Netz** zwischen Rechnern; simulierte Netze und localhost.
- **Browser und Android**: `lib/voice` wird dafür gebaut, seine Tests laufen dort nicht. Im Browser braucht es einen Server mit
  `wss://`. Auf Android hat `netchan` noch keinen Client ([TRANSPORT.md](TRANSPORT.md)), die App bringt ihre Verbindung also selbst mit, etwa über `netio`.

## Was nicht gebaut ist

- Ende-zu-Ende-Verschlüsselung (Schlüssel je Raum, die der Server nicht hat).
- Opus oder ein anderer verbreiteter Codec; Gespräche mit fremden Programmen (SIP, WebRTC).
- Musik, Stereo, mehr als 16 kHz.
- Doppelt gesendete Pakete gegen Verluste und eine Rate, die dem Netz folgt. Bei dauerhaft mehr als etwa 10 % Verlust hilft bisher
  nur, `speech_bytes` zu senken.
- Eigene Echounterdrückung und Rauschminderung; wo das System keine hat, braucht man Kopfhörer oder die Sprechtaste.
- Zeitdehnung im Jitterpuffer: Er wächst mit einer verdeckten Lücke und schrumpft, indem er alle zwei Sekunden höchstens ein Paket
  auslässt.
- Aufnehmen, Abschreiben, Mithören.
