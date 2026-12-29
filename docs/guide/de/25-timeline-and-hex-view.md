# 25. Zeitachse für Ereignisse und Hex-Ansicht

Zwei Bedienelemente zeigen aufgezeichnete Daten. Die Zeitachse zeigt, wann Ereignisse passiert sind, und lässt den
Benutzer durch die Zeit wandern. Die Hex-Ansicht zeigt Bytes mit markierten Bereichen, etwa den Feldern eines
Netzwerkpakets. Entstanden sind beide für den Simulationsmodus eines Netzwerksimulators, sie passen aber zu allen
aufgezeichneten Ereignissen.

Beide findest du auf der Seite „Simulation“ von `apps/datagallery`. Der Code steht in
[`ui/timeline.rs`](../../../lib/ui/timeline.rs) und [`ui/hexview.rs`](../../../lib/ui/hexview.rs).

## Ereignisse auf einer Zeitachse zeigen

Eine Zeitachse hat eine Skala, eine Spur mit Strichen pro Track und einen Abspielkopf, also die Linie für den
aktuellen Zeitpunkt. Die App behält einen `TimelineState` und übergibt in jedem Frame die aufgezeichnete Zeitspanne und
ihre Tracks:

```rust
// Zustand: tl: TimelineState; tcp, arp: Vec<(f64, u32)> -- (Zeit in s, 0xAARRGGBB), nach Zeit sortiert
let tracks = [TlTrack { label: "TCP", ticks: &self.tcp }, TlTrack { label: "ARP", ticks: &self.arp }];
ui.next_size(-1, 0); // natürliche Höhe: die Skala + 22 DIP pro Track
let ev = ui.timeline(ID_TL, &mut self.tl, (0.0, self.sim_end), &tracks);
if ev & EV_ACT != 0 {
    self.show_state_at(self.tl.t); // der Benutzer hat den Abspielkopf bewegt
}
```

| Ereignis | Wann es kommt |
|---|---|
| `EV_ACT` | der Benutzer hat den Abspielkopf bewegt |
| `EV_COMMIT` | das Ziehen des Abspielkopfs ist beendet. Eine Taste oder ein Klick liefert beide Ereignisse. |

### Der Zustand der Zeitachse

| Feld | Bedeutung |
|---|---|
| `tl.t` | der Abspielkopf in Sekunden |
| `tl.view` | der sichtbare Bereich. Leer bedeutet die ganze Zeitspanne. Ganz herausgezoomt wächst er mit ihr. |
| `tl.sel` | der mit Umschalt+Ziehen gewählte Bereich |
| `tl.follow` | hält den Abspielkopf am Live-Ende `span.1`. Bewegt ihn der Benutzer von Hand, endet das. Die Taste Ende startet es wieder. |

`tl.fit()` zeigt wieder alles.

### Was der Benutzer tun kann

| Eingabe | Wirkung |
|---|---|
| Drücken oder Ziehen in den Spuren | bewegt den Abspielkopf |
| die Zeit des Abspielkopfs auf der Skala ziehen | dasselbe |
| die Skala an anderer Stelle ziehen | verschiebt die Ansicht |
| Klick auf die Skala | setzt den Abspielkopf dorthin |
| Doppelklick auf die Skala | zeigt die ganze Zeitspanne |
| Umschalt+Ziehen in den Spuren | wählt einen Bereich |
| Strg+Mausrad | zoomt um den Mauszeiger |
| Umschalt+Mausrad, waagerechtes Mausrad | verschieben die Ansicht |
| Links, Rechts | der vorige oder nächste Strich eines beliebigen Tracks |
| Pos1, Ende, Bild auf, Bild ab | Anfang, Live-Ende, eine Ansicht zurück oder vor |
| + und - | zoomen |
| Esc | hebt den Bereich auf |

Das Mausrad ohne Taste bleibt bei den Bildlaufbereichen rundherum.

### Wie Striche und Zeiten gezeichnet werden

Jede Pixelspalte einer Spur zeichnet ihre Striche als einen Balken. Je mehr Striche, desto höher der Balken. Die
Farben sind nach ihrem Anteil gestapelt. Farbe 0 ist die Diagrammfarbe des Tracks. Die Balken sind ein einziges
gecachtes Zeichenobjekt, deshalb bleiben auch Zehntausende Striche günstig.

Die Skala reicht bis zu Nanosekunden. Beschriftungen haben bis zu neun Nachkommastellen, und die engste Ansicht ist
10 ns breit. So lassen sich auch die Frames eines simulierten LANs unterscheiden, die Mikrosekunden auseinanderliegen.
Zeigt der Benutzer mit der Maus auf eine Zeit, wird sie auf die dezimale Auflösung eines Pixels gerundet.

## Bytes in einer Hex-Ansicht zeigen

Die Hex-Ansicht zeigt Bytes nebeneinander als Hex und ASCII. Die App und der Benutzer teilen sich die Auswahl:

```rust
// Zustand: hex: HexState; fields: (Offset, Länge, ID) der dekodierten Schichten
let marks: Vec<HexMark> = fields.iter().map(|f| HexMark { start: f.0, len: f.1, color: 0, key: f.2 }).collect();
ui.next_size(-1, 240); // ohne next_size füllt sie ihren Container
let ev = ui.hex_view(ID_HEX, &mut self.hex, &self.pdu, &marks);
if let Some(key) = ev.clicked_key {
    self.select_field(key); // ein Byte wurde angeklickt: die kleinste Markierung, die es enthält
}
// umgekehrt, einmal, wenn anderswo ein Feld gewählt wurde: seine Bytes auswählen, die Ansicht scrollt dorthin
if let Some((off, len)) = self.chosen.take() { self.hex.sel = Some((off, len)); }
```

Eine Zeile sieht so aus:

```text
0010  45 00 00 54 ...  |E..T....|
```

Sie verwendet die Schrift `monospace` des Systems, sonst die Schrift der Oberfläche, Zelle für Zelle. Gezeichnet werden
nur die sichtbaren Zeilen, in einem Bildlaufbereich. `hex.cols` setzt die Bytes pro Zeile. Bei 0 sind es 16, wenn sie
passen, sonst 8.

### Bereiche markieren

Eine `HexMark` füllt ihre Bytes hinter beiden Spalten, sodass der Text lesbar bleibt. Kleinere Bereiche liegen über
größeren.

| Feld | Bedeutung |
|---|---|
| `start`, `len` | die Bytes |
| `color` | die Füllung. 0 nimmt die Diagrammpalette. Eine deckende Farbe wird so durchscheinend wie eine Hervorhebung. |
| `key` | dein Schlüssel für den Bereich. `clicked_key` liefert ihn zurück. |

### Auf den Benutzer reagieren

| Feld des Ergebnisses | Bedeutung |
|---|---|
| `ev.clicked_key` | der Schlüssel der kleinsten Markierung, die das angeklickte Byte enthält |
| `ev.hover` | das Byte unter dem Mauszeiger. Sein Offset ist auch ein Tooltip. |
| `ev.ev` mit `EV_ACT` | die Auswahl hat sich geändert |
| `ev.ev` mit `EV_DOUBLE` | Doppelklick |
| `ev.ev` mit `EV_RCLICK` | Rechtsklick: öffne ein Kontextmenü |

### Was der Benutzer mit den Bytes tun kann

| Eingabe | Wirkung |
|---|---|
| Klick | wählt ein Byte. Auf einem Offset wählt er die Zeile. |
| Ziehen | wählt einen Bereich. Am Rand scrollt die Ansicht. |
| Umschalt+Klick | erweitert die Auswahl |
| Doppelklick | wählt die Markierung |
| Pfeiltasten, Bild auf, Bild ab, Pos1, Ende | bewegen den Textcursor. Umschalt erweitert. Eine Bewegung meldet die Markierung unter ihm wie ein Klick. |
| Strg+A | wählt alles |
| Strg+C | kopiert die Auswahl als Hex, zum Beispiel `45 00 00 54` |

## Beide Bedienelemente testen

Beide behalten in gespiegelten Fenstern ihre Reihenfolge von links nach rechts. Die Skripte
`apps/datagallery/tests/timeline.uis`, `hexview.uis` und `simulation.uis` testen sie hell, dunkel und bei 150 %.

* **Strg und das Mausrad:** Ein Skript kann Strg während `wheel` nicht halten. Setz `tl.test_mods = MOD_CTRL`, dann gilt
  die Taste als gedrückt. `datagallery` legt `cmd 9100 2` darauf.
* **Bytes finden:** Jede sichtbare Zeile hat `K_TEXT`-Einträge im Baum der Bedienelemente, je einen für ihren Offset
  (`text:"0010"`), ihr Hex und ihre Zeichen.
* **Die Ansicht selbst:** Sie ist eine `K_LIST`. Ihr Wert ist der Textcursor, ihr Maximum die Zahl der Bytes.
