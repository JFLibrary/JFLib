// app_parts -- (S6) parts an app keeps in the package (diagram_io::app_parts), with
// JFDiagrammer's scripts as the example (apps/JFDiagrammer/SCRIPTS.md): added in a transaction,
// written with a relationship from the main part, read back in their order, written again
// byte for byte, replaced, removed, undone; next to a macro project; in every format; a package
// someone else wrote with such parts; what is refused

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use archive::opc::{Package, Rules};
use diagram_core::{DocKind, Document};
use diagram_io::app_parts::{self, AppPart};
use diagram_io::vsdx::{self, Format, Limits, Measure, WriteError, WriteOptions};

use crate::pkg::{self, CT_DRAWING};
use crate::H;

// JFDiagrammer's names (apps/JFDiagrammer/src/script_store.rs)
const REL: &str = "http://jflib.org/jfscript/2026/relationships/script";
const CT: &str = "text/vnd.jflib.jfscript";
const MAIN: &str = "/visio/document.xml";

fn part<'a>(name: &'a str, data: &'a [u8]) -> AppPart<'a> {
    AppPart { name, content_type: CT, data }
}

// (name, content type, bytes) of the parts of REL in the document's order
fn listed(doc: &Document) -> Vec<(String, String, Vec<u8>)> {
    app_parts::of_type(doc, REL).into_iter().map(|(_, p)| (String::from(doc.str(p.name)), String::from(doc.str(p.content_type)), p.data.clone())).collect()
}

// the relationships of REL as the package has them: (source, id, target)
fn package_rels(bytes: &[u8]) -> Vec<(String, String, String)> {
    let Ok(pkg) = Package::read(bytes, Limits::VSDX.zip, Rules::DEFAULT) else { return Vec::new() };
    let mut out = Vec::new();
    let names: Vec<String> = pkg.entries().iter().map(|e| e.name.clone()).collect();
    for src in core::iter::once(String::new()).chain(names.into_iter().filter(|n| !n.ends_with(".rels"))) {
        for r in pkg.relationships(&src).unwrap_or_default() {
            if r.kind == REL {
                out.push((src.clone(), r.id.clone(), r.target.clone()));
            }
        }
    }
    out
}

// the content type the package gives a part
fn package_type(bytes: &[u8], name: &str) -> Option<String> {
    let pkg = Package::read(bytes, Limits::VSDX.zip, Rules::DEFAULT).ok()?;
    pkg.content_type(name.strip_prefix('/').unwrap_or(name)).map(String::from)
}

fn write(doc: &Document, format: Option<Format>) -> Result<Vec<u8>, WriteError> {
    vsdx::write(doc, &WriteOptions { format, ..WriteOptions::DEFAULT })
}

pub fn check(h: &mut H) {
    // the rules of an app's type and name
    let types = [
        (REL, true),
        ("urn:example:part", true),
        ("http://schemas.microsoft.com/visio/2010/relationships/page", false),
        ("http://schemas.microsoft.com/office/2006/relationships/vbaProject", false),
        ("HTTP://SCHEMAS.OPENXMLFORMATS.ORG/officeDocument/2006/relationships/image", false),
        ("http://purl.oclc.org/ooxml/officeDocument/relationships/theme", false),
        ("", false),
        ("  ", false),
    ];
    let bad: Vec<&str> = types.iter().filter(|(t, want)| app_parts::is_app_type(t) != *want).map(|t| t.0).collect();
    h.check("appparts/types", bad.is_empty(), format!("wrong: {bad:?}"));
    let names = [
        ("/jflib/scripts/main.jfs", true),
        ("jflib/scripts/main.jfs", true),
        ("/jflib/scripts/Auswahl%20z%C3%A4hlen.jfs", true),
        ("/jflib/scripts/Auswahl zählen.jfs", true),
        ("/visio/scripts/main.jfs", false),
        ("/VISIO/x.jfs", false),
        ("/jflib/scripts/a?.jfs", false),
        ("/jflib/scripts/a:b.jfs", false),
        ("/jflib/../main.jfs", false),
        ("/jflib/scripts/_rels/main.jfs.rels", false),
        ("/[Content_Types].xml", false),
        ("", false),
    ];
    let bad: Vec<&str> = names.iter().filter(|(n, want)| app_parts::part_name_ok(n) != *want).map(|t| t.0).collect();
    h.check("appparts/names", bad.is_empty(), format!("wrong: {bad:?}"));

    // a new drawing gets two scripts in one transaction
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let main_src: &[u8] = b"let n = len(doc.pages)\nprint(n)\n";
    let lib_src: &[u8] = "fn gruss() { return \"Grüße\" }\n".as_bytes();
    let two = [part("/jflib/scripts/main.jfs", main_src), part("/jflib/scripts/Hilfe%20und%20Gr%C3%BC%C3%9Fe.jfs", lib_src)];
    let mut tx = doc.transaction("Skripte");
    let r = app_parts::set_of_type(&mut tx, REL, &two);
    let added = tx.commit();
    h.check("appparts/add", r == Ok(true) && added.is_some() && listed(&doc).len() == 2, format!("{r:?}, {} parts", listed(&doc).len()));
    let Ok(b1) = write(&doc, None) else {
        h.check("appparts/write", false, String::from("the drawing with scripts does not write"));
        return;
    };
    let rels = package_rels(&b1);
    let types_ok = two.iter().all(|p| package_type(&b1, p.name).as_deref() == Some(CT));
    h.check("appparts/write",
        rels.len() == 2 && rels.iter().all(|r| r.0 == "visio/document.xml") && rels[0].2 == "../jflib/scripts/main.jfs"
            && rels[1].2 == "../jflib/scripts/Hilfe%20und%20Gr%C3%BC%C3%9Fe.jfs" && types_ok,
        format!("{rels:?}, content types {types_ok}"));

    // read back: the parts in their order, the relationships from the main part; written again
    // the same bytes
    let Ok(l1) = vsdx::read(&b1, &Limits::VSDX) else {
        h.check("appparts/read", false, String::from("the file does not read"));
        return;
    };
    let got = listed(&l1.doc);
    let want: Vec<(String, String, Vec<u8>)> = two.iter().map(|p| (String::from(p.name), String::from(CT), p.data.to_vec())).collect();
    let rel_src: Vec<String> = l1.doc.rels.iter().filter(|r| l1.doc.str(r.kind) == REL).map(|r| String::from(l1.doc.str(r.source))).collect();
    h.check("appparts/read", got == want && rel_src == [MAIN, MAIN] && l1.warnings.is_empty(), format!("{:?} from {rel_src:?}, {} warnings", got.iter().map(|g| &g.0).collect::<Vec<_>>(), l1.warnings.len()));
    let b2 = write(&l1.doc, None).unwrap_or_default();
    h.check("appparts/rewrite", b2 == b1, format!("{} and {} bytes", b1.len(), b2.len()));
    if let Some((l, _)) = crate::roundtrip::round(h, "appparts/round", &b1, &WriteOptions::DEFAULT) {
        h.check("appparts/round-parts", listed(&l.doc) == want, format!("{} parts", listed(&l.doc).len()));
    }

    // the same parts again: nothing changes
    let mut d = l1.doc.clone();
    let mut tx = d.transaction("Skripte");
    let r = app_parts::set_of_type(&mut tx, REL, &two);
    let none = tx.commit();
    h.check("appparts/unchanged", r == Ok(false) && none.is_none(), format!("{r:?}"));

    // replaced: the first changed, the second gone, a third new; the relationship of the one
    // that stays keeps its id, the removed one's goes
    let main2: &[u8] = b"print(\"neu\")\n";
    let three: &[u8] = b"// leer\n";
    let new = [part("/jflib/scripts/main.jfs", main2), part("/jflib/scripts/drei.jfs", three)];
    let mut tx = d.transaction("Skripte");
    let r = app_parts::set_of_type(&mut tx, REL, &new);
    let mut change = tx.commit();
    let b3 = write(&d, None).unwrap_or_default();
    let rels3 = package_rels(&b3);
    let back = vsdx::read(&b3, &Limits::VSDX).map(|l| listed(&l.doc)).unwrap_or_default();
    let want3: Vec<(String, String, Vec<u8>)> = new.iter().map(|p| (String::from(p.name), String::from(CT), p.data.to_vec())).collect();
    let kept_id = rels.iter().find(|r| r.2.ends_with("main.jfs")).map(|r| r.1.clone());
    h.check("appparts/replace",
        r == Ok(true) && back == want3 && rels3.len() == 2 && rels3.iter().find(|r| r.2.ends_with("main.jfs")).map(|r| r.1.clone()) == kept_id
            && !rels3.iter().any(|r| r.2.contains("Hilfe")),
        format!("{r:?}: {:?}, {rels3:?}", back.iter().map(|g| &g.0).collect::<Vec<_>>()));
    // undo and redo of that step
    let undone = change.as_mut().is_some_and(|c| c.undo(&mut d)) && listed(&d) == want;
    let redone = change.as_mut().is_some_and(|c| c.redo(&mut d)) && listed(&d) == want3;
    h.check("appparts/undo", undone && redone, format!("undo {undone}, redo {redone}"));
    // all removed: no relationship is left
    let mut tx = d.transaction("Skripte");
    let r = app_parts::set_of_type(&mut tx, REL, &[]);
    let _ = tx.commit();
    let b4 = write(&d, None).unwrap_or_default();
    h.check("appparts/remove", r == Ok(true) && listed(&d).is_empty() && package_rels(&b4).is_empty() && vsdx::read(&b4, &Limits::VSDX).is_ok(), format!("{r:?}, {} rels", package_rels(&b4).len()));

    // refused: a type of the formats, two names of one part, no content type, a name of the
    // model's or of another part (the sample drawing has /custom/thing.bin)
    let Ok(sample) = vsdx::read(&crate::samples::file("vsdx"), &Limits::VSDX) else {
        h.check("appparts/refuse", false, String::from("the sample does not read"));
        return;
    };
    let mut d = sample.doc;
    let parts_before = d.parts.len();
    let mut tx = d.transaction("Skripte");
    let refusals = [
        app_parts::set_of_type(&mut tx, "http://schemas.microsoft.com/visio/2010/relationships/page", &two),
        app_parts::set_of_type(&mut tx, REL, &[part("/jflib/scripts/a.jfs", b""), part("/JFLIB/scripts/A.jfs", b"")]),
        app_parts::set_of_type(&mut tx, REL, &[AppPart { name: "/jflib/scripts/a.jfs", content_type: " ", data: b"" }]),
        app_parts::set_of_type(&mut tx, REL, &[part("/visio/windows.xml", b"")]),
        app_parts::set_of_type(&mut tx, REL, &[part("/custom/thing.bin", b"")]),
    ];
    let untouched = tx.commit().is_none() && listed(&d).is_empty() && d.parts.len() == parts_before;
    h.check("appparts/refuse",
        refusals[..4].iter().all(|r| *r == Err(diagram_core::EditError::Invalid)) && refusals[4] == Err(diagram_core::EditError::Exists) && untouched,
        format!("{refusals:?}, untouched {untouched}"));

    // next to a macro project: both kept in .vsdm; a format without macros still refuses the
    // macro project, and without it the scripts go into .vsdx
    match vsdx::read(&crate::samples::file("vsdm"), &Limits::VSDX) {
        Ok(l) => {
            let mut d = l.doc;
            let mut tx = d.transaction("Skripte");
            let r = app_parts::set_of_type(&mut tx, REL, &two);
            let _ = tx.commit();
            let bm = write(&d, None).unwrap_or_default();
            let back = vsdx::read(&bm, &Limits::VSDX);
            let vba = back.as_ref().is_ok_and(|l| l.doc.macros && l.doc.parts.iter().any(|p| l.doc.str(p.name) == "/visio/vbaProject.bin" && p.data == [0xCC; 64]));
            let scripts = back.as_ref().is_ok_and(|l| listed(&l.doc) == want);
            let plain = write(&d, Some(Format { kind: DocKind::Drawing, macros: false }));
            let removed = vsdx::remove_macros(&mut d);
            let vsdx_bytes = write(&d, Some(Format { kind: DocKind::Drawing, macros: false })).unwrap_or_default();
            let after = vsdx::read(&vsdx_bytes, &Limits::VSDX).is_ok_and(|l| !l.doc.macros && listed(&l.doc) == want);
            h.check("appparts/vsdm",
                r == Ok(true) && vba && scripts && plain == Err(WriteError::Macros) && removed && after,
                format!("vba {vba}, scripts {scripts}, .vsdx {:?}, after remove_macros {after}", plain.err()));
        }
        Err(e) => h.check("appparts/vsdm", false, format!("the sample does not read: {e}")),
    }

    // every format keeps them (a template, a stencil)
    for (kind, ext) in [(DocKind::Template, "vstx"), (DocKind::Stencil, "vssx")] {
        let mut d = vsdx::new_document(kind, Measure::Us);
        let mut tx = d.transaction("Skripte");
        let _ = app_parts::set_of_type(&mut tx, REL, &two);
        let _ = tx.commit();
        let b = write(&d, None).unwrap_or_default();
        let ok = vsdx::read(&b, &Limits::VSDX).is_ok_and(|l| listed(&l.doc) == want) && package_rels(&b).len() == 2;
        h.check(&format!("appparts/{ext}"), ok, format!("{} bytes", b.len()));
    }

    // a package someone else wrote: an app part named from the main part (its own id) and one
    // named from a page part; both read, and both relationships stay where they were
    let mut p = pkg::sample(CT_DRAWING);
    p.part("jflib/scripts/fremd.jfs", CT, "print(1)\n");
    p.part("custom/page-script.jfs", CT, "print(2)\n");
    p.rel("visio/document.xml", "rId77", REL, "../jflib/scripts/fremd.jfs");
    p.rel("visio/pages/page1.xml", "rId78", REL, "../../custom/page-script.jfs");
    let bytes = p.bytes();
    match vsdx::read(&bytes, &Limits::VSDX) {
        Ok(l) => {
            let names: Vec<String> = listed(&l.doc).into_iter().map(|x| x.0).collect();
            let bw = write(&l.doc, None).unwrap_or_default();
            let mut rels = package_rels(&bw);
            rels.sort();
            let want_rels = [
                (String::from("visio/document.xml"), String::from("rId77"), String::from("../jflib/scripts/fremd.jfs")),
                (String::from("visio/pages/page1.xml"), String::from("rId78"), String::from("../../custom/page-script.jfs")),
            ];
            h.check("appparts/foreign",
                names.len() == 2 && names.contains(&String::from("/jflib/scripts/fremd.jfs")) && names.contains(&String::from("/custom/page-script.jfs")) && rels == want_rels,
                format!("{names:?}, {rels:?}"));
        }
        Err(e) => h.check("appparts/foreign", false, format!("read: {e}")),
    }
}
