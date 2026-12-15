// bild -- (GAME2 before wave 5, S33) RGBA rows as a PNG, on their own because the textures of a bake need only this of
// render.rs and no renderer (the bake's cache keys a texture by the sources it was made with)

use alloc::vec::Vec;

/// RGBA rows as a PNG (img_png takes B, G, R, x)
pub fn png(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut bgrx = Vec::with_capacity(rgba.len());
    for p in rgba.chunks_exact(4) {
        bgrx.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    img_png::encode(&bgrx, w as usize, h as usize, w as usize * 4, false)
}

/// (GAME2 wave 4b) RGBA rows as a PNG with its alpha (straight; png() drops it): the albedo of a texture that cuts out (leaves)
pub fn png_rgba(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut sf = gfx::Surface::new(w as i32, h as i32, gfx::FMT_ARGB);
    let ds = sf.stride as usize;
    for y in 0..h as usize {
        for x in 0..w as usize {
            let k = (y * w as usize + x) * 4;
            let p = &rgba[k..k + 4];
            sf.px[y * ds + x * 4..y * ds + x * 4 + 4].copy_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    img_png::enc::encode_default(&sf).unwrap_or_default()
}
