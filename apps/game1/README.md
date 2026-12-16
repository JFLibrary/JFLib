# Spiel 1 (game1)

The first game of the JFLib game engine ([docs/GAME.md](../../docs/GAME.md), stage G7h; the game's own document:
[docs/GAME1.md](../../docs/GAME1.md)): a fast cartoon multiplayer shooter, free for all or in two teams, in rounds,
with four weapons, in the browser and on the desktop. "Spiel 1" and `game1` are working names; the user picks the real name later. Part 1
is the playable core: one map, one weapon, rooms by code, bots, the HUD, the start and pause menus. Wave 1 of part 2 gave
every figure four weapons from the start: the Funkenwerfer (quick, hitscan), the Streuer (eight pellets, near), the Werfer
(flying shells that burst) and the Präzisionsgewehr (far, with a zoom); a bot's hit on a player does a tenth. With it came
the sound, computed by the program (no samples), and settings for the mouse, the keys, the picture and the sound. Wave 2a
brought the maps: the Werft again with Boolean cuts (containers to run through, nooks, arches under the Steg), Gassen
(alleys, courtyards and roofs: near and high) and Steinbruch (an open quarry with terraces: far), each with spawn points
for two teams and way points for the bots.
Wave 2b brought the modes and the rounds: free for all or Team (Rot against Blau: no damage between team mates, kills count for
the team, spawn points of the team), a round ends at the kill limit (20 kills of a figure, 40 of a team) or after six
minutes, then eight seconds of its end (the winner, the scoreboard, nobody moves) and the next round; the map and the
mode are chosen in the start menu when a room is made (and for the practice); the room's state is one replicated entity
(late joiners learn everything), and a client predicts the standing still and the map switch without a correction.
Wave 3 gave the bots their ways and a difficulty: they go to a destination by the shortest way over the map's way
points, whose links have a kind (level, stairs, ramp, a drop down a ledge; baked from the maps and checked with the
movement itself), climb stairs and ramps to the high places on purpose (the Steg and the Plattform, the roofs of the
Gassen, the quarry's terraces and ridge), hold them a while, go after an enemy they lost from sight; the difficulty
(Leicht, Mittel, Schwer) changes their reaction, aim, tracking, weapons, how often they climb, cover (Schwer, hurt or
reloading, goes out of sight) and what a bot's hit does to a player (a tenth at Leicht and Mittel, two at Schwer). Mittel fights as the bots
before did.
Wave 4 brought game pads (the whole game and the menus, without the pointer lock; a page of the settings for the pad) and
the full screen as a setting (F11).

## Run

```sh
python build_rs.py run game1                       # the window: practice against bots, or join a server
python build_rs.py app game1-server                # the server (UDP and WebSocket, 127.0.0.1 unless --bind)
build/win/game1-server.exe --bots 4                # a server whose rooms have four bots
build/win/game1-server.exe --mode team --map 0     # rooms whose creator chooses nothing play Team on map 0
build/win/game1-server.exe --difficulty hard       #   ... and their bots are Schwer (easy, medium, hard)
python build_rs.py app game1 --target web          # the browser build, served by the server:
build/win/game1-server.exe --web build/web/game1   #   http://127.0.0.1:27960/
python build_rs.py test game1                      # tests/check.uis, loopback.uis, rounds.uis, shot.uis, settings.uis, start.uis, pad.uis
build/win/game1.exe --mute                         # the window without sound (a run with --script never sounds)
build/win/game1.exe --stats                        # the window measures in a room: a line every 10 s (src/stats.rs)
build/win/game1.exe --sounds DIR                   # every sound as a WAV file, a fight and liste.txt, to listen to
build/win/game1.exe --sums                         # the determinism checksums (the same on every target)
build/win/game1.exe --bench                        # the measurements (release build)
node apps/game1/tests/web.mjs -- --sums            # the checksums in the browser's engine (Node)
build/win/game1.exe --client HOST:PORT --clients 3 --secs 60   # headless clients against a server: round trip, jitter,
                                                   #   loss, corrections (--ws, --fire, --leave, --margin, --interp;
                                                   #   --map ID --mode ffa|team --difficulty easy|medium|hard:
                                                   #   the first client's choice)
node apps/game1/tests/browser.mjs                  # Chrome and Firefox (Playwright) as clients of game1-server --web
build/win/game1.exe --pictures DIR                 # the weapons, a shell and a burst as PNG files (offscreen)
build/win/game1.exe --map-pictures DIR             # every map in the game's look as PNG files (offscreen; DIR/werft/ ...),
                                                   #   with the bots' ways from above and where bots went (wege, spuren_*)
build/win/game1.exe --bench-maps                   # every map's triangles and the time of a frame on it
node apps/game1/tests/sound_web.mjs                # the sound in headless, muted Chromium (measured inside the page)
node apps/game1/tests/pad_web.mjs                  # a game pad in headless Chromium and Firefox (a fake Gamepad API)
node apps/game1/tests/browser_window.mjs           # by hand: Chrome, Firefox and game1 in real windows against the server
python apps/game1/tools/shaders.py [--check]       # src/upscale.wgsl as SPIR-V words again (src/upscale_spv.rs)
python apps/game1/tools/content.py [--check]       # the maps, figure, weapons and shell from JFScript again (byte for byte)
```

The start menu: name, server, room code, the map (the names of `map::MAPS`), the mode and the bots' difficulty ("Bots":
Leicht, Mittel, Schwer) for a new room and the practice (kept in the settings: `map`, `mode`, `difficulty`); joining plays
the room's map, mode and difficulty, and the pause menu names them.

Controls: click into the view to play (that click does not shoot), W A S D by their place on the keyboard, the mouse
looks, left button fires, 1 to 4 or the wheel take another weapon, the right button holds the Präzisionsgewehr's zoom,
R reloads, Space jumps (held: on every landing), Ctrl or C crouches, Shift walks, Tab holds the scoreboard (open at the
end of a round), Esc pauses (the pointer lock ends), F11 the full screen (the desktop; the browser keeps its own F11). These
are the defaults: the settings bind every action again. The menus work with the keyboard alone.

With a game pad (Xbox names; a PlayStation or Nintendo pad by the same places): A on a way into a room plays with the pad,
without the pointer lock (that press fires nothing). The left stick walks, the right stick looks, RT fires, LT holds the
zoom, A jumps, B crouches, X reloads, Y or RB the next weapon, LB the one before, the D-pad the four (up, right, down,
left: 1 to 4), the left stick pressed walks quietly, View holds the scoreboard, Menu pauses. In the menus the D-pad or the
left stick walks, left and right change a value, A presses, B goes back (in the pause: plays on), LB and RB change the page
of the settings; the text boxes need the keyboard. The settings' page "Gamepad" has the pad's sensitivity, dead zone and
inversion and lists its buttons.

## Files

| File | What it is |
|---|---|
| `crates/game1_core/` | the game without a GPU, shared with `apps/game1-server`: `rules.rs` (all numbers, the difficulties), `map.rs` (the `.g1m` format, the map's physics world), `guns.rs` (the four weapons as a part of the predicted state), `movement.rs` (the character controller and the weapons behind `game::net::Movement`; among the other figures: they block each other, nobody stands on a head), `crowd.rs` (the figures as capsules of a physics world: the room moves them in id order, a client predicts among the others of its newest snapshot; a free place beside an occupied spawn point), `shell.rs` (the Werfer's shells and their bursts), `sim.rs` (the room: `RoomSim`, free for all or Team, rounds), `round.rs` (the room's state as a replicated entity, the creator's choice, the maps of a room, what a client follows of it), `nav.rs` (the bots' ways: way points, links of a kind, high places, shortest ways), `bot.rs` (the bots' minds and their `Skill` by difficulty), `host.rs` (the server's loop on real sockets) |
| `content/*.jfs` | the maps (`werft.jfs`, `gassen.jfs`, `steinbruch.jfs`; `map::MAPS` gives each its id), the figure (`figur.jfs`, with the Funkenwerfer), the weapons (`streuer.jfs`, `werfer.jfs`, `praezision.jfs`) and the Werfer's shell (`geschoss.jfs`) in JFScript for `apps/modeltool`; `*.g1m` the baked files the game reads |
| `tools/content.py` | modeltool + `game1 --bake` for every script (the pictures without the maps' invisible parts); `--check` rebuilds and compares the bytes |
| `src/app.rs`, `src/settings.rs`, `src/pads.rs` | the window: menus (with the map and the mode), HUD (the round, the team scores, name tags, the end of a round); the settings' pages (keys from the action map, picture, frame limit, full screen, volumes, the game pad) and what they keep; the menus with a game pad |
| `src/sound.rs`, `src/ears.rs` | the synthesiser and the player over lib/game's spatial audio; what a client hears (a correction never repeats a shot) |
| `src/play.rs`, `src/local.rs` | a client while it plays (prediction, effects, HUD state); the practice mode's server in this process |
| `src/shells.rs` | the shells in a client's picture: the others' at the render time, the own one at once |
| `src/scene.rs`, `src/look.rs` | render3d in a `ui.gpu_view`: the toon look C, figures from rigid parts, the weapon in front of the camera, particles |
| `src/upscale.rs`, `.wgsl`, `_spv.rs` | the 3D view drawn smaller and stretched (the setting "Auflösung") |
| `src/bake.rs` | modeltool's `.glb` into `.g1m`, with the bots' links and their kinds (the movement runs each one) |
| `src/pictures.rs` | `--pictures DIR`: the weapons in front of the camera and in a figure's hand, a shot of each, the zoom, a shell, a burst; `--map-pictures DIR`: every map from both teams' spawn points, from above and from its own viewpoints, the bots' ways from straight above and where bots went in a minute |
| `src/t_*.rs`, `src/bench.rs`, `src/loopback.rs` | the test groups, the measurements, real sockets on 127.0.0.1 |
| `src/client.rs` | `--client`: headless clients played by the bots' minds against a server, on the desktop and in the browser (the measurements of docs/NETCODE.md "Echtes Netz") |
| `src/stats.rs` | `--stats`: what the window measures while it plays in a room (a line every 10 s) |
| `tests/` | the scripts `build_rs.py test game1` runs; `web.mjs` runs the console paths in Node; `browser.mjs` the browser as a client of game1-server, `sound_web.mjs` the sound in the browser, `pad_web.mjs` a game pad in the browser; `browser_window.mjs` (by hand) real browser windows and a desktop window against the server |
