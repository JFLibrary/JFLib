// story -- the game systems of a story: flags, counters, money, an inventory and quests as plain data, conditions
// and effects over them, dialogs and quests from text files (docs/GAMECORE.md "Spielsysteme")
//
//   Story          the content's definitions (ItemDefs, QuestDefs) and the State; apply(&Effects) all or nothing,
//                  update() (the quests' conditions), journal(), take_events(); implements Facts
//   State          flags (a sorted set), counters (a sorted map, 0 unless set), the Wallet, the Inventory, the
//                  quests' progress (a sorted map) and the counter of started quests: plain data in a stable order,
//                  written and read by Story::write_state / read_state (a section of a save, save.rs)
//   Facts          what a condition asks; Story answers it, an app may answer it itself
//   Cond, Effects  conditions and effect lists (cond.rs, effect.rs); Dialog and DialogRunner (dialog.rs); quests
//                  (quest.rs); Wallet (money.rs); ItemDefs, Inventory (items.rs); the lexer, ParseError, Text, Problem
//                  (text.rs)
//   Known          what the content defines, for the validation of dialogs and timelines (unknown items, quests,
//                  steps, timelines)
//
// Deterministic like the rest of lib/game: ordered containers only, integers for money and counts, quests in the
// order of their file, events in the order things happened.  Nothing reads a clock.

pub mod cond;
pub mod dialog;
pub mod effect;
pub mod items;
pub mod money;
pub mod quest;
pub mod text;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

pub use cond::{Cond, Refs};
pub use dialog::{Answer, ChooseError, Dialog, DialogRunner, DialogStep, Target};
pub use effect::{CounterOp, Effect, Effects};
pub use items::{Inventory, InventoryError, ItemDef, ItemDefs, Stack};
pub use money::{MONEY_MAX, NotEnoughMoney, Wallet, format_money};
pub use quest::{QuestDef, QuestDefs, QuestProgress, QuestState, StepDef};
pub use text::{ParseError, Problem, Text};

use crate::save::{Reader, SaveError, Writer};

/// what a condition asks about a story
pub trait Facts {
    /// is the flag set
    fn flag(&self, name: &str) -> bool;
    /// a counter (0 unless set)
    fn counter(&self, name: &str) -> i64;
    /// the money's balance in the smallest unit
    fn money(&self) -> i64;
    /// how many of the item the inventory holds
    fn items(&self, item: &str) -> i64;
    /// the state of a quest
    fn quest(&self, quest: &str) -> QuestState;
    /// is the quest active at the step of that name
    fn quest_at(&self, quest: &str, step: &str) -> bool;
}

/// the state of a story: plain data in a stable order
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub flags: BTreeSet<String>,
    pub counters: BTreeMap<String, i64>,
    pub wallet: Wallet,
    pub inventory: Inventory,
    pub quests: BTreeMap<String, QuestProgress>,
    /// quests started so far (the next one's order)
    pub started: u32,
}

/// what happened to a story, in order (Story::take_events)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoryEvent {
    /// a flag changed
    Flag { name: String, on: bool },
    /// a counter changed
    Counter { name: String, value: i64 },
    /// the balance changed
    Money { from: i64, to: i64 },
    /// the count of an item changed
    Items { item: String, from: u32, to: u32 },
    QuestStarted(String),
    /// the quest is at a new step (index from 0)
    QuestStep { quest: String, step: u32 },
    QuestDone(String),
    QuestFailed(String),
    /// the effect play: a timeline for the app
    Play(String),
    /// the effect event: the app's own
    Event(String),
    /// effects that were refused as a whole (a dialog's do, a timeline's at)
    Refused(EffectError),
    /// a quest's step is done but its effects were refused (no room for the reward); update tries again
    Blocked { quest: String, error: EffectError },
}

/// why an effect was refused
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectErrorKind {
    NotEnoughMoney(NotEnoughMoney),
    Inventory(InventoryError),
    UnknownQuest(String),
    /// advance, finish and fail need an active quest
    QuestNotActive(String),
    /// quests that start or finish each other deeper than 16 times
    TooDeep,
}

/// an effect refused: which of the list (index from 0) and why; nothing of the list was applied
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectError {
    pub index: usize,
    pub effect: Effect,
    pub kind: EffectErrorKind,
}

impl fmt::Display for EffectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "'{}' refused: ", effect::describe(&self.effect))?;
        match &self.kind {
            EffectErrorKind::NotEnoughMoney(m) => write!(f, "{} needed, {} there", m.need, m.have),
            EffectErrorKind::Inventory(e) => write!(f, "{}", e),
            EffectErrorKind::UnknownQuest(q) => write!(f, "unknown quest '{}'", q),
            EffectErrorKind::QuestNotActive(q) => write!(f, "the quest '{}' is not active", q),
            EffectErrorKind::TooDeep => write!(f, "quests start or finish each other too deeply"),
        }
    }
}

/// a quest in the journal
#[derive(Clone, Debug, PartialEq)]
pub struct JournalEntry<'a> {
    pub quest: &'a str,
    pub title: &'a Text,
    pub state: QuestState,
    /// the current step's text while the quest is active
    pub current: Option<&'a Text>,
    /// the texts of the steps behind it (all for a done quest)
    pub done: Vec<&'a Text>,
}

/// how deep effects may start and finish quests inside each other
const MAX_NESTING: u32 = 16;

/// the section of a save that holds a story's state
pub const STATE_TAG: [u8; 4] = *b"STRY";

/// the layout of that section
pub const STATE_VERSION: u16 = 1;

/// the definitions of the content and the state of a story
#[derive(Clone, Debug, Default)]
pub struct Story {
    pub items: ItemDefs,
    pub quests: QuestDefs,
    pub state: State,
    events: Vec<StoryEvent>,
}

impl Story {
    /// a story with these definitions and an empty state (no money, an inventory without limits)
    pub fn new(items: ItemDefs, quests: QuestDefs) -> Story {
        Story { items, quests, state: State::default(), events: Vec::new() }
    }

    /// the events since the last call, in order
    pub fn take_events(&mut self) -> Vec<StoryEvent> {
        core::mem::take(&mut self.events)
    }

    /// the events not taken yet
    pub fn events(&self) -> &[StoryEvent] {
        &self.events
    }

    /// apply the effects in order, all or nothing: Err leaves state and events as they were
    pub fn apply(&mut self, effects: &Effects) -> Result<(), EffectError> {
        let mut state = self.state.clone();
        let mut events = Vec::new();
        run(&self.items, &self.quests, &mut state, &mut events, effects, 0)?;
        self.state = state;
        self.events.extend(events);
        Ok(())
    }

    /// apply the effects; refused ones become a StoryEvent::Refused (a dialog's do, a timeline's at)
    pub fn apply_or_report(&mut self, effects: &Effects) -> bool {
        match self.apply(effects) {
            Ok(()) => true,
            Err(e) => {
                self.events.push(StoryEvent::Refused(e));
                false
            }
        }
    }

    /// the quests' conditions, in the order of their file: start when, fail when, and the current step's when (a
    /// quest may pass several steps in one call; quests later in the file see what earlier ones changed)
    pub fn update(&mut self) {
        for qi in 0..self.quests.len() {
            let Some(def) = self.quests.at(qi) else { continue };
            let id = def.id.clone();
            if self.quest_state(&id) == QuestState::NotStarted {
                let starts = self.quests.at(qi).and_then(|d| d.start_when.as_ref()).is_some_and(|c| c.eval(self));
                if !starts {
                    continue;
                }
                self.apply_or_report(&Effects { list: vec![Effect::Start(id.clone())] });
            }
            let fails = self.quests.at(qi).and_then(|d| d.fail_when.as_ref()).is_some_and(|c| c.eval(self));
            if fails && matches!(self.quest_state(&id), QuestState::Active(_)) {
                self.apply_or_report(&Effects { list: vec![Effect::Fail(id.clone())] });
                continue;
            }
            let steps = self.quests.at(qi).map_or(0, |d| d.steps.len());
            for _ in 0..steps {
                let QuestState::Active(step) = self.quest_state(&id) else { break };
                let due = self.quests.at(qi).and_then(|d| d.steps.get(step as usize)).and_then(|s| s.when.as_ref()).is_some_and(|c| c.eval(self));
                if !due {
                    break;
                }
                if let Err(err) = self.apply(&Effects { list: vec![Effect::Advance(id.clone())] }) {
                    if let Some(p) = self.state.quests.get_mut(&id) {
                        if !p.blocked {
                            p.blocked = true;
                            self.events.push(StoryEvent::Blocked { quest: id.clone(), error: err });
                        }
                    }
                    break;
                }
            }
        }
    }

    /// the state of a quest
    pub fn quest_state(&self, quest: &str) -> QuestState {
        self.state.quests.get(quest).map_or(QuestState::NotStarted, |p| p.state)
    }

    /// the started quests in the order they started
    pub fn journal(&self) -> Vec<JournalEntry<'_>> {
        let mut out: Vec<(u32, JournalEntry<'_>)> = Vec::new();
        for def in self.quests.iter() {
            let Some(p) = self.state.quests.get(&def.id) else { continue };
            let behind = match p.state {
                QuestState::NotStarted => continue,
                QuestState::Active(i) => i as usize,
                QuestState::Done => def.steps.len(),
                QuestState::Failed => 0,
            };
            let current = match p.state {
                QuestState::Active(i) => def.steps.get(i as usize).map(|s| &s.text),
                _ => None,
            };
            let done = def.steps.iter().take(behind).map(|s| &s.text).collect();
            out.push((p.order, JournalEntry { quest: &def.id, title: &def.title, state: p.state, current, done }));
        }
        out.sort_by_key(|e| e.0);
        out.into_iter().map(|e| e.1).collect()
    }

    /// the state as bytes (the section STATE_TAG of a save, layout STATE_VERSION)
    pub fn write_state(&self, w: &mut Writer) {
        write_state(&self.state, w);
    }

    /// the state from bytes of write_state; Err leaves the story as it was.  Events not taken are dropped on success
    pub fn read_state(&mut self, r: &mut Reader<'_>, version: u16) -> Result<(), SaveError> {
        let s = read_state(r, version)?;
        self.state = s;
        self.events.clear();
        Ok(())
    }

    /// every text of the definitions, for a catalogue
    pub fn texts(&self) -> Vec<&Text> {
        let mut t = self.items.texts();
        t.extend(self.quests.texts());
        t
    }
}

/// the facts of a state under the definitions of its quests
struct StateFacts<'a> {
    quests: &'a QuestDefs,
    state: &'a State,
}

impl Facts for StateFacts<'_> {
    fn flag(&self, name: &str) -> bool {
        self.state.flags.contains(name)
    }
    fn counter(&self, name: &str) -> i64 {
        self.state.counters.get(name).copied().unwrap_or(0)
    }
    fn money(&self) -> i64 {
        self.state.wallet.balance
    }
    fn items(&self, item: &str) -> i64 {
        self.state.inventory.count(item) as i64
    }
    fn quest(&self, quest: &str) -> QuestState {
        self.state.quests.get(quest).map_or(QuestState::NotStarted, |p| p.state)
    }
    fn quest_at(&self, quest: &str, step: &str) -> bool {
        match (self.quest(quest), self.quests.get(quest).and_then(|d| d.step_index(step))) {
            (QuestState::Active(i), Some(s)) => i == s,
            _ => false,
        }
    }
}

impl Facts for Story {
    fn flag(&self, name: &str) -> bool {
        self.state.flags.contains(name)
    }
    fn counter(&self, name: &str) -> i64 {
        self.state.counters.get(name).copied().unwrap_or(0)
    }
    fn money(&self) -> i64 {
        self.state.wallet.balance
    }
    fn items(&self, item: &str) -> i64 {
        self.state.inventory.count(item) as i64
    }
    fn quest(&self, quest: &str) -> QuestState {
        self.quest_state(quest)
    }
    fn quest_at(&self, quest: &str, step: &str) -> bool {
        StateFacts { quests: &self.quests, state: &self.state }.quest_at(quest, step)
    }
}

/// the facts of a state under some quests' definitions (conditions without a Story)
pub fn facts<'a>(quests: &'a QuestDefs, state: &'a State) -> impl Facts + 'a {
    StateFacts { quests, state }
}

fn run(items: &ItemDefs, quests: &QuestDefs, s: &mut State, ev: &mut Vec<StoryEvent>, effects: &Effects, depth: u32) -> Result<(), EffectError> {
    for (index, e) in effects.list.iter().enumerate() {
        let fail = |kind: EffectErrorKind| EffectError { index, effect: e.clone(), kind };
        match e {
            Effect::Set(n) => {
                if s.flags.insert(n.clone()) {
                    ev.push(StoryEvent::Flag { name: n.clone(), on: true });
                }
            }
            Effect::Clear(n) => {
                if s.flags.remove(n) {
                    ev.push(StoryEvent::Flag { name: n.clone(), on: false });
                }
            }
            Effect::Counter(n, op, v) => {
                let old = s.counters.get(n).copied().unwrap_or(0);
                let new = match op {
                    CounterOp::Set => *v,
                    CounterOp::Add => old.saturating_add(*v),
                };
                if new != old {
                    s.counters.insert(n.clone(), new);
                    ev.push(StoryEvent::Counter { name: n.clone(), value: new });
                }
            }
            Effect::Give(item, k) => {
                let from = s.inventory.count(item);
                s.inventory.add(items, item, *k).map_err(|x| fail(EffectErrorKind::Inventory(x)))?;
                ev.push(StoryEvent::Items { item: item.clone(), from, to: s.inventory.count(item) });
            }
            Effect::Take(item, k) => {
                let from = s.inventory.count(item);
                s.inventory.take(item, *k).map_err(|x| fail(EffectErrorKind::Inventory(x)))?;
                ev.push(StoryEvent::Items { item: item.clone(), from, to: s.inventory.count(item) });
            }
            Effect::Earn(v) | Effect::Pay(v) | Effect::Charge(v) => {
                let from = s.wallet.balance;
                match e {
                    Effect::Earn(_) => s.wallet.earn(*v),
                    Effect::Pay(_) => s.wallet.pay(*v).map_err(|x| fail(EffectErrorKind::NotEnoughMoney(x)))?,
                    _ => s.wallet.charge(*v),
                }
                if s.wallet.balance != from {
                    ev.push(StoryEvent::Money { from, to: s.wallet.balance });
                }
            }
            Effect::Start(q) => {
                if quests.get(q).is_none() {
                    return Err(fail(EffectErrorKind::UnknownQuest(q.clone())));
                }
                let order = s.started;
                let p = s.quests.entry(q.clone()).or_default();
                if p.state == QuestState::NotStarted {
                    *p = QuestProgress { state: QuestState::Active(0), order, blocked: false };
                    s.started = s.started.saturating_add(1);
                    ev.push(StoryEvent::QuestStarted(q.clone()));
                }
            }
            Effect::Advance(q) | Effect::Finish(q) | Effect::Fail(q) => {
                let Some(def) = quests.get(q) else {
                    return Err(fail(EffectErrorKind::UnknownQuest(q.clone())));
                };
                let QuestState::Active(step) = s.quests.get(q).map_or(QuestState::NotStarted, |p| p.state) else {
                    return Err(fail(EffectErrorKind::QuestNotActive(q.clone())));
                };
                if depth >= MAX_NESTING {
                    return Err(fail(EffectErrorKind::TooDeep));
                }
                // the quest's new state first, then the effects that come with it (the step's, the reward)
                let (state, event) = match e {
                    Effect::Fail(_) => (QuestState::Failed, StoryEvent::QuestFailed(q.clone())),
                    Effect::Advance(_) if (step as usize) + 1 < def.steps.len() => (QuestState::Active(step + 1), StoryEvent::QuestStep { quest: q.clone(), step: step + 1 }),
                    _ => (QuestState::Done, StoryEvent::QuestDone(q.clone())),
                };
                if let Some(p) = s.quests.get_mut(q) {
                    p.state = state;
                    p.blocked = false;
                }
                ev.push(event);
                let mut lists: Vec<&Effects> = Vec::new();
                if matches!(e, Effect::Advance(_)) {
                    if let Some(st) = def.steps.get(step as usize) {
                        lists.push(&st.effects);
                    }
                }
                if state == QuestState::Done {
                    lists.push(&def.reward);
                }
                for list in lists {
                    run(items, quests, s, ev, list, depth + 1).map_err(|inner| fail(inner.kind))?;
                }
            }
            Effect::Play(t) => ev.push(StoryEvent::Play(t.clone())),
            Effect::Event(n) => ev.push(StoryEvent::Event(n.clone())),
        }
    }
    Ok(())
}

fn write_state(s: &State, w: &mut Writer) {
    w.u32(s.flags.len() as u32);
    for f in &s.flags {
        w.str(f);
    }
    w.u32(s.counters.len() as u32);
    for (k, v) in &s.counters {
        w.str(k);
        w.i64(*v);
    }
    w.i64(s.wallet.balance);
    w.i64(s.wallet.credit);
    w.u32(s.inventory.max_slots);
    w.u64(s.inventory.max_weight);
    w.u32(s.inventory.stacks().len() as u32);
    for st in s.inventory.stacks() {
        w.str(&st.item);
        w.u32(st.count);
    }
    w.u32(s.quests.len() as u32);
    for (k, p) in &s.quests {
        w.str(k);
        let (kind, step) = match p.state {
            QuestState::NotStarted => (0u8, 0u32),
            QuestState::Active(i) => (1, i),
            QuestState::Done => (2, 0),
            QuestState::Failed => (3, 0),
        };
        w.u8(kind);
        w.u32(step);
        w.u32(p.order);
        w.bool(p.blocked);
    }
    w.u32(s.started);
}

/// names of a set or map: strictly ascending (the order write_state gives)
fn ascending(r: &Reader<'_>, last: &mut Option<String>, k: &str) -> Result<(), SaveError> {
    if last.as_deref().is_some_and(|l| l >= k) {
        return Err(r.malformed("names out of order"));
    }
    *last = Some(String::from(k));
    Ok(())
}

fn read_state(r: &mut Reader<'_>, version: u16) -> Result<State, SaveError> {
    if version != STATE_VERSION {
        return Err(r.malformed("a story state of an unknown layout (migrate it first)"));
    }
    let mut s = State::default();
    let mut last = None;
    for _ in 0..r.count(4)? {
        let f = r.string()?;
        ascending(r, &mut last, &f)?;
        s.flags.insert(f);
    }
    let mut last = None;
    for _ in 0..r.count(12)? {
        let k = r.string()?;
        ascending(r, &mut last, &k)?;
        let v = r.i64()?;
        s.counters.insert(k, v);
    }
    s.wallet.balance = r.i64()?;
    s.wallet.credit = r.i64()?;
    if s.wallet.balance.unsigned_abs() > MONEY_MAX as u64 || !(0..=MONEY_MAX).contains(&s.wallet.credit) {
        return Err(r.malformed("money out of range"));
    }
    s.inventory.max_slots = r.u32()?;
    s.inventory.max_weight = r.u64()?;
    let n = r.count(8)?;
    let mut stacks = Vec::with_capacity(n);
    for _ in 0..n {
        let item = r.string()?;
        let count = r.u32()?;
        if count == 0 {
            return Err(r.malformed("an empty stack"));
        }
        stacks.push(Stack { item, count });
    }
    s.inventory.set_stacks(stacks);
    let mut last = None;
    for _ in 0..r.count(14)? {
        let k = r.string()?;
        ascending(r, &mut last, &k)?;
        let kind = r.u8()?;
        let step = r.u32()?;
        let state = match (kind, step) {
            (0, 0) => QuestState::NotStarted,
            (1, i) => QuestState::Active(i),
            (2, 0) => QuestState::Done,
            (3, 0) => QuestState::Failed,
            _ => return Err(r.malformed("a quest state")),
        };
        let order = r.u32()?;
        let blocked = r.bool()?;
        s.quests.insert(k, QuestProgress { state, order, blocked });
    }
    s.started = r.u32()?;
    r.end()?;
    Ok(s)
}

/// what the content defines, for validations (a set left None is not checked)
#[derive(Clone, Debug, Default)]
pub struct Known {
    pub items: Option<BTreeSet<String>>,
    /// each quest with its steps
    pub quests: Option<BTreeMap<String, Vec<String>>>,
    pub timelines: Option<BTreeSet<String>>,
}

impl Known {
    /// nothing is checked
    pub fn new() -> Known {
        Known::default()
    }

    /// the items and quests of a story
    pub fn of(story: &Story) -> Known {
        Known {
            items: Some(story.items.iter().map(|d| d.id.clone()).collect()),
            quests: Some(story.quests.iter().map(|q| (q.id.clone(), q.steps.iter().map(|s| s.id.clone()).collect())).collect()),
            timelines: None,
        }
    }

    /// these timelines are known too
    pub fn with_timelines(mut self, names: &[&str]) -> Known {
        self.timelines = Some(names.iter().map(|n| String::from(*n)).collect());
        self
    }

    /// the problems of refs at a line, appended to `out`
    pub fn check(&self, refs: &Refs, line: u32, out: &mut Vec<Problem>) {
        if let Some(items) = &self.items {
            for i in refs.items.iter().filter(|i| !items.contains(*i)) {
                out.push(text::problem(line, format!("unknown item '{}'", i)));
            }
        }
        if let Some(quests) = &self.quests {
            for q in refs.quests.iter().filter(|q| !quests.contains_key(*q)) {
                out.push(text::problem(line, format!("unknown quest '{}'", q)));
            }
            for (q, st) in &refs.steps {
                if quests.get(q).is_some_and(|steps| !steps.contains(st)) {
                    out.push(text::problem(line, format!("the quest '{}' has no step '{}'", q, st)));
                }
            }
        }
        if let Some(t) = &self.timelines {
            for name in refs.timelines.iter().filter(|n| !t.contains(*n)) {
                out.push(text::problem(line, format!("unknown timeline '{}'", name)));
            }
        }
    }
}
