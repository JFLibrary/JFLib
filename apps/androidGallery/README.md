# JFLib Pocket Gallery für Android

Kleine native Test-App mit den vorhandenen JFLib-Widgets: Buttons mit Klickzähler,
Checkbox, Schalter, Slider, Fortschrittsanzeige, Akzentfarben, hellem/dunklem Design,
Unicode-Textfeld und einer Karte „Dateien & Zwischenablage“ (Öffnen, Speichern unter, Ordner
über den System-Picker, eine Notiz, die einen Neustart überlebt, ein Startzähler, Kopieren und
Einfügen über die System-Zwischenablage; [`files.rs`](files.rs)) sowie „Sicherer Speicher“
(ein Wert im Android Keystore bzw. im Browser-Speicher von `plat::secret`; [`secrets.rs`](secrets.rs))
und „System“ (Einstellungen des Systems live, eine Benachrichtigung, Bildschirm anlassen,
Lebenszyklus; [`system.rs`](system.rs)). Der Finger rollt die Seite 1:1 und sie rollt nach dem
Loslassen weiter; horizontal ziehen bewegt den Slider; langes Drücken ist die rechte Taste; Fenster
folgen dem Finger an der Titelleiste; Rollleisten gibt es nur mit einer Maus
([GUIDE §37](../../docs/GUIDE.md), [`lib/ui/touch.rs`](../../lib/ui/touch.rs)).

Hinter der Startseite (die Karte „07 Weitere Seiten“ am Ende, das Menü oben rechts; die Zurück-Taste
führt zurück) liegt der technische Umfang der großen Galerie [`apps/gallery`](../gallery/main.rs),
für den Finger angeordnet (eine Spalte, 44 DIP):

| Seite | Inhalt | Datei |
| --- | --- | --- |
| Schaltflächen | Schaltflächen, Werkzeugleiste, Checkboxen, Radio, Schalter, Segmente, Regler (auch senkrecht), Karte | [`pg_basic.rs`](pg_basic.rs) |
| Menüs & Auswahl | Menüleiste mit Untermenüs und zuletzt geöffneten Dateien, Auswahlliste, Kalender, Aufklapp-, Teil- und Befehlsknöpfe, Kontextmenü, Hinweise | [`pg_menus.rs`](pg_menus.rs) |
| Texteingabe | Textfelder, Kennwort, Zahlenfelder, mehrzeilig, Formular im Raster, Umbruch und Kürzung | [`pg_text.rs`](pg_text.rs) |
| Listen & Bäume | 200 Einträge virtualisiert, Zeilen zum Ziehen mit Griff, Baum mit Checkboxen, Zeichenfläche mit `canvas_damage` | [`pg_lists.rs`](pg_lists.rs) |
| Container | Tabs, Expander, Hinweisleisten, kurze Meldungen, waagerechtes Rollen, Rollleiste (nur mit der Maus), Regler mit `ui.touch_take` (nur mit dem Finger) | [`pg_boxes.rs`](pg_boxes.rs) |
| Werte & Farben | Dezimalregler, Eigenschaftszeilen, Winkel, Verschieben, Farbspuren, Farbrad, Farbwähler | [`pg_colors.rs`](pg_colors.rs) |
| Fenster & Dialoge | Werkzeugfenster, verschachtelte modale Dialogfenster, Seitendialog, Popups aus einem Fenster, Statusleiste | [`pg_windows.rs`](pg_windows.rs) |
| Randfälle | Bedienelemente in den Ecken: ihre Menüs, Listen und der Kalender bleiben auf dem Bildschirm | [`pg_edge.rs`](pg_edge.rs) |
| Bild & Leinwand | Bildansicht (Kacheln auf der GPU beim Verschieben und Zoomen), großes deckendes Bild (Textur) | [`pg_image.rs`](pg_image.rs) |
| Wasserwaage, Handylage, Kompass, GPS | die Sensoren und der Standort des Geräts (`plat::sensors`), unten | [`pg_sensors.rs`](pg_sensors.rs) |

Die App braucht `POST_NOTIFICATIONS` (gefragt bei der ersten Benachrichtigung), `WAKE_LOCK`
(Bildschirm anlassen) und `ACCESS_FINE_LOCATION` / `ACCESS_COARSE_LOCATION` (gefragt, wenn der
Schalter der GPS-Seite angeht), keinen Netzwerkzugang: Dokumente anderer Apps erreicht sie nur über
die Freigabe im Picker. Eine `PERMISSIONS`-Datei hat die Galerie nicht: sie zeigt alles.

## APK bauen

Vom Repository-Verzeichnis:

```powershell
rustup target add aarch64-linux-android
python RustLib/build_rs.py app androidGallery --target android --out build/android-work
```

Ergebnis: `RustLib/build/android-work/android/androidGallery-arm64-v8a-debug.apk`.
Die APK enthält echtes AArch64-Maschinenprogramm in `lib/arm64-v8a/libjfgui_android.so`.
Sie ist für **Android 8.0 / API 26 oder neuer mit ARM64-Unterstützung** gedacht. 32-Bit-ARM
ist nicht enthalten. Der Build richtet ELF-Segmente und unkomprimierte APK-Bibliotheken
auf 16 KiB aus und prüft die APK-Signatur sowie die ZIP-Ausrichtung.

Voraussetzungen: Rust, Python, JDK 17+, Android SDK Platform 36, Build-Tools 35+ und NDK
r29. `ANDROID_SDK_ROOT`/`ANDROID_HOME` und `ANDROID_NDK_HOME` können die automatisch
erkannten SDK-/NDK-Pfade überschreiben. Mit der neuen Android CLI lassen sich die
benötigten Pakete beispielsweise mit `android sdk install ndk/29.0.14206865
platforms/android-36 build-tools/36.0.0` installieren. Es werden weder Cargo-Abhängigkeiten
noch Gradle benötigt. `--release` optimiert den Rust-Code und signiert mit dem
Release-Schlüssel aus der Umgebung (`jfgui_ANDROID_KEYSTORE`, `jfgui_ANDROID_KEYSTORE_PASS`,
`jfgui_ANDROID_KEY_ALIAS`, ggf. `jfgui_ANDROID_KEY_PASS`; Ergebnis
`androidGallery-arm64-v8a-release.apk`). Fehlen sie, bricht der Build ab und nennt sie;
`jfgui_ANDROID_DEBUG_SIGN=1` nimmt für Testbuilds den lokalen Debug-Schlüssel (siehe
`docs/PACKAGING.md`, Abschnitt „Signing“). Debuggbar (für die `jfgui_*`-Extras der Selbsttests
und `run-as`) ist nur ein Bau mit dem Debug-Schlüssel; das Manifest setzt `android:debuggable`
nicht, `aapt2 --debug-mode` fügt es dort ein.

Installation, wenn gewünscht:

```powershell
adb -s DEVICE_SERIAL install -r RustLib/build/android-work/android/androidGallery-arm64-v8a-debug.apk
adb -s DEVICE_SERIAL shell am start -n org.jflib.gallery/.GalleryActivity
```

Für einen x86_64-Emulator:

```powershell
rustup target add x86_64-linux-android
python RustLib/build_rs.py app androidGallery --target android --android-abi x86_64 --out build/android-work
```

## Was bereits portiert ist

- `rt` verwendet unter Android Bionic für ausgerichtete Allokationen und Logcat für
  Diagnoseausgaben. Es gibt keine feste Annahme über die Speicher-Seitengröße.
- ARM64 verwendet die vorhandene portable Mathematik, für `rt::fx` die Befehle der CPU
  (`lib/rt/aarch64/fx.rs`) und für `lib/simd` NEON (`lib/simd/neon.rs`), Bit für Bit mit den Ergebnissen
  von SSE2.
- Der bestehende Host-Adapter in `lib/plat/web*.rs` wird für Android nativ kompiliert:
  Ereignisse, Fenster-Komposition und der besitzende UI-Laufzeitkern sind derselbe Code.
- `android/bridge.c` kopiert die geänderten Zeilen (schon R, G, B, A; bei einem einzelnen
  Fenster ohne Popup direkt aus dessen Pixeln, ohne Komposition) in ein Android-Bitmap. Die schmale Java-Hülle
  kümmert sich um Lebenszyklus, Insets, Touch, Hardwaretastatur und IME-Eingabe.
  Widgets, Layout, Schriften und Rendering kommen vollständig aus der Rust-Library.
- Seit 02.11.2026 zeigen Geräte mit Vulkan 1.1 die Bilder über eine Swapchain auf einem `SurfaceView` über
  der View, in der vollen Auflösung des Bildschirms; ohne Vulkan bleibt alles beim Folgenden, in der alten
  Auflösung, ohne Meldung ([GPU.md „Ausgabe unter Android“](../../docs/GPU.md)). Das Manifest verlangt kein Vulkan.
- Die Java-Hülle zeichnet nur geänderte Bitmaps. JNI sperrt und kopiert ausschließlich
  bei gemeldeten Änderungen; im Leerlauf plant die Library den nächsten Timer statt
  ständig GPU-Uploads auszulösen. Neue Eingaben wecken den Frame-Callback sofort.
- `GalleryInputConnection` spiegelt den fokussierten Rust-Editor als echtes Android-
  `Editable`. Composing-Text erscheint bereits vor `commitText`; Textauswahl, Löschen,
  UTF-16/UTF-8-Positionen und die tatsächlich akzeptierte Textlänge bleiben synchron.
- Der vorhandene Build-Einstieg unterstützt das explizite Ziel `--target android`.
  Weitere Apps müssen Android in `TARGETS` aufnehmen und ein Manifest/Ressourcen ergänzen.

## Dateien, Dokumente und Zwischenablage (seit 20.10.2026)

- **Interner Speicher**: `config://`, `data://`, `cache://`, `logs://` und `documents://` sind
  echte Dateien unter `filesDir/fs` bzw. `cacheDir` (`lib/plat/android_files.rs`) und
  überleben Neustarts. `write_file` schreibt atomar (Geschwisterdatei, fsync, rename),
  `/tmp` wird beim Start geleert. `GalleryActivity` übergibt die Ordner vor dem Start
  (`jfgui_ANDROID_FILES`, `jfgui_ANDROID_CACHE`).
- **Dateiauswahl**: `ui.filedlg` öffnet das Storage Access Framework (`FD_OPEN`, `FD_SAVE`,
  `FD_FOLDER`); das Ergebnis ist ein `content://`-Name, den alle Dateifunktionen über den
  `ContentResolver` lesen und schreiben, auch nach einem Neustart (dauerhafte Freigabe).
  Rust fragt Java synchron über `jfgui_host_call` → `GalleryHost.call` (JNI, eigener
  Antwortpuffer), Picker-Anfragen gehen über `jfgui_host_request` → `GalleryHost.request`,
  die Antwort kommt über `GalleryHost.nativeResult` zurück ([`../../android/GalleryHost.java`](../../android/GalleryHost.java)).
  Seit 22.10.2026 schreibt `content://` über ein Journal im Datenordner der App (Kopie,
  Schreiben an Ort und Stelle, Zurücklesen; ein unterbrochener Vorgang wird beim nächsten
  Start vollendet), Namen in gewählten Ordnern werden zwischengespeichert, und ein
  `ContentObserver` meldet Änderungen des Anbieters (`GalleryHost.nativeChanged`).
- **Zuletzt geöffnet**: Öffnen und Speichern kommen in die Liste von `ui.recent_add`; „Zuletzt
  öffnen“ liest die erste Datei wieder (Android über die dauerhafte Freigabe; im Browser die
  Datei des Nutzers über ihr Handle, nach dem Neuladen per `plat::web::reopen`).
- **Browser** (Chromium): Öffnen und Speichern zeigen die Picker des Systems (File System
  Access API); gespeichert wird in die gewählte Datei des Nutzers zurück. Firefox nimmt den
  eigenen Dialog über die virtuellen Dateien. Geprüft mit `tests/files_web.mjs`.
- **Zwischenablage**: Text und HTML über den `ClipboardManager`; Bilder als PNG über den
  Provider `GalleryFiles` (im Manifest, Authority `org.jflib.gallery.jfgui.files`).

## iOS (seit 09.11.2026)

Dieselbe App läuft auf dem iPhone und im Simulator ([APPLE.md, AP5](../../docs/APPLE.md)). Den Host
schreibt Rust selbst über die Objective-C-Laufzeit ([`lib/plat/apple_ios.rs`](../../lib/plat/apple_ios.rs)):
eine Szene mit Fenster und View, das Bild als Inhalt ihres Layers, Finger, Apple Pencil, Bildschirm- und
Hardware-Tastatur, sichere Bereiche, Drehen, Hintergrund. Der Rest ist der Host-Pfad von Android
(`lib/plat/web*.rs`, `HostRuntime` in `lib/ui/runtime.rs`). Zwischenablage über `UIPasteboard`, Öffnen,
Speichern unter und Ordner über `UIDocumentPickerViewController`, Rechtschreibung über `UITextChecker`,
der sichere Speicher im Schlüsselbund, Mitteilungen über `UNUserNotificationCenter`, die Sensoren-Seiten über
Core Motion und Core Location. Über der Bildschirmtastatur steht „Fertig“: das iPhone hat keine Taste, die sie
schließt.

Auf dem Mac, vom Repository-Verzeichnis:

```bash
python3.13 build_rs.py test androidGallery --target ios --sim
python3.13 build_rs.py app androidGallery --target ios
python3.13 tools/apple.py device build/ios/androidGallery.app
```

Der erste Befehl baut für den Simulator und führt `tests/*.uis` dort ohne Fenster aus; die beiden anderen bauen
für das iPhone, signieren, installieren und starten die App (das iPhone entsperrt, siehe APPLE.md, AP0).

## Die GPU prüfen (seit 02.11.2026)

```powershell
python apps/androidGallery/tests/android_gpu.py --serial S [--apk APK]
```

Prüft den Weg über die Swapchain (dargestellte Bilder zurückgelesen, der Bildschirm mit beiden Wegen verglichen,
Menüs, Tastatur, Drehen, weg und zurück, verlorenes Gerät, Werkzeugfenster, Leerlauf), die Seite „Bild & Leinwand“, den
Rückfall ohne Vulkan und einen Treiber, der das Programm beendet. Ohne brauchbare GPU `SKIP` für diese Teile. Auf einem Telefon mit einer
Galerie, die Daten hat, neben ihr: `jfgui_ANDROID_PACKAGE=org.jflib.gallery.g4c python -u build_rs.py app androidGallery --target android` und `--package org.jflib.gallery.g4c`.
Emulator: `-gpu host` (Vulkan 1.3); `-gpu swiftshader_indirect` zeigt den Rückfall. `apps/gputest/tests/android.py` führt `gputest` aus (`adb shell`).
Messen: `adb shell am instrument -w -r -e phase bench -e gpu 1 -e res full org.jflib.gallery/.GalleryGpuInstrumentation`
(`-e res cap`, `-e gpu 0`, `-e page images`, `-e landscape 1`).

**Die 3D-Ansicht** (seit 09.11.2026, G5e2; `pg_view.rs`, Seite „3D-Ansicht“): eine Szene von render3d zwischen den
Widgets (`ui.gpu_view`). Mit `jfgui_GPU_VIEWCHECK=1` prüft die Seite sich selbst (die Ansicht im Framebuffer gegen
dasselbe Bild offscreen und gegen den Strahlenwerfer von render3dtest, in Ruhe, unter einem Popup, nach einem verlorenen
Gerät) und schreibt Zeilen `viewcheck: ...` ins Log (Logcat, Tag `jfgui`; im Browser die Konsole), am Ende
`viewcheck: done: N checks, M failed; ...`. `android_gpu.py --phases view` liest sie, im Browser
`node apps/androidGallery/tests/view_web.mjs [build] [--modes=simd]` (`--bench=3`: die Messung). Mit
`jfgui_GPU_VIEWBENCH=300` misst die Seite stattdessen die Galerie von render3dtest in einer Ansicht von 700 px Höhe
(eine Zeile `viewcheck: bench ...`). Beide Variablen beginnen mit `jfgui_GPU_`, damit `?gpuenv=` im Browser sie setzt.

**Die 2D-Zeichnung** (seit 17.11.2026, G6e3; `pg_r2d.rs`, Seite „2D-Zeichnung“, nur Android): der Stadtplan von render2dtest
(40 000 Records) in einer Ansicht von render2d, ein Finger schiebt, zwei zoomen, „+“, „−“, „Ganz“. „Prüfen“ (oder
`jfgui_GPU_R2DCHECK=1`) zeichnet auf dem Gerät der Ansicht die 91 Bilder von `render2dtest --dump` gegen den CPU-Weg (die
Schranken des Tests `cpu`), prüft die Bytes des CPU-Wegs, die Zeichnung bei 1e7, Linien, Ringe und Strichenden bei 1e-6
Einheiten je Pixel und zwei Zeichnungen von ezdxf; Zeilen `r2dcheck: ...`, am Ende `r2dcheck: done: N checks, M failed`.
„Messen“ (oder `jfgui_GPU_R2DBENCH=1`) misst den Stadtplan von 1 Mio. Records mit und ohne Text (Zeilen `r2dbench: ...`).
`python apps/androidGallery/tests/android_r2d.py [--serial S] [--apk APK] [--package org.jflib.gallery.g4c] [--check] [--bench
--runs 3]` startet beides und liest das Log ([docs/RENDER2D.md](../../docs/RENDER2D.md#android)).

## Grenzen dieses Prototyps

Der Adapter bietet eine einzelne Android-Activity und darin die Library-Oberflächen.
Drucken, native Plugins, Hintergrundthreads, Papierkorb und `plat::fs` sind nicht
angeschlossen; nicht verfügbare Host-Anfragen enden mit `Unsupported`. `content://` schreibt
an Ort und Stelle (SAF kann kein Dokument durch Umbenennen ersetzen; das Journal vollendet
einen abgebrochenen Vorgang erst beim nächsten Start, andere Apps sehen währenddessen einen
Teil), und die Zwischenablage lässt sich nur lesen, solange die App den Fensterfokus hat
(direkt nach dem Picker kurz nicht).

Barrierefreiheit (seit 19.10.2026): `android/GalleryAccessibility.java` stellt jedes Widget
als virtuelle View eines `AccessibilityNodeProvider` dar (Klasse, Text, Zustände, Werte,
Auswahl, Rechteck), nimmt die Aktionen von TalkBack entgegen (Klick, Fokus, Wert, Text,
Auswahl, Explore-by-Touch) und sendet die Ereignisse; eingeschaltet wird der Spiegel mit dem
Accessibility-Schalter des Systems (`docs/GUIDE.md`, Abschnitt 19). Im Browser derselben App
liegt ein ARIA-Schattenbaum über dem Canvas (`web/a11y.js`). Die Abschnittstitel („01
Interaktion“ …) sind Überschriften (`ui.heading`, seit 22.10.2026): TalkBack und die
Überschriften-Navigation der Screenreader im Browser springen von Abschnitt zu Abschnitt.
Die IME-Anbindung unterstützt Composing-Text, Commit, Auswahl, umgebenden Text und
Korrekturen. Composing-Unterstreichungen, Android-Auswahlgriffe und weitergehende
Editor-/Tastaturvarianten sind noch nicht umgesetzt. Android zeichnet die Oberfläche
auf seinem UI-Thread; für große Apps sollte Rendering in einen eigenen Thread wechseln.

Diese APK belegt den ersten nativen Android-Port der Rust-Library. Sie bedeutet noch
keine vollständige Android-Unterstützung aller Desktop-Apps und Betriebssystemdienste.
Die eingefrorene x86-Assembler-Referenz in `legacy/` bleibt unverändert.

## Prüfungen

Die gleiche Galerie kann auf dem Desktop über die vorhandene Skriptsprache geprüft werden:

```powershell
python RustLib/build_rs.py app androidGallery --target win --out build/android-work
cd RustLib
build/android-work/win/androidGallery.exe --script apps/androidGallery/tests/basic.uis --size 390x1100 --theme light --anim off --verify-dirty
```

Das Skript prüft Klickzähler/Reset, Checkbox, deaktivierten Slider, Sliderwerte,
Farbauswahl, Theme-Wechsel, Texteingabe und die Sichtbarkeit des fokussierten Textfelds
bei verkleinerter Fensterhöhe. Zusätzlich muss die native APK auf Android
gestartet werden; ein erfolgreicher Desktop-Test ersetzt den Android-Laufzeittest nicht.

Der gemeinsame Host lässt sich außerdem als WASM-Modul prüfen:

```powershell
python RustLib/build_rs.py app androidGallery --target web --web-mode scalar --out build/android-work
cd RustLib
node apps/androidGallery/tests/host.mjs build/android-work
```

Am 12.10.2026 geprüft: ARM64-APK auf einem Samsung SM-A566B mit Android 16 / API 36
installiert und gestartet; Darstellung und Widget-Bedienung auf dem Gerät beobachtet.
Auf einem x86_64-Emulator mit Android 15 / API 35 wurden zusätzlich Touch, Scrollen,
Slider, Theme-Wechsel, Bildschirmtastatur, Texteingabe, Drehung und Rückkehr aus dem
Hintergrund geprüft, einschließlich einer Wischgeste direkt nach dem Kaltstart.
Desktop-Skripttest mit `--verify-dirty` und WASM-Host-Test bestanden. Die Build-Pipeline
prüft ELF-Architektur, 16-KiB-Ausrichtung und APK-Signatur. Ein Gerät mit 16-KiB-Seiten
und ältere Android-Versionen wurden nicht zur Laufzeit getestet.

## Barrierefreiheit prüfen

Android (Emulator oder Gerät, Debug-APK):

```powershell
adb -s DEVICE_SERIAL shell am instrument -w -r org.jflib.gallery/.GalleryA11yInstrumentation
```

Der Test verbindet sich über `UiAutomation` – die Client-Seite, die auch TalkBack benutzt –,
liest Klassen, Texte, Überschriften, Zustände, Wertebereiche, Rechtecke und Auswahl der
virtuellen Views, klickt, setzt Fortschritt, Text und Auswahl, verschiebt den
Accessibility-Fokus und prüft die Ereignisse sowie Explore-by-Touch. Am 19.10.2026 auf einem
x86_64-Emulator mit Android 15 / API 35: 30 Prüfungen bestanden; `GalleryInstrumentation` (78)
weiter grün. Am 22.10.2026 mit der Überschrift (`isHeading()`) 31 Prüfungen bestanden,
`GalleryInstrumentation` (78) weiter grün. TalkBack selbst war auf dem Image nicht installiert
und wurde nicht ausprobiert.

Browser (Playwright über `PLAYWRIGHT_MODULE` oder die Node-Modulsuche; Chromium aus
`CHROME_PATH`, sonst das installierte Chrome, sonst Playwrights Chromium, siehe
`tools/tests/playwright.mjs`; `--channel=msedge` nimmt stattdessen Edge):

```powershell
python RustLib/build_rs.py app androidGallery --target web
node RustLib/apps/androidGallery/tests/a11y_web.mjs RustLib/build
```

36 Prüfungen (seit 22.10.2026): Chromiums eigener Accessibility-Baum (DevTools-Protokoll,
auch die Abschnittstitel als Überschriften der Ebene 2), Klicks wie von einem Screenreader,
Slider, Tab-Fokus, Tippen, Auswahl, Ersetzung, Zeiger, `?a11y=0`.

## Dateien, Picker und Zwischenablage prüfen

Auf einem Emulator oder Gerät mit der Debug-APK (vom Repository-Verzeichnis):

```powershell
python apps/androidGallery/tests/android_files.py --serial emulator-5554 --apk build/android/androidGallery-x86_64-debug.apk
```

Das Skript legt `/sdcard/Documents/jfgui-test/hello.txt` an, löscht die App-Daten (und damit
alte Freigaben) und startet `GalleryFilesInstrumentation` zweimal mit einem `force-stop`
dazwischen. Phase 1 startet den Selbsttest der App (`jfgui_SELFTEST=phase1`): interner
Speicher (Schreiben, Ersetzen, Umbenennen, Ordner, Streams, `AtomicFile`, Sperren, `persist`),
Zwischenablage in beide Richtungen (Text, HTML, eigene RTF), dann drei Picker, die die
Instrumentation über UiAutomation wie ein Mensch bedient (Ordner `jfgui-test` wählen und
erlauben, `hello.txt` antippen, Speichern) mit Prüfungen im gewählten Ordner (Lesen,
Anlegen mit Unterordner, Ersetzen, Listen, Anzeigenamen, `AtomicFile`, Streams, Umbenennen
auch über eine vorhandene Datei, Verschieben, Löschen), zuletzt ein Bild in der
Zwischenablage, das die Instrumentation wie eine fremde App liest. Phase 2 (neuer Prozess)
prüft Dateien, Startzähler und Freigaben nach dem Neustart, gibt eine Freigabe zurück und
fügt mit Strg+V Systemtext in die Notiz ein bzw. kopiert ihn mit Strg+A, Strg+C zurück.

Am 20.10.2026 auf einem x86_64-Emulator mit Android 15 / API 35 (AVD aus dem vorhandenen
Image `system-images;android-35;default;x86_64`): Phase 1 76 Selbsttest- und 8
Instrumentation-Prüfungen, Phase 2 15 + 6, alle bestanden; `GalleryInstrumentation` (78) und
`GalleryA11yInstrumentation` (30) weiter grün. Auf dem Desktop prüft
`build/win/plattest.exe --test content` (55 Prüfungen) dieselbe Namenslogik gegen einen
SAF-Anbieter im Speicher, `tests/folder.uis` den Ordnermodus des eigenen Dialogs. Ein echtes
Gerät und Cloud-Anbieter wurden nicht geprüft.

Seit 22.10.2026 prüft Phase 1 zusätzlich das Überschreiben vorhandener Dokumente (dieselbe
Dokument-URI, keine Journal-Kopie übrig), den Namens-Cache (bekannte Namen ohne
Ordnerauflistung), eine gemeldete Änderung (die Instrumentation ruft `notifyChange` für den
gewählten Ordner, der Zähler des `ContentObserver` steigt) und einen nach sechs Bytes
unterbrochenen Schreibvorgang (Teil im Dokument, Kopie im Journal); Phase 2 findet ihn beim
ersten Zugriff auf `content://` vollendet. Das Skript sieht nach jeder Phase von außen nach
(`cat` des Dokuments, `run-as … ls` des Journal-Ordners). Am 22.10.2026 auf dem Emulator
(API 35): Phase 1 86 + 8, Phase 2 16 + 6, alle bestanden; `GalleryInstrumentation` (78) und
`GalleryA11yInstrumentation` (31) weiter grün; `plattest --test content` 79 Prüfungen (Cache,
Journal, Wiederherstellung, ein Anbieter, der Bytes verliert).

Im Browser (Chromium und Firefox, vom Repository-Verzeichnis):

```powershell
python build_rs.py app androidGallery --target web
node apps/androidGallery/tests/files_web.mjs build
```

Chromium: die Picker liefern Dateien des Origin Private File System (die echten lassen sich
nicht fernsteuern); Öffnen (Handle in IndexedDB, Pfad `/handles/ID/brief.txt`), Speichern
unter, Speichern über die geöffnete Datei (gleicher Pfad), ein fehlschlagender Schreibvorgang
(Datei unverändert), Neuladen (Datei schon gelesen; mit „prompt“: `reopen` erlaubt und
verweigert), abgebrochener Picker. Firefox: der eigene Dialog, keine Handle-Datenbank. Am
22.10.2026: 25 Prüfungen bestanden; `secrets_web`, `text_web`, `a11y_web` weiter grün.

## Sicherer Speicher prüfen (seit 21.10.2026)

Die Karte „05 Sicherer Speicher“ sichert den Inhalt ihres Feldes mit `plat::secret`
(Dienst `galerie`, Konto `demo`), leert das Feld und lädt oder löscht den Wert wieder. Auf
Android liegt er verschlüsselt mit einem Schlüssel des Android Keystore unter `no_backup`, im
Browser verschlüsselt mit einem nicht exportierbaren WebCrypto-Schlüssel in IndexedDB
(`docs/SECRETS.md`).

```powershell
python apps/androidGallery/tests/android_secrets.py --serial emulator-5554 --apk build/android/androidGallery-x86_64-debug.apk
python build_rs.py app androidGallery --target web
node apps/androidGallery/tests/secrets_web.mjs build
```

Das Android-Skript löscht die App-Daten und startet `GallerySecretsInstrumentation` zweimal
mit einem `force-stop` dazwischen. Phase 1 startet den Selbsttest der App
(`jfgui_SELFTEST=secrets1`: Setzen, Lesen, Überschreiben, Löschen, Namen, eine andere App-ID,
5000 / 40000 / 65536 Bytes) und prüft danach von außen den Schlüssel (AES, 256 Bit, GCM, nicht
exportierbar, ohne Nutzerauthentifizierung) und die drei verschlüsselten Dateien (kein Wert im
Klartext in irgendeiner Datei der App); eine Datei wird beschädigt. Der Shell-Nutzer darf den
Ordner nicht einmal auflisten. Phase 2 (neuer Prozess) prüft die Werte nach dem Neustart, die
abgewiesene beschädigte Datei und löscht alles. Der Browsertest bedient die Karte über den
ARIA-Schattenbaum in Chromium und Firefox (Sichern, Laden, Überschreiben, Neu laden, 5200
Bytes, Löschen), liest IndexedDB wie ein anderes Skript des Origins (nur Chiffretext, Schlüssel
nicht exportierbar) und prüft eine Seite ohne sicheren Kontext (kein Speicher, Knöpfe aus).

Am 21.10.2026 auf einem x86_64-Emulator mit Android 15 / API 35: Phase 1 33 Selbsttest- und
22 Instrumentation-Prüfungen, Phase 2 9 + 3, alle bestanden (Schlüssel dort nur in Software,
Sicherheitsstufe 0); `android_files.py`, `GalleryInstrumentation` (78) und
`GalleryA11yInstrumentation` (30) weiter grün. Browser: 56 Prüfungen in Chromium und Firefox,
28 in Chromium mit `--threads`; `a11y_web.mjs` (33) weiter grün.

## System prüfen (seit 01.11.2026)

Die Karte „06 System“ zeigt, was das System der App sagt (Design, Kontrast, Bewegung,
Textgröße, Akzent, die `UIC_SETTINGS` mit ihren Bits), schickt eine Benachrichtigung
(`ui.notify`; Klick: `UIC_NOTE`, weg: `UIC_NOTE_GONE`), hält mit „Bildschirm anlassen“
`plat::inhibit(INHIBIT_IDLE)` und zählt den Lebenszyklus (`UIC_ACTIVE`, `UIC_SUSPEND` 2 / 0).
„Design des Systems“ lässt das Design dem System folgen (sonst bleibt die Galerie hell).

```powershell
python apps/androidGallery/tests/android_system.py --serial SERIAL [--apk build/android/androidGallery-x86_64-debug.apk]
python build_rs.py app androidGallery --target web
node apps/androidGallery/tests/system_web.mjs build [--threads]
```

Das Android-Skript startet die Galerie mit `jfgui_SELFTEST=system` (die Karte oben, ihr Zustand
in `data://system-state.txt`, gelesen mit `run-as`), tippt ihre Knöpfe über `uiautomator dump`
an und ändert das System wie ein Nutzer: `cmd uimode night yes|no`, `font_scale 1.3`,
`animator_duration_scale 0`, `high_text_contrast_enabled 1`; Benachrichtigung abgelehnt und
erlaubt im Dialog des Systems, angetippt in der Leiste (die Galerie kommt nach vorn), weggewischt,
dauerhaft verweigert (`pm revoke`, `user-fixed`); `FLAG_KEEP_SCREEN_ON` (`dumpsys window`) und
der WakeLock (`dumpsys power`); `KEYCODE_HOME` und Neustart aus dem Launcher. Am Ende stellt es
jede geänderte Einstellung wieder her. Ohne `--apk` installiert es
`build/android/androidGallery-<ro.product.cpu.abi>-debug.apk`, falls vorhanden; es läuft so auch
auf einem Telefon (entsperrt). Der Browsertest emuliert die Media Queries in Chromium und Firefox,
klickt eine echte Notification an, prüft Erlaubnis erteilt / noch nicht gefragt / verweigert,
den Screen Wake Lock über einen versteckten Tab hinweg und `UIC_SUSPEND`.

Am 01.11.2026 auf einem x86_64-Emulator mit Android 15 / API 35: 37 Prüfungen bestanden
(das Wegwischen nimmt SystemUI im Emulator nicht immer als Geste an; dann meldet das Skript es
als nicht geprüft). Browser: 45 Prüfungen in Chromium, 41 in Firefox, mit `--threads` 86.

## Seiten, Sensoren und Standort prüfen (seit 01.11.2026)

**Wasserwaage**: flach eine runde Libelle, auf der Kante ein Rohr, grün innerhalb von 0,5°.
**Handylage**: Nicken, Rollen, Gieren und das Telefon gezeichnet, alle fünf Sensoren mit ihren
Werten. **Kompass**: die Richtung auf einer Skala, die sich dagegen dreht; ohne Magnetfeld relativ
zum Start, und das steht dann da. **GPS**: Breite, Länge, Genauigkeit, Höhe, Tempo, Richtung, Alter,
Quelle; keine Karte, kein Netzwerkzugriff der App. Eine Seite startet nur, was sie braucht, und
stoppt es beim Verlassen; im Hintergrund stoppt die Library alles (`UIC_SUSPEND`). Der Standort
startet erst mit dem Schalter, denn der darf fragen. API: [`docs/GUIDE.md`](../../docs/GUIDE.md) §36.

```powershell
# überall, ohne Hardware: Lesewerte aus dem Skript (sensor ..., location ...)
python build_rs.py test androidGallery
# Browser
python build_rs.py app androidGallery --target web
node apps/androidGallery/tests/sensors_web.mjs build --engines=chromium,firefox [--threads]
# Emulator oder Telefon
python build_rs.py app androidGallery --target android --android-abi x86_64
python apps/androidGallery/tests/android_sensors.py --serial SERIAL [--apk build/android/androidGallery-x86_64-debug.apk]
```

- `tests/pages.uis` geht mit dem Finger durch alle Seiten und ihre Widgets (mit Shots unter
  `build/shots/androidGallery/`), `tests/level.uis`, `attitude.uis`, `compass.uis`, `gps.uis` prüfen
  die Sensorseiten mit Lesewerten aus dem Skript: Rechnung, Zustände, was läuft und was nicht, den
  Hintergrund, Ablehnung, abgeschaltetes System.
- `tests/sensors_web.mjs`: `setGeolocation` und Berechtigung (auch entzogen und wieder erteilt),
  Chromiums virtuelle Sensoren über CDP, in beiden Browsern `DeviceMotionEvent` und
  `DeviceOrientationEvent` als Objekte, Safaris `requestPermission` als Stellvertreter.
- `tests/android_sensors.py` startet die Galerie mit `jfgui_SELFTEST=sensors` und `jfgui_PAGE=...`
  (ihr Zustand in `data://sensors-state.txt`), tippt wie ein Nutzer und bedient den echten Dialog
  des Systems. Auf dem Emulator setzt es Werte mit `adb emu sensor set` und `adb emu geo fix` und
  vergleicht; auf einem Telefon sagt es, was zu tun ist („Telefon flach und still auf den Tisch
  legen“), prüft auf Plausibilität (Schwerkraft etwa 9,8 m/s², Richtung 0 bis 360), wartet bis zu 60 s auf eine
  Position und meldet sonst „no fix (indoors?)“, ohne dass das ein Fehler wäre. Am Ende stellt es
  alles wieder her: beide Standortrechte samt Merkern, den Standortschalter des Systems, die
  Sensorwerte des Emulators. Das Telefon muss entsperrt sein.

Am 01.11.2026: auf einem x86_64-Emulator mit Android 15 / API 35 54 Prüfungen, Browser 104 Prüfungen
in Chromium und Firefox. Auf einem Samsung SM-A566B mit Android 16: `android_sensors.py` 48 Prüfungen,
`android_system.py` 37 Prüfungen. Das Telefon lag dabei still, und die Position kam vom Netz: Dass
Lage und Kompass einer Bewegung folgen und ein Fix vom GPS sind dort noch nicht geprüft (das Skript
meldet beides am Ende).

Offen: Die Zeilen der Menüleiste sind Desktop-hoch; iOS (das Vorzeichen seiner Beschleunigung, die
Geste für `requestPermission`) ist nicht auf einem Gerät gelaufen.

## Der Finger

Rollen, Weiterrollen, Tippen und was den Finger selbst nimmt, stehen in
[GUIDE §37](../../docs/GUIDE.md). Getestet mit:

```powershell
python build_rs.py app androidGallery --target win
python build_rs.py test androidGallery --target win        # tests/touch.uis, touch_rtl.uis, touch_phone.uis
node apps/androidGallery/tests/touch_web.mjs build --engines=chromium
python build_rs.py app androidGallery --target android --android-abi arm64-v8a
python apps/androidGallery/tests/android_touch.py --serial SERIAL
```

`tests/android_touch.py` arbeitet mit `input motionevent` und `input swipe` und liest die Lage aus
`uiautomator dump`; es ändert nur den Zustand der App (35 Prüfungen auf dem Emulator und auf dem
SM-A566B am 01.11.2026). Eine Debug-APK mit dem Extra `jfgui_PERF` (`am start ... --es jfgui_PERF 1`)
schreibt alle 120 geänderten Bilder die Zeiten von `nativeRender` ins Logcat (Tag `jfgui-perf`).

Gemessen auf dem SM-A566B (Android 16, 120 Hz, 768 x 1496 Bitmap-Pixel), 12 Züge mit `input swipe` je
500 ms auf der Startseite, ohne Spiegelung durch Android Studio; vorher ein Release-Bau, nachher ein
Entwicklungsbau (ein Release-Bau ist kaum schneller, die Zeit liegt in `gfx` und `text`):

| | vorher | nachher |
| --- | --- | --- |
| Bilder | 499 | 1274 |
| ruckelnd (`dumpsys gfxinfo`) | 58 % | 6 % |
| Bildzeit Median / 95 % | 24 / 36 ms | 11 / 14 ms |
| verpasste Vsyncs | 159 | 0 bis 1 |
| `nativeRender` Median / 95 % | 12 / 16 ms | 5,7 / 8 ms |
| Abstand der Bilder (Median) | 16,6 ms | 8,3 ms |

`nativeRender` nachher: etwa 1,9 ms bringen die Bilder durch den Speicher (`jfgui_present_us`), der
Rest ist Aufbau und Zeichnen, damals noch ohne SIMD. Die Seite „Werte & Farben“ mit ihren Verläufen
blieb bei 7 ms und verfehlte manchmal einen Vsync (23 % ruckelnd, 12 ms im Median).

Mit NEON (`lib/simd/neon.rs`, 03.11.2026) sind es 5,2 ms auf der Startseite und 6,3 ms auf „Werte &
Farben“ (17 % → 6 % ruckelnd), mit `fsqrt` und `fcvtns` in `rt::fx` rund 0,5 ms weniger; Tabellen, Profil
und was noch offen ist in
[ARM64.md](../../docs/ARM64.md) unter ARM6. `tests/android_perf.py` wiederholt diese Messung:

```powershell
python apps/androidGallery/tests/android_perf.py --serial SERIAL --apk BUILD.apk --page colors
```

## Langer Job, flüssige Oberfläche (seit 18.11.2026)

Seit AN1 ([`docs/ANDROID.md`](../../docs/ANDROID.md)) rechnet der Pool auf Android auf echten Threads. Mit
`jfgui_SELFTEST=job` ([`jobtest.rs`](jobtest.rs), ohne eigene Texte) läuft ein langer Job (240 Stücke zu 20 ms)
auf `plat::Job`, während ein Timer alle 16 ms ein Bild anfordert; der Fortschrittsbalken der Karte 01 folgt ihm.
Danach enden fünf kurze Jobs, während die Oberfläche ruht: Gemessen wird, wie schnell das Wecken ankommt.

```powershell
python apps/androidGallery/tests/android_job.py --serial SERIAL [--apk build/android/androidGallery-x86_64-debug.apk] [--gpu 0] [--rounds 3]
```

Am 18.11.2026 auf dem x86_64-Emulator (API 35, 4 Kerne), je drei Runden: während des Jobs 53–63 Bilder/s
(ohne Job 43–53), längste Lücke 63–82 ms (ohne Job 61–63 ms), Wecken nach Job-Ende 0–32 ms; im Bitmap-Weg
(`--gpu 0`) Lücken bis 140 ms. Auf dem SM-A566B (Android 16, 8 Kerne; ein Test-Build unter eigenem Paket,
`jfgui_ANDROID_PACKAGE=org.jflib.gallery.an1` und `--package`, weil die installierte Galerie einen anderen
Debug-Schlüssel hat): während des Jobs 80 Bilder/s, keine Lücke über 27 ms, Wecken 3–22 ms, auf beiden Wegen.
Vorher liefen die Stücke zwischen den Bildern auf dem UI-Thread.

## Regressionstest für Android-Eingabe und Leerlauf

Die Debug-APK enthält einen explizit startbaren Instrumentation-Test. Er startet die
Galerie und verändert ausschließlich ihren Testtext:

```powershell
adb -s DEVICE_SERIAL shell am instrument -w -r org.jflib.gallery/.GalleryInstrumentation
```

78 Prüfungen auf dem SM-A566B bestanden: sichtbare Komposition vor Commit, Ersetzung
und Abschluss ohne doppelte Zeichen, Umlaute, Emoji, Löschen nach Codepoints, Auswahl,
Korrektur eines Wortes, Batch-Edits, Textkapazität, veraltete Eingabesitzungen und
ausbleibende Bitmap-Updates bei unverändertem Inhalt. Der Test misst zusätzlich 60
Kompositionsänderungen einschließlich JNI, Rust-Layout und nativem Rasterisieren:
Median 0,84 ms, P95 1,75 ms, Maximum 9,45 ms. Das ist keine vollständige Messung vom
Fingerkontakt bis zur Ausgabe durch das Android-Display.

Ein Feld, das die App selbst zeichnet (`ui.richtext`, `ui.code_editor`, eine Leinwand mit
`ime_inline`), meldet dem Host keinen Text; die Bildschirmtastatur erreicht es über ihren
Vorschlagstext (als Preedit des Felds) und ihre Commits (als getippter Text). Das prüft ein
zweiter Test über eine echte `GalleryInputConnection` am Rich-Text-Feld am Ende der Seite
„Texteingabe“, den Text liest er aus dem Barrierefreiheitsbaum (10 Prüfungen auf dem Emulator,
docs/ANDROID.md AN5):

```powershell
adb -s DEVICE_SERIAL shell am instrument -w -r org.jflib.gallery/.GalleryOwnImeInstrumentation
```

Bei der Kontrolle des ruhenden Vordergrundprozesses sank die beobachtete CPU-Auslastung
von etwa 68 % auf 0–1 %. In 32 Sekunden ohne Eingabe wurden keine neuen UI-Frames
gezeichnet. Die sichtbare Eingabe wurde zusätzlich mit der Samsung-Tastatur geprüft.

## Darstellung messen (seit 22.10.2026)

```powershell
adb -s DEVICE_SERIAL shell am instrument -w -r [-e page NAME] org.jflib.gallery/.GalleryPresentInstrumentation
```

Misst auf der Startseite (oder der Seite `NAME` aus [`nav.rs`](nav.rs)) 30 ganze Bilder (`nativeRender` mit neuer Fläche: alles wird neu gezeigt, nichts neu
gerechnet) und 30 Bilder mit Zeigerbewegungen, prüft, dass die Bitmap nach Teilbildern einer
vollen Darstellung gleicht, und meldet einen Hash der Bitmap (gleich in jedem Build, der
dieselben Pixel zeigt). x86_64-Emulator (Android 15, 1080 × 2400, Dichte 420, Bitmap
823 × 1635): ein ganzes Bild 4,0–4,9 ms vorher, 0,8–1,5 ms mit RGBA-Fensterpixeln ohne
Komposition, gleicher Hash. Eine native Auflösung (ohne die Skala ≤ 2/density) kostete beim
Zeigen etwa 1,7 ms je ganzem Bild; die Grenze setzt jetzt das Rechnen der Bilder.
