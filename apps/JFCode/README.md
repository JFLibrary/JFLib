# JFCode

Ein Code-Editor im Aufbau von VSCode, im Look des NetLab-Styles, ganz mit JFLib gebaut (`no_std`, keine Webtechnik):
links Aktivitätsleiste und Seitenleiste, in der Mitte ein oder zwei Editorgruppen mit Tabs, unten Probleme, Ausgabe,
Debugkonsole und Terminal, dazu Befehlspalette und Statusleiste. Oberfläche auf Deutsch und Englisch, hell und dunkel.

![JFCode mit angehaltenem JFScript-Programm](../../docs/images/readme/jfcode-dark.png)

```sh
python build_rs.py app JFCode                  # build/win/JFCode.exe, build/linux/JFCode
build/linux/JFCode ORDNER [DATEI ..]           # der Ordner im Explorer, die Dateien in Tabs
build/linux/JFCode --check                     # die Selbsttests ohne Fenster
```

## Sprachen

| Sprache | Farben | Was der Editor dazu kann |
|---|---|---|
| JFScript (`.jfs`) | ja | Vervollständigung, Hover, Signaturen, Prüfung beim Tippen, Definition, Umbenennen, Formatieren, Faltung, **Debugger in der App** |
| Rust (`.rs`) | ja | mit `rust-analyzer`: Vervollständigung, Hover, Fehler, Definition, Umbenennen; `rustfmt`; cargo-Aufgaben; **Debugger** über LLDB oder GDB |
| Rattle (`.rt`), AnTT (`.antt`) | ja | AnTT-Farben in `requires`, `ensures`, `ghost` und `prove!`, Erklärungen der Schlüsselwörter, Bausteine, Gliederung, Bazel-Aufgaben, Fehler des Compilers in „Probleme“ |
| UIS (`.uis`) | ja | Befehle mit Syntax und Erklärung, Prüfung beim Tippen („meinst du click?“), das Skript mit seiner App ausführen |
| Markdown, HTML | ja | Vorschau daneben (Strg+Umschalt+V), Gliederung |
| JSON | ja | Prüfung, Formatieren |
| C/C++, Python, JavaScript, CSS | ja | mit einem installierten Sprachserver (`clangd`, `pylsp`, `pyright`, `typescript-language-server`, `vscode-css-language-server`) wie Rust |
| TOML, INI, YAML, WAT, WGSL, Shell, Bazel, XML/SVG, Diff, Text | ja | Vervollständigung aus den Wörtern der Datei |

Bilder und Binärdateien öffnen in einer Bild- und einer Hex-Ansicht.

## Debuggen

F5 startet, was zur aktiven Datei passt; die Auswahl oben in „Ausführen und Debuggen“ geht vor. F9 setzt einen
Haltepunkt, Umschalt+F9 einen mit Bedingung, F10 / F11 / Umschalt+F11 sind Prozedurschritt, Einzelschritt und
Rücksprung. Variablen, Überwachung, Aufrufliste und Haltepunkte stehen in der Seitenleiste; die Debugkonsole wertet
Ausdrücke aus, und der Zeiger auf einem Namen zeigt seinen Wert.

* **JFScript** läuft in der App selbst (`src/debug/jfs.rs`), mit `print`, `log`, `now`, `rand`, `config`, `timer`,
  `disk` (im Speicher) und `import` wie im Runner `jfs`. Eine Endlosschleife hält das Fenster nicht auf.
* **Native Programme** laufen über das Debug Adapter Protocol (`src/debug/dap.rs`): der erste installierte Adapter von
  `lldb-dap`, `codelldb` und `gdb` (ab 14), oder der aus `JFCODE_ADAPTER`. Ein Cargo-Paket wird vorher gebaut. Hat
  `[profile.dev]` kein `debug`, baut JFCode mit Debuginformationen nach `target/jfcode-debug`.

Eigene Konfigurationen stehen in `.jfcode/launch.json` (oder `.vscode/launch.json`), eigene Aufgaben in
`.jfcode/tasks.json`:

```json
{"configurations": [{"name": "Zähler", "program": "${workspaceFolder}/zaehler.jfs", "args": ["eins"], "stopOnEntry": false}]}
```

```json
{"tasks": [{"name": "Bauen", "program": "make", "args": ["-j8"], "cwd": "src", "group": "build"}]}
```

## Terminal

Jedes Terminal ist eine echte Shell in einem Pseudoterminal (`Command::spawn_pty`) auf einem eigenen Bildschirm
(`ui.vt`): vim, less, top oder tmux laufen darin wie in jedem Terminal, Strg+C, Verlauf und Vervollständigung sind die der
Shell. Welche Shell startet, steht in den Einstellungen (leer: `$SHELL`, unter Windows PowerShell).

* Strg+Klick auf `src/main.rs:12:5` öffnet die Datei an der Stelle, auf eine Adresse den Browser.
* Alle Tasten gehören der Shell. JFCode behält Strg+Umschalt+… und Strg+Ö (Terminal ein und aus, US-Tastatur: Strg+`), dazu die F-Tasten,
  solange kein Programm den ganzen Bildschirm zeichnet. Auf dem Mac gehören die Kürzel mit der Befehlstaste JFCode und
  die mit der ctrl-Taste der Shell.
* Strg+Umschalt+C und Strg+Umschalt+V kopieren und fügen ein, Strg+F sucht, Umschalt+Bild auf blättert zurück.

## Was noch fehlt

* **Terminal:** keine Bilder (Sixel), und Programme kommen nicht an die Zwischenablage (OSC 52, mit Absicht). Aufgaben
  laufen in „Ausgabe“, nicht im Terminal; ein Programm im Debugger kann keine Eingaben lesen.
* **Editor:** keine mehrfachen Schreibmarken, kein Zeilenumbruch, keine Minimap (`ui.code_editor` hat sie nicht), keine
  regulären Ausdrücke in der Suche, keine Erweiterungen.
* **Rattle:** Es gibt keinen Sprachserver dafür, und Rattles Programme enthalten keine Zeilentabellen, ein Debugger kann
  also nicht in `.rt`-Dateien anhalten. Mit einem gebauten Rattle-Compiler ist JFCode nicht getestet.
* **HTML-Vorschau:** die Dokumentansicht von JFLib, ohne JavaScript.
* **Vervollständigung vom Sprachserver:** Der Editor wartet höchstens 180 ms auf die Antwort, sonst zeigt er die Wörter
  der Datei.
* **Sprachserver:** getestet nur mit `rust-analyzer`; die anderen sprechen dasselbe Protokoll.
* **Systeme:** getestet unter Linux (auch als echtes X11-Fenster). Das Windows-Programm läuft unter Wine (Selbsttests und
  Terminal), auf echtem Windows ist es nicht probiert. Für macOS ist der Code nur geprüft (`cargo check`).
  Was auf beiden noch zu prüfen ist, steht im [Testplan](TESTPLAN.md).

## Aufbau

`src/main.rs` nennt jede Datei. Eigene Threads haben nur der Beobachter des Ordners und jedes Pseudoterminal: Prozesse, Suche, Git,
Sprachserver und Debugger fragt ein Zeitgeber ab (`Code::tick` in `src/app.rs`), dessen Takt sich nach der Arbeit richtet.

## Tests

| Test | Prüft |
|---|---|
| `tests/check.uis` (`--check`) | Grammatiken, UIS-Prüfung (auch an den Skripten des Repositorys), Fehlererkennung, Protokolle, Git, Dateien und Kodierungen, eine Debugsitzung, kaputte Texte |
| `tests/debugger.uis`, `editor.uis`, `files.uis`, `names.uis`, `loss.uis`, `open.uis`, `tabs.uis`, `english.uis` | die Bedienung mit Maus und Tasten; `--copy` arbeitet auf einer Kopie des Ordners im Speicher |
| `tests/terminal.uis` | Shell und Aufgaben mit echten Programmen (Linux); den Bildschirm selbst prüfen `apps/termtest/tests/vt*.uis` und `vt_ref.py` (Vergleich mit tmux) |
| `tests/shots.uis` | die Bilder |
| `python apps/JFCode/tests/native.py` | Debugger mit LLDB und GDB, `rust-analyzer`, git; nicht in der Suite, weil es diese Programme braucht |
