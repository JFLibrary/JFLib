// stencil_layers -- (JD52, SH-G02) layers and shape categories in JFDiagrammer's stencils: what
// `layer:` and `shape_categories:` (stencil.txt, a master's header) write, on the stencils that use
// them so far (flowchart, net_computers, walls), and what a drop brings to the page.  The layers
// follow Visio's own stencil of the kind (their NameU, read from Visio 16's stencils): Visio's
// Wände, Türen und Fenster has exactly these layers on as many masters, its Computer und Monitore
// none, its Standardflussdiagramm Flowchart
//
//   stencils/layers/<folder>   every master on the layers its stencil and header give (the master
//                       page's Layer rows: Name in German, NameUniv; User.JFD_Layer<n> with five
//                       names; every shape of it with LayerMember), its msvShapeCategories
//   stencils/layers/known      every layer of every stencil is one of diagram_io's LAYERS (a
//                       stencil with another one does not build), its names in five languages
//   stencils/layers/drop       a wall, a door and a window dropped in English: the page gets
//                       Building Envelope, Wall, Door, Window named in English; a door dropped in
//                       German takes the page's layers; the shapes on the page's layers

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{instance, CellAddr, DocKind, Document, MasterRef, Owner, RowKey, SecKey, ShapeRef, SheetRef};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};

use crate::templates::{files_of, SOURCES};
use crate::H;

// a master's layers (NameUniv, in order) and categories
type Of = (&'static [&'static str], Option<&'static str>);

// (folder, the stencil's layers and categories, masters (NameU) with others)
type Want = (&'static str, Of, &'static [(&'static str, Of)]);

const BW: &[&str] = &["Building Envelope", "Wall"];

const WANT: [Want; 3] = [
    ("flowchart", (&["Flowchart"], None), &[]),
    ("net_computers", (&[], Some("Network")), &[]),
    (
        "walls",
        (&[], Some("Wall")),
        &[
            ("Wall", (BW, Some("Wall"))),
            ("Room", (BW, Some("Wall"))),
            ("L-shaped room", (BW, Some("Wall"))),
            ("T-shaped room", (BW, Some("Wall"))),
            ("Curved wall", (BW, Some("Wall"))),
            ("Door", (&["Building Envelope", "Door"], Some("Door"))),
            ("Double door", (&["Building Envelope", "Door"], Some("Door"))),
            ("Opening", (&["Building Envelope", "Door"], Some("Wall"))),
            ("Window", (&["Building Envelope", "Window"], Some("Window"))),
            ("Pillar", (&["Building Envelope", "Column"], Some("Wall"))),
            ("Corner pillar", (&["Building Envelope", "Column"], Some("Wall"))),
            ("Area", (&["Space"], Some("Wall"))),
            ("Dimension", (&["Dimensions"], Some("Dimension"))),
            ("Room dimensions", (&["Dimensions"], Some("Dimension"))),
            ("Callout straight line", (&["Notations"], Some("Callout"))),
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
    for (folder, (layers, cats), other) in WANT {
        let Some(d) = built(folder) else {
            h.check(&format!("stencils/layers/{folder}"), false, String::from("does not build"));
            continue;
        };
        let mut bad: Vec<String> = Vec::new();
        let mut n = 0;
        for m in d.masters() {
            let nu = name_u(&d, m);
            let (want_layers, want_cats) = match other.iter().find(|o| o.0 == nu) {
                Some(o) => o.1,
                None => (layers, cats),
            };
            let rows = layer_rows(&d, m);
            // each row: its NameUniv, its German name, JFD_Layer<n> with the five names
            let rows_ok = rows.len() == want_layers.len()
                && rows.iter().zip(want_layers).enumerate().all(|(k, (r, w))| {
                    let five = stencil::LAYERS.iter().find(|l| l.0 == *w).map(|l| l.1);
                    let joined = user_text(&d, SheetRef::Master(m), &format!("JFD_Layer{}", k + 1));
                    r.1 == *w && five.is_some_and(|f| r.0 == f[0]) && joined == five.map(|f| instance::join_fields(&f))
                });
            let on: Vec<u32> = (0..want_layers.len() as u32).collect();
            let members_ok = all_shapes(&d, m).iter().all(|&s| d.layer_members(s) == on);
            let got_cats = master_shape(&d, m).and_then(|s| user_text(&d, SheetRef::Shape(s), "msvShapeCategories"));
            let cats_ok = match want_cats {
                Some(c) => got_cats.as_deref() == Some(c),
                None => true,
            };
            if !(rows_ok && members_ok && cats_ok) {
                bad.push(format!("{nu}: layers {rows:?}, members {members_ok}, categories {got_cats:?}"));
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
    let want: Vec<(String, String)> = ["Building envelope", "Wall", "Door", "Window"].iter().zip(["Building Envelope", "Wall", "Door", "Window"]).map(|(n, u)| (String::from(*n), String::from(u))).collect();
    let members: Vec<Vec<u32>> = placed.iter().map(|&s| d.layer_members(s)).collect();
    let ok = placed.len() == 4 && layers == want && members == [alloc::vec![0, 1], alloc::vec![0, 2], alloc::vec![0, 3], alloc::vec![0, 2]];
    h.check("stencils/layers/drop", ok, format!("page layers {layers:?}, members {members:?}"));
}
