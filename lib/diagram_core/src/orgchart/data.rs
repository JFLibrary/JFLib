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
//   (the assistant's further steps)
//   split(&persons, levels) -> parts   the chart over several pages: a person `levels` levels
//                                below the top of its page continues with its subordinates on a
//                                page of its own (Part); part_persons(&persons, &part) the
//                                persons of a page as build takes them
//   continued(tx, card, copy, ..)   the card links to the page it continues on, the copy heading
//                                that page is marked (User.JFD_OrgCopyOf) and links back
//   photo_for(&person, &files)   the photo among a folder's files: the one the photo column
//                                names, else one named like the person (PHOTO_EXTS)
//   linked_rows / recordset / link_cards   the table as a recordset (crate::data) whose rows the
//                                cards are linked to, so Daten › Alle aktualisieren updates them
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
use crate::data::{DataValue, Recordset};
use crate::document::{Document, MasterRef, Owner, PageRef, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::Engine;
use crate::instance;
use crate::names;
use crate::ops;
use crate::sheet::CellAddr;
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
    /// a mapping guessed from the headers (the words of the five languages without accents,
    /// Visio's sample headers such as Unique_ID, Reports_To); with a column of last names
    /// ("Nachname", "Cognome", "Apellido") that one is the name and "Name", "Nome", "Nombre",
    /// "Nom" the first name
    pub fn guess(columns: &[String]) -> Mapping {
        let find = |words: &[&str]| {
            columns.iter().position(|c| {
                let c = norm(c);
                words.iter().any(|w| c == *w)
            })
        };
        let last = find(&["nachname", "familienname", "lastname", "surname", "familyname", "apellido", "apellidos", "cognome", "nomdefamille"]);
        let plain = find(&["name", "fullname", "nombre", "nome", "nom", "nomecompleto", "nombrecompleto", "nomcomplet"]);
        let name = last.or(plain).unwrap_or(0);
        let first = find(&["firstname", "vorname", "givenname", "prenom", "nombrepila", "nombredepila", "nomeproprio", "nomedibattesimo"]).or(if last.is_some() { plain } else { None });
        let mut m = Mapping {
            id: find(&["id", "uniqueid", "personid", "employeeid", "personalnummer", "kennung", "identifier", "identificador", "codigo", "codice", "matricola", "matricule"]),
            name,
            first_name: first,
            superior: find(&["reportsto", "manager", "superior", "vorgesetzter", "vorgesetzte", "chef", "boss", "berichtetan", "managerid", "supervisor", "jefe", "responsabile", "superiore", "superieur", "responsable"]),
            fields: [
                find(&["title", "titel", "position", "funktion", "jobtitle", "cargo", "qualifica", "fonction", "rolle", "role", "ruolo", "titulo", "titolo", "titre", "poste", "puesto"]),
                find(&["department", "abteilung", "bereich", "departamento", "reparto", "service", "departement", "dipartimento", "area"]),
                find(&["telephone", "telefon", "phone", "tel", "telefono", "telefonnummer", "phonenumber", "rufnummer"]),
                find(&["email", "mail", "emailadresse", "correo", "courriel", "correoelectronico", "postaelettronica", "emailaddress", "adresseemail"]),
            ],
            kind: find(&["kind", "type", "art", "positiontype", "positionstyp", "shapetype", "tipo", "tipodepuesto", "tipodeposicion", "tipodiposizione", "tipoposizione", "typedeposte"]),
            photo: find(&["photo", "foto", "picture", "bild", "image", "imagen", "immagine", "fotografia"]),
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

// a header or value for comparing: lower case, letters and digits only, the accents of the five
// languages left out ("Téléphone" -> "telephone", "Führung" -> "fuhrung")
fn norm(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => out.push('a'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            'ß' => out.push_str("ss"),
            _ => out.push(c),
        }
    }
    out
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
    /// the masters of `doc` (its own): the cards by what their shape says (User.JFD_OrgKind; a
    /// master taken in beside Visio's of the same name has another NameU), else by their NameU
    /// (Kind::name_u) unless they are Visio's, the line by its NameU ("Reporting line"; JD49: or a
    /// style's, super::is_line_master).  A drawing with cards of several styles: the first master
    /// of each kind (of_design picks a style)
    pub fn of(doc: &Document) -> Masters {
        Masters::find(doc, None)
    }

    /// (JD49) the masters of `doc` in style `design` (User.JFD_OrgDesign of the master's shape;
    /// "" SH-049's cards, super::same_design), the line as `of` finds it
    pub fn of_design(doc: &Document, design: &str) -> Masters {
        Masters::find(doc, Some(design))
    }

    fn find(doc: &Document, design: Option<&str>) -> Masters {
        let mut m = Masters::default();
        let shape = |mr: MasterRef| super::master_shape(doc, mr);
        let wanted = |s: ShapeRef| design.is_none_or(|d| super::same_design(&super::design(doc, s), d));
        for mr in doc.masters() {
            if let Some(k) = shape(mr).filter(|&s| super::is_own_card(doc, s) && wanted(s)).and_then(|s| kind(doc, s)) {
                m.cards.entry(k).or_insert(mr);
            }
        }
        m.line = doc.masters().find(|&mr| instance::MasterTexts::of(doc, mr).name_u == super::LINE_MASTER).or_else(|| doc.masters().find(|&mr| super::is_line_master(doc, mr)));
        for mr in doc.masters() {
            let nu = instance::MasterTexts::of(doc, mr).name_u;
            if super::is_line_master(doc, mr) {
                continue;
            } else if let Some(k) = Kind::from_name(&nu).filter(|_| design.is_none_or(|d| super::same_design("", d)) && shape(mr).is_none_or(|s| super::visio_kind(doc, s).is_none())) {
                m.cards.entry(k).or_insert(mr);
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
    // the rows of the further columns (the same for every person)
    let extra_rows = unique_rows(persons.first().map_or(&[][..], |p| &p.extra[..]).iter().map(|(h, _)| h.as_str()), &mut reserved());
    for (i, p) in persons.iter().enumerate() {
        let k = kind_for(persons, i);
        let m = masters.card(k).ok_or(EditError::Invalid)?;
        // one row of cards to start with, in the order of the table (the layout takes the
        // subordinates of a superior left to right, so they keep that order); the layout puts
        // them in place
        let x = at[0] + i as f64 * 2.5;
        let y = at[1];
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
        for ((h, v), row) in p.extra.iter().zip(&extra_rows) {
            set_field(tx, eng, s, row, v)?;
            set_label(tx, s, row, h)?;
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

// ---------------------------------------------------------------- the assistant: pages

/// the cell that marks the copy of a card heading the page its subordinates continue on
/// (User.JFD_OrgCopyOf: the card's shape ID on its own page)
pub const COPY_OF: &str = "JFD_OrgCopyOf";

/// a page of a chart split into pages (split)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    /// the person whose subordinates continue on this page, at its top as a copy of the card
    /// (None: the first page, with the roots)
    pub head: Option<usize>,
    /// the persons of the page, indices into the persons in ascending order (the head among
    /// them)
    pub persons: Vec<usize>,
    /// the persons of this page whose subordinates continue on another page: (person, part)
    pub continued: Vec<(usize, usize)>,
}

/// the chart split into pages.  `levels` 0: everything on one page.  Else a person `levels`
/// levels below the top of its page (the roots on the first page, the head on a continued one)
/// that has subordinates stays on that page without them; they continue on a page of its own,
/// headed by a copy of that person's card -- and so on below.  The first part is the first page;
/// every part comes after the part it continues
pub fn split(persons: &[Person], levels: usize) -> Vec<Part> {
    let n = persons.len();
    let mut subs: Vec<Vec<usize>> = alloc::vec![Vec::new(); n];
    for (i, p) in persons.iter().enumerate() {
        if let Some(s) = p.superior.filter(|&s| s < n && s != i) {
            subs[s].push(i);
        }
    }
    let mut parts = alloc::vec![Part::default()];
    // each person is placed once (a head once more, as the copy); read cuts rings, this guards
    let mut placed = alloc::vec![false; n];
    let mut k = 0;
    while k < parts.len() {
        let tops: Vec<usize> = match parts[k].head {
            Some(h) => alloc::vec![h],
            None => (0..n).filter(|&i| persons[i].superior.is_none_or(|s| s >= n || s == i)).collect(),
        };
        let mut stack: Vec<(usize, usize)> = tops.iter().rev().map(|&t| (t, 0)).collect();
        let mut on = Vec::new();
        let mut cont = Vec::new();
        while let Some((p, depth)) = stack.pop() {
            let copy = depth == 0 && parts[k].head == Some(p);
            if !copy {
                if placed[p] {
                    continue;
                }
                placed[p] = true;
            }
            on.push(p);
            if levels > 0 && depth == levels && !subs[p].is_empty() {
                cont.push((p, parts.len()));
                parts.push(Part { head: Some(p), ..Part::default() });
                continue;
            }
            stack.extend(subs[p].iter().rev().map(|&c| (c, depth + 1)));
        }
        on.sort_unstable();
        parts[k].persons = on;
        parts[k].continued = cont;
        k += 1;
    }
    parts
}

/// the persons of a part as a table of their own, as build takes them: the superiors among
/// them, the head without one, every person's kind as in the whole table (kind_for), so that a
/// person whose subordinates continue on another page stays a manager
pub fn part_persons(persons: &[Person], part: &Part) -> Vec<Person> {
    let at: BTreeMap<usize, usize> = part.persons.iter().enumerate().map(|(j, &i)| (i, j)).collect();
    part.persons
        .iter()
        .map(|&i| {
            let mut p = persons[i].clone();
            p.kind = Some(kind_for(persons, i));
            p.superior = if part.head == Some(i) { None } else { p.superior.and_then(|s| at.get(&s).copied()) };
            p
        })
        .collect()
}

// a free name for a Hyperlink row of a shape ("Row_1", "Row_2" ... as Visio names them)
fn free_link_row(doc: &Document, s: ShapeRef) -> String {
    let have: Vec<String> = doc.hyperlinks(SheetRef::Shape(s)).iter().filter_map(|r| r.name().map(String::from)).collect();
    (1..).map(|n| alloc::format!("Row_{n}")).find(|c| !have.iter().any(|h| h.eq_ignore_ascii_case(c))).unwrap_or_default()
}

/// a card whose subordinates continue on another page: the card links to that page (a
/// Hyperlink row: SubAddress = `copy_page`, Description `to_copy`); the copy heading that page
/// is marked (User.JFD_OrgCopyOf = the card's shape ID) and links back to the card
/// ("`card_page`/<the card's name>", Description `to_card`)
pub fn continued(tx: &mut Transaction, card: ShapeRef, copy: ShapeRef, card_page: &str, copy_page: &str, to_copy: &str, to_card: &str) -> Result<(), EditError> {
    let (id, name) = {
        let sh = tx.doc().shape(card).ok_or(EditError::NoShape)?;
        (sh.id(), sh.name())
    };
    let row = free_link_row(tx.doc(), card);
    tx.set_hyperlink(SheetRef::Shape(card), &row, "", copy_page, to_copy)?;
    tx.set_user(SheetRef::Shape(copy), COPY_OF, Value::Num(f64::from(id)), None)?;
    let back = if name.is_empty() { String::from(card_page) } else { alloc::format!("{card_page}/{name}") };
    let row = free_link_row(tx.doc(), copy);
    tx.set_hyperlink(SheetRef::Shape(copy), &row, "", &back, to_card)
}

// ---------------------------------------------------------------- the assistant: photos

/// the picture files a person's photo may be (lower case; what ops::probe_picture reads)
pub const PHOTO_EXTS: [&str; 4] = ["jpg", "jpeg", "png", "gif"];

/// the photo of a person among the file names of a folder -> its index: the file the photo
/// column names (its last part when it is a path; case does not count; without an extension
/// one of PHOTO_EXTS), else a file named like the person with one of PHOTO_EXTS
/// ("Anna Berger.jpg")
pub fn photo_for(p: &Person, files: &[String]) -> Option<usize> {
    let lower: Vec<String> = files.iter().map(|f| f.to_lowercase()).collect();
    let with_ext = |stem: &str| PHOTO_EXTS.iter().find_map(|e| lower.iter().position(|f| *f == alloc::format!("{stem}.{e}")));
    let named = p.photo.trim().rsplit(['/', '\\']).next().unwrap_or("").trim().to_lowercase();
    if !named.is_empty() {
        if let Some(i) = lower.iter().position(|f| *f == named).or_else(|| with_ext(&named)) {
            return Some(i);
        }
    }
    let name = p.name.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    with_ext(&name)
}

// ---------------------------------------------------------------- the assistant: the data link

fn reserved() -> Vec<String> {
    FIELDS.iter().map(|f| String::from(*f)).collect()
}

// shape data rows for headers: row_name, a number appended where a name is taken (case does not
// count); each one is taken then
fn unique_rows<'a>(headers: impl Iterator<Item = &'a str>, taken: &mut Vec<String>) -> Vec<String> {
    headers
        .map(|h| {
            let base = row_name(h);
            let free = |c: &str, taken: &[String]| !taken.iter().any(|t| t.eq_ignore_ascii_case(c));
            let name = if free(&base, taken) { base } else { (1..).map(|k| alloc::format!("{base}{k}")).find(|c| free(c, taken)).unwrap_or_default() };
            taken.push(name.clone());
            name
        })
        .collect()
}

/// the shape data row each column of the table goes to when the cards are linked to it: the
/// name to Name (with a first name column the name and the first name to rows of their own:
/// Name then shows both, link_cards), Title, Department, Telephone, Email from their columns,
/// the further columns (Mapping::extra) by row_name as build names them, the identifier and the
/// superior by row_name too; a number is appended where a name is taken (the rows of FIELDS
/// always are; case does not count).  The kind and photo columns stay out, and so does a column
/// a second time.  -> (column, row name) in the order of the columns
pub fn linked_rows(columns: &[String], map: &Mapping) -> Vec<(usize, String)> {
    let ok = |c: usize| c < columns.len();
    let mut taken = reserved();
    let mut out: Vec<(usize, String)> = Vec::new();
    let add = |out: &mut Vec<(usize, String)>, c: usize, n: String| {
        if !out.iter().any(|(x, _)| *x == c) {
            out.push((c, n));
        }
    };
    if ok(map.name) && map.first_name.is_none() {
        add(&mut out, map.name, String::from(FIELDS[0]));
    }
    for (k, f) in map.fields.iter().enumerate() {
        if let Some(c) = f.filter(|&c| ok(c)) {
            add(&mut out, c, String::from(FIELDS[k + 1]));
        }
    }
    let extra: Vec<usize> = map.extra.iter().copied().filter(|&c| ok(c)).collect();
    for (c, n) in extra.iter().zip(unique_rows(extra.iter().map(|&c| columns[c].as_str()), &mut taken)) {
        add(&mut out, *c, n);
    }
    let own: Vec<usize> = [map.first_name, map.first_name.map(|_| map.name), map.id, map.superior].into_iter().flatten().filter(|&c| ok(c)).collect();
    for (c, n) in own.iter().zip(unique_rows(own.iter().map(|&c| columns[c].as_str()), &mut taken)) {
        add(&mut out, *c, n);
    }
    out.sort_by_key(|(c, _)| *c);
    out
}

/// the recordset of the table the cards were built from (crate::data; add it with
/// crate::data::add_recordset, then link_cards): the columns of linked_rows, each named after
/// its shape data row; a row per person (`rows`: the table's rows, of which each person names
/// its own), the row IDs from 1 in the order of the persons; the key: the identifier column when
/// every person has a value there, else the name (and first name) columns when no two persons
/// share a name, else the order of the rows
pub fn recordset(name: &str, columns: &[String], rows: &[Vec<DataValue>], map: &Mapping, persons: &[Person]) -> Recordset {
    let lr = linked_rows(columns, map);
    let headers: Vec<String> = lr.iter().map(|(c, _)| String::from(columns[*c].trim())).collect();
    let cell = |p: &Person, c: usize| rows.get(p.row.wrapping_sub(1)).and_then(|r| r.get(c)).cloned().unwrap_or_default();
    let data: Vec<Vec<DataValue>> = persons.iter().map(|p| lr.iter().map(|(c, _)| cell(p, *c)).collect()).collect();
    let header = |c: usize| String::from(columns[c].trim());
    let linked = |c: usize| lr.iter().any(|(x, _)| *x == c);
    let ids = map.id.filter(|&c| linked(c) && persons.iter().all(|p| !cell(p, c).text().trim().is_empty()));
    let mut names = BTreeSet::new();
    let names_unique = persons.iter().all(|p| names.insert(key(&p.name)));
    let key: Vec<String> = match ids {
        Some(c) => alloc::vec![header(c)],
        None if names_unique => [map.first_name, Some(map.name)].into_iter().flatten().filter(|&c| linked(c)).map(header).collect(),
        None => Vec::new(),
    };
    let mut rs = Recordset::from_table(name, &headers, data, &key);
    for (col, (_, n)) in rs.columns.iter_mut().zip(&lr) {
        col.name = n.clone();
    }
    rs
}

/// the cards linked to the rows of recordset `rs` (made by recordset): `cards` holds (card,
/// person) -- a person's card and its copy on another page share the row.  With a first name
/// column Prop.Name becomes TRIM(Prop.<first name>&" "&Prop.<name>), so a refresh changes the
/// name shown too
pub fn link_cards(tx: &mut Transaction, eng: &mut Engine, rs: u32, cards: &[(ShapeRef, usize)], columns: &[String], map: &Mapping) -> Result<(), EditError> {
    let lr = linked_rows(columns, map);
    let row_of = |c: usize| lr.iter().find(|(x, _)| *x == c).map(|(_, n)| n.clone());
    let formula = match (map.first_name.and_then(row_of), row_of(map.name)) {
        (Some(f), Some(n)) => Some(alloc::format!("TRIM(Prop.{f}&\" \"&Prop.{n})")),
        _ => None,
    };
    for &(s, i) in cards {
        let written = crate::data::link(tx, s, rs, i as u32 + 1)?;
        eng.recalc_cells(tx, &written)?;
        if let Some(f) = &formula {
            let sheet = SheetRef::Shape(s);
            let (sk, rk) = tx.ensure_named_row(sheet, names::PROPERTY, FIELDS[0])?;
            let a = CellAddr::row(sk, rk, names::VALUE);
            tx.set_formula(sheet, &a, f)?;
            eng.recalc_cells(tx, &[(sheet, a)])?;
        }
    }
    Ok(())
}
