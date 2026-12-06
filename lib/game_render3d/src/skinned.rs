// skinned -- (GAME2 wave 2a, G7i) skinned figures: lib/anim's skeleton drives render3d's skinning on the GPU.  Each part of a
// figure (a skinned mesh with a material, e.g. one per material of a glTF skin's mesh) gets a posed mesh of its own and one
// instance; each frame the bones' model placements times the skin's inverse bind matrices are the joints of every part
// (Scene::set_joints), and the instances follow the figure's place.  Beside Figure (figure.rs), the figures of rigid parts,
// which stay for things with joints that do not bend (wheels, doors, clockwork, tools).
//
//   SkinnedPart            a skinned mesh (Renderer::add_skinned_mesh, render3d::gltf::SkinnedNode::parts) and its material
//   joint_palette          the joints from model placements: per joint of the skin the 4 x 4 product model[bone] * inverse
//                          bind (column-major, glTF's), as the three rows render3d takes; a joint without a bone: its inverse
//                          bind matrix alone
//   skin_bones             per joint of a glTF skin the bone of an anim::Rig made from it (Rig::from_skin)
//   SkinnedFigure::add     a posed mesh and an instance per part at `place`, posed by `model`; update(scene, place, model) sets
//                          the joints and moves the instances; remove(renderer, scene) takes both away
//
// The model space is the skeleton's (anim::Skeleton::model); `place` puts it in the world, so for a glTF rig it is the
// figure's place times Rig::base.  The palette is made in f64 (+ - * only, the same bits on every target) and rounded to f32
// once; large coordinates stay in the instances' transforms.

use alloc::vec;
use alloc::vec::Vec;

use anim::Transform as Placement;
use gpu::{GpuError, Result};
use render3d::{Instance, InstanceId, MaterialId, MeshId, Renderer, Scene};

/// a part of a skinned figure: a skinned mesh and its material
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkinnedPart {
    /// a skinned mesh of the renderer (the figure makes a posed mesh of it)
    pub mesh: MeshId,
    pub material: MaterialId,
}

/// a 4 x 4 product a * b, column-major
fn mat_mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut m = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            m[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
        }
    }
    m
}

/// the joints from model placements: out[j] = model[bones[j]] * inverse_bind[j] as three rows of f32 (a bone beyond `model`
/// or usize::MAX: the inverse bind matrix alone, a missing inverse bind matrix: the identity).  Joints of `out` beyond
/// `bones`: the identity
pub fn joint_palette(model: &[Placement], bones: &[usize], inverse_bind: &[[f64; 16]], out: &mut [[f32; 12]]) {
    const IDENTITY: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    for (j, o) in out.iter_mut().enumerate() {
        let ib = inverse_bind.get(j).unwrap_or(&IDENTITY);
        let m = match bones.get(j).and_then(|&b| model.get(b)) {
            Some(p) => mat_mul(&p.to_matrix(), ib),
            None if j < bones.len() => *ib,
            None => IDENTITY,
        };
        *o = [m[0] as f32, m[4] as f32, m[8] as f32, m[12] as f32, m[1] as f32, m[5] as f32, m[9] as f32, m[13] as f32, m[2] as f32, m[6] as f32, m[10] as f32,
              m[14] as f32];
    }
}

/// per joint of a glTF skin the bone of a rig made from it (anim::Rig::from_skin): usize::MAX where the rig has no bone for
/// the joint's node
pub fn skin_bones(rig: &anim::Rig, skin: &gltf::Skin) -> Vec<usize> {
    skin.joints.iter().map(|&n| rig.bone_of(n).unwrap_or(usize::MAX)).collect()
}

/// a skinned figure as posed meshes and instances of one scene
#[derive(Clone, Debug)]
pub struct SkinnedFigure {
    parts: Vec<SkinnedPart>,
    posed: Vec<MeshId>,
    inst: Vec<InstanceId>,
    /// per part the joints of its skinned mesh
    counts: Vec<usize>,
    bones: Vec<usize>,
    inverse_bind: Vec<[f64; 16]>,
    palette: Vec<[f32; 12]>,
    /// the transform written last
    last: render3d::Transform,
}

impl SkinnedFigure {
    /// a posed mesh of each part's skinned mesh and an instance of it in `scene` at `place` (a game Transform: the skeleton's
    /// model space in the world), posed by the bones' model placements `model`; `bones` and `inverse_bind` per joint of the
    /// skin (skin_bones; gltf::Skin::inverse_bind) -> the figure.  Invalid for a part whose mesh is not a skinned mesh of
    /// `renderer`; on an error what was made so far is taken away again
    pub fn add(renderer: &mut Renderer, scene: &mut Scene, parts: Vec<SkinnedPart>, bones: Vec<usize>, inverse_bind: Vec<[f64; 16]>, place: &game::Transform,
               model: &[Placement]) -> Result<SkinnedFigure> {
        let mut counts = Vec::with_capacity(parts.len());
        for p in &parts {
            match renderer.skin_info(p.mesh) {
                Some(s) if !s.posed => counts.push(s.joint_count as usize),
                _ => return Err(GpuError::Invalid("SkinnedFigure::add: a part's mesh is not a skinned mesh (Renderer::add_skinned_mesh)")),
            }
        }
        let most = counts.iter().copied().max().unwrap_or(0);
        let last = crate::transform(place);
        let mut f = SkinnedFigure { parts, posed: Vec::new(), inst: Vec::new(), counts, bones, inverse_bind, palette: vec![[0.0; 12]; most], last };
        joint_palette(model, &f.bones, &f.inverse_bind, &mut f.palette);
        for k in 0..f.parts.len() {
            let made = renderer.add_posed_mesh(f.parts[k].mesh).and_then(|m| {
                f.posed.push(m);
                scene.add(Instance { mesh: m, material: f.parts[k].material, transform: last })
            });
            let made = made.and_then(|id| {
                f.inst.push(id);
                scene.set_joints(id, &f.palette[..f.counts[k]])
            });
            if let Err(e) = made {
                let _ = f.remove(renderer, scene);
                return Err(e);
            }
        }
        Ok(f)
    }

    /// the joints for `model` set on every part (Scene::set_joints, with the next prepare), the instances moved when `place`
    /// changed.  Invalid when the scene refuses a transform (not finite) or the joints (not finite)
    pub fn update(&mut self, scene: &mut Scene, place: &game::Transform, model: &[Placement]) -> Result<()> {
        joint_palette(model, &self.bones, &self.inverse_bind, &mut self.palette);
        let t = crate::transform(place);
        let moved = t != self.last;
        for k in 0..self.inst.len() {
            if moved {
                scene.set_transform(self.inst[k], &t)?;
            }
            scene.set_joints(self.inst[k], &self.palette[..self.counts[k]])?;
        }
        self.last = t;
        Ok(())
    }

    /// the instances out of the scene, the posed meshes out of the renderer (the first error, after trying all)
    pub fn remove(self, renderer: &mut Renderer, scene: &mut Scene) -> Result<()> {
        let mut first = Ok(());
        for id in &self.inst {
            if let Err(e) = scene.remove(*id) {
                first = first.and(Err(e));
            }
        }
        for m in &self.posed {
            if let Err(e) = renderer.remove_mesh(*m) {
                first = first.and(Err(e));
            }
        }
        first
    }

    pub fn parts(&self) -> &[SkinnedPart] {
        &self.parts
    }

    /// the posed mesh of each part (in the order of parts)
    pub fn posed_meshes(&self) -> &[MeshId] {
        &self.posed
    }

    /// the instance of each part (in the order of parts)
    pub fn instances(&self) -> &[InstanceId] {
        &self.inst
    }

    /// the joints update set last (as many as the largest part's skin has)
    pub fn palette(&self) -> &[[f32; 12]] {
        &self.palette
    }
}
