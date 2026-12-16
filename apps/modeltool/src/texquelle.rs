// texquelle -- (GAME2 before wave 5, S33) where a bake's textures come from, and the hashes that say which is which

use alloc::string::String;
use alloc::vec::Vec;

/// (S33) where a bake's textures come from
pub trait TexSource {
    /// whether two images of the document have the same texels (one texture then)
    fn same(&mut self, doc: &gltf::Document, a: usize, b: usize) -> bool;
    /// the key of an image's texture (its levels, its colour space, its filter, how it is encoded: source_key)
    fn key(&mut self, doc: &gltf::Document, image: usize, srgb: bool, nearest: bool) -> Result<u128, String>;
    /// the file of the texture key() was asked for last: its hash (fnv) and its bytes (empty: the caller has the file)
    fn file(&mut self) -> Result<(u64, Vec<u8>), String>;
    /// the time spent on levels and on encoding (microseconds)
    fn times(&self) -> (u64, u64) {
        (0, 0)
    }
}

/// (GAME2 before wave 5) the key of a texture's source: its levels as add_texture would upload them, its colour space, its
/// filter, the encoder's level (two FNV-1a hashes of 64 bits)
pub fn source_key(levels: &[Vec<u8>], srgb: bool, nearest: bool, bc7: Option<u32>) -> u128 {
    let mut a: u64 = 0xcbf2_9ce4_8422_2325;
    let mut b: u64 = 0x6c62_272e_07bb_0142;
    let mut eat = |x: u8| {
        a = (a ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
        b = (b ^ x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    };
    eat(srgb as u8);
    eat(nearest as u8);
    for x in bc7.map_or(u32::MAX, |q| q).to_le_bytes() {
        eat(x);
    }
    for l in levels {
        for x in (l.len() as u64).to_le_bytes() {
            eat(x);
        }
        for &x in l {
            eat(x);
        }
    }
    ((a as u128) << 64) | b as u128
}

/// FNV-1a over bytes
pub fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h = (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
