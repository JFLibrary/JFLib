// stencil_layers -- (JD52, SH-G02) layers and shape categories in JFDiagrammer's stencils: what
// `layer:` and `shape_categories:` (layers.txt beside stencil.txt, a master's header) write, and what a
// drop brings to the page.  The layers follow Visio's own stencil of the kind (their NameU, read from
// Visio 16's stencils): Visio's Wände, Türen und Fenster has exactly these layers on as many masters,
// its Computer und Monitore none, its Standardflussdiagramm Flowchart, its Verbinder Connector, its
// BPMN-Grundformen Flowchart with the flows on Connector, its Fahrzeuge Vehicles (the turning circles
// also Civil Site Work), its Pflanzen Plant with New Trees or New Plants
//
//   stencils/layers/<folder>   every master on the layers its stencil and header give (the master
//                       page's Layer rows: Name in German, NameUniv; User.JFD_Layer<n> with five
//                       names; every shape of it with LayerMember), its msvShapeCategories
//   stencils/layers/known      every layer of every stencil is one of diagram_io's LAYERS (a
//                       stencil with another one does not build), its names in five languages
//   stencils/layers/names      no two layers of LAYERS share a name in a language, whatever the case
//                       (Visio would take them as one)
//   stencils/layers/copies     a master that is a copy in several stencils (the same NameU, the same
//                       text) has the same layers and categories in each (its UniqueID differs: it
//                       counts the stencil's NameU)
//   stencils/layers/drop       a wall, a door and a window dropped in English: the page gets
//                       Building Envelope, Wall, Door, Window named in English; a door dropped in
//                       German takes the page's layers; the shapes on the page's layers

use alloc::collections::BTreeMap;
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

const CONN: &[&str] = &["Connector"];
const TURN: Of = (&["Vehicles", "Civil Site Work"], Some("Site"));
const TREE: Of = (&["Plant", "New Trees"], Some("Site"));

const WANT: [Want; 7] = [
    ("flowchart", (&["Flowchart"], None), &[]),
    ("net_computers", (&[], Some("Network")), &[]),
    ("connectors", (CONN, None), &[]),
    (
        "bpmn",
        (&["Flowchart"], None),
        &[
            ("Text annotation", (&["Callout"], None)),
            ("Sequence flow", (CONN, None)),
            ("Association", (CONN, None)),
            ("Message flow", (CONN, None)),
            ("Group", (&["Container"], None)),
            ("Pool/Lane", (&["Container"], None)),
        ],
    ),
    (
        "site_vehicles",
        (&["Vehicles"], Some("Site")),
        &[
            ("Turning circle truck", TURN),
            ("Turning circle bus", TURN),
            ("Turning circle very large", TURN),
            ("Turning circle large", TURN),
            ("Turning circle small", TURN),
        ],
    ),
    (
        "site_plants",
        (&["Plant", "New Plants"], Some("Site")),
        &[
            ("Deciduous tree A", TREE),
            ("Deciduous tree B", TREE),
            ("Deciduous tree C", TREE),
            ("Conifer A", TREE),
            ("Conifer B", TREE),
            ("Conifer C", TREE),
            ("Evergreen broadleaf tree", TREE),
            ("Palm tree", TREE),
            ("Plant label", (&["Plant", "Notations"], None)),
            // furniture's cactus, a copy: its layers and categories
            ("Cactus", (&["Furniture", "Movable Furnishings"], Some("Furniture"))),
        ],
    ),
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

pub(crate) fn master_shape(d: &Document, m: MasterRef) -> Option<ShapeRef> {
    d.master(m).and_then(|x| x.master_shape()).map(|slot| ShapeRef { owner: Owner::Master(m), slot })
}

pub(crate) fn name_u(d: &Document, m: MasterRef) -> String {
    d.master(m).and_then(|x| x.header.name_u).map(|n| String::from(d.str(n))).unwrap_or_default()
}

// the master page's Layer rows: (Name, NameUniv)
pub(crate) fn layer_rows(d: &Document, m: MasterRef) -> Vec<(String, String)> {
    let Some(sec) = d.sym("Layer") else { return Vec::new() };
    d.section_rows(SheetRef::Master(m), SecKey::one(sec)).into_iter().map(|r| (String::from(r.text("Name").unwrap_or("")), String::from(r.text("NameUniv").unwrap_or("")))).collect()
}

pub(crate) fn user_text(d: &Document, s: SheetRef, row: &str) -> Option<String> {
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

// every layer any stencil names is one of LAYERS with five names (a stencil with another does not
// build); a master copied into several stencils is the same master in each
fn known(h: &mut H) {
    let mut folders: Vec<&'static str> = SOURCES.iter().filter(|s| s.0 == "stencils").map(|s| s.1).collect();
    folders.dedup();
    let mut bad: Vec<String> = Vec::new();
    let mut with = 0;
    // (NameU, the master's text) -> (folder, layers, categories)
    let mut seen: BTreeMap<(String, String), Vec<(&'static str, Vec<(String, String)>, Option<String>)>> = BTreeMap::new();
    for f in folders {
        let files = files_of("stencils", f);
        let Some(st) = files("stencil.txt") else { continue };
        let Some(d) = built(f) else { continue };
        let stems: Vec<String> = st.lines().find_map(|l| l.strip_prefix("masters:")).map(|v| v.split(',').map(|x| String::from(x.trim())).collect()).unwrap_or_default();
        let mut any = false;
        for (k, m) in d.masters().enumerate() {
            let rows = layer_rows(&d, m);
            for (name, univ) in &rows {
                any = true;
                if !stencil::LAYERS.iter().any(|l| l.0 == univ && l.1[0] == name) {
                    bad.push(format!("{f}/{}: {univ} ({name})", name_u(&d, m)));
                }
            }
            let Some(text) = stems.get(k).and_then(|s| files(&format!("{s}.master"))) else { continue };
            let cats = master_shape(&d, m).and_then(|s| user_text(&d, SheetRef::Shape(s), "msvShapeCategories"));
            seen.entry((name_u(&d, m), text)).or_default().push((f, rows, cats));
        }
        with += any as usize;
    }
    let five = stencil::LAYERS.iter().all(|l| l.1.iter().all(|n| !n.is_empty()));
    h.check("stencils/layers/known", bad.is_empty() && five, format!("{with} stencils with layers, {} layers known; unknown {bad:?}", stencil::LAYERS.len()));
    let mut twice: Vec<String> = Vec::new();
    for (i, (u, names)) in stencil::LAYERS.iter().enumerate() {
        for (v, others) in &stencil::LAYERS[..i] {
            twice.extend(names.iter().zip(others).filter(|(a, b)| a.to_lowercase() == b.to_lowercase()).map(|(a, _)| format!("{u} and {v}: {a}")));
        }
    }
    h.check("stencils/layers/names", twice.is_empty(), format!("layers with the same name {twice:?}"));
    let mut copies = 0;
    let mut differ: Vec<String> = Vec::new();
    for ((nu, _), l) in &seen {
        if l.len() < 2 {
            continue;
        }
        copies += 1;
        if l.iter().any(|x| (&x.1, &x.2) != (&l[0].1, &l[0].2)) {
            differ.push(format!("{nu}: {}", l.iter().map(|x| format!("{} {:?} {:?}", x.0, x.1.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), x.2)).collect::<Vec<_>>().join(" | ")));
        }
    }
    h.check("stencils/layers/copies", differ.is_empty() && copies > 0, if differ.is_empty() { format!("{copies} masters copied into several stencils, each the same") } else { differ.join("; ") });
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
