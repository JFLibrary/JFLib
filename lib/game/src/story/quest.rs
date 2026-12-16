// quest -- quests from a file: steps in order, the conditions that finish a step, rewards, the states
//
//   file   := { "quest" NAME TEXT  { qline } }       a quest's lines follow its quest line (indenting is free)
//   qline  := "step" NAME TEXT [ "when" COND ] [ "do" EFFECTS ]   a step: its text for the journal; when the
//                                                   condition holds (Story::update) the step is done; its effects
//                                                   run then.  Without when only the effect advance finishes it
//           | "reward" EFFECTS                      run when the quest is done (more reward lines add up)
//           | "start" "when" COND                   Story::update starts the quest when it holds
//           | "fail" "when" COND                    Story::update fails the active quest when it holds
//
//            quest taschenuhr "Die Taschenuhr"
//              step feder "Besorge eine Unruhfeder." when has(unruhfeder)
//              step reparieren "Repariere die Uhr in der Werkstatt." when flag(uhr.repariert)
//              reward earn 500; set ruf.uhrmacher
//
//   QuestState    NotStarted, Active(step index from 0), Done, Failed
//   QuestProgress the state, the order it started in (for the journal), blocked (its step's effects were refused)

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::cond::{Cond, parse_cond};
use super::effect::{Effects, parse_effects};
use super::text::{Cursor, ParseError, Text, lex};

/// where a quest is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QuestState {
    #[default]
    NotStarted,
    /// at this step (index from 0)
    Active(u32),
    Done,
    Failed,
}

/// a quest's state in a story
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct QuestProgress {
    pub state: QuestState,
    /// the how-many-th quest it was to start (the journal's order)
    pub order: u32,
    /// its step's effects were refused (no room for the reward): Story::update tries again and reports it once
    pub blocked: bool,
}

/// a step of a quest
#[derive(Clone, Debug, PartialEq)]
pub struct StepDef {
    pub id: String,
    pub text: Text,
    /// finishes the step when it holds
    pub when: Option<Cond>,
    /// run when the step is done
    pub effects: Effects,
    pub line: u32,
}

/// a quest as the content defines it
#[derive(Clone, Debug, PartialEq)]
pub struct QuestDef {
    pub id: String,
    pub title: Text,
    pub steps: Vec<StepDef>,
    /// run when the quest is done
    pub reward: Effects,
    pub start_when: Option<Cond>,
    pub fail_when: Option<Cond>,
    pub line: u32,
}

impl QuestDef {
    /// the index of a step by its name
    pub fn step_index(&self, step: &str) -> Option<u32> {
        self.steps.iter().position(|s| s.id == step).map(|i| i as u32)
    }
}

/// the quests of the content, in the order of their file
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuestDefs {
    list: Vec<QuestDef>,
    index: BTreeMap<String, usize>,
}

impl QuestDefs {
    /// the quests of a file
    pub fn parse(src: &str) -> Result<QuestDefs, ParseError> {
        let mut defs = QuestDefs::default();
        let mut cur: Option<QuestDef> = None;
        for line in lex(src)? {
            let mut c = Cursor::new(&line);
            if c.eat_word("quest") {
                if let Some(q) = cur.take() {
                    defs.finish(q)?;
                }
                let id = c.expect_name("the quest's name")?;
                if defs.index.contains_key(&id) {
                    return Err(c.err_prev(&format!("the quest '{}' is defined twice", id)));
                }
                let title = c.expect_text("the quest's title in quotes")?;
                c.finish()?;
                cur = Some(QuestDef { id, title, steps: Vec::new(), reward: Effects::default(), start_when: None, fail_when: None, line: line.number });
                continue;
            }
            let Some(q) = cur.as_mut() else {
                return Err(c.expected("'quest'"));
            };
            if c.eat_word("step") {
                let id = c.expect_name("the step's name")?;
                if q.steps.iter().any(|s| s.id == id) {
                    return Err(c.err_prev(&format!("the step '{}' is in the quest twice", id)));
                }
                let text = c.expect_text("the step's text in quotes")?;
                let when = if c.eat_word("when") { Some(parse_cond(&mut c)?) } else { None };
                let effects = if c.eat_word("do") { parse_effects(&mut c)? } else { Effects::default() };
                c.finish()?;
                q.steps.push(StepDef { id, text, when, effects, line: line.number });
            } else if c.eat_word("reward") {
                let e = parse_effects(&mut c)?;
                c.finish()?;
                q.reward.list.extend(e.list);
            } else if c.is_word("start") || c.is_word("fail") {
                let start = c.is_word("start");
                c.next();
                if !c.eat_word("when") {
                    return Err(c.expected("'when'"));
                }
                let cond = parse_cond(&mut c)?;
                c.finish()?;
                let slot = if start { &mut q.start_when } else { &mut q.fail_when };
                if slot.is_some() {
                    return Err(ParseError { line: line.number, column: 1, message: format!("'{} when' twice in the quest", if start { "start" } else { "fail" }) });
                }
                *slot = Some(cond);
            } else {
                return Err(c.expected("'step', 'reward', 'start when', 'fail when' or 'quest'"));
            }
        }
        if let Some(q) = cur.take() {
            defs.finish(q)?;
        }
        Ok(defs)
    }

    fn finish(&mut self, q: QuestDef) -> Result<(), ParseError> {
        if q.steps.is_empty() {
            return Err(ParseError { line: q.line, column: 1, message: format!("the quest '{}' has no step", q.id) });
        }
        self.add(q);
        Ok(())
    }

    /// a quest from code (replaces one of the same id); it needs a step
    pub fn add(&mut self, def: QuestDef) {
        match self.index.get(&def.id) {
            Some(&i) => self.list[i] = def,
            None => {
                self.index.insert(def.id.clone(), self.list.len());
                self.list.push(def);
            }
        }
    }

    /// the quest of this id
    pub fn get(&self, id: &str) -> Option<&QuestDef> {
        self.index.get(id).and_then(|&i| self.list.get(i))
    }

    /// the quest at a place of the file's order
    pub fn at(&self, i: usize) -> Option<&QuestDef> {
        self.list.get(i)
    }

    /// in the order of the file
    pub fn iter(&self) -> impl Iterator<Item = &QuestDef> + '_ {
        self.list.iter()
    }

    /// how many quests
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// no quest
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// every text, for a catalogue
    pub fn texts(&self) -> Vec<&Text> {
        let mut out = Vec::new();
        for q in &self.list {
            out.push(&q.title);
            out.extend(q.steps.iter().map(|s| &s.text));
        }
        out
    }
}
