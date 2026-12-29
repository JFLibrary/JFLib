// inifuzz -- coretest --only ini (U25): fixed-seed mutation fuzzing of base::ini and base::settings,
// the readers of every app's settings file. Seeds are settings texts (BOM, CRLF, comments,
// malformed lines, sections twice, keys in other cases, a line at LINE_MAX, numbers of every
// form) mutated in bytes. For each input: no panic, and what ini.rs promises holds:
//   - the text written reads back as the same entries (sections, keys, every occurrence's own
//     value) and the same other lines byte for byte (Ini::items, not UTF-8 included), and
//     writing it again gives the same bytes
//   - after set(sec, key, v) returned true, get gives v as it is stored (CR, LF, NUL as blanks,
//     trimmed), and so does the text written and read again
//   - Settings over the file gives every key a value within its schema (range, length, choice)
// JFLIB_FUZZ_SCALE=N runs N times the inputs (apps/codectest/fuzzkit.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use base::ini::{Ini, Item};
use base::settings::{Key, Schema, Settings, Val};

#[path = "../../codectest/fuzzkit.rs"]
#[allow(dead_code)]
mod fuzzkit;
use fuzzkit::{mutate, Rng, Run};

use crate::T;

const QUICK_US: u64 = 1_000_000;

const K_BOOL: Key<bool> = Key::bool("view.dark", false);
const K_INT: Key<i64> = Key::int("view.zoom", 100, 10, 800).step(10);
const K_NUM: Key<f64> = Key::num("print.margin", 2.5, 0.0, 10.0, 2);
const K_TEXT: Key<String> = Key::text("user.name", "Ada", 16);
const K_CHOICE: Key<usize> = Key::choice("view.mode", 1, &[("list", "Liste"), ("grid", "Raster"), ("tree", "Baum")]);
const K_COLOR: Key<u32> = Key::color("view.accent", 0x3366CC);
const K_TOP: Key<i64> = Key::int("count", 0, -5, 5);
fn migrate(from: u32, ini: &mut Ini) {
    if from < 2 {
        base::settings::rename(ini, "view.zoomlevel", "view.zoom");
        base::settings::rename(ini, "old", "count");
    }
}
static SCHEMA: Schema = Schema::new(3, &[K_BOOL.d, K_INT.d, K_NUM.d, K_TEXT.d, K_CHOICE.d, K_COLOR.d, K_TOP.d]).sections(&[("view", "Ansicht"), ("print", "Druck")]).migrate(migrate);

fn seeds() -> Vec<Vec<u8>> {
    let mut long = String::from("[lang]\nk=");
    long.push_str(&"x".repeat(0x10000 - 2));
    long.push_str("\nnach=1\n");
    alloc::vec![
        b"version=2\n; Kommentar\n# auch\n[view]\ndark=true\nzoom=120\nzoomlevel=130\nmode=grid\naccent=#FF8800\n\n[print]\nmargin=3.25\n[user]\nname=  Ada Lovelace  \n".to_vec(),
        b"\xef\xbb\xbfcount=9\r\n[View]\r\nDARK=yes\r\nZoom=0x1F\r\naccent=red\r\n[ unbalanced\r\n=nokey\r\nkey\r\n[view] ; again\r\ndark=off\r\n".to_vec(),
        b"version=99\nold=-9\n[view]\nzoom=-99999999999999999999\nmode=\nmargin=1e308\n[print]\nmargin=-0.0\nmargin=nan\n\0nul=1\n".to_vec(),
        b"a=1\r\r\r\nb = 2 = 3 \n[s]]\n[]\n[ s ]\nc=\xff\xfe\n".to_vec(),
        long.into_bytes(),
    ]
}

// every entry, in order, each occurrence of a key with its own value: (section, key, value
// bytes); entries whose name or value is not UTF-8 are left out here (section() skips them) and
// are covered by items()
fn entries(i: &Ini) -> Vec<(String, String, Vec<u8>)> {
    let mut v = Vec::new();
    let mut secs: Vec<String> = alloc::vec![String::new()];
    secs.extend(i.sections().iter().map(|s| String::from(*s)));
    for s in &secs {
        for (k, value) in i.section(s) {
            v.push((s.clone(), String::from(k), value.as_bytes().to_vec()));
        }
    }
    v
}

// every item without its line number: headers, entries and the lines that are neither, the
// last with their bytes as read (also those that are not UTF-8, which entries() leaves out)
fn items(i: &Ini) -> Vec<(u8, Vec<u8>, Vec<u8>, Vec<u8>)> {
    i.items()
        .into_iter()
        .map(|it| match it {
            Item::Section { name, .. } => (b'S', name.as_bytes().to_vec(), Vec::new(), Vec::new()),
            Item::Key { sec, key, value, .. } => (b'K', sec.as_bytes().to_vec(), key.as_bytes().to_vec(), value.as_bytes().to_vec()),
            Item::Bad { text, .. } => (b'B', text.to_vec(), Vec::new(), Vec::new()),
        })
        .collect()
}

fn in_schema(s: &Settings) -> bool {
    let int = s.get(&K_INT);
    let top = s.get(&K_TOP);
    let num = s.get(&K_NUM);
    (10..=800).contains(&int) && (-5..=5).contains(&top) && (0.0..=10.0).contains(&num) && s.text(&K_TEXT).len() <= 16 && s.get(&K_CHOICE) < 3 && s.get(&K_COLOR) <= 0xFF_FFFF
}

// one input: Ok, or what did not hold
fn call(r: &mut Rng, d: &[u8]) -> Result<(), String> {
    let i = Ini::parse(d);
    let e = entries(&i);
    let all = items(&i);
    for (s, k, _) in e.iter().take(32) {
        let _ = i.get_int(s, k, 7);
        let _ = i.get_f64(s, k, 0.5);
    }
    let text = i.to_bytes();
    let back = Ini::parse(&text);
    if entries(&back) != e {
        return Err(String::from("the text written reads back other entries"));
    }
    // the lines that are not UTF-8 or not entries, as the input had them
    if items(&back) != all {
        return Err(String::from("the text written reads back other items (headers, entries or other lines)"));
    }
    // byte for byte (values that are not UTF-8 too): writing what was read back changes nothing
    if back.to_bytes() != text {
        return Err(String::from("the text written, read and written again differs"));
    }
    // set a key of the file or a new one, then get, then reload
    let mut j = Ini::parse(d);
    let (sec, key) = match e.get(r.below(e.len() + 2)) {
        Some((s, k, _)) => (s.clone(), k.clone()),
        None => (String::from(*r.pick(&["", "view", "Neu Teil"])), String::from(*r.pick(&["k", "Zoom", "a b"]))),
    };
    let value = *r.pick(&["wert", "  mit blanks  ", "a\r\nb\0c", "", "x=y;#z", "\u{20AC}"]);
    if j.set(&sec, &key, value) {
        let want: Vec<u8> = value.bytes().map(|c| if c == b'\r' || c == b'\n' || c == 0 { b' ' } else { c }).collect();
        let want = String::from_utf8_lossy(&want).trim_matches(|c| c == ' ' || c == '\t').as_bytes().to_vec();
        let got = j.get_bytes(&sec, &key).map(<[u8]>::to_vec);
        if got.as_deref() != Some(&want[..]) {
            return Err(format!("set [{sec}] {key} = {value:?}: get gives {got:?}"));
        }
        let again = Ini::parse(&j.to_bytes());
        if again.get_bytes(&sec, &key).map(<[u8]>::to_vec) != got {
            return Err(format!("set [{sec}] {key}: the text written reads back another value"));
        }
    }
    let _ = j.remove(&sec, &key);
    let _ = j.set_int("", "zahl", i64::MIN);
    let _ = j.set_f64("view", "f", f64::MIN_POSITIVE);
    let _ = j.to_bytes();
    // the settings over it
    let mut s = Settings::from_ini(Ini::parse(d), &SCHEMA);
    if !in_schema(&s) {
        return Err(String::from("a setting outside its schema"));
    }
    let _ = s.file_version();
    let _ = s.set(&K_TEXT, String::from("x\ny\0z und mehr als sechzehn"));
    let _ = s.set(&K_INT, 1000);
    let _ = s.set_at(4, Val::Choice(7));
    let _ = s.reset(&K_BOOL);
    for k in 0..7 {
        let _ = s.at(k);
        let _ = s.default_at(k);
    }
    if !in_schema(&s) {
        return Err(String::from("a setting outside its schema after set"));
    }
    if let Ok(t) = core::str::from_utf8(d) {
        for k in [K_BOOL.d, K_INT.d, K_NUM.d, K_TEXT.d, K_CHOICE.d, K_COLOR.d] {
            if let Some(v) = k.parse(t.lines().next().unwrap_or("")) {
                let _ = k.format(&k.fit(v));
            }
        }
    }
    Ok(())
}

pub fn run(t: &mut T) {
    let _quiet = fuzzkit::quiet();
    let before = fuzzkit::peak_mib();
    let n = 6000 * fuzzkit::scale();
    let seeds = seeds();
    fuzzkit::dump("ini", &seeds);
    let tokens: [&[u8]; 12] = [b"[", b"]", b"=", b"\n", b"\r\n", b"\r", b";", b"#", b"\0", b"\xef\xbb\xbf", b"version=", b" "];
    let mut r = Rng::new(0x1A1);
    let mut run = Run::new("ini");
    let mut bad: Vec<String> = Vec::new();
    for k in 0..n {
        let mut d = seeds[k % seeds.len()].clone();
        mutate(&mut r, &mut d, &tokens, 4);
        let mut rr = Rng::new(k as u64);
        run.call(k, &d, |d| match call(&mut rr, d) {
            Ok(()) => true,
            Err(e) => {
                if bad.len() < 5 {
                    bad.push(format!("#{k}: {e}"));
                }
                false
            }
        });
    }
    // two BOMs, and a key set that begins with one, on the first line (found by tools/cov_fuzz.py)
    let mut set = Ini::new();
    let named = set.set("", "\u{FEFF}k", "v");
    for (what, i) in [("a file with two BOMs", Ini::parse(b"\xef\xbb\xbf\xef\xbb\xbfk=v\n")), ("a key that begins with a BOM", set)] {
        let back = Ini::parse(&i.to_bytes());
        t.check(&format!("{what}: reads back the same"), named && back.get("", "\u{FEFF}k") == Some("v") && back.to_bytes() == i.to_bytes());
    }
    let fails = run.runs - run.took;
    plat::write_stdout(format!("ini: {}\n", run.line()).as_bytes());
    for b in &bad {
        plat::write_stdout(format!("ini: {b}\n").as_bytes());
    }
    t.check(&format!("{fails} inputs broke a promise of ini.rs or settings.rs"), fails == 0);
    t.check(&format!("every call in time (the slowest {} ms)", run.worst_us / 1000), run.worst_us < QUICK_US);
    let (ok, what) = fuzzkit::memory_since(before);
    t.check(&what, ok);
}
