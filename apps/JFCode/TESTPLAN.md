# JFCode: Übergabe für Windows und macOS

Stand 2026-12-29, Zweig `claude/vibrant-fermat-6p4yw5`. JFCode und das neue Terminal sind in einer Cloud-Umgebung unter
Linux entstanden. Dieser Plan sagt, was auf einem echten Windows-PC und einem echten Mac noch zu prüfen ist. Er ist für
dich oder für eine Claude-Sitzung auf dem Rechner geschrieben. Ergebnisse kommen in Abschnitt 6.

## 1. Was schon geprüft ist

| | Linux | Windows | macOS |
|---|---|---|---|
| Übersetzt | ja | ja | ja (Apple Silicon) |
| Selbsttests, Oberfläche (`.uis`) | ja | ja | ja |
| Pseudoterminal (`plattest --test pty`) | ja | ja | ja |
| Terminal in JFCode, mit Skripten | ja, mit vim, top, less | ja, `cmd.exe`, PowerShell 5.1, vim | ja, zsh, vim |
| Echtes Fenster | X11 (Xvfb) | öffnet und schließt | öffnet und schließt |
| Echte Tastatur und Maus | nein | nein | nein |
| Debugger für Rust, `rust-analyzer` | lldb-dap 18, gdb 15 | nein (Abschnitt 6) | nein (Abschnitt 6) |

Einen Teil davon prüft GitHub:

* **Windows** (`suite.yml`, läuft mit jedem Push des Pull Requests): `plattest --test pty` und die `.uis`-Skripte von
  JFCode und `termtest` auf Windows Server 2025.
* **macOS** (`apple.yml`, startet nur von Hand): `plattest --test pty` auf einem Mac mit Apple Silicon und einem mit Intel.
  Auf GitHub unter „Actions“, „Apple“, „Run workflow“ diesen Zweig wählen, oder
  `gh workflow run apple.yml --ref claude/vibrant-fermat-6p4yw5`.

**Sieh zuerst dort nach**: Was rot ist, kommt vor allem anderen.

## 2. Einrichten

Nötig sind Rust über rustup, Python 3.11 oder neuer und Git; unter Windows die Visual Studio Build Tools, auf dem Mac die
Kommandozeilenwerkzeuge von Xcode (README, „Prerequisites“).

Windows (PowerShell):

```powershell
git fetch origin claude/vibrant-fermat-6p4yw5
git switch claude/vibrant-fermat-6p4yw5
python build_rs.py app JFCode --target win
.\build\win\JFCode.exe .
```

macOS (Apple Silicon):

```sh
git fetch origin claude/vibrant-fermat-6p4yw5
git switch claude/vibrant-fermat-6p4yw5
python3 build_rs.py app JFCode --target mac
build/mac/JFCode .
```

## 3. Automatische Tests

Jeder Befehl muss ohne `FAIL` enden. `win` auf dem Mac durch `mac` ersetzen, `python` durch `python3`.

| Befehl | Was er prüft |
|---|---|
| `python build_rs.py test plattest --target win` | das Pseudoterminal in `pty.uis`: Größe, Tasten, Ende, Auflegen |
| `python build_rs.py test termtest --target win` | den Bildschirm: Steuerfolgen, Umbruch, Tasten, Maus, Auswahl; auf dem Mac `vt_mac.uis` |
| `python build_rs.py test JFCode --target win` | die Oberfläche und die Selbsttests |
| `python apps/JFCode/tests/native.py` | den Debugger mit `lldb-dap` oder `gdb`, `rust-analyzer` und git, soweit installiert |
| `python apps/termtest/tests/vt_ref.py` | nur Mac, nur mit `tmux`: 315 Eingaben gegen tmux |

## 4. Von Hand

Terminal öffnen: Menü „Terminal“, „Neues Terminal“.

### Beide Systeme

1. **Shell:** Prompt erscheint, Tippen ohne Verzögerung, Umlaute, Pfeil hoch holt den letzten Befehl, Tab vervollständigt.
2. **Sonderzeichen auf deutscher Tastatur:** `@ [ ] { } | \ ~ €` kommen genau einmal an.
3. **Abbrechen:** ein langer Befehl (`ping`, `sleep 60`) endet mit Strg+C (Mac: ctrl+C), der Prompt kommt zurück.
4. **Vollbildprogramm:** `vim`, `less` oder `top` zeichnen richtig und nehmen Pfeiltasten und Esc an; nach dem Beenden
   steht der alte Inhalt wieder da.
5. **Größe:** Panel und Fenster ziehen, während `vim` läuft und während nur der Prompt steht: keine Reste, keine
   doppelten Zeilen, kein Absturz.
6. **Viel Ausgabe:** ein großer Baum (`dir /s` oder `ls -lR /`) läuft durch, das Fenster bleibt bedienbar.
7. **Maus:** ziehen, Doppel- und Dreifachklick wählen aus, Kopieren und Einfügen, Rechtsklick zeigt das Menü, das Mausrad
   blättert zurück.
8. **Strg+Klick** (Mac: Befehlstaste) auf `src/main.rs:12:5` öffnet die Datei in Zeile 12.
9. **Ende:** `exit` schließt das Terminal. Danach JFCode schließen, während im Terminal etwas läuft: Es bleibt kein Prozess
   zurück (Task-Manager, Aktivitätsanzeige), und das Fenster schließt ohne spürbares Warten.
10. **Debugger:** in einem Cargo-Projekt F9 auf eine Zeile, F5, F10; Variablen und Aufrufliste stimmen.
11. **Ohne Terminal:** Ordner öffnen, Suche, Git-Ansicht, hell und dunkel, 150 % Skalierung oder Retina.

### Nur Windows

1. PowerShell startet als Voreinstellung (`pwsh`, sonst `powershell`); mit der Einstellung „Shell“ auch `cmd.exe` und
   `wsl.exe`. Farben von PSReadLine sind lesbar, hell und dunkel.
2. JFCode einmal aus dem Explorer starten und einmal aus einer Konsole mit umgeleiteter Ausgabe
   (`.\build\win\JFCode.exe . > log.txt`): In beiden Fällen steht die Ausgabe der Shell im Terminal, nicht in `log.txt`.
3. Strg+V fügt ein, Strg+C kopiert mit Auswahl und bricht ohne Auswahl ab.
4. Wenn Git nicht installiert ist: Beim Öffnen eines Ordners erscheint ein Hinweis, alles andere arbeitet.

### Nur macOS

1. Die ctrl-Taste macht Steuerzeichen (ctrl+C, ctrl+A, ctrl+R), die Befehlstaste bleibt bei JFCode (⌘W schließt den Tab,
   ⌘C und ⌘V kopieren und fügen ein, ⌘F sucht).
2. Option tippt Zeichen (deutsch: Option+L ist `@`, Option+7 ist `|`) und schickt kein Escape.
3. Die Shell ist eine Login-Shell: `echo $PATH` enthält Homebrew. Start auch als Programm aus dem Finder prüfen.
4. Rücktaste nach `ü` löscht genau ein Zeichen (auch in `cat`).
5. F5 findet `lldb-dap` aus Xcode ohne Einstellung.

## 5. Wo Fehler am wahrscheinlichsten sind

Diese Stellen konnte hier niemand ausführen:

| Stelle | Warum |
|---|---|
| `lib/plat/process_win.rs`, `Tty::resize` | Wine 9 kennt `ResizePseudoConsole` nicht, der Aufruf ist nie gelaufen |
| `lib/plat/process_win.rs`, `spawn_tty`: `STARTF_USESTDHANDLES` | nur gesetzt, wenn JFCode selbst Standard-Handles hat; Wine verhält sich dabei anders als Windows |
| `lib/plat/process_win.rs`, `Console::close` und `Drop` | `ClosePseudoConsole` wartet vor Windows 11 24H2, bis jemand die Ausgabe liest: Hänger beim Schließen wären hier zu suchen |
| `lib/plat/process_apple.rs`, `spawn_tty` | `/bin/sh` öffnet das Terminal und wird dann zum Programm (`ATTACH`); ob die Sitzung ihr Terminal bekommt, zeigt „Strg+C beendet“ in `pty.uis` |
| `lib/plat/process_apple.rs`, `Reader::read` | wartet mit `select`; das Ende soll mit der Shell kommen, auch wenn ein Hintergrundprozess bleibt |
| `lib/ui/vt_view.rs`, `key_bytes` | Zuordnung von ctrl, Option und Befehlstaste auf dem Mac |

Bekannte Grenzen, keine Fehler: Strg+Klick sucht relative Pfade unter Windows und macOS vom Startordner des Terminals aus,
nicht vom aktuellen; keine Bilder im Terminal; ein Programm im Debugger kann nichts einlesen; Rattle ist mit keinem echten
Compiler geprüft.

## 6. Ergebnisse

Hier eintragen: Datum, System mit Version, was geprüft ist, was scheiterte (Befehl, Erwartung, Befund).

### Windows 11 Pro (10.0.26300), 2026-12-29

Gelaufen: `plattest` 55 von 55, `termtest` 14 von 14, `JFCode` 10 von 10. Dazu das Terminal in JFCode mit Skripten statt
Tastatur (`cmd.exe`, PowerShell 5.1): Umlaute und Sonderzeichen, Strg+C, Verlauf, Tab, vim mit Größenänderung und dem alten
Inhalt danach, `dir /s`, `exit`; beim Schließen mit laufendem `ping` bleibt kein Prozess zurück. Die Ausgabe der Shell steht
im Terminal, auch wenn die von JFCode umgeleitet ist. Wie schnell viel Ausgabe durchläuft, sagt der Lauf nicht: Der Rechner
war ausgelastet, und dieselbe Ausgabe stockte auch in einem Pseudoterminal ohne JFCode.

* **Behoben:** Strg+C tat nichts, wenn JFCode selbst mit „Strg+C ignorieren“ gestartet war (von Skripten und manchen
  Startern); Windows vererbt das. `spawn_tty` nimmt es für den Start zurück und stellt es danach
  wieder her, `pty.uis` prüft beides.
* **Behoben:** `git status` und `git diff` von JFCode schrieben nebenbei den Index. Endete JFCode mittendrin, blieb
  `.git/index.lock` liegen und kein git-Befehl ging mehr; auch im Betrieb störten sich beide. Jetzt mit
  `--no-optional-locks`, `check.uis` prüft es.
* **Offen, Debugger:** Das `lldb-dap` von LLVM braucht `python311.dll`, auf dem Rechner ist nur Python 3.13; auch mit
  einem geliehenen Python 3.11 stürzt es ab (`0xC0000409`), ebenso ohne JFCode. JFCode meldete nur „Der Debug-Adapter hat
  sich beendet (Code -1073741515)“; jetzt sagt es dazu, dass eine DLL fehlt (auf Windows noch nicht gesehen).
* **Offen, `rust-analyzer`:** nicht installiert (`rustup component add rust-analyzer`).
* **Behoben:** Startete der Sprachserver nicht, stand hinter seinem Namen in der Statusleiste ein leeres Kästchen: `✕`
  fehlt in der Schrift, jetzt steht dort `×`.

### macOS 27.2.1, Mac mini M2, 2026-12-29

Gelaufen: `plattest` 54 von 55, `termtest` 13 von 13 (mit `vt_mac.uis`), `JFCode` 10 von 10. Dazu das Terminal in JFCode mit
Skripten: zsh als Login-Shell, Sonderzeichen, Rücktaste nach `ä`, vim mit Größenänderung, `ls -lR`, Klick mit Befehlstaste auf
`src/main.rs:12:9`; beim Schließen mit laufendem `yes` bleibt kein Prozess zurück.

* **Behoben:** Ein Terminal zu schließen, in dem gerade etwas schreibt, hielt JFCode für immer an: Die Shell wartet am Ende,
  bis ihre Ausgabe gelesen ist, und `Drop for Tty` wartete auf die Shell. `pty.uis` prüft es.
* **Behoben:** `termtest` wurde für den Mac gar nicht gebaut (`TARGETS`), `vt_mac.uis` lief also nie.
* **Offen, Debugger:** JFCode findet `lldb-dap` aus Xcode, aber der Entwicklermodus des Macs ist aus und `lldb` darf über
  SSH nichts anhalten. Einmal `sudo DevToolsSecurity -enable`, dann `native.py`.
* **Offen, `rust-analyzer` und `vt_ref.py`:** nicht installiert (`rustup component add rust-analyzer`; `tmux`).
* **Schon vorher, nicht aus diesem Zweig:** `plattest/taskbar.uis` erwartet auf jedem System außer Windows das Verhalten von
  Linux und scheitert deshalb auf dem Mac.

### Noch von Hand, beide Systeme

Echte Tasten auf der deutschen Tastatur (AltGr, Option), auf dem Mac die ctrl-Taste (sie hat in Skripten keinen Namen), Maus
mit Auswahl und Rad, Ziehen am Fensterrand, Start aus dem Explorer und aus dem Finder, 150 % und Retina.

## 7. Für eine Claude-Sitzung auf dem Rechner

Diesen Text in die Sitzung geben:

> Lies `apps/JFCode/TESTPLAN.md` auf dem Zweig `claude/vibrant-fermat-6p4yw5` und arbeite ihn für dieses System ab. Sieh
> zuerst nach, was in der CI des Pull Requests rot ist. Lass dann Abschnitt 3 laufen und prüfe aus Abschnitt 4, was du
> selbst bedienen kannst; den Rest gib mir als kurze Liste zum Ausprobieren. Einen klaren, kleinen Fehler darfst du beheben,
> mit einem Test dazu; alles andere beschreibst du nur. Trag das Ergebnis in Abschnitt 6 ein, committe auf diesem Zweig und
> frag mich, bevor du pushst oder etwas installierst.

* Arbeiten Windows und Mac gleichzeitig, vor jedem Commit `git pull --ff-only`, damit sich die beiden nicht überholen.
* Nie `git init`, nie die alte Geschichte (Wurzel `2e0b359`) holen oder pushen, nie auf `main` pushen.
* Einstellungen des Systems, die für einen Test geändert werden, danach zurückstellen.
