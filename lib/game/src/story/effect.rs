// effect -- what dialogs, quests and timelines do to a story: a list of effects, parsed from text, applied by
// Story::apply all or nothing
//
//   effects := effect { ";" effect }
//   effect  := "set" FLAG | "clear" FLAG                      a flag on, off
//            | "counter" NAME ("=" | "+=" | "-=") INT          a counter set, raised, lowered (saturating)
//            | "give" ITEM [N] | "take" ITEM [N]               items into the inventory (refused without room) and
//                                                              out of it (refused with fewer); N from 1, default 1
//            | "earn" AMOUNT | "pay" AMOUNT | "charge" AMOUNT   money in Pfennig: earn adds; pay takes and is refused
//                                                              where the balance would fall below the wallet's
//                                                              credit; charge takes even into debt
//            | "start" QUEST | "advance" QUEST | "finish" QUEST | "fail" QUEST
//                                                              start (nothing when it was started before); the
//                                                              current step done, on to the next (the last: the
//                                                              quest is done); done at once with its reward; failed
//            | "play" TIMELINE | "event" NAME                  for the app: a timeline to start, an event of its own
//
// The list ends at the end of the line or before a token that cannot continue it (-> in a dialog, if, ...).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::cond::Refs;
use super::text::{Cursor, ParseError, lex};

/// the largest amount of money an effect names (10^12 Pfennig); balances saturate at MONEY_MAX
pub const AMOUNT_MAX: i64 = 1_000_000_000_000;

/// the largest number of items an effect names
pub const COUNT_MAX: i64 = 1_000_000;

/// how a counter changes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterOp {
    Set,
    Add,
}

/// one effect
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// a flag on
    Set(String),
    /// a flag off
    Clear(String),
    /// a counter: set to the value, or the value added (negative: subtracted)
    Counter(String, CounterOp, i64),
    /// items into the inventory
    Give(String, u32),
    /// items out of the inventory
    Take(String, u32),
    /// money in (Pfennig)
    Earn(i64),
    /// money out, refused below the credit
    Pay(i64),
    /// money out, also into debt
    Charge(i64),
    /// start a quest
    Start(String),
    /// the quest's current step done
    Advance(String),
    /// the quest done with its reward
    Finish(String),
    /// the quest failed
    Fail(String),
    /// a timeline for the app to start
    Play(String),
    /// an event of the app's own
    Event(String),
}

/// a list of effects, applied in order and all or nothing (Story::apply)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    pub list: Vec<Effect>,
}

/// the words that begin an effect
pub const VERBS: [&str; 14] = ["set", "clear", "counter", "give", "take", "earn", "pay", "charge", "start", "advance", "finish", "fail", "play", "event"];

impl Effects {
    /// effects from one line of text (all of it), e.g. "give unruhfeder; pay 350"
    pub fn parse(text: &str) -> Result<Effects, ParseError> {
        let lines = lex(text)?;
        match lines.as_slice() {
            [] => Ok(Effects::default()),
            [line] => {
                let mut c = Cursor::new(line);
                let e = parse_effects(&mut c)?;
                c.finish()?;
                Ok(e)
            }
            [_, second, ..] => Err(ParseError { line: second.number, column: 1, message: String::from("effects are one line (separate them with ;)") }),
        }
    }

    /// no effect
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// the names the effects refer to, added to `refs`
    pub fn refs(&self, r: &mut Refs) {
        for e in &self.list {
            match e {
                Effect::Set(n) | Effect::Clear(n) => r.flags.push(n.clone()),
                Effect::Counter(n, _, _) => r.counters.push(n.clone()),
                Effect::Give(n, _) | Effect::Take(n, _) => r.items.push(n.clone()),
                Effect::Start(q) | Effect::Advance(q) | Effect::Finish(q) | Effect::Fail(q) => r.quests.push(q.clone()),
                Effect::Play(t) => r.timelines.push(t.clone()),
                Effect::Earn(_) | Effect::Pay(_) | Effect::Charge(_) | Effect::Event(_) => {}
            }
        }
    }
}

/// one effect or more from the cursor on, separated by ;
pub(crate) fn parse_effects(c: &mut Cursor<'_>) -> Result<Effects, ParseError> {
    let mut list = Vec::new();
    loop {
        list.push(parse_effect(c)?);
        if !c.eat_sym(";") {
            break;
        }
    }
    Ok(Effects { list })
}

fn amount(c: &mut Cursor<'_>) -> Result<i64, ParseError> {
    c.expect_int("an amount in Pfennig", 0, AMOUNT_MAX)
}

fn count(c: &mut Cursor<'_>) -> Result<u32, ParseError> {
    if matches!(c.peek(), Some(super::text::Tok::Num(_))) {
        return Ok(c.expect_int("a number of items", 1, COUNT_MAX)? as u32);
    }
    Ok(1)
}

fn parse_effect(c: &mut Cursor<'_>) -> Result<Effect, ParseError> {
    let verb = match c.peek() {
        Some(super::text::Tok::Name(v)) => v.clone(),
        _ => return Err(c.expected("an effect (set clear counter give take earn pay charge start advance finish fail play event)")),
    };
    if !VERBS.contains(&verb.as_str()) {
        return Err(c.err(&format!("unknown effect '{}' (known: {})", verb, VERBS.join(" "))));
    }
    c.next();
    Ok(match verb.as_str() {
        "set" => Effect::Set(c.expect_name("a flag's name")?),
        "clear" => Effect::Clear(c.expect_name("a flag's name")?),
        "counter" => {
            let name = c.expect_name("a counter's name")?;
            let op = if c.eat_sym("=") {
                0
            } else if c.eat_sym("+=") {
                1
            } else if c.eat_sym("-=") {
                -1
            } else {
                return Err(c.expected("'=', '+=' or '-='"));
            };
            let v = c.expect_int("a number", -AMOUNT_MAX, AMOUNT_MAX)?;
            match op {
                0 => Effect::Counter(name, CounterOp::Set, v),
                1 => Effect::Counter(name, CounterOp::Add, v),
                _ => Effect::Counter(name, CounterOp::Add, -v),
            }
        }
        "give" => {
            let item = c.expect_name("an item's name")?;
            Effect::Give(item, count(c)?)
        }
        "take" => {
            let item = c.expect_name("an item's name")?;
            Effect::Take(item, count(c)?)
        }
        "earn" => Effect::Earn(amount(c)?),
        "pay" => Effect::Pay(amount(c)?),
        "charge" => Effect::Charge(amount(c)?),
        "start" => Effect::Start(c.expect_name("a quest's name")?),
        "advance" => Effect::Advance(c.expect_name("a quest's name")?),
        "finish" => Effect::Finish(c.expect_name("a quest's name")?),
        "fail" => Effect::Fail(c.expect_name("a quest's name")?),
        "play" => Effect::Play(c.expect_name("a timeline's name")?),
        _ => Effect::Event(c.expect_name("an event's name")?),
    })
}

/// how an effect names itself in a message
pub(crate) fn describe(e: &Effect) -> String {
    match e {
        Effect::Set(n) => format!("set {}", n),
        Effect::Clear(n) => format!("clear {}", n),
        Effect::Counter(n, CounterOp::Set, v) => format!("counter {} = {}", n, v),
        Effect::Counter(n, CounterOp::Add, v) => format!("counter {} += {}", n, v),
        Effect::Give(n, k) => format!("give {} {}", n, k),
        Effect::Take(n, k) => format!("take {} {}", n, k),
        Effect::Earn(v) => format!("earn {}", v),
        Effect::Pay(v) => format!("pay {}", v),
        Effect::Charge(v) => format!("charge {}", v),
        Effect::Start(q) => format!("start {}", q),
        Effect::Advance(q) => format!("advance {}", q),
        Effect::Finish(q) => format!("finish {}", q),
        Effect::Fail(q) => format!("fail {}", q),
        Effect::Play(t) => format!("play {}", t),
        Effect::Event(n) => format!("event {}", n),
    }
}
