// orgchart::data -- (JD28) the persons of an organization chart as a table: read and checked
// (the organization chart assistant, AS-01), put onto a page as cards with their reporting lines
// (DA-11), and the cards of a page back into a table (Organisationsdaten exportieren, EX-13)
//
//   Mapping                      which column holds what: the identifier (optional), the name
//                                (required), the superior, the first name (put before the name),
//                                the five fields, the kind, a photo's file name, further columns
//                                as shape data
//   read(&columns, &rows, &map) -> Read { persons, problems }   the rows as persons, every
//                                problem with the data row (1 = the first row below the headers)
//   Problem                      Empty, NoName, DuplicateId, UnknownSuperior, Cycle (errors) and
//                                ManyRoots (a warning: the chart gets several trees)
//   Masters / build(tx, eng, page, &persons, &masters, at) -> cards   a card per person from
//                                the master of its kind (Executive for a root, Manager for a
//                                person with subordinates, else Position, unless the kind column
//                                says otherwise), the fields, a reporting line per superior, the
//                                trees laid out, their box's top left corner at `at`
//   table(doc, owner) -> (headers, rows)   ID, Name, Title, Department, Telephone, Email,
//                                Reports to (the superior's ID), Kind: the IDs are the cards'
//                                shape IDs, so a table written and read again makes the same tree
//
// The superior column names a person by the identifier column when there is one, else by the
// name (case and the spaces around do not count); an empty cell, or one naming the person
// itself, means none.  A name that several persons share cannot be a superior there
// (DuplicateId).  Nothing here reads files: the app reads Excel and CSV (sheet_io), photos and
// hands the cells over as text.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use super::{add_line, kind, relayout, set_field, Kind, LineFrom, LineKind, Opts, FIELDS, KIND};
use crate::cell::Value;
use crate::document::{Document, MasterRef, Owner, PageRef, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::Engine;
use crate::instance;
use crate::ops;
use crate::units::Unit;

/// which column holds what (indices into the columns; None: there is none)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mapping {
    /// a unique identifier of each person (the superior column names these when given)
    pub id: Option<usize>,
    /// the name (required)
    pub name: usize,
    /// the first name, put in front of the name
    pub first_name: Option<usize>,
    /// the superior: an identifier or a name
    pub superior: Option<usize>,
    /// Title, Department, Telephone, Email (FIELDS 1..5)
    pub fields: [Option<usize>; 4],
    /// the kind of card (Kind::from_name, or a name of `kinds`)
    pub kind: Option<usize>,
    /// the file name of a photo
    pub photo: Option<usize>,
    /// further columns that become shape data of the cards
    pub extra: Vec<usize>,
}

impl Mapping {
    /// a mapping guessed from the headers (English and German words, Visio's sample headers
    /// such as Unique_ID, Reports_To)
    pub fn guess(columns: &[String]) -> Mapping {
        let find = |words: &[&str]| {
            columns.iter().position(|c| {
                let c = norm(c);
                words.iter().any(|w| c == *w)
            })
        };
        let name = find(&["name", "nachname", "fullname", "nombre", "nome", "nom"]).unwrap_or(0);
        let mut m = Mapping {
            id: find(&["id", "uniqueid", "personid", "employeeid", "personalnummer", "kennung"]),
            name,
            first_name: find(&["firstname", "vorname", "givenname", "prenom", "nombrepila"]),
            superior: find(&["reportsto", "manager", "superior", "vorgesetzter", "vorgesetzte", "chef", "boss", "berichtetan", "managerid"]),
            fields: [
                find(&["title", "titel", "position", "funktion", "jobtitle", "cargo", "qualifica", "fonction"]),
                find(&["department", "abteilung", "bereich", "departamento", "reparto", "service"]),
                find(&["telephone", "telefon", "phone", "tel", "telefono", "telephone"]),
                find(&["email", "mail", "emailadresse", "correo", "courriel"]),
            ],
            kind: find(&["kind", "type", "art", "positiontype", "positionstyp", "shapetype"]),
            photo: find(&["photo", "foto", "picture", "bild", "image"]),
            extra: Vec::new(),
        };
        if m.first_name == Some(m.name) {
            m.first_name = None;
        }
        let used: BTreeSet<usize> = [Some(m.name), m.id, m.first_name, m.superior, m.kind, m.photo].into_iter().flatten().chain(m.fields.iter().flatten().copied()).collect();
        m.extra = (0..columns.len()).filter(|i| !used.contains(i)).collect();
        m
    }
}

// a header or value for comparing: lower case, letters and digits only
fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn key(s: &str) -> String {
    s.trim().to_lowercase()
}

/// a person read from a row
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    /// the data row (1 = the first row below the headers)
    pub row: usize,
    /// the identifier (the name when the table has no identifier column)
    pub id: String,
    /// the name shown (first name and name)
    pub name: String,
    /// Title, Department, Telephone, Email
    pub fields: [String; 4],
    /// the index of the superior in the persons
    pub superior: Option<usize>,
    /// the kind the table gives
    pub kind: Option<Kind>,
    /// the photo's file name ("" none)
    pub photo: String,
    /// further shape data: (header, value)
    pub extra: Vec<(String, String)>,
}

/// what is wrong with the data
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// the table has no rows
    Empty,
    /// a row without a name
    NoName {
        /// the data row
        row: usize,
    },
    /// an identifier (or, without the column, a name) several rows share
    DuplicateId {
        /// the identifier
        id: String,
        /// the data rows
        rows: Vec<usize>,
    },
    /// the superior a row names is no person of the table
    UnknownSuperior {
        /// the data row
        row: usize,
        /// what it names
        superior: String,
    },
    /// persons that are each other's superiors in a ring
    Cycle {
        /// their names, in the ring's order
        names: Vec<String>,
    },
    /// several persons without a superior (a warning: several trees)
    ManyRoots {
        /// their names
        names: Vec<String>,
    },
}

impl Problem {
    /// whether the chart cannot be built (ManyRoots can)
    pub fn is_error(&self) -> bool {
        !matches!(self, Problem::ManyRoots { .. })
    }
}

/// the persons and what is wrong
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    /// a person per row with a name
    pub persons: Vec<Person>,
    /// the problems, errors first in row order
    pub problems: Vec<Problem>,
}

impl Read {
    /// whether the chart can be built
    pub fn ok(&self) -> bool {
        !self.persons.is_empty() && !self.problems.iter().any(Problem::is_error)
    }
}

/// the rows of a table as persons (cells as text; missing cells are empty)
pub fn read(columns: &[String], rows: &[Vec<String>], map: &Mapping) -> Read {
    fn cell(r: &[String], c: Option<usize>) -> &str {
        c.and_then(|c| r.get(c)).map_or("", |s| s.trim())
    }
    let mut out = Read::default();
    let mut sup_raw: Vec<String> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        if r.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let row = i + 1;
        let last = cell(r, Some(map.name));
        let first = cell(r, map.first_name);
        let name = match (first.is_empty(), last.is_empty()) {
            (false, false) => alloc::format!("{first} {last}"),
            (true, _) => String::from(last),
            (false, true) => String::from(first),
        };
        if name.is_empty() {
            out.problems.push(Problem::NoName { row });
            continue;
        }
        let id = match map.id {
            Some(_) if !cell(r, map.id).is_empty() => String::from(cell(r, map.id)),
            _ => name.clone(),
        };
        let mut fields: [String; 4] = Default::default();
        for (k, c) in map.fields.iter().enumerate() {
            fields[k] = String::from(cell(r, *c));
        }
        let kind = map.kind.and_then(|c| kind_of(cell(r, Some(c))));
        let extra = map.extra.iter().filter(|&&c| c < columns.len()).map(|&c| (columns[c].clone(), String::from(cell(r, Some(c))))).collect();
        out.persons.push(Person { row, id, name, fields, superior: None, kind, photo: String::from(cell(r, map.photo)), extra });
        sup_raw.push(String::from(cell(r, map.superior)));
    }
    if out.persons.is_empty() {
        if !out.problems.iter().any(|p| matches!(p, Problem::NoName { .. })) {
            out.problems.push(Problem::Empty);
        }
        return out;
    }
    // identifiers: unique, else no superior can name them
    let mut by_id: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, p) in out.persons.iter().enumerate() {
        by_id.entry(key(&p.id)).or_default().push(i);
    }
    for (_, v) in by_id.iter().filter(|(_, v)| v.len() > 1) {
        out.problems.push(Problem::DuplicateId { id: out.persons[v[0]].id.clone(), rows: v.iter().map(|&i| out.persons[i].row).collect() });
    }
    for (i, s) in sup_raw.iter().enumerate() {
        if s.is_empty() {
            continue;
        }
        match by_id.get(&key(s)) {
            Some(v) if v.len() == 1 && v[0] != i => out.persons[i].superior = Some(v[0]),
            Some(v) if v.len() == 1 => {}
            Some(_) => {}
            None => out.problems.push(Problem::UnknownSuperior { row: out.persons[i].row, superior: s.clone() }),
        }
    }
    // rings: each person walks up; a walk that meets itself is a ring (reported once)
    let n = out.persons.len();
    let mut state = alloc::vec![0u8; n]; // 0 new, 1 on the walk, 2 done
    for start in 0..n {
        let mut walk = Vec::new();
        let mut c = Some(start);
        while let Some(i) = c {
            match state[i] {
                2 => break,
                1 => {
                    let at = walk.iter().position(|&w| w == i).unwrap_or(0);
                    let names: Vec<String> = walk[at..].iter().map(|&w: &usize| out.persons[w].name.clone()).collect();
                    out.problems.push(Problem::Cycle { names });
                    // the ring is cut where it closed: no superior for the person that closed it
                    let last = *walk.last().unwrap_or(&i);
                    out.persons[last].superior = None;
                    break;
                }
                _ => {
                    state[i] = 1;
                    walk.push(i);
                    c = out.persons[i].superior;
                }
            }
        }
        for w in walk {
            state[w] = 2;
        }
    }
    let roots: Vec<String> = out.persons.iter().filter(|p| p.superior.is_none()).map(|p| p.name.clone()).collect();
    if roots.len() > 1 {
        out.problems.push(Problem::ManyRoots { names: roots });
    }
    out.problems.sort_by_key(|p| match p {
        Problem::ManyRoots { .. } => 1,
        _ => 0,
    });
    out
}

// a kind from a cell: the NameU or one of the five languages' names
fn kind_of(s: &str) -> Option<Kind> {
    if s.is_empty() {
        return None;
    }
    Kind::from_name(s).or_else(|| {
        let n = norm(s);
        let names: [(Kind, &[&str]); 7] = [
            (Kind::Executive, &["führung", "geschäftsführung", "executive", "dirección", "direzione", "direction", "ceo", "vorstand"]),
            (Kind::Manager, &["leitung", "vorgesetzter", "vorgesetzte", "manager", "responsable", "responsabile", "teamleitung", "abteilungsleitung"]),
            (Kind::Position, &["position", "stelle", "puesto", "posizione", "poste", "mitarbeiter", "mitarbeiterin"]),
            (Kind::Assistant, &["assistenz", "assistent", "assistentin", "assistant", "asistente", "assistente"]),
            (Kind::Consultant, &["beratung", "berater", "beraterin", "consultant", "consultor", "consulente"]),
            (Kind::Vacancy, &["freiestelle", "unbesetzt", "vacancy", "vacante", "postovacante", "postevacant"]),
            (Kind::Staff, &["mitarbeitende", "team", "staff", "personal", "personale", "personnel"]),
        ];
        names.iter().find(|(_, w)| w.iter().any(|w| norm(w) == n)).map(|(k, _)| *k)
    })
}

/// the masters of the drawing a build takes (already in the drawing: instance::import_master)
#[derive(Clone, Debug, Default)]
pub struct Masters {
    /// a master per kind (a kind without one takes Position's, then the first there is)
    pub cards: BTreeMap<Kind, MasterRef>,
    /// the reporting line (None: plain dynamic connectors)
    pub line: Option<MasterRef>,
}

impl Masters {
    /// the masters of `doc` (its own) by their NameU (Kind::name_u, "Reporting line")
    pub fn of(doc: &Document) -> Masters {
        let mut m = Masters::default();
        for mr in doc.masters() {
            let nu = instance::MasterTexts::of(doc, mr).name_u;
            if let Some(k) = Kind::from_name(&nu) {
                m.cards.entry(k).or_insert(mr);
            } else if nu == super::LINE_MASTER {
                m.line.get_or_insert(mr);
            }
        }
        m
    }

    fn card(&self, k: Kind) -> Option<MasterRef> {
        self.cards.get(&k).or_else(|| self.cards.get(&Kind::Position)).or_else(|| self.cards.values().next()).copied()
    }
}

/// the kind a person's card takes: the table's, else Executive for a root with subordinates,
/// Manager for a person with subordinates, Position for the rest
pub fn kind_for(persons: &[Person], i: usize) -> Kind {
    if let Some(k) = persons[i].kind {
        return k;
    }
    let subs = persons.iter().any(|p| p.superior == Some(i));
    match (persons[i].superior.is_none(), subs) {
        (true, true) => Kind::Executive,
        (_, true) => Kind::Manager,
        _ => Kind::Position,
    }
}

/// a row name for shape data from a header: letters and digits (Visio's own data rows take
/// the same form, diagram_core::data)
pub fn row_name(header: &str) -> String {
    let s: String = header.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        alloc::format!("{}{s}", crate::data::ROW_PREFIX)
    } else {
        s
    }
}

/// the persons as cards on `page`: a card each (its master by kind_for), the fields and further
/// columns as shape data, a reporting line from each superior, the trees laid out with the top
/// left corner of their box (cards and lines) at `at` -> the cards, in the order of the persons
pub fn build(tx: &mut Transaction, eng: &mut Engine, page: PageRef, persons: &[Person], masters: &Masters, at: [f64; 2]) -> Result<Vec<ShapeRef>, EditError> {
    let owner = Owner::Page(page);
    let mut cards = Vec::with_capacity(persons.len());
    for (i, p) in persons.iter().enumerate() {
        let k = kind_for(persons, i);
        let m = masters.card(k).ok_or(EditError::Invalid)?;
        // a row of cards to start with; the layout puts them in place
        let x = at[0] + (i % 20) as f64 * 2.5;
        let y = at[1] - (i / 20) as f64 * 1.0;
        let s = instance::place(tx, page, m, x, y, 0)?;
        let mut sheets = Vec::new();
        collect(tx.doc(), s, &mut sheets);
        eng.recalc(tx, &sheets)?;
        // the master of another kind: the card still says what the person is
        if kind(tx.doc(), s) != Some(k) {
            let v = tx.intern(k.name_u());
            tx.set_user(SheetRef::Shape(s), KIND, Value::Text(v), Some(Unit::Str))?;
        }
        set_field(tx, eng, s, FIELDS[0], &p.name)?;
        for (j, v) in p.fields.iter().enumerate() {
            if !v.is_empty() || has_field(tx.doc(), s, FIELDS[j + 1]) {
                set_field(tx, eng, s, FIELDS[j + 1], v)?;
            }
        }
        for (h, v) in &p.extra {
            set_field(tx, eng, s, &row_name(h), v)?;
            set_label(tx, s, &row_name(h), h)?;
        }
        cards.push(s);
    }
    let src = masters.line.map_or(LineFrom::Plain, LineFrom::Local);
    for (i, p) in persons.iter().enumerate() {
        if let Some(sup) = p.superior {
            add_line(tx, eng, owner, cards[sup], cards[i], LineKind::Solid, src)?;
        }
    }
    // the first root's top left corner at `at`
    if let Some(r) = persons.iter().position(|p| p.superior.is_none()) {
        let f = ops::frame(tx.doc(), cards[r]);
        let c = f.centre();
        let d = [at[0] + f.w.abs() * 0.5 - c[0], at[1] - f.h.abs() * 0.5 - c[1]];
        ops::move_shapes(tx, eng, &[cards[r]], d)?;
    }
    let opts = Opts::from_page(tx.doc(), page);
    relayout(tx, eng, owner, &[], &opts)?;
    // the box of the new cards and their lines with its top left corner at `at` (a subtree
    // spreads left of its root: the root alone at `at` could put cards off the page)
    let ch = super::chart(tx.doc(), owner);
    let mut all = cards.clone();
    all.extend(cards.iter().filter_map(|c| ch.line.get(c).copied()));
    if let Some(b) = ops::bounds(tx.doc(), &all) {
        let d = [at[0] - b[0], at[1] - b[3]];
        if d[0].abs() > 1e-6 || d[1].abs() > 1e-6 {
            let moves: Vec<(ShapeRef, [f64; 2])> = cards.iter().map(|&c| (c, d)).collect();
            let moved = crate::layout::move_nodes(tx, eng, owner, &moves)?;
            crate::layout::reroute(tx, eng, owner, &moved, crate::layout::Routing::Follow, false)?;
        }
    }
    Ok(cards)
}

fn has_field(doc: &Document, s: ShapeRef, name: &str) -> bool {
    doc.shape_data(SheetRef::Shape(s)).into_iter().any(|r| r.name().is_some_and(|n| n.eq_ignore_ascii_case(name)))
}

fn set_label(tx: &mut Transaction, s: ShapeRef, row: &str, label: &str) -> Result<(), EditError> {
    let sk = crate::sheet::SecKey::one(crate::names::PROPERTY);
    let rk = crate::sheet::RowKey::Named(tx.intern(row));
    let lc = tx.intern("Label");
    let v = tx.intern(label);
    tx.set_constant(SheetRef::Shape(s), &crate::sheet::CellAddr::row(sk, rk, lc), Value::Text(v), Some(Unit::Str))
}

fn collect(doc: &Document, s: ShapeRef, out: &mut Vec<SheetRef>) {
    out.push(SheetRef::Shape(s));
    if let Some(sh) = doc.shape(s) {
        for c in sh.children() {
            collect(doc, c, out);
        }
    }
}

/// the headers of table()
pub const HEADERS: [&str; 8] = ["ID", "Name", "Title", "Department", "Telephone", "Email", "Reports to", "Kind"];

/// the cards of `owner` as a table: a row per card in the order of the tree (roots left to
/// right, each followed by its subordinates), the columns HEADERS; the IDs are the shape IDs
pub fn table(doc: &Document, owner: Owner) -> (Vec<String>, Vec<Vec<String>>) {
    let ch = super::chart(doc, owner);
    let id = |s: ShapeRef| doc.shape(s).map_or(String::new(), |x| alloc::format!("{}", x.id()));
    let mut rows = Vec::new();
    for &r in &ch.roots {
        for s in ch.subtree(r) {
            let mut row = alloc::vec![id(s)];
            for f in FIELDS {
                row.push(super::field(doc, s, f));
            }
            row.push(ch.superior.get(&s).map_or(String::new(), |&p| id(p)));
            row.push(String::from(kind(doc, s).map_or("", Kind::name_u)));
            rows.push(row);
        }
    }
    (HEADERS.iter().map(|h| String::from(*h)).collect(), rows)
}
