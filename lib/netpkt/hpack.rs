// hpack -- HPACK, the header compression of HTTP/2 (RFC 7541), without I/O
//
//   Field { name, value, never_index }   a header field as bytes (an HTTP/2 value need not be
//                        UTF-8); never_index: a literal that neither the table nor an intermediary
//                        may keep (7.1.3), as for a short secret an attacker could guess by size
//   Decoder::new(max_table, max_list)   decode(block) -> the fields of one header block;
//                        set_max_table(n) when the size this side announced changes
//                        (SETTINGS_HEADER_TABLE_SIZE): smaller, the next block must begin with an
//                        update within it; set_max_list(n)
//   Encoder::new()       encode(fields, out) appends one header block; set_max_table(n) when the
//                        peer's SETTINGS_HEADER_TABLE_SIZE changes (the next block begins with the
//                        update, the smallest value first when it went down and up again)
//   huffman_encode(bytes, out) / huffman_decode(bytes) / huffman_len(bytes)
//   STATIC               the static table (index 1 to 61)
//
// The decoder's limits: an integer of at most four bytes after its prefix (from 2^28 on an
// error), a string within the block, Huffman padding of at most 7 one bits and no EOS, an index
// into the tables, a table size update only at the start of a block and within what this side
// announced, and the decoded list's size (each field's name and value and 32, RFC 9113's
// SETTINGS_MAX_HEADER_LIST_SIZE): past it the block is still read to its end, so the dynamic
// table stays the peer's, and the fields are dropped (HpackError::ListSize, which HTTP/2 may answer
// with 431 instead of ending the connection).  Every other error leaves the table unknown: the
// connection must end (COMPRESSION_ERROR).

use alloc::collections::VecDeque;
use alloc::vec::Vec;

/// a header field: name and value as bytes
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: Vec<u8>,
    pub value: Vec<u8>,
    /// a literal never indexed (RFC 7541 6.2.3): no table keeps it, an intermediary passes it on
    /// so
    pub never_index: bool,
}

impl Field {
    pub fn new(name: &[u8], value: &[u8]) -> Field {
        Field { name: name.to_vec(), value: value.to_vec(), never_index: false }
    }
    /// a field no table may keep (a password, a short cookie)
    pub fn secret(name: &[u8], value: &[u8]) -> Field {
        Field { name: name.to_vec(), value: value.to_vec(), never_index: true }
    }
    /// its size in a table and in a header list: name, value and 32 (4.1)
    pub fn size(&self) -> usize {
        self.name.len() + self.value.len() + 32
    }
}

/// why a header block could not be read
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HpackError {
    /// the block ends inside a representation
    Truncated,
    /// an integer of more than four bytes after its prefix (2^28 and more past it)
    Integer,
    /// an index 0, or past both tables
    Index,
    /// Huffman: padding of more than 7 bits or not of ones, or the EOS symbol
    Huffman,
    /// a table size update past what was announced, after the first field, or missing after
    /// the announced size went down
    TableSize,
    /// the decoded list is larger than allowed; the block was read to its end, the table is the
    /// peer's still
    ListSize,
}

/// the size of a new dynamic table (SETTINGS_HEADER_TABLE_SIZE's default, RFC 9113 6.5.2)
pub const DEFAULT_TABLE: usize = 4096;

/// RFC 7541 Appendix B: the Huffman code of each symbol (0 to 255, 256 = EOS): (code, bits)
pub(crate) const HUFFMAN: [(u32, u8); 257] = [
    (0x1ff8, 13), (0x7fffd8, 23), (0xfffffe2, 28), (0xfffffe3, 28), (0xfffffe4, 28), (0xfffffe5, 28),
    (0xfffffe6, 28), (0xfffffe7, 28), (0xfffffe8, 28), (0xffffea, 24), (0x3ffffffc, 30), (0xfffffe9, 28),
    (0xfffffea, 28), (0x3ffffffd, 30), (0xfffffeb, 28), (0xfffffec, 28), (0xfffffed, 28), (0xfffffee, 28),
    (0xfffffef, 28), (0xffffff0, 28), (0xffffff1, 28), (0xffffff2, 28), (0x3ffffffe, 30), (0xffffff3, 28),
    (0xffffff4, 28), (0xffffff5, 28), (0xffffff6, 28), (0xffffff7, 28), (0xffffff8, 28), (0xffffff9, 28),
    (0xffffffa, 28), (0xffffffb, 28), (0x14, 6), (0x3f8, 10), (0x3f9, 10), (0xffa, 12),
    (0x1ff9, 13), (0x15, 6), (0xf8, 8), (0x7fa, 11), (0x3fa, 10), (0x3fb, 10),
    (0xf9, 8), (0x7fb, 11), (0xfa, 8), (0x16, 6), (0x17, 6), (0x18, 6),
    (0x0, 5), (0x1, 5), (0x2, 5), (0x19, 6), (0x1a, 6), (0x1b, 6),
    (0x1c, 6), (0x1d, 6), (0x1e, 6), (0x1f, 6), (0x5c, 7), (0xfb, 8),
    (0x7ffc, 15), (0x20, 6), (0xffb, 12), (0x3fc, 10), (0x1ffa, 13), (0x21, 6),
    (0x5d, 7), (0x5e, 7), (0x5f, 7), (0x60, 7), (0x61, 7), (0x62, 7),
    (0x63, 7), (0x64, 7), (0x65, 7), (0x66, 7), (0x67, 7), (0x68, 7),
    (0x69, 7), (0x6a, 7), (0x6b, 7), (0x6c, 7), (0x6d, 7), (0x6e, 7),
    (0x6f, 7), (0x70, 7), (0x71, 7), (0x72, 7), (0xfc, 8), (0x73, 7),
    (0xfd, 8), (0x1ffb, 13), (0x7fff0, 19), (0x1ffc, 13), (0x3ffc, 14), (0x22, 6),
    (0x7ffd, 15), (0x3, 5), (0x23, 6), (0x4, 5), (0x24, 6), (0x5, 5),
    (0x25, 6), (0x26, 6), (0x27, 6), (0x6, 5), (0x74, 7), (0x75, 7),
    (0x28, 6), (0x29, 6), (0x2a, 6), (0x7, 5), (0x2b, 6), (0x76, 7),
    (0x2c, 6), (0x8, 5), (0x9, 5), (0x2d, 6), (0x77, 7), (0x78, 7),
    (0x79, 7), (0x7a, 7), (0x7b, 7), (0x7ffe, 15), (0x7fc, 11), (0x3ffd, 14),
    (0x1ffd, 13), (0xffffffc, 28), (0xfffe6, 20), (0x3fffd2, 22), (0xfffe7, 20), (0xfffe8, 20),
    (0x3fffd3, 22), (0x3fffd4, 22), (0x3fffd5, 22), (0x7fffd9, 23), (0x3fffd6, 22), (0x7fffda, 23),
    (0x7fffdb, 23), (0x7fffdc, 23), (0x7fffdd, 23), (0x7fffde, 23), (0xffffeb, 24), (0x7fffdf, 23),
    (0xffffec, 24), (0xffffed, 24), (0x3fffd7, 22), (0x7fffe0, 23), (0xffffee, 24), (0x7fffe1, 23),
    (0x7fffe2, 23), (0x7fffe3, 23), (0x7fffe4, 23), (0x1fffdc, 21), (0x3fffd8, 22), (0x7fffe5, 23),
    (0x3fffd9, 22), (0x7fffe6, 23), (0x7fffe7, 23), (0xffffef, 24), (0x3fffda, 22), (0x1fffdd, 21),
    (0xfffe9, 20), (0x3fffdb, 22), (0x3fffdc, 22), (0x7fffe8, 23), (0x7fffe9, 23), (0x1fffde, 21),
    (0x7fffea, 23), (0x3fffdd, 22), (0x3fffde, 22), (0xfffff0, 24), (0x1fffdf, 21), (0x3fffdf, 22),
    (0x7fffeb, 23), (0x7fffec, 23), (0x1fffe0, 21), (0x1fffe1, 21), (0x3fffe0, 22), (0x1fffe2, 21),
    (0x7fffed, 23), (0x3fffe1, 22), (0x7fffee, 23), (0x7fffef, 23), (0xfffea, 20), (0x3fffe2, 22),
    (0x3fffe3, 22), (0x3fffe4, 22), (0x7ffff0, 23), (0x3fffe5, 22), (0x3fffe6, 22), (0x7ffff1, 23),
    (0x3ffffe0, 26), (0x3ffffe1, 26), (0xfffeb, 20), (0x7fff1, 19), (0x3fffe7, 22), (0x7ffff2, 23),
    (0x3fffe8, 22), (0x1ffffec, 25), (0x3ffffe2, 26), (0x3ffffe3, 26), (0x3ffffe4, 26), (0x7ffffde, 27),
    (0x7ffffdf, 27), (0x3ffffe5, 26), (0xfffff1, 24), (0x1ffffed, 25), (0x7fff2, 19), (0x1fffe3, 21),
    (0x3ffffe6, 26), (0x7ffffe0, 27), (0x7ffffe1, 27), (0x3ffffe7, 26), (0x7ffffe2, 27), (0xfffff2, 24),
    (0x1fffe4, 21), (0x1fffe5, 21), (0x3ffffe8, 26), (0x3ffffe9, 26), (0xffffffd, 28), (0x7ffffe3, 27),
    (0x7ffffe4, 27), (0x7ffffe5, 27), (0xfffec, 20), (0xfffff3, 24), (0xfffed, 20), (0x1fffe6, 21),
    (0x3fffe9, 22), (0x1fffe7, 21), (0x1fffe8, 21), (0x7ffff3, 23), (0x3fffea, 22), (0x3fffeb, 22),
    (0x1ffffee, 25), (0x1ffffef, 25), (0xfffff4, 24), (0xfffff5, 24), (0x3ffffea, 26), (0x7ffff4, 23),
    (0x3ffffeb, 26), (0x7ffffe6, 27), (0x3ffffec, 26), (0x3ffffed, 26), (0x7ffffe7, 27), (0x7ffffe8, 27),
    (0x7ffffe9, 27), (0x7ffffea, 27), (0x7ffffeb, 27), (0xffffffe, 28), (0x7ffffec, 27), (0x7ffffed, 27),
    (0x7ffffee, 27), (0x7ffffef, 27), (0x7fffff0, 27), (0x3ffffee, 26), (0x3fffffff, 30),
];

/// RFC 7541 Appendix A: the static table (index 1 to 61)
pub const STATIC: [(&str, &str); 61] = [
    (":authority", ""),
    (":method", "GET"),
    (":method", "POST"),
    (":path", "/"),
    (":path", "/index.html"),
    (":scheme", "http"),
    (":scheme", "https"),
    (":status", "200"),
    (":status", "204"),
    (":status", "206"),
    (":status", "304"),
    (":status", "400"),
    (":status", "404"),
    (":status", "500"),
    ("accept-charset", ""),
    ("accept-encoding", "gzip, deflate"),
    ("accept-language", ""),
    ("accept-ranges", ""),
    ("accept", ""),
    ("access-control-allow-origin", ""),
    ("age", ""),
    ("allow", ""),
    ("authorization", ""),
    ("cache-control", ""),
    ("content-disposition", ""),
    ("content-encoding", ""),
    ("content-language", ""),
    ("content-length", ""),
    ("content-location", ""),
    ("content-range", ""),
    ("content-type", ""),
    ("cookie", ""),
    ("date", ""),
    ("etag", ""),
    ("expect", ""),
    ("expires", ""),
    ("from", ""),
    ("host", ""),
    ("if-match", ""),
    ("if-modified-since", ""),
    ("if-none-match", ""),
    ("if-range", ""),
    ("if-unmodified-since", ""),
    ("last-modified", ""),
    ("link", ""),
    ("location", ""),
    ("max-forwards", ""),
    ("proxy-authenticate", ""),
    ("proxy-authorization", ""),
    ("range", ""),
    ("referer", ""),
    ("refresh", ""),
    ("retry-after", ""),
    ("server", ""),
    ("set-cookie", ""),
    ("strict-transport-security", ""),
    ("transfer-encoding", ""),
    ("user-agent", ""),
    ("vary", ""),
    ("via", ""),
    ("www-authenticate", ""),
];


/// the canonical form of HUFFMAN: per code length the first code, how many and where they
/// start in SYMS (the symbols of a length in code order)
struct Canon {
    first: [u32; 31],
    count: [u16; 31],
    offset: [u16; 31],
    syms: [u16; 257],
}

const fn canon() -> Canon {
    let mut c = Canon { first: [0; 31], count: [0; 31], offset: [0; 31], syms: [0; 257] };
    let mut n = 0;
    let mut len = 1;
    while len <= 30 {
        c.offset[len] = n as u16;
        let mut s = 0;
        while s < 257 {
            let (code, l) = HUFFMAN[s];
            if l as usize == len {
                if c.count[len] == 0 {
                    c.first[len] = code;
                }
                // canonical: the codes of a length follow one another in the symbols' order
                assert!(code == c.first[len] + c.count[len] as u32);
                c.syms[n] = s as u16;
                n += 1;
                c.count[len] += 1;
            }
            s += 1;
        }
        len += 1;
    }
    assert!(n == 257);
    c
}

static CANON: Canon = canon();

/// the bytes Huffman-coded (5.2): the codes, padded to a byte with ones
pub fn huffman_encode(data: &[u8], out: &mut Vec<u8>) {
    let (mut acc, mut bits) = (0u64, 0u32);
    for &b in data {
        let (code, len) = HUFFMAN[b as usize];
        acc = (acc << len) | code as u64;
        bits += len as u32;
        while bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
        acc &= (1u64 << bits) - 1;
    }
    if bits > 0 {
        out.push(((acc << (8 - bits)) | ((1u64 << (8 - bits)) - 1)) as u8);
    }
}

/// the length of data Huffman-coded
pub fn huffman_len(data: &[u8]) -> usize {
    // the bits summed in 64 bits (a 32-bit target's usize may not hold them, the bytes it does)
    let bits: u64 = data.iter().map(|&b| HUFFMAN[b as usize].1 as u64).sum();
    usize::try_from(bits.div_ceil(8)).unwrap_or(usize::MAX)
}

/// Huffman-coded bytes back -> None for padding of more than 7 bits or not of ones, or EOS
pub fn huffman_decode(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() * 8 / 5);
    huffman_walk(data, |b| out.push(b)).then_some(out)
}

/// Huffman-coded bytes, each symbol to `emit` -> false as huffman_decode's None (the padding,
/// EOS, a code past 30 bits); a check without output emits nowhere
fn huffman_walk(data: &[u8], mut emit: impl FnMut(u8)) -> bool {
    let (mut code, mut len) = (0u32, 0usize);
    for &byte in data {
        for i in (0..8).rev() {
            code = (code << 1) | ((byte >> i) & 1) as u32;
            len += 1;
            if len > 30 {
                return false;
            }
            let (first, count) = (CANON.first[len], CANON.count[len] as u32);
            if count > 0 && code >= first && code - first < count {
                let sym = CANON.syms[CANON.offset[len] as usize + (code - first) as usize];
                if sym == 256 {
                    return false;
                }
                emit(sym as u8);
                code = 0;
                len = 0;
            }
        }
    }
    // the padding: fewer than 8 bits, all ones (the start of EOS)
    len <= 7 && code == (1u32 << len) - 1
}

/// an integer with an n-bit prefix (5.1); `first` holds the bits above the prefix
fn put_int(out: &mut Vec<u8>, first: u8, n: u32, mut v: usize) {
    let max = (1usize << n) - 1;
    if v < max {
        out.push(first | v as u8);
        return;
    }
    out.push(first | max as u8);
    v -= max;
    while v >= 128 {
        out.push((v % 128) as u8 | 0x80);
        v /= 128;
    }
    out.push(v as u8);
}

/// a string literal (5.2): Huffman-coded when that is shorter
fn put_str(out: &mut Vec<u8>, s: &[u8]) {
    let h = huffman_len(s);
    if h < s.len() {
        put_int(out, 0x80, 7, h);
        huffman_encode(s, out);
    } else {
        put_int(out, 0, 7, s.len());
        out.extend_from_slice(s);
    }
}

struct In<'a> {
    b: &'a [u8],
    at: usize,
}

impl In<'_> {
    fn byte(&mut self) -> Result<u8, HpackError> {
        let v = *self.b.get(self.at).ok_or(HpackError::Truncated)?;
        self.at += 1;
        Ok(v)
    }
    fn int(&mut self, n: u32) -> Result<usize, HpackError> {
        let max = (1usize << n) - 1;
        let mut v = (self.byte()? as usize) & max;
        if v < max {
            return Ok(v);
        }
        let mut shift = 0;
        loop {
            let b = self.byte()?;
            if shift > 21 {
                return Err(HpackError::Integer);
            }
            v += ((b & 0x7f) as usize) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
    }
    fn str(&mut self) -> Result<Vec<u8>, HpackError> {
        let huff = self.b.get(self.at).ok_or(HpackError::Truncated)? & 0x80 != 0;
        let len = self.int(7)?;
        let s = self.b.get(self.at..self.at.checked_add(len).ok_or(HpackError::Truncated)?).ok_or(HpackError::Truncated)?;
        self.at += len;
        if huff { huffman_decode(s).ok_or(HpackError::Huffman) } else { Ok(s.to_vec()) }
    }
    /// a string read past and checked as str() checks it (its length, its Huffman code: padding
    /// and EOS), nothing kept
    fn skip_str(&mut self) -> Result<(), HpackError> {
        let huff = self.b.get(self.at).ok_or(HpackError::Truncated)? & 0x80 != 0;
        let len = self.int(7)?;
        let s = self.b.get(self.at..self.at.checked_add(len).ok_or(HpackError::Truncated)?).ok_or(HpackError::Truncated)?;
        self.at += len;
        if huff && !huffman_walk(s, |_| {}) {
            return Err(HpackError::Huffman);
        }
        Ok(())
    }
}

/// a dynamic table (2.3.2): the newest entry first, its size kept within max
#[derive(Clone, Debug, Default)]
struct Table {
    entries: VecDeque<(Vec<u8>, Vec<u8>)>,
    size: usize,
    max: usize,
}

impl Table {
    fn new(max: usize) -> Table {
        Table { entries: VecDeque::new(), size: 0, max }
    }
    fn evict_to(&mut self, max: usize) {
        while self.size > max {
            let Some((n, v)) = self.entries.pop_back() else { break };
            self.size -= n.len() + v.len() + 32;
        }
    }
    fn resize(&mut self, max: usize) {
        self.max = max;
        self.evict_to(max);
    }
    /// 4.4: an entry larger than the table empties it and is not kept
    fn insert(&mut self, name: Vec<u8>, value: Vec<u8>) {
        let size = name.len() + value.len() + 32;
        if size > self.max {
            self.entries.clear();
            self.size = 0;
            return;
        }
        self.evict_to(self.max - size);
        self.size += size;
        self.entries.push_front((name, value));
    }
    /// index 1 to 61 the static table, from 62 this one
    fn get(&self, i: usize) -> Result<(&[u8], &[u8]), HpackError> {
        match i {
            0 => Err(HpackError::Index),
            1..=61 => Ok((STATIC[i - 1].0.as_bytes(), STATIC[i - 1].1.as_bytes())),
            _ => self.entries.get(i - 62).map(|(n, v)| (&n[..], &v[..])).ok_or(HpackError::Index),
        }
    }
}

/// the receiving side of HPACK: one per connection, fed every header block in order
#[derive(Clone, Debug)]
pub struct Decoder {
    table: Table,
    /// the size this side announced: updates may not exceed it
    limit: usize,
    /// the announced size went down below the table's: the next block must begin with an update
    /// within this
    must_update: Option<usize>,
    max_list: usize,
}

impl Decoder {
    /// max_table: the size this side announced (DEFAULT_TABLE unless its SETTINGS say
    /// otherwise); max_list: the largest header list it takes
    pub fn new(max_table: usize, max_list: usize) -> Decoder {
        Decoder { table: Table::new(max_table), limit: max_table, must_update: None, max_list }
    }

    /// the size this side announces now (after the peer acknowledged the SETTINGS); of several
    /// announcements before the next block, the smallest is the one its first update must reach
    /// (RFC 7541 4.2: 100 then 2000 still asks for the eviction to 100)
    pub fn set_max_table(&mut self, n: usize) {
        if n < self.table.max {
            self.must_update = Some(self.must_update.map_or(n, |m| m.min(n)));
        }
        self.limit = n;
    }

    pub fn set_max_list(&mut self, n: usize) {
        self.max_list = n;
    }

    /// the dynamic table's size in use (the peer's last update)
    pub fn table_size(&self) -> usize {
        self.table.max
    }

    /// the bytes its entries take now (names, values and 32 each: never past table_size)
    pub fn table_used(&self) -> usize {
        self.table.size
    }

    /// the fields of one header block (the HEADERS frame's fragment and its CONTINUATIONs)
    pub fn decode(&mut self, block: &[u8]) -> Result<Vec<Field>, HpackError> {
        let mut r = In { b: block, at: 0 };
        let mut out = Vec::new();
        let (mut list, mut over, mut started) = (0usize, false, false);
        // the size went down since the last block: it must begin with an update, the first one
        // within the smallest size announced (RFC 7541 4.2) -- an empty block too
        if self.must_update.is_some() && block.is_empty() {
            return Err(HpackError::TableSize);
        }
        while r.at < block.len() {
            let b = block[r.at];
            if b & 0xe0 == 0x20 {
                // a dynamic table size update (6.3): only before the first field
                let n = r.int(5)?;
                if started || n > self.limit {
                    return Err(HpackError::TableSize);
                }
                if let Some(m) = self.must_update.take() {
                    if n > m {
                        return Err(HpackError::TableSize);
                    }
                }
                self.table.resize(n);
                continue;
            }
            if self.must_update.is_some() {
                return Err(HpackError::TableSize);
            }
            started = true;
            let field = if b & 0x80 != 0 {
                // indexed (6.1): its size from the table's entry first, a copy only for a list
                // still within max_list (a bomb of references costs no copying)
                let i = r.int(7)?;
                let (n, v) = self.table.get(i)?;
                list = list.saturating_add(n.len() + v.len() + 32);
                if list > self.max_list {
                    over = true;
                    out.clear();
                }
                if !over {
                    out.push(Field::new(n, v));
                }
                continue;
            } else {
                // a literal (6.2): with incremental indexing (01), never indexed (0001) or
                // without (0000)
                let (prefix, index, never) = if b & 0xc0 == 0x40 { (6, true, false) } else { (4, false, b & 0x10 != 0) };
                let i = r.int(prefix)?;
                // the list past max_list and nothing for the table: read on, copy nothing
                if over && !index {
                    if i == 0 {
                        r.skip_str()?;
                    } else {
                        self.table.get(i)?;
                    }
                    r.skip_str()?;
                    continue;
                }
                let name = if i == 0 { r.str()? } else { self.table.get(i)?.0.to_vec() };
                let value = r.str()?;
                if index {
                    self.table.insert(name.clone(), value.clone());
                }
                Field { name, value, never_index: never }
            };
            list = list.saturating_add(field.size());
            if list > self.max_list {
                // read on, so the table stays the peer's; the fields go
                over = true;
                out.clear();
            }
            if !over {
                out.push(field);
            }
        }
        if self.must_update.is_some() {
            return Err(HpackError::TableSize);
        }
        if over { Err(HpackError::ListSize) } else { Ok(out) }
    }
}

/// the sending side of HPACK: one per connection, every header block encoded in order
#[derive(Clone, Debug)]
pub struct Encoder {
    table: Table,
    /// updates owed at the start of the next block: the smallest size since the last block and
    /// the size to use
    owed: Option<(usize, usize)>,
}

impl Default for Encoder {
    fn default() -> Encoder {
        Encoder::new()
    }
}

impl Encoder {
    /// a table of DEFAULT_TABLE, what a peer allows until its SETTINGS say otherwise
    pub fn new() -> Encoder {
        Encoder { table: Table::new(DEFAULT_TABLE), owed: None }
    }

    /// the peer's SETTINGS_HEADER_TABLE_SIZE: this side uses at most DEFAULT_TABLE of it
    pub fn set_max_table(&mut self, n: usize) {
        let n = n.min(DEFAULT_TABLE);
        if self.owed.is_none() && n == self.table.max {
            return;
        }
        let low = self.owed.map_or(n.min(self.table.max), |(low, _)| low.min(n));
        self.owed = Some((low, n));
    }

    /// one header block for the fields, appended to out
    pub fn encode(&mut self, fields: &[Field], out: &mut Vec<u8>) {
        if let Some((low, n)) = self.owed.take() {
            // the smallest size first: the peer's table evicts down to it, so does this one
            if low < n {
                put_int(out, 0x20, 5, low);
                self.table.resize(low);
            }
            put_int(out, 0x20, 5, n);
            self.table.resize(n);
        }
        for f in fields {
            self.field(f, out);
        }
    }

    fn field(&mut self, f: &Field, out: &mut Vec<u8>) {
        let (mut full, mut name) = (None, None);
        for (i, (n, v)) in STATIC.iter().enumerate() {
            if n.as_bytes() == &f.name[..] {
                name.get_or_insert(i + 1);
                if v.as_bytes() == &f.value[..] {
                    full = Some(i + 1);
                    break;
                }
            }
        }
        if full.is_none() && !f.never_index {
            for (i, (n, v)) in self.table.entries.iter().enumerate() {
                if n == &f.name {
                    name.get_or_insert(i + 62);
                    if v == &f.value {
                        full = Some(i + 62);
                        break;
                    }
                }
            }
        }
        if let (Some(i), false) = (full, f.never_index) {
            put_int(out, 0x80, 7, i);
            return;
        }
        // kept in the table when it is not secret and takes at most a quarter of it
        let index = !f.never_index && f.size() <= self.table.max / 4;
        let (first, prefix) = if index { (0x40, 6) } else if f.never_index { (0x10, 4) } else { (0x00, 4) };
        put_int(out, first, prefix, name.unwrap_or(0));
        if name.is_none() {
            put_str(out, &f.name);
        }
        put_str(out, &f.value);
        if index {
            self.table.insert(f.name.clone(), f.value.clone());
        }
    }
}
