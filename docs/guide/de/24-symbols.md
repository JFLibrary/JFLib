# 24. Mehrfarbige Vektorsymbole

`ui::Symbol` zeichnet kleine Bilder mit mehreren Farben, scharf in jeder Größe. Beispiele sind Gerätesymbole, Knoten in
Diagrammen und die Kacheln einer Palette. Die Farben richten sich von selbst nach Hell, Dunkel und hohem Kontrast. Für
einfarbige Icons nimmst du `ui::paint_svg_icon`.

## Ein Symbol zeichnen

```rust
// einmal: die Zeichnung einlesen (tools/vsym.py schreibt sie aus SVG-Dateien)
let sym = Symbol::parse(art, [64.0, 48.0]);
// je Frame: die Palette des Themes für die Kategoriefarbe des Symbols (0xRRGGBB, heller Wert)
let pal = SymPalette::from_theme(ui, 0x4F7396);
// beim Rendern (ein Draw der Zeichenfläche): das fertige Bild aus dem Cache kopieren ...
self.cache.borrow_mut().draw(g, id, &sym, x, y, 64, &pal, 255);  // 64 px breit, deckend
// ... oder die Vektoren in jeder Größe und an Zwischenpositionen (ein gezoomtes Diagramm)
sym.paint(g, x as f32, y as f32, 2.0, &pal);                     // 2 px je Rastereinheit
```

`self.cache` ist ein `SymbolCache`. Er behält bis zu 256 fertige Bilder, eines je Id, Breite und Palette. Ein Symbol, das
breiter als 256 px ist, wird aus seinen Vektoren gezeichnet. Lege den Cache in eine `RefCell` neben die eingelesenen
Symbole, denn ein `Draw` bekommt nur `&self`. Der Code liegt in [`lib/ui/symbol.rs`](../../../lib/ui/symbol.rs).

## Farben sind Rollen

Ein Symbol nennt keine Farben, nur Rollen. `SymPalette` legt fest, welche Farbe eine Rolle hat. Ein Theme tauscht also nur
die Palette aus.

| Rolle | Name | Wofür |
|---|---|---|
| 0 | `SYM_INK` | Umrisse |
| 1 | `SYM_BODY` | das Gehäuse |
| 2 | `SYM_SHADE` | Teile des Gehäuses im Schatten |
| 3 | `SYM_SCREEN` | Bildschirme |
| 4 | `SYM_TINT` | die Farbe der Kategorie |
| 5 | `SYM_PORT` | Anschlüsse und dunkle Teile |
| 6 | `SYM_OK` | Status-LED: alles in Ordnung |
| 7 | `SYM_WARN` | Status-LED: Warnung |
| 8 | `SYM_CRIT` | Status-LED: kritisch |
| 9 | `SYM_HI` | Glanzlichter |

### Den Zustand eines Geräts zeigen

Ändere die Farbe einer Rolle: `pal.c[SYM_OK as usize] = ...`. Für ein Gerät ohne Strom bekommst du mit
`let pal = pal.powered_off();` eine Palette, in der LEDs und Bildschirme aus sind. Zeichne es mit der Deckkraft 115, das sind
45 %.

## Eigene Symbole in SVG zeichnen

Leg die SVG-Dateien nach `apps/NAME/icons/` und wandle sie um:

```sh
python tools/vsym.py apps/NAME
```

Das Werkzeug liest `apps/NAME/icons/*.svg` und schreibt
`apps/NAME/src/workspace/icons/symbols_data.rs`. Diese Datei enthält
`SYMBOLS: &[(&str, &str)]`, eine Liste aus Namen und Zeichnungen.

| Regel für das SVG | Einzelheiten |
|---|---|
| Raster | viewBox `0 0 64 48`, mit einem Rand von 2 Einheiten |
| Elemente | `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon` und `g`, mit beliebigem `transform`. `title`, `desc`, `metadata` und `style` werden übersprungen. Andere Elemente sind Fehler. |
| Reihenfolge | Ebenen werden in der Reihenfolge des Dokuments gezeichnet: erst das Gehäuse füllen, dann seine Details, dann der Umriss. |
| Füllung | Ein Element wird gefüllt, außer es hat `fill="none"`. |
| Linie | Ein Element bekommt eine Linie, wenn es einen `stroke` hat. |
| Farbwerte | Sie werden ignoriert. Sie sorgen nur dafür, dass die Datei in einem Betrachter richtig aussieht. |

Die `class` eines Elements nennt seine Rollen:

| Klasse | Bedeutung |
|---|---|
| `"body"`, `"tint"` | diese Rolle |
| `"body port"` | Füllung in der Rolle body, Linie in der Rolle port |

`apps/symboltest` zeigt jedes Symbol mit 32, 64 und 128 DIP, mit und ohne Strom, hell und dunkel (`tests/sheet.uis`).

## Details: die Syntax der Ebenen

Die Zeichnung ist ein Text aus Ebenen. Seine Syntax erweitert die der einfarbigen Icons (`tools/vicon.py`). Ein Icon ist
deshalb auch ein gültiges Symbol: Es bekommt die Rolle 0, eine `A`-Ebene die Rolle 4.

| Präfix | Bedeutung |
|---|---|
| `F` | die Ebene ist gefüllt (Nonzero-Regel) |
| `E` | die Ebene ist gefüllt (Even-odd-Regel) |
| `#n` | ihre Rolle |
| `S<w>` | die Linienbreite in Rastereinheiten, Standard 1,5. Eine Ebene ohne `F` und `E` wird als Linie gezeichnet. |
