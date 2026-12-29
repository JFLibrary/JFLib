# 15. Datenansichten und App-Rahmen

Geschäftliche Apps bestehen aus wenigen Teilen, die immer wiederkehren: Navigationsbereich, Befehlsleiste, Tabellen,
Statusanzeigen, Diagramme und Bereiche, die der Benutzer verschieben kann. JFLib bringt diese Teile mit, du füllst sie
nur mit deinen Daten. Dieses Kapitel zeigt sie. Außerdem zeigt es, wie eine App mehrere Sprachen spricht.

| Du möchtest | Lies |
|---|---|
| viele Zeilen oder eine Hierarchie zeigen | [Tabellen](#zeilen-in-einer-tabelle-zeigen), [Bäume](#einen-baum-zeigen) |
| den Rahmen einer App bauen | [App-Rahmen](#den-rahmen-der-app-bauen) |
| den Benutzer Bereiche anordnen lassen | [Andocken](#bereiche-andocken-lassen) |
| Werte zeichnen | [Kleine Diagramme](#kleine-diagramme-zeichnen), [Liniendiagramme](#ein-liniendiagramm-über-die-zeit-zeichnen) |
| eine App übersetzen | [Sprachen](#sprachen), [Kataloge prüfen](#die-übersetzungskataloge-prüfen) |
| Texte je nach Sprache sortieren, formatieren und formulieren | [Sortieren](#texte-sortieren-und-vergleichen), [Meldungen](#meldungen-mit-platzhaltern-schreiben), [Formate](#zahlen-datum-und-geld-formatieren) |
| Arabisch oder Hebräisch unterstützen | [Rechts nach links](#sprachen-von-rechts-nach-links-unterstützen) |

Die Teile stehen in `lib/ui/data.rs`, `shell.rs`, `dock.rs`, `chart.rs`, `notify.rs` und `datepick.rs`. Das große
Beispiel im Repository ist die Konsole von BackupCraft.

Jeder Style zeichnet sie. Die mitgelieferten Zeichenroutinen benutzen die Tokens des Themes. Ein Style kann über
`StyleData` und `StyleShell` eigene mitbringen, siehe [STYLES.md](../../STYLES.md).

## Zeilen in einer Tabelle zeigen

Ein Grid ist eine Tabelle mit Sortierung, Mehrfachauswahl und Spalten, deren Breite der Benutzer ändern kann. Es ist
virtualisiert: Deine App gibt nur die Zeilen aus, die das Grid gerade verlangt.

```rust
let cols = [GridCol::new("Name", 240).flags(GC_FILL), GridCol::new("Größe", 110)];
let keys: Vec<u64> = self.rows.iter().map(|r| r.key).collect();
let (first, end) = ui.grid_begin(ID_GRID, &mut self.grid, &cols, &keys);
for i in first..end {
    let r = &self.rows[i as usize];
    ui.grid_row(&mut self.grid, i);
    ui.grid_text(&self.grid, 0, &r.name);
    ui.grid_text(&self.grid, 1, &r.size);
}
let ev = ui.grid_end(&mut self.grid);
if ev.sort_changed { /* sort self.rows by self.grid.sort */ }
```

Schritt für Schritt:

1. Deine App behält einen `GridState` (`self.grid`) von Frame zu Frame.
2. `grid_begin` bekommt die Spalten und einen Schlüssel pro Zeile, in der Reihenfolge der Anzeige. Die Spalte mit
   `GC_FILL` bekommt die Breite, die die anderen übrig lassen.
3. Zurück kommt der Bereich der Zeilen, die du ausgeben sollst.
4. `grid_row` beginnt eine Zeile, `grid_text` schreibt einen Text in eine Spalte.
5. `grid_end` sagt, was der Benutzer getan hat.

Soll etwas anderes in einer Zelle stehen, rufe vorher `grid_cell(st, c)` auf. Das nächste Bedienelement kommt dann in
diese Zelle, zum Beispiel ein Badge oder ein Symbol mit Text.

Das Ergebnis von `grid_end` hat diese Felder:

| Feld | Bedeutung |
|---|---|
| `ev.ev` | `EV_ACT`: Die Auswahl hat sich geändert. `EV_DOUBLE`: Doppelklick auf eine Zeile. `EV_RCLICK`: Rechtsklick auf eine Zeile. |
| `ev.row` | die Zeile von `EV_DOUBLE` oder `EV_RCLICK` |
| `ev.sort_changed` | Der Benutzer hat auf einen Spaltenkopf geklickt: Sortiere deine Zeilen nach `self.grid.sort`. |

Die Auswahl hängt am Schlüssel und übersteht deshalb ein Neuladen der Daten. Du findest sie in `self.grid.sel`, oder in
der Reihenfolge der Anzeige mit `selected_in_order`.

## Einen Baum zeigen

Deine App macht aus ihrer Hierarchie eine flache Liste der sichtbaren Zeilen. `TreeState::expanded` sagt, welche Knoten
offen sind. Danach zeichnet ein Aufruf den Baum:

```rust
let ev = ui.tree(ID_TREE, &mut self.tree, &rows, 0);    // 0: die Zeilenhöhe des Grids
```

Jede `TreeRow` beschreibt eine Zeile:

| Feld | Bedeutung |
|---|---|
| `key` | der feste Schlüssel des Knotens |
| `depth` | wie tief er im Baum liegt |
| `has_children` | ob man ihn öffnen kann |
| `check` | der Zustand seines Kontrollkästchens: 0 aus, 1 an, 2 teilweise. `None` heißt: kein Kontrollkästchen. |
| `icon`, `label` | was die Zeile zeigt |
| `detail` | ein zweiter Text nach der Beschriftung, wenn du willst, zum Beispiel eine Größe |

Das Ergebnis meldet geöffnete und geschlossene Knoten und umgeschaltete Kontrollkästchen. Nutze das Öffnen, um Kinder
erst dann zu laden, wenn sie gebraucht werden.

## Einen Status zeigen

| Aufruf | Zeigt |
|---|---|
| `badge(kind, label)` | ein kleines Badge mit Text |
| `status_dot(kind)` | einen farbigen Punkt |
| `meter(id, value, max, kind)` | einen Balken, der zeigt, wie voll etwas ist |

Die Arten sind die Konstanten `BADGE_*`: neutral, info, ok, warn, crit und accent. Ihre Farben sind die Tokens `T_OK`,
`T_WARN`, `T_CRIT` und `T_INFO` des Themes, für den Hintergrund mit `_BG` am Ende.

## Den Rahmen der App bauen

Der Rahmen ist das, was um deinen Inhalt herum immer da ist: Navigation, Befehle, Überschriften und Meldungen.

### Einen Navigationsbereich einbauen

```rust
ui.nav_begin(ID_NAV, &mut self.nav);                    // Zustand: self.nav: NavState
ui.nav_section("Start");
if ui.nav_item(ID_HOME, IC_HOME, "Overview", self.page == 0, None) & EV_ACT != 0 {
    self.page = 0;
}
if ui.nav_item(ID_JOBS, IC_HISTORY, "Jobs", self.page == 1, Some("2")) & EV_ACT != 0 {
    self.page = 1;
}
ui.nav_footer();                                        // was folgt, bleibt unten
if ui.nav_item(ID_SETTINGS, IC_SETTINGS, "Settings", self.page == 2, None) & EV_ACT != 0 {
    self.page = 2;
}
ui.nav_end();
```

`nav_item` liefert `EV_ACT`, wenn der Eintrag angeklickt wurde. Seine Argumente, in dieser Reihenfolge:

| Argument | Bedeutung |
|---|---|
| `id` | die Id des Eintrags |
| `icon`, `label` | was er zeigt |
| `selected` | ob er die aktuelle Seite ist |
| `badge` | ein kurzer Text am Ende, wenn du willst, zum Beispiel eine Anzahl |

Der Bereich ist breit oder kompakt, dann zeigt er nur Symbole. `NavState` merkt sich das.

### Befehle anbieten und die Seite teilen

| Funktion | Teil |
|---|---|
| `command_bar(id, &[CmdItem])` | eine Reihe wichtiger und weniger wichtiger Befehle. Liefert `Option<u32>`, die Id des angeklickten. Was nicht hineinpasst, kommt in ein Überlaufmenü. |
| `split_begin(id, pos, vertical)` | beginnt zwei Bereiche mit einem Trenner, den der Benutzer ziehen kann, etwa für eine Liste und ihre Details |
| `split_next` | beendet den ersten Bereich und beginnt den zweiten |
| `split_end(&mut pos)` | beendet beide und speichert die neue Position |

### Eine Seite betiteln und ihre Details zeigen

| Funktion | Teil |
|---|---|
| `page_header` | ein Seitentitel mit einer Zeile darunter |
| `breadcrumb` | der Pfad zur aktuellen Seite |
| `key_value` | eine Zeile mit Beschriftung und Wert |
| `empty_state` | was eine leere Seite sagt, mit einer Aufforderung zum Handeln |
| `link` | ein Text, der wie ein Link funktioniert |

### Den Benutzer wählen lassen

| Funktion | Teil |
|---|---|
| `segmented(id, &mut sel, items)` | eine Auswahl aus nebeneinander liegenden Segmenten, für Filter oder Arten eines Zeitplans |
| `wizard_steps(id, steps, current, states)` | die Liste der Schritte neben einem Assistenten, der die Seite füllt |
| `date_picker` | ein Datum, gewählt in einem Monatskalender, der sich öffnet |
| `time_box` | eine Uhrzeit |
| `weekday_toggles` | die Wochentage als Bitmaske, für Zeitpläne |
| `calendar(id, &mut y, &mut m, &mut d, &DateRange)` | der Monatskalender von `date_picker` direkt auf der Seite, für einen Bereich oder ein eigenes Flyout |

`DateRange` sagt, was der Kalender auswählt und zwischen welchen Daten. `CAL_DAY` wählt einen Tag. `CAL_WEEK` wählt eine
ISO-Woche und liefert ihren Montag. `CAL_MONTH` wählt einen Monat und liefert seinen ersten Tag.

### Eine Karte zeigen, die eine Sache tut

`action_card(id, name, &CardDesc)` ist eine Karte oder eine Listenzeile, die genau eine Sache tut, wenn man sie wählt.
Das ist zum Beispiel eine Vorlage auf einer Startseite oder eine zuletzt benutzte Datei.

| Was sie zeigen kann | Hinweise |
|---|---|
| Titel | mit einem Symbol und einem Badge daneben |
| Text | umbrochen oder abgeschnitten |
| Randnotiz | am hinteren Ende |
| Bildfläche | mit einer Zeichnung deiner App |

Das Aussehen stellst du vor dem Aufruf ein:

| Einstellung | Wirkung |
|---|---|
| `next_size` | die Breite der Karte |
| `ST_SUBTLE` | eine Listenzeile statt einer Karte |
| `ST_CHECKED` | ausgewählt |
| `ST_DISABLED` | nicht wählbar |

Karten in einer Reihe sind alle so hoch wie die Reihe. Eine Karte ist ein Tabstopp. Screenreader und Skripte sehen eine
Schaltfläche mit dem Namen `name`. Der Code steht in [`ui/action_card.rs`](../../../lib/ui/action_card.rs).

### Eine Benachrichtigung zeigen, oder dass die App beschäftigt ist

| Funktion | Teil |
|---|---|
| `toast(kind, title, msg, ms)` | eine Benachrichtigung, die nach `ms` Millisekunden verschwindet, bei 0 nach 5 Sekunden. Die Arten sind `IB_INFO`, `IB_SUCCESS`, `IB_WARNING` und `IB_ERROR`. |
| `toast_host()` | zeichnet die Benachrichtigungen. Rufe es einmal pro Frame auf, als Letztes. |
| `spinner(id, size)` | ein drehender Ring, während etwas lädt |
| `progress_indeterminate(id)` | ein Fortschrittsbalken ohne bekanntes Ende |

Screenreader und Skripte sehen an einer Benachrichtigung drei Dinge: die Karte mit ihrem Titel, die Meldung
(`text:"…"`) und die Schaltfläche zum Schließen.

## Bereiche andocken lassen

Ein Dock-Bereich hat in der Mitte dein Dokument und links, rechts und unten Panels. Die Panels sind Tabs in Gruppen,
dazwischen liegen Trenner. Der Benutzer kann:

* einen Tab auf eine Ablagemarke ziehen und so das Panel verschieben,
* ein Panel in ein eigenes kleines Fenster lösen und wieder andocken,
* ein Panel ausblenden,
* eine Seite zu einer schmalen Leiste mit Symbolen einklappen.

Deine App behält das Layout in einem `DockState` und beschreibt ihre Panels in jedem Frame. Der Bereich gibt dann die
Plätze heraus, und du füllst sie nacheinander:

```rust
// Zustand: dock: DockState (am Anfang DockState::load(&text), zum Speichern dock.save())
let panels = [
    DockPanel::new(P_FILES, "Dateien", IC_FOLDER).at(DOCK_LEFT, 0),
    DockPanel::new(P_OUTLINE, "Gliederung", IC_BULLETED_LIST).at(DOCK_LEFT, 0), // ein Tab daneben
    DockPanel::new(P_PROPS, "Eigenschaften", IC_SETTINGS).at(DOCK_RIGHT, 0),
    DockPanel::new(P_OUTPUT, "Ausgabe", IC_DOCUMENT).at(DOCK_BOTTOM, 0).flags(DP_NOCLOSE),
    DockPanel::new(P_HISTORY, "Verlauf", IC_HISTORY).at(DOCK_RIGHT, 1).flags(DP_HIDDEN),
];
ui.dock_begin(ID_DOCK, &mut self.dock, &panels); // füllt den Rest der Box (oder next_size)
while let Some(p) = ui.dock_next(&mut self.dock) {
    match p {
        DOCK_CENTER => self.document(ui), // die Mitte, immer zuerst
        P_FILES => self.files(ui),        // jedes in einer senkrechten Box, die abschneidet
        _ => {}
    }
}
if ui.dock_end(&mut self.dock) {
    self.settings_dirty = true; // der Benutzer hat das Layout geändert: self.dock.save() speichern
}
```

Ein Befehl der App, etwa ein Menüeintrag oder Strg+3, kann ein Panel zeigen und ihm die Tastatur geben:

```rust
self.dock.focus(P_PROPS);
```

Der Code steht in [`ui/dock.rs`](../../../lib/ui/dock.rs).

### Ein Panel beschreiben

`DockPanel::new` bekommt eine Id, einen Titel und ein Symbol. Die Id darf nicht 0 sein. Sie sollte sich nie ändern,
denn das gespeicherte Layout verweist auf sie.

`DockPanel::at(side, group)` legt nur den *ersten* Platz fest. Panels mit derselben Gruppennummer beginnen als Tabs
einer Gruppe, und die Gruppen folgen einander nach ihrer Nummer. Links und rechts liegen die Gruppen übereinander,
unten nebeneinander.

| Flag | Wirkung |
|---|---|
| `DP_HIDDEN` | ist am Anfang ausgeblendet |
| `DP_NOCLOSE` | hat keine Schaltfläche zum Ausblenden |
| `DP_NOFLOAT` | wird nie gelöst |
| `DP_GROUP` | nimmt seine ganze Gruppe mit, siehe [Eine ganze Gruppe bewegen](#eine-ganze-gruppe-bewegen) |
| `DP_ASK` | wird nicht sofort ausgeblendet. `DockState::hide_asked` liefert seine Id, damit deine App erst fragen und dann `hide` aufrufen kann. |

Ein Panel, das deine App nicht mehr beschreibt, bleibt im Layout, wird aber nicht gezeigt.

### Was der Benutzer mit der Maus tun kann

Jede Gruppe hat einen Streifen mit ihren Tabs, ein Menü, eine Schaltfläche zum Einklappen und eine zum Ausblenden. Das
Menü kann das Panel lösen, an einer Seite andocken oder ausblenden und die Seite einklappen.

| Aktion | Ergebnis |
|---|---|
| Einen Tab ziehen | verschiebt dieses Panel |
| Den leeren Teil eines Streifens ziehen | verschiebt die ganze Gruppe |
| Über einer Marke am Rand des Bereichs loslassen | dockt an dieser Seite an |
| Über einer Marke auf einer Gruppe loslassen | dockt als Tab an, oder vor oder nach der Gruppe |
| Über einem Tab-Streifen loslassen | fügt den Tab dort ein |
| Woanders loslassen, auch außerhalb des Fensters | das Panel schwebt in einem Werkzeugfenster |
| Einen Trenner ziehen | ändert die Größe, das Layout merkt sie sich |
| Esc | bricht das Ziehen ab. Das Loslassen ist dann kein Klick. |

Ein schwebendes Fenster kommt auf mehreren Wegen zurück. Seine Tabs lassen sich auf die Marken ziehen. Seine
Pin-Schaltfläche oder ein Doppelklick dockt es dort an, wo es herkam. Seine Schließen-Schaltfläche blendet die Panels
aus.

> **Hinweis:** Das Ziehen beginnt erst, wenn die Taste `DOCK_HOLD_MS` (300 ms) lang gehalten wurde. So verschiebt oder
> löst ein Verrutschen beim Klicken kein Panel. Klicks, Doppelklicks, das Menü und die Trenner brauchen kein Halten.

### Eine ganze Gruppe bewegen

Manche Panels gehören zusammen, zum Beispiel die Entwicklerwerkzeuge einer App. Gib ihnen `DP_GROUP`. Solange ein
solches Panel der gezeigte Tab ist, bewegen oder lösen diese Aktionen alle Tabs seiner Gruppe:

* die Einträge "Links / Rechts / Unten andocken" und "Lösen" im Menü der Gruppe,
* ein Doppelklick auf den leeren Teil des Streifens.

Die Tabs behalten ihre Reihenfolge, und der gezeigte bleibt der gezeigte. Ohne das Flag nehmen diese Aktionen nur das
gezeigte Panel. Ein Doppelklick auf einen Tab löst immer nur dieses Panel.

Eigene Befehle der App tun dasselbe mit `DockState::dock_group_to(id, side)` und `float_group(id, rect)`.

### Das Layout im Code ändern

Diese Methoden von `DockState` ändern etwas:

| Methode | Wirkung |
|---|---|
| `show`, `hide`, `toggle` | blenden ein Panel ein oder aus |
| `focus` | zeigt ein Panel und gibt ihm die Tastatur |
| `activate` | macht ein Panel zum gezeigten Tab seiner Gruppe |
| `float`, `dock_to` | löst ein Panel, dockt es an einer Seite an |
| `float_group`, `dock_group_to` | dasselbe für die ganze Gruppe |
| `collapse` | klappt eine Seite ein oder wieder auf |
| `set_size` | die Größe einer Seite |
| `reset` | wieder das erste Layout |

Diese sagen dir, wie es gerade ist, für Menüs und Statuszeilen:

| Methode | Liefert |
|---|---|
| `groups(side)` | die Tab-Gruppen einer Seite |
| `floats()` | die Panels jedes schwebenden Fensters |
| `hidden_panels()` | die ausgeblendeten Panels |
| `side(id)` | wo ein Panel ist |
| `visible` | ob es angedockt ist oder schwebt, also nicht ausgeblendet ist |
| `front` | ob es der gezeigte Tab seiner Gruppe ist |
| `shown` | ob sein Inhalt auf dem Bildschirm ist |
| `size` | die Größe einer Seite |

`show` bringt ein Panel zwischen die Nachbarn zurück, die es in seiner Gruppe hatte, je nachdem, welche schon wieder da
sind. Panels, die einzeln ausgeblendet und in beliebiger Reihenfolge wieder gezeigt werden, behalten so ihre
Reihenfolge der Tabs. Auch `save` und `load` bewahren sie.

### Das Layout speichern

`save()` liefert ein paar Zeilen Text, und `load(text)` liest sie. Die erste Zeile ist `dock 1`. Ist der Text kein
Dock-Layout, liefert `load` den Wert `None`. Unbekannte Zeilen und falsche Werte werden übersprungen.

### Die Tastatur benutzen

| Tasten | Wirkung |
|---|---|
| Links, Rechts, Pos1, Ende | wechseln den Tab, solange der Streifen den Fokus hat. Der Streifen einer Gruppe ist ein Fokusstopp. |
| Menütaste, Umschalt+F10 | öffnen das Menü der Gruppe |
| Strg+Bild ab, Strg+Bild auf | wechseln den Tab, solange der Fokus irgendwo in der Gruppe ist |

Ein gespiegeltes Fenster für eine Sprache von rechts nach links zeigt die linke Seite rechts, samt ihren Marken. Menüs
und Marken nennen die Seiten so, wie der Benutzer sie sieht.

### Das Andocken in Skripten testen

Ein einfaches `drag` dauert 128 ms und kommt nie über das Halten hinaus. Sag dem Skript, dass es länger halten soll:

```uis
drag tab:"Eigenschaften" 460,200 hold 320     # halten, dann ziehen

down tab:"Eigenschaften"                      # dasselbe in einzelnen Schritten
wait 320
move 460,200
up
```

Ein `move` während des Haltens zählt nicht zum Ziehen. Das erste schwebende Fenster ist `window 501`, wenn die Id des
Bereichs 500 ist. Nach `window any` zieht ein `drag` mit `hold 320` seinen Tab auf eine Marke des Hauptfensters.

Die App `apps/docktest` testet das alles:

| Thema | Skripte in ihrem Ordner `tests/` |
|---|---|
| Maus | `drag.uis`, `hold.uis`, `float.uis`, `group.uis` |
| Layout | `layout.uis`, `save.uis`, `load.uis`, `order.uis` |
| Tastatur, rechts nach links, Bilder | `keys.uis`, `rtl.uis`, `shots.uis` |

### Einzelheiten

* **Was man beim Halten sieht.** Ist die Zeit um, wird der Mauszeiger zum Verschiebecursor, und der Tab zeigt, dass er
  bewegt werden kann. Zeichenroutinen bekommen `DOCK_TAB_HOLD` in `sp.flags` von `StyleShell::dock_tab`. Beim leeren
  Teil eines Streifens zeigen es alle Tabs der Gruppe.
* **Wann das Ziehen beginnt.** Wenn der Zeiger die übliche Schwelle überschreitet, gemessen von der Stelle, an der er
  am Ende des Haltens ist. Bewegung während des Haltens bricht nichts ab und zählt nie.
* **Loslassen ohne Ziehen.** Es ist ein Klick, wenn es über dem Tab geschieht. Esc bricht auch das Halten ab.
* **Schwebende Fenster.** Sie sind Werkzeugfenster (`WF_TOOL`), höchstens sechs (`DOCK_FLOAT_MAX`).
* **Ihre Ids.** Im Hauptfenster sind es `ID + 1 .. ID + DOCK_FLOAT_MAX`, allgemein `dock_float_id(ID, window, k)`. Ein
  Bereich mit derselben Id in einem anderen Fenster löst seine Panels in eigene Fenster.
* **Zeichenroutinen.** Es sind `StyleShell::dock_*`. Die mitgelieferten benutzen die Tokens des Themes.
* **JFPainter** benutzt ein anderes Modell: Seine Paletten schweben im Hauptfenster. Siehe dort
  [`src/workspace/panels/dock.rs`](https://github.com/JFLibrary/JFPainter/blob/main/src/workspace/panels/dock.rs).

## Kleine Diagramme zeichnen

Diese Diagramme brauchen nur eine Liste von Werten:

| Funktion | Zeichnet |
|---|---|
| `sparkline(id, values, color)` | eine kleine Linie mit gefüllter Fläche, ohne Achsen |
| `bar_chart(id, labels, &[BarSeries], stacked)` | Balken nebeneinander oder gestapelt |
| `donut(id, &[DonutSlice], center, sub)` | einen Ring aus Segmenten, in der Mitte ein Text und eine kleinere Zeile |
| `legend(items)` | die Namen und Farben der Reihen |

Die Farbe 0 nimmt die nächste Farbe aus der Diagrammpalette des Styles.

## Ein Liniendiagramm über die Zeit zeichnen

`line_chart` zeigt Werte, die laufend hereinkommen, zum Beispiel Metriken oder Messwerte. Deine App behält jede Reihe
in einem `SeriesBuf`. Das ist ein Ring aus Punkten `(t, value)` mit fester Kapazität. Ist er voll, fällt der älteste
Punkt heraus. Das Diagramm wird in jedem Frame neu beschrieben:

```rust
// Zustand: p50, p95: SeriesBuf (SeriesBuf::new(1200)), faults: Vec<(f64, &'static str)>
self.p50.push(t, 0.012); // t in s, nie kleiner als vorher; der Wert in s; f64::NAN ist eine Lücke
let series = [
    LcSeries::new("p50", &self.p50).unit(LcUnit::Secs),
    LcSeries::new("p95", &self.p95).pal(3).unit(LcUnit::Secs),
];
let crit = ui.color(T_CRIT);
let marks: Vec<LcMarker> = self.faults.iter().map(|f| LcMarker::line(f.0, f.1).color(crit)).collect();
let slo = [LcThreshold::new(0.25, "SLO 250 ms")];
let chart = LineChart::new(&series).name("Latenz").follow(60.0).y_range(0.0, f64::NAN).markers(&marks).thresholds(&slo);
ui.next_size(-1, 240); // die Zeichenfläche mit ihren Achsen und der Legende darunter
if let Some((i, t)) = ui.line_chart(ID_LATENCY, &chart) {
    // der Mauszeiger ist über Reihe i, an ihrem Punkt t
}
```

Dieses Diagramm zeigt zwei Latenzen in den letzten 60 Sekunden. Jede Störung ist eine senkrechte Linie, und die Grenze
von 250 ms ist gestrichelt.

### Die Zeitachse einstellen

| Einstellung | Bedeutung |
|---|---|
| `follow(span)` | zeigt die neuesten `span`. Solange es weniger Daten gibt, beginnt die Ansicht beim ersten Punkt. |
| `x_range(a, b)` | zeigt einen festen Ausschnitt. Um ein Diagramm anzuhalten, merke dir `chart.view()` und gib es hier an. |
| `x_axis` | wie die Achse beschriftet wird, mit einer der Konstanten unten |

| Konstante | Beschriftung |
|---|---|
| `LX_SECS` | Zeit in Sekunden, der Standard: `0:05`, `1:00`, `1:30`, ab einer Stunde `1:00:00`. Unter einer Sekunde mit Nachkommastellen. |
| `LX_NANOS` | dasselbe für eine Uhr in Nanosekunden, zum Beispiel die einer Simulation |
| `LX_NUM` | einfache Zahlen |

### Die Werteachse einstellen

`y_range(from, to)` legt die Enden fest. Ein Ende mit NaN ist automatisch: Es umfasst die sichtbaren Werte und die
Schwellen, bis zum nächsten Teilstrich. Die Teilstriche haben runde Abstände (1, 2, 2,5 oder 5 × 10^k).

Die Einheit der ersten Reihe beschriftet die Achse:

| Einheit | Beispiel |
|---|---|
| `LcUnit::Secs` | ns, µs, ms oder s, was gerade passt |
| `LcUnit::Si("B")` | kB, MB, GB. Auch für `"bit/s"`. |
| `LcUnit::Num("req/s")` | 1,5k req/s. Auch für `"%"`, und `""` gibt einfache Zahlen. |

`unit.text(v, ui.decimal_sep())` schreibt einen Wert genau so wie das Diagramm. Das ist nützlich für eine Kachel
daneben, die den aktuellen Wert zeigt.

### Reihen, Marker und Schwellen gestalten

| Teil | Wie er aussieht |
|---|---|
| Reihe | eine Linie. `.area()` füllt darunter durchscheinend. |
| Farbe einer Reihe | Farbe 0 nimmt die Palettenfarbe `.pal(k)`, ohne `.pal` die Farbe zum Index der Reihe |
| `LcMarker::line` | eine senkrechte Linie mit einem Schild oben |
| `LcMarker::range` | ein schattierter Bereich mit einem Schild oben |
| `LcThreshold` | eine gestrichelte Linie mit einem Schild am rechten Ende |

Schilder überlappen nie. Das Schild eines Markers nimmt die erste von bis zu drei Zeilen, in der Platz ist. Ist keiner
da, fällt das Schild weg. Die Karte beim Überfahren nennt die Marker unter dem Mauszeiger trotzdem, mit ihrer Zeit.

### Wie der Benutzer Werte abliest

Beim Überfahren erscheinen ein Fadenkreuz am nächsten Punkt, ein Punkt auf jeder Reihe und eine Karte mit den Werten
aller Reihen dort. `line_chart` liefert die Reihe, die dem Mauszeiger am nächsten ist, und dieses x. Ändern sie sich,
gibt es noch einen Durchlauf, damit eine Anzeige über dem Diagramm aktuell ist.

Die Zeichenfläche ist auch ein Tabstopp mit einem eigenen Cursor. Fadenkreuz und Karte folgen ihm:

| Taste | Wirkung |
|---|---|
| Links, Rechts | der vorige oder nächste Punkt der Reihe |
| Auf, Ab | eine andere Reihe |
| Pos1, Ende | der erste oder letzte Punkt |
| Esc | beendet den Cursor |
| Klick | setzt den Cursor auf den Punkt unter dem Mauszeiger |

### Einzelheiten

* **Keine Punkte.** Das Diagramm zeigt seinen Text `empty`. Der Standard ist "Keine Daten" in der Sprache der
  Oberfläche.
* **Viele Punkte.** Bis zu zwei Punkte pro Pixelspalte werden einzeln gezeichnet. Mehr werden zu einem Band pro Spalte,
  vom kleinsten bis zum größten Wert (`SeriesBuf::columns`). Darum sind 100 000 Punkte so schnell gezeichnet wie 500.
* **Cache.** Statistik und Zeichnung bleiben pro Id erhalten, bis sich die Ansicht oder `ver()` einer Reihe ändert.
  Eine Änderung liest die sichtbaren Punkte einmal, das dauert bei 100 000 etwa eine Millisekunde.
* **Hoher Kontrast.** Das Diagramm benutzt die Farben des Schemas und pro Reihe ein Strichmuster, auch in der Legende.
  Füllungen gibt es nicht.
* **Gespiegelte Fenster.** Die Zeichenfläche behält ihre Richtung von links nach rechts, die Legende wird gespiegelt.
* **Screenreader.** Sie bekommen einen Eintrag `K_CANVAS`, dessen Text das Diagramm zusammenfasst: "Latenz – p50:
  aktuell 12 ms, min. 9,8 ms, max. 41 ms; ...". Achsenbeschriftungen, Schilder und die Zeilen der Karte sind Einträge
  der Art `K_TEXT`.
* **Screenreader mit dem Cursor.** Der Text beginnt dann mit dem Punkt des Cursors, etwa
  "p95, 1:45: 88,1 ms. Latenz – ...". So lassen sich die Werte einzeln vorlesen.

Zum Ansehen und Testen dient die Seite "Metriken" von `apps/datagallery`. Ihre Skripte sind `tests/linechart.uis` und
`linechart_hc.uis`. `uitest --only chart` prüft den Ring und die Rechnung der Achsen.

## Sprachen

Eine App schreibt ihre Texte im Quellcode auf Deutsch. Ein Katalog bringt die Übersetzungen, das ist eine Tabelle mit
einer Spalte pro Sprache. JFLib nimmt dann die Spalte, die zum Benutzer passt.

### Eine App übersetzen

Ein Katalog ist eine TSV-Datei, ihre Zellen sind durch Tabs getrennt. Die erste Zeile nennt die Sprachen. Jede weitere
Zeile ist ein Text, zuerst das deutsche Original:

```text
de	en	fr
Neuer Job	New job	Nouvelle tâche
```

Installiere ihn beim Start der App:

```rust
ui::main!({
    i18n::set_catalog(i18n::Catalog::from_tsv(include_str!("locales/ui.tsv")));
    ui::launch(&DESC.translated(), App::new(), &style::STYLE)
});
```

| Aufruf | Übersetzt |
|---|---|
| `i18n::t(s)` | einen Text |
| `DESC.translated()` | den Titel, die Namen der Befehle und die Menüleiste einer statischen App-Beschreibung |
| `i18n::menu(table)` | ein statisches Menü, zum Beispiel ein Kontextmenü |

BackupCraft hat diese Aufrufe in einer eigenen Datei, `src/tr.rs`.

### Welche Sprache der Benutzer sieht

Es entscheidet das Erste, was davon vorhanden ist:

1. Die App hat selbst eine Sprache gewählt, zum Beispiel auf ihrer Einstellungsseite: `i18n::set_language(LANG_EN)`
   oder `set_language_code("fr")`.
2. Die Option `--lang` oder die Variable `jfgui_LANG`. Beide nehmen eine Sprache wie `fr-CA` oder eine Liste wie
   `fr-CA:en`. `ui::main!` liest sie.
3. Mit einem Fenster die Sprachen des Systems:

| System | Quelle |
|---|---|
| Windows | die Sprachen der Oberfläche |
| Linux | `LANGUAGE`, `LC_*`, `LANG` |
| macOS, Smartphones, Browser | die Sprachen, die der Benutzer dort bevorzugt |

Hat der Katalog die Sprache nicht, zeigt die App Englisch, und ohne Englisch den Originaltext.

> **Hinweis:** Ein Lauf ohne Fenster bleibt deutsch, damit seine Bilder auf jedem Rechner gleich sind. Ein Skript wählt
> mit `#!args --lang ar` eine andere Sprache.

### Die Texte der Bibliothek

Auch die Bibliothek hat Texte: im Dateidialog, in den Namen der Tastenkürzel, in der Datumsauswahl, im Baum, in den Tabs
und in der Befehlsleiste. Sie folgen der Sprache deines Katalogs. `i18n::library_languages()` nennt die Sprachen, die
sie kennen: Deutsch, Englisch, Französisch, Spanisch, Italienisch, Niederländisch, Polnisch, Arabisch und Hebräisch. Für
jede andere Sprache gibt es Englisch.

| Deine App | Was zu tun ist |
|---|---|
| hat keinen Katalog | sie bleibt deutsch, auch die Texte der Bibliothek |
| hat Texte, die keine Übersetzung brauchen | installiere einen Katalog, der nur Sprachen nennt: `Catalog::from_tsv("de\ten\tfr\tar\n")`. Dann folgt die Bibliothek dem Benutzer. |
| hat weniger Sprachen als die Bibliothek | füge `Catalog::with_library_languages()` an. In den zusätzlichen Sprachen folgen die Texte der Bibliothek dem Benutzer, Arabisch und Hebräisch spiegeln das Fenster. Deine Texte erscheinen auf Englisch. |

Die Demos und `apps/gallery` benutzen den letzten Weg. Im Browser bleiben Arabisch und Hebräisch außen vor, weil das
Paket keine Schrift dafür hat. Diese Benutzer bekommen Englisch.

## Die Übersetzungskataloge prüfen

Dieser Befehl vergleicht die Texte in den Quellen mit den Katalogen, für jede App, die einen hat
(`apps/NAME/**/locales/*.tsv`), und für die Bibliothek:

```sh
python build_rs.py i18n                  # alle Apps und die Bibliothek
python build_rs.py i18n APP              # die Lücken einer App, auch ihre unbenutzten Zeilen
python build_rs.py i18n lib              # tr("…") der Bibliothek gegen LIB_TEXTS
python build_rs.py i18n APP --update     # die fehlenden Texte in den Katalog eintragen
python build_rs.py i18n --check          # was die Testsuite ausführt
```

Der Code steht in [`tools/i18n_check.py`](../../../tools/i18n_check.py).

### Den Bericht lesen

| Meldung | Bedeutung |
|---|---|
| `missing` | Ein Text der Quellen hat keine Zeile. Die App zeigt ihn in jeder Sprache auf Deutsch. |
| `untranslated` | Eine Zeile hat für eine Sprache eine leere oder gar keine Zelle. |
| `unused` | Der Text einer Zeile ist kein String-Literal der App mehr. Diese Zeilen werden nur gezählt. `--unused` oder `i18n APP` listet sie auf. |
| `error` | Eine Übersetzung ist falsch, siehe unten. |

Das sind Fehler:

* Die Platzhalter weichen vom Original ab: `{}`, `{0}`, `{name}` oder die Arten wie in `{n, number}`.
* Einem `plural` fehlt `other` oder eine Kategorie seiner Sprache. Polnisch (`pl`) braucht `one few many`, Englisch
  (`en`) benutzt nie `few`.
* Die Übersetzung eines `tf`-Textes benutzt mehr als `"{}"`. `i18n::fill` füllt nur diese.
* Eine Meldungsvorlage hat Formate oder Namen.
* Ein Text ist in zwei Zeilen verschieden übersetzt.

### Fehlende Texte eintragen

`--update` trägt jeden fehlenden Text als Zeile mit leeren Zellen ein. Die Zeilen kommen ans Ende des Katalogs, dessen
Texte aus demselben Ordner stammen (`src/` oder `crates/`), in der Reihenfolge der Quellen. Vorhandene Zeilen ändern sich
nie. Bis du die Zellen füllst, zeigt die App dort Deutsch.

Die Testsuite führt `i18n --check` aus. Sie scheitert an Fehlern und an Lücken in Katalogen, die als vollständig gelten.
Diese stehen in der Liste `COMPLETE`, zurzeit sind es alle und die Bibliothek. In anderen Katalogen werden Lücken nur
gezählt.

### Welche Texte gefunden werden

| Stelle im Code | Hinweise |
|---|---|
| `t("…")`, `tc("…")`, `tr("…")` | nicht das eigene `i18n::tr` der Bibliothek |
| `tf("…")` | ein Text mit Platzhaltern `{}` |
| `msg!`, `Msg::new`, `phrase` | ihre Vorlagen |
| `list(&TABLE)` | die Texte der Tabelle |
| eine Tabelle mit der Marke `// i18n` | `// i18n: name title` nimmt nur diese Felder. Am Ende einer Zeile markiert `… // i18n` diese Zeile. |
| `Command::new`, `Mi::*` | ihre Beschriftungen, wenn die App ihre Befehlstabelle und ihre Menüs übersetzt |
| Dateien `PERMISSIONS` der App | die Begründungen der `ask`-Zeilen. Der Berechtigungsdialog liest sie über den Katalog. |

Ein Text, den die Bibliothek übersetzt (`LIB_TEXTS`), braucht keine Zeile, wenn die App ihren Katalog mit
`i18n::set_catalog` installiert, denn `t` greift dann auf die Bibliothek zurück. Ein Katalog, den die App selbst liest,
also ohne `Catalog::from_tsv`, nennt seine Sprachen in einem Kommentar: `# languages: de en fr`.

### Eine App außerhalb des Repositorys prüfen

Gib den Pfad der App an. Ein relativer Pfad zählt vom aktuellen Ordner, und in der App selbst geht `.`:

```sh
python tools/i18n_check.py ../BrowserGUI --update
```

Ein bloßer Name meint zuerst `apps/NAME` des Repositorys. Das Werkzeug liest alle Ordner der App außer den Ausgaben des
Builds (`build/`, `target/`), versteckten Ordnern und Git-Submodulen, etwa einer Engine, die über den Pfad eingebunden
ist. Fundstellen nennt es ab dem Ordner, in dem die App liegt, zum Beispiel `BrowserGUI/src/main.rs:12`.

## Texte sortieren und vergleichen

Nach Codepunkten sortiert steht "ä" hinter "z". `i18n::collate(a, b)` sortiert, wie es der Benutzer erwartet, nach den
Regeln seiner Formatregion und wie `CompareStringEx` von Windows. Zuerst zählen die Grundbuchstaben, dann die Akzente,
dann die Großschreibung: "a" < "A" < "ä" < "b".

```rust
let coll = i18n::collator().numeric(true);              // "Datei 2" vor "Datei 10"
coll.sort(&mut rows, |r| &r.name);                      // macht einen Sortierschlüssel pro Zeile
```

Es gelten die Regeln der Sprache. Im Schwedischen stehen å ä ö nach z, im Spanischen ñ nach n, im Tschechischen ch nach
h, im Türkischen ı vor i.

| So entsteht ein Collator | Für |
|---|---|
| `i18n::collator()` | die Sprache des Benutzers |
| `Collator::new("de-DE")` | eine feste Sprache |
| `Locale::collate` | einen Vergleich für eine feste Region |

| Option oder Methode | Wirkung |
|---|---|
| `.numeric(true)` | vergleicht Zahlen nach ihrem Wert |
| `.strength(COLL_SECONDARY)` | ignoriert Groß- und Kleinschreibung |
| `.phonebook(true)` | die Reihenfolge des deutschen Telefonbuchs (ä = ae) |
| `.key(s)` | ein Sortierschlüssel |
| `.sort(&mut rows, …)` | sortiert und macht den Schlüssel einmal pro Zeile |

Sortiere so die Zeilen eines Grids, wenn `sort_changed` kommt. `datagallery` tut es mit
`coll.compare(x.name, y.name)`, der Dateidialog tut es schon von selbst.

### Groß- und Kleinschreibung ändern oder ignorieren

| Funktion | Hinweise |
|---|---|
| `i18n::to_upper(s)`, `to_lower(s)` | ganz Unicode (aus ß wird SS, das Schluss-Sigma) und das türkische i |
| `fold(s)` | bringt einen Text in eine Form zum Vergleichen ohne Groß- und Kleinschreibung |
| `eq_ignore_case(a, b)` | ob zwei Texte bis auf die Groß- und Kleinschreibung gleich sind |
| `_in(lang, s)` am Ende des Namens | dasselbe für eine angegebene Sprache, wie bei `to_upper_in` |

`str::to_lowercase` von Rust ist richtig, außer für Türkisch und Aserbaidschanisch. `to_ascii_lowercase` ist nur für
ASCII richtig.

## Meldungen mit Platzhaltern schreiben

Andere Sprachen ordnen Wörter anders und bilden den Plural anders. `i18n::msg` füllt eine Meldung so, dass eine
Übersetzung umstellen und beugen kann. Es versteht einen Teil von ICU MessageFormat:

```rust
let s = i18n::msg(i18n::t("{n, plural, =0 {Keine Dateien} one {# Datei} other {# Dateien}} in {dir}"),
                  &[("n", count.into()), ("dir", name.into())]);
```

Für den Ordner "Bilder" entsteht so "3 Dateien in Bilder", "1 Datei in Bilder" oder "Keine Dateien in Bilder".

| Platzhalter | Wird zu |
|---|---|
| `{name}`, `{0}`, `{}` | einem Argument nach Name, nach Nummer oder dem nächsten |
| `{n, number}` | einer Zahl mit Tausendertrennzeichen |
| `{n, number, percent}` | einer Prozentangabe |
| `{n, number, integer}` | einer ganzen Zahl |
| `{n, number, size}` | einer Größe in Bytes |
| `{n, number, currency/EUR}` | einem Geldbetrag |
| `{d, date}`, `{d, date, long}` | einem Datum, kurz oder lang |
| `{d, time}`, `{d, datetime}` | einer Uhrzeit, oder Datum und Uhrzeit |
| `{n, plural, ...}` | einem von mehreren Texten, je nach Zahl |
| `{g, select, ...}` | einem von mehreren Texten, je nach Wort |
| `'{'` | der Klammer selbst |

Ein Datum übergibst du als `datetime::Civil`. Ein `plural` benutzt die CLDR-Kategorien der Sprache der Oberfläche:
`zero one two few many other`. Darin passt `=N` auf eine genaue Zahl, `#` steht für die Zahl, und `offset:N` zieht
vorher N ab.

## Zahlen, Datum und Geld formatieren

Zahlen und Daten folgen der Formatregion des Benutzers, `i18n::locale()`. Sie muss nicht die Sprache der Oberfläche
sein.

| Woher die Formatregion kommt | Wann |
|---|---|
| `--lang`, `jfgui_LANG` | immer, wenn eines davon gesetzt ist |
| die Region in den Einstellungen | Windows |
| `LC_TIME`, `LANG` | Linux |
| die erste Sprache des Benutzers | sonst |
| `de-DE` | in einem Lauf ohne Fenster |

| Funktion | Beispiel auf Deutsch |
|---|---|
| `i18n::fmt_int` | 1.234.567 |
| `fmt_num(v, decimals)` | 1.234,56 |
| `fmt_percent` | 25 % für 0,25 |
| `fmt_currency(v, "USD")` | 1.234,56 $ |
| `fmt_money` | dasselbe in der Währung der Region |
| `fmt_size(bytes)` | 1,5 MB |
| `fmt_date(&civil, DATE_SHORT)` | 17.10.2026 |
| `fmt_date(&civil, DATE_LONG)` | 17. Oktober 2026 |
| `fmt_time`, `fmt_date_time` | 19:58, oder Datum und Uhrzeit |

`locale()` beantwortet auch `.first_weekday()`, `.rtl()` und `.decimal()`. `Locale::get("en-GB")` formatiert für eine
feste Region. Zahlenfelder und die Datumsauswahl benutzen das Format des Benutzers.

## Sprachen von rechts nach links unterstützen

Arabisch, Hebräisch, Persisch und Urdu schreibt man von rechts nach links. Ist die Sprache der Oberfläche eine davon
(`i18n::rtl_language()`), wird jedes Fenster als Ganzes gespiegelt, wie Windows es mit `WS_EX_LAYOUTRTL` tut. Du
schreibst die Oberfläche wie immer.

| Teil | In einem gespiegelten Fenster |
|---|---|
| Boxen, Menüs, Bedienelemente | werden gespiegelt, auch Bildlaufleisten, Untermenüs, Kontrollkästchen und Schieberegler |
| Text, Bilder, Canvas | behalten ihre Richtung |
| Symbole mit einer Richtung | werden getauscht: Pfeilspitzen, Zurück und Vor, Rückgängig und Wiederholen, Einzug |
| Mauszeiger | wird bei der Eingabe gespiegelt |
| Links und Rechts ohne Zusatztaste | tauschen, damit die Tasten zum Bild passen |

Um deine App gespiegelt zu sehen, starte sie mit `--rtl`. Im Code ist das `ui.set_rtl(Some(true))`. `--ltr` oder
`Some(false)` schaltet das Spiegeln ab.

### Inhalt schützen, der nicht kippen darf

Textfelder, Canvas, Farbflächen, Verschiebe- und Winkelfelder der Bibliothek behalten ihre Richtung schon. Für einen
eigenen Bereich tust du dasselbe so:

```rust
ui.ltr_begin(x, w);             // die Spalten x .. x + w behalten ihre Reihenfolge
let px = ui.ltr_x(mx);          // der Mauszeiger in diesem Bereich
// ... zeichnen ...
ui.ltr_end();
```

Eine App, die für `textbox_surface` selbst Text setzt, umschließt ihn auf diese Weise.

### Logische und physische Koordinaten

Layout, `last_rect` und Treffertests bleiben logisch: Das erste Kind einer Box ist ihr Anfang, und der ist jetzt rechts.
Gespiegelt werden die aufgezeichneten Befehle, vor dem Rendern. Rechtecke, die die Oberfläche verlassen, sind physisch.
Das sind `expect rect` in Skripten, der Agent, Popup-Fenster und die Treffertests der Plattform.

### Zeilen mit Text von rechts nach links

Eine Zeile mit solchen Zeichen erscheint in ihrer sichtbaren Reihenfolge, in gespiegelten Fenstern und in anderen. JFLib
benutzt den Bidi-Algorithmus von Unicode (`text::Text::set_bidi`), und die Ersatzschrift verbindet arabische Buchstaben.
Das gilt für Beschriftungen, Schaltflächen, Kontrollkästchen, Überschriften und Listen, und für Textfelder samt Cursor
und Auswahl.

Der Rich-Text- und der Code-Editor behalten solche Buchstaben vorerst in logischer Reihenfolge, weil ihre Cursor logisch
sind.
