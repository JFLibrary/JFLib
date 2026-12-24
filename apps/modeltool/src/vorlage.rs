// vorlage -- (Munster) models made elsewhere (J4FF's weapons, apps/game2/content/vorlagen) as parts a script builds with
//
//   modeltool --vorlage A.glb --out ZIEL.cell [--ohne NAME,..] [--dreiecke N]
//                                                                   its nodes' meshes, each a group of that node's name, in the
//                                                                   model's frame, small: version 3 of lib/game's cell file with
//                                                                   positions, normals and uv quantized (about a fifth of the glTF).
//                                                                   --dreiecke: no more triangles than that, the surface off by
//                                                                   the same everywhere
//   modeltool --vorlage-bild A.png --out ZIEL.jxl --n 1024 [--art farbe|normal|orm] [--guete 90] [--putzen X,Y,B,H;..]
//                                                                   a picture of it at n texels a side as JPEG XL; --putzen: these
//                                                                   squares of the original (texels from the top left) lose what is
//                                                                   on them (lettering), filled from their rims.  A colour as it is;
//                                                                   a normal's x and y, an orm's three values as grey pictures below
//                                                                   each other (as one picture's colours they would run together)
//   modeltool --vorlage-bild A.jxl --out ZIEL.png                   back, for the bake (a glTF holds PNG)
//
//   model.material(name, {pictures: "../ordner/name"})   in a script: a material with those pictures
//   geom.parts(file, sum)   in a script: the parts of a .cell as [{group, material, m}] (material: 0 for the glTF's material _a, 1 for
//                           _b), sum the file's checksum: a script that names it stands for the shape it was fitted to
//
// A .cell comes to a script through the loader its modules come through (the same folders, the watch mode sees it change); that
// one gives text, so its bytes come as one character each (latin, bytes_of).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::{CellCodec, CellData, CellMesh, CompactOptions, GroupPart, LevelOptions, LeveledCell, ModelGroup};
use geom::{Mesh, Vec3};

/// a file of parts by the end of its name
pub const ENDUNG: &str = ".cell";

/// a picture of one, what it is of, the kind of a texture that is made of them (texgen.rs): this, their checksum, ":", their path
pub const BILD: &str = ".jxl";
pub const ARTEN: [&str; 3] = ["farbe", "normal", "orm"];
pub const ART: &str = "pictures:";

/// the textures of such a kind (None: another kind, or a picture is missing: a script has looked)
pub fn maps(kind: &str) -> Option<crate::texgen::TexMaps> {
    let (_, path) = kind.strip_prefix(ART)?.split_once(':')?;
    let b = ARTEN.iter().map(|a| lesen(&format!("{path}_{a}{BILD}")).ok()).collect::<Option<Vec<Bild>>>()?;
    let n = b.iter().map(|b| b.n).max()?;
    // (the smaller ones as large as the largest: a texture has one size here; the game takes the surface's values at half of it again)
    let rgba = |b: &Bild| -> Vec<u8> {
        let k = n / b.n;
        (0..n * n).flat_map(|i| b.px[i / n / k * b.n + i % n / k].map(byte).into_iter().chain([255])).collect()
    };
    Some(crate::texgen::TexMaps { size: n, albedo: rgba(&b[0]), normal: rgba(&b[1]), orm: rgba(&b[2]), cutout: false })
}

fn byte(v: f32) -> u8 {
    (v + 0.5).clamp(0.0, 255.0) as u8
}

/// bytes as text, a character each
pub fn latin(b: &[u8]) -> String {
    b.iter().map(|&x| x as char).collect()
}

/// latin's bytes again (None: not its text)
fn bytes_of(s: &str) -> Option<Vec<u8>> {
    s.chars().map(|c| u8::try_from(c as u32).ok()).collect()
}

/// FNV-1a of a file's bytes, as a script writes it
pub fn summe(b: &[u8]) -> String {
    let h = b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3));
    format!("{h:016x}")
}

/// a part: its group (the node's name), its material (0: _a, 1: _b), its mesh in the model's frame
pub struct Teil {
    pub gruppe: String,
    pub stoff: u32,
    pub netz: Mesh,
}

/// a number for each place, the same for the vertices there (without gaps, as they come first)
fn orte(p: &[[f32; 3]]) -> Vec<u32> {
    let key = |i: u32| p[i as usize].map(|v| (v + 0.0).to_bits());
    let mut ord: Vec<u32> = (0..p.len() as u32).collect();
    ord.sort_unstable_by_key(|&i| (key(i), i));
    let mut erster = vec![0u32; p.len()];
    for (k, &v) in ord.iter().enumerate() {
        erster[v as usize] = if k > 0 && key(ord[k - 1]) == key(v) { erster[ord[k - 1] as usize] } else { v };
    }
    let mut n = 0;
    for i in 0..p.len() {
        // (the first of a place comes before the others: their numbers are there already)
        erster[i] = if erster[i] as usize == i {
            n += 1;
            n - 1
        } else {
            erster[erster[i] as usize]
        };
    }
    erster
}

/// who hangs together with whom
struct Bund(Vec<u32>);

impl Bund {
    fn neu(n: usize) -> Bund {
        Bund((0..n as u32).collect())
    }
    fn von(&mut self, mut a: u32) -> u32 {
        while self.0[a as usize] != a {
            self.0[a as usize] = self.0[self.0[a as usize] as usize];
            a = self.0[a as usize];
        }
        a
    }
    fn eins(&mut self, a: u32, b: u32) {
        let (a, b) = (self.von(a), self.von(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

/// the edges two triangles run along against each other -> (the corner either starts it with: 3 t + 0 .. 2).  Where more than two meet (two
/// bodies that touch along an edge), each with the next one about it, so that every body stays closed for itself
fn kanten(p: &[Vec3], ort: &[u32], ix: &[u32]) -> Vec<(u32, u32)> {
    let mut wo = vec![Vec3::ZERO; p.len()];
    ort.iter().zip(p).for_each(|(&o, &p)| wo[o as usize] = p);
    let mut alle: Vec<([u32; 2], bool, u32)> = (0..ix.len() as u32)
        .map(|c| {
            let (a, b) = (ort[ix[c as usize] as usize], ort[ix[(c / 3 * 3 + (c + 1) % 3) as usize] as usize]);
            ([a.min(b), a.max(b)], a < b, c)
        })
        .collect();
    alle.sort_unstable();
    let mut out = Vec::with_capacity(alle.len() / 2);
    for g in alle.chunk_by(|a, b| a.0 == b.0) {
        if let [a, b] = g {
            if a.1 != b.1 {
                out.push((a.2, b.2));
            }
            continue;
        }
        // (about the edge: the angle of each triangle's third corner; behind one that runs back lies the inside of a body, up to the next
        // one that runs along)
        let (o, z) = (wo[g[0].0[0] as usize], wo[g[0].0[1] as usize]);
        let w = (z - o).normalize_or_zero();
        let quer = if w.x.abs() < 0.6 { Vec3::X } else { Vec3::Y };
        let u = w.cross(quer).normalize_or_zero();
        let v = w.cross(u);
        let mut kreis: Vec<(f64, bool, u32)> = g
            .iter()
            .map(|k| {
                let d = p[ix[(k.2 / 3 * 3 + (k.2 + 2) % 3) as usize] as usize] - o;
                (geom::math::atan2(d.dot(v), d.dot(u)), k.1, k.2)
            })
            .collect();
        kreis.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let n = kreis.len();
        for i in 0..n {
            let (a, b) = (kreis[i], kreis[(i + 1) % n]);
            if !a.1 && b.1 {
                out.push((a.2, b.2));
            }
        }
    }
    out
}

/// what is wrong with a mesh for modeltool's checks, put right: triangles without area go; a body that is closed and inside out is turned; a corner whose normal points away from its triangle's front gets the triangle's
fn richten(m: &mut CellMesh) {
    let v = |a: [f32; 3]| Vec3::new(a[0] as f64, a[1] as f64, a[2] as f64);
    let p: Vec<Vec3> = m.positions.iter().map(|&a| v(a)).collect();
    m.indices = m
        .indices
        .chunks_exact(3)
        .filter(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| p[t[i] as usize]);
            let lang = (b - a).length().max((c - b).length()).max((a - c).length());
            (b - a).cross(c - a).length() > 2.0 * geom::DEGENERATE_RATIO * lang * lang
        })
        .flatten()
        .copied()
        .collect();
    let ort = orte(&m.positions);
    let mut b = Bund::neu(m.indices.len() / 3);
    let mut seiten = vec![0u32; m.indices.len() / 3];
    for (x, y) in kanten(&p, &ort, &m.indices) {
        b.eins(x / 3, y / 3);
        seiten[(x / 3) as usize] += 1;
        seiten[(y / 3) as usize] += 1;
    }
    let mut inhalt = vec![(0.0f64, true); seiten.len()];
    for t in 0..seiten.len() {
        let [i, j, k] = [0, 1, 2].map(|c| p[m.indices[3 * t + c] as usize]);
        let w = &mut inhalt[b.von(t as u32) as usize];
        w.0 += i.dot(j.cross(k));
        w.1 &= seiten[t] == 3;
    }
    let mut gedreht: Vec<u32> = Vec::new();
    for t in 0..seiten.len() {
        let w = inhalt[b.von(t as u32) as usize];
        if w.1 && w.0 < 0.0 {
            m.indices.swap(3 * t + 1, 3 * t + 2);
            gedreht.extend(&m.indices[3 * t..3 * t + 3]);
        }
    }
    gedreht.sort_unstable();
    gedreht.dedup();
    for i in gedreht {
        m.normals[i as usize] = m.normals[i as usize].map(|x| -x);
    }
    for t in 0..seiten.len() {
        let [i, j, k] = [0, 1, 2].map(|c| p[m.indices[3 * t + c] as usize]);
        let f = (j - i).cross(k - i).normalize_or_zero();
        for c in 3 * t..3 * t + 3 {
            let i = m.indices[c] as usize;
            if f != Vec3::ZERO && v(m.normals[i]).dot(f) <= 0.0 {
                m.indices[c] = m.positions.len() as u32;
                m.positions.push(m.positions[i]);
                m.uvs.push(m.uvs[i]);
                m.normals.push([f.x as f32, f.y as f32, f.z as f32]);
            }
        }
    }
}

/// the parts of a .cell as the loader gave it; `soll`: its checksum, "" for any
pub fn teile(text: &str, soll: &str) -> Result<Vec<Teil>, String> {
    let b = bytes_of(text).ok_or("keine Datei mit Teilen (.cell)")?;
    let ist = summe(&b);
    if !soll.is_empty() && soll != ist {
        return Err(format!("die Datei hat die Summe \"{ist}\", das Skript wurde für \"{soll}\" gemacht"));
    }
    let lc = LeveledCell::decode(&b).map_err(|e| format!("{e}"))?;
    let mut out = Vec::new();
    for g in &lc.groups {
        for p in &g.parts {
            let mut m = lc.cell.meshes.get(p.mesh as usize).ok_or("ein Teil ohne Netz")?.clone();
            richten(&mut m);
            let v = |a: &[f32; 3]| Vec3::new(a[0] as f64, a[1] as f64, a[2] as f64);
            let netz = Mesh {
                positions: m.positions.iter().map(v).collect(),
                normals: m.normals.iter().map(v).collect(),
                uvs: m.uvs.iter().map(|u| [u[0] as f64, u[1] as f64]).collect(),
                points: orte(&m.positions),
                indices: m.indices,
            };
            out.push(Teil { gruppe: g.name.clone(), stoff: p.material, netz });
        }
    }
    Ok(out)
}

fn wert<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    crate::geodatei::arg(args, name)
}

/// modeltool --vorlage
pub fn command(quelle: &str, args: &[String]) -> i32 {
    match packen(quelle, args) {
        Ok(t) => {
            crate::out(&t);
            0
        }
        Err(e) => {
            crate::err(&format!("modeltool --vorlage: {e}\n"));
            1
        }
    }
}

fn packen(quelle: &str, args: &[String]) -> Result<String, String> {
    let ziel = wert(args, "--out").ok_or("--out ZIEL.cell fehlt")?;
    let ohne: Vec<&str> = wert(args, "--ohne").map_or(Vec::new(), |s| s.split(',').collect());
    let b = plat::read_file(quelle).ok_or_else(|| format!("kann {quelle} nicht lesen"))?;
    let dort = quelle.replace('\\', "/").rfind('/').map_or(String::new(), |i| String::from(&quelle[..i + 1]));
    let doc = gltf::load_without_images(&b, &mut |u| (!u.contains("..")).then(|| plat::read_file(&format!("{dort}{u}"))).flatten(), &gltf::Limits::default()).map_err(|e| format!("{quelle}: {e:?}"))?;
    let mut lc = LeveledCell::new(CellData::new(game::cells::CellId::new(0, 0), 1.0));
    let (mut dreiecke, mut zeilen) = (0u64, String::new());
    for i in doc.instances(None) {
        let name = &doc.nodes[i.node].name;
        if ohne.contains(&name.as_str()) {
            continue;
        }
        let pr = &doc.meshes[i.mesh].primitives[i.primitive];
        let stoff = pr.material.map_or("", |m| doc.materials[m].name.as_str());
        let stoff = match stoff.rsplit('_').next() {
            Some("a") => 0,
            Some("b") => 1,
            _ => return Err(format!("{name}: der Stoff \"{stoff}\" endet weder auf _a noch auf _b")),
        };
        let w = &i.world;
        let mal = |p: &[f32; 3], e: f64| {
            let p = p.map(|x| x as f64);
            [0, 1, 2].map(|k| (w[k] * p[0] + w[4 + k] * p[1] + w[8 + k] * p[2] + w[12 + k] * e) as f32)
        };
        let m = CellMesh {
            positions: pr.positions.iter().map(|p| mal(p, 1.0)).collect(),
            normals: pr.normals.iter().map(|n| {
                let v = mal(n, 0.0);
                Vec3::new(v[0] as f64, v[1] as f64, v[2] as f64).normalize_or_zero()
            }).map(|n| [n.x as f32, n.y as f32, n.z as f32]).collect(),
            uvs: pr.uvs.clone(),
            indices: pr.indices.clone(),
        };
        if m.normals.len() != m.positions.len() || m.uvs.len() != m.positions.len() {
            return Err(format!("{name}: Normalen oder UV fehlen"));
        }
        // (the node's own place, its hinge: what a joint of the script turns about)
        zeilen.push_str(&format!("  {name} {} {} Dreiecke, Achse {:.4} {:.4} {:.4}\n", ["a", "b"][stoff as usize], m.triangles(), w[12], w[13], w[14]));
        dreiecke += m.triangles();
        let teil = GroupPart { mesh: lc.cell.meshes.len() as u32, material: stoff };
        lc.cell.meshes.push(m);
        lc.levels.push(Vec::new());
        match lc.groups.iter_mut().find(|g| &g.name == name) {
            Some(g) => g.parts.push(teil),
            None => lc.groups.push(ModelGroup { name: name.clone(), parts: vec![teil] }),
        }
    }
    if let Some(n) = wert(args, "--dreiecke") {
        let soll = n.parse().map_err(|_| format!("--dreiecke {n}: keine Zahl"))?;
        if dreiecke > soll {
            // (which mesh wears which of the two pictures, --farben A.png,B.png)
            let farben = wert(args, "--farben").into_iter().flat_map(|s| s.split(',')).map(lesen).collect::<Result<Vec<Bild>, String>>()?;
            let farben: Vec<(usize, Vec<u8>)> = farben.into_iter().map(|mut b| {
                while b.n > 512 && b.n % 2 == 0 {
                    b = halb(&b, "farbe");
                }
                (b.n, b.px.iter().flat_map(|p| [byte(p[0]), byte(p[1]), byte(p[2]), 255]).collect())
            }).collect();
            let mut stoffe = vec![0; lc.cell.meshes.len()];
            for p in lc.groups.iter().flat_map(|g| &g.parts) {
                stoffe[p.mesh as usize] = p.material as usize;
            }
            let ab = weniger(&mut lc.cell.meshes, &stoffe, &farben, soll)?;
            dreiecke = lc.cell.meshes.iter().map(CellMesh::triangles).sum();
            zeilen.push_str(&format!("  auf {dreiecke} Dreiecke, die Fläche weicht höchstens {:.2} mm ab\n", ab * 1000.0));
        }
    }
    // (uv in 16-bit steps: a thirtieth of a texel at 2048)
    let o = LevelOptions { compact: CompactOptions { codec: CellCodec::Zstd(19), uv_step_log2: -11, ..CompactOptions::default() }, exact: false };
    let aus = lc.encode(&o).map_err(|e| format!("{e}"))?;
    crate::geodatei::write_whole(ziel, &aus)?;
    Ok(format!("{ziel}: {} Gruppen, {dreiecke} Dreiecke, {} Bytes, Summe {}\n{zeilen}", lc.groups.len(), aus.len(), summe(&aus)))
}

/// a picture's texels, 0 .. 255 a channel
struct Bild {
    n: usize,
    px: Vec<[f32; 3]>,
}

/// the meshes with at most `soll` triangles together: each as far from its surface as the others (the least distance that gets there), their pictures twice as far from their places
fn weniger(netze: &mut [CellMesh], stoffe: &[usize], farben: &[(usize, Vec<u8>)], soll: u64) -> Result<f64, String> {
    let alt: Vec<Mesh> = netze
        .iter()
        .map(|m| Mesh {
            positions: m.positions.iter().map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
            normals: m.normals.iter().map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
            uvs: m.uvs.iter().map(|u| [u[0] as f64, u[1] as f64]).collect(),
            points: orte(&m.positions),
            indices: m.indices.clone(),
        })
        .collect();
    let bei = |fehler: f64| -> Result<Vec<Mesh>, String> {
        let mut o = geom::simplify::Options::new(4);
        o.max_distance = fehler;
        o.two_sided = true;
        o.drop_below = 2.0 * fehler;
        let bild = |k: usize| farben.get(stoffe[k]).map(|(n, rgba)| geom::simplify::Picture { n: *n, rgba, alike: 32.0 });
        alt.iter().enumerate().map(|(k, m)| geom::simplify::simplify_across_seams(m, &o, 2.0 * fehler, bild(k).as_ref()).map(|s| s.mesh).map_err(|e| format!("{e:?}"))).collect()
    };
    let zahl = |n: &[Mesh]| n.iter().map(|m| m.indices.len() as u64 / 3).sum::<u64>();
    // (the least distance between a hundredth of a millimetre and 2 cm that gets there, to a twentieth)
    let (mut zu_viel, mut fehler) = (1e-5, 0.02);
    let mut gut = bei(fehler)?;
    if zahl(&gut) > soll {
        return Err(format!("mit {soll} Dreiecken geht es nicht, höchstens auf {}", zahl(&gut)));
    }
    while fehler > 1.05 * zu_viel {
        let mitte = geom::math::sqrt(fehler * zu_viel);
        let n = bei(mitte)?;
        if zahl(&n) <= soll {
            (fehler, gut) = (mitte, n);
        } else {
            zu_viel = mitte;
        }
    }
    for (z, m) in netze.iter_mut().zip(gut) {
        *z = CellMesh { positions: m.positions_f32(), normals: m.normals_f32(), uvs: m.uvs_f32(), indices: m.indices };
    }
    Ok(fehler)
}

/// modeltool --vorlage-bild
pub fn bild_command(quelle: &str, args: &[String]) -> i32 {
    match bild(quelle, args) {
        Ok(t) => {
            crate::out(&t);
            0
        }
        Err(e) => {
            crate::err(&format!("modeltool --vorlage-bild: {e}\n"));
            1
        }
    }
}

fn lesen(pfad: &str) -> Result<Bild, String> {
    let b = plat::read_file(pfad).ok_or_else(|| format!("kann {pfad} nicht lesen"))?;
    let mut sf = gfx::Surface::new(1, 1, gfx::FMT_ARGB);
    let r = if pfad.ends_with(".jxl") {
        img_jxl::decode(&b, &mut sf, &img_core::ImgDec::default(), &mut img_core::ImgMeta::default())
    } else {
        img_png::decode_fl(&b, &mut sf, 1)
    };
    let (w, h, stride) = (sf.w as usize, sf.h as usize, sf.stride as usize);
    let hoch = if w > 0 && pfad.ends_with(".jxl") { h / w } else { 1 };
    if r != 0 || !(1..=3).contains(&hoch) || w * hoch != h {
        return Err(format!("{pfad}: kein Bild einer Vorlage ({r}, {w} x {h})"));
    }
    // (a grey picture may come with a byte a texel)
    let breit = if stride >= w * 4 { 4 } else { 1 };
    let bei = |x: usize, y: usize, c: usize| sf.px[y * stride + breit * x + if breit == 4 { c } else { 0 }] as f32;
    let px = (0..w * w).map(|k| {
        let (x, y) = (k % w, k / w);
        match hoch {
            1 => [bei(x, y, 2), bei(x, y, 1), bei(x, y, 0)],
            2 => {
                let [a, b] = [bei(x, y, 1), bei(x, y + w, 1)];
                let (u, v) = (a / 127.5 - 1.0, b / 127.5 - 1.0);
                [a, b, 127.5 + 127.5 * physics::math::sqrt((1.0 - u * u - v * v).max(0.0) as f64) as f32]
            }
            _ => [bei(x, y, 1), bei(x, y + w, 1), bei(x, y + 2 * w, 1)],
        }
    });
    Ok(Bild { n: w, px: px.collect() })
}

/// a rectangle filled from its rim: every texel the mean of the four rim texels in its row and column, the nearer the heavier; a rim texel far off
/// the rim's middle hardly counts (the letter beside the one that went would draw its colour across the square)
fn putzen(b: &mut Bild, [x, y, w, h]: [usize; 4]) -> Result<(), String> {
    if x == 0 || y == 0 || w == 0 || h == 0 || x + w >= b.n || y + h >= b.n {
        return Err(format!("--putzen {x},{y},{w},{h}: ein Rechteck im Bild mit einem Rand erwartet"));
    }
    let n = b.n;
    let ring: Vec<[f32; 3]> = (x - 1..=x + w).flat_map(|i| [(y - 1) * n + i, (y + h) * n + i]).chain((y..y + h).flat_map(|j| [j * n + x - 1, j * n + x + w])).map(|k| b.px[k]).collect();
    let mitte = |v: &mut Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    };
    let m = [0, 1, 2].map(|c| mitte(&mut ring.iter().map(|p| p[c]).collect()));
    let ab = |p: &[f32; 3]| (0..3).fold(0.0f32, |a, c| a.max((p[c] - m[c]).abs()));
    let weit = (4.0 * mitte(&mut ring.iter().map(ab).collect())).max(12.0);
    for j in y..y + h {
        for i in x..x + w {
            let rand = [((i - x + 1), j * n + x - 1), ((x + w - i), j * n + x + w), ((j - y + 1), (y - 1) * n + i), ((y + h - j), (y + h) * n + i)];
            let (mut s, mut g) = ([0.0f32; 3], 0.0f32);
            for (d, k) in rand {
                let f = if ab(&b.px[k]) > weit { 1e-4 } else { 1.0 } / (d * d) as f32;
                g += f;
                (0..3).for_each(|c| s[c] += f * b.px[k][c]);
            }
            b.px[j * n + i] = s.map(|v| v / g);
        }
    }
    Ok(())
}

/// half the size: the mean of four texels, a colour's as light adds up, a normal's of unit length again
fn halb(b: &Bild, art: &str) -> Bild {
    let n = b.n / 2;
    let mut px = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let vier = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| b.px[(2 * y + j) * b.n + 2 * x + i]);
            let mittel = |f: &dyn Fn(f32) -> f32| [0, 1, 2].map(|c| vier.iter().map(|t| f(t[c])).sum::<f32>() / 4.0);
            px.push(match art {
                // (a gamma of 2 is near enough for four neighbours)
                "farbe" => mittel(&|v| v * v).map(|v| physics::math::sqrt(v as f64) as f32),
                "normal" => {
                    let v = mittel(&|v| v - 127.5);
                    let l = physics::math::sqrt((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) as f64) as f32;
                    v.map(|c| 127.5 + 127.5 * c / l.max(1.0))
                }
                _ => mittel(&|v| v),
            });
        }
    }
    Bild { n, px }
}

fn bild(quelle: &str, args: &[String]) -> Result<String, String> {
    let ziel = wert(args, "--out").ok_or("--out ZIEL.jxl oder ZIEL.png fehlt")?;
    let art = wert(args, "--art").unwrap_or("farbe");
    let zahl = |n: &str, sonst: usize| wert(args, n).map_or(Ok(sonst), |s| s.parse::<usize>().map_err(|_| format!("{n}: eine Zahl erwartet")));
    let mut b = lesen(quelle)?;
    for r in wert(args, "--putzen").into_iter().flat_map(|s| s.split(';')) {
        let z: Vec<usize> = r.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        putzen(&mut b, z.try_into().map_err(|_| format!("--putzen: \"{r}\" statt X,Y,B,H"))?)?;
    }
    let n = zahl("--n", b.n)?;
    while b.n > n {
        if b.n % 2 != 0 {
            return Err(format!("{quelle}: {} Texel lassen sich nicht auf {n} halbieren", b.n));
        }
        b = halb(&b, art);
    }
    let farbe = || b.px.iter().flat_map(|p| [byte(p[2]), byte(p[1]), byte(p[0]), 255]).collect::<Vec<u8>>();
    let aus = if ziel.ends_with(".jxl") {
        let grau = |k: usize| (0..k).flat_map(|c| b.px.iter().flat_map(move |p| [byte(p[c]); 3].into_iter().chain([255]))).collect::<Vec<u8>>();
        let (hoch, bgrx) = match art {
            "normal" => (2, grau(2)),
            "orm" => (3, grau(3)),
            _ => (1, farbe()),
        };
        let mut sf = gfx::Surface::new(b.n as i32, (hoch * b.n) as i32, gfx::FMT_XRGB);
        let stride = sf.stride as usize;
        for (y, z) in bgrx.chunks_exact(4 * b.n).enumerate() {
            sf.px[y * stride..y * stride + 4 * b.n].copy_from_slice(z);
        }
        let o = img_jxl::writer::Opts { effort: 7, quality: zahl("--guete", 90)? as u32, flags: 0, icc: None, exif: None, xmp: None, cancel: None, splines: None };
        img_jxl_enc::enew::encode(&sf, &o).map_err(|e| format!("JPEG XL: Fehler {e}"))?
    } else {
        img_png::encode(&farbe(), b.n, b.n, 4 * b.n, false)
    };
    crate::geodatei::write_whole(ziel, &aus)?;
    Ok(format!("{ziel}: {} x {} Texel, {} Bytes\n", b.n, b.n, aus.len()))
}
