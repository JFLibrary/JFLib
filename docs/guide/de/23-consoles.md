# 23. Konsolen: `ui.terminal`

`ui.terminal` ist eine Konsole mit Befehlszeile, für die CLI eines Routers, eine Shell wie unter Linux oder ein Log. Sie
hebt die alte Ausgabe auf, versteht Farben und bringt eine Eingabezeile mit Verlauf, Vervollständigung und Suche mit.
Deine App hält pro Konsole einen `TermState` und beantwortet ihre Ereignisse.

Der Code steht in `lib/ui/term.rs`. Das Beispiel `apps/termtest` zeigt eine Router-Konsole nach Art von IOS, dem System der
Geräte von Cisco, und eine nachgemachte Shell.

## Eine Konsole bauen

Lade zuerst eine Schrift mit fester Breite. Bette sie in die App ein, mit ihrer Lizenz daneben:

```rust
static MONO: &[u8] = include_bytes!("../../../lib/doc_view/assets/DejaVuSansMono.ttf"); // von apps/NAME/src/main.rs aus

fn init(&mut self, ui: &mut Ui) -> bool {
    let f = ui.text.load_mem(MONO, 0);   // eine Monospace-Schrift einbetten (Lizenz daneben)
    if f >= 0 { ui.mono_font_set(f as u32); }
    self.con.set_prompt("Router#");
    true
}
```

Zeichne die Konsole dann in jedem Frame und behandle, was sie meldet:

```rust
// in frame: die Konsole füllt ihren Platz; Ids ID_CON .. ID_CON + 7
ui.next_size(-1, -1);
for ev in ui.terminal(ID_CON, &mut self.con, TF_QHELP | TF_CTRL_SHIFT6) {
    match ev {
        TermEv::Submit(line) => self.run(ui, &line),        // schon angezeigt und im Verlauf
        TermEv::Help(line) => self.con.write_str(&help(&line)),
        TermEv::Complete { line, caret } => self.con.complete_reply(&complete(&line, caret), &[] as &[&str]),
        TermEv::Interrupt => self.stop_job(),
        _ => {}
    }
}
```

> **Hinweis:** Eine Konsole belegt acht Ids, von ihrer eigenen bis Id + 7.

| Ereignis | Wann es kommt |
|---|---|
| `TermEv::Submit` | Enter wurde gedrückt. Die Zeile ist schon angezeigt und steht im Verlauf. |
| `TermEv::Complete` | Tab wurde gedrückt. Antworte mit `complete_reply`. |
| `TermEv::Help` | `?` wurde getippt, nur mit `TF_QHELP` |
| `TermEv::Interrupt` | Strg+C ohne Auswahl |
| `TermEv::PagerQuit` | der [Pager](#lange-ausgaben-seitenweise-zeigen) wurde verlassen |
| `TermEv::Raw` | eine Taste, nur im Modus `TM_RAW` |

| Flag | Wirkung |
|---|---|
| `TF_QHELP` | ein getipptes `?` ergibt `TermEv::Help` statt eines Zeichens |
| `TF_CTRL_SHIFT6` | auch Strg+Umschalt+6 unterbricht |
| `TF_NO_INPUT` | nur Ausgabe, keine Eingabezeile |
| `TF_NO_FRAME` | kein Rahmen |

## Ausgabe schreiben

`write(&[u8])` und `write_str` nehmen UTF-8 mit einem Teil der ANSI-Steuercodes:

| Code | Wirkung |
|---|---|
| SGR | Farben und Attribute. Die 16 Farben kommen aus dem Theme, sie passen also zu hell, dunkel und hohem Kontrast. |
| `\r`, `\t`, Backspace | wie üblich |
| `ESC[K` | löscht die Zeile ab dem Cursor |
| `ESC[2J` | leert den Bildschirm, indem er weiterscrollt |
| `ESC[nC/D/G` | bewegt den Cursor in der Zeile |
| BEL | die Konsole blinkt auf |

### Lange Ausgaben seitenweise zeigen

Rufe `pager(true)` auf, schreibe alles, und rufe dann `pager(false)` auf. Die Konsole zeigt einen Bildschirm nach dem anderen
und wartet mit `pager_text`, im Standard `" --More-- "`.

| Taste | Wirkung |
|---|---|
| Leertaste | die nächste Seite |
| Enter | die nächste Zeile |
| q, Esc, Strg+C | beendet die Ausgabe (`TermEv::PagerQuit`) |

`page_len` legt eine feste Zahl von Zeilen pro Seite fest, wie `terminal length` bei IOS. JFNetworker nimmt 23.

## Den Modus der Eingabe umschalten

`set_mode` sagt, was mit den Tasten passiert:

| Modus | Einsatz |
|---|---|
| `TM_LINE` | die normale Eingabezeile |
| `TM_BUSY` | während ein Befehl läuft. Es gibt keine Eingabezeile. Was getippt wird, wartet und kommt später zurück, ein `Submit` pro Zeile. Strg+C unterbricht weiterhin. |
| `TM_RAW` | jede Taste kommt als `TermEv::Raw` an |
| `TM_SECRET` | ein Passwort, beim Tippen wird nichts angezeigt |

Solange eine Konsole beschäftigt ist oder Seiten zeigt, hält sie mit dem Fokus die Tastatur fest wie ein Textfeld. Einfache
Tasten lösen also keine Tastenkürzel aus. Auch Strg+Z und Strg+Y bleiben bei ihr, und das Rückgängig der App
(`ui.undo_keys`) läuft nicht.

## Was man in der Konsole tun kann

| Aktion | So geht es |
|---|---|
| auswählen | mit der Maus |
| kopieren | Strg+C mit einer Auswahl oder Strg+Umschalt+C |
| einfügen | mehrere Zeilen werden nacheinander abgeschickt |
| suchen | Strg+F |
| scrollen | Mausrad, Bild auf, Bild ab |

Neue Ausgaben bewegen die Ansicht nicht, solange jemand nach oben gescrollt hat. Stattdessen erscheint eine Schaltfläche "Neue
Ausgabe". Die Eingabezeile beruht auf `textbox_surface`. Eingabemethoden, Zwischenablage und Auswahl arbeiten also wie in
einem Textfeld.

## Eine Konsole testen

Jede sichtbare Zeile ist ein `K_TEXT`-Eintrag im Widget-Baum, und die Eingabezeile ist das Textfeld `ID_CON + 1`:

```uis
# die privilegierte Ebene von termtest
type "enable\n"
expect text:"Router#" exists

# die Eingabezeile
type "show "
expect #1001 text "show "
```

Eingefügte und vorausgetippte Zeilen folgen im Abstand von 16 ms. Schreibe `wait 50`, bevor du die späteren prüfst.
