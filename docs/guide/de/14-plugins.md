# 14. Plugins

JFLib veröffentlicht keine Plugin-ABI, also keine binäre Schnittstelle zwischen einer App und ihren Plugins. Eine App, die
Plugins will, legt ihre eigene fest. Die Bibliothek hilft ihr, sie sicher zu laden.

## Was die Bibliothek einem Host bietet

| Teil von `plat` | Was er tut | Quelltext |
|---|---|---|
| der Lader | prüft die Bibliothek eines Plugins, bevor er irgendetwas von ihrem Code ausführt | `lib/plat/win_lib.rs`, `linux_elfload.rs` |
| der Absturzschutz | umschließt die Aufrufe in diese Bibliothek und fängt einen Absturz dort ab | `lib/plat/plib.rs` |

[PERMISSIONS.md](../../PERMISSIONS.md), „Plugins“, erklärt, wie ein Host begrenzt, was seine Plugins dürfen.

## Ein Beispiel: JFPainter

JFPainter lädt Effekte, Dateitypen und Formen aus Plugins (DLL oder .so). Bis November 2026 hieß es PaintCraft und gehörte
zu diesem Repository. Heute liegen die Plugin-ABI, die Crate für Plugins in Rust und die Plugins selbst in
[seinem eigenen Repository](https://github.com/JFLibrary/JFPainter). Lies dort weiter:

* [`plugins/README.md`](https://github.com/JFLibrary/JFPainter/blob/main/plugins/README.md)
* [`docs/PLUGINS.md`](https://github.com/JFLibrary/JFPainter/blob/main/docs/PLUGINS.md)
