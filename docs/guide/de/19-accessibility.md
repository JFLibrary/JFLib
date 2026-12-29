# 19. Barrierefreiheit (Screenreader)

Wer den Bildschirm nicht sieht, lässt sich die App von einem Screenreader vorlesen und bedient sie mit der Tastatur.
JFLib unterstützt die Screenreader aller Plattformen, und du musst dafür nichts einschalten. Die eingebauten
Bedienelemente melden sich selbst. Deine Aufgabe ist es, jedes Bedienelement zu benennen und zu beschreiben, was du
selbst zeichnest.

| Du möchtest | Lies |
|---|---|
| sehen, wie wenig eine normale App braucht | [Ein Formular, das ein Screenreader lesen kann](#ein-formular-das-ein-screenreader-lesen-kann) |
| Bedienelemente benennen, einer Seite Überschriften geben | [Jedes Bedienelement benennen](#jedes-bedienelement-benennen), [Überschriften setzen](#überschriften-setzen) |
| ein Bedienelement selbst zeichnen | [Ein eigenes Bedienelement zugänglich machen](#ein-eigenes-bedienelement-zugänglich-machen) |
| Inhalte in einem Canvas beschreiben | [Gezeichnete Inhalte in einem Canvas beschreiben](#gezeichnete-inhalte-in-einem-canvas-beschreiben) |
| den Screenreader etwas sagen lassen | [Etwas ansagen](#etwas-ansagen) |
| nachschlagen, was ein Bedienelement meldet | [Was die eingebauten Bedienelemente melden](#was-die-eingebauten-bedienelemente-melden) |
| Tabellen, Landmarken, Bäume, Live-Regionen veröffentlichen | [Der Baum einer Webseite (Rich Records)](#der-baum-einer-webseite-rich-records) |
| all das testen | [Barrierefreiheit mit einem Skript testen](#barrierefreiheit-mit-einem-skript-testen) |
| wissen, was jede Plattform tut | [Unterschiede zwischen den Plattformen](#unterschiede-zwischen-den-plattformen) |

## Ein Formular, das ein Screenreader lesen kann

```rust
ui.heading(2, TS_SUBTITLE, "Konto");                // eine Überschrift, nicht nur großer Text
ui.text(TS_BODY, "Name");                           // benennt das Textfeld darunter
ui.textbox(ID_NAME, None, &mut self.name, 200);
if ui.button(ID_SAVE, "Speichern") & EV_ACT != 0 {  // ein Klick, die Leertaste oder der Screenreader
    self.save();
    ui.announce("Gespeichert", LIVE_POLITE);        // der Screenreader sagt es
}
```

1. `heading` zeichnet einen Text wie `text`. Der Screenreader kennt ihn zusätzlich als Überschrift und kann
   dorthin springen.
2. Der Text direkt vor dem Textfeld wird zum Namen des Textfelds.
3. Die Schaltfläche heißt wie ihre Beschriftung. Drückt der Screenreader sie, kommt das als dasselbe `EV_ACT` an wie
   ein Klick.
4. `announce` sagt, was passiert ist, denn das Ergebnis sieht der Benutzer nicht.

**So funktioniert es:** Jedes Bedienelement hinterlässt in jedem Frame einen *Eintrag* (Record). Das ist eine kleine
Notiz mit der Art des Bedienelements, seiner Beschriftung, seinem Zustand und seinem Rechteck. Der Testbefehl `dump`
gibt dieselben Einträge aus ([Kapitel 12](12-testing.md)). Aus den Einträgen baut JFLib den
*Barrierefreiheitsbaum*, und diesen Baum liest der Screenreader.

## Jedes Bedienelement benennen

Ein Bedienelement ohne Namen wird nur als „Schaltfläche“ oder „Eingabefeld“ vorgelesen. Daher kommen die Namen:

| Bedienelement | Sein Name |
|---|---|
| Schaltfläche, Link, Menüeintrag, Tab, Zeile | die Beschriftung |
| Kontrollkästchen, Optionsfeld, Schalter | die Beschriftung |
| Schaltfläche nur mit Symbol | die Beschriftung ihres Tooltips |
| Textfeld, Regler, Auswahlfeld, Fortschrittsbalken, Liste | der Text oder die Überschrift direkt davor |
| Zeichnung | die Beschriftung ihres `K_CANVAS`-Eintrags, siehe [Den Canvas benennen](#den-canvas-benennen) |

„Direkt davor“ heißt: Der Text kommt im Code unmittelbar vor dem Bedienelement. Außerdem muss er an der richtigen
Stelle stehen:

* links neben dem Bedienelement in derselben Zeile oder
* direkt darüber mit derselben linken Kante.

## Überschriften setzen

Viele Menschen gehen in einem Fenster von Überschrift zu Überschrift. Nimm für den Titel eines Abschnitts deshalb
`heading` statt `text`:

```rust
ui.heading(2, TS_SUBTITLE, "Konto");
```

| Argument | Bedeutung |
|---|---|
| Ebene | 1 ist die oberste Ebene, 9 die unterste |
| Stil | der Textstil, wie bei `ui.text` |
| Text | der Titel |

Zeichnet ein eigenes Bedienelement den Titel, gibst du ihm einen Eintrag `K_HEADING` mit der Ebene als Wert. Die
Dokumentansichten `markdown_view` und `html_view` melden ihre Überschriften genauso.

Mit den Tasten H und 1 bis 6 springt man in den Lesemodi von NVDA, JAWS und Orca von Überschrift zu Überschrift. Narrator,
die Sprachausgabe von Windows, und TalkBack haben dafür eine eigene Navigation. Einzelheiten stehen unter
[Überschriften auf jeder Plattform](#überschriften-auf-jeder-plattform).

## Ein eigenes Bedienelement zugänglich machen

Ein Bedienelement, das du selbst zeichnest, braucht eine Zeile mehr: einen Eintrag nach `behave` oder `hit_rect`.

```rust
let r = ui.place(ui.dp(120), ui.dp(28));
let ev = ui.hit_rect(ID_GRID, r[0], r[1], r[2], r[3], HB_FOCUS);
if ev & EV_ACT != 0 {
    self.grid = !self.grid; // ein Klick, die Leertaste oder das "Umschalten" eines Screenreaders
}
// ... zeichnen ...
let rec = ui.sem(K_CHECKBOX, ID_GRID, Some("Raster"), self.grid as i32);
if self.grid {
    rec.state |= SS_CHECKED;
}
```

### Die Argumente von `ui.sem`

| Argument | Bedeutung |
|---|---|
| Art | was es ist, eine Konstante `K_*` wie `K_CHECKBOX` |
| Id | dieselbe Id, die du `behave` oder `hit_rect` gegeben hast |
| Beschriftung | der Name, als `Some("...")` |
| Wert | eine Zahl, etwa die Stellung eines Schiebereglers, die Ebene einer Überschrift oder 0 und 1 |

Die Funktion gibt den Eintrag zurück, und du kannst ihn ergänzen. Einträge ohne Fläche, etwa versteckte Prüfeinträge,
kommen nicht in den Baum.

### Den Zustand setzen

Manche Zustände folgen nicht aus der Art. Setze sie im zurückgegebenen Eintrag:

| Zustand | Bedeutung |
|---|---|
| `SS_CHECKED` | eingeschaltet |
| `SS_SELECTED` | ausgewählt, eine Zeile oder ein Tab |
| `SS_OPEN` | offen, ein Menü oder ein Baumknoten |

### Einen neuen Wert oder Text annehmen

Ein Screenreader kann einen Schieberegler oder ein Textfeld direkt setzen. Die eingebauten Bedienelemente erledigen das
selbst. In einem eigenen Bedienelement fragst du nach dem neuen Inhalt:

| Dein Bedienelement | Was zu tun ist |
|---|---|
| ähnelt einem Schieberegler | im Eintrag `rec.min` und `rec.max` setzen und `ui.a11y_value(id)` übernehmen, wenn es einen Wert liefert |
| ähnelt einem Textfeld | `ui.a11y_text(id)` übernehmen, wenn es einen Text liefert |

### Warum die Id wichtig ist

Mit der Id von `behave` kommt der Klick eines Screenreaders als `EV_ACT` an. Ein Eintrag mit einer anderen Id bekommt
stattdessen einen Mausklick in seine Mitte. Vorher holt ihn eine Bildlaufansicht ins Bild. Liegt an dieser Stelle etwas
anderes, gibt es gar keinen Klick.

## Gezeichnete Inhalte in einem Canvas beschreiben

Manche Apps zeichnen eine ganze Seite oder ein Diagramm in einen einzigen Canvas. Für einen Screenreader ist das eine
leere Fläche. `ui.sem_rect` legt für jeden wichtigen Teil einen Eintrag an, etwa für einen Link, eine Überschrift, ein
Bild oder eine Form.

```rust
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
for l in self.page.visible_links() {                     // Rechtecke relativ zur Seite
    let r = [inp.rect[0] + l.x, inp.rect[1] + l.y, l.w, l.h];
    ui.sem_rect(K_LINK, 0, r, Some(&l.text), 0);
}
```

| Argument | Bedeutung |
|---|---|
| `kind` | was es ist, siehe die Tabelle unten |
| `id` | die Id des Bedienelements, 0 für keine |
| `rect` | x, y, Breite und Höhe in Pixeln des Fensters, wie `last_rect` |
| `label` | der Name oder Text |
| `value` | eine Zahl, bei einer Überschrift die Ebene |

Rufe die Funktion nach dem Canvas auf, in jedem Frame und für alles, was sichtbar ist. Der Eintrag hat keine eigene
Trefferfläche und ändert `last_rect` nicht.

| Art | Wofür |
|---|---|
| `K_LINK` | ein Link |
| `K_HEADING` | eine Überschrift, der Wert ist ihre Ebene |
| `K_IMAGE` | ein Bild |
| `K_TEXT` | ein Text |
| `K_BUTTON` | eine Schaltfläche |
| `K_LIST`, `K_LISTITEM` | eine Liste und ihre Zeilen |

Ein Testskript findet so einen Eintrag über seine Beschriftung. Ein Klick darauf, aus einem Skript mit
`click "Label"` oder von einem Screenreader, ist ein Druck in seine Mitte. Er erreicht den Canvas also wie jeder andere
Klick.

Tabellen, Landmarken und Bäume haben eigene Arten, und ein Eintrag kann viel mehr sagen als Art, Beschriftung und Wert.
Darum geht es in [Der Baum einer Webseite](#der-baum-einer-webseite-rich-records).

### Den Canvas benennen

Der Canvas selbst hat einen Eintrag der Art `K_CANVAS`, zunächst ohne Namen. Den Namen setzt du direkt vor dem Canvas:

```rust
ui.canvas_label("Webseite");
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
```

Dann nennt ihn der Screenreader, und ein Skript findet den Canvas als `canvas:"Webseite"`.

## Etwas ansagen

Manches zeigt sich nur auf dem Bildschirm: „gespeichert“, „3 Treffer“, „Verbindung verloren“. Mit `ui.announce` sagt es
der Screenreader.

```rust
ui.announce("Gespeichert", LIVE_POLITE);
```

| Dringlichkeit | Wann es gesagt wird |
|---|---|
| `LIVE_POLITE` | sobald der Mensch gerade nichts tut |
| `LIVE_ASSERTIVE` | sofort, für Fehler und Warnungen |

Der Text geht zusammen mit dem Baum dieses Frames hinaus. Hört kein Screenreader zu, wird nichts gesagt und nichts
aufgehoben. Pro Frame nimmt JFLib höchstens 16 Texte an.

| System | Wie es gemacht wird |
|---|---|
| Windows | das Benachrichtigungsereignis von UI Automation, ab Windows 10 1709 |
| Linux | `Announcement` von AT-SPI2, ab Orca 45 |
| Browser | die Live-Region des Schattenbaums |
| Android | `announceForAccessibility` |
| macOS, iOS | Ansagen werden noch nicht weitergegeben |

## Was die eingebauten Bedienelemente melden

Hier schlägst du nach, was ein Screenreader über ein Bedienelement sagen und was er damit tun kann. Die Rolle, die jede
Plattform ihm gibt, steht in [Rollen unter Linux und Windows](#rollen-unter-linux-und-windows) und
[Rollen im Browser und unter Android](#rollen-im-browser-und-unter-android).

| Bedienelement | Name | Zustand und Wert | Was ein Screenreader tun kann |
|---|---|---|---|
| `text` | der Text | | |
| `heading`, die Überschriften einer Dokumentansicht | der Text | ihre Ebene | |
| `button`, `tool_button`, `toggle_button`, `cmd_button` | die Beschriftung | gedrückt, wenn eingeschaltet | klicken |
| `icon_button` | die Beschriftung des Tooltips | gedrückt, wenn eingeschaltet | klicken |
| `checkbox` | die Beschriftung | angehakt oder gemischt (Wert 2) | umschalten |
| `radio` | die Beschriftung | gewählt | wählen |
| `switch` | die Beschriftung | eingeschaltet | umschalten |
| `slider`, `track_slider`, `slider_f`, `prop_slider` | die Beschriftung der Eigenschaft, sonst der Text davor | Wert, kleinster und größter Wert | den Wert setzen |
| `progress` | der Text davor | Wert und größter Wert | |
| `textbox`, `number_box` | der Text davor | der Text, der Textcursor mit seinem Rechteck, die Auswahl | Text, Textcursor und Auswahl setzen |
| `combobox` | der Text davor | die Auswahl, offen oder nicht | öffnen, schließen |
| `tabs`, segmentierte Leisten | die Beschriftungen der Tabs | ausgewählt | auswählen |
| `list_begin` bis `list_item` | die Beschriftungen der Zeilen | ausgewählt | auswählen |
| `menubar`, Menüs, Popups | die Beschriftungen | offen, angehakt | klicken, aufklappen |
| `dialog_begin` | der Titel | | |
| `link` | die Beschriftung | | klicken |
| Farbfeld | `#RRGGBB` | | klicken |
| Kasten mit Titel, etwa eine Benachrichtigung oder Infoleiste | der Titel | | |

### Rechteck, Fokus und deaktivierte Bedienelemente

* Jeder Knoten des Baums hat sein Rechteck.
* Ein deaktiviertes Bedienelement (`ST_DISABLED`, `disabled_push`) meldet das und nimmt keine Aktionen an.
* Hinter einem modalen Dialog lässt sich nichts bedienen.
* Den Fokus hat das fokussierte Bedienelement. Eine fokussierte Liste oder Tab-Leiste gibt ihn an ihre gewählte Zeile
  oder ihren gewählten Tab weiter.

### Was ein Screenreader von selbst erfährt

Änderungen gehen als Ereignisse hinaus. So kann der Screenreader sprechen, ohne dass man ihn fragt:

* ein neuer Fokus,
* angehakt, ausgewählt, offen oder bedienbar hat sich geändert,
* ein neuer Name, etwa bei einer Beschriftung, deren Text wechselt,
* ein neuer Wert oder Text,
* Knoten, die erscheinen oder verschwinden.

### Was eine Aktion bewirkt

| Aktion des Screenreaders | Wirkung in der App |
|---|---|
| klicken, umschalten, auswählen, öffnen | wie die Leertaste auf dem fokussierten Bedienelement: `EV_ACT` von `behave` |
| ein neuer Wert eines Schiebereglers | geht wie getippte Eingabe durch das Bedienelement: `EV_ACT`, bei den Wertreglern auch `EV_COMMIT` |
| ein neuer Text | geht wie getippte Eingabe durch das Bedienelement: `EV_ACT` und `EV_COMMIT` |

## Der Baum einer Webseite (Rich Records)

Eine Browser-Engine hat einen eigenen Barrierefreiheitsbaum: mit Tabellen, Landmarken, Bäumen, Live-Regionen,
Beschreibungen, Formularzuständen und Inhalten außerhalb des Bildes. Dasselbe gilt für jeden großen Inhalt, den eine App
selbst zeichnet. Dieser Abschnitt zeigt, wie du so einen Baum an den Screenreader übergibst.

Die App `apps/a11ytest` ist ein vollständiges Beispiel. Ihre Datei `src/page.rs` zeigt Landmarken, eine Tabelle mit
Köpfen, einen Baum, ein Formular, Live-Regionen, eine Messanzeige, ein Drehfeld und eine Bildlaufleiste. Dazu kommen ein
Artikel und eine Abbildung außerhalb des Bildes.

### Den Baum veröffentlichen

Veröffentliche jeden Knoten mit `ui.sem_rect`, [wie in einem Canvas](#gezeichnete-inhalte-in-einem-canvas-beschreiben).
Alles Weitere sagst du mit *Settern* am zurückgegebenen Eintrag. Jeder Setter gibt den Eintrag wieder zurück, du kannst
sie also verketten.

```rust
let page = ID_PAGE as u64; // die Id des Canvas: die obersten Knoten der Seite hängen darunter
for n in tree.nodes.iter().filter(|n| ui.a11y_active() || !n.offscreen) {
    let r = [view[0] + n.rect.x, view[1] + n.rect.y, n.rect.width, n.rect.height];
    let rec = ui.sem_rect(kind_of(n.role), 0, r, Some(n.label()), value_of(n));
    rec.id64(n.id.get()).parent(n.parent.map_or(page, |p| p.get()));
    if !n.description.is_empty() { rec.desc(&n.description); }
    if let Some(c) = n.cell { rec.cell(c.row, c.column).span(c.row_span, c.column_span); }
    if let Some((pos, size)) = n.set { rec.set_pos(pos, size); }
    if n.offscreen { rec.states(AS_OFFSCREEN); }
    if n.states.contains(AxStates::REQUIRED) { rec.states(AS_REQUIRED); }
    // ... name (der eines Textfelds), url, level, live, range, value_text, text_sel
}
```

Dann führst du aus, was der Screenreader verlangt:

```rust
while let Some(q) = ui.a11y_request_take() {     // ein Screenreader bedient einen Knoten
    engine.act(AxNodeId::from_raw(q.id), action_of(q.action));
}
```

1. Die Schleife geht über die Knoten der Engine. Knoten außerhalb des Bildes braucht es nur,
   [während jemand zuhört](#nur-veröffentlichen-während-jemand-zuhört).
2. `id64` gibt dem Eintrag die Id der Engine, und `parent` sagt, wo er im Baum hängt.
3. Die übrigen Setter ergänzen, was die Engine über den Knoten weiß.
4. Die zweite Schleife reicht die [Anfragen](#anfragen-beantworten) an die Engine zurück.

### Die Art wählen

Diese Arten kommen zu den einfachen wie `K_LINK`, `K_HEADING`, `K_TEXTBOX` und `K_LIST` hinzu.

**Tabellen und Bäume**

| Art | Bedeutung | Setter und Zustände, die dazugehören |
|---|---|---|
| `K_TABLE` | eine Tabelle oder ein Raster | `.grid(rows, cols)` |
| `K_ROW` | eine Zeile | `.set_pos` |
| `K_CELL` | eine Zelle | `.cell(row, col)`, `.span` |
| `K_COLHEADER` | der Kopf einer Spalte | `.cell(row, col)` |
| `K_ROWHEADER` | der Kopf einer Zeile | `.cell(row, col)` |
| `K_TREE` | ein Baum | |
| `K_TREEITEM` | ein Element eines Baums | `.level(n)`, `AS_COLLAPSED` wenn zugeklappt, `SS_OPEN` wenn offen |

**Teile einer Seite**

| Art | Bedeutung |
|---|---|
| `K_LANDMARK` | eine Landmarke, ein Hauptbereich der Seite zum Anspringen. Der Wert sagt, welcher. |
| `K_ARTICLE` | ein Artikel |
| `K_FIGURE` | eine Abbildung |
| `K_RADIOGROUP` | eine Gruppe von Optionsfeldern |
| `K_TOOLBAR` | eine Symbolleiste |
| `K_TOOLTIP` | ein Tooltip, die Beschriftung ist sein Text |
| `K_SEPARATOR` | eine Trennlinie |

Der Wert einer Landmarke, mit dem ARIA-Namen, den der Browser und die Testskripte verwenden:

| Wert | ARIA-Name | Bereich |
|---|---|---|
| `LM_BANNER` | `banner` | der Kopf der Seite |
| `LM_MAIN` | `main` | der Hauptinhalt |
| `LM_NAVIGATION` | `navigation` | die Navigation |
| `LM_COMPLEMENTARY` | `complementary` | eine Ergänzung zum Hauptinhalt |
| `LM_CONTENTINFO` | `contentinfo` | der Fuß der Seite |
| `LM_SEARCH` | `search` | die Suche |
| `LM_FORM` | `form` | ein Formular |
| `LM_REGION` | `region` | ein anderer Bereich mit einem Namen |

**Werte und Live-Regionen**

| Art | Bedeutung |
|---|---|
| `K_METER` | eine Messanzeige, ein Wert zwischen einem kleinsten und einem größten |
| `K_SPIN` | ein Drehfeld |
| `K_SCROLLBAR` | eine Bildlaufleiste |
| `K_ALERT` | eine [Live-Region](#live-regionen), die sofort vorgelesen wird |
| `K_STATUS` | eine Statuszeile, vorgelesen, sobald der Mensch gerade nichts tut |
| `K_LOG` | ein Protokoll, vorgelesen, sobald der Mensch gerade nichts tut |

**Was keine eigene Art hat**, weil auch die Plattformen es nicht unterscheiden:

| Du hast | Nimm |
|---|---|
| ein Raster | `K_TABLE`, dessen Zeilen oder Zellen `AS_SELECTABLE` haben, und `AS_MULTISELECT` für mehrere |
| ein Raster mit Baum | eine Tabelle |
| ein Suchfeld | ein Textfeld |
| einen Timer, einen Lauftext | einen Status |
| eine Gruppe, eine Gruppe von Zeilen | `K_BOX` mit Beschriftung. Ohne Beschriftung fällt sie weg und gibt ihre Kinder an ihren Elternknoten weiter. |

Skripte wählen die Arten über ihren Namen, zum Beispiel `table:"Preise"` oder `cell:"12,50 €"` (`kind_name`). Hat eine
Plattform keinen Namen für eine Art, gibt JFLib ihr einen in der Sprache der Oberfläche (`plat::a11y::SUB_TEXTS`,
`sub_name`).

### Mit Settern mehr sagen

Die Setter gehören zu `Sem`, dem Eintrag. Ihre Daten (`SemAx`) belegen nur bei Einträgen Speicher, die sie benutzen. Ein
Text darf bis zu 4 KB je Feld haben.

**Identität und Texte**

| Setter | Was er sagt |
|---|---|
| `id64(id)` | eine eigene Id, kleiner als 2^62. Der Knoten behält sie, Eltern werden über sie benannt, und ihre Anfragen kommen zur App zurück. |
| `parent(id)` | der Eintrag, unter dem er hängt, siehe [Sagen, wohin ein Eintrag gehört](#sagen-wohin-ein-eintrag-gehört) |
| `name("Suche")` | der Name, wenn die Beschriftung etwas anderes ist. Bei Textfeld und Auswahlfeld ist sie der Text. |
| `desc("..")` | eine Beschreibung |
| `url("https://..")` | die Adresse eines Links |

**Platz und Größe**

| Setter | Was er sagt |
|---|---|
| `set_pos(pos, size)` | der Platz in einer Menge, ab 1 gezählt, und die Größe der Menge |
| `level(n)` | die Ebene, 1 ist die oberste |
| `cell(row, col)` | der Platz einer Zelle, ab 0 gezählt |
| `span(rows, cols)` | wie viele Zeilen und Spalten die Zelle bedeckt |
| `grid(rows, cols)` | die Größe einer Tabelle. Ohne diese Angabe werden die Zellen gezählt. |

**Wert und Zustand**

| Setter | Was er sagt |
|---|---|
| `value_text("Montag")` | der Wert als Text |
| `range(v, min, max, step)` | ein Wert mit Nachkommastellen, seine Grenzen und der Schritt eines Screenreaders |
| `states(AS_*)` | einer oder mehrere der Zustände unten |
| `live(LIVE_*)` | wie eine Live-Region spricht. `LIVE_OFF`: gar nicht. |
| `text_sel(anchor, caret)` | die Auswahl in einem Feld der Seite, in Zeichen |

**Die Zustände**

| Zustand | Bedeutung |
|---|---|
| `AS_REQUIRED` | muss ausgefüllt werden |
| `AS_INVALID` | der Inhalt ist nicht gültig |
| `AS_READONLY` | ein Textfeld, das sich nicht ändern lässt |
| `AS_MULTILINE` | ein Textfeld mit mehreren Zeilen |
| `AS_PASSWORD` | ein Passwortfeld |
| `AS_BUSY` | der Inhalt wird gerade geändert |
| `AS_HASPOPUP` | öffnet ein Menü, eine Liste oder einen Dialog |
| `AS_COLLAPSED` | lässt sich aufklappen und ist zugeklappt |
| `AS_VISITED` | ein besuchter Link |
| `AS_MODAL` | ein modaler Dialog |
| `AS_SELECTABLE` | lässt sich auswählen |
| `AS_MULTISELECT` | erlaubt mehrere ausgewählte Elemente |
| `AS_FOCUSABLE` | nimmt den Tastaturfokus an, obwohl die Art das sonst nicht tut |
| `AS_CLICKABLE` | ein Klick bewirkt etwas, obwohl die Art das nicht verrät |
| `AS_OFFSCREEN` | liegt außerhalb des sichtbaren Bereichs |

### Sagen, wohin ein Eintrag gehört

Ohne `parent` hängt ein Eintrag nach seinem Rechteck: unter dem kleinsten Behälter um seine Mitte. Bei positionierten
und überlappenden Webinhalten ist das oft falsch. Mit `parent` folgt der Baum dem der Engine, egal was die Rechtecke
sagen.

Die Id wird unter den Einträgen desselben Frames und Fensters gesucht. Zuerst zählt die `id64`, dann die Id des
Bedienelements.

| Fall | Was passiert |
|---|---|
| der Elternknoten ist nicht veröffentlicht | ein weggelassener Eintrag mit `id64` gibt seine Kinder an seinen eigenen Elternknoten weiter |
| die Id ist unbekannt, oder die Eltern bilden einen Kreis | der Eintrag hängt nach seinem Rechteck |

### Inhalte außerhalb des Bildes

Screenreader können eine Seite von oben bis unten vorlesen, ohne zu scrollen. Deshalb darf die Seite auch
veröffentlichen, was gerade weggescrollt ist. Gib diesen Einträgen `AS_OFFSCREEN` und das Rechteck, in dem der Inhalt
liegt, außerhalb des Canvas.

* Die Lesemodi erreichen sie: der Scanmodus von Narrator, die virtuellen Puffer von NVDA und
  JAWS sowie Orca.
* Der Mauszeiger erreicht sie nicht und `GetAccessibleAtPoint` auch nicht.
* UI Automation meldet `IsOffscreen`. Bei AT-SPI2 fehlt der Zustand „showing“.

Sie kosten so viel wie jeder andere Eintrag. Ein Frame fasst 65 536 Einträge (`SEMS_MAX`).

### Nur veröffentlichen, während jemand zuhört

JFLib baut den Baum nur, solange ein Client zuhört, also ein Screenreader oder ein anderes Programm, das ihn liest.
Einträge, die nur ein Screenreader braucht, veröffentlichst du am besten auch nur dann.

| Name | Bedeutung |
|---|---|
| `ui.a11y_active()` | wahr, solange ein Client zuhört. Es wird mit einem eigenen Frame wahr. |
| `UIC_A11Y` | der Befehl, den die App beim Wechsel bekommt, auch im Leerlauf. Argument 1: ein Client kam, 0: er ging. |

Eine Seite, die sich nicht bewegt, kostet nur ihre Einträge. Gleichen Einträge, Fenster und Textcursor eines Frames denen
des zuletzt veröffentlichten Baums, wird nichts veröffentlicht. JFLib vergleicht dafür einen Schlüssel der Eingaben und
baut den Baum nicht.

Unter Windows sagt ein Client nicht, wann er geht. Deshalb wird `a11y_active` 10 s nach der letzten Frage eines Clients
von UI Automation falsch. Es bleibt wahr, solange einer von diesen auf Ereignisse hört:

* ein Screenreader, der sich als laufend meldet (`SPI_GETSCREENREADER`), etwa Narrator, NVDA oder JAWS,
* die Bildschirmlupe.

Ein anderer Client, der nur zuhört, zählt nicht. Unter Windows 11 tut das der Host der Bildschirmtastatur,
TextInputHost, immer.

### Anfragen beantworten

Was ein Screenreader mit einem Eintrag mit `id64` tut, kommt zur App zurück und nicht zu einem Bedienelement. Die zweite
Schleife in [Den Baum veröffentlichen](#den-baum-veröffentlichen) holt diese Anfragen ab. `ui.a11y_request_take()` gibt
den ältesten `A11yRequest` zurück oder `None`. Rufe es in jedem Frame auf, bis `None` kommt, denn höchstens 64 Anfragen
warten.

| Feld | Bedeutung |
|---|---|
| `win` | die Id des Fensters, 0 ist das Hauptfenster |
| `id` | die `id64` des Eintrags |
| `action` | was zu tun ist, eine `A11yAction` |

Das sind die Aktionen:

| `A11yAction` | Was der Screenreader möchte |
|---|---|
| `Focus` | dem Eintrag den Tastaturfokus geben |
| `Click` | die Hauptaktion: drücken, folgen, umschalten, auswählen, öffnen |
| `ScrollIntoView` | ins Bild scrollen |
| `Expand` | aufklappen |
| `Collapse` | zuklappen |
| `Increment` | einen Schritt nach oben |
| `Decrement` | einen Schritt nach unten |
| `SetValue(f64)` | eine neue Zahl |
| `SetText(String)` | ein neuer Text |
| `SelectText(anchor, caret)` | eine Auswahl in einem Textfeld, in Zeichen |
| `Select` | nur diesen auswählen |
| `AddToSelection` | zur Auswahl hinzufügen |
| `RemoveFromSelection` | aus der Auswahl nehmen |

Ein deaktivierter Eintrag oder einer hinter einem modalen Dialog bekommt nur `ScrollIntoView`. Einträge ohne `id64`
behalten den Weg über die Bedienelemente: `EV_ACT`, `a11y_value` und `a11y_text`.

Für die Tests deiner App baust du eine Anfrage mit `A11yRequest::new(win, id, action)`.

### Live-Regionen

Eine Live-Region ist ein Teil der Seite, dessen Änderungen von selbst vorgelesen werden, etwa eine Statuszeile. Ein
Eintrag wird durch seine Art dazu oder durch `.live(..)`:

| Eintrag | Wie er spricht |
|---|---|
| `K_ALERT` | dringend, sofort |
| `K_STATUS`, `K_LOG` | höflich, sobald der Mensch gerade nichts tut |
| andere mit `.live(LIVE_POLITE)` oder `.live(LIVE_ASSERTIVE)` | wie das Argument es sagt |

Sie spricht, wenn sich darin ein Name, Text oder Wert ändert oder ein Knoten kommt oder geht. In zwei Fällen bleibt sie
still: solange sie `AS_BUSY` ist, und eine höfliche Region sagt nichts zu ihrem ersten Inhalt.

| System | Wie es gemacht wird |
|---|---|
| Windows | `LiveRegionChanged` |
| Linux | ein `Announcement` mit dem Text |
| Browser | das eigene `aria-live` des Browsers |
| Android | `setLiveRegion`. Eine Änderung in der Region wird an der Region gemeldet. |

> **Tipp:** Eine Web-Engine sagt dir vielleicht schon, was anzusagen ist. Gib ihre Texte an `ui.announce` und ihren
> Regionen `.live(LIVE_OFF)`, damit nichts doppelt gesagt wird.

## Barrierefreiheit mit einem Skript testen

Der Skriptbefehl `a11y` sieht den Baum und bedient ihn wie ein Screenreader. Er läuft ohne Fenster wie jeder Befehl aus
[Kapitel 12](12-testing.md), und `TARGET` benennt ein Bedienelement auf dieselbe Weise. Der Code steht in
[`ui/a11y_auto.rs`](../../../lib/ui/a11y_auto.rs).

```uis
# aus apps/a11ytest/tests/a11y.uis
a11y expect table:"Preise" role table
a11y expect table:"Preise" grid 3 2
a11y expect link:"Start" url "https://example.org/"

a11y expand treeitem:"Dokumente"          # wie ein Screenreader es aufklappt
expect treeitem:"Briefe" exists
a11y expect treeitem:"Briefe" parent treeitem:"Dokumente"

click "Ansage"
a11y expect announced "Gespeichert"       # was ui.announce gesagt hat
```

| Befehl | Was er tut |
|---|---|
| [`a11y ACTION TARGET`](#a11y-action-target-wie-ein-screenreader-bedienen) | bedient wie ein Screenreader |
| [`a11y expect TARGET`](#a11y-expect-target-einen-knoten-prüfen) | prüft einen Knoten des Baums |
| [`a11y expect announced`](#a11y-expect-announced-eine-ansage-prüfen) | prüft, was angesagt wurde |
| [`a11y dump`](#a11y-dump-den-baum-ausgeben) | gibt den Baum aus |

### `a11y ACTION TARGET`: wie ein Screenreader bedienen

```syntax
a11y ACTION TARGET
a11y value TARGET N
a11y text TARGET "TEXT"
a11y selecttext TARGET ANCHOR CARET
```

Schickt die Anfrage eines Screenreaders für dieses Bedienelement. Bei einem Eintrag mit `id64` erreicht sie die App über
`ui.a11y_request_take`.

| Aktion | Was sie verlangt |
|---|---|
| `click` | die Hauptaktion: drücken, umschalten, einem Link folgen |
| `focus` | den Tastaturfokus |
| `scroll` | ins Bild scrollen |
| `expand` | aufklappen |
| `collapse` | zuklappen |
| `increment` | einen Schritt nach oben |
| `decrement` | einen Schritt nach unten |
| `select` | nur dieses auswählen |
| `add` | zur Auswahl hinzufügen |
| `remove` | aus der Auswahl nehmen |
| `value` | den Wert auf die ganze Zahl `N` setzen |
| `text` | den Text durch `TEXT` ersetzen |
| `selecttext` | vom Zeichen `ANCHOR` bis zum Zeichen `CARET` markieren. Gleiche Zahlen bewegen nur den Textcursor. |

```uis
a11y click link:"Hilfe"
a11y value spin:"Menge" 7
a11y select row:"Birne 0,90 €"
a11y add row:"Apfel 1,20 €"
```

### `a11y expect TARGET`: einen Knoten prüfen

```syntax
a11y expect TARGET CONDITION
```

**Texte und Art**

| Bedingung | Sie gilt, wenn |
|---|---|
| `role ROLE` | der Knoten diese Rolle hat: einen ARIA-Namen wie `table`, `cell`, `banner`, `treeitem` oder eine einfache Rolle wie `label`, `button`, `listitem` |
| `name "TEXT"` | das sein Name ist |
| `text "TEXT"` | das sein Text ist, etwa bei einem Textfeld |
| `desc "TEXT"` | das seine Beschreibung ist |
| `url "TEXT"` | das die Adresse des Links ist |

**Platz im Baum und in einer Tabelle**

| Bedingung | Sie gilt, wenn |
|---|---|
| `level N` | das seine Ebene ist |
| `set POS SIZE` | er an diesem Platz einer Menge dieser Größe steht |
| `cell ROW COL [RSPAN CSPAN]` | die Zelle hier liegt, ab 0 gezählt. Die letzten beiden sind die Zeilen und Spalten, die sie bedeckt. |
| `grid ROWS COLS` | die Tabelle diese Größe hat |
| `parent TARGET2` | er unter diesem Bedienelement hängt |
| `top` | er keinen Elternknoten hat |
| `children N` | er N Kinder hat |
| `missing` | das Bedienelement einen Eintrag hat, der Baum dafür aber keinen Knoten |

**Zustände und Aktionen**

| Bedingung | Sie gilt, wenn |
|---|---|
| `is STATE` | der Knoten diesen Zustand hat |
| `not STATE` | er ihn nicht hat |
| `can ACTION` | ein Screenreader das damit tun kann |
| `cannot ACTION` | ein Screenreader das nicht kann |
| `live polite`, `live assertive`, `live off` | er so als Live-Region spricht |

| Für | Mögliche Namen |
|---|---|
| `STATE`, allgemein | `focused`, `focusable`, `disabled`, `selected`, `selectable`, `multiselect`, `offscreen`, `modal`, `busy` |
| `STATE`, Schaltflächen und Links | `checked`, `mixed`, `pressed`, `expanded`, `collapsed`, `haspopup`, `visited` |
| `STATE`, Textfelder | `multiline`, `protected` (ein Passwort), `readonly`, `required`, `invalid` |
| `ACTION` | `click`, `focus`, `value`, `text`, `expand`, `step`, `scroll`, `select` |

```uis
a11y expect cell:"1,20 €" cell 1 1
a11y expect treeitem:"Dokumente" level 1
a11y expect treeitem:"Dokumente" can expand
a11y expect article:"Neuigkeiten" is offscreen
a11y expect status:"Bereit" live polite
a11y expect image:"Balkendiagramm" desc "Drei Balken, der letzte am höchsten"
```

Auch das gewöhnliche `expect TARGET STATE` hilft. Es kennt `unfocused`, `unselected` und `closed` als Gegenteile von
`focused`, `selected` und `open`.

### `a11y expect announced`: eine Ansage prüfen

```syntax
a11y expect announced "TEXT"
a11y expect announced none
```

Vergleicht den letzten Text, den `ui.announce` seit der letzten Prüfung dieser Art gesagt hat. `none` verlangt, dass
nichts gesagt wurde. Läufe ohne Fenster heben diese Texte für das Skript auf.

### `a11y dump`: den Baum ausgeben

```syntax
a11y dump [FILE]
```

Gibt den Baum aus oder schreibt ihn nach `FILE`. Jeder Knoten ist eine Zeile, nach seiner Tiefe eingerückt. Eine Zeile
ist so aufgebaut und lässt weg, was der Knoten nicht hat:

```text
ROLE/SUBROLE "NAME" text="..." desc="..." url="..." STATES level=N set=POS/SIZE cell=ROW,COL live=polite #KEY
```

| Teil der Zeile | Bedeutung |
|---|---|
| `ROLE/SUBROLE` | die einfache und die genaue Rolle, zum Beispiel `group/table` |
| `NAME` | der Name |
| `text=`, `desc=`, `url=` | Text, Beschreibung, Adresse |
| `value=`, `range=`, `valuetext=` | Wert, Grenzen und gesprochener Wert von Schieberegler, Messanzeige oder Fortschrittsbalken |
| `STATES` | die Zustände mit den Namen von oben |
| `level=`, `set=`, `cell=`, `live=` | Ebene, Platz in einer Menge, Platz in einer Tabelle, Live-Region |
| `KEY` | der Schlüssel des Knotens, hexadezimal |

### Den Baum in Rust lesen

`ui.a11y_tree()` gibt den Baum so zurück, wie die Plattformen ihn bekommen. Das geht auch ohne Fenster, zum Beispiel in
einem Test mit `ui::Runtime`.

## Unterschiede zwischen den Plattformen

Diesen Abschnitt brauchst du nur, wenn du wissen willst, wie etwas gemacht ist, oder wenn sich ein Screenreader anders
verhält als erwartet.

### Wie der Baum zum Screenreader kommt

Der erste Frame eines Fensters startet die Brücke zur Plattform. Der Baum wird nur gebaut, solange ein Client zuhört.
Läufe ohne Fenster haben keine Brücke.

| System | Schnittstelle | Screenreader | Ab wann sie arbeitet |
|---|---|---|---|
| Linux | AT-SPI2 | Orca | wenn Hilfstechnik eingeschaltet ist (`org.a11y.Status`). Erst dann verbindet sie sich mit dem Accessibility-Bus. |
| Windows | UI Automation | Narrator, NVDA | mit der ersten Frage (`WM_GETOBJECT`) |
| macOS | `NSAccessibility` | VoiceOver | mit der ersten Frage einer Hilfstechnik an ein Fenster |
| iOS | `UIAccessibility` | VoiceOver | mit den Schaltern von VoiceOver und der Schaltersteuerung oder einer Frage an ihre View |
| Android | `AccessibilityNodeProvider` | TalkBack | mit dem Schalter für Bedienungshilfen im System |
| Browser | ein ARIA-Schattenbaum im DOM | NVDA, JAWS, VoiceOver mit dem Browser | immer, denn eine Seite kann es nicht erkennen |

### Ein- und ausschalten

| Einstellung | Wirkung |
|---|---|
| `jfgui_A11Y=1` | Linux: verbindet sich, auch wenn keine Hilfstechnik eingeschaltet ist |
| `jfgui_A11Y=0` | aus |
| `NO_AT_BRIDGE=1` | aus |
| `?a11y=0` in der Adresse der Seite | Browser: lässt den Schattenbaum weg |

### Rollen unter Linux und Windows

| Element | AT-SPI2 | UI Automation |
|---|---|---|
| Text | label | Text |
| Überschrift | heading | Text mit `HeadingLevel` |
| Schaltfläche, Farbfeld | push button | Button |
| Kontrollkästchen | check box | CheckBox |
| Optionsfeld | radio button | RadioButton |
| Schalter | toggle button | Button mit Toggle |
| Schieberegler | slider | Slider |
| Fortschrittsbalken | progress bar | ProgressBar |
| Textfeld | entry | Edit |
| Auswahlfeld | combo box | ComboBox |
| Tab-Leiste, Tab | page tab list, page tab | Tab, TabItem |
| Liste, Zeile | list box, list item | List, ListItem |
| Menüs | menu bar, menu, menu item | dieselben |
| Dialog | dialog | Pane |
| Link | link | Hyperlink |
| Kasten mit Titel | panel | Group |

### Rollen im Browser und unter Android

| Element | Browser (ARIA-Rolle oder Element) | Android (Klasse) |
|---|---|---|
| Text | Text | `TextView` |
| Schaltfläche | `button`, mit `aria-pressed`, wenn sie sich umschalten lässt | `Button`, `ToggleButton` |
| Kontrollkästchen | `checkbox` (`aria-checked`, auch gemischt) | `CheckBox` |
| Optionsfeld | `radio` (`aria-checked`) | `RadioButton` |
| Schalter | `switch` (`aria-checked`) | `Switch` |
| Schieberegler | `<input type=range>` | `SeekBar` mit Bereichsangabe |
| Fortschrittsbalken | `progressbar` (`aria-valuenow`) | `ProgressBar` mit Bereichsangabe |
| Textfeld | `<input>` oder `<textarea>` mit Text und Auswahl, ein Passwort als `type=password` | `EditText` mit Text, Auswahl, mehreren Zeilen, Passwort. Der Name ist der Hinweis (Hint). |
| Liste, Zeile | `listbox`, `option` (`aria-selected`) | `ListView`, `TextView` (ausgewählt) |
| Menüleiste, Menü, Eintrag | `menubar`, `menu`, `menuitem` (`aria-haspopup`, `aria-expanded`) | `Button`, `ListView`, `TextView` |
| Tab-Leiste, Tab | `tablist`, `tab` | `TabWidget`, `TextView` (ausgewählt) |
| Auswahlfeld | `combobox` mit der Auswahl und `aria-expanded`, die offene Liste als `aria-controls` | `Spinner` |
| Bild, Zeichnung | `img` | `ImageView` |
| Dialog, Fenster | `dialog` (`aria-modal`), das Hauptfenster ist eine `region` | `ViewGroup` mit ihrem Titel (Pane Title) |

### Überschriften auf jeder Plattform

| System | Was eine Überschrift ist |
|---|---|
| Windows | ein Text-Element mit `HeadingLevel1` bis `HeadingLevel9`, der AriaRole `heading` und den AriaProperties `level=N`. Eine neue Ebene meldet die geänderte Eigenschaft. |
| Linux | die Rolle `heading` mit dem Objektattribut `level:N` (`GetAttributes`). Eine neue Ebene löst `object:attributes-changed` aus. |
| Browser | `role="heading"` mit `aria-level` |
| Android ab API 28 | `setHeading(true)`. Android kennt keine Ebenen. |
| Android API 26, 27 | die Überschriftenmarke einer `CollectionItemInfo`, die `isHeading()` und TalkBack dort lesen |

Im Baum selbst hat eine Überschrift die Rolle `Role::Heading`, und `Node::level()` gibt ihre Ebene zurück.

### Die Arten der Rich Records auf jeder Plattform

„Sonst“ ist, was die Brücken zeigen, die eine Art nicht kennen. Das gilt für macOS und iOS, bis die VoiceOver-Brücke die
Arten abbildet, und für die Klasse unter Android.

| Art | UI Automation | AT-SPI2 | Browser | Sonst |
|---|---|---|---|---|
| `K_TABLE` | Table mit Grid, Table, Selection | table mit Table | `table` (`aria-rowcount`, `aria-colcount`) | Gruppe |
| `K_ROW` | DataItem | table row | `row` | Gruppe |
| `K_CELL` | DataItem mit GridItem, TableItem | table cell mit TableCell | `cell` (`aria-rowindex`, `aria-colindex`, Spannen) | Text |
| `K_COLHEADER` | HeaderItem mit GridItem, TableItem | column header mit TableCell | `columnheader` | Text |
| `K_ROWHEADER` | HeaderItem mit GridItem, TableItem | row header mit TableCell | `rowheader` | Text |
| `K_LANDMARK` | Group mit einem LandmarkType | landmark oder form, mit dem Attribut `xml-roles` | ihr ARIA-Name | Gruppe |
| `K_TREE` | Tree | tree | `tree` | Liste |
| `K_TREEITEM` | TreeItem mit ExpandCollapse, SelectionItem | tree item mit dem Attribut `level` | `treeitem` (`aria-level`, `aria-expanded`) | Zeile |
| `K_RADIOGROUP` | Group („radio group“) | panel, `xml-roles` radiogroup | `radiogroup` | Gruppe |
| `K_TOOLBAR` | ToolBar | tool bar | `toolbar` | Gruppe |
| `K_TOOLTIP` | ToolTip | tool tip | `tooltip` | Text |
| `K_SEPARATOR` | Separator | separator | `separator` | Gruppe |
| `K_ALERT` | Text oder Group („alert“) mit LiveSetting, SystemAlert beim Erscheinen | notification, Attribut `live` | `alert` (`aria-live`) | Text |
| `K_STATUS` | StatusBar mit LiveSetting | status bar, Attribut `live` | `status` (`aria-live`) | Text |
| `K_LOG` | Text oder Group („log“) mit LiveSetting | log, Attribut `live` | `log` (`aria-live`) | Text |
| `K_METER` | ProgressBar („meter“) | level bar mit Value | `meter` | Fortschrittsbalken |
| `K_SPIN` | Spinner mit RangeValue | spin button mit Value | `<input type=number>` | Schieberegler |
| `K_SCROLLBAR` | ScrollBar mit RangeValue | scroll bar mit Value | `scrollbar` | Schieberegler |
| `K_ARTICLE` | Group („article“) | article | `article` | Gruppe |
| `K_FIGURE` | Group („figure“) | panel, `xml-roles` figure | `figure` | Gruppe |

Der LandmarkType von UI Automation ist Main, Navigation, Search oder Form. Die übrigen Bereiche sind Custom mit einem
LocalizedLandmarkType.

### Die Setter auf jeder Plattform

`parent` hat keine eigene Eigenschaft, er formt den Baum. Aus den übrigen wird:

| Setter | UI Automation | AT-SPI2 | Browser |
|---|---|---|---|
| `id64` | AutomationId | der Objektpfad | `data-key` |
| `name` | Name | Name | `aria-label` |
| `desc` | FullDescription, HelpText | Description | `aria-description` |
| `url` | Value | Hyperlink | nichts |
| `value_text` | nichts | Value | `aria-valuetext` |
| `range` | RangeValue | Value | `aria-valuenow` |
| `states` | IsRequiredForForm, IsDataValidForForm, AriaProperties und andere | die Zustände | `aria-required` und andere |
| `set_pos` | PositionInSet, SizeOfSet | `posinset`, `setsize` | `aria-posinset`, `aria-setsize` |
| `level` | Level | `level` | `aria-level` |
| `cell`, `span`, `grid` | Grid, GridItem, Table, TableItem | Table, TableCell | `aria-rowindex` und andere |
| `live` | LiveSetting | `live` | `aria-live` |
| `text_sel` | die Text-Patterns | die Auswahl von Text | die Auswahl des Feldes |

### Woher die Anfragen kommen

| System | Was ein Client aufruft |
|---|---|
| Windows | SetFocus, Invoke, Toggle, ScrollItem, ExpandCollapse, Value, RangeValue, die Text-Patterns und SelectionItem mit Select, AddToSelection und RemoveFromSelection |
| Linux, Aktionen | GrabFocus, die Aktionen click, expand, collapse, increment und decrement, Component.ScrollTo |
| Linux, Inhalt | Value, EditableText, Textcursor und Auswahl von Text, Selection am Behälter |
| Browser | Klick und Fokus des DOM, die Eingabe eines Bereichs- oder Zahlenfelds, Änderungen an Text und Auswahl. Ein Knoten außerhalb des Bildes wird vorher hineingescrollt. |

### Bildschirmlupen

Eine Bildschirmlupe folgt dem Fokus und dem Textcursor. Die eingebauten Textfelder melden ihren Textcursor. Ein eigenes
Text-Bedienelement ruft `ime_pos` mit dem Rechteck seines Textcursors auf, wie für die Eingabemethode auch.

Der Knoten eines fokussierten Textfelds trägt dann die Position des Textcursors, die Auswahl und das Rechteck des
Textcursors. In Rust liest du es mit `Node::caret_rect` und `char_rect(k)`. Am Textcursor ist das Rechteck genau, sonst
geschätzt.

**Windows**

* Im Fenster mit der Tastatur sitzt ein versteckter Textcursor des Systems. Bildschirmlupe und ZoomText lesen ihn über
  `GetGUIThreadInfo` und seine Positionsereignisse.
* Die Patterns Text und Text2 liefern den Text, seine Bereiche, `GetCaretRange` und die Auswahl. NVDA, Narrator und
  Bildschirmlupe nutzen sie.
* Ein bewegter Textcursor löst `TextSelectionChanged` aus.

**Linux**, für Orca und den Zoom von GNOME

* `CaretOffset` und `GetCharacterExtents` sagen, wo der Textcursor ist, in Bildschirmkoordinaten.
* `object:text-caret-moved` meldet einen bewegten Textcursor, auch wenn ein Textfeld den Fokus bekommt.
* `SetCaretOffset` und `SetSelection` bewegen den Textcursor.

### VoiceOver auf dem Mac

VoiceOver liest den Baum im Prozess der App. Der Code steht in `lib/plat/apple_mac_a11y.rs`. Jeder Knoten ist ein eigenes
Element der Barrierefreiheit und bleibt dasselbe, solange es sein Bedienelement gibt. Die View des Fensters ist selbst
kein Element, die Knoten hängen also direkt am Fenster.

| Element | Auf dem Mac |
|---|---|
| Schalter | ein Kontrollkästchen mit der Unterrolle `AXSwitch` |
| Tab | ein Optionsfeld mit `AXTabButton` |
| Überschrift | `AXHeading` mit ihrer Ebene als Wert |
| Passwortfeld | `AXSecureTextField` |
| Dialogfenster | `AXDialog` |
| App-Menü in der Menüleiste von macOS | ein echtes `NSMenu`, das VoiceOver ohne den Baum liest |

* **Namen** sind Titel, Beschreibung oder Wert, wie bei den Bedienelementen von AppKit.
* **Attribute** sind Werte, der Fokus und die Rahmen.
* **Aktionen** sind drücken, erhöhen und verringern sowie das Setzen von Wert, Fokus oder Auswahl. Ein Schritt ist 5 % des
  Bereichs eines Schiebereglers, wie unter Android.
* **Textfelder** antworten nach Zeichen, Zeilen, Einfügemarke, Auswahl und dem Rechteck eines Bereichs. So liest VoiceOver
  zeichen- und wortweise und folgt dem Textcursor.
* **Benachrichtigungen** melden Fokus, Werte, Titel, die Auswahl einer Liste, das Layout und Popup-Menüs, die auf- oder
  zugehen.

### VoiceOver auf dem iPhone

Der Code steht in `apple_ios_a11y.rs`. Die Knoten sind die Elemente der View des Hosts.

| Element | Auf dem iPhone |
|---|---|
| Liste, Dialog, Menü, Kasten mit Titel | ein Behälter |
| Tab-Leiste | ein Behälter, eine Tab Bar |
| alles andere | ein Element mit seinen Merkmalen: Überschrift, Taste, ausgewählt, anpassbar, nicht aktiv |
| Schalter | das Merkmal Umschalttaste, ab iOS 17 |

| Geste | Wirkung |
|---|---|
| Doppeltippen | klickt |
| auf einem Schieberegler nach oben oder unten streichen | stellt ihn |
| die Escape-Geste von VoiceOver | drückt Escape |

Jede Geste führt sofort einen Frame aus, damit VoiceOver den neuen Zustand liest.

Textfelder und die View sind `UITextInput`. VoiceOver liest und bewegt sich im Text. Die Tastatur sieht den Text um den
Textcursor und schreibt in den Preedit, also in den Text, der noch nicht fertig ist.

### Der Browser

Browser und Android halten eine Kopie des Baums. Nach jedem Frame schickt die Bibliothek nur die Unterschiede
(`plat::a11y::wire`): neue und geänderte Knoten, die Reihenfolge, wenn Knoten kamen oder gingen, und die Ereignisse. Im
Browser gehen sie vom WASM-Worker zur Seite.

Die Seite (`web/a11y.js`) legt für jeden Knoten ein durchsichtiges Element über den Canvas, genau an sein Rechteck. Diese
Elemente nehmen keine Zeigerereignisse an. Sie haben `opacity: 0` und stehen trotzdem im Barrierefreiheitsbaum des
Browsers.

* Der Fokus des DOM folgt dem der App, sobald die Tastatur (Tab, Pfeile) oder ein Screenreader ihn bewegt.
* Ein Zeiger auf dem Canvas gibt die Tastatur an das versteckte Textfeld zurück, über das Tippen und Eingabemethode
  laufen.
* Tasten, getippter Text, Eingabemethode und Einfügen erreichen die App von beiden Stellen aus auf dieselbe Weise.
* Ein Klick, ein bewegter Fokus, ein gestellter Regler, ein ersetzter Text und eine bewegte Auswahl werden zu den oben
  beschriebenen Aktionen.

### Android

Die Unterschiede gehen nach dem Frame an den Java-Host. `android/GalleryAccessibility.java` liefert virtuelle Views mit
ihren Grenzen auf dem Bildschirm. TalkBack kann damit:

* seinen Fokus bewegen und durch Berühren erkunden (Hover),
* klicken und fokussieren,
* den Fortschritt eines Schiebereglers setzen oder ihn scrollen,
* einen Text und eine Auswahl setzen.

Die App sendet die Ereignisse, die TalkBack spricht: Fokus, geänderter Text, geänderte Auswahl, Änderungen von Zustand
und Wert und ein Dialog, der erscheint.

**Rich Records unter Android**

| Eintrag | Wie Android ihn zeigt |
|---|---|
| Tabelle | eine Collection, Zellen und Köpfe mit ihrem Platz, für die Tabellennavigation von TalkBack |
| Baum | eine hierarchische Collection, die sich auf- und zuklappen lässt |
| Platz in einer Menge, Adresse eines Links, ungültiges Feld | als solche |
| Beschreibung | der Hinweistext (Hint) |
| Landmarke, Symbolleiste, Artikel, andere ohne eigene Klasse | eine Gruppe |

Die weiteren Aktionen sind anzeigen, aufklappen, zuklappen, erhöhen, verringern und auswählen. Die Hosts von Browser und
Android lesen diese Einträge im erweiterten Format (`a11y_wire::VERSION2`, `jfgui_a11y(2)`).

## Tests der Bibliothek selbst

Die brauchst du nur, wenn du an JFLib arbeitest.

| Test | Was er prüft |
|---|---|
| `plattest --test a11y` | die Abbildung, die Aktionen, den Textcursor und das Format von Browser und Android, ohne Fenster |
| `plattest --test a11y-rich` | Rich Records: Arten, Felder, Eltern, außerhalb des Bildes, Anfragen, Live-Änderungen, das erweiterte Format |
| `plattest --test uia` | Windows: die Anbieter von UI Automation über IUIAutomation |
| `plattest --test uia-rich` | Windows: die Rich Records über IUIAutomation |
| `plattest --test caret` | Windows: nur den Textcursor, den des Systems und TextPattern2. Öffnet für einige Sekunden ein Fenster. |
| `plattest --test a11y-mac` | macOS: die Elemente, wie AppKit sie VoiceOver gibt, in einem echten Fenster |
| `plattest --test a11y-ios` | iOS: die Elemente und `UITextInput` unter UIKit im Simulator |
| `plattest --test a11y-show` | zeigt die Demo, zum Prüfen von Hand mit einem Screenreader |
| `tools/platshared/atspi_bus.py` | Linux: die Brücke zu AT-SPI2 in WSL, mit einem nachgemachten Bus |

Sie prüfen auch eine Überschrift und ihre Ebene, etwa `heading(2, ..)` der Demo oder die Abschnittstitel der
Gallery.

### Die Tests starten

```sh
# macOS und der iOS-Simulator
python3 tools/apple.py gui build/mac/plattest --test a11y-mac
tools/apple.py simapp build/ios-sim/plattest --test a11y-ios

# Linux (WSL): --real nimmt at-spi2-core über libatspi, --rich liest die Seite mit Rich Records
python3 tools/platshared/atspi_bus.py --real
python3 tools/platshared/atspi_bus.py --rich

# der Browser: der Schattenbaum in Chromium
python build_rs.py app a11ytest --target web
node apps/a11ytest/tests/a11y_web.mjs build
node apps/androidGallery/tests/a11y_web.mjs build

# Android: der Provider der Debug-APK
adb shell am instrument -w -r org.jflib.gallery/.GalleryA11yInstrumentation
```

* Der Test der Brücke zu AT-SPI2 folgt mit und ohne `--real` dem Textcursor.
* Der Browsertest der androidGallery liest den Barrierefreiheitsbaum von Chromium über das DevTools-Protokoll. Er prüft
  Klicks, Werte, Tab, Tippen und Auswahlen. Playwright kommt aus `tools/tests/playwright.mjs`.
* `GalleryA11yInstrumentation` prüft den Android-Provider über UiAutomation, die Seite, die auch TalkBack benutzt.
