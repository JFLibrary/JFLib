// geo -- (GAME2 before wave 5, S33) modeltool SKRIPT.jfs --lauf: a script run on its own, the first stage of a bake (README,
// "Der Vorrat")
//
//   modeltool SKRIPT.jfs --lauf [--param N=W ...] [--daten NAME=DATEI ...] [--geo DATEI] [--daten-nach ORDNER] [--gelesen DATEI] [--profil]
//        runs the script; --geo: what it built into that file (geodatei.rs; the textures only as the generator's keys, they are
//        made once for the whole world: geotex.rs); --daten-nach: what it gave to model.write_data as ORDNER/NAME.json; --daten:
//        what model.read_data gives it; --gelesen: what the run depends on, a line each: "modul PATH SHA" (every file it read:
//        the script, its modules, importe.txt; line ends as LF), "daten NAME SHA", "textur KEY" (of the materials its parts use),
//        "geo SHA" (the content of the .geo file, decompressed), "dreiecke N"; --profil: where the time went, the calls into
//        modeltool by name
//
// A run depends on nothing else: the script has no clock, no random numbers of the system and no other way to a file than
// import and read_data.  So a bake whose run would read the same files with the same content, the same data and the same
// parameters with the same program can take the file of the last one.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::farbe::srgb_to_linear;
use crate::geodatei::{Geo, GeoMaterial, GeoPart, arg, args_of, hex, write_whole};
use crate::{out, run};

/// what a run built as the file between the stages
pub fn geo_of(model: &crate::host::Model) -> Geo {
    let mut g = Geo { name: model.name.clone(), ..Geo::default() };
    // (a model with textures, opacity or a figure goes into the glTF through export_rich.rs, which writes a factor with nine
    // decimals; the others through lib/gltf's writer, exactly: a bake has what the glTF says, so it is the same here)
    let rich = model.materials.iter().any(|m| m.texture.is_some() || m.alpha < 1.0) || model.parts.iter().any(|p| p.skin.is_some());
    let said = |x: f64| if rich { geom::fnum(x).parse::<f64>().unwrap_or(x) as f32 } else { x as f32 };
    for m in &model.materials {
        let c = m.color.map(|v| said(srgb_to_linear(v)));
        g.materials.push(GeoMaterial {
            name: m.name.clone(),
            color: c,
            alpha: said(m.alpha),
            metallic: said(m.metallic),
            roughness: said(m.roughness),
            texture: m.texture.as_ref().map(|t| t.key()).unwrap_or_default(),
        });
    }
    for p in &model.parts {
        if p.skin.is_some() {
            g.skinned += 1;
            continue;
        }
        g.parts.push(GeoPart { name: p.name.clone(), material: p.material as u32, positions: p.mesh.positions_f32(), normals: p.mesh.normals_f32(), uvs: p.mesh.uvs_f32(), indices: p.mesh.indices.clone() });
    }
    g
}

/// the SHA-256 of a text with its line ends as LF, as --gelesen names it
pub fn text_sha(s: &str) -> String {
    hex(&crypto::sha2::sha256(run::lf(s).as_bytes()))
}

/// the --param options of a command line
pub fn params(args: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for kv in args_of(args, "--param") {
        if let Some((k, v)) = kv.split_once('=') {
            out.retain(|(n, _)| n != k);
            out.push((String::from(k), String::from(v)));
        }
    }
    out
}

/// a run's lines of --gelesen about the files it read: the script, then its modules in the order of their first import
pub fn gelesen(file: &str, src: &str, imports: &[(String, String)], shared: &[(String, String)]) -> String {
    let mut t = format!("modul {} {}\n", run::normalize(file), text_sha(src));
    let mut seen: Vec<&str> = Vec::new();
    for (p, s) in imports.iter().chain(shared) {
        if !seen.contains(&p.as_str()) {
            seen.push(p);
            t.push_str(&format!("modul {} {}\n", run::normalize(p), text_sha(s)));
        }
    }
    t
}

/// modeltool SKRIPT.jfs --lauf ...: 0, 1 the script failed, 2 usage or a file not read or written
pub fn command(args: &[String]) -> i32 {
    let mut file = None;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if matches!(a.as_str(), "--param" | "--daten" | "--geo" | "--daten-nach" | "--gelesen") {
            i += 2;
            continue;
        }
        if !a.starts_with("--") && file.is_none() {
            file = Some(a.replace('\\', "/"));
        } else if a != "--lauf" && a != "--profil" {
            out(&format!("modeltool --lauf: {a}?\n"));
            return 2;
        }
        i += 1;
    }
    let Some(file) = file else {
        out("Aufruf: modeltool SKRIPT.jfs --lauf [--param N=W ...] [--daten NAME=DATEI ...] [--geo DATEI] [--daten-nach ORDNER] [--gelesen DATEI] [--profil]\n");
        return 2;
    };
    let Some(src) = plat::read_file(&file).and_then(|b| String::from_utf8(b).ok()) else {
        out(&format!("modeltool: kann {file} nicht lesen\n"));
        return 2;
    };
    let mut given: Vec<(String, String)> = Vec::new();
    for d in args_of(args, "--daten") {
        let read = d.split_once('=').and_then(|(n, f)| plat::read_file(f).and_then(|b| String::from_utf8(b).ok()).map(|t| (String::from(n), t)));
        let Some(x) = read else {
            out(&format!("modeltool: --daten {d}: NAME=DATEI, eine lesbare JSON-Datei\n"));
            return 2;
        };
        given.push(x);
    }
    let dir = run::script_dir(&file);
    // (importe.txt is read by the rule for imports, not by an import: noted here)
    let mut shared: Vec<(String, String)> = Vec::new();
    let mut loader = |p: &str| {
        let t = run::file_loader(&dir, p)?;
        if p.ends_with(run::SHARED_FILE) {
            shared.push((String::from(p), t.clone()));
        }
        Ok(t)
    };
    let t0 = plat::time_us();
    let mut r = run::run_script_given(&file, &src, &params(args), &mut loader, args.iter().any(|a| a == "--profil"), &given);
    // (a run for its data alone builds nothing)
    if !r.model.data.is_empty() {
        r.problems.retain(|p| p.message != run::NOTHING_ADDED);
    }
    if !r.output.is_empty() {
        out(&r.output);
        if !r.output.ends_with('\n') {
            out("\n");
        }
    }
    if !r.ok() {
        let mut sources = alloc::vec![(file.clone(), src.clone())];
        sources.extend(r.imports.iter().cloned());
        for p in &r.problems {
            out(&run::format_problem(p, &sources));
        }
        return 1;
    }
    let us = plat::time_us() - t0;
    if let Some(mut p) = r.prof.take() {
        p.calls.sort_by_key(|c| core::cmp::Reverse(c.3));
        for (ty, n, k, us) in p.calls.iter().take(20) {
            out(&format!("  {:>8.2} s {k:>9} mal {}{n}\n", *us as f64 / 1e6, if ty.is_empty() { String::new() } else { format!("{ty}.") }));
        }
    }
    let mut note = gelesen(&file, &src, &r.imports, &shared);
    for (n, t) in &given {
        note.push_str(&format!("daten {n} {}\n", hex(&crypto::sha2::sha256(t.as_bytes()))));
    }
    if let Some(d) = arg(args, "--daten-nach") {
        let d = d.trim_end_matches(['/', '\\']);
        for (n, t) in &r.model.data {
            if let Err(e) = write_whole(&format!("{d}/{n}.json"), t.as_bytes()) {
                out(&format!("modeltool: {e}\n"));
                return 2;
            }
        }
    }
    if let Some(f) = arg(args, "--geo") {
        let g = geo_of(&r.model);
        let raw = g.raw();
        let tg = plat::time_us();
        let packed = Geo::pack(&raw);
        if let Err(e) = write_whole(f, &packed) {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
        let mut seen: Vec<&str> = Vec::new();
        for m in g.materials.iter().filter(|m| !m.texture.is_empty()) {
            if !seen.contains(&m.texture.as_str()) {
                seen.push(&m.texture);
                note.push_str(&format!("textur {}\n", m.texture));
            }
        }
        note.push_str(&format!("geo {}\ndreiecke {}\n", hex(&crypto::sha2::sha256(&raw)), g.triangles()));
        out(&format!("{file}: {} Teile, {} Dreiecke in {:.1} s (Skript {:.1} s, Geometrie {:.1} s); die Datei {:.1} MB in {:.1} s\n", g.parts.len(), g.triangles(), us as f64 / 1e6,
                     r.script_us as f64 / 1e6, r.host_us as f64 / 1e6, packed.len() as f64 / 1e6, (plat::time_us() - tg) as f64 / 1e6));
    } else {
        out(&format!("{file}: {} Daten in {:.1} s\n", r.model.data.len(), us as f64 / 1e6));
    }
    if let Some(f) = arg(args, "--gelesen") {
        if let Err(e) = write_whole(f, note.as_bytes()) {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
    }
    0
}
