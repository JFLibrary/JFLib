// qpack -- HTTP/3's field compression (RFC 9204): the static table, the dynamic table of each
// side, field sections with their Required Insert Count and Base, the encoder's and the decoder's
// instructions, blocked streams
//
//   Encoder::new(max_capacity)          set_peer(capacity, blocked) from the peer's SETTINGS (once)
//     encode(stream, fields, out): the field section into out; take_instructions() the encoder
//     stream's bytes; on_decoder(bytes) the peer's decoder stream
//   Decoder::new(capacity, blocked, max_list)
//     on_encoder(bytes)   the peer's encoder stream; decode(stream, section) -> fields, or Blocked;
//     unblocked() the streams whose sections can be read now; cancel(stream); take_instructions()
//
// The encoder inserts what is worth it (fields it has sent before or a name it knows, not those of
// Field::secret, which go as never-indexed literals), refers to an entry only while the peer's
// limit of blocked streams allows, and evicts only entries the decoder has acknowledged and no
// unacknowledged section refers to.  The decoder checks every reference against the Required
// Insert Count, the capacity against its own setting, integers and Huffman padding as HPACK does,
// the size of a field section against its limit; errors are QPACK_DECOMPRESSION_FAILED,
// QPACK_ENCODER_STREAM_ERROR or QPACK_DECODER_STREAM_ERROR.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;

pub use crate::hpack::Field;
use crate::hpack::{huffman_decode, huffman_encode, huffman_len};

pub const QPACK_DECOMPRESSION_FAILED: u64 = 0x200;
pub const QPACK_ENCODER_STREAM_ERROR: u64 = 0x201;
pub const QPACK_DECODER_STREAM_ERROR: u64 = 0x202;

/// the static table (RFC 9204 Appendix A)
pub const STATIC: [(&str, &str); 99] = [
    (":authority", ""),
    (":path", "/"),
    ("age", "0"),
    ("content-disposition", ""),
    ("content-length", "0"),
    ("cookie", ""),
    ("date", ""),
    ("etag", ""),
    ("if-modified-since", ""),
    ("if-none-match", ""),
    ("last-modified", ""),
    ("link", ""),
    ("location", ""),
    ("referer", ""),
    ("set-cookie", ""),
    (":method", "CONNECT"),
    (":method", "DELETE"),
    (":method", "GET"),
    (":method", "HEAD"),
    (":method", "OPTIONS"),
    (":method", "POST"),
    (":method", "PUT"),
    (":scheme", "http"),
    (":scheme", "https"),
    (":status", "103"),
    (":status", "200"),
    (":status", "304"),
    (":status", "404"),
    (":status", "503"),
    ("accept", "*/*"),
    ("accept", "application/dns-message"),
    ("accept-encoding", "gzip, deflate, br"),
    ("accept-ranges", "bytes"),
    ("access-control-allow-headers", "cache-control"),
    ("access-control-allow-headers", "content-type"),
    ("access-control-allow-origin", "*"),
    ("cache-control", "max-age=0"),
    ("cache-control", "max-age=2592000"),
    ("cache-control", "max-age=604800"),
    ("cache-control", "no-cache"),
    ("cache-control", "no-store"),
    ("cache-control", "public, max-age=31536000"),
    ("content-encoding", "br"),
    ("content-encoding", "gzip"),
    ("content-type", "application/dns-message"),
    ("content-type", "application/javascript"),
    ("content-type", "application/json"),
    ("content-type", "application/x-www-form-urlencoded"),
    ("content-type", "image/gif"),
    ("content-type", "image/jpeg"),
    ("content-type", "image/png"),
    ("content-type", "text/css"),
    ("content-type", "text/html; charset=utf-8"),
    ("content-type", "text/plain"),
    ("content-type", "text/plain;charset=utf-8"),
    ("range", "bytes=0-"),
    ("strict-transport-security", "max-age=31536000"),
    ("strict-transport-security", "max-age=31536000; includesubdomains"),
    ("strict-transport-security", "max-age=31536000; includesubdomains; preload"),
    ("vary", "accept-encoding"),
    ("vary", "origin"),
    ("x-content-type-options", "nosniff"),
    ("x-xss-protection", "1; mode=block"),
    (":status", "100"),
    (":status", "204"),
    (":status", "206"),
    (":status", "302"),
    (":status", "400"),
    (":status", "403"),
    (":status", "421"),
    (":status", "425"),
    (":status", "500"),
    ("accept-language", ""),
    ("access-control-allow-credentials", "FALSE"),
    ("access-control-allow-credentials", "TRUE"),
    ("access-control-allow-headers", "*"),
    ("access-control-allow-methods", "get"),
    ("access-control-allow-methods", "get, post, options"),
    ("access-control-allow-methods", "options"),
    ("access-control-expose-headers", "content-length"),
    ("access-control-request-headers", "content-type"),
    ("access-control-request-method", "get"),
    ("access-control-request-method", "post"),
    ("alt-svc", "clear"),
    ("authorization", ""),
    ("content-security-policy", "script-src 'none'; object-src 'none'; base-uri 'none'"),
    ("early-data", "1"),
    ("expect-ct", ""),
    ("forwarded", ""),
    ("if-range", ""),
    ("origin", ""),
    ("purpose", "prefetch"),
    ("server", ""),
    ("timing-allow-origin", "*"),
    ("upgrade-insecure-requests", "1"),
    ("user-agent", ""),
    ("x-forwarded-for", ""),
    ("x-frame-options", "deny"),
    ("x-frame-options", "sameorigin"),
];

/// why a field section or an instruction is refused
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QpackError {
    /// QPACK_DECOMPRESSION_FAILED, QPACK_ENCODER_STREAM_ERROR or QPACK_DECODER_STREAM_ERROR
    pub code: u64,
    pub why: &'static str,
}

fn err(code: u64, why: &'static str) -> QpackError {
    QpackError { code, why }
}

/// an entry's size (RFC 9204 3.2.1): name, value and 32
fn entry_size(name: &[u8], value: &[u8]) -> usize {
    name.len() + value.len() + 32
}

// ------------------------------------------------------------------ integers and strings

/// an integer with an n-bit prefix whose other bits are `first`
fn put_int(out: &mut Vec<u8>, first: u8, n: u32, v: u64) {
    let max = (1u64 << n) - 1;
    if v < max {
        out.push(first | v as u8);
        return;
    }
    out.push(first | max as u8);
    let mut rest = v - max;
    while rest >= 128 {
        out.push((rest % 128) as u8 | 0x80);
        rest /= 128;
    }
    out.push(rest as u8);
}

/// the largest integer QPACK carries (62 bits, as QUIC's varints)
const MAX_INT: u64 = (1 << 62) - 1;

/// reads an integer of an n-bit prefix -> (value, bytes); at most ten bytes after the prefix (one
/// that goes on after them is an error at once, an incomplete one None)
fn get_int(b: &[u8], n: u32) -> Result<Option<(u64, usize)>, ()> {
    let Some(&first) = b.first() else { return Ok(None) };
    let max = (1u64 << n) - 1;
    let mut v = (first as u64) & max;
    if v < max {
        return Ok(Some((v, 1)));
    }
    // up to 62 bits whatever the prefix (RFC 9204 4.1.1): ten bytes after it at most, the value
    // checked as it grows
    let mut acc = v as u128;
    let mut shift = 0u32;
    for (i, &c) in b[1..].iter().enumerate() {
        acc += ((c & 0x7f) as u128) << shift;
        if acc > MAX_INT as u128 {
            return Err(());
        }
        shift += 7;
        if c & 0x80 == 0 {
            v = acc as u64;
            return Ok(Some((v, i + 2)));
        }
        // the tenth, and it goes on: no byte after it makes it one
        if i == 9 {
            return Err(());
        }
    }
    Ok(None)
}

/// a string with an n-bit length prefix after its H bit (`first` holds the bits above H)
fn put_str(out: &mut Vec<u8>, first: u8, n: u32, s: &[u8]) {
    let h = huffman_len(s);
    if h < s.len() {
        put_int(out, first | 1 << n, n, h as u64);
        huffman_encode(s, out);
    } else {
        put_int(out, first, n, s.len() as u64);
        out.extend_from_slice(s);
    }
}

/// the length of a string as get_str reads it, not decoded: None until all of it is there
fn str_len(b: &[u8], n: u32, max: usize) -> Result<Option<usize>, ()> {
    let Some(&first) = b.first() else { return Ok(None) };
    let Some((len, k)) = get_int(b, n)? else { return Ok(None) };
    let len = usize::try_from(len).map_err(|_| ())?;
    // the limit is the decoded string's: a Huffman code may be longer than what it stands for
    // (up to 30 bits a byte), so its encoded length may be up to 4 times it
    if len > if first & (1 << n) != 0 { max.saturating_mul(4) } else { max } {
        return Err(());
    }
    // (get_int read within b: k <= b.len(); no sum that may overflow on a 32-bit target)
    Ok((len <= b.len() - k).then_some(k + len))
}

/// reads a string whose H bit is bit n of its first byte -> (bytes, length read)
fn get_str(b: &[u8], n: u32, max: usize) -> Result<Option<(Vec<u8>, usize)>, ()> {
    let Some(&first) = b.first() else { return Ok(None) };
    let Some(end) = str_len(b, n, max)? else { return Ok(None) };
    let Some((_, k)) = get_int(b, n)? else { return Ok(None) };
    let raw = &b[k..end];
    let s = if first & (1 << n) != 0 { huffman_decode(raw).ok_or(())? } else { Vec::from(raw) };
    if s.len() > max {
        return Err(());
    }
    Ok(Some((s, end)))
}

// ------------------------------------------------------------------ the dynamic table

/// a dynamic table: entries by absolute index (the oldest first)
#[derive(Default)]
struct Table {
    entries: VecDeque<(Vec<u8>, Vec<u8>)>,
    /// the absolute index of entries[0]
    base: u64,
    size: usize,
    capacity: usize,
}

impl Table {
    /// the entries inserted so far
    fn insert_count(&self) -> u64 {
        self.base + self.entries.len() as u64
    }

    fn get(&self, abs: u64) -> Option<&(Vec<u8>, Vec<u8>)> {
        // the distance in usize only when it fits (a 32-bit target must not wrap it onto an entry)
        abs.checked_sub(self.base).and_then(|i| usize::try_from(i).ok()).and_then(|i| self.entries.get(i))
    }

    /// evicts from the oldest until `need` more bytes fit (None: they never do)
    fn make_room(&mut self, need: usize) -> Option<()> {
        if need > self.capacity {
            return None;
        }
        while self.size + need > self.capacity {
            let (n, v) = self.entries.pop_front()?;
            self.size -= entry_size(&n, &v);
            self.base += 1;
        }
        Some(())
    }

    fn insert(&mut self, name: Vec<u8>, value: Vec<u8>) -> Option<()> {
        let s = entry_size(&name, &value);
        self.make_room(s)?;
        self.size += s;
        self.entries.push_back((name, value));
        Some(())
    }

    fn set_capacity(&mut self, c: usize) -> Option<()> {
        self.capacity = c;
        while self.size > self.capacity {
            let (n, v) = self.entries.pop_front()?;
            self.size -= entry_size(&n, &v);
            self.base += 1;
        }
        Some(())
    }
}

/// MaxEntries of a capacity (RFC 9204 3.2.2)
fn max_entries(capacity: usize) -> u64 {
    (capacity / 32) as u64
}

// ------------------------------------------------------------------ the decoder

/// what decode gives
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decoded {
    Fields(Vec<Field>),
    /// the section refers to entries not yet inserted: kept, unblocked() says when it can be read
    Blocked,
}

/// a decoder: the peer's encoder stream into the table, field sections into fields
pub struct Decoder {
    table: Table,
    /// our SETTINGS_QPACK_MAX_TABLE_CAPACITY and SETTINGS_QPACK_BLOCKED_STREAMS
    max_capacity: usize,
    max_blocked: usize,
    /// the largest field section (SETTINGS_MAX_FIELD_SECTION_SIZE: names, values, 32 each)
    max_list: usize,
    /// what the encoder knows we have (Section Acknowledgments and Insert Count Increments)
    acked: u64,
    /// sections waiting for inserts: stream -> (Required Insert Count, the section)
    blocked: BTreeMap<u64, (u64, Vec<u8>)>,
    /// bytes of the encoder stream not yet a whole instruction
    pending: Vec<u8>,
    out: Vec<u8>,
    /// the encoder stream broke: what came after is not read (the connection ends)
    failed: bool,
}

impl Decoder {
    pub fn new(max_capacity: usize, max_blocked: usize, max_list: usize) -> Decoder {
        Decoder { table: Table::default(), max_capacity, max_blocked, max_list, acked: 0, blocked: BTreeMap::new(), pending: Vec::new(), out: Vec::new(), failed: false }
    }

    /// the decoder stream's bytes made and not taken yet (Section Acknowledgments and Stream
    /// Cancellations: a stream not open yet keeps them here)
    pub fn waiting(&self) -> usize {
        self.out.len()
    }

    /// the decoder stream's bytes to send (taken)
    pub fn take_instructions(&mut self) -> Vec<u8> {
        // what we inserted and the encoder does not know of yet
        let n = self.table.insert_count() - self.acked;
        if n > 0 {
            put_int(&mut self.out, 0x00, 6, n);
            self.acked = self.table.insert_count();
        }
        core::mem::take(&mut self.out)
    }

    /// the bytes the dynamic table's entries take now (names, values and 32 each): never past
    /// table_capacity
    pub fn table_used(&self) -> usize {
        self.table.size
    }

    /// the capacity the encoder set (Set Dynamic Table Capacity; never past max_capacity)
    pub fn table_capacity(&self) -> usize {
        self.table.capacity
    }

    pub fn insert_count(&self) -> u64 {
        self.table.insert_count()
    }

    /// bytes of the peer's encoder stream; after an error none are read any more (the
    /// instructions before it count once, nothing is taken twice)
    pub fn on_encoder(&mut self, b: &[u8]) -> Result<(), QpackError> {
        if self.failed {
            return Err(err(QPACK_ENCODER_STREAM_ERROR, "the encoder stream failed before"));
        }
        let r = self.encoder_bytes(b);
        if r.is_err() {
            self.failed = true;
            self.pending.clear();
        }
        r
    }

    fn encoder_bytes(&mut self, b: &[u8]) -> Result<(), QpackError> {
        let e = |why| err(QPACK_ENCODER_STREAM_ERROR, why);
        let mut buf = core::mem::take(&mut self.pending);
        buf.extend_from_slice(b);
        let mut at = 0;
        loop {
            let rest = &buf[at..];
            let Some(&first) = rest.first() else { break };
            let limit = self.max_capacity;
            let used = if first & 0x80 != 0 {
                // Insert with Name Reference
                let Some((idx, k)) = get_int(rest, 6).map_err(|_| e("an integer too long"))? else { break };
                let Some((value, m)) = get_str(&rest[k..], 7, limit).map_err(|_| e("a value that cannot be read"))? else { break };
                let name = if first & 0x40 != 0 {
                    Vec::from(usize::try_from(idx).ok().and_then(|i| STATIC.get(i)).ok_or(e("a static index past the table"))?.0.as_bytes())
                } else {
                    let abs = self.table.insert_count().checked_sub(1 + idx).ok_or(e("a dynamic index past the table"))?;
                    self.table.get(abs).ok_or(e("an evicted entry"))?.0.clone()
                };
                self.table.insert(name, value).ok_or(e("an entry larger than the table"))?;
                k + m
            } else if first & 0x40 != 0 {
                // Insert with Literal Name: nothing decoded before all of it is there (a value that
                // comes in many pieces would decode the name with each)
                let Some(k) = str_len(rest, 5, limit).map_err(|_| e("a name that cannot be read"))? else { break };
                if str_len(&rest[k..], 7, limit).map_err(|_| e("a value that cannot be read"))?.is_none() {
                    break;
                }
                let Some((name, k)) = get_str(rest, 5, limit).map_err(|_| e("a name that cannot be read"))? else { break };
                let Some((value, m)) = get_str(&rest[k..], 7, limit).map_err(|_| e("a value that cannot be read"))? else { break };
                self.table.insert(name, value).ok_or(e("an entry larger than the table"))?;
                k + m
            } else if first & 0x20 != 0 {
                // Set Dynamic Table Capacity
                let Some((c, k)) = get_int(rest, 5).map_err(|_| e("an integer too long"))? else { break };
                if c > self.max_capacity as u64 {
                    return Err(e("a capacity above SETTINGS_QPACK_MAX_TABLE_CAPACITY"));
                }
                self.table.set_capacity(c as usize).ok_or(e("capacity"))?;
                k
            } else {
                // Duplicate
                let Some((idx, k)) = get_int(rest, 5).map_err(|_| e("an integer too long"))? else { break };
                let abs = self.table.insert_count().checked_sub(1 + idx).ok_or(e("a dynamic index past the table"))?;
                let (n, v) = self.table.get(abs).ok_or(e("an evicted entry"))?.clone();
                self.table.insert(n, v).ok_or(e("an entry larger than the table"))?;
                k
            };
            at += used;
        }
        // whole instructions are taken however many come at once; what waits for its rest is one
        // instruction, bounded by the most a valid one takes encoded: name and value within the
        // capacity decoded, Huffman codes up to 4 times that, their prefixes
        if buf.len() - at > self.max_capacity.max(4096).saturating_mul(4).saturating_add(64) {
            return Err(e("an encoder instruction too long"));
        }
        self.pending = buf.split_off(at);
        Ok(())
    }

    /// the streams whose blocked sections can be read now (decode them again)
    pub fn unblocked(&self) -> Vec<u64> {
        let n = self.table.insert_count();
        self.blocked.iter().filter(|(_, (ric, _))| *ric <= n).map(|(s, _)| *s).collect()
    }

    /// a stream reset or abandoned: its blocked section goes, the encoder hears of it
    pub fn cancel(&mut self, stream: u64) {
        self.blocked.remove(&stream);
        // Stream Cancellation (RFC 9204 4.4.2), whenever the dynamic table is in use
        if self.max_capacity > 0 {
            put_int(&mut self.out, 0x40, 6, stream);
        }
    }

    /// a field section of a stream (a section blocked before: `section` empty takes the kept one; another
    /// of that stream before it is an error: its acknowledgment would be taken for the kept one's, RFC
    /// 9204 4.4.1 -- HTTP/3 holds a stream's next HEADERS back meanwhile)
    pub fn decode(&mut self, stream: u64, section: &[u8]) -> Result<Decoded, QpackError> {
        if !section.is_empty() && self.blocked.contains_key(&stream) {
            return Err(err(QPACK_DECOMPRESSION_FAILED, "a field section on a stream whose last one is blocked"));
        }
        // a section blocked before keeps the Required Insert Count it was read with: inserts
        // since would wrap its encoded value to another one
        let (kept_ric, kept) = match section.is_empty().then(|| self.blocked.remove(&stream)).flatten() {
            Some((r, s)) => (Some(r), Some(s)),
            None => (None, None),
        };
        let section = kept.as_deref().unwrap_or(section);
        let e = |why| err(QPACK_DECOMPRESSION_FAILED, why);
        let (enc_ric, k) = get_int(section, 8).map_err(|_| e("an integer too long"))?.ok_or(e("a section cut short"))?;
        let rest = &section[k..];
        let &sb = rest.first().ok_or(e("a section cut short"))?;
        let (delta, k2) = get_int(rest, 7).map_err(|_| e("an integer too long"))?.ok_or(e("a section cut short"))?;
        let lines = &rest[k2..];
        // the Required Insert Count (4.5.1.1)
        let ric = if let Some(r) = kept_ric {
            r
        } else if enc_ric == 0 {
            0
        } else {
            let me = max_entries(self.max_capacity);
            if me == 0 {
                return Err(e("a Required Insert Count without a dynamic table"));
            }
            let full = 2 * me;
            if enc_ric > full {
                return Err(e("an encoded Required Insert Count past 2 MaxEntries"));
            }
            let total = self.table.insert_count();
            let max_value = total + me;
            let max_wrapped = (max_value / full) * full;
            let mut ric = max_wrapped + enc_ric - 1;
            if ric > max_value {
                if ric <= full {
                    return Err(e("a Required Insert Count that cannot be"));
                }
                ric -= full;
            }
            if ric == 0 {
                return Err(e("a Required Insert Count of 0 encoded as more"));
            }
            ric
        };
        let base = if sb & 0x80 == 0 { ric.checked_add(delta) } else { ric.checked_sub(delta + 1) }.ok_or(e("a Base below 0"))?;
        if ric > self.table.insert_count() {
            // the protocol's limit counts the sections still waiting for inserts (one readable
            // now but not taken yet waits for the program, not the encoder); the memory of all
            // kept is bounded apart
            let n = self.table.insert_count();
            if self.blocked.values().filter(|(r, _)| *r > n).count() >= self.max_blocked {
                return Err(e("more blocked streams than SETTINGS_QPACK_BLOCKED_STREAMS"));
            }
            if self.blocked.len() >= self.max_blocked.saturating_mul(2).saturating_add(16) {
                return Err(e("too many sections kept that were not taken"));
            }
            // a section kept must be one that can decode within the field list's limit: no
            // longer than its largest encoding (a Huffman code 4 times the decoded bytes, and
            // the prefixes) -- a caller of decode without HTTP/3's frame bound keeps no more
            if section.len() > self.max_list.saturating_mul(4).saturating_add(64) {
                return Err(e("a blocked field section longer than the field list's limit allows"));
            }
            self.blocked.insert(stream, (ric, Vec::from(section)));
            return Ok(Decoded::Blocked);
        }
        let mut fields = Vec::new();
        let mut size = 0usize;
        let mut max_ref: Option<u64> = None;
        let limit = self.max_list;
        let mut at = 0;
        let dynamic = |abs: u64, max_ref: &mut Option<u64>, table: &Table| -> Result<(Vec<u8>, Vec<u8>), QpackError> {
            if abs >= ric {
                return Err(e("a reference at or past the Required Insert Count"));
            }
            *max_ref = Some(max_ref.map_or(abs, |m| m.max(abs)));
            table.get(abs).cloned().ok_or(e("an evicted entry"))
        };
        while at < lines.len() {
            let b = &lines[at..];
            let first = b[0];
            let short = || e("a field line cut short");
            let int = |b: &[u8], n| get_int(b, n).map_err(|_| e("an integer too long"))?.ok_or(short());
            let s = |b: &[u8], n| get_str(b, n, limit).map_err(|_| e("a string that cannot be read"))?.ok_or(short());
            let (field, used) = if first & 0x80 != 0 {
                // Indexed Field Line
                let (idx, k) = int(b, 6)?;
                let (n, v) = if first & 0x40 != 0 {
                    let (n, v) = usize::try_from(idx).ok().and_then(|i| STATIC.get(i)).ok_or(e("a static index past the table"))?;
                    (Vec::from(n.as_bytes()), Vec::from(v.as_bytes()))
                } else {
                    dynamic(base.checked_sub(1 + idx).ok_or(e("a relative index past the Base"))?, &mut max_ref, &self.table)?
                };
                (Field { name: n, value: v, never_index: false }, k)
            } else if first & 0x40 != 0 {
                // Literal Field Line with Name Reference
                let (idx, k) = int(b, 4)?;
                let name = if first & 0x10 != 0 {
                    Vec::from(usize::try_from(idx).ok().and_then(|i| STATIC.get(i)).ok_or(e("a static index past the table"))?.0.as_bytes())
                } else {
                    dynamic(base.checked_sub(1 + idx).ok_or(e("a relative index past the Base"))?, &mut max_ref, &self.table)?.0
                };
                let (value, m) = s(&b[k..], 7)?;
                (Field { name, value, never_index: first & 0x20 != 0 }, k + m)
            } else if first & 0x20 != 0 {
                // Literal Field Line with Literal Name
                let (name, k) = s(b, 3)?;
                let (value, m) = s(&b[k..], 7)?;
                (Field { name, value, never_index: first & 0x10 != 0 }, k + m)
            } else if first & 0x10 != 0 {
                // Indexed Field Line with Post-Base Index
                let (idx, k) = int(b, 4)?;
                let (n, v) = dynamic(base.checked_add(idx).ok_or(e("an index past the table"))?, &mut max_ref, &self.table)?;
                (Field { name: n, value: v, never_index: false }, k)
            } else {
                // Literal Field Line with Post-Base Name Reference
                let (idx, k) = int(b, 3)?;
                let name = dynamic(base.checked_add(idx).ok_or(e("an index past the table"))?, &mut max_ref, &self.table)?.0;
                let (value, m) = s(&b[k..], 7)?;
                (Field { name, value, never_index: first & 0x08 != 0 }, k + m)
            };
            size += field.name.len() + field.value.len() + 32;
            if size > limit {
                return Err(err(QPACK_DECOMPRESSION_FAILED, "a field section larger than its limit"));
            }
            fields.push(field);
            at += used;
        }
        // the Required Insert Count is exactly the largest reference plus one (4.5.1.1)
        if ric != max_ref.map_or(0, |m| m + 1) {
            return Err(e("a Required Insert Count that is not the largest reference plus one"));
        }
        if ric > 0 {
            // Section Acknowledgment (4.4.1)
            put_int(&mut self.out, 0x80, 7, stream);
            self.acked = self.acked.max(ric);
        }
        Ok(Decoded::Fields(fields))
    }
}

// ------------------------------------------------------------------ the encoder

/// the sections that name dynamic entries and wait for their acknowledgment, at most: past it, or past
/// MAX_OPEN_REFS, a section names static entries and literals alone (a decoder that never acknowledges
/// them, as RFC 9204 2.2.2.1 asks, costs no more)
pub const MAX_OPEN_SECTIONS: usize = 1024;
/// the references in those sections, at most
pub const MAX_OPEN_REFS: usize = 16 * 1024;

/// an encoder: field sections, with entries of its dynamic table when the peer allows one
pub struct Encoder {
    table: Table,
    /// what the peer allows (its SETTINGS) and what we use of it
    peer_capacity: usize,
    peer_blocked: usize,
    max_capacity: usize,
    /// the Known Received Count (RFC 9204 2.1.4)
    known: u64,
    /// sections not yet acknowledged: stream -> (Required Insert Count, the entries they refer to)
    sections: BTreeMap<u64, VecDeque<(u64, Vec<u64>)>>,
    /// how many those are, and the references in them
    open: usize,
    open_refs: usize,
    /// references of unacknowledged sections per absolute index
    refs: BTreeMap<u64, u32>,
    /// fields seen once: a second time they are inserted
    seen: VecDeque<(Vec<u8>, Vec<u8>)>,
    out: Vec<u8>,
    /// set_peer came (only the first counts)
    peer_set: bool,
    /// the start of a decoder-stream instruction whose rest has not come yet
    dec_in: Vec<u8>,
    /// the decoder stream broke: what came after is not read
    failed: bool,
}

impl Default for Encoder {
    fn default() -> Encoder {
        Encoder::new(4096)
    }
}

impl Encoder {
    /// an encoder that uses at most `max_capacity` bytes of what the peer allows
    pub fn new(max_capacity: usize) -> Encoder {
        Encoder { table: Table::default(), peer_capacity: 0, peer_blocked: 0, max_capacity, known: 0, sections: BTreeMap::new(), open: 0, open_refs: 0, refs: BTreeMap::new(), seen: VecDeque::new(), out: Vec::new(), peer_set: false, dec_in: Vec::new(), failed: false }
    }

    /// the peer's SETTINGS_QPACK_MAX_TABLE_CAPACITY and SETTINGS_QPACK_BLOCKED_STREAMS; only the
    /// first call counts (SETTINGS come once: a capacity that changed under a table in use would
    /// break the Required Insert Count's encoding) -> false for a later one
    pub fn set_peer(&mut self, capacity: u64, blocked: u64) -> bool {
        if self.peer_set {
            return false;
        }
        self.peer_set = true;
        self.peer_capacity = capacity.min(usize::MAX as u64) as usize;
        self.peer_blocked = blocked.min(1 << 20) as usize;
        let c = self.peer_capacity.min(self.max_capacity);
        if c > 0 && self.table.capacity == 0 {
            self.table.capacity = c;
            put_int(&mut self.out, 0x20, 5, c as u64);
        }
        true
    }

    /// the sections sent that name dynamic entries and are neither acknowledged nor cancelled
    pub fn open_sections(&self) -> usize {
        self.open
    }

    /// the references to dynamic entries in those
    pub fn open_refs(&self) -> usize {
        self.open_refs
    }

    /// the encoder stream's bytes made and not taken yet
    pub fn waiting(&self) -> usize {
        self.out.len()
    }

    /// the encoder stream's bytes to send (taken)
    pub fn take_instructions(&mut self) -> Vec<u8> {
        core::mem::take(&mut self.out)
    }

    /// the streams with sections the decoder has not acknowledged that refer to entries it may
    /// not have (blocked at the peer)
    fn blocked_streams(&self) -> usize {
        self.sections.values().filter(|q| q.iter().any(|(ric, _)| *ric > self.known)).count()
    }

    /// the peer's decoder stream, in any pieces: an instruction cut short waits for its rest,
    /// each whole one counts once; after an error none are read any more
    pub fn on_decoder(&mut self, b: &[u8]) -> Result<(), QpackError> {
        if self.failed {
            return Err(err(QPACK_DECODER_STREAM_ERROR, "the decoder stream failed before"));
        }
        let r = self.decoder_bytes(b);
        if r.is_err() {
            self.failed = true;
        }
        r
    }

    fn decoder_bytes(&mut self, b: &[u8]) -> Result<(), QpackError> {
        let e = |why| err(QPACK_DECODER_STREAM_ERROR, why);
        let mut buf = core::mem::take(&mut self.dec_in);
        buf.extend_from_slice(b);
        let mut at = 0;
        while at < buf.len() {
            let first = buf[at];
            let prefix = if first & 0x80 != 0 { 7 } else { 6 };
            let Some((v, k)) = get_int(&buf[at..], prefix).map_err(|_| e("an integer too long"))? else { break };
            if first & 0x80 != 0 {
                // Section Acknowledgment: the oldest section of the stream
                let q = self.sections.get_mut(&v).ok_or(e("an acknowledgment of a stream without sections"))?;
                let (ric, refs) = q.pop_front().ok_or(e("an acknowledgment of a stream without sections"))?;
                if q.is_empty() {
                    self.sections.remove(&v);
                }
                self.settled(&refs);
                self.known = self.known.max(ric);
            } else if first & 0x40 != 0 {
                // Stream Cancellation
                if let Some(q) = self.sections.remove(&v) {
                    for (_, refs) in q {
                        self.settled(&refs);
                    }
                }
            } else {
                // Insert Count Increment
                if v == 0 || self.known + v > self.table.insert_count() {
                    return Err(e("an Insert Count Increment past what was inserted"));
                }
                self.known += v;
            }
            at += k;
        }
        self.dec_in = buf.split_off(at);
        Ok(())
    }

    /// a section acknowledged or cancelled: its references go
    fn settled(&mut self, refs: &[u64]) {
        self.open -= 1;
        self.open_refs -= refs.len();
        for r in refs {
            if let Some(c) = self.refs.get_mut(r) {
                *c -= 1;
                if *c == 0 {
                    self.refs.remove(r);
                }
            }
        }
    }

    /// room for `need` bytes by evicting entries the decoder has and no section refers to
    fn evict_for(&mut self, need: usize) -> bool {
        if need > self.table.capacity {
            return false;
        }
        let mut size = self.table.size;
        let mut n = 0;
        while size + need > self.table.capacity {
            let abs = self.table.base + n as u64;
            let Some((nm, v)) = self.table.entries.get(n) else { return false };
            if abs >= self.known || self.refs.contains_key(&abs) {
                return false;
            }
            size -= entry_size(nm, v);
            n += 1;
        }
        for _ in 0..n {
            if let Some((nm, v)) = self.table.entries.pop_front() {
                self.table.size -= entry_size(&nm, &v);
                self.table.base += 1;
            }
        }
        true
    }

    fn find_dynamic(&self, name: &[u8], value: &[u8]) -> (Option<u64>, Option<u64>) {
        let mut exact = None;
        let mut by_name = None;
        for (i, (n, v)) in self.table.entries.iter().enumerate().rev() {
            if n.as_slice() == name {
                let abs = self.table.base + i as u64;
                if v.as_slice() == value && exact.is_none() {
                    exact = Some(abs);
                }
                if by_name.is_none() {
                    by_name = Some(abs);
                }
            }
        }
        (exact, by_name)
    }

    /// a field section for `stream` into `out` (its encoder stream bytes: take_instructions)
    pub fn encode(&mut self, stream: u64, fields: &[Field], out: &mut Vec<u8>) {
        // past the budget of sections that wait, none more that would: no reference, no insert (the
        // references of this one count as they come)
        let sections = self.open < MAX_OPEN_SECTIONS;
        let may_block = self.blocked_streams() < self.peer_blocked || self.sections.get(&stream).is_some_and(|q| q.iter().any(|(r, _)| *r > self.known));
        let mut lines = Vec::new();
        let mut refs: Vec<u64> = Vec::new();
        // relative indexes are written after the Base is known: the lines are made first with
        // absolute indexes
        enum L {
            Static(usize),
            StaticName(usize, Vec<u8>, bool),
            Dyn(u64),
            DynName(u64, Vec<u8>, bool),
            Lit(Vec<u8>, Vec<u8>, bool),
        }
        let mut plan = Vec::new();
        for f in fields {
            let (name, value) = (&f.name[..], &f.value[..]);
            let st_exact = STATIC.iter().position(|(n, v)| n.as_bytes() == name && v.as_bytes() == value);
            let st_name = STATIC.iter().position(|(n, _)| n.as_bytes() == name);
            if let (Some(i), false) = (st_exact, f.never_index) {
                plan.push(L::Static(i));
                continue;
            }
            if f.never_index {
                plan.push(match st_name {
                    Some(i) => L::StaticName(i, Vec::from(value), true),
                    None => L::Lit(Vec::from(name), Vec::from(value), true),
                });
                continue;
            }
            let dynamic = sections && self.open_refs + refs.len() < MAX_OPEN_REFS;
            let usable = |abs: u64, known: u64| dynamic && (abs < known || may_block);
            let (d_exact, d_name) = self.find_dynamic(name, value);
            if let Some(abs) = d_exact.filter(|a| usable(*a, self.known)) {
                plan.push(L::Dyn(abs));
                refs.push(abs);
                // counted at once: a later insert of this section must not evict it
                *self.refs.entry(abs).or_insert(0) += 1;
                continue;
            }
            // insert what came before (or has a name we know) and fits in a quarter of the table
            let size = entry_size(name, value);
            let again = self.seen.iter().any(|(n, v)| n.as_slice() == name && v.as_slice() == value);
            let worth = dynamic && self.table.capacity > 0 && size <= self.table.capacity / 4 && (again || st_name.is_some() || d_name.is_some());
            if worth && d_exact.is_none() && self.evict_for(size) {
                // the entry's name: a static one, a dynamic one, or literal
                match (st_name, d_name) {
                    (Some(i), _) => {
                        put_int(&mut self.out, 0xc0, 6, i as u64);
                        put_str(&mut self.out, 0x00, 7, value);
                    }
                    (None, Some(abs)) if abs >= self.table.base => {
                        let rel = self.table.insert_count() - 1 - abs;
                        put_int(&mut self.out, 0x80, 6, rel);
                        put_str(&mut self.out, 0x00, 7, value);
                    }
                    _ => {
                        put_str(&mut self.out, 0x40, 5, name);
                        put_str(&mut self.out, 0x00, 7, value);
                    }
                }
                self.table.size += size;
                self.table.entries.push_back((Vec::from(name), Vec::from(value)));
                let abs = self.table.insert_count() - 1;
                if may_block {
                    plan.push(L::Dyn(abs));
                    refs.push(abs);
                    // counted at once: a later insert of this section must not evict it
                    *self.refs.entry(abs).or_insert(0) += 1;
                    continue;
                }
            } else if !again && self.table.capacity > 0 && size <= self.table.capacity / 4 {
                // remembered only what could be inserted when it comes again
                self.seen.push_back((Vec::from(name), Vec::from(value)));
                if self.seen.len() > 64 {
                    self.seen.pop_front();
                }
            }
            match (st_name, self.find_dynamic(name, value).1.filter(|a| usable(*a, self.known))) {
                (Some(i), _) => plan.push(L::StaticName(i, Vec::from(value), false)),
                (None, Some(abs)) => {
                    plan.push(L::DynName(abs, Vec::from(value), false));
                    refs.push(abs);
                    // counted at once: a later insert of this section must not evict it
                    *self.refs.entry(abs).or_insert(0) += 1;
                }
                _ => plan.push(L::Lit(Vec::from(name), Vec::from(value), false)),
            }
        }
        let ric = refs.iter().max().map_or(0, |m| m + 1);
        let base = self.table.insert_count();
        for l in plan {
            match l {
                L::Static(i) => put_int(&mut lines, 0xc0, 6, i as u64),
                L::StaticName(i, v, never) => {
                    put_int(&mut lines, 0x50 | if never { 0x20 } else { 0 }, 4, i as u64);
                    put_str(&mut lines, 0x00, 7, &v);
                }
                L::Dyn(abs) => put_int(&mut lines, 0x80, 6, base - 1 - abs),
                L::DynName(abs, v, never) => {
                    put_int(&mut lines, 0x40 | if never { 0x20 } else { 0 }, 4, base - 1 - abs);
                    put_str(&mut lines, 0x00, 7, &v);
                }
                L::Lit(n, v, never) => {
                    put_str(&mut lines, 0x20 | if never { 0x10 } else { 0 }, 3, &n);
                    put_str(&mut lines, 0x00, 7, &v);
                }
            }
        }
        // the prefix: the encoded Required Insert Count and the Base (base >= ric: S = 0)
        // MaxEntries of the decoder's SETTINGS_QPACK_MAX_TABLE_CAPACITY (4.5.1.1)
        let enc_ric = if ric == 0 { 0 } else { ric % (2 * max_entries(self.peer_capacity).max(1)) + 1 };
        put_int(out, 0x00, 8, enc_ric);
        put_int(out, 0x00, 7, if ric == 0 { 0 } else { base - ric });
        out.extend_from_slice(&lines);
        if ric > 0 {
            self.open += 1;
            self.open_refs += refs.len();
            self.sections.entry(stream).or_default().push_back((ric, refs));
        }
    }
}
