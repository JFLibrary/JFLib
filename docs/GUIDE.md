# Writing an app with JFLib (Rust)

This guide shows how to write apps with JFLib, from the first window to the finished package. It is written
for developers and for AI models. Read the first four chapters once; after that every chapter stands on its
own, and you can look up what you need.

## Two ways to write an app

The code is the same in both. Where the two differ, this guide shows the first one first.

* **An app of your own** uses the crate `jflib`. It is the only dependency, and Cargo builds everything. The
  tool `cargo jflib` creates the project, runs its tests, reloads the app while you edit, builds it for the
  browser, Android and macOS, and packages it.
* **An app inside the JFLib repository** lies in `apps/NAME`. `build_rs.py` builds it together with the
  library.

Start an app of your own like this:

```sh
cargo install cargo-jflib
cargo jflib new NAME
```

[Chapter 2](guide/02-skeleton.md) explains what you get.

## Contents

### Start here

| Chapter | What you find there |
|---|---|
| [1. Rules of the code base](guide/01-rules.md) | what every app and crate in the repository keeps to |
| [2. Skeleton](guide/02-skeleton.md) | create a project, its files, an app with the standard library |
| [3. The model: immediate mode](guide/03-model.md) | how a frame works, the events of a widget, ids, state |
| [4. Layout](guide/04-layout.md) | rows, columns, cards, sizes |

### Build the interface

| Chapter | What you find there |
|---|---|
| [5. Widgets](guide/05-widgets.md) | buttons, text boxes, sliders, containers, images and the canvas |
| [6. Commands, menus, accelerators, popups](guide/06-commands-and-menus.md) | one table for menus and shortcuts, context menus, popups |
| [7. Dialogs, windows, title bar, files](guide/07-dialogs-and-windows.md) | message boxes, further windows, file dialogs, drag and drop |
| [10. Effects](guide/10-effects.md) | image effects such as blur, and adjustments |
| [11. Styles, theme, fonts](guide/11-styles-and-fonts.md) | light and dark, the accent colour, fonts |
| [34. App themes and the style at run time](guide/34-app-themes.md) | your own colours and sizes, change the style while the app runs |
| [27. Keyboard operation](guide/27-keyboard.md) | focus, tab stops, checking that every widget is reachable |
| [19. Accessibility (screen readers)](guide/19-accessibility.md) | what a screen reader learns from your app |

### Bigger building blocks

| Chapter | What you find there |
|---|---|
| [15. Data views and app shells](guide/15-data-views.md) | sortable tables, trees, docking panels, charts, other languages |
| [22. Diagrams: nodes, ports and edges](guide/22-diagrams.md) | an editor for boxes and connections |
| [23. Consoles: `ui.terminal`](guide/23-consoles.md) | a terminal inside your window |
| [24. Multi-colour vector symbols](guide/24-symbols.md) | pictures with several colours that follow the theme |
| [25. Event timeline and hex view](guide/25-timeline-and-hex-view.md) | recorded events over time, bytes side by side with their text |
| [26. Command trees: `base::cmdtree`](guide/26-command-trees.md) | command lines with abbreviations, help and completion |
| [28. Rich text and code editors: `ui.richtext`, `ui.code_editor`](guide/28-text-editors.md) | formatted text, source code with colours |
| [31. SVG images and the image viewer](guide/31-images.md) | show pictures, zoom and scroll |
| [32. Markdown / HTML viewer and lists with rows of different heights](guide/32-documents-and-lists.md) | help pages, release notes, chats and feeds |
| [35. Windows inside an area, a taskbar and full screen](guide/35-inner-windows.md) | a desktop inside your app |

### Files, network and background work

| Chapter | What you find there |
|---|---|
| [8. Files, settings, images](guide/08-files-and-settings.md) | read and write files, keep settings, load pictures |
| [9. Threads](guide/09-threads.md) | work in the background, `async` tasks |
| [17. Network programs](guide/17-network.md) | TLS, DNS, HTTP, SSH, mail and your own servers |
| [20. Secrets (passwords, tokens, keys)](guide/20-secrets.md) | keep passwords in the system's store |
| [40. PDF, tables, drawings and other files](guide/40-documents-and-data.md) | the crates for PDF, Excel, DXF, Visio, JSON and XML |

### Desktop, phone, sound and games

| Chapter | What you find there |
|---|---|
| [21. Desktop integration](guide/21-desktop-integration.md) | autostart, taskbar, file types, global shortcuts, screenshots |
| [33. Sound](guide/33-sound.md) | play sounds, record from the microphone |
| [36. Sensors and location: `plat::sensors`](guide/36-sensors.md) | motion sensors and the position of the device |
| [37. The finger](guide/37-touch.md) | touch, gestures, the on-screen keyboard |
| [38. Phones and tablets](guide/38-phones-and-tablets.md) | what changes by itself on small screens |
| [39. Games](guide/39-games.md) | pointer lock, key positions, game pads |

### Test, debug and grow

| Chapter | What you find there |
|---|---|
| [12. Testing: always verify](guide/12-testing.md) | test scripts, their commands, pictures, frame times |
| [30. Live inspector](guide/30-inspector.md) | look into the running app, hot reload |
| [13. Pitfalls](guide/13-pitfalls.md) | mistakes that are easy to make |
| [16. Several programs per app, app-local crates](guide/16-several-programs.md) | share code between a window and a command line program |
| [14. Plugins](guide/14-plugins.md) | load plugins safely into your app |
| [29. Scripts: `script` (compiler and VM)](guide/29-scripts.md) | JFScript, a scripting language for your app |
| [18. Updates](guide/18-updates.md) | signed updates that roll back when they fail |

## Where else to look

| Question | Document |
|---|---|
| Which function do I need, and what are its arguments? | [API.md](API.md), generated from the sources |
| How is a control used in a real app? | `apps/gallery` shows every one of them |
| How do widgets get their look? | [STYLES.md](STYLES.md) |
| How do I ship my app? | [PACKAGING.md](PACKAGING.md) |
| What do the crates promise between versions? | [VERSIONING.md](VERSIONING.md) |
| What is JFLib as a whole? | the `README.md` of the repository |

The examples in this guide were compiled and run against the library. Names such as `ID_*`, `CMD_*` and the
fields of `self` belong to the example app.
