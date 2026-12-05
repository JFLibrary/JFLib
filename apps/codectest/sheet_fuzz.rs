// sheet_fuzz -- codectest --sheet --only xlsx_fuzz / csv_fuzz (U25): fixed-seed mutation fuzzing of
// lib/sheet_io's readers. No call may panic or take QUICK_US or more.
//
//   xlsx_fuzz  workbooks of the writer and of book() (shared strings with rich and phonetic runs,
//              every cell type, rows and cells without r, date formats, defined names, a table,
//              the 1904 system), one part at a time changed as text (mostly the sheet, the shared
//              strings, the workbook and the styles; tokens of SpreadsheetML) and packed again
//              (the CRC right). Opened under the default and tight Limits; every sheet, its used
//              area as a Table, every name's area as a Table.
//   csv_fuzz   texts in each encoding (UTF-8 with and without BOM, UTF-16 LE and BE,
//              Windows-1252) and delimiter, quoted fields over lines, German numbers and dates,
//              mutated in bytes: decoded, the delimiter guessed, read under the default, a given
//              delimiter and quote and tight limits, typed as a Table, written again and read back.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use archive::{Entry, Method};
use sheet_io::csv::{self, CsvLimits, Encoding, Options};
use sheet_io::xlsx::{BookOut, Limits, SheetOut, WriteOptions, Workbook};
use sheet_io::Value;

use super::{book, ws, H, DECL, MAIN, QUICK_US, R};
use crate::fuzzkit::{self, mutate, Rng, Run};

const XLSX_TOKENS: [&[u8]; 22] = [b"<", b">", b"\"", b"&amp;", b"<c r=\"A1\" t=\"s\"><v>0</v></c>", b"r=\"XFD1048576\"", b"r=\"A0\"", b" t=\"inlineStr\"><is><t>x</t></is",
    b" t=\"e\"", b" t=\"b\"", b" t=\"d\"", b" t=\"str\"", b" s=\"1\"", b"<v>1e308</v>", b"<v>-1</v>", b"<v>2958466</v>", b"_x0000_", b"_xD800_", b"<row r=\"0\">",
    b"numFmtId=\"14\"", b"<definedName name=\"x\" localSheetId=\"9\">Daten!$A$1:$B$2</definedName>", b"xml:space=\"preserve\""];

fn tight() -> Limits {
    Limits { rows: 64, cols: 16, cells: 256, strings: 32, string_bytes: 4096, depth: 16, sheets: 2, names: 4, ..Limits::DEFAULT }
}

fn workbooks() -> Vec<Vec<Entry>> {
    let mut v = Vec::new();
    // the writer's
    let rows = vec![
        vec![Value::Text(String::from("Name")), Value::Text(String::from("Wert")), Value::Text(String::from("Datum")), Value::Text(String::from("Ok"))],
        vec![Value::Text(String::from("Müller & <Söhne>")), Value::Number(1.5), Value::Date(45254.25), Value::Bool(true)],
        vec![Value::Text(String::from("  Leer  ")), Value::Number(-1e300), Value::Date(0.5), Value::Bool(false)],
        vec![Value::Empty, Value::Number(f64::MIN_POSITIVE), Value::Text(String::from("_x0041_ \u{1F600}"))],
    ];
    let b = BookOut { sheets: vec![SheetOut { name: String::from("Daten"), rows: rows.clone(), header_rows: 1, ..SheetOut::default() }, SheetOut { name: String::from("Zwei Blatt"), rows, ..SheetOut::default() }] };
    if let Ok(z) = sheet_io::xlsx::write(&b, &WriteOptions { level: 0, ..WriteOptions::default() }) {
        if let Ok(e) = archive::read(&z, archive::Limits::default()) {
            v.push(e);
        }
    }
    // book(): what the writer does not write
    let cells = "<row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"B1\" t=\"s\"><v>1</v></c><c r=\"C1\" t=\"inlineStr\"><is><t xml:space=\"preserve\"> inline </t></is></c></row>\
                 <row><c t=\"n\" s=\"1\"><v>45254.5</v></c><c s=\"2\"><v>0.75</v></c><c t=\"b\"><v>1</v></c><c t=\"e\"><v>#DIV/0!</v></c><c t=\"str\"><f>A1&amp;B1</f><v>ab</v></c></row>\
                 <row r=\"5\"><c r=\"D5\" t=\"d\"><v>2026-11-23T14:05:00</v></c><c r=\"B5\"><v>3</v></c></row>";
    let strings = "<si><t>eins</t></si><si><r><rPr><b/></rPr><t>fett</t></r><r><t xml:space=\"preserve\"> und _x0041_</t></r><rPh><t>ふ</t></rPh></si><si><t/></si>";
    v.push(book(&ws(cells), strings, &[0, 14, 21, 46], ""));
    let mut names = book(&ws(cells), strings, &[0, 22], "");
    if let Some(w) = names.iter_mut().find(|e| e.name == "xl/workbook.xml") {
        w.data = format!("{DECL}<workbook xmlns=\"{MAIN}\" xmlns:r=\"{R}\"><workbookPr date1904=\"1\"/><sheets><sheet name=\"Daten\" sheetId=\"1\" r:id=\"rId1\"/></sheets><definedNames><definedName name=\"Bereich\">'Daten'!$A$1:$C$2</definedName><definedName name=\"_xlnm.Print_Area\" localSheetId=\"0\">Daten!$A:$B</definedName></definedNames></workbook>").into_bytes();
    }
    v.push(names);
    v.push(archive::read(include_bytes!("fixtures/lo/tabelle.xlsx"), archive::Limits::default()).unwrap_or_default());
    v
}

fn xlsx_call(z: &[u8]) -> bool {
    if let Ok(wb) = Workbook::open(z, tight()) {
        for i in 0..wb.sheets().len() {
            let _ = wb.sheet(i);
        }
    }
    let Ok(wb) = Workbook::open(z, Limits::DEFAULT) else { return false };
    let _ = wb.date1904();
    for i in 0..wb.sheets().len().min(8) {
        if let Ok(g) = wb.sheet(i) {
            let _ = g.cells();
            if let Some(a) = g.used() {
                let _ = a.a1();
                let _ = g.table(&a, true, 1 << 16);
            }
        }
        let _ = wb.sheet_table(i, true);
    }
    let names: Vec<String> = wb.names().iter().map(|n| n.name.clone()).collect();
    for n in &names {
        if let Some(a) = wb.area(n) {
            let _ = wb.table(&a, true);
        }
    }
    true
}

pub fn xlsx(t: &mut H) {
    let _quiet = fuzzkit::quiet();
    let n = 4000 * fuzzkit::scale();
    let books = workbooks();
    let zips: Vec<Vec<u8>> = books.iter().filter_map(|e| archive::write_with(e, archive::Limits::default(), Method::Stored).ok()).collect();
    fuzzkit::dump("xlsx", &zips);
    let controls = zips.iter().filter(|z| xlsx_call(z)).count();
    t.check("xlsx_fuzz/controls", controls == zips.len(), format!("{controls} of {} unchanged workbooks read", zips.len()));
    let mut r = Rng::new(0x5EE7);
    let mut run = Run::new("xlsx_fuzz/parts");
    for k in 0..n {
        let mut e = books[k % books.len()].clone();
        for _ in 0..1 + r.below(2) {
            let main: Vec<usize> = (0..e.len()).filter(|&i| e[i].name.starts_with("xl/") && !e[i].name.contains("_rels")).collect();
            let i = if r.chance(3, 4) && !main.is_empty() { main[r.below(main.len())] } else { r.below(e.len()) };
            mutate(&mut r, &mut e[i].data, &XLSX_TOKENS, 3);
        }
        let z = archive::write_with(&e, archive::Limits::default(), Method::Stored).unwrap_or_default();
        run.call(k, &z, xlsx_call);
    }
    t.check(run.name, run.worst_us < QUICK_US, run.line());
    let (ok, what) = fuzzkit::memory();
    t.check("xlsx_fuzz/memory", ok, what);
}

// ------------------------------------------------------------------ csv

const CSV_TOKENS: [&[u8]; 18] = [b"\"", b",", b";", b"\t", b"|", b"\r\n", b"\n", b"\r", b"\"\"", b"\xef\xbb\xbf", b"\xff\xfe", b"\xfe\xff", b"23.11.2026", b"2026-11-23T14:05", b"1,5", b"-1e400", b"\x00", b"=SUMME(A1)"];

fn utf16(s: &str, le: bool) -> Vec<u8> {
    let mut v = if le { vec![0xFF, 0xFE] } else { vec![0xFE, 0xFF] };
    for u in s.encode_utf16() {
        v.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
    }
    v
}

fn texts() -> Vec<Vec<u8>> {
    let de = "Name;Wert;Datum;Zeit\r\nMüller;1,5;23.11.2026;14:05\r\n\"mehr;\r\nzeilig\";-2,25;1.2.2026 14:05;\r\n;;;\r\n";
    vec![
        b"a,b,c\n1,2,3\n\"x,y\",\"er sagte \"\"hi\"\"\",\n4,,2026-11-23T14:05:00\n".to_vec(),
        de.as_bytes().to_vec(),
        de.replace('ü', "\u{fc}").chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect(),
        [&[0xEF, 0xBB, 0xBF][..], b"k\tv\n\"multi\nline\"\t2026-11-23\nTRUE\tFALSE\n"].concat(),
        utf16("a;b\r\n1;\"2\"\r\n", true),
        utf16("x,y\n\u{20AC},\u{1F600}\n", false),
        b"x|y|z\n\"unterminated|1\n".to_vec(),
        b"".to_vec(),
    ]
}

fn csv_call(d: &[u8]) -> bool {
    let (text, enc) = csv::decode(d);
    let _ = csv::detect_delimiter(&text);
    for e in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf16Be, Encoding::Windows1252] {
        let _ = csv::decode_as(d, e);
    }
    let _ = enc;
    let tight = Options { limits: CsvLimits { bytes: 1 << 16, records: 64, fields: 16, cells: 256, field_bytes: 256 }, ..Options::DEFAULT };
    let _ = csv::read(d, &tight);
    for (delim, quote) in [(b';', b'"'), (b'\t', b'\''), (b'"', b'"')] {
        if let Ok(c) = csv::read(d, &Options { delimiter: Some(delim), quote, ..Options::DEFAULT }) {
            let _ = csv::to_table(&c, false, true, 1 << 12);
        }
    }
    let Ok(c) = csv::read(d, &Options::DEFAULT) else { return false };
    for (header, infer) in [(true, true), (false, false)] {
        if let Ok(tb) = csv::to_table(&c, header, infer, 1 << 16) {
            for o in [csv::WriteOptions::DEFAULT, csv::WriteOptions::GERMAN] {
                if let Ok(w) = csv::write_table(&tb, &o) {
                    let _ = csv::read(&w, &Options::DEFAULT);
                }
            }
        }
    }
    true
}

pub fn csv(t: &mut H) {
    let _quiet = fuzzkit::quiet();
    let n = 6000 * fuzzkit::scale();
    let seeds = texts();
    fuzzkit::dump("csv", &seeds);
    let mut r = Rng::new(0xC5F);
    let mut run = Run::new("csv_fuzz/bytes");
    for k in 0..n {
        let mut d = seeds[k % seeds.len()].clone();
        mutate(&mut r, &mut d, &CSV_TOKENS, 4);
        run.call(k, &d, csv_call);
    }
    t.check(run.name, run.worst_us < QUICK_US, run.line());
    let (ok, what) = fuzzkit::memory();
    t.check("csv_fuzz/memory", ok, what);
}
