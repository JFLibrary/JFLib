
// ---------------------------------------------------------------- the terrain in the picture of style 1 (GAME2 wave 2b)
//
// Appended to draw.wgsl, terrain.wgsl and look.wgsl (lib.rs TERRAIN_LOOK_WGSL).  fs_terrain's layers and weights, shaded by
// look_shade (soft shadows, the sky light, linear light for the HDR passes); with look.terrain.x on steep slopes each layer
// also projected along x and along z (uv (z, -y) and (x, -y)), the three blended by the normal's components to the fourth
// (triplanar), and with look.terrain.y the layers' normal maps on each projection (the frame of each from its derivatives,
// as bumped() does for a mesh).  fs_terrain_look_split: the light apart for the ambient occlusion (look_split).

// a layer's colour and shading normal times its weight wl over the projections' weights tw (y: from above, x, z: the sides);
// ty: the offset of its uv in y
struct TerrainLayerLight {
    color: vec3f,
    normal: vec3f,
}

fn tl_layer(l: vec4u, ty: f32, wl: f32, tw: vec3f, world: vec3f, px: vec3f, py: vec3f, ng: vec3f) -> TerrainLayerLight {
    var out: TerrainLayerLight;
    out.color = vec3f(0.0);
    out.normal = vec3f(0.0);
    if !(wl > 0.0) {
        return out;
    }
    let m = materials[l.x];
    let s = bitcast<f32>(l.y);
    let ox = bitcast<f32>(l.z);
    let oz = bitcast<f32>(l.w);
    let normals = look.terrain.y != 0.0 && m.textures.z != NO_TEXTURE;
    for (var p = 0u; p < 3u; p++) {
        let t = select(select(tw.z, tw.x, p == 1u), tw.y, p == 0u);
        if t > 0.0 {
            var uv = world.xz * s + vec2f(ox, oz);
            var dx = px.xz * s;
            var dy = py.xz * s;
            if p == 1u {
                uv = vec2f(world.z * s + oz, ty - world.y * s);
                dx = vec2f(px.z, -px.y) * s;
                dy = vec2f(py.z, -py.y) * s;
            } else if p == 2u {
                uv = vec2f(world.x * s + ox, ty - world.y * s);
                dx = vec2f(px.x, -px.y) * s;
                dy = vec2f(py.x, -py.y) * s;
            }
            out.color = out.color + base_color(m, uv, dx, dy).xyz * t;
            if normals {
                let tn = (sample_texture(m.textures.z, uv, dx, dy).xyz * 2.0 - 1.0) * vec3f(m.normal_scale, m.normal_scale, 1.0);
                out.normal = out.normal + bumped(ng, tn, px, py, dx, dy) * t;
            } else {
                out.normal = out.normal + ng * t;
            }
        }
    }
    out.color = out.color * wl;
    out.normal = out.normal * wl;
    return out;
}

// the terrain's point: fs_terrain's weights, the layers over their projections, shaded as the first layer's material says
fn terrain_look(f: TerrainOut, px: vec3f, py: vec3f) -> LookLight {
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
    let l0 = terrain.layers[0];
    let l1 = terrain.layers[1];
    let l2 = terrain.layers[2];
    let l3 = terrain.layers[3];
    let ty = look.terrain_y;
    let a0 = tl_layer(l0, ty.x, w.x, tw, f.world, px, py, ng);
    let a1 = tl_layer(l1, ty.y, w.y, tw, f.world, px, py, ng);
    let a2 = tl_layer(l2, ty.z, w.z, tw, f.world, px, py, ng);
    let a3 = tl_layer(l3, ty.w, w.w, tw, f.world, px, py, ng);
    let c = a0.color + a1.color + a2.color + a3.color;
    var n = a0.normal + a1.normal + a2.normal + a3.normal;
    if !(dot(n, n) > 0.0) {
        n = ng;
    }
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
    return look_shade(l0.x, m, vec4f(c, 1.0), n, vec2f(0.0), f.world, vec2f(0.0), vec2f(0.0), px, py, false, f.position.xy);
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
