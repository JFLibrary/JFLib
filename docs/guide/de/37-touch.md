# 37. Der Finger

Apps mit JFLib lassen sich ohne eigenen Code mit dem Finger bedienen: Antippen, Scrollen, langes Drücken und
Schieberegler verhalten sich, wie man es erwartet. Dieses Kapitel brauchst du, wenn ein eigenes Bedienelement anders
reagieren soll, zum Beispiel eine Zeichenfläche, die mit zwei Fingern zoomt. Die Gesten sind auf jeder Plattform gleich,
deshalb kann ein Skript sie überall testen.

| Du möchtest | Lies |
|---|---|
| wissen, was ein Finger tut | [Was ein Finger von selbst tut](#was-ein-finger-von-selbst-tut) |
| ändern, was ein Bedienelement mit dem Finger macht | [Festlegen, was ein Bedienelement mit dem Finger macht](#festlegen-was-ein-bedienelement-mit-dem-finger-macht) |
| mit zwei Fingern zoomen oder verschieben | [Mit zwei Fingern zoomen und verschieben](#mit-zwei-fingern-zoomen-und-verschieben) |
| einen Teil eines Bedienelements ziehbar machen | [Einen Teil eines Bedienelements ziehbar machen](#einen-teil-eines-bedienelements-ziehbar-machen) |
| wissen, ob der Benutzer mit dem Finger arbeitet | [Erkennen, ob Finger oder Maus benutzt wird](#erkennen-ob-finger-oder-maus-benutzt-wird) |
| Fenster mit dem Finger bewegen | [Fenster verschieben und ihre Größe ändern](#fenster-verschieben-und-ihre-größe-ändern) |
| das alles testen | [Den Finger testen](#den-finger-testen) |
| den Finger auf eine neue Plattform bringen | [Finger von einem neuen Host weitergeben](#finger-von-einem-neuen-host-weitergeben) |

## Was ein Finger von selbst tut

| Geste | Wirkung |
|---|---|
| antippen | ein Klick |
| wischen über etwas, das scrollt | scrollt es. Mit Schwung losgelassen rollt es weiter. |
| ziehen an Schieberegler, Trennleiste oder Titelleiste | bewegt sie, wie mit der Maus |
| berühren, während etwas weiterrollt | hält es an, ohne Klick |
| 100 ms ruhen | das Bedienelement gilt als überfahren (Hover), und ein Tooltip kann folgen |
| 400 ms ruhen | die rechte Taste, also funktioniert `ui.context_menu` |

Diese Teile der Bibliothek scrollen mit dem Finger:

* `ui.scroll_begin`, Listen, Datenansichten und `ui.vlist_begin`
* `ui.md_view`, die Textansichten und die Editoren
* die Konsole, Zeile für Zeile

Ansichten mit `SC_NOWHEEL` tun das nicht. Ein eigenes Bedienelement, das seine Position woanders hält, nimmt `canvas` und
dessen Eingabe. Dort ist `UiInput::ptype` gleich `PTR_TOUCH`.

### Kleine Bedienelemente sind leicht zu treffen

Ein Finger ist breiter als ein Mauszeiger. Ein Bedienelement, das in einer Richtung kleiner als 44 DIP ist (Pixel bei
100 % Skalierung), wird deshalb getroffen, als wäre es um seine Mitte herum 44 DIP breit.

* Das gilt nur für Berührungen auf dem Hintergrund: auf einer Titelleiste, einer leeren Leiste oder einer Stelle ohne
  Bedienelement.
* Wer ein anderes Bedienelement genau trifft, meint dieses. Nachbarn nehmen sich also nichts weg.
* Ein verdecktes Bedienelement wird nicht erreicht. Griffe und Trennleisten haben ihre eigene Breite.
* Das Bedienelement sieht den Finger um diese Strecke verschoben, deshalb springt ein Schieberegler nicht.
* Eine Maus merkt davon nichts, und nichts wird anders gezeichnet.

## Festlegen, was ein Bedienelement mit dem Finger macht

`ui.touch_take(flags)` ersetzt, was ein Bedienelement von selbst tun würde. Rufe die Funktion direkt nach dem
Bedienelement auf, in jedem Frame:

```rust
let inp = ui.canvas(ID_CANVAS, draw, user, version).clone();
ui.touch_take(TF_BOTH | TF_SLOP);          // beide Achsen, aber erst, wenn der Finger sich bewegt hat
```

Die Seite „Container“ von `apps/androidGallery` zeigt die Flags im Einsatz.

**Welche Richtung das Bedienelement will**

| Flag | Das Bedienelement will |
|---|---|
| `TF_H` | einen Finger, der sich seitwärts bewegt |
| `TF_V` | einen Finger, der sich nach oben oder unten bewegt |
| `TF_BOTH` | beide Richtungen. Der Druck kommt mit der Berührung. |
| `TF_DECLINE` | gar kein Ziehen. Antippen klickt weiterhin. Der Finger scrollt, was drumherum liegt, oder tut nichts. |
| `0` | nichts Besonderes. Der Finger scrollt, was drumherum liegt, und wo nichts scrollt, zieht er das Bedienelement. |

**Wann der Druck kommt**

| Flag | Bedeutung |
|---|---|
| `TF_SLOP` | mit `TF_BOTH`: erst, wenn der Finger sich bewegt hat. Eine Zeichenfläche wartet damit auf einen zweiten Finger. |
| `TF_HOLD` | erst nach dem Ruhen für die Zeit des langen Drückens, dann beginnt das Ziehen. Es gibt keine rechte Taste. Bis dahin scrollt der Finger, was drumherum liegt, und Antippen klickt weiterhin. |
| `TF_HOLD_LONG` | mit `TF_HOLD`: nach 600 ms statt nach der Zeit des langen Drückens. Die Titelleiste eines Panels nutzt das. |
| `TF_REST` | ein ruhender Finger drückt wie einer, der sich bewegt hat, ohne rechte Taste. Auf einer Zeichenfläche gibt das einen Farbtupfer. Ein Kontextmenü ist dann nicht erreichbar. |
| `TF_TWO` | zwei Finger gehören dem Bedienelement, siehe nächster Abschnitt |

## Mit zwei Fingern zoomen und verschieben

Ein Bedienelement mit `TF_TWO` bekommt zwei Finger für sich. Verbinde es mit `TF_BOTH | TF_SLOP`, damit ein Finger
abwartet, ob ein zweiter kommt. Lies die Geste direkt nach dem Bedienelement, in jedem Frame:

```rust
let inp = ui.canvas(ID_CANVAS, draw, user, version).clone();
ui.touch_take(TF_BOTH | TF_SLOP | TF_TWO | TF_REST);
if let Some(t) = ui.touch_two() {
    if t.began {
        // der Bildpunkt unter (t.start_x, t.start_y) und der jetzige Zoom sind der Anker
    }
    // Zoom = Zoom des Ankers * t.scale, und der Punkt des Ankers wandert nach (t.x, t.y): Zoomen und Verschieben in einem
}
```

| Feld von `TwoFingers` | Bedeutung |
|---|---|
| `x`, `y` | der Punkt zwischen den beiden Fingern |
| `start_x`, `start_y` | wo dieser Punkt war, als das Paar aufsetzte |
| `scale` | ihr Abstand im Vergleich zum Anfang. 1.0 ist gleich. |
| `began` | true beim ersten Lesen dieses Paars |
| `taken_back` | der Druck des ersten Fingers wurde zurückgenommen, siehe unten |

Mit `TF_TWO` lösen zwei Finger keinen Druck und keinen Klick aus. Die App bekommt einen Durchlauf, sobald sich einer von
ihnen bewegt. Hebt einer der beiden ab, ist die Geste zu Ende. Ein weiterer Finger bildet dann ein neues Paar.

### Wenn der erste Finger schon zu zeichnen begonnen hat

* **Sein Druck ist jünger als 200 ms:** Er wird für das Paar zurückgenommen, und `taken_back` ist true. Mach
  rückgängig, was der Druck begonnen hat. Sein Loslassen kommt wie üblich an.
* **Sein Strich ist älter:** Er geht weiter, und `touch_two` bleibt `None`, bis er endet.

### Jeden Finger lesen

Für andere Gesten liefert `ui.touch_fingers()` alle Finger, die aufliegen. Ein `Finger` hat diese Felder:

| Feld | Bedeutung |
|---|---|
| `id` | die Nummer des Fingers, solange er aufliegt |
| `x`, `y` | wo er jetzt ist |
| `down_x`, `down_y` | wo er aufgesetzt hat |
| `time_ms` | die Zeit seines letzten Messpunkts |

Das vollständige Beispiel ist die Ansicht von JFPainter
([`src/workspace/view.rs`](https://github.com/JFLibrary/JFPainter/blob/main/src/workspace/view.rs) dort).

## Einen Teil eines Bedienelements ziehbar machen

Manche Teile haben keine eigene Hitbox. Eine Hitbox ist das Rechteck, in dem ein Bedienelement den Zeiger bekommt. Der
Griff in einer Listenzeile ist ein Beispiel. Rufe `ui.touch_drag()` nach so einem Bedienelement auf: Ein Finger, der auf
seinem Rechteck beginnt, zieht dann, statt zu scrollen. `apps/androidGallery/pg_lists.rs` zeigt das. Mehr müssen Apps
nicht aufrufen.

## Erkennen, ob Finger oder Maus benutzt wird

`ui.touch_mode()` ist true, solange der Zeiger ein Finger ist, also wenn das letzte Zeigerereignis von einem Finger kam.
Unter Android und in einem Browser mit `pointer: coarse` ist es ab dem ersten Frame true.

In diesem Modus gibt es keinerlei Bildlaufleisten, auch keine von `ui.scrollbar`. Ihr Platz bleibt frei, deshalb springt
nichts; auf Telefon und Tablet (`ui.mobile()`) hält eine Ansicht keinen frei. Eine echte Maus holt sie zurück, auch über DeX oder USB, und unter Android zählt auch ihr Rad.

## Fenster verschieben und ihre Größe ändern

Die Titelleiste jedes Fensters (`window_begin`, Dialoge) bewegt es mit dem Finger in alle Richtungen, von der Stelle aus,
an der der Finger aufgesetzt hat.

| Titelleiste von | Wie sie sich bewegt |
|---|---|
| einem Dialog oder freien Fenster | sofort |
| einem Panel mit `WF_TOUCH_HOLD` | nach längerem Halten (`TF_HOLD` mit `TF_HOLD_LONG`) |
| dem Hauptfenster | nach Art des Systems, wo das System eine hat. Unter Windows verschiebt sie, rastet ein und reagiert auf doppeltes Antippen. |

Nimm `WF_TOUCH_HOLD` für ein Panel, das über etwas liegt, das man mit dem Finger bearbeitet, wie die Werkzeugfenster von
JFPainter. Eine Linie an der Unterkante der Leiste zeigt, wie weit das Halten ist. Für eine eigene Leiste liefert
`ui.touch_hold_part(id)` diesen Wert.

| Größe | Mit einem Finger |
|---|---|
| Rand zum Ändern der Größe, seitlich und unten | 14 DIP |
| Rand zum Ändern der Größe, an den Ecken | 32 DIP |
| Rand zum Ändern der Größe, oben | bleibt schmal, denn dort ist die Titelleiste |

Diese Größen gelten auch unter Windows, wo die Maus den Rahmen des Systems hat. `plat::reach_clamp` hält die Titelleiste
auf dem Bildschirm und an jeder Seite 48 DIP des Fensters.

## Die Bildschirmtastatur

Gibt ein Finger einem Textfeld den Fokus, erscheint die Tastatur. Sie verschwindet, wenn der Fokus das Feld verlässt.
Scrollen oder eine Maus verlangt nichts. Die Funktion dahinter ist `plat::touch_keyboard`.

| System | Wie es gemacht wird |
|---|---|
| Windows | `InputPane` über `IInputPaneInterop` |
| Wayland | `text-input-v3` folgt dem Fokus von selbst, also entscheidet der Compositor |
| X11 | gar nicht, es gibt niemanden, den man fragen könnte |
| Android | die Tastatur folgt dem Antippen oder Ziehen, nicht dem Scrollen |
| Browser | `#input` hat unter `pointer: coarse` das Attribut `inputmode="none"`, bis ein Textfeld den Fokus hat. So öffnet eine Berührung nicht die Tastatur. |

Ein Skript prüft das mit `expect keyboard shown`.

## Die Regeln im Einzelnen

Diesen Teil brauchst du, wenn eine Geste etwas Unerwartetes tut. Eine einzige Erkennung entscheidet für alle Plattformen
([`lib/ui/touch.rs`](../../../lib/ui/touch.rs)), auch über die Physik des Weiterrollens. Der *Slop* ist die Strecke, um die sich
ein Finger bewegen darf und noch als ruhend gilt: 8 DIP. Unter Android kommen der Slop, die Geschwindigkeiten und die Zeit
für das lange Drücken vom Gerät (`ViewConfiguration`).

### Antippen

Ein Finger, der innerhalb des Slops abhebt, klickt dort, wo er aufgesetzt hat. Drücken und Loslassen kommen in einem
Frame. Beginnt stattdessen ein Scrollen, ist deshalb kein Druck zu sehen. Ein Finger, der innerhalb des Slops von der
Schaltfläche rollt, klickt sie trotzdem.

### Scrollen

* Die Position folgt den Pixeln des Fingers, ohne Glättung.
* Die Richtung ist gesperrt. Eine Ansicht, die in beide Richtungen scrollt, bleibt frei, außer der Finger beginnt entlang
  einer Achse.
* Die innerste Ansicht nimmt, was sie kann, der Rest geht an die nächste.
* Der Weg des Slops geht nicht verloren und verursacht keinen Sprung. Er wird über die nächsten 16 DIP aufgeholt.

### Weiterrollen

| Eigenschaft | Wert |
|---|---|
| Geschwindigkeit, die es auslöst | 50 bis 8000 DIP/s, nach kleinsten Quadraten über die letzten 100 ms |
| kein Weiterrollen | der Finger ruhte 40 ms, bevor er abhob |
| Kurve und Reibung | die von `OverScroller` aus Android |
| Ende | es geht an dieselben Ansichten weiter und endet an der Grenze der letzten |

Ein Finger, der das Rollen anhält und sich dann weiterbewegt, scrollt erneut.

### Langes Drücken

Nach 400 ms kommt die rechte Taste. Unter Android gibt das System seine Rückmeldung für langes Drücken. Bewegt sich der
Finger danach, folgt dieselbe Entscheidung wie bei jeder anderen Bewegung.

Eine App, die beschäftigt war, bekommt den Finger verspätet. Dann zählt, wie lange der Finger selbst geruht hat, nach den
Zeiten seiner Messpunkte: Ein kurzes Tippen bleibt ein Klick, egal wie spät es behandelt wird. Solange nur das verspätete
Aufsetzen bekannt ist, zählen die 400 ms ab dem Moment, in dem die App es behandelt hat. Dasselbe gilt für den Hover nach
100 ms und für `TF_HOLD`.

### Zweiter Finger

Ein zweiter Finger nimmt dem ersten nichts weg.

| Der erste Finger | Wenn ein zweiter dazukommt |
|---|---|
| noch ist nichts entschieden | es ist kein Antippen und kein langes Drücken mehr |
| hebt ab, während er scrollt | das Scrollen geht mit dem anderen Finger weiter |
| hebt ab, während er drückt | der Druck endet |
| hebt in jedem anderen Fall ab | nichts passiert, bis der letzte Finger abhebt |

### Stift und System

* Solange ein Stift aufliegt oder schwebt, und noch 500 ms, nachdem er weg ist, gilt ein Finger als Handballen. Er löst
  kein Ereignis und keinen Fingermodus aus.
* Ein Stift, der aufsetzt, beendet die Finger auf dem Bildschirm.
* Das System kann einen Finger wegnehmen (`Cancel`). Ein Druck wird dann außerhalb von allem losgelassen, ohne Klick und
  ohne Weiterrollen.

### Welches Bedienelement den Finger bekommt

Bewegt sich ein Finger entlang einer Achse, bekommt ein Bedienelement, das diese Achse nimmt, Druck und Bewegungen wie von
einer Maus. Sonst scrollt eine Ansicht drumherum. `Ui::hit` liest die Achsen aus der Hitbox:

| Die Hitbox hat | Achse | Beispiele |
|---|---|---|
| `HB_GRAB_H`, `HB_GRAB_V` | wie der Name sagt | Schieberegler, `ui.canvas`, der Bildbetrachter, das Diagramm, die Teile einer Farbauswahl |
| den Zeiger `CUR_SIZE_WE` | seitwärts | Trennleisten, Griffe von Spalten |
| den Zeiger `CUR_SIZE_NS` | auf und ab | |
| den Zeiger `CUR_IBEAM` | seitwärts | ein Textfeld: seitwärts wird markiert, Wischen nach oben scrollt |
| einen diagonalen Zeiger, `CUR_MOVE`, `CUR_CROSS` | beide | |

Ein Bedienelement, das beide Achsen nimmt, bekommt den Druck schon beim Aufsetzen, ohne Slop. Ebenso jede Titelleiste
(`HB_DRAG`). Ein waagerechter Schieberegler in einer senkrechten Seite wird deshalb seitwärts gezogen, und senkrechtes
Wischen, das auf ihm beginnt, scrollt die Seite.

## Finger von einem neuen Host weitergeben

Ein Host ist der Teil, der die Bibliothek mit einer Plattform verbindet. Er gibt nur die rohen Finger weiter. Für jeden
Finger ruft er eine Funktion auf, in der Reihenfolge des Geschehens:

```rust
plat::finger(win, plat::FingerPhase::Down, id, x, y, age_ms);   // auch Move, Up, Cancel
```

| Argument | Bedeutung |
|---|---|
| `win` | das Fenster, wie bei jedem Zeigerereignis |
| `id` | die Nummer des Hosts für diesen Finger, solange er aufliegt. Ein zweiter Finger hat eine andere. |
| `x`, `y` | die Position in Pixeln dieses Fensters |
| `age_ms` | wie alt der Messpunkt jetzt ist. 0, wenn unbekannt. Die Geschwindigkeit braucht das, und ein Tippen, das spät behandelt wird, auch. |

* Ein Finger, der ohne `Up` verschwindet, bekommt ein `Cancel`.
* Die Maus-Emulation des Systems für diese Finger muss aus sein, denn ein Mausereignis beendet den Fingermodus.
* `plat::touch_primary()` sagt, ob der Hauptzeiger am Anfang ein Finger ist.
* Wo die Fenster in einer einzigen Oberfläche liegen (Browser, Android), ruft der Host stattdessen den Export
  `jfgui_finger(phase, id, x, y, age_ms)` auf, danach `jfgui_input`.
* Die Schleife der Laufzeit unter Windows und Linux hält ihre Uhr für einen Finger schon selbst am Laufen
  (`touch_busy`).

## Unterschiede zwischen den Plattformen

| System | Woher die Finger kommen |
|---|---|
| Android | jedes Werkzeug außer Maus und Stift |
| Browser | `pointerType` touch |
| Windows | `WM_POINTER` mit `PT_TOUCH` |
| Wayland | `wl_touch` |
| X11 | die Touch-Ereignisse von XInput 2.2 |

Auf dem Desktop gibt es keine Maus-Emulation, und kein Ereignis kommt doppelt.

### Windows

Der Code steht in `lib/plat/win_touch.rs`.

* Die Nachrichten `WM_POINTER*` kommen mit ihren zusammengefassten Messpunkten und Zeitstempeln. Behandelte erreichen nie
  `DefWindowProc`. Das würde Mausnachrichten, Strg + Mausrad beim Zoomen und einen Rechtsklick beim langen Halten
  erzeugen.
* Ein Kontakt ist breit, und das System gibt ihn einem Fensterrahmen, den er berührt. Ein Finger über einem Rand
  (`WM_NCPOINTER*`) gehört deshalb dem Fenster, dessen Innenbereich unter seiner Mitte liegt.
* Ein Fenster, das ein Finger verschiebt oder in der Größe ändert, folgt ihm über `plat::begin_move` und `begin_resize`,
  mit `window_snap` wie beim Verschieben durch das System.
* Die Anzeigen des Systems für Antippen und langes Halten sind für unsere Fenster aus.
* Die Tablet-Haltung (`SM_CONVERTIBLESLATEMODE`) zählt als `plat::touch_primary()`.
* Mausbewegungen, die das System nach der Änderung eines Fensters unter dem versteckten Mauszeiger schickt, zählen nicht
  als Maus.

### Wayland

Der Code steht in `linux_wl_input.rs`.

* `wl_touch` gehört zum Fenster seiner Oberfläche, bei einem Popup zu dessen Besitzer. Die Skalierung ist die des
  Fensters.
* `xdg_toplevel.move` und `resize` bekommen die Seriennummer des Fingers, deshalb folgt ihm der Compositor.
* Untergeordnete Fenster folgen über das Ziehen der Bibliothek.

### X11

Der Code steht in `linux_x11_xi.rs`.

* `XI_TouchBegin`, `Update` und `End` kommen von den Master-Geräten, auf einem Server mit XI 2.2.
* Ein Fenster, das sie auswählt, bekommt keinen emulierten Zeiger.
* Das Verschieben durch den Fenstermanager (moveresize) folgt nur einem Zeiger. Deshalb bewegt die Bibliothek so ein
  Fenster selbst, in Koordinaten des Wurzelfensters.

## Frames und Geschwindigkeit

Solange ein Finger aufliegt oder etwas weiterrollt, ist `frame_delay` gleich 0. Das heißt ein Frame bei jedem Vsync, im
Browser bei `requestAnimationFrame`. Alle Messpunkte eines Frames ergeben einen Durchlauf. Ohne Finger schläft die App wie
immer.

Während ein Finger scrollt, wird das Bild durch eine Kopie verschoben (`scrollcopy.rs`), wann immer das möglich ist, auch
bei flachen Zellen. Neu zu zeichnen bleibt wenig. Gemessen auf einem Samsung SM-A566B mit 120 Hz, auf der Startseite:

| Was gemessen wurde | Vorher | Nachher |
|---|---|---|
| ein Frame, der Median (`dumpsys gfxinfo`) | 24 ms | 11 ms |
| `nativeRender` | etwa 12 ms | etwa 6 ms |

Diese Zahlen gehören zum Weg über das Bitmap, mehr davon steht in `apps/androidGallery/README.md`. Die Zahlen des
UI-Threads über die GPU und in der ganzen Auflösung des Bildschirms stehen in [GPU.md](../../GPU.md), „Ausgabe unter Android“.
Eine Debug-APK, die mit dem Extra `jfgui_PERF` `1` gestartet wird, protokolliert `nativeRender` unter dem Tag
`jfgui-perf`.

## Den Finger testen

[Kapitel 12](12-testing.md) beschreibt die Skriptbefehle für Touch. Diese Skripte laufen unter Windows und
Linux:

| Skript | Wofür |
|---|---|
| `apps/androidGallery/tests/touch.uis`, `touch_rtl.uis` | die Galerie, auch von rechts nach links |
| `apps/androidGallery/tests/touch_late.uis` | ein Finger, den eine beschäftigte App spät behandelt |
| `apps/mdviewtest/tests/touch.uis` | die Markdown-Ansicht |
| `apps/editortest/tests/touch.uis` | der Editor |
| `apps/termtest/tests/touch.uis` | die Konsole |
| `apps/desktest/tests/touch.uis` | zwei Finger, das Halten, die Tastatur |
| `tests/touch.uis` von JFPainter | die Zeichen-App |

Der Teil der Plattform hat eigene Tests:

| Test | Was er tut |
|---|---|
| `touch_web.mjs` | die Touch-Emulation von Chromium |
| `android_touch.py` | ein Emulator oder Smartphone, mit `input motionevent` und `input swipe`. Die Positionen kommen aus `uiautomator dump`. |
| `plattest --test touch` | unter Windows eine Nachbildung der Pointer-API, unter Linux eingespeiste Ereignisse von `wl_touch` und XInput 2.2 |
| `python tools/touchcheck.py` von JFPainter | unter Windows: ein echtes Fenster und echte Kontakte über `InjectTouchInput` |

`touchcheck.py` braucht keinen Touchscreen. Der Test überspringt sich mit einer Meldung, wenn der Desktop gesperrt oder das
Fenster verdeckt ist. Was du auf einem echten Tablet ausprobieren solltest, steht in
[`docs/TOUCH.md`](https://github.com/JFLibrary/JFPainter/blob/main/docs/TOUCH.md) von JFPainter.
