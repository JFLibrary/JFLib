
// ---------------------------------------------------------------- plants as fields (GAME2 engine wave 1; plants.rs, docs/RENDER3D.md "Pflanzen")
//
// Appended to draw.wgsl, terrain.wgsl, look.wgsl and look_terrain.wgsl (lib.rs PLANTS_WGSL): the terrain's samples and its
// morph (terrain_point), the materials and their textures, the sky light and the sun are theirs.
//
// cs_plants puts them there, a workgroup for a square of 8 x 8 places: a kind has a lattice of places over the whole world,
// `spacing` metres apart, and everything about a plant follows from a hash of its place: whether it grows, where in its square
// it stands, how it is turned, how large it is, its colour.  The same plants stand at the same places whatever the camera does.
//
// Thinning: of every 2 x 2 places one (by the hash) belongs to the next coarser lattice, of every 2 x 2 of those one to the
// next ...  A place's rank is how often it was chosen.  The plants of rank c vanish between D 2^c and D 2^(c + 1) (D:
// `full`, up to which all of them stand), each at a distance of its own, and shrink into the ground before it.  Far away only the
// coarse lattice is looked at (a square of the coarse lattice goes down to its place by the same choices), so the work for
// each doubling of the distance is the same.  Nothing depends on the frame before, and everything fades with the distance
// alone: nothing appears or vanishes at once when the camera moves or turns.
//
// cs_plants_end: the numbers of the lists into their draws.  vs_plant bends them in the wind (the gust at the plant's place now
// and in the last frame comes from cs_plants; the second gives the motion the anti-aliasing over time asks for).

struct PlantKind {
    // how much each of the terrain's layers counts
    layers: vec4f,
    // x: metres between two places, y: D, z: its reach (m), w: the share of the places that grow one
    place: vec4f,
    // x, y: none below this weight of its layers, all from this; z: the steepest rise (m a metre), w: 1 upright whatever the slope
    grows: vec4f,
    // the least and the greatest size, z: how much larger the last ones are at the reach, w: the model's height (m)
    size: vec4f,
    // two colours it varies between; w: how far its tip goes in a wind of 10 m/s (m), w: how much light comes through it
    tint0: vec4f,
    tint1: vec4f,
    // x: its levels, above their 8 bits how near the eye it draws back (cm), y: its first list, z: the hash's seed, w: the highest rank
    info: vec4u,
    // where its levels end (m), w: the share of the ground's colour it has at the reach
    ends: vec4f,
    // x: 1 / the size of its patches (0: none), y: the share of the land they take, z: the radius of a sphere around the model,
    // w: how far its normals point up (0 as they are .. 1 the ground's)
    patches: vec4f,
    // x: how dark its foot is (0 .. 1), y: how far it reaches down when it is trodden flat (0 .. 1), zw: the ground's heights it grows between (relative to the origin)
    foot: vec4f,
    // (GAME2, the region) x: a bit for each kind of the ground's paint it grows on
    on: vec4u,
}

struct PlantsU {
    // the last frame's view_proj, relative to this frame's origin, without its shift
    before: mat4x4f,
    // the target's width and height, their reciprocals
    size: vec4f,
    // this frame's shift (NDC)
    shift: vec4f,
    // where the gusts are: the origin's place in their pattern now (xz) and in the last frame
    gusts: vec4f,
    // the wind now (xz, m/s) and in the last frame
    wind: vec4f,
    // the flutter's phase (rad) now and in the last frame
    time: vec4f,
    // the mask: its corner relative to the origin (xz), 1 / its sides in metres (0: there is none)
    mask: vec4f,
    // the layers' mean colours
    mean: array<vec4f, 4>,
    kinds: array<PlantKind, 8>,
    // x per list: its first place in `plants`
    lists: array<vec4u, 72>,
    // per draw: its list's first place, material, kind, list
    draws: array<vec4u, 144>,
    // per draw: indices, first index, base vertex
    meshes: array<vec4u, 144>,
}

// a square of 8 x 8 places
struct PlantCell {
    // its corner relative to the origin (m), the kind, the rank its places have at least
    x: f32,
    z: f32,
    kind: u32,
    level: u32,
    // its first place on the lattice of that rank; w 1: for the shadows
    qx: i32,
    qz: i32,
    shadow: u32,
    reserved: u32,
}

// a plant: 48 bytes
struct Plant {
    pos: vec3f,
    scale: f32,
    // cos and sin of its turn; the ground's normal (x, z)
    turn: u32,
    up: u32,
    // where the wind puts its tip (xz, m), now and in the last frame
    bend: u32,
    bend_before: u32,
    // its colour, the cross-fade's byte (draw.wgsl faded)
    tint: u32,
    // the ground's colour under it (its root), its share
    ground: u32,
    // x: how much of it, or of the land about it, is trodden flat (0: the mask need not be asked again), y: the sun's far light
    state: u32,
    // how much of the sun the clouds let through to it (0 ..= 1)
    clear: f32,
}

struct PlantDraw {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    vertex_offset: i32,
    first_instance: u32,
}

@group(0) @binding(16) var<uniform> pf: PlantsU;
@group(0) @binding(17) var<storage, read> plant_cells: array<PlantCell>;
@group(0) @binding(18) var<storage, read_write> plants_out: array<Plant>;
// per list: how many it holds
@group(0) @binding(19) var<storage, read_write> plant_counts: array<atomic<u32>, 72>;
@group(0) @binding(20) var<storage, read_write> plant_draws: array<PlantDraw>;
@group(0) @binding(21) var plant_mask: texture_2d<f32>;
@group(0) @binding(22) var plant_smp: sampler;
// (cs_plants) the occlusion test's pyramid
@group(1) @binding(0) var plant_pyramid: texture_2d<f32>;
@group(0) @binding(23) var<storage, read> plants: array<Plant>;

// ---------------------------------------------------------------- numbers from a place

fn plant_hash(p: vec2i, s: u32) -> u32 {
    var h = (bitcast<u32>(p.x) * 0x8da6b343u) ^ (bitcast<u32>(p.y) * 0xd8163841u) ^ (s * 0xcb1ab31fu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return h ^ (h >> 16u);
}

// 16 bits of a hash as 0 ..< 1
fn plant_low(h: u32) -> f32 {
    return f32(h & 0xffffu) * (1.0 / 65536.0);
}

fn plant_high(h: u32) -> f32 {
    return f32(h >> 16u) * (1.0 / 65536.0);
}

// which of the 2 x 2 places of the lattice `rank - 1` under p of the lattice `rank` was chosen
fn plant_child(p: vec2i, seed: u32, rank: u32) -> vec2i {
    let h = plant_hash(p, seed + 101u * rank);
    return vec2i(i32(h & 1u), i32((h >> 1u) & 1u));
}

// smooth noise over the plane, 0 .. 1 (xz in units of its lattice, which repeats after 256)
fn plant_noise(p: vec2f, seed: u32) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let c = vec2i(i) & vec2i(255);
    let d = (c + 1) & vec2i(255);
    let a = plant_low(plant_hash(c, seed));
    let b = plant_low(plant_hash(vec2i(d.x, c.y), seed));
    let e = plant_low(plant_hash(vec2i(c.x, d.y), seed));
    let g = plant_low(plant_hash(d, seed));
    return mix(mix(a, b, u.x), mix(e, g, u.x), u.y);
}

// ---------------------------------------------------------------- the ground

struct PlantGround {
    // its height relative to the origin, its slopes, the layers' weights; ok: the terrain is there
    h: f32,
    slope: vec2f,
    weights: vec4f,
    ok: bool,
}

// the terrain as it is drawn at (x, z): on the finest level whose window holds it, the triangle there with its morphed corners
fn plant_ground(p: vec2f) -> PlantGround {
    var out: PlantGround;
    out.ok = false;
    let u = (p - terrain.base.xz) / terrain.base.w;
    let whole = floor(u);
    let part = u - whole;
    let g = vec2i(whole) + terrain.anchor.xy;
    let side = i32(terrain.morph.z);
    for (var k = 0; k < terrain.anchor.w; k++) {
        let c = g >> vec2u(u32(k));
        let l = c - terrain.levels[k].xy;
        if any(l < vec2i(0)) || any(l >= vec2i(side)) {
            continue;
        }
        let cells = 1 << u32(k);
        let t = (vec2f(g & vec2i(cells - 1)) + part) / f32(cells);
        // (the weights morph as the heights do: a plant at the border of two windows does not come and go with them)
        let pa = terrain_point(vec4i(c.x, c.y, k, 1), 0u, true);
        let pd = terrain_point(vec4i(c.x + 1, c.y + 1, k, 1), 0u, true);
        let right = t.x >= t.y;
        let q = select(vec2i(0, 1), vec2i(1, 0), right);
        let pb = terrain_point(vec4i(c.x + q.x, c.y + q.y, k, 1), 0u, true);
        let a = pa.pos;
        let b = pb.pos;
        let d = pd.pos;
        let s = terrain.base.w * f32(cells);
        // (along x then z, or along z then x)
        let one = (b.y - a.y) / s;
        let two = (d.y - b.y) / s;
        out.slope = select(vec2f(two, one), vec2f(one, two), right);
        out.h = a.y + (out.slope.x * t.x + out.slope.y * t.y) * s;
        let far = min(t.x, t.y);
        let near = max(t.x, t.y);
        out.weights = pa.weights * (1.0 - near) + pb.weights * (near - far) + pd.weights * far;
        out.ok = true;
        return out;
    }
    return out;
}

// the ground's mean colour where its layers have these weights (as terrain_look blends them)
fn plant_ground_color(weights: vec4f) -> vec3f {
    let top = max(max(weights.x, weights.y), max(weights.z, weights.w));
    let w = max(weights - vec4f(top * terrain.morph.w), vec4f(0.0));
    let c = pf.mean[0].xyz * w.x + pf.mean[1].xyz * w.y + pf.mean[2].xyz * w.z + pf.mean[3].xyz * w.w;
    return c / max(w.x + w.y + w.z + w.w, 1e-6);
}

// (GAME2, the region) the paint at a place (ground_paint.rs): its texel's colour (times its share, the share); what grows there, how much of it
struct PlantPaint {
    color: vec4f,
    kind: u32,
    grow: f32,
}

fn plant_paint(p: vec2f) -> PlantPaint {
    var out: PlantPaint;
    out.color = vec4f(0.0);
    out.kind = 0u;
    out.grow = 1.0;
    let mask = i32(terrain.paint_more.x) - 1;
    for (var k = 0u; k < 2u; k++) {
        let g = ground_at(k, p);
        if g.z > 0.0 {
            let t = vec2i(floor(g.xy + 0.5)) & vec2i(mask);
            out.color = textureLoad(ground_color, t, i32(k), 0);
            let w = textureLoad(ground_what, t, i32(k), 0);
            out.kind = u32(w.x * 255.0 + 0.5);
            out.grow = w.y;
            break;
        }
    }
    return out;
}

// ---------------------------------------------------------------- the wind

// where the tip of a plant at p (relative to the origin) goes: along the wind, further in a gust; gusts of some 20 m and swirls of
// 6 m in them travel with the wind over the land.  far: how far the tip goes in a wind of 10 m/s
fn plant_wind(p: vec2f, gusts: vec2f, wind: vec2f, far: f32) -> vec2f {
    let speed = length(wind);
    if !(speed > 0.0) {
        return vec2f(0.0);
    }
    let q = p + gusts;
    let g = plant_noise(q * (1.0 / 16.0), 7001u);
    let s = plant_noise(q * (1.0 / 4.0), 7002u);
    // (the wind's pull grows with its square, a plant gives less and less)
    let pull = speed * speed * (0.15 + 1.7 * g * g) * 0.01;
    let along = far * pull / (0.6 + 0.4 * pull);
    let d = wind / speed;
    return d * (along * (0.7 + 0.6 * s)) + vec2f(-d.y, d.x) * (along * 0.7 * (s - 0.5));
}

// ---------------------------------------------------------------- what is there

fn plant_in_view(c: vec3f, r: f32) -> bool {
    for (var k = 0u; k < 6u; k++) {
        let p = view.planes[k];
        if dot(p.xyz, c) + p.w < -r {
            return false;
        }
    }
    return true;
}

// cull.wgsl's test of a sphere against the pyramid of this frame's depth
fn plant_occluded(s: vec3f, radius: f32, levels: u32) -> bool {
    let c = view.view_proj * vec4f(s, 1.0);
    let big = max(max(max(abs(s.x), abs(s.y)), abs(s.z)), max(max(abs(view.eye.x), abs(view.eye.y)), abs(view.eye.z)));
    let r = radius * 1.0001 + big * 4e-6;
    let rx = view.proj.x * r;
    let ry = view.proj.y * r;
    var dn = 0.0;
    var lo = vec2f(0.0);
    var hi = vec2f(0.0);
    if view.dir.w != 0.0 {
        dn = view.proj.z + view.proj.w * (dot(view.dir.xyz, s - view.eye.xyz) - r);
        lo = vec2f(c.x - rx, c.y - ry);
        hi = vec2f(c.x + rx, c.y + ry);
    } else {
        let zn = c.w - r;
        if !(zn > 0.0) {
            return false;
        }
        dn = view.proj.z + view.proj.w / zn;
        let zf = c.w + r;
        lo = min(vec2f(c.x - rx, c.y - ry) / zn, vec2f(c.x - rx, c.y - ry) / zf);
        hi = max(vec2f(c.x + rx, c.y + ry) / zn, vec2f(c.x + rx, c.y + ry) / zf);
    }
    if !(dn < 1.0) {
        return false;
    }
    let size = pf.size.xy;
    let p0 = clamp(vec2f(lo.x * 0.5 + 0.5, 0.5 - hi.y * 0.5) * size, vec2f(-2.0), size + 2.0);
    let p1 = clamp(vec2f(hi.x * 0.5 + 0.5, 0.5 - lo.y * 0.5) * size, vec2f(-2.0), size + 2.0);
    let top = vec2i(size) - 1;
    let a = clamp(vec2i(floor(p0)) - 1, vec2i(0), top);
    let b = clamp(vec2i(floor(p1)) + 1, vec2i(0), top);
    let e = u32(max(b.x - a.x, b.y - a.y));
    var level = 1u;
    if e > 1u {
        level = firstLeadingBit(e) + 1u;
    }
    if level > levels {
        return false;
    }
    let m = i32(level) - 1;
    let t0 = vec2i(vec2u(a) >> vec2u(level));
    let t1 = vec2i(vec2u(b) >> vec2u(level));
    let far = min(min(textureLoad(plant_pyramid, t0, m).x, textureLoad(plant_pyramid, t1, m).x),
                  min(textureLoad(plant_pyramid, vec2i(t0.x, t1.y), m).x, textureLoad(plant_pyramid, vec2i(t1.x, t0.y), m).x));
    return dn < far;
}

fn plant_put(list: u32, p: Plant) {
    let n = atomicAdd(&plant_counts[list], 1u);
    plants_out[pf.lists[list].x + n] = p;
}

@compute @workgroup_size(64)
fn cs_plants(@builtin(workgroup_id) wid: vec3u, @builtin(local_invocation_index) li: u32) {
    // (the first square; from bit 24 the pyramid's levels, 0: no test against it)
    let cell = plant_cells[(pc.first & 0xffffffu) + wid.x];
    let kind = pf.kinds[cell.kind];
    let seed = kind.info.z;
    let spacing = kind.place.x;
    let corner = vec2i(cell.qx, cell.qz);
    // the place on the finest lattice
    var at = corner + vec2i(i32(li & 7u), i32(li >> 3u));
    for (var k = cell.level; k > 0u; k--) {
        at = at * 2 + plant_child(at, seed, k);
    }
    // its rank, and from that how far it is seen
    var rank = 0u;
    var a = at;
    while rank < kind.info.w {
        let p = a >> vec2u(1u);
        if any(p * 2 + plant_child(p, seed, rank + 1u) != a) {
            break;
        }
        a = p;
        rank += 1u;
    }
    let h0 = plant_hash(at, seed + 1u);
    let h1 = plant_hash(at, seed + 2u);
    let h2 = plant_hash(at, seed + 3u);
    let own = plant_low(h0);
    var gone = kind.place.y * exp2(f32(rank) + own);
    gone = min(gone, kind.place.z * (0.75 + 0.25 * own));
    let xz = vec2f(cell.x, cell.z) + (vec2f(at - corner * i32(1u << cell.level)) + vec2f(plant_low(h1), plant_high(h1))) * spacing;
    let eye = view.lod.xyz;
    if distance(xz, eye.xz) >= gone {
        return;
    }
    // whether it grows: the paint, the mask, its patches, the ground's layers and slope
    let paint = plant_paint(xz);
    if ((kind.on.x >> min(paint.kind, 31u)) & 1u) == 0u {
        return;
    }
    var grows = kind.place.w * paint.grow;
    var trodden = 0.0;
    if pf.mask.z > 0.0 {
        let uv = (xz - pf.mask.xy) * pf.mask.zw;
        if all(uv >= vec2f(0.0)) && all(uv <= vec2f(1.0)) {
            let m = textureSampleLevel(plant_mask, plant_smp, uv, 0.0).xy;
            grows *= m.x;
            trodden = m.y;
        }
    }
    let luck = plant_high(h0);
    if kind.patches.x > 0.0 {
        let n = plant_noise(vec2f(at) * (spacing * kind.patches.x), seed + 9u);
        grows *= smoothstep(1.0 - kind.patches.y, 1.0 - 0.6 * kind.patches.y, n);
    }
    if luck >= grows {
        return;
    }
    let ground = plant_ground(xz);
    if !ground.ok {
        return;
    }
    // (the band of heights it keeps to, thinner towards its edges: the land under it moves by millimetres as the camera comes near)
    let soft = min(0.1 * (kind.foot.w - kind.foot.z), 0.25);
    grows *= clamp((ground.h - kind.foot.z) / soft, 0.0, 1.0) * clamp((kind.foot.w - ground.h) / soft, 0.0, 1.0);
    let rise = length(ground.slope);
    grows *= smoothstep(kind.grows.x, kind.grows.y, dot(ground.weights, kind.layers)) * (1.0 - smoothstep(0.75 * kind.grows.z, kind.grows.z, rise));
    if luck >= grows {
        return;
    }
    let pos = vec3f(xz.x, ground.h, xz.y);
    let d = distance(pos, eye);
    if d >= gone {
        return;
    }
    // (a tall one right before the eye would hide everything: there it draws back)
    let near = f32(kind.info.x >> 8u) * 0.01;
    let clear = smoothstep(near, 2.0 * near + 1e-3, distance(xz, eye.xz));
    if near > 0.0 && clear <= 0.0 {
        return;
    }
    // (a track goes through a cushion: near by each corner of it asks the mask for itself, if there is anything to find)
    var about = trodden;
    if pf.mask.z > 0.0 && d < 90.0 {
        let r = 0.7 * kind.patches.z * kind.size.y;
        for (var k = 0u; k < 4u; k++) {
            let o = select(vec2f(r, 0.0), vec2f(0.0, r), k > 1u) * select(1.0, -1.0, (k & 1u) == 1u);
            about = max(about, textureSampleLevel(plant_mask, plant_smp, (xz + o - pf.mask.xy) * pf.mask.zw, 0.0).y);
        }
    }
    let seen = clamp((gone - d) / (0.25 * gone), 0.0, 1.0);
    let out_there = clamp((d - kind.place.y) / max(kind.place.z - kind.place.y, 1e-3), 0.0, 1.0);
    // (at the edge of what it likes it stays smaller, down to nothing: the land under it moves a little as the camera comes near)
    let likes = clamp((grows - luck) / max(kind.place.w * paint.grow, 1e-3), 0.0, 1.0);
    let scale = mix(kind.size.x, kind.size.y, plant_low(h2)) * mix(1.0, kind.size.z, out_there) * min(0.55 + 0.9 * likes, 1.0) * min(16.0 * likes, 1.0)
        * seen * seen * (3.0 - 2.0 * seen) * select(1.0, clear, near > 0.0);
    let radius = kind.patches.z * scale + 0.5 * kind.tint0.w;
    if !plant_in_view(pos, radius) {
        return;
    }
    let levels_hiz = pc.first >> 24u;
    if levels_hiz > 0u {
        if plant_occluded(pos, radius, levels_hiz) {
            return;
        }
    }
    var out: Plant;
    out.pos = pos;
    out.scale = scale;
    let turn = plant_high(h2) * 6.2831853;
    out.turn = pack2x16snorm(vec2f(cos(turn), sin(turn)));
    let up = normalize(mix(normalize(vec3f(-ground.slope.x, 1.0, -ground.slope.y)), vec3f(0.0, 1.0, 0.0), kind.grows.w));
    out.up = pack2x16snorm(up.xz);
    let far = kind.tint0.w * scale * (1.0 - trodden);
    out.bend = pack2x16float(plant_wind(xz, pf.gusts.xy, pf.wind.xy, far));
    out.bend_before = pack2x16float(plant_wind(xz, pf.gusts.zw, pf.wind.zw, far));
    // (the colour's own number, and a slow drift over the land)
    let drift = plant_noise(vec2f(at) * (spacing * (1.0 / 11.0)), seed + 10u);
    let h3 = plant_hash(at, seed + 4u);
    let tint = mix(kind.tint0.xyz, kind.tint1.xyz, clamp(0.5 * plant_low(h3) + drift - 0.25, 0.0, 1.0));
    var soil = plant_ground_color(ground.weights);
    if paint.color.w > 0.004 {
        let root = paint.color.xyz / paint.color.w;
        let weights = ground.weights / max(dot(ground.weights, vec4f(1.0)), 1e-3);
        let mean = terrain.mean[0].xyz * weights.x + terrain.mean[1].xyz * weights.y + terrain.mean[2].xyz * weights.z + terrain.mean[3].xyz * weights.w;
        soil = mix(soil, soil * min(root * root / max(mean, vec3f(0.004)), vec3f(12.0)), paint.color.w);
    }
    // (colours above 1 fit too: an eighth of them, their roots in 8 bits)
    out.ground = pack4x8unorm(vec4f(sqrt(clamp(soil, vec3f(0.0), vec3f(1.0))), kind.ends.w * smoothstep(0.0, 0.55, out_there)));
    // ((far_shadow.rs) how much of the sun the hills and woods beyond the cascades leave it, once for all of it)
    out.state = pack2x16unorm(vec2f(about, 1.0 - clamp(far_dark(pos, normalize(vec3f(-ground.slope.x, 1.0, -ground.slope.y))), 0.0, 1.0)));
    out.clear = cloud_shadow(pos);
    // its level, two of them in a band of 12 percent before one ends (each plant at a distance of its own)
    var level = 0u;
    var share = 0.0;
    let dl = d * (0.92 + 0.16 * own);
    let levels = kind.info.x & 0xffu;
    while level + 1u < levels {
        let end = kind.ends[level];
        if dl < end {
            share = clamp((dl - 0.88 * end) / (0.12 * end), 0.0, 1.0);
            break;
        }
        level += 1u;
    }
    let first = kind.info.y;
    if cell.shadow != 0u {
        out.tint = 0u;
        plant_put(first + 2u * levels, out);
        return;
    }
    let q = u32(share * 128.0);
    let packed = pack4x8unorm(vec4f(sqrt(clamp(tint * 0.25, vec3f(0.0), vec3f(1.0))), 0.0));
    if q == 0u {
        out.tint = packed;
        plant_put(first + 2u * level, out);
        return;
    }
    let byte = min(q, 127u);
    out.tint = packed | ((0x80u | byte) << 24u);
    plant_put(first + 2u * level + 1u, out);
    out.tint = packed | (byte << 24u);
    plant_put(first + 2u * level + 3u, out);
}

// the lists' numbers into the draws from pc.first on (a workgroup: 64 of them)
@compute @workgroup_size(64)
fn cs_plants_end(@builtin(global_invocation_id) gid: vec3u) {
    let i = pc.first + gid.x;
    if i >= arrayLength(&plant_draws) || i >= 144u {
        return;
    }
    let m = pf.meshes[i];
    let n = atomicLoad(&plant_counts[pf.draws[i].w]);
    plant_draws[i] = PlantDraw(m.x, n, m.y, bitcast<i32>(m.z), 0u);
}

// ---------------------------------------------------------------- drawing them

struct PlantOut {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) world: vec3f,
    // the uv, the height (0 at the foot, 1 at the top), the sun's light
    @location(2) uv: vec4f,
    @location(3) @interpolate(flat) tint: vec4f,
    @location(4) @interpolate(flat) ground: vec4f,
    // where it was in the last frame's clip space
    @location(5) before: vec4f,
    // the material, the kind, the cross-fade's byte
    @location(6) @interpolate(flat) ids: vec3u,
    // how far the wind moved it on the screen since the last frame (pixels), how flat it is trodden
    @location(7) own: vec2f,
}

struct PlantPoint {
    world: vec3f,
    before: vec3f,
    normal: vec3f,
    // the height: 0 .. 1, how flat it is trodden
    high: f32,
    trodden: f32,
}

// a corner of a plant: its size and turn, trodden flat, bent by the wind (longer at the top; what goes sideways comes down)
fn plant_point(i: Plant, kind: PlantKind, v: Vertex) -> PlantPoint {
    let top = max(kind.size.w, 1e-3);
    let high = clamp(v.position_u.y / top, 0.0, 1.2);
    let r = unpack2x16snorm(i.turn);
    var flat = 0.0;
    if (i.state & 0xffffu) != 0u {
        let at = i.pos.xz + vec2f(v.position_u.x * r.x - v.position_u.z * r.y, v.position_u.x * r.y + v.position_u.z * r.x) * i.scale;
        flat = textureSampleLevel(plant_mask, plant_smp, (at - pf.mask.xy) * pf.mask.zw, 0.0).y;
    }
    let down = 1.0 - kind.foot.y * flat;
    let wide = 1.0 + 0.15 * flat * high;
    let l = vec3f(v.position_u.x * wide, v.position_u.y * down, v.position_u.z * wide) * i.scale;
    let p = vec3f(l.x * r.x - l.z * r.y, l.y, l.x * r.y + l.z * r.x);
    let n0 = vec3f(v.normal_v.x, v.normal_v.y / down, v.normal_v.z);
    let n = vec3f(n0.x * r.x - n0.z * r.y, n0.y, n0.x * r.y + n0.z * r.x);
    // upright on the slope
    let uz = unpack2x16snorm(i.up);
    let up = vec3f(uz.x, sqrt(max(1.0 - dot(uz, uz), 0.0)), uz.y);
    let tx = normalize(vec3f(up.y, -up.x, 0.0));
    let tz = cross(tx, up);
    let foot = tx * p.x + up * p.y + tz * p.z;
    // the wind, and a small flutter of each part of it
    let b0 = unpack2x16float(i.bend);
    let b1 = unpack2x16float(i.bend_before);
    let hh = high * high * (1.0 - flat);
    let phase = dot(i.pos.xz + p.xz, vec2f(2.3, 1.7)) + 5.0 * v.position_u.w;
    let f0 = b0 * (hh * (1.0 + 0.22 * sin(pf.time.x + phase)));
    let f1 = b1 * (hh * (1.0 + 0.22 * sin(pf.time.y + phase)));
    let len = max(p.y, 0.05 * top * i.scale + 1e-4);
    var out: PlantPoint;
    out.world = i.pos + foot + vec3f(f0.x, -0.5 * dot(f0, f0) / len, f0.y);
    out.before = i.pos + foot + vec3f(f1.x, -0.5 * dot(f1, f1) / len, f1.y);
    out.normal = tx * n.x + up * n.y + tz * n.z;
    out.high = clamp(high * (1.0 - 0.6 * flat), 0.0, 1.0);
    out.trodden = flat;
    return out;
}

// the sun's light at a corner: the cascade that holds it, one tap (a plant's corners lie close together); beyond them `away`
fn plant_sun(p: vec3f, away: f32) -> f32 {
    let n = u32(lights.shadow.x);
    let lo = 3.0 / lights.shadow.y;
    for (var k = 0u; k < n; k++) {
        let c = lights.cascades[k];
        let q = vec4f(p, 1.0);
        let s = vec3f(dot(c.u, q), dot(c.v, q), dot(c.d, q));
        if look_inside(s, lo) {
            let e = max(abs(s.x - 0.5), abs(s.y - 0.5)) / (0.5 - lo);
            let v = textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy, k, s.z + c.info.x * c.info.y * 1.5);
            return select(v, mix(v, away, smoothstep(0.85, 1.0, e)), k + 1u == n);
        }
    }
    return away;
}

@vertex
fn vs_plant(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> PlantOut {
    let d = pf.draws[pc.first];
    let i = plants[d.x + ii];
    let kind = pf.kinds[d.z];
    let v = vertex_at(vi);
    let p = plant_point(i, kind, v);
    let s = unpack2x16unorm(i.state);
    var out: PlantOut;
    out.position = view.view_proj * vec4f(p.world, 1.0);
    out.before = pf.before * vec4f(p.before, 1.0);
    let here = pf.before * vec4f(p.world, 1.0);
    out.own = vec2f(length(out.before.xy / max(out.before.w, 1e-3) - here.xy / max(here.w, 1e-3)) * 0.5 * pf.size.y, p.trodden);
    out.normal = p.normal;
    out.world = p.world;
    out.uv = vec4f(v.position_u.w, v.normal_v.w, p.high, plant_sun(p.world, s.y) * i.clear);
    let t = unpack4x8unorm(i.tint & 0xffffffu);
    out.tint = vec4f(t.xyz * t.xyz * 4.0, 0.0);
    let g = unpack4x8unorm(i.ground);
    out.ground = vec4f(g.xyz * g.xyz, g.w);
    out.ids = vec3u(d.y, d.z, i.tint >> 24u);
    return out;
}

// the plant's light: soft leaves, lit from both sides, darker at the foot, the ground's colour the farther away the more
fn plant_light(f: PlantOut, front: bool) -> LookLight {
    let m = materials[f.ids.x];
    let kind = pf.kinds[f.ids.y];
    let c0 = base_color(m, f.uv.xy, dpdxFine(f.uv.xy) * look.sun_h.w, dpdyFine(f.uv.xy) * look.sun_h.w);
    if PLANT_HOLES {
        if c0.w < m.alpha_cutoff || look_faded(f.ids.z, f.position.xy) {
            discard;
        }
    }
    let share = f.ground.w;
    var n = normalize(f.normal);
    n = select(-n, n, front);
    // (the normals of a meadow: between its leaves' and the ground's)
    n = normalize(mix(n, vec3f(0.0, 1.0, 0.0), max(kind.patches.w, share)) + vec3f(0.0, 1e-3, 0.0));
    let foot = mix(1.0 - kind.foot.x, 1.0, f.uv.z);
    // (crushed: its stalks and the earth between them)
    let crushed = mix(vec3f(1.0), vec3f(0.58, 0.55, 0.46), f.own.y);
    let c = mix(c0.xyz * f.tint.xyz * crushed, f.ground.xyz, share);
    let shade = mix(foot, 1.0, share);
    let nl = dot(n, lights.sun_dir.xyz);
    let through = kind.tint1.w * (1.0 - share);
    let lit = max(nl, 0.0) * (1.0 - 0.3 * through) + through * max(0.25 - nl, 0.0) * 0.6;
    var ambient = lights.ambient.xyz;
    if look.sky.w != 0.0 {
        ambient = sky_irradiance(n);
    } else if lights.env.x > 0.0 {
        ambient = sh_irradiance(n) * lights.env.x;
    }
    var out: LookLight;
    out.direct = c * lights.sun_color.xyz * (lit * f.uv.w * mix(0.6 + 0.4 * foot, 1.0, share) * 0.96 * (1.0 / PI)) + m.emissive;
    // (the farther away, the less of the sky: between its bumps and what grows on it the land sees two thirds of it, and what is left of a
    // plant there must not stand out from it.  Measured beside the bare ground of the heath)
    out.ambient = c * ambient * (shade * mix(1.0, 0.67, share) * 0.96);
    out.normal = n;
    return out;
}

// where the point was in the last frame minus where it is (uv), as temporal.wgsl's fs_motion gives it; what the wind hardly moves
// goes with the camera like the rest of the picture (temporal.wgsl STILL): the far fields come as much to rest as the land
fn plant_motion(f: PlantOut) -> vec4f {
    if f.own.x < 0.12 {
        return vec4f(64.0, 64.0, 0.0, 1.0);
    }
    let was = vec2f(f.before.x, -f.before.y) / f.before.w * 0.5 + 0.5;
    let is = f.position.xy * pf.size.zw - vec2f(pf.shift.x, -pf.shift.y) * 0.5;
    return vec4f(was - is, 0.0, 1.0);
}

// (plants.rs sets it) the pipeline draws a list with holes or of a cross-fade
@id(2) override PLANT_HOLES: bool = false;

@fragment
fn fs_plant(f: PlantOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return look_out(plant_light(f, front));
}

struct PlantMoved {
    @location(0) color: vec4f,
    @location(1) motion: vec4f,
}

@fragment
fn fs_plant_moved(f: PlantOut, @builtin(front_facing) front: bool) -> PlantMoved {
    return PlantMoved(look_out(plant_light(f, front)), plant_motion(f));
}

@fragment
fn fs_plant_split(f: PlantOut, @builtin(front_facing) front: bool) -> LookSplit {
    return look_split(plant_light(f, front));
}

struct PlantSplitMoved {
    @location(0) direct: vec4f,
    @location(1) ambient: vec4f,
    @location(2) motion: vec4f,
}

@fragment
fn fs_plant_split_moved(f: PlantOut, @builtin(front_facing) front: bool) -> PlantSplitMoved {
    let s = look_split(plant_light(f, front));
    return PlantSplitMoved(s.direct, s.ambient, plant_motion(f));
}

// ---------------------------------------------------------------- their shadows (the near cascades)

struct PlantShadowOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) material: u32,
}

@vertex
fn vs_plant_shadow(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> PlantShadowOut {
    let d = pf.draws[pc.first];
    let i = plants[d.x + ii];
    let v = vertex_at(vi);
    let p = plant_point(i, pf.kinds[d.z], v);
    var out: PlantShadowOut;
    out.position = view.view_proj * vec4f(p.world, 1.0);
    out.position.z = min(out.position.z, out.position.w);
    out.uv = vec2f(v.position_u.w, v.normal_v.w);
    out.material = d.y;
    return out;
}

@fragment
fn fs_plant_shadow(f: PlantShadowOut) {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let m = materials[f.material];
    if base_color(m, f.uv, dx, dy).w < m.alpha_cutoff {
        discard;
    }
}
