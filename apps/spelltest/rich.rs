// rich -- (JD20) spelltest --rich: a rich-text editor with RT_SPELL (ui/edit_spell.rs) for
// tests/rich.uis.  The text has a German paragraph with an English run (Fmt::lang "en-US") and a
// paragraph with a word written twice and a word in UPPER CASE; each run is checked in its
// language (headless: de_TEST and en_TEST of app://hunspell).  "Wie Office prüfen" switches the
// exceptions (spell::Opts::office: UPPER words skipped, repeated words marked); "Englisch" marks
// the selection as English (RichDoc::set_lang).  The status lines: the marks of the editor
// (spell_errors: byte ranges into doc.text()) and the state of both checkers.

use alloc::string::String;
use alloc::vec::Vec;

use spell::Opts;
use ui::*;
use ui::i18n::{t, tf};

pub const ID_EDITOR: u32 = 300;
const ID_OFFICE: u32 = 310;
const ID_ENGLISH: u32 = 311;

pub const DESC: AppDesc = AppDesc { title: "JFLib Rechtschreibung im Editor", flags: AF_RESIZABLE, w: 640, h: 420, min_w: 360, min_h: 300, ..AppDesc::NONE }; // i18n

pub struct Rich {
    doc: RichDoc,
    office: i32,
}

impl Default for Rich {
    fn default() -> Rich {
        let en = Fmt { lang: String::from("en-US"), ..Fmt::default() };
        let p1 = Para::new().with("Heute ist die Arbit sehr gut. ", Fmt::default()).with("This is a mistak.", en);
        let p2 = Para::plain("Das Haus Haus ist ABC.");
        Rich { doc: RichDoc::from_paras(alloc::vec![p1, p2]), office: 0 }
    }
}

fn state_name(s: u32) -> &'static str {
    match s {
        SPELL_LOADING => t("lädt"),
        SPELL_READY => t("bereit"),
        SPELL_NONE => t("kein Wörterbuch"),
        _ => t("aus"),
    }
}

impl App for Rich {
    fn init(&mut self, ui: &mut Ui) -> bool {
        ui.spell_language("de");
        true
    }

    fn frame(&mut self, ui: &mut Ui) {
        ui.box_begin(0, BOX_V | pad(16), 8);
        ui.box_begin(0, BOX_H, 8);
        if ui.checkbox(ID_OFFICE, t("Wie Office prüfen"), &mut self.office) & EV_ACT != 0 {
            ui.spell_options(if self.office != 0 { Opts::office() } else { Opts::default() });
        }
        if ui.button(ID_ENGLISH, t("Englisch")) & EV_ACT != 0 {
            self.doc.set_lang("en-US");
        }
        ui.box_end();
        ui.next_size(-1, 160);
        ui.richtext(ID_EDITOR, &mut self.doc, RT_SPELL);
        let text = self.doc.text();
        let marks: Vec<&str> = ui.spell_errors(ID_EDITOR).iter().filter_map(|&(a, b)| text.get(a..b)).collect();
        let words = if marks.is_empty() { String::from("-") } else { marks.join(", ") };
        ui.text(TS_CAPTION, &tf("Fehler Editor: {}", &[&words]));
        let (de, en) = (ui.spell_state(), ui.spell_state_for("en-US"));
        ui.text(TS_CAPTION, &tf("Deutsch: {}, Englisch: {}", &[state_name(de), state_name(en)]));
        ui.box_end();
    }
}
