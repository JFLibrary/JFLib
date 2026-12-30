// page -- the page file of a store (data.jfs): pages of 4 KiB, two meta slots written in turn,
// the check of every page kept in the pointer to it (a Merkle tree from the meta page down), a
// cache of checked pages and the free pages
//
//   page        plain:  content (CONTENT = 4056 bytes) | 40 zero bytes
//               sealed: nonce:24 | XChaCha20-Poly1305(content) | tag:16 (seal.rs)
//   Ptr         page:u32 | check:16 -- plain: xxHash64 of the content twice, the seeds bound to
//               the page (damage and pages from another time, not a deliberate change: anyone
//               could compute a hash again; BLAKE3 took 20 us a page), sealed: the tag.  Page 0
//               is "none": a meta slot is never a page of a tree
//   meta slot   pages 0 and 1, written in turn (the first meta page of a file into both); a
//               slot that does not check out says nothing (its generation neither); open
//               takes the valid one with the higher
//               generation
//               plain:  "JFS1" | body | BLAKE3("JFS1" | body)
//               sealed: "JFE1" | key id:16 | generation:u64 | seq:u64 | nonce:24 | sealed(body),
//                       AAD the 36 bytes before the nonce (generation and seq as in the body)
//               body:   version:u32 | page size:u32 | generation:u64 | seq:u64 | pages:u32 |
//                       catalog Ptr | free list Ptr | 64 bytes kept for later (zero)
//   free list   a chain of pages: kind 4 | runs:u16 | next Ptr | (first:u32, count:u32) per run
//
// A transaction (begin .. commit or abort) writes only pages the meta page before it does not
// use: free ones or ones past the end.  A page it releases that the meta page before uses is
// free once its own meta page is durable (until then a torn meta page falls back to the one
// before, which needs it) and stays in the file until the next commit (a repair may still take
// the meta page before); a page it wrote itself is free again at once.  commit writes the free
// list, syncs, writes the meta page into the other slot and syncs again; abort gives back the
// pages the transaction wrote.  A meta page that could not be written or synced may still be on
// the disk: the pager is broken then and the store takes no more writes until it is opened
// again.  Every page read from the disk is checked against the pointer to it and its form
// (btree::valid) before it is used or cached.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::btree::Faults;
use crate::seal::Keys;
use crate::{StoreError, StoreResult, ENCRYPTED, NOT_ENCRYPTED, OTHER_KEY};

/// the size of a page on the disk
pub(crate) const PAGE: usize = 4096;
/// what a page holds (the rest: nonce and tag of a sealed page)
pub(crate) const CONTENT: usize = PAGE - 40;
/// the size of a pointer: page:u32 | check:16
pub(crate) const PTR: usize = 20;
/// the kind of a page of the free list
pub(crate) const FREE_PAGE: u8 = 4;
pub(crate) const FREE_HEAD: usize = 1 + 2 + PTR;
const RUNS_PER_PAGE: usize = (CONTENT - FREE_HEAD) / 8;
const META_PLAIN: &[u8; 4] = b"JFS1";
const META_SEALED: &[u8; 4] = b"JFE1";
const VERSION: u32 = 1;
const BODY: usize = 4 + 4 + 8 + 8 + 4 + PTR + PTR + 64;
const SEALED_HEAD: usize = 4 + 16 + 8 + 8;
/// at least this many pages fit in the cache
const MIN_CACHE: usize = 64;

/// a page and the check of its content
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ptr {
    pub page: u32,
    pub check: [u8; 16],
}

impl Ptr {
    pub fn put(p: Option<Ptr>, out: &mut Vec<u8>) {
        match p {
            Some(p) => {
                out.extend_from_slice(&p.page.to_le_bytes());
                out.extend_from_slice(&p.check);
            }
            None => out.extend_from_slice(&[0u8; PTR]),
        }
    }

    /// the pointer at the start of b (at least PTR bytes); page 0 is none
    pub fn get(b: &[u8]) -> Option<Ptr> {
        let page = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let mut check = [0u8; 16];
        check.copy_from_slice(&b[4..PTR]);
        (page != 0).then_some(Ptr { page, check })
    }
}

/// what a meta page says
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Meta {
    pub generation: u64,
    pub seq: u64,
    pub pages: u32,
    pub catalog: Option<Ptr>,
    pub free: Option<Ptr>,
}

/// what open found in the file
pub(crate) enum Found {
    /// no file or an empty one
    New,
    /// the newest valid meta page, and what the other slot says (Claim)
    Meta(Meta, Claim),
    /// bytes but no valid meta page: the size of the file and the highest generation a slot
    /// claims (None: both slots empty -- a conversion or repair that did not finish)
    Damaged(u64, Option<u64>),
}

/// what the other meta slot says beside the newest valid one
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Claim {
    /// nothing against it: a valid older one
    None,
    /// bytes that do not check out, or an empty slot: nothing in them can be trusted, so they
    /// may be a newer meta page (damage, or a crash while it was written) -- a fallback only
    /// where the log goes on from the one before without a gap (every meta page has a seq of
    /// its own: lib.rs marks the ones no transaction leads up to)
    Newer,
    /// another valid meta page of the same generation that differs (a copy of the same page is
    /// what a new file and vacuum write): neither proves it is the newer -- the one with the
    /// higher seq is taken as Newer would be; `true` for a tie (the same seq too), where not
    /// even a log that goes on decides between them, and neither page may be written over by
    /// the copy of a first open
    Conflict(bool),
}

fn damaged(what: String) -> StoreError {
    StoreError::Corrupt(what)
}

/// the generation and seq the bytes of a meta slot that does not check out claim, unchecked
/// (u64::MAX and None: they cannot be read)
fn claimed(b: &[u8]) -> (u64, Option<u64>) {
    let at = if b.starts_with(META_SEALED) {
        20
    } else if b.starts_with(META_PLAIN) {
        4 + 8
    } else {
        return (u64::MAX, None);
    };
    let num = |i: usize| b.get(i..i + 8).map(|g| u64::from_le_bytes([g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7]]));
    (num(at).unwrap_or(u64::MAX), num(at + 8))
}

fn page_check(page: u32, content: &[u8]) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&compress::xxh64(content, 0x4a46_5031_0000_0000 | page as u64).to_le_bytes());
    out[8..].copy_from_slice(&compress::xxh64(content, (page as u64) ^ 0x9e37_79b9_7f4a_7c15).to_le_bytes());
    out
}

/// free pages as runs: first -> count
#[derive(Clone, Default)]
pub(crate) struct Runs {
    m: BTreeMap<u32, u32>,
    n: u64,
}

impl Runs {
    fn end(s: u32, l: u32) -> u64 {
        s as u64 + l as u64
    }

    pub fn len(&self) -> u64 {
        self.n
    }

    pub fn insert(&mut self, id: u32) {
        let (mut start, mut len) = (id, 1u32);
        if let Some((&s, &l)) = self.m.range(..=id).next_back() {
            if (id as u64) < Runs::end(s, l) {
                return;
            }
            if Runs::end(s, l) == id as u64 {
                self.m.remove(&s);
                start = s;
                len += l;
            }
        }
        if let Some(next) = id.checked_add(1) {
            if let Some(l) = self.m.remove(&next) {
                len += l;
            }
        }
        self.m.insert(start, len);
        self.n += 1;
    }

    /// whether a run holds a page that is there already
    fn overlaps(&self, s: u32, l: u32) -> bool {
        let before = self.m.range(..=s).next_back().is_some_and(|(&a, &b)| Runs::end(a, b) > s as u64);
        let after = self.m.range(s..).next().is_some_and(|(&a, _)| (a as u64) < Runs::end(s, l));
        l > 0 && (before || after)
    }

    /// one page -> false when it is there already
    pub fn add(&mut self, id: u32) -> bool {
        let new = !self.overlaps(id, 1);
        if new {
            self.insert(id);
        }
        new
    }

    /// a whole run of the stored free list -> false when it overlaps one there
    fn insert_run(&mut self, s: u32, l: u32) -> bool {
        if l == 0 {
            return true;
        }
        if self.overlaps(s, l) {
            return false;
        }
        self.m.insert(s, l);
        self.n += l as u64;
        true
    }

    pub fn remove(&mut self, id: u32) -> bool {
        let Some((&s, &l)) = self.m.range(..=id).next_back() else { return false };
        if id as u64 >= Runs::end(s, l) {
            return false;
        }
        self.m.remove(&s);
        if id > s {
            self.m.insert(s, id - s);
        }
        let after = (Runs::end(s, l) - id as u64 - 1) as u32;
        if after > 0 {
            self.m.insert(id + 1, after);
        }
        self.n -= 1;
        true
    }

    fn pop_first(&mut self) -> Option<u32> {
        let (&s, _) = self.m.iter().next()?;
        self.remove(s);
        Some(s)
    }

    fn first_n(&self, k: usize) -> Vec<u32> {
        self.m.iter().flat_map(|(&s, &l)| s..s.saturating_add(l)).take(k).collect()
    }

    /// the last run when it ends at `end`: take it off -> its first page
    fn cut_tail(&mut self, end: u32) -> Option<u32> {
        let (&s, &l) = self.m.iter().next_back()?;
        if Runs::end(s, l) != end as u64 {
            return None;
        }
        self.m.remove(&s);
        self.n -= l as u64;
        Some(s)
    }

    fn runs(&self) -> Vec<(u32, u32)> {
        self.m.iter().map(|(&s, &l)| (s, l)).collect()
    }
}

/// checked page contents (CLOCK: a page read again since the hand passed it stays, a new one
/// starts unmarked, so one long scan does not push out the pages read again and again)
struct Cache {
    map: BTreeMap<u32, usize>,
    slots: Vec<Slot>,
    hand: usize,
    cap: usize,
}

struct Slot {
    page: u32,
    check: [u8; 16],
    data: Arc<[u8]>,
    used: bool,
}

impl Cache {
    fn new(bytes: usize) -> Cache {
        Cache { map: BTreeMap::new(), slots: Vec::new(), hand: 0, cap: (bytes / CONTENT).max(MIN_CACHE) }
    }

    fn get(&mut self, p: Ptr) -> Option<Arc<[u8]>> {
        let s = &mut self.slots[*self.map.get(&p.page)?];
        if s.check != p.check {
            return None;
        }
        s.used = true;
        Some(s.data.clone())
    }

    fn put(&mut self, page: u32, check: [u8; 16], data: Arc<[u8]>) {
        let slot = Slot { page, check, data, used: false };
        if let Some(&i) = self.map.get(&page) {
            self.slots[i] = slot;
            return;
        }
        if self.slots.len() < self.cap {
            self.map.insert(page, self.slots.len());
            self.slots.push(slot);
            return;
        }
        loop {
            let s = &mut self.slots[self.hand];
            if s.used {
                s.used = false;
                self.hand = (self.hand + 1) % self.cap;
                continue;
            }
            self.map.remove(&s.page);
            self.map.insert(page, self.hand);
            *s = slot;
            self.hand = (self.hand + 1) % self.cap;
            return;
        }
    }

    fn clear(&mut self) {
        self.map.clear();
        self.slots.clear();
        self.hand = 0;
    }
}

/// the page file
pub(crate) struct Pager {
    file: Option<plat::File>,
    pub path: String,
    pub keys: Option<Keys>,
    /// pages in use or free: the file's length in pages (with the two meta slots)
    pub pages: u32,
    free: Runs,
    /// released in this transaction, used by the meta page before it
    released: Vec<u32>,
    /// written in this transaction
    fresh: BTreeSet<u32>,
    /// the pages of the stored free list, and its first
    chain: Vec<u32>,
    free_root: Option<Ptr>,
    cache: Cache,
    pub generation: u64,
    /// the slot of the newest meta page, and that page as the store runs on it (check_meta
    /// compares the disk with it)
    slot: u32,
    active: Option<Meta>,
    durable: bool,
    /// a meta page could not be written or synced: it may be on the disk all the same
    pub broken: bool,
}

impl Pager {
    fn new(file: plat::File, path: &str, keys: Option<Keys>, cache: usize, durable: bool) -> Pager {
        Pager {
            file: Some(file),
            path: String::from(path),
            keys,
            pages: 2,
            free: Runs::default(),
            released: Vec::new(),
            fresh: BTreeSet::new(),
            chain: Vec::new(),
            free_root: None,
            cache: Cache::new(cache),
            generation: 0,
            slot: 1,
            active: None,
            durable,
            broken: false,
        }
    }

    /// open (or create) the file and read its meta slots
    pub fn open(path: &str, keys: Option<Keys>, cache: usize, durable: bool) -> StoreResult<(Pager, Found)> {
        let file = plat::File::open(path, plat::FO_RW).ok_or_else(|| StoreError::Io(format!("cannot open {}", path)))?;
        // (a size that cannot be read is no empty file: create() would empty it)
        let size = file.size().ok_or_else(|| StoreError::Io(format!("cannot read the size of {}", path)))?;
        let mut pg = Pager::new(file, path, keys, cache, durable);
        if size == 0 {
            return Ok((pg, Found::New));
        }
        let mut best: Option<(Meta, u32)> = None;
        let mut key_err = None;
        // the generation and seq a slot that does not check out claims -- unchecked, so for
        // Found::Damaged's first-create test only; beside a valid slot such a slot is Newer,
        // whatever it claims (a damaged generation proves no order)
        let mut claims: Option<(u64, Option<u64>)> = None;
        let mut empty = false;
        let mut conflict: Option<bool> = None;
        for slot in 0..2u32 {
            let b = pg.read_raw(slot)?;
            match pg.parse_meta(&b) {
                // two different meta pages of one generation (a copy of the same page is what a
                // new file and vacuum write): neither proves it is the newer one -- the one with
                // the higher seq is taken as a suspect, like one beside a damaged slot
                Ok(Some(m)) if best.is_some_and(|(o, _)| m.generation == o.generation && m != o) => {
                    let o = best.map_or(m, |(o, _)| o);
                    conflict = Some(m.seq == o.seq);
                    if m.seq > o.seq {
                        best = Some((m, slot));
                    }
                }
                Ok(Some(m)) if best.is_none_or(|(o, _)| m.generation > o.generation) => best = Some((m, slot)),
                Ok(Some(_)) => {}
                Ok(None) => {
                    // an empty slot (a new file's second one) claims nothing
                    if b.iter().any(|&x| x != 0) {
                        claims = claims.max(Some(claimed(&b)));
                    } else {
                        empty = true;
                    }
                }
                Err(e) => {
                    claims = Some((u64::MAX, None));
                    key_err = Some(e);
                }
            }
        }
        // both slots are written from the first meta page on: an empty one beside a valid one
        // was emptied, or the first meta page was cut off (lib.rs tells by wal.log)
        if empty && best.is_some() {
            claims = claims.max(Some((u64::MAX, None)));
        }
        match (best, key_err) {
            (Some((m, slot)), _) => {
                pg.slot = slot;
                pg.generation = m.generation;
                pg.active = Some(m);
                let claim = match (conflict, claims.is_some()) {
                    (Some(tie), _) => Claim::Conflict(tie),
                    (None, true) => Claim::Newer,
                    (None, false) => Claim::None,
                };
                Ok((pg, Found::Meta(m, claim)))
            }
            (None, Some(e)) => Err(e),
            (None, None) => Ok((pg, Found::Damaged(size, claims.map(|(g, _)| g)))),
        }
    }

    /// a new page file at `path` with both meta slots empty (an old one there is emptied): its
    /// first commit goes into both slots (vacuum, rekey; with create's empty store in one slot
    /// a damaged other one fell back to no records at all)
    pub fn create_at(path: &str, keys: Option<Keys>, cache: usize, durable: bool) -> StoreResult<Pager> {
        let file = plat::File::open(path, plat::FO_WRITE).ok_or_else(|| StoreError::Io(format!("cannot create {}", path)))?;
        let mut pg = Pager::new(file, path, keys, cache, durable);
        pg.blank()?;
        Ok(pg)
    }

    fn f(&self) -> StoreResult<&plat::File> {
        self.file.as_ref().ok_or_else(|| StoreError::Io(format!("{} is closed", self.path)))
    }

    fn io(&self, what: &str) -> StoreError {
        StoreError::Io(format!("cannot {} {}", what, self.path))
    }

    /// the bytes of page `id` as on the disk (shorter at the end of the file)
    fn read_raw(&self, id: u32) -> StoreResult<Vec<u8>> {
        let f = self.f()?;
        let mut b = vec![0u8; PAGE];
        let mut got = 0;
        while got < PAGE {
            match f.read_at(id as u64 * PAGE as u64 + got as u64, &mut b[got..]) {
                Some(0) => break,
                Some(n) => got += n,
                None => return Err(self.io("read")),
            }
        }
        b.truncate(got);
        Ok(b)
    }

    fn write_raw(&self, id: u32, b: &[u8]) -> StoreResult<()> {
        let f = self.f()?;
        let mut done = 0;
        while done < b.len() {
            match f.write_at(id as u64 * PAGE as u64 + done as u64, &b[done..]) {
                Some(n) if n > 0 => done += n,
                _ => return Err(self.io("write")),
            }
        }
        Ok(())
    }

    fn sync(&self) -> StoreResult<()> {
        if self.durable && !self.f()?.sync() {
            return Err(self.io("sync"));
        }
        Ok(())
    }

    /// a meta slot's bytes -> its meta page (None: empty or damaged; Err(Key) for one of the
    /// other kind or key, Err(Corrupt) for a version this code does not know)
    fn parse_meta(&self, b: &[u8]) -> StoreResult<Option<Meta>> {
        let Some(magic) = b.get(..4) else { return Ok(None) };
        let body = match &self.keys {
            None if magic == META_SEALED => return Err(StoreError::Key(String::from(ENCRYPTED))),
            Some(_) if magic == META_PLAIN => return Err(StoreError::Key(String::from(NOT_ENCRYPTED))),
            None if magic == META_PLAIN => {
                let Some(sum) = b.get(4 + BODY..4 + BODY + 32) else { return Ok(None) };
                if !crypto::ct_eq(&crypto::blake3::hash(&b[..4 + BODY]), sum) {
                    return Ok(None);
                }
                b[4..4 + BODY].to_vec()
            }
            Some(k) if magic == META_SEALED => {
                let Some(head) = b.get(..SEALED_HEAD) else { return Ok(None) };
                if !crypto::ct_eq(&head[4..20], &k.id) {
                    return Err(StoreError::Key(String::from(OTHER_KEY)));
                }
                let Some(rest) = b.get(SEALED_HEAD..SEALED_HEAD + 24 + BODY + 16) else { return Ok(None) };
                match k.open_meta(head, rest) {
                    Some(body) if body.len() == BODY && body[8..24] == head[20..36] => body,
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        };
        let u32_at = |i: usize| u32::from_le_bytes([body[i], body[i + 1], body[i + 2], body[i + 3]]);
        let u64_at = |i: usize| u64::from_le_bytes([body[i], body[i + 1], body[i + 2], body[i + 3], body[i + 4], body[i + 5], body[i + 6], body[i + 7]]);
        let (version, page) = (u32_at(0), u32_at(4));
        if version != VERSION || page as usize != PAGE {
            return Err(damaged(format!("{}: format version {} with pages of {} bytes (this code reads version {})", self.path, version, page, VERSION)));
        }
        let pages = u32_at(24);
        if pages < 2 {
            return Ok(None);
        }
        Ok(Some(Meta { generation: u64_at(8), seq: u64_at(16), pages, catalog: Ptr::get(&body[28..]), free: Ptr::get(&body[28 + PTR..]) }))
    }

    fn write_meta(&mut self, m: &Meta) -> StoreResult<()> {
        let slot = 1 - self.slot;
        let mut body = Vec::with_capacity(BODY);
        body.extend_from_slice(&VERSION.to_le_bytes());
        body.extend_from_slice(&(PAGE as u32).to_le_bytes());
        body.extend_from_slice(&m.generation.to_le_bytes());
        body.extend_from_slice(&m.seq.to_le_bytes());
        body.extend_from_slice(&m.pages.to_le_bytes());
        Ptr::put(m.catalog, &mut body);
        Ptr::put(m.free, &mut body);
        body.extend_from_slice(&[0u8; 64]);
        let mut b = match &self.keys {
            None => {
                let mut b = Vec::from(&META_PLAIN[..]);
                b.extend_from_slice(&body);
                let sum = crypto::blake3::hash(&b);
                b.extend_from_slice(&sum);
                b
            }
            Some(k) => {
                let mut b = Vec::from(&META_SEALED[..]);
                b.extend_from_slice(&k.id);
                b.extend_from_slice(&m.generation.to_le_bytes());
                b.extend_from_slice(&m.seq.to_le_bytes());
                let rest = k.seal_meta(&b, &body);
                b.extend_from_slice(&rest);
                b
            }
        };
        b.resize(PAGE, 0);
        self.write_raw(slot, &b)?;
        self.sync()?;
        self.slot = slot;
        self.generation = m.generation;
        self.active = Some(*m);
        Ok(())
    }

    /// write the newest meta page into the other slot too (a first open cut off after one slot)
    pub fn copy_meta(&mut self, m: &Meta) -> StoreResult<()> {
        self.write_meta(m)
    }

    /// make the file a new, empty store: generation 1, seq 0, no trees -- in both slots (slot 1
    /// first), so that a slot is empty only in a file whose first meta page was cut off
    pub fn create(&mut self) -> StoreResult<()> {
        self.blank()?;
        let m = Meta { generation: 1, seq: 0, pages: 2, catalog: None, free: None };
        self.slot = 0;
        self.write_meta(&m)?;
        self.write_meta(&m)
    }

    /// empty the file and leave both meta slots empty: it holds no store until the first commit
    /// (the conversion of a store of 0.2.2 writes into it so; one cut off leaves no meta page that
    /// could pass for a converted store)
    pub fn blank(&mut self) -> StoreResult<()> {
        if !self.f()?.set_len(0) {
            return Err(self.io("truncate"));
        }
        self.pages = 2;
        self.free = Runs::default();
        self.released.clear();
        self.fresh.clear();
        self.chain.clear();
        self.free_root = None;
        self.cache.clear();
        self.generation = 0;
        self.slot = 1;
        self.active = None;
        self.write_raw(0, &[0u8; PAGE])?;
        self.write_raw(1, &[0u8; PAGE])
    }

    /// forget the checked pages in memory: the next reads come from the disk (Store::check)
    pub fn drop_cache(&mut self) {
        self.cache.clear();
    }

    /// what is wrong with the meta slots on the disk now (an empty one too: both are written
    /// from the first meta page on)
    pub fn check_meta(&self, out: &mut Faults) {
        for slot in 0..2u32 {
            match self.read_raw(slot) {
                Ok(b) => match self.parse_meta(&b) {
                    // the active slot must hold the meta page the store runs on (an older one that
                    // checks out there would be the next open's fallback without a word), the
                    // other one no newer generation (the next open would take that) and no other
                    // page of the same one (the open takes slot 0 of two equal generations; a
                    // copy of the same page, as a new file and vacuum write, is fine)
                    Ok(Some(m)) => match self.active {
                        Some(a) if slot == self.slot && m != a => out.lost.push(format!("{}: meta slot {} holds generation {}, not the current {}", self.path, slot, m.generation, a.generation)),
                        Some(a) if slot != self.slot && m.generation > a.generation => out.lost.push(format!("{}: meta slot {} holds generation {}, newer than the current {}", self.path, slot, m.generation, a.generation)),
                        Some(a) if slot != self.slot && m.generation == a.generation && m != a => out.lost.push(format!("{}: meta slot {} holds another meta page of the current generation {}", self.path, slot, a.generation)),
                        _ => {}
                    },
                    Ok(None) => out.lost.push(format!("{}: meta slot {} does not check out", self.path, slot)),
                    Err(e) => out.lost.push(format!("{}: meta slot {}: {}", self.path, slot, e)),
                },
                Err(e) => out.push(e),
            }
        }
    }

    /// read the stored free list again (the allocator's state stays as it is) and against the
    /// pages in use, which btree::verify noted in `out` before
    pub fn check_free(&mut self, out: &mut Faults) {
        let mut p = self.free_root;
        let mut seen = Runs::default();
        let mut n = 0u32;
        while let Some(ptr) = p {
            let c = match self.read(ptr) {
                Ok(c) => c,
                Err(e) => return out.push(e),
            };
            n += 1;
            if c[0] != FREE_PAGE || n > self.pages {
                return out.lost.push(format!("{}: page {} is no page of the free list", self.path, ptr.page));
            }
            if !out.used.add(ptr.page) {
                return out.lost.push(format!("{}: page {} of the free list is used twice", self.path, ptr.page));
            }
            for i in 0..u16::from_le_bytes([c[1], c[2]]) as usize {
                let at = FREE_HEAD + 8 * i;
                let s = u32::from_le_bytes([c[at], c[at + 1], c[at + 2], c[at + 3]]);
                let l = u32::from_le_bytes([c[at + 4], c[at + 5], c[at + 6], c[at + 7]]);
                if s < 2 || Runs::end(s, l) > self.pages as u64 || !seen.insert_run(s, l) {
                    return out.lost.push(format!("{}: free pages {}+{} past the end or twice", self.path, s, l));
                }
            }
            p = Ptr::get(&c[3..]);
        }
        // a free page a tree or the list itself uses would be written over by the next checkpoint,
        // before its meta page
        for (&s, &l) in &seen.m {
            if out.used.overlaps(s, l) {
                return out.lost.push(format!("{}: free pages {}+{} hold one in use", self.path, s, l));
            }
        }
    }

    /// take the state of a meta page found by open: its length and free list (`lenient`: a free
    /// list that cannot be read is left out -- its pages stay unused until vacuum -- and named)
    pub fn load(&mut self, m: &Meta, lenient: bool) -> StoreResult<Option<String>> {
        self.pages = m.pages;
        self.free_root = m.free;
        let mut p = m.free;
        let r = (|| {
            while let Some(ptr) = p {
                let c = self.read(ptr)?;
                if c[0] != FREE_PAGE || self.chain.len() as u32 > self.pages {
                    return Err(damaged(format!("{}: page {} is no page of the free list", self.path, ptr.page)));
                }
                let n = u16::from_le_bytes([c[1], c[2]]) as usize;
                for i in 0..n {
                    let at = FREE_HEAD + 8 * i;
                    let s = u32::from_le_bytes([c[at], c[at + 1], c[at + 2], c[at + 3]]);
                    let l = u32::from_le_bytes([c[at + 4], c[at + 5], c[at + 6], c[at + 7]]);
                    if s < 2 || Runs::end(s, l) > self.pages as u64 || !self.free.insert_run(s, l) {
                        return Err(damaged(format!("{}: free pages {}+{} past the end or twice", self.path, s, l)));
                    }
                }
                self.chain.push(ptr.page);
                p = Ptr::get(&c[3..]);
            }
            Ok(())
        })();
        match r {
            Ok(()) => Ok(None),
            // (an I/O error ends the open: an open again reads the free list)
            Err(e @ StoreError::Corrupt(_)) if lenient => {
                self.free = Runs::default();
                self.chain.clear();
                self.free_root = None;
                Ok(Some(format!("the free list is lost ({}); its pages stay unused until vacuum", e)))
            }
            Err(e) => Err(e),
        }
    }

    /// the checked content of a page (CONTENT bytes)
    pub fn read(&mut self, p: Ptr) -> StoreResult<Arc<[u8]>> {
        if p.page < 2 || p.page >= self.pages {
            return Err(damaged(format!("{}: a pointer to page {} of {}", self.path, p.page, self.pages)));
        }
        if let Some(c) = self.cache.get(p) {
            return Ok(c);
        }
        let b = self.read_raw(p.page)?;
        if b.len() < PAGE {
            return Err(damaged(format!("{}: page {} is cut off", self.path, p.page)));
        }
        let content = match &self.keys {
            None if page_check(p.page, &b[..CONTENT]) == p.check => {
                let mut b = b;
                b.truncate(CONTENT);
                b
            }
            None => return Err(damaged(format!("{}: page {} does not match its check", self.path, p.page))),
            Some(k) => k.open_page(p.page, &b, &p.check).ok_or_else(|| damaged(format!("{}: page {} does not authenticate", self.path, p.page)))?,
        };
        if !crate::btree::valid(&content) {
            return Err(damaged(format!("{}: page {} is malformed", self.path, p.page)));
        }
        let c: Arc<[u8]> = Arc::from(content);
        self.cache.put(p.page, p.check, c.clone());
        Ok(c)
    }

    /// a page for this transaction to write
    pub fn alloc(&mut self) -> StoreResult<u32> {
        let id = match self.free.pop_first() {
            Some(id) => id,
            None => {
                let id = self.pages;
                self.pages = self.pages.checked_add(1).ok_or(StoreError::TooLarge)?;
                id
            }
        };
        self.fresh.insert(id);
        Ok(id)
    }

    /// write content (at most CONTENT bytes) into page `id` -> the pointer to it
    pub fn write(&mut self, id: u32, content: &[u8]) -> StoreResult<Ptr> {
        let mut c = Vec::with_capacity(CONTENT);
        c.extend_from_slice(content);
        c.resize(CONTENT, 0);
        let (raw, check) = match &self.keys {
            None => {
                let check = page_check(id, &c);
                let mut raw = c.clone();
                raw.resize(PAGE, 0);
                (raw, check)
            }
            Some(k) => k.seal_page(id, &c),
        };
        self.write_raw(id, &raw)?;
        self.cache.put(id, check, Arc::from(c));
        Ok(Ptr { page: id, check })
    }

    /// a page no longer used by the trees this transaction makes
    pub fn release(&mut self, id: u32) {
        if self.fresh.remove(&id) {
            self.free.insert(id);
        } else {
            self.released.push(id);
        }
    }

    pub fn begin(&mut self) {
        self.fresh.clear();
        self.released.clear();
    }

    /// drop the transaction: the pages it wrote are free again, the ones it released stay used
    pub fn abort(&mut self) {
        for id in core::mem::take(&mut self.fresh) {
            self.free.insert(id);
        }
        self.released.clear();
    }

    /// finish the transaction: the free list, sync, the meta page (seq, catalog), sync
    pub fn commit(&mut self, seq: u64, catalog: Option<Ptr>) -> StoreResult<()> {
        let old_chain = core::mem::take(&mut self.chain);
        let r = self.commit_with(seq, catalog, &old_chain);
        if r.is_err() {
            self.chain = old_chain;
        }
        r
    }

    fn commit_with(&mut self, seq: u64, catalog: Option<Ptr>, old_chain: &[u32]) -> StoreResult<()> {
        // the pages free after this meta page: free now and released (the old free list's too);
        // the new free list takes pages free now only (released ones are the meta page before's)
        let mut k = 0usize;
        let (ids, after, pages) = loop {
            let mut ids = self.free.first_n(k);
            let mut pages = self.pages;
            while ids.len() < k {
                ids.push(pages);
                pages = pages.checked_add(1).ok_or(StoreError::TooLarge)?;
            }
            let mut now = self.free.clone();
            for &id in &ids {
                now.remove(id);
            }
            // free pages at the end go: those free before this transaction only.  The ones it
            // releases are the meta page before's, which a repair takes when this one is
            // damaged later, so they stay in the file until the next commit
            while let Some(s) = now.cut_tail(pages) {
                pages = s;
            }
            let mut after = now;
            for &id in self.released.iter().chain(old_chain) {
                after.insert(id);
            }
            let need = after.m.len().div_ceil(RUNS_PER_PAGE);
            if need <= k {
                break (ids, after, pages);
            }
            k = need;
        };
        let runs = after.runs();
        let mut next = None;
        for j in (0..ids.len()).rev() {
            let part = runs.get(j * RUNS_PER_PAGE..((j + 1) * RUNS_PER_PAGE).min(runs.len())).unwrap_or(&[]);
            let mut c = Vec::with_capacity(FREE_HEAD + 8 * part.len());
            c.push(FREE_PAGE);
            c.extend_from_slice(&(part.len() as u16).to_le_bytes());
            Ptr::put(next, &mut c);
            for (s, l) in part {
                c.extend_from_slice(&s.to_le_bytes());
                c.extend_from_slice(&l.to_le_bytes());
            }
            next = Some(self.write(ids[j], &c)?);
        }
        self.sync()?;
        let meta = Meta { generation: self.generation + 1, seq, pages, catalog, free: next };
        // the first meta page of a blank file goes into both slots (as create's)
        let first = self.generation == 0;
        for _ in 0..1 + first as usize {
            if let Err(e) = self.write_meta(&meta) {
                // written in part, or written and not synced: the disk may hold it all the
                // same, and the pages it uses must stay as they are
                self.broken = true;
                return Err(e);
            }
        }
        // durable: the pages released are free now, the end of the file goes
        let before = self.pages.max(ids.iter().map(|i| i + 1).max().unwrap_or(0));
        self.free = after;
        self.chain = ids;
        self.free_root = next;
        self.fresh.clear();
        self.released.clear();
        self.pages = pages;
        if pages < before {
            let _ = self.f()?.set_len(pages as u64 * PAGE as u64);
        }
        Ok(())
    }

    /// pages in the file and of them free
    pub fn stats(&self) -> (u64, u64) {
        (self.pages as u64, self.free.len())
    }

    /// close the file (to rename it or another onto it)
    pub fn close(&mut self) {
        self.file = None;
    }

    /// open the file again, now at `path`
    pub fn reopen(&mut self, path: &str) -> StoreResult<()> {
        self.file = Some(plat::File::open(path, plat::FO_RW).ok_or_else(|| StoreError::Io(format!("cannot open {}", path)))?);
        self.path = String::from(path);
        Ok(())
    }
}
