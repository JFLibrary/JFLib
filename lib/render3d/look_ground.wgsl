// ---------------------------------------------------------------- a terrain with a map on it (GAME2, the region; ground_map.rs, docs/RENDER3D.md "Bodenkarte")
//
// Appended to draw.wgsl, terrain.wgsl, look.wgsl and look_terrain.wgsl (lib.rs GROUND_WGSL).  Where the map has a share a point's colour, normal and
// wetness come from it, near by with the pattern, the relief and the roughness of its materials; where it has none the terrain's layers show
// (terrain_face).  Boxes that are open (Scene::set_terrain_holes) are left out.
//
// Which level: the texels of level k are `spacing` 2^k wide, a pixel at a distance d is d ground_s.z wide across the line of sight; the level whose
// texels are nearest to that, at least the finest whose window reaches the point.  Over the last part of the way to the next level both are read and
// mixed.  A tile that is not there (or only partly: it fades in) leaves its rest to the next coarser level.  The mips below a level's texels and the
// samples along a slanted footprint are the sampler's (textureSampleGrad).

struct GroundAt {
    // the colour, the map's share
    color: vec4f,
    // the normal's x and z, how high it lies (m), how wet it is
    shape: vec4f,
    // the finest level that counted
    level: u32,
}

// how much of level k is there about the place u (its texels from the window's first): all the tiles a filter `r` texels wide touches
fn ground_there(k: u32, u: vec2f, r: f32) -> f32 {
    let a = vec2i(floor((u - r) * (1.0 / GROUND_TILE)));
    let b = vec2i(floor((u + r) * (1.0 / GROUND_TILE)));
    var w = ground_tile(k, a);
    if a.x != b.x {
        w = min(w, ground_tile(k, vec2i(b.x, a.y)));
    }
    if a.y != b.y {
        w = min(w, ground_tile(k, vec2i(a.x, b.y)));
        if a.x != b.x {
            w = min(w, ground_tile(k, b));
        }
    }
    return w;
}

// the map at p (relative to the origin); dx, dy: how it moves from pixel to pixel; d: from the eye
fn ground_look(p: vec2f, dx: vec2f, dy: vec2f, d: f32) -> GroundAt {
    var out: GroundAt;
    out.color = vec4f(0.0);
    out.shape = vec4f(0.0);
    let levels = u32(terrain.ground_n.x);
    out.level = levels - 1u;
    let half = 0.5 * terrain.ground_s.w;
    // (the windows lie about the eye: the finest's middle says how far out a place is)
    let a0 = terrain.ground_at[0];
    let far = abs((p - a0.xy) * a0.z - half);
    let wide = max(max(far.x, far.y) / (0.94 * half), 1.0);
    let lod = max(log2(max(d * terrain.ground_f.x, 1.0)), log2(wide));
    let first = min(u32(lod), levels - 1u);
    let over = smoothstep(0.55, 1.0, lod - f32(first));
    var rest = 1.0;
    for (var k = first; k < levels; k++) {
        let a = terrain.ground_at[k];
        let u = (p - a.xy) * a.z;
        let gx = dx * a.z;
        let gy = dy * a.z;
        let reach = clamp(0.5 * max(max(abs(gx.x), abs(gx.y)), max(abs(gy.x), abs(gy.y))), 0.5, 12.0);
        var part = ground_there(k, u, reach);
        if k == first && k + 1u < levels {
            part = min(part, 1.0 - over);
        }
        if k + 1u == levels {
            part = min(part * 1e4, 1.0);
        }
        part = rest * part;
        if part < 0.002 {
            continue;
        }
        let uv = u * terrain.ground_f.y + terrain.ground_ring[k].xy;
        let s = terrain.ground_f.y;
        out.color += part * textureSampleGrad(ground_color, smp, uv, k, gx * s, gy * s);
        let n = textureSampleGrad(ground_shape, smp, uv, k, gx * s, gy * s).xy * 2.0 - 1.0;
        let h = textureSampleGrad(ground_shape, smp, uv, k + levels, gx * s, gy * s).xy;
        out.shape += part * vec4f(n, h.x * 64.0, h.y);
        if rest > 0.998 {
            out.level = k;
        }
        rest -= part;
        if rest < 0.004 {
            break;
        }
    }
    // (what was not there at all: as if the rest were as what was)
    let all = 1.0 - rest;
    if all > 0.01 && rest > 0.004 {
        out.color = out.color / all;
        out.shape = out.shape / all;
    }
    return out;
}

// what the materials make of it near by
struct GroundNear {
    // times the map's colour; their own colour, how much of it
    pattern: vec3f,
    own: vec4f,
    // the relief in the ground's own frame (x east, y south)
    bump: vec2f,
    rough: f32,
}

// the materials at p: the four kinds' texels about it, each with its share; where they differ the one that stands higher there wins (a ragged edge)
fn ground_near(p: vec2f, dx: vec2f, dy: vec2f, d: f32, first: u32) -> GroundNear {
    var out: GroundNear;
    out.pattern = vec3f(1.0);
    out.own = vec4f(0.0);
    out.bump = vec2f(0.0);
    out.rough = 0.93;
    // ---- the finest kinds that are there
    let kinds = u32(terrain.ground_n.z);
    var k = first;
    var v = vec2f(0.0);
    while k < kinds {
        let a = terrain.ground_at[k];
        v = (p - a.xy) * a.z * 0.5 - 0.5;
        if ground_there(k, v * 2.0 + 1.0, 1.5) > 0.0 {
            break;
        }
        k += 1u;
    }
    if k >= kinds {
        return out;
    }
    let i = vec2i(floor(v));
    let e = v - floor(v);
    var word: array<u32, 4>;
    var share: array<f32, 4>;
    word[0] = ground_kind(k, i);
    word[1] = ground_kind(k, i + vec2i(1, 0));
    word[2] = ground_kind(k, i + vec2i(0, 1));
    word[3] = ground_kind(k, i + vec2i(1, 1));
    share[0] = (1.0 - e.x) * (1.0 - e.y);
    share[1] = e.x * (1.0 - e.y);
    share[2] = (1.0 - e.x) * e.y;
    share[3] = e.x * e.y;
    // ---- the same material once (its direction: the first one's)
    for (var a = 1u; a < 4u; a++) {
        for (var b = 0u; b < a; b++) {
            if (word[a] & 255u) == (word[b] & 255u) && share[a] > 0.0 && share[b] > 0.0 {
                share[b] += share[a];
                share[a] = 0.0;
            }
        }
    }
    // ---- each once: its texels, how high it stands
    var color: array<vec4f, 4>;
    var bump: array<vec2f, 4>;
    var top = 0.0;
    let o = vec2f(terrain.mean[0].w, terrain.mean[1].w);
    for (var a = 0u; a < 4u; a++) {
        color[a] = vec4f(1.0, 1.0, 1.0, 0.5);
        bump[a] = vec2f(0.0);
        let n = min(word[a] & 255u, 15u);
        let m = terrain.ground_mat[n];
        if !(share[a] > 0.0) {
            continue;
        }
        if m.x != 0xffffffffu {
            let s = bitcast<f32>(m.y);
            let strength = bitcast<f32>(m.w);
            // (its rows' way: v along it)
            var r = vec2f(1.0, 0.0);
            if strength < 0.0 {
                let w = f32(word[a] >> 24u) * (3.14159265 / 256.0);
                r = vec2f(cos(w), sin(w));
            }
            let turn = mat2x2f(-r.y, r.x, r.x, r.y);
            let whole = turn * (o * s);
            let uv = turn * (p * s) + (whole - floor(whole));
            let ux = turn * (dx * s);
            let uy = turn * (dy * s);
            let mat = materials[m.x];
            var c = base_color(mat, uv, ux, uy);
            let mean = max(terrain.ground_mean[n].xyz, vec3f(0.002));
            // (once more much larger and turned: no two places have the same pattern)
            let g = mat2x2f(0.173, 0.099, -0.099, 0.173);
            let c2 = base_color(mat, g * uv + 0.37, g * ux, g * uy);
            c = vec4f(c.xyz / mean * mix(vec3f(1.0), c2.xyz / mean, 0.55), c.w);
            c = vec4f(mix(vec3f(1.0), min(c.xyz, vec3f(6.0)), abs(strength)), c.w);
            color[a] = c;
            if mat.textures.z != NO_TEXTURE {
                let t = (sample_texture(mat.textures.z, uv, ux, uy).xyz * 2.0 - 1.0) * mat.normal_scale;
                // (the texture's right and up back into the ground's frame)
                bump[a] = transpose(turn) * vec2f(t.x, -t.y);
            }
        }
        share[a] = share[a] + 0.75 * (color[a].w - 0.5) * min(4.0 * share[a], 1.0);
        top = max(top, share[a]);
    }
    var sum = 0.0;
    var pattern = vec3f(0.0);
    var own = vec4f(0.0);
    var rough = 0.0;
    for (var a = 0u; a < 4u; a++) {
        let w = max(share[a] - max(top - 0.22, 0.0), 0.0);
        if !(w > 0.0) {
            continue;
        }
        let n = min(word[a] & 255u, 15u);
        let m = terrain.ground_mat[n];
        sum += w;
        pattern += w * color[a].xyz;
        out.bump += w * bump[a];
        if m.x != 0xffffffffu {
            let q = bitcast<f32>(m.z) * w;
            own += vec4f(terrain.ground_mean[n].xyz * q, q);
            rough += w * materials[m.x].roughness;
        } else {
            rough += w * 0.93;
        }
    }
    if sum > 0.0 {
        out.pattern = pattern / sum;
        out.own = own / sum;
        out.bump = out.bump / sum;
        out.rough = rough / sum;
    }
    return out;
}

// how much of the sun what stands on the ground takes from p, beyond the cascades: a few looks towards it over the map's heights
fn ground_dark(p: vec3f, ng: vec3f, high: f32, level: u32, d: f32) -> f32 {
    let part = smoothstep(terrain.ground_s.x, terrain.ground_s.y, d);
    let sun = lights.sun_dir.xyz;
    let flat = length(sun.xz);
    if part <= 0.0 || sun.y < 0.02 || flat < 0.02 {
        return 0.0;
    }
    let way = sun.xz / flat;
    // (the sun over the ground as it slopes there)
    let climb = sun.y / flat + dot(ng.xz, way) / max(ng.y, 0.2);
    let levels = u32(terrain.ground_n.x);
    // (the finest levels do not know what stands on the ground: there the first look is straight up)
    let k = max(level, min(u32(terrain.ground_n.w), levels - 1u));
    let a = terrain.ground_at[k];
    var dark = 0.0;
    var t = select(0.0, 1.1 * a.w, k == level);
    for (var i = 0; i < 7; i++) {
        let need = high + climb * t;
        if need > 45.0 {
            break;
        }
        let u = (p.xz + way * t - a.xy) * a.z;
        if ground_there(k, u, 0.5) <= 0.0 {
            break;
        }
        let h = textureSampleLevel(ground_shape, smp, u * terrain.ground_f.y + terrain.ground_ring[k].xy, k + levels, 0.0).x * 64.0;
        dark = max(dark, clamp((h - need) / (0.6 + 0.35 * climb * t), 0.0, 1.0));
        t = max(t * 1.55, 1.1 * a.w);
    }
    return dark * part;
}

// woods from beside against the same from straight above, where the map's colour is theirs: with the sun behind one sees the crowns' lit sides alone, their
// shadows hide behind them; towards the sun it is the shaded ones.  v: to the eye, s: to the sun (measured on the game's trees at 0.5 to 1.7 km, 260 m up,
// in all four quarters of the sky)
fn woods_seen(v: vec3f, s: vec3f) -> vec3f {
    let x = dot(v, s);
    var beside = mix(vec3f(1.29, 1.32, 1.02), vec3f(2.15, 1.65, 1.35), smoothstep(-0.25, 0.30, x));
    beside += vec3f(1.6, 1.3, 0.5) * smoothstep(0.78, 1.0, x);
    // (the sun low: nearly all of what one sees from anywhere is lit or not by its side)
    return mix(vec3f(1.0), beside, smoothstep(0.04, 0.45, 1.0 - abs(v.y)));
}

// ((tracks.rs) what was rolled over) the ground's colour and normal at p there: stalks and twigs lie in the way it went, lighter when one looks along
// them than against them, soil shows between them, all of it where it is worn; near by a rut has its edges.  way: tracks_at's; wide: a pixel (m)
struct GroundTrod {
    color: vec3f,
    normal: vec3f,
}

fn ground_trod(c: vec3f, n: vec3f, way: vec4f, p: vec3f, wide: f32) -> GroundTrod {
    var out: GroundTrod;
    let flat = clamp(way.z * (1.0 / 0.60), 0.0, 1.0);
    let worn = smoothstep(0.68, 1.0, way.z);
    let to_eye = view.eye.xyz - p;
    let level = to_eye.xz / max(length(to_eye), 1e-3);
    // (as long as it is flat: 0 where two ways cross each other)
    let along = dot(level, way.xy) / max(way.z, 0.05);
    let lies = mix(c * vec3f(0.76, 0.70, 0.62), terrain.track_soil.xyz, 0.38) * (1.0 + 0.32 * along);
    var q = mix(c, lies, flat);
    q = mix(q, terrain.track_soil.xyz * (0.85 + 0.6 * dot(c, vec3f(0.3, 0.6, 0.1))), 0.85 * worn);
    // (only brushed: a little darker, the stalks lean and the shade between them shows)
    q = q * (1.0 - 0.10 * clamp(way.w, 0.0, 1.0) * (1.0 - flat));
    out.color = q;
    out.normal = n;
    let near = 1.0 - smoothstep(0.035, 0.09, wide);
    if near > 0.0 {
        let e = max(terrain.track_at[0].w, wide);
        let dx = tracks_at(p.xz + vec2f(e, 0.0), wide).z - tracks_at(p.xz - vec2f(e, 0.0), wide).z;
        let dz = tracks_at(p.xz + vec2f(0.0, e), wide).z - tracks_at(p.xz - vec2f(0.0, e), wide).z;
        // (as deep as it is flat: the slope points up out of the rut)
        let k = near * terrain.track_soil.w / (2.0 * e);
        out.normal = normalize(n + vec3f(dx, 0.0, dz) * k);
    }
    return out;
}

// how light the map's crowns are where the caller's trees stand on them
const UNDER_TREES: f32 = 0.42;

fn ground_light(f: TerrainOut, px: vec3f, py: vec3f) -> LookLight {
    let d = length(view.eye.xyz - f.world);
    var g: GroundAt;
    g.color = vec4f(0.0);
    if terrain.ground_n.x > 0 {
        g = ground_look(f.world.xz, px.xz, py.xz, d);
    }
    let share = clamp(g.color.w, 0.0, 1.0);
    var shine = 0.0;
    var patches = 1.0;
    var face: TerrainFace;
    if share < 0.996 {
        face = terrain_face(f, px, py);
    }
    if share > 0.004 {
        var c = g.color.xyz;
        let n2 = g.shape.xy;
        var n = normalize(vec3f(n2.x, sqrt(max(1.0 - dot(n2, n2), 0.04)), n2.y));
        var rough = 0.95;
        // ---- the materials, as far as a pixel is finer than what they show
        let wide = d * terrain.ground_s.z;
        if wide < 0.30 && terrain.ground_n.z > 0 {
            let q = ground_near(f.world.xz, px.xz, py.xz, d, min(g.level, u32(terrain.ground_n.z) - 1u));
            let part = 1.0 - smoothstep(0.10, 0.30, wide);
            let own = q.own * (1.0 - smoothstep(terrain.ground_f.z, terrain.ground_f.w, d));
            c = mix(c, own.xyz / max(own.w, 1e-3), own.w);
            c = c * mix(vec3f(1.0), q.pattern, part);
            n = normalize(n + vec3f(q.bump.x, 0.0, q.bump.y) * (part * (1.0 - 0.9 * g.shape.w)));
            rough = mix(rough, q.rough, part);
        }
        var m: Material;
        m.base_color = vec4f(1.0);
        m.emissive = vec3f(0.0);
        m.metallic = 0.0;
        m.normal_scale = 1.0;
        m.occlusion = 1.0;
        m.alpha_cutoff = -1.0;
        m.textures = vec4u(NO_TEXTURE);
        m.emissive_texture = NO_TEXTURE;
        m.flags = 0u;
        m.toon = 0u;
        m.leaves = 0u;
        // (damp ground is a little smoother; only water itself mirrors: a shore's texels are between the two, and as smooth as they are wet they would shine
        // as a white line towards the sun)
        let wet = clamp(g.shape.w, 0.0, 1.0);
        let water = smoothstep(0.88, 0.97, wet);
        n = normalize(mix(n, vec3f(0.0, 1.0, 0.0), water));
        // (its waves spread the sun as the water sheets' do)
        m.roughness = mix(mix(rough, 0.62, wet), 0.36, water);
        if water > 0.0 && air.body.w > 0.0 {
            // (as on the sheets: the wind's patches)
            let gust = body_gusts(f.world.xz);
            m.roughness = mix(m.roughness, 0.36 * sqrt(gust), water);
            shine = water;
            patches = 0.40 + 0.55 * gust;
        }
        // ---- woods from afar: lit as leaves are; the terrain's flank where it is raised by them is a wood's edge
        let crowns = terrain.ground_mean[0];
        if crowns.w > 0.0 && d > 150.0 {
            var leaf = step(3.2, g.shape.z) * step(c.x, c.y) * step(c.z, c.y);
            let up = normalize(f.normal).y;
            if leaf > 0.5 || (up < 0.95 && g.shape.z < 4.0) {
                // (how high it stands about the place, some eight texels round)
                let levels = u32(terrain.ground_n.x);
                let k = max(g.level, min(u32(terrain.ground_n.w), levels - 1u));
                let a = terrain.ground_at[k];
                let u = (f.world.xz - a.xy) * a.z;
                let about = textureSampleLevel(ground_shape, smp, u * terrain.ground_f.y + terrain.ground_ring[k].xy, k + levels, 3.0).x * 64.0;
                let side = smoothstep(0.95, 0.82, up) * smoothstep(0.6, 2.4, about) * (1.0 - smoothstep(1.5, 4.0, g.shape.z)) * (1.0 - water);
                c = mix(c, crowns.xyz, side);
                leaf = max(leaf, step(0.5, side));
                // (as bright as trees where the caller's trees end.  Nearer than that they stand on it themselves: only a closed wood is, a single crown
                // or a wood's edge would lie as a bright patch on the ground before its tree)
                let closed = smoothstep(0.72, 0.92, about / max(g.shape.z, 1.0));
                let seen = max(smoothstep(terrain.mean[2].w, terrain.mean[3].w, d), closed);
                if leaf > 0.5 {
                    // (under a tree that stands there itself lies its shade, not a second crown)
                    c = c * mix(vec3f(UNDER_TREES), woods_seen(normalize(view.eye.xyz - f.world), lights.sun_dir.xyz), seen);
                    m.flags = LEAVES;
                    m.leaves = u32(crowns.w * 255.0 + 0.5);
                }
            }
        }
        if share >= 0.996 {
            face.m = m;
            face.color = c;
            face.normal = n;
        } else {
            face.color = mix(face.color, c, share);
            face.normal = mix(face.normal, n, share);
            face.m.roughness = mix(face.m.roughness, m.roughness, share);
            face.m.metallic = face.m.metallic * (1.0 - share);
        }
        sun_left = 1.0 - share * ground_dark(f.world, normalize(f.normal), g.shape.z, g.level, d);
    }
    // ---- what was rolled over
    if terrain.track_n.x > 0 {
        // (a pixel's footprint is long where one looks along the ground: some looks along it)
        let along_x = length(px.xz) > length(py.xz);
        let far = select(py.xz, px.xz, along_x);
        let less = max(length(select(px.xz, py.xz, along_x)), 1e-4);
        let looks = clamp(i32(length(far) / less + 0.5), 1, 4);
        let wide = max(less, length(far) / f32(looks));
        var way = vec4f(0.0);
        for (var i = 0; i < looks; i++) {
            way += tracks_at(f.world.xz + far * ((f32(i) + 0.5) / f32(looks) - 0.5), wide);
        }
        way = way / f32(looks);
        if way.z + way.w > 0.004 {
            let q = ground_trod(face.color, face.normal, way, f.world, wide);
            face.color = q.color;
            face.normal = q.normal;
        }
    }
    var l = look_shade(terrain.layers[0].x, face.m, vec4f(face.color, 1.0), face.normal, vec2f(0.0), f.world, vec2f(0.0), vec2f(0.0), px, py, false, f.position.xy);
    if shine > 0.0 {
        // (never brighter than a white wall in the sun: a lake kilometres away was one white patch)
        let most = max(l.direct.x, max(l.direct.y, l.direct.z)) / max(lights.sun_color.y, 1e-6);
        l.direct = l.direct * mix(1.0, patches / (1.0 + 3.2 * most), shine);
    }
    return l;
}

@fragment
fn fs_terrain_ground(f: TerrainOut) -> @location(0) vec4f {
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    if terrain_open(f.world) {
        discard;
    }
    return look_out(ground_light(f, px, py));
}

@fragment
fn fs_terrain_ground_split(f: TerrainOut) -> LookSplit {
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    if terrain_open(f.world) {
        discard;
    }
    return look_split(ground_light(f, px, py));
}
