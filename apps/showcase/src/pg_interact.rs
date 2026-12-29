// pg_interact -- menus and flyouts, dialogs and messages, drag and drop

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::kit::{field, row, Kit};
use ui::*;

const CMD_NEW: u32 = 9100;
const CMD_OPEN: u32 = 9101;
const CMD_SAVE: u32 = 9102;
const CMD_CUT: u32 = 9103;
const CMD_COPY: u32 = 9104;
const CMD_PASTE: u32 = 9105;
const CMD_RULER: u32 = 9106;
const CMD_GUIDES: u32 = 9107;
const CMD_SMALL: u32 = 9110; // small, medium, large
const CMD_RENAME: u32 = 9113;
const CMD_REMOVE: u32 = 9114;
const CMD_FULL: u32 = 9115;

// <menus.table>
pub static CMDS: [Command; 9] = [
    //           id          label            icon          modifiers  key          state
    Command::new(CMD_NEW, "&New", IC_ADD, MOD_ALT, b'N' as u32, 0),
    Command::new(CMD_OPEN, "&Open…", IC_OPEN_FILE, MOD_CTRL, b'O' as u32, 0),
    Command::new(CMD_SAVE, "&Save", IC_SAVE, MOD_CTRL, b'S' as u32, 0),
    Command::new(CMD_CUT, "Cu&t", IC_CUT, 0, 0, 0),
    Command::new(CMD_COPY, "&Copy", IC_COPY, 0, 0, 0),
    Command::new(CMD_PASTE, "&Paste", IC_PASTE, 0, 0, CF_DISABLED),
    Command::new(CMD_RULER, "&Ruler", IC_RULER, 0, 0, CF_CHECKED),
    Command::new(CMD_GUIDES, "&Guides", 0, 0, 0, 0),
    Command::new(CMD_FULL, "Full screen", IC_FULL_SCREEN, 0, VK_F11, 0),
];
static BAR: [Mi; 3] = [Mi::Menu("&File", &FILE), Mi::Menu("&Edit", &EDIT), Mi::Menu("&View", &VIEW)];
static FILE: [Mi; 4] = [Mi::Cmd(CMD_NEW), Mi::Cmd(CMD_OPEN), Mi::Sep, Mi::Cmd(CMD_SAVE)];
static EDIT: [Mi; 3] = [Mi::Cmd(CMD_CUT), Mi::Cmd(CMD_COPY), Mi::Cmd(CMD_PASTE)];
static VIEW: [Mi; 6] = [Mi::Cmd(CMD_RULER), Mi::Cmd(CMD_GUIDES), Mi::Sep, Mi::Sub("&Icon size", &SIZES), Mi::Sep, Mi::Cmd(CMD_FULL)];
static SIZES: [Mi; 3] = [Mi::Item(CMD_SMALL, "Small", 0), Mi::Item(CMD_SMALL + 1, "Medium", 0), Mi::Item(CMD_SMALL + 2, "Large", 0)];
// </menus.table>
static CONTEXT: [Mi; 6] = [Mi::Cmd(CMD_CUT), Mi::Cmd(CMD_COPY), Mi::Cmd(CMD_PASTE), Mi::Sep, Mi::Item(CMD_RENAME, "Rename", IC_EDIT), Mi::Item(CMD_REMOVE, "Delete", IC_DELETE)];

const ID_DIALOG: u32 = 6000;
const ID_WINDOW: u32 = 6100;

/// the kind of a dragged card (the app's own)
const DT_CARD: u32 = DT_USER0;
const COLUMNS: [(&str, u32); 3] = [("To do", BADGE_NEUTRAL), ("In progress", BADGE_INFO), ("Done", BADGE_OK)];

struct Card {
    title: &'static str,
    text: &'static str,
    icon: u32,
}

const CARDS: [Card; 7] = [
    Card { title: "Sketch the start page", text: "Three rough ideas are enough.", icon: IC_PENCIL },
    Card { title: "Check the contrast", text: "Both themes, all seven styles.", icon: IC_CONTRAST },
    Card { title: "Write the tests", text: "One script for every page.", icon: IC_ACCEPT },
    Card { title: "Record a tour", text: "Two minutes, with captions.", icon: IC_PLAY },
    Card { title: "Translate the menus", text: "Seven languages so far.", icon: IC_GLOBE },
    Card { title: "Pick the icons", text: "The library brings its own.", icon: IC_SHAPES },
    Card { title: "Name the project", text: "Short and easy to say.", icon: IC_FLAG },
];

pub struct S {
    last: String,
    ruler: bool,
    guides: bool,
    // dialogs
    ask: Shared<i32>,
    answer: &'static str,
    tool: Shared<i32>,
    rect: Shared<WinRect>,
    size: i32,
    bars: [bool; 4],
    // the board: the cards of each column by index of CARDS
    board: [Vec<usize>; 3],
    /// a drop: card, column, place in it
    drop: Option<(usize, usize, usize)>,
    dropped: String,
}

impl Default for S {
    fn default() -> S {
        S {
            last: String::from("nothing yet"),
            ruler: true,
            guides: false,
            ask: Shared::new(0),
            answer: "none yet",
            tool: Shared::new(0),
            rect: Shared::new(WinRect::new(420, 220, 280, 0, 0)),
            size: 24,
            bars: [true; 4],
            board: [alloc::vec![0, 1, 2], alloc::vec![3, 4], alloc::vec![5, 6]],
            drop: None,
            dropped: String::from("nothing yet"),
        }
    }
}

impl S {
    pub fn menus(&mut self, ui: &mut Ui, kit: &mut Kit) {
        ui.cmd_state(CMD_RULER, if self.ruler { CF_CHECKED } else { 0 });
        ui.cmd_state(CMD_GUIDES, if self.guides { CF_CHECKED } else { 0 });

        kit.example(ui, "menus.table", "Menu bar", "Menus are tables. Icons, shortcuts, check marks and disabled rows come from the commands.", |ui| {
            ui.box_begin(0, BOX_V | BOX_LAYER, 0);
            ui.menubar(Some(&BAR));
            ui.box_end();
            ui.text(TS_BODY | TX_SECONDARY, &format!("Last command: {}", self.last));
        });

        kit.example(ui, "menus.context", "Context menu", "Right-click the field, or press the menu key while it has the focus.", |ui| {
            // <menus.context>
            row(ui, 12, |ui| {
                ui.next_size(280, 64);
                ui.button(ui.id("target"), "Right-click here");
                ui.context_menu(&CONTEXT);
            });
            // </menus.context>
        });

        kit.example(ui, "menus.flyout", "Flyout", "Any widgets in a popup that closes with a click beside it.", |ui| {
            // <menus.flyout>
            row(ui, 12, |ui| {
                let id = ui.id("options");
                ui.dropdown_button(id, "Brush options");
                if ui.flyout_begin(id, FL_BELOW) {
                    ui.box_begin(0, BOX_V | pad(8), 10);
                    field(ui, 220, &format!("Size: {} px", self.size), |ui| {
                        ui.slider(ui.id("size"), &mut self.size, &Range::new(1, 80, 1, 0));
                    });
                    let mut on = self.guides as i32;
                    ui.checkbox(ui.id("guides"), "Snap to guides", &mut on);
                    self.guides = on != 0;
                    ui.box_end();
                }
                ui.flyout_end();
                ui.text(TS_BODY | TX_SECONDARY, &format!("{} px", self.size));
            });
            // </menus.flyout>
        });

        kit.example(ui, "menus.tooltip", "Tooltips", "Rest the pointer on a button.", |ui| {
            // <menus.tooltip>
            row(ui, 8, |ui| {
                ui.button(ui.id("tip"), "Hover me");
                ui.tooltip("A short explanation of what happens on a click");
                ui.icon_button(ui.id("star"), IC_STAR, "Add to favourites"); // the label is the tooltip
                ui.cmd_button(CMD_SAVE, 0); // with the command's shortcut
            });
            // </menus.tooltip>
        });
    }

    pub fn dialogs(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "dialogs.ask", "Dialog", "Modal, with the default button under Enter and the way out under Esc.", |ui| {
            row(ui, 12, |ui| {
                if ui.accent_button(ui.id("open"), "Close the document…") & EV_ACT != 0 {
                    self.ask.set(1);
                }
                ui.text(TS_BODY | TX_SECONDARY, &format!("Answer: {}", self.answer));
            });
        });

        kit.example(ui, "dialogs.toast", "Toasts", "Short messages that leave by themselves.", |ui| {
            // <dialogs.toast>
            row(ui, 8, |ui| {
                for (kind, name, text) in [
                    (IB_INFO, "Info", "A new version is ready."),
                    (IB_SUCCESS, "Success", "All 24 files were copied."),
                    (IB_WARNING, "Warning", "The battery is almost empty."),
                    (IB_ERROR, "Error", "The server does not answer."),
                ] {
                    if ui.button(ui.id(name), name) & EV_ACT != 0 {
                        ui.toast(kind, name, text, 0); // 0: the usual time
                    }
                }
            });
            // </dialogs.toast>
        });

        kit.example(ui, "dialogs.infobar", "Info bars", "Messages that stay in the page until they are closed.", |ui| {
            // <dialogs.infobar>
            let bars = [
                (IB_INFO, "Read only", "Someone else has this file open."),
                (IB_SUCCESS, "Saved", "Your changes are safe."),
                (IB_WARNING, "Almost full", "93 % of the disk is in use."),
                (IB_ERROR, "Not sent", "Check the connection and try again."),
            ];
            for (i, (kind, title, text)) in bars.into_iter().enumerate() {
                if self.bars[i] && ui.infobar(ui.id(title), kind, title, text) & EV_ACT != 0 {
                    self.bars[i] = false;
                }
            }
            if !self.bars.contains(&true) {
                row(ui, 0, |ui| {
                    if ui.button(ui.id("again"), "Show them again") & EV_ACT != 0 {
                        self.bars = [true; 4];
                    }
                });
            }
            // </dialogs.infobar>
        });

        kit.example(ui, "dialogs.window", "Tool window", "A window of its own beside the main one.", |ui| {
            row(ui, 12, |ui| {
                let mut on = self.tool.get();
                if ui.toggle_button(ui.id("tool"), "Brush window", &mut on) & EV_ACT != 0 {
                    self.tool.set(on);
                }
                ui.text(TS_BODY | TX_SECONDARY, &format!("Brush: {} px", self.size));
            });
        });

        kit.example(ui, "dialogs.empty", "Empty state", "What a list says before it has anything to show.", |ui| {
            // <dialogs.empty>
            ui.next_size(-1, 170);
            ui.box_begin(0, BOX_V | BOX_LAYER | BOX_CENTER | BOX_XCENTER | pad(12), 12);
            ui.empty_state(IC_MAIL, "No messages", "New messages appear here as soon as they arrive.");
            ui.box_end();
            // </dialogs.empty>
        });
    }

    /// dialogs and windows: at the end of the frame, over everything else
    pub fn over(&mut self, ui: &mut Ui) {
        // <dialogs.ask>
        let open = self.ask.clone(); // Shared<i32>: Esc and the buttons clear it
        if ui.dialog_begin(ID_DIALOG, "Save the changes?", &open) {
            ui.text(TS_BODY | TX_WRAP, "The document “Travel plan” has changes that are not saved yet.");
            match ui.dialog_buttons(Some("Save"), Some("Don't save"), Some("Cancel")) {
                DLG_PRIMARY => self.answer = "save",
                DLG_SECONDARY => self.answer = "don't save",
                DLG_CLOSE => self.answer = "cancel",
                _ => {}
            }
        }
        ui.dialog_end();
        // </dialogs.ask>
        // <dialogs.window>
        let (open, rect) = (self.tool.clone(), self.rect.clone());
        if ui.window_begin(ID_WINDOW, "Brush", Some(&open), WF_TOOL | WF_AUTOHEIGHT, Some(&rect)) {
            ui.box_begin(0, BOX_V | PAD_12, 8);
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("Size: {} px", self.size));
            ui.next_size(-1, 0);
            ui.slider(ID_WINDOW + 1, &mut self.size, &Range::new(1, 80, 1, 0));
            ui.box_end();
        }
        ui.window_end();
        // </dialogs.window>
    }

    pub fn command(&mut self, ui: &mut Ui, id: u32, _arg: u32) -> bool {
        self.last = match id {
            CMD_NEW => "New".into(),
            CMD_OPEN => "Open".into(),
            CMD_SAVE => "Save".into(),
            CMD_CUT => "Cut".into(),
            CMD_COPY => "Copy".into(),
            CMD_PASTE => "Paste".into(),
            CMD_RENAME => "Rename".into(),
            CMD_REMOVE => "Delete".into(),
            CMD_SMALL..=9112 => format!("Icon size {}", ["small", "medium", "large"][(id - CMD_SMALL) as usize]),
            CMD_RULER => {
                self.ruler = !self.ruler;
                "Ruler".into()
            }
            CMD_GUIDES => {
                self.guides = !self.guides;
                "Guides".into()
            }
            CMD_FULL => {
                let on = ui.window_state(0) & UWS_FULLSCREEN == 0;
                ui.window_fullscreen(0, on);
                "Full screen".into()
            }
            _ => return false,
        };
        true
    }

    // ------------------------------------------------------------------ drag and drop

    pub fn drag_drop(&mut self, ui: &mut Ui, kit: &mut Kit) {
        let narrow = kit.width < 620;
        kit.example(ui, "drop.board", "A board", "Drag a card to another column or to another place in its own. Esc puts it back.", |ui| {
            ui.box_begin(0, if narrow { BOX_V } else { BOX_H }, 12);
            for c in 0..COLUMNS.len() {
                self.column(ui, c);
            }
            ui.box_end();
            // the drop is applied after the cards were drawn, then the pass runs again
            if let Some((card, to, mut at)) = self.drop.take() {
                for (c, col) in self.board.iter_mut().enumerate() {
                    if let Some(i) = col.iter().position(|&x| x == card) {
                        col.remove(i);
                        if c == to && i < at {
                            at -= 1;
                        }
                    }
                }
                let col = &mut self.board[to];
                col.insert(at.min(col.len()), card);
                ui.repass();
            }
        });
        kit.example(ui, "drop.text", "From other programs", "On the desktop, text, files, links and pictures also travel to and from other programs.", |ui| {
            // <drop.text>
            ui.next_size(-1, 84);
            ui.box_begin(ui.id("zone"), BOX_V | BOX_LAYER | BOX_CENTER | BOX_XCENTER | pad(12), 4);
            if ui.drop_target(ui.id("zone"), DT_FILES | DT_TEXT | DT_URL) == DS_DROP {
                let d = ui.drop_data();
                self.dropped = match (&d.text, d.files.len()) {
                    (_, n) if n > 0 => format!("{n} file(s)"),
                    (Some(t), _) => t.chars().take(60).collect(),
                    _ => String::from("a link"),
                };
            }
            ui.text(TS_BODY_STRONG, "Drop a file, a link or a card here");
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("Last: {}", self.dropped));
            ui.box_end();
            // </drop.text>
        });
    }

    // <drop.board>
    fn column(&mut self, ui: &mut Ui, c: usize) {
        let (name, kind) = COLUMNS[c];
        ui.id_push_str(name);
        ui.next_size(-1, 0);
        ui.box_begin(ui.id("column"), BOX_V | BOX_LAYER | pad(10), 8);
        let dropped = ui.drop_target(ui.id("column"), DT_CARD) == DS_DROP;
        ui.badge(kind, &format!("{name}  {}", self.board[c].len()));
        let mut middles = Vec::new();
        for &k in &self.board[c] {
            let card = &CARDS[k];
            let id = ui.id_n(k as u32);
            ui.next_size(-1, 0);
            let ev = ui.action_card(id, card.title, &CardDesc { title: card.title, text: card.text, icon: card.icon, ..CardDesc::default() });
            let r = ui.last_rect();
            middles.push(r[1] + r[3] / 2);
            if ui.drag_source(id, ev) == DS_START {
                let mut d = DragData::of_app(DT_CARD, &[k as u8]);
                d.label = String::from(card.title);
                d.text = Some(String::from(card.title)); // what other programs take
                ui.drag_set(d);
            }
        }
        if dropped {
            let y = ui.drop_pos_px().1;
            let at = middles.iter().filter(|m| **m < y).count();
            self.drop = ui.drop_data().bytes.first().map(|k| (*k as usize, c, at));
        }
        ui.spacer(24);
        ui.box_end();
        ui.id_pop();
    }
    // </drop.board>
}
