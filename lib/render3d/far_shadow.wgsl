// far_shadow -- (GAME2 engine wave 1) the sun's shadows beyond the cascades: how high the shadow stands over every place of the
// land (far_shadow.rs; docs/RENDER3D.md "Ferne Schatten"; look.wgsl far_shadow reads what is made here).
//
// The land with all that stands on it, seen straight from above, is a map of heights (a depth pass: `tops`).  A ray of sun that
// reaches the place p has come down over p + t L (L: towards the sun on the ground) at the height y + t tan(elevation).  So the
// place lies in the shadow up to the height
//     H(p) = max over t of tops(p + t L) - t tan(elevation)
// and a point over p at the height y is lit when y > H(p).  H comes out of few passes by doubling: with the best of the first 2^k
// steps at every place, the best of 2^(k + 1) is the better of the place's own and that of the place 2^k steps towards the sun,
// lowered by the way.  A step is one texel along the axis the sun goes farther along; across it between two texels.  The place's own
// column is not in it (t begins with the first step): a wall does not stand in its own shadow.
//
// A texel: x the height (metres over the map's floor), y how far away what throws the shadow stands (metres: the penumbra).
// Beyond the near map the far one goes on: the height that stands there already, lowered by the way.

struct Far {
    // the way towards the sun in texels (x, z), the height the ray gains on it, its length (m)
    step: vec4f,
    // x: the heights' range (m), y: the map's side in texels, z: the far map goes on beyond this one, w: this is the fine map
    size: vec4f,
    // a texel of this map on the far one: xy + texel * z
    outer: vec4f,
}

@group(0) @binding(0) var tops: texture_depth_2d;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var outer_map: texture_2d<f32>;
var<immediate> pc: Far;

// nothing stands there
const NOTHING: f32 = -1000.0;

@vertex
fn vs_far(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f {
    return vec4f(f32(vi & 1u) * 4.0 - 1.0, f32(vi >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn beyond(p: vec2i) -> bool {
    return any(p < vec2i(0)) || any(p >= vec2i(i32(pc.size.y)));
}

// the far map's shadow at a texel beyond this one
fn farther(p: vec2i) -> vec2f {
    if pc.size.z == 0.0 {
        return vec2f(NOTHING, 0.0);
    }
    let at = pc.outer.xy + (vec2f(p) + 0.5) * pc.outer.z - 0.5;
    let i = floor(at);
    let f = at - i;
    let top = vec2i(textureDimensions(outer_map)) - 1;
    let q = vec2i(i);
    let a = mix(textureLoad(outer_map, clamp(q, vec2i(0), top), 0).xy, textureLoad(outer_map, clamp(q + vec2i(1, 0), vec2i(0), top), 0).xy, f.x);
    let b = mix(textureLoad(outer_map, clamp(q + vec2i(0, 1), vec2i(0), top), 0).xy, textureLoad(outer_map, clamp(q + vec2i(1, 1), vec2i(0), top), 0).xy, f.x);
    return mix(a, b, f.y);
}

// the height of the land at a texel
fn top(p: vec2i) -> vec2f {
    if beyond(p) {
        return farther(p);
    }
    return vec2f(textureLoad(tops, p, 0) * pc.size.x, 0.0);
}

// the best so far at a texel
fn best(p: vec2i) -> vec2f {
    if beyond(p) {
        return farther(p);
    }
    return textureLoad(src, p, 0).xy;
}

// the place a step towards the sun: the two texels it lies between (it is whole texels along one axis) and its share of the second
struct Place {
    a: vec2i,
    b: vec2i,
    share: f32,
}

fn stepped(at: vec4f) -> Place {
    let p = at.xy - 0.5 + pc.step.xy;
    let i = floor(p + 0.001);
    let f = max(p - i, vec2f(0.0));
    let q = vec2i(i);
    return Place(q, q + select(vec2i(0, 1), vec2i(1, 0), f.x > f.y), max(f.x, f.y));
}

@fragment
fn fs_far_first(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = stepped(at);
    let a = top(p.a);
    let b = top(p.b);
    // (on the fine map the lower of the two: the outermost columns of a house see past its edge, and the street along its sunny side,
    // whose window reaches into them, stays lit)
    let first = select(mix(a, b, p.share), select(a, b, b.x < a.x && p.share > 0.0), pc.size.w != 0.0);
    return vec4f(first + vec2f(-pc.step.z, pc.step.w), 0.0, 1.0);
}

@fragment
fn fs_far_step(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let here = textureLoad(src, vec2i(at.xy), 0).xy;
    let p = stepped(at);
    let there = mix(best(p.a), best(p.b), p.share) + vec2f(-pc.step.z, pc.step.w);
    return vec4f(select(here, there, there.x > here.x), 0.0, 1.0);
}
