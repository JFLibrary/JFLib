// teilen -- (L2 platte, P1 and P4; docs/ENGINE_LEISTUNG.md "Umsetzung L2: Platte, Teil 1") modeltool --bilder-teilen: every texture of
// a baked world's models once, by its content, only with the levels the game reads, packed with Zstandard
//
//   modeltool --bilder-teilen WELT [--kappen DATEI] [--zstd N]
//        WELT/NAME/bilder/liste.txt and WELT/modelle/NAME/bilder/liste.txt name a model's textures (modeltool --glb-bilder: a line
//        "N_farbe.ktx2" or "N_daten.ktx2", the file beside the list).  Each such file goes into WELT/texturen/HASH.ktx2 (HASH: two
//        xxHash64 of the texture as it is written without Zstandard, 32 hex digits), once whatever how many models name it; its line
//        becomes "N_farbe.ktx2 ../../texturen/HASH.ktx2" (the path from the list's folder; the game reads it so, apps/game2/src/
//        welt.rs bild_datei), the model's own file goes.  A line that names its file already is left as it is.
//        --kappen: lines "NAME/bilder/N_farbe.ktx2<TAB>TEXEL" (the path from WELT): the levels larger than TEXEL a side leave the
//        texture before it is hashed (the game takes no more of it: apps/game2/tools/munster.py works the sizes out as
//        fuhrpark.rs does); a texture without a line keeps all its levels.  The same content cut to two sizes is two files.
//        --zstd N: the files packed with Zstandard at level N (KTX2 supercompression scheme 2, render3d::ktx2), and the cells'
//        textures of a town bake from before (WELT/welt/*/tex/*.ktx2, in place; welt.py writes them packed since: modeltool --fuegen
//        --ktx2-zstd); without it as they are.  The files of WELT/texturen no list names any more are deleted at the end.  Lossless but for the levels --kappen
//        cuts: what the game puts on the GPU is the same, byte for byte.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use render3d::ktx2::Ktx2;

use crate::geodatei::{arg, write_whole};
use crate::out;
use crate::umgebung::auf_allen_kernen;

/// the shared folder in a world
pub const ORDNER: &str = "texturen";

/// a texture's name by its content
fn hash(b: &[u8]) -> String {
    format!("{:016x}{:016x}", compress::xxh64(b, 0), compress::xxh64(b, 0x4A46_4C69_6274_6578))
}

/// a texture without its levels above `cap` texels a side (render3d's smallest class stays)
fn kappen(mut k: Ktx2, cap: u32) -> Ktx2 {
    while k.size > cap && k.size > 128 && k.levels.len() > 1 {
        k.levels.remove(0);
        k.size /= 2;
    }
    k
}

/// the model folders with a list of textures: (folder from WELT, depth of its bilder folder below WELT)
fn listen(welt: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut ordner = Vec::new();
    plat::dir_list(welt, &mut |n, is_dir, _| {
        if is_dir && n != ORDNER {
            ordner.push(String::from(n));
        }
    });
    ordner.sort();
    for o in ordner {
        if plat::file_exists(&format!("{welt}/{o}/bilder/liste.txt")) == 1 {
            v.push(o.clone());
        }
        // (the town: modelle/NAME)
        let mut unter = Vec::new();
        plat::dir_list(&format!("{welt}/{o}"), &mut |n, is_dir, _| {
            if is_dir && n != "bilder" && n != "tex" {
                unter.push(String::from(n));
            }
        });
        unter.sort();
        for u in unter {
            if plat::file_exists(&format!("{welt}/{o}/{u}/bilder/liste.txt")) == 1 {
                v.push(format!("{o}/{u}"));
            }
        }
    }
    v
}

fn machen(welt: &str, args: &[String]) -> Result<(), String> {
    let t0 = plat::time_us();
    let welt = welt.trim_end_matches(['/', '\\']);
    let stufe: Option<i32> = match arg(args, "--zstd") {
        Some(s) => Some(s.parse().map_err(|_| "--zstd N: eine Stufe 1 bis 22")?),
        None => None,
    };
    let mut kappe: BTreeMap<String, u32> = BTreeMap::new();
    if let Some(f) = arg(args, "--kappen") {
        let t = plat::read_file(f).ok_or_else(|| format!("kann {f} nicht lesen"))?;
        for l in String::from_utf8_lossy(&t).lines() {
            if let Some((p, n)) = l.split_once('\t') {
                kappe.insert(String::from(p), n.trim().parse().map_err(|_| format!("{f}: {l}"))?);
            }
        }
    }
    if !plat::mkdir(&format!("{welt}/{ORDNER}")) {
        return Err(format!("kann {welt}/{ORDNER} nicht anlegen"));
    }
    // ---- the lists and what has to be done: (list, line, file from WELT, cap)
    let modelle = listen(welt);
    let mut zeilen: Vec<Vec<(String, Option<String>)>> = Vec::new();
    let mut auftraege: Vec<(usize, usize, String, u32)> = Vec::new();
    for (m, o) in modelle.iter().enumerate() {
        let t = plat::read_file(&format!("{welt}/{o}/bilder/liste.txt")).unwrap_or_default();
        let mut z = Vec::new();
        for l in String::from_utf8_lossy(&t).lines().map(str::trim).filter(|l| !l.is_empty()) {
            match l.split_once(' ') {
                Some((n, ziel)) => z.push((String::from(n), Some(String::from(ziel.trim())))),
                None => {
                    let rel = format!("{o}/bilder/{l}");
                    auftraege.push((m, z.len(), rel.clone(), kappe.get(&rel).copied().unwrap_or(u32::MAX)));
                    z.push((String::from(l), None));
                }
            }
        }
        zeilen.push(z);
    }
    // ---- each texture read, cut, hashed and packed on all cores
    let (w, a) = (Arc::new(String::from(welt)), Arc::new(auftraege.iter().map(|x| (x.2.clone(), x.3)).collect::<Vec<_>>()));
    let fertig = auf_allen_kernen(auftraege.len(), move |k| -> Result<(String, Vec<u8>, u64), String> {
        let (rel, cap) = &a[k];
        let p = format!("{w}/{rel}");
        let b = plat::read_file(&p).ok_or_else(|| format!("kann {p} nicht lesen"))?;
        let t = kappen(Ktx2::read(&b).map_err(|e| format!("{p}: {e}"))?, *cap);
        let roh = t.write().ok_or_else(|| format!("{p}: lässt sich nicht schreiben"))?;
        let h = hash(&roh);
        let datei = match stufe {
            Some(s) => t.write_zstd(s).ok_or_else(|| format!("{p}: lässt sich nicht packen"))?,
            None => roh,
        };
        Ok((h, datei, b.len() as u64))
    });
    // ---- the shared files, then the lists, then the models' own files go
    let (mut vorher, mut neu_bytes, mut neu, mut da) = (0u64, 0u64, 0usize, 0usize);
    let mut geschrieben: BTreeMap<String, ()> = BTreeMap::new();
    let mut weg: Vec<String> = Vec::new();
    for ((m, z, rel, _), r) in auftraege.iter().zip(fertig) {
        let (h, datei, alt) = r?;
        vorher += alt;
        let p = format!("{welt}/{ORDNER}/{h}.ktx2");
        if !geschrieben.contains_key(&h) {
            if plat::file_exists(&p) == 1 {
                da += 1;
            } else {
                write_whole(&p, &datei)?;
                neu += 1;
                neu_bytes += datei.len() as u64;
            }
            geschrieben.insert(h.clone(), ());
        }
        let tiefe = modelle[*m].split('/').count() + 1;
        zeilen[*m][*z].1 = Some(format!("{}{ORDNER}/{h}.ktx2", "../".repeat(tiefe)));
        weg.push(format!("{welt}/{rel}"));
    }
    for (m, o) in modelle.iter().enumerate() {
        let t: String = zeilen[m].iter().map(|(n, ziel)| match ziel {
            Some(z) => format!("{n} {z}\n"),
            None => format!("{n}\n"),
        }).collect();
        write_whole(&format!("{welt}/{o}/bilder/liste.txt"), t.as_bytes())?;
    }
    for p in &weg {
        if !plat::delete(p) {
            return Err(format!("kann {p} nicht löschen"));
        }
    }
    // ---- what no list names any more
    let mut genannt: BTreeMap<String, ()> = BTreeMap::new();
    for z in &zeilen {
        for (_, ziel) in z {
            if let Some(n) = ziel.as_deref().and_then(|z| z.rsplit('/').next()) {
                genannt.insert(String::from(n), ());
            }
        }
    }
    let mut uebrig = Vec::new();
    plat::dir_list(&format!("{welt}/{ORDNER}"), &mut |n, is_dir, _| {
        if !is_dir && n.ends_with(".ktx2") && !genannt.contains_key(n) {
            uebrig.push(String::from(n));
        }
    });
    for n in &uebrig {
        plat::delete(&format!("{welt}/{ORDNER}/{n}"));
    }
    // ---- (a town from before) the cells' textures packed where they lie
    let mut zellen: Vec<String> = Vec::new();
    if stufe.is_some() {
        for w in ["nah", "fern", "koll"] {
            let d = format!("{welt}/welt/{w}/tex");
            plat::dir_list(&d, &mut |n, is_dir, _| {
                if !is_dir && n.ends_with(".ktx2") {
                    zellen.push(format!("{d}/{n}"));
                }
            });
        }
    }
    let z = Arc::new(zellen.clone());
    let gepackt = auf_allen_kernen(zellen.len(), move |k| -> Result<Option<(u64, Vec<u8>)>, String> {
        let p = &z[k];
        let b = plat::read_file(p).ok_or_else(|| format!("kann {p} nicht lesen"))?;
        if b.get(44..48) != Some(&[0, 0, 0, 0][..]) {
            return Ok(None);
        }
        let t = Ktx2::read(&b).map_err(|e| format!("{p}: {e}"))?;
        Ok(Some((b.len() as u64, t.write_zstd(stufe.unwrap_or(19)).ok_or_else(|| format!("{p}: lässt sich nicht packen"))?)))
    });
    let (mut z_vor, mut z_nach, mut z_n) = (0u64, 0u64, 0usize);
    for (p, g) in zellen.iter().zip(gepackt) {
        if let Some((vor, b)) = g? {
            write_whole(p, &b)?;
            (z_vor, z_nach, z_n) = (z_vor + vor, z_nach + b.len() as u64, z_n + 1);
        }
    }
    if z_n > 0 {
        out(&format!("{welt}: {z_n} Texturen der Zellen gepackt, {:.1} -> {:.1} MB\n", z_vor as f64 / 1e6, z_nach as f64 / 1e6));
    }
    let mut zahl = 0usize;
    let mut bytes = 0u64;
    plat::dir_list(&format!("{welt}/{ORDNER}"), &mut |n, is_dir, size| {
        if !is_dir && n.ends_with(".ktx2") {
            zahl += 1;
            bytes += size as u64;
        }
    });
    out(&format!(
        "{welt}: {} Modelle, {} Texturen geteilt ({:.1} MB) -> {neu} neue Dateien ({:.1} MB), {da} schon da, {} gelöscht; {ORDNER}/ hat {zahl} Dateien, {:.1} MB; {:.1} s\n",
        modelle.len(), auftraege.len(), vorher as f64 / 1e6, neu_bytes as f64 / 1e6, uebrig.len(), bytes as f64 / 1e6, (plat::time_us() - t0) as f64 / 1e6
    ));
    Ok(())
}

/// modeltool --bilder-teilen WELT ...: 0, 2 what is wrong
pub fn command(welt: &str, args: &[String]) -> i32 {
    match machen(welt, args) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}
