// anim -- skeletal animation for games (docs/ANIM.md; G7i for game 2): the CPU side, without a GPU, the same bits on
// every target
//
//   Transform      a bone's placement: translation, rotation, scale per axis (glTF's T * R * S); nlerp, slerp,
//                  yaw, from_yaw (xform.rs)
//   Skeleton       bones (name, parent before child, rest placement); Pose: one local placement per bone;
//                  Skeleton::model: the placements in model space through the hierarchy
//   Clip           tracks of a bone's translation, rotation or scale (Track: step, linear with slerp, glTF's cubic
//                  spline), sampled looping or clamped; events at clip times (ClipEvent: footsteps); root motion
//                  (RootMotion: the root's way on the ground and its turn about +Y between two clip times, also
//                  across loops)
//   blend          two poses by a weight, many by weights, per-bone masks (Mask: the upper body), an additive layer
//                  (additive_delta, add_layer), BlendSpace1D (clips at values of a parameter: idle, walk, run)
//   Machine        states (a clip or a blend space), transitions on conditions with a fade, Events (clip events,
//                  states entered); Runtime: one figure's playback, step and pose allocate nothing
//   ik             two_bone (a leg on uneven ground, an arm reaching: the end on a target, the knee toward a pole;
//                  beyond reach stretched toward it), look_at with limits on yaw and pitch, look_chain, align
//   Rig            a skeleton from a glTF skin or node tree, clips from its animations (import.rs)
//
// Deterministic: only + - * / and lib/physics' math (its correctly rounded square root, rt's portable sin, cos and
// atan2), no fused multiply-add, no unordered containers, no clock, no threads: apps/animtest's checksum is the same
// on Windows, Linux, macOS and in the browser.  The vectors and rotations are lib/physics' (Vec3, Quat), as lib/game
// uses them: a figure's pose, its body and its entity share one kind of number.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::String;

/// blending poses: weights, masks, additive layers, 1D blend spaces
pub mod blend;
mod clip;
/// inverse kinematics: two-bone chains with a pole, look-at with limits, aligning an axis
pub mod ik;
mod import;
mod machine;
mod skeleton;
mod xform;

pub use blend::{BlendSpace1D, Mask};
pub use clip::{Clip, ClipEvent, Interp, MAX_EVENT_ROUNDS, Path, RootMotion, Track, Wrap};
pub use import::Rig;
pub use machine::{Cond, Event, Machine, Motion, Runtime, State, Transition};
pub use skeleton::{Bone, MAX_BONES, Pose, Skeleton};
pub use xform::{Transform, floor, from_yaw, nlerp, slerp, turn_y, wrap_angle, yaw};

/// the vector and rotation types placements are made of (lib/physics')
pub use physics::{Quat, Vec3};

/// what went wrong; the text says where
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// bones out of order, a rest placement that is not finite, too many bones
    Skeleton(String),
    /// keys that are not finite or do not increase, values that do not fit, a key beyond the duration
    Clip(String),
    /// a state, parameter or duration of a state machine or a blend space that is not there or not valid
    Machine(String),
    /// bones that are not the chain asked for, a target that is not finite
    Ik(String),
    /// a skin, node or animation the document does not have, joints under different roots
    Gltf(String),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Error::Skeleton(s) => write!(f, "anim: skeleton: {s}"),
            Error::Clip(s) => write!(f, "anim: clip: {s}"),
            Error::Machine(s) => write!(f, "anim: state machine: {s}"),
            Error::Ik(s) => write!(f, "anim: IK: {s}"),
            Error::Gltf(s) => write!(f, "anim: glTF: {s}"),
        }
    }
}
