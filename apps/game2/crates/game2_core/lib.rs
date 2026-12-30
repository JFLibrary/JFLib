// game2_core -- game 2's logic without a GPU (docs/GAME2.md, "Aufbau"): the places of the town the game uses, the figure's
// gait, the story's content, the state and its tick, saving and loading, a scripted play with its checksum.  A tick is a
// pure function of the state and the tick's input at 60 Hz, deterministic like lib/game and lib/physics (S5: a server
// could run it later); it never names render3d or gpu.
//
//   daten      the subset of JFScript the game reads itself (orte.jfs, gang.jfs: `let NAME = VALUE`, data only)
//   fahrer     the figure at the wheel (S18): the seated poses of fahrer.jfs per turn of the steering wheel as a clip
//   orte       the places in the market quarter: start, the workshop's frame, room, corridor and door, the car's place,
//              the people, the bounds
//   gelaende   (the terrain wave) how high the ground lies at (x, z): the grids of gelaende_daten.jfs, the river's surface, the railway's line
//   gang       standing, walking and running as lib/anim clips from gang.jfs, blended by speed, the feet on the ground
//   inhalt     items, quests, dialogs and the use rules of the workshop from their text files (lib/game's story)
//   kamera     the camera over the shoulder (S14): the pivot right of the head, free look, the spring arm against
//              walls, the swing back behind the car
//   welt       the static world in the Simulation: the cells' collision without the door's leaves, the furniture,
//              the bounds; a replica of the market around the workshop for tests without the baked world
//   spiel      Spiel: the figure, the camera, the door, the car, the people, the things to use, the story, the
//              dialog, the HUD's texts; tick(&Eingabe)
//   umfeld     (wave 5) what the parts of the town's life see of each other, and their sounds
//   weg        (wave 5) a line on the ground by its length: the tram's rails, the lanes
//   netz       (wave 5) the roads: lanes, junctions, the ways through them
//   leben      (wave 5) the town's life: verkehr (the roads), bahn (the tram), passanten (the people)
//   wege       (wave 5) the people's ways: pavements, crossings, lanes, squares as a graph, the places to go to
//   gesten     (wave 5) how the people of the town move: their walks and gestures as lib/anim clips, a pose from a state
//   reparatur  (wave 5) repairs at the workshop's bench, the customers; geraete their devices and data
//   schloss    (wave 5 part 2) castle Hohenkalm: its places, what the story's flags open there, its tower clock
//   container  (Munster) containers and flat racks; hakenlader the lorry that takes them up; aufsatz_speicher both in a save
//   speicher   a saved game as bytes (lib/game's save)
//   spectator  the pause menu's free camera: its flight, what is solid to it, the player set down where it is
//   ablauf     a scripted play (steps -> each tick's input), the checksum
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

/// a scripted play and its checksum
pub mod ablauf;
/// the tram
pub mod bahn;
/// the data files' subset of JFScript
pub mod daten;
/// (wave 5) the story's data; the six chapters; the train of the arrival
pub mod erzaehlung;
pub mod kapitel;
pub mod zerstoerung;
pub mod zug;
/// the figure at the wheel
pub mod fahrer;
/// (wave 5, part 2) the errands, the taxi rides, the way through the roads
pub mod fahrten;
pub mod griffe;
pub mod landstrasse;
pub mod schicht;
/// (the terrain wave) the valley round the town
pub mod tal;
pub mod taxi;
pub mod wegweiser;
/// the figure's gait
pub mod gang;
pub mod gelaende;
/// the devices on the bench, the customers
pub mod geraete;
/// the story's content
pub mod inhalt;
/// the camera over the shoulder
pub mod kamera;
/// the town's life
pub mod leben;
/// the places in the town
pub mod orte;
/// the roads the traffic drives on
pub mod munster;
/// the barracks of the training area
pub mod kaserne;
pub mod netz;
/// the people of the town
pub mod passanten;
/// repairs at the bench
pub mod reparatur;
/// (wave 5 part 2) castle Hohenkalm: its doors, its tower clock
pub mod schloss;
/// how the people of the town move
pub mod gesten;
/// saved games
pub mod speicher;
/// the game's state and tick
pub mod spiel;
/// what the parts of the town's life see of each other
pub mod umfeld;
/// the traffic on the roads
pub mod verkehr;
/// (Munster) the tanks: their kinds, one of them, what a shell does to it, all of them against each other, their crews
pub mod anhaenger;
pub mod arten;
pub mod glied;
pub mod bauart;
pub mod beschuss;
pub mod flug;
pub mod flugplatz;
pub mod jet;
pub mod faltbruecke;
/// (the region) solid ground between its two airfields: tiles round whatever moves
pub mod betreten;
pub mod land_boden;
pub mod land_technik;
/// (the region) the cars that were left behind: pushed, driven over
pub mod autos;
/// (the region) ... and driven: into any of them and off; the semi-trailer of one
pub mod gefahren;
pub mod auflieger;
pub mod land_spiel;
pub mod lichtung;
pub mod land_kaserne;
pub mod land_bahn;
pub mod fracht;
pub mod ladung;
pub mod kran;
pub mod drohnenflug;
pub mod drohnenkiste;
pub(crate) mod aufsatz_speicher;
mod aufsatz_kran;
pub mod container;
pub mod containerheber;
pub mod hakenlader;
pub mod zylinder;
pub mod abschleppen;
pub mod fallschirm;
pub mod fernglas;
/// (Munster) a scout car's observation head on its mast
pub mod mast;
pub mod fahrwerk;
/// (Munster) what the Pegasus finds: directions, finds, the desks
pub mod aufklaerung;
/// (Munster) the reconnaissance plane Pegasus: its cabin and its autopilot
pub mod pegasus;
/// (Munster) the flying radar E-3A: its cabin, its ears, its radar
pub mod awacs;
pub mod feuerauftrag;
pub mod gefecht;
/// (Munster, water) the river, the test ditch, the paved place on the bank; what water does to a body
pub mod fluss;
pub mod wasser;
/// (Munster, water) vehicles that wade, flood and sink; the player who swims
pub mod waten;
/// (Munster) the smoke that hides: the clouds of the smoke grenades, for the crews' eyes and for the picture
pub mod nebel;
pub mod handwaffen;
/// (military round 3) the infantry's range beside the fuel depot
pub mod schiessbahn;
/// (military wave 2) the player's weapons on foot
pub mod schuetze;
pub mod haltung;
pub mod panzer;
pub mod panzer_ki;
pub mod schleudersitz;
pub mod sicht;
pub mod soldat;
/// the free camera of the pause menu, the player fetched to where it is
pub mod spectator;
/// (the region) where one stands when the battle for a town begins
pub mod startplatz;
pub mod waffen;
/// (Munster, the model list) the shelter where the hand weapons and the gear lie
pub mod waffenausgabe;
/// (military wave 2) the player's launchers fire: their rounds, the Stinger's seeker, a target that flies over the range
pub mod werfer;
/// lines on the ground by their length
pub mod weg;
/// the people's ways
pub mod wege;
/// the static world
pub mod welt;
pub mod wurf;
/// (military round 3) the clearing line, the practice mines, the lane they lie on
pub mod minen;
pub mod schwimmen;
pub mod raeumbahn;
pub mod raeumschnur;
/// (Munster) the low-loader: its deck, its ramps, what is tied down on it, its winches
pub mod tieflader;
// (Munster, water) floating bridges: the links, the computer's crews that build them
pub mod schwimmbruecke;
pub mod brueckenbau;
/// (Munster) the ambulances: doors, stretcher, blue lights
pub mod sanitaet;
/// where a tick's time goes, for who measures it (docs/LEISTUNG_PLAN.md)
pub mod uhren;

/// the game's working name (docs/GAME2.md: the user picks the real one)
pub const NAME: &str = "Spiel 2";
