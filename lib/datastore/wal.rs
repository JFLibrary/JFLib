// wal -- the frames of the write-ahead log (wal.log; in a store of 0.2.2 also wal-<seq>.log)
//
//   frame   "BCW1" len:u32 seq:u64 payload BLAKE3(len ‖ seq ‖ payload)[..16]; the payload is a
//           JSON array of ["put", coll, id, value] / ["del", coll, id]; encrypted: "BCW2" and
//           the payload sealed (seal.rs)
//
// frames() reads a log file: a torn frame at the very end (a crash during a write) is Torn, a
// damaged frame with a whole valid frame behind it is Damaged, a frame of the other kind (sealed
// without a key, plain with one) is Key.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::seal::{Keys, WAL_SEALED};
use crate::{StoreError, StoreResult, ENCRYPTED, NOT_ENCRYPTED, OTHER_KEY};

pub(crate) const WAL_MAGIC: &[u8; 4] = b"BCW1";
const FRAME_HEAD: usize = 16; // magic, len, seq
const FRAME_TAIL: usize = 16;
/// one transaction's payload at most
pub(crate) const MAX_FRAME: usize = 64 << 20;

pub(crate) fn digest16(parts: &[&[u8]]) -> [u8; 16] {
    let mut h = crypto::Blake3::new();
    for p in parts {
        h.update(p);
    }
    let d = h.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&d[..16]);
    out
}

pub(crate) fn frame(magic: &[u8; 4], seq: u64, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(FRAME_HEAD + payload.len() + FRAME_TAIL);
    out.extend_from_slice(magic);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(payload);
    let d = digest16(&[&out[4..16], payload]);
    out.extend_from_slice(&d);
    out
}

/// the result of reading one log file
pub(crate) enum Scan {
    /// every frame valid
    Clean,
    /// valid up to this offset, then an incomplete or damaged last frame
    Torn(u64),
    /// valid up to this offset, damaged frame with more data behind it
    Damaged(u64, String),
    /// a frame of the other kind (sealed without a key, plain with one): never repaired
    Key(String),
}

/// the magic of a frame, plain or sealed
fn frame_magic(b: &[u8]) -> bool {
    b == WAL_MAGIC || b == WAL_SEALED
}

/// read the frames of a log file: the plain payloads of those with seq > after go to `out`, each
/// as soon as it is checked (`readable` says whether one can be applied; the conversion of 0.2.2
/// applies them at once instead of holding a copy of the log).  `last` is the seq before them: a frame after
/// `after` must follow it, the first one too when `strict` (else a store without a snapshot
/// starts anywhere) -- unless `first_free`: then the first one may start anywhere (the caller
/// looks at where), the ones after it must follow.  `checked`: a meta page or snapshot has
/// shown the store's kind (sealed with these keys, or in the clear) -- a frame of the other kind
/// is damage then (its magic is outside the digest), else Key
#[allow(clippy::too_many_arguments)]
pub(crate) fn frames(bytes: &[u8], after: u64, keys: Option<&Keys>, checked: bool, strict: bool, first_free: bool, last: &mut u64, out: &mut dyn FnMut(u64, Vec<u8>), readable: &dyn Fn(&[u8]) -> bool) -> Scan {
    let mut i = 0usize;
    let mut first = true;
    // (a frame read with these keys shows the store's kind for the frames after it)
    let mut checked = checked;
    while i < bytes.len() {
        let rest = &bytes[i..];
        if rest.len() < FRAME_HEAD + FRAME_TAIL || !frame_magic(&rest[..4]) {
            // an incomplete header, or garbage: torn when nothing valid can follow
            return if rest.len() < FRAME_HEAD + FRAME_TAIL || find_frame(rest).is_none() {
                Scan::Torn(i as u64)
            } else {
                Scan::Damaged(i as u64, format!("bad frame header at {}", i))
            };
        }
        let len = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
        let seq = u64::from_le_bytes([rest[8], rest[9], rest[10], rest[11], rest[12], rest[13], rest[14], rest[15]]);
        let total = FRAME_HEAD + len + FRAME_TAIL;
        if len > MAX_FRAME || rest.len() < total {
            return if len <= MAX_FRAME && find_frame(&rest[4..]).is_none() {
                Scan::Torn(i as u64)
            } else {
                Scan::Damaged(i as u64, format!("frame length {} at {}", len, i))
            };
        }
        let payload = &rest[FRAME_HEAD..FRAME_HEAD + len];
        let want = digest16(&[&rest[4..16], payload]);
        if !crypto::ct_eq(&want, &rest[FRAME_HEAD + len..total]) {
            // damaged: torn when no whole frame follows -- looked for from just after its magic,
            // since a damaged length may point past the start of the next one
            return if find_frame(&rest[4..]).is_none() {
                Scan::Torn(i as u64)
            } else {
                Scan::Damaged(i as u64, format!("checksum of frame {} at {}", seq, i))
            };
        }
        if seq > after {
            if seq != last.saturating_add(1) && !(first_free && first) && (strict || *last != 0) {
                return Scan::Damaged(i as u64, format!("sequence gap {} -> {}", last, seq));
            }
            first = false;
            let sealed = &rest[..4] == WAL_SEALED;
            let plain = match (keys, sealed) {
                (None, false) => payload.to_vec(),
                (Some(k), true) => match k.open_frame(seq, payload) {
                    Some(p) => p,
                    // its checksum holds: changed, not torn
                    None => return Scan::Damaged(i as u64, format!("frame {} does not authenticate", seq)),
                },
                (None, true) | (Some(_), false) if checked => return Scan::Damaged(i as u64, format!("frame {} is of the other kind than the store", seq)),
                (None, true) => return Scan::Key(String::from(ENCRYPTED)),
                (Some(_), false) => return Scan::Key(String::from(NOT_ENCRYPTED)),
            };
            if !readable(&plain) {
                return Scan::Damaged(i as u64, format!("unreadable frame {}", seq));
            }
            out(seq, plain);
            checked = true;
        }
        *last = (*last).max(seq);
        i += total;
    }
    Scan::Clean
}

/// the offset of a whole valid frame in the bytes (its magic, length and checksum): only that
/// makes a damaged frame one with more behind it.  A bare "BCW1" was enough, and the payload of
/// a torn last frame holding those bytes made the store refuse to open instead of cutting it
fn find_frame(b: &[u8]) -> Option<usize> {
    let mut from = 0;
    while let Some(k) = b[from..].windows(4).position(frame_magic) {
        let at = from + k;
        let rest = &b[at..];
        if rest.len() >= FRAME_HEAD + FRAME_TAIL {
            let len = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
            let total = FRAME_HEAD + len + FRAME_TAIL;
            if len <= MAX_FRAME && rest.len() >= total {
                let want = digest16(&[&rest[4..16], &rest[FRAME_HEAD..FRAME_HEAD + len]]);
                if crypto::ct_eq(&want, &rest[FRAME_HEAD + len..total]) {
                    return Some(at);
                }
            }
        }
        from = at + 1;
    }
    None
}

/// the seq of the log's first frame (None: no whole frame header at its start)
pub(crate) fn first_seq(bytes: &[u8]) -> Option<u64> {
    let h = bytes.get(..FRAME_HEAD)?;
    frame_magic(&h[..4]).then(|| u64::from_le_bytes([h[8], h[9], h[10], h[11], h[12], h[13], h[14], h[15]]))
}

/// whether the frames of a log can be read with `keys` at all, for an open that has no meta
/// page to check the key against -> why not (a frame of the other kind, or a sealed one that
/// does not authenticate: another key).  A log without a whole frame says nothing
pub(crate) fn key_check(bytes: &[u8], keys: Option<&Keys>) -> Option<String> {
    let rest = &bytes[find_frame(bytes)?..];
    let len = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
    let seq = u64::from_le_bytes([rest[8], rest[9], rest[10], rest[11], rest[12], rest[13], rest[14], rest[15]]);
    match (keys, &rest[..4] == WAL_SEALED) {
        (None, false) => None,
        (None, true) => Some(String::from(ENCRYPTED)),
        (Some(_), false) => Some(String::from(NOT_ENCRYPTED)),
        (Some(k), true) => match k.open_frame(seq, &rest[FRAME_HEAD..FRAME_HEAD + len]) {
            Some(_) => None,
            None => Some(String::from(OTHER_KEY)),
        },
    }
}

/// cut a log file at an offset (durably with `durable`)
pub(crate) fn cut(path: &str, at: u64, durable: bool) -> StoreResult<()> {
    let f = plat::File::open(path, plat::FO_RW).ok_or_else(|| StoreError::Io(format!("cannot open {}", path)))?;
    if !f.set_len(at) {
        return Err(StoreError::Io(format!("cannot truncate {}", path)));
    }
    // (synced only with Options::durable, as every other write)
    if durable && !f.sync() {
        return Err(StoreError::Io(format!("cannot sync {}", path)));
    }
    Ok(())
}
