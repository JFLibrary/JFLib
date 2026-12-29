# 30. Live inspector

The inspector lets you look into a running app. Point at a widget, and it tells you what it is, which id it has and
where in the source it was built. In a development build you can also change the look of the app while it runs. You
do not have to change anything in the app for this.

| You want to | Read |
|---|---|
| open it | [Open the inspector](#open-the-inspector) |
| know what a widget is, or how to name it in a test | [Look at a widget](#look-at-a-widget) |
| find out why a frame is slow or paints too much | [Look at a frame](#look-at-a-frame) |
| try other colours, sizes, languages or styles | [Change the look of the running app](#change-the-look-of-the-running-app) |
| jump from a widget to its line of code | [Sources](#sources-where-the-app-called-a-widget) |
| see a change in the code at once | [Hot reload](#hot-reload-see-a-change-at-once) |
| use the inspector in a test script | [Script commands](#script-commands) |

Some parts only exist in a development build. `cargo` and `build_rs.py` make one unless you ask for `--release`. It
is compiled with `--cfg jfgui_dev`.

| Part | Development build | `--release` build |
|---|---|---|
| look at widgets and frames | yes | yes |
| change the look, operate widgets | yes | no, the inspector only reads |
| sources | yes | no |
| hot reload | yes, on Windows and Linux | no |

## Open the inspector

Start your app with `--inspect`:

```sh
target/debug/notes --inspect
```

A second window opens, the tool window "Inspector". Move the mouse over your app: the widget under the pointer gets an
orange outline. Press F12 to close the inspector and to open it again.

### All ways to open it

*Armed* means that the inspector is closed, but its hot keys work. By default it is not even armed.

| Way | Effect |
|---|---|
| `--inspect` | opens it at the start |
| `jfgui_INSPECT=1` | arms it |
| `jfgui_INSPECT=open` | opens it |
| `ui.inspect_enable(true)` | arms it. With `false` it closes, and the app gets its keys back. |
| `ui.inspect_show(true)` | opens it and arms it. With `false` it closes. |
| `ui.inspect_open()` | tells whether it is open |

### The hot keys

While the inspector is armed, **Ctrl+Shift+I** and **F12** open and close it. The app then does not get these keys.
You can choose others:

```rust
ui.inspect_keys(&[VK_F11 | MOD_CTRL << 16]);   // Ctrl+F11
ui.inspect_keys(&[]);                          // no hot keys
```

## Look at a widget

1. Point at the widget. The orange outline has a tag with the most important facts.
2. Press **Pick** ("Auswählen") in the tool window and click the widget. The click selects it and does not reach the
   app. Esc ends the pick without a choice.
3. The selected widget is outlined in blue. The tab **Widgets** shows its properties.
4. Press **Copy** ("Kopieren") to copy its script selector for a test.

### The tag at the pointer

| Part | Example |
|---|---|
| kind | `button` |
| id | `#100`. A hashed id appears in hex, with its name from `ui.id("...")` when the frame used it. |
| label | `"Save"` |
| size | in DIP, device-independent pixels |
| states | the state flags |

### The tab "Widgets"

The tab shows the tree of the current frame. It holds the records of every window of the app, inside the layout boxes
they were made in. Boxes without widgets are left out. Branches can be collapsed, and a selected row is highlighted in
the app.

Below the tree are the properties of the selected widget:

| Property | Meaning |
|---|---|
| kind | such as `button` |
| id | the number and the name |
| label | the text |
| rectangle | position and size, in DIP and in pixels |
| value | the value, the smallest and the largest |
| state | focused, checked and so on |
| layer | base, dialog, popup or tip |
| window | the window it is in |
| selector | how a script names it |

### The script selector

The selector is what you write as the target of a [script command](12-testing.md). The inspector takes
the first form that works:

| Form | When |
|---|---|
| `kind:"Label"` | this names the widget alone |
| `#id` | the label is not enough |
| `X,Y` | the widget has no id. This is its centre. |

**Copy** or Ctrl+C in the inspector copies it.

### Options of the overlay

| Option | In German | What it shows |
|---|---|---|
| **Outlines** | Umrisse | every layout box |
| **Tab order** | Tab-Reihenfolge | a number at every Tab stop, in the order in which Tab visits them |
| **Repaints** | Neu gezeichnet | the rectangles that each frame painted again, fading out |

> **Tip:** Switch on **Repaints** and use your app. A widget that repaints too much shows at once.

### A widget is missing in the tree

A widget appears when it records itself with `ui.sem`, as every widget of the library does. A widget of your own that
is made of `hit_rect` and drawing calls has to do this itself. Call it after `behave`:

```rust
ui.sem(K_BUTTON, ID_MINE, Some("Label"), 0);   // kind, id, label, value
```

The widget dump, scripts, screen readers and the inspector all use the same records. More about them in
[chapter 19](19-accessibility.md).

## Look at a frame

The tab **Frame** ("Bildaufbau") shows what the last frame cost:

| Value | Meaning |
|---|---|
| passes | how often the app's code ran for this frame |
| build | the time of `App::frame` |
| render | the time of drawing |
| repainted area | how much of the window was painted again |
| draw commands | their number, and the bytes of the command lists |
| widgets | their number |
| glyph cache | how full it is |

The tab **Colors** ("Farben") lists every colour of the theme with its name, the *token*.

## Change the look of the running app

Colours, sizes, font, style and language can be tried out while the app runs. This needs a development build. The app
has no function to call for it and no rules for its state. The code is in
[`ui/inspect_edit.rs`](../../lib/ui/inspect_edit.rs).

The inspector never writes the values of the app itself, such as those of a slider, a check box or a text box. It gives
[input instead](#operate-the-selected-widget).

### Change a colour

1. Open the tab **Colors** ("Farben") and select a token in the list.
2. Type a colour as `#RRGGBB` or `#AARRGGBB` into its box and press Enter. Or open the colour picker beside it.

The change applies to the mode in use: light, dark or high contrast. The row `T_ACCENT` sets the accent, from which the
style derives its other accent colours.

### Change sizes, font, style and language

The tab **Appearance** ("Darstellung") has the rest:

| Setting | Notes |
|---|---|
| style | the styles the app links, see [chapter 34](34-app-themes.md) |
| mode | light, dark or high contrast |
| accent | the accent colour |
| language | the columns of the app's catalogue, else German and English. The library's texts follow at once, and the inspector's too. |
| scale | the display scale of the main window. The window keeps its size in pixels, like a browser's zoom. |
| text scale | the size of all texts |
| corner radius, spacing, control height | the measures of the theme |
| font family | a font file or an installed family |
| text sizes | one for every text style |

### Undo and reset

Every changed value is marked. Its name has the accent colour, and the list says "changed" ("geändert").

| To | Do this |
|---|---|
| take back one value | press the reset button beside it |
| see all changes | read the list **Changes** ("Änderungen"), with the old and the new value |
| take back everything | **Reset all** ("Alles zurücksetzen") |
| undo, redo | the buttons in the bar, or Ctrl+Z and Ctrl+Y in the tool window |

One drag of a slider or in the colour picker is one step (`History` with `Snapshot` steps). The changes hold until the
app ends, also when you close the inspector.

### Keep the changes

| Button | What it does |
|---|---|
| **Save as theme** ("Als Theme speichern") | writes the app theme in use, with your changes, to a theme file |
| **Copy list** ("Liste kopieren") | copies a list with the title "What you changed" ("Das hast du geändert") |

The default for the theme file is `config://themes/inspector.theme`. A font file is written relative to the theme file.

The list holds the changed theme keys as lines of a theme file. The rest, that is style, mode, language and scales, is
written as lines of code in comments. So you can use the whole list as a theme file.

Layout and texts are changed in the code. [Hot reload](#hot-reload-see-a-change-at-once) helps with that.

### Operate the selected widget

**Operate** ("Bedienen") in the tab **Widgets**, below the properties, sends input to the selected widget as a script
does. The matching script line is shown.

| Action | What happens |
|---|---|
| click | a click on the widget |
| drag | a drag by dx and dy from its centre |
| value | sets a slider the way a screen reader does. The widget takes it as input. |
| type | types a text into a text box: a click, Ctrl+A, the text |
| command | runs a command of the app, like `cmd ID` |

## Sources: where the app called a widget

Select a widget, and the tab **Widgets** shows its **Source** ("Quelle") below the selector: the file and the line where
the app built it, for example `apps/gallery/sec_edit.rs:66`. It works for layout boxes too. This needs a development
build and no change in the app. The code is in [`ui/inspect_src.rs`](../../lib/ui/inspect_src.rs).

| Button | What it does |
|---|---|
| **Copy source** ("Quelle kopieren") | copies the file and the line |
| **Open in editor** ("Im Editor öffnen") | opens the file at this line |

### Which line you see

| Widget | Line shown |
|---|---|
| widget of the library | the call in your app |
| composite widget | the call in your app, not the inner one of the library. Examples: a number box with its text box, a combo box, the rows of a menu bar or list, the buttons of `dialog_buttons`. |
| widget you build from drawing calls and `ui.sem` | the `ui.sem` line |
| widget with no call of the app around it | the call in the library. Examples: the window's own controls, the inspector's window. |

### Choose the editor

The first editor that is set or found is used:

| Order | Where | How it is given |
|---|---|---|
| 1 | `jfgui_EDITOR` | a command line with placeholders |
| 2 | `VISUAL` | the name of a program |
| 3 | `EDITOR` | the name of a program |
| 4 | CLion, if it is installed | found by itself |
| 5 | VS Code, if it is installed | found by itself |

**`jfgui_EDITOR`** may contain these placeholders:

| Placeholder | Meaning |
|---|---|
| `{file}` | the file. Without it the file is appended at the end. |
| `{line}` | the line |
| `{col}` | the column |

Words with blanks go into `"..."` or `'...'`. Two examples of a value:

```text
code -g {file}:{line}
"C:\Program Files\...\clion64.exe" --line {line} {file}
```

**`VISUAL` and `EDITOR`** hold only a program. JFLib knows how these editors take the line:

| Editor | Arguments |
|---|---|
| `code`, `codium` | `-g FILE:LINE` |
| JetBrains IDEs | `--line N FILE` |
| `vi`, `vim`, `nano`, `emacs`, `gedit` | `+N FILE` |
| `kate` | `-l N FILE` |
| `subl` | `FILE:LINE` |
| `notepad++` | `-nN FILE` |

**Where CLion and VS Code are looked for:**

| Editor | Windows | Linux |
|---|---|---|
| CLion | `clion64.exe` in PATH, the Toolbox's `%LOCALAPPDATA%\Programs\CLion`, `%ProgramFiles%\JetBrains\CLion *` | `clion` or `clion.sh` in PATH, the Toolbox's script, the snap |
| VS Code | `code.cmd` in PATH with the `Code.exe` beside its `bin`, the install folders | `code` in PATH |

On macOS both are looked for in PATH and in `/Applications`, CLion also as the Toolbox's script.

The editor starts on its own (`plat::process::launch`). It has no pipes to the app and stays open when the app ends or
hot reload restarts it.

### Where the file is looked for

The editor gets an absolute path. The first folder that is known counts:

1. the folder in `jfgui_SRC`,
2. the folder that holds the program's `build` folder,
3. the working folder.

### The app may need a permission

Starting the editor means that the app starts a program. So the app's manifest `PERMISSIONS` decides, as for
`Command::spawn`:

| Manifest | What happens |
|---|---|
| no `PERMISSIONS` | the editor starts |
| a `process` rule that names the editor | the editor starts |
| an `ask process` line | the app asks. Open the source again after the answer. |
| none of these rules | refused. The inspector names the program below the source: "Die App darf … nicht starten (PERMISSIONS: process)". You can still copy the source. |

To open sources from an app with a manifest, you have two choices:

* Set `jfgui_EDITOR` to a program name and add this name to the manifest: `process code` or `ask process code`.
* Add the path that the refusal names.

The refusal is deliberate. The inspector runs in the app's process with the app's rights. An exception for development
builds would be an exception in every development run of every app.

## Hot reload: see a change at once

With hot reload you save a file, and the running app comes back with the change in it. It is at the same place as
before: the same page, the same texts, the same selection. The widgets stay compiled Rust, and your state needs no
special structure.

In the folder of your own app:

```sh
cargo jflib watch                       # Ctrl+C ends watch and the app
cargo jflib watch -p notes -- --size 800x600
```

1. `watch` builds the app and starts it.
2. You change something in the code and save.
3. `watch` builds again. This is an incremental development build.
4. The app ends, starts again and replays what you did so far.

### Start it

```syntax
cargo jflib watch [-p PKG] [-- ARGS]
python build_rs.py watch NAME [--target win|linux] [-- ARGS]
```

The first line is for an app of your own, the second for an app of the JFLib repository.

| Argument | Meaning |
|---|---|
| `-p PKG` | the package, when the project has several |
| `NAME` | the app in `apps/` |
| `--target` | `win` or `linux`. `cargo jflib watch` always builds for the machine it runs on, as `cargo run` does. |
| `ARGS` | arguments for the app, at every start |

| Command | What it watches |
|---|---|
| `cargo jflib watch` | every file of the project's own packages |
| `build_rs.py watch` | the app's sources, its assets and build files, and the sources of every library and style crate it links |

There is no hot reload for `--release` builds.

### When the build fails

The old version keeps running. The error appears in the console and at the top of the inspector, which opens for it
("Bau fehlgeschlagen", build failed).

### What comes back

The app's state is not saved. Instead the app records your input and replays it after the restart, so the new code
builds the state from the same input.

| What | How |
|---|---|
| state of the app | the replay |
| position and size of the window | `window.ini` in the session folder, through `jfgui_STATE` |
| tool windows | open again when the replay opens them |
| style and text scale | `carry.ini` |
| the inspector: open or not, tab, options, selection | `carry.ini`. The selection is kept by its script selector. |

Apart from the state, all this is also kept when the app has to start afresh.

### When the app starts afresh

Sometimes the recorded input does not fit the new code. Then the app starts without the replay.

| Reason | What happens |
|---|---|
| an event reaches another widget | The replay stops. `watch` puts the recording aside and starts the app again. |
| input that cannot be repeated | The recording is marked, and the next start is fresh. |
| you closed the app yourself | It starts afresh after the next change. |
| you start `watch` again | A new session begins. |

**An event reaches another widget** when your change moved widgets. This can be a press, a wheel turn, a release, a key
or a text. The start reports for example `diverged: a press reached #40 instead of #20` and ends with exit code 3.

**Input that cannot be repeated** is:

* a drop or a drag of another program,
* the system's file dialog,
* a drag out of the app,
* a clipboard content over 1 MiB.

### What a replay does not know

Such parts of the state may differ after a restart:

* files that the app read or wrote,
* the network,
* the timing of background tasks,
* actions of an AI agent,
* the real clock.

### How it works inside

A development build of `ui` (`lib/ui/hotreload.rs`) that was started with `jfgui_HOTRELOAD=DIR` records:

* every event that reaches the app, with its time: pointer, wheel, keys, text, texts of the input method, the close
  button of a window. These are the fields that `--log-events` prints.
* the size and dpi of the main window,
* whether the app has the keyboard (`UIC_ACTIVE`),
* what the app read from the clipboard.

The next start replays the recording before its first wait. The clock goes from record to record. Timers fire at their
deadlines, and animations jump. Each batch of events goes through the normal event handling.

Every event has to reach the same widget id as when it was recorded. For a pointer event this is the widget under the
pointer or the pressed one, for a key the focused one. The replay leaves the system's clipboard, file dialogs, sounds,
URLs and drags to other programs alone.

Without `jfgui_HOTRELOAD` the hooks test one flag, and nothing is recorded or read. In `--release` builds, in the
browser and on Android the flag is a constant false, and the hooks fold away.

### The session folder

The session is in `target/jflib-watch/NAME`, in the JFLib repository in `build/<target>/hot/NAME/`.

| File | Content |
|---|---|
| `events.log` | the recorded input |
| `carry.ini` | style, text scale, inspector |
| `window.ini` | position and size of the windows |
| `replay.txt` | the report of the start |
| `build.txt` | the error of the last build |
| `ctl` | the request of `watch` that the app should end |

The program runs as a copy with the name `NAME.hot[.exe]`, in the repository `build/<target>/NAME.hot[.exe]`. So the
next build can write the real file.

When `watch` asks the app to end, it ends as with `--auto-close` and writes its placement, the recording and the carried
state. An app that does not end within 5 s is killed.

## Script commands

A [test script](12-testing.md) can use the inspector too, without a window. All commands start with
`inspect`, and `TARGET` names a widget by its label or id. A position does not work here.

```uis
# from apps/gallery/tests/inspect.uis
inspect snap                         # remember how the main window looks
inspect arm
key f12                              # the hot key opens it
inspect expect open
move "Standard"
inspect expect hover button:"Standard"
inspect pick
click "Standard"                     # selects; the app does not see the click
inspect expect selected button:"Standard"
inspect expect selector "button:\"Standard\""
click button:"Kopieren"
inspect expect copied "button:\"Standard\""
key f12                              # closed again
inspect expect same                  # renders byte for byte as at the snap
inspect expect idle                  # and did no work since it closed
```

The inspector's own window has the id 2147422208. With it you can use the window commands, for example
`expect window 2147422208 open` or `shot F window 2147422208`.

### Open, select and copy

```syntax
inspect on|off|toggle|arm|disarm
inspect pick
inspect select TARGET|none
inspect tab widgets|frame|colors|look
inspect option outlines|order|dirty on|off
inspect copy
inspect snap
```

| Command | What it does |
|---|---|
| `on` | opens the inspector |
| `off` | closes it |
| `toggle` | opens or closes it |
| `arm` | switches its hot keys on |
| `disarm` | closes it and switches its hot keys off |
| `pick` | the next click into the app selects a widget |
| `select` | selects this widget, or none |
| `tab` | shows a tab: Widgets, Frame, Colors or Appearance (`look`, development builds) |
| `option` | switches the outlines, the Tab order or the repainted rectangles (`dirty`) |
| `copy` | copies the selector, like the button **Copy** |
| `snap` | remembers the picture of the main window for `inspect expect same` |

### Check the inspector

Each of these checks follows `inspect expect`:

| Check | It holds when |
|---|---|
| `open`, `closed` | the inspector is open or closed |
| `pick on`, `pick off` | it waits for a click into the app, or not |
| `flash on`, `flash off` | repainted rectangles are shown right now, or not |
| `selected TARGET`, `selected none` | this widget is selected, or none |
| `hover TARGET`, `hover none` | this widget is under the pointer, or none |
| `selector "TEXT"` | this is the selector of the selected widget |
| `copied "TEXT"` | the clipboard holds this text |
| `idle` | the inspector did no work since it closed, or since the last check of this kind |
| `same` | the main window looks byte for byte as at `inspect snap` |
| `excluded` | the tree holds no record of the inspector's own window |

### Change the look by script

These commands need a development build and an open inspector.

```syntax
inspect set KEY VALUE
inspect reset [KEY]
inspect undo|redo
inspect save PATH
inspect list
```

| Command | What it does |
|---|---|
| `set` | changes one value |
| `reset` | takes back this value, or all without `KEY` |
| `undo`, `redo` | one step back or forward |
| `save` | writes the app theme in use to a theme file |
| `list` | copies the list "Das hast du geändert" to the clipboard |

| `KEY` | `VALUE` | Example |
|---|---|---|
| `token NAME` | `#RRGGBB` or `#AARRGGBB`, a colour of the mode in use | `inspect set token bg #E0F0E0` |
| `accent` | `#RRGGBB` | `inspect set accent #6B4FBB` |
| `radius` | DIP, percent with `%`, or `none` for the style's own | `inspect set radius 8`, `inspect set radius 150%` |
| `spacing` | percent | `inspect set spacing 110` |
| `height` | the control height in DIP | `inspect set height 36` |
| `size STYLE` | the size of a text style in DIP, 4 to 200 | `inspect set size body 15` |
| `font` | a font file, an installed family, or `none` | `inspect set font none` |
| `mode` | `light`, `dark` or `contrast` | `inspect set mode dark` |
| `style` | a style the app links | `inspect set style kde` |
| `lang` | a language code | `inspect set lang en` |
| `scale` | the display scale of the main window in percent | `inspect set scale 150` |
| `textscale` | the text scale in percent, 50 to 300 | `inspect set textscale 130` |

The text styles are `caption`, `body`, `body_strong`, `subtitle`, `title`, `title_large` and `display`.

### Operate the selected widget by script

```syntax
inspect do click
inspect do drag DX DY
inspect do value N
inspect do type "TEXT"
inspect do cmd ID [ARG]
```

| Command | What it does |
|---|---|
| `click` | clicks the selected widget |
| `drag` | drags from its centre by DX and DY, in DIP |
| `value` | sets the value of a slider |
| `type` | types the text into a text box |
| `cmd` | runs a command of the app. This one needs no selected widget. |

### Check the changes

Each of these checks follows `inspect expect`:

| Check | It holds when |
|---|---|
| `changes N` | N values are changed |
| `value KEY "TEXT"` | the value is shown exactly like this in the tool window |
| `list "TEXT"` | the list of changes contains this text |
| `undo on`, `undo off` | there is a step to undo, or not |
| `redo on`, `redo off` | there is a step to redo, or not |
| `message "TEXT"`, `message none` | the last message contains this text, or there is none |

```uis
# from apps/gallery/tests/inspect_edit.uis
inspect on
inspect set token bg #E0F0E0           # the colours in use (light)
expect token bg #E0F0E0
inspect set radius 8                   # DIP, or 150%
inspect expect changes 2
inspect expect value radius "8 DIP"
inspect undo                           # the radius again as before
inspect save build/insp/edit.theme     # the app theme with the changes
inspect list                           # "Das hast du geändert" to the clipboard
inspect reset                          # every change back
inspect select #140
inspect do value 75                    # a slider's value; also click, drag DX DY, type "s", cmd ID
```

### Sources in a script

A script never starts the user's own editor. It only takes one that the script itself has set. Development builds only.

```syntax
inspect editor "COMMAND"
inspect editor none
inspect open [dry]
```

| Command | What it does |
|---|---|
| `editor "COMMAND"` | the editor of this run. Sets `jfgui_EDITOR`. |
| `editor none` | no editor |
| `open` | opens the source of the selected widget, like **Open in editor** |
| `open dry` | builds the command line and checks the permission, but starts nothing |

Each of these checks follows `inspect expect`:

| Check | It holds when |
|---|---|
| `source "PREFIX"`, `source none` | the source of the selected widget starts with this text, or it has none |
| `sources "PREFIX"` | the source of every record in the app's windows starts with this text |
| `opened "TEXT"`, `opened none` | the command line of the last opening contains this text, or nothing was opened. The check takes it, so the next one starts at nothing. |
| `note "TEXT"`, `note none` | the note below the source contains this text, or there is none |

`sources` finds widget calls of the library that were not marked: they show a line of `lib/ui`, and the check fails.

```uis
# from apps/gallery/tests/inspect_source.uis
inspect on
inspect select #702                           # a number box: the app's number_box call
inspect expect source "apps/gallery/sec_edit.rs:"
click button:"Quelle kopieren"                # "apps/gallery/sec_edit.rs:71" to the clipboard
inspect editor "stub-editor --line {line} {file}"
inspect open dry                              # built and checked, nothing started
inspect expect opened "stub-editor --line "
inspect editor "whoami"                       # a real start of a harmless program
inspect open
```

## Details

### What the inspector costs

Closed, it costs nothing. The runtime tests one flag, and nothing is recorded or drawn. The frames are byte for byte
those of an app without it, which `inspect expect same` and `idle` check. It is a part of `ui` (`lib/ui/inspect.rs`).

### The overlay and your app

The overlay appears in every window of the app. It is drawn into the framebuffer after the app's commands and outside
their lists. So the app's dirty regions, the parts it paints again, stay its own. `--verify-dirty` checks the overlay
too.

### The tool window

* It never takes the keyboard by itself. F6 and Ctrl+F6 reach it like any tool window.
* Its Esc, its close button and things dropped on it never reach the app.
* It never appears in the tree, the overlay or the pick.
* It takes one of the eight window slots (`WIN_MAX`).
* It keeps the look of the style. An app theme and a text scale that you edit do not reach it, so it stays usable. Style,
  mode and language do.

### How a change of the look is applied

| Change | Goes through |
|---|---|
| colours, accent, measures, font, text sizes | the app theme: `ui.set_theme` over the app's own theme or none |
| mode | `theme_set`, `set_contrast` |
| style | `set_style` |
| language | `i18n::set_language_code` |
| text scale | `set_text_scale` |

### How the source is recorded

Every public call of the library that builds a widget or a container is marked with
`#[cfg_attr(jfgui_dev, track_caller)]`. Examples are `ui.button`, `ui.textbox`, `ui.list_item`, `ui.box_begin` and
`ui.sem`.

The first statement of such a call opens a scope. While the inspector is open, the scope notes the calling line from
`core::panic::Location::caller()`. A call from inside the library keeps the app's call around it.

Closed, every scope tests one flag and nothing is stored. A `--release` build has no `#[track_caller]` and empty scopes
(`ui/inspect_src_off.rs`), so its code is the same as without the feature.

The path is the one that rustc got. `build_rs.py` makes it relative to the repository (`--remap-path-prefix`).

## Tests of the library itself

| Test | What it checks |
|---|---|
| `apps/gallery/tests/inspect.uis` | the inspector: hot keys, overlay, tree, pick, selector |
| `apps/gallery/tests/inspect_edit.uis` | changing the look, operating widgets |
| `apps/gallery/tests/inspect_edit_rtl.uis` | the same in mirrored windows at 150 % |
| `apps/themedemo/tests/inspect_edit.uis` | the linked styles, changes over an app theme |
| `apps/gallery/tests/inspect_source.uis` | sources: widget kinds, composite widgets, a menu, a dialog, a tool window, copying, the editor's command line, a missing and a real program. Closed, it stores nothing. |
| `apps/audiotest/tests/inspect_perm.uis` | a manifest without `process`: the editor is refused |
| `apps/plattest/tests/launch.uis` | `plat::process::launch`: the words arrive as given |
| `tools/tests/test_hotreload.py` | hot reload |

```sh
python tools/tests/test_hotreload.py [--quick] [--target win|linux]
```

The test suite runs only the first part of this test, the watcher with a stand-in program. The rest builds a temporary
app, records, replays, diverges and fails without a window, on Windows and Linux. The window loop runs on a Windows
desktop of its own, never on the user's screen.
