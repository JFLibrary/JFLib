# 12. Testing: always verify

Every JFLib app can test itself. Give it a script, and it runs without opening a window, clicks through
its own interface, checks the result and reports success or failure as its exit code. The same script
gives the same result on every machine, because it runs on a virtual clock.

New here? Read the first two sections, then look up commands as you need them.

| You want to | Read |
|---|---|
| write and run a first test | [Your first test script](#your-first-test-script) |
| run all tests of a project | [Running the tests](#running-the-tests) |
| know every option an app understands | [Command line options](#command-line-options), [Environment variables](#environment-variables) |
| address a widget in a script | [Script basics](#script-basics) |
| look up one command | [Script command index](#script-command-index) |
| test real windows, Linux or Android | [Real windows and other systems](#real-windows-and-other-systems) |
| find drawing errors or slow frames | [Drawing errors and speed](#drawing-errors-and-speed) |

> **Warning:** Never start an app from a test or a tool without `--shot`, `--script` or `--auto-close`.
> A plain start opens a real window on the user's desktop.

## Your first test script

A test script is a text file with one command per line. Its name ends in `.uis`, and it lies in the
folder `tests/` of your project. This one comes with the app template. The app shows a button that
counts clicks and a button that resets the counter:

```uis
# tests/smoke.uis
click "Klick mich"
click "Klick mich"
expect text:"Klicks: 2" exists

click "Zurücksetzen"
expect text:"Klicks: 0" exists

shot build/template.png
```

Line by line:

1. `click "Klick mich"` finds the button with this label and clicks it, just as a user would.
2. `expect text:"Klicks: 2" exists` checks that a text "Klicks: 2" is now on the screen.
3. `shot build/template.png` saves a picture of the window, so that you can look at the result.

Run it with your project's test command, or start the program yourself:

```sh
cargo jflib test                               # every tests/*.uis of the project
target/debug/notes --script tests/smoke.uis    # one script
```

`shot` creates no folders. `cargo jflib test` makes them for you. Before you start a script yourself, create the folder
`build`.

A check that does not hold prints one line and the script goes on, so one run shows every problem:

```text
FAIL line 4: expect text:"Klicks: 2" exists -> no such widget
```

The exit code tells the result:

| Exit code | Meaning |
|---|---|
| `0` | every `expect` was met |
| `1` | at least one command or check failed |
| `2` | the script could not be read, or a line is not a valid command |

## Running the tests

**In an app of your own**, `cargo jflib test` builds the app and runs every script in `tests/`:

```sh
cargo jflib test                                             # build it, run every tests/*.uis
cargo jflib test --release                                   # the release build
cargo jflib test --features engine --dir tests/engine        # with a feature, scripts of another folder
cargo jflib test --no-default-features                       # without the default features (a mock build, say)
```

`--features` takes the same forms as Cargo: `a,b`, `"a b"`, or the option several times. `--dir` is
relative to the package's folder. The scripts always run in the package's folder, so a path such as
`shot build/x.png` means the same file every time.

**In the JFLib repository**, `build_rs.py` does it for all apps and both targets:

```sh
python build_rs.py test NAME        # one app: build it, run its tests/*.uis
python build_rs.py test --quick     # lint, build every app (both targets), run every script
python build_rs.py test             # the same, plus parity with the assembly reference
```

### Settings at the top of a script

A script can say how it wants to be run. These lines start with `#!` and belong into the first five
lines of the file:

| Line | Meaning |
|---|---|
| `#!args --open file.png` | gives the app more arguments. Must be the first line. When you start the script by hand, pass them yourself. |
| `#!timeout 1800` | the script may take this many seconds. The default is 600. A script that takes longer counts as failed; the others still run. |
| `#!only windows linux` | runs the script on these systems only. Elsewhere it is skipped and counted as skipped. |
| `#!lock desktop` | the script opens real windows (`gpu on`, a swapchain). Only one such script runs at a time per target. |
| `#!lock audio` | the script uses the real sound output. Only one runs at a time on both targets together, because WSLg plays into Windows' mix. |
| `#!independent` | this one script shares nothing with the app's others and may run beside them |
| `#!serial WHY` | runs the script alone after all others. For tests that fail when the machine is busy, such as a time limit in milliseconds. |

`build_rs.py test` reads all of them, `cargo jflib test` reads `#!args` and `#!only`.

### Scripts that run side by side

`build_rs.py test` runs several scripts at once, for Windows and Linux together. By default it uses half
of the logical CPUs.

| Option | Meaning |
|---|---|
| `--test-jobs N` | N scripts at a time. `jfgui_TEST_JOBS=N` does the same. |
| `--test-jobs 1` | one after the other, in the old order |

The scripts of *one* app keep their order and never overlap, not even across the two targets, because
they share the folder `build/`. A file `apps/NAME/tests/jobs.txt` changes this for all scripts of an app:

| Line in `jobs.txt` | Meaning |
|---|---|
| `lock desktop`, `serial WHY` | the same as the `#!` line, for every script of the app |
| `independent` | the scripts share nothing and may run beside each other. The same script still runs on one target after the other, because of its pictures. |
| `independent targets` | the scripts write no files at all, so the two targets may overlap as well |

> **Note:** A new script that opens a real window or plays sound needs its lock.

The checks after the scripts (`gendoc`, `test_devkit`, `pkg_check`, `i18n_check`, `site`) run beside them.
Each job starts its Linux programs through one WSL process of its own (`linux_task.py serve`).

At the end you get the times of the build, the scripts and the checks, and the slowest scripts and apps.
Two files keep the details:

* `build/test-report.json` holds every result with its start and end, so you see which scripts ran
  together, and the end of a failed script's output.
* `build/test-times.json` holds how long each script took. The next run starts the longest ones first.

## Command line options

Every JFLib app understands these options without any code of yours.

**Run without a window**

| Option | Meaning |
|---|---|
| `--shot FILE.png` | draws the app once, saves the picture and ends. Needs no window system. |
| `--script FILE.uis` | runs a test script and ends with its exit code |
| `--dump` | with `--shot`: also prints the widget tree as JSON lines, see [The widget tree](#the-widget-tree) |

**Set the scene**

| Option | Meaning |
|---|---|
| `--size WxH` | size of the window in DIP, for example `--size 800x600` |
| `--scale PERCENT` | display scale, for example `--scale 150` |
| `--theme light`, `--theme dark` | light or dark, whatever the system says |
| `--theme-file PATH` | an app theme from a file, see [chapter 34](34-app-themes.md) |
| `--accent RRGGBB` | the accent colour |
| `--contrast high`, `--contrast normal` | high contrast on or off |
| `--text-scale PERCENT` | the user's text size, 50 to 300 |
| `--rtl`, `--ltr` | right-to-left or left-to-right layout |
| `--anim off` | no animations |

**Find problems**

| Option | Meaning |
|---|---|
| `--verify-dirty` | compares every partial redraw with a full one and reports pixels that were missed |
| `--log-events` | prints every input event |
| `--inspect` | opens the live inspector, see [chapter 30](30-inspector.md) |
| `--auto-close MS` | closes a real window after MS milliseconds |
| `--threads N` | the number of worker threads |
| `--simd sse2` | does not use the AVX2 code paths |

An example that shows an app in dark at 150 %:

```sh
target/debug/notes --shot build/dark.png --theme dark --scale 150 --size 900x600
```

## Environment variables

These variables change how an app runs. A run with `--shot` or `--script` ignores the settings of your
system and looks only at the variables, so pictures come out the same everywhere.

### Appearance and platform

| Variable | Meaning |
|---|---|
| `jfgui_THEME` | `dark` or `light` instead of the system's setting |
| `jfgui_SCALE=N` | Linux: pretends a display scale of N, a whole number from 1 to 4 |
| `jfgui_BACKEND` | Linux: `x11` or `wayland` |
| `jfgui_CSD=1` | the library draws the title bar itself |
| `jfgui_FILEDLG=builtin` | JFLib's own file dialog instead of the system's |

### Debugging

| Variable | Meaning |
|---|---|
| `jfgui_DEBUG=1` | prints a trace of layout and drawing |
| `jfgui_INSPECT=1` | the inspector's hot keys Ctrl+Shift+I and F12 work |
| `jfgui_EDITOR`, `jfgui_SRC` | the inspector's editor command and source folder. Development builds only, see [chapter 30](30-inspector.md). |
| `jfgui_HOTRELOAD=DIR` | the session folder of hot reload. `build_rs.py watch` sets it, development builds only. |

`jfgui_RENDER_PAR` controls whether drawing is spread over several threads:

| Value | Meaning |
|---|---|
| `0` | every render on one thread |
| `1` | every render in bands of rows on several threads, whatever its size |
| `2` | every render both ways. Prints a `UIWARN` when a byte differs. Run your scripts with it after a change to the renderer or to a `Draw`. |

### Output through the graphics card

On Windows, Linux and Android a window shows its frames through the GPU by default. These variables
change that. [GPU.md](../GPU.md), "Ausgabe der UI", explains the background.

| Variable | Meaning |
|---|---|
| `jfgui_GPU=0` | uses nothing of the GPU anywhere |
| `jfgui_GPU_VERIFY=1` | reads every presented image back and compares it |
| `jfgui_GPU_TRACE=1` | prints the stages |
| `jfgui_GPU_LAYERS=0` | keeps one texture per window |
| `jfgui_GPU_IMAGES=0` | keeps images on the CPU |
| `jfgui_GPU_IMAGE_MB=n` | how much memory image textures may take |

### Real windows in tests

| Variable | Meaning |
|---|---|
| `jfgui_TEST_NOACTIVATE=1` | a test's window appears without taking the keyboard and without the fade-in of the Windows desktop (DWM). `build_rs.py test` sets it. |
| `jfgui_TEST_MONITOR=N` | a test's real windows open on another monitor. On Windows N means `\\.\DISPLAYN`, elsewhere it is the monitor's name. In code: `plat::screen::test_monitor` and `test_place`. |
| `jfgui_SUITE_MONITOR=N` | the same for the programs of `build_rs.py test` only, like its option `--test-monitor N` |

## Script basics

A script has one command per line. Empty lines and lines that start with `#` are ignored. A comment needs a line of its
own: after a command, `#` is read as part of the command. A line can be up
to 16 KiB long. All positions and sizes are in DIP, so a script works at every display scale.

### How to read the syntax

Each command in the following sections has a line with its syntax, for example:

```syntax
click TARGET [BUTTON] [MODIFIER...]
```

| Notation | Meaning |
|---|---|
| `click` | small letters: write it exactly like this |
| `TARGET` | capital letters: put your own value here |
| `[...]` | square brackets: may be left out |
| `A\|B` | one of the two |
| `MODIFIER...` | may appear several times |

The modifiers are always `shift`, `ctrl` and `alt`. They are held down while the command runs.

### Targets: which widget is meant

Most commands need a widget to work on. There are four ways to name one:

| Target | Example | When to use it |
|---|---|---|
| label | `"Save"` | the normal case: the text on the widget |
| kind and label | `button:"OK"` | when a button and another widget have the same text |
| id | `#123` | for widgets without a label |
| position | `120,80` | the last resort: a point in the window |

The kinds you need most:

| Group | Kinds |
|---|---|
| Controls | `button`, `checkbox`, `radio`, `switch`, `slider`, `textbox`, `combo`, `link` |
| Lists and menus | `list`, `listitem`, `menu`, `menuitem`, `tab`, `table`, `row`, `tree`, `treeitem` |
| Content | `text`, `heading`, `image`, `canvas`, `dialog` |

[The widget tree](#the-widget-tree) shows the kind of every widget.

A label has to match completely, and it has to lead to exactly one widget. When there are several matches,
these rules decide:

1. The topmost window wins over windows behind it.
2. A control wins over plain text with the same label.
3. The topmost layer wins, so an ambiguous label means the dialog or popup, not what it covers.

If the target is still not clear, the command fails with `ambiguous selector`.

A label is the *whole* text of a widget. A paragraph that wraps over several lines, for example on a web
page, is one widget, and its target is the entire paragraph (see `apps/viewtest/tests/longtext.uis`).

### The widget tree

You do not have to guess labels and ids. Let the app print its widget tree with `--dump`, or with the
command `dump` in the middle of a script. Every widget is one line of JSON:

```text
{"l":0,"d":1,"id":120,"k":"button","t":"Save","r":[16,48,96,32],"s":["focused"],"v":0,"max":0}
```

| Field | Meaning |
|---|---|
| `k`, `t` | kind and label, exactly as a target needs them: `button:"Save"` |
| `id` | the id for `#120` |
| `r` | position and size in DIP: x, y, width, height |
| `s` | states: `hover`, `pressed`, `focused`, `checked`, `disabled`, `selected`, `open` |
| `v`, `max` | value and largest value, of a slider for example |
| `l`, `d` | layer (popups and dialogs lie above) and depth in the tree |
| `w` | id of the window, when it is not the main window |

A label is printed up to 64 KiB. The rectangle of a popup can be negative or lie outside the window, because
popups may leave their window ([chapter 6](06-commands-and-menus.md)).

> **Tip:** Prefer labels and ids over positions. A script with positions breaks with the next change of the
> layout.

### Lines for some systems only

`only` runs a command on the named systems, and `!` in front of a name excludes that system:

```uis
only windows: key ctrl+q
only linux macos: expect "Preferences" exists
only !macos: expect "Beenden" exists
```

The names are `windows`, `linux`, `macos`, `ios`, `android` and `wasm32`, separated by blanks or commas. The
app itself decides where it runs, so this works in every way of starting a script. An unknown name, or
a line without a command, ends the script with exit code 2. Example: `apps/viewtest/tests/onlyos.uis`.

To skip a whole script, use the line [`#!only`](#settings-at-the-top-of-a-script).

## Script command index

Every command of the script language, by task. The code behind it is `lib/ui/auto.rs`.

| Task | Commands | Section |
|---|---|---|
| Use the mouse or a pen | `click`, `rclick`, `dblclick`, `move`, `down`, `up`, `drag`, `wheel`, `pointer`, `motion` | [Mouse and pen](#commands-mouse-and-pen) |
| Use a finger | `tap`, `longpress`, `swipe`, `flick`, `pinch`, `pan2`, `finger` | [Touch](#commands-touch) |
| Press keys, enter text | `key`, `type`, `focus`, `cmd`, `keys`, `keydown`, `keyup`, `commit`, `preedit` | [Keyboard and text](#commands-keyboard-and-text) |
| Let time pass | `wait`, `wait busy`, `wait real`, `sync` | [Waiting](#commands-waiting) |
| Check the result | `expect`, `expect_warn`, `expect_nowarn` | [Checks](#commands-checks) |
| Work with windows, size and theme | `window`, `size`, `scale`, `theme`, `style`, `close`, `movewin`, `resizewin`, `activate`, `screen` | [Windows, size and theme](#commands-windows-size-and-theme) |
| Save or print something | `shot`, `dump`, `print`, `bench`, `quit` | [Output](#commands-output) |
| Drag and drop | `drop`, `dragover`, `dragleave`, `dragout` | [Drag and drop](#commands-drag-and-drop) |
| Clipboard | `clip` | [Clipboard](#commands-clipboard) |
| Play the system, sensors, game pads | `system`, `sensor`, `location`, `pad` | [System and devices](#commands-system-and-devices) |
| Test the output of the graphics card | `gpu` | [GPU output](#commands-gpu-output) |
| Use the inspector | `inspect` | [Inspector](#commands-inspector) |
| Act like a screen reader | `a11y` | [Chapter 19](19-accessibility.md) |
| Answer permission questions | `perm` | [PERMISSIONS.md](../PERMISSIONS.md) |
| Play an AI agent | `agent` | [AGENT_WEB.md](../AGENT_WEB.md) |

## Commands: mouse and pen

### `click`: press a widget

```syntax
click TARGET [BUTTON] [MODIFIER...]
```

Moves the pointer to the middle of the target, then presses and releases the button.

| Argument | Meaning | Default |
|---|---|---|
| `TARGET` | the widget or position | required |
| `BUTTON` | `l` left, `r` right, `m` middle | `l` |
| `MODIFIER` | `shift`, `ctrl`, `alt`, held during the click | none |

```uis
# the normal case
click "Save"

# right button
click #120 r

# Ctrl + click, adds to the selection
click listitem:"Report" ctrl
```

`BUTTON` can also be the whole word: `left`, `right` or `middle`, in upper or lower case. A modifier is always in lower
case, and two modifiers are two words: `ctrl shift`, not `ctrl+shift`.

Any other word after the target makes the command fail with `unknown click option`, and nothing is clicked. `rclick`,
`dblclick`, `move`, `down`, `up`, `drag` and `wheel` do the same and name themselves in the message, for example
`unknown down option`.

### `rclick` and `dblclick`: right click and double click

```syntax
rclick TARGET
dblclick TARGET [MODIFIER...]
```

`rclick` is the short form for the right button and opens a context menu, for example. `dblclick` clicks
twice with the left button, 50 ms apart.

```uis
rclick listitem:"Report"
click menuitem:"Delete"
dblclick listitem:"Report"
```

### `move`, `down` and `up`: single steps of the mouse

```syntax
move TARGET
down [TARGET] [BUTTON]
up [TARGET] [BUTTON]
```

| Command | What it does |
|---|---|
| `move` | moves the pointer without a button, for hover effects and tooltips |
| `down` | presses the button, which stays down, at the target or where the pointer is now |
| `up` | releases the button, at the target or where the pointer is now |

`BUTTON` is `l`, `r` or `m` as for `click`, or the whole word `left`, `right` or `middle`. It can stand alone: `down r`
presses the right button where the pointer is now.

```uis
move "Save"
expect "Save" hover

down slider:"Volume"
move 300,80
up
```

While a button is down, the pointer stays with the window of the press, as on the desktop. `move` and `up` over another
window therefore reach the first one, and nothing in the other window reacts until the button is up.

### `drag`: drag with the button held

```syntax
drag FROM TO [STEPS] [hold MS] [MODIFIER...] [right|middle] [pen P0 P1|eraser P0 P1]
```

Presses at `FROM`, moves to `TO` in small steps and releases there.

| Argument | Meaning | Default |
|---|---|---|
| `FROM`, `TO` | start and end, each a target | required |
| `STEPS` | the number of moves in between, each one takes 16 ms | `8` |
| `hold MS` | keeps still for MS milliseconds before the first move. A dock tab needs this. | `0` |
| `MODIFIER` | `shift`, `ctrl`, `alt`, held the whole time | none |
| `right`, `middle` | another mouse button | left button |
| `pen P0 P1` | draws with a pen. The pressure goes from P0 to P1 percent. | mouse |
| `eraser P0 P1` | the same with the eraser end of the pen | mouse |

```uis
# reorder a list
drag listitem:"A" listitem:"C"

# 20 steps with Shift held
drag 40,40 300,200 20 shift

# rest 300 ms, then move
drag tab:"Log" 600,400 hold 300

# a pen stroke that gets stronger
drag 50,50 250,50 pen 20 90
```

### `wheel`: scroll

```syntax
wheel TARGET DY [DX] [fine|pixels] [MODIFIER...]
```

| Argument | Meaning | Default |
|---|---|---|
| `TARGET` | where the pointer is | required |
| `DY` | how far to turn. 120 is one notch, a negative value scrolls down. | required |
| `DX` | sideways, right is positive | `0` |
| `fine` | a device with finer steps than one notch, such as a precision touchpad on Windows (`plat::WHEEL_FINE`) | off |
| `pixels` | `DY` and `DX` are DIP, for a device that scrolls by pixels, such as a trackpad (`plat::WHEEL_PIXELS`) | off |
| `MODIFIER` | held during the wheel event, for example `ctrl` to zoom | none |

```uis
# one notch down
wheel list:"Files" -120

# three notches down
wheel list:"Files" -360

# Ctrl + wheel: zoom in
wheel canvas:"Page" 120 ctrl

# a trackpad, 30 DIP
wheel "Bereiche" -30 pixels
```

### `pointer`: switch to a pen or a finger

```syntax
pointer mouse
pointer pen [P [TX TY]]
pointer eraser [P [TX TY]]
pointer touch
```

Decides what kind of pointer the following mouse commands are.

| Argument | Meaning |
|---|---|
| `mouse` | an ordinary mouse, as at the start |
| `pen`, `eraser` | a pen or its eraser end |
| `touch` | a finger, see [chapter 37](37-touch.md) |
| `P` | pressure in percent |
| `TX TY` | tilt of the pen |

```uis
pointer pen 60

# a dot with 60 % pressure
click 100,100
pointer mouse
```

### `motion`: raw mouse movement

```syntax
motion DX DY
```

Reports a raw movement while the app holds the pointer lock (`ui.pointer_lock`, `ui.pointer_motion`), as a
game does for its camera. A script plays the lock as well. Without the lock nothing happens. See
[chapter 39](39-games.md).

## Commands: touch

A finger behaves differently from a mouse: it has no hover, it scrolls by swiping, and it can fling a list.
[Chapter 37](37-touch.md) describes what the widgets do with it.

### `tap` and `longpress`

```syntax
tap TARGET
longpress TARGET [MS]
```

`tap` puts a finger down and lifts it at once. `longpress` rests for `MS` milliseconds in between, 600 when
you leave it out.

```uis
tap "Save"

# opens the context menu
longpress listitem:"Report"
```

### `swipe` and `flick`: scroll and fling

```syntax
swipe FROM TO [MS] [hold]
flick TARGET DX DY [MS]
```

Both move a finger at an even speed, with a sample every 8 ms, and lift it at the end. The list keeps the
speed and rolls on. A `wait` afterwards lets it roll out.

| Argument | Meaning | Default |
|---|---|---|
| `FROM`, `TO` | start and end of `swipe` | required |
| `TARGET`, `DX DY` | start of `flick` and how far it goes, in DIP | required |
| `MS` | duration in milliseconds | `300` for `swipe`, `60` for `flick` |
| `hold` | the finger rests 100 ms before it lifts, so nothing rolls on | off |

```uis
# scroll up by 300 DIP, the list rolls on
swipe 200,400 200,100
wait 1000

# the same, but stop exactly there
swipe 200,400 200,100 hold

# a quick flick upwards
flick list:"Files" 0 -200
```

### `pinch` and `pan2`: two fingers

```syntax
pinch TARGET D0 D1 [MS]
pan2 TARGET DX DY [MS]
```

| Argument | Meaning | Default |
|---|---|---|
| `D0`, `D1` | distance of the two fingers at the start and at the end, in DIP | required |
| `DX DY` | how far both fingers move. They are 80 DIP apart. | required |
| `MS` | duration in milliseconds | `300` |

```uis
# spread the fingers: zoom in
pinch canvas:"Map" 80 240

# move the map with two fingers
pan2 canvas:"Map" 100 0
```

### `finger`: single steps of a finger

```syntax
finger [N] down TARGET [age MS]
finger [N] move TARGET [age MS]
finger [N] up [age MS]
finger [N] cancel
```

The finger stays down across other commands. `N` is its number, `0` when you leave it out. Use a second
number for a second finger. `cancel` means that the system took the finger away, for a gesture of its own.
`age` says that the app gets the step late: it happened `MS` milliseconds ago. From 8191 on it means "that long ago or
longer", because a platform can tell no more. See also [`wait busy`](#wait-busy-let-the-app-be-busy).

```uis
finger down slider:"Volume"
finger move 300,80
expect slider:"Volume" pressed
finger up

# a tap that waited for a second is still a tap
finger down button:"Save" age 1000
finger up age 940
```

## Commands: keyboard and text

### `key`: press keys

```syntax
key CHORD...
```

Presses and releases one key or key combination after the other.

```uis
key ctrl+s

# three keys, one after the other
key tab tab enter
key ctrl+shift+f3
```

The keys you can use:

| Group | Names |
|---|---|
| Letters and digits | `a` to `z`, `0` to `9` |
| Modifiers in front | `ctrl+`, `shift+`, `alt+` |
| Editing | `enter`, `esc`, `tab`, `space`, `backspace`, `delete`, `insert` |
| Moving | `left`, `right`, `up`, `down`, `home`, `end`, `pgup`, `pgdn` |
| Function keys | `f1` to `f12` |
| Punctuation | `[`, `]`, `,`, `.`, `-`, `+`, `/`, also `plus` and `minus` |
| Number block | `num0` to `num9`, `numadd`, `numsub`, `nummul`, `numdiv`, `numdec` |
| Others | `alt`, `apps` (the menu key), `shift`, `ctrl` |

Every key gets a pass of its own, as the platform delivers it, and the character of the US layout
(`KeyEvent::ch`).

### `type`: enter text

```syntax
type "TEXT"
```

Types the text character by character into the widget with the focus. `\n` presses Enter. The text can be
as long as a script line, 16 KiB.

```uis
click textbox:"Name"
type "Anna Schmidt"
key enter
```

### `focus` and `cmd`: shortcuts

```syntax
focus TARGET
cmd ID [ARG]
```

| Command | What it does |
|---|---|
| `focus` | gives a widget the keyboard focus and shows the focus ring |
| `cmd` | runs the command with this number, as if the user had chosen its menu item. `ARG` is passed along. |

### `keys`: faster than the frames

```syntax
keys [N] CHORD...
```

Sends the keys `N` times over, all within one single pass of the window. This is how it looks when someone
types faster than the app draws, or when a tool window hands on its keys.

### `keydown` and `keyup`: hold a key

```syntax
keydown CHORD [OPTION...]
keyup CHORD [OPTION...]
```

The key stays down until `keyup`. `shift`, `ctrl` and `alt` also stay held for all commands in between.
A second `keydown` of the same key is an auto-repeat.

| Option | Meaning |
|---|---|
| `left`, `right`, `numpad` | where the key is: the left or right one of two, or on the number block |
| `char "c"` | the character of another keyboard layout. Without it, the US layout decides. |
| `char none` | the key makes no character |
| `dead` | a dead key, such as an accent |
| `code N` | the position of the key as a USB HID usage number (`KeyEvent::code`) |
| `scan N` | the platform's scancode as it is |

```uis
keydown shift
click listitem:"A"

# selects A to D
click listitem:"D"
keyup shift

# Ctrl and + on a German keyboard
keydown ctrl++ char "+"
```

The app sees all of this with `ui.key_event_take`.

### `commit` and `preedit`: input methods

```syntax
commit "TEXT" [N]
preedit "TEXT" [CURSOR]
```

Input methods for Chinese or Japanese, and on-screen keyboards, do not send single keys.

| Command | What it does |
|---|---|
| `preedit` | shows a text that is still being composed (`ui.ime_preedit`). `CURSOR` is a byte offset, by default the end. An empty text ends it. |
| `commit` | inserts the finished text. With `N` it is repeated N times as one long commit. |

## Commands: waiting

A script runs on a virtual clock. It moves only when a command moves it, however long your computer needs. Besides the
commands below these are gestures that take time, such as `dblclick`, `drag`, `longpress` and `swipe`. That is why a script behaves the same on every run.

| Command | Use it when |
|---|---|
| `wait MS` | an animation, a timer or a delay in the interface has to finish |
| `sync` | your app loads something in the background and you need the result |
| `wait busy MS` | the app shall stall, as with a slow frame |
| `wait real MS` | threads of your own need real time to work |

### `wait`: move the virtual clock

```syntax
wait MS
```

Moves the clock forward in steps of 16 ms, one frame each. Timers fire and animations run. Nothing else
happens in the meantime, so the result is always the same.

```uis
click "Show details"

# let the animation finish
wait 300
expect "Details" exists
```

### `sync`: wait for background work

```syntax
sync [MS] [soft]
```

Waits until no background job is left: async tasks, the spell checker, and jobs you announce with
`sync_hook_set`.

| Argument | Meaning | Default |
|---|---|---|
| `MS` | the longest time to wait, in real milliseconds. Reaching it is a failure. | `10000` |
| `soft` | reaching the time is no failure. A note is printed, and the checks after it decide. | off |

The virtual clock stands still meanwhile, so timers of the app do not fire during `sync`.

```uis
click "Load"
sync
expect text:"42 entries" exists
```

### `wait busy`: let the app be busy

```syntax
wait busy MS
```

The virtual clock jumps by `MS` milliseconds, as when one frame of the app takes that long. There are no frames in
between. Timers and animations that are due by then come with the next command that lets time pass. Input from that
time follows with its `age`:

```uis
finger down button:"Save"
wait busy 1000

# the finger lifted 60 ms after it came down
finger up age 940
```

### `wait real`: let real time pass

```syntax
wait real MS
```

MS milliseconds of real time pass while threads of the app work, for example an engine with threads of its
own. Their wake-ups (`plat::wake`) reach `App::command` as `UIC_WAKE`. The virtual clock follows the real
one, so timers fire as well.

> **Note:** Such a test does not run the same way every time. Check only what holds however long the threads
> took, or use `sync` with a hook first.

## Commands: checks

`expect` compares the app with what you expect. When it does not match, the line `FAIL` says what was found
instead, and the script goes on.

### `expect TARGET STATE`: the state of a widget

```syntax
expect TARGET STATE
```

| State | Opposite | Meaning |
|---|---|---|
| `exists` | `missing` | the widget is there |
| `enabled` | `disabled` | it can be used |
| `checked` | `unchecked` | a check box, radio button or switch is on |
| `selected` | `unselected` | a list row or tab is selected |
| `focused` | `unfocused` | it has the keyboard focus |
| `open` | `closed` | a combo box, menu or tree node is open |
| `pressed` | `unpressed` | it is held down |
| `hover` | `nohover` | the pointer is above it |

```uis
expect "Save" disabled
click checkbox:"Accept"
expect checkbox:"Accept" checked
expect "Save" enabled
```

### `expect TARGET ...`: value, text and position

```syntax
expect TARGET value N
expect TARGET value MIN..MAX
expect TARGET max N
expect TARGET text "TEXT"
expect TARGET rect X Y W H
```

| Check | Meaning |
|---|---|
| `value N` | the value is exactly N, of a slider or a progress bar for example |
| `value MIN..MAX` | the value lies in this range |
| `max N` | the largest possible value is N |
| `text "TEXT"` | the label is exactly this text. Useful with an id. |
| `rect X Y W H` | position and size in DIP. A `*` accepts any value. |

```uis
expect slider:"Volume" value 40..60
expect #210 text "Ready"

# only the height matters
expect "Save" rect * * * 36
```

### `expect token`, `expect pixel`, `expect same`: colours and pictures

```syntax
expect token NAME #RRGGBB
expect pixel X Y #RRGGBB
expect same FILE.png [X Y W H]
```

| Check | Meaning |
|---|---|
| `token` | a colour of the theme, such as `bg` or `accent_text`. `#AARRGGBB` works too. |
| `pixel` | the colour that is drawn at this point of the main window |
| `same` | the main window looks exactly like an earlier `shot`. With `X Y W H` only this part is compared; the shot must have the same cut-out. |

```uis
shot build/before.png
click "Bold"
click "Bold"

# on and off again: nothing may be left over
expect same build/before.png
```

### `expect theme` and `expect style`

```syntax
expect theme "NAME"
expect theme none
expect theme error "TEXT"
expect theme error none
expect style NAME
```

The app theme in use, the error of the last `theme file` (it has to contain `TEXT`), and the style in use.

### `expect window`: secondary windows

```syntax
expect window ID STATE
expect window ID rect X Y W H
```

| State | Meaning |
|---|---|
| `open`, `visible`, `closed` | the window is shown or not |
| `active` | it is the active window |
| `modal` | it blocks the others |
| `keys` | key presses go to it now. A tool window borrows them after F6 or Ctrl+F6, see [chapter 27](27-keyboard.md). |
| `fullscreen`, `windowed` | it fills the screen or not |

`ID` is the window's number or `main`.

### `expect_warn` and `expect_nowarn`: warnings

JFLib prints a line `UIWARN` when an app does something questionable, for example when it uses an id twice.
Two commands without arguments look for it:

| Command | It holds when |
|---|---|
| `expect_warn` | such a warning came since the last check |
| `expect_nowarn` | no warning came since the last check |

> **Tip:** `expect_nowarn` is a good last line for every script.

### More checks

Each of these looks at what happened since the last check of the same kind.

| Check | Meaning |
|---|---|
| `expect sound KIND` | the last sound of `ui.beep` or `ui.dialog_sound`: `default`, `information`, `warning`, `error`, `question`, `notify`, or `none`. A script does not play them, see [chapter 33](33-sound.md). |
| `expect keyboard shown`, `expect keyboard hidden` | whether a finger asked for the on-screen keyboard |
| `expect scrollcopy [N]` | at least N frames (default 1) moved their pixels by a scroll copy instead of drawing them, see [chapter 5](05-widgets.md) |
| `expect scrollcopy none` | no frame did |
| `expect wm REQUEST` | what the title bar or the edge of the window asked the window manager for |

A script only records what the window manager is asked for. The requests of `expect wm` are:

| Request | Meaning |
|---|---|
| `none` | nothing was asked for |
| `move` | move the window |
| `menu` | show the window menu |
| `minimize`, `maximize`, `restore`, `close`, `lower` | the buttons and the clicks on the title bar |
| `resize EDGE` | resize at the edge `n`, `s`, `w`, `e` or the corner `nw`, `ne`, `sw`, `se`. These are physical directions, not mirrored in right-to-left layouts. |

## Commands: windows, size and theme

### `size`, `scale`, `theme` and `style`: change the surroundings

```syntax
size W H
scale PERCENT [window ID]
theme dark|light|contrast
theme file PATH
theme none
style NAME
```

| Command | What it does |
|---|---|
| `size` | gives the main window a new size in DIP |
| `scale` | changes the display scale of the main window, or of one window |
| `theme dark`, `light`, `contrast` | switches to dark, light or high contrast |
| `theme file` | loads an app theme from a file. An error is printed and remembered, and the old theme stays. |
| `theme none` | switches the app theme off |
| `style` | uses another linked style, see [chapter 34](34-app-themes.md) |

```uis
theme dark
scale 150
shot build/dark150.png
```

### `window`: look into one window

```syntax
window ID
window main
window any
```

From here on, targets are only searched in this window. `window any` searches everywhere again.

```uis
window 2
click "Apply"
window any
```

### Move, resize and close windows

```syntax
movewin ID X Y
resizewin ID W H
activate ID
close window ID
```

The *user* moves, resizes, activates or closes the window here. The app gets the same events as from a
real desktop.

### `screen`: a virtual monitor

```syntax
screen X Y W H
screen off
```

Popups turn around at the edge of the screen. This command gives all windows a monitor to test that. The
numbers are its work area in DIP, seen from the client area of the main window. Without it, popups of
secondary windows use the main window as their screen. Example: `apps/gallery/tests/popup_edges.uis`.

## Commands: output

### `shot`: save a picture

```syntax
shot FILE.png [window ID|desktop] [X Y W H]
```

| Argument | Meaning | Default |
|---|---|---|
| `FILE.png` | the file to write | required |
| `window ID` | another window | main window |
| `desktop` | all windows and popups on a virtual desktop, also popups outside their window | off |
| `X Y W H` | only this part, in DIP | everything |

```uis
shot build/all.png
shot build/toolbar.png 0 0 800 48
shot build/menu.png desktop
```

> **Tip:** Look at the pictures. Check light and dark, and 150 % scale as well.

### `dump`, `print` and `quit`

```syntax
dump [FILE]
print TEXT
quit
```

`dump` prints [the widget tree](#the-widget-tree) or writes it into a file. `print` prints a line. `quit` ends
the script early.

### `bench`: measure frame times

```syntax
bench N
bench N anim [MAX_US]
bench N drag FROM TO [right|middle] [MODIFIER...] [MAX_US]
bench N wheel TARGET DY [MODIFIER...] [MAX_US]
bench N key CHORD [MAX_US]
bench N type "TEXT" [MAX_US]
```

| Form | What is measured |
|---|---|
| `bench N` | building, drawing completely and drawing an unchanged frame, N times each |
| `anim` | N frames, 16 ms apart, while something moves by itself |
| `drag` | the N moves of a drag. Every other run drags back. |
| `wheel` | N wheel events, by turns `DY` and `-DY` |
| `key`, `type` | N times this key or this text |

The moving forms measure the passes and the drawing of each frame with the real clock. They print mean,
drawing time, median and maximum in microseconds. With the limit `MAX_US` it becomes a test: a run passes
when its median is at most `MAX_US`. There are up to three runs, so a busy machine does not spoil the
result.

```uis
# 30 frames per second must be possible
bench 300 anim 33000
bench 60 wheel list:"Files" -120 16000
```

[Drawing errors and speed](#drawing-errors-and-speed) explains how to choose the limit.

## Commands: drag and drop

These commands play the other side: another program that drags something into your app, or the desktop that
takes something your app drags out. [Chapter 7](07-dialogs-and-windows.md) describes drag and drop in
code.

### `drop`: something is dropped on the app

```syntax
drop X Y FILE...
drop X Y [files FILE...] [text "TEXT"] [html "TEXT"] [url URL] [image FILE] [copy|move|link] [sync] [allows EFFECT...]
drop X Y self
```

| Argument | Meaning |
|---|---|
| `X Y` | where it is dropped, in DIP. The window is the one set with `window`. |
| `FILE...` | files. Without a drop target at this place, the app gets `UIC_DROP`. |
| `text`, `html`, `url`, `image` | other content; `image` takes a picture file |
| `copy`, `move`, `link` | the effect the platform delivers |
| `sync` | the platform answers the source right at the drop, as macOS does. `ui.drop_defer()` then says false. |
| `allows EFFECT...` | the effects the source allows, given with the drop, as on Windows. Without it, those of the `dragover` before count, else all. In code: `ui.drag_allowed()`. |
| `self` | the app's own drag, which had left the window, comes back |

```uis
drop 200 150 build/a.png build/b.png
drop 200 150 text "Hello" copy
drop expect copy
```

### `drop expect`: what was answered

```syntax
drop expect copy|move|link|none|pending
```

The answer the source of the last drop got. `none` means that it was not taken. `pending` means that the
answer still waits, because the app called `ui.drop_defer`. Otherwise it is the effect of the drop, or the
one given to `ui.drop_finish`.

### `dragover` and `dragleave`: a drag hovers over the app

```syntax
dragover X Y [files] [text] [url] [html] [image] [copy] [move] [link]
dragover expect copy|move|link|none [ctrl] [shift]
dragleave
```

| Command | What it does |
|---|---|
| `dragover X Y` | another program's drag hovers there. Name what it carries (default `files`) and which effects its source allows (default `copy` and `move`). |
| `dragover expect` | checks what the platform would answer now, as the pointer shows it. The target decides with `drop_effect_set`. `ctrl` and `shift` are held keys. |
| `dragleave` | the drag leaves the window again |

### `dragout`: the app drags something out

```syntax
dragout expect none
dragout expect text "TEXT"
dragout expect html "TEXT"
dragout expect url "URL"
dragout expect files N
dragout expect image
dragout expect kinds N
dragout end copy|move|link|none
```

`dragout expect` checks what the app handed to the platform when its drag left the window.

* `files N` is the number of files, `kinds N` the bit mask of all kinds.
* `dragout end` is the platform's answer.

## Commands: clipboard

A script has a clipboard of its own. It never touches the real one.

| Command | What it does |
|---|---|
| `clip text "TEXT"` | puts a text into the clipboard |
| `clip utf8 FILE` | the exact text of a file, up to 4 MiB, including its line ends |
| `clip file FILE` | a picture |
| `clip dib FILE` | a picture in the format of Windows (DIB) |
| `clip data FORMAT FILE ...` | up to four formats at once: pairs of `text`, `html`, `rtf` or `docx` and a file |
| `clip clear` | empties it |
| `clip save FILE` | writes the picture into a file; `clip save FILE bmp` as BMP |
| `clip save FILE FORMAT` | writes the exact bytes of `text`, `html`, `rtf` or `docx` |
| `clip expect KIND` | checks what is in it |

What `KIND` can be:

| Kind | It holds when |
|---|---|
| `none` | the clipboard is empty |
| `text` | it holds text |
| `text-only` | it holds text and nothing else, no picture and no rich format |
| `image`, `png` | it holds a picture, or one as PNG |
| `html`, `rtf`, `docx` | it holds this format |

```uis
click textbox:"Name"
key ctrl+a ctrl+c
clip expect text
clip text "Replacement"
key ctrl+v
expect textbox:"Name" exists
```

## Commands: system and devices

### `system`: events of the operating system

| Command | What happens |
|---|---|
| `system focus in`, `system focus out` | the app gets or loses the keyboard (`UIC_ACTIVE`) |
| `system suspend`, `system resume` | the computer goes to sleep or wakes up (`UIC_SUSPEND`) |
| `system background`, `system foreground` | a hidden browser tab, or `onStop` and `onStart` on Android |
| `system session-end` | the user signs out |
| `system settings WHAT` | the user changed a system setting: `theme`, `locale`, `contrast`, `fonts`, `monitors`, `other`, or a number |
| `system fullscreen on`, `system fullscreen off` | the platform switched the full screen mode, optionally followed by a window id |
| `system hotkey ID` | a global shortcut was pressed (`UIC_HOTKEY`) |
| `system pick RRGGBB`, `system pick cancel` | the user's answer while a colour is picked from the screen (`UIC_PICK`, a picker with `CP_PIPETTE`) |
| `system browser STATUS` | what `ui.default_browser()` answers from now on: `default`, `other` or `unknown` |
| `system env NAME VALUE` | sets a variable `jfgui_*` for this run. The value `-` removes it. |

Shortcuts, colour picking and the default browser belong to
[chapter 21](21-desktop-integration.md).
Some details:

* A script never asks the real system for the default browser. At first the answer is `other`.
* After `system browser` the app loses the keyboard and gets it back (`UIC_ACTIVE` 0 and 1, or only 1 when it
  was not active). It looks like a visit to the system's settings, so an app that remembers the status reads
  it again.
* After a variable for a system setting, send `system settings` too, so that the app notices.
  `jfgui_CSD` takes effect with the next pass.
* `system env jfgui_FONT_FALLBACK 1` allows system fonts for missing characters from here on, see
  [chapter 11](11-styles-and-fonts.md).

### `sensor`: movement sensors

```syntax
sensor accel|gravity|gyro|magnet X Y Z [ACCURACY]
sensor rot X Y Z W [abs|rel]
sensor none NAME|all
sensor expect NAME off|waiting|running|paused|denied|unavailable
```

Delivers a reading to `plat::sensors`, as the device would. From then on the sensor exists. A sensor the app
has stopped delivers nothing. `none` removes a sensor, `expect` checks its state. See
[chapter 36](36-sensors.md).

### `location`: the position of the device

```syntax
location LAT LON [ACC ALT SPEED BEARING]
location age MS
location searching|denied|off|none
location expect off|searching|fix|paused|denied|disabled|unavailable
```

| Command | Meaning |
|---|---|
| `location LAT LON ...` | a position, with accuracy, altitude, speed and direction. A `-` means that the device does not say. |
| `location age MS` | how old the position is |
| `location searching`, `denied` | the device is still searching, or the user refused |
| `location off` | the user switched location off in the system |
| `location none` | there is no location service, as at the start of a script |

### `pad`: game pads

```syntax
pad connect N [xbox|playstation|nintendo|other] [NAME]
pad disconnect N
pad press N BUTTON [VALUE]
pad release N BUTTON
pad axis N lx|ly|rx|ry VALUE
```

| Argument | Meaning |
|---|---|
| `N` | the number of the game pad, from 0 |
| `BUTTON` | `a`, `b`, `x`, `y`, `lb`, `rb`, `lt`, `rt`, `back`, `start`, `ls`, `rs`, `up`, `down`, `left`, `right`, `home` |
| `VALUE` of `press` | how far it is pressed, 0 to 1 (default 1) |
| `lx`, `ly`, `rx`, `ry` | the axes of the left and right stick. The value goes from -1 to 1; right and down are positive. |

The app sees this with `ui.gamepads` and gets `UIC_GAMEPAD`, see
[chapter 39](39-games.md).

```uis
pad connect 0 xbox
pad press 0 a
pad release 0 a
pad axis 0 lx 0.5
```

## Commands: GPU output

Only needed when you work on the output through the graphics card itself. These commands open real windows
and work on Windows and on Linux with a GPU. Elsewhere the script prints `SKIP` once and goes on. The words
used here are explained in [GPU.md](../GPU.md), "Ausgabe der UI".

| Command | What it does |
|---|---|
| `gpu on` | shows real windows through the swapchain, without activating them. Every presented image is read back and compared with the framebuffer, and each input is drawn at once. |
| `gpu on fast` | the same without reading back, for measurements |
| `gpu off` | back to a run without windows |
| `gpu wait [MS]` | waits until the windows are on the swapchain again |
| `gpu hold MS` | real time passes and the windows stay as they are, so that you can look from outside |
| `gpu lose` | the graphics device behaves as if it were lost |
| `gpu print` | prints the state |
| `gpu budget BYTES` | how much memory image textures may take |
| `gpu tilebudget BYTES` | how much memory canvas tiles may take |
| `gpu settle` | every canvas goes back to the picture of the CPU |
| `gpu shot FILE` | saves the image the window presents now, including the tiles during a gesture. (`shot` saves the framebuffer.) |

A canvas stays on its tiles until `gpu settle` or `gpu expect same`.

**Checks** start with `gpu expect`. Those marked with (*) count since the last check of the same kind.

| Check | It holds when |
|---|---|
| `gpu`, `cpu` | the window is on the swapchain, or on the CPU path |
| `same` | every canvas is settled, every window presents once more, and it is right byte for byte |
| `window` | the content of the window equals the framebuffer (the CPU path) |
| `screen` | the composed screen equals the framebuffer. A covered window is only a note. On X11 it is what the server holds. On Wayland it is always a note, because no program may read a window there. |
| `upload N` | at most N bytes were uploaded (*) |
| `base N` | at most N of them went to the base texture (*) |
| `raster N` | at most N pixels of the base layer were drawn (*) |
| `layers N` | N layers above the base have a texture |
| `images N` | N image textures exist |
| `apart N` | N canvases come from tiles |
| `tiles N` | N tiles exist |
| `fills N` | at most N tiles were drawn (*) |
| `nodiff` | no pixel of a tile differed from the CPU's since the last `same` or `nodiff` |

## Commands: inspector

The live inspector can be tested without a window too. [Chapter 30](30-inspector.md) describes the inspector
itself and shows a complete script.

**Open and select**

| Command | What it does |
|---|---|
| `inspect on`, `inspect off` | opens or closes it |
| `inspect arm` | switches its hot keys on |
| `inspect pick` | starts picking a widget with the pointer |
| `inspect select TARGET` | selects a widget |

**Edit** (development builds)

| Command | What it does |
|---|---|
| `inspect set KEY VALUE` | changes a theme token, accent, radius, spacing, height, text size, font, mode, style, language or scale |
| `inspect reset [KEY]` | takes back one change or all |
| `inspect undo`, `inspect redo` | undoes and redoes |
| `inspect save PATH` | writes the theme file |
| `inspect list` | copies the list of changes to the clipboard |
| `inspect do click` | clicks the selected widget. Also `drag DX DY`, `value N`, `type "TEXT"` and `cmd ID`. |

**Sources** (development builds)

| Command | What it does |
|---|---|
| `inspect editor "COMMAND"`, `inspect editor none` | sets the editor for this run. A script never starts the user's own editor. |
| `inspect open` | "Im Editor öffnen" (open in the editor) for the selected widget |
| `inspect open dry` | only builds the command line and checks the permission, and starts nothing |

**Checks** start with `inspect expect`:

| Check | It holds when |
|---|---|
| `open` | the inspector is open |
| `idle`, `same` | a closed inspector did no work, and the app's picture is unchanged |
| `selected TARGET`, `selector "TEXT"` | this widget is selected, or this is its target for scripts |
| `changes N`, `value KEY "TEXT"`, `list "TEXT"` | the number of changes, one value, the list |
| `source "PREFIX"`, `source none`, `sources "PREFIX"` | the file and line where the app called the widget |
| `opened "TEXT"`, `opened none` | the command line that was opened |
| `note "TEXT"`, `note none` | the note below the source |

## Real windows and other systems

Scripts run without a window. Some things only show in a real one: focus, the system's title bar, the
graphics card. This section is about those.

### Pictures of real windows

```sh
python tools/wincap.py build/win/NAME.exe --out cap.png                     # Windows
python tools/wslcap.py --title T --out cap.png -- build/linux/NAME          # Linux through WSL
```

An app that saves its settings when a real window closes needs a settings folder of its own for every such
run, so that a test does not change yours. JFPainter has the option `--config build/<name>/cfg` for this.

### Linux programs from Windows

Linux programs run through WSL:

```sh
wsl.exe -d Ubuntu-24.04 --cd <repo> -e ./build/linux/NAME --script apps/NAME/tests/x.uis
wsl.exe -d Ubuntu-24.04 --cd <repo> -e env jfgui_BACKEND=x11 ./build/linux/NAME ...   # with X11
```

### Popups at the edge of the screen

[`screen`](#screen-a-virtual-monitor) tests this in a script. For real windows there are:

| Tool | What it checks |
|---|---|
| `tools/wincheck.py popups\|edges` | Windows |
| `tools/x11check.py popups\|edges --backend x11\|wayland` | Linux |
| `tools/wlproxy/popflip.py` | a Wayland compositor that moves popups |

> **Note:** `UIC_EXIT` is never sent in runs with `--script` or `--shot`.

### Android

Android tests need an emulator or a device, so they are not part of the normal suite. `--serial S` names the
device.

| Test | What it checks |
|---|---|
| `android_files.py --serial S --apk APK` | files: internal storage across a restart, the system's file picker (answered through UiAutomation), `content://`, the clipboard |
| `android_back.py --serial S` | Back as a key and as a gesture, and the window in tablet sizes. `--no-resize` leaves the size of a real phone alone. |
| `apps/inputtest/tests/android_keys.py --serial S` | the keys of a hardware keyboard, which Android's `uinput` tool plugs in: every key, held keys, AltGr and dead keys of the German layout |
| `apps/inputtest/tests/android_pointer.py --serial S` | mouse, pen and touchpad, plugged in the same way: every button, the wheel, the pointer's shape, pressure and tilt, two-finger scrolling, the captured mouse |
| `apps/inputtest/tests/android_pads.py --serial S` | game pads, plugged in the same way: an Xbox pad, a Switch pad, one Android does not know, a joystick; two at a time, unplugging, going to the background |
| `android_sensors.py --serial S` | sensors and location. Works with a real phone too and tells you what to do. |
| `android_gpu.py --serial S` | output through the GPU: the swapchain, its life cycle, the fallback |
| `apps/gputest/tests/android.py --serial S` | `gputest` as a program for `adb shell` |
| `python tools/android_console.py APP --serial S [-- ARGS]` | a program without a user interface |
| `python tools/android_ci.py` | all of it, on an emulator of its own, as the workflow `android.yml` does on GitHub |

The first three lie in `apps/androidGallery/tests/`, so the first one is started with
`python apps/androidGallery/tests/android_files.py`. With `jfgui_TEST_ANDROID=S` the suite runs the two GPU tests and `android_ci.py`'s runs as well.

**Programs without a user interface** (`coretest`, `plattest`, `asynctest`) are built twice: as a program for
`adb shell` and as a test APK. `android_console.py` runs them both ways. The APK runs in the process of an app,
with the system's seccomp filter ([ANDROID.md](../ANDROID.md), AN0). An app that has an APK builds this way with
`jfgui_ANDROID_CONSOLE=1`; `apps/jfWord/tests/android.py` runs its self-test and scripts like that.

**The on-screen keyboard** is tested through a real `GalleryInputConnection`. Never use `adb shell input text`
for this: it sends keys and misses everything the keyboard does differently.

| Instrumentation | What it tests |
|---|---|
| `GalleryInstrumentation` | text boxes |
| `GalleryOwnImeInstrumentation` | a field the app draws itself |
| `JfWordImeInstrumentation` | `textbox_surface` in jfWord |

More in [apps/androidGallery/README.md](../../apps/androidGallery/README.md).

## Drawing errors and speed

### Missed pixels: `--verify-dirty`

JFLib redraws only what has changed. If a widget reports the wrong area, old pixels stay on the screen. With
`--verify-dirty` every partial redraw is compared with a full one, and missed pixels are reported with their
bounding box.

```sh
target/debug/notes --script tests/smoke.uis --verify-dirty
```

Run every new script this way once. `build_rs.py test` does not add the option by itself. Three things to
know:

* Checked frames use a scroll copy whenever they can, so a script that scrolls tests those as well.
  `jfgui_DEBUG=1` prints each copy.
* A frame is drawn after each input event. A view copies from the second frame that moves it.
* `bench N anim` draws the frames of smooth scrolling.

### Frame times: `bench`

The moving forms of [`bench`](#bench-measure-frame-times) measure with the real clock. With `--verify-dirty` the
comparison happens after the measured part, so it does not count.

Choose the time a frame may take as the limit, for example 33000 µs for 30 frames per second. Do not take
today's measured value: the median and the three runs help against a busy machine, but not against a limit
that is too tight. A complete example is `tests/perf.uis` of JFNetworker: 500 devices and 800 cables at
1920 x 1080, with 300 frames of movement, panning, zooming and a drag.

### Fast input on Linux

`python tools/keyburst.py [--keys N]` tests that no key gets lost. It puts a proxy between
`linuxtest --test burst` and WSLg's X server or compositor. The proxy writes N key presses in one go, once
while the backend waits for a reply and once while it waits for events. All of them must arrive, in order.

## How frames reach the screen

Background knowledge: you need this section only when you work on JFLib's output itself, or when you call
`plat::win_present` yourself.

### Through the graphics card

This is the default on Windows, Linux and Android. `jfgui_GPU=0` turns it off. The changed rectangles go
into a texture, and a swapchain shows it, without ever waiting for the display.

* On Windows the swapchain sits on a child window. On Linux it is dma-bufs on the window itself, through
  JFLib's own Wayland and X11 code, without libwayland or libxcb.
* Each layer above the base has a texture of its own. A popup that closes or moves costs nothing of what
  lies below it.
* Big opaque `draw_image`s that are redrawn again and again become textures. `Ui::fb()` may lack their
  pixels then; `Ui::gpu_settle()` draws them.
* The first frames, every frame while the window is resized, windows after a failure and popups outside
  the window take the way through the CPU.

The code is `lib/ui/gpu_out.rs`. [GPU.md](../GPU.md) has more under "Ausgabe der UI", "Ausgabe unter Linux" and
"Ebenen und Bilder".

### Through the CPU

`plat::win_present(w, frame, rects)` copies the changed rectangles once, straight from the framebuffer
towards the screen. `bench` does not include it.

| System | Where the pixels go |
|---|---|
| Windows | into a copy that the window keeps (a DIB section), then with BitBlt to the screen, batched with `GdiFlush`. `WM_PAINT` repaints from this copy. |
| X11 | into one of two MIT-SHM segments, then `ShmPutImage`. Each segment holds a whole frame and knows where it is out of date; the segment of the last put is tried first. Expose reads that one. |
| Wayland | into a free `wl_shm` buffer that waits for its commit (the frame callback) |
| Browser, Android | the bytes B, G, R, x become R, G, B, A while they are copied. The host copies the rows into one buffer per frame: the page's ImageData or Android's Bitmap. |

Only when every segment or buffer is busy do the changes wait in an image in between. In the browser and on
Android a window that fills the canvas and has no popups *is* the canvas, so nothing is composed.

On Windows, X11 and Wayland large copies are spread over the worker threads: from 1 MB on in bands of rows,
from 12 MB on also with streaming stores past the caches. A 4K frame has 32 MB. Smaller copies stay on the
UI thread. The thresholds are `gfx::COPY_PAR_MIN` and `COPY_STREAM_MIN`, the code is
`lib/plat/present_copy.rs`.

> **Note:** Pixels outside the rectangles must still be what the last present of that window showed. The
> rectangles of the UI cover every change, and `--verify-dirty` checks it.

### Measure and check it

| Tool | What it does |
|---|---|
| `plat::present_time()` | the sum of the time spent there |
| `plattest --test present-bench [--size WxH]` | measures a 4K frame in a real window (the whole frame, a caret, a line of text, 20 blocks, a band) and the copy alone |
| `linuxtest --test pbench [--size WxH] [--gap MS]` | the time per frame (the whole frame, two boxes, a quarter, 40 rectangles) on Windows, X11 and Wayland |
| `linuxtest --test pcheck` | reads the presented pixels back and compares them |
| `node tools/tests/web_present.mjs BUILD [--base OLD]` | measures the browser worker and compares canvas and framebuffer in Chromium and Firefox |
| `GalleryPresentInstrumentation` | the same for Android, in `apps/androidGallery` |

`pcheck` reads the window's DC on Windows, `GetImage` on X11 and the committed `wl_shm` buffer on Wayland. It
does so after partial presents, frames back to back, hiding and showing, minimizing, `WM_PAINT` and a new
size. On Linux choose the way with `jfgui_BACKEND=x11|wayland` and `jfgui_X11SHM=fd|sysv|off`.

## Checks for work on JFLib itself

These commands run in the JFLib repository:

```sh
python build_rs.py test --quick --test-jobs 1   # the scripts one after the other
python build_rs.py check                        # the rules lint, then Clippy over the library
python build_rs.py check --quick                # the rules lint alone
python tools/gendoc.py --check                  # docs/API.md matches the doc comments
python build_rs.py api-diff                     # the public API since the last release (VERSIONING.md)
python build_rs.py i18n [APP]                   # the catalogues: missing, untranslated, unused texts
```

### Clippy

`check` runs `cargo clippy` over the library crates of each target. `--target` chooses one. The default is both
targets on Windows and the machine's own elsewhere, and Linux is checked in both its builds.

* Only the groups `correctness` and `suspicious` are on, as errors.
* Three lints that name an idiom of this code are off everywhere. `CLIPPY_OFF` in `build_rs.py` lists them
  with the reasons.
* A place that is right as it stands gets `#[allow(clippy::NAME)]` and a comment that says why.
* No build and no `test` runs Clippy. The first run takes minutes per target, later ones seconds.

### Parity with the assembly version

Some apps also exist as an older version in assembly. It is not part of this repository.
`build_rs.py test` looks for it in a folder `legacy/` beside the checkout. Without that folder it skips the comparison. `python tools/parity.py app NAME` runs both versions and compares them:
pixels, dumps, output and exit codes. It takes pictures in light and dark at 100 and 150 %, and runs every
script.

* `apps/NAME/parity.txt` can mark scripts as pending and mask areas of the picture.
* The reference programs lie in `build/rwref`. From a worktree, set `jfgui_REF=<main checkout>/build/rwref`.
* `parity.py ... --style S` compares another style ([STYLES.md](../STYLES.md)).

### Check tools of the library

`tools/*_check.py` test codecs, kernels and effects against the Rust build with `--out build`. Among them are
`codec_check`, `png_check`, `jxl_check`, `blend_check` and `fx_check`.

`python tools/diffcheck.py TOOL` also compares every result byte for byte with the assembly build.
