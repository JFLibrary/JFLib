# 4. Layout

Du gibst Bedienelementen keine Koordinaten. Du legst sie in Boxen, und eine Box ordnet ihre Kinder in einer Zeile, in
einer Spalte oder in einem Raster an. Dieses Kapitel zeigt, wie du solche Boxen baust, wie du Größen festlegst und wie
du einen Wert animierst.

## Bedienelemente in Boxen legen

```rust
ui.text(TS_TITLE, "Hallo");

// eine Zeile, Kinder senkrecht mittig, 8 DIP dazwischen
ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
ui.text(TS_BODY, "Name:");
ui.next_size(-1, 0); // das Textfeld nimmt die restliche Breite
ui.textbox(ID_NAME, Some("Name eingeben"), &mut self.name, 64);
ui.next_size(120, 0); // 120 DIP breit, natürliche Höhe
ui.button(ID_OK, "OK");
ui.box_end();

// eine Karte mit 16 DIP Innenabstand
ui.box_begin(0, BOX_V | BOX_CARD | PAD_16, 4);
ui.text(TS_BODY_STRONG, "Karte");
ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Karten gruppieren Inhalte.");
ui.box_end();
```

Eine Box beginnt mit `box_begin(id, flags, gap)` und endet mit `box_end()`. Boxen dürfen Boxen enthalten.

| Argument | Bedeutung |
|---|---|
| `id` | die Id der Box, 0 für eine automatische |
| `flags` | Richtung, Ausrichtung, Innenabstand und Aussehen, verknüpft mit `\|` |
| `gap` | der Abstand zwischen zwei Kindern, in DIP |

Ein DIP ist ein Pixel bei einer Anzeigeskalierung von 100 % (96 dpi).

### Richtung und Ausrichtung

Die Hauptachse ist die Richtung, in der die Kinder aufeinander folgen. Die Querachse ist die andere.

| Flag | Bedeutung |
|---|---|
| `BOX_H` | Kinder von links nach rechts |
| `BOX_V` | Kinder von oben nach unten |
| `BOX_CENTER` | Hauptachse: Kinder in der Mitte |
| `BOX_END` | Hauptachse: Kinder am Ende |
| `BOX_XCENTER` | Querachse: natürliche Größe, in der Mitte |
| `BOX_XSTART` | Querachse: natürliche Größe, am Anfang |
| `BOX_XEND` | Querachse: natürliche Größe, am Ende |

Ohne eines der letzten drei Flags werden die Kinder über die Querachse gestreckt.

### Abstand innen und dazwischen

* Der Innenabstand liegt zwischen dem Rand der Box und ihren Kindern. Füge `PAD_8` hinzu oder `pad(24)` für eine
  beliebige Zahl von DIP.
* `spacer(dip)` lässt Platz zwischen zwei Kindern. `spacer(-1)` ist flexibel und nimmt den Rest.

### Aussehen und Verhalten

| Flag | Bedeutung |
|---|---|
| `BOX_CARD` | zeichnet die Box als Karte |
| `BOX_LAYER` | der Hintergrund von Befehlsleisten |
| `BOX_BG` | der Hintergrund des Fensters |
| `BOX_CLIP` | schneidet ab, was übersteht |
| `BOX_BLOCK` | schluckt Klicks |
| `BOX_DISABLED` | deaktiviert alles darin |
| `BOX_FIXED` | für eine füllende Box, deren Größe nie vom Inhalt abhängt. Spart Layout-Durchläufe, wenn Boxen tief verschachtelt sind. |

## Die Größe festlegen

`next_size(w, h)` legt die Größe des nächsten Bedienelements oder der nächsten Box fest. Beide Werte sind in DIP:

| Wert | Bedeutung |
|---|---|
| größer als 0 | eine feste Größe |
| `0` | die natürliche Größe |
| kleiner als 0 | ein Anteil am restlichen Platz. `-1` nimmt ihn ganz, wenn es der einzige Anteil ist. |

## Eine Zeile umbrechen

`BOX_WRAP` ist für waagerechte Boxen wie Reihen von Schaltflächen, Legenden oder Kachelpaletten. Ein Kind, das nicht
mehr neben die anderen passt, beginnt eine neue Zeile:

```rust
ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_WRAP, 8);
for (i, tag) in self.tags.iter_mut().enumerate() {
    ui.toggle_button(ID_TAG + i as u32, &tag.name, &mut tag.on); // on: i32
}
ui.box_end();
```

* Jede Zeile ist so hoch wie ihr höchstes Kind. Gestreckte Kinder nehmen diese Höhe an.
* Die Flags für die Ausrichtung gelten für jede Zeile einzeln: `BOX_XCENTER` und seine Verwandten, `BOX_CENTER`,
  `BOX_END`.
* Der Abstand trennt die Kinder und auch die Zeilen.
* Das erste Kind einer Zeile bleibt dort, egal wie breit es ist.
* Kinder, die den Rest füllen, teilen ihn sich nur, solange alles in eine Zeile passt. Sonst behalten sie ihre
  natürliche Größe.

Die natürliche Breite der Box ist eine Zeile mit allen Kindern, die natürliche Höhe sind die Zeilen samt ihren
Abständen. Umgebrochen wird, wo der umgebende Teil weniger Breite hergibt: eine Spalte, die die Box streckt, ein Anteil
am Rest, eine feste Breite oder der Platz, der in einer Zeile noch frei ist.

## Ein Formular mit einem Raster bauen

Eine Rasterbox richtet Beschriftungen, Felder und Schaltflächen in Spalten aus:

```rust
ui.gridbox_begin(ID_FORM, &[0, -1, 120], BOX_CARD | pad(16), 8);
ui.text(TS_BODY, "Name");
ui.textbox(ID_NAME, None, &mut self.name, 64);
ui.button(ID_PICK, "Wählen …");
ui.text(TS_BODY, "Beschreibung");
ui.next_span(2, 1); // das Feld nimmt die letzten zwei Spalten
ui.textbox(ID_DESC, None, &mut self.desc, 256);
ui.gridbox_end();
```

Die Kinder füllen die Zellen Zeile für Zeile. `gridbox_begin` nimmt diese Argumente:

| Argument | Bedeutung |
|---|---|
| `id` | die Id des Rasters |
| `cols` | eine Zahl je Spalte, siehe nächste Tabelle |
| `flags` | Innenabstand und Aussehen wie bei einer Box und die Ausrichtung aller Kinder |
| `gap` | der Abstand zwischen den Zellen, in DIP |

| Zahl für eine Spalte | Breite |
|---|---|
| größer als 0 | fest, in DIP |
| `0` | so breit wie ihr breitestes Kind |
| kleiner als 0 | ein Anteil an der restlichen Breite |

Eine Zeile ist so hoch wie ihr höchstes Kind. `gridbox_rows(&[..])` legt die Höhen der Zeilen mit denselben Arten von
Zahlen fest.

### Ein einzelnes Kind platzieren

Ruf diese Funktionen vor dem Kind auf:

| Funktion | Bedeutung |
|---|---|
| `next_span(cols, rows)` | das Kind belegt so viele Zellen |
| `next_cell(col, row)` | das Kind beginnt in dieser Zelle |
| `next_align(h, v)` | seine Ausrichtung: `AL_START`, `AL_CENTER`, `AL_END` oder `AL_STRETCH` |

Für alle Kinder legen Flags des Rasters die Ausrichtung fest: `GRID_H_*` waagerecht und `GRID_V_*` senkrecht. Ohne
Angabe sind Kinder waagerecht gestreckt und senkrecht mittig.

### Beschriftungen und lange Werte

Ein Text mit `TX_WRAP` bricht an der Breite seiner Zelle um, und die Zeile wächst mit. Das passt für eine Liste aus
Beschriftungen und Werten:

```rust
ui.gridbox_begin(id, &[92, -1], 0, 6);
ui.text(TS_BODY, "Pfad");
ui.text(TS_BODY | TX_WRAP, &self.path);
ui.gridbox_end();
```

## Etwas an eine feste Stelle setzen

Überlagerungen und Panels, die über einer Zeichenfläche schweben, brauchen eine eigene Position. Ruf eine dieser
Funktionen vor dem Bedienelement auf:

| Funktion | Einheit und Ursprung |
|---|---|
| `next_rect(x, y, w, h)` | DIP, bezogen auf die aktuelle Box |
| `next_rect_px(x, y, w, h)` | Pixel des Fensters |

## Einen Wert animieren

```rust
let v = ui.anim(ID_PANEL, if self.open { 256 } else { 0 }, 200);
```

`ui.anim(id, target, ms)` bewegt einen Wert zwischen 0 und 256 auf `target` zu. Er startet schnell und endet weich.

| Funktion | Bedeutung |
|---|---|
| `ui.anim_ex(id, target, ms, EASE_*)` | dasselbe mit einer anderen Kurve |
| `ui.anim_color(id, argb, ms, curve)` | blendet eine Farbe über, etwa für Hover-Füllungen oder die Farbe eines Zustands |
| `ease(curve, t)` | die Kurve allein, um selbst damit zu rechnen |

| Kurve | Bewegung |
|---|---|
| `EASE_LINEAR` | durchgehend gleich schnell |
| `EASE_IN` | ein weicher Start |
| `EASE_IN_OUT` | ein weicher Start und ein weiches Ende |
| `EASE_OUT_CUBIC` | ein noch weicheres Ende als bei `ui.anim` |
| `EASE_OUT_BACK` | schießt ein wenig über das Ziel hinaus |

Der Benutzer kann Animationen mit „Bewegung reduzieren“ abschalten. Dann ist `ui.anim_off()` wahr, und jeder Wert springt
auf sein Ziel.

## Details: Einheiten und Messen

Was du an Layout und Bedienelemente übergibst, ist in DIP. Zeichenaufrufe und die Rechtecke, die die Bibliothek
zurückgibt, sind in physischen Pixeln.

| Funktion | Ergebnis |
|---|---|
| `ui.dp(dip)` | DIP in Pixel umgerechnet |
| `ui.hair()` | die Breite einer dünnen Linie bei der aktuellen dpi-Zahl |
| `last_rect()` | das Rechteck `[x, y, w, h]` des letzten Bedienelements, in Pixeln |
| `box_rect()` | das Inhaltsrechteck der aktuellen Box, in Pixeln |

> **Tipp:** Teste deine App mit `--scale 150`. Verwechselte Einheiten fallen dort sofort auf.

Die Bibliothek misst Größen über mehrere Durchläufe. Ein neues Layout steht nach 2-3 internen Durchläufen fest, und die
Zwischenstände siehst du nie. Die Rasterbox liegt in [ui/grid.rs](../../../lib/ui/grid.rs).
