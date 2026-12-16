// archive_fuzz -- codectest --archive --only fuzz (U25): fixed-seed mutation fuzzing of lib/archive's
// three readers, the ZIP reader, the compound file reader (archive::cfb) and archive::opc. No call may
// panic or take QUICK_US or more.
//
//   zip   archives of every layout the builder of archive_checks makes (stored and DEFLATE, the
//         three data descriptors, ZIP64 in the local and central headers, ZIP64 end records with
//         marks or real values, gaps, junk, comments), of the writer and of LibreOffice
//         (fixtures/lo: .odt, .xlsx, .docx), mutated three ways: bytes; one field of a header
//         found by its signature (local, central, end, ZIP64 end and locator, data descriptor)
//         set to a boundary value, to its value +-1, to the offset of another header or (64 bits)
//         near the end of u64; records changed before they are built (name, data, sizes, CRC,
//         method, flags, the descriptor, ZIP64 flags), so the rest stays consistent. Read with
//         the default and with tight Limits and as a ZipFs; what reads writes and reads back the
//         same.
//   cfb   compound files of diagramiotest's cfbkit.rs (version 3 and 4, the mini stream, large
//         streams, storages, a DIFAT) and LibreOffice's .doc and .xls, mutated in bytes, in header
//         and directory fields and in FAT entries; every entry's children and stream read.
//   opc   packages whose [Content_Types].xml, relationship parts and other parts are mutated as
//         text and packed again (the CRC right), and the ZIP of one in bytes; read under the
//         default rules, exact names and with macros; every relationship resolved; what reads
//         writes and reads back.
//
// JFLIB_FUZZ_SCALE=N runs N times the inputs; JFLIB_FUZZ_TRACE=1 names each input before it runs
// (fuzzkit.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use archive::opc::{self, Package, Rules};
use archive::{Entry, Limits, Method};

use super::{build, entry, noise, rec, sample_package, text, Desc, End, Rec, H, QUICK_US};
use crate::cfbkit::{self, Cfb};
use crate::fuzzkit::{self, mutate, Rng, Run};

/// files of another writer (LibreOffice 26.2, from the synthetic text of fixtures/lo/README.md)
const LO_ODT: &[u8] = include_bytes!("fixtures/lo/probe.odt");
const LO_XLSX: &[u8] = include_bytes!("fixtures/lo/tabelle.xlsx");
const LO_DOCX: &[u8] = include_bytes!("../jfWord/fixtures/lo/probe.docx");
const LO_DOC: &[u8] = include_bytes!("fixtures/lo/probe.doc");
const LO_XLS: &[u8] = include_bytes!("fixtures/lo/tabelle.xls");

const SIGS: [(u32, usize); 6] = [(0x04034b50, 30), (0x02014b50, 46), (0x06054b50, 22), (0x06064b50, 56), (0x07064b50, 20), (0x08074b50, 16)];
const ZIP_TOKENS: [&[u8]; 7] = [b"PK\x03\x04", b"PK\x01\x02", b"PK\x05\x06", b"PK\x06\x06", b"PK\x06\x07", b"PK\x07\x08", b"\x01\x00\x18\x00"];
const NAME_TOKENS: [&[u8]; 10] = [b"..", b"/", b"\\", b":", b"%2e", b"%", b"\0", b"\xff\xfe", b"\xc3\xa4", b"a/"];

fn tight() -> Limits {
    Limits { entries: 4, part_bytes: 4096, total_bytes: 8192, archive_bytes: 64 << 10, ratio: 8 }
}

// where the headers of an archive start, and their lengths (found by signature)
fn heads(z: &[u8]) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    for i in 0..z.len().saturating_sub(3) {
        let s = u32::from_le_bytes([z[i], z[i + 1], z[i + 2], z[i + 3]]);
        if let Some(&(_, n)) = SIGS.iter().find(|x| x.0 == s) {
            v.push((i, n));
        }
    }
    v
}

// one header field set to a boundary value, its value +-1, or the offset of another header
fn field(r: &mut Rng, z: &mut [u8], heads: &[(usize, usize)]) {
    if heads.is_empty() {
        return;
    }
    let (at, n) = heads[r.below(heads.len())];
    let off = at + 4 + 2 * r.below((n - 4) / 2);
    if r.chance(1, 5) {
        // a 64-bit field (ZIP64's sizes, counts and offsets) near the end of u64
        let v = *r.pick(&[0u64, u64::MAX, u64::MAX - 3, u64::MAX - 40, 1 << 63, z.len() as u64 + 1]);
        if let Some(b) = z.get_mut(off..off + 8) {
            b.copy_from_slice(&v.to_le_bytes());
        }
        return;
    }
    let wide = r.chance(1, 2) && off + 4 <= z.len();
    let cur = if wide { z.get(off..off + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) } else { z.get(off..off + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as u32) };
    let v = match r.below(4) {
        0 => *r.pick(&[0u32, 1, 0xFFFF, 0xFFFF_FFFF, 0x7FFF_FFFF, 0x8000_0000, z.len() as u32]),
        1 => cur.wrapping_add(1),
        2 => cur.wrapping_sub(1),
        _ => heads[r.below(heads.len())].0 as u32,
    };
    if wide {
        if let Some(b) = z.get_mut(off..off + 4) {
            b.copy_from_slice(&v.to_le_bytes());
        }
    } else if let Some(b) = z.get_mut(off..off + 2) {
        b.copy_from_slice(&(v as u16).to_le_bytes());
    }
}

// the record lists the builder takes
fn rec_sets() -> Vec<Vec<Rec>> {
    let a = rec("a.txt", b"hello hello hello hello hello", false);
    let b = rec("dir/b.xml", &text(700), true);
    let c = rec("n.bin", &noise(300, 5), true);
    let d = rec("leer", b"", false);
    let mut sets = vec![vec![a.clone()], vec![a.clone(), b.clone(), c.clone(), d.clone()]];
    for desc in [Desc::Narrow, Desc::NarrowSig, Desc::Wide] {
        let mut x = b.clone();
        x.desc = desc;
        x.flags |= 8;
        sets.push(vec![a.clone(), x]);
    }
    let mut l64 = c.clone();
    l64.local64 = true;
    l64.cd64 = true;
    let mut real = a.clone();
    real.local64_real = true;
    let mut gap = d.clone();
    gap.gap = 7;
    sets.push(vec![l64, real, gap]);
    sets
}

/// the seeds, and the names of writer seeds that could not be made (none expected)
fn zip_seeds() -> (Vec<Vec<u8>>, Vec<String>) {
    let mut v = Vec::new();
    let mut failed = Vec::new();
    for (i, s) in rec_sets().iter().enumerate() {
        let end = [End::Plain, End::Z64Marks, End::Z64Real][i % 3];
        v.push(build(s, end, (i % 2) * 5, if i % 4 == 1 { b"kommentar" } else { b"" }).z);
    }
    // (no "sub/" entry: the writer refuses empty name segments; "sub/x.xml" makes the folder)
    let entries = vec![entry("a.txt", b"hallo hallo hallo"), entry("sub/x.xml", &text(2000))];
    for m in [Method::Stored, Method::Deflate(6)] {
        let made = [(format!("write_with {m:?}"), archive::write_with(&entries, Limits::default(), m)), (format!("write_zip64_from {m:?}"), archive::write_zip64_from(&entries, Limits::default(), m, 0))];
        for (name, r) in made {
            match r {
                Ok(z) => v.push(z),
                Err(e) => failed.push(format!("{name}: {e:?}")),
            }
        }
    }
    for (name, r) in [("an empty archive", archive::write(&[], Limits::default())), ("sample_package", sample_package().write(Limits::default(), Method::Deflate(6)).map_err(|_| archive::Error::Invalid))] {
        match r {
            Ok(z) => v.push(z),
            Err(e) => failed.push(format!("{name}: {e:?}")),
        }
    }
    v.extend([LO_ODT.to_vec(), LO_XLSX.to_vec(), LO_DOCX.to_vec()]);
    (v, failed)
}

// a record changed before the archive is built
fn change_rec(r: &mut Rng, x: &mut Rec) {
    match r.below(9) {
        0 => mutate(r, &mut x.name, &NAME_TOKENS, 3),
        1 => mutate(r, &mut x.body, &[], 4),
        2 => x.size = *r.pick(&[0u64, 1, x.size.wrapping_add(1), x.size.wrapping_sub(1), 0xFFFF_FFFF, 1 << 40]),
        3 => x.crc ^= 1 << r.below(32),
        4 => x.method = *r.pick(&[0u16, 8, 9, 12, 14, 99]),
        5 => x.flags ^= *r.pick(&[1u16, 8, 0x40, 0x800, 0x2000]),
        6 => x.desc = *r.pick(&[Desc::No, Desc::Narrow, Desc::NarrowSig, Desc::Wide]),
        7 => {
            x.local64 = r.chance(1, 2);
            x.cd64 = r.chance(1, 2);
            x.local64_real = r.chance(1, 3);
        }
        _ => x.version = *r.pick(&[0u16, 10, 20, 45, 63, 0xFFFF]),
    }
}

fn zip_call(z: &[u8], rt_bad: &mut usize) -> bool {
    let ok = match archive::read(z, Limits::default()) {
        Ok(e) => {
            // what reads writes (stored: a dense DEFLATE archive may outgrow the limits, Limit)
            // and reads back the same
            match archive::write(&e, Limits::default()) {
                Ok(w) => {
                    if archive::read(&w, Limits::default()).ok().as_ref() != Some(&e) {
                        *rt_bad += 1;
                    }
                }
                Err(archive::Error::Limit) => {}
                Err(_) => *rt_bad += 1,
            }
            true
        }
        Err(_) => false,
    };
    let _ = archive::read(z, tight());
    let _ = archive::ZipFs::new(z, Limits::default());
    ok
}

fn zip(t: &mut H) {
    let n = 10_000 * fuzzkit::scale();
    let (seeds, failed) = zip_seeds();
    t.check("zip/seeds", failed.is_empty(), format!("{} seeds, writer seeds that failed: {failed:?}", seeds.len()));
    fuzzkit::dump("zip", &seeds);
    let mut r = Rng::new(0x5A1F);
    let (mut bytes, mut fields, mut recs) = (Run::new("zip/bytes"), Run::new("zip/fields"), Run::new("zip/records"));
    let mut rt_bad = 0;
    for k in 0..n {
        let mut z = seeds[k % seeds.len()].clone();
        mutate(&mut r, &mut z, &ZIP_TOKENS, 4);
        bytes.call(k, &z, |z| zip_call(z, &mut rt_bad));
    }
    for k in 0..n {
        let mut z = seeds[k % seeds.len()].clone();
        let h = heads(&z);
        for _ in 0..1 + r.below(3) {
            field(&mut r, &mut z, &h);
        }
        fields.call(k, &z, |z| zip_call(z, &mut rt_bad));
    }
    let sets = rec_sets();
    for k in 0..n {
        let mut s = sets[k % sets.len()].clone();
        for _ in 0..1 + r.below(2) {
            let i = r.below(s.len());
            change_rec(&mut r, &mut s[i]);
        }
        let end = *r.pick(&[End::Plain, End::Z64Marks, End::Z64Real]);
        let z = build(&s, end, r.below(2) * 3, b"").z;
        recs.call(k, &z, |z| zip_call(z, &mut rt_bad));
    }
    for run in [&bytes, &fields, &recs] {
        t.check(run.name, run.worst_us < QUICK_US, run.line());
    }
    t.check("zip/roundtrip", rt_bad == 0, format!("{rt_bad} archives read did not write and read back the same"));
}

// ------------------------------------------------------------------ cfb

fn cfb_files() -> Vec<cfbkit::Built> {
    let small = cfbkit::stream("klein", &text(300));
    let large = cfbkit::stream("Gross", &noise(9000, 3));
    let sub = cfbkit::storage("Ordner", vec![cfbkit::stream("a", b"eins"), cfbkit::stream("B", &text(5000)), cfbkit::storage("leer", vec![])]);
    let mut v = Vec::new();
    for version in [3u16, 4] {
        v.push(Cfb { version, kids: vec![small.clone(), large.clone(), sub.clone()], ..Cfb::default() }.build());
        v.push(Cfb { version, kids: vec![], ..Cfb::default() }.build());
    }
    v.push(Cfb { version: 3, kids: vec![small, cfbkit::stream("VisioDocument", &text(4096))], min_fat: 110, spare_entries: 5 }.build());
    v
}

fn cfb_call(d: &[u8]) -> bool {
    let _ = archive::cfb::File::read(d, archive::cfb::Limits { file_bytes: 1 << 20, stream_bytes: 4096, entries: 8 });
    let Ok(f) = archive::cfb::File::read(d, archive::cfb::Limits::default()) else { return false };
    for i in 0..=f.entries().len() {
        let _ = f.children(i);
        let _ = f.stream(i);
    }
    let names: Vec<String> = f.entries().iter().skip(1).take(3).map(|e| e.name.clone()).collect();
    let path: Vec<&str> = names.iter().map(String::as_str).collect();
    let _ = f.find(&path);
    true
}

// a field of the header, a directory entry or a FAT entry changed
fn cfb_field(r: &mut Rng, b: &cfbkit::Built, d: &mut [u8]) {
    let small = r.below(64) as u32;
    let v = *r.pick(&[0u32, 1, 2, 0x7F, 0xFFFF, cfbkit::ENDOFCHAIN, cfbkit::FREESECT, cfbkit::FATSECT, cfbkit::DIFSECT, 0x7FFF_FFFF, small]);
    let at = match r.below(3) {
        0 => 0x18 + 2 * r.below((0x200 - 0x18) / 2),
        1 if !b.entries.is_empty() => {
            let e = &b.entries[r.below(b.entries.len())];
            e.at + *r.pick(&[64usize, 66, 68, 72, 76, 116, 120, 124])
        }
        _ if !b.fat.is_empty() => {
            let s = b.fat[r.below(b.fat.len())] as usize;
            (s + 1) * b.sector + 4 * r.below(b.sector / 4)
        }
        _ => 0x2C,
    };
    if let Some(x) = d.get_mut(at..at + 4) {
        x.copy_from_slice(&v.to_le_bytes());
    }
}

fn cfb(t: &mut H) {
    let n = 8000 * fuzzkit::scale();
    let files = cfb_files();
    let mut r = Rng::new(0xCFB);
    let (mut bytes, mut fields) = (Run::new("cfb/bytes"), Run::new("cfb/fields"));
    let mut controls = 0;
    let mut plain: Vec<Vec<u8>> = files.iter().map(|b| b.bytes.clone()).collect();
    plain.extend([LO_DOC.to_vec(), LO_XLS.to_vec()]);
    for d in &plain {
        controls += cfb_call(d) as usize;
    }
    fuzzkit::dump("cfb", &plain);
    t.check("cfb/controls", controls == plain.len(), format!("{controls} of {} unchanged files read", plain.len()));
    for k in 0..n {
        let mut d = plain[k % plain.len()].clone();
        mutate(&mut r, &mut d, &[&cfbkit::SIGNATURE, &[0xFE, 0xFF, 0xFF, 0xFF], &[0xFF; 4]], 4);
        bytes.call(k, &d, cfb_call);
    }
    for k in 0..n {
        let b = &files[k % files.len()];
        let mut d = b.bytes.clone();
        for _ in 0..1 + r.below(3) {
            cfb_field(&mut r, b, &mut d);
        }
        fields.call(k, &d, cfb_call);
    }
    for run in [&bytes, &fields] {
        t.check(run.name, run.worst_us < QUICK_US, run.line());
    }
}

// ------------------------------------------------------------------ opc

const XML_TOKENS: [&[u8]; 16] = [b"<", b">", b"\"", b"&amp;", b"&#0;", b"<!DOCTYPE x [<!ENTITY e \"x\">]>", b"xmlns=\"\"", b"Target=\"../../x\"", b"TargetMode=\"External\"",
    b"%2F", b"/", b"<Override PartName=\"/a\" ContentType=\"t\"/>", b"<Default Extension=\"xml\" ContentType=\"application/xml\"/>", b"<Relationship Id=\"rId9\" Type=\"t\" Target=\"x\"/>", b"Id=\"rId1\"", b"vbaProject"];

fn opc_walk(p: &Package) -> bool {
    let _ = p.main_part();
    let _ = p.content_types().to_xml();
    let names: Vec<String> = p.entries().iter().map(|e| e.name.clone()).collect();
    let mut sources = vec![String::new()];
    sources.extend(names.iter().cloned());
    for s in &sources {
        let _ = p.content_type(s);
        let _ = p.name_of(s);
        let _ = p.part(s);
        if let Ok(rels) = p.relationships(s) {
            for rel in &rels {
                let _ = p.resolve(s, &rel.target);
                let _ = p.rules().resolve(s, &rel.target);
            }
        }
    }
    true
}

fn opc_call(z: &[u8], rt_bad: &mut usize) -> bool {
    let mut ok = false;
    for rules in [Rules::DEFAULT, Rules { exact_names: true, ..Rules::DEFAULT }, Rules { macros: true, ..Rules::DEFAULT }] {
        if let Ok(p) = Package::read(z, Limits::default(), rules) {
            ok |= opc_walk(&p);
            match p.write(Limits::default(), Method::Stored) {
                Ok(w) => match Package::read(&w, Limits::default(), rules) {
                    Ok(q) => {
                        if q.entries() != p.entries() {
                            *rt_bad += 1;
                        }
                    }
                    Err(_) => *rt_bad += 1,
                },
                // stored, a package read from dense DEFLATE parts may outgrow the limits
                Err(opc::Error::Zip(archive::Error::Limit)) => {}
                Err(_) => *rt_bad += 1,
            }
        }
    }
    ok
}

// the ZIP items of a package as written, its content types and relationship parts included
fn items(p: &Package) -> Vec<Entry> {
    p.write(Limits::default(), Method::Stored).ok().and_then(|z| archive::read(&z, Limits::default()).ok()).unwrap_or_default()
}

fn opc_packages() -> Vec<Vec<Entry>> {
    let mut v = vec![items(&sample_package())];
    let mut q = Package::new(Rules::DEFAULT);
    let main = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
    let _ = q.set_part("word/document.xml", main, b"<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body/></w:document>".to_vec());
    let _ = q.set_part("word/media/bild 1.png", "image/png", noise(64, 9));
    let link = opc::Relationship { id: String::from("rId2"), kind: String::from("http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"), target: String::from("https://example.org/a%20b?c#d"), external: true };
    let _ = q.set_relationships("", &[opc::Relationship { id: String::from("rId1"), kind: String::from(opc::OFFICE_DOCUMENT), target: String::from("word/document.xml"), external: false }]);
    let img = opc::Relationship { id: String::from("rId1"), kind: String::from("http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"), target: String::from("media/bild%201.png"), external: false };
    let _ = q.set_relationships("word/document.xml", &[img, link]);
    v.push(items(&q));
    for z in [LO_DOCX, LO_XLSX] {
        v.push(archive::read(z, Limits::default()).unwrap_or_default());
    }
    v
}

fn opc(t: &mut H) {
    let n = 6000 * fuzzkit::scale();
    let packages = opc_packages();
    // every package made and packed, or the group stops here (an empty one would leave the
    // mutations nothing to pick)
    let names = ["sample_package", "the DOCX-like package", "LibreOffice's .docx", "LibreOffice's .xlsx"];
    let mut zips: Vec<Vec<u8>> = Vec::new();
    let mut bad: Vec<String> = Vec::new();
    for (i, e) in packages.iter().enumerate() {
        let name = names.get(i).copied().unwrap_or("a package");
        match archive::write_with(e, Limits::default(), Method::Stored) {
            Ok(z) if !e.is_empty() => zips.push(z),
            Ok(_) => bad.push(format!("{name}: no items")),
            Err(err) => bad.push(format!("{name}: {err:?}")),
        }
    }
    t.check("opc/seeds", bad.is_empty(), format!("{} of {} packages made, failed: {bad:?}", zips.len(), packages.len()));
    if !bad.is_empty() {
        return;
    }
    fuzzkit::dump("opc", &zips);
    let mut r = Rng::new(0x09C);
    let (mut parts, mut bytes) = (Run::new("opc/parts"), Run::new("opc/bytes"));
    let mut rt_bad = 0;
    let mut controls = 0;
    for z in &zips {
        controls += opc_call(z, &mut rt_bad) as usize;
    }
    t.check("opc/controls", controls == zips.len(), format!("{controls} of {} unchanged packages read", zips.len()));
    for k in 0..n {
        let mut e = packages[k % packages.len()].clone();
        let mut renamed = None;
        for _ in 0..1 + r.below(2) {
            // mostly the package's own XML: the content types and the relationships
            let i = if r.chance(2, 3) {
                let xml: Vec<usize> = (0..e.len()).filter(|&i| e[i].name.ends_with(".rels") || e[i].name == opc::CONTENT_TYPES).collect();
                if xml.is_empty() { r.below(e.len()) } else { xml[r.below(xml.len())] }
            } else {
                r.below(e.len())
            };
            if r.chance(1, 8) {
                renamed = Some(i);
            } else {
                mutate(&mut r, &mut e[i].data, &XML_TOKENS, 3);
            }
        }
        // packed again, so the CRC fits the changed data; a name changed as bytes
        let mut recs: Vec<Rec> = e.iter().map(|x| rec(&x.name, &x.data, false)).collect();
        if let Some(i) = renamed {
            mutate(&mut r, &mut recs[i].name, &NAME_TOKENS, 2);
        }
        let z = build(&recs, End::Plain, 0, b"").z;
        parts.call(k, &z, |z| opc_call(z, &mut rt_bad));
    }
    for k in 0..n / 3 {
        let mut z = zips[k % zips.len()].clone();
        mutate(&mut r, &mut z, &XML_TOKENS, 3);
        bytes.call(k, &z, |z| opc_call(z, &mut rt_bad));
    }
    for run in [&parts, &bytes] {
        t.check(run.name, run.worst_us < QUICK_US, run.line());
    }
    t.check("opc/roundtrip", rt_bad == 0, format!("{rt_bad} packages read did not write and read back the same"));
}

pub fn run(t: &mut H) {
    let _quiet = fuzzkit::quiet();
    let before = fuzzkit::peak_mib();
    zip(t);
    cfb(t);
    opc(t);
    let (ok, what) = fuzzkit::memory_since(before);
    t.check("fuzz/memory", ok, what);
}
