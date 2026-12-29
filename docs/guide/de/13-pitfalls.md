# 13. Stolperfallen

Dieses Kapitel sammelt Fehler, die schnell passieren und schwer zu finden sind. Sieh hier nach, wenn ein Klick verloren zu
gehen scheint, ein Bild sich nicht aktualisiert oder ein Skript seine Datei nicht schreiben kann.

| Was du siehst | Lies |
|---|---|
| Klicks gehen verloren oder treffen das falsche Element | [Jedem Bedienelement eine eigene Id geben](#jedem-bedienelement-eine-eigene-id-geben) |
| zwei Fenster mit denselben Ids | [Dieselben Ids in mehreren Fenstern benutzen](#dieselben-ids-in-mehreren-fenstern-benutzen) |
| ein Bild ist veraltet, der Borrow-Checker beschwert sich | [Zeichnen und Bilder anzeigen](#zeichnen-und-bilder-anzeigen) |
| eine Aktion passiert mehrmals | [Den Frame richtig bauen](#den-frame-richtig-bauen) |
| das Programm endet, oder eine Datei wird nicht geschrieben | [Fehler, Dateien und Werkzeuge](#fehler-dateien-und-werkzeuge) |

## Jedem Bedienelement eine eigene Id geben

Zwei Bedienelemente mit derselben Id in einem Frame teilen sich ihren Zustand für Hover und Drücken. Klicks scheinen dann
verloren zu gehen, oder ein Klick auf das eine wirkt auf das andere. Das passiert oft neben Bedienelementen, die mehrere
Ids belegen. Ein Beispiel ist ein Textfeld unter einer Segmentauswahl: Deren Segmente benutzen schon `id + 1 ..`.

* Skripte geben ein `UIWARN` aus, wenn sich zwei Bedienelemente eines Durchlaufs eine Id teilen, mit beiden Positionen.
  `jfgui_DEBUG=1` tut das auch.
* `expect_nowarn` in einem Skript schlägt dann fehl.

## Dieselben Ids in mehreren Fenstern benutzen

Ids gelten je Fenster. Derselbe Code darf zwei Fenster mit denselben Ids bauen, etwa die Fenster eines Browsers. Jedes
Fenster behält je Id einen eigenen Zustand:

| Teil | Was jedes Fenster für sich behält |
|---|---|
| Textfelder | Cursor, Auswahl, Rückgängig-Schritte |
| Zustands-Slots (`ui.slot(id)`) | die gemessene Größe einer Box, die Bildlaufposition einer Ansicht |
| Code- und Rich-Text-Editoren | Bildlaufposition, Suchleiste, Vervollständigungsliste |
| Farb- und Schriftauswahl | die Felder, die Listen |
| Textfelder mit `TB_SPELL` | die Rechtschreibprüfungen und ihre Menüs mit Vorschlägen |
| Diagramme | die Zeichnungen, die Cursor der Liniendiagramme |
| Dock- und Fensterbereiche | `dock_begin`, `desk_begin` |
| weitere | der Dateidialog (`filedlg`), die Zeichenflächen von `canvas_damage`, das Ziel der Menütaste |

Zwei Fenster mit einer Dialogbox fester Id finden also jedes seine eigene Größe. Die Slots verschwinden mit dem Zustand des
Fensters (`window_destroy`). Ein Panel, das in ein Werkzeugfenster abgelöst wird, beginnt dort mit frischen Slots, auch
bei der Bildlaufposition.

Die Skripte `apps/viewtest/tests/perwindow.uis` und `apps/spelltest/tests/windows.uis` testen das.

### Was alle Fenster gemeinsam haben

* Theme und Schriftgröße der Code-Editoren
* die Rechtschreibprüfung
* den Ordner, den ein Dateidialog zuletzt benutzt hat, und `filedlg_paths()`
* die Ids der abgelösten Fenster des Docks: `id + 1 ..` des Bereichs

> **Hinweis:** Lösen zwei Fenster Panels aus ihren Dock-Bereichen ab, brauchen diese Bereiche verschiedene Ids.

### Welches Fenster ein Aufruf mit einer Id meint

Ein Aufruf mit einer Id meint das Fenster, das gerade gebaut wird, wenn es so ein Bedienelement hat. Sonst hängt es vom
Aufruf ab. Das gilt außerhalb der Durchläufe, also in `App::command` oder einer Aufgabe, und in einem Fenster ohne das
Bedienelement:

| Aufruf | Welches Bedienelement er nimmt |
|---|---|
| `code_status`, `code_events`, `code_diag` | das im ersten Fenster, das eines hat, das Hauptfenster zuerst |
| `code_popup_item`, `spell_errors` | dasselbe |
| `code_find`, `code_reveal` | den ersten Editor mit dieser Id, der als Nächstes gebaut wird |
| `richtext_link` | außerhalb der Durchläufe den Editor mit dieser Id in irgendeinem Fenster |
| `canvas_damage`, `canvas_gpu_damage` | die Zeichenfläche mit dieser Id in jedem Fenster |

## Zeichnen und Bilder anzeigen

### Eine Zeichenfläche zeigt ihre Änderung einen Frame zu spät

`ui.canvas(...)` merkt sich die Version des Inhalts, bevor du auf die Eingabe reagierst. Ändert deine Reaktion auf das
zurückgegebene `UiInput` den Inhalt, dann erhöhe die Version und ruf `ui.repass()` auf. Sonst zeigt der Renderer, der nur
geänderte Bereiche neu zeichnet, die Änderung einen Frame zu spät. `--verify-dirty` meldet das.

### Ein Bild aktualisiert sich nicht

Eine Surface, die du mit `image`, `draw_image` oder einem `Draw`-Objekt zeigst, wird an ihrer Version verglichen. Erhöhe
die Version bei jeder Änderung an den Pixeln.

### Der Borrow-Checker beschwert sich

`ui.canvas`, `ui.title()` und einige andere geben etwas zurück, das von `ui` geliehen ist. Klone oder kopiere den Wert vor
dem nächsten `ui`-Aufruf.

### Eine Überlagerung ragt über ihre Nachbarn

Fasse Überlagerungen auf einer Zeichenfläche in `ui.clip_push(rect)` und `ui.clip_pop()` ein. Dann verdecken sie nie
benachbarte Panels. Boxen, die du mit `next_rect` platzierst, vertragen sich mit normalen Kindern.

## Den Frame richtig bauen

### Immer schließen, was du öffnest

Diese Aufrufe gehören paarweise zusammen. Ruf den zweiten auch auf, wenn der erste „geschlossen“ zurückgegeben hat:

| Öffnet | Schließt |
|---|---|
| `flyout_begin` | `flyout_end` |
| `dialog_begin` | `dialog_end` |
| `window_begin` | `window_end` |
| `box_begin` | `box_end` |
| `list_begin` | `list_end` |

### Die Arbeit aus `frame` heraushalten

`frame` kann je Eingabeereignis mehrmals laufen, bis das Layout feststeht. Erledige größere Umbauten in `App::command`,
siehe [Kapitel 3](03-model.md).

## Fehler, Dateien und Werkzeuge

| Thema | Was du wissen musst |
|---|---|
| Panics | Sie beenden das Programm mit Exit-Code 3 und einer Absturzzeile auf stderr. |
| Decoder | Sie geben bei fehlerhafter Eingabe `ERR_*` zurück, statt eine Panic auszulösen. |
| Pfade unter Windows | `/` geht überall. Auch der Dateidialog liefert `/`. |
| `shot` und `dump` in einem Skript | Sie legen keine Ordner an. `build_rs.py test` tut das für seine Skripte. Startest du ein Skript selbst, leg sie vorher an. |
| Python-Skripte, die Quelltext ändern | `Path.write_text` schreibt unter Windows CRLF, nimm also `write_bytes`. |
| Heredocs der Shell | Sie machen aus `\\n` Zeilenumbrüche. |
