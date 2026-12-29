# 8. Dateien, Einstellungen, Bilder

In diesem Kapitel geht es um alles, was deine App aufbewahrt oder weitergibt: Dateien, Einstellungen, Bilder,
PDF-Dokumente, gedruckte Seiten und ihr Log. Die Aufrufe sind auf jedem System dieselben. Die Funktionen für
Dateien liegen in der Crate `plat`.

| Du möchtest | Lies |
|---|---|
| Dateien lesen, schreiben, auflisten oder löschen | [Dateien lesen und schreiben](#dateien-lesen-und-schreiben) |
| Dateien mitliefern, die Ordner der App finden | [Virtuelle Pfade verwenden](#virtuelle-pfade-verwenden) |
| begrenzen, worauf die App zugreifen darf | [Einschränken, was die App darf](#einschränken-was-die-app-darf) |
| Einstellungen speichern und eine Einstellungsseite zeigen | [Einstellungen speichern](#einstellungen-speichern) |
| Fenster dort öffnen, wo sie beim letzten Mal waren | [Merken, wo die Fenster waren](#merken-wo-die-fenster-waren) |
| Bilder laden und speichern | [Bilder laden und speichern](#bilder-laden-und-speichern) |
| PDF lesen, anzeigen oder schreiben | [Mit PDF-Dateien arbeiten](#mit-pdf-dateien-arbeiten) |
| drucken | [Drucken](#drucken) |
| ein Log schreiben | [Ein Log schreiben](#ein-log-schreiben) |
| Quellen und Fußnoten eines Textdokuments verwalten | [Quellen und Fußnoten in Dokumenten](#quellen-und-fußnoten-in-dokumenten) |

## Dateien lesen und schreiben

Eine ganze Datei liest und schreibst du mit je einem Aufruf:

```rust
if let Some(data) = plat::read_file(path) {      // die ganze Datei als Vec<u8>
    plat::write_file(&copy, &data);              // true: geschrieben
}
```

Bei einer Datei auf der Platte ist `write_file` atomar. Es schreibt eine temporäre Datei und benennt sie um. So bleibt auch
nach einem Absturz nie eine halbe Datei zurück.

> **Hinweis:** Ein Dokument einer anderen App unter Android (`content://`) lässt sich nicht durch Umbenennen ersetzen und wird
> deshalb direkt beschrieben. Bis das Schreiben endet, lesen andere Apps vielleicht nur einen Teil. Stürzt die App dabei ab, versucht
> JFLib das Dokument zu vervollständigen, sobald die App nach dem nächsten Start `content://` benutzt. Bei einem eigenen Mount entscheidet dessen
> Provider.

### Die Dateifunktionen

| Funktion | Was sie tut |
|---|---|
| `read_file(path)` | liefert den Inhalt oder `None` |
| `write_file(path, data)` | ersetzt die Datei, liefert `true`, wenn es geklappt hat |
| `file_exists(path)` | 0 fehlt, 1 Datei, 2 Ordner |
| `file_exists_checked(path)` | unterscheidet einen fehlenden Pfad (`Some(0)`) von einem Zugriffsfehler (`None`). Unter Linux lehnt es auch Spezialdateien ab. Ein Mount, der kein Ordner auf der Platte ist, antwortet in beiden Fällen `Some(0)`. |
| `mkdir(path)` | legt einen Ordner samt fehlenden übergeordneten Ordnern an |
| `delete(path)` | löscht eine Datei oder einen leeren Ordner endgültig |
| `rename(old, new)` | benennt um oder verschiebt |
| `dir_list(path, &mut \|name, is_dir, size\| ...)` | ruft deine Closure für jeden Eintrag eines Ordners auf |
| `trash(path)` | verschiebt eine Datei oder einen Ordner in den Papierkorb |
| `display_name(path)` | der Name, den du dem Benutzer zeigst. Ein `content://`-Dokument hat einen eigenen Anzeigenamen. |
| `plat::File` | liest und schreibt an jeder Stelle einer Datei |

### So löschen, dass es sich zurückholen lässt

`plat::trash` verschiebt das Element in den Papierkorb von Windows oder in den freedesktop-Papierkorb (Linux).
Liefert es `false`, liegt das Element noch an seinem Platz. Biete `delete` dann nur nach einer Rückfrage an.

### Ordner finden

`plat::user_dir(plat::DIR_DOCUMENTS)` findet die Dokumente des Benutzers dort, wo sie wirklich liegen. Die weiteren
Konstanten sind `DIR_DESKTOP`, `DIR_DOWNLOADS`, `DIR_PICTURES`, `DIR_MUSIC` und `DIR_VIDEOS`. Unter Windows sind das
die Known Folders, auch wenn sie nach OneDrive verschoben wurden. Unter Linux sind es die XDG-Benutzerordner, auf
einem deutschen System also `~/Dokumente`.

| Funktion | Ordner |
|---|---|
| `config_dir()` | Basisordner für Einstellungen |
| `temp_dir()` | temporäre Dateien |
| `log_dir()` | Basisordner für Logs |
| `cwd()` | der aktuelle Ordner |

Unter Android sind die Ordner der App echte Dateien in ihrem internen Speicher und überstehen Neustarts. Siehe
[VFS.md](../../VFS.md), „Android“.

### Kommandozeile, Umgebung und Zeit

| Funktion | Liefert |
|---|---|
| `args()` | alle Argumente der Kommandozeile |
| `arg_value("--open")` | das Argument nach `--open` |
| `env(name)` | eine Umgebungsvariable |
| `time_us()` | eine Uhr in Mikrosekunden |
| `date()` | Datum und Uhrzeit |

### Eine Datei gegen andere Prozesse sperren

Ändern mehrere Prozesse dieselbe Datei, dann hol dir zuerst eine Sperre. `FileLock::acquire` wartet nicht:

```rust
let Some(lock) = plat::FileLock::acquire(&lock_path) else {
    return;                     // ein anderer Prozess hält sie, oder ein Fehler
};
// hier die eigentliche Datei lesen, vergleichen und schreiben
drop(lock);
```

Die Sperre ist eine eigene Datei neben der eigentlichen. Behalte den Guard, bis der ganze Vorgang fertig ist.

> **Achtung:** Lass die Sperrdatei auf der Platte liegen. Löschst du sie, kann ein anderer Prozess unter demselben
> Namen eine andere Datei sperren.

## Virtuelle Pfade verwenden

Jede Dateifunktion nimmt auch einen Pfad der Form `scheme://path`. So brauchst du keinen Code, um Ordner zu finden:

```rust
let logo = plat::read_file("app://images/logo.png");
let ini = base::Ini::load("config://settings.ini");
plat::write_file("documents://MeinWerkzeug/Bericht.txt", text.as_bytes());
if !plat::trash("documents://MeinWerkzeug/alt.txt") { /* noch da: vor delete fragen */ }
```

| Schema | Was es enthält |
|---|---|
| `app://` | die Dateien aus `apps/NAME/assets`, ins Programm eingebaut |
| `config://`, `data://`, `cache://`, `logs://` | die eigenen Ordner der App |
| `mem://` | Dateien im Arbeitsspeicher |
| `desktop://`, `documents://`, `downloads://` | Ordner des Benutzers |
| `pictures://`, `music://`, `videos://` | weitere Ordner des Benutzers |

Hat die App ein Berechtigungsmanifest, sind die Ordner des Benutzers nur so weit offen, wie dessen Regeln es
erlauben. Du kannst auch Ordner, Overlays, Unterordner und ZIP-Archive unter einem eigenen Schema einhängen.
Einzelheiten stehen in [VFS.md](../../VFS.md).

## Einschränken, was die App darf

In der Datei `apps/NAME/PERMISSIONS` steht, worauf die App zugreifen darf. Ohne diese Datei ist alles erlaubt. Gibt
es sie, wird alles abgelehnt, was nicht darin steht. Nur die eigenen Ordner der App bleiben immer offen.

```text
fs.write $CONFIG/MeinWerkzeug/**
fs.write $DOCUMENTS/MeinWerkzeug/**
fs.user
url https
net.connect api.example.com:443
ask fs.read $PICTURES/** "Bilder einfügen"   # gefragt wird beim ersten Zugriff
agent.confirm document.save                  # ein Agent braucht das OK des Benutzers
```

Die Regeln gelten für Dateien unter Mustern, die eigenen Dateien des Benutzers, Programme, URL-Schemata, Plugins,
Drucken, den Speicher für Geheimnisse, Hosts und Ports. Der Build prüft die Datei, `ui::main!` installiert sie, und
`plat` setzt sie durch. Ein abgelehnter Pfad verhält sich wie ein fehlender, und auf stderr steht `PERMDENY ...`.
Syntax und Grenzen beschreibt [PERMISSIONS.md](../../PERMISSIONS.md).

### Den Benutzer beim ersten Zugriff fragen

Setz `ask` vor eine Regel. Dann zeigt die Bibliothek beim ersten Zugriff einen Dialog mit den Antworten „Einmal
erlauben“, „Immer erlauben“, „Ablehnen“ und „Nie erlauben“. Eine Antwort gilt für die ganze Zeile.

Im UI-Thread wird der Zugriff abgelehnt, solange die Frage offen ist. Hat der Benutzer geantwortet, bekommt die App
den Befehl `UIC_PERMISSION`. Argument 1 bedeutet erlaubt, versuch es also noch einmal:

```rust
fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
    if id == UIC_PERMISSION && arg == 1 && self.pending_import {
        self.import(ui); // der Benutzer hat es erlaubt: derselbe Zugriff noch einmal
        return true;
    }
    false // nicht behandelt: ein Schließwunsch (UIC_CLOSE) schließt das Fenster
}
```

Ein Worker-Thread wartet stattdessen auf die Antwort. Kommt nach 60 s keine, wird der Zugriff abgelehnt. Läufe ohne
Fenster fragen nie; ein Testskript antwortet mit `perm answer ...`.

> **Tipp:** Nimm `ui.permissions_page(ui.id("perms"))` in deine Einstellungen auf. Die Seite listet die Antworten
> auf, und jede lässt sich zurücksetzen.

### Plugins und Agenten

Native Plugins bringen ihre eigene Datei `<name>.permissions` mit. Was `plat` für ein Plugin tut, braucht die Rechte
des Plugins und die der App (`plat::policy::on_behalf`).

Auch ein Agent, der die App steuert, lässt sich einschränken:

| Im Manifest | Im Code | Der Agent bekommt zurück |
|---|---|---|
| `agent.confirm` | `ActionSpec::confirm()` | `confirmation_required`, solange der Benutzer nicht geantwortet hat |
| `agent.deny` | `local_only()` | `forbidden` |

### Das Betriebssystem die Regeln durchsetzen lassen

Mit einer Zeile `sandbox` im Manifest setzt auch das Betriebssystem die Regeln durch. Das schützt vor einem Fehler
oder vor nativem Code, der `plat` umgeht. Der Schutz beginnt vor dem Code der App. Mit `sandbox strict` startet die
App gar nicht erst, wenn das System die Regeln nicht durchsetzen kann. Für Apps ohne die Zeile ändert sich nichts.

| System | Womit |
|---|---|
| Linux | Landlock und seccomp |
| Windows | Process Mitigation Policies |

Zwei Grenzen solltest du kennen:

* Eine App mit `sandbox`, aber ohne `process`-Regel kann `spawn_self` nicht aufrufen.
* Dateien, die der Benutzer zur Laufzeit wählt, brauchen das Dokumentenportal eines Flatpaks oder eine `fs.*`-Regel
  für den Ordner.

Was jede Plattform durchsetzt, steht in [PERMISSIONS.md](../../PERMISSIONS.md), „OS sandbox“.

## Einstellungen speichern

Es gibt zwei Wege. `base::Ini` liest und schreibt einzelne Werte. `base::settings` bringt zusätzlich Typen, Grenzen,
eine Formatversion und eine fertige Einstellungsseite mit.

> **Achtung:** Passwörter, Tokens und Schlüssel gehören nie in Einstellungsdateien. `plat::secret` legt sie im
> Speicher des Systems ab, siehe [Kapitel 20](20-secrets.md).

### Einzelne Werte lesen und schreiben

`base::Ini` arbeitet mit Dateien aus `[section]`- und `key=value`-Zeilen. Kommentare und unbekannte Zeilen bleiben
erhalten.

```rust
let path = format!("{}/MeinWerkzeug/settings.ini", plat::config_dir().unwrap_or_default());
let mut ini = base::Ini::load(&path);       // eine fehlende Datei ist leer
let size = ini.get_int("view", "size", 10);
ini.set_int("view", "size", size + 1);
ini.save(&path);                            // atomar, legt den Ordner an
```

Speichere Einstellungen in `App::command(UIC_EXIT)`. Dieser Befehl kommt nur, wenn ein echtes Fenster lief. In
Testläufen speicherst du sie nie.

### Einstellungen mit Typ deklarieren

Deklariere jeden Schlüssel einmal mit Typ, Standard, Grenzen und Beschriftung. Ein `Schema` zählt die Schlüssel auf
und hat eine Formatversion:

```rust
use base::{Key, Schema, Settings};
const DARK: Key<bool> = Key::bool("view.dark", false).label("Dunkles Design");
const ZOOM: Key<i64> = Key::int("view.zoom", 100, 10, 800).label("Zoom (%)").step(10);
const UNIT: Key<usize> = Key::choice("view.unit", 0, &[("px", "Pixel"), ("cm", "Zentimeter")]).label("Einheit");
const NAME: Key<String> = Key::text("user.name", "", 64).label("Name").help("Steht in neuen Dokumenten.");
const LAST: Key<String> = Key::text("state.last", "", 260).hidden();   // nicht auf der Seite
static SCHEMA: Schema = Schema::new(2, &[DARK.d, ZOOM.d, UNIT.d, NAME.d, LAST.d])
    .sections(&[("view", "Ansicht"), ("user", "Benutzer")])
    .migrate(migrate);
```

Dann öffnest du die Datei, verwendest die Werte und zeigst die Seite:

```rust
let mut s = Settings::open("config://settings.ini", &SCHEMA);   // in App::init
let zoom: i64 = s.get(&ZOOM);                                    // mit Typ
s.set(&ZOOM, 120);                                               // begrenzt; true = geändert
ui.settings_page(ui::wid("settings"), &mut s);                   // die ganze Seite
s.save();                                                        // in UIC_EXIT
```

`settings_page` zeigt eine Karte pro Abschnitt. Jeder Schlüssel bekommt ein Bedienelement, das zu seinem Typ passt,
und eine Schaltfläche zum Zurücksetzen. Beschriftungen laufen durch `i18n::t`.

| Typ | Erzeugt mit | Auf der Seite | In der Datei |
|---|---|---|---|
| `Key<bool>` | `Key::bool` | Schalter | der Wert |
| `Key<i64>` | `Key::int` | Zahlenfeld | der Wert |
| `Key<f64>` | `Key::num`, mit Nachkommastellen | Zahlenfeld | der Wert |
| `Key<String>` | `Key::text`, höchstens N Bytes | Textfeld | der Text |
| `Key<usize>` | `Key::choice` | Auswahlfeld | das Wort der Auswahl |
| `Key<u32>` | `Key::color`, 0xRRGGBB | Farbschaltfläche | `#RRGGBB` |

`.restart()` kennzeichnet einen Schlüssel, der erst nach einem Neustart wirkt. `s.revision()` zählt die Änderungen.
`s.ini_mut()` nimmt freie Daten auf, zum Beispiel eine Liste zuletzt benutzter Dateien.

### Das Format später ändern

Erhöhe die Version in `Schema::new`, wenn du einen Schlüssel umbenennst oder seine Bedeutung änderst. Bei einer
älteren Datei läuft dann einmal dein `migrate`:

```rust
fn migrate(from: u32, ini: &mut base::Ini) {
    if from < 2 {
        base::settings::rename(ini, "view.size", "view.zoom");   // so hieß er in Version 1
    }
}
```

### Was am Ende in der Datei steht

* Die Datei enthält nur, was vom Standard abweicht. Kommentare und unbekannte Zeilen bleiben.
* Zurücksetzen oder das Setzen des Standards entfernt jede Zeile des Schlüssels.
* Ein Wert, der nicht zum Typ passt, wird als Standard gelesen, mit einem WARN im Log. Zahlen werden begrenzt, Texte
  gekürzt.
* Ein Neustart liest genau das zurück, was gesetzt wurde. Deshalb werden Zeilenumbrüche in einem Text zu
  Leerzeichen, und Leerzeichen am Rand fallen weg.
* Ein Wert, der für eine Zeile der Datei (64 KiB) zu lang ist, wird nicht gesetzt.

## Merken, wo die Fenster waren

Setz `AF_SAVE_STATE` in den Flags der App. Dann öffnet der nächste Start die Fenster dort, wo sie waren.

| Fenster | Was in `config://windows.ini` steht |
|---|---|
| Hauptfenster | Position, normale Größe, maximiert oder nicht |
| Werkzeugfenster (Paletten, `WF_TOOL`) | offen oder geschlossen, Lage |

Gib Werkzeugfenstern feste Ids, zum Beispiel `ui::wid("palette.layers")`. Für mehrere Anordnungen oder in Tests geht
dasselbe mit jeder `Ini`: `ui.state_save(&mut ini)` und `ui.state_load(&ini)`.

Für einige Fälle gelten eigene Regeln:

* Eine Position außerhalb aller Monitore wird zentriert.
* Die Option `--size` hat Vorrang vor der gespeicherten Größe.
* Wayland platziert Fenster selbst.
* `jfgui_STATE=FILE` nimmt eine andere Datei, `jfgui_STATE=0` keine. Testläufe rühren sie nie an.

## Bilder laden und speichern

Für Bilder ist `img_core::io` zuständig. `load_ex` liest jedes registrierte Format und liefert ein Surface in
`FMT_PARGB`, also mit vormultipliziertem Alpha:

```rust
match img_core::io::load_ex(path, None, None) {   // jedes registrierte Format -> FMT_PARGB
    Ok(sf) => {
        self.photo = Some(Rc::new(sf));
        self.photo_ver += 1;
    }
    Err(e) => self.error = Some(format!("Die Datei konnte nicht geöffnet werden ({}).", e)),
}
```

`save_opt` wählt das Format nach dem Dateinamen. `opt_init` trägt die Standardwerte von paint.net ein:

```rust
let mut opt = img_core::io::opt_init(img_core::io::format_from_path(path)); // Standardwerte von paint.net
opt.quality = 90;
if img_core::io::save_opt(path, sf, Some(&opt)) != 0 { /* ERR_* */ }
```

Fehler sind die `ERR_*`-Codes von `img_core`.

### Welche Formate es gibt

Die Laufzeit verbindet die Dateifunktionen und registriert beim Start die gängigen Formate. Für alle anderen rufst du
einmal in `App::init` `img_all::use_all_codecs()` auf.

| Verfügbar | Formate |
|---|---|
| immer | PNG, JPEG, BMP, GIF, SVG |
| nach `use_all_codecs()` | TIFF, TGA, WebP, AVIF, HEIC, JPEG XL, JPEG XR, JPEG 2000, JBIG2, DDS, PDN, PSD |

SVG meint `.svg` und `.svgz`. Sie werden in ihrer eigenen Größe gezeichnet, siehe
[Kapitel 31](31-images.md).

### Die Bildfunktionen

| Funktion | Was sie tut |
|---|---|
| `load(path)`, `decode(data)` | lesen ein Bild aus einer Datei oder aus dem Speicher |
| `save(path, &sf)` | speichert, Format nach der Endung |
| `save_ex(path, &sf, quality)` | dasselbe mit einer Qualität: PNG, JPEG, BMP, GIF |
| `load_ex`, `decode_ex(data, Some(&dec), Some(&mut meta))` | lesen mit Optionen und Metadaten |
| `encode(&sf, Some(&opt))`, `save_opt` | schreiben mit Optionen, in den Speicher oder in eine Datei |
| `detect(data, hint)` | erkennt das Format |
| `probe(data, Some(&mut meta))` | liest nur den Kopf |
| `format_info(fmt)`, `format_from_path(path)` | beschreiben ein Format, finden es nach dem Dateinamen |
| `register_dyn(...)` | ergänzt zur Laufzeit ein Format, für Plugins |

### Optionen und Metadaten

| Typ | Was er enthält |
|---|---|
| `ImgDec` | wie gelesen wird: gerades Alpha (`IMGD_STRAIGHT`), Frame oder Seite, ein Pixelbudget, welche Metadatenblöcke bleiben |
| `ImgMeta` | was die Datei sagt: Größe, Einzelheiten des Formats, Frames, ICC, EXIF, XMP |
| `ImgOpt` | wie geschrieben wird: Qualität, Aufwand, Flags (`IOF_*`), Bittiefe, Chroma, DDS- und TIFF-Auswahl, eingebettete Metadaten |

Die Optionen jedes Codecs stehen in seinem Abschnitt von API.md. `img_jxl` kennt zum Beispiel Aufwand, progressives
Laden und Photonenrauschen.

| Modul | Zweck |
|---|---|
| `img_core::meta` | `convert` und `surf_convert` zwischen `FMT_PARGB` und `FMT_ARGB`, `all_opaque` |
| `img_core::exif` | EXIF-Daten |
| `img_core::icc`, `icc_xform` | Farbmanagement, siehe `legacy/ASMLIB/docs/modules/COLOR_MANAGEMENT.md` |

## Mit PDF-Dateien arbeiten

Die Crate `pdf` schreibt, liest und zeichnet PDF-Dateien.

### Ein PDF schreiben

`pdf::Document` schreibt eine Datei. Ihre Seiten zeichnest du auf eine Zeichenfläche. Schriften bettet es als
Teilmengen ein, dazu Bilder, Links und Lesezeichen.

### Ein PDF lesen

`pdf::read::Document::open(bytes)` liest jedes PDF. Für ein verschlüsseltes nimmst du
`open_with(bytes, &Options { password, .. })`. Eine beschädigte Datei wird aus ihren Objekten wieder aufgebaut. Eine
bösartige führt zu einem Fehler, nie zu einem Panic.

| Funktion | Was du bekommst |
|---|---|
| `page_count` | die Zahl der Seiten |
| `page(i).size()` | die Größe einer Seite |
| `text(i)` | den Text einer Seite in Lesereihenfolge |
| `page_text(i)` | jede Glyphe mit ihrer Position, für Suche und Auswahl |
| `info`, `outlines`, `links` | Angaben zum Dokument, Lesezeichen, Links |
| `fields` | die Werte des Formulars |
| `attachments` | eingebettete Dateien, etwa das XML einer ZUGFeRD-Rechnung |

### Eine Seite anzeigen

`render(i, &RenderOptions { .. })` zeichnet eine Seite in ein `gfx::Surface`. `page_pixels(i, dpi)` nennt ihre Größe
in Pixeln.

| Feld von `RenderOptions` | Bedeutung |
|---|---|
| `dpi` | die Auflösung |
| `region` | nur ein Teil der Seite. Ein Betrachter fordert damit die Kacheln an, die er gerade zeigt. |
| `background` | die Farbe unter der Seite |
| `annotations` | zeichnet auch Formularfelder, Stempel und Kommentare |
| `fonts` | eine `FontSource` für Schriften, die nicht im Dokument eingebettet sind. Standard ist `SystemFonts`: die installierten Schriften über `text::fontdb`. |

Gezeichnet werden alle Farbräume, eingebettete Schriften und solche des Systems, Bilder, Verläufe, Muster und
Transparenz, und zwar so wie von `pdftoppm` aus Poppler.

## Drucken

`plat::print(&mut job)` druckt ein Bild auf eine Seite und zeigt dazu den Druckdialog des Systems. Der `PrintJob`
enthält die Pixel und das Layout:

| Feld | Werte |
|---|---|
| `title` | der Name des Dokuments |
| `paper` | `PAPER_*` |
| `flags` | `PJF_LANDSCAPE`, `PJF_CENTER` |
| `scale` | `PJS_FIT`, `PJS_DPI`, `PJS_PERCENT` |
| `margin` | in 1/100 mm |

### Mehrere Seiten drucken

Eine Webseite oder ein Bericht ist ein `plat::PrintDoc`. `begin` öffnet den Dialog. Es liefert einen Fehler, wenn
nichts gedruckt werden soll:

```rust
let mut job = plat::PrintJob::new(None, "Seite");  // Titel, Papier, PJF_*, Rand, Skalierung
job.margin = 1000;                                 // 10 mm (1/100 mm)
let mut d = match plat::PrintDoc::begin(&job, n) { // der Dialog: Drucker, Papier, Kopien, Seiten 1..=n
    Ok(d) => d,
    Err(_) => return,                              // ERR_CANCEL, ERR_UNSUPPORTED, ERR_IO
};
let page = d.page();                               // das gewählte Papier in pt (72 pro Zoll), Ränder
```

Dann fügst du die Seiten hinzu, die der Benutzer gewählt hat, und beendest den Auftrag:

```rust
if d.pdf_native() && have_pdf {
    d.add_pdf(&pdf_bytes);                         // Linux: das eigene PDF der App, wie es ist
} else {
    for k in 1..=n {
        if d.wants(k) {                            // der Bereich, den der Dialog gewählt hat
            d.add_image(&render_page(k, &page));   // ein PrintSrc, platziert wie von layout()
        }
    }
}
let r = d.end();                                   // 0: unterwegs zum Drucker
```

* Zeichne jede Seite für die Größe aus `page()`, in der Auflösung des Druckers oder in einer festen.
* Für 300 dpi setzt du `job.dpi_x = 300.0` mit `PJS_DPI` und machst das Bild `page.w / 72 * 300` Pixel breit.
* `PJS_FIT` skaliert jedes Bild in den bedruckbaren Bereich.
* `d.abort()` verwirft den Auftrag. `end()` ohne eine Seite liefert `ERR_DIMS`.

### Unterschiede zwischen den Plattformen

| System | Wie mehrere Seiten gedruckt werden |
|---|---|
| Windows | `PrintDlgExW` und GDI, eine Seite nach der anderen in den Spooler. Der Dialog bietet einen Seitenbereich `1..=n` an, wenn `n > 0` ist. |
| Linux | der Dialog des Portals, dann bekommt dessen `Print` ein PDF: alle Seiten oder das eigene PDF der App (`pdf_native()`) |
| Android | die Seiten oder das eigene PDF der App gehen bei `end()` als PDF an den `PrintManager` des Systems |
| macOS, iOS, Browser | noch nicht: `begin` liefert `ERR_UNSUPPORTED`, außer in der Testvariante |

Frag, bevor du es anbietest: `plat::capabilities().supports(plat::CAP_PRINT_PAGES)`. `CAP_PRINT` steht für
`plat::print`, eine Seite. macOS kann das, iOS und der Browser können es nicht.

Unter Android gibt es vor den Seiten keinen Dialog. Er kommt, nachdem `end` zurückgekehrt ist; 0 bedeutet also, dass
der Dialog den Auftrag hat. Dort wählt der Benutzer einen Drucker oder „Als PDF speichern“, Papier, Kopien und Seiten
und sieht eine Vorschau. `plat::print` macht dasselbe mit einer Seite.

### In Tests drucken

Tests sehen nie einen Dialog oder Papier. Ohne die Variable `jfgui_PRINT_TO` antwortet ein Lauf ohne Fenster mit
`ERR_UNSUPPORTED`. Siehe `apps/plattest/tests/printdoc.uis`.

| Variable | Bedeutung |
|---|---|
| `jfgui_PRINT_TO=FILE` | druckt in diese Datei: unter Windows über einen Drucker, sonst als PDF der Seiten |
| `jfgui_PRINT_PRINTER` | Windows: der Drucker dafür. Standard ist „Microsoft Print to PDF“. |

## Ein Log schreiben

```rust
plat::log!(plat::LOG_INFO, "net", "{} bytes from {}", n, host);
plat::log_warn("net", "no answer");
```

Das Makro `plat::log!` formatiert seinen Text nur, wenn ein Ziel die Stufe haben will. Die Kurzformen `log_error`,
`log_warn`, `log_info` und `log_debug` nehmen einen Bereich und eine fertige Meldung.

### Wohin die Zeilen gehen

| Ziel | Stufe | Einzelheiten |
|---|---|---|
| Ringpuffer im Speicher | bis DEBUG | die neuesten 64 KiB |
| stderr | ab WARN | |
| Datei `logs://APP.log` | ab INFO | nur mit `AF_LOG_FILE` in den Flags der App. Bei 1 MiB wird sie zu `.1`. Drei ältere Dateien bleiben erhalten. |

`logs://` ist der Log-Ordner der App:

| System | Ordner |
|---|---|
| Windows | `%LOCALAPPDATA%/APP/Logs` |
| Linux | `$XDG_STATE_HOME/APP`, meist `~/.local/state/APP` |

### Stufe und Datei von außen ändern

| Variable | Werte |
|---|---|
| `jfgui_LOG` | `error`, `warn`, `info`, `debug` oder `trace`: die Stufe |
| `jfgui_LOG_FILE` | ein Pfad, `1` für die Standarddatei oder `0` für keine |

### Was sonst noch im Log steht

Auch die Zeilen von `ui.warn` stehen darin. Die Laufzeit protokolliert Start, Ende, Ruhezustand, das Ende der Sitzung
und geänderte Einstellungen. Für einen eigenen Bericht liefert `plat::log_recent(max)` die neuesten Zeilen.

`log_file` lehnt eine Datei auf einem Mount ohne Streams oder echte Dateien ab. Ihre Zeilen kämen dort erst an, wenn
das Log endet.

### Nach einem Absturz

Ein Absturz oder ein Panic gibt die letzten Zeilen des Ringpuffers aus und vermerkt sich in der Log-Datei, bevor der
eigene Crash-Hook der App läuft. Dabei wird weder Speicher angefordert noch gewartet:

* Ein nicht blockierendes stderr, das eine halbe Sekunde lang nichts annimmt, wird aufgegeben.
* Die Absturzzeile geht nur in eine echte Datei, nicht in den Stream eines Mounts, und sie rotiert die Datei nicht.

## Quellen und Fußnoten in Dokumenten

Diese Teile sind für Apps gedacht, die Textdokumente bearbeiten.

### Ein Literaturverzeichnis führen

| Typ | Aufgabe |
|---|---|
| `doc_core::SourceLibrary` | enthält ein eigenständiges Literaturverzeichnis und seinen ID-Höchststand, damit keine ID zweimal vergeben wird |
| `SourceLibraryEditor` | ergänzt atomare Änderungen und ein begrenztes Rückgängig und Wiederholen |
| `doc_io::LibraryStore` | liest und schreibt die Datei: ein strenger eigener XML-Codec, begrenztes Lesen, Prüfung auf Sperren und Konflikte, Sicherung und Schreiben als atomare Folge |

`prepare_recovery` hält den Stand der Hauptdatei und ihrer Sicherung fest, damit der Benutzer sie zuerst ansehen
kann. Der gelieferte Token stellt nur wieder her, wenn beide Dateien noch unverändert sind. Pfade von Profilen,
Bestätigungsdialoge und die Wahl des Literaturverzeichnisses für ein Dokument gehören in deine App.

### Fußnoten und Endnoten

`doc_core::Note` enthält die Absätze einer Anmerkung. Eine `Inline::NoteReference` verankert sie genau einmal im
Haupttext. Ändere Anmerkungen über diese Bearbeitungen, dann ist jede ein einzelner Schritt im Verlauf:

| Bearbeitung | Wirkung |
|---|---|
| `Edit::InsertNote` | fügt eine Anmerkung ein |
| `SetNoteKind` | ändert die Art: Fußnote oder Endnote |
| `RemoveNote` | entfernt die Anmerkung |

Absatzänderungen, Suche, Zitate und Quellen nehmen auch die IDs von Absätzen innerhalb einer Anmerkung.

`note_number` ermittelt die Dezimalzahl aus der Reihenfolge der Anker, für jede Art getrennt. Speichere diese Nummer
nie als Identität der Anmerkung.

* `doc_io` kümmert sich um die begrenzten Teile einer DOCX-Datei für Anmerkungen und ihre Beziehungen im Paket.
* `doc_layout` hält am Seitenende Platz für Fußnoten frei, setzt lange Anmerkungen fort und hängt Endnoten an.
* Zeichne jedes Element von `Page.separators` zusammen mit den Zeilen der Seite.
* Anmerkungen haben im Hit-Test normale Absatz-IDs. So kann die App aus der Vorschau in ihren Editor springen.
