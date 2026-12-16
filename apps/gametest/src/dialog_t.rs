// dialog_t -- the group "dialog": dialogs from text (game::story::dialog) against transcripts written by hand: the
// lines and choices a runner shows for given answers, answers hidden by conditions, refused effects, jumps in a
// circle, a runner saved and read in the middle of a choice, the validation's findings line by line, parse errors
// with line and column, and mutated files (the parser and the runner answer, never panic)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::save::Writer;
use game::story::{ChooseError, Dialog, DialogRunner, DialogStep, Effects, Known, QuestState, Story};

use crate::quest_t;
use crate::{Ctx, Rng};

pub const KESSLER: &str = "# Frau Kessler und ihre Taschenuhr
dialog kessler
speaker kessler \"Frau Kessler\"
speaker du

node start
  kessler: \"Guten Tag! Sind Sie der Großneffe vom alten Brenner?\"
  if done(taschenuhr) -> danke
  if active(taschenuhr) -> wartet
  kessler: \"Meine Taschenuhr steht still.\" @kessler.uhr
  -> frage

node frage
  answer \"Ich sehe sie mir an.\" do start taschenuhr; give taschenuhr -> zusage
  answer \"Was zahlen Sie?\" if not flag(lohn.gefragt) do set lohn.gefragt -> lohn
  answer \"Heute nicht.\" -> end

node lohn
  kessler: \"Acht Mark, wenn sie wieder läuft.\"
  -> frage

node zusage
  kessler: \"Danke! Eine Feder hat der Händler Albrecht.\"
  end

node wartet
  kessler: \"Läuft sie schon?\"
  answer \"Hier ist sie.\" if flag(uhr.repariert) and has(taschenuhr) do take taschenuhr; advance taschenuhr -> danke
  answer \"Noch nicht.\" -> end

node danke
  kessler: \"Sie läuft wieder! Wie schön.\"\n";

pub fn run(c: &mut Ctx) {
    parse(c);
    transcripts(c);
    edges(c);
    validation(c);
    errors(c);
    fuzz(c);
}

/// a step as a line of a transcript
fn show(s: &DialogStep<'_>) -> String {
    match s {
        DialogStep::Line { speaker, name, text } => format!("{}{}: {}", speaker, name.map_or(String::new(), |n| format!(" ({})", n.text)), text.text),
        DialogStep::Choose(a) => format!("? {}", a.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" | ")),
        DialogStep::End => String::from("ENDE"),
        DialogStep::Stuck => String::from("FEST"),
    }
}

/// runs a dialog with the answers given (one per choice), the transcript
fn talk(d: &Dialog, story: &mut Story, answers: &[usize]) -> Vec<String> {
    let mut r = DialogRunner::new();
    let mut out = Vec::new();
    let mut a = answers.iter();
    for _ in 0..100 {
        let s = r.next(d, story);
        out.push(show(&s));
        match s {
            DialogStep::Choose(_) => {
                let Some(&n) = a.next() else { break };
                if let Err(e) = r.choose(d, story, n) {
                    out.push(format!("refused {:?}", e));
                }
            }
            DialogStep::End | DialogStep::Stuck => break,
            DialogStep::Line { .. } => {}
        }
    }
    out
}

fn parse(c: &mut Ctx) {
    let d = Dialog::parse(KESSLER);
    let ok = d.as_ref().is_ok_and(|d| {
        d.id == "kessler"
            && d.speakers.len() == 2
            && d.speaker("kessler").and_then(|s| s.name.as_ref()).is_some_and(|n| n.text == "Frau Kessler")
            && d.speaker("du").is_some_and(|s| s.name.is_none())
            && d.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>() == ["start", "frage", "lohn", "zusage", "wartet", "danke"]
            && d.nodes[0].stmts.len() == 5
            && d.nodes[1].stmts.len() == 3
            && d.node("wartet") == Some(4)
            && d.nodes[0].stmts[3].1 == 10
    });
    c.check(ok, || format!("the dialog: {:?}", d.as_ref().err()));
    let texts: Vec<String> = d.as_ref().map_or(Vec::new(), |d| d.texts().iter().map(|t| String::from(t.key())).collect());
    c.check(texts.len() == 12 && texts[0] == "Frau Kessler" && texts[2] == "kessler.uhr", || format!("texts {:?}", texts));
}

fn transcripts(c: &mut Ctx) {
    let (Ok(d), Some(mut s)) = (Dialog::parse(KESSLER), quest_t::story()) else {
        c.check(false, || String::from("dialog or story"));
        return;
    };
    // first visit: ask about the pay, then accept
    let t = talk(&d, &mut s, &[1, 0]);
    let want = [
        "kessler (Frau Kessler): Guten Tag! Sind Sie der Großneffe vom alten Brenner?",
        "kessler (Frau Kessler): Meine Taschenuhr steht still.",
        "? Ich sehe sie mir an. | Was zahlen Sie? | Heute nicht.",
        "kessler (Frau Kessler): Acht Mark, wenn sie wieder läuft.",
        "? Ich sehe sie mir an. | Heute nicht.",
        "kessler (Frau Kessler): Danke! Eine Feder hat der Händler Albrecht.",
        "ENDE",
    ];
    c.check(t == want, || format!("first visit {:?}", t));
    c.check(s.quest_state("taschenuhr") == QuestState::Active(0) && s.state.inventory.count("taschenuhr") == 1 && s.state.flags.contains("lohn.gefragt"), || String::from("effects of the first visit"));
    // second visit, the quest active, not repaired: one answer
    let t = talk(&d, &mut s, &[0]);
    let want = ["kessler (Frau Kessler): Guten Tag! Sind Sie der Großneffe vom alten Brenner?", "kessler (Frau Kessler): Läuft sie schon?", "? Noch nicht.", "ENDE"];
    c.check(t == want, || format!("second visit {:?}", t));
    // repaired: the watch goes back, the quest moves on
    let _ = s.apply(&Effects::parse("set uhr.repariert").unwrap_or_default());
    let t = talk(&d, &mut s, &[0]);
    let want = [
        "kessler (Frau Kessler): Guten Tag! Sind Sie der Großneffe vom alten Brenner?",
        "kessler (Frau Kessler): Läuft sie schon?",
        "? Hier ist sie. | Noch nicht.",
        "kessler (Frau Kessler): Sie läuft wieder! Wie schön.",
        "ENDE",
    ];
    c.check(t == want && s.quest_state("taschenuhr") == QuestState::Active(1) && s.state.inventory.count("taschenuhr") == 0, || format!("third visit {:?}", t));
    // "Heute nicht." ends at once
    let Some(mut s2) = quest_t::story() else { return };
    let t = talk(&d, &mut s2, &[2]);
    c.check(t.len() == 4 && t[3] == "ENDE" && s2.state == quest_t::story().map(|s| s.state).unwrap_or_default(), || format!("no thanks {:?}", t));
    // a runner saved with the choice open and read back goes on the same way
    let Some(mut s3) = quest_t::story() else { return };
    let mut r = DialogRunner::new();
    let mut steps = Vec::new();
    for _ in 0..3 {
        steps.push(show(&r.next(&d, &mut s3)));
    }
    let mut w = Writer::new();
    r.write(&mut w);
    let back = DialogRunner::read(&mut game::save::Reader::new(&w.buf, *b"TEST"));
    c.check(back == Ok(r) && w.buf.len() == 14 && r.choosing == Some(0), || format!("runner bytes {:?}", w.buf));
    let mut s4 = s3.clone();
    let mut r2 = back.unwrap_or_default();
    let a = r.choose(&d, &mut s3, 0).map(|_| show(&r.next(&d, &mut s3)));
    let b = r2.choose(&d, &mut s4, 0).map(|_| show(&r2.next(&d, &mut s4)));
    c.check(a == b && a.as_deref() == Ok("kessler (Frau Kessler): Danke! Eine Feder hat der Händler Albrecht.") && s3.state == s4.state, || format!("after reading: {:?} {:?}", a, b));
}

fn edges(c: &mut Ctx) {
    let Some(mut s) = quest_t::story() else { return };
    let src = "dialog laden
speaker albrecht \"Händler Albrecht\"
node start
  albrecht: \"Was darf es sein?\"
  answer \"Die Feder, bitte.\" do pay 350; give unruhfeder -> end
  answer \"Nichts.\" -> end\n";
    let Ok(d) = Dialog::parse(src) else {
        c.check(false, || String::from("laden"));
        return;
    };
    let mut r = DialogRunner::new();
    let first = r.next(&d, &mut s);
    let e = r.choose(&d, &mut s, 0);
    c.check(matches!(first, DialogStep::Line { .. }) && e == Err(ChooseError::NotChoosing), || format!("choose on a line: {:?}", e));
    let _ = r.next(&d, &mut s);
    let e = r.choose(&d, &mut s, 0);
    let again = show(&r.next(&d, &mut s));
    c.check(matches!(e, Err(ChooseError::Refused(_))) && again == "? Die Feder, bitte. | Nichts." && s.state.inventory.count("unruhfeder") == 0, || format!("refused: {:?} {}", e, again));
    let e = r.choose(&d, &mut s, 5);
    c.check(e == Err(ChooseError::NoSuchAnswer), || format!("answer 5: {:?}", e));
    let _ = s.apply(&Effects::parse("earn 400").unwrap_or_default());
    let e = r.choose(&d, &mut s, 0);
    let end = show(&r.next(&d, &mut s));
    c.check(e.is_ok() && end == "ENDE" && s.state.wallet.balance == 50 && s.state.inventory.count("unruhfeder") == 1, || format!("paid: {:?} {}", e, end));
    // no answer offered: the node goes on after them; a do that is refused is reported
    let src = "dialog d
speaker a
node start
  answer \"Nie\" if false -> end
  answer \"Auch nie\" if flag(x) -> end
  do pay 5
  a: \"Weiter.\"\n";
    let t = Dialog::parse(src).map(|d| talk(&d, &mut s, &[]));
    let refused = s.take_events().iter().any(|e| matches!(e, game::story::StoryEvent::Refused(_)));
    c.check(t.as_ref().is_ok_and(|t| t == &["a: Weiter.", "ENDE"]) && !refused, || format!("past the answers {:?}", t));
    let _ = s.apply(&Effects::parse("charge 1000").unwrap_or_default());
    s.take_events();
    let _ = Dialog::parse(src).map(|d| talk(&d, &mut s, &[]));
    let ev = s.take_events();
    c.check(ev.len() == 1 && matches!(&ev[0], game::story::StoryEvent::Refused(e) if e.index == 0), || format!("a refused do: {:?}", ev));
    // lines said only when their condition holds
    let src = "dialog d\nspeaker a\nnode start\n  a: \"Mit Feder.\" if has(unruhfeder)\n  a: \"Ohne Geld.\" if money < 0\n  a: \"Immer.\"\n";
    let t = Dialog::parse(src).map(|d| talk(&d, &mut s, &[]));
    c.check(t.as_ref().is_ok_and(|t| t == &["a: Mit Feder.", "a: Ohne Geld.", "a: Immer.", "ENDE"]), || format!("conditional lines {:?}", t));
    let Some(mut s5) = quest_t::story() else { return };
    let t = Dialog::parse(src).map(|d| talk(&d, &mut s5, &[]));
    c.check(t.as_ref().is_ok_and(|t| t == &["a: Immer.", "ENDE"]), || format!("conditional lines, none holds {:?}", t));
    // jumps in a circle: stuck after STEP_LIMIT statements
    let t = Dialog::parse("dialog d\nnode a\n  -> b\nnode b\n  -> a\n").map(|d| talk(&d, &mut s, &[]));
    c.check(t.as_ref().is_ok_and(|t| t == &["FEST"]), || format!("circle {:?}", t));
    // indices past the dialog (a runner read from bytes of another dialog) just end it
    let mut r = DialogRunner { node: 99, pc: 7, choosing: Some(3), ended: false };
    let e = show(&r.next(&d, &mut s));
    let mut r2 = DialogRunner { node: 0, pc: 77, choosing: None, ended: false };
    let e2 = show(&r2.next(&d, &mut s));
    let mut r3 = DialogRunner { node: 0, pc: 0, choosing: Some(99), ended: false };
    let e3 = show(&r3.next(&d, &mut s));
    c.check(e == "ENDE" && e2 == "ENDE" && e3 == "ENDE", || format!("past the end: {} {} {}", e, e2, e3));
    // an empty dialog
    let t = Dialog::parse("dialog leer").map(|d| (talk(&d, &mut s, &[]), d.problems(&Known::new())));
    c.check(t.as_ref().is_ok_and(|(t, p)| t == &["ENDE"] && p.len() == 1 && p[0].message.contains("no node")), || format!("empty {:?}", t));
}

fn validation(c: &mut Ctx) {
    let src = "dialog test
speaker a
node start
  a: \"Hallo\"
  b: \"Wer bin ich?\"
  answer \"Los\" -> weiter
  answer \"Kaufen\" do give brot -> end
  -> start
  a: \"Nie gesagt\"
node einsam
  a: \"x\" @k1
  a: \"y\" @k1
  if at(taschenuhr, nirgends) -> end
  do play intro\n";
    let (Ok(d), Some(story)) = (Dialog::parse(src), quest_t::story()) else {
        c.check(false, || String::from("validation dialog"));
        return;
    };
    let known = Known::of(&story).with_timelines(&["abschluss"]);
    let p: Vec<(u32, String)> = d.problems(&known).into_iter().map(|p| (p.line, p.message)).collect();
    let want: [(u32, &str); 8] = [
        (5, "the speaker 'b' is not declared"),
        (6, "a jump to the unknown node 'weiter'"),
        (7, "unknown item 'brot'"),
        (9, "nothing reaches this statement"),
        (10, "no jump reaches the node 'einsam'"),
        (12, "the key @k1 names another text in line 11"),
        (13, "the quest 'taschenuhr' has no step 'nirgends'"),
        (14, "unknown timeline 'intro'"),
    ];
    let ok = p.len() == want.len() && p.iter().zip(want.iter()).all(|(a, b)| a.0 == b.0 && a.1.contains(b.1));
    c.check(ok, || format!("problems {:?}", p));
    // the example has none
    let p = Dialog::parse(KESSLER).map(|d| d.problems(&known));
    c.check(p.as_ref().is_ok_and(|p| p.is_empty()), || format!("the example's problems {:?}", p));
    // without a Known nothing of the content is checked
    let p = d.problems(&Known::new());
    c.check(p.len() == 5, || format!("unchecked content: {:?}", p));
}

fn errors(c: &mut Ctx) {
    let cases: &[(&str, u32, u32, &str)] = &[
        ("", 1, 1, "an empty file"),
        ("node a", 1, 1, "expected 'dialog'"),
        ("dialog d e", 1, 10, "expected the end of the line"),
        ("dialog d\n  a: \"x\"", 2, 3, "expected 'speaker' or 'node'"),
        ("dialog d\nnode a\nnode a", 3, 6, "defined twice"),
        ("dialog d\nnode end", 2, 6, "'end' is no name"),
        ("dialog d\nspeaker a\nspeaker a", 3, 9, "declared twice"),
        ("dialog d\nnode a\n  answer \"x\" -> ", 3, 17, "expected a node's name or end"),
        ("dialog d\nnode a\n  if flag(x)", 3, 13, "expected '->', 'do' or 'end' after the condition"),
        ("dialog d\nnode a\n  sag \"x\"", 3, 3, "expected a statement"),
        ("dialog d\nnode a\nspeaker x", 3, 1, "speakers come before the first node"),
        ("dialog d\nnode a\n  a: x", 3, 6, "expected the line's text in quotes"),
        ("dialog d\nnode a\n  a: \"x\" if money", 3, 13, "must be yes or no"),
        ("dialog d\nnode a\n  answer \"x\" do pay", 3, 20, "expected an amount in Pfennig"),
        ("dialog d\nnode a\n  a: \"x\" @", 3, 10, "@ needs a key"),
    ];
    let mut bad = Vec::new();
    for (src, line, col, msg) in cases {
        match Dialog::parse(src) {
            Ok(_) => bad.push(format!("{:?} parsed", src)),
            Err(e) => {
                if e.line != *line || e.column != *col || !e.message.contains(msg) {
                    bad.push(format!("{:?}: {}", src, e));
                }
            }
        }
    }
    c.check(bad.is_empty(), || format!("dialog errors: {:?}", bad));
}

/// a mutation of the file: characters dropped, doubled, replaced; lines swapped
pub fn mutate(src: &str, r: &mut Rng) -> String {
    let mut chars: Vec<char> = src.chars().collect();
    for _ in 0..1 + r.below(6) {
        if chars.is_empty() {
            break;
        }
        let i = r.below(chars.len());
        match r.below(5) {
            0 => {
                chars.remove(i);
            }
            1 => {
                let ch = chars[i];
                chars.insert(i, ch);
            }
            2 => chars[i] = ['"', '\n', '(', ')', '-', '>', '@', '#', ';', ' ', 'x', '1', ':', '.', 'ä'][r.below(15)],
            3 => {
                let j = r.below(chars.len());
                chars.swap(i, j);
            }
            _ => {
                let n = r.below(40).min(chars.len() - i);
                chars.drain(i..i + n);
            }
        }
    }
    let s: String = chars.into_iter().collect();
    if r.below(4) == 0 {
        let mut lines: Vec<&str> = s.split('\n').collect();
        if lines.len() > 2 {
            let (a, b) = (r.below(lines.len()), r.below(lines.len()));
            lines.swap(a, b);
        }
        return lines.join("\n");
    }
    s
}

fn fuzz(c: &mut Ctx) {
    let mut r = Rng::new(31);
    let (mut ok, mut err, mut steps) = (0u32, 0u32, 0u32);
    let known = quest_t::story().map(|s| Known::of(&s)).unwrap_or_default();
    for _ in 0..c.n(5000) {
        let src = mutate(KESSLER, &mut r);
        match Dialog::parse(&src) {
            Ok(d) => {
                ok += 1;
                let _ = d.problems(&known);
                let Some(mut s) = quest_t::story() else { continue };
                let _ = s.apply(&Effects::parse("earn 1000").unwrap_or_default());
                let mut run = DialogRunner::new();
                for _ in 0..50 {
                    steps += 1;
                    match run.next(&d, &mut s) {
                        DialogStep::Choose(a) => {
                            let n = r.below(a.len() + 1);
                            let _ = run.choose(&d, &mut s, n);
                        }
                        DialogStep::End | DialogStep::Stuck => break,
                        DialogStep::Line { .. } => {}
                    }
                }
            }
            Err(e) => {
                err += 1;
                if e.line == 0 || e.column == 0 || e.line as usize > src.split('\n').count() {
                    c.check(false, || format!("an error outside the file: {}", e));
                }
            }
        }
    }
    c.check(ok > 0 && err > 0, || format!("mutated dialogs: {} parsed, {} refused", ok, err));
    let _ = steps;
}
