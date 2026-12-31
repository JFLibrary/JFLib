# 5. Bedienelemente

Bedienelemente (Widgets) sind die Teile eines Fensters, die man sieht und benutzt: Schaltflächen, Textfelder, Listen,
Schieberegler. In JFLib ist jedes davon eine Methode von `Ui`, die du in jedem Frame aufrufst. Dieses Kapitel ordnet sie
nach Aufgaben. Am Ende kommt der Canvas, ein Bereich, den du selbst zeichnest und steuerst.

| Du möchtest | Lies |
|---|---|
| Text, Schaltflächen und Icons zeigen | [Text und Schaltflächen](#text-und-schaltflächen) |
| etwas auswählen oder eine Zahl einstellen lassen | [Auswahl und Zahlen](#auswahl-und-zahlen) |
| Text eingeben lassen | [Texteingabe](#texteingabe) |
| kopieren und einfügen | [Zwischenablage](#zwischenablage) |
| falsch geschriebene Wörter markieren | [Rechtschreibprüfung](#rechtschreibprüfung) |
| eine Farbe oder einen Winkel wählen lassen | [Farben und besondere Regler](#farben-und-besondere-regler) |
| Tabs, Listen und scrollbare Bereiche bauen | [Tabs, Listen und Scrollbereiche](#tabs-listen-und-scrollbereiche) |
| ein Bild zeigen oder etwas zeichnen | [Bilder und Zeichnen](#bilder-und-zeichnen) |
| ein eigenes Bedienelement bauen | [Canvas](#canvas), [Tastatureingaben für einen Canvas](#tastatureingaben-für-einen-canvas) |

Das kleinste nützliche Beispiel ist eine Schaltfläche, die etwas tut:

```rust
if ui.button(ID_APPLY, "Übernehmen") & EV_ACT != 0 {
    // die Schaltfläche wurde gedrückt
}
```

Ein Widget braucht eine Id. Es gibt `EV_*`-Flags zurück, die sagen, was passiert ist
([Kapitel 3](03-model.md)). Beschriftungen werden kopiert, sie dürfen also aus einem temporären
`String` kommen. Die genauen Signaturen stehen in [API.md](../../API.md), Abschnitte Widgets, Text boxes, Lists und Values.

## Text und Schaltflächen

Eine Zeile mit mehreren Arten von Schaltflächen:

```rust
ui.box_begin(0, BOX_H | BOX_XCENTER, 12);
if ui.accent_button(ID_APPLY, "Übernehmen") & EV_ACT != 0 {
    ui.cmd_run(CMD_RESET, 0); // die Arbeit läuft nach dem Frame in App::command
}
ui.next_flags(ST_DISABLED);
ui.button(ID_APPLY + 1, "Deaktiviert");
ui.next_icon(IC_ADD);
ui.button(ID_APPLY + 2, "Mit Icon");
ui.icon_button(ID_APPLY + 3, IC_SAVE, "Speichern"); // die Beschriftung wird zum Tooltip
ui.cmd_button(CMD_SAVE, ST_ICON_ONLY | ST_SUBTLE);   // Schaltfläche für einen Befehl (Kapitel 6)
ui.tooltip("Speichert das Bild");                     // Tooltip des letzten Widgets
ui.box_end();
```

### Text anzeigen

```rust
ui.heading(1, TS_TITLE, "Einstellungen");
ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, "Ein längerer Text, der umbricht.");
```

Das erste Flag ist der Textstil. Die Größen sind Schriftgröße und Zeilenhöhe in DIP, den Pixeln eines Bildschirms bei
100 %.

| Textstil | Größe | Textstil | Größe |
|---|---|---|---|
| `TS_CAPTION` | 12 / 16 | `TS_TITLE` | 28 / 36 |
| `TS_BODY` | 14 / 20 | `TS_TITLE_LARGE` | 40 / 52 |
| `TS_BODY_STRONG` | 14 / 20 | `TS_DISPLAY` | 68 / 92 |
| `TS_SUBTITLE` | 20 / 28 | | |

Dazu kommen Flags für Farbe, Ausrichtung und lange Texte:

| Flag | Wirkung |
|---|---|
| `TX_SECONDARY`, `TX_TERTIARY` | schwächere Textfarben |
| `TX_ACCENT` | die Akzentfarbe |
| `TX_CENTER`, `TX_RIGHT` | zentriert oder rechtsbündig |
| `TX_WRAP` | bricht an der Breite der Box um |
| `TX_HYPHENATE` | mit `TX_WRAP`: trennt Wörter, die nicht passen, siehe [Kapitel 11](11-styles-and-fonts.md) |
| `TX_ELLIPSIS` | kürzt mit "…". Mit `TX_WRAP` wird an der Höhe aus `next_size` gekürzt. |

`heading(level, style, text)` zeichnet denselben Text als Überschrift. Ebene 1 ist die oberste. Screenreader erkennen ihn
als Überschrift und finden ihn beim Springen von Überschrift zu Überschrift
([Kapitel 19](19-accessibility.md)).

### Die passende Schaltfläche wählen

| Schaltfläche | Einsatz |
|---|---|
| `button(id, label)` | die normale Schaltfläche |
| `accent_button(id, label)` | die wichtigste Aktion, in der Akzentfarbe |
| `icon_button(id, IC_*, label)` | nur ein Icon, die Beschriftung wird zum Tooltip |
| `toggle_button(id, label, &mut v)` | bleibt gedrückt, solange `v` nicht 0 ist |
| `tool_button(id, IC_*, label, &mut sel, mine)` | ein Werkzeug einer Palette, aktiv, wenn `sel` gleich `mine` ist |
| `cmd_button(cmd, ST_*)` | Schaltfläche für einen Befehl, siehe [Kapitel 6](06-commands-and-menus.md) |

### Das Aussehen des nächsten Widgets ändern

Rufe `next_flags` oder `next_icon` vor dem Widget auf. `next_icon(IC_*)` fügt ein Icon hinzu.

| Flag für `next_flags` | Wirkung |
|---|---|
| `ST_DISABLED` | nicht benutzbar |
| `ST_SUBTLE` | transparent, wie in einer Symbolleiste |
| `ST_ACCENT` | die Akzentfarbe |
| `ST_CHECKED` | sieht aktiv aus |
| `ST_LARGE` | Icon-Schaltfläche mit großem Icon über der Beschriftung |
| `ST_COMPACT` | weniger hoch |
| `ST_NOFOCUS` | nicht mit Tab erreichbar |
| `ST_ICON_ONLY` | blendet die Beschriftung aus |

### Tooltip oder Kontextmenü hinzufügen

Diese Aufrufe stehen nach dem Widget und gelten für das letzte.

| Aufruf | Wirkung |
|---|---|
| `tooltip(s)` | zeigt einen Tooltip |
| `tooltip_part(s, part)` | ein Tooltip für einen Teil, etwa ein Objekt auf einem Canvas. Die Wartezeit beginnt neu, wenn sich `part` ändert. |
| `context_menu(menu)` | öffnet ein Menü beim Rechtsklick |

### Icons, Linien und Fortschritt

| Aufruf | Zeigt |
|---|---|
| `icon(IC_*, size_dip)` | ein Icon |
| `separator()` | eine Trennlinie |
| `progress(id, v, max)` | einen Fortschrittsbalken |

## Auswahl und Zahlen

```rust
const RG_SIZE: Range = Range::new(1, 100, 1, 0);     // Minimum, Maximum, Schritt, Flags

ui.checkbox(ID_SHOW, "Anzeigen", &mut self.show);
for (k, label) in ["Rot", "Grün", "Blau"].iter().enumerate() {
    ui.radio(ID_MODE + k as u32, label, &mut self.mode, k as i32);
}
ui.switch(ID_SHOW + 1, "WLAN", &mut self.wlan);
ui.next_size(200, 0);
if ui.slider(ID_SIZE, &mut self.size, &RG_SIZE) & EV_COMMIT != 0 {
    // losgelassen: ein guter Moment für aufwendige Arbeit
}
ui.number_box(ID_SIZE + 1, &mut self.size, &RG_SIZE);
```

Jedes dieser Widgets ändert deine Variable selbst. Eine `Range` kann diese Flags haben:

| Flag | Wirkung |
|---|---|
| `RG_VERT` | ein senkrechter Regler. Er braucht eine Höhe: `next_size(60, 100)`. |
| `RG_TICKS` | Teilstriche |
| `RG_TIP` | zeigt den Wert beim Ziehen |

### Zahlen mit Nachkommastellen

`slider_f` und `number_box_f` arbeiten mit einem `f64` und einer `RangeF`:

```rust
const RF_ZOOM: RangeF = RangeF::new(10.0, 800.0, 0.0, 1, 0);  // Minimum, Maximum, Schritt, Nachkommastellen, Flags

ui.next_size(200, 0);
ui.slider_f(ID_ZOOM, &mut self.zoom, &RF_ZOOM);
ui.number_box_f(ID_ZOOM + 1, &mut self.zoom, &RF_ZOOM);
```

Was mit einer eingetippten Zahl passiert:

| Widget | Eingetippte Zahl |
|---|---|
| `number_box` | wird nur auf den Bereich begrenzt |
| `number_box_f` | rastet auch auf den Schritt ein, wie bei `slider_f` |
| `number_box_f` mit `RG_FREE` | behält ihren Wert, 82 bleibt also 82. Der Schritt gilt nur für die Tasten und beim Ziehen eines Reglers. |

Die Stufen sind die Vielfachen des Schritts und das Minimum. Ein Bereich von 1 bis 600 in Zehnerschritten ergibt 1, 10,
20 und so weiter. Bei Schritt 0 rastet nichts ein.

`ui.fmt_f64(v, decimals)` und `ui.parse_f64(s)` machen aus Zahlen Text und umgekehrt. Sie benutzen das Dezimaltrennzeichen
der UI, im Standard `,`. `set_decimal_sep` ändert es.

## Texteingabe

```rust
let ev = ui.textbox(ID_NAME, Some("Name"), &mut self.name, 256);
if ev & EV_COMMIT != 0 {
    // Enter wurde gedrückt, oder das Feld hat den Fokus verloren
}
```

| Argument | Bedeutung |
|---|---|
| `id` | die Id des Textfelds |
| `placeholder` | der Text, den ein leeres Feld zeigt, oder `None` |
| `buf` | dein `String` |
| `cap_flags` | die Kapazität in Bytes, kombiniert mit `TB_*`-Flags. Sie belegt die Bits 0..22, die Grenze ist also 8 MB. |

`EV_ACT` heißt, dass sich der Text geändert hat. `EV_COMMIT` heißt, dass die Eingabe fertig ist: durch Enter, durch Esc
oder weil der Fokus weitergegangen ist.

| Flag | Wirkung |
|---|---|
| `TB_PASSWORD` | verbirgt den Text |
| `TB_READONLY` | lässt sich markieren und kopieren, aber nicht ändern |
| `TB_DIGITS` | nur Ziffern |
| `TB_SIGNED`, `TB_DECIMAL` | mit `TB_DIGITS`: auch ein Minuszeichen, auch ein Dezimaltrennzeichen |
| `TB_MULTI` | mehrere Zeilen. Gib dem Feld mit `next_size` eine Höhe. |
| `TB_WRAP` | mit `TB_MULTI`: bricht lange Zeilen um |
| `TB_HYPHENATE` | mit `TB_WRAP`: Silbentrennung, siehe [Kapitel 11](11-styles-and-fonts.md) |
| `TB_SPELL` | [Rechtschreibprüfung](#rechtschreibprüfung) |

Für formatierten Text mit Fettschrift, Listen und Links oder für Quelltext mit Syntaxhervorhebung gibt es die Editoren
`ui.richtext` und `ui.code_editor` ([Kapitel 28](28-text-editors.md)).

### Wie der Cursor läuft und Zeilen umbrechen

Textfelder folgen den Regeln von Unicode 15.0 (UAX #29 und #14). Sie behandeln Text also so, wie man ihn sieht:

| Aktion | Was passiert |
|---|---|
| Pfeiltasten, Entf | arbeiten mit ganzen sichtbaren Zeichen: ein Buchstabe mit Akzent aus zwei Codepoints, eine Emoji-Familie, eine Flagge |
| Rücktaste | löscht eine Emoji-Folge ganz. Bei anderen Zeichen löscht sie den letzten Codepoint. |
| Strg+Pfeil, Doppelklick | arbeiten mit Wörtern. `can't` und `3.14` sind je ein Wort, eine Folge von Satzzeichen ist eine Einheit. |

Zeilen brechen nach Leerzeichen und Bindestrichen um, außerdem zwischen Ideogrammen. Sie brechen nie in einer Zahl oder vor
einer schließenden Klammer um. Ein weicher Trennstrich (U+00AD) ist in der Zeile unsichtbar. Bricht die Zeile dort um,
bekommt sie einen Trennstrich. Das gilt für Textfelder mit Umbruch und für `TX_WRAP`.

Dein eigener Code findet dieselben Funktionen in `text::segment`:

| Funktion | Zweck |
|---|---|
| `graphemes` | die sichtbaren Zeichen |
| `word_bounds`, `word_at` | Wörter |
| `line_breaks`, `wrap_end` | wo eine Zeile umbrechen darf, wo sie endet |
| `wrap_end_hyph` | dasselbe mit weichen Trennstrichen und einem Hook für die Silbentrennung, etwa `spell::Hyphenator::hyphenate` |

### Passwortfelder und Eingabemethoden

Eine Eingabemethode ist die Hilfe des Systems, um zum Beispiel Japanisch oder Chinesisch zu tippen. Ein Feld mit
`TB_PASSWORD` stellt sie auf den Zweck `IP_PASSWORD`, solange es die Tastatur hat. Danach, oder wenn sein Fenster
verschwindet, gilt wieder der alte Zweck. Deine App muss `plat::ime_purpose` nicht aufrufen. Der Test ist
`tests/password.uis` in `viewtest`.

| System | Was `IP_PASSWORD` bewirkt |
|---|---|
| Windows | nimmt die Eingabemethode weg |
| X11 | hält die Tasten von IBus fern, wie GTK |
| Wayland | sagt es dem Compositor |

## Zwischenablage

| Aufruf | Zweck |
|---|---|
| `clip_set`, `clip_get` | Text und andere Formate schreiben und lesen |
| `clip_set_image`, `clip_get_image` | ein Bild schreiben und lesen |

Läufe ohne Fenster haben eine eigene Zwischenablage. Tests fassen deine also nie an.

Unter Android benutzen die Aufrufe den `ClipboardManager` des Systems, mit einigen Grenzen:

* Text und HTML kommen bei anderen Apps an.
* Ein Bild geht als PNG über den Provider `GalleryFiles` der App, der im Manifest steht. Ohne ihn bleiben Bilder in der
  App.
* Die RTF- und DOCX-Formen der Bibliothek bleiben in der App. Sie gelten, solange der Inhalt der Zwischenablage von der
  App stammt.
* Nur die App mit dem Fokus darf die Zwischenablage lesen. Wer direkt nach einem Auswahldialog des Systems einfügt,
  findet sie vielleicht leer vor.

## Rechtschreibprüfung

Ein Textfeld mit `TB_SPELL` unterstreicht falsch geschriebene Wörter mit einer roten Wellenlinie. Das geht mit einer Zeile
und mit `TB_MULTI`:

```rust
ui.textbox(ID_BODY, None, &mut self.body, 4096 | TB_MULTI | TB_WRAP | TB_SPELL);
ui.spell_enable(self.settings.spelling);      // der Schalter für die ganze UI (Standard: an)
ui.spell_language("en-GB");                   // Standard "": die Sprachen des Benutzers
let bad = ui.spell_errors(ID_BODY);           // Byte-Bereiche mit Fehlern, Stand der letzten Prüfung
if let Some(sp) = ui.speller() { sp.add("JFLib"); } // spell::Speller: check, suggest, add, ignore
```

Ein Rechtsklick auf ein markiertes Wort öffnet ein Menü. Die Menütaste und Umschalt+F10 tun das auch, wenn der Cursor im
Wort steht.

| Menüeintrag | Wirkung |
|---|---|
| bis zu fünf Vorschläge | ersetzen das Wort |
| "Zum Wörterbuch hinzufügen" | schreibt das Wort nach `config://spell/<language>.dic`, ein Wort pro Zeile |
| "Ignorieren" | akzeptiert das Wort für diese Sitzung |

Auf Wörtern ohne Markierung öffnet sich weiter das eigene `context_menu()` der App. Das Wort, das gerade getippt wird,
bekommt seine Markierung erst, wenn der Cursor es verlässt. Passwortfelder, schreibgeschützte Felder und Ziffernfelder werden
nie geprüft.

### Mehrere Sprachen und Rich-Text

Ein Rich-Text-Editor mit `RT_SPELL` prüft genauso. Jeder Run, also ein Textstück mit einheitlichem Format, wird in seiner
eigenen Sprache geprüft. Sie steht in `Fmt::lang` als BCP-47-Tag wie `de-DE`, und "" bedeutet die Sprache der UI.

| Aufruf | Zweck |
|---|---|
| `ui.spell_for(tag)` | die Prüfung einer Sprache. Es gibt eine pro Sprache, geladen wie die der UI. |
| `ui.spell_set_for("de", speller)` | benutzt für eine Sprache die eigene Prüfung der App |
| `ui.spell_options(spell::Opts::office())` | überspringt Wörter in GROSSBUCHSTABEN, Wörter mit Ziffern und Adressen und markiert doppelte Wörter |
| `spell::AutoCorrect` | korrigiert beim Tippen |

### Woher die Wörterbücher kommen

Die Crate `spell` fragt zuerst die Prüfung des Systems. Kennt sie die Sprache nicht, liest die Bibliothek selbst
Hunspell-Wörterbücher.

| System | Prüfung des Systems | Ordner des Systems mit Hunspell-Wörterbüchern |
|---|---|---|
| Windows | `ISpellChecker` | `DICPATH` |
| macOS | `NSSpellChecker` | `DICPATH`, `~/Library/Spelling` |
| iOS | `UITextChecker` | `DICPATH` |
| Linux | keine | `DICPATH`, `~/.local/share/hunspell`, `/usr/share/hunspell` und `myspell` daneben |
| Web, Android | keine | keine |

`DICPATH` ist eine Umgebungsvariable mit einer Liste von Ordnern. Danach sucht die Bibliothek auf jedem System in
`config://hunspell` und im eigenen Ordner der App, `apps/NAME/assets/hunspell`. Eine Sprache braucht zwei Dateien, zum
Beispiel `de_DE.aff` und `de_DE.dic`.

`spell_sources(SRC_APP)` beschränkt die Suche auf die Wörterbücher der App. `spell_set(Speller::with_dictionary(..))`
setzt eine eigene Prüfung.

### Geschwindigkeit

* Ergebnisse werden pro Text und pro Wort aufgehoben. Beim Tippen werden also nur neue Wörter geprüft.
* Ein langer Text wird in Portionen von höchstens 6 ms pro Frame geprüft.
* `spell_state()` ist `SPELL_LOADING`, solange ein Wörterbuch im Hintergrund gelesen wird.
* Vorschläge aus Hunspell entstehen in einem Worker-Thread, weil ein langes deutsches Kompositum bis zu einigen Zehntelsekunden
  braucht. Das Menü öffnet sich sofort mit "Vorschläge werden gesucht …" und füllt sich, wenn sie da sind. Die Prüfung von
  Windows antwortet sofort.

### Testen

Läufe ohne Fenster lesen nur `app://hunspell`. Die Wortliste und die ignorierten Wörter bleiben im Speicher, ein Skript
liefert also überall dasselbe Ergebnis. Auch Vorschläge entstehen dort sofort. Mit `ui.spell_suggest_async(true)` sieht ein
Skript das wartende Menü, und `sync` wartet auf den Worker (`apps/spelltest/tests/async.uis`).

Der Leser folgt Hunspell 1.7: Affixe, Komposita, `COMPOUNDRULE` und Regeln zur Groß- und Kleinschreibung. Er wurde mit den
echten Wörterbüchern de_DE, en_US und en_GB und zwölf weiteren verglichen ([ROADMAP_2026.md](../../ROADMAP_2026.md), 4).

| Test | Prüft |
|---|---|
| Skripte von `apps/spelltest` | Markierungen, Menü, Wortliste, Tippen, Sprache |
| `apps/spelltest` mit `--test engine` | die Regeln von Hunspell |
| `apps/spelltest` mit `--compare AFF DIC WORDS [--sug N]` | eine Wortliste mit einem beliebigen Wörterbuch, etwa zum Vergleich mit Hunspell |
| `plattest --test spell` | den echten `ISpellChecker` |

## Farben und besondere Regler

```rust
ui.angle(ID_ANGLE, &mut self.angle, 0);
ui.swatch(ID_COLOR, self.color, false);
ui.color_picker(ID_COLOR + 1, &mut self.color);
```

| Widget | Zweck |
|---|---|
| `angle(id, &mut deg, flags)` | ein Drehregler für einen Winkel |
| `swatch(id, argb, selected)` | ein kleines Feld, das eine Farbe zeigt |
| `color_picker(id, &mut argb)` | eine Farbauswahl |
| `color_picker_ex(id, &mut argb, CP_*)` | die Farbauswahl mit mehr Teilen, siehe unten |
| `color_wheel(id, &mut hsv_or_argb, CW_HSV)` | ein Farbkreis. Mit `CW_HSV` enthält der Slice Farbton, Sättigung und Helligkeit, sonst einen ARGB-Wert. |
| `prop_slider(id, label, &mut v, &range, default)` | eine Zeile wie in paint.net, mit Beschriftung, Regler und Schaltfläche zum Zurücksetzen |
| `prop_slider_f` | dasselbe für ein `f64` |
| `track_slider(id, &mut v, &range, Some(&track))` | ein Regler über einem Farbverlauf: `Track::new(TK_*, &stops)` |
| `pan(id, &mut x, &mut y, thumb, ver, flags)` | wählt einen Punkt auf einem kleinen Bild |

`hsv_to_rgb` und `rgb_to_hsv` rechnen Farben um. Der Farbton steht in Zehntelgrad, Sättigung und Helligkeit gehen von 0
bis 1000.

| Flag für `color_picker_ex` | Ergänzt |
|---|---|
| `CP_ALPHA` | einen Regler für die Transparenz |
| `CP_FIELDS` | Zahlenfelder und ein Feld für den Hex-Wert |
| `CP_PIPETTE` | eine Pipette neben der Vorschau, um eine Farbe irgendwo auf dem Bildschirm aufzunehmen |

Die Pipette gibt es unter Windows, unter X11, über das Screenshot-Portal von Wayland und Flatpak und über den EyeDropper
von Chromium. Sonst wird die Schaltfläche nicht gezeigt. Die aufgenommene Farbe behält den Alphawert. Sie kommt im nächsten
Durchlauf der Farbauswahl als `EV_ACT | EV_COMMIT` an. Ohne die Farbauswahl rufst du `ui.pick_color()` auf
([Kapitel 21](21-desktop-integration.md)).

## Tabs, Listen und Scrollbereiche

Zwei Tabs, der erste mit einer Liste, der zweite mit einem Teil, der sich auf- und zuklappen lässt:

```rust
ui.tabs(ID_TABS, &mut self.tab, &["Allgemein", "Erweitert"]);
if self.tab == 0 {
    ui.next_size(0, 200);
    let (first, end) = ui.list_begin(ID_LIST, &mut self.sel, 1000, 0); // 1000 Zeilen, Standardhöhe
    for i in first..end {                                              // nur die sichtbaren Zeilen
        if ui.list_item(i, &format!("Eintrag {}", i + 1)) & EV_DOUBLE != 0 {
            ui.cmd_run(CMD_OPEN, i as u32);
        }
    }
    let (_ev, _v) = ui.list_end(&mut self.sel);
} else {
    if ui.expander_begin(ID_EXP, "Erweiterte Einstellungen", &mut self.exp) != 0 {
        ui.checkbox(ID_AUTO, "Automatisch speichern", &mut self.auto);
    }
    ui.expander_end();
}
```

`expander_begin(id, header, &mut open)` gibt einen Wert ungleich 0 zurück, wenn du den Inhalt ausgeben musst.
`expander_end()` folgt immer.

### Eine Liste füllen

`list_begin(id, &mut sel, count, row_h)` gibt die sichtbaren Zeilen zurück. Du gibst nur diese aus, eine Liste darf also
beliebig viele Zeilen haben.

| Zeile | So gibst du sie aus |
|---|---|
| ein Text | `list_item(i, label)` |
| andere Widgets | `list_item_begin(i)`, dann die Widgets, dann `list_item_end()` |

Beende die Liste mit `list_end_full(&mut sel)`. Die Funktion gibt ein `ListEnd { ev, sel, drop }` zurück:

| Ereignis | Bedeutung |
|---|---|
| `EV_ACT` | eine andere Zeile ist ausgewählt |
| `EV_DOUBLE` | ein Doppelklick |
| `EV_DRAG` | eine Zeile wurde an eine neue Stelle gezogen, `drop` ist `Some((from, to))` |

Zeilen lassen sich ziehen, wenn du `row_h | LF_REORDER` schreibst. Deine App verschiebt den Eintrag dann selbst, wie es der
Abschnitt "Listen" der Gallery zeigt.

`list_end(&mut sel)` ist die ältere Form. Sie gibt `(EV_*, value)` zurück, mit `from | to << 16` als Wert. Einen Umzug von
oder zu einer Zeile jenseits von 65 535 meldet sie deshalb nicht.

### Einen Bereich scrollbar machen

Setze den Inhalt zwischen `scroll_begin(id, flags)` und `scroll_end()` und gib dem Bereich eine Größe, etwa
`next_size(0, -1)`. Die Flags lassen sich mit den `BOX_*`-Flags kombinieren.

| Flag oder Aufruf | Zweck |
|---|---|
| `SC_V`, `SC_H` | scrollt senkrecht, waagerecht |
| `SC_NOBAR` | keine Bildlaufleisten |
| `scroll_to`, `scroll_pos` | die Position setzen und lesen |
| `scroll_extent` | die Größe des Inhalts |
| `scrollbar(id, &mut pos, content, view, vertical)` | eine einzelne Bildlaufleiste, für einen eigenen Canvas |

### Schnelles Scrollen in einem eigenen Widget

JFLib zeichnet nur, was sich geändert hat. Es teilt das Fenster in Zellen von 32 × 32 px, bildet einen Hash der Befehle in
jeder Zelle und vergleicht ihn mit dem letzten Frame. Die geänderten Zellen heißen Dirty Regions.

Hat sich nur der Inhalt eines Scrollbereichs bewegt, werden die Pixel **kopiert**, die sichtbar bleiben. Gezeichnet werden nur
der neu sichtbare Streifen und was sich wirklich geändert hat. Das Ergebnis ist Byte für Byte das eines vollen Neuzeichnens.
Scrollbereiche, Listen, Datenansichten, `vlist`, Dokument- und Codeansichten und mehrzeilige Textfelder machen das so.

Ein Widget, das seinen Inhalt an `origin - offset` zeichnet, kann mitmachen:

1. Rufe `ui.scroll_copy_begin(id, ox, oy)` direkt nach seinem `clip_push` auf. `ox` und `oy` sind der Ursprung des Inhalts in
   Pixeln des Fensters, also sein Platz minus die Scrollposition. Sie sind `i64`, für lange Inhalte.
2. Zeichne den Inhalt.
3. Rufe `ui.scroll_copy_end()` vor dem `clip_pop` auf.

| Inhalt | Was passiert |
|---|---|
| Text, Icons, Bilder | werden kopiert |
| runde Ecken, Kreise, Linien, `Draw`-Objekte | werden neu gezeichnet, weil der Rasterizer mit absoluten Koordinaten arbeitet |
| was nicht mitwandert, etwa ein feststehender Kopf | wird neu gezeichnet |
| einfarbige Flächen wie Karten und Hintergründe | neu füllen ist billiger als kopieren |

Kopieren kostet Speicherbandbreite. Deshalb misst JFLib für jeden Bereich, ob ein Frame kopiert.

## Bilder und Zeichnen

`image(id, &Rc<Surface>, ver)` zeigt ein Bild in seiner natürlichen Größe oder in der Größe aus `next_size`. Eine `Surface`
ist ein Rechteck aus Pixeln im Speicher. Erhöhe `ver`, wenn sich ihre Pixel ändern, denn der Renderer vergleicht nur diese
Zahl.

### Zwischen den Widgets zeichnen

Du kannst an jeder Stelle eines Frames zeichnen. Diese Linie unter dem letzten Widget ist einen Pixel hoch:

```rust
let r = ui.last_rect();
let c = ui.color(T_ACCENT);
ui.draw_color(c);
ui.draw_rect(r[0], r[1] + r[3] - ui.hair(), r[2], ui.hair());
```

Alle Positionen sind physische Pixel, auf der aktuellen Ebene. Die Farben des Themes liefert `ui.color(T_*)`.

| Aufruf | Zeichnet |
|---|---|
| `draw_color(argb)` | setzt die Farbe für die nächsten Aufrufe |
| `draw_rect`, `draw_rrect`, `draw_frame` | ein Rechteck, ein abgerundetes, nur dessen Rand |
| `draw_text(x, y, s, FONT_* \| size_fx << 8)` | Text |
| `draw_icon(IC_*, x, y, size_fx)` | ein Icon |
| `draw_circle`, `draw_line` | einen Kreis, eine Linie. Sie nehmen Festkommazahlen im Format 24.8, also px × 256. |
| `draw_image(&rc, ver, x, y, w, h)` | ein Bild |
| `draw_clip`, `draw_unclip` | begrenzt das Zeichnen auf ein Rechteck, hebt die Grenze auf |

### Pixel selbst bearbeiten

Ein Malprogramm ändert Pixel direkt. Beginne mit `gfx::Surface::new(w, h, FMT_PARGB)`.

| Werkzeug | Zweck |
|---|---|
| `gfx::Dc` | `fill`, `blit` und `blit_scaled`, mit Clip und Ursprung |
| `gfx::path`, `raster`, `stroke` | geglättete Vektorpfade |
| `gfx::blendmode` | Mischmodi |
| `gfx::tmask` | Auswahlmasken |
| `gfx::flood`, `gfx::gradient` | Füllwerkzeug, Farbverläufe |
| `ui.text` | die Text-Engine (`text::Text`). Sie zeichnet mit `set_font`, `draw` und `measure` Text in jede Surface. |
| `img_core::ops` | dreht, spiegelt, skaliert und schneidet zu |
| `img_core::resample` | ändert die Größe mit Filtern |
| `img_core::xform` | affine Transformationen |

## Canvas

Ein Canvas ist ein Bereich, den du selbst zeichnest und der alle Eingaben von Maus, Stift und Finger bekommt. Nimm ihn für
eine Zeichenfläche, eine Karte, ein Spielbrett oder eine Webseite.

`canvas(id, Some(draw), user, version)` nimmt ein Objekt, das `ui::Draw` implementiert. Der Renderer ruft es auf, wenn der
Bereich gezeichnet werden muss:

```rust
struct Board {
    img: RefCell<gfx::Surface>,
}

impl Draw for Board {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        g.dc.set_color(0xFFFF_FFFF);
        g.dc.fill(g.sf, r[0], r[1], r[2], r[3]);
        g.dc.blit(g.sf, &self.img.borrow(), r[0], r[1]);
        g.dc.set_color(0xFF00_78D4);
        g.shapes().stroke_rrect(r[0] + 4, r[1] + 4, r[2] - 8, r[3] - 8, 6, 2);
    }
}
```

In `frame` platzierst du den Canvas und reagierst auf seine Eingaben. Hier wird mit der linken Maustaste gemalt:

```rust
// in frame (board: Rc<Board>, board_ver: u32):
ui.next_size(320, 200);
let d: DrawRef = self.board.clone();
let inp = ui.canvas(ID_CANVAS, Some(d), 0, self.board_ver).clone();
let news = inp.pressed != 0 || inp.pts.len() > 1; // ein Druck oder Punkte neben dem letzten bekannten
if news && inp.ev & EV_HELD != 0 && inp.btn & (1 << BTN_LEFT) != 0 {
    let mut img = self.board.img.borrow_mut();
    let mut dc = gfx::Dc::new(img.w, img.h);
    dc.set_color(self.color);
    for p in &inp.pts {                       // jeder Punkt der Bewegung seit dem letzten Frame
        dc.fill(&mut img, p[0] - 2, p[1] - 2, 5, 5);
    }
    self.board_ver += 1; // der Inhalt hat sich geändert: der Canvas muss neu gezeichnet werden
    ui.repass();         // ... in diesem Frame (sein Befehl trägt noch die alte Version)
}
```

1. `ui.canvas` leiht sich `ui` aus (ein Borrow). Klone die Eingabe, bevor du weitere Methoden von `ui` aufrufst.
2. Die Version sagt dem Renderer, dass sich der Inhalt geändert hat. Erhöhe sie nach jeder Änderung.
3. `ui.repass()` führt die Frame-Funktion noch einmal aus, damit die neue Version sofort gilt.
4. In diesem zweiten Durchlauf ist die Taste noch gedrückt, aber es gibt nichts Neues. `news` ist dann falsch, und die
   Durchläufe enden.

`canvas_damage(id, x, y, w, h)` zeichnet einen Teil neu, ohne dass sich die Version ändert.

### Regeln für das Draw-Objekt

`draw` bekommt ein `Gfx` und das Rechteck des Widgets. Der Clip, also der Bereich, in dem gemalt werden darf, ist schon
gesetzt.

| Teil von `Gfx` | Zweck |
|---|---|
| `g.dc` | der Zeichenkontext |
| `g.sf` | die Surface, auf die gezeichnet wird |
| `g.shapes()` | geglättete abgerundete Rechtecke, Kreise und Linien |

Auch die Text-Engine ist dabei, als `g.text`.

* Zeichne dieselben Pixel, egal wie der Clip aussieht. Er kann nur ein Teil des Widgets sein: ein Dirty Rectangle, also ein
  geändertes Rechteck, oder ein Streifen von Zeilen.
* `draw` läuft immer im UI-Thread. Ist viel neu zu zeichnen, laufen die anderen Befehle in mehreren Threads
  ([Kapitel 9](09-threads.md)).
* Teile die Daten mit deiner App über `Rc`, `RefCell` oder `Cell`.

### Maus und Stift lesen

`UiInput` enthält die Eingaben des Canvas. Alle Positionen sind relativ zu ihm.

| Feld | Bedeutung |
|---|---|
| `x`, `y` | der Mauszeiger |
| `press_x`, `press_y` | wo die Taste gedrückt wurde |
| `btn`, `pressed`, `released` | Tasten gehalten, gerade gedrückt, gerade losgelassen. Jede ist das Bit `1 << BTN_*`. |
| `pts` | alle Punkte der Bewegung seit dem letzten Frame |
| `wheel_x`, `wheel_y` | [das Mausrad](#mit-mausrad-und-touchpad-scrollen) |
| `mods` | Umschalt, Strg, Alt und so weiter |
| `key` | die erste Taste, die niemand verbraucht hat |
| `pressure`, `ppress` | Druck des Stifts, jetzt und für jeden Punkt der Bewegung |
| `ptype` | Maus, Stift, Radierer oder Finger |
| `tilt_x`, `tilt_y` | Neigung des Stifts |

### Mit Mausrad und Touchpad scrollen

Ein Mausrad dreht sich in Rasten. Ein Touchpad, ein Trackpad oder ein hochauflösendes Rad scrollt in Pixeln, dann ist
`wheel_precise` gesetzt. Behandle beides:

```rust
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
if inp.wheel_precise {
    self.page.scroll_px(inp.wheel_px_x, -inp.wheel_px_y);        // ein Touchpad: sofort
} else if inp.wheel_x != 0 || inp.wheel_y != 0 {
    let (line, page) = (self.page.line_px(), self.page.height_px());
    let dy = -inp.wheel_y * ui.wheel_notch_px(line, page, false) / 120; // eine Seite: WHEEL_PAGE
    let dx = inp.wheel_x * ui.wheel_notch_px(line, page, true) / 120;
    self.page.scroll_smooth(dx, dy);
}
```

| Feld oder Aufruf | Bedeutung |
|---|---|
| `wheel_x`, `wheel_y` | Rasten, je 120. Nach oben und nach rechts ist positiv. |
| `wheel_px_x`, `wheel_px_y` | die Drehung in physischen Pixeln, bei einem genauen Gerät. Nach oben und nach rechts ist positiv. Scrolle sofort um diesen Wert, ohne weiches Scrollen. |
| `ui.wheel_lines()` | wie viele Zeilen eine Raste scrollt. `plat::WHEEL_PAGE` steht für eine Seite. |
| `ui.wheel_chars()` | wie viele Zeichen eine Raste seitwärts scrollt |
| `ui.wheel_notch_px(line_px, page_px, horizontal)` | dasselbe in Pixeln, für die Zeilen deiner Ansicht |

Eine genaue Drehung setzt auch `wheel_x` und `wheel_y`. Was von einem Bruchteil übrig bleibt, zählt bei der nächsten Drehung
mit.

Die Zahl der Zeilen ist eine Einstellung im System. Ihre Änderung erreicht die App als `UIC_SETTINGS`.

| System | Woher die Zahl der Zeilen kommt |
|---|---|
| Windows | die Mauseinstellungen (`SPI_GETWHEELSCROLLLINES`) |
| KDE | `WheelScrollLines` |
| sonst und ohne Fenster | 3 |

Auch die Ansichten der Bibliothek folgen ihr. In Scrollbereichen, Listen und Dokumenten ist eine Zeile `WHEEL_LINE_DIP`,
also 16 DIP. Eine Raste mit drei Zeilen scrollt damit 48 DIP. Textfelder, Editoren und das Terminal nehmen die Höhe ihrer
eigenen Zeilen.

### Was jedes System für ein Touchpad meldet

| System | Meldung |
|---|---|
| macOS und iPad (Trackpad), Wayland (Finger), Android ab 14 (Touchpad) | Pixel, `plat::WHEEL_PIXELS` |
| Windows (Präzisions-Touchpad, hochauflösendes Rad) | feine Schritte der 120, `plat::WHEEL_FINE` |
| Wayland, Android (hochauflösendes Rad) | dieselben feinen Schritte |
| X11 | nur Rasten. Das weiche Scrollen über XInput 2 wird noch nicht gelesen. |
| Browser | 120 pro Raste |

Eine Drehung unter Windows gilt als fein, wenn sie von einem Touchpad kommt oder kein Vielfaches von 120 ist. JFLib macht
daraus Pixel: 120 sind `wheel_lines()` Zeilen zu 16 DIP. Chromium nimmt 100/3 DIP pro Zeile. Ein Browser, der dessen Wege
will, multipliziert die Pixel von Windows mit 25/12.

Ein Testskript spielt das alles ab ([Kapitel 12](12-testing.md)). `viewtest` und `gallery` haben je ein Beispiel,
`tests/wheel.uis`.

```uis
# ein Touchpad unter Windows
wheel #101 -30 fine

# ein Trackpad: 24 nach unten, 10 nach rechts
wheel #101 -24 10 pixels

# die Einstellung: 5 Zeilen pro Raste, oder: page
system env jfgui_WHEEL_LINES 5

# sagt es der App
system settings other
```

### Den Mauszeiger festlegen

Ohne dein Zutun zeigt ein Canvas das Fadenkreuz. Wähle eine andere Form, bevor du ihn aufrufst:

```rust
let shape = match css { Css::NotAllowed => CUR_NOT_ALLOWED, Css::Grab => CUR_GRAB, Css::Url(k) => {
    ui.cursor_custom(self.page_cursors[k]); CUR_CUSTOM }, .. };
ui.cursor_next(shape);
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
```

| Weg | Formen |
|---|---|
| `ui.cursor_next(shape)` | jede Form. Sie gilt für die nächste Hit-Box, also einen Canvas, eine Schaltfläche oder ein `hit_rect`, und geht vor den Flags. |
| `next_flags(CUR_* << HB_CURSOR_SHIFT)` | nur die ersten Formen, `CUR_ARROW` bis `CUR_NONE`, und `CUR_CUSTOM`, weil es nur 4 Bits sind |

Der Pfeil `CUR_ARROW` ist 0. Nimm deshalb `HB_CURSOR_SET` zu den Flags dazu, wenn du den Pfeil meinst und nicht das
Fadenkreuz. Der Mauszeiger einer Webseite hängt davon ab, was unter ihm liegt. Setze ihn also in jedem Frame.

Neben den üblichen Formen gibt es die der CSS-Eigenschaft `cursor` (`CUR_X0` bis `CUR_X_END`):

| Gruppe | Formen |
|---|---|
| Nicht möglich, Hilfe, beschäftigt | `CUR_NOT_ALLOWED`, `CUR_NO_DROP`, `CUR_HELP`, `CUR_PROGRESS` |
| Hand | `CUR_GRAB`, `CUR_GRABBING` |
| Zoom | `CUR_ZOOM_IN`, `CUR_ZOOM_OUT` |
| Tabellen und Text | `CUR_CELL`, `CUR_VTEXT` |
| Link, Kopie, Menü | `CUR_ALIAS`, `CUR_COPY`, `CUR_CONTEXT_MENU` |
| Scrollen und Spalten | `CUR_ALL_SCROLL`, `CUR_COL_RESIZE`, `CUR_ROW_RESIZE` |
| Kanten | `CUR_SIZE_N`, `CUR_SIZE_S`, `CUR_SIZE_E`, `CUR_SIZE_W` |
| Ecken | `CUR_SIZE_NE`, `CUR_SIZE_NW`, `CUR_SIZE_SE`, `CUR_SIZE_SW` |

Du kannst einen Mauszeiger auch selbst zeichnen, etwa das Bild aus `cursor: url(..)` einer Seite:

| Aufruf | Zweck |
|---|---|
| `ui.cursor_new(draw, w, h, hot)` | erstellt einen Mauszeiger und gibt sein Handle zurück. `hot` ist der Punkt, der klickt. Höchstens 32 sind möglich. |
| `ui.cursor_custom(handle)` | der Mauszeiger, den `CUR_CUSTOM` ab jetzt zeigt |
| `ui.cursor_replace(handle, draw, w, h, hot)` | zeichnet ihn unter demselben Handle neu |
| `ui.cursor_free(handle)` | gibt den Platz zurück |
| `ui.cursor_at(x, y)` | die Form an einem Punkt (px) im letzten Durchlauf |

Das Beispiel ist `tests/cursors.uis` in `apps/viewtest`. Nicht jedes System hat jede Form, siehe
[Mauszeiger der Systeme](#mauszeiger-der-systeme).

### Zoomen und verschieben, ohne neu zu zeichnen

Eine große Karte oder ein großes Bild bei jedem Schritt eines Zooms zu zeichnen ist teuer. Mit `ui.canvas_gpu` sagst du der
Bibliothek, was der Canvas zeigt. Solange sich nur die Ansicht bewegt und der Inhalt gleich bleibt, verschiebt und skaliert
die Grafikkarte dann Kacheln, die einmal gezeichnet wurden.

Rufe `ui.canvas_gpu(CanvasDesc { .. })` direkt nach dem Canvas auf:

| Feld von `CanvasDesc` | Bedeutung |
|---|---|
| `id`, `name` | die Id und ein Name |
| `rect` | das Rechteck im Fenster, das der Inhalt füllt |
| `view` | die `CanvasView { scale, ox, oy }`. Die Pixel des Fensters sind o + Inhalt × scale. |
| `ver` | die Version von allem, was der Inhalt zeigt |
| `content` | ein `Rc<dyn CanvasContent>` |
| `gpu` | was die GPU tun darf, siehe unten |
| `exact_pan` | das Bild hängt nicht vom Ort ab, verschobene Pixel müssen also genau stimmen |

`CanvasContent` hat eine Funktion, `draw_view(g, view, rect)`. Sie zeichnet den Inhalt durch eine beliebige Ansicht, deckend,
und malt dasselbe wie dein `Draw` bei dieser Ansicht.

| `gpu` | Wirkung |
|---|---|
| `CanvasGpu::Pan` | nur verschieben, um ganze Pixel bei gleichem Maßstab. Genau, wenn das Raster nicht vom Ort abhängt. |
| `CanvasGpu::Zoom` | skaliert die Kacheln auch während eines Zooms, das sieht kurz weich aus |
| `CanvasGpu::Cpu` | benutzt nie die GPU |

* Die Kacheln sind Texturen von 256 x 256 px, mit einem festen Speicherbudget.
* Einen Moment nach der letzten Bewegung zeichnet die CPU das Bild. In Ruhe ist es Byte für Byte das Bild ohne GPU.
* `ui.canvas_gpu_damage(id, r)` meldet ein Rechteck des Inhalts, das sich geändert hat.
* Auswahl, Griffe und alles andere, was du nach dem Canvas aufzeichnest, bleiben normale Befehle darüber.
* Ohne GPU, auf anderen Zielen und in Läufen ohne Fenster tut der Aufruf nichts. Der Code ist derselbe, und dein `Draw`
  malt jeden Frame.
* Solange ein Canvas so gezeigt wird, fehlt seine Ansicht in `ui.fb()`. Rufe vorher `ui.gpu_settle()` auf, außerhalb eines
  Durchlaufs.

`image_view` (`ImageViewState::gpu`) und `diagram` (`DiagramState::gpu`) machen das alles selbst. Einzelheiten und Zahlen
stehen in [GPU.md](../../GPU.md), "Leinwände".

## Tastatureingaben für einen Canvas

Eine Webseite, ein Terminal oder ein Emulator braucht die Tastatur für sich. Mit dem Flag `HB_KEYS` gehört jede Taste dem
Canvas, solange es den Fokus hat. Ein Klick gibt ihm den Fokus, `ui.focus(id)` ebenso.

```rust
ui.next_flags(HB_KEYS | HB_CURSOR_SET | self.cursor << HB_CURSOR_SHIFT);
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
if inp.ev & EV_FOCUS != 0 {
    loop {
        let k = ui.key_take();
        if k == 0 {
            break;
        }
        if reserved(k) {
            ui.accel_run(k);         // das eigene Tastenkürzel der App
        } else {
            self.page.key_down(k);   // die Engine; was sie nicht braucht, kommt als accel_run(k) zurück
        }
    }
}
```

| Aufruf | Zweck |
|---|---|
| `ui.key_take()` | nimmt die erste unverbrauchte Taste als `VK \| mods << 16`, oder 0, wenn keine mehr da ist |
| `ui.text_take` | nimmt den getippten Text |
| `ui.accel_run(key)` | gibt eine Taste an die Befehlstabelle zurück. Liefert `true`, wenn ein Befehl lief. |

Nimm zuerst die Tasten, die deine App selbst braucht, in einem Browser zum Beispiel Strg+T und Strg+Tab. Im Beispiel
entscheidet das `reserved`.

Was `HB_KEYS` abschaltet, solange der Canvas den Fokus hat:

* die Tastenkürzel der Befehlstabelle und `ui.undo_keys`
* Tab, die Pfeile und F6 der Tastaturnavigation ([Kapitel 27](27-keyboard.md))
* die Aktion von Enter und Leertaste

Ein offenes Popup des Fensters, etwa ein Menü, behält seine Tasten, und `key_take` liefert dann keine. Anders als `HB_TEXT`
bringt das Flag keine Regeln eines Textfelds mit: keine reservierten Tasten, keine Eingabemethode, keine Bildschirmtastatur.
`apps/viewtest` ist so eine Seite (`tests/keys.uis`).

### Jede Taste weitergeben, gedrückt und losgelassen

Eine Webseite will von jedem `keydown` und `keyup` wissen. Nimm dafür `ui.key_event_take()` statt `key_take`. Die Funktion
liefert ein `KeyEvent` nach dem anderen und danach `None`:

```rust
while let Some(k) = ui.key_event_take() {
    if k.down && reserved(k.vk | k.mods << 16) {
        ui.accel_run(k.vk | k.mods << 16);
    } else {
        let key = char::from_u32(k.ch).filter(|_| k.ch != 0);   // None: eine Taste mit Namen ("Enter")
        self.page.key(k.down, k.vk, key, k.dead, k.mods, k.repeat, k.scancode, k.location);
    }
}
```

| Feld | Bedeutung |
|---|---|
| `vk`, `mods` | die Taste und Umschalt, Strg, Alt und so weiter |
| `down`, `repeat` | gedrückt oder losgelassen, und ob das System eine gehaltene Taste wiederholt |
| `code` | der Platz auf der Tastatur als USB-HID-Usage (`plat::KC_*`), gleich auf jeder Plattform und bei jeder Belegung. Siehe [Kapitel 39](39-games.md). |
| `scancode` | der eigene Code der Plattform für den Platz, siehe unten |
| `location` | `KL_LEFT` oder `KL_RIGHT` für die beiden Umschalt-, Strg-, Alt- und Windows-Tasten, `KL_NUMPAD`, sonst `KL_STANDARD` |
| `ch` | das Zeichen der Taste in der Tastaturbelegung des Benutzers, oder 0 |
| `dead` | eine Tottaste wie ´ ^ ~. `ch` ist dann ihr eigenständiges Zeichen. |

`plat::key_code_name(code)` liefert den Namen, den eine Webseite für `code` benutzt. Eine Taste, die du hier nimmst, ist auch
für `key_take` weg. Der Text kommt weiter über `text_take`. Das Loslassen einer Taste löst einen eigenen Durchlauf aus,
solange so ein Canvas den Fokus hat.

### Das Zeichen einer Taste

`ch` berücksichtigt Umschalt, die Feststelltaste und AltGr, aber nicht Strg, Alt und die Windows- oder Super-Taste. Ein
Browser benennt eine Taste genauso, auch wenn Strg gehalten wird und nichts getippt wird. Auf einer deutschen Tastatur, deren
Z auf dem Y der US-Belegung liegt:

| Tasten | `vk` | `ch` |
|---|---|---|
| Strg+Z | `VK_Z` | `'z'` |
| Strg+Umschalt+Z | `VK_Z` | `'Z'` |
| Strg++ | `VK_OEM_PLUS`, das "=" der US-Belegung | `'+'` |
| AltGr+Q | `VK_Q` | `'@'` |
| Enter, Tab, Esc, Rücktaste, Pfeile, F1 | ihr eigener | 0, weil sie kein Zeichen tippen |

| System | Woher `ch` kommt | `scancode` |
|---|---|---|
| Windows | `ToUnicodeEx`, ab Windows 10 1607. Eine wartende Tottaste bleibt für den Text erhalten. | der Scancode, 0xE0.. bei erweiterten Tasten |
| Linux | die Keymap von X11 und Wayland | der evdev-Code |
| macOS | `charactersIgnoringModifiers` | die USB-HID-Usage |
| iOS, Browser | 0 | die USB-HID-Usage |
| Android | das Layout der Hardware-Tastatur (`KeyCharacterMap`) | der evdev-Code. Für eine Taste der Bildschirmtastatur 0, und auch `code` ist dann 0. |

### Eine Eingabemethode in einem eigenen Feld benutzen

Eine Seite kann ein Eingabefeld selbst zeichnen, und jemand will Japanisch oder Chinesisch hineintippen. Dann sagst du der
Bibliothek, wo das Feld ist, und zeichnest den Text, der gerade noch zusammengesetzt wird:

```rust
let want = self.page.focus_editable() && inp.ev & EV_FOCUS != 0;
if want != self.ime_on { self.ime_on = want; ui.ime_enable(want, IP_TEXT); }
if want {
    let c = self.page.caret_rect();                     // px des Fensters
    ui.ime_pos(c[0], c[1], c[3]);
    self.page.set_composition(&ui.ime_preedit());       // zeichnet die Seite an ihrem Cursor
    let typed = ui.text_take(256);                      // fertiger und getippter Text
    self.page.insert_text(&typed);
}
```

1. `ui.ime_enable(true, IP_TEXT)`, wenn das Feld den Fokus bekommt, `ui.ime_enable(false, 0)`, wenn es ihn verliert.
2. `ui.ime_pos(x, y, h)` in jedem Frame, am Textcursor des Felds in Pixeln des Fensters. Die Liste der Kandidaten folgt ihm.
3. `ui.ime_preedit()` liefert den Text in Arbeit und seinen Cursor als Byte-Offset. Er ist leer, wenn nichts zusammengesetzt
   wird. Zeichne ihn unterstrichen am Textcursor. Eine Änderung löst einen Durchlauf aus.
4. Der fertige Text kommt über `text_take`, wie getippter Text.

Weitere Zwecke sind `IP_URL`, `IP_EMAIL`, `IP_NUMBER`, `IP_PHONE` und `IP_SEARCH`. `IP_PASSWORD` wirkt hier wie in einem
[Passwortfeld](#passwortfelder-und-eingabemethoden), auch wenn der Zweck von einem Feld zum nächsten wechselt.

| System | Text in Arbeit |
|---|---|
| Windows | blendet das eigene Fenster der Eingabemethode dafür aus, ihre Liste der Kandidaten bleibt |
| IBus, Wayland | haben kein solches Fenster |
| Android | die Bildschirmtastatur erreicht das Feld auf demselben Weg. Ihr Text in Arbeit ist das Preedit, ihr fertiger Text ist getippter Text. Löschen darüber hinaus und Enter kommen als Tasten. |

Auch die Code- und Rich-Text-Editoren der Bibliothek zeichnen den Text in Arbeit direkt im Text. Ihre Textfelder überlassen
ihn dem Fenster der Eingabemethode. Unter Android bekommen Textfelder und `textbox_surface` stattdessen die Änderungen, die
die Tastatur an ihrem gespiegelten Text macht.

### Tasten in einem Testskript abspielen

| Befehl | Spielt ab |
|---|---|
| `keydown CHORD`, `keyup CHORD` | hält eine Taste und lässt sie los |
| `preedit "text" [CURSOR]` | einen Text in Arbeit |
| `commit "text"` | dessen fertigen Text |

`keydown` kennt diese Optionen:

| Option | Bedeutung |
|---|---|
| `scan N` | der Scancode der Plattform |
| `code N` | die Taste mit der USB-HID-Usage N, mit dem Scancode dieser Plattform dafür |
| `left`, `right`, `numpad` | der Ort der Taste |
| `char "c"`, `char none` | das Zeichen einer anderen Belegung. Ohne diese Option haben die Tasten die Zeichen der US-Belegung. |
| `dead` | eine Tottaste |

Die Tests `keyraw.uis`, `keychar.uis` und `ime.uis` in `apps/viewtest/tests` zeigen sie.

Die eigenen Ereignisse der Plattform tragen das Zeichen und den Ort in `Event::y`. Du liest sie mit `plat::key_y`,
`key_location`, `key_char` und `key_dead`.

## Mauszeiger der Systeme

| System | Vorhandene Formen |
|---|---|
| Wayland mit cursor-shape, Browser | alle |
| macOS | die meisten |
| Windows | not-allowed, help, progress und die Formen zum Ändern der Größe |
| X11 | die seiner Cursor-Schrift, ein paar mehr als Windows |

Einige der fehlenden zeichnet JFLib unter Windows, X11 und Wayland ohne cursor-shape selbst. Das sind grab, grabbing,
zoom-in, zoom-out, cell, vertical-text, alias, copy und context-menu.

* Es sind kleine Bitmaps aus `lib/plat/cursor_art.rs`, einmal pro Größe erstellt. Sie sind so groß wie die Mauszeiger des
  Systems bei der dpi-Zahl des Fensters.
* Sie sind weiß mit schwarzem Rand, wie die von Windows. Unter X11 sind sie schwarz mit weißem Rand, wie in den Themes
  Adwaita und Breeze.
* Ohne die Erweiterung RENDER behält X11 die Formen seiner Cursor-Schrift.

Fehlt eine Form dann immer noch, zeigt das System die aus `plat::cursor_fallback(shape)`. Unter macOS werden Zoom und cell
zum Fadenkreuz und eine Kante zu ihrem Doppelpfeil.
