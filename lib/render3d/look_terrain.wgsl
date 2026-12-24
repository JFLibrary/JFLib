
// ---------------------------------------------------------------- the terrain in the picture of style 1 (GAME2 wave 2b)
//
// Appended to draw.wgsl, terrain.wgsl and look.wgsl (lib.rs TERRAIN_LOOK_WGSL).  fs_terrain's layers and weights, shaded by
// look_shade (soft shadows, the sky light, linear light for the HDR passes); with look.terrain.x on steep slopes each layer
// also projected along x and along z (uv (z, -y) and (x, -y)), the three blended by the normal's components to the fourth
// (triplanar), and with look.terrain.y the layers' normal maps on each projection (the frame of each from its derivatives,
// as bumped() does for a mesh).  fs_terrain_look_split: the light apart for the ambient occlusion (look_split).

// a layer k's projection p (0 from above, 1 along x, 2 along z) at world: its uv and their derivatives (s: the layer's scale,
// o its offset in x and z, ty in y)
struct TerrainUv {
    uv: vec2f,
    dx: vec2f,
    dy: vec2f,
}

fn tl_uv(p: u32, s: f32, o: vec2f, ty: f32, world: vec3f, px: vec3f, py: vec3f) -> TerrainUv {
    var out: TerrainUv;
    out.uv = world.xz * s + o;
    out.dx = px.xz * s;
    out.dy = py.xz * s;
    if p == 1u {
        out.uv = vec2f(world.z * s + o.y, ty - world.y * s);
        out.dx = vec2f(px.z, -px.y) * s;
        out.dy = vec2f(py.z, -py.y) * s;
    } else if p == 2u {
        out.uv = vec2f(world.x * s + o.x, ty - world.y * s);
        out.dx = vec2f(px.x, -px.y) * s;
        out.dy = vec2f(py.x, -py.y) * s;
    }
    return out;
}

// what a point of the terrain is made of: its material, colour, shading normal
struct TerrainFace {
    m: Material,
    color: vec3f,
    normal: vec3f,
}

// the terrain's point: fs_terrain's weights, the layers over their projections, a material as the first layer's says
fn terrain_face(f: TerrainOut, px: vec3f, py: vec3f) -> TerrainFace {
    var w = max(f.weights, vec4f(0.0));
    let top = max(max(w.x, w.y), max(w.z, w.w));
    w = max(w - vec4f(top * terrain.morph.w), vec4f(0.0));
    let sum = w.x + w.y + w.z + w.w;
    if sum > 0.0 {
        w = w * (1.0 / sum);
    } else {
        w = vec4f(1.0, 0.0, 0.0, 0.0);
    }
    let ng = normalize(f.normal);
    var tw = vec3f(0.0, 1.0, 0.0);
    if look.terrain.x != 0.0 {
        let a = abs(ng);
        var t = a * a;
        t = t * t;
        // (small shares left out: no samples for them)
        t = max(t / (t.x + t.y + t.z) - vec3f(0.02), vec3f(0.0));
        tw = t / (t.x + t.y + t.z);
    }
    // the layers (look.terrain.w: 4) over their projections (1, or 3 for triplanar) in one loop: one copy of the texture
    // lookups in the shader.  Each layer's colour and shading normal times its weight over the projections' weights tw
    var c = vec3f(0.0);
    var n = vec3f(0.0);
    let np = select(1u, 3u, look.terrain.x != 0.0);
    let count = u32(look.terrain.w) * np;
    for (var i = 0u; i < count; i++) {
        let k = i / np;
        let p = i - k * np;
        let wl = w[k];
        let t = select(select(tw.z, tw.x, p == 1u), tw.y, p == 0u);
        if !(wl > 0.0) || !(t > 0.0) {
            continue;
        }
        let l = terrain.layers[k];
        let m = materials[l.x];
        let u = tl_uv(p, bitcast<f32>(l.y), vec2f(bitcast<f32>(l.z), bitcast<f32>(l.w)), look.terrain_y[k], f.world, px, py);
        c = c + base_color(m, u.uv, u.dx, u.dy).xyz * t * wl;
        if look.terrain.y != 0.0 && m.textures.z != NO_TEXTURE {
            let tn = (sample_texture(m.textures.z, u.uv, u.dx, u.dy).xyz * 2.0 - 1.0) * vec3f(m.normal_scale, m.normal_scale, 1.0);
            n = n + bumped(ng, tn, px, py, u.dx, u.dy) * t * wl;
        } else {
            n = n + ng * t * wl;
        }
    }
    if !(dot(n, n) > 0.0) {
        n = ng;
    }
    let l0 = terrain.layers[0];
    let l1 = terrain.layers[1];
    let l2 = terrain.layers[2];
    let l3 = terrain.layers[3];
    let m0 = materials[l0.x];
    let m1 = materials[l1.x];
    let m2 = materials[l2.x];
    let m3 = materials[l3.x];
    var m = m0;
    m.roughness = m0.roughness * w.x + m1.roughness * w.y + m2.roughness * w.z + m3.roughness * w.w;
    m.metallic = m0.metallic * w.x + m1.metallic * w.y + m2.metallic * w.z + m3.metallic * w.w;
    m.emissive = m0.emissive * w.x + m1.emissive * w.y + m2.emissive * w.z + m3.emissive * w.w;
    m.textures = vec4u(NO_TEXTURE);
    m.emissive_texture = NO_TEXTURE;
    m.flags = m.flags & ~DETAIL;
    return TerrainFace(m, c * (1.0 + f.tint), n);
}

fn terrain_look(f: TerrainOut, px: vec3f, py: vec3f) -> LookLight {
    let t = terrain_face(f, px, py);
    return look_shade(terrain.layers[0].x, t.m, vec4f(t.color, 1.0), t.normal, vec2f(0.0), f.world, vec2f(0.0), vec2f(0.0), px, py, false, f.position.xy);
}

@fragment
fn fs_terrain_look(f: TerrainOut) -> @location(0) vec4f {
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    return look_out(terrain_look(f, px, py));
}

@fragment
fn fs_terrain_look_split(f: TerrainOut) -> LookSplit {
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    return look_split(terrain_look(f, px, py));
}
