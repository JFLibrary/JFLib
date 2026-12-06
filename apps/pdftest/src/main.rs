// pdftest -- self-checks of lib/pdf: the vector PDF writer, whose every file is read back by
// reader.rs, a small PDF reader of its own that shares no code with the writer (header, xref
// offsets, objects complete, references resolved, stream lengths, FlateDecode, shadings,
// functions, soft masks, patterns), and its pages, fonts, images, gradients, hatches, links and
// outlines are checked against what was drawn; and the reader pdf::read (rcheck.rs: the read_*
// groups) with its renderer (rdraw.rs: the render_* groups), and forms made, filled in and
// flattened (rform.rs: form), files encrypted and written again in full (rcrypt.rs: crypt),
// documents signed and their signatures checked (rsign.rs: sign); and (U25d, rfuzz.rs: read_fuzz,
// render_fuzz) the reader and the renderer fuzzed with a fixed seed through incremental updates.
// Console program; exit code 1 when a check fails.
//
//   python build_rs.py app pdftest
//   build/win/pdftest.exe [--only NAME]      the checks (build_rs.py test runs them through
//                                            tests/checks.uis; --script is ignored)
//   build/win/pdftest.exe --sample FILE      the sample document with every feature -> FILE
//   build/win/pdftest.exe --read FILE [--password PW]
//                                            what pdf::read finds in FILE, as JSON
//                                            (tools/pdf_read_check.py)
//   build/win/pdftest.exe --render FILE --out PREFIX [--page N] [--dpi D] [--password PW]
//                                            pages drawn as PREFIX-<page>.ppm
//                                            (tools/pdf_render_check.py)
//   build/win/pdftest.exe --form FILE       the writer's form with every kind of field
//   build/win/pdftest.exe --fill FILE --out OUT --values VALUES [--password PW]
//                                            fields of FILE filled in or flattened as VALUES
//                                            says (rform.rs), saved as an incremental update
//                                            (tools/pdf_form_check.py)
//   build/win/pdftest.exe --encrypt OUT --what sample|form --cipher aes256|aes128 --user U --owner O
//                                            [--permissions HEX] [--meta clear]
//                                            the sample or the writer's form, encrypted
//   build/win/pdftest.exe --rewrite IN --out OUT [--password PW] [--security keep|none|aes256|aes128]
//                                            [--user U --owner O ...] [--break-signatures]
//                                            IN written again in full (rcrypt.rs;
//                                            tools/pdf_sign_check.py); another mode or
//                                            cipher is an error
//   build/win/pdftest.exe --sign IN --out OUT --p12 FILE --p12-password PW [--password PW]
//                                            [--field F] [--format pades|pkcs7] [--certify N]
//                                            [--reason R] [--visible] [--tsa-p12 FILE]
//   build/win/pdftest.exe --verify IN [--password PW] [--anchor CERT.der ...]
//   build/win/pdftest.exe --p12-make OUT --password PW
//   build/win/pdftest.exe --ts-reply REQ --out RESP --tsa-p12 FILE --p12-password PW
//                                            signing and checking (rsign.rs;
//                                            tools/pdf_sign_check.py)
//   build/win/pdftest.exe --cidmap NAME      a predefined CMap of lib/cidmap, a line
//                                            "length code cid" per code (the code in hex), or
//                                            the table Adobe-<Ordering>-UCS2, a line "cid text"
//                                            per CID with text (its code points in hex, joined
//                                            by +) (tools/cidmap_gen.py --check)
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

use alloc::format;
use alloc::string::String;

mod checks;
mod rcheck;
mod rcrypt;
mod rsign;
mod rdraw;
mod rdump;
mod rform;
mod rfuzz;
mod rrender;
mod reader;
mod sample;

/// the result collector of a check group
pub struct T {
    pub group: &'static str,
    pub ok: u32,
    pub failed: u32,
}

impl T {
    pub fn check(&mut self, name: &str, cond: bool) {
        if cond {
            self.ok += 1;
        } else {
            self.failed += 1;
            plat::write_stdout(format!("FAIL {}: {}\n", self.group, name).as_bytes());
        }
    }
    pub fn eq<A: PartialEq + core::fmt::Debug>(&mut self, name: &str, got: A, want: A) {
        if got == want {
            self.ok += 1;
        } else {
            self.failed += 1;
            plat::write_stdout(format!("FAIL {}: {}: got {:?}, want {:?}\n", self.group, name, got, want).as_bytes());
        }
    }
    /// a reader error is a failed check with its text
    pub fn ok<V>(&mut self, name: &str, r: Result<V, String>) -> Option<V> {
        match r {
            Ok(v) => {
                self.ok += 1;
                Some(v)
            }
            Err(e) => {
                self.failed += 1;
                plat::write_stdout(format!("FAIL {}: {}: {}\n", self.group, name, e).as_bytes());
                None
            }
        }
    }
}

/// --cidmap NAME: every code of a predefined CMap, or every CID of a CID -> Unicode table
fn cidmap_dump(name: &str) -> i32 {
    use core::fmt::Write;
    let mut out = String::new();
    if let Some(ord) = name.strip_prefix("Adobe-").and_then(|n| n.strip_suffix("-UCS2")) {
        let Some(c) = cidmap::Collection::from_ordering(ord.as_bytes()) else { return 2 };
        let t = cidmap::to_unicode(c);
        for cid in 0..t.len() as u32 {
            if let Some(s) = t.get(cid) {
                let hex: alloc::vec::Vec<String> = s.chars().map(|ch| format!("{:X}", ch as u32)).collect();
                let _ = writeln!(out, "{cid} {}", hex.join("+"));
            }
        }
    } else {
        let Some(m) = cidmap::predefined(name.as_bytes()) else { return 2 };
        for r in m.ranges() {
            for code in r.lo..=r.hi {
                let _ = writeln!(out, "{} {:x} {}", r.len, code, m.cid(code, r.len).unwrap_or(u32::MAX));
            }
        }
    }
    plat::write_stdout(out.as_bytes());
    0
}

fn run() -> i32 {
    if let Some(path) = plat::arg_value("--render") {
        let out = plat::arg_value("--out").unwrap_or_else(|| String::from("page"));
        return rrender::render(&path, &out, plat::arg_value("--password"));
    }
    if let Some(path) = plat::arg_value("--read") {
        return rdump::dump(&path, plat::arg_value("--password"));
    }
    if let Some(name) = plat::arg_value("--cidmap") {
        return cidmap_dump(&name);
    }
    if let Some(path) = plat::arg_value("--fill") {
        return rform::fill_cli(&path);
    }
    if let Some(path) = plat::arg_value("--form") {
        return rform::form_cli(&path);
    }
    if let Some(path) = plat::arg_value("--encrypt") {
        return rcrypt::encrypt_cli(&path);
    }
    if let Some(path) = plat::arg_value("--rewrite") {
        return rcrypt::rewrite_cli(&path);
    }
    if let Some(path) = plat::arg_value("--sign") {
        return rsign::sign_cli(&path);
    }
    if let Some(path) = plat::arg_value("--verify") {
        return rsign::verify_cli(&path);
    }
    if let Some(path) = plat::arg_value("--p12-make") {
        return rsign::p12_make_cli(&path);
    }
    if let Some(path) = plat::arg_value("--ts-reply") {
        return rsign::ts_reply_cli(&path);
    }
    if let Some(path) = plat::arg_value("--sample") {
        let bytes = match sample::build() {
            Ok(b) => b,
            Err(e) => {
                plat::write_stdout(format!("pdftest: the sample failed: {e:?}\n").as_bytes());
                return 1;
            }
        };
        if !plat::write_file(&path, &bytes) {
            plat::write_stdout(format!("pdftest: cannot write {path}\n").as_bytes());
            return 1;
        }
        plat::write_stdout(format!("pdftest: {} bytes -> {path}\n", bytes.len()).as_bytes());
        return 0;
    }
    let only = plat::arg_value("--only").map(String::from);
    let mut failed = 0;
    let mut total = 0;
    for (group, f) in checks::GROUPS.iter().chain(rcheck::GROUPS).chain(rdraw::GROUPS).chain(rform::GROUPS).chain(rcrypt::GROUPS).chain(rsign::GROUPS).chain(rfuzz::GROUPS) {
        if only.as_ref().is_some_and(|o| !group.starts_with(o.as_str())) {
            continue;
        }
        let mut t = T { group, ok: 0, failed: 0 };
        f(&mut t);
        plat::write_stdout(format!("{group}: {} of {} passed\n", t.ok, t.ok + t.failed).as_bytes());
        failed += t.failed;
        total += t.ok + t.failed;
    }
    plat::write_stdout(format!("pdftest: {} of {} checks passed\n", total - failed, total).as_bytes());
    if failed == 0 && total > 0 { 0 } else { 1 }
}

rt::main!(run());
