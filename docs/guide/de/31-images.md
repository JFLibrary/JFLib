# 31. SVG-Bilder und der Bildbetrachter

SVG-Dateien enthalten Zeichnungen als Formen und bleiben deshalb in jeder Größe scharf. JFLib liest sie und zeigt sie als
Bilder oder Symbole. Der Bildbetrachter zeigt ein Foto oder ein SVG in einer Ansicht, die der Benutzer zoomen und
verschieben kann.

| Du möchtest | Lies |
|---|---|
| ein SVG in der Oberfläche zeigen | [Ein SVG zeigen](#ein-svg-zeigen) |
| ein SVG als Bitmap haben oder selbst zeichnen | [Aus einem SVG eine Bitmap machen](#aus-einem-svg-eine-bitmap-machen), [Selbst zeichnen](#selbst-zeichnen) |
| wissen, was von SVG geht | [Was ein SVG enthalten darf](#was-ein-svg-enthalten-darf) |
| den Benutzer ein Bild zoomen und verschieben lassen | [Der Bildbetrachter](#ein-bild-zeigen-das-der-benutzer-zoomen-kann) |

[`lib/img_svg`](../../../lib/img_svg/lib.rs) liest einen praktischen Teil von SVG 1.1 und SVG Tiny. Es zeichnet über den
Pfad-Rasterizer von `gfx` und braucht keine libc.

## Ein SVG zeigen

Lies und parse die Datei einmal. Das Ergebnis ist ein `Svg`, das sich nie ändert und das du beliebig oft zeichnen kannst:

```rust
// einmal: parsen (XML in UTF-8; gzip-Daten von .svgz werden entpackt); Err(img_core::ERR_*)
let Some(data) = plat::read_file("app://art/logo.svg") else { return };
let Ok(doc) = ui::Svg::parse(&data) else { return };
let doc = Rc::new(doc);
let (w, h) = doc.size();                     // eigene Größe in px: width / height, sonst die viewBox
```

Zeige es dann in jedem Frame:

```rust
ui.svg(ID_LOGO, &doc, 64, 0);                // 64 DIP breit, die Höhe aus dem Seitenverhältnis
```

Gezeichnet wird das Bild beim Rendern des Fensters, in der Größe, die es auf dem Bildschirm hat. `currentColor` in der
Datei ist die Textfarbe des Themes, Symbole folgen also Hell und Dunkel. Screenreader bekommen einen Eintrag `K_IMAGE` mit
dem `<title>` der Datei.

## Aus einem SVG eine Bitmap machen

So entsteht eine Bitmap beliebiger Größe, auch außerhalb der Oberfläche:

```rust
let sf = doc.rasterize(256, 256, &mut img_svg::Opts::default())?;
```

`Opts::default()` hat keine Schrift-Engine, in der Bitmap fehlt also der Text.

Die Laufzeit registriert SVG außerdem als Bildformat `IMGF_SVG`. `img_core::io::load`, `load_ex` und `decode_ex` liefern
`.svg`- und `.svgz`-Dateien deshalb als Bitmaps in der Größe, die die Datei selbst nennt.

## Selbst zeichnen

Im `Draw` eines Canvas hast du zwei Wege:

```rust
doc.render_rect(g.sf, x, y, w, h, Some(g.dc.clip), &mut opts);   // in ein Rechteck
doc.render(sf, &matrix, clip, &mut opts);                        // durch eine Matrix
```

| Methode | Zeichnet |
|---|---|
| `render_rect` | passt die viewBox in das Rechteck ein, wie es preserveAspectRatio der Datei sagt |
| `render` | zeichnet die eigene Größe durch eine beliebige Matrix, gezoomt oder gedreht |

`Opts { color, text }` hat zwei Felder:

| Feld | Bedeutung |
|---|---|
| `color` | die Farbe von `currentColor` |
| `text` | die Schrift-Engine für `<text>`. Ohne sie wird Text übersprungen. |

Um Text mit den Schriften der Oberfläche zu zeichnen, übergib `ui::SvgText { text: g.text, fonts: &fonts }`. Die Schriften
holst du mit `ui.svg_fonts()`, während der Frame entsteht, und behältst sie im `Draw`-Objekt. Ein SVG kann diese Schriften
nennen:

| Schrift in der Datei | Gezeichnet mit |
|---|---|
| eine Familie, die mit `ui.font_register` registriert ist | dieser Familie |
| `monospace` | der Schrift von `ui.mono_font_set` |
| alles andere | den Schriften des Styles |

Kursiver Text wird schräg gestellt.

## Was ein SVG enthalten darf

| Gebiet | Unterstützt |
|---|---|
| Struktur | `svg` (auch verschachtelt), `g`, `defs`, `use` mit `symbol`, `a`, `switch` (sein erstes Kind), Transformationen |
| Formen | `path` mit allen Befehlen und Bögen, `rect` mit rx und ry, `circle`, `ellipse`, `line`, `polyline`, `polygon` |
| Farben | Hex, `rgb()`, `hsl()`, die 148 Namen, `currentColor`, Deckkraft |
| Füllung und Kontur | fill-rule, Breite, Enden, Ecken, Miter-Limit, Strichmuster |
| Verläufe | linear und radial, mit Stops, Einheiten, Transformation, Spread, Brennpunkt und Vererbung über `href` |
| Gruppen und Clipping | `opacity` von Gruppen (als Ebenen), `clipPath` |
| Sichtbarkeit | `display`, `visibility` |
| Längen | px, pt, pc, mm, cm, in, em, ex, % |
| CSS | Stylesheets in `<style>`, das Attribut `style`, Präsentationsattribute, `inherit` |
| Selektoren | Typ, Klasse, Id und Attribut, mit Nachfahren- und Kind-Kombinatoren |
| Text | `text` und `tspan`, eine Zeile pro Stück: x, y, dx, dy, text-anchor, Schriftgröße, Stärke, Stil und Familie |
| Bilder | `image` mit `data:`-URIs der registrierten Rasterformate |

Diese Teile werden nicht unterstützt. Die Datei wird ohne sie gezeichnet:

* `pattern`, stattdessen gilt seine Ersatzfarbe
* `mask`, `marker`, `filter`
* Text auf Pfaden und Positionen für einzelne Glyphen
* externe Dateien
* CSS-Pseudoklassen und `@media`
* Animation und Skripte

### Kaputte und sehr große Dateien

Eine fehlerhafte Datei löst nie einen Panic aus. Der Leser verzeiht nicht geschlossene Tags und Attribute ohne
Anführungszeichen. Ein kaputter Pfad wird bis zum Fehler gezeichnet, und `svg.truncated()` sagt es dir.

| Grenze | Wert |
|---|---|
| Größe einer Datei, auch nach dem Entpacken | 32 MB |
| Elemente | 250 000 |
| Tiefe | 256 Ebenen |
| Entity-Verweise | werden einmal aufgelöst, können also nicht exponentiell wachsen |
| Zyklen aus `use` | werden abgeschnitten |
| CSS | ein Schrittbudget für Selektoren und 128 MB an Deklarationen, die die Kaskade kopiert. Darüber: `ERR_LIMIT`. |

Auch jedes Rendern hat Grenzen:

| Grenze pro Rendern | Wert |
|---|---|
| Besuche von Elementen | 1 000 000 |
| Verschachtelung | 64 Ebenen |
| Arbeit: gezeichnete Pixel, Ebenen und Masken, Pfadpunkte | 64 pro gezeichnetem Pixel, mindestens 2^26 |

## Ein Bild zeigen, das der Benutzer zoomen kann

`ui.image_view` zeigt eine Bitmap oder ein SVG, das der Benutzer zoomen und scrollen kann. Deine App behält einen
`ImageViewState`:

```rust
// Zustand: self.view = ImageViewState::default();      (am Anfang eingepasst)
let ev = ui.image_view(ID_VIEW, &mut self.view, ViewImage::Bitmap(&self.photo, self.photo_ver), 0);
// oder ViewImage::Svg(&self.doc): bei jedem Zoom neu gezeichnet, nur der sichtbare Teil
if ev & EV_ACT != 0 {
    self.status = format!("{} %", self.view.zoom_pct());   // Zoom oder Position geändert
}
if ui.button(ID_FIT, "Einpassen") & EV_ACT != 0 { self.view.set_fit(); }
if ui.button(ID_ONE, "100 %") & EV_ACT != 0 { self.view.set_actual(); }
```

### Die Ansicht lesen und ändern

| Feld oder Methode | Bedeutung |
|---|---|
| `zoom` | 1.0 ist 100 %: ein Pixel einer Bitmap auf einem Pixel des Bildschirms, ein SVG in seiner eigenen Größe in DIP |
| `cx`, `cy` | der Punkt des Bildes in der Mitte der Ansicht |
| `fit` | der Zoom folgt der Größe der Ansicht |
| `zoom_to([x, y, w, h])` | zeigt dieses Rechteck des Bildes |
| `zoom_by(f)` | multipliziert den Zoom |
| `label` | der Name für Screenreader. Der Standard ist der Titel des SVGs oder "Bild". |

Der Wert des Eintrags für Screenreader ist der Zoom in Prozent. Ein anderes Bild, also ein anderes `Rc`, beginnt wieder
eingepasst.

### Was der Benutzer tun kann

| Aktion | Wirkung |
|---|---|
| Mausrad | zoomt am Mauszeiger. Der Bildpunkt darunter bleibt stehen. |
| Umschalt + Mausrad | scrollt seitwärts |
| Ziehen mit der linken oder mittleren Taste | verschiebt das Bild |
| Strg + Ziehen | zoomt in ein Rechteck |
| Doppelklick | wechselt zwischen 100 % und eingepasst |
| Bildlaufleisten an den Rändern | verschieben die Ansicht |

| Taste | Wirkung |
|---|---|
| Pfeiltasten, Bild auf, Bild ab, Pos1, Ende | verschieben das Bild |
| +, - | zoomen in Stufen, von 1 % bis 6400 % |
| Strg+0 | passt das Bild in die Ansicht ein |
| Strg+1 | zeigt 100 % |

### Flags

| Flag | Wirkung |
|---|---|
| `IV_WHEEL_SCROLL` | das Mausrad scrollt, Strg + Mausrad zoomt. Für Ansichten in Seiten, die scrollen. |
| `IV_SMOOTH` | zeigt nie einzelne Pixel |
| `IV_NO_GRID` | kein Pixelgitter |
| `IV_NO_BARS` | keine Bildlaufleisten |
| `IV_NO_CHECKER` | kein Schachbrett hinter durchsichtigen Teilen |
| `IV_TEXT_COLOR` | `currentColor` eines SVGs folgt dem Theme |

### Wie Bitmaps gezeichnet werden

| Zoom | Verfahren |
|---|---|
| unter 50 % | Mip-Stufen, das sind kleinere Kopien aus einem Kasten von 2 x 2 |
| bis 400 % | bilinear |
| über 400 % | nächster Nachbar, damit du die Pixel siehst |
| ab 800 % | mit einem Pixelgitter |

Durchsichtige Teile liegen über einem Schachbrett, bei hohem Kontrast über einem einfarbigen Hintergrund.

## Tests

Die Test-App ist `apps/svgtest`:

| Test | Prüft |
|---|---|
| `--test unit` | 321 Prüfungen: Parser, Pfaddaten, Transformationen, Verläufe, Clipping, CSS, den Codec und fehlerhafte Dateien. Das Textlayout benutzt eine Schrift-Engine aus Kästen. |
| `gallery.uis` | jede Datei in `apps/svgtest/fixtures`, in Hell, Dunkel, hohem Kontrast und bei 200 % |
| `viewer.uis`, `viewer_modes.uis` | Zoomen und Verschieben per Skript |

Die Skripte der Galerie und des Betrachters laufen mit `--verify-dirty`.
