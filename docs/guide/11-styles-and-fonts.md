# 11. Styles, theme, fonts

A style decides how all widgets look. You choose it when you build the app. On top of it lie the theme, that is
light or dark and the accent colour, and the fonts. This chapter shows how to choose them, how to draw in matching
colours, and how your app follows the user's system.

| You want to | Read |
|---|---|
| give the app another look | [Choose a style](#choose-a-style) |
| draw something of your own in matching colours | [Use the colours of the theme](#use-the-colours-of-the-theme) |
| select a font or an icon | [Use the fonts of the style](#use-the-fonts-of-the-style) |
| follow the user's settings | [Follow the system's settings](#follow-the-systems-settings) |
| support high contrast, large text and less motion | [Respect contrast, text size and motion](#respect-contrast-text-size-and-motion) |
| let the user pick a font | [Use the system's fonts](#use-the-systems-fonts) |
| use weight, width and other axes of a font | [Use variable fonts](#use-variable-fonts) |
| hyphenate long words | [Hyphenate text](#hyphenate-text) |

## Choose a style

The look comes from one style crate, linked at build time. Only the linked style is in the executable.

| Style | Look |
|---|---|
| `winui` | Windows 11, the default |
| `classic` | Windows 2000 |
| `macos` | macOS |
| `kde` | KDE Plasma Breeze |
| `netlab` | flat, compact, sober |

| Where | How to choose |
|---|---|
| an app of your own | the environment variable `JFLIB_STYLE` at build time. `jflib::style` is then this style, `winui` without the variable. See [chapter 2](02-skeleton.md). |
| packages in several styles | `cargo jflib package --styles` |
| an app in the JFLib repository | the file `apps/NAME/STYLE`. `build_rs.py ... --style S` overrides it. |

[STYLES.md](../STYLES.md) has the model and shows how to write a style.

> **Tip:** You only want other colours, corners, spacing, control heights or type? You need no style crate for that,
> but an app theme. Several styles in one app, switched at run time, are possible too. Both are in
> [chapter 34](34-app-themes.md).

## Use the colours of the theme

When you draw something yourself, take its colours from the theme. A named theme colour is called a token.
`ui.color` returns the colour of a token:

```rust
let text = ui.color(T_TEXT);
let accent = ui.color(T_ACCENT);
```

The tokens are in `ui::consts`, for example `T_TEXT`, `T_ACCENT`, `T_CTRL` and `T_BG`. With them your drawing fits
every style, light and dark.

### Switch between light and dark

| Function | What it does |
|---|---|
| `ui.theme_set(0)` | light |
| `ui.theme_set(1)` | dark |
| `ui.theme_set(2)` | as the system says |
| `ui.theme_dark()` | tells whether the dark theme is active |
| `ui.accent_set(rgb)` | sets the accent colour |

On the command line `--theme light`, `--theme dark` and `--accent RRGGBB` do the same.

### The window frame on Windows

The windows ask DWM, which draws the desktop of Windows, for a frame as dark as the theme (`plat::set_frame_dark`).
That covers a system caption and the border of Windows 11. The colour of the border stays the system's. If the user
chose an accent colour for title bars and borders, that one wins. Before Windows 10 1809 DWM has no dark frames, so
they stay as they are.

## Use the fonts of the style

| Font | Use |
|---|---|
| `FONT_REG`, `FONT_SEMI`, `FONT_BOLD` | regular, semibold and bold text |
| `FONT_ICON` | icons |

Icons are `IC_*` code points from `ui::keys`. The icon font of every style maps them.

`ui.ts_font(TS_*)` selects a text style in the text engine `ui.text`. Use it to measure text:

```rust
ui.ts_font(TS_BODY);
let w = ui.text.width("Beispieltext");
```

## Follow the system's settings

In a real window the UI follows the user's system. It does so at the start and again when something changes. The app
then gets the command `UIC_SETTINGS`. `plat::sys_settings()` returns the settings.

| Setting | Note |
|---|---|
| light or dark | with `theme_set(2)` |
| accent colour | unless the `AppDesc` or `--accent` sets one |
| high contrast | see [Respect contrast, text size and motion](#respect-contrast-text-size-and-motion) |
| "reduce motion" | `ui.anim_off()` |
| text scale | |
| double-click time, caret blink time | |
| lines and characters of a wheel notch | `ui.wheel_lines()`, `ui.wheel_chars()` |
| font smoothing | `ui.font_prefs()` gives smoothing, hinting and subpixel order |

### Override settings with variables

The `jfgui_*` variables win everywhere. A run without a window looks at nothing else, so pictures stay the same on
every machine.

| Variable | Sets |
|---|---|
| `jfgui_THEME`, `jfgui_ACCENT` | light or dark, accent colour |
| `jfgui_CONTRAST`, `jfgui_REDUCE_MOTION`, `jfgui_TEXT_SCALE` | contrast, motion, text scale |
| `jfgui_DOUBLE_CLICK_MS`, `jfgui_CARET_BLINK_MS` | times in milliseconds |
| `jfgui_WHEEL_LINES` | a number or `page` |
| `jfgui_WHEEL_CHARS` | a number |
| `jfgui_FONT_AA`, `jfgui_FONT_HINTING`, `jfgui_FONT_RGBA` | smoothing, hinting, subpixel order |
| `jfgui_BUTTON_LAYOUT`, `jfgui_TITLEBAR_*_CLICK` | buttons of the title bar, what clicks on it do |

### Where the settings come from

| System | Source |
|---|---|
| Windows | registry and system calls |
| Linux | the settings portal, then files (see below) |
| Browser | its media queries, `web/system.js` |
| Android | the configuration of the device, `android/GallerySystem.java` |

A wheel notch scrolls 3 lines, unless Windows (`SPI_GETWHEELSCROLLLINES`, `SPI_GETWHEELSCROLLCHARS`) or KDE
(`[KDE] WheelScrollLines` in `kdeglobals`) says otherwise.

**Linux.** Without the portal, or for what it does not say, these files come next. Changes are followed live, with
inotify on `$XDG_CONFIG_HOME` and the GTK folders. `jfgui_CONFIG_SETTINGS=0` skips the files.

| Order | File | What is read |
|---|---|---|
| 1 | `~/.config/gtk-4.0/settings.ini` | `gtk-application-prefer-dark-theme`, or a `gtk-theme-name` that ends in `-dark` or `:dark` |
| 2 | `gtk-3.0/settings.ini` | the same |
| 3 | `~/.config/kdeglobals` | dark: the luminance of `[Colors:Window] BackgroundNormal`, else a `[General] ColorScheme` that names "Dark" |
| 3 | `~/.config/kdeglobals` | accent: `[General] AccentColor`, on KDE or without any portal |

**Browser.** The default font size is the text scale. The other settings are media queries:

| Media query | Setting |
|---|---|
| `prefers-color-scheme` | light or dark |
| `prefers-contrast`, `forced-colors` | high contrast, with the system colours of the forced scheme |
| `prefers-reduced-motion` | reduce motion |

**Android.** The app's manifest must name `uiMode|fontScale` in `configChanges`.

| Source | Setting |
|---|---|
| night mode, font scale | light or dark, text scale |
| `ANIMATOR_DURATION_SCALE` 0 | reduce motion |
| high-contrast text, contrast level | high contrast |
| dynamic colours, API 31 and later | accent colour |

## Respect contrast, text size and motion

| Task | Call | Command line |
|---|---|---|
| high contrast on, off or as the system | `ui.set_contrast(Some(true))`, `Some(false)`, `None` | `--contrast high` |
| ask for high contrast | `ui.high_contrast()` | |
| scale text and line heights | `ui.set_text_scale(percent)` | `--text-scale` |
| less motion on, off or as the system | `ui.set_reduced_motion(Some(true))`, `Some(false)`, `None` | `--anim` |

Controls keep their sizes when the text is scaled.

### Draw for high contrast

In high contrast every token comes from the scheme's colours. On Windows these are the system's, elsewhere white on
black or black on white. Fills are opaque, borders have the text colour, accents the highlight colour. Your own
widgets follow when you draw them with tokens such as `T_TEXT`, `T_CTRL_STROKE` and `T_ACCENT` instead of fixed
colours.

### Check your own colours

For charts and canvases with colours of their own, `ui::contrast_ratio(a, b)` gives the WCAG 2 contrast of two
colours. `luminance` is the relative luminance.

| What | Contrast needed |
|---|---|
| text | 4.5 |
| graphical objects | 3 |

A self-test can check a palette against `style::STYLE.tokens(dark)`. JFNetworker's `uitest.rs` does that.

## Use the system's fonts

A `FontSel` describes a font: family, weight, italic, size in points, and the axes of a variable font. The user
picks one with `ui.font_picker`, and `ui.font_load` turns it into a font id:

```rust
if ui.font_picker(ui::wid("font"), &mut self.font) & EV_ACT != 0 { self.redraw = true; }
if let Some(f) = ui.font_load(&self.font) {
    ui.text_in_font(f, self.font.size, "Beispieltext");
}
```

| Function | What it does |
|---|---|
| `FontSel::new` | a font without axis values |
| `ui.font_picker(id, &mut sel)` | a compact drop-down of families with a search, and a box for the size |
| `ui.font_dialog(id, &open, &mut sel)` | the full dialog: search, families, styles, sizes, axes, preview. OK writes `sel`. |
| `ui.font_load(&sel)` | finds the font and returns its id |
| `ui.font_resolved(&sel)` | names the family that was found |
| `ui.text_in_font(id, pt, s)` | draws a line in it |

### How a family is found

`font_load` resolves names like fontconfig. Besides installed families it knows:

| Kind | Names |
|---|---|
| generic families | `sans-serif`, `serif`, `monospace`, `cursive`, `system-ui`, `emoji`, `math` |
| substitutes | Arial ↔ Liberation Sans, Helvetica → Arial |
| the language's fonts | those of the UI language |

The rules come from `/etc/fonts` on Linux, elsewhere from built-in tables (`text::fontconf::FontConf`). For tests,
`jfgui_FONTDIRS` and `jfgui_FONTCONF` replace the system's folders and rules.

### Missing characters

When a font lacks a character, such as an emoji or a Chinese character, it is drawn with another font. This is the
order:

1. The app's own chain, set with `ui.text.set_fallback_fonts(&[id, ...])`.
2. The families in `jfgui_FALLBACK_FONTS="Family;Family"`.
3. The fonts of the UI language. So Han characters take the forms of ja, zh-Hans or zh-Hant.
4. The system's list.

| System | Fonts in the list |
|---|---|
| Windows | Segoe UI Symbol, Segoe UI Emoji, YaHei, ... |
| Linux | DejaVu, Noto, WenQuanYi, ... |
| Android | the families of `/system/etc/fonts.xml` in its order: Roboto, the Noto fonts of the scripts, Noto Sans CJK, Noto Color Emoji |

The font folders are scanned once, and the result is kept in `cache://fontdb.fdb`. On Android these are
`/system/fonts` and `/product/fonts`.

`ui.text.set_system_fallback(on)` switches the system fonts on or off. In a window they are on. In runs without a
window they are off, so that pictures match on every machine. Text the app's fonts lack then shows the font's `?`
for each character, CJK in a style with Latin fonts for example. To turn them on or off from outside:

| Where | How |
|---|---|
| environment | `jfgui_FONT_FALLBACK=1` on, `jfgui_FONT_FALLBACK=0` off |
| test script | `system env jfgui_FONT_FALLBACK 1`, on from this line |

## Use variable fonts

A variable font is one file with adjustable axes. A `FontSel` with such a family works like any other. Weight,
italic and size set their axes by themselves. Name others with `set_axis`:

```rust
let mut sel = FontSel::new("Bahnschrift", 12.0);
sel.weight = 600;                      // wght 600, no synthetic bold
sel.set_axis(*b"wdth", 80.0);          // condensed
if let Some(f) = ui.font_load(&sel) {
    ui.text_in_font(f, sel.size, "Variabel");
}
```

| Axis | Meaning | Set by |
|---|---|---|
| `wght` | weight | the weight |
| `ital` | italic | italic. Without this axis it takes the most slanted `slnt`. |
| `slnt` | slant | italic, or `set_axis` |
| `opsz` | optical size | the size in points |
| `wdth` | width | `set_axis`, for example `sel.set_axis(*b"wdth", 75.0)` |

A font can have axes of its own as well. Values you name are in `sel.axes`, and they win. `sel.axis(tag)` reads one.

In the font dialog the named instances of a variable family are its styles. Every axis that is not hidden gets a
slider and a number box, with the range and name from the font. `opsz` has "Automatisch", which follows the size. The
drop-down picker shows only family and size.

> **Note:** Call `font_load` in every frame instead of keeping its id. It keeps the instances of the 64 most recent
> variable choices and unloads older ones.

### Variable fonts in the text engine

For a font that your app brings along, use the text engine directly:

```rust
// a font of the app's own
let id = ui.text.load_mem(include_bytes!("../assets/MyFont-VF.ttf"), 0) as u32;
let heavy = ui.text.vary(id, &[(*b"wght", 800.0), (*b"opsz", 24.0)]);
```

| Function of `ui.text` | What it does |
|---|---|
| `var_axes(id)` | the axes: tag, min, default, max, hidden, name |
| `var_instances(id)` | the named instances |
| `vary(id, &[(tag, value)])` | makes an instance with a font id of its own |
| `vary_named(id, i)` | the same for a named instance |
| `var_values(id)` | the values in user units |
| `var_coords(id)` | the values normalized to F2Dot14, as HarfBuzz reports them |

An instance has its own entries in the glyph cache, its own metrics (MVAR) and is shaped at its coordinates. The same
values give the same id, the default values the font itself. Synthetic styles carry over. Unloading the font unloads
its instances. For an installed font, `FontDb::variations(face)` gives the axes and instances.

### What is supported

| Varies | From |
|---|---|
| TrueType outlines | gvar |
| CFF2 outlines | `blend` in the charstrings, for example Noto Sans CJK VF and Noto Serif CJK VF, which Fedora installs |
| advances | HVAR, else the phantom points of TrueType fonts |
| kerning | GPOS variation deltas |
| mapping of the axes | avar |
| metrics | MVAR |

Coordinates, outlines and advances match HarfBuzz. Not supported are VVAR and avar 2 beyond its segment maps.

CFF2 fonts load like other fonts, as `.otf` and as collections (`.ttc`, `.otc`) whose faces share one CFF2 table.
`FontDb` (flag `FDFF_CFF2`) and the fallback find them. Their outlines are not hinted, like those of CFF fonts.

## Hyphenate text

A long word that does not fit can break at a hyphenation point. Add `TX_HYPHENATE` to a wrapped text or
`TB_HYPHENATE` to a text box with several lines:

```rust
ui.next_size(240, 0);
ui.text(TS_BODY | TX_WRAP | TX_HYPHENATE, "Donaudampfschifffahrtsgesellschaft");
ui.textbox(ID_NOTE, None, &mut self.note, 4096 | TB_MULTI | TB_WRAP | TB_HYPHENATE);
```

The word breaks at the last point that fits, and a hyphen is drawn there. In a text box this happens only on screen;
the text stays as typed.

| Flag | Needs |
|---|---|
| `TX_HYPHENATE` | `TX_WRAP` |
| `TB_HYPHENATE` | `TB_MULTI \| TB_WRAP` |

Soft hyphens (U+00AD) work in every wrapped text, also without these flags. They are invisible inside a line and show
a hyphen where the line breaks. A word with soft hyphens is not hyphenated in any other way.

### Choose the language

| Function | Language |
|---|---|
| (none) | the language of the UI, `font_language()` |
| `ui.hyph_language(tag)` | another one for all text |
| `ui.next_hyph_language(tag)` | another one for the next wrapped text or box only |

### Where the patterns come from

Dictionaries are found like Hunspell files (`spell::find_hyphen`). The places are:

* the dictionary extensions of LibreOffice
* `/usr/share/hyphen` and the other data folders
* DICPATH
* `config://hyphen` and `app://hyphen`

> **Note:** Runs without a window look only in `app://`.

You can also bring patterns of your own:

```rust
// patterns of your own (else the dictionary of the language is looked for in the sources)
if let Some(h) = spell::Hyphenator::from_tex(include_str!("../assets/hyph-la.tex")) {
    ui.hyph_set("la", h); // h.hyphenated(word, "-") shows its breaks
}
```

A `spell::Hyphenator` works with Liang's algorithm on two formats:

| Format | What it understands |
|---|---|
| libhyphen's `hyph_xx_YY.dic` | every character set of the first line, `NOHYPHEN`, two levels with `NEXTLEVEL`, and the minimum lengths below. Results are those of libhyphen. |
| TeX | `\patterns{}` and `\hyphenation{}` |

The minimum lengths in a dictionary are `LEFTHYPHENMIN`, `RIGHTHYPHENMIN`, `COMPOUNDLEFTHYPHENMIN` and
`COMPOUNDRIGHTHYPHENMIN`.

## Details

### Subpixel smoothing

Subpixel smoothing makes text sharper by using the red, green and blue parts of each pixel, like ClearType. In a
window the UI applies the order the system names: ClearType's orientation, or `rgba` of the portal or fontconfig. If
the user switched font smoothing off, glyphs are black and white.

Runs without a window stay greyscale. `jfgui_FONT_RGBA=rgb` (or `bgr`, `vrgb`, `vbgr`) forces it there.

`ui.text.set_subpixel` sets the order yourself:

| Constant | Order of the subpixels |
|---|---|
| `text::SUBPIXEL_RGB`, `SUBPIXEL_BGR` | side by side |
| `SUBPIXEL_VRGB`, `SUBPIXEL_VBGR` | one above the other |
| `SUBPIXEL_NONE` | off, greyscale |

> **Warning:** Do you draw text into an XRGB surface that is scaled or saved later? Switch subpixel smoothing off
> around that: `set_subpixel(SUBPIXEL_NONE)`, then back to the value `subpixel()` had.

It is used only where it is safe, on the opaque framebuffer of the window (`FMT_XRGB`). These stay greyscale:

* layers and images (`FMT_PARGB`, `FMT_A8`)
* colour glyphs (COLR, CBDT) and the icon font
* glyphs too large for the glyph cache
* black-and-white text

How it works: glyphs are rasterized at three times the resolution across the subpixels. FreeType's 5-tap LCD filter
keeps colour fringes small. Each colour channel is blended with its own coverage in linear light, with gamma 1.6. The
coverage is adjusted by the luminance of the text colour, so black and white text keep the weight of greyscale
text. The alpha of the text colour scales the coverage.

Mirrored windows for right-to-left languages keep the physical order, because their commands are mirrored and not
their pixels.

### Input methods

With an input method the user composes characters of CJK and other scripts. The text box gets the text being composed
as `E_PREEDIT` and the finished text as `E_IME_COMMIT`. It reports its caret, so the window with the candidates
follows it.

| System | Input method |
|---|---|
| Windows | IMM |
| Wayland | text-input-v3 |
| X11 | IBus and the IBus frontend of fcitx5, through the session bus portal `org.freedesktop.portal.IBus` |

`jfgui_IME=0` turns IBus off. Without an input method keys are not delayed.
