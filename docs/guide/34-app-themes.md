# 34. App themes and the style at run time

You want your app to have its own colours, corners, spacing and fonts, but not write a whole style? Use an app
theme. It lies over the active style, comes from a small file or from code, and takes effect on the next frame. An
app can also link several styles and switch between them while it runs.

[STYLES.md](../STYLES.md) describes the whole format and how the styles read it. The code is in
[`ui/theme_app.rs`](../../lib/ui/theme_app.rs).

## Give the app its own look

Write a theme file and put it into the app's assets:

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

Then load it. The path can also be a file of the user in `config://`:

```rust
// a theme file of the app (apps/NAME/assets/themes/...) or of the user (config://)
match ui.load_theme("app://themes/ocean.theme") {
    Ok(()) => {}
    Err(e) => self.error = e.to_string(),   // "Zeile 5: „#12345“ ist keine Farbe (#RRGGBB oder #AARRGGBB)"
}
```

To try a theme without changing the app, start it with `--theme-file PATH`. It is applied after `App::init`.

### What a theme file can set

| Key | What it changes |
|---|---|
| any `T_*` colour token, written `bg`, `text`, ... | the colour. `[light]` and `[dark]` set one of them, `[colors]` both, `[contrast]` high contrast. |
| `accent` | the accent colour. The style derives its shades from it. It wins over the app's and the system's. |
| `radius` | rounded corners that are not pills: `8` DIP or `150%` |
| `spacing` | padding of boxes and gaps, in percent |
| `control_height` | height of buttons, text boxes, combo boxes, drop-down and split buttons. It grows with a text scale above 100 %. |
| `body.size`, `subtitle.weight`, ... | size, line height and weight of each text style |
| `family` | a font family: a font file next to the theme, a VFS path, or an installed family |
| `family.axes` | axis values of a variable family, for example `family.axes = wdth=87.5, opsz=12` |

With a variable family, the faces for 400, 600 and 700 come from its `wght` axis. This also holds for a file, which
otherwise would get a synthetic bold. Without a value of its own, `opsz` follows 11 pt. The
axes are explained in [chapter 11](11-styles-and-fonts.md).

Whether the app is light, dark or in high contrast stays the choice of the app and the user. The theme only has
colours for each.

## Edit a theme in the app

Start from the active theme, change something, and apply it live:

```rust
use ui::theme::{Radius, Theme, THEME_DARK, THEME_LIGHT};

// an editor: start from the active theme, change a token, apply it live, save it
let mut th = ui.app_theme().cloned().unwrap_or_default();
th.name = String::from("Eigenes");
th.accent[THEME_LIGHT] = Some(0x6B4FBB);                 // the style derives its accent ramp
th.colors[THEME_DARK][(T_BG / 4) as usize] = Some(0xFF17_2029);
th.radius = Some(Radius::Dip(8));
th.spacing = 110;                                        // percent: box padding and gaps
th.control_height = 36;                                  // DIP: buttons, text / combo boxes
th.text[TS_BODY as usize].size_fx = Some(15 << 8);
ui.set_theme(&th)?;                                      // a font that cannot be loaded: Err, theme stays
th.save("config://themes/eigenes.theme");                // the text of a theme file (to_ini)
ui.clear_theme();                                        // the style's own look again
```

### When a theme is wrong

An error names the line and comes in the language of the UI (`ThemeError { line, msg }`). A broken file or a missing
font leaves the previous theme as it was. Without a theme, the app looks exactly like the style, to the pixel.

## Switch the style at run time

`build_rs.py` links every style crate `style_NAME` that the sources name. Tell the UI about them, then switch by
name:

```rust
// several styles: build_rs.py links every style_NAME the sources name
ui.styles_add(&[&style_winui::STYLE, &style_classic::STYLE, &style_kde::STYLE]);
let names = ui.style_names();                            // the app's own style first
ui.set_style("kde");                                     // tokens, fonts, metrics, painters
```

`set_style` replaces tokens, fonts, metrics and the code that paints the widgets. It also replaces the embedded fonts
(`FONT_REG` to `FONT_ICON`) for the whole process. Fonts the app loaded itself keep their ids.

> **Note:** Some values of a style are fixed, and a theme cannot change them. Examples are the grey 3D face and the
> bevels of `classic`, which come from its palette and not from tokens, title bar fonts, and paddings inside a widget.

## Use themes in test scripts

| Command | What it does |
|---|---|
| `theme file PATH` | applies a theme file |
| `theme none` | removes the theme |
| `style NAME` | switches the style |
| `expect theme "NAME"` | this theme is active. `expect theme none`: no theme. |
| `expect theme error "TEXT"` | the last theme file gave this error |
| `expect style NAME` | this style is active |
| `expect token NAME #RRGGBB` | a token has this colour |
| `expect pixel X Y #RRGGBB` | a pixel has this colour |
| `expect same FILE.png` | the same pixels as an earlier shot |
| `expect TARGET rect * * * 36` | the rectangle of a widget, here only its height |

The syntax of scripts is in [chapter 12](12-testing.md).

## Try it out

`apps/themedemo` shows all of this on its page "Darstellung". You choose the style, light, dark or system, high
contrast and two sample themes. An editor changes accent, background, corners, spacing, control height, text size
and a system font live. It saves to `config://themes/eigenes.theme` and loads a theme file by its path. A preview
shows the common widgets.

`build_rs.py` passes the extra style crates on every target. The app is built and tested on Windows and Linux.

| Test | What it checks |
|---|---|
| `tests/themes.uis` of `themedemo` | tokens, pixels and rectangles of both themes in light, dark and high contrast, back to the same pixels, all four linked styles with and without a theme, broken files, the editor, save and load |
| `tests/text150.uis` of `themedemo` | the same app at 150 % text |
| `apps/gallery/tests/themes.uis`, `themes150.uis` | the sample themes and a font family from files over the gallery. They hold in the builds of every style. |
| `uitest --only themes` | the format, the errors with their lines, the text form, `Ini::items` |
