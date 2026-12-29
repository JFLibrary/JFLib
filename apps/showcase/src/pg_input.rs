// pg_input -- text input, typography, icons

use alloc::format;
use alloc::string::String;

use crate::kit::{field, row, Kit};
use ui::*;

const LOREM: &str = "Text wraps where the Unicode rules allow it: after spaces and hyphens, never inside a number such as 3,141.59 and never before a closing bracket (like this one).";

pub struct S {
    name: String,
    mail: String,
    pass: String,
    query: String,
    amount: i32,
    price: f64,
    notes: String,
    form: (String, String, i32),
    sent: i32,
    wrap: i32,
    // icons
    find: String,
    size: i32,
    copied: String,
}

impl Default for S {
    fn default() -> S {
        S {
            name: String::new(),
            mail: String::new(),
            pass: String::from("correct horse"),
            query: String::new(),
            amount: 3,
            price: 12.5,
            notes: String::from("Several lines, with undo, a selection, the clipboard and input methods.\n\nWords wrap at the width of the box; a double click selects one."),
            form: (String::new(), String::new(), 0),
            sent: 0,
            wrap: 320,
            find: String::new(),
            size: 24,
            copied: String::new(),
        }
    }
}

impl S {
    pub fn text(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "text.boxes", "Text boxes", "With a placeholder, as a password, and for searching.", |ui| {
            // <text.boxes>
            row(ui, 16, |ui| {
                field(ui, 220, "Name", |ui| {
                    ui.next_size(-1, 0);
                    ui.textbox(ui.id("name"), Some("Ada Lovelace"), &mut self.name, 64);
                });
                field(ui, 220, "Password", |ui| {
                    ui.next_size(-1, 0);
                    ui.textbox(ui.id("pass"), None, &mut self.pass, 64 | TB_PASSWORD);
                });
                field(ui, 220, "Search", |ui| {
                    ui.next_size(-1, 0);
                    ui.textbox_icon(ui.id("find"), IC_SEARCH, Some("Files and folders"), &mut self.query, 64);
                });
            });
            if !self.name.is_empty() {
                ui.text(TS_BODY, &format!("Hello, {}.", self.name));
            }
            // </text.boxes>
        });

        kit.example(ui, "text.numbers", "Number boxes", "Arrow keys step the value; the text follows the user's decimal separator.", |ui| {
            // <text.numbers>
            row(ui, 16, |ui| {
                field(ui, 140, "Pieces", |ui| {
                    ui.number_box(ui.id("pieces"), &mut self.amount, &Range::new(1, 99, 1, 0));
                });
                field(ui, 140, "Price", |ui| {
                    ui.number_box_f(ui.id("price"), &mut self.price, &RangeF::new(0.0, 999.0, 0.5, 2, 0));
                });
                ui.text(TS_BODY_STRONG, &format!("Total: {:.2}", self.amount as f64 * self.price));
            });
            // </text.numbers>
        });

        kit.example(ui, "text.multi", "Several lines", "Up to 8 MB in one field. The rich text and code editors have pages of their own.", |ui| {
            // <text.multi>
            ui.next_size(-1, 130);
            ui.textbox(ui.id("notes"), None, &mut self.notes, 4096 | TB_MULTI | TB_WRAP);
            let words = self.notes.split_whitespace().count();
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("{words} words, {} characters", self.notes.chars().count()));
            // </text.multi>
        });

        kit.example(ui, "text.form", "A form", "A grid box lines up labels and fields. The button waits until the input makes sense.", |ui| {
            // <text.form>
            let (who, message, copy) = &mut self.form;
            let ok = !who.trim().is_empty() && self.mail.contains('@') && !message.trim().is_empty();
            ui.next_size(460, 0);
            ui.gridbox_begin(0, &[0, -1], 0, 10);
            ui.text(TS_BODY, "Name");
            ui.textbox(ui.id("who"), None, who, 64);
            ui.text(TS_BODY, "E-mail");
            ui.textbox(ui.id("mail"), Some("name@example.com"), &mut self.mail, 128);
            ui.next_align(AL_DEFAULT, AL_START);
            ui.text(TS_BODY, "Message");
            ui.next_size(0, 84);
            ui.textbox(ui.id("message"), None, message, 2048 | TB_MULTI | TB_WRAP);
            ui.next_cell(1, 3);
            ui.checkbox(ui.id("copy"), "Send me a copy", copy);
            ui.next_cell(1, 4);
            ui.next_align(AL_START, AL_DEFAULT);
            ui.next_flags(if ok { 0 } else { ST_DISABLED });
            if ui.accent_button(ui.id("send"), "Send message") & EV_ACT != 0 {
                self.sent += 1;
                message.clear();
            }
            ui.gridbox_end();
            if self.sent > 0 {
                ui.infobar(ui.id("sent"), IB_SUCCESS, "Message sent", "Only in this demo: nothing left your computer.");
            }
            // </text.form>
        });
    }

    pub fn typography(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "type.ramp", "The type ramp", "Seven text styles; fonts and sizes come from the active style.", |ui| {
            // <type.ramp>
            for (ts, name) in [(TS_DISPLAY, "Display"), (TS_TITLE_LARGE, "Title large"), (TS_TITLE, "Title"), (TS_SUBTITLE, "Subtitle"), (TS_BODY_STRONG, "Body strong"), (TS_BODY, "Body"), (TS_CAPTION, "Caption")] {
                ui.text(ts, name);
            }
            // </type.ramp>
        });

        kit.example(ui, "type.colors", "Emphasis", "Three levels of text colour, the accent, and a link.", |ui| {
            // <type.colors>
            row(ui, 20, |ui| {
                ui.text(TS_BODY, "Primary");
                ui.text(TS_BODY | TX_SECONDARY, "Secondary");
                ui.text(TS_BODY | TX_TERTIARY, "Tertiary");
                ui.text(TS_BODY | TX_ACCENT, "Accent");
                if ui.link(ui.id("link"), "A link to jflib.org", TS_BODY) & EV_ACT != 0 {
                    ui.open_url("https://jflib.org/");
                }
            });
            // </type.colors>
        });

        let most = kit.width - 36;
        kit.example(ui, "type.wrap", "Wrapping", "Drag the slider: the lines break anew and the card grows with them.", |ui| {
            // <type.wrap>
            ui.next_size(260, 0);
            ui.slider(ui.id("width"), &mut self.wrap, &Range::new(140, 700, 1, 0));
            row(ui, 0, |ui| {
                ui.next_size(self.wrap.min(most), 0);
                ui.box_begin(0, BOX_V | BOX_LAYER | pad(12), 8);
                ui.text(TS_BODY | TX_WRAP, LOREM);
                ui.text(TS_CAPTION | TX_WRAP | TX_SECONDARY | TX_CENTER, "Centred, also over more than one line when the box is narrow.");
                ui.text(TS_BODY | TX_ELLIPSIS, "One line only, cut with an ellipsis where it ends.");
                ui.box_end();
            });
            // </type.wrap>
        });

        kit.example(ui, "type.scripts", "Accents and more", "Letters with accents, ligatures and typographic marks from the built-in fonts.", |ui| {
            // <type.scripts>
            for s in ["Příliš žluťoučký kůň", "Zażółć gęślą jaźń", "¿Dónde está el pingüino?", "L’été où nœuds et cœurs battaient", "Größe, Straße, Übermut"] {
                ui.text(TS_BODY, s);
            }
            // </type.scripts>
        });
    }

    pub fn icons(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "icons.all", "Icon browser", "Named constants, drawn by the active style. jfOffice, BackupCraft and NetLab bring sets of their own; what a set lacks shows as a page.", |ui| {
            // <icons.all>
            row(ui, 16, |ui| {
                ui.next_size(240, 0);
                ui.textbox_icon(ui.id("find"), IC_SEARCH, Some("Find an icon"), &mut self.find, 32);
                field(ui, 160, &format!("Size: {}", self.size), |ui| {
                    ui.slider(ui.id("px"), &mut self.size, &Range::new(16, 48, 4, 0));
                });
                if !self.copied.is_empty() {
                    ui.badge(BADGE_OK, &format!("Copied {}", self.copied));
                }
            });
            let want = self.find.trim().to_uppercase().replace(' ', "_");
            ui.box_begin(0, BOX_H | BOX_WRAP, 6);
            for (i, (name, icon)) in ICONS.iter().enumerate().filter(|(_, x)| x.0.contains(want.as_str())) {
                let s = self.size + 28;
                ui.next_size(s, s);
                ui.box_begin(0, BOX_V, 0);
                let r = ui.box_rect();
                ui.next_size(-1, -1);
                ui.next_flags(ST_SUBTLE);
                if ui.button(ui.id_n(i as u32), "") & EV_ACT != 0 {
                    self.copied = format!("IC_{name}");
                    ui.clip_set(CLIP_TEXT, self.copied.as_bytes());
                }
                ui.tooltip(&format!("IC_{name}"));
                let px = ui.dp(self.size);
                ui.draw_color(ui.color(T_TEXT));
                ui.draw_icon(*icon, r[0] + (r[2] - px) / 2, r[1] + (r[3] - px) / 2, px << 8);
                ui.box_end();
            }
            ui.box_end();
            // </icons.all>
        });
    }
}

macro_rules! icons {
    ($($name:ident $icon:ident),* $(,)?) => { &[$((stringify!($name), $icon)),*] };
}

/// the icons every style draws (ui::keys)
static ICONS: &[(&str, u32)] = icons![
    HOME IC_HOME, MENU IC_MENU, SEARCH IC_SEARCH, SETTINGS IC_SETTINGS, ADD IC_ADD, REMOVE IC_REMOVE, CANCEL IC_CANCEL, ACCEPT IC_ACCEPT,
    MORE IC_MORE, EDIT IC_EDIT, DELETE IC_DELETE, SAVE IC_SAVE, SAVE_AS IC_SAVE_AS, OPEN_FILE IC_OPEN_FILE, DOCUMENT IC_DOCUMENT, FOLDER IC_FOLDER,
    FOLDER_OPEN IC_FOLDER_OPEN, NEW_FOLDER IC_NEW_FOLDER, DOWNLOAD IC_DOWNLOAD, UPLOAD IC_UPLOAD, PRINT IC_PRINT, SHARE IC_SHARE, LINK IC_LINK, MAIL IC_MAIL,
    COPY IC_COPY, CUT IC_CUT, PASTE IC_PASTE, UNDO IC_UNDO, REDO IC_REDO, REFRESH IC_REFRESH, BACK IC_BACK, FORWARD IC_FORWARD,
    UP IC_UP, DOWN IC_DOWN, CHEV_LEFT IC_CHEV_LEFT, CHEV_RIGHT IC_CHEV_RIGHT, CHEV_UP IC_CHEV_UP, CHEV_DOWN IC_CHEV_DOWN, PLAY IC_PLAY, PAUSE IC_PAUSE,
    STOP IC_STOP, RECORD IC_RECORD, PREVIOUS IC_PREVIOUS, NEXT IC_NEXT, VOLUME IC_VOLUME, BELL IC_BELL, FLAG IC_FLAG, PIN IC_PIN,
    STAR IC_STAR, STAR_FILL IC_STAR_FILL, HEART IC_HEART, HEART_FILL IC_HEART_FILL, INFO IC_INFO, WARNING IC_WARNING, ERROR IC_ERROR, HELP IC_HELP,
    LOCK IC_LOCK, UNLOCK IC_UNLOCK, PERSON IC_PERSON, GLOBE IC_GLOBE, CALENDAR IC_CALENDAR, HISTORY IC_HISTORY, RECENT IC_RECENT, CALCULATOR IC_CALCULATOR,
    BOLD IC_BOLD, ITALIC IC_ITALIC, UNDERLINE IC_UNDERLINE, STRIKETHROUGH IC_STRIKETHROUGH, FONT IC_FONT, FONT_SIZE IC_FONT_SIZE, FONT_COLOR IC_FONT_COLOR, HIGHLIGHT IC_HIGHLIGHT,
    ALIGN_LEFT IC_ALIGN_LEFT, ALIGN_CENTER IC_ALIGN_CENTER, ALIGN_RIGHT IC_ALIGN_RIGHT, BULLETED_LIST IC_BULLETED_LIST, SORT IC_SORT, FILTER IC_FILTER, GRID IC_GRID, VIEW IC_VIEW,
    PENCIL IC_PENCIL, BRUSH IC_BRUSH, CRAYON IC_CRAYON, CALLIGRAPHY_PEN IC_CALLIGRAPHY_PEN, ERASER IC_ERASER, DROP IC_DROP, EYEDROPPER IC_EYEDROPPER, COLOR IC_COLOR,
    SHAPES IC_SHAPES, DIAMOND IC_DIAMOND, CURVE IC_CURVE, LINE IC_LINE, LASSO IC_LASSO, SELECT_RECT IC_SELECT_RECT, MAGIC_SELECT IC_MAGIC_SELECT, CROP IC_CROP,
    ROTATE_CW IC_ROTATE_CW, ROTATE_CCW IC_ROTATE_CCW, RESIZE IC_RESIZE, MOVE IC_MOVE, LAYERS IC_LAYERS, IMAGE IC_IMAGE, PICTURES IC_PICTURES, PHOTO IC_PHOTO,
    ZOOM_IN IC_ZOOM_IN, ZOOM_OUT IC_ZOOM_OUT, FIT_PAGE IC_FIT_PAGE, FULL_SCREEN IC_FULL_SCREEN, BRIGHTNESS IC_BRIGHTNESS, CONTRAST IC_CONTRAST, SLIDERS IC_SLIDERS, HIDE IC_HIDE,
    POWER IC_POWER, SHUFFLE IC_SHUFFLE, SWITCH IC_SWITCH, SCAN IC_SCAN, RULER IC_RULER, LIGHTBULB IC_LIGHTBULB, REPAIR IC_REPAIR, DEV_TOOLS IC_DEV_TOOLS,
];
