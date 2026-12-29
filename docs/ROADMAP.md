# Roadmap: von der breiten zur verlässlichen Library

Stand 2026-12-28 (`main` nach 0.2.2). Diese Seite sagt, wohin JFLib will, was bis 1.0 zu tun ist und in welcher
Reihenfolge. Die Bestandsaufnahme von Oktober bis Dezember 2026 mit allen erledigten Punkten steht in
[ROADMAP_2026.md](ROADMAP_2026.md). **Kommentare im Code und Einträge im Changelog, die „ROADMAP §6“ oder „ROADMAP
Abschnitt 13, U11“ sagen, meinen jene Datei.**

- [Kurzfassung](#kurzfassung)
- [Wohin](#wohin)
- [Wo wir stehen](#wo-wir-stehen)
- [Regeln](#regeln)
- [Etappen](#etappen)
- [Als Nächstes](#als-nächstes)
- [Arbeitsliste](#arbeitsliste)
- [Messwerte](#messwerte)
- [Risiken](#risiken)
- [Offene Entscheidungen](#offene-entscheidungen)
- [Bewusst nicht](#bewusst-nicht)
- [Pflege dieser Seite](#pflege-dieser-seite)

## Kurzfassung

Was JFLib von Qt, Flutter, egui oder Bevy trennt, sind kaum noch fehlende Funktionen. Es fehlt der Nachweis, dass man sich
auf sie verlassen kann: eine API, die nicht unter einem bricht, Tests, die jeder sieht, eine geprüfte Kryptografie,
Bedienungshilfen, die ein Mensch mit einem Bildschirmleser ausprobiert hat, eine Anleitung, die auch ohne Deutsch
funktioniert, und Programme, die jemand anderes damit gebaut hat.

Deshalb gilt bis 1.0: **Kern vor Breite.** In dieser Reihenfolge:

1. **0.3** bringt heraus, was auf `main` liegt, und macht die Prüfungen öffentlich.
2. **0.4** schließt Android und die übrigen Lücken zwischen den Plattformen.
3. **0.5** macht JFLib für fremde Entwickler benutzbar.
4. **0.9** friert die API ein und lässt sie prüfen, **1.0** gibt das Versprechen ab.

Die Spiel-Engine läuft daneben in eigenem Takt. Sie hält 1.0 nicht auf und wird von 1.0 nicht festgehalten.

## Wohin

**Ziel:** Mit einer einzigen Abhängigkeit ein vollständiges, kleines, natives Programm für Windows, Linux, macOS, Android,
iOS und den Browser bauen, testen, ausliefern und aktualisieren, ohne C++-Werkzeugkette, ohne WebView und ohne
Zusammensuchen von zwanzig Crates.

**Zuerst für:** Fachanwendungen und Werkzeuge, also Büro, CAD und Diagramme, Verwaltung, Überwachung, Sicherung,
Entwicklerwerkzeuge. Dort zählen Ribbons, Docking, große Tabellen, Dokumente, PDF, Drucken, Offline-Betrieb und kleine
Pakete, und genau das ist gebaut. Danach für Begleit-Apps auf dem Telefon, danach für Spiele.

Womit JFLib gegen wen gewinnen kann:

| Gegen | Stärke von JFLib | Was heute dagegen spricht |
| --- | --- | --- |
| Qt, WinUI | Rust, MIT / Apache-2.0, ein Quelltext, Pakete und Updates eingebaut | keine stabile API, keine Langzeitversion, Tabelle ohne Filter und Bearbeiten |
| Tauri, Electron | kein WebView, ein Aussehen überall, Rechte-Manifest ohne zweite Sprache | kein Web-Ökosystem, keine Tutorials |
| Flutter | Tiefe auf dem Desktop (Ribbon, Docking, Tray, Zuordnungen, Drucken) | Muster für Telefone, Weg in die Stores |
| egui, Iced, Slint, GPUI | mehr aus einer Hand: Text, Bedienungshilfen, Dokumente, Paketierung, GUI-Tests als Skript | Gemeinschaft, Bauzeit, englische Doku |
| Bevy, Godot | deterministische Simulation in `f64`, Server ohne GPU, Netcode und GUI eingebaut | kein Editor, kein Szenenformat, kein veröffentlichtes Spiel |

**Was JFLib besonders macht:** Ein Programm mit JFLib lässt sich ohne Fenster starten, per `.uis`-Skript bedienen, als Bild und
als Baum auslesen, im laufenden Zustand untersuchen und über MCP steuern. Damit können Menschen und KI-Agenten eine
Oberfläche schreiben, sehen und prüfen, mit denselben Mitteln. Das gehört in die erste Reihe der Website.

## Wo wir stehen

| Bereich | Stand | Größte Lücke |
| --- | --- | --- |
| Oberfläche | rund 100 000 Zeilen in `lib/ui`; Tabelle, Baum, Docking, Ribbon, Rich-Text, Code-Editor, Terminal, Diagramme, sieben Stile | Bearbeiten und Filtern in Tabellen, Formularprüfung, Kombinationsfeld mit Vorschlägen |
| Windows, Linux | vollständig, x86-64 und ARM64; die Testreihe läuft für x86-64 bei jedem Push auf `main` und jedem Pull Request in CI, zuletzt 919 Skripte unter Linux und 918 unter Windows ohne Fehler (28.12.2026) | in CI rechnet eine Software-GPU, ein Tongerät fehlt; AMD, GNOME und echtes X11 ungeprüft |
| macOS, iOS | AppKit und UIKit, Metal Stufe Voll, notarisierte Pakete, VoiceOver von Hand geprüft | Drucken mehrerer Seiten, echtes iPad, Metal auf Intel-Macs |
| Android | Plan AN0 bis AN5 fertig ([ANDROID.md](ANDROID.md)), Emulator und ein Galaxy A56 | API 36, Tastatur, Maus, Stift, Pads, TalkBack, AAB |
| Browser | Chromium, Firefox, Safari; Threads, SIMD, WebGPU auf dem Desktop | Drucken, Offline-Betrieb, WebGPU in Safari |
| Bedienungshilfen | UIA, AT-SPI, NSAccessibility, UIAccessibility, Android, ARIA | nur VoiceOver hat je ein Mensch benutzt |
| Sicherheit | Wycheproof, ACVP, x509-limbo, tlsfuzzer, TLS-Anvil, Zeitkonstanz in CI, 47 Fuzz-Ziele | keine externe Prüfung; UI Automation, Apple und `gpu` nicht durchgesehen |
| Fach-Crates | PDF lesen, schreiben, signieren; XLSX, DOCX, VSDX, DXF; HTTP/3, SSH, S3, WebDAV | DOCX nur im eigenen Profil vollständig, kein PDF/A |
| 3D und Spiele | GPU-gesteuerter Renderer mit TAA, GTAO, Wasser, Wolken, Gelände; Physik, Netcode, Spielstände; zwei spielbare Spiele | viele Lichter, Lichtschatten, Szenenformat, Wegfindung, Editor |
| Veröffentlichung | vier Versionen (0.1.0 bis 0.2.2), API-Vergleich, Changelog je Crate | 0.2.2 brach 253-mal die API unter einer PATCH-Nummer, `main` seither 132-mal |
| Doku und Gemeinschaft | GUIDE und API englisch, Dokus der Engine und der Plattformen deutsch | kein Tutorial, kein CONTRIBUTING, kaum Beitragende von außen |

## Regeln

1. **Kern vor Breite.** Bis 1.0 kommt eine neue Crate nur, wenn eine vorhandene App sie braucht und sie in die
   [Stufen](#stufen-der-stabilität) eingeordnet ist.
2. **Fertig** heißt: Test in der Reihe, Doku auf Englisch, Eintrag im Changelog, auf jeder zugesagten Plattform gelaufen
   (Gerät oder Runner, nicht nur gebaut) oder dort mit einem klaren `Unavailable`. „Gebaut, mehr nicht“ ist ein eigener
   Stand und heißt auch so.
3. **Die Versionsnummer lügt nicht.** `build_rs.py release` ohne `--force`. Verlangt `api-diff` MINOR, wird es MINOR.
4. **Zahlen haben Grenzen.** Größe, Startzeit, Bildzeit und Speicher werden mit jedem Lauf gemessen und dürfen nicht
   unbemerkt wachsen ([Messwerte](#messwerte)).
5. **Fremde Eingaben kosten höchstens, was jemand erlaubt hat.** Jeder Leser hat Grenzen, einen Fuzz-Lauf und liest in
   sicherem Rust.
6. **Die Doku beschreibt, was ist.** Tabellen, die sich aus dem Code erzeugen lassen, werden erzeugt.
7. **Unsere Apps nutzen JFLib wie Fremde:** über crates.io, ohne Hintertür in private Teile.

### Stufen der Stabilität

Heute teilen sich alle Crates eine Version und ein Versprechen. Das bremst entweder die Engine oder bricht den Kern. Bis
0.5 bekommt jede Crate eine Stufe, sichtbar in README, API.md und auf docs.rs:

| Stufe | Versprechen | Crates |
| --- | --- | --- |
| **Kern** | ab 1.0 stabil nach SemVer, Fehlerbehebungen auch für die vorige Version | `rt`, `plat`, `base`, `ui`, `gfx`, `text`, `spell`, `formats`, `datetime`, `agent_*`, `img_core` mit den gängigen Bildformaten, die Stile, `jflib-build`, `cargo-jflib` |
| **Fach** | ab 1.0 stabil wie der Kern, Fehlerbehebungen aber nur in der neuesten Version | `update`, `netio`, `netpkt`, `x509`, `crypto`, `compress`, `archive`, `pdf`, `cidmap`, `sheet_io`, `doc_*`, `diagram_*`, `dxf`, `fx`, `render2d`, `datastore`, `cas`, `netfs`, die übrigen Bildformate |
| **Vorschau** | darf sich in jeder Version ändern, eigene Nummer 0.x | `render3d`, `gltf`, `game`, `game_render3d`, `physics`, `anim`, `geom`, `netchan`, `voice`, `eapm` |

Eine Crate zeigt nach außen nur Typen aus ihrer eigenen oder einer höheren Stufe; innen darf sie jede nutzen (`diagram_core` rechnet
mit `geom`, zeigt es aber nicht). Zwei Folgen, die vor 1.0 gelöst sein müssen:

- **Die Fassade.** `jflib` 1.x kann keine Crates der Version 0.x weiterreichen, ohne dass deren Brüche seine eigenen werden.
  Die Vorschau zieht deshalb in eine zweite Fassade (Arbeitstitel `jflib-engine`), die auf `jflib` aufbaut (REL4).
- **`gpu` im Kern.** `ui.gpu_view` zeigt Typen aus `gpu`. Entweder wird `gpu` samt `wgsl` und `shader` stabil, oder die Ansicht
  versteckt sie (REL5).

## Etappen

Ohne Datum, mit Bedingung: Eine Etappe ist fertig, wenn alles darunter stimmt. Die Kennungen stehen in der
[Arbeitsliste](#arbeitsliste).

### 0.3: ehrlich und grün

Heraus mit dem, was gebaut ist, und die Prüfungen dorthin, wo man sie sieht.

- 0.3.0 ist veröffentlicht, mit einer Anleitung für den Umstieg von 0.2 (REL1, REL2).
- Jeder Push auf `main` und jeder Pull Request baut und testet auf Windows und Linux (steht), ein roter Test verhindert den
  Merge (QS1); Android und Apple laufen jede Nacht (QS2).
- README, SECURITY und die Plattform-Tabellen stimmen (DOK1), `capabilities()` sagt auf jedem System die Wahrheit (PLAT1).
- Die zwölf fehlenden Ziele laufen durch den Fuzzer (SEC3), die Lieferkette ist geprüft (SEC4).
- Wer beitragen will, findet CONTRIBUTING und Vorlagen (DOK5).

### 0.4: Android gleichauf, Plattformen im Gleichstand

- Die Liste [Android](#android) ist abgearbeitet; eine App von uns steht im Play Store, zumindest im geschlossenen Test.
- Die Paritätstabelle entsteht aus dem Code, jede Lücke darin ist entweder geschlossen oder begründet (PLAT2).
- Ein Mensch hat jede Plattform mit ihrem Bildschirmleser bedient (UI1).

### 0.5: benutzbar für andere

- Wer Rust kann, baut in einer halben Stunde nach dem Tutorial eine kleine App und packt sie (DOK2). Geprüft mit drei
  Leuten, die JFLib nicht kennen.
- Doku englisch, auch Engine und Plattformen (DOK3), dazu Beispiele (DOK4).
- Tabelle mit Filtern und Bearbeiten, Formularprüfung, Kombinationsfeld mit Vorschlägen (UI2 bis UI4).
- Eine App zahlt nur, was sie nutzt (REL3), Stufen und zweite Fassade stehen (REL4).

### 0.9: Einfrieren

- Die API von Kern und Fach ist durchgesehen: Namen, Fehlerarten, `#[non_exhaustive]`, nichts Internes öffentlich (REL6).
- Kryptografie, TLS und Updates sind von außen geprüft, die Funde behoben (SEC1).
- Der `unsafe`-Code ist durchgesehen, auch UI Automation, Apple und `gpu` (SEC5).
- Ab hier zwei Versionen nacheinander ohne Bruch in Kern und Fach.

### 1.0: das Versprechen

- Mindestens drei Programme von Leuten außerhalb des Projekts sind auf 0.9 veröffentlicht.
- Es steht fest und ist aufgeschrieben, wie lange eine Hauptversion Fehlerbehebungen bekommt und welche Rust-Version sie
  braucht (REL7).
- Alles unter [Messwerte](#messwerte) mit Ziel „1.0“ ist erreicht.

### Engine, in eigenem Takt

| Stufe | Inhalt | Fertig, wenn |
| --- | --- | --- |
| **1: ein Spiel draußen** | Spiel 1 mit Namen, Server und Paketen (ENG1) | Fremde spielen es im Browser und auf dem Desktop, ein Abend mit 16 Menschen lief ohne Abbruch |
| **2: Licht und Speicher** | Licht-Cluster, Lichtschatten, Schatten mit Gedächtnis, Ladesystem mit Budget (ENG2 bis ENG6) | 256 Lichter unter 1,5 ms auf der RTX 2070 SUPER; Spiel 2 läuft auf einer Karte mit 6 GB |
| **3: für andere** | Szenenformat, Wegfindung, Klang, glTF-Kompression, `cargo jflib new --game`, englische Doku (ENG7 bis ENG13) | jemand anderes baut damit ein kleines Spiel, ohne in unsere Spiele zu schauen |
| **4: Werkzeug und Dichte** | Editor, virtuelle Geometrie, indirektes Licht (ENG14 bis ENG16) | eine Szene entsteht ganz im Editor; vierfach dichtere Stadt mit 60 Bildern/s |

## Als Nächstes

In dieser Reihenfolge. Die Arbeit an Android (5 und 6) läuft schon und geht neben 1 bis 4 weiter.

1. **DOK1**: falsche Aussagen in README, SECURITY und Plattform-Dokus berichtigen.
2. **PLAT1**: `capabilities()` auf Apple berichtigen; jfWord bietet dort Drucken an, was laut Code scheitert.
3. **SEC3** und **SEC4**: Fuzz-Ziele nachtragen, Lieferkette absichern.
4. **REL1**: 0.3.0.
5. **AND1**: API 36. Google Play nimmt seit dem 31.08.2026 weder neue Apps noch Updates mit API 35 an.
6. **AND2** bis **AND5**: Tastatur, Maus und Stift, Pads, Eingabemethode.
7. **ENG1**: Spiel 1 veröffentlichen.
8. **DOK2** und **REL3**: Tutorial und Bauzeit, bevor man um fremde Entwickler wirbt.
9. **SEC1** vorbereiten: Umfang, Prüfer, Förderung. Der Vorlauf ist lang, deshalb früh.

## Arbeitsliste

Stand: **offen**, **läuft**, **gebaut** (nicht auf echtem Gerät oder nicht von Hand geprüft), **fertig**. Alles ohne Angabe ist offen.

### Qualität und CI

Seit dem 28.12.2026 laufen `check` mit Clippy und `test --quick` für Linux und Windows (x86-64) bei jedem Push auf `main` und
jedem Pull Request (`.github/workflows/suite.yml`), auf mehrere Runner verteilt und mit lavapipe als GPU. Was dort nicht laufen
kann, sagt SKIP und steht auf der Seite des Laufs (28.12.2026: 49 Skripte unter Linux), vor allem Ton, GPU-Bilder in echten
Fenstern unter Linux und die Teile von Spiel 2, die die gebackene Welt brauchen. Android und Apple starten weiter von Hand,
Android zuletzt am 28.11.2026, Apple am 27.11.2026. `coretest` baute für Android eine Zeit lang gar nicht, ohne dass es
jemand sah.

| Nr. | Was | Fertig, wenn | Etappe |
| --- | --- | --- | --- |
| QS1 | Die Prüfung `suite` in den Regeln für `main` zur Pflicht machen (Einstellung auf GitHub). Änderungen kommen dann über Pull Requests auf `main`, nicht mehr als direkter Push | ein roter Test verhindert den Merge | 0.3 |
| QS2 | Jede Nacht: volle Reihe, Android-Emulator, macOS, iOS-Simulator, Browser. Wöchentlich: ARM64, Pakete | Läufe von selbst statt von Hand; `cargo check` nennt auch die Apple-Ziele | 0.3 |
| QS3 | Wackelnde Tests aufräumen, sobald CI einen zeigt: vor allem Grenzen in Millisekunden, die auf einem belegten Rechner nicht halten | zehn Nächte hintereinander grün | 0.4 |
| QS4 | Leistung als Test: Größe, Start, Bildzeit, Speicher, wasm je Commit festhalten, Grenze mit Spielraum | eine Verschlechterung über 5 % fällt am selben Tag auf | 0.4 |
| QS5 | Eigene Runner für echte Grafikkarten (NVIDIA, AMD, Intel, Apple), nur für `main` und nie für fremde Pull Requests | `gputest`, `uigputest`, `render2dtest`, `render3dtest` laufen jede Nacht auf vier Herstellern | 0.5 |
| QS6 | Clippy über die Gruppen `correctness` und `suspicious` hinaus, Gruppe für Gruppe; Formatierung festlegen; Abdeckung für Kern und Kryptografie messen | Regeln stehen in CONTRIBUTING und laufen in CI | 0.5 |
| QS7 | Reproduzierbare Pakete | zwei Rechner bauen aus demselben Commit dieselben Bytes | 1.0 |

### Veröffentlichung und API

| Nr. | Was | Fertig, wenn | Etappe |
| --- | --- | --- | --- |
| REL1 | 0.3.0 mit dem Stand von `main`: HTTP/2, QUIC, HTTP/3, SSH neu, `netfs`, `voice`, `anim`, `datastore` auf der Platte, der Ausbau von `render3d` und `physics` | auf crates.io, Doku gebaut, Tag gesetzt | 0.3 |
| REL2 | Zu jeder Version mit Brüchen eine Anleitung für den Umstieg, aus `api-diff` vorbereitet | eine App auf 0.2.2 kommt damit in einem Durchgang auf 0.3 | 0.3 |
| REL3 | Features für die Fassade. Heute gibt es nur `std` und `unwind`, jede App baut alle 77 Crates samt Engine und PDF: 2:49 min statt 1:29 min für `ui` mit einem Stil (4 Kerne, 28.12.2026) | `jflib` ohne Angabe baut nur den Kern; `net`, `pdf`, `office`, `diagram`, `gpu` schalten den Rest zu | 0.5 |
| REL4 | Stufen und zweite Fassade für die Vorschau | `jflib` enthält keine Crate der Stufe Vorschau mehr | 0.5 |
| REL5 | Entscheiden, ob `gpu`, `wgsl` und `shader` stabil werden | steht in [VERSIONING.md](VERSIONING.md) | 0.5 |
| REL6 | Durchsicht der öffentlichen API, Crate für Crate. Auch das, was `api-diff` nicht sieht: `PERMISSIONS`, `PACKAGE`, Skriptsprache | jede Kern- und Fach-Crate hat ein Protokoll der Durchsicht | 0.9 |
| REL7 | Zusagen aufschreiben: Unterstützungsdauer, älteste Rust-Version (heute 1.98, ohne Regel), älteste Systeme | eigener Abschnitt in VERSIONING.md | 0.9 |
| REL8 | Veröffentlichen aus CI statt vom eigenen Rechner: Trusted Publishing auf crates.io, signierte Tags, Herkunftsnachweis | kein Token mehr auf einem Rechner | 0.5 |
| REL9 | Große Apps in eigene Repositories, wie JFPainter, Kritzel und JFNetworker: zuerst JFDiagrammer und Spiel 2, dann BackupCraft. `apps/` hat rund 690 000 Zeilen, die Hälfte der Einträge unter `[Unreleased]` gehört Apps und Tests | die Library baut und testet ohne sie; sie bauen gegen crates.io | 0.5 |

### Sicherheit

| Nr. | Was | Fertig, wenn | Etappe |
| --- | --- | --- | --- |
| SEC1 | **Externe Prüfung** von `crypto`, `x509`, `netio::tls` und `update`. Mögliche Förderer vorher ansprechen (etwa NLnet, Sovereign Tech Agency, OSTIF) | Bericht veröffentlicht, Funde behoben | 0.9 |
| SEC2 | **Austauschbares TLS**: eine Schnittstelle, hinter der auch eine andere Umsetzung arbeiten kann (die des Systems oder rustls in einer App mit `std`). Eigene Kryptografie ist für viele Firmen der erste Ablehnungsgrund, auch nach einer Prüfung | `netio::http` läuft mit einem fremden TLS, ein Beispiel zeigt es | 0.5 |
| SEC3 | Fuzzing vervollständigen: zwölf Ziele aus `tools/net_fuzz` fehlen in `cov_fuzz.py` (SSH, HPACK, HTTP/2, QUIC, QPACK, HTTP/3), dazu die Dateiformate aus [ROADMAP_2026.md](ROADMAP_2026.md) §13 (U25) | jede Nacht eine Runde in CI, der Korpus bleibt erhalten | 0.3 die zwölf, 0.4 der Rest |
| SEC4 | Lieferkette: `cargo-deny` für die fremden Crates, Actions auf SHA festgelegt, SBOM aus `cargo jflib package` | jedes Paket bringt seine Stückliste mit | 0.3, SBOM 0.5 |
| SEC5 | `unsafe` durchsehen: UI Automation (rund 370 Stellen), Apple, `gpu` (rund 300). `plat` hat rund 3300 Zeilen mit `unsafe` | [PLAT_INPUTS.md](PLAT_INPUTS.md) hat keine offenen Wege mehr; jeder neue Block sagt, warum er gilt | 0.9 |
| SEC6 | Vorgaben für den Speicher: `IMG_MAXPX_DEF` lässt eine JPEG von 288 Byte rund 1 GiB anlegen, `gltf::Limits::DEFAULT` ebenso | kleinere Vorgaben, große Grenzen nur auf Wunsch | 0.3 (Bruch) |
| SEC7 | RSA-Schlüssel erzeugen: zeitkonstant oder nur hinter einem Namen, der davor warnt | niemand nimmt es aus Versehen für echte Schlüssel | 0.4 |
| SEC8 | Sperrlisten: OCSP selbst abfragen, CRLs lesen; danach ML-DSA | in `netio` einschaltbar | 0.9 |
| SEC9 | Updates: ein Wächter für Versionen, die beim Start hängen, danach Delta-Updates, Wechsel des Schlüssels als geübter Ablauf | eine absichtlich hängende Version rollt von selbst zurück | 0.5 |
| SEC10 | Sandkasten: unter Windows sperrt er heute keine Pfade (AppContainer prüfen); Leser fremder Dateien wahlweise in einem eigenen Prozess, denn mit `panic = "abort"` beendet ein Fehler darin die ganze App | ein absichtlich kaputter Decoder reißt die App nicht mit | nach 1.0 |
| SEC11 | Cyber Resilience Act der EU: ab 11.12.2027 gilt er voll, Hersteller melden schon seit 11.09.2026. Klären, was er für das Projekt heißt und was Nutzer von JFLib in verkauften Produkten brauchen (Stückliste, Meldeweg, Zeitraum für Fehlerbehebungen) | eine Seite in der Doku, von jemandem mit Rechtskenntnis gelesen | 0.9 |

### Plattformen

| Nr. | Was | Fertig, wenn | Etappe |
| --- | --- | --- | --- |
| PLAT1 | `plat::capabilities()` auf Apple berichtigen: es meldet dort dieselben 13 Dienste wie unter Windows und Linux, auch Drucken auf iOS und Plugins | ein Test auf jedem Ziel ruft jeden gemeldeten Dienst auf | 0.3 |
| PLAT2 | Paritätstabelle aus dem Code erzeugen, für README und Website | `build_rs.py check` meldet eine veraltete Tabelle | 0.4 |
| PLAT3 | Standort und Bewegungssensoren unter Windows (WinRT), Linux (GeoClue, iio-sensor-proxy) und macOS | dieselbe API wie auf dem Telefon | 0.5 |
| PLAT4 | Kamera, auf allen Systemen mit Recht und Rückfrage; heute gibt es keine API. Danach ein Video-Bild als Widget | eine App liest einen QR-Code auf Telefon und Rechner | nach 1.0, früher mit einer App, die es braucht |
| PLAT5 | Mikrofon und Ton mit echten Geräten prüfen; Wahl des Geräts | je System einmal von Hand gehört | 0.4 |

#### Android

Der Plan AN0 bis AN5 ist fertig. Offen ist, was darüber hinausgeht:

| Nr. | Was | Fertig, wenn | Etappe |
| --- | --- | --- | --- |
| AND1 | **API 36.** Dort ruft Android `onBackPressed` nicht mehr auf, `GalleryActivity` braucht also `OnBackInvokedCallback` (für API 26 bis 32 der alte Weg). Ab 600 dp Breite gelten feste Ausrichtung und Größe nicht mehr. API 37 folgt voraussichtlich im August 2027 | `targetSdk 36` in `tools/android.py` und `cargo jflib android`, Zurück mit Vorschau, freie Größe auf einem Tablet geprüft | 0.4, zuerst |
| AND2 | Tastatur: heute nur Buchstaben und elf Sondertasten. Es fehlen F-Tasten, Bild auf und ab, Strg mit Ziffern, tote Tasten, gehaltene Tasten (Drücken und Loslassen gehen zusammen hinaus) | `inputtest` ist gleich mit Windows | 0.4 |
| AND3 | Maus mit mehreren Tasten und waagrechtem Rad; Stift mit Druck und Neigung | wie `plat` sie auf Windows und iPad meldet | 0.4 |
| AND4 | Pads und gefangene Maus, auch auf iOS die Pads | Spiel 1 lässt sich mit einem Pad steuern | 0.4 |
| AND5 | Eingabemethode: den Text um die Einfügemarke auch in selbst gezeichneten Feldern geben, Vorschlagstext unterstreichen | Autokorrektur und Vorschläge in jfWord wie in `EditText` | 0.4 |
| AND6 | TalkBack von Hand, dazu die vergrößerte Schrift | Prüfliste in ANDROID.md, von einem Menschen abgehakt | 0.4 |
| AND7 | Beenden durch das System überleben: Zustand sichern und wiederherstellen, `onTrimMemory` als Ereignis | jfWord verliert nichts, wenn Android es im Hintergrund beendet | 0.4 |
| AND8 | AAB mit beiden Prozessoren, Upload-Schlüssel, Play App Signing (Schritte in [PACKAGING.md](PACKAGING.md)) | die Play Console nimmt das Paket an | 0.4 |
| AND9 | Geräte: Adreno, Mali, Android 8 bis 14, geteilter Bildschirm, Faltgerät. Bisher liefen nur API 35 und 36 | mindestens vier Geräte oder ein Gerätedienst; sonst `MIN_API` anheben | 0.4 |
| AND10 | `netchan` über UDP: abgeschaltet, obwohl Android seit AN2 Sockets hat | `nettest` läuft im APK | 0.4 |
| AND11 | Arbeit im Hintergrund (Vordergrunddienst, WorkManager) | entschieden, siehe [Offene Entscheidungen](#offene-entscheidungen) | 0.5 |

#### Apple, Windows, Linux, Browser

| Nr. | Was | Fertig, wenn | Etappe |
| --- | --- | --- | --- |
| APL1 | Drucken: mehrere Seiten auf macOS, überhaupt auf iOS | jfWord druckt auf beiden | 0.4 |
| APL2 | Ausgabe der UI über die GPU ist auf Apple aus; Ansichten werden deshalb zurückgelesen | neu gemessen und entschieden, Zeitstempel in Metal da | 0.4 |
| APL3 | Echtes iPad (Stift, Stage Manager, Trackpad), mehrere Fenster, Ziehen zwischen Apps | Prüfliste in [APPLE.md](APPLE.md) abgehakt | 0.5 |
| APL4 | Intel-Macs: Metal auf echter Hardware, solange es GitHubs Intel-Runner gibt | geprüft oder als „ohne Gewähr“ gekennzeichnet | 0.5 |
| WIN1 | Benachrichtigungen mit Schaltflächen (WinRT), signiertes MSIX und Updates über App Installer | auf einem fremden Rechner geprüft | 0.5 |
| WIN2 | Remote-Desktop, zwei Grafikkarten, HDR, Verlust des Treibers; PlayStation-Pads ohne Steam | Prüfliste in [GPU.md](GPU.md) | 0.5 |
| WIN3 | Ein echtes Gerät mit ARM64 | alle Skripte und `gputest` dort grün | 0.5 |
| LIN1 | GNOME-Sitzung, echtes X11, AMD, 125 und 150 % von Hand | offene Punkte in [LINUX_TESTPLAN.md](LINUX_TESTPLAN.md) erledigt | 0.4 |
| LIN2 | Signiertes RPM, Flatpak auf Flathub, eine App von uns dort | installierbar ohne eigenes Zutun | 0.5 |
| WEB1 | Drucken, Offline-Betrieb (Service Worker), Sprache der Seite folgt der App | `gallery` lässt sich als App installieren | 0.5 |
| WEB2 | WebGPU in Safari, auf Linux und auf Telefonen; Eingabemethoden echter Systeme | Matrix in GPU.md ohne „ungeprüft“ | 0.5 |

### Oberfläche und Bedienungshilfen

| Nr. | Was | Fertig, wenn | Etappe |
| --- | --- | --- | --- |
| UI1 | **Bildschirmleser von Hand**: Narrator und NVDA, Orca, TalkBack, dazu einer im Browser. Am besten mit jemandem, der sie täglich nutzt | Prüfliste je System, Funde behoben | 0.4 |
| UI2 | **Tabelle**: Zellen bearbeiten, Filter in der Kopfzeile, Spalten verschieben, ausblenden und fixieren, Baumtabelle, Kopieren als Tabelle | jfWord, JFNetworker oder BackupCraft wirft eigenen Code dafür weg | 0.5 |
| UI3 | Formulare: Prüfung je Feld mit Meldung, Zusammenfassung, Sprung zum ersten Fehler, auch für Bildschirmleser | die Einstellungen von BackupCraft nutzen es | 0.5 |
| UI4 | Kombinationsfeld mit Eingabe und Vorschlägen; Eigenschaftenliste mit Editoren je Typ | JFDiagrammer nimmt die Liste für seine Shape-Daten | 0.5 |
| UI5 | Telefon: Blatt von unten, Ziehen zum Aktualisieren, Wischaktionen, Seitenwechsel mit Bewegung | `androidGallery` zeigt alle, auf iOS wie auf Android | 0.5 |
| UI6 | Diagramme: Punkte, Heatmap, Kreis, Achsen mit zwei Skalen, Zoom | `datagallery` | nach Bedarf |
| UI7 | Bidi im Rich-Text- und Code-Editor, Bilder und Tabellen im Rich-Text, Mehrfach-Cursor und Zeilenumbruch im Code-Editor | offene Punkte aus ROADMAP_2026.md §5 und §6 | nach 0.5 |
| UI8 | Zugriffstasten in Dialogen, Fenster mit eigenem Rahmen per Tastatur bewegen | `kbnav`-Skripte | 0.9 |
| UI9 | Ein dokumentiertes Muster für eigene, wiederverwendbare Komponenten mit eigenem Zustand; wo es hakt, kleine Hilfen in `ui` | eine mittelgroße Beispiel-App kommt ohne Kniffe aus | 0.5 |

Der unmittelbare Modus bleibt. Ein zweites, deklaratives Modell daneben würde Doku, Tests und Beispiele verdoppeln.

### Dokumentation und Gemeinschaft

| Nr. | Was | Fertig, wenn | Etappe |
| --- | --- | --- | --- |
| DOK1 | Falsches berichtigen. README: „no sound yet“ auf macOS, Safari ungeprüft. SECURITY.md: „no DNSSEC validation“ (es gibt sie zum Einschalten), HTTP/2, QUIC und HTTP/3 fehlen. TRANSPORT.md und PERMISSIONS.md: Android ohne Sockets. RENDER3D, ANIM, PHYSICS: „nicht gebaut“ bei Nebel, Wasser, Skinning auf der GPU und Höhenfeldern | die genannten Stellen stimmen | 0.3 |
| DOK2 | Tutorial: von `cargo jflib new` über Zustand, Layout, Dialog, Datei und Test zum Paket, in etwa sieben kurzen Kapiteln | drei fremde Leute kommen ohne Hilfe durch | 0.5 |
| DOK3 | Englisch für alles, was Nutzer lesen: Engine, GPU, Plattformen. Pläne und Messprotokolle dürfen deutsch bleiben, getrennt in einem Ordner `docs/plan/` | die Website zeigt keine Seite mit „German“ unter Reference | 0.5 |
| DOK4 | `examples/` mit kleinen, eigenständigen Programmen: Tabelle mit Datenbank, HTTP-Client, Tray-App, PDF-Betrachter, 3D-Ansicht, `std` mit tokio | CI baut jedes gegen die veröffentlichte Version | 0.5 |
| DOK5 | CONTRIBUTING, Verhaltensregeln, Vorlagen für Issues und Pull Requests, beschriftete Einstiegsaufgaben | ein fremder Beitrag kam ohne Rückfragen durch | 0.3 |
| DOK6 | Doku je Version auf jflib.org; Vergleichsseite mit Quelltext und Messweg, nicht nur mit Häkchen | dieselbe kleine App in vier Bibliotheken: Zeilen, Größe, Start, Speicher, Bauzeit | 0.5 |
| DOK7 | Der Satz „designed to be used by AI Agents, not by Humans“ in der README schreckt genau die ab, die JFLib gewinnen will. Vorschlag: „für Menschen und Agenten gebaut“ mit dem Beispiel aus [Wohin](#wohin) | entschieden, siehe [Offene Entscheidungen](#offene-entscheidungen) | 0.3 |
| DOK8 | Entscheidungen festhalten: Warum so und nicht anders, je eine kurze Seite. Heute stehen sie verstreut in Plänen | die zwanzig wichtigsten sind da | 0.5 |
| DOK9 | Aufräumen: `Dokument.docx` und `jfword-rich-pages-edited.docx` im Wurzelordner sehen nach Testausgabe aus, `Todo.md` ist überholt | weg oder erklärt | 0.3 |

### Spiel-Engine

Von den Stufen in [GAME.md](GAME.md) sind G7a bis G7j bis auf Reste gebaut, G7k (Bild) und G7l (Licht und Luft) zum Teil; G7m
(virtuelle Geometrie), G7o (Editor) und G7p (Auszug) sind offen. Die Leistung hat ihren eigenen Plan,
[LEISTUNG_PLAN.md](LEISTUNG_PLAN.md); seine Nummern stehen hier in Klammern.

| Nr. | Was | Fertig, wenn | Stufe |
| --- | --- | --- | --- |
| ENG1 | **Spiel 1 veröffentlichen**: Name, App-Kennung, Server im Netz, Safari, Pads von Hand, eine Runde mit echten Mitspielern über WLAN und Mobilfunk | siehe Stufe 1 | 1 |
| ENG2 | **Licht-Cluster.** Jedes Fragment geht heute durch alle Lichter: 0,11 ms je Licht, 64 kosten 7,2 ms, 256 rund 30 ms | 256 Lichter unter 1,5 ms, Bild gleich dem alten Weg | 2 |
| ENG3 | Schatten für Punkt- und Spotlichter in einem Atlas, nach Wichtigkeit | 16 Lichter mit Schatten im Budget | 2 |
| ENG4 | Schatten mit Gedächtnis (F1), Zeichenbefehle nur für Sichtbares (D3) | 0,5 bis 0,8 ms weniger in der Stadt | 2 |
| ENG5 | Ladesystem mit Speicherbudget (B6, B9), Hänger im Tiefflug (E1 bis E3), leerer Platz in den Netzbecken (B13) | kein Bild über 33 ms; 6-GB-Karte reicht | 2 |
| ENG6 | Viele bewegte Dinge: 10 000 Änderungen kosten 5,1 ms, 100 000 rund 48 ms auf der CPU (Ryzen 5 3600). Dicht gepackt auf mehreren Kernen schreiben oder auf der GPU bewegen | 100 000 unter 5 ms | 2 |
| ENG7 | Szenenformat: Komponenten mit Namen und Schema, Vorlagen (Prefabs), Hierarchie, Speichern und Laden; das ECS mit Abfragen über mehr als zwei Spalten | eine Szene geht verlustfrei durch Datei und zurück; Grundlage für ENG14 | 3 |
| ENG8 | Wegfindung aus den Spielen in die Library: begehbare Flächen aus den Kollisionsdaten, Suche mit Budget, Ausweichen, auf jedem System dasselbe Ergebnis | Spiel 1 und Spiel 2 nutzen sie statt ihres eigenen Codes | 3 |
| ENG9 | glTF: `KHR_mesh_quantization`, `KHR_texture_transform`, `EXT_meshopt_compression`, `KHR_texture_basisu`, danach Draco; Morph-Ziele auch anwenden, nicht nur lesen | die Beispieldateien von Khronos dazu laden und sehen richtig aus | 3 |
| ENG10 | Klang aus Spiel 2 in `lib/game`: Busse, Hall, Verdeckung, Doppler; lange Musik streamen statt ganz entpacken; Opus | Spiel 2 wirft seinen eigenen Mischer weg | 3 |
| ENG11 | Physik: mehrere Formen je Körper, Ragdoll aus einem Skelett, Auftrieb; danach getrennte Inseln auf mehreren Kernen, mit denselben Prüfsummen | 1339 Körper unter 5 ms (heute 14,8 auf einem Kern des i7-1165G7) | 3 |
| ENG12 | Animation in der Library: Stufen nach Entfernung und Menschenmengen (heute Code von Spiel 2), Detailstufen für Figuren | 500 Figuren im Budget, ohne Code im Spiel | 3 |
| ENG13 | Einstieg: `cargo jflib new --game`, drei kleine Beispiele, englische Doku; Namen für RenderDoc, Zeitstempel in Metal und WebGPU | siehe Stufe 3 | 3 |
| ENG14 | **Editor** (G7o) auf `lib/ui`: Szenenbaum, Inspektor, Griffe, Assets, Spielen im Editor; GameCAD wird ein Teil davon | siehe Stufe 4 | 4 |
| ENG15 | Virtuelle Geometrie (G7m, F2) | vierfach dichtere Stadt unter 4 GB mit 60 Bildern/s | 4 |
| ENG16 | Indirektes Licht über Sonden, Reflexionssonden, danach Strahlen, wo die Karte sie kann | Innenräume ohne von Hand gesetzte Hilfslichter | 4 |
| ENG17 | Andere Hardware (F5): AMD, Intel Arc, M-Serie, Telefone; ASTC (I3); die neuen Durchgänge auf Android und iOS auch zeichnen, nicht nur bauen | Klassen der Qualität stützen sich auf Messungen | 2 bis 3 |
| ENG18 | Rechte an Inhalten: `apps/game2/content/vorlagen` (119 MB) gehört J4FF und steht nicht unter unseren Lizenzen; festgehalten ist nur, dass die Erlaubnis weitergegeben wurde. Dazu echte Namen von Waffen und Fahrzeugen | von J4FF selbst schriftlich, was erlaubt ist (Weitergabe, Verkauf, Änderung), bevor Spiel 2 erscheint; die Namen geprüft; die Dateien in dessen eigenem Repository | vor jeder Veröffentlichung von Spiel 2 |

Was die Engine **nicht** als Nächstes braucht: Pfadverfolgung, Stoffsimulation, einen parallelen Scheduler ohne Messung, die ihn
verlangt, und ein drittes Spiel, bevor das erste draußen ist.

### Fach-Crates

| Nr. | Was | Etappe |
| --- | --- | --- |
| FACH1 | `doc_*`: fremde DOCX-Dateien vollständig erhalten und bearbeiten, danach ODT | 0.5 bis 1.0, nach dem Bedarf von jfWord |
| FACH2 | `pdf`: PDF/A schreiben und prüfen, Barrierefreiheit beim Schreiben (Tags), übrige Punkte aus ROADMAP_2026.md §13 | 0.9 |
| FACH3 | `datastore`: Zurücklegen des ganzen Standes erkennen (U27b), im Browser über OPFS (U27c), Lesen ohne Schreiber zu sperren | 0.5 |
| FACH4 | `cas` und `netfs`: SSH-Subsystem, sobald `netio::ssh` es kann, mehrere Prozesse je Repository; im HTTP-Client abschaltbar, dass er PUT und DELETE nach einer abgerissenen Verbindung wiederholt (Speicher mit Sperre dürfen das nicht); BackupCraft bietet S3, WebDAV und SFTP an | 0.5 |
| FACH5 | `netchan` und `voice` außerhalb des Labors: WLAN, Mobilfunk, `wss:`, echte NATs, Anmeldung der Clients | mit Stufe 1 der Engine |
| FACH6 | `base` von den Laborwerkzeugen befreien (`cmdtree`, `hashring`, `metrics`), `eapm` nur weiterführen, wenn JFNetworker es braucht | 0.5 (Bruch) |

## Messwerte

Woran man sieht, dass es vorangeht. Einmal je Version eintragen. Die Ziele sind Schätzungen; ist eines falsch gesetzt, wird es mit
Begründung geändert.

| Wert | Heute | Ziel | bis |
| --- | --- | --- | --- |
| Skripte der Testreihe, die CI auf x86-64 bei jedem Push auf `main` und jedem Pull Request startet | alle schnellen: 919 Linux, 918 Windows | so bleiben | immer |
| Brüche der API unter einer Nummer, die keine verspricht | 253 (0.2.2) | 0 | 0.3 |
| Bildschirmleser, die ein Mensch geprüft hat | VoiceOver | dazu Narrator, NVDA, Orca, TalkBack | 0.4 |
| Hersteller von Grafikkarten in der nächtlichen Reihe | 0 | 4 | 0.5 |
| Erster Bau einer App mit `jflib`, Entwicklung, 4 Kerne | 2:49 min | unter 1:30 min | 0.5 |
| Größe der leeren App, Windows x86-64 | 3,81 MB (Website, November) | nicht über 4 MB | immer |
| `gallery` als wasm, gepackt | 1,40 bis 1,43 MB | nicht über 1,5 MB | immer |
| Seiten unter Reference auf Englisch | 14 von 29 | alle | 0.5 |
| Programme von Leuten außerhalb des Projekts | keines bekannt | 3 | 1.0 |
| Anteil des aktivsten Kontos an den Commits | 98 % (seit dem 21.12.2026) | unter 80 % | 1.0 |
| Externe Sicherheitsprüfung | keine | eine, Funde behoben | 0.9 |
| Spiel 2, Übungsplatz und Dorf, 1080p, RTX 2070 SUPER | 77 bis 82 Bilder/s | 82 auch im Gefecht, 60 auf Mittelklasse | Engine, Stufe 2 |
| Spiel 2, Grafikspeicher mit Landstrich | 4,79 GB | 3,5 GB | Engine, Stufe 2 |

## Risiken

| Risiko | Was dagegen hilft |
| --- | --- |
| **Zu viel für zu wenige.** Rund 800 000 Zeilen in `lib/` ohne erzeugte Shader, fast alle Commits von einem Konto | Stufen der Stabilität, Apps ausziehen (REL9), Entscheidungen aufschreiben (DOK8), Beitragende gewinnen (DOK5) |
| **Diese Menge Code kann kein Mensch ganz lesen**, und ein großer Teil entstand mit KI-Agenten | die Prüfungen sind das eigentliche Vermögen: unabhängige Referenzen, fremde Testreihen, Fuzzing, externe Prüfung; Durchsicht durch einen Menschen zuerst dort, wo Geheimnisse und fremde Bytes ankommen |
| **Eigene Kryptografie** wird abgelehnt, ehe jemand den Rest ansieht | SEC1 und SEC2 |
| **Systeme ändern sich** (API 36 auf Android, neue macOS-Versionen, Ende des Intel-Runners bei GitHub) | nächtliche Läufe mit Vorabversionen, eine Liste der Fristen in PACKAGING.md |
| **Die Engine verdrängt den Kern.** Seit 0.2.2 nennt der Changelog rund 360 Neuerungen für Spiele, 3D und Diagramme und 21 für `ui` | getrennte Fassade, getrennter Takt, je Etappe ein fester Anteil für den Kern |
| **Ein Bruch zu viel** vertreibt die ersten Nutzer | Regel 3, Anleitungen (REL2), veraltete Wege eine Version lang behalten |

## Offene Entscheidungen

Jede mit einem Vorschlag; entschieden wird vom Eigentümer. Wer entscheidet, trägt Datum und Ergebnis ein.

| Nr. | Frage | Vorschlag |
| --- | --- | --- |
| 1 | Zweite Fassade für Engine und Vorschau, eigene Versionsnummer? | ja, mit 0.4 oder 0.5. Passt zu Entscheidung E2 und Stufe G7p in GAME.md; `render3d` darf im Repository bleiben |
| 2 | Welche Apps ziehen aus? | JFDiagrammer und Spiel 2 zuerst; `gallery`, `template`, `jfWord` und die Test-Apps bleiben |
| 3 | TLS austauschbar machen? | ja, das eigene bleibt Vorgabe |
| 4 | Der Satz über KI-Agenten in der README | umformulieren (DOK7) |
| 5 | Sprache der Doku | Englisch für Nutzer, Deutsch für Pläne |
| 6 | Kleinere Vorgaben für Bildgröße und glTF (SEC6) | 2^26 Pixel (67 Megapixel) statt 2^28, mit 0.3 |
| 7 | Arbeit im Hintergrund auf Android | WorkManager erst, wenn BackupCraft oder JFNetworker aufs Telefon kommt |
| 8 | Fehlerberichte an Mesa und Intel über die umgangenen Treiberfehler | ja, sie helfen auch uns |
| 9 | App Store als Ziel für iOS und macOS | nach 0.5, mit derselben App wie im Play Store |
| 10 | Anbindung an andere Sprachen (C, Python, C#) | erst nach 1.0, dann eine C-Schnittstelle über einem kleinen Teil |

## Bewusst nicht

- **Alles nachbauen, was es gibt.** Eine App mit `std` nimmt fremde Crates; JFLib muss damit gut zusammenspielen, nicht sie ersetzen.
- **WebView einbetten**, Konsolen, VR, eine Nachbildung von Unreal.
- **D3D12 und GPU-Rasterung der Widgets**, solange keine Messung sie verlangt. Ohne Vulkan zeichnet die UI auf der CPU.
- **Konten, Shop, Matchmaking, Anti-Cheat** in der Engine.
- **32-Bit-Systeme.**

## Pflege dieser Seite

- Wer einen Punkt erledigt, streicht ihn hier und schreibt das Ergebnis in den Changelog und die Doku der Crate. Erledigtes
  sammelt sich hier nicht mehr an.
- Neue Punkte brauchen Nummer, Etappe und ein „Fertig, wenn“, das jemand anderes nachprüfen kann. Nummern werden nicht neu vergeben.
- Einzelheiten und Messungen gehören in die Pläne ([ANDROID.md](ANDROID.md), [APPLE.md](APPLE.md), [GAME.md](GAME.md),
  [LEISTUNG_PLAN.md](LEISTUNG_PLAN.md)), nicht hierher.
- Zu jeder Version: Messwerte eintragen, Etappe prüfen, „Als Nächstes“ neu ordnen.
- Kleinere offene Reste aus der alten Liste, die hier nicht stehen, bleiben in [ROADMAP_2026.md](ROADMAP_2026.md) unter „Es
  fehlen“ und „Offen“ ihrer Punkte. Sie kommen hierher, sobald jemand sie braucht.
