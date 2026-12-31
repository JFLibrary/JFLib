# Apple-Plan: macOS und iOS nativ

Nachtrag 2026-11-24: Die Restliste von iOS (AP5) ist umgesetzt: Teilen (`plat::share`, auf allen Systemen außer
Linux), Bildschirm anlassen, Textgröße des Systems, Lesezeichen gewählter Dateien, Drehen mit der GPU-Ausgabe geprüft;
dazu der Fehler, dass Änderungen der Einstellungen im laufenden Betrieb die App auf iOS nie erreichten (siehe AP5).

Nachtrag 2026-11-19: AP9 (iPadOS) ist umgesetzt und im iPad-Simulator geprüft; was ein echtes iPad braucht, steht
unter AP9 als ungeprüft.

Nachtrag 2026-11-10: AP5 ist auch von Hand auf dem iPhone geprüft, AP8 (Pakete, Updates, CI, Developer ID und
Notarisierung, Dokumentation und Website) ist fertig, AP1 (Safari auf dem Mac und dem iPhone) ebenso. AP6 (Metal) ist bis AP6f gebaut (Stufe
Basis, macOS, iOS-Simulator und iPhone, mit Metal 3 auch Stufe Voll (AP6g); die UI-Ausgabe ist dort standardmäßig aus, unter AP6).

Stand 2026-11-09, auf Basis von `main` ba9e6d03. Umgesetzt sind AP0 (Mac und iPhone bereit), AP2 (Bau, `rt`
und der Kern von `plat`), AP3 (`plat` ohne Fenster), AP4 (Fenster auf macOS), AP7 (Desktop-Dienste) und AP5 (iOS) bis
auf die Prüfung von Hand auf dem iPhone. Die Aufwände sind geschätzt.

## Ziel

Die Programme der Bibliothek laufen nativ auf einem Mac mit Apple Silicon (`aarch64-apple-darwin`) und auf dem
iPhone (`aarch64-apple-ios`, im Simulator `aarch64-apple-ios-sim`). Gebaut und getestet wird auf dem Mac, gesteuert
vom PC aus per SSH. Windows, Linux, Android und Web ändern sich dabei nicht.

Nicht Teil dieses Plans: Intel-Macs (eigener Plan: [INTEL_MAC.md](INTEL_MAC.md)), der App Store als Ziel,
native Plugins auf iOS. Das iPad kam am 2026-11-11 als AP9 dazu.

**Intel-Macs (2026-11-14):** Seit [INTEL_MAC.md](INTEL_MAC.md) läuft das Programm eines Macs auch auf Intel-Macs
(`x86_64-apple-darwin`, macOS 13 und neuer). `build_rs.py --target mac --arch x86_64` baut den Intel-Teil nach
`build/mac-x86_64/`, und die `.dmg` enthält ein Universal-Programm für beide Prozessoren. Geprüft wird unter Rosetta 2
auf dem Mac mini und auf GitHubs Intel-Runner; Metal auf Intel- und AMD-GPUs ist gebaut, aber nicht geprüft.

## Ausgangslage

Heute laufen macOS und iOS nur über `--target web` (README, Tabelle der Plattformen). Den Stil `macos` gibt es schon,
er ist von der Plattform unabhängig.

Was hilft:

- **Android ist die Vorlage.** Android läuft auf ARM64 mit einer libc (Bionic) statt eigener Syscalls, und ein
  dünner Host (Java, `android/`) treibt die Oberfläche. `rt` wählt dort `portable/cpu.rs`, `portable/math.rs`,
  `aarch64/fx.rs` und `android.rs` (`lib/rt/lib.rs`), `plat` nimmt den gemeinsamen Host-Adapter `web.rs` mit den
  Android-Teilen. Genau so kann iOS laufen, und `rt` kann für beide Apple-Ziele fast dieselbe Auswahl treffen.
- **NEON** (`lib/simd/neon.rs`) und `rt/aarch64/fx.rs` gibt es seit ARM6.
- **Die Oberfläche rastert auf der CPU.** Für das erste Bild reicht es, fertige Pixel anzuzeigen.
- **GPU ist entschieden** (ROADMAP §8, [GPU.md](GPU.md)): Metal für Apple, Shader aus WGSL mit dem eigenen Compiler,
  später auch nach MSL.
- **Std-Programme** (CR6, Feature `std`) sind auf Apple ohne Zusatzarbeit möglich, std ist dort vollständig.

Was fehlte (2026-11-08): jede Zeile Apple-Code. `target_os = "macos"` kam im ganzen `lib/` einmal vor. `build_rs.py`
kannte kein Apple-Ziel, die Update-Manifeste kein `macos-aarch64`.

## Entscheidungen (Vorschläge)

1. **Gebaut wird auf dem Mac.** Das SDK von Apple darf nur auf Apple-Hardware laufen, Xcode bringt Simulator,
   Gerätewerkzeuge und `codesign`. Der PC steuert per SSH, wie beim Fedora-Rechner.
2. **libSystem statt eigener Syscalls.** macOS hat keine stabile Syscall-Schnittstelle, nur libSystem ist
   zugesichert. `rt` bekommt eine `apple.rs` nach dem Muster von `android.rs`. Damit hängt Apple **nicht** an ARM2
   und ARM3 (Linux ohne libc).
3. **Objective-C über die Laufzeit, aus Rust.** `objc_msgSend` mit einer kleinen eigenen Bindung, wie der eigene
   Wayland- und X11-Code. Keine Swift- oder Objective-C-Quellen, kein Xcode-Projekt, keine fremde Crate in der
   Bibliothek. Apps mit `std` dürfen fremde Crates nutzen wie überall.
4. **macOS als Desktop, iOS wie Android.** macOS bekommt ein eigenes Backend wie Windows und Linux (mehrere
   Fenster, Popups, Menüs). iOS nimmt den Host-Weg von Android: `UIApplicationMain` kehrt nie zurück, also treibt
   der Host die Oberfläche.
5. **Erst CPU, dann Metal.** Das erste Bild geht als Pixel über `CALayer`/`IOSurface`. Metal ist ein eigener
   Meilenstein.
6. **Erst ohne native Plugins**, wie auf Android. Auf iOS bleibt das so (Apple verbietet nachgeladenen Code), auf
   macOS ist es ein späterer Punkt mit eigener Entscheidung (signierte `.dylib` per `dlopen` oder eigener Loader
   mit `MAP_JIT`) und hängt an ARM4.
7. **Mindestversionen:** macOS 13 und iOS 16.
8. **App-IDs** wie bisher: `org.jflib.*` für Demos und Tests, `org.jfreund.*` für die eigenen Apps.

## Meilensteine

Größe: S klein, M mittel, L groß, nur relativ zueinander.

### AP0: Mac und iPhone bereit (S)

- Mac: Entfernte Anmeldung an, SSH-Schlüssel des PCs, kein Ruhezustand am Netzteil. Xcode, Rust mit den drei
  Zielen, Python 3.11, das Repository unter `~/src/JFLib`, eine `~/jf-env.sh` wie auf Fedora.
- iPhone: gekoppelt, Entwicklermodus an, ein Xcode-Beispiel einmal per Hand darauf gestartet.
- Signieren: ein Entwicklerzertifikat im Schlüsselbund. Das richtet der Nutzer ein, Passwörter gibt Claude nicht ein.

**Fertig, wenn:** ein kleines Rust-Programm per SSH im Terminal des Macs, im Simulator (`xcrun simctl`) und auf
dem iPhone (`xcrun devicectl`) läuft.

**Umgesetzt (2026-11-09):** Mac mini mit M2 (16 GB, macOS 27.2, Xcode 27.2), iPhone 14 mit iOS 27.2. Auf dem Mac
liegen Rust 1.98.1 über rustup mit `aarch64-apple-ios` und `aarch64-apple-ios-sim` und Python 3.11 über `uv`, beides
ohne sudo. Ein Rust-Programm, das Betriebssystem und Architektur ausgibt, läuft per SSH auf dem Mac (der Linker
signiert ad hoc), in einem Simulator ohne Fenster (`simctl boot`, `simctl spawn`) und auf dem iPhone
(`devicectl device install app`, `devicectl device process launch --console`):
`JFLib AP0: hello from ios / aarch64`.

- **Fürs iPhone signieren geht nicht per SSH.** Der Schlüsselbund ist in jeder SSH-Sitzung gesperrt („User
  interaction is not allowed“), `codesign` scheitert dann mit `errSecInternalComponent`. Bis AP5 signiert ein Skript
  in der angemeldeten Sitzung: `open sign.command` startet es per SSH im Terminal des Macs. Für AP5 braucht es einen
  eigenen Schlüsselbund nur zum Signieren, eingerichtet vom Nutzer.
- **Das Profil kommt nur aus Xcode.** Mit der kostenlosen Apple-ID legt Xcode es an, wenn ein Projekt auf dem Gerät
  startet (hier `org.jflib.JFHello`, Team `6RBCBNA6DJ`). Es gilt sieben Tage, danach das Projekt einmal neu starten.
- **Das Zwischenzertifikat G3** von Apple fehlte im Schlüsselbund. `security find-identity -v` zählte das
  Zertifikat deshalb als ungültig, `codesign` fand keine Kette.
- **`process launch` wartet still**, solange das iPhone gesperrt ist, ohne Meldung und ohne Ende.
- Xcode 27 hat kein Fenster „Devices and Simulators“ mehr, Geräte zeigt der „Device Hub“. Per SSH reichen
  `devicectl` und `xctrace`.

### AP1: Safari prüfen (S, sofort, parallel)

- Die Web-Ausgabe (`gallery`, `jfWord`, `Kritzel`) in Safari auf dem Mac (`safaridriver`) und auf
  dem iPhone (Web-Inspektor über den Mac). Das ist heute der Weg für Apple und noch nie getestet.

**Fertig, wenn:** die Browser-Skripte in Safari auf dem Mac laufen und die Abweichungen auf dem iPhone notiert sind.

**AP1 auf dem Mac umgesetzt (2026-11-10):** `tools/tests/web_apps.mjs --engine=safari` fährt dieselben Prüfungen wie
in Chromium und Firefox in einem echten Safari (27.2) über `safaridriver`. Playwright steuert kein Safari (sein
„webkit“ ist ein eigener WebKit-Bau); [`tools/tests/safari.mjs`](../tools/tests/safari.mjs) bildet deshalb den Teil
von Playwrights API nach, den der Test braucht, über W3C WebDriver. [`tools/tests/safari_tunnel.py`](../tools/tests/safari_tunnel.py)
startet `safaridriver` auf dem Mac und trägt beide Richtungen über eine SSH-Verbindung: Der Test läuft auf dem PC
(auf dem Mac ist kein Node nötig), Safari lädt die Seiten unter derselben Adresse. `template`, `gallery`, `jfWord`
und `Kritzel` bestehen, auch die Pixelgleichheit mit Rusts PNG-Renderer, das Speichern in IndexedDB mit den
Fehlerfällen, Tastenkürzel, IME, das Einfügen-Ereignis und die Dateiauswahl. Nicht nachstellbar: die Sprache
(Safari nimmt die des Macs, hier Deutsch, wie der Test erwartet) und die Pixeldichten 1,5 und 2 (der Mac mini hat
1×). Einmalig auf dem Mac: `safaridriver --enable`, in Safari Entwickler → „Entfernte Automatisierung erlauben“,
danach Safari neu starten (sonst läuft die Sitzung „while connecting to a Safari instance“ in ein Timeout).
**Fallen:** Das versteckte Texteingabefeld des Hosts nimmt keine Elementeingabe von WebDriver an (der Adapter tippt
über Tastatur-Aktionen); Init-Skripte laufen erst nach dem Laden, deshalb erkennt der Test „bereit“ auch am
`data-compute` des Body; ein beendeter Tunnel ließ `safaridriver` auf dem Mac weiterlaufen (ohne Terminal kein
Hangup), das Skript beendet ihn jetzt über die geschlossene Eingabe.

**AP1 auf dem iPhone geprüft (2026-11-10), damit ist AP1 fertig:** Der Nutzer hat die Galerie von jflib.org in
Safari auf dem iPhone 14 (iOS 27.2) von Hand ausprobiert (Knöpfe, Schieberegler, Textfeld mit der Tastatur, Scrollen,
Drehen): Sie funktioniert, Abweichungen gab es keine.

### AP2: Bau und `rt` (M)

- `build_rs.py` und `cargo-jflib`: `--target mac` und `--target ios` (mit `--sim`), `TRIPLE`, `TARGETS` der Apps,
  Ausgabe nach `build/mac/` und `build/ios/`.
- `tools/apple.py` nach dem Muster von `tools/android.py`: `.app` mit `Info.plist` packen, signieren (ad hoc für
  den Mac, Entwicklerzertifikat für das iPhone).
- `rt/apple.rs`: Speicher, Ausgabe, Ende, Threads über libSystem; Auswahl in `rt/lib.rs` wie bei Android.

**Fertig, wenn:** `coretest` und `portabletest` auf dem Mac und im Simulator grün sind und die Ergebnisse
von `portabletest` denselben Digest haben wie auf dem A56.

**Umgesetzt (2026-11-09), mit zwei Änderungen am Plan:** `plat` kannte nur die Backends Windows, Linux und
Web/Android, ohne ein Apple-Backend baute also kein Programm. Der Kern von `plat` kam deshalb schon hier dazu.
`coretest` braucht dagegen Netz, Sperren, `fs` und Prozesse, die es bisher nur für Windows und Linux gibt, und
rückt nach AP3. `cargo-jflib` folgt, sobald Apple-Programme Fenster haben.

- **`rt`:** [`lib/rt/apple.rs`](../lib/rt/apple.rs) nimmt `malloc`, `mmap`, `write` und `_exit` aus libSystem, wie
  `android.rs` aus Bionic; dazu `portable/cpu.rs`, `portable/math.rs` und `aarch64/fx.rs`.
- **`plat`:** [`apple.rs`](../lib/plat/apple.rs) mit `main`, Argumenten und Umgebung (`_NSGetArgv`,
  `_NSGetEnviron`, gilt auch für Programme mit std) und Zeit; [`apple_sys.rs`](../lib/plat/apple_sys.rs) mit
  Dateien und Ordnern (`config://` und `data://` beide unter `~/Library/Application Support`, `cache://` unter
  `~/Library/Caches`); [`apple_thread.rs`](../lib/plat/apple_thread.rs) mit pthreads, Semaphoren von libdispatch,
  einem Weck-Pipe und Systemangaben; [`apple_disp.rs`](../lib/plat/apple_disp.rs) beantwortet die Fenster-API
  wie Linux ohne Display. Plugin-Bibliotheken, Module und ICC nehmen die Web-Fassungen, `screen.rs` kennt noch
  keine Monitore, ohne Ton und Drag and Drop gibt es keine Warnungen über ungenutzten Code.
- **Bau:** `build_rs.py app|lib|run --target mac` und `--target ios` (mit `--sim` nach `build/ios-sim/`), nur auf
  einem Mac; Mindestversionen über `MACOSX_DEPLOYMENT_TARGET` und `IPHONEOS_DEPLOYMENT_TARGET`. `jflib-build`
  kennt macOS und iOS. Für `ios` packt [`tools/apple.py`](../tools/apple.py) jedes Programm als `NAME.app`, die
  Simulator-Fassung ad hoc signiert; `tools/apple.py sim` startet im Simulator ohne Fenster, `tools/apple.py
  device APP.app` signiert, installiert und startet auf dem iPhone. Über SSH signiert es im Terminal des Macs.
- **Ergebnis:** `portabletest` gibt auf dem Mac, im Simulator, auf dem iPhone 14 und unter Windows x86-64
  denselben Digest aus, `edea7e9d9579c77a` (auch der des Browsers). Windows, Linux, wasm32 und Android bauen
  `rt` und `plat` weiter ohne Warnung.
- **Python:** `tools/gendoc.py` brauchte Python 3.12, das README verspricht 3.11; jetzt läuft `build_rs.py`
  wieder mit 3.11. Nur `apps/androidGallery/tests/android_perf.py` braucht noch 3.12.

### AP3: `plat` ohne Fenster auf macOS (M)

- Schon da (AP2): Dateien, Ordner, Zeit, Threads, Semaphoren, Weck-Pipe.
- Dazu: `fs`, `sync`, `net`, `process` (`posix_spawn`), `rand`, `watch`, Locale, Geheimnisse (Keychain),
  Absturzberichte (Signale), `spawn_self`.

**Fertig, wenn:** `coretest` und die Teile von `plattest` und `asynctest` ohne Fenster auf dem Mac grün sind.

**Umgesetzt (2026-11-09):** `coretest` auf dem Mac 4726 von 4726, `plattest --test all` 212 von 212, dazu die einzelnen
Tests ohne Fenster grün (unter anderem `crash`, `panic`, `spawn`, `launch`, `vfs`, `dirs`, `instance`, `log`, `policy`,
`print`, `spell`; `secret` in der angemeldeten Sitzung, per SSH ist der Schlüsselbund gesperrt). `asynctest` öffnet ein
Fenster und wartet auf AP4. Im iOS-Simulator `coretest` 4715 von 4717: iOS hat keine Ordnerüberwachung, und der Pfad
eines Unix-Sockets im Temp-Ordner des Simulators ist länger als die 104 Bytes von `sun_path`.

- **Module:** `process` ([`process_apple.rs`](../lib/plat/process_apple.rs): `posix_spawn` mit eigener Prozessgruppe,
  SIGPIPE zurück auf Standard, `POSIX_SPAWN_CLOEXEC_DEFAULT`; `launch` mit eigener Session), `sync` (Tabelle aus
  pthread-Mutex und -Bedingung statt Futex, denn `os_sync_wait_on_address` gibt es erst ab macOS 14.4), `net` (BSD-Sockets,
  `sockaddr` mit Längenbyte, `SO_NOSIGPIPE`, Namen über `getaddrinfo`), `fs` (Darwins `struct stat` und `statfs`,
  `utimensat`), `rand` (`getentropy`), `watch` (FSEvents mit Dateiereignissen; beim Start eine Markierungsdatei pro
  Wurzel, vorher Gemeldetes stammt von vor dem Start), `certs` (`SecTrustEvaluateWithError`, macOS dazu
  `/etc/ssl/cert.pem`), `service` (launchd: `/Library/LaunchDaemons`, `plist_text`), `control_ipc`
  ([`control_ipc_apple.rs`](../lib/plat/control_ipc_apple.rs): Unix-Sockets mit `getpeereid`; die Einzelinstanz als
  Socket-Datei in einem privaten Ordner statt eines abstrakten Namens), `secret`
  ([`apple_secret.rs`](../lib/plat/apple_secret.rs): generische Passwörter der Keychain).
- **Abstürze:** [`apple_crash.rs`](../lib/plat/apple_crash.rs): Signale auf einem eigenen Stack pro Thread, die
  Register aus dem Maschinenkontext, die Aufrufkette über die Frame-Zeiger, die Apples ARM64-ABI vorschreibt; ein
  Fehler knapp unter dem Stack ist ein Stack-Überlauf. `crash_test` gibt es für ARM64 (und x86-64, auf Intel-Macs:
  [INTEL_MAC.md](INTEL_MAC.md)).
- **Weiter:** Ordner (`~/Documents` usw., Logs in `~/Library/Logs/<app>`, `HOME` sonst aus `getpwuid_r`), `File::set_len`,
  `create_new`, `spawn_self` / `restart_self`, `open_url` / `open_folder` über `/usr/bin/open`, `print` mit der
  Testvariante `jfgui_PRINT_TO`, `cpu_brand`, Hunspell in `~/Library/Spelling` und `/Library/Spelling`.
- **Noch nicht (AP7):** Papierkorb, Autostart, Dateizuordnungen, zuletzt benutzte Dateien, die Rechtschreibung des
  Systems, die Locale des Systems; `plattest` meldet diese Tests auf Apple als „not on Apple yet“.

### AP4: Fenster auf macOS (L)

- `NSApplication`, `NSWindow`, eigene `NSView`; die Ereignisschleife bleibt die eigene (`nextEventMatchingMask`).
- Maus, Tastatur, Trackpad (feines Scrollen, Zoom-Geste), Eingabemethoden (`NSTextInputClient`), Retina-Skala,
  Cursor, Popups, Zwischenablage, Dateidialoge, Drag and Drop, Hell/Dunkel und Akzentfarbe, mehrere Bildschirme.
- Tastenkürzel: Cmd statt Strg, wo der Stil `macos` es verlangt.

**Fertig, wenn:** `gallery`, `uitest` und `dndtest` mit ihren Skripten auf dem Mac grün sind.

**Umgesetzt (2026-11-09), mit einer Änderung am Prüfkriterium:** `build_rs.py test gallery|uitest|dndtest --target mac`
ist grün (42, 1 und 3 Skripte). Skripte laufen aber immer headless (`--script`), sie prüfen das AppKit-Backend gar
nicht. Das übernehmen deshalb zwei Tests in echten Fenstern ohne Benutzer: `plattest --test window` (50 Prüfungen) und
`plattest --test dnd` (49), dazu ein Lauf der echten Gallery mit `--auto-close`. Ereignisse gehen dabei nur an die
eigenen Fenster (`[NSWindow sendEvent:]` oder direkt an die View), nichts erreicht den Ereignisstrom des Systems.

- **Backend:** [`apple_mac.rs`](../lib/plat/apple_mac.rs) über die Objective-C-Laufzeit
  ([`apple_objc.rs`](../lib/plat/apple_objc.rs): Klassen, Selektoren, `objc_msgSend` mit genauer Signatur pro Aufruf,
  eigene Klassen mit Methoden und einer Instanzvariable). `NSApplication` mit der eigenen Schleife
  (`nextEventMatchingMask` bis zur Frist, `wake()` über eine `CFRunLoopSource`, die ein anwendungsdefiniertes Ereignis
  postet); jedes Fenster ein `NSWindow` mit eigener View `JFView` (gespiegelt, mit Layer) und eigenem Delegate. Das Bild
  wird als `CGImage` Inhalt des Layers, die Größe ist Punkte mal `backingScaleFactor`. Ohne `PWF_SYSFRAME` reicht der
  Inhalt unter eine durchsichtige Titelleiste ohne Knöpfe, `HB_DRAG` zieht das Fenster über
  `performWindowDragWithEvent:`.
- **Eingabe:** Maus, Rad (Trackpad fein: 3 pro Punkt, Mausrad 120 pro Zeile), die Pinch-Geste als Strg + Rad wie unter
  Windows, Tasten als Windows-VK (Buchstaben und Ziffern nach dem Layout), Text und Eingabemethoden über
  `NSTextInputClient` (`E_PREEDIT`, `E_IME_COMMIT`, das Kandidatenfenster am Caret). Command ist `MOD_CTRL`, Control
  `MOD_SUPER`, Option `MOD_ALT`; ein Key-up mit Command reicht die Schleife selbst ans Fenster weiter.
- **Fenster:** Popups als randlose, nicht aktivierende `NSPanel` mit runden Ecken und Schatten, Kindfenster des
  Besitzers, ihre Eingabe kommt als Ereignis des Besitzers; Fenster mit Besitzer hängen als Kindfenster an ihm (über ihm,
  ziehen mit); `win_enable`, eigene Cursor (`NSBitmapImageRep`), `CUR_NONE`; eigene Größenänderungen werden nicht
  zurückgemeldet.
- **System:** Zwischenablage (Text, HTML, RTF, PNG, Bilder: TIFF kommt als PNG an, ein BMP allein bekommt ein PNG dazu),
  Öffnen- und Sichern-Dialog (`NSOpenPanel`, `NSSavePanel`, `FD_FOLDER` wählt einen Ordner), Drag and Drop in beide
  Richtungen ([`apple_mac_dnd.rs`](../lib/plat/apple_mac_dnd.rs)), Monitore (`NSScreen`), Hell/Dunkel, Akzentfarbe, mehr
  Kontrast, weniger Bewegung, Doppelklickzeit; ein Wechsel von Erscheinungsbild, Akzentfarbe oder Bildschirmen schickt
  `E_SETTINGS`. Der Quell-Inspektor öffnet den Editor auch auf macOS.
- **Bau und Start:** `gallery`, `uitest` und `dndtest` bauen für `mac`, `build_rs.py test NAME --target mac` geht.
  Programme mit Fenstern, die per SSH starten, laufen über `tools/apple.py gui` in der angemeldeten Sitzung: `open`
  startet ein kleines Bündel, dessen Skript das Programm im Repository startet und Ausgabe und Exit-Code zurückgibt.
  `build_rs.py` nimmt diesen Weg selbst für Apps mit `ui`.
- **Testhilfen** ([`apple_mac_test.rs`](../lib/plat/apple_mac_test.rs)): `win_test` mit `WT_SEND` (Maus, Tasten, Text,
  Rad, Pinch an das eigene Fenster), `WT_MOVE` (der Benutzer verschiebt), Pixel des Layers, Popup-Lage und -Eingabe,
  Elternfenster, Caret, Mindestgröße; `file_dialog_autoclose`; `dnd_test_formats` und `dnd_test_drop` (ein
  Stellvertreter für `NSDraggingInfo`).
- **Noch offen:** Der Test-Mac hängt an einem 1080p-Bildschirm (Skala 1), Retina ist also nur im Code berücksichtigt,
  nicht geprüft. Tool-Fenster nehmen beim Klick die Tastatur (unter Windows nur ein Textfeld, auf macOS ginge das mit
  `NSPanel`). Menüleiste, Cmd+Q, `E_POWER` und `E_SESSION_END` folgen mit AP7. Der Monitor des Test-Macs meldet
  keinen Namen.
- **Pipette und Bildschirmfoto (2026-11-27,** [`apple_mac_screen.rs`](../lib/plat/apple_mac_screen.rs)**):**
  `screen::pick_start` zeigt die Lupe des Systems (`NSColorSampler`): Ein Klick gibt die Farbe in sRGB, Esc bricht ab;
  dafür braucht die App kein Recht, das System nimmt das Bild. `screen::capture_start` nimmt ab macOS 15.2 über
  ScreenCaptureKit auf (`SCScreenshotManager captureImageInRect:`), davor über `CGWindowListCreateImage` (zur Laufzeit
  gesucht, neuere SDKs bieten es nicht mehr). Das braucht die Freigabe „Aufnahme von Bildschirm & Systemaudio“ für das
  Programm: Ohne sie antwortet es `Denied`, und macOS zeigt einmal seinen Dialog. Ein ad hoc signiertes Programm
  verliert die Freigabe mit jedem neuen Bau (macOS bindet sie an den Code). Das Bild kommt in sRGB: Ein Monitor, der
  reines sRGB-Rot nicht zeigen kann, liefert sein eigenes Rot (der PL2745H des Test-Macs `f70a04`). Geprüft mit
  `plattest --test screen` auf dem Mac mini: Monitore, mit Freigabe das Bild eines Testfensters (Größe, die vier
  Farben an ihrem Platz), alle Monitore, die Farbe an einem Testpunkt; ohne Freigabe `Denied`; die Lupe von Hand
  (`jfgui_PICK_HAND=1`, ein Klick gab die Farbe, Esc `Cancelled`). Ungeprüft: Retina, mehrere Monitore.

### AP5: iOS (M)

- Host in Rust über die Objective-C-Laufzeit: App-Delegate, View mit `CALayer`, Berührung und Apple Pencil,
  Bildschirmtastatur (`UITextInput`), sichere Bereiche, Drehen, Hintergrund und Beenden.
- Dateien über `UIDocumentPickerViewController` (wie das Storage Access Framework auf Android), Zwischenablage,
  Keychain, Teilen.
- Erste App wie `androidGallery`: eine Gallery für das iPhone.

**Fertig, wenn:** die Gallery im Simulator mit Skripten grün ist und auf dem iPhone von Hand geprüft ist.

**Ansatz (2026-11-09), nach Entscheidung 4:** iOS nimmt den Host-Weg von Android. `ui::launch` legt die
Laufzeit an (`HostRuntime`, `plat::web::install`) und kehrt zurück, `main` übergibt dann den Hauptthread an
`UIApplicationMain`, und der Host in Rust treibt die Oberfläche über dieselben Einstiege wie `android/bridge.c`
(`jfgui_tick`, `jfgui_input`, `jfgui_finger`, `jfgui_event`, `jfgui_text`; `jfgui_host_present`, `jfgui_host_request`).
Von `web.rs` gilt auf iOS nur der Host-Teil (Fenster in einer Fläche, Eingabe, Anfragen, Systemwerte); Zeit,
Argumente, Umgebung, Threads, Dateien, Zwischenablage und Dialoge sind die nativen von `apple*.rs`. Programme ohne
Fenster (Tests mit `simctl spawn`, `--script`, `--shot`) starten wie bisher ohne UIKit. Die Schritte:

- **AP5a, Fenster und Eingabe:** ein Vollbild-`UIWindow` mit eigener View (Bild als Inhalt des `CALayer` wie auf dem
  Mac), Skala und Drehen, sichere Bereiche, Berührung über den Finger-Weg der UI, Apple Pencil, die
  Bildschirmtastatur (`UIKeyInput`, Texteingabe), Tasten einer Hardware-Tastatur, Hintergrund und Beenden.
- **AP5b, Systemdienste:** Zwischenablage (`UIPasteboard`), Dateien über `UIDocumentPickerViewController`, URLs
  öffnen, Teilen, Hell/Dunkel, Rechtschreibung (`UITextChecker`).
- **AP5c, die Gallery:** `androidGallery` (die mobile Gallery) für `ios`, ihre Skripte im Simulator, ein Lauf im
  Simulator mit Bildschirmfoto und die Prüfung von Hand auf dem iPhone.

**AP5a umgesetzt (2026-11-09):** [`apple_ios.rs`](../lib/plat/apple_ios.rs) registriert `JFAppDelegate`,
`JFSceneDelegate`, `JFViewController` und `JFView` über die Laufzeit; `Info.plist` nennt die Szene
(`UIApplicationSceneManifest`, `tools/apple.py`). Die View liegt im sicheren Bereich über der Tastatur
(`keyboardLayoutGuide`) und zeigt das ganze Bild als `CGImage` im Layer. Pixel pro Punkt: die Skala des Bildschirms,
höchstens 2 und höchstens 2048 Pixel an der langen Seite wie bei Android, dpi 96 mal das. Ein `CADisplayLink` tickt,
solange die App animiert, sonst ruht er bis zur Frist von `jfgui_frame_delay` (ein Timer von libdispatch); Eingaben und
`wake()` wecken ihn (im Leerlauf 0,1 % CPU im Simulator). Finger gehen mit allen zusammengefassten Proben und ihrem
Alter an `jfgui_finger`, der Apple Pencil als Stift (Druck, Neigung aus Höhe und Azimut), der Zeiger eines Trackpads
als Maus. Die Bildschirmtastatur ist `UIKeyInput` der View: sie wird First Responder, wenn eine Geste ein Widget
erreicht hat und die App Text will (`REQUEST_IME` mit Höhe), und gibt ab, wenn die App keinen mehr will. Tasten einer
Hardware-Tastatur nimmt der View-Controller (`pressesBegan`); was das Textsystem tippt, bleibt ihm. Aktiv und inaktiv
werden `E_FOCUS_IN` / `OUT`, Hintergrund und Vordergrund `E_POWER` 2 / 3, Beenden `E_SESSION_END`. Das Hauptfenster
ist maximiert (keine Titelleiste). Die Leisten um den sicheren Bereich und der Stil der Statusleiste folgen der Farbe
oben links im Bild, nicht dem System (eine App darf ihr eigenes Design behalten).

**AP5b umgesetzt (2026-11-09):** Zwischenablage über `UIPasteboard` (Text, HTML, RTF, PNG; Bilder anderer Formate
als PNG über `UIImage`), [`apple_ios_services.rs`](../lib/plat/apple_ios_services.rs). Öffnen, Speichern unter und
Ordner über `UIDocumentPickerViewController`, wie auf Android später beantwortet (`FD_PENDING`, `file_dialog_poll`):
Öffnen und Ordner an Ort und Stelle (der Zugriff auf die gewählte URL gilt für die Sitzung), Speichern unter
exportiert eine leere Datei des vorgeschlagenen Namens dorthin, wo der Nutzer sie ablegt, und die App schreibt sie
dann. URLs über `UIApplication openURL`. Hell/Dunkel, weniger Bewegung und dunklere Farben gehen über `jfgui_system`
(`web_system.rs`). Rechtschreibung über `UITextChecker` (`apple_spell.rs`; `plattest --test spell` im Simulator 60 von
60). Der Schlüsselbund war schon da (`apple_secret.rs`). `plattest --test clip` (neu, nicht in `all`: überschreibt
die Zwischenablage) als App im Simulator 11 von 11.

**AP5c (2026-11-09):** `androidGallery` hat `ios` in `TARGETS`. `build_rs.py test androidGallery --target ios --sim`
führt ihre zehn Skripte im Simulator aus, alle grün; dafür startet `tools/apple.py sim` Programme im Ordner des
Repositorys (`jfgui_CWD`, nur iOS). Ein Lauf als App im Simulator zeigt die Gallery mit Statusleiste, ohne Titelleiste,
hell und bei dunklem System. Die Prüfung von Hand auf dem iPhone steht aus.

**Nach der Prüfung am iPhone (2026-11-09):** Alles lief bis auf drei Punkte, die nachgezogen sind. Die
Bildschirmtastatur ließ sich nur schließen, wenn ein Tipp den Fokus woandershin brachte (das iPhone hat keine Taste
dafür, ein Tipp auf leere Fläche ist für die UI ein Klick und lässt den Fokus im Textfeld): Über der Tastatur steht
jetzt eine Leiste mit „Fertig“ (`inputAccessoryView`), das Textfeld behält den Fokus, ein Tipp hinein bringt die
Tastatur zurück. Mitteilungen gehen über `UNUserNotificationCenter` (iOS fragt beim ersten Mal, abgelehnt
verschwindet die Mitteilung mit `NoteClosed`, ein Tipp darauf ist `NoteClicked`); die Blöcke dafür teilen sich macOS
und iOS ([`apple_block.rs`](../lib/plat/apple_block.rs)). Die Sensoren und der Standort kommen über den Host-Weg von
Android (`web_sensors.rs`) aus Core Motion und Core Location
([`apple_ios_motion.rs`](../lib/plat/apple_ios_motion.rs)): die Bewegung des Geräts mit 30 Hz, Bezug magnetisch
Nord (mit Magnetometer, sonst beliebig), der Standort „beim Verwenden“ (`NSLocationWhenInUseUsageDescription` setzt
`tools/apple.py` für Apps, deren PERMISSIONS `location` nennen oder die keine haben). Das Mikrofon
([`apple_capture.rs`](../lib/plat/apple_capture.rs)) fragt auf macOS und iOS mit `NSMicrophoneUsageDescription`, das
`tools/apple.py` und `cargo jflib` für Apps mit `audio.input` oder ohne PERMISSIONS setzen, auf dem Mac samt dem Entitlement
`com.apple.security.device.audio-input`; ein Bundle ohne den Text beendet das System beim Fragen, deshalb verweigert
`plat` dort vorher.

- **Umgesetzt (2026-11-24), die Restliste:**
  - **Teilen:** `plat::share(&Share)` mit Titel, Text, Link und Dateien, Antwort über `share_poll`, `CAP_SHARE`.
    iOS über `UIActivityViewController` ([`apple_ios_share.rs`](../lib/plat/apple_ios_share.rs)), auf dem iPad als
    Popover am Anker; der Titel kommt als Betreff über eine eigene Item-Quelle mit. Dieselbe Schnittstelle gibt es
    auf macOS (`NSSharingServicePicker`), Windows (`DataTransferManager`), Android (Chooser für `ACTION_SEND`) und im
    Browser (`navigator.share`); Linux hat keinen Dialog.
  - **Bildschirm anlassen:** `plat::inhibit(INHIBIT_IDLE)` schaltet den Idle-Timer von `UIApplication` ab, solange
    ein Wächter lebt ([`apple_power_ios.rs`](../lib/plat/apple_power_ios.rs)); `INHIBIT_SUSPEND` allein bleibt `None`.
  - **Textgröße des Systems:** Dynamic Type geht als `text_scale` in die Einstellungen („Large“ 100 %, über
    `UIFontMetrics`), eine Änderung im Betrieb erreicht die App als `E_SETTINGS`.
  - **Lesezeichen:** Jede im Dateidialog gewählte Datei und jeder Ordner hinterlässt ein Lesezeichen im Container der
    App (`$HOME/Library/jfgui/bookmarks`, die letzten 100); der Start löst sie auf und öffnet den Zugriff, so öffnet
    derselbe Pfad nach einem Neustart wieder. Eine verschobene Datei steht danach unter ihrem neuen Pfad.
  - **Fehler behoben:** Der Host markierte die App nie als gestartet, deshalb erreichte keine Änderung von Dunkelmodus,
    Kontrast, Bewegung oder Textgröße im laufenden Betrieb die App.
  - **Geprüft:** `plattest --test ios` unter UIKit (21 von 21: Bildschirm an, Dunkel und Hell, Textgröße bis zur
    größten Barrierefreiheitsstufe, Teilen, Drehen; mit `jfgui_GPU=1` folgt die GPU-Ebene dem Drehen), `--test
    bookmarks` (12 von 12), `--test power`, `--test settings`, `--test share`.
  - **Auf dem iPhone 14 von Hand geprüft (2026-11-27)** mit der Galerie (Karten „06 System“ und „04 Dateien“): Teilen
    öffnet den Dialog, Schließen ohne Ziel gibt „abgebrochen“, „In Dateien sichern“ gibt „geteilt“ und legt die Datei
    ab; die gewählte Datei öffnet nach einem Neustart der App wieder („Zuletzt öffnen“). Dabei gefunden: Dateien mit
    Schema (`data://…`) gingen ungeprüft als Pfad an den Dialog, der sie still wegließ (behoben: `plat::share` gibt
    den Pfad dahinter weiter, auch auf macOS und Windows). iOS bietet „In Dateien sichern“ nur an, wenn alles
    Geteilte Dateien sind.
    Auf macOS von Hand (2026-11-27, `plattest --test share-ui` mit `jfgui_SHARE_HAND=1`): ein gewähltes Ziel gibt
    `SHARE_DONE`.

  Markierter Text der Tastatur (`UITextInput`: Diktat, Vorschläge, Tastaturen mit Zusammensetzung) und Accessibility
  kamen mit VoiceOver ([VOICEOVER.md](VOICEOVER.md) VO4). Das Bild geht bei jedem Frame ganz als Kopie an den Layer;
  mit Metal (AP6) entfällt das.

### AP6: Metal (L)

- `lib/gpu` mit einem Metal-Backend neben Vulkan und WebGPU, `CAMetalLayer` zum Anzeigen.
- `lib/wgsl` erzeugt MSL.

**Fertig, wenn:** `gputest`, `uigputest` und `render3dtest` auf dem Mac grün sind, ebenso im iOS-Simulator und nach
Freigabe auf dem iPhone; Windows, Linux, Android und Web ändern sich nicht (`cargo check` auf allen vier Zielen, die
kurze Suite unter Windows).

**Ausgangslage (2026-11-10).** `lib/gpu` wählt sein Backend beim Übersetzen: Vulkan überall außer wasm32, WebGPU im
Browser. Auf Apple nimmt `lib/ui` `gpu` gar nicht als Abhängigkeit, es gilt `gpu_out_off.rs`: Die Fenster zeigen ihr
Bild als `CGImage` im Layer, `ui.gpu_view` gibt es dort nicht. Die Bibliotheken mit Shadern wählen ebenfalls nach dem
Ziel: `ShaderModule::from_spirv` mit vorübersetzten Wörtern (`gpu_out_spv.rs`, `render3d/shaders_spv.rs`), im Browser
`from_wgsl` mit dem Text; `render2d` (G6, in Arbeit) wird es genauso halten. `gputest` prüft Texturen und
Pipeline-Konstanten mit SPIR-V, das `lib/shader` von Hand baut (`shader::samples`), nicht mit WGSL. Auf dem Mac fehlt die
Metal-Toolchain (`xcrun metal`: „missing Metal Toolchain“, ein eigener Download von Apple); den Übersetzer zur Laufzeit
(`MTLDevice newLibraryWithSource:`) hat jedes macOS und iOS.

**Entscheidungen (Vorschläge, 2026-11-10).**

1. **Shaderweg: SPIR-V nach MSL in `lib/shader`, nicht WGSL nach MSL in `lib/wgsl`** (entschieden vom Nutzer am
   2026-11-10). Das
   Metal-Backend nimmt `ShaderModule::from_spirv` wie Vulkan und übersetzt die Wörter beim Anlegen einer Pipeline nach
   MSL, mit den Pipeline-Konstanten eingesetzt; Metal übersetzt das MSL. Dann ändert sich kein Aufrufer: `gpu_out`,
   `render3d`, `render2d` und jede App mit eigenem SPIR-V laufen ohne Eingriff, `gputest` prüft auf Metal dieselben
   handgebauten Module wie unter Vulkan, und `lib/gpu` bekommt keine neue API. Die Shader bleiben WGSL; nur der Weg nach
   MSL führt über das SPIR-V, das `lib/wgsl` ohnehin schreibt. Der Preis: Der Übersetzer liegt in jedem Apple-Programm mit
   GPU (geschätzt 150–300 KB), er muss den strukturierten Kontrollfluss des SPIR-V zurück in Schleifen und Verzweigungen
   bringen (die beiden eigenen Erzeuger schreiben nur strukturierten Fluss), und jedes neue SPIR-V-Konstrukt von
   `lib/wgsl` braucht dort eine Zeile. Die Alternative laut Auftrag: `lib/wgsl` erzeugt MSL aus seiner IR,
   vorübersetzte `*_msl.rs` neben den `*_spv.rs` und ein neues `ShaderModule::from_msl` (nur Apple). Das ist schlanker im
   Programm, kostet aber eine API-Ergänzung, in `gpu_out`, `render3d` und später `render2d` je einen dritten Zweig und
   eine Datei, und `gputest` braucht WGSL-Fassungen seiner handgebauten Tests. Beide Wege brauchen dieselbe Arbeit für
   Layouts (MSLs `float3` hat 16 Byte), Robustheit, Pufferlängen und eingebaute Funktionen.
2. **Erst Stufe Basis** (Empfehlung, vom Nutzer am 2026-11-10 nicht beanstandet), wie im Browser: Rechnen, Speicherpuffer, einzelne indirekte
   Aufrufe, Textur-Arrays, Zeitstempel. render3d und die 3D-Ansicht laufen auf Basis (Test `viewbasis`); `uigputest
   view` und `viewcpu` verlangen bei `AF_GPU_3D` heute Voll und prüfen dann die höchste Stufe des Adapters. Voll
   (Bindless über Argument-Puffer, `draw_indexed_indirect_count` nachgebildet, Subgroups als SIMD-Gruppen) folgt als
   eigene Stufe AP6g.
3. **MSL prüft der Übersetzer zur Laufzeit** (Empfehlung, vom Nutzer am 2026-11-10 nicht beanstandet): `gputest --test msl` übersetzt auf dem Mac
   jedes Modul mit `newLibraryWithSource:`, also auf dem Weg, den die Bibliothek nimmt. Die Metal-Toolchain
   (`xcodebuild -downloadComponent MetalToolchain`) bräuchte es nur für `xcrun metal` und vorübersetzte `.metallib`.
4. **Bindungen flach:** Jede Pipeline legt fest, an welchem Platz (`[[buffer(n)]]`, `[[texture(n)]]`, `[[sampler(n)]]`)
   eine Bindung jeder Stufe liegt; `set_bind_group` merkt sich die Gruppe, gesetzt wird beim nächsten Dispatch oder
   Draw. Push-Konstanten gehen über `setBytes` an einen festen Platz, die Längen der Puffer (für `arrayLength` und die
   Robustheit) ebenso. Keine Argument-Puffer auf Basis: Das geht auf jeder Metal-GPU, auch im Simulator, und braucht
   keine Residenz-Aufrufe.
5. **Synchronisation:** Ressourcen mit Metals Gefahrenverfolgung (der Standard); `barrier`, `texture_barrier` und die
   Layouts sind wirkungslos wie im Browser, die Aufrufe bleiben für denselben Code. Die Zeitleiste eines Geräts ist ein
   `MTLSharedEvent` (Wert je Übergabe, `waitUntilSignaledValue:timeoutMS:`). Shader mit sicherer Mathematik
   (`MTLCompileOptions`: keine schnelle Mathematik, die Metal sonst einschaltet).
6. **Anzeige wie unter Windows und Android:** Die Swapchain liegt auf einem `CAMetalLayer`, einem Unterlayer der View
   über dem CPU-Bild (das Gegenstück zum Kindfenster und zum `SurfaceView`). Der CPU-Pfad bleibt der Inhalt des Layers
   der View; Wechsel und Rückweg geschehen in einer Core-Animation-Transaktion, also ohne Lücke. Koordinaten wie WebGPU
   (y oben, Tiefe 0 bis 1, Ursprung oben links): Metal kippt nichts.
7. **Vorgabe:** Bis zu den Messungen bleibt die UI-Ausgabe auf Apple aus (`jfgui_GPU=1` und `gpu on` schalten sie
   ein); an oder aus entscheidet der Nutzer mit den Zahlen aus AP6d und AP6e.

**Stufen.** Je Stufe ein Branch; gemergt wird nach grünen Suiten auf dem Mac und unter Windows (`test --quick`,
`cargo check` für Windows, Linux, wasm32 und Android).

- **AP6a, MSL aus SPIR-V (L):** `lib/shader/msl*.rs` übersetzt das SPIR-V von `lib/wgsl` (Basis 1.3, Voll 1.6) und der
  Muster von `lib/shader`: Typen mit Layout (gepackte Vektoren, Polster), Puffer, Texturen, Sampler, Push-Konstanten,
  Spezialisierungskonstanten (eingesetzt), Ein- und Ausgaben der Stufen, strukturierter Kontrollfluss, `GLSL.std.450`
  nach `metal::`, Atomics, Barrieren, Ableitungen, `discard`, Subgroups als SIMD-Gruppen. Dazu das erste Stück
  `lib/gpu` für Apple (`mtl_*.rs`): Instanz, Adapter, Gerät, `ShaderModule::from_spirv`.
  **Fertig, wenn:** jedes SPIR-V-Modul des Repositorys (jeder WGSL-Shader in `lib/` und in den Testprogrammen über
  `lib/wgsl` auf beiden Stufen, die vorübersetzten `*_spv.rs`, alle Muster von `lib/shader`) übersetzt und auf dem Mac
  von Metal ohne Fehler angenommen wird (`gputest --test msl`).
- **AP6b, Rechnen (M):** Adapter (Name, Familie, Limits, Features), Puffer (`Device` privat, `Upload` und `Readback`
  geteilt), Texturen, Sampler, Bindungsgruppen, Rechen-Pipelines, Kodierer (Blit- und Compute-Encoder), Zeitleiste,
  verzögertes Freigeben, Uploads, `read_buffer`, Zeitstempel (Apple-GPUs messen nur an Grenzen der Encoder), Gerät
  verloren und `test_lose`, Validierung (`jfgui_GPU_VALIDATE=1`: Metals API- und Shader-Validierung).
  **Fertig, wenn:** `gputest` `info`, `compute`, `copies`, `upload` (ohne Fenster), `timestamps`, `spec`, `textures`
  (Rechen-Teile), `wgsl`, `errors` und `queues` (ohne zweite Warteschlange) auf dem Mac grün sind.
- **AP6c, Rendern und Swapchain (M):** Render-Pipelines (Vertex-Deskriptor, Tiefe, Mischen, Culling, Windung),
  Durchgänge, Draws und indirekte Draws, `Surface` und `Swapchain` über einen `CAMetalLayer` an einem plat-Fenster,
  Darstellungsmodi (`displaySyncEnabled`, Zahl der Bilder), `try_acquire` ohne Warten (`nextDrawable` wartet sonst bis zu
  einer Sekunde). **Fertig, wenn:** dazu `graphics`, `indirect`, `window`, `scene`, `bench_smoke`, `textures` ganz und
  `validate` grün sind und `render3dtest` auf dem Mac grün ist.
- **AP6d, UI-Ausgabe auf macOS (M–L):** `lib/ui` nimmt `gpu` auch auf Apple, `gpu_out.rs` mit dem Weg aus Entscheidung
  6 (`plat::win_gpu_child` in `apple_mac.rs`), neue Größe, Retina-Skala, verborgene und minimierte Fenster, Popups
  (`NSPanel`, bleiben CPU); Ebenen, Bilder, Leinwände, `ui.gpu_view` mit render3d. **Fertig, wenn:** `uigputest` (ohne
  die Tests, die es nur unter Windows oder Linux gibt) in echten Fenstern über `tools/apple.py gui`, die Skripte
  `gpu_output.uis` und `gpu_layers.uis` der Gallery und `render3dtest --test window` grün sind; dazu Messungen wie
  unter Windows (Start, Latenz, Leerlauf, Speicher, Größe).
- **AP6e, iOS (M):** Metal im Simulator und auf dem iPhone; im UIKit-Host ein `CAMetalLayer` über dem Layer der View,
  der `CADisplayLink` als Takt, kein GPU-Befehl im Hintergrund (iOS beendet die App sonst), Drehen, Auflösung.
  **Fertig, wenn:** `gputest`, `render3dtest` (beide mit `simctl spawn`) und die 3D-Ansicht der Taschen-Galerie (als
  App) im Simulator grün sind, auf dem iPhone nach Freigabe des Nutzers.
- **AP6f, Dokumentation (S):** [GPU.md](GPU.md) (Metal in Stand und Teilen, „Ausgabe unter macOS und iOS“,
  Umgebungsvariablen, Lücken), dieser Plan, CHANGELOG, API.md, README (Plattformtabelle), ROADMAP §8.
- **AP6g, Stufe Voll auf Metal (M):** Bindless über Argument-Puffer, Multi-Draw und
  `draw_indexed_indirect_count` (nachgebildet), Draw-Parameter, Subgroups; Stufenplan unten („AP6g“).

**AP6a umgesetzt (2026-11-10):** [`lib/shader/msl.rs`](../lib/shader/msl.rs) und
[`msl_fn.rs`](../lib/shader/msl_fn.rs) übersetzen SPIR-V nach MSL ([SHADER.md](SHADER.md), „MSL für Metal“).
`wgsltest --only msl` übersetzt 805 Module (das Korpus, die Abdeckung, die Benchmark-Shader, die
WGSL-Shader von `gpu_out` und render3d mit und ohne Robustheit, alle Muster von `lib/shader`, je Basis und
Voll): 802 übersetzt, 3 erwartete Ausnahmen (Farbort 8, Bindless). Auf dem Mac nahm Metals Übersetzer zur
Laufzeit (`newLibraryWithSource:`, ohne schnelle Mathematik) alle 802 an. Abweichung vom Prüfkriterium:
Diese Prüfung lief noch über ein Hilfsprogramm in Swift außerhalb des Repositorys, weil `gputest` auf Apple
das ganze Backend braucht; `gputest --test msl` kommt mit AP6b. Beim ersten Lauf nahm Metal 650 von 662
Modulen an; behoben: gepackte Vektoren und Matrizen in Konstanten (globale Konstruktoren), Workgroup-Speicher
mit Matrizen (kein Konstruktor in `threadgroup`, jetzt roher Speicher), 64-Bit-Atomics (`atomic_max_explicit`
ohne alten Wert), 1D-Texturen (ohne Mip-Stufe).

**AP6b umgesetzt (2026-11-10):** `lib/gpu` hat auf Apple das Metal-Backend (`mtl_objc.rs`, `mtl_dev.rs`, `mtl_res.rs`,
`mtl_cmd.rs`; `mtl_swap.rs` folgt mit AP6c): Instanz und Adapter (`MTLCopyAllDevices`, Familie, Limits), Gerät mit
Warteschlange und Zeitleiste (`MTLSharedEvent`), Puffer (privat / geteilt), Texturen und Ansichten, Sampler,
`ShaderModule::from_spirv` (übersetzt mit `shader::msl` und kompiliert beim Anlegen; Pipelines mit Konstanten oder einer
Punktliste übersetzen eigens), Bindungsgruppen flach an den Plätzen der Übersetzung, Rechen- und Render-Pipelines,
Kodierer (Blit, Compute, Render; Barrieren beenden den Encoder), Uploads über einen Staging-Ring wie unter Vulkan
(Stücke von 256 KiB, große Uploads mit eigenem Puffer, der eine Sekunde nach der letzten Nutzung geht), `read_buffer`.
`fill_buffer` mit einem Muster aus vier verschiedenen Bytes läuft über einen kleinen eigenen Kernel. Noch nicht:
Zeitstempel, Bindless, Multi-Draw und indirekte Anzahl (Stufe Voll), Fenster. `gputest --test all` auf dem Mac mini:
520 Prüfungen grün, die einzigen Fehler sind die Fenstertests (AP6c); `msl` 718 von 721 Modulen (3 erwartete Ausnahmen),
`wgsl` 228 (jeder Operator und jede eingebaute Funktion gegen den Konstantenauswerter, die Subgroup- und Quad-Funktionen
über SIMD-Gruppen), `scene` 117 (die Messszene bitgleich, WGSL-Bilder = SPIR-V-Bilder), `textures` 46, `spec` 46,
`upload` 12. Gefunden und behoben: Metals `atan2(1, -0)` gibt −π/2 und `asinh` verliert bei negativen Zahlen Stellen
(eigene Hilfsfunktionen in der Übersetzung); ein Vertex-Shader mit `PointSize` lässt Metal eine Pipeline für Dreiecke
ablehnen (die Übersetzung gibt die Punktgröße nur noch für Punktlisten aus); offene Upload-Encoder beim Abbau des Geräts.

**AP6c umgesetzt (2026-11-10):** Swapchains über einen `CAMetalLayer` ([`mtl_swap.rs`](../lib/gpu/mtl_swap.rs)): plat legt
ihn als Unterlayer des Layers der View an ([`apple_mac_gpu.rs`](../lib/plat/apple_mac_gpu.rs): `win_native` gezeigt,
`win_gpu_child` verborgen bis `win_gpu_child_show`; er folgt den Grenzen der View und ihrer Skala), BGRA8 (sRGB auf
Wunsch), Farbraum sRGB wie das `CGImage` des CPU-Pfads. `try_acquire` wartet nie: `nextDrawable` nur, solange weniger
Drawables in Gebrauch sind, als der Layer hat (die Presented-Handler der Drawables zählen, was den Bildschirm erreicht
hat). Darstellungsmodus nur Fifo: Ohne `displaySyncEnabled` zeigt ein Fenster auf macOS trotzdem im Takt des
Compositors (gemessen 8,3 ms je Bild in beiden Fällen). Zwischen allen Encodern eines Befehlspuffers steht ein
`MTLFence` (der Nachfolger wartet), denn Metals Verfolgung sieht nicht durch Textur-Ansichten. `gputest --test all` in
der angemeldeten Sitzung (`tools/apple.py gui`): 541 Prüfungen grün, keine Fehler; `render3dtest` 23 von 26 Skripten.
**Offen:** `srgb`/`validate` (das texturierte Bild „tex“: 20–70 Pixel, Paare in Quads, weichen zwischen zwei Renderings
derselben Szene ab, die Tiefe ist bitgleich; mit Metals Shader-Validierung verschwindet es; vermutet: Ableitungen und
Helper-Lanes oder die Hidden-Surface-Removal der Apple-GPU) und `pbr` (Normal-Maps: 28 Pixel über der Toleranz,
deterministisch; vermutet: grobe statt feiner Ableitungen).

**AP6d umgesetzt (2026-11-10):** `lib/ui` nimmt `gpu` auch auf macOS und iOS; `gpu_out.rs` und `gpu_view.rs` laufen auf
macOS mit `plat::win_gpu_child` ([`apple_mac_gpu.rs`](../lib/plat/apple_mac_gpu.rs)). Der Standard bleibt vorerst aus
(`DEFAULT_ON_APPLE`, Entscheidung 7), `jfgui_GPU=1` schaltet die Ausgabe ein. Drei Drawables, nicht zwei: Von zweien liegt
eines auf dem Bildschirm und nur eines kann unterwegs sein, das halbiert den Takt (gemessen 33 ms je Bild bei 60 Hz, mit
dreien 16,9 ms). `uigputest` in der angemeldeten Sitzung (`tools/apple.py gui`): alle Tests grün, `dpi` und `monitors`
ohne Ergebnis (ein Bildschirm, eine Skala), `noloader`, `nodmabuf`, `refused`, `hwnd` sind auf Apple `SKIP`; die Prüfung
gegen den Bildschirm hat dort kein Ergebnis (der Layer ist von hier nicht lesbar), jedes dargestellte Bild wird aber
zurückgelesen und mit dem Framebuffer verglichen (0 anders). `gpu_output.uis`, `gpu_layers.uis` (Galerie) und
`render3dtest --test window` (0 Pixel anders) grün.

Zahlen für die Entscheidung über den Standard (M2, 1920 × 1080 bei 60 Hz, Entwicklungsstand, je ein Lauf): Start bis zur
Swapchain 354 ms beim ersten Lauf (davon 344 ms Pipeline, Metal übersetzt das MSL), 74 ms mit Metals Shader-Cache, ohne
dass die UI darauf wartet. `uigputest --bench stages` je Bild, CPU des Programms: Schwenken 3,8 ms gegen 6,8 ms auf dem
CPU-Weg, Popup 6,3 gegen 7,2 ms; Wandzeit beide bei 20 ms. Reserviert 4–9 MiB. `--bench view` (Ansicht 1200 × 700):
16,9 ms Bildabstand, das Bild der Ansicht 1,5 ms; auf dem CPU-Weg zusätzlich 1,5 ms Zurücklesen je Bild. **Nicht
gemessen:** die Latenz bis zum Bildschirm und der Vergleich in Ruhe (`--bench idle`/`caret` enden nicht von selbst und
brauchen einen Messfühler von außen).

**AP6e umgesetzt (2026-11-10):** iOS. `lib/plat/apple_ios_gpu.rs` ist das Gegenstück zu `android_gpu.rs`, der
`CAMetalLayer` ein Unterlayer des Layers von `JFView` (`apple_ios.rs`, in `view_layout` an Grenzen und Skala); nur Fenster 0
und nur, solange die Leinwand nichts anderes zeigt (Popups und Werkzeugfenster liegen darauf). Eine Szene, die nicht aktiv
ist, tut keine GPU-Arbeit: Ab `sceneWillResignActive` sagt `win_state` `WST_HIDDEN`, die Ausgabe geht im selben Tick auf den
CPU-Weg zurück, beim Aktivieren wieder auf die Swapchain (im Simulator geprüft: Einstellungen davor, 1,4 ms zurück, 4 ms hin).
Simulator: Sein Gerät meldet keine GPU-Familie (`missing` gilt dort nicht), keine Cube-Arrays (`create_texture`:
`Unsupported`, sonst bricht Metal ab), keine Presented-Handler (ein Present gilt sofort als gezeigt), und seine
API-Validierung bricht bei indirekten Aufrufen ab, die sein Metal korrekt ausführt (`--validate` ohne Wirkung).
Ein schlichtes Programm (`simctl spawn`) hat kein Fenster: `Surface::new` sagt `Unsupported`, die Fenstertests von `gputest` und
`render3dtest` sind dort `SKIP`. `tools/apple.py simapp` startet das Bündel unter UIKit mit der Konsole.
Im Simulator: `gputest --test all` grün (461 Prüfungen, `msl` 718 von 721), `render3dtest` 23 von 26 mit denselben drei
offenen Fällen wie auf dem Mac (unten), `uigputest` unter UIKit (`simapp`): `switch`, `images`, `imgplain`, `viewplain`,
`viewbasis`, `viewlose`, `lose`, `canvasplain`, `idle` grün; was Fenster eines Desktops braucht (neue Größe, zweites
Fenster, DC), ist dort `SKIP`, `view` kam bis zur Ruhe nach der Animation grün und wartet danach auf eine neue Größe. Die Mobile Gallery
zeigt mit `jfgui_GPU=1` im Simulator dasselbe Bild über Metal.

**Auf dem iPhone 14 (A15, Familie Apple8, iOS 27.2; 2026-11-11, vom Nutzer entsperrt):** `gputest --test all` grün (499
Prüfungen). `uigputest` unter UIKit: `switch`, `images`, `imgplain`, `viewplain`, `viewbasis`, `lose`, `idle` grün (jedes
dargestellte Bild zurückgelesen, keins anders). `render3dtest`: jeder Test einzeln grün bis auf `pbr` und `srgb`, mit denselben
Abweichungen wie auf dem M2 (`pbr` 121 Pixel, `srgb` „tex“ 47–48 Pixel). `--test all` in einem Lauf beendet iOS nach
`textures` mit Signal 9 (vermutlich der Speicher eines Programms ohne Szene, das 90 große Texturen hinter vielen anderen
Tests anlegt; `textures` allein ist grün). Die Mobile Gallery geht mit `jfgui_GPU=1` nach 482 ms auf die Swapchain und
zeigt dasselbe Bild. `tools/apple.py device` gibt die `jfgui_*`-Variablen jetzt an das Programm weiter. Das Drehen des Geräts
ist seit 2026-11-24 geprüft (`plattest --test ios` mit `jfgui_GPU=1`: Ebene, Drawable und Canvas folgen).

**AP6f umgesetzt (2026-11-10):** [GPU.md](GPU.md), CHANGELOG, API.md, ROADMAP. Stufe Voll (AP6g) bleibt eine eigene Entscheidung.

**Untersucht (2026-11-11): die Abweichungen von `render3dtest` auf Apple-GPUs.** Auf M2 (Mac, Simulator) und A15 (iPhone) gleich.
- **Das Bild „tex“ (`srgb`, `validate`) ist nicht deterministisch, und das liegt an der Hardware.** Dieselbe Szene mit demselben
  Renderer dreimal hintereinander aufgenommen: jedes Mal 66–115 Bytes anders; die Texturen scheiden damit aus. Gibt `fs` statt
  der Farbe die interpolierten `uv` und die Position aus, sind zwei Renderings an jedem Pixel bitgleich; gibt es die
  Ableitungen von `uv` aus (`dpdxFine`/`dpdyFine`, ganz am Anfang des Shaders auf dem Eingang, im MSL ein schlichtes `dfdx`),
  weichen 62–86 Pixel ab, nur in „tex“. Die Ableitung hängt also von den unsichtbaren Lanes des 2×2-Quads ab, und die belegt
  die GPU von Lauf zu Lauf verschieden. „tex“ wählt Mip-Stufe und Texel selbst aus den Ableitungen (`floor(lod + 0.5)`, das
  nächste Texel), dort wird das Rauschen sichtbar (bis 29 Codes in einzelnen Pixeln); der trilineare Sampler der anderen
  Szenen glättet es unter 1. Ausgeschlossen: mit Null vorbelegte Variablen im MSL (keine Änderung), ein nie greifendes
  `discard` gegen die Hidden-Surface-Removal (keine Änderung), Warten nach jedem Befehlspuffer (AP6c, keine Änderung).
  Mit `MTL_SHADER_VALIDATION=1` sind zwei Renderings bitgleich (sie ändert, wie Metal den Shader ausführt).
- **`pbr` (Normal-Maps, 121 Pixel über der Toleranz von 2, größte 11) ist deterministisch.** Metals Ableitungen sind fein, nicht
  grob: In 1610 von 14 095 Quads der Kugeln haben die beiden Zeilen verschiedene `dpdx`. Der Rahmen der Normal-Map kommt aus den
  Ableitungen von Position und `uv`; an Dreieckskanten weicht er dann auf diesen GPUs vom Strahlenwerfer ab.
- **Nebenbei behoben:** `read()` außerhalb der Textur ist in Metal undefiniert, unter Vulkan und WGSL festgelegt. `shader::msl`
  klemmt jetzt Stufe, Schicht, Probe und Koordinate von `textureLoad` in die Textur und lässt `textureStore` außerhalb fallen.
  Die Abweichung von „tex“ blieb danach dieselbe.

**Entschieden (Nutzer, 2026-11-11): eine Toleranz nur für Apple-GPUs.** `DERIVATIVES_VARY` in
[`apps/render3dtest/common.rs`](../apps/render3dtest/common.rs) (`cfg!(target_vendor = "apple")`): im Bild „tex“ dürfen
höchstens 0,2 % der Pixel (115 von 57 600) über der üblichen Grenze liegen, bei den Normal-Maps von `pbr` höchstens 2 % der
Pixel auf den Objekten falsch sein; die Meldungen nennen die Grenze. Alle anderen Bilder und Ziele prüfen wie bisher.
Danach `render3dtest` 26 von 26 auf dem Mac und im Simulator, auf dem iPhone `srgb` und `pbr` grün.

**Entschieden (Nutzer, 2026-11-11): die UI-Ausgabe bleibt auf Apple standardmäßig aus** (`DEFAULT_ON_APPLE`; `jfgui_GPU=1`
und `gpu on` schalten sie ein). Damit ist AP6 bis auf Stufe Voll (AP6g, eine eigene Entscheidung) fertig.

### AP6g: Stufe Voll auf Metal (Stufenplan, 2026-11-11)

Der Nutzer hat AP6g am 2026-11-11 als Nächstes gewählt. **Was Voll heißt** ([GPU.md](GPU.md) „Feature-Stufen“): zusätzlich zu
Basis Bindless-Tabellen, mehrere indirekte Aufrufe in einem (`draw_indexed_indirect_multi`), die indirekte Anzahl
(`draw_indexed_indirect_count`), die erste Instanz in indirekten Aufrufen, Draw-Parameter (`BaseVertex`, `BaseInstance`,
`DrawIndex`) und Subgruppen im Rechen-Shader. **`render3d`** braucht davon nur Multi-Draw mit erster Instanz (eine Multi-Draw
je Seite, Alpha-Klasse und Phase statt eines Aufrufs je Liste); `gputest` prüft alles.

**Was Metal hat** (auf dem M2 abgefragt; der A15 des iPhones ist Familie Apple8 wie der M2): Metal 3, Argument-Puffer Stufe 2
(bis 1024 Sampler in einem), SIMD-Gruppen-Funktionen, `base_vertex`/`base_instance` und die erste Instanz in indirekten
Aufrufen. Es fehlen Multi-Draw-Indirect, die indirekte Anzahl und ein Draw-Index: Diese drei werden nachgebildet. Der
Simulator meldet weder Familie noch Metal 3 und bleibt Basis; geprüft wird Voll auf dem Mac und dem iPhone.

Entscheidungen (vom Nutzer am 2026-11-11 beide wie empfohlen getroffen: Rechen-Durchgang, Metal 3 mit IDs):

1. **Indirekte Anzahl:** (a, empfohlen) ein kleiner Rechen-Durchgang vor dem Zeichnen schreibt die bis zu `max_count`
   Aufrufe in einen Hilfspuffer und setzt bei allen ab der gelesenen Anzahl die Instanzen auf null; danach zeichnet dieselbe
   Schleife wie bei Multi-Draw. Einfach, dieselben Bindungen wie jeder Aufruf; kostet `max_count` Aufrufe auf der CPU je Mal.
   (b) Indirect Command Buffers: Die GPU schreibt die Aufrufe selbst, keine CPU-Schleife, aber jede Pipeline braucht
   `supportIndirectCommandBuffers`, Bindungen kommen nur geerbt, ein Draw-Index je Aufruf ginge nicht über Bytes. (b) erst,
   wenn Messungen es verlangen.
2. **Bindless:** (a, empfohlen) Metal 3: Die Tabelle ist ein Puffer, in den `set_texture`/`set_sampler`/`set_buffer` direkt
   die Ressourcen-IDs (`gpuResourceID`, `gpuAddress`) schreiben; im MSL ein Argument-Puffer mit Arrays je Art; beim Binden
   macht `useResources` die Ressourcen der Tabelle resident. Voll nur auf Geräten mit Metal 3 (Apple7 und neuer, also A14/M1
   und neuer, sowie Mac2). (b) `MTLArgumentEncoder`: auch Apple6 (A13), mehr Code, langsameres Setzen; das A13 bliebe mit (a) auf Basis.

Stufen (je ein Branch und Commits, Merge nach grünen Suiten, Push nach Rückfrage):

- **AP6g1, Multi-Draw und Draw-Parameter (M):** `draw_indexed_indirect_multi`/`draw_indirect_multi` als Schleife über
  einzelne indirekte Aufrufe mit `stride`, `DrawIndex` als Bytes je Aufruf in einem eigenen Slot (nur wenn der Shader ihn
  liest), `BaseVertex`/`BaseInstance` nativ. Voll wird noch nicht gemeldet; die Tests laufen bis AP6g4 über einen Schalter nur
  auf dem Branch.
- **AP6g2, indirekte Anzahl (S):** nach Entscheidung 1.
- **AP6g3, Bindless (M–L):** nach Entscheidung 2; `shader::msl` übersetzt die Laufzeit-Arrays von Ressourcen (bisher die
  erwartete Ausnahme „Bindless“), Limits nach Metal (Sampler 1024); `gputest` `textures`/`compute` Bindless.
- **AP6g4, Subgruppen und Voll melden (M):** `Features::subgroups` mit Stufen und Operationen, Subgruppengröße 32; `gputest`
  `wgsl` Subgruppen grün. Danach meldet ein Gerät mit Metal 3 Voll.
- **AP6g5, `render3d` und UI auf Voll (M):** `render3dtest` auf Voll (darunter `levels`, Voll gegen Basis; das Bild „tex“
  dort mit derselben Apple-Toleranz), `uigputest` `view` (`AF_GPU_3D` bekommt Voll), Mac und iPhone; Doku (GPU.md, APPLE.md,
  CHANGELOG, API.md).

**AP6g umgesetzt (2026-11-11, Branch `apple/ap6g`).** Zur indirekten Anzahl entschied der Nutzer noch, den Render-Pass zu
unterbrechen (der Rechen-Durchgang kann nicht mitten im Pass laufen); so arbeitet auch MoltenVK.
- **AP6g1:** Multi-Draw als Schleife, `DrawIndex` über den Eintrag `DRAW_INDEX_AT` des Puffers der Puffergrößen (alle 31
  Puffer-Slots von Metal sind belegt), `BaseVertex`/`BaseInstance` nativ; Gerät und Adapter melden die Stufe, ein Basis-Gerät
  maskiert die Voll-Features wie unter Vulkan.
- **AP6g2:** `draw_indexed_indirect_count`: Die Store-Aktionen eines Passes bleiben offen (`MTLStoreActionUnknown`) und werden am
  Ende gesetzt, beim Unterbrechen alle auf Speichern; das Fortsetzen lädt alles und setzt Pipeline, Viewport, Scissor und
  Vertex-Puffer neu. `gputest` prüft dazu einen Aufruf nach dem gezählten im selben Pass (auch unter Vulkan grün).
- **AP6g3:** Bindless wie oben (Entscheidung 2); Sampler entstehen auf Voll mit `supportArgumentBuffers`; Limits 500 000
  Ressourcen, Sampler nach `maxArgumentBufferSamplerCount` (M2: 1024). `shader::msl` übersetzt Arrays von Ressourcen (die
  erwartete Ausnahme „Bindless“ fällt weg), Slots einer Tabelle tragen `Slot::table`.
- **AP6g4:** `Features::subgroups` (SIMD-Gruppen-Funktionen, Größe 32); ein Gerät mit Metal 3 meldet Voll von selbst.
- **AP6g5:** Ergebnisse auf dem M2: `gputest --test all` auf Voll grün (775 Prüfungen, auf Basis 541; `msl` 719 von 721 auch
  als MSL 3.0), `render3dtest` 26 von 26 (in `levels` das Bild „tex“ mit der Apple-Toleranz), `uigputest` alle Ansichten
  grün (`AF_GPU_3D` bekommt Voll), `switch` grün. Im Simulator (Basis) `gputest` und `render3dtest` 26 von 26 unverändert.
  Unter Windows `gputest --test all` (826) und `wgsltest msl` grün; Linux, Android und Web bauen.
- **Auf dem iPhone 14 (A15, Voll; 2026-11-11, vom Nutzer entsperrt):** `gputest --test all` grün (733 Prüfungen, Bindless,
  Multi-Draw und indirekte Anzahl dabei). `render3dtest` je Test einzeln: 17 von 20 grün; `textures`, `occlusion` und `srgb`
  laufen ihren Voll-Teil vollständig grün (32, 23, 56 Prüfungen) und werden im Basis-Teil danach von iOS beendet (Signal 9,
  der Speicher eines Programms ohne Szene; der Basis-Teil war in AP6e einzeln grün, auf dem Mac gibt Metal den Speicher des
  Voll-Teils vollständig frei). `uigputest` unter UIKit: `switch`, `viewplain`, `viewbasis`, `viewlose`, `images`, `lose`,
  `idle` grün.

**Fallen, schon bekannt.** Metal schaltet beim Übersetzen zur Laufzeit schnelle Mathematik ein (NaN, Unendlich,
Kontraktion); MSLs `float3` ist 16 Byte groß (in Puffern `packed_float3`); `[[vertex_id]]` und `[[instance_id]]`
enthalten Basis-Vertex und erste Instanz wie unter Vulkan; Metal hat keine Push-Konstanten; `nextDrawable` wartet;
GPU-Arbeit im Hintergrund beendet eine iOS-App; der Simulator hat nicht alle Fähigkeiten einer echten Apple-GPU;
Apple-GPUs schreiben Zeitstempel nur an Grenzen eines Encoders.

### AP7: Desktop-Dienste auf macOS (M)

- Menüleiste oben, Dock, Statusmenü (Tray), Mitteilungen, Dateizuordnungen (`Info.plist`), Autostart
  (`SMAppService`), Ruhezustand verhindern, Drucken, App-Sandbox und die Rechte aus [PERMISSIONS.md](PERMISSIONS.md).

**Fertig, wenn:** die Desktop-Apps (`jfWord`, `BackupCraft`, JFPainter) auf dem Mac ohne fehlende Grundfunktionen
laufen.

**Aufteilung (2026-11-09).** Die Bestandsaufnahme nach AP4 ergab mehr als die Liste oben: Papierkorb, zuletzt
benutzte Dateien, Locale und Rechtschreibung des Systems (aus AP3), globale Tastenkürzel, `E_POWER` und
`E_SESSION_END` sowie Cmd+Q fehlen ebenfalls. Eine Menüleiste aus den Menüs der App gibt es auf keiner Plattform,
die UI zeichnet ihre Menüs selbst; oben steht deshalb zunächst nur das App-Menü des Systems. AP7 läuft in drei
Schritten, jeder für sich prüfbar und mergebar:

- **AP7a, die App im System:** App-Menü (Über, Ausblenden, Beenden mit Cmd+Q als `E_CLOSE` des Hauptfensters,
  Fenster-Menü mit Cmd+M), App-Delegate (Beenden über Dock oder Abmelden fragt die App), `E_POWER` und
  `E_SESSION_END` (`NSWorkspace`), Ruhezustand verhindern (`IOPMAssertion`), Papierkorb (`NSFileManager`), zuletzt
  benutzte Dateien (`NSDocumentController`), Sprachen und Format des Systems (`CFLocale`), die Rechtschreibung des
  Systems (`NSSpellChecker`), Drucken über den Druckdialog des Systems, Tool-Fenster, die beim Klick die Tastatur nur
  für ein Textfeld nehmen (wie unter Windows).
- **AP7b, Dienste:** Statusmenü (`NSStatusItem`) und Mitteilungen, Dock (Badge, Fortschritt), Autostart (Login-Item
  über einen LaunchAgent, mit Bündel `SMAppService`), globale Tastenkürzel, Dateien und URLs, mit denen das System die
  App öffnet (`application:openURLs:`).
- **AP7c, Bündel und Apps:** GUI-Apps als `NAME.app` mit `Info.plist` und Symbol (`.icns`) aus `build_rs.py` und
  `cargo-jflib`, Dateizuordnungen im `Info.plist`, App-Sandbox und die Rechte aus PERMISSIONS.md als Entitlements;
  dann `jfWord`, `BackupCraft` und JFPainter auf dem Mac.

**AP7a umgesetzt (2026-11-09):** [`apple_mac_app.rs`](../lib/plat/apple_mac_app.rs) baut beim ersten Fenster das
App-Menü und das Fenster-Menü (Deutsch oder Englisch nach der ersten Sprache des Systems). Cmd+Q, „Beenden“ im Dock
und das Abmelden fragen über `applicationShouldTerminate:` das Hauptfenster (`E_CLOSE`), die App entscheidet. Ein
Klick aufs Dock-Symbol holt das Hauptfenster zurück. `NSWorkspace` meldet Ruhezustand und Aufwachen (`E_POWER`) und das
Ausschalten (`E_SESSION_END`); SIGTERM kommt über eine Dispatch-Quelle der Hauptschlange ebenfalls als
`E_SESSION_END`. Tool-Fenster sind Panels einer eigenen Klasse und werden nur bei einem Klick in ein Textfeld zum
Schlüsselfenster. Dazu: Ruhezustand verhindern ([`apple_power.rs`](../lib/plat/apple_power.rs), IOKit-Assertions),
Papierkorb (`NSFileManager`), zuletzt benutzte Dateien ([`apple_recent.rs`](../lib/plat/apple_recent.rs),
`NSDocumentController`), Sprachen und Format des Systems (`CFLocale`, auch iOS; von Hand gesetzte `LANGUAGE`,
`LC_*` gehen vor, `LANG` allein nicht, weil Terminal es aus der Region setzt), die Rechtschreibung des Systems
([`apple_spell.rs`](../lib/plat/apple_spell.rs), `NSSpellChecker`, auf dem Test-Mac 44 Sprachen) und der Druckdialog
(`NSPrintPanel`, danach das PDF des Auftrags über PDFKit auf dem gewählten Papier).

Geprüft auf dem Mac: `plattest --test trash` (19), `power` (10), `spell` (57), `recent` (43), `all` (212) per SSH,
`--test window` (57) in der angemeldeten Sitzung, mit Testhilfen für Menü, Beenden, `NSWorkspace`, SIGTERM und das
abgebrochene Druckpanel. Der Panel-Fokus braucht eine aktive App; er lief erst mit AP7b, als der Test-Mac nicht mehr
auf dem Sperrbildschirm stand.

**AP7b umgesetzt (2026-11-09):** [`apple_mac_services.rs`](../lib/plat/apple_mac_services.rs): das Statusmenü als
`NSStatusItem` (Symbol 18 Punkte hoch, sonst das der App; mit Menü öffnet ein Klick das Menü wie auf dem Mac üblich,
ohne Menü meldet er `Activate`), Mitteilungen über `UNUserNotificationCenter` mit Delegate für Klicks und für das
Zeigen im Vordergrund, das Dock (Badge, der Fortschritt in die Kachel gezeichnet, die Aufgaben als Dock-Menü), Dateien
und URLs, die das System mit der App öffnet (`application:openURLs:`), und globale Tastenkürzel über Carbons
`RegisterEventHotKey`, das keine Freigabe braucht. Gewählte Dock-Aufgaben und vom System geöffnete Dateien kommen bei
der App an wie ein späterer Start (`instance::queue_push`, `UIC_OPEN`), ganz ohne zweiten Prozess. Autostart
([`apple_autostart.rs`](../lib/plat/apple_autostart.rs)) ist ein LaunchAgent in `~/Library/LaunchAgents`, der auch
ohne Bündel geht.

Geprüft auf dem Mac: `plattest --test autostart` (12) in einem Scratch-`$HOME`, `--test window` (76) mit Statusmenü
(Menü, gewählte Zeile, Klick), Dock (Badge, Fortschritt, Aufgaben), `openURLs` und einem Tastenkürzel (sein
Carbon-Ereignis, dasselbe Kürzel ein zweites Mal ergibt `Conflict`). **Fallen:** macOS verweigert Mitteilungen für
Programme ohne Bundle-ID; `currentNotificationCenter` wirft dort sogar eine Ausnahme. Ohne Bündel liefert `notify`
deshalb 0, die echte Prüfung folgt mit den Bündeln in AP7c (macOS fragt den Nutzer dann einmal um Erlaubnis).
Abschlussblöcke des Systems sind Objective-C-Blöcke: Ihre Funktion liegt im Block-Literal bei Offset 16, eigene
Blöcke sind globale Blöcke (`_NSConcreteGlobalBlock`).

**AP7c umgesetzt (2026-11-09), damit ist AP7 fertig:** `build_rs.py` packt jedes Programm für `mac` zusätzlich als
`NAME.app` ([`tools/apple.py`](../tools/apple.py) `mac_bundle`). `Info.plist` kommt aus `PACKAGE`: Name, Version,
`app_id`, `filetypes=` als Dokumenttypen (eigene Typen auch als exportierte UTIs) und `schemes=` als URL-Typen. Das
Symbol entsteht als `NAME.icns` aus `res/app_*.png`, das Bündel wird ad hoc signiert. Mit `sandbox` in PERMISSIONS
schaltet es die App Sandbox ein, mit den Entitlements, die die Regeln brauchen: Netz, vom Nutzer gewählte Dateien,
Drucken, Standort, die Ordner Downloads, Bilder, Musik und Filme sowie befristete Ausnahmen für andere Pfade.
`cargo jflib mac [--run]` macht dasselbe für Apps außerhalb des Repos. `tools/apple.py gui` startet die Kopie im
Bündel, die damit eine Bundle-ID hat und Mitteilungen senden darf.

Geprüft auf dem Mac: `--test window` (77) aus dem Bündel, mit einer gesendeten Mitteilung und dem Klick darauf.
`jfWord` 51 von 53 Skripten (die zwei `rich_field`-Skripte scheitern im Worktree auch unter Windows und Linux),
`BackupCraft` 10 von 10, beide auch im echten Fenster. JFPainter mit `cargo jflib mac` gegen diesen JFLib-Stand (ein
lokaler `[patch.crates-io]` in der Mac-Kopie): 72 von 72 Skripten, die vier Plugin-Skripte übersprungen, dazu ein Lauf im
echten Fenster. Dabei behoben:

- **Schriften:** Die Ordner von macOS (`/System/Library/Fonts`, `/Library/Fonts`, `~/Library/Fonts`) fehlten,
  die Schriftliste war leer.
- **Drucken:** Ohne Fenster der App (headless) geht kein Druckdialog auf, das Ergebnis ist `ERR_UNSUPPORTED` wie
  unter Linux ohne Display.
- **`cargo jflib test`:** Eine Zeile `#!only windows linux` lässt ein Skript nur auf diesen Systemen laufen.
- **JFPainter** (eigenes Repo, Branch `claude/mac-ap7c`): Native Plugins nutzen die x86-64-Konvention `win64`.
  Der Plugin-Host läuft deshalb nur auf x86-64 unter Windows und Linux, anderswo gibt es nur die eingebauten Effekte.
  Die Systemdienste (Update-Prüfung, Scanner über SANE) laufen jetzt auch auf macOS.

Offen für AP8: `.dmg`, Developer-ID-Signatur und Notarisierung (dann mit Hardened Runtime), `SMAppService` für
Autostart in der Sandbox, eine Bildaufnahme über ImageCaptureCore statt SANE.

**Scanner (2026-11-27):** Die Bibliothek hat jetzt `plat::scan` ([`scan.rs`](../lib/plat/scan.rs)): `scan_start(title)`
öffnet den Scan-Dialog des Systems, `scan_poll()` gibt einmal die Datei, wie der Scanner sie schrieb (Name und Bytes,
PNG), `Cancelled` oder `Failed`. Auf macOS ([`apple_mac_scan.rs`](../lib/plat/apple_mac_scan.rs)) ist das ein Fenster
mit ImageKits Geräteliste (lokale und Netzwerkscanner) neben `IKScannerDeviceView`, dem Dialog von Vorschau.app, auf
ImageCaptureCore; der Scan landet in einem eigenen Ordner unter dem Temp-Ordner, wird gelesen und entfernt. Windows
(WIA) und Linux (SANE) folgen, bis dahin `Unavailable`; JFPainter nutzt bis zu einem neuen Release weiter seinen
eigenen Weg. Geprüft mit `plattest --test scan` und `scan-ui` auf dem Mac mini: Fenster auf, ein zweites `Busy`,
Schließen gibt `Cancelled`. Ein echter Scan steht aus: Der Netzwerkscanner im LAN meldet sich nicht per Bonjour
(kein `_uscan._tcp`, `icdd` fand 0 Geräte), so fand der Mac ihn nicht.

**Ton (2026-12-05, Spiel 1, Welle 4):** `plat::audio` hat jetzt eine Ausgabe auf macOS und iOS
([`apple_audio.rs`](../lib/plat/apple_audio.rs), [GUIDE.md, Abschnitt 33](guide/33-sound.md)):
Core Audios Ausgabe-Einheit, auf macOS AUHAL auf dem Standardgerät, auf iOS RemoteIO mit der Audio-Sitzung in der Kategorie
Ambient. Der Feed rendert im Rückruf der Einheit auf Core Audios Echtzeit-Thread wie bei AAudio auf Android; ein Thread je Stream
startet, pausiert und stoppt die Einheit, ein Lauscher auf das Standardgerät öffnet sie auf einem neuen. Gewählt statt einer
AudioQueue: ein Rückruf je Gerätepuffer ohne die Puffer der Queue und ihre Latenz, dieselbe Einheit auf beiden Systemen.
Zuerst nur mit Nullen geprüft (`audiotest --test silent`, 24 von 24 auf dem Mac mini, 23 von 23 im iOS-Simulator).

**Ton gehört, Systemtöne (2026-12-30):** `audiotest --test hear` spielt Töne und misst sie mit dem Mikrofon desselben Geräts
([`room.rs`](../apps/audiotest/src/room.rs)), `--test listen` hört einem Gerät daneben zu. Auf dem iPhone 14 (iOS 27.2):
`silent` 23 von 23, `hear` 13 von 13 -- ein Stream, `play()` und ein Systemton kommen mit ihrer Frequenz an, ein Stream läuft
weiter, während das Mikrofon aufgeht und schließt, und mit `voice` nimmt Apples Einheit den eigenen Ton heraus. Der Mac mini:
`play` 20 von 20, und das iPhone daneben hörte 1234 und 777 Hz. `device()` einer Aufnahme nennt auf iOS jetzt das Mikrofon
(vorher den Lautsprecher). Die Töne des Systems: auf macOS der Warnton des Benutzers (`AudioServicesPlayAlertSound`, bei
Warnton-Lautstärke 0 gibt `sound()` `false`), auf iOS erzeugte Töne, denn iOS bietet einer App keine an; die Meldungsdialoge
beider Systeme öffnen ohne Ton (`dialog_sounds()` `false`). Den Warnton des Macs hörte das iPhone bei halber
Warnton-Lautstärke (zwei Ausschläge im Abstand der Aufrufe, neunmal über dem Raum). Offen: das Mikrofon auf einem Mac, der
Mac mini hat keins.

#### Menüs in der Menüleiste (2026-11-10)

Die Hand-Probe des Nutzers im Vollbild zeigte: macOS legt dort, sobald der Zeiger den oberen Bildschirmrand
erreicht, seine Menüleiste und einen Streifen mit der Titelleiste des Fensters über dessen oberen Rand, genau über
die Menüzeile der App. Zwei Varianten wurden gebaut: A, die Menüs der App in der Menüleiste von macOS, und B, im
Vollbild rückt die View unter diesen Streifen. Der Nutzer hat A gewählt, wie es auf dem Mac üblich ist.

- [`plat::sysmenu`](../lib/plat/sysmenu.rs) (`sysmenu_supported`, `sysmenu_set`, `sysmenu_take`, `SysMenuItem`):
  die Menüs einer App in der Menüleiste des Systems. Auf macOS stehen sie zwischen dem App-Menü und dem
  Fenster-Menü ([`apple_mac_app.rs`](../lib/plat/apple_mac_app.rs)); jede Zeile meldet ihre ID über ein Objekt
  unserer Klasse `JFSysMenu`, aktiv und Häkchen wie in der Liste, Tastenkürzel mit Command, Option und Shift.
  Anderswo nicht unterstützt.
- `ui.menubar(None)` des Hauptfensters gibt auf dem Mac mit Fenster die Menüs des `AppDesc` dorthin weiter (Befehle
  mit Beschriftung, Zustand und Kürzel, die Zeilen von `Mi::List` oder ihr Platzhalter) und zeichnet im Fenster
  keine Zeile. Eine dort gewählte Zeile läuft wie ein Klick (`cmd_run`). Läufe ohne Fenster (Skripte) behalten die
  Zeile im Fenster, `jfgui_SYSMENU=0` ebenso.
- Geprüft: `plattest --test window` (Menüs, Zeilen, Häkchen, Kürzel, eine gewählte Zeile, Ersetzen, Entfernen)
  und die Skripte der Gallery auf dem Mac.
- Das iPad (AP9, 2026-11-19) nimmt denselben Weg: Die Menüs kommen in die Leiste von iPadOS, die Zeile im Fenster
  bleibt dort (`sysmenu_window_row`). Seitdem nimmt ein Durchgang des Hauptfensters ohne `menubar(None)` die Menüs
  wieder aus der Leiste, auf dem Mac ebenso (eine Seite ohne Menüleiste lässt keine alten Menüs oben stehen).

### AP8: Pakete, Updates, CI, Dokumentation (M)

- `.app` als `.dmg`, Signatur mit Developer ID und Notarisierung, Update-Kanal `macos-aarch64`, iOS über TestFlight,
  falls gewünscht.
- `.github/workflows/apple.yml` auf den macOS-Runnern von GitHub (kostenlos für öffentliche Repositories), mit
  Simulator, Start nur per Hand, bis der Lauf stabil ist.
- Erst jetzt README, [PACKAGING.md](PACKAGING.md), GUIDE und Website.

**Fertig, wenn:** ein signiertes und notarisiertes Programm auf einem fremden Mac ohne Warnung startet und sich
aktualisiert.

**Aufteilung (2026-11-09).** Der Nutzer tritt dem Apple Developer Program bei (Frage 3 unten); bis Zertifikat und
Zugang da sind, entsteht alles, was ohne sie geht. Dabei fiel auf: `update::target()` meldet auf dem Mac
`linux-aarch64`. AP8 läuft in vier Schritten:

- **AP8a, Pakete und Updates auf dem Mac:** `.dmg` (`hdiutil`, mit einer Verknüpfung auf `/Applications`) aus
  `tools/package.py --formats dmg` und `cargo jflib package --formats dmg`. `update::target()` meldet
  `macos-aarch64` und `ios-aarch64`. Eine neue Update-Art `app` ersetzt das ganze Bündel (die Signatur deckt das
  Bündel, nicht nur das Programm): neben das alte entpackt, die Signatur des neuen gegen die Anforderung des laufenden
  geprüft, getauscht, neu gestartet; Probe und Rückfall wie bei `exe`. Ein Programm an einem Ort ohne Schreibrecht
  oder von macOS verschoben (App Translocation) bekommt `ReadOnly`. `tools/package.py --update` schreibt den Kanal mit.
- **AP8b, CI:** `.github/workflows/apple.yml` auf den arm64-Runnern von GitHub, nur per Hand gestartet: Bau für
  `mac` und den Simulator, die Skripte der Gallery und von `androidGallery`, `coretest`, `plattest` ohne Fenster, ein
  `.dmg` als Artefakt.
- **AP8c, Developer ID und Notarisierung:** Signatur mit „Developer ID Application“, gehärteter Laufzeit und
  Zeitstempel, `notarytool` über ein Profil im Schlüsselbund, `stapler`. Abnahme: ein `.dmg` mit dem
  Quarantäne-Attribut eines Downloads startet ohne Warnung (`spctl --assess`) und aktualisiert sich. TestFlight für
  iOS danach, falls gewünscht.
- **AP8d, Dokumentation:** README, [PACKAGING.md](PACKAGING.md), GUIDE und die Website (deren Inhalt vorher mit dem
  Nutzer abgestimmt).

**AP8a umgesetzt (2026-11-09):** `tools/package.py --formats dmg` und `cargo jflib package --formats dmg` bauen auf dem
Mac je Stil ein `.dmg` (BackupCraft, JFPainter mit vier Stilen); `jfgui_MAC_IDENTITY` schaltet die Signatur von ad hoc
auf ein Zertifikat mit gehärteter Laufzeit und Zeitstempel um. Die Update-Art `app` ([UPDATES.md](UPDATES.md) „macOS
app bundles“) tauscht das Bündel als Ganzes; `updatetest --test app` prüft Einspielen, Signatur, Rückfall und die
Ablehnungen, `--test update` und `--test apply` laufen jetzt auch auf dem Mac. Dabei gefunden: Ein `exe`-Update verlor
auf dem Mac das Ausführrecht, und `cargo jflib keygen` baute sein Signierprogramm dort für Linux.

**AP8b umgesetzt (2026-11-09):** [`.github/workflows/apple.yml`](../.github/workflows/apple.yml), nur per Hand: `coretest`,
die Skripte von `gallery` und `updatetest`, `plattest` ohne Fenster (`all`, `cliprich`, `spell`), `androidGallery` im
Simulator und ein `.dmg` von BackupCraft als Artefakt. Auf dem Mac zu Hause liefen alle Schritte grün; der erste Lauf
auf GitHub folgt nach dem Push. `build_rs.py` startet Programme mit `ui` auf dem Mac über ihr Bündel (`tools/apple.py
gui`); updatetest nimmt dann eine Programmdatei außerhalb davon, sonst bekäme es nur `app`-Einträge. Der erste Lauf
auf GitHub (2026-11-10) lief in 14 Minuten grün durch.

**Nach Metal (2026-11-14):** Der erste Lauf mit der UI-Ausgabe auf Metal (43629546089) scheiterte an
`gpu_layers.uis`, `gpu_layers_rtl.uis` und `gpu_output.uis` („gpu expect raster …“, „gpu wait -> not on the
swapchain“). Ursache ist nicht die virtuelle GPU des Runners, sondern sein Bildschirm: Er fasst die Fenster der
Skripte (1000×900, 1000×800) nicht, macOS hält sie kleiner, sie bleiben auf dem CPU-Pfad. Auf dem M2 mit
1920×1080 entsteht mit Fenstern über der Bildschirmhöhe dasselbe Fehlerbild, bis zur selben Zeile. `gpu on`
meldet in diesem Fall jetzt `SKIP` (die Arbeitsfläche des Bildschirms kleiner als das Fenster, das System hält es
kleiner). Dabei gefunden: Wurde der Device verloren, während kein Fenster auf ihm zeigte, versuchte ein neues
Fenster seine Swapchain immer wieder auf dem verlorenen Device; jetzt gilt das als Ausfall des Device, ein neuer
folgt. Ein Schritt des Workflows zeigt Bildschirm und GPU des Runners (`NSScreen` über `osascript`, `gputest
--info`). Der Lauf 43638582705 meldete „Apple Paravirtual device“, Familie Apple4, Metal 2.4, Stufe Basis, nutzbar
(`missing` leer); die drei Skripte liefen dort mit `SKIP` in je rund einer Sekunde durch (vorher 26 s mit Fehlern).
`system_profiler SPDisplaysDataType` gibt auf diesen Runnern nichts aus.

**AP8c umgesetzt (2026-11-10):** Mit `jfgui_MAC_IDENTITY` („Developer ID Application: …“) und `jfgui_MAC_NOTARY`
(ein Profil von `xcrun notarytool store-credentials`) notarisieren `tools/package.py --formats dmg` und `cargo jflib
package --formats dmg` erst das Bündel, dann das Image, und heften beiden ihr Ticket an (`stapler`): Eine aus dem
Image gezogene Kopie startet auch offline. Über SSH ist der Schlüsselbund gesperrt; `tools/apple.py` lässt codesign
mit Zertifikat und notarytool dann in der angemeldeten Sitzung laufen (`keychain_run` über `gui_run`, ohne Fenster).
Die Einrichtung (Zertifikat, app-spezifisches Passwort, Profil) steht in [PACKAGING.md](PACKAGING.md) „macOS: .dmg“.
Abnahme mit BackupCraft auf dem Mac mini: Die `.dmg` mit dem Quarantäne-Attribut eines Downloads, die App darauf
und eine herauskopierte Kopie nimmt Gatekeeper an (`spctl --assess`: „accepted, source=Notarized Developer ID“),
`stapler validate` und `syspolicy_check distribution` sind zufrieden; die ad hoc signierte `.dmg` und App lehnt er
ab. `updatetest --test app` mit `jfgui_MAC_IDENTITY` aktualisiert Bündel mit der Developer ID und lehnt dieselbe
App ad hoc signiert ab. Die erste Notarisierung des neuen Kontos brauchte rund zwei Stunden, danach dauerten beide
Einreichungen zusammen gut eine Minute. Dabei gefunden: Das Programm eines Bündels mit Developer ID beendet macOS
sofort, wenn es außerhalb des Bündels läuft („invalid Info.plist“); updatetest nimmt für seine `exe`-Tests deshalb
das einfache Programm neben dem Bündel. Die Hand-Probe des Nutzers (die `.dmg` aus „Downloads“ geöffnet, die App
gestartet) fand einen Fehler, den `spctl` nicht sieht: `tools/package.py` kopierte das Programm ohne Ausführrecht,
die App öffnete nicht; behoben, `mac_dmg` lehnt ein solches Bündel jetzt ab, danach startete sie mit der üblichen
Rückfrage. Signieren in der CI gehört in die Repositories der Apps, nicht in JFLib (Entscheidung des Nutzers vom
2026-11-10): Die Test-Apps der Bibliothek bleiben ad hoc signiert, [PACKAGING.md](PACKAGING.md) „macOS: .dmg“ zeigt
die Schritte für den Workflow einer App. TestFlight ist gestrichen (Nutzer, 2026-11-10): Es verteilt eine echte App
an Tester und gehört damit zur iOS-Version einer App in ihrem eigenen Repository, nicht zur Test-Galerie der
Bibliothek.

**AP8d umgesetzt (2026-11-10), damit ist AP8 fertig:** README, [PACKAGING.md](PACKAGING.md), [UPDATES.md](UPDATES.md)
und GUIDE nennen macOS und iOS (mit AP8a–AP8c). Die Website jflib.org (Repository jflibWebsite, Inhalt vorher mit dem
Nutzer abgestimmt) führt beide als native Ziele auf der Startseite, unter Features, im Vergleich und in der Roadmap
(dort „Fertig“; als Nächstes Metal und VoiceOver), in allen fünf Sprachen; Docs und Galerie kommen aus `8c94d080`.

### AP9: iPadOS (M)

Das iPad ist dasselbe Bauziel wie das iPhone (`aarch64-apple-ios`). `tools/apple.py` trägt schon beide Gerätefamilien
(`UIDeviceFamily` 1 und 2) und die vier Ausrichtungen des iPads ein, die App läuft dort also nativ. Geprüft ist das
noch nie; ein iPad zum Testen fehlt bisher, der Simulator hat welche.

- **Fenstergrößen:** Split View, Slide Over und Stage Manager ändern die Größe frei und laufend. Der Host gibt jede
  Größe sauber weiter, auch mit Sicherheitsbereich und Tastatur.
- **Form-Faktor:** `ui.form_factor()` meldet auf dem iPad `FF_TABLET`. Zu klären: ob ein großes Fenster im Stage Manager
  als Desktop zählt.
- **Menüs:** Die Menüs der App kommen in die Menüleiste von iPadOS (`UIMenuBuilder`). Dasselbe Problem hat der Mac: Im
  Vollbild verdeckt die Leiste von macOS die Menüzeile im Fenster (vom Nutzer gesehen am 2026-11-10). Beide
  zusammen entwerfen.
- **Tastatur und Zeiger:** Tastenkürzel über `UIKeyCommand` (mit der Übersicht beim Halten von ⌘), Mausbewegung ohne
  Taste (`UIHoverGestureRecognizer`, siehe AP5).
- **Apple Pencil:** Druck und Neigung auf dem iPad prüfen, Schweben auf Geräten, die es können.
- **Bei Bedarf:** mehrere Fenster einer App (`UIApplicationSupportsMultipleScenes`), Drag & Drop zwischen Apps.

**Fertig, wenn:** `androidGallery` im iPad-Simulator in allen Fenstergrößen richtig läuft, die Skripte grün sind und
die Menüs in der Leiste von iPadOS erscheinen. Stift und Stage Manager brauchen ein echtes iPad; ohne eines bleiben sie
als ungeprüft vermerkt.

**Umgesetzt (2026-11-19):** [`apple_ios_pad.rs`](../lib/plat/apple_ios_pad.rs) neben dem Host, geprüft im Simulator
„iPad Pro 13-inch (M5)“ mit iPadOS 27.2, der im Fenster-Modus von iPadOS 26 läuft.

- **Fenstergrößen:** Der Host gab jede Größe schon weiter (`layoutSubviews` der View, darin Sicherheitsbereich und
  `keyboardLayoutGuide`). Neu: Das Bild eines iPads hat seine vollen 2 px pro Punkt, bis 2752 px an der langen Seite
  statt 2048 (vorher war jedes iPad unscharf, das 13-Zoll-Modell mit 1,49 px pro Punkt); ein externer Bildschirm im
  Stage Manager bleibt darüber begrenzt. Über der Tastatur des iPads steht keine „Fertig“-Leiste mehr (sie hat eine
  eigene Taste; mit Hardware-Tastatur stünde die Leiste allein am unteren Rand). `plattest --test ipad` stellt das
  Fenster in seiner Szene auf die Größen von Slide Over (320 pt), Split View (1/3, 1/2, 2/3) und Stage Manager
  (700 × 500, 500 × 700, 1000 × 760 pt) und zurück, holt die Tastatur (die View schrumpft von 1324 auf 941 pt) und
  prüft jedes Mal Canvas, Größe der App und gezeigtes Bild. Das echte Fenster lässt iPadOS nur den Nutzer ändern:
  `sizeRestrictions` der Szene ändert es nicht, und Drehen über `requestGeometryUpdate` behält im Fenster-Modus die
  Ausrichtung. `jfgui_IOS_WINDOW=BxH` stellt das Fenster für Bildschirmfotos auf eine Größe.
- **Form-Faktor:** `FF_TABLET`, unter 600 pt an der kürzeren Seite `FF_PHONE` (Slide Over, Split View 1/3 und 1/2 im
  Hochformat, kleine Fenster im Stage Manager). Ein großes Fenster im Stage Manager bleibt Tablet (Entscheidung des
  Nutzers vom 2026-11-19: iPadOS besitzt das Fenster und zeichnet seine Knöpfe selbst, der Finger bleibt der
  Hauptweg; Apps richten sich trotzdem nach der Größe).
- **Menüs:** `plat::sysmenu` auf dem iPad. `JFAppDelegate` ist jetzt ein `UIResponder` und baut das Hauptmenü
  (`buildMenuWithBuilder:`): die Menüs der App nach dem App-Menü, vor „Window“; File, Edit, Format und View des
  Systems gehen. Zeilen sind `UICommand`, mit Kürzel `UIKeyCommand` (Funktions- und Pfeiltasten unter UIKits Namen,
  ein doppeltes Kürzel nur einmal, Einfügen hat keine Taste), Trenner werden Inline-Gruppen, Häkchen und gesperrte
  Zeilen wie in der Liste; die Aktion `jfSysMenu:` läuft die Responder-Kette hinauf zum App-Delegate. Die Zeile im
  Fenster bleibt (Entscheidung des Nutzers vom 2026-11-19, `sysmenu_window_row`): Die Leiste von iPadOS erscheint erst
  nach einem Wischen vom oberen Rand oder mit dem Zeiger dort. `androidGallery` hat ihre Menüleiste jetzt im
  `AppDesc` (`ui.menubar(None)`): Auf der Seite „Menüs & Auswahl“ stehen ihre Menüs in der Leiste von iPadOS.
  iPadOS baut das Hauptmenü erst, wenn es gebraucht wird; im Test kam trotz `setNeedsRebuild` und
  `UIMainMenuSystem setBuildConfiguration:` kein Aufruf (die Responder-Kette stimmt: der App-Delegate ist
  `nextResponder` der App). Der Test baut es deshalb mit einem Stellvertreter für `UIMenuBuilder` aus UIKits eigenen
  `UIMenu`-, `UICommand`- und `UIKeyCommand`-Objekten und wählt Zeilen über die Responder-Kette.
- **Tastatur und Zeiger:** Tastenkürzel als `UIKeyCommand` im Hauptmenü (daraus kommt auch die Übersicht beim
  Halten von ⌘), Tasten ohne Menüzeile wie bisher über `pressesBegan`. Der Zeiger ohne Taste über einen
  `UIHoverGestureRecognizer` (`E_MOVE`, beim Verlassen der View `E_LEAVE`; das Schweben des Stifts als Stift ohne
  Druck), zwei Finger auf dem Trackpad und das Mausrad über einen `UIPanGestureRecognizer`, der nur
  Scroll-Ereignisse nimmt (`E_WHEEL` in Pixeln, `WHEEL_PIXELS`, wie das Trackpad des Macs), das Kneifen auf dem
  Trackpad als Strg + Rad wie auf dem Mac. Keiner der Erkenner nimmt, verzögert oder bricht einen Finger ab. Das
  Info.plist nennt jetzt `UIApplicationSupportsIndirectInputEvents`: Ohne den Schlüssel liefert UIKit Klicks von
  Trackpad und Maus als Finger, der Mausweg von AP5a kam nie an.
- **Geprüft:** `plattest --test ipad` 62 von 62, die elf Skripte von `androidGallery` im iPad-Simulator,
  Bildschirmfotos der Gallery im ganzen Fenster, in Slide Over und im Stage Manager (700 × 500 pt mit der Menüzeile).
- **Ungeprüft, braucht ein echtes iPad oder eine Hand-Probe:** die Leiste von iPadOS selbst und die Übersicht beim
  Halten von ⌘ mit den Menüs der App (im Simulator von Hand: Zeiger an den oberen Rand), echte Größenwechsel durch
  Ziehen in Split View und Stage Manager, Apple Pencil (Druck, Neigung, Schweben), Multitouch mit mehr als zwei
  Fingern, Trackpad und Maus mit echten Ereignissen (Schweben, Rad, Kneifen), Metal-Stufe Voll.
- **Nicht gebaut:** mehrere Fenster einer App (`UIApplicationSupportsMultipleScenes`) und Drag & Drop zwischen Apps.
  Die Bibliothek hat auf iOS ein Fenster pro App; beides wäre ein eigener Schritt, wenn eine App es braucht.

### Pads auf iOS (AND4)

Seit dem 31.12.2026 hat iOS dieselben Pads wie der Mac: [`apple_gamepad.rs`](../lib/plat/apple_gamepad.rs) liest auf beiden
das GameController-Framework. Auf dem Mac fragt die Schleife der App die Werte ab; auf iOS gehört die Schleife UIKit,
deshalb meldet dort der `valueChangedHandler` jedes Pads jede Änderung. Ein Pad spricht nur zur App im Vordergrund.
Geprüft im Simulator mit `plattest --test pad` und einem Pad, das das Framework selbst erzeugt; ein echtes Pad fehlt noch.
Die gefangene Maus bleibt auf iOS `Unsupported`.

## Reihenfolge

```text
AP0 -> AP2 -> AP3 -> AP4 -> AP7 -> AP8
AP1 (Safari): sofort, parallel
AP5 (iOS): nach AP2, parallel zu AP3/AP4
AP6 (Metal): nach AP4 oder AP5
AP9 (iPadOS): nach AP5, unabhängig von AP6
```

Vom ARM64-Plan nutzt Apple NEON (ARM6, fertig), später ARM4 (Plugin-ABI, nur für macOS-Plugins) und ARM7: Ein Mac
mit Apple Silicon ist echte ARM-Hardware für die Prüfung der Atomics.

## Fallen

- **Keine Syscalls direkt:** Nummern und Aufrufe ändern sich mit macOS-Updates, nur libSystem bleibt.
- **Seiten haben 16 KB** auf Apple Silicon. `4096` steht an mehreren Stellen in `plat`.
- **Register `x18`** gehört auf Apple dem System, handgeschriebener Assembler darf es nicht anfassen.
- **Variadische Aufrufe** legen auf Apple ARM64 alle Argumente auf den Stack. `objc_msgSend` muss pro Aufruf auf
  die genaue Signatur umgewandelt werden, nie variadisch.
- **`c_char` ist auf Apple vorzeichenbehaftet**, anders als auf Linux ARM64.
- **Nur der Hauptthread** darf AppKit und UIKit anfassen.
- **Koordinaten:** AppKit zählt von unten links und in Punkten, nicht in Pixeln.
- **Signatur ist Pflicht:** Jedes ARM64-Programm muss signiert sein, ad hoc reicht lokal. Wer das Programm nach dem
  Signieren ändert, macht es ungültig.
- **Rechte für Bildschirmaufnahme und Eingabe** (TCC) hängen an der Signatur. Eine Ad-hoc-Signatur ändert sich mit
  jedem Bau, die Freigabe ginge jedes Mal verloren. Für solche Tests ein festes Zertifikat nehmen.
- **Schlüsselbund über SSH gesperrt:** Signieren mit dem Entwicklerzertifikat scheitert per SSH
  (`errSecInternalComponent`), solange der Schlüsselbund dort nicht entsperrt ist. Ad hoc geht immer.
- **Fenster aus SSH** erscheinen nur in der Sitzung des angemeldeten Nutzers. `launchctl asuser` braucht root, `open`
  geht: `tools/apple.py gui` startet darüber ein Bündel, dessen Skript das Programm im Repository-Ordner startet (bei
  LaunchServices ist der Arbeitsordner sonst `/`).
- **iOS:** kein nachgeladener Code, keine fremden Prozesse, Hintergrund nur eingeschränkt. Die Agenten von
  BackupCraft gibt es dort nicht.
- **Rosetta** als Übergang für x86-64 lohnt nicht: Apple hat angekündigt, es nach macOS 27 nur noch eingeschränkt
  anzubieten.
- **Semaphoren von libdispatch** beenden den Prozess, wenn sie mit einem kleineren Stand freigegeben werden, als
  sie angelegt wurden. `apple_thread.rs` legt sie deshalb bei 0 an und erhöht danach.
- **`readdir`:** Der Eintrag kann kürzer sein als `struct dirent` mit seinen 1024 Bytes Namen. Keine Referenz auf
  den ganzen Eintrag bilden, nur `d_namlen` Bytes lesen.
- **`fsync`** lässt die Daten auf Apple im Cache des Laufwerks, erst `F_FULLFSYNC` schreibt sie wirklich.
- **Ton aus SSH ist hörbar:** Ein Programm, das per SSH startet, spielt über den Lautsprecher des Macs (der Mac mini hat einen
  eingebauten). Skripte mit dem echten Gerät dort nur mit Nullen (`audiotest --test silent`); die hörbaren Skripte von `audiotest`
  laufen nur unter Windows, Linux, Android und im Browser (`#!only`).
- **iOS beendet ein Programm ohne Fenster nach 20 s** (`0x8BADF00D`, der Wächter beim Start) und fragt nur über einem Fenster
  nach dem Mikrofon. Ein längerer Test läuft auf dem iPhone deshalb auf einem Thread neben der Oberfläche (`audiotest --test hear`).
- **FSEvents liefert spät:** Änderungen kurz vor dem Start eines Watchers kommen erst danach an, auch nach
  `FSEventStreamFlushSync`. Erst eine Markierungsdatei grenzt sie sicher ab.
- **`sockaddr` hat auf Apple ein Längenbyte** vor der Familie (ein Byte), `AF_INET6` ist 30, `SOL_SOCKET` 0xffff, und
  `sun_path` fasst 104 statt 108 Bytes. Abstrakte Socket-Namen gibt es nicht.
- **`posix_spawn` statt `fork`:** In einem Prozess mit Threads ist `fork` unsicher, `posix_spawn` erledigt Umleitung,
  Prozessgruppe, Signale und das Schließen der übrigen Deskriptoren in einem Aufruf.
- **Skripte sind headless:** `--script` öffnet nie ein Fenster. Grüne Gallery-Skripte sagen nichts über AppKit, das
  prüfen `plattest --test window` und `--test dnd`.
- **Kein `windowDidMove`,** wenn eine Größenänderung den Ursprung verschiebt (Ziehen an der oberen oder linken Kante,
  `setFrame` mit neuer Lage und Größe). Das Backend vergleicht deshalb die Lage nach jeder Änderung selbst.
- **Key-up mit Command** behält `NSApplication` für sich, es kommt nie beim Fenster an.
- **Der Sichern-Dialog läuft in einem anderen Prozess:** `ok:` aus dem eigenen Code bewirkt nichts, `cancel:` schon. Die
  Testhilfe beendet ihn mit `[NSApp stopModal]`.
- **Benachrichtigungen wecken die Schleife nicht:** Ein Rückruf, der ein Ereignis einreiht, muss `wake()` auslösen, sonst
  wartet `nextEventMatchingMask` weiter auf ein Ereignis von AppKit.
- **Synthetische Mausbewegungen** schickt `[NSWindow sendEvent:]` an den First Responder, nicht an die View unter dem
  Punkt; echte kommen über die Tracking-Area. Ein Panel hat keine View als First Responder.
- **`clip_set_many`** nimmt nur Textformate (cliprich.rs), Bilder gehen über `clip_set`.
- **UIKit ohne Szene geht nicht mehr:** Mit dem SDK von iOS 27 braucht eine App `UIApplicationSceneManifest` im
  `Info.plist` und einen Szenen-Delegate, der das Fenster mit `initWithWindowScene:` anlegt.
- **`simctl spawn` startet im Datenordner des Simulators** (`…/Devices/UDID/data`) und hat keine Shell, also auch
  kein `cd`. `tools/apple.py sim` gibt den Ordner als `jfgui_CWD` mit (`SIMCTL_CHILD_`), `main` wechselt dorthin.
- **Die Zwischenablage liest nur eine App:** Ein mit `simctl spawn` gestarteter Prozess kann `UIPasteboard` setzen,
  liest aber nichts zurück. Als App (`simctl launch`) geht beides; Inhalte anderer Apps fragt iOS beim Lesen nach.
- **Core Motion zählt anders:** Beschleunigung und Schwerkraft in g und mit umgekehrtem Vorzeichen (Bildschirm nach
  oben: z = -1), die Bibliothek will m/s² mit +9,81. Ob die Rotationsmatrix der Lage vom Bezug zum Gerät abbildet
  oder umgekehrt, entscheidet `apple_ios_motion.rs` an Schwerkraft und Magnetfeld derselben Probe.
- **`wake()` unter dem Host:** Das Wecken ist über ein Flag zusammengefasst, das nur die Warteschleife eines
  Programms zurücksetzt (`wake_consume`). Unter UIKit wartet niemand darauf: Das Flag blieb nach dem ersten Wecken
  stehen, jedes weitere ging verloren (die Sensoren-Seiten froren beim ersten Messwert ein). Mit dem Host geht
  `wake()` deshalb direkt an ihn (`apple_ios.rs`).
- **Ohne Nutzungstext fragt iOS nie:** `requestWhenInUseAuthorization` tut ohne
  `NSLocationWhenInUseUsageDescription` im `Info.plist` nichts.
- **Zwei Bildschirme:** Der Simulator „iPhone Duo“ hat zwei Displays, `simctl io screenshot` will dann `--display`.
  `tools/apple.py` nimmt ihn nicht von selbst.

## Testen

| Was | Wo | Grenze |
|---|---|---|
| Logik, `coretest`, `portabletest` | Terminal des Macs per SSH | keine |
| Fenster macOS | angemeldete Sitzung auf dem Mac, per SSH über `tools/apple.py gui` | Mac darf nicht schlafen; Bildschirmfotos bräuchten eine Freigabe (TCC), die Tests lesen die Pixel des eigenen Layers |
| iOS | Simulator per `xcrun simctl`, iPhone per `xcrun devicectl` | Gerät gekoppelt, entsperrt, Entwicklermodus; Signatur braucht den entsperrten Schlüsselbund |
| Safari | Mac per `safaridriver`, iPhone per Web-Inspektor | `safaridriver --enable` einmal per Hand (Admin-Passwort) |
| CI | macOS-Runner von GitHub | keine echten Geräte, nur Simulator |

Die Regel gegen Fenster-Fluten gilt auch hier: höchstens drei Runden pro Variante, keine echte Eingabe unter dem
Zeiger des Nutzers.

## Offene Fragen

1. **Mac:** Mac mini M2 (AP0). Offen: Nutzt ihn noch jemand?
2. **iPhone:** iPhone 14 mit iOS 27.2 (AP0). Offen: Ist es das Alltagsgerät, also Tests nur auf Zuruf wie beim A56?
3. **Apple Developer Program** (99 € im Jahr) oder die kostenlose Apple-ID? Bis AP7 die kostenlose (AP0): Apps laufen
   auf dem iPhone nur sieben Tage, ohne TestFlight und ohne Notarisierung. Für AP8 tritt der Nutzer bei (2026-11-09);
   Mitglied seit 2026-11-10 (Team 6RBCBNA6DJ), Developer ID und Notarisierung laufen (AP8c).
4. **Welche Apps zuerst?** Vorschlag: `gallery`, dann JFPainter und `jfWord`; auf dem iPhone die Gallery, dann
   `Kritzel`.
5. **App Store** als späteres Ziel für iOS? Das ändert Sandbox, Plugins und die Prüfregeln.
