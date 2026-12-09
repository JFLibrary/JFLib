// dialog -- dialogs from text files: nodes of lines by speakers, answers with conditions and effects, jumps; a
// runner that steps through one deterministically; a validation for content tests
//
//   file    := "dialog" NAME { "speaker" NAME [TEXT] } { "node" NAME { stmt } }       one statement per line
//   stmt    := SPEAKER ":" TEXT [ "if" COND ]                          a line, said when the condition holds
//            | "answer" TEXT [ "if" COND ] [ "do" EFFECTS ] [ "->" TARGET ]
//                                                                    an answer, offered when the condition holds;
//                                                                    choosing it runs its effects (all or nothing:
//                                                                    refused, the choice stays open) and jumps;
//                                                                    without a target the node goes on after its
//                                                                    answers
//            | "do" EFFECTS                                          effects (refused ones: StoryEvent::Refused)
//            | "->" TARGET                                           a jump: a node, or end
//            | "end"                                               the dialog ends
//            | "if" COND ( "->" TARGET | "do" EFFECTS | "end" )      the same when the condition holds
//   TEXT    := "..." [ @key ]      inline German text; its key for a catalogue is the text unless @key names one
//
//            dialog uhrmacher
//            speaker meister "Meister Brenner"
//            speaker du
//            node start
//              meister: "Na, junger Mann?"
//              if done(taschenuhr) -> fertig
//              answer "Haben Sie Arbeit für mich?" if not started(taschenuhr) do start taschenuhr -> auftrag
//              answer "Auf Wiedersehen." -> end
//            node auftrag
//              meister: "Bringen Sie mir eine Unruhfeder."
//            node fertig
//              meister: "Danke!"
//
// The first node is the start.  Consecutive answers form one choice; when none of them is offered the node goes on
// after them.  The end of a node ends the dialog (no falling into the next).  A runner that passes 10 000
// statements without a line or a choice (jumps in a circle) stops: DialogStep::Stuck.
//
//   Dialog::parse(src), problems(&Known): unknown jumps, nodes no jump reaches, speakers not declared, statements
//                  after an unconditional jump or end, one key with two texts, unknown items, quests, steps,
//                  timelines
//   DialogRunner   node, statement, the open choice, ended: plain data (write / read for a save in a dialog);
//                  next(&dialog, &mut story) -> DialogStep (Line, Choose, End, Stuck), choose(&dialog, &mut story, n)

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::cond::{Cond, Refs, parse_cond};
use super::effect::{Effects, parse_effects};
use super::text::{Cursor, ParseError, Problem, Text, Tok, lex, problem};
use super::{EffectError, Facts, Known, Story};
use crate::save::{Reader, SaveError, Writer};

/// statements a runner passes without a line or a choice before it gives up
pub const STEP_LIMIT: u32 = 10_000;

/// where a jump goes
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    End,
    Node(String),
}

/// an answer
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub text: Text,
    pub cond: Option<Cond>,
    pub effects: Effects,
    pub target: Option<Target>,
}

/// a statement of a node
#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Line { speaker: String, text: Text, cond: Option<Cond> },
    Answer(Answer),
    Do { effects: Effects, cond: Option<Cond> },
    Jump { target: Target, cond: Option<Cond> },
    End { cond: Option<Cond> },
}

/// a node: its statements with their lines
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub stmts: Vec<(Stmt, u32)>,
    pub line: u32,
}

/// a speaker as declared
#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    pub id: String,
    pub name: Option<Text>,
    pub line: u32,
}

/// a dialog
#[derive(Clone, Debug, PartialEq)]
pub struct Dialog {
    pub id: String,
    pub speakers: Vec<Speaker>,
    pub nodes: Vec<Node>,
    index: BTreeMap<String, u32>,
}

fn opt_cond(c: &mut Cursor<'_>) -> Result<Option<Cond>, ParseError> {
    if c.eat_word("if") { Ok(Some(parse_cond(c)?)) } else { Ok(None) }
}

fn target(c: &mut Cursor<'_>) -> Result<Target, ParseError> {
    let t = c.expect_name("a node's name or end")?;
    Ok(if t == "end" { Target::End } else { Target::Node(t) })
}

impl Dialog {
    /// a dialog from its file
    pub fn parse(src: &str) -> Result<Dialog, ParseError> {
        let lines = lex(src)?;
        let mut it = lines.iter();
        let Some(first) = it.next() else {
            return Err(ParseError { line: 1, column: 1, message: String::from("an empty file: a dialog begins with 'dialog NAME'") });
        };
        let mut c = Cursor::new(first);
        if !c.eat_word("dialog") {
            return Err(c.expected("'dialog'"));
        }
        let id = c.expect_name("the dialog's name")?;
        c.finish()?;
        let mut d = Dialog { id, speakers: Vec::new(), nodes: Vec::new(), index: BTreeMap::new() };
        for line in it {
            let mut c = Cursor::new(line);
            let n = line.number;
            if c.eat_word("speaker") {
                if !d.nodes.is_empty() {
                    return Err(ParseError { line: n, column: 1, message: String::from("speakers come before the first node") });
                }
                let sid = c.expect_name("the speaker's name")?;
                if d.speakers.iter().any(|s| s.id == sid) {
                    return Err(c.err_prev(&format!("the speaker '{}' is declared twice", sid)));
                }
                let name = if matches!(c.peek(), Some(Tok::Str(_))) { Some(c.expect_text("the speaker's name in quotes")?) } else { None };
                c.finish()?;
                d.speakers.push(Speaker { id: sid, name, line: n });
                continue;
            }
            if c.eat_word("node") {
                let nid = c.expect_name("the node's name")?;
                if nid == "end" {
                    return Err(c.err_prev("'end' is no name for a node (-> end ends the dialog)"));
                }
                if d.index.contains_key(&nid) {
                    return Err(c.err_prev(&format!("the node '{}' is defined twice", nid)));
                }
                c.finish()?;
                d.index.insert(nid.clone(), d.nodes.len() as u32);
                d.nodes.push(Node { id: nid, stmts: Vec::new(), line: n });
                continue;
            }
            if d.nodes.is_empty() {
                return Err(c.expected("'speaker' or 'node'"));
            }
            let stmt = parse_stmt(&mut c)?;
            c.finish()?;
            if let Some(node) = d.nodes.last_mut() {
                node.stmts.push((stmt, n));
            }
        }
        Ok(d)
    }

    /// the node of this name
    pub fn node(&self, id: &str) -> Option<u32> {
        self.index.get(id).copied()
    }

    /// the speaker of this name
    pub fn speaker(&self, id: &str) -> Option<&Speaker> {
        self.speakers.iter().find(|s| s.id == id)
    }

    /// every text (speakers' names, lines, answers), for a catalogue
    pub fn texts(&self) -> Vec<&Text> {
        let mut out: Vec<&Text> = self.speakers.iter().filter_map(|s| s.name.as_ref()).collect();
        for n in &self.nodes {
            for (s, _) in &n.stmts {
                match s {
                    Stmt::Line { text, .. } => out.push(text),
                    Stmt::Answer(a) => out.push(&a.text),
                    _ => {}
                }
            }
        }
        out
    }

    /// what is wrong with the dialog as content (empty: nothing found)
    pub fn problems(&self, known: &Known) -> Vec<Problem> {
        let mut out = Vec::new();
        if self.nodes.is_empty() {
            out.push(problem(1, "the dialog has no node"));
        }
        let mut reached = alloc::vec![false; self.nodes.len()];
        let mut todo: Vec<usize> = Vec::new();
        if !self.nodes.is_empty() {
            reached[0] = true;
            todo.push(0);
        }
        while let Some(i) = todo.pop() {
            for (s, _) in &self.nodes[i].stmts {
                let t = match s {
                    Stmt::Jump { target, .. } => Some(target),
                    Stmt::Answer(a) => a.target.as_ref(),
                    _ => None,
                };
                if let Some(Target::Node(name)) = t {
                    if let Some(&j) = self.index.get(name) {
                        if !reached[j as usize] {
                            reached[j as usize] = true;
                            todo.push(j as usize);
                        }
                    }
                }
            }
        }
        let mut keys: BTreeMap<&str, (&str, u32)> = BTreeMap::new();
        for (s, line) in self.speakers.iter().filter_map(|s| s.name.as_ref().map(|t| (t, s.line))) {
            note_key(s, line, &mut keys, &mut out);
        }
        for (i, node) in self.nodes.iter().enumerate() {
            if !reached[i] {
                out.push(problem(node.line, format!("no jump reaches the node '{}'", node.id)));
            }
            let mut dead = false;
            for (s, line) in &node.stmts {
                let line = *line;
                if dead {
                    out.push(problem(line, "nothing reaches this statement (an unconditional jump or end before it)"));
                    dead = false;
                }
                let mut refs = Refs::default();
                let (cond, tgt) = match s {
                    Stmt::Line { speaker, text, cond } => {
                        if self.speaker(speaker).is_none() {
                            out.push(problem(line, format!("the speaker '{}' is not declared", speaker)));
                        }
                        note_key(text, line, &mut keys, &mut out);
                        (cond, None)
                    }
                    Stmt::Answer(a) => {
                        note_key(&a.text, line, &mut keys, &mut out);
                        a.effects.refs(&mut refs);
                        (&a.cond, a.target.as_ref())
                    }
                    Stmt::Do { effects, cond } => {
                        effects.refs(&mut refs);
                        (cond, None)
                    }
                    Stmt::Jump { target, cond } => {
                        if cond.is_none() {
                            dead = true;
                        }
                        (cond, Some(target))
                    }
                    Stmt::End { cond } => {
                        if cond.is_none() {
                            dead = true;
                        }
                        (cond, None)
                    }
                };
                if let Some(cond) = cond {
                    cond.refs(&mut refs);
                }
                if let Some(Target::Node(name)) = tgt {
                    if !self.index.contains_key(name) {
                        out.push(problem(line, format!("a jump to the unknown node '{}'", name)));
                    }
                }
                known.check(&refs, line, &mut out);
            }
        }
        out.sort_by_key(|p| p.line);
        out
    }
}

fn note_key<'a>(t: &'a Text, line: u32, keys: &mut BTreeMap<&'a str, (&'a str, u32)>, out: &mut Vec<Problem>) {
    if t.explicit.is_none() {
        return;
    }
    match keys.get(t.key()) {
        Some(&(text, first)) if text != t.text => {
            out.push(problem(line, format!("the key @{} names another text in line {}", t.key(), first)));
        }
        Some(_) => {}
        None => {
            keys.insert(t.key(), (&t.text, line));
        }
    }
}

fn parse_stmt(c: &mut Cursor<'_>) -> Result<Stmt, ParseError> {
    if matches!(c.peek(), Some(Tok::Name(_))) && matches!(c.peek2(), Some(Tok::Sym(":"))) {
        let speaker = c.expect_name("a speaker")?;
        c.expect_sym(":")?;
        let text = c.expect_text("the line's text in quotes")?;
        let cond = opt_cond(c)?;
        return Ok(Stmt::Line { speaker, text, cond });
    }
    if c.eat_word("answer") {
        let text = c.expect_text("the answer's text in quotes")?;
        let cond = opt_cond(c)?;
        let effects = if c.eat_word("do") { parse_effects(c)? } else { Effects::default() };
        let target = if c.eat_sym("->") { Some(target(c)?) } else { None };
        return Ok(Stmt::Answer(Answer { text, cond, effects, target }));
    }
    let cond = opt_cond(c)?;
    if c.eat_word("do") {
        return Ok(Stmt::Do { effects: parse_effects(c)?, cond });
    }
    if c.eat_sym("->") {
        return Ok(Stmt::Jump { target: target(c)?, cond });
    }
    if c.eat_word("end") {
        return Ok(Stmt::End { cond });
    }
    if cond.is_some() {
        return Err(c.expected("'->', 'do' or 'end' after the condition"));
    }
    Err(c.expected("a statement (SPEAKER: \"...\", answer, do, ->, end, if, node)"))
}

/// what a runner shows next
#[derive(Clone, Debug, PartialEq)]
pub enum DialogStep<'d> {
    /// a line: the speaker's id, its declared name, the text
    Line { speaker: &'d str, name: Option<&'d Text>, text: &'d Text },
    /// the answers offered now (choose(n) takes the n-th)
    Choose(Vec<&'d Text>),
    End,
    /// 10 000 statements without a line or a choice (jumps in a circle): the dialog ends
    Stuck,
}

/// why a choice was not taken
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChooseError {
    /// no choice is open
    NotChoosing,
    /// fewer answers are offered
    NoSuchAnswer,
    /// the answer's effects were refused (the choice stays open)
    Refused(EffectError),
}

/// steps through a dialog: plain data
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DialogRunner {
    /// the node (index in the file's order)
    pub node: u32,
    /// the next statement of the node
    pub pc: u32,
    /// the first answer of the open choice
    pub choosing: Option<u32>,
    pub ended: bool,
}

impl DialogRunner {
    /// at the start of a dialog (its first node)
    pub fn new() -> DialogRunner {
        DialogRunner::default()
    }

    /// the answers of the block that begins at `b`: (index of the statement, offered now)
    fn block<'d>(node: &'d Node, b: u32, facts: &dyn Facts) -> (u32, Vec<(u32, &'d Answer)>) {
        let mut i = b as usize;
        let mut offered = Vec::new();
        while let Some((Stmt::Answer(a), _)) = node.stmts.get(i) {
            if a.cond.as_ref().is_none_or(|c| c.eval(facts)) {
                offered.push((i as u32, a));
            }
            i += 1;
        }
        (i as u32, offered)
    }

    fn goto(&mut self, d: &Dialog, t: &Target) {
        match t {
            Target::End => self.ended = true,
            Target::Node(n) => match d.node(n) {
                Some(i) => {
                    self.node = i;
                    self.pc = 0;
                }
                None => self.ended = true,
            },
        }
    }

    /// the next line or choice (effects and jumps on the way are run)
    pub fn next<'d>(&mut self, d: &'d Dialog, story: &mut Story) -> DialogStep<'d> {
        for _ in 0..STEP_LIMIT {
            if self.ended {
                return DialogStep::End;
            }
            let Some(node) = d.nodes.get(self.node as usize) else {
                self.ended = true;
                return DialogStep::End;
            };
            if let Some(b) = self.choosing {
                let (after, offered) = DialogRunner::block(node, b, &*story);
                if !offered.is_empty() {
                    return DialogStep::Choose(offered.into_iter().map(|(_, a)| &a.text).collect());
                }
                self.choosing = None;
                self.pc = after;
                continue;
            }
            let Some((stmt, _)) = node.stmts.get(self.pc as usize) else {
                self.ended = true;
                return DialogStep::End;
            };
            let holds = |c: &Option<Cond>, s: &Story| c.as_ref().is_none_or(|c| c.eval(s));
            match stmt {
                Stmt::Line { speaker, text, cond } => {
                    self.pc += 1;
                    if holds(cond, &*story) {
                        return DialogStep::Line { speaker, name: d.speaker(speaker).and_then(|s| s.name.as_ref()), text };
                    }
                }
                Stmt::Do { effects, cond } => {
                    self.pc += 1;
                    if holds(cond, &*story) {
                        story.apply_or_report(effects);
                    }
                }
                Stmt::Jump { target, cond } => {
                    if holds(cond, &*story) {
                        self.goto(d, target);
                    } else {
                        self.pc += 1;
                    }
                }
                Stmt::End { cond } => {
                    if holds(cond, &*story) {
                        self.ended = true;
                        return DialogStep::End;
                    }
                    self.pc += 1;
                }
                Stmt::Answer(_) => self.choosing = Some(self.pc),
            }
        }
        self.ended = true;
        DialogStep::Stuck
    }

    /// take the n-th answer offered now (from 0): its effects all or nothing, then its jump
    pub fn choose(&mut self, d: &Dialog, story: &mut Story, n: usize) -> Result<(), ChooseError> {
        let Some(b) = self.choosing else {
            return Err(ChooseError::NotChoosing);
        };
        let Some(node) = d.nodes.get(self.node as usize) else {
            return Err(ChooseError::NotChoosing);
        };
        let (after, offered) = DialogRunner::block(node, b, &*story);
        let Some(&(_, a)) = offered.get(n) else {
            return Err(ChooseError::NoSuchAnswer);
        };
        story.apply(&a.effects).map_err(ChooseError::Refused)?;
        self.choosing = None;
        match &a.target {
            Some(t) => self.goto(d, t),
            None => self.pc = after,
        }
        Ok(())
    }

    /// as bytes (a save in the middle of a dialog)
    pub fn write(&self, w: &mut Writer) {
        w.u32(self.node);
        w.u32(self.pc);
        w.bool(self.choosing.is_some());
        w.u32(self.choosing.unwrap_or(0));
        w.bool(self.ended);
    }

    /// from bytes of write (indices past the dialog end it when it runs)
    pub fn read(r: &mut Reader<'_>) -> Result<DialogRunner, SaveError> {
        let node = r.u32()?;
        let pc = r.u32()?;
        let open = r.bool()?;
        let b = r.u32()?;
        let ended = r.bool()?;
        Ok(DialogRunner { node, pc, choosing: open.then_some(b), ended })
    }
}
