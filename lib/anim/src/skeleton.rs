// skeleton -- bones in an order where every parent comes before its children, each with a name and a rest
// placement; a Pose (one local placement per bone) and the model-space placements through the hierarchy

use alloc::string::String;
use alloc::vec::Vec;

use crate::xform::Transform;
use crate::Error;

/// the most bones a skeleton may have
pub const MAX_BONES: usize = 4096;

/// a bone: its name, its parent (an earlier bone; None: a root), its placement in the parent's space at rest
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub rest: Transform,
}

impl Bone {
    /// a bone with this name, parent and rest placement
    pub fn new(name: &str, parent: Option<usize>, rest: Transform) -> Bone {
        Bone { name: String::from(name), parent, rest }
    }
}

/// bones with every parent before its children (bone 0 is a root)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
    bones: Vec<Bone>,
}

/// one local placement per bone of a skeleton (in the parent's space)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    pub local: Vec<Transform>,
}

impl Pose {
    /// the skeleton's rest pose
    pub fn rest(sk: &Skeleton) -> Pose {
        Pose { local: sk.bones.iter().map(|b| b.rest).collect() }
    }

    /// bones in the pose
    pub fn len(&self) -> usize {
        self.local.len()
    }

    /// none
    pub fn is_empty(&self) -> bool {
        self.local.is_empty()
    }

    /// become a copy of `o` (keeps the allocation when the sizes match)
    pub fn copy_from(&mut self, o: &Pose) {
        self.local.clear();
        self.local.extend_from_slice(&o.local);
    }

    /// back to the skeleton's rest pose (keeps the allocation)
    pub fn set_rest(&mut self, sk: &Skeleton) {
        self.local.clear();
        self.local.extend(sk.bones.iter().map(|b| b.rest));
    }
}

impl Skeleton {
    /// the bones, each parent before its children -> Err when a parent is not an earlier bone, a rest placement is
    /// not finite or its rotation not of length 1 (within 1e-6), or there are more than MAX_BONES
    pub fn new(bones: Vec<Bone>) -> Result<Skeleton, Error> {
        if bones.len() > MAX_BONES {
            return Err(Error::Skeleton(alloc::format!("{} bones, at most {MAX_BONES}", bones.len())));
        }
        for (i, b) in bones.iter().enumerate() {
            if b.parent.is_some_and(|p| p >= i) {
                return Err(Error::Skeleton(alloc::format!("bone {i} ({}): its parent is not an earlier bone", b.name)));
            }
            if !b.rest.is_finite() {
                return Err(Error::Skeleton(alloc::format!("bone {i} ({}): a rest placement that is not finite", b.name)));
            }
            let l = crate::xform::len4(b.rest.rot);
            if !(l > 1.0 - 1e-6 && l < 1.0 + 1e-6) {
                return Err(Error::Skeleton(alloc::format!("bone {i} ({}): a rest rotation of length {l}", b.name)));
            }
        }
        Ok(Skeleton { bones })
    }

    /// bones
    pub fn len(&self) -> usize {
        self.bones.len()
    }

    /// none
    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    /// all bones in order
    pub fn bones(&self) -> &[Bone] {
        &self.bones
    }

    /// bone i
    pub fn bone(&self, i: usize) -> Option<&Bone> {
        self.bones.get(i)
    }

    /// the first bone of this name
    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    /// bone i's parent
    pub fn parent(&self, i: usize) -> Option<usize> {
        self.bones.get(i).and_then(|b| b.parent)
    }

    /// `a` is `b` or one of its ancestors
    pub fn is_ancestor(&self, a: usize, b: usize) -> bool {
        let mut at = Some(b);
        while let Some(i) = at {
            if i == a {
                return true;
            }
            if i < a {
                return false; // (parents come first: an ancestor of i has a smaller index)
            }
            at = self.parent(i);
        }
        false
    }

    /// the rest pose
    pub fn rest_pose(&self) -> Pose {
        Pose::rest(self)
    }

    /// the model-space placement of every bone for `pose` (a bone the pose lacks stands at rest): each the
    /// parent's model placement times its local one.  `out` keeps its allocation
    pub fn model(&self, pose: &Pose, out: &mut Vec<Transform>) {
        out.clear();
        for (i, b) in self.bones.iter().enumerate() {
            let l = pose.local.get(i).copied().unwrap_or(b.rest);
            let m = match b.parent {
                Some(p) => out[p].mul(&l),
                None => l,
            };
            out.push(m);
        }
    }

    /// the model placements of bone `from` and every bone after it again, from `pose` (the bones before keep theirs):
    /// after a change of the local placements of `from` and its descendants (IK)
    pub fn model_from(&self, pose: &Pose, from: usize, out: &mut [Transform]) {
        for i in from..self.bones.len().min(out.len()) {
            let b = &self.bones[i];
            let l = pose.local.get(i).copied().unwrap_or(b.rest);
            out[i] = match b.parent {
                Some(p) => out[p].mul(&l),
                None => l,
            };
        }
    }
}
