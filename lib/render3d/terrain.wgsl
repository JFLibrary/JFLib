
// ---------------------------------------------------------------- terrain (GAME2 wave 1c, G7j; terrain.rs, docs/RENDER3D.md "Gelände (G7j)")
//
// Appended to draw.wgsl (lib.rs TERRAIN_WGSL): View, Lights, Material, the textures, shade() and sun_shadow() are its.
//
// Geometry clipmaps: level k is a window of S x S cells (S = 4M + 2) of spacing s0 2^k around the camera, its samples in
// layer k of a texture array that wraps (texel = sample & mask), level k + 1 has a hole where level k lies.  A vertex is
// a patch's corner plus (vi % row, vi / row) on the integer grid of its level; every cell is split along its diagonal from
// (x, z) to (x + 1, z + 1) at every level, so a coarse cell's diagonal runs through the finer level's vertices.
//
// The morph: towards a window's edge a vertex goes over into the coarser level's surface, a = clamp((d - start) / width)
// with d the Chebyshev distance from the camera in cells (continuous in the camera: no jump when a window moves by two
// cells), and a = 1 on the window's edge whatever the camera.  The coarser surface at (x, z) is its sample there (x and z
// even), or the middle of the edge or diagonal of the coarse cell the point lies on.  With a = 1 a level is exactly the
// coarser level's surface, so the outer cells a window gives up or takes on look the same before and after.  The same
// for the normal (the slopes from central differences) and the weights.  Positions: (x 2^k - anchor) in integers, exact
// in f32, times s0 (a power of two), plus the anchor's place relative to the origin: one vertex has the same bits in
// every level that has it, so the coarser level, the finer one and the zero-area triangles of the seam between them meet
// without a crack.

struct TerrainU {
    // xyz: where the anchor sample of level 0 lies relative to the origin, w: the finest spacing (a power of two)
    base: vec4f,
    // xy: the anchor (level-0 samples), z: the textures' mask (size - 1), w: levels
    anchor: vec4i,
    // x: where the morph begins (cells from the camera), y: 1 / its width, z: S (cells a side of a window), w: how much of
    // the strongest weight the others lose (TerrainDesc::sharpness)
    morph: vec4f,
    // per layer: material, then f32 bits of 1 / scale and the uv's offset in x and z
    layers: array<vec4u, 4>,
    // per level: the window's start (cells), then f32 bits of the camera's place in it
    levels: array<vec4i, 16>,
    // (GAME2, the region) x: the boxes that are open; three rows each: the middle and its share along the box's first axis (n.p + d), the same
    // along the second, the third
    open_n: vec4i,
    open: array<vec4f, 24>,
    // (GAME2, the region) ground_map.rs, per level: where its window begins (x, z relative to the origin), 1 / its texels' spacing, the spacing
    ground_at: array<vec4f, 12>,
    // per level: where in the texture the window begins (0 .. 1), then in i32 bits the window's first tile in the ring
    ground_ring: array<vec4f, 12>,
    // levels (0: no map), tiles a side, levels with kinds, the finest level whose heights throw shadows
    ground_n: vec4i,
    // x: texels a pixel is wide at a distance of one on the finest level, y: 1 / a level's texels, zw: between these distances a material's own
    // colour goes over into the map's
    ground_f: vec4f,
    // xy: between these distances the heights begin to throw shadows, z: how wide a pixel is at a distance of one (m), w: a level's texels
    ground_s: vec4f,
    // per material: its slot (0xffffffff: none), then f32 bits of 1 / a repeat, how much of its own colour it has near by, its pattern's strength
    // (below 0: along the rows)
    ground_mat: array<vec4u, 16>,
    // their mean colours; number 0 is none: there the colour of a wood's edge, w: what comes through leaves (GroundCrowns; 0: no woods)
    ground_mean: array<vec4f, 16>,
    // the layers' mean colours; the first two's w: the origin (x, z), the others': between these distances the caller's own trees end
    mean: array<vec4f, 4>,
    // a byte a tile: how much it counts (its level, its row in the ring, its place in the row)
    ground_tiles: array<vec4u, 192>,
    // (GAME2, the region) tracks.rs: x: levels (0: nothing was pressed into the ground anywhere)
    track_n: vec4i,
    // the soil that comes out where it is worn, w: how deep a rut looks (m)
    track_soil: vec4f,
    // per level: where its window begins (x, z relative to the origin), 1 / its texels' spacing, the spacing
    track_at: array<vec4f, 8>,
    // per level: where in the texture the window begins (0 .. 1), then in i32 bits its first tile in the ring
    track_ring: array<vec4f, 8>,
    // a bit a tile (its level, its row in the ring, its place in the row): there is something in it
    track_tiles: array<vec4u, 4>,
}

@group(0) @binding(11) var terrain_heights: texture_2d_array<f32>;
@group(0) @binding(12) var terrain_weights: texture_2d_array<f32>;
@group(0) @binding(13) var<uniform> terrain: TerrainU;
// a patch: its first sample (x, z) on its level, the level, the vertices of a row of its mesh
@group(0) @binding(14) var<storage, read> patches: array<vec4i>;
// (GAME2, the terrain wave) the land's own colours: per sample what its layers' colours are multiplied by, 128 for 1 (a terrain without
// them: one texel of 128 a level)
@group(0) @binding(15) var terrain_tints: texture_2d_array<f32>;

// (GAME2, the region) the map: a layer a level; the colour (the map's share in its alpha), the normals (x, z), behind those the heights and how wet it
// is; the kinds, tile by tile, 64 x 64 each: a material, what grows, how much of it, which way its rows run
@group(0) @binding(24) var ground_color: texture_2d_array<f32>;
@group(0) @binding(25) var ground_shape: texture_2d_array<f32>;
@group(0) @binding(26) var<storage, read> ground_what: array<u32>;

const GROUND_TILE: f32 = 128.0;

// how much tile t (counted from the window's first) of level k counts: 0 outside of the window, and where it is not there yet
fn ground_tile(k: u32, t: vec2i) -> f32 {
    let n = terrain.ground_n.y;
    if t.x < 0 || t.y < 0 || t.x >= n || t.y >= n {
        return 0.0;
    }
    let ring = bitcast<vec2i>(terrain.ground_ring[k].zw);
    let q = (t + ring) & vec2i(n - 1);
    let i = k * 256u + u32(q.y * n + q.x);
    let word = terrain.ground_tiles[i >> 4u][(i >> 2u) & 3u];
    return f32((word >> ((i & 3u) * 8u)) & 255u) * (1.0 / 255.0);
}

// the kinds' word of level k at texel i (counted from the window's first, two of the map's texels each); the tile has to be there
fn ground_kind(k: u32, i: vec2i) -> u32 {
    let n = terrain.ground_n.y;
    let ring = bitcast<vec2i>(terrain.ground_ring[k].zw);
    let q = ((i >> vec2u(6u)) + ring) & vec2i(n - 1);
    let e = i & vec2i(63);
    let tile = (i32(k) * n + q.y) * n + q.x;
    return ground_what[u32(tile * 4096 + e.y * 64 + e.x)];
}

// (GAME2, the region) the tracks: a layer a level; xy: the way it went times how flat it is (about 128/255), z: how flat (some 0.6: rolled over once, 1:
// worn down to the soil), w: how much it was only brushed
@group(0) @binding(27) var ground_tracks: texture_2d_array<f32>;
@group(0) @binding(28) var track_smp: sampler;

const TRACK_TEXELS: f32 = 1024.0;

// one level's at u (texels from its window's first)
fn track_level(k: u32, u: vec2f) -> vec4f {
    let ring = bitcast<vec2i>(terrain.track_ring[k].zw);
    let q = (vec2i(floor(u * (1.0 / GROUND_TILE))) + ring) & vec2i(7);
    let i = k * 64u + u32(q.y * 8 + q.x);
    let word = terrain.track_tiles[i >> 7u][(i >> 5u) & 3u];
    if ((word >> (i & 31u)) & 1u) == 0u {
        return vec4f(0.0);
    }
    let v = textureSampleLevel(ground_tracks, track_smp, u * (1.0 / TRACK_TEXELS) + terrain.track_ring[k].xy, k, 0.0);
    return vec4f(v.xy * 2.0 - 256.0 / 255.0, v.zw);
}

// the tracks at p (relative to the origin), no sharper than texels of `wide` m show them
fn tracks_at(p: vec2f, wide: f32) -> vec4f {
    let n = terrain.track_n.x;
    if n <= 0 {
        return vec4f(0.0);
    }
    let lod = max(log2(max(wide * terrain.track_at[0].z, 1e-3)), 0.0);
    for (var k = min(i32(lod), n - 1); k < n; k++) {
        let a = terrain.track_at[k];
        let u = (p - a.xy) * a.z;
        let e = max(abs(u.x - 0.5 * TRACK_TEXELS), abs(u.y - 0.5 * TRACK_TEXELS)) * (2.0 / TRACK_TEXELS);
        if e > 0.985 {
            continue;
        }
        let c = track_level(u32(k), u);
        // (into the next coarser level before the pixels outgrow this one, and towards its window's edge)
        let over = max(clamp(lod - f32(k), 0.0, 1.0), smoothstep(0.80, 0.97, e));
        if over <= 0.0 || k + 1 >= n {
            return c;
        }
        let b = terrain.track_at[k + 1];
        return mix(c, track_level(u32(k + 1), (p - b.xy) * b.z), over);
    }
    return vec4f(0.0);
}

struct TerrainOut {
    @builtin(position) position: vec4f,
    // (-dh/dx, 1, -dh/dz): not normalised, so that the morph and the rasteriser interpolate slopes
    @location(0) normal: vec3f,
    @location(1) world: vec3f,
    @location(2) weights: vec4f,
    // (its tint less 1: the 0 of a terrain without tints stays 0 through the rasteriser, and its picture what it was)
    @location(3) tint: vec3f,
}

// a sample of level k
fn t_height(k: i32, x: i32, z: i32) -> f32 {
    let m = terrain.anchor.z;
    return textureLoad(terrain_heights, vec2i(x & m, z & m), k, 0).x;
}

fn t_weights(k: i32, x: i32, z: i32) -> vec4f {
    let m = terrain.anchor.z;
    return textureLoad(terrain_weights, vec2i(x & m, z & m), k, 0);
}

// the tint of a sample less 1
fn t_tint(k: i32, x: i32, z: i32) -> vec3f {
    let m = vec2i(textureDimensions(terrain_tints)) - 1;
    return round(textureLoad(terrain_tints, vec2i(x, z) & m, k, 0).xyz * 255.0) * (1.0 / 128.0) - 1.0;
}

// the slopes (dh/dx, dh/dz) of level k at sample (x, z): central differences over twice its spacing
fn t_slope(k: i32, x: i32, z: i32, spacing: f32) -> vec2f {
    let dx = t_height(k, x + 1, z) - t_height(k, x - 1, z);
    let dz = t_height(k, x, z + 1) - t_height(k, x, z - 1);
    return vec2f(dx, dz) * (0.5 / spacing);
}

struct TerrainPoint {
    pos: vec3f,
    slope: vec2f,
    weights: vec4f,
    tint: vec3f,
}

// vertex vi of a patch: its place relative to the origin, (full) its slopes and weights, morphed
fn terrain_point(p: vec4i, vi: u32, full: bool) -> TerrainPoint {
    let row = u32(p.w);
    let x = p.x + i32(vi % row);
    let z = p.y + i32(vi / row);
    let k = p.z;
    let spacing = terrain.base.w * f32(1 << u32(k));
    var a = 0.0;
    if k + 1 < terrain.anchor.w {
        let lv = terrain.levels[k];
        let lx = x - lv.x;
        let lz = z - lv.y;
        let d = max(abs(f32(lx) - bitcast<f32>(lv.z)), abs(f32(lz) - bitcast<f32>(lv.w)));
        a = clamp((d - terrain.morph.x) * terrain.morph.y, 0.0, 1.0);
        let s = i32(terrain.morph.z);
        if lx <= 0 || lz <= 0 || lx >= s || lz >= s {
            a = 1.0;
        }
    }
    var h = t_height(k, x, z);
    var g = vec2f(0.0);
    var w = vec4f(0.0);
    var c = vec3f(0.0);
    if full {
        g = t_slope(k, x, z, spacing);
        w = t_weights(k, x, z);
        c = t_tint(k, x, z);
    }
    if a > 0.0 {
        // the coarser level: (x, z) is its sample (cx, cz), or lies halfway to (cx + 1, cz), (cx, cz + 1) or (cx + 1, cz + 1)
        let k1 = k + 1;
        let cx = x >> 1u;
        let cz = z >> 1u;
        let ex = cx + (x & 1);
        let ez = cz + (z & 1);
        let hc = 0.5 * (t_height(k1, cx, cz) + t_height(k1, ex, ez));
        h = h * (1.0 - a) + hc * a;
        if full {
            let gc = 0.5 * (t_slope(k1, cx, cz, 2.0 * spacing) + t_slope(k1, ex, ez, 2.0 * spacing));
            let wc = 0.5 * (t_weights(k1, cx, cz) + t_weights(k1, ex, ez));
            g = g * (1.0 - a) + gc * a;
            w = w * (1.0 - a) + wc * a;
            c = c * (1.0 - a) + 0.5 * (t_tint(k1, cx, cz) + t_tint(k1, ex, ez)) * a;
        }
    }
    let gx = (x << u32(k)) - terrain.anchor.x;
    let gz = (z << u32(k)) - terrain.anchor.y;
    var out: TerrainPoint;
    out.pos = vec3f(f32(gx) * terrain.base.w + terrain.base.x, h + terrain.base.y, f32(gz) * terrain.base.w + terrain.base.z);
    out.slope = g;
    out.weights = w;
    out.tint = c;
    return out;
}

@vertex
fn vs_terrain(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> TerrainOut {
    let t = terrain_point(patches[pc.first + ii], vi, true);
    var out: TerrainOut;
    out.position = view.view_proj * vec4f(t.pos, 1.0);
    out.normal = vec3f(-t.slope.x, 1.0, -t.slope.y);
    out.world = t.pos;
    out.weights = t.weights;
    out.tint = t.tint;
    return out;
}

// (GAME2, the region) is a place (relative to the origin) in one of the boxes that are open?
fn terrain_open(p: vec3f) -> bool {
    for (var k = 0; k < terrain.open_n.x; k++) {
        let q = abs(vec3f(dot(terrain.open[3 * k], vec4f(p, 1.0)), dot(terrain.open[3 * k + 1], vec4f(p, 1.0)), dot(terrain.open[3 * k + 2], vec4f(p, 1.0))));
        if max(q.x, max(q.y, q.z)) < 1.0 {
            return true;
        }
    }
    return false;
}

// a cascade's depth pass: the same positions, flattened onto its near plane as vs_depth does
@vertex
fn vs_terrain_depth(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4f {
    let t = terrain_point(patches[pc.first + ii], vi, false);
    var out = view.view_proj * vec4f(t.pos, 1.0);
    out.z = min(out.z, out.w);
    return out;
}

// one layer's base colour times its weight (0: not sampled), its uv the world's (x, z) over the layer's scale
fn t_layer(l: vec4u, wi: f32, world: vec3f, px: vec3f, py: vec3f) -> vec4f {
    if !(wi > 0.0) {
        return vec4f(0.0);
    }
    let s = bitcast<f32>(l.y);
    let uv = world.xz * s + vec2f(bitcast<f32>(l.z), bitcast<f32>(l.w));
    return base_color(materials[l.x], uv, px.xz * s, py.xz * s) * wi;
}

// the layers blended by their weights (the strongest keeps them, the others lose sharpness times it), shaded as the first
// layer's material says (PBR or the cartoon look) with the weights' roughness, metallic and emission
@fragment
fn fs_terrain(f: TerrainOut) -> @location(0) vec4f {
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    var w = max(f.weights, vec4f(0.0));
    let top = max(max(w.x, w.y), max(w.z, w.w));
    w = max(w - vec4f(top * terrain.morph.w), vec4f(0.0));
    let sum = w.x + w.y + w.z + w.w;
    if sum > 0.0 {
        w = w * (1.0 / sum);
    } else {
        w = vec4f(1.0, 0.0, 0.0, 0.0);
    }
    let l0 = terrain.layers[0];
    let l1 = terrain.layers[1];
    let l2 = terrain.layers[2];
    let l3 = terrain.layers[3];
    let c0 = t_layer(l0, w.x, f.world, px, py) + t_layer(l1, w.y, f.world, px, py) + t_layer(l2, w.z, f.world, px, py) + t_layer(l3, w.w, f.world, px, py);
    let c = vec4f(c0.xyz * (1.0 + f.tint), c0.w);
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
    return shade(m, c, f.normal, vec2f(0.0), f.world, vec2f(0.0), vec2f(0.0), px, py, false);
}
