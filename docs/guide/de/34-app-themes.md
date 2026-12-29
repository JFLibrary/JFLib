# 34. App-Themes und Style zur Laufzeit

Deine App soll eigene Farben, Ecken, Abstände und Schriften haben, aber du willst keinen ganzen Style schreiben? Dann
nimm ein App-Theme. Es liegt über dem aktiven Style, kommt aus einer kleinen Datei oder aus dem Code und wirkt ab dem
nächsten Frame. Eine App kann auch mehrere Styles linken und zur Laufzeit zwischen ihnen wechseln.

[STYLES.md](../../STYLES.md) beschreibt das ganze Format und wie die Styles es lesen. Der Code steht in
[`ui/theme_app.rs`](../../../lib/ui/theme_app.rs).

## Der App ein eigenes Aussehen geben

Schreib eine Theme-Datei und leg sie zu den Assets der App:

```ini
# app://themes/ocean.theme (apps/themedemo/assets/themes)
[theme]
name = Ozean
[light]
accent = #0F7B8A
bg = #EAF3F5
text = #0B2A33
[dark]
accent = #4FC3D1
bg = #0E1E24
[metrics]
radius = 8
spacing = 110%
control_height = 36
[text]
body.size = 15
subtitle.weight = bold
```

Dann lädst du sie. Der Pfad kann auch eine Datei des Benutzers in `config://` sein:

```rust
// eine Theme-Datei der App (apps/NAME/assets/themes/...) oder des Benutzers (config://)
match ui.load_theme("app://themes/ocean.theme") {
    Ok(()) => {}
    Err(e) => self.error = e.to_string(),   // "Zeile 5: „#12345“ ist keine Farbe (#RRGGBB oder #AARRGGBB)"
}
```

Willst du ein Theme ausprobieren, ohne die App zu ändern, dann starte sie mit `--theme-file PATH`. Es wird nach
`App::init` angewendet.

### Was eine Theme-Datei setzen kann

| Schlüssel | Was er ändert |
|---|---|
| jedes `T_*`-Farbtoken, geschrieben `bg`, `text`, ... | die Farbe. `[light]` und `[dark]` setzen eines davon, `[colors]` beide, `[contrast]` den hohen Kontrast. |
| `accent` | die Akzentfarbe. Der Style leitet ihre Abstufungen daraus ab. Sie hat Vorrang vor der App und dem System. |
| `radius` | abgerundete Ecken, die keine Pillen sind: `8` DIP oder `150%` |
| `spacing` | Innenabstand von Boxen und Lücken, in Prozent |
| `control_height` | Höhe von Schaltflächen, Textfeldern, Auswahlfeldern, Dropdown- und Split-Schaltflächen. Über 100 % Textgröße wächst sie mit. |
| `body.size`, `subtitle.weight`, ... | Größe, Zeilenhöhe und Stärke jedes Textstils |
| `family` | eine Schriftfamilie: eine Schriftdatei neben dem Theme, ein VFS-Pfad oder eine installierte Familie |
| `family.axes` | Achsenwerte einer variablen Familie, zum Beispiel `family.axes = wdth=87.5, opsz=12` |

Bei einer variablen Familie kommen die Schnitte für 400, 600 und 700 aus ihrer Achse `wght`. Das gilt auch für eine
Datei, die sonst ein künstliches Fett bekäme. Ohne eigenen Wert folgt `opsz` 11 pt. Die Achsen erklärt
[Kapitel 11](11-styles-and-fonts.md).

Ob die App hell, dunkel oder kontrastreich ist, entscheiden weiterhin die App und der Benutzer. Das Theme hat nur
Farben für jeden dieser Fälle.

## Ein Theme in der App bearbeiten

Geh vom aktiven Theme aus, ändere etwas und wende es sofort an:

```rust
use ui::theme::{Radius, Theme, THEME_DARK, THEME_LIGHT};

// ein Editor: vom aktiven Theme ausgehen, ein Token ändern, live anwenden, speichern
let mut th = ui.app_theme().cloned().unwrap_or_default();
th.name = String::from("Eigenes");
th.accent[THEME_LIGHT] = Some(0x6B4FBB);                 // der Style leitet die Akzentstufen ab
th.colors[THEME_DARK][(T_BG / 4) as usize] = Some(0xFF17_2029);
th.radius = Some(Radius::Dip(8));
th.spacing = 110;                                        // Prozent: Innenabstand und Lücken der Boxen
th.control_height = 36;                                  // DIP: Schaltflächen, Text- und Auswahlfelder
th.text[TS_BODY as usize].size_fx = Some(15 << 8);
ui.set_theme(&th)?;                                      // eine Schrift lädt nicht: Err, das Theme bleibt
th.save("config://themes/eigenes.theme");                // der Text einer Theme-Datei (to_ini)
ui.clear_theme();                                        // wieder das Aussehen des Styles
```

### Wenn ein Theme fehlerhaft ist

Ein Fehler nennt die Zeile und kommt in der Sprache der Oberfläche (`ThemeError { line, msg }`). Eine kaputte Datei
oder eine fehlende Schrift lässt das vorige Theme, wie es war. Ohne Theme sieht die App genau aus wie der Style, bis
auf das Pixel.

## Den Style zur Laufzeit wechseln

`build_rs.py` linkt jede Style-Crate `style_NAME`, die in den Quellen vorkommt. Mach sie der Oberfläche bekannt, dann
wechselst du über den Namen:

```rust
// mehrere Styles: build_rs.py linkt jedes style_NAME, das in den Quellen vorkommt
ui.styles_add(&[&style_winui::STYLE, &style_classic::STYLE, &style_kde::STYLE]);
let names = ui.style_names();                            // der eigene Style der App zuerst
ui.set_style("kde");                                     // Tokens, Schriften, Maße, Zeichenfunktionen
```

`set_style` tauscht Tokens, Schriften, Maße und den Code, der die Bedienelemente zeichnet. Auch die eingebetteten
Schriften (`FONT_REG` bis `FONT_ICON`) werden für den ganzen Prozess ersetzt. Schriften, die die App selbst geladen
hat, behalten ihre IDs.

> **Hinweis:** Manche Werte eines Styles sind fest, ein Theme kann sie nicht ändern. Beispiele sind die graue
> 3D-Fläche und die Kanten von `classic`, die aus seiner Palette und nicht aus Tokens kommen, die Schriften der
> Titelleiste und die Innenabstände eines Bedienelements.

## Themes in Testskripten verwenden

| Befehl | Was er tut |
|---|---|
| `theme file PATH` | wendet eine Theme-Datei an |
| `theme none` | entfernt das Theme |
| `style NAME` | wechselt den Style |
| `expect theme "NAME"` | dieses Theme ist aktiv. `expect theme none`: kein Theme. |
| `expect theme error "TEXT"` | die letzte Theme-Datei ergab diesen Fehler |
| `expect style NAME` | dieser Style ist aktiv |
| `expect token NAME #RRGGBB` | ein Token hat diese Farbe |
| `expect pixel X Y #RRGGBB` | ein Pixel hat diese Farbe |
| `expect same FILE.png` | dieselben Pixel wie ein früheres Bild |
| `expect TARGET rect * * * 36` | das Rechteck eines Bedienelements, hier nur seine Höhe |

Die Syntax der Skripte steht in [Kapitel 12](12-testing.md).

## Ausprobieren

`apps/themedemo` zeigt das alles auf der Seite „Darstellung“. Du wählst dort Style, hell, dunkel oder System, hohen
Kontrast und zwei Beispiel-Themes. Ein Editor ändert live Akzent, Hintergrund, Ecken, Abstände, Höhe der
Bedienelemente, Textgröße und eine Systemschrift. Er speichert nach `config://themes/eigenes.theme` und lädt eine
Theme-Datei über ihren Pfad. Eine Vorschau zeigt die gängigen Bedienelemente.

`build_rs.py` gibt die zusätzlichen Style-Crates auf jedem Zielsystem weiter. Die App wird unter Windows und Linux gebaut
und getestet.

| Test | Was er prüft |
|---|---|
| `tests/themes.uis` von `themedemo` | Tokens, Pixel und Rechtecke beider Themes in hell, dunkel und hohem Kontrast, zurück zu denselben Pixeln, alle vier gelinkten Styles mit und ohne Theme, kaputte Dateien, den Editor, Speichern und Laden |
| `tests/text150.uis` von `themedemo` | dieselbe App bei 150 % Textgröße |
| `apps/gallery/tests/themes.uis`, `themes150.uis` | die Beispiel-Themes und eine Schriftfamilie aus Dateien über der Galerie. Sie gelten in den Builds jedes Styles. |
| `uitest --only themes` | das Format, die Fehler mit ihren Zeilen, die Textform, `Ini::items` |
