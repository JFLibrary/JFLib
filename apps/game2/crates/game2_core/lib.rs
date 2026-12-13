// game2_core -- game 2's logic without a GPU (docs/GAME2.md, "Aufbau"): the places of the town the game uses, the figure's
// gait, the story's content, the state and its tick, saving and loading, a scripted play with its checksum.  A tick is a
// pure function of the state and the tick's input at 60 Hz, deterministic like lib/game and lib/physics (S5: a server
// could run it later); it never names render3d or gpu.
//
//   daten      the subset of JFScript the game reads itself (orte.jfs, gang.jfs: `let NAME = VALUE`, data only)
//   fahrer     the figure at the wheel (S18): the seated poses of fahrer.jfs per turn of the steering wheel as a clip
//   orte       the places in the market quarter: start, the workshop's frame, room, corridor and door, the car's place,
//              the people, the bounds
//   gang       standing, walking and running as lib/anim clips from gang.jfs, blended by speed, the feet on the ground
//   inhalt     items, quests, dialogs and the use rules of the workshop from their text files (lib/game's story)
//   kamera     the camera over the shoulder (S14): the pivot right of the head, free look, the spring arm against
//              walls, the swing back behind the car
//   welt       the static world in the Simulation: the cells' collision without the door's leaves, the furniture,
//              the bounds; a replica of the market around the workshop for tests without the baked world
//   spiel      Spiel: the figure, the camera, the door, the car, the people, the things to use, the story, the
//              dialog, the HUD's texts; tick(&Eingabe)
//   speicher   a saved game as bytes (lib/game's save)
//   ablauf     a scripted play (steps -> each tick's input), the checksum
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

/// a scripted play and its checksum
pub mod ablauf;
/// the data files' subset of JFScript
pub mod daten;
/// the figure at the wheel
pub mod fahrer;
/// the figure's gait
pub mod gang;
/// the story's content
pub mod inhalt;
/// the camera over the shoulder
pub mod kamera;
/// the places in the town
pub mod orte;
/// saved games
pub mod speicher;
/// the game's state and tick
pub mod spiel;
/// the static world
pub mod welt;

/// the game's working name (docs/GAME2.md: the user picks the real one)
pub const NAME: &str = "Spiel 2";
