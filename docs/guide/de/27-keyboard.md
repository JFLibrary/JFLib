# 27. Bedienung mit der Tastatur

Jede App mit JFLib lässt sich ohne Maus bedienen. Das meiste davon erledigt die Bibliothek, in ihren Bedienelementen und in
[`ui/kbnav.rs`](../../../lib/ui/kbnav.rs). Deine App markiert nur die Stellen, an denen ihr eigenes Layout etwas bedeutet, zum
Beispiel eine Symbolleiste oder einen Fensterbereich.

| Du möchtest | Lies |
|---|---|
| wissen, welche Tasten schon gehen | [Die Tasten jeder App](#die-tasten-jeder-app) |
| dein eigenes Layout für die Tastatur vorbereiten | [Das eigene Layout markieren](#das-eigene-layout-markieren) |
| ein eigenes Bedienelement mit der Tastatur bedienbar machen | [Ein eigenes Bedienelement](#ein-eigenes-bedienelement) |
| Bedienelemente finden, die keine Taste erreicht | [Die Tastaturbedienung testen](#die-tastaturbedienung-testen) |

Der häufigste Fall ist eine Symbolleiste. Die beiden Zeilen mit `focus_group` machen sie zu einem einzigen Halt für die
Tab-Taste. Die Pfeile bewegen sich dann zwischen ihren Schaltflächen:

```rust
ui.box_begin(0, BOX_H | BOX_XCENTER, 4);
ui.focus_group_begin(0);
for &(id, icon, tip) in TOOLS.iter() {
    if ui.icon_button(id, icon, tip) & EV_ACT != 0 {
        ui.cmd_run(id, 0);
    }
}
ui.focus_group_end();
ui.box_end();
```

## Die Tasten jeder App

### Den Fokus bewegen

Ein Tabstopp ist eine Stelle, an der die Tab-Taste hält. Eine Fokusgruppe sind mehrere Bedienelemente, die sich einen
Tabstopp teilen. Ein Fensterbereich (Pane) ist ein Teil des Fensters, etwa eine Dock-Gruppe, der Dokumentbereich oder eine
Seite einer geteilten Ansicht.

| Tasten | Wirkung |
|---|---|
| Tab, Umschalt+Tab | der nächste oder vorige Tabstopp des Fensters |
| Pfeile, Pos1, Ende | bewegen sich in einer Fokusgruppe |
| F6, Umschalt+F6 | der nächste oder vorige Bereich des Fensters. Nach dem letzten kommt das nächste Fenster. |
| Strg+F6, Strg+Umschalt+F6 | direkt das nächste oder vorige Fenster: Hauptfenster, Werkzeugfenster, Dialogfenster, die nicht modal sind |
| F8, Umschalt+F8 | die Trennleisten des Fensters, siehe [unten](#eine-trennleiste-verschieben) |

* **Tab** bleibt in der obersten Ebene, ein offener Dialog oder ein Flyout behält es also. Die Tabstopps eines Bereichs
  bleiben zusammen, bei einer Dock-Gruppe die Tabs, die Schaltflächen und das Panel. Ist das Widget mit dem Fokus
  verschwunden, geht es an seiner Stelle weiter. Strg+Tab bleibt der App überlassen.
* **Fokusgruppen** entstehen von selbst bei Optionsfeldern einer Variablen, bei Werkzeugschaltflächen einer Variablen und bei
  den Farbfeldern einer Box. Bei Optionsfeldern folgt die Auswahl dem Fokus. In einer einzelnen Zeile oder Spalte laufen die
  Pfeile im Kreis, in einem Raster gehen sie zum nächstgelegenen Mitglied.
* **F6** erreicht auch Werkzeugfenster. Sie leihen sich die Tasten vom Hauptfenster, bis Esc, F6 oder ein Klick woanders sie
  zurückgibt.

### Das Widget mit dem Fokus benutzen

| Tasten | Wirkung |
|---|---|
| Leertaste, Enter | betätigen das Widget. Kontrollkästchen, Optionsfelder und Schalter nehmen nur die Leertaste, denn Enter gehört der Standardschaltfläche des Dialogs. |
| Esc | geht zuerst an das Widget, ein Textfeld gibt den Fokus ab. Dann kommen `UIC_ESCAPE` und das Schließen des Dialogs. Ein Werkzeugfenster, das die Tasten über F6 bekam, gibt sie zurück. |
| Menütaste, Umschalt+F10 | öffnet das `context_menu` des Widgets an dessen linker unterer Ecke, die erste Zeile hat den Fokus. In einer Liste gilt es für die ausgewählte Zeile. |
| Alt, F10, Alt+Buchstabe | die Menüleiste, siehe [Kapitel 6](06-commands-and-menus.md) |
| Tastenkürzel der Befehlstabelle | gehen überall |

Ein Widget ohne `context_menu` bekommt von der Menütaste einen Rechtsklick (`EV_RCLICK`), und `menu_popup` öffnet sich am
Widget.

### Sich in Listen, Rastern und Bäumen bewegen

| Tasten | Wirkung |
|---|---|
| Hoch, Runter, Pos1, Ende, Bild auf, Bild ab | wählen eine Zeile aus |
| Enter | wie ein Doppelklick (`EV_DOUBLE`) |
| Leertaste | in einer Liste das erste Kontrollkästchen der ausgewählten Zeile, in einem Baum das Häkchen der Zeile |
| Strg+Hoch, Strg+Runter, Strg+Pos1, Strg+Ende | verschieben die ausgewählte Zeile in einer Liste mit `LF_REORDER`. Deine App bekommt `EV_DRAG` mit Start und Ziel, wie beim Ablegen mit der Maus. |

Die Widgets in einer selbst gebauten Zeile sind nur in der ausgewählten Zeile Tabstopps.

### Werte ändern

Pfeile, Bild auf, Bild ab, Pos1 und Ende ändern Schieberegler, Zahlenfelder und die Farbauswahl. Das Spektrum, der Balken für
den Farbton und der für Alpha sind Tabstopps. Mit Umschalt gehen sie 10 Schritte.

### Eine Trennleiste verschieben

| Tasten | Wirkung |
|---|---|
| F8, Umschalt+F8 | die nächste oder vorige Trennleiste von geteilten Ansichten, Dock-Seiten und Dock-Gruppen |
| Pfeile | verschieben sie um 8 DIP |
| Umschalt+Pfeile | verschieben sie um 1 DIP |
| Pos1, Ende | verschieben sie an die Enden |
| Enter, Esc oder F8 nach der letzten | gehen zurück |

## Wohin der Fokus bei Fenstern geht

| Fenster | Fokus |
|---|---|
| Dialogfenster | beginnt auf seinem ersten Bedienelement. Der Ring erscheint erst mit der ersten Taste. Esc schließt das Fenster sofort, auch wenn dieses Element ein Textfeld ist. |
| Dialog im Fenster (Content Dialog) | holt sich den Fokus und gibt ihn beim Schließen zurück |
| Popup, Menü | gibt den Fokus an das Widget zurück, das ihn hatte |
| Werkzeugfenster, Dialogfenster | gibt die Tasten beim Schließen an seinen Besitzer zurück |

Der Fokusring erscheint erst, nachdem eine Taste benutzt wurde. Er ist der `focus_ring` des Styles, und jeder Style zeichnet
einen. Bei hohem Kontrast hat er die Farbe des Texts.

## Das eigene Layout markieren

| Aufruf | Einsatz |
|---|---|
| `ui.focus_group_begin(id)`, `ui.focus_group_end()` | machen eine Symbolleiste, eine Reihe von Segmenten oder ein Raster aus Schaltflächen zu einem Tabstopp. Id 0 meint die aktuelle Box. |
| `ui.group_arrived(id)` | fragt, ob die Pfeile gerade bei diesem Mitglied angekommen sind. Für eine Auswahl, die dem Fokus folgt, etwa Tabs. |
| `ui.focus_pane_begin(id)`, `ui.focus_pane_end()` | markieren einen Teil des Fensters, den F6 erreicht. Dock-Bereiche und geteilte Ansichten tun das selbst. |
| `ui.next_flags(ST_NOFOCUS)` | vor einer Schaltfläche oder einem Farbfeld, das nur Dekoration ist, damit es kein Tabstopp wird |

> **Hinweis:** Nimm F6, F8, Tab und die Menütaste nicht als Tastenkürzel, außer deine App braucht sie. Ein Tastenkürzel der
> App gewinnt. JFPainter behält F5 bis F8 für seine Fenster, wie paint.net, und Strg+F6 wechselt sie weiterhin.

## Ein eigenes Bedienelement

Nimm die Bedienelemente der Bibliothek, wo es geht. Baust du eines mit `behave` oder `hit_rect`, braucht es drei Dinge für
die Tastatur:

1. Übergib `HB_FOCUS` und reagiere auf `EV_ACT`, das auch bei Leertaste und Enter kommt.
2. Rufe nach dem Malen `ui.focus_ring_draw(ev)` auf.
3. Beschreibe es mit einem `sem`-Eintrag, damit Tests und Screenreader es sehen.

```rust
// ein Raster aus Farbfeldern: Zellen mit Fokus, ein Ring, Leertaste = Klick, Menütaste = Rechtsklick
ui.focus_group_begin(ID_GRID);
for i in 0..n {
    let ev = ui.hit_rect(ID_CELL0 + i, x(i), y(i), s, s, HB_FOCUS);
    paint_cell(ui, i);
    ui.focus_ring_draw(ev);
    ui.sem(K_SWATCH, ID_CELL0 + i, Some(&label(i)), 0);
}
ui.focus_group_end();
```

| Flag | Bedeutung |
|---|---|
| `HB_FOCUS` | ist ein Tabstopp und nimmt beim Drücken den Fokus |
| `HB_NOTAB` | kann den Fokus haben, ist aber kein Tabstopp |
| `HB_CURRENT` | das Mitglied, bei dem Tab eine Gruppe betritt |
| `HB_SPACE` | die Leertaste wirkt, Enter nicht |
| `HB_OWNKEYS` | Leertaste und Enter gehören dem Widget selbst |
| `HB_KEYS` | jede Taste gehört dem Widget, solange es den Fokus hat, auch Tab, F6 und die Tastenkürzel |
| `HB_SPLITTER` | eine Trennleiste, die F8 erreicht. `ui.splitter_keys(ev, along_x)` sagt, wie weit (DIP) die Pfeile sie verschieben. |

`HB_KEYS` ist zum Beispiel für einen Canvas gedacht, der eine Webseite zeigt. Er holt sich die Tasten mit `ui.key_take()` und
muss den Fokus selbst wieder abgeben, siehe [Kapitel 5](05-widgets.md).

## Eine Tastatur an Android

Eine Tastatur am Smartphone oder Tablet geht wie die am Computer: jede Taste, gehaltene Tasten, Tastenkürzel und
Tottasten. Ein paar Dinge sind anders:

* **Zurück, Lautstärke und Medientasten** gehören dem System, die App bekommt dafür kein Ereignis. Nur aus Zurück kann ein
  Esc werden, siehe [Kapitel 36](36-sensors.md#die-zurück-taste-von-android-behandeln).
* **Die rechte Alt-Taste** ist AltGr, wenn das Layout der Tastatur Zeichen für sie hat, sonst eine zweite Alt-Taste. Ohne
  gewähltes Layout legt Android Zeichen auf beide: Dann ist sie AltGr für die Tasten, die eines haben. Die linke Alt-Taste
  ist immer für die Menüleiste und Kürzel da.
* **Das Layout** ist das, das in den Einstellungen von Android für die Tastatur gewählt ist. Ab Android 14 richtet es sich
  nach der Sprache der Bildschirmtastatur.
* **Eine App mit eigenem `android/AndroidManifest.xml`** nennt `keyboard|navigation` in `configChanges`. Sonst startet
  Android die Activity neu, sobald die Tastatur kommt oder geht.

## Die Tastaturbedienung testen

In einem Testskript ([Kapitel 12](12-testing.md)) drückst du Tasten und prüfst, wo der Fokus ist:

```uis
key tab
expect "Save" focused
key ctrl+f6

# das Fenster mit der Id 2 hat die Tastatur
expect window 2 keys
```

`tools/kbwalk.py` prüft die ganze Runde. Das Programm drückt ohne Fenster immer wieder eine Taste und listet auf, wohin der
Fokus geht:

```sh
python tools/kbwalk.py build/win/APP.exe
python tools/kbwalk.py build/win/APP.exe --keys f6 --pre "cmd N"
```

| Option | Bedeutung |
|---|---|
| `--keys` | die Taste, die gedrückt wird, im Standard Tab |
| `--pre` | eine Skriptzeile, die vorher läuft |

So findest du Bedienelemente, die nicht erreichbar sind, einen verlorenen Fokus, einen Fokus außerhalb seines Fensters und
Bedienelemente ohne `sem`-Eintrag.
