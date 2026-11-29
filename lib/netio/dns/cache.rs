// the resolver's cache: answers per name and type until their TTL runs out

use alloc::collections::BTreeMap;
use alloc::string::String;

use super::Lookup;

/// the longest a positive answer is kept (seconds)
const MAX_TTL: u32 = 86_400;
/// the longest a negative answer is kept (RFC 2308 5 suggests one to three hours)
const MAX_NEGATIVE_TTL: u32 = 3_600;

#[derive(Clone)]
pub(super) enum Cached {
    Found(Lookup),
    NoName,
    /// DNSSEC refused the answer: kept a little so it is not checked again at once
    Bogus,
}

struct Entry {
    until_us: u64,
    what: Cached,
}

pub(super) struct Cache {
    max: usize,
    map: BTreeMap<(String, u16), Entry>,
}

impl Cache {
    pub(super) fn new(max: usize) -> Cache {
        Cache { max, map: BTreeMap::new() }
    }

    pub(super) fn clear(&mut self) {
        self.map.clear();
    }

    /// what is kept for the name and type, its TTLs counted down to what is left
    pub(super) fn get(&mut self, name: &str, rtype: u16, now: u64) -> Option<Cached> {
        let key = (name.trim_end_matches('.').to_ascii_lowercase(), rtype);
        let e = self.map.get(&key)?;
        if e.until_us <= now {
            self.map.remove(&key);
            return None;
        }
        let left = ((e.until_us - now) / 1_000_000) as u32;
        Some(match &e.what {
            Cached::Found(l) => {
                let mut l = l.clone();
                l.ttl = l.ttl.min(left);
                for r in &mut l.records {
                    r.ttl = r.ttl.min(left);
                }
                Cached::Found(l)
            }
            Cached::NoName => Cached::NoName,
            Cached::Bogus => Cached::Bogus,
        })
    }

    /// keeps an answer for `ttl` seconds (capped; 0: not at all); a full cache drops what has
    /// run out, then the entry that would run out first
    pub(super) fn put(&mut self, name: &str, rtype: u16, what: Cached, ttl: u32, now: u64) {
        // NODATA (no records) is a negative answer too (RFC 2308 5)
        let negative = match &what {
            Cached::NoName | Cached::Bogus => true,
            Cached::Found(l) => l.records.is_empty(),
        };
        let ttl = ttl.min(if negative { MAX_NEGATIVE_TTL } else { MAX_TTL });
        if self.max == 0 || ttl == 0 {
            return;
        }
        let key = (name.trim_end_matches('.').to_ascii_lowercase(), rtype);
        if self.map.len() >= self.max && !self.map.contains_key(&key) {
            self.map.retain(|_, e| e.until_us > now);
            if self.map.len() >= self.max {
                let first = self.map.iter().min_by_key(|(_, e)| e.until_us).map(|(k, _)| k.clone());
                if let Some(k) = first {
                    self.map.remove(&k);
                }
            }
        }
        self.map.insert(key, Entry { until_us: now + ttl as u64 * 1_000_000, what });
    }
}
