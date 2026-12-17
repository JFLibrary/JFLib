// explorer -- (JD22 panes, AB-08) the task pane Zeichnungsexplorer: the drawing as a tree
//
//   pane(app, ui)              the tree (ui.tree): the drawing, Vordergrundseiten and
//                              Hintergrundseiten with their pages, each page with Ebenen (its
//                              layers) and Shapes (its top-level shapes, a group with its
//                              members), Master-Shapes, Formatvorlagen, Füllmuster, Linienmuster,
//                              Linienenden (masters by their PatternFlags), Designs (the theme
//                              parts); a node chosen shows its page and selects its shape (a
//                              member: its top-level group, as a click on the canvas does), a
//                              double click on a layer opens Ebeneneigenschaften; the menu of a
//                              page, a shape or a layer (right click, the menu key)
//   can_delete(app) / delete(app, ui)   EXPLORER_DELETE: the chosen shape or page deleted
//
// (JD50) A master's menu: Master-Shape bearbeiten, Master-Eigenschaften, Symbol bearbeiten (choosing
// a master makes it the target of those commands, master_edit.rs); the styles' and a style's:
// Formatvorlage definieren (MS-08).
// The menus hold the commands that exist: a page Seite umbenennen, Seite löschen, Seite
// einrichten; a shape Shape-Name (its name and properties), Löschen, Größe und Position; a layer
// Ebeneneigenschaften.  Masters, styles, patterns and designs have none yet (their editing is
// JD23).  Visio's Zeichnungsexplorer (Entwicklertools › Anzeigen › Zeichnungsexplorer) has the
// same folders; their order here: pages first, then what the pages use (Annahme).  The tree is
// made again when the drawing changes or a node opens or closes; the folders' labels follow the
// language.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::render::ThemeInfo;
use diagram_core::{Document, Owner, PageRef, RowKey, ShapeRef};
use ui::i18n::{self, t};
use ui::*;

use crate::commands::{EXPLORER_DELETE, LAYER_PROPERTIES, MASTER_EDIT, MASTER_ICON, MASTER_PROPS, PAGE_DELETE, PAGE_RENAME, PAGE_SETUP, PANE_SIZEPOS, SHAPE_NAME, STYLE_DEFINE};
use crate::Diagrammer;

const ID: u32 = 0xCD00;
/// the tree; its rows ID_TREE + 1 + i
const ID_TREE: u32 = 0x0CD0_0000;

// the kinds of nodes (the key's top byte)
const K_ROOT: u64 = 1;
const K_FG: u64 = 2;
const K_BG: u64 = 3;
const K_PAGE: u64 = 4;
const K_LAYERS: u64 = 5;
const K_SHAPES: u64 = 6;
const K_LAYER: u64 = 7;
const K_SHAPE: u64 = 8;
const K_MASTERS: u64 = 9;
const K_STYLES: u64 = 10;
const K_FILL_PATS: u64 = 11;
const K_LINE_PATS: u64 = 12;
const K_LINE_ENDS: u64 = 13;
const K_DESIGNS: u64 = 14;
const K_MASTER: u64 = 15;
const K_STYLE: u64 = 16;
const K_DESIGN: u64 = 17;

// the folders' labels
const F_FG: &str = "Vordergrundseiten"; // i18n
const F_BG: &str = "Hintergrundseiten"; // i18n
const F_LAYERS: &str = "Ebenen"; // i18n
const F_SHAPES: &str = "Shapes"; // i18n
const F_MASTERS: &str = "Master-Shapes"; // i18n
const F_FILL: &str = "Füllmuster"; // i18n
const F_LINE: &str = "Linienmuster"; // i18n
const F_ENDS: &str = "Linienenden"; // i18n
const F_STYLES: &str = "Formatvorlagen"; // i18n
const F_DESIGNS: &str = "Designs"; // i18n

// a node's key: kind, a (24 bits: a page's position), b (32 bits: a slot, an index)
fn key(kind: u64, a: usize, b: u32) -> u64 {
    kind << 56 | ((a as u64) & 0xFF_FFFF) << 32 | b as u64
}

fn kind(k: u64) -> u64 {
    k >> 56
}

fn part_a(k: u64) -> usize {
    ((k >> 32) & 0xFF_FFFF) as usize
}

fn part_b(k: u64) -> u32 {
    k as u32
}

/// a row of the tree as made
struct Node {
    key: u64,
    depth: u16,
    kids: bool,
    /// a folder's German label (translated where drawn), else the text
    fixed: Option<&'static str>,
    text: String,
}

/// the tree's state
#[derive(Default)]
pub(crate) struct ExplorerState {
    tree: TreeState,
    /// what the rows were made for: drawing serial, revision; made again when a node opened
    /// or closed (dirty)
    made: Option<(u32, u32)>,
    dirty: bool,
    rows: Vec<Node>,
    /// the drawing whose tree opened at its start
    opened_for: Option<u32>,
}

// the masters' PatternFlags (visMasIsLinePat 1, visMasIsLineEnd 2, visMasIsFillPat 4)
fn pattern_flags(doc: &Document, m: &diagram_core::Master) -> u32 {
    let Some(n) = doc.sym("PatternFlags") else { return 0 };
    m.header.attrs.iter().find(|(k, _)| *k == n).and_then(|(_, v)| doc.str(*v).trim().parse().ok()).unwrap_or(0)
}

// the tree's visible rows
fn build(doc: &Document, name: &str, open: &BTreeSet<u64>) -> Vec<Node> {
    let mut out = Vec::new();
    let node = |out: &mut Vec<Node>, key: u64, depth: u16, kids: bool, fixed: Option<&'static str>, text: String| {
        out.push(Node { key, depth, kids, fixed, text });
        kids && open.contains(&key)
    };
    let root = key(K_ROOT, 0, 0);
    if !node(&mut out, root, 0, true, None, String::from(name)) {
        return out;
    }
    let pages: Vec<(usize, PageRef, bool)> = doc.pages().enumerate().map(|(k, p)| (k, p, doc.page(p).is_some_and(|x| x.header.background))).collect();
    for (fk, label, bg) in [(K_FG, F_FG, false), (K_BG, F_BG, true)] {
        let list: Vec<&(usize, PageRef, bool)> = pages.iter().filter(|x| x.2 == bg).collect();
        if !node(&mut out, key(fk, 0, 0), 1, !list.is_empty(), Some(label), String::new()) {
            continue;
        }
        for &&(k, p, _) in &list {
            let pname = diagram_view::export::page_name(doc, p);
            if !node(&mut out, key(K_PAGE, k, 0), 2, true, None, pname) {
                continue;
            }
            let layers = doc.layers(p);
            if node(&mut out, key(K_LAYERS, k, 0), 3, !layers.is_empty(), Some(F_LAYERS), String::new()) {
                for l in &layers {
                    let RowKey::Index(ix) = l.key() else { continue };
                    let n = String::from(l.text("Name").or_else(|| l.text("NameUniv")).unwrap_or(""));
                    node(&mut out, key(K_LAYER, k, ix), 4, false, None, n);
                }
            }
            let tops: Vec<ShapeRef> = doc.top_shapes(Owner::Page(p)).collect();
            if node(&mut out, key(K_SHAPES, k, 0), 3, !tops.is_empty(), Some(F_SHAPES), String::new()) {
                // depth first without recursion: (shape, depth), the last pushed first
                let mut stack: Vec<(ShapeRef, u16)> = tops.iter().rev().map(|&s| (s, 4)).collect();
                while let Some((s, d)) = stack.pop() {
                    let Some(sh) = doc.shape(s) else { continue };
                    let kids: Vec<ShapeRef> = sh.children().collect();
                    if node(&mut out, key(K_SHAPE, k, s.slot), d, !kids.is_empty(), None, sh.name()) && d < 60 {
                        stack.extend(kids.iter().rev().map(|&c| (c, d + 1)));
                    }
                }
            }
        }
    }
    // the masters: patterns in their folders, the others as Master-Shapes
    let masters: Vec<(usize, String, u32)> = doc
        .masters()
        .enumerate()
        .filter_map(|(k, m)| {
            let ms = doc.master(m)?;
            let n = ms.header.name.or(ms.header.name_u).map_or_else(|| alloc::format!("Master.{}", ms.header.id), |n| String::from(doc.str(n)));
            Some((k, n, pattern_flags(doc, ms)))
        })
        .collect();
    let folders: [(u64, &'static str, u32); 4] = [(K_MASTERS, F_MASTERS, 0), (K_FILL_PATS, F_FILL, 4), (K_LINE_PATS, F_LINE, 1), (K_LINE_ENDS, F_ENDS, 2)];
    for (fk, label, bit) in folders {
        let list: Vec<&(usize, String, u32)> = masters.iter().filter(|m| if bit == 0 { m.2 & 7 == 0 } else { m.2 & bit != 0 }).collect();
        if node(&mut out, key(fk, 0, 0), 1, !list.is_empty(), Some(label), String::new()) {
            for m in list {
                node(&mut out, key(K_MASTER, 0, m.0 as u32), 2, false, None, m.1.clone());
            }
        }
    }
    let styles: Vec<String> = doc.styles().filter_map(|s| doc.style(s)).map(|s| String::from(s.header.name.or(s.header.name_u).map_or("", |n| doc.str(n)))).collect();
    if node(&mut out, key(K_STYLES, 0, 0), 1, !styles.is_empty(), Some(F_STYLES), String::new()) {
        for (k, s) in styles.into_iter().enumerate() {
            node(&mut out, key(K_STYLE, 0, k as u32), 2, false, None, s);
        }
    }
    let designs: Vec<String> = doc.themes.iter().filter_map(|p| ThemeInfo::parse(&p.data)).map(|t| t.name).collect();
    if node(&mut out, key(K_DESIGNS, 0, 0), 1, !designs.is_empty(), Some(F_DESIGNS), String::new()) {
        for (k, d) in designs.into_iter().enumerate() {
            node(&mut out, key(K_DESIGN, 0, k as u32), 2, false, None, d);
        }
    }
    out
}

// i18n
static PAGE_MENU: [Mi; 4] = [Mi::Cmd(PAGE_RENAME), Mi::Cmd(PAGE_DELETE), Mi::Sep, Mi::Cmd(PAGE_SETUP)];
static SHAPE_MENU: [Mi; 4] = [Mi::Cmd(SHAPE_NAME), Mi::Cmd(EXPLORER_DELETE), Mi::Sep, Mi::Cmd(PANE_SIZEPOS)];
static LAYER_MENU: [Mi; 1] = [Mi::Cmd(LAYER_PROPERTIES)];
// (JD50)
static MASTER_MENU: [Mi; 3] = [Mi::Cmd(MASTER_EDIT), Mi::Cmd(MASTER_PROPS), Mi::Cmd(MASTER_ICON)];
static STYLE_MENU: [Mi; 1] = [Mi::Cmd(STYLE_DEFINE)];

// the menu of a node (None: it has none)
fn menu_of(k: u64) -> Option<&'static [Mi]> {
    match kind(k) {
        K_PAGE => Some(&PAGE_MENU),
        K_SHAPE => Some(&SHAPE_MENU),
        K_LAYER | K_LAYERS => Some(&LAYER_MENU),
        K_MASTER => Some(&MASTER_MENU),
        K_STYLE | K_STYLES => Some(&STYLE_MENU),
        _ => None,
    }
}

/// the pane
pub(crate) fn pane(app: &mut Diagrammer, ui: &mut Ui) {
    ui.next_size(-1, -1);
    ui.box_begin(ID, BOX_V | pad(6), 6);
    let Some(o) = app.opened.as_ref() else {
        ui.empty_state(crate::icons::JD_DRAWING_EXPLORER, t("Keine Zeichnung geöffnet"), t("Öffnen Sie eine Zeichnung, um ihre Seiten, Shapes und Formatvorlagen hier zu sehen."));
        ui.box_end();
        return;
    };
    let st = &mut app.more.panes.explorer;
    // a drawing opened: its tree starts with the drawing and its foreground pages open
    if st.opened_for != Some(o.serial) {
        st.opened_for = Some(o.serial);
        st.tree = TreeState::default();
        st.tree.expanded.insert(key(K_ROOT, 0, 0));
        st.tree.expanded.insert(key(K_FG, 0, 0));
        st.made = None;
    }
    if st.made != Some((o.serial, o.ed.rev)) || st.dirty {
        st.rows = build(&o.doc, &o.name, &st.tree.expanded);
        st.made = Some((o.serial, o.ed.rev));
        st.dirty = false;
    }
    let rows: Vec<TreeRow> = st
        .rows
        .iter()
        .map(|n| TreeRow { key: n.key, depth: n.depth, has_children: n.kids, check: None, icon: 0, label: match n.fixed { Some(k) => t(k), None => n.text.as_str() }, detail: None })
        .collect();
    ui.next_size(-1, -1);
    let ev = ui.tree(ID_TREE, &mut st.tree, &rows, 24);
    let area = ui.last_rect();
    if ev.expanded.is_some() || ev.collapsed.is_some() {
        st.dirty = true;
    }
    let cur = st.tree.cur;
    // the menu of the chosen node: the menu key, a right click on a row (the row is chosen first)
    if let Some(m) = cur.and_then(menu_of) {
        if ui.context_menu(i18n::menu(m)) == 0 && ui.released() & (1 << BTN_RIGHT) != 0 && ui.popup_count() == 0 {
            let (mx, my) = ui.mouse();
            if mx >= area[0] && mx < area[0] + area[2] && my >= area[1] && my < area[1] + area[3] {
                ui.menu_popup(i18n::menu(m));
            }
        }
    }
    ui.box_end();
    if let (true, Some(k)) = (ev.sel_changed, cur) {
        choose(app, ui, k);
    }
    if let Some(k) = ev.activated {
        if matches!(kind(k), K_LAYER | K_LAYERS) {
            ui.cmd_run(LAYER_PROPERTIES, 0);
        }
    }
}

// the page of a node's key and its tab
fn page_of(app: &Diagrammer, k: u64) -> Option<(PageRef, usize)> {
    if !matches!(kind(k), K_PAGE | K_LAYERS | K_SHAPES | K_LAYER | K_SHAPE) {
        return None;
    }
    let o = app.opened.as_ref()?;
    let page = o.doc.pages().nth(part_a(k))?;
    let tab = o.tabs.iter().position(|t| t.page == page)?;
    Some((page, tab))
}

// a node chosen: its page shown, its shape selected
fn choose(app: &mut Diagrammer, ui: &mut Ui, k: u64) {
    // (JD50) a master: the target of Master-Shape bearbeiten, Master-Eigenschaften, Symbol bearbeiten
    if kind(k) == K_MASTER {
        if let Some(m) = chosen_master(app) {
            crate::master_edit::pick(app, m);
        }
        return;
    }
    let Some((page, tab)) = page_of(app, k) else { return };
    if kind(k) == K_SHAPE {
        let s = ShapeRef { owner: Owner::Page(page), slot: part_b(k) };
        crate::cmds_text::show_shape(app, ui, tab, Some(s));
    } else if kind(k) == K_PAGE || app.page_index() != tab {
        crate::cmds_text::show_shape(app, ui, tab, None);
    }
}

/// (JD50) the master chosen in the tree
pub(crate) fn chosen_master(app: &Diagrammer) -> Option<diagram_core::MasterRef> {
    let k = app.more.panes.explorer.tree.cur.filter(|&k| kind(k) == K_MASTER)?;
    app.opened.as_ref()?.doc.masters().nth(part_b(k) as usize)
}

/// (JD50) the style chosen in the tree
pub(crate) fn chosen_style(app: &Diagrammer) -> Option<diagram_core::StyleRef> {
    let k = app.more.panes.explorer.tree.cur.filter(|&k| kind(k) == K_STYLE)?;
    app.opened.as_ref()?.doc.styles().nth(part_b(k) as usize)
}

/// EXPLORER_DELETE can run: a shape or a page is chosen
pub(crate) fn can_delete(app: &Diagrammer) -> bool {
    let cur = app.more.panes.explorer.tree.cur;
    cur.is_some_and(|k| matches!(kind(k), K_SHAPE | K_PAGE) && page_of(app, k).is_some())
}

/// EXPLORER_DELETE: the chosen shape (with what goes along with it, as Entf on the canvas) or
/// page (as Seite löschen)
pub(crate) fn delete(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(k) = app.more.panes.explorer.tree.cur else { return };
    let Some((page, tab)) = page_of(app, k) else { return };
    if app.page_index() != tab {
        crate::cmds_text::show_shape(app, ui, tab, None);
    }
    match kind(k) {
        K_SHAPE => {
            let s = ShapeRef { owner: Owner::Page(page), slot: part_b(k) };
            let Some(o) = app.opened.as_mut() else { return };
            if crate::edit_canvas::delete(o, Owner::Page(page), &[s]).is_ok() {
                app.se.select(&[]);
            }
        }
        K_PAGE => {
            if crate::commands::usable(app, PAGE_DELETE) {
                crate::pages::delete(app, ui);
            }
        }
        _ => {}
    }
    app.more.panes.explorer.tree.cur = None;
    ui.repass();
}
