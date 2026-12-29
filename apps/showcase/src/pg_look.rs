// pg_look -- styles and themes, languages and regions, accessibility

use alloc::format;
use alloc::string::String;

use crate::kit::{field, row, Kit};
use crate::{accent_row, Shared2, ACCENTS, STYLES};
use datetime::Civil;
use ui::theme::{Radius, Theme, THEME_DARK, THEME_LIGHT};
use ui::*;

const LANGS: [(&str, &str); 7] = [("en", "English"), ("de", "Deutsch"), ("fr", "Français"), ("es", "Español"), ("it", "Italiano"), ("nl", "Nederlands"), ("pl", "Polski")];
const REGIONS: [(&str, &str); 6] = [("en-US", "United States"), ("en-GB", "United Kingdom"), ("de-DE", "Germany"), ("fr-FR", "France"), ("pl-PL", "Poland"), ("sv-SE", "Sweden")];

pub struct S {
    radius: i32,
    spacing: i32,
    height: i32,
    themed: bool,
    preset: i32,
    lang: i32,
    date: (i32, u32, u32),
    files: i32,
    rtl: i32,
    scale: i32,
    contrast: i32,
    calm: i32,
    demo: (i32, i32, i32, String),
}

impl Default for S {
    fn default() -> S {
        S { radius: 4, spacing: 100, height: 32, themed: false, preset: -1, lang: 0, date: (2026, 10, 14), files: 3, rtl: 0, scale: 100, contrast: 0, calm: 0, demo: (1, 1, 55, String::new()) }
    }
}

impl S {
    pub fn styles(&mut self, ui: &mut Ui, kit: &mut Kit, sh: &mut Shared2) {
        let cols = (kit.width / 170).clamp(2, 7) as usize;
        kit.example(ui, "look.style", "Seven linked styles", "A style draws every widget and brings its fonts and icons. Switching takes one call.", |ui| {
            // <look.style>
            // once: ui.styles_add(&[&style_winui::STYLE, &style_macos::STYLE, ...]);
            ui.gridbox_begin(0, &[-1; 7][..cols], 0, 8);
            for (name, label) in STYLES {
                ui.next_flags(if ui.style_name() == name { ST_CHECKED } else { 0 });
                ui.next_size(-1, 0);
                if ui.action_card(ui.id(name), label, &CardDesc { title: label, icon: IC_BRUSH, ..CardDesc::default() }) & EV_ACT != 0 {
                    ui.set_style(name);
                }
            }
            ui.gridbox_end();
            // </look.style>
        });

        kit.example(ui, "look.theme", "Light, dark, accent", "The accent's lighter and darker shades are worked out for you.", |ui| {
            // <look.theme>
            row(ui, 20, |ui| {
                let mut dark = ui.theme_dark() as i32;
                if ui.segmented(ui.id("mode"), &mut dark, &["Light", "Dark"]) & EV_ACT != 0 {
                    ui.theme_set(dark as u32); // 2 follows the system
                }
                accent_row(ui, sh, ui.id("accents")); // ui.accent_set(0x1E8E4A)
                ui.text(TS_BODY | TX_SECONDARY, ACCENTS[sh.accent].1);
            });
            // </look.theme>
        });

        kit.example(ui, "look.metrics", "Corners, spacing, height", "A theme lays its own values over the style. It can also come from a small text file.", |ui| {
            // <look.metrics>
            let mut changed = false;
            row(ui, 24, |ui| {
                field(ui, 200, &format!("Corners: {} px", self.radius), |ui| {
                    changed |= ui.slider(ui.id("radius"), &mut self.radius, &Range::new(0, 16, 1, 0)) & EV_ACT != 0;
                });
                field(ui, 200, &format!("Spacing: {} %", self.spacing), |ui| {
                    changed |= ui.slider(ui.id("spacing"), &mut self.spacing, &Range::new(60, 160, 10, 0)) & EV_ACT != 0;
                });
                field(ui, 200, &format!("Control height: {} px", self.height), |ui| {
                    changed |= ui.slider(ui.id("height"), &mut self.height, &Range::new(24, 48, 2, 0)) & EV_ACT != 0;
                });
            });
            if changed {
                let theme = Theme {
                    name: String::from("Mine"),
                    radius: Some(Radius::Dip(self.radius as u16)),
                    spacing: self.spacing as u16,
                    control_height: self.height as u16,
                    ..ui.app_theme().cloned().unwrap_or_default()
                };
                self.themed = ui.set_theme(&theme).is_ok();
            }
            // </look.metrics>
            row(ui, 8, |ui| {
                for (i, name) in ["Ocean", "Paper", "Forest"].iter().enumerate() {
                    ui.next_flags(if self.preset == i as i32 { ST_CHECKED } else { 0 });
                    if ui.button(ui.id(name), name) & EV_ACT != 0 {
                        self.preset = i as i32;
                        self.themed = ui.set_theme(&preset(i)).is_ok();
                    }
                }
                ui.next_flags(if self.themed { 0 } else { ST_DISABLED });
                if ui.button(ui.id("reset"), "Back to the style") & EV_ACT != 0 {
                    ui.clear_theme();
                    (self.radius, self.spacing, self.height, self.themed, self.preset) = (4, 100, 32, false, -1);
                }
            });
        });

        let (check, pick, level, name) = &mut self.demo;
        kit.example(ui, "look.preview", "Preview", "The usual suspects, side by side.", |ui| {
            // <look.preview>
            row(ui, 12, |ui| {
                ui.accent_button(ui.id("ok"), "OK");
                ui.button(ui.id("cancel"), "Cancel");
                ui.next_flags(ST_DISABLED);
                ui.button(ui.id("off"), "Disabled");
                ui.checkbox(ui.id("check"), "Check box", check);
                ui.radio(ui.id("a"), "One", pick, 1);
                ui.radio(ui.id("b"), "Two", pick, 2);
                ui.switch(ui.id("switch"), "Switch", check);
            });
            row(ui, 16, |ui| {
                ui.next_size(200, 0);
                ui.textbox(ui.id("name"), Some("Text box"), name, 64);
                ui.next_size(180, 0);
                ui.slider(ui.id("level"), level, &Range::new(0, 100, 1, 0));
                ui.next_size(140, 0);
                ui.progress(9, *level, 100);
                ui.badge(BADGE_OK, "Done");
                ui.badge(BADGE_WARN, "Late");
            });
            // </look.preview>
        });
    }

    pub fn languages(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "language.texts", "Texts of the library", "Calendars, file dialogs, menus of text boxes and shortcut names come translated. Try the date picker.", |ui| {
            // <language.texts>
            row(ui, 16, |ui| {
                let names = LANGS.map(|l| l.1);
                ui.next_size(170, 0);
                if ui.combobox(ui.id("language"), &mut self.lang, &names) & EV_ACT != 0 {
                    i18n::set_language_code(LANGS[self.lang as usize].0);
                }
                let (y, m, d) = &mut self.date;
                ui.date_picker(ui.id("date"), y, m, d);
                ui.text(TS_BODY | TX_SECONDARY, &format!("{}, {}", i18n::month_name(*m), ui.key_text(VK_DELETE, MOD_CTRL | MOD_SHIFT)));
            });
            // </language.texts>
        });

        kit.example(ui, "language.regions", "Regional formats", "Numbers, money, dates and times as people there write them.", |ui| {
            // <language.regions>
            let when = Civil::new(2026, 10, 14, 17, 5, 0);
            let cols = [GridCol::new("Region", 150).flags(GC_FILL | GC_NOSORT), GridCol::new("Number", 120).flags(GC_RIGHT | GC_NOSORT), GridCol::new("Money", 130).flags(GC_RIGHT | GC_NOSORT), GridCol::new("Date", 170).flags(GC_NOSORT), GridCol::new("Time", 90).flags(GC_NOSORT)];
            ui.next_size(700, 0);
            ui.gridbox_begin(0, &[-1, 0, 0, 0, 0], 0, 18);
            for c in &cols {
                ui.text(TS_CAPTION | TX_SECONDARY | if c.flags & GC_RIGHT != 0 { TX_RIGHT } else { 0 }, c.title);
            }
            for (tag, name) in REGIONS {
                let l = i18n::Locale::get(tag);
                ui.text(TS_BODY | TX_ELLIPSIS, name);
                ui.text(TS_BODY | TX_RIGHT, &l.fmt_num(1_234_567.89, 2));
                ui.text(TS_BODY | TX_RIGHT, &l.fmt_money(1299.5));
                ui.text(TS_BODY, &l.fmt_date(&when, i18n::DATE_LONG));
                ui.text(TS_BODY, &l.fmt_time(&when));
            }
            ui.gridbox_end();
            // </language.regions>
        });

        kit.example(ui, "language.plural", "Messages with plurals", "One pattern, the right form for every count.", |ui| {
            // <language.plural>
            row(ui, 16, |ui| {
                ui.next_size(200, 0);
                ui.slider(ui.id("files"), &mut self.files, &Range::new(0, 12, 1, RG_TICKS));
                let text = i18n::msg("{n, plural, =0 {No files} one {# file} other {# files}} in {folder}", &[("n", self.files.into()), ("folder", "Pictures".into())]);
                ui.text(TS_BODY_STRONG, &text);
            });
            // </language.plural>
        });

        kit.example(ui, "language.rtl", "Right to left", "For Arabic and Hebrew the whole window is mirrored. The app's code does nothing for it.", |ui| {
            // <language.rtl>
            row(ui, 16, |ui| {
                if ui.switch(ui.id("rtl"), "Mirror the window", &mut self.rtl) & EV_ACT != 0 {
                    ui.set_rtl(Some(self.rtl != 0));
                }
            });
            // </language.rtl>
        });
    }

    pub fn access(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "access.scale", "Text size", "Text and line heights grow, layouts make room. Icons and spacing stay as they are.", |ui| {
            // <access.scale>
            row(ui, 16, |ui| {
                let mut k = [100, 125, 150, 200].iter().position(|s| *s == self.scale).unwrap_or(0) as i32;
                if ui.segmented(ui.id("scale"), &mut k, &["100 %", "125 %", "150 %", "200 %"]) & EV_ACT != 0 {
                    self.scale = [100, 125, 150, 200][k as usize];
                    ui.set_text_scale(self.scale as u32);
                }
            });
            // </access.scale>
        });

        kit.example(ui, "access.contrast", "High contrast and calm", "Both follow the system's settings until you change them here.", |ui| {
            // <access.contrast>
            row(ui, 24, |ui| {
                self.contrast = ui.high_contrast() as i32;
                if ui.switch(ui.id("contrast"), "High contrast", &mut self.contrast) & EV_ACT != 0 {
                    ui.set_contrast(Some(self.contrast != 0));
                }
                self.calm = ui.anim_off() as i32;
                if ui.switch(ui.id("calm"), "Reduce motion", &mut self.calm) & EV_ACT != 0 {
                    ui.set_reduced_motion(Some(self.calm != 0));
                }
            });
            // </access.contrast>
        });

        kit.example(ui, "access.keys", "Everything by keyboard", "Apart from drawing and dragging cards, nothing in this gallery needs a mouse.", |ui| {
            // <access.keys>
            ui.gridbox_begin(0, &[0, -1], 0, 10);
            for (key, mods, what) in [
                (VK_TAB, 0, "to the next control, with Shift to the one before"),
                (VK_F6, 0, "to the next pane"),
                (VK_F10, MOD_SHIFT, "opens the context menu"),
                (b'K' as u32, MOD_CTRL, "jumps to the search of this gallery"),
                (VK_ESCAPE, 0, "closes what is open"),
            ] {
                ui.badge(BADGE_NEUTRAL, &ui.key_text(key, mods)); // in the user's language
                ui.text(TS_BODY | TX_WRAP, what);
            }
            ui.gridbox_end();
            // </access.keys>
        });

        kit.example(ui, "access.reader", "Screen readers", "Each widget says what it is, its name and its state, on every platform. In the browser that is a tree of ARIA elements over the canvas.", |ui| {
            // <access.reader>
            ui.heading(4, TS_SUBTITLE, "A heading the reader can jump to");
            row(ui, 12, |ui| {
                ui.icon_button(ui.id("save"), IC_SAVE, "Save"); // the label is read, the icon shown
                ui.checkbox(ui.id("agree"), "Read as: check box, checked", &mut self.demo.0);
            });
            // </access.reader>
        });
    }
}

// a ready-made theme
fn preset(i: usize) -> Theme {
    let (name, accent, dark_accent, bg, dark_bg, radius) = [
        ("Ocean", 0x0F7B8A, 0x4FC3D1, 0xFFEA_F3F5, 0xFF0E_1E24, 10),
        ("Paper", 0x9A4B2C, 0xE09A6B, 0xFFF7_F1E5, 0xFF26_211B, 2),
        ("Forest", 0x2E7D32, 0x81C784, 0xFFEE_F5EC, 0xFF16_1F17, 6),
    ][i];
    let mut t = Theme { name: String::from(name), radius: Some(Radius::Dip(radius)), ..Theme::default() };
    t.accent[THEME_LIGHT] = Some(accent);
    t.accent[THEME_DARK] = Some(dark_accent);
    t.colors[THEME_LIGHT][(T_BG / 4) as usize] = Some(bg);
    t.colors[THEME_DARK][(T_BG / 4) as usize] = Some(dark_bg);
    t
}
