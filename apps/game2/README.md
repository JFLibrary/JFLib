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
front of the house next to the workshop. German, English as the second language (`--lang en`). No sound yet (wave 5).

## Run

```sh
python build_rs.py app modeltool                 # once: modeltool bakes the world
python apps/game2/tools/welt.py --release        # the world into build/game2-welt (deterministic; checks orte.jfs against the plan first)
python build_rs.py app game2
build/win/game2.exe                              # the window (build/win/game2-welt links to the bake)
build/win/game2.exe --abend --lang en            # the evening light, the English texts
build/win/game2.exe --check                      # every test group without a window
build/win/game2.exe --sums                       # the checksums of the scripted play
build/win/game2.exe --bilder DIR [--res WxH]     # pictures of the scripted play offscreen, morning and evening
build/release/win/game2.exe --bench              # the GPU's time per frame in three views at 1920 x 1080
python build_rs.py test game2                    # tests/*.uis
```

Without a baked world the window plays the replica of the market around the workshop (game2_core's `welt::nachbau`, drawn as
boxes) with a note in the start menu; the groups `welt` and `bild` are skipped.

**Controls.** W A S D walk along the camera's ground direction, Shift runs, the arrow keys or the right mouse button held turn
the camera (no pointer lock, ever: the pointer stays free), the wheel zooms, E uses what the hint at the bottom names (a door,
a person, the car, the workbench, the drawers, the ledger), in a dialog E, Enter or Space goes on and the keys 1 to 9 (or a
click) answer, Esc pauses. In the car: W throttle, S brake (standing: reverse), A D steer, Space the handbrake, E out.

## The parts

| Where | What |
| --- | --- |
| `crates/game2_core` | the logic without a GPU, a tick a pure function of state and input at 60 Hz (S5): `orte.rs` (the places of the market, from `content/spiel/orte.jfs`), `gang.rs` (standing, walking, running as lib/anim clips from `content/spiel/gang.jfs`, blended by speed, the feet on the ground), `inhalt.rs` (items, quest, dialogs, use rules from `content/spiel/geschichte/`), `welt.rs` (the static world: the cells' collision without the door's leaves, the furniture, the bounds; the replica), `spiel.rs` (the figure with lib/physics' character controller, the camera over the shoulder, the door's two leaves as kinematic boxes, the car with a lib/physics vehicle and an automatic gearbox, the people, lib/game's Usable and story, dialogs, messages), `speicher.rs` (lib/game's save), `ablauf.rs` (a scripted play and its checksum), `daten.rs` (the subset of JFScript the game reads itself) |
| `src/welt.rs` | the baked world on disk: where it is, the pack and the three glTF documents, what the game takes from the workshop's model (its triangles, the things to use by their parts' names, the lamps) |
| `src/szene.rs` | render3d in a ui.gpu_view or offscreen: the cells (lib/game's Streamer, game_render3d's CellScene), the door's leaves found among the cell's instances and turned about their hinges, the workshop's furniture and lamps, the figure and the people skinned on the GPU (their vests in their own colours), the car (body and wheels from the vehicle), the light of the style sample at the GPU's Quality, morning or evening; the replica's boxes |
| `src/app.rs` | the window: start menu, ticks from the clock (none until the cells around the focus are in), the HUD (text widgets on dark plates), the dialog box, the pause menu with save and load, scripted commands for the tests |
| `src/bilder.rs` | `--bilder`, `--bench`, the group `bild` |
| `src/t_*.rs`, `tests/*.uis` | the test groups and the window's scripts (below) |
| `src/locales/ui.tsv` | the texts in German and English (the window's and the story's) |
| `tools/welt.py` | bakes the world: first `lage.jfs` (orte.jfs against the plan), then the market's cells (`content/stadt/markt.jfs`), the workshop's furniture, the figure in its rest pose, the car; the town's anchors as the bake printed them into `welt.txt` |
| `content/spiel/` | the game's own content: `orte.jfs` (every place the game needs from the town, one file), `lage.jfs` (the workshop's frame from the plan, checked against orte.jfs), `gang.jfs` (the gait's key poses), `figur_gang.jfs` (their motion check), `werkstatt.jfs` (the workshop inside), `geschichte/` (items, quest, dialogs, use rules) |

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
bones), `spiel` (the scripted play in the replica: the coachman's watch from the job to the pay, the workshop's door, bench,
drawers and ledger, the creditor, the car; the closed door stops the figure, the door does not shut on one in it, no getting out
of a moving car; twice the same checksum), `speichern` (a save at every mark laid over a new game and played on: the same
state; save, load, save the same bytes; every cut and flipped bits refused), `welt` (the same play in the baked market),
`menu` (every text in German and English, the characters in the fonts), `bild` (the baked world offscreen). The window's
scripts (headless, never a real window, never the pointer): `start.uis` (the menus, a new game, the HUD, save and load),
`dialog.uis` (the coachman: lines, answers, the quest in the HUD), `werkstatt.uis` (the door, inside, the bench, evening),
`auto.uis` (in, drive, handbrake, out), `englisch.uis` (`--lang en`: the menu, the HUD's "12.00 M", the dialog with English quotation marks). modeltool checks the content: `apps/modeltool/tests/werkstatt_passung.uis` (the
workshop's fit, with the inspection sheet), `figur_gang.uis` (the gait's key poses through the motion check).
