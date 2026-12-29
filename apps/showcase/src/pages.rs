// pages -- the table of the gallery's pages: the navigation, the tiles of the start page, the
// search and `--page SLUG` (a link of the website: gallery/index.html?page=charts) read it

use crate::symbols::SY_PAGE;

/// the groups of the navigation, each with its colour (0xRRGGBB, of the JFLib logo)
pub const GROUPS: [(&str, u32); 7] = [
    ("Basics", 0x00A2E8),
    ("Layout", 0x22B14C),
    ("Interaction", 0xFF7F27),
    ("Data", 0x3F48CC),
    ("Editors", 0x0E8C8C),
    ("Graphics", 0xD9486E),
    ("Look and language", 0x7A5C3E),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum P {
    Home,
    Buttons,
    Selection,
    Text,
    Values,
    Color,
    Dates,
    Type,
    Icons,
    Boxes,
    Containers,
    Docking,
    Desktop,
    Menus,
    Dialogs,
    DragDrop,
    Grid,
    Trees,
    Charts,
    Live,
    Diagram,
    Bytes,
    Rich,
    Code,
    Markdown,
    Terminal,
    Paint,
    Motion,
    Effects,
    Vector,
    Styles,
    Languages,
    Access,
}

pub struct Page {
    pub p: P,
    /// the name in `--page` and in links; also what scripts select a page by
    pub slug: &'static str,
    pub title: &'static str,
    /// index of GROUPS (the start page has none)
    pub group: usize,
    pub text: &'static str,
    /// more words the search finds the page by
    pub words: &'static str,
    /// fills the window instead of scrolling
    pub full: bool,
}

const fn pg(p: P, slug: &'static str, title: &'static str, group: usize, text: &'static str, words: &'static str) -> Page {
    Page { p, slug, title, group, text, words, full: false }
}

const fn full(mut p: Page) -> Page {
    p.full = true;
    p
}

pub static PAGES: [Page; 33] = [
    pg(P::Home, "home", "Home", usize::MAX, "", "start overview welcome"),
    pg(P::Buttons, "buttons", "Buttons", 0, "Standard, accent, icon, toggle and split buttons, and command bars.", "click command toolbar palette link"),
    pg(P::Selection, "selection", "Selection", 0, "Check boxes, radio buttons, switches, segmented controls and drop-down lists.", "checkbox radio switch combobox toggle option"),
    pg(P::Text, "text-input", "Text input", 0, "Text, password, search and number boxes, and multi-line fields.", "textbox field number password search spell form multiline"),
    pg(P::Values, "values", "Sliders and progress", 0, "Sliders, angles, pads, meters, spinners and progress bars.", "range slider progress spinner angle knob meter badge"),
    pg(P::Color, "color", "Colour", 0, "Colour wheel, picker with fields and alpha, swatches and gradient tracks.", "color picker wheel swatch hsv alpha palette"),
    pg(P::Dates, "dates", "Dates and times", 0, "Calendars, date pickers, time boxes and weekday schedules.", "calendar date time week month schedule"),
    pg(P::Type, "typography", "Typography", 0, "The type ramp, wrapping, ellipsis, alignment and accented scripts.", "font text style heading wrap ellipsis"),
    pg(P::Icons, "icons", "Icons", 0, "The library's icons, drawn by the active style. Click one to copy its name.", "symbol glyph pictogram"),
    pg(P::Boxes, "layout", "Boxes and grids", 1, "Rows, columns, wrapping rows, fill weights and form grids.", "layout box row column wrap grid form span align"),
    pg(P::Containers, "containers", "Tabs and panes", 1, "Tabs, expanders, splitters, scroll views and wizards.", "tab expander splitter scroll wizard steps card"),
    full(pg(P::Docking, "docking", "Docking panels", 1, "Drag tabs onto the markers, float panels, collapse a side.", "dock panel float tool window ide layout")),
    full(pg(P::Desktop, "desktop", "Windows in a window", 1, "A small desktop: move, resize, snap and minimise its windows.", "mdi window desktop taskbar snap calculator")),
    pg(P::Menus, "menus", "Menus and flyouts", 2, "Menu bars, context menus, submenus, flyouts and tooltips.", "menu context popup flyout tooltip shortcut accelerator"),
    pg(P::Dialogs, "dialogs", "Dialogs and messages", 2, "Modal dialogs, toasts, info bars, tool windows and empty states.", "dialog toast notification infobar message window modal"),
    pg(P::DragDrop, "drag-drop", "Drag and drop", 2, "Move cards between columns; the target lights up under the pointer.", "drag drop kanban board move"),
    full(pg(P::Grid, "data-grid", "Data grid", 3, "50,000 rows with sorting, filtering, multiple selection and resizable columns.", "table grid rows sort filter virtual list")),
    pg(P::Trees, "trees", "Trees and lists", 3, "Trees with check boxes, and lists you reorder by dragging.", "tree list hierarchy reorder files"),
    pg(P::Charts, "charts", "Charts", 3, "Key figures with sparklines, bar charts, donuts and legends.", "chart graph bar donut sparkline kpi dashboard"),
    pg(P::Live, "live-metrics", "Live metrics", 3, "Line charts of a simulated service, with markers, thresholds and 100,000 points.", "line chart time series monitoring latency realtime"),
    full(pg(P::Diagram, "diagram", "Diagram editor", 3, "Move nodes, connect ports, bend edges, zoom with Ctrl and the wheel.", "diagram node edge graph flow network canvas minimap")),
    pg(P::Bytes, "timeline-hex", "Timeline and hex view", 3, "Thousands of events on a timeline, and a network packet byte by byte.", "timeline hex packet bytes events network"),
    full(pg(P::Rich, "rich-text", "Rich text", 4, "Headings, formats, lists, quotations, links and alignment, with HTML in and out.", "wysiwyg document format html word")),
    full(pg(P::Code, "code-editor", "Code editor", 4, "Highlighting, find and replace, folding, diagnostics and 100,000 lines.", "source syntax highlight rust json markdown")),
    full(pg(P::Markdown, "markdown", "Markdown viewer", 4, "Type on the left, read on the right: tables, tasks, code and links.", "markdown html preview readme")),
    full(pg(P::Terminal, "terminal", "Terminal", 4, "A console widget with history, completion, colours and a pager.", "console shell command line ansi")),
    full(pg(P::Paint, "paint", "Canvas", 5, "Draw with the mouse, a finger or a pen on a canvas of your own.", "paint draw brush pen pressure sketch")),
    pg(P::Motion, "animation", "Animation", 5, "Easing curves, colour fades and a scene drawn in every frame.", "animation easing motion particles transition"),
    pg(P::Effects, "effects", "Image effects", 5, "Blurs, distortions, artistic filters and adjustments on a picture.", "blur filter image effect photo oil pixelate twist"),
    pg(P::Vector, "svg", "SVG and image viewer", 5, "Vector pictures sharp at every size, with zoom and pan.", "svg vector image zoom pan viewer"),
    pg(P::Styles, "styles", "Styles and themes", 6, "Seven styles, light and dark, accents, corners and spacing, changed while the app runs.", "theme style dark light accent winui macos kde classic office netlab backupcraft"),
    pg(P::Languages, "languages", "Languages and regions", 6, "Library texts in seven languages, regional formats and mirrored layouts.", "language locale i18n translation number currency rtl plural"),
    pg(P::Access, "accessibility", "Accessibility", 6, "Text scale, high contrast, reduced motion and the keyboard.", "a11y screen reader contrast keyboard focus"),
];

/// the icon of page i of the table (symbols.rs)
pub const fn icon(i: usize) -> u32 {
    SY_PAGE + i as u32
}

pub fn index(p: P) -> usize {
    PAGES.iter().position(|x| x.p == p).unwrap_or(0)
}

pub fn by_slug(s: &str) -> Option<usize> {
    PAGES.iter().position(|x| x.slug == s)
}

/// the pages the search finds: every word of `q` in the title, the text or the words
pub fn find(q: &str) -> impl Iterator<Item = usize> + '_ {
    PAGES.iter().enumerate().skip(1).filter(move |(_, p)| {
        q.split_whitespace().all(|w| {
            let w = w.to_lowercase();
            [p.title, p.text, p.words, GROUPS[p.group].0].iter().any(|s| s.to_lowercase().contains(&w))
        })
    }).map(|(i, _)| i)
}
