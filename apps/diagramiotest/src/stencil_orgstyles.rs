// stencil_orgstyles -- (JD49) the ten other organization chart styles of Geschäft › Organigramm
// (apps/JFDiagrammer/stencils/org_*, SH-045 to SH-055 beside SH-049 Karten of stencil_orgchart.rs),
// written by make_orgstyles.py from make_orgchart.py's cards; own sources only
//
//   diagramiotest --write-jd49-probe DIR   probeblatt-jd49.png (and .vsdx, -kontur.png,
//                       -kontrast.png): Führung, Leitung, Position and Freie Stelle of every style,
//                       Karten first to compare, a Leitung with the photo's place; two small charts
//                       (seven persons, an assistant, a team frame) built by orgchart::data in two
//                       styles

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::catalog;
use diagram_core::orgchart::{self, data};
use diagram_core::formula::Engine;
use diagram_core::instance::MasterTexts;
use diagram_core::{instance, layout, ops, structure, Document, Owner, PageRef, ShapeRef, SheetRef, Transaction, Value};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;

use crate::stencil_orgchart::{built, clock, in_design, recalc_shape, render_page, set_prop, set_user};
use crate::stencil_structs::{none, put, sheet_doc};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the styles: folder, key (User.JFD_OrgDesign, the NameU's suffix), German name, SH number; SH-049
/// Karten first ("" key: its NameU have none)
pub(crate) const STYLES: [(&str, &str, &str, &str); 11] = [
    ("orgchart", "", "Karten", "SH-049"),
    ("org_pips", "Pips", "Augenzahl", "SH-045"),
    ("org_petals", "Petals", "Blütenblätter", "SH-046"),
    ("org_bound", "Bound", "Eingebunden", "SH-047"),
    ("org_belt", "Belt", "Gürtel", "SH-048"),
    ("org_notch", "Notch", "Kerbe", "SH-050"),
    ("org_coin", "Coin", "Münze", "SH-051"),
    ("org_perspective", "Perspective", "Perspektive", "SH-052"),
    ("org_shapes", "Shape mix", "Formenspiel", "SH-053"),
    ("org_stone", "Stone", "Stein", "SH-054"),
    ("org_slate", "Slate", "Tafel", "SH-055"),
];

/// the styles whose word Visio's own organization chart masters carry ("Executive Coin"): their
/// cards' NameU end in " JFD" (stencils/README.md: in Visio's drawings those masters have
/// MatchByName=1, a drop of a master of the same NameU becomes Visio's card)
pub(crate) const VISIO_WORDS: [&str; 8] = ["Pips", "Petals", "Bound", "Belt", "Notch", "Coin", "Perspective", "Stone"];

/// the NameU of master `base` ("Executive", "Team frame" ...) in style `key`
pub(crate) fn name_u(base: &str, key: &str) -> String {
    if key.is_empty() {
        String::from(base)
    } else if BASES[..7].contains(&base) && VISIO_WORDS.contains(&key) {
        format!("{base} {key} JFD")
    } else {
        format!("{base} {key}")
    }
}

// the probe sheet's page (mm)
const PW: f64 = 560.0;
const PH: f64 = 340.0;

// a card of master `nu` centred at (x, y) mm with a person (None: the master's texts), the photo's
// place shown
#[allow(clippy::too_many_arguments)]
fn card(tx: &mut Transaction, eng: &mut diagram_core::formula::Engine, src: &Document, page: PageRef, nu: &str, at: (f64, f64), person: Option<(&str, &str)>, photo: bool) -> Option<ShapeRef> {
    let s = put(tx, src, page, nu, at, (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, s);
    if photo {
        set_user(tx, eng, s, "JFD_ShowPhoto", 1.0);
    }
    if let Some((n, t)) = person {
        set_prop(tx, eng, s, "Name", n);
        set_prop(tx, eng, s, "Title", t);
    }
    recalc_shape(tx, eng, s);
    Some(s)
}

// the persons of the small charts: ID, name, title, reports to, kind
const PEOPLE: [[&str; 5]; 7] = [
    ["1", "Dr. Anna Berger", "Geschäftsführerin", "", ""],
    ["2", "Paul Krüger", "Assistenz", "1", "Assistant"],
    ["3", "Jonas Weber", "Leitung Vertrieb", "1", ""],
    ["4", "Sara Novak", "Leitung Entwicklung", "1", ""],
    ["5", "Lea Schmidt", "Innendienst", "3", ""],
    ["6", "Mehmet Yilmaz", "Außendienst", "3", ""],
    ["7", "Nina Hoffmann", "Softwareentwicklung", "4", ""],
];

// a small chart in style `st` (an index into STYLES) with the top left corner of its cards and lines
// at (x, y) mm -> its cards (in the order of PEOPLE)
fn chart(tx: &mut Transaction, eng: &mut diagram_core::formula::Engine, page: PageRef, st: usize, at: (f64, f64)) -> Option<Vec<ShapeRef>> {
    let (folder, key, _, _) = STYLES[st];
    let src = built(folder).ok()?;
    for m in src.masters() {
        instance::import_master(tx, &src, m).ok()?;
    }
    let columns: Vec<String> = ["ID", "Name", "Title", "Reports to", "Kind"].iter().map(|s| String::from(*s)).collect();
    let rows: Vec<Vec<String>> = PEOPLE.iter().map(|r| r.iter().map(|s| String::from(*s)).collect()).collect();
    let r = data::read(&columns, &rows, &data::Mapping::guess(&columns));
    if !r.ok() {
        out(&format!("error: the table: {:?}\n", r.problems));
        return None;
    }
    let masters = data::Masters::of_design(tx.doc(), key);
    data::build(tx, eng, page, &r.persons, &masters, [at.0 * MM, at.1 * MM]).ok()
}

// the cards of a chart and their lines moved so that their box's top left corner is at (x, y) mm
fn move_chart(tx: &mut Transaction, eng: &mut diagram_core::formula::Engine, page: PageRef, cards: &[ShapeRef], at: (f64, f64)) -> Option<()> {
    let owner = Owner::Page(page);
    let ch = orgchart::chart(tx.doc(), owner);
    let mut all = cards.to_vec();
    all.extend(cards.iter().filter_map(|c| ch.line.get(c).copied()));
    let b = ops::bounds(tx.doc(), &all)?;
    let d = [at.0 * MM - b[0], at.1 * MM - b[3]];
    let moves: Vec<(ShapeRef, [f64; 2])> = cards.iter().map(|&c| (c, d)).collect();
    let moved = layout::move_nodes(tx, eng, owner, &moves).ok()?;
    layout::reroute(tx, eng, owner, &moved, layout::Routing::Follow, false).ok()
}

// the team frame of style `st` around Lea Schmidt and Mehmet Yilmaz (the 5th and 6th card)
fn team_frame(tx: &mut Transaction, eng: &mut diagram_core::formula::Engine, page: PageRef, st: usize, cards: &[ShapeRef]) -> Option<()> {
    let (folder, key, _, _) = STYLES[st];
    let src = built(folder).ok()?;
    let team = [cards[4], cards[5]];
    let b = ops::bounds(tx.doc(), &team)?;
    let (m, head) = (5.0 * MM, 9.0 * MM);
    let (w, h) = ((b[2] - b[0]) + 2.0 * m, (b[3] - b[1]) + 2.0 * m + head);
    let cx = (b[0] + b[2]) * 0.5;
    let cy = b[1] - m + h * 0.5;
    let f = put(tx, &src, page, &name_u("Team frame", key), (cx / MM, cy / MM), (w / MM, h / MM), Some("Vertrieb"), &none)?;
    recalc_shape(tx, eng, f);
    structure::settle(tx, eng, Owner::Page(page), &team, true).ok()?;
    Some(())
}

fn probe_doc() -> Option<(Document, PageRef)> {
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    doc.fields.now = clock();
    let mut tx = doc.transaction("probe");
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 6.0), Some(t), &none);
    };
    label(&mut tx, PW * 0.5, PH - 7.0, PW - 20.0, "JD49 Probeblatt: Organigramm-Stile im NetLab-Stil (Design NetLab) – je Stil Führung, Leitung, Position, Freie Stelle und eine Leitung mit Foto-Platz; rechts zwei kleine Organigramme (Münze, Perspektive)");
    // the two small charts first (orgchart::data::build lays out every tree of the page), with
    // twice the spacing: room for the team frame's heading between a manager and its team
    tx.set_user(SheetRef::Page(page), orgchart::SPACING, Value::Num(2.0), None).ok()?;
    let cx = 345.0;
    label(&mut tx, cx + 100.0, PH - 17.0, 200.0, "Münze (SH-051), Teamrahmen um das Team Vertrieb");
    let a1 = (cx, PH - 24.0);
    let c1 = chart(&mut tx, eng, page, 6, a1)?;
    label(&mut tx, cx + 100.0, PH - 180.0, 200.0, "Perspektive (SH-052), Teamrahmen um das Team Vertrieb");
    let c2 = chart(&mut tx, eng, page, 7, (cx, PH - 187.0))?;
    // the second build laid out the first chart beside it: back to its place, then the frames
    move_chart(&mut tx, eng, page, &c1, a1)?;
    team_frame(&mut tx, eng, page, 6, &c1)?;
    team_frame(&mut tx, eng, page, 7, &c2)?;
    // the columns: kind, person, photo
    let cols: [(&str, Option<(&str, &str)>, bool, &str); 5] = [
        ("Executive", Some(("Dr. Anna Berger", "Geschäftsführerin")), false, "Führung"),
        ("Manager", Some(("Jonas Weber", "Leitung Vertrieb")), false, "Leitung"),
        ("Position", Some(("Lea Schmidt", "Innendienst")), false, "Position"),
        ("Vacancy", None, false, "Freie Stelle"),
        ("Manager", Some(("Sara Novak", "Leitung Entwicklung")), true, "Leitung mit Foto-Platz"),
    ];
    let x0 = 64.0;
    let dx = 56.0;
    for (c, (_, _, _, what)) in cols.iter().enumerate() {
        label(&mut tx, x0 + c as f64 * dx, PH - 17.0, 54.0, what);
    }
    for (row, (folder, key, de, sh)) in STYLES.iter().enumerate() {
        let src = match built(folder) {
            Ok(d) => d,
            Err(e) => {
                out(&format!("error: {e}\n"));
                return None;
            }
        };
        let y = PH - 33.0 - row as f64 * 27.5;
        let what = if key.is_empty() { format!("{sh} {de} (zum Vergleich)") } else { format!("{sh} {de}") };
        label(&mut tx, 18.0, y, 34.0, &what);
        for (c, (kind, person, photo, _)) in cols.iter().enumerate() {
            card(&mut tx, eng, &src, page, &name_u(kind, key), (x0 + c as f64 * dx, y), *person, *photo);
        }
    }
    let tops: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(page)).collect();
    for s in tops {
        recalc_shape(&mut tx, eng, s);
    }
    let _ = tx.commit();
    let ch = orgchart::chart(&doc, Owner::Page(page));
    out(&format!("probe: {} cards, {} lines, {} roots\n", ch.cards.len(), ch.line.len(), ch.roots.len()));
    Some((doc, page))
}

/// diagramiotest --write-jd49-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Some((mut doc, page)) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd49.vsdx"));
    ok &= render_page(&mut doc, page, &format!("{dir}/probeblatt-jd49.png"), 110.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd49-kontur.png"), (catalog::CONTRAST, "probeblatt-jd49-kontrast.png")] {
        if let Some(mut other) = in_design(&doc, id) {
            ok &= render_page(&mut other, page, &format!("{dir}/{file}"), 90.0);
        }
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks
//
//   stencils/orgstyles/<folder>/<measure>   both measures build; write -> read is the same; the 15
//                       masters in SH-049's order with the style's name in their NameU, five
//                       languages, the first six quick, category orgstyles; the engine keeps nothing
//   stencils/orgstyles/names   every NameU of the ten stencils once, and in no other stencil
//   stencils/orgstyles/<folder>/cards   each card has SH-049's card of its kind's shape data, text
//                       fields, character rows and connection points, its kind and style, the photo
//                       slot and the text block inside the card
//   stencils/orgstyles/drop   every master of every style dropped in French and recalculated: no
//                       error values
//   stencils/orgstyles/switch   a chart built from SH-049's cards (orgchart::data) in every style
//                       and back (orgchart::set_design): the cards, the tree, the places, the data
//                       and a photo stay
//   stencils/orgstyles/design/<design>   each style's Führung shows the full variant colour of its
//                       kind somewhere (a part, or Formenspiel's card the design's fill of it)

/// the masters of a style's stencil (NameU without the style's name and " JFD"), SH-049's order
const BASES: [&str; 15] = [
    "Executive",
    "Manager",
    "Position",
    "Assistant",
    "Consultant",
    "Vacancy",
    "Staff",
    "Reporting line",
    "Dotted-line report",
    "Additional direct report",
    "Team frame",
    "Three positions",
    "Multiple shapes",
    "Title/Date",
    "Title",
];

// the rows of section `sec` of master shape `nu` in `doc`: their names (or indices) and, for
// Property rows, their labels
fn rows_of(doc: &Document, nu: &str, sec: &str) -> Vec<String> {
    let Some(m) = doc.master_by_name_u(nu) else { return Vec::new() };
    let Some(slot) = doc.master(m).and_then(|x| x.master_shape()) else { return Vec::new() };
    let sheet = SheetRef::Shape(ShapeRef { owner: Owner::Master(m), slot });
    let Some(k) = doc.sym(sec) else { return Vec::new() };
    doc.section_rows(sheet, diagram_core::SecKey::one(k))
        .iter()
        .map(|r| format!("{}{}", r.name().unwrap_or("#"), r.text("Label").map(|l| format!("={l}")).unwrap_or_default()))
        .collect()
}

/// the group "stencils/orgstyles"
pub fn run(h: &mut H) {
    let karten = match built("orgchart") {
        Ok(d) => d,
        Err(e) => {
            h.check("stencils/orgstyles", false, e);
            return;
        }
    };
    let mut docs: Vec<(usize, Document)> = Vec::new();
    for (i, &(folder, key, _, _)) in STYLES.iter().enumerate().skip(1) {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/orgstyles/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
            let bytes = match stencil::build_vssx(&files_of("stencils", folder), m) {
                Ok((_, b)) => b,
                Err(e) => {
                    h.check(&tag, false, format!("{e}"));
                    continue;
                }
            };
            let Some(mut doc) = crate::stencils::read_back(h, &format!("{tag}/roundtrip"), &bytes) else { continue };
            let names: Vec<String> = doc.masters().map(|mr| MasterTexts::of(&doc, mr).name_u).collect();
            let want: Vec<String> = BASES.iter().map(|b| name_u(b, key)).collect();
            let five = doc.masters().all(|mr| {
                let t = MasterTexts::of(&doc, mr);
                t.names.iter().chain(t.prompts.iter()).chain(t.keywords.iter()).all(|x| !x.is_empty())
            });
            let quick_ok = doc.masters().enumerate().all(|(k, mr)| MasterTexts::of(&doc, mr).quick == (k < 6));
            let st = instance::StencilTexts::of(&doc);
            h.check(
                &format!("{tag}/masters"),
                names == want && five && quick_ok && st.category == "orgstyles" && st.names.iter().all(|x| !x.is_empty()),
                format!("{} masters {names:?}, five languages {five}, the first six quick {quick_ok}, category {}", names.len(), st.category),
            );
            doc.fields.now = stencil::BUILD_CLOCK;
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if m == Measure::Metric {
                docs.push((i, doc));
            }
        }
    }
    names(h);
    for (i, doc) in &docs {
        cards(h, &karten, *i, doc);
        helpers(h, *i, doc);
    }
    room(h, &karten, &docs);
    starters(h, &karten, &docs);
    drop_all(h, &docs);
    switch(h, &karten, &docs);
    designs(h, &docs);
}

// every NameU of the ten stencils once (they are new), none in another stencil
fn names(h: &mut H) {
    use alloc::collections::BTreeMap;
    let ours: Vec<&str> = STYLES.iter().skip(1).map(|s| s.0).collect();
    let mut seen: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (folder, nu) in crate::templates::master_names() {
        seen.entry(nu).or_default().push(folder);
    }
    let mut count = 0;
    let mut bad = Vec::new();
    for (nu, folders) in &seen {
        if folders.iter().any(|f| ours.contains(f)) {
            count += 1;
            if folders.len() > 1 {
                bad.push(format!("{nu} {folders:?}"));
            }
        }
    }
    // (JD49) none as Visio names its own (a card of Coin "Executive Coin", not "Executive Coin JFD")
    for key in VISIO_WORDS {
        for base in &BASES[..7] {
            let bare = format!("{base} {key}");
            if let Some(f) = seen.get(&bare) {
                bad.push(format!("{bare} {f:?}: the NameU of Visio's own master (without \" JFD\")"));
            }
        }
    }
    h.check("stencils/orgstyles/names", count == 150 && bad.is_empty(), format!("{count} NameU, also elsewhere, twice or as Visio's {bad:?}"));
}

// the cards of style i: SH-049's data, fields, characters and points; kind, style, slot, text block
fn cards(h: &mut H, karten: &Document, i: usize, doc: &Document) {
    let (folder, key, _, _) = STYLES[i];
    let mut bad = Vec::new();
    for base in &BASES[..7] {
        let nu = name_u(base, key);
        for sec in ["Property", "Field", "Character", "Connection"] {
            let (a, b) = (rows_of(karten, base, sec), rows_of(doc, &nu, sec));
            if a != b || a.is_empty() {
                bad.push(format!("{nu} {sec}: {b:?} (Karten {a:?})"));
            }
        }
        let Some(m) = doc.master_by_name_u(&nu) else {
            bad.push(format!("{nu} missing"));
            continue;
        };
        let Some(slot) = doc.master(m).and_then(|x| x.master_shape()) else { continue };
        let s = ShapeRef { owner: Owner::Master(m), slot };
        if orgchart::kind(doc, s).map(orgchart::Kind::name_u) != Some(*base) || !orgchart::same_design(&orgchart::design(doc, s), key) {
            bad.push(format!("{nu}: kind {:?}, style {:?}", orgchart::kind(doc, s), orgchart::design(doc, s)));
        }
        let n = |c: &str| crate::stencil_orgchart::num(doc, s, c);
        let u = |c: &str| structure::user_num(doc, s, c).unwrap_or(f64::NAN);
        let (w, hh) = (n("Width"), n("Height"));
        let e = 1e-6;
        let (pl, pb, ps) = (u("PL"), u("PB"), u("PS"));
        let slot_in = pl >= -e && pb >= -e && pl + ps <= w + e && pb + ps <= hh + e && ps > 0.2;
        let (tx, ty, tw, th) = (n("TxtPinX"), n("TxtPinY"), n("TxtWidth"), n("TxtHeight"));
        let text_in = tx - tw * 0.5 >= -e && tx + tw * 0.5 <= w + e && ty - th * 0.5 >= -e && ty + th * 0.5 <= hh + e && tw >= 0.95;
        if !slot_in || !text_in {
            bad.push(format!("{nu}: {w:.3} x {hh:.3} in, slot {pl:.3} {pb:.3} {ps:.3}, text {tx:.3} {ty:.3} {tw:.3} x {th:.3}"));
        }
    }
    h.check(&format!("stencils/orgstyles/{folder}/cards"), bad.is_empty(), format!("7 cards, {bad:?}"));
}

// the titles and the markers of style i: their parts inside their box; a title's text right of its
// emblem (User.M), a marker made of small cards (no card itself)
fn helpers(h: &mut H, i: usize, doc: &Document) {
    let (folder, key, _, _) = STYLES[i];
    let mut bad = Vec::new();
    let e = 1e-6;
    for base in ["Three positions", "Multiple shapes", "Title/Date", "Title"] {
        let nu = name_u(base, key);
        let Some(m) = doc.master_by_name_u(&nu) else {
            bad.push(format!("{nu} missing"));
            continue;
        };
        let Some(slot) = doc.master(m).and_then(|x| x.master_shape()) else { continue };
        let s = ShapeRef { owner: Owner::Master(m), slot };
        let gf = ops::frame(doc, s);
        let parts = crate::stencil_orgchart::tree(doc, s);
        let inside = |p: [f64; 2]| gf.local(p).is_some_and(|q| q[0] >= -e && q[1] >= -e && q[0] <= gf.w + e && q[1] <= gf.h + e);
        let outside: Vec<usize> = (1..parts.len()).filter(|&k| !ops::frame(doc, parts[k]).corners().iter().all(|&p| inside(p))).collect();
        let n = |c: &str| crate::stencil_orgchart::num(doc, s, c);
        let ok = if base.starts_with("Title") {
            let m = structure::user_num(doc, s, "M").unwrap_or(f64::NAN);
            n("TxtPinX") - n("TxtWidth") * 0.5 + e >= m && parts.len() >= 2
        } else {
            orgchart::kind(doc, s).is_none() && orgchart::expand_of(doc, s).is_some() && parts.len() >= if base == "Three positions" { 6 } else { 4 }
        };
        if !ok || !outside.is_empty() {
            bad.push(format!("{nu}: {} parts, outside {outside:?}", parts.len() - 1));
        }
    }
    h.check(&format!("stencils/orgstyles/{folder}/helpers"), bad.is_empty(), format!("4 helpers, {bad:?}"));
}

// beside a photo each card leaves its text at least 27.5 mm (a 50 mm card: „Geschäftsführung“ in
// one line; Mitarbeitende: names, no less than SH-049's card) and no less than SH-049's card, the
// photo left of the text
fn room(h: &mut H, karten: &Document, docs: &[(usize, Document)]) {
    let Some((mut doc, page)) = sheet_doc(900.0, 900.0) else { return };
    let mut tx = doc.transaction("room");
    let mut eng = Engine::new();
    let mut width = |tx: &mut Transaction, src: &Document, nu: &str, at: (f64, f64)| -> Option<(f64, bool)> {
        let s = put(tx, src, page, nu, at, (0.0, 0.0), None, &none)?;
        recalc_shape(tx, &mut eng, s);
        set_user(tx, &mut eng, s, "JFD_ShowPhoto", 1.0);
        recalc_shape(tx, &mut eng, s);
        let doc = tx.doc();
        let n = |c: &str| crate::stencil_orgchart::num(doc, s, c);
        let u = |c: &str| structure::user_num(doc, s, c).unwrap_or(f64::NAN);
        let left = n("TxtPinX") - n("TxtWidth") * 0.5;
        Some((n("TxtWidth"), u("PL") + u("PS") <= left + 1e-6))
    };
    let mut bad = Vec::new();
    // the least room (mm) more than needed, and where
    let mut least = (f64::INFINITY, String::new());
    for (k, base) in BASES[..7].iter().enumerate() {
        let Some((karten_w, _)) = width(&mut tx, karten, base, (30.0, 30.0 + 40.0 * k as f64)) else {
            bad.push(format!("Karten {base}?"));
            continue;
        };
        let want = if *base == "Staff" { karten_w } else { karten_w.max(27.5 * MM) };
        for (col, (i, src)) in docs.iter().enumerate() {
            let nu = name_u(base, STYLES[*i].1);
            match width(&mut tx, src, &nu, (90.0 + 60.0 * col as f64, 30.0 + 40.0 * k as f64)) {
                Some((w, left)) if w + 1e-9 >= want && left => {
                    if (w - want) / MM < least.0 {
                        least = ((w - want) / MM, nu);
                    }
                }
                got => bad.push(format!("{nu}: {got:?}, Karten {karten_w:.3} in, wanted {want:.3} in")),
            }
        }
    }
    let _ = tx.commit();
    h.check("stencils/orgstyles/room", bad.is_empty(), format!("70 cards with a photo, least {:.1} mm to spare ({}), {bad:?}", least.0, least.1));
}

// (VL-30) the template Organigramm's starters in four styles, as Visio's starters offer them: the
// starter Beispiel with the style's cards and lines (every card of the style, the same tree, laid
// out, nothing overlapping, the lines glued), opening the style's stencil and callouts
fn starters(h: &mut H, karten: &Document, docs: &[(usize, Document)]) {
    let callouts = match built("callouts") {
        Ok(d) => d,
        Err(e) => {
            h.check("stencils/orgstyles/starters", false, e);
            return;
        }
    };
    let lookup = |stem: &str| -> Option<Document> {
        match stem {
            "orgchart" => Some(karten.clone()),
            "callouts" => Some(callouts.clone()),
            _ => docs.iter().find(|(i, _)| STYLES[*i].0 == stem).map(|(_, d)| d.clone()),
        }
    };
    let forms = match diagram_io::template::build(&files_of("templates", "orgchart"), Measure::Metric, &lookup) {
        Ok(f) => f,
        Err(e) => {
            h.check("stencils/orgstyles/starters", false, format!("templates/orgchart/{e}"));
            return;
        }
    };
    let tree = |doc: &Document| -> Vec<(String, String)> {
        let Some(page) = doc.pages().next() else { return Vec::new() };
        let ch = orgchart::chart(doc, Owner::Page(page));
        let mut v: Vec<(String, String)> = ch.cards.iter().map(|&c| (orgchart::field(doc, c, "Name"), ch.superior.get(&c).map(|&s| orgchart::field(doc, s, "Name")).unwrap_or_default())).collect();
        v.sort();
        v
    };
    let Some(sample) = forms.iter().find(|b| b.starter.as_deref() == Some("sample")) else {
        h.check("stencils/orgstyles/starters", false, String::from("no starter sample"));
        return;
    };
    let want = tree(&sample.doc);
    let mut bad = Vec::new();
    let mut seen = 0;
    for &(folder, key, name, _) in STYLES.iter().filter(|s| ["Belt", "Coin", "Notch", "Shape mix"].contains(&s.1)) {
        let stem = &folder[4..];
        let Some(b) = forms.iter().find(|b| b.starter.as_deref() == Some(stem)) else {
            bad.push(format!("{name}: no starter {stem}"));
            continue;
        };
        seen += 1;
        let doc = &b.doc;
        let Some(page) = doc.pages().next() else { continue };
        let owner = Owner::Page(page);
        let ch = orgchart::chart(doc, owner);
        let styled = ch.cards.iter().all(|&c| orgchart::same_design(&orgchart::design(doc, c), key));
        let moves = orgchart::plan(doc, owner, &ch.roots, &orgchart::Opts::from_page(doc, page)).len();
        let tops: Vec<ShapeRef> = doc.top_shapes(owner).filter(|&s| !diagram_core::glue::is_one_d(doc, s)).collect();
        let o = crate::stencil_orgchart::overlaps(doc, &tops);
        let glued = crate::stencil_orgchart::lines_glued(doc, &ch);
        let windows: Vec<String> = diagram_io::template::stencil_windows(doc).into_iter().map(|w| w.document).collect();
        let want_w = [stencil::file_name(folder, Measure::Metric), stencil::file_name("callouts", Measure::Metric)];
        if tree(doc) != want || !styled || moves != 0 || !o.is_empty() || glued != 9 || windows != want_w {
            bad.push(format!("{name}: tree {}, styled {styled}, moves {moves}, overlaps {o:?}, {glued} lines glued, stencils {windows:?}", tree(doc) == want));
        }
    }
    h.check("stencils/orgstyles/starters", seen == 4 && bad.is_empty() && want.len() == 11, format!("{seen} starters like Beispiel ({} cards), {bad:?}", want.len()));
}

// every master of every style dropped in French, recalculated
fn drop_all(h: &mut H, docs: &[(usize, Document)]) {
    let Some((mut doc, page)) = sheet_doc(900.0, 900.0) else { return };
    doc.fields.now = clock();
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
    for (row, (_, src)) in docs.iter().enumerate() {
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            match instance::import_master(&mut tx, src, m).and_then(|l| instance::place(&mut tx, page, l, 1.5 + 2.3 * i as f64, 1.5 + 3.0 * row as f64, fr)) {
                Ok(s) => {
                    let sheets: Vec<SheetRef> = crate::stencil_orgchart::tree(tx.doc(), s).into_iter().map(SheetRef::Shape).collect();
                    kept += eng.recalc(&mut tx, &sheets).map_or(usize::MAX / 2, |r| r.kept.len());
                    placed += 1;
                }
                Err(e) => fail.push_str(&format!(" {nu}: {e:?}")),
            }
        }
    }
    let _ = tx.commit();
    let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
    h.check("stencils/orgstyles/drop", fail.is_empty() && placed == docs.len() * 15 && kept == 0 && bad.is_empty(), format!("{placed} instances, recalc kept {kept}, errors {bad:?}{fail}"));
}

// a PNG's header, 40 x 20 pixels (all orgchart::set_photo reads)
fn photo_png() -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend(40u32.to_be_bytes());
    png.extend(20u32.to_be_bytes());
    png.extend([8, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    png.extend(b"IEND");
    png
}

// a chart of SH-049's cards in every style and back
fn switch(h: &mut H, karten: &Document, docs: &[(usize, Document)]) {
    let Some((mut doc, page)) = sheet_doc(420.0, 297.0) else { return };
    let owner = Owner::Page(page);
    let mut tx = doc.transaction("build");
    let mut eng = Engine::new();
    for m in karten.masters() {
        let _ = instance::import_master(&mut tx, karten, m);
    }
    let columns: Vec<String> = ["ID", "Name", "Title", "Reports to", "Kind"].iter().map(|s| String::from(*s)).collect();
    let rows: Vec<Vec<String>> = PEOPLE.iter().map(|r| r.iter().map(|s| String::from(*s)).collect()).collect();
    let r = data::read(&columns, &rows, &data::Mapping::guess(&columns));
    let masters = data::Masters::of_design(tx.doc(), "");
    let Ok(cards) = data::build(&mut tx, &mut eng, page, &r.persons, &masters, [20.0 * MM, 270.0 * MM]) else {
        h.check("stencils/orgstyles/switch", false, String::from("no chart"));
        return;
    };
    // a photo on Jonas Weber
    let png = photo_png();
    let _ = orgchart::set_photo(&mut tx, &mut eng, cards[2], &png);
    let _ = tx.commit();
    let shape = |doc: &Document| -> Vec<(String, String, [i64; 2])> {
        let ch = orgchart::chart(doc, owner);
        let mut v: Vec<(String, String, [i64; 2])> = ch
            .cards
            .iter()
            .map(|&c| {
                let p = ops::frame(doc, c).centre();
                let sup = ch.superior.get(&c).map(|&s| orgchart::field(doc, s, "Name")).unwrap_or_default();
                (orgchart::field(doc, c, "Name"), sup, [diagram_core::formula::math::round(p[0] * 1e4) as i64, diagram_core::formula::math::round(p[1] * 1e4) as i64])
            })
            .collect();
        v.sort();
        v
    };
    let before = shape(&doc);
    let mut bad = Vec::new();
    let mut targets: Vec<(usize, &Document)> = docs.iter().map(|(i, d)| (*i, d)).collect();
    targets.push((0, karten));
    for (i, src) in targets {
        let key = STYLES[i].1;
        let mut tx = doc.transaction("style");
        let mut eng = Engine::new();
        let mut ms = alloc::collections::BTreeMap::new();
        for (k, &m) in &data::Masters::of(src).cards {
            if let Ok(l) = instance::import_master(&mut tx, src, m) {
                ms.insert(*k, l);
            }
        }
        let all = orgchart::chart(tx.doc(), owner).cards;
        let new = orgchart::set_design(&mut tx, &mut eng, &all, &ms, key, 0);
        let _ = tx.commit();
        let now = shape(&doc);
        let ch = orgchart::chart(&doc, owner);
        let styled = ch.cards.iter().all(|&c| orgchart::same_design(&orgchart::design(&doc, c), key));
        let jonas = ch.cards.iter().copied().find(|&c| orgchart::field(&doc, c, "Name") == "Jonas Weber");
        let photo = jonas.is_some_and(|c| orgchart::photos(&doc, c).len() == 1);
        if new.as_ref().map_or(true, |n| n.len() != 7) || now != before || !styled || !photo {
            bad.push(format!("{}: {:?} new, tree and places {}, styled {styled}, photo {photo}", STYLES[i].2, new.map(|n| n.len()), now == before));
        }
    }
    h.check("stencils/orgstyles/switch", bad.is_empty(), format!("7 cards through {} styles and back, {bad:?}", docs.len()));
}

// each style's Führung in each design: the full variant colour of its kind somewhere
fn designs(h: &mut H, docs: &[(usize, Document)]) {
    let Some((mut doc, page)) = sheet_doc(600.0, 100.0) else { return };
    let mut cards = Vec::new();
    {
        let mut tx = doc.transaction("cards");
        let mut eng = Engine::new();
        for (row, (i, src)) in docs.iter().enumerate() {
            if let Some(s) = put(&mut tx, src, page, &name_u("Executive", STYLES[*i].1), (30.0 + 55.0 * row as f64, 50.0), (0.0, 0.0), None, &none) {
                recalc_shape(&mut tx, &mut eng, s);
                cards.push((*i, s));
            }
        }
        let _ = tx.commit();
    }
    for d in catalog::all() {
        let Some(other) = in_design(&doc, d.id) else { continue };
        let want = d.quick_color(100, 0);
        let mut bad = Vec::new();
        for &(i, c) in &cards {
            let mut seen = Vec::new();
            for s in crate::stencil_orgchart::tree(&other, c) {
                seen.push(crate::designs::themed_color(&other, s, None, "FillForegnd"));
            }
            // Formenspiel: the card itself in the design's fill of the kind's colour
            let mix = crate::stencil_orgchart::num(&other, c, "QuickStyleFillColor") == 100.0;
            if want.is_none() || !(seen.contains(&want) || mix) {
                bad.push(format!("{}: {seen:06X?} want {want:06X?}", STYLES[i].2));
            }
        }
        h.check(&format!("stencils/orgstyles/design/{}", d.name), cards.len() == docs.len() && bad.is_empty(), format!("{} cards, {bad:?}", cards.len()));
    }
}

// ---------------------------------------------------------------- the Visio counter-check

// every master of style i on `page` (its 15: the cards with and without the photo's place, the
// lines, the team frame, the markers, the titles), labelled
fn all_of(tx: &mut Transaction, eng: &mut Engine, src: &Document, st: &Document, page: PageRef, i: usize) {
    let key = STYLES[i].1;
    let label = |tx: &mut Transaction, x: f64, y: f64, t: &str| {
        put(tx, st, page, "Text box", (x, y), (54.0, 6.0), Some(t), &crate::stencil_business::centred);
    };
    label(tx, 150.0, 285.0, &format!("{} {} – alle Master", STYLES[i].3, STYLES[i].2));
    for (row, photo) in [false, true].iter().enumerate() {
        let y = 255.0 - row as f64 * 50.0;
        for (k, base) in BASES[..7].iter().enumerate() {
            let x = 35.0 + k as f64 * 57.0;
            let staff = *base == "Staff";
            card(tx, eng, src, page, &name_u(base, key), (x, if staff { y - 5.0 } else { y }), None, *photo);
            if row == 0 {
                label(tx, x, if staff { y - 27.0 } else { y - 22.0 }, base);
            }
        }
    }
    for (k, base) in BASES[7..10].iter().enumerate() {
        let x = 20.0 + k as f64 * 57.0;
        if let Some(l) = crate::stencil_business::put_1d(tx, src, page, &name_u(base, key), (x, 140.0), (x + 30.0, 120.0)) {
            recalc_shape(tx, eng, l);
        }
    }
    if let Some(f) = put(tx, src, page, &name_u("Team frame", key), (260.0, 125.0), (0.0, 0.0), None, &none) {
        recalc_shape(tx, eng, f);
    }
    for (k, base) in ["Three positions", "Multiple shapes"].iter().enumerate() {
        if let Some(s) = put(tx, src, page, &name_u(base, key), (50.0 + k as f64 * 80.0, 60.0), (0.0, 0.0), None, &none) {
            recalc_shape(tx, eng, s);
        }
    }
    for (k, base) in ["Title/Date", "Title"].iter().enumerate() {
        if let Some(s) = put(tx, src, page, &name_u(base, key), (300.0, 70.0 - k as f64 * 25.0), (0.0, 0.0), None, &none) {
            recalc_shape(tx, eng, s);
        }
    }
}

// a chart of SH-049's cards (PEOPLE) on `page`, Anna with a photo, a team frame around Lea and
// Mehmet, then (style i > 0) switched to style i as Organigramm › Shapes does -> its cards
fn switched(tx: &mut Transaction, eng: &mut Engine, page: PageRef, i: usize, photo: &[u8]) -> Option<Vec<ShapeRef>> {
    let cards = chart(tx, eng, page, 0, (20.0, 270.0))?;
    let _ = orgchart::set_photo(tx, eng, cards[0], photo);
    team_frame(tx, eng, page, 0, &cards)?;
    if i == 0 {
        return Some(cards);
    }
    let src = built(STYLES[i].0).ok()?;
    let mut ms = alloc::collections::BTreeMap::new();
    for (k, &m) in &data::Masters::of(&src).cards {
        ms.insert(*k, instance::import_master(tx, &src, m).ok()?);
    }
    let all = orgchart::chart(tx.doc(), Owner::Page(page)).cards;
    let new = orgchart::set_design(tx, eng, &all, &ms, STYLES[i].1, 0).ok()?;
    edit_follow(tx, eng, page, &new);
    Some(new)
}

// the lines of moved or replaced cards routed again (as the app's edit_canvas::follow)
fn edit_follow(tx: &mut Transaction, eng: &mut Engine, page: PageRef, shapes: &[ShapeRef]) {
    let owner = Owner::Page(page);
    let deps = diagram_core::glue::dependents(tx.doc(), owner, shapes);
    let _ = diagram_core::glue::update(tx, eng, &deps);
}

/// diagramiotest --write-jd49-gegenprobe DIR: the files of the Visio counter-check of JD49 --
/// schablonen/: the ten stencils (.vssx, metric); JD49-Probeblatt.vsdx; JD49-Alle-Shapes.vsdx (a
/// page per style, every master); JD49-Umgestellt.vsdx (a chart of Karten with a photo and a team
/// frame, switched to Münze, Tafel, Formenspiel and Perspektive; on the last page only Lea in
/// Stein); with a PNG of each page
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    for &(folder, _, _, _) in STYLES.iter().skip(1) {
        match stencil::build_vssx(&files_of("stencils", folder), Measure::Metric) {
            Ok((b, bytes)) => ok &= plat::write_file(&format!("{dir}/schablonen/{}", b.vssx_name()), &bytes),
            Err(e) => {
                out(&format!("error: stencils/{folder}/{e}\n"));
                ok = false;
            }
        }
    }
    // (VL-30) the template Organigramm's style starters (metric): vorlagen/orgchart-belt_m.vstx ...
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    let lookup = |stem: &str| -> Option<Document> {
        let f = crate::templates::folders("stencils").into_iter().find(|f| *f == stem)?;
        stencil::build(&files_of("stencils", f), Measure::Metric).ok().map(|b| b.doc)
    };
    match diagram_io::template::build_vstx(&files_of("templates", "orgchart"), Measure::Metric, &lookup) {
        Ok(forms) => {
            for (b, bytes) in forms.iter().filter(|f| f.0.starter.as_deref().is_some_and(|s| s != "sample")) {
                ok &= plat::write_file(&format!("{dir}/vorlagen/{}", b.vstx_name()), bytes);
            }
        }
        Err(e) => {
            out(&format!("error: templates/orgchart/{e}\n"));
            ok = false;
        }
    }
    match probe_doc() {
        Some((doc, _)) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD49-Probeblatt.vsdx")),
        None => ok = false,
    }
    let Ok(st) = crate::stencil_business::built("standard") else { return 1 };
    // every master, a page per style
    let Some((mut doc, first)) = sheet_doc(420.0, 297.0) else { return 1 };
    doc.fields.now = clock();
    {
        let mut tx = doc.transaction("Alle Shapes");
        let mut eng = crate::stencil_software::metrics_engine();
        for (n, &(folder, _, de, _)) in STYLES.iter().enumerate().skip(1) {
            let page = if n == 1 {
                first
            } else {
                match tx.add_page_like(first, de, de, false, None) {
                    Ok(p) => p,
                    Err(_) => return 1,
                }
            };
            let Ok(src) = built(folder) else { return 1 };
            all_of(&mut tx, &mut eng, &src, &st, page, n);
        }
        let _ = tx.commit();
    }
    ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD49-Alle-Shapes.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &p) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, p, &format!("{dir}/JD49-Alle-Shapes-{}.png", STYLES[k + 1].0), 90.0);
    }
    // a chart switched to other styles
    let photo = plat::read_file("apps/JFDiagrammer/tests/orgchart_fotos/anna.png").unwrap_or_else(photo_png);
    let Some((mut doc, first)) = sheet_doc(420.0, 297.0) else { return 1 };
    doc.fields.now = clock();
    {
        let mut tx = doc.transaction("Umgestellt");
        let mut eng = crate::stencil_software::metrics_engine();
        let _ = tx.set_user(SheetRef::Page(first), orgchart::SPACING, Value::Num(2.0), None);
        for (n, i) in [6usize, 10, 8, 7, 0].iter().enumerate() {
            let page = if n == 0 {
                first
            } else {
                match tx.add_page_like(first, STYLES[*i].2, STYLES[*i].2, false, None) {
                    Ok(p) => p,
                    Err(_) => return 1,
                }
            };
            let _ = tx.set_user(SheetRef::Page(page), orgchart::SPACING, Value::Num(2.0), None);
            let Some(cards) = switched(&mut tx, &mut eng, page, *i, &photo) else {
                out(&format!("error: the chart in {}\n", STYLES[*i].2));
                return 1;
            };
            // the last page: Karten with Lea alone in Stein
            if *i == 0 {
                let Ok(src) = built("org_stone") else { return 1 };
                let mut ms = alloc::collections::BTreeMap::new();
                for (k, &m) in &data::Masters::of(&src).cards {
                    if let Ok(l) = instance::import_master(&mut tx, &src, m) {
                        ms.insert(*k, l);
                    }
                }
                if let Ok(new) = orgchart::set_design(&mut tx, &mut eng, &[cards[4]], &ms, "Stone", 0) {
                    edit_follow(&mut tx, &mut eng, page, &new);
                }
            }
        }
        let _ = tx.commit();
    }
    // the first page is named after its style
    ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD49-Umgestellt.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &p) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, p, &format!("{dir}/JD49-Umgestellt-{}.png", k + 1), 90.0);
    }
    if ok { 0 } else { 1 }
}
