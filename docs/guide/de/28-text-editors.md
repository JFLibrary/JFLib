# 28. Rich-Text- und Code-Editor: `ui.richtext`, `ui.code_editor`

JFLib bringt zwei fertige Editoren mit. `ui.richtext` bearbeitet formatierten Text, wie eine kleine
Textverarbeitung. `ui.code_editor` bearbeitet Quelltext, mit Farben, Zeilennummern und Suche. Nimm sie, wenn ein
Textfeld aus [Kapitel 5](05-widgets.md) nicht reicht. Die App `apps/editortest` zeigt beide.

| Du möchtest | Lies |
|---|---|
| formatierten Text schreiben lassen | [Rich Text: einen Editor anzeigen](#rich-text-einen-editor-anzeigen) |
| Quelltext bearbeiten lassen | [Code: einen Editor anzeigen](#code-einen-editor-anzeigen) |
| Fehler und Warnungen im Code markieren | [Fehler und Warnungen anzeigen](#fehler-und-warnungen-anzeigen) |
| Vervollständigung, Umbenennen und Haltepunkte anbieten | [Sprachdienste einbauen](#sprachdienste-einbauen) |
| eine eigene Sprache einfärben | [Eine eigene Sprache einfärben](#eine-eigene-sprache-einfärben) |

## Was beide Editoren gemeinsam haben

Deine App hält ein Dokument. Der Editor zeichnet es in jedem Frame und ändert es, während der Benutzer tippt. So
sieht der kleinste Rich-Text-Editor aus:

```rust
self.doc = RichDoc::from_plain("Hello");                                        // einmal
if ui.richtext(ID_ED, &mut self.doc, 0) & EV_ACT != 0 { self.dirty = true; }    // in jedem Frame
```

`EV_ACT` sagt, dass sich der Text in diesem Frame geändert hat.

### Das Dokument

Ein Textfeld arbeitet auf einem `String`. Diese Editoren haben eigene Modelle:

| Editor | Dokument | Was darin steht |
|---|---|---|
| `ui.richtext` | [`RichDoc`](../../../lib/ui/rich_doc.rs) | Absätze aus Abschnitten (Runs). Ein Run ist ein Stück Text mit einem einzigen Format. |
| `ui.code_editor` | [`CodeDoc`](../../../lib/ui/code_doc.rs) | Zeilen |

Das Dokument enthält auch seine Auswahl und seinen Verlauf für das Rückgängigmachen (`ui::History`).

### Platz für die Ids lassen

Ein Editor belegt mehr Ids als die eine, die du übergibst. Halte diese Ids frei:

| Aufruf | Belegte Ids |
|---|---|
| `ui.richtext(ID, ..)` | `ID` bis `ID + 5` |
| `ui.richtext_toolbar(ID, ..)` | `ID` bis `ID + 149` |
| `ui.code_editor(ID, ..)` | `ID` bis `ID + 15` |

### Tasten, die in beiden gelten

Ein gemeinsamer Kern ([`ed_core.rs`](../../../lib/ui/ed_core.rs)) gibt beiden Editoren die Tasten der Textfelder. Der
Cursor springt immer um ganze sichtbare Zeichen (Graphem-Cluster).

| Tasten | Was sie tun |
|---|---|
| Pfeiltasten | bewegen den Cursor. Strg mit Links oder Rechts springt um ein Wort. |
| Pos1 / Ende, Bild auf / Bild ab | Anfang und Ende der Zeile, eine Ansicht nach oben oder unten |
| Strg+A | alles auswählen |
| Strg+C / X / V | kopieren, ausschneiden, einfügen |
| Strg+Z / Y | rückgängig, wiederholen |

Eingabemethoden (IME) und Bildschirmlupen folgen dem Cursor über `ime_pos`. Text, der mit IBus oder Wayland noch
zusammengesetzt wird, steht direkt am Cursor. Für Screenreader und Testskripte ist jeder Editor ein Eintrag der Art
`K_TEXTBOX`.

## Rich Text: einen Editor anzeigen

Zuerst kommt das Dokument, zum Beispiel im `init` deiner App. Hier entsteht es aus drei Absätzen: einer Überschrift,
einer Zeile mit einem fetten Wort und einem Listenpunkt.

```rust
self.doc = RichDoc::from_paras(vec![
    Para::new().with("Title", Fmt::default()).attrs(RA_LEFT, LS_NONE, 0, PS_H1),
    Para::new().with("Some ", Fmt::default()).with("bold", Fmt::bold()).with(" text.", Fmt::default()),
    Para::plain("an item").attrs(RA_LEFT, LS_BULLET, 0, PS_NORMAL),
]);
```

Im Frame zeichnest du eine Werkzeugleiste, die du auch weglassen kannst, und darunter den Editor:

```rust
if ui.richtext_toolbar(ID_TOOLS, ID_ED, &mut self.doc, RTB_ALL) & EV_ACT != 0 { self.dirty = true; }
ui.next_size(-1, -1);                                             // den restlichen Platz füllen
if ui.richtext(ID_ED, &mut self.doc, 0) & EV_ACT != 0 { self.dirty = true; }
if let Some(url) = ui.richtext_link(ID_ED) { ui.open_url(&url); } // Strg+Klick auf einen Link
```

| Aufruf | Argumente |
|---|---|
| `richtext` | Id, Dokument, Flags aus [der Tabelle weiter unten](#flags-des-rich-text-editors) oder 0 |
| `richtext_toolbar` | Id der Leiste, Id ihres Editors, Dokument, Gruppen von Schaltflächen |
| `richtext_link` | Id des Editors. Liefert einmal den Link, den der Benutzer angeklickt hat. |

`RTB_ALL` zeigt alle Gruppen der Werkzeugleiste. Wenn du weniger willst, kombiniere diese:

| Gruppe | Schaltflächen |
|---|---|
| `RTB_HISTORY` | rückgängig, wiederholen |
| `RTB_STYLE` | Absatzformat, Schriftfamilie, Größe |
| `RTB_CHARS` | fett, kursiv, unterstrichen, durchgestrichen |
| `RTB_COLOR` | Textfarbe und Hervorhebung |
| `RTB_LINK`, `RTB_ALIGN`, `RTB_CLEAR` | Link, Ausrichtung, Format löschen |
| `RTB_LISTS` | Listen und Einzug |

### Laden und speichern

```rust
let json = self.doc.to_json();           // behält alles: für deine eigenen Dateien
let html = self.doc.to_html();           // für andere Programme
let text = self.doc.to_plain();          // mit Listenzeichen ("• ", "1. ")
```

Dein JSON lädst du mit `from_json` wieder. Für HTML gibt es `RichDoc::from_html`.

```rust
let doc = RichDoc::from_json(&saved).unwrap_or_default();
```

### Eigene Schriften anbieten

Eine Schrift, die deine App mitbringt, braucht den Namen einer Familie. Danach können Dokumente und die
Werkzeugleiste sie benutzen. Das machst du einmal, im `init`:

```rust
let f = ui.text.load_mem(SERIF, 0);
if f >= 0 { ui.font_register("DejaVu Serif", 400, false, f as u32); }
```

`font_register` bekommt den Namen der Familie, die Stärke, ob sie kursiv ist, und die Schrift.

## Rich Text: Formate und Bearbeiten

### Zeichen formatieren

Ein `Fmt` beschreibt einen Run. Ein Feld, das 0 oder leer ist, nimmt den Standard des Editors.

| Feld | Bedeutung |
|---|---|
| `flags` | `RF_BOLD`, `RF_ITALIC`, `RF_UNDER`, `RF_STRIKE` |
| `color`, `bg` | Textfarbe und Hervorhebung |
| `size` | in Zehntelpunkt |
| `font` | eine Familie aus `font_register`, `"monospace"` oder eine Familie, die `ui.font_load` findet |
| `link` | das Ziel eines Links |

### Absätze formatieren

`attrs` setzt die vier Eigenschaften eines `Para`, in dieser Reihenfolge:

| Argument | Werte |
|---|---|
| Ausrichtung | `RA_LEFT`, `RA_CENTER`, `RA_RIGHT`, `RA_JUSTIFY` |
| Liste | `LS_NONE`, `LS_BULLET`, `LS_NUMBER` |
| Ebene | 0 bis 8. Die Listenzeichen wechseln je Ebene (•, ◦, ▪), die Nummern auch (1., a., i.). |
| Formatvorlage | `PS_NORMAL`, `PS_H1` bis `PS_H3`, `PS_QUOTE` |

### Das Dokument aus dem Code ändern

Rufe die Methoden des Dokuments auf. Jeder Aufruf ist ein Schritt für das Rückgängigmachen.

| Methode | Was sie tut |
|---|---|
| `insert_text`, `insert_paras` | fügt Text oder formatierte Absätze am Cursor ein |
| `delete`, `split` | entfernt einen Bereich, beginnt einen neuen Absatz |
| `toggle(RF_BOLD)` | schaltet ein Flag der Auswahl ein oder aus |
| `set_color`, `set_size`, `set_font` | formatiert die Auswahl |
| `set_link` | setzt einen Link auf die Auswahl oder ändert den am Cursor. `""` entfernt ihn. |
| `set_align`, `set_style` | Ausrichtung und Formatvorlage der ausgewählten Absätze |
| `toggle_list`, `indent` | Liste ein oder aus, Ebene der Liste |
| `undo`, `redo` | einen Schritt zurück oder vor |
| `is_dirty`, `mark_saved` | ob es ungespeicherte Änderungen gibt, und „ist jetzt gespeichert“ |

Ohne Auswahl gilt ein Format für das, was als Nächstes getippt wird.

> **Hinweis:** Während du ein Dokument aufbaust, darfst du die Attribute eines `Para` direkt setzen. So eine
> Änderung lässt sich nicht rückgängig machen.

### Tasten des Rich-Text-Editors

| Tasten | Was sie tun |
|---|---|
| Strg+B / I / U | fett, kursiv, unterstrichen |
| Strg+Umschalt+X | durchgestrichen |
| Strg+Leertaste | Format löschen |
| Strg+K | das Flyout für einen Link öffnen |
| Strg+L / E / R / J | linksbündig, zentriert, rechtsbündig, Blocksatz |
| Strg+Umschalt+8, Strg+Umschalt+7 | Aufzählung, Nummerierung |
| Tab / Umschalt+Tab | Ebene der Liste tiefer, höher |
| Strg+1 / 2 / 3, Strg+0 | Überschriften, normaler Text |
| Strg+] / [ | größer, kleiner |
| Strg+Umschalt+V | nur den Text einfügen |
| Enter in einem leeren Listenpunkt | beendet die Liste |
| Rücktaste am Anfang eines Listenpunkts | macht ihn zu normalem Text |

### Flags des Rich-Text-Editors

| Flag | Bedeutung |
|---|---|
| `RT_READONLY` | der Benutzer kann auswählen und kopieren. Ein Klick öffnet einen Link. |
| `RT_NO_FRAME` | kein Rahmen |
| `RT_OPEN_LINKS` | der Editor ruft `open_url` für http-, https- und mailto-Links selbst auf |
| `RT_TAB` | Tab fügt einen Tabulator ein, wenn der Cursor nicht in einer Liste steht |
| `RT_PLAIN_PASTE` | immer nur den Text einfügen |
| `RT_SPELL` | Rechtschreibprüfung, jeder Run in seiner Sprache, siehe [Kapitel 5](05-widgets.md) |

### Zwischenablage und hoher Kontrast

Der Editor kopiert Text und HTML. Der Text hat Listenzeichen, wenn mehrere Absätze kopiert werden. Das HTML enthält
in einem Kommentar das genaue Stück als JSON. Darum behält das Kopieren von einem Rich-Text-Editor in den anderen
alle Attribute. Beim Einfügen wird auch HTML aus Browsern und Office-Programmen gelesen.

Bei hohem Kontrast treten die Farben des Systemschemas an die Stelle der Farben des Dokuments.

## Code: einen Editor anzeigen

Ein Code-Editor braucht ein Dokument und einen Highlighter, der die Sprache kennt und einfärbt. Beides richtest du
einmal ein:

```rust
let f = ui.text.load_mem(MONO, 0);
if f >= 0 { ui.mono_font_set(f as u32); }     // die Schrift mit fester Breite, wie bei Konsolen
self.code = CodeDoc::from_text(&text);
self.code.tab_width = 4;                      // use_tabs = true rückt mit Tabulatoren ein
self.hl = Highlighter::for_name("main.rs");
```

Danach zeichnest du den Editor in jedem Frame. `code_status` sagt dir für eine Statuszeile, wo der Cursor steht:

```rust
ui.next_size(-1, -1);
if ui.code_editor(ID_CODE, &mut self.code, &self.hl, 0) & EV_ACT != 0 { self.dirty = true; }
let st = ui.code_status(ID_CODE);      // Zeile / Spalte des Cursors, Treffer der Suche
ui.text(TS_CAPTION, &format!("Zeile {}, Spalte {}", st.line, st.col));
```

Zum Speichern holst du den Text wieder aus dem Dokument:

```rust
let text = self.code.text();
```

Der Editor zeigt Zeilennummern, hebt die aktuelle Zeile hervor und rahmt das Klammerpaar am Cursor ein. Klammern in
Strings und Kommentaren zählen nicht.

### Die Sprache wählen

`Highlighter::for_name` findet die Sprache über einen Dateinamen, eine Endung oder den Namen der Sprache.
Unbekanntes bleibt ohne Farben. Du kannst eine Sprache auch direkt verlangen:

| Sprache | Highlighter | Endungen für `for_name` |
|---|---|---|
| Rust | `rust()` | `rs` |
| JSON | `json()` | `json`, `jsonc`, `geojson` |
| INI | `ini()` | `ini`, `cfg`, `conf` und ähnliche |
| TOML | `toml()` | `toml`, `lock` |
| Markdown | `markdown()` | `md`, `markdown`, `mdown` |
| JavaScript | `javascript()` | `js`, `mjs`, `cjs` |
| CSS | `css()` | `css` |
| HTML, XML, SVG | `html()` | `html`, `htm`, `xhtml`, `xml`, `svg` |
| WebAssembly als Text | `wat()` | `wat`, `wast` |
| JFScript | `jfs()` | `jfs` |
| ohne Farben | `plain()` | alles andere |

### Flags des Code-Editors

| Flag | Bedeutung |
|---|---|
| `CE_READONLY` | nur auswählen, kopieren und suchen |
| `CE_NO_GUTTER` | keine Zeilennummern |
| `CE_NO_FRAME` | kein Rahmen |
| `CE_NO_FIND` | keine Suchleiste |
| `CE_NO_LINE` | die aktuelle Zeile ist nicht hervorgehoben |
| `CE_MARKS` | behält die Spalte für [Fehlermarken](#fehler-und-warnungen-anzeigen), auch wenn es keine gibt |
| `CE_BREAKPOINTS` | eine Spalte für [Haltepunkte](#haltepunkte-und-die-zeile-des-debuggers) |
| `CE_FOLDS` | behält die Spalte zum [Falten](#teile-des-codes-falten), auch wenn es nichts zu falten gibt |

### Suchen und ersetzen

Strg+F öffnet die Suchleiste, Strg+H die Leiste mit Ersetzen. Gesucht wird schon beim Tippen. Auf Wunsch zählen
Groß- und Kleinschreibung oder nur ganze Wörter. „Alle ersetzen“ ist ein einziger Schritt für das Rückgängigmachen.

Aus einem Menü öffnest du die Leiste mit `ui.code_find(id, query, replace)`:

| Argument | Bedeutung |
|---|---|
| `id` | der Editor |
| `query` | der gesuchte Text |
| `replace` | `true` zeigt auch die Zeile zum Ersetzen |

### Tasten des Code-Editors

| Tasten | Was sie tun |
|---|---|
| Enter | neue Zeile mit demselben Einzug. Nach einer öffnenden Klammer ist er eine Stufe tiefer, und die schließende von `{}` bekommt eine eigene Zeile. |
| eine schließende Klammer in einer leeren Zeile | rückt eine Stufe aus |
| Tab / Umschalt+Tab | die ausgewählten Zeilen ein- oder ausrücken |
| Pos1 | erstes Zeichen der Zeile, das nicht leer ist, danach Spalte 0 |
| Strg+/ | Zeilenkommentare ein oder aus |
| Alt+Oben / Alt+Unten | die Zeilen verschieben |
| Strg+C / X ohne Auswahl | die ganze Zeile kopieren oder ausschneiden |
| F3 / Umschalt+F3, im Suchfeld auch Enter / Umschalt+Enter | nächster, voriger Treffer |

### Farben und Schriftgröße

| Aufruf | Was er tut |
|---|---|
| `ui.code_theme()` | die Farben, die der Oberfläche folgen: helle oder dunkle Syntaxfarben auf den Farben eines Textfelds |
| `ui.code_theme_set(Some(CodeTheme::dark()))` | legt die Farben fest, hier auf dunkel |
| `ui.code_font_size(pt)` | die Größe der Schrift. Standard sind 10 pt. |

Bei hohem Kontrast nimmt der Editor die wenigen Farben des Systemschemas, Schlüsselwörter stehen fett.

## Fehler und Warnungen anzeigen

Die Meldung eines Compilers oder Prüfers heißt Diagnose. Sie gehört zum Dokument. Dieses Beispiel prüft ein Skript
([Kapitel 29](29-scripts.md)) nach jeder Änderung:

```rust
if ui.code_editor(ID_CODE, &mut self.code, &self.hl, CE_MARKS) & EV_ACT != 0 {
    let d: Vec<Diag> = script::check(&self.code.text()).iter()
        .map(|x| Diag::new(x.line as usize, x.col as usize, x.end_col as usize,
                           if x.error { DIAG_ERROR } else { DIAG_WARNING }, &x.msg))
        .collect();
    self.code.set_diagnostics(&d);
    ui.repass();                       // der Editor hat in diesem Durchlauf noch die alten gezeichnet
}
```

Der Editor unterstreicht die Stelle mit einer Wellenlinie. Im Rand links vom Text erscheint eine Marke. Wenn der
Mauszeiger auf einem von beiden steht, zeigt ein Tooltip die Meldung („Fehler: …“), die schwerste zuerst.

### Eine Diagnose beschreiben

`Diag::new(line, col, end_col, severity, msg)` markiert einen Teil einer Zeile. `Diag::span` markiert einen Teil,
der über mehrere Zeilen geht.

| Argument | Bedeutung |
|---|---|
| `line`, `col` | wo sie beginnt, ab 1 gezählt, wie Compiler es ausgeben. Eine Spalte ist ein Zeichen, auch ein Tabulator. |
| `end_col` | wo sie endet. Diese Spalte gehört nicht mehr dazu. |
| `severity` | `DIAG_ERROR`, `DIAG_WARNING` oder `DIAG_INFO` |
| `msg` | die Meldung |

Liegt das Ende am Anfang oder davor, ist ein Zeichen markiert. Eine Spalte hinter dem Zeilenende bedeutet das Ende
der Zeile.

> **Achtung:** Die Positionen gehören zu dem Text, der beim Setzen da ist. Wenn du in einem anderen Thread prüfst,
> vergleiche `doc.revision()` vorher und nachher. Verwirf das Ergebnis, wenn sie sich geändert hat.

### Die Meldung in der Statusleiste zeigen

```rust
let st = ui.code_status(ID_CODE);      // st.diags: Fehler / Warnungen / Hinweise, st.diag: am Cursor
if let Some(d) = ui.code_diag(ID_CODE) { self.status = format!("{}:{}: {}", d.line, d.col, d.msg); }
```

F8 setzt den Cursor auf die nächste Diagnose, Umschalt+F8 auf die vorige. Nach der letzten geht es bei der ersten
weiter. Ohne Diagnosen bleibt F8 die Taste des Fensters für die Trennbalken.

### Später prüfen, nicht bei jeder Taste

Diagnosen folgen dem Text, bis du neue setzt. Darum darf eine Prüfung auf eine Tipp-Pause warten, und keine
Wellenlinie rutscht von ihrem Wort. Das gilt für Tippen, Enter, Löschen, Einrücken, Kommentare, verschobene Zeilen,
Rückgängig und Wiederholen.

* Text vor einer Änderung behält seinen Platz, Text dahinter verschiebt sich.
* Wird ein Teil des markierten Textes ersetzt, schrumpft die Diagnose auf den Rest. Bleibt nichts übrig,
  verschwindet sie.
* Text, der an ihren Rändern getippt wird, bleibt außerhalb.

Diese Methoden des Dokuments sagen, wo die Diagnosen jetzt stehen:

| Methode | Ergebnis |
|---|---|
| `diagnostics()`, `diagnostic(i)` | alle oder eine, für eine Problemliste |
| `diagnostics_at(pos)` | die an einer Stelle |
| `next_diagnostic(pos, back)` | die nächste Stelle oder die vorige |
| `diagnostic_counts()` | wie viele Fehler, Warnungen und Hinweise |

### Wie die Marken aussehen

| Schwere | Marke |
|---|---|
| Fehler | ein gefüllter Kreis mit einem Kreuz |
| Warnung | ein Dreieck |
| Hinweis | ein „i“ |

Die Formen sind verschieden, damit man sie auch bei hohem Kontrast und mit Farbenblindheit unterscheiden kann. Die
Farben stehen in `CodeTheme::diag`. `code_theme()` nimmt dafür die Farben der Oberfläche für kritisch, Warnung und
Info.

Die Spalte für die Marken ist da, solange das Dokument Diagnosen hat. Mit `CE_MARKS` bleibt sie immer, damit der
Text nicht springt, wenn welche kommen und gehen. Für Screenreader sind die Diagnosen am Cursor ein Eintrag der Art
`K_TEXT` in seiner Zeile.

## Sprachdienste einbauen

Der Editor kann Wörter vervollständigen, sie erklären und zu Definitionen springen. Das hat zwei Seiten:

* **Die Sprache antwortet dem Editor.** Du implementierst den Trait [`CodeAssist`](../../../lib/ui/code_assist.rs). Jede
  Methode hat einen Standard, der nichts anbietet. Schreibe also nur die, die du brauchst.
* **Die App antwortet dem Benutzer.** Zur Definition springen, umbenennen, formatieren und Haltepunkte brauchen
  deine App. Der Editor meldet sie als Ereignisse.

### Wörter vervollständigen und erklären

Das hier gibt dem Editor die Dienste von JFScript für `.jfs`-Dateien:

```rust
struct Jfs;
impl CodeAssist for Jfs {
    fn complete(&mut self, doc: &CodeDoc, at: TextPos, _explicit: bool) -> Option<CompList> {
        let c = script::ls::complete(&doc.text(), doc.flat(at) as u32, &script::ls::CompleteCx::default());
        let items = c.items.into_iter()
            .map(|i| CompItem { label: i.label, detail: i.detail, doc: i.doc, kind: CI_FUNCTION, insert: String::new() })
            .collect();
        Some(CompList { start: doc.unflat(c.start as usize), items })
    }
    fn hover(&mut self, doc: &CodeDoc, at: TextPos) -> Option<String> {
        script::ls::hover(&doc.text(), doc.flat(at) as u32, &script::ls::CompleteCx::default()).map(|h| h.text())
    }
}
```

| Methode | Wann der Editor sie aufruft |
|---|---|
| `complete` | ein Wort oder ein Auslösezeichen wird getippt, oder Strg+Leertaste wird gedrückt (`explicit`) |
| `hover` | der Mauszeiger ruht auf einem Wort, einmal je Wort und Revision |
| `signature` | der Cursor steht in den Klammern eines Aufrufs |
| `triggers` | liefert die Zeichen, die die Liste öffnen. Standard ist `.`. |

Ein Eintrag der Liste (`CompItem`) hat diese Felder:

| Feld | Bedeutung |
|---|---|
| `label` | was die Liste zeigt |
| `detail` | ein kurzer Text daneben, etwa eine Signatur |
| `doc` | eine Beschreibung, steht für den gewählten Eintrag unter den Zeilen |
| `kind` | `CI_FUNCTION`, `CI_METHOD`, `CI_VARIABLE`, `CI_KEYWORD` und andere: ein Abzeichen mit einem Buchstaben in der Farbe dieser Art |
| `insert` | der Text, den er einfügt. Leer heißt: das Label. |

### Auf die Anfragen des Editors antworten

Zeichne den Editor mit `code_editor_with`, das auch die Dienste annimmt. Danach liest du seine Ereignisse:

```rust
ui.next_size(-1, -1);
ui.code_editor_with(ID_CODE, &mut self.code, &Highlighter::jfs(), Some(&mut Jfs), CE_BREAKPOINTS);
for e in ui.code_events(ID_CODE) {
    match e {
        CodeEv::Definition(p) => self.jump_to_definition(p),
        CodeEv::Rename(p) => self.ask_new_name(p),
        CodeEv::Format => {
            if let Ok(f) = script::fmt::format(&self.code.text()) {
                // ein Schritt für das Rückgängigmachen
                if self.code.replace_text(&f, "Formatieren") { self.dirty = true; }
            }
        }
        CodeEv::Breakpoint(line) => self.toggle_breakpoint(line),
        _ => {} // weitere Arten können dazukommen
    }
}
```

| Ereignis | Was der Benutzer getan hat |
|---|---|
| `Definition` | Strg+Klick oder F12 auf einem Wort |
| `Rename` | F2 auf einem Wort |
| `Format` | Umschalt+Alt+F |
| `Breakpoint` | ein Klick in die Spalte der Haltepunkte |

Ein Umbenennen ändert viele Stellen. `apply_edits` macht daraus einen einzigen Schritt für das Rückgängigmachen:

```rust
let edits: Vec<TextEdit> = script::ls::rename(&text, pos, "count")?.iter()
    .map(|e| TextEdit::new(doc.unflat(e.start as usize), doc.unflat(e.end as usize), &e.text)).collect();
doc.apply_edits(&edits, "Umbenennen");
```

### Wie sich die Vervollständigungsliste verhält

Sie öffnet sich beim Tippen eines Wortes, nach einem Zeichen aus `triggers()` und mit Strg+Leertaste. Das passiert
einmal je Wort: Gibt es keine Einträge, bleibt sie zu, bis das Wort endet. Beim Tippen filtert sie. Es bleiben die
Labels, die mit dem Getippten beginnen, und die mit gleicher Groß- und Kleinschreibung stehen vorn.

| Tasten | Was sie tun |
|---|---|
| Oben / Unten, Bild auf / Bild ab | wählen |
| Enter, Tab, ein Klick | fügt den Eintrag als einen Schritt ein. Er ersetzt das Wort von `CompList::start` bis zum Ende des Wortes am Cursor. |
| Enter nach einem ganz ausgeschriebenen Wort | bricht nur die Zeile um |
| Esc | schließt die Liste |

`ui.code_popup_item(id)` und `CodeStatus::popup` sagen, was die Liste zeigt.

### Wie sich Hover-Texte und die Signaturhilfe verhalten

Der Hover-Text teilt sich den Tooltip des Editors mit den Diagnosen und steht unter ihnen. Trenne seine Zeilen mit
`\n`. Lange werden nach 72 Zeichen umbrochen.

Die Signaturhilfe öffnet sich, wenn `(` oder `,` getippt wird, und mit Strg+Umschalt+Leertaste. Sie folgt dem Cursor
und zeigt den aktuellen Parameter fett und unterstrichen. Außerhalb des Aufrufs und mit Esc schließt sie sich.

Liste und Signaturhilfe liegen auf der Popup-Ebene im Fenster. Sie benutzen die Farben des Code-Themes, auch bei
hohem Kontrast.

### Die Popups in einem Skript oder mit dem Screenreader finden

| Eintrag | Was er ist |
|---|---|
| `K_LIST` mit der Id des Editors + 14 | die Vervollständigungsliste |
| `K_LISTITEM` | eine sichtbare Zeile. Die gewählte ist ausgewählt. |
| `K_TEXT` „label – parameter – doc“ | die Signaturhilfe |

Ein Skript findet eine Zeile über Label und Detail: `listitem:"split – s.split(sep, n)"`.

## Haltepunkte und die Zeile des Debuggers

Die Haltepunkte gehören deiner App. Der Editor zeichnet sie und meldet Klicks als `CodeEv::Breakpoint(line)`.

| Aufruf | Was er tut |
|---|---|
| `doc.set_breakpoints(&[(line, BP_ON)])` | setzt alle Haltepunkte. Jeder ist eine Zeile, ab 0 gezählt, und ein Aussehen. |
| `doc.set_exec_line(Some(line))` | markiert die Zeile, in der ein Debugger steht, mit einem Pfeil und der Farbe `CodeTheme::exec_line` |
| `ui.code_reveal(id, line)` | scrollt im nächsten Durchlauf des Editors zu einer Zeile |

| Aussehen | Gezeichnet als |
|---|---|
| `BP_ON` | ein gefüllter Kreis |
| `BP_DISABLED` | ein Ring |
| `BP_COND` | ein Balken über dem Kreis, für einen Haltepunkt mit Bedingung |

Haltepunkte und die Zeile des Debuggers folgen den Änderungen, wie Diagnosen.

`code_reveal` setzt die Zeile in die Mitte, wenn sie nicht zu sehen war, und klappt Falten auf, die sie verbergen.
Den Cursor und den Tastaturfokus lässt es in Ruhe. So zeigt ein Debugger, wo er steht, während seine Werkzeugleiste
die Tastatur behält. `apps/editortest/tests/code_reveal.uis` führt das vor.

## Teile des Codes falten

Die Sprache sagt, welche Zeilen sich wegfalten lassen. Gib dem Dokument die Bereiche, wenn sich der Text geändert
hat:

```rust
if self.folds_rev != Some(self.code.revision()) {
    let f: Vec<(usize, usize)> = script::ls::folding(&self.code.text()).iter()
        .map(|x| (x.line as usize - 1, x.end as usize - 1)).collect();
    self.code.set_fold_ranges(&f);
    self.folds_rev = Some(self.code.revision());
}
```

Ein Bereich ist die erste und die letzte Zeile, ab 0 gezählt. Die erste Zeile bleibt stehen, die danach falten sich
weg. Ein neuer Bereich bleibt gefaltet, wenn er dort beginnt, wo ein gefalteter begann.

Der Benutzer faltet mit einem Klick auf den Winkel hinter den Zeilennummern oder mit Strg+Umschalt+[ und
Strg+Umschalt+]. Aus dem Code klappt `fold_all` alles zu oder auf.

* Der Cursor und die Schritte der Suche überspringen gefaltete Zeilen.
* Ein Kästchen mit „...“ hinter der Zeile klappt sie auf.
* Eine Änderung darin klappt den Bereich auf. Das passiert auch, wenn deine App den Cursor dorthin setzt, mit
  `set_selection` oder Rückgängig.
* Wird der Bereich um den Cursor gefaltet, springt der Cursor in dessen erste Zeile.

## Eine eigene Sprache einfärben

Eine `Grammar` ist eine Liste von Regeln und ein paar Schaltern. Der Editor probiert die Regeln an jeder Stelle
einer Zeile der Reihe nach. Lege sie als `static Grammar` an und übergib sie an `Highlighter::new(&MY_GRAMMAR)`.

| Regel | Was sie trifft |
|---|---|
| `LineComment` | von einem Text bis zum Ende der Zeile |
| `Block` | von einem Anfang bis zu einem Ende, über mehrere Zeilen, auf Wunsch verschachtelt |
| `Str` | einen String, auf Wunsch mit Escapes und über mehrere Zeilen |
| `Words` | Bezeichner aus einer Liste |
| `Number`, `Punct` | Zahlen und einzelne Zeichen |
| `Custom` | alles, was eine Funktion von dir erkennt |

Die Schalter sagen zum Beispiel, dass ein Bezeichner vor `(` eine Funktion ist und ein großgeschriebener ein Typ.

### Sprachen in einer Sprache

| Regel | Wofür sie da ist |
|---|---|
| `Rule::Interp { open, close, start }` | ein String mit Code darin, etwa `${…}` |
| `Rule::Nest { open, close, kind, inner }` | Text zwischen zwei Begrenzern mit eigener Grammatik, etwa ein HTML-Tag. `close` zählt nicht in Strings und Kommentaren der inneren Grammatik. |
| `Rule::Element { name, tag, inner }` | ein Element, dessen Inhalt eine andere Sprache ist, etwa `<script>` |

Der Zustand am Ende einer Zeile enthält auch den Zustand der inneren Grammatik. Platz ist für drei Ebenen: eine
Seite, der Template-String in ihrem Skript und der Code in dessen `${…}`.

`h.line(text, state, &mut tokens)` ist die Engine selbst. Nimm sie für Tests oder eigene Ansichten.

## Was die eingebauten Sprachen einfärben

Die Namen `SY_...` sind die Arten von Tokens. Ein Theme hat für jede eine Farbe.

### JFScript

| Teil | Einzelheiten |
|---|---|
| Wörter | Schlüsselwörter, `true`, `false`, `nil` |
| Zahlen | `1_000`, `0xFF`, `0b101`, `1.5e-3` |
| Kommentare | `//` und `/* */` |
| Strings | Escapes, und `${…}` mit eingefärbtem Code. Die Begrenzer sind `SY_META`, darum gelten ihre Klammern als Paar. |

### JavaScript

Die Grammatik heißt `JAVASCRIPT`.

| Teil | Einzelheiten |
|---|---|
| Schlüsselwörter | nie ein Member nach einem `.`, darum ist `p.catch(..)` ein Aufruf |
| Konstanten | `true`, `null`, `undefined`, `NaN` |
| Strings | mit Escapes |
| reguläre Ausdrücke | `SY_STRING`, nur wo ein Ausdruck beginnen darf. `a / b` bleibt eine Division. |
| Template-Strings | über mehrere Zeilen. Der Code in `${…}` ist eingefärbt, die Begrenzer sind `SY_META`, Klammern darin zählen mit. |
| Zahlen | `1n`, `0x1F`, `1_000` |
| Namen | Aufrufe sind Funktionen, großgeschriebene Namen sind Typen |
| Kommentare | `//` und `/* */` |

### CSS

Die Grammatik heißt `CSS`. Verschachtelte Regeln gehen, und ein minifiziertes Stylesheet bekommt dieselben Farben.

| Teil | Einzelheiten |
|---|---|
| Selektoren | `.class` ist `SY_TYPE`, `#id` ist `SY_CONST`, `:hover` und `::before` sind `SY_META` |
| At-Regeln | `SY_KEYWORD` |
| Eigenschaften | `SY_KEY`, in Blöcken über mehrere Zeilen |
| Werte | Zahlen mit Einheiten und `%`, Farben wie `#fff` (`SY_NUMBER`), Funktionen wie `calc(` und `url(`, `!important` |

### HTML, XML und SVG

Die Grammatik heißt `HTML`.

| Teil | Einzelheiten |
|---|---|
| Tags | über mehrere Zeilen. Namen sind `SY_KEYWORD`, Attribute `SY_KEY`. |
| Werte | `SY_STRING`, mit oder ohne Anführungszeichen |
| `<!DOCTYPE>`, `<?xml?>` | `SY_META` |
| Zeichenreferenzen | `SY_ESCAPE` |
| sonst | Kommentare, CDATA, ein einzelnes `<` ist Text |

`<script>` ist als JavaScript eingefärbt und `<style>` als CSS. Das Ende-Tag beendet sie, egal was noch offen ist,
wie in einem Browser.

### WAT, die Textform von WebAssembly

Die Grammatik heißt `WAT`.

| Teil | Einzelheiten |
|---|---|
| Schlüsselwörter | Felder des Moduls und Blöcke |
| Anweisungen | `SY_FUNC`: `i32.add`, `local.get`, `call` |
| Typen | Werttypen und Referenztypen |
| Namen | `$names` sind `SY_META` |
| sonst | Zahlen, Strings, Kommentare mit `;;` und verschachtelte `(; ;)` |

## Einzelheiten

### Große Dateien

Der Editor layoutet und färbt nur die sichtbaren Zeilen. Er merkt sich, in welchem Zustand jede Zeile beginnt, und
folgt `CodeDoc::changes_since`. Nach einer Änderung färbt er nur so weit neu, bis die alten Zustände wieder stimmen.
100 000 Zeilen scrollen und bearbeiten sich so schnell wie eine kurze Datei.

Das gilt auch mit 13 000 Diagnosen, weil nur die der sichtbaren Zeilen gezeichnet werden. Eine Unterstreichung ist
ein einziger Zeichenbefehl, egal wie lang sie ist. Ohne Bereiche zum Falten ist eine Reihe eine Zeile, und nichts
wird langsamer.

### Sehr lange Zeilen

Minifiziertes JSON und Logs haben oft riesige Zeilen. Der Editor bricht sie nicht um, sie scrollen seitwärts. Von
einer Zeile ab 4 KB zeichnet er nur den sichtbaren Teil.

Für so eine Zeile merkt sich der Editor Zwischenstände ihrer Spalten und Tokens. Nach einer Änderung rechnet er sie
nur in der Nähe neu, von 4 KB vor der Änderung bis dahin, wo die alten Tokens wieder stimmen. Tippen, Cursor
bewegen, Auswählen, Scrollen und Suchen bleiben deutlich unter ein bis zwei Millisekunden je Durchlauf. Das gilt für
100 000 Zeichen und für eine Datei aus einer einzigen Zeile von 1 MB.

Manche Konstrukte schauen weiter als 4 KB voraus, etwa eine Markdown-Hervorhebung, die auf ihr Ende wartet. Sie
stimmen wieder, wenn die ganze Zeile das nächste Mal gefärbt wird. Das passiert, wenn sich ihr Anfangszustand oder
die Grammatik ändert.

### Editoren testen

Der Eintrag eines Code-Editors ist ein Textfeld, darum kann ein Skript seinen Text prüfen. Ab 64 KB enthält er nur
die sichtbaren Zeilen. Der Code-Editor von `apps/editortest` hat die Id 3000:

```uis
expect #3000 text "fn main() {\n    "
click #3000
wait 1000
click #3000
```

> **Tipp:** Setze `wait 1000` zwischen zwei Klicks auf denselben Editor. Sonst zählen sie als Doppelklick.

Diese Tests von `apps/editortest` zeigen, wie es geht:

| Test | Was er abdeckt |
|---|---|
| `apps/editortest/tests/code_bench.uis` | Geschwindigkeit mit 100 000 Zeilen |
| `apps/editortest/tests/code_longline.uis` | sehr lange Zeilen |
| `apps/editortest/tests/code_diag.uis` | Diagnosen: Hover, F8, Änderungen, Prüfen beim Tippen, Bilder |
| `apps/editortest/tests/code_assist.uis` | Vervollständigung und Signaturhilfe. `cmd 906` schaltet die Dienste von JFScript für JFS ein. |
| `apps/editortest/tests/code_ide.uis` | Falten, Haltepunkte und Ereignisse, dazu das Tempo von 80 000 Zeilen mit 10 000 gefalteten Funktionen |
| `--test model` | die Dokumentmodelle, ohne Fenster. In der Gruppe `ide` geht es um die Sprachdienste. |

`editortest --test model` vergleicht außerdem die Tokens von JFScript einzeln mit `script::tokens`. Es prüft Tokens
und Zustände über Zeilen hinweg für die vier Web-Sprachen, und die Zwischenstände einer minifizierten Seite, eines
Skripts und eines Stylesheets.
