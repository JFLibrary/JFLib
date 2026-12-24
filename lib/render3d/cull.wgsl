// cull: one view's visibility.  Every instance whose bounding sphere is not completely outside one of
// the view's six planes goes into its list (of its mesh, side and alpha class): visible[lists[l].x + n] = instance,
// with n from draws[lists[l].w].instance_count, which is then the list's indirect draw (docs/RENDER3D.md; the
// records lie by width of indices, class and side, so a combination is one multi-draw).  A free slot
// has radius -f32::MAX, so its first plane test rejects it and no shader line is spent on it; with
// pc.all (Scene::set_culling(false)) it is the only test.
//
// (G5d) Detail levels: a list whose mesh has them names them (lists[l].y, .z: the first, how many; each a threshold
// and a list, u32::MAX: not drawn); an instance takes the last one whose threshold its projected size (the sphere's
// diameter over the view's height, from the camera: view.lod) is below.
//
// (G5d) The camera's occlusion test in two phases (docs/RENDER3D.md "Verdeckung"): `early` takes what phase 2 of
// the frame before found visible (a bit per slot in `hidden`, 0: visible or changed since), `late` tests every
// instance in the view against the depth pyramid of what phase 1 drew (hiz.wgsl), adds what is visible and phase 1
// did not draw, and writes the bits for the next frame.  `main` is the plain test (shadow cascades, no occlusion).
//
// (G7f) In `main` the invocations of a warp claim their places in four turns by their list (l & 3): the hardware merges
// the atomicAdds of a warp's active invocations when they all have the same address, so lists that share warps (opaque
// and MASK instances of a mesh, mirrored ones, a few meshes in turn) no longer cost an atomicAdd per instance
// (docs/RENDER3D.md "Zähler der Listen").  `early` and `late` see few instances; there the turns cost more than they
// save, as did every way of counting in workgroup memory that was measured.
//
// (GAME2 wave 4b) The detail levels' cross-fade (view.lodx.y, the band: 0 none; the camera's views only): an instance whose
// size lies within the band above a level's threshold goes into two lists, the MASK lists of the finer level's mesh and of
// the coarser one's (the level entry's z and w), its slot in the low 24 bits of the entry and in the high 8 the share of
// the coarser level in 128ths, bit 7 set for the finer one; the fragment shaders of the MASK pipelines keep the pixels of
// their side of a fixed pattern (draw.wgsl faded).  Entries of instances that do not fade keep 0 there, as before.
//
// (GAME2 foundation round, S35) A list may be left out of some views (Renderer::set_mesh_views: bits 16 to 20 of lists[l].z, the
// four cascades and the camera; the list is the instance's own, its detail levels do not matter): pc.w names the view's bit in
// `main`, `main_blend` and `main_vm` (0: none), `early` and `late` are the camera's.  So a stand-in can cast the shadows of what it
// stands for into the coarse cascades, where its thousands of triangles do for millions.
//
// (G7f) BLEND: a list of blended instances (lists[l].z bit 31) is not drawn list by list.  The camera's culling
// (`main_blend` without the occlusion test, `late` with it) puts each blended instance in view into one list for all of
// them, `blend`, with the distance of its sphere's centre from the eye as the key of the sort that follows (sort.wgsl);
// `main` (the shadow cascades, a scene without blended instances) and `early` leave them out (they write no depth and cast
// no shadows).  `main` does not name `blend` at all: the validation's check of shader accesses goes by what an entry
// point names, and the cascades' culling runs right after the camera's

struct View {
    view_proj: mat4x4f,
    planes: array<vec4f, 6>,
    eye: vec4f,
    // (G5d) clip x = proj.x * x, clip y = proj.y * y, depth = proj.z + proj.w / z in the camera's space (z along
    // forward)
    proj: vec4f,
    // (G5d) the camera's eye (relative to the origin) and fy: a sphere of radius r at distance d has the size
    // r fy / d (the same in every view)
    lod: vec4f,
    // (G7f) forward, and w 1 for an orthographic view (proj: depth = proj.z + proj.w z, clip x and y without a division)
    dir: vec4f,
    // (G7f) x 1: the detail levels' camera is orthographic (a sphere's size is r lod.w at any distance); (GAME2 wave 4b) y the
    // band of the levels' cross-fade (0: none), z the casters' planes (a shadow cascade's: the camera's view swept toward the
    // sun, Scene::set_shadow_casters; 0: none), w how far a cascade's filters reach (a sphere grows by it for them)
    lodx: vec4f,
    // (GAME2 wave 4b) a caster whose sphere lies outside one of them cannot shadow what the camera sees (inside: dot(n, p) +
    // d >= 0)
    casters: array<vec4f, 12>,
}

// VkDrawIndexedIndirectCommand
struct DrawCmd {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    vertex_offset: i32,
    first_instance: u32,
}

struct Push {
    count: u32,
    all: u32,
    // (G5d) late: the target's size in pixels, the pyramid's levels ((S35) main, main_blend, main_vm: w the view's bit)
    w: u32,
    h: u32,
    levels: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> spheres: array<vec4f>;
@group(0) @binding(2) var<storage, read> list_of: array<u32>;
// per list: its first place in `visible`, its detail levels' first entry and number, its draw record; then the
// levels: threshold (f32 bits), list
@group(0) @binding(3) var<storage, read> lists: array<vec4u>;
@group(0) @binding(4) var<storage, read_write> draws: array<DrawCmd>;
@group(0) @binding(5) var<storage, read_write> visible: array<u32>;
// (G5d) bit i & 31 of word i >> 5: slot i was hidden in phase 2 of the frame before
@group(0) @binding(6) var<storage, read_write> hidden: array<u32>;
// (G7f) the blended instances in view: a head (the vertices of a block from the CPU, the instances counted here; the
// layout of a VkDrawIndirectCommand, as the particles' list has it), then per instance its key (the bits of !distance
// squared: farthest first), slot, the draw record of its list and the list's flags (bit 0 32-bit indices, 1 double-sided,
// 2 mirrored), for sort.wgsl and blocks.wgsl
struct BlendList {
    vertex_count: u32,
    count: atomic<u32>,
    first_vertex: u32,
    first_instance: u32,
    items: array<vec4u>,
}
@group(0) @binding(7) var<storage, read_write> blend: BlendList;
// (G5d) the depth pyramid of this frame's phase 1 (late only): mip m holds level m + 1
@group(1) @binding(0) var pyramid: texture_2d<f32>;
var<immediate> pc: Push;

// (G7f) lists[l].z: the number of detail levels in the low 16 bits; (S35) bits 16 to 19: not in that cascade, 20: not in the
// camera's views; 21 far_shadow.rs's, 22 to 26 the mesh's own band of the cross-fade; bit 27 the viewmodel's, 28 32-bit indices, 29
// double-sided, 30 mirrored, 31 blended
const LEVELS: u32 = 0xffffu;
const BLENDED: u32 = 0x80000000u;
const VIEWMODEL: u32 = 0x08000000u;
const NO_CAMERA: u32 = 0x00100000u;

// (G5d) the bits of a workgroup's 256 slots, put together before they are written
var<workgroup> hid: array<atomic<u32>, 8>;

// the sphere is not completely outside one of the six planes; (GAME2 wave 4b) nor, grown by the reach of a cascade's
// filters, outside one of the casters' planes
fn in_view(s: vec4f) -> bool {
    let nr = -s.w;
    for (var k = 0u; k < 6u; k++) {
        let p = view.planes[k];
        if dot(p.xyz, s.xyz) + p.w < nr {
            return false;
        }
    }
    let n = u32(view.lodx.z);
    let grown = nr - view.lodx.w;
    for (var k = 0u; k < n; k++) {
        let p = view.casters[k];
        if dot(p.xyz, s.xyz) + p.w < grown {
            return false;
        }
    }
    return true;
}

const NONE: u32 = 0xffffffffu;

// (GAME2 foundation round, S35) slot i's mesh is not drawn in the view with this bit (Renderer::set_mesh_views)
fn left_out(i: u32, bit: u32) -> bool {
    return (lists[list_of[i]].z & bit) != 0u;
}

// (G5d) the list of slot i with sphere s: its mesh's, or that of the detail level its size picks (NONE: not drawn)
fn pick(i: u32, s: vec4f) -> u32 {
    var l = list_of[i];
    let info = lists[l];
    let levels = info.z & LEVELS;
    if levels > 0u && view.lod.w > 0.0 {
        let d = select(max(distance(s.xyz, view.lod.xyz), 1e-30), 1.0, view.lodx.x != 0.0);
        let size = s.w * view.lod.w / d;
        for (var k = 0u; k < levels; k++) {
            let e = lists[info.y + k];
            if size >= bitcast<f32>(e.x) {
                break;
            }
            l = e.y;
        }
    }
    return l;
}


// slot i into list l
fn add(i: u32, l: u32) {
    let info = lists[l];
    let n = atomicAdd(&draws[info.w].instance_count, 1u);
    visible[info.x + n] = i;
}

// (GAME2 wave 4b) a fading instance: the finer level's MASK list and the coarser one's (NONE: that level draws nothing), the
// coarser level's share in 128ths (1 ..= 127); l2 NONE and q 0 when it does not fade
struct Fade {
    l1: u32,
    l2: u32,
    q: u32,
}

// (GAME2 wave 4b) whether slot i with sphere s fades between two levels in this view, and into which lists
fn fading(i: u32, s: vec4f) -> Fade {
    var out = Fade(NONE, NONE, 0u);
    let band = view.lodx.y;
    if !(band > 0.0) || view.lod.w <= 0.0 {
        return out;
    }
    let info = lists[list_of[i]];
    let levels = info.z & LEVELS;
    if levels == 0u {
        return out;
    }
    // ((GAME2, the region's trees) the mesh's own band, in sixteenths: Renderer::set_lod_band)
    let wide = max(band, f32((info.z >> 22u) & 31u) * 0.0625);
    let d = select(max(distance(s.xyz, view.lod.xyz), 1e-30), 1.0, view.lodx.x != 0.0);
    let size = s.w * view.lod.w / d;
    for (var k = 0u; k < levels; k++) {
        let e = lists[info.y + k];
        let t = bitcast<f32>(e.x);
        if size >= t {
            let top = t * (1.0 + wide);
            // (e.w: the finer level's MASK list; none for blended lists and the viewmodel's)
            if size < top && e.w != NONE {
                out.l1 = e.w;
                out.l2 = e.z;
                out.q = clamp(u32((top - size) / (t * wide) * 128.0), 1u, 127u);
            }
            return out;
        }
    }
    return out;
}

// (GAME2 wave 4b) a fading slot into its two lists: the finer level keeps the pattern's pixels at or above the coarser one's
// share, the coarser those below it
fn add_faded(i: u32, f: Fade) {
    let a = lists[f.l1];
    let n = atomicAdd(&draws[a.w].instance_count, 1u);
    visible[a.x + n] = i | ((0x80u | f.q) << 24u);
    if f.l2 != NONE {
        let b = lists[f.l2];
        let m = atomicAdd(&draws[b.w].instance_count, 1u);
        visible[b.x + m] = i | (f.q << 24u);
    }
}

// (G7f) the same in four turns by list (the header says why)
fn add_turns(i: u32, l: u32) {
    let info = lists[l];
    var n = 0u;
    for (var c = 0u; c < 4u; c++) {
        if (l & 3u) == c {
            n = atomicAdd(&draws[info.w].instance_count, 1u);
        }
    }
    visible[info.x + n] = i;
}

// (G7f) the list l is one of blended instances
fn blended(l: u32) -> bool {
    return (lists[l].z & BLENDED) != 0u;
}

// (G7f) the list l is not drawn list by list in the world's views: blended instances, or the viewmodel's (drawn by its
// own view, `main_vm`)
fn apart(l: u32) -> bool {
    return (lists[l].z & (BLENDED | VIEWMODEL)) != 0u;
}

// (G7f) the list l is the viewmodel's
fn viewmodel(l: u32) -> bool {
    return (lists[l].z & VIEWMODEL) != 0u;
}

// (G7f) slot i with sphere s, picked list l (blended), into the blended instances' list
fn add_blend(i: u32, s: vec4f, l: u32) {
    let d = s.xyz - view.eye.xyz;
    var key = ~bitcast<u32>(dot(d, d));
    if view.dir.w != 0.0 {
        // (G7f) orthographic: by the depth of the centre, the smallest (farthest) first
        key = bitcast<u32>(max(view.proj.z + view.proj.w * dot(d, view.dir.xyz), 0.0));
    }
    let info = lists[l];
    let n = atomicAdd(&blend.count, 1u);
    if n < arrayLength(&blend.items) {
        blend.items[n] = vec4u(key, i, info.w, (info.z >> 28u) & 7u);
    }
}

// the list slot i with sphere s takes in this view (NONE: none): every live instance with pc.all, else what is in view
fn chosen(i: u32, s: vec4f) -> u32 {
    // ((S35) a free slot's list may be an old one: its sphere is tested below)
    if pc.w != 0u && s.w >= 0.0 && left_out(i, pc.w) {
        return NONE;
    }
    if pc.all != 0u {
        return select(NONE, list_of[i], s.w >= 0.0);
    }
    if !in_view(s) {
        return NONE;
    }
    return pick(i, s);
}

@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i >= pc.count {
        return;
    }
    let s = spheres[i];
    let l = chosen(i, s);
    if l != NONE && !apart(l) {
        // (GAME2 wave 4b) the camera's cross-fade (the cascades have no band)
        let f = fading(i, s);
        if f.l1 != NONE {
            add_faded(i, f);
        } else {
            add_turns(i, l);
        }
    }
}

// (G7f) the viewmodel's view: its instances only (they are in no other view's lists)
@compute @workgroup_size(256)
fn main_vm(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i >= pc.count {
        return;
    }
    let l = chosen(i, spheres[i]);
    if l != NONE && viewmodel(l) {
        add(i, l);
    }
}

// (G7f) the camera without the occlusion test: blended instances into their own list
@compute @workgroup_size(256)
fn main_blend(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i >= pc.count {
        return;
    }
    let s = spheres[i];
    let l = chosen(i, s);
    if l == NONE || viewmodel(l) {
        return;
    }
    if blended(l) {
        add_blend(i, s, l);
    } else {
        // (GAME2 wave 4b) the camera's cross-fade
        let f = fading(i, s);
        if f.l1 != NONE {
            add_faded(i, f);
        } else {
            add_turns(i, l);
        }
    }
}

// (G5d) phase 1: what the frame before saw (or what changed since), in the view
@compute @workgroup_size(256)
fn early(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i >= pc.count {
        return;
    }
    if ((hidden[i >> 5u] >> (i & 31u)) & 1u) != 0u {
        return;
    }
    let s = spheres[i];
    if in_view(s) && !left_out(i, NO_CAMERA) {
        let l = pick(i, s);
        // (G7f) blended instances only in phase 2: they need the whole opaque depth, and draw nothing into it; the
        // viewmodel's in its own view
        if l != NONE && !apart(l) {
            // (GAME2 wave 4b) the cross-fade
            let f = fading(i, s);
            if f.l1 != NONE {
                add_faded(i, f);
            } else {
                add(i, l);
            }
        }
    }
}

// (G5d) the sphere lies behind everything the pyramid holds over its rectangle on the screen (false when in doubt):
// its nearest depth (reverse Z: the largest) below the smallest depth of the rectangle.  The rectangle is the
// projection of the box around the sphere in the camera's space, a pixel wider on each side; the level is the first
// whose texels make it at most 2 x 2 of them
fn occluded(s: vec4f) -> bool {
    let c = view.view_proj * vec4f(s.xyz, 1.0);
    // larger by what f32 rounds in the centre, the eye and the matrix
    let big = max(max(max(abs(s.x), abs(s.y)), abs(s.z)), max(max(abs(view.eye.x), abs(view.eye.y)), abs(view.eye.z)));
    let r = s.w * 1.0001 + big * 4e-6;
    let rx = view.proj.x * r;
    let ry = view.proj.y * r;
    var dn = 0.0;
    var x0 = 0.0;
    var x1 = 0.0;
    var y0 = 0.0;
    var y1 = 0.0;
    if view.dir.w != 0.0 {
        // (G7f) orthographic: the box's sides without a division, its nearest depth linear in z
        dn = view.proj.z + view.proj.w * (dot(view.dir.xyz, s.xyz - view.eye.xyz) - r);
        x0 = c.x - rx;
        x1 = c.x + rx;
        y0 = c.y - ry;
        y1 = c.y + ry;
    } else {
        let zn = c.w - r;
        // the near plane cuts it, or it reaches behind the eye: not tested
        if !(zn > 0.0) {
            return false;
        }
        dn = view.proj.z + view.proj.w / zn;
        let zf = c.w + r;
        x0 = min((c.x - rx) / zn, (c.x - rx) / zf);
        x1 = max((c.x + rx) / zn, (c.x + rx) / zf);
        y0 = min((c.y - ry) / zn, (c.y - ry) / zf);
        y1 = max((c.y + ry) / zn, (c.y + ry) / zf);
    }
    // (the near plane cuts it: not tested)
    if !(dn < 1.0) {
        return false;
    }
    // pixels from the top left (NDC y up), clamped before they become integers
    let size = vec2f(f32(pc.w), f32(pc.h));
    let lo = clamp(vec2f(x0 * 0.5 + 0.5, 0.5 - y1 * 0.5) * size, vec2f(-2.0), size + 2.0);
    let hi = clamp(vec2f(x1 * 0.5 + 0.5, 0.5 - y0 * 0.5) * size, vec2f(-2.0), size + 2.0);
    let top = vec2i(size) - 1;
    let a = clamp(vec2i(floor(lo)) - 1, vec2i(0), top);
    let b = clamp(vec2i(floor(hi)) + 1, vec2i(0), top);
    // level k: a texel covers 2^k pixels a side; e < 2^k pixels apart are at most two texels
    let e = u32(max(b.x - a.x, b.y - a.y));
    var level = 1u;
    if e > 1u {
        level = firstLeadingBit(e) + 1u;
    }
    if level > pc.levels {
        return false;
    }
    let m = i32(level) - 1;
    let t0 = vec2i(vec2u(a) >> vec2u(level));
    let t1 = vec2i(vec2u(b) >> vec2u(level));
    let far = min(min(textureLoad(pyramid, t0, m).x, textureLoad(pyramid, t1, m).x),
                  min(textureLoad(pyramid, vec2i(t0.x, t1.y), m).x, textureLoad(pyramid, vec2i(t1.x, t0.y), m).x));
    return dn < far;
}

// (G5d) phase 2: every instance in the view against the pyramid; what is visible and phase 1 did not draw goes into
// the lists, and every slot's bit is written for the next frame (a workgroup's 8 words at once: their old values are
// read before the barrier, the new ones written after it)
@compute @workgroup_size(256)
fn late(@builtin(global_invocation_id) gid: vec3u, @builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wid: vec3u) {
    let i = gid.x;
    var hide = true;
    if i < pc.count {
        let s = spheres[i];
        let drawn = ((hidden[i >> 5u] >> (i & 31u)) & 1u) == 0u;
        if in_view(s) && !left_out(i, NO_CAMERA) {
            let l = pick(i, s);
            if l != NONE && !viewmodel(l) {
                hide = occluded(s);
                // (G7f) every blended instance phase 2 finds visible (phase 1 draws none)
                if !hide && blended(l) {
                    add_blend(i, s, l);
                } else if !hide && !drawn {
                    // (GAME2 wave 4b) the cross-fade
                    let f = fading(i, s);
                    if f.l1 != NONE {
                        add_faded(i, f);
                    } else {
                        add(i, l);
                    }
                }
            }
        }
    }
    if hide {
        atomicOr(&hid[li >> 5u], 1u << (li & 31u));
    }
    workgroupBarrier();
    storageBarrier();
    let w = wid.x * 8u + li;
    if li < 8u && w < arrayLength(&hidden) {
        hidden[w] = atomicLoad(&hid[li]);
    }
}
