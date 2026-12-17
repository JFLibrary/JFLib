// horizon -- (GAME2 foundation round, S35) a streamed world near and far: full detail only in small cells around the eye, everything
// else as stand-ins that are all in memory at once, so nothing is ever missing at the horizon (docs/GAMECORE.md "Nah und fern")
//
//   the near cells   a world of small cells (cells.rs: a Streamer with a short radius, a CellScene), held back by the CellScene
//                    (set_hold) until this module lets them in
//   the far cells    a world of its own in larger cells (a whole multiple of the near ones' side), each holding one instance or a few
//                    per near cell, placed at that cell's corner relative to its own: which tells whose stand-in it is
//   Horizon::update  once a frame: what stands in for what; a near cell goes into the scene, and its stand-in out of it in the same
//                    frame, at a moment nobody sees it: while it is out of the camera's view, or once it is nearer than
//                    `at_once` metres (a cell that comes into reach 100 m away is let in when the eye turns away, at the
//                    latest 70 m away); a near cell that went has its stand-in back in the same frame
//
//   set_proxies      (a scene with three cascades or more) a stand-in whose near cell is in the scene does not go out of it: it leaves
//                    the camera's picture and casts the shadows of the near cell into the last, coarsest cascade, a few thousand
//                    triangles instead of a million, moved a little away from the sun (what lies behind its closed windows and
//                    under its smooth roofs must not stand in its shadow); the near cell casts into the others
//
//   far shadows      (engine wave 1) with CellScene::set_far_casters on the far cells the stand-ins throw the sun's shadows beyond the
//                    cascades (render3d's far_shadow.rs), whether a near cell stands in their place or not: the maps of those shadows
//                    are not made anew when cells come and go
//
// There is no cross-fade and no pattern of dots: the stand-ins are made so that from `at_once` metres on what they change is about
// a pixel, and the change is one frame's, a cell at a time.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game::cells::{CellId, Streamer};
use game::View;
use gpu::Result;
use game::Vec3;
use render3d::{CASCADES_MAX, MeshViews, Renderer, Scene};

use crate::cells::CellScene;

/// the camera as the horizon needs it
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub view: View,
    /// half the height of what it sees a metre away (the tangent of half the vertical field of view), width over height
    pub half: f64,
    pub aspect: f64,
}

/// what an update did
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HorizonStats {
    /// near cells let in: out of the view, or because they were near; near cells that wait for their moment
    pub unseen: u32,
    pub seen: u32,
    pub waiting: u32,
    /// stand-ins that came back
    pub back: u32,
    /// instances of stand-ins in the scene now, out of it
    pub standing: u32,
    pub out: u32,
}

/// which stand-ins belong to which near cells, and who is in the scene (see the module header)
#[derive(Debug, Default)]
pub struct Horizon {
    /// per near cell its stand-ins: the far cell, the instance there
    of: BTreeMap<CellId, Vec<(CellId, u32)>>,
    /// the far cells in `of`, with CellScene::placing when they were looked at
    known: BTreeMap<CellId, u64>,
    /// near cells whose stand-ins are out (or cast for them), with CellScene::placing when they went
    out: BTreeMap<CellId, u64>,
    at_once: f64,
    /// the cascade the stand-ins cast into for their near cells, and how far they are moved for it
    proxies: Option<(usize, [f64; 3])>,
    /// every near cell in the scene is to be looked at again (set_proxies)
    again: bool,
    last: HorizonStats,
}

impl Horizon {
    /// a near cell in view changes places with its stand-in once it is nearer than `at_once` metres
    pub fn new(at_once: f64) -> Horizon {
        Horizon { at_once, ..Horizon::default() }
    }

    pub fn set_at_once(&mut self, metres: f64) {
        self.at_once = metres;
    }

    /// the stand-ins cast for their near cells into the last of `cascades` cascades, moved by `by` metres (away from the sun; 25 cm);
    /// None: they go out of the scene and the near cells cast into every cascade.  Takes hold with the next `after`
    pub fn set_proxies(&mut self, p: Option<(usize, [f64; 3])>) {
        let p = p.filter(|p| (3..=CASCADES_MAX).contains(&p.0)).map(|p| (p.0 - 1, p.1));
        if p != self.proxies {
            self.proxies = p;
            self.again = true;
        }
    }

    pub fn stats(&self) -> HorizonStats {
        self.last
    }

    /// (a new renderer or scene) nothing is known of the two CellScenes any more
    pub fn clear(&mut self) {
        (self.of, self.known, self.out) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    }

    /// Once a frame, after the events of both streamers and CellScene::update of the far cells, before that of the near ones (which
    /// puts in what is let in here; then `after`).  `fast`: every near cell that is complete at once (a loading screen)
    pub fn before(&mut self, near: &mut CellScene, near_cells: &Streamer, far: &CellScene, far_cells: &Streamer, eye: &Eye, fast: bool) {
        let mut st = HorizonStats::default();
        // ---- the far cells that went into the scene since the last time: whose stand-ins they hold
        let ratio = far_cells.grid().size() / near_cells.grid().size();
        let there: Vec<(CellId, u64)> = far_cells.live().into_iter().filter_map(|id| far.placing(id).map(|p| (id, p))).collect();
        let gone: Vec<CellId> = self.known.iter().filter(|(id, p)| !there.contains(&(**id, **p))).map(|(&id, _)| id).collect();
        for id in gone {
            self.known.remove(&id);
            for v in self.of.values_mut() {
                v.retain(|x| x.0 != id);
            }
        }
        for (id, p) in there {
            if self.known.contains_key(&id) {
                continue;
            }
            let Some(c) = far_cells.cell(id) else { continue };
            self.known.insert(id, p);
            for (k, i) in c.data.instances.iter().enumerate() {
                let side = near_cells.grid().size();
                let of = CellId::new((id.x as f64 * ratio + i.pos[0] / side) as i32, (id.z as f64 * ratio + i.pos[2] / side) as i32);
                // (a cast toward zero: the corner lies on a whole multiple, left of zero too)
                self.of.entry(of).or_default().push((id, k as u32));
            }
            // (its stand-ins are all in the scene: the near cells there put theirs out again below)
            self.out.retain(|c, _| !self.of.get(c).is_some_and(|v| v.iter().any(|x| x.0 == id)));
        }
        // ---- the near cells that are complete: in when nobody sees it, or when they are near
        let sides = sides(eye);
        for id in near.complete() {
            let d2 = near_cells.distance_sq(id, eye.view.eye);
            let stands = self.of.get(&id).is_some_and(|v| !v.is_empty());
            let seen = stands && sees(&sides, eye, near_cells, near, id);
            if !seen {
                st.unseen += 1;
            } else if fast || d2 < self.at_once * self.at_once {
                st.seen += 1;
            } else {
                st.waiting += 1;
                continue;
            }
            near.let_in(id);
        }
        self.last = st;
    }

    /// After CellScene::update of the near cells, in the same frame: the stand-ins of those in the scene go out of it, those of the
    /// ones that are not come back
    pub fn after(&mut self, near: &CellScene, far: &mut CellScene, r: &mut Renderer, s: &mut Scene) -> Result<HorizonStats> {
        let mut st = self.last;
        let back: Vec<CellId> = self.out.keys().copied().filter(|&id| !near.is_shown(id)).collect();
        for id in back {
            for &(c, k) in self.of.get(&id).map_or(&[][..], |v| &v[..]) {
                far.set_out(c, k, false, s)?;
                far.set_role(c, k, [0.0; 3], MeshViews::ALL, r, s)?;
            }
            self.out.remove(&id);
            st.back += 1;
        }
        for (&id, v) in &self.of {
            // (also one whose new data took the old one's place: its meshes are others)
            let Some(p) = near.placing(id).filter(|p| self.again || self.out.get(&id) != Some(p)) else { continue };
            let mut views = MeshViews::ALL;
            for &(c, k) in v {
                // ((engine wave 1) one that throws the far shadows stays in the scene, also where no view draws it)
                far.set_out(c, k, self.proxies.is_none() && !far.far_casters(), s)?;
                if let Some((last, by)) = self.proxies {
                    let mut only = MeshViews { camera: false, cascades: [false; CASCADES_MAX] };
                    only.cascades[last] = true;
                    far.set_role(c, k, by, only, r, s)?;
                    views.cascades[last] = false;
                } else if far.far_casters() {
                    far.set_role(c, k, [0.0; 3], MeshViews { camera: false, cascades: [false; CASCADES_MAX] }, r, s)?;
                }
            }
            near.set_views(id, views, r)?;
            self.out.insert(id, p);
        }
        self.again = false;
        let all: usize = self.of.values().map(|v| v.len()).sum();
        st.out = self.out.keys().filter_map(|id| self.of.get(id)).map(|v| v.len()).sum::<usize>() as u32;
        st.standing = all as u32 - st.out;
        self.last = st;
        Ok(st)
    }
}

/// the four sides of the view through the eye, pointing inwards
fn sides(e: &Eye) -> [Vec3; 4] {
    let (tx, ty) = (e.half * e.aspect, e.half);
    let f = e.view.forward;
    let r = f.cross(e.view.up).normalize_or_zero();
    let u = r.cross(f);
    [f * tx + r, f * tx - r, f * ty + u, f * ty - u]
}

/// whether the box around a near cell's content reaches into the view (a metre of room)
fn sees(sides: &[Vec3; 4], e: &Eye, near: &Streamer, scene: &CellScene, id: CellId) -> bool {
    let Some(pc) = scene.pack().cell(id) else { return true };
    let o = near.grid().origin(id);
    let (lo, hi) = (Vec3::new(pc.bounds.0[0] as f64, pc.bounds.0[1] as f64, pc.bounds.0[2] as f64), Vec3::new(pc.bounds.1[0] as f64, pc.bounds.1[1] as f64, pc.bounds.1[2] as f64));
    let (m, h) = (o + (lo + hi) * 0.5 - e.view.eye, (hi - lo) * 0.5);
    sides.iter().all(|n| m.dot(*n) + h.x * n.x.abs() + h.y * n.y.abs() + h.z * n.z.abs() > -n.length())
}
