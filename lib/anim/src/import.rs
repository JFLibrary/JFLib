// import -- skeletons and clips from a glTF file (lib/gltf's Document):
//
//   Rig::from_skin(doc, skin)   the skin's joints and the nodes between a joint and the joint above it, each node's
//                               local transform as the bone's rest (gltf::decompose, a shear dropped)
//   Rig::from_node(doc, node)   a node and every node below it (a figure of rigid parts without a skin)
//   rig.clip(doc, animation)    the animation's channels on the rig's nodes as tracks (times and values from f32,
//                               glTF's interpolation); morph weights and channels on other nodes are left out
//
// Bones come in the order parents first, roots by node index, children in the file's order.  The model space of the
// skeleton is the space of the root bones' parent node: Rig::base is that node's world transform (the identity for
// roots of the scene), so a model placement times base is the node's world matrix.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::clip::{Clip, Interp, Path, Track};
use crate::skeleton::{Bone, Skeleton};
use crate::xform::Transform;
use crate::Error;

/// a skeleton made from nodes of a glTF document
#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    pub skeleton: Skeleton,
    /// the node of each bone
    pub nodes: Vec<usize>,
    /// the world transform of the root bones' parent node (the identity when they are roots of the scene)
    pub base: Transform,
}

impl Rig {
    /// the bones of a skin: its joints and the nodes between each joint and the nearest joint above it -> Err when
    /// there is no such skin, or the root joints hang under different nodes
    pub fn from_skin(doc: &gltf::Document, skin: usize) -> Result<Rig, Error> {
        let Some(s) = doc.skins.get(skin) else { return Err(Error::Gltf(format!("no skin {skin}"))) };
        let n = doc.nodes.len();
        let mut is_joint = vec![false; n];
        for &j in &s.joints {
            if j < n {
                is_joint[j] = true;
            }
        }
        // the nodes between a joint and the joint above it (none above: the joint is a root bone)
        let mut member = is_joint.clone();
        for &j in &s.joints {
            let mut path = Vec::new();
            let mut at = doc.nodes.get(j).and_then(|x| x.parent);
            while let Some(p) = at {
                if is_joint[p] {
                    for &q in &path {
                        member[q] = true;
                    }
                    break;
                }
                path.push(p);
                at = doc.nodes[p].parent;
            }
        }
        Rig::of_members(doc, &member)
    }

    /// a node and every node below it -> Err when there is no such node
    pub fn from_node(doc: &gltf::Document, node: usize) -> Result<Rig, Error> {
        if node >= doc.nodes.len() {
            return Err(Error::Gltf(format!("no node {node}")));
        }
        let mut member = vec![false; doc.nodes.len()];
        let mut stack = vec![node];
        while let Some(i) = stack.pop() {
            if core::mem::replace(&mut member[i], true) {
                continue;
            }
            stack.extend(doc.nodes[i].children.iter().copied().filter(|&c| c < member.len()));
        }
        Rig::of_members(doc, &member)
    }

    fn of_members(doc: &gltf::Document, member: &[bool]) -> Result<Rig, Error> {
        let nodes = &doc.nodes;
        // a member's parent bone: its parent when that is a member (the members are closed upward to the nearest joint)
        let parent_member = |i: usize| nodes[i].parent.filter(|&p| member[p]);
        let roots: Vec<usize> = (0..nodes.len()).filter(|&i| member[i] && parent_member(i).is_none()).collect();
        let base_node = roots.first().and_then(|&r| nodes[r].parent);
        if roots.iter().any(|&r| nodes[r].parent != base_node) {
            return Err(Error::Gltf(format!("the root joints hang under different nodes")));
        }
        let mut order = Vec::new();
        let mut bone_of = vec![usize::MAX; nodes.len()];
        let mut stack: Vec<usize> = roots.iter().rev().copied().collect();
        while let Some(i) = stack.pop() {
            if bone_of[i] != usize::MAX {
                continue;
            }
            bone_of[i] = order.len();
            order.push(i);
            stack.extend(nodes[i].children.iter().rev().copied().filter(|&c| c < member.len() && member[c]));
        }
        let mut bones = Vec::with_capacity(order.len());
        for &i in &order {
            let parent = parent_member(i).map(|p| bone_of[p]);
            bones.push(Bone { name: nodes[i].name.clone(), parent, rest: Transform::from_matrix(&nodes[i].local) });
        }
        let base = base_node.map_or(Transform::IDENTITY, |b| Transform::from_matrix(&nodes[b].world));
        Ok(Rig { skeleton: Skeleton::new(bones)?, nodes: order, base })
    }

    /// the bone of a node
    pub fn bone_of(&self, node: usize) -> Option<usize> {
        self.nodes.iter().position(|&n| n == node)
    }

    /// an animation of the document as a clip of this rig (duration: the animation's) -> the clip and the number of
    /// channels left out (morph weights, nodes that are no bone, channels without a node).  Err when there is no such
    /// animation
    pub fn clip(&self, doc: &gltf::Document, animation: usize) -> Result<(Clip, usize), Error> {
        let Some(a) = doc.animations.get(animation) else { return Err(Error::Gltf(format!("no animation {animation}"))) };
        let mut tracks = Vec::new();
        let mut left = 0;
        for ch in &a.channels {
            let (Some(bone), Some(s)) = (ch.node.and_then(|n| self.bone_of(n)), a.samplers.get(ch.sampler)) else {
                left += 1;
                continue;
            };
            let path = match ch.path {
                gltf::AnimPath::Translation => Path::Translation,
                gltf::AnimPath::Rotation => Path::Rotation,
                gltf::AnimPath::Scale => Path::Scale,
                _ => {
                    left += 1;
                    continue;
                }
            };
            let interp = match s.interpolation {
                gltf::Interpolation::Step => Interp::Step,
                gltf::Interpolation::Linear => Interp::Linear,
                gltf::Interpolation::CubicSpline => Interp::Cubic,
            };
            let times = s.times.iter().map(|&t| t as f64).collect();
            let values = s.values.iter().map(|&v| v as f64).collect();
            tracks.push(Track::new(bone, path, interp, times, values)?);
        }
        let name = if a.name.is_empty() { format!("animation {animation}") } else { a.name.clone() };
        Ok((Clip::new(&name, a.duration() as f64, tracks)?, left))
    }
}
