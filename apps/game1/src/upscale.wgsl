// upscale: the picture drawn smaller (upscale.rs) over the whole target, bilinear.  The words beside it
// (upscale_spv.rs) are these two entry points compiled by lib/wgsl: apps/game1/tools/shaders.py [--check]

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs_up(@builtin(vertex_index) vi: u32) -> Corner {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    return Corner(vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0), vec2f(x, y));
}

@fragment
fn fs_up(c: Corner) -> @location(0) vec4f {
    return textureSample(image, smp, c.uv);
}
