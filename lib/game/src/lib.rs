// game -- the core of the game engine (docs/GAME.md, G7b): a world of entities and components, a fixed
// tick, input actions, camera controllers; without a GPU, so a game's server runs it headless
//
//   World          entities with a generation (stale ids are refused), components in dense columns per
//                  type (SparseSet: sparse sets, versions of every change), spawn_with / despawn /
//                  insert / remove / get / get_mut / column / pair_mut; begin_tick settles the poses
//   Pose           where an entity is (Transform: f64 position, rotation, scale), now and at the start of
//                  the tick: a frame shows interpolate(alpha)
//   FixedTick      the fixed rate (60 Hz unless set), an exact accumulator over time from outside, a cap
//                  on catch-up steps, alpha; Systems (functions in a fixed order), Game (all of it)
//   Input          ActionMap (Button, Axis, Motion actions bound to keys by their place, mouse buttons,
//                  the wheel, the raw motion), MouseSettings (sensitivity, inversion, a factor per
//                  platform), the pointer lock's click and end; store / load in a settings file (base::Ini)
//   camera         FirstPerson, Follow (an orbit, pulled in front of walls through lib/physics), FreeFly;
//                  View (eye, forward, up)
//   assets         (G7b part 2) Assets<T>: files through the VFS decoded in the background (plat's blocking
//                  pool, or a budget per frame), Handle<T> with a state (Loading, Ready, Failed), counted
//                  references, unloading; the kinds are types (Asset::decode; glTF and images in game_render3d)
//   audio          (G7b part 2) SpatialAudio over plat::audio's mixer: a listener (the camera's View), Emitter
//                  components and sounds at points, the gain by distance (Attenuation), the pan by direction
//   interact       (game 2 wave 3c) Usable components, pick: what lies under the gaze within reach, not hidden by
//                  lib/physics' bodies; the hint's data, the press as a UseEvent
//   story          (game 2 wave 3c) flags, counters, money (Wallet, integer Pfennig), an inventory, quests: plain
//                  data in a stable order (State); conditions and effects as text (Cond, Effects); dialogs, quests
//                  and items from text files; a DialogRunner; validations for content tests
//   cutscene       (game 2 wave 3c) Timeline from a text file: camera keys with ease, figure paths, subtitles,
//                  letterbox bars, effects at ticks; sampled per tick, skippable (TimelinePlayer)
//   save           (game 2 wave 3c) a saved game as bytes: header, sections, CRC-32, migration; SaveId and
//                  Persist for the World's components the app chooses
//   worldstate     (GAME2 before wave 5, S33) what the files of such a world are, what a new bake of it changed: a running game
//                  takes it over without loading all again
//   cells          (GAME2 wave 3a) a large world in square cells (Grid, CellId) loaded around focus points and dropped
//                  behind them (Streamer: radii with hysteresis, nearest first, a budget per update, decoded on Assets),
//                  their static colliders in a physics::World (CellColliders), the drawing origin that follows the
//                  camera in whole steps (Origin, Rebase); cellfile: the cell files and the world's pack
//
// render3d is not a dependency: the bridge that puts entities with a mesh into a render3d scene is the
// crate game_render3d.  Everything here is deterministic: no unordered containers, no threads, no clock
// of its own (time comes from outside), floats only through + - * / and lib/physics' math (its correctly
// rounded square root, rt's portable sin and cos).  The one exception is assets: with Loading::Background
// an asset becomes Ready when its thread is done (what a frame shows, never what the simulation computes).
// docs/GAMECORE.md describes the design and the tests (apps/gametest).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

/// (G7b part 2) files decoded in the background behind handles: states, references, unloading
pub mod assets;
/// (G7b part 2) spatial audio: a listener, emitters, attenuation by distance, pan by direction
pub mod audio;
/// camera controllers: first person, follow, free fly
pub mod camera;
/// (GAME2 wave 3a) the files of a streamed world: a cell's meshes, instances and colliders; the pack of materials,
/// textures and cells
pub mod cellfile;
mod cellgrid;
/// (GAME2 wave 3a) a large world in cells loaded around focus points, the drawing origin that follows the camera
pub mod cells;
/// (game 2) timelines for cutscenes: camera, figure paths, subtitles, letterbox bars, effects; skippable
pub mod cutscene;
/// actions, bindings, mouse settings, the pointer lock's click and end
pub mod input;
/// (game 2) using things: what lies under the gaze within reach, the hint, the press
pub mod interact;
/// the netcode: server, client, prediction, snapshots, lag compensation, rooms (docs/NETCODE.md)
pub mod net;
mod pose;
/// (game 2) a saved game as bytes: a versioned container with a checksum, sections, the World's components
pub mod save;
mod sparse;
/// (game 2) flags, counters, money, inventory, quests; conditions, effects, dialogs and quests from text files
pub mod story;
mod tick;
mod world;
/// (GAME2 before wave 5, S33) what the files of a streamed world are and what a new bake of it changed
pub mod worldstate;

pub use assets::{Asset, AssetId, Assets, Handle, Loading};
pub use audio::{Attenuation, Emitter, SpatialAudio};
pub use camera::{FirstPerson, Follow, FreeFly, View};
pub use cellfile::{CellData, Pack};
pub use cells::{Cell, CellColliders, CellEvent, CellId, CellState, Grid, Origin, Rebase, StaticBodies, StreamParams, Streamer};
pub use cutscene::{Timeline, TimelinePlayer};
pub use input::{ActionId, ActionKind, ActionMap, ActionState, Bind, Device, Input, MouseSettings, PadSettings, Source, TickInput};
pub use interact::{Gaze, Usable, UseEvent, UseTarget};
pub use pose::{Pose, Transform, nlerp};
pub use save::{SaveBuilder, SaveError, SaveFile, SaveId};
pub use sparse::{Mut, SparseSet};
pub use story::{Cond, Dialog, DialogRunner, Effects, Story};
pub use tick::{DEFAULT_MAX_STEPS, DEFAULT_RATE, FixedTick, Game, Step, System, Systems};
pub use world::{Bundle, Entities, Entity, World};

/// the vector and rotation types positions and turns are made of (lib/physics')
pub use physics::{Quat, Vec3};
