// cas -- a content-addressed, deduplicating, encrypted chunk store (BackupCraft's repository
// format "bcrepo-1")
//
//   Repo::create(path, &CreateOptions) / Repo::open(path, Unlock::{Master, Passphrase,
//        Recovery})                       a repository in a folder (store::Folder)
//   Repo::create_in(store, ..) / open_in(store, ..)   in any Store (store.rs: objects by kind
//                                         and name, the way S3, SFTP or WebDAV keep them);
//                                         one holder at a time (Store::lock)
//   remote::S3Store::new(bucket, prefix)  a repository in an S3 bucket (netfs::s3), the
//                                         layout of a folder, lock objects (remote/lock.rs)
//   remote::DavStore::new(dav, prefix)    in a WebDAV folder (netfs::dav): files written to tmp/
//                                         and moved into place, the server's LOCK or lock objects
//   remote::SftpStore::new(sftp, root)    in an SFTP folder (netfs::sftp): written to tmp/,
//                                         fsync@openssh.com, posix-rename onto the name
//   repo.writer() -> Writer               put(kind, bytes) / put_stream(reader) -> chunk ids,
//                                         finish() (packs and indexes are durable);
//                                         finish_unsaved() -> (stats, Unsaved): the same, and
//                                         gc stays out until unsaved.save_snapshot(..) -- the
//                                         way of a backup where a gc can run beside it;
//                                         .codec(c, level): this writer's compression
//                                         (the repository's own is the default)
//   repo.read_chunk(id) / read_tree(id)   repo.save_snapshot / load_snapshot / snapshot_ids /
//                                         delete_snapshot (refused while immutable)
//   repo.check(read_data, progress)       snapshots, signatures, references, every blob
//   repo.gc(progress)                     mark & sweep, repack sparse packs
//   repo.add_passphrase / set_recovery / set_immutable_days / trust_signer
//
// Signers: snapshots are saved and loaded only with trusted keys -- CreateOptions::signer and
// the keys given to trust_signer (save_snapshot: UntrustedSigner, load_snapshot: Corrupt).
// The list sits in repo.json under the MAC of the repository key, so it keeps out other keys
// and mistakes, not someone who holds the repository key (who could call trust_signer).  A
// repo.json without a MAC (taken away) does not open (Corrupt).
//
// Objects: the config "repo" (repo.json), packs, their indexes, snapshots; a Folder keeps them
//          as repo.json  data/<xx>/<pack>.pack  index/<pack>.idx  snapshots/<id>.snap  LOCK
// Keys:    one random repository key, wrapped in repo.json for the server's master key, for
//          passphrases (Argon2id) and for the recovery kit (sealed box); per purpose keys are
//          derived from it with BLAKE3 derive_key (chunk ids, data, index, snapshots, gear).
// Chunks:  id = BLAKE3-keyed(id key, plain) -> identical data is stored once, the ids reveal
//          nothing without the key.  Commit order of a backup: packs -> indexes -> snapshot,
//          each put atomic and durable (Store's rule; Folder: synced, renamed, the folder
//          synced); a crash leaves at most unreferenced packs, which gc removes.  A listing
//          that fails stops gc (it is no empty repository).  Until its snapshot is there a
//          backup's chunks are such packs too: gc waits for open writers and for an Unsaved,
//          and a snapshot saved the plain way after a gc took chunks of it is refused
//          (save_snapshot).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod chunker;
pub mod pack;
pub mod remote;
pub mod snapshot;
pub mod store;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::boxed::Box;
use alloc::vec::Vec;

use formats::json::{self, Limits, Value};
use compress::Codec;
use crypto::{aead, argon2, b64, ed25519};
use plat::sync::{Mutex, RwLock};

use crate::chunker::Chunker;
use crate::pack::{Loc, PackBuf, PackId};
pub use crate::snapshot::{Node, NodeKind, SnapStats, Snapshot, Tree};
use crate::store::{Kind, StoreLock};
pub use crate::store::{Folder, Store};

pub const FORMAT: &str = "bcrepo-1";
pub type ChunkId = [u8; 32];
pub const KIND_DATA: u8 = 0;
pub const KIND_TREE: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CasError {
    Io(String),
    /// damaged or forged data
    Corrupt(String),
    /// none of the unlock methods fits
    Locked,
    /// another process uses the repository
    InUse,
    NotARepository,
    NotEmpty,
    /// a snapshot that may not be deleted yet
    Immutable(i64),
    NotFound(String),
    Cancelled,
    TooLarge,
    /// save_snapshot with a key the repository does not trust (CreateOptions::signer and the
    /// keys of trust_signer are trusted)
    UntrustedSigner,
}

impl core::fmt::Display for CasError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            CasError::Io(s) => write!(f, "Ein-/Ausgabefehler: {}", s),
            CasError::Corrupt(s) => write!(f, "beschädigte Daten: {}", s),
            CasError::Locked => f.write_str("der Schlüssel passt nicht"),
            CasError::InUse => f.write_str("das Repository wird von einem anderen Prozess verwendet"),
            CasError::NotARepository => f.write_str("kein BackupCraft-Repository"),
            CasError::NotEmpty => f.write_str("der Ordner ist nicht leer"),
            CasError::Immutable(t) => write!(f, "unveränderlich bis {}", t),
            CasError::NotFound(s) => write!(f, "nicht gefunden: {}", s),
            CasError::Cancelled => f.write_str("abgebrochen"),
            CasError::TooLarge => f.write_str("zu groß"),
            CasError::UntrustedSigner => f.write_str("der Signaturschlüssel ist für dieses Repository nicht freigegeben"),
        }
    }
}

pub type CasResult<T> = Result<T, CasError>;

pub(crate) fn big_limits() -> Limits {
    Limits { bytes: 256 << 20, depth: 40, values: 20_000_000, string_bytes: 16 << 20, members: 5_000_000 }
}

pub fn hex_id(id: &ChunkId) -> String {
    crypto::hex(id)
}

pub fn parse_id(s: &str) -> Option<ChunkId> {
    let b = crypto::unhex(s)?;
    (b.len() == 32).then(|| {
        let mut id = [0u8; 32];
        id.copy_from_slice(&b);
        id
    })
}

/// the name of the config object
const CONFIG: &str = "repo";

/// the per-purpose keys of a repository
pub struct Keys {
    pub id: [u8; 32],
    pub data: [u8; 32],
    pub index: [u8; 32],
    pub snapshot: [u8; 32],
    pub gear: [u8; 32],
    /// authenticates repo.json
    cfg: [u8; 32],
}

impl Drop for Keys {
    fn drop(&mut self) {
        for k in [&mut self.id, &mut self.data, &mut self.index, &mut self.snapshot, &mut self.gear, &mut self.cfg] {
            crypto::zeroize(k);
        }
    }
}

impl Keys {
    fn derive(repo_key: &[u8; 32]) -> Keys {
        let d = |c: &str| crypto::blake3::derive_key(c, repo_key);
        Keys {
            id: d("BackupCraft bcrepo-1 chunk id"),
            data: d("BackupCraft bcrepo-1 data"),
            index: d("BackupCraft bcrepo-1 index"),
            snapshot: d("BackupCraft bcrepo-1 snapshot"),
            gear: d("BackupCraft bcrepo-1 gear"),
            cfg: d("BackupCraft bcrepo-1 config"),
        }
    }

    pub fn chunk_id(&self, data: &[u8]) -> ChunkId {
        crypto::blake3::keyed_hash(&self.id, data)
    }
}

/// how to open a repository
#[non_exhaustive]
pub enum Unlock<'a> {
    /// the server's repository wrap key
    Master(&'a [u8; 32]),
    Passphrase(&'a str),
    /// the recovery kit's X25519 secret
    Recovery(&'a [u8; 32]),
}

pub struct CreateOptions {
    pub id: String,
    /// average chunk size (a power of two; 1 MiB)
    pub chunk_avg: usize,
    pub compression: Codec,
    /// the server's wrap key
    pub master: [u8; 32],
    pub recovery: Option<[u8; 32]>,
    /// the public key whose snapshots this repository trusts (the only one that may save
    /// snapshots until trust_signer adds another)
    pub signer: [u8; 32],
    pub immutable_days: u32,
}

/// bounds for values read from repo.json
const MAX_ARGON_KIB: u64 = 1 << 20;
const MAX_ARGON_T: u64 = 10;
const MAX_ARGON_P: u64 = 16;
const MIN_CHUNK_AVG: usize = 4 << 10;
const MAX_CHUNK_AVG: usize = 64 << 20;

const AAD_MASTER: &[u8] = b"bcrepo-1 master";
const AAD_PASS: &[u8] = b"bcrepo-1 passphrase";
const AAD_RECOVERY: &[u8] = b"bcrepo-1 recovery";

fn wrap(kek: &[u8; 32], aad: &[u8], repo_key: &[u8; 32]) -> (String, String) {
    let nonce: [u8; 24] = plat::random_bytes();
    (b64::encode_url(&nonce), b64::encode_url(&aead::x_seal(kek, &nonce, aad, repo_key)))
}

fn unwrap(kek: &[u8; 32], aad: &[u8], nonce: &str, wrapped: &str) -> Option<[u8; 32]> {
    let n = b64::decode_url(nonce)?;
    let w = b64::decode_url(wrapped)?;
    if n.len() != 24 {
        return None;
    }
    let mut nn = [0u8; 24];
    nn.copy_from_slice(&n);
    let k = aead::x_open(kek, &nn, aad, &w)?;
    let mut k = k;
    let out = (k.len() == 32).then(|| {
        let mut out = [0u8; 32];
        out.copy_from_slice(&k);
        out
    });
    crypto::zeroize(&mut k);
    out
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// statistics of a writer
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WriteStats {
    pub chunks: u64,
    pub raw: u64,
    pub new_chunks: u64,
    pub new_raw: u64,
    /// bytes added to pack files
    pub new_stored: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckReport {
    pub snapshots: u64,
    pub bad_snapshots: Vec<String>,
    pub chunks_referenced: u64,
    pub missing: u64,
    pub damaged: u64,
    pub packs: u64,
    /// packs without an index (left by an interrupted write)
    pub orphan_packs: u64,
    pub bytes_read: u64,
}

impl CheckReport {
    pub fn ok(&self) -> bool {
        self.bad_snapshots.is_empty() && self.missing == 0 && self.damaged == 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GcReport {
    pub packs_deleted: u64,
    pub packs_repacked: u64,
    pub bytes_freed: u64,
    pub chunks_removed: u64,
}

/// progress: (done, total) -> false to cancel
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

pub struct Repo {
    store: Box<dyn Store>,
    location: String,
    cfg: Mutex<Cfg>,
    keys: Keys,
    chunker: Chunker,
    codec: Codec,
    index: Mutex<BTreeMap<ChunkId, Loc>>,
    /// writers (and what finish_unsaved leaves of them) share, gc is exclusive
    gc_lock: RwLock<()>,
    /// a gc of this process has removed chunks: save_snapshot looks its chunks up
    swept: Mutex<bool>,
    _lock: StoreLock,
}

/// repo.json as this process knows it, and whether a write of it reported an error (what is
/// stored is then not known: it may have gone through), under one lock: a decision that rests
/// on it (a snapshot's retention) reads it again first and holds the lock until it is carried
/// out, so a change of repo.json comes before it, and counts, or waits for it
struct Cfg {
    v: Value,
    unsure: bool,
}

impl Repo {
    /// create a repository in an empty (or new) folder
    pub fn create(path: &str, o: &CreateOptions) -> CasResult<Repo> {
        Repo::create_in(Folder::new(path), o)
    }

    /// create a repository in a store that holds nothing yet (NotEmpty)
    pub fn create_in(store: impl Store + 'static, o: &CreateOptions) -> CasResult<Repo> {
        let store: Box<dyn Store> = Box::new(store);
        store.init()?;
        let lock = store.lock()?;
        // (init looked before the lock: another create may have finished in between -- its
        // repo.json is never replaced by a new key's)
        if store.get(Kind::Config, CONFIG)?.is_some() {
            return Err(CasError::NotEmpty);
        }
        let repo_key: [u8; 32] = plat::random_bytes();
        let (n, w) = wrap(&o.master, AAD_MASTER, &repo_key);
        let mut keys = alloc::vec![Value::object([("kind", Value::string("master")), ("nonce", Value::string(n)), ("wrapped", Value::string(w))])];
        if let Some(pk) = &o.recovery {
            if let Some(sealed) = crypto::sealbox::seal(pk, &plat::random_bytes::<56>(), AAD_RECOVERY, &repo_key) {
                keys.push(Value::object([("kind", Value::string("recovery")), ("sealed", Value::string(b64::encode_url(&sealed)))]));
            }
        }
        let cfg = Value::object([
            ("format", Value::string(FORMAT)),
            ("id", Value::string(o.id.as_str())),
            ("created", Value::i64(plat::unix_time_ns() / 1_000_000_000)),
            ("chunk_avg", Value::u64(o.chunk_avg as u64)),
            ("compression", Value::string(o.compression.name())),
            ("immutable_days", Value::u64(o.immutable_days as u64)),
            ("signers", Value::Array(alloc::vec![Value::string(crypto::hex(&o.signer))])),
            ("keys", Value::Array(keys)),
        ]);
        let mut rk = repo_key;
        let mut cfg = cfg;
        let r = write_cfg(&*store, &mut cfg, &Keys::derive(&rk)).and_then(|_| Repo::open_with_key(store, lock, &rk, cfg));
        crypto::zeroize(&mut rk);
        r
    }

    /// open the repository in a folder
    pub fn open(path: &str, unlock: Unlock) -> CasResult<Repo> {
        Repo::open_in(Folder::new(path), unlock)
    }

    /// open the repository in a store
    pub fn open_in(store: impl Store + 'static, unlock: Unlock) -> CasResult<Repo> {
        let store: Box<dyn Store> = Box::new(store);
        read_cfg(&*store)?; // (no lock taken where no repository is)
        let lock = store.lock()?;
        // read again under the lock: the holder before may have changed it
        let cfg = read_cfg(&*store)?;
        let entries = cfg.get("keys").and_then(|k| k.as_array()).unwrap_or(&[]);
        let mut key = None;
        for e in entries {
            key = match (&unlock, str_of(e, "kind")) {
                (Unlock::Master(k), "master") => unwrap(k, AAD_MASTER, str_of(e, "nonce"), str_of(e, "wrapped")),
                (Unlock::Passphrase(p), "passphrase") => {
                    let salt = b64::decode_url(str_of(e, "salt")).unwrap_or_default();
                    // repo.json is not authenticated yet: bound what it can make us compute
                    let param = |k: &str, default: u64, max: u64| match e.get(k) {
                        None => Some(default as u32),
                        Some(x) => x.as_u64().filter(|&v| v <= max).map(|v| v as u32),
                    };
                    let (Some(m_kib), Some(t), Some(p_par)) = (param("m", 65536, MAX_ARGON_KIB), param("t", 3, MAX_ARGON_T), param("p", 1, MAX_ARGON_P)) else { continue };
                    let params = argon2::Params { m_kib, t, p: p_par, out_len: 32 };
                    let mut kek = [0u8; 32];
                    let r = if argon2::argon2id(p.as_bytes(), &salt, &params, &mut kek) { unwrap(&kek, AAD_PASS, str_of(e, "nonce"), str_of(e, "wrapped")) } else { None };
                    crypto::zeroize(&mut kek);
                    r
                }
                (Unlock::Recovery(sk), "recovery") => b64::decode_url(str_of(e, "sealed")).and_then(|s| crypto::sealbox::open(sk, AAD_RECOVERY, &s)).and_then(|k| {
                    (k.len() == 32).then(|| {
                        let mut out = [0u8; 32];
                        out.copy_from_slice(&k);
                        out
                    })
                }),
                _ => None,
            };
            if key.is_some() {
                break;
            }
        }
        let Some(mut k) = key else { return Err(CasError::Locked) };
        let r = Repo::open_with_key(store, lock, &k, cfg);
        crypto::zeroize(&mut k);
        r
    }

    fn open_with_key(store: Box<dyn Store>, lock: StoreLock, repo_key: &[u8; 32], cfg: Value) -> CasResult<Repo> {
        let keys = Keys::derive(repo_key);
        // every published version writes the MAC; one taken away is not sealed again (whoever
        // could write repo.json could otherwise change signers, retention and keys and have them
        // sealed as genuine on the next open)
        match cfg.get("mac").and_then(|m| m.as_str()) {
            Some(m) if crypto::ct_eq(m.as_bytes(), cfg_mac(&keys, &cfg)?.as_bytes()) => {}
            Some(_) => return Err(CasError::Corrupt(String::from("repo.json does not authenticate"))),
            None => return Err(CasError::Corrupt(String::from("repo.json is not authenticated (no mac)"))),
        }
        let avg = cfg.get("chunk_avg").and_then(|x| x.as_u64()).unwrap_or(1 << 20).clamp(MIN_CHUNK_AVG as u64, MAX_CHUNK_AVG as u64) as usize;
        let codec = Codec::from_name(str_of(&cfg, "compression")).unwrap_or(Codec::Lz4);
        let chunker = Chunker::new(&keys.gear, avg);
        let location = store.location();
        let repo = Repo { store, location, cfg: Mutex::new(Cfg { v: cfg, unsure: false }), keys, chunker, codec, index: Mutex::new(BTreeMap::new()), gc_lock: RwLock::new(()), swept: Mutex::new(false), _lock: lock };
        repo.load_index()?;
        Ok(repo)
    }

    fn load_index(&self) -> CasResult<()> {
        let mut map = BTreeMap::new();
        // (an index whose pack is gone -- a gc's delete of the index undone by a crash of a
        // server that cannot sync its folders, SFTP or WebDAV -- names chunks that are not
        // there: not loaded, so it serves neither reads nor deduplication; gc and repair_index
        // remove it)
        let packs: BTreeSet<PackId> = self.pack_files()?.into_iter().map(|(p, _)| p).collect();
        for (name, _) in self.store.list(Kind::Index)? {
            let Some(pid) = pack::parse_pack(&name) else { continue };
            if !packs.contains(&pid) {
                continue;
            }
            // (gone since the listing: nothing to load)
            let Some(b) = self.store.get(Kind::Index, &name)? else { continue };
            for (id, loc) in pack::open_index(&self.keys, &pid, &b)? {
                map.entry(id).or_insert(loc);
            }
        }
        *self.index.lock() = map;
        Ok(())
    }

    /// where the repository is: its folder (Repo::open), else the store's location
    pub fn path(&self) -> &str {
        &self.location
    }

    /// the store the repository lives in
    pub fn store(&self) -> &dyn Store {
        &*self.store
    }

    pub fn id(&self) -> String {
        String::from(str_of(&self.cfg.lock().v, "id"))
    }

    pub fn immutable_days(&self) -> u32 {
        self.cfg.lock().v.get("immutable_days").and_then(|x| x.as_u64()).unwrap_or(0) as u32
    }

    pub fn chunker(&self) -> &Chunker {
        &self.chunker
    }

    pub fn keys(&self) -> &Keys {
        &self.keys
    }

    /// chunks in the index
    pub fn chunk_count(&self) -> usize {
        self.index.lock().len()
    }

    pub fn has_chunk(&self, id: &ChunkId) -> bool {
        self.index.lock().contains_key(id)
    }

    /// bytes of all pack files (0 when the store cannot list them)
    pub fn stored_bytes(&self) -> u64 {
        self.pack_files().map_or(0, |l| l.iter().fold(0u64, |s, (_, n)| s.saturating_add(*n)))
    }

    // A change of repo.json, made to what is stored: a write that reported an error may still
    // have gone through (a store on a server, its answer lost), so the state in memory is no base
    // to build on -- the stored one is read (its MAC checked) and changed.
    fn update_cfg(&self, f: impl FnOnce(&mut Value)) -> CasResult<()> {
        let mut cfg = self.cfg.lock();
        let stored = self.stored_cfg()?;
        cfg.v = stored.clone();
        let mut v = stored;
        f(&mut v);
        if let Err(e) = write_cfg(&*self.store, &mut v, &self.keys) {
            cfg.unsure = true;
            return Err(e);
        }
        cfg.v = v;
        cfg.unsure = false;
        Ok(())
    }

    // repo.json as stored, its MAC checked
    fn stored_cfg(&self) -> CasResult<Value> {
        let stored = read_cfg(&*self.store)?;
        let genuine = stored.get("mac").and_then(|m| m.as_str()).is_some_and(|m| cfg_mac(&self.keys, &stored).is_ok_and(|want| crypto::ct_eq(m.as_bytes(), want.as_bytes())));
        if !genuine {
            return Err(CasError::Corrupt(String::from("repo.json (its MAC)")));
        }
        Ok(stored)
    }

    /// let a passphrase open the repository (Argon2id, 64 MiB)
    pub fn add_passphrase(&self, pass: &str, label: &str, repo_key_from: Unlock) -> CasResult<()> {
        let rk = self.repo_key(repo_key_from)?;
        let salt: [u8; 16] = plat::random_bytes();
        let p = argon2::Params::KEY;
        let mut kek = [0u8; 32];
        if !argon2::argon2id(pass.as_bytes(), &salt, &p, &mut kek) {
            return Err(CasError::Locked);
        }
        let (n, w) = wrap(&kek, AAD_PASS, &rk);
        crypto::zeroize(&mut kek);
        self.update_cfg(|v| {
            let mut keys: Vec<Value> = v.get("keys").and_then(|k| k.as_array()).map(Vec::from).unwrap_or_default();
            keys.retain(|e| !(str_of(e, "kind") == "passphrase" && str_of(e, "label") == label));
            keys.push(Value::object([
                ("kind", Value::string("passphrase")),
                ("label", Value::string(label)),
                ("salt", Value::string(b64::encode_url(&salt))),
                ("m", Value::u64(p.m_kib as u64)),
                ("t", Value::u64(p.t as u64)),
                ("p", Value::u64(p.p as u64)),
                ("nonce", Value::string(n)),
                ("wrapped", Value::string(w)),
            ]));
            v.insert("keys", Value::Array(keys));
        })
    }

    /// whether a passphrase with this label opens the repository
    pub fn has_passphrase(&self, label: &str) -> bool {
        self.cfg.lock().v.get("keys").and_then(|k| k.as_array()).is_some_and(|a| a.iter().any(|e| str_of(e, "kind") == "passphrase" && str_of(e, "label") == label))
    }

    /// seal the repository key for a (new) recovery kit
    pub fn set_recovery(&self, pk: &[u8; 32], repo_key_from: Unlock) -> CasResult<()> {
        let rk = self.repo_key(repo_key_from)?;
        let sealed = crypto::sealbox::seal(pk, &plat::random_bytes::<56>(), AAD_RECOVERY, &rk).ok_or(CasError::Locked)?;
        self.update_cfg(|v| {
            let mut keys: Vec<Value> = v.get("keys").and_then(|k| k.as_array()).map(Vec::from).unwrap_or_default();
            keys.retain(|e| str_of(e, "kind") != "recovery");
            keys.push(Value::object([("kind", Value::string("recovery")), ("sealed", Value::string(b64::encode_url(&sealed)))]));
            v.insert("keys", Value::Array(keys));
        })
    }

    /// the repository key (to wrap it once more)
    fn repo_key(&self, from: Unlock) -> CasResult<[u8; 32]> {
        let cfg = self.cfg.lock().v.clone();
        for e in cfg.get("keys").and_then(|k| k.as_array()).unwrap_or(&[]) {
            if let (Unlock::Master(k), "master") = (&from, str_of(e, "kind")) {
                if let Some(rk) = unwrap(k, AAD_MASTER, str_of(e, "nonce"), str_of(e, "wrapped")) {
                    return Ok(rk);
                }
            }
        }
        Err(CasError::Locked)
    }

    /// raise the immutability (never lowers it)
    pub fn set_immutable_days(&self, days: u32) -> CasResult<()> {
        // the current value under the same lock as the write: a raise that came in between
        // is never lowered again
        self.update_cfg(|v| {
            let cur = v.get("immutable_days").and_then(|x| x.as_u64()).unwrap_or(0);
            v.insert("immutable_days", Value::u64((days as u64).max(cur)));
        })
    }

    /// trust snapshots signed by another key too (a restored server with a new key): only
    /// trusted keys may save snapshots, and load_snapshot refuses the others.  The list is
    /// protected by the repository key: whoever opens the repository can call this, so the
    /// check keeps out other keys and mistakes, not a holder of the repository key.
    pub fn trust_signer(&self, pk: &[u8; 32]) -> CasResult<()> {
        let h = crypto::hex(pk);
        self.update_cfg(|v| {
            let mut s: Vec<Value> = v.get("signers").and_then(|k| k.as_array()).map(Vec::from).unwrap_or_default();
            if !s.iter().any(|x| x.as_str() == Some(&h)) {
                s.push(Value::string(h.as_str()));
            }
            v.insert("signers", Value::Array(s));
        })
    }

    fn trusted(&self, pk: &[u8; 32]) -> bool {
        let h = crypto::hex(pk);
        self.cfg.lock().v.get("signers").and_then(|k| k.as_array()).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(&h)))
    }

    // ------------------------------------------------------------------ writing

    /// a writer for new chunks (backups run several at once; gc waits for them)
    pub fn writer(&self) -> Writer<'_> {
        Writer { repo: self, _g: self.gc_lock.read(), pack: PackBuf::new(), pending: BTreeMap::new(), stats: WriteStats::default(), codec: self.codec, level: compress::zstd::LEVEL_DEFAULT }
    }

    /// write a full pack and its index durably
    fn store_pack(&self, buf: &mut PackBuf) -> CasResult<u64> {
        let bytes = buf.finish(&self.keys);
        let name = pack::pack_hex(&buf.id);
        self.store.put(Kind::Pack, &name, &bytes)?;
        self.store.put(Kind::Index, &name, &pack::seal_index(&self.keys, &buf.id, &buf.entries))?;
        let mut idx = self.index.lock();
        for (id, loc) in &buf.entries {
            idx.entry(*id).or_insert(*loc);
        }
        Ok(bytes.len() as u64)
    }

    // ------------------------------------------------------------------ reading

    fn read_blob(&self, loc: &Loc) -> CasResult<Vec<u8>> {
        let name = pack::pack_hex(&loc.pack);
        let buf = match self.store.get_range(Kind::Pack, &name, loc.off as u64, loc.len as usize) {
            Err(CasError::NotFound(_)) => return Err(CasError::Corrupt(format!("pack {} missing", name))),
            r => r?,
        };
        if buf.len() != loc.len as usize {
            return Err(CasError::Corrupt(format!("pack {} truncated", name)));
        }
        Ok(buf)
    }

    /// the plain content of a chunk
    pub fn read_chunk(&self, id: &ChunkId) -> CasResult<Vec<u8>> {
        let loc = self.index.lock().get(id).copied().ok_or_else(|| CasError::NotFound(format!("chunk {}", crypto::hex(&id[..8]))))?;
        let blob = self.read_blob(&loc)?;
        pack::open_blob(&self.keys, id, &blob, loc.raw as usize)
    }

    pub fn read_tree(&self, id: &ChunkId) -> CasResult<Tree> {
        Tree::decode(&self.read_chunk(id)?).ok_or_else(|| CasError::Corrupt(format!("tree {}", crypto::hex(&id[..8]))))
    }

    // ------------------------------------------------------------------ snapshots

    /// store a snapshot (after its writer finished); signed by `signer`, a key the repository
    /// trusts (CreateOptions::signer or one given to trust_signer), else UntrustedSigner.
    ///
    /// Between the writer's finish and this call the new chunks belong to no snapshot, and a
    /// gc of another thread -- one that waited for the writer runs at that very moment --
    /// removes them.  Where a gc can run beside the backup, finish the writer with
    /// `finish_unsaved` and save through the `Unsaved` it returns: gc waits for it.  This call
    /// cannot keep a gc out afterwards; it refuses the snapshot instead (NotFound) when chunks
    /// of it are gone -- looked up once a gc of this process has removed anything.  It waits
    /// for a running gc: not to be called while the same thread holds a Writer or an Unsaved.
    pub fn save_snapshot(&self, snap: &Snapshot, signer: &ed25519::Keypair) -> CasResult<()> {
        let _g = self.gc_lock.read();
        if *self.swept.lock() {
            let mut refs = BTreeSet::new();
            self.referenced(snap, &mut refs)?;
            let idx = self.index.lock();
            if let Some(c) = refs.iter().find(|c| !idx.contains_key(*c)) {
                return Err(CasError::NotFound(format!("chunk {} of snapshot {} (removed by a gc before the snapshot was saved)", crypto::hex(&c[..8]), snap.id)));
            }
        }
        self.write_snapshot(snap, signer)
    }

    // (the caller keeps gc out: gc_lock shared, or the Unsaved of the snapshot's writer)
    fn write_snapshot(&self, snap: &Snapshot, signer: &ed25519::Keypair) -> CasResult<()> {
        // never trusted by itself: the key must be in the list before (load_snapshot's check
        // would else hold for every key that went through here)
        if !self.trusted(&signer.public) {
            return Err(CasError::UntrustedSigner);
        }
        if bad_snap_id(&snap.id) {
            return Err(CasError::NotFound(snap.id.clone()));
        }
        let b = snapshot::seal(&self.keys.snapshot, signer, snap)?;
        self.store.put(Kind::Snapshot, &snap.id, &b)
    }

    /// the ids of the snapshots, sorted (none when the store cannot list them)
    pub fn snapshot_ids(&self) -> Vec<String> {
        self.snapshot_list().unwrap_or_default()
    }

    // (gc and check: an error, not an empty list -- gc would take every chunk)
    fn snapshot_list(&self) -> CasResult<Vec<String>> {
        // a name save_snapshot cannot have written is no snapshot
        let mut v: Vec<String> = self.store.list(Kind::Snapshot)?.into_iter().map(|(n, _)| n).filter(|n| !bad_snap_id(n)).collect();
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// a snapshot, checked (signature by a trusted key, authentic encryption)
    pub fn load_snapshot(&self, id: &str) -> CasResult<Snapshot> {
        if bad_snap_id(id) {
            return Err(CasError::NotFound(String::from(id)));
        }
        let b = self.store.get(Kind::Snapshot, id)?.ok_or_else(|| CasError::NotFound(String::from(id)))?;
        let (snap, signer) = snapshot::open(&self.keys.snapshot, id, &b)?;
        if !self.trusted(&signer) {
            return Err(CasError::Corrupt(format!("snapshot {} signed by an unknown key", id)));
        }
        Ok(snap)
    }

    /// delete a snapshot (its chunks go with the next gc) -- refused while it is immutable
    pub fn delete_snapshot(&self, id: &str, now: i64) -> CasResult<()> {
        let s = self.load_snapshot(id)?;
        // the retention and the deletion under the lock of repo.json (Cfg): a change of it comes
        // before and counts, or waits until the snapshot is deleted.  After a write of repo.json
        // that reported an error, what is stored is read again (an error then: no deletion).
        let mut cfg = self.cfg.lock();
        if cfg.unsure {
            cfg.v = self.stored_cfg()?;
            cfg.unsure = false;
        }
        let days = cfg.v.get("immutable_days").and_then(|x| x.as_u64()).unwrap_or(0) as i64;
        let until = s.immutable_until.max(if days > 0 { s.created + days * 86_400 } else { 0 });
        if until > now {
            return Err(CasError::Immutable(until));
        }
        self.store.delete(Kind::Snapshot, id)
    }

    /// every chunk a snapshot references (trees and data)
    pub fn referenced(&self, snap: &Snapshot, out: &mut BTreeSet<ChunkId>) -> CasResult<()> {
        let mut stack: Vec<ChunkId> = Vec::new();
        for r in &snap.roots {
            out.extend(r.chunks.iter().copied());
            if let Some(t) = r.tree {
                if out.insert(t) {
                    stack.push(t);
                }
            }
        }
        while let Some(t) = stack.pop() {
            let tree = self.read_tree(&t)?;
            for n in &tree.nodes {
                out.extend(n.chunks.iter().copied());
                if let Some(sub) = n.tree {
                    if out.insert(sub) {
                        stack.push(sub);
                    }
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------ maintenance

    /// the packs of the store and their sizes (the names that are pack ids, each once)
    fn pack_files(&self) -> CasResult<Vec<(PackId, u64)>> {
        let mut m = BTreeMap::new();
        for (name, size) in self.store.list(Kind::Pack)? {
            if let Some(p) = pack::parse_pack(&name) {
                m.insert(p, size);
            }
        }
        Ok(m.into_iter().collect())
    }

    /// check the repository: every snapshot opens and verifies, every referenced chunk is
    /// indexed; with `read_data` every blob is read, decrypted and compared with its id
    pub fn check(&self, read_data: bool, progress: Progress) -> CasResult<CheckReport> {
        let _g = self.gc_lock.read();
        let mut rep = CheckReport::default();
        let mut referenced = BTreeSet::new();
        let ids = self.snapshot_list()?;
        rep.snapshots = ids.len() as u64;
        for id in &ids {
            match self.load_snapshot(id).and_then(|s| self.referenced(&s, &mut referenced)) {
                Ok(()) => {}
                Err(e) => rep.bad_snapshots.push(format!("{}: {}", id, e)),
            }
        }
        rep.chunks_referenced = referenced.len() as u64;
        let idx = self.index.lock().clone();
        rep.missing = referenced.iter().filter(|c| !idx.contains_key(*c)).count() as u64;
        let packs = self.pack_files()?;
        rep.packs = packs.len() as u64;
        let indexed: BTreeSet<PackId> = idx.values().map(|l| l.pack).collect();
        rep.orphan_packs = packs.iter().filter(|(p, _)| !indexed.contains(p)).count() as u64;
        if read_data {
            let total = idx.len() as u64;
            for (k, (id, loc)) in idx.iter().enumerate() {
                if !progress(k as u64, total) {
                    return Err(CasError::Cancelled);
                }
                rep.bytes_read += loc.len as u64;
                if self.read_blob(loc).and_then(|b| pack::open_blob(&self.keys, id, &b, loc.raw as usize)).is_err() {
                    rep.damaged += 1;
                }
            }
        }
        Ok(rep)
    }

    /// remove what no snapshot references: empty packs are deleted, sparse packs (less than
    /// 60 % in use) are rewritten with their live blobs.  Waits for open writers and for what
    /// finish_unsaved left of them.  Lost index files are rebuilt from the packs' trailers
    /// first (repair_index).  Refused (Corrupt), nothing removed, while a snapshot does not
    /// open, or while a chunk it references is not in the index and a pack without an index
    /// (and without a readable trailer) is left: the chunk may be in that pack
    pub fn gc(&self, progress: Progress) -> CasResult<GcReport> {
        let _g = self.gc_lock.write();
        // a pack whose index file is lost holds chunks the index does not know: swept as it is
        // it would go as one nobody uses, with the chunks of its snapshots
        let (_, unindexed) = self.repair_missing()?;
        let mut live = BTreeSet::new();
        // a listing that failed stops gc, as a snapshot that does not open: their chunks
        // must not be lost
        for id in self.snapshot_list()? {
            let s = self.load_snapshot(&id)?;
            self.referenced(&s, &mut live)?;
        }
        if unindexed > 0 {
            let idx = self.index.lock();
            let missing = live.iter().filter(|c| !idx.contains_key(*c)).count();
            if missing > 0 {
                return Err(CasError::Corrupt(format!("{} referenced chunks are not in the index, {} packs have no index and no readable trailer", missing, unindexed)));
            }
        }
        let mut rep = GcReport::default();
        let packs = self.pack_files()?;
        let total = packs.len() as u64;
        let mut by_pack: BTreeMap<PackId, Vec<(ChunkId, Loc)>> = BTreeMap::new();
        for (id, loc) in self.index.lock().iter() {
            by_pack.entry(loc.pack).or_default().push((*id, *loc));
        }
        let mut out = PackBuf::new();
        let mut moved: Vec<(ChunkId, Loc)> = Vec::new();
        let mut to_delete: Vec<(PackId, u64)> = Vec::new();
        for (k, &(pid, size)) in packs.iter().enumerate() {
            if !progress(k as u64, total) {
                return Err(CasError::Cancelled);
            }
            // the entries of this pack that are the index's copy and still referenced
            let entries: Vec<(ChunkId, Loc)> = by_pack.remove(&pid).unwrap_or_default();
            let used: Vec<&(ChunkId, Loc)> = entries.iter().filter(|(i, _)| live.contains(i)).collect();
            let used_bytes: u64 = used.iter().map(|(_, l)| l.len as u64).sum();
            if used.is_empty() {
                to_delete.push((pid, size));
                rep.chunks_removed += entries.len() as u64;
                continue;
            }
            // (the size is the store's word: a wrong one only changes whether it is rewritten)
            if used_bytes.saturating_mul(10) >= size.saturating_mul(6) {
                continue; // dense enough
            }
            for (id, loc) in &used {
                let blob = self.read_blob(loc)?;
                if !out.fits(blob.len(), loc.raw as usize) {
                    return Err(CasError::TooLarge);
                }
                let nl = out.push(*id, loc.kind, loc.raw as usize, &blob);
                moved.push((*id, nl));
                if out.data.len() >= pack::PACK_TARGET {
                    self.store_repacked(&mut out)?;
                    out = PackBuf::new();
                }
            }
            rep.chunks_removed += (entries.len() - used.len()) as u64;
            to_delete.push((pid, size));
            rep.packs_repacked += 1;
        }
        if !out.is_empty() {
            self.store_repacked(&mut out)?;
        }
        if !to_delete.is_empty() {
            *self.swept.lock() = true; // (save_snapshot: chunks may be gone from here on)
        }
        // the moved chunks now live in the new packs
        {
            let mut idx = self.index.lock();
            for (id, loc) in &moved {
                idx.insert(*id, *loc);
            }
            let dead: BTreeSet<PackId> = to_delete.iter().map(|(p, _)| *p).collect();
            idx.retain(|_, l| !dead.contains(&l.pack));
        }
        for (pid, size) in to_delete {
            let name = pack::pack_hex(&pid);
            // the index first: one left behind by a pack that is gone would name chunks that
            // are not there (and could win over their moved copy on the next open).  Where it
            // cannot go, the pack stays too, for the next gc
            if self.store.delete(Kind::Index, &name).is_ok() && self.store.delete(Kind::Pack, &name).is_ok() {
                rep.bytes_freed = rep.bytes_freed.saturating_add(size);
                rep.packs_deleted += 1;
            }
        }
        Ok(rep)
    }

    fn store_repacked(&self, buf: &mut PackBuf) -> CasResult<()> {
        // the new pack is complete and durable before any old one goes
        let entries = buf.entries.clone();
        self.store_pack(buf)?;
        let mut idx = self.index.lock();
        for (id, loc) in entries {
            idx.insert(id, loc);
        }
        Ok(())
    }

    /// rebuild missing index files from the packs' trailers
    pub fn repair_index(&self) -> CasResult<u64> {
        let _g = self.gc_lock.write();
        self.repair_missing().map(|(fixed, _)| fixed)
    }

    // the index files of packs that have none, from their trailers -> (rebuilt, packs left
    // without one: no readable trailer, an interrupted write); index files whose pack is gone
    // removed (and their entries, where loaded); the caller holds gc_lock exclusively
    fn repair_missing(&self) -> CasResult<(u64, u64)> {
        let mut fixed = 0;
        let mut left = 0;
        let have: BTreeSet<PackId> = self.store.list(Kind::Index)?.iter().filter_map(|(n, _)| pack::parse_pack(n)).collect();
        let packs = self.pack_files()?;
        let present: BTreeSet<PackId> = packs.iter().map(|(p, _)| *p).collect();
        for pid in have.iter().filter(|p| !present.contains(*p)) {
            self.store.delete(Kind::Index, &pack::pack_hex(pid))?;
            self.index.lock().retain(|_, l| l.pack != *pid);
        }
        for (pid, size) in packs {
            if have.contains(&pid) {
                continue;
            }
            let Some(entries) = self.read_trailer(&pid, size)? else {
                left += 1;
                continue; // no trailer: an interrupted write, gc removes it
            };
            self.store.put(Kind::Index, &pack::pack_hex(&pid), &pack::seal_index(&self.keys, &pid, &entries))?;
            let mut idx = self.index.lock();
            for (id, loc) in entries {
                idx.entry(id).or_insert(loc);
            }
            fixed += 1;
        }
        Ok((fixed, left))
    }

    // the index in a pack's trailer, read from its end (two ranges, not the whole pack: a
    // store far away) -> None where there is no readable one
    fn read_trailer(&self, pid: &PackId, size: u64) -> CasResult<Option<Vec<(ChunkId, Loc)>>> {
        let name = pack::pack_hex(pid);
        let Some(tail_at) = size.checked_sub(8) else { return Ok(None) };
        let tail = match self.store.get_range(Kind::Pack, &name, tail_at, 8) {
            Err(CasError::NotFound(_)) => return Ok(None), // (gone since the listing)
            r => r?,
        };
        if tail.len() != 8 || &tail[4..] != pack::PACK_TRAILER {
            return Ok(None);
        }
        let n = u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]) as u64;
        // (the blobs start after the 4 bytes of PACK_MAGIC)
        let Some(at) = tail_at.checked_sub(n).filter(|&a| a >= 4) else { return Ok(None) };
        let idx = self.store.get_range(Kind::Pack, &name, at, n as usize)?;
        if idx.len() as u64 != n {
            return Ok(None);
        }
        Ok(pack::open_index(&self.keys, pid, &idx).ok())
    }
}

fn read_cfg(store: &dyn Store) -> CasResult<Value> {
    let b = store.get(Kind::Config, CONFIG)?.ok_or(CasError::NotARepository)?;
    let v = json::parse_with_limits(&b, big_limits()).map_err(|_| CasError::NotARepository)?;
    if str_of(&v, "format") != FORMAT {
        return Err(CasError::NotARepository);
    }
    Ok(v)
}

/// the MAC of repo.json (signers, retention, wrapped keys), computed with "mac" emptied
fn cfg_mac(keys: &Keys, v: &Value) -> CasResult<String> {
    let mut c = v.clone();
    c.insert("mac", Value::string(""));
    let text = json::stringify_with_limits(&c, big_limits()).map_err(|_| CasError::TooLarge)?;
    Ok(crypto::hex(&crypto::blake3::keyed_hash(&keys.cfg, text.as_bytes())))
}

fn write_cfg(store: &dyn Store, v: &mut Value, keys: &Keys) -> CasResult<()> {
    let mac = cfg_mac(keys, v)?;
    v.insert("mac", Value::string(mac));
    let text = json::stringify_with_limits(v, big_limits()).map_err(|_| CasError::TooLarge)?;
    store.put(Kind::Config, CONFIG, text.as_bytes())
}

/// the id of a repository folder without opening it
pub fn peek_id(path: &str) -> CasResult<String> {
    peek_id_in(&Folder::new(path))
}

/// the id of the repository in a store without opening it
pub fn peek_id_in(store: &dyn Store) -> CasResult<String> {
    Ok(String::from(str_of(&read_cfg(store)?, "id")))
}

/// an id that would leave the snapshots folder or name a stream or a temp file (a name no
/// store may be asked for: store::name_ok)
fn bad_snap_id(id: &str) -> bool {
    !store::name_ok(id)
}

/// writes new chunks into packs
pub struct Writer<'a> {
    repo: &'a Repo,
    _g: plat::sync::RwReadGuard<'a, ()>,
    pack: PackBuf,
    pending: BTreeMap<ChunkId, ()>,
    pub stats: WriteStats,
    codec: Codec,
    level: i32,
}

impl<'a> Writer<'a> {
    /// compress this writer's data chunks with `codec` (`level`: zstd's level); trees stay LZ4
    pub fn codec(mut self, codec: Codec, level: i32) -> Self {
        self.codec = codec;
        self.level = level;
        self
    }

    /// store a chunk (once) -> its id
    pub fn put(&mut self, kind: u8, data: &[u8]) -> CasResult<ChunkId> {
        let id = self.repo.keys.chunk_id(data);
        self.stats.chunks += 1;
        self.stats.raw += data.len() as u64;
        if self.pending.contains_key(&id) || self.repo.index.lock().contains_key(&id) {
            return Ok(id);
        }
        let (codec, level) = if kind == KIND_TREE { (Codec::Lz4, 0) } else { (self.codec, self.level) };
        let blob = pack::seal_blob(&self.repo.keys, &id, kind, data, codec, level);
        if !self.pack.fits(blob.len(), data.len()) {
            return Err(CasError::TooLarge);
        }
        self.pack.push(id, kind, data.len(), &blob);
        self.pending.insert(id, ());
        self.stats.new_chunks += 1;
        self.stats.new_raw += data.len() as u64;
        if self.pack.data.len() >= pack::PACK_TARGET {
            self.flush()?;
        }
        Ok(id)
    }

    /// chunk a stream and store it -> (chunk ids, size); `read` fills the buffer, Ok(0) = end
    pub fn put_stream(&mut self, read: &mut dyn FnMut(&mut [u8]) -> Result<usize, String>, cancel: &dyn Fn() -> bool) -> CasResult<(Vec<ChunkId>, u64)> {
        let max = self.repo.chunker.max;
        let mut buf: Vec<u8> = Vec::with_capacity(max * 2);
        let mut ids = Vec::new();
        let mut size = 0u64;
        let mut eof = false;
        loop {
            while !eof && buf.len() < max * 2 {
                if cancel() {
                    return Err(CasError::Cancelled);
                }
                let old = buf.len();
                buf.resize(old + (max * 2 - old).min(4 << 20), 0);
                let n = read(&mut buf[old..]).map_err(CasError::Io)?;
                buf.truncate(old + n);
                if n == 0 {
                    eof = true;
                }
            }
            let mut pos = 0;
            while pos < buf.len() {
                let Some(n) = self.repo.chunker.cut(&buf[pos..], eof) else { break };
                ids.push(self.put(KIND_DATA, &buf[pos..pos + n])?);
                size += n as u64;
                pos += n;
            }
            buf.drain(..pos);
            if eof && buf.is_empty() {
                return Ok((ids, size));
            }
        }
    }

    pub fn put_tree(&mut self, t: &Tree) -> CasResult<ChunkId> {
        self.put(KIND_TREE, &t.encode())
    }

    fn flush(&mut self) -> CasResult<()> {
        if self.pack.is_empty() {
            return Ok(());
        }
        let mut p = core::mem::take(&mut self.pack);
        self.stats.new_stored += self.repo.store_pack(&mut p)?;
        self.pending.clear();
        Ok(())
    }

    /// write the last pack; every chunk put so far is durable afterwards.  gc may run from
    /// here on, and it removes chunks no snapshot holds: a backup whose snapshot follows uses
    /// `finish_unsaved` where a gc of another thread is possible (Repo::save_snapshot)
    pub fn finish(mut self) -> CasResult<WriteStats> {
        self.flush()?;
        Ok(self.stats)
    }

    /// `finish`, and gc stays out until the snapshot of these chunks is saved through the
    /// returned `Unsaved` (or that is dropped: a backup given up)
    pub fn finish_unsaved(mut self) -> CasResult<(WriteStats, Unsaved<'a>)> {
        self.flush()?;
        Ok((self.stats, Unsaved { repo: self.repo, _g: self._g }))
    }
}

/// what a writer finished with `finish_unsaved` leaves: its chunks -- new ones and those it
/// found stored already -- before a snapshot holds them.  gc waits while this lives, so the
/// thread that holds it starts no gc, check or further writer before it is saved or dropped.
pub struct Unsaved<'a> {
    repo: &'a Repo,
    _g: plat::sync::RwReadGuard<'a, ()>,
}

impl Unsaved<'_> {
    /// store the snapshot of these chunks (signed by `signer`, a trusted key, else
    /// UntrustedSigner); gc may run again afterwards
    pub fn save_snapshot(self, snap: &Snapshot, signer: &ed25519::Keypair) -> CasResult<()> {
        self.repo.write_snapshot(snap, signer)
    }
}
