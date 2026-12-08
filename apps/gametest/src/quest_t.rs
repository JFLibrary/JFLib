// quest_t -- the groups "money" and "quest": the wallet and the inventory (game::story::money, items), quests,
// effects all or nothing, the journal (game::story::quest, Story).  References: amounts and stacks computed by hand,
// a model of the inventory written here (a list of stacks by the rules of docs/GAMECORE.md, and the closed form
// "every stack of an item full but its last": slots = sum of ceil(count / stack)), quests stepped through by hand

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::story::{
    EffectErrorKind, Effects, Inventory, InventoryError, ItemDefs, MONEY_MAX, NotEnoughMoney, QuestDefs, QuestState, Story, StoryEvent, Wallet, format_money,
};

use crate::{Ctx, Rng};

pub fn money(c: &mut Ctx) {
    wallet(c);
    item_file(c);
    inventory_hand(c);
    inventory_model(c);
}

pub fn quest(c: &mut Ctx) {
    quest_file(c);
    quest_flow(c);
    all_or_nothing(c);
    blocked_and_deep(c);
}

fn wallet(c: &mut Ctx) {
    let mut w = Wallet::new(350);
    let a = w.pay(350);
    c.check(a == Ok(()) && w.balance == 0, || format!("pay 350 of 350: {:?} {}", a, w.balance));
    let b = w.pay(1);
    c.check(b == Err(NotEnoughMoney { have: 0, need: 1 }) && w.balance == 0, || format!("pay 1 of 0: {:?} {}", b, w.balance));
    w.credit = 500;
    let d = w.pay(500);
    c.check(d.is_ok() && w.balance == -500, || format!("pay into the credit: {}", w.balance));
    c.check(w.pay(1).is_err() && w.balance == -500, || String::from("beyond the credit"));
    w.charge(100);
    c.check(w.balance == -600, || format!("charge into debt: {}", w.balance));
    w.earn(1000);
    c.check(w.balance == 400, || format!("earn: {}", w.balance));
    w.earn(-50);
    w.charge(-50);
    c.check(w.balance == 400 && w.pay(-5).is_ok() && w.balance == 400, || format!("negative amounts are 0: {}", w.balance));
    w.earn(i64::MAX);
    c.check(w.balance == MONEY_MAX, || format!("saturates at MONEY_MAX: {}", w.balance));
    w.charge(i64::MAX);
    c.check(w.balance == -MONEY_MAX, || format!("saturates at -MONEY_MAX: {}", w.balance));
    let f: Vec<String> = [350, -5, 0, 123_456, 100, -100_001].iter().map(|&v| format_money(v, ',')).collect();
    c.check(f == ["3,50", "-0,05", "0,00", "1234,56", "1,00", "-1000,01"], || format!("format_money {:?}", f));
}

const ITEMS: &str = "# Dinge des Uhrmachers
item zahnrad \"Zahnrad\" stack 10 weight 2
item uhrfeder \"Uhrfeder\" weight 5
item kiste \"Kiste\" @item.kiste weight 600 stack 1\n";

fn item_file(c: &mut Ctx) {
    let defs = ItemDefs::parse(ITEMS);
    let ok = defs.as_ref().is_ok_and(|d| {
        let z = d.get("zahnrad");
        let u = d.get("uhrfeder");
        let k = d.get("kiste");
        d.len() == 3
            && z.is_some_and(|z| z.stack == 10 && z.weight == 2 && z.name.text == "Zahnrad" && z.name.key() == "Zahnrad" && z.line == 2)
            && u.is_some_and(|u| u.stack == 1 && u.weight == 5)
            && k.is_some_and(|k| k.name.key() == "item.kiste" && k.weight == 600)
            && d.iter().map(|x| x.id.as_str()).collect::<Vec<_>>() == ["zahnrad", "uhrfeder", "kiste"]
    });
    c.check(ok, || format!("the item file: {:?}", defs));
    let cases: &[(&str, u32, u32, &str)] = &[
        ("item a \"A\"\nitem a \"B\"", 2, 6, "defined twice"),
        ("item a \"A\" stack 0", 1, 18, "within 1 and 1000000"),
        ("item a \"A\" farbe rot", 1, 12, "expected 'stack', 'weight' or the end"),
        ("item a", 1, 7, "expected the item's text in quotes"),
        ("ding a \"A\"", 1, 1, "expected 'item'"),
        ("item a \"A\" stack 2 stack 3", 1, 20, "'stack' twice"),
    ];
    let mut bad = Vec::new();
    for (src, line, col, msg) in cases {
        match ItemDefs::parse(src) {
            Ok(_) => bad.push(format!("{:?} parsed", src)),
            Err(e) => {
                if e.line != *line || e.column != *col || !e.message.contains(msg) {
                    bad.push(format!("{:?}: {}", src, e));
                }
            }
        }
    }
    c.check(bad.is_empty(), || format!("item file errors: {:?}", bad));
}

fn stacks(inv: &Inventory) -> Vec<(String, u32)> {
    inv.stacks().iter().map(|s| (s.item.clone(), s.count)).collect()
}

fn st(v: &[(&str, u32)]) -> Vec<(String, u32)> {
    v.iter().map(|(i, n)| (String::from(*i), *n)).collect()
}

fn inventory_hand(c: &mut Ctx) {
    let Ok(defs) = ItemDefs::parse(ITEMS) else {
        c.check(false, || String::from("items"));
        return;
    };
    let mut inv = Inventory::new(4, 1000);
    let r = inv.add(&defs, "zahnrad", 25);
    c.check(r.is_ok() && stacks(&inv) == st(&[("zahnrad", 10), ("zahnrad", 10), ("zahnrad", 5)]), || format!("25 Zahnräder: {:?}", stacks(&inv)));
    let r = inv.add(&defs, "uhrfeder", 2);
    c.check(r == Err(InventoryError::NoSlot { item: String::from("uhrfeder"), slots_needed: 2 }) && inv.slots() == 3, || format!("2 Uhrfedern in 1 slot: {:?}", r));
    let r = inv.add(&defs, "uhrfeder", 1);
    c.check(r.is_ok() && inv.slots() == 4, || format!("1 Uhrfeder: {:?}", r));
    let r = inv.add(&defs, "zahnrad", 5);
    c.check(r.is_ok() && stacks(&inv) == st(&[("zahnrad", 10), ("zahnrad", 10), ("zahnrad", 10), ("uhrfeder", 1)]), || format!("5 more fill the last stack: {:?}", stacks(&inv)));
    let r = inv.add(&defs, "zahnrad", 1);
    c.check(r == Err(InventoryError::NoSlot { item: String::from("zahnrad"), slots_needed: 1 }), || format!("a 31st: {:?}", r));
    let r = inv.take("zahnrad", 12);
    c.check(r.is_ok() && stacks(&inv) == st(&[("zahnrad", 10), ("zahnrad", 8), ("uhrfeder", 1)]), || format!("take 12 from the last stacks: {:?}", stacks(&inv)));
    c.check(inv.weight(&defs) == 18 * 2 + 5 && inv.count("zahnrad") == 18, || format!("weight {}", inv.weight(&defs)));
    let r = inv.add(&defs, "kiste", 1);
    c.check(r.is_ok() && inv.weight(&defs) == 641, || format!("a Kiste: {:?}", r));
    let r = inv.add(&defs, "kiste", 1);
    c.check(r == Err(InventoryError::NoSlot { item: String::from("kiste"), slots_needed: 1 }), || format!("a second Kiste: {:?}", r));
    let r = inv.take("uhrfeder", 2);
    c.check(r == Err(InventoryError::NotEnough { item: String::from("uhrfeder"), have: 1, need: 2 }) && inv.count("uhrfeder") == 1, || format!("take 2 of 1: {:?}", r));
    let r = inv.add(&defs, "brot", 1);
    c.check(r == Err(InventoryError::UnknownItem(String::from("brot"))), || format!("unknown: {:?}", r));
    inv.max_slots = u32::MAX;
    let r = inv.add(&defs, "kiste", 1);
    c.check(r == Err(InventoryError::TooHeavy { item: String::from("kiste"), weight: 1241 }), || format!("too heavy: {:?}", r));
    let r = inv.take("uhrfeder", 1);
    c.check(r.is_ok() && stacks(&inv) == st(&[("zahnrad", 10), ("zahnrad", 8), ("kiste", 1)]), || format!("an empty stack leaves its slot: {:?}", stacks(&inv)));
}

/// the inventory's rules written out: fill the item's stacks in slot order, then new ones at the end; take from
/// the last; an empty stack goes
struct Model {
    stacks: Vec<(usize, u64)>,
    slots: u64,
    weight: u64,
}

fn inventory_model(c: &mut Ctx) {
    let names = ["zahnrad", "uhrfeder", "kiste", "schraube"];
    let sizes = [10u64, 1, 1, 50];
    let weights = [2u64, 5, 600, 1];
    let src = "item zahnrad \"Zahnrad\" stack 10 weight 2\nitem uhrfeder \"Uhrfeder\" weight 5\nitem kiste \"Kiste\" weight 600\nitem schraube \"Schraube\" stack 50 weight 1\n";
    let Ok(defs) = ItemDefs::parse(src) else {
        c.check(false, || String::from("items"));
        return;
    };
    let mut r = Rng::new(23);
    let mut inv = Inventory::new(12, 5000);
    let mut m = Model { stacks: Vec::new(), slots: 12, weight: 5000 };
    let (mut bad, mut first, mut refused, mut n_ops) = (0u32, None, 0u32, 0u32);
    for step in 0..c.n(20_000) {
        let i = r.below(4);
        let big = r.below(4) == 0;
        let n = 1 + r.below(if big { 60 } else { 8 }) as u64;
        let add = r.below(2) == 0;
        n_ops += 1;
        // the model
        let total = |m: &Model, i: usize| m.stacks.iter().filter(|s| s.0 == i).map(|s| s.1).sum::<u64>();
        let want_ok = if add {
            let room: u64 = m.stacks.iter().filter(|s| s.0 == i).map(|s| sizes[i] - s.1).sum();
            let new = n.saturating_sub(room).div_ceil(sizes[i]);
            let w: u64 = m.stacks.iter().map(|s| weights[s.0] * s.1).sum::<u64>() + weights[i] * n;
            m.stacks.len() as u64 + new <= m.slots && w <= m.weight
        } else {
            total(&m, i) >= n
        };
        if want_ok && add {
            let mut rest = n;
            for s in m.stacks.iter_mut().filter(|s| s.0 == i) {
                let k = rest.min(sizes[i] - s.1);
                s.1 += k;
                rest -= k;
            }
            while rest > 0 {
                let k = rest.min(sizes[i]);
                m.stacks.push((i, k));
                rest -= k;
            }
        } else if want_ok {
            let mut rest = n;
            let mut j = m.stacks.len();
            while rest > 0 && j > 0 {
                j -= 1;
                if m.stacks[j].0 == i {
                    let k = rest.min(m.stacks[j].1);
                    m.stacks[j].1 -= k;
                    rest -= k;
                    if m.stacks[j].1 == 0 {
                        m.stacks.remove(j);
                    }
                }
            }
        }
        // the library
        let got = if add { inv.add(&defs, names[i], n as u32) } else { inv.take(names[i], n as u32) };
        refused += got.is_err() as u32;
        let same = got.is_ok() == want_ok
            && inv.stacks().len() == m.stacks.len()
            && inv.stacks().iter().zip(&m.stacks).all(|(a, b)| a.item == names[b.0] && a.count as u64 == b.1);
        // the closed form: every stack of an item full but its last
        let closed = (0..4).all(|k| {
            let cnt = total(&m, k);
            m.stacks.iter().filter(|s| s.0 == k).count() as u64 == cnt.div_ceil(sizes[k]) && inv.count(names[k]) as u64 == cnt
        });
        if !same || !closed {
            bad += 1;
            first.get_or_insert_with(|| format!("step {}: {} {} {} -> {:?}, model {:?}", step, if add { "add" } else { "take" }, n, names[i], got, m.stacks));
        }
        // now and then other limits
        if step % 997 == 0 {
            let (s, w) = (4 + r.below(12) as u32, 500 + r.below(6000) as u64);
            inv.max_slots = s;
            inv.max_weight = w;
            m.slots = s as u64;
            m.weight = w;
        }
    }
    c.check(bad == 0, || format!("{} of {} steps differ from the model; first: {:?}", bad, n_ops, first));
    c.check(refused > 0 && refused < n_ops, || format!("refused {} of {}", refused, n_ops));
}

pub const QUESTS: &str = "# Aufträge zum Testen
quest taschenuhr \"Die Taschenuhr\" @quest.taschenuhr
  step feder \"Besorge eine Unruhfeder.\" when has(unruhfeder) and flag(feder.bezahlt)
  step reparieren \"Repariere die Uhr.\" when flag(uhr.repariert) do take unruhfeder
  step zurueck \"Bring die Uhr zurück.\"
  reward earn 800; set ruf.uhrmacher
  reward give zahnrad 3
  fail when flag(uhr.verloren)

quest brief \"Ein Brief\"
  start when flag(brief.gefunden)
  step lesen \"Lies den Brief.\" when counter(gelesen) >= 2\n";

const Q_ITEMS: &str = "item unruhfeder \"Unruhfeder\" weight 1\nitem zahnrad \"Zahnrad\" stack 10 weight 2\nitem taschenuhr \"Taschenuhr\" weight 80\n";

fn quest_file(c: &mut Ctx) {
    let q = QuestDefs::parse(QUESTS);
    let ok = q.as_ref().is_ok_and(|q| {
        let t = q.get("taschenuhr");
        let b = q.get("brief");
        q.len() == 2
            && t.is_some_and(|t| {
                t.steps.len() == 3
                    && t.title.key() == "quest.taschenuhr"
                    && t.steps[0].when.as_ref().is_some_and(|c| c.source() == "has ( unruhfeder ) and flag ( feder.bezahlt )")
                    && t.steps[1].effects.list.len() == 1
                    && t.steps[2].when.is_none()
                    && t.reward.list.len() == 3
                    && t.fail_when.is_some()
                    && t.start_when.is_none()
                    && t.step_index("zurueck") == Some(2)
                    && t.line == 2
                    && t.steps[1].line == 4
            })
            && b.is_some_and(|b| b.start_when.is_some() && b.steps.len() == 1)
    });
    c.check(ok, || format!("the quest file: {:?}", q.as_ref().err()));
    let cases: &[(&str, u32, u32, &str)] = &[
        ("quest a \"A\"\nquest b \"B\"\n  step s \"S\"", 1, 1, "has no step"),
        ("quest a \"A\"\n  step s \"S\"\n  step s \"T\"", 3, 8, "in the quest twice"),
        ("  step s \"S\"", 1, 3, "expected 'quest'"),
        ("quest a \"A\"\n  step s \"S\"\n  fail when true\n  fail when false", 4, 1, "'fail when' twice"),
        ("quest a \"A\"\n  step s \"S\" when money", 2, 19, "must be yes or no"),
        ("quest a \"A\"\n  step s \"S\" do kaufe x", 2, 17, "unknown effect"),
        ("quest a \"A\"\n  belohnung earn 5", 2, 3, "expected 'step', 'reward'"),
        ("quest a \"A\"\n  step s \"S\"\nquest a \"B\"", 3, 7, "defined twice"),
    ];
    let mut bad = Vec::new();
    for (src, line, col, msg) in cases {
        match QuestDefs::parse(src) {
            Ok(_) => bad.push(format!("{:?} parsed", src)),
            Err(e) => {
                if e.line != *line || e.column != *col || !e.message.contains(msg) {
                    bad.push(format!("{:?}: {}", src, e));
                }
            }
        }
    }
    c.check(bad.is_empty(), || format!("quest file errors: {:?}", bad));
}

pub fn story() -> Option<Story> {
    Some(Story::new(ItemDefs::parse(Q_ITEMS).ok()?, QuestDefs::parse(QUESTS).ok()?))
}

fn fx(s: &str) -> Effects {
    Effects::parse(s).unwrap_or_default()
}

fn quest_flow(c: &mut Ctx) {
    let Some(mut s) = story() else {
        c.check(false, || String::from("story"));
        return;
    };
    s.update();
    c.check(s.take_events().is_empty() && s.quest_state("taschenuhr") == QuestState::NotStarted, || String::from("nothing starts by itself"));
    let r = s.apply(&fx("start taschenuhr; give taschenuhr; earn 500"));
    let ev = s.take_events();
    let want = alloc::vec![
        StoryEvent::QuestStarted(String::from("taschenuhr")),
        StoryEvent::Items { item: String::from("taschenuhr"), from: 0, to: 1 },
        StoryEvent::Money { from: 0, to: 500 },
    ];
    c.check(r.is_ok() && ev == want && s.quest_state("taschenuhr") == QuestState::Active(0), || format!("start: {:?} {:?}", r, ev));
    // a second start changes nothing
    let r = s.apply(&fx("start taschenuhr"));
    c.check(r.is_ok() && s.take_events().is_empty() && s.state.started == 1, || String::from("start twice"));
    // the step's condition: the item alone is not enough
    let _ = s.apply(&fx("give unruhfeder"));
    s.update();
    c.check(s.quest_state("taschenuhr") == QuestState::Active(0), || String::from("feder without paying"));
    let _ = s.apply(&fx("pay 350; set feder.bezahlt"));
    s.take_events();
    s.update();
    let ev = s.take_events();
    c.check(s.quest_state("taschenuhr") == QuestState::Active(1) && ev == [StoryEvent::QuestStep { quest: String::from("taschenuhr"), step: 1 }], || format!("step 1: {:?}", ev));
    // the journal
    let _ = s.apply(&fx("set brief.gefunden"));
    s.update();
    s.take_events();
    let j = s.journal();
    let ok = j.len() == 2
        && j[0].quest == "taschenuhr"
        && j[0].title.text == "Die Taschenuhr"
        && j[0].current.is_some_and(|t| t.text == "Repariere die Uhr.")
        && j[0].done.iter().map(|t| t.text.as_str()).collect::<Vec<_>>() == ["Besorge eine Unruhfeder."]
        && j[1].quest == "brief"
        && j[1].state == QuestState::Active(0);
    c.check(ok, || format!("journal {:?}", j));
    // two steps in one update: the repair takes the feder, step 3 has no condition
    let _ = s.apply(&fx("set uhr.repariert"));
    s.take_events();
    s.update();
    let ev = s.take_events();
    let want = alloc::vec![
        StoryEvent::QuestStep { quest: String::from("taschenuhr"), step: 2 },
        StoryEvent::Items { item: String::from("unruhfeder"), from: 1, to: 0 },
    ];
    c.check(ev == want && s.quest_state("taschenuhr") == QuestState::Active(2), || format!("step 2: {:?}", ev));
    // the last step by the effect advance: done, the reward
    let r = s.apply(&fx("take taschenuhr; advance taschenuhr"));
    let ev = s.take_events();
    let want = alloc::vec![
        StoryEvent::Items { item: String::from("taschenuhr"), from: 1, to: 0 },
        StoryEvent::QuestDone(String::from("taschenuhr")),
        StoryEvent::Money { from: 150, to: 950 },
        StoryEvent::Flag { name: String::from("ruf.uhrmacher"), on: true },
        StoryEvent::Items { item: String::from("zahnrad"), from: 0, to: 3 },
    ];
    c.check(r.is_ok() && ev == want && s.quest_state("taschenuhr") == QuestState::Done, || format!("done: {:?} {:?}", r, ev));
    let r = s.apply(&fx("advance taschenuhr"));
    c.check(matches!(&r, Err(e) if e.kind == EffectErrorKind::QuestNotActive(String::from("taschenuhr"))), || format!("advance a done quest: {:?}", r));
    let r = s.apply(&fx("start nirgends"));
    c.check(matches!(&r, Err(e) if e.kind == EffectErrorKind::UnknownQuest(String::from("nirgends"))), || format!("unknown quest: {:?}", r));
    let j = s.journal();
    c.check(j.len() == 2 && j[0].state == QuestState::Done && j[0].done.len() == 3 && j[0].current.is_none(), || format!("journal at the end {:?}", j));
    // brief: counter conditions; fail when on another story
    let _ = s.apply(&fx("counter gelesen += 1"));
    s.update();
    c.check(s.quest_state("brief") == QuestState::Active(0), || String::from("brief after 1"));
    let _ = s.apply(&fx("counter gelesen += 1"));
    s.update();
    c.check(s.quest_state("brief") == QuestState::Done, || String::from("brief after 2"));
    let Some(mut s2) = story() else { return };
    let _ = s2.apply(&fx("start taschenuhr; set uhr.verloren"));
    s2.take_events();
    s2.update();
    let ev = s2.take_events();
    c.check(s2.quest_state("taschenuhr") == QuestState::Failed && ev == [StoryEvent::QuestFailed(String::from("taschenuhr"))], || format!("fail when: {:?}", ev));
    c.check(s2.journal().first().is_some_and(|j| j.state == QuestState::Failed && j.done.is_empty()), || String::from("a failed quest in the journal"));
}

fn all_or_nothing(c: &mut Ctx) {
    let Some(mut s) = story() else { return };
    let _ = s.apply(&fx("earn 100"));
    s.take_events();
    let before = s.state.clone();
    let r = s.apply(&fx("set a; counter b += 3; give zahnrad 4; start taschenuhr; pay 200; set c"));
    let ok = matches!(&r, Err(e) if e.index == 4 && e.kind == EffectErrorKind::NotEnoughMoney(NotEnoughMoney { have: 100, need: 200 }));
    c.check(ok && s.state == before && s.events().is_empty(), || format!("refused as a whole: {:?}", r));
    s.apply_or_report(&fx("take zahnrad"));
    let ev = s.take_events();
    c.check(ev.len() == 1 && matches!(&ev[0], StoryEvent::Refused(e) if e.index == 0), || format!("apply_or_report: {:?}", ev));
    let r = s.apply(&fx("give brot"));
    c.check(matches!(&r, Err(e) if e.kind == EffectErrorKind::Inventory(InventoryError::UnknownItem(String::from("brot")))), || format!("unknown item {:?}", r));
    // flags and counters report changes only
    let _ = s.apply(&fx("set a; set a; clear b; counter n = 0; counter n += 2; counter n += 0"));
    let ev = s.take_events();
    let want = alloc::vec![StoryEvent::Flag { name: String::from("a"), on: true }, StoryEvent::Counter { name: String::from("n"), value: 2 }];
    c.check(ev == want, || format!("changes only: {:?}", ev));
}

fn blocked_and_deep(c: &mut Ctx) {
    // the reward does not fit: the quest stays at its step, reported once, done once there is room
    let Some(mut s) = story() else { return };
    s.state.inventory = Inventory::new(2, u64::MAX);
    let _ = s.apply(&fx("start taschenuhr; give taschenuhr; give unruhfeder; advance taschenuhr; advance taschenuhr"));
    s.take_events();
    c.check(s.quest_state("taschenuhr") == QuestState::Active(2) && s.state.inventory.slots() == 1, || format!("at the last step: {:?}", s.quest_state("taschenuhr")));
    s.state.inventory.max_slots = 1;
    let r = s.apply(&fx("advance taschenuhr"));
    c.check(r.is_err() && s.quest_state("taschenuhr") == QuestState::Active(2), || String::from("no room for the reward"));
    // a step with a condition that holds while the reward cannot be given
    let Some(mut s) = story() else { return };
    s.state.inventory = Inventory::new(1, u64::MAX);
    let _ = s.apply(&fx("start taschenuhr; give taschenuhr; set feder.bezahlt"));
    s.take_events();
    // the feder does not fit: step 1's condition never holds; the quest waits without a report
    s.update();
    c.check(s.quest_state("taschenuhr") == QuestState::Active(0) && s.take_events().is_empty(), || String::from("waiting"));
    // a quest whose step effects cannot apply: blocked once
    let src = "quest q \"Q\"\n  step a \"A\" when flag(go) do give kiste\nquest r \"R\"\n  step a \"A\"\n";
    let items = "item kiste \"Kiste\" weight 10\n";
    let (Ok(i), Ok(q)) = (ItemDefs::parse(items), QuestDefs::parse(src)) else {
        c.check(false, || String::from("blocked defs"));
        return;
    };
    let mut s = Story::new(i, q);
    s.state.inventory = Inventory::new(0, u64::MAX);
    let _ = s.apply(&fx("start q; set go"));
    s.take_events();
    s.update();
    s.update();
    let ev = s.take_events();
    let once = ev.len() == 1 && matches!(&ev[0], StoryEvent::Blocked { quest, .. } if quest == "q");
    c.check(once && s.state.quests.get("q").is_some_and(|p| p.blocked), || format!("blocked once: {:?}", ev));
    s.state.inventory.max_slots = 1;
    s.update();
    let ev = s.take_events();
    c.check(s.quest_state("q") == QuestState::Done && s.state.quests.get("q").is_some_and(|p| !p.blocked) && ev.len() == 2, || format!("unblocked: {:?}", ev));
    // steps that advance their own quest: deeper than 16 is refused as a whole
    let mut deep = String::from("quest loop \"Schleife\"\n");
    for k in 0..20 {
        deep.push_str(&format!("  step s{} \"S\" do advance loop\n", k));
    }
    let Ok(q) = QuestDefs::parse(&deep) else {
        c.check(false, || String::from("deep defs"));
        return;
    };
    let mut s = Story::new(ItemDefs::default(), q);
    let _ = s.apply(&fx("start loop"));
    s.take_events();
    let r = s.apply(&fx("advance loop"));
    c.check(matches!(&r, Err(e) if e.kind == EffectErrorKind::TooDeep) && s.quest_state("loop") == QuestState::Active(0), || format!("too deep: {:?}", r));
}
