# Crates-Plan: JFLib für crates.io

Stand 2026-11-06. CR0 bis CR2 sind umgesetzt, das Ziel „lokal kompatibel“ ist erreicht. CR3 ist umgesetzt:
`build_rs.py` baut nur noch über Cargo. CR4 ist umgesetzt: `cargo jflib` kann `new`, `test`, `watch`, `web`,
`android` und `package` mit allen sechs Formaten, dem Signieren, apt-Repository und Update-Kanal; `plugin` ist
gestrichen. CR5 ist umgesetzt: was die Crates versprechen, steht in `docs/VERSIONING.md`, die Anleitung zeigt
den Crate-Weg zuerst. Neu eingeschoben ist CR6, Apps mit `std` (geplant am 2026-11-07); danach CR7, die
Veröffentlichung. Die Ergebnisse unter „Was schon geprüft ist“
stammen aus einer Kopie der Quellen außerhalb des Repos, die Größen der Stufen sind geschätzt.

## Ziel

Ein fremdes Projekt trägt eine einzige Abhängigkeit ein, baut eine JFLib-App und startet sie, ohne dieses Repo
und ohne Python:

```toml
[dependencies]
jflib = "0.1"
```

Der erste Schritt ist **lokal kompatibel**, noch ohne Upload. Dieser Schritt ist mit [CR2](#cr2-fremde-projekte)
erreicht. Das Hochladen ist eine eigene Stufe ([CR7](#cr7-auszug-und-veröffentlichung)) und braucht eine eigene
Zusage, weil es sich nicht zurücknehmen lässt.

Nicht Teil dieses Plans: der Stil `jfoffice`, macOS und iOS. (Bis 2026-11-07 stand hier auch „ein Umbau der eigenen
Runtime, ein Betrieb mit `std`“; das war nie die Entscheidung des Nutzers, siehe [CR6](#cr6-apps-mit-std).)

## Entscheidungen

| Thema | Entscheidung |
| --- | --- |
| Kompilieren | Cargo |
| Alles andere | ein Werkzeug über Cargo: zuerst `build_rs.py`, für Crate-Nutzer später `cargo jflib` in Rust |
| Runtime | die Bibliothek bleibt `no_std`; eine App darf `std` nutzen und `std`-Crates einbinden ([CR6](#cr6-apps-mit-std)), empfohlen bleibt `no_std` |
| Einstieg | nur `jflib`, keine Features; alles wird immer mitgeladen, soweit es auf dem Ziel kompiliert |
| Namen | Präfix `jflib-`, im Code weiter `rt::`, `ui::` über `[lib] name` |
| Ordner | kein `crates/`, `lib/` und `styles/` bleiben |
| Inhalt | alles aus `lib/` außer `script` und `plugin`; `modrt` und `modplat` als eigene Crates |
| Stile | `winui`, `classic`, `kde`, `macos`, `netlab` (seit 2026-11-10, Entscheidung des Nutzers: „der wichtigste Style“; die Fassade zeigt ihn ab dem nächsten Release); `jfoffice` und `backupcraft` bleiben draußen |
| JFScript | seit 2026-11-09 eigene Repo [JFLibrary/JFScript](https://github.com/JFLibrary/JFScript), Crate `jfscript`, nicht auf crates.io (Git-Abhängigkeit) |
| Apps | bleiben bis zum Crate-Release im Repo, immer mit `publish = false` |
| Version | eine für alle Crates, sie steht in der `Cargo.toml` im Wurzelordner; untereinander exakt (`=0.1.0`), weil nur der Weg über `jflib` versprochen ist |
| Offene Worktrees | bleiben lokal und passen sich später an |

## Zielbild

```text
Cargo.toml                          Workspace: Version, Profile, Lints
Cargo.lock
lib/<crate>/Cargo.toml              49 Crates wie heute
lib/style_assets/                   neu: Fonts und Icons der Stile
lib/jflib/                          neu: die Fassade, die einzige Abhängigkeit eines Nutzers
lib/jflib_build/                    neu: Helfer für die build.rs einer App
styles/{winui,classic,kde,macos}/Cargo.toml
modules/{modrt,modplat}/Cargo.toml  veröffentlicht, aber nicht in der Fassade
modules/jxlenc/Cargo.toml           publish = false
apps/*/Cargo.toml                   publish = false
apps/jfs/crates/script/Cargo.toml   publish = false
```

Das ergibt 57 veröffentlichte Crates. Ein fremdes Projekt sieht davon nur diese Struktur:

```text
hallo/                       die Vorlage lib/jflib/template, im Paket von jflib
  Cargo.toml                 jflib, jflib-build, die Profile unten
  .cargo/config.toml         rust-lld; für Linux das Relocation-Modell und glibc
  build.rs                   jflib_build::app();
  PERMISSIONS, PACKAGE       optional
  assets/, res/app.ico       optional
  src/lib.rs                 die App: use jflib::{style, ui};  ...  ui::main!(...)
  src/main.rs                bindet die App nur ein, so baut derselbe Code auch für den Browser
```

Diese Profile braucht jedes Projekt, denn Cargo übernimmt sie nicht von einer Abhängigkeit:

```toml
[profile.dev]
panic = "abort"
opt-level = 1
debug = 0
debug-assertions = false
overflow-checks = false

[profile.release]
panic = "abort"
opt-level = 2
codegen-units = 1
lto = "fat"
debug = 0
strip = "symbols"
```

Die Aufgaben verteilen sich so:

| Schicht | Aufgaben |
| --- | --- |
| Cargo | `build`, `run`, `check`, `doc`, `--release`, `--target` |
| `cargo jflib` (für Crate-Nutzer) | `new`, Pakete (`setup.exe`, `.deb`, AppImage, RPM, Flatpak, MSIX), APK, Web-Bundle, `test`, `watch` |
| `build_rs.py` und `tools/` (nur im Repo) | `release`, `changelog`, `api-diff`, `site`, `i18n` |

## Was schon geprüft ist

Rust 1.98.1 unter Windows, Vergleiche jeweils aus einem einzigen Lauf.

| Prüfung | Ergebnis |
| --- | --- |
| `cargo package --workspace` mit Verifikation | alle 57 Crates bauen aus ihrem Paket; zusammen 6,2 MB, das größte 1,5 MB (`doc_view`) |
| Fremdes Projekt gegen die entpackten Pakete, Dev und Release | baut, `smoke.uis` läuft durch, `app://` liefert die Assets, `PERMDENY` greift, `rt::app_version!()` zeigt die Version |
| Alles in der Fassade gegen nur das Nötige (`template`) | Programm byte-gleich groß; erster Build Dev 199 s statt 121 s, Release 221 s statt 172 s |
| Stil ohne Feature (`JFLIB_STYLE`, sonst `winui`) | Screenshot zeigt den gewählten Stil |
| Windows-GUI ohne `build.rs` und Konfiguration | läuft mit `#![windows_subsystem = "windows"]`, nur System-DLLs |
| Linux, unter Windows gebaut | statisch und gegen glibc lauffähig in WSL |
| Web scalar und Web mit Threads | beide im Browser gestartet; Threads nur ohne Laufzeitprüfungen, siehe [Risiken](#risiken) |
| Android | `.so` mit denselben JNI-Exporten und Importen wie `build_rs.py`, 2,5 % größer; nicht auf einem Gerät gestartet |
| `jxlenc` über `modrt` und `modplat` | Export `jxlenc_module`, keine Importe; nicht in PaintCraft geladen |
| Inspector | Dev-Build kann bearbeiten, Release-Build verweigert es |
| `cargo doc` für Linux | läuft, 561 Warnungen; docs.rs nachgestellt in CR7 (`crates_accept.py --targets docs`) |

Zwei Dinge haben diese Versuche ausgeschlossen:

- **`rt` je nach Ziel aus einer anderen Quelle:** Cargo lehnt das ab („different source paths depending on the
  build target“). Deshalb die eigenen Namen in CR0.
- **`trim-paths`:** In Cargo 1.98 noch nicht stabil. Wie die Pfade verschwinden, steht unter [Risiken](#risiken).

## Stufen

### CR0: Quellen vorbereiten

**Erledigt am 2026-11-05.** `build_rs.py` baut weiter wie vorher. Die Release-Programme `template`, `jfs`, `PaintCraft`
und `jxlenc` sind unter Windows byte-gleich groß wie vor CR0, unter Linux wächst nur `jfs` um 144 Byte (längere Pfade
in den Panic-Orten). Noch wirkungslos sind Punkt 4 und die Datei-Form aus Punkt 5, sie greifen erst mit den Manifesten.

1. **JFScript umziehen.** `git mv lib/script apps/jfs/crates/script`, den Eintrag aus `LIBS` und aus `CRATES` in
   `tools/gendoc.py` streichen. `local_crates()` sieht die Crate dann von allein, auch für JFNetworker, `coretest`
   und `editortest`. Die Pfade in den Kommentaren dieser Apps mitziehen.
2. **`lib/style_assets` anlegen.** `font_reg.bin`, `font_semi.bin`, `font_bold.bin` und `icons.bin` aus
   `styles/winui/assets` dorthin, die vier Stile nutzen die `pub static`s. Sie liegt in `lib/`, weil `STYLES` jeden
   Ordner unter `styles/` als Stil zählt. Die Lizenzdateien liegen als Kopie daneben, jeder Stil behält seine eigenen.
3. **`modrt` paketfähig machen.** Seine acht Dateien aus `lib/rt`, `lib/plat` und `lib/plugin` liegen außerhalb des
   Pakets. Sie kommen als Kopie nach `modules/modrt/shared/`, `lint()` hält sie byte-gleich.
4. **Module ohne Tausch der Abhängigkeit.** In `simd`, `gfx`, `img_core`, `img_jpeg`, `img_jxl` und `img_jxl_enc`
   kommt an die Wurzel `#[cfg(jflib_module)] extern crate modrt as rt;`, wo nötig auch für `plat`. `lint()` muss
   das erlauben.
5. **`ui::main!` und `rt::main!` erweitern.** Sie lesen `PERMISSIONS` und `PACKAGE` zusätzlich aus einer Datei
   (`JFGUI_PERMISSIONS_FILE`, `JFGUI_PACKAGE_FILE`), denn `cargo::rustc-env` kann nur eine Zeile. Dazu
   `#[allow(unexpected_cfgs)]` und ein `compile_error!` bei `cfg(panic = "unwind")`, das die fehlende Zeile nennt.
   Das `compile_error!` gehört ins Makro, in einer Bibliothek würde es `cargo package` und `cargo doc` stoppen.

**Geprüft:** `build_rs.py test --quick` lief mit 1321 von 1331 Skripten durch. Die zehn anderen: `fonttest/selftest` auf
beiden Zielen (nur CRLF, mit LF-Kopie grün) und `jfWord/core.uis` mit acht Folgefehlern unter Windows (allein 53 von 53
grün). Web und Android bauen.

### CR1: Manifeste

**Erledigt am 2026-11-05.** `build_rs.py` kompiliert weiter selbst, liest aber nur noch die Manifeste
(`tools/manifests.py`). `lib/plugin` hat kein Manifest, es gehört nicht in die Crates. Das Manifest von JFScript kommt
mit denen der Apps in CR3. `build_rs.py check` prüft zusätzlich, dass die Fassade jede Crate nennt, das Manifest eines
Stils alle Crates seiner Quellen und die Lizenzkopien gleich sind. Die Werkzeuge brauchen dafür Python 3.11 (`tomllib`).

1. **Wurzel und Crates.** `Cargo.toml` und `Cargo.lock` im Wurzelordner, `/target` in `.gitignore`, ein Manifest pro
   Crate. Einmal per Skript erzeugen, danach von Hand pflegen.
2. **Eine Wahrheit.** `LIBS` und `TARGET_DEPS` werden aus den Manifesten gelesen (`tomllib`).
3. **`text_shape`.** Wird `jflib-text-shape` und Mitglied des Workspace, ihre eigene `Cargo.lock` und ihr
   `[profile.release]` entfallen. `build_text_shape` muss das Profil danach selbst setzen.
4. **Version.** `lib/VERSION` entfällt, `rt::VERSION` kommt aus `CARGO_PKG_VERSION`. `build_rs.py` setzt diese
   Variable für `rustc`. Anzupassen sind `release`, `api-diff`, `tools/apidiff.py` und `docs/VERSIONING.md`.
5. **Fassade.** `lib/jflib` mit allen Crates. `netio`, `datastore`, `cas` und `update` hängen an
   `cfg(not(any(target_arch = "wasm32", target_os = "android")))`, weil `plat` dort kein `fs` und `net` hat.
   `img_jxl_enc` fehlt auf Web, weil er für Wasm viel zu lange kompiliert ([Risiken](#risiken)); wer ihn dort
   braucht, trägt ihn direkt ein. Der Stil kommt aus `JFLIB_STYLE`, ohne Angabe `winui`.
6. **Pflichtangaben.** `description`, `license`, `repository`. Lizenzen pro Crate aus `THIRD_PARTY_NOTICES.md`
   zuordnen, zum Beispiel libaom zu `img_av1`, jxrlib zu `img_jxr`, DirectXTex zu `img_dds`, DejaVu zu `doc_view`,
   fdlibm zu `fx`, OFL und Fluent-Lizenz zu `style_assets`. Die Dateien liegen im jeweiligen Paket: `LICENSE-MIT` und
   `LICENSE-APACHE` in jeder Crate, dazu ihr Teil von `licenses/`, jeweils als Kopie.
7. **Eine Version im Build.** `links = "jflib_rt"` an `rt` (braucht eine leere `build.rs`), damit zwei Versionen
   im selben Programm als klare Meldung enden und nicht als E0152. Mit zwei kleinen Paketen geprüft.
8. **Ältere Worktrees.** `exclude = [".claude"]` in der Wurzel: Ohne die Zeile halten Worktrees unter `.claude`, die
   noch keine eigene Wurzel-`Cargo.toml` haben, ihre `text_shape` für ein Mitglied dieses Workspace, und ihr Build
   bricht ab.

**Geprüft:** `cargo check -p jflib` läuft für Windows, Linux, Linux mit `jfgui_glibc`, Web und Android ohne Warnung
durch. `jxlenc` baut mit `--cfg jflib_module` (Export `jxlenc_module`, keine Importe, 512 Byte größer als aus
`build_rs.py`, nicht in PaintCraft geladen). `cargo package --workspace --exclude jflib-module-jxlenc` verifiziert
alle 56 Crates in 347 s, zusammen 6,3 MB. Die Release-Programme `template`, `jfs`, `PaintCraft` und `jxlenc` sind unter
Windows byte-gleich groß wie vor CR1, unter Linux ist `jfs` 16 und `template` 160 Byte kleiner. `build_rs.py test --quick` lief mit 1329 von 1331 Skripten durch, es fehlt nur `fonttest/selftest` auf beiden Zielen (CRLF, wie in CR0).

### CR2: Fremde Projekte

**Erledigt am 2026-11-05. Damit ist das Ziel „lokal kompatibel“ erreicht.** Ein Projekt außerhalb des Repos baut aus
den gepackten Crates allein, offline, für Windows, Linux und den Browser, und sein Smoke-Test läuft.

- **`jflib-build`** (`lib/jflib_build`, kein Teil von `LIBS`, mit `std`): `app()` und `console()`. `PERMISSIONS` und
  `PACKAGE` prüft es mit denselben Meldungen wie `build_rs.py`, die Fälle von `PERM_CASES` sind seine Tests. Das
  Asset-Bundle ist byte-gleich mit dem von `tools/assetpack.py`, das Icon (`res/app.ico`) byte-gleich mit dem, was
  `llvm-rc` daraus macht, ohne Ressourcen-Compiler. Die Version ist die aus Cargo, ein `version=` in `PACKAGE` muss
  ihr gleichen. Für Linux mit `jfgui_glibc` baut es die Stub-Bibliotheken selbst, mit `rustc` und dem `rust-lld` aus
  rustup. Es beobachtet nur Dateien, die es gibt: Eine fehlende Datei würde Cargo das Programm bei jedem Build neu
  übersetzen lassen. Nach dem ersten Anlegen von `PERMISSIONS` & Co. braucht es deshalb `cargo clean -p NAME`.
- **Vorlage** `lib/jflib/template` im Paket von `jflib`. Die App liegt in `src/lib.rs`, `src/main.rs` bindet sie nur
  ein. So baut `cargo rustc --lib --crate-type cdylib` dieselbe App für den Browser, ohne Cargos Warnung wegen
  derselben Datei in zwei Zielen. `src/lib.rs`, die Übersetzungen und `tests/smoke.uis` kommen aus `apps/template`,
  `build_rs.py check` hält sie gleich (`python tools/crates_accept.py --template`).
- **Doku:** `lib/jflib/README.md` mit Schnellstart, Profilen, Zielen und den Fallstricken unten. `docs/GUIDE.md` und
  `docs/API.md` kopiert `crates_accept.py` vor dem Packen nach `lib/jflib/docs` (nicht in Git), `include` der
  Fassade nimmt sie mit.

1. **`jflib-build`.** Liefert Name und Version aus Cargo, `PERMISSIONS` und `PACKAGE` mit Syntaxprüfung samt
   Zeilenangabe (heute `app_permissions` und `perm_split`), `assets/` als JFA1 mit LZ4 über `compress`, die
   Link-Argumente pro Ziel. Der Prototyp speichert die Assets noch unkomprimiert. Konsolenprogramme brauchen
   `/ENTRY` und `/SUBSYSTEM`.
2. **Vorlage.** `apps/template` als Vorbild für ein Cargo-Projekt, samt `.cargo/config.toml` für Linux.
3. **Abnahmetest.** `tools/crates_accept.py`: packen, als lokale Quelle einbinden, neues Projekt anlegen, für
   Windows, Linux und Web bauen, `.uis` laufen lassen. Das läuft in der vollen Testsuite, nicht in `--quick`.
4. **Doku für Agenten.** `README.md` der Fassade mit Schnellstart. `docs/GUIDE.md` und `docs/API.md` kommen beim
   Packen in die Fassade, damit ein Agent sie unter `~/.cargo/registry/src` findet. Zusammen 2,7 MB, das passt.
5. **Offene Fälle klären.** Build auf einem echten Linux-Rechner (`cc`, `_start`, `jfgui_glibc` ohne Konfiguration)
   und auf einem Rechner ohne Visual Studio (`rustc` übergibt `kernel32.lib`).

**Geprüft:** `tools/crates_accept.py` läuft in der vollen Suite und ist grün: 57 Pakete mit 7,4 MB; Windows Dev
(wie ohne Windows SDK) und Release mit Smoke-Test; Linux gegen glibc mit Smoke-Test in WSL; ein Konsolenprogramm
mit `PERMISSIONS`, `PACKAGE` und `assets/` unter Windows und als statische Linux-Datei; im Browser zählt ein Klick
(Chromium, Playwright). Von null an etwa 14 Minuten. `build_rs.py test --quick` lief mit 1329 von 1331 Skripten durch (nur `fonttest/selftest`, CRLF), die Release-Programme unter Windows sind trotz `raw-dylib` byte-gleich groß.

Die beiden offenen Fälle:

- **Ein echter Linux-Rechner** (Fedora 44, gcc 16): Die Vorlage baut mit `rust-lld` und mit `cc`, das Programm mit
  Fenster braucht nur `GLIBC_2.2.5`, der Smoke-Test läuft. Zwei Dinge hat erst dieser Rechner gezeigt. Erstens gilt
  `linker` aus `.cargo/config.toml` auch für die Build-Skripte, wenn Ziel und Host gleich sind, auch mit
  `--target`, und `rust-lld` findet die C-Bibliotheken nicht. Deshalb steht der Linker in den `rustflags`, die mit
  `--target` nur das Programm erreichen. Zweitens scheitern ohne `--target` die Proc-Macros am Relocation-Modell.
  Unter Linux heißt es also immer `--target x86_64-unknown-linux-gnu`, das README sagt es.
  Seit 0.2.1 nicht mehr: rt, plat, gpu und ui wählen den glibc-Build in ihren Build-Skripten, jflib-build linkt
  mit `-no-pie` an eine feste Adresse statt `relocation-model=static` zu verlangen, die Vorlage hat keine
  Linux-Flags mehr. Schlichtes `cargo run` genügt, nur die eine statische Datei (`+crt-static`) braucht weiter
  `--target`.
- **Ohne Visual Studio:** Drei Stellen in `plat` linkten `kernel32` noch über eine Importbibliothek, sie nutzen jetzt
  `raw-dylib`. Damit braucht das Programm selbst keine Importbibliothek mehr. Nachgestellt mit
  `/lldignoreenv /winsysroot:<leerer Ordner>`, denn `/lldignoreenv` allein hält `rust-lld` nicht davon ab, Visual
  Studio selbst zu finden. Mit einem gewöhnlichen `#[link]` scheitert derselbe Build an `kernel32.lib`. Die
  Build-Skripte und Proc-Macros brauchen mit Rusts msvc-Toolchain aber weiter die Visual Studio Build Tools, wie
  jedes Rust-Projekt mit Build-Skripten. Eine GNU-Toolchain als Host ist nicht getestet.

Nicht in CR2: Android über Cargo, die Seite um das Wasm-Modul (`web/` des Repos), Web mit Threads (braucht das
eigene Sysroot) und je Programm eine eigene `PERMISSIONS.<bin>`. Das sind Aufgaben für `cargo jflib` in CR4.

### CR3: `build_rs.py` kompiliert über Cargo

Groß. Erst danach gibt es nur noch ein Bausystem. In Teilschritten, nach jedem bleibt die Suite grün.

- **CR3a: App-Manifeste. Erledigt am 2026-11-05.** Die 57 Apps, ihre 8 weiteren Programme (`BINS`), die 11
  App-eigenen Crates und die Stile `jfoffice`, `backupcraft` und `netlab` sind Pakete des Workspace mit
  `publish = false`, 79 neue Manifeste. Ein Programm aus `BINS` ist ein Paket in seinem Ordner, so hat es sein eigenes
  Subsystem und, wo es eine gibt, seine eigene `PERMISSIONS.<name>`. Jedes Programm hat ein `build.rs` mit
  `jflib-build`: die App `jflib_build::app()`, ein Programm aus `BINS` zum Beispiel
  `Build::console().part_of("BackupCraft", "..")`. Die Version kommt aus `PACKAGE` (ohne sie `0.0.0`), `style` aus
  `STYLE`. `cargo check` aller Apps läuft für Windows, Linux statisch, Linux mit glibc, Web und Android ohne Warnung.
  `build_rs.py` baut weiter mit `rustc`; `check` vergleicht die Manifeste mit den Quellen, `new` schreibt sie
  (`tools/app_manifests.py`). `themedemo` startet jetzt mit `style_winui::STYLE`: Cargo erlaubt kein Paket unter zwei
  Namen in einer Crate, dort wären es `style` und `style_winui` gewesen.
- **CR3b: Windows über Cargo. Erledigt am 2026-11-06.** Ein `cargo build` pro Ziel und Lauf für alle Apps samt
  `BINS` nach `<out>/cargo`; `build_rs.py` kopiert die Programme aus den JSON-Meldungen an ihre gewohnten Stellen,
  `check_intrinsics` prüft die neu übersetzten rlibs. Das Dev-Profil der Wurzel ist das von `build_rs.py`
  (16 Codegen-Units, `opt-level = 2` für die Rechen-Crates und die von crates.io, `strip`). `-D warnings` und
  `--remap-path-prefix` kommen über die `rustflags` des Werkzeugs. `--rustc` baut wie vorher, zum Vergleichen.
- **CR3c: Linux über Cargo. Erledigt am 2026-11-06.** Statisch nach `<out>/cargo`, gegen glibc nach
  `<out>/cargo-glibc` (die Flags unterscheiden sich); ein `cli`-Programm aus `BINS` bleibt statisch. Die
  Linker-Map schreibt jetzt `jflib-build` als `program.map` in sein `OUT_DIR`.
- **CR3d: Web, Android, Module über Cargo. Erledigt am 2026-11-06.** Web und Android laden eine App als Bibliothek:
  `build_rs.py` erzeugt dafür einen eigenen Workspace `<out>/cargo-<ziel>-ws` mit einem Paket pro App (`[lib]` auf
  ihrer `main.rs`, ihre Abhängigkeiten, ein `build.rs` mit `part_of`), die Apps bleiben Programme. Dort sind die
  Crates der Bibliothek keine Mitglieder, deshalb nennt er die Profile der Wurzel einzeln. Web baut scalar, SIMD und
  mit Threads (eigenes Sysroot), Android ein `staticlib`, das `tools/android.py` wie bisher mit der C-Brücke linkt.
  `jxlenc` baut mit `--cfg jflib_module` und Fat-LTO wie bisher und lädt in PaintCraft.

  Größen gegen `rustc`: Release unter Windows `template` +0,03 %, `jfs` +0,06 %, `PaintCraft` +0,01 %, `jxlenc`
  gleich; unter Linux `template` +0,01 %, `jfs` +0,11 %. Dev: Web +0,16 %, Windows +0,21 %, Linux −1,06 %, die
  Android-Bibliothek +0,28 %. `test --quick` lief nach jedem Schritt durch bis auf `fonttest/selftest` (CRLF) und
  einzelne Bildschirmproben von `uigputest` unter Windows, deren Farben knapp danebenliegen (allein grün).
- **CR3e: Varianten und Aufräumen. Erledigt am 2026-11-06.** Der direkte `rustc`-Weg ist weg (`build_rs.py` von etwa
  2700 auf 2200 Zeilen), `ide` auch, rust-analyzer liest den Workspace selbst.
  - `--style` baut ein Paket je Variante im Workspace des Werkzeugs, wie Web und Android. Das Programm darin heißt nach
    dem Paket, denn Cargo legt alle Programme eines Laufs in einen Ordner, zwei gleichnamige überschreiben sich dort.
  - `--profile` und die Varianten von `tools/measure.py` sind dasselbe Profil-Format (opt-level für Bibliothek,
    Rechen-Crates und Apps, LTO, Codegen-Units, weitere `rustflags`), das als `--config` auf das Release-Profil geht.
  - Die Rust-Plugins von PaintCraft sind Pakete (`lib/plugin` als `jflib-plugin`, `plugins/NAME` als
    `jflib-plugin-NAME`), `PluginBuilder` baut sie über Cargo mit ihren eigenen Einstellungen.
  - `tools/memory_safety_check.py` holt seine rlibs aus Cargo (`Builder.cargo_rlibs`), die Proben selbst bleiben
    `rustc`-Aufrufe; `tools/android.py` linkt nur noch das Archiv aus Cargo.
  - Die Prüfung auf einen Inkrementell-Cache, den ein beim ThinLTO abgebrochener `rustc` vergiftet hat, gilt jetzt
    Cargos Ordner: Cargo hat dasselbe Problem und prüft es nicht.
  - `STYLE`, `TARGETS` und `BINS` bleiben vorerst eigene Dateien.

  **Geprüft:** die volle Suite mit 1329 von 1331 Skripten (nur `fonttest/selftest`, CRLF) samt den Rust-Plugins und
  `crates_accept.py`; die Proben von `memory_safety_check.py`; ein Variantenprofil wie aus `measure.py` (dieses
  selbst braucht `legacy/` neben dem Repo und lief nicht). Auf den Zielen selbst: alle sieben Web-Tests von `androidGallery` in
  Chromium (`system_web` auch mit Threads), `text_web` auch in Firefox; drei Android-Tests auf dem Emulator (API 35,
  x86_64; kein Telefon angeschlossen); `build_rs.py` selbst auf dem Fedora-Rechner: `check`, `template` und `jfs`
  grün, `gallery` 39 von 42 (die drei anderen brauchen ein Display, es war niemand angemeldet). Erst dort fiel auf,
  dass die Kopie aus Cargos Ordner das Ausführungsrecht verlor.

Bleiben müssen `lint()`, `check_intrinsics`, `plugin_verify` und `perm_lint`.

**Erledigt am 2026-11-06.** Die volle Suite ist grün bis auf `fonttest/selftest` (CRLF), die Release-Größen weichen
höchstens 0,11 % ab, Web, Android (Emulator) und ein echter Linux-Rechner sind durchgelaufen. Offen: das Telefon,
und die GPU-Skripte von `gallery` auf Fedora mit angemeldetem Nutzer.

### CR4: `cargo jflib`

Groß. Eine Binary `cargo-jflib` in Rust wird automatisch zu `cargo jflib`. Sie braucht nur `std` und Cargo; den
kleinen JSON-Leser für Cargos Meldungen hat sie selbst. Vorlage und Web-Host trägt sie als Kopien in ihrem Paket,
`build_rs.py check` hält sie gleich.

- **CR4a: `new`, `test`, `web`. Erledigt am 2026-11-06.** `new NAME` schreibt die Vorlage mit dem Namen der App.
  `test` baut und lässt jedes `tests/*.uis` mit `--script` laufen. `web` baut die Bibliothek der App für scalar,
  SIMD und mit Threads (das Sysroot mit Atomics baut es selbst aus `rust-src`, ohne fällt der Modus mit Hinweis weg),
  legt den Host aus `web/` und die Lizenzen aller Pakete daneben; `--serve` liefert das mit den Headern aus, die
  Threads brauchen. **Geprüft** in `crates_accept.py`: aus dem gepackten Paket installiert (`cargo install --path`, denn `cargo install` aus einer Verzeichnisquelle findet das Paket und holt es dann nicht), `new`, `test` grün, `web` mit allen drei Modulen und einem Klick im Browser.
- **CR4b: `android`. Erledigt am 2026-11-06.** Die Bibliothek der App als `staticlib` über `cargo rustc`, die
  C-Brücke aus `android/` mit dem `clang` des NDK dazu gelinkt (16-KiB-Seiten, RELRO, geprüft wie in
  `tools/android.py`), Java mit `javac --release 8` und `d8`, `aapt2`, die Dateien ohne Zip-Bibliothek an die APK
  gehängt, `zipalign -P 16`, `apksigner` mit einem Debug-Schlüssel, den es selbst anlegt, oder dem aus
  `jfgui_ANDROID_KEYSTORE`; `--install` über `adb`. Das Manifest kommt aus `PACKAGE` und `PERMISSIONS`, wenn die
  App kein eigenes `android/AndroidManifest.xml` hat. `android/*` liegt als Kopie im Paket, `build_rs.py check`
  hält sie gleich. **Geprüft:** `hallo2` aus `cargo jflib new` auf dem Emulator (API 35, x86_64) installiert,
  gestartet, ein Klick zählt; `crates_accept.py` baut die APK aus den gepackten Crates und prüft Code, Bibliothek
  (unkomprimiert an einer 16-KiB-Grenze) und Lizenzen, ohne SDK mit Hinweis übersprungen. Nicht geprüft:
  `arm64-v8a` auf dem Telefon und `--release`. Dabei aufgefallen: `cargo package` setzt die Zeit jeder Datei auf
  2006, und Cargo erkennt ein Crate aus einer Verzeichnisquelle nur an der Version. Ein zweiter Lauf von
  `crates_accept.py` behielt deshalb, was der erste gebaut hatte (hier ein `cargo-jflib` ohne `android`); jetzt
  löscht er die Fingerprints der Pakete, die sich seit dem letzten Lauf geändert haben.
- **CR4c: `package`**, in drei Teilen, weil `tools/package.py` mit seinen Helfern rund 2.000 Zeilen hat:
  - **CR4c1: Setup und `.deb`, die Standardformate von `package.py`. Erledigt am 2026-11-06.** `cargo jflib
    package [--styles winui,kde] [--formats setup,deb]` baut die App je Stil mit `--release` und `JFLIB_STYLE` für
    Windows und Linux, macht Vorschaubilder mit `--shot` (Windows-Programm unter Windows, Linux-Programm unter
    Linux) und schreibt `target/jflib-package/NAME_Setup.exe` und `DEB_VERSION_amd64.deb`. Der Setup-Stub ist jetzt
    die Crate `jflib-installer` (`lib/installer`); `apps/installer` bindet sie nur noch ein. Das Werkzeug baut ihn in
    einem eigenen kleinen Projekt unter `target/` mit den Profilen und der `Cargo.lock` der App, sodass die schon
    gebauten Crates wieder genommen werden. Das `.deb` schreibt es selbst (ar, ustar, gzip), ohne `dpkg-deb` und
    ohne WSL; dafür hat `cargo-jflib` ein eigenes Deflate (0,16 % größer als zlib -9 an einem echten Programm; seit 2026-11-23 das von `compress`), PNG
    lesen und schreiben und das Verkleinern von `pngutil.py`. Aus `PACKAGE` liest es die Schlüssel von
    `package.py` (ohne `cross_bins`, `unit_*` und Module). Dabei aufgefallen und behoben: `web` und `android`
    lieferten die Schrift- und Symbol-Lizenzen der Stile (`assets/OFL-*.txt`, `DejaVu-LICENSE.txt`,
    `LICENSE-FluentSystemIcons.txt`) nicht mit. **Geprüft** in `crates_accept.py`: `hallo2` mit `--styles
    winui,kde`; das Setup hat beide Vorschauen und die Schriftlizenz, installiert per Skript den kde-Stil (genau
    dessen Programm) und `uninstall.exe` entfernt ihn; `dpkg-deb` liest das `.deb` (Steuerdateien, Skripte
    ausführbar, `root/root`, Programme 0755), das ausgepackte kde-Programm besteht `tests/smoke.uis`. **Nicht
    geprüft:** ein echtes `dpkg -i` (braucht root; WSL hat keins) und die debconf-Frage. Im zweiten Lauf
    aufgefallen: Das Stub-Projekt behielt seine `Cargo.lock`, und als sich `jflib-installer` bei gleicher Version
    änderte, brach Cargo mit einer anderen Prüfsumme ab; jetzt übernimmt der Stub bei jedem Lauf die der App.
  - **CR4c2: AppImage, rpm, Flatpak, MSIX. Erledigt am 2026-11-06.** `--formats msix,appimage,rpm,flatpak` oder
    `all`. Die AppImage-Runtime ist jetzt die Crate `jflib-appimagert` (`lib/appimagert`), gebaut wie der
    Setup-Stub, aber als eine statische Datei in einem eigenen Zielordner (`CARGO_ENCODED_RUSTFLAGS` statt der
    rustflags der App, sonst baute Cargo die Crates der App neu). Das SquashFS schreibt das Werkzeug selbst (LZ4,
    keine Fragmente, die Metadaten unkomprimiert, weil sie aufeinander zeigen); damit braucht ein AppImage weder
    `mksquashfs` noch WSL. rpm und Flatpak schreiben `.spec` mit Tarball bzw. Manifest mit Dateien; `rpmbuild` und
    `flatpak-builder` laufen unter Linux direkt und unter Windows in einer WSL-Distribution, die das Werkzeug hat
    (`JFLIB_WSL_DISTRO`, sonst die erste passende: hier ist `docker-desktop` die Vorgabe). MSIX packt MakeAppx des
    Windows SDK, unsigniert. **Geprüft** in `crates_accept.py` mit einem `PACKAGE` (Homepage, Dateityp, URL-Schema):
    `unsquashfs` liest das AppImage und das Programm darin ist das gebaute, `.desktop` und Metainfo bestehen
    `desktop-file-validate` und `appstreamcli validate`, `tests/smoke.uis` läuft durch das AppImage; die `.spec`
    nennt genau die Dateien ihres Tarballs; `flatpak-builder` in WSL baut das Bundle; das MSIX enthält Programm,
    Logos und Lizenzen; das Setup trägt Dateityp und Schema ein (Testmodus). Einmal auf dem Fedora-Rechner:
    `rpmbuild` baut aus der `.spec` das `.rpm` (358 Dateien, die Alternativen-Skripte, `Requires: glibc`).
    **Nicht geprüft:** `rpm -i`, `flatpak install` und `Add-AppxPackage` (root, eine Installation beim Nutzer, eine
    Signatur).
  - **CR4c3: Signieren, apt-Repository, Update-Kanal. Erledigt am 2026-11-06.** `--sign`, `--repo DIR`,
    `--update DIR [--update-url URL] [--update-key FILE]` und `cargo jflib keygen FILE`, mit denselben Variablen
    wie `codesign.py` und `update_manifest.py`. Authenticode über signtool für jedes Stil-Programm (vor dem Setup,
    das sie trägt), das Setup und das MSIX; GPG in Linux bzw. WSL für die AppImages (Digest wie `appimagetool
    --sign`, SHA-256 hat das Werkzeug selbst), das apt-Repository (`Packages` und `Release` schreibt es selbst,
    ohne `apt-ftparchive`) und das Flatpak-Repository samt Bundle. Ed25519 für den Update-Kanal rechnet nicht
    `cargo-jflib`, sondern ein kleines Programm aus `jflib-rt`, `jflib-plat` und `jflib-crypto`, das es wie die
    Stubs baut (`cargo-jflib` kann die Crates nicht selbst nutzen: `rt` bringt Panic-Handler und Allokator mit).
    Dabei aufgefallen: MakeAppx schreibt ZIP64 (der ZIP-Leser kann es jetzt), und signtool setzt bis zu 7
    Füllbytes vor die Signatur (der Installer sucht seinen Trailer schon so). **Geprüft** in `crates_accept.py`
    mit einem Testzertifikat (openssl, nirgends installiert), einem Wegwerf-GPG-Schlüssel in WSL und einem
    Schlüssel aus `keygen`: Setup und Programme tragen Authenticode und das Setup installiert weiter, das MSIX hat
    `AppxSignature.p7x`, `gpgv` nimmt die AppImage-Signaturen (Digest unabhängig berechnet), `InRelease` und
    `Release.gpg`, `apt-get` liest das Repository in einem eigenen Ordner, das Flatpak-Repository hat
    `summary.sig`, `update_manifest.py` (eigenes Ed25519 in Python) prüft beide Kanäle. **Nicht geprüft:** ein
    echtes Zertifikat einer CA, `rpm --addsign` (gibt es auch in `package.py` nicht).
- **CR4d: `watch`, `plugin`. Erledigt am 2026-11-06.**
  - **`watch`: erledigt am 2026-11-06.** `cargo jflib watch [-p PKG] [-- ARGS]` macht, was `tools/hotreload.py`
    für die Apps des Repos macht: eine Entwicklungs-Build, gestartet in ihrer Sitzung `target/jflib-watch/NAME`
    (`jfgui_HOTRELOAD`, `jfgui_STATE`), nach jedem Speichern neu gebaut und neu gestartet, die Eingaben wieder
    eingespielt; ein misslungener Build lässt die laufende Version stehen und schreibt `build.txt`, die der Inspektor
    zeigt. Beobachtet werden alle Dateien der eigenen Pakete (Workspace und Pfad-Abhängigkeiten, ohne `target/` und
    versteckte Ordner außer `.cargo`). Gebaut wird wie `cargo run`, damit dessen Build wieder genommen wird (unter
    Windows ohne `--target`, unter Linux mit). Strg+C fängt ein kleiner FFI-Teil ab (`SetConsoleCtrlHandler`,
    `signal`), damit die App gebeten wird zu enden, statt verwaist weiterzulaufen. **Geprüft** in `crates_accept.py`
    mit der App kopflos unter `--script` (kein Fenster): Start in der Sitzung, eine gespeicherte Änderung baut und
    startet neu, eine kaputte Quelle schlägt fehl und füllt `build.txt`, die reparierte baut wieder, Strg+Pause
    beendet `watch` mit 0. Das Wiedereinspielen selbst prüft `tools/tests/test_hotreload.py`.
  - **`plugin`: gestrichen am 2026-11-06** (Entscheidung des Nutzers). Das Plugin-ABI (`lib/plugin`, `plugins/*`)
    gehört zu PaintCraft und wird bewusst nicht veröffentlicht; ein Crate-Nutzer könnte kein Plugin bauen, das
    irgendwo geladen wird. PaintCrafts Plugins baute weiter `build_rs.py plugin`, bis sie im November 2026 mit der App
    nach JFLibrary/JFPainter zogen (CR7 Schritt 1). Ladbare Module eigener Apps
    (`modrt`, `modplat`) wären ein eigenes Thema, ihr Laden ist bisher nicht getestet.
- **Reihenfolge danach:** CR5.
- **Umfang:** rund 2.350 Zeilen Python aus `tools/package.py`, `pkg_linux.py`, `pkg_msix.py`, `pkgmeta.py`,
  `codesign.py` und `android.py`, dazu der Testlauf aus `build_rs.py`.
- **Mitzuliefern:** `web/*`, `android/*` und die Starter `apps/installer` (`jflib-installer`) und `apps/appimagert`
  (`jflib-appimagert`): erledigt.
- **Bleibt nötig wie heute:** MakeAppx, signtool, `rpmbuild`, `flatpak-builder` und das Android SDK; `dpkg-deb` und
  `mksquashfs` nicht mehr.

### CR5: API-Vertrag und Doku

Klein bis mittel, vor dem Crate-Release. **Erledigt am 2026-11-06**, beide Entscheidungen des Nutzers nach dem
Vorschlag:

- **Versprochen** ist die Fassade `jflib` mit jeder Crate, die sie zeigt (`jflib::CRATE::...`, so wie `API.md` sie
  dokumentiert), dazu `jflib-build` und die Befehle, Optionen, `PACKAGE`-Schlüssel und Variablen von
  `cargo-jflib`. `simd`, `text_shape` und `style_assets` stehen in der Fassade jetzt hinter `#[doc(hidden)]`, die
  Stil-Crates nur noch mit ihrem `STYLE` (`jflib::style_kde::STYLE`, `jflib::style::STYLE`). Nicht versprochen:
  die anderen `jflib-*` direkt, `jflib-installer` und `jflib-appimagert`, `modrt` und `modplat`, `plugin`
  (`REPO_ONLY` in `tools/gendoc.py`). `build_rs.py check` hält gezeigte und dokumentierte Crates gleich,
  `api-diff` lässt die `plugin`-Zeilen auch im alten Snapshot 0.1.0 weg.
- **Die Anleitung** (`docs/GUIDE.md`) nennt beide Wege, der Crate-Weg kommt zuerst: Skelett mit `cargo jflib
  new`, Bauen und Starten mit `cargo`, Testen mit `cargo jflib test`, Hot Reload mit `cargo jflib watch`, welche
  Dateien neben `Cargo.toml` gelten, die Regeln für eine eigene App. Fremde `no_std`-Crates sind dort erlaubt;
  eine mit eigenen Systemaufrufen umgeht `plat`, nur die `sandbox`-Zeile hilft (auch in `PERMISSIONS.md` und der
  README der Fassade). `README.md` hat einen Abschnitt „Your own app with Cargo“ und sagt nicht mehr, dass ein
  Python-Skript `rustc` direkt aufruft. Bis zur Veröffentlichung (CR7) nannten die Texte `cargo install --path
  lib/cargo_jflib`; seit dem Upload am 2026-11-08 nur noch `cargo install cargo-jflib`.

Der ursprüngliche Plan:

- `docs/VERSIONING.md`: Was gilt als öffentliche API, wenn 57 Crates sichtbar sind? Vorschlag: nur der Weg über
  `jflib` ist versprochen.
- `api-diff` auf die Fassade ausrichten, `tools/gendoc.py` um die neuen Crates ergänzen.
- `docs/GUIDE.md` und `README.md` auf Cargo umstellen. Darin auch festhalten, dass eine fremde Crate mit eigenen
  Systemaufrufen `plat` umgeht und nur die `sandbox`-Zeile dagegen hilft.

### CR6: Apps mit `std`

Mittel bis groß, vor der Veröffentlichung. Geplant, umgesetzt und abgenommen am 2026-11-07; der Stand steht bei
jedem Teilschritt. Die Website-Texte liegen auf dem Branch `std-apps` im Repo `jflibWebsite`, noch nicht
veröffentlicht.

**Warum diese Stufe:** Bis CR5 stand hier „kein Betrieb mit `std`“. Das war meine Empfehlung, nicht die Entscheidung
des Nutzers: Am 2026-11-04 hatte er festgelegt, Panic-Handler, Allocator und Einstieg „muss dann wohl umgebaut
werden“, damit Apps `std`-Crates nutzen können. Ich habe empfohlen, die Runtime zu behalten, nicht zurückgefragt und
seine Zustimmung zum Werkzeug als Zustimmung zu allem gelesen. Bemerkt am 2026-11-07, einen Tag vor der geplanten
Veröffentlichung. Heute bricht jede App mit einer `std`-Crate mit E0152 ab (doppelter Panic-Handler).

**Ziel:** Die Bibliothek bleibt `no_std`. Eine App darf ein gewöhnliches `std`-Programm sein und jede `std`-Crate
einbinden. Empfohlen bleibt eine App in `no_std`.

**Entscheidungen des Nutzers** (2026-11-07, im Wortlaut):

- „Wenn Linux Fenster Apps nur unter Linux gebaut werden können dann ist das so. Hauptsache es funktioniert.“
- „Permissions bleibt bei raus.“ Geklärt in CR6d: `PERMISSIONS` bleibt freiwillig wie heute („Ja, behalten“); eine
  `std`-App braucht die Datei nicht, und für sie wird nichts erzwungen.
- In die Doku und auf die Website: Apps ebenfalls in `no_std` entwickeln; eigene Fensterschleifen und
  Async-Laufzeiten können Probleme machen; mit JFLib steckt man nicht wie bei egui eframe und andere UI-Crates
  zusammen, alles kommt aus einer Hand und liegt schon vor. „Ich denke mal, dass einige aus Gewohnheit so etwas
  einbauen würden.“
- Der Schalter (2026-11-07, Antwort „Feature std (Empfohlen)“): ein Feature `std` an `jflib`,
  `jflib = { features = ["std"], version = "0.1" }`. Das weicht von „Features fallen weg“ (2026-11-04) ab und wurde
  deshalb eigens gefragt; eine `no_std`-App wählt weiterhin nichts. `ui::main!` und `rt::main!` bleiben, in `main.rs`
  fallen `#![no_std]` und `#![no_main]` weg.

**Teilschritte:**

- **CR6a: Runtime aufteilen.** Umgesetzt: Das Feature `std` (an `jflib`, weitergereicht an `rt`, `plat`, `ui`,
  `gpu`) nimmt aus `rt` den Panic-Handler, den Allocator, die eigenen `memcpy`/`memset`/... und die Symbole, die sonst
  die C-Runtime bringt (`_fltused`, `__chkstk`, `rust_eh_personality`, `_Unwind_Resume`); aus `plat` den Einstieg
  (`mainCRTStartup`, `_start`). Was `std` nennt, liegt allein in `rt/hosted.rs` und `plat/hosted.rs` (die Prüfung von
  `build_rs.py` nimmt nur diese beiden aus). `ui::main!` und `rt::main!` schreiben mit `std` zusätzlich `fn main`, das
  `plat::std_start` aufruft: Absturz-Handler, Panic-Hook (`rt::panic_hook`: JFLibs Absturzbericht, Exit 3), dann
  `jfgui_main`, das Ende über `std::process::exit`. Eine App, deren Code in `src/lib.rs` liegt (die Vorlage), ruft
  `jflib::plat::std_start()` in ihrem eigenen `main`. Eine `std`-App nimmt den Allocator des Systems oder mit einer
  Zeile den von `rt` (`rt::Alloc`). `modrt` bleibt getrennt: ohne `std` hat `rt` seinen Panic-Handler weiter.
- **CR6b: Start, Ende und Threads unter `std`.** Umgesetzt: Unter Linux legt `std_start` Argumente und Umgebung
  aus `std` wie den Anfangs-Stack ab, `plat` liest sie wie bisher. `plat::exit` ist mit `std` `std::process::exit`
  (ein `print!` ohne Zeilenende kommt an). Eine `std`-App unter Linux ist immer `plat`s glibc-Build (die Build-Skripte
  von `plat` und `gpu` setzen `jfgui_glibc`): Threads über pthreads, `thread_local!` einer `std`-Crate läuft auch auf
  Threads von `plat`. musl lehnt `plat` mit `std` ab: seine eigenen Threads haben dort keinen Thread-lokalen
  Speicher. Nachtrag 2026-11-08: Auch `ui` setzt dann `jfgui_glibc` (sein Build-Skript), und seine
  Abhängigkeiten `gpu` und `shader` stehen unter Linux immer da, weil Cargos `[target]`-Tabellen die cfg eines
  Build-Skripts nicht sehen. Vorher zeigte eine Linux-App mit `std` ihre Oberfläche ohne GPU (auf Fedora unbemerkt,
  der Weg über die CPU funktionierte). Auf Fedora im Fenster geprüft: die alte Fassung meldet bei `gpu expect gpu`
  „no GPU output on this target“, die neue zeigt über die Intel HD Graphics 610 (`on: true`, mailbox).
- **CR6c: Bauen und Linken je Ziel.** Umgesetzt: `jflib-build` erfährt das Feature über `DEP_JFLIB_STD` (die
  Fassade hat dafür `links = "jflib"`) und gibt einer `std`-App keine eigenen Link-Argumente (`/NODEFAULTLIB`, die
  glibc-Stubs); unter Windows `/ENTRY:mainCRTStartup` der C-Runtime für das Windows-Subsystem. Es warnt ohne
  `+crt-static` (sonst braucht das Programm `VCRUNTIME140.dll`, die nicht jedes Windows hat) und lehnt unter Linux die
  Flags der `no_std`-Vorlage ab. `cargo jflib web` baut für `std`-Apps nur scalar und SIMD (rustup liefert kein `std`
  mit Atomics), `cargo jflib package` baut sie nur für das eigene System. Geprüft am 2026-11-07 mit einer Test-App
  (Fenster, `std::thread`, `std::fs`, `println!`, eine `std`-Crate mit `thread_local!`, Panics): Windows Debug und
  Release mit `link.exe` und `rust-lld`, mit `+crt-static` nur noch System-DLLs (4,0 MB statt 3,9); Linux auf dem
  Fedora-Rechner (glibc, KDE Wayland, `smoke.uis` grün); Android im Emulator; Browser (Klicks zählen). Im Browser hat
  `std` keine Uhr (`SystemTime::now` panikt), keine Dateien und keine Threads; unter Android braucht `std::fs` echte
  Pfade, `plat`s Pfade (`/tmp`) sind virtuell.

  | Ziel | Eine `std`-App braucht | Gebaut auf |
  | --- | --- | --- |
  | Windows | die C-Runtime von Microsoft, mit `+crt-static` eingebunden (Visual Studio Build Tools, die Rust ohnehin braucht) | Windows |
  | Linux mit Fenster | glibc mit Startdateien und `libgcc_s` | Linux (Entscheidung oben) |
  | Linux ohne Fenster | glibc wie mit Fenster; musl nicht mit `std` (siehe CR6b) | Linux |
  | Android | das NDK wie heute | wie heute |
  | Browser | `std` für `wasm32` (Uhr, Dateien, Netz, Threads fehlen); kein Threads-Modus | wie heute |

- **CR6d: `PERMISSIONS`.** Umgesetzt wie unten (Vorlage ohne Datei, Warnung von `jflib-build`). Entschieden am 2026-11-07: behalten, freiwillig wie heute („Ja, behalten“). Die
  Bedingung des Nutzers dafür: drin lassen nur, „wenn es keine Nachteile hat, und einfach nur drinne liegt für die
  Leute, die das wirklich komplett no_std machen wollen. Wenn es heißt, man muss groß etwas anpassen, sobald man mit
  std anfängt, dann nein.“ Die Fakten dazu: `PERMISSIONS` ist schon heute
  freiwillig, ohne die Datei darf eine App alles (`docs/PERMISSIONS.md`); dann gibt es keine Rückfragen und die
  Pakete bekommen weite Rechte. Wechselt eine App zu `std`, muss sie nichts anpassen; mit der Datei prüft `plat`
  weiter seine eigenen Aufrufe (Dateidialog, Bibliothek, Skripte), `std::fs` und `std::net` laufen daran vorbei. Der
  einzige Nachteil ist eine falsche Sicherheit in einer `std`-App mit der Datei. Umsetzung: die Vorlage von
  `cargo jflib new --std` ohne `PERMISSIONS` (die `no_std`-Vorlage hat heute `fs.user`); `jflib-build` warnt bei
  einer `std`-App mit der Datei, dass sie nur JFLibs eigene Aufrufe abdeckt. Auf `std`-Code wirken nur die
  Rechte von Flatpak und die `sandbox`-Zeile, weil das Betriebssystem sie durchsetzt; die `sandbox`-Zeile nur, wenn
  sie vor dem ersten Thread greift (Landlock gilt für den aufrufenden Thread und die danach gestarteten), in einer
  `std`-App also als Erstes in `main`. Ob die seccomp-Sperrliste glibc und `std` etwas verbietet, was sie brauchen,
  prüft CR6g. Ganz entfernen hieße, die Prüfungen in `plat`, den Rückfrage-Dialog, die `sandbox`-Zeile und die Rechte
  der Pakete auszubauen; Flatpak-Pakete bekämen dann immer die weiten Rechte.
- **CR6e: Vorlage und `cargo jflib`.** Umgesetzt: `cargo jflib new NAME` bleibt `no_std` (die Empfehlung),
  `cargo jflib new --std NAME` legt dieselbe App mit `std` an (ohne `#![no_std]`, eigenes `main`, `.cargo/config.toml`
  nur mit `+crt-static`, ohne `PERMISSIONS`). `test`, `watch`, `web`, `android` und `package` in CR6g geprüft.
- **CR6f: Doku und Website.** Im Repo umgesetzt (`docs/GUIDE.md` §1 und „An app with std“, die READMEs von `jflib`
  und `cargo-jflib`, `docs/PERMISSIONS.md`, `docs/VERSIONING.md`, `README.md`). Die Website-Texte (Start- und
  Features-Seite) hat der Nutzer am 2026-11-07 freigegeben („Ja, so übernehmen“); sie liegen auf dem Branch
  `std-apps` im Repo `jflibWebsite`. Die Texte aus CR5, die das Verbot als Regel beschreiben, werden berichtigt
  (`docs/GUIDE.md` §1 und §2, `docs/VERSIONING.md`, `docs/PERMISSIONS.md`, die README der Fassade). Dazu die
  Punkte des Nutzers oben, in der Anleitung und in der README der Fassade, die Agenten lesen. Auf der Website
  (Repo `jflibWebsite`, englisch) gehört dieselbe Botschaft auf die Start- und die Features-Seite; den Text dort
  zuerst mit dem Nutzer abstimmen.
- **CR6g: Abnahme.** Umgesetzt am 2026-11-07. `crates_accept.py` legt `hallo3` mit `cargo jflib new --std` an,
  mit einer `std`-Crate aus einem Pfad (`HashMap`, `thread_local!`), und prüft unter Windows: `cargo jflib test`;
  ein Release-Programm, in dem `std::thread`, `std::fs` und `print!` neben JFLib laufen, `thread_local!` der Crate
  auf einem Thread von `plat` zählt, eine Panic als JFLibs Absturzbericht endet (Exit 3) und keine DLL der C-Runtime
  importiert wird; `cargo jflib watch` wie bei `hallo2`; den Browser (scalar und SIMD, kein Threads-Modus); die APK;
  `package` lehnt die Formate des anderen Systems ab. Linux baut das Skript nur auf einem Linux-Rechner. Von Hand:
  Fedora (KDE Wayland, `smoke.uis` mit Fenster), Android im Emulator, der Browser (Klicks zählen). Mit
  `PERMISSIONS` samt `sandbox`-Zeile: unter Linux greifen Landlock und seccomp, ein erlaubter Pfad lässt sich über
  `std::fs` schreiben, ein verbotener nicht, auch nicht von einem `std::thread` aus; die Sperrliste von seccomp
  verbietet dort nichts, was glibc und `std` für Threads, Dateien und Ausgaben brauchen (geprüft ohne Fenster).
  Unter Windows startet die App, `std` läuft, die Mitigation Policies sind an, Pfade sperren sie wie erwartet nicht.
  Linux ohne Fenster mit musl entfällt (siehe CR6b). Der Plan dazu lautete:
  `crates_accept.py` baut eine `std`-App mit `std::thread`, `std::fs`, `println!` und einer
  `std`-Crate (aus einem Pfad, damit es offline bleibt): unter Windows; für Linux mit Fenster auf dem
  Fedora-Rechner oder nativ in WSL; Linux ohne Fenster mit musl; Android im Emulator; im Browser. Unter Linux und
  Windows einmal mit einer `PERMISSIONS`-Datei samt `sandbox`-Zeile: die App startet und `std` läuft; unter Linux
  scheitert ein verbotener Pfad auch über `std::fs` (Landlock; die Mitigation Policies von Windows sperren keine
  Pfade). Die bisherigen `no_std`-Prüfungen bleiben.

- **CR6h: Panics, die abwickeln (Feature `unwind`).** Nachtrag 2026-11-09 für den Browser Narsil (Plan „Narsil“,
  E12, Entscheidung 5 des Nutzers: opt-in, nur mit `std`). Das Feature `unwind` an `jflib` (weitergereicht an `rt`,
  `plat`, `ui`; es schließt `std` ein) erlaubt `panic = "unwind"`: `ui::main!` und `rt::main!` lassen das
  `compile_error!` weg, die Meldung ohne das Feature nennt es. `rt::panic_hook` merkt sich eine Panic dann nur (ihr
  Text pro Thread, `rt::panic_take`) und meldet nichts, denn die App kann sie fangen. Gemeldet wird sie, wo sie
  ungefangen JFLibs Code verlässt: `rt::abort_on_unwind` um `jfgui_main` in `std_start` (und `jfgui_start` unter
  Android) und um jeden Thread von `plat::thread_spawn`, also auch den Pool und `spawn_blocking`; erreicht sie eine
  Funktion, die nicht abwickeln darf (Fensterprozedur, `extern "C"`), panikt core dort noch einmal („panic in a
  function that cannot unwind“), und der Hook meldet die erste. Bericht und Exit-Code bleiben (Zeile auf stderr,
  Absturz-Hook, 3). Ein `std::thread` ohne Fang endet still, `join()` liefert die Nutzlast. Ohne das Feature oder mit
  `panic = "abort"` bleibt alles wie zuvor. Geprüft am 2026-11-09 unter Windows mit einer Test-App (Feature `unwind`,
  `panic = "unwind"`, Debug): gefangen auf einem `std::thread`, einem Thread von `plat`, dem Hauptthread und in
  `App::frame` läuft sie weiter (`--shot` geschrieben); ungefangen im Hauptthread, in `App::frame`, auf einem Thread
  von `plat` und in einer `extern "C"`-Funktion Absturzbericht mit der ursprünglichen Meldung und Exit 3; ohne das
  Feature mit `panic = "unwind"` das `compile_error!`, mit dem Feature und `panic = "abort"` wie bisher (Exit 3).
  `crates_accept.py` prüft es zuletzt an `hallo3` (`check_unwind`); `cargo check -p jflib` ohne Feature, mit `std` und
  mit `unwind` für Windows, Linux, `wasm32` und Android. Im Browser wickelt `std` nicht ab (rustup liefert es mit
  `panic = "abort"`).

**Risiken:** Code einer `std`-Crate auf einem Thread von `plat` (CR6b); zwei Fensterschleifen oder eine
Async-Laufzeit auf dem Hauptthread; unter Windows die COM-Initialisierung, wenn eine andere Crate sie anders
wünscht. Die Doku nennt das (CR6f), technisch verhindern lässt es sich nicht.

### CR7: Auszug und Veröffentlichung

Braucht eine eigene Zusage. Namen und Versionen lassen sich danach nur noch zurückziehen (yank), nicht löschen.

1. Die echten Apps und JFScript in eigene Repos, die Test-Apps bleiben hier.
   **PaintCraft zuerst (2026-11-08/09):** jetzt **JFPainter** in [JFLibrary/JFPainter](https://github.com/JFLibrary/JFPainter)
   (Entscheidungen des Nutzers: Name JFPainter, App-ID `org.jfreund.JFPainter`; `jflib = "0.1"` von crates.io, für
   Bibliotheksänderungen vorübergehend ein `[patch.crates-io]`; ein neuer erster Commit, der Verlauf bleibt hier). Dort
   baut es mit Cargo und `cargo jflib` (Windows, Linux, Web, Android, Pakete); die Rust-Plugins sind ein eigener Workspace,
   der paint.net-Host kommt über `PACKAGE` `win_files` ins Setup (`cargo-jflib` nach 0.1.0), der JPEG-XL-Schreiber ist
   fest eingebaut; die Prüfskripte zogen mit. Hier entfernt: `apps/PaintCraft`, `plugins/`, `lib/plugin`,
   `tools/paintcraft-pdn-host`, PaintCrafts Prüfskripte und die vier platshared-Vergleiche, die sie importierten
   (`clip_rs_check`, `lib_check`, `print_rs_check`, der Druckteil von `portal_bus`); `build_rs.py` ohne `plugin`, Plugin-Lint
   und pdn-host. Das Modul `jxlenc` baut jetzt neben `codectest` (`--jxlenc FILE`); die Fixtures der Codec-Prüfungen
   (`a1_rgba.png`, `a6_photo.png`, `pdn/`) liegen in `apps/codectest/fixtures/`.
   **JFNetworker und JFScript (2026-11-09):** [JFLibrary/JFNetworker](https://github.com/JFLibrary/JFNetworker) und [JFLibrary/JFScript](https://github.com/JFLibrary/JFScript)
   (Entscheidungen des Nutzers: JFScript als Git-Abhängigkeit, nicht auf crates.io; der Style `netlab` bleibt hier und
   geht mit dem nächsten Release auf crates.io, bis dahin nimmt JFNetworker per `[patch.crates-io]` alle JFLib-Crates aus
   einem Checkout daneben; neue erste Commits). JFNetworker: 203 Skripte, Selbsttest, Studien und Golden-Szenarien auf
   Windows und Linux, die Kurse kommen aus der eigenen Repo; Pakete erst mit einem `cargo-jflib`, das `netlab` kennt und
   nicht auf der Crate `jflib` besteht. Hier entfernt: `apps/JFNetworker`, `apps/jfs`, die fünf Skript-Gruppen von
   `coretest` (jetzt JFScripts `scripttest`), `tools/academy_index.py`, `academy_e2e.py`, `script_math_check.py`.
   `editortest` nimmt JFScript aus seiner Repo (der Workspace lenkt dessen `jflib-agent-core` auf sich selbst um),
   `symboltest` hat eine Kopie der Symboltabelle von JFNetworker.
   **`netlab` auf crates.io (2026-11-10, auf Wunsch des Nutzers):** `jflib-style-netlab` 0.1.0 ist einzeln hochgeladen,
   ohne auf das nächste Release zu warten. Hochgeladen wurde der Stand von `v0.1.0` (Tag `jflib-style-netlab-v0.1.0`),
   denn `main` implementiert schon `scrollbar_room`, das `ui 0.1.0` nicht kennt. Ein Paket darf nicht aus seinem Ordner
   greifen: Die Inter-Schriften und `icons.bin` liegen als Kopien in `styles/netlab/assets/`, dazu `LICENSE-icons.txt`.
   JFNetworker baut damit ohne `[patch.crates-io]`. Die Fassade von 0.1.0 kennt ihn nicht (eine veröffentlichte Version
   bleibt, wie sie ist); seit 2026-11-10 ist er auf `main` ein offizieller Stil wie die anderen vier: `jflib::style_netlab`,
   `JFLIB_STYLE=netlab`, `cargo jflib package --styles netlab`. Das nächste Release bringt das mit.
   **Kritzel (2026-12-16):** [JFLibrary/Kritzel](https://github.com/JFLibrary/Kritzel) (der Name bleibt, App-ID `org.jfreund.Kritzel`), mit `jflib = "0.2"`
   von crates.io und einem neuen ersten Commit. Dort kam die Transparenz dazu. Hier entfernt: `apps/Kritzel`. Die Prüfungen,
   die es als Test-App nahmen, nehmen jetzt andere: `x11check.py window` das `template` mit der Titelleiste der Bibliothek
   (das Bild in der Zwischenablage prüft `linuxtest --test clip --png 1`), `gui_ipc_check.py` jfWord, die Browser-Prüfungen
   `template`, `gallery` und jfWord, `measure.py` `gallery` und `template`. Die Fixture `small.png` liegt bei `dndtest`.
2. `cargo publish --workspace --dry-run`, dann in Abhängigkeitsreihenfolge hochladen. Vorher die aktuellen Limits von
   crates.io für neue Crates prüfen, bei 57 Stück kann das dauern. Stand 2026-11-08: `cargo publish --workspace
   --dry-run` baut und packt alle 60 Crates in ihrer Reihenfolge (Exit 0, ohne Warnungen); `cargo publish` in einem
   einzelnen Ordner scheitert dagegen, weil es die übrigen auf crates.io sucht. Das Limit für neue Crates ist 5 auf
   einmal, dann eine je 10 Minuten (`rate_limiter.rs` von crates.io; Ausnahmen je Nutzer möglich), für 60 also rund
   9 Stunden: `cargo publish --workspace` allein bricht nach der fünften ab, und ein zweiter Lauf beginnt gar nicht
   erst, solange eine seiner Crates schon oben ist (Cargos `verify_unpublished`). Dafür gibt es seit 2026-11-08
   `tools/publish.py` (auf Wunsch des Nutzers): ohne Schalter der Plan (Reihenfolge aus `cargo metadata`, was
   crates.io schon hat, die Dauer), mit `--publish` `cargo publish -p NAME` Crate für Crate, danach wartet es, bis der
   Index sie zeigt; bei 429 bis zu der Zeit, die crates.io nennt, danach eine neue Crate je 10 Minuten. Abgebrochen
   macht es beim nächsten Start weiter. Vor dem Upload prüft es `template/` und `docs/` der Fassade und den
   Abschnitt im Changelog; solange `jflib` nicht oben ist, stoppt ein vergebener Name alles, bevor etwas hochgeht.
   Das Token bleibt bei `cargo login`. Planlauf am 2026-11-08: alle 60 Namen frei, rund 9,5 Stunden. Die Doku der
   Fassade liegt seit 2026-11-08 in Git (`lib/jflib/docs/`, siehe unten), ein Kopierschritt entfällt.
   **Hochgeladen am 2026-11-08** vom Nutzer mit `python tools/publish.py --publish`, von Commit 8356c7db: alle 60
   Crates in 0.1.0, von 12:18 bis 21:56 Uhr. Die ersten zwei Starts brachen bei der ersten Crate nach wenigen
   Sekunden ab (Exit 101; Cargos Ausgabe stand damals nicht im Log, `publish.py` schreibt sie seitdem mit), der
   dritte lief durch.
3. Prüfen, ob die Dokumentation auf docs.rs baut und eine Einstiegsseite zeigt. Vorbereitet am 2026-11-08 (Antwort
   „Ja, vorbereiten“): Jedes veröffentlichte Manifest nennt in `[package.metadata.docs.rs]` seine Ziele, sonst baute
   docs.rs seine fünf Standardziele, darunter macOS und 32-Bit-Windows. Die vier von JFLib für die Bibliothek; nur
   Windows und Linux für `cas`, `datastore`, `netio`, `update` (dort hat `plat` keine Dateien und kein Netz) und die
   Module; `jflib`, `rt`, `plat`, `ui` und `gpu` mit `features = ["std"]`, damit `plat::std_start` erscheint und
   Linux den glibc-Build zeigt, den Programme mit Fenster haben (ohne ihn fehlten dort `plat`s GPU-Ausgabe).
   `test_devkit` prüft die Tabelle, `scaffold.py` schreibt sie in neue Crates. Die Seite von `jflib` ist seine
   README, `jflib::guide` die Anleitung (`docs/GUIDE.md`, nur in der Doku, ihre Links führen auf GitHub `main`).
   `python tools/crates_accept.py --targets docs` baut die Doku jeder Crate aus ihrem Paket, wie docs.rs es tut:
   offline, Nightly, `DOCS_RS=1`, `--cfg docsrs`, Ziele und Features aus dem Manifest; es installiert nie selbst
   eine Toolchain. Ergebnis mit Rust 1.98: alles baut, der längste Build (die Fassade aus dem Leeren) bleibt weit
   unter den 15 Minuten von docs.rs, höchstens 25 kB Log je Crate (docs.rs behält 102,4 kB). Offen: rund 560
   Warnungen von rustdoc (meist `a[i]` als kaputter Link gelesen, `Vec<u8>` als HTML), sie stören den Bau nicht.
   Gefunden dabei: `ui` hatte in Linux-Programmen mit `std` keine GPU-Ausgabe (CR6b, behoben am 2026-11-08).
   Nach dem Upload (2026-11-08, `https://docs.rs/crate/NAME/0.1.0/status.json`): docs.rs hat die Doku aller 59
   Bibliotheken gebaut; `cargo-jflib` ist ein reines Programm, docs.rs zeigt dort „not a library“ und die README.
4. Die Hinweise „bis die Crates auf crates.io sind: `cargo install --path lib/cargo_jflib`“ aus `README.md` und
   `docs/GUIDE.md` nehmen. Erledigt am 2026-11-08; der Git-Tag `v0.1.0` steht auf 8356c7db.

Die Version: 0.1.0, entschieden vom Nutzer am 2026-11-08 („für cargo natürlich 0.1.0“; ein „Version 1.0“
davor hatte ich wörtlich genommen und zurückgenommen). Das interne `[0.1.0] - 2026-10-20` war nie veröffentlicht und
ohne Git-Tag: Der Changelog führt es mit allem seither zu `[0.1.0] - 2026-11-08` zusammen, die API-Basis
`docs/api/0.1.0.txt` ist der heutige Stand (`api-diff` zählt ab da). Es gilt die rechte Spalte von
`docs/VERSIONING.md`: solange 0.x, zählt MINOR die inkompatiblen Änderungen (0.2.0), PATCH alles andere. Der Git-Tag
`v0.1.0` kommt auf den Commit, der hochgeladen wird; liegt der Upload nicht am 2026-11-08, das Datum im Changelog
nachziehen.

Die Doku im Paket der Fassade: `lib/jflib/docs/GUIDE.md` und `API.md` liegen seit 2026-11-08 als Kopien in Git,
damit `cargo publish --workspace` sie aus jeder Kopie mitnimmt. Seit 2026-12-05 sind ihre relativen Links auf den
eigenen Ordner umgerechnet (`../lib/x.rs` wird `../../../lib/x.rs`, `VFS.md` wird `../../../docs/VFS.md`, ein Link
auf die jeweils andere Kopie bleibt; `rebase_links` in `tools/crates_accept.py`), vorher führten sie ins Leere.
`tools/gendoc.py` schreibt beide API.md, `python tools/crates_accept.py --template` die Anleitung, `build_rs.py check`
vergleicht. `lib/jflib/build.rs` macht für `jflib::guide` auf docs.rs aus den Links der Kopie GitHub-Adressen; es liest
Markdown wie `rebase_links` (seit 2026-12-13 auch Titel, `<Pfade>` und Definitionen `[name]: pfad`, nie in Code), und
`FacadeDocsTest` in `tools/tests/test_devkit.py` prüft, dass beide dieselben Links finden. Die Zeile `/lib/jflib/docs` in `.gitignore` ist damit überholt, sie stört aber nicht (die beiden
Dateien sind mit `git add -f` aufgenommen); sie fällt weg, sobald `.gitignore` ohnehin geändert wird.

Die Namen `jflib`, `jflib-rt` und `jflib-ui` waren am 2026-11-04 noch frei. Reserviert ist damit nichts.

**README und CHANGELOG je Crate (entschieden vom Nutzer am 2026-11-13, für 0.2.0):** Mit 0.1.0 hatten nur
`jflib`, `cargo-jflib`, `agent_core` und `doc_view` eine README, keine Crate einen eigenen Changelog. Dagegen
entschieden hatte niemand: Der Plan sah nur die README der Fassade vor, weil allein `jflib`, `jflib-build` und
`cargo-jflib` etwas versprechen (`docs/VERSIONING.md`). Der Nutzer will für jede Crate eine von Hand geschriebene
README („ein richtiger Text, nicht nur eine technische Liste“, nicht generiert) und einen eigenen `CHANGELOG.md`:
Auf crates.io soll man direkt sehen, was die Crate ist und was im letzten Update neu oder behoben ist. crates.io
zeigt nur die README, deshalb hat jede README einen Abschnitt `## What's new in X.Y.Z`, der den Changelog in ein
paar Sätzen zusammenfasst und auf docs.rs verlinkt. Die Einträge der Crate-Changelogs sind aus Sicht der Crate
neu geschrieben (aus `[Unreleased]` des großen Changelogs, auch aus Einträgen anderer Bereiche, und den Commits
seit `v0.1.0`); der große `CHANGELOG.md` bleibt das Gesamtbild. Für 0.1.0 steht in jeder Crate nur „First release
on crates.io“, `jflib-style-netlab` hat sein eigenes 0.1.0 vom 2026-11-10. Werkzeug: `build_rs.py changelog
--crate`, `release` schneidet alle Changelogs und verweigert eine README mit veralteter „What's new“,
`build_rs.py check` und `tools/publish.py` prüfen beides (`tools/changelog.py`, `crate_doc_problems`), `build_rs.py
new --lib` legt einen Changelog und einen README-Rahmen an, den `check` ablehnt, bis er geschrieben ist. Die Regeln
für die Texte stehen in `docs/VERSIONING.md`, „Each crate's README and changelog“; `lib/rt`, `lib/img_png` und
`lib/ui` waren die Muster.

**CI (2026-11-08, auf Wunsch des Nutzers):** `.github/workflows/crates.yml` läuft bei jedem Push auf `main`, bei
Pull Requests, montags und von Hand. `check`: `cargo check` der Fassade für die vier Ziele mit und ohne `std`, mit der
versprochenen `rust-version` (1.98) und mit dem neuesten stable, dazu die Crates außerhalb der Fassade (`modrt`,
`modplat`, `installer`, `appimagert`). `tools`: die Tests von `jflib-build` und `cargo-jflib` unter Linux und Windows.
`docs`: `crates_accept.py --targets docs` mit Nightly wie docs.rs. Kein Job für die neuesten Versionen der Crates von
außen, sie sind genau festgelegt. Die Apps baute CI damals nicht; seit 2026-12-28 baut und testet sie `suite.yml` unter Linux und Windows.

## Reihenfolge

```text
CR0 -> CR1 -> CR2   lokal kompatibel, das Ziel für jetzt
              CR3   nur noch ein Bausystem
              CR4, CR5   vor dem Crate-Release, unabhängig voneinander
              CR6   Apps mit std, vor dem Crate-Release
              CR7   mit eigener Zusage
```

Die Punkte von CR0 lassen sich parallel bearbeiten. CR1 und CR3 berühren `build_rs.py` an vielen Stellen und sollten
nicht neben anderer Arbeit an dieser Datei laufen.

## Risiken

| Risiko | Stand | Umgang |
| --- | --- | --- |
| Laufzeitprüfungen ändern das Verhalten | Cargos Dev-Profil schaltet `overflow-checks` und `debug-assertions` ein, `build_rs.py` nicht. Mit ihnen bleibt `template` in Web mit Threads leer, die Android-`.so` wird 23 % größer | beide in den Profilen abschalten; **zusätzlich klären, welche Prüfung auslöst, das kann ein echter Fehler in der Bibliothek sein** |
| Zwei Bausysteme von CR1 bis CR3 | Tests laufen über `rustc`, Nutzer bauen über Cargo | `crates_accept.py`, CR3 nicht lange aufschieben |
| Pfade im Programm | Ein Cargo-Release enthält `C:\Users\…` aus den Panic-Orten, die Vorlage 238-mal. `--remap-path-prefix` entfernt sie im Test vollständig, `trim-paths` ist nicht stabil | `cargo jflib` setzt den Schalter; das README der Fassade nennt ihn |
| Module | gebaut und mit denselben Exporten, aber nicht geladen; die Kopien in `modules/modrt/shared` können auseinanderlaufen | in CR3 mit PaintCraft testen, Prüfung aus CR0 |
| `img_jxl_enc` für Wasm | braucht allein 1468 s bei `opt-level` 1, bei 2 und im Release über 900 s (dort abgebrochen), bei 0 samt Abhängigkeiten 397 s. Ohne ihn dauert der erste Web-Build 88 s | auf Web aus der Fassade nehmen; die Ursache ist nicht geklärt |
| `panic = "abort"` fehlt | ein nacktes `cargo new` baut nicht, nur mit eigener Meldung gelöst | `cargo jflib new` schreibt es, `README.md` nennt es zuerst |
| Offene Worktrees | Konflikte vor allem bei `lib/script`, den Assets und `build_rs.py` | CR0 und CR1 getrennt committen, damit sich Worktrees schrittweise anpassen können |
