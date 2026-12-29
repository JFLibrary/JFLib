# 21. Desktop-Integration: Wachhalten, Autostart, Taskleiste, Dateitypen, zuletzt benutzte Dateien, Monitore, globale Tastenkürzel, Bildschirm

Eine gute Desktop-App arbeitet mit dem System zusammen, auf dem sie läuft. Sie zeigt ihren Fortschritt in der
Taskleiste, öffnet ihre eigenen Dateitypen und füllt die Liste der zuletzt benutzten Dateien. Jeder Abschnitt dieses
Kapitels behandelt eine Aufgabe, und du kannst ihn für sich allein lesen.

| Du möchtest | Lies |
|---|---|
| den Computer wach halten | [Den Computer wach halten](#den-computer-wach-halten) |
| die App bei der Anmeldung starten | [Die App bei der Anmeldung starten](#die-app-bei-der-anmeldung-starten) |
| in der Taskleiste Fortschritt oder eine Zahl zeigen | [Die Schaltfläche in der Taskleiste nutzen](#die-schaltfläche-in-der-taskleiste-nutzen) |
| wissen, wie Windows Apps unterscheidet | [Die Identität der App unter Windows](#die-identität-der-app-unter-windows-appusermodelid) |
| Dateien und Links mit deiner App öffnen | [Dateitypen und URL-Schemas registrieren](#dateitypen-und-url-schemas-registrieren) |
| deine App zum Standardbrowser machen | [Die App als Standardbrowser anbieten](#die-app-als-standardbrowser-anbieten) |
| zuletzt geöffnete Dateien auflisten | [Zuletzt benutzte Dateien merken](#zuletzt-benutzte-dateien-merken) |
| die Monitore und ihre Größe kennen | [Die Monitore auflisten](#die-monitore-auflisten) |
| auf eine Taste reagieren, während eine andere App aktiv ist | [Ein globales Tastenkürzel anmelden](#ein-globales-tastenkürzel-anmelden) |
| eine Farbe vom Bildschirm aufnehmen | [Eine Farbe vom Bildschirm aufnehmen](#eine-farbe-vom-bildschirm-aufnehmen) |
| den Bildschirm fotografieren | [Ein Bildschirmfoto machen](#ein-bildschirmfoto-machen) |
| etwas an eine andere App weitergeben | [Den Teilen-Dialog öffnen](#den-teilen-dialog-öffnen) |
| ein Bild vom Scanner holen | [Ein Bild vom Scanner holen](#ein-bild-vom-scanner-holen) |
| das alles testen | [Die Desktop-Integration testen](#die-desktop-integration-testen) |

Manche Funktionen brauchen eine Zeile in der Datei `PERMISSIONS` der App, siehe [PERMISSIONS.md](../../PERMISSIONS.md).

## Den Computer wach halten

Ein Download, eine Datensicherung oder eine Präsentation soll nicht abbrechen, weil der Computer in den Ruhezustand
geht. Mit `plat::inhibit` bittest du das System, wach zu bleiben:

```rust
// in der App: busy: Option<plat::Inhibit>
self.busy = plat::inhibit("Export läuft", plat::INHIBIT_SUSPEND); // None: hier nicht möglich
// ... wenn der Export fertig ist:
self.busy = None;
```

Die Bitte gilt, solange du den zurückgegebenen Guard behältst. Gibst du ihn frei, darf das System wieder schlafen.

| Argument | Bedeutung |
|---|---|
| `reason` | ein kurzer Text für die Liste des Systems (`powercfg /requests`, die Liste des Desktops) |
| `what` | was wach bleiben soll, siehe nächste Tabelle |

| Wert von `what` | Wirkung | Wofür |
|---|---|---|
| `INHIBIT_SUSPEND` | das System läuft weiter, der Bildschirm darf ausgehen | Downloads, Datensicherungen, lange Exporte |
| `INHIBIT_IDLE` | auch der Bildschirm bleibt an, und die Sitzung bleibt aktiv | Präsentationen, Videos |

`plat::inhibited()` liefert die Bits, die die lebenden Guards gerade halten.

### Mitbekommen, dass das System schlafen geht oder herunterfährt

Die andere Richtung kommt als Befehl an. [Kapitel 3](03-model.md) beschreibt diese Befehle
vollständig.

| Befehl | Wann |
|---|---|
| `UIC_SUSPEND` mit 1 | das System geht in den Ruhezustand |
| `UIC_SUSPEND` mit 2 | der Browser hat den Tab verborgen, oder Android hat die Activity gestoppt |
| `UIC_SUSPEND` mit 0 | das System ist aufgewacht, oder die App ist wieder sichtbar |
| `UIC_SESSION_END` | Abmeldung oder Herunterfahren |
| `UIC_ACTIVE` mit 0 und 1 | unter Android: `onPause` und `onResume` |

### Wachhalten: Unterschiede zwischen den Plattformen

| System | Wie es gemacht wird |
|---|---|
| Windows | mit einer Energieanforderung (Power Request) |
| Linux | mit dem Inhibit-Portal, auch in Flatpak. Ohne Portal mit `org.freedesktop.ScreenSaver` und `PowerManagement`. |
| Browser | `INHIBIT_IDLE` nimmt den Screen Wake Lock. Der Browser gibt ihn auf, solange der Tab verborgen ist, und die Seite holt ihn zurück, sobald sie sichtbar ist. |
| Android, `INHIBIT_IDLE` | `FLAG_KEEP_SCREEN_ON` am Fenster der Activity. Schließt `INHIBIT_SUSPEND` ein. |
| Android, `INHIBIT_SUSPEND` | ein partieller WakeLock: Die CPU läuft bei ausgeschaltetem Bildschirm weiter. |
| macOS | mit Power Assertions von IOKit |
| iOS | `INHIBIT_IDLE` schaltet die automatische Sperre aus, solange die App vorn ist. `INHIBIT_SUSPEND` allein liefert `None`. |

* Manche Linux-Desktops können nur verhindern, dass die Sitzung als untätig gilt. Dort liefert `INHIBIT_SUSPEND` den
  Wert `None`, und `INHIBIT_IDLE` funktioniert trotzdem.
* Der Browser kann nur den Bildschirm anlassen. `INHIBIT_SUSPEND` allein liefert `None`, ebenso ein Browser ohne
  Wake-Lock-API.
* Unter Android braucht das Manifest `android.permission.WAKE_LOCK`. Gib den Guard frei, wenn `UIC_SUSPEND` mit 2
  meldet, dass die App im Hintergrund ist, und du ihn dort nicht brauchst.

## Die App bei der Anmeldung starten

Ein Chatprogramm oder ein Werkzeug im Infobereich startet oft zusammen mit der Sitzung. Biete in deinen
Einstellungen einen Schalter dafür an und rufe auf:

```rust
plat::autostart_set(true, &["--tray"])?;    // dieses Programm bei der Anmeldung mit --tray starten
plat::autostart_set(false, &[])?;           // den Eintrag wieder entfernen
```

Das System startet dann das Programm, das gerade läuft, mit diesen Argumenten. Zwei Funktionen lesen den Zustand:

| Funktion | Was sie liefert |
|---|---|
| `autostart_get()` | ob die App bei der Anmeldung startet. Unter Windows zählt auch der Schalter im Task-Manager. |
| `autostart_entry()` | den Befehl, den der Eintrag startet |

Die App braucht `autostart` in ihren `PERMISSIONS`, sonst bekommst du `AutostartError::Denied`.
`AutostartError::Dismissed` heißt, dass der Benutzer abgelehnt oder nicht rechtzeitig geantwortet hat.

> **Hinweis:** Der Eintrag zeigt auf die Programmdatei, die ihn gesetzt hat. Ist das Programm umgezogen, zum Beispiel
> eine portable Kopie oder ein Update in einen anderen Ordner, dann vergleiche `autostart_entry()` und setze ihn neu.

### Autostart: Unterschiede zwischen den Plattformen

| System | Wo der Eintrag steht |
|---|---|
| Windows | `HKCU\...\Run\<app id>` |
| Windows, MSIX-Paket | im StartupTask des Pakets |
| Linux | `~/.config/autostart/<desktop id>.desktop` |
| Flatpak | beim Background-Portal, das den Benutzer fragt |
| macOS | `~/Library/LaunchAgents/<app id>.plist` |
| Browser, Android, iOS | nirgends: `AutostartError::Unavailable` |

**Flatpak:** Der Aufruf wartet auf die Antwort des Benutzers, bis zu zwei Minuten. Rufe ihn dort aus einem `plat::Job`
auf.

**MSIX:** `tools/package.py` deklariert den Task, wenn `PERMISSIONS` die Zeile `autostart` enthält. `autostart_set`
schaltet ihn über WinRT (`StartupTask.RequestEnableAsync`). Hat der Benutzer den Task unter Einstellungen -> Apps ->
Autostart ausgeschaltet, bleibt er aus, und du bekommst `Dismissed`. Der Task startet das Programm ohne Argumente.

## Die Schaltfläche in der Taskleiste nutzen

Die Schaltfläche der App in der Taskleiste oder im Dock kann einen Fortschritt, eine Zahl und eine Liste von Aufgaben
zeigen:

```rust
ui.taskbar_progress(TaskbarProgress::Normal(done as f32 / total as f32));
ui.taskbar_progress(TaskbarProgress::Paused(0.4)); // Error(..), Indeterminate, None
ui.taskbar_badge(self.unread);                     // 0 entfernt die Zahl
ui.taskbar_tasks(&[JumpTask {
    title: String::from("Neues Dokument"),
    args: vec![String::from("--new")],
    desc: String::from("Startet mit einem leeren Dokument"),
}]);
```

Rufe diese Funktionen aus dem UI-Thread auf, in `frame` oder `command`. Was du vor dem Anzeigen des Fensters setzt,
erscheint zusammen mit der Schaltfläche. Jede Funktion liefert `false`, wo das System es nicht zeigen kann. Läufe ohne
Fenster geben nur aus, was sie zeigen würden (`taskbar: ...`).

### Einen Fortschritt zeigen

| Wert | Bedeutung | Aussehen unter Windows |
|---|---|---|
| `Normal(f)` | läuft, `f` von 0.0 bis 1.0 ist erledigt | grün |
| `Paused(f)` | angehalten bei `f` | gelb |
| `Error(f)` | fehlgeschlagen bei `f` | rot |
| `Indeterminate` | beschäftigt, das Ende ist unbekannt | ein wandernder Balken |
| `None` | kein Balken | nichts |

### Eine Zahl zeigen

`ui.taskbar_badge(n)` zeigt zum Beispiel, wie viele Nachrichten ungelesen sind. Unter Windows ist das ein roter Punkt
mit der Zahl über dem Symbol.

### Aufgaben in der Sprungliste anbieten

Die Sprungliste ist das Menü, das Windows bei einem Rechtsklick auf die Schaltfläche öffnet. Jeder `JumpTask` startet
das Programm mit seinen Argumenten:

| Feld | Bedeutung |
|---|---|
| `title` | der Text des Eintrags |
| `args` | die Argumente für das Programm |
| `desc` | der Tooltip |

Mit `AF_SINGLE_INSTANCE` kommen die Argumente bei der App an, die schon läuft, und zwar als `UIC_OPEN`. Lies sie mit
`ui.open_take()`.

### Die Taskleiste unter Linux und macOS

Unter Linux gilt:

* Fortschritt und Zahl gehen über die Unity-Launcher-API an das Dock. KDE Plasma, das Dock von Ubuntu, Dash to Dock und
  Plank verstehen sie.
* Die `.desktop`-Datei der App muss unter der Id der App installiert sein. `jfgui_DESKTOP_ID` gibt eine andere Id vor.
* `Paused`, `Error` und `Indeterminate` haben kein eigenes Aussehen.
* Zur Laufzeit gibt es keine Sprungliste, deshalb liefert `taskbar_tasks` den Wert `false`.

Unter macOS zeigt das Symbol im Dock die Zahl und den Fortschritt: blau, gelb bei Pause, rot bei einem Fehler, grau ohne
bekanntes Ende. Die Aufgaben stehen im Dock-Menü. Eine gewählte Aufgabe kommt bei der laufenden App als `UIC_OPEN` an,
ohne zweiten Start. Der Browser und Android zeigen nichts.

## Die Identität der App unter Windows (AppUserModelID)

Windows ordnet Schaltflächen der Taskleiste, Sprunglisten, zuletzt benutzte Dateien und Benachrichtigungen nach einem
Namen, der AppUserModelID. Ein Programm ohne eigene Id bekommt eine, die Windows aus seinem Pfad ableitet. Dasselbe
Programm in einem anderen Ordner ist für Windows dann eine andere App.

Für eine richtige Id musst du nichts tun. Eine App mit einer Datei `PACKAGE` läuft unter ihrer `app_id`, etwa
`org.jflib.X` oder `org.jfreund.X` ([PACKAGING.md](../../PACKAGING.md)), sobald sie installiert oder registriert ist. Das
Makro `ui::main!` setzt sie vor dem ersten Fenster.

### Wann die App ihre eigene Id bekommt

| Wie das Programm auf den Computer kam | Id |
|---|---|
| vom Setup installiert | `app_id`. Die Datei `install.ini` neben dem Programm nennt sie (`app_id=`). |
| mit `--register` oder `plat::assoc::assoc_register` registriert | `app_id`, ab dem nächsten Start. Die Aufzeichnung `config://assoc.list` nennt dieses Programm. |
| ein Build, gestartet aus `build/` | von Windows abgeleitet |
| eine App ohne `PACKAGE` | von Windows abgeleitet |
| ein MSIX-Paket | die Id des Pakets |

Für Tests setzt `jfgui_AUMID=ID` eine Id, und `jfgui_AUMID=off` setzt keine. `plat::taskbar::app_user_model_id()`
liefert die ausdrücklich gesetzte Id des Prozesses.

### Was die Id trägt

| Teil | Wie er die Id bekommt |
|---|---|
| der Prozess | `plat::assoc::app_id_boot` ruft `SetCurrentProcessExplicitAppUserModelID` auf |
| Verknüpfungen des Setups (Desktop und Startmenü) | `System.AppUserModel.ID`, geschrieben von `plat::inst::shell_link_id` |
| Dateitypen (ProgIDs) des Setups und von `--register` | der Wert `AppUserModelID` |
| vom Benutzer früher angeheftete Verknüpfungen | das Setup trägt die Id im Ordner `User Pinned` nach (`plat::inst::pins_set_app_id`) |
| die Sprungliste, `plat::recent_*`, `IApplicationDestinations` | `SetAppID` |
| Dateien von `plat::recent_add` | `SHARD_APPIDINFO` |

Die angehefteten Verknüpfungen einer früheren Version nennen nur das Programm als Ziel. Mit der Id gehören sie weiterhin zur Schaltfläche des
laufenden Programms.

## Dateitypen und URL-Schemas registrieren

Hat deine App einen eigenen Dateityp, soll ein Doppelklick auf so eine Datei die App öffnen. Das Setup, das `.deb`,
MSIX und Flatpak registrieren die `filetypes=` und `schemes=` aus `apps/NAME/PACKAGE` für dich
([PACKAGING.md](../../PACKAGING.md)). Ein Entwickler-Build oder eine portable Kopie hat kein Setup und registriert sich
deshalb selbst.

### Auf der Kommandozeile registrieren

Jede App, die mit `ui::main!` gebaut ist, versteht diese Optionen:

```sh
PaintCraft.exe --register            # "Öffnen mit", eigene Typen und Schemas für dieses Programm
PaintCraft.exe --register-replace    # auch Standards übernehmen, die anderen Programmen gehören
PaintCraft.exe --unregister          # genau das wieder entfernen
```

Das Programm gibt aus, was es getan hat, und endet. Ein Windows-Programm mit Oberfläche schreibt auf die Konsole, aus
der es gestartet wurde.

| Exit-Code | Bedeutung |
|---|---|
| `0` | erledigt |
| `1` | fehlgeschlagen |
| `2` | hier nicht möglich, oder nichts deklariert |

### Auf der Einstellungsseite registrieren

Die App kann dasselbe auch selbst tun:

```rust
let pkg = plat::assoc::package();                       // PACKAGE, von build_rs.py eingebaut
let asks = plat::assoc::assoc_conflicts(&pkg)?;         // Standards anderer Programme
let done = plat::assoc::assoc_register(&pkg, &mut |c| self.user_said_yes(&c.what, &c.holder))?;
// done.kept: die Standards, die geblieben sind; plat::assoc::assoc_unregister()? macht alles rückgängig
```

| Funktion | Was sie tut |
|---|---|
| `assoc_conflicts(pkg)` | nennt die Standards anderer Programme, die ersetzt würden, und schreibt nichts |
| `assoc_register(pkg, take)` | registriert das Programm. `take` wird zu jedem dieser Standards gefragt und antwortet mit Ja oder Nein. |
| `assoc_unregister()` | macht die Registrierung rückgängig |

Dafür brauchst du keine Zeile in `PERMISSIONS`. Geschrieben wird nur, was `PACKAGE` deklariert, und zwar im Teil des
Systems, der dem Benutzer gehört. In einem MSIX-Paket oder einem Flatpak deklariert das Paket die Typen, und du
bekommst `AssocError::Unavailable`.

### Wenn der Typ schon einem anderen Programm gehört

Ein Standard wird nur ersetzt, wenn `take` Ja sagt, oder mit `--register-replace`. Als Standard eines anderen
Programms zählt:

* die Standard-ProgID einer Endung (der Name eines Dateityps in der Windows-Registry)
* ein Schlüssel desselben Namens mit einem anderen Befehl
* ein Eintrag in `mimeapps.list`
* eine andere `.desktop`-Datei mit dem Typ

Was der Benutzer im Dialog von Windows selbst gewählt hat (`UserChoice`), wird nie angetastet. Unter Linux verhindert
eine gleichnamige `.desktop`-Datei eines anderen Programms die Registrierung mit `AssocError::Declined`, es sei denn, sie
darf beiseitegelegt werden.

### Eine Registrierung rückgängig machen

Alles, was hinzukommt und ersetzt wird, steht in `config://assoc.list`.

* `--unregister` entfernt einen Wert nur, solange er noch enthält, was geschrieben wurde.
* Ersetztes kommt zurück: Schlüssel, Dateien und Zeilen in `mimeapps.list` von anderen Programmen, Byte für Byte.
* Eine neue Registrierung macht zuerst die alte rückgängig. Das hilft, wenn ein Build in einen anderen Ordner
  umgezogen ist.

### Die ankommende Datei öffnen

Linux-Dateimanager übergeben Dateien als `file://`-URIs, wenn der Befehl `%U` enthält. `Request::paths()` aus
`ui.open_take()` macht aus lokalen URIs Pfade, ebenso die Freigabe `fs.user` für die Kommandozeile. Eine App, die
`plat::args()` selbst liest, ruft `plat::assoc::file_uri_path(arg)` auf.

### Was wohin geschrieben wird

| System | Eintrag | Ort |
|---|---|---|
| Windows | Dateityp | ProgID `<app>.<ext>` und `.<ext>\OpenWithProgids` unter `HKCU\Software\Classes` |
| Windows | ein mit `own` markierter Typ | zusätzlich der Standard der Endung |
| Windows | URL-Schema | der Schlüssel des Schemas |
| Linux | Programm | `~/.local/share/applications/<app_id>.desktop` |
| Linux | ein mit `own` markierter Typ | `~/.local/share/mime/packages/<app_id>.xml` |
| Linux | Standards eigener Typen und Schemas | `~/.config/mimeapps.list` |

Unter Windows sind es dieselben Schlüssel, die auch das Setup schreibt. Danach erfährt der Explorer davon
(`SHChangeNotify`).

Unter Linux enthält die `.desktop`-Datei bei Schemas `Exec=... %U`, sonst `%F`, und die Typen in `MimeType=`. Die Standards
werden direkt geschrieben, ohne `xdg-mime`. Zwei Werkzeuge erneuern die Caches, wenn sie installiert sind:

| Werkzeug | Wann es läuft |
|---|---|
| `update-mime-database` | immer. Ohne das Werkzeug sind die eigenen Typen erst nach der nächsten Aktualisierung der MIME-Datenbank bekannt. |
| `update-desktop-database` | wenn der Ordner einen `mimeinfo.cache` hat |

## Die App als Standardbrowser anbieten

Eine App, die Webseiten zeigt, kann der Webbrowser des Benutzers werden. Deklariere das in `PACKAGE` mit `browser=1` und
`schemes=http https`, zusammen mit den Dateitypen ([PACKAGING.md](../../PACKAGING.md), „Web browsers“). Das Setup, die Pakete
und `--register` registrieren die App dann als Browser.

Ob sie der Standard wird, entscheidet der Benutzer. Biete das auf deiner Einstellungsseite an:

```rust
// die App merkt sich die Antwort: browser: Option<BrowserStatus> (None: neu fragen)
// die Einstellungsseite
let status = *self.browser.get_or_insert_with(|| ui.default_browser()); // plat::default_browser_status()
match status {
    BrowserStatus::Default => ui.text(TS_BODY, "Narsil ist der Standardbrowser."),
    _ => {
        if ui.button(ID_DEFAULT, "Als Standardbrowser festlegen") & EV_ACT != 0 {
            match ui.default_browser_request() {      // plat::default_browser_request()
                Ok(()) => self.browser = None,        // Linux setzt es sofort: neu fragen
                Err(e) => self.note = format!("{e}"), // NotRegistered: zuerst --register
            }
        }
    }
}
// in command(): zurück aus den Einstellungen des Systems (Windows und macOS fragen den Benutzer dort)
UIC_ACTIVE if arg != 0 => self.browser = None,       // im nächsten Frame neu fragen
```

1. `ui.default_browser()` sagt, ob die App der Standard ist. Die Funktion liest die Registry oder die Dateien
   `mimeapps.list`. Merke dir deshalb die Antwort, statt in jedem Frame zu fragen.
2. `ui.default_browser_request()` lässt den Benutzer das ändern. Rufe die Funktion nur bei einem Klick des Benutzers auf.
3. Der Benutzer entscheidet in den Einstellungen des Systems, außerhalb deiner App. Frage neu, wenn die App wieder
   aktiv ist (`UIC_ACTIVE` mit 1).

| Status | Bedeutung |
|---|---|
| `BrowserStatus::Default` | Webadressen öffnen sich mit dieser App |
| `BrowserStatus::NotDefault` | sie öffnen sich mit einem anderen Programm |
| `BrowserStatus::Unknown` | das System sagt es nicht |

| Fehler | Bedeutung |
|---|---|
| `AssocError::NotRegistered` | das Programm ist nicht als Browser registriert, etwa ein Build aus `build/` ohne `--register`. Rufe zuerst `plat::assoc::assoc_register` auf. |
| `AssocError::Unavailable` | auf diesem System nicht möglich |

### Standardbrowser: Unterschiede zwischen den Plattformen

| System | Was die Anfrage tut | Woher der Status kommt |
|---|---|---|
| Windows | öffnet die Einstellungen auf der Seite der App unter den Standard-Apps. Seit Windows 10 kann kein Programm den Standard selbst übernehmen. | aus der Wahl des Benutzers für http und https |
| Linux | setzt den Standard sofort, wie `xdg-settings set default-web-browser` | aus den Standards in `mimeapps.list`. `Unknown`, wenn keiner gesetzt ist. |
| macOS | fragt Launch Services, und macOS fragt den Benutzer („Do you want to change your default web browser?“) | aus Launch Services |
| Flatpak, MSIX, Browser, Android, iOS | liefert `AssocError::Unavailable` | immer `Unknown` |

Unter Linux wird die installierte `.desktop`-Datei der App der Standard des Benutzers für `x-scheme-handler/http`,
`x-scheme-handler/https` und `text/html` in `mimeapps.list`. Auch `BrowserApplication` von KDE wird gesetzt.

### Die Frage am Ende des Windows-Setups

Das Windows-Setup eines Browsers fragt einmal selbst. Seine letzte Seite hat die Option „Als Standardbrowser
festlegen“, auf Englisch `Make <App> my default browser`. Das Setup spricht neun Sprachen. Die Option ist angehakt, wie
im Setup von Firefox, und die letzte Schaltfläche öffnet dieselbe Seite der Einstellungen
([PACKAGING.md](../../PACKAGING.md)).

Die Pakete für Linux und macOS haben keine solchen Seiten. Dort bietet es nur die App an.

### Den Standardbrowser testen

Ein Lauf ohne Fenster fragt nie das System.

| Aufruf | Was er in so einem Lauf tut |
|---|---|
| `ui.default_browser()` | antwortet, was das Skript sagt, am Anfang `NotDefault` |
| `ui.default_browser_request()` | gibt `ui_default_browser_request` aus |
| `plat::default_browser_*` | die echten Aufrufe. Unter Windows gibt `jfgui_OPEN_DRYRUN=1` die Seite der Einstellungen nur aus, statt sie zu öffnen. |

Ein Skript setzt die Antwort mit einer dieser Zeilen. Der Befehl schickt auch den Umweg über die Einstellungen des
Systems mit (`UIC_ACTIVE`).

```uis
system browser default
system browser other
system browser unknown
```

## Zuletzt benutzte Dateien merken

Die meisten Apps haben ein Menü mit den zuletzt geöffneten Dateien. JFLib führt diese Liste für dich und meldet die
Dateien auch dem System. Rufe `ui.recent_add(path)` auf, nachdem du eine Datei geöffnet oder gespeichert hast.

| Funktion | Was sie tut |
|---|---|
| `ui.recent_add(path)` | setzt die Datei an den Anfang der Liste der App und in die Liste des Systems |
| `ui.recent_files()` | liefert die Liste der App, die neueste zuerst |
| `ui.recent_open(path)` | prüft, ob sich ein Eintrag öffnen lässt |
| `ui.recent_remove(path)` | entfernt einen Eintrag |
| `ui.recent_clear()` | entfernt alle Einträge |

Die Liste der App liegt in `config://recent.list` und enthält höchstens `ui::RECENT_KEEP` Dateien, das sind 20.

### Eine Datei aus der Liste öffnen

Frage mit `ui.recent_open(path)`, bevor du einen Eintrag liest. Rufe die Funktion bei einem Klick oder Tastendruck des
Benutzers auf:

```rust
// die Menüzeile einer zuletzt benutzten Datei
match ui.recent_open(&path) {
    RecentOpen::Ready => self.open(ui, &path),               // jetzt lesen
    RecentOpen::Asking => self.note = String::from("…"),     // der Browser fragt; UIC_RECENT folgt
    RecentOpen::Missing => {                                 // weg oder nicht erreichbar
        self.note = format!("{} ist nicht mehr da", plat::display_name(&path));
        ui.recent_remove(&path);
    }
}
// in command(): UIC_RECENT => if let Some(p) = ui.recent_reopened() { if arg == 1 { self.open(ui, &p) } }
```

| Antwort | Bedeutung |
|---|---|
| `Ready` | du kannst die Datei jetzt lesen |
| `Asking` | der Browser fragt den Benutzer um Erlaubnis. `UIC_RECENT` folgt, und `ui.recent_reopened()` nennt die Datei. |
| `Missing` | die Datei ist weg oder nicht erreichbar |

### Welche Dateien angenommen werden

`plat::recent_add` nimmt nur Dateien, die die App nach ihren `PERMISSIONS` lesen darf. Sonst siehst du
`PERMDENY fs.read`.

Läufe ohne Fenster (`--script`, `--shot`, Agenten) lassen die Liste des Systems, die Freigaben und
`config://recent.list` in Ruhe. Eine Variable ändert, wo die Liste des Systems liegt:

| Variable | Wirkung |
|---|---|
| `jfgui_RECENT=/path/x.xbel` | leitet die Liste des Systems in eine Datei um, auf jedem System |
| `jfgui_RECENT=off` | schaltet sie ab |

### Zuletzt benutzte Dateien unter Windows

`SHAddToRecentDocs` trägt die Datei an mehreren Stellen ein:

* bei den zuletzt benutzten Dateien des Explorers: Start oder Schnellzugriff, und der Ordner „Recent“
* bei den Empfehlungen des Startmenüs
* in der Kategorie „Zuletzt verwendet“ der Sprungliste, wenn Windows die App als Programm für den Typ kennt.
  `ui.taskbar_tasks` lässt diese Kategorie stehen.

Hat die App eine [eigene Id](#die-identität-der-app-unter-windows-appusermodelid), wird die Datei dieser Id zugeordnet
(`SHARD_APPIDINFO`). `plat::recent_list(max)` liest die Sprungliste zurück (`IApplicationDocumentLists`).

> **Hinweis:** Zeige in deinem Menü die eigene Liste der App. Ob die Sprungliste eine Datei zeigt, entscheidet Windows.

Getestet wurde das unter Windows 11 25H2 (26200) mit `plattest --test recent-win`. Windows legt die Sprungliste der Id an,
und ihre Datei in `AutomaticDestinations` erscheint, aber die Liste bleibt leer. In den Listen des Explorers taucht die
Datei auf. Die Sprungliste blieb in all diesen Fällen leer:

* mit der abgeleiteten und mit der ausdrücklich gesetzten Id
* mit dem für das Programm registrierten Typ: seine ProgID mit `AppUserModelID`, als Standard der Endung
* mit einer Verknüpfung im Startmenü, die die Id trägt
* mit COM, das auf dem Thread offen bleibt

Windows nennt in seiner Dokumentation den registrierten Typ als Bedingung. Das Setup und `--register` erfüllen sie, mit
der Id in der ProgID.

### Zuletzt benutzte Dateien unter Linux

Die Datei wird ein Lesezeichen in `~/.local/share/recently-used.xbel`, im Format von GTK und KDE. Es enthält den
MIME-Typ und den Eintrag der App mit ihrem Befehl und einem Zähler. Die Datei wird unter einer Sperre geändert und atomar
geschrieben, und die Lesezeichen anderer Programme bleiben, wie sie sind.

Ein Flatpak erreicht die Liste des Hosts nur mit der Zeile `recent` in `PERMISSIONS`. Das Paket bekommt dann
`--filesystem=xdg-data/recently-used.xbel` ([PERMISSIONS.md](../../PERMISSIONS.md)). In dieser Datei stehen die zuletzt
benutzten Dateien aller Programme. Ohne die Zeile bleibt die Liste im eigenen Datenordner der Sandbox.

### Zuletzt benutzte Dateien unter macOS

Die Datei kommt zu den zuletzt benutzten Dokumenten der App (`NSDocumentController`). Das Dock-Menü der App zeigt sie.

### Zuletzt benutzte Dateien im Browser

Die Liste der App liegt im Speicher des Ursprungs (Origin) der Seite und übersteht ein Neuladen. Das gilt auch für eine
geleerte Liste.

| Browser | Was nach dem Neuladen passiert |
|---|---|
| Chromium, noch erlaubt | eine Datei aus dem Dialog des Systems (`/handles/ID/NAME`) wird beim Start eingelesen: `Ready` |
| Chromium, nicht mehr erlaubt | `recent_open` fragt nach der Erlaubnis: `Asking`, dann `UIC_RECENT` |
| Firefox, Safari | nur die Liste bleibt. Eine Datei öffnet sich, wenn die App sie selbst im Speicher abgelegt hat (`plat::web::persist`), sonst `Missing`. |

### Zuletzt benutzte Dateien unter Android

Die Liste ist eine Datei im internen Speicher der App und übersteht Neustarts. Die Dokumente aus der Dateiauswahl
bleiben erreichbar, weil ihre Freigaben dauerhaft sind.

Android behält höchstens 128 oder 512 Freigaben. Deshalb wird die Freigabe eines einzelnen Dokuments aufgegeben, wenn
sein Eintrag die Liste verlässt. Das passiert, wenn neuere Dateien es verdrängen, oder mit `recent_remove` und
`recent_clear`. Die Freigabe eines Ordners bleibt.

## Die Monitore auflisten

`ui.monitors()` sagt dir, welche Monitore es gibt, wie groß sie sind und wie sie skaliert sind. Das brauchst du, um ein
Fenster zu platzieren oder einen Monitor für eine Präsentation zu wählen. `plat::monitors()` ist dasselbe ohne die
Oberfläche.

```rust
for m in ui.monitors() {
    let hz = m.refresh_mhz as f32 / 1000.0;
    plat::log_info("app", &format!("{} {}x{} at {},{}, {} dpi, {hz} Hz", m.name, m.rect[2], m.rect[3], m.rect[0], m.rect[1], m.dpi));
}
```

Der Hauptmonitor steht an erster Stelle.

| Feld | Bedeutung |
|---|---|
| `name` | der Name im System |
| `rect` | Position und Größe: x, y, Breite, Höhe |
| `work` | der Teil ohne Taskleisten und Panels, in derselben Form |
| `dpi` | die Skalierung: 96 sind 100 % |
| `refresh_mhz` | die Bildwiederholrate: 60000 sind 60 Hz, 0 ist unbekannt |
| `primary` | ob es der Hauptmonitor ist |
| `id` | eine Zahl, die gleich bleibt, solange der Monitor angeschlossen ist |

`plat::screen::monitor_at(x, y)` findet den Monitor zu einem Punkt, sonst liefert es den Hauptmonitor.

### Eine Änderung mitbekommen

Ein Monitor wird angeschlossen, die Auflösung oder die Skalierung ändert sich, oder die Taskleiste wandert. In all
diesen Fällen bekommt die App `UIC_SETTINGS` mit `plat::SET_MONITORS` in `arg`. Lies die Liste dann neu.

### Einheiten der Positionen

| System | Einheit |
|---|---|
| Windows | physische Pixel. Der Prozess kennt die DPI jedes Monitors. |
| X11, Android | physische Pixel |
| Wayland | die logischen Einheiten des Compositors (xdg-output). `dpi` ergibt sich aus der physischen und der logischen Breite, deshalb sind auch gebrochene Skalierungen zu sehen. |
| Browser | CSS-Pixel |

### Monitore: Unterschiede zwischen den Plattformen

| System | Was fehlt oder besonders ist |
|---|---|
| Linux | die Monitore sind erst bekannt, wenn die App ihr erstes Fenster hat |
| X11 | ein `dpi` für alle Monitore, denn der X-Server hat nur einen |
| Wayland | kein Arbeitsbereich, `work` ist der ganze Monitor. Kein Hauptmonitor, der erste Ausgang zählt. |
| Browser | nur der Bildschirm der Seite, und keine Bildwiederholrate. Alle Bildschirme, wo die Seite die Berechtigung „window-management“ schon hat. Die Seite fragt nie danach. |
| Ohne Fenster | ein Monitor: das Fenster oder der virtuelle Bildschirm des Skriptbefehls `screen X Y W H` |

In einem Skript schickt `system settings monitors` die Änderung.

| System | Woher die Daten kommen |
|---|---|
| Windows | `EnumDisplayMonitors`, `GetMonitorInfoW` (Namen wie `\\.\DISPLAY1`, Arbeitsbereich), `GetDpiForMonitor`, `EnumDisplaySettingsW` (Bildwiederholrate) |
| Windows, Änderungen | `WM_DISPLAYCHANGE` und ein geänderter Arbeitsbereich |
| X11 | RandR 1.5: `GetMonitors` (Namen wie `HDMI-1`), die Bildwiederholrate aus dem Modus des CRTC, die Änderungsereignisse. Der Arbeitsbereich aus `_NET_WORKAREA`. |
| Wayland | `wl_output` mit `xdg-output` |
| macOS | `NSScreen` |
| Browser | `window.screen`, oder `getScreenDetails` für alle Bildschirme |
| Android | die Displays des `DisplayManager` |

## Ein globales Tastenkürzel anmelden

Ein globales Tastenkürzel erreicht deine App, während ein anderes Programm die Tastatur hat, zum Beispiel um dein Fenster
nach vorn zu holen. Die App braucht `input.global` in ihren `PERMISSIONS`.

```rust
match ui.hotkey_register(HK_SHOW, "Ctrl+Alt+K", "Fenster zeigen") {
    Ok(()) => {}
    Err(HotkeyError::Conflict) => self.note = String::from("Strg+Alt+K gehört schon einem anderen Programm."),
    Err(e) => self.note = format!("Kein globales Kürzel: {e}"),
}
// in command(): UIC_HOTKEY if arg == HK_SHOW => ui.bring_to_front(),
```

| Argument | Bedeutung |
|---|---|
| `id` | deine Nummer für das Tastenkürzel. Sie kommt als `arg` von `UIC_HOTKEY` an. |
| `chord` | die Tasten, siehe nächster Abschnitt |
| `description` | was das Tastenkürzel tut. Manche Desktops zeigen es dem Benutzer. |

Eine gehaltene Tastenkombination meldet sich nur einmal. `ui.hotkey_unregister(id)` entfernt das Tastenkürzel, ebenso das
Ende des Programms.

| Fehler | Bedeutung |
|---|---|
| `HotkeyError::Denied` | die Berechtigung fehlt (`PERMDENY input.global`) |
| `HotkeyError::Conflict` | ein anderes Programm hat die Tastenkombination |
| `HotkeyError::Dismissed` | der Desktop hat sie nicht zugeordnet |
| `HotkeyError::Unavailable` | hier gibt es keine globalen Tastenkürzel, `ui.hotkeys_available()` ist false |

### Namen der Tasten

Eine Tastenkombination besteht aus beliebig vielen Zusatztasten und einer Taste, verbunden mit `+`. Groß- und
Kleinschreibung ist egal. `plat::Chord::parse` liest sie.

| Teil | Namen |
|---|---|
| Zusatztasten | `Ctrl`, `Alt`, `Shift`, `Super`. `Win`, `Meta` und `Logo` bedeuten dasselbe wie `Super`. |
| Buchstaben, Ziffern, Funktionstasten | ein Buchstabe, eine Ziffer, `F1` bis `F24` |
| Bearbeiten | `Space`, `Enter`, `Tab`, `Esc`, `Backspace`, `Delete`, `Insert` |
| Bewegen | `Home`, `End`, `PageUp`, `PageDown`, `Left`, `Right`, `Up`, `Down` |
| Ziffernblock | `Num0` bis `Num9`, `NumAdd`, `NumSub`, `NumMul`, `NumDiv`, `NumDec` |
| Andere | `Print`, `Pause`, `Minus`, `Plus`, `Comma`, `Period` |

> **Achtung:** Benutze nie Strg+Alt+F1 bis F12. Unter Linux schalten sie die Konsole um.

### Globale Tastenkürzel: Unterschiede zwischen den Plattformen

| System | Wie es gemacht wird |
|---|---|
| Windows | `RegisterHotKey` an einem Nachrichtenfenster des UI-Threads |
| X11 | `XGrabKey` am Wurzelfenster, für jeden Keycode der Taste und jede Kombination von Feststelltaste und Num-Taste |
| Wayland, Flatpak | das GlobalShortcuts-Portal |
| macOS | `RegisterEventHotKey` von Carbon. `Ctrl` meint die Befehlstaste, `Super` die Control-Taste. |
| Browser, Android | `Unavailable` |
| Ohne Fenster | nur aufgezeichnet. Der Skriptbefehl `system hotkey ID` drückt es. |

Beim Portal zeigt der Desktop die Tastenkürzel mit ihren Beschreibungen, und der Benutzer ordnet sie zu. Er kann eine
andere Kombination wählen oder gar keine. Deshalb antwortet `hotkey_register` sofort mit `Ok`. Ein Tastenkürzel, das nicht
zugeordnet wurde, meldet sich später als `UIC_HOTKEY_LOST`, und `ui.hotkey_error(id)` sagt dann `Dismissed`.

## Eine Farbe vom Bildschirm aufnehmen

Mit `ui.pick_color()` klickt der Benutzer einen beliebigen Pixel des Bildschirms an, auch außerhalb deiner Fenster. Esc
oder ein Rechtsklick bricht ab. Eine Farbauswahl mit `CP_PIPETTE` erledigt das alles für dich
([Kapitel 5](05-widgets.md)).

```rust
if ui.pick_available() && ui.button(ID_PICK, "Pick a colour") & EV_ACT != 0 {
    ui.pick_color();
}
// in command(): 1 = gewählt, 0 = abgebrochen oder fehlgeschlagen (ui.screen_error() sagt, warum)
UIC_PICK if arg == 1 => self.colour = ui.picked_color(),   // Some(0xRRGGBB)
```

Du brauchst keine Berechtigung, denn der Benutzer wählt den einen Pixel aus, den die App bekommt.

| System | Wie der Benutzer wählt |
|---|---|
| Windows | auf einem eingefrorenen Bild aller Monitore in einem Fenster ganz oben, mit Lupe und Hex-Wert neben dem Mauszeiger |
| X11 | mit einem Fadenkreuz. Der Pixel kommt aus dem Wurzelfenster, auf einem Server ohne Wurzelfenster (rootless) wie dem Xwayland von WSLg aus dem Fenster unter dem Mauszeiger. |
| Wayland, Flatpak | mit der Farbauswahl des Desktops (`PickColor` des Screenshot-Portals) |
| macOS | mit der Lupe des Systems (`NSColorSampler`) |
| Chromium | mit dem `EyeDropper`. Rufe ihn bei einem Klick auf. |
| Andere Browser, Android, iOS | `Unavailable` |

Unter Windows bewegen die Pfeiltasten den Mauszeiger um einen Pixel, mit Umschalt um zehn. Eingabe, Leertaste oder ein
Klick nimmt den Pixel. Läufe ohne Fenster warten auf die Antwort des Skripts, `system pick RRGGBB` oder
`system pick cancel`.

## Ein Bildschirmfoto machen

`ui.screenshot` nimmt den ganzen Desktop oder einen Teil davon auf. Die App braucht `screen.capture` in ihren
`PERMISSIONS`. Ohne diese Zeile bekommst du `ScreenError::Denied` und die Ausgabe `PERMDENY screen.capture`.

```rust
ui.screenshot(None);                      // der ganze Desktop
ui.screenshot(Some([x, y, w, h]));        // oder ein Rechteck
// in command(): das Bild als gfx::Surface
UIC_SCREENSHOT if arg == 1 => self.picture = ui.screenshot_take(),
```

Speichere das Bild mit `img_png::enc` oder zeige es mit `ui.image`.

| System | Wie es gemacht wird |
|---|---|
| Windows | `BitBlt` aus dem Bildschirm-DC |
| X11 | `GetImage` des Wurzelfensters. Ein Rootless-Server lehnt das ab: `Failed`. |
| Wayland, Flatpak | das Screenshot-Portal. Der Desktop fragt vielleicht den Benutzer. Das Rechteck wird ignoriert, und die Datei bleibt dort, wo das Portal sie abgelegt hat. |
| macOS | ScreenCaptureKit. Der Benutzer muss dem Programm das Recht zur Bildschirmaufnahme geben, sonst bekommst du `Denied`. |
| Browser, Android, iOS, ohne Fenster | `Unavailable` |

`plat::screen::capture_start` macht dasselbe ohne die Oberfläche. Du bekommst das Bild als Zeilen aus B, G, R, x, oder die
Bytes der PNG-Datei, wenn es vom Portal kommt.

## Den Teilen-Dialog öffnen

Der Teilen-Dialog ist das Fenster des Systems, das einen Text, einen Link oder Dateien an eine andere App weitergibt.
Windows, macOS, iOS, Android und der Browser haben einen, Linux hat keinen. Ob es ihn gibt, sagt dir
`plat::capabilities().supports(plat::CAP_SHARE)`.

```rust
if ui.button(ID_SHARE, "Share") & EV_ACT != 0 {
    let s = plat::Share { title: "Report".into(), anchor: ui.last_rect(), ..plat::Share::files(&["data://report.pdf"]) };
    if plat::share(&s) == plat::SHARE_NONE {
        self.note = "No share sheet here";
    }
}
if let Some(r) = plat::share_poll() {
    self.shared = r == plat::SHARE_DONE; // oder SHARE_CANCELLED, SHARE_FAILED
}
```

Rufe `plat::share` auf, während du eine Eingabe behandelst, denn der Browser verlangt das. `anchor` ist die Stelle, auf
die der Dialog zeigt, wo er ein Popover ist, also unter macOS und auf einem iPad.

| Ergebnis | Bedeutung |
|---|---|
| `SHARE_PENDING` | der Dialog ist offen. Die Antwort kommt einmal von `plat::share_poll()` und weckt die Oberfläche. |
| `SHARE_NONE` | er ließ sich nicht öffnen |
| `SHARE_DONE` | eine andere App hat die Inhalte genommen. Das heißt nicht, dass sie sie zugestellt hat. |
| `SHARE_CANCELLED` | der Benutzer hat den Dialog geschlossen |
| `SHARE_FAILED` | die andere App oder das System hat abgelehnt |

## Ein Bild vom Scanner holen

`plat::scan::scan_start(title)` öffnet den Scan-Dialog des Systems. `plat::scan::scan_poll()` antwortet danach einmal, mit
`Scanned { name, data }` oder einem `ScanError`. `data` ist die Datei, wie der Scanner sie geschrieben hat.

Bisher gibt es das nur unter macOS. Überall sonst ist `scan_available()` false, und der Start antwortet mit
`Unavailable`.

## Die Desktop-Integration testen

Zwei Apps sind zum Ausprobieren von Hand da. `apps/traydemo` hat Schaltflächen für das Wachhalten und für die Taskleiste,
`apps/screentest` zeigt Monitore, Tastenkürzel, Farben und Bildschirmfotos.

`plattest --test NAME` prüft den Teil der Plattform:

| Name | Was er prüft |
|---|---|
| `power` | echte Energieanforderungen unter Windows |
| `autostart` | den echten Run-Wert, der danach wieder verschwindet. Unter Linux XDG-Autostart in einem Testordner. |
| `taskbar` | den Probelauf der Schaltfläche in der Taskleiste |
| `taskbar-win` | von Hand: ein Fenster mit jedem Zustand |
| `assoc` | registriert ein Testpaket und einen Webbrowser, fragt den Status ab und schickt die Anfrage |
| `recent` | die xbel-Liste über `jfgui_RECENT`. Unter Windows auch die ausdrücklich gesetzte Id, mit Verknüpfungen und angehefteten Einträgen in einem Testordner. |
| `recent-win` | von Hand, ohne Fenster: die echte Shell und Sprungliste mit der abgeleiteten und der ausdrücklich gesetzten Id |
| `screen` | Monitore, Farbe, Bildschirmfotos und Tastenkürzel |
| `screen-wl` | die Ausgänge unter Wayland |
| `screen-policy` | eine App ohne die Berechtigungen bekommt `Denied` |

Zwei davon arbeiten auf jedem System anders:

| Test | Unter Windows | Unter Linux |
|---|---|---|
| `assoc` | Testnamen im echten HKCU, danach wieder entfernt. Die Browser-Anfrage ist ein Probelauf. | XDG-Testordner, `desktop-file-validate`, `mimeapps.list` und `kdeglobals` |
| `screen` | die Monitore gegen `GetSystemMetrics`, ein Fenster mit Muster aufgenommen und angeklickt, `RegisterHotKey` über `SendInput` gedrückt, eine Kombination, die ein anderer Prozess hält | dasselbe auf dem X-Server von WSLg mit RandR, `GetImage`, XTEST und `XGrabKey` |

Den Rest prüfen diese Skripte:

| Skript | Was es prüft |
|---|---|
| `tools/platshared/desktop_bus.py` | in WSL, an einem nachgebauten Bus: die Portale Inhibit und Background und die LauncherEntry-Signale |
| `tools/platshared/screen_bus.py` | in WSL, an einem nachgebauten Bus: die Portale Screenshot und GlobalShortcuts |
| `apps/androidGallery/tests/files_web.mjs` | die Liste des Browsers über Neuladen hinweg. Chromium: erneut geöffnet mit und ohne Erlaubnis. Firefox: nur die Liste. |
| `android_files.py` | auf einem Emulator: die Liste, `recent_open` und die aufgegebenen Freigaben nach einem Neustart |
| `apps/screentest/tests/screen_web.mjs` | im Browser: die Monitore von `window.screen`, die Pipette (nur Chromium), `Unavailable` für Tastenkürzel und Bildschirmfotos |
| `apps/screentest/tests/android_screen.py` | auf einem Emulator: das Display gegen `wm size`, `wm density` und `dumpsys display`, und eine Änderung über `wm size` |
