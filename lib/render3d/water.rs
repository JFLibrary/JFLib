// water -- (GAME2, the river) still and running water of a scene with air (docs/RENDER3D.md "Wasser", water.wgsl).
//
//   let mut w = Water::new([x, z], 2.0, [w, h]);           a map of cells: where there is water, how it runs, where it foams
//   w.cells[i] = WaterCell { flow: [0.0, 0.6], ..WaterCell::at(level) };
//   w.look_around(&|x, z| tops_of_trees(x, z), 160.0);     how high woods and banks stand around, for what the picture does not show
//   scene.set_water(Some(&w))?;
//   each frame: scene.set_ripples(&[Ripple::new(at, 1.2, 0.8)])?;   what stirs it: hulls, wheels, shells, a rotor's wind
//   scene.set_water_dry(Some(&DryBox { .. }))?;            the inside of a hull that floats, for an eye in it: no surface there
//
// (GAME2, the region) A land with many waters has them as sheets, one within the other: a fine map about the eye (with the ripples), a coarser and a
// larger one round it, and so on.  A sheet is made away from the frame and goes up in pieces:
//
//   let sheet = WaterSheet::new(&w, &kinds, &shares)?;      on any thread: the maps' bytes, the surface's pieces, their corners as high as the water runs
//   scene.set_water_sheet(0, Some(Arc::new(sheet)), false)?;   the old one stays until the new one is up; the ripples go on
//
// The surface is drawn over the finished picture of everything solid, before what is seen through (blended instances, smoke): a pass of its
// own that reads the depth buffer and a copy of the picture.  Only where there is water in the view does it cost anything.  The bed is the
// scene's own ground: how deep it lies the depth buffer says.  Nothing here says where a thing floats: that is the caller's.
//
// The ripples are a field of cells around the eye that goes with it, stepped sixty times a second (four steps a frame at most).

use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::OnceCell;

use gpu::{AddressMode, BindEntry, BindGroup, BindGroupDesc, BindGroupLayout, Binding, BindingKind, Blend, Buffer, BufferDesc, BufferUsage, ColorAttachment, ColorTarget, CommandEncoder, Cull, DataLayout,
          Device, Filter, Format, GpuError, Layout, Load, MemoryKind, PipelineLayout, PipelineLayoutDesc, RenderPassDesc, RenderPipeline, RenderPipelineDesc, Resource, Result, Sampler, SamplerDesc,
          ShaderModule, ShaderStage, Stages, Texture, TextureDesc, TextureRegion, TextureUsage, Topology};

use crate::math::{self, V3};
use crate::quality::GpuClass;
use crate::{Renderer, Scene};

/// (GAME2, the river) a cell of the map
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterCell {
    /// the surface's height (y); no water: NAN.  Cells beside each other of one water have the same
    pub level: f64,
    /// how it runs (x, z; m/s)
    pub flow: [f32; 2],
    /// how much it foams by itself: 0 not, 0.3 in flecks, 1 white
    pub foam: f32,
    /// how deep it is over the ground (m; 0: not said).  Waves lie calmer where it is shallow; with this a body just under the surface is no bank.
    /// ((GAME2, the region) less than 0: a cell at the shore.  Between the cells' middles 1 + deep goes straight over, and where it is less than a
    /// quarter there is no water: so a coarse sheet's shore runs where it should, not along its cells)
    pub deep: f32,
    /// the sine of how high what stands around rises over the surface, for eight directions from +x towards +z (Water::look_around)
    pub skyline: [f32; 8],
}

impl WaterCell {
    /// no water
    pub const DRY: WaterCell = WaterCell { level: f64::NAN, flow: [0.0; 2], foam: 0.0, deep: 0.0, skyline: [0.0; 8] };

    /// still water at this height
    pub const fn at(level: f64) -> WaterCell {
        WaterCell { level, ..WaterCell::DRY }
    }
}

/// (GAME2, the river) how water looks.  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct WaterLook {
    /// what a metre of it takes of red, green and blue light (1/m)
    pub absorb: [f32; 3],
    /// its own colour where it is deep (albedo)
    pub body: [f32; 3],
    /// the colour of what stands around it where the picture does not show it (albedo)
    pub around: [f32; 3],
    /// how steep the current's waves are (1: a calm river's), the wind's
    pub waves: f32,
    pub wind: f32,
    /// how much of the cells' foam there is
    pub foam: f32,
    /// the wind's way (x, z; m/s): where its waves go
    pub drift: [f32; 2],
}

impl WaterLook {
    /// a river of the lowland: greenish brown, one sees a good half metre into it
    pub const fn new() -> WaterLook {
        WaterLook { absorb: [1.05, 0.66, 0.98], body: [0.040, 0.050, 0.026], around: [0.050, 0.070, 0.030], waves: 1.0, wind: 1.0, foam: 1.0, drift: [0.5, 0.2] }
    }
}

impl Default for WaterLook {
    fn default() -> WaterLook {
        WaterLook::new()
    }
}

/// (GAME2, the river) what of it a GPU draws
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WaterDetail {
    /// the steps of the mirrored ray through the picture, at most 48 (0: only the sky and the skyline are mirrored)
    pub steps: u32,
    /// the ripples' cells a side: 0 (none) or a power of two from 64 to 1024
    pub ripples: u32,
}

impl WaterDetail {
    pub const fn new(steps: u32, ripples: u32) -> WaterDetail {
        WaterDetail { steps, ripples }
    }

    /// High 24 steps and 512 cells, Medium 16 and 512, Low 10 and 256, Software none
    pub const fn for_class(c: GpuClass) -> WaterDetail {
        match c {
            GpuClass::High => WaterDetail::new(24, 512),
            GpuClass::Medium => WaterDetail::new(16, 512),
            GpuClass::Low => WaterDetail::new(10, 256),
            GpuClass::Software => WaterDetail::new(0, 0),
        }
    }
}

/// (GAME2, the river) the water of a scene: a map of cells
#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    /// the first cell's corner (x, z), a cell's edge (m), how many (x, z)
    pub corner: [f64; 2],
    pub cell: f64,
    pub size: [u32; 2],
    /// row by row (x runs first)
    pub cells: Vec<WaterCell>,
    pub look: WaterLook,
    pub detail: WaterDetail,
}

/// (GAME2, what swims) a box without water in it: the inside of a hull that floats lower than its cabin's window sill, which the surface
/// would cut through.  The hull's own walls hide the box's sides: a little smaller than the hull it shows from outside nowhere
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DryBox {
    /// its middle (the world)
    pub center: [f64; 3],
    /// its axes, each of length 1, square to each other
    pub axes: [[f64; 3]; 3],
    /// half as long along each (m)
    pub half: [f64; 3],
}

impl DryBox {
    fn fine(&self) -> bool {
        self.center.iter().all(|v| v.is_finite()) && self.half.iter().all(|v| *v > 0.0 && *v <= 1000.0) && self.axes.iter().all(|a| (math::len(*a) - 1.0).abs() < 1e-3)
    }

    /// the rows that take a place relative to `origin` into it: -1 ..= 1 along each axis inside
    fn rows(&self, origin: V3) -> [[f64; 4]; 3] {
        let c = [self.center[0] - origin[0], self.center[1] - origin[1], self.center[2] - origin[2]];
        core::array::from_fn(|i| {
            let a = self.axes[i].map(|v| v / self.half[i]);
            [a[0], a[1], a[2], -(a[0] * c[0] + a[1] * c[1] + a[2] * c[2])]
        })
    }

    fn holds(&self, p: V3) -> bool {
        self.rows([0.0; 3]).iter().all(|r| (r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]).abs() < 1.0)
    }
}

/// a surface's tile: so many cells a side
const TILE: u32 = 8;
/// the most cells of a map a side
const CELLS_MAX: u32 = 4096;

impl Water {
    /// a dry map
    pub fn new(corner: [f64; 2], cell: f64, size: [u32; 2]) -> Water {
        let n = (size[0].min(CELLS_MAX) * size[1].min(CELLS_MAX)) as usize;
        Water { corner, cell, size, cells: vec![WaterCell::DRY; n], look: WaterLook::new(), detail: WaterDetail::for_class(GpuClass::High) }
    }

    /// the middle of a cell
    pub fn middle(&self, i: usize) -> [f64; 2] {
        let w = self.size[0].max(1) as usize;
        [self.corner[0] + ((i % w) as f64 + 0.5) * self.cell, self.corner[1] + ((i / w) as f64 + 0.5) * self.cell]
    }

    /// how high what stands around rises, from its height at a place (woods, houses, banks), out to `reach` metres: for every wet cell
    pub fn look_around(&mut self, height: &dyn Fn(f64, f64) -> f64, reach: f64) {
        for i in 0..self.cells.len() {
            let c = self.cells[i];
            if c.level.is_nan() {
                continue;
            }
            let m = self.middle(i);
            for k in 0..8 {
                let (s, co) = math::sincos(k as f64 * core::f64::consts::FRAC_PI_4);
                let (mut r, mut most) = (2.0, 0.0f64);
                while r < reach {
                    let h = height(m[0] + co * r, m[1] + s * r) - c.level;
                    if h > 0.0 {
                        most = most.max(h / math::sqrt(h * h + r * r));
                    }
                    r = r * 1.22 + 0.6;
                }
                self.cells[i].skyline[k] = most as f32;
            }
        }
    }

    fn check(&self) -> Result<()> {
        let bad = |s| Err(GpuError::Invalid(s));
        let [w, h] = self.size;
        if w == 0 || h == 0 || w > CELLS_MAX || h > CELLS_MAX || self.cells.len() != (w * h) as usize {
            return bad("Scene::set_water: Water::size is 1 ..= 4096 a side and as many cells");
        }
        if !(self.cell > 0.0 && self.cell.is_finite() && self.corner.iter().all(|v| v.is_finite())) {
            return bad("Scene::set_water: Water::corner or cell is out of range");
        }
        let l = &self.look;
        let fine = |v: &[f32], most: f32| v.iter().all(|x| (0.0..=most).contains(x));
        if !(fine(&l.absorb, 100.0) && fine(&l.body, 1.0) && fine(&l.around, 1.0) && fine(&[l.waves, l.wind, l.foam], 10.0) && l.drift.iter().all(|x| x.abs() <= 100.0)) {
            return bad("Scene::set_water: WaterLook has a value out of range");
        }
        let d = &self.detail;
        if d.steps > 48 || !(d.ripples == 0 || d.ripples.is_power_of_two() && (64..=1024).contains(&d.ripples)) {
            return bad("Scene::set_water: WaterDetail: at most 48 steps, 0 or 64 ..= 1024 cells (a power of two)");
        }
        if self.cells.iter().any(|c| c.level.is_infinite() || !fine(&[c.foam], 10.0) || !(-4.0..=20_000.0).contains(&c.deep) || !c.flow.iter().all(|x| x.abs() <= 20.0)) {
            return bad("Scene::set_water: a WaterCell has a value out of range");
        }
        Ok(())
    }
}

/// (GAME2, the region) a kind of water: up to WATER_KINDS of them lie in one sheet, each cell a mixture
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct WaterKind {
    /// as WaterLook has them
    pub absorb: [f32; 3],
    pub body: [f32; 3],
    /// times WaterLook::waves, times WaterLook::wind
    pub waves: f32,
    pub wind: f32,
    /// long waves as well (a sea, a broad lake in the wind): 0 none, 1 a fresh breeze
    pub swell: f32,
    /// how much of the sun its waves throw into the eye: 1 as much as there is (several times as bright as snow: from high up a whole lake is white),
    /// less for a picture that shall not be blinded
    pub glitter: f32,
}

impl WaterKind {
    /// as the look says
    pub const fn of(l: &WaterLook) -> WaterKind {
        WaterKind { absorb: l.absorb, body: l.body, waves: 1.0, wind: 1.0, swell: 0.0, glitter: 1.0 }
    }

    pub const fn new(absorb: [f32; 3], body: [f32; 3]) -> WaterKind {
        WaterKind { absorb, body, waves: 1.0, wind: 1.0, swell: 0.0, glitter: 1.0 }
    }

    /// how it moves
    pub const fn moving(self, waves: f32, wind: f32, swell: f32) -> WaterKind {
        WaterKind { waves, wind, swell, ..self }
    }

    /// how much it glitters
    pub const fn glittering(self, glitter: f32) -> WaterKind {
        WaterKind { glitter, ..self }
    }
}

/// the kinds of water a sheet has, the most sheets a scene has
pub const WATER_KINDS: usize = 4;
pub const WATER_SHEETS: usize = 4;

/// (GAME2, the region) a map of water made ready for the GPU away from the frame (new works on any thread, one thing at a time)
#[derive(Clone, Debug)]
pub struct WaterSheet {
    corner: [f64; 2],
    cell: f64,
    size: [u32; 2],
    look: WaterLook,
    detail: WaterDetail,
    kinds: [WaterKind; WATER_KINDS],
    /// per cell the surface's height (NAN: dry)
    levels: Vec<f32>,
    /// the textures: flow_map, skyline_a, skyline_b, kind_map
    bytes: [Vec<u8>; 4],
    quads: Vec<Quad>,
    /// (fading, m)
    fade: f64,
}

/// a piece of a surface: its corner in the map (x, z), its edge; its corners' heights (0 0, 1 0, 0 1, 1 1)
type Quad = [f32; 8];

fn quad(x: f64, z: f64, e: f64, y: [f32; 4]) -> Quad {
    [x as f32, z as f32, e as f32, 0.0, y[0], y[1], y[2], y[3]]
}

/// the largest piece (cells a side)
const PIECE: usize = 32;

impl WaterSheet {
    /// `share`: per cell how much of each kind it is (all 0: as the look says); empty: everywhere the look.  Invalid as Scene::set_water has it
    pub fn new(w: &Water, kinds: &[WaterKind; WATER_KINDS], share: &[[u8; 4]]) -> Result<WaterSheet> {
        w.check()?;
        if !(share.is_empty() || share.len() == w.cells.len()) {
            return Err(GpuError::Invalid("WaterSheet::new: as many shares as cells, or none"));
        }
        let fine = |v: &[f32], most: f32| v.iter().all(|x| (0.0..=most).contains(x));
        if !kinds.iter().all(|k| fine(&k.absorb, 100.0) && fine(&k.body, 1.0) && fine(&[k.waves, k.wind, k.swell], 10.0) && fine(&[k.glitter], 1.0)) {
            return Err(GpuError::Invalid("WaterSheet::new: a WaterKind has a value out of range"));
        }
        let [n, h] = w.size.map(|v| v as usize);
        // (a dry cell beside a wet one is as that one: the ground says where the water ends, and its values run on)
        let of = spread(&w.cells, n, h);
        let half = |v: f32| crate::to_half(v).to_le_bytes();
        let cells = of.iter().map(|&k| if k == u32::MAX { WaterCell::DRY } else { w.cells[k as usize] });
        let mut bytes: [Vec<u8>; 4] = [Vec::with_capacity(8 * n * h), Vec::with_capacity(4 * n * h), Vec::with_capacity(4 * n * h), Vec::with_capacity(4 * n * h)];
        let mut levels = Vec::with_capacity(n * h);
        for (c, &k) in cells.zip(&of) {
            if k == u32::MAX {
                bytes[0].extend([0u8; 8]);
                for b in &mut bytes[1..] {
                    b.extend([0u8; 4]);
                }
                levels.push(f32::NAN);
                continue;
            }
            bytes[0].extend([half(c.flow[0]), half(c.flow[1]), half(c.foam), half(1.0 + c.deep.min(3.0))].concat());
            for (b, from) in [(1, 0), (2, 4)] {
                bytes[b].extend((0..4).map(|q| (c.skyline[from + q].clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            }
            bytes[3].extend(share.get(k as usize).copied().unwrap_or([0; 4]));
            levels.push(c.level as f32);
        }
        let quads = pieces(&levels, n, h, w.cell);
        Ok(WaterSheet { corner: w.corner, cell: w.cell, size: w.size, look: w.look, detail: w.detail, kinds: *kinds, levels, bytes, quads, fade: 0.0 })
    }

    /// over its outermost metres it goes over into what is drawn under it: the largest sheet's, where the ground has the water's colour itself from there on
    pub fn fading(mut self, metres: f64) -> WaterSheet {
        self.fade = metres.max(0.0);
        self
    }

    /// x0, z0, x1, z1
    pub fn area(&self) -> [f64; 4] {
        [self.corner[0], self.corner[1], self.corner[0] + self.size[0] as f64 * self.cell, self.corner[1] + self.size[1] as f64 * self.cell]
    }

    /// the surface's pieces; 0: it is dry everywhere
    pub fn pieces(&self) -> usize {
        self.quads.len()
    }
}

/// for each cell the one whose values it has: itself, for a dry one a wet one beside it (u32::MAX: none)
fn spread(c: &[WaterCell], w: usize, h: usize) -> Vec<u32> {
    (0..c.len()).map(|i| {
        if !c[i].level.is_nan() {
            return i as u32;
        }
        let (x, z) = ((i % w) as i32, (i / w) as i32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
            let (a, b) = (x + dx, z + dz);
            if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 {
                let o = (b * w as i32 + a) as usize;
                if !c[o].level.is_nan() {
                    return o as u32;
                }
            }
        }
        u32::MAX
    }).collect()
}

/// the surface over a map's cells: as few squares as follow it within a finger's breadth
fn pieces(level: &[f32], w: usize, h: usize, cell: f64) -> Vec<Quad> {
    // ---- the corners' heights: the mean of the cells about them that are of one water
    let (cw, ch) = (w + 1, h + 1);
    let mut corner = vec![f32::NAN; cw * ch];
    let mut torn = vec![false; w * h];
    for z in 0..ch {
        for x in 0..cw {
            let (mut sum, mut n, mut lo, mut hi) = (0.0f32, 0.0f32, f32::MAX, f32::MIN);
            let around = [(x.wrapping_sub(1), z.wrapping_sub(1)), (x, z.wrapping_sub(1)), (x.wrapping_sub(1), z), (x, z)];
            for (a, b) in around {
                if a < w && b < h {
                    let y = level[b * w + a];
                    if !y.is_nan() {
                        (sum, n, lo, hi) = (sum + y, n + 1.0, lo.min(y), hi.max(y));
                    }
                }
            }
            if n > 0.0 {
                corner[z * cw + x] = sum / n;
            }
            // (two waters, one above the other: each its own height up to where they meet)
            if hi - lo > 1.2 && n > 0.0 {
                for (a, b) in around {
                    if a < w && b < h {
                        torn[b * w + a] = true;
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    // (a square of cells: one piece, or its quarters)
    fn go(level: &[f32], corner: &[f32], torn: &[bool], (w, h): (usize, usize), (x, z, n): (usize, usize, usize), cell: f64, out: &mut Vec<Quad>) {
        let (x1, z1) = ((x + n).min(w), (z + n).min(h));
        let (mut lo, mut hi, mut split) = (f32::MAX, f32::MIN, false);
        for b in z..z1 {
            for a in x..x1 {
                let y = level[b * w + a];
                if !y.is_nan() {
                    (lo, hi) = (lo.min(y), hi.max(y));
                    split |= torn[b * w + a];
                }
            }
        }
        if lo > hi {
            return;
        }
        let e = n as f64 * cell;
        let at = |a: usize, b: usize| corner[b.min(h) * (w + 1) + a.min(w)];
        if n == 1 {
            let own = level[z * w + x];
            let y = if torn[z * w + x] { [own; 4] } else { [at(x, z), at(x + 1, z), at(x, z + 1), at(x + 1, z + 1)].map(|y| if y.is_nan() { own } else { y }) };
            out.push(quad(x as f64 * cell, z as f64 * cell, e, y));
            return;
        }
        if !split && hi - lo < 0.012 {
            out.push(quad(x as f64 * cell, z as f64 * cell, e, [0.5 * (lo + hi); 4]));
            return;
        }
        let q = [at(x, z), at(x + n, z), at(x, z + n), at(x + n, z + n)];
        if !split && x + n <= w && z + n <= h && q.iter().all(|y| !y.is_nan()) {
            let even = (z..=z + n).all(|b| (x..=x + n).all(|a| {
                let y = at(a, b);
                let (s, t) = ((a - x) as f32 / n as f32, (b - z) as f32 / n as f32);
                let (u, v) = (q[0] + (q[1] - q[0]) * s, q[2] + (q[3] - q[2]) * s);
                y.is_nan() || (u + (v - u) * t - y).abs() < 0.012
            }));
            if even {
                out.push(quad(x as f64 * cell, z as f64 * cell, e, q));
                return;
            }
        }
        let m = n / 2;
        for (a, b) in [(x, z), (x + m, z), (x, z + m), (x + m, z + m)] {
            if a < w && b < h {
                go(level, corner, torn, (w, h), (a, b, m), cell, out);
            }
        }
    }
    for z in (0..h).step_by(PIECE) {
        for x in (0..w).step_by(PIECE) {
            go(level, &corner, &torn, (w, h), (x, z, PIECE), cell, &mut out);
        }
    }
    out
}

/// (GAME2, the river) something that stirs the water in this frame
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ripple {
    /// where (x, z)
    pub at: [f64; 2],
    /// how far (m)
    pub radius: f32,
    /// how fast it pushes the surface down (m/s; below 0: up)
    pub push: f32,
    /// how much foam it makes a second
    pub foam: f32,
}

impl Ripple {
    pub const fn new(at: [f64; 2], radius: f32, push: f32) -> Ripple {
        Ripple { at, radius, push, foam: 0.0 }
    }

    pub const fn foaming(self, foam: f32) -> Ripple {
        Ripple { foam, ..self }
    }
}

/// the most ripples a frame takes (the nearest to the eye)
pub const RIPPLES_MAX: usize = 128;

// ---------------------------------------------------------------- the waves' texture

/// texels a side
const WAVES: usize = 256;

/// the levels of the waves' texture: a sea of sixty waves that fit the tile (slopes, 0.5 is none; the mean of their squares; the height)
fn wave_levels() -> Vec<Vec<u8>> {
    let table: Vec<f32> = (0..WAVES).map(|i| math::sincos(i as f64 * core::f64::consts::TAU / WAVES as f64).0 as f32).collect();
    let sin = |i: i32| table[i.rem_euclid(WAVES as i32) as usize];
    // (their directions all around, a little more along x: a current's ripples stand across it)
    let mut waves = Vec::new();
    for i in 0..64u32 {
        let h = |k: u32| crate::particles::hash(i * 7 + k + 0x5EA) as f64 / u32::MAX as f64;
        let long = 2.0 + 30.0 * h(0) * h(0);
        let (s, c) = math::sincos(h(1) * core::f64::consts::TAU);
        let k = [math::floor(long * c * 1.15 + 0.5) as i32, math::floor(long * s * 0.9 + 0.5) as i32];
        if k == [0, 0] {
            continue;
        }
        let l = math::sqrt((k[0] * k[0] + k[1] * k[1]) as f64);
        waves.push((k, (h(2) * WAVES as f64) as i32, (1.0 / (l * math::sqrt(l))) as f32));
    }
    let mut g = vec![[0.0f32; 3]; WAVES * WAVES];
    for (j, row) in g.chunks_exact_mut(WAVES).enumerate() {
        for (i, t) in row.iter_mut().enumerate() {
            for (k, p, a) in &waves {
                let x = k[0] * i as i32 + k[1] * j as i32 + p;
                t[0] += a * k[0] as f32 * sin(x + WAVES as i32 / 4);
                t[1] += a * k[1] as f32 * sin(x + WAVES as i32 / 4);
                t[2] += a * sin(x);
            }
        }
    }
    let n = g.len() as f64;
    let rms = |f: &dyn Fn(&[f32; 3]) -> f64| math::sqrt(g.iter().map(f).sum::<f64>() / n) as f32;
    let (slope, height) = (rms(&|t| 0.5 * (t[0] as f64 * t[0] as f64 + t[1] as f64 * t[1] as f64)), rms(&|t| t[2] as f64 * t[2] as f64));
    // (crests sharper than troughs; three times the mean slope is 1)
    let mut base: Vec<[f32; 4]> = g.iter().map(|t| {
        let h = t[2] / height;
        let k = (1.0 + 0.30 * h).max(0.1) / (3.0 * slope);
        let s = [(t[0] * k).clamp(-1.0, 1.0), (t[1] * k).clamp(-1.0, 1.0)];
        [s[0], s[1], (s[0] * s[0] + s[1] * s[1]).min(1.0), (0.5 + 0.17 * h).clamp(0.0, 1.0)]
    }).collect();
    let mut out = Vec::new();
    let mut n = WAVES;
    loop {
        let b = |v: f32| (v * 255.0 + 0.5) as u8;
        out.push(base.iter().flat_map(|t| [b(0.5 + 0.5 * t[0]), b(0.5 + 0.5 * t[1]), b(t[2]), b(t[3])]).collect());
        if n == 1 {
            return out;
        }
        n /= 2;
        base = (0..n * n).map(|i| {
            let (x, y) = (2 * (i % n), 2 * (i / n));
            let q = [base[y * 2 * n + x], base[y * 2 * n + x + 1], base[(y + 1) * 2 * n + x], base[(y + 1) * 2 * n + x + 1]];
            core::array::from_fn(|c| 0.25 * (q[0][c] + q[1][c] + q[2][c] + q[3][c]))
        }).collect();
    }
}

fn texture(dev: &Device, levels: &[Vec<u8>], w: u32, h: u32, format: Format) -> Result<Texture> {
    let t = dev.create_texture(&TextureDesc { mips: levels.len() as u32, ..TextureDesc::d2(w, h, format, TextureUsage::COPY_DST | TextureUsage::SAMPLED) })?;
    for (k, l) in levels.iter().enumerate() {
        dev.queue().write_texture(&TextureRegion::mip(&t, k as u32), l, DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
    }
    Ok(t)
}

// ---------------------------------------------------------------- the renderer's part

/// the passes of water.wgsl, made with the first scene that has water
pub(crate) struct Post {
    layout: BindGroupLayout,
    image_layout: BindGroupLayout,
    copy_layout: BindGroupLayout,
    copy: RenderPipeline,
    step: RenderPipeline,
    push: RenderPipeline,
    surface: RenderPipeline,
    moved: RenderPipeline,
    under: RenderPipeline,
    waves: Texture,
    rep: Sampler,
    clamp: Sampler,
}

const FIELD: Format = Format::Rgba16Float;

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<[ShaderModule; 8]> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    Ok([m(crate::VS_WATER_SPV)?, m(crate::FS_WATER_SPV)?, m(crate::FS_WATER_MOVED_SPV)?, m(crate::FS_WATER_COPY_SPV)?, m(crate::FS_UNDER_SPV)?, m(crate::VS_RIPPLE_PUSH_SPV)?, m(crate::FS_RIPPLE_PUSH_SPV)?,
        m(crate::FS_RIPPLE_STEP_SPV)?])
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<[ShaderModule; 8]> {
    let m = ShaderModule::from_wgsl(dev, crate::WATER_WGSL)?;
    Ok(core::array::from_fn(|_| m.clone()))
}

impl Post {
    pub(crate) fn new(r: &Renderer, air: &crate::air::Post, vs_full: &ShaderModule) -> Result<Post> {
        let dev = &r.dev;
        let m = modules(dev)?;
        let (vs, fs) = (Stages::VERTEX, Stages::FRAGMENT);
        let b = |binding, kind, stages| Binding { binding, kind, stages };
        let (tx, sm) = (BindingKind::Texture, BindingKind::Sampler);
        let layout = dev.create_bind_group_layout(&[b(0, BindingKind::UniformBuffer, vs | fs), b(1, BindingKind::StorageBufferRead, vs), b(2, BindingKind::StorageBufferRead, vs | fs), b(3, tx, fs),
                                                    b(4, sm, fs), b(5, tx, fs), b(6, tx, fs), b(7, tx, fs), b(8, sm, fs), b(9, tx, fs), b(10, tx, fs)])?;
        let image_layout = dev.create_bind_group_layout(&[b(0, tx, fs)])?;
        let copy_layout = dev.create_bind_group_layout(&[b(2, tx, fs)])?;
        let pl = |g: &[&BindGroupLayout], push_constants| dev.create_pipeline_layout(&PipelineLayoutDesc { groups: g, push_constants });
        let pipe = |layout: &PipelineLayout, vertex: ShaderStage, module: &ShaderModule, entry: &'static str, target: ColorTarget| dev.create_render_pipeline(&RenderPipelineDesc {
            layout,
            vertex,
            fragment: Some(ShaderStage::new(module, entry)),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[target],
            depth: None,
        });
        let plain = |format| ColorTarget { format, blend: None, write_mask: 0xF };
        let full = || ShaderStage::new(vs_full, crate::look::HDR_ENTRIES[0]);
        let three = [&air.depth_layout, &air.layout, &layout];
        let l3 = pl(&three, 0)?;
        let copy = pipe(&pl(&[&copy_layout], 0)?, full(), &m[3], "fs_water_copy", plain(FIELD))?;
        let step = pipe(&pl(&three, 16)?, full(), &m[7], "fs_ripple_step", plain(FIELD))?;
        let push = pipe(&l3, ShaderStage::new(&m[5], "vs_ripple_push"), &m[6], "fs_ripple_push", ColorTarget { format: FIELD, blend: Some(Blend::ADD), write_mask: 0xF })?;
        let surface = pipe(&pl(&[three[0], three[1], three[2], &image_layout], 0)?, ShaderStage::new(&m[0], "vs_water"), &m[1], "fs_water", plain(FIELD))?;
        let moved = pipe(&l3, ShaderStage::new(&m[0], "vs_water"), &m[2], "fs_water_moved", plain(crate::temporal::MOTION))?;
        let under = pipe(&l3, full(), &m[4], "fs_under", ColorTarget { format: FIELD, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF })?;
        let waves = texture(dev, &wave_levels(), WAVES as u32, WAVES as u32, Format::Rgba8Unorm)?;
        let anisotropy = if dev.features().anisotropy { (dev.limits().max_anisotropy as u16).clamp(1, 8) } else { 1 };
        let rep = dev.create_sampler(&SamplerDesc { address: [AddressMode::Repeat; 3], anisotropy, ..SamplerDesc::LINEAR })?;
        let clamp = dev.create_sampler(&SamplerDesc { mip: Filter::Nearest, address: [AddressMode::ClampToEdge; 3], ..SamplerDesc::LINEAR })?;
        Ok(Post { layout, image_layout, copy_layout, copy, step, push, surface, moved, under, waves, rep, clamp })
    }
}

/// what a depth attachment's node keeps for the water: the copy of the picture and its groups
pub(crate) struct Set {
    under: Texture,
    g_under: BindGroup,
    g_copy: BindGroup,
}

fn tex(binding: u32, t: &Texture) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Texture(t.view()) }
}

fn buf(binding: u32, buffer: &Buffer) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } }
}

impl Set {
    fn new(dev: &Device, p: &Post, comp: &Texture, (w, h): (u32, u32)) -> Result<Set> {
        let under = dev.create_texture(&TextureDesc::d2(w, h, FIELD, TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED))?;
        let g_under = dev.create_bind_group(&BindGroupDesc { layout: &p.image_layout, entries: &[tex(0, &under)] })?;
        let g_copy = dev.create_bind_group(&BindGroupDesc { layout: &p.copy_layout, entries: &[tex(2, comp)] })?;
        Ok(Set { under, g_under, g_copy })
    }
}

// ---------------------------------------------------------------- the scene's part

/// words of water.wgsl's Water
const WORDS: usize = 172;
const BLOCK_BYTES: u64 = 4 * WORDS as u64;
const PUSH_BYTES: u64 = 32;
const QUAD_BYTES: u64 = 32;
/// a cell of the ripples (m), the waves' speed in it (m/s), a step (s), the most of them a frame
const RIP_CELL: f64 = 0.2;
const RIP_C: f64 = 2.3;
const RIP_DT: f64 = 1.0 / 60.0;
const RIP_STEPS: u32 = 4;
/// seconds a phase of the current's pattern takes
const PHASE: f64 = 5.0;

/// the waves' tiles: a tile (m), how steep, turned by (radians)
const TILES: [(f64, f32, f64); 4] = [(9.7, 0.150, 0.25), (3.7, 0.170, 2.05), (5.3, 0.115, 0.9), (29.0, 0.060, 1.35)];

struct Ripples {
    n: u32,
    field: [Texture; 2],
    /// the water's group with either of them to read
    groups: [BindGroup; 2],
    /// which holds the last frame's, the field's corner then (whole cells); None: nothing yet
    at: Option<(usize, [i64; 2])>,
    /// this frame: the corner, how many steps
    now: [i64; 2],
    steps: u32,
    /// time not stepped yet
    rest: f64,
}

/// a scene's water
pub(crate) struct SceneWater {
    map: Water,
    /// it came as a sheet: its cells' heights, its kinds (nothing else of it is kept)
    sheet: Option<(Vec<f32>, [WaterKind; WATER_KINDS], f64)>,
    /// the surface's pieces
    all: Vec<Quad>,
    ubo: Buffer,
    tiles: Buffer,
    pushes: Buffer,
    maps: Option<[Texture; 4]>,
    ripples: Option<Ripples>,
    stage: Vec<Option<Buffer>>,
    /// this frame: how many tiles are in view, how many ripples push
    seen: u32,
    pushed: u32,
    /// the eye is under the surface
    below: bool,
    dry: Option<DryBox>,
    last: Option<f64>,
    now: f64,
    /// how far the wind has carried its waves (m)
    drift: [f64; 2],
}

/// what Scene::prepare hands over
pub(crate) struct Frame<'a> {
    pub ripples: &'a [Ripple],
    pub camera: &'a crate::Camera,
    pub origin: V3,
    pub time: f64,
    pub exposure: f32,
    pub sun: ([f32; 3], V3),
    pub sky: Option<crate::SkyLight>,
    /// the view's block before its shift, the shift, the last frame's matrix
    pub block: &'a [f32; 60],
    pub shift: [f64; 2],
    pub before: Option<[f32; 16]>,
    pub size: (u32, u32),
}

/// a sheet on its way up
pub(crate) struct Coming {
    k: usize,
    sheet: Arc<WaterSheet>,
    maps: Option<[Texture; 4]>,
    /// the first row that is not there yet
    row: u32,
    at_once: bool,
}

fn r_water_ready(r: &Renderer) -> Result<()> {
    if r.look.water.is_none() { Err(GpuError::Invalid("water: no pipelines")) } else { Ok(()) }
}

impl SceneWater {
    pub(crate) fn area(&self) -> [f64; 4] {
        let m = &self.map;
        [m.corner[0], m.corner[1], m.corner[0] + m.size[0] as f64 * m.cell, m.corner[1] + m.size[1] as f64 * m.cell]
    }

    fn new(dev: &Device, map: &Water, frames: usize) -> Result<SceneWater> {
        let [w, h] = map.size;
        let mut all = Vec::new();
        for z in 0..h.div_ceil(TILE) {
            for x in 0..w.div_ceil(TILE) {
                // (a tile is of one water: the first level found in it)
                let mut level = f64::NAN;
                for j in 0..TILE {
                    for i in 0..TILE {
                        let (a, b) = (x * TILE + i, z * TILE + j);
                        if level.is_nan() && a < w && b < h {
                            level = map.cells[(b * w + a) as usize].level;
                        }
                    }
                }
                if !level.is_nan() {
                    let e = TILE as f64 * map.cell;
                    all.push(quad(x as f64 * e, z as f64 * e, e, [level as f32; 4]));
                }
            }
        }
        SceneWater::with(dev, map.clone(), all, None, frames)
    }

    fn with(dev: &Device, map: Water, all: Vec<Quad>, sheet: Option<(Vec<f32>, [WaterKind; WATER_KINDS], f64)>, frames: usize) -> Result<SceneWater> {
        let device = |size: u64, usage| dev.create_buffer(&BufferDesc { size, usage, memory: MemoryKind::Device });
        Ok(SceneWater { ubo: device(BLOCK_BYTES, BufferUsage::UNIFORM)?, tiles: device(QUAD_BYTES * all.len().max(1) as u64, BufferUsage::STORAGE)?, pushes: device(PUSH_BYTES * RIPPLES_MAX as u64, BufferUsage::STORAGE)?,
                        map, sheet, all, maps: None, ripples: None, stage: (0..frames).map(|_| None).collect(), seen: 0, pushed: 0, below: false, dry: None, last: None, now: 0.0, drift: [0.0; 2] })
    }

    fn make_maps(&self, dev: &Device) -> Result<[Texture; 4]> {
        let [w, h] = self.map.size;
        let c = &self.map.cells;
        // (a dry cell beside a wet one counts as wet: the bank's own ground says where the water ends, and its values run on)
        let near = |i: usize| -> WaterCell {
            if !c[i].level.is_nan() {
                return c[i];
            }
            let (x, z) = ((i % w as usize) as i32, (i / w as usize) as i32);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                let (a, b) = (x + dx, z + dz);
                if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 {
                    let o = c[(b * w as i32 + a) as usize];
                    if !o.level.is_nan() {
                        return o;
                    }
                }
            }
            WaterCell::DRY
        };
        let all: Vec<WaterCell> = (0..c.len()).map(near).collect();
        let half = |v: f32| crate::to_half(v).to_le_bytes();
        let flow: Vec<u8> = all.iter().flat_map(|c| [half(c.flow[0]), half(c.flow[1]), half(c.foam), half(if c.level.is_nan() { 0.0 } else { 1.0 + c.deep.min(3.0) })].concat()).collect();
        let line = |from: usize| -> Vec<u8> { all.iter().flat_map(|c| core::array::from_fn::<u8, 4, _>(|k| (c.skyline[from + k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect() };
        Ok([texture(dev, &[flow], w, h, Format::Rgba16Float)?, texture(dev, &[line(0)], w, h, Format::Rgba8Unorm)?, texture(dev, &[line(4)], w, h, Format::Rgba8Unorm)?, texture(dev, &[vec![0; 4]], 1, 1, Format::Rgba8Unorm)?])
    }

    fn groups(&self, dev: &Device, p: &Post, maps: &[Texture; 4], field: &[Texture; 2]) -> Result<[BindGroup; 2]> {
        let group = |f: &Texture| dev.create_bind_group(&BindGroupDesc { layout: &p.layout, entries: &[buf(0, &self.ubo), buf(1, &self.tiles), buf(2, &self.pushes), tex(3, &p.waves),
            BindEntry { binding: 4, resource: Resource::Sampler(&p.rep) }, tex(5, &maps[0]), tex(6, &maps[1]), tex(7, &maps[2]), BindEntry { binding: 8, resource: Resource::Sampler(&p.clamp) }, tex(9, f), tex(10, &maps[3])] });
        Ok([group(&field[0])?, group(&field[1])?])
    }

    fn make_ripples(&self, dev: &Device, p: &Post, maps: &[Texture; 4]) -> Result<Ripples> {
        // (without them one texel: the group wants a texture)
        let n = self.map.detail.ripples;
        let side = n.max(1);
        let image = || dev.create_texture(&TextureDesc::d2(side, side, FIELD, TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED | TextureUsage::COPY_DST));
        let field = [image()?, image()?];
        for f in &field {
            dev.queue().write_texture(&TextureRegion::mip(f, 0), &vec![0u8; 8 * (side * side) as usize], DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
        }
        let groups = self.groups(dev, p, maps, &field)?;
        Ok(Ripples { n, field, groups, at: None, now: [0; 2], steps: 0, rest: 0.0 })
    }

    /// the frame went out
    pub(crate) fn submitted(&mut self) {
        self.last = Some(self.now);
        if let Some(r) = &mut self.ripples {
            let (k, _) = r.at.unwrap_or((0, r.now));
            r.at = Some(((k + r.steps as usize) % 2, r.now));
            r.steps = 0;
        }
    }

    /// (Scene::prepare) the textures of a new water, the block, the tiles in view, what pushes -> bytes that go up
    /// `hidden`: where a finer sheet lies over this one (x0, z0, x1, z1)
    pub(crate) fn prepare(&mut self, r: &Renderer, slot: usize, fr: &Frame, hidden: Option<[f64; 4]>) -> Result<u64> {
        let (Some(p), dev) = (r.look.water.as_deref(), &r.dev) else { return Err(GpuError::Invalid("water: no pipelines")) };
        self.now = fr.time;
        if self.maps.is_none() {
            let m = self.make_maps(dev)?;
            self.ripples = Some(self.make_ripples(dev, p, &m)?);
            self.maps = Some(m);
        }
        let dt = self.last.map_or(0.0, |l| fr.time - l).clamp(0.0, 0.25);
        let m = &self.map;
        let l = &m.look;
        for (d, w) in self.drift.iter_mut().zip(l.drift) {
            *d += dt * w as f64;
        }
        let base = [m.corner[0] - fr.origin[0], -fr.origin[1], m.corner[1] - fr.origin[2]];
        // ---- the tiles in the view (four planes of its matrix, rows out of its columns)
        let b = fr.block;
        let row = |i: usize| [b[i] as f64, b[4 + i] as f64, b[8 + i] as f64, b[12 + i] as f64];
        let (x, y, w) = (row(0), row(1), row(3));
        let planes: Vec<[f64; 4]> = [(x, 1.0), (x, -1.0), (y, 1.0), (y, -1.0)].iter().map(|(a, s)| {
            let q: [f64; 4] = core::array::from_fn(|k| w[k] + s * a[k]);
            let n = math::len([q[0], q[1], q[2]]).max(1e-12);
            q.map(|v| v / n)
        }).collect();
        let seen: Vec<Quad> = self.all.iter().copied().filter(|t| {
            let half = 0.5 * t[2] as f64;
            if let Some(h) = hidden {
                let (x, z) = (m.corner[0] + t[0] as f64, m.corner[1] + t[1] as f64);
                if x >= h[0] && z >= h[1] && x + 2.0 * half <= h[2] && z + 2.0 * half <= h[3] {
                    return false;
                }
            }
            let c = [base[0] + t[0] as f64 + half, base[1] + 0.5 * (t[4] + t[7]) as f64, base[2] + t[1] as f64 + half];
            let high = 0.5 * (t[4] - t[7]).abs().max((t[5] - t[6]).abs()) as f64;
            planes.iter().all(|q| q[0] * c[0] + q[1] * c[1] + q[2] * c[2] + q[3] > -1.4143 * half - high)
        }).collect();
        self.seen = seen.len() as u32;
        // ---- the eye's cell: under the surface?
        let eye = fr.camera.eye;
        let cell_at = |x: f64, z: f64| {
            let (i, j) = (math::floor((x - m.corner[0]) / m.cell), math::floor((z - m.corner[1]) / m.cell));
            (i >= 0.0 && j >= 0.0 && i < m.size[0] as f64 && j < m.size[1] as f64).then(|| m.cells[j as usize * m.size[0] as usize + i as usize]).filter(|c| !c.level.is_nan())
        };
        let own = match &self.sheet {
            Some(s) => {
                let (i, j) = (math::floor((eye[0] - m.corner[0]) / m.cell), math::floor((eye[2] - m.corner[1]) / m.cell));
                let inside = i >= 0.0 && j >= 0.0 && i < m.size[0] as f64 && j < m.size[1] as f64;
                inside.then(|| s.0[j as usize * m.size[0] as usize + i as usize]).filter(|y| !y.is_nan()).map(|y| y as f64)
            }
            None => cell_at(eye[0], eye[2]).map(|c| c.level),
        };
        self.below = own.is_some_and(|y| eye[1] < y) && !self.dry.is_some_and(|d| d.holds(eye));
        // ---- the ripples: the field in whole cells around the eye (a little ahead of it), its steps
        let rip = self.ripples.as_mut().ok_or(GpuError::Invalid("water: no ripples"))?;
        let on = rip.n > 0;
        let wide = rip.n as f64 * RIP_CELL;
        let ahead = [eye[0] + 0.25 * wide * fr.camera.forward[0], eye[2] + 0.25 * wide * fr.camera.forward[2]];
        rip.now = core::array::from_fn(|k| math::floor((ahead[k] - 0.5 * wide) / RIP_CELL) as i64);
        // (whole blocks: it moves seldom)
        rip.now = rip.now.map(|v| v.div_euclid(16) * 16);
        rip.steps = 0;
        let mut mine: Vec<(f64, &Ripple)> = Vec::new();
        if on {
            let c = [rip.now[0] as f64 * RIP_CELL, rip.now[1] as f64 * RIP_CELL];
            // (only where some water lies in it)
            let wet = self.all.iter().any(|t| {
                let (x, z, e) = (m.corner[0] + t[0] as f64, m.corner[1] + t[1] as f64, t[2] as f64);
                x < c[0] + wide && x + e > c[0] && z < c[1] + wide && z + e > c[1]
            });
            if wet {
                rip.rest += dt;
                rip.steps = ((rip.rest / RIP_DT + 1e-6) as u32).min(RIP_STEPS);
                rip.rest = (rip.rest - rip.steps as f64 * RIP_DT).clamp(0.0, RIP_DT);
                for q in fr.ripples {
                    let d = [q.at[0] - eye[0], q.at[1] - eye[2]];
                    let inside = q.at[0] > c[0] && q.at[1] > c[1] && q.at[0] < c[0] + wide && q.at[1] < c[1] + wide;
                    if inside {
                        mine.push((d[0] * d[0] + d[1] * d[1], q));
                    }
                }
                mine.sort_by(|a, b| a.0.total_cmp(&b.0));
                mine.truncate(RIPPLES_MAX);
            }
            // (only a step moves what is in the field: without one it stays where it was, more than sixty frames a second would tear the waves away)
            if let (0, Some((_, was))) = (rip.steps, rip.at) {
                rip.now = was;
            }
        }
        self.pushed = mine.len() as u32;
        // ---- the block
        let mut o = [0.0f32; WORDS];
        let mut shifted = *fr.block;
        Scene::shifted(&mut shifted, fr.shift);
        o[..16].copy_from_slice(&shifted[..16]);
        o[16..32].copy_from_slice(&fr.before.unwrap_or(core::array::from_fn(|k| fr.block[k])));
        let (pw, ph) = (fr.size.0.max(1) as f32, fr.size.1.max(1) as f32);
        o[32..36].copy_from_slice(&[pw, ph, 1.0 / pw, 1.0 / ph]);
        o[36..40].copy_from_slice(&[base[0] as f32, base[1] as f32, base[2] as f32, (own.unwrap_or(0.0) - fr.origin[1]) as f32]);
        o[40..44].copy_from_slice(&[base[0] as f32, base[2] as f32, (1.0 / (m.size[0] as f64 * m.cell)) as f32, (1.0 / (m.size[1] as f64 * m.cell)) as f32]);
        if on {
            o[44..48].copy_from_slice(&[(rip.now[0] as f64 * RIP_CELL - fr.origin[0]) as f32, (rip.now[1] as f64 * RIP_CELL - fr.origin[2]) as f32, (1.0 / wide) as f32, RIP_CELL as f32]);
            o[48..52].copy_from_slice(&[0.0, 0.0, 1.0 / rip.n as f32, 1.0]);
        }
        let k = RIP_C * RIP_DT / RIP_CELL;
        o[52..56].copy_from_slice(&[(k * k) as f32, 0.9955, 0.9935, RIP_DT as f32]);
        let phase = fr.time / PHASE;
        let v3 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        o[56..60].copy_from_slice(&v3(l.absorb, (phase - math::floor(phase)) as f32));
        o[60..64].copy_from_slice(&v3(l.body, PHASE as f32));
        // (w: the part of the sheet over which it goes over into the ground)
        let fade = self.sheet.as_ref().map_or(0.0, |s| s.2 / (m.size[0].max(1) as f64 * m.cell));
        o[64..68].copy_from_slice(&v3(l.around, fade as f32));
        let ex = fr.exposure;
        o[68..72].copy_from_slice(&v3(fr.sun.0.map(|v| v * ex), 0.0009));
        let sky = fr.sky.map_or([0.0; 3], |s| core::array::from_fn(|k| (s.sky[k] + 0.5 * s.glow[k]) * ex));
        o[72..76].copy_from_slice(&v3(sky, m.detail.steps as f32));
        o[76..80].copy_from_slice(&[l.waves, l.wind, l.foam, dt as f32]);
        for (i, (tile, steep, turn)) in TILES.into_iter().enumerate() {
            let (s, c) = math::sincos(turn);
            // (the scene's origin in the tile: whole tiles left out)
            let at = |x: f64, z: f64| [(x * c + z * s) / tile, (z * c - x * s) / tile];
            let q = at(fr.origin[0], fr.origin[2]);
            o[80 + 4 * i..84 + 4 * i].copy_from_slice(&[(1.0 / tile) as f32, (q[0] - math::floor(q[0])) as f32, (q[1] - math::floor(q[1])) as f32, steep]);
            let w = if i == 2 { at(-self.drift[0], -self.drift[1]) } else { [0.0; 2] };
            o[96 + 4 * i..100 + 4 * i].copy_from_slice(&[c as f32, s as f32, (w[0] - math::floor(w[0])) as f32, (w[1] - math::floor(w[1])) as f32]);
        }
        for (i, k) in self.sheet.iter().flat_map(|s| s.1.iter().enumerate()) {
            let at = 112 + 12 * i;
            o[at..at + 4].copy_from_slice(&v3(k.absorb, k.waves));
            o[at + 4..at + 8].copy_from_slice(&v3(k.body, k.wind));
            o[at + 8] = k.swell;
            o[at + 9] = k.glitter;
        }
        // (none: nothing is within 1 of 2)
        let dry = self.dry.map_or([[0.0, 0.0, 0.0, 2.0]; 3], |d| d.rows(fr.origin));
        for (i, r) in dry.iter().enumerate() {
            o[160 + 4 * i..164 + 4 * i].copy_from_slice(&r.map(|v| v as f32));
        }
        let n = self.all.len().max(1) as u64;
        let st = match &self.stage[slot] {
            Some(b) => b,
            None => self.stage[slot].insert(dev.create_buffer(&BufferDesc { size: BLOCK_BYTES + PUSH_BYTES * RIPPLES_MAX as u64 + QUAD_BYTES * n, usage: BufferUsage::NONE, memory: MemoryKind::Upload })?),
        };
        st.write(0, &o)?;
        let pushes: Vec<[f32; 8]> = mine.iter().map(|(_, q)| [(q.at[0] - fr.origin[0]) as f32, (q.at[1] - fr.origin[2]) as f32, q.radius, q.foam, -q.push, 0.0, 0.0, 0.0]).collect();
        if !pushes.is_empty() {
            st.write(BLOCK_BYTES, &pushes)?;
        }
        if !seen.is_empty() {
            st.write(BLOCK_BYTES + PUSH_BYTES * RIPPLES_MAX as u64, &seen)?;
        }
        Ok(BLOCK_BYTES + PUSH_BYTES * pushes.len() as u64 + QUAD_BYTES * seen.len() as u64)
    }
}

// ---------------------------------------------------------------- a frame

/// what the passes of a frame bind: the depth buffer's group and the air's, the water's
#[derive(Clone, Copy)]
pub(crate) struct Now<'a> {
    s: &'a SceneWater,
    /// the larger sheets round it, drawn before it
    far: &'a [Option<Box<SceneWater>>],
    p: &'a Post,
    set: &'a Set,
    depth: &'a BindGroup,
    air: &'a BindGroup,
    group: &'a BindGroup,
}

impl Renderer {
    /// (Scene::prepare) the pipelines (the air's are there)
    pub(crate) fn water_ready(&mut self) -> Result<()> {
        if self.look.water.is_none() {
            self.water_pipelines()?;
        }
        Ok(())
    }

    /// (record_hdr) this frame's water, if some is in the view or its ripples go on
    pub(crate) fn water_now<'a>(&'a self, s: &'a Scene, cell: &'a OnceCell<Set>, comp: &'a Texture, depth: &'a BindGroup, air: &'a BindGroup) -> Result<Option<Now<'a>>> {
        let Some(k) = s.water.as_deref() else { return Ok(None) };
        let (Some(p), Some(r)) = (self.look.water.as_deref(), &k.ripples) else { return Err(GpuError::Invalid("record: Scene::prepare comes first")) };
        let far = &s.water_far[..];
        if k.seen == 0 && r.steps == 0 && !k.below && far.iter().flatten().all(|w| w.seen == 0) {
            return Ok(None);
        }
        if cell.get().is_none() {
            let _ = cell.set(Set::new(&self.dev, p, comp, comp.view().size())?);
        }
        let set = cell.get().ok_or(GpuError::Invalid("water: no images"))?;
        let (from, _) = r.at.unwrap_or((0, r.now));
        Ok(Some(Now { s: k, far, p, set, depth, air, group: &r.groups[(from + r.steps as usize) % 2] }))
    }

    /// (record, with the frame's copies)
    pub(crate) fn water_copies<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        for k in s.water.iter().map(|w| &**w).chain(s.water_far.iter().flatten().map(|w| &**w)) {
            let Some(st) = k.stage.get(s.slot).and_then(|b| b.as_ref()) else { continue };
            e.copy_buffer(st, 0, &k.ubo, 0, BLOCK_BYTES);
            if k.pushed > 0 {
                e.copy_buffer(st, BLOCK_BYTES, &k.pushes, 0, PUSH_BYTES * k.pushed as u64);
            }
            if k.seen > 0 {
                e.copy_buffer(st, BLOCK_BYTES + PUSH_BYTES * RIPPLES_MAX as u64, &k.tiles, 0, QUAD_BYTES * k.seen as u64);
            }
        }
    }

    /// the ripples' steps, the copy of the picture, the surface over it.  Before and after: the picture in Layout::ColorTarget, the depth buffer
    /// in Layout::Sampled
    pub(crate) fn water_passes<'a>(&'a self, e: &mut CommandEncoder<'a>, n: &Now<'a>, comp: &'a Texture) {
        let (k, p) = (n.s, n.p);
        if let Some(r) = &k.ripples {
            let (mut from, was) = r.at.unwrap_or((0, r.now));
            let mut by = [(r.now[0] - was[0]) as f32, (r.now[1] - was[1]) as f32, 0.0, 0.0];
            for _ in 0..r.steps {
                let to = r.field[1 - from].view();
                e.begin_render(&RenderPassDesc { color: &[ColorAttachment { view: to, load: Load::Discard, clear: [0.0; 4], store: true, before: Layout::Sampled, after: Layout::Sampled }], depth: None });
                e.set_render_pipeline(&p.step);
                e.set_bind_group(0, n.depth);
                e.set_bind_group(1, n.air);
                e.set_bind_group(2, &r.groups[from]);
                e.push_constants(0, &by);
                e.draw(3, 1, 0, 0);
                if k.pushed > 0 {
                    e.set_render_pipeline(&p.push);
                    e.set_bind_group(0, n.depth);
                    e.set_bind_group(1, n.air);
                    e.set_bind_group(2, &r.groups[from]);
                    e.draw(6, k.pushed, 0, 0);
                }
                e.end_render();
                by = [0.0; 4];
                from = 1 - from;
            }
        }
        let far = || n.far.iter().rev().flatten().filter(|w| w.seen > 0).filter_map(|w| Some((w.seen, &w.ripples.as_ref()?.groups[0])));
        if k.seen == 0 && !k.below && far().next().is_none() {
            return;
        }
        e.texture_barrier(comp, Layout::ColorTarget, Layout::Sampled);
        e.begin_render(&RenderPassDesc { color: &[ColorAttachment { view: n.set.under.view(), load: Load::Discard, clear: [0.0; 4], store: true, before: Layout::Undefined, after: Layout::Sampled }], depth: None });
        e.set_render_pipeline(&p.copy);
        e.set_bind_group(0, &n.set.g_copy);
        e.draw(3, 1, 0, 0);
        e.end_render();
        e.begin_render(&RenderPassDesc { color: &[ColorAttachment { view: comp.view(), load: Load::Keep, clear: [0.0; 4], store: true, before: Layout::Sampled, after: Layout::ColorTarget }], depth: None });
        // (the largest first: what a finer one has lies over it, each as if the other were not there)
        for (seen, g) in far() {
            e.set_render_pipeline(&p.surface);
            e.set_bind_group(0, n.depth);
            e.set_bind_group(1, n.air);
            e.set_bind_group(2, g);
            e.set_bind_group(3, &n.set.g_under);
            e.draw(6, seen, 0, 0);
        }
        if k.seen > 0 {
            e.set_render_pipeline(&p.surface);
            e.set_bind_group(0, n.depth);
            e.set_bind_group(1, n.air);
            e.set_bind_group(2, n.group);
            e.set_bind_group(3, &n.set.g_under);
            e.draw(6, k.seen, 0, 0);
        }
        if k.below {
            e.set_render_pipeline(&p.under);
            e.set_bind_group(0, n.depth);
            e.set_bind_group(1, n.air);
            e.set_bind_group(2, n.group);
            e.draw(3, 1, 0, 0);
        }
        e.end_render();
    }

    /// (temporal.rs, into its motion image) where the surface was in the last frame
    pub(crate) fn water_moved<'a>(&'a self, e: &mut CommandEncoder<'a>, n: &Now<'a>) {
        for w in n.far.iter().rev().flatten().filter(|w| w.seen > 0) {
            let Some(r) = &w.ripples else { continue };
            e.set_render_pipeline(&n.p.moved);
            e.set_bind_group(0, n.depth);
            e.set_bind_group(1, n.air);
            e.set_bind_group(2, &r.groups[0]);
            e.draw(6, w.seen, 0, 0);
        }
        if n.s.seen > 0 {
            e.set_render_pipeline(&n.p.moved);
            e.set_bind_group(0, n.depth);
            e.set_bind_group(1, n.air);
            e.set_bind_group(2, n.group);
            e.draw(6, n.s.seen, 0, 0);
        }
    }
}

// ---------------------------------------------------------------- the scene's setters

impl Scene {
    /// (GAME2, the river) the scene's water (Water), None (at first): none.  Its textures are made anew each time: for a water that stays.  The
    /// scene must have air when it is prepared (Scene::set_air), its depth attachment is sampled.  Invalid for values out of range
    pub fn set_water(&mut self, w: Option<&Water>) -> Result<()> {
        self.water = match w {
            Some(w) => {
                w.check()?;
                Some(alloc::boxed::Box::new(SceneWater::new(&self.dev, w, self.frames.len())?))
            }
            None => None,
        };
        Ok(())
    }

    /// (GAME2, the region) a map of the scene's waters made ready elsewhere (WaterSheet): number 0 is the finest, about the eye, with the ripples; 1 ..
    /// WATER_SHEETS - 1 lie round it, each larger and coarser (what a finer one covers is not drawn twice).  The one that is there stays until the
    /// new one is up: some 4 MB of it go with each frame's prepare, all at once with `at_once`.  The ripples go on.  None: it goes at once; without
    /// number 0 none is drawn.  The scene must have air (Scene::set_air).  Invalid for a number out of range
    pub fn set_water_sheet(&mut self, k: usize, w: Option<Arc<WaterSheet>>, at_once: bool) -> Result<()> {
        if k >= WATER_SHEETS {
            return Err(GpuError::Invalid("Scene::set_water_sheet: a number below WATER_SHEETS"));
        }
        self.water_next.retain(|n| n.k != k);
        match w {
            Some(sheet) => self.water_next.push(Coming { k, sheet, maps: None, row: 0, at_once }),
            None if k == 0 => self.water = None,
            None => if let Some(w) = self.water_far.get_mut(k - 1) { *w = None },
        }
        Ok(())
    }

    /// (GAME2, the region) sheets that are not up yet
    pub fn water_sheets_coming(&self) -> usize {
        self.water_next.len()
    }

    /// (Scene::prepare) the sheets that come: the next rows of the first one, into its place when all of it is up
    pub(crate) fn water_coming(&mut self, r: &Renderer) -> Result<u64> {
        const EACH: usize = 4 << 20;
        let (mut bytes, mut room) = (0u64, EACH);
        while let Some(c) = self.water_next.first_mut() {
            if c.at_once {
                room = usize::MAX;
            }
            let dev = &self.dev;
            let [w, h] = c.sheet.size;
            let maps = match &c.maps {
                Some(m) => m,
                None => {
                    let t = |f| dev.create_texture(&TextureDesc::d2(w, h, f, TextureUsage::COPY_DST | TextureUsage::SAMPLED));
                    c.maps.insert([t(Format::Rgba16Float)?, t(Format::Rgba8Unorm)?, t(Format::Rgba8Unorm)?, t(Format::Rgba8Unorm)?])
                }
            };
            let line = 20 * w as usize;
            let rows = ((room / line).max(8) as u32).min(h - c.row);
            for (t, b) in maps.iter().zip(&c.sheet.bytes) {
                let row = b.len() / h as usize;
                let region = TextureRegion { origin: [0, c.row, 0], size: [w, rows, 1], ..TextureRegion::mip(t, 0) };
                let before = if c.row == 0 { Layout::Undefined } else { Layout::Sampled };
                dev.queue().write_texture(&region, &b[c.row as usize * row..(c.row + rows) as usize * row], DataLayout::default(), before, Layout::Sampled)?;
            }
            c.row += rows;
            bytes += (rows as usize * line) as u64;
            room = room.saturating_sub(rows as usize * line);
            if c.row < h {
                break;
            }
            // ---- all of it is up
            r_water_ready(r)?;
            let Coming { k, sheet, maps: Some(maps), .. } = self.water_next.remove(0) else { return Err(GpuError::Invalid("water: no textures")) };
            let p = r.look.water.as_deref().ok_or(GpuError::Invalid("water: no pipelines"))?;
            let WaterSheet { corner, cell, size, look, mut detail, kinds, levels, quads, fade, .. } = Arc::try_unwrap(sheet).unwrap_or_else(|s| (*s).clone());
            if k > 0 {
                detail.ripples = 0;
            }
            let map = Water { corner, cell, size, cells: Vec::new(), look, detail };
            let mut new = SceneWater::with(dev, map, quads, Some((levels, kinds, fade)), self.frames.len())?;
            let old = if k == 0 { self.water.take() } else { self.water_far.get_mut(k - 1).and_then(|w| w.take()) };
            // (no water in a hull that floats, whichever sheet it lies in)
            new.dry = self.water.as_ref().and_then(|w| w.dry);
            // (what goes on: the wind's way, and the ripples with their field)
            if let Some(mut o) = old {
                (new.last, new.now, new.drift) = (o.last, o.now, o.drift);
                new.dry = o.dry;
                if let Some(mut q) = o.ripples.take().filter(|q| q.n == detail.ripples) {
                    q.groups = new.groups(dev, p, &maps, &q.field)?;
                    new.ripples = Some(q);
                }
            }
            if new.ripples.is_none() {
                new.ripples = Some(new.make_ripples(dev, p, &maps)?);
            }
            new.maps = Some(maps);
            if k == 0 {
                self.water = Some(Box::new(new));
            } else {
                while self.water_far.len() < k {
                    self.water_far.push(None);
                }
                self.water_far[k - 1] = Some(Box::new(new));
            }
            if room == 0 {
                break;
            }
        }
        Ok(bytes)
    }

    pub fn has_water(&self) -> bool {
        self.water.is_some()
    }

    /// (GAME2, the river) how the water looks from the next frame on (its map stays).  Invalid without water or for values out of range
    pub fn set_water_look(&mut self, l: &WaterLook) -> Result<()> {
        let Some(w) = self.water.as_deref_mut() else { return Err(GpuError::Invalid("Scene::set_water_look: no water")) };
        let was = core::mem::replace(&mut w.map.look, *l);
        if let Err(e) = w.map.check() {
            w.map.look = was;
            return Err(e);
        }
        Ok(())
    }

    /// (GAME2, what swims) where no water is drawn from the next frame on, None (at first): everywhere there is.  Invalid without water or for
    /// a box that is none
    pub fn set_water_dry(&mut self, b: Option<&DryBox>) -> Result<()> {
        let Some(w) = self.water.as_deref_mut() else { return Err(GpuError::Invalid("Scene::set_water_dry: no water")) };
        if b.is_some_and(|b| !b.fine()) {
            return Err(GpuError::Invalid("Scene::set_water_dry: a DryBox has a value out of range"));
        }
        w.dry = b.copied();
        // (the larger sheets round it: near the finest one's edge a hull lies in two of them)
        for w in self.water_far.iter_mut().flatten() {
            w.dry = b.copied();
        }
        Ok(())
    }

    /// (GAME2, the river) what stirs the water in the next frames (none at first): the nearest RIPPLES_MAX to the eye count.  Invalid for
    /// values out of range
    pub fn set_ripples(&mut self, v: &[Ripple]) -> Result<()> {
        let fine = |r: &Ripple| r.at.iter().all(|x| x.is_finite()) && r.radius > 0.0 && r.radius <= 50.0 && r.push.abs() <= 50.0 && (0.0..=50.0).contains(&r.foam);
        if !v.iter().all(fine) {
            return Err(GpuError::Invalid("Scene::set_ripples: a Ripple has a value out of range"));
        }
        self.ripples.clear();
        self.ripples.extend_from_slice(v);
        Ok(())
    }

    /// (tests, tools) the ripples' field of the last frame: a texture of (height, speed, foam) and its corner (x, z), a cell's edge
    pub fn ripple_field(&self) -> Option<(&Texture, [f64; 2], f64)> {
        let r = self.water.as_deref()?.ripples.as_ref().filter(|r| r.n > 0)?;
        let (k, at) = r.at?;
        Some((&r.field[k], at.map(|v| v as f64 * RIP_CELL), RIP_CELL))
    }
}
