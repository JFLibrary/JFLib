// weltbau -- (GAME2 before wave 5, S33) modeltool --zellen WELT --fuegen LISTE: the pieces of a world (zellstufe.rs) put together,
// the last stage of a bake (README, "Der Vorrat")
//
//   modeltool --zellen WELT --fuegen LISTE [--stand DATEI] [--summe]
//        LISTE: a folder of --zellteil a line, in the order the world has them; after a tab another list of its textures than its
//        texturen.txt (the same textures, lying elsewhere).  Gives the same files, byte for byte, as one run
//        of `modeltool SKRIPT.jfs --zellen WELT --anhaengen` after the other in that order into an empty folder: the materials and
//        textures numbered as they come, a texture that is there already taken (by its source or its file), one whose name is
//        taken renamed, quellen.txt.  Files that are right already are left alone, the others are written beside their place and
//        renamed into it, the textures first, then the cells, the pack last, then what no piece has is deleted.
//        --stand: at the end a file that says what the world is made of now (lib/game's WorldState), for a running game that
//        watches it.
//        --summe: "zellen checksum=" as --zellen prints it (every byte of the world read again)
//        --ktx2-zstd N: (L2, docs/ENGINE_LEISTUNG.md "Umsetzung L2: Platte, Teil 1") the textures written packed with Zstandard at level
//        N (KTX2 scheme 2); a texture there is right when its texels are the piece's, packed or not

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::cellfile::{CellHeader, Pack, PackCell, cell_path, renumber_materials, texture_path};
use game::worldstate::{CellStamp, WorldState};

use crate::geodatei::{arg, write_whole};
use crate::out;
use crate::texquelle::fnv;
use crate::zellkern::{SOURCES_FILE, Sources, lod_path, merge_onto, options};

/// a texture of a piece: its source's key, its file's hashes and where it lies
#[derive(Clone, Debug)]
struct Tex {
    name: String,
    srgb: bool,
    key: u128,
    fnv: u64,
    sha: String,
    len: u64,
    file: String,
}

fn texturen(t: &str) -> Result<Vec<Tex>, String> {
    let mut v = Vec::new();
    for l in t.lines() {
        let w: Vec<&str> = l.split('\t').collect();
        if w.len() != 7 {
            return Err(format!("texturen.txt: {} Felder", w.len()));
        }
        v.push(Tex { name: String::from(w[0]), srgb: w[1] == "1", key: u128::from_str_radix(w[2], 16).map_err(|_| "texturen.txt: Schlüssel")?, fnv: u64::from_str_radix(w[3], 16).map_err(|_| "texturen.txt: Hash")?,
                     sha: String::from(w[4]), len: w[5].parse().map_err(|_| "texturen.txt: Länge")?, file: String::from(w[6]) });
    }
    Ok(v)
}

/// what the files of a world are after a bake
#[derive(Default)]
struct Files {
    /// written, left alone, deleted
    neu: usize,
    gleich: usize,
    weg: usize,
}

impl Files {
    fn put(&mut self, dir: &str, path: &str, bytes: &[u8]) -> Result<(), String> {
        let p = format!("{dir}/{path}");
        // (the length first: most files of another content have another one)
        if plat::fs::stat(&p).is_some_and(|m| m.size == bytes.len() as u64) && plat::read_file(&p).is_some_and(|b| b == bytes) {
            self.gleich += 1;
            return Ok(());
        }
        write_whole(&p, bytes)?;
        self.neu += 1;
        Ok(())
    }
}

fn read(f: &str) -> Result<Vec<u8>, String> {
    plat::read_file(f).ok_or_else(|| format!("kann {f} nicht lesen"))
}

fn text(f: &str) -> Result<String, String> {
    String::from_utf8(read(f)?).map_err(|_| format!("{f}: kein UTF-8"))
}

fn build(dir: &str, args: &[String]) -> Result<(), String> {
    let t0 = plat::time_us();
    let o = options(args)?;
    let liste = text(arg(args, "--fuegen").ok_or("--fuegen LISTE fehlt")?)?;
    let dir = dir.trim_end_matches(['/', '\\']);
    for sub in ["", "/cells", "/tex"] {
        if !plat::mkdir(&format!("{dir}{sub}")) {
            return Err(format!("kann den Ordner {dir}{sub} nicht anlegen"));
        }
    }
    // ---- the numbers: piece after piece onto the world, as one appending run after the other does (cellbake::bake_doc_with)
    let mut world: Option<Pack> = None;
    let mut sources = Sources::default();
    // the world's textures' files, by number
    let mut files: Vec<Tex> = Vec::new();
    // per cell its piece's folder and the map of its materials (None: as they are)
    let mut cells: Vec<(game::CellId, String, Option<Vec<u32>>)> = Vec::new();
    // per cell what it is whatever the world numbers (WorldState): its piece's materials and textures, its files there
    let mut content: BTreeMap<game::CellId, u64> = BTreeMap::new();
    let (mut t_same, mut m_same) = (0usize, 0usize);
    for piece in liste.lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        let (piece, tex_list) = match piece.split_once('\t') {
            Some((p, t)) => (p, String::from(t)),
            None => (piece, format!("{}/texturen.txt", piece.trim_end_matches(['/', '\\']))),
        };
        let piece = piece.trim_end_matches(['/', '\\']);
        let pack = Pack::decode(&read(&format!("{piece}/teil.pack"))?).map_err(|e| format!("{piece}/teil.pack: {e}"))?;
        let texs = texturen(&text(&tex_list)?)?;
        if texs.len() != pack.textures.len() || texs.iter().zip(&pack.textures).any(|(a, b)| a.name != b.name || a.srgb != b.srgb) {
            return Err(format!("{piece}: texturen.txt passt nicht zum Paket"));
        }
        for c in &pack.cells {
            let mut one = pack.clone();
            one.cells.retain(|x| x.id == c.id);
            let mut b = one.encode();
            for t in &texs {
                b.extend_from_slice(t.sha.as_bytes());
            }
            let file = format!("{piece}/{}", cell_path(c.id));
            b.extend_from_slice(&CellHeader::read(&read(&file)?).map_err(|e| format!("{file}: {e}"))?.hash.to_le_bytes());
            b.extend_from_slice(&plat::read_file(&format!("{piece}/{}", lod_path(c.id))).map_or(0, |l| fnv(&l)).to_le_bytes());
            content.insert(c.id, fnv(&b));
        }
        let (w, mat_map) = match world.take() {
            None => {
                for t in &texs {
                    sources.by_name.insert(t.name.clone(), (t.fnv, Some(t.key)));
                }
                files = texs;
                let mut w = pack.clone();
                w.cells.clear();
                (w, None)
            }
            Some(w) => {
                let hint: Vec<Option<u32>> = texs.iter().map(|t| sources.name_of(t.key).and_then(|n| w.textures.iter().position(|x| x.name == n && x.srgb == t.srgb)).map(|j| j as u32)).collect();
                let (mut new, mat_map, tex_map, added, ap) = merge_onto(&w, &pack, &hint, &mut |j, k, run| {
                    let t = match run {
                        Some(r) => &texs[r],
                        None => &files[j],
                    };
                    Ok(t.fnv == texs[k].fnv && t.len == texs[k].len && t.sha == texs[k].sha)
                })?;
                for (k, &j) in tex_map.iter().enumerate() {
                    if hint[k].is_none() {
                        sources.by_name.insert(new.textures[j as usize].name.clone(), (texs[k].fnv, Some(texs[k].key)));
                    }
                }
                files.extend(added.into_iter().map(|(k, name)| Tex { name, ..texs[k].clone() }));
                t_same += ap.textures_same;
                m_same += ap.materials_same;
                new.cells = w.cells;
                (new, Some(mat_map))
            }
        };
        for c in &pack.cells {
            cells.retain(|x| x.0 != c.id);
            cells.push((c.id, String::from(piece), mat_map.clone()));
        }
        world = Some(w);
    }
    let Some(mut world) = world else { return Err(String::from("--fuegen: die Liste ist leer")) };
    // ---- the files: the textures, the cells, the sources, the pack
    let mut fs = Files::default();
    let mut stand = WorldState::default();
    let zstd: Option<i32> = match arg(args, "--ktx2-zstd") {
        Some(z) => Some(z.parse().map_err(|_| "--ktx2-zstd N: eine Stufe 1 bis 22")?),
        None => None,
    };
    // ((L2) a packed texture is compared by its texels: unpacked and written plain it is the piece's file; it is right only when it is
    // packed as asked.  Checked, and packed where it is not right, on all cores)
    fn right(f: Vec<u8>, t: &Tex, zstd: bool) -> bool {
        let packed = f.get(44..48) == Some(&[2, 0, 0, 0][..]);
        let b = if packed { render3d::ktx2::Ktx2::read(&f).ok().and_then(|k| k.write()).unwrap_or_default() } else { f };
        packed == zstd && b.len() as u64 == t.len && fnv(&b) == t.fnv && crate::geodatei::hex(&crypto::sha2::sha256(&b)) == t.sha
    }
    let (alle, wo) = (alloc::sync::Arc::new(files.clone()), alloc::sync::Arc::new(String::from(dir)));
    let neu = crate::umgebung::auf_allen_kernen(files.len(), move |k| -> Result<Option<Vec<u8>>, String> {
        let t = &alle[k];
        let p = format!("{wo}/{}", texture_path(&t.name));
        // (its hash as quellen.txt beside the world says it is compared with the file, not believed)
        if (zstd.is_some() || plat::fs::stat(&p).is_some_and(|m| m.size == t.len)) && plat::read_file(&p).is_some_and(|f| right(f, t, zstd.is_some())) {
            return Ok(None);
        }
        let b = read(&t.file)?;
        if b.len() as u64 != t.len || fnv(&b) != t.fnv {
            return Err(format!("{} ist nicht die Textur, mit der die Zelle gebacken wurde", t.file));
        }
        Ok(Some(match zstd {
            Some(z) => render3d::ktx2::Ktx2::read(&b).ok().and_then(|k| k.write_zstd(z)).ok_or_else(|| format!("{}: lässt sich nicht packen", t.file))?,
            None => b,
        }))
    });
    for (t, b) in files.iter().zip(neu) {
        match b? {
            None => fs.gleich += 1,
            Some(b) => {
                write_whole(&format!("{dir}/{}", texture_path(&t.name)), &b)?;
                fs.neu += 1;
            }
        }
        stand.textures.insert(t.name.clone(), t.fnv);
    }
    cells.sort_by_key(|c| c.0);
    for (id, piece, map) in &cells {
        let from = format!("{piece}/{}", cell_path(*id));
        let b = read(&from)?;
        let b = match map {
            Some(m) => renumber_materials(&b, m, o.compact.map(|c| c.codec)).map_err(|e| format!("{from}: {e}"))?,
            None => b,
        };
        let h = CellHeader::read(&b).map_err(|e| format!("{from}: {e}"))?;
        world.cells.push(PackCell { id: *id, bytes: b.len() as u64, counts: h.counts, bounds: h.bounds });
        fs.put(dir, &cell_path(*id), &b)?;
        // (the levels beside it, when the bake made any)
        let lod = match plat::read_file(&format!("{piece}/{}", lod_path(*id))) {
            Some(l) => {
                fs.put(dir, &lod_path(*id), &l)?;
                fnv(&l)
            }
            None => 0,
        };
        stand.cells.insert(*id, CellStamp { content: content.get(id).copied().unwrap_or(0), file: h.hash, levels: lod });
    }
    if !sources.by_name.is_empty() {
        fs.put(dir, SOURCES_FILE, &sources.encode())?;
    }
    let pack = world.encode();
    stand.pack = fnv(&pack);
    fs.put(dir, "world.pack", &pack)?;
    // ---- what no piece has any more
    let mut keep: BTreeMap<String, ()> = files.iter().map(|t| (format!("{}.ktx2", t.name), ())).collect();
    for (id, _, _) in &cells {
        for p in [cell_path(*id), lod_path(*id)] {
            keep.insert(String::from(p.trim_start_matches("cells/")), ());
        }
    }
    for sub in ["cells", "tex"] {
        let mut names = Vec::new();
        plat::dir_list(&format!("{dir}/{sub}"), &mut |n, is_dir, _| {
            if !is_dir && !keep.contains_key(n) {
                names.push(String::from(n));
            }
        });
        for n in names {
            if !plat::delete(&format!("{dir}/{sub}/{n}")) {
                return Err(format!("kann {dir}/{sub}/{n} nicht löschen"));
            }
            fs.weg += 1;
        }
    }
    // (a level file of a cell baked without levels now: its name is kept above, the file is not the world's)
    for (id, piece, _) in &cells {
        let p = format!("{dir}/{}", lod_path(*id));
        if plat::fs::stat(&p).is_some() && plat::fs::stat(&format!("{piece}/{}", lod_path(*id))).is_none() {
            if !plat::delete(&p) {
                return Err(format!("kann {p} nicht löschen"));
            }
            fs.weg += 1;
        }
    }
    if let Some(f) = arg(args, "--stand") {
        write_whole(f, stand.encode().as_bytes())?;
    }
    out(&format!(
        "die Welt in {dir}: {} Zellen, {} Materialien ({m_same} mal schon da), {} Texturen ({t_same} mal schon da); {} Dateien geschrieben, {} unverändert, {} gelöscht; {:.1} s\n",
        world.cells.len(), world.materials.len(), world.textures.len(), fs.neu, fs.gleich, fs.weg, (plat::time_us() - t0) as f64 / 1e6
    ));
    if args.iter().any(|a| a == "--summe") {
        // (Baked::checksum: the pack, the cells, their levels, the textures)
        let mut paths = alloc::vec![String::from("world.pack")];
        paths.extend(cells.iter().map(|c| cell_path(c.0)));
        paths.extend(cells.iter().map(|c| lod_path(c.0)).filter(|p| plat::fs::stat(&format!("{dir}/{p}")).is_some()));
        paths.extend(files.iter().map(|t| texture_path(&t.name)));
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for p in paths {
            let b = read(&format!("{dir}/{p}"))?;
            for &x in p.as_bytes().iter().chain(b.iter()) {
                h = (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        out(&format!("  zellen checksum={h:016x}\n"));
    }
    Ok(())
}

/// modeltool --zellen WELT --fuegen LISTE ...: 0, 2 what is wrong
pub fn command(dir: &str, args: &[String]) -> i32 {
    match build(dir, args) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}
