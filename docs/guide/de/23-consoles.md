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

## Eine echte Shell starten: `ui.vt`

`ui.terminal` ist eine Konsole, die deine App selbst füllt. Für ein Programm, das ein Terminal erwartet (eine Shell, vim,
top), gehören zwei andere Teile zusammen: `Command::spawn_pty` startet es in einem Pseudoterminal, `ui.vt` zeigt seinen
Bildschirm und sammelt Tasten und Maus dafür ein.

```rust
// Felder: screen: VtState (VtState::new(10_000) hebt 10.000 Zeilen auf), pty: Option<Pty>, buf: Vec<u8>,
// queue: Vec<u8>, started: bool; const T_SEND: u32 = 1, ein Zeitgeber

// in frame: der Bildschirm füllt seinen Platz; IDs ID_VT .. ID_VT + 6
ui.next_size(-1, -1);
for ev in ui.vt(ID_VT, &mut self.screen, 0) {
    if let VtEv::Resize(cols, rows) = ev {
        match &mut self.pty {
            Some(p) => drop(p.resize(cols, rows)),
            // das erste Layout: jetzt steht die Größe fest (später: die Shell ist beendet)
            None if !self.started => {
                self.started = true;
                self.pty = Command { program: "bash", args: &[], cwd: None, env: &[] }.spawn_pty(cols, rows).ok();
            }
            None => {}
        }
    }
}
self.send(ui);

// in command: das Programm hat etwas geschrieben oder ist beendet
UIC_WAKE => {
    if let Some(p) = &mut self.pty {
        if p.read(&mut self.buf) { self.screen.write(&self.buf); self.buf.clear(); }
        if p.ended().is_some() { self.pty = None; }
    }
    self.send(ui);   // Antworten auf Fragen des Programms
    return true;
}
// vielleicht ist jetzt Platz für den Rest
UIC_TIMER if arg == T_SEND => {
    self.send(ui);
    return false;
}

// was an das Programm geht: Tasten, eingefügter Text, die Maus, Antworten
fn send(&mut self, ui: &mut Ui) {
    self.queue.extend(self.screen.take_input());
    if let Some(p) = &mut self.pty {
        if let Ok(n) = p.write(&self.queue) { self.queue.drain(..n); }
        if !self.queue.is_empty() { ui.timer(T_SEND, 20); }   // den Rest später
    } else {
        self.queue.clear();   // niemand liest es mehr
    }
}
```

Das Pseudoterminal hat einen kleinen eigenen Thread, der das Fenster bei neuer Ausgabe weckt. Zum Lesen brauchst du also
keinen Zeitgeber, zum Schreiben schon: Ein beschäftigtes Programm nimmt einen langen eingefügten Text in Stücken, und
nichts weckt das Fenster, wenn wieder Platz ist.

> **Hinweis:** Solange der Bildschirm den Fokus hat, gehören ihm alle Tasten: Tab, Esc, Strg+W, Alt+Buchstabe. Die Kürzel,
> die deiner App bleiben sollen, nennst du in `VtState::app_key`; sie laufen dann aus deiner Befehlstabelle.

| Ereignis | Wann es kommt |
|---|---|
| `VtEv::Resize` | das Gitter hat sich geändert, auch beim ersten Layout |
| `VtEv::Open` | Strg+Klick: der Link dort oder die Textzeile mit der angeklickten Stelle |
| `VtEv::Menu` | ein Rechtsklick |

Ausgewählt wird mit der Maus (ein Doppelklick nimmt ein Wort, ein Dreifachklick eine Zeile), kopiert mit
Strg+Umschalt+C, eingefügt mit Strg+Umschalt+V, gesucht mit Strg+F, gescrollt mit dem Mausrad oder Umschalt+Bild auf.
Ein Programm, das die Maus verlangt, bekommt sie; mit Umschalt bleibt sie bei der App.

Windows braucht dafür Version 10 1809 oder neuer, Android und der Browser haben keine Prozesse. Ein vollständiges
Beispiel ist `apps/JFCode/src/term.rs`.
