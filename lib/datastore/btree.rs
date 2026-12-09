// btree -- B+ trees of byte keys and values in the pages of page.rs, changed by copy-on-write
//
//   leaf      kind 1 | n:u16 | offset:u16 per entry | entries: klen:u16 key, then
//                 0 vlen:u16 value              (a value of at most INLINE bytes)
//                 1 len:u32 Ptr                 (a longer one, in a chain of overflow pages)
//   branch    kind 2 | n:u16 | offset:u16 per child | child 0: Ptr | child i: klen:u16 key Ptr
//             (key i is a lower bound of child i: child i holds the keys from key i up to key
//             i+1, child 0 everything below key 1)
//   overflow  kind 3 | len:u16 | next Ptr | bytes
//
// apply(root, changes) takes changes sorted by key (Some: put, None: delete) and returns the new
// root.  The leaves they touch are written anew -- split when they outgrow a page, joined with a
// neighbour when they shrink below a quarter of one --, the branches above them too, nothing
// else; every page replaced goes to Pager::release.  The tree grows and shrinks at the root
// only, so every leaf has the same depth.  scan visits the entries in a range in either
// direction, merged() also the changes not yet applied (the overlay of lib.rs).  Pages are
// checked by page.rs before they get here, valid() checks their form, so the accessors below
// index without further checks.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use core::ops::{Bound, Range};

use crate::page::{Pager, Ptr, Runs, CONTENT, FREE_HEAD, FREE_PAGE, PTR};
use crate::{StoreError, StoreResult};

/// the longest key
pub(crate) const MAX_KEY: usize = 1024;
/// longer values go to overflow pages
pub(crate) const INLINE: usize = 960;
const LEAF: u8 = 1;
const BRANCH: u8 = 2;
const OVER: u8 = 3;
const HEAD: usize = 3;
const OVER_HEAD: usize = 1 + 2 + PTR;
const OVER_CAP: usize = CONTENT - OVER_HEAD;
/// a node below this is joined with a neighbour when it fits
const SMALL: usize = CONTENT / 4;
/// deeper than this is a damaged tree
const MAX_DEPTH: usize = 48;

/// a change: put (Some) or delete (None)
pub(crate) type Change = (Vec<u8>, Option<Vec<u8>>);

/// a callback for every entry: key, value -> go on
pub(crate) type Visit<'v> = dyn FnMut(&[u8], &[u8]) -> StoreResult<bool> + 'v;

fn u16_at(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn ptr_at(b: &[u8], i: usize) -> Ptr {
    let mut check = [0u8; 16];
    check.copy_from_slice(&b[i + 4..i + PTR]);
    Ptr { page: u32_at(b, i), check }
}

fn bad(p: Ptr, what: &str) -> StoreError {
    StoreError::Corrupt(format!("page {} {}", p.page, what))
}

// ------------------------------------------------------------------ the form of a page

fn leaf_entry_ok(c: &[u8], o: usize, n: usize) -> bool {
    if o < HEAD + 2 * n || o + 3 > c.len() {
        return false;
    }
    let kl = u16_at(c, o);
    let v = o + 2 + kl;
    if kl > MAX_KEY || v + 1 > c.len() {
        return false;
    }
    match c[v] {
        0 => v + 3 <= c.len() && u16_at(c, v + 1) <= INLINE && v + 3 + u16_at(c, v + 1) <= c.len(),
        1 => v + 1 + 4 + PTR <= c.len(),
        _ => false,
    }
}

fn branch_entry_ok(c: &[u8], o: usize, n: usize, first: bool) -> bool {
    if o < HEAD + 2 * n {
        return false;
    }
    if first {
        return o + PTR <= c.len();
    }
    o + 2 <= c.len() && u16_at(c, o) <= MAX_KEY && o + 2 + u16_at(c, o) + PTR <= c.len()
}

/// whether the content of a page has the form of one (page.rs asks before it uses a page)
pub(crate) fn valid(c: &[u8]) -> bool {
    if c.len() < HEAD {
        return false;
    }
    let n = u16_at(c, 1);
    match c[0] {
        LEAF => n >= 1 && HEAD + 2 * n <= c.len() && (0..n).all(|i| leaf_entry_ok(c, u16_at(c, HEAD + 2 * i), n)),
        BRANCH => n >= 1 && HEAD + 2 * n <= c.len() && (0..n).all(|i| branch_entry_ok(c, u16_at(c, HEAD + 2 * i), n, i == 0)),
        OVER => OVER_HEAD + n <= c.len(),
        FREE_PAGE => FREE_HEAD + 8 * n <= c.len(),
        _ => false,
    }
}

// ------------------------------------------------------------------ reading a node

fn n(c: &[u8]) -> usize {
    u16_at(c, 1)
}

fn off(c: &[u8], i: usize) -> usize {
    u16_at(c, HEAD + 2 * i)
}

fn leaf_key(c: &[u8], i: usize) -> &[u8] {
    let o = off(c, i);
    &c[o + 2..o + 2 + u16_at(c, o)]
}

enum VRef<'a> {
    In(&'a [u8]),
    Over(u32, Ptr),
}

fn leaf_val(c: &[u8], i: usize) -> VRef<'_> {
    let o = off(c, i);
    let v = o + 2 + u16_at(c, o);
    if c[v] == 0 {
        VRef::In(&c[v + 3..v + 3 + u16_at(c, v + 1)])
    } else {
        VRef::Over(u32_at(c, v + 1), ptr_at(c, v + 5))
    }
}

fn branch_key(c: &[u8], i: usize) -> &[u8] {
    let o = off(c, i);
    &c[o + 2..o + 2 + u16_at(c, o)]
}

fn branch_ptr(c: &[u8], i: usize) -> Ptr {
    let o = off(c, i);
    if i == 0 {
        ptr_at(c, o)
    } else {
        ptr_at(c, o + 2 + u16_at(c, o))
    }
}

/// the child of a branch that holds key k: the last i with key i <= k (child 0 when none)
fn child_for(c: &[u8], k: &[u8]) -> usize {
    let (mut lo, mut hi) = (1, n(c));
    while lo < hi {
        let mid = (lo + hi) / 2;
        if branch_key(c, mid) <= k {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo - 1
}

/// the first entry of a leaf whose key is >= k (or > k with `after`)
fn leaf_from(c: &[u8], k: &[u8], after: bool) -> usize {
    let (mut lo, mut hi) = (0, n(c));
    while lo < hi {
        let mid = (lo + hi) / 2;
        let key = leaf_key(c, mid);
        if key < k || (after && key == k) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// the value of a long entry, from its overflow pages
fn read_over(pg: &mut Pager, first: Ptr, len: u32) -> StoreResult<Vec<u8>> {
    let mut out = Vec::with_capacity((len as usize).min(16 << 20));
    let mut p = Some(first);
    while let Some(at) = p {
        let c = pg.read(at)?;
        if c[0] != OVER {
            return Err(bad(at, "is no overflow page"));
        }
        let l = u16_at(&c, 1);
        out.extend_from_slice(&c[OVER_HEAD..OVER_HEAD + l]);
        if out.len() > len as usize {
            return Err(bad(at, "makes a value longer than its entry says"));
        }
        p = Ptr::get(&c[3..]);
    }
    if out.len() != len as usize {
        return Err(bad(first, "starts a value shorter than its entry says"));
    }
    Ok(out)
}

fn value(pg: &mut Pager, v: VRef<'_>) -> StoreResult<Vec<u8>> {
    match v {
        VRef::In(b) => Ok(b.to_vec()),
        VRef::Over(len, p) => read_over(pg, p, len),
    }
}

/// the leaf where key would be -> its page and the entry (None: not there)
fn find_leaf(pg: &mut Pager, root: Option<Ptr>, key: &[u8]) -> StoreResult<Option<(alloc::sync::Arc<[u8]>, usize)>> {
    let Some(mut p) = root else { return Ok(None) };
    for _ in 0..MAX_DEPTH {
        let c = pg.read(p)?;
        match c[0] {
            BRANCH => p = branch_ptr(&c, child_for(&c, key)),
            LEAF => {
                let i = leaf_from(&c, key, false);
                return Ok((i < n(&c) && leaf_key(&c, i) == key).then_some((c, i)));
            }
            _ => return Err(bad(p, "is no node of a tree")),
        }
    }
    Err(bad(p, "lies deeper than any tree"))
}

/// the value of key
pub(crate) fn get(pg: &mut Pager, root: Option<Ptr>, key: &[u8]) -> StoreResult<Option<Vec<u8>>> {
    match find_leaf(pg, root, key)? {
        Some((c, i)) => value(pg, leaf_val(&c, i)).map(Some),
        None => Ok(None),
    }
}

/// whether key is there
pub(crate) fn contains(pg: &mut Pager, root: Option<Ptr>, key: &[u8]) -> StoreResult<bool> {
    Ok(find_leaf(pg, root, key)?.is_some())
}

// ------------------------------------------------------------------ scans

/// how a scan goes
pub(crate) struct Walk<'a> {
    /// from the last key down
    pub rev: bool,
    /// read the values of long entries (else they are empty)
    pub values: bool,
    /// skip what cannot be read and name it here, instead of failing
    pub lost: Option<&'a mut Vec<String>>,
    /// keys whose long value is not read (the overlay replaces them: a damaged chain of a value
    /// no reader sees is no damage to report)
    pub skip: Option<&'a dyn Fn(&[u8]) -> bool>,
}

impl Walk<'_> {
    /// a page that cannot be read: damage is skipped and named (with `lost`), an I/O error ends
    /// the walk (it may pass, and is no reason to leave records out)
    fn fault(&mut self, e: StoreError) -> StoreResult<bool> {
        match (&mut self.lost, &e) {
            (Some(l), StoreError::Corrupt(_)) => {
                l.push(e.to_string());
                Ok(true)
            }
            _ => Err(e),
        }
    }
}

fn bound<'a>(b: &Bound<&'a [u8]>) -> Option<&'a [u8]> {
    match b {
        Bound::Included(k) | Bound::Excluded(k) => Some(k),
        Bound::Unbounded => None,
    }
}

/// visit the entries with keys in lo..hi (f returns false to stop) -> whether it went to the end
pub(crate) fn scan(pg: &mut Pager, root: Option<Ptr>, lo: Bound<&[u8]>, hi: Bound<&[u8]>, w: &mut Walk<'_>, f: &mut Visit<'_>) -> StoreResult<bool> {
    match root {
        Some(p) => walk(pg, p, &lo, &hi, w, f, 0),
        None => Ok(true),
    }
}

fn walk(pg: &mut Pager, p: Ptr, lo: &Bound<&[u8]>, hi: &Bound<&[u8]>, w: &mut Walk<'_>, f: &mut Visit<'_>, depth: usize) -> StoreResult<bool> {
    if depth > MAX_DEPTH {
        return w.fault(bad(p, "lies deeper than any tree"));
    }
    let c = match pg.read(p) {
        Ok(c) => c,
        Err(e) => return w.fault(e),
    };
    match c[0] {
        BRANCH => {
            let first = bound(lo).map_or(0, |k| child_for(&c, k));
            let last = bound(hi).map_or(n(&c) - 1, |k| child_for(&c, k));
            let kids: Vec<usize> = if w.rev { (first..=last).rev().collect() } else { (first..=last).collect() };
            for i in kids {
                if !walk(pg, branch_ptr(&c, i), lo, hi, w, f, depth + 1)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        LEAF => {
            let start = match lo {
                Bound::Unbounded => 0,
                Bound::Included(k) => leaf_from(&c, k, false),
                Bound::Excluded(k) => leaf_from(&c, k, true),
            };
            let end = match hi {
                Bound::Unbounded => n(&c),
                Bound::Included(k) => leaf_from(&c, k, true),
                Bound::Excluded(k) => leaf_from(&c, k, false),
            };
            let idx: Vec<usize> = if w.rev { (start..end.max(start)).rev().collect() } else { (start..end.max(start)).collect() };
            for i in idx {
                let owned;
                let v: &[u8] = match leaf_val(&c, i) {
                    VRef::In(b) => b,
                    VRef::Over(len, op) if w.values && !w.skip.is_some_and(|s| s(leaf_key(&c, i))) => match read_over(pg, op, len) {
                        Ok(b) => {
                            owned = b;
                            &owned
                        }
                        Err(e) => {
                            w.fault(e)?;
                            continue;
                        }
                    },
                    VRef::Over(..) => &[],
                };
                if !f(leaf_key(&c, i), v)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        _ => w.fault(bad(p, "is no node of a tree")),
    }
}

/// scan merged with changes not applied yet (`over`, in the order of the walk and limited to
/// lo..hi: Some puts or replaces an entry, None hides it)
pub(crate) fn merged<'o>(pg: &mut Pager, root: Option<Ptr>, lo: Bound<&[u8]>, hi: Bound<&[u8]>, w: &mut Walk<'_>, over: &mut dyn Iterator<Item = (&'o [u8], Option<&'o [u8]>)>, f: &mut Visit<'_>) -> StoreResult<()> {
    let rev = w.rev;
    let mut ov = over.peekable();
    let go = scan(pg, root, lo, hi, w, &mut |k: &[u8], v: &[u8]| {
        while let Some(&(ok, ox)) = ov.peek() {
            if if rev { ok > k } else { ok < k } {
                ov.next();
                if let Some(x) = ox {
                    if !f(ok, x)? {
                        return Ok(false);
                    }
                }
                continue;
            }
            if ok == k {
                ov.next();
                return match ox {
                    Some(x) => f(ok, x),
                    None => Ok(true),
                };
            }
            break;
        }
        f(k, v)
    })?;
    if go {
        for (ok, ox) in ov {
            if let Some(x) = ox {
                if !f(ok, x)? {
                    break;
                }
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ writing

#[derive(Clone)]
enum Val {
    In(Vec<u8>),
    Over(u32, Ptr),
}

/// a node written by apply: its lower bound, the page, the bytes it uses, whether it is new
struct Node {
    sep: Vec<u8>,
    ptr: Ptr,
    size: usize,
    touched: bool,
}

fn leaf_entry_size(k: &[u8], v: &Val) -> usize {
    2 + 2 + k.len()
        + 1
        + match v {
            Val::In(b) => 2 + b.len(),
            Val::Over(..) => 4 + PTR,
        }
}

fn branch_entry_size(k: &[u8], first: bool) -> usize {
    2 + PTR + if first { 0 } else { 2 + k.len() }
}

fn parse_leaf(c: &[u8]) -> Vec<(Vec<u8>, Val)> {
    (0..n(c))
        .map(|i| {
            let v = match leaf_val(c, i) {
                VRef::In(b) => Val::In(b.to_vec()),
                VRef::Over(l, p) => Val::Over(l, p),
            };
            (leaf_key(c, i).to_vec(), v)
        })
        .collect()
}

fn parse_branch(c: &[u8]) -> Vec<(Vec<u8>, Ptr)> {
    (0..n(c)).map(|i| (if i == 0 { Vec::new() } else { branch_key(c, i).to_vec() }, branch_ptr(c, i))).collect()
}

fn enc_leaf(e: &[(Vec<u8>, Val)]) -> Vec<u8> {
    let mut c = vec![LEAF];
    c.extend_from_slice(&(e.len() as u16).to_le_bytes());
    let base = HEAD + 2 * e.len();
    let mut body = Vec::new();
    for (k, v) in e {
        c.extend_from_slice(&((base + body.len()) as u16).to_le_bytes());
        body.extend_from_slice(&(k.len() as u16).to_le_bytes());
        body.extend_from_slice(k);
        match v {
            Val::In(b) => {
                body.push(0);
                body.extend_from_slice(&(b.len() as u16).to_le_bytes());
                body.extend_from_slice(b);
            }
            Val::Over(l, p) => {
                body.push(1);
                body.extend_from_slice(&l.to_le_bytes());
                Ptr::put(Some(*p), &mut body);
            }
        }
    }
    c.extend_from_slice(&body);
    c
}

fn enc_branch<'a>(kids: impl ExactSizeIterator<Item = (&'a [u8], Ptr)>) -> Vec<u8> {
    let count = kids.len();
    let mut c = vec![BRANCH];
    c.extend_from_slice(&(count as u16).to_le_bytes());
    let base = HEAD + 2 * count;
    let mut body = Vec::new();
    for (i, (k, p)) in kids.enumerate() {
        c.extend_from_slice(&((base + body.len()) as u16).to_le_bytes());
        if i > 0 {
            body.extend_from_slice(&(k.len() as u16).to_le_bytes());
            body.extend_from_slice(k);
        }
        Ptr::put(Some(p), &mut body);
    }
    c.extend_from_slice(&body);
    c
}

/// split items into pages of about even fill: the size of each as the first of a page and
/// otherwise
fn pack(first: &[usize], rest: &[usize]) -> Vec<Range<usize>> {
    let cap = CONTENT - HEAD;
    let total: usize = rest.iter().sum();
    let target = total.div_ceil(total.div_ceil(cap).max(1));
    let mut out = Vec::new();
    let (mut start, mut used) = (0, 0);
    for i in 0..first.len() {
        let s = if i == start { first[i] } else { rest[i] };
        if i > start && (used + s > cap || used >= target) {
            out.push(start..i);
            start = i;
            used = first[i];
            continue;
        }
        used += s;
    }
    if start < first.len() {
        out.push(start..first.len());
    }
    out
}

fn write_over(pg: &mut Pager, v: &[u8]) -> StoreResult<Val> {
    let parts: Vec<&[u8]> = v.chunks(OVER_CAP).collect();
    let mut ids = Vec::with_capacity(parts.len());
    for _ in 0..parts.len() {
        ids.push(pg.alloc()?);
    }
    let mut next = None;
    for j in (0..parts.len()).rev() {
        let mut c = Vec::with_capacity(OVER_HEAD + parts[j].len());
        c.push(OVER);
        c.extend_from_slice(&(parts[j].len() as u16).to_le_bytes());
        Ptr::put(next, &mut c);
        c.extend_from_slice(parts[j]);
        next = Some(pg.write(ids[j], &c)?);
    }
    match next {
        Some(p) => Ok(Val::Over(v.len() as u32, p)),
        None => Ok(Val::In(Vec::new())),
    }
}

/// note the pages of an overflow chain as used -> Err for one used already
fn over_used(pg: &mut Pager, first: Ptr, used: &mut Runs) -> StoreResult<()> {
    let mut p = Some(first);
    while let Some(at) = p {
        if !used.add(at.page) {
            return Err(bad(at, "is used twice"));
        }
        p = Ptr::get(&pg.read(at)?[3..]);
    }
    Ok(())
}

fn free_over(pg: &mut Pager, first: Ptr) -> StoreResult<()> {
    let mut p = Some(first);
    while let Some(at) = p {
        let c = pg.read(at)?;
        if c[0] != OVER {
            return Err(bad(at, "is no overflow page"));
        }
        pg.release(at.page);
        p = Ptr::get(&c[3..]);
    }
    Ok(())
}

fn make_val(pg: &mut Pager, v: &[u8]) -> StoreResult<Val> {
    if v.len() > INLINE {
        write_over(pg, v)
    } else {
        Ok(Val::In(v.to_vec()))
    }
}

fn write_leaves(pg: &mut Pager, entries: Vec<(Vec<u8>, Val)>) -> StoreResult<Vec<Node>> {
    let sizes: Vec<usize> = entries.iter().map(|(k, v)| leaf_entry_size(k, v)).collect();
    let mut out = Vec::new();
    let mut it = entries.into_iter();
    for g in pack(&sizes, &sizes) {
        let size = HEAD + sizes[g.clone()].iter().sum::<usize>();
        let part: Vec<(Vec<u8>, Val)> = it.by_ref().take(g.len()).collect();
        let id = pg.alloc()?;
        let ptr = pg.write(id, &enc_leaf(&part))?;
        out.push(Node { sep: part[0].0.clone(), ptr, size, touched: true });
    }
    Ok(out)
}

fn write_branches(pg: &mut Pager, kids: Vec<Node>) -> StoreResult<Vec<Node>> {
    let first: Vec<usize> = kids.iter().map(|k| branch_entry_size(&k.sep, true)).collect();
    let rest: Vec<usize> = kids.iter().map(|k| branch_entry_size(&k.sep, false)).collect();
    let mut out = Vec::new();
    for g in pack(&first, &rest) {
        let part = &kids[g.clone()];
        let size = HEAD + first[g.start] + rest[g.start + 1..g.end].iter().sum::<usize>();
        let id = pg.alloc()?;
        let ptr = pg.write(id, &enc_branch(part.iter().map(|k| (&k.sep[..], k.ptr))))?;
        out.push(Node { sep: part[0].sep.clone(), ptr, size, touched: true });
    }
    Ok(out)
}

/// apply sorted changes (each key once) -> the new root (None: the tree is empty)
pub(crate) fn apply(pg: &mut Pager, root: Option<Ptr>, ch: &[Change]) -> StoreResult<Option<Ptr>> {
    if ch.is_empty() {
        return Ok(root);
    }
    let mut level = match root {
        Some(r) => apply_node(pg, r, ch, 0)?,
        None => {
            let mut entries = Vec::with_capacity(ch.len());
            for (k, v) in ch {
                if let Some(v) = v {
                    entries.push((k.clone(), make_val(pg, v)?));
                }
            }
            write_leaves(pg, entries)?
        }
    };
    while level.len() > 1 {
        level = write_branches(pg, level)?;
    }
    let mut root = level.pop().map(|n| n.ptr);
    // a branch with one child is no root
    while let Some(r) = root {
        let c = pg.read(r)?;
        if c[0] != BRANCH || n(&c) > 1 {
            break;
        }
        pg.release(r.page);
        root = Some(branch_ptr(&c, 0));
    }
    Ok(root)
}

/// apply changes to the subtree at p -> the nodes that replace it (none: it is empty now); the
/// first one's sep is the caller's
fn apply_node(pg: &mut Pager, p: Ptr, ch: &[Change], depth: usize) -> StoreResult<Vec<Node>> {
    if depth > MAX_DEPTH {
        return Err(bad(p, "lies deeper than any tree"));
    }
    let c = pg.read(p)?;
    match c[0] {
        LEAF => {
            let mut old = parse_leaf(&c).into_iter().peekable();
            let mut out = Vec::with_capacity(n(&c) + ch.len());
            for (k, v) in ch {
                while let Some(e) = old.next_if(|(ok, _)| ok < k) {
                    out.push(e);
                }
                if let Some((_, ov)) = old.next_if(|(ok, _)| ok == k) {
                    if let Val::Over(_, op) = ov {
                        free_over(pg, op)?;
                    }
                }
                if let Some(v) = v {
                    out.push((k.clone(), make_val(pg, v)?));
                }
            }
            out.extend(old);
            pg.release(p.page);
            write_leaves(pg, out)
        }
        BRANCH => {
            let kids = parse_branch(&c);
            let mut out: Vec<Node> = Vec::with_capacity(kids.len() + 2);
            let mut j = 0;
            for (i, (sep, kp)) in kids.iter().enumerate() {
                let start = j;
                match kids.get(i + 1) {
                    Some((next, _)) => {
                        while j < ch.len() && ch[j].0 < *next {
                            j += 1;
                        }
                    }
                    None => j = ch.len(),
                }
                if start == j {
                    out.push(Node { sep: sep.clone(), ptr: *kp, size: CONTENT, touched: false });
                    continue;
                }
                for (m, mut node) in apply_node(pg, *kp, &ch[start..j], depth + 1)?.into_iter().enumerate() {
                    if m == 0 {
                        node.sep = sep.clone();
                    }
                    out.push(node);
                }
            }
            pg.release(p.page);
            join_small(pg, &mut out)?;
            if out.is_empty() {
                return Ok(out);
            }
            write_branches(pg, out)
        }
        _ => Err(bad(p, "is no node of a tree")),
    }
}

/// join each small new node with a neighbour when both fit in one page
fn join_small(pg: &mut Pager, out: &mut Vec<Node>) -> StoreResult<()> {
    let mut i = 0;
    while i < out.len() {
        if out.len() > 1 && out[i].touched && out[i].size < SMALL {
            let a = if i + 1 < out.len() { i } else { i - 1 };
            if let Some(m) = join(pg, &out[a], &out[a + 1])? {
                out[a] = m;
                out.remove(a + 1);
                i = a;
                continue;
            }
        }
        i += 1;
    }
    Ok(())
}

fn join(pg: &mut Pager, a: &Node, b: &Node) -> StoreResult<Option<Node>> {
    let (ca, cb) = (pg.read(a.ptr)?, pg.read(b.ptr)?);
    let content = match (ca[0], cb[0]) {
        (LEAF, LEAF) => {
            let mut e = parse_leaf(&ca);
            e.extend(parse_leaf(&cb));
            let size = HEAD + e.iter().map(|(k, v)| leaf_entry_size(k, v)).sum::<usize>();
            if size > CONTENT {
                return Ok(None);
            }
            (enc_leaf(&e), size)
        }
        (BRANCH, BRANCH) => {
            let mut k = parse_branch(&ca);
            let mut kb = parse_branch(&cb);
            kb[0].0 = b.sep.clone();
            k.extend(kb);
            let size = HEAD + k.iter().enumerate().map(|(i, (s, _))| branch_entry_size(s, i == 0)).sum::<usize>();
            if size > CONTENT {
                return Ok(None);
            }
            (enc_branch(k.iter().map(|(s, p)| (&s[..], *p))), size)
        }
        _ => return Err(bad(a.ptr, "and its neighbour lie at different depths")),
    };
    pg.release(a.ptr.page);
    pg.release(b.ptr.page);
    let id = pg.alloc()?;
    let ptr = pg.write(id, &content.0)?;
    Ok(Some(Node { sep: a.sep.clone(), ptr, size: content.1, touched: true }))
}

/// release every page of a tree
pub(crate) fn free_tree(pg: &mut Pager, root: Option<Ptr>) -> StoreResult<()> {
    match root {
        Some(p) => free_node(pg, p, 0),
        None => Ok(()),
    }
}

fn free_node(pg: &mut Pager, p: Ptr, depth: usize) -> StoreResult<()> {
    if depth > MAX_DEPTH {
        return Err(bad(p, "lies deeper than any tree"));
    }
    let c = pg.read(p)?;
    match c[0] {
        BRANCH => {
            for i in 0..n(&c) {
                free_node(pg, branch_ptr(&c, i), depth + 1)?;
            }
        }
        LEAF => {
            for i in 0..n(&c) {
                if let VRef::Over(_, op) = leaf_val(&c, i) {
                    free_over(pg, op)?;
                }
            }
        }
        _ => return Err(bad(p, "is no node of a tree")),
    }
    pg.release(p.page);
    Ok(())
}

/// what a check found: damage, and the first I/O error (which is no damage: it may pass)
#[derive(Default)]
pub(crate) struct Faults {
    pub lost: Vec<String>,
    pub io: Option<StoreError>,
    /// how many I/O errors (a tree that met one has an incomplete count)
    pub ios: usize,
    /// the pages the trees read so far use (verify): none twice, none of them free (check_free)
    pub used: Runs,
}

impl Faults {
    pub fn push(&mut self, e: StoreError) {
        match e {
            StoreError::Io(_) => {
                self.ios += 1;
                self.io.get_or_insert(e);
            }
            e => self.lost.push(e.to_string()),
        }
    }
}

/// read every page of a tree and check the order of its keys and that every leaf lies at one
/// depth; what is wrong goes to `lost` -> the entries that could be read
pub(crate) fn verify(pg: &mut Pager, root: Option<Ptr>, lost: &mut Faults) -> u64 {
    let mut count = 0;
    let mut depth = None;
    if let Some(p) = root {
        verify_node(pg, p, None, None, 0, &mut depth, lost, &mut count);
    }
    count
}

#[allow(clippy::too_many_arguments)]
fn verify_node(pg: &mut Pager, p: Ptr, lo: Option<&[u8]>, hi: Option<&[u8]>, d: usize, leaf_depth: &mut Option<usize>, lost: &mut Faults, count: &mut u64) {
    if d > MAX_DEPTH {
        lost.push(bad(p, "lies deeper than any tree"));
        return;
    }
    let c = match pg.read(p) {
        Ok(c) => c,
        Err(e) => {
            lost.push(e);
            return;
        }
    };
    if !lost.used.add(p.page) {
        lost.push(bad(p, "is used twice"));
        return;
    }
    let in_bounds = |k: &[u8]| lo.is_none_or(|l| k >= l) && hi.is_none_or(|h| k < h);
    match c[0] {
        LEAF => {
            if *leaf_depth.get_or_insert(d) != d {
                lost.push(bad(p, "is a leaf at another depth"));
            }
            for i in 0..n(&c) {
                let k = leaf_key(&c, i);
                if !in_bounds(k) || (i > 0 && leaf_key(&c, i - 1) >= k) {
                    lost.push(bad(p, "holds keys out of order"));
                    return;
                }
                if let VRef::Over(len, op) = leaf_val(&c, i) {
                    if let Err(e) = read_over(pg, op, len).and_then(|_| over_used(pg, op, &mut lost.used)) {
                        lost.push(e);
                        continue;
                    }
                }
                *count += 1;
            }
        }
        BRANCH => {
            let kids = parse_branch(&c);
            for i in 1..kids.len() {
                if !in_bounds(&kids[i].0) || (i > 1 && kids[i - 1].0 >= kids[i].0) {
                    lost.push(bad(p, "holds keys out of order"));
                    return;
                }
            }
            for i in 0..kids.len() {
                let l = if i == 0 { lo } else { Some(&kids[i].0[..]) };
                let h = kids.get(i + 1).map(|k| &k.0[..]).or(hi);
                verify_node(pg, kids[i].1, l, h, d + 1, leaf_depth, lost, count);
            }
        }
        _ => lost.push(bad(p, "is no node of a tree")),
    }
}
