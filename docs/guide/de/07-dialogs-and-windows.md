# 7. Dialoge, Fenster, Titelleiste, Dateien

In diesem Kapitel geht es um alles rund um den eigentlichen Inhalt deiner App. Deine App stellt eine Frage,
öffnet ein zweites Fenster oder den Dateidialog des Systems, schickt eine Benachrichtigung oder nimmt Dateien
an, die der Benutzer auf ihr ablegt. All das entsteht in derselben Funktion `frame` wie der Rest der Oberfläche.

| Du möchtest | Lies |
|---|---|
| etwas fragen oder vor dem Schließen warnen | [Den Benutzer mit einem Dialog fragen](#den-benutzer-mit-einem-dialog-fragen) |
| eine Meldung oder eine Statusleiste zeigen | [Meldungen und eine Statusleiste zeigen](#meldungen-und-eine-statusleiste-zeigen) |
| Änderungen rückgängig machen lassen | [Rückgängig und Wiederholen](#rückgängig-und-wiederholen) |
| ein Werkzeugfenster oder ein zweites App-Fenster öffnen | [Weitere Fenster öffnen](#weitere-fenster-öffnen) |
| nur eine laufende Kopie der App erlauben | [Die App nur einmal starten](#die-app-nur-einmal-starten) |
| Benachrichtigungen schicken | [Benachrichtigungen und der Infobereich](#benachrichtigungen-und-der-infobereich) |
| eine eigene Titelleiste zeichnen | [Titelleiste](#titelleiste) |
| den Benutzer eine Datei wählen lassen | [Einen Dateidialog öffnen](#einen-dateidialog-öffnen) |
| etwas in der App oder zu anderen Programmen ziehen | [Drag and Drop](#drag-and-drop) |

## Den Benutzer mit einem Dialog fragen

Ein Inhaltsdialog liegt über deinem Fenster und dunkelt es ab. Der Benutzer muss antworten, bevor es weitergeht.
Dieser fragt, ob gespeichert werden soll:

```rust
// Zustand: dlg_open: Shared<i32> (Shared::new(0)); geöffnet mit self.dlg_open.set(1)
let dlg = self.dlg_open.clone();
if ui.dialog_begin(ID_DLG, "Änderungen speichern?", &dlg) {
    ui.text(TS_BODY | TX_WRAP, "Möchten Sie die Änderungen speichern?");
    match ui.dialog_buttons(Some("Speichern"), Some("Nicht speichern"), Some("Abbrechen")) {
        DLG_PRIMARY => ui.cmd_run(CMD_SAVE, 0), // die Arbeit passiert in App::command
        DLG_SECONDARY => ui.quit(),
        _ => {}                                 // DLG_NONE, DLG_CLOSE
    }
}
ui.dialog_end(); // immer
```

Der Dialog ist offen, solange `dlg_open` nicht 0 ist. Der Typ ist `Shared<i32>`, weil auch die Bibliothek
hineinschreibt: Esc und jede Schaltfläche setzen ihn auf 0 zurück.

Kam die Frage, weil der Benutzer das Fenster schließt, muss `CMD_SAVE` auch die App beenden: Rufe `ui.quit()` auf, sobald
das Speichern geklappt hat. Scheitert es, bleibt das Fenster offen.

`dialog_buttons` nimmt bis zu drei Beschriftungen, `None` lässt eine Schaltfläche weg:

| Schaltfläche | Ergebnis |
|---|---|
| die erste, die Hauptaktion | `DLG_PRIMARY` |
| die zweite | `DLG_SECONDARY` |
| die dritte, sie schließt den Dialog | `DLG_CLOSE` |
| noch keine gedrückt | `DLG_NONE` |

> **Hinweis:** Gib Dialoge und Fenster am Ende von `frame` aus, damit sie über allem anderen liegen.

`ui.modal_active()` sagt, ob ein Dialog offen ist. Frage danach, bevor du eigene Tastenkürzel behandelst.

### Vor dem Schließen nach ungespeicherten Änderungen fragen

Schließt der Benutzer das Fenster, bekommt deine App den Befehl `UIC_CLOSE`. Gib `true` zurück, um das Fenster
offen zu lassen, und zeige deinen Dialog:

```rust
UIC_CLOSE => {
    if !self.modified {
        return false; // nicht behandelt: das Fenster schließt sich
    }
    self.dlg_open.set(1); // erst fragen; true lässt das Fenster offen
}
```

Rufe `ui.quit()` auf, wenn sich der Benutzer entschieden hat.

## Meldungen und eine Statusleiste zeigen

Eine Infoleiste ist ein farbiger Streifen mit einer Meldung. Sie unterbricht den Benutzer nicht:

```rust
if self.saved && ui.infobar(ID_INFO, IB_SUCCESS, "Gespeichert", "Die Datei wurde gespeichert.") & EV_ACT != 0 {
    self.saved = false; // ihre Schaltfläche zum Schließen wurde geklickt
}
```

Das zweite Argument legt die Art fest: `IB_INFO`, `IB_SUCCESS`, `IB_WARNING` oder `IB_ERROR`.

Eine Statusleiste steht am Ende der Hauptbox. Texte und Trennlinien kommen zwischen ihre beiden Aufrufe:

```rust
ui.statusbar_begin();
ui.text(TS_CAPTION, "Zeile 12");
ui.separator();
ui.text(TS_CAPTION, "UTF-8");
ui.statusbar_end();
```

## Rückgängig und Wiederholen

`ui::History<S>` zeichnet die Änderungen am eigenen Zustand `S` deiner App auf. Für einen kleinen Zustand, der
sich klonen lässt, genügt ein `Snapshot` mit dem Wert davor und danach:

```rust
let edit = Snapshot::new("Farbe", before, after).merging(KEY_COLOR); // ein Schritt für das ganze Ziehen
self.history.apply(&mut self.state, Box::new(edit));

match ui.undo_keys() {
    Some(true) => { self.history.undo(&mut self.state); }
    Some(false) => { self.history.redo(&mut self.state); }
    None => {}
}
```

`ui.undo_keys()` liefert `Some(true)` bei Strg+Z und `Some(false)` bei Strg+Y oder Strg+Umschalt+Z. Solange ein
Textfeld die Tastatur hat, liefert es `None`, denn ein Textfeld macht selbst rückgängig.

| Funktion | Bedeutung |
|---|---|
| `h.apply(&mut state, edit)` | führt eine Änderung aus und zeichnet sie auf |
| `h.undo(&mut state)`, `h.redo(..)` | einen Schritt zurück oder vor |
| `undo_label()` | der Name des Schritts, für einen Menüeintrag wie „Rückgängig: …“ |
| `undo_value()`, `redo_value()` | der Schritt als Daten (`Edit::value`). So siehst du, was für eine Änderung es ist, bevor sie läuft. |
| `group_begin`, `group_end` | macht aus mehreren Änderungen einen Schritt |
| `mark_saved()`, `dirty()` | merkt sich den gespeicherten Zustand und sagt, ob der jetzige davon abweicht |
| `mark_unsaved()` | der Zustand gilt als ungespeichert, etwa bei einer wiederhergestellten Kopie |

Für einen großen Zustand schreibst du ein eigenes `Edit`. Es hat `apply`, `revert` und `label`. Mit dem
optionalen `merge` werden mehrere Änderungen zu einem Schritt. Bei Snapshots erledigt das `.merging(key)`:
Schritte mit demselben Schlüssel werden zu einem.

## Weitere Fenster öffnen

Ein zweites Fenster ist ein echtes Fenster des Systems. Dasselbe `frame` baut es auf, und es hat seinen eigenen
Zustand der Oberfläche. Hier ist ein kleines Werkzeugfenster mit einem Schieberegler:

```rust
// Zustand: win_open: Shared<i32>, win_rect: Shared<WinRect> (WinRect::new(0, 0, 260, 0, 0))
let (wo, wr) = (self.win_open.clone(), self.win_rect.clone());
if ui.window_begin(ID_WIN, "Werkzeuge", Some(&wo), WF_TOOL | WF_AUTOHEIGHT, Some(&wr)) {
    ui.box_begin(0, BOX_V | PAD_12, 8);
    ui.slider(ID_WIN_SIZE, &mut self.size, &RG_SIZE);
    ui.box_end();
}
ui.window_end(); // immer
```

| Argument | Bedeutung |
|---|---|
| Id | die Id des Fensters |
| Titel | der Text in seiner Titelleiste |
| offen | nicht 0, solange das Fenster offen ist. Beim Schließen wird es 0. |
| Flags | die Art des Fensters, siehe unten |
| Rechteck | Ort und Größe in DIP, also in Pixeln, die nicht von der Skalierung abhängen. Die Bibliothek schreibt zurück, was der Benutzer ändert. |

| Flag | Bedeutung |
|---|---|
| `WF_TOOL` | ein Werkzeugfenster |
| `WF_DIALOG` | ein Dialogfenster. `dialog_buttons` erzeugt dann seine Fußzeile. |
| `WF_MODAL` | mit `WF_DIALOG`: Der Benutzer muss zuerst hier antworten |
| `WF_RESIZABLE` | der Benutzer kann die Größe ändern |
| `WF_NOCLOSE` | keine Schaltfläche zum Schließen |
| `WF_AUTOHEIGHT` | so hoch wie der Inhalt |
| `WF_APP` | ein unabhängiges Fenster, siehe [Ein unabhängiges App-Fenster öffnen](#ein-unabhängiges-app-fenster-öffnen) |

Es gibt noch ein paar Flags, [API.md](../../API.md) nennt alle `WF_*`. Diese Funktionen steuern ein offenes Fenster:

| Funktion | Zweck |
|---|---|
| `window_place` | verschiebt es und ändert die Größe |
| `window_state` | sagt, ob es offen, sichtbar, aktiv oder minimiert ist |
| `window_activate` | gibt ihm die Tastatur |
| `window_destroy` | gibt seinen Zustand und seine Puffer frei |

### Ein unabhängiges App-Fenster öffnen

`WF_APP` ist für ein zweites Hauptfenster gedacht, etwa das private Fenster eines Browsers. Es hat seine eigene
Schaltfläche in der Taskleiste. Anders als andere Fenster wird es nicht zusammen mit dem Hauptfenster minimiert,
versteckt oder darüber gehalten. Die Bibliothek zeichnet ihm keine Titelleiste, das macht deine App wie im
Hauptfenster:

```rust
let (open, rect) = (self.private_open.clone(), self.private_rect.clone());
if ui.window_begin(ID_PRIVATE, "Privates Fenster", Some(&open), WF_APP | WF_RESIZABLE, Some(&rect)) {
    ui.titlebar_begin("Privates Fenster", IC_PRIVATE);
    self.tabs(ui);                  // eigene Bedienelemente der Titelleiste
    ui.titlebar_end();              // Minimieren, Maximieren, Schließen dieses Fensters
    self.page(ui);
}
ui.window_end();
```

Gib ihm ein `WinRect` mit seiner Größe. Schließt der Benutzer das Hauptfenster, endet die App trotzdem.

Zum Testen hat `apps/viewtest` das Skript `tests/appwin.uis`, und `viewtest --app-window` öffnet das Fenster
gleich beim Start. Echte Fenster unter X11 und Wayland prüft dieser Befehl, mit `x11` oder `wayland` am Ende:

```sh
python tools/x11check.py appwin --backend x11
```

### Unterschiede zwischen den Plattformen

| System | Werkzeug- und Dialogfenster | `WF_APP` |
|---|---|---|
| Windows | Fenster, die dem Hauptfenster gehören | ein Fenster der obersten Ebene mit eigener Schaltfläche in der Taskleiste |
| X11 | Fenster, die dem Hauptfenster gehören | ein Fenster der obersten Ebene vom Typ normal, ohne `WM_TRANSIENT_FOR`. Der Fenstermanager setzt seinen Ort. |
| Wayland | Werkzeugfenster sind Kindfenster, siehe unten. Dialoge zentriert der Compositor. | ein `xdg_toplevel` ohne Elternfenster. Wayland verrät seinen Ort nicht. |
| macOS | Fenster, die dem Hauptfenster gehören | vorerst ein Fenster, das dem Hauptfenster gehört, ohne eigene Schaltfläche in der Taskleiste. Derselbe Code funktioniert. |

Unter Wayland kann ein Programm seine Fenster der obersten Ebene nicht selbst platzieren. GNOME, KDE und WSLg
setzen ein Fenster in die Mitte seines Besitzers. Deshalb ist ein Werkzeugfenster (`WF_TOOL` ohne `WF_DIALOG`)
dort ein Kindfenster, eine Subsurface seines Besitzers (`plat::WST_CHILD`):

* Es steht dort, wo das `WinRect` es sagt, und bleibt innerhalb des Besitzers.
* Es wird zusammen mit dem Besitzer verschoben, minimiert und gestapelt. Die Bibliothek verschiebt es selbst und
  ändert selbst seine Größe.
* Es bekommt die Tastatur erst nach einem Klick auf ein Textfeld oder durch `window_activate`, wie unter
  Windows.

`jfgui_WL_TOOLWIN=toplevel` behält stattdessen getrennte Fenster der obersten Ebene.

## Die App nur einmal starten

Mit dem Flag `AF_SINGLE_INSTANCE` im `AppDesc` öffnet ein zweiter Start keine zweite Kopie. Er übergibt der
laufenden App seinen Arbeitsordner und seine Befehlszeile und endet. Das Fenster der laufenden App kommt nach
vorn, und `App::command(UIC_OPEN, count)` trifft ein:

```rust
UIC_OPEN => {
    for r in ui.open_take() {          // plat::instance::Request { cwd, args }
        for path in r.paths() {        // die Argumente, die keine Optionen sind, absolut
            self.open(ui, &path);
        }
    }
}
```

Der erste Start liest weiterhin selbst seine `plat::args()`. Die Dateien gelten als vom Benutzer gewählt
(`fs.user` in [PERMISSIONS.md](../../PERMISSIONS.md)). Dateitypen und URL-Schemas, die deine App öffnen, stehen in
`PACKAGE`, siehe [PACKAGING.md](../../PACKAGING.md).

Pro Benutzer und App läuft eine Kopie. Die beiden Programme sprechen unter Windows über eine Pipe miteinander,
unter Linux über einen abstrakten Socket (`plat::instance`). Das gilt nur für echte Fenster, nicht für `--shot`
und `--script`.

## Benachrichtigungen und der Infobereich

`apps/traydemo` zeigt alles aus diesem Abschnitt.

### Eine Benachrichtigung schicken

```rust
let id = ui.notify("Sicherung", "Alle Dateien sind gesichert.", None); // Titel, Text, Symbol
```

`notify` liefert die Id der Benachrichtigung. Was mit ihr passiert, kommt als Befehl an:

| Befehl | Bedeutung |
|---|---|
| `UIC_NOTE` | der Benutzer hat sie angeklickt. Das Argument ist die Id. |
| `UIC_NOTE_GONE` | sie ist ohne Klick verschwunden |

`ui.bring_to_front()` holt das Fenster zurück, zum Beispiel nach einem Klick.

### Ein Symbol im Infobereich zeigen

`ui.tray_set(icon, tooltip, &MENU)` zeigt dort ein Symbol. `None` als Symbol nimmt das des Programms. Das Menü
besteht aus `Mi`-Einträgen der Befehlstabelle, siehe [Kapitel 6](06-commands-and-menus.md).

| Befehl | Bedeutung |
|---|---|
| `App::command(cmd, 0)` | der Benutzer hat einen Eintrag des Menüs gewählt |
| `UIC_TRAY` | der Benutzer hat das Symbol angeklickt. Das Argument ist `TRAY_ACTIVATE` oder `TRAY_SECONDARY`. |

Rufe `tray_set` erneut auf, nachdem du einen Zustand mit `cmd_state` geändert hast.

### Benachrichtigungen auf jeder Plattform

| System | Wie es gemacht ist |
|---|---|
| Windows | `Shell_NotifyIconW`. Die Benachrichtigung ist die Sprechblase des Symbols, Windows 10 und 11 zeigen sie als Toast. |
| Linux | StatusNotifierItem mit dbusmenu für das Symbol, `org.freedesktop.Notifications` für Benachrichtigungen |
| Browser | Benachrichtigungen über die Notification API (`web/notify.js`), kein Symbol. Ein Klick holt den Tab nach vorn. |
| Android | der NotificationManager mit dem Kanal „jfgui“ (`android/GalleryNotify.java`), kein Symbol. Ein Tippen öffnet die Activity. |

Wo es kein Symbol gibt, liefert `tray_set` `false`. Testläufe ohne Fenster schreiben nur aus, was sie zeigen
würden.

Bei der ersten Benachrichtigung fragt das System den Benutzer um Erlaubnis:

| System | Berechtigung |
|---|---|
| Browser | Die Seite fragt, wenn die erste Benachrichtigung kommt. Schicke diese deshalb als Antwort auf einen Klick. Lehnt der Benutzer ab, verschwindet sie sofort mit `UIC_NOTE_GONE`, und spätere Aufrufe liefern 0. |
| Android | Ab API 33 fragt die App nach `POST_NOTIFICATIONS`. Das Manifest muss es aufführen. |

Die Datei `PERMISSIONS` deiner App hat auf keiner Plattform eine Regel für Benachrichtigungen. Es zählt nur die
Berechtigung des Systems.

Eine installierte App läuft unter Windows mit ihrer eigenen AppUserModelID, siehe [Kapitel
21](21-desktop-integration.md).
Windows ordnet ihre Benachrichtigungen dieser Id zu. Dafür verlangt es eine Verknüpfung im Startmenü mit
derselben Id, und die legt das Setup an.

## Titelleiste

Mit dem Flag `AF_CUSTOM_TITLEBAR` im `AppDesc` zeichnet deine App die Titelleiste und kann eigene Bedienelemente
hineinsetzen. Mache sie zur ersten Zeile der Hauptbox:

```rust
let t = String::from(ui.title()); // title() leiht sich ui
ui.titlebar_begin(&t, IC_BRUSH);
// wahlweise Bedienelemente in der Titelleiste (Suchfeld, Schaltflächen)
ui.titlebar_end();
```

Du bekommst die Schaltflächen zum Minimieren, Maximieren und Schließen, und der Benutzer kann das Fenster am
leeren Teil ziehen. Die Andocklayouts von Windows funktionieren, und unter Linux ändern die Kanten die Größe des
Fensters. `ui.set_title(s)` ändert den Titel.

### Unter Linux den Einstellungen des Desktops folgen

Unter Linux folgen die Titelleisten der Bibliothek den Einstellungen des Desktops, wie es GTK tut. Das gilt für
deine eigene Titelleiste und für die, die die Bibliothek unter Wayland zeichnet, wenn das System keine zeichnet.
Eine Änderung wirkt sofort und kommt als `UIC_SETTINGS` mit `SET_OTHER` an.

Die Einstellungen kommen von GNOME (`org.gnome.desktop.wm.preferences`) über das Einstellungsportal. Ohne das
Portal liest die Bibliothek `gtk-decoration-layout` von GTK in `settings.ini`. Gibt es nichts davon, unter
Windows und auf anderen Desktops, entscheidet der Style.

`button-layout` sagt, welche Schaltflächen am linken und am rechten Ende stehen:

| Beispiel | Bedeutung |
|---|---|
| `"close,minimize,maximize:"` | alle drei links |
| `"appmenu:close"` | der Standard von GNOME: nur die Schaltfläche zum Schließen, rechts |

Andere Namen als close, minimize und maximize werden übergangen. Ein Layout von rechts nach links spiegelt die
ganze Leiste. Weitere Fenster mit dem Rahmen der Bibliothek haben ihre Schaltfläche zum Schließen auf der Seite,
auf der das Layout sie vorsieht.

Drei weitere Einstellungen sagen, was ein Klick auf den leeren Teil tut. Ein Druck mit der linken Taste
verschiebt immer das Fenster.

| Einstellung | Standard |
|---|---|
| `action-double-click-titlebar` | `toggle-maximize` |
| `action-middle-click-titlebar` | `none` |
| `action-right-click-titlebar` | `menu`, das Fenstermenü des Fenstermanagers |

Zwei weitere Werte sind `minimize` und `lower`. `lower` legt das Fenster hinter die anderen. Das geht nur unter
X11, denn Wayland kennt keine solche Anfrage.

Diese Variablen überschreiben die Einstellungen, mit den Namen von GNOME:

| Variable | Überschreibt |
|---|---|
| `jfgui_BUTTON_LAYOUT=close,minimize,maximize:` | die Schaltflächen |
| `jfgui_TITLEBAR_DOUBLE_CLICK` | den Doppelklick |
| `jfgui_TITLEBAR_MIDDLE_CLICK` | den Klick mit der mittleren Taste |
| `jfgui_TITLEBAR_RIGHT_CLICK` | den Rechtsklick |

### Kanten, die die Größe ändern

Ein Fenster ohne Rahmen des Systems hat an den Kanten einen schmalen Streifen, an dem man seine Größe ändert. Er
ist etwa 5 DIP breit (`SM_GRIP`), seine Ecken haben die Größe `SM_GRIP_CORNER`. Er liegt innerhalb des Fensters,
unter den Schaltflächen der Titelleiste. Wo sich beide treffen, gewinnen die Schaltflächen: Ihre oberste
Pixelreihe und die Ecke der Schaltfläche zum Schließen lösen die Schaltfläche aus.

Der Streifen ist aus, solange das Fenster maximiert oder im Vollbild ist. Bei einem angedockten Fenster ist er
an den angedockten Kanten aus. GTK legt seinen Streifen außerhalb des sichtbaren Rahmens in den Schatten. Die
Fenster der Bibliothek haben keinen solchen Rand.

Ein Testskript schaltet die Titelleiste mit `system env jfgui_CSD 1` ein. Dann drückt es auf die Kanten und
prüft das Ergebnis:

```uis
expect wm resize ne
expect wm close
```

Ein Lauf ohne Fenster hält nur fest, worum er den Fenstermanager bitten würde.

## Einen Dateidialog öffnen

Mit `filedlg` wählt der Benutzer eine Datei oder einen Ordner. Rufe es in jedem Frame auf, wie jeden Dialog:

```rust
static EXTS: [&str; 2] = ["png=PNG-Bild", "jpg;jpeg=JPEG-Bild"];
const ID_FILEDLG: u32 = 0x0010_0000; // .. + 0x3FFF

// in frame:
let open = self.fd_open.clone();
if ui.filedlg(ID_FILEDLG, self.fd_mode, &open, &mut self.path, 1040, &EXTS) & EV_ACT != 0 {
    ui.cmd_run(CMD_FILE_DONE, self.fd_mode); // laden / speichern in App::command
}
// CMD_OPEN in App::command: self.fd_mode = FD_OPEN; self.fd_open.set(1);
```

Es liefert `EV_ACT`, wenn der Benutzer gewählt hat. `path` enthält dann einen absoluten Pfad mit `/` zwischen
den Ordnern, den auch Windows annimmt.

| Argument | Bedeutung |
|---|---|
| `id` | die erste Id. Die Ids `id .. id + 0x3FFF` gehören dem Dialog. |
| `flags` | was gewählt wird, siehe die nächste Tabelle |
| `&open` | 1 öffnet den Dialog |
| `&mut path` | die Datei oder der Ordner am Anfang, danach der gewählte Pfad |
| `cap` | der Platz für den Pfad: höchstens `cap - 1` Bytes |
| `exts` | die Dateitypen, jeder mit seinen Endungen und einem Namen |

| Flag | Bedeutung |
|---|---|
| `FD_OPEN` | eine Datei öffnen |
| `FD_SAVE` | einen Namen zum Speichern wählen |
| `FD_FOLDER` | einen Ordner wählen |
| `FD_MULTI` | mit `FD_OPEN`: mehrere Dateien auf einmal |
| `FD_BUILTIN` | immer der eigene Dialog der Bibliothek |
| `i << FD_EXT_SHIFT` | wählt am Anfang den Dateityp `i` aus `exts` |

> **Tipp:** Übergib gewählte Dateien an `ui.recent_add`. Dann bleiben sie nach einem Neustart erreichbar, auch
> in einem Flatpak, unter Android und im Browser, wo der Zugriff von der Wahl des Benutzers abhängt.

### Mehrere Dateien wählen

Mit `FD_MULTI` kann der Benutzer mehrere Dateien wählen, etwa für ein Upload-Feld. `path` bekommt die erste,
`ui.filedlg_paths()` liefert alle in der Reihenfolge des Dialogs:

```rust
if ui.filedlg(ID_FILEDLG, FD_OPEN | FD_MULTI, &open, &mut self.path, 4096, &EXTS) & EV_ACT != 0 {
    for p in ui.filedlg_paths() { self.upload.push(p); }
}
```

Nach einem Dialog ohne `FD_MULTI` enthält die Liste die eine Datei, nach `FD_FOLDER` den Ordner. Jede gewählte
Datei gilt als vom Benutzer gewählt (`fs.user`).

| Dialog | Wie man mehrere Dateien wählt |
|---|---|
| Windows | mit Strg und Umschalt, wie im Explorer |
| Linux, Portal | mit der Option `multiple` des Portals |
| der eigene der Bibliothek | Strg+Klick, Umschalt+Klick oder Umschalt+Pfeiltasten. Gewählte Zeilen zeigen ein Häkchen. |
| macOS, iOS, Android, Browser | vorerst eine Datei. `filedlg_paths()` enthält diese eine. |

Im eigenen Dialog der Bibliothek zeigt das Namensfeld die Auswahl als `"a.txt" "c.txt"`. Der Benutzer kann
solche Namen in Anführungszeichen auch eintippen. Jeder muss eine vorhandene Datei des gezeigten Ordners oder
ein absoluter Pfad sein. `plat::file_dialog_paths()` ist dieselbe Liste auf der Seite der Plattform.

### Den eigenen Dialog der Bibliothek benutzen

Normalerweise sieht der Benutzer den Dialog des Systems. Mit `FD_BUILTIN` zeigt deine App immer den Dialog von
JFLib. Er sieht auf jedem System und in jedem Style gleich aus und verhält sich gleich. Das passt zum „Speichern
unter“ eines Browsers oder zu einem Dialog, den deine Tests in echten Fenstern bedienen:

```rust
let flags = FD_SAVE | FD_BUILTIN | 1 << FD_EXT_SHIFT; // der eigene Dialog, der zweite Typ gewählt
if ui.filedlg(ID_FILEDLG, flags, &open, &mut self.path, 1040, &EXTS) & EV_ACT != 0 {
    // nach self.path speichern
}
```

Die anderen Flags behalten ihre Bedeutung. Der Dialog führt auf, was die Dateifunktionen von `plat` sehen:

| System | Was er aufführt |
|---|---|
| Windows, Linux, macOS | das Dateisystem |
| Browser, Android | die Ordner der App, nicht die Dokumente des Benutzers außerhalb davon |

Der eigene Dialog der Bibliothek erscheint auch, wenn das System keinen hat, in Testläufen ohne Fenster und mit
`jfgui_FILEDLG=builtin`. Diese Variable schaltet alle Dialoge eines Laufs um. Ein Beispiel ist
`apps/viewtest/tests/builtin.uis`.

### Dateidialoge auf jeder Plattform

| System | Was `filedlg` zeigt |
|---|---|
| Windows | den Dialog des Explorers. `FD_FOLDER` benutzt den eigenen Dialog der Bibliothek, nur mit Ordnern. Die Antwort ist der gewählte Ordner, sonst der gezeigte. |
| Linux | die Dateiauswahl des Desktops, über xdg-desktop-portal |
| Android | die Auswahl des Systems (Storage Access Framework) |
| Browser mit Chromium | die Auswahl des Systems für `FD_OPEN` und `FD_SAVE`, über die File System Access API |
| Firefox, Safari | den eigenen Dialog der Bibliothek über den virtuellen Dateien des Browsers |

Unter Android und in Chromium kommt die Antwort ein paar Frames später, und in der Zwischenzeit wird nichts
gezeichnet. Rufe `filedlg` weiter wie gewohnt in jedem Frame auf. Die Pfade sehen dort anders aus:

| System | `path` nach der Wahl |
|---|---|
| Android | ein Name mit `content://`. Die üblichen Dateifunktionen lesen und schreiben ihn, auch nach einem Neustart. Zeige dem Benutzer `plat::display_name(&path)` statt des Namens. |
| Chromium | `/handles/ID/NAME`, die Datei des Benutzers selbst. Eine geöffnete Datei ist schon eingelesen. `write_file` schreibt sie zurück. |

In Chromium bestätigt `plat::web::persist`, dass die Datei geschrieben ist, und `plat::web::reopen` liest sie
nach dem Neuladen der Seite wieder ein. [VFS.md](../../VFS.md) erklärt beide Systeme in den Abschnitten „Android“ und
„The browser“.

## Drag and Drop

Der Benutzer kann ein Bedienelement deiner App auf ein anderes ziehen, Inhalte zu anderen Programmen ziehen und
Dateien oder Text von dort auf deinem Fenster ablegen. Du brauchst zwei Aufrufe: `drag_source` macht ein
Bedienelement ziehbar, mit `drop_target` nimmt ein Bedienelement Abgelegtes an.

Der Code steht in [`ui/dnd.rs`](../../../lib/ui/dnd.rs) und [`plat/dnd.rs`](../../../lib/plat/dnd.rs). `apps/dndtest` ist
eine App, die alles davon benutzt.

### Ein Bedienelement ziehbar machen

Rufe `drag_source` nach dem Bedienelement auf, mit den Ereignissen, die es geliefert hat. Beginnt das Ziehen,
sagst du, was mitkommt:

```rust
const DT_ROW: u32 = DT_USER0; // die eigene Art der App
// eine Quelle: nach dem Bedienelement, mit dessen EV_*
let ev = ui.button(ID_ITEM + i, &name);
match ui.drag_source(ID_ITEM + i, ev) {
    DS_START => {
        let mut d = DragData::of_app(DT_ROW, &i.to_le_bytes());
        d.text = Some(name.clone()); // andere Programme (und Ziele für Text) nehmen den Text
        d.effects = DE_MOVE | DE_COPY;
        ui.drag_set(d);              // im selben Durchlauf, sonst wird nichts gezogen
    }
    DS_END if ui.drag_effect() == DE_MOVE => {
        // es wurde verschoben: hier entfernen
    }
    _ => {}
}
```

| Ergebnis von `drag_source` | Bedeutung |
|---|---|
| `DS_START` | das Ziehen beginnt jetzt. Rufe `ui.drag_set(d)` im selben Durchlauf auf. |
| `DS_ACTIVE` | das Ziehen läuft |
| `DS_END` | es ist vorbei, wird einmal gemeldet. `ui.drag_effect()` sagt, wie, 0 heißt abgebrochen oder abgelehnt. |

### Abgelegtes annehmen

Rufe `drop_target` direkt nach dem Bedienelement oder nach `box_begin` auf. Es nimmt den Platz des letzten
Bedienelements, `last_rect`:

```rust
ui.box_begin(ID_BASKET, BOX_V | BOX_CARD | PAD_8, 6);
if ui.drop_target(ID_BASKET, DT_ROW | DT_TEXT) == DS_DROP {
    let d = ui.drop_data();   // dazu ui.drop_effect(), ui.drop_pos()
    self.pending = Some(d.clone()); // erst nach dem Zeichnen anwenden, dann ui.repass()
}
ui.box_end();
```

Das zweite Argument nennt die Arten von Inhalt, die dieses Ziel annimmt.

| Ergebnis von `drop_target` | Bedeutung |
|---|---|
| `DS_HOVER` | etwas Passendes wird gerade darüber gezogen |
| `DS_DROP` | etwas wurde abgelegt, wird einmal gemeldet, im ersten Durchlauf danach |

> **Hinweis:** Das Abgelegte ändert, was dieser Durchlauf schon gezeichnet hat. Merke es dir, wende es am Ende
> von `frame` an und rufe `ui.repass()` auf.

### Was beim Ziehen mitkommt

Ein `DragData` kann denselben Inhalt in mehreren Formen enthalten, und jedes Ziel nimmt die Form, die es
versteht:

| Feld | Inhalt | Art |
|---|---|---|
| `files` | Pfade von Dateien und Ordnern | `DT_FILES` |
| `text` | einfacher Text | `DT_TEXT` |
| `urls` | URLs, die keine lokalen Dateien sind | `DT_URL` |
| `html` | HTML | `DT_HTML` |
| `image` | eine PNG-Datei | `DT_IMAGE` |
| `bmp` | dasselbe Bild als BMP | |
| `app`, `bytes` | Inhalt, den nur deine App kennt, und seine Bytes | dein eigenes Bit, `DT_USER0 << k` |
| `label` | der Text neben dem Mauszeiger | |
| `effects` | was die Quelle erlaubt | |

Pfade sollten absolut sein. Für eine Datei, die du nur zum Ziehen schreibst, nimm `plat::temp_dir()`.

Ein Effekt sagt, was mit dem Inhalt passiert:

| Effekt | Bedeutung |
|---|---|
| `DE_COPY` | das Ziel bekommt eine Kopie |
| `DE_MOVE` | der Inhalt wandert zum Ziel, die Quelle entfernt ihn |
| `DE_LINK` | das Ziel verweist nur darauf |

### Was der Benutzer in der App sieht

Eine Beschriftung folgt dem Mauszeiger. Sie sieht aus wie ein Tooltip des Styles. Das Ziel darunter wird
hervorgehoben, standardmäßig mit einem Rahmen in der Akzentfarbe (`StyleBasic::drop_highlight`). Liegen Ziele
ineinander, bekommt das innerste passende auf der obersten Ebene das Abgelegte.

| Taste | Effekt |
|---|---|
| keine | verschiebt, wenn die Quelle es erlaubt |
| Strg | kopiert |
| Umschalt | verschiebt |
| Strg+Umschalt | verknüpft |
| Esc | bricht ab |

In einem gespiegelten Fenster (von rechts nach links) bleiben Ziele und Positionen logisch, wie bei jedem
Zeigerereignis.

### Zu anderen Programmen ziehen

Verlässt der Mauszeiger das Fenster mit einem Inhalt, den andere Programme kennen, übernimmt das System das
Ziehen von selbst. `ui.drag_out(data)` beginnt ein solches Ziehen sofort, solange die linke Taste gedrückt ist.

| System | Wie es gemacht ist |
|---|---|
| Windows | `DoDragDrop` mit einem `IDataObject` in den Formaten CF_UNICODETEXT, CF_HDROP, HTML Format, UniformResourceLocator, PNG und CF_DIBV5 |
| X11 | eine XDND-Quelle |
| Wayland | `wl_data_device.start_drag` |

Bringt der Benutzer es zurück zu deiner App, kommt es wieder mit deiner eigenen Art und ihren Bytes an.

### Abgelegtes von anderen Programmen annehmen

Jedes Fenster nimmt Abgelegtes an: über `IDropTarget` unter Windows, XDND 5 unter X11 und `wl_data_device` unter
Wayland. Das System fragt die Ziele des letzten Durchlaufs direkt und gibt ihre Antwort an die Quelle weiter.

* Solange etwas über das Fenster gezogen wird, melden die passenden Ziele `DS_HOVER`. `ui.drag_over()` liefert
  die Arten und die Position.
* Abgelegtes geht an das Ziel an dieser Stelle.
* Außerhalb aller Ziele entscheidet `ui.drop_accept(types)`, was das Fenster annimmt. Der Standard ist
  `DT_FILES`. Es kommt dann als Befehl `UIC_DROP` an, mit `drop_list()` und `drop_data()`.

Dateien werden nie verschoben, weil ihre Quelle sie sonst löschen würde. Auch Umschalt ergibt eine Kopie. Deine
App darf abgelegte Dateien lesen und schreiben (`fs.user`).

### Den Effekt für jedes Ziel festlegen

Ein Ziel nimmt normalerweise jeden Effekt. `ui.drop_effect_set(effects)` direkt nach `drop_target` schränkt das
für diesen Durchlauf ein, mit beliebigen von `DE_COPY | DE_MOVE | DE_LINK`. Mit `0` lehnt das Ziel ab. Dann gibt
es weder Ablegen noch Hervorhebung, und der Mauszeiger zeigt das Verbotszeichen.

Ein Canvas, der nur an manchen Stellen etwas annimmt, entscheidet nach dem Punkt unter dem Mauszeiger. Ein
Beispiel sind die Ablagezonen einer Webseite mit ihrem `dropEffect`. Setze den Effekt in jedem Durchlauf,
solange `DS_HOVER` gilt:

```rust
if ui.drop_target(ID_PAGE, DT_FILES | DT_URL | DT_TEXT) == DS_HOVER {
    let (kinds, x, y) = ui.drag_over_px();
    ui.drop_effect_set(self.page_effect_at(kinds, x, y)); // z. B. DE_COPY oder 0: nicht hier
}
```

Das System nennt der Quelle einen dieser Effekte, deshalb zeigt ihn der Mauszeiger. Die Zusatztasten (Strg,
Umschalt) wählen aus. Ohne sie gilt die Reihenfolge Kopieren, Verschieben, Verknüpfen. Die Antwort folgt den
Durchläufen, sie ist beim Bewegen also einen Durchlauf zu spät. Zieht der Benutzer etwas innerhalb deines
Fensters, gelten dieselben Effekte.

| System | Wie die Quelle den Effekt erfährt |
|---|---|
| Windows | der Effekt von `IDropTarget::DragOver` |
| X11 | die Aktion von XdndStatus |
| Wayland | `wl_data_offer.set_actions` |
| macOS | die Ziehoperation |

Beim Ablegen bleibt der Effekt, den das System gewählt hat, wenn das Ziel ihn annimmt. Bei einem Testskript,
oder wenn das Ablegen schneller war als der Durchlauf, kann das scheitern. Dann gilt der erste Effekt des Ziels,
den die Quelle erlaubt, in der Reihenfolge Kopieren, Verschieben, Verknüpfen. Gibt es keinen gemeinsamen, wird
abgelehnt. Es kommt weder `DS_DROP` noch `UIC_DROP`, und die Quelle hört „nicht angenommen“.

`ui.drop_effect()` ist immer ein Effekt, den die Quelle erlaubt.

### Herausfinden, was die Quelle erlaubt

`ui.drag_allowed()` liefert die Effekte `DE_*`, die die Quelle anbietet. Eine Webseite braucht sie zum Beispiel,
um ihr `effectAllowed` und `dropEffect` abzubilden. Sie wählt einen davon für `drop_effect_set` und gibt ihn
beim Ablegen weiter.

| Wann | `drag_allowed()` liefert |
|---|---|
| solange etwas über das Fenster gezogen wird | die Effekte dieser Quelle |
| in den Durchläufen, die das Ablegen startet | die Effekte des Abgelegten, vom `E_DROP` bis zum Ende dieser Durchläufe (`DS_DROP`, `UIC_DROP`) |
| nach `ui.drop_defer()`, bis die Antwort weg ist | die Effekte des Abgelegten, in jedem Fenster, über das nichts gezogen wird. Die Antwort geht mit `drop_finish`, bei Ablauf der Frist oder mit neu Abgelegtem. |
| sonst | 0 |

Die Werte sind vergessen, sobald der Mauszeiger das Fenster verlässt oder das Ziehen endet. Das Ablegen bringt
seine eigenen mit, im Code `plat::drop_allowed()`:

| Quelle | Beim Ziehen | Beim Ablegen |
|---|---|---|
| Windows | die Effekte ihres `DoDragDrop` | die von `IDropTarget::Drop` |
| X11 | ihre `XdndActionList` und die Aktion, um die sie bittet. Ohne Liste: alle. | die Liste mit der Aktion der letzten `XdndPosition` |
| Wayland | ihre `source_actions`: Kopieren und Verschieben, Verknüpfen gibt es nicht | die `source_actions` des Angebots |
| macOS | die Operationsmaske. AppKit schränkt sie nach den Zusatztasten ein. | die Maske von `performDragOperation:` |
| Browser, Android | nicht gesagt: `DE_ALL` | die vom Ziehen davor, sonst `DE_ALL` |
| deine eigene App | `DragData::allowed()` | dieselben |

> **Hinweis:** 0 als Effekte einer Quelle heißt „nicht gesagt“, und dann ist jeder Effekt erlaubt (`DE_ALL`).

Das gilt für `DragData::effects` in `drag_set` und `drag_out`, für das Ziehen und Ablegen anderer Programme und
für `allowed` in `plat::drag_query` und `plat::drag_decide`. Ohne Einschränkung gilt:

* Einfaches Ziehen in der App verschiebt, und Strg+Umschalt verknüpft.
* Auch ein Ziel, das nur verknüpft, nimmt den Inhalt an.
* Ein anderes Programm bekommt auch das Verknüpfen angeboten.

Nennt eine Quelle Effekte, ist das Ziehen darauf beschränkt, etwa mit `d.effects = DE_MOVE | DE_COPY` oben.
Dateien werden nie verschoben, egal was die Quelle sagt. Bis Version 0.2.2 hieß 0 Kopieren und Verschieben, außer
in `drag_allowed()` und bei den Effekten beim Ablegen.

### Später auf das Ablegen antworten

Normalerweise erfährt die Quelle den Effekt direkt nach den Durchläufen des Ablegens. Manche Ziele wissen erst
später, ob sie etwas angenommen haben. Ein Beispiel ist die Behandlung in einer Webseite, die in einem anderen
Prozess läuft. Rufe dann `ui.drop_defer()` im Durchlauf des Ablegens auf, und `ui.drop_finish(effect)`, wenn du
es weißt:

```rust
match ui.drop_target(ID_PAGE, DT_FILES | DT_URL | DT_TEXT) {
    DS_DROP => {
        let deferred = ui.drop_defer();          // die Seite entscheidet später
        self.engine.drop(ui.drop_data().clone(), deferred);
    }
    _ => {}
}
// später, wenn die Engine DropDone { taken, effect } meldet:
ui.drop_finish(if taken { effect } else { 0 });
```

`drop_defer()` funktioniert auch im Befehl `UIC_DROP`. Es liefert `false`, wo die Antwort schon beim Ablegen
hinausging. `drop_finish` tut dann nichts.

| Fall | Was die Quelle hört |
|---|---|
| `drop_finish` mit einem Effekt | es wurde mit diesem Effekt angenommen. Erlaubt die Quelle ihn nicht, wird es der erste, den sie erlaubt. |
| `drop_finish(0)` | es wurde nicht angenommen |
| keine Antwort innerhalb von `DROP_DEFER_MS`, 3 s | der Effekt, mit dem es zugestellt wurde, und deine App bekommt eine `UIWARN` |
| vorher wird wieder etwas abgelegt, oder die App endet | dasselbe |

Nicht jedes System kann warten. Das sieht die Quelle:

| Plattform | `drop_defer` wartet | Angenommen | Nicht angenommen |
|---|---|---|---|
| X11 | immer | `XdndFinished` angenommen, mit der Aktion des Effekts | `XdndFinished` nicht angenommen, keine Aktion. Quellen vor XDND 5 sehen nur, dass es vorbei ist. |
| Wayland | immer | `wl_data_offer.finish`, also `dnd_finished` mit der vor dem Ablegen vereinbarten Aktion. Sie kann sich danach nicht mehr ändern. | das Angebot wird ohne `finish` zerstört. Eine andere Antwort kennt das Protokoll nach dem Ablegen nicht. Weston schickt der Quelle dann `cancelled`. |
| Windows, Quelle im asynchronen Modus | wenn ihr Datenobjekt `IDataObjectAsyncCapability` anbietet | `EndOperation(S_OK, effect)` | `EndOperation(E_ABORT, DROPEFFECT_NONE)` |
| Windows, andere Quellen | nie, `IDropTarget::Drop` antwortet sofort | der Effekt beim Ablegen | dasselbe, mehr erfährt die Quelle nicht |
| macOS | nie, `performDragOperation:` antwortet sofort | der Effekt beim Ablegen | dasselbe |
| Browser, Dateien | nie, das Ereignis `drop` der Seite antwortet sofort | der Effekt beim Ablegen | dasselbe |
| deine eigene App, auf jeder Plattform und ohne Fenster | immer | `DS_ACTIVE` bis zur Antwort. Dann `DS_END`, `drag_effect()` mit dem Effekt und `UIC_DRAG_END`. | `DS_END`, `drag_effect()` ist 0 |

Ziehen innerhalb deiner App endet genauso. Die Quelle bekommt `DS_END` und `UIC_DRAG_END` mit dem Effekt, mit
dem es zugestellt wurde. Sie kommen in Durchläufen direkt nach dem mit `DS_DROP`, noch bevor der Frame
gezeichnet wird. Mit `drop_defer` kommen sie nach `drop_finish`, mit dessen Effekt.

Solange die Antwort aussteht, ist `dragging()` false. Beginnt in deiner App ein neues Ziehen oder wird wieder
etwas abgelegt, überholt das die wartende Antwort. Sie geht dann so hinaus, wie zugestellt wurde. Das testet
`apps/dndtest/tests/own_later.uis`.

### Genaue Positionen bekommen

| Funktion | Einheit |
|---|---|
| `drop_pos()`, `drag_over()` | DIP des Fensters, gerundet |
| `drop_pos_px()`, `drag_over_px()` | Pixel des Fensters, wie `last_rect` |

Bei einer Skalierung von 150 % teilen sich drei Pixel zwei DIP. Ein Canvas, der in der Auflösung des Bildschirms
zeichnet, braucht die genauen Pixel. `(x - inp.rect[0], y - inp.rect[1])` ist dann das Pixel im Canvas. Auch `x`
und `y` von `UiInput` sind Pixel.

### Drag and Drop testen

Testskripte spielen alle Rollen. Wie man sie schreibt, erklärt [Kapitel 12](12-testing.md).

| Befehl | Was er tut |
|---|---|
| `drag S1 S2` | zieht ein Bedienelement auf ein anderes |
| `down`, `move`, `key esc`, `up` | dasselbe in Einzelschritten |
| `dragover`, `dragleave` | ein anderes Programm zieht etwas herein und wieder hinaus |
| `dragover X Y text copy link` | nennt dazu die Effekte, die die Quelle erlaubt |
| `drop X Y text "s" html "s" url U image F files F...` | ein anderes Programm legt etwas ab |
| `drop ... allows copy link` | die Effekte, die das Ablegen selbst mitgibt, wie `Drop` unter Windows. Ohne sie gelten die vom `dragover` davor, sonst alle. |
| `drop ... sync` | eine Plattform, die beim Ablegen antwortet |

Diese Befehle prüfen das Ergebnis:

| Befehl | Was er prüft |
|---|---|
| `dragover expect copy\|move\|link\|none [ctrl] [shift]` | was das System gerade antworten würde, nach `drop_effect_set` |
| `drop expect copy\|move\|link\|none\|pending` | die Antwort, die die letzte Quelle bekam |
| `dragout expect ...` | den Inhalt, der das Fenster verlassen hat. Ohne Fenster ist das System nicht beteiligt. |
| `dragout end move` | beendet dieses Ziehen |

`apps/dndtest` enthält Beispiele, `tests/later.uis` testet die Antwort nach dem Ablegen. Zwei Werkzeuge prüfen
die Teile des Systems:

| Werkzeug | Was es prüft |
|---|---|
| `plattest --test dnd` | den gemeinsamen Teil und die OLE-Objekte von Windows ohne Benutzer, auch die spätere Antwort mit einem Datenobjekt im asynchronen Modus |
| `tools/platshared/dnd_x11.py` | XDND in beide Richtungen unter WSLg, auch `XdndActionList` und `XdndFinished` nach `drop_finish`. Mit `--app` nimmt es das echte Fenster von dndtest. |

Manches lässt sich nur von Hand testen. Das sind das Ziehen mit einer echten Maus vom und zum Explorer, Browser
oder Dateimanager und alles unter Wayland. Ein Compositor überlässt das Ziehen nur dem Programm, in dem wirklich
eine Taste gedrückt wurde.
