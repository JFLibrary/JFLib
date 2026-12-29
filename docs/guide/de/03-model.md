# 3. Das Modell: Immediate Mode

In JFLib legst du keine Bedienelemente an, die du dann aufbewahrst. Deine App beschreibt ihre ganze Oberfläche für
jeden Frame neu, und jeder Aufruf eines Bedienelements meldet sofort, was damit passiert ist. Das nennt man
Immediate Mode. Dieses Kapitel erklärt, wie `frame` und `command` zusammenspielen, welche Nachrichten die Bibliothek
schickt und wie Bedienelemente zu ihren Ids kommen.

| Du möchtest | Lies |
|---|---|
| auf einen Klick oder einen geänderten Wert reagieren | [Die Oberfläche in `frame` beschreiben](#die-oberfläche-in-frame-beschreiben) |
| nach einem Klick eine Datei laden oder einen Dialog öffnen | [Die Arbeit in `command` erledigen](#die-arbeit-in-command-erledigen) |
| vor dem Ende speichern oder auf einen Timer reagieren | [Auf Nachrichten der Bibliothek reagieren](#auf-nachrichten-der-bibliothek-reagieren) |
| den Zeilen einer Liste ihre Ids geben | [Bedienelementen ihre Ids geben](#bedienelementen-ihre-ids-geben) |

## Die Oberfläche in `frame` beschreiben

```rust
fn frame(&mut self, ui: &mut Ui) {
    ui.checkbox(ID_FLAG, "Label", &mut self.flag);
    if ui.button(ID_OK, "OK") & EV_ACT != 0 {
        ui.cmd_run(CMD_SAVE, 0);
    }
}
```

1. Die Bibliothek ruft `App::frame` für jeden Durchlauf (englisch pass) auf. In einem Durchlauf beschreibst du die
   Oberfläche einmal ganz.
2. `checkbox` zeichnet das Kontrollkästchen und ändert `self.flag` selbst, über das `&mut`.
3. `button` gibt zurück, was mit der Schaltfläche passiert ist. `EV_ACT` heißt: Sie wurde angeklickt.

Zwischen zwei Frames bleibt nur zweierlei erhalten. Das eine sind deine eigenen Daten. Das andere ist ein kleiner
Zustand je Id in der Bibliothek: Animationen, Bildlaufpositionen, gemessene Größen.

Nach einer Aktion baut die Bibliothek den Frame noch einmal, damit alles den neuen Zustand zeigt. Halte `frame` frei
von Nebenwirkungen, abgesehen von der Reaktion auf `EV_*`-Flags.

> **Hinweis:** Wahrheitswerte der API sind `i32`, wie in der Assembler-Version: 0 oder 1. Kontrollkästchen kennen
> außerdem 2 für „unbestimmt“.

### Was ein Bedienelement zurückgibt

Jedes Bedienelement gibt `EV_*`-Flags zurück. Prüfe sie mit `&`:

| Flag | Bedeutung |
|---|---|
| `EV_ACT` | angeklickt, geändert oder ausgewählt |
| `EV_COMMIT` | ein Wert steht fest: Ziehen beendet, Enter gedrückt oder Fokus verloren |
| `EV_HOVER` | der Mauszeiger ist über dem Bedienelement |
| `EV_HELD` | gedrückt und noch gehalten |
| `EV_FOCUS` | hat den Tastaturfokus |
| `EV_DOUBLE` | Doppelklick |
| `EV_RCLICK` | Rechtsklick |
| `EV_OPEN` | ein Popup oder eine Auswahlliste ist aufgegangen |
| `EV_DRAG` | wird gerade gezogen |

## Die Arbeit in `command` erledigen

Dateizugriffe, das Öffnen eines Dialogs oder eine große Änderung gehören nicht in `frame`. Reihe dort mit
`ui.cmd_run(cmd, arg)` einen Befehl ein. Er kommt zwischen zwei Frames bei `App::command` an:

```rust
fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
    match id {
        CMD_SAVE => {
            self.save();
            true
        }
        _ => false,
    }
}
```

Gib `true` zurück, wenn du den Befehl bearbeitet hast. Befehle kommen in der Reihenfolge an, in der du sie eingereiht
hast. Danach wird der Frame neu gebaut.

### Grenzen

| Grenze | Was dann passiert |
|---|---|
| drei Runden aus Frame und Befehlen am Stück | Haben die Befehle der dritten Runde etwas geändert, folgt sofort der nächste Frame. |
| 8 Frames ohne Ereignis, die je ein weiteres verlangen | Die Frames warten auf das nächste Ereignis, mit einem `UIWARN`. |
| 65536 wartende Befehle | Neue werden verworfen, mit einem `UIWARN`. Bis dahin wächst die Warteschlange nach Bedarf. |

Die zweite Grenze verhindert endlose Frames. Sie entstehen, wenn jedes `App::frame` einen Befehl einreiht oder
`ui.invalidate()` aufruft.

## Den Start vorbereiten: `init`

`App::init(ui)` läuft vor dem ersten Frame. Registriere dort Codecs, lies Argumente und lade Einstellungen. Gibt es
`false` zurück, endet das Programm mit Exit-Code 2.

## Auf Nachrichten der Bibliothek reagieren

Auch die Bibliothek schickt Nachrichten an `App::command`. Ihre Ids beginnen mit `UIC_`. Bearbeite die, die du
brauchst, und gib für alle anderen `false` zurück. Einige Funktionen schicken weitere Nachrichten, etwa Gamepads,
Sensoren und das Symbol im Infobereich. Sie stehen in den Kapiteln dazu und in [API.md](../../API.md).

### Schließen, speichern und beenden

| Id | Wann sie kommt |
|---|---|
| `UIC_CLOSE` | Der Benutzer schließt das Hauptfenster. Gib `true` zurück, um es zu behalten, zum Beispiel für die Frage „Änderungen speichern?“. |
| `UIC_WINCLOSE` | Der Benutzer schließt ein weiteres Fenster, `arg` ist dessen Id. `true` behält es. |
| `UIC_SESSION_END` | Abmelden, Herunterfahren oder SIGTERM. Speichere jetzt: `UIC_EXIT` und das Ende folgen. |
| `UIC_EXIT` | Die Fensterschleife endet. Speichere hier die Einstellungen. Die Nachricht kommt nur, wenn ein echtes Fenster lief. |
| `UIC_SUSPEND` | Das System geht in den Ruhezustand oder die App in den Hintergrund, siehe [unten](#ruhezustand-und-hintergrund). |

Unter Windows kommt `UIC_SESSION_END` erst, wenn das Ende feststeht (`WM_ENDSESSION`). Bricht eine andere App die
Abmeldung ab, kommt nichts.

> **Achtung:** Windows darf den Prozess gleich nach dieser Nachricht beenden. Schließ das Speichern ab, während du sie
> bearbeitest.

### Timer, Tastatur und andere Threads

| Id | Wann sie kommt |
|---|---|
| `UIC_TIMER` | Ein Timer von `ui.timer(id, ms)` ist abgelaufen, `arg` ist seine Id. Er feuert einmal. Auch Timer der Bibliothek kommen an: Ignoriere unbekannte Ids. |
| `UIC_ESCAPE` | Esc wurde gedrückt, und kein Bedienelement hat es verwendet. |
| `UIC_ACTIVE` | `arg` 1: Ein Fenster der App hat die Tastatur bekommen. 0: Keines hat sie. Halte dann Animationen an und frage seltener ab. |
| `UIC_WAKE` | Ein anderer Thread hat `plat::wake()` aufgerufen, etwa weil ein Hintergrundjob fertig ist. |
| `UIC_HOTKEY` | Irgendwo wurde ein globales Tastenkürzel gedrückt, `arg` ist seine Id. |
| `UIC_HOTKEY_LOST` | Der Desktop hat ein globales Tastenkürzel aufgegeben, `arg` ist seine Id. `ui.hotkey_error(id)` nennt den Grund. |

Mehr über globale Tastenkürzel steht in [Kapitel 21](21-desktop-integration.md).

### Dateien, Drag and Drop, Bildschirm

| Id | Wann sie kommt |
|---|---|
| `UIC_DROP` | Dateien wurden außerhalb aller Ablageziele abgelegt, `arg` ist die Id des Fensters. Mit `drop_accept` auch Text. Lies sie mit `ui.drop_list()`, `ui.drop_data()` und `ui.drop_pos()`. |
| `UIC_DRAG_END` | Ein Ziehvorgang deiner App ist zu Ende. `arg` ist sein `DE_*`-Effekt, 0 heißt abgebrochen oder abgelehnt. Siehe [Kapitel 7](07-dialogs-and-windows.md). |
| `UIC_RECENT` | Der Browser hat auf `ui.recent_open(..)` geantwortet. `arg` 1: Die Datei ist jetzt lesbar, `ui.recent_reopened()` nennt sie. 0: abgelehnt oder verschwunden. |
| `UIC_PICK` | `arg` 1: Der Benutzer hat eine Farbe auf dem Bildschirm gewählt, lies sie mit `ui.picked_color()`. 0: abgebrochen oder fehlgeschlagen, siehe `ui.screen_error()`. |
| `UIC_SCREENSHOT` | `arg` 1: Das Bild von `ui.screenshot(..)` ist da, hol es mit `ui.screenshot_take()`. 0: fehlgeschlagen. |

Mehr über zuletzt benutzte Dateien und den Bildschirm steht in [Kapitel 21](21-desktop-integration.md).

### Geänderte Einstellungen

| Id | Wann sie kommt |
|---|---|
| `UIC_DPI` | die Anzeigeskalierung hat sich geändert |
| `UIC_THEME` | das Theme hat sich geändert |
| `UIC_SETTINGS` | Einstellungen des Systems haben sich geändert. `arg` enthält eines oder mehrere der Bits unten. |

| Bit in `arg` | Was sich geändert hat |
|---|---|
| `plat::SET_THEME` | hell oder dunkel oder die Akzentfarbe. Ein Theme, das dem System folgt, ist schon angepasst. |
| `plat::SET_LOCALE` | die Sprache oder das regionale Format. `i18n::locale()` ist schon angepasst. |
| `plat::SET_CONTRAST` | der hohe Kontrast |
| `plat::SET_FONTS` | die Schriften oder die Textgröße |
| `plat::SET_MONITORS` | Ein Monitor kam dazu, verschwand oder wurde verschoben, oder seine Skalierung oder sein Arbeitsbereich hat sich geändert. Siehe `ui.monitors()`. |

### Ruhezustand und Hintergrund

`UIC_SUSPEND` hat in `arg` einen von drei Werten:

| `arg` | Bedeutung | Was zu tun ist |
|---|---|---|
| `1` | Das System geht in den Ruhezustand. | Speichern und Verbindungen schließen. |
| `2` | Die App ist in den Hintergrund gegangen. Der Browser hat den Tab verborgen (`visibilitychange`), oder Android hat die Activity angehalten (`onStop`). | Auch hier speichern. Die App kann ohne weitere Nachricht beendet werden. |
| `0` | Das System ist aufgewacht, oder die App ist wieder sichtbar. | Weitermachen. |

Mit `plat::inhibit` hältst du das System wach, siehe [Kapitel 21](21-desktop-integration.md).

## Bedienelementen ihre Ids geben

Die Bibliothek erkennt ein Bedienelement an seiner Id, einem `u32`. Eine Id darf in einem Frame nur einmal vorkommen.
Haben zwei Bedienelemente dieselbe Id, erkennt die Bibliothek nicht mehr richtig, was überfahren und was gedrückt ist.
Ids bekommst du auf zwei Wegen, und du kannst sie mischen.

### Zahlen als Konstanten

```rust
const ID_SAVE: u32 = 100;
const ID_ROW: u32 = 200;    // die Zeilen sind ID_ROW + i
```

| Regel | Einzelheiten |
|---|---|
| Bleib unter `ID_HASH_BASE` (0x0800_0000) | Dort beginnen die Ids, die aus Namen entstehen. |
| Die Bits 28..31 sind reserviert | Die Bibliothek nimmt sie für Teile von Bedienelementen (`part_id`), etwa für den Pfeil einer geteilten Schaltfläche. |
| Eine Box darf die Id 0 haben | Sie bekommt dann automatisch eine. |
| Manche Bedienelemente belegen mehrere Ids | Es sind die nach ihrer eigenen. Lass diesen Platz frei, bevor die nächste Id kommt. |

| Bedienelement | Weitere Ids, die es belegt |
|---|---|
| Segmentauswahl, Tabs, Assistentenschritte, Brotkrumenpfad | `id + 1 + i`, eine je Eintrag |
| Zeilen von Listen und Tabellen | `id + 1 + i` |
| Infoleiste | `id + 1`, ihre Schließen-Schaltfläche |

### Namen statt Zahlen

`ui.id("save")` macht aus einem Namen eine Id, du brauchst also keine Liste von Konstanten. In einer Schleife gibt
`ui.id_scope` jeder Zeile einen eigenen Bereich (Scope). Dieselben Namen dürfen sich dann wiederholen:

```rust
for (i, item) in self.items.iter().enumerate() {
    let del = ui.id_scope(i as u32, |ui| {
        ui.text(TS_BODY, &item.name);
        ui.button(ui.id("del"), "Löschen") & EV_ACT != 0
    });
    if del {
        // i merken und den Eintrag nach der Schleife entfernen
    }
}
```

| Funktion | Bedeutung |
|---|---|
| `ui.id("save")` | die Id eines Namens im aktuellen Bereich |
| `ui.id_n(i)` | die Id einer Zahl im aktuellen Bereich |
| `ui.id_scope(i, \|ui\| ...)` | führt die Closure in einem eigenen Bereich aus |
| `id_push(i)`, `id_push_str(name)` | öffnen einen Bereich von Hand, mit einer Zahl oder einem Namen |
| `id_pop()` | schließt ihn wieder |
| `ui::wid("save")` | derselbe Wert als `const`, für Fenster-Ids und für `#id` in Testskripten |
| `ui::wid_path(&["layers", "add"])` | dasselbe für einen Namen in benannten Bereichen |

### Fehler bei Ids finden

Testskripte und `jfgui_DEBUG=1` warnen dich in drei Fällen:

* Zwei Namen ergeben dieselbe Id.
* Eine Id wird zweimal benutzt. Die Warnung nennt sie.
* Am Ende des Frames ist noch ein Bereich offen.
