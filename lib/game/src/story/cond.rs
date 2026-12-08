// cond -- conditions: a small expression language over the facts of a story (flags, counters, money, item
// counts, quest states), parsed from one line of text, evaluated against anything that implements Facts
//
//   cond   := or
//   or     := and { ("or" | "||") and }
//   and    := unary { ("and" | "&&") unary }
//   unary  := ("not" | "!") unary | cmp
//   cmp    := sum [ ("==" | "!=" | "<" | "<=" | ">" | ">=") sum ]
//   sum    := prod { ("+" | "-") prod }
//   prod   := neg { "*" neg }
//   neg    := "-" neg | atom
//   atom   := INT | "true" | "false" | "money" | "(" cond ")"
//           | "flag" "(" NAME ")"            a flag is set                          (yes / no)
//           | "counter" "(" NAME ")"         a counter (0 unless set)               (number)
//           | "items" "(" NAME ")"           how many of an item the inventory holds (number)
//           | "has" "(" NAME ")"             items(NAME) >= 1                       (yes / no)
//           | "active" | "done" | "failed" | "started" "(" QUEST ")"   the quest's state (started: any but not
//                                            started)                               (yes / no)
//           | "step" "(" QUEST ")"           the number of the quest's current step from 1 while it is active,
//                                            else 0                                 (number)
//           | "at" "(" QUEST "," STEP ")"    the quest is active at the step of that name (yes / no)
//
// Types are checked while parsing: and, or, not take yes / no; comparisons and + - * take numbers; the whole is
// yes / no.  Money is in the smallest unit (Pfennig: 350 is 3,50 Mark), counters and money are i64, the arithmetic
// saturates.  Errors name line and column; nesting deeper than 32 is refused; nothing panics on any input.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Facts;
use super::quest::QuestState;
use super::text::{Cursor, ParseError, Tok, int_of, lex};

/// how deep parentheses, not and minus may nest
pub const MAX_DEPTH: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    Bool,
    Int,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arith {
    Add,
    Sub,
    Mul,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuestIs {
    Active,
    Done,
    Failed,
    Started,
}

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Bool(bool),
    Int(i64),
    Flag(String),
    Counter(String),
    Money,
    Items(String),
    Has(String),
    Quest(QuestIs, String),
    Step(String),
    At(String, String),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Cmp(Cmp, Box<Expr>, Box<Expr>),
    Arith(Arith, Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
}

/// a condition: true or false for a state of the story
#[derive(Clone, Debug, PartialEq)]
pub struct Cond {
    expr: Expr,
    source: String,
}

/// the names a condition or an effect list refers to (for a validation against what the content defines)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refs {
    pub flags: Vec<String>,
    pub counters: Vec<String>,
    pub items: Vec<String>,
    pub quests: Vec<String>,
    /// (quest, step) of at(...)
    pub steps: Vec<(String, String)>,
    pub timelines: Vec<String>,
}

impl Cond {
    /// a condition from one line of text (all of it)
    pub fn parse(text: &str) -> Result<Cond, ParseError> {
        let lines = lex(text)?;
        match lines.as_slice() {
            [] => Err(ParseError { line: 1, column: 1, message: String::from("expected a condition, found nothing") }),
            [line] => {
                let mut c = Cursor::new(line);
                let cond = parse_cond(&mut c)?;
                c.finish()?;
                Ok(cond)
            }
            [_, second, ..] => Err(ParseError { line: second.number, column: 1, message: String::from("a condition is one line") }),
        }
    }

    /// the condition that is always true
    pub fn always() -> Cond {
        Cond { expr: Expr::Bool(true), source: String::from("true") }
    }

    /// the text it was parsed from (tokens as written, one space apart)
    pub fn source(&self) -> &str {
        &self.source
    }

    /// is it true for these facts
    pub fn eval(&self, facts: &dyn Facts) -> bool {
        truth(&self.expr, facts)
    }

    /// the names it refers to, added to `refs`
    pub fn refs(&self, refs: &mut Refs) {
        collect(&self.expr, refs);
    }
}

/// a condition from the cursor's tokens on (stops before the first token that cannot continue it)
pub(crate) fn parse_cond(c: &mut Cursor<'_>) -> Result<Cond, ParseError> {
    let start = c.i;
    let col = c.column();
    let (expr, ty) = or(c, 0)?;
    if ty != Ty::Bool {
        return Err(ParseError { line: c.number(), column: col, message: String::from("a condition must be yes or no; this is a number (compare it: money >= 350)") });
    }
    let source = c.line.toks[start..c.i].iter().map(|t| spelled(&t.0)).collect::<Vec<_>>().join(" ");
    Ok(Cond { expr, source })
}

fn spelled(t: &Tok) -> String {
    match t {
        Tok::Name(n) | Tok::Num(n) => n.clone(),
        Tok::Str(s) => format!("\"{}\"", s),
        Tok::Key(k) => format!("@{}", k),
        Tok::Sym(s) => String::from(*s),
    }
}

fn deeper(c: &Cursor<'_>, depth: u32) -> Result<u32, ParseError> {
    if depth >= MAX_DEPTH {
        return Err(c.err("the condition nests too deeply"));
    }
    Ok(depth + 1)
}

fn need(c: &Cursor<'_>, col: u32, ty: Ty, want: Ty, what: &str) -> Result<(), ParseError> {
    if ty == want {
        return Ok(());
    }
    let message = match want {
        Ty::Bool => format!("{} needs yes or no here, found a number", what),
        Ty::Int => format!("{} needs a number here, found yes or no", what),
    };
    Err(ParseError { line: c.number(), column: col, message })
}

fn or(c: &mut Cursor<'_>, depth: u32) -> Result<(Expr, Ty), ParseError> {
    let col = c.column();
    let (mut e, ty) = and(c, depth)?;
    let mut first = Some((col, ty));
    while c.is_word("or") || c.is_sym("||") {
        if let Some((col, ty)) = first.take() {
            need(c, col, ty, Ty::Bool, "'or'")?;
        }
        c.next();
        let col = c.column();
        let (r, rt) = and(c, depth)?;
        need(c, col, rt, Ty::Bool, "'or'")?;
        e = Expr::Or(Box::new(e), Box::new(r));
    }
    Ok((e, ty))
}

fn and(c: &mut Cursor<'_>, depth: u32) -> Result<(Expr, Ty), ParseError> {
    let col = c.column();
    let (mut e, ty) = unary(c, depth)?;
    let mut first = Some((col, ty));
    while c.is_word("and") || c.is_sym("&&") {
        if let Some((col, ty)) = first.take() {
            need(c, col, ty, Ty::Bool, "'and'")?;
        }
        c.next();
        let col = c.column();
        let (r, rt) = unary(c, depth)?;
        need(c, col, rt, Ty::Bool, "'and'")?;
        e = Expr::And(Box::new(e), Box::new(r));
    }
    Ok((e, ty))
}

fn unary(c: &mut Cursor<'_>, depth: u32) -> Result<(Expr, Ty), ParseError> {
    if c.is_word("not") || c.is_sym("!") {
        let d = deeper(c, depth)?;
        c.next();
        let col = c.column();
        let (e, ty) = unary(c, d)?;
        need(c, col, ty, Ty::Bool, "'not'")?;
        return Ok((Expr::Not(Box::new(e)), Ty::Bool));
    }
    cmp(c, depth)
}

fn cmp(c: &mut Cursor<'_>, depth: u32) -> Result<(Expr, Ty), ParseError> {
    let col = c.column();
    let (l, lt) = sum(c, depth)?;
    let op = match c.peek() {
        Some(Tok::Sym("==")) => Cmp::Eq,
        Some(Tok::Sym("!=")) => Cmp::Ne,
        Some(Tok::Sym("<")) => Cmp::Lt,
        Some(Tok::Sym("<=")) => Cmp::Le,
        Some(Tok::Sym(">")) => Cmp::Gt,
        Some(Tok::Sym(">=")) => Cmp::Ge,
        Some(Tok::Sym("=")) => return Err(c.err("'=' compares nothing: write '=='")),
        _ => return Ok((l, lt)),
    };
    need(c, col, lt, Ty::Int, "a comparison")?;
    c.next();
    let col = c.column();
    let (r, rt) = sum(c, depth)?;
    need(c, col, rt, Ty::Int, "a comparison")?;
    if matches!(c.peek(), Some(Tok::Sym("==" | "!=" | "<" | "<=" | ">" | ">="))) {
        return Err(c.err("comparisons do not chain: write a < b and b < c"));
    }
    Ok((Expr::Cmp(op, Box::new(l), Box::new(r)), Ty::Bool))
}

fn sum(c: &mut Cursor<'_>, depth: u32) -> Result<(Expr, Ty), ParseError> {
    let col = c.column();
    let (mut e, ty) = prod(c, depth)?;
    let mut first = Some((col, ty));
    loop {
        let op = match c.peek() {
            Some(Tok::Sym("+")) => Arith::Add,
            Some(Tok::Sym("-")) => Arith::Sub,
            _ => return Ok((e, ty)),
        };
        if let Some((col, ty)) = first.take() {
            need(c, col, ty, Ty::Int, "'+' and '-'")?;
        }
        c.next();
        let col = c.column();
        let (r, rt) = prod(c, depth)?;
        need(c, col, rt, Ty::Int, "'+' and '-'")?;
        e = Expr::Arith(op, Box::new(e), Box::new(r));
    }
}

fn prod(c: &mut Cursor<'_>, depth: u32) -> Result<(Expr, Ty), ParseError> {
    let col = c.column();
    let (mut e, ty) = neg(c, depth)?;
    let mut first = Some((col, ty));
    while c.is_sym("*") {
        if let Some((col, ty)) = first.take() {
            need(c, col, ty, Ty::Int, "'*'")?;
        }
        c.next();
        let col = c.column();
        let (r, rt) = neg(c, depth)?;
        need(c, col, rt, Ty::Int, "'*'")?;
        e = Expr::Arith(Arith::Mul, Box::new(e), Box::new(r));
    }
    Ok((e, ty))
}

fn neg(c: &mut Cursor<'_>, depth: u32) -> Result<(Expr, Ty), ParseError> {
    if c.is_sym("-") {
        let d = deeper(c, depth)?;
        c.next();
        // a literal: the most negative number is written as one
        if let Some(Tok::Num(n)) = c.peek() {
            if !n.contains('.') {
                if let Some(v) = neg_int(n) {
                    c.next();
                    return Ok((Expr::Int(v), Ty::Int));
                }
            }
        }
        let col = c.column();
        let (e, ty) = neg(c, d)?;
        need(c, col, ty, Ty::Int, "'-'")?;
        return Ok((Expr::Neg(Box::new(e)), Ty::Int));
    }
    atom(c, depth)
}

/// -digits as an i64 (also i64::MIN)
fn neg_int(digits: &str) -> Option<i64> {
    let mut v: i64 = 0;
    for b in digits.bytes() {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_sub((b - b'0') as i64)?;
    }
    Some(v)
}

fn arg(c: &mut Cursor<'_>, what: &str) -> Result<String, ParseError> {
    c.expect_sym("(")?;
    let n = c.expect_name(what)?;
    c.expect_sym(")")?;
    Ok(n)
}

fn atom(c: &mut Cursor<'_>, depth: u32) -> Result<(Expr, Ty), ParseError> {
    let Some(t) = c.peek() else {
        return Err(c.expected("a condition"));
    };
    match t {
        Tok::Num(n) => {
            if n.contains('.') {
                return Err(c.err("only whole numbers here (money in Pfennig: 350, not 3.50)"));
            }
            let Some(v) = int_of(n) else {
                return Err(c.err("the number is too large"));
            };
            c.next();
            Ok((Expr::Int(v), Ty::Int))
        }
        Tok::Sym("(") => {
            let d = deeper(c, depth)?;
            c.next();
            let r = or(c, d)?;
            c.expect_sym(")")?;
            Ok(r)
        }
        Tok::Name(w) => {
            let has_paren = matches!(c.peek2(), Some(Tok::Sym("(")));
            let word = w.as_str();
            match word {
                "true" | "false" => {
                    c.next();
                    Ok((Expr::Bool(word == "true"), Ty::Bool))
                }
                "money" => {
                    c.next();
                    Ok((Expr::Money, Ty::Int))
                }
                "flag" | "counter" | "items" | "has" | "active" | "done" | "failed" | "started" | "step" | "at" if has_paren => {
                    c.next();
                    Ok(match word {
                        "flag" => (Expr::Flag(arg(c, "a flag's name")?), Ty::Bool),
                        "counter" => (Expr::Counter(arg(c, "a counter's name")?), Ty::Int),
                        "items" => (Expr::Items(arg(c, "an item's name")?), Ty::Int),
                        "has" => (Expr::Has(arg(c, "an item's name")?), Ty::Bool),
                        "active" => (Expr::Quest(QuestIs::Active, arg(c, "a quest's name")?), Ty::Bool),
                        "done" => (Expr::Quest(QuestIs::Done, arg(c, "a quest's name")?), Ty::Bool),
                        "failed" => (Expr::Quest(QuestIs::Failed, arg(c, "a quest's name")?), Ty::Bool),
                        "started" => (Expr::Quest(QuestIs::Started, arg(c, "a quest's name")?), Ty::Bool),
                        "step" => (Expr::Step(arg(c, "a quest's name")?), Ty::Int),
                        _ => {
                            c.expect_sym("(")?;
                            let q = c.expect_name("a quest's name")?;
                            c.expect_sym(",")?;
                            let s = c.expect_name("a step's name")?;
                            c.expect_sym(")")?;
                            (Expr::At(q, s), Ty::Bool)
                        }
                    })
                }
                "flag" | "counter" | "items" | "has" | "active" | "done" | "failed" | "started" | "step" | "at" => {
                    c.next();
                    Err(c.expected("'('"))
                }
                _ => Err(c.err(&format!(
                    "unknown word '{}' (a flag is flag({}), a counter counter({}); known: money true false flag counter items has active done failed started step at)",
                    word, word, word
                ))),
            }
        }
        other => Err(c.err(&format!("expected a condition, found {}", other.describe()))),
    }
}

fn quest_is(s: QuestState, is: QuestIs) -> bool {
    match is {
        QuestIs::Active => matches!(s, QuestState::Active(_)),
        QuestIs::Done => s == QuestState::Done,
        QuestIs::Failed => s == QuestState::Failed,
        QuestIs::Started => s != QuestState::NotStarted,
    }
}

fn truth(e: &Expr, f: &dyn Facts) -> bool {
    match e {
        Expr::Bool(b) => *b,
        Expr::Flag(n) => f.flag(n),
        Expr::Has(n) => f.items(n) >= 1,
        Expr::Quest(is, q) => quest_is(f.quest(q), *is),
        Expr::At(q, s) => f.quest_at(q, s),
        Expr::Not(a) => !truth(a, f),
        Expr::And(a, b) => truth(a, f) && truth(b, f),
        Expr::Or(a, b) => truth(a, f) || truth(b, f),
        Expr::Cmp(op, a, b) => {
            let (x, y) = (number(a, f), number(b, f));
            match op {
                Cmp::Eq => x == y,
                Cmp::Ne => x != y,
                Cmp::Lt => x < y,
                Cmp::Le => x <= y,
                Cmp::Gt => x > y,
                Cmp::Ge => x >= y,
            }
        }
        // numbers are never asked for their truth (the parser checks types)
        _ => false,
    }
}

fn number(e: &Expr, f: &dyn Facts) -> i64 {
    match e {
        Expr::Int(v) => *v,
        Expr::Counter(n) => f.counter(n),
        Expr::Money => f.money(),
        Expr::Items(n) => f.items(n),
        Expr::Step(q) => match f.quest(q) {
            QuestState::Active(i) => i as i64 + 1,
            _ => 0,
        },
        Expr::Neg(a) => number(a, f).saturating_neg(),
        Expr::Arith(op, a, b) => {
            let (x, y) = (number(a, f), number(b, f));
            match op {
                Arith::Add => x.saturating_add(y),
                Arith::Sub => x.saturating_sub(y),
                Arith::Mul => x.saturating_mul(y),
            }
        }
        _ => 0,
    }
}

fn collect(e: &Expr, r: &mut Refs) {
    match e {
        Expr::Flag(n) => r.flags.push(n.clone()),
        Expr::Counter(n) => r.counters.push(n.clone()),
        Expr::Items(n) | Expr::Has(n) => r.items.push(n.clone()),
        Expr::Quest(_, q) | Expr::Step(q) => r.quests.push(q.clone()),
        Expr::At(q, s) => {
            r.quests.push(q.clone());
            r.steps.push((q.clone(), s.clone()));
        }
        Expr::Not(a) | Expr::Neg(a) => collect(a, r),
        Expr::And(a, b) | Expr::Or(a, b) | Expr::Cmp(_, a, b) | Expr::Arith(_, a, b) => {
            collect(a, r);
            collect(b, r);
        }
        Expr::Bool(_) | Expr::Int(_) | Expr::Money => {}
    }
}
