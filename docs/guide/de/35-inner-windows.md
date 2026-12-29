# 35. Fenster in einem Bereich, Taskleiste und Vollbild

Manche Apps beherbergen eigene Programme oder Dokumente: ein kleiner Desktop in einem Fenster oder eine IDE mit
Editorfenstern. Dafür hat JFLib Fenster in einem Bereich des App-Fensters, mit Titelleisten, Verschieben,
Größenänderung, Einrasten und einer Taskleiste. Das Kapitel zeigt auch, wie ein Fenster den ganzen Bildschirm füllt.

| Du möchtest | Lies |
|---|---|
| Fenster in einem Bereich zeigen | [Fenster in einem Bereich zeigen](#fenster-in-einem-bereich-zeigen) |
| wissen, was Benutzer damit machen können | [Was der Benutzer tun kann](#was-der-benutzer-tun-kann) |
| die Fenster aus dem Code steuern, die Sitzung sichern | [Die Fenster aus dem Code steuern](#die-fenster-aus-dem-code-steuern) |
| eine Taskleiste einbauen | [Eine Taskleiste einbauen](#eine-taskleiste-einbauen) |
| den ganzen Bildschirm füllen | [Vollbild](#vollbild) |

## Fenster in einem Bereich zeigen

Die Bibliothek zeichnet die Fenster, deine App füllt sie. Das geht wie beim Docking-Bereich aus
[Kapitel 15](15-data-views.md). Der Code steht in [`ui/desk.rs`](../../../lib/ui/desk.rs).

Deine App merkt sich zwei Dinge: `desk`, einen `DeskState` mit den Plätzen der Fenster, und eine Liste dessen, was
offen ist.

```rust
// Zustand: desk: DeskState (DeskState::new(), desk.set_reserve([0, 0, 0, 40]) für eine Taskleiste
// im Bereich), progs: Vec<Prog> (die offenen Programme mit Schlüssel, Titel und Symbol)
let wins: Vec<DeskWin> = self.progs.iter().map(|p| DeskWin::new(p.key, &p.title, p.icon).min(240, 120)).collect();
ui.next_size(SIZE_FILL, SIZE_FILL);
ui.desk_begin(ID_DESK, &mut self.desk, &wins);
while let Some(key) = ui.desk_next(&mut self.desk) {
    // der Inhalt des Fensters: eine senkrechte Box, die abschneidet, von hinten nach vorn
    if let Some(p) = self.progs.iter_mut().find(|p| p.key == key) {
        p.draw(ui);
    }
}
ui.desk_taskbar_begin(ID_DESK); // nimmt den freigehaltenen Streifen unten im Bereich
ui.button(ID_START, "Start"); // eigene Elemente der App vor ...
ui.desk_taskbar(ID_DESK, &mut self.desk, 0);
ui.text(TS_CAPTION, &self.clock); // ... und nach den Schaltflächen der Fenster
ui.desk_taskbar_end();
for ev in ui.desk_end(&mut self.desk) {
    if let DeskEv::Close(key) = ev {
        self.progs.retain(|p| p.key != key); // oder erst fragen: "Änderungen speichern?"
        self.desk.forget(key);
    }
}
```

Schritt für Schritt:

1. `desk_begin` bekommt die Liste der offenen Fenster, in jedem Frame neu.
2. `desk_next` gibt dir ein Fenster nach dem anderen, und du zeichnest seinen Inhalt. Minimierte Fenster fehlen. Die
   Reihenfolge geht von hinten nach vorn. So wird das oberste Fenster zuletzt gezeichnet und bekommt den Mauszeiger.
3. Die [Taskleiste](#eine-taskleiste-einbauen) ist optional.
4. `desk_end` sagt, was der Benutzer getan hat.

### Ein Fenster beschreiben

`DeskWin::new(key, title, icon)` beschreibt ein Fenster. Der Schlüssel gehört deiner App. Er muss gleich bleiben
und darf nicht 0 sein. Zwei Aufrufe setzen Größen in DIP, ohne die Titelleiste:

| Aufruf | Bedeutung |
|---|---|
| `.min(w, h)` | die kleinste Größe des Inhalts |
| `.size(w, h)` | die erste Größe des Inhalts |

`.flags(DWF_*)` ändert, was das Fenster kann:

| Flag | Wirkung |
|---|---|
| `DWF_NOCLOSE` | keine Schaltfläche zum Schließen |
| `DWF_NOMIN` | kein Minimieren |
| `DWF_NOMAX` | kein Maximieren |
| `DWF_FIXED` | keine Größenänderung, kein Maximieren, keine Hälften |
| `DWF_MAXIMIZED` | ein neues Fenster startet maximiert, zum Beispiel für eine IDE |
| `DWF_NOTASK` | keine Schaltfläche in der Taskleiste |

Ein Schlüssel, den der Zustand noch nicht kennt, ist ein neues Fenster. Es wird von links oben aus versetzt
angeordnet, kommt nach vorn und wird aktiv. Ein schon offenes Fenster holst du mit `desk.activate(key)` nach vorn.

### Auf den Benutzer reagieren

`desk_end` gibt eine Liste von Ereignissen zurück. Die Ereignisse der Taskleiste kommen mit dem nächsten `desk_end`.

| Ereignis | Wann es kommt |
|---|---|
| `DeskEv::Close` | die Schaltfläche, das Menü oder die Taskleiste will schließen. Deine App entscheidet. |
| `Activate` | das Fenster wurde das aktive |
| `Move`, `Resize` | der Benutzer hat nach dem Verschieben oder der Größenänderung losgelassen |
| `State` | das Fenster wurde minimiert, maximiert, wiederhergestellt oder eingerastet |

## Was der Benutzer tun kann

### Mit der Maus

| Aktion | Wirkung |
|---|---|
| Irgendwo in ein Fenster klicken | holt es nach vorn |
| Die Titelleiste ziehen | verschiebt das Fenster. Ein maximiertes oder eingerastetes bekommt unter dem Mauszeiger seine Größe zurück. Die Kanten haften an den Kanten des Bereichs. |
| Ziehen, bis der Mauszeiger am linken oder rechten Rand ist | füllt diese Hälfte. Eine Vorschau zeigt, wo. |
| Ziehen, bis der Mauszeiger am oberen Rand ist | füllt den ganzen Bereich |
| Eine Kante oder Ecke ziehen | ändert die Größe, bis hinunter zum Minimum |
| Doppelklick auf die Titelleiste | maximiert oder stellt wieder her |
| Klick auf das Symbol, Rechtsklick auf die Titelleiste | öffnet das Menü: Wiederherstellen, Minimieren, Maximieren, Schließen |
| Esc beim Ziehen | bricht das Ziehen ab |

Die Griffe für die Größe reichen 4 DIP über den Rahmen hinaus, an den Ecken sind es Quadrate von 12 DIP. Maximierte
Fenster füllen den Bereich ohne den freigehaltenen Streifen. Wird der Bereich kleiner, bleiben von jedem Fenster die
Titelleiste und 64 DIP sichtbar. Sein Platz im Zustand ändert sich dabei nicht.

### Mit der Tastatur

Diese Tasten wirken, solange der Fokus im Bereich liegt oder nirgends:

| Taste | Wirkung |
|---|---|
| Alt+F6 | das nächste Fenster. Das aktive geht nach hinten. |
| Alt+Umschalt+F6 | das vorige Fenster |
| Alt+F10 | maximiert das aktive Fenster oder stellt es wieder her |
| Alt+F9 | minimiert es |
| Alt+- | öffnet sein Menü |

Keine davon stört den Code-Editor oder die Textfelder. Unter GNOME kann die Shell Alt+F6 und Alt+F10 für sich
behalten. Willst du andere Tasten, binde `DeskState::cycle`, `toggle_max` und `minimize` an eigene Befehle.

### Wohin der Fokus geht

Der Inhalt des aktiven Fensters bekommt die Tasten. Wird ein Fenster aktiv, kehrt der Fokus zu dem Bedienelement
zurück, das ihn dort zuletzt hatte, sonst zum ersten Tabstopp. Tab geht nie in die Fenster dahinter, denn deren
Bedienelemente sind keine Tabstopps.

Jedes Fenster ist ein Bereich für F6. Kommt der Fokus in einem hinteren Fenster an, holt das dieses Fenster nach vorn.
Das passiert durch F6, einen Screenreader oder `focus(id)`.

## Die Fenster aus dem Code steuern

`DeskState` enthält gewöhnliche Daten, die du jederzeit ändern kannst:

| Aufruf | Was er tut |
|---|---|
| `activate(key)` | holt das Fenster nach vorn und macht es aktiv |
| `minimize`, `maximize`, `restore` | wie der Benutzer es tun würde |
| `toggle_max` | maximiert oder stellt wieder her |
| `snap(key, DW_LEFT)`, `snap(key, DW_RIGHT)` | füllt eine Hälfte. Mit `0` geht es zurück an seinen Platz. |
| `cycle` | das nächste oder vorige Fenster |
| `set_rect` | setzt den Platz eines Fensters |
| `forget` | nimmt ein geschlossenes Fenster aus dem Zustand |
| `reset` | vergisst alle Fenster |
| `set_reserve` | hält einen Streifen frei, für eine Taskleiste. Wird nicht gesichert. |

Und so fragst du ihn ab:

| Aufruf | Antwort |
|---|---|
| `order` | die Fenster von hinten nach vorn |
| `active` | das aktive Fenster |
| `state` | die Bits `DW_MAX`, `DW_MIN`, `DW_LEFT`, `DW_RIGHT` |
| `rect` | der Platz eines Fensters |
| `contains` | ob der Zustand ein Fenster kennt |

Plätze sind logisch gemeint: in DIP von der Anfangsecke des Bereichs aus. Ein gespiegeltes Fenster (RTL) zeigt sie
gespiegelt, mit den Schaltflächen der Titelleiste auf der linken Seite.

### Die Sitzung sichern

`save()` macht aus dem Zustand einen Text, `load(text)` liest ihn wieder ein. Die Fenster stehen von hinten nach
vorn:

```syntax
desk 1
win KEY X Y W H STATE
active KEY
```

## Eine Taskleiste einbauen

`desk_taskbar` zeigt eine Schaltfläche pro Fenster, mit Symbol und Titel, in der Reihenfolge der `DeskWin`-Liste. Die
des aktiven Fensters ist gedrückt, die der minimierten sind abgeblendet. Ein Startmenü, eine Uhr oder ein Tray sind
deine eigenen Elemente darum herum, wie im [Beispiel](#fenster-in-einem-bereich-zeigen).

| Aktion | Wirkung |
|---|---|
| Klick | macht das Fenster aktiv. Ein minimiertes kommt so zurück, wie es war. |
| Klick auf die Schaltfläche des aktiven Fensters | minimiert es |
| Rechtsklick, Menütaste | öffnet das Menü des Fensters |
| Tab, dann Pfeiltasten | alle Schaltflächen sind ein Tabstopp, die Pfeile wechseln darin |

Was nicht hineinpasst, kommt in ein Menü „Weitere Fenster“ am Ende. Das aktive Fenster bleibt immer in der Reihe. Mit
dem Flag `DTB_ICONS` siehst du nur Symbole.

## Vollbild

`ui.window_fullscreen(id, on)` legt ein Fenster über seinen ganzen Monitor, ohne Rahmen. Mit `false` kehrt es an
seinen Platz und zu seinem Rahmen zurück. Die `id` ist 0 für das Hauptfenster, sonst die Id eines Werkzeugfensters.

`window_state(id) & UWS_FULLSCREEN` nennt den Zustand sofort.

### F11 belegen

Die Bibliothek belegt keine Taste für das Vollbild. Üblich ist F11, und deine App trägt sie in die Befehlstabelle ein:

```rust
Command::new(CMD_FULL, "Vollbild", 0, 0, VK_F11, 0)
```

In `App::command` schaltest du dann um:

```rust
ui.window_fullscreen(0, ui.window_state(0) & UWS_FULLSCREEN == 0)
```

Auch Esc gehört deiner App. Beende das Vollbild damit nur dort, wo nichts anderes Esc braucht.

### Wenn das System oder der Benutzer umschaltet

Die Plattform oder der Benutzer kann das Vollbild ohne deine App beenden oder starten. Der Zustand folgt, und
`App::command(UIC_FULLSCREEN, id)` kommt an.

### Was mit der Titelleiste passiert

* Ein Werkzeugfenster legt Titelleiste und Rahmen der Bibliothek ab, solange es den Bildschirm füllt.
* Auch die Titelleiste der Bibliothek am Hauptfenster verschwindet (Wayland ohne Dekorationen).
* Eine App mit `AF_CUSTOM_TITLEBAR` lässt ihre eigene Titelleiste weg, solange `UWS_FULLSCREEN` gesetzt ist.

### Vollbild auf jedem System

| System | So geht es |
|---|---|
| Windows | ein randloses Popup über dem Monitor. Platz und Stil kommen danach zurück. |
| macOS | das `toggleFullScreen:` des Fensters |
| Linux, X11 | `_NET_WM_STATE_FULLSCREEN` |
| Linux, Wayland | `xdg_toplevel.set_fullscreen`. Die Zustände im Configure-Ereignis melden es. Werkzeugfenster, die in ihrem Besitzer gezeichnet werden (`WST_CHILD`), tun nichts. |
| Browser | die Fullscreen-API. Sie braucht einen Klick oder eine Taste von gerade eben. Sonst lehnt der Browser ab, und `UIC_FULLSCREEN` meldet es. |
| Android, iOS | es passiert nichts, die App hat schon den ganzen Bildschirm |

> **Hinweis:** Ein Fenstermanager kann die Bitte stillschweigend ignorieren. Dann bleibt `UWS_FULLSCREEN` so, wie die App
> es verlangt hat. Das kam bei WSLg direkt nach dem Maximieren vor.

## Einzelheiten

### Screenreader

* Jedes sichtbare Fenster ist ein Dialog, der nach seinem Titel heißt. Ein maximiertes hat dahinter „ (maximiert)“.
  Das aktive Fenster ist ausgewählt.
* Die Schaltflächen seiner Titelleiste („Minimieren: Editor“ und so weiter) und sein Inhalt hängen im Baum darin.
  Das gilt auch, wo ein Fenster darüber sie verdeckt, denn die Einträge sind nach ihrer Reihenfolge zugeordnet
  (`a11y.rs`).
* Minimierte Fenster werden in der Taskleiste genannt, mit „ (minimiert)“.

### Zeichnen und Styles

Ein verschobenes Fenster zeichnet nur die Zellen neu, die es verlassen hat, und die, die es verdeckt. Ein Style kann
diese Zeichenfunktionen von `StyleShell` ersetzen:

| Funktion | Zeichnet |
|---|---|
| `desk_bg` | den Hintergrund des Bereichs |
| `desk_window` | Schatten, Fläche und Rahmen eines Fensters |
| `desk_titlebar` | seine Titelleiste |
| `desk_button` | die Schaltflächen darin, standardmäßig die Titelleisten-Schaltflächen des Styles |
| `desk_snap` | die Vorschau beim Einrasten |
| `taskbar` | die Fläche der Taskleiste |
| `taskbar_button_size`, `taskbar_button` | die Größe einer Schaltfläche in der Taskleiste und die Schaltfläche |

Die mitgelieferten Funktionen benutzen die Tokens des Themes. Bei hohem Kontrast zeichnen sie keine Schatten, Rahmen von
2 px und das aktive Fenster in der Akzentfarbe. NetLab hat eigene. Die Größen kommen aus `SM_WIN_TBH_DIALOG`,
`SM_CAP_W_TOOL`, `SM_WC_TITLE_PAD`, `SM_GRIP_CORNER` und `SM_CAP_LEFT` des Styles.

### Tests

Ein Lauf ohne Fenster merkt sich den Vollbild-Zustand. In einem Skript prüfst und änderst du ihn:

```uis
expect window main fullscreen
system fullscreen off               # die Plattform hat umgeschaltet: UIC_FULLSCREEN
expect window main windowed
```

`expect window` nimmt auch die Id eines anderen Fensters, und auf `system fullscreen on` oder `off` kann eine folgen.

Die Tests der Bibliothek liegen in `apps/desktest`. Jedes Skript hat ein Thema, und alle laufen mit `--verify-dirty`:

```text
tests/move.uis      resize.uis   maxmin.uis   keys.uis         snap.uis   taskbar.uis
tests/shrink.uis    save.uis     rtl.uis      fullscreen.uis   a11y.uis   shots.uis
```

`desktest --check-fullscreen` prüft die Plattform mit echten Fenstern unter Windows, X11 und Wayland.
`tests/fullscreen_web.mjs` macht das für die Fullscreen-API des Browsers.
