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
    t.eq((util::path_of_uri("file:///a:b.rs"), util::path_of_uri("file:///c:"), util::path_of_uri("file://localhost/a")), (String::from("/a:b.rs"), String::from("C:/"), String::from("/a")), "ein Doppelpunkt allein ist kein Laufwerk");
    t.eq(util::clean_on(true, "//server/share/x/../a.rs"), "//server/share/a.rs", "eine Netzwerkfreigabe");
    t.eq(util::clean_on(true, "//server/share/../.."), "//server/share", "darüber liegt nichts");
    t.eq(util::path_of_uri(&util::uri("//localhost/share/a.rs")), "//localhost/share/a.rs", "eine Freigabe des eigenen Rechners");
    t.is(["/a", "C:/a", "c:", "C:\\a", "\\\\s\\a", "mem://a"].iter().all(|p| util::rooted(p)) && ["a", "bin/tool:debug", "a:b", "", "a/b://c"].iter().all(|p| !util::rooted(p)), "wo ein Pfad beginnt");
    t.eq((crate::tasks::under("/w", "bin/tool:debug"), crate::tasks::under("/w", "/x"), crate::tasks::under("/w", "")), (String::from("/w/bin/tool:debug"), String::from("/x"), String::from("/w")), "ein Pfad einer Aufgabe");
    t.eq(util::uri("//server/share/a b.rs"), "file://server/share/a%20b.rs", "ihre Adresse");
    t.eq(util::path_of_uri("file://server/share/a%20b.rs"), "//server/share/a b.rs", "und zurück");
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
    t.eq(check("only linux:quit\nonly linux, !macos: click \"a\"\nonly linux: # x\n"), [(3, DIAG_ERROR)], "only ohne Leerzeichen nach dem Doppelpunkt");
    t.eq(check("print \"\nprint # a\nonly linux: print \"\n"), Vec::new(), "print nimmt seine Zeile, wie sie ist");
    t.eq(check("expect pixel 1 2 #FFFFFF\nexpect token T_TEXT #ff00aa10\nclick \"a\" #abc\n"), [(3, DIAG_WARNING)], "eine Farbe ist kein Kommentar");
    let offers = |s: &str| uis::complete(&CodeDoc::from_text(s), TextPos { line: 0, byte: s.len() }).map_or(Vec::new(), |l| l.items.into_iter().map(|i| i.label).collect::<Vec<String>>());
    let has = |l: &[String], w: &str| l.iter().any(|x| x == w);
    t.is(has(&offers("only linux: cl"), "click") && has(&offers("cl"), "click"), "Befehle, auch hinter only");
    t.is(!has(&offers("only linux: click "), "exists") && has(&offers("only linux: expect \"a\" "), "exists"), "Zustände hinter only: expect");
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
    t.eq(tasks::package_name("[package]\nname = \"b\" # so heißt \"es\"\n"), Some(String::from("b")), "Paketname mit Kommentar");
    t.eq(tasks::package_name("[package]\nname = 'b'\n"), Some(String::from("b")), "Paketname in einfachen Anführungszeichen");
    let j = tasks::jsonc("// a\n{\"a\": \"x // y /* z\", /* b\n */ \"b\\\"\": [1, 2,], // c\n} // d").map(|v| rpc::text(&v, "a").len());
    t.eq(j, Some(11), "JSON mit Kommentaren hinter Werten");
    t.is(tasks::jsonc("{\"a\": /* offen").is_none(), "ein offener Kommentar");
    for (p, s) in [("Cargo.toml", "[workspace]\n"), ("in/Cargo.toml", "[workspace] # innen\n"), ("in/p/Cargo.toml", "[package]\nname = \"p\"\n"), ("q/Cargo.toml", "[package]\nname = \"q\"\n")] {
        plat::write_file(&format!("mem://werk/{p}"), s.as_bytes());
    }
    t.eq((tasks::workspace("mem://werk", "mem://werk/in/p"), tasks::workspace("mem://werk", "mem://werk/q")), (String::from("mem://werk/in"), String::from("mem://werk")), "der nächste Arbeitsbereich darüber");
    // launch.json: folders from the root, a build no task has
    plat::write_file("mem://werk/.jfcode/launch.json", b"{\"configurations\": [\n {\"name\": \"a\", \"program\": \"x\", \"cwd\": \"daten\", \"build\": \"baeun\"}, // hm\n {\"name\": \"b\", \"program\": \"x\"}]}");
    let l = debug::configs("mem://werk", "", &[]);
    t.eq((l[0].cwd.as_str(), l[0].unknown.as_str()), ("mem://werk/daten", "baeun"), "Startkonfiguration");
    t.eq((l[1].cwd.as_str(), l[1].unknown.as_str()), ("mem://werk", ""), "eine ohne beides");
    // two streams, each with its lines; the standard input has an end; a last line without one
    if cfg!(unix) {
        let sh = |script: &str| Task { name: String::new(), program: String::from("sh"), args: ["-c", script, "--message-format=json"].iter().map(|a| String::from(*a)).collect(), cwd: String::from("/"), group: Group::Build };
        let (mut r, mut out, mut own) = (tasks::Runner::default(), TermState::new(100), Vec::new());
        r.start(sh("printf 'vor'; sleep 0.05; echo 'a.c:7:1: error: ach' >&2; cat; printf 'b.c:1:1: error: oh\nJ{letzte}'"), &mut out);
        for _ in 0..1000 {
            r.poll_with(&mut out, |l| {
                let j = l.starts_with('J');
                if j {
                    own.push(String::from(l));
                }
                j
            });
            if !r.running() {
                break;
            }
            plat::sleep_ms(2);
        }
        t.is(!r.running(), "eine Aufgabe, die liest, endet");
        let mut l: Vec<&str> = r.problems.iter().map(|p| p.path.as_str()).collect();
        l.sort_unstable();
        t.eq(l.join(" "), "/a.c /vorb.c", "jede Ausgabe hat ihre Zeilen");
        t.eq(own.join("|"), "J{letzte}", "die letzte Zeile ohne Ende");
    }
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
    // the pieces end neither in a character nor in a colour, wherever these lie
    let mut ok = true;
    for k in 65_520..65_545 {
        for mark in ["ä", "🙂", "\u{1b}[1;31mx", "\u{1b}[0m", &format!("\u{1b}[{}m", "1;".repeat(300))] {
            let s = format!("{}{mark}{}", ".".repeat(k), "-".repeat(100));
            let (mut l, mut got) = (Lines::default(), String::new());
            l.feed(s.as_bytes(), |x| got.push_str(x));
            l.end(|x| got.push_str(x));
            ok &= got == crate::util::strip_ansi(&s);
        }
    }
    t.is(ok, "Stücke enden zwischen Zeichen und Farben");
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

    // no more matches than the list takes, and no file read after that
    plat::write_file(&l[0], &b"rot\n".repeat(15_000));
    plat::write_file(&l[1], &b"rot\n".repeat(15_000));
    x.start(&l, "mem://such");
    while x.step(&[], 5) && x.running {}
    t.eq((x.hits, x.done_files, x.found[1].hits.len()), (20_000, 2, 5_000), "die Grenze gilt für alle Dateien zusammen");
    t.is(x.cut && !x.found[0].cut && x.found[1].cut, "sie sagt, dass es mehr gibt");
    t.eq(x.replace_all(&mut []), (2, 20_000), "ersetzt wird, was die Liste zeigt");
    let rest = |p: &str| plat::read_file(p).map_or(0, |b| String::from_utf8_lossy(&b).matches("rot").count());
    t.eq((rest(&l[0]), rest(&l[1])), (0, 10_000), "der Rest bleibt");

    // the tree and the list of files: a change in the middle of a walk, a folder that is another one now
    for p in ["a/x", "b/y"] {
        plat::write_file(&format!("mem://baum/{p}"), b"");
    }
    let mut w = crate::ws::Ws::default();
    w.open("mem://baum", false);
    w.walk(0);
    t.is(w.walking() && w.create("mem://baum/neu", false).is_ok(), "eine neue Datei, während gesucht wird");
    while w.walk(5) {}
    t.eq(w.files.join(" "), "mem://baum/a/x mem://baum/b/y mem://baum/neu", "sie steht in der Liste");
    w.tree.expanded.insert(crate::ws::key("mem://baum/a"));
    w.refresh();
    let rows = |w: &mut crate::ws::Ws| w.rows().iter().map(|r| r.name.clone()).collect::<Vec<String>>().join(" ");
    t.eq(rows(&mut w), "a x b neu", "der Baum");
    t.is(w.rename("mem://baum/a", "mem://baum/c").is_ok() && w.create("mem://baum/a", true).is_ok(), "ein neuer Ordner mit dem alten Namen");
    t.eq(rows(&mut w), "a b c neu", "er ist leer");

    // Foo and foo are two files here: renaming one must not replace the other
    plat::write_file("mem://gross/Foo", b"1");
    plat::write_file("mem://gross/foo", b"2");
    let mut w = crate::ws::Ws::default();
    t.is(w.rename("mem://gross/Foo", "mem://gross/foo").is_err(), "eine andere Datei gleichen Namens");
    t.eq(plat::read_file("mem://gross/foo"), Some(b"2".to_vec()), "sie bleibt");
    // a folder that cannot be read may hold another foo: the name stays
    struct Blind;
    impl plat::vfs::Provider for Blind {
        fn kind(&self, p: &str) -> u32 {
            if p.contains('/') || p.is_empty() { 1 } else { 2 }
        }
        fn read(&self, _: &str) -> Option<Vec<u8>> {
            None
        }
        fn list(&self, _: &str, _: &mut dyn FnMut(&str, bool, u64)) -> bool {
            false
        }
        fn rename(&self, _: &str, _: &str) -> bool {
            true
        }
    }
    plat::vfs::mount("blind", alloc::sync::Arc::new(Blind));
    t.is(w.rename("blind://a/Foo", "blind://a/foo").is_err(), "ein Ordner, der sich nicht lesen lässt");
    t.is(w.rename("blind://a/Foo", "blind://a/Bar").is_err(), "auch dort ein vorhandener Name");
    plat::vfs::unmount("blind");
    t.is(w.rename("mem://gross/Foo", "mem://gross/FOO").is_ok() && plat::file_exists("mem://gross/FOO") == 1, "nur die Schreibung geändert");
    t.eq(crate::spelled("mem://gross", "/foo"), Some(String::from("mem://gross/foo")), "der Name, wie er da steht");
    t.eq(crate::spelled("mem://baum", "/C/X"), Some(String::from("mem://baum/c/x")), "der Name in anderer Schreibung");
    t.eq(crate::spelled("mem://baum", "/c/nichts"), None, "ein Name, den es nicht gibt");
    // --copy: "zwei" is a copy of "drei" without the file that could not be read
    for (p, b) in [("mem://drei/foo", b"1"), ("mem://drei/FOO", b"2"), ("mem://drei/Foo", b"3"), ("mem://zwei/foo", b"1"), ("mem://zwei/FOO", b"2")] {
        plat::mkdir(util::parent(p));
        plat::write_file(p, b);
    }
    let copy = |a: &str| crate::in_copy("mem://drei", "mem://zwei", a);
    t.eq(copy("mem://drei/FOO"), Some(String::from("mem://zwei/FOO")), "die Datei in der Kopie");
    t.eq(copy("mem://drei/Foo"), None, "nicht lesbar: keine andere statt ihrer");
    t.eq(copy("mem://drei/neu"), Some(String::from("mem://zwei/neu")), "eine Datei, die es noch nicht gibt");
    t.eq(copy("mem://gross/foo"), None, "außerhalb des Ordners");
}

fn git_(t: &mut T) {
    t.eq(git::command(&["status", "-b"]).join(" "), "--no-optional-locks status -b", "git ohne Sperre des Index");
    let (mut c, mut b, mut up, mut down) = (Vec::new(), String::new(), 0, 0);
    git::parse_status("## main...origin/main [ahead 2, behind 1]\0 M a.rs\0M  b.rs\0MM c.rs\0?? neu/d.rs\0R  e.rs\0alt.rs\0 D f.rs\0?? g -> \"h\".rs\0", &mut c, &mut b, &mut up, &mut down);
    t.eq((b.as_str(), up, down), ("main", 2, 1), "Zweig");
    let l: Vec<String> = c.iter().map(|c| format!("{}{}{}", if c.staged { "+" } else { "" }, c.mark, c.path)).collect();
    t.eq(l.join(" "), "+Mb.rs +Mc.rs +Re.rs Ma.rs Mc.rs Df.rs Ug -> \"h\".rs Uneu/d.rs", "Änderungen");
    git::parse_status("## No commits yet on neu\0", &mut Vec::new(), &mut b, &mut up, &mut down);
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
    match Doc::load(1, "mem://l1.txt") {
        Ok(d) => t.eq((d.code.line(0), d.foreign), ("grüße €", true), "Windows-1252"),
        Err(e) => t.is(false, &e),
    }
    plat::write_file("mem://bin", b"\0\x01\x02");
    t.is(Doc::load(1, "mem://bin").is_ok_and(|d| !d.is_text()), "Bytes statt Text");
    t.is(Doc::load(1, "mem://fehlt").is_err(), "eine Datei, die es nicht gibt");
    // the disk changes: read again, or a conflict
    plat::write_file("mem://w.txt", b"1\n");
    let d = Doc::load(1, "mem://w.txt");
    t.is(d.is_ok(), "geladen");
    if let Ok(mut d) = d {
        plat::write_file("mem://w.txt", b"2\n");
        t.is(d.sync_disk() && d.code.text() == "2\n" && !d.dirty(), "neu geladen");
        d.code.insert("x");
        plat::write_file("mem://w.txt", b"3\n");
        t.is(!d.sync_disk() && d.conflict && d.code.text() == "x2\n", "Konflikt statt Verlust");
    }
    // a picture that changed is shown anew, one that is half written stays
    img_core::io::register(img_core::IMGF_BMP, Some(&img_bmp::CODEC));
    let bmp = |w: u8| {
        let mut b = alloc::vec![0u8; 54 + 4 * w as usize];
        b[..2].copy_from_slice(b"BM");
        (b[2], b[10], b[14], b[18], b[22], b[26], b[28]) = (54 + 4 * w, 54, 40, w, 1, 1, 32);
        b
    };
    plat::write_file("mem://b.bmp", &bmp(1));
    let mut d = Doc::load(1, "mem://b.bmp").ok();
    let wide = |d: &Option<Doc>| if let Some(Doc { kind: crate::docs::Kind::Image(s, _), .. }) = d { s.w } else { 0 };
    t.eq(wide(&d), 1, "ein Bild");
    for (b, w) in [(b"BM".to_vec(), 1), (bmp(3), 3)] {
        plat::write_file("mem://b.bmp", &b);
        d.as_mut().map(Doc::sync_disk);
        t.eq(wide(&d), w, "das Bild nach einer Änderung");
    }
    // what a build found follows the lines, and goes with its text
    let mut d = Doc::new(1, "x", "a\nb\nc\n", Lang::by_id("text"));
    d.build = alloc::vec![Diag::new(3, 1, 2, DIAG_ERROR, "ach"), Diag::new(1, 1, 2, DIAG_WARNING, "oh")];
    d.show_diags();
    d.code.set_selection(TextSel::at(TextPos { line: 1, byte: 0 }));
    d.code.insert("neu\nneu\n");
    d.refresh();
    let at = |d: &Doc| d.code.diagnostics().iter().map(|x| format!("{}{}", x.line, x.msg)).collect::<Vec<String>>().join(" ");
    t.eq((at(&d).as_str(), d.build[0].line, d.build[1].line), ("1oh 5ach", 5, 1), "Fehler eines Baus wandern mit");
    d.set_lsp(alloc::vec![Diag::new(2, 1, 2, DIAG_INFO, "hm")]);
    t.eq(at(&d), "1oh 2hm 5ach", "neben denen eines Sprachservers");
    // one that a server says too is not shown twice, and still there when the server takes its own back
    let mut d = Doc::new(1, "x", "a\nb\nc\n", Lang::by_id("text"));
    d.build = alloc::vec![Diag::new(2, 1, 2, DIAG_ERROR, "Bau")];
    d.set_lsp(alloc::vec![Diag::new(2, 1, 2, DIAG_ERROR, "Server")]);
    t.eq(at(&d), "2Server", "ein Fehler, den beide melden");
    d.code.set_selection(TextSel::at(TextPos { line: 0, byte: 0 }));
    d.code.insert("neu\n");
    d.refresh();
    d.set_lsp(Vec::new());
    t.eq(at(&d), "3Bau", "der des Baus ist mitgewandert");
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
    let cfg = |p: &str| Config { name: String::from("a"), kind: debug::Kind::Jfs, program: String::from(p), args: alloc::vec![String::from("eins")], cwd: String::new(), build: None, unknown: String::new(), stop_on_entry: false };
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
    // what is shown is held: the garbage of many evaluations does not take it away
    d.v.watches.push((String::from("[[1], [2, 3]]"), Default::default()));
    d.watch();
    let id = d.v.watches[1].1.kids;
    let big = "x".repeat(4_000_000);
    for _ in 0..20 {
        d.eval(&format!("\"{big}\" + \"y\""));
    }
    t.is(d.v.console.text().trim_end().ends_with('…'), "große Werte in der Konsole");
    d.expand(id);
    t.eq(d.v.vars.get(&id).map_or(String::new(), |l| l.iter().map(|v| v.value.clone()).collect::<Vec<String>>().join(" ")), "[1] [2, 3]", "ein Wert bleibt, solange er gezeigt wird");
    d.v.watches.pop();
    // what the console says is text: large lists do not add up (the VM may take 256 MiB)
    for _ in 0..80 {
        d.eval(&format!("[\"{big}\" + \"y\"]"));
    }
    let last = d.v.console.text();
    t.is(last.trim_end().lines().last().is_some_and(|l| l.contains("xxx")), &format!("viele Auswertungen: {}", crate::util::cut(last.trim_end().lines().last().unwrap_or(""), 90)));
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
    // the clock of a program stands while it does
    plat::write_file("mem://p/e.jfs", b"let a = 1\nawait timer.sleep(1000)\nprint(a)\n");
    let mut one = Bps::new();
    one.insert(String::from("mem://p/e.jfs"), alloc::vec![Bp { line: 1, cond: String::new() }]);
    d.start(cfg("mem://p/e.jfs"), &one, None, now, false);
    t.eq(go(&mut d, &mut now).join(","), "e.jfs:2", "angehalten vor dem Warten");
    now += 100_000;
    d.cont();
    let from = now;
    while d.on() && now - from < 5000 {
        now += 16;
        d.poll(now);
    }
    d.v.news.clear();
    t.is((1000..1100).contains(&(now - from)), &format!("gewartet wird nach der Pause: {}", now - from));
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
