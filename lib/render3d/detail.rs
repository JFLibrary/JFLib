// detail -- (engine performance research L1) a frame's passes in finer parts than FrameStats tells: a GPU timestamp after every
// pass and, inside the main ones, after each kind of thing they draw (Vulkan writes timestamps inside a render pass too; Metal and
// the browser have none here), and what the draw records of the camera's and the cascades' views drew (records with instances,
// triangles).  Off by default: Scene::set_pass_detail(true) together with Scene::set_stats(true); a scene without it records
// the same commands as before (no timestamp, no copy).
//
// A mark names the place in the frame by an index into PARTS.  The indices rise with the frame's order; a mark writes every
// index up to its own that is not written yet, so a part the frame leaves out (no air, no plants, no occlusion test) has the
// time of the mark before it and lasts 0.  A part's time is its stamp minus the one before (timestamps at the bottom of the
// pipe: what the commands before it took to finish); parts of one name are summed (the four cascades).

use alloc::vec::Vec;

use gpu::{Buffer, BufferDesc, BufferUsage, CommandEncoder, Device, MemoryKind, Result, Timestamps};

use crate::shadow::CASCADES_MAX;
use crate::DRAW_BYTES;

/// timestamps per frame of the detail
pub(crate) const DETAIL_STAMPS: u32 = 48;

/// the parts, by the index of the mark that ends them (index 0 starts the frame)
pub(crate) const PARTS: [&str; DETAIL_STAMPS as usize] = [
    "start",
    "hochladen",
    "sicht_kamera",
    "sicht_kaskaden",
    "sicht_kaskaden",
    "sicht_kaskaden",
    "sicht_kaskaden",
    "sicht_sonst",
    // 8 + 4 k: each cascade's pass
    "schatten_instanzen",
    "schatten_impostoren",
    "schatten_pflanzen",
    "schatten_gelaende",
    "schatten_instanzen",
    "schatten_impostoren",
    "schatten_pflanzen",
    "schatten_gelaende",
    "schatten_instanzen",
    "schatten_impostoren",
    "schatten_pflanzen",
    "schatten_gelaende",
    "schatten_instanzen",
    "schatten_impostoren",
    "schatten_pflanzen",
    "schatten_gelaende",
    // 24
    "ferne_schatten",
    "himmel",
    "p1_instanzen",
    "p1_impostoren",
    "p1_gelaende",
    "p1_waffe_rest",
    // 30
    "pyramide",
    "sicht_phase2",
    "p2_instanzen",
    "p2_impostoren_rest",
    "pflanzen_setzen",
    "pflanzen_zeichnen",
    // 36
    "ao",
    "zusammensetzen_luft",
    "umriss",
    "wasser",
    "durchsichtig_partikel",
    "rauch",
    "zeitlich",
    "funken",
    "belichtung",
    "bloom",
    "letzter_fxaa",
    "rest",
];

/// the marks of PARTS by name, where record writes them
pub(crate) const M_UPLOADS: u32 = 1;
pub(crate) const M_CULL: u32 = 2;
pub(crate) const M_CULL_CASCADE: u32 = 3;
pub(crate) const M_CULL_OTHER: u32 = 7;
pub(crate) const M_CASCADE: u32 = 8;
pub(crate) const M_FAR: u32 = 24;
pub(crate) const M_SKY: u32 = 25;
pub(crate) const M_P1_LISTS: u32 = 26;
pub(crate) const M_P1_IMPOSTORS: u32 = 27;
pub(crate) const M_P1_TERRAIN: u32 = 28;
pub(crate) const M_P1_REST: u32 = 29;
pub(crate) const M_PYRAMID: u32 = 30;
pub(crate) const M_CULL_LATE: u32 = 31;
pub(crate) const M_P2_LISTS: u32 = 32;
pub(crate) const M_P2_REST: u32 = 33;
pub(crate) const M_PLANTS_PLACE: u32 = 34;
pub(crate) const M_PLANTS_DRAW: u32 = 35;
pub(crate) const M_AO: u32 = 36;
pub(crate) const M_COMPOSE: u32 = 37;
pub(crate) const M_OUTLINE: u32 = 38;
/// (GAME2, the river)
pub(crate) const M_WATER: u32 = 39;
pub(crate) const M_BLEND: u32 = 40;
pub(crate) const M_SMOKE: u32 = 41;
pub(crate) const M_TEMPORAL: u32 = 42;
pub(crate) const M_SPARKS: u32 = 43;
pub(crate) const M_EXPOSURE: u32 = 44;
pub(crate) const M_BLOOM: u32 = 45;
pub(crate) const M_LAST: u32 = 46;

/// (engine performance research L1) a finished frame's passes in finer parts (Scene::set_pass_detail) and what its views drew
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct PassDetail {
    /// as FrameStats::frame
    pub frame: u64,
    /// the GPU's time (ms) of each part in the order of the frame, parts of one name summed (the cascades); a part the frame
    /// left out is not there.  The names: hochladen, sicht_kamera, sicht_kaskaden, sicht_sonst (the far shadows' view, the
    /// viewmodel's, the particles' motion, the plants that cast), schatten_instanzen / _impostoren / _pflanzen / _gelaende (the
    /// cascades' passes by what they draw), ferne_schatten, himmel, p1_instanzen / _impostoren / _gelaende / _waffe_rest (the
    /// camera's first pass), pyramide, sicht_phase2, p2_instanzen, p2_impostoren_rest, pflanzen_setzen, pflanzen_zeichnen, ao,
    /// zusammensetzen_luft, umriss, durchsichtig_partikel, rauch, zeitlich, funken, belichtung, bloom, letzter_fxaa
    pub parts: Vec<(&'static str, f64)>,
    /// the camera's lists without impostors: draw records with instances, triangles; phase 1 (or the only pass), phase 2
    pub camera: [u64; 2],
    pub late: [u64; 2],
    /// the camera's impostors, both phases
    pub impostors: [u64; 2],
    /// each cascade's lists, impostors included (0 for cascades not drawn)
    pub cascades: [[u64; 2]; CASCADES_MAX],
}

impl PassDetail {
    /// the time of the parts whose name starts with `prefix` (ms)
    pub fn ms(&self, prefix: &str) -> f64 {
        self.parts.iter().filter(|p| p.0.starts_with(prefix)).map(|p| p.1).sum()
    }
}

/// the marks of one frame as record writes them
pub(crate) struct Marks<'a> {
    ts: Option<&'a Timestamps>,
    base: u32,
    next: u32,
}

impl<'a> Marks<'a> {
    pub fn none() -> Marks<'a> {
        Marks { ts: None, base: 0, next: 0 }
    }

    /// the frame's marks, their queries reset and the first written
    pub fn begin(e: &mut CommandEncoder<'a>, ts: Option<&'a Timestamps>, slot: usize) -> Marks<'a> {
        let base = slot as u32 * DETAIL_STAMPS;
        let mut m = Marks { ts, base, next: 0 };
        if let Some(ts) = ts {
            e.reset_timestamps(ts, base, DETAIL_STAMPS);
        }
        m.at(e, 0);
        m
    }

    /// the end of part `i` (and of every part before it not marked yet: they last 0)
    pub fn at(&mut self, e: &mut CommandEncoder<'a>, i: u32) {
        let Some(ts) = self.ts else { return };
        while self.next <= i && self.next < DETAIL_STAMPS {
            e.timestamp(ts, self.base + self.next);
            self.next += 1;
        }
    }

    /// the frame's end: every mark written
    pub fn end(&mut self, e: &mut CommandEncoder<'a>) {
        self.at(e, DETAIL_STAMPS - 1);
    }
}

/// what a scene keeps for its detail
#[derive(Default)]
pub(crate) struct SceneDetail {
    pub on: bool,
    pub ts: Option<Timestamps>,
    /// per frame slot: the cascades' draw records read back (a run of the lists' records per cascade), the lists then, the
    /// records of impostor runs (first, count), the cascades drawn
    rb: Vec<Option<Buffer>>,
    lists: Vec<u64>,
    imp: Vec<Vec<(u32, u32)>>,
    cascades: Vec<usize>,
    done: Vec<PassDetail>,
}

impl SceneDetail {
    /// (prepare, with stats on) the frame slot's timestamps and read-back
    pub fn prepare(&mut self, dev: &Device, slot: usize, frames: usize, list_cap: u32, lists: usize, imp: Vec<(u32, u32)>, cascades: usize) -> Result<()> {
        if !self.on {
            return Ok(());
        }
        if self.ts.is_none() && dev.features().timestamps {
            self.ts = Some(dev.create_timestamps(DETAIL_STAMPS * frames as u32)?);
        }
        if self.rb.len() < frames {
            self.rb.resize_with(frames, || None);
            self.lists.resize(frames, 0);
            self.imp.resize_with(frames, Vec::new);
            self.cascades.resize(frames, 0);
        }
        let size = (CASCADES_MAX as u64 * list_cap.max(1) as u64 * DRAW_BYTES).max(DRAW_BYTES);
        if self.rb[slot].as_ref().is_none_or(|b| b.size() < size) {
            self.rb[slot] = Some(dev.create_buffer(&BufferDesc { size, usage: BufferUsage::NONE, memory: MemoryKind::Readback })?);
        }
        self.lists[slot] = lists as u64;
        self.imp[slot] = imp;
        self.cascades[slot] = cascades;
        Ok(())
    }

    /// (record) the frame's timestamps when the detail is on
    pub fn stamps(&self, stats: bool) -> Option<&Timestamps> {
        self.ts.as_ref().filter(|_| self.on && stats)
    }

    /// (record) where the cascades' records go: the buffer and the lists' records of a cascade
    pub fn readback(&self, slot: usize, stats: bool) -> Option<(&Buffer, u64)> {
        if !(self.on && stats) {
            return None;
        }
        let b = self.rb.get(slot)?.as_ref()?;
        let n = *self.lists.get(slot)?;
        (n > 0 && b.size() >= CASCADES_MAX as u64 * n * DRAW_BYTES).then_some((b, n * DRAW_BYTES))
    }

    /// (collect) the finished frame of a slot: the camera's records in `main` (phase 1 from word 0, phase 2 from word `half`)
    pub fn collect(&mut self, slot: usize, frame: u64, main: &Buffer, half: usize) {
        if !self.on || cfg!(target_arch = "wasm32") || slot >= self.rb.len() {
            return;
        }
        let mut d = PassDetail { frame, ..PassDetail::default() };
        if let Some(v) = self.ts.as_ref().and_then(|ts| ts.read_ms(slot as u32 * DETAIL_STAMPS, DETAIL_STAMPS).ok()) {
            for i in 1..DETAIL_STAMPS as usize {
                let t = (v[i] - v[i - 1]).max(0.0);
                if t <= 0.0 {
                    continue;
                }
                match d.parts.iter_mut().find(|p| p.0 == PARTS[i]) {
                    Some(p) => p.1 += t,
                    None => d.parts.push((PARTS[i], t)),
                }
            }
        }
        let n = self.lists[slot] as usize;
        let imp = &self.imp[slot];
        let is_imp = |r: usize| imp.iter().any(|&(f, c)| r >= f as usize && r < (f + c) as usize);
        // records with instances and triangles of a run of n records from word `at`, (impostors, the others)
        let tally = |b: &Buffer, at: usize| -> Option<([u64; 2], [u64; 2])> {
            const LOT: usize = 2048;
            let mut part = [0u32; LOT * 5];
            let (mut i, mut o) = ([0u64; 2], [0u64; 2]);
            for first in (0..n).step_by(LOT) {
                let m = LOT.min(n - first);
                b.read((at + first * 5) as u64 * 4, &mut part[..m * 5]).ok()?;
                for (k, r) in part[..m * 5].chunks_exact(5).enumerate() {
                    if r[1] == 0 {
                        continue;
                    }
                    let x = if is_imp(first + k) { &mut i } else { &mut o };
                    x[0] += 1;
                    x[1] += r[0] as u64 / 3 * r[1] as u64;
                }
            }
            Some((i, o))
        };
        if let (Some((i1, o1)), Some((i2, o2))) = (tally(main, 0), tally(main, half)) {
            d.camera = o1;
            d.late = o2;
            d.impostors = [i1[0] + i2[0], i1[1] + i2[1]];
        }
        if let Some(b) = &self.rb[slot] {
            for k in 0..self.cascades[slot].min(CASCADES_MAX) {
                if let Some((i, o)) = tally(b, k * n * 5) {
                    d.cascades[k] = [i[0] + o[0], i[1] + o[1]];
                }
            }
        }
        // (nobody asks: the last few hundred stay)
        if self.done.len() >= 1024 {
            self.done.remove(0);
        }
        self.done.push(d);
    }

    pub fn take(&mut self) -> Vec<PassDetail> {
        core::mem::take(&mut self.done)
    }
}

/// (L1, Renderer::set_mesh_stress) a mesh with every triangle cut into four at its edges' midpoints, `times` times over: a
/// midpoint is shared by the triangles of its edge (by the pair of its vertices), its normal the normalised mean, its uv the mean
pub(crate) fn split_mesh(p: &[[f32; 3]], n: &[[f32; 3]], uv: &[[f32; 2]], ix: &[u32], times: u32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut p, mut n, mut uv, mut ix) = (p.to_vec(), n.to_vec(), uv.to_vec(), ix.to_vec());
    for _ in 0..times {
        let mut mid: alloc::collections::BTreeMap<(u32, u32), u32> = alloc::collections::BTreeMap::new();
        let mut out = Vec::with_capacity(ix.len() * 4);
        let mut at = |a: u32, b: u32, p: &mut Vec<[f32; 3]>, n: &mut Vec<[f32; 3]>, uv: &mut Vec<[f32; 2]>| -> u32 {
            *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (x, y) = (a as usize, b as usize);
                let q = [0.5 * (p[x][0] + p[y][0]), 0.5 * (p[x][1] + p[y][1]), 0.5 * (p[x][2] + p[y][2])];
                let m = [n[x][0] + n[y][0], n[x][1] + n[y][1], n[x][2] + n[y][2]];
                let l = crate::math::len([m[0] as f64, m[1] as f64, m[2] as f64]) as f32;
                let t = [0.5 * (uv[x][0] + uv[y][0]), 0.5 * (uv[x][1] + uv[y][1])];
                p.push(q);
                n.push(if l > 1e-6 { [m[0] / l, m[1] / l, m[2] / l] } else { n[x] });
                uv.push(t);
                (p.len() - 1) as u32
            })
        };
        for t in ix.chunks_exact(3) {
            let (a, b, c) = (t[0], t[1], t[2]);
            let ab = at(a, b, &mut p, &mut n, &mut uv);
            let bc = at(b, c, &mut p, &mut n, &mut uv);
            let ca = at(c, a, &mut p, &mut n, &mut uv);
            out.extend_from_slice(&[a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca]);
        }
        ix = out;
    }
    (p, n, uv, ix)
}
