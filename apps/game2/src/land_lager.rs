//! Regions that were made once are kept on the disk (data://landstrich, beside the saved games): making one takes a minute, reading it a second or two.  The
//! last few stay.  A file is worth something only to the program that wrote it: its name says which (a sum over the program's own file), so no land comes
//! back that an older generator made.  In the browser there is no such place, there each is made anew.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::zerstoerung::Zerstoerung;
use landstrich::{ablage, Landstrich, Zone};
use rt::sync::SpinLock;

const ORDNER: &str = "data://landstrich";
/// so many regions stay
const BEHALTEN: usize = 4;
/// packed in pieces of this size, each by itself, as many at once as there are cores
const STUECK: usize = 1 << 20;

/// (in the browser there is no program's file: nothing is kept there)
#[cfg(target_arch = "wasm32")]
fn kennung() -> Option<u64> {
    None
}

/// which program this is (None: it cannot be read, nothing is kept then)
#[cfg(not(target_arch = "wasm32"))]
fn kennung() -> Option<u64> {
    static DA: SpinLock<Option<Option<u64>>> = SpinLock::new(None);
    if let Some(k) = *DA.lock() {
        return k;
    }
    let k = plat::current_exe().and_then(|p| plat::read_file(&p)).map(|d| ablage::summe(&d) | 1);
    *DA.lock() = Some(k);
    k
}

fn datei(seed: u64, kennung: u64) -> String {
    format!("{ORDNER}/{seed}-{kennung:016x}.land")
}

/// numbers of four bytes: first all their first bytes, then all their second ones ...: what is alike lies side by side
fn mischen(d: &[u8], hin: bool) -> Vec<u8> {
    let n = d.len() / 4;
    let mut o = d.to_vec();
    for i in 0..n {
        for b in 0..4 {
            let (a, c) = (4 * i + b, b * n + i);
            if hin { o[c] = d[a] } else { o[a] = d[c] }
        }
    }
    o
}

fn packen(d: &[u8]) -> Vec<u8> {
    let z = d.len().div_ceil(STUECK);
    let teile: Vec<SpinLock<Vec<u8>>> = (0..z).map(|_| SpinLock::new(Vec::new())).collect();
    let _ = plat::parallel_for(z, &|i, _| {
        let t = &d[i * STUECK..((i + 1) * STUECK).min(d.len())];
        let (a, b) = (compress::lz4::compress(t), compress::lz4::compress(&mischen(t, true)));
        let (art, p) = if b.len() < a.len() { (2u8, b) } else if a.len() < t.len() { (1, a) } else { (0, t.to_vec()) };
        let mut v = Vec::with_capacity(p.len() + 9);
        v.push(art);
        v.extend((p.len() as u32).to_le_bytes());
        v.extend((t.len() as u32).to_le_bytes());
        v.extend(p);
        *teile[i].lock() = v;
    });
    let mut o = Vec::with_capacity(teile.iter().map(|t| t.lock().len()).sum());
    teile.iter().for_each(|t| o.extend_from_slice(&t.lock()));
    o
}

/// (None: it is not what `packen` made)
fn auspacken(d: &[u8]) -> Option<Vec<u8>> {
    let mut teile: Vec<(u8, &[u8], usize)> = Vec::new();
    let mut rest = d;
    while !rest.is_empty() {
        let (kopf, nach) = rest.split_first_chunk::<9>()?;
        let l = |i: usize| u32::from_le_bytes([kopf[i], kopf[i + 1], kopf[i + 2], kopf[i + 3]]) as usize;
        let (p, r) = nach.split_at_checked(l(1))?;
        if l(5) > STUECK {
            return None;
        }
        teile.push((kopf[0], p, l(5)));
        rest = r;
    }
    let aus: Vec<SpinLock<Option<Vec<u8>>>> = teile.iter().map(|_| SpinLock::new(None)).collect();
    let _ = plat::parallel_for(teile.len(), &|i, _| {
        let (art, p, lang) = teile[i];
        let v = match art { 0 => Some(p.to_vec()), 1 => compress::lz4::decompress(p, lang), 2 => compress::lz4::decompress(p, lang).map(|v| mischen(&v, false)), _ => None };
        *aus[i].lock() = v.filter(|v| v.len() == lang);
    });
    let mut o = Vec::with_capacity(teile.iter().map(|t| t.2).sum());
    for a in &aus {
        o.extend_from_slice(a.lock().as_ref()?);
    }
    Some(o)
}

/// the region of a seed, if this program made it before
pub fn holen(seed: u64, zone: Zone, werk: &landstrich::Werk) -> Option<Landstrich> {
    let k = kennung()?;
    let d = plat::read_file(&datei(seed, k))?;
    (werk.melde)(0.4, "Landstrich laden");
    let d = auspacken(&d)?;
    (werk.melde)(0.8, "Landstrich laden");
    Landstrich::holen(&d, k, seed, zone, werk)
}

/// what the war did to a region before its games (zerstoerung/vorher.rs) lies beside it
fn beim_land(seed: u64, kennung: u64) -> String {
    format!("{ORDNER}/{seed}-{kennung:016x}.vorher")
}

pub fn vorher_holen(seed: u64) -> Option<Zerstoerung> {
    let k = kennung()?;
    Zerstoerung::holen(&auspacken(&plat::read_file(&beim_land(seed, k))?)?, k)
}

pub fn vorher_ablegen(seed: u64, mut z: Zerstoerung) {
    let Some(k) = kennung() else { return };
    let (ziel, neben) = (beim_land(seed, k), format!("{ORDNER}/neu-vorher.tmp"));
    if plat::write_file(&neben, &packen(&z.ablegen(k))) {
        plat::rename(&neben, &ziel);
    }
}

/// keeps a region; the oldest ones go
pub fn ablegen(l: &Landstrich, werk: &landstrich::Werk) {
    let Some(k) = kennung() else { return };
    let d = packen(&l.ablegen(k, werk));
    // ---- what is there: newest first
    let mut da: Vec<(i64, String)> = Vec::new();
    plat::dir_list(ORDNER, &mut |name: &str, ordner: bool, _: u32| {
        if !ordner && name.ends_with(".land") {
            let p = format!("{ORDNER}/{name}");
            da.push((plat::vfs::stat(&p).map_or(0, |s| s.mtime_ns), p));
        }
    });
    da.sort_unstable_by(|a, b| b.cmp(a));
    // (those of another program are of no use any more)
    let meins = format!("-{k:016x}.land");
    let (gut, alt): (Vec<_>, Vec<_>) = da.into_iter().partition(|d| d.1.ends_with(&meins));
    for (_, p) in alt.into_iter().chain(gut.into_iter().skip(BEHALTEN - 1)) {
        plat::delete(&p);
        plat::delete(&p.replace(".land", ".vorher"));
    }
    // (written beside it first: a file that is there is whole)
    let (ziel, neben) = (datei(l.seed, k), format!("{ORDNER}/neu.tmp"));
    if plat::write_file(&neben, &d) {
        plat::rename(&neben, &ziel);
    }
}

/// (pictures, `--landdatei FILE`) the region out of that file, whichever program wrote it, or made anew and written there: for who looks at the same land with
/// one build after the other.  Where the plan itself was changed the file has to go first
pub fn datei_oder(p: &str, seed: u64, zone: Zone, werk: &landstrich::Werk) -> Landstrich {
    if let Some(l) = plat::read_file(p).and_then(|d| auspacken(&d)).and_then(|d| Landstrich::holen(&d, 1, seed, zone, werk)) {
        return l;
    }
    let l = Landstrich::neu(seed, zone, werk);
    plat::write_file(p, &packen(&l.ablegen(1, werk)));
    l
}

/// (tests) a region packed and back again: is it the same, what does it cost, does nothing come of a file that is broken or another's
pub fn probe(c: &mut crate::Ctx, l: &Landstrich) {
    crate::app::mit_werk(&|_, _| {}, |werk| {
        let zeit = |t: i64| (plat::time_us() as i64 - t) as f64 / 1e6;
        let t = plat::time_us() as i64;
        let roh = l.ablegen(7, werk);
        let t_ab = zeit(t);
        let t = plat::time_us() as i64;
        let klein = packen(&roh);
        let t_pack = zeit(t);
        let t = plat::time_us() as i64;
        let da = auspacken(&klein).and_then(|d| Landstrich::holen(&d, 7, l.seed, l.zone, werk));
        let t_hol = zeit(t);
        c.note(&format!("ein Land als Datei: {} MB, gepackt {} MB; ablegen {t_ab:.1} s, packen {t_pack:.1} s, zurück {t_hol:.1} s", roh.len() >> 20, klein.len() >> 20));
        c.check(da.is_some_and(|d| d.ablegen(7, werk) == roh), || String::from("ein Land kommt nicht zurück, wie es abgelegt wurde"));
        c.check(Landstrich::holen(&roh, 8, l.seed, l.zone, werk).is_none(), || String::from("das Land eines anderen Programms wird angenommen"));
        // ---- cut off, a byte changed here and there: nothing comes of it, and nothing breaks
        for k in 1..12usize {
            let mut kaputt = klein.clone();
            if k % 2 == 0 { kaputt.truncate(klein.len() * k / 13) } else { let i = klein.len() * k / 13; kaputt[i] ^= 0x5A }
            let d = auspacken(&kaputt).and_then(|d| Landstrich::holen(&d, 7, l.seed, l.zone, werk));
            c.check(d.is_none(), || format!("eine beschädigte Datei wird angenommen (Probe {k})"));
        }
    });
}
