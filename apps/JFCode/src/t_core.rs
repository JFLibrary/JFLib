// t_core -- the self-checks without a window (JFCode --check, tests/check.uis): paths and the fuzzy match, the
// grammars (Rattle with AnTT in its contracts, UIS, YAML ..), what the app finds in UIS and JSON files, folds and
// outlines, the errors in a build's output, tasks and configurations, the frames of the protocols, git's status, files
// with every kind of line end and encoding, a debug session of JFScript from the first breakpoint to its end

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::*;

use crate::debug::{self, Bp, Bps, Config, Debug, News, St, Step};
use crate::docs::Doc;
use crate::lang::{self, uis, Lang, LANGS};
use crate::proc::Lines;
use crate::rpc::{self, n, obj, s, Frames};
use crate::tasks::{self, Group, Matcher, Task};
use crate::{git, lsp, util};

#[derive(Default)]
struct T {
    group: &'static str,
    ok: u32,
    bad: u32,
}

impl T {
    fn is(&mut self, ok: bool, what: &str) {
        if ok {
            self.ok += 1;
        } else {
            self.bad += 1;
            plat::write_stdout(format!("FAIL {}: {}\n", self.group, what).as_bytes());
        }
    }

    fn eq<A: PartialEq<B> + core::fmt::Debug, B: core::fmt::Debug>(&mut self, a: A, b: B, what: &str) {
        let ok = a == b;
        self.is(ok, &format!("{what}: {a:?}, erwartet {b:?}"));
    }
}

pub fn run() -> i32 {
    let mut t = T::default();
    for (name, f) in [
        ("util", util_ as fn(&mut T)),
        ("grammar", grammar),
        ("uis", uis_),
        ("lang", lang_),
        ("tasks", tasks_),
        ("proto", proto),
        ("git", git_),
        ("search", search_),
        ("files", files),
        ("debug", debug_),
        ("fuzz", fuzz),
    ] {
        t.group = name;
        let (ok, bad) = (t.ok, t.bad);
        f(&mut t);
        plat::write_stdout(format!("{:<8} {:>5} checks, {} failed\n", name, t.ok - ok + t.bad - bad, t.bad - bad).as_bytes());
    }
    plat::write_stdout(format!("JFCode: {} von {} Prüfungen bestanden\n", t.ok, t.ok + t.bad).as_bytes());
    (t.bad > 0) as i32
}

fn util_(t: &mut T) {
    t.eq(util::clean("/a/./b/../c//d"), "/a/c/d", "clean");
    t.eq(util::clean("../x/../y"), "../y", "clean relativ");
    t.eq(util::norm("C:\\a\\b\\"), "C:/a/b", "norm");
    t.eq((util::norm("c:\\"), util::absolute("c:\\a\\.\\b")), (String::from("C:/"), String::from("C:/a/b")), "ein Laufwerk hat eine Schreibung");
    t.eq(util::path_of_uri("file:///c%3A/w/a%20b.rs"), "C:/w/a b.rs", "auch in einer Adresse");
    t.eq(util::parent("/a"), "/", "parent");
    t.eq(util::ext("/x/A.RS"), "rs", "ext");
    t.eq(util::ext("/x/.gitignore"), "", "ext ohne");
    t.eq(util::rel("/a/b", "/a/bc/d"), "/a/bc/d", "rel: nur ganze Ordner");
    t.eq(util::rel("/a/b", "/a/b/c/d"), "c/d", "rel");
    t.is(util::below("/a/b", "/a/b") && !util::below("/a/b", "/a/bc"), "below");
    t.eq(util::word_at("let größe = 1", 6), (4, 11), "word_at");
    let best = |q: &str, l: &[&str]| -> String {
        let mut v: Vec<(i32, &str)> = l.iter().filter_map(|x| util::fuzzy(q, x).map(|s| (-s, *x))).collect();
        v.sort_unstable();
        v.first().map_or(String::new(), |x| String::from(x.1))
    };
    t.eq(best("app", &["src/map_page.rs", "src/app.rs", "apps/x/lib.rs"]), "src/app.rs", "fuzzy: der Dateiname zuerst");
    t.eq(best("sbar", &["src/bar.rs", "src/status_bar.rs"]), "src/status_bar.rs", "fuzzy: Wortanfänge");
    t.is(util::fuzzy("xyz", "abc").is_none(), "fuzzy: kein Treffer");
    t.eq(util::byte_of_utf16("a😀b", 3), 5, "UTF-16 -> Byte");
    t.eq(util::utf16_of_byte("a😀b", 5), 3, "Byte -> UTF-16");
    t.eq(util::path_of_uri(&util::uri("/tmp/ä b/c#.rs")), "/tmp/ä b/c#.rs", "uri hin und zurück");
    t.eq(util::strip_ansi("\u{1b}[1;31merror\u{1b}[0m: x"), "error: x", "strip_ansi");
}

// (kind of the token that holds the first place of `what`)
fn kind(l: &Lang, text: &str, what: &str) -> u8 {
    let at = text.find(what).unwrap_or(usize::MAX);
    let line = text[..at.min(text.len())].matches('\n').count();
    let start = text[..at.min(text.len())].rfind('\n').map_or(0, |i| i + 1);
    let toks = (l.hl)().tokens(text);
    toks.get(line).and_then(|v| v.iter().find(|k| start + k.start <= at && at < start + k.end)).map_or(SY_TEXT, |k| k.kind)
}

fn grammar(t: &mut T) {
    let rt = Lang::by_id("rattle");
    let src = "#[total]\npub fn max(x: u8, y: u8) -> u8\n    ensures { result ≡ specs.larger x y }\n{\n    if x < y { y } else { x } // ensures\n}\nghost { from native.List use length };\nlet c = 'x'; let a: &'static str = r#\"let\"#;\n    prove! { a < 256 };\n";
    for (w, k, what) in [
        ("#[total]", SY_META, "Attribut"),
        ("pub fn", SY_KEYWORD, "pub"),
        ("max", SY_FUNC, "Funktion"),
        ("u8", SY_TYPE, "Typ"),
        ("ensures {", SY_KEYWORD, "ensures"),
        ("result", SY_CONST, "result in AnTT"),
        ("if x", SY_KEYWORD, "nach dem Vertrag wieder Rattle"),
        ("// ensures", SY_COMMENT, "Kommentar"),
        ("from native", SY_KEYWORD, "from nur in AnTT"),
        ("List", SY_TYPE, "Name in AnTT"),
        ("let c", SY_KEYWORD, "let"),
        ("'x'", SY_STRING, "Zeichen"),
        ("'static", SY_META, "Lebensdauer"),
        ("r#\"let", SY_STRING, "roher Text"),
        ("256", SY_NUMBER, "Zahl im Beweis"),
    ] {
        t.eq(kind(rt, src, w), k, what);
    }
    // a contract over several lines
    let src = "fn f()\n    requires {\n        a ≤ b -- wie AnTT\n    }\n{ let x = 1; }\n";
    t.eq(kind(rt, src, "-- wie"), SY_COMMENT, "AnTT-Kommentar im Vertrag");
    t.eq(kind(rt, src, "let"), SY_KEYWORD, "nach dem mehrzeiligen Vertrag");
    let an = Lang::by_id("antt");
    let src = "-- Text\n{- a {- b -} c -}\npub larger : ℕ → ℕ\nlarger x = λ y ↦ ?offen\n";
    for (w, k, what) in [("-- Text", SY_COMMENT, "Kommentar"), ("c -}", SY_COMMENT, "verschachtelt"), ("pub", SY_KEYWORD, "pub"), ("ℕ", SY_TYPE, "ℕ"), ("λ", SY_KEYWORD, "λ"), ("?offen", SY_LINK, "Lücke")] {
        t.eq(kind(an, src, w), k, what);
    }
    let ui = Lang::by_id("uis");
    let src = "#!args --x\n# Text\nclick button:\"OK\" ctrl\nexpect #120 exists\nonly windows: key f5\n";
    for (w, k, what) in [
        ("#!args", SY_META, "#!"),
        ("# Text", SY_COMMENT, "Kommentar"),
        ("click", SY_KEYWORD, "Befehl"),
        ("button", SY_TYPE, "Art"),
        ("\"OK\"", SY_STRING, "Name"),
        ("ctrl", SY_CONST, "Taste"),
        ("#120", SY_CONST, "Id"),
        ("exists", SY_META, "Zustand"),
        ("key", SY_KEYWORD, "nach only"),
    ] {
        t.eq(kind(ui, src, w), k, what);
    }
    t.eq(kind(Lang::by_id("yaml"), "- name: Test\n  run: x\n", "name"), SY_KEY, "YAML-Schlüssel");
    t.eq(kind(Lang::by_id("diff"), "@@ -1 +1 @@\n-alt\n+neu\n", "+neu"), SY_META, "Diff");
    t.eq(kind(Lang::by_id("python"), "@x\ndef f(): return \"\"\"a\nb\"\"\"\n", "b\"\"\""), SY_STRING, "Python über Zeilen");
    // every language of the table paints its own sample without a gap in the ranges
    for l in &LANGS {
        let ok = (l.hl)().tokens("fn a(b) { \"c\" } // d\n# e: 1\n").iter().all(|v| v.windows(2).all(|w| w[0].end <= w[1].start));
        t.is(ok, l.name);
    }
}

fn uis_(t: &mut T) {
    let check = |s: &str| -> Vec<(usize, u8)> { uis::check(&CodeDoc::from_text(s)).iter().map(|d| (d.line, d.severity)).collect() };
    t.eq(check("# x\nclick \"OK\"\nexpect text:\"a\" exists\nexpect_nowarn\n"), Vec::new(), "ein gutes Skript");
    t.eq(check("clik \"OK\"\n"), [(1, DIAG_ERROR)], "unbekannt");
    t.is(uis::check(&CodeDoc::from_text("clik \"OK\"\n"))[0].msg.contains("click"), "der Vorschlag");
    t.eq(check("click \"OK\n"), [(1, DIAG_ERROR)], "offenes Anführungszeichen");
    t.eq(check("drag \"a\"\n"), [(1, DIAG_ERROR)], "zu wenig");
    t.eq(check("click \"OK\" # drückt\n"), [(1, DIAG_WARNING)], "Kommentar hinter dem Befehl");
    t.eq(check("click #120\n"), Vec::new(), "eine Id ist kein Kommentar");
    t.eq(check("\n#!args x\n"), [(2, DIAG_WARNING)], "#!args");
    t.eq(check("only windows: key f5\nonly linux:\n"), [(2, DIAG_ERROR)], "only");
    // the repository's own scripts are the reference, when the check runs there
    let (mut files, mut bad) = (0, Vec::new());
    for dir in ["apps/gallery/tests", "apps/editortest/tests", "apps/viewtest/tests", "apps/docktest/tests", "apps/termtest/tests", "apps/JFCode/tests"] {
        let mut names = Vec::new();
        plat::dir_list(dir, &mut |n, d, _| {
            if !d && n.ends_with(".uis") {
                names.push(format!("{dir}/{n}"));
            }
        });
        for n in names {
            let Some(b) = plat::read_file(&n) else { continue };
            files += 1;
            for d in uis::check(&CodeDoc::from_text(&String::from_utf8_lossy(&b))).iter().filter(|d| d.severity == DIAG_ERROR) {
                bad.push(format!("{n}:{}: {}", d.line, d.msg));
            }
        }
    }
    t.is(bad.is_empty(), &format!("{files} Skripte des Repositorys: {}", bad.iter().take(12).cloned().collect::<Vec<String>>().join("; ")));
}

fn lang_(t: &mut T) {
    for (p, id) in [("x/a.jfs", "jfs"), ("a.rs", "rust"), ("a.rt", "rattle"), ("A.antt", "antt"), ("b.MD", "markdown"), ("t.uis", "uis"), ("i.htm", "html"), ("BUILD.bazel", "bazel"), ("PACKAGE", "ini"), ("ohne", "text"), ("x.txt", "text")] {
        t.eq(Lang::of_path(p).id, id, p);
    }
    let syms = |id: &str, s: &str| -> Vec<String> { lang::outline(Lang::by_id(id), &CodeDoc::from_text(s)).iter().map(|x| format!("{} {}@{}", x.kind, x.name, x.line)).collect() };
    t.eq(syms("rust", "pub(crate) async fn a() {}\nstruct B;\nimpl B {\n    pub const fn c() {}\n}\nconst _: () = ();\n").join(","), "fn a@0,struct B@1,impl B@2,fn c@3", "Rust");
    t.eq(syms("rattle", "#[total]\npub fn at(&self)\n    requires { a }\n{}\n").join(","), "fn at@1", "Rattle");
    t.eq(syms("antt", "from A use b\nabbrev pub larger : ℕ → ℕ\nlarger x = x\nmax {𝓁} : needs\n").join(","), "fn larger@1,fn max@3", "AnTT");
    t.eq(syms("markdown", "# A\n```\n# kein\n```\n## B\n").join(","), "h A@0,h B@4", "Markdown");
    t.eq(syms("jfs", "let a = 1\nfn b(x) { return x }\n").join(","), "let a@0,fn b(x)@1", "JFS");
    let folds = |id: &str, s: &str| lang::folds(Lang::by_id(id), &CodeDoc::from_text(s));
    t.eq(folds("rust", "fn a() {\n    \"{\";\n    b();\n}\nfn c() {}\n"), [(0, 2)], "Klammern, ohne die im Text");
    t.eq(folds("python", "def a():\n    b\n\n    c\nd\n"), [(0, 3)], "Einrückung");
    t.eq(folds("markdown", "# A\nx\n## B\ny\n# C\nz\n"), [(0, 3), (2, 3), (4, 6)], "Überschriften");
    let d = lang::check(Lang::by_id("json"), &CodeDoc::from_text("{\n  \"a\": 1,\n  \"b\" 2\n}\n"), "x.json");
    t.is(d.len() == 1 && d[0].line == 3, "JSON: der Fehler in seiner Zeile");
    t.is(lang::check(Lang::by_id("json"), &CodeDoc::from_text("// ok\n{}"), "x.json").is_empty(), "JSON mit Kommentaren wird nicht geprüft");
    let d = lang::check(Lang::by_id("jfs"), &CodeDoc::from_text("let a = 1\nprnt(a)\n"), "x.jfs");
    t.is(d.len() == 1 && d[0].line == 2, "JFS: der unbekannte Name");
    let c = lang::words(Lang::by_id("rattle"), &CodeDoc::from_text("let groesse = 1;\ngr"), TextPos { line: 1, byte: 2 });
    t.is(c.is_some_and(|c| c.start.byte == 0 && c.items.iter().any(|i| i.label == "groesse") && c.items.iter().any(|i| i.label == "requires")), "Wörter, Schlüsselwörter, Bausteine");
}

fn tasks_(t: &mut T) {
    let k = |args: &[&str]| Task { name: String::new(), program: String::from("x"), args: args.iter().map(|a| String::from(*a)).collect(), cwd: String::from("/w"), group: Group::Build };
    let run = |k: &Task, text: &str| -> Vec<String> {
        let (mut m, mut l, mut v) = (Matcher::new(k), Lines::default(), Vec::new());
        l.feed(text.as_bytes(), |x| v.extend(m.line(x)));
        l.end(|x| v.extend(m.line(x)));
        v.iter().map(|p| format!("{}:{}:{}:{}:{}", p.path, p.diag.line, p.diag.col, p.diag.severity, p.diag.msg)).collect()
    };
    t.eq(
        run(&k(&[]), "\u{1b}[1m\u{1b}[31merror[E0308]\u{1b}[0m: mismatched types\n  \u{1b}[34m--> \u{1b}[0msrc/a.rs:3:5\n   |\nwarning: unused\n --> /abs/b.rs:1:2\nerror: could not compile\n").join("|"),
        "/w/src/a.rs:3:5:0:mismatched types [E0308]|/abs/b.rs:1:2:1:unused",
        "rustc",
    );
    t.eq(run(&k(&[]), "error: a variable that isn't `mut` is assigned twice\n  --> twice.rt:10:16\n").join("|"), "/w/twice.rt:10:16:0:a variable that isn't `mut` is assigned twice", "Rattle");
    t.eq(run(&k(&[]), "a/b.c:7:1: error: expected ';'\nx.jfs:2:3: Fehler: kaputt").join("|"), "/w/a/b.c:7:1:0:expected ';'|/w/x.jfs:2:3:0:kaputt", "gcc und jfs");
    t.eq(run(&k(&["--script", "/w/t.uis"]), "FAIL line 4: expect \"x\" -> no such widget\n").join("|"), "/w/t.uis:4:1:0:expect \"x\" -> no such widget", "UI-Skript");
    t.eq(tasks::package_name("[lib]\nname = \"a\"\n[package]\nname = \"b\"\n"), Some(String::from("b")), "Paketname");
    t.eq(tasks::bazel_targets("load(\"@r\", \"x\")\n\nrattle_binary(\n    name = \"p\",\n)\nrattle_library(name = \"q\")\n"), [(String::from("rattle_binary"), String::from("p")), (String::from("rattle_library"), String::from("q"))], "Bazel");
    t.eq(tasks::expand("${fileDirname}/${fileBasenameNoExtension}.o in ${workspaceFolder}", "/w", "/w/s/a.c"), "/w/s/a.o in /w", "Platzhalter");
    t.eq(debug::executable("{\"reason\":\"compiler-artifact\",\"executable\":\"/t/x\"}"), Some(String::from("/t/x")), "Programm eines Baus");
    t.eq(crate::term::quote("a b's"), if cfg!(windows) { "\"a b's\"" } else { "'a b'\\''s'" }, "Anführungszeichen der Shell");
    use crate::term::{Place, place_at};
    for (text, at, want) in [
        ("  --> src/main.rs:12:5", 9, Some(Place::File("src/main.rs", 12, 5))),
        ("src/a.c:7: warning: x", 0, Some(Place::File("src/a.c", 7, 0))),
        ("  File \"lib/x.py\", line 31, in f", 12, Some(Place::File("lib/x.py", 31, 0))),
        ("siehe (https://example.org/a?b=1).", 12, Some(Place::Url("https://example.org/a?b=1"))),
        ("ändert übung.txt hier", 10, Some(Place::File("übung.txt", 0, 0))),
        ("a  b", 2, None),
    ] {
        t.eq(place_at(text, at), want, &format!("Stelle im Terminal: {text}"));
    }
    t.eq(&crate::util::words("bash  --rc 'a b' \"\" x").join("|"), "bash|--rc|a b||x", "Wörter einer Befehlszeile");
    // a line without an end comes in pieces, once, and what follows it as usual
    let (mut l, mut n, mut max, mut last) = (Lines::default(), 0, 0, String::new());
    for _ in 0..40 {
        l.feed(&alloc::vec![b'.'; 5000], |x| (n, max) = (n + x.len(), max.max(x.len())));
    }
    l.feed(b"\nb\nrest", |x| {
        n += x.len();
        last = String::from(x);
    });
    l.end(|x| last.push_str(x));
    t.eq((n, max, last.as_str()), (200_001, 65536, "brest"), "eine Zeile ohne Ende");
}

fn proto(t: &mut T) {
    let v = obj([("id", n(7)), ("method", s("x/ü"))]);
    let mut b = rpc::frame(&v);
    b.extend(rpc::frame(&obj([("id", n(8))])));
    // in pieces of every size
    for size in [1, 3, 17, 1000] {
        let mut f = Frames::default();
        let got: Vec<i64> = b.chunks(size).flat_map(|c| f.feed(c)).filter_map(|v| rpc::num(&v, "id")).collect();
        t.eq(got, [7, 8], "Rahmen in Stücken");
    }
    let mut f = Frames::default();
    t.eq(f.feed(b"Content-Type: x\r\nContent-Length: 2\r\n\r\n{}").len(), 1, "weitere Kopfzeilen");
    t.eq(rpc::text(&v, "method"), "x/ü", "text");
    // lengths nobody can mean, and no header at all: the next frame still comes
    for bad in ["18446744073709551615", "99999999999"] {
        let mut f = Frames::default();
        let got = f.feed(format!("Content-Length: {bad}\r\n\r\nContent-Length: 2\r\n\r\n{{}}").as_bytes());
        t.eq(got.len(), 1, "eine unmögliche Länge");
    }
    let mut f = Frames::default();
    f.feed(&alloc::vec![b'x'; 300_000]);
    t.eq(f.feed(b"\r\n\r\nContent-Length: 2\r\n\r\n{}").len(), 1, "Text ohne Kopf davor");
    for (id, path, want) in [("javascript", "/w/a.ts", "typescript"), ("javascript", "/w/a.tsx", "typescriptreact"), ("javascript", "/w/a.jsx", "javascriptreact"), ("javascript", "/w/a.mjs", "javascript"), ("cpp", "/w/a.c", "c"), ("cpp", "/w/a.hpp", "cpp"), ("rust", "/w/a.rs", "rust")] {
        t.eq(lsp::language_id(id, path), want, "languageId");
    }
    lsp::check(&mut |ok, what| t.is(ok, what));
    debug::dap::check(&mut |ok, what| t.is(ok, what));
    let d = CodeDoc::from_text("a😀b\nzwei");
    t.eq(lsp::text_pos(&d, 0, 3), TextPos { line: 0, byte: 5 }, "Stelle in UTF-16");
    t.eq(lsp::text_pos(&d, 9, 0), d.end(), "eine Zeile hinter dem Ende");
}

fn search_(t: &mut T) {
    use crate::search::Search;
    let l: Vec<String> = ["a", "b", "c"].iter().map(|n| format!("mem://such/{n}.txt")).collect();
    for p in &l {
        plat::write_file(p, b"rot blau Rot\n");
    }
    let mut x = Search::default();
    x.query = String::from("rot");
    x.start(&l, "mem://such");
    // no time at all: a file per call, and a new text in the box changes neither the run nor the replacing
    x.step(&[], 0);
    x.query = String::from("blau");
    let mut n = 1;
    while x.running && n < 9 {
        x.step(&[], 0);
        n += 1;
    }
    t.eq((x.hits, x.found.len()), (6, 3), "die Treffer gehören zu einem Text");
    t.is(n > 3, "eine Datei je Aufruf ohne Zeit");
    x.replace = String::from("grün");
    t.eq(x.replace_all(&mut []), (3, 6), "ersetzt, was gesucht wurde");
    t.eq(plat::read_file(&l[1]), Some("grün blau grün\n".as_bytes().to_vec()), "in der Datei");
    // files that are skipped take their time too
    for p in &l {
        plat::write_file(p, b"\0\0");
    }
    x.query = String::from("rot");
    x.start(&l, "mem://such");
    x.step(&[], 0);
    t.eq((x.done_files, x.running), (1, true), "auch übersprungene Dateien enden mit der Zeit");

    // Foo and foo are two files here: renaming one must not replace the other
    plat::write_file("mem://gross/Foo", b"1");
    plat::write_file("mem://gross/foo", b"2");
    let mut w = crate::ws::Ws::default();
    t.is(w.rename("mem://gross/Foo", "mem://gross/foo").is_err(), "eine andere Datei gleichen Namens");
    t.eq(plat::read_file("mem://gross/foo"), Some(b"2".to_vec()), "sie bleibt");
    t.is(w.rename("mem://gross/Foo", "mem://gross/FOO").is_ok() && plat::file_exists("mem://gross/FOO") == 1, "nur die Schreibung geändert");
}

fn git_(t: &mut T) {
    let (mut c, mut b, mut up, mut down) = (Vec::new(), String::new(), 0, 0);
    git::parse_status("## main...origin/main [ahead 2, behind 1]\n M a.rs\nM  b.rs\nMM c.rs\n?? neu/d.rs\nR  alt.rs -> e.rs\n D f.rs\n", &mut c, &mut b, &mut up, &mut down);
    t.eq((b.as_str(), up, down), ("main", 2, 1), "Zweig");
    let l: Vec<String> = c.iter().map(|c| format!("{}{}{}", if c.staged { "+" } else { "" }, c.mark, c.path)).collect();
    t.eq(l.join(" "), "+Mb.rs +Mc.rs +Re.rs Ma.rs Mc.rs Df.rs Uneu/d.rs", "Änderungen");
    git::parse_status("## No commits yet on neu\n", &mut Vec::new(), &mut b, &mut up, &mut down);
    t.eq(b, "neu", "ohne Commit");
}

fn files(t: &mut T) {
    for (name, bytes, crlf, bom) in [("a", &b"eins\nzwei\n"[..], false, false), ("b", b"eins\r\nzwei\r\n", true, false), ("c", b"\xEF\xBB\xBFeins\n", false, true), ("d", b"", false, false), ("e", b"ohne Ende", false, false)] {
        let p = format!("mem://{name}.txt");
        plat::write_file(&p, bytes);
        let Ok(mut d) = Doc::load(1, &p) else {
            t.is(false, "laden");
            continue;
        };
        t.eq((d.crlf, d.bom, d.dirty()), (crlf, bom, false), "Zeilenenden und BOM");
        t.eq(d.bytes(), bytes.to_vec(), "dieselben Bytes zurück");
        d.code.insert("x");
        t.is(d.dirty(), "geändert");
        t.is(d.save().is_ok() && !d.dirty(), "gespeichert");
        t.is(plat::read_file(&p).is_some_and(|b| b == d.bytes() && b.len() == bytes.len() + 1), "auf dem Datenträger");
    }
    plat::write_file("mem://l1.txt", b"gr\xFC\xDFe \x80\n");
    if let Ok(d) = Doc::load(1, "mem://l1.txt") {
        t.eq((d.code.line(0), d.foreign), ("grüße €", true), "Windows-1252");
    }
    plat::write_file("mem://bin", b"\0\x01\x02");
    t.is(Doc::load(1, "mem://bin").is_ok_and(|d| !d.is_text()), "Bytes statt Text");
    t.is(Doc::load(1, "mem://fehlt").is_err(), "eine Datei, die es nicht gibt");
    // the disk changes: read again, or a conflict
    plat::write_file("mem://w.txt", b"1\n");
    if let Ok(mut d) = Doc::load(1, "mem://w.txt") {
        plat::write_file("mem://w.txt", b"2\n");
        t.is(d.sync_disk() && d.code.text() == "2\n" && !d.dirty(), "neu geladen");
        d.code.insert("x");
        plat::write_file("mem://w.txt", b"3\n");
        t.is(!d.sync_disk() && d.conflict && d.code.text() == "x2\n", "Konflikt statt Verlust");
    }
    // breakpoints follow the lines
    let mut d = Doc::new(1, "x", "a\nb\nc\n", Lang::by_id("jfs"));
    d.toggle_bp(2);
    d.code.set_selection(TextSel::at(TextPos { line: 0, byte: 0 }));
    d.code.insert("neu\n");
    d.sync_bps();
    t.eq(d.bps.iter().map(|b| b.0).collect::<Vec<usize>>(), [3], "der Haltepunkt wandert mit");
}

const SCRIPT: &str = "let text = import(\"text.jfs\")\nlet s = {n: 0, l: [1, 2]}\nfn f(x) {\n    let y = x * 2\n    s.n += y\n    return y\n}\nfor i in 1..4 {\n    f(i)\n}\nawait timer.sleep(100)\nprint(text.rahmen(\"ä\"), s.n)\nlog(config.args[0])\n";

// run the session on until it stops, ends or 200 polls passed
fn go(d: &mut Debug, now: &mut u32) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..200 {
        *now += 16;
        d.poll(*now);
        for n in core::mem::take(&mut d.v.news) {
            v.push(match n {
                News::At(p, l) => format!("{}:{}", util::file_name(&p), l + 1),
                News::Ended => String::from("Ende"),
                News::Error(p, l, c, _) => format!("Fehler {}:{l}:{c}", util::file_name(&p)),
            });
        }
        if d.v.st != St::Running {
            break;
        }
    }
    v
}

fn debug_(t: &mut T) {
    plat::write_file("mem://p/text.jfs", b"fn rahmen(s) {\n    return \"[\" + s + \"]\"\n}\n");
    plat::write_file("mem://p/a.jfs", SCRIPT.as_bytes());
    let path = "mem://p/a.jfs";
    let cfg = |p: &str| Config { name: String::from("a"), kind: debug::Kind::Jfs, program: String::from(p), args: alloc::vec![String::from("eins")], cwd: String::new(), build: None, stop_on_entry: false };
    let mut bps = Bps::new();
    bps.insert(String::from(path), alloc::vec![Bp { line: 4, cond: String::from("x == 2") }]);
    let mut now = 0;
    let mut d = Debug::default();
    d.v.watches.push((String::from("x + y"), Default::default()));
    d.start(cfg(path), &bps, None, now, false);
    t.eq(go(&mut d, &mut now).join(","), "a.jfs:5", "der bedingte Haltepunkt");
    t.eq(d.v.st, St::Paused, "angehalten");
    t.eq(d.v.frames.iter().map(|f| format!("{}:{}", f.name, f.line)).collect::<Vec<String>>().join(","), "f:5,Hauptprogramm:9", "die Aufrufe");
    let vars = |d: &Debug, i: usize| -> String { d.v.scopes.get(i).and_then(|s| d.v.vars.get(&s.kids)).map_or(String::new(), |l| l.iter().map(|v| format!("{}={}", v.name, v.value)).collect::<Vec<String>>().join(",")) };
    t.eq(vars(&d, 0), "x=2,y=4", "die Variablen");
    t.eq(d.v.watches[0].1.value.as_str(), "6", "die Überwachung");
    t.eq(d.value_of("y"), Some(String::from("y = 4")), "der Wert unter dem Zeiger");
    // the children of the map, the list in it
    let kid = |d: &mut Debug, id: u64, name: &str| -> u64 {
        d.expand(id);
        d.v.vars.get(&id).and_then(|l| l.iter().find(|v| v.name == name)).map_or(0, |v| v.kids)
    };
    let globals = d.v.scopes.iter().find(|s| s.name == "Global").map_or(0, |s| s.kids);
    let m = kid(&mut d, globals, "s");
    let l = kid(&mut d, m, "l");
    d.expand(l);
    t.eq(d.v.vars.get(&l).map_or(0, |v| v.len()), 2, "die Liste in der Abbildung");
    d.step(Step::Over);
    t.eq(go(&mut d, &mut now).join(","), "a.jfs:6", "Prozedurschritt");
    d.step(Step::Out);
    t.eq(go(&mut d, &mut now).last().cloned().unwrap_or_default(), "a.jfs:9", "Rücksprung: gleich nach der Rückkehr");
    d.select(0);
    d.set_bps(path, &[Bp { line: 11, cond: String::new() }]);
    d.cont();
    t.eq(go(&mut d, &mut now).last().cloned().unwrap_or_default(), "a.jfs:12", "der Haltepunkt nach await");
    d.step(Step::Into);
    t.eq(go(&mut d, &mut now).join(","), "text.jfs:2", "Einzelschritt in ein Modul");
    d.cont();
    t.eq(go(&mut d, &mut now).join(","), "Ende", "bis zum Ende");
    let out = d.v.console.text();
    t.is(out.contains("[ä] 12") && out.contains("eins"), &format!("die Ausgabe: {out}"));
    // an endless loop can be paused and ended
    plat::write_file("mem://p/b.jfs", b"let n = 0\nwhile true {\n    n += 1\n}\n");
    d.start(cfg("mem://p/b.jfs"), &Bps::new(), None, now, false);
    for _ in 0..3 {
        now += 16;
        d.poll(now);
    }
    t.eq(d.v.st, St::Running, "die Endlosschleife läuft");
    d.pause();
    t.is(go(&mut d, &mut now).last().is_some_and(|x| x.starts_with("b.jfs:")), "angehalten in der Schleife");
    d.stop();
    t.eq(d.v.st, St::Off, "beendet");
    d.v.news.clear();
    // errors name their place
    plat::write_file("mem://p/c.jfs", b"let a = [1]\n\nprint(a[5])\n");
    d.start(cfg("mem://p/c.jfs"), &Bps::new(), None, now, true);
    t.eq(go(&mut d, &mut now).join(","), "Fehler c.jfs:3:8,Ende", "ein Laufzeitfehler");
    plat::write_file("mem://p/d.jfs", b"let = 3\n");
    d.start(cfg("mem://p/d.jfs"), &Bps::new(), None, now, true);
    t.is(go(&mut d, &mut now).first().is_some_and(|x| x.starts_with("Fehler d.jfs:1:")), "ein Syntaxfehler");
}

// every service on broken text: no panic, positions inside the document
fn fuzz(t: &mut T) {
    let seeds = [
        "pub fn a(x: &'a str)\n    ensures { r ≡ \"{\" }\n{ let s = r#\"x\"#; }\n",
        "click \"a\\\"b\" ctrl # x\nonly !macos: expect #1 text \"ü\"\n",
        "# T\n```rs\nfn\n``` \n| a | b |\n",
        "a: 1\n- b: 'x'\n  c: \"y\n",
        "<a href='x'>${`${1}`}<script>`</script>\n",
        "let m = {a: [1, \"${b(\"${c}\")}\"]}\nfn f(a, b = 2) { return a?.b }\n",
    ];
    let mut r = base::rng::Pcg32::new(7, 1);
    let mut n = 0;
    let mut ok = true;
    for seed in seeds {
        for _ in 0..60 {
            let mut c: Vec<char> = seed.chars().collect();
            for _ in 0..r.range(1, 6) {
                if c.is_empty() {
                    break;
                }
                let i = r.range(0, c.len() as i64 - 1) as usize;
                match r.range(0, 3) {
                    0 => {
                        c.remove(i);
                    }
                    1 => c.insert(i, ['{', '}', '"', '\'', '#', '\n', 'λ', '$', '`', '\\'][r.range(0, 9) as usize]),
                    2 => c.truncate(i.max(1)),
                    _ => c.swap(i, 0),
                }
            }
            let s: String = c.into_iter().collect();
            let d = CodeDoc::from_text(&s);
            let last = d.line_count();
            for l in &LANGS {
                ok &= (l.hl)().tokens(&s).iter().zip(d.lines()).all(|(v, t)| v.iter().all(|k| k.end <= t.len() && t.is_char_boundary(k.start) && t.is_char_boundary(k.end)));
                ok &= lang::folds(l, &d).iter().all(|f| f.0 < f.1 && f.1 < last);
                ok &= lang::outline(l, &d).iter().all(|x| x.line < last);
                ok &= lang::check(l, &d, "x").iter().all(|x| x.line >= 1 && x.line <= last);
                n += 1;
            }
        }
    }
    t.is(ok, "Stellen im Dokument");
    t.is(n > 5000, "genug Läufe");
}
