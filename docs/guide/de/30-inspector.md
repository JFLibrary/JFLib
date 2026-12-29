# 30. Live-Inspektor

Mit dem Inspektor schaust du in eine laufende App hinein. Du zeigst auf ein Bedienelement, und er sagt dir, was es ist,
welche Id es hat und wo im Quelltext es entstanden ist. In einem Debug-Build änderst du außerdem das Aussehen der App,
während sie läuft. An der App selbst musst du dafür nichts ändern.

| Du möchtest | Lies |
|---|---|
| ihn öffnen | [Den Inspektor öffnen](#den-inspektor-öffnen) |
| wissen, was ein Bedienelement ist und wie es im Test heißt | [Ein Bedienelement ansehen](#ein-bedienelement-ansehen) |
| wissen, warum ein Frame langsam ist oder zu viel zeichnet | [Einen Frame ansehen](#einen-frame-ansehen) |
| andere Farben, Größen, Sprachen oder Styles ausprobieren | [Das Aussehen der laufenden App ändern](#das-aussehen-der-laufenden-app-ändern) |
| von einem Bedienelement zu seiner Codezeile springen | [Quellen](#quellen-wo-die-app-ein-bedienelement-aufruft) |
| eine Änderung am Code sofort sehen | [Hot Reload](#hot-reload-eine-änderung-sofort-sehen) |
| den Inspektor in einem Testskript benutzen | [Skriptbefehle](#skriptbefehle) |

Einige Teile gibt es nur in einem Debug-Build. `cargo` und `build_rs.py` machen einen, solange du nicht `--release`
verlangst. Er wird mit `--cfg jfgui_dev` übersetzt.

| Teil | Debug-Build | `--release`-Build |
|---|---|---|
| Bedienelemente und Frames ansehen | ja | ja |
| Aussehen ändern, Bedienelemente bedienen | ja | nein, der Inspektor liest nur |
| Quellen | ja | nein |
| Hot Reload | ja, unter Windows und Linux | nein |

## Den Inspektor öffnen

Starte deine App mit `--inspect`:

```sh
target/debug/notes --inspect
```

Es öffnet sich ein zweites Fenster, das Werkzeugfenster „Inspektor“. Bewege die Maus über deine App: Das Bedienelement
unter dem Mauszeiger bekommt einen orangefarbenen Rahmen. Mit F12 schließt und öffnest du den Inspektor.

### Alle Wege, ihn zu öffnen

*Scharf* heißt: Der Inspektor ist geschlossen, aber seine Tastenkürzel wirken. Im Standard ist er nicht einmal scharf.

| Weg | Wirkung |
|---|---|
| `--inspect` | öffnet ihn beim Start |
| `jfgui_INSPECT=1` | macht ihn scharf |
| `jfgui_INSPECT=open` | öffnet ihn |
| `ui.inspect_enable(true)` | macht ihn scharf. Mit `false` schließt er sich, und die App bekommt ihre Tasten zurück. |
| `ui.inspect_show(true)` | öffnet ihn und macht ihn scharf. Mit `false` schließt er sich. |
| `ui.inspect_open()` | sagt, ob er offen ist |

### Die Tastenkürzel

Solange der Inspektor scharf ist, öffnen und schließen ihn **Strg+Umschalt+I** und **F12**. Die App bekommt diese Tasten
dann nicht. Du kannst andere wählen:

```rust
ui.inspect_keys(&[VK_F11 | MOD_CTRL << 16]);   // Strg+F11
ui.inspect_keys(&[]);                          // keine Tastenkürzel
```

## Ein Bedienelement ansehen

1. Zeige auf das Bedienelement. Am orangefarbenen Rahmen steht ein Schild mit den wichtigsten Angaben.
2. Drücke im Werkzeugfenster **Auswählen** und klicke auf das Bedienelement. Der Klick wählt es aus und erreicht die App
   nicht. Esc bricht ab.
3. Das ausgewählte Bedienelement hat einen blauen Rahmen. Der Tab **Widgets** zeigt seine Eigenschaften.
4. Mit **Kopieren** kopierst du seinen Skript-Selektor für einen Test.

### Das Schild am Mauszeiger

| Teil | Beispiel |
|---|---|
| Art | `button` |
| Id | `#100`. Eine gehashte Id steht hexadezimal da, mit ihrem Namen aus `ui.id("...")`, wenn der Frame ihn benutzt hat. |
| Beschriftung | `"Save"` |
| Größe | in DIP, geräteunabhängigen Pixeln |
| Zustände | die gesetzten Zustände |

### Der Tab „Widgets“

Der Tab zeigt den Baum des aktuellen Frames. Darin stehen die Einträge aller Fenster der App, jeweils in den
Layout-Boxen, in denen sie entstanden sind. Boxen ohne Bedienelemente fehlen. Zweige lassen sich zuklappen, und eine
gewählte Zeile wird in der App hervorgehoben.

Unter dem Baum stehen die Eigenschaften des ausgewählten Bedienelements:

| Eigenschaft | Bedeutung |
|---|---|
| Art | etwa `button` |
| Kennung | die Nummer und der Name |
| Beschriftung | der Text |
| Rechteck | Position und Größe, in DIP und in Pixeln |
| Wert | der Wert, der kleinste und der größte |
| Zustand | fokussiert, angehakt und so weiter |
| Ebene | Grundebene, Dialog, Popup oder Tooltip |
| Fenster | das Fenster, in dem es liegt |
| Selektor | wie ein Skript es nennt |

### Der Skript-Selektor

Den Selektor schreibst du als Ziel in einen [Skriptbefehl](12-testing.md). Der Inspektor nimmt die erste Form,
die passt:

| Form | Wann |
|---|---|
| `kind:"Label"` | das benennt nur dieses eine Bedienelement |
| `#id` | die Beschriftung reicht nicht |
| `X,Y` | das Bedienelement hat keine Id. Das ist seine Mitte. |

**Kopieren** oder Strg+C im Inspektor kopiert ihn.

### Optionen der Überlagerung

| Option | Auf Englisch | Was sie zeigt |
|---|---|---|
| **Umrisse** | Outlines | jede Layout-Box |
| **Tab-Reihenfolge** | Tab order | eine Nummer an jeder Tab-Station, in der Reihenfolge, in der Tab sie besucht |
| **Neu gezeichnet** | Repaints | die Rechtecke, die jeder Frame neu gezeichnet hat, langsam ausblendend |

> **Tipp:** Schalte **Neu gezeichnet** ein und benutze deine App. Ein Bedienelement, das zu oft neu zeichnet, fällt
> sofort auf.

### Ein Bedienelement fehlt im Baum

Ein Bedienelement erscheint, wenn es sich mit `ui.sem` einträgt. Alle Bedienelemente der Bibliothek tun das. Eines, das
du aus `hit_rect` und Zeichenaufrufen selbst baust, muss es selbst tun. Rufe die Funktion nach `behave` auf:

```rust
ui.sem(K_BUTTON, ID_MINE, Some("Label"), 0);   // Art, Id, Beschriftung, Wert
```

Der Widget-Dump, Skripte, Screenreader und der Inspektor benutzen dieselben Einträge. Mehr dazu in
[Kapitel 19](19-accessibility.md).

## Einen Frame ansehen

Der Tab **Bildaufbau** zeigt, was der letzte Frame gekostet hat:

| Wert | Bedeutung |
|---|---|
| Durchgänge | wie oft der Code der App für diesen Frame lief |
| Aufbau | die Zeit von `App::frame` |
| Zeichnen | die Zeit des Zeichnens |
| Neu gezeichnete Fläche | wie viel des Fensters neu gezeichnet wurde |
| Zeichenbefehle | ihre Anzahl und die Bytes der Befehlslisten |
| Widgets | ihre Anzahl |
| Glyphen-Cache | wie voll er ist |

Der Tab **Farben** listet jede Farbe des Themes mit ihrem Namen auf, dem *Token*.

## Das Aussehen der laufenden App ändern

Farben, Größen, Schrift, Style und Sprache kannst du ausprobieren, während die App läuft. Dafür brauchst du einen
Debug-Build. Die App muss keine Funktion dafür aufrufen und ihren Zustand nicht besonders aufbauen. Der Code steht in
[`ui/inspect_edit.rs`](../../../lib/ui/inspect_edit.rs).

Die Werte der App selbst schreibt der Inspektor nie, etwa die eines Schiebereglers, Kontrollkästchens oder Textfelds. Er
schickt stattdessen [Eingaben](#das-ausgewählte-bedienelement-bedienen).

### Eine Farbe ändern

1. Öffne den Tab **Farben** und wähle ein Token in der Liste.
2. Tippe eine Farbe als `#RRGGBB` oder `#AARRGGBB` in sein Feld und drücke Enter. Oder öffne den Farbwähler daneben.

Die Änderung gilt für den aktuellen Modus: hell, dunkel oder hoher Kontrast. Die Zeile `T_ACCENT` setzt den Akzent, aus
dem der Style seine übrigen Akzentfarben ableitet.

### Größen, Schrift, Style und Sprache ändern

Alles Weitere steht im Tab **Darstellung**:

| Einstellung | Hinweise |
|---|---|
| Stil | die Styles, die die App einbindet, siehe [Kapitel 34](34-app-themes.md) |
| Modus | hell, dunkel oder hoher Kontrast |
| Akzent | die Akzentfarbe |
| Sprache | die Spalten des App-Katalogs, sonst Deutsch und Englisch. Die Texte der Bibliothek wechseln sofort, die des Inspektors auch. |
| Skalierung | die Anzeigeskalierung des Hauptfensters. Das Fenster behält seine Größe in Pixeln, wie beim Zoom eines Browsers. |
| Textskalierung | die Größe aller Texte |
| Eckenradius, Abstände, Steuerelementhöhe | die Maße des Themes |
| Schriftfamilie | eine Schriftdatei oder eine installierte Familie |
| Textgrößen | eine für jeden Textstil |

### Rückgängig machen und zurücksetzen

Jeder geänderte Wert ist markiert. Sein Name hat die Akzentfarbe, und in der Liste steht „geändert“.

| Um | Tu das |
|---|---|
| einen Wert zurückzunehmen | drücke die Schaltfläche zum Zurücksetzen daneben |
| alle Änderungen zu sehen | lies die Liste **Änderungen** mit altem und neuem Wert |
| alles zurückzunehmen | **Alles zurücksetzen** |
| rückgängig zu machen oder zu wiederholen | die Schaltflächen in der Leiste oder Strg+Z und Strg+Y im Werkzeugfenster |

Einmal an einem Regler oder im Farbwähler ziehen ist ein Schritt (`History` mit Schritten vom Typ `Snapshot`). Die
Änderungen gelten, bis die App endet, auch wenn du den Inspektor schließt.

### Die Änderungen behalten

| Schaltfläche | Was sie tut |
|---|---|
| **Als Theme speichern** | schreibt das aktuelle App-Theme mit deinen Änderungen in eine Theme-Datei |
| **Liste kopieren** | kopiert eine Liste mit dem Titel „Das hast du geändert“ |

Der Standard für die Theme-Datei ist `config://themes/inspector.theme`. Eine Schriftdatei wird relativ zur Theme-Datei
eingetragen.

Die Liste enthält die geänderten Schlüssel des Themes als Zeilen einer Theme-Datei. Der Rest, also Style, Modus, Sprache
und Skalierungen, steht als Codezeilen in Kommentaren. Du kannst die ganze Liste deshalb als Theme-Datei verwenden.

Layout und Texte änderst du im Code. Dabei hilft [Hot Reload](#hot-reload-eine-änderung-sofort-sehen).

### Das ausgewählte Bedienelement bedienen

**Bedienen** im Tab **Widgets**, unter den Eigenschaften, schickt dem ausgewählten Bedienelement Eingaben, wie ein Skript
es tut. Die passende Skriptzeile wird angezeigt.

| Aktion | Was passiert |
|---|---|
| Klicken | ein Klick auf das Bedienelement |
| Ziehen | ein Ziehen um dx und dy von seiner Mitte aus |
| Wert | setzt einen Schieberegler so, wie ein Screenreader es tut. Er nimmt den Wert als Eingabe an. |
| Tippen | tippt einen Text in ein Textfeld: ein Klick, Strg+A, der Text |
| Befehl | führt einen Befehl der App aus, wie `cmd ID` |

## Quellen: wo die App ein Bedienelement aufruft

Wähle ein Bedienelement aus, und der Tab **Widgets** zeigt unter dem Selektor seine **Quelle**: die Datei und die Zeile,
in der die App es gebaut hat, zum Beispiel `apps/gallery/sec_edit.rs:66`. Das geht auch bei Layout-Boxen. Du brauchst
einen Debug-Build und musst an der App nichts ändern. Der Code steht in [`ui/inspect_src.rs`](../../../lib/ui/inspect_src.rs).

| Schaltfläche | Was sie tut |
|---|---|
| **Quelle kopieren** | kopiert die Datei und die Zeile |
| **Im Editor öffnen** | öffnet die Datei an dieser Zeile |

### Welche Zeile du siehst

| Bedienelement | Angezeigte Zeile |
|---|---|
| Bedienelement der Bibliothek | der Aufruf in deiner App |
| zusammengesetztes Bedienelement | der Aufruf in deiner App, nicht der innere der Bibliothek. Beispiele: ein Zahlenfeld mit seinem Textfeld, ein Auswahlfeld, die Zeilen einer Menüleiste oder Liste, die Schaltflächen von `dialog_buttons`. |
| Bedienelement, das du aus Zeichenaufrufen und `ui.sem` baust | die Zeile mit `ui.sem` |
| Bedienelement ohne Aufruf der App darum herum | der Aufruf in der Bibliothek. Beispiele: die eigenen Bedienelemente des Fensters, das Fenster des Inspektors. |

### Den Editor wählen

Benutzt wird der erste Editor, der gesetzt ist oder gefunden wird:

| Reihenfolge | Woher | Wie er angegeben ist |
|---|---|---|
| 1 | `jfgui_EDITOR` | eine Befehlszeile mit Platzhaltern |
| 2 | `VISUAL` | der Name eines Programms |
| 3 | `EDITOR` | der Name eines Programms |
| 4 | CLion, falls installiert | wird von selbst gefunden |
| 5 | VS Code, falls installiert | wird von selbst gefunden |

**`jfgui_EDITOR`** darf diese Platzhalter enthalten:

| Platzhalter | Bedeutung |
|---|---|
| `{file}` | die Datei. Fehlt er, wird die Datei hinten angehängt. |
| `{line}` | die Zeile |
| `{col}` | die Spalte |

Wörter mit Leerzeichen kommen in `"..."` oder `'...'`. Zwei Beispiele für einen Wert:

```text
code -g {file}:{line}
"C:\Program Files\...\clion64.exe" --line {line} {file}
```

**`VISUAL` und `EDITOR`** enthalten nur ein Programm. JFLib weiß, wie diese Editoren die Zeile annehmen:

| Editor | Argumente |
|---|---|
| `code`, `codium` | `-g FILE:LINE` |
| IDEs von JetBrains | `--line N FILE` |
| `vi`, `vim`, `nano`, `emacs`, `gedit` | `+N FILE` |
| `kate` | `-l N FILE` |
| `subl` | `FILE:LINE` |
| `notepad++` | `-nN FILE` |

**Wo nach CLion und VS Code gesucht wird:**

| Editor | Windows | Linux |
|---|---|---|
| CLion | `clion64.exe` im PATH, `%LOCALAPPDATA%\Programs\CLion` der Toolbox, `%ProgramFiles%\JetBrains\CLion *` | `clion` oder `clion.sh` im PATH, das Skript der Toolbox, das Snap |
| VS Code | `code.cmd` im PATH mit der `Code.exe` neben seinem `bin`, die Installationsordner | `code` im PATH |

Unter macOS wird nach beiden im PATH und in `/Applications` gesucht, nach CLion auch über das Skript der Toolbox.

Der Editor startet eigenständig (`plat::process::launch`). Er hat keine Pipes zur App und bleibt offen, wenn die App endet
oder Hot Reload sie neu startet.

### Wo nach der Datei gesucht wird

Der Editor bekommt einen absoluten Pfad. Es zählt der erste Ordner, der bekannt ist:

1. der Ordner in `jfgui_SRC`,
2. der Ordner, in dem der Ordner `build` des Programms liegt,
3. der Arbeitsordner.

### Die App braucht vielleicht eine Berechtigung

Den Editor zu starten heißt, dass die App ein Programm startet. Deshalb entscheidet das Manifest `PERMISSIONS` der App, wie
bei `Command::spawn`:

| Manifest | Was passiert |
|---|---|
| kein `PERMISSIONS` | der Editor startet |
| eine `process`-Regel, die den Editor nennt | der Editor startet |
| eine Zeile `ask process` | die App fragt. Öffne die Quelle nach der Antwort noch einmal. |
| keine dieser Regeln | abgelehnt. Der Inspektor nennt das Programm unter der Quelle: „Die App darf … nicht starten (PERMISSIONS: process)“. Die Quelle lässt sich weiterhin kopieren. |

Um Quellen aus einer App mit Manifest zu öffnen, hast du zwei Möglichkeiten:

* Setze `jfgui_EDITOR` auf einen Programmnamen und nimm diesen Namen ins Manifest auf: `process code` oder
  `ask process code`.
* Nimm den Pfad auf, den die Ablehnung nennt.

Die Ablehnung ist Absicht. Der Inspektor läuft im Prozess der App mit den Rechten der App. Eine Ausnahme für Debug-Builds
wäre eine Ausnahme in jedem Entwicklungslauf jeder App.

## Hot Reload: eine Änderung sofort sehen

Mit Hot Reload speicherst du eine Datei, und die laufende App kommt mit der Änderung zurück. Sie steht an derselben Stelle
wie vorher: dieselbe Seite, dieselben Texte, dieselbe Auswahl. Die Bedienelemente bleiben übersetztes Rust, und dein
Zustand braucht keinen besonderen Aufbau.

Im Ordner deiner eigenen App:

```sh
cargo jflib watch                       # Strg+C beendet watch und die App
cargo jflib watch -p notes -- --size 800x600
```

1. `watch` baut die App und startet sie.
2. Du änderst etwas im Code und speicherst.
3. `watch` baut neu. Das ist ein inkrementeller Debug-Build.
4. Die App endet, startet wieder und spielt ab, was du bisher getan hast.

### Starten

```syntax
cargo jflib watch [-p PKG] [-- ARGS]
python build_rs.py watch NAME [--target win|linux] [-- ARGS]
```

Die erste Zeile ist für eine eigene App, die zweite für eine App aus dem JFLib-Repository.

| Argument | Bedeutung |
|---|---|
| `-p PKG` | das Paket, wenn das Projekt mehrere hat |
| `NAME` | die App in `apps/` |
| `--target` | `win` oder `linux`. `cargo jflib watch` baut immer für den Rechner, auf dem es läuft, wie `cargo run`. |
| `ARGS` | Argumente für die App, bei jedem Start |

| Befehl | Was er beobachtet |
|---|---|
| `cargo jflib watch` | jede Datei der eigenen Pakete des Projekts |
| `build_rs.py watch` | die Quellen der App, ihre Assets und Build-Dateien und die Quellen jeder Bibliothek und jedes Styles, die sie einbindet |

Für `--release`-Builds gibt es kein Hot Reload.

### Wenn der Build fehlschlägt

Die alte Fassung läuft weiter. Der Fehler erscheint in der Konsole und oben im Inspektor, der sich dafür öffnet („Bau
fehlgeschlagen“).

### Was zurückkommt

Der Zustand der App wird nicht gespeichert. Stattdessen zeichnet die App deine Eingaben auf und spielt sie nach dem
Neustart ab. So baut der neue Code den Zustand aus denselben Eingaben auf.

| Was | Wie |
|---|---|
| Zustand der App | durch das Abspielen |
| Position und Größe des Fensters | `window.ini` im Sitzungsordner, über `jfgui_STATE` |
| Werkzeugfenster | gehen wieder auf, wenn das Abspielen sie öffnet |
| Style und Textskalierung | `carry.ini` |
| der Inspektor: offen oder nicht, Tab, Optionen, Auswahl | `carry.ini`. Die Auswahl wird über ihren Skript-Selektor behalten. |

Bis auf den Zustand bleibt das alles auch erhalten, wenn die App neu beginnen muss.

### Wann die App neu beginnt

Manchmal passen die aufgezeichneten Eingaben nicht zum neuen Code. Dann startet die App, ohne sie abzuspielen.

| Grund | Was passiert |
|---|---|
| ein Ereignis erreicht ein anderes Bedienelement | Das Abspielen hört auf. `watch` legt die Aufzeichnung beiseite und startet die App noch einmal. |
| eine Eingabe, die sich nicht wiederholen lässt | Die Aufzeichnung wird markiert, und der nächste Start beginnt neu. |
| du hast die App selbst geschlossen | Sie beginnt nach der nächsten Änderung neu. |
| du startest `watch` noch einmal | Eine neue Sitzung beginnt. |

**Ein Ereignis erreicht ein anderes Bedienelement**, wenn deine Änderung Bedienelemente verschoben hat. Das kann ein
Drücken, ein Mausrad, ein Loslassen, eine Taste oder ein Text sein. Der Start meldet zum Beispiel
`diverged: a press reached #40 instead of #20` und endet mit dem Exit-Code 3.

**Nicht wiederholen lassen sich:**

* ein Ablegen oder Ziehen aus einem anderen Programm,
* der Dateidialog des Systems,
* ein Ziehen aus der App hinaus,
* ein Inhalt der Zwischenablage über 1 MiB.

### Was das Abspielen nicht kennt

Solche Teile des Zustands können nach einem Neustart anders sein:

* Dateien, die die App gelesen oder geschrieben hat,
* das Netzwerk,
* der zeitliche Ablauf von Hintergrundaufgaben,
* Aktionen eines KI-Agenten,
* die echte Uhr.

### Wie es innen funktioniert

Ein Debug-Build von `ui` (`lib/ui/hotreload.rs`), der mit `jfgui_HOTRELOAD=DIR` gestartet wurde, zeichnet auf:

* jedes Ereignis, das die App erreicht, mit seiner Zeit: Zeiger, Mausrad, Tasten, Text, Texte der Eingabemethode, die
  Schließen-Schaltfläche eines Fensters. Das sind die Felder, die `--log-events` ausgibt.
* Größe und dpi des Hauptfensters,
* ob die App die Tastatur hat (`UIC_ACTIVE`),
* was die App aus der Zwischenablage gelesen hat.

Der nächste Start spielt die Aufzeichnung ab, bevor er das erste Mal wartet. Die Uhr springt von Eintrag zu Eintrag. Timer
feuern zu ihrer Zeit, und Animationen springen. Jeder Stapel von Ereignissen geht durch die normale Verarbeitung.

Jedes Ereignis muss dieselbe Id eines Bedienelements erreichen wie bei der Aufzeichnung. Bei einem Zeigerereignis ist das
das Bedienelement unter dem Zeiger oder das gedrückte, bei einer Taste das fokussierte. Zwischenablage, Dateidialoge, Töne
und URLs des Systems lässt das Abspielen in Ruhe, ebenso das Ziehen zu anderen Programmen.

Ohne `jfgui_HOTRELOAD` prüfen die Einsprungstellen ein Flag, und nichts wird aufgezeichnet oder gelesen. In
`--release`-Builds, im Browser und unter Android ist das Flag fest falsch, und der Compiler entfernt sie.

### Der Sitzungsordner

Die Sitzung liegt in `target/jflib-watch/NAME`, im JFLib-Repository in `build/<target>/hot/NAME/`.

| Datei | Inhalt |
|---|---|
| `events.log` | die aufgezeichneten Eingaben |
| `carry.ini` | Style, Textskalierung, Inspektor |
| `window.ini` | Position und Größe der Fenster |
| `replay.txt` | der Bericht des Starts |
| `build.txt` | der Fehler des letzten Builds |
| `ctl` | die Bitte von `watch`, dass die App endet |

Das Programm läuft als Kopie mit dem Namen `NAME.hot[.exe]`, im Repository `build/<target>/NAME.hot[.exe]`. So kann der
nächste Build die echte Datei schreiben.

Bittet `watch` die App zu enden, endet sie wie mit `--auto-close` und schreibt ihre Position, die Aufzeichnung und den
übernommenen Zustand. Eine App, die nicht innerhalb von 5 s endet, wird abgebrochen.

## Skriptbefehle

Auch ein [Testskript](12-testing.md) kann den Inspektor benutzen, ohne Fenster. Alle Befehle beginnen mit
`inspect`, und `TARGET` nennt ein Bedienelement über Beschriftung oder Id. Eine Position geht hier nicht.

```uis
# aus apps/gallery/tests/inspect.uis
inspect snap                         # merken, wie das Hauptfenster aussieht
inspect arm
key f12                              # das Tastenkürzel öffnet ihn
inspect expect open
move "Standard"
inspect expect hover button:"Standard"
inspect pick
click "Standard"                     # wählt aus; die App sieht den Klick nicht
inspect expect selected button:"Standard"
inspect expect selector "button:\"Standard\""
click button:"Kopieren"
inspect expect copied "button:\"Standard\""
key f12                              # wieder geschlossen
inspect expect same                  # zeichnet Byte für Byte wie beim snap
inspect expect idle                  # und hat seit dem Schließen nichts getan
```

Das Fenster des Inspektors hat die Id 2147422208. Damit gehen auch die Fensterbefehle, zum Beispiel
`expect window 2147422208 open` oder `shot F window 2147422208`.

### Öffnen, auswählen und kopieren

```syntax
inspect on|off|toggle|arm|disarm
inspect pick
inspect select TARGET|none
inspect tab widgets|frame|colors|look
inspect option outlines|order|dirty on|off
inspect copy
inspect snap
```

| Befehl | Was er tut |
|---|---|
| `on` | öffnet den Inspektor |
| `off` | schließt ihn |
| `toggle` | öffnet oder schließt ihn |
| `arm` | schaltet seine Tastenkürzel ein |
| `disarm` | schließt ihn und schaltet seine Tastenkürzel aus |
| `pick` | der nächste Klick in die App wählt ein Bedienelement aus |
| `select` | wählt dieses Bedienelement aus oder keines |
| `tab` | zeigt einen Tab: Widgets, Bildaufbau, Farben oder Darstellung (`look`, Debug-Builds) |
| `option` | schaltet Umrisse, Tab-Reihenfolge oder die neu gezeichneten Rechtecke (`dirty`) |
| `copy` | kopiert den Selektor, wie die Schaltfläche **Kopieren** |
| `snap` | merkt sich das Bild des Hauptfensters für `inspect expect same` |

### Den Inspektor prüfen

Jede dieser Prüfungen steht nach `inspect expect`:

| Prüfung | Sie gilt, wenn |
|---|---|
| `open`, `closed` | der Inspektor offen oder geschlossen ist |
| `pick on`, `pick off` | er auf einen Klick in die App wartet oder nicht |
| `flash on`, `flash off` | gerade neu gezeichnete Rechtecke zu sehen sind oder nicht |
| `selected TARGET`, `selected none` | dieses Bedienelement ausgewählt ist oder keines |
| `hover TARGET`, `hover none` | dieses Bedienelement unter dem Mauszeiger liegt oder keines |
| `selector "TEXT"` | das der Selektor des ausgewählten Bedienelements ist |
| `copied "TEXT"` | die Zwischenablage diesen Text enthält |
| `idle` | der Inspektor seit dem Schließen oder der letzten Prüfung dieser Art nichts getan hat |
| `same` | das Hauptfenster Byte für Byte so aussieht wie bei `inspect snap` |
| `excluded` | der Baum keinen Eintrag aus dem Fenster des Inspektors enthält |

### Das Aussehen per Skript ändern

Diese Befehle brauchen einen Debug-Build und einen offenen Inspektor.

```syntax
inspect set KEY VALUE
inspect reset [KEY]
inspect undo|redo
inspect save PATH
inspect list
```

| Befehl | Was er tut |
|---|---|
| `set` | ändert einen Wert |
| `reset` | nimmt diesen Wert zurück, ohne `KEY` alle |
| `undo`, `redo` | ein Schritt zurück oder vor |
| `save` | schreibt das aktuelle App-Theme in eine Theme-Datei |
| `list` | kopiert die Liste „Das hast du geändert“ in die Zwischenablage |

| `KEY` | `VALUE` | Beispiel |
|---|---|---|
| `token NAME` | `#RRGGBB` oder `#AARRGGBB`, eine Farbe des aktuellen Modus | `inspect set token bg #E0F0E0` |
| `accent` | `#RRGGBB` | `inspect set accent #6B4FBB` |
| `radius` | DIP, Prozent mit `%` oder `none` für den Wert des Styles | `inspect set radius 8`, `inspect set radius 150%` |
| `spacing` | Prozent | `inspect set spacing 110` |
| `height` | die Höhe der Bedienelemente in DIP | `inspect set height 36` |
| `size STYLE` | die Größe eines Textstils in DIP, 4 bis 200 | `inspect set size body 15` |
| `font` | eine Schriftdatei, eine installierte Familie oder `none` | `inspect set font none` |
| `mode` | `light`, `dark` oder `contrast` | `inspect set mode dark` |
| `style` | ein Style, den die App einbindet | `inspect set style kde` |
| `lang` | ein Sprachcode | `inspect set lang en` |
| `scale` | die Anzeigeskalierung des Hauptfensters in Prozent | `inspect set scale 150` |
| `textscale` | die Textskalierung in Prozent, 50 bis 300 | `inspect set textscale 130` |

Die Textstile sind `caption`, `body`, `body_strong`, `subtitle`, `title`, `title_large` und `display`.

### Das ausgewählte Bedienelement per Skript bedienen

```syntax
inspect do click
inspect do drag DX DY
inspect do value N
inspect do type "TEXT"
inspect do cmd ID [ARG]
```

| Befehl | Was er tut |
|---|---|
| `click` | klickt auf das ausgewählte Bedienelement |
| `drag` | zieht von seiner Mitte um DX und DY, in DIP |
| `value` | setzt den Wert eines Schiebereglers |
| `type` | tippt den Text in ein Textfeld |
| `cmd` | führt einen Befehl der App aus. Dafür muss nichts ausgewählt sein. |

### Die Änderungen prüfen

Jede dieser Prüfungen steht nach `inspect expect`:

| Prüfung | Sie gilt, wenn |
|---|---|
| `changes N` | N Werte geändert sind |
| `value KEY "TEXT"` | der Wert im Werkzeugfenster genau so angezeigt wird |
| `list "TEXT"` | die Liste der Änderungen diesen Text enthält |
| `undo on`, `undo off` | es einen Schritt zum Rückgängigmachen gibt oder nicht |
| `redo on`, `redo off` | es einen Schritt zum Wiederholen gibt oder nicht |
| `message "TEXT"`, `message none` | die letzte Meldung diesen Text enthält oder es keine gibt |

```uis
# aus apps/gallery/tests/inspect_edit.uis
inspect on
inspect set token bg #E0F0E0           # die aktuellen Farben (hell)
expect token bg #E0F0E0
inspect set radius 8                   # DIP oder 150%
inspect expect changes 2
inspect expect value radius "8 DIP"
inspect undo                           # der Radius wieder wie vorher
inspect save build/insp/edit.theme     # das App-Theme mit den Änderungen
inspect list                           # "Das hast du geändert" in die Zwischenablage
inspect reset                          # alle Änderungen zurück
inspect select #140
inspect do value 75                    # der Wert eines Schiebereglers; auch click, drag DX DY, type "s", cmd ID
```

### Quellen in einem Skript

Ein Skript startet nie den eigenen Editor des Benutzers. Es nimmt nur einen, den das Skript selbst gesetzt hat. Nur in
Debug-Builds.

```syntax
inspect editor "COMMAND"
inspect editor none
inspect open [dry]
```

| Befehl | Was er tut |
|---|---|
| `editor "COMMAND"` | der Editor dieses Laufs. Setzt `jfgui_EDITOR`. |
| `editor none` | kein Editor |
| `open` | öffnet die Quelle des ausgewählten Bedienelements, wie **Im Editor öffnen** |
| `open dry` | baut die Befehlszeile und prüft die Berechtigung, startet aber nichts |

Jede dieser Prüfungen steht nach `inspect expect`:

| Prüfung | Sie gilt, wenn |
|---|---|
| `source "PREFIX"`, `source none` | die Quelle des ausgewählten Bedienelements mit diesem Text beginnt oder es keine hat |
| `sources "PREFIX"` | die Quelle jedes Eintrags in den Fenstern der App mit diesem Text beginnt |
| `opened "TEXT"`, `opened none` | die Befehlszeile des letzten Öffnens diesen Text enthält oder nichts geöffnet wurde. Die Prüfung verbraucht sie, die nächste fängt bei null an. |
| `note "TEXT"`, `note none` | der Hinweis unter der Quelle diesen Text enthält oder es keinen gibt |

`sources` findet Aufrufe der Bibliothek, die nicht markiert wurden: Sie zeigen eine Zeile aus `lib/ui`, und die Prüfung
schlägt fehl.

```uis
# aus apps/gallery/tests/inspect_source.uis
inspect on
inspect select #702                           # ein Zahlenfeld: der Aufruf von number_box in der App
inspect expect source "apps/gallery/sec_edit.rs:"
click button:"Quelle kopieren"                # "apps/gallery/sec_edit.rs:71" in die Zwischenablage
inspect editor "stub-editor --line {line} {file}"
inspect open dry                              # gebaut und geprüft, nichts gestartet
inspect expect opened "stub-editor --line "
inspect editor "whoami"                       # ein echter Start eines harmlosen Programms
inspect open
```

## Einzelheiten

### Was der Inspektor kostet

Geschlossen kostet er nichts. Die Laufzeit prüft ein Flag, und nichts wird aufgezeichnet oder gezeichnet. Die Frames sind
Byte für Byte die einer App ohne ihn, was `inspect expect same` und `idle` prüfen. Er ist ein Teil von `ui`
(`lib/ui/inspect.rs`).

### Die Überlagerung und deine App

Die Überlagerung erscheint in jedem Fenster der App. Sie wird nach den Befehlen der App und außerhalb ihrer Listen in den
Framebuffer gezeichnet. So bleiben die Dirty Regions der App, also die Teile, die sie neu zeichnet, ihre eigenen.
`--verify-dirty` prüft auch die Überlagerung.

### Das Werkzeugfenster

* Es nimmt sich nie von selbst die Tastatur. F6 und Strg+F6 erreichen es wie jedes Werkzeugfenster.
* Sein Esc, seine Schließen-Schaltfläche und was darauf abgelegt wird, erreichen die App nie.
* Es erscheint nie im Baum, in der Überlagerung oder beim Auswählen.
* Es belegt einen der acht Fensterplätze (`WIN_MAX`).
* Es behält das Aussehen des Styles. Ein App-Theme und eine Textskalierung, die du änderst, erreichen es nicht, es bleibt
  also benutzbar. Style, Modus und Sprache wirken auch dort.

### Wie eine Änderung am Aussehen angewendet wird

| Änderung | Geht über |
|---|---|
| Farben, Akzent, Maße, Schrift, Textgrößen | das App-Theme: `ui.set_theme` über dem eigenen Theme der App oder über keinem |
| Modus | `theme_set`, `set_contrast` |
| Style | `set_style` |
| Sprache | `i18n::set_language_code` |
| Textskalierung | `set_text_scale` |

### Wie die Quelle aufgezeichnet wird

Jeder öffentliche Aufruf der Bibliothek, der ein Bedienelement oder einen Behälter baut, ist mit
`#[cfg_attr(jfgui_dev, track_caller)]` markiert. Beispiele sind `ui.button`, `ui.textbox`, `ui.list_item`,
`ui.box_begin` und `ui.sem`.

Die erste Anweisung eines solchen Aufrufs öffnet einen Bereich (Scope). Solange der Inspektor offen ist, merkt er sich die
aufrufende Zeile aus `core::panic::Location::caller()`. Ein Aufruf aus der Bibliothek selbst behält den Aufruf der App, der
ihn umgibt.

Ist der Inspektor geschlossen, prüft jeder Scope ein Flag, und nichts wird gespeichert. Ein `--release`-Build hat kein
`#[track_caller]` und leere Scopes (`ui/inspect_src_off.rs`). Sein Code ist also derselbe wie ohne diese Funktion.

Der Pfad ist der, den rustc bekommen hat. `build_rs.py` macht ihn relativ zum Repository (`--remap-path-prefix`).

## Tests der Bibliothek selbst

| Test | Was er prüft |
|---|---|
| `apps/gallery/tests/inspect.uis` | den Inspektor: Tastenkürzel, Überlagerung, Baum, Auswählen, Selektor |
| `apps/gallery/tests/inspect_edit.uis` | das Ändern des Aussehens, das Bedienen von Bedienelementen |
| `apps/gallery/tests/inspect_edit_rtl.uis` | dasselbe in gespiegelten Fenstern bei 150 % |
| `apps/themedemo/tests/inspect_edit.uis` | die eingebundenen Styles, Änderungen über einem App-Theme |
| `apps/gallery/tests/inspect_source.uis` | Quellen: Arten von Bedienelementen, zusammengesetzte, ein Menü, ein Dialog, ein Werkzeugfenster, Kopieren, die Befehlszeile des Editors, ein fehlendes und ein echtes Programm. Geschlossen speichert er nichts. |
| `apps/audiotest/tests/inspect_perm.uis` | ein Manifest ohne `process`: der Editor wird abgelehnt |
| `apps/plattest/tests/launch.uis` | `plat::process::launch`: die Wörter kommen an wie angegeben |
| `tools/tests/test_hotreload.py` | Hot Reload |

```sh
python tools/tests/test_hotreload.py [--quick] [--target win|linux]
```

Die Testsuite führt nur den ersten Teil dieses Tests aus, den Beobachter mit einem Ersatzprogramm. Der Rest baut eine
vorläufige App und lässt sie ohne Fenster aufzeichnen, abspielen, abweichen und scheitern, unter Windows und Linux. Die
Fensterschleife läuft auf einem eigenen Windows-Desktop, nie auf dem Bildschirm des Benutzers.
