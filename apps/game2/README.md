# Spiel 2 (game2)

The second game of the JFLib game engine ([docs/GAME.md](../../docs/GAME.md); the game's own document:
[docs/GAME2.md](../../docs/GAME2.md)): an invented small town in the summer of 1912, in the third person, in style 1
("stilisiert-detailliert"). "Spiel 2" and `game2` are working names; the user picks the real name later. Wave 4a is the first
playable part: the market quarter of town 2 (wave 4c: built from GameCAD's plan "Entwurf 2", the style sample at the market's
south corner on the Hafnergasse) streamed in cells (wave 3a), the figure of the style sample walking and
running (skinned on the GPU, its gait from key poses that modeltool's motion check passes), the great-uncle's workshop behind the
clock maker's shop door (the door opens, the figure walks in; the room is furnished as a clock maker's workshop of 1912), a
dialog with the creditor about the debts, a coachman's pocket watch to repair as a quest with steps (take it, open it at the
bench, a mainspring from the drawers, fit it, return it: 3,50 Mark), money in Pfennig shown as Mark ("12,00 M"), a small
inventory, saving and loading, the uncle's old car (parked in the Hafnergasse beside the workshop) to drive onto the square, a
HUD and a pause menu. The game starts at the tram stop "Markt", the coachman waits by the market fountain, the creditor in
front of the house next to the workshop. German, English as the second language (`--lang en`). Since wave 5 the town can be heard (every sound computed, no recordings), and the workshop earns
money: devices are repaired by hand at its bench, part by part, and customers bring new ones.

## Run

```sh
python build_rs.py app modeltool                 # once: modeltool bakes the world
python apps/game2/tools/welt.py --release        # the world into build/game2-welt (deterministic; checks orte.jfs against the plan first;
                                                 # (S33) builds modeltool itself and bakes only what changed)
python build_rs.py app game2
build/win/game2.exe                              # the window (build/win/game2-welt links to the bake)
build/win/game2.exe --abend --lang en            # the evening light, the English texts
build/win/game2.exe --check                      # every test group without a window
build/win/game2.exe --sums                       # the checksums of the scripted play
build/win/game2.exe --bilder DIR [--res WxH]     # pictures of the scripted play offscreen, morning and evening
build/win/game2.exe --bankbilder DIR [--nur taschenuhr,laden]   # (wave 5) the bench offscreen: every device closed, opened, running
build/win/game2.exe --schloss-bilder DIR --welt build/game2-stadt [--nur innenhof]   # (wave 5 part 2) the castle (or, with --gut, the estate) from fixed places
build/win/game2.exe --klang DIR                  # (wave 5) every sound and scenes of the town as WAV files, with a list (liste.txt)
build/win/game2.exe --stumm                      # the window without sound
build/win/game2.exe --kapitel-text FILE          # (wave 5) the story to read: every text in the order of play
build/win/game2.exe --leute 600 --autos 30,20    # (g2fix) so many people in the town, vehicles by day and in the evening (450; 30, 14)
build/release/win/game2.exe --bench              # every frame's time at 1920 x 1080: the quarter loading, three views, the play
build/release/win/game2.exe --bench --bench-teil vergleich --bench-bilder DIR   # the picture's settings compared on the play
build/release/win/game2.exe --welt build/game2-stadt --verkehr-bilder DIR [--nur bahn,wagen_droschke]   # (wave 5) the tram, the vehicles, the streets
build/release/win/game2.exe --welt build/game2-stadt --bench --bench-teil verkehr   # (wave 5) what they cost
python build_rs.py test game2                    # tests/*.uis
```

Without a baked world the window plays the replica of the market around the workshop (game2_core's `welt::nachbau`, drawn as
boxes) with a note in the start menu; the groups `welt` and `bild` are skipped.

**The whole town** (before wave 5, S22 and S31): the 72 cells of the town and the hamlet Erlenried as one world, the game's
world in its window once it is baked (the quarter stays the world of the tests, the pictures and the measurement; the town
bakes from nothing in about a quarter of an hour with a release build of modeltool, (S33) and after a change only what it changes):

```sh
python build_rs.py app modeltool --target win --release
python apps/game2/tools/welt.py --stadt --release   # into build/game2-stadt, linked as build/win/game2-stadt (and build/release/win/game2-stadt)
python build_rs.py app game2 --target win --release
build/release/win/game2.exe                        # the window plays in the whole town (game2-stadt beside the program), else in the quarter
build/release/win/game2.exe --welt build/game2-welt   # the quarter in the window
build/release/win/game2.exe --kapitel 4                # (wave 5) a new game begins on the market in that chapter (2..4), to try the errands (2) or the tram (4)
build/release/win/game2.exe --welt build/game2-stadt --check            # the test groups in the town (the cells around the quarter)
build/release/win/game2.exe --bench --bench-teil stadt                  # standing at the market, walking and driving along the tram line
python apps/game2/tools/welt.py --stadt --link     # only the link (e.g. after a new build folder; python3 in WSL for the Linux build's)
```

**Near and far** (foundation round, S35; why and how: [docs/GAMECORE.md, "Nah und fern"](../../docs/GAMECORE.md#nah-und-fern-spiel-2-grundlagenrunde-s35)).
The bake makes three worlds of the same parts, and `src/szene.rs` streams each with a streamer of its own: `welt/nah` full detail in
pieces of 32 m, loaded within 80 m of the player and dropped beyond 100 m; `welt/fern` a stand-in for every block of 128 m with one
baked colour texture, all of them always there; `welt/koll` the collision, all of it always there too. A near piece and its stand-in
change places within one frame, out of the camera's view or nearer than 60 m (`game_render3d::horizon`). The shop door's leaves keep
their own instances in their near piece (`--einzeln` with their box from `content/spiel/orte.jfs`): the game finds them there and
turns them; the collision has none of them.

```sh
build/release/win/game2.exe --speicher                     # what the game holds: files, memory, the GPU's, one frame at the market
build/release/win/game2.exe --ansichten DIR [--gegen DIR2] # sixteen places, morning and evening, offscreen; compared with the pictures of another run
build/release/win/game2.exe --bench --bench-teil horizont --bench-bilder DIR   # what the exchange of near and far changes in the picture
build/release/win/game2.exe --nah 120                      # full detail farther out (metres)
build/release/win/game2.exe --rate 60                      # at most so many pictures a second in the window (src/takt.rs: 80, or 82.5 where the display has 165 Hz; 0: as many as the display shows)
```

**The calm picture, the even frames** (16.12.2026, docs/GAME2.md "Grundlagenrunde"). The picture is anti-aliased over time and its textures
are filtered along their slant on GPUs that can afford it (render3d's `Quality`); `--kanten zeitlich|fxaa|aus` and `--anisotropie N`
change that, `--zeitlich "name=value,.."` the settings (trials). The window draws a picture for every nth refresh of the display,
as many as the machine keeps up with and never more (`src/takt.rs`), each for the moment it will be seen at.

```sh
build/release/win/game2.exe --ruhe DIR --welt build/game2-stadt          # how much the picture flickers beside pictures with 36 samples a pixel
build/release/win/game2.exe --ruhe DIR --ruhe-teil ursachen,stehen,streifen,bewegt,zeit,ansehen   # its causes, standing, a strip of
                                                                         # frames, what moves, the GPU's time (the list: src/ruhe.rs)
build/release/win/game2.exe --ruhe DIR --ruhe-teil ansehen --blick "NAME=x,y,z,x,y,z;.."          # pictures of views of your own (eye, target)
build/release/win/game2.exe --ruhe DIR --welt build/game2-stadt --ruhe-teil fenster [--nur NAME,..] [--ruhe-rate 72,80]   # (2026-12-18) as the
                                                                         # window draws it: the game's camera, ticks shown at 72 and 80 pictures a
                                                                         # second, clock, clouds, smoke, people, traffic, tram; fenster-ursachen: one
                                                                         # part off at a time; fenster-verlauf: a long walk (src/ruhe_fenster.rs)
build/release/win/game2.exe --ruhe DIR --welt build/game2-stadt --ruhe-teil fenster --nur umsehen --ruhe-rate 55,82.5   # (2026-12-22) the view
                                                                         # turning as a hand turns it, by whole counts of a mouse (no real input):
                                                                         # ground and windows apart, holes in the ground; --ruhe-schnell: few pictures;
                                                                         # --ruhe-lupe "x,y;..": strips; fenster-ursachen while it turns;
                                                                         # fenster-schritte: how evenly the camera goes (src/ruhe_maus.rs)
build/release/win/game2.exe --ruhe DIR --welt build/game2-stadt --ruhe-teil figur   # the player's figure and the strip beside it (it goes with the camera,
                                                                         # the other parts follow the town)
build/release/win/game2.exe --ruhe DIR --welt build/game2-stadt --ruhe-teil belichtung   # what the automatic exposure would take for each light
                                                                         # (src/belichtung.rs; the game's are numbers: src/luft.rs, Licht::stufe);
                                                                         # --lade-bremse N: only every Nth picture may load
build/win/game2.exe --test takt                                          # the pacing on 60, 120, 144, 165 Hz, played in numbers
```

**The training area Munster** (17.12.2026, docs/GAME2.md "Der Übungsplatz Munster"): a part of its own beside the story, in the start menu once its
models are baked -- a present-day training area on the Lüneburg Heath with 25 vehicles and helicopters, firing ranges and a fight against crews, and an airfield with a
Eurofighter that one taxis, flies over 27 km of land, fights with and lands again (docs/GAME2.md "Der Flugplatz und der Eurofighter").
The unarmed A400M transport stands by the second hangar. T opens its ramp, upper cargo door and two rear side doors on the ground and controls the landing gear in flight.
On foot, press T behind the parked aircraft and walk up the ramp. From the cockpit, open the ramp and press Page Down to drive the Wolf parked in line with it.
Drive fully onto the flat floor, brake and press V to secure the vehicle and take the pilot's seat. Close the ramp with T. Once landed and stopped, open it again,
wait for it to lower and press V to take the rearmost vehicle. Reverse down the ramp with S. Cargo counts towards the flight mass and the 37,000 kg payload limit.
Between the jet and the A400M stands a smaller transport, a Transall C-160 with two turboprops: the same keys, an HMMWV behind its ramp. It carries up to
16,000 kg and what fits its narrower hold (the Wolf, the HMMWV, both together). A driver before an open ramp reads why a vehicle does not go in: too heavy, too wide,
too high, too long, or no room left.

The reconnaissance plane Pegasus stands north of the Eurofighter. T beside its door lets the stairs down; walk in and sit down with E. Fly over the area (V: the autopilot
circles) and it finds the other side's vehicles by their radio and radar; F2 is a desk where you do it faster yourself. What it found is on the map (M).
The flying radar E-3A AWACS stands at the northern end of the flight line, by the same keys: its radar sees what flies, also what keeps silent; F2 goes through its ten
desks, the one at the aisle shows the air.
The lorry pulls a field gun behind it (V hitches and unhitches it, T sets it up or packs it, B opens its map, A D turn it).
Nothing of it is in Gerbersheim: its models, their list (`content/modelle_munster.txt`), its folder and its tool are apart from the town's.

```sh
python apps/game2/tools/munster.py                        # its models into build/game2-munster, linked beside the program (--munster DIR: another folder)
python apps/game2/tools/teilen.py build/game2-munster --munster   # (L2) a bake from before: its textures once in texturen/, cut and packed (munster.py does it itself)
python apps/game2/tools/munster.py a400m c160             # the transports and their wrecks
python apps/game2/tools/munster.py --vorlagen DIR         # the same with J4FF's plants and cloth out of DIR (below; else JF_VORLAGEN, or content/vorlagen)
python apps/game2/tools/vorlagen.py --liste               # which models take which of those files, their triangles and sizes, what is missing
python apps/game2/tools/munster.py --skripte              # its window scripts (tests/munster; they need the bake, the suite leaves them out)
python apps/game2/tools/munster.py --skripte fracht       # drive the Wolf into the A400M, secure it and unload it (c160: the HMMWV into the Transall)
python apps/game2/tools/munster.py --skripte pegasus      # the reconnaissance plane: its door, cabin, desks, the map with its finds, the howitzer
build/release/win/game2.exe --munster-bilder DIR --welt build/game2-stadt   # pictures of the map and of every vehicle from outside and from its seats
build/release/win/game2.exe --munster-bilder DIR --nur jet --welt build/game2-stadt   # the jet, its airfield, the land from above (jet_kosten: what a frame takes)
build/release/win/game2.exe --munster-bilder DIR --nur fahr_a400m,fahr_c160 --welt build/game2-stadt   # transports, ramps, cargo holds and seats
build/release/win/game2.exe --munster-schlacht            # a fight without a picture: who does what to whom
build/release/win/game2.exe --test jet                    # the jet flown in numbers: run, climb, turn, stall, landing, weapons, damage, the edge of the air
build/release/win/game2.exe --zeit abend --wetter nebel    # its time of day (morgen, mittag, abend, daemmerung) and weather (klar, dunstig, nebel): also in its
                                                          # pause menu, and with --munster-bilder
```

**J4FF's plants and uniforms** (docs/GAME2.md "Pflanzen und Uniformen von J4FF"): the training area's ferns and herbs, the needles and leaves of its trees and its
soldiers' cloth come from J4FF's game DAY ZERO, with J4FF's permission. `content/vorlagen_munster.txt` and `content/vorlagen_stoffe.txt` say what takes which file,
`tools/vorlagen.py` does it, and `tools/vorlagen.py --sammeln --vorlagen DIR` puts only what they take of J4FF's folder into `content/vorlagen`. Without that folder each
model comes from its own script as before, and the wood has no ferns.

The errands, the taxi and the tram shift (wave 5, part 2) need the whole town (`welt.py --stadt`):

```sh
python apps/game2/tools/welt.py --stadt --release --ohne-bau --modelle waren,tal_schranke,bahn   # only these models into the baked town (a minute)
build/win/game2.exe --test tal                                             # (the terrain wave) the valley round the town in numbers, its collision, its sum
build/win/game2.exe --kapitel-bilder DIR --blicke 'NAME:ex,ey,ez,zx,zy,zz[,fov];..' --welt build/game2-stadt [--zeit T] [--wetter W] [--messen N [--teile]]   # any view, what it costs
build/win/game2.exe --test fahrten --welt build/game2-stadt                # all of it played by the core's input (six minutes; --nur schicht: one part)
build/win/game2.exe --test gelaende --welt build/game2-stadt               # (the terrain wave) the hills: heights, slopes, tram, traffic, people, car and an old save on them; the baked ground
build/win/game2.exe --script apps/game2/tests/stadt/fahrten.uis --welt build/game2-stadt   # an errand in the window, without showing one (the suite leaves it out)
build/win/game2.exe --fahrten-bilder DIR --welt build/game2-stadt          # its pictures
```

**Change something in the town and see it in the running game** (before wave 5, S33):

```sh
build/release/win/game2.exe --beobachten                     # the game, watching its world (the line at the top says what it took)
# change apps/game2/content/stadt/... and save, then
python apps/game2/tools/welt.py --stadt --release            # bakes what can have changed, puts the world together, the game swaps it
```

`welt.py` keeps the result of each stage (the orders from the plan, the cells' geometry, the textures, the baked cells, the
workshop, the figure, the car) in `build/game2-vorrat` under what it depends on, so a change is one cell's time for a house in the
plan, every cell that has houses for `haus.jfs`, no script at all for a change of the baking code, and undoing it takes no bake. Several runs of
modeltool go side by side at a low priority (`--gleichzeitig N`; from the cores and the free memory unless given), the longest
first; Ctrl+C or a failing cell ends them all and leaves the world as it was, and the next bake goes on with what is done. The
world put together is the same as one baked from nothing, whatever was baked before: `--pruefen [N | alle | "I,K;I,K"]` bakes some cells
without the cache and compares. `--nur "I,K;I,K"` bakes a few cells for a trial into `build/game2-auswahl`
(`game2 --welt build/game2-auswahl`), `--neu` everything afresh, `--uebernehmen` keeps the cache for a modeltool whose sources changed
without changing a result (it checks three cells). How the stages work: [modeltool's README, "Der
Vorrat"](../modeltool/README.md#der-vorrat-game-2-before-wave-5-s33); how the game takes a cell:
[docs/GAMECORE.md](../../docs/GAMECORE.md#eine-frische-zelle-im-laufenden-spiel-spiel-2-vor-welle-5-s33). The old cell stays in picture
and collision until the new one is ready; a broken file changes nothing and says so. The workshop's furniture, the figure, the car
and the places (`orte.jfs`) are taken when the game starts. `game2 --welt WORLD --tausch-bilder DIR [--von X,Y,Z --nach X,Y,Z]` does the
same offscreen: a picture, a wait for a bake of WORLD, the picture after the swap, the frames' times.

**Controls.** The camera looks over the figure's right shoulder (S14; `game2_core/kamera.rs`): the figure a little left of the
picture's middle, the eye 0.45 m right of and 0.3 m above the head, 2.1 m behind (the wheel: 1 to 4.5 m). W A S D walk along
the camera's ground direction, Shift runs (on the training area Ctrl held kneels, Z lies down); the figure turns towards where it walks, so starting to walk forward turns it into
the view. The mouse turns the view around the figure (S36): the game holds the pointer (`ui.pointer_lock`) while it plays in the
window in front; in every menu, in a dialog and at the bench it is free, and Esc or another window in front frees it at once and
pauses the game. How fast the view follows is a slider in the pause menu (kept in `config://maus.ini`). Where the platform cannot
hold the pointer the right button held turns the view. A script's run only plays the lock: the system's pointer is never touched.
The arrow keys turn the view too; standing, the figure does not turn with it, and the view stays where it is left. Space jumps. Walls
pull the camera in at once and let it out again slowly (a sphere cast from the head to the shoulder and on to the eye); when
the eye comes too near the figure, the figure is hidden. E uses what the hint at the bottom names (a door, a person, the car, the
workbench, the drawers, the ledger), in a dialog E, Enter or Space goes on and the keys 1 to 9 (or a click) answer, Esc pauses.
In the car: W throttle, S brake (standing: reverse), A D steer, Space the handbrake, E out; the camera behind the car, the
mouse turns it there too and it swings back a second after the last movement. A pad (the first one): the left stick
walks or steers, the right stick turns the camera, A uses or goes on, B jumps (in the car the handbrake), the right trigger throttle and the left
brake in the car, Start pauses. While it drives the figure sits at the wheel (S18: the style sample's car rebuilt around it,
the pose from `content/spiel/fahrer.jfs`), its hands following the steering wheel, which turns up to 40 degrees; getting in
and out has no transition yet. H (a pad's Y) sounds the car's horn. The ambient occlusion is drawn at half resolution (S19; `--ao-voll` draws it full).

**The bench** (wave 5). E at the workbench sits down at it when a device waits: the camera goes over the bench, the device lies there
larger than in life. Parts are taken out from the outside in and lie in the tray; a fault names itself as soon as its part is
uncovered; a broken or missing part wants a new one from the drawers (four lie there with their sizes on little notes, one fits; a
wrong one costs a second or two, never the job); dirt wants the brush; everything back in, three turns of the key, and it runs,
is heard and shows its face. With the pointer: a click on a part, the tools and the drawers as buttons at the bottom, the right
button held turns the device. With the keys: A D or the arrows choose, E acts, 1 to 5 the tools, Q the drawers, F winds, W S tilt,
Esc gets up and everything stays as it is. With a pad: the cross or the left stick choose, A acts, the shoulder buttons the tools,
X the drawers, Y winds, the right stick turns, B gets up. After the coachman's watch customers leave a note and their device on the
counter while nobody is in the shop; repaired, it stands on the shelf until it is fetched and paid (some pay later, one in honey);
after the last named customer the passing trade goes on with devices and faults the game's seed picks.

**Errands, guests, the tram** (wave 5, part 2; the whole town only: `--welt build/game2-stadt`). The board beside the workshop's door
offers errands: take a note, fetch the goods, bring them, on foot in the hands (nobody runs with them) or on the car's back seat
(put them in from the side). In the car people at the kerb raise an arm: stop beside them, they get in, say where to, pay there; a
calm ride pays a tip. M (a pad's Back) unfolds the town's map with one's own place and the goal; in the car a line tells the next
turn, a guest says it. The tramway's man at the station or the castle gives a shift on line 1: W the controller a notch up, S down and
then the brake, Space brakes hard, E the gates (at the line's end: swing the pole and walk to the other end, then settle up), H the
bell, V hands the car back to its driver.

**Sound** (wave 5). The pause menu has three volumes (all, the surroundings, the sounds), kept in the settings. The game is silent in
the pause, without the window's focus, in every script and test, and where there is no sound device.

## The parts

| Where | What |
| --- | --- |
| `crates/game2_core` | the logic without a GPU, a tick a pure function of state and input at 60 Hz (S5): `orte.rs` (the places of the market, from `content/spiel/orte.jfs`), `gang.rs` (standing, walking, running as lib/anim clips from `content/spiel/gang.jfs`, blended by speed, the feet on the ground), `fahrer.rs` (the seated poses at the wheel from `content/spiel/fahrer.jfs` as one clip over the steering wheel's turn), `inhalt.rs` (items, quest, dialogs, use rules from `content/spiel/geschichte/`), `welt.rs` (the static world: the blocks' collision, the furniture, the bounds; the replica), `kamera.rs` (the camera over the shoulder: the pivot right of the head, free look, the spring arm against walls, the figure hidden near the eye, the swing back behind the car), `spiel.rs` (the figure with lib/physics' character controller, the door's two leaves as kinematic boxes, the car with a lib/physics vehicle and an automatic gearbox, the people, lib/game's Usable and story, dialogs, messages), `speicher.rs` (lib/game's save), `ablauf.rs` (a scripted play and its checksum), `daten.rs` (the subset of JFScript the game reads itself), (wave 5) `wege.rs` (the ways of the town's people as a graph with the room beside them, the places to go to: `content/leute/wege.bin`), `passanten.rs` (the town's people, 450 unless `--leute` says otherwise: homes, errands by the phase of the day, keeping out of each other's, the player's and the traffic's way; far from the focus they walk every tick at their pace without looking at anybody), `gesten.rs` (their walks and gestures as clips, a pose from a person's state) |
| `src/welt.rs` | the baked world on disk: where it is, the pack and the three glTF documents, what the game takes from the workshop's model (its triangles, the things to use by their parts' names, the lamps) |
| `src/szene.rs` | render3d in a ui.gpu_view or offscreen: the cells (lib/game's Streamer, game_render3d's CellScene), the door's leaves found among the cell's instances and turned about their hinges, the workshop's furniture and lamps, the figure and the people skinned on the GPU (their vests in their own colours), the car (body and wheels from the vehicle, the steering wheel turned), the figure seated at the wheel while driving, the light of the style sample at the GPU's Quality, morning or evening; the replica's boxes |
| `src/frisch.rs` | (before wave 5, S33) `--beobachten`: looks at the world's state (`stand.txt`) twice a second and hands a new bake to the scene |
| `src/bild_leute.rs` | (wave 5) the town's people in the scene: everybody within 130 m of the focus on a fixed set of posed figures (seven models in three levels of detail, cloths tinted per person, what only some wear), their poses made anew less often far away, a fade in doors |
| `game2_core`: `tal.rs`; `src/bild_tal.rs`, `src/bild_belag.rs`, `src/t_tal.rs`, `tools/landschaft.py` | (the terrain wave) the valley round the town: its heights and colours every 2 m, woods, fields, river, roads, railway, collision; how it is drawn (render3d's terrain, bands, trees with their levels and far pictures); its models `content/landschaft`, baked as `tal_*`; `landschaft.py` reads from the plan what lies at each metre of the town's cells (`land.bin`, after the plan changed) |
| `src/hoehenbau.rs`, `tools/gelaende.py` | (the terrain wave) a tool: the ground's grids from the approved heights and the plan (`game2 --hoehenbau`; `python apps/game2/tools/gelaende.py --release [--pruefen] [--bild DIR]` after `content/stadt/hoehenpunkte.jfs`, a street, the river or the railway changed; then bake the town and lay the ways again) |
| `src/wegebau.rs`, `tools/wege.py` | (wave 5) a tool: the ways from the plan and the baked town (`game2 --wegebau`; `python apps/game2/tools/wege.py --release [--raster DIR]` after the plan or the houses changed) |
| `src/leute_bilder.rs` | (wave 5) `--leute-bilder DIR --welt build/game2-stadt [--nur NAME]`: every kind of person, their walks and gestures, the market, a street, a lane with their people; `--messen`: what they cost |
| `src/app.rs` | the window: start menu, ticks from the clock (none until the cells around the focus are in), the HUD (text widgets on dark plates), the dialog box, the pause menu with save and load, scripted commands for the tests |
| `game2_core`: `reparatur.rs`, `geraete.rs` | (wave 5) the bench's state and hands, the customers; the devices' data (`content/spiel/geraete/geraete.jfs`: parts with what lies over them and their tool, wheels with their teeth, faults with their spare parts' notes) and the customers' (`kunden.jfs`) |
| `game2_core`: `kapitel.rs`, `erzaehlung.rs`, `zug.rs` | (wave 5, the story) the chapters: what starts them, the people of the story and where they stand, customers who come into the shop, the notebook, the cash book, the cutscenes tick by tick, their share of the save and the checksum; the reader of their data; the arrival's train on its track |
| `src/zwischen.rs`, `src/bild_zug.rs` | (wave 5, the story) the cutscenes' bars, subtitles and titles, the notebook, the cash book's pages, the loupe; the train, the suitcase, smoke and steam |
| `src/t_kapitel.rs`, `t_kapitel_stadt.rs`, `kapitel_text.rs`, `kapitel_bilder.rs` | (wave 5, the story) its tests in the replica and in the whole town, `--kapitel-text FILE` (every text in the order of play), `--kapitel-bilder DIR --blicke "NAME:ex,ey,ez,zx,zy,zz;.."` (the town from free places) |
| `src/t_rundgang.rs` | (the terrain wave) the group `rundgang`: the figure runs along the 86 ways of the plan (`tests/rundgang.txt`, or `--wege FILE`) through the baked town with its valley: it arrives, its feet stay on the ground (`--test rundgang --welt build/game2-stadt`; skipped without the whole town) |
| `src/t_gelaende.rs` | (the terrain wave) the group `gelaende`: the built-in heights, the tram, the traffic, the people and the car on the slopes, the baked town's collision against `Gelaende::hoehe` |
| `src/klang.rs`, `src/klang/` | (wave 5) the sound: `synth.rs` (the bank of computed sounds), `quellen.rs` (what sounds on: motors, wheels, wind, water, clocks, birds, murmur), `misch.rs` (the desk: voices by importance, the room, the ceiling), `karte.rs` (what is under the foot, from `content/klang/boden.karte`; the town's places from `orte.txt`), `regie.rs` (what is to be heard now), `dateien.rs` (`--klang`) |
| `src/bild_bank.rs` | (wave 5) the bench in the scene: the devices' parts from one baked model (`modelle/geraete`), tools, spare parts, the counter and the shelf |
| `game2_core`: `munster.rs`, `arten.rs`, `bauart.rs`, `panzer.rs`, `anhaenger.rs`, `flug.rs`, `waffen.rs`, `beschuss.rs`, `gefecht.rs`, `panzer_ki.rs` | the training area: its ground and ranges; the kinds of vehicles with their numbers, what their model's data files say, one of them driving (tracks, wheels, joints) and flying, what a lorry pulls (the hook, the gun, its crew), weapons, what a shell does to armour, the fight, the crews |
| `src/bild_munster.rs`, `bild_panzer.rs`, `panzer_hud.rs`, `geschuetz_hud.rs`, `flug_hud.rs`, `t_munster.rs`, `t_panzer.rs`, `t_anhaenger.rs`, `t_gefecht.rs`, `t_flug.rs`, `tools/munster.py`, `content/munster/` | its picture, its HUD, its tests and pictures, its bake, the things of its map; the vehicles are in `content/fahrzeuge` beside the town's (`PANZER.md`, `FAHRZEUG.md`) |
| `src/bild_arme.rs`, `t_arme.rs`, `t_arme_bilder.rs`, `tools/arm_posen.py`, `content/militaer/armhaltung.jfs` | the player's own hands and forearms in first person: the baked soldier's, at each weapon's holds and at the parts a reload moves; `--test arme`; `--arme-bilder DIR` (every weapon at the hip, aimed, drawn, in a reload, on a stage of its own; `--messen`: what they cost) |
| `game2_core`: `jet.rs`, `flugplatz.rs`, `schleudersitz.rs` | the jet: its wings, engines and controller (where the pilot's mark is, it flies), gear, brakes, landing aid; the airfield, the glide path, how far one may fly, what lies beyond the map; the ejection seat and the parachute |
| `src/bild_jet.rs`, `bild_weite.rs`, `bild_flugplatz.rs`, `jet_hud.rs`, `t_jet.rs`, `t_jet_bilder.rs`, `tests/munster/jet.uis` | nozzles, flame, stores, parachutes, flares, trails; the land to the horizon (fields, tracks, woods, lakes, roads, villages); runway, markings, lamps; the head-up display; the tests, the pictures, the window script with the head-up display |
| `src/t_muster_bilder.rs`, `src/ledger.rs` | (L3) a vehicle's surfaces from 3, 15 and 60 m to compare two bakes (`--munster-bilder DIR --nur muster_NAME`, `musterpaar_A+B`); what a scene holds in memory, on the GPU by kind (`--speicher`) |
| `game2_core`: `fahrten.rs`, `taxi.rs`, `schicht.rs`, `fahrgaeste.rs`, `wegweiser.rs`, `griffe.rs`, `landstrasse.rs` | (wave 5, part 2) the errands and the people at their ends (`content/spiel/fahrten_orte.jfs`, their talks in `content/spiel/geschichte/fahrten.txt`), the taxi's guests, the shift on the tram, the town's people at its gates, the way over the net in words, the hands' poses (`content/fahrzeuge/griffe.jfs`), the ground of the country road |
| `src/bild_fahrten.rs`, `fahrten_hud.rs`, `stadtplan.rs`, `bilder_fahrten.rs`, `t_fahrten.rs`, `t_schicht.rs`, `t_tag.rs`, `tests/stadt/fahrten.uis`, `tools/karte.py` | (wave 5, part 2) their picture, the lines in the picture, the town's map (`content/spiel/stadtplan.jfs`, from the plan by `tools/karte.py`), `--fahrten-bilder DIR`, the group `fahrten` (a player made of rules: `--nur orte,fuss,wagen,land,taxi,schicht,tag,summe`), an errand in the window |
| `game2_core`: `pegasus.rs`, `aufklaerung.rs`; `src/pegasus_hud.rs`, `schirme.rs`, `t_pegasus.rs`, `t_aufklaerung.rs`, `t_pegasus_bilder.rs`, `tests/munster/pegasus.uis` | the reconnaissance plane: its cabin, desks, seats and autopilot; the rule of what it finds (bearings, finds, the operators, the practice); the finds on the map and in the vehicles, the cabin's living screens and lamps |
| `src/bilder.rs` | `--bilder`, `--bankbilder`, the group `bild` |
| `crates/game2_core/weg.rs`, `netz.rs`, `bahn.rs`, `verkehr.rs` | (wave 5) lines by their length; the lanes and the ways over the junctions (`content/fahrzeuge/netz.jfs`); the tram on line 1 with a driver's interface and the timetable's driver who uses it; the traffic: vehicles on their routes that keep their distance, give way at the junctions, brake for people and go round what is parked. Each shows where it is about to go (`umfeld.rs`, `Absicht`): the people leave that strip of ground or wait beside it (`passanten.rs`, `vor_der_fahrt`) |
| `src/fuhrpark.rs`, `src/bild_verkehr.rs`, `src/bilder_verkehr.rs` | (wave 5) the vehicles' models merged by what moves, materials shared by name, levels of detail; the tram, the traffic, the horses (skinned, their steps by the way they go) and the reins in the scene; `--verkehr-bilder` and `--bench-teil verkehr` |
| `game2_core`: `schloss.rs`; `src/schloss_zeigen.rs`, `schloss_bilder.rs`, `t_schloss.rs` | (wave 5 part 2) castle Hohenkalm and Gut Lindenhof: the gate, the hidden door, the tower's clock and the cloth by the story's flags (`content/spiel/schloss_orte.jfs`), their pieces on the GPU, the pictures, the tests; both stand in the town's cells since the terrain wave |
| `src/messung.rs` | `--bench`: per frame the CPU's parts (tick, streamer, the scene's prepare, the wait) and the GPU's passes (render3d's timestamps), the textures and cells put up; the quarter streamed in as in the window (with and without the textures' budget), three views, the scripted play; the slowest frames; `--bench-teil vergleich`: variants of the picture's settings taking turns over the play's pictures |
| `src/t_*.rs`, `tests/*.uis` | the test groups and the window's scripts (below) |
| `src/locales/ui.tsv` | the texts in German and English (the window's and the story's) |
| `tools/netz.py` | (wave 5) the tram's line and the lanes of the streets from the plan, into `content/fahrzeuge/linie.jfs` and `netz.jfs` (`--pruefen`: are they the plan's; `--bild F.svg`: a drawing) |
| `tools/pferdegang.py` | (wave 5) the horse's gaits from where its hoofs stand, into `content/fahrzeuge/pferd_gang.jfs` (`--pruefen`) |
| `tools/vorrat.py` | (before wave 5, S33) what `welt.py` bakes with: the cache, the runs side by side |
| `tools/teilen.py` | (L2) the last step of `munster.py` and `welt.py`: every texture of the models once in `texturen/` (cut to what the game takes, packed with Zstandard; `modeltool --bilder-teilen`), the glTF files without their pictures |
| `tools/klangkarte.py` | (wave 5) the ground's map for the steps and the town's places for the sound from the plan (`--check`: are they up to date) |
| `tools/welt.py` | bakes the world: first `lage.jfs` (orte.jfs against the plan), then the market's cells (`content/stadt/markt.jfs`), the workshop's furniture, the figure in its rest pose, the car; the town's anchors as the bake printed them into `welt.txt` |
| `content/fahrzeuge/` | (wave 5) the vehicles: the tram (`bahn_bau.jfs`, its measures for the model and the collision in `bahn_masse.jfs`), the open tourer, the delivery van, the cab and the cart (`gespann_bau.jfs`), the horse in its harness (`pferd_bau.jfs`) and its gaits (`pferd_gang.jfs`, computed; `pferd_gang_probe.jfs`: their fit and motion check), the drivers (`fahrer_bau.jfs`); `linie.jfs` and `netz.jfs` from `tools/netz.py` |
| `content/spiel/` | the game's own content: `orte.jfs` (every place the game needs from the town, one file), `lage.jfs` (the workshop's frame from the plan, checked against orte.jfs), `gang.jfs` (the gait's key poses), `figur_gang.jfs` (their motion check), `werkstatt.jfs` (the workshop inside), `fahrer.jfs` (the seated poses at the wheel per turn of the steering wheel, data the game reads), `fahrer_probe.jfs` (computes them from the car's measures, compares them with fahrer.jfs and checks the figure in the car in every position by fit and motion), `geschichte/` (items, quest, dialogs, use rules), `geraete/` (wave 5: the bench's five devices, their data, the tools, the customers) |
| `content/spiel/geschichte/` | the story: the first jobs and talks, (wave 5) the six chapters (`kapitel.txt`), their people and places (`kapitel_orte.jfs`; a place that does not exist yet is `nil` and the story waits there), their talks (`k_*.txt`), the cutscenes (`film_*.txt`), the signs in the clocks (`zeichen.jfs`), the cash book (`kassenbuch.jfs`, `.txt`), the things (`dinge.txt`) |
| `content/zug/` | (wave 5, the story) the arrival's train (`lok_bau.jfs`, `wagen_bau.jfs`, their measures in `zug_masse.jfs`) and the suitcase (`koffer.jfs`) |
| `content/leute/` | (wave 5) the town's people: `mensch.jfs` (a person from measures: the style sample's head, hands and skeleton, clothes as shells of their own, three levels of detail), `leute.jfs` (a workman, a citizen, a lady, a maid, an old man, a boy, a girl, with what only some wear; `--param art=dame --param stufe=0 --pruefen --bewegung`), `bewegungen.jfs` (the walk in a long skirt, of the old, talking, listening, looking, waiting, sitting, sweeping, greeting: data the game reads), `pruefung.jfs` (which of them each makes, what the motion check lets pass), `tueren.jfs` (where the town's houses have their doors and shop windows), `wege.bin` (the ways, made by `tools/wege.py`) |

The places in the town come from one data file (`content/spiel/orte.jfs`): the start, the workshop's frame in the town (the
room, the corridor, the door with its leaves' hinges and box), the lane beside it, the car's parking place, the people, the
town's anchors they were read from (`content/stadt/README.md`, "Anker für das Spiel"). The game reads it without an
interpreter, so it holds numbers, not formulas; `content/spiel/lage.jfs` computes the workshop's frame from the plan exactly as
the town places the style sample and stops (with the lines that belong into orte.jfs) when the file does not have it, and checks
that the start is by the tram stop, the coachman by the fountain and the car in the lane. `welt.py` runs it before every bake;
`game2 --check` compares the anchors the bake printed with orte.jfs (`welt`) and the frame with the anchors orte.jfs names
(`daten`). The door's leaves are found in the baked cells by that box (every corner of a part, placed, inside the box in the
house's frame): their triangles leave the collision (built again from the cell's file with the baker's active edges,
`welt::bodies_ohne`), their instances turn about the hinges as the door opens.

## Tests

`game2 --check` (`tests/check.uis`): `daten` (the data files' subset of JFScript by hand and 12 broken files with line and column;
the places; the story's content without findings of lib/game's validations), `gang` (the clips: Euler as modeltool's against
matrices, the loops close, the lower foot on the ground at every phase and speed, both feet touch the ground in turn when
walking, the weights by speed, the phase by speed / stride; on the legs of the figure and, with the baked world, on its 56
bones; the seated poses of fahrer.jfs: the wrists beside the turned rim, the turn's sense, the heels on the car's floor), `spiel` (the scripted play in the replica: the coachman's watch from the job to the pay, the workshop's door, bench,
drawers and ledger, the creditor, the car; the closed door stops the figure, the door does not shut on one in it, no getting out
of a moving car; twice the same checksum), `kamera` (the camera over the shoulder with synthetic input: the framing, free look
without turning the figure, the view left where it was, walking turns the figure into it; through the workshop, along the
lane with the view across, in a corner and in the car at every tick nothing between the head and the eye and the eye in no
wall, the figure hidden rather than cut; the arm pulled in at once and eased out, few reversals; the pivot smooth over the
steps; the car's view held and swinging back; a save while the arm eases out), `speichern` (a save at every mark laid over a
new game and played on: the same state; save, load, save the same bytes; every cut and flipped bits refused; an old save in
the middle of a dialog shows the texts of now), `welt` (the same play in the baked market),
`menu` (every text in German and English, the characters in the fonts), `bild` (the baked world offscreen), `grenzen` (S31: the
figure walks and runs, the car drives and a crate slides across the cells' borders on flat, free stretches the group finds
itself: the figure on the ground, the feet on the floor, the ground's normal up, no loss of speed, not pushed aside; the car
loses no speed and its chassis neither rises nor tilts; the crate (a dynamic box without friction, which touches the edges
the figure and the wheels do not) keeps its speed and does not jump: in the world baked before S31 it stopped and tipped at
every border), `tausch` (S33: a small copy of the quarter in memory baked anew while the game runs: the cell the figure and the car
stand on swapped without a tick without ground and without moving them, the shop door still the game's, other numbers of the
materials swap nothing, a broken file and a half-written world change nothing, ten bakes leave the GPU and the simulation what they
held, a new device in the middle of a swap). `klang` (wave 5: every sound's level, length and
checksum, no click at its start, end or loop; the spectra in their order; the desk's limits and ceiling; the scenes; silence in the
pause and without focus; no device: no error, no wait), `reparatur` (wave 5: every device with every fault and pair of faults mended
with the keys alone and with the pointer alone, a wrong part first; getting up and sitting down; saves in the middle, damaged ones
refused, saves from before; a play of the bench with its fixed checksum, in the replica and the baked market; an hour of customers), 
`verkehr` (wave 5: with the baked town the rails under the line; the tram's whole run
with its stops and times, its braking, the figure carried over the whole line, in the gate, on the rails; the roads' net; half an
hour of traffic (`--quick`: ten minutes) in which no two vehicles come near each other and nobody stands for minutes; a person and
a parked car in the way; both saved in the middle and continued, the same checksum), `boden` (the floor everywhere in the
quarter, the town loaded on threads as in the window from three moments, the loading screen's way with the GPU), `auto` (the car
in bends, swerving, over kerbs),
`passanten` (wave 5: the ways hang together and the shortest is the shortest; the people on
the market for two minutes in the morning and the evening, `--ganz`: twenty; nobody in another, nobody stuck; a player who walks
and runs through them and is ringed in, on a square, a pavement, before a door, gets out; cars and a tram made there hit nobody; a save in the
middle plays on the same; with `--welt build/game2-stadt` every half metre of the ways against the town's baked collision),
`leben` (wave 5: the traffic, the tram and the people together as in the window, a figure at four places in the morning and the
evening, five minutes each, `--quick`: one, `--ganz`: twenty: nobody in a vehicle, no vehicle, nobody on foot and no tram waits for minutes; a
tram left standing before a cart that crosses the rails), `gelaende` (the terrain wave: every kind of its checks broken once), `kapitel` (wave 5, the story: the content without findings; the story
played from the arrival to its end by a scripted player and by players who take its free parts in random order, a save in
every chapter, saves from before; with `--welt build/game2-stadt` every person and place against the baked town, every tick of the
first cutscene, the ways on foot between the people, chapter 1 by inputs alone, customers who walk in, also round a player who
stands in the way; six random players, `--quick`: two, `--ganz`: 24; `--nur-stadt`, `--teil orte|film|wege|kapitel1|besuch`), `schloss` (wave 5 part 2, in the town of `--welt`, or of `--schloss DIR --gut DIR`: the
castle's places, the figure from the tram stop to the workshop and back, the car up the ramp and round the court, no deep fall from any edge; the car and the
figure at the estate). The window's
scripts (headless, never a real window, never the pointer): `start.uis` (the menus, a new game, the HUD, save and load),
`dialog.uis` (the coachman: lines, answers, the quest in the HUD), `werkstatt.uis` (the door, inside, the bench, evening),
`auto.uis` (in, drive, handbrake, out), `springen.uis` (the menu, the loading
screen, a jump), `kamera.uis` (the mouse and the pad's right stick turn the view, the view stays, W turns the figure into it, Esc
frees the pointer and pauses, a dialog frees it, in the car the swing back; a script's run shows where the camera looks and
whether the game holds the pointer in lines of their own), `geschichte/ankunft.uis` and `geschichte/anfang.uis` (wave 5, by hand, they need the whole town: `game2 --welt build/game2-stadt --script FILE`: the arrival watched, the arrival skipped and the story's beginning), `werkbank.uis` (wave 5: one whole repair with the keys, the pointer and the pad by turns), `englisch.uis` (`--lang en`: the menu, the HUD's "12.00 M", the dialog with English quotation marks). modeltool checks the content: `apps/modeltool/tests/werkstatt_passung.uis` (the
workshop's fit, with the inspection sheet), `figur_gang.uis` (the gait's key poses through the motion check), `fahrer_passung.uis` (the figure at the wheel in five
positions of the steering wheel, fit and motion), (wave 5) `geraet_*.uis` (each device of the bench in eight tooth positions, whole and broken
by turns, and the tools: their fit), `zug_*.uis` (the arrival's engine, carriage and suitcase: their fit).
