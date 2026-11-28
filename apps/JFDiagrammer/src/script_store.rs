// script_store -- (S6) a drawing's scripts in its package: one part per script, named from the
// main part with JFDiagrammer's relationship type (SCRIPTS.md, "Storage")
//
//   REL_TYPE, CONTENT_TYPE, FOLDER     the names: the relationship type in jflib.org's
//                                      namespace, the content type, the folder of the parts
//   DocScript { name, text }           a script: its file name ("main.jfs") and its source
//   read(&doc) -> Stored               the scripts in their order (below: the first is the
//                                      program, the others follow, as jfscript-ide runs a set);
//                                      parts that are no script are left out with a Problem and
//                                      stay in the file untouched
//   write(&mut tx, &scripts) -> Result<bool, Problem>   the drawing's scripts become these, in
//                                      a transaction of the drawing (one undo step: the parts'
//                                      positions are part of the undo history), written in their
//                                      order; false: they are these already, nothing changed
//   order(&mut scripts), is_program(name)   the order (below)
//   part_name("Grüße.jfs") -> "/jflib/scripts/Gr_C3_BC_C3_9Fe.jfs", file_name(part) back
//   problem_text(&p)                   a problem in the UI language
//
// The parts go through diagram_io::app_parts: read on open with the other parts the model does
// not hold, written back unchanged on save (JFDiagrammer never looks at them while nothing
// changes them: a file with scripts is saved with its scripts even when they never ran, as the
// VBA project of a .vsdm is), added and removed in transactions.  Text is UTF-8; a byte order mark
// is dropped when read (the part keeps it until the scripts are written anew).  Scripts in a
// drawing are off when it opens (G5.2 of JFScript's RICHTUNG.md); this module only keeps them.
//
// The order (the user's decision after wave 2's Visio check: Visio writes the parts in an order of
// its own) comes from the names, never from the package: first the program, the script named
// "main.jfs" (ASCII case ignored, as the package compares part names) if there is one; then every
// other script by its name in lower case (str::to_lowercase, Unicode's lower case), compared code
// point by code point; names equal in lower case ("Ä.jfs", "ä.jfs") by the name itself, code point
// by code point.  Without main.jfs the first of that order is the program.  So the same scripts
// are always the same list, and jfscript-ide's hash of a set (names and texts in order) and its
// trust in a drawing stay the same whatever program wrote the package.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{Document, EditError, Transaction};
use diagram_io::app_parts::{self, AppPart};
use ui::i18n::tf;

/// the type of the relationship from the main part to each script (jflib.org's namespace)
pub(crate) const REL_TYPE: &str = "http://jflib.org/jfscript/2026/relationships/script";
/// the content type of a script part: JFScript source, UTF-8
pub(crate) const CONTENT_TYPE: &str = "text/vnd.jflib.jfscript";
/// the folder of the script parts
pub(crate) const FOLDER: &str = "/jflib/scripts/";
/// the most scripts a drawing keeps
pub(crate) const MAX_SCRIPTS: usize = 256;
/// the largest script (bytes)
pub(crate) const MAX_BYTES: usize = 1 << 20;
/// the longest file name of a script (characters)
pub(crate) const MAX_NAME: usize = 128;

/// a script of a drawing
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DocScript {
    /// its file name ("main.jfs")
    pub name: String,
    /// its source
    pub text: String,
}

/// why a script part is left out, or a list of scripts cannot be written
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Problem {
    /// the part's name is no script name (not below FOLDER, or no file name)
    Name(String),
    /// the text is no UTF-8
    NotText(String),
    /// larger than MAX_BYTES
    TooLarge(String),
    /// more than MAX_SCRIPTS (the name of the first one left out)
    TooMany(String),
    /// two scripts of one name (ASCII case ignored, as the package compares part names)
    Twice(String),
    /// the drawing refused the change
    Edit(EditError),
}

/// the scripts of a drawing as read
#[derive(Clone, Debug, Default)]
pub(crate) struct Stored {
    pub scripts: Vec<DocScript>,
    /// the parts of the scripts' type that are no script (they stay in the file)
    pub problems: Vec<Problem>,
}

/// whether `name` is a script's file name: 1 to MAX_NAME characters, no '/' or '\\', no control
/// characters, not "." or "..", no white space at either end
pub(crate) fn name_ok(name: &str) -> bool {
    let n = name.chars().count();
    n > 0
        && n <= MAX_NAME
        && name.trim() == name
        && name != "."
        && name != ".."
        && !name.chars().any(|c| c == '/' || c == '\\' || c.is_control())
}

/// the part name of a script: FOLDER and the file name, every byte but A-Z a-z 0-9 - . ~ (and a
/// last '.') escaped as _XX, two upper-case hex digits ("Grüße und mehr.jfs" ->
/// "Gr_C3_BC_C3_9Fe_20und_20mehr.jfs").  Not OPC's %XX: Visio 16 refuses to open a package with a
/// part name that holds %C3%BC or %2B (wave 2's visio_check; %20 alone it takes), and takes these.
pub(crate) fn part_name(file: &str) -> String {
    let mut s = String::from(FOLDER);
    let n = file.len();
    for (k, b) in file.bytes().enumerate() {
        let last_dot = b == b'.' && k + 1 == n;
        if (b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'~')) && !last_dot {
            s.push(b as char);
        } else {
            s.push_str(&format!("_{b:02X}"));
        }
    }
    s
}

/// the file name of a script part (None: not below FOLDER, a bad escape, no UTF-8, no file name):
/// _XX and OPC's %XX (another program's part, wave 1's names) are bytes, a '_' without two hex
/// digits after it stands for itself
pub(crate) fn file_name(part: &str) -> Option<String> {
    let p = if part.starts_with('/') { String::from(part) } else { format!("/{part}") };
    let rest = p.get(..FOLDER.len()).filter(|f| f.eq_ignore_ascii_case(FOLDER)).map(|_| &p[FOLDER.len()..])?;
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = rest.get(i + 1..i + 3).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit())).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'%', None) => return None,
            (b'%' | b'_', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    let name = String::from_utf8(out).ok()?;
    name_ok(&name).then_some(name)
}

/// whether a script of this name is the program of a drawing's scripts (see the module comment)
pub(crate) fn is_program(name: &str) -> bool {
    name.eq_ignore_ascii_case("main.jfs")
}

/// the scripts in their order (see the module comment)
pub(crate) fn order(scripts: &mut [DocScript]) {
    scripts.sort_by_cached_key(|s| (!is_program(&s.name), s.name.to_lowercase(), s.name.clone()));
}

/// the scripts of a drawing in their order (see the module comment); the parts that are no
/// script, two of one name (ASCII case ignored: the later in the order) and those after
/// MAX_SCRIPTS are problems
pub(crate) fn read(doc: &Document) -> Stored {
    let mut st = Stored::default();
    let mut all: Vec<DocScript> = Vec::new();
    for (_, p) in app_parts::of_type(doc, REL_TYPE) {
        let part = doc.str(p.name);
        let Some(name) = file_name(part) else {
            st.problems.push(Problem::Name(String::from(part)));
            continue;
        };
        if p.data.len() > MAX_BYTES {
            st.problems.push(Problem::TooLarge(name));
            continue;
        }
        let data = p.data.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&p.data);
        let Ok(text) = core::str::from_utf8(data) else {
            st.problems.push(Problem::NotText(name));
            continue;
        };
        all.push(DocScript { name, text: String::from(text) });
    }
    // the order first, so which one stays does not depend on the package either
    order(&mut all);
    for s in all {
        if st.scripts.iter().any(|x| x.name.eq_ignore_ascii_case(&s.name)) {
            st.problems.push(Problem::Twice(s.name));
        } else if st.scripts.len() >= MAX_SCRIPTS {
            st.problems.push(Problem::TooMany(s.name));
        } else {
            st.scripts.push(s);
        }
    }
    st
}

/// the drawing's scripts become `scripts` inside the transaction, written in their order (see
/// the module comment) -> whether anything changed; the names and sizes are checked first, so a
/// refusal changes nothing
pub(crate) fn write(tx: &mut Transaction, scripts: &[DocScript]) -> Result<bool, Problem> {
    if let Some(s) = scripts.get(MAX_SCRIPTS) {
        return Err(Problem::TooMany(s.name.clone()));
    }
    let mut names: Vec<String> = Vec::with_capacity(scripts.len());
    for s in scripts {
        if !name_ok(&s.name) {
            return Err(Problem::Name(s.name.clone()));
        }
        if s.text.len() > MAX_BYTES {
            return Err(Problem::TooLarge(s.name.clone()));
        }
        if names.iter().any(|n| n.eq_ignore_ascii_case(&s.name)) {
            return Err(Problem::Twice(s.name.clone()));
        }
        names.push(s.name.clone());
    }
    let mut scripts = scripts.to_vec();
    order(&mut scripts);
    let parts: Vec<String> = scripts.iter().map(|s| part_name(&s.name)).collect();
    let list: Vec<AppPart> = scripts.iter().zip(&parts).map(|(s, p)| AppPart { name: p, content_type: CONTENT_TYPE, data: s.text.as_bytes() }).collect();
    app_parts::set_of_type(tx, REL_TYPE, &list).map_err(Problem::Edit)
}

/// a problem as the UI says it
pub(crate) fn problem_text(p: &Problem) -> String {
    match p {
        Problem::Name(n) => tf("Das Skript „{}“ hat keinen gültigen Namen.", &[n]),
        Problem::NotText(n) => tf("Das Skript „{}“ ist kein UTF-8-Text.", &[n]),
        Problem::TooLarge(n) => tf("Das Skript „{}“ ist größer als 1 MiB.", &[n]),
        Problem::TooMany(n) => tf("Mehr als 256 Skripte: „{}“ und die folgenden fehlen.", &[n]),
        Problem::Twice(n) => tf("Zwei Skripte heißen „{}“.", &[n]),
        Problem::Edit(e) => tf("Die Zeichnung lässt die Skripte nicht ändern ({}).", &[&format!("{e:?}")]),
    }
}
