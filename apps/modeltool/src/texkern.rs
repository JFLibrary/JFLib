// texkern -- (GAME2 before wave 5, S33) a document's images as the world's textures: render3d's levels, then BC7 or RGBA8 in KTX2

use alloc::string::String;
use alloc::vec::Vec;

use render3d::ktx2::Ktx2;
use render3d::{TexelFormat, TextureData};

use crate::texquelle::{TexSource, fnv, source_key};

/// (S33) a document's own images as textures: render3d's levels, then BC7 (img_dds at `bc7`'s level) or RGBA8 in KTX2
pub struct DocTextures {
    pub bc7: Option<u32>,
    /// the levels key() made, for file(): the texture's side, its colour space
    levels: Vec<Vec<u8>>,
    size: u32,
    srgb: bool,
    mip_us: u64,
    encode_us: u64,
}

impl DocTextures {
    pub fn new(bc7: Option<u32>) -> DocTextures {
        DocTextures { bc7, levels: Vec::new(), size: 0, srgb: false, mip_us: 0, encode_us: 0 }
    }
}

impl TexSource for DocTextures {
    fn same(&mut self, doc: &gltf::Document, a: usize, b: usize) -> bool {
        let (x, y) = (&doc.images[a], &doc.images[b]);
        (x.width, x.height) == (y.width, y.height) && x.rgba == y.rgba
    }

    fn key(&mut self, doc: &gltf::Document, image: usize, srgb: bool, nearest: bool) -> Result<u128, String> {
        let im = &doc.images[image];
        let t = plat::time_us();
        self.levels = render3d::mip_chain(&TextureData { width: im.width, height: im.height, rgba: &im.rgba, srgb, nearest });
        if self.levels.is_empty() {
            return Err(String::from("kein Bild"));
        }
        self.size = 1u32 << (self.levels.len() as u32 - 1).min(31);
        self.srgb = srgb;
        self.mip_us += plat::time_us() - t;
        Ok(source_key(&self.levels, srgb, nearest, self.bc7))
    }

    fn file(&mut self) -> Result<(u64, Vec<u8>), String> {
        let t = plat::time_us();
        let levels = core::mem::take(&mut self.levels);
        let (size, srgb) = (self.size, self.srgb);
        let ktx = match self.bc7 {
            Some(q) => {
                let mut blocks = Vec::with_capacity(levels.len());
                for (i, l) in levels.iter().enumerate() {
                    blocks.push(render3d::rgba_to_bc7(l, (size >> i).max(1), q).ok_or("BC7")?);
                }
                Ktx2 { format: TexelFormat::Bc7, srgb, size, levels: blocks }
            }
            None => Ktx2 { format: TexelFormat::Rgba8, srgb, size, levels },
        };
        self.encode_us += plat::time_us() - t;
        let bytes = ktx.write().ok_or("nicht im KTX2 der Untermenge")?;
        Ok((fnv(&bytes), bytes))
    }

    fn times(&self) -> (u64, u64) {
        (self.mip_us, self.encode_us)
    }
}

/// --bc7's word as img_dds' level (Some(None): RGBA8, nothing encoded; None: not one of them)
pub fn bc7_level(s: &str) -> Option<Option<u32>> {
    match s {
        "schnell" => Some(Some(img_dds::BCQ_FAST)),
        "normal" => Some(Some(img_dds::BCQ_NORMAL)),
        "gruendlich" => Some(Some(img_dds::BCQ_SLOW)),
        "aus" => Some(None),
        _ => None,
    }
}
