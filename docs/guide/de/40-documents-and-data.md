# 40. PDF, Tabellen, Zeichnungen und andere Dateien

JFLib kann mit verbreiteten Dokumentformaten umgehen: PDF, Excel, CSV, DXF, Visio, JSON und XML. Die Crates dafür kommen
mit `jflib` wie alles andere. Zum Lesen und Schreiben brauchen sie weder Fenster noch GPU. Außerdem begrenzen sie, wie viel Zeit
und Speicher eine präparierte Datei kosten kann.

## Das erste PDF schreiben

```rust
use jflib::{pdf, plat};

let mut doc = pdf::Document::new();
let page = doc.add_page(pdf::A4.0, pdf::A4.1); // Punkte, 1/72 Zoll
let font = doc.add_font(font_bytes, 0)?;       // eine .ttf, .otf oder ein Schnitt aus einer Sammlung
doc.canvas(page, pdf::Origin::TopLeft).text(font, 12.0, 50.0, 60.0, "Hello");
let bytes = doc.write()?;
if !plat::write_file("documents://hello.pdf", &bytes) {
    // nicht gespeichert: etwa keine Berechtigung oder kein Platz
}
```

1. `add_page` fügt eine Seite in A4 hinzu. Größen in einem PDF sind Punkte, 1/72 Zoll.
2. `add_font` bettet eine Schrift ein. Die Zahl wählt den Schnitt, wenn die Datei eine Sammlung aus mehreren ist.
3. `text` schreibt „Hello“ in Größe 12. Die Grundlinie beginnt 50 Punkte vom linken und 60 vom oberen Rand.
4. `write` gibt die fertige Datei als Bytes zurück, und `write_file` speichert sie in den Dokumenten des Benutzers.
   Es gibt `false` zurück, wenn das scheitert.

Hat die App eine Datei `PERMISSIONS`, braucht der letzte Schritt darin die Zeile `fs.write $DOCUMENTS/**`.

> **Hinweis:** Unter Android und im Browser ist `documents://` ein privater Ordner der App. Soll der Benutzer die Datei dort
> bekommen, speichere sie über den Dateidialog ([Kapitel 7](07-dialogs-and-windows.md)).

## Die richtige Crate finden

| Du möchtest | Crate | README |
|---|---|---|
| ein PDF schreiben, lesen, anzeigen oder ändern | `jflib::pdf` | [pdf](../../../lib/pdf/README.md) |
| Excel-Arbeitsmappen und CSV-Dateien lesen oder schreiben | `jflib::sheet_io` | [sheet_io](../../../lib/sheet_io/README.md) |
| DXF-Zeichnungen lesen | `jflib::dxf` | [dxf](../../../lib/dxf/README.md) |
| ein Diagramm nach Art von Visio modellieren | `jflib::diagram_core` | [diagram_core](../../../lib/diagram_core/README.md) |
| Visio-Dateien lesen oder schreiben | `diagram_io` | [diagram_io](../../../lib/diagram_io/README.md) |
| ein Diagramm zeichnen | `diagram_view` | [diagram_view](../../../lib/diagram_view/README.md) |
| mit JSON, XML oder alten Textkodierungen arbeiten | `jflib::formats` | [formats](../../../lib/formats/README.md) |

Jede README enthält Beispiele und nennt, was unterstützt wird.

## Was die Crates können

| Crate | Einzelheiten |
|---|---|
| `pdf` | Vektor-PDFs Seite für Seite, mit `Document` und `Canvas`. Sie füllt auch Formulare aus und ändert und verschlüsselt vorhandene Dateien. |
| `sheet_io` | Dateien kommen als typisierte Tabellen herein und gehen so wieder hinaus. Formeln werden nicht berechnet. |
| `dxf` | DXF in ASCII, R12 bis 2018. `render2d::dxf` legt eine Zeichnung in eine Szene. |
| `diagram_core` | das Modell eines Diagramms mit seinen Formeln |
| `diagram_io` | die VSDX-Familie, lesend und schreibend |
| `formats` | JSON, typisierte JSON-Einträge, ein begrenzter Teil von XML und die Textkodierungen des Webs und alter Dateien |
