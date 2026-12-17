// ---------------------------------------------------------------- the clouds' field (engine wave 1; air.rs, docs/RENDER3D.md "Luft")
//
// Appended after air_over.wgsl to the shaders that see the clouds or their shadows: look.wgsl (the sun's visibility) and air.wgsl
// (the sky).  The shader declares `air_noise` (the renderer's tiles: x puffs, y their fine edge, z soft banks, w finer ones, each channel's
// values spread evenly over 0 ..= 1) and `air_rep`, a repeating sampler.

// how much cloud there is over the place q (relative to the origin, in the layer): above the threshold air.cloud.z the sky is covered.
// Two tiles, the second larger and turned: together they do not repeat
fn cloud_field(q: vec2f, lod: f32) -> f32 {
    let a = textureSampleLevel(air_noise, air_rep, q * air.cloud_n.x + air.cloud_n.yz, lod);
    let m = air.cloud_m;
    let b = textureSampleLevel(air_noise, air_rep, vec2f(q.x * m.x + q.y * m.y, q.y * m.x - q.x * m.y) + m.zw, 0.0).z;
    return a.x + (a.y - 0.5) * 0.10 + (b - 0.5) * 0.45;
}

// the share of the sun that the clouds let through to p (relative to the origin): sun's visibility times this
fn cloud_shadow(p: vec3f) -> f32 {
    if air.cloud_n.w == 0.0 {
        return 1.0;
    }
    let up = max(air.cloud.x + 0.35 * air.cloud.y - p.y, 0.0);
    let q = p.xz + air.sun.xz * (up / max(air.sun.y, 0.05));
    let c = smoothstep(-0.06, 0.16, cloud_field(q, 1.0) - air.cloud.z);
    return 1.0 - air.cloud_n.w * c;
}
