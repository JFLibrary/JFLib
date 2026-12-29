# jflib-anim

Skeletal animation for games, part of [JFLib](https://jflib.org): the CPU side of moving figures,
with the same bits on every platform. A skeleton is a list of bones, each after its parent, with a
name and a rest placement; a pose gives every bone its local placement, and the skeleton turns it
into model space through the hierarchy. Clips hold keys of a bone's translation, rotation and scale
with step, linear or cubic-spline interpolation exactly as glTF defines them, sampled looping or
clamped, with events at clip times for footsteps. Poses blend by a weight or by many weights, per
bone through a mask (the upper body waves while the legs walk), and as additive layers; a 1D blend
space mixes clips by a parameter such as the speed and keeps them in step. A state machine plays
clips and blend spaces, fades between them when conditions on its parameters hold, and reports
events. Root motion tells the game how far a clip moved the figure and how much it turned it, also
across loops. Two-bone IK puts a foot on uneven ground or a hand on a target with the knee or elbow
toward a pole; look-at turns a head toward a point within limits. Skeletons and clips also come
from glTF files (`jflib-gltf` reads their skins and animations). It is plain Rust, without the
standard library and without a line of `unsafe` code.

## How it is used

```rust
use jflib::anim::{Bone, BlendSpace1D, Clip, Cond, Machine, State, Skeleton, Transform, Transition, Vec3, Wrap};

// a skeleton: every parent before its children
let skeleton = Skeleton::new(vec![
    Bone::new("root", None, Transform::IDENTITY),
    Bone::new("pelvis", Some(0), Transform::at(Vec3::new(0.0, 0.95, 0.0))),
    // ...
])?;
let clips: Vec<Clip> = vec![idle, walk, run];          // made from tracks, or Rig::clip from a glTF file

// idle, and walk / run blended by the speed (parameter 0)
let moving = BlendSpace1D::new(vec![(1.4, 1), (4.0, 2)])?;
let machine = Machine::new(
    vec![State::clip("idle", 0, Wrap::Loop, 1.0), State::blend("move", moving, 0)],
    vec![Transition::new(Some(0), 1, &[Cond::Above(0, 0.05)], 0.3), Transition::new(Some(1), 0, &[Cond::Below(0, 0.05)], 0.3)],
    0,
    1,
)?;

// per figure: its playback; per tick: step (events, root motion), pose, model space
let mut runtime = machine.runtime(&skeleton);
let (mut pose, mut model, mut events) = (skeleton.rest_pose(), Vec::new(), Vec::new());
let motion = machine.step(&mut runtime, &skeleton, &clips, &[speed], dt, &mut events);
(position, heading) = motion.apply(position, heading);
machine.pose(&mut runtime, &skeleton, &clips, &mut pose);
skeleton.model(&pose, &mut model);                     // a placement per bone: move the parts' instances
```

Nothing in a step or a pose allocates once the poses have their size, so a hundred figures cost a
few hundred microseconds a frame.

## The same bits everywhere

Only `+ - * /` and correctly rounded square roots on `f64` (never a fused multiply-add), `sin`,
`cos` and `atan2` from JFLib's own portable math, no unordered containers, no clock and no threads:
the same calls give the same poses on Windows, Linux, macOS and in the browser, which the checksum
of `apps/animtest` shows. A game's simulation can drive its figures by root motion and stay in step
on every machine. The vectors and rotations are those of `jflib-physics`, which the game core uses
too.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::anim`. All of JFLib's crates share one
version and are released together. It runs on every platform JFLib supports.

## What's new in 0.3.0

This crate is new: skeletal animation without a GPU, with the same bits on every target. Skeletons
and poses, clips with events and root motion, blending with masks and layers, and two-bone inverse
kinematics. `gltf` reads what it plays, `render3d` draws it. Everything is in the
[changelog](https://docs.rs/crate/jflib-anim/latest/source/CHANGELOG.md).

## Documentation

- [JFLib's guide](https://docs.rs/jflib/latest/jflib/guide/index.html): how an app is written
- [API reference](https://github.com/JFLibrary/JFLib/blob/main/docs/API.md#anim): every public
  item of `anim`, also on [docs.rs](https://docs.rs/jflib-anim)
- [ANIM.md](https://github.com/JFLibrary/JFLib/blob/main/docs/ANIM.md) (in German): the design and
  its reasons, the tests and checksums, the measurements

## License

MIT or Apache-2.0, at your choice.
