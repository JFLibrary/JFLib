// vertex -- a vertex of the pool every mesh lies in (store.rs Pool, binding `vertices` of the module this is put before).  Two forms
// lie side by side in it, in words of 16 bytes (docs/RENDER3D.md "Ecken in 16 Byte"; compact.rs writes the second one):
//
//   full      32 bytes: position and u, normal and v as f32, at 2 vi and 2 vi + 1
//   compact   16 bytes: at the low 28 bits of vi, whose bits 28 to 30 (1 ..= 7; 0: a full one) say with the vertex's top bit of y which
//             grids its values are on.  x: 21 bits of the position's x and the low 11 of its y; y: the high 10 of its y, 21 of its z,
//             the grids' low bit; z: 17 bits of u and 15 of the normal's first octahedral value; w: 17 of v and 15 of the second one
//
// A mesh's base vertex carries those bits, so an index plus the base vertex says all there is to know, for each mesh of a draw of many
// (Level Voll) as for a draw of one.  A position is a whole number of steps times a power of two: exact in f32, so what is equal in the
// mesh's data is equal here, and the depth passes and the main pass get the same bits.

struct Vertex {
    position_u: vec4f,
    normal_v: vec4f,
}

// the first compact vertex index, the bits of one that say where it lies
const COMPACT_FIRST: u32 = 0x10000000u;
const COMPACT_AT: u32 = 0x0fffffffu;

// 2^-e
fn vertex_step(e: u32) -> f32 {
    return bitcast<f32>((127u - e) << 23u);
}

// (compact.rs GRIDS) the exponents of the steps of position (x) and uv (y), 2^-e, by the bits of vi and the vertex's top bit
fn vertex_grid(vi: u32, y: u32) -> vec2u {
    let k = (vi >> 28u) * 2u - 2u + (y >> 31u);
    let g = k >> 2u;
    return vec2u(17u - g, 16u - (k & 3u) - select(0u, 2u, g == 3u));
}

fn vertex_place(w: vec4u, e: u32) -> vec3f {
    let x = bitcast<i32>(w.x << 11u) >> 11u;
    let y = bitcast<i32>(((w.x >> 21u) | (w.y << 11u)) << 11u) >> 11u;
    let z = bitcast<i32>(w.y << 1u) >> 11u;
    return vec3f(f32(x), f32(y), f32(z)) * vertex_step(e);
}

fn vertex_at(vi: u32) -> Vertex {
    if vi < COMPACT_FIRST {
        return Vertex(bitcast<vec4f>(vertices[2u * vi]), bitcast<vec4f>(vertices[2u * vi + 1u]));
    }
    let w = vertices[vi & COMPACT_AT];
    let e = vertex_grid(vi, w.y);
    let uv = vec2f(f32(bitcast<i32>(w.z << 15u) >> 15u), f32(bitcast<i32>(w.w << 15u) >> 15u)) * vertex_step(e.y);
    // the octahedral map unfolded
    let o = vec2f(f32(bitcast<i32>(w.z) >> 17u), f32(bitcast<i32>(w.w) >> 17u)) * (1.0 / 16383.0);
    let z = 1.0 - abs(o.x) - abs(o.y);
    let t = max(-z, 0.0);
    let n = normalize(vec3f(o.x + select(t, -t, o.x >= 0.0), o.y + select(t, -t, o.y >= 0.0), z));
    return Vertex(vec4f(vertex_place(w, e.x), uv.x), vec4f(n, uv.y));
}

// the position alone (a full vertex's, a compact one's)
fn vertex_position(vi: u32) -> vec3f {
    if vi < COMPACT_FIRST {
        return bitcast<vec4f>(vertices[2u * vi]).xyz;
    }
    let w = vertices[vi & COMPACT_AT];
    return vertex_place(w, vertex_grid(vi, w.y).x);
}

