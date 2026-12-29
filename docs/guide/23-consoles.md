# 23. Consoles: `ui.terminal`

`ui.terminal` is a console with a command line, for a router's CLI, a shell like that of Linux, or a log. It keeps the
old output, understands colours, and brings an input line with history, completion and search. Your app keeps one
`TermState` per console and answers its events.

The code is in `lib/ui/term.rs`. The example `apps/termtest` shows a router console in the manner of IOS, the system of
Cisco's devices, and a made-up shell.

## Build a console

Load a font with fixed width first. Embed it in the app, with its licence next to it:

```rust
static MONO: &[u8] = include_bytes!("../../../lib/doc_view/assets/DejaVuSansMono.ttf"); // from apps/NAME/src/main.rs

fn init(&mut self, ui: &mut Ui) -> bool {
    let f = ui.text.load_mem(MONO, 0);   // embed a monospace font (licence next to it)
    if f >= 0 { ui.mono_font_set(f as u32); }
    self.con.set_prompt("Router#");
    true
}
```

Then draw the console in every frame and handle what it reports:

```rust
// in frame: the console fills its place; ids ID_CON .. ID_CON + 7
ui.next_size(-1, -1);
for ev in ui.terminal(ID_CON, &mut self.con, TF_QHELP | TF_CTRL_SHIFT6) {
    match ev {
        TermEv::Submit(line) => self.run(ui, &line),        // echoed and in the history
        TermEv::Help(line) => self.con.write_str(&help(&line)),
        TermEv::Complete { line, caret } => self.con.complete_reply(&complete(&line, caret), &[] as &[&str]),
        TermEv::Interrupt => self.stop_job(),
        _ => {}
    }
}
```

> **Note:** A console uses eight ids, from its own up to id + 7.

| Event | When it comes |
|---|---|
| `TermEv::Submit` | the user pressed Enter. The line is already shown and in the history. |
| `TermEv::Complete` | the user pressed Tab. Answer with `complete_reply`. |
| `TermEv::Help` | the user typed `?`, only with `TF_QHELP` |
| `TermEv::Interrupt` | Ctrl+C without a selection |
| `TermEv::PagerQuit` | the user left the [pager](#show-long-output-page-by-page) |
| `TermEv::Raw` | a key, only in the mode `TM_RAW` |

| Flag | Effect |
|---|---|
| `TF_QHELP` | a typed `?` gives `TermEv::Help` instead of a character |
| `TF_CTRL_SHIFT6` | Ctrl+Shift+6 interrupts too |
| `TF_NO_INPUT` | only output, no input line |
| `TF_NO_FRAME` | no frame |

## Write output

`write(&[u8])` and `write_str` take UTF-8 with a part of the ANSI control codes:

| Code | Effect |
|---|---|
| SGR | colours and attributes. The 16 colours come from the theme, so they suit light, dark and high contrast. |
| `\r`, `\t`, backspace | as usual |
| `ESC[K` | clears the line from the cursor on |
| `ESC[2J` | clears the screen, by scrolling |
| `ESC[nC/D/G` | moves the cursor in the line |
| BEL | the console flashes |

### Show long output page by page

Call `pager(true)`, write everything, then call `pager(false)`. The console shows one screen at a time and waits with
`pager_text`, by default `" --More-- "`.

| Key | Effect |
|---|---|
| Space | the next page |
| Enter | the next line |
| q, Esc, Ctrl+C | ends the output (`TermEv::PagerQuit`) |

`page_len` sets a fixed number of lines per page, like `terminal length` of IOS. JFNetworker uses 23.

## Switch the mode of the input

`set_mode` says what happens with the keys:

| Mode | Use |
|---|---|
| `TM_LINE` | the normal input line |
| `TM_BUSY` | while a command runs. There is no input line. What the user types waits and comes back later, one `Submit` per line. Ctrl+C still interrupts. |
| `TM_RAW` | every key arrives as `TermEv::Raw` |
| `TM_SECRET` | a password, nothing is shown while typing |

While a console is busy or shows pages, it holds the keyboard like a text box as long as it has the focus. So plain
keys trigger no shortcuts. Ctrl+Z and Ctrl+Y stay with it as well, and the app's undo (`ui.undo_keys`) does not run.

## What the user can do

| Action | How |
|---|---|
| select | with the mouse |
| copy | Ctrl+C with a selection, or Ctrl+Shift+C |
| paste | several lines are submitted one by one |
| search | Ctrl+F |
| scroll | the wheel, PgUp, PgDn |

New output does not move the view while the user has scrolled up. A button "Neue Ausgabe" appears instead. The input
line is built on `textbox_surface`, so input methods, clipboard and selection work as in a text box.

## Test a console

Every visible line is a `K_TEXT` record in the widget tree, and the input line is the text box `ID_CON + 1`:

```uis
# the privileged level of termtest
type "enable\n"
expect text:"Router#" exists

# the input line
type "show "
expect #1001 text "show "
```

Pasted lines and lines typed ahead follow one per 16 ms. Write `wait 50` before you check the later ones.

## Run a real shell: `ui.vt`

`ui.terminal` is a console your app fills itself. To run a program that expects a terminal (a shell, vim, top), use two
other parts together: `Command::spawn_pty` starts it in a pseudo terminal, `ui.vt` shows its screen and collects the keys
and the mouse for it.

```rust
// fields: screen: VtState (VtState::new(10_000) keeps 10,000 lines), pty: Option<Pty>, buf: Vec<u8>,
// queue: Vec<u8>, started: bool; const T_SEND: u32 = 1, a timer

// in frame: the screen fills its place; ids ID_VT .. ID_VT + 6
ui.next_size(-1, -1);
for ev in ui.vt(ID_VT, &mut self.screen, 0) {
    if let VtEv::Resize(cols, rows) = ev {
        match &mut self.pty {
            Some(p) => drop(p.resize(cols, rows)),
            // the first layout: now the size is known (later: the shell has ended)
            None if !self.started => {
                self.started = true;
                self.pty = Command { program: "bash", args: &[], cwd: None, env: &[] }.spawn_pty(cols, rows).ok();
            }
            None => {}
        }
    }
}
self.send(ui);

// in command: the program wrote something, or it ended
UIC_WAKE => {
    if let Some(p) = &mut self.pty {
        if p.read(&mut self.buf) { self.screen.write(&self.buf); self.buf.clear(); }
        if p.ended().is_some() { self.pty = None; }
    }
    self.send(ui);   // answers to the program's questions
    return true;
}
// there may be room for the rest now
UIC_TIMER if arg == T_SEND => {
    self.send(ui);
    return false;
}

// what goes to the program: keys, pasted text, the mouse, answers
fn send(&mut self, ui: &mut Ui) {
    self.queue.extend(self.screen.take_input());
    if let Some(p) = &mut self.pty {
        if let Ok(n) = p.write(&self.queue) { self.queue.drain(..n); }
        if !self.queue.is_empty() { ui.timer(T_SEND, 20); }   // the rest later
    } else {
        self.queue.clear();   // nobody is there to read it
    }
}
```

The pseudo terminal has a small thread of its own that wakes the window when there is output, so reading needs no timer.
Writing does: a program that is busy takes a long paste in pieces, and nothing wakes the window when there is room again.

> **Note:** The screen keeps every key while it has the focus: Tab, Esc, Ctrl+W, Alt+letter. Name the shortcuts that
> stay with your app in `VtState::app_key`; they run from your command table.

| Event | When it comes |
|---|---|
| `VtEv::Resize` | the grid changed, also at the first layout |
| `VtEv::Open` | Ctrl+click: the link there, or the line of text and the clicked place in it |
| `VtEv::Menu` | a right click |

The user selects with the mouse (a double click takes a word, a triple click a line), copies with Ctrl+Shift+C, pastes
with Ctrl+Shift+V, searches with Ctrl+F and scrolls with the wheel or Shift+PgUp. A program that asked for the mouse gets
it; Shift keeps it with the app.

Windows needs version 10 1809 or later for this, Android and the browser have no processes. `apps/JFCode/src/term.rs`
is a complete example.
