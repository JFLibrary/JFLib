# 16. Mehrere Programme pro App, eigene Crates der App

Ein App-Ordner in diesem Repository baut aus `src/main.rs` ein Programm mit Fenster. Manchmal braucht eine App mehr: einen
Server, ein Kommandozeilenwerkzeug, einen Hintergrunddienst. Dieses Kapitel zeigt, wie du solche Programme hinzufügst, wie
sie Code teilen und wie eines davon zum Systemdienst wird. In einer eigenen App nimmst du `[[bin]]` von Cargo statt
`BINS`.

## Ein weiteres Programm hinzufügen

Schreib je Programm eine Zeile in die Datei `apps/NAME/BINS`. Das sind die Zeilen von BackupCraft:

```text
bc-server   server/main.rs   cli
bc-agent    agent/main.rs    cli
bcctl       ctl/main.rs      cli
```

| Spalte | Bedeutung |
|---|---|
| 1 | der Name des Programms |
| 2 | seine Startdatei |
| 3 | `cli` für ein Konsolenprogramm ohne Style oder `gui` |

Die Programme werden zusammen mit der App gebaut, als `build/<target>/bc-server[.exe]`. `tools/package.py` packt sie neben
das Programm mit dem Fenster. Mit `--bin` startest du eines davon:

```sh
python build_rs.py run BackupCraft --bin bc-server -- --data D
```

## Code zwischen den Programmen teilen

Gemeinsamer Code kommt in eine Crate, die nur zu dieser App gehört: `apps/NAME/crates/<crate>/lib.rs`. So eine Crate wird
wie eine Crate der Bibliothek gebaut, geprüft und gelinkt. Sie braucht `#![no_std]` und `#![forbid(unsafe_code)]`. Ihre
Abhängigkeiten sind die Crates, die ihr Quelltext nennt.

## Was die Programme einer App gemeinsam haben

| Teil | Woher er kommt |
|---|---|
| der Name der App für ihre Ordner | `config://` und die übrigen |
| die Assets | `app://` |
| das Manifest | `apps/NAME/PERMISSIONS` oder `apps/NAME/PERMISSIONS.<bin>` für ein einzelnes Programm |

Mehr über das Manifest steht in [PERMISSIONS.md](../../PERMISSIONS.md), „Every program of the app“.

## Ein Konsolenprogramm schreiben

Ein Konsolenprogramm beginnt mit `rt::main!(run())` statt mit `ui::main!`. Das Makro richtet das Manifest ein, bevor `run`
läuft.

| Funktion | Zweck |
|---|---|
| `plat::args()` | alle Argumente |
| `plat::arg_value` | der Wert eines Arguments |
| `plat::write_stdout`, `write_stderr` | Ausgabe |

## Einen Hintergrunddienst schreiben

`plat::service::run_service(name, run)` führt deine Funktion `run` als Dienst aus. Unter Windows arbeitet sie unter der
Dienststeuerung (Service Control Manager). Sonst ist das Programm ein normaler Prozess.

| Funktion von `plat::service` | Bedeutung |
|---|---|
| `install`, `uninstall` | den Windows-Dienst oder die systemd-Unit eintragen oder entfernen |
| `start`, `stop` | ihn starten oder anhalten |
| `state` | sein aktueller Zustand |
| `stop_requested()` | wahr, wenn das Programm aufhören soll. Frag es in deiner Arbeitsschleife regelmäßig ab. |

Unter macOS ist der Dienst ein launchd-Daemon. Android kennt keine Systemdienste für Apps, deshalb antworten `install`,
`uninstall`, `start` und `stop` dort mit einem Fehler.

> **Hinweis:** Nur die Dienstverwaltung von Windows setzt `stop_requested()` und lässt dem Programm dann 20 s Zeit. Unter Linux
> beendet systemd das Programm mit SIGTERM, ohne dass `run` davon erfährt. Halte deine Daten so, dass sie das jederzeit
> überstehen.
