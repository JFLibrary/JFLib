// render3dtest -- tests and measurements of lib/render3d (docs/RENDER3D.md), offscreen except `window`.
//
//   render3dtest --test NAME [--validate]    a test on the device's own level and on one limited to Basis:
//        shaders     wgsl::compile of lib/render3d/*.wgsl = the embedded SPIR-V, word for word
//        pixels      simple scenes against a ray caster on the CPU (cpu.rs): colour, lighting, the normals of
//                    a scaled ball, back faces, the depth buffer's values and order with reverse Z, also far away
//        visibility  the compute shader's lists against the exact test on the CPU, for random scenes with a
//                    fixed seed and for objects exactly at each face of the frustum; culled = not culled
//        changes     adding, moving, removing, places used again, material and mesh changed: the image =
//                    that of a scene built anew; only what changed goes up; both ways of uploading
//        many        many meshes and materials in a frame, pools and buffers growing, against the ray caster
//        levels      Basis and Voll draw the same image, byte for byte
//        coords      a scene at the origin and at 1e7 with the camera relative to it: the same image; and
//                    what the origin is for: without it the image falls apart
//        frames      frames in flight with their own cameras and changes, against each drawn alone
//        errors      what the API refuses
//        textures    (G5b) nearest texels, levels and wrap modes exactly, sRGB and the levels against a box
//                    filter of its own (read back too), trilinear within a tolerance, the five size classes,
//                    40 textures in one list, arrays growing, resampled sizes, MASK (tex.rs)
//        mirror      (G5b) mirrored instances against the ray caster, their lists, turned at run time, seen
//                    from inside, their visibility (tex.rs)
//        gltf        (G5b) lib/gltf against files of its own: three forms, contents, broken files, the scene
//                    drawn against the ray caster (gltftest.rs, gltfgen.rs)
//        pbr         (G5c) glTF's BRDF against the ray caster: materials, the metallic-roughness texture, normal maps
//                    (turned, mirrored, mirrored uv, which way they lean), emission, occlusion, exposure, both tone
//                    mappers, the light itself in Rgba16Float, a white furnace; the BRDF's albedo on the CPU (pbr.rs)
//        shadows     (G5c) the sun's cascaded shadow maps against exact shadow rays, at the origin and at 1e7,
//                    MASK with and without the shadow pass's fragment shader, the cascades' snapping on the CPU
//                    and in the map read back (shadowtest.rs)
//        lights      (G5c) point and spot lights against the ray caster (falloff, range, cone; 64 at once, HDR,
//                    changes, 1e7, refusals) and KHR_lights_punctual in lib/gltf: read, placed, drawn, broken (lighttest.rs)
//        env         (G5c) the environment's light: the sky's harmonics and prefiltered levels on the CPU, balls in the
//                    sky against the ray caster, a white furnace, the caller's faces, switched off (envtest.rs)
//        occlusion   (G5d) the camera's occlusion test: with it = without it over a flight with a jump, instances coming
//                    and going, a new origin and size, at 0 and at 1e7, against the ray caster and what the rays see; the
//                    pyramid against the depth buffer's minima; the renderer's own depth buffer (occl.rs)
//        lods        (G5d) detail levels: the pick per instance against the CPU, the image against the ray caster with the same
//                    pick, the shadow cascades take the camera's pick, Shadows::min_size, what set_lods refuses (lodtest.rs)
//        alpha       lists per alpha class: instances switching between opaque and MASK (also a material's own class),
//                    mirrored MASK instances, a change after prepare, against scenes built anew and the ray caster; detail
//                    levels with MASK (pick per mesh, side and class); a MASK plate switched in the shadows; the occlusion
//                    test behind a MASK wall (alphatest.rs)
//        srgb        (G5e2) the fragment shaders encode sRGB for 8-bit targets without sRGB: the gallery against its float
//                    images encoded on the CPU, Bgra8Unorm, an sRGB target, the linear way; five shapes against the ray
//                    caster in sRGB codes (srgbtest.rs)
//        sides       (G7f) double-sided materials against the ray caster: plates from behind (MASK, mirrored, a normal map),
//                    open boxes seen into, single-sided ones culled; their lists, a switch, the occlusion test; back faces
//                    lit by the sun with its shadows against exact shadow rays (g7ftest.rs)
//        blend       (G7f) blended instances against the ray caster laying them back to front per instance; the sorted
//                    list read back (with and without the occlusion test, 600 and 3000 instances), the depth buffer as
//                    without them, no shadows, a switch to opaque and back, detail levels (g7ftest.rs)
//        remove      (G7f) meshes, materials and textures removed: ids, places and ranges again, what is refused, a
//                    removal between prepare and record, spent generations; the churn against a fresh renderer; 400 random
//                    steps against a model and its images (g7ftest.rs)
//        ortho       (G7f part 2) an orthographic camera: the arena against parallel rays (and the linear depth), lists against
//                    the exact test of the box and spheres at its faces, the occlusion test, detail levels by size, the sun's
//                    shadows, blended plates by depth (g7f2test.rs)
//        toon        (G7f part 2) the cartoon look against the ray caster: bands, softness, rims, shadows, lights, the
//                    environment's mean, MASK, double-sided, blended; refusals
//        outline     (G7f part 2) outlines against the formula on the CPU over the GPU's depth, and against the rays' exact depth
//        fxaa        (G7f part 2) FXAA against FXAA 3.11 on the CPU over the GPU's image (linear, sRGB, the shader's sRGB)
//        viewmodel   (G7f part 2) a weapon close to a wall against two ray casters, in the sun and in shadow, turned under a sun
//                    overhead; its lists apart, the world's depth halved, refusals
//        particles   (G7f part 2) records, the sorted list against the CPU's motion, the image against the particles laid on
//                    the CPU, the ring's end, a lost frame, a new origin, streaks, refusals
//        quality     (G7h) render3d::Quality and GpuClass: the measured GPUs by the names their backends give, every class on
//                    both levels (never more than Shadows::for_level), every adapter of this machine and its devices
//                    (qualitytest.rs; the browser: the same table and its own adapter, web.rs)
//        landscape   (GAME2 wave 1c) lib/geom's Heightfield against references of its own, the test landscape and its checksum
//                    (no GPU; terraintest.rs)
//        terrain     (GAME2 wave 1c) render3d's terrain against a reference clipmap on the CPU: colours (the layers' weights) and
//                    depth from three views and over rough ground, no cracks, the heights held and drawn, a flight's popping,
//                    10 km and 1e7 away, the sun's shadows, strips and invalidated regions, Voll = Basis, refusals (terraintest.rs)
//        skin        (GAME2 wave 2a) skinning on the GPU against linear blend skinning in f64 and the ray caster: five poses of a
//                    limb of four joints, the pass's vertices read back, shadows against exact rays, the joints' bounds over a
//                    swing (and a sphere too small cutting the limb), 300 posed meshes, 1e7, the occlusion test, frames in
//                    flight, refusals; JOINTS_n and WEIGHTS_n of glTF files made here, broken ones, drawn (skintest.rs,
//                    skingltf.rs, skinlimb.rs)
//        ao          (GAME2 wave 2b) GTAO against ambient occlusion ray-traced on the CPU: a corner, a box on a plane, a row of
//                    columns, the means of 16 x 16 cells, full and half resolution (looktest.rs)
//        soft        (GAME2 wave 2b) the soft shadow's penumbra against a Monte-Carlo sun disc: profiles and 10-90 widths at two heights
//        cascades    (GAME2 wave 2b) a shadow edge over the cascades' borders: no jump with the blend band, one without it
//        bloom       (GAME2 wave 2b) the light's sum kept, nothing changed below the threshold, the light spread
//        grading     (GAME2 wave 2b) a table of the identity changes nothing; a known table against the CPU's lookup
//        exposure    (GAME2 wave 2b) the histogram's mean and goal against the CPU, the first frame, the approach frame by frame
//        detail      (GAME2 wave 2b) detail albedo by distance against its fade
//        sky         (GAME2 wave 2b) the sky light on a white ball against its hemispheres
//        look        (GAME2 wave 2b) features off again = the old picture; refusals
//        cells       (GAME2 wave 3a) a world of cells streamed around a flying camera (lib/game's Streamer, game_render3d's
//                    CellScene) against the same boxes in one scene, the origin rebased and set far away, the terrain at three
//                    origins: the same pixels; hiding every cell leaves nothing on the renderer (celltest.rs)
//        compressed  (GAME2 wave 3a) KTX2 written, read, cut, flipped and forged; BC7 on the GPU against BC7 decoded on the
//                    CPU (the same pixels), RGBA8 levels against add_texture, texture_bytes, refusals (celltest.rs)
//        fade        (GAME2 wave 4b) the detail levels' cross-fade: two plates (finer, coarser) at the same place against the
//                    8 x 8 pattern on the CPU pixel for pixel, above, in and below the band, the visible lists' entries, both
//                    phases of the occlusion test and the plain culling, mirrored, MASK, the cascades unfaded, a flight's share
//                    (fadetest.rs)
//        casters     (GAME2 wave 4b) the cascades leave out casters whose shadow cannot reach the view: a town of boxes from five
//                    cameras (one orthographic) under four suns, plain and soft shadows, near the origin and at 1e6: every
//                    picture byte for byte the one without, fewer casters drawn (castertest.rs)
//        impostor    (GAME2 wave 4b) impostors against the object drawn as meshes: along frames (coverage, colour), between them
//                    (coverage, light), turned and scaled, the sun's shadow, the cross-fade into the impostor, the look path,
//                    the bake's bytes and conventions, refusals (imptest.rs)
//        leaves      (GAME2, the region's trees) cards of leaves that thin out with the distance against cards made as large, a deep
//                    impostor against its object from near by, a mesh's own band of the cross-fade (leaftest.rs)
//        rooms       (GAME2, the region's houses) a family of materials in one mesh against meshes of their own, a window's frame and the
//                    room behind its pane with and without a lamp, the years on a wall, refusals (roomtest.rs)
//        celllods    (GAME2 wave 4b) a streamed world's levels of detail (CellLods, CellScene::set_lods) against set_lods
//                    directly, their file's refusals; texture uploads by a byte budget, the arrays' room made first
//                    (celllodtest.rs)
//        cellmeshes  (GAME2 before wave 5) a streamed world's meshes within a byte budget per update
//        cellswap    (GAME2 before wave 5, S33) a streamed world baked anew while it is drawn: cells swapped, numbers turned
//                    (CellScene::set_mesh_bytes_per_update): no update over it but for a mesh larger alone, cells in the scene
//                    only whole, the same picture as without, partly uploaded cells hidden leave nothing; the mesh pools'
//                    room made first (CellScene::reserve_meshes, Renderer::reserve_meshes) (cellmeshtest.rs)
//        cellfree    (GAME2 before wave 5, S31) a streamed world's CPU copies freed once on the GPU (CellScene::
//                    set_free_uploaded, release_meshes): the same picture as kept, the cells without meshes, a new scene of
//                    the live cells reads their files again and draws the same (cellfreetest.rs)
//        horizon     (GAME2 foundation round, S35) a world near and far: game_render3d's Horizon, the near cells' stand-ins one frame's
//                    exchange, Renderer::set_mesh_views (horizontest.rs)
//        lodbias     (GAME2 before wave 5, S31) Scene::set_lod_bias: the levels by the projected size times a bias, against
//                    the CPU's pick placed directly (lodbiastest.rs)
//        temporal    (GAME2 wave 5) the anti-aliasing over time: a still picture against the mean of 64 shifted ones, the flicker of
//                    a walk against FXAA's, a moving box and a bending limb without ghosts, its histories (temporaltest.rs)
//        filter      (GAME2 wave 5) anisotropic textures and the normals' spread against the mean of many shifted pictures
//        lists       (GAME2 before wave 5, S32) a scene's lists kept from one prepare to the next: cells, levels, the
//                    cross-fade's band, materials, sides and meshes change in a random sequence, every state against a
//                    scene built anew: picture, lists, entries; the levels of 600 meshes made anew, then lists without
//                    levels taking instances again (liststest.rs)
//        smoke       (engine wave 1) smoke, dust and fire: the puffs' motion against the equation stepped on the CPU, one puff's light and
//                    its fade at a surface pixel by pixel, the order, what must leave a picture as it was, the limit of what large ones
//                    cover, the anti-aliasing over time, every ready-made effect, refusals (pufftest.rs)
//        air         (engine wave 1) the air over a scene: the sky, the light of the air before things, fog and clouds against an integration
//                    in f64, all orders of scattering against light paths at random, any height of sun and eye, far out, off again =
//                    the old picture (airtest.rs)
//        water       (GAME2, the river) water: what a bed's light loses by its depth, the mirror by Fresnel's law, the rings of a push, the eye
//                    under water, off again = the old picture (watertest.rs)
//        region      (GAME2, the region) waters in sheets one within the other, a terrain left out where other meshes stand in for it
//                    (landtest.rs)
//        compact     (GAME2 L3) vertices in 16 bytes: their errors, a scene of every kind of list against 32 bytes with the same values,
//                    no holes at seams between meshes, thin stickers over a wall, the pools (compacttest.rs)
//        blank       (game 2, the region) a part of a mesh goes while frames are on their way (blanktest.rs)
//        all         all of the above
//        window      a real window (one, briefly; not in `all`): the presented image = the offscreen image, and (G5e2)
//                    the float image encoded on the CPU: the shader encodes sRGB for the swapchain's 8-bit format
//   render3dtest --test A,B,... [--except C,D,...] [--validate]   several tests in the list's order, `all` without some
//                    (tests/validate*.uis: the validation in four parts that the suite runs side by side)
//   render3dtest --bench N [--res 1080p|4k|WxH] [--frames F] [--warmup W] [--inflight K] [--basis]
//                [--moved K] [--meshes M] [--textures T [--tex-size S]] [--mask P] [--compact] [--verify]    the scene of gputest
//                --bench over the engine (bench.rs); T textures of S texels on the cubes' materials, P % of them MASK
//   render3dtest --bench-upload              texture upload and mip levels per size class (bench.rs)
//   render3dtest --bench-blend               the blended draw with and without one large blended mesh (bench.rs)
//   render3dtest --bench-lists               (GAME2 before wave 5, S32) the CPU's time of Scene::prepare with a town's lists
//   render3dtest --bench-gltf [--nodes N | --vertices V]   a generated glTF: load time, memory (bench.rs)
//   render3dtest --gen-shaders FILE [--wgsl DIR]   lib/render3d/shaders_spv.rs from lib/render3d/*.wgsl; with --wgsl from the files of DIR
//                                            (lib/render3d) as they are now, not as they were when this program was built
//   render3dtest --gen-dfg FILE              lib/render3d/dfg_table.rs: the split-sum's table (render3d::dfg_table)
//   render3dtest --dump DIR [--format rgba8|bgra8|rgba8srgb|rgba16f|rgba32f [--linear]]   the gallery's images per level,
//                                            for tests/engine_web.mjs (linear Rgba8Unorm; --format: renderers and targets
//                                            of that format, as RendererDesc::new has them; --linear: encode_srgb false)
//   render3dtest --toon-sheet DIR [--res WxH]   (G7f part 2) the arena in the four cartoon looks (and PBR) as PNGs and a sheet
//   render3dtest --landscape                 (GAME2 wave 1c) the test landscapes' checksums, no GPU (also the browser's build in
//                                            Node: tests/landscape_node.mjs)
//   render3dtest --terrain-shots DIR [--res WxH] [--outline C]   (GAME2 wave 1c) the test landscape (3 x 3 km) from four places
//                                            as PNGs (outlines of crease C: files NAME_outline.png)
//   render3dtest --bench-terrain [--res 1080p] [--frames F] [--basis] [--block M] [--scene N]   (GAME2 wave 1c) GPU time of the
//                                            terrain alone and with a scene of N boxes like game 1's (terraintest.rs)
//   render3dtest --look-shots DIR [--res WxH] [--views 0,1]   (GAME2 wave 2b) the test street in the morning and the evening, without the
//                                            picture's parts, with each alone, with all: DIR/{morning,evening}_{view}_{name}.png
//   render3dtest --smoke-shots DIR [--nur NAME,..] [--eye X,Y,Z] [--plain] [--single]   (engine wave 1) every ready-made effect over time, a
//                                            sheet of twelve moments each; --smoke-sheets DIR: the puffs' own pictures (smoketest.rs)
//   render3dtest --bench-look [--res 1080p] [--frames F] [--warmup W] [--basis]   (GAME2 wave 2b) the GPU time per frame of the test
//                                            street with each part of the picture (lookscene.rs)
//   render3dtest --shadow-shots DIR [--res WxH]   (G5e3) the shadow gallery on Basis, 4 x 2048 and the Basis default
//                                            2 x 1024 (Shadows::for_level), as DIR/basis_4x2048.rgba and basis_2x1024.rgba
//   In the browser: the same gallery, step by step as the browser answers (web.rs; tests/engine_web.mjs).
//
// Without Vulkan or a usable GPU every test prints SKIP and passes.  Exit code 1 when a check failed.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

// (the browser's test uses the part of them that it needs)
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod common;
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod cpu;
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod gltfgen;

#[cfg(not(target_arch = "wasm32"))]
mod airtest;
#[cfg(not(target_arch = "wasm32"))]
mod alphatest;
#[cfg(not(target_arch = "wasm32"))]
mod bench;
// (GAME2 wave 3a) a streamed world against one big scene, the origin, BC7 and KTX2 (celltest.rs)
#[cfg(not(target_arch = "wasm32"))]
mod celltest;
// (GAME2 wave 4b) the detail levels' cross-fade, the shadow casters' test against the swept view
#[cfg(not(target_arch = "wasm32"))]
mod castertest;
#[cfg(not(target_arch = "wasm32"))]
mod fadetest;
// (GAME2 wave 4b) impostors
#[cfg(not(target_arch = "wasm32"))]
mod horizontest;
#[cfg(not(target_arch = "wasm32"))]
mod imptest;
#[cfg(not(target_arch = "wasm32"))]
mod leaftest;
#[cfg(not(target_arch = "wasm32"))]
mod roomtest;
// (GAME2 wave 4b) a streamed world's levels of detail and texture uploads
#[cfg(not(target_arch = "wasm32"))]
mod celllodtest;
// (GAME2 before wave 5) a streamed world's meshes within a byte budget per update
#[cfg(not(target_arch = "wasm32"))]
mod cellmeshtest;
#[cfg(not(target_arch = "wasm32"))]
mod cellswaptest;
// (GAME2 before wave 5, S31) a streamed world's CPU copies freed once on the GPU
#[cfg(not(target_arch = "wasm32"))]
mod cellfreetest;
// (GAME2 before wave 5, S31) the detail levels' bias
#[cfg(not(target_arch = "wasm32"))]
mod lodbiastest;
// (GAME2 before wave 5, S32) a scene's lists kept from one prepare to the next
#[cfg(not(target_arch = "wasm32"))]
mod liststest;
#[cfg(not(target_arch = "wasm32"))]
mod g7ftest;
#[cfg(not(target_arch = "wasm32"))]
mod g7f2test;
#[cfg(not(target_arch = "wasm32"))]
mod gltftest;
#[cfg(not(target_arch = "wasm32"))]
mod pbr;
mod qualitytest;
#[cfg(not(target_arch = "wasm32"))]
mod envtest;
#[cfg(not(target_arch = "wasm32"))]
mod lighttest;
#[cfg(not(target_arch = "wasm32"))]
mod occl;
#[cfg(not(target_arch = "wasm32"))]
mod lodtest;
// (GAME2 wave 2b) the picture of style 1; its gallery image is the browser's too
#[cfg(not(target_arch = "wasm32"))]
mod looktest;
#[cfg(not(target_arch = "wasm32"))]
mod planttest;
#[cfg(not(target_arch = "wasm32"))]
mod farshadowtest;
#[cfg(not(target_arch = "wasm32"))]
mod temporaltest;
#[cfg(not(target_arch = "wasm32"))]
mod landtest;
#[cfg(not(target_arch = "wasm32"))]
mod watertest;
#[cfg(not(target_arch = "wasm32"))]
mod smoketest;
#[cfg(not(target_arch = "wasm32"))]
mod pufftest;
mod lookgallery;
#[cfg(not(target_arch = "wasm32"))]
mod lookscene;
#[cfg(not(target_arch = "wasm32"))]
mod shadowtest;
#[cfg(not(target_arch = "wasm32"))]
mod srgbtest;
#[cfg(not(target_arch = "wasm32"))]
mod tests;
#[cfg(not(target_arch = "wasm32"))]
mod tex;
// (GAME2 wave 1c) the browser draws the gallery's terrain and Node runs the landscape's checksum
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod terraintest;
// (GAME2 wave 2a) skinning: the limb and the gallery's image (also in the browser), the tests, the glTF files
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod skinlimb;
#[cfg(not(target_arch = "wasm32"))]
mod skintest;
#[cfg(not(target_arch = "wasm32"))]
mod skingltf;
// (GAME2 L3) vertices in 16 bytes: the gallery's image (also in the browser), the tests
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod compactscene;
#[cfg(not(target_arch = "wasm32"))]
mod compacttest;
// (game 2, the region) a part of a mesh goes
#[cfg(not(target_arch = "wasm32"))]
mod blanktest;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
rt::main!(tests::run());
#[cfg(target_arch = "wasm32")]
rt::main!(web::start());
