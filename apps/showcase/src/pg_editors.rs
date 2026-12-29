// pg_editors -- rich text, code, Markdown, terminal

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::kit::{row, Kit};
use ui::*;

/// DejaVu Sans Mono, also the font of the library's document view (its licence: licenses/)
static MONO: &[u8] = include_bytes!("../../../lib/doc_view/assets/DejaVuSansMono.ttf");

const FILES: [&str; 5] = ["counter.rs", "settings.json", "ocean.theme", "notes.md", "100,000 lines"];

const RUST: &str = r#"// A counter with undo. Every widget returns what happened to it in this frame.
use ui::*;

struct Counter {
    count: i32,
    history: History<i32>,
}

impl App for Counter {
    fn frame(&mut self, ui: &mut Ui) {
        ui.box_begin(0, BOX_V | pad(24), 12);
        ui.text(TS_TITLE, &format!("{} clicks", self.count));
        if ui.accent_button(ID_ADD, "Add one") & EV_ACT != 0 {
            let step = Snapshot::new("Add one", self.count, self.count + 1);
            self.history.apply(&mut self.count, Box::new(step));
        }
        // Ctrl+Z and Ctrl+Y, unless a text field has the keyboard
        match ui.undo_keys() {
            Some(true) => self.history.undo(&mut self.count),
            Some(false) => self.history.redo(&mut self.count),
            None => false,
        };
        ui.box_end();
    }

    fn command(&mut self, _ui: &mut Ui, id: u32, _arg: u32) -> bool {
        // TODO: save the count when the window closes
        id == CMD_SAVE
    }
}
"#;

const JSON: &str = r##"{
  "window": { "width": 1280, "height": 820, "maximized": false },
  "style": "winui",
  "theme": "system",
  "accent": "#0F7B8A",
  "languages": ["en", "de", "fr"],
  "textScale": 1.0,
  "recent": [
    { "path": "travel-plan.docx", "pinned": true },
    { "path": "budget.xlsx", "pinned": false }
  ]
}
"##;

const THEME: &str = r##"# A theme file: colours, corners and spacing over any style
[theme]
name = Ocean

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
"##;

const NOTES: &str = r##"# Release notes

The **viewer** on the right reads this text while you type.

## What it knows

- Headings, *emphasis*, ~~strikethrough~~ and `code`
- Lists with tasks:
  - [x] tables
  - [x] code blocks with highlighting
  - [ ] whatever you add next
- Links such as [jflib.org](https://jflib.org)

| Format | Reads | Writes |
|:-------|:-----:|:------:|
| PNG    | yes   | yes    |
| AVIF   | yes   | yes    |
| JXL    | yes   | yes    |

> A quotation stands a little apart.

```rust
fn main() {
    println!("Hello from a code block");
}
```

1. First this
2. then that
"##;

const HELP: &str = "\x1b[1mCommands\x1b[0m\n  help            this list\n  about           what this program is\n  ls [-l]         the files of this pretend folder\n  cat FILE        show a file (long ones page by page)\n  colors          the sixteen colours of the theme\n  ping HOST       five echo requests, Ctrl+C stops\n  echo TEXT       say it again\n  history         what was typed\n  clear           an empty screen\n\nTab completes, the arrow keys walk through the history, Ctrl+F searches.\n";
const COMMANDS: [&str; 9] = ["help", "about", "ls", "cat", "colors", "ping", "echo", "history", "clear"];
const FOLDER: [(&str, &str, &str); 4] = [("counter.rs", "1.1 kB", RUST), ("settings.json", "0.4 kB", JSON), ("ocean.theme", "0.3 kB", THEME), ("notes.md", "0.7 kB", NOTES)];

pub const TIMER_PING: u32 = 4;

pub struct S {
    rich: RichDoc,
    html: i32,
    // code
    file: i32,
    docs: [Option<CodeDoc>; 5],
    checked: u64,
    // markdown
    md: CodeDoc,
    view: MdViewState,
    // terminal
    con: TermState,
    /// a ping that runs: host, answers so far
    ping: Option<(String, u32)>,
}

impl Default for S {
    fn default() -> S {
        let mut con = TermState::new(4000);
        con.set_prompt("demo:~$ ");
        con.write_str("Welcome to a \x1b[1mpretend shell\x1b[0m. Type \x1b[32mhelp\x1b[0m and press Enter.\n\n");
        S { rich: letter(), html: 0, file: 0, docs: Default::default(), checked: u64::MAX, md: CodeDoc::from_text(NOTES), view: MdViewState::new(), con, ping: None }
    }
}

// the rich text the page starts with
fn letter() -> RichDoc {
    let plain = Fmt::default;
    let color = |c: u32| Fmt { color: c, ..Fmt::default() };
    RichDoc::from_paras(alloc::vec![
        Para::new().with("A weekend by the sea", plain()).attrs(RA_LEFT, LS_NONE, 0, PS_H1),
        Para::new()
            .with("This is a ", plain())
            .with("rich text editor", Fmt::bold())
            .with(" with ", plain())
            .with("formats", Fmt::italic())
            .with(", ", plain())
            .with("colours", color(0xFF00_78C8))
            .with(", ", plain())
            .with("highlights", Fmt { bg: 0xFFFF_E08A, color: 0xFF20_2020, ..Fmt::default() })
            .with(" and ", plain())
            .with("links", Fmt::link("https://jflib.org"))
            .with(". Everything can be undone.", plain()),
        Para::new().with("What to pack", plain()).attrs(RA_LEFT, LS_NONE, 0, PS_H2),
        Para::plain("A warm pullover").attrs(RA_LEFT, LS_BULLET, 0, PS_NORMAL),
        Para::plain("Sun cream").attrs(RA_LEFT, LS_BULLET, 0, PS_NORMAL),
        Para::plain("the good one, not the cheap one").attrs(RA_LEFT, LS_BULLET, 1, PS_NORMAL),
        Para::new().with("The plan", plain()).attrs(RA_LEFT, LS_NONE, 0, PS_H2),
        Para::plain("Take the early train").attrs(RA_LEFT, LS_NUMBER, 0, PS_NORMAL),
        Para::plain("Walk to the lighthouse").attrs(RA_LEFT, LS_NUMBER, 0, PS_NORMAL),
        Para::plain("Eat fish at the harbour").attrs(RA_LEFT, LS_NUMBER, 0, PS_NORMAL),
        Para::plain("The sea does not care what time it is.").attrs(RA_LEFT, LS_NONE, 0, PS_QUOTE),
        Para::new().with("See you on Friday", Fmt { size: 140, ..Fmt::default() }).attrs(RA_CENTER, LS_NONE, 0, PS_NORMAL),
    ])
}

// a long file for the last tab: 100,000 lines of plausible Rust
fn long_file() -> String {
    let mut s = String::with_capacity(4 << 20);
    for i in 0..12_500 {
        s.push_str(&format!("/// step {i} of a long calculation\npub fn step_{i}(x: f64) -> f64 {{\n    let k = {i}.0 * 0.5;\n    if x > k {{\n        return x - k; // still too large\n    }}\n    x * 1.5\n}}\n"));
    }
    s
}

impl S {
    pub fn init(&mut self, ui: &mut Ui) {
        let f = ui.text.load_mem(MONO, 0);
        if f >= 0 {
            ui.mono_font_set(f as u32);
        }
    }

    // ------------------------------------------------------------------ rich text

    pub fn rich(&mut self, ui: &mut Ui, kit: &mut Kit) {
        row(ui, 8, |ui| {
            ui.toggle_button(ui.id("html"), "Show HTML", &mut self.html);
            kit.code_button(ui, "rich.editor");
            let words = self.rich.text().split_whitespace().count();
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("{words} words"));
        });
        kit.code(ui, "rich.editor");
        let wide = kit.width >= 760;
        ui.next_size(-1, -1);
        ui.box_begin(0, if wide { BOX_H } else { BOX_V }, 12);
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V, 8);
        // <rich.editor>
        let ed = ui.id("editor");
        ui.richtext_toolbar(ui.id("tools"), ed, &mut self.rich, RTB_ALL);
        ui.next_size(-1, -1);
        ui.richtext(ed, &mut self.rich, 0);
        if let Some(url) = ui.richtext_link(ed) {
            ui.open_url(&url); // Ctrl+click on a link
        }
        // self.rich.to_json(), to_html() and to_plain() save it, from_html() reads it
        // </rich.editor>
        ui.box_end();
        if self.html != 0 {
            ui.next_size(-1, -1);
            ui.box_begin(0, BOX_V, 8);
            ui.text(TS_BODY_STRONG, "HTML");
            let mut html = self.rich.to_html().replace("</p>", "</p>\n").replace("</li>", "</li>\n").replace("</h1>", "</h1>\n").replace("</h2>", "</h2>\n");
            ui.next_size(-1, -1);
            ui.textbox(ui.id("source"), None, &mut html, 1 << 20 | TB_MULTI | TB_WRAP | TB_READONLY);
            ui.box_end();
        }
        ui.box_end();
    }

    // ------------------------------------------------------------------ code

    pub fn code(&mut self, ui: &mut Ui, kit: &mut Kit) {
        let mut turned = false;
        row(ui, 8, |ui| {
            turned = ui.segmented(ui.id("file"), &mut self.file, if kit.width >= 640 { &FILES } else { &FILES[..2] }) & EV_ACT != 0;
            kit.code_button(ui, "code.editor");
        });
        kit.code(ui, "code.editor");
        let k = self.file.clamp(0, 4) as usize;
        let doc = self.docs[k].get_or_insert_with(|| {
            let mut d = if k == 4 { CodeDoc::from_text(&long_file()) } else { CodeDoc::from_text(FOLDER[k].2) };
            d.set_fold_ranges(&folds(&d));
            d
        });
        if turned || self.checked != doc.revision() && k != 4 {
            // a stand-in for a compiler's messages: every TODO is worth a note
            let notes: Vec<Diag> = (0..if k == 4 { 0 } else { doc.line_count() })
                .filter_map(|i| doc.line(i).find("TODO").map(|c| Diag::new(i + 1, doc.col_of(i, c) + 1, doc.col_of(i, c) + 5, DIAG_WARNING, "Something is still to be done here")))
                .collect();
            doc.set_diagnostics(&notes);
            self.checked = doc.revision();
        }
        // <code.editor>
        let hl = Highlighter::for_name(["main.rs", "settings.json", "ocean.ini", "notes.md", "long.rs"][k]);
        let id = ui.id("editor");
        ui.next_size(-1, -1);
        ui.code_editor(id, doc, &hl, CE_MARKS | CE_FOLDS);
        let st = ui.code_status(id); // caret, matches of the search, messages
        // </code.editor>
        row(ui, 16, |ui| {
            ui.text(TS_CAPTION, &format!("Line {}, column {}", st.line, st.col));
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("{} lines, {}", i18n::fmt_int(st.lines as i64), hl.name()));
            if let Some(d) = ui.code_diag(id) {
                ui.text(TS_CAPTION, &d.msg);
            } else if kit.width >= 700 {
                ui.text(TS_CAPTION | TX_SECONDARY, "Ctrl+F finds, Ctrl+H replaces, Ctrl+/ comments, Alt and the arrows move lines.");
            }
        });
    }

    // ------------------------------------------------------------------ markdown

    pub fn markdown(&mut self, ui: &mut Ui, kit: &mut Kit) {
        row(ui, 8, |ui| {
            if ui.button(ui.id("reset"), "Start over") & EV_ACT != 0 {
                self.md = CodeDoc::from_text(NOTES);
            }
            kit.code_button(ui, "markdown.view");
        });
        kit.code(ui, "markdown.view");
        ui.next_size(-1, -1);
        ui.box_begin(0, if kit.width >= 640 { BOX_H } else { BOX_V }, 12);
        // <markdown.view>
        ui.next_size(-1, -1);
        ui.code_editor(ui.id("source"), &mut self.md, &Highlighter::for_name("notes.md"), CE_NO_GUTTER);
        ui.next_size(-1, -1);
        let ev = ui.markdown_view(ui.id("page"), &mut self.view, &self.md.text(), 0);
        if let Some(url) = ev.link {
            ui.open_url(&url);
        }
        // </markdown.view>
        ui.box_end();
    }

    // ------------------------------------------------------------------ terminal

    pub fn terminal(&mut self, ui: &mut Ui, kit: &mut Kit) {
        row(ui, 8, |ui| {
            for cmd in ["help", "ls -l", "colors", "ping example.com"] {
                if ui.button(ui.id(cmd), cmd) & EV_ACT != 0 && self.ping.is_none() {
                    self.con.write_str(&format!("demo:~$ {cmd}\n"));
                    self.run(ui, cmd);
                }
            }
            kit.code_button(ui, "terminal.console");
        });
        kit.code(ui, "terminal.console");
        // <terminal.console>
        ui.next_size(-1, -1);
        for ev in ui.terminal(ui.id("console"), &mut self.con, 0) {
            match ev {
                TermEv::Submit(line) => self.run(ui, &line), // write_str answers, with colours
                TermEv::Complete { line, caret } => {
                    let word = line[..caret].rsplit(' ').next().unwrap_or("");
                    let names = COMMANDS.iter().copied().chain(FOLDER.iter().map(|f| f.0));
                    let hits: Vec<&str> = names.filter(|n| n.starts_with(word)).collect();
                    let whole = if let [one] = hits[..] { format!("{}{one} ", &line[..caret - word.len()]) } else { line.clone() };
                    self.con.complete_reply(&whole, if hits.len() > 1 { &hits } else { &[] });
                }
                TermEv::Interrupt => self.stop(),
                _ => {}
            }
        }
        // </terminal.console>
    }

    fn run(&mut self, ui: &mut Ui, line: &str) {
        let mut words = line.split_whitespace();
        let Some(cmd) = words.next() else { return };
        let arg = words.next();
        let con = &mut self.con;
        match cmd {
            "help" => con.write_str(HELP),
            "about" => con.write_str(&format!("The \x1b[1mterminal widget\x1b[0m of JFLib {}: a scrollback, 16 colours, a pager,\ncompletion and history. Nothing here reaches your computer.\n", ui::VERSION)),
            "ls" => {
                for (name, size, _) in FOLDER {
                    if arg == Some("-l") {
                        con.write_str(&format!("-rw-r--r--  demo  {size:>7}  \x1b[36m{name}\x1b[0m\n"));
                    } else {
                        con.write_str(&format!("\x1b[36m{name}\x1b[0m  "));
                    }
                }
                if arg != Some("-l") {
                    con.write_str("\n");
                }
            }
            "cat" => match FOLDER.iter().find(|f| Some(f.0) == arg) {
                Some(f) => {
                    con.pager(true);
                    con.write_str(f.2);
                    con.pager(false);
                }
                None => con.write_str(&format!("\x1b[31mcat: {}: no such file\x1b[0m\n", arg.unwrap_or("(none)"))),
            },
            "colors" => {
                for base in [30, 90] {
                    for c in 0..8 {
                        con.write_str(&format!("\x1b[{}m ████ \x1b[0m", base + c));
                    }
                    con.write_str("\n");
                }
            }
            "ping" => {
                let host = String::from(arg.unwrap_or("example.com"));
                con.write_str(&format!("PING {host}: 56 data bytes\n"));
                con.set_mode(TM_BUSY);
                self.ping = Some((host, 0));
                ui.timer(TIMER_PING, 500);
            }
            "echo" => con.write_str(&format!("{}\n", line.trim().strip_prefix("echo").unwrap_or("").trim())),
            "history" => {
                let h: Vec<String> = con.history().iter().enumerate().map(|(i, l)| format!("{:>4}  {l}\n", i + 1)).collect();
                con.write_str(&h.concat());
            }
            "clear" => con.clear(),
            _ => con.write_str(&format!("\x1b[31m{cmd}: unknown command\x1b[0m, try \x1b[32mhelp\x1b[0m\n")),
        }
    }

    /// the next answer of a running ping (TIMER_PING)
    pub fn ping_tick(&mut self, ui: &mut Ui) {
        let Some((host, n)) = &mut self.ping else { return };
        *n += 1;
        let ms = 11 + (*n * 37) % 9;
        let line = format!("64 bytes from {host}: seq={n} time=\x1b[32m{ms} ms\x1b[0m\n");
        let done = *n >= 5;
        self.con.write_str(&line);
        if done {
            self.stop();
        } else {
            ui.timer(TIMER_PING, 500);
        }
    }

    fn stop(&mut self) {
        if let Some((host, n)) = self.ping.take() {
            self.con.write_str(&format!("--- {host}: {n} sent, {n} received, 0 % lost\n"));
            self.con.set_mode(TM_LINE);
        }
    }
}

// the line ranges of the { } blocks (0-based, first and last line)
fn folds(doc: &CodeDoc) -> Vec<(usize, usize)> {
    let (mut open, mut out) = (Vec::new(), Vec::new());
    for (i, l) in doc.lines().iter().enumerate() {
        if l.trim_end().ends_with(['{', '[']) {
            open.push(i);
        } else if l.trim_start().starts_with(['}', ']']) {
            if let Some(a) = open.pop() {
                out.push((a, i));
            }
        }
    }
    out.sort_unstable();
    out
}
