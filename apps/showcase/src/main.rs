// showcase -- the Feature Gallery of jflib.org: what the library can do, page by page, each
// example with the code that runs it
//
//   python build_rs.py run showcase --target linux
//   build/linux/showcase --shot home.png --size 1280x820 [--page charts] [--style macos] [--theme dark]
//   build/linux/showcase --script apps/showcase/tests/pages.uis
//   python build_rs.py app showcase --target web          (gallery/ of the website: jflibWebsite)
//
// The texts are English, on every system: it is the gallery of an English website.  (`gallery`
// is the older one: every control on one page, German, the subject of most of the library's
// tests.)  Seven styles are linked and change at run time.
//
//   pages.rs      the table of the pages: navigation, tiles, search, `--page`
//   kit.rs        the example card, whose code is cut from the page's own source
//   symbols.rs    the gallery's own icons, the same in every style
//   art.rs        what the gallery draws itself: banner, tiles, the landscape
//   pg_*.rs       the pages, a module per group: basic (buttons, selection, values, colour,
//                 dates), input (text, typography, icons), layout, interact, data, editors,
//                 graphics, look (styles, languages, accessibility)
//
// Scripts: `cmd 9000 N` shows page N of the table, `cmd 9001 1` opens the code of every card,
// `cmd 9002 1` holds the animations still.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

mod art;
mod kit;
mod pages;
mod pg_basic;
mod pg_data;
mod pg_editors;
mod pg_graphics;
mod pg_home;
mod pg_input;
mod pg_interact;
mod pg_layout;
mod pg_look;
mod symbols;

use alloc::string::String;
use alloc::vec::Vec;

use pages::{Page, GROUPS, P, PAGES};
use ui::i18n::Catalog;
use ui::*;

const DESC: AppDesc = AppDesc {
    title: "JFLib Feature Gallery",
    flags: AF_RESIZABLE,
    w: 1280,
    h: 820,
    min_w: 340,
    min_h: 360,
    cmds: &pg_interact::CMDS,
    ..AppDesc::NONE
};

const ID_NAV: u32 = 100;
const ID_HEAD: u32 = 99;
/// the scroll view of the navigation pane (nav_begin's part 1)
const NAV_SCROLL: u32 = ID_NAV * 8 + 1 | 0x8000_0000;
const ID_NAV_TOGGLE: u32 = 101;
const ID_SEARCH: u32 = 102;
const ID_NAV_ITEM: u32 = 200; // + index of PAGES
const ID_STYLE: u32 = 300;
const ID_ACCENT: u32 = 302;
const ID_DARK: u32 = 304;
const ID_ALLCODE: u32 = 305;
const ID_PREV: u32 = 306;
const ID_NEXT: u32 = 307;
const ID_CRUMB: u32 = 310;
const ID_SOURCE: u32 = 320;
const ID_SWATCH: u32 = 330; // + index of ACCENTS
/// the scroll view of a page: + index of PAGES, so every page keeps its place
const ID_PAGE: u32 = 400;

/// one-shot timer of the animated pages
pub const TIMER_ANIM: u32 = 1;
const CMD_PAGE: u32 = 9000;
const CMD_CODE: u32 = 9001;
const CMD_STILL: u32 = 9002;

/// the linked styles: the name of the crate's STYLE, how it is shown
pub const STYLES: [(&str, &str); 7] = [
    ("winui", "WinUI"),
    ("macos", "macOS"),
    ("kde", "KDE"),
    ("classic", "Classic"),
    ("jfoffice", "jfOffice"),
    ("backupcraft", "BackupCraft"),
    ("netlab", "NetLab"),
];

/// accent colours to choose from (0: the style's own)
pub const ACCENTS: [(u32, &str); 7] = [
    (0, "The style's own"),
    (0x0078D4, "Blue"),
    (0x1E8E4A, "Green"),
    (0xC8500A, "Orange"),
    (0xC2294E, "Red"),
    (0x3F48CC, "Indigo"),
    (0x0E7C86, "Teal"),
];

/// what the pages share: where the user is, how it looks
pub struct Shared2 {
    /// a page to go to after this pass
    pub go: Option<P>,
    pub accent: usize,
    /// the animations stand still (scripts, reduced motion)
    pub still: bool,
}

struct Gallery {
    page: usize,
    nav: NavState,
    /// the user opened or closed the navigation: the window's width no longer decides
    nav_set: bool,
    query: String,
    sh: Shared2,
    kit: kit::Kit,
    armed: bool,
    last: u32,
    /// passes left in which the navigation scrolls to the page's entry (a page was opened)
    reveal: u32,
    /// the window's height (px)
    win_h: i32,
    /// the height of the pane with the title and the search (DIP)
    head_h: i32,
    home: pg_home::S,
    basic: pg_basic::S,
    input: pg_input::S,
    layout: pg_layout::S,
    interact: pg_interact::S,
    data: pg_data::S,
    editors: pg_editors::S,
    graphics: pg_graphics::S,
    look: pg_look::S,
}

impl Gallery {
    fn new() -> Gallery {
        Gallery {
            page: 0,
            nav: NavState::default(),
            nav_set: false,
            query: String::new(),
            sh: Shared2 { go: None, accent: 0, still: false },
            kit: kit::Kit::new(),
            armed: false,
            last: 0,
            reveal: 4,
            win_h: 0,
            head_h: 88,
            home: Default::default(),
            basic: Default::default(),
            input: Default::default(),
            layout: Default::default(),
            interact: Default::default(),
            data: Default::default(),
            editors: Default::default(),
            graphics: Default::default(),
            look: Default::default(),
        }
    }

    fn navigation(&mut self, ui: &mut Ui) {
        // two panes, one above the other: the title and the search stay, the entries below scroll
        let was = self.nav.compact;
        ui.next_size(if was { 56 } else { 244 }, -1);
        ui.box_begin(0, BOX_V, 0);
        ui.next_size(-1, self.head_h);
        ui.nav_begin(ID_HEAD, &mut self.nav);
        ui.box_begin(0, BOX_V, 0);
        let top = ui.box_rect();
        ui.box_begin(0, BOX_H | BOX_XCENTER | pad(4), 8);
        ui.nav_toggle(ID_NAV_TOGGLE, "Toggle navigation", &mut self.nav);
        if self.nav.compact != was {
            self.nav_set = true;
        }
        if !was {
            ui.text(TS_BODY_STRONG, "Feature Gallery");
        }
        ui.box_end();
        if !was {
            ui.box_begin(0, BOX_V | pad(4), 0);
            // Enter in the search opens the first page found (asked before the field takes the key)
            if ui.focused() == ID_SEARCH && !self.query.trim().is_empty() && ui.capture_shortcut(VK_RETURN, 0) {
                self.sh.go = pages::find(&self.query).next().map(|i| PAGES[i].p);
            }
            ui.next_size(-1, 0);
            ui.textbox_icon(ID_SEARCH, IC_SEARCH, Some("Search (Ctrl+K)"), &mut self.query, 64);
            ui.box_end();
        }
        ui.box_end();
        // the upper pane is as high as its content (text scale, control heights of a style)
        let r = ui.last_rect();
        let h = ui.px2dip(r[1] + r[3] - top[1]) + 12;
        if r[3] > 0 && h != self.head_h {
            self.head_h = h;
            ui.repass();
        }
        ui.nav_end();
        ui.next_size(-1, -1);
        ui.nav_begin(ID_NAV, &mut self.nav);
        let searching = !was && !self.query.trim().is_empty();
        if searching {
            let mut none = true;
            let hits: Vec<usize> = pages::find(&self.query).collect();
            for i in hits {
                none = false;
                self.nav_item(ui, i);
            }
            if none {
                ui.box_begin(0, BOX_V | pad(12), 4);
                ui.text(TS_BODY_STRONG, "Nothing found");
                ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Try another word, such as chart, date or drag.");
                ui.box_end();
            }
        } else {
            let mut group = usize::MAX;
            for (i, p) in PAGES.iter().enumerate() {
                if p.group != group {
                    group = p.group;
                    ui.nav_section(GROUPS[group].0);
                }
                self.nav_item(ui, i);
            }
        }
        ui.nav_footer();
        ui.next_flags(ST_SUBTLE);
        if ui.nav_item(ID_SOURCE, IC_OPEN_IN_NEW_WINDOW, "Source on GitHub", false, None) & EV_ACT != 0 {
            ui.open_url("https://github.com/JFLibrary/JFLib/tree/main/apps/showcase");
        }
        ui.nav_end();
        ui.box_end();
    }

    fn nav_item(&mut self, ui: &mut Ui, i: usize) {
        let p = &PAGES[i];
        if ui.nav_item(ID_NAV_ITEM + i as u32, pages::icon(i), p.title, self.page == i, None) & EV_ACT != 0 {
            self.sh.go = Some(p.p);
        }
        // the entry of a page opened from elsewhere (a tile, the arrows, --page) comes into view
        if self.page == i && self.reveal > 0 {
            self.reveal -= 1;
            let r = ui.last_rect();
            let foot = self.win_h - ui.dp(44);
            if r[3] > 0 && self.win_h > 0 && (r[1] < ui.dp(self.head_h) || r[1] + r[3] > foot) {
                let y = ui.scroll_pos(NAV_SCROLL).1 + ui.px2dip(r[1] - self.win_h / 2);
                ui.scroll_to(NAV_SCROLL, -1, y.max(0));
                self.reveal = self.reveal.min(1); // once more when the first pass measured too little
            }
        }
    }

    /// the bar over every page: where you are, the next page, the look
    fn top_bar(&mut self, ui: &mut Ui, w: i32) {
        let p = &PAGES[self.page];
        ui.box_begin(0, BOX_H | BOX_XCENTER | pad(8), 6);
        ui.spacer(4);
        if w >= 700 {
            if p.group == usize::MAX {
                ui.text(TS_BODY_STRONG, "Home");
            } else if ui.breadcrumb(ID_CRUMB, &["Home", GROUPS[p.group].0, p.title]).is_some() {
                self.sh.go = Some(P::Home);
            }
        } else if w >= 430 {
            ui.next_size(-1, 0);
            ui.text(TS_BODY_STRONG | TX_ELLIPSIS, p.title);
        }
        ui.spacer(-1);
        let n = PAGES.len();
        ui.next_flags(ST_SUBTLE);
        if ui.icon_button(ID_PREV, IC_CHEV_LEFT, "Previous page") & EV_ACT != 0 {
            self.sh.go = Some(PAGES[(self.page + n - 1) % n].p);
        }
        ui.next_flags(ST_SUBTLE);
        if ui.icon_button(ID_NEXT, IC_CHEV_RIGHT, "Next page") & EV_ACT != 0 {
            self.sh.go = Some(PAGES[(self.page + 1) % n].p);
        }
        if w >= 560 {
            ui.toggle_button(ID_ALLCODE, "Show code", &mut self.kit.all);
            ui.tooltip("Show the Rust code of every example");
        }
        ui.next_size(if w >= 560 { 128 } else { 104 }, 0);
        style_box(ui, ID_STYLE);
        ui.next_flags(ST_SUBTLE);
        if ui.icon_button(ID_ACCENT, IC_COLOR, "Accent colour") & EV_ACT != 0 {
            ui.popup_open(ID_ACCENT);
        }
        if ui.flyout_begin(ID_ACCENT, FL_BELOW | FL_ALIGN_END) {
            ui.box_begin(0, BOX_V | pad(8), 8);
            ui.text(TS_CAPTION | TX_SECONDARY, "Accent colour");
            accent_row(ui, &mut self.sh, ID_SWATCH);
            ui.box_end();
        }
        ui.flyout_end();
        let dark = ui.theme_dark();
        ui.next_flags(ST_SUBTLE);
        if ui.icon_button(ID_DARK, if dark { symbols::SY_SUN } else { symbols::SY_MOON }, if dark { "Light theme" } else { "Dark theme" }) & EV_ACT != 0 {
            ui.theme_set(!dark as u32);
        }
        ui.box_end();
    }

    fn content(&mut self, ui: &mut Ui, p: &Page) {
        let Gallery { kit, sh, home, basic, input, layout, interact, data, editors, graphics, look, .. } = self;
        match p.p {
            P::Home => home.show(ui, kit, sh),
            P::Buttons => basic.buttons(ui, kit),
            P::Selection => basic.selection(ui, kit),
            P::Values => basic.values(ui, kit),
            P::Color => basic.color(ui, kit),
            P::Dates => basic.dates(ui, kit),
            P::Text => input.text(ui, kit),
            P::Type => input.typography(ui, kit),
            P::Icons => input.icons(ui, kit),
            P::Boxes => layout.boxes(ui, kit),
            P::Containers => layout.containers(ui, kit),
            P::Docking => layout.docking(ui, kit),
            P::Desktop => layout.desktop(ui, kit),
            P::Menus => interact.menus(ui, kit),
            P::Dialogs => interact.dialogs(ui, kit),
            P::DragDrop => interact.drag_drop(ui, kit),
            P::Grid => data.grid(ui, kit),
            P::Trees => data.trees(ui, kit),
            P::Charts => data.charts(ui, kit),
            P::Live => data.live(ui, kit),
            P::Diagram => data.diagram(ui, kit),
            P::Bytes => data.bytes(ui, kit),
            P::Rich => editors.rich(ui, kit),
            P::Code => editors.code(ui, kit),
            P::Markdown => editors.markdown(ui, kit),
            P::Terminal => editors.terminal(ui, kit),
            P::Paint => graphics.paint(ui, kit),
            P::Motion => graphics.motion(ui, kit),
            P::Effects => graphics.effects(ui, kit),
            P::Vector => graphics.vector(ui, kit),
            P::Styles => look.styles(ui, kit, sh),
            P::Languages => look.languages(ui, kit),
            P::Access => look.access(ui, kit),
        }
    }

    /// title and one line about the page
    fn header(&self, ui: &mut Ui, p: &Page) {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 14);
        ui.next_size(44, 44);
        ui.box_begin(0, BOX_V, 0);
        let r = ui.box_rect();
        let rgb = 0xFF00_0000 | GROUPS[p.group].1;
        let hc = ui.high_contrast();
        let (fill, ink) = if hc { (ui.color(T_ACCENT), ui.color(T_ON_ACCENT)) } else { (rgb, 0xFFFF_FFFF) };
        ui.draw_color(fill);
        let rad = ui.dp(10);
        ui.draw_rrect(r[0], r[1], r[2], r[3], rad);
        let s = ui.dp(22);
        ui.draw_color(ink);
        ui.draw_icon(pages::icon(self.page), r[0] + (r[2] - s) / 2, r[1] + (r[3] - s) / 2, s << 8);
        ui.box_end();
        ui.next_size(-1, 0);
        ui.box_begin(0, BOX_V, 0);
        ui.heading(1, TS_TITLE | TX_ELLIPSIS, p.title);
        ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, p.text);
        ui.box_end();
        ui.box_end();
    }

    fn goto(&mut self, ui: &mut Ui, p: P) {
        let i = pages::index(p);
        if i != self.page {
            self.page = i;
            self.reveal = 4;
            self.query.clear(); // the search did its work: all the pages again
            ui.popup_close();
            ui.repass();
        }
    }

    // the next frame of an animated page: a one-shot timer while such a page shows
    fn animate(&mut self, ui: &mut Ui) {
        let still = self.sh.still || ui.anim_off() || ui.headless();
        let moving = matches!(PAGES[self.page].p, P::Home | P::Motion | P::Live);
        if moving && !still && !self.armed {
            ui.timer(TIMER_ANIM, if PAGES[self.page].p == P::Motion { 16 } else { 33 });
            self.armed = true;
        }
    }

    fn tick(&mut self, ui: &mut Ui) {
        let now = ui.now();
        let ms = now.wrapping_sub(self.last).min(100);
        self.last = now;
        match PAGES[self.page].p {
            P::Home => self.home.tick(ms),
            P::Motion => self.graphics.tick(ms),
            P::Live => self.data.tick(ms),
            _ => {}
        }
    }
}

/// the drop-down with the linked styles
pub fn style_box(ui: &mut Ui, id: u32) {
    let names = STYLES.map(|s| s.1);
    let mut k = STYLES.iter().position(|s| s.0 == ui.style_name()).unwrap_or(0) as i32;
    if ui.combobox(id, &mut k, &names) & EV_ACT != 0 {
        ui.set_style(STYLES[k as usize % STYLES.len()].0);
    }
    ui.tooltip("Style: how every widget looks");
}

/// a row of accent swatches; ids id .. id + 6
pub fn accent_row(ui: &mut Ui, sh: &mut Shared2, id: u32) {
    ui.box_begin(0, BOX_H | BOX_XCENTER, 6);
    for (i, (rgb, name)) in ACCENTS.iter().enumerate() {
        let c = if *rgb == 0 { 0xFF80_8894 } else { 0xFF00_0000 | rgb };
        if ui.swatch(id + i as u32, c, sh.accent == i) & EV_ACT != 0 {
            sh.accent = i;
            ui.accent_set(*rgb);
        }
        ui.tooltip(name);
    }
    ui.box_end();
}

impl App for Gallery {
    fn init(&mut self, ui: &mut Ui) -> bool {
        ui.styles_add(&[&style_winui::STYLE, &style_macos::STYLE, &style_kde::STYLE, &style_classic::STYLE, &style_jfoffice::STYLE, &style_backupcraft::STYLE, &style_netlab::STYLE]);
        ui.set_decimal_sep('.' as u32);
        if let Some(i) = plat::arg_value("--page").and_then(|s| pages::by_slug(&s)) {
            self.page = i;
        }
        if let Some(s) = plat::arg_value("--style") {
            ui.set_style(&s);
        }
        symbols::install(ui);
        self.editors.init(ui);
        self.last = ui.now();
        true
    }

    fn frame(&mut self, ui: &mut Ui) {
        // Ctrl+K: the search, from everywhere
        if ui.capture_shortcut(b'K' as u32, MOD_CTRL) {
            self.nav.compact = false;
            self.nav_set = true;
            ui.focus(ID_SEARCH);
        }
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_H, 0);
        let win = ui.px2dip(ui.box_rect()[2]);
        self.win_h = ui.box_rect()[3];
        if !self.nav_set {
            self.nav.compact = win < 900;
        }
        let nav_w = if self.nav.compact { 56 } else { 244 };
        self.navigation(ui);
        let p = &PAGES[self.page];
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V, 0);
        self.top_bar(ui, win - nav_w);
        // the content: at most 1120 DIP wide, centred; a full page takes all there is
        let edge = if win < 700 { 12 } else { 24 };
        let room = win - nav_w - 2 * edge;
        let w = if p.full { room } else { room.min(1120) };
        self.kit.width = w;
        if p.full {
            ui.next_size(-1, -1);
            ui.box_begin(0, BOX_V | pad(edge as u32), 14);
            self.header(ui, p);
            self.content(ui, p);
            ui.box_end();
        } else {
            ui.next_size(-1, -1);
            ui.scroll_begin(ID_PAGE + self.page as u32, SC_V);
            ui.box_begin(0, BOX_V | BOX_XCENTER | pad(edge as u32), 0);
            ui.next_size(w, 0);
            ui.box_begin(0, BOX_V, 16);
            if p.p != P::Home {
                self.header(ui, p);
            }
            self.content(ui, p);
            ui.spacer(24);
            ui.box_end();
            ui.box_end();
            ui.scroll_end();
        }
        ui.box_end();
        ui.box_end();
        self.interact.over(ui);
        ui.toast_host();
        if let Some(p) = self.sh.go.take() {
            self.goto(ui, p);
        }
        self.animate(ui);
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        match id {
            UIC_TIMER if arg == TIMER_ANIM => {
                self.armed = false;
                self.tick(ui);
            }
            UIC_TIMER if arg == pg_layout::TIMER_WATCH => {}
            UIC_TIMER if arg == pg_editors::TIMER_PING => self.editors.ping_tick(ui),
            CMD_PAGE => self.goto(ui, PAGES[arg as usize % PAGES.len()].p),
            CMD_CODE => self.kit.all = (arg != 0) as i32,
            CMD_STILL => self.sh.still = arg != 0,
            _ => return self.interact.command(ui, id, arg),
        }
        true
    }
}

ui::main!({
    // the gallery's own texts are written in English; the library's (date picker, file dialog,
    // menus of the text boxes) follow the language set here, which the page Languages changes
    i18n::set_catalog(Catalog::from_tsv("de\ten\n").with_library_languages());
    i18n::set_language(i18n::LANG_EN);
    i18n::set_locale("en-US");
    ui::launch(&DESC, Gallery::new(), &style_winui::STYLE)
});
