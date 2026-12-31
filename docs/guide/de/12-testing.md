# 12. Testen: immer prüfen

Jede JFLib-App kann sich selbst testen. Du gibst ihr ein Skript, und sie läuft, ohne ein Fenster zu öffnen, klickt
sich durch ihre eigene Oberfläche, prüft das Ergebnis und meldet Erfolg oder Fehler als Exit-Code. Dasselbe Skript
liefert auf jedem Rechner dasselbe Ergebnis, denn es läuft mit einer virtuellen Uhr.

Neu hier? Lies die ersten beiden Abschnitte und schlage die Befehle später nach, wenn du sie brauchst.

| Du möchtest | Lies |
|---|---|
| einen ersten Test schreiben und starten | [Dein erstes Testskript](#dein-erstes-testskript) |
| alle Tests eines Projekts laufen lassen | [Die Tests starten](#die-tests-starten) |
| alle Optionen kennen, die eine App versteht | [Optionen der Kommandozeile](#optionen-der-kommandozeile), [Umgebungsvariablen](#umgebungsvariablen) |
| in einem Skript ein Bedienelement ansprechen | [Grundlagen der Skripte](#grundlagen-der-skripte) |
| einen Befehl nachschlagen | [Übersicht der Skriptbefehle](#übersicht-der-skriptbefehle) |
| echte Fenster, Linux oder Android testen | [Echte Fenster und andere Systeme](#echte-fenster-und-andere-systeme) |
| Zeichenfehler oder langsame Frames finden | [Zeichenfehler und Geschwindigkeit](#zeichenfehler-und-geschwindigkeit) |

> **Achtung:** Starte eine App aus einem Test oder Werkzeug nie ohne `--shot`, `--script` oder `--auto-close`.
> Ein einfacher Start öffnet ein echtes Fenster auf dem Desktop des Benutzers.

## Dein erstes Testskript

Ein Testskript ist eine Textdatei mit einem Befehl pro Zeile. Ihr Name endet auf `.uis`, und sie liegt im Ordner
`tests/` deines Projekts. Dieses hier gehört zur App-Vorlage. Die App zeigt eine Schaltfläche, die Klicks zählt,
und eine, die den Zähler zurücksetzt:

```uis
# tests/smoke.uis
click "Klick mich"
click "Klick mich"
expect text:"Klicks: 2" exists

click "Zurücksetzen"
expect text:"Klicks: 0" exists

shot build/template.png
```

Zeile für Zeile:

1. `click "Klick mich"` sucht die Schaltfläche mit dieser Beschriftung und klickt sie an, wie es ein Benutzer tun
   würde.
2. `expect text:"Klicks: 2" exists` prüft, ob jetzt der Text „Klicks: 2“ zu sehen ist.
3. `shot build/template.png` speichert ein Bild des Fensters, damit du dir das Ergebnis ansehen kannst.

Starte es mit dem Testbefehl deines Projekts oder rufe das Programm selbst auf:

```sh
cargo jflib test                               # jede tests/*.uis des Projekts
target/debug/notes --script tests/smoke.uis    # ein Skript
```

`shot` legt keine Ordner an. `cargo jflib test` erledigt das für dich. Bevor du ein Skript selbst startest, lege den Ordner
`build` an.

Stimmt eine Prüfung nicht, erscheint eine Zeile, und das Skript läuft weiter. So siehst du alle Probleme in einem
Durchgang:

```text
FAIL line 4: expect text:"Klicks: 2" exists -> no such widget
```

Der Exit-Code nennt das Ergebnis:

| Exit-Code | Bedeutung |
|---|---|
| `0` | jedes `expect` war erfüllt |
| `1` | mindestens ein Befehl oder eine Prüfung ist fehlgeschlagen |
| `2` | das Skript war nicht lesbar, oder eine Zeile ist kein gültiger Befehl |

## Die Tests starten

**In einer eigenen App** baut `cargo jflib test` die App und startet jedes Skript aus `tests/`:

```sh
cargo jflib test                                             # bauen, jede tests/*.uis starten
cargo jflib test --release                                   # der Release-Build
cargo jflib test --features engine --dir tests/engine        # mit einem Feature, Skripte aus einem anderen Ordner
cargo jflib test --no-default-features                       # ohne die Standard-Features (etwa ein Mock-Build)
```

`--features` versteht dieselben Formen wie Cargo: `a,b`, `"a b"` oder die Option mehrmals. `--dir` ist relativ zum
Ordner des Pakets. Die Skripte laufen immer im Ordner des Pakets, deshalb meint ein Pfad wie `shot build/x.png`
jedes Mal dieselbe Datei.

**Im JFLib-Repository** erledigt das `build_rs.py` für alle Apps und beide Ziele:

```sh
python build_rs.py test NAME        # eine App: bauen, ihre tests/*.uis starten
python build_rs.py test --quick     # Lint, jede App bauen (beide Ziele), jedes Skript starten
python build_rs.py test             # dasselbe, dazu der Vergleich mit der Assembler-Referenz
```

### Einstellungen am Anfang eines Skripts

Ein Skript kann festlegen, wie es laufen möchte. Diese Zeilen beginnen mit `#!` und gehören in die ersten fünf Zeilen
der Datei:

| Zeile | Bedeutung |
|---|---|
| `#!args --open file.png` | gibt der App weitere Argumente. Muss die erste Zeile sein. Startest du das Skript von Hand, gibst du sie selbst an. |
| `#!timeout 1800` | so viele Sekunden darf das Skript dauern. Standard sind 600. Dauert ein Skript länger, gilt es als fehlgeschlagen; die anderen laufen trotzdem. |
| `#!only windows linux` | startet das Skript nur auf diesen Systemen. Auf anderen wird es übersprungen und als übersprungen gezählt. |
| `#!lock desktop` | das Skript öffnet echte Fenster (`gpu on`, eine Swapchain). Pro Ziel läuft nur eines davon gleichzeitig. |
| `#!lock audio` | das Skript benutzt die echte Tonausgabe. Auf beiden Zielen zusammen läuft nur eines gleichzeitig, weil WSLg in den Mix von Windows spielt. |
| `#!independent` | dieses eine Skript teilt nichts mit den anderen der App und darf neben ihnen laufen |
| `#!serial WHY` | startet das Skript allein nach allen anderen. Für Tests, die auf einem ausgelasteten Rechner scheitern, etwa wegen einer Zeitgrenze in Millisekunden. |

`build_rs.py test` liest alle davon, `cargo jflib test` liest `#!args` und `#!only`.

### Skripte, die nebeneinander laufen

`build_rs.py test` startet mehrere Skripte gleichzeitig, für Windows und Linux zusammen. Normalerweise nutzt es die
Hälfte der logischen CPUs.

| Option | Bedeutung |
|---|---|
| `--test-jobs N` | N Skripte gleichzeitig. `jfgui_TEST_JOBS=N` bewirkt dasselbe. |
| `--test-jobs 1` | eines nach dem anderen, in der alten Reihenfolge |

Die Skripte *einer* App behalten ihre Reihenfolge und laufen nie gleichzeitig, auch nicht auf den beiden Zielen, denn
sie teilen sich den Ordner `build/`. Eine Datei `apps/NAME/tests/jobs.txt` ändert das für alle Skripte einer App:

| Zeile in `jobs.txt` | Bedeutung |
|---|---|
| `lock desktop`, `serial WHY` | dasselbe wie die Zeile mit `#!`, für jedes Skript der App |
| `independent` | die Skripte teilen nichts und dürfen nebeneinander laufen. Dasselbe Skript läuft auf den beiden Zielen weiterhin nacheinander, wegen seiner Bilder. |
| `independent targets` | die Skripte schreiben gar keine Dateien, also dürfen sich auch die beiden Ziele überschneiden |

> **Hinweis:** Ein neues Skript, das ein echtes Fenster öffnet oder Ton abspielt, braucht seine Sperre.

Die Prüfungen nach den Skripten (`gendoc`, `test_devkit`, `pkg_check`, `i18n_check`, `site`) laufen neben ihnen. Jeder
Job startet seine Linux-Programme über einen eigenen WSL-Prozess (`linux_task.py serve`).

Am Ende siehst du die Zeiten für Build, Skripte und Prüfungen sowie die langsamsten Skripte und Apps. Zwei Dateien
bewahren die Einzelheiten auf:

* `build/test-report.json` enthält jedes Ergebnis mit Beginn und Ende. So siehst du, welche Skripte gleichzeitig
  liefen, und das Ende der Ausgabe eines fehlgeschlagenen Skripts.
* `build/test-times.json` enthält die Dauer jedes Skripts. Der nächste Lauf startet die längsten zuerst.

## Optionen der Kommandozeile

Jede JFLib-App versteht diese Optionen, ohne dass du etwas dafür programmierst.

**Ohne Fenster laufen**

| Option | Bedeutung |
|---|---|
| `--shot FILE.png` | zeichnet die App einmal, speichert das Bild und endet. Braucht kein Fenstersystem. |
| `--script FILE.uis` | startet ein Testskript und endet mit dessen Exit-Code |
| `--dump` | zusammen mit `--shot`: gibt auch den Baum der Bedienelemente als JSON-Zeilen aus, siehe [Der Baum der Bedienelemente](#der-baum-der-bedienelemente) |

**Die Umgebung festlegen**

| Option | Bedeutung |
|---|---|
| `--size WxH` | Größe des Fensters in DIP, zum Beispiel `--size 800x600` |
| `--scale PERCENT` | Skalierung der Anzeige, zum Beispiel `--scale 150` |
| `--theme light`, `--theme dark` | hell oder dunkel, egal was das System sagt |
| `--theme-file PATH` | ein App-Theme aus einer Datei, siehe [Kapitel 34](34-app-themes.md) |
| `--accent RRGGBB` | die Akzentfarbe |
| `--contrast high`, `--contrast normal` | hoher Kontrast an oder aus |
| `--text-scale PERCENT` | die Textgröße des Benutzers, 50 bis 300 |
| `--rtl`, `--ltr` | Layout von rechts nach links oder von links nach rechts |
| `--anim off` | keine Animationen |

**Probleme finden**

| Option | Bedeutung |
|---|---|
| `--verify-dirty` | vergleicht jedes teilweise Neuzeichnen mit einem vollständigen und meldet vergessene Pixel |
| `--log-events` | gibt jedes Eingabeereignis aus |
| `--inspect` | öffnet den Live-Inspektor, siehe [Kapitel 30](30-inspector.md) |
| `--auto-close MS` | schließt ein echtes Fenster nach MS Millisekunden |
| `--threads N` | die Anzahl der Worker-Threads |
| `--simd sse2` | benutzt die AVX2-Pfade nicht |

Ein Beispiel, das eine App dunkel und mit 150 % zeigt:

```sh
target/debug/notes --shot build/dark.png --theme dark --scale 150 --size 900x600
```

## Umgebungsvariablen

Diese Variablen ändern, wie eine App läuft. Ein Lauf mit `--shot` oder `--script` ignoriert die Einstellungen deines
Systems und achtet nur auf die Variablen. Deshalb sehen die Bilder überall gleich aus.

### Aussehen und Plattform

| Variable | Bedeutung |
|---|---|
| `jfgui_THEME` | `dark` oder `light` statt der Einstellung des Systems |
| `jfgui_SCALE=N` | Linux: täuscht eine Skalierung von N vor, eine ganze Zahl von 1 bis 4 |
| `jfgui_BACKEND` | Linux: `x11` oder `wayland` |
| `jfgui_CSD=1` | die Bibliothek zeichnet die Titelleiste selbst |
| `jfgui_FILEDLG=builtin` | der Dateidialog von JFLib statt dem des Systems |

### Fehlersuche

| Variable | Bedeutung |
|---|---|
| `jfgui_DEBUG=1` | protokolliert Layout und Zeichnen |
| `jfgui_INSPECT=1` | die Tastenkürzel des Inspektors, Strg+Umschalt+I und F12, funktionieren |
| `jfgui_EDITOR`, `jfgui_SRC` | Editorbefehl und Quellordner des Inspektors. Nur in Entwicklungs-Builds, siehe [Kapitel 30](30-inspector.md). |
| `jfgui_HOTRELOAD=DIR` | der Sitzungsordner von Hot Reload. `build_rs.py watch` setzt ihn, nur in Entwicklungs-Builds. |

`jfgui_RENDER_PAR` legt fest, ob das Zeichnen auf mehrere Threads verteilt wird:

| Wert | Bedeutung |
|---|---|
| `0` | alles auf einem Thread |
| `1` | alles in Zeilenbändern auf mehreren Threads, egal wie groß |
| `2` | alles auf beide Arten. Weicht ein Byte ab, erscheint ein `UIWARN`. Starte deine Skripte damit, wenn du den Renderer oder ein `Draw` geändert hast. |

### Ausgabe über die Grafikkarte

Unter Windows, Linux und Android zeigt ein Fenster seine Frames normalerweise über die GPU. Diese Variablen ändern
das. Den Hintergrund erklärt [GPU.md](../../GPU.md) unter „Ausgabe der UI“.

| Variable | Bedeutung |
|---|---|
| `jfgui_GPU=0` | benutzt die GPU nirgends |
| `jfgui_GPU_VERIFY=1` | liest jedes angezeigte Bild zurück und vergleicht es |
| `jfgui_GPU_TRACE=1` | gibt die Schritte aus |
| `jfgui_GPU_LAYERS=0` | behält eine Textur pro Fenster |
| `jfgui_GPU_IMAGES=0` | lässt Bilder auf der CPU |
| `jfgui_GPU_IMAGE_MB=n` | wie viel Speicher Bildtexturen belegen dürfen |

### Echte Fenster in Tests

| Variable | Bedeutung |
|---|---|
| `jfgui_TEST_NOACTIVATE=1` | das Fenster eines Tests erscheint, ohne die Tastatur zu nehmen und ohne das Einblenden des Windows-Desktops (DWM). `build_rs.py test` setzt sie. |
| `jfgui_TEST_MONITOR=N` | echte Fenster eines Tests öffnen sich auf einem anderen Monitor. Unter Windows meint N `\\.\DISPLAYN`, sonst ist es der Name des Monitors. Im Code: `plat::screen::test_monitor` und `test_place`. |
| `jfgui_SUITE_MONITOR=N` | dasselbe nur für die Programme von `build_rs.py test`, wie dessen Option `--test-monitor N` |

## Grundlagen der Skripte

Ein Skript hat einen Befehl pro Zeile. Leere Zeilen und Zeilen, die mit `#` beginnen, werden übergangen. Ein
Kommentar braucht eine eigene Zeile: Hinter einem Befehl wird `#` als Teil des Befehls gelesen. Eine Zeile darf
bis zu 16 KiB lang sein. Alle Positionen und Größen sind in DIP angegeben (geräteunabhängige Pixel), deshalb
funktioniert ein Skript bei jeder Skalierung.

### So liest du die Syntax

Bei jedem Befehl in den folgenden Abschnitten steht eine Zeile mit seiner Syntax, zum Beispiel:

```syntax
click TARGET [BUTTON] [MODIFIER...]
```

| Schreibweise | Bedeutung |
|---|---|
| `click` | Kleinbuchstaben: genau so schreiben |
| `TARGET` | Großbuchstaben: hier deinen eigenen Wert einsetzen |
| `[...]` | eckige Klammern: darf fehlen |
| `A\|B` | eines von beiden |
| `MODIFIER...` | darf mehrmals vorkommen |

Die Zusatztasten sind immer `shift`, `ctrl` und `alt`. Sie bleiben gedrückt, während der Befehl läuft.

### Ziele: welches Bedienelement gemeint ist

Die meisten Befehle brauchen ein Bedienelement, mit dem sie arbeiten. Du kannst es auf vier Arten nennen:

| Ziel | Beispiel | Wann du es benutzt |
|---|---|---|
| Beschriftung | `"Save"` | der Normalfall: der Text auf dem Bedienelement |
| Art und Beschriftung | `button:"OK"` | wenn eine Schaltfläche und ein anderes Element denselben Text haben |
| Id | `#123` | für Bedienelemente ohne Beschriftung |
| Position | `120,80` | der letzte Ausweg: ein Punkt im Fenster |

Die Arten, die du am häufigsten brauchst:

| Gruppe | Arten |
|---|---|
| Bedienelemente | `button`, `checkbox`, `radio`, `switch`, `slider`, `textbox`, `combo`, `link` |
| Listen und Menüs | `list`, `listitem`, `menu`, `menuitem`, `tab`, `table`, `row`, `tree`, `treeitem` |
| Inhalt | `text`, `heading`, `image`, `canvas`, `dialog` |

[Der Baum der Bedienelemente](#der-baum-der-bedienelemente) zeigt die Art jedes Elements.

Eine Beschriftung muss vollständig übereinstimmen und zu genau einem Bedienelement führen. Gibt es mehrere Treffer,
entscheiden diese Regeln:

1. Das oberste Fenster gewinnt gegen Fenster dahinter.
2. Ein Bedienelement gewinnt gegen einfachen Text mit derselben Beschriftung.
3. Die oberste Ebene gewinnt. Eine mehrdeutige Beschriftung meint also den Dialog oder das Popup und nicht, was
   darunter liegt.

Ist das Ziel dann immer noch nicht eindeutig, schlägt der Befehl mit `ambiguous selector` fehl.

Eine Beschriftung ist der *ganze* Text eines Bedienelements. Ein Absatz, der über mehrere Zeilen läuft, etwa auf einer
Webseite, ist ein einziges Element, und sein Ziel ist der gesamte Absatz (siehe `apps/viewtest/tests/longtext.uis`).

### Der Baum der Bedienelemente

Beschriftungen und Ids musst du nicht raten. Lass die App den Baum ihrer Bedienelemente ausgeben, mit `--dump` oder
mitten im Skript mit dem Befehl `dump`. Jedes Element ist eine Zeile JSON:

```text
{"l":0,"d":1,"id":120,"k":"button","t":"Save","r":[16,48,96,32],"s":["focused"],"v":0,"max":0}
```

| Feld | Bedeutung |
|---|---|
| `k`, `t` | Art und Beschriftung, genau wie ein Ziel sie braucht: `button:"Save"` |
| `id` | die Id für `#120` |
| `r` | Position und Größe in DIP: x, y, Breite, Höhe |
| `s` | Zustände: `hover`, `pressed`, `focused`, `checked`, `disabled`, `selected`, `open` |
| `v`, `max` | Wert und größter Wert, zum Beispiel eines Schiebereglers |
| `l`, `d` | Ebene (Popups und Dialoge liegen darüber) und Tiefe im Baum |
| `w` | Id des Fensters, wenn es nicht das Hauptfenster ist |

Eine Beschriftung wird bis 64 KiB ausgegeben. Das Rechteck eines Popups kann negativ sein oder außerhalb des Fensters
liegen, denn Popups dürfen ihr Fenster verlassen ([Kapitel 6](06-commands-and-menus.md)).

> **Tipp:** Nimm lieber Beschriftungen und Ids als Positionen. Ein Skript mit Positionen geht bei der nächsten Änderung
> am Layout kaputt.

### Zeilen nur für manche Systeme

`only` führt einen Befehl auf den genannten Systemen aus, ein `!` vor dem Namen schließt dieses System aus:

```uis
only windows: key ctrl+q
only linux macos: expect "Preferences" exists
only !macos: expect "Beenden" exists
```

Die Namen sind `windows`, `linux`, `macos`, `ios`, `android` und `wasm32`, getrennt durch Leerzeichen oder Kommas. Die App
entscheidet selbst, wo sie läuft, deshalb klappt das bei jeder Art, ein Skript zu starten. Ein unbekannter Name oder
eine Zeile ohne Befehl beendet das Skript mit dem Exit-Code 2. Beispiel: `apps/viewtest/tests/onlyos.uis`.

Ein ganzes Skript überspringst du mit der Zeile [`#!only`](#einstellungen-am-anfang-eines-skripts).

## Übersicht der Skriptbefehle

Alle Befehle der Skriptsprache, nach Aufgabe geordnet. Der Code dahinter ist `lib/ui/auto.rs`.

| Aufgabe | Befehle | Abschnitt |
|---|---|---|
| Maus oder Stift benutzen | `click`, `rclick`, `dblclick`, `move`, `down`, `up`, `drag`, `wheel`, `pointer`, `motion` | [Maus und Stift](#befehle-maus-und-stift) |
| Einen Finger benutzen | `tap`, `longpress`, `swipe`, `flick`, `pinch`, `pan2`, `finger` | [Berührung](#befehle-berührung) |
| Tasten drücken, Text eingeben | `key`, `type`, `focus`, `cmd`, `keys`, `keydown`, `keyup`, `commit`, `preedit` | [Tastatur und Text](#befehle-tastatur-und-text) |
| Zeit vergehen lassen | `wait`, `wait busy`, `wait real`, `sync` | [Warten](#befehle-warten) |
| Das Ergebnis prüfen | `expect`, `expect_warn`, `expect_nowarn` | [Prüfungen](#befehle-prüfungen) |
| Fenster, Größe und Theme | `window`, `size`, `scale`, `theme`, `style`, `close`, `movewin`, `resizewin`, `activate`, `screen` | [Fenster, Größe und Theme](#befehle-fenster-größe-und-theme) |
| Etwas speichern oder ausgeben | `shot`, `dump`, `print`, `bench`, `quit` | [Ausgabe](#befehle-ausgabe) |
| Drag and Drop | `drop`, `dragover`, `dragleave`, `dragout` | [Drag and Drop](#befehle-drag-and-drop) |
| Zwischenablage | `clip` | [Zwischenablage](#befehle-zwischenablage) |
| System, Sensoren und Gamepads spielen | `system`, `sensor`, `location`, `pad` | [System und Geräte](#befehle-system-und-geräte) |
| Die Ausgabe der Grafikkarte testen | `gpu` | [GPU-Ausgabe](#befehle-gpu-ausgabe) |
| Den Inspektor benutzen | `inspect` | [Inspektor](#befehle-inspektor) |
| Sich wie ein Screenreader verhalten | `a11y` | [Kapitel 19](19-accessibility.md) |
| Fragen nach Berechtigungen beantworten | `perm` | [PERMISSIONS.md](../../PERMISSIONS.md) |
| Einen KI-Agenten spielen | `agent` | [AGENT_WEB.md](../../AGENT_WEB.md) |

## Befehle: Maus und Stift

### `click`: ein Bedienelement anklicken

```syntax
click TARGET [BUTTON] [MODIFIER...]
```

Bewegt den Mauszeiger in die Mitte des Ziels, drückt die Taste und lässt sie wieder los.

| Argument | Bedeutung | Standard |
|---|---|---|
| `TARGET` | das Bedienelement oder die Position | Pflicht |
| `BUTTON` | `l` links, `r` rechts, `m` Mitte | `l` |
| `MODIFIER` | `shift`, `ctrl`, `alt`, während des Klicks gedrückt | keine |

```uis
# der Normalfall
click "Save"

# rechte Taste
click #120 r

# Strg + Klick, erweitert die Auswahl
click listitem:"Report" ctrl
```

`BUTTON` kann auch das ganze Wort sein: `left`, `right` oder `middle`, groß oder klein geschrieben. Eine Zusatztaste
steht immer in Kleinbuchstaben, und zwei Zusatztasten sind zwei Wörter: `ctrl shift`, nicht `ctrl+shift`.

Jedes andere Wort nach dem Ziel lässt den Befehl mit `unknown click option` fehlschlagen, und es wird nichts angeklickt.
`rclick`, `dblclick`, `move`, `down`, `up`, `drag` und `wheel` machen es genauso und nennen in der Meldung sich selbst,
zum Beispiel `unknown down option`.

### `rclick` und `dblclick`: Rechtsklick und Doppelklick

```syntax
rclick TARGET
dblclick TARGET [MODIFIER...]
```

`rclick` ist die Kurzform für die rechte Taste und öffnet zum Beispiel ein Kontextmenü. `dblclick` klickt zweimal mit der
linken Taste, im Abstand von 50 ms.

```uis
rclick listitem:"Report"
click menuitem:"Delete"
dblclick listitem:"Report"
```

### `move`, `down` und `up`: einzelne Schritte der Maus

```syntax
move TARGET
down [TARGET] [BUTTON]
up [TARGET] [BUTTON]
```

| Befehl | Was er tut |
|---|---|
| `move` | bewegt den Mauszeiger ohne Taste, für Hover-Effekte und Tooltips |
| `down` | drückt die Taste, die gedrückt bleibt, am Ziel oder dort, wo der Mauszeiger gerade ist |
| `up` | lässt die Taste los, am Ziel oder dort, wo der Mauszeiger gerade ist |

`BUTTON` ist `l`, `r` oder `m` wie bei `click`, oder das ganze Wort `left`, `right` oder `middle`. Es kann allein stehen:
`down r` drückt die rechte Taste dort, wo der Mauszeiger gerade ist.

```uis
move "Save"
expect "Save" hover

down slider:"Volume"
move 300,80
up
```

Solange eine Taste gedrückt ist, bleibt der Mauszeiger bei dem Fenster, in dem sie gedrückt wurde, wie auf dem Desktop.
`move` und `up` über einem anderen Fenster erreichen deshalb das erste, und im anderen Fenster reagiert nichts, bis die
Taste losgelassen ist.

### `drag`: mit gedrückter Taste ziehen

```syntax
drag FROM TO [STEPS] [hold MS] [MODIFIER...] [right|middle] [pen P0 P1|eraser P0 P1]
```

Drückt bei `FROM`, bewegt sich in kleinen Schritten zu `TO` und lässt dort los.

| Argument | Bedeutung | Standard |
|---|---|---|
| `FROM`, `TO` | Anfang und Ende, jeweils ein Ziel | Pflicht |
| `STEPS` | die Anzahl der Bewegungen dazwischen, jede dauert 16 ms | `8` |
| `hold MS` | hält vor der ersten Bewegung MS Millisekunden still. Ein Dock-Tab braucht das. | `0` |
| `MODIFIER` | `shift`, `ctrl`, `alt`, die ganze Zeit gedrückt | keine |
| `right`, `middle` | eine andere Maustaste | linke Taste |
| `pen P0 P1` | zeichnet mit einem Stift. Der Druck geht von P0 bis P1 Prozent. | Maus |
| `eraser P0 P1` | dasselbe mit dem Radiererende des Stifts | Maus |

```uis
# eine Liste umsortieren
drag listitem:"A" listitem:"C"

# 20 Schritte mit gedrückter Umschalttaste
drag 40,40 300,200 20 shift

# 300 ms ruhen, dann bewegen
drag tab:"Log" 600,400 hold 300

# ein Stiftstrich, der stärker wird
drag 50,50 250,50 pen 20 90
```

### `wheel`: scrollen

```syntax
wheel TARGET DY [DX] [fine|pixels] [MODIFIER...]
```

| Argument | Bedeutung | Standard |
|---|---|---|
| `TARGET` | wo der Mauszeiger ist | Pflicht |
| `DY` | wie weit gedreht wird. 120 ist eine Raste, ein negativer Wert scrollt nach unten. | Pflicht |
| `DX` | seitlich, rechts ist positiv | `0` |
| `fine` | ein Gerät mit feineren Schritten als einer Raste, etwa ein Präzisions-Touchpad unter Windows (`plat::WHEEL_FINE`) | aus |
| `pixels` | `DY` und `DX` sind DIP, für ein Gerät, das pixelweise scrollt, etwa ein Trackpad (`plat::WHEEL_PIXELS`) | aus |
| `MODIFIER` | während des Ereignisses gedrückt, zum Beispiel `ctrl` zum Zoomen | keine |

```uis
# eine Raste nach unten
wheel list:"Files" -120

# drei Rasten nach unten
wheel list:"Files" -360

# Strg + Mausrad: vergrößern
wheel canvas:"Page" 120 ctrl

# ein Trackpad, 30 DIP
wheel "Bereiche" -30 pixels
```

### `pointer`: zu Stift oder Finger wechseln

```syntax
pointer mouse
pointer pen [P [TX TY]]
pointer eraser [P [TX TY]]
pointer touch
```

Legt fest, welche Art von Zeiger die folgenden Mausbefehle benutzen.

| Argument | Bedeutung |
|---|---|
| `mouse` | eine gewöhnliche Maus, wie am Anfang |
| `pen`, `eraser` | ein Stift oder sein Radiererende |
| `touch` | ein Finger, siehe [Kapitel 37](37-touch.md) |
| `P` | Druck in Prozent |
| `TX TY` | Neigung des Stifts |

```uis
pointer pen 60

# ein Punkt mit 60 % Druck
click 100,100
pointer mouse
```

### `motion`: rohe Mausbewegung

```syntax
motion DX DY
```

Meldet eine rohe Bewegung, während die App den Mauszeiger festhält (`ui.pointer_lock`, `ui.pointer_motion`), wie ein Spiel
es für seine Kamera tut. Ein Skript spielt auch das Festhalten. Ohne Festhalten passiert nichts. Siehe
[Kapitel 39](39-games.md).

## Befehle: Berührung

Ein Finger verhält sich anders als eine Maus: Er kennt kein Hover, er scrollt durch Wischen, und er kann einer Liste
Schwung geben. [Kapitel 37](37-touch.md) beschreibt, was die Bedienelemente damit machen.

### `tap` und `longpress`

```syntax
tap TARGET
longpress TARGET [MS]
```

`tap` setzt einen Finger auf und hebt ihn sofort wieder. `longpress` ruht dazwischen `MS` Millisekunden, ohne Angabe 600.

```uis
tap "Save"

# öffnet das Kontextmenü
longpress listitem:"Report"
```

### `swipe` und `flick`: wischen mit Schwung

```syntax
swipe FROM TO [MS] [hold]
flick TARGET DX DY [MS]
```

Beide bewegen einen Finger gleichmäßig schnell, mit einem Messpunkt alle 8 ms, und heben ihn am Ende. Die Liste behält
die Geschwindigkeit und rollt weiter. Ein `wait` danach lässt sie ausrollen.

| Argument | Bedeutung | Standard |
|---|---|---|
| `FROM`, `TO` | Anfang und Ende von `swipe` | Pflicht |
| `TARGET`, `DX DY` | Anfang von `flick` und wie weit er geht, in DIP | Pflicht |
| `MS` | Dauer in Millisekunden | `300` bei `swipe`, `60` bei `flick` |
| `hold` | der Finger ruht 100 ms, bevor er sich hebt, damit nichts weiterrollt | aus |

```uis
# um 300 DIP scrollen, die Liste rollt weiter
swipe 200,400 200,100
wait 1000

# dasselbe, aber genau dort anhalten
swipe 200,400 200,100 hold

# ein schneller Wisch nach oben
flick list:"Files" 0 -200
```

### `pinch` und `pan2`: zwei Finger

```syntax
pinch TARGET D0 D1 [MS]
pan2 TARGET DX DY [MS]
```

| Argument | Bedeutung | Standard |
|---|---|---|
| `D0`, `D1` | Abstand der beiden Finger am Anfang und am Ende, in DIP | Pflicht |
| `DX DY` | wie weit sich beide Finger bewegen. Sie sind 80 DIP auseinander. | Pflicht |
| `MS` | Dauer in Millisekunden | `300` |

```uis
# Finger spreizen: vergrößern
pinch canvas:"Map" 80 240

# die Karte mit zwei Fingern verschieben
pan2 canvas:"Map" 100 0
```

### `finger`: einzelne Schritte eines Fingers

```syntax
finger [N] down TARGET [age MS]
finger [N] move TARGET [age MS]
finger [N] up [age MS]
finger [N] cancel
```

Der Finger bleibt über andere Befehle hinweg unten. `N` ist seine Nummer, ohne Angabe `0`. Für einen zweiten Finger nimmst
du eine zweite Nummer. `cancel` bedeutet, dass das System den Finger für eine eigene Geste übernommen hat.
`age` sagt, dass die App den Schritt verspätet bekommt: Er geschah vor `MS` Millisekunden. Ab 8191 heißt es „so lange her
oder länger“, denn mehr kann eine Plattform nicht sagen. Siehe auch
[`wait busy`](#wait-busy-die-app-beschäftigt-sein-lassen).

```uis
finger down slider:"Volume"
finger move 300,80
expect slider:"Volume" pressed
finger up

# ein Tippen, das eine Sekunde gewartet hat, bleibt ein Tippen
finger down button:"Save" age 1000
finger up age 940
```

## Befehle: Tastatur und Text

### `key`: Tasten drücken

```syntax
key CHORD...
```

Drückt eine Taste oder Tastenkombination nach der anderen und lässt sie wieder los.

```uis
key ctrl+s

# drei Tasten nacheinander
key tab tab enter
key ctrl+shift+f3
```

Diese Tasten kannst du benutzen:

| Gruppe | Namen |
|---|---|
| Buchstaben und Ziffern | `a` bis `z`, `0` bis `9` |
| Zusatztasten davor | `ctrl+`, `shift+`, `alt+` |
| Bearbeiten | `enter`, `esc`, `tab`, `space`, `backspace`, `delete`, `insert` |
| Bewegen | `left`, `right`, `up`, `down`, `home`, `end`, `pgup`, `pgdn` |
| Funktionstasten | `f1` bis `f12` |
| Satzzeichen | `[`, `]`, `,`, `.`, `-`, `+`, `/`, auch `plus` und `minus` |
| Ziffernblock | `num0` bis `num9`, `numadd`, `numsub`, `nummul`, `numdiv`, `numdec` |
| Weitere | `alt`, `apps` (die Menütaste), `shift`, `ctrl` |

Jede Taste bekommt einen eigenen Durchlauf, wie die Plattform sie liefert, und das Zeichen der US-Belegung
(`KeyEvent::ch`).

### `type`: Text eingeben

```syntax
type "TEXT"
```

Tippt den Text Zeichen für Zeichen in das Bedienelement mit dem Fokus. `\n` drückt die Eingabetaste. Der Text darf so lang
sein wie eine Skriptzeile, 16 KiB.

```uis
click textbox:"Name"
type "Anna Schmidt"
key enter
```

### `focus` und `cmd`: Abkürzungen

```syntax
focus TARGET
cmd ID [ARG]
```

| Befehl | Was er tut |
|---|---|
| `focus` | gibt einem Bedienelement den Tastaturfokus und zeigt den Fokusrahmen |
| `cmd` | führt den Befehl mit dieser Nummer aus, als hätte der Benutzer seinen Menüeintrag gewählt. `ARG` wird mitgegeben. |

### `keys`: schneller als die Frames

```syntax
keys [N] CHORD...
```

Schickt die Tasten `N`-mal, alle innerhalb eines einzigen Durchlaufs des Fensters. So sieht es aus, wenn jemand schneller
tippt, als die App zeichnet, oder wenn ein Werkzeugfenster seine Tasten weitergibt.

### `keydown` und `keyup`: eine Taste halten

```syntax
keydown CHORD [OPTION...]
keyup CHORD [OPTION...]
```

Die Taste bleibt bis `keyup` gedrückt. `shift`, `ctrl` und `alt` gelten dabei auch für alle Befehle dazwischen. Ein zweites
`keydown` derselben Taste ist eine automatische Wiederholung.

| Option | Bedeutung |
|---|---|
| `left`, `right`, `numpad` | wo die Taste liegt: die linke oder rechte von zweien oder auf dem Ziffernblock |
| `char "c"` | das Zeichen einer anderen Tastaturbelegung. Ohne Angabe gilt die US-Belegung. |
| `char none` | die Taste erzeugt kein Zeichen |
| `dead` | eine tote Taste, etwa ein Akzent |
| `code N` | die Lage der Taste als USB-HID-Usage-Nummer (`KeyEvent::code`) |
| `scan N` | der Scancode der Plattform, unverändert |

```uis
keydown shift
click listitem:"A"

# wählt A bis D aus
click listitem:"D"
keyup shift

# Strg und + auf einer deutschen Tastatur
keydown ctrl++ char "+"
```

All das sieht die App mit `ui.key_event_take`.

### `commit` und `preedit`: Eingabemethoden

```syntax
commit "TEXT" [N]
preedit "TEXT" [CURSOR]
```

Eingabemethoden für Chinesisch oder Japanisch und Bildschirmtastaturen schicken keine einzelnen Tasten.

| Befehl | Was er tut |
|---|---|
| `preedit` | zeigt einen Text, der noch zusammengesetzt wird (`ui.ime_preedit`). `CURSOR` ist ein Byte-Offset, ohne Angabe das Ende. Ein leerer Text beendet die Eingabe. |
| `commit` | fügt den fertigen Text ein. Mit `N` wird er N-mal wiederholt, als ein langer Commit. |

## Befehle: Warten

Ein Skript läuft mit einer virtuellen Uhr. Sie geht nur weiter, wenn ein Befehl sie weiterstellt, egal wie lange dein Rechner
braucht. Außer den Befehlen unten sind das Gesten, die Zeit brauchen, etwa `dblclick`, `drag`, `longpress` und `swipe`. Deshalb verhält sich ein Skript bei jedem Lauf gleich.

| Befehl | Wann du ihn benutzt |
|---|---|
| `wait MS` | eine Animation, ein Timer oder eine Verzögerung der Oberfläche soll zu Ende laufen |
| `sync` | deine App lädt etwas im Hintergrund, und du brauchst das Ergebnis |
| `wait busy MS` | die App soll hängen, wie bei einem langsamen Frame |
| `wait real MS` | eigene Threads brauchen echte Zeit zum Arbeiten |

### `wait`: die virtuelle Uhr weiterstellen

```syntax
wait MS
```

Stellt die Uhr in Schritten von 16 ms weiter, jeder ist ein Frame. Timer lösen aus, und Animationen laufen. Sonst passiert
in dieser Zeit nichts, deshalb ist das Ergebnis immer gleich.

```uis
click "Show details"

# die Animation zu Ende laufen lassen
wait 300
expect "Details" exists
```

### `sync`: auf Hintergrundarbeit warten

```syntax
sync [MS] [soft]
```

Wartet, bis keine Hintergrundaufgabe mehr läuft: asynchrone Aufgaben, die Rechtschreibprüfung und Aufgaben, die du mit
`sync_hook_set` anmeldest.

| Argument | Bedeutung | Standard |
|---|---|---|
| `MS` | die längste Wartezeit in echten Millisekunden. Wird sie erreicht, ist das ein Fehler. | `10000` |
| `soft` | das Erreichen der Zeit ist kein Fehler. Es erscheint ein Hinweis, und die Prüfungen danach entscheiden. | aus |

Die virtuelle Uhr steht währenddessen still, deshalb lösen Timer der App während `sync` nicht aus.

```uis
click "Load"
sync
expect text:"42 entries" exists
```

### `wait busy`: die App beschäftigt sein lassen

```syntax
wait busy MS
```

Die virtuelle Uhr springt um `MS` Millisekunden, wie wenn ein Frame der App so lange dauert. Dazwischen gibt es keine
Frames. Timer und Animationen, die bis dahin fällig sind, kommen mit dem nächsten Befehl, der Zeit vergehen lässt.
Eingaben aus dieser Zeit folgen mit ihrem `age`:

```uis
finger down button:"Save"
wait busy 1000

# der Finger hob sich 60 ms, nachdem er aufgesetzt hatte
finger up age 940
```

### `wait real`: echte Zeit vergehen lassen

```syntax
wait real MS
```

MS Millisekunden echter Zeit vergehen, während Threads der App arbeiten, zum Beispiel eine Engine mit eigenen Threads.
Ihre Weckrufe (`plat::wake`) erreichen `App::command` als `UIC_WAKE`. Die virtuelle Uhr folgt der echten, also lösen auch
Timer aus.

> **Hinweis:** Ein solcher Test läuft nicht jedes Mal gleich ab. Prüfe nur, was unabhängig von der Dauer der Threads gilt,
> oder benutze vorher `sync` mit einem Hook.

## Befehle: Prüfungen

`expect` vergleicht die App mit dem, was du erwartest. Stimmt es nicht, sagt die Zeile `FAIL`, was stattdessen gefunden
wurde, und das Skript läuft weiter.

### `expect TARGET STATE`: der Zustand eines Bedienelements

```syntax
expect TARGET STATE
```

| Zustand | Gegenteil | Bedeutung |
|---|---|---|
| `exists` | `missing` | das Element ist da |
| `enabled` | `disabled` | es lässt sich benutzen |
| `checked` | `unchecked` | ein Kontrollkästchen, Optionsfeld oder Schalter ist an |
| `selected` | `unselected` | eine Listenzeile oder ein Tab ist ausgewählt |
| `focused` | `unfocused` | es hat den Tastaturfokus |
| `open` | `closed` | ein Kombinationsfeld, Menü oder Baumknoten ist aufgeklappt |
| `pressed` | `unpressed` | es wird gedrückt gehalten |
| `hover` | `nohover` | der Mauszeiger ist darüber |

```uis
expect "Save" disabled
click checkbox:"Accept"
expect checkbox:"Accept" checked
expect "Save" enabled
```

### `expect TARGET ...`: Wert, Text und Position

```syntax
expect TARGET value N
expect TARGET value MIN..MAX
expect TARGET max N
expect TARGET text "TEXT"
expect TARGET rect X Y W H
```

| Prüfung | Bedeutung |
|---|---|
| `value N` | der Wert ist genau N, zum Beispiel bei einem Schieberegler oder Fortschrittsbalken |
| `value MIN..MAX` | der Wert liegt in diesem Bereich |
| `max N` | der größtmögliche Wert ist N |
| `text "TEXT"` | die Beschriftung ist genau dieser Text. Praktisch zusammen mit einer Id. |
| `rect X Y W H` | Position und Größe in DIP. Ein `*` steht für jeden Wert. |

```uis
expect slider:"Volume" value 40..60
expect #210 text "Ready"

# nur die Höhe zählt
expect "Save" rect * * * 36
```

### `expect token`, `expect pixel`, `expect same`: Farben und Bilder

```syntax
expect token NAME #RRGGBB
expect pixel X Y #RRGGBB
expect same FILE.png [X Y W H]
```

| Prüfung | Bedeutung |
|---|---|
| `token` | eine Farbe des Themes, etwa `bg` oder `accent_text`. `#AARRGGBB` geht auch. |
| `pixel` | die Farbe, die an diesem Punkt des Hauptfensters gezeichnet ist |
| `same` | das Hauptfenster sieht genau aus wie ein früherer `shot`. Mit `X Y W H` wird nur dieser Teil verglichen; das Bild muss denselben Ausschnitt haben. |

```uis
shot build/before.png
click "Bold"
click "Bold"

# an und wieder aus: nichts darf übrig bleiben
expect same build/before.png
```

### `expect theme` und `expect style`

```syntax
expect theme "NAME"
expect theme none
expect theme error "TEXT"
expect theme error none
expect style NAME
```

Das benutzte App-Theme, der Fehler des letzten `theme file` (er muss `TEXT` enthalten) und der benutzte Style.

### `expect window`: weitere Fenster

```syntax
expect window ID STATE
expect window ID rect X Y W H
```

| Zustand | Bedeutung |
|---|---|
| `open`, `visible`, `closed` | das Fenster ist zu sehen oder nicht |
| `active` | es ist das aktive Fenster |
| `modal` | es sperrt die anderen |
| `keys` | Tastendrücke gehen gerade dorthin. Ein Werkzeugfenster leiht sie sich nach F6 oder Strg+F6, siehe [Kapitel 27](27-keyboard.md). |
| `fullscreen`, `windowed` | es füllt den Bildschirm oder nicht |

`ID` ist die Nummer des Fensters oder `main`.

### `expect_warn` und `expect_nowarn`: Warnungen

JFLib gibt eine Zeile `UIWARN` aus, wenn eine App etwas Fragwürdiges tut, zum Beispiel eine Id zweimal benutzt. Zwei
Befehle ohne Argumente achten darauf:

| Befehl | Erfüllt, wenn |
|---|---|
| `expect_warn` | seit der letzten Prüfung eine solche Warnung kam |
| `expect_nowarn` | seit der letzten Prüfung keine Warnung kam |

> **Tipp:** `expect_nowarn` ist eine gute letzte Zeile für jedes Skript.

### Weitere Prüfungen

Jede davon betrachtet, was seit der letzten Prüfung derselben Art passiert ist.

| Prüfung | Bedeutung |
|---|---|
| `expect sound KIND` | der letzte Ton von `ui.beep` oder `ui.dialog_sound`: `default`, `information`, `warning`, `error`, `question`, `notify` oder `none`. Ein Skript spielt sie nicht ab, siehe [Kapitel 33](33-sound.md). |
| `expect keyboard shown`, `expect keyboard hidden` | ob ein Finger die Bildschirmtastatur angefordert hat |
| `expect scrollcopy [N]` | mindestens N Frames (Standard 1) haben ihre Pixel beim Scrollen verschoben, statt sie neu zu zeichnen, siehe [Kapitel 5](05-widgets.md) |
| `expect scrollcopy none` | kein Frame hat das getan |
| `expect wm REQUEST` | was die Titelleiste oder der Fensterrand vom Fenstermanager verlangt hat |

Ein Skript merkt sich nur, was der Fenstermanager tun sollte. Die Wünsche bei `expect wm` sind:

| Wunsch | Bedeutung |
|---|---|
| `none` | es wurde nichts verlangt |
| `move` | das Fenster verschieben |
| `menu` | das Fenstermenü zeigen |
| `minimize`, `maximize`, `restore`, `close`, `lower` | die Schaltflächen der Titelleiste und Klicks darauf |
| `resize EDGE` | die Größe ändern, an der Kante `n`, `s`, `w`, `e` oder der Ecke `nw`, `ne`, `sw`, `se`. Die Richtungen sind physisch, also in Layouts von rechts nach links nicht gespiegelt. |

## Befehle: Fenster, Größe und Theme

### `size`, `scale`, `theme` und `style`: die Umgebung ändern

```syntax
size W H
scale PERCENT [window ID]
theme dark|light|contrast
theme file PATH
theme none
style NAME
```

| Befehl | Was er tut |
|---|---|
| `size` | gibt dem Hauptfenster eine neue Größe in DIP |
| `scale` | ändert die Skalierung des Hauptfensters oder eines bestimmten Fensters |
| `theme dark`, `light`, `contrast` | wechselt zu dunkel, hell oder hohem Kontrast |
| `theme file` | lädt ein App-Theme aus einer Datei. Ein Fehler wird ausgegeben und gemerkt, und das alte Theme bleibt. |
| `theme none` | schaltet das App-Theme aus |
| `style` | benutzt einen anderen eingebundenen Style, siehe [Kapitel 34](34-app-themes.md) |

```uis
theme dark
scale 150
shot build/dark150.png
```

### `window`: nur in ein Fenster schauen

```syntax
window ID
window main
window any
```

Ab hier werden Ziele nur in diesem Fenster gesucht. `window any` sucht wieder überall.

```uis
window 2
click "Apply"
window any
```

### Fenster verschieben, ändern und schließen

```syntax
movewin ID X Y
resizewin ID W H
activate ID
close window ID
```

Hier verschiebt, ändert, aktiviert oder schließt der *Benutzer* das Fenster. Die App bekommt dieselben Ereignisse wie auf
einem echten Desktop.

### `screen`: ein virtueller Monitor

```syntax
screen X Y W H
screen off
```

Popups klappen am Rand des Bildschirms um. Damit du das testen kannst, gibt dieser Befehl allen Fenstern einen Monitor. Die
Zahlen sind sein Arbeitsbereich in DIP, vom Inhalt des Hauptfensters aus gesehen. Ohne ihn ist das Hauptfenster der
Bildschirm für die Popups der anderen Fenster. Beispiel: `apps/gallery/tests/popup_edges.uis`.

## Befehle: Ausgabe

### `shot`: ein Bild speichern

```syntax
shot FILE.png [window ID|desktop] [X Y W H]
```

| Argument | Bedeutung | Standard |
|---|---|---|
| `FILE.png` | die Datei, die geschrieben wird | Pflicht |
| `window ID` | ein anderes Fenster | Hauptfenster |
| `desktop` | alle Fenster und Popups auf einem virtuellen Desktop, auch Popups außerhalb ihres Fensters | aus |
| `X Y W H` | nur dieser Teil, in DIP | alles |

```uis
shot build/all.png
shot build/toolbar.png 0 0 800 48
shot build/menu.png desktop
```

> **Tipp:** Schau dir die Bilder an. Prüfe hell und dunkel und auch 150 % Skalierung.

### `dump`, `print` und `quit`

```syntax
dump [FILE]
print TEXT
quit
```

`dump` gibt [den Baum der Bedienelemente](#der-baum-der-bedienelemente) aus oder schreibt ihn in eine Datei. `print` gibt
eine Zeile aus. `quit` beendet das Skript vorzeitig.

### `bench`: Frame-Zeiten messen

```syntax
bench N
bench N anim [MAX_US]
bench N drag FROM TO [right|middle] [MODIFIER...] [MAX_US]
bench N wheel TARGET DY [MODIFIER...] [MAX_US]
bench N key CHORD [MAX_US]
bench N type "TEXT" [MAX_US]
```

| Form | Was gemessen wird |
|---|---|
| `bench N` | je N-mal: aufbauen, vollständig zeichnen und einen unveränderten Frame zeichnen |
| `anim` | N Frames im Abstand von 16 ms, während sich etwas von selbst bewegt |
| `drag` | die N Bewegungen eines Ziehens. Jeder zweite Durchgang zieht zurück. |
| `wheel` | N Drehungen des Mausrads, abwechselnd `DY` und `-DY` |
| `key`, `type` | N-mal diese Taste oder dieser Text |

Die bewegten Formen messen die Durchläufe und das Zeichnen jedes Frames mit der echten Uhr. Sie geben Mittelwert,
Zeichenzeit, Median und Maximum in Mikrosekunden aus. Mit der Grenze `MAX_US` wird daraus ein Test: Ein Durchgang besteht,
wenn sein Median höchstens `MAX_US` ist. Es gibt bis zu drei Durchgänge, damit ein ausgelasteter Rechner das Ergebnis nicht
verdirbt.

```uis
# 30 Bilder pro Sekunde müssen möglich sein
bench 300 anim 33000
bench 60 wheel list:"Files" -120 16000
```

Wie du die Grenze wählst, steht unter [Zeichenfehler und Geschwindigkeit](#zeichenfehler-und-geschwindigkeit).

## Befehle: Drag and Drop

Diese Befehle spielen die andere Seite: ein anderes Programm, das etwas in deine App zieht, oder den Desktop, der etwas
nimmt, das deine App herauszieht. [Kapitel 7](07-dialogs-and-windows.md) beschreibt Drag and Drop im Code.

### `drop`: etwas wird auf der App abgelegt

```syntax
drop X Y FILE...
drop X Y [files FILE...] [text "TEXT"] [html "TEXT"] [url URL] [image FILE] [copy|move|link] [sync] [allows EFFECT...]
drop X Y self
```

| Argument | Bedeutung |
|---|---|
| `X Y` | wo abgelegt wird, in DIP. Das Fenster ist das mit `window` gewählte. |
| `FILE...` | Dateien. Ohne ein Ablageziel an dieser Stelle bekommt die App `UIC_DROP`. |
| `text`, `html`, `url`, `image` | anderer Inhalt; `image` nimmt eine Bilddatei |
| `copy`, `move`, `link` | der Effekt, den die Plattform liefert |
| `sync` | die Plattform antwortet der Quelle direkt beim Ablegen, wie macOS es tut. `ui.drop_defer()` gibt dann false zurück. |
| `allows EFFECT...` | die Effekte, die die Quelle erlaubt, beim Ablegen mitgegeben wie unter Windows. Ohne Angabe gelten die des `dragover` davor, sonst alle. Im Code: `ui.drag_allowed()`. |
| `self` | das eigene Ziehen der App, das das Fenster verlassen hatte, kommt zurück |

```uis
drop 200 150 build/a.png build/b.png
drop 200 150 text "Hello" copy
drop expect copy
```

### `drop expect`: was geantwortet wurde

```syntax
drop expect copy|move|link|none|pending
```

Die Antwort, die die Quelle des letzten Ablegens bekam. `none` heißt, dass nichts angenommen wurde. `pending` heißt, dass die
Antwort noch aussteht, weil die App `ui.drop_defer` aufgerufen hat. Sonst ist es der Effekt des Ablegens oder der, den
`ui.drop_finish` bekam.

### `dragover` und `dragleave`: etwas schwebt über der App

```syntax
dragover X Y [files] [text] [url] [html] [image] [copy] [move] [link]
dragover expect copy|move|link|none [ctrl] [shift]
dragleave
```

| Befehl | Was er tut |
|---|---|
| `dragover X Y` | ein anderes Programm zieht etwas darüber. Nenne, was es mitbringt (Standard `files`) und welche Effekte die Quelle erlaubt (Standard `copy` und `move`). |
| `dragover expect` | prüft, was die Plattform jetzt antworten würde, so wie der Mauszeiger es zeigt. Das Ziel entscheidet mit `drop_effect_set`. `ctrl` und `shift` sind gehaltene Tasten. |
| `dragleave` | das Gezogene verlässt das Fenster wieder |

### `dragout`: die App zieht etwas heraus

```syntax
dragout expect none
dragout expect text "TEXT"
dragout expect html "TEXT"
dragout expect url "URL"
dragout expect files N
dragout expect image
dragout expect kinds N
dragout end copy|move|link|none
```

`dragout expect` prüft, was die App der Plattform übergeben hat, als ihr Ziehen das Fenster verließ.

* `files N` ist die Anzahl der Dateien, `kinds N` die Bitmaske aller Arten.
* `dragout end` ist die Antwort der Plattform.

## Befehle: Zwischenablage

Ein Skript hat seine eigene Zwischenablage. Die echte rührt es nie an.

| Befehl | Was er tut |
|---|---|
| `clip text "TEXT"` | legt einen Text in die Zwischenablage |
| `clip utf8 FILE` | den genauen Text einer Datei, bis 4 MiB, samt ihren Zeilenenden |
| `clip file FILE` | ein Bild |
| `clip dib FILE` | ein Bild im Format von Windows (DIB) |
| `clip data FORMAT FILE ...` | bis zu vier Formate zugleich: Paare aus `text`, `html`, `rtf` oder `docx` und einer Datei |
| `clip clear` | leert sie |
| `clip save FILE` | schreibt das Bild in eine Datei; `clip save FILE bmp` als BMP |
| `clip save FILE FORMAT` | schreibt die genauen Bytes von `text`, `html`, `rtf` oder `docx` |
| `clip expect KIND` | prüft, was darin ist |

Das kann `KIND` sein:

| Art | Erfüllt, wenn |
|---|---|
| `none` | die Zwischenablage leer ist |
| `text` | sie Text enthält |
| `text-only` | sie nur Text enthält, kein Bild und kein Rich-Text-Format |
| `image`, `png` | sie ein Bild enthält oder eines als PNG |
| `html`, `rtf`, `docx` | sie dieses Format enthält |

```uis
click textbox:"Name"
key ctrl+a ctrl+c
clip expect text
clip text "Replacement"
key ctrl+v
expect textbox:"Name" exists
```

## Befehle: System und Geräte

### `system`: Ereignisse des Betriebssystems

| Befehl | Was passiert |
|---|---|
| `system focus in`, `system focus out` | die App bekommt oder verliert die Tastatur (`UIC_ACTIVE`) |
| `system suspend`, `system resume` | der Computer geht schlafen oder wacht auf (`UIC_SUSPEND`) |
| `system background`, `system foreground` | ein verdeckter Browser-Tab oder `onStop` und `onStart` unter Android |
| `system session-end` | der Benutzer meldet sich ab |
| `system settings WHAT` | der Benutzer hat eine Einstellung des Systems geändert: `theme`, `locale`, `contrast`, `fonts`, `monitors`, `other` oder eine Zahl |
| `system fullscreen on`, `system fullscreen off` | die Plattform hat das Vollbild umgeschaltet, dahinter wahlweise die Id eines Fensters |
| `system hotkey ID` | ein globales Tastenkürzel wurde gedrückt (`UIC_HOTKEY`) |
| `system pick RRGGBB`, `system pick cancel` | die Antwort des Benutzers, während eine Farbe vom Bildschirm gewählt wird (`UIC_PICK`, eine Farbauswahl mit `CP_PIPETTE`) |
| `system browser STATUS` | was `ui.default_browser()` ab jetzt antwortet: `default`, `other` oder `unknown` |
| `system env NAME VALUE` | setzt für diesen Lauf eine Variable `jfgui_*`. Der Wert `-` entfernt sie. |

Tastenkürzel, Farbauswahl und Standardbrowser gehören zu
[Kapitel 21](21-desktop-integration.md).
Ein paar Einzelheiten:

* Ein Skript fragt nie das echte System nach dem Standardbrowser. Am Anfang lautet die Antwort `other`.
* Nach `system browser` verliert die App die Tastatur und bekommt sie zurück (`UIC_ACTIVE` 0 und 1, oder nur 1, wenn sie
  nicht aktiv war). Das sieht aus wie ein Besuch in den Systemeinstellungen. Eine App, die sich den Status merkt, liest
  ihn deshalb neu.
* Nach einer Variablen für eine Systemeinstellung schickst du auch `system settings`, damit die App es bemerkt.
  `jfgui_CSD` wirkt ab dem nächsten Durchlauf.
* `system env jfgui_FONT_FALLBACK 1` erlaubt ab hier Systemschriften für fehlende Zeichen, siehe
  [Kapitel 11](11-styles-and-fonts.md).

### `sensor`: Bewegungssensoren

```syntax
sensor accel|gravity|gyro|magnet X Y Z [ACCURACY]
sensor rot X Y Z W [abs|rel]
sensor none NAME|all
sensor expect NAME off|waiting|running|paused|denied|unavailable
```

Liefert `plat::sensors` einen Messwert, wie es das Gerät täte. Ab dann gibt es diesen Sensor. Ein Sensor, den die App
angehalten hat, liefert nichts. `none` entfernt einen Sensor, `expect` prüft seinen Zustand. Siehe
[Kapitel 36](36-sensors.md).

### `location`: der Standort des Geräts

```syntax
location LAT LON [ACC ALT SPEED BEARING]
location age MS
location searching|denied|off|none
location expect off|searching|fix|paused|denied|disabled|unavailable
```

| Befehl | Bedeutung |
|---|---|
| `location LAT LON ...` | ein Standort mit Genauigkeit, Höhe, Geschwindigkeit und Richtung. Ein `-` heißt, dass das Gerät es nicht angibt. |
| `location age MS` | wie alt der Standort ist |
| `location searching`, `denied` | das Gerät sucht noch, oder der Benutzer hat abgelehnt |
| `location off` | der Benutzer hat den Standort im System ausgeschaltet |
| `location none` | es gibt keinen Ortungsdienst, wie am Anfang eines Skripts |

### `pad`: Gamepads

```syntax
pad connect N [xbox|playstation|nintendo|other] [NAME]
pad disconnect N
pad press N BUTTON [VALUE]
pad release N BUTTON
pad axis N lx|ly|rx|ry VALUE
```

| Argument | Bedeutung |
|---|---|
| `N` | die Nummer des Gamepads, ab 0 |
| `BUTTON` | `a`, `b`, `x`, `y`, `lb`, `rb`, `lt`, `rt`, `back`, `start`, `ls`, `rs`, `up`, `down`, `left`, `right`, `home` |
| `VALUE` bei `press` | wie weit gedrückt wird, 0 bis 1 (Standard 1) |
| `lx`, `ly`, `rx`, `ry` | die Achsen des linken und rechten Sticks. Der Wert geht von -1 bis 1; rechts und unten sind positiv. |

Die App sieht das mit `ui.gamepads` und bekommt `UIC_GAMEPAD`, siehe
[Kapitel 39](39-games.md).

```uis
pad connect 0 xbox
pad press 0 a
pad release 0 a
pad axis 0 lx 0.5
```

## Befehle: GPU-Ausgabe

Das brauchst du nur, wenn du an der Ausgabe über die Grafikkarte selbst arbeitest. Diese Befehle öffnen echte Fenster und
funktionieren unter Windows und unter Linux mit GPU. Anderswo gibt das Skript einmal `SKIP` aus und läuft weiter. Die
Begriffe erklärt [GPU.md](../../GPU.md) unter „Ausgabe der UI“.

| Befehl | Was er tut |
|---|---|
| `gpu on` | zeigt echte Fenster über die Swapchain, ohne sie zu aktivieren. Jedes angezeigte Bild wird zurückgelesen und mit dem Framebuffer verglichen, und jede Eingabe wird sofort gezeichnet. |
| `gpu on fast` | dasselbe ohne Zurücklesen, für Messungen |
| `gpu off` | zurück zu einem Lauf ohne Fenster |
| `gpu wait [MS]` | wartet, bis die Fenster wieder auf der Swapchain sind |
| `gpu hold MS` | echte Zeit vergeht, und die Fenster bleiben, wie sie sind, damit du von außen schauen kannst |
| `gpu lose` | das Grafikgerät verhält sich, als wäre es verloren gegangen |
| `gpu print` | gibt den Zustand aus |
| `gpu budget BYTES` | wie viel Speicher Bildtexturen belegen dürfen |
| `gpu tilebudget BYTES` | wie viel Speicher Canvas-Kacheln belegen dürfen |
| `gpu settle` | jeder Canvas kehrt zum Bild der CPU zurück |
| `gpu shot FILE` | speichert das Bild, das das Fenster gerade zeigt, samt den Kacheln während einer Geste. (`shot` speichert den Framebuffer.) |

Ein Canvas bleibt bis `gpu settle` oder `gpu expect same` auf seinen Kacheln.

**Prüfungen** beginnen mit `gpu expect`. Die mit (*) markierten zählen seit der letzten Prüfung derselben Art.

| Prüfung | Erfüllt, wenn |
|---|---|
| `gpu`, `cpu` | das Fenster auf der Swapchain ist oder auf dem Weg über die CPU |
| `same` | jeder Canvas zur Ruhe gekommen ist, jedes Fenster noch einmal angezeigt wurde und Byte für Byte stimmt |
| `window` | der Inhalt des Fensters dem Framebuffer gleicht (der Weg über die CPU) |
| `screen` | der zusammengesetzte Bildschirm dem Framebuffer gleicht. Ein verdecktes Fenster ist nur ein Hinweis. Unter X11 zählt, was der Server hält. Unter Wayland ist es immer ein Hinweis, weil dort kein Programm ein Fenster lesen darf. |
| `upload N` | höchstens N Bytes hochgeladen wurden (*) |
| `base N` | höchstens N davon in die Basistextur gingen (*) |
| `raster N` | höchstens N Pixel der Basisebene gezeichnet wurden (*) |
| `layers N` | N Ebenen über der Basis eine Textur haben |
| `images N` | N Bildtexturen existieren |
| `apart N` | N Canvas-Flächen aus Kacheln kommen |
| `tiles N` | N Kacheln existieren |
| `fills N` | höchstens N Kacheln gezeichnet wurden (*) |
| `nodiff` | seit dem letzten `same` oder `nodiff` kein Pixel einer Kachel von dem der CPU abwich |

## Befehle: Inspektor

Auch der Live-Inspektor lässt sich ohne Fenster testen. [Kapitel 30](30-inspector.md) beschreibt den Inspektor selbst und
zeigt ein vollständiges Skript.

**Öffnen und auswählen**

| Befehl | Was er tut |
|---|---|
| `inspect on`, `inspect off` | öffnet oder schließt ihn |
| `inspect arm` | schaltet seine Tastenkürzel ein |
| `inspect pick` | beginnt die Auswahl eines Bedienelements mit dem Mauszeiger |
| `inspect select TARGET` | wählt ein Bedienelement aus |

**Bearbeiten** (Entwicklungs-Builds)

| Befehl | Was er tut |
|---|---|
| `inspect set KEY VALUE` | ändert ein Theme-Token, Akzent, Radius, Abstand, Höhe, Textgröße, Schrift, Modus, Style, Sprache oder Skalierung |
| `inspect reset [KEY]` | nimmt eine Änderung oder alle zurück |
| `inspect undo`, `inspect redo` | macht rückgängig und wiederholt |
| `inspect save PATH` | schreibt die Theme-Datei |
| `inspect list` | kopiert die Liste der Änderungen in die Zwischenablage |
| `inspect do click` | klickt das ausgewählte Bedienelement an. Auch `drag DX DY`, `value N`, `type "TEXT"` und `cmd ID`. |

**Quellen** (Entwicklungs-Builds)

| Befehl | Was er tut |
|---|---|
| `inspect editor "COMMAND"`, `inspect editor none` | legt den Editor für diesen Lauf fest. Ein Skript startet nie den eigenen Editor des Benutzers. |
| `inspect open` | „Im Editor öffnen“ für das ausgewählte Bedienelement |
| `inspect open dry` | baut nur die Befehlszeile und prüft die Berechtigung, startet aber nichts |

**Prüfungen** beginnen mit `inspect expect`:

| Prüfung | Erfüllt, wenn |
|---|---|
| `open` | der Inspektor offen ist |
| `idle`, `same` | ein geschlossener Inspektor nichts getan hat und das Bild der App unverändert ist |
| `selected TARGET`, `selector "TEXT"` | dieses Bedienelement ausgewählt ist oder dies sein Ziel für Skripte ist |
| `changes N`, `value KEY "TEXT"`, `list "TEXT"` | die Anzahl der Änderungen, ein Wert oder die Liste stimmt |
| `source "PREFIX"`, `source none`, `sources "PREFIX"` | Datei und Zeile stimmen, in denen die App das Bedienelement aufgerufen hat |
| `opened "TEXT"`, `opened none` | diese Befehlszeile geöffnet wurde |
| `note "TEXT"`, `note none` | dieser Hinweis unter der Quelle steht |

## Echte Fenster und andere Systeme

Skripte laufen ohne Fenster. Manches zeigt sich nur in einem echten: der Fokus, die Titelleiste des Systems, die Grafikkarte.
Darum geht es hier.

### Bilder von echten Fenstern

```sh
python tools/wincap.py build/win/NAME.exe --out cap.png                     # Windows
python tools/wslcap.py --title T --out cap.png -- build/linux/NAME          # Linux über WSL
```

Eine App, die beim Schließen eines echten Fensters ihre Einstellungen speichert, braucht für jeden solchen Lauf einen eigenen
Einstellungsordner, damit ein Test deine nicht ändert. JFPainter hat dafür die Option `--config build/<name>/cfg`.

### Linux-Programme unter Windows

Linux-Programme laufen über WSL:

```sh
wsl.exe -d Ubuntu-24.04 --cd <repo> -e ./build/linux/NAME --script apps/NAME/tests/x.uis
wsl.exe -d Ubuntu-24.04 --cd <repo> -e env jfgui_BACKEND=x11 ./build/linux/NAME ...   # mit X11
```

### Popups am Rand des Bildschirms

In einem Skript testet das [`screen`](#screen-ein-virtueller-monitor). Für echte Fenster gibt es:

| Werkzeug | Was es prüft |
|---|---|
| `tools/wincheck.py popups\|edges` | Windows |
| `tools/x11check.py popups\|edges --backend x11\|wayland` | Linux |
| `tools/wlproxy/popflip.py` | einen Wayland-Compositor, der Popups verschiebt |

> **Hinweis:** In Läufen mit `--script` oder `--shot` wird `UIC_EXIT` nie geschickt.

### Android

Tests für Android brauchen einen Emulator oder ein Gerät und gehören deshalb nicht zur normalen Testreihe. `--serial S` nennt
das Gerät.

| Test | Was er prüft |
|---|---|
| `android_files.py --serial S --apk APK` | Dateien: interner Speicher über einen Neustart, die Dateiauswahl des Systems (beantwortet über UiAutomation), `content://`, die Zwischenablage |
| `android_back.py --serial S` | Zurück als Taste und als Geste, dazu das Fenster in Tabletgrößen. `--no-resize` lässt die Größe eines echten Telefons in Ruhe. |
| `apps/inputtest/tests/android_keys.py --serial S` | die Tasten einer Hardware-Tastatur, die Androids Werkzeug `uinput` ansteckt: jede Taste, gehaltene Tasten, AltGr und tote Tasten des deutschen Layouts |
| `apps/inputtest/tests/android_pointer.py --serial S` | Maus, Stift und Touchpad, genauso angesteckt: jede Taste, das Rad, die Zeigerform, Druck und Neigung, Scrollen mit zwei Fingern, die eingefangene Maus |
| `apps/inputtest/tests/android_pads.py --serial S` | Gamepads, genauso angesteckt: eins von Xbox, eins der Switch, eins, das Android nicht kennt, ein Joystick; zwei zugleich, das Abstecken, der Wechsel in den Hintergrund |
| `android_sensors.py --serial S` | Sensoren und Standort. Funktioniert auch mit einem echten Telefon und sagt dir, was zu tun ist. |
| `android_gpu.py --serial S` | die Ausgabe über die GPU: Swapchain, ihr Lebenslauf, der Rückfall auf die CPU |
| `apps/gputest/tests/android.py --serial S` | `gputest` als Programm für `adb shell` |
| `python tools/android_console.py APP --serial S [-- ARGS]` | ein Programm ohne Oberfläche |
| `python tools/android_ci.py` | alles zusammen auf einem eigenen Emulator, wie es der Workflow `android.yml` auf GitHub tut |

Die ersten drei liegen in `apps/androidGallery/tests/`, das erste startest du also mit
`python apps/androidGallery/tests/android_files.py`. Mit `jfgui_TEST_ANDROID=S` startet die Testreihe die beiden GPU-Tests und
auch die Läufe von `android_ci.py`.

**Programme ohne Oberfläche** (`coretest`, `plattest`, `asynctest`) werden zweimal gebaut: als Programm für `adb shell` und als
Test-APK. `android_console.py` startet beide. Die APK läuft im Prozess einer App, mit dem seccomp-Filter des Systems
([ANDROID.md](../../ANDROID.md), AN0). Eine App mit APK wird mit `jfgui_ANDROID_CONSOLE=1` so gebaut; `apps/jfWord/tests/android.py`
startet damit ihren Selbsttest und ihre Skripte.

**Die Bildschirmtastatur** wird über eine echte `GalleryInputConnection` getestet. Benutze dafür nie `adb shell input text`: Das
schickt Tasten und verpasst alles, was die Tastatur anders macht.

| Instrumentierung | Was sie testet |
|---|---|
| `GalleryInstrumentation` | Textfelder |
| `GalleryOwnImeInstrumentation` | ein Feld, das die App selbst zeichnet |
| `JfWordImeInstrumentation` | `textbox_surface` in jfWord |

Mehr dazu in [apps/androidGallery/README.md](../../../apps/androidGallery/README.md).

## Zeichenfehler und Geschwindigkeit

### Vergessene Pixel: `--verify-dirty`

JFLib zeichnet nur neu, was sich geändert hat. Meldet ein Bedienelement die falsche Fläche, bleiben alte Pixel stehen. Mit
`--verify-dirty` wird jedes teilweise Neuzeichnen mit einem vollständigen verglichen. Vergessene Pixel werden mit dem Rechteck
gemeldet, das sie umschließt.

```sh
target/debug/notes --script tests/smoke.uis --verify-dirty
```

Starte jedes neue Skript einmal so. `build_rs.py test` setzt die Option nicht von selbst. Drei Dinge solltest du wissen:

* Geprüfte Frames verschieben beim Scrollen ihre Pixel, wo immer es geht. Ein Skript, das scrollt, testet also auch das.
  `jfgui_DEBUG=1` gibt jede Verschiebung aus.
* Nach jeder Eingabe wird ein Frame gezeichnet. Eine Ansicht verschiebt ab dem zweiten Frame, der sie bewegt.
* `bench N anim` zeichnet die Frames des weichen Scrollens.

### Frame-Zeiten: `bench`

Die bewegten Formen von [`bench`](#bench-frame-zeiten-messen) messen mit der echten Uhr. Mit `--verify-dirty` findet der Vergleich
nach dem gemessenen Teil statt und zählt nicht mit.

Nimm als Grenze die Zeit, die ein Frame dauern darf, zum Beispiel 33000 µs für 30 Bilder pro Sekunde. Nimm nicht den Messwert von
heute: Median und drei Durchgänge helfen gegen einen ausgelasteten Rechner, aber nicht gegen eine zu knappe Grenze. Ein
vollständiges Beispiel ist `tests/perf.uis` von JFNetworker: 500 Geräte und 800 Kabel bei 1920 x 1080, mit 300 bewegten Frames,
Verschieben, Zoomen und Ziehen.

### Schnelle Eingaben unter Linux

`python tools/keyburst.py [--keys N]` prüft, dass keine Taste verloren geht. Es setzt einen Proxy zwischen
`linuxtest --test burst` und den X-Server oder Compositor von WSLg. Der Proxy schreibt N Tastendrücke auf einmal, einmal während
das Backend auf eine Antwort wartet und einmal während es auf Ereignisse wartet. Alle müssen ankommen, in der richtigen
Reihenfolge.

## Wie Frames auf den Bildschirm kommen

Hintergrundwissen: Diesen Abschnitt brauchst du nur, wenn du an der Ausgabe von JFLib selbst arbeitest oder
`plat::win_present` selbst aufrufst.

### Über die Grafikkarte

Das ist der Standard unter Windows, Linux und Android. `jfgui_GPU=0` schaltet es aus. Die geänderten Rechtecke gehen in eine Textur,
und eine Swapchain zeigt sie, ohne je auf den Bildschirm zu warten.

* Unter Windows liegt die Swapchain auf einem Kindfenster. Unter Linux sind es dma-bufs auf dem Fenster selbst, über den eigenen
  Wayland- und X11-Code von JFLib, ohne libwayland oder libxcb.
* Jede Ebene über der Basis hat eine eigene Textur. Schließt oder bewegt sich ein Popup, kostet das nichts von dem, was darunter
  liegt.
* Große, deckende `draw_image`s, die immer wieder neu gezeichnet werden, werden zu Texturen. In `Ui::fb()` können ihre Pixel dann
  fehlen; `Ui::gpu_settle()` zeichnet sie.
* Die ersten Frames, jeder Frame während einer Größenänderung, Fenster nach einem Fehler und Popups außerhalb des Fensters nehmen
  den Weg über die CPU.

Der Code steht in `lib/ui/gpu_out.rs`. Mehr steht in [GPU.md](../../GPU.md) unter „Ausgabe der UI“, „Ausgabe unter Linux“ und „Ebenen und
Bilder“.

### Über die CPU

`plat::win_present(w, frame, rects)` kopiert die geänderten Rechtecke einmal, direkt vom Framebuffer in Richtung Bildschirm. `bench`
misst das nicht mit.

| System | Wohin die Pixel gehen |
|---|---|
| Windows | in eine Kopie, die das Fenster behält (eine DIB-Section), dann mit BitBlt auf den Bildschirm, gebündelt mit `GdiFlush`. `WM_PAINT` zeichnet aus dieser Kopie. |
| X11 | in eines von zwei MIT-SHM-Segmenten, dann `ShmPutImage`. Jedes Segment hält einen ganzen Frame und weiß, wo er veraltet ist; das zuletzt gezeigte wird zuerst versucht. Expose liest daraus. |
| Wayland | in einen freien `wl_shm`-Puffer, der auf seinen Commit wartet (den Frame-Callback) |
| Browser, Android | die Bytes B, G, R, x werden beim Kopieren zu R, G, B, A. Der Host kopiert die Zeilen in einen Puffer pro Frame: ImageData der Seite oder das Bitmap von Android. |

Nur wenn jedes Segment oder jeder Puffer belegt ist, warten die Änderungen in einem Zwischenbild. Im Browser und unter Android
*ist* ein Fenster, das den Canvas füllt und keine Popups hat, der Canvas; dann wird nichts zusammengesetzt.

Unter Windows, X11 und Wayland werden große Kopien auf die Worker-Threads verteilt: ab 1 MB in Zeilenbändern, ab 12 MB zusätzlich
mit Streaming-Schreibzugriffen am Cache vorbei. Ein 4K-Frame hat 32 MB. Kleinere Kopien bleiben auf dem UI-Thread. Die Schwellen
sind `gfx::COPY_PAR_MIN` und `COPY_STREAM_MIN`, der Code steht in `lib/plat/present_copy.rs`.

> **Hinweis:** Pixel außerhalb der Rechtecke müssen noch das sein, was das letzte Present dieses Fensters zeigte. Die Rechtecke der
> UI decken jede Änderung ab, und `--verify-dirty` prüft das.

### Messen und prüfen

| Werkzeug | Was es tut |
|---|---|
| `plat::present_time()` | die Summe der Zeit, die dort verbraucht wurde |
| `plattest --test present-bench [--size WxH]` | misst einen 4K-Frame in einem echten Fenster (der ganze Frame, eine Schreibmarke, eine Textzeile, 20 Blöcke, ein Band) und die Kopie allein |
| `linuxtest --test pbench [--size WxH] [--gap MS]` | die Zeit pro Frame (der ganze Frame, zwei Kästen, ein Viertel, 40 Rechtecke) unter Windows, X11 und Wayland |
| `linuxtest --test pcheck` | liest die angezeigten Pixel zurück und vergleicht sie |
| `node tools/tests/web_present.mjs BUILD [--base OLD]` | misst den Browser-Worker und vergleicht Canvas und Framebuffer in Chromium und Firefox |
| `GalleryPresentInstrumentation` | dasselbe für Android, in `apps/androidGallery` |

`pcheck` liest unter Windows den DC des Fensters, unter X11 `GetImage` und unter Wayland den übergebenen `wl_shm`-Puffer. Es prüft nach
teilweisen Presents, direkt aufeinanderfolgenden Frames, Verstecken und Zeigen, Minimieren, `WM_PAINT` und einer neuen Größe. Unter
Linux wählst du den Weg mit `jfgui_BACKEND=x11|wayland` und `jfgui_X11SHM=fd|sysv|off`.

## Prüfungen für die Arbeit an JFLib selbst

Diese Befehle laufen im JFLib-Repository:

```sh
python build_rs.py test --quick --test-jobs 1   # die Skripte eines nach dem anderen
python build_rs.py check                        # der Regel-Lint, dann Clippy über die Bibliothek
python build_rs.py check --quick                # nur der Regel-Lint
python tools/gendoc.py --check                  # docs/API.md passt zu den Doc-Kommentaren
python build_rs.py api-diff                     # die öffentliche API seit dem letzten Release (VERSIONING.md)
python build_rs.py i18n [APP]                   # die Kataloge: fehlende, unübersetzte, unbenutzte Texte
```

### Clippy

`check` startet `cargo clippy` über die Crates der Bibliothek, für jedes Ziel. `--target` wählt eines aus. Standard sind unter Windows
beide Ziele, sonst das des Rechners, und Linux wird in seinen beiden Builds geprüft.

* Nur die Gruppen `correctness` und `suspicious` sind an, als Fehler.
* Drei Lints, die eine übliche Schreibweise dieses Codes bemängeln, sind überall aus. `CLIPPY_OFF` in `build_rs.py` nennt sie mit den
  Gründen.
* Eine Stelle, die so richtig ist, bekommt `#[allow(clippy::NAME)]` und einen Kommentar mit der Begründung.
* Kein Build und kein `test` startet Clippy. Der erste Lauf dauert Minuten pro Ziel, spätere Sekunden.

### Vergleich mit der Assembler-Fassung

Manche Apps gibt es auch als ältere Fassung in Assembler. Sie gehört nicht zu diesem Repository.
`build_rs.py test` sucht sie in einem Ordner `legacy/` neben dem Checkout. Ohne diesen Ordner entfällt der Vergleich. `python tools/parity.py app NAME` startet beide Fassungen und vergleicht sie: Pixel, Dumps,
Ausgabe und Exit-Codes. Es macht Bilder in hell und dunkel bei 100 und 150 % und startet jedes Skript.

* `apps/NAME/parity.txt` kann Skripte als offen markieren und Bereiche des Bildes ausblenden.
* Die Referenzprogramme liegen in `build/rwref`. In einem Worktree setzt du `jfgui_REF=<main checkout>/build/rwref`.
* `parity.py ... --style S` vergleicht einen anderen Style ([STYLES.md](../../STYLES.md)).

### Prüfwerkzeuge der Bibliothek

`tools/*_check.py` testen Codecs, Kernels und Effekte gegen den Rust-Build mit `--out build`. Dazu gehören `codec_check`, `png_check`,
`jxl_check`, `blend_check` und `fx_check`.

`python tools/diffcheck.py TOOL` vergleicht außerdem jedes Ergebnis Byte für Byte mit dem Assembler-Build.
