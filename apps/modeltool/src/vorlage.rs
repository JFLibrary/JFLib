// vorlage -- (Munster) models made elsewhere (J4FF's weapons, apps/game2/content/vorlagen) as parts a script builds with
//
//   modeltool --vorlage A.glb --out ZIEL.cell [--ohne NAME,..] [--dreiecke N]
//                                                                   its nodes' meshes, each a group of that node's name, in the
//                                                                   model's frame, small: version 3 of lib/game's cell file with
//                                                                   positions, normals and uv quantized (about a fifth of the glTF).
//                                                                   --dreiecke: no more triangles than that, the surface off by
//                                                                   the same everywhere.  A figure's skin goes into ZIEL.haut beside
//                                                                   it: per place of each part its four bones and their weights
//   modeltool --vorlage-bild A.png --out ZIEL.jxl --n 1024 [--art farbe|normal|orm] [--guete 90] [--putzen X,Y,B,H;..] [--nur A.cell,..] [--gruen X,Y,B,H;..]
//                                                                   a picture of it at n texels a side as JPEG XL; --putzen: these
//                                                                   squares of the original (texels from the top left) lose what is
//                                                                   on them (lettering), filled from their rims.  A colour as it is;
//                                                                   a normal's x and y, an orm's three values as grey pictures below
//                                                                   each other (as one picture's colours they would run together).
//                                                                   --nur: only what the parts of these files wear of it, all the
//                                                                   rest one colour.  --gruen: the red crosses on white in these
//                                                                   squares become white ones on green
//   modeltool --vorlage-bild A.jxl --out ZIEL.png                   back, for the bake (a glTF holds PNG)
//
//   model.material(name, {pictures: "../ordner/name"})   in a script: a material with those pictures ([colour's name, name of the other two])
//   geom.parts(file, sum)   in a script: the parts of a .cell as [{group, material, m}] (material: 0 for the glTF's material _a, 1 for
//                           _b), sum the file's checksum: a script that names it stands for the shape it was fitted to
//   model.skin(sk, part, {weights: file, group: NAME})   in a script: the part of that group (as geom.parts gave it, moved or not) hangs on the
//                           bones its maker hung it on, by their names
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

/// (the soldiers) how a figure's parts hang on their bones, the end of its name
pub const HAUT: &str = ".haut";
const HAUT_MAGIE: &[u8; 8] = b"JFHAUT01";

/// a figure's skin: the bones' names, per part (its group) and place (Mesh::points: the order the places come in) four bones of them with their
/// weights of 255 together
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Haut {
    pub knochen: Vec<String>,
    pub teile: Vec<(String, Vec<([u8; 4], [u8; 4])>)>,
}

impl Haut {
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Vec::new();
        let text = |o: &mut Vec<u8>, s: &str| {
            o.push(s.len() as u8);
            o.extend_from_slice(s.as_bytes());
        };
        o.push(self.knochen.len() as u8);
        self.knochen.iter().for_each(|k| text(&mut o, k));
        o.extend_from_slice(&(self.teile.len() as u32).to_le_bytes());
        for (n, v) in &self.teile {
            text(&mut o, n);
            o.extend_from_slice(&(v.len() as u32).to_le_bytes());
            // (the first bones together, then the second ones: neighbours are alike)
            for k in 0..4 {
                o.extend(v.iter().map(|x| x.0[k]));
                o.extend(v.iter().map(|x| x.1[k]));
            }
        }
        let mut aus = HAUT_MAGIE.to_vec();
        aus.extend_from_slice(&(o.len() as u32).to_le_bytes());
        aus.extend_from_slice(&compress::zstd::compress(&o, 19));
        aus
    }

    /// the file as the loader gave it
    pub fn decode(text: &str) -> Result<Haut, String> {
        let kaputt = || String::from("keine Datei mit Gewichten (.haut)");
        let b = bytes_of(text).filter(|b| b.starts_with(HAUT_MAGIE) && b.len() > 12).ok_or_else(kaputt)?;
        let n = u32::from_le_bytes([b[8], b[9], b[10], b[11]]) as usize;
        let roh = (n < 1 << 28).then(|| compress::zstd::decompress(&b[12..], n)).flatten().filter(|r| r.len() == n).ok_or_else(kaputt)?;
        let mut rest = &roh[..];
        let mut nimm = |n: usize| -> Result<&[u8], String> {
            let (a, b) = rest.split_at_checked(n).ok_or_else(kaputt)?;
            rest = b;
            Ok(a)
        };
        let mut h = Haut::default();
        let wort = |b: &[u8]| core::str::from_utf8(b).map(String::from).map_err(|_| kaputt());
        for _ in 0..nimm(1)?[0] {
            let l = nimm(1)?[0] as usize;
            h.knochen.push(wort(nimm(l)?)?);
        }
        let zahl = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        for _ in 0..zahl(nimm(4)?) {
            let l = nimm(1)?[0] as usize;
            let name = wort(nimm(l)?)?;
            let n = zahl(nimm(4)?);
            if n > roh.len() {
                return Err(kaputt());
            }
            let mut v = vec![([0u8; 4], [0u8; 4]); n];
            for k in 0..4 {
                nimm(n)?.iter().zip(&mut v).for_each(|(x, v)| v.0[k] = *x);
                nimm(n)?.iter().zip(&mut v).for_each(|(x, v)| v.1[k] = *x);
            }
            if v.iter().any(|v| (0..4).any(|k| v.1[k] > 0 && v.0[k] as usize >= h.knochen.len()) || v.1 == [0; 4]) {
                return Err(kaputt());
            }
            h.teile.push((name, v));
        }
        Ok(h)
    }
}

/// a picture of one, what it is of, the kind of a texture that is made of them (texgen.rs): this, their checksum, ":", their path
pub const BILD: &str = ".jxl";
pub const ARTEN: [&str; 3] = ["farbe", "normal", "orm"];
pub const ART: &str = "pictures:";

/// the textures of such a kind (None: another kind, or a picture is missing: a script has looked)
pub fn maps(kind: &str) -> Option<crate::texgen::TexMaps> {
    let (_, path) = kind.strip_prefix(ART)?.split_once(':')?;
    let b = dateien(path).iter().map(|d| lesen(d).ok()).collect::<Option<Vec<Bild>>>()?;
    let n = b.iter().map(|b| b.n).max()?;
    // (the smaller ones as large as the largest: a texture has one size here; the game takes the surface's values at half of it again)
    let rgba = |b: &Bild| -> Vec<u8> {
        let k = n / b.n;
        (0..n * n).flat_map(|i| b.px[i / n / k * b.n + i % n / k].map(byte).into_iter().chain([255])).collect()
    };
    Some(crate::texgen::TexMaps { size: n, albedo: rgba(&b[0]), normal: rgba(&b[1]), orm: rgba(&b[2]), cutout: false })
}

/// the three files of a material's pictures: PATH_farbe, .., or COLOUR|RELIEF: the colour's by the first name, the others' by the second
pub fn dateien(path: &str) -> [String; 3] {
    let (farbe, relief) = path.split_once('|').unwrap_or((path, path));
    core::array::from_fn(|k| format!("{}_{}{BILD}", if k == 0 { farbe } else { relief }, ARTEN[k]))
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
    // (a figure: per mesh its places before anything is simplified, with their bones)
    let mut haut: Vec<(Vec<[f32; 3]>, Vec<([u16; 4], [f32; 4])>)> = Vec::new();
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
        if let Some(s) = doc.vertex_skins.iter().find(|s| s.mesh == i.mesh && s.primitive == i.primitive) {
            haut.push((m.positions.clone(), (0..m.positions.len()).map(|v| s.strongest(v)).collect()));
        }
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
    if !haut.is_empty() {
        let h = gewichte(&doc, &haut, &aus)?;
        let b = h.encode();
        let pfad = format!("{}{HAUT}", ziel.strip_suffix(ENDUNG).unwrap_or(ziel));
        crate::geodatei::write_whole(&pfad, &b)?;
        zeilen.push_str(&format!("  {pfad}: {} Knochen, {} Orte, {} Bytes\n", h.knochen.len(), h.teile.iter().map(|t| t.1.len()).sum::<usize>(), b.len()));
    }
    Ok(format!("{ziel}: {} Gruppen, {dreiecke} Dreiecke, {} Bytes, Summe {}\n{zeilen}", lc.groups.len(), aus.len(), summe(&aus)))
}

/// a figure's skin for the file `aus` as it reads back: each of its places hangs as the nearest one of the glTF's mesh did
fn gewichte(doc: &gltf::Document, haut: &[(Vec<[f32; 3]>, Vec<([u16; 4], [f32; 4])>)], aus: &[u8]) -> Result<Haut, String> {
    let [s] = &doc.skins[..] else { return Err(String::from("eine Figur mit einem Skelett erwartet")) };
    let mut h = Haut { knochen: s.joints.iter().map(|&n| doc.nodes[n].name.clone()).collect(), teile: Vec::new() };
    if h.knochen.len() > 255 {
        return Err(format!("{} Knochen, höchstens 255", h.knochen.len()));
    }
    let lc = LeveledCell::decode(aus).map_err(|e| format!("{e}"))?;
    if lc.cell.meshes.len() != haut.len() {
        return Err(String::from("nicht jedes Teil hängt an Knochen"));
    }
    for g in &lc.groups {
        let [p] = &g.parts[..] else { return Err(format!("{}: ein Teil mit Knochen hat ein Netz, nicht {}", g.name, g.parts.len())) };
        let (m, (alt, gew)) = (&lc.cell.meshes[p.mesh as usize], &haut[p.mesh as usize]);
        let ort = orte(&m.positions);
        let mut v: Vec<([u8; 4], [u8; 4])> = Vec::new();
        for (i, q) in m.positions.iter().enumerate() {
            if ort[i] as usize != v.len() {
                continue;
            }
            let ab = |a: &[f32; 3]| (0..3).map(|k| (a[k] - q[k]) * (a[k] - q[k])).sum::<f32>();
            let nah = alt.iter().enumerate().min_by(|a, b| ab(a.1).total_cmp(&ab(b.1))).ok_or("ein Teil ohne Ecken")?.0;
            v.push(runden(&gew[nah]));
        }
        h.teile.push((g.name.clone(), v));
    }
    Ok(h)
}

/// four weights that make 1 as parts of 255 that make 255: what the rounding leaves goes to the first, the strongest
pub(crate) fn runden((j, w): &([u16; 4], [f32; 4])) -> ([u8; 4], [u8; 4]) {
    let mut b = w.map(|w| byte(255.0 * w) as i32);
    b[0] += 255 - b.iter().sum::<i32>();
    (core::array::from_fn(|k| if b[k] > 0 { j[k] as u8 } else { 0 }), b.map(|b| b.clamp(0, 255) as u8))
}

/// a picture's texels, 0 .. 255 a channel
pub(crate) struct Bild {
    pub n: usize,
    pub px: Vec<[f32; 3]>,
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

/// the red cross on white in a rectangle as a white one on green: what lies between that white and that red, by how far; anything else in the
/// rectangle (the cloth about a sign that stands askew) stays
pub(crate) fn gruen(b: &mut Bild, [x, y, w, h]: [usize; 4]) -> Result<(), String> {
    if x + w > b.n || y + h > b.n {
        return Err(format!("--gruen {x},{y},{w},{h}: außerhalb des Bilds"));
    }
    const ROT: [f32; 3] = [172.0, 36.0, 32.0];
    const GRUEN: [f32; 3] = [47.0, 138.0, 74.0];
    // (the white of this sign: the brightest texels here)
    let n = b.n;
    let hier = || (y..y + h).flat_map(move |j| (x..x + w).map(move |i| j * n + i));
    let mut hell: Vec<[f32; 3]> = hier().map(|k| b.px[k]).collect();
    hell.sort_by(|p, q| q[2].total_cmp(&p[2]));
    let weiss = hell.get(hell.len() / 10).copied().ok_or("--gruen: ein leeres Rechteck")?;
    let d = [0, 1, 2].map(|c| ROT[c] - weiss[c]);
    for k in hier() {
        let p = b.px[k];
        let t = ((0..3).map(|c| (p[c] - weiss[c]) * d[c]).sum::<f32>() / (0..3).map(|c| d[c] * d[c]).sum::<f32>()).clamp(0.0, 1.0);
        let ab = (0..3).map(|c| (p[c] - weiss[c] - t * d[c]).abs()).fold(0.0, f32::max);
        // (the cloth the sign is on may be white too, a little darker)
        if ab < if t < 0.1 { 14.0 } else { 30.0 } {
            b.px[k] = [0, 1, 2].map(|c| GRUEN[c] + t * (weiss[c] - GRUEN[c]));
        }
    }
    Ok(())
}

/// only the texels the parts of .cell files wear, and 12 about them; the others in the mean of these
pub(crate) fn nur(b: &mut Bild, netze: &[CellMesh]) {
    let n = b.n as i32;
    let mut da = vec![false; b.px.len()];
    for t in netze.iter().flat_map(|m| m.indices.chunks_exact(3).map(move |t| [0, 1, 2].map(|k| m.uvs[t[k] as usize].map(|v| v * n as f32)))) {
        let von = |k: usize| (t.iter().fold(f32::MAX, |a, p| a.min(p[k])) as i32 - 1).max(0);
        let bis = |k: usize| (t.iter().fold(f32::MIN, |a, p| a.max(p[k])) as i32 + 1).min(n - 1);
        // (a texel within one of the triangle: its three edges' distances)
        let seite = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / physics::math::sqrt(((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])) as f64).max(1e-9) as f32;
        let s = seite(t[0], t[1], t[2]).signum();
        for y in von(1)..=bis(1) {
            for x in von(0)..=bis(0) {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                if (0..3).all(|k| s * seite(t[k], t[(k + 1) % 3], p) > -1.0) {
                    da[(y * n + x) as usize] = true;
                }
            }
        }
    }
    let zahl = da.iter().filter(|d| **d).count().max(1) as f32;
    let mitte = [0, 1, 2].map(|c| b.px.iter().zip(&da).filter(|x| *x.1).map(|x| x.0[c]).sum::<f32>() / zahl);
    for quer in [1i32, n] {
        let alt = da.clone();
        for k in (0..n * n).filter(|&k| !alt[k as usize]) {
            let (hier, erste) = if quer == 1 { (k % n, k - k % n) } else { (k / n, k % n) };
            da[k as usize] = ((hier - 12).max(0)..=(hier + 12).min(n - 1)).any(|i| alt[(erste + i * quer) as usize]);
        }
    }
    b.px.iter_mut().zip(&da).filter(|x| !*x.1).for_each(|x| *x.0 = mitte);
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

pub(crate) fn bild(quelle: &str, args: &[String]) -> Result<String, String> {
    let ziel = wert(args, "--out").ok_or("--out ZIEL.jxl oder ZIEL.png fehlt")?;
    let art = wert(args, "--art").unwrap_or("farbe");
    let zahl = |n: &str, sonst: usize| wert(args, n).map_or(Ok(sonst), |s| s.parse::<usize>().map_err(|_| format!("{n}: eine Zahl erwartet")));
    let mut b = lesen(quelle)?;
    for (n, f) in [("--putzen", putzen as fn(&mut Bild, [usize; 4]) -> Result<(), String>), ("--gruen", gruen)] {
        for r in wert(args, n).into_iter().flat_map(|s| s.split(';')) {
            let z: Vec<usize> = r.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            f(&mut b, z.try_into().map_err(|_| format!("{n}: \"{r}\" statt X,Y,B,H"))?)?;
        }
    }
    if let Some(s) = wert(args, "--nur") {
        let mut netze = Vec::new();
        for d in s.split(',') {
            let c = plat::read_file(d).ok_or_else(|| format!("kann {d} nicht lesen"))?;
            netze.extend(LeveledCell::decode(&c).map_err(|e| format!("{d}: {e}"))?.cell.meshes);
        }
        nur(&mut b, &netze);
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
