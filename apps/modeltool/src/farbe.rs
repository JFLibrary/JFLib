// farbe -- (GAME2 before wave 5, S33) a colour of the scripts as glTF and the renderer take it

/// sRGB 0 ..= 1 to linear (glTF's and render3d's colours are linear); rt's portable pow, the same everywhere
pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { pow((c + 0.055) / 1.055, 2.4) }
}

#[cfg(not(target_arch = "wasm32"))]
fn pow(x: f64, y: f64) -> f64 {
    rt::portable::math::pow(x, y)
}

#[cfg(target_arch = "wasm32")]
fn pow(x: f64, y: f64) -> f64 {
    rt::x87::pow(x, y)
}
