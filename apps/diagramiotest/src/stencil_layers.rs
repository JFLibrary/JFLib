// stencil_layers -- (JD52, SH-G02) layers and shape categories in JFDiagrammer's stencils: what
// `layer:` and `shape_categories:` (stencil.txt, a master's header) write, on the stencils that use
// them so far (flowchart, net_computers, walls), and what a drop brings to the page
//
//   stencils/layers/<folder>   every master on the layers its stencil and header give (the master
//                       page's Layer rows: Name in German, NameUniv; User.JFD_Layer<n> with five
//                       names; every shape of it with LayerMember), its msvShapeCategories
//   stencils/layers/known      every layer of every stencil is one of diagram_io's LAYERS (a
//                       stencil with another one does not build), its names in five languages
//   stencils/layers/drop       a wall, a door and a window dropped in English: the page gets
//                       Wall, Door, Window named in English; a door dropped in German takes the
//                       page's Door; the shapes on the page's layers

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{instance, CellAddr, DocKind, Document, MasterRef, Owner, RowKey, SecKey, ShapeRef, SheetRef};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};

use crate::templates::{files_of, SOURCES};
use crate::H;

// (folder, the stencil's layer, its categories, masters (NameU) on another layer with their categories)
type Want = (&'static str, &'static str, Option<&'static str>, &'static [(&'static str, &'static str, Option<&'static str>)]);

const WANT: [Want; 3] = [
    ("flowchart", "Flowchart", None, &[]),
    ("net_computers", "Network", Some("Network"), &[]),
    (
        "walls",
        "Wall",
        Some("Wall"),
        &[
            ("Door", "Door", Some("Door")),
            ("Double door", "Door", Some("Door")),
            ("Window", "Window", Some("Window")),
            ("Dimension", "Dimension", Some("Dimension")),
            ("Room dimensions", "Dimension", Some("Dimension")),
            ("Callout straight line", "Annotation", Some("Callout")),
        ],
    ),
];

fn built(folder: &'static str) -> Option<Document> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).ok().map(|b| b.doc)
}

fn master_shape(d: &Document, m: MasterRef) -> Option<ShapeRef> {
    d.master(m).and_then(|x| x.master_shape()).map(|slot| ShapeRef { owner: Owner::Master(m), slot })
}

fn name_u(d: &Document, m: MasterRef) -> String {
    d.master(m).and_then(|x| x.header.name_u).map(|n| String::from(d.str(n))).unwrap_or_default()
}

// the master page's Layer rows: (Name, NameUniv)
fn layer_rows(d: &Document, m: MasterRef) -> Vec<(String, String)> {
    let Some(sec) = d.sym("Layer") else { return Vec::new() };
    d.section_rows(SheetRef::Master(m), SecKey::one(sec)).into_iter().map(|r| (String::from(r.text("Name").unwrap_or("")), String::from(r.text("NameUniv").unwrap_or("")))).collect()
}

fn user_text(d: &Document, s: SheetRef, row: &str) -> Option<String> {
    let (sec, r, v) = (d.sym("User")?, d.sym(row)?, d.sym("Value")?);
    d.resolve(s, &CellAddr::row(SecKey::one(sec), RowKey::Named(r), v)).value().text().map(|t| String::from(d.str(t)))
}

fn all_shapes(d: &Document, m: MasterRef) -> Vec<ShapeRef> {
    d.all_shapes(Owner::Master(m)).collect()
}

/// the group "stencils/layers"
pub fn run(h: &mut H) {
    for (folder, layer, cats, other) in WANT {
        let Some(d) = built(folder) else {
            h.check(&format!("stencils/layers/{folder}"), false, String::from("does not build"));
            continue;
        };
        let mut bad: Vec<String> = Vec::new();
        let mut n = 0;
        for m in d.masters() {
            let nu = name_u(&d, m);
            let (want_layer, want_cats) = match other.iter().find(|o| o.0 == nu) {
                Some(o) => (o.1, o.2),
                None => (layer, cats),
            };
            let names = stencil::LAYERS.iter().find(|l| l.0 == want_layer).map(|l| l.1);
            let rows = layer_rows(&d, m);
            let joined = user_text(&d, SheetRef::Master(m), "JFD_Layer1");
            let want_joined = names.map(|n| instance::join_fields(&n));
            let members_ok = all_shapes(&d, m).iter().all(|&s| d.layer_members(s) == alloc::vec![0]);
            let got_cats = master_shape(&d, m).and_then(|s| user_text(&d, SheetRef::Shape(s), "msvShapeCategories"));
            // a master that sets its categories itself keeps them (net_computers: none do)
            let cats_ok = match want_cats {
                Some(c) => got_cats.as_deref() == Some(c),
                None => true,
            };
            let ok = rows.len() == 1 && names.is_some_and(|n| rows[0].0 == n[0]) && rows[0].1 == want_layer && joined == want_joined && members_ok && cats_ok;
            if !ok {
                bad.push(format!("{nu}: layers {rows:?}, JFD_Layer1 {joined:?}, members {members_ok}, categories {got_cats:?}"));
            }
            n += 1;
        }
        h.check(&format!("stencils/layers/{folder}"), bad.is_empty() && n > 0, if bad.is_empty() { format!("{n} masters on their layers") } else { bad.join("; ") });
    }
    known(h);
    drop(h);
}

// every layer any stencil names is one of LAYERS with five names (a stencil with another does not build)
fn known(h: &mut H) {
    let mut folders: Vec<&'static str> = SOURCES.iter().filter(|s| s.0 == "stencils").map(|s| s.1).collect();
    folders.dedup();
    let mut bad: Vec<String> = Vec::new();
    let mut with = 0;
    for f in folders {
        let files = files_of("stencils", f);
        if files("stencil.txt").is_none() {
            continue;
        }
        let Some(d) = built(f) else { continue };
        let mut any = false;
        for m in d.masters() {
            for (name, univ) in layer_rows(&d, m) {
                any = true;
                if !stencil::LAYERS.iter().any(|l| l.0 == univ && l.1[0] == name) {
                    bad.push(format!("{f}/{}: {univ} ({name})", name_u(&d, m)));
                }
            }
        }
        with += any as usize;
    }
    let five = stencil::LAYERS.iter().all(|l| l.1.iter().all(|n| !n.is_empty()));
    h.check("stencils/layers/known", bad.is_empty() && five, format!("{with} stencils with layers, {} layers known; unknown {bad:?}", stencil::LAYERS.len()));
}

// a wall, a door, a window in English, a door in German: the page's layers
fn drop(h: &mut H) {
    let Some(src) = built("walls") else { return };
    let find = |nu: &str| src.masters().find(|&m| name_u(&src, m) == nu);
    let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(pg) = d.pages().next() else { return };
    let mut tx = d.transaction("drop");
    let mut placed: Vec<ShapeRef> = Vec::new();
    for (nu, lang, x) in [("Wall", 1usize, 1.0), ("Door", 1, 3.0), ("Window", 1, 5.0), ("Door", 0, 7.0)] {
        let Some(m) = find(nu) else { continue };
        let Ok(local) = instance::import_master(&mut tx, &src, m) else { continue };
        if let Ok(s) = instance::place(&mut tx, pg, local, x, 1.0, lang) {
            placed.push(s);
        }
    }
    let _ = tx.commit();
    let layers: Vec<(String, String)> = d.layers(pg).iter().map(|l| (String::from(l.text("Name").unwrap_or("")), String::from(l.text("NameUniv").unwrap_or("")))).collect();
    let want: Vec<(String, String)> = ["Wall", "Door", "Window"].iter().map(|n| (String::from(*n), String::from(*n))).collect();
    let members: Vec<Vec<u32>> = placed.iter().map(|&s| d.layer_members(s)).collect();
    let ok = placed.len() == 4 && layers == want && members == [alloc::vec![0], alloc::vec![1], alloc::vec![2], alloc::vec![1]];
    h.check("stencils/layers/drop", ok, format!("page layers {layers:?}, members {members:?}"));
}
