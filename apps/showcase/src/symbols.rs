// symbols -- the gallery's own icons, one per page and three for the top bar.  They are vector art
// on a 24 grid that the app draws itself (Ui::icon_hook), so the pages keep their icons whatever
// the style, in one colour also on a coloured tile.  Everything else (the widgets, the page
// "Icons") shows the icons of the active style.

use alloc::rc::Rc;

use ui::*;

/// the first code point: in a private plane, away from every style's icons
const BASE: u32 = 0xF_5000;

pub const SY_CODE: u32 = BASE;
pub const SY_SUN: u32 = BASE + 1;
pub const SY_MOON: u32 = BASE + 2;
/// + index of the page in pages::PAGES
pub const SY_PAGE: u32 = BASE + 16;

const STROKE: f32 = 1.7;

// ui::paint_svg_icon's language: SVG paths, `|` between layers, `F` fills a layer
static BAR: [&str; 3] = [
    "M8.5 7.5L4 12L8.5 16.5M15.5 7.5L20 12L15.5 16.5M13.4 5L10.6 19",
    "M16 12A4 4 0 1 1 8 12A4 4 0 1 1 16 12ZM12 3V5M12 19V21M3 12H5M19 12H21M5.6 5.6L7 7M17 17L18.4 18.4M5.6 18.4L7 17M17 7L18.4 5.6",
    "M19.5 14.2A8 8 0 1 1 9.8 4.5A6.4 6.4 0 0 0 19.5 14.2Z",
];
static PAGES: [&str; 33] = [
    // home
    "M4 11L12 4L20 11M6 9.5V19A1 1 0 0 0 7 20H10V14.5H14V20H17A1 1 0 0 0 18 19V9.5",
    // buttons: a button and the pointer on it
    "M10 15H5.5A2 2 0 0 1 3.5 13V8A2 2 0 0 1 5.5 6H18.5A2 2 0 0 1 20.5 8V11|FM12 11.5L20.8 15.2L17 16.6L15.6 20.5Z",
    // selection: a checked box over a line
    "M6 5H17A1.5 1.5 0 0 1 18.5 6.5V17.5A1.5 1.5 0 0 1 17 19H6A1.5 1.5 0 0 1 4.5 17.5V6.5A1.5 1.5 0 0 1 6 5ZM8 12L10.8 14.8L15.5 9.4",
    // text input: a field with its caret
    "M9 17.5H5A1.5 1.5 0 0 1 3.5 16V8A1.5 1.5 0 0 1 5 6.5H9M15 6.5H19A1.5 1.5 0 0 1 20.5 8V16A1.5 1.5 0 0 1 19 17.5H15M12 5V19M10 3.8Q12 3.8 12 5.6Q12 3.8 14 3.8M10 20.2Q12 20.2 12 18.4Q12 20.2 14 20.2",
    // sliders
    "M4 8H9M14 8H20M4 16H12M17 16H20M14 8A2.5 2.5 0 1 1 9 8A2.5 2.5 0 1 1 14 8ZM17 16A2.5 2.5 0 1 1 12 16A2.5 2.5 0 1 1 17 16Z",
    // colour: a drop
    "M12 3.5C15.5 8 18 11 18 14.5A6 6 0 0 1 6 14.5C6 11 8.5 8 12 3.5ZM9 14.5A3 3 0 0 0 12 17.5",
    // dates
    "M6 5.5H18A2 2 0 0 1 20 7.5V18A2 2 0 0 1 18 20H6A2 2 0 0 1 4 18V7.5A2 2 0 0 1 6 5.5ZM4 10H20M8.5 3.5V7M15.5 3.5V7|FM15 13H17.2V15.2H15Z",
    // typography
    "M3.5 18L8.5 5.5L13.5 18M5.3 13.8H11.7M20 11.5V18M20 14.8A3 3 0 1 1 14 14.8A3 3 0 1 1 20 14.8Z",
    // icons: a circle, a square, a triangle
    "M10.5 7A3.2 3.2 0 1 1 4.1 7A3.2 3.2 0 1 1 10.5 7ZM14.2 4H20V9.8H14.2ZM12 13.2L16.6 20.4H7.4Z",
    // boxes and grids
    "M5 4H19A1 1 0 0 1 20 5V19A1 1 0 0 1 19 20H5A1 1 0 0 1 4 19V5A1 1 0 0 1 5 4ZM4 9.5H20M10 9.5V20",
    // tabs and panes
    "M4 9H20V18.5A1 1 0 0 1 19 19.5H5A1 1 0 0 1 4 18.5V6A1.5 1.5 0 0 1 5.5 4.5H9.5A1.5 1.5 0 0 1 11 6V9M11 6.5H16.5V9",
    // docking: a window with a panel at its side
    "M5 4.5H19A1.5 1.5 0 0 1 20.5 6V18A1.5 1.5 0 0 1 19 19.5H5A1.5 1.5 0 0 1 3.5 18V6A1.5 1.5 0 0 1 5 4.5ZM14.5 4.5V19.5M3.5 14.5H14.5",
    // windows in a window
    "M9 8.5H19A1.5 1.5 0 0 1 20.5 10V18A1.5 1.5 0 0 1 19 19.5H9A1.5 1.5 0 0 1 7.5 18V10A1.5 1.5 0 0 1 9 8.5ZM7.5 12H20.5M5 15.5A1.5 1.5 0 0 1 3.5 14V6A1.5 1.5 0 0 1 5 4.5H15A1.5 1.5 0 0 1 16.5 6",
    // menus
    "M5 4H15A1 1 0 0 1 16 5V19A1 1 0 0 1 15 20H5A1 1 0 0 1 4 19V5A1 1 0 0 1 5 4ZM7 8H13M7 12H13M7 16H10.5M19 9L21.5 12L19 15",
    // dialogs: a speech bubble
    "M5.5 5H18.5A2 2 0 0 1 20.5 7V14.5A2 2 0 0 1 18.5 16.5H11.5L7.5 20V16.5H5.5A2 2 0 0 1 3.5 14.5V7A2 2 0 0 1 5.5 5ZM8 9.2H16M8 12.4H13",
    // drag and drop: a card on its way
    "M4 4H12V10H4ZM12.5 14H20V20H12.5ZM8 13.5V17H10.8M9 14.8L10.8 17L9 19.2",
    // data grid
    "M4.5 5H19.5A1 1 0 0 1 20.5 6V18A1 1 0 0 1 19.5 19H4.5A1 1 0 0 1 3.5 18V6A1 1 0 0 1 4.5 5ZM3.5 9.5H20.5M3.5 14.2H20.5M9 5V19M15 5V19",
    // trees
    "M4 4H9V8.5H4ZM14.5 9.8H20V14.2H14.5ZM14.5 16.5H20V21H14.5ZM6.5 8.5V18.8H14.5M6.5 12H14.5",
    // charts: bars
    "M4 20H20M7 20V13M12 20V5M17 20V9.5",
    // live metrics: a pulse
    "M3 13H7L9.5 6L14 19L16.5 11L17.5 13H21",
    // diagram: nodes and edges
    "M9 4H15V8.5H9ZM3.5 15.5H9.5V20H3.5ZM14.5 15.5H20.5V20H14.5ZM12 8.5V12M6.5 15.5V12H17.5V15.5",
    // timeline and hex: marks on a line
    "M3.5 12H20.5M6 8.5V15.5M9.5 6V18M13 9.5V14.5M16 7.5V16.5M19 9.5V14.5",
    // rich text
    "M4 6H20M4 10.5H14M4 15H17M4 19.5H11",
    // code
    "M8.5 7.5L4 12L8.5 16.5M15.5 7.5L20 12L15.5 16.5M13.4 5L10.6 19",
    // markdown: a page with a heading
    "M6.5 3.5H14L18.5 8V19A1.5 1.5 0 0 1 17 20.5H6.5A1.5 1.5 0 0 1 5 19V5A1.5 1.5 0 0 1 6.5 3.5ZM13.5 3.8V8.5H18.2M8 12.6H15.5M8 16.4H12.5",
    // terminal
    "M5 5H19A1.5 1.5 0 0 1 20.5 6.5V17.5A1.5 1.5 0 0 1 19 19H5A1.5 1.5 0 0 1 3.5 17.5V6.5A1.5 1.5 0 0 1 5 5ZM7 9.5L9.8 12L7 14.5M12 15H16.5",
    // canvas: a brush
    "M20 4L11 13M8.6 12.6A3.4 3.4 0 0 1 12 16C12 19 9 20.5 4 20.2C5.6 19 5.2 17.8 5.2 16A3.4 3.4 0 0 1 8.6 12.6Z",
    // animation: a ball and its bounces
    "M3.5 19.5Q6 6 9.5 14.5Q12.5 9 15 15.5M20.4 16.6A2.8 2.8 0 1 1 14.8 16.6A2.8 2.8 0 1 1 20.4 16.6Z",
    // effects: a wand with sparks
    "M4 20L14 10M16.5 3.5V8.5M14 6H19M19.5 12V15M18 13.5H21M9 4V6.6M7.7 5.3H10.3",
    // svg and images
    "M5 5H19A1.5 1.5 0 0 1 20.5 6.5V17.5A1.5 1.5 0 0 1 19 19H5A1.5 1.5 0 0 1 3.5 17.5V6.5A1.5 1.5 0 0 1 5 5ZM4 17L9 11.5L13 15.5L15.5 13L20 17M17.2 8.8A1.4 1.4 0 1 1 14.4 8.8A1.4 1.4 0 1 1 17.2 8.8Z",
    // styles: half dark, half light
    "M20 12A8 8 0 1 1 4 12A8 8 0 1 1 20 12Z|FM12 4A8 8 0 0 1 12 20Z",
    // languages
    "M20.5 12A8.5 8.5 0 1 1 3.5 12A8.5 8.5 0 1 1 20.5 12ZM3.5 12H20.5M12 3.5C14.6 6 15.6 9 15.6 12S14.6 18 12 20.5C9.4 18 8.4 15 8.4 12S9.4 6 12 3.5Z",
    // accessibility
    "M5 8.8L12 10.4L19 8.8M12 10.4V14.4L8.8 20M12 14.4L15.2 20|FM13.8 5A1.8 1.8 0 1 1 10.2 5A1.8 1.8 0 1 1 13.8 5Z",
];

/// from now on the app draws the icons above
pub fn install(ui: &mut Ui) {
    ui.icon_hook(Some(Rc::new(|g, cp, x, y, size, argb| {
        let art = match cp.wrapping_sub(BASE) as usize {
            k @ 0..=2 => BAR.get(k),
            k => PAGES.get(k.wrapping_sub(16)),
        };
        art.is_some_and(|a| paint_svg_icon(g, a, x, y, size, argb, STROKE))
    })));
}
