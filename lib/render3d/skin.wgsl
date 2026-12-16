// skin: (GAME2 wave 2a) the skinning pass (docs/RENDER3D.md "Skinning (G7i)").  Every posed mesh of a scene gets its
// vertices from its skinned mesh's bind pose and the joints of its instance, by linear blend skinning: the 3 x 4 matrices
// of a vertex's four joints blended by its weights, the position through the blend, the normal through the blend's
// cofactors (the inverse transpose up to a factor: a joint scaled unevenly keeps its normals right) and normalised, the uv
// as it is.  One invocation per vertex, one job per posed mesh; a workgroup finds its job by halving over the jobs' first
// workgroups.  The vertices go into the renderer's pool at the posed mesh's place, where draw.wgsl's vertex shaders read them
// as they read any mesh's: nothing after this pass knows of skinning (the camera, its occlusion test, the sun's cascades,
// blended instances).

struct Vertex {
    position_u: vec4f,
    normal_v: vec4f,
}

struct Push {
    // the jobs, the first workgroup of this dispatch, where the palettes begin in `data` (in vec4u)
    jobs: u32,
    first: u32,
    palettes: u32,
}

@group(0) @binding(0) var<storage, read_write> vertices: array<Vertex>;
// per vertex of a skinned mesh: joints 0 | 1 << 16, joints 2 | 3 << 16, weights 0 | 1 << 16, weights 2 | 3 << 16 (unorm16,
// the four summing to 65535)
@group(0) @binding(1) var<storage, read> attrs: array<vec4u>;
// the jobs, two vec4u each: (first vertex of the skinned mesh, first vertex of the posed mesh, vertices, first of its
// attributes), (first joint of its palette or u32::MAX for the bind pose, joints, first workgroup, 0); then the palettes, three
// rows of a 3 x 4 matrix per joint (f32 bits)
@group(0) @binding(2) var<storage, read> data: array<vec4u>;
var<immediate> pc: Push;

const BIND_POSE: u32 = 0xffffffffu;

// row k of joint j's matrix (j below the palette's joints: the CPU checked the attributes, min() keeps a bad one inside)
fn row(first: u32, last: u32, j: u32, k: u32) -> vec4f {
    return bitcast<vec4f>(data[pc.palettes + (first + min(j, last)) * 3u + k]);
}

@compute @workgroup_size(64)
fn skin(@builtin(workgroup_id) wg: vec3u, @builtin(local_invocation_index) li: u32) {
    let g = pc.first + wg.x;
    // the last job whose first workgroup is g or before (the first job's is 0)
    var lo = 0u;
    var hi = pc.jobs;
    loop {
        if hi - lo <= 1u {
            break;
        }
        let mid = (lo + hi) / 2u;
        if data[mid * 2u + 1u].z <= g {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let a = data[lo * 2u];
    let b = data[lo * 2u + 1u];
    let k = (g - b.z) * 64u + li;
    if k >= a.z {
        return;
    }
    let v = vertices[a.x + k];
    if b.x == BIND_POSE {
        vertices[a.y + k] = v;
        return;
    }
    let s = attrs[a.w + k];
    let last = b.y - 1u;
    let w0 = f32(s.z & 0xffffu) / 65535.0;
    let w1 = f32(s.z >> 16u) / 65535.0;
    let w2 = f32(s.w & 0xffffu) / 65535.0;
    let w3 = f32(s.w >> 16u) / 65535.0;
    let j0 = s.x & 0xffffu;
    let j1 = s.x >> 16u;
    let j2 = s.y & 0xffffu;
    let j3 = s.y >> 16u;
    let r0 = w0 * row(b.x, last, j0, 0u) + w1 * row(b.x, last, j1, 0u) + w2 * row(b.x, last, j2, 0u) + w3 * row(b.x, last, j3, 0u);
    let r1 = w0 * row(b.x, last, j0, 1u) + w1 * row(b.x, last, j1, 1u) + w2 * row(b.x, last, j2, 1u) + w3 * row(b.x, last, j3, 1u);
    let r2 = w0 * row(b.x, last, j0, 2u) + w1 * row(b.x, last, j1, 2u) + w2 * row(b.x, last, j2, 2u) + w3 * row(b.x, last, j3, 2u);
    let p = vec4f(v.position_u.xyz, 1.0);
    let pos = vec3f(dot(r0, p), dot(r1, p), dot(r2, p));
    // the blend's columns; its inverse transpose is (c1 x c2, c2 x c0, c0 x c1) / det column by column
    let c0 = vec3f(r0.x, r1.x, r2.x);
    let c1 = vec3f(r0.y, r1.y, r2.y);
    let c2 = vec3f(r0.z, r1.z, r2.z);
    let x12 = cross(c1, c2);
    let n0 = v.normal_v.xyz;
    var n = x12 * n0.x + cross(c2, c0) * n0.y + cross(c0, c1) * n0.z;
    // (a mirroring blend: the cofactors turn the normal round, the determinant turns it back)
    if dot(c0, x12) < 0.0 {
        n = -n;
    }
    let l = dot(n, n);
    if l > 0.0 {
        n = n * inverseSqrt(l);
    } else {
        n = n0;
    }
    vertices[a.y + k] = Vertex(vec4f(pos, v.position_u.w), vec4f(n, v.normal_v.w));
}
