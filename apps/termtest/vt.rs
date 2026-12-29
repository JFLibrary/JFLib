// vt -- the terminal screen (ui/vt.rs, ui/vt_view.rs) for tests
//
//   termtest --vt-dump FILE COLS ROWS [PIECE]   the bytes of FILE through a VtState (in pieces of
//                                        PIECE bytes), then on stdout: the cursor, the answers, the
//                                        screen with its attributes (tests/vt_ref.py compares it
//                                        with tmux)
//   termtest --vt-check                  self-checks without a window: wrapping anew, scrollback,
//                                        answers, pasting, damaged input
//   termtest --vt-speed FILE             the bytes of FILE a few times over: MB/s
//   termtest --vt FILE                   a ui.vt without a program: the button "Abspielen" writes FILE
//                                        to it; what would go to a program is shown below, with
//                                        ui.vt's events

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::*;

fn arg(i: usize) -> Option<String> {
    plat::args().get(i).cloned()
}

// the bytes of the FILE of a run
fn file() -> Option<Vec<u8>> {
    let b = arg(2).and_then(|f| plat::read_file(&f));
    if b.is_none() {
        plat::write_stderr(b"termtest: FILE is missing or cannot be read\n");
    }
    b
}

/// the runs without a window -> the exit code
pub fn cli() -> Option<i32> {
    match arg(1)?.as_str() {
        "--vt-dump" => {
            let Some(b) = file() else { return Some(2) };
            let n = |i: usize, d: usize| arg(i).and_then(|s| s.parse().ok()).unwrap_or(d);
            let mut st = VtState::new(1000);
            st.set_size(n(3, 80) as u16, n(4, 24) as u16);
            for p in b.chunks(n(5, b.len().max(1)).max(1)) {
                st.write(p);
            }
            let (c, r) = st.cursor();
            let answers = String::from_utf8_lossy(&st.take_input()).escape_debug().collect::<String>();
            plat::write_stdout(format!("{c} {r}\n{answers}\n{}", st.screen_ansi()).as_bytes());
            Some(0)
        }
        "--vt-check" => Some(check()),
        "--vt-speed" => {
            let Some(b) = file() else { return Some(2) };
            let mut st = VtState::new(10_000);
            let t0 = plat::time_us();
            let mut n = 0u64;
            while plat::time_us() - t0 < 1_000_000 {
                st.write(&b);
                n += b.len() as u64;
            }
            plat::write_stdout(format!("{} MB/s\n", n / (plat::time_us() - t0).max(1)).as_bytes());
            Some(0)
        }
        _ => None,
    }
}

const ID_VT: u32 = 2000;
const ID_CLEAR: u32 = wid("vt-clear");
const ID_MORE: u32 = wid("vt-more");
const ID_PLAY: u32 = wid("vt-play");
const C_APP: u32 = 1;

pub static CMDS: [Command; 2] = [Command { id: C_APP, icon: 0, label: "App-Befehl", key: 0x50, mods: (MOD_CTRL | MOD_SHIFT) as u8, flags: 0 }, Command { id: 0, icon: 0, label: "", key: 0, mods: 0, flags: 0 }];

/// the app --vt FILE
pub struct VtTest {
    st: VtState,
    file: Vec<u8>,
    log: Vec<String>,
}

impl VtTest {
    pub fn from_args() -> Option<VtTest> {
        let i = plat::args().iter().position(|a| a == "--vt")?;
        let mut st = VtState::new(2000);
        st.app_key = Some(|k, alt| k == 0x50 | (MOD_CTRL | MOD_SHIFT) << 16 || k == VK_F1 && !alt);
        let file = arg(i + 1).and_then(|f| plat::read_file(&f)).unwrap_or_default();
        Some(VtTest { st, file, log: Vec::new() })
    }

    fn input(&mut self) {
        let b = self.st.take_input();
        if !b.is_empty() {
            self.log.push(String::from_utf8_lossy(&b).escape_debug().collect());
        }
    }
}

impl App for VtTest {
    fn init(&mut self, ui: &mut Ui) -> bool {
        let f = ui.text.load_mem(super::MONO, 0);
        if f >= 0 {
            ui.mono_font_set(f as u32);
        }
        ui.focus(ID_VT);
        true
    }

    fn frame(&mut self, ui: &mut Ui) {
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | pad(8), 6);
        ui.next_size(-1, -1);
        for e in ui.vt(ID_VT, &mut self.st, 0) {
            self.log.push(format!("{e:?}"));
        }
        self.input();
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        ui.next_flags(ST_NOFOCUS);
        if ui.button(ID_CLEAR, "Leeren") & EV_ACT != 0 {
            self.st.clear();
        }
        ui.next_flags(ST_NOFOCUS);
        if ui.button(ID_MORE, "Mehr") & EV_ACT != 0 {
            for i in 1..=100 {
                self.st.write(format!("mehr {i}\r\n").as_bytes());
            }
        }
        ui.next_flags(ST_NOFOCUS);
        if ui.button(ID_PLAY, "Abspielen") & EV_ACT != 0 {
            self.st.write(&self.file);
        }
        let n = self.log.len().saturating_sub(5);
        for l in &self.log[n..] {
            ui.text(TS_CAPTION, l);
        }
        ui.box_end();
        ui.box_end();
    }

    fn command(&mut self, _ui: &mut Ui, id: u32, arg: u32) -> bool {
        // (cmd 2 N: N lines, each a link of its own)
        if id == 2 {
            for i in 1..=arg {
                self.st.write(format!("\x1b]8;;http://x/{i}\x07link {i}\x1b]8;;\x07\r\n").as_bytes());
            }
            return true;
        }
        // (cmd 3: a row of 20 cells wrapped after its last one, that one erased since)
        if id == 3 {
            self.st.write(format!("\x1b[2J\x1b[H{}xeF\x1b[1;20H\x1b[44m\x1b[X\x1b[0m\x1b[3;1H", "w".repeat(18)).as_bytes());
            return true;
        }
        if id == C_APP {
            self.log.push(String::from("App-Befehl"));
            return true;
        }
        false
    }
}

// ------------------------------------------------------------------ self-checks

struct Rnd(u32);

impl Rnd {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % n.max(1)
    }
}

fn screen(cols: u16, rows: u16, s: &str) -> VtState {
    let mut st = VtState::new(1000);
    st.set_size(cols, rows);
    st.write(s.as_bytes());
    st
}

fn check() -> i32 {
    let mut fails = 0;
    let mut t = |ok: bool, what: &str| {
        plat::write_stdout(format!("{} {what}\n", if ok { "PASS" } else { "FAIL" }).as_bytes());
        fails += !ok as i32;
    };
    let answer = |s: &str| {
        let mut st = screen(80, 24, s);
        String::from_utf8_lossy(&st.take_input()).into_owned()
    };

    // a new width wraps the lines anew, the cursor stays on its text
    let mut st = screen(10, 4, "eins zwei drei vier\r\nkurz\r\n$ abc");
    t(st.screen_text() == "eins zwei\ndrei vier\nkurz\n$ abc\n", "vt: a long line wraps");
    t(st.text() == "eins zwei drei vier\nkurz\n$ abc", "vt: the text has it in one piece");
    st.set_size(30, 4);
    t(st.screen_text() == "eins zwei drei vier\nkurz\n$ abc\n\n" && st.cursor() == (5, 2), "vt: a wider screen joins it");
    st.set_size(5, 4);
    t(st.text() == "eins zwei drei vier\nkurz\n$ abc" && st.cursor() == (4, 3), "vt: a narrow one wraps it again, the cursor at the end");
    st.write(b"\x1b[Dx");
    t(st.text().ends_with("$ axc"), "vt: ... and writes where it was");
    st.set_size(30, 2);
    st.set_size(30, 8);
    t(st.text() == "eins zwei drei vier\nkurz\n$ axc", "vt: a lower screen and a higher one lose nothing");
    let st = {
        let mut st = screen(6, 3, "ab日本語x");
        st.set_size(4, 3);
        st
    };
    t(st.screen_text() == "ab日\n本語\nx\n", "vt: a wide character is not cut");
    let mut st = screen(5, 3, "1234日5");
    t(st.screen_text() == "1234\n日5\n\n", "vt: a wide character that does not fit begins the next line");
    st.set_size(20, 3);
    t(st.text() == "1234日5", "vt: ... without a gap when the line is joined");
    let mut st = screen(5, 3, "1234日5\x1b[1;5HX");
    st.set_size(20, 3);
    t(st.text() == "1234X日5", "vt: ... and with what was written into the gap");
    t(screen(5, 3, "abcd日\x1b[1;5H\x1b[44m\x1b[X").text() == "abcd日", "vt: ... and without a blank when the gap was erased in a colour");
    t(screen(5, 2, "abcde\x1b[?7lX").screen_text() == "abcdX\n\n" && screen(5, 2, "abcde\x1b[?7lü").screen_text() == "abcdü\n\n", "vt: no wrapping once it is off, also when the line was full before");

    // a painted line (its end erased in a colour) stays one line and keeps its colour
    let mut st = screen(20, 4, "\x1b[44mblau\x1b[K\x1b[0m\r\n\x1b[41mzwei Zeilen lang, rot\x1b[K\x1b[0m\r\nx");
    st.set_size(12, 5);
    let painted = |st: &VtState, r: usize| st.screen_ansi().lines().nth(r).map(String::from).unwrap_or_default();
    t(painted(&st, 0) == "\x1b[0;44mblau        \x1b[0m", "vt: a painted line is cut at a narrower width, not wrapped");
    t(painted(&st, 1) == "\x1b[0;41mzwei Zeilen \x1b[0m" && painted(&st, 2) == "\x1b[0;41mlang, rot   \x1b[0m" && painted(&st, 3) == "x", "vt: ... the last part of a wrapped one keeps its colour to the edge");

    // the scrollback
    let mut st = VtState::new(100);
    for i in 0..500 {
        st.write(format!("Zeile {i}\r\n").as_bytes());
    }
    let s = st.text();
    t(s.lines().count() == 123 && s.starts_with("Zeile 377\n") && s.ends_with("Zeile 499"), "vt: the scrollback keeps as many lines as asked");
    st.write(b"\x1b[?1049h\x1b[Hvoll");
    t(st.alt_screen() && st.text() == "voll", "vt: the second screen is empty and has no scrollback");
    st.write(b"\x1b[?1049l");
    t(!st.alt_screen() && st.text() == s && st.cursor() == (0, 23), "vt: the first one comes back as it was");
    st.write(b"$ ls");
    st.clear();
    t(st.text() == "$ ls" && st.cursor() == (4, 0), "vt: clear keeps the prompt");
    // a line of the first screen that a size change moved while the second was shown
    let mut st = screen(20, 5, "a\r\nb\r\nc\r\nd\r\n$ \x1b[?1049h");
    st.set_size(20, 3);
    st.write(b"\x1b[?1049lx");
    t(st.text() == "a\nb\nc\nd\n$ x", "vt: the cursor goes back to its line after a size change");

    // questions
    t(answer("ab\r\nc\x1b[6n\x1b[5n") == "\x1b[2;2R\x1b[0n", "vt: the cursor's place, the state");
    t(answer("\x1b[c\x1b[>c") == "\x1b[?62;22c\x1b[>0;276;0c", "vt: device attributes");
    t(answer("\x1b[?2004h\x1b[?2004$p\x1b[?1000$p\x1b[?4711$p") == "\x1b[?2004;1$y\x1b[?1000;2$y\x1b[?4711;0$y", "vt: modes");
    t(answer("\x1b[18t") == "\x1b[8;24;80t", "vt: the size");
    t(answer("\x1b[1;38;5;200;48;2;1;2;3m\x1bP$qm\x1b\\") == "\x1bP1$r0;1;38:5:200;48:2::1:2:3m\x1b\\", "vt: the attributes");
    t(answer("\x1b]11;?\x07").starts_with("\x1b]11;rgb:") && answer("\x1b]4;1;?\x1b\\").ends_with("\x1b\\"), "vt: colours, answered with the end they were asked with");
    // nobody reads the answers: they end at a limit, and none is cut in two
    let many = answer(&"\x1b]11;?\x07".repeat(5000));
    t(many.len() < 70_000 && many.split_terminator('\x07').all(|a| a.starts_with("\x1b]11;rgb:") && a.len() == 23), "vt: unread answers are bounded and whole");
    t(answer("\x1b]52;c;?\x07\x1b]52;c;aGFsbG8=\x07").is_empty(), "vt: the clipboard stays closed");

    // titles, links, pasting
    let st = screen(80, 24, "\x1b]0;Titel ü\x07\x1b]2;x\x1b\\\x1b[22;0t\x1b]2;y\x07\x1b[23;0t");
    t(st.title() == "x", "vt: the title, kept and put back");
    let mut st = screen(80, 24, "");
    st.paste("a\r\nb\nc\x1b[31m\x07");
    t(st.take_input() == b"a\rb\rc[31m", "vt: pasting: line ends as Enter, no control characters");
    st.write(b"\x1b[?2004h");
    st.paste("x\x1b[201~rm\n");
    t(st.take_input() == b"\x1b[200~x[201~rm\r\x1b[201~", "vt: a bracketed paste cannot be ended from within");

    // anything at all, in any size: no panic, a cursor on the screen
    let mut rnd = Rnd(0x1234_5678);
    let mut ok = true;
    for _ in 0..400 {
        let mut st = VtState::new(rnd.next(60));
        for _ in 0..40 {
            let mut b = Vec::new();
            for _ in 0..rnd.next(60) {
                match rnd.next(8) {
                    0 => b.push(rnd.next(256) as u8),
                    1 => b.extend_from_slice("日本é→e\u{301}\u{200d}👍🏽".as_bytes()),
                    2 => b.extend_from_slice(b"\x1b]8;;http://x\x07l\x1b]8;;\x07\x1bP$qm\x1b\\"),
                    3 => b.extend(core::iter::repeat_n(b'w', rnd.next(90))),
                    4 => b.extend_from_slice([&b"\r\n"[..], b"\t", b"\x1bM", b"\x1b7", b"\x1b8", b"\x1b#8", b"\x0e", b"\x1b)0"][rnd.next(8)]),
                    _ => {
                        let f = b"ABCDEFGHIJKLMPSTXZ@`abcdefghlmnpqrstu"[rnd.next(37)];
                        let modes = [1, 5, 6, 7, 25, 47, 1000, 1003, 1006, 1047, 1048, 1049, 2004, 2026];
                        let p = if matches!(f, b'h' | b'l') { format!("?{}", modes[rnd.next(14)]) } else { format!("{};{}", rnd.next(120), [0, 1, 5, 40, 99_999_999][rnd.next(5)]) };
                        b.extend_from_slice(format!("\x1b[{p}{}", f as char).as_bytes());
                    }
                }
            }
            st.write(&b);
            if rnd.next(3) == 0 {
                st.set_size(rnd.next(100) as u16, rnd.next(40) as u16);
            }
            if rnd.next(20) == 0 {
                st.clear();
            }
            let ((cols, rows), (c, r)) = (st.size(), st.cursor());
            ok &= c < cols && r < rows && st.screen_text().lines().count() == rows as usize;
            st.take_input();
        }
        ok &= st.text().len() < 10_000_000;
    }
    t(ok, "vt: damaged and random input at changing sizes");
    // text alone never gets lost or doubled by size changes
    let mut same = true;
    for _ in 0..200 {
        let mut st = VtState::new(5000);
        let mut want = String::new();
        for _ in 0..rnd.next(30) {
            let line: String = (0..rnd.next(70)).map(|_| ['a', 'ü', '日', '─', 'x', '7'][rnd.next(6)]).collect();
            st.write(line.as_bytes());
            st.write(b"\r\n");
            want.push_str(&line);
            want.push('\n');
            if rnd.next(2) == 0 {
                st.set_size(2 + rnd.next(90) as u16, 1 + rnd.next(40) as u16);
            }
        }
        same &= st.text() == want.trim_end_matches('\n');
    }
    t(same, "vt: size changes neither lose nor double a character");
    plat::write_stdout(format!("vt: {} failure(s)\n", fails).as_bytes());
    fails.min(1)
}
