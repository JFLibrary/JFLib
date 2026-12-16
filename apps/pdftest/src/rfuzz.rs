// rfuzz -- (U25d) pdf::read and its renderer fuzzed with a fixed seed, past the layers that make
// byte mutations of a PDF useless (the xref, FlateDecode, encryption): a seed document is opened,
// one of its objects is changed and the change is saved as an incremental update
// (pdf::edit::Update), which the reader then has to take. No call may panic or take
// SLOW_US (making and saving the change neither), every seed must open (with its user password
// where it has one), and the group may not add more than fuzzkit::PEAK_MIB to the process's peak.
//
//   read_fuzz     the sample, the writer's form, the RC4 and AES-128 fixtures (opened with their
//                 user password) and rdraw's pages that draw much; per input one or two changes: a stream's
//                 decoded data in bytes (a content stream at the level of its operators and
//                 operands), a value of a dictionary (of an object, or of a stream whose data stays
//                 as encoded, so a changed /Filter or /DecodeParms reaches the reader) set to a
//                 boundary value, a reference to itself, a huge array or string, a name it does
//                 not expect; then everything the reader offers (info, metadata, outlines, fields,
//                 attachments, every page's text, annotations and label), every eighth one also
//                 written again in full and read back
//   render_fuzz   the same changes, the first two pages drawn at 36 dpi
//
// JFLIB_FUZZ_SCALE=N runs N times the inputs; JFLIB_FUZZ_TRACE=1 names each input before it runs
// (apps/codectest/fuzzkit.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use pdf::edit::{Full, Update};
use pdf::read::{Dict, Document, Object, Options, Ref, RenderOptions};

#[path = "../../codectest/fuzzkit.rs"]
#[allow(dead_code)]
mod fuzzkit;
use fuzzkit::{mutate, Rng, Run};

use crate::T;

pub const GROUPS: &[(&str, fn(&mut T))] = &[("read_fuzz", read_fuzz), ("render_fuzz", render_fuzz)];

/// a call (open, read or draw, save) must end within this many microseconds
const SLOW_US: u64 = 2_000_000;

/// operators and operands of content streams
const OPS: [&[u8]; 40] = [
    b" q ", b" Q ", b" cm ", b" re ", b" f ", b" S ", b" W n ", b" BT ", b" ET ", b" Tf ", b" Tj ", b" TJ ", b" Td ", b" Tm ", b" Tr ", b" Do ",
    b" sh ", b" gs ", b" cs ", b" scn ", b" rg ", b" k ", b" d0 ", b" BI /W 9999 /H 9999 ID x EI ", b" m ", b" l ", b" c ", b" h ", b" w ",
    b" d ", b" 1e308 ", b" -1e308 ", b" 99999999999 ", b" -0 ", b" [ ", b" ] ", b" ( ", b" <ff00> ", b" /F1 ", b" /X ",
];

fn seeds() -> Vec<(String, Vec<u8>, String)> {
    let mut v: Vec<(String, Vec<u8>, String)> = Vec::new();
    if let Ok(s) = crate::sample::build() {
        v.push((String::from("sample"), s, String::new()));
    }
    if let Ok(f) = crate::rform::writer_form_doc(None).and_then(|d| d.write().map_err(|e| format!("{e:?}"))) {
        v.push((String::from("form"), f, String::new()));
    }
    // the RC4 and AES-128 ones: opening an AES-256 file (R5, R6) with a password costs 0.2 s;
    // the user password where the file has one (r3_rc4_128_no_user_pw opens without)
    for &(name, data, _, user) in crate::rcheck::FIX.iter().filter(|f| f.2 <= 4) {
        v.push((String::from(name), data.to_vec(), String::from(if user { "user" } else { "" })));
    }
    for (i, p) in crate::rdraw::fuzz_pages().into_iter().enumerate() {
        v.push((format!("page{i}"), p, String::new()));
    }
    v
}

/// every object of a document: (its reference, the object)
fn objects(doc: &Document) -> Vec<(Ref, Object)> {
    let size = match doc.trailer().get("Size") {
        Some(Object::Int(n)) => (*n).clamp(0, 20_000) as u32,
        _ => 0,
    };
    (1..size).map(|num| (Ref { num, generation: 0 }, doc.get(Ref { num, generation: 0 }))).filter(|(_, o)| !matches!(o, Object::Null)).collect()
}

/// a value a reader may not expect at that place
fn odd(r: &mut Rng, me: Ref) -> Object {
    match r.below(12) {
        0 => Object::Int(i64::MAX),
        1 => Object::Int(-1),
        2 => Object::Int(0),
        3 => Object::Real(f64::NAN),
        4 => Object::Real(1e308),
        5 => Object::name("Xyz"),
        6 => Object::Ref(me),
        7 => Object::Ref(Ref { num: 8_000_000, generation: 0 }),
        8 => Object::Array(vec![Object::Int(1); 20_000]),
        9 => Object::String(vec![b'x'; 65_536]),
        10 => Object::Dict(Dict::default()),
        _ => Object::Null,
    }
}

/// a value of d changed (a stream's /Length stays: the writer sets it from the data)
fn changed_dict(r: &mut Rng, d: &Dict, me: Ref, stream: bool) -> Dict {
    let mut d = d.clone();
    let keys: Vec<String> = d.iter().map(|(k, _)| String::from_utf8_lossy(&k.0).into_owned()).filter(|k| !(stream && k == "Length")).collect();
    if keys.is_empty() || r.chance(1, 6) {
        let key = *r.pick(&["Type", "Subtype", "DecodeParms", "Filter", "Kids", "Count", "Contents", "Resources", "MediaBox", "Font", "Widths", "W"]);
        d.insert(key, odd(r, me));
    } else {
        let k = &keys[r.below(keys.len())];
        d.insert(k, odd(r, me));
    }
    d
}

/// a seed with one or two of its objects changed, saved as an incremental update
fn changed(r: &mut Rng, doc: &Document, objs: &[(Ref, Object)]) -> Option<Vec<u8>> {
    let mut up = Update::new(doc);
    for _ in 0..1 + r.below(2) {
        let (me, o) = &objs[r.below(objs.len())];
        match o {
            Object::Stream(s) => {
                if r.chance(1, 4) {
                    // its dictionary changed, its data as encoded in the file (set_stream would
                    // write /FlateDecode over a changed /Filter and drop /DecodeParms)
                    let mut s = (**s).clone();
                    s.dict = changed_dict(r, &s.dict, *me, true);
                    let _ = up.set(*me, Object::Stream(alloc::boxed::Box::new(s)));
                } else {
                    let mut data = doc.decode(s).unwrap_or_default();
                    mutate(r, &mut data, &OPS, 4);
                    let mut d = s.dict.clone();
                    d.remove("Filter");
                    let _ = up.set_stream(*me, d, &data);
                }
            }
            Object::Dict(d) => {
                let d = changed_dict(r, d, *me, false);
                let _ = up.set(*me, Object::Dict(d));
            }
            _ => {
                let _ = up.set(*me, odd(r, *me));
            }
        }
    }
    up.save().ok()
}

fn read_all(data: Vec<u8>, pw: &str, full: bool) -> bool {
    let Ok(doc) = Document::open_with(data, &Options { password: String::from(pw), max_stream: 8 << 20 }) else { return false };
    let _ = doc.info();
    let _ = doc.metadata();
    let _ = doc.language();
    let _ = doc.outlines();
    let _ = doc.fields();
    let _ = doc.attachments();
    for i in 0..doc.page_count().min(8) {
        let _ = doc.text(i);
        let _ = doc.annotations(i);
        let _ = doc.page_label(i);
    }
    if full {
        if let Ok(b) = Update::new(&doc).save_full(&Full::default()) {
            let _ = Document::open_with(b, &Options { password: String::from(pw), ..Options::default() }).map(|d| d.page_count());
        }
    }
    true
}

fn draw(data: Vec<u8>, pw: &str) -> bool {
    let Ok(doc) = Document::open_with(data, &Options { password: String::from(pw), max_stream: 8 << 20 }) else { return false };
    let opt = RenderOptions { dpi: 36.0, ..Default::default() };
    for i in 0..doc.page_count().min(2) {
        let _ = doc.render(i, &opt);
    }
    true
}

fn run(t: &mut T, name: &'static str, rounds: usize, seed: u64, f: &dyn Fn(Vec<u8>, &str, usize) -> bool) {
    let _quiet = fuzzkit::quiet();
    // pdftest's budget checks before this group go far higher: only what it adds counts
    let before = fuzzkit::peak_mib();
    let seeds = seeds();
    fuzzkit::dump(name, &seeds.iter().map(|s| s.1.clone()).collect::<Vec<_>>());
    let docs: Vec<(Document, Vec<(Ref, Object)>, &str)> = seeds
        .iter()
        .filter_map(|(_, d, pw)| Document::open_with(d.clone(), &Options { password: pw.clone(), ..Options::default() }).ok().map(|doc| (doc, pw.as_str())))
        .map(|(doc, pw)| {
            let objs = objects(&doc);
            (doc, objs, pw)
        })
        .filter(|d| !d.1.is_empty())
        .collect();
    t.check(&format!("{name}: {} of {} seeds open", docs.len(), seeds.len()), docs.len() == seeds.len());
    if docs.is_empty() {
        return;
    }
    let mut r = Rng::new(seed);
    let mut run = Run::new(name);
    // the change itself (decode, the update saved) timed apart, also when it saves nothing
    let mut save = Run::new("save");
    let mut saved = 0;
    for k in 0..rounds * fuzzkit::scale() {
        let (doc, objs, pw) = &docs[k % docs.len()];
        let mut file = None;
        save.call(k, &[], |_| {
            file = changed(&mut r, doc, objs);
            file.is_some()
        });
        let Some(file) = file else { continue };
        saved += 1;
        run.call(k, &file, |d| f(d.to_vec(), pw, k));
    }
    plat::write_stdout(format!("{name}: {} ({saved} changes saved; the changes: {})\n", run.line(), save.line()).as_bytes());
    t.check(&format!("{name}: every call within {} ms (the slowest {} ms, #{})", SLOW_US / 1000, run.worst_us / 1000, run.worst_at), run.worst_us < SLOW_US);
    t.check(&format!("{name}: every change saved within {} ms (the slowest {} ms, #{})", SLOW_US / 1000, save.worst_us / 1000, save.worst_at), save.worst_us < SLOW_US);
    let (ok, what) = fuzzkit::memory_since(before);
    t.check(&format!("{name}: {what}"), ok);
}

fn read_fuzz(t: &mut T) {
    run(t, "read_fuzz", 5000, 0x4EAD, &|d, pw, k| read_all(d, pw, k % 8 == 0));
}

fn render_fuzz(t: &mut T) {
    run(t, "render_fuzz", 600, 0x4E4D, &|d, pw, _| draw(d, pw));
}
