# 32. Markdown- und HTML-Ansicht, Listen mit unterschiedlich hohen Zeilen

In diesem Kapitel geht es um Inhalte, die länger sind als das Fenster. Die Dokumentansicht zeigt Markdown oder HTML:
Hilfeseiten, Versionshinweise, die Ausgabe eines Chats, Webseiten. Die Liste mit unterschiedlich hohen Zeilen zeigt
viele eigene Einträge, etwa die Nachrichten eines Chats. Wenn alle Zeilen gleich hoch sind, nimm `list_begin` aus
[Kapitel 5](05-widgets.md).

| Du möchtest | Lies |
|---|---|
| eine Hilfeseite oder Versionshinweise zeigen | [Ein Dokument anzeigen](#ein-dokument-anzeigen) |
| wissen, was Benutzer darin tun können | [Lesen mit Maus und Tastatur](#lesen-mit-maus-und-tastatur) |
| wissen, was in einem Dokument stehen darf | [Welches Markdown und HTML geht](#welches-markdown-und-html-geht) |
| Bilder aus dem Netz zeigen | [Bilder anzeigen](#bilder-anzeigen) |
| ein Formular ausfüllen lassen | [Formulare anzeigen](#formulare-anzeigen) |
| eine HTML-Seite gestalten | [Eine Seite mit CSS gestalten](#eine-seite-mit-css-gestalten) |
| eine HTML-Seite aus dem Code ändern | [Eine Seite aus dem Code ändern](#eine-seite-aus-dem-code-ändern) |
| Tausende unterschiedlich hohe Zeilen zeigen | [Eine Liste mit unterschiedlich hohen Zeilen anzeigen](#eine-liste-mit-unterschiedlich-hohen-zeilen-anzeigen) |

## Ein Dokument anzeigen

Halte für jede Ansicht einen `MdViewState` in deiner App. Er merkt sich das Layout, die Bilder, die Position beim
Scrollen und die Auswahl:

```rust
self.help = MdViewState::new();
self.help.base = String::from("app://help/");       // wo relative Bildpfade beginnen
```

Zeichne die Ansicht in jedem Frame mit dem Text und sieh nach, was der Benutzer getan hat:

```rust
ui.next_size(-1, -1);
let ev = ui.markdown_view(ID_HELP, &mut self.help, &self.page, 0);
if let Some(url) = ev.link {                 // ein Klick auf einen Link, Enter auf dem fokussierten
    if url.starts_with("#") { self.go_to(&url) } else { ui.open_url(&url); }
}
self.status = ev.hover.unwrap_or_default();   // der Link unter dem Mauszeiger
```

Du darfst in jedem Frame denselben Text übergeben. Der Zustand merkt sich einen Hash davon, darum wird der Text nur
neu gelesen, wenn er sich ändert.

### Drei Wege, den Inhalt zu übergeben

| Aufruf | Inhalt |
|---|---|
| `ui.markdown_view(id, &mut st, text, flags)` | Markdown |
| `ui.html_view(ID_NOTES, &mut self.notes, &html, MV_NO_FRAME)` | HTML, hier ohne Rahmen |
| `ui.doc_view(id, &mut st, flags)` | was du vorher in den Zustand gelegt hast |

Für `doc_view` füllst du den Zustand einmal mit `st.set_markdown(s)`, `set_html(s)` oder
`set_doc(MdDoc::markdown(s))`. [`MdDoc`](../../../lib/ui/md_doc.rs) ist das Modell eines Dokuments, Blöcke aus
formatiertem Text. Die Ansichten stehen in [`md_view.rs`](../../../lib/ui/md_view.rs).

Die Ansicht ist zum Lesen da. Ändern kann der Benutzer nur die Felder eines Formulars.

### Flags

| Flag | Bedeutung |
|---|---|
| `MV_NO_FRAME` | kein Rahmen um das Dokument |
| `MV_OPEN_LINKS` | die Ansicht öffnet http-, https- und mailto-Links auch mit `open_url` |
| `MV_RTL` | das Dokument läuft von rechts nach links |
| `MV_LTR` | das Dokument läuft von links nach rechts |

### Was die Ansicht meldet

Jeder Aufruf liefert ein `MdEv` mit diesen Feldern:

| Feld | Bedeutung |
|---|---|
| `link` | das Ziel des Links, den der Benutzer aktiviert hat |
| `hover` | das Ziel des Links unter dem Mauszeiger |
| `field` | ein [Formularfeld](#formulare-anzeigen), das sich geändert hat, oder eine einfache Schaltfläche, die gedrückt wurde |
| `submit` | ein Formular, das abgeschickt wurde |
| `click` | das [Element](#das-element-unter-einem-klick-finden) einer HTML-Seite, das angeklickt wurde |

Die Ansicht öffnet nie von sich aus einen Link. Mit `MV_OPEN_LINKS` tut sie es nur nach einem Klick oder Enter des
Benutzers. Es gelten die Regeln von `open_url` für Adressen und die Berechtigung `url` der App.

### Methoden des Zustands

| Methode | Was sie tut |
|---|---|
| `selection()`, `selected_text()`, `selected_html()` | was ausgewählt ist |
| `select_all()` | wählt alles aus |
| `scroll_to_block(i)` | zeigt einen Block |
| `scroll_to_end()` | springt ans Ende und bleibt dort, während das Dokument wächst |

`scroll_to_end` ist für die Ausgabe eines Chats gemacht. Ein Benutzer, der bis ans Ende eines langen Dokuments
scrollt, bekommt dasselbe.

## Lesen mit Maus und Tastatur

| Maus | Was sie tut |
|---|---|
| ziehen | wählt Text aus. An den Rändern scrollt die Ansicht. |
| Umschalt + drücken | erweitert die Auswahl |
| Doppelklick | wählt ein Wort aus |
| Klick auf einen Link | aktiviert ihn |

| Tasten | Was sie tun |
|---|---|
| Oben / Unten | um eine Zeile scrollen |
| Bild auf / Bild ab, Umschalt+Leertaste / Leertaste | um eine Ansicht scrollen |
| Pos1 / Ende | an den Anfang oder das Ende |
| Tab / Umschalt+Tab | gehen durch Links und Felder und scrollen sie in die Ansicht. Nach dem letzten verlässt der Fokus die Ansicht. |
| Enter, Esc | den fokussierten Link aktivieren, ihn loslassen. Der fokussierte Link hat einen Rahmen. |
| Strg+A | alles auswählen |
| Strg+C, Strg+Einfg | als Text und HTML kopieren |

Kopierter Text hat Listenzeichen. Die Zellen einer Tabelle sind durch Tabulatoren getrennt, und ein Bild wird zu
seinem Alternativtext.

## Welches Markdown und HTML geht

### Markdown

Der Parser folgt CommonMark. Dazu kommen von GitHub die Tabellen, Aufgabenlisten, durchgestrichener Text und Links
ohne Klammern.

| Teil | Was geht |
|---|---|
| Überschriften | mit `#` (ATX) oder unterstrichen (Setext) |
| Absätze, Zitate | auch mit Fortsetzungszeilen ohne Zeichen davor |
| Listen | Aufzählungen, Nummern ab jeder Zahl, eng oder locker, Aufgaben mit `[ ]` und `[x]` |
| Code | im Text, in abgegrenzten (fenced) und in eingerückten Blöcken |
| Tabellen | mit Ausrichtung, und `\|` in einer Zelle |
| Hervorhebung | nach den Regeln von CommonMark, und `~~strike~~` |
| Links | direkt, über Verweise, automatisch, und bloße Adressen mit `https://` und `www.` |
| sonst | Bilder, Trennlinien, harte und weiche Umbrüche, Entities, Escapes mit Backslash |
| HTML-Blöcke | werden wie eine HTML-Seite gelesen |
| HTML im Text | `br`, `b`, `i`, `s`, `u`, `code`, `kbd`, `a href`, `img` |

### HTML

Der Parser ist der des Rich-Text-Editors ([Kapitel 28](28-text-editors.md)),
mit Zusätzen:

| Teil | Was geht |
|---|---|
| aus `RichDoc::from_html` | Überschriften `h1` bis `h6`, Absätze, Listen, Zitate, Formate, Farben, Links |
| Linien und Bilder | `hr`, `img` mit Breite und Höhe |
| Code | `pre`, und `code class="language-x"` für die Farben |
| Tabellen | `th`, `thead`, Ausrichtung |
| Formulare | siehe [Formulare anzeigen](#formulare-anzeigen) |

JavaScript führt er nicht aus. An dessen Stelle kann deine App [die Seite ändern](#eine-seite-aus-dem-code-ändern).

## Bilder anzeigen

Normalerweise liest die Ansicht Bilder aus Namen wie `app://` oder `data://` (dem virtuellen Dateisystem, VFS) und
aus Pfaden. Relative Pfade beginnen bei `st.base`. Gelesen wird, wenn das Bild zum ersten Mal zu sehen ist.

> **Hinweis:** Die Ansicht lädt nie etwas aus dem Netz. Stattdessen zeigt sie den Alternativtext in einem Rahmen,
> bis deine App das Bild liefert.

`st.images` legt fest, wer die Bilder liefert:

| Wert | VFS-Namen und Pfade | Adressen mit `http(s)` und `data:` |
|---|---|---|
| `MI_LOCAL` | liest die Ansicht | Alternativtext. Das ist der Standard. |
| `MI_ASK` | liest die Ansicht | liefert deine App |
| `MI_APP` | liefert deine App | liefert deine App |

Nimm `MI_APP` für Seiten aus dem Netz: Dann liest die Ansicht gar keine Datei.

### Bilder aus deiner App liefern

Die Ansicht fragt einmal nach jeder Adresse, die sie layoutet. Hol sie und übergib die Bytes, wenn sie da sind:

```rust
// einmal: st.images = MI_ASK (oder MI_APP); in jedem Frame:
for (addr, bytes) in self.fetched.drain(..) {        // was die Downloads der App gebracht haben
    st.set_image(&addr, bytes.as_deref());           // None: fehlgeschlagen -> der Alternativtext bleibt
}
let ev = ui.html_view(ID_PAGE, &mut st, &self.html, 0);
for addr in st.image_requests() {                    // die Adressen, auf die die Ansicht wartet
    self.start_download(addr);                       // (jede einmal)
}
```

`set_image` dekodiert sofort, SVG mit `img_svg` und alles andere mit `img_core`. Bytes, die es nicht dekodieren
kann, gelten als Fehlschlag. Kommen Bytes außerhalb eines Frames an, rufe `set_image` auf und danach
`ui.invalidate()`.

Bis das Bild da ist, hält ein Rahmen in der Größe aus dem HTML seinen Platz frei. Danach wird der Block neu
layoutet, und der Text, den du siehst, bewegt sich nicht.

## Formulare anzeigen

Ein Formular in HTML wird zu echten Bedienelementen der Bibliothek im Textfluss. Darum gelten für sie Style, hoher
Kontrast, Textgröße, HiDPI und ein gespiegeltes Fenster. Das geht auch in den HTML-Blöcken von Markdown.

```rust
let ev = ui.html_view(ID_PAGE, &mut st, &self.html, 0);
if let Some(i) = ev.field { /* field i changed (or a plain button was pressed) */ }
if let Some(s) = ev.submit {                         // Enter in einem Feld, eine Schaltfläche zum Abschicken
    self.navigate(&s.action, &s.method, &s.fields);
}
```

| Feld von `submit` | Bedeutung |
|---|---|
| `s.action` | die Adresse aus dem Formular, wie sie dort steht |
| `s.method` | `"get"` oder `"post"` |
| `s.fields` | die Paare: `[(name, value)]` |
| `s.button` | die Schaltfläche, die das Formular abgeschickt hat |

### Welche Elemente gehen

| Element | Was unterstützt wird |
|---|---|
| `<form action method>` | das Formular |
| `<input>` für Text | Text und die anderen Textarten, `password` |
| `<input>` zum Auswählen | `checkbox`, `radio` |
| `<input>` als Schaltfläche | `submit`, `image`, `reset`, `button` |
| `<input>` ohne Anzeige | `hidden` |
| `<textarea>`, `<button>` | wie gewohnt |
| `<select>`, `<option>` | eine Wahl je Liste |
| `<label>` | um ein Feld, oder mit `for=` und seiner Id |

Nicht unterstützt sind JavaScript und eine Mehrfachauswahl in einer Liste. Dateifelder werden zu Textfeldern.

### Die Werte lesen und setzen

`doc.forms()` und `doc.fields()` enthalten als `MdForm` und `MdField`, was die Seite sagt: Art (`MF_*`), Name,
erster Wert, Label, Optionen, Größe. Was der Benutzer eingegeben hat, steht im Zustand:

| Methode des Zustands | Was sie tut |
|---|---|
| `field_text(i)`, `field_checked(i)`, `field_selected(i)` | lesen einen Wert. Zu jeder gibt es einen Setter, etwa `set_field_text`. |
| `form_data(form, button)` | die Paare, die ein Browser schicken würde |
| `reset_form(form)` | zurück zu den ersten Werten, wie die Schaltfläche zum Zurücksetzen |

`form_data` enthält benannte, aktive Felder, angekreuzte Kästchen und Optionsfelder und den gewählten Wert einer
Liste. Von den Schaltflächen ist nur die dabei, die abschickt.

### Tasten in einem Formular

| Tasten | Was sie tun |
|---|---|
| Tab / Umschalt+Tab | gehen in Lesereihenfolge durch Links und Felder. Eine Gruppe von Optionsfeldern ist ein einziger Halt: das gewählte. |
| Pfeiltasten | wählen in einer Gruppe von Optionsfeldern |
| Leertaste | schaltet um |
| Enter in einem Textfeld, Kontrollkästchen oder Optionsfeld | schickt das Formular mit seiner ersten Schaltfläche zum Abschicken ab. Ist sie deaktiviert, passiert nichts. |
| Enter / Leertaste auf einer Schaltfläche | drückt sie |
| Esc in einem Textfeld | geht zurück zur Ansicht |
| Bild auf / Bild ab auf einem Feld | scrollt die Ansicht |

Passwortfelder zeigen Punkte und lassen sich nie kopieren. Auch ein Screenreader bekommt nur Punkte, dazu den
Zustand „geschützt“.

## Eine Seite mit CSS gestalten

Die Ansicht kennt eine Teilmenge von CSS. Sie nimmt `<style>`-Elemente für die Medien screen und all,
`style=`-Attribute und verlinkte Stylesheets.

### Verlinkte Stylesheets laden

Die Ansicht liest nichts von sich aus. Den Text eines `<link rel="stylesheet">` holt also deine App:

| Aufruf | Was er tut |
|---|---|
| `doc.sheet_links()` | die Adressen, wie sie dastehen, in der Reihenfolge des Dokuments, jede einmal. Auch die von Links, die ein Skript hinzugefügt hat. |
| `doc.set_sheet(href, Some(css))` | übergibt einen Text. Er zählt an der Stelle, an der sein Link zwischen den `<style>`-Elementen steht, ab dem nächsten Update. |
| `doc.set_sheet(href, None)` | nimmt ihn zurück |

Eine Seite ohne Links kostet nichts.

### Selektoren

Diese Selektoren gelten in Stylesheets und in den [Abfragen](#elemente-finden) deines Codes:

| Selektor | Beispiel |
|---|---|
| Tag, oder alle | `p`, `*` |
| Id, Klasse | `#id`, `.class` |
| Attribut | `[attr]`, `[attr=v]`, auch mit `~=`, `\|=`, `^=`, `$=`, `*=` |
| Nachfahre, Kind | `a b`, `a > b` |
| Liste | `h1, h2` |

Pseudoklassen und Geschwister-Kombinatoren treffen nichts.

Regeln gelten nach Spezifität, dann nach ihrer Reihenfolge im Quelltext. Darüber steht das Attribut `style`, und
`!important` steht über allem.

### Eigenschaften von Text

| Eigenschaft | Hinweise |
|---|---|
| `color`, `background`, `background-color` | ein Link behält die Linkfarbe, außer eine Regel für ihn gibt eine andere |
| `font-weight`, `font-style`, `text-decoration` | wie gewohnt |
| `text-align` | wie gewohnt |
| `white-space: pre` | wie gewohnt |
| `display: none` | blendet das Element aus. Das Attribut `hidden` auch. |
| `font-family` | nur `monospace`, gezeigt wie Code |
| `font-size` | wird gelesen, aber nicht gezeigt |

Die Eigenschaften von Text werden vererbt. `doc.style_of(node)` sagt, was die Regeln einem Element geben, als
`property:value;`, ohne das Geerbte.

### Eigenschaften von Boxen

Blockelemente bekommen eine Box um ihre Blöcke. Das sind `p`, `div`, `h1`, `li`, `table`, `tr` und andere.

Auch Listen (`ul`, `ol`), `nav`, `form` und `body` bekommen eine.

`MdDoc::boxes()` listet sie als `MdBox` auf, und `MdBlock::boxes` nennt die um einen Block.

| Eigenschaft | Hinweise |
|---|---|
| `margin` | oben oder unten ersetzt er den Abstand zwischen Blöcken: `p { margin: 2px 0 }` rückt Absätze eng zusammen |
| `padding` | wächst mit der Textgröße, wie die Außenabstände |
| `border` | die Breite in px, pt, em oder `thin`, `medium`, `thick`. Jeder sichtbare Stil wird als durchgezogene Linie gezeichnet. |
| Hintergrund | liegt unter den Blöcken der Box |

Kurzformen und einzelne Seiten gehen, bei einem Rahmen auch `-width`, `-style` und `-color`.

Auf dem Hintergrund einer Box nimmt Text ohne eigene Farbe eine, die dort lesbar ist. Felder behalten den
Hintergrund des Themes hinter sich. Bei hohem Kontrast fallen die Farben und Hintergründe der Seite weg, und Rahmen
nehmen die Farbe des Textes.

### Was CSS hier nicht tut

* Unbekannte Eigenschaften, At-Regeln wie `@media` und `@import` und die Selektoren von oben, die nichts treffen,
  fallen weg.
* Es gibt kein Layout durch CSS: keine Breiten, Höhen, Floats, kein Flexbox, Grid oder Positionieren, keine
  zusammenfallenden Außenabstände und keine Inline-Boxen.
* Links und rechts bleiben in einem Dokument von rechts nach links, wie sie dastehen.
* Die Textfarben der Seite bleiben, wie sie sind, auch in einem dunklen Theme.

Der Code steht in [`rich_html.rs`](../../../lib/ui/rich_html.rs) unter „Style sheets“.

## Eine Seite aus dem Code ändern

Ein HTML-Dokument behält seinen Baum aus Elementen ([`md_dom.rs`](../../../lib/ui/md_dom.rs)). Du kannst ihn ändern, wie
es ein Skript in einer Webseite tut. Den Host für Skripte bringt die App selbst mit. Markdown-Dokumente haben keine
Elemente.

```rust
let d = st.doc_mut();                             // st: der MdViewState der Ansicht
if let Some(n) = d.select_first("#stand b") {     // Tag, .class, #id, [attr=v], a b, a > b
    d.set_text(n, "3");
}
if let Some(list) = d.by_id("liste") {
    let li = d.create_element("li");
    let t = d.create_text("Neuer Eintrag");
    d.insert(li, None, t);
    let first = d.children(list).first().copied();
    d.insert(list, first, li);                    // vor das erste Kind (None: ans Ende)
}
for n in d.select("p.hinweis") { d.toggle_class(n, "neu"); }
```

Die Ansicht übernimmt die Änderungen in ihrem nächsten Frame. `st.update()` tut es sofort.

Ein Element ist ein `MdNode`, ein Handle, das über Änderungen hinweg gleich bleibt. `raw()` und `MdNode::from_raw`
machen daraus eine Zahl und umgekehrt, für die Objekte eines Skripts. Das Handle eines freigegebenen Knotens zeigt
auf nichts.

### Elemente finden

| Methode | Ergebnis |
|---|---|
| `root()` | das Dokument selbst |
| `by_id(id)` | das Element mit dieser Id, aus einem Index |
| `select(sel)`, `select_first` | alle Treffer eines [Selektors](#selektoren) in der Reihenfolge des Dokuments, oder der erste |
| `select_in(n, sel)` | die Treffer in einem Element |
| `matches(n, sel)` | ob ein Element passt |
| `parent`, `children`, `next_sibling`, `prev_sibling` | die Nachbarn im Baum |
| `field_of(n)` | das Formularfeld eines Elements |

`MdBlock::node`, `MdField::node` und `MdForm::node` führen von einem Block, einem Feld oder einem Formular zu seinem
Element.

### Ein Element lesen

| Methode | Ergebnis |
|---|---|
| `tag(n)` | das Tag. `""` bei einem Text. |
| `attr`, `attrs`, `has_class` | Attribute und Klassen |
| `text_of(n)` | sein ganzer Text, wie `textContent` |
| `inner_html(n)` | sein Inhalt als HTML |
| `alive`, `attached` | ob es den Knoten noch gibt, und ob er im Dokument ist |

### Elemente ändern

| Methode | Was sie tut |
|---|---|
| `set_text`, `set_inner_html(n, html)` | ersetzt den Inhalt |
| `set_attr`, `remove_attr` | Attribute |
| `add_class`, `remove_class`, `toggle_class` | Klassen |
| `create_element`, `create_text` | legt einen Knoten an, der noch nicht im Dokument ist |
| `insert(parent, before, n)` | setzt einen Knoten ins Dokument oder verschiebt ihn |
| `remove(n)` | nimmt einen Knoten heraus und behält ihn |
| `free(n)` | löscht ihn |

### Das Element unter einem Klick finden

`MdEv::click` nennt das Element, das ein Klick auf den Text getroffen hat:

| Der Klick war | Element |
|---|---|
| auf einem Zeichen | das Inline-Element darum, sonst das Element des Blocks |
| neben den Blöcken | die Wurzel des Dokuments |
| das Ende eines Ziehens | keines |
| Enter auf einem Link | das Element des Links |

Das Widget eines Feldes behält seine Klicks und meldet sie als `MdEv::field` oder `submit`. Für jede Stelle im Text
eines Blocks findet `MdDoc::element_at(block, byte)` das Element.

### Was die Ansicht behält

Nach einer Änderung bleibt der Benutzer, wo er war:

* Der Block oben in der Ansicht bleibt dort.
* Die Auswahl und der fokussierte Link wandern mit ihren Blöcken.
* Was der Benutzer getippt, angekreuzt oder gewählt hat, bleibt. Das gilt auch für alles, was deine App gesetzt hat.
  Ein Feld, das niemand angefasst hat, folgt dem Dokument.
* Ein fokussiertes Feld behält den Fokus, wenn Felder davor kommen oder gehen.

Ein neues Dokument, also `set_html` mit einem anderen Text, fängt von vorn an.

## Eine Liste mit unterschiedlich hohen Zeilen anzeigen

Deine App baut nur die Zeilen, nach denen die Liste fragt. Jede Zeile liegt in einer Box, und die Liste misst, wie
hoch sie ist ([`vlist.rs`](../../../lib/ui/vlist.rs)). Sonst arbeitet sie wie `list_begin`.

```rust
// einmal: self.vl = VListState::new();
ui.next_size(-1, -1);
let (first, end) = ui.vlist_begin(ID_LOG, &mut self.vl, self.msgs.len());
for i in first..end {
    ui.vlist_item_begin(i);                      // die Box der Zeile (BOX_V, so breit wie die Liste)
    ui.text(TS_BODY_STRONG, &self.msgs[i].from);
    ui.text(TS_BODY | TX_WRAP, &self.msgs[i].text);
    ui.vlist_item_end();                         // gemessen: die Zeilen darunter folgen ihr
}
let ev = ui.vlist_end(&mut self.vl);
```

| Ergebnis von `vlist_end` | Bedeutung |
|---|---|
| `EV_ACT` | die Auswahl hat sich geändert |
| `EV_DOUBLE` | Enter oder ein Doppelklick |

### Zeilen einfügen und entfernen

Sag der Liste, wenn Zeilen kommen oder gehen. Dann bleibt die Ansicht, wo sie ist, und die Auswahl bleibt auf ihrer
Zeile. Hier kommen oben ältere Nachrichten dazu:

```rust
self.msgs.splice(0..0, older);
self.vl.insert(0, n);
```

| Methode | Was sie tut |
|---|---|
| `insert(at, n)`, `remove(at, n)` | n Zeilen sind an dieser Stelle dazugekommen oder verschwunden |
| `invalidate(i)`, `invalidate_all()` | eine Zeile oder alle neu messen |
| `set_height(i, dip)` | gibt die Höhe einer Zeile vor, sodass sie nicht gemessen wird |

Eine Zeile mit geändertem Inhalt wird neu gemessen, wenn sie das nächste Mal gebaut wird. `invalidate` brauchst du
nur, um das zu erzwingen.

### Aus dem Code scrollen

| Methode | Was sie tut |
|---|---|
| `reveal(i)` | scrollt eine Zeile ganz in die Ansicht, genau erst, wenn die Zeilen auf dem Weg gemessen sind |
| `scroll_to(i)` | zeigt eine Zeile ganz oben |
| `first_visible()` | die erste sichtbare Zeile und wie viele Pixel davon oben hinausgescrollt sind |
| `scroll_pos()`, `set_scroll_pos(px)` | die Position in Pixeln |
| `total_height()` | die Höhe aller Zeilen |

### Tasten, Maus und Einträge

| Eingabe | Was sie tut |
|---|---|
| Oben / Unten, Bild auf / Bild ab, Pos1 / Ende | bewegen die Auswahl und scrollen sie in die Ansicht |
| Enter | meldet `EV_DOUBLE` |
| Mausrad, Bildlaufleiste | scrollt weich, lässt sich ziehen |

| Eintrag | Wert |
|---|---|
| `K_LIST` | die Auswahl. Der größte Wert ist die Zahl der Zeilen. |
| `K_LISTITEM` | einer je Zeile, mit der Id `id + 1 + i` |

### Wie die Höhen verwaltet werden

Zeilen, die noch nicht gemessen sind, zählen mit `estimate`, in DIP (Pixel bei einer Anzeigeskalierung von 100 %).
Standard sind zuerst 40 DIP und dann der Mittelwert der gemessenen Zeilen. Die erste sichtbare Zeile ist der Anker:
Zeilen darüber dürfen ihre Höhe ändern, ohne dass sich das Gezeigte bewegt.

Die Höhen stehen in Fenwick-Bäumen, darum kostet das Finden einer Position O(log n). 100 000 Zeilen scrollen in etwa
einer Millisekunde je Frame. Die Dokumentansicht scrollt ihre Blöcke mit demselben Cache (`Rows`).

## Einzelheiten

### Wie ein Dokument layoutet wird

| Teil | Aussehen |
|---|---|
| Überschriften | 2 / 1,5 / 1,25 / 1 / 0,875 / 0,85 mal so groß wie der Text. Die ersten beiden Ebenen sind unterstrichen. |
| Zitate | eingerückt, mit einem Balken |
| Listen | Aufzählungszeichen je Tiefe, Nummern oder Aufgabenkästchen davor |
| Code | feste Zeichenbreite, eingefärbt von `Highlighter::for_name` mit der Sprache des Codeblocks und `ui.code_theme()` |
| Tabellen | Spalten so breit, wie ihre Zellen es brauchen, umbrochen, bis es passt |
| Bilder | ihre Größe in DIP, verkleinert auf die Spalte. SVGs (`lib/img_svg`) sind in jeder Größe scharf. |

Text wird an den Umbruchstellen von `text::segment` umbrochen.

### Text von rechts nach links

Ein Absatz bekommt seine Richtung von seinem ersten starken Zeichen, einem Buchstaben, der eine Richtung hat.
Hebräisch und Arabisch laufen von rechts nach links. `text_shape` formt und ordnet sie, mit einer Ersatzschrift, die
diese Schriftzeichen hat.

Einzüge und Listenzeichen folgen der Richtung des Dokuments. Das ist die Richtung seines ersten starken Zeichens,
wenn `MV_RTL` oder `MV_LTR` nichts anderes sagt. So läuft eine deutsche Seite auch in einem gespiegelten Fenster von
links nach rechts, und eine hebräische läuft in jedem Fenster von rechts nach links.

### Lange Dokumente

Nur die sichtbaren Blöcke werden layoutet und gezeichnet. Das Ergebnis bleibt je Breite, dpi, Textgröße und
Schriften erhalten. Das Scrollen ist am ersten sichtbaren Block verankert. Darum verschiebt ein Block, der zum
ersten Mal layoutet wird, nie das Gezeigte. 50 000 Blöcke scrollen in etwa einer Millisekunde je Frame.

### Was eine Änderung der Seite kostet

Die Blöcke folgen dem Baum in `MdDoc::update()`, das die Ansicht in jedem Frame aufruft.

| Änderung | Kosten |
|---|---|
| in einem Element, das einen Absatz aus einfachem Text zeigt | nur dieser Block |
| jede andere | alle Blöcke neu, etwa so viel wie das Lesen der Seite. Layouts von Blöcken, die bleiben, bleiben erhalten. |

Der erste Fall gilt auch für die Formate im Text: Inline-Elemente, ihre Attribute und Klassen. Er gilt nicht für
einen Absatz mit Links, Bildern oder Feldern. Eine Änderung wendet auch die Stylesheets neu an, ein geändertes
`<style>` ebenso. Regeln haben einen Index nach der Id, der Klasse oder dem Tag, das sie brauchen. Das Vergleichen
hat ein Budget, das mit der Seite und ihren Stylesheets wächst.

### Barrierefreiheit und Skripte

Die Ansicht ist eine `K_BOX`. Ihr Label ist `st.label`, als Standard „Dokument“, und ihr Wert ist die Position beim
Scrollen in DIP. Darin liegen die sichtbaren Teile:

| Eintrag | Was er ist |
|---|---|
| `K_HEADING` | eine Überschrift. Der Wert ist ihre Ebene. |
| `K_TEXT` | ein Absatz oder Code |
| `K_LISTITEM` | ein Listenpunkt. Der Wert ist seine Nummer. |
| `K_CHECKBOX` | das Kästchen einer Aufgabe |
| `K_LINK`, `K_IMAGE` | ein Link, ein Bild mit seinem Alternativtext als Label |
| `K_TABLE`, `K_ROW`, `K_CELL`, `K_COLHEADER` | eine Tabelle, ihre Zeilen, ihre Zellen und die Zellen ihres Kopfes |
| `K_TEXTBOX`, `K_CHECKBOX`, `K_RADIO`, `K_COMBO`, `K_BUTTON` | ein Formularfeld |

Ein Feld heißt nach seinem `<label>`, `aria-label`, `title` oder Platzhalter. Die Id seines Widgets ist
`md_field_id(view_id, i)`.

Ein Testskript wählt solche Einträge als `heading:"Title"` oder `link:"Docs"` aus. Screenreader bekommen die
Überschriften auf jeder Plattform mit ihrer Ebene. So springt ein Benutzer in den sichtbaren Blöcken von Überschrift
zu Überschrift ([Kapitel 19](19-accessibility.md)).

### Grenzen

Fehlerhafte Eingaben führen nie zu einem Panic und brauchen lineare Zeit.

| Was | Grenze |
|---|---|
| Eingabe | 16 MB |
| Zitate und Listen ineinander | 32 |
| offene Elemente beim Lesen von HTML | 64 |
| der Baum der Elemente | 256 offene Elemente, 2^20 Knoten |

Der Parser für Text hat ein Budget für Linkziele und Tags. Code im Text findet sein Ende über einen Index, und
verschachtelte Bilder werden schon beim Entstehen zusammengefasst. Die Arbeit einer Abfrage ist durch die Größe des
Baums begrenzt. `dom_size()` liefert die Knoten und Bytes des Baums, für einen Host, der begrenzt, was andere
hineinschreiben.

### Tests

Die App `apps/mdviewtest` zeigt alles aus diesem Kapitel. Ihre Skripte laufen mit `--verify-dirty`.

| Start | Skripte |
|---|---|
| `--test unit` | der Parser, Grenzen mit Zeitmessung, der Cache der Höhen, Bilder, Formulare, Einträge. Die Gruppen `dom`, `dom changes`, `dom view`, `dom cost` und `css` decken den Baum und die Stylesheets ab. |
| ohne Option: das Aussehen | `doc_shots.uis` (hell, dunkel, hoher Kontrast, HTML, Hebräisch), `doc_rtl.uis` (gespiegeltes Fenster), `doc_scale.uis` (150 % Text) |
| ohne Option: die Bedienung | `doc_links.uis`, `doc_select.uis`, `doc_keys.uis` (auch 50 000 Blöcke), `vlist.uis` (100 000 Zeilen) |
| `--page form` | `form_keys.uis`, `form_mouse.uis`, `form_images.uis`, `form_scale.uis` (150 %), `form_rtl.uis` |
| `--page dom` | `dom_steps.uis`, eine Seite, die die App Schritt für Schritt ändert |
| `--page css` | `css_shots.uis` (hell, dunkel, hoher Kontrast, gespiegelt), `css_scale.uis` (150 %) |
