# Spiel 1 (game1)

The first game of the JFLib game engine ([docs/GAME.md](../../docs/GAME.md), stage G7h; the game's own document:
[docs/GAME1.md](../../docs/GAME1.md)): a fast cartoon multiplayer shooter, free for all with four weapons, in
the browser and on the desktop. "Spiel 1" and `game1` are working names; the user picks the real name later. Part 1
is the playable core: one map, one weapon, rooms by code, bots, the HUD, the start and pause menus. Wave 1 of part 2 gave
every figure four weapons from the start: the Funkenwerfer (quick, hitscan), the Streuer (eight pellets, near), the Werfer
(flying shells that burst) and the Präzisionsgewehr (far, with a zoom); a bot's hit on a player does a tenth. With it came
the sound, computed by the program (no samples), and settings for the mouse, the keys, the picture and the sound. Wave 2a
brought the maps: the Werft again with Boolean cuts (containers to run through, nooks, arches under the Steg), Gassen
(alleys, courtyards and roofs: near and high) and Steinbruch (an open quarry with terraces: far), each with spawn points
for two teams and way points for the bots.

## Run

```sh
python build_rs.py run game1                       # the window: practice against bots, or join a server
python build_rs.py app game1-server                # the server (UDP and WebSocket, 127.0.0.1 unless --bind)
build/win/game1-server.exe --bots 4                # a server whose rooms have four bots
python build_rs.py app game1 --target web          # the browser build, served by the server:
build/win/game1-server.exe --web build/web/game1   #   http://127.0.0.1:27960/
python build_rs.py test game1                      # tests/check.uis, loopback.uis, shot.uis, settings.uis
build/win/game1.exe --mute                         # the window without sound (a run with --script never sounds)
build/win/game1.exe --sounds DIR                   # every sound as a WAV file, a fight and liste.txt, to listen to
build/win/game1.exe --sums                         # the determinism checksums (the same on every target)
build/win/game1.exe --bench                        # the measurements (release build)
node apps/game1/tests/web.mjs -- --sums            # the checksums in the browser's engine (Node)
build/win/game1.exe --client HOST:PORT --clients 3 --secs 60   # headless clients against a server: round trip, jitter,
                                                   #   loss, corrections (--ws, --fire, --leave, --margin, --interp)
node apps/game1/tests/browser.mjs                  # Chrome and Firefox (Playwright) as clients of game1-server --web
build/win/game1.exe --pictures DIR                 # the weapons, a shell and a burst as PNG files (offscreen)
build/win/game1.exe --map-pictures DIR             # every map in the game's look as PNG files (offscreen; DIR/werft/ ...)
build/win/game1.exe --bench-maps                   # every map's triangles and the time of a frame on it
node apps/game1/tests/sound_web.mjs                # the sound in headless, muted Chromium (measured inside the page)
python apps/game1/tools/shaders.py [--check]       # src/upscale.wgsl as SPIR-V words again (src/upscale_spv.rs)
python apps/game1/tools/content.py [--check]       # the maps, figure, weapons and shell from JFScript again (byte for byte)
```

Controls: click into the view to play (that click does not shoot), W A S D by their place on the keyboard, the mouse
looks, left button fires, 1 to 4 or the wheel take another weapon, the right button holds the Präzisionsgewehr's zoom,
R reloads, Space jumps (held: on every landing), Ctrl or C crouches, Shift walks, Tab holds the scoreboard, Esc pauses
(the pointer lock ends). These are the defaults: the settings bind every action again. The menus work with the keyboard
alone.

## Files

| File | What it is |
|---|---|
| `crates/game1_core/` | the game without a GPU, shared with `apps/game1-server`: `rules.rs` (all numbers), `map.rs` (the `.g1m` format, the map's physics world), `guns.rs` (the four weapons as a part of the predicted state), `movement.rs` (the character controller and the weapons behind `game::net::Movement`), `shell.rs` (the Werfer's shells and their bursts), `sim.rs` (the room: `RoomSim`), `bot.rs` (server-side bots), `host.rs` (the server's loop on real sockets) |
| `content/*.jfs` | the maps (`werft.jfs`, `gassen.jfs`, `steinbruch.jfs`; `map::MAPS` gives each its id), the figure (`figur.jfs`, with the Funkenwerfer), the weapons (`streuer.jfs`, `werfer.jfs`, `praezision.jfs`) and the Werfer's shell (`geschoss.jfs`) in JFScript for `apps/modeltool`; `*.g1m` the baked files the game reads |
| `tools/content.py` | modeltool + `game1 --bake` for every script (the pictures without the maps' invisible parts); `--check` rebuilds and compares the bytes |
| `src/app.rs`, `src/settings.rs` | the window: menus, HUD; the settings' pages (keys from the action map, picture, frame limit, volumes) and what they keep |
| `src/sound.rs`, `src/ears.rs` | the synthesiser and the player over lib/game's spatial audio; what a client hears (a correction never repeats a shot) |
| `src/play.rs`, `src/local.rs` | a client while it plays (prediction, effects, HUD state); the practice mode's server in this process |
| `src/shells.rs` | the shells in a client's picture: the others' at the render time, the own one at once |
| `src/scene.rs`, `src/look.rs` | render3d in a `ui.gpu_view`: the toon look C, figures from rigid parts, the weapon in front of the camera, particles |
| `src/upscale.rs`, `.wgsl`, `_spv.rs` | the 3D view drawn smaller and stretched (the setting "Auflösung") |
| `src/bake.rs` | modeltool's `.glb` into `.g1m` |
| `src/pictures.rs` | `--pictures DIR`: the weapons in front of the camera and in a figure's hand, a shot of each, the zoom, a shell, a burst; `--map-pictures DIR`: every map from both teams' spawn points, from above and from its own viewpoints |
| `src/t_*.rs`, `src/bench.rs`, `src/loopback.rs` | the test groups, the measurements, real sockets on 127.0.0.1 |
| `src/client.rs` | `--client`: headless clients played by the bots' minds against a server, on the desktop and in the browser (the measurements of docs/NETCODE.md "Echtes Netz") |
| `tests/` | the scripts `build_rs.py test game1` runs; `web.mjs` runs the console paths in Node; `browser.mjs` the browser as a client of game1-server, `sound_web.mjs` the sound in the browser |
