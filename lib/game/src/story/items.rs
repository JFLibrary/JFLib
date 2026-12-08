// items -- item definitions from a file and an inventory of stacks with a limit
//
//   file  := { "item" NAME TEXT { "stack" N | "weight" N } }       one item per line, in any order of its attributes
//            item uhrfeder "Uhrfeder" stack 10 weight 2
//            item taschenuhr "Taschenuhr" @item.taschenuhr weight 80
//   ItemDef { id, name, stack, weight }   stack: how many make one stack (1: not stackable, the default), weight in
//                                       grams (0 unless given)
//   Inventory { stacks, max_slots, max_weight }   a stack per slot, in the order they came; add fills the item's
//                                       stacks first (in slot order), then new slots at the end; take empties the
//                                       item's last stacks first, an empty stack leaves its slot (the others keep their
//                                       order).  So all of an item's stacks are full but its last.  add is all or
//                                       nothing: refused when the new slots or the weight would pass the limits

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::text::{Cursor, ParseError, Text, lex};

/// the most of an item one stack holds
pub const STACK_MAX: u32 = 1_000_000;

/// an item as the content defines it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDef {
    /// its name in conditions and effects
    pub id: String,
    /// its name for people
    pub name: Text,
    /// how many make one stack (1: not stackable)
    pub stack: u32,
    /// grams
    pub weight: u32,
    /// the line of the file
    pub line: u32,
}

/// the items of the content, in the order of their file
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemDefs {
    list: Vec<ItemDef>,
    index: BTreeMap<String, usize>,
}

impl ItemDefs {
    /// the items of a file
    pub fn parse(src: &str) -> Result<ItemDefs, ParseError> {
        let mut defs = ItemDefs::default();
        for line in lex(src)? {
            let mut c = Cursor::new(&line);
            if !c.eat_word("item") {
                return Err(c.expected("'item'"));
            }
            let id = c.expect_name("the item's name")?;
            if defs.index.contains_key(&id) {
                return Err(c.err_prev(&format!("the item '{}' is defined twice", id)));
            }
            let name = c.expect_text("the item's text in quotes")?;
            let (mut stack, mut weight) = (None, None);
            while !c.at_end() {
                if c.eat_word("stack") {
                    if stack.is_some() {
                        return Err(c.err_prev("'stack' twice"));
                    }
                    stack = Some(c.expect_int("the stack size", 1, STACK_MAX as i64)? as u32);
                } else if c.eat_word("weight") {
                    if weight.is_some() {
                        return Err(c.err_prev("'weight' twice"));
                    }
                    weight = Some(c.expect_int("the weight in grams", 0, 1_000_000_000)? as u32);
                } else {
                    return Err(c.expected("'stack', 'weight' or the end of the line"));
                }
            }
            defs.add(ItemDef { id, name, stack: stack.unwrap_or(1), weight: weight.unwrap_or(0), line: line.number });
        }
        Ok(defs)
    }

    /// an item from code (replaces one of the same id)
    pub fn add(&mut self, def: ItemDef) {
        match self.index.get(&def.id) {
            Some(&i) => self.list[i] = def,
            None => {
                self.index.insert(def.id.clone(), self.list.len());
                self.list.push(def);
            }
        }
    }

    /// the item of this id
    pub fn get(&self, id: &str) -> Option<&ItemDef> {
        self.index.get(id).and_then(|&i| self.list.get(i))
    }

    /// in the order of the file
    pub fn iter(&self) -> impl Iterator<Item = &ItemDef> + '_ {
        self.list.iter()
    }

    /// how many items
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// no item
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// every text, for a catalogue
    pub fn texts(&self) -> Vec<&Text> {
        self.list.iter().map(|d| &d.name).collect()
    }
}

/// a stack of one item in a slot
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    pub item: String,
    pub count: u32,
}

/// why the inventory refused
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InventoryError {
    /// the content does not define the item
    UnknownItem(String),
    /// more slots than max_slots
    NoSlot { item: String, slots_needed: u32 },
    /// heavier than max_weight
    TooHeavy { item: String, weight: u64 },
    /// fewer than asked for
    NotEnough { item: String, have: u32, need: u32 },
}

/// stacks of items in slots, with a limit of slots and of weight
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    stacks: Vec<Stack>,
    /// the most slots (u32::MAX: no limit)
    pub max_slots: u32,
    /// the most grams (u64::MAX: no limit)
    pub max_weight: u64,
}

impl Default for Inventory {
    fn default() -> Inventory {
        Inventory::unlimited()
    }
}

impl Inventory {
    /// empty, with these limits
    pub const fn new(max_slots: u32, max_weight: u64) -> Inventory {
        Inventory { stacks: Vec::new(), max_slots, max_weight }
    }

    /// empty, without limits
    pub const fn unlimited() -> Inventory {
        Inventory::new(u32::MAX, u64::MAX)
    }

    /// the stacks in slot order
    pub fn stacks(&self) -> &[Stack] {
        &self.stacks
    }

    /// slots in use
    pub fn slots(&self) -> u32 {
        self.stacks.len() as u32
    }

    /// how many of the item there are
    pub fn count(&self, item: &str) -> u32 {
        let n: u64 = self.stacks.iter().filter(|s| s.item == item).map(|s| s.count as u64).sum();
        n.min(u32::MAX as u64) as u32
    }

    /// grams of all stacks (items the definitions do not know weigh nothing)
    pub fn weight(&self, defs: &ItemDefs) -> u64 {
        self.stacks.iter().map(|s| defs.get(&s.item).map_or(0, |d| d.weight as u64) * s.count as u64).fold(0u64, |a, b| a.saturating_add(b))
    }

    /// would add(defs, item, n) succeed; Ok gives the number of new slots
    pub fn can_add(&self, defs: &ItemDefs, item: &str, n: u32) -> Result<u32, InventoryError> {
        let Some(def) = defs.get(item) else {
            return Err(InventoryError::UnknownItem(String::from(item)));
        };
        let size = def.stack.max(1) as u64;
        let room: u64 = self.stacks.iter().filter(|s| s.item == item).map(|s| size.saturating_sub(s.count as u64)).sum();
        let rest = (n as u64).saturating_sub(room);
        let new = rest.div_ceil(size);
        if (self.stacks.len() as u64).saturating_add(new) > self.max_slots as u64 {
            return Err(InventoryError::NoSlot { item: String::from(item), slots_needed: new.min(u32::MAX as u64) as u32 });
        }
        if (self.count(item) as u64).saturating_add(n as u64) > u32::MAX as u64 {
            return Err(InventoryError::NoSlot { item: String::from(item), slots_needed: u32::MAX });
        }
        let w = self.weight(defs).saturating_add(def.weight as u64 * n as u64);
        if w > self.max_weight {
            return Err(InventoryError::TooHeavy { item: String::from(item), weight: w });
        }
        Ok(new as u32)
    }

    /// n of the item in: its stacks filled in slot order, then new stacks at the end; refused as a whole
    pub fn add(&mut self, defs: &ItemDefs, item: &str, n: u32) -> Result<(), InventoryError> {
        self.can_add(defs, item, n)?;
        let size = defs.get(item).map_or(1, |d| d.stack.max(1));
        let mut rest = n;
        for s in self.stacks.iter_mut().filter(|s| s.item == item) {
            let take = rest.min(size.saturating_sub(s.count));
            s.count += take;
            rest -= take;
        }
        while rest > 0 {
            let k = rest.min(size);
            self.stacks.push(Stack { item: String::from(item), count: k });
            rest -= k;
        }
        Ok(())
    }

    /// n of the item out: its last stacks first; refused as a whole when there are fewer
    pub fn take(&mut self, item: &str, n: u32) -> Result<(), InventoryError> {
        let have = self.count(item);
        if have < n {
            return Err(InventoryError::NotEnough { item: String::from(item), have, need: n });
        }
        let mut rest = n;
        let mut i = self.stacks.len();
        while rest > 0 && i > 0 {
            i -= 1;
            if self.stacks[i].item != item {
                continue;
            }
            let k = rest.min(self.stacks[i].count);
            self.stacks[i].count -= k;
            rest -= k;
            if self.stacks[i].count == 0 {
                self.stacks.remove(i);
            }
        }
        Ok(())
    }

    /// the stacks as they were saved (Story's state); empty stacks are refused
    pub(crate) fn set_stacks(&mut self, stacks: Vec<Stack>) {
        self.stacks = stacks;
    }
}

impl core::fmt::Display for InventoryError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            InventoryError::UnknownItem(i) => write!(f, "unknown item '{}'", i),
            InventoryError::NoSlot { item, slots_needed } => write!(f, "no room for '{}' ({} more slots)", item, slots_needed),
            InventoryError::TooHeavy { item, weight } => write!(f, "'{}' too heavy ({} g in all)", item, weight),
            InventoryError::NotEnough { item, have, need } => write!(f, "{} of '{}' needed, {} there", need, item, have),
        }
    }
}
