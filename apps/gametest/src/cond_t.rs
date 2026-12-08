// cond_t -- the group "cond": conditions and effects as text (game::story::cond, effect) against references of
// its own: hand-computed values over a fixed set of facts, errors with their line and column, random expressions
// printed with as few parentheses as the precedence allows and evaluated by a tree walker written here, random
// lines and every prefix of valid ones (the parser must answer, never panic)

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use game::story::{Cond, CounterOp, Effect, Effects, Facts, QuestState};

use crate::{Ctx, Rng};

/// the facts of the tests: a few of each kind
pub struct F {
    pub flags: Vec<&'static str>,
    pub counters: Vec<(&'static str, i64)>,
    pub money: i64,
    pub items: Vec<(&'static str, i64)>,
    /// (quest, state, its steps)
    pub quests: Vec<(&'static str, QuestState, &'static [&'static str])>,
}

impl Facts for F {
    fn flag(&self, name: &str) -> bool {
        self.flags.contains(&name)
    }
    fn counter(&self, name: &str) -> i64 {
        self.counters.iter().find(|c| c.0 == name).map_or(0, |c| c.1)
    }
    fn money(&self) -> i64 {
        self.money
    }
    fn items(&self, item: &str) -> i64 {
        self.items.iter().find(|c| c.0 == item).map_or(0, |c| c.1)
    }
    fn quest(&self, quest: &str) -> QuestState {
        self.quests.iter().find(|q| q.0 == quest).map_or(QuestState::NotStarted, |q| q.1)
    }
    fn quest_at(&self, quest: &str, step: &str) -> bool {
        match self.quests.iter().find(|q| q.0 == quest) {
            Some((_, QuestState::Active(i), steps)) => steps.get(*i as usize) == Some(&step),
            _ => false,
        }
    }
}

fn fixed() -> F {
    F {
        flags: alloc::vec!["tür.offen", "laterne.an"],
        counters: alloc::vec![("besuche", 3), ("schulden", -20)],
        money: 350,
        items: alloc::vec![("zahnrad", 4), ("unruhfeder", 0)],
        quests: alloc::vec![
            ("taschenuhr", QuestState::Active(1), &["feder", "reparieren", "zurück"]),
            ("brief", QuestState::Done, &["holen"]),
            ("fest", QuestState::NotStarted, &["hin"]),
            ("streit", QuestState::Failed, &["reden"]),
        ],
    }
}

pub fn run(c: &mut Ctx) {
    hand(c);
    errors(c);
    random(c);
    fuzz(c);
    effects(c);
}

fn hand(c: &mut Ctx) {
    let f = fixed();
    let cases: &[(&str, bool)] = &[
        ("flag(tür.offen)", true),
        ("flag(tür.zu)", false),
        ("not flag(tür.zu)", true),
        ("!flag(tür.offen)", false),
        ("money >= 350", true),
        ("money > 350", false),
        ("money == 350", true),
        ("money != 350", false),
        ("money < 351", true),
        ("money <= 349", false),
        ("money >= 3 * 100 + 50", true),
        ("counter(besuche) == 3", true),
        ("counter(unbekannt) == 0", true),
        ("counter(schulden) < 0", true),
        ("-counter(schulden) == 20", true),
        ("items(zahnrad) * 2 + 1 == 9", true),
        ("1 + 2 * 3 == 7", true),
        ("(1 + 2) * 3 == 9", true),
        ("10 - 3 - 2 == 5", true),
        ("2 - -3 == 5", true),
        ("- - 4 == 4", true),
        ("has(zahnrad)", true),
        ("has(unruhfeder)", false),
        ("has(nichts)", false),
        ("active(taschenuhr)", true),
        ("active(brief)", false),
        ("done(brief)", true),
        ("failed(streit)", true),
        ("started(fest)", false),
        ("started(brief)", true),
        ("started(streit)", true),
        ("started(unbekannt)", false),
        ("step(taschenuhr) == 2", true),
        ("step(brief) == 0", true),
        ("at(taschenuhr, reparieren)", true),
        ("at(taschenuhr, feder)", false),
        ("at(brief, holen)", false),
        ("true and false or true", true),
        ("true or false and false", true),
        ("false and true or false", false),
        ("not true or true", true),
        ("not (true or true)", false),
        ("not not true", true),
        ("flag(laterne.an) && counter(besuche) > 2 || money < 0", true),
        ("flag(laterne.an) and (counter(besuche) > 3 or money < 0)", false),
        ("9223372036854775807 + 1 > 0", true),
        ("-9223372036854775808 < 0", true),
        ("-9223372036854775808 - 1 == -9223372036854775808", true),
        ("3000000000 * 4000000000 == 9223372036854775807", true),
        ("  money>=350&&!flag(x)  # ein Kommentar", true),
    ];
    let mut bad = Vec::new();
    for (src, want) in cases {
        match Cond::parse(src) {
            Ok(cond) => {
                if cond.eval(&f) != *want {
                    bad.push(format!("{} gave {}", src, !want));
                }
            }
            Err(e) => bad.push(format!("{}: {}", src, e)),
        }
    }
    c.check(bad.is_empty(), || format!("hand-computed conditions: {:?}", bad));
    // the source is the tokens one space apart
    let s = Cond::parse("money>=350&&!flag(x)").map(|c| String::from(c.source()));
    c.check(s.as_deref() == Ok("money >= 350 && ! flag ( x )"), || format!("source {:?}", s));
    // refs
    let cond = Cond::parse("flag(a) and counter(b) > items(c) or at(q, s) or has(d) and done(r)");
    let mut refs = game::story::Refs::default();
    if let Ok(cond) = &cond {
        cond.refs(&mut refs);
    }
    let ok = refs.flags == ["a"] && refs.counters == ["b"] && refs.items == ["c", "d"] && refs.quests == ["q", "r"] && refs.steps == [(String::from("q"), String::from("s"))];
    c.check(ok, || format!("refs {:?}", refs));
}

fn errors(c: &mut Ctx) {
    let deep_ok = format!("{}true{}", "(".repeat(32), ")".repeat(32));
    let deep_bad = format!("{}true{}", "(".repeat(33), ")".repeat(33));
    let nots = format!("{}true", "not ".repeat(33));
    // (text, line, column, a part of the message)
    let cases: &[(&str, u32, u32, &str)] = &[
        ("money >= ", 1, 10, "expected a condition, found the end of the line"),
        ("flag(x) and 5", 1, 13, "'and' needs yes or no here, found a number"),
        ("5 or flag(x)", 1, 1, "'or' needs yes or no here, found a number"),
        ("money", 1, 1, "a condition must be yes or no"),
        ("money + flag(x) > 1", 1, 9, "'+' and '-' needs a number here, found yes or no"),
        ("not money", 1, 5, "'not' needs yes or no here, found a number"),
        ("tür.offen", 1, 1, "unknown word 'tür.offen'"),
        ("flag(x", 1, 7, "expected ')', found the end of the line"),
        ("flag x", 1, 6, "expected '(', found 'x'"),
        ("money = 5", 1, 7, "'=' compares nothing"),
        ("1 < 2 < 3", 1, 7, "comparisons do not chain"),
        ("3.50 > 2", 1, 1, "only whole numbers"),
        ("99999999999999999999 > 1", 1, 1, "too large"),
        ("money >= 5 $", 1, 12, "unexpected character '$'"),
        ("flag(\"x\")", 1, 6, "expected a flag's name, found a text in quotes"),
        ("at(q)", 1, 5, "expected ','"),
        ("money >= 5 money", 1, 12, "expected the end of the line, found 'money'"),
        ("", 1, 1, "found nothing"),
        ("flag(a)\nflag(b)", 2, 1, "a condition is one line"),
        ("\"offen", 1, 1, "not closed"),
        ("flag(a) and 12ab", 1, 13, "a number runs into letters"),
        ("@", 1, 1, "@ needs a key"),
        (&deep_bad, 1, 33, "nests too deeply"),
        (&nots, 1, 129, "nests too deeply"),
    ];
    let mut bad = Vec::new();
    for (src, line, col, msg) in cases {
        match Cond::parse(src) {
            Ok(_) => bad.push(format!("{:?} parsed", src)),
            Err(e) => {
                if e.line != *line || e.column != *col || !e.message.contains(msg) {
                    bad.push(format!("{:?}: {} (expected line {}, column {}, '{}')", src, e, line, col, msg));
                }
            }
        }
    }
    c.check(bad.is_empty(), || format!("errors: {:?}", bad));
    c.check(Cond::parse(&deep_ok).is_ok_and(|x| x.eval(&fixed())), || String::from("32 parentheses deep"));
    // columns count characters, not bytes: ü is one
    let e = Cond::parse("flag(ü) and übel");
    c.check(matches!(&e, Err(e) if e.column == 13), || format!("column after umlauts: {:?}", e));
}

// ---------------------------------------------------------------- random expressions against a tree walker

#[derive(Clone)]
enum B {
    Lit(bool),
    Flag(usize),
    Has(usize),
    Quest(usize, usize),
    At(usize, usize),
    Not(Box<B>),
    And(Box<B>, Box<B>),
    Or(Box<B>, Box<B>),
    Cmp(usize, Box<I>, Box<I>),
}

#[derive(Clone)]
enum I {
    Lit(i64),
    Counter(usize),
    Money,
    Items(usize),
    Step(usize),
    Add(Box<I>, Box<I>),
    Sub(Box<I>, Box<I>),
    Mul(Box<I>, Box<I>),
    Neg(Box<I>),
}

const FLAGS: [&str; 4] = ["tür.offen", "laterne.an", "uhr.repariert", "x"];
const COUNTERS: [&str; 3] = ["besuche", "schulden", "leer"];
const ITEMS: [&str; 3] = ["zahnrad", "unruhfeder", "nichts"];
const QUESTS: [&str; 4] = ["taschenuhr", "brief", "fest", "streit"];
const STEPS: [&str; 3] = ["feder", "reparieren", "zurück"];
const QFUN: [&str; 4] = ["active", "done", "failed", "started"];
const CMP: [&str; 6] = ["==", "!=", "<", "<=", ">", ">="];

fn gen_b(r: &mut Rng, depth: u32) -> B {
    let leaf = depth == 0 || r.below(3) == 0;
    if leaf {
        return match r.below(5) {
            0 => B::Lit(r.below(2) == 0),
            1 => B::Flag(r.below(FLAGS.len())),
            2 => B::Has(r.below(ITEMS.len())),
            3 => B::Quest(r.below(4), r.below(QUESTS.len())),
            _ => B::At(r.below(QUESTS.len()), r.below(STEPS.len())),
        };
    }
    match r.below(4) {
        0 => B::Not(Box::new(gen_b(r, depth - 1))),
        1 => B::And(Box::new(gen_b(r, depth - 1)), Box::new(gen_b(r, depth - 1))),
        2 => B::Or(Box::new(gen_b(r, depth - 1)), Box::new(gen_b(r, depth - 1))),
        _ => B::Cmp(r.below(6), Box::new(gen_i(r, depth - 1)), Box::new(gen_i(r, depth - 1))),
    }
}

fn gen_i(r: &mut Rng, depth: u32) -> I {
    let leaf = depth == 0 || r.below(3) == 0;
    if leaf {
        return match r.below(6) {
            0 | 1 => I::Lit(r.below(201) as i64 - 100),
            2 => I::Counter(r.below(COUNTERS.len())),
            3 => I::Money,
            4 => I::Items(r.below(ITEMS.len())),
            _ => I::Step(r.below(QUESTS.len())),
        };
    }
    match r.below(4) {
        0 => I::Add(Box::new(gen_i(r, depth - 1)), Box::new(gen_i(r, depth - 1))),
        1 => I::Sub(Box::new(gen_i(r, depth - 1)), Box::new(gen_i(r, depth - 1))),
        2 => I::Mul(Box::new(gen_i(r, depth - 1)), Box::new(gen_i(r, depth - 1))),
        _ => I::Neg(Box::new(gen_i(r, depth - 1))),
    }
}

// precedence: or 1, and 2, not 3, comparison 4, + - 5, * 6, unary - 7, atoms 9
fn print_b(b: &B, min: u32, r: &mut Rng, out: &mut String) {
    let (prec, open) = match b {
        B::Or(..) => (1, true),
        B::And(..) => (2, true),
        B::Not(_) => (3, true),
        B::Cmp(..) => (4, true),
        _ => (9, false),
    };
    let paren = open && prec < min || open && r.below(8) == 0;
    if paren {
        out.push('(');
    }
    match b {
        B::Lit(v) => out.push_str(if *v { "true" } else { "false" }),
        B::Flag(i) => out.push_str(&format!("flag({})", FLAGS[*i])),
        B::Has(i) => out.push_str(&format!("has({})", ITEMS[*i])),
        B::Quest(k, q) => out.push_str(&format!("{}({})", QFUN[*k], QUESTS[*q])),
        B::At(q, s) => out.push_str(&format!("at({}, {})", QUESTS[*q], STEPS[*s])),
        B::Not(a) => {
            out.push_str(if r.below(2) == 0 { "not " } else { "!" });
            print_b(a, 3, r, out);
        }
        B::And(a, b2) | B::Or(a, b2) => {
            let and = matches!(b, B::And(..));
            print_b(a, prec, r, out);
            out.push_str(match (and, r.below(2)) {
                (true, 0) => " and ",
                (true, _) => " && ",
                (false, 0) => " or ",
                _ => " || ",
            });
            print_b(b2, prec + 1, r, out);
        }
        B::Cmp(op, a, b2) => {
            print_i(a, 5, r, out);
            out.push(' ');
            out.push_str(CMP[*op]);
            out.push(' ');
            print_i(b2, 5, r, out);
        }
    }
    if paren {
        out.push(')');
    }
}

fn print_i(i: &I, min: u32, r: &mut Rng, out: &mut String) {
    let prec = match i {
        I::Add(..) | I::Sub(..) => 5,
        I::Mul(..) => 6,
        I::Neg(_) => 7,
        I::Lit(v) if *v < 0 => 7,
        _ => 9,
    };
    let paren = prec < min || prec < 9 && r.below(8) == 0;
    if paren {
        out.push('(');
    }
    match i {
        I::Lit(v) => out.push_str(&v.to_string()),
        I::Counter(k) => out.push_str(&format!("counter({})", COUNTERS[*k])),
        I::Money => out.push_str("money"),
        I::Items(k) => out.push_str(&format!("items({})", ITEMS[*k])),
        I::Step(q) => out.push_str(&format!("step({})", QUESTS[*q])),
        I::Add(a, b) | I::Sub(a, b) | I::Mul(a, b) => {
            print_i(a, prec, r, out);
            out.push_str(match i {
                I::Add(..) => " + ",
                I::Sub(..) => " - ",
                _ => " * ",
            });
            print_i(b, prec + 1, r, out);
        }
        I::Neg(a) => {
            out.push_str("- ");
            print_i(a, 7, r, out);
        }
    }
    if paren {
        out.push(')');
    }
}

fn eval_b(b: &B, f: &F) -> bool {
    match b {
        B::Lit(v) => *v,
        B::Flag(i) => f.flags.contains(&FLAGS[*i]),
        B::Has(i) => f.items.iter().any(|x| x.0 == ITEMS[*i] && x.1 >= 1),
        B::Quest(k, q) => {
            let s = f.quests.iter().find(|x| x.0 == QUESTS[*q]).map_or(QuestState::NotStarted, |x| x.1);
            match k {
                0 => matches!(s, QuestState::Active(_)),
                1 => s == QuestState::Done,
                2 => s == QuestState::Failed,
                _ => s != QuestState::NotStarted,
            }
        }
        B::At(q, s) => f.quests.iter().any(|x| x.0 == QUESTS[*q] && matches!(x.1, QuestState::Active(i) if x.2.get(i as usize) == Some(&STEPS[*s]))),
        B::Not(a) => !eval_b(a, f),
        B::And(a, b2) => eval_b(a, f) && eval_b(b2, f),
        B::Or(a, b2) => eval_b(a, f) || eval_b(b2, f),
        B::Cmp(op, a, b2) => {
            let (x, y) = (eval_i(a, f), eval_i(b2, f));
            [x == y, x != y, x < y, x <= y, x > y, x >= y][*op]
        }
    }
}

fn eval_i(i: &I, f: &F) -> i64 {
    match i {
        I::Lit(v) => *v,
        I::Counter(k) => f.counters.iter().find(|x| x.0 == COUNTERS[*k]).map_or(0, |x| x.1),
        I::Money => f.money,
        I::Items(k) => f.items.iter().find(|x| x.0 == ITEMS[*k]).map_or(0, |x| x.1),
        I::Step(q) => match f.quests.iter().find(|x| x.0 == QUESTS[*q]).map(|x| x.1) {
            Some(QuestState::Active(s)) => s as i64 + 1,
            _ => 0,
        },
        I::Add(a, b) => eval_i(a, f).saturating_add(eval_i(b, f)),
        I::Sub(a, b) => eval_i(a, f).saturating_sub(eval_i(b, f)),
        I::Mul(a, b) => eval_i(a, f).saturating_mul(eval_i(b, f)),
        I::Neg(a) => eval_i(a, f).saturating_neg(),
    }
}

fn random_facts(r: &mut Rng) -> F {
    let mut f = fixed();
    f.flags.retain(|_| r.below(2) == 0);
    if r.below(2) == 0 {
        f.flags.push("uhr.repariert");
    }
    f.counters = alloc::vec![("besuche", r.below(2001) as i64 - 1000), ("schulden", r.below(2001) as i64 - 1000)];
    f.money = r.below(100_001) as i64 - 50_000;
    f.items = alloc::vec![("zahnrad", r.below(5) as i64), ("unruhfeder", r.below(2) as i64)];
    let states = [QuestState::NotStarted, QuestState::Active(0), QuestState::Active(1), QuestState::Active(2), QuestState::Done, QuestState::Failed];
    for q in &mut f.quests {
        q.1 = states[r.below(states.len())];
    }
    f
}

fn random(c: &mut Ctx) {
    let mut r = Rng::new(41);
    let n = c.n(20_000);
    let (mut bad, mut first, mut longest, mut trues) = (0, None, 0usize, 0);
    let worlds: Vec<F> = (0..4).map(|_| random_facts(&mut r)).collect();
    for _ in 0..n {
        let depth = 1 + r.below(5) as u32;
        let b = gen_b(&mut r, depth);
        let mut s = String::new();
        print_b(&b, 0, &mut r, &mut s);
        longest = longest.max(s.len());
        match Cond::parse(&s) {
            Ok(cond) => {
                for f in &worlds {
                    let (got, want) = (cond.eval(f), eval_b(&b, f));
                    trues += want as u32;
                    if got != want {
                        bad += 1;
                        first.get_or_insert_with(|| format!("{} gave {}, the tree walker {}", s, got, want));
                    }
                }
            }
            Err(e) => {
                bad += 1;
                first.get_or_insert_with(|| format!("{}: {}", s, e));
            }
        }
    }
    c.check(bad == 0, || format!("{} of {} random conditions differ from the tree walker; first: {:?}", bad, n, first));
    c.check(trues > 0 && trues < 4 * n as u32, || format!("random conditions all the same: {} true", trues));
    let _ = longest;
}

// ---------------------------------------------------------------- the parser answers whatever comes

const SOUP: [&str; 40] = [
    "flag", "(", ")", "money", "not", "and", "or", "&&", "||", "!", "==", "!=", "<", "<=", ">", ">=", "=", "+", "-", "*", "1", "99999999999999999999", "3.5",
    "\"", "\"text\"", "@", "@key", "#", "ü", "x", ",", ";", "->", "at", "step", "true", " ", "\t", "\u{feff}", "\n",
];

fn fuzz(c: &mut Ctx) {
    let mut r = Rng::new(7);
    let n = c.n(20_000);
    let (mut ok, mut err) = (0u32, 0u32);
    let f = fixed();
    for _ in 0..n {
        let mut s = String::new();
        for _ in 0..1 + r.below(16) {
            if r.below(10) == 0 {
                // a random character, also outside ASCII
                let ch = char::from_u32(r.below(0x3000) as u32).unwrap_or('?');
                s.push(ch);
            } else {
                s.push_str(SOUP[r.below(SOUP.len())]);
            }
        }
        match Cond::parse(&s) {
            Ok(cond) => {
                ok += 1;
                let _ = cond.eval(&f);
            }
            Err(e) => {
                err += 1;
                let lines = s.split('\n').count() as u32;
                if e.line == 0 || e.line > lines || e.column == 0 {
                    c.check(false, || format!("{:?}: an error outside the text: {}", s, e));
                }
            }
        }
    }
    // every prefix of valid conditions: an answer for each (most of them errors)
    let mut prefixes = 0u32;
    let mut g = Rng::new(9);
    for _ in 0..c.n(400) {
        let b = gen_b(&mut g, 4);
        let mut s = String::new();
        print_b(&b, 0, &mut g, &mut s);
        for (i, _) in s.char_indices() {
            let _ = Cond::parse(&s[..i]).map(|x| x.eval(&f));
            prefixes += 1;
        }
    }
    c.check(ok + err == n as u32 && err > 0, || format!("random lines: {} parsed, {} refused", ok, err));
    c.check(prefixes > 0, || String::from("no prefixes"));
}

fn effects(c: &mut Ctx) {
    use Effect::*;
    let e = Effects::parse("set tür.offen; clear laterne.an; counter besuche += 2; counter schulden -= 5; counter x = -7; give zahnrad 3; take unruhfeder; earn 500; pay 350; charge 20; start taschenuhr; advance taschenuhr; finish brief; fail streit; play ankunft; event glocke");
    let want = alloc::vec![
        Set(String::from("tür.offen")),
        Clear(String::from("laterne.an")),
        Counter(String::from("besuche"), CounterOp::Add, 2),
        Counter(String::from("schulden"), CounterOp::Add, -5),
        Counter(String::from("x"), CounterOp::Set, -7),
        Give(String::from("zahnrad"), 3),
        Take(String::from("unruhfeder"), 1),
        Earn(500),
        Pay(350),
        Charge(20),
        Start(String::from("taschenuhr")),
        Advance(String::from("taschenuhr")),
        Finish(String::from("brief")),
        Fail(String::from("streit")),
        Play(String::from("ankunft")),
        Event(String::from("glocke")),
    ];
    c.check(e.as_ref().map(|e| &e.list) == Ok(&want), || format!("effects {:?}", e));
    let cases: &[(&str, u32, &str)] = &[
        ("give", 5, "expected an item's name"),
        ("give zahnrad 0", 14, "within 1 and 1000000"),
        ("pay -5", 5, "within 0 and 1000000000000"),
        ("pay 3.50", 5, "expected an amount in Pfennig"),
        ("counter x 5", 11, "expected '=', '+=' or '-='"),
        ("kaufe zahnrad", 1, "unknown effect 'kaufe'"),
        ("set a; ", 8, "expected an effect"),
        ("set a set b", 7, "expected the end of the line"),
    ];
    let mut bad = Vec::new();
    for (src, col, msg) in cases {
        match Effects::parse(src) {
            Ok(_) => bad.push(format!("{:?} parsed", src)),
            Err(e) => {
                if e.column != *col || !e.message.contains(msg) {
                    bad.push(format!("{:?}: {}", src, e));
                }
            }
        }
    }
    c.check(bad.is_empty(), || format!("effect errors: {:?}", bad));
}
