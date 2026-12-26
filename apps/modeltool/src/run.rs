// run -- a script from source to a checked model: compile (an unknown name is an error before the run), run in
// a VM with limits, finish the parts (box UV in metres), measure them (geom's checks per part and for the whole
// model, the script's expectations, the budget) and write the report.  Errors carry the file, line and
// column, the source line with a caret and the calls, because an AI reads them and has to find the place;
// the warnings carry the same, and a failed rule of the script (model.expect_size, model.budget) names the line
// that states it.  The script is compiled once with the host's description (script::compile_api with
// host::api(), JFScript S3): the program, and the warnings of JFScript's language services from the same parse
// (a member a mesh or a vec does not have, a name of a namespace that is not there, a removed name, a division
// of two ints, a named argument a method of a mesh or a vec does not take).  The warnings are first the script's,
// then in the order they came those of the run: each module's language-service warnings when it is imported (the
// VM compiles it with the same description) and the host's (cx.warn: the script went on).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use geom::{Fnv, Mesh, Report, Vec3};
use script::{Limits, Status, Value, Vm, Warning};

use crate::host::{self, Model, ModelHost};
use crate::json::J;

/// the limits of a script: 64 MiB heap, 200 million steps
pub const LIMITS: Limits = Limits { heap: 64 << 20, stack: 100_000, depth: 500, fuel: 200_000_000, output: 256 << 10 };

/// an error of the compiler or the run
#[derive(Clone, Debug)]
pub struct Problem {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub message: String,
    /// "in name (file:line:col)", innermost first
    pub trace: Vec<String>,
}

/// what a run gives
pub struct Run {
    pub file: String,
    pub model: Model,
    pub problems: Vec<Problem>,
    /// the language services' warnings on the script, then in the order they came those on each module (at its
    /// import) and the host's (cx.warn); at most script::MAX_WARNINGS
    pub warnings: Vec<Warning>,
    /// how many more there were (not kept)
    pub warnings_dropped: u64,
    /// what the script printed
    pub output: String,
    /// (path, source) of the modules it imported
    pub imports: Vec<(String, String)>,
    pub params: Vec<(String, String)>,
    /// the cache key: SHA-256 (hex, 32 digits) of the tool's version, the script, the parameters and the modules
    pub key: String,
    pub fuel: u64,
    /// microseconds of everything but the host functions (compiling, the VM, finishing the parts), and of them
    pub script_us: u64,
    pub host_us: u64,
    /// (--bench) compiling (compile_api) and finishing the parts (UV, the cache key), both in script_us
    pub compile_us: u64,
    pub finish_us: u64,
    /// (--bench) the collector's runs, and the host's calls by name when run_script_with was asked for them
    pub collections: u32,
    pub prof: Option<host::Prof>,
    /// how many meshes the run made, and the most the script held at once (the others were freed)
    pub meshes: u64,
    pub meshes_peak: usize,
    /// (GAME2 before wave 5) the triangles of every mesh the run made, intermediate ones included (the limit of a run,
    /// host::ARENA_TRIANGLES)
    pub arena: usize,
}

impl Run {
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }
}

/// a parameter's text as a script value: int, float, true / false, else str
fn param_value(vm: &mut Vm, s: &str) -> Value {
    if let Ok(i) = s.parse::<i64>() {
        return Value::Int(i);
    }
    if let Ok(f) = s.parse::<f64>() {
        if f.is_finite() {
            return Value::Float(f);
        }
    }
    match s {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ => vm.new_str(s).unwrap_or(Value::Nil),
    }
}

/// (GAME2 quality round 2) The box UV of a part of a figure in the frame where its skeleton stands unturned (`place`:
/// the skeleton's placement in the world), as geom's Mesh::uv_box projects but there: in the world the projection's
/// axis follows each face's normal, so a turned figure got other seams and its parts other vertices (a pupil 120
/// vertices at 0 degrees, 106 at 28).  A face whose normal lies as near one axis as another (a sphere's, by its
/// symmetry) takes y, then x, then z, whatever the rounding of the turn says.  Corners of one point with the same
/// normal and UV are one vertex, points numbered again in the order of their first corner, as uv_box does; the
/// positions and normals stay the world's, bit for bit.
fn uv_box_in(m: &Mesh, s: f64, place: &geom::Affine) -> Mesh {
    const TIE: f64 = 1e-9;
    let back = crate::skinning::rigid_inverse(place);
    let inv = if s > 0.0 && s.is_finite() { 1.0 / s } else { 1.0 };
    let local: Vec<Vec3> = m.positions.iter().map(|&p| back.apply(p)).collect();
    let n = m.indices.len();
    let mut uvs: Vec<[f64; 2]> = Vec::with_capacity(n);
    let mut keys: Vec<([u64; 6], u32)> = Vec::with_capacity(n);
    for c in 0..n {
        let t = c / 3 * 3;
        let (a, b, d) = (local[m.indices[t] as usize], local[m.indices[t + 1] as usize], local[m.indices[t + 2] as usize]);
        let f = (b - a).cross(d - a).try_normalize().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let q = local[m.indices[c] as usize];
        let (ax, ay, az) = (geom::math::abs(f.x), geom::math::abs(f.y), geom::math::abs(f.z));
        let (u, v) = if ay + TIE >= ax && ay + TIE >= az {
            if f.y > 0.0 { (q.x, -q.z) } else { (q.x, q.z) }
        } else if ax + TIE >= az {
            if f.x > 0.0 { (-q.z, q.y) } else { (q.z, q.y) }
        } else if f.z > 0.0 {
            (q.x, q.y)
        } else {
            (-q.x, q.y)
        };
        let uv = [u * inv + 0.0, v * inv + 0.0];
        let nk = m.normals[m.indices[c] as usize].key();
        keys.push(([m.points[m.indices[c] as usize] as u64, nk[0], nk[1], nk[2], uv[0].to_bits(), uv[1].to_bits()], c as u32));
        uvs.push(uv);
    }
    // the vertices: one per distinct key, in the order of their first corner
    keys.sort_unstable();
    let mut firsts: Vec<(u32, usize)> = Vec::new();
    let mut group_of = alloc::vec![0usize; n];
    let mut k = 0;
    while k < keys.len() {
        let mut e = k;
        while e < keys.len() && keys[e].0 == keys[k].0 {
            e += 1;
        }
        let g = firsts.len();
        firsts.push((keys[k].1, g));
        for x in &keys[k..e] {
            group_of[x.1 as usize] = g;
        }
        k = e;
    }
    firsts.sort_unstable();
    let mut id = alloc::vec![0u32; firsts.len()];
    for (new, &(_, g)) in firsts.iter().enumerate() {
        id[g] = new as u32;
    }
    let corner = |x: &(u32, usize)| x.0 as usize;
    // the points again in the order of their first vertex
    let mut point_id: Vec<u32> = alloc::vec![u32::MAX; m.point_count()];
    let mut points = Vec::with_capacity(firsts.len());
    let mut next = 0u32;
    for x in &firsts {
        let old = m.points[m.indices[corner(x)] as usize] as usize;
        if point_id[old] == u32::MAX {
            point_id[old] = next;
            next += 1;
        }
        points.push(point_id[old]);
    }
    Mesh {
        positions: firsts.iter().map(|x| m.positions[m.indices[corner(x)] as usize].unsigned_zeros()).collect(),
        normals: firsts.iter().map(|x| m.normals[m.indices[corner(x)] as usize].unsigned_zeros()).collect(),
        uvs: firsts.iter().map(|x| uvs[corner(x)]).collect(),
        points,
        indices: (0..n).map(|c| id[group_of[c]]).collect(),
    }
}

/// (GAME2 wave 2c) a mesh's UV divided by a tile (metres per unit in u and v)
fn scale_uv(m: &Mesh, t: [f64; 2]) -> Mesh {
    let mut out = m.clone();
    if t != [1.0, 1.0] {
        for uv in out.uvs.iter_mut() {
            *uv = [uv[0] / t[0], uv[1] / t[1]];
        }
    }
    out
}

/// the text with CR LF line ends as LF
pub fn lf(s: &str) -> String {
    s.replace("\r\n", "\n")
}

/// the cache key of a script, its parameters and its modules
pub fn cache_key(src: &str, params: &[(String, String)], imports: &[(String, String)]) -> String {
    let mut text = String::new();
    // (2: the report has warnings and the rules' places since JFScript S1; 3: meshes and vectors are host objects
    // since S2, and the language services' warnings are in the report; 4: since S3 the warnings come from
    // compile_api, a module's at its import, with removed names and S3's texts; a report of before is built again)
    text.push_str("modeltool-key-4\n");
    text.push_str(crate::APP_VERSION);
    text.push('\n');
    text.push_str(rt::VERSION);
    // line ends as LF: a checkout with CRLF gives the same key
    text.push_str("\n--script\n");
    text.push_str(&lf(src));
    let mut p: Vec<&(String, String)> = params.iter().collect();
    p.sort();
    for (k, v) in p {
        text.push_str(&format!("\n--param {}={}", k, v));
    }
    for (path, s) in imports {
        text.push_str(&format!("\n--import {}\n", path));
        text.push_str(&lf(s));
    }
    let h = crypto::sha2::sha256(text.as_bytes());
    h[..16].iter().map(|b| format!("{:02x}", b)).collect()
}

/// `p` without "." and "..", "/" between the parts, the root ("/", "C:/") kept: the way JFScript normalises the
/// path of an import (its module.rs), so the two compare
pub fn normalize(p: &str) -> String {
    let p = p.replace('\\', "/");
    let b = p.as_bytes();
    let (root, rest) = if p.starts_with('/') {
        ("/", &p[1..])
    } else if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        if b.get(2) == Some(&b'/') { (&p[..3], &p[3..]) } else { (&p[..2], &p[2..]) }
    } else {
        ("", &p[..])
    };
    let mut parts: Vec<&str> = Vec::new();
    for c in rest.split('/') {
        match c {
            "" | "." => {}
            ".." => match parts.last() {
                Some(&l) if l != ".." => {
                    parts.pop();
                }
                _ if !root.is_empty() => {}
                _ => parts.push(".."),
            },
            c => parts.push(c),
        }
    }
    format!("{}{}", root, parts.join("/"))
}

/// the folder of a script, normalised ("" for a script in the working directory)
pub fn script_dir(file: &str) -> String {
    let f = normalize(file);
    match f.rfind('/') {
        Some(i) => String::from(&f[..i + 1]),
        None => String::new(),
    }
}

/// Whether a script in folder `dir` (script_dir) may import `path` (normalised by JFScript, relative to the
/// working directory): only files in its folder and below.  Err with the reason for the message.
pub fn import_allowed(dir: &str, path: &str) -> Result<(), String> {
    let p = normalize(path);
    let inside = if dir.is_empty() {
        let b = p.as_bytes();
        !(p.starts_with('/') || (b.len() >= 2 && b[1] == b':') || p == ".." || p.starts_with("../"))
    } else {
        p.len() > dir.len() && p.starts_with(dir)
    };
    if inside && !p.split('/').any(|c| c == "..") {
        Ok(())
    } else {
        Err(format!(
            "liegt außerhalb des Ordners des Skripts ({}); import liest nur Dateien in diesem Ordner und darunter",
            if dir.is_empty() { "." } else { dir.trim_end_matches('/') }
        ))
    }
}

/// (GAME2 wave 3b) The file in a script's folder that names folders beside it whose modules its scripts may import
/// too (a content folder that builds on a shared one: the town on the style sample's parts): one folder per line,
/// relative to the script's folder (`../stilprobe`), `#` starts a comment.  A folder that holds the script's folder
/// (one above it) is ignored: it would open everything beside the script.
pub const SHARED_FILE: &str = "importe.txt";

/// the root of a normalised path ("/", "C:/" or "")
fn root_of(p: &str) -> &str {
    let b = p.as_bytes();
    if p.starts_with('/') {
        "/"
    } else if b.len() >= 3 && b[1] == b':' && b[2] == b'/' {
        &p[..3]
    } else if b.len() >= 2 && b[1] == b':' {
        &p[..2]
    } else {
        ""
    }
}

/// (GAME2 wave 3b) the folders that SHARED_FILE's text `text` names for a script in folder `dir` (script_dir):
/// normalised, each ending in "/"; an absolute line, and one that leads above the working directory, to the script's
/// folder itself or to one above it, is left out
pub fn shared_dirs(dir: &str, text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let l = line.split('#').next().unwrap_or("").trim();
        // (relative to the script's folder: an absolute path is no line of the file)
        if l.is_empty() || !root_of(&l.replace('\\', "/")).is_empty() {
            continue;
        }
        let p = normalize(&format!("{dir}{l}"));
        let d = format!("{}/", p.trim_end_matches('/'));
        let ok = !p.is_empty() && root_of(&p) == root_of(dir) && !p.split('/').any(|c| c == "..") && !dir.starts_with(&d) && d.len() > root_of(&p).len() + 1;
        if ok && !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// (GAME2 wave 3b) whether a module `path` (normalised) that import_allowed refuses for a script in `dir` lies
/// beside the script's folder (not above it: no "..", the same root, its folder holds not the script's folder), so a
/// shared folder (SHARED_FILE) may hold it
fn beside(dir: &str, path: &str) -> bool {
    let p = normalize(path);
    let folder = match p.rfind('/') {
        Some(i) => &p[..i + 1],
        None => "",
    };
    root_of(&p) == root_of(dir) && !p.split('/').any(|c| c == "..") && !dir.starts_with(folder)
}

/// (GAME2 wave 3b) whether `path` (normalised) lies in one of the folders `shared` (shared_dirs)
pub fn in_shared(shared: &[String], path: &str) -> bool {
    let p = normalize(path);
    !p.split('/').any(|c| c == "..") && shared.iter().any(|s| p.len() > s.len() && p.starts_with(s.as_str()))
}

/// A module in the script's folder or below (paths come normalised and relative to the working directory;
/// import_allowed has refused any outside the folder): no link on the way from the folder to the file, so a link
/// inside it cannot lead out.  (GAME2 wave 3b) A module of a shared folder (SHARED_FILE) beside the script's: no
/// link on the way from the folder both lie in.
pub fn file_loader(dir: &str, path: &str) -> Result<String, String> {
    // (the browser has no file system and no links)
    #[cfg(not(target_arch = "wasm32"))]
    {
        // the folder the script's folder and the module share (the script's folder itself for its own modules)
        let mut base = dir;
        while !path.starts_with(base) {
            base = match base.trim_end_matches('/').rfind('/') {
                Some(i) => &base[..i + 1],
                None => "",
            };
        }
        let rest = path.strip_prefix(base).unwrap_or(path);
        let mut at = String::from(base);
        for part in rest.split('/') {
            at.push_str(part);
            if plat::fs::lstat(&at).is_some_and(|m| m.is_symlink()) {
                return Err(format!("{} ist eine Verknüpfung; import folgt keinen Verknüpfungen (sie könnten aus dem Ordner des Skripts führen)", at));
            }
            at.push('/');
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = dir;
    match plat::read_file(path) {
        // (Munster) a file of parts or a picture of a model made elsewhere: its bytes as characters (vorlage.rs)
        Some(b) if [crate::vorlage::ENDUNG, crate::vorlage::BILD, crate::vorlage::HAUT].iter().any(|e| path.ends_with(e)) => Ok(crate::vorlage::latin(&b)),
        Some(b) => String::from_utf8(b).map_err(|_| String::from("die Datei ist kein UTF-8")),
        None => Err(String::from("die Datei gibt es nicht")),
    }
}

/// Compile and run the script `src` (named `file` in messages) with its parameters; `loader` reads a module
/// for import(path) (the path relative to the script).  A module outside the script's folder is refused
/// before the loader sees it (import_allowed).
pub fn run_script(file: &str, src: &str, params: &[(String, String)], loader: &mut dyn FnMut(&str) -> Result<String, String>) -> Run {
    run_script_with(file, src, params, loader, false)
}

/// the problem of a script that added no part
pub const NOTHING_ADDED: &str = "Das Skript hat dem Modell nichts hinzugefügt: model.add(mesh, material) fehlt";

/// (GAME2 quality round) A file of fit rules (--regeln): a script that states model.allow, model.exempt and
/// model.expect_fit (and may build parts of its own, which are not used): its rules, or its problems with the
/// sources they point into.
pub fn run_rules(file: &str, src: &str, loader: &mut dyn FnMut(&str) -> Result<String, String>) -> Result<crate::fit::Rules, String> {
    run_rules_all(file, src, loader).map(|r| r.0)
}

/// (GAME2 quality round 2) run_rules with the motion check's rules too (model.motion_allow, joint_range,
/// expect_motion)
pub fn run_rules_all(file: &str, src: &str, loader: &mut dyn FnMut(&str) -> Result<String, String>) -> Result<(crate::fit::Rules, crate::motion::Rules), String> {
    let mut r = run_script(file, src, &[], loader);
    r.problems.retain(|p| p.message != NOTHING_ADDED);
    if r.problems.is_empty() {
        return Ok((core::mem::take(&mut r.model.fit), core::mem::take(&mut r.model.motion)));
    }
    let mut sources = alloc::vec![(String::from(file), String::from(src))];
    sources.extend(r.imports.iter().cloned());
    Err(r.problems.iter().map(|p| format_problem(p, &sources)).collect())
}

/// run_script; `prof`: the host counts its calls by name (Run::prof, for --bench)
pub fn run_script_with(file: &str, src: &str, params: &[(String, String)], loader: &mut dyn FnMut(&str) -> Result<String, String>, prof: bool) -> Run {
    run_script_given(file, src, params, loader, prof, &[])
}

/// (GAME2 before wave 5, S33) run_script_with the data model.read_data gives: (name, JSON)
pub fn run_script_given(file: &str, src: &str, params: &[(String, String)], loader: &mut dyn FnMut(&str) -> Result<String, String>, prof: bool, given: &[(String, String)]) -> Run {
    let t0 = plat::time_us();
    let mut run = Run {
        file: String::from(file),
        model: Model::default(),
        problems: Vec::new(),
        warnings: Vec::new(),
        warnings_dropped: 0,
        output: String::new(),
        imports: Vec::new(),
        params: params.to_vec(),
        key: String::new(),
        fuel: 0,
        script_us: 0,
        host_us: 0,
        compile_us: 0,
        finish_us: 0,
        collections: 0,
        prof: None,
        meshes: 0,
        meshes_peak: 0,
        arena: 0,
    };
    let api = host::api();
    // the program and the language services' warnings of one parse; its errors stop the run before it starts (an
    // unknown name, a named argument a function of the host does not take)
    let compiled = script::compile_api(file, src, &api);
    run.compile_us = plat::time_us().saturating_sub(t0);
    let (prog, mut warnings) = match compiled {
        Ok(c) => (c.program, c.warnings.into_iter().map(|d| Warning { file: d.file, line: d.line, col: d.col, msg: d.msg }).collect::<Vec<Warning>>()),
        Err(diags) => {
            for d in diags {
                let f = if d.file.is_empty() { String::from(file) } else { d.file };
                run.problems.push(Problem { file: f, line: d.line, col: d.col, message: d.msg, trace: Vec::new() });
            }
            run.key = cache_key(src, params, &[]);
            return run;
        }
    };
    let mut vm = Vm::new(&prog, LIMITS);
    if let Ok(m) = vm.new_map() {
        for (k, v) in params {
            let val = param_value(&mut vm, v);
            if let Ok(key) = vm.new_str(k) {
                let _ = vm.map_set(m, key, val);
            }
        }
        vm.set_global("params", m);
    }
    let dir = script_dir(file);
    // (GAME2 wave 3b) the folders the script's folder shares (SHARED_FILE), read when a module beside the folder
    // is imported, which import_allowed alone refuses
    let mut shared: Option<Vec<String>> = None;
    let mut guarded = |path: &str| -> Result<String, String> {
        if let Err(e) = import_allowed(&dir, path) {
            if !beside(&dir, path) {
                return Err(e);
            }
            let list = shared.get_or_insert_with(|| loader(&format!("{dir}{SHARED_FILE}")).map(|t| shared_dirs(&dir, &t)).unwrap_or_default());
            if !in_shared(list, path) {
                return Err(e);
            }
        }
        loader(path)
    };
    let mut host = ModelHost::new(&api, &mut guarded);
    host.given = given;
    if prof {
        host.prof = Some(host::Prof::default());
    }
    loop {
        match vm.run(&mut host, 10_000_000) {
            Status::Done(_) => break,
            Status::Yielded | Status::Paused(_) => continue,
            Status::Error(e) => {
                let f = if e.file.is_empty() { String::from(file) } else { e.file.clone() };
                let trace = e
                    .trace
                    .iter()
                    .map(|t| {
                        let tf = if t.file.is_empty() { file } else { t.file.as_str() };
                        let at = format!("{}:{}:{}", tf, t.line, t.col);
                        if t.func.is_empty() { format!("im Hauptprogramm ({})", at) } else { format!("in {} ({})", t.func, at) }
                    })
                    .collect();
                run.problems.push(Problem { file: f, line: e.line, col: e.col, message: e.msg, trace });
                break;
            }
        }
    }
    run.fuel = vm.call_fuel();
    run.collections = vm.collections();
    run.output = vm.take_output();
    run.host_us = host.host_us;
    run.prof = host.prof.take();
    run.imports = core::mem::take(&mut host.imports);
    run.model = core::mem::take(&mut host.model);
    (run.meshes, run.meshes_peak) = (host.made, host.peak);
    run.arena = host.arena;
    drop(host);
    // the script's warnings, then the run's up to the end or the error (each module's at its import, the host's),
    // at most script::MAX_WARNINGS together; the places of the rules; each with the file named as errors name it
    warnings.extend(vm.take_warnings());
    run.warnings_dropped = vm.warnings_dropped();
    if warnings.len() > script::MAX_WARNINGS {
        run.warnings_dropped += (warnings.len() - script::MAX_WARNINGS) as u64;
        warnings.truncate(script::MAX_WARNINGS);
    }
    run.warnings = warnings;
    for w in run.warnings.iter_mut().filter(|w| w.file.is_empty()) {
        w.file = String::from(file);
    }
    let rules = run.model.expects.iter_mut().map(|e| &mut e.at).chain(core::iter::once(&mut run.model.budget_at));
    // (GAME2 quality round) and the fit rules' places
    let fit = &mut run.model.fit;
    let fit_rules = fit.allows.iter_mut().map(|a| &mut a.at).chain(fit.exempts.iter_mut().map(|e| &mut e.at)).chain(fit.expect.iter_mut().map(|e| &mut e.at));
    for at in rules.chain(fit_rules).filter(|at| at.file.is_empty() && at.line > 0) {
        at.file = String::from(file);
    }
    if run.problems.is_empty() && run.model.parts.is_empty() {
        run.problems.push(Problem { file: String::from(file), line: 0, col: 0, message: String::from(NOTHING_ADDED), trace: Vec::new() });
    }
    // the parts' UV in metres where they ended up; (GAME2 wave 2c) a part with its own UV keeps it, a textured
    // material's tile divides it
    let tf = plat::time_us();
    let s = run.model.uv_scale;
    let tiles: Vec<Option<[f64; 2]>> = run.model.materials.iter().map(|m| m.texture.as_ref().map(|t| t.tile)).collect();
    // (GAME2 quality round 2) a part of a figure (named by a model.skin) projects in the frame of its skeleton
    let mut frames: Vec<Option<geom::Affine>> = alloc::vec![None; run.model.parts.len()];
    for r in &run.model.skins {
        let place = run.model.skeletons[r.skel].place;
        for i in host::parts_named(&run.model.parts, &r.parts).unwrap_or_default() {
            frames[i].get_or_insert(place);
        }
    }
    for (i, p) in run.model.parts.iter_mut().enumerate() {
        let uv_box = |m: &Mesh, s: f64| match &frames[i] {
            Some(place) => uv_box_in(m, s, place),
            None => m.uv_box(s),
        };
        p.mesh = match (tiles[p.material], p.own_uv) {
            (None, false) => uv_box(&p.mesh, s),
            (None, true) => scale_uv(&p.mesh, [s, s]),
            (Some(t), false) => scale_uv(&uv_box(&p.mesh, 1.0), t),
            (Some(t), true) => scale_uv(&p.mesh, t),
        };
    }
    // (GAME2 wave 2c) the skins, on the final meshes
    if run.problems.is_empty() {
        if let Err((at, msg)) = crate::skinning::apply(&mut run.model) {
            let f = if at.file.is_empty() { String::from(file) } else { at.file.clone() };
            run.problems.push(Problem { file: f, line: at.line, col: at.col, message: msg, trace: Vec::new() });
        }
    }
    run.key = cache_key(src, params, &run.imports);
    let end = plat::time_us();
    run.finish_us = end.saturating_sub(tf);
    run.script_us = end.saturating_sub(t0).saturating_sub(run.host_us);
    run
}

/// "file:line:col: KIND: message" (without a line: "file: KIND: message"), then the source line with a caret
/// under the column when `sources` has the file
fn format_place(kind: &str, file: &str, line: u32, col: u32, message: &str, sources: &[(String, String)]) -> String {
    let mut s = if line > 0 { format!("{}:{}:{}: {}: {}\n", file, line, col, kind, message) } else { format!("{}: {}: {}\n", file, kind, message) };
    if line > 0 {
        if let Some((_, src)) = sources.iter().find(|(f, _)| *f == file) {
            if let Some(text) = src.lines().nth(line as usize - 1) {
                let text = text.replace('\t', " ");
                let no = format!("{}", line);
                s.push_str(&format!("  {} | {}\n", no, text.trim_end()));
                let caret: String = core::iter::repeat_n(' ', (col as usize).saturating_sub(1)).collect();
                s.push_str(&format!("  {} | {}^\n", " ".repeat(no.len()), caret));
            }
        }
    }
    s
}

/// a problem as the console shows it: "file:line:col: Fehler: message", the source line with a caret, the calls
pub fn format_problem(p: &Problem, sources: &[(String, String)]) -> String {
    let mut s = format_place("Fehler", &p.file, p.line, p.col, &p.message, sources);
    for t in &p.trace {
        s.push_str(&format!("  {}\n", t));
    }
    s
}

/// how many warnings the console and the window show in full (the report has all)
pub const WARNINGS_SHOWN: usize = 10;

/// The warnings as the console shows them, each like an error ("file:line:col: Warnung: message", the source
/// line with a caret), at most WARNINGS_SHOWN; then one line with how many more there are.
pub fn format_warnings(run: &Run, sources: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<String> = run.warnings.iter().take(WARNINGS_SHOWN).map(|w| format_place("Warnung", &w.file, w.line, w.col, &w.msg, sources)).collect();
    let more = (run.warnings.len() - out.len()) as u64;
    let lost = run.warnings_dropped;
    if lost > 0 {
        out.push(format!("  ... und {} weitere Warnungen ({} im Bericht; {} nicht aufgehoben, höchstens {} je Lauf)\n", more + lost, more, lost, script::MAX_WARNINGS));
    } else if more > 0 {
        out.push(format!("  ... und {} weitere Warnungen (alle im Bericht)\n", more));
    }
    out
}

/// the measurements of a model
pub struct Analysis {
    /// the whole model (every part merged)
    pub whole: Report,
    pub parts: Vec<Report>,
    /// per expectation: met, the actual size
    pub expects: Vec<(bool, Vec3)>,
    pub within_budget: Option<bool>,
    /// FNV-1a over every part's mesh bits and material
    pub fingerprint: u64,
    pub check_us: u64,
}

impl Analysis {
    /// every check passed, every expectation met, within the budget
    pub fn ok(&self) -> bool {
        self.whole.ok() && self.parts.iter().all(|p| p.ok()) && self.expects.iter().all(|e| e.0) && self.within_budget != Some(false)
    }
}

/// measure a model
pub fn analyse(model: &Model) -> Analysis {
    let t0 = plat::time_us();
    let mut parts: Vec<Report> = model.parts.iter().map(|p| p.mesh.check()).collect();
    // (GAME2 wave 5) the sheets (model.sheet): open by intention, everything else holds for them too ((Munster) and more than two of
    // their triangles may meet at an edge: a model made elsewhere whose bodies touch)
    let sheet: Vec<bool> = model.parts.iter().map(|p| model.sheets.iter().any(|s| crate::fit::matches(s, &p.name, ""))).collect();
    for (r, _) in parts.iter_mut().zip(&sheet).filter(|(_, s)| **s) {
        (r.open_edges, r.nonmanifold_edges, r.nonmanifold_points, r.inverted_components) = (0, 0, 0, 0);
        if r.ok() {
            r.problem_at = None;
        }
    }
    let mut whole = if model.surfaces.is_empty() {
        let refs: Vec<&Mesh> = model.parts.iter().zip(&sheet).filter(|(_, s)| !**s).map(|(p, _)| &p.mesh).collect();
        Mesh::merge(&refs).unwrap_or_default().check()
    } else {
        // (GAME2 wave 2c) the parts of one surface welded into one; each of them reported with the whole surface's
        // closedness (its own open edges are the seams to the others)
        let mut grouped = alloc::vec![usize::MAX; model.parts.len()];
        let mut joined: Vec<Mesh> = Vec::new();
        for (g, names) in model.surfaces.iter().enumerate() {
            let ids: Vec<usize> = (0..model.parts.len()).filter(|&i| names.contains(&model.parts[i].name) && grouped[i] == usize::MAX).collect();
            for &i in &ids {
                grouped[i] = g;
            }
            let refs: Vec<&Mesh> = ids.iter().map(|&i| &model.parts[i].mesh).collect();
            joined.push(Mesh::merge(&refs).unwrap_or_default().weld(0.0));
        }
        let reports: Vec<Report> = joined.iter().map(|m| m.check()).collect();
        for (i, r) in parts.iter_mut().enumerate() {
            if let Some(g) = reports.get(grouped[i]) {
                r.open_edges = g.open_edges;
                r.nonmanifold_edges = g.nonmanifold_edges;
                r.flipped_edges = g.flipped_edges;
                r.nonmanifold_points = g.nonmanifold_points;
                r.inverted_components = g.inverted_components;
                r.components = g.components;
                r.euler = g.euler;
                r.volume = g.volume;
            }
        }
        let mut refs: Vec<&Mesh> = joined.iter().collect();
        refs.extend((0..model.parts.len()).filter(|&i| grouped[i] == usize::MAX && !sheet[i]).map(|i| &model.parts[i].mesh));
        Mesh::merge(&refs).unwrap_or_default().check()
    };
    for r in parts.iter().zip(&sheet).filter(|(_, s)| **s).map(|(r, _)| r) {
        whole.triangles += r.triangles;
        whole.nonmanifold_edges += r.nonmanifold_edges;
        whole.flipped_edges += r.flipped_edges;
        whole.degenerate += r.degenerate;
        whole.bad_normals += r.bad_normals;
        whole.bounds = match (whole.bounds, r.bounds) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        };
    }
    let size = whole.size();
    let expects = model
        .expects
        .iter()
        .map(|e| {
            let d = [size.x - e.size[0], size.y - e.size[1], size.z - e.size[2]];
            (d.iter().zip(&e.size).all(|(x, want)| want.is_nan() || geom::math::abs(*x) <= e.tolerance), size)
        })
        .collect();
    let mut h = Fnv::new();
    for p in &model.parts {
        h.u(p.mesh.fingerprint());
        h.u(p.material as u64);
    }
    Analysis {
        whole,
        parts,
        expects,
        within_budget: model.budget.map(|b| (model.parts.iter().map(|p| p.mesh.triangle_count() as u64).sum::<u64>()) <= b),
        fingerprint: h.0,
        check_us: plat::time_us().saturating_sub(t0),
    }
}

/// a German one-line summary of what failed, for the console and the report; the first finding about the surface
/// says where it lies first and in which part
pub fn findings(model: &Model, a: &Analysis) -> Vec<String> {
    let mut out = Vec::new();
    let w = &a.whole;
    let place = a.parts.iter().enumerate().find_map(|(i, r)| r.problem_at.map(|p| (i, p))).map(|(i, p)| {
        format!(", zuerst bei ({}, {}, {}) in Teil \"{}\"", geom::fnum(p.x), geom::fnum(p.y), geom::fnum(p.z), model.parts[i].name)
    });
    if w.open_edges > 0 {
        out.push(format!("nicht geschlossen: {} offene Kanten", w.open_edges));
    }
    if w.nonmanifold_edges > 0 {
        out.push(format!("{} Kanten mit mehr als zwei Dreiecken", w.nonmanifold_edges));
    }
    if w.flipped_edges > 0 {
        out.push(format!("Umlaufsinn uneinheitlich: {} Kanten mit zwei gleich laufenden Dreiecken", w.flipped_edges));
    }
    if w.nonmanifold_points > 0 {
        out.push(format!("{} Punkte, an denen sich Teile nur berühren", w.nonmanifold_points));
    }
    if w.inverted_components > 0 {
        out.push(format!("{} geschlossene Teile stehen innen nach außen (Normalen nach innen)", w.inverted_components));
    }
    if w.degenerate > 0 {
        out.push(format!("{} entartete Dreiecke (ohne Fläche)", w.degenerate));
    }
    if w.bad_normals > 0 {
        out.push(format!("{} Normalen falsch (nicht Länge 1 oder gegen die Fläche)", w.bad_normals));
    }
    if let (Some(first), Some(p)) = (out.first_mut(), place) {
        first.push_str(&p);
    }
    for (i, p) in a.parts.iter().enumerate() {
        if !p.ok() && w.ok() {
            out.push(format!("Teil {} ({}) besteht die Prüfungen nicht", i + 1, model.parts[i].name));
        }
    }
    for (e, (ok, size)) in model.expects.iter().zip(&a.expects) {
        if !ok {
            let want = |v: f64| if v.is_nan() { String::from("beliebig") } else { geom::fnum(v) };
            out.push(format!(
                "{}Maße {} x {} x {} m erwartet (Toleranz {}), sind {} x {} x {} m",
                rule_at(&e.at), want(e.size[0]), want(e.size[1]), want(e.size[2]), geom::fnum(e.tolerance),
                geom::fnum(size.x), geom::fnum(size.y), geom::fnum(size.z)
            ));
        }
    }
    if a.within_budget == Some(false) {
        out.push(format!("{}über dem Budget: {} Dreiecke, erlaubt {}", rule_at(&model.budget_at), w.triangles, model.budget.unwrap_or(0)));
    }
    out
}

/// "haus.jfs:71: " before a finding about a rule of the script (nothing when its place is not known)
fn rule_at(at: &script::Position) -> String {
    if at.line > 0 { format!("{}: ", host::place(at)) } else { String::new() }
}

/// "#rrggbb" of an sRGB colour
pub fn hex(c: [f64; 3]) -> String {
    let b = |v: f64| (geom::math::floor(v.clamp(0.0, 1.0) * 255.0 + 0.5)) as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

/// a geom report as JSON
pub fn report_json(r: &Report) -> J {
    let b = r.bounds.unwrap_or(geom::Aabb::point(Vec3::ZERO));
    J::obj(alloc::vec![
        ("ok", J::Bool(r.ok())),
        ("closed", J::Bool(r.closed())),
        ("outward", J::Bool(r.outward())),
        ("vertices", J::Int(r.vertices as i64)),
        ("triangles", J::Int(r.triangles as i64)),
        ("min", J::vec3(b.min)),
        ("max", J::vec3(b.max)),
        ("size", J::vec3(r.size())),
        ("area", J::Num(r.area)),
        ("volume", J::Num(r.volume)),
        ("components", J::Int(r.components as i64)),
        ("euler", J::Int(r.euler)),
        ("open_edges", J::Int(r.open_edges as i64)),
        ("nonmanifold_edges", J::Int(r.nonmanifold_edges as i64)),
        ("flipped_edges", J::Int(r.flipped_edges as i64)),
        ("nonmanifold_points", J::Int(r.nonmanifold_points as i64)),
        ("inverted_components", J::Int(r.inverted_components as i64)),
        ("degenerate", J::Int(r.degenerate as i64)),
        ("bad_normals", J::Int(r.bad_normals as i64)),
    ])
}

/// what the report adds when images and files were written
pub struct Outputs {
    pub files: J,
    pub views: J,
}

/// The report: the part every run of the same script gives (tool, key, script, ok, errors, warnings, findings,
/// params, model, checks, parts, the rules with their places and results, materials, output, imports,
/// fingerprint) and, when given, the files, the views and the timing, each on one line at the end.
pub fn report(run: &Run, a: Option<&Analysis>, outputs: Option<&Outputs>, timing: Option<J>) -> J {
    let mut f: Vec<(&str, J)> = Vec::new();
    f.push(("tool", J::Str(format!("modeltool {}", crate::APP_VERSION))));
    f.push(("script", J::str(&run.file)));
    f.push(("key", J::str(&run.key)));
    let ok = run.ok() && a.is_some_and(|a| a.ok());
    f.push(("ok", J::Bool(ok)));
    let errors: Vec<J> = run
        .problems
        .iter()
        .map(|p| {
            J::obj(alloc::vec![
                ("file", J::str(&p.file)),
                ("line", J::Int(p.line as i64)),
                ("col", J::Int(p.col as i64)),
                ("message", J::str(&p.message)),
                ("trace", J::Arr(p.trace.iter().map(|t| J::str(t)).collect())),
            ])
            .compact()
        })
        .collect();
    f.push(("errors", J::Arr(errors)));
    let warnings: Vec<J> = run
        .warnings
        .iter()
        .map(|w| {
            J::obj(alloc::vec![("file", J::str(&w.file)), ("line", J::Int(w.line as i64)), ("col", J::Int(w.col as i64)), ("message", J::str(&w.msg))]).compact()
        })
        .collect();
    f.push(("warnings", J::Arr(warnings)));
    if run.warnings_dropped > 0 {
        f.push(("warnings_dropped", J::Int(run.warnings_dropped as i64)));
    }
    let fnd = a.map(|a| findings(&run.model, a)).unwrap_or_default();
    f.push(("findings", J::Arr(fnd.iter().map(|s| J::str(s)).collect())));
    f.push(("params", J::Obj(run.params.iter().map(|(k, v)| (k.clone(), J::str(v))).collect())));
    if let Some(a) = a {
        let m = &run.model;
        let w = &a.whole;
        let b = w.bounds.unwrap_or(geom::Aabb::point(Vec3::ZERO));
        f.push((
            "model",
            J::obj(alloc::vec![
                ("name", J::str(&m.name)),
                ("parts", J::Int(m.parts.len() as i64)),
                ("materials", J::Int(m.materials.len() as i64)),
                ("vertices", J::Int(w.vertices as i64)),
                ("triangles", J::Int(w.triangles as i64)),
                ("budget", m.budget.map_or(J::Null, |b| J::Int(b as i64))),
                ("within_budget", a.within_budget.map_or(J::Null, J::Bool)),
                ("min", J::vec3(b.min)),
                ("max", J::vec3(b.max)),
                ("size", J::vec3(w.size())),
                ("center", J::vec3(b.center())),
                ("area", J::Num(w.area)),
                ("volume", J::Num(w.volume)),
                ("uv_scale", J::Num(m.uv_scale)),
            ]),
        ));
        f.push(("checks", report_json(w)));
        let parts: Vec<J> = m
            .parts
            .iter()
            .zip(&a.parts)
            .map(|(p, r)| {
                let b = r.bounds.unwrap_or(geom::Aabb::point(Vec3::ZERO));
                let mut fields = alloc::vec![
                    ("name", J::str(&p.name)),
                    ("material", J::str(&m.materials[p.material].name)),
                    ("ok", J::Bool(r.ok())),
                    ("closed", J::Bool(r.closed())),
                    ("outward", J::Bool(r.outward())),
                    ("triangles", J::Int(r.triangles as i64)),
                    ("vertices", J::Int(r.vertices as i64)),
                    ("min", J::vec3(b.min)),
                    ("size", J::vec3(r.size())),
                    ("area", J::Num(r.area)),
                    ("volume", J::Num(r.volume)),
                    ("degenerate", J::Int(r.degenerate as i64)),
                ];
                // (GAME2 wave 2c) a skinned part: its skeleton, the most joints of a vertex, a fingerprint of its weights
                if let Some(s) = &p.skin {
                    let most = s.weights.weights.iter().map(|w| w.iter().filter(|x| **x > 0.0).count()).max().unwrap_or(0);
                    fields.push(("skin", J::obj(alloc::vec![("skeleton", J::Int(s.skel as i64)), ("influences", J::Int(most as i64)), ("weights", J::Str(format!("{:016x}", s.weights.fingerprint())))])));
                }
                J::obj(fields).compact()
            })
            .collect();
        f.push(("parts", J::Arr(parts)));
        // the rules of the script, each with where it states it: the sizes, then the budget
        let mut expects: Vec<J> = m
            .expects
            .iter()
            .zip(&a.expects)
            .map(|(e, (ok, size))| {
                J::obj(alloc::vec![
                    ("rule", J::str("size")),
                    ("file", J::str(&e.at.file)),
                    ("line", J::Int(e.at.line as i64)),
                    ("expected", J::nums(&e.size)),
                    ("actual", J::vec3(*size)),
                    ("tolerance", J::Num(e.tolerance)),
                    ("ok", J::Bool(*ok)),
                ])
                .compact()
            })
            .collect();
        if let (Some(b), Some(ok)) = (m.budget, a.within_budget) {
            expects.push(
                J::obj(alloc::vec![
                    ("rule", J::str("budget")),
                    ("file", J::str(&m.budget_at.file)),
                    ("line", J::Int(m.budget_at.line as i64)),
                    ("expected", J::Int(b as i64)),
                    ("actual", J::Int(w.triangles as i64)),
                    ("ok", J::Bool(ok)),
                ])
                .compact(),
            );
        }
        f.push(("expect", J::Arr(expects)));
        let mats: Vec<J> = m
            .materials
            .iter()
            .map(|x| {
                let mut fields = alloc::vec![
                    ("name", J::str(&x.name)),
                    ("color", J::Str(hex(x.color))),
                    ("roughness", J::Num(x.roughness)),
                    ("metallic", J::Num(x.metallic)),
                ];
                // (GAME2 wave 2c) a generated texture, an opacity
                if let Some(t) = &x.texture {
                    fields.push(("texture", J::str(&t.kind)));
                    fields.push(("tile", J::nums(&t.tile)));
                }
                if x.alpha < 1.0 {
                    fields.push(("alpha", J::Num(x.alpha)));
                }
                J::obj(fields).compact()
            })
            .collect();
        f.push(("materials", J::Arr(mats)));
        f.push(("fingerprint", J::Str(format!("{:016x}", a.fingerprint))));
    }
    f.push(("output", J::str(&run.output)));
    let imports: Vec<J> = run
        .imports
        .iter()
        .map(|(p, s)| {
            let h = crypto::sha2::sha256(lf(s).as_bytes());
            J::obj(alloc::vec![("path", J::str(p)), ("sha256", J::Str(h.iter().map(|b| format!("{:02x}", b)).collect()))]).compact()
        })
        .collect();
    f.push(("imports", J::Arr(imports)));
    if let Some(o) = outputs {
        f.push(("files", o.files.clone().compact()));
        f.push(("views", o.views.clone().compact()));
    }
    if let Some(t) = timing {
        f.push(("timing", t.compact()));
    }
    J::obj(f)
}

/// the report's lines without those that change between runs and options ("files", "views", "timing") and
/// without "key" (JFLib's version is in it: every release changes it), trailing commas dropped: what selftest
/// compares
pub fn stable_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !["key", "files", "views", "timing"].iter().any(|k| l.starts_with(&format!("  \"{k}\""))))
        .map(|l| l.trim_end().trim_end_matches(',').to_string())
        .collect()
}
