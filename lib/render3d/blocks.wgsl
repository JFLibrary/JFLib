// blocks: (third review) the sorted blended instances cut into blocks of one number of vertices (docs/RENDER3D.md
// "Durchsichtiges").  One draw draws all of them, so that they blend in their order, and an instanced draw gives each
// instance the same number of vertices: with that of the largest mesh, 2000 plates beside one grid of 300 000 indices ran
// through 600 million vertices.  So a block is an instance of the draw: pc.k vertices (scene.rs picks them by the meshes),
// and an instance of the scene takes as many blocks one after the other as its mesh needs.
//
//   count    per place of the sorted list its number of blocks; per TILE places their sum
//   up       sums of TILE sums (a list of more than TILE * TILE places)
//   top      the last sums (TILE at most) into the number of blocks before each, all of them into the draw and the
//            dispatch of `expand`
//   down     a level's numbers into the number of blocks before each, from the level above: at the end `sums` holds, per
//            place of the sorted list, its first block
//   expand   per block its instance (by bisection in those first blocks) and its part of the mesh
//   one      instead of count .. down when every mesh fits into one block: as many blocks as instances (`expand` with
//            pc.len 0: block b is place b)

struct BlendList {
    vertex_count: u32,
    count: u32,
    first_vertex: u32,
    first_instance: u32,
    items: array<vec4u>,
}

// a list's VkDrawIndexedIndirectCommand: its mesh's indices and base vertex
struct DrawRecord {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    vertex_offset: i32,
    first_instance: u32,
}

// the dispatch of `expand`, then the draw (VkDrawIndirectCommand: vertices per block, blocks)
struct Args {
    x: u32,
    y: u32,
    z: u32,
    pad: u32,
    vertex_count: u32,
    blocks: u32,
    first_vertex: u32,
    first_instance: u32,
}

struct Push {
    // a block's vertices (a multiple of 3)
    k: u32,
    // where the level worked on begins in `sums`, how many it has, where the one above begins
    at: u32,
    len: u32,
    up: u32,
    // the blocks there is room for
    room: u32,
}

@group(0) @binding(0) var<storage, read> blend: BlendList;
@group(0) @binding(1) var<storage, read> records: array<DrawRecord>;
// per place of the sorted list, then per TILE of them, then per TILE of those
@group(0) @binding(2) var<storage, read_write> sums: array<u32>;
@group(0) @binding(3) var<storage, read_write> args: Args;
// per block: the instance's slot, its first index in its pool, the mesh's base vertex, its number of indices and (from
// bit 29) the list's flags (1: 32-bit indices, 2: double-sided, 4: mirrored); draw.wgsl's vs_blend
@group(0) @binding(4) var<storage, read_write> blocks: array<vec4u>;
// (expand: `sums` finished, only read)
@group(0) @binding(5) var<storage, read> starts: array<u32>;
var<immediate> pc: Push;

const TILE: u32 = 256u;
var<workgroup> total: atomic<u32>;
var<workgroup> run: array<u32, 256>;

// the blocks of the place g of the sorted list
fn blocks_of(g: u32) -> u32 {
    if g >= min(blend.count, arrayLength(&blend.items)) {
        return 0u;
    }
    let n = records[blend.items[g].z].index_count;
    return n / pc.k + select(0u, 1u, n % pc.k != 0u);
}

@compute @workgroup_size(256)
fn count(@builtin(global_invocation_id) gid: vec3u, @builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wid: vec3u) {
    let n = blocks_of(gid.x);
    sums[gid.x] = n;
    atomicAdd(&total, n);
    workgroupBarrier();
    if li == 0u {
        sums[pc.up + wid.x] = atomicLoad(&total);
    }
}

@compute @workgroup_size(256)
fn up(@builtin(global_invocation_id) gid: vec3u, @builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wid: vec3u) {
    if gid.x < pc.len {
        atomicAdd(&total, sums[pc.at + gid.x]);
    }
    workgroupBarrier();
    if li == 0u {
        sums[pc.up + wid.x] = atomicLoad(&total);
    }
}

// the running sums of the workgroup's values in `run`, its own one included (Sklansky: at step s the upper half of each
// 2 << s places takes the last of the lower half, which the step does not write)
fn scan(li: u32) {
    for (var s = 0u; s < 8u; s++) {
        workgroupBarrier();
        if ((li >> s) & 1u) != 0u {
            run[li] += run[((li >> s) << s) - 1u];
        }
    }
    workgroupBarrier();
}

@compute @workgroup_size(256)
fn top(@builtin(local_invocation_index) li: u32) {
    var n = 0u;
    if li < pc.len {
        n = sums[pc.at + li];
    }
    run[li] = n;
    scan(li);
    let all = run[li];
    if li < pc.len {
        sums[pc.at + li] = all - n;
    }
    if li == TILE - 1u {
        // (more than there is room for cannot be: scene.rs counts every instance in the scene)
        let m = min(all, pc.room);
        args.x = m / TILE + select(0u, 1u, m % TILE != 0u);
        args.blocks = m;
    }
}

@compute @workgroup_size(256)
fn down(@builtin(global_invocation_id) gid: vec3u, @builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wid: vec3u) {
    var n = 0u;
    if gid.x < pc.len {
        n = sums[pc.at + gid.x];
    }
    run[li] = n;
    scan(li);
    if gid.x < pc.len {
        sums[pc.at + gid.x] = sums[pc.up + wid.x] + run[li] - n;
    }
}

@compute @workgroup_size(1)
fn one() {
    let m = min(min(blend.count, arrayLength(&blend.items)), pc.room);
    args.x = m / TILE + select(0u, 1u, m % TILE != 0u);
    args.blocks = m;
}

@compute @workgroup_size(256)
fn expand(@builtin(global_invocation_id) gid: vec3u) {
    let b = gid.x;
    let n = min(blend.count, arrayLength(&blend.items));
    if b >= pc.room || n == 0u {
        return;
    }
    // the last place whose first block is not behind b
    var lo = min(b, n - 1u);
    var first = lo;
    if pc.len != 0u {
        lo = 0u;
        var hi = n;
        while hi - lo > 1u {
            let mid = (lo + hi) >> 1u;
            if starts[mid] <= b {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        first = starts[lo];
    }
    let e = blend.items[lo];
    let r = records[e.z];
    let off = (b - first) * pc.k;
    // (the last workgroup reaches beyond the last block: those are not drawn)
    var m = 0u;
    if off < r.index_count {
        m = min(pc.k, r.index_count - off);
    }
    blocks[b] = vec4u(e.y, r.first_index + off, bitcast<u32>(r.vertex_offset), m | (e.w << 29u));
}
