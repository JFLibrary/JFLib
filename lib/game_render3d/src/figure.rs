// figure -- (G7i, game 2 wave 1) figures of rigid parts on lib/anim's skeletons (style 1, no skinning on the GPU):
// each part is a mesh on a bone at an offset from it, one render3d instance; each frame the posed bones (model
// placements from anim::Skeleton::model) move the instances, written only where they changed
//
//   FigurePart        mesh, material, bone, offset (anim::Transform in the bone's space)
//   part_transform    where a part is drawn: place * bone * offset (a figure's world placement, its bone's model
//                     placement, the part's offset), as render3d::Transform (the position stays f64)
//   Figure::add       one instance per part in a scene; update(scene, place, model) moves them; remove takes them out
//
// Placements compose as translation, rotation and per-axis scale (anim::Transform::mul): exact for uniform scales,
// as the models of models.rs.  A part whose bone the model placements lack hangs at the figure's place.

use alloc::vec::Vec;

use anim::Transform as Placement;
use gpu::Result;
use render3d::{Instance, InstanceId, MaterialId, MeshId, Scene};

/// a part of a figure: a mesh and material on a bone, at an offset in the bone's space
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FigurePart {
    pub mesh: MeshId,
    pub material: MaterialId,
    /// the bone of the skeleton the part moves with
    pub bone: usize,
    /// where the part sits in the bone's space
    pub offset: Placement,
}

/// a game transform as anim's placement (the scale from f32)
pub fn placement(t: &game::Transform) -> Placement {
    Placement { pos: t.pos, rot: t.rot, scale: anim::Vec3::new(t.scale[0] as f64, t.scale[1] as f64, t.scale[2] as f64) }
}

/// where a part is drawn: the figure's place, then the bone's model placement, then the part's offset
pub fn part_transform(place: &Placement, bone: &Placement, offset: &Placement) -> render3d::Transform {
    let t = place.mul(bone).mul(offset);
    render3d::Transform {
        pos: t.pos.to_array(),
        rot: t.rot.to_f32(),
        scale: [t.scale.x as f32, t.scale.y as f32, t.scale.z as f32],
    }
}

/// what an update did
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureStats {
    /// transforms written (Scene::set_transform)
    pub moved: u32,
    /// transforms render3d refused (not finite): left as they were, tried again by the next update
    pub failed: u32,
}

/// a figure's parts as instances of one scene
#[derive(Clone, Debug)]
pub struct Figure {
    parts: Vec<FigurePart>,
    inst: Vec<InstanceId>,
    /// the transform written last per part
    last: Vec<render3d::Transform>,
}

impl Figure {
    /// every part as an instance of `scene` at `place` (a game Transform: the figure in the world) with the bones'
    /// model placements `model` -> the figure.  On an error the instances added so far are taken out again
    pub fn add(scene: &mut Scene, parts: Vec<FigurePart>, place: &game::Transform, model: &[Placement]) -> Result<Figure> {
        let place = placement(place);
        let mut inst = Vec::with_capacity(parts.len());
        let mut last = Vec::with_capacity(parts.len());
        for p in &parts {
            let t = part_transform(&place, model.get(p.bone).unwrap_or(&Placement::IDENTITY), &p.offset);
            match scene.add(Instance { mesh: p.mesh, material: p.material, transform: t }) {
                Ok(id) => {
                    inst.push(id);
                    last.push(t);
                }
                Err(e) => {
                    for id in inst {
                        let _ = scene.remove(id);
                    }
                    return Err(e);
                }
            }
        }
        Ok(Figure { parts, inst, last })
    }

    /// the parts' transforms for `place` and `model` into `out` (cleared; what update would write)
    pub fn transforms(&self, place: &game::Transform, model: &[Placement], out: &mut Vec<render3d::Transform>) {
        let place = placement(place);
        out.clear();
        out.extend(self.parts.iter().map(|p| part_transform(&place, model.get(p.bone).unwrap_or(&Placement::IDENTITY), &p.offset)));
    }

    /// move the instances to `place` and `model`: only the transforms that changed are written
    pub fn update(&mut self, scene: &mut Scene, place: &game::Transform, model: &[Placement]) -> FigureStats {
        let place = placement(place);
        let mut st = FigureStats::default();
        for (k, p) in self.parts.iter().enumerate() {
            let t = part_transform(&place, model.get(p.bone).unwrap_or(&Placement::IDENTITY), &p.offset);
            if t != self.last[k] {
                if scene.set_transform(self.inst[k], &t).is_ok() {
                    self.last[k] = t;
                    st.moved += 1;
                } else {
                    st.failed += 1;
                }
            }
        }
        st
    }

    /// every instance out of the scene
    pub fn remove(self, scene: &mut Scene) -> Result<()> {
        let mut first = Ok(());
        for id in self.inst {
            if let Err(e) = scene.remove(id) {
                if first.is_ok() {
                    first = Err(e);
                }
            }
        }
        first
    }

    pub fn parts(&self) -> &[FigurePart] {
        &self.parts
    }

    /// the instance of each part (in the order of parts)
    pub fn instances(&self) -> &[InstanceId] {
        &self.inst
    }
}
