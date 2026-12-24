// ---------------------------------------------------------------- the clouds' field (engine wave 1; air.rs, docs/RENDER3D.md "Luft")
//
// Appended after air_over.wgsl to the shaders that see the clouds or their shadows: look.wgsl (the sun's visibility) and air.wgsl
// (the sky).  The shader declares `air_noise` (layer 0, the renderer's tiles: x puffs, y the heaps on them, z soft banks, w finer ones, each
// channel's values spread evenly over 0 ..= 1; layer 1, the map of clouds with a body, air_body.wgsl) and `air_rep`, a repeating sampler.

// how much cloud there is over the place q (relative to the origin, in the layer): where the sum of both is above the threshold
// air.cloud.z the sky is covered.
// Two tiles, the second larger and turned: together they do not repeat
fn cloud_puffs(q: vec2f, lod: f32) -> f32 {
    return textureSampleLevel(air_noise, air_rep, q * air.cloud_n.x + air.cloud_n.yz, 0, lod).x;
}

fn cloud_large(q: vec2f) -> f32 {
    let m = air.cloud_m;
    return (textureSampleLevel(air_noise, air_rep, vec2f(q.x * m.x + q.y * m.y, q.y * m.x - q.x * m.y) + m.zw, 0, 0.0).z - 0.5) * 0.45;
}

// (GAME2, the region) clouds with a body: how high the clouds stand over their base at the place q (relative to the origin), in metres; below 0
// beside a cloud, the farther the lower; y: how heavy the cloud is (0 ..= 1), z: how much veil lies high above; w: metres to that surface for a metre up or
// down (1: it lies flat, small: a steep flank)
fn body_map(q: vec2f, lod: f32) -> vec4f {
    let m = textureSampleLevel(air_noise, air_rep, q * air.body.x + air.body.yz, 1, lod);
    return vec4f((m.x * 2.0 - 1.0) * air.cloud.y + air.body_m.x, m.yzw);
}

// the wind on wide water, 0.5 ..= 1.6: here it roughens it, there it lies smooth, in patches some hundred metres and some kilometres wide that go with
// the clouds
fn body_gusts(q: vec2f) -> f32 {
    let u = q * air.body.x + air.body.yz;
    let a = textureSampleLevel(air_noise, air_rep, u.yx * 29.0, 0, 1.0).z;
    let b = textureSampleLevel(air_noise, air_rep, u * vec2f(9.0, 13.0), 0, 0.0).w;
    let c = textureSampleLevel(air_noise, air_rep, u * 4.0, 0, 0.0).z;
    return mix(0.5, 1.6, smoothstep(0.22, 0.78, 0.34 * a + 0.26 * b + 0.40 * c));
}

// the same for their shadows: the sun's way through the layer looked at in three heights
fn body_shadow(p: vec3f) -> f32 {
    let lean = air.sun.xz / max(air.sun.y, 0.05);
    let rag = (textureSampleLevel(air_noise, air_rep, ((p.xz + lean * max(air.cloud.x - p.y, 0.0)) * air.body.x + air.body.yz) * air.body_m.y, 0, 1.0).y - 0.5) * 130.0;
    var most = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let f = 0.05 + 0.13 * f32(i * i);
        let y = f * air.cloud.y;
        let up = air.cloud.x + y - p.y;
        // (what stands higher than this has it below itself)
        let at = body_map(p.xz + lean * max(up, 0.0), 0.0);
        most = max(most, smoothstep(40.0, 170.0, at.x - y + rag) * smoothstep(-60.0, 60.0, up));
    }
    return 1.0 - air.cloud_n.w * most;
}

// the share of the sun that the clouds let through to p (relative to the origin): sun's visibility times this
fn cloud_shadow(p: vec3f) -> f32 {
    if air.cloud_n.w == 0.0 {
        return 1.0;
    }
    if air.body.w > 0.0 {
        return body_shadow(p);
    }
    let up = max(air.cloud.x + 0.35 * air.cloud.y - p.y, 0.0);
    let q = p.xz + air.sun.xz * (up / max(air.sun.y, 0.05));
    let c = smoothstep(-0.06, 0.16, cloud_puffs(q, 1.0) + cloud_large(q) - air.cloud.z);
    return 1.0 - air.cloud_n.w * c;
}
