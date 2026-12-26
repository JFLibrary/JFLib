// selftest_vorrat -- (GAME2 before wave 5, S33) group "vorrat": the stages of a bake (README, "Der Vorrat") against the bake in one
// run
//
//   kennung    the marks of the stages (build.rs): four different ones, and the lists behind them hold what decides a result (the
//              host's functions, lib/geom and JFScript behind a script's run; the levels, the collision and the cells' file
//              behind a cell) and not more than they should: a cell's bake reaches no script and no renderer
//   daten      model.write_data and read_data: every number comes back with its bits and its kind, maps in their order
//   geo        the file between script and cell: written and read back the same; cut short and with flipped bytes refused,
//              never a panic
//   wieder     bevels and Boolean operations made again in one run (again.rs) against the same made alone in a run of their own:
//              the same bits, the same spending; others that differ in one thing (the radius, the segments, the axis, the
//              operation, the order of the bodies, a body moved by an ulp) are not taken for them
//   welt       two scenes (the style sample, a house of the town) as pieces put together (geo, geotex, zellstufe, weltbau)
//              against the same scenes baked into one world one after the other (cellbake, --anhaengen): every file byte for
//              byte; put together again over itself nothing is written; in the other order, and with a third piece that is gone
//              again, the files are the ones of that order, nothing of the third left
//
// Not in the browser (BC7 on threads, a folder of its own).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cellbake::{BakeOptions, Base, Sources, bake_doc_with};
use crate::geodatei::Geo;
use crate::selftest::Ctx;

pub fn vorrat(c: &mut Ctx) {
    kennung(c);
    daten(c);
    geo(c);
    wieder(c);
    welt(c);
}

fn wieder(c: &mut Ctx) {
    let mut none = |p: &str| Err(format!("kein Modul {p}"));
    let a = "geom.box(1.0, 0.5, 0.25)";
    let b = "geom.box(0.5, 1.0, 0.5).move([0.25, 0.25, 0.125])";
    let mut ops: Vec<String> = ["bevel(0.02)", "bevel(0.03)", "bevel(0.02, 3)", "bevel(0.02, 3, \"x\")", "bevel(0.02, 3, \"y\")"].iter().map(|o| format!("{a}.{o}")).collect();
    ops.extend(["difference", "union", "intersection"].iter().flat_map(|f| [format!("geom.{f}({a}, {b})"), format!("geom.{f}({b}, {a})")]));
    ops.push(format!("{a}.move([0.0, 0.0, 1e-17]).bevel(0.02)"));
    ops.push(format!("{a}.move([0.0, 0.0, 0.25]).bevel(0.02)"));
    ops.push(format!("geom.difference({a}, {b}.move([1.2e-16, 0, 0]))"));
    // (a body with cells of its own, moved and turned: the long way, also the second time)
    ops.push(format!("geom.difference({a}, {b}).rotate_y(30).bevel(0.01)").replace(".bevel(0.01)", ""));
    ops.push(format!("geom.intersection(geom.difference({a}, {b}).rotate_y(30), {a})"));
    let line = |k: usize, o: &str| format!("model.add({o}, name: \"t{k}\")\n");
    // every one three times, the others between
    let n = ops.len();
    let all: String = (0..3 * n).map(|k| line(k, &ops[k % n])).collect();
    let r = crate::run::run_script("wieder.jfs", &all, &[], &mut none);
    c.check(r.ok() && r.model.parts.len() == 3 * n, || format!("wieder: {} Teile, {:?}", r.model.parts.len(), r.problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>()));
    // (a run's budget: the second time costs what the first did)
    let mut fuel = |times: usize| {
        let src: String = (0..times * n).map(|k| line(k, &ops[k % n])).collect();
        crate::run::run_script("zehrung.jfs", &src, &[], &mut none).fuel
    };
    let (f0, f1, f2) = (fuel(0), fuel(1), fuel(2));
    c.check(f1 > f0 && f2 - f1 == f1 - f0, || format!("die Zehrung: {f0} ohne, {f1} einmal, {f2} zweimal"));
    let bits = |m: &geom::Mesh| -> Vec<u64> {
        let v = |p: &geom::Vec3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
        m.positions.iter().flat_map(v).chain(m.normals.iter().flat_map(v)).chain(m.uvs.iter().flatten().map(|x| x.to_bits())).chain(m.points.iter().chain(&m.indices).map(|&i| i as u64)).collect()
    };
    for (k, o) in ops.iter().enumerate() {
        let one = crate::run::run_script("allein.jfs", &line(0, o), &[], &mut none);
        let Some(want) = one.model.parts.first().map(|p| bits(&p.mesh)) else {
            c.check(false, || format!("{o}: kein Teil"));
            continue;
        };
        for j in 0..3 {
            c.check(r.model.parts.get(k + j * n).is_some_and(|p| bits(&p.mesh) == want), || format!("{o}: das {}. Mal in einem Lauf ist es ein anderer Körper als allein", j + 1));
        }
    }
}

fn kennung(c: &mut Ctx) {
    let k = crate::kennung::STUFEN;
    for (i, a) in k.iter().enumerate() {
        c.check(a.1.len() == 32 && a.1.bytes().all(|b| b.is_ascii_hexdigit()), || format!("die Kennung von {}: {}", a.0, a.1));
        c.check(k[..i].iter().all(|b| b.1 != a.1), || format!("{} hat die Kennung einer anderen Stufe", a.0));
    }
    let has = |s: &str, list: usize, names: &[&str]| -> Vec<String> {
        let Some(x) = k.iter().find(|x| x.0 == s) else { return alloc::vec![String::from("die Stufe")] };
        let l: Vec<&str> = (if list == 0 { x.2 } else { x.3 }).split(' ').collect();
        names.iter().filter(|n| !l.contains(n)).map(|n| String::from(*n)).collect()
    };
    for (s, list, names) in [
        ("skript", 0usize, &["geo.rs", "host.rs", "host/lettering.rs", "host/cage.rs", "run.rs", "skinning.rs"][..]),
        // (game:teil: the files of a cell alone, geom.parts reads a model's parts from one)
        ("skript", 1, &["geom", "script", "text", "text_shape", "rt", "game:teil"][..]),
        ("textur", 0, &["geotex.rs", "texgen.rs", "texgen_pflanzen.rs", "texkern.rs", "export_rich.rs", "bild.rs"][..]),
        ("textur", 1, &["img_dds", "render3d:teil", "gltf", "img_png"][..]),
        ("zelle", 0, &["zellstufe.rs", "zellkern.rs", "stufenkern.rs", "umgebung.rs", "fitgeom.rs", "geodatei.rs"][..]),
        ("zelle", 1, &["geom", "game:teil", "physics", "compress", "gltf:teil"][..]),
        ("glb", 0, &["host.rs", "run.rs", "export_rich.rs", "texgen.rs"][..]),
    ] {
        let missing = has(s, list, names);
        c.check(missing.is_empty(), || format!("hinter der Kennung von {s} fehlt {}", missing.join(", ")));
    }
    // (what must not be there: a change of the renderer or of a script's host is no change of a cell's bake, and the other way round)
    for (s, list, names) in [("zelle", 0usize, &["host.rs", "run.rs", "cellbake.rs", "render.rs"][..]), ("zelle", 1, &["render3d", "gpu", "ui", "script"][..]), ("skript", 0, &["zellkern.rs", "stufenkern.rs", "cellbake.rs", "render.rs"][..]),
                             ("skript", 1, &["render3d", "gpu", "ui", "game", "physics"][..]), ("textur", 1, &["game", "physics", "gpu", "ui"][..])] {
        let there = names.len() - has(s, list, names).len();
        c.check(there == 0, || format!("hinter der Kennung von {s} steht zu viel ({there} von {})", names.join(", ")));
    }
}

fn daten(c: &mut Ctx) {
    let mut none = |p: &str| Err(format!("kein Modul {p}"));
    let src = "let x = [0.1, 1.0, 3, -0.0, 1e-9, 1.0 / 3.0, 123456789.123456789, -5, 2.5e300, 1e16, 100000000000000000000.0, nil, true, \"ä\\\"b\"]\n\
               model.write_data(\"a\", {z: x, y: {k: 1, j: 2.0}, \"mit leer\": []})\n\
               model.write_data(\"b-2\", math.pi)\n";
    let r = crate::run::run_script("schreiben.jfs", src, &[], &mut none);
    let only = r.problems.iter().all(|p| p.message == crate::run::NOTHING_ADDED);
    c.check(only && r.model.data.len() == 2, || format!("write_data: {:?}", r.problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>()));
    // read back, every value against the one it was: the same kind, the same bits (== of two floats, 1 / -0.0 for the zero's sign)
    let src2 = "let a = model.read_data(\"a\")\nlet x = [0.1, 1.0, 3, -0.0, 1e-9, 1.0 / 3.0, 123456789.123456789, -5, 2.5e300, 1e16, 100000000000000000000.0, nil, true, \"ä\\\"b\"]\n\
                assert(len(a.z) == len(x), \"Länge\")\n\
                for i in 0..len(x) { assert(type(a.z[i]) == type(x[i]) && a.z[i] == x[i], \"Wert ${i}: ${a.z[i]} ${type(a.z[i])}\") }\n\
                assert(str(a.z[3]) == str(x[3]), \"das Vorzeichen der Null\")\n\
                assert(str(a.keys()) == str([\"z\", \"y\", \"mit leer\"]) && str(a.y.keys()) == str([\"k\", \"j\"]), \"die Reihenfolge ${a.keys()}\")\n\
                assert(model.read_data(\"b-2\") == math.pi, \"pi\")\n\
                model.add(geom.box(1, 1, 1))\n";
    let r2 = crate::run::run_script_given("lesen.jfs", src2, &[], &mut none, false, &r.model.data);
    c.check(r2.ok(), || format!("read_data: {}", r2.problems.first().map(|p| p.message.clone()).unwrap_or_default()));
    // random numbers, as many as a cell's order has
    let mut rng = crate::selftest::Rng::new(33);
    let n = c.n(20000);
    let mut list = String::from("[");
    let mut want: Vec<f64> = Vec::new();
    for i in 0..n {
        let v = f64::from_bits(rng.next_u64());
        let v = if v.is_finite() { v } else { rng.range(-1000.0, 1000.0) };
        want.push(v);
        list.push_str(&format!("{}{v:e}", if i > 0 { "," } else { "" }));
    }
    list.push(']');
    let given = [(String::from("z"), list)];
    let r3 = crate::run::run_script_given("zahlen.jfs", "model.write_data(\"w\", model.read_data(\"z\"))\n", &[], &mut none, false, &given);
    let back: Vec<f64> = r3.model.data.first().map(|d| d.1.trim_matches(['[', ']']).split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    c.check(back.len() == n && back.iter().zip(&want).all(|(a, b)| a.to_bits() == b.to_bits()), || format!("{n} Zahlen durch die Datei: {} zurück, nicht dieselben", back.len()));
    for (src, what) in [("model.write_data(\"A\", 1)\n", "name"), ("model.write_data(\"a\", 1)\nmodel.write_data(\"a\", 2)\n", "schon geschrieben"), ("model.read_data(\"fehlt\")\n", "keine Daten"), ("model.write_data(\"a\", geom.box(1, 1, 1))\n", "json")] {
        let r = crate::run::run_script("falsch.jfs", src, &[], &mut none);
        c.check(r.problems.first().is_some_and(|p| p.message.contains(what)), || format!("{src:?}: {:?}", r.problems.first().map(|p| p.message.clone())));
    }
}

/// the built-in scenes of the group: the style sample, a house of the town's grammar, a tree
fn szenen() -> Vec<(&'static str, &'static str, Vec<(String, String)>)> {
    let mut v = Vec::new();
    if let Some(s) = crate::stilprobe::ASSETS.iter().find(|a| a.0 == "strassenecke.jfs") {
        v.push((s.0, s.1, Vec::new()));
    }
    v.push((crate::stadt::HAUS.0, crate::stadt::HAUS.1, Vec::new()));
    // (colours no nine decimals say, no texture: the other writer of a glTF)
    v.push(("farben.jfs", "model.material(\"a\", {color: [0.1234567891, 0.2, 0.3], roughness: 0.123456789123, metallic: 0.3})\nmodel.add(geom.box(1, 2, 3), \"a\", \"kiste\")\nmodel.add(geom.sphere(1, 24).move(3, 0, 0), \"rot\", \"kugel\")\n", Vec::new()));
    if let Some(s) = crate::pflanzen::MODELLE.iter().find(|m| m.0.ends_with("apfel.jfs")) {
        v.push((s.0, s.1, Vec::new()));
    }
    v
}

fn loader(p: &str) -> Result<String, String> {
    crate::stilprobe::loader(p).or_else(|_| crate::stadt::loader(p))
}

fn geo(c: &mut Ctx) {
    let mut l = loader;
    let (name, src, params) = szenen().swap_remove(1);
    let r = crate::run::run_script(name, src, &params, &mut l);
    c.check(r.ok(), || format!("{name}: {}", r.problems.first().map(|p| p.message.clone()).unwrap_or_default()));
    let g = crate::geo::geo_of(&r.model);
    let file = Geo::pack(&g.raw());
    c.check(Geo::decode(&file).as_ref() == Ok(&g), || String::from(".geo: anders gelesen als geschrieben"));
    c.check(Geo::pack(&crate::geo::geo_of(&r.model).raw()) == file, || String::from(".geo: zweimal geschrieben, zwei Dateien"));
    let mut rng = crate::selftest::Rng::new(5);
    for _ in 0..c.n(300) {
        let cut = rng.int(0, file.len() - 1);
        c.check(Geo::decode(&file[..cut]).is_err(), || format!(".geo: bei {cut} abgeschnitten und doch gelesen"));
        // (a flipped byte may hit a float and read: it only must not panic)
        let mut b = file.clone();
        let at = rng.int(0, b.len() - 1);
        b[at] ^= 1 << rng.int(0, 7);
        let _ = Geo::decode(&b);
    }
}

/// a folder's files by path
fn files(dir: &str) -> BTreeMap<String, Vec<u8>> {
    let mut m = BTreeMap::new();
    for sub in ["", "cells/", "tex/"] {
        let mut names = Vec::new();
        plat::dir_list(&format!("{dir}/{}", sub.trim_end_matches('/')), &mut |n, d, _| {
            if !d {
                names.push(String::from(n));
            }
        });
        for n in names {
            if let Some(b) = plat::read_file(&format!("{dir}/{sub}{n}")) {
                m.insert(format!("{sub}{n}"), b);
            }
        }
    }
    m
}

/// the scenes baked one after the other into the folder `dir` as modeltool --zellen --anhaengen does
fn nacheinander(dir: &str, docs: &[&gltf::Document], o: &[BakeOptions]) -> Result<(), String> {
    for (doc, o) in docs.iter().zip(o) {
        let mut read = |n: &str| plat::read_file(&format!("{dir}/{}", game::cellfile::texture_path(n)));
        let sources = plat::read_file(&format!("{dir}/{}", crate::cellbake::SOURCES_FILE)).map(|b| Sources::decode(&b)).unwrap_or_default();
        let base = match plat::read_file(&format!("{dir}/world.pack")) {
            Some(b) => Some(Base { pack: game::cellfile::Pack::decode(&b).map_err(|e| format!("{e}"))?, texture: &mut read, sources }),
            None => None,
        };
        bake_doc_with(doc, &[], o, base)?.write(dir)?;
    }
    Ok(())
}

/// the group's own folder with everything in it deleted
pub(crate) fn weg(dir: &str) {
    let mut names = Vec::new();
    plat::dir_list(dir, &mut |n, d, _| names.push((String::from(n), d)));
    for (n, d) in names {
        let p = format!("{dir}/{n}");
        if d { weg(&p) } else { let _ = plat::delete(&p); }
    }
    let _ = plat::delete(dir);
}

fn welt(c: &mut Ctx) {
    let Some(tmp) = plat::temp_dir() else {
        crate::out("SKIP vorrat: kein Ordner für Dateien\n");
        return;
    };
    let dir = format!("{}/modeltool-vorrat-{}", tmp.replace('\\', "/").trim_end_matches('/'), plat::time_us());
    if !c.check(plat::mkdir(&dir), || format!("mkdir {dir}")) {
        return;
    }
    if let Err(e) = welt_in(c, &dir) {
        c.check(false, || format!("welt: {e}"));
    }
    weg(&dir);
}

fn welt_in(c: &mut Ctx, dir: &str) -> Result<(), String> {
    let tex = 64usize;
    let args: Vec<Vec<String>> = ["--eine-zelle 0,0 --stufen --zusammen 16", "--eine-zelle 1,0 --stufen --zusammen 16 --grenzen-offen", "--eine-zelle 0,1", "--eine-zelle -1,1 --stufen"].iter().map(|a| a.split(' ').map(String::from).collect()).collect();
    let (mut docs, mut pieces, mut opts) = (Vec::new(), Vec::new(), Vec::new());
    for ((name, src, params), a) in szenen().into_iter().zip(&args) {
        let mut l = loader;
        let (doc, _) = crate::cellbake::script_doc_out(name, src, &params, &mut l, tex)?;
        let o = crate::zellkern::options(a)?;
        // the stages: the run's file, its textures, the piece
        let mut l = loader;
        let r = crate::run::run_script(name, src, &params, &mut l);
        let g = crate::geo::geo_of(&r.model);
        let n = pieces.len();
        crate::geodatei::write_whole(&format!("{dir}/{n}.geo"), &Geo::pack(&g.raw()))?;
        let mut liste = String::new();
        let mut specs: Vec<String> = Vec::new();
        for m in g.materials.iter().filter(|m| !m.texture.is_empty()) {
            if specs.contains(&m.texture) {
                continue;
            }
            specs.push(m.texture.clone());
            let spec = crate::texgen::TexSpec::parse(&m.texture).ok_or_else(|| format!("{}: kein Schlüssel {}", m.name, m.texture))?;
            c.check(spec.key() == m.texture, || format!("TexSpec::parse: {}", m.texture));
            let ort = format!("{dir}/t{n}_{}", specs.len());
            let (d, f) = crate::geotex::make(&spec, tex, Some(img_dds::BCQ_NORMAL))?;
            c.check(crate::geodatei::TexDatei::decode(&d.encode()).as_ref() == Ok(&d), || String::from("textur.txt: anders gelesen als geschrieben"));
            for (k, b) in crate::geodatei::KARTEN.iter().zip(&f) {
                crate::geodatei::write_whole(&format!("{ort}.{k}.ktx2"), b)?;
            }
            crate::geodatei::write_whole(&format!("{ort}.txt"), d.encode().as_bytes())?;
            liste.push_str(&format!("{ort}\t{}\n", m.texture));
        }
        crate::geodatei::write_whole(&format!("{dir}/{n}.liste"), liste.as_bytes())?;
        // (the document the cell stage makes is the one the glTF gives, but for the texels and the figure's parts)
        let (d2, images) = crate::zellstufe::document(g, &crate::zellstufe::texturliste(&liste)?)?;
        c.check(d2.materials == doc.materials && d2.textures.len() == doc.textures.len() && images.len() == doc.images.len(), || format!("{name}: andere Materialien als im glTF"));
        let prims = |d: &gltf::Document| -> Vec<(String, gltf::Primitive)> { d.instances(None).iter().filter(|i| d.skin_of(i.node).is_none()).map(|i| (d.nodes[i.node].name.clone(), d.meshes[i.mesh].primitives[i.primitive].clone())).collect() };
        c.check(prims(&d2) == prims(&doc), || format!("{name}: andere Teile als im glTF"));
        let piece = format!("{dir}/teil{n}");
        let mut a2: Vec<String> = alloc::vec![String::from("--geo"), format!("{dir}/{n}.geo"), String::from("--texturliste"), format!("{dir}/{n}.liste")];
        a2.extend(a.iter().cloned());
        c.check(crate::zellstufe::command(&piece, &a2) == 0, || format!("{name}: --zellteil"));
        docs.push(doc);
        pieces.push(piece);
        opts.push(o);
    }
    let fuegen = |ziel: &str, order: &[usize]| -> i32 {
        let l: String = order.iter().map(|&k| format!("{}\n", pieces[k])).collect();
        let _ = crate::geodatei::write_whole(&format!("{dir}/liste"), l.as_bytes());
        crate::weltbau::command(&format!("{dir}/{ziel}"), &[String::from("--fuegen"), format!("{dir}/liste"), String::from("--stand"), format!("{dir}/stand.txt")])
    };
    for (n, order) in [&[0usize, 1][..], &[1, 0], &[2, 0, 3, 1]].iter().enumerate() {
        let alt = format!("{dir}/alt{n}");
        let d: Vec<&gltf::Document> = order.iter().map(|&k| &docs[k]).collect();
        let o: Vec<BakeOptions> = order.iter().map(|&k| opts[k]).collect();
        nacheinander(&alt, &d, &o)?;
        // (always into the same folder: what the order before left there has to go)
        c.check(fuegen("neu", order) == 0, || String::from("--fuegen"));
        let (a, b) = (files(&alt), files(&format!("{dir}/neu")));
        let names = |m: &BTreeMap<String, Vec<u8>>| m.keys().cloned().collect::<Vec<_>>().join(" ");
        c.check(a.len() > 8 && a.keys().eq(b.keys()), || format!("die Welt aus {order:?}: andere Dateien: {} | {}", names(&a), names(&b)));
        for (k, x) in &a {
            c.check(b.get(k) == Some(x), || format!("die Welt aus {order:?}: {k} ist anders als in einem Lauf nach dem anderen"));
        }
        let stand = plat::read_file(&format!("{dir}/stand.txt"));
        c.check(fuegen("neu", order) == 0 && files(&format!("{dir}/neu")) == b && plat::read_file(&format!("{dir}/stand.txt")) == stand, || String::from("noch einmal zusammengefügt: etwas anderes"));
    }
    // (the world without the third again)
    c.check(fuegen("neu", &[0, 1]) == 0 && files(&format!("{dir}/neu")) == files(&format!("{dir}/alt0")), || String::from("eine Zelle wieder weg: es bleibt etwas von ihr"));
    Ok(())
}
