# S5: JFScript gegen seine Zielwerte (G6)

Messung vom 2026-11-29 für Stufe S5 von JFScript (`docs/RICHTUNG.md` im Repository von JFScript, G6 „Tempo“):
die Zielwerte als wiederholbare Messungen, auf dem Entwicklungsrechner und auf dem ThinkPad mit Iris Xe, der
Zielklasse. Gemessen ist der Stand **vor** den beiden Arbeiten, die parallel laufen (Gleitkomma in Hardware in
JFScript, eine schnellere Formel-Engine in `lib/diagram_core`): JFLib `origin/main` c1936415 mit diesem Zweig,
JFScript 1641228 (der Crate `script` ist derselbe wie im Lock von JFLib, 9befa89; dazwischen liegt nur
RICHTUNG.md). Optimiert ist nichts; ein Versuch an einer Kopie der VM (unten) zeigt nur, wohin die Zeit geht.

JFDiagrammer gehört nicht mehr zu S5: JFScript kommt dort wieder heraus (Entscheidung F7 von JFDiagrammer, „später,
nicht in Phase 2“, Nutzer am 2026-11-29). Was vorher schon gemessen war, steht als [Notiz](#notiz-jfdiagrammer)
am Ende; den Handler eines Ereignisses misst jetzt ein kleiner eigener Host.

## Ergebnis

| Ziel (G6) | Iris Xe (ThinkPad) | Ryzen 5 3600 (unter Last) | Hält? |
| --- | ---: | ---: | --- |
| `modeltool`: Skript-Teil eines Modells mit 1000 Teilen unter 1 s | 8,5 ms (1023 Teile) | 12,7 ms | ja, 100-fach; auch mit Geometrie und Prüfungen 0,17 s |
| Handler „Auswahl geändert“ unter 5 ms, 1 bis 10 markierte Objekte | 1 bis 7 µs, 99 % unter 10 µs, höchstens 0,9 ms | 1 bis 11 µs | ja, 500-fach |
| dasselbe, 1000 markierte Objekte | 0,54 bis 0,64 ms, 99 % 1,8 bis 2,1 ms, höchstens 2,4 bis 2,8 ms | 1,1 bis 1,5 ms (Last) | ja, knapp im Schlimmsten |
| dasselbe, 10 000 markierte Objekte („alles wählen“ auf einer großen Seite) | **35 bis 36 ms**, 99 % 45 bis 48 ms | 63 bis 84 ms (Last) | **nein**, 7-fach verfehlt |
| JFNetworker unverändert | – | – | ja: nichts hier berührt JFNetworker oder JFScript |

Die VM selbst ist für keines der Ziele die Grenze. Im Modell mit 1000 Teilen trägt das Interpretieren rund 1 ms
von 8,5 ms; der Rest sind die Aufrufe des Hosts auf der Seite der VM, das Freigeben der Meshes, Texte, Maps und das
Übersetzen. Verfehlt wird nur der Handler über sehr viele Host-Objekte, und dort liegt die Zeit nicht in der
Schleife, sondern im Anlegen der Objekte, im Sammler und vor allem in einer quadratischen Stelle der VM
(`object_value` durchsucht bei jedem neuen Objekt die Liste der freigegebenen, [unten](#wohin-die-zeit-geht)):
ohne sie 3,3 bis 4,3 ms statt 35 ms.

## Nach S5 (JFScript d78579a)

Die quadratische Stelle ist behoben (die Freigaben bleiben bis zur Meldung liegen, ein Objekt, das wieder lebt,
wird dann ausgelassen), und JFScript rechnet `+ − × ÷`, die Wurzel und `math.*` in Hardware (JFScript
`docs/FLOAT.md`). Der Handler auf dem Ryzen unter Last, gleicher Brennstoff und gleiche Zahl der Sammelläufe:

| Handler, markierte Objekte | vorher: Mittel / 99 % (µs) | nachher |
| --- | ---: | ---: |
| zählen, 1000 | 1822 / 82 789 | 484 / 2082 |
| zählen, 10 000 | 96 415 / 271 121 | 4126 / 6201 |
| Statuszeile, 1000 | 1648 / 43 937 | 559 / 1958 |
| Statuszeile, 10 000 | 91 613 / 244 848 | 5549 / 9510 |

Auf dem ThinkPad zeigte der Versuch an der Kopie der VM 3,3 ms für 10 000 (Ziel 5 ms). Die Schleifen mit
Gleitkomma (Messung des Gleitkomma-Agenten, Ryzen unter Last, bestes von 7): drei Rechnungen 161 → 106 ns je
Runde, `math.sin` 902 → 237 ns, `math.sqrt` 799 → 188 ns, `pow` mit `exp` 3667 → 531 ns. `modeltool` behält seine
Prüfsumme `ff9e060c8233c600` Bit für Bit.

## Die Rechner

| | Entwicklungsrechner | ThinkPad (Zielklasse Iris Xe) |
| --- | --- | --- |
| Prozessor | AMD Ryzen 5 3600, 6 Kerne, 12 Threads | Intel Core i7-1165G7 (Tiger Lake, Iris Xe), 4 Kerne, 8 Threads |
| System | Windows 11 Pro 26200 | Kubuntu 26.04, Kernel 7.0, glibc 2.43 |
| Programme | Windows x86-64 | Linux x86-64, hier gebaut (siehe [Befehle](#befehle)), ohne Fenster gestartet |
| Last | 87 bis 100 % CPU: andere Sitzungen bauten die ganze Zeit (`rustc`, `cargo`) | Lauf 3 (Tabellen): Last 2,4 bis 3,5, eine fremde Prüfung (`narsil_encoding`) belegte rund 1,8 Kerne; im **Akkubetrieb** (`AC online 0`), `platform_profile balanced` |

Auf dem Entwicklungsrechner sind die Mittelwerte brauchbar, die Spitzen (99 %, höchstens) nicht: sie zeigen vor
allem, wann der Prozess warten musste. Die Zahlen des ThinkPads sind die maßgeblichen. Auf dem ThinkPad liefen drei
Durchgänge: 1 (15:53, Last 15 durch eine fremde Testsuite, am Netz), 2 (16:19, Last 2,9 bis 7,8, Akku) und 3 (16:30,
der ruhigste); die Tabellen zeigen Durchgang 3, bei `modeltool` auch 2, die Lage der VM-Zahlen war in 2 und 3 gleich
(jfs-Schleifen und `scripttest` innerhalb von 3 %).

Jede Messung lief 7-mal; angegeben ist der Median, in Klammern der kleinste und der größte Wert. Die Schleifen von
`jfs`, `scripttest` und `script_event_bench` laufen je Lauf in einem eigenen Prozess, `modeltool --bench` macht
seine 7 Läufe nach einem zum Aufwärmen in einem Prozess.

## 1. `modeltool`: ein Modell mit 1000 Teilen

Das Modell ist [`apps/modeltool/examples/siedlung.jfs`](../apps/modeltool/examples/siedlung.jfs): 28 Häuser aus
den Bauteilen von `haus.jfs` (`haus_teile.jfs`: Wände mit Öffnungen, Fenster, Haustür, Satteldach), jedes in
Länge, Breite, Dachneigung und Fenstern anders, auf Grundstücken mit Zaun (Pfosten und Latten über `vec`-Rechnung),
Baum und Weg, an zwei Straßen. 1023 Teile, 51 412 Dreiecke, 8516 Meshes gemacht (höchstens 1962 zugleich),
Brennstoff 153 163. Es steht neben den Beispielen, weil es deren Modul importiert, gehört aber nicht zu ihnen:
nicht in `examples.rs`, nicht in `--examples`, nicht in der Prüfsumme (`ff9e060c8233c600` bleibt).

`modeltool --bench DATEI.jfs [--runs N]` (`src/bench.rs`) teilt jeden Lauf in Übersetzen (`compile_api` mit der
Beschreibung), VM (der Lauf ohne die Zeit in Host-Funktionen), Host-Funktionen (Geometrie und `model.add`),
Fertigmachen der Teile (UV, Schlüssel) und die Prüfungen. Der Skript-Teil nach G6 ist Übersetzen + VM.

| ms | ThinkPad, Lauf 3 | ThinkPad, Lauf 2 | Ryzen (Last) |
| --- | ---: | ---: | ---: |
| übersetzen | 1,01 (0,94 – 1,12) | 1,03 | 1,44 (1,13 – 1,82) |
| VM | 7,44 (7,23 – 7,92) | 8,72 | 10,88 (10,07 – 13,83) |
| **Skript-Teil (G6)** | **8,45 (8,27 – 8,93)** | **9,74** | **12,71 (11,49 – 15,23)** |
| Host-Funktionen (Geometrie, `model.add`) | 38,30 (37,25 – 41,21) | 45,13 | 53,94 (52,31 – 68,06) |
| Teile fertig machen (UV) | 13,75 | 14,93 | 18,11 |
| = `run_script` | 60,47 (59,29 – 63,74) | 69,61 | 86,86 (80,43 – 100,89) |
| Prüfungen des Modells | 110,70 (109,77 – 125,58) | 121,22 | 118,50 (106,03 – 134,38) |

In Lauf 1 auf dem ThinkPad (Last 15) war der Skript-Teil 37,7 ms, der ganze Lauf mit Prüfungen 0,69 s; auch
dann hält das Ziel.

Die Host-Funktionen nach Namen (ThinkPad, ein Lauf mit Zählung): 10 600 Aufrufe, 37,5 ms; `geom.box` 1648-mal
9,6 ms, `m.move` 4206-mal 6,4 ms, `geom.sweep` 499-mal 6,2 ms, `geom.sphere` 28-mal 4,9 ms, `geom.cylinder` 2,8 ms,
`m.rotate_y` 1412-mal 2,6 ms, `geom.merge` 527-mal 1,9 ms, `model.add` 1023-mal 1,2 ms, `m.array` 1,1 ms, der Rest
unter 0,4 ms. Dazu, im Anteil der VM: 1288 Operatoren eines `vec`, 28 Eigenschaften und **7728 freigegebene
Meshes (2,3 ms: `Host::drop` gibt ihre Ecken frei)**.

Was eine Runde einer Schleife kostet (`modeltool --bench`, ns, Median aus 7 Läufen; „mehr“ ist die Runde ohne die
leere Schleife, aufgeteilt in VM und Host):

| Schleife (`for k in 0..n { .. }`) | ThinkPad | mehr: VM / Host | Ryzen (Last) | mehr: VM / Host |
| --- | ---: | ---: | ---: | ---: |
| leer: `s = k` | 35 | – | 35 | – |
| Feld einer Map: `s = p.mat` | 37 | 2 / 0 (Lauf 2: 17) | 53 | 18 / 0 |
| Skriptfunktion: `s = f(k)` | 58 | 23 / 0 | 75 | 41 / 0 |
| Map bauen: `s = {m: k, mat: "putz", name: "t"}` | 130 | 95 / 0 | 225 | 190 / 0 |
| Text mit Zahlen: `s = "haus ${k} ${x}"` | 356 | 321 / 0 | 525 | 490 / 0 |
| Host-Funktion: `s = vec(1, 2, 3)` | 528 | 191 / 302 | 485 | 150 / 300 |
| Eigenschaft eines `vec`: `s = a.x` | 109 | 74 / 0 | 139 | 104 / 0 |
| Operator eines `vec`: `a = a + d` | 176 | 140 / 0 | 285 | 250 / 0 |
| Methode eines Mesh mit 12 Dreiecken: `s = b.move(0.1, 0, 0)` | 1801 | 374 / 1393 | 3950 | 848 / 3067 |
| `model.add(b, "grau", "t")` | 1190 | 244 / 911 | 1374 | 125 / 1214 |

(Eigenschaften und Operatoren zählt der Host nicht als Host-Zeit, sie stehen ganz bei der VM; die Methode enthält
auf der Seite der VM das Freigeben der Meshes, die die Schleife fallen lässt. Unterschiede unter 10 ns liegen im
Rauschen.)

## 2. Ein Handler eines Ereignisses

`tools/script_event_bench` ist ein kleiner Host: ein Dokument mit 20 000 Shapes (Host-Objekte mit `id`, `x`,
`name`), seine Auswahl (`doc.selection`, bei jedem Lesen eine neue Liste von Host-Objekten, wie ein Objektmodell
sie gibt) und das Ereignis `selection_changed`; der Handler läuft über `Vm::emit` wie in einer App (ein eigener
Aufruf mit Brennstoff und Grenzen). Drei Handler: leer; über die Auswahl zählen (der Handler der Messung von S6 in
JFDiagrammer); eine Statuszeile (`x` jedes Shapes lesen, einen Text bauen). Je Fall 2000 Ereignisse (bei 10 000
markierten 200) nach einem Zehntel davon zum Aufwärmen, jedes einzeln gemessen. µs je Ereignis:

| Handler | markiert | ThinkPad: Mittel | 99 % | höchstens | Ryzen (Last): Mittel | Brennstoff | Sammlungen |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| leer | 1 | 0,36 | 1 | 5 | 0,21 | 2 | 0 |
| leer | 10 000 | 0,40 | 1 | 1 | 0,26 | 2 | 0 |
| zählen (S6) | 1 | 0,92 | 3 | 58 | 1,08 | 15 | 0 |
| zählen (S6) | 10 | 5,31 | 8 | 926 | 7,11 | 78 | 4 |
| zählen (S6) | 1000 | 542,6 (536,6 – 565,9) | 1805 | 2380 | 1544 | 7008 | 439 |
| zählen (S6) | 10 000 | **35 435** (34 657 – 35 838) | 44 976 | 50 341 | 63 116 | 70 008 | 439 |
| Statuszeile | 1 | 1,93 | 3 | 229 | 2,40 | 36 | 1 |
| Statuszeile | 10 | 6,89 | 9 | 692 | 10,61 | 108 | 5 |
| Statuszeile | 1000 | 643,3 (633,8 – 671,7) | 2060 | 2815 | 1057 | 8028 | 439 |
| Statuszeile | 10 000 | **36 406** (35 468 – 38 295) | 47 848 | 53 495 | 83 650 | 80 028 | 439 |

(Die leeren Handler mit 10 und 1000 markierten liegen wie die mit 1 und 10 000. Die Spitzen von 0,7 bis 0,9 ms bei
10 markierten fallen mit den vier, fünf Sammlungen zusammen; ein leerer Handler, der nichts anlegt, hat keine. Die
Werte des Ryzen schwanken unter der Last bis um das Fünffache.)

Bis 10 markierte liegt der Handler 500-fach unter dem Ziel, selbst die seltene Sammlung bleibt unter 1 ms. Mit 1000
markierten hält er im Mittel und bei 99 %, die Spitze liegt bei der Hälfte des Ziels. Mit 10 000 markierten verfehlt
er es 7-fach, und zwar nicht linear: zehnmal so viele Objekte kosten 65-mal so viel.

## 3. Die VM: Schleifen von `jfs` und `scripttest --bench vm`

Die Schleifen der Tabelle von G2, mit `jfs --fuel 0` (Release), im Skript mit `now()` gemessen (ohne Start und
Übersetzen), `s` und `x` sind Variablen der obersten Ebene:

| Schleife | Runden | ThinkPad: ns je Runde | Ryzen (Last): ns je Runde | G2 (2026-11-23, Ryzen unter Last) |
| --- | ---: | ---: | ---: | ---: |
| leer: `s = i` | 3 000 000 | 35,0 (34,8 – 35,8) | 40,8 (39,2 – 42,9) | 66 |
| drei Ganzzahl-Rechnungen: `s = (i * 3 + 7) % 1000` | 3 000 000 | 51,8 (51,6 – 54,7) | 76,1 (72,3 – 82,8) | 77 |
| drei Gleitkomma-Rechnungen: `s = x * 1.5 + 0.25 - x` | 3 000 000 | 87,7 (87,1 – 88,7) | 142,6 (136,7 – 144,8) | 122 |
| `math.sin` und zwei Rechnungen: `s = math.sin(i * 0.001) + 0.5` | 300 000 | 572,8 (558,4 – 594,9) | 754,8 (742,4 – 858,2) | 1300 |

In ms für die ganze Schleife: ThinkPad 105 / 156 / 263 / 172, Ryzen 123 / 228 / 428 / 226; der ganze Prozess dazu
2 bis 3 ms mehr (ThinkPad), auf dem Ryzen unter Last 20 bis 30 ms. G2 hat die Form seiner Schleifen nicht
festgehalten (vermutlich `while` mit eigenem Zähler und die Zeit des Prozesses); die Zahlen hier sind darum nur
untereinander und mit späteren Läufen desselben Werkzeugs vergleichbar, nicht mit G2.

Gelesen: eine Runde der leeren `for`-Schleife kostet 35 ns, nach `scripttest` (rund 5 ns je Befehl in `for`) sechs
bis sieben Befehle; eine `while`-Schleife mit eigenem Zähler braucht rund zehn, das passt zu den 66 ns von G2. Die
drei Ganzzahl-Rechnungen mit ihren drei Konstanten sind sechs Befehle mehr und kosten 17 ns mehr (rund 3 ns je
Befehl), die drei Gleitkomma-Rechnungen ebenso viele Befehle, aber 53 ns mehr: eine Gleitkomma-Rechnung in Software
kostet auf dem ThinkPad rund 14 ns statt rund 3 ns, auf dem Ryzen unter Last rund 30 ns. Ein `math.sin` kostet rund
0,5 µs. Diese beiden Zeilen sollten mit dem Gleitkomma in Hardware deutlich fallen, die leere und die
Ganzzahl-Schleife nicht.

`scripttest --bench vm` (jeder Lauf nimmt intern das Beste aus fünf), ns je Einheit Brennstoff:

| Programm | ThinkPad | Ryzen (Last) |
| --- | ---: | ---: |
| calls | 6,57 (6,56 – 6,66) | 8,91 |
| loop | 4,86 (4,80 – 4,91) | 6,56 |
| for | 5,21 (5,21 – 5,38) | 6,39 |
| strings | 14,38 | 20,70 |
| maps | 20,03 | 30,86 |
| closures | 5,72 | 7,45 |
| alle | 6,69 (6,65 – 6,75) | 9,17 |
| mit Debugger (jeder Befehl geprüft) | 31,70 | 54,55 |
| Host-Objekte, ns je Runde: Map-Feld setzen / Eigenschaft setzen / lesen / `vec +` / Methode | 39 / 108 / 108 / 206 / 79 | 54 / 121 / 124 / 324 / 131 |

## Wohin die Zeit geht

**`modeltool`, Skript-Teil 8,5 ms (ThinkPad):** Übersetzen 1,0 ms; in der VM (7,4 ms) rund 2,3 ms Freigeben der
Meshes (`Host::drop` des Hosts, im Anteil der VM, weil die VM es aufruft), rund 2,5 ms die Seite der VM von 10 600
Aufrufen des Hosts (0,2 bis 0,4 µs je Aufruf: der Name als Text, die Argumente in einen eigenen Puffer, die
Prüfung des Ergebnisses; für Eigenschaften und Operatoren der kalte Weg über `Exc::Hook`, der `exec` verlässt und
neu betritt), rund 0,5 ms Texte und Maps der Teile (ein Text mit einer Zahl kostet 0,3 µs: die Zahl wird in
Software formatiert), rund 0,8 ms das Interpretieren selbst (153 163 Einheiten Brennstoff, fast alles Befehle, zu rund 5 ns), der Rest Listen,
Closures, vier Sammlungen und das Übersetzen des Moduls. Auf der Seite des Hosts kostet ein Aufruf von `modeltool`
ohne Geometrie 0,3 µs (`vec(1, 2, 3)`): `extra_arguments` durchsucht bei jedem Aufruf alle Signaturen
(`Api::sigs` filtert über alle Namen und legt einen Vektor an), Methoden formatieren ihren Namen zweimal
(`"move()"`). Das ist Sache von `modeltool`, nicht der VM, und für das Ziel ohne Bedeutung.

**Der Handler über viele Host-Objekte:** jedes Lesen von `doc.selection` legt so viele Host-Objekte an, wie
markiert sind (`Cx::new_object`: ein Eintrag in der `BTreeMap` der Objekte, ein Heap-Objekt), und der Sammler gibt
sie später einzeln wieder frei (Eintrag entfernen, in die Liste `dropped`, `Host::drop`). Bei 1000 markierten sammelt
die VM alle fünf Ereignisse (256 KiB Mindestschwelle). Dazu die quadratische Stelle: `object_value`
(`script/vm.rs`) prüft bei **jedem** neuen Objekt mit `self.dropped.retain(..)` die ganze Liste der freigegebenen,
die erst beim nächsten Aufruf des Hosts geleert wird. Läuft der Sammler mitten in einem Aufruf, der viele Objekte
anlegt (das Lesen von 10 000 markierten), wird jedes weitere Objekt gegen Tausende Einträge geprüft.

Versuch an einer Kopie der VM (JFScript 1641228, nur diese drei Zeilen gestrichen; kein Vorschlag für den Code, die
Prüfung dient dazu, dass der Host nie von der Lücke eines zurückgekehrten Objekts erfährt), abwechselnd mit dem
unveränderten Stand, je drei Läufe, Median, µs je Ereignis:

| Handler, markiert | ThinkPad 1641228 | ohne die Prüfung | Ryzen (Last) 1641228 | ohne die Prüfung |
| --- | ---: | ---: | ---: | ---: |
| zählen, 1000: Mittel / 99 % | 552 / 2125 | 377 / 925 | 938 / 9692 | 463 / 2012 |
| zählen, 10 000: Mittel / 99 % | 35 602 / 48 821 | 3331 / 5239 | 90 924 / 761 942 | 4585 / 14 508 |
| Statuszeile, 1000: Mittel / 99 % | 655 / 2238 | 466 / 1057 | 1325 / 19 798 | 714 / 3522 |
| Statuszeile, 10 000: Mittel / 99 % | 36 122 / 43 174 | 4338 / 6830 | 116 237 / 631 409 | 9270 / 39 990 |

Ohne die Prüfung wächst die Zeit linear (rund 0,33 µs je Objekt und Ereignis: anlegen, eintragen, sammeln,
austragen, eine Runde der Schleife), und 10 000 markierte liegen mit 3,3 bis 4,3 ms knapp unter dem Ziel, bei 99 %
knapp darüber.

## Was an der VM zu tun wäre

Geschätzt aus den Messungen oben; die Ziele brauchen nur den ersten Punkt, für sehr große Auswahlen den zweiten.

1. **Die Prüfung in `object_value` billig machen** (ein paar Zeilen in `script/vm.rs`: etwa beim Ausliefern in
   `deliver` überspringen, was laut `objects` wieder lebt, statt bei jedem neuen Objekt die Liste zu durchsuchen).
   Wirkung: 10 000 markierte 35 ms → rund 3,5 ms (ThinkPad), 1000 markierte −30 % im Mittel, −55 % bei 99 %. Stunden.
   Empfohlen.
2. **Billigere Host-Objekte:** die Tabelle der Objekte als Hash statt `BTreeMap`, das Austragen beim Sammeln ohne
   Suche; eine Schwelle des Sammlers, die mit dem Anlegen wächst statt 256 KiB fest. Schätzung: 0,33 → rund 0,2 µs je
   Objekt, 10 000 markierte rund 2 ms, weniger Spitzen. Tage. Für Hosts mit sehr großen Mengen ist der größere Hebel
   im Host selbst: eine Auswahl als ein Host-Objekt mit Länge, Index und Iteration statt einer Liste von 10 000
   neuen Objekten.
3. **Billigere Aufrufe des Hosts** (G6): die Seite der VM kostet 0,2 bis 0,4 µs je Aufruf (der Name als
   `Arc<str>` kopiert, die Argumente in einen eigenen Puffer, `deliver` geprüft, das Ergebnis geprüft); Eigenschaften
   und Operatoren gehen über `Exc::Hook` aus der Befehlsschleife heraus und wieder hinein (ein `vec`-Feld 74 ns
   statt 2 bis 17 ns für ein Map-Feld). Ein direkter Weg für `Value::Host` in `GetField`, `SetField` und den
   Operatoren und ein schlankerer `call_native`: rund −50 ns je Eigenschaft, −100 ns je Aufruf. Wirkung auf
   `modeltool` 1000 Teile: rund −1 bis −1,5 ms von 8,5; auf den Statuszeilen-Handler mit 10 000 markierten rund
   −0,5 ms. Tage.
4. **Zwischenspeicher für Feldzugriffe** (G6): ein Map-Feld kostet 2 bis 18 ns mehr als eine lokale Variable, Map
   bauen 95 ns. Ein Cache je Befehl spart höchstens rund 10 ns je Zugriff; in keinem Ziel messbar. Nicht jetzt.
5. **Register statt Stapel** (G6): das Interpretieren selbst trägt rund 1 ms des Modells mit 1000 Teilen und nichts
   Nennenswertes am Handler. Eine Register-VM spart erfahrungsgemäß 30 bis 45 % der Befehle und 25 bis 35 % der Zeit
   reiner Schleifen (die leere Schleife hier rund 35 → 25 ns). Teuer: Übersetzer, Debugger (Stapel, Locals), und der
   Brennstoff zählt Befehle, in JFNetworker ist er simulierte Zeit, also bräuchte es eine Version der Sprache oder
   eine Abrechnung nach den alten Befehlen (G7.1). Wochen. Nicht für G6 nötig.
6. Klein und ohne Folgen für den Brennstoff: die zwei Vergleiche des Brennstoffs je Befehl zu einem zusammenlegen und
   `yield_req` nur nach Aufrufen von Natives prüfen statt nach jedem Befehl; geschätzt 5 bis 10 % in reinen
   Schleifen. Stunden.
7. Das Gleitkomma in Hardware (die parallele Arbeit) ändert an den Zielen nichts Messbares: im Modell und in den
   Handlern rechnet das Skript kaum; es macht die Gleitkomma-Schleife und `math.sin` schneller.

## Befehle

Alles aus dem Arbeitsbaum von JFLib, Git Bash unter Windows; `$TEMP` ist der temporäre Ordner von Windows.
JFScripts Checkout bleibt unberührt: gebaut wird aus einem Export des Commits.

```sh
# JFScript: jfs und scripttest, Windows und Linux (Linux wie tools/linux_test.py in JFScript: rust-lld, ohne cc)
git -C ../JFScript archive 1641228 | tar -x -C "$TEMP/s5-jfs-src"        # Ordner vorher anlegen
cd "$TEMP/s5-jfs-src"
CARGO_TARGET_DIR="$TEMP/s5-jfs" cargo build --release --locked -p jfs -p scripttest
CARGO_TARGET_DIR="$TEMP/s5-jfs" cargo build --release --locked -p jfs -p scripttest --target x86_64-unknown-linux-gnu \
  --config 'target.x86_64-unknown-linux-gnu.rustflags=["-C", "linker=rust-lld", "-C", "linker-flavor=ld.lld"]'

# der Handler: tools/script_event_bench (eigener Workspace, JFLib 0.2.1 von crates.io, JFScript per Git auf 1641228)
cd tools/script_event_bench
CARGO_TARGET_DIR="$TEMP/s5-event" cargo build --release --locked
CARGO_TARGET_DIR="$TEMP/s5-event" cargo build --release --locked --target x86_64-unknown-linux-gnu \
  --config 'target.x86_64-unknown-linux-gnu.rustflags=["-C", "linker=rust-lld", "-C", "linker-flavor=ld.lld"]'
#   gegen einen anderen Stand von JFScript (ein Checkout, ein Zweig); danach Cargo.lock zurück (git checkout):
#   --config "patch.'https://github.com/JFLibrary/JFScript'.jfscript.path='C:/Users/jakob/Documents/GitHub/JFScript/script'"

# modeltool, Windows und Linux
python -u build_rs.py app modeltool --target both --release
#   in einem frischen build/release bricht der erste Lauf mit "geom: SIMD intrinsics compiled out of line" ab
#   (rt::fx::sqrt erscheint im Release-rlib von geom als eigene Funktion; vorbestehend auf c1936415); derselbe Befehl
#   noch einmal kopiert die Programme, weil die Prüfung nur frisch gebaute Crates ansieht
#   modeltool nimmt JFScript per Git aus dem Lock von JFLib (9befa89): nach einer Änderung in JFScript erst
#   cargo update -p jfscript (oder ein [patch] auf den Checkout), dann bauen

# messen: die Programme in einen Ordner, dann
python -u tools/script_bench.py --runs 7 --bin ORDNER [--only jfs,vm,event,model] [--json ergebnis.json]
#   --model apps/modeltool/examples/siedlung.jfs ist die Vorgabe; einzeln:
build/release/win/modeltool.exe --bench apps/modeltool/examples/siedlung.jfs --runs 7
"$TEMP/s5-event/release/script_event_bench.exe" --rounds 2000
"$TEMP/s5-jfs/release/scripttest.exe" --bench vm
```

Auf dem ThinkPad (nur über den OpenSSH-Client von Windows, eigener Ordner `~/jf-gpu/s5`, keine Fenster): die
Linux-Programme (`jfs`, `scripttest`, `script_event_bench`, `modeltool`), `siedlung.jfs`, `haus_teile.jfs` und
`tools/script_bench.py` mit `scp.exe` nach `~/jf-gpu/s5/`, dann ein Skript mit `ssh.exe ... 'bash -s' < skript.sh`:

```sh
cd ~/jf-gpu/s5 && chmod +x jfs scripttest script_event_bench modeltool
unset DISPLAY WAYLAND_DISPLAY
uptime; cat /sys/class/power_supply/AC/online
python3 -u script_bench.py --runs 7 --bin . --model ./siedlung.jfs --json ergebnis.json
```

`script_bench.py` schreibt die Last vor und nach den Messungen dazu (unter Linux `loadavg`, Netzteil, Akku,
`platform_profile`).

## Wo die Messungen hingehören

- `modeltool --bench` und `siedlung.jfs` gehören zu `modeltool` und bleiben in JFLib.
- Die Schleifen von G2 (in `tools/script_bench.py`) und `tools/script_event_bench` messen JFScript selbst und
  gehören in dessen Repository, etwa als `scripttest --bench` (die Schleifen neben `vm`, der Handler als
  `--bench event` in `scripthostt.rs` mit dessen Test-Host); bis dahin liegen sie hier, damit sie sich nach den
  parallelen Arbeiten wiederholen lassen. `tools/script_event_bench` ist kein Mitglied des Workspaces von JFLib und
  hängt wie ein fremdes Programm an crates.io und Git; JFLib selbst hängt dadurch nicht an JFScript (G7.4).
- JFNetworker: nichts hier ändert JFScript oder JFNetworker; der Brennstoff zählt wie vorher, und `modeltool`s
  Prüfsumme (die den Brennstoff der Beispiele faltet) ist unverändert `ff9e060c8233c600`.

## Notiz: JFDiagrammer

Vor der Änderung des Plans lief einmal `JFDiagrammer --bench-scripts 1000` (Release-Build von c1936415, Windows,
Ryzen bei 100 % Last durch andere Sitzungen, ein Lauf); auf dem ThinkPad lief nichts. µs je Shape: Zeichnung bauen
7,8; erste Zelle (die Engine rechnet die Zeichnung) 1016; leere Schleife 0,11; `s.id` 0,40; `s.x` 0,97;
`LineWeight` 4,70; `s.x += 1` 10,78; `s.width = 8` 8,24; `User.N` 5,44; Füllformel 50,4; `s.text = "x"` 312; ein
Handler von `selection_changed` mit 10 markierten 28 µs; Rückgängig über 100 Shapes 103 ms. Die Tabelle von S6 in
`apps/JFDiagrammer/SCRIPTS.md` (10 000 Shapes) bleibt die Bezugsmessung; Text und erste Bearbeitung sind Sache der
Formel-Engine. Der Code der Messung dort (`script_check.rs`) ist unverändert.
