# 22. Diagramme: Knoten, Ports und Verbindungen

`ui.diagram` ist eine Zeichenfläche für Editoren mit Kästen und Linien, etwa für Netzpläne oder Ablaufdiagramme. Die
Kästen heißen Knoten, die Linien Verbindungen, und eine Verbindung kann an einem Port eines Knotens beginnen. Deine App
besitzt das Modell und zeichnet es. Das Widget verwaltet Ansicht, Auswahl und Mausgesten und sagt dir, was der Benutzer
getan hat.

| Du möchtest | Lies |
|---|---|
| eine Zeichenfläche zum Laufen bringen | [Dein erstes Diagramm](#dein-erstes-diagramm) |
| wissen, was der Benutzer tun kann, und darauf reagieren | [Werkzeuge und Eingabe](#ein-werkzeug-wählen), [Ereignisse](#auf-den-benutzer-reagieren) |
| Knoten und Verbindungen zeichnen, auch sehr viele | [Zeichnen](#das-diagramm-zeichnen), [Große Diagramme](#große-diagramme-schnell-halten) |
| Rahmen um Knoten legen, Gruppen einklappen | [Rahmen und Gruppen](#rahmen-gruppen-und-einen-hintergrund-hinzufügen) |
| ein Diagramm testen oder Screenreader unterstützen | [Screenreader](#screenreader-und-die-tastatur-unterstützen), [Skripte](#ein-diagramm-in-skripten-testen) |
| Zeichnungen aus Formen bearbeiten | [Formen](#formen-bearbeiten-uishape_edit-und-uiruler) |

Der Code ist `lib/ui/diagram.rs`, die Test-App ist `apps/diagramtest`.

## Dein erstes Diagramm

```rust
// im Frame (self.st: DiagramState, self.scene: Rc<RefCell<Scene>>, self.painter: Rc<dyn DgPaint>)
ui.next_size(-1, -1);
let sc = self.scene.clone();
let sc = sc.borrow();
let m = DModel { nodes: &sc.nodes, ports: &sc.ports, edges: &sc.edges, wps: &sc.wps, ver: sc.ver };
let evs = ui.diagram(ID_DIAGRAM, &mut self.st, &m, DG_SELECT, Some(self.painter.clone()), 0);
ui.diagram_minimap(ID_MINI, &mut self.st, &m);
ui.diagram_sems(ID_DIAGRAM, &mut self.st, &m, &|k| sc.label(k));
drop(sc);
for ev in evs {
    match ev {
        DEv::Move { keys, d, .. } => self.move_nodes(&keys, d), // und ver des Modells erhöhen
        DEv::Connect { from, to, .. } => self.connect(from, to),
        DEv::Delete => self.delete_selection(),
        _ => {}
    }
}
```

Schritt für Schritt:

1. `DModel` leiht dem Widget für diesen einen Aufruf deine Listen der Knoten, Ports, Verbindungen und Wegpunkte.
2. `ui.diagram` zeigt die Zeichenfläche und liefert die Ereignisse dieses Frames.
3. `diagram_minimap` ergänzt eine kleine Übersicht, in der der Benutzer die Ansicht ebenfalls verschieben kann.
4. `diagram_sems` gibt den Knoten Namen für Screenreader und Skripte.
5. Deine App wendet die Ereignisse auf ihr Modell an.

Die Argumente von `ui.diagram`:

| Argument | Bedeutung |
|---|---|
| `ID_DIAGRAM` | die Id des Widgets |
| `&mut self.st` | der `DiagramState`, den deine App behält: Ansicht, Auswahl, Geste |
| `&m` | das Modell |
| `DG_SELECT` | das aktive Werkzeug, siehe [Ein Werkzeug wählen](#ein-werkzeug-wählen) |
| `Some(painter)` | dein Zeichencode, siehe [Das Diagramm zeichnen](#das-diagramm-zeichnen) |
| `0` | eine Version (`ver`). Ändere sie, wenn die Zeichnung etwas Neues zeigt, das nicht im Modell steht, etwa Zustände oder Beschriftungen. |

## Das Modell beschreiben

| Typ | Felder |
|---|---|
| `DNode` | `key`, `rect` (x, y, w, h in der Welt), `ports` (ein Bereich der Liste der Ports), `flags` |
| `DPort` | `key`, `at` (sein Platz, relativ zu seinem Knoten), `flags` |
| `DEdge` | `key`, `a` und `b` (Schlüssel von Ports oder Knoten), `route`, `wps` (ein Bereich der Liste der Wegpunkte) |

Ein Wegpunkt ist ein Punkt, durch den eine Verbindung laufen muss. Die Route sagt, wie die Linie läuft: `DR_STRAIGHT`,
`DR_BEZIER` oder `DR_ORTHO`, also nur waagerechte und senkrechte Stücke. Eine Welteinheit ist ein DIP bei einem Zoom von
100 %.

> **Achtung:** Schlüssel dürfen nicht 0 sein und müssen über Knoten, Ports und Verbindungen zusammen eindeutig sein.
> Erhöhe `ver` des Modells bei jeder Änderung der Geometrie. Nur dann werden die Routen und der räumliche Index neu
> gebaut.

## Ein Werkzeug wählen

| Werkzeug | Was die linke Maustaste tut |
|---|---|
| `DG_SELECT` | wählt aus, verschiebt und verbindet, siehe unten |
| `DG_PAN` | verschiebt die Ansicht |
| `DG_CONNECT` | verbindet einen Knoten oder Port mit einem anderen, durch Ziehen oder mit zwei Klicks |
| `DG_PLACE` | meldet `DEv::Click` an einem Punkt, der am Raster einrastet, damit du dort etwas ablegen kannst |
| `DG_EDIT` | überlässt alles außer der Ansicht [`ui.shape_edit`](#formen-bearbeiten-uishape_edit-und-uiruler) |

Mit `DG_SELECT` kann der Benutzer das tun:

| Aktion | Wirkung |
|---|---|
| Klick | wählt aus. Umschalt fügt zur Auswahl hinzu, Strg schaltet um. |
| Auf dem Hintergrund ziehen | wählt alles in dem Rahmen aus, der dabei entsteht (Auswahlrahmen) |
| Einen Knoten ziehen | verschiebt die Auswahl, eingerastet auf `st.grid`. Mit Alt bewegt sie sich frei. |
| Aus einem Port heraus ziehen | verbindet |
| Einen Griff einer ausgewählten Verbindung ziehen | verschiebt einen Wegpunkt oder fügt einen ein |
| Doppelklick auf einen Griff | entfernt den Wegpunkt |

### Die Ansicht verschieben

| Aktion | Wirkung |
|---|---|
| Ziehen mit der mittleren Taste, Leertaste + Ziehen, Mausrad | verschiebt die Ansicht |
| Strg + Mausrad | zoomt am Mauszeiger |

### Tasten

Diese Tasten wirken, solange die Zeichenfläche den Fokus hat:

| Taste | Wirkung |
|---|---|
| Pfeiltasten | verschieben die Auswahl ein wenig |
| Entf, Strg+A | löschen, alles auswählen |
| Esc | bricht eine Geste ab, sonst hebt es die Auswahl auf |
| Tab | geht von Knoten zu Knoten |
| Eingabe | aktiviert den Knoten mit dem Fokus |
| Strg + Plus, Minus | Zoom |
| Strg+0 | passt alles in die Ansicht ein |

## Auf den Benutzer reagieren

`ui.diagram` liefert eine Liste von `DEv`-Ereignissen. Außer `Move`, `Connect` und `Delete` aus dem Beispiel sind diese
wichtig:

| Ereignis | Wann |
|---|---|
| `DEv::Click` | ein Klick mit `DG_PLACE` oder auf den Hintergrund |
| `DEv::Activate` | ein Doppelklick auf einen Knoten, Port oder eine Verbindung, oder die Eingabetaste |
| `DEv::DoubleClick { at }` | ein Doppelklick auf den Hintergrund mit `DG_SELECT`, ohne Umschalt und Strg |
| `DEv::Toggle(key)` | ein Klick auf die Schaltfläche zum Einklappen eines Knotens |
| `DEv::Resize { key, rect, done }` | der Größengriff eines Knotens wurde gezogen |

Der Punkt `at` von `DEv::DoubleClick` ist der Weltpunkt des zweiten Drucks, nicht eingerastet. Weder ein Auswahlrahmen
noch ein zweiter `Click` folgt. Es gibt keinen Doppelklick, wenn ein Druck zum Ziehen wurde oder dazwischen eine Taste
gedrückt wurde. Die Zeit zwischen den Klicks ist `double_click_ms` des Themes.

## Das Diagramm zeichnen

Dein `DgPaint` zeichnet Knoten und Verbindungen, wenn das Fenster gerendert wird. Auswahl, Hover, Ports, Griffe,
Auswahlrahmen und Gummiband zeichnet das Widget selbst darüber.

`paint` bekommt einen `DgFrame` mit allem, was es braucht:

| Feld oder Methode | Bedeutung |
|---|---|
| `vp` | rechnet zwischen Welteinheiten und Pixeln um |
| `clip` | der Teil der Welt, der gezeichnet werden muss |
| `geo.routes` | die fertige Linie jeder Verbindung |
| `visible(rect)`, `route_visible(route, width)` | ob etwas in diesem Teil liegt. Wenn nicht, überspringe es. |
| `find(margin_px, edges)` | die Knoten oder Verbindungen nahe diesem Teil, siehe [Große Diagramme schnell halten](#große-diagramme-schnell-halten) |
| `moving` | eine Geste läuft, zeichne also weniger Einzelheiten |
| Farben und Schriften | die des Themes |

Diese Funktionen helfen bei den Verbindungen:

| Funktion | Zweck |
|---|---|
| `dg_stroke_edge` | zeichnet eine Verbindung, mit Pfeilen (Enden aus `gfx::dash`) und Strichmustern |
| `dg_hairline` | zeichnet eine Verbindung als geglättete Linie von 1 px, für einen Bruchteil der Kosten |
| `dg_point_at(&route.pts, f)` | der Punkt beim Bruchteil `f` der Route, für Dinge, die sich darauf bewegen |

## Große Diagramme schnell halten

Das Widget zeichnet die ganze Zeichenfläche einmal in ein Bild im Speicher. Hover, Auswahl und bewegte Dinge darüber
kopieren nur daraus und zeichnen deine Szene deshalb nie neu. JFNetworkers `tests/perf.uis` hält so 500 Geräte und 800
Kabel.

Drei Regeln halten deinen eigenen Zeichencode schnell:

1. Gehe `f.find(margin_px, edges)` durch statt aller Knoten und Verbindungen. Es liefert aufsteigende Indizes aus dem
   räumlichen Index nahe dem Clip.
2. Überspringe mit `visible` oder `route_visible`, bevor du für ein Element etwas berechnest.
3. Beachte `f.moving`. Ist viel zu sehen, lass kleine Beschriftungen und LEDs weg und zeichne Verbindungen mit
   `dg_hairline`. Endet die Geste, wird die Zeichenfläche wieder mit allen Einzelheiten gezeichnet.

`f.moving` ist gesetzt, solange eine Geste die Ansicht oder Knoten bewegt: beim Verschieben, beim Mausrad bis 160 ms nach
der letzten Drehung, beim Ziehen von Knoten oder eines Wegpunkts.

### Wie das Bild im Speicher funktioniert

Es ist eine XRGB-Fläche im `DiagramState`, von der Ecke des Fensters bis zur fernen Ecke der Zeichenfläche. Sie wird neu
gezeichnet, wenn sich ihre Version ändert. In der Version stecken das Modell, `ver`, die Ansicht, das Theme und
`DgFrame::moving`. Ein Dirty Rectangle, also der Teil des Fensters, der neue Pixel braucht, kopiert nur sein eigenes Stück.

## Rahmen, Gruppen und einen Hintergrund hinzufügen

Flags eines Knotens ändern sein Verhalten:

| Flag | Der Knoten |
|---|---|
| `DN_FRAME` | ist ein beschrifteter Rahmen um andere Knoten |
| `DN_TOGGLE` | hat eine Schaltfläche zum Einklappen |
| `DN_STEP` | bewegt sich um ganze Rasterschritte, statt mit der Ecke einzurasten |
| `DN_RESIZE` | zeigt unten rechts einen Griff, solange er ausgewählt ist |
| `DN_OUTLINE` | erscheint in der Übersicht als Umriss, für eine Fläche oder einen Hintergrund |
| `DN_HITMIN` | lässt sich in einem Kasten von mindestens 16 x 16 DIP treffen. So bleibt eine Textzeile bei kleinem Zoom wählbar. |

Alles davon siehst du mit `apps/diagramtest --frames`. Dort gibt es einen Rahmen um vier Knoten, der sich zu einem
einklappt, und eine Fläche mit änderbarer Größe (`tests/frames.uis`). Auch die Gruppen und das Hintergrundbild von
JFNetworker benutzen es (`src/workspace/canvas/groups.rs`, `backdrop.rs`).

### Einen Rahmen um Knoten zeichnen

Deine App berechnet den Kasten eines `DN_FRAME`-Knotens aus denen seiner Mitglieder, mit Platz für ihre Beschriftungen und
eine Titelleiste. Stelle den Rahmen in `nodes` vor seine Mitglieder, damit sie über ihm liegen.

Ein Rahmen wird nur an seiner Titelleiste und an seinem Rand von 4 DIP getroffen. Die Titelleiste sind die obersten
`st.frame_bar` Welteinheiten, im Standard 24. Das Innere zählt weiter als Hintergrund: Dort kann ein Auswahlrahmen
beginnen, und die Mitglieder lassen sich anklicken. In der Übersicht ist der Rahmen ein Umriss. `diagram_sems` gibt ihm
einen Eintrag über seiner Titelleiste.

### Eine Gruppe einklappen

`DN_TOGGLE` reserviert den Kasten `dg_toggle_rect(node, st.frame_bar)` für eine Schaltfläche. Er liegt am rechten Ende der
Titelleiste eines Rahmens, sonst in der oberen rechten Ecke des Knotens. Ein Klick dort meldet `DEv::Toggle(key)` und
lässt die Auswahl in Ruhe. Ein Rechtsklick dort zählt als einer auf den Knoten.

Was beim Einklappen geschieht, entscheidet deine App:

1. Blende die Mitglieder aus, also ihre Knoten und die Verbindungen zwischen ihnen.
2. Zeige an ihrer Stelle einen Knoten.
3. Zeichne die Verbindungen nach außen zu diesem Knoten.

Gib dem Rahmen oder diesem Knoten `DN_STEP`. Die Mitglieder, von denen jedes für sich am Raster eingerastet ist, bleiben
dann auf dem Raster.

### Die Größe eines Knotens ändern

Wer den Griff eines `DN_RESIZE`-Knotens zieht, löst `DEv::Resize { key, rect, done }` mit dem neuen Kasten aus. Die obere
linke Ecke bleibt, und der Kasten ist mindestens 8 Einheiten breit und hoch. Esc sendet den alten Kasten mit `done`.

### Einen Hintergrund zeichnen

`DgPaint::paint_under(g, f)` zeichnet, was unter dem Raster liegt, zum Beispiel ein Bild. Im Standard tut es nichts. Es
läuft bei jedem Neuzeichnen der Zeichenfläche, halte das Bild also pro Zoom im Cache.

## Den Benutzer auf der Zeichenfläche tippen lassen

Um eine Beschriftung an Ort und Stelle zu bearbeiten, lege ein Textfeld über die Zeichenfläche:

1. Platziere es mit `ui.next_rect_px`, dann rufe `ui.textbox_presented` auf.
2. In einem gespiegelten Fenster wird die Zeichenfläche nicht gespiegelt. Das logische x des Textfelds ist dann
   `ui.rtl_map(x + w - 1, r[0], r[2])`.
3. Gib nach einer Mausgeste die Tastatur mit `ui.focus_quiet(id)` zurück. Das ist `ui.focus` ohne den Fokusring.

Die Beschriftungen von JFNetworker arbeiten so (`canvas/labels.rs`).

## Screenreader und die Tastatur unterstützen

| Aufruf | Wirkung |
|---|---|
| `ui.diagram_sems` | macht jeden sichtbaren Knoten zu einem `listitem` mit der Beschriftung, die deine App angibt |
| `ui.diagram_edge_sems(id, &mut st, &m, &label)` | tut dasselbe für jede sichtbare Verbindung: ein kleiner Kasten um die Mitte ihrer Route. Ein Klick eines Screenreaders wählt sie aus. |
| `st.tab_edges = true` | lässt Tab nach den Knoten durch die Verbindungen gehen |
| `st.name` | gibt der Zeichenfläche einen Namen |

Eine Verbindung mit dem Fokus zeigt den Fokusring entlang ihrer Route. Die Eingabetaste aktiviert sie, die Menütaste öffnet
ihr Kontextmenü.

## Ein Diagramm in Skripten testen

```uis
click listitem:"R1"
expect listitem:"R1" selected
wait 600                       # sonst wäre der nächste Druck ein Doppelklick
down 470,164                   # ein Punkt, kein listitem
move 520,200
up
wheel 470,164 120 ctrl         # Strg + Mausrad
```

| Worauf du achten musst | Warum |
|---|---|
| `down` und `up` bekommen einen Punkt | Einen ersten Buchstaben `l`, `r` oder `m` lesen sie als Taste, darum geht `listitem:` dort nicht. |
| `wait 600` zwischen Klick und Ziehen desselben Knotens | Ein zweiter Druck innerhalb der Doppelklickzeit aktiviert den Knoten. |
| Leertaste oder Strg gedrückt halten | Halte sie mit `keydown space` und `keyup space`. Eine App kann auch `DiagramState::test_keys` (1 Leertaste, 2 Strg) über einen Befehl setzen, wie diagramtest mit `cmd 900 1`. |

## Formen bearbeiten: `ui.shape_edit` und `ui.ruler`

Manche Zeichnungen bestehen aus Formen statt aus Knoten und Ports. Mit dem Werkzeug `DG_EDIT` ist `ui.diagram` nur noch die
Ansicht: Zeichnen, Zoomen und Verschieben. Rufe direkt danach `ui.shape_edit` mit derselben Id auf. Es übernimmt die linke
Maustaste, die Tasten und alles, was darüber gezeichnet wird. Dazu gehören die Auswahl, acht Griffe und ein Drehgriff,
Verbindungspunkte mit Kleben und Hilfslinien.

Auch hier besitzt deine App das Modell und wendet an, was der Benutzer getan hat:

```rust
ui.next_size(-1, -1);
ui.diagram(ID_CANVAS, &mut self.dg, &m, DG_EDIT, Some(self.painter.clone()), self.ver);
for ev in ui.shape_edit(ID_CANVAS, &mut self.se, &mut self.dg, &shapes, self.tool) {
    match ev {
        SeEv::Move { keys, total, done } => self.preview_move(&keys, total, done),
        SeEv::Resize { keys, from, to, done } => self.preview_resize(&keys, from, to, done),
        SeEv::Connect { a, ga, b, gb, .. } => self.add_connector(a, ga, b, gb),
        SeEv::Draw { tool, a, b } => self.add_shape(tool, a, b),
        SeEv::Cancel => self.drop_preview(),
        _ => {}
    }
}
```

Eine Geste meldet bei jedem Schritt die ganze Änderung seit dem Beginn des Ziehens, mit `done = false`. Am Ende meldet sie
sich noch einmal mit `done = true`. Deine App ersetzt also jedes Mal ihre Vorschau und behält die letzte als Schritt zum
Rückgängigmachen.

| Werkzeug | Für |
|---|---|
| `SE_POINTER` | Formen auswählen und ändern |
| `SE_CONNECT`, `SE_LINE` | Verbinder und Linien |
| `SE_RECT`, `SE_ELLIPSE` | Rechtecke und Ellipsen |
| `SE_FREEFORM`, `SE_ARC` | Freihandlinien und Bögen |
| `SE_TEXT` | Texte |
| `SE_PLACE` | eine Form ablegen, die deine App bereithält |
| `SE_CPOINT` | Verbindungspunkte |

`ui.shape_edit_sems` gibt den Formen und Griffen Namen für Screenreader und Skripte.

`ui.ruler(id, &vp, &spec)` ist ein Lineal an der Zeichenfläche in den Einheiten des Dokuments. Wer aus ihm heraus zieht,
legt eine Hilfslinie an (`RulerEv::Guide`). Die Kommentare am Anfang von `lib/ui/shape_edit.rs` und `lib/ui/ruler.rs`
beschreiben jede Geste. JFDiagrammer benutzt beides.
