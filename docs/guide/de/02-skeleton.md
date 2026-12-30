# 2. Grundgerüst

Dieses Kapitel zeigt, wie eine JFLib-App aufgebaut ist. Du legst ein Projekt an, siehst dir die kleinste
vollständige App an, baust sie und erfährst, welche Datei wohin gehört. Die hinteren Abschnitte behandeln Apps,
die Rusts Standardbibliothek (`std`) benutzen, und Apps innerhalb des Repositorys von JFLib.

| Du möchtest | Lies |
|---|---|
| eine neue App anfangen | [Eine App anlegen](#eine-app-anlegen) |
| den Code einer App verstehen | [Die kleinste vollständige App](#die-kleinste-vollständige-app) |
| sie bauen, starten und verpacken | [Bauen und starten](#bauen-und-starten) |
| Crates benutzen, die `std` brauchen | [Eine App mit std](#eine-app-mit-std) |
| winit, egui oder tokio dazunehmen | [Die Fensterschleife JFLib überlassen](#die-fensterschleife-jflib-überlassen) |
| eine App im Repository von JFLib schreiben | [Eine App in diesem Repository anlegen](#eine-app-in-diesem-repository-anlegen) |
| wissen, wozu eine Datei da ist | [Wo die Dateien einer App liegen](#wo-die-dateien-einer-app-liegen) |

## Eine App anlegen

Installiere einmal das Werkzeug `cargo jflib`. Danach legst du ein Projekt an, startest es und testest es:

```sh
cargo install cargo-jflib
cargo jflib new notes        # legt den Ordner notes/ an
cd notes
cargo run                    # öffnet das Fenster
cargo jflib test             # baut die App und führt tests/*.uis aus
cargo jflib watch            # Hot Reload während du schreibst
```

[Kapitel 30](30-inspector.md) erklärt Hot Reload. Das Projekt ist eine kleine App, die sofort läuft:

| Datei | Inhalt |
|---|---|
| `Cargo.toml` | die einzige Abhängigkeit `jflib` und die Profile, die JFLib braucht (`panic = "abort"`) |
| `build.rs` | das Build-Skript, es ruft `jflib_build::app()` auf |
| `src/` | die App. In ihrem Code steht `use jflib::{style, ui};`. |
| `tests/smoke.uis` | ein erstes Testskript |
| `.cargo/config.toml` | der Linker für Windows. Linux braucht hier keine Einstellungen. |

Die README der Crate `jflib` nennt jede Datei.

## Die kleinste vollständige App

Das ist die Vorlage `apps/template/main.rs`, hier ohne ihre Übersetzungen. Sie zeigt einen Text, der Klicks
zählt, eine Schaltfläche zum Zählen und eine zum Zurücksetzen:

```rust
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

use ui::*;

const ID_HELLO: u32 = 100;
const ID_RESET: u32 = 101;
const CMD_RESET: u32 = 1;

const DESC: AppDesc = AppDesc {
    title: "JFLib Template",
    flags: AF_RESIZABLE,
    w: 480,
    h: 320,
    min_w: 320,
    min_h: 240,
    ..AppDesc::NONE
};

#[derive(Default)]
struct Template {
    count: i32,
}

impl App for Template {
    // ein senkrechter Stapel: Titel, Text, zwei Schaltflächen
    fn frame(&mut self, ui: &mut Ui) {
        ui.box_begin(0, BOX_V | pad(24), 12);
        ui.text(TS_TITLE, "Hallo, JFLib!");
        ui.text(TS_BODY | TX_SECONDARY, &alloc::format!("Klicks: {}", self.count));
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        if ui.accent_button(ID_HELLO, "Klick mich") & EV_ACT != 0 {
            self.count += 1;
        }
        if ui.button(ID_RESET, "Zurücksetzen") & EV_ACT != 0 {
            ui.cmd_run(CMD_RESET, 0); // Befehle laufen nach dem Frame
        }
        ui.box_end();
        ui.box_end();
    }

    fn command(&mut self, _ui: &mut Ui, id: u32, _arg: u32) -> bool {
        if id != CMD_RESET {
            return false;
        }
        self.count = 0;
        true
    }
}

ui::main!(ui::launch(&DESC, Template::default(), &style::STYLE));
```

Jede App hat diese vier Teile:

1. `DESC` beschreibt das Fenster: Titel, Größe, Flags.
2. `Template` enthält deine Daten.
3. `impl App` enthält das Verhalten. `frame` beschreibt die Oberfläche, `command` führt Befehle aus.
   [Kapitel 3](03-model.md) erklärt beides.
4. `ui::main!` startet die App.

### Das Fenster beschreiben: `AppDesc`

Schreib ans Ende immer `..AppDesc::NONE`. Neue Felder behalten dann ihre Standardwerte. Alle Größen sind in DIP
angegeben, das sind Pixel bei einer Anzeigeskalierung von 100 %.

| Feld | Bedeutung |
|---|---|
| `title` | der Titel des Fensters |
| `flags` | die `AF_*`-Flags, siehe unten |
| `w`, `h` | die Größe beim Start, ohne den Rahmen |
| `min_w`, `min_h` | die kleinste Größe, ohne den Rahmen |
| `accent` | eine Akzentfarbe `0xRRGGBB`. Bei 0 gilt die des Styles. |
| `cmds` | die Befehlstabelle, siehe [Kapitel 6](06-commands-and-menus.md) |
| `menubar` | die Menüleiste, siehe [Kapitel 6](06-commands-and-menus.md) |

| Flag | Bedeutung |
|---|---|
| `AF_RESIZABLE` | das Fenster lässt sich in der Größe ändern |
| `AF_CUSTOM_TITLEBAR` | die App zeichnet ihre Titelleiste selbst, siehe [Kapitel 7](07-dialogs-and-windows.md) |
| `AF_DARK` | immer dunkel |
| `AF_LIGHT` | immer hell |
| `AF_SINGLE_INSTANCE` | ein Fenster je Benutzer: Spätere Starts übergeben ihm ihre Kommandozeile |
| `AF_SAVE_STATE` | merkt sich, wo Haupt- und Werkzeugfenster lagen |
| `AF_LOG_FILE` | schreibt das Log auch in eine Datei, `logs://APP.log` |
| `AF_GPU_3D` | die App zeigt 3D-Ansichten (`ui.gpu_view`) |

### Die App starten: `ui::launch` und `ui::main!`

`ui::launch(desc, app, style)` übernimmt die App als Eigentümer.

| Wo sie läuft | Was es tut |
|---|---|
| Nativ | Es liest die Kommandozeile. Dann öffnet es ein Fenster oder läuft ohne eines (`--shot`, `--script`). |
| Browser | Es behält die App in der gemeinsamen Worker-Laufzeit. |

`style::STYLE` ist die Style-Crate, die der Build als `style` gelinkt hat, siehe
[Kapitel 11](11-styles-and-fonts.md). Das ältere `ui::run` bleibt für native Apps, die ihr App-Objekt nur
ausleihen, statt es zu übergeben.

`ui::main!` definiert das Symbol `jfgui_main`, das der Einstiegspunkt der Plattform aufruft. Unsafe daran sind
dieses Symbol und mit std das `fn main`. Beides stammt aus dem Makro, und der Lint `unsafe_code` schaut nicht in
Makros fremder Crates. Deshalb darf deine Crate sogar `#![forbid(unsafe_code)]` enthalten, und das Makro braucht
kein `allow`.

## Bauen und starten

Eine eigene App baust du mit Cargo:

```sh
cargo run                                        # bauen und starten (Windows, Linux, macOS)
cargo build --release                            # opt-level 2 + LTO, das Profil der Cargo.toml
JFLIB_STYLE=kde cargo run                        # mit einem anderen Style
cargo jflib watch                                # Hot Reload
cargo jflib web --serve                          # der Browser: Skalar, SIMD, Threads
cargo jflib android --install                    # ein APK auf einem Smartphone oder im Emulator
cargo jflib package --formats all                # Setup, MSIX, .deb, AppImage, RPM, Flatpak
```

[PACKAGING.md](../../PACKAGING.md) beschreibt die Pakete.

### In diesem Repository

```sh
python build_rs.py app NAME                    # build/win/NAME.exe und build/linux/NAME
python build_rs.py app NAME --target win       # nur ein Ziel
python build_rs.py run NAME -- --shot out.png  # bauen und starten (Linux: --target linux, über WSL)
python build_rs.py watch NAME                  # Hot Reload: beim Speichern bauen, in der Sitzung neu starten
python build_rs.py app NAME --style kde --out build/kde
python build_rs.py app NAME --release          # opt-level 2 + LTO
python build_rs.py app NAME --profile size     # kleinere Release-Variante (Pakete)
```

Entwicklungs-Builds sind inkrementell. Nimm `--out build/<name>`, wenn mehrere Agenten gleichzeitig bauen.

### Was Manifest und Build-Skript tun

| Datei | Aufgabe |
|---|---|
| `Cargo.toml` | nennt die Crates der Bibliothek, die der Quelltext benutzt (`ui`, `gfx`, `text`, `plat` und andere), und den Style der App als `style` |
| `build.rs` | `jflib_build::app()` reicht `PERMISSIONS`, `PACKAGE`, `assets/` und `res/app.ico` an das Programm weiter |

`build_rs.py new` schreibt die `Cargo.toml`. `build_rs.py check` meldet, wenn darin eine Crate fehlt.

## Eine App mit std

JFLib selbst ist `no_std` und bringt alles, was eine App braucht, aus einer Hand: Fenster und Bedienelemente,
Dateien, das Netzwerk, Threads und asynchrone Aufgaben, Bilder, Dokumente, Ton. Schreib auch deine App `no_std`,
wo es geht. Sieh in [API.md](../../API.md) nach, bevor du eine Crate hinzufügst.

Brauchst du doch eine Crate, die `std` benutzt, dann schalte das Feature `std` von `jflib` ein. Danach lässt sich
jede `std`-Crate linken:

```sh
cargo jflib new --std notes  # dieselbe Vorlage mit std
```

```toml
[dependencies]
jflib = { features = ["std"], version = "0.3" }
```

Das Programm hat dann Einstiegspunkt, Panic-Handler und Allokator von std statt die von JFLib. Eine Panic endet
weiterhin mit dem Absturzbericht von JFLib (`rt::panic_hook`).

### Was sich im Projekt ändert

| Datei | Mit std |
|---|---|
| `src/lib.rs` | kein `#![no_std]` und kein `extern crate alloc`. `ui::main!` bleibt. |
| `src/main.rs` | `extern crate notes; fn main() { jflib::plat::std_start() }` |
| `.cargo/config.toml` | nur `+crt-static` für Windows, damit das Programm keine `VCRUNTIME140.dll` braucht. std linkt mit dem Linker des Systems. |
| `PERMISSIONS` | entfällt. In einem Programm mit std gilt die Datei nur für JFLibs eigene Aufrufe, und der Build warnt davor. |

Eine App in einer einzigen Datei braucht kein eigenes `fn main`: `ui::main!` schreibt es. Lass dort
`#![no_main]` weg.

### Für welches System du wie baust

| Ziel | Mit std |
|---|---|
| Windows | `cargo build`. Nötig sind die Visual Studio Build Tools, wie immer bei Rusts msvc-Toolchain. |
| Linux | `cargo build` unter Linux, über cc gegen glibc. Nicht von Windows aus und nicht mit musl. |
| macOS | `cargo build` auf einem Mac. `cargo jflib mac` macht daraus `NAME.app`. |
| iOS | `cargo build --target aarch64-apple-ios` auf einem Mac, für den Simulator `aarch64-apple-ios-sim`. `cargo jflib` baut noch keine iOS-App. |
| Browser | `cargo jflib web`, in den Modi Skalar und SIMD. Einen Modus mit Threads gibt es nicht, weil rustup kein std mit Atomics liefert. |
| Android | `cargo jflib android` |

Auf zwei Zielen kann std nicht alles:

* **Browser:** std hat dort keine Uhr, keine Dateien, keine Threads und kein Netzwerk. Solche Aufrufe enden mit
  einer Panic oder einem Fehler. JFLibs eigene Funktionen gehen: `plat::time_us`, `ui.spawn`, `plat::read_file`.
* **Android:** `std::fs` braucht echte Pfade, also den Ordner der App. JFLibs Pfade `/tmp` und `/documents` sind
  Namen, die nur `plat` auflöst.

`cargo jflib package` erstellt die Pakete einer std-App nur auf dem System, für das sie gedacht sind:

| System | Formate |
|---|---|
| Windows | `setup`, `msix` |
| Linux | `deb`, `appimage`, `rpm`, `flatpak` |
| Mac | `dmg`. `cargo jflib mac` baut dort `NAME.app`, siehe [APPLE.md](../../APPLE.md). |

### Eine Panic überleben: das Feature `unwind`

Normalerweise beendet eine Panic das Programm: Die Laufzeit von JFLib braucht `panic = "abort"`, auch mit std.
Manche Apps müssen aber eine Panic im eigenen Code überleben. Ein Beispiel ist ein Webbrowser, der jede Seite
in einem eigenen Thread ausführt und deren Panic abfängt. Schalte dafür das Feature `unwind` ein, es schließt
`std` ein. In beiden Profilen steht dann `panic = "unwind"`:

```toml
[dependencies]
jflib = { features = ["unwind"], version = "0.3" }

[profile.dev]
panic = "unwind"      # die übrigen Zeilen wie in der Vorlage

[profile.release]
panic = "unwind"
```

Jetzt fängt `std::panic::catch_unwind` eine Panic ab, und das Programm läuft weiter. JFLib gibt dazu nichts aus.
`rt::panic_take()` liefert dir ihren Text mit Datei und Zeile, so wie ihn der Absturzbericht zeigen würde. Die
Payload der Panic enthält nur die Meldung.

```rust
if std::panic::catch_unwind(|| draw_page(url)).is_err() {
    let text = rt::panic_take(); // "panicked at src/page.rs:12:5:\nindex out of bounds: ..."
}
```

> **Hinweis:** Unter Windows steht die Datei mit Backslashes da (`"panicked at src\\page.rs:12:5:\n..."`), weil Cargo
> den Pfad so an rustc gibt. Vergleiche die Datei mit beiden Trennzeichen oder nur ihren Namen.

> **Achtung:** Fang Panics um deinen eigenen Code herum ab, nicht um Aufrufe von `ui`. Was eine Panic im Zustand
> der Oberfläche halb fertig zurücklässt, wird nicht repariert.

### Was nach einer Panic passiert

| Panic | Ergebnis mit `unwind` |
|---|---|
| die App fängt sie ab, egal in welchem Thread | Das Programm läuft weiter. Das gilt für einen `std::thread`, einen Thread von `plat::thread_spawn` und den UI-Thread in `App::frame`. |
| sie verlässt den Start des Programms | Das Programm endet. Dazu zählen `App::frame`, `command` und die Aufgaben von `ui.spawn`. |
| sie verlässt einen Thread von JFLib | Das Programm endet. Dazu zählen `plat::thread_spawn`, die Jobs von `plat::task::spawn_blocking` und der Ton. |
| sie erreicht einen Callback des Systems | Das Programm endet. Eine Fensterprozedur ist so ein Callback. |
| sie verlässt einen Thread von `std::thread::spawn` | Der Thread endet still. `join()` gibt wie bei std die Payload zurück, aber die Zeile von std auf stderr fehlt. |
| irgendwo im Browser | Das Programm endet. Das std von rustup für `wasm32` ist mit `panic = "abort"` gebaut. |

„Das Programm endet“ heißt: JFLibs Absturzbericht auf stderr, der Crash-Hook, Exit-Code 3. Der Code von JFLib ist
nicht darauf ausgelegt, nach einer Panic weiterzulaufen. `rt::abort_on_unwind(f)` tut dasselbe für einen eigenen
Einstiegspunkt. Die Locks von `plat::sync` gibt eine abgefangene Panic frei, sie sind danach nicht vergiftet
(poisoned).

### Unit-Tests in einer App mit std

Ein Testprogramm hat das `main` von Rusts Test-Harness. Der Start eines std-Programms in JFLib verlangt trotzdem
das Symbol `jfgui_main`. Was du tun musst, hängt von der Crate ab:

| Crate | So testest du sie |
|---|---|
| die Crate der App selbst, mit `ui::main!` in `src/lib.rs` | `cargo test --lib`. `ui::main!` definiert das Symbol bereits. |
| eine Crate ohne `main!`, etwa deine eigene Style-Crate | Füge die Zeile unten in ihre `lib.rs` ein, dann `cargo test`. Ohne sie scheitert das Linken an einem fehlenden `jfgui_main`. |

```rust
#[cfg(test)] ui::test_main!();
```

Das Makro definiert einen Platzhalter, der nie aufgerufen wird. Eine Crate ohne `ui` schreibt `rt::test_main!()`.
Setz es nicht neben ein `main!`: `jfgui_main` wäre dann doppelt definiert. Beide Arten von Crates dürfen
`#![forbid(unsafe_code)]` behalten, wie die Styles der Bibliothek: Die Unsafe-Attribute stammen aus den Makros.

**Warum nur `--lib`?** Cargo baut Tests mit Unwinding, egal was in den Profilen steht. Die Panic-Prüfung von `main!`
lässt den Test-Build aus, und der Platzhalter hat keine solche Prüfung. Ein einfaches `cargo test` baut aber auch die
Bibliothek selbst, mit Unwinding und ohne `cfg(test)`, für die Doc-Tests und die Tests des Programms. Das lehnt die
Prüfung ab, außer das Feature `unwind` ist an.

## Die Fensterschleife JFLib überlassen

`ui::launch` ist alles in einem. Ihm gehören der Haupt-Thread und seine Ereignisschleife. Du setzt also nicht eine
Fenster-Crate, eine Ereignisschleife und eine UI-Crate zusammen, wie es Apps mit egui, eframe und den Crates darum
herum tun. Aus Gewohnheit ist schnell eine weitere Schleife eingebaut. Lass das bitte:

| Nicht hinzufügen | Warum | Stattdessen |
|---|---|---|
| Fenster- und UI-Crates: winit, tao, SDL, eframe, egui, iced | Eine zweite Ereignisschleife kommt der von JFLib im Haupt-Thread in die Quere. Ihre Fenster bekommen weder Eingaben noch Styles noch Tests von JFLib. | die Fenster von JFLib |
| eine Async-Laufzeit im UI-Thread: tokio, async-std, smol | `block_on` friert das Fenster ein. | `ui.spawn` führt `async`-Blöcke aus |

Manche Crates brauchen tokio oder starten eigene Threads:

* Eine Crate, die tokio braucht, bekommt eine Laufzeit in einem eigenen Thread.
* Eine Crate mit eigenen Threads ruft dich dort zurück. Fass `Ui` in diesen Threads nie an.
* In beiden Fällen kommt das Ergebnis über einen Channel und `plat::wake()` zum UI-Thread.

[Kapitel 9](09-threads.md) erklärt Threads und asynchrone Aufgaben.

## Eine App in diesem Repository anlegen

`build_rs.py new` schreibt einen vollständigen App-Ordner. Er lässt sich sofort bauen und besteht seinen Test:

```sh
python build_rs.py new notes --title "Notizen"           # eine App mit Fenster (der Standard)
python build_rs.py new mytool --kind tool --style kde    # Fenster + Kommandozeilenprogramm + gemeinsame Crate
python build_rs.py new report --kind console             # ein Konsolenprogramm (rt::main!)
python build_rs.py new syncd --kind service              # ein Hintergrunddienst (plat::service)
python build_rs.py test notes                            # bauen und tests/*.uis ausführen (Windows und Linux)
python build_rs.py run notes
```

Der Name beginnt mit einem Buchstaben, danach folgen Buchstaben, Ziffern, `_` oder `-`. Abgelehnt werden Namen
vorhandener Apps, auch in anderer Groß- und Kleinschreibung, außerdem Namen von Bibliotheks-Crates und
Schlüsselwörter von Rust.

| Option | Bedeutung |
|---|---|
| `--kind KIND` | was entstehen soll, siehe nächste Tabelle |
| `--title TEXT` | der Titel des Fensters und der Anzeigename des Pakets |
| `--style NAME` | der Style, für `window` und `tool` |

### Die vier Arten

| Art | Einstiegspunkt | Was du bekommst |
|---|---|---|
| `window` | `ui::main!` | Eine Befehlstabelle mit Menüleiste und Tastenkürzeln, ein Zähler, ein Info-Dialog und eine Statusleiste mit den Versionen von App und Bibliothek. `TARGETS` ist win linux web. |
| `console` | `rt::main!` | Argumente, `--help`, `--version` und `--check`, die Selbstprüfung, die der Test ausführt. |
| `tool` | beide | Ein Fenster, das Zeilen, Wörter und Zeichen zählt, und ein Kommandozeilenprogramm, das dasselbe mit Dateien tut. |
| `service` | `rt::main!` | Eine Arbeitsschleife, die eine Stopp-Anforderung beendet, die Befehle von `plat::service` und `--once` für den Test. |

Die Hauptquelle ist immer `src/main.rs`. Zwei Arten haben mehr:

* Ein `tool` hat sein Kommandozeilenprogramm in `cli/main.rs`, eingetragen in `BINS` als `NAME-cli`. Der gemeinsame
  Code liegt in `crates/<name>_core/lib.rs`, siehe
  [Kapitel 16](16-several-programs.md).
* Ein `service` versteht `service install / uninstall / start / stop / status`.

### Was jede Art außerdem bekommt

| Datei | Inhalt |
|---|---|
| `PERMISSIONS` | die Regeln, die das Gerüst braucht. Auskommentierte Zeilen nennen die übrigen. |
| `PACKAGE` | `version=0.1.0`, eine `app_id` und die `homepage` aus dem Git-Remote |
| `STYLE` | der Style, nur bei window und tool |
| `TARGETS` | die Systeme, für die gebaut wird |
| `tests/smoke.uis`, `README.md` | ein erster Test und eine Beschreibung |

### Eine Bibliotheks-Crate anlegen

```sh
python build_rs.py new --lib NAME --deps rt,plat
```

Das legt `lib/NAME/src/lib.rs` an. Außerdem trägt es die Crate in die `Cargo.toml` des Hauptordners, in die Fassade
`lib/jflib` und in `tools/gendoc.py` ein und erzeugt [API.md](../../API.md) neu.

`apps/scaffoldtest` ist die Ausgabe des Generators für `tool`. Die Testsuite baut und testet sie, damit die Gerüste
baubar bleiben.

## Wo die Dateien einer App liegen

In diesem Repository ist eine App der Ordner `apps/NAME`:

| Pfad | Inhalt |
|---|---|
| `src/main.rs` | die Wurzel einer neuen App. Lege App, Oberfläche und Abläufe in getrennte Module. Ältere Apps haben eine flache `main.rs`, das geht weiterhin. |
| `tests/*.uis` | Testskripte, siehe [Kapitel 12](12-testing.md) |
| `res/app.ico` | das Icon der exe |
| `res/app_{48,128,256}.png` | die Icons für Linux (`tools/mkicon.py`) |
| `PACKAGE` | Angaben für die Pakete ([PACKAGING.md](../../PACKAGING.md)) und die Version der App |
| `PERMISSIONS` | was die App darf ([PERMISSIONS.md](../../PERMISSIONS.md)) |
| `assets/` | Dateien, die als `app://` eingebaut werden ([VFS.md](../../VFS.md)) |
| `STYLE` | ein Wort: der Style der App. Standard ist `winui`. |
| `TARGETS` | die unterstützten Systeme, zum Beispiel `win linux web` |
| `BINS` | weitere Programme, siehe [Kapitel 16](16-several-programs.md) |
| `GLIBC` | unter Linux linkt dieses Programm gegen glibc, auch ohne `ui` |
| `STATIC` | unter Linux bleibt dieses Programm statisch, obwohl es `ui` benutzt |
| `parity.txt` | Einstellungen für den Vergleich mit der Referenz, nur bei Apps, die es auch in `legacy/` gibt |

* **Ohne `TARGETS`** wird eine App mit `ui::launch` für Windows, Linux und das Web gebaut. Ein
  Kommandozeilenprogramm wird für Windows und Linux gebaut.
* **`GLIBC`** ist für ein Programm, das die GPU ohne `ui` benutzt, etwa `gputest`. Jeder GPU-Treiber unter Linux ist
  eine glibc-Bibliothek ([GPU.md](../../GPU.md), „Linux“). Ein Programm mit `ui` linkt ohnehin so.
* **`STATIC`** bedeutet: keine GPU, nur Shared Memory. `plattest` und `linuxtest` benutzen das. Die Option `--static`
  tut dasselbe für einen einzelnen Lauf, für Systeme ohne glibc wie Alpine.

### In einer eigenen App

`PERMISSIONS`, `PACKAGE`, `assets/`, `res/` und `tests/` liegen neben der `Cargo.toml`. Die übrigen Dateien gibt es
nur in diesem Repository. Das nimmst du stattdessen:

| Statt | Nimm |
|---|---|
| `STYLE` | die Umgebungsvariable `JFLIB_STYLE`, ohne sie gilt `winui` |
| `BINS` | `[[bin]]` in der `Cargo.toml` |
| `GLIBC`, `STATIC` | `.cargo/config.toml` legt fest, ob ein Linux-Programm gegen glibc linkt oder eine einzige statische Datei ist |

### Regeln für den Quellordner

* Build, Suche nach Abhängigkeiten, Hashes, Lint und die Werkzeuge für IDE und API benutzen alle dieselbe Startdatei.
* Zwei konkurrierende Wurzeln sind ein Fehler: `main.rs` und `src/main.rs` zugleich, ebenso bei `lib.rs`.
* Material zum Nachschlagen unter `context` oder `books` gilt nie als Quelltext einer App.
* Neue wiederverwendbare Crates benutzen `src/lib.rs`. Vorhandene Apps, Bibliotheken und Styles musst du nicht umstellen.

## Die Version auslesen

```rust
let app = rt::app_version!();  // die Version der App
let lib = ui::VERSION;         // die Version der Bibliothek
```

Die Version der App steht in der Zeile `version=` in `PACKAGE`. Mehr zu beiden steht in
[VERSIONING.md](../../VERSIONING.md).

## Unterschiede zwischen den Plattformen

Du brauchst keinen Code für einzelne Plattformen. Aus demselben Quelltext entstehen eine Windows-exe und ein
Linux-ELF. Ruf nur `ui`, `gfx`, `img_core`, `text`, `fx` und die neutralen Helfer von `plat` für Dateien, Uhr und
Threads auf.

### Linux

* Ein Kommandozeilenprogramm ist statisch.
* Ein Programm mit Oberfläche linkt gegen glibc und gegen nichts sonst, weil die GPU-Treiber glibc-Bibliotheken sind.
  Ohne GPU zeichnet es trotzdem. `--static` macht es statisch, für Systeme ohne glibc.
* Die Bibliothek wählt beim Start, worüber sie anzeigt: Wayland, wenn `WAYLAND_DISPLAY` gesetzt ist, sonst X11 über
  `DISPLAY`. `jfgui_BACKEND=x11` oder `jfgui_BACKEND=wayland` erzwingt eines davon.

### Die Titelleiste

Von der Plattform hängt nur eine Entscheidung ab: `AF_CUSTOM_TITLEBAR`. Ohne dieses Flag hat ein Fenster den Rahmen
des Systems. Manche Wayland-Compositoren zeichnen Apps keinen Rahmen, etwa mutter von GNOME und WSLg. Dort zeichnet
die Bibliothek selbst eine Titelleiste. Sie folgt wie GTK den Einstellungen von GNOME, siehe
[Kapitel 7](07-dialogs-and-windows.md), „Titelleiste“.

`jfgui_CSD=1` erzwingt diese Titelleiste. Unter Linux fordert die Bibliothek dann keinen Systemrahmen an: Bei X11
fehlt der Rahmen des Fenstermanagers, bei Wayland läuft xdg-decoration im client-seitigen Modus.

### Browser und Agenten

`--target web` baut dieselbe Oberfläche nach `build/web/NAME/`. Manche Dienste hängen vom Host ab. Frag sie mit
`plat::capabilities()` ab: Es meldet, was dieses System kann, zum Beispiel keine nativen Plugins auf macOS und iOS
und kein Drucken auf iOS und im Browser. Benutze asynchrone Web-Anfragen.

> **Achtung:** Melde einen Schreibvorgang ins VFS (das virtuelle Dateisystem) nie als dauerhaft gespeichert, bevor
> seine Fertigmeldung da ist.

Die [Anleitung für Agenten und Browser](../../AGENT_WEB.md) erklärt, wie Agenten eine App steuern: das optionale `--agent`,
JSON und MCP ohne Fenster, `App::actions` und die Prüfung der Fähigkeiten.
