// mutate -- (U25c) fonttest --selftest's fixed-seed fuzzing of the font loader (text/ttf.rs, cff.rs,
// colr.rs, var.rs, the shaper), fontconf and fontdb's cache. No call may panic or take a second,
// and the process may not grow past fuzzkit::PEAK_MIB.
//
//   fonts      the fixtures (TrueType, CFF, CID, TTC, a Mac cmap, CBDT, the variable fonts, CFF2),
//              mutated in bytes, in place inside one table (the sizes stay right, so the change
//              reaches the table's parser) and in one record of the table directory (offset and
//              length set to boundary values or to another table's), each through Ft::walk (what
//              --fuzz does: metrics, names, every glyph, the cmap, drawing, a synthetic style),
//              every second one with complex text layout; the variable fonts also at instances
//              (vary, vary_named), the glyphs of each instance made walked too
//   fontconf   the fixtures' fontconfig files (conf.d sorted by name) mutated as text: parsed,
//              candidates of the generic families in several languages
//   cache      fontdb's cache of the fixtures written (to a file of this process), mutated in
//              bytes and in place (mostly with its checksum right again), read back, the fixture
//              folders scanned with it (the faces taken from its records), the faces listed and
//              looked up; a mutation that cannot be written is a failure, not a run
//
// Like the other checks of --selftest, a line is printed only when it fails, so the output stays
// the assembly fonttest's (tools/parity.py compares selftest.uis); with JFLIB_FUZZ_SCALE set (a
// longer local run) every line with its counts and times. JFLIB_FUZZ_SCALE=N runs N times the
// inputs; JFLIB_FUZZ_TRACE=1 names each input before it runs (apps/codectest/fuzzkit.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use text::fontconf::FontConf;
use text::fontdb::FontDb;

use crate::fuzzkit::{self, mutate, Rng, Run};

/// a call must end within this many microseconds
const QUICK_US: u64 = 1_000_000;

const FONTS: [&str; 13] = [
    "fixtures/mini.ttf", "fixtures/mini.otf", "fixtures/mini.ttc", "fixtures/cbdt.ttf", "fixtures/mac.ttf", "fixtures/cid.otf",
    "varfont/jfvar.ttf", "varfont/jfvar-phantom.ttf", "cff2/jfcff2.otf", "cff2/jfcff2.ttc", "cff2ref/ref-default.otf",
    "cff2ref/ref-cb.otf", "cff2ref/ref-w650.otf",
];
const TOKENS: [&[u8]; 8] = [b"OTTO", b"ttcf", b"true", b"\x00\x01\x00\x00", b"glyf", b"CFF ", b"\xff\xff", b"\x7f\xff\xff\xff"];

fn be32(d: &[u8], p: usize) -> usize {
    d.get(p..p + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// the table records of every face: (record offset, table offset, table length)
fn tables(d: &[u8]) -> Vec<(usize, usize, usize)> {
    let faces: Vec<usize> = if d.starts_with(b"ttcf") { (0..be32(d, 8).min(16)).map(|i| be32(d, 12 + 4 * i)).collect() } else { alloc::vec![0] };
    let mut v = Vec::new();
    for f in faces {
        let n = d.get(f + 4..f + 6).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize);
        for i in 0..n.min(64) {
            let r = f + 12 + 16 * i;
            if r + 16 <= d.len() {
                v.push((r, be32(d, r + 8), be32(d, r + 12)));
            }
        }
    }
    v
}

/// bytes changed in place inside one table, or one table record's offset or length changed
fn table_mutate(r: &mut Rng, d: &mut [u8], recs: &[(usize, usize, usize)]) {
    if recs.is_empty() {
        return;
    }
    let (rec, off, len) = recs[r.below(recs.len())];
    if r.chance(1, 4) {
        let field = rec + if r.chance(1, 2) { 8 } else { 12 };
        let other = recs[r.below(recs.len())].1 as u32;
        let v = *r.pick(&[0u32, 1, 3, (len as u32).wrapping_add(1), (len as u32).wrapping_sub(1), d.len() as u32, 0x7FFF_FFFF, 0xFFFF_FFFF, other]);
        if let Some(x) = d.get_mut(field..field + 4) {
            x.copy_from_slice(&v.to_be_bytes());
        }
        return;
    }
    let end = off.saturating_add(len).min(d.len());
    if off >= end {
        return;
    }
    for _ in 0..1 + r.below(4) {
        let i = off + r.below(end - off);
        d[i] = match r.below(5) {
            0 => r.next() as u8,
            1 => d[i] ^ (1 << r.below(8)),
            2 => 0,
            3 => 0xFF,
            _ => d[i].wrapping_add(1),
        };
    }
}

fn fontconf_call(text: &[u8]) -> bool {
    let Ok(s) = core::str::from_utf8(text) else { return false };
    let mut c = FontConf::new();
    // a folder that is not there: an <include> of the mutated text reads nothing
    let rules = c.parse(s, "apps/fonttest/tests/fixtures/fontconf/nowhere");
    for fam in ["sans-serif", "serif", "monospace", "emoji", "Helvetica & Co", "x"] {
        for lang in ["", "de", "ja-JP", "zh-Hant-TW", "ar"] {
            let _ = c.candidates(fam, lang);
        }
    }
    let _ = c.lang_families("ja");
    rules > 0
}

impl crate::Ft {
    /// a result line: printed when it fails (as st_check does), and with JFLIB_FUZZ_SCALE set
    /// also when it passes
    fn st_line(&mut self, ok: bool, msg: &str) {
        if !ok {
            self.st_fail += 1;
            crate::out("FAIL ");
            crate::out(msg);
        } else if plat::env("JFLIB_FUZZ_SCALE").is_some() {
            crate::out(msg);
        }
    }

    /// the fixed-seed fuzzing of fonts, fontconf and the cache (U25c)
    pub(crate) fn st_mutated(&mut self) {
        let _quiet = fuzzkit::quiet();
        let scale = fuzzkit::scale();
        const DIR: &str = "apps/fonttest/tests/";
        let seeds: Vec<Vec<u8>> = FONTS.iter().filter_map(|f| plat::read_file(&format!("{DIR}{f}"))).collect();
        self.st_line(seeds.len() == FONTS.len(), &format!("selftest: mutated fonts: {} of {} fixtures read\n", seeds.len(), FONTS.len()));
        // the variable fonts below are picked by their place in FONTS
        if seeds.len() != FONTS.len() {
            return;
        }
        fuzzkit::dump("font", &seeds);
        let mut r = Rng::new(0xF047);
        let mut run = Run::new("font");
        for k in 0..1200 * scale {
            let base = &seeds[k % seeds.len()];
            let mut d = base.clone();
            match r.below(3) {
                0 => mutate(&mut r, &mut d, &TOKENS, 4),
                _ => {
                    let recs = tables(&d);
                    table_mutate(&mut r, &mut d, &recs);
                }
            }
            let shape = k % 2 == 1;
            run.call(k, &d, |d| {
                self.walk(d, shape);
                true
            });
        }
        self.st_line(run.worst_us < QUICK_US, &format!("selftest: mutated fonts: {}\n", run.line()));
        // variable fonts at instances
        let var: Vec<&Vec<u8>> = FONTS.iter().zip(&seeds).filter(|(f, _)| f.contains("var") || f.contains("cff2")).map(|(_, s)| s).collect();
        let mut vrun = Run::new("font/vary");
        for k in 0..1000 * scale {
            let mut d = var[k % var.len()].clone();
            let recs = tables(&d);
            table_mutate(&mut r, &mut d, &recs);
            vrun.call(k, &d, |d| {
                let id = self.t.load_mem(d, 0);
                if id >= 0 {
                    let f = id as u32;
                    // the glyphs of the font and of every instance made from it
                    let mut ids = alloc::vec![id];
                    let v = self.t.vary(f, &[(*b"wght", 900.0), (*b"wdth", 50.0), (*b"slnt", -12.0), (*b"opsz", 1e9), (*b"TEST", f32::NAN)]);
                    ids.push(v);
                    for i in 0..3 {
                        ids.push(self.t.vary_named(f, i));
                    }
                    let mut ids: Vec<u32> = ids.into_iter().filter(|&i| i >= 0).map(|i| i as u32).collect();
                    ids.sort_unstable();
                    ids.dedup();
                    for &i in &ids {
                        for g in 0..16 {
                            self.t.glyph_box(i, g);
                            self.t.path.reset();
                            self.t.glyph_path(i, g);
                            self.t.adv(i, g);
                        }
                    }
                    // the instances go with the font
                    self.t.unload(f);
                }
                id >= 0
            });
        }
        self.st_line(vrun.worst_us < QUICK_US, &format!("selftest: mutated fonts at instances: {}\n", vrun.line()));
        // fontconf
        let conf_dir = "apps/fonttest/tests/fixtures/fontconf";
        let mut confs: Vec<Vec<u8>> = Vec::new();
        confs.extend(plat::read_file(&format!("{conf_dir}/fonts.conf")));
        // conf.d by name (read_dir gives the file system's order), so a seed index means the
        // same bytes everywhere
        if let Some(mut entries) = plat::fs::read_dir(&format!("{conf_dir}/conf.d")) {
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            for e in entries {
                confs.extend(plat::read_file(&format!("{conf_dir}/conf.d/{}", e.name)));
            }
        }
        self.st_line(!confs.is_empty(), &format!("selftest: mutated fontconf: {} seeds\n", confs.len()));
        if !confs.is_empty() {
            fuzzkit::dump("fontconf", &confs);
            let tokens: [&[u8]; 12] = [b"<", b">", b"</alias>", b"<alias><family>x</family><prefer><family>y</family></prefer></alias>", b"<match target=\"pattern\">", b"<test name=\"lang\"><string>ja</string></test>",
                b"<edit name=\"family\" mode=\"assign\">", b"<include>conf.d</include>", b"&amp;", b"&#x41;", b"<!DOCTYPE x [<!ENTITY e \"x\">]>", b"<familyset>"];
            let mut crun = Run::new("fontconf");
            for k in 0..4000 * scale {
                let mut d = confs[k % confs.len()].clone();
                mutate(&mut r, &mut d, &tokens, 3);
                crun.call(k, &d, fontconf_call);
            }
            self.st_line(crun.worst_us < QUICK_US, &format!("selftest: mutated fontconf: {}\n", crun.line()));
        }
        // fontdb's cache of the fixtures
        let mut db = FontDb::new();
        let tmp = plat::temp_dir().unwrap_or_default();
        // a path of this process: two runs at once must not read each other's files
        let path = format!("{tmp}/jfgui-fonttest-mutated-{}.cache", plat::process_id());
        let dirs = ["apps/fonttest/tests/fixtures", "apps/fonttest/tests/varfont"];
        let _ = db.scan_dirs(&dirs, text::fontdb::FDB_RESCAN);
        let saved = db.save_cache(&path) == 0;
        let cache = if saved { plat::read_file(&path).unwrap_or_default() } else { Vec::new() };
        self.st_line(saved && !cache.is_empty(), &format!("selftest: mutated fontdb cache: saved {saved}, {} bytes\n", cache.len()));
        // the control: the unchanged cache read back gives the faces a scan finds
        let mut back = FontDb::new();
        let faces = if saved && back.load_cache(&path) == 0 { back.scan_dirs(&dirs, 0) } else { 0 };
        self.st_line(faces > 0 && faces == db.face_count(), &format!("selftest: mutated fontdb cache: the unchanged cache gives {faces} faces (the scan {})\n", db.face_count()));
        if !cache.is_empty() {
            fuzzkit::dump("fontdb_cache", core::slice::from_ref(&cache));
            let mut drun = Run::new("fontdb_cache");
            let mut unwritten = 0;
            for k in 0..3000 * scale {
                let mut d = cache.clone();
                if r.chance(1, 2) {
                    mutate(&mut r, &mut d, &[&[0xFF; 4], &[0; 4]], 3);
                } else {
                    for _ in 0..1 + r.below(3) {
                        let i = r.below(d.len());
                        d[i] = r.next() as u8;
                    }
                }
                // mostly with the checksum (FNV-64 of what follows the 28-byte header) made
                // right again, so the change reaches the records behind it
                if d.len() >= 28 && r.chance(3, 4) {
                    let h = text::fontdb::fnv64(&d[28..]);
                    d[20..28].copy_from_slice(&h.to_le_bytes());
                }
                // what could not be written is not read (the file holds something else)
                if !plat::write_file(&path, &d) {
                    unwritten += 1;
                    continue;
                }
                drun.call(k, &d, |_| {
                    let mut db = FontDb::new();
                    let ok = db.load_cache(&path) == 0;
                    // load_cache only holds the records: a scan without FDB_RESCAN takes the
                    // faces of the files it finds from them (the list and the lookups below)
                    if ok {
                        let _ = db.scan_dirs(&dirs, 0);
                    }
                    for i in 0..db.face_count().min(64) {
                        let _ = db.face(i);
                    }
                    let _ = db.find("jfgui Mini", 400, false);
                    let _ = db.find("x", 700, true);
                    ok
                });
            }
            self.st_line(drun.worst_us < QUICK_US && unwritten == 0, &format!("selftest: mutated fontdb cache: {}, {unwritten} not written\n", drun.line()));
        }
        plat::delete(&path);
        self.st_bidi_kern(&seeds[0]);
        self.st_shape_carets(&seeds[0]);
        let (ok, what) = fuzzkit::memory();
        self.st_line(ok, &format!("selftest: mutated: {what}\n"));
    }

    /// (U25c, found by fuzzing) a line with right-to-left text in a font whose kerning sends the
    /// pen past the end of i32 (mini.ttf at 16 units per em, every kerning pair -32768, drawn at
    /// 300 px): the caret arithmetic of bidi.rs overflowed (a panic where overflow checks are on,
    /// as in a debug build); the pen now saturates as in shaped runs. Then every pair +32767:
    /// the saturated pen rounded to pixels in i32 (width, width_n, draw, caret_x and
    /// selection_spans) overflowed too (review); text rounds in i64 now (px_up, px_round)
    fn st_bidi_kern(&mut self, mini: &[u8]) {
        let mut d = mini.to_vec();
        let recs = tables(&d);
        let find = |d: &[u8], tag: &[u8; 4]| recs.iter().find(|r| d.get(r.0..r.0 + 4) == Some(&tag[..])).map(|r| r.1);
        let (Some(head), Some(kern)) = (find(&d, b"head"), find(&d, b"kern")) else {
            self.st_line(false, "selftest: bidi kerning: mini.ttf has no head or kern table\n");
            return;
        };
        d[head + 18..head + 20].copy_from_slice(&16u16.to_be_bytes());
        let pairs = u16::from_be_bytes([d[kern + 10], d[kern + 11]]) as usize;
        let mut line = String::new();
        for _ in 0..40 {
            line.push_str("AVO");
        }
        line.push_str(" \u{5D0}\u{5D1} 12 \u{5D2}");
        let n = line.len();
        let mut sf = gfx::Surface::new(200, 100, gfx::FMT_PARGB);
        let mut dc = gfx::Dc::new(200, 100);
        // every pair -32768 (the pen past i32::MIN) and +32767 (past i32::MAX: the widths, the
        // carets and the selection's spans rounded the saturated pen up in i32, review of U25c)
        let mut loaded = 0;
        let mut widths = Vec::new();
        for k in [0x8000u16, 0x7FFF] {
            for i in 0..pairs {
                let v = kern + 18 + 6 * i + 4;
                d[v..v + 2].copy_from_slice(&k.to_be_bytes());
            }
            let id = self.t.load_mem(&d, 0);
            if id < 0 {
                continue;
            }
            loaded += 1;
            dc.begin(&sf);
            self.t.set_font(id as u32, 300 * 256);
            let w = self.t.draw(&mut dc, &mut sf, 4, 90, line.as_bytes());
            dc.end();
            let ltr = &line[..120];
            widths.push((w, self.t.width(&line), self.t.width(ltr), self.t.width_n(line.as_bytes(), n), self.t.caret_x(line.as_bytes(), n), self.t.caret_x(ltr.as_bytes(), 120)));
            let _ = self.t.selection_spans(line.as_bytes(), 0, n);
            let _ = self.t.selection_spans(line.as_bytes(), 3, n - 2);
            self.t.set_font(text::FONT_REG, 14 * 256);
            self.t.unload(id as u32);
        }
        self.st_line(loaded == 2, &format!("selftest: bidi kerning past both ends of i32: drawn, measured and selected without a panic {widths:?}\n"));
    }

    /// (review) carets and line metrics at the ends of i32 (mini.ttf with unitsPerEm 16):
    /// - a shaped line at 4M px, where every advance saturates: the kerned A and V put the pen at
    ///   i32::MIN, the cluster of an emoji and its skin tone (both keep their advances, unlike a
    ///   combining mark's) carries it to i32::MAX; the caret inside the cluster computed
    ///   end - begin in i32 (shaping.rs) and wrapped to i32::MAX
    /// - ascent, descent (hhea 16, -16) and line_h (16 + 16 + 0) at the sizes where units_fx is
    ///   2^31 - 128, the largest f32 below 2^31: + 255 and + 128 in i32 passed i32::MAX (lib.rs)
    fn st_shape_carets(&mut self, mini: &[u8]) {
        let mut d = mini.to_vec();
        let recs = tables(&d);
        let find = |d: &[u8], tag: &[u8; 4]| recs.iter().find(|r| d.get(r.0..r.0 + 4) == Some(&tag[..])).map(|r| r.1);
        let (Some(head), Some(hhea), Some(kern)) = (find(&d, b"head"), find(&d, b"hhea"), find(&d, b"kern")) else {
            self.st_line(false, "selftest: carets at the ends of i32: mini.ttf has no head, hhea or kern table\n");
            return;
        };
        d[head + 18..head + 20].copy_from_slice(&16u16.to_be_bytes());
        d[hhea + 4..hhea + 6].copy_from_slice(&16i16.to_be_bytes());
        d[hhea + 6..hhea + 8].copy_from_slice(&(-16i16).to_be_bytes());
        d[hhea + 8..hhea + 10].copy_from_slice(&0i16.to_be_bytes());
        let pairs = u16::from_be_bytes([d[kern + 10], d[kern + 11]]) as usize;
        for i in 0..pairs {
            let v = kern + 18 + 6 * i + 4;
            d[v..v + 2].copy_from_slice(&0x8000u16.to_be_bytes());
        }
        let id = self.t.load_mem(&d, 0);
        if id < 0 {
            self.st_line(false, "selftest: carets at the ends of i32: the changed mini.ttf does not load\n");
            return;
        }
        let f = id as u32;
        // 16 units at 2^31 - 128 (24.8) over 16 units per em: units_fx 2^31 - 128 (exact in f32)
        self.t.set_font(f, 0x7FFF_FF80);
        let (asc, desc) = (self.t.ascent(), self.t.descent());
        self.t.set_font(f, 0x3FFF_FFC0);
        let lh = self.t.line_h();
        self.t.set_font(f, 1 << 30);
        let was = self.t.set_shaping(true);
        let line = "AV\u{1F44D}\u{1F3FB}";
        let carets: Vec<i32> = [2, 6, line.len()].iter().map(|&i| self.t.caret_x(line.as_bytes(), i)).collect();
        self.t.set_shaping(was);
        self.t.set_font(text::FONT_REG, 14 * 256);
        self.t.unload(f);
        let want = 1 << 23; // 2^31 - 128 over 256, rounded up and to the nearest
        self.st_line(asc == want && desc == want && lh == want, &format!("selftest: metrics at units_fx 2^31 - 128: ascent {asc}, descent {desc}, line height {lh} (want {want})\n"));
        // the caret inside the cluster lies between its ends
        let inside = carets[0].min(carets[2]) < carets[1] && carets[1] < carets[0].max(carets[2]);
        self.st_line(inside, &format!("selftest: shaped carets of a cluster from i32::MIN to i32::MAX: {carets:?}\n"));
    }
}
