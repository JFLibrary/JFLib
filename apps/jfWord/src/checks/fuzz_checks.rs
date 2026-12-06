// fuzz_checks -- (U25) fixed-seed mutation fuzzing of doc_io's readers, part of --self-test and alone
// with --self-test-fuzz. Each reader gets inputs another program could hand it: the clipboard's RTF
// and HTML (any program can fill it), DOCX files, bibliographies (Word's XML, RIS, BibTeX), the
// native fragment and the source library. No call may panic or take a second; what a reader
// returns is encoded again by every writer (RTF, HTML, DOCX, fragment) and read back, also without
// a panic; and every own encoding of the sample documents is made and reads back (the controls;
// DOCX as the model, through decode_docx), the sample documents made with all their edits.
//
//   rtf        the writer's RTF of sample documents, LibreOffice's (fixtures/lo), and hand-made RTF
//              as Word, WordPad and others put it on the clipboard; changed in bytes with RTF's
//              tokens (groups, control words with extreme parameters, \u, \'xx, \bin, tables,
//              destinations, code pages)
//   html       the writer's HTML, LibreOffice's HTML and XHTML and HTML as browsers and Word write
//              it, changed with HTML's tokens
//   cf_html    some of them wrapped as CF_HTML (Windows' clipboard format) with the header's
//              offsets changed too: through plat::clip_html_decode, then the fragment as HTML
//   docx       the writer's DOCX and LibreOffice's: one part changed as text (WordprocessingML's
//              tokens) and packed again; read as the model (decode_docx) and as a DocxFile (preview,
//              report, the model, text runs replaced, undo, redo, encoded)
//   bib        Word's XML, RIS and BibTeX of the sample sources and hand-made ones, in bytes
//   fragment   the native fragment of the sample documents (its DOCX changed as above), shown in
//              a context
//   library    the source library, in bytes
//
// JFLIB_FUZZ_SCALE=N runs N times the inputs; JFLIB_FUZZ_TRACE=1 names each input before it runs
// (apps/codectest/fuzzkit.rs).

use alloc::{format, string::String, vec, vec::Vec};
use doc_core::{Document, DocumentFragment, Edit, Editor, NoteKind, SourceLibrary, TextFormat};
use doc_io::BibliographyFormat;

#[path = "../../../codectest/fuzzkit.rs"]
#[allow(dead_code)]
mod fuzzkit;
use fuzzkit::{Rng, Run, mutate};

/// a call must end within this many microseconds
const QUICK_US: u64 = 1_000_000;

const LO_RTF: &[u8] = include_bytes!("../../fixtures/lo/probe.rtf");
const LO_HTML: &[u8] = include_bytes!("../../fixtures/lo/probe.html");
const LO_XHTML: &[u8] = include_bytes!("../../fixtures/lo/probe.xhtml");
const LO_DOCX: &[u8] = include_bytes!("../../fixtures/lo/probe.docx");

/// the sample documents, and the edits that failed (none may: each one adds what the seeds
/// should cover). The sample's text starts with "Grüße": offsets are bytes on char boundaries.
fn docs() -> (Vec<Document>, Vec<&'static str>) {
    let base = super::sample();
    let mut v = vec![Document::default(), base.clone()];
    let mut failed = Vec::new();
    let Ok(mut e) = Editor::new(base) else { return (v, vec!["Editor::new"]) };
    let bold = TextFormat { bold: Some(true), italic: Some(true), underline: Some(true), size_half_points: Some(30), ..TextFormat::default() };
    let edits = [
        ("FormatText", Edit::FormatText { paragraph: 1, inline: 0, start: 0, end: "Grüße".len(), format: bold }),
        ("InsertNote footnote", Edit::InsertNote { paragraph: 1, inline: 0, offset: 2, kind: NoteKind::Footnote, text: String::from("Fußnote") }),
    ];
    for (name, edit) in edits {
        if e.apply(edit).is_err() {
            failed.push(name);
        }
    }
    v.push(e.document().clone());
    let edits = [
        ("InsertTable", Edit::InsertTable { paragraph: 1, offset: 2, rows: 2, columns: 3 }),
        ("InsertNote endnote", Edit::InsertNote { paragraph: 1, inline: 0, offset: 1, kind: NoteKind::Endnote, text: String::from("Endnote") }),
    ];
    for (name, edit) in edits {
        if e.apply(edit).is_err() {
            failed.push(name);
        }
    }
    v.push(e.document().clone());
    (v, failed)
}

// what a reader returned, through every writer and back
fn again(d: &Document) {
    let _ = doc_io::clipboard_rtf_encode(d).map(|b| doc_io::clipboard_rtf_decode(&b));
    let _ = doc_io::clipboard_html_encode(d).map(|b| doc_io::clipboard_html_decode(&b));
    let _ = doc_io::encode_docx(d).map(|b| doc_io::decode_docx(&b));
    let f = DocumentFragment { document: d.clone() };
    let _ = doc_io::encode_document_fragment(&f).map(|b| doc_io::decode_document_fragment(&b));
}

// ------------------------------------------------------------------ the readers

fn rtf_call(b: &[u8]) -> bool {
    doc_io::clipboard_rtf_decode(b).map(|d| again(&d)).is_ok()
}

fn html_call(b: &[u8]) -> bool {
    doc_io::clipboard_html_decode(b).map(|d| again(&d)).is_ok()
}

/// CF_HTML: plat's decoder of the header and its offsets, then the fragment as HTML
fn cf_call(b: &[u8]) -> bool {
    plat::clip_html_decode(b).is_some_and(|frag| html_call(&frag))
}

fn docx_call(b: &[u8]) -> bool {
    let model = doc_io::decode_docx(b).map(|d| again(&d)).is_ok();
    let Ok(mut f) = doc_io::DocxFile::open(b) else { return model };
    let _ = f.preview().len();
    let _ = f.report();
    let doc = f.document().cloned();
    let _ = f.encode(None);
    if let Some(d) = &doc {
        let _ = f.encode(Some(d));
        again(d);
    }
    let runs: Vec<(usize, String)> = f.text_runs().iter().take(3).map(|r| (r.index, r.text.clone())).collect();
    for (i, t) in runs {
        if f.replace_text(i, &t, &format!("{t} ä<&>")).is_ok() {
            let _ = f.encode(None);
            let _ = f.undo();
            let _ = f.redo();
        }
    }
    true
}

/// the control of the own DOCX: the model must read it (docx_call also takes what DocxFile
/// keeps only in its preserving mode)
fn docx_model(b: &[u8]) -> bool {
    doc_io::decode_docx(b).is_ok()
}

fn bib_call(b: &[u8]) -> bool {
    let all = [BibliographyFormat::WordXml, BibliographyFormat::Ris, BibliographyFormat::Bibtex];
    let mut ok = false;
    for f in all {
        if let Ok(s) = doc_io::decode_bibliography(b, f) {
            ok = true;
            for g in all {
                let _ = doc_io::encode_bibliography(&s, g).map(|x| doc_io::decode_bibliography(&x, g));
            }
        }
    }
    ok
}

fn fragment_call(b: &[u8]) -> bool {
    let Ok(f) = doc_io::decode_document_fragment(b) else { return false };
    let _ = doc_io::clipboard_display_fragment(&f, &super::sample());
    again(&f.document);
    true
}

fn library_call(b: &[u8]) -> bool {
    let Ok(l) = doc_io::decode_source_library(b) else { return false };
    let _ = doc_io::encode_source_library(&l).map(|x| doc_io::decode_source_library(&x));
    true
}

// ------------------------------------------------------------------ seeds

const RTF_HAND: [&[u8]; 5] = [
    b"{\\rtf1\\ansi\\ansicpg1252\\deff0\\deflang1031{\\fonttbl{\\f0\\fswiss\\fcharset0 Arial;}{\\f1\\froman\\fcharset128 MS Mincho;}}{\\colortbl ;\\red255\\green0\\blue0;\\red0\\green77\\blue187;}{\\*\\generator Riched20 10.0.22621}\\viewkind4\\uc1\\pard\\sa200\\sl276\\slmult1\\f0\\fs22\\lang7 Hallo {\\b fett} {\\i kursiv} {\\ul unter}\\cf1 rot\\cf0\\par\\pard\\qc\\u8364?\\'e4\\'fc\\par\\pard\\li720\\fi-360 Einzug\\tab Tab\\par}",
    b"{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Calibri;}}\\trowd\\trgaph108\\trleft-108\\clbrdrt\\brdrs\\brdrw10\\cellx2000\\clcbpat1\\cellx4000\\pard\\intbl A\\cell B\\cell\\row\\trowd\\cellx2000\\cellx4000\\pard\\intbl\\itap1 C\\cell D\\cell\\row\\pard\\par}",
    b"{\\rtf1\\ansi\\ansicpg932{\\fonttbl{\\f0\\fcharset128 MS Gothic;}{\\f1\\fcharset136 PMingLiU;}}\\f0\\'82\\'a0\\'82\\'a2 \\f1\\'a4\\'a4\\par}",
    b"{\\rtf1\\ansi{\\*\\unknowndest ignored {nested}}{\\info{\\title T}{\\author A}}\\pard\\plain\\s1\\b\\fs32 Titel\\par\\pard\\plain {\\super 2}{\\sub i}\\strike x\\strike0\\par{\\field{\\*\\fldinst HYPERLINK \"https://example.org\"}{\\fldrslt Verweis}}\\par}",
    b"{\\rtf1\\ansi\\uc2\\u20013\\'a4\\'a4\\u25991??{\\bin3 \x00\x01\x02}\\line\\page\\sect\\emdash\\endash\\lquote\\rquote\\ldblquote\\rdblquote\\bullet\\~\\-\\_\\{\\}\\\\\\par}",
];

const HTML_HAND: [&[u8]; 4] = [
    b"<html xmlns:o=\"urn:schemas-microsoft-com:office:office\"><head><style>p.MsoNormal{margin:0cm;font-size:11.0pt;font-family:\"Calibri\",sans-serif}</style></head><body lang=DE><!--StartFragment--><p class=MsoNormal><b><span style='font-size:14.0pt;color:#C00000;mso-ansi-language:DE'>Hallo</span></b> <i>Welt</i><o:p></o:p></p><table class=MsoTableGrid border=1 cellspacing=0><tr><td width=200 valign=top style='border:solid windowtext 1.0pt'><p>1</p></td><td colspan=2><p>2</p></td></tr></table><!--EndFragment--></body></html>",
    b"<meta charset='utf-8'><h1 style=\"color: rgb(0, 0, 0); font-family: Arial;\">Titel</h1><ul><li>eins</li><li>zwei<ol><li>a</li></ol></li></ul><p>Text&nbsp;mit <a href=\"https://example.org\">Verweis</a>, <code>code</code>, <s>alt</s>, <sup>2</sup>, <sub>i</sub>, &euro; &#8364; &#x1F600;</p><script>alert(1)</script><img src=\"https://example.org/x.png\"><style>p{}</style>",
    b"<span style=\"font-size:14pt;font-family:'Times New Roman';text-decoration:underline line-through;font-weight:700;font-style:italic;background-color:yellow;vertical-align:super\">s</span><br><br/><div style=\"text-align:center;margin-left:2cm;text-indent:-1cm;line-height:150%\">zentriert</div>",
    b"<table><tr><td rowspan=\"2\">A</td><td>B</td></tr><tr><td>C<table><tr><td>innen</td></tr></table></td></tr></table><p dir=\"rtl\">\xd7\xa2\xd7\x91\xd7\xa8\xd7\x99\xd7\xaa</p>",
];

/// CF_HTML: Windows' clipboard header with the offsets of the HTML and of its fragment
fn cf_html(html: &[u8]) -> Vec<u8> {
    let head = 105; // the header below with ten-digit numbers
    let body = html.windows(5).position(|w| w.eq_ignore_ascii_case(b"<body")).map(|i| i + html[i..].iter().position(|&c| c == b'>').unwrap_or(0) + 1).unwrap_or(0);
    let end = html.windows(7).rposition(|w| w.eq_ignore_ascii_case(b"</body>")).unwrap_or(html.len());
    let mut v = format!("Version:0.9\r\nStartHTML:{head:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n", head + html.len(), head + body, head + end).into_bytes();
    v.extend_from_slice(html);
    v
}

const BIB_HAND: [&[u8]; 3] = [
    b"@article{key, author = {Lovelace, Ada and Babbage, Charles and {The Analytical Society}}, title = {{On} the \\\"{a} Engine}, journal = J, year = 1843, pages = {1--10}, month = jan}\n@string{J = \"Journal\"}\n@book{b, title = J # \" z\", editor = {von Neumann, John}}\n@comment{x}\n@preamble{\"p\"}\n",
    b"TY  - JOUR\r\nAU  - Lovelace, Ada\r\nA2  - Babbage, C.\r\nTI  - Notes\r\nPY  - 1843///\r\nSP  - 1\r\nEP  - 10\r\nDO  - 10.1234/x\r\nER  - \r\nTY  - BOOK\r\nT1  - Zweites\r\nER  - \r\n",
    b"<?xml version=\"1.0\"?><b:Sources SelectedStyle=\"\" xmlns:b=\"http://schemas.openxmlformats.org/officeDocument/2006/bibliography\"><b:Source><b:Tag>Lov43</b:Tag><b:SourceType>Book</b:SourceType><b:Author><b:Author><b:NameList><b:Person><b:Last>Lovelace</b:Last><b:First>Ada</b:First></b:Person></b:NameList></b:Author></b:Author><b:Title>Notes</b:Title><b:Year>1843</b:Year></b:Source></b:Sources>",
];

const RTF_TOKENS: [&[u8]; 22] = [b"{", b"}", b"\\par ", b"\\u8364?", b"\\u-1?", b"\\'e4", b"\\'", b"\\bin5 ", b"\\bin2147483647 ", b"\\*\\x ", b"\\fs-5", b"\\f99999 ", b"\\cf255", b"\\trowd", b"\\cell ", b"\\row ", b"\\intbl", b"\\itap99", b"\\ansicpg932", b"\\fcharset128", b"\\uc0", b"\\cellx-1"];
const HTML_TOKENS: [&[u8]; 20] = [b"<", b">", b"</td>", b"<td>", b"<table>", b"<tr>", b"<p style=\"", b"font-size:", b"999999999pt", b"<!--StartFragment-->", b"<!--EndFragment-->", b"&#x110000;", b"&amp;", b"<script>", b" colspan=\"100000\"", b" rowspan=\"0\"", b"<br>", b"<li>", b"StartFragment:", b"-0000000001"];
const CF_TOKENS: [&[u8]; 10] = [b"StartHTML:", b"EndHTML:", b"StartFragment:", b"EndFragment:", b"-0000000001", b"9999999999", b"0000000000", b"\r\n", b"<!--StartFragment-->", b"<!--EndFragment-->"];
const DOCX_TOKENS: [&[u8]; 18] = [b"<", b">", b"\"", b"<w:p>", b"<w:r><w:t>x</w:t></w:r>", b"</w:p>", b"<w:tbl>", b"<w:tc>", b"<w:gridSpan w:val=\"1000\"/>", b"<w:vMerge/>", b"<w:footnoteReference w:id=\"9\"/>",
    b"<w:fldChar w:fldCharType=\"begin\"/>", b"<w:instrText> CITATION x </w:instrText>", b"w:val=\"-1\"", b"w:sz=\"999999\"", b"<w:br w:type=\"page\"/>", b"xml:space=\"preserve\"", b"r:id=\"rId99\""];
const LIB_TOKENS: [&[u8]; 8] = [b"<", b">", b"\"", b"next-id=\"0\"", b"next-id=\"18446744073709551615\"", b"<b:Source>", b"</b:Source>", b"<b:Tag>x</b:Tag>"];
const BIB_TOKENS: [&[u8]; 14] = [b"{", b"}", b"@", b"\"", b"#", b",", b"=", b"\\\"", b"TY  - ", b"ER  - ", b"\r\n", b"<b:Source>", b"</b:Source>", b" and "];

fn run_one(name: &'static str, seeds: &[Vec<u8>], n: usize, seed: u64, tokens: &[&[u8]], edits: usize, f: fn(&[u8]) -> bool) -> Run {
    fuzzkit::dump(name, seeds);
    let mut r = Rng::new(seed);
    let mut run = Run::new(name);
    // no seeds (every encoding failed): nothing to change, a run of no inputs counts as failed
    if seeds.is_empty() {
        return run;
    }
    for k in 0..n {
        let mut d = seeds[k % seeds.len()].clone();
        mutate(&mut r, &mut d, tokens, edits);
        run.call(k, &d, f);
    }
    run
}

// one part of a DOCX changed as text (mostly word/document.xml), packed again (behind `prefix`:
// the fragment's magic)
fn docx_run(name: &'static str, seeds: &[Vec<u8>], prefix: &[u8], n: usize, f: fn(&[u8]) -> bool) -> Run {
    fuzzkit::dump(name, seeds);
    let lim = archive::Limits::default();
    let items: Vec<Vec<archive::Entry>> =
        seeds.iter().filter_map(|z| archive::read(z.strip_prefix(prefix).unwrap_or(z), lim).ok()).filter(|e| !e.is_empty()).collect();
    let mut r = Rng::new(0xD0C ^ prefix.len() as u64);
    let mut run = Run::new(name);
    // no package read: a run of no inputs, counted as failed
    if items.is_empty() {
        return run;
    }
    for k in 0..n {
        let mut e = items[k % items.len()].clone();
        let doc = e.iter().position(|x| x.name == "word/document.xml");
        for _ in 0..1 + r.below(2) {
            let i = match doc {
                Some(i) if r.chance(2, 3) => i,
                _ => r.below(e.len()),
            };
            mutate(&mut r, &mut e[i].data, &DOCX_TOKENS, 3);
        }
        let mut z = prefix.to_vec();
        z.extend(archive::write_with(&e, lim, archive::Method::Stored).unwrap_or_default());
        run.call(k, &z, f);
    }
    run
}

/// an own encoding into the seeds; a failed one is named in `failed`
fn add(seeds: &mut Vec<Vec<u8>>, r: Result<Vec<u8>, doc_io::Error>, what: impl FnOnce() -> String, failed: &mut Vec<String>) {
    match r {
        Ok(b) => seeds.push(b),
        Err(e) => failed.push(format!("{}: {e:?}", what())),
    }
}

pub(crate) fn run() -> (usize, usize) {
    let _quiet = fuzzkit::quiet();
    let before = fuzzkit::peak_mib();
    let (mut passed, mut failed) = (0, 0);
    let scale = fuzzkit::scale();
    let (docs, unmade) = docs();
    if unmade.is_empty() {
        passed += 1;
    } else {
        failed += 1;
        plat::write_stdout(format!("FAIL fuzz seeds: edits of the sample documents that failed: {unmade:?}\n").as_bytes());
    }
    // the library's own encodings of the sample documents: each one must read back (the
    // controls); the hand-made seeds and LibreOffice's files only seed the runs
    let mut own: [(&str, Vec<Vec<u8>>, fn(&[u8]) -> bool); 6] = [
        ("rtf", Vec::new(), rtf_call),
        ("html", Vec::new(), html_call),
        ("docx", Vec::new(), docx_model),
        ("fragment", Vec::new(), fragment_call),
        ("bib", Vec::new(), bib_call),
        ("library", Vec::new(), library_call),
    ];
    // an encoding that fails is a failure of its own: it would leave its seed out unseen
    let mut unencoded: Vec<String> = Vec::new();
    for (i, d) in docs.iter().enumerate() {
        add(&mut own[0].1, doc_io::clipboard_rtf_encode(d), || format!("rtf of #{i}"), &mut unencoded);
        add(&mut own[1].1, doc_io::clipboard_html_encode(d), || format!("html of #{i}"), &mut unencoded);
        add(&mut own[2].1, doc_io::encode_docx(d), || format!("docx of #{i}"), &mut unencoded);
        add(&mut own[3].1, doc_io::encode_document_fragment(&DocumentFragment { document: d.clone() }), || format!("fragment of #{i}"), &mut unencoded);
        for f in [BibliographyFormat::WordXml, BibliographyFormat::Ris, BibliographyFormat::Bibtex] {
            add(&mut own[4].1, doc_io::encode_bibliography(&d.sources, f), || format!("{f:?} of #{i}"), &mut unencoded);
        }
    }
    let sources = docs.last().map(|d| d.sources.clone()).unwrap_or_default();
    let next_id = sources.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    for (j, l) in [SourceLibrary { sources, next_id }, SourceLibrary::default()].iter().enumerate() {
        add(&mut own[5].1, doc_io::encode_source_library(l), || format!("library {j}"), &mut unencoded);
    }
    if unencoded.is_empty() {
        passed += 1;
    } else {
        failed += 1;
        plat::write_stdout(format!("FAIL fuzz encode: own encodings that failed: {unencoded:?}\n").as_bytes());
    }
    let mut report = String::new();
    // timed like the mutated inputs: the controls must be quick too
    let mut controls = Run::new("controls");
    for (name, seeds, f) in &own {
        let unread: Vec<usize> = (0..seeds.len()).filter(|&i| !controls.call(i, &seeds[i], f)).collect();
        report.push_str(&format!("{name} {}/{} ", seeds.len() - unread.len(), seeds.len()));
        if seeds.is_empty() || !unread.is_empty() {
            failed += 1;
            plat::write_stdout(format!("FAIL fuzz {name}: own encodings that do not read back: {unread:?} of {}\n", seeds.len()).as_bytes());
        } else {
            passed += 1;
        }
    }
    let [(_, own_rtf, _), (_, own_html, _), (_, own_docx, _), (_, frag, _), (_, own_bib, _), (_, library, _)] = own;
    let mut rtf: Vec<Vec<u8>> = RTF_HAND.iter().map(|s| s.to_vec()).collect();
    rtf.push(LO_RTF.to_vec());
    rtf.extend(own_rtf);
    // CF_HTML (Windows' clipboard format) goes through plat's decoder of its header first
    let mut cf: Vec<Vec<u8>> = [LO_HTML, LO_XHTML, HTML_HAND[0], HTML_HAND[2]].iter().map(|h| cf_html(h)).collect();
    cf.extend(own_html.iter().skip(1).take(2).map(|h| cf_html(h)));
    let mut html: Vec<Vec<u8>> = HTML_HAND.iter().map(|s| s.to_vec()).collect();
    html.extend([LO_HTML.to_vec(), LO_XHTML.to_vec()]);
    html.extend(own_html);
    let mut docx = vec![LO_DOCX.to_vec()];
    docx.extend(own_docx);
    let mut bib: Vec<Vec<u8>> = BIB_HAND.iter().map(|s| s.to_vec()).collect();
    bib.extend(own_bib);
    let runs = [
        controls,
        run_one("rtf", &rtf, 3000 * scale, 0x27F, &RTF_TOKENS, 2, rtf_call),
        run_one("html", &html, 2000 * scale, 0x47A1, &HTML_TOKENS, 2, html_call),
        run_one("cf_html", &cf, 1000 * scale, 0xCF47, &CF_TOKENS, 2, cf_call),
        docx_run("docx", &docx, b"", 1500 * scale, docx_call),
        run_one("bib", &bib, 3000 * scale, 0xB1B, &BIB_TOKENS, 2, bib_call),
        docx_run("fragment", &frag, b"JFWCLIP\x01", 600 * scale, fragment_call),
        run_one("library", &library, 2000 * scale, 0x11B, &LIB_TOKENS, 1, library_call),
    ];
    for run in &runs {
        // a run without inputs (no seeds) fails too
        let ok = run.runs > 0 && run.worst_us < QUICK_US;
        if ok {
            passed += 1;
        } else {
            failed += 1;
        }
        let tag = if ok { "fuzz" } else { "FAIL fuzz" };
        plat::write_stdout(format!("{tag} {}: {}\n", run.name, run.line()).as_bytes());
    }
    plat::write_stdout(format!("fuzz own encodings read back: {report}\n").as_bytes());
    let (ok, what) = fuzzkit::memory_since(before);
    if ok {
        passed += 1;
    } else {
        failed += 1;
    }
    plat::write_stdout(format!("{} {what}\n", if ok { "fuzz" } else { "FAIL fuzz" }).as_bytes());
    (passed, failed)
}
