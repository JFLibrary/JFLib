# 29. Skripte: `script` (Compiler und VM)

JFScript ist die Skriptsprache von JFNetworker. Du kannst sie auch in deine eigene App einbauen, zum Beispiel damit
Benutzer Skripte dafür schreiben. Die Dateien enden auf `.jfs`. Seit dem 9. November 2026 hat die Sprache ein eigenes Repository:
[JFLibrary/JFScript](https://github.com/JFLibrary/JFScript).

## JFScript in eine App einbauen

Die Crate heißt `jfscript`, und du benutzt sie als `script`. Nenne das Repository in deiner `Cargo.toml`:

```toml
[dependencies]
script = { package = "jfscript", git = "https://github.com/JFLibrary/JFScript" }
```

## Über die Sprache nachlesen

Die Seite [docs/LANGUAGE.md](https://github.com/JFLibrary/JFScript/blob/main/docs/LANGUAGE.md) beschreibt:

* den Compiler und die VM. Die VM zählt Treibstoff (fuel), eine Grenze dafür, wie viel ein Skript ausführen darf.
* die Standardbibliothek und Module
* die Host-Schnittstelle, über die ein Skript deine App aufruft
* die Debug-Schnittstelle und die Sprachdienste für einen Editor

## Skripte in deiner App bearbeiten

Die Seite des Editors bleibt in JFLib:

| Was | Wo |
|---|---|
| Farben für `.jfs` | `Highlighter::jfs()`, siehe [Kapitel 28](28-text-editors.md) |
| die Sprachdienste von JFScript in `ui.code_editor_with` | die Beispiel-App `apps/editortest` |

## Details: nur eine Laufzeit

JFScript nennt `jflib-agent-core` von crates.io. Der Workspace von JFLib nimmt diese Crate von sich selbst, über
`[patch.crates-io]` in der `Cargo.toml`. So linkt `editortest` nur eine Laufzeit.
