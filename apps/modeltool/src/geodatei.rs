// geodatei -- (GAME2 before wave 5, S33) the files between the stages of a bake (README, "Der Vorrat"): what a script built
// (.geo: geo.rs writes it, zellstufe.rs reads it) and what a texture's file is (textur.txt: geotex.rs writes it, zellstufe.rs
// and weltbau.rs read it)
//
// A .geo file: "JFGEO001", the length of what follows decompressed (u64), then Zstandard at its fastest level.  Inside,
// little-endian: the model's name; the materials (name, linear colour, opacity, metallic, roughness, the generator's key of its
// texture or nothing); per part its name, its material, its counts; then every part's positions, normals, uvs (f32) and indices
// (u32) one after the other, each kind in four byte planes (the compressor sees what is alike).  The parts of a figure (model.skin)
// are counted, not kept: they are not the world's.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const MAGIC: &[u8; 8] = b"JFGEO001";

/// a material as the bake needs it: glTF's factors, linear; `texture` the generator's key (texgen::TexSpec::key), empty without
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeoMaterial {
    pub name: String,
    pub color: [f32; 3],
    pub alpha: f32,
    pub metallic: f32,
    pub roughness: f32,
    pub texture: String,
}

/// a part: a mesh in the world's frame with a material
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeoPart {
    pub name: String,
    pub material: u32,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// what a run built
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geo {
    pub name: String,
    pub materials: Vec<GeoMaterial>,
    pub parts: Vec<GeoPart>,
    /// parts left out for their skin
    pub skinned: u32,
}

fn put_str(w: &mut Vec<u8>, s: &str) {
    w.extend_from_slice(&(s.len() as u32).to_le_bytes());
    w.extend_from_slice(s.as_bytes());
}

/// words in four byte planes
fn put_planes(w: &mut Vec<u8>, words: &[u32]) {
    for s in [0, 8, 16, 24] {
        w.extend(words.iter().map(|x| (*x >> s) as u8));
    }
}

/// bytes read one after the other; every read checked
struct R<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.b.len()).ok_or("abgeschnitten")?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn u32(&mut self) -> Result<u32, String> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn text(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| String::from("kein UTF-8"))
    }

    fn planes(&mut self, n: usize) -> Result<Vec<u32>, String> {
        let b = self.take(n.checked_mul(4).ok_or("zu lang")?)?;
        Ok((0..n).map(|k| b[k] as u32 | (b[n + k] as u32) << 8 | (b[2 * n + k] as u32) << 16 | (b[3 * n + k] as u32) << 24).collect())
    }
}

impl Geo {
    /// the triangles of the parts
    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.indices.len() / 3).sum()
    }

    /// the content before it is compressed
    pub fn raw(&self) -> Vec<u8> {
        let mut w = Vec::new();
        put_str(&mut w, &self.name);
        w.extend_from_slice(&self.skinned.to_le_bytes());
        w.extend_from_slice(&(self.materials.len() as u32).to_le_bytes());
        for m in &self.materials {
            put_str(&mut w, &m.name);
            for x in [m.color[0], m.color[1], m.color[2], m.alpha, m.metallic, m.roughness] {
                w.extend_from_slice(&x.to_bits().to_le_bytes());
            }
            put_str(&mut w, &m.texture);
        }
        w.extend_from_slice(&(self.parts.len() as u32).to_le_bytes());
        for p in &self.parts {
            put_str(&mut w, &p.name);
            for x in [p.material, p.positions.len() as u32, p.indices.len() as u32] {
                w.extend_from_slice(&x.to_le_bytes());
            }
        }
        let f3 = |f: &dyn Fn(&GeoPart) -> &Vec<[f32; 3]>| -> Vec<u32> { self.parts.iter().flat_map(|p| f(p).iter().flatten().map(|x| x.to_bits())).collect() };
        put_planes(&mut w, &f3(&|p| &p.positions));
        put_planes(&mut w, &f3(&|p| &p.normals));
        let uv: Vec<u32> = self.parts.iter().flat_map(|p| p.uvs.iter().flatten().map(|x| x.to_bits())).collect();
        put_planes(&mut w, &uv);
        let ix: Vec<u32> = self.parts.iter().flat_map(|p| p.indices.iter().copied()).collect();
        put_planes(&mut w, &ix);
        w
    }

    /// the file's bytes from raw()
    pub fn pack(raw: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(raw.len() as u64).to_le_bytes());
        out.extend_from_slice(&compress::zstd::compress(raw, 1));
        out
    }

    /// a file's bytes -> what was built (never panics; Err with what is wrong)
    pub fn decode(b: &[u8]) -> Result<Geo, String> {
        if b.len() < 16 || &b[..8] != MAGIC {
            return Err(String::from("keine .geo-Datei (JFGEO001)"));
        }
        let mut n = [0u8; 8];
        n.copy_from_slice(&b[8..16]);
        let n = u64::from_le_bytes(n);
        if n > 1 << 33 {
            return Err(String::from(".geo: zu groß"));
        }
        let raw = compress::zstd::decompress(&b[16..], n as usize).filter(|r| r.len() as u64 == n).ok_or(".geo: lässt sich nicht entpacken")?;
        Geo::from_raw(&raw).map_err(|e| format!(".geo: {e}"))
    }

    fn from_raw(raw: &[u8]) -> Result<Geo, String> {
        let mut r = R { b: raw, at: 0 };
        let mut g = Geo { name: r.text()?, skinned: r.u32()?, ..Geo::default() };
        let nm = r.u32()? as usize;
        for _ in 0..nm {
            let name = r.text()?;
            let (color, alpha, metallic, roughness) = ([r.f32()?, r.f32()?, r.f32()?], r.f32()?, r.f32()?, r.f32()?);
            g.materials.push(GeoMaterial { name, color, alpha, metallic, roughness, texture: r.text()? });
        }
        let np = r.u32()? as usize;
        let mut counts = Vec::new();
        let (mut nv, mut ni) = (0usize, 0usize);
        for _ in 0..np {
            let name = r.text()?;
            let (material, v, i) = (r.u32()?, r.u32()? as usize, r.u32()? as usize);
            if material as usize >= g.materials.len() || i % 3 != 0 {
                return Err(String::from("ein Teil ohne Material oder mit halben Dreiecken"));
            }
            nv += v;
            ni += i;
            counts.push((v, i));
            g.parts.push(GeoPart { name, material, ..GeoPart::default() });
        }
        let pos = r.planes(nv * 3)?;
        let nor = r.planes(nv * 3)?;
        let uvs = r.planes(nv * 2)?;
        let idx = r.planes(ni)?;
        if r.at != raw.len() {
            return Err(String::from("Bytes nach dem Ende"));
        }
        let v3 = |s: &[u32]| -> Vec<[f32; 3]> { s.chunks_exact(3).map(|c| [f32::from_bits(c[0]), f32::from_bits(c[1]), f32::from_bits(c[2])]).collect() };
        let (mut v, mut i) = (0usize, 0usize);
        for (p, (cv, ci)) in g.parts.iter_mut().zip(counts) {
            p.positions = v3(&pos[3 * v..3 * (v + cv)]);
            p.normals = v3(&nor[3 * v..3 * (v + cv)]);
            p.uvs = uvs[2 * v..2 * (v + cv)].chunks_exact(2).map(|c| [f32::from_bits(c[0]), f32::from_bits(c[1])]).collect();
            p.indices = idx[i..i + ci].to_vec();
            if p.indices.iter().any(|&x| x as usize >= cv) {
                return Err(format!("{}: ein Index hinter den Punkten", p.name));
            }
            v += cv;
            i += ci;
        }
        Ok(g)
    }
}

/// the maps of a generated texture, in the order the glTF's images have them
pub const KARTEN: [&str; 3] = ["farbe", "normale", "orm"];

/// one of a texture's maps as a file
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TexKarte {
    /// SHA-256 of the texels (two images with the same are one texture)
    pub texel: String,
    /// the source's key (zellkern::source_key), the file's hash (zellkern::fnv), its SHA-256 and length
    pub key: u128,
    pub fnv: u64,
    pub sha: String,
    pub len: u64,
}

/// a generated texture in the store: ORT.txt says this, the files beside it are ORT.farbe.ktx2, ORT.normale.ktx2, ORT.orm.ktx2
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TexDatei {
    /// the generator's key
    pub spec: String,
    pub size: u32,
    /// its alpha cuts out (the material is MASK)
    pub cutout: bool,
    pub karten: [TexKarte; 3],
}

impl TexDatei {
    pub fn encode(&self) -> String {
        let mut t = format!("textur 1\nspec {}\ngroesse {}\nausschnitt {}\n", self.spec, self.size, self.cutout as u8);
        for (n, k) in KARTEN.iter().zip(&self.karten) {
            t.push_str(&format!("{n} {} {:032x} {:016x} {} {}\n", k.texel, k.key, k.fnv, k.sha, k.len));
        }
        t
    }

    pub fn decode(t: &str) -> Result<TexDatei, String> {
        let mut d = TexDatei::default();
        let mut seen = 0;
        for l in t.lines() {
            let Some((head, rest)) = l.split_once(' ') else { continue };
            match head {
                "spec" => d.spec = String::from(rest),
                "groesse" => d.size = rest.parse().map_err(|_| "groesse")?,
                "ausschnitt" => d.cutout = rest == "1",
                _ => {
                    let Some(k) = KARTEN.iter().position(|n| *n == head) else { continue };
                    let w: Vec<&str> = rest.split(' ').collect();
                    if w.len() != 5 {
                        return Err(format!("{head}: {} Felder", w.len()));
                    }
                    d.karten[k] = TexKarte { texel: String::from(w[0]), key: u128::from_str_radix(w[1], 16).map_err(|_| "Schlüssel")?, fnv: u64::from_str_radix(w[2], 16).map_err(|_| "Hash")?,
                                             sha: String::from(w[3]), len: w[4].parse().map_err(|_| "Länge")? };
                    seen += 1;
                }
            }
        }
        if seen != 3 || d.size == 0 {
            return Err(String::from("eine Textur ohne ihre drei Karten"));
        }
        Ok(d)
    }
}

/// bytes as hex
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// a file written whole: plat writes it beside its place and renames it there, so a reader sees the old one or the new one;
/// tried again for a few seconds (Windows refuses while another program has the old one open: a reader in the middle, a virus
/// scanner)
pub fn write_whole(path: &str, bytes: &[u8]) -> Result<(), String> {
    for k in 0..60 {
        if plat::write_file(path, bytes) {
            return Ok(());
        }
        plat::sleep_ms(if k < 10 { 5 } else { 100 });
    }
    Err(format!("kann {path} nicht schreiben"))
}

/// the value after an option
pub fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

/// the values after every place an option stands
pub fn args_of<'a>(args: &'a [String], name: &str) -> Vec<&'a str> {
    args.iter().enumerate().filter(|(_, a)| *a == name).filter_map(|(i, _)| args.get(i + 1)).map(|s| s.as_str()).collect()
}
