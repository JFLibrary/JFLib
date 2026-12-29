# 6. Befehle, Menüs, Tastenkürzel, Popups

Die meisten Apps bieten dieselbe Aktion an mehreren Stellen an: im Menü, auf einer Schaltfläche und als
Tastenkürzel. In JFLib beschreibst du eine solche Aktion einmal, als Befehl. Die Bibliothek zeichnet dann die
Menüeinträge, führt die Tastenkürzel aus, graut aus, was gerade nicht geht, und schreibt die Tooltips. In diesem
Kapitel geht es außerdem um alles, was sich über dem Fenster öffnet, vom kleinen Flyout bis zum Menüband.

| Du möchtest | Lies |
|---|---|
| eine Menüleiste mit Tastenkürzeln bauen | [Eine Menüleiste aus Befehlen bauen](#eine-menüleiste-aus-befehlen-bauen) |
| ein Kontextmenü oder ein eigenes Flyout öffnen | [Flyouts und Kontextmenüs öffnen](#flyouts-und-kontextmenüs-öffnen) |
| einen Kalender ohne Popup zeigen | [Einen Kalender direkt im Layout zeigen](#einen-kalender-direkt-im-layout-zeigen) |
| etwas später ausführen | [Etwas später ausführen: Timer](#etwas-später-ausführen-timer) |
| ein Menüband wie in Office bauen | [Ein Menüband bauen](#ein-menüband-bauen) |
| einen Editor für formatierte Dokumente schreiben | [Einen Dokumenteditor schreiben](#einen-dokumenteditor-schreiben) |
| Text samt Formatierung kopieren | [In mehreren Formaten kopieren](#in-mehreren-formaten-kopieren) |
| wissen, wie sich Popups und Menüleisten verhalten | [Einzelheiten](#einzelheiten) |

## Eine Menüleiste aus Befehlen bauen

Dazu brauchst du eine Tabelle mit Befehlen, Menüs, die auf sie verweisen, einen Aufruf in `frame` und eine
Funktion, die die Arbeit macht.

### 1. Die Befehle beschreiben

Jeder Befehl bekommt eine Nummer und eine Zeile in einer Tabelle:

```rust
const CMD_OPEN: u32 = 1;
const CMD_SAVE: u32 = 2;
const CMD_UNDO: u32 = 3;
const CMD_GRID: u32 = 4;
const CMD_RESET: u32 = 5;
const CMD_RECENT0: u32 = 20; // .. 27

static CMDS: [Command; 4] = [
    //           Id         Text           Symbol        Zusatztasten Taste       Zustand CF_*
    Command::new(CMD_OPEN, "Ö&ffnen…", IC_OPEN_FILE, MOD_CTRL, b'O' as u32, 0),
    Command::new(CMD_SAVE, "&Speichern", IC_SAVE, MOD_CTRL, b'S' as u32, 0),
    Command::new(CMD_UNDO, "&Rückgängig", IC_UNDO, MOD_CTRL, b'Z' as u32, CF_DISABLED),
    Command::new(CMD_GRID, "&Raster", IC_GRID, MOD_CTRL, b'G' as u32, 0),
];
```

| Argument von `Command::new` | Bedeutung |
|---|---|
| Id | die Nummer des Befehls, nicht 0 |
| Text | die Beschriftung. `&` steht vor dem Buchstaben, der den Eintrag im offenen Menü auswählt. `&&` ist ein echtes `&`. |
| Symbol | ein Symbol `IC_*` oder 0 |
| Zusatztasten | `MOD_CTRL`, `MOD_SHIFT`, `MOD_ALT`, verbunden mit `\|` |
| Taste | die Taste als `VK_*` aus `ui::keys`. Die Nummern sind auf jedem System die von Win32. |
| Zustand | wie der Befehl anfangs aussieht, siehe [Einen Befehl sperren, ankreuzen oder verstecken](#einen-befehl-sperren-ankreuzen-oder-verstecken) |

### 2. Daraus Menüs bauen

Ein Menü ist eine Liste von `Mi`-Einträgen. Menüs können weitere Menüs enthalten:

```rust
static MENUBAR: [Mi; 2] = [Mi::Menu("&Datei", &M_FILE), Mi::Menu("&Ansicht", &M_VIEW)];
static M_FILE: [Mi; 5] = [
    Mi::Cmd(CMD_OPEN),
    Mi::Cmd(CMD_SAVE),
    Mi::Sep,
    Mi::Sub("&Zuletzt geöffnet", &M_RECENT),
    Mi::Item(CMD_RESET, "&Zurücksetzen", 0),
];
static M_RECENT: [Mi; 1] = [Mi::List(CMD_RECENT0, 8, "Keine Dateien")];
static M_VIEW: [Mi; 1] = [Mi::Cmd(CMD_GRID)];
```

| Eintrag | Bedeutung |
|---|---|
| `Mi::Menu(label, rows)` | ein Menü der Menüleiste |
| `Mi::Cmd(id)` | ein Befehl der Tabelle mit seinem Symbol, Tastenkürzel und Zustand |
| `Mi::Item(id, label, icon)` | ein einfacher Eintrag, der nicht in der Tabelle steht |
| `Mi::Sub(label, rows)` | ein Untermenü |
| `Mi::List(first, max, placeholder)` | Einträge, die du zur Laufzeit setzt. Eintrag k hat die Id `first + k`. Ohne Einträge erscheint der Platzhalter. |
| `Mi::Sep` | eine Trennlinie |

### 3. Die Menüleiste zeigen

Trage beide Tabellen in den `AppDesc` ein und zeichne die Leiste am Anfang von `frame`, vor den Bedienelementen:

```rust
const DESC: AppDesc = AppDesc { title: "Mein Werkzeug", flags: AF_RESIZABLE, w: 900, h: 640,
    cmds: &CMDS, menubar: &MENUBAR, ..AppDesc::NONE };

// in frame, vor den Bedienelementen:
ui.cmd_state(CMD_GRID, CF_CHECKABLE | if self.grid { CF_CHECKED } else { 0 });
ui.menu_list(CMD_RECENT0, &self.recent); // die Einträge von Mi::List (Vec<String>)
ui.menubar(None);                        // die Menüleiste aus dem AppDesc
```

### 4. Die Arbeit erledigen

Ein gewählter Menüeintrag, ein Klick auf einen `cmd_button` und ein Tastenkürzel landen an derselben Stelle. Sie
reihen einen Aufruf von `App::command(cmd, 0)` ein:

```rust
fn command(&mut self, _ui: &mut Ui, id: u32, _arg: u32) -> bool {
    match id {
        CMD_SAVE => self.save(),
        CMD_GRID => self.grid = !self.grid,
        _ => return false, // keiner von meinen
    }
    true
}
```

### Einen Befehl sperren, ankreuzen oder verstecken

`cmd_state(cmd, flags)` setzt den Zustand eines Befehls für alle Menüs und Schaltflächen. Er bleibt, bis du ihn
änderst. Setze ihn in jedem Frame aus deinen Daten, wie in Schritt 3.

| Flag | Bedeutung |
|---|---|
| `CF_DISABLED` | grau, nicht wählbar |
| `CF_CHECKED` | mit Häkchen |
| `CF_CHECKABLE` | kann ein Häkchen haben, deshalb hält das Menü eine Spalte dafür frei |
| `CF_HIDDEN` | nicht zu sehen |

Gib `CF_CHECKABLE` jedem Umschalter und auch einer Auswahl, bei der nichts gewählt sein darf. Ein `menu_item` nimmt
dafür `ST_CHECKABLE`. Ohne das lässt der WinUI-Style die Spalte in einem Menü ohne Icons und Häkchen weg, und die
Beschriftungen verrutschen, sobald das erste Häkchen erscheint.

### Tastenkürzel

Ein Tastenkürzel wirkt nur, wenn vorher kein Bedienelement die Taste mit `ui.key(VK_*)` verbraucht hat. Zwei
Funktionen schreiben ein Tastenkürzel so, wie es im Menü steht, mit den Tastennamen in der Sprache der
Oberfläche:

| Funktion | Ergebnis |
|---|---|
| `accel_text(cmd)` | das Tastenkürzel eines Befehls, zum Beispiel „Strg+S“ |
| `key_text(vk, mods)` | eine beliebige Taste, zum Beispiel „Strg+F5“ |

Ein Eintrag kann auch eine Taste zeigen, die nicht in der Befehlstabelle steht, weil deine App sie selbst
behandelt. Ein Beispiel ist ein Bereich, der sich seine Tasten mit `capture_shortcut` holt:

```rust
ui.menu_item_keys(id, label, &ui.key_text(VK_F5, MOD_CTRL));
```

Die IDE von JFNetworker baut ihre Menüs so.

### Ein Tastenkürzel vor dem Textfeld abfangen

Ein Textfeld mit Fokus behandelt Tasten wie Strg+Z selbst. Ein Editor, der den Verlauf des ganzen Dokuments
verwaltet, will sie aber zuerst haben. Rufe dafür `capture_shortcut(vk, mods)` vor deinen Bedienelementen auf.
Es reserviert genau diese Tastenkombination, auch wenn sie sonst einem Textfeld gehört.

> **Hinweis:** Fange keine Tasten ab, solange ein modaler Dialog für einen Entwurf oder eine Datei offen ist.
> Die Textfelder im Dialog brauchen sie.

jfWord nutzt das für Rückgängig und Wiederholen im Dokument und um einen Absatz einzufügen.

## Flyouts und Kontextmenüs öffnen

Ein Flyout ist eine kleine Fläche, die sich neben einem Bedienelement öffnet und bei einem Klick woandershin
schließt. Es kann Menüeinträge enthalten oder beliebige andere Bedienelemente.

### Ein Flyout unter einer Schaltfläche zeigen

Eine Schaltfläche mit Pfeil öffnet ihr Flyout selbst. Du zeichnest nur den Inhalt, solange es offen ist:

```rust
ui.combobox(ID_SHAPE, &mut self.shape, &["Kreis", "Quadrat", "Dreieck"]);
ui.dropdown_button(ID_MORE, "Mehr");
if ui.flyout_begin(ID_MORE, FL_BELOW) {
    if self.more != 0 {
        ui.next_flags(ST_CHECKED);
    }
    if ui.menu_item(ID_MORE_A, "Option A") & EV_ACT != 0 {
        self.more ^= 1;
    }
    ui.menu_sep();
    ui.menu_cmd(CMD_SAVE);
}
ui.flyout_end(); // immer, auch wenn flyout_begin false geliefert hat
```

`flyout_begin(id, FL_*)` liefert `true`, solange das Flyout offen ist. Bei jeder anderen Schaltfläche rufst du
`popup_open(id)` auf, wenn sie `EV_ACT` liefert.

Diese Bedienelemente öffnen etwas:

| Bedienelement | Was es tut |
|---|---|
| `dropdown_button(id, label)` | öffnet Popup `id` |
| `split_button(id, label)` | zwei Teile: Der Hauptteil liefert `EV_ACT`, der Pfeil öffnet Popup `id` |
| `combobox(id, &mut sel, list)` | eine Liste, aus der man einen Eintrag wählt |

Diese Einträge kommen in ein Flyout, neben beliebigen anderen Bedienelementen:

| Eintrag | Was er tut |
|---|---|
| `menu_item(id, label)` | ein einfacher Eintrag, `EV_ACT` bei der Auswahl |
| `menu_cmd(cmd)` | ein Befehl der Tabelle |
| `menu_sep()` | eine Trennlinie |

> **Tipp:** Ein Popup, das sich in einem Flyout öffnet, wird dort gezeichnet, wo sein `flyout_begin` steht.
> Setze eine Auswahlliste wie `date_picker` oder `combobox` ganz ans Ende des Flyouts. Sonst liegt ihre Liste
> unter den Bedienelementen, die danach kommen.

### Einem Bedienelement ein Kontextmenü geben

Rufe `context_menu` direkt nach dem Bedienelement auf. Das Menü öffnet sich bei einem Rechtsklick, mit der
Menütaste und mit Umschalt+F10:

```rust
ui.button(ID_RCLICK, "Rechtsklick hier");
ui.context_menu(&M_CTX); // das Menü des letzten Bedienelements
```

Du kannst ein Menü auch selbst öffnen: `menu_popup(menu)` öffnet es am Mauszeiger.

Ein Bedienelement ohne `context_menu` meldet die Menütaste als Rechtsklick, `EV_RCLICK`. Antwortest du darauf
mit `menu_popup`, öffnet sich das Menü am Bedienelement. Die Tasten stehen in [Kapitel
27](27-keyboard.md).

### Ein Menü an einer Stelle öffnen, die du erst später erfährst

Eine Web-Engine beantwortet einen Rechtsklick erst einen Moment später, mit den Einträgen und dem Ort des Menüs.
Öffne das Menü in dem Frame, in dem die Antwort kommt:

```rust
if inp.ev & EV_RCLICK != 0 {
    self.page.context_menu(inp.x, inp.y);          // die Engine antwortet später
}
if let Some(info) = self.page.take_context_menu() { // ein späterer Frame
    ui.menu_popup_at(&M_PAGE, inp.rect[0] + info.x, inp.rect[1] + info.y);
}
```

| Funktion | Was sie öffnet |
|---|---|
| `menu_popup_at(menu, x, y)` | ein Menü |
| `popup_open_at(id, x, y)` | ein eigenes Flyout, wie gewohnt mit `flyout_begin(id, ..)` gezeichnet |

Der Punkt ist in Pixeln des Fensters angegeben, wie `last_rect`. In einem Canvas ist es `UiInput::rect` plus `x`
und `y` der Eingabe. `apps/viewtest` (`tests/menus.uis`) zeigt beide Funktionen.

### Popups schließen

| Funktion | Was sie schließt |
|---|---|
| `popup_close()` | alle Popups |
| `popup_close_id(id)` | Popup `id` und die Popups, die darin geöffnet wurden. Das Flyout darum herum bleibt offen. |

Ein `date_picker` in deinem Flyout benutzt `popup_close_id`: Wählt der Benutzer einen Tag, schließt sich nur der
Kalender.

## Einen Kalender direkt im Layout zeigen

`date_picker` öffnet seinen Kalender als Popup. `calendar` zeichnet denselben Monat direkt in dein Layout, etwa
für ein Panel oder die Datumseingabe einer Webseite. Es liefert `EV_ACT`, wenn der Benutzer etwas gewählt hat:

```rust
let range = DateRange::new(CAL_WEEK, (2026, 11, 5), (2027, 2, 10));
if ui.calendar(ID_WEEK, &mut self.y, &mut self.m, &mut self.d, &range) & EV_ACT != 0 {
    let (year, week) = datetime::iso_week(self.y, self.m as u8, self.d as u8); // "2026-W48"
    self.page.set_value(&format!("{year}-W{week:02}"));
}
```

| Argument | Bedeutung |
|---|---|
| `id` | die Id des Bedienelements |
| `&mut y`, `&mut m`, `&mut d` | das Datum: Jahr, Monat, Tag |
| `&DateRange::new(mode, min, max)` | was der Benutzer wählt, dazu das erste und das letzte erlaubte Datum |

Der Modus legt fest, was ein Klick auswählt:

| Modus | Der Benutzer wählt | Das Datum wird |
|---|---|---|
| `CAL_DAY` | einen Tag | dieser Tag |
| `CAL_WEEK` | eine ISO-Woche. Die Zeilen beginnen am Montag und zeigen die Wochennummer. | der Montag der Woche |
| `CAL_MONTH` | einen der zwölf Monate eines Jahres | der 1. des Monats |

`DateRange::DAYS` erlaubt jeden Tag der Jahre 1 bis 9999. Alles vor `min` und nach `max` ist gesperrt, ebenso
die Pfeile dorthin. Im Wochenmodus gelten als Grenzen die Wochen, in denen diese Tage liegen, im Monatsmodus
ihre Monate. Ändert deine App das Datum, zeigt der Kalender wieder dessen Monat.

Die passenden Hilfsfunktionen stehen in `jflib::datetime`:

| Funktion | Ergebnis |
|---|---|
| `days_in_month` | die Anzahl der Tage |
| `weekday` | der Wochentag, 0 ist Montag |
| `iso_week(y, m, d) -> (year, week)` | die ISO-Woche eines Datums |
| `iso_weeks_in_year` | wie viele ISO-Wochen ein Jahr hat |
| `iso_week_monday(year, week)` | der Montag einer Woche |

`apps/viewtest` (`tests/calendar.uis`) zeigt beide Kalender in einem Flyout an einer Stelle seiner Seite.

## Etwas später ausführen: Timer

`ui.timer(id, ms)` ruft nach `ms` Millisekunden einmal `App::command(UIC_TIMER, id)` auf. Starte den Timer im
Befehl neu, wenn er sich wiederholen soll:

```rust
UIC_TIMER if arg == TIMER_POLL => ui.timer(TIMER_POLL, 1000), // in einer Sekunde noch einmal
```

* Startest du einen Timer, dessen Id schon wartet, ersetzt er den alten.
* Auch die eigenen Timer der Bibliothek kommen hier an, etwa für Textcursor und Tooltips. Ignoriere Ids, die du
  nicht gestartet hast.
* Bis zu 4096 Timer mit verschiedenen Ids können gleichzeitig warten.
* Timer lösen in der Reihenfolge ihrer Fristen aus. Bei gleicher Frist gilt die Reihenfolge, in der sie gesetzt
  wurden.

## Ein Menüband bauen

Ein Menüband ist der Streifen mit Befehlsgruppen unter der Titelleiste, den Office bekannt gemacht hat. JFLib
hat das Menüband selbst, die Zeile mit den Registern darüber und die Seite hinter dem Register „Datei“. Deine
App entscheidet weiterhin, welche Befehle es gibt, wann sie verfügbar sind und was sie tun.

Echte Beispiele stehen in `apps/jfWord/src/ui/ribbon_ui.rs` sowie in `apps/JFDiagrammer/src/shell.rs`,
`ribbon.rs` und `backstage.rs`. Der Code der Bibliothek steht in `ribbon.rs` und `ribbon_shell.rs` in `lib/ui`.

### Die Gruppen zeichnen

Beschreibe zuerst jede Gruppe. Zeichne ihre Bedienelemente nur, wenn die Bibliothek danach fragt:

```rust
let groups = [
    RibbonGroup::new(1300, "Schriftart", 314, 314),
    RibbonGroup::new(1310, "Absatz", 220, 120),
];
let layout = ui.ribbon_begin(ID_RIBBON, &groups);
for (index, group) in groups.iter().enumerate() {
    if let Some(mode) = ui.ribbon_group_begin(&layout, index, group) {
        self.group_controls(ui, index);          // ribbon_button, ribbon_tile, ...
        ui.ribbon_group_end(mode, group.label);
    }
}
ui.ribbon_end();
```

| Argument von `RibbonGroup::new` | Bedeutung |
|---|---|
| `id` | die Id der Gruppe. Halte `id..=id+3` für sie frei. |
| `caption` | der Text unter der Gruppe |
| `preferred_width` | die Breite in DIP, wenn genug Platz ist |
| `compact_width` | die kleinste Breite in DIP, bei der noch alle Bedienelemente zu sehen sind |

DIP sind Pixel, die nicht von der Skalierung des Bildschirms abhängen. Wird das Fenster schmal, schrumpfen die
Gruppen zuerst. Danach klappen sie von rechts her zu Flyouts mit Beschriftung zusammen. Für eine Gruppe, die
zusammengeklappt und geschlossen ist, liefert `ribbon_group_begin` `None`, und du zeichnest nichts.

Zwei Bedienelemente sind für Menübänder gemacht:

| Bedienelement | Zweck |
|---|---|
| `ribbon_button` | eine kompakte Aktion mit Symbol |
| `ribbon_tile` | eine Kachel mit der Vorschau einer Textformatierung |

### Die Zeile mit den Registern hinzufügen

`ribbon_tabs(id, &mut sel, &tabs)` zeichnet die Register über dem Menüband, so breit wie die Box darum herum. Es
liefert `EV_ACT`, wenn sich `sel` geändert hat.

| Register | Bedeutung |
|---|---|
| `RibbonTab::file(label)` | das Register „Datei“. Es liefert beim Auslösen `EV_OPEN`, und `sel` bleibt. |
| `RibbonTab::new(label)` | ein normales Register |
| `RibbonTab::context(label, set, argb)` | ein Register, das zu einer Auswahl gehört, etwa einer Tabelle. Führe es nur auf, solange es diese Auswahl gibt. |

Ein Kontextregister hat eine farbige Kante und zeigt den Namen seiner Gruppe im Tooltip. In Testskripten ist ein
Register ein Eintrag `K_TAB`, zum Beispiel `click tab:"Start"`. Seine Id ist `id + 1 + i`.

Das gewählte Register öffnet sich zum Menüband hin. Ein Style zeichnet das mit diesen Funktionen:

| Funktion von `Style` | Zeichnet |
|---|---|
| `Style::ribbon_tab` | ein Register |
| `ribbon_tabs_strip` | den Streifen hinter den Registern |
| `ribbon_box_flags`, `ribbon_band` | Ein Style, der den Streifen des Menübands selbst malt, liefert im ersten 0 und zeichnet im zweiten. |

### Zugriffstasten

Die Zeile mit den Registern kümmert sich auch um die Zugriffstasten, auch Key Tips genannt. Damit erreicht der
Benutzer jeden Befehl, indem er Buchstaben tippt:

1. Ein kurzer Druck auf Alt oder F10 zeigt auf jedem Register ein kleines Schild mit einer Taste.
2. Die Tasten eines Registers zeigen ein Schild auf jedem Befehl seines Menübands.
3. Die Tasten eines Befehls lösen ihn im nächsten Durchlauf aus, wie ein Klick.

Esc geht einen Schritt zurück, ein Klick beendet den Modus. Die Tasten entstehen aus den Beschriftungen in der
aktuellen Sprache. Der erste freie Buchstabe gewinnt, ohne seinen Akzent. Danach kommen „0A“ bis „0Z“. Die
eigenen Schaltflächen des Menübands machen von selbst mit. Für andere Bedienelemente gibt es Funktionen:

| Funktion | Zweck |
|---|---|
| `keytip(2, label)` | gibt einem anderen Bedienelement des Menübands eine Taste |
| `keytip_keys(1, "1")` | gibt einer Schaltfläche für den Schnellzugriff eine feste Taste |
| `keytips_level()` | sagt, welcher Schritt aktiv ist, 0 heißt aus |
| `keytips_off()` | beendet den Modus |

### Die Seite „Datei“ zeigen

`backstage_begin(id, back, &items, &mut sel, nav_w)` zeigt anstelle des Fensterinhalts die Seite des Registers
„Datei“. Links steht ein Navigationsbereich mit einem Eintrag zum Zurückgehen, rechts ein Bereich mit Bildlauf.
Den füllst du bis `backstage_end()`.

| Ergebnis | Bedeutung |
|---|---|
| `Some(-1)` | der Benutzer ging zurück, auch mit Esc |
| `Some(i)` | Eintrag `i` wurde ausgelöst |

Die Einträge im Navigationsbereich sind `BackstageItem`s. Flags verändern sie:

| Flag | Bedeutung |
|---|---|
| `BS_FOOTER` | am unteren Rand des Bereichs |
| `BS_ACTION` | eine Aktion, keine Seite |
| `BS_SEP` | mit einer Trennlinie davor |

Für eine Seite mit Optionen zeigt `settings_section(id, &mut settings, section)` einen Abschnitt eines
Einstellungsschemas.

## Einen Dokumenteditor schreiben

Für die meisten Apps genügt ein gewöhnliches `textbox`. Die Funktionen hier sind für Editoren, die ihren Text
selbst setzen, zum Beispiel eine Textverarbeitung. An gewöhnlichen Textfeldern ändern sie nichts.

### Die Markierung lesen und setzen

| Funktion | Bedeutung |
|---|---|
| `textbox_selection(id)` | die Markierung des Textfelds mit Fokus als `(anchor, caret)`. Lies sie, nachdem du das Textfeld gezeichnet hast. |
| `textbox_select(id, text, anchor, caret)` | markiert einen Teil eines Textfelds, das den Fokus schon hat. `text` muss genau sein aktueller Text sein. |

Beide Positionen sind Byte-Positionen im UTF-8-Text. `textbox_select` liefert `false`, wenn eine Position mitten
in einem Zeichen liegt oder das Textfeld keinen Fokus hat. Mit den beiden Funktionen formatierst du eine
Markierung oder hebst ein Suchergebnis hervor.

### Text in eigener Schrift und Farbe bearbeiten

`textbox_presented(id, placeholder, &mut text, cap_flags, presentation)` zeichnet ein Textfeld ohne Rahmen.
Bearbeiten, Markieren, Zwischenablage und IME, die Eingabemethode etwa für Chinesisch oder Japanisch,
funktionieren wie in jedem Textfeld. Deiner App gehören die Geometrie der Seite und der Verlauf des Dokuments.

| Feld von `TextboxPresentation` | Bedeutung |
|---|---|
| Schrift, Größe | die Schrift und ihre Größe in echten Pixeln als Festkommazahl 24.8 |
| Zeilenhöhe, Grundlinie | der Abstand der Zeilen und die Lage des Textes darin |
| Vordergrund, Hintergrund | die beiden Farben |
| Unterstreichung | ob der Text unterstrichen ist |

### Eingabe für selbst gezeichneten Text

`textbox_surface(id, &mut text, cap_flags, &lines)` geht einen Schritt weiter. Du zeichnest den formatierten
Text und kümmerst dich um den Bildlauf. Das Bedienelement zeichnet Markierung und Textcursor darüber und
übernimmt Tastatur, Zwischenablage und IME.

Jede sichtbare Zeile beschreibst du mit einer `TextSurfaceLine`:

| Teil | Bedeutung |
|---|---|
| Anfang, Ende | die Byte-Positionen der Zeile im UTF-8-Text |
| Rechteck | ihr Ort in absoluten Pixeln |
| Cursorstellen | ein Platz für den Textcursor an jeder Zeichengrenze |

Die Zeilen dürfen über mehrere Seiten gehen und sich in Ausrichtung und Schrift unterscheiden. Der Textpuffer
kann eine ganze Story enthalten, also einen durchlaufenden Text eines Dokuments. Die Positionen ihrer Absätze
liefert `doc_core::StoryText`.

Nach `EV_ACT` sagt `textbox_surface_change()`, was der Benutzer geändert hat. Es liefert den ersetzten Bereich
im ursprünglichen Text und den eingefügten Text. Die Position stimmt auch dann, wenn die Zeichen daneben gleich
sind. Danach:

1. Übernimm die Änderung in einem Schritt in dein Dokument.
2. Lehne sie dort ab, wenn sie ein geschütztes Feld berührt.
3. Baue das Layout neu auf.

`apps/jfWord/src/ui/rich_ui.rs` zeigt das zusammen mit den Quellbereichen von `doc_layout`.

### Regeln für Zeilen, Leerzeichen und eingefügten Text

| Fall | Was zu tun ist |
|---|---|
| Leerzeichen am Zeilenende | Gib ihnen eigene Cursorstellen (`Line::trailing` in `doc_layout`). Dann wandert der Textcursor mit, und ein Klick hinter den Text landet hinter ihnen. |
| eine umbrochene Zeile (`Line::wrapped`) | Die nächste Zeile beginnt am `end` dieser Zeile. Gib `end` den Platz der Stelle davor. Dann steht der Cursor auf der nächsten Zeile, und ein Klick hinter den Text bleibt auf dieser. |
| ein Klick auf deinen Canvas unter der Fläche | `TextSurfaceLine::hit(x, wrapped)` liefert die Position |
| eingefügte Zeilenumbrüche | CRLF und ein einzelnes CR werden zu LF. Dein Modell entscheidet, welche Umbrüche einen neuen Absatz beginnen. |
| zu langer eingefügter Text | wird abgelehnt, bevor etwas gelöscht ist, und nie abgeschnitten |

Wähle die Kapazität für den Text, wie er angezeigt wird. Zähle die ausgeschriebenen Felder und das
Abschlusszeichen mit.

## In mehreren Formaten kopieren

`clip_set_many` legt bis zu vier Fassungen derselben Markierung in die Zwischenablage:

```rust
if ui.clip_set_many(&[(CLIP_TEXT, text.as_bytes()), (CLIP_HTML, &html), (CLIP_RTF, &rtf)]) == 0 {
    self.delete_selection(); // Ausschneiden: den Text erst nach dem Erfolg entfernen
}
```

Es liefert `0` bei Erfolg und `-1` bei einem Fehler.

| Format | Inhalt |
|---|---|
| `CLIP_TEXT` | einfacher Text, UTF-8 ohne NUL |
| `CLIP_HTML` | ein HTML-Fragment, UTF-8 ohne NUL. Übergib das Fragment so, wie es ist. |
| `CLIP_RTF` | RTF, binär |
| `CLIP_DOCX` | ein versioniertes Dokumentfragment von `doc_io`, binär. Es ist JFLibs eigenes Format und keine DOCX-Datei. |

Alle Formate zusammen dürfen bis zu 64 MiB groß sein. `clip_has` sagt, ob ein Format da ist, `clip_get` liest
es.

* Die Bibliothek ergänzt unter Windows den CF_HTML-Rahmen und bietet unter Linux die MIME-Typen an.
* Gewöhnliche Textfelder fügen weiterhin nur einfachen Text ein.
* Wer einfachen Text oder ein Bild schreibt, entfernt ältere formatierte Fassungen.
* Testskripte benutzen eine Zwischenablage im Prozess. Die Zwischenablage des Benutzers ändern sie nie.

Für ganze Dokumente gibt es weitere Helfer:

| Funktion | Zweck |
|---|---|
| `doc_core::Document::copy_story_range` | kopiert einen Teil mit Formatierung, Quellen und dem Text der Notizen |
| `Editor::replace_story_fragment` | fügt ihn als einen Schritt des Dokumentverlaufs ein |
| `doc_io` | liest und schreibt RTF mit festen Grenzen und schreibt HTML |

`apps/jfWord/src/ui/rich_ui.rs` zeigt, wie man die Tastenkürzel abfängt und welches Format Vorrang hat.

## Einzelheiten

### Wo Popups erscheinen

Popups sind Flyouts, Menüs, die Listen von Kombinationsfeldern, der Kalender von `date_picker`, Kontextmenüs und
Tooltips. Sie schließen sich bei einem Klick an eine andere Stelle der App, mit Esc und wenn die App die
Tastatur verliert.

Ein Popup darf größer sein als sein Fenster. Was über den Rand hinausgeht, wird ein rahmenloses Popup-Fenster
des Systems. Es gehört dem Fenster der App und wird nie selbst aktiv. Seine Eingaben kommen als Ereignisse
deines Fensters an, für deine App ändert sich also nichts.

| System | Wo ein Popup hin darf |
|---|---|
| Windows, X11 | in den Arbeitsbereich des Monitors. Ist Platz, öffnen sich Popups unten oder rechts. Sonst öffnen sie sich oben, Untermenüs und Kontextmenüs links. |
| Wayland | Wayland verrät nicht, wo ein Fenster liegt. Ein Popup, das hineinpasst, bleibt im Fenster. Ein größeres wird ein `xdg_popup`, das der Compositor auf dem Bildschirm hält. |
| Testläufe ohne Fenster | innerhalb des Hauptfensters, außer das Skript setzt mit `screen X Y W H` einen virtuellen Bildschirm, siehe [Kapitel 12](12-testing.md) |

### Die Menüleiste auf Mac und iPad

Hier kommen die Menüs aus dem `AppDesc` in die Menüleiste des Systems. Ein dort gewählter Eintrag wirkt wie ein
Eintrag im Fenster.

| System | Verhalten |
|---|---|
| macOS | Die Menüs stehen zwischen dem App-Menü und dem Menü „Fenster“, wie in jeder Mac-App. `ui.menubar(None)` des Hauptfensters zeichnet keine Zeile. `MOD_CTRL` ist die Befehlstaste. |
| iPadOS | Die Menüs stehen zwischen dem Menü der App und „Fenster“. Einträge mit Taste erscheinen auch, solange man die Befehlstaste hält. Das Fenster behält seine eigene Zeile. |

Das iPad zeigt seine Menüleiste erst nach einem Wischen vom oberen Rand oder wenn der Mauszeiger dort steht.
Deshalb bleibt die Zeile im Fenster, für den Finger.

Ein Durchlauf ohne `menubar(None)` nimmt die Menüs wieder aus der Leiste des Systems, für eine Seite ohne
Menüleiste. Testläufe behalten die Zeile im Fenster, `jfgui_SYSMENU=0` ebenso. Der Code steht in
`plat::sysmenu`.

### Grenzen

Die Warteschlangen und Stapel eines Durchlaufs wachsen nach Bedarf. Das gilt für Tasten, Befehle, Timer,
Zeigerpositionen, Trefferflächen, Einträge der Bedienelemente, Clips, Tabs und Canvas-Flächen. Ihre Obergrenzen
verhindern nur, dass der Speicher ausufert.

Fenster, Popups und Menüs lassen sich nur bis zu einer festen Tiefe verschachteln. Hält eine solche Grenze etwas
zurück, nennt eine `UIWARN` sie einmal. Testskripte prüfen das mit `expect_warn`.

Der Ereignisring der Plattform fasst 256 Ereignisse. Ein größerer Schwall, etwa von künstlichen Tasten oder
einem Client, der Ereignisse im Übermaß schickt, wartet dahinter in seiner Reihenfolge, bis zu 65536 Ereignisse.
`plat::evq_dropped()` zählt, was darüber hinaus verloren geht.
