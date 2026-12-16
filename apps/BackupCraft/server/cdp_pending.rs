// cdp_pending -- the changed paths a CDP worker collects, bounded: an agent (or a busy server
// folder) that reports ever new paths cannot grow the server's memory.  Once they no longer
// fit, the next run walks everything instead (it finds every change anyway).

use alloc::collections::BTreeSet;
use alloc::string::String;

/// the most paths a worker keeps before it falls back to walking everything
pub const MAX_PENDING_PATHS: usize = 16_384;
/// the most bytes of paths it keeps
pub const MAX_PENDING_BYTES: usize = 4 << 20;

/// the changed paths and every folder above them (engine::Hint), normalised (Windows: '\' and
/// lower case); None when they and their parents together pass the same limits (a deep path
/// has thousands of parents): the run then walks everything
pub fn hint_sets(paths: &[String], win: bool) -> Option<(BTreeSet<String>, BTreeSet<String>)> {
    let (mut changed, mut touched) = (BTreeSet::new(), BTreeSet::new());
    let (mut count, mut bytes) = (0usize, 0usize);
    let mut insert = |set: &mut BTreeSet<String>, value: &str| -> Option<()> {
        if set.contains(value) {
            return Some(());
        }
        if count >= MAX_PENDING_PATHS || value.len() > MAX_PENDING_BYTES.saturating_sub(bytes) {
            return None;
        }
        count += 1;
        bytes += value.len();
        set.insert(String::from(value));
        Some(())
    };
    for path in paths {
        if path.len() > MAX_PENDING_BYTES {
            return None;
        }
        let p = path.trim_end_matches(['/', '\\']);
        let normalized = if win { p.replace('/', "\\").to_lowercase() } else { String::from(p) };
        insert(&mut changed, &normalized)?;
        let mut ancestor = normalized.as_str();
        loop {
            insert(&mut touched, ancestor)?;
            match ancestor.rfind(['/', '\\']) {
                Some(i) if i > 0 => ancestor = &ancestor[..i],
                _ => break,
            }
        }
    }
    Some((changed, touched))
}

/// note a changed path; past the limits the list is dropped and `overflow` set (a full walk
/// follows, keeping more names would not make it smaller)
pub fn remember(pending: &mut BTreeSet<String>, bytes: &mut usize, overflow: &mut bool, path: String) {
    if *overflow || pending.contains(&path) {
        return;
    }
    if pending.len() >= MAX_PENDING_PATHS || path.len() > MAX_PENDING_BYTES.saturating_sub(*bytes) {
        pending.clear();
        *bytes = 0;
        *overflow = true;
    } else {
        *bytes += path.len();
        pending.insert(path);
    }
}
