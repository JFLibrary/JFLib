# 11. Styles, Themes, Schriften

Ein Style bestimmt, wie alle Bedienelemente aussehen. Du wählst ihn, wenn du die App baust. Darauf liegen das Theme,
also hell oder dunkel und die Akzentfarbe, und die Schriften. Dieses Kapitel zeigt, wie du sie auswählst, wie du in
passenden Farben zeichnest und wie deine App dem System des Benutzers folgt.

| Du möchtest | Lies |
|---|---|
| der App ein anderes Aussehen geben | [Einen Style wählen](#einen-style-wählen) |
| selbst etwas in passenden Farben zeichnen | [Die Farben des Themes verwenden](#die-farben-des-themes-verwenden) |
| eine Schrift oder ein Icon wählen | [Die Schriften des Styles verwenden](#die-schriften-des-styles-verwenden) |
| den Einstellungen des Benutzers folgen | [Den Einstellungen des Systems folgen](#den-einstellungen-des-systems-folgen) |
| hohen Kontrast, großen Text, weniger Bewegung unterstützen | [Kontrast, Textgröße und Bewegung beachten](#kontrast-textgröße-und-bewegung-beachten) |
| den Benutzer eine Schrift wählen lassen | [Die Schriften des Systems verwenden](#die-schriften-des-systems-verwenden) |
| Stärke, Breite und andere Achsen einer Schrift nutzen | [Variable Schriften verwenden](#variable-schriften-verwenden) |
| lange Wörter trennen | [Text mit Silbentrennung](#text-mit-silbentrennung) |

## Einen Style wählen

Das Aussehen kommt aus einer Style-Crate, die beim Bauen gelinkt wird. Nur der gelinkte Style steckt im Programm.

| Style | Aussehen |
|---|---|
| `winui` | Windows 11, der Standard |
| `classic` | Windows 2000 |
| `macos` | macOS |
| `kde` | KDE Plasma Breeze |
| `netlab` | flach, kompakt, nüchtern |

| Wo | So wählst du |
|---|---|
| eine eigene App | die Umgebungsvariable `JFLIB_STYLE` beim Bauen. `jflib::style` ist dann dieser Style, ohne die Variable `winui`. Siehe [Kapitel 2](02-skeleton.md). |
| Pakete in mehreren Styles | `cargo jflib package --styles` |
| eine App im JFLib-Repository | die Datei `apps/NAME/STYLE`. `build_rs.py ... --style S` hat Vorrang. |

[STYLES.md](../../STYLES.md) beschreibt das Modell und zeigt, wie du einen Style schreibst.

> **Tipp:** Du willst nur andere Farben, Ecken, Abstände, Höhen der Bedienelemente oder Schriftgrößen? Dafür brauchst
> du keine Style-Crate, sondern ein App-Theme. Auch mehrere Styles in einer App, umschaltbar zur Laufzeit, sind
> möglich. Beides steht in [Kapitel 34](34-app-themes.md).

## Die Farben des Themes verwenden

Wenn du selbst etwas zeichnest, nimm die Farben aus dem Theme. Eine benannte Farbe des Themes heißt Token.
`ui.color` liefert die Farbe eines Tokens:

```rust
let text = ui.color(T_TEXT);
let accent = ui.color(T_ACCENT);
```

Die Tokens stehen in `ui::consts`, zum Beispiel `T_TEXT`, `T_ACCENT`, `T_CTRL` und `T_BG`. Mit ihnen passt deine
Zeichnung zu jedem Style, hell wie dunkel.

### Zwischen hell und dunkel umschalten

| Funktion | Was sie tut |
|---|---|
| `ui.theme_set(0)` | hell |
| `ui.theme_set(1)` | dunkel |
| `ui.theme_set(2)` | wie das System |
| `ui.theme_dark()` | sagt, ob das dunkle Theme aktiv ist |
| `ui.accent_set(rgb)` | setzt die Akzentfarbe |

Auf der Kommandozeile bewirken `--theme light`, `--theme dark` und `--accent RRGGBB` dasselbe.

### Der Fensterrahmen unter Windows

Die Fenster bitten DWM, das den Desktop von Windows zeichnet, um einen Rahmen, der so dunkel ist wie das Theme
(`plat::set_frame_dark`). Das betrifft eine Titelleiste des Systems und den Rand von Windows 11. Die Farbe des Rands
bleibt die des Systems. Hat der Benutzer für Titelleisten und Ränder eine Akzentfarbe gewählt, hat sie Vorrang. Vor
Windows 10 1809 kennt DWM keine dunklen Rahmen, dort bleiben sie, wie sie sind.

## Die Schriften des Styles verwenden

| Schrift | Verwendung |
|---|---|
| `FONT_REG`, `FONT_SEMI`, `FONT_BOLD` | normaler, halbfetter und fetter Text |
| `FONT_ICON` | Icons |

Icons sind `IC_*`-Codepunkte aus `ui::keys`. Die Icon-Schrift jedes Styles ordnet sie zu.

`ui.ts_font(TS_*)` wählt einen Textstil in der Text-Engine `ui.text`. Damit misst du Text:

```rust
ui.ts_font(TS_BODY);
let w = ui.text.width("Beispieltext");
```

## Den Einstellungen des Systems folgen

In einem echten Fenster folgt die Oberfläche dem System des Benutzers, beim Start und auch, wenn sich etwas ändert.
Die App bekommt dann den Befehl `UIC_SETTINGS`. `plat::sys_settings()` liefert die Einstellungen.

| Einstellung | Hinweis |
|---|---|
| hell oder dunkel | mit `theme_set(2)` |
| Akzentfarbe | außer `AppDesc` oder `--accent` setzen eine |
| hoher Kontrast | siehe [Kontrast, Textgröße und Bewegung beachten](#kontrast-textgröße-und-bewegung-beachten) |
| „Bewegung reduzieren“ | `ui.anim_off()` |
| Textgröße | |
| Zeit für Doppelklick und Blinken des Textcursors | |
| Zeilen und Zeichen einer Raste des Mausrads | `ui.wheel_lines()`, `ui.wheel_chars()` |
| Schriftglättung | `ui.font_prefs()` liefert Glättung, Hinting und Subpixel-Reihenfolge |

### Einstellungen mit Variablen überschreiben

Die `jfgui_*`-Variablen haben überall Vorrang. Ein Lauf ohne Fenster beachtet nur sie, deshalb sehen Bilder auf jedem
Rechner gleich aus.

| Variable | Setzt |
|---|---|
| `jfgui_THEME`, `jfgui_ACCENT` | hell oder dunkel, Akzentfarbe |
| `jfgui_CONTRAST`, `jfgui_REDUCE_MOTION`, `jfgui_TEXT_SCALE` | Kontrast, Bewegung, Textgröße |
| `jfgui_DOUBLE_CLICK_MS`, `jfgui_CARET_BLINK_MS` | Zeiten in Millisekunden |
| `jfgui_WHEEL_LINES` | eine Zahl oder `page` |
| `jfgui_WHEEL_CHARS` | eine Zahl |
| `jfgui_FONT_AA`, `jfgui_FONT_HINTING`, `jfgui_FONT_RGBA` | Glättung, Hinting, Subpixel-Reihenfolge |
| `jfgui_BUTTON_LAYOUT`, `jfgui_TITLEBAR_*_CLICK` | Schaltflächen der Titelleiste und was Klicks darauf tun |

### Woher die Einstellungen kommen

| System | Quelle |
|---|---|
| Windows | Registry und Systemaufrufe |
| Linux | das Einstellungsportal, danach Dateien (siehe unten) |
| Browser | seine Media Queries, `web/system.js` |
| Android | die Konfiguration des Geräts, `android/GallerySystem.java` |

Eine Raste des Mausrads scrollt 3 Zeilen, außer Windows (`SPI_GETWHEELSCROLLLINES`, `SPI_GETWHEELSCROLLCHARS`) oder
KDE (`[KDE] WheelScrollLines` in `kdeglobals`) sagt etwas anderes.

**Linux.** Fehlt das Portal oder sagt es zu etwas nichts, kommen diese Dateien an die Reihe. Änderungen werden live
übernommen, über inotify auf `$XDG_CONFIG_HOME` und den GTK-Ordnern. `jfgui_CONFIG_SETTINGS=0` überspringt die
Dateien.

| Reihenfolge | Datei | Was gelesen wird |
|---|---|---|
| 1 | `~/.config/gtk-4.0/settings.ini` | `gtk-application-prefer-dark-theme` oder ein `gtk-theme-name`, der auf `-dark` oder `:dark` endet |
| 2 | `gtk-3.0/settings.ini` | dasselbe |
| 3 | `~/.config/kdeglobals` | dunkel: die Helligkeit von `[Colors:Window] BackgroundNormal`, sonst ein `[General] ColorScheme` mit „Dark“ im Namen |
| 3 | `~/.config/kdeglobals` | Akzent: `[General] AccentColor`, unter KDE oder wenn es gar kein Portal gibt |

**Browser.** Die Standardschriftgröße ist die Textgröße. Die übrigen Einstellungen sind Media Queries:

| Media Query | Einstellung |
|---|---|
| `prefers-color-scheme` | hell oder dunkel |
| `prefers-contrast`, `forced-colors` | hoher Kontrast, mit den Systemfarben des erzwungenen Schemas |
| `prefers-reduced-motion` | Bewegung reduzieren |

**Android.** Das Manifest der App muss `uiMode|fontScale` in `configChanges` nennen.

| Quelle | Einstellung |
|---|---|
| Nachtmodus, Schriftskalierung | hell oder dunkel, Textgröße |
| `ANIMATOR_DURATION_SCALE` 0 | Bewegung reduzieren |
| Text mit hohem Kontrast, Kontraststufe | hoher Kontrast |
| dynamische Farben, ab API 31 | Akzentfarbe |

## Kontrast, Textgröße und Bewegung beachten

| Aufgabe | Aufruf | Kommandozeile |
|---|---|---|
| hoher Kontrast an, aus oder wie das System | `ui.set_contrast(Some(true))`, `Some(false)`, `None` | `--contrast high` |
| hohen Kontrast abfragen | `ui.high_contrast()` | |
| Text und Zeilenhöhen skalieren | `ui.set_text_scale(percent)` | `--text-scale` |
| weniger Bewegung an, aus oder wie das System | `ui.set_reduced_motion(Some(true))`, `Some(false)`, `None` | `--anim` |

Die Bedienelemente behalten ihre Größe, wenn der Text skaliert wird.

### Für hohen Kontrast zeichnen

Bei hohem Kontrast kommt jedes Token aus den Farben des Schemas. Unter Windows sind das die des Systems, sonst Weiß auf
Schwarz oder Schwarz auf Weiß. Flächen sind deckend, Ränder haben die Textfarbe, Akzente die Hervorhebungsfarbe. Deine
eigenen Bedienelemente machen mit, wenn du sie mit Tokens wie `T_TEXT`, `T_CTRL_STROKE` und `T_ACCENT` statt mit
festen Farben zeichnest.

### Eigene Farben prüfen

Für Diagramme und Zeichenflächen mit eigenen Farben liefert `ui::contrast_ratio(a, b)` den Kontrast zweier Farben nach
WCAG 2. `luminance` ist die relative Leuchtdichte.

| Was | Nötiger Kontrast |
|---|---|
| Text | 4,5 |
| grafische Objekte | 3 |

Ein Selbsttest kann eine Palette mit `style::STYLE.tokens(dark)` vergleichen. `uitest.rs` von JFNetworker macht das.

## Die Schriften des Systems verwenden

Ein `FontSel` beschreibt eine Schrift: Familie, Stärke, kursiv, Größe in Punkt und die Achsen einer variablen
Schrift. Der Benutzer wählt sie mit `ui.font_picker`, und `ui.font_load` macht daraus eine Schrift-ID:

```rust
if ui.font_picker(ui::wid("font"), &mut self.font) & EV_ACT != 0 { self.redraw = true; }
if let Some(f) = ui.font_load(&self.font) {
    ui.text_in_font(f, self.font.size, "Beispieltext");
}
```

| Funktion | Was sie tut |
|---|---|
| `FontSel::new` | eine Schrift ohne Achsenwerte |
| `ui.font_picker(id, &mut sel)` | eine kompakte Auswahlliste der Familien mit Suche und ein Feld für die Größe |
| `ui.font_dialog(id, &open, &mut sel)` | der ganze Dialog: Suche, Familien, Schnitte, Größen, Achsen, Vorschau. OK schreibt `sel`. |
| `ui.font_load(&sel)` | findet die Schrift und liefert ihre ID |
| `ui.font_resolved(&sel)` | nennt die gefundene Familie |
| `ui.text_in_font(id, pt, s)` | zeichnet eine Zeile damit |

### Wie eine Familie gefunden wird

`font_load` löst Namen auf wie fontconfig. Neben den installierten Familien kennt es:

| Art | Namen |
|---|---|
| generische Familien | `sans-serif`, `serif`, `monospace`, `cursive`, `system-ui`, `emoji`, `math` |
| Ersatzschriften | Arial ↔ Liberation Sans, Helvetica → Arial |
| Schriften der Sprache | die der Sprache der Oberfläche |

Die Regeln kommen unter Linux aus `/etc/fonts`, sonst aus eingebauten Tabellen (`text::fontconf::FontConf`). Für Tests
ersetzen `jfgui_FONTDIRS` und `jfgui_FONTCONF` die Ordner und Regeln des Systems.

### Fehlende Zeichen

Fehlt einer Schrift ein Zeichen, etwa ein Emoji oder ein chinesisches Zeichen, wird es mit einer anderen Schrift
gezeichnet. Gesucht wird in dieser Reihenfolge:

1. Die eigene Kette der App, gesetzt mit `ui.text.set_fallback_fonts(&[id, ...])`.
2. Die Familien in `jfgui_FALLBACK_FONTS="Family;Family"`.
3. Die Schriften zur Sprache der Oberfläche. So bekommen Han-Zeichen die Formen von ja, zh-Hans oder zh-Hant.
4. Die Liste des Systems.

| System | Schriften in der Liste |
|---|---|
| Windows | Segoe UI Symbol, Segoe UI Emoji, YaHei, ... |
| Linux | DejaVu, Noto, WenQuanYi, ... |
| Android | die Familien aus `/system/etc/fonts.xml` in deren Reihenfolge: Roboto, die Noto-Schriften der einzelnen Schriftsysteme, Noto Sans CJK, Noto Color Emoji |

Die Schriftordner werden einmal durchsucht, das Ergebnis liegt in `cache://fontdb.fdb`. Unter Android sind das
`/system/fonts` und `/product/fonts`.

`ui.text.set_system_fallback(on)` schaltet die Systemschriften ein oder aus. In einem Fenster sind sie an. In Läufen
ohne Fenster sind sie aus, damit Bilder auf jedem Rechner gleich sind. Text, der den Schriften der App fehlt, zeigt dann
für jedes Zeichen das `?` der Schrift, zum Beispiel CJK in einem Style mit lateinischen Schriften. So schaltest du sie
von außen um:

| Wo | Wie |
|---|---|
| Umgebung | `jfgui_FONT_FALLBACK=1` an, `jfgui_FONT_FALLBACK=0` aus |
| Testskript | `system env jfgui_FONT_FALLBACK 1`, an ab dieser Zeile |

## Variable Schriften verwenden

Eine variable Schrift ist eine Datei mit einstellbaren Achsen. Ein `FontSel` mit einer solchen Familie funktioniert
wie jeder andere. Stärke, kursiv und Größe stellen ihre Achsen von selbst ein. Weitere nennst du mit `set_axis`:

```rust
let mut sel = FontSel::new("Bahnschrift", 12.0);
sel.weight = 600;                      // wght 600, kein künstliches Fett
sel.set_axis(*b"wdth", 80.0);          // schmal
if let Some(f) = ui.font_load(&sel) {
    ui.text_in_font(f, sel.size, "Variabel");
}
```

| Achse | Bedeutung | Gesetzt durch |
|---|---|---|
| `wght` | Stärke | die Stärke |
| `ital` | kursiv | kursiv. Ohne diese Achse gilt der am stärksten geneigte Wert von `slnt`. |
| `slnt` | Neigung | kursiv oder `set_axis` |
| `opsz` | optische Größe | die Größe in Punkt |
| `wdth` | Breite | `set_axis`, zum Beispiel `sel.set_axis(*b"wdth", 75.0)` |

Eine Schrift kann auch eigene Achsen haben. Werte, die du nennst, stehen in `sel.axes` und haben Vorrang.
`sel.axis(tag)` liest einen aus.

Im Schriftdialog sind die benannten Instanzen einer variablen Familie ihre Schnitte. Jede Achse, die nicht verborgen
ist, bekommt einen Schieberegler und ein Zahlenfeld, mit Bereich und Namen aus der Schrift. Für `opsz` gibt es
„Automatisch“, dann folgt sie der Größe. Die kompakte Auswahlliste zeigt nur Familie und Größe.

> **Hinweis:** Rufe `font_load` in jedem Frame auf, statt dir die ID zu merken. Es behält die Instanzen der 64 zuletzt
> gewählten variablen Schriften und entlädt ältere.

### Variable Schriften in der Text-Engine

Bringt deine App eine Schrift selbst mit, nimmst du direkt die Text-Engine:

```rust
// eine eigene Schrift der App
let id = ui.text.load_mem(include_bytes!("../assets/MyFont-VF.ttf"), 0) as u32;
let heavy = ui.text.vary(id, &[(*b"wght", 800.0), (*b"opsz", 24.0)]);
```

| Funktion von `ui.text` | Was sie tut |
|---|---|
| `var_axes(id)` | die Achsen: Tag, Minimum, Standard, Maximum, verborgen, Name |
| `var_instances(id)` | die benannten Instanzen |
| `vary(id, &[(tag, value)])` | erzeugt eine Instanz mit eigener Schrift-ID |
| `vary_named(id, i)` | dasselbe für eine benannte Instanz |
| `var_values(id)` | die Werte in Benutzereinheiten |
| `var_coords(id)` | die Werte normalisiert auf F2Dot14, wie HarfBuzz sie nennt |

Eine Instanz hat eigene Einträge im Glyphen-Cache und eigene Metriken (MVAR) und wird an ihren Koordinaten geformt.
Dieselben Werte ergeben dieselbe ID, die Standardwerte die Schrift selbst. Künstliche Schnitte werden übernommen.
Entlädst du die Schrift, verschwinden auch ihre Instanzen. Für eine installierte Schrift liefert
`FontDb::variations(face)` die Achsen und Instanzen.

### Was unterstützt wird

| Es variieren | Quelle |
|---|---|
| TrueType-Konturen | gvar |
| CFF2-Konturen | `blend` in den Charstrings, zum Beispiel Noto Sans CJK VF und Noto Serif CJK VF, die Fedora installiert |
| Vorschubbreiten | HVAR, sonst die Phantompunkte von TrueType-Schriften |
| Kerning | die Variationsdeltas von GPOS |
| Abbildung der Achsen | avar |
| Metriken | MVAR |

Koordinaten, Konturen und Vorschubbreiten stimmen mit HarfBuzz überein. Nicht unterstützt werden VVAR und avar 2 über
seine Segment-Maps hinaus.

CFF2-Schriften laden wie andere Schriften, als `.otf` und als Sammlung (`.ttc`, `.otc`), deren Schriften sich eine
CFF2-Tabelle teilen. `FontDb` (Flag `FDFF_CFF2`) und der Ersatz für fehlende Zeichen finden sie. Ihre Konturen
bekommen kein Hinting, wie die von CFF-Schriften.

## Text mit Silbentrennung

Ein langes Wort, das nicht passt, kann an einer Trennstelle umbrechen. Gib einem umbrochenen Text `TX_HYPHENATE` mit
oder einem mehrzeiligen Textfeld `TB_HYPHENATE`:

```rust
ui.next_size(240, 0);
ui.text(TS_BODY | TX_WRAP | TX_HYPHENATE, "Donaudampfschifffahrtsgesellschaft");
ui.textbox(ID_NOTE, None, &mut self.note, 4096 | TB_MULTI | TB_WRAP | TB_HYPHENATE);
```

Das Wort bricht an der letzten Stelle um, die noch passt, und dort wird ein Trennstrich gezeichnet. In einem Textfeld
geschieht das nur auf dem Bildschirm, der Text bleibt, wie er getippt wurde.

| Flag | Braucht |
|---|---|
| `TX_HYPHENATE` | `TX_WRAP` |
| `TB_HYPHENATE` | `TB_MULTI \| TB_WRAP` |

Weiche Trennstriche (U+00AD) wirken in jedem umbrochenen Text, auch ohne diese Flags. In einer Zeile sind sie
unsichtbar, am Zeilenumbruch zeigen sie einen Trennstrich. Ein Wort mit weichen Trennstrichen wird nicht anders
getrennt.

### Die Sprache wählen

| Funktion | Sprache |
|---|---|
| (keine) | die der Oberfläche, `font_language()` |
| `ui.hyph_language(tag)` | eine andere für alle Texte |
| `ui.next_hyph_language(tag)` | nur für den nächsten umbrochenen Text oder das nächste Feld eine andere |

### Woher die Trennmuster kommen

Wörterbücher werden wie Hunspell-Dateien gefunden (`spell::find_hyphen`). Gesucht wird hier:

* in den Wörterbuch-Erweiterungen von LibreOffice
* in `/usr/share/hyphen` und den anderen Datenordnern
* in DICPATH
* in `config://hyphen` und `app://hyphen`

> **Hinweis:** Läufe ohne Fenster suchen nur in `app://`.

Du kannst auch eigene Muster mitbringen:

```rust
// eigene Muster (sonst wird das Wörterbuch der Sprache in den Quellen gesucht)
if let Some(h) = spell::Hyphenator::from_tex(include_str!("../assets/hyph-la.tex")) {
    ui.hyph_set("la", h); // h.hyphenated(word, "-") zeigt die Trennstellen
}
```

Ein `spell::Hyphenator` arbeitet mit dem Algorithmus von Liang auf zwei Formaten:

| Format | Was es versteht |
|---|---|
| `hyph_xx_YY.dic` von libhyphen | jeden Zeichensatz der ersten Zeile, `NOHYPHEN`, zwei Stufen mit `NEXTLEVEL` und die Mindestlängen unten. Die Ergebnisse sind die von libhyphen. |
| TeX | `\patterns{}` und `\hyphenation{}` |

Die Mindestlängen in einem Wörterbuch sind `LEFTHYPHENMIN`, `RIGHTHYPHENMIN`, `COMPOUNDLEFTHYPHENMIN` und
`COMPOUNDRIGHTHYPHENMIN`.

## Einzelheiten

### Subpixel-Glättung

Die Subpixel-Glättung macht Text schärfer, indem sie die roten, grünen und blauen Teile jedes Pixels nutzt, ähnlich
wie ClearType. In einem Fenster gilt die Reihenfolge, die das System nennt: die Ausrichtung von ClearType oder `rgba`
des Portals oder von fontconfig. Hat der Benutzer die Schriftglättung ausgeschaltet, sind die Glyphen schwarz-weiß.

Läufe ohne Fenster bleiben bei Graustufen. `jfgui_FONT_RGBA=rgb` (oder `bgr`, `vrgb`, `vbgr`) erzwingt sie auch dort.

Mit `ui.text.set_subpixel` setzt du die Reihenfolge selbst:

| Konstante | Anordnung der Subpixel |
|---|---|
| `text::SUBPIXEL_RGB`, `SUBPIXEL_BGR` | nebeneinander |
| `SUBPIXEL_VRGB`, `SUBPIXEL_VBGR` | übereinander |
| `SUBPIXEL_NONE` | aus, Graustufen |

> **Achtung:** Zeichnest du Text in ein XRGB-Surface, das später skaliert oder gespeichert wird? Dann schalte die
> Subpixel-Glättung dafür aus: `set_subpixel(SUBPIXEL_NONE)`, danach zurück auf den Wert, den `subpixel()` hatte.

Verwendet wird sie nur dort, wo es sicher ist, nämlich auf dem deckenden Framebuffer des Fensters (`FMT_XRGB`). In
Graustufen bleiben:

* Ebenen und Bilder (`FMT_PARGB`, `FMT_A8`)
* farbige Glyphen (COLR, CBDT) und die Icon-Schrift
* Glyphen, die zu groß für den Glyphen-Cache sind
* schwarz-weißer Text

So funktioniert es: Glyphen werden quer zu den Subpixeln mit dreifacher Auflösung gerastert. Der 5-Tap-LCD-Filter von
FreeType hält Farbsäume klein. Jeder Farbkanal wird mit seiner eigenen Abdeckung im linearen Licht gemischt, mit
Gamma 1,6. Die Abdeckung wird an die Leuchtdichte der Textfarbe angepasst, damit schwarzer und weißer Text so kräftig
bleibt wie Text in Graustufen. Das Alpha der Textfarbe skaliert die Abdeckung.

Gespiegelte Fenster für Sprachen von rechts nach links behalten die physische Reihenfolge, denn gespiegelt werden ihre
Befehle und nicht ihre Pixel.

### Eingabemethoden

Mit einer Eingabemethode setzt der Benutzer Zeichen für CJK und andere Schriften zusammen. Das Textfeld bekommt den
Text in Arbeit als `E_PREEDIT` und den fertigen Text als `E_IME_COMMIT`. Es meldet seinen Textcursor, deshalb folgt ihm
das Fenster mit den Vorschlägen.

| System | Eingabemethode |
|---|---|
| Windows | IMM |
| Wayland | text-input-v3 |
| X11 | IBus und das IBus-Frontend von fcitx5, über das Session-Bus-Portal `org.freedesktop.portal.IBus` |

`jfgui_IME=0` schaltet IBus aus. Ohne Eingabemethode werden Tasten nicht verzögert.
