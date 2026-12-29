// The targets of tools/cov_fuzz.py that read files: archives, tables, documents, pictures, fonts, PDF,
// drawings, models, dictionaries.  Each one is what the test app of its reader does with a mutated file in
// every run of the suite (apps/codectest/fuzzkit.rs, with a fixed seed): read it, walk through what came,
// write it where there is a writer and read that back.  Here libFuzzer looks for the inputs.
//
// The seeds are those apps' own, written by them (JFLIB_FUZZ_DUMP; cov_fuzz.py, FILE_SEEDS).  Budgets for
// memory and pixels are those of the apps' checks: what a default lets a small file allocate is SEC6 of
// docs/ROADMAP.md, no finding here.
use crate::targets::Fun;
use std::sync::OnceLock;

fn zip(d: &[u8]) {
    use archive::Limits;
    let tight = Limits { entries: 4, part_bytes: 4096, total_bytes: 8192, archive_bytes: 64 << 10, ratio: 8 };
    if let Ok(e) = archive::read(d, Limits::default()) {
        match archive::write(&e, Limits::default()) {
            Ok(w) => assert!(archive::read(&w, Limits::default()).ok().as_ref() == Some(&e), "what was read, written, reads back otherwise"),
            Err(archive::Error::Limit) => {}
            Err(e) => panic!("what was read does not write: {e:?}"),
        }
    }
    let _ = archive::read(d, tight);
    let _ = archive::ZipFs::new(d, Limits::default());
}

fn cfb(d: &[u8]) {
    use archive::cfb::{File, Limits};
    let _ = File::read(d, Limits { file_bytes: 1 << 20, stream_bytes: 4096, entries: 8 });
    let Ok(f) = File::read(d, Limits::default()) else { return };
    for i in 0..=f.entries().len() {
        let _ = f.children(i);
        let _ = f.stream(i);
    }
    let names: Vec<String> = f.entries().iter().skip(1).take(3).map(|e| e.name.clone()).collect();
    let _ = f.find(&names.iter().map(String::as_str).collect::<Vec<_>>());
}

fn opc(d: &[u8]) {
    use archive::opc::{self, Package, Rules};
    for rules in [Rules::DEFAULT, Rules { exact_names: true, ..Rules::DEFAULT }, Rules { macros: true, ..Rules::DEFAULT }] {
        let Ok(p) = Package::read(d, archive::Limits::default(), rules) else { continue };
        let _ = p.main_part();
        let _ = p.content_types().to_xml();
        let mut sources = vec![String::new()];
        sources.extend(p.entries().iter().map(|e| e.name.clone()));
        for s in &sources {
            let _ = (p.content_type(s), p.name_of(s), p.part(s).is_some());
            for rel in p.relationships(s).iter().flatten() {
                let _ = p.resolve(s, &rel.target);
            }
        }
        match p.write(archive::Limits::default(), archive::Method::Stored) {
            Ok(w) => match Package::read(&w, archive::Limits::default(), rules) {
                Ok(q) => assert!(q.entries() == p.entries(), "a package written reads back with other parts"),
                Err(e) => panic!("a package written does not read: {e:?}"),
            },
            Err(opc::Error::Zip(archive::Error::Limit)) => {}
            Err(e) => panic!("a package read does not write: {e:?}"),
        }
    }
}

fn xlsx(d: &[u8]) {
    use sheet_io::xlsx::{Limits, Workbook};
    let tight = Limits { rows: 64, cols: 16, cells: 256, strings: 32, string_bytes: 4096, depth: 16, sheets: 2, names: 4, ..Limits::DEFAULT };
    for lim in [tight, Limits::DEFAULT] {
        let Ok(wb) = Workbook::open(d, lim) else { continue };
        for i in 0..wb.sheets().len().min(8) {
            if let Ok(g) = wb.sheet(i) {
                if let Some(a) = g.used() {
                    let _ = (a.a1(), g.table(&a, true, 1 << 16).is_ok());
                }
            }
            let _ = wb.sheet_table(i, true);
        }
        for n in wb.names() {
            if let Some(a) = &n.area {
                let _ = wb.table(a, true);
            }
            let _ = wb.area(&n.formula);
        }
    }
}

fn csv(d: &[u8]) {
    use sheet_io::csv::{self, CsvLimits, Encoding, Options, WriteOptions};
    let (text, _) = csv::decode(d);
    let _ = csv::detect_delimiter(&text);
    for e in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf16Be, Encoding::Windows1252] {
        let _ = csv::decode_as(d, e);
    }
    let limits = CsvLimits { bytes: 1 << 16, records: 64, fields: 16, cells: 256, field_bytes: 256 };
    let _ = csv::read(d, &Options { limits, ..Options::DEFAULT });
    for (delim, quote) in [(b';', b'"'), (b'\t', b'\''), (b'"', b'"')] {
        if let Ok(c) = csv::read(d, &Options { delimiter: Some(delim), quote, ..Options::DEFAULT }) {
            let _ = csv::to_table(&c, false, true, 1 << 12);
        }
    }
    let Ok(c) = csv::read(d, &Options::DEFAULT) else { return };
    for (header, infer) in [(true, true), (false, false)] {
        let Ok(tb) = csv::to_table(&c, header, infer, 1 << 16) else { continue };
        for o in [WriteOptions::DEFAULT, WriteOptions::GERMAN] {
            let _ = csv::write_table(&tb, &o).map(|w| csv::read(&w, &Options::DEFAULT));
        }
    }
}

fn ini(d: &[u8]) {
    use base::ini::Ini;
    let text = Ini::parse(d).to_bytes();
    assert!(Ini::parse(&text).to_bytes() == text, "an INI text written, read and written again differs");
}

// ------------------------------------------------------------------ documents

// what a reader returned, through every writer and back
fn again(d: &doc_core::Document) {
    let _ = doc_io::clipboard_rtf_encode(d).map(|b| doc_io::clipboard_rtf_decode(&b));
    let _ = doc_io::clipboard_html_encode(d).map(|b| doc_io::clipboard_html_decode(&b));
    let _ = doc_io::encode_docx(d).map(|b| doc_io::decode_docx(&b));
}

fn docx(d: &[u8]) {
    let _ = doc_io::decode_docx(d).map(|d| again(&d));
    let Ok(mut f) = doc_io::DocxFile::open(d) else { return };
    let _ = (f.preview().len(), f.report());
    let _ = f.encode(None);
    if let Some(doc) = f.document().cloned() {
        let _ = f.encode(Some(&doc));
    }
    let runs: Vec<(usize, String)> = f.text_runs().iter().take(3).map(|r| (r.index, r.text.clone())).collect();
    for (i, t) in runs {
        if f.replace_text(i, &t, &format!("{t} \u{e4}<&>")).is_ok() {
            let _ = f.encode(None);
            let _ = (f.undo(), f.redo());
        }
    }
}

fn bib(d: &[u8]) {
    use doc_io::BibliographyFormat::{Bibtex, Ris, WordXml};
    for f in [WordXml, Ris, Bibtex] {
        if let Ok(s) = doc_io::decode_bibliography(d, f) {
            for g in [WordXml, Ris, Bibtex] {
                let _ = doc_io::encode_bibliography(&s, g).map(|x| doc_io::decode_bibliography(&x, g));
            }
        }
    }
}

// ------------------------------------------------------------------ pictures

fn dec(frame: u32, flags: u32) -> img_core::ImgDec<'static> {
    let flags = flags | img_core::IMGD_ICC | img_core::IMGD_EXIF | img_core::IMGD_XMP;
    img_core::ImgDec { flags, frame, hint: 0, maxpx: 1 << 20, maxmem: 128 << 20, cancel: None }
}

fn picture(c: &img_core::Codec, d: &[u8]) {
    use img_core::{ImgMeta, IMGD_STRAIGHT};
    if let Some(p) = c.probe {
        let _ = p(d, &mut ImgMeta::default());
    }
    if let Some(f) = c.decode {
        let (mut frames, mut frame) = (1, 0);
        while frame < frames.min(4) {
            let mut m = ImgMeta { orient: 1, frames: 1, ..ImgMeta::default() };
            if f(d, &mut gfx::Surface::default(), &dec(frame, if frame % 2 == 1 { IMGD_STRAIGHT } else { 0 }), &mut m) != 0 {
                break;
            }
            if !m.exif.is_empty() {
                exif(&m.exif);
            }
            if !m.icc.is_empty() {
                icc(&m.icc);
            }
            frames = m.frames.max(1);
            frame += 1;
        }
    }
    if let Some(s) = c.scan {
        let _ = s(d, &mut ImgMeta::default(), img_core::IMGD_ICC | img_core::IMGD_EXIF | img_core::IMGD_XMP);
    }
    // (the format told by its first bytes, straight alpha on the first frame too)
    let _ = img_core::io::decode_ex(d, Some(&dec(0, IMGD_STRAIGHT)), Some(&mut ImgMeta::default()));
}

fn exif(d: &[u8]) {
    use img_core::exif::{exif_copy_orient1, exif_orientation, exif_read, exif_set_orientation};
    let _ = (exif_read(d), exif_orientation(d));
    let _ = exif_set_orientation(&mut d.to_vec(), 6);
    let _ = exif_read(&exif_copy_orient1(d));
}

fn icc(d: &[u8]) {
    use img_core::{icc, icc_cms, icc_xform};
    let _ = (icc::icc_check(d), icc::icc_jpeg_segments(d));
    let _ = icc_cms::profile_info(d).is_ok();
    let _ = icc_cms::ColorTransform::new(d, None, 0, 0);
    let _ = icc_xform::IccXform::build(Some(d), None, 0, 0);
    let _ = icc_xform::IccXform::build(None, Some(d), 1, 0);
}

fn svg(d: &[u8]) {
    let _ = img_svg::sniff(d);
    let Ok(s) = img_svg::Svg::parse(d) else { return };
    let _ = (s.size(), s.view_box(), s.title().len(), s.truncated(), s.element_count());
    let _ = s.rasterize(48, 40, &mut img_svg::Opts::default());
    let _ = img_svg::rasterize(d, 24, 24);
}

// ------------------------------------------------------------------ fonts

fn font(d: &[u8]) {
    let mut t = text::Text::new([&[]; 4], [[""; 5]; 4]);
    for face in 0..text::Text::face_count(d).clamp(0, 2) as u32 {
        let id = t.load_mem(d, face);
        if id < 0 {
            continue;
        }
        let f = id as u32;
        let glyphs = (t.metrics(f).unwrap_or_default().nglyphs as u32).min(300);
        for w in 0..8 {
            let _ = t.name(f, w).len();
        }
        t.gp = text::Gp { x: 0.0, y: 100.0, sx: 0.01, sy: 0.01, dx: 0, dy: 0 };
        let mut layers = Vec::new();
        for g in 0..glyphs {
            t.glyph_box(f, g);
            t.path.reset();
            t.glyph_path(f, g);
            t.adv(f, g);
            t.layers(f, g, 8, &mut layers);
            t.kern(f, g, g.wrapping_mul(8).wrapping_add(3) % glyphs);
        }
        for cp in (0..0x3000).step_by(7).chain((0x3000..0x11_0000).step_by(997)) {
            t.glyph(f, cp);
            t.has(f, cp);
        }
        let mut sf = gfx::Surface::new(200, 80, gfx::FMT_PARGB);
        let mut dc = gfx::Dc::new(200, 80);
        dc.begin(&sf);
        dc.set_color(0xFF10_2030);
        for shape in [false, true] {
            let was = t.set_shaping(shape);
            t.set_font(f, 14 * 256);
            t.draw(&mut dc, &mut sf, 4, 20, "AV fi \u{e4} \u{5e9}\u{5dc}\u{5d5}\u{5dd} 12 \u{627}\u{644} \u{915}\u{94d}\u{937}".as_bytes());
            t.set_shaping(was);
        }
        t.unload(f);
    }
}

fn fontconf(d: &[u8]) {
    let Ok(s) = std::str::from_utf8(d) else { return };
    let mut c = text::fontconf::FontConf::new();
    // (a folder that is not there: an <include> reads nothing)
    c.parse(s, "/nowhere/fontconf");
    for fam in ["sans-serif", "monospace", "Helvetica & Co", "x"] {
        for lang in ["", "ja-JP", "zh-Hant-TW"] {
            let _ = c.candidates(fam, lang);
        }
    }
    let _ = c.lang_families("ja");
}

// ------------------------------------------------------------------ PDF, drawings, models, dictionaries

fn pdf_open(d: &[u8]) -> Option<pdf::read::Document> {
    pdf::read::Document::open_with(d.to_vec(), &pdf::read::Options { password: String::new(), max_stream: 4 << 20 }).ok()
}

fn pdf_read(d: &[u8]) {
    let Some(doc) = pdf_open(d) else { return };
    let _ = (doc.info(), doc.metadata(), doc.language(), doc.outlines(), doc.fields(), doc.attachments());
    for i in 0..doc.page_count().min(4) {
        let _ = (doc.text(i), doc.annotations(i), doc.page_label(i));
    }
}

fn pdf_render(d: &[u8]) {
    let Some(doc) = pdf_open(d) else { return };
    for i in 0..doc.page_count().min(2) {
        let _ = doc.render(i, &pdf::read::RenderOptions { dpi: 18.0, ..Default::default() });
    }
}

fn drawing(doc: &diagram_core::Document) {
    use diagram_core::render::{build, ApproxMeasure, Options};
    for p in doc.pages().take(2).collect::<Vec<_>>() {
        let _ = build(doc, p, &mut ApproxMeasure, &Options::default());
    }
}

fn spell(d: &[u8]) {
    // (the two files of a dictionary, as apps/spelltest/fuzz.rs writes its seeds)
    const CUT: &[u8] = b"\n\x00DIC\x00\n";
    let at = d.windows(CUT.len()).position(|w| w == CUT).unwrap_or(d.len());
    let dict = spell::Dictionary::from_bytes(&d[..at], d.get(at + CUT.len()..).unwrap_or_default());
    for w in ["Haus", "Hausschuhe", "blau", "Katzen", "\u{d6}l", ""] {
        let _ = dict.check(w);
    }
    for w in ["Hasu", "blaun"] {
        let _ = dict.suggest(w);
    }
}

fn hyphen(d: &[u8]) {
    let Some(h) = spell::Hyphenator::from_dic(d) else { return };
    for w in ["Schifffahrt", "abcabcabcabcabcabcabcabcabcabc", "\u{d6}lk\u{e4}nnchen", "a", ""] {
        let _ = h.hyphenate(w);
        let _ = h.hyphenated(w, "\u{AD}");
    }
}

fn targets() -> Vec<(&'static str, Fun)> {
    use diagram_io::{vdx, vsdx};
    // (what an SVG, a document or a PDF embeds is decoded through img_core's table of codecs)
    img_all::use_all_codecs();
    let mut v: Vec<(&'static str, Fun)> = vec![
        ("zip", Box::new(zip)),
        ("cfb", Box::new(cfb)),
        ("opc", Box::new(opc)),
        ("xlsx", Box::new(xlsx)),
        ("csv", Box::new(csv)),
        ("ini", Box::new(ini)),
        ("rtf", Box::new(|d: &[u8]| drop(doc_io::clipboard_rtf_decode(d).map(|d| again(&d))))),
        ("html", Box::new(|d: &[u8]| drop(doc_io::clipboard_html_decode(d).map(|d| again(&d))))),
        ("docx", Box::new(docx)),
        ("bib", Box::new(bib)),
        ("fragment", Box::new(|d: &[u8]| drop(doc_io::decode_document_fragment(d).map(|f| again(&f.document))))),
        ("library", Box::new(|d: &[u8]| drop(doc_io::decode_source_library(d).map(|l| doc_io::encode_source_library(&l))))),
        ("exif", Box::new(exif)),
        ("icc", Box::new(icc)),
        ("svg", Box::new(svg)),
        ("font", Box::new(font)),
        ("fontconf", Box::new(fontconf)),
        ("pdf_read", Box::new(pdf_read)),
        ("pdf_render", Box::new(pdf_render)),
        ("vsdx", Box::new(|d: &[u8]| {
            if let Ok(l) = vsdx::read(d, &vsdx::Limits::VSDX) {
                drawing(&l.doc);
                let _ = vsdx::write(&l.doc, &vsdx::WriteOptions { level: 0, ..Default::default() }).map(|b| vsdx::read(&b, &vsdx::Limits::VSDX));
            }
        })),
        ("vdx", Box::new(|d: &[u8]| {
            if let Ok(l) = vdx::read(d, diagram_core::DocKind::Drawing, &vsdx::Limits::VSDX) {
                drawing(&l.doc);
            }
        })),
        ("dxf", Box::new(|d: &[u8]| drop(dxf::load(d, &dxf::Limits::DEFAULT)))),
        ("gltf", Box::new(|d: &[u8]| {
            let limits = gltf::Limits { buffer_bytes: 64 << 20, vertices: 1 << 20, indices: 1 << 22, ..gltf::Limits::DEFAULT };
            let _ = gltf::load_without_images(d, &mut |_| None, &limits);
        })),
        ("spell", Box::new(spell)),
        ("hyphen", Box::new(hyphen)),
    ];
    let codecs: [(&'static str, &'static img_core::Codec); 14] = [
        ("png", &img_png::CODEC),
        ("jpeg", &img_jpeg::CODEC),
        ("bmp", &img_bmp::CODEC),
        ("gif", &img_gif::CODEC),
        ("tiff", &img_tiff::CODEC),
        ("tga", &img_tga::CODEC),
        ("dds", &img_dds::CODEC),
        ("webp", &img_webp::CODEC),
        ("avif", &img_avif::CODEC),
        ("heif", &img_heif::CODEC),
        ("jxl", &img_jxl::CODEC),
        ("jxr", &img_jxr::CODEC),
        ("pdn", &img_pdn::CODEC),
        ("psd", &img_all::psd::CODEC),
    ];
    v.extend(codecs.map(|(n, c)| (n, Box::new(move |d: &[u8]| picture(c, d)) as Fun)));
    v
}

static SET: OnceLock<Vec<(&'static str, Fun)>> = OnceLock::new();

/// the target of this name, None: it is one of targets.rs
pub fn get(name: &str) -> Option<&'static Fun> {
    SET.get_or_init(targets).iter().find(|t| t.0 == name).map(|t| &t.1)
}
