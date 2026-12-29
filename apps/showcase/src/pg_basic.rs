// pg_basic -- buttons, selection controls, sliders and progress, colour, dates

use alloc::format;
use alloc::string::String;

use crate::kit::{field, row, Kit};
use datetime::Civil;
use ui::*;

const PCT: Range = Range::new(0, 100, 1, 0);
const TOOLS: [(u32, &str); 6] = [(IC_PENCIL, "Pencil"), (IC_BRUSH, "Brush"), (IC_ERASER, "Eraser"), (IC_DROP, "Fill"), (IC_EYEDROPPER, "Pick colour"), (IC_ZOOM, "Zoom")];
const SIZES: [&str; 4] = ["Small", "Medium", "Large", "Extra large"];
const CITIES: [&str; 8] = ["Amsterdam", "Berlin", "Kraków", "Lisbon", "Oslo", "Paris", "Tallinn", "Vienna"];
const VIEWS: [&str; 4] = ["Day", "Week", "Month", "Year"];
const PALETTE: [u32; 10] = [0xFF00_A2E8, 0xFF3F_48CC, 0xFFA3_49A4, 0xFFED_1C24, 0xFFFF_7F27, 0xFFFF_F200, 0xFF22_B14C, 0xFF88_0015, 0xFF7F_7F7F, 0xFF00_0000];

pub struct S {
    clicks: u32,
    said: String,
    bold: i32,
    italic: i32,
    under: i32,
    align: i32,
    tool: i32,
    width: i32,
    plan: i32,
    // selection
    mail: i32,
    push: i32,
    sms: i32,
    size: i32,
    wifi: i32,
    wlan: i32,
    view: i32,
    city: i32,
    // values
    level: i32,
    zoom: f64,
    bass: i32,
    mid: i32,
    treble: i32,
    angle: f64,
    pad: (f64, f64),
    opacity: i32,
    // colour
    wheel: [u32; 2],
    pick: u32,
    swatch: usize,
    hue: i32,
    // dates
    date: (i32, u32, u32),
    due: (i32, u32, u32),
    time: (i32, i32),
    days: u32,
}

impl Default for S {
    fn default() -> S {
        S {
            clicks: 0,
            said: String::from("nothing yet"),
            bold: 1,
            italic: 0,
            under: 0,
            align: 0,
            tool: 1,
            width: 620,
            plan: 1,
            mail: 1,
            push: 0,
            sms: 0,
            size: 1,
            wifi: 1,
            wlan: 0,
            view: 1,
            city: 1,
            level: 40,
            zoom: 125.0,
            bass: 34,
            mid: 25,
            treble: 40,
            angle: 45.0,
            pad: (0.25, -0.3),
            opacity: 70,
            wheel: [0xFF00_A2E8, 0xFFFF_FFFF],
            pick: 0xFF3F_48CC,
            swatch: 0,
            hue: 200,
            date: (2026, 10, 14),
            due: (2026, 11, 2),
            time: (9, 30),
            days: 0b001_1111,
        }
    }
}

impl S {
    // ------------------------------------------------------------------ buttons

    pub fn buttons(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "buttons.basic", "Standard buttons", "One accent button per view leads the way; the others stay quiet.", |ui| {
            // <buttons.basic>
            row(ui, 8, |ui| {
                if ui.accent_button(ui.id("save"), "Save") & EV_ACT != 0 {
                    self.clicks += 1;
                }
                if ui.button(ui.id("cancel"), "Cancel") & EV_ACT != 0 {
                    self.clicks += 1;
                }
                ui.next_icon(IC_ADD);
                if ui.button(ui.id("add"), "Add item") & EV_ACT != 0 {
                    self.clicks += 1;
                }
                ui.next_flags(ST_SUBTLE);
                if ui.button(ui.id("subtle"), "Subtle") & EV_ACT != 0 {
                    self.clicks += 1;
                }
                ui.next_flags(ST_DISABLED);
                ui.button(ui.id("off"), "Disabled");
                ui.text(TS_BODY | TX_SECONDARY, &format!("Clicks: {}", self.clicks));
            });
            // </buttons.basic>
        });

        kit.example(ui, "buttons.tools", "Icon buttons and tool palettes", "The label becomes the tooltip and the name for screen readers.", |ui| {
            // <buttons.tools>
            row(ui, 4, |ui| {
                for (i, (icon, name)) in TOOLS.iter().enumerate() {
                    ui.tool_button(ui.id(name), *icon, name, &mut self.tool, i as i32);
                }
                ui.separator();
                ui.icon_button(ui.id("undo"), IC_UNDO, "Undo");
                ui.icon_button(ui.id("redo"), IC_REDO, "Redo");
            });
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("Tool: {}", TOOLS[self.tool as usize].1));
            // </buttons.tools>
        });

        kit.example(ui, "buttons.toggle", "Toggle buttons", "On or off, alone or as one choice of several.", |ui| {
            // <buttons.toggle>
            row(ui, 4, |ui| {
                ui.toggle_button(ui.id("bold"), "Bold", &mut self.bold);
                ui.toggle_button(ui.id("italic"), "Italic", &mut self.italic);
                ui.toggle_button(ui.id("underline"), "Underline", &mut self.under);
                ui.spacer(12);
                ui.segmented(ui.id("align"), &mut self.align, &["Left", "Centre", "Right"]);
            });
            // </buttons.toggle>
        });

        kit.example(ui, "buttons.split", "Drop-down and split buttons", "A split button runs its action, its arrow opens the variants.", |ui| {
            // <buttons.split>
            row(ui, 8, |ui| {
                let export = ui.id("export");
                ui.dropdown_button(export, "Export");
                if ui.flyout_begin(export, FL_BELOW) {
                    for kind in ["PDF document", "PNG picture", "SVG drawing"] {
                        if ui.menu_item(ui.id(kind), kind) & EV_ACT != 0 {
                            self.said = format!("export as {kind}");
                        }
                    }
                }
                ui.flyout_end();
                let send = ui.id("send");
                if ui.split_button(send, "Send") & EV_ACT != 0 {
                    self.said = String::from("send now");
                }
                if ui.flyout_begin(send, FL_BELOW) {
                    for when in ["Send in an hour", "Send tomorrow morning"] {
                        if ui.menu_item(ui.id(when), when) & EV_ACT != 0 {
                            self.said = when.to_lowercase();
                        }
                    }
                }
                ui.flyout_end();
                ui.text(TS_BODY | TX_SECONDARY, &format!("Chosen: {}", self.said));
            });
            // </buttons.split>
        });

        let most = kit.width - 40;
        kit.example(ui, "buttons.commands", "Command bar", "What does not fit moves into the menu at the end. Drag the slider to change the width.", |ui| {
            // <buttons.commands>
            ui.next_size(260, 0);
            ui.slider(ui.id("width"), &mut self.width, &Range::new(180, 760, 1, 0));
            row(ui, 0, |ui| {
                ui.next_size(self.width.min(most), 0);
                ui.box_begin(0, BOX_V, 0);
                let hit = ui.command_bar(ui.id("bar"), &[
                    CmdItem::new(11, IC_ADD, "New").flags(ST_ACCENT),
                    CmdItem::new(12, IC_OPEN_FILE, "Open").flags(CBI_SEP),
                    CmdItem::new(13, IC_SAVE, "Save"),
                    CmdItem::new(14, IC_SHARE, "Share"),
                    CmdItem::new(15, IC_PRINT, "Print").enabled(false),
                    CmdItem::new(16, IC_SETTINGS, "Settings").flags(CBI_END),
                ]);
                if let Some(id) = hit {
                    ui.toast(IB_INFO, "Command bar", &format!("Command {id} was chosen."), 2000);
                }
                ui.box_end();
            });
            // </buttons.commands>
        });

        let cols = if kit.width >= 720 { 3 } else { 1 };
        kit.example(ui, "buttons.cards", "Action cards", "A whole card that does one thing: a template, a plan, a recent file.", |ui| {
            // <buttons.cards>
            let plans = [
                (IC_HOME, "Personal", "One device, no account needed.", "Free"),
                (IC_PERSON, "Team", "Shared projects for up to ten people.", "8 € a month"),
                (IC_GLOBE, "Company", "Your own server and single sign-on.", "On request"),
            ];
            ui.gridbox_begin(0, &[-1, -1, -1][..cols], 0, 12);
            for (i, (icon, title, text, price)) in plans.into_iter().enumerate() {
                let badge = (i == 1).then_some((BADGE_ACCENT, "Popular"));
                let card = CardDesc { title, icon, text, badge, aside: price, ..CardDesc::default() };
                ui.next_flags(if self.plan == i as i32 { ST_CHECKED } else { 0 });
                ui.next_size(-1, 0);
                if ui.action_card(ui.id(title), title, &card) & EV_ACT != 0 {
                    self.plan = i as i32;
                }
            }
            ui.gridbox_end();
            // </buttons.cards>
        });
    }

    // ------------------------------------------------------------------ selection

    pub fn selection(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "selection.check", "Check boxes", "The first box sums up the others: on, off, or in between.", |ui| {
            // <selection.check>
            let on = self.mail + self.push + self.sms;
            let mut all = if on == 0 { 0 } else if on == 3 { 1 } else { 2 };
            if ui.checkbox(ui.id("all"), "All notifications", &mut all) & EV_ACT != 0 {
                let v = (on < 3) as i32;
                (self.mail, self.push, self.sms) = (v, v, v);
            }
            ui.box_begin(0, BOX_H, 0);
            ui.spacer(28);
            ui.box_begin(0, BOX_V, 6);
            ui.checkbox(ui.id("mail"), "E-mail", &mut self.mail);
            ui.checkbox(ui.id("push"), "Push messages", &mut self.push);
            ui.checkbox(ui.id("sms"), "Text messages", &mut self.sms);
            ui.box_end();
            ui.box_end();
            // </selection.check>
        });

        kit.example(ui, "selection.radio", "Radio buttons", "One of a few choices, all of them in view.", |ui| {
            // <selection.radio>
            row(ui, 20, |ui| {
                for (i, name) in SIZES.iter().enumerate() {
                    ui.radio(ui.id(name), name, &mut self.size, i as i32);
                }
            });
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("Selected: {}", SIZES[self.size as usize]));
            // </selection.radio>
        });

        kit.example(ui, "selection.switch", "Switches", "For settings that apply at once.", |ui| {
            // <selection.switch>
            row(ui, 24, |ui| {
                ui.switch(ui.id("wifi"), "Wi-Fi", &mut self.wifi);
                ui.next_flags(if self.wifi == 0 { ST_DISABLED } else { 0 });
                ui.switch(ui.id("hotspot"), "Share the connection", &mut self.wlan);
            });
            // </selection.switch>
        });

        kit.example(ui, "selection.segmented", "Segmented control", "Two to five short choices in one bar.", |ui| {
            // <selection.segmented>
            row(ui, 12, |ui| {
                ui.segmented(ui.id("view"), &mut self.view, &VIEWS);
                ui.text(TS_BODY | TX_SECONDARY, &format!("{} view", VIEWS[self.view as usize]));
            });
            // </selection.segmented>
        });

        kit.example(ui, "selection.combo", "Drop-down list", "Many choices in little room; typing a letter jumps to it.", |ui| {
            // <selection.combo>
            row(ui, 12, |ui| {
                ui.next_size(200, 0);
                ui.combobox(ui.id("city"), &mut self.city, &CITIES);
                ui.text(TS_BODY | TX_SECONDARY, &format!("Next stop: {}", CITIES[self.city as usize]));
            });
            // </selection.combo>
        });
    }

    // ------------------------------------------------------------------ sliders and progress

    pub fn values(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "values.slider", "Sliders", "Whole numbers, decimals, ticks and a value tip while dragging.", |ui| {
            // <values.slider>
            row(ui, 24, |ui| {
                field(ui, 240, &format!("Volume: {} %", self.level), |ui| {
                    ui.slider(ui.id("level"), &mut self.level, &PCT);
                });
                field(ui, 240, "Steps of ten, with a tip", |ui| {
                    ui.slider(ui.id("steps"), &mut self.level, &Range::new(0, 100, 10, RG_TICKS | RG_TIP));
                });
                field(ui, 240, &format!("Zoom: {:.1} %", self.zoom), |ui| {
                    ui.slider_f(ui.id("zoom"), &mut self.zoom, &RangeF::new(10.0, 400.0, 0.0, 1, 0));
                });
            });
            // </values.slider>
        });

        kit.example(ui, "values.vertical", "Vertical sliders", "A small equaliser.", |ui| {
            // <values.vertical>
            row(ui, 20, |ui| {
                for (name, v) in [("Bass", &mut self.bass), ("Mid", &mut self.mid), ("Treble", &mut self.treble)] {
                    ui.box_begin(0, BOX_V | BOX_XCENTER, 6);
                    ui.next_size(44, 120);
                    ui.slider(ui.id(name), v, &Range::new(0, 50, 1, RG_VERT));
                    ui.text(TS_CAPTION | TX_SECONDARY, name);
                    ui.box_end();
                }
            });
            // </values.vertical>
        });

        kit.example(ui, "values.angle", "Angles and pads", "Turn the dial or drag the point; both work with the arrow keys.", |ui| {
            // <values.angle>
            row(ui, 24, |ui| {
                ui.angle(ui.id("angle"), &mut self.angle, 0);
                ui.text(TS_BODY | TX_SECONDARY, &format!("{:.0}°", self.angle));
                ui.next_size(120, 120);
                ui.pan(ui.id("pad"), &mut self.pad.0, &mut self.pad.1, None, 0, 0);
                ui.text(TS_BODY | TX_SECONDARY, &format!("x {:.2}   y {:.2}", self.pad.0, self.pad.1));
            });
            // </values.angle>
        });

        kit.example(ui, "values.property", "Property rows", "A label, a slider, a number box and a button back to the default, in one call.", |ui| {
            // <values.property>
            ui.next_size(360, 0);
            ui.prop_slider(ui.id("opacity"), "Opacity", &mut self.opacity, &PCT, 100);
            // </values.property>
        });

        kit.example(ui, "values.progress", "Progress", "Known, unknown, and as a meter with a state.", |ui| {
            // <values.progress>
            row(ui, 24, |ui| {
                field(ui, 200, "Copying files", |ui| ui.progress(1, self.level, 100));
                field(ui, 200, "Waiting for the server", |ui| ui.progress_indeterminate(ui.id("wait")));
                ui.spinner(ui.id("spinner"), 28);
            });
            let kind = if self.level > 90 { BADGE_CRIT } else if self.level > 70 { BADGE_WARN } else { BADGE_OK };
            field(ui, 320, &format!("Disk: {} % full (follows the volume above)", self.level), |ui| {
                ui.meter(ui.id("disk"), self.level as i64, 100, kind);
            });
            // </values.progress>
        });

        kit.example(ui, "values.badges", "Badges and states", "Colour never stands alone: every badge says what it means.", |ui| {
            // <values.badges>
            row(ui, 8, |ui| {
                for (kind, name) in [(BADGE_OK, "Done"), (BADGE_INFO, "Running"), (BADGE_WARN, "Delayed"), (BADGE_CRIT, "Failed"), (BADGE_NEUTRAL, "Draft"), (BADGE_ACCENT, "New")] {
                    ui.badge(kind, name);
                }
                for (kind, name) in [(BADGE_OK, "online"), (BADGE_CRIT, "offline")] {
                    ui.status_dot(kind);
                    ui.text(TS_BODY, name);
                }
            });
            // </values.badges>
        });
    }

    // ------------------------------------------------------------------ colour

    pub fn color(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "color.picker", "Colour picker", "The field, the hue track, alpha, and boxes for RGB, HSV and hex.", |ui| {
            // <color.picker>
            row(ui, 20, |ui| {
                ui.color_picker_ex(ui.id("picker"), &mut self.pick, CP_ALPHA | CP_FIELDS | CP_PIPETTE);
            });
            // </color.picker>
        });

        kit.example(ui, "color.wheel", "Colour wheel", "Hue around, saturation outwards.", |ui| {
            // <color.wheel>
            row(ui, 20, |ui| {
                ui.next_size(200, 200);
                ui.color_wheel(ui.id("wheel"), &mut self.wheel, 0);
                ui.next_size(96, 64);
                ui.swatch(ui.id("result"), self.wheel[0], false);
                ui.text(TS_BODY | TX_SECONDARY, &format!("#{:06X}", self.wheel[0] & 0xFF_FFFF));
            });
            // </color.wheel>
        });

        kit.example(ui, "color.swatches", "Swatches", "A palette of fixed colours.", |ui| {
            // <color.swatches>
            row(ui, 6, |ui| {
                for (i, c) in PALETTE.iter().enumerate() {
                    if ui.swatch(ui.id_n(i as u32), *c, self.swatch == i) & EV_ACT != 0 {
                        self.swatch = i;
                    }
                }
                ui.text(TS_BODY | TX_SECONDARY, &format!("#{:06X}", PALETTE[self.swatch] & 0xFF_FFFF));
            });
            // </color.swatches>
        });

        kit.example(ui, "color.track", "Sliders over a gradient", "The track shows what each value means.", |ui| {
            // <color.track>
            let hues: [u32; 7] = core::array::from_fn(|i| 0xFF00_0000 | hsv_to_rgb(i as u32 * 600 % 3600, 900, 950));
            let full = 0xFF00_0000 | hsv_to_rgb(self.hue as u32 * 10 % 3600, 900, 950);
            row(ui, 24, |ui| {
                field(ui, 260, &format!("Hue: {}°", self.hue), |ui| {
                    ui.track_slider(ui.id("hue"), &mut self.hue, &Range::new(0, 360, 1, 0), Some(&Track::new(0, &hues)));
                });
                field(ui, 260, &format!("Opacity: {} %", self.opacity), |ui| {
                    ui.track_slider(ui.id("alpha"), &mut self.opacity, &PCT, Some(&Track::new(TK_CHECKER, &[full & 0xFF_FFFF, full])));
                });
            });
            // </color.track>
        });
    }

    // ------------------------------------------------------------------ dates

    pub fn dates(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "dates.calendar", "Calendar", "The month in place, for a panel or a planner.", |ui| {
            // <dates.calendar>
            row(ui, 24, |ui| {
                let (y, m, d) = &mut self.date;
                ui.box_begin(0, BOX_V, 4);
                ui.calendar(ui.id("month"), y, m, d, &DateRange::DAYS);
                ui.box_end();
                ui.box_begin(0, BOX_V, 4);
                let day = Civil::new(*y, *m as u8, *d as u8, 0, 0, 0);
                ui.text(TS_SUBTITLE, &i18n::fmt_date(&day, i18n::DATE_LONG));
                let (_, week) = datetime::iso_week(*y, *m as u8, *d as u8);
                ui.text(TS_BODY | TX_SECONDARY, &format!("Week {week} of the year"));
                ui.box_end();
            });
            // </dates.calendar>
        });

        kit.example(ui, "dates.picker", "Date and time", "Type the time or step it with the arrow keys.", |ui| {
            // <dates.picker>
            row(ui, 24, |ui| {
                field(ui, 0, "Due date", |ui| {
                    let (y, m, d) = &mut self.due;
                    ui.date_picker(ui.id("due"), y, m, d);
                });
                field(ui, 0, "Time", |ui| {
                    ui.time_box(ui.id("time"), &mut self.time.0, &mut self.time.1);
                });
            });
            // </dates.picker>
        });

        kit.example(ui, "dates.weekdays", "Weekdays", "Days of a schedule as a bit mask.", |ui| {
            // <dates.weekdays>
            row(ui, 16, |ui| {
                ui.weekday_toggles(ui.id("days"), &mut self.days);
                let n = self.days.count_ones();
                ui.text(TS_BODY | TX_SECONDARY, &format!("{n} days a week at {:02}:{:02}", self.time.0, self.time.1));
            });
            // </dates.weekdays>
        });
    }
}
