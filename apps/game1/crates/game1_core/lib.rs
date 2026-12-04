// game1_core -- game 1's logic without a GPU, shared by the client (apps/game1) and the server (apps/game1-server):
// the rules, the baked map, the movement behind game::net's Movement (lib/physics' CharacterController and the
// weapons' timing), the room (game::net's RoomSim: free-for-all or two teams in rounds, four weapons, hitscan with lag
// compensation, flying shells), the bots, and on the desktop the server's loop on real sockets.  It never names render3d or gpu: the server
// stays a static Linux program without libc (docs/GAME1.md, "Crates").
//
//   rules      the numbers: tick, buttons, weapons, damage, health, the replicated entities, the protocol id
//   map        the .g1m format (models and maps baked from JFScript by modeltool), Map with its physics world
//   guns       Guns: the four weapons as a part of the predicted state; the Streuer's pellets
//   movement   MoveState, Mover (Movement; step_among: among the other figures)
//   crowd      the figures as capsules of a physics world, so that they block each other; a free place beside an
//              occupied spawn point
//   shell      Shell: the Werfer's shells, their way through a tick, the burst's damage
//   round      the room's state as the snapshots carry it (mode, map, phase, schedule, scores), the creator's choice,
//              the maps of a room, what a client follows of it (the map of each tick, standing still)
//   sim        Match (RoomSim), Figure, Event
//   nav        the bots' ways: way points, links of a kind (walk, stairs, ramp, drop), high places, shortest ways
//   bot        Brain: a server-side player with a difficulty (Skill::of)
//   host       the server on a netchan::Server (Windows, Linux, Apple)
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

/// server-side bots
pub mod bot;
/// the figures as bodies of a world: they block each other
pub mod crowd;
/// the weapons of a figure
pub mod guns;
/// the server on real sockets
#[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
pub mod host;
/// the baked maps and models
pub mod map;
/// a figure's movement and weapon
pub mod movement;
/// the bots' ways over a map
pub mod nav;
/// game 1's numbers
pub mod rules;
/// the rounds: the room's state, the creator's choice, the maps of a room
pub mod round;
/// the Werfer's shells
pub mod shell;
/// a room: free-for-all or two teams, in rounds, with four weapons
pub mod sim;
