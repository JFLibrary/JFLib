# GAMECORE -- der Spielkern

`lib/game` (`jflib-game`, in der Fassade `jflib::game`) ist der Kern der Spiel-Engine ([GAME.md](GAME.md), Stufe G7b,
Entscheidung E9): ein Weltmodell aus Entitäten und Komponenten, ein fester Takt, Eingabe-Aktionen und Kamera-Steuerungen. Die
Brücke zu [`render3d`](RENDER3D.md) ist ein eigenes kleines Crate, `lib/game_render3d` (`jflib-game-render3d`,
`jflib::game_render3d`). Beide ohne Betriebssystem (`#![no_std]`, `#![forbid(unsafe_code)]`, keine fremden Crates); `lib/game`
hängt an `rt`, `plat`, `base` und [`lib/physics`](PHYSICS.md), nicht an einer GPU: Der Server von Spiel 1 rechnet dieselben
Systeme ohne Fenster, unter Linux statisch ohne libc. Wie die Physik rechnet der Kern auf allen Zielen dieselben Bits.

Stand: G7b Teil 2. Teil 1 brachte Weltmodell, Takt, Eingabe, Kameras, Brücke, `apps/gametest` und die Demo `apps/gamedemo`;
seit G7a Teil 2 nimmt die Eingabe auch Gamepads ([Gamepads](#gamepads)). Teil 2 brachte die Messung der beiden Wege des
Spielfensters mit einem Vorschlag ([Spielfenster](#spielfenster-zwei-wege-gemessen)) und dabei die **Schleier** in `lib/ui`
(eine HUD über einer `gpu_view` wird nicht mehr in jedem Bild zurückgelesen), Assets über das VFS im Hintergrund mit Handles
([Assets](#assets)) und Raumklang über den Mischer von `plat::audio` ([Raumklang](#raumklang)).

| Teil | Wo |
| --- | --- |
| Entitäten, Welt, Bündel | [`world.rs`](../lib/game/src/world.rs) |
| Spalten (Sparse-Sets), Versionen | [`sparse.rs`](../lib/game/src/sparse.rs) |
| `Transform`, `Pose`, Interpolation | [`pose.rs`](../lib/game/src/pose.rs) |
| Takt, Systeme, `Game` | [`tick.rs`](../lib/game/src/tick.rs) |
| Eingabe-Aktionen, Maus- und Pad-Einstellungen, Pointer-Lock, Gamepads | [`input.rs`](../lib/game/src/input.rs) |
| Kameras | [`camera.rs`](../lib/game/src/camera.rs) |
| (Teil 2) Assets: Handles, Zustände, Laden im Hintergrund, Entladen | [`assets.rs`](../lib/game/src/assets.rs) |
| (Teil 2) Raumklang | [`audio.rs`](../lib/game/src/audio.rs) |
| Brücke zu render3d | [`lib/game_render3d/src/lib.rs`](../lib/game_render3d/src/lib.rs); (Teil 2) glTF-Modelle und Bilder als Assets, `ModelRef`, `sync_models`: [`models.rs`](../lib/game_render3d/src/models.rs) |
| Tests | [`apps/gametest`](../apps/gametest/README.md): [`world_t.rs`](../apps/gametest/src/world_t.rs), [`tick_t.rs`](../apps/gametest/src/tick_t.rs), [`input_t.rs`](../apps/gametest/src/input_t.rs), [`camera_t.rs`](../apps/gametest/src/camera_t.rs), [`bridge.rs`](../apps/gametest/src/bridge.rs), [`checksum.rs`](../apps/gametest/src/checksum.rs), (Teil 2) [`asset_t.rs`](../apps/gametest/src/asset_t.rs), [`audio_t.rs`](../apps/gametest/src/audio_t.rs), das Fenster der Skripte [`probe.rs`](../apps/gametest/src/probe.rs) |
| Demo | [`apps/gamedemo`](../apps/gamedemo/README.md); (Teil 2) die Messung des Spielfensters: [`bench.rs`](../apps/gamedemo/src/bench.rs) (Weg a), [`own.rs`](../apps/gamedemo/src/own.rs) (Weg b), [`probe.rs`](../apps/gamedemo/src/probe.rs) (Tastendrücke und Bildschirm) |

## Ein Beispiel

```rust
use jflib::game::{ActionKind, ActionMap, Bind, FirstPerson, Game, Input, Pose, Source, Step, Vec3, World};
use jflib::game_render3d::{Bridge, MeshRef};
use jflib::plat::{KC_S, KC_W};

struct Tempo(f64);                                       // eine Komponente: irgendein 'static-Typ
struct Res { input: Input, takt: jflib::game::TickInput, vor: jflib::game::ActionId }

fn gehen(welt: &mut World, r: &mut Res, s: &Step) {      // ein System: eine Funktion je Takt
    let (posen, tempi) = welt.pair_mut::<Pose, Tempo>();
    for (e, mut p) in posen.iter_mut() {
        if let Some(t) = tempi.get(e) {
            p.now.pos.z -= r.takt.value(r.vor) * t.0 * s.dt;
        }
    }
}

let mut karte = ActionMap::new();
let vor = karte.add("forward", ActionKind::Axis, &[Bind::key(KC_W), Bind::scaled(Source::Key(KC_S), -1.0)]);
let mut spiel = Game::new(Res { input: Input::new(karte), takt: Default::default(), vor });
spiel.systems.add("gehen", gehen);
let figur = spiel.world.spawn_with((Pose::at(Vec3::new(0.0, 0.0, 6.0)), Tempo(4.5), MeshRef { mesh, material }));

// je Bild der App (ui): Eingabe hinein, die fälligen Takte, die Szene
spiel.res.input.set_lock(ui.pointer_lock_state());       // sein Ende ist die Pause des Spiels
while let Some(k) = ui.key_event_take() { spiel.res.input.key(k.code, k.down); }
spiel.res.input.buttons(inp.pressed, inp.released);
let (dx, dy) = ui.pointer_motion();
spiel.res.input.motion(dx, dy);
if spiel.res.input.take_lock_request() { ui.pointer_lock(true); }   // der Klick dafür löst nichts aus
for _ in 0..spiel.clock.advance_to(plat::task::now_us() * 1000) {
    spiel.res.takt = spiel.res.input.tick();
    spiel.step();
}
spiel.res.input.end_frame();
bridge.sync(&spiel.world, &mut scene, spiel.alpha())?;   // nur Geändertes, bei alpha zwischen zwei Takten
```

## API-Überblick

- **Welt** (`World`): `spawn`, `spawn_with((a, b, ..))` (Tupel aus 1 bis 6 Komponenten, `Bundle`), `despawn` (nimmt alle
  Komponenten), `alive`, `len`, `entities()` (`Entities`: `iter` in Index-Reihenfolge, `at`, `slots`), `insert` (false für eine
  tote Entität), `remove`, `get`, `get_mut` (`Mut<T>`), `has`, `register`, `column::<T>()` (`Option<&SparseSet<T>>`),
  `column_mut::<T>()`, `pair_mut::<A, B>()` (zwei Spalten zum Schreiben), `columns()` (Name und Zahl je Spalte),
  `sort_columns()`, `begin_tick()`, `tick()`, `pose_mark()`. `Entity` (`index`, `generation`, `to_bits`, `from_bits`,
  `Entity::NONE`).
- **Spalte** (`SparseSet<T>`, auch allein nutzbar): `insert`, `remove`, `get`, `get_mut`, `contains`, `position`, `touch`,
  `clear`, `entities()`, `values()`, `versions()`, `iter()`, `iter_mut()`, `version()`, `changed_at`, `changed_since(v)`,
  `changed_mut_since(v)`, `removals()`, `sort()`, `index_bytes()`. `Mut<'a, T>`: `Deref`, `DerefMut` (stempelt), `untracked()`.
- **Lage** (`Transform { pos: Vec3, rot: Quat, scale: [f32; 3] }`, `IDENTITY`, `at`, `new`, `scaled`, `lerp`), `Pose { now,
  prev }` (`new`, `at`, `teleport`, `moving`, `interpolate(alpha)`), `nlerp`. `Vec3` und `Quat` sind die von `lib/physics`.
- **Takt**: `FixedTick` (`new(rate)`, `Default` 60 Hz, `with_max_steps`, `advance_to(now_ns)`, `advance_by(elapsed_ns)`,
  `alpha`, `dt`, `rate`, `max_steps`, `dropped_ns`, `reset`), `DEFAULT_RATE` (60), `DEFAULT_MAX_STEPS` (8), `Step { tick, dt }`,
  `System<R>` (`fn(&mut World, &mut R, &Step)`), `Systems<R>` (`add`, `add_before`, `remove`, `run`, `names`), `Game<R> { world,
  res, systems, clock }` (`new`, `frame(now_ns)`, `step`, `alpha`).
- **Eingabe** (`game::input`, die Typen auch an der Wurzel): `Source::{Key(KC_*), Mouse(b), WheelUp, WheelDown, MouseX, MouseY,
  Wheel, PadButton(plat::PAD_*), PadAxis(a), PadDir(a, positiv)}` (`#[non_exhaustive]`; `name`, `parse`, `label`, `label_for(PadStyle)`,
  `is_motion`, `is_pad`), `MOUSE_LEFT` bis `MOUSE_X2`, `Bind { source, scale }`
  (`new`, `scaled`, `key`, `text`, `parse`), `ActionKind::{Button, Axis, Motion}` (`takes`), `ActionId` (`index`), `ActionMap`
  (`add(name, kind, defaults)`, `find`, `name`, `kind`, `binds`, `defaults`, `bind`, `unbind`, `set_binds`, `reset`,
  `reset_all`, `users`, `ids`, `store`, `load`), `MouseSettings { sensitivity, invert_x, invert_y, factor }` (`DEFAULT`,
  `motion_factor`, `radians_per_unit`, `store`, `load`), `DEGREES_PER_COUNT` (0,022), `platform_motion_factor()`,
  `FACTOR_WINDOWS`, `FACTOR_LINUX`, `FACTOR_MACOS`, `FACTOR_BROWSER`, `FACTOR_OTHER`, `PadSettings { sensitivity, dead_zone, curve,
  invert_x, invert_y }` (`DEFAULT`, `stick`, `look`, `store`, `load`), `TURN_RATE` (180°/s), `PAD_DIR_PRESS` (0,5),
  `PAD_DIR_RELEASE` (0,4), `Device::{KeyboardMouse, Pad}`. `Input`: hinein `key`, `button`, `buttons`
  (die Masken von `UiInput`), `motion`, `wheel`, `set_lock`, `plat_event`, `release_all`, `pad_frame(pads, dt)`; je Bild `down`, `pressed`, `released`,
  `axis`, `motion_of`, `end_frame`; je Takt `tick() -> TickInput` (`get`, `down`, `pressed`, `released`, `value`, `states`;
  `ActionState { down, pressed, released, value }`); der Lock `playing`, `lock`, `take_lock_request`, `take_pause`, `pauses`,
  `set_require_lock`; das Pad `active_pad`, `pin_pad`, `pinned_pad`, `pad_playing`, `device`, `pad_held`, `pad_stick`,
  `pad_settings`, `set_pad_settings`; `start_capture`, `take_capture`, `capturing`; `edit_map`, `map`, `mouse`, `set_mouse`, `key_held`,
  `button_held`; `store`, `load`.
- **Kameras** (`game::camera`): `View { eye, forward, up }` (`look_at`, `right`), `FirstPerson { eye, yaw, pitch, pitch_limit }`
  (`look`, `forward`, `rotation`, `walk_dir`, `view`), `Follow { target, yaw, pitch, distance, min_distance, max_distance,
  pitch_min, pitch_max }` (`look`, `zoom`, `eye`, `view`, `view_in(&physics::World, &Filter, radius)`), `FreeFly { eye, yaw,
  pitch, pitch_limit, speed }` (`look`, `fly`, `view`), `basis`, `yaw_pitch_of`, `walk_dir`, `wrap_angle`, `PITCH_LIMIT` (89°).
- **Brücke** (`game_render3d`): `MeshRef { mesh, material }`, `Bridge` (`new`, `sync(&World, &mut Scene, alpha) -> SyncStats {
  added, removed, switched, moved, visited }`, `instance`, `len`, `mesh_users`, `material_users`, `reset`, `clear`,
  `retire_mesh`, `retire_material`, `collect(&mut Renderer)`, `retired`, `follow(&mut Scene, eye)`, `set_origin_step`,
  `origin_step`, (Teil 2) `sync_models(&World, &mut Scene, alpha, &Models)`, `model_entities`), `ORIGIN_STEP` (512 m),
  `camera(&View, fov_y, aspect, near, far)`, `transform(&Transform)`.
- **Assets** (Teil 2, `game::assets`): `Asset` (`decode(bytes, files) -> Result<Self, String>`), `Bytes`, `Assets<T>` (`new(Loading)`,
  `Default`, `load(path) -> Handle<T>`, `insert(name, value)`, `state`, `state_of`, `get`, `get_id`, `error`, `path`, `refs`,
  `refs_of`, `len`, `ids`, `stats -> AssetStats`, `reload`, `set_linger`, `update() -> Vec<Change>`, `wait_idle`, `mode`),
  `Loading::{Background, Frames { budget_us }}` (`default_for_target`), `State::{Loading, Ready, Failed}`, `Handle<T>` (`id`,
  Clone zählt), `AssetId { index, generation }`, `Change::{Ready, Failed, Unloaded}`, `sibling(path, rel)`. In
  `game_render3d`: `Model` (glTF), `Image` (PNG, JPEG; `IMAGE_PIXELS`), `ModelRef { model }`, `Models` (`update(&Assets<Model>,
  &[Change], &mut Renderer) -> ModelStats`, `parts`, `serial`, `made`, `version`, `reset`), `Part { mesh, material, local }`,
  `Textures` (`update`, `texture`, `reset`, `linear`, `nearest`).
- **Raumklang** (Teil 2, `game::audio`): `Attenuation { near, far, rolloff }` (`DEFAULT`, `linear`, `gain(d)`), `Rolloff::{Linear,
  Inverse(r)}`, `gains(&View, at, volume, &Attenuation) -> Gains { left, right, distance, pan, gain }`, `PAN_RADIUS`, `Emitter`
  (Komponente: `new(Sound)`, `with_volume`, `with_attenuation`, `looping`, `playing`, `finished`, `restart`, `stop`, `gains`),
  `SpatialAudio` (`new`, `set_listener(&View)`, `listener`, `master`, `update(&mut World, alpha, &mut dyn Mixer) -> AudioStats`,
  `play_at(sound, at, volume, att, mixer)`, `stop_all`), `Mixer` (`Speakers`, `plat::audio::MixTest`), `AudioStats`. In
  `plat::audio`: `Voice::set_gains(left, right)`, `play_gains(&Sound, left, right)`, `MixTest` (Tests).

Konventionen wie in `lib/physics` und `render3d`: Meter, rechtshändig, Y oben; Gier 0 und Nicken 0 blicken nach −Z, Gier dreht um
+Y (positiv nach links, `Quat::from_yaw_pitch`), Nicken um das gedrehte +X (positiv nach oben). Bewegung der Maus kommt nach
rechts und unten positiv an; `look(dx, dy)` dreht nach rechts und unten (Gier −= dx, Nicken −= dy).

## Entscheidungen

### Die Brücke als eigenes Crate

GAME.md verlangt, dass `lib/game` `render3d` nur in einem Brückenmodul kennt, damit ein Server ohne GPU läuft. Zwei Wege waren
offen: ein Cargo-Feature `render3d` in `lib/game`, das das Modul einschaltet, oder ein kleines eigenes Crate. **Gewählt ist das
eigene Crate**, aus drei Gründen:

- **Cargo vereinigt die Features eines Crates über alles, was ein `cargo build` baut.** `build_rs.py` baut eine App und ihre
  `BINS` in einem Lauf (unter Windows auch die statischen und die glibc-Programme gemeinsam), und Spiel 1 wird Client und Server
  im selben Workspace haben. Mit einem Feature bekäme der Server `lib/game` mit eingeschaltetem `render3d`, also `render3d`,
  `gpu` und deren Linker-Anweisungen (Metal-Frameworks auf Apple, die Vulkan-Teile) in sein Programm, auch wenn er die Brücke nie
  ruft. Ein Crate, das der Server nicht nennt, kommt nie in seinen Abhängigkeitsgraphen.
- **Die Bibliothek hat außer `std` und `unwind` keine Features**, und die Fassade lädt alles ohne Features
  ([CRATES.md](CRATES.md)). Ein eigenes Crate passt dazu, die Fassade nennt es einfach.
- **Die Grenze ist im Code sichtbar**: `lib/game` hat keine Zeile, die eine GPU kennt; was zeichnen will, nennt
  `game_render3d`.

Der Preis: ein Crate mehr auf crates.io und in der Fassade, und GAME.md spricht noch vom „Brückenmodul“ (Vorschlag für den Plan im
Bericht dieses Laufs).

### Weltmodell: Sparse-Sets mit Generationen

- **Entitäten** sind ein Index und eine Generation (je `u32`). `despawn` zählt die Generation des Platzes hoch und legt ihn auf
  eine Freiliste; `spawn` nimmt den zuletzt frei gewordenen (LIFO). Eine alte Id trifft deshalb nie die neue Entität desselben
  Platzes: `insert` gibt false, `get`, `get_mut`, `remove` finden nichts, `despawn` tut nichts. Ein Platz, dessen Generationen
  aufgebraucht sind (2³² − 1), wird nie wieder vergeben.
- **Komponenten** liegen je Typ in einer Spalte (`SparseSet<T>`): drei dichte Felder (Entität, Wert, Version) und ein
  dünner Index Entität → Platz, in Seiten zu 1024 Einträgen, die erst entstehen, wenn eine Entität der Seite einen Wert bekommt
  (eine Spalte mit einer Entität bei Index 999 999 kostet eine Seite, keine 4 MB). Einfügen hängt an, Entfernen setzt den letzten
  Eintrag in die Lücke: alles O(1). Der Index prüft die ganze Entität, eine fremde Generation findet nichts.
- **Kein Archetyp, kein Scheduler** (G7b: bis eine Messung sie verlangt). Ein System nimmt die Spalten, die es braucht; ein
  Verbund läuft über die kleinere Spalte und sucht in der anderen nach (`pair_mut` gibt zwei Spalten zum Schreiben). Die Welt
  findet eine Spalte über ihre `TypeId` in einer sortierten Liste; das ist nur ein Nachschlagen, iteriert wird dort nie.
- **Reihenfolge**: Entitäten iterieren nach Index, Werte in der Reihenfolge ihrer Spalte, und die folgt allein aus der Folge der
  Operationen (anhängen, Lücke mit dem letzten füllen), nie aus Adressen oder Hashes. Zwei Welten mit derselben Geschichte
  iterieren gleich, auf jedem Ziel. Eine Welt, die anders entstand (ein Client baut sie aus Schnappschüssen), bekommt mit
  `sort_columns` die kanonische Reihenfolge nach Index; der Test `canonical` zeigt es. Gegenweg wäre, die Spalten immer sortiert zu
  halten: Einfügen und Entfernen in der Mitte kosteten dann O(n).
- **Versionen**: Jede Spalte zählt ihre Änderungen; ein Einfügen, ein Schreiben durch `Mut` (nur `DerefMut`, Lesen nicht),
  `touch` und was `iter_mut` beschreibt, bekommen eine neue Version. Wer die Welt beobachtet (die Brücke, später die
  Schnappschüsse des Netzes in G7e), merkt sich die zuletzt gesehene Version und fragt `changed_since`; `removals()` zählt, was
  ging. Eine Version ist ein `u64`, ein Überlauf ist nicht zu erreichen.

### Takt und Interpolation

- **Exakt**: Der Akkumulator hält Nanosekunden mal Rate in einer 128-Bit-Zahl, ein Takt nimmt 10⁹ davon. 60 Hz verliert so
  nichts an den 16,666… ms eines Takts; nach einer Stunde in Schritten von 1 ms stimmt die Zahl der Takte genau (Test `tick`).
- **Kappe**: Höchstens 8 Takte je Aufruf (`with_max_steps`); was ein hängendes Bild darüber hinaus brächte, fällt weg
  (`dropped_ns`), der Rest eines Takts bleibt für das Alpha. `reset` vergisst die Uhr, damit eine Pause nicht nachgeholt wird.
- **Die Zeit kommt von außen**: `advance_to(now_ns)` mit `plat::task::now_us`, das in einem Lauf ohne Fenster der virtuellen
  Uhr des Skripts folgt. Tests geben eigene Zahlen. Eine Uhr, die zurückgeht, steht still.
- **Interpolation**: `Pose` hält `now` (was die Systeme schreiben) und `prev` (den Stand am Anfang des Takts). Ein Bild zeigt
  `prev.lerp(now, alpha)`: Positionen und Skalen gerade, Drehungen per `nlerp` auf dem kürzeren Weg. `World::begin_tick` setzt
  `prev = now` nur für die Posen, die im Takt davor geschrieben wurden (eine Version neuer als `pose_mark`): Eine Welt stehender
  Dinge kostet einen Durchlauf über ihre Versionen, kein Kopieren. `teleport` springt ohne Zwischenbilder.
- **Systeme** sind Funktionen `fn(&mut World, &mut R, &Step)` in der Reihenfolge, in der sie hinzukamen (`add_before` für eine
  andere). `R` ist alles, was keine Komponente ist (die Physik-Welt, die Eingabe des Takts, die Karte).

### Eingabe

- **Aktionen statt Tasten**: Ein Spiel fragt „vor“ oder „feuern“, nicht „W“. Drei Arten: `Button` (gedrückt, losgelassen,
  gehalten), `Axis` (die Skalen der gehaltenen Quellen, −1 bis 1: W +1, S −1) und `Motion` (rohe Bewegung, summiert).
- **Tasten nach Lage**: `Source::Key` hält die USB-HID-Usage (`KeyEvent::code`, `plat::KC_*`), nie das Zeichen. WASD liegt
  auf einer französischen Tastatur auf Z Q S D und bleibt dieselbe Bindung (Skript `input.uis`). In Menüs zeigt `label()` die
  Beschriftung der Belegung (`plat::key_label`: „Z“ für `KC_W` auf einer französischen Tastatur); wo das System nichts sagt
  (Browser, Telefone), der Name ohne „Key“/„Digit“. Mausquellen haben deutsche Texte, die eine App über ihren Katalog übersetzt.
- **Der Pointer-Lock** (Entscheidungen des Nutzers vom 18.11.2026): Solange das Spiel den Lock braucht (`require_lock`, Vorgabe)
  und nicht hat, löst keine Aktion aus. Ein Mausdruck fragt nach dem Lock (`take_lock_request`; die App ruft im selben Bild
  `ui.pointer_lock(true)`, der Browser gewährt ihn nur aus einem Druck heraus) und wird mitsamt seinem Loslassen verschluckt: Der
  Klick, der das Spiel beginnt, schießt nicht. Wartet der Lock (`Pending`, im Browser bis zum nächsten Druck), wird auch dieser
  Druck verschluckt. Esc gehört dem Lock und kommt beim Spiel nie an; das Spiel sieht nur, dass der Lock endet (`set_lock` mit
  `ui.pointer_lock_state()` oder `E_POINTER_LOCK` über `plat_event`), und nimmt das als Pause (`take_pause`): Alles Gehaltene wird
  losgelassen (die Aktionen melden es), Bewegung verfällt, auch bei Fokusverlust nichts klemmt. Tasten, die in der Pause gedrückt
  werden, zählen nach dem nächsten Klick als gehalten, ohne „gedrückt“ (wer beim Zurückklicken Feuer hält, schießt nicht). Ohne
  Lock auf dem Ziel (`Unsupported`, Telefone) spielt das Spiel ohne ihn; `set_require_lock(false)` für Spiele ohne Mausblick.
- **Bild und Takt**: Ereignisse kommen mit den Bildern, die Simulation läuft in Takten. Jede Aktion zählt Drücken, Loslassen und
  Bewegung zweimal: fürs Bild (`end_frame` leert, die Kamera dreht je Bild) und für den Takt (`tick()` nimmt). Ein Druck zwischen
  zwei Takten erreicht den nächsten, auch wenn das Bild keinen hatte; ein Tippen zwischen zwei Takten ergibt einen Takt mit
  gehalten, gedrückt und losgelassen. Eine Achse liest die Tasten, die im Moment der Frage gehalten sind.
- **Gamepads**: siehe [Gamepads](#gamepads).
- **Gespeichert** in einer Einstellungsdatei der Bibliothek: `Input::store(ini, "input")` und `load` schreiben in einen
  Abschnitt einer `base::Ini`, mit `base::Settings` in deren freien Teil (`settings.ini_mut()`, was auch `apps/prefstest`
  benutzt). Wie dort steht nur, was von der Vorgabe abweicht: `bind.NAME=KeyD -KeyA` (Name der Quelle wie `KeyboardEvent.code`,
  `-` für die Skala −1, `*0.5` für andere, `none` für keine; Pads `PadA`, `PadRT`, `PadLeftX`, `PadLeftY-`), `sensitivity`,
  `invert_x`, `invert_y`, `motion_factor`, für das Pad `pad_sensitivity`, `pad_dead_zone`, `pad_curve`, `pad_invert_x`,
  `pad_invert_y`. Eine neue Vorgabe erreicht so jeden, der sie nie geändert hat; Unlesbares wird ausgelassen und gezählt.

### Gamepads

G7a Teil 2. `plat` liefert die Pads in einer Belegung, der „standard“-Belegung der W3C-Gamepad-API ([GUIDE.md §39](GUIDE.md)): 17
Knöpfe mit analogen Werten (die Trigger `PAD_LT` / `PAD_RT`), zwei Sticks von −1 bis 1, rechts und unten positiv, ohne tote Zone,
dazu die Knöpfe, die seit dem letzten Lesen herunter- und hochgingen. `Input::pad_frame(ui.gamepads(), dt)` nimmt sie einmal je
Bild (ein Spiel mit eigenem Fenster: `plat::pads()`), `dt` ist die Zeit seit dem Bild davor in Sekunden.

- **Quellen**: `PadButton(b)` (gedrückt und losgelassen wie eine Taste; in einer Achse sein analoger Wert mal die Skala, ein Trigger
  als Gas), `PadAxis(a)` (die Achse eines Sticks nach der toten Zone: in einer `Axis` ihr Wert −1 bis 1, in einer `Motion` dreht
  sie), `PadDir(a, positiv)` (eine Richtung eines Sticks als Knopf: gedrückt ab 0,5, losgelassen unter 0,4, damit sie an der
  Schwelle nicht flattert). Ein `Button` nimmt Knöpfe und Richtungen, eine `Axis` alle drei, eine `Motion` die Achsen. Menüs zeigen
  `label_for(pad.style)`: Xbox A B X Y, LB RB LT RT, Ansicht, Menü (auch für Pads ohne bekannten Stil), PlayStation Kreuz, Kreis,
  Quadrat, Dreieck, L1 R1 L2 R2, Create, Options, Nintendo nach der Lage B A Y X, L R ZL ZR, Minus, Plus.
- **Tote Zone, radial**: Beide Achsen eines Sticks zusammen, nicht jede für sich (sonst rastet ein schräger Stick auf die Achsen
  ein): bis `dead_zone` (Vorgabe 0,15) vom Mittelpunkt ist der Stick in Ruhe, der Rest des Wegs wird auf 0 bis 1 gestreckt, in
  derselben Richtung; über 1 (die Ecken eines eckigen Sticks) bleibt er bei 1.
- **Blicken mit dem Stick**: eine `Motion` dreht um `TURN_RATE` (180°/s) × `sensitivity` bei vollem Ausschlag, der Ausschlag nach
  der toten Zone hoch `curve` (Vorgabe 2: langsam nahe der Mitte zum Zielen, schnell am Rand; 1 linear, bis 4), mal `dt` des Bilds
  (höchstens 0,25 s, ein hängendes Bild dreht nicht weit). Das Ergebnis ist in Radiant wie die Maus, beide zählen in derselben
  Aktion zusammen; `invert_x` / `invert_y` drehen das Vorzeichen. Laufen mit dem Stick bleibt linear.
- **Welches Pad**: Ein Pad treibt die Eingabe eines Spielers: das zuletzt benutzte. Ein Knopfdruck macht ein Pad zum aktiven (auch
  ein anderes als das bisherige; dessen gehaltene Knöpfe werden losgelassen, die gehaltenen des neuen zählen erst nach dem
  Loslassen), ein Stick außerhalb der toten Zone nur, wenn noch keins aktiv ist: Ein driftender Stick auf dem Tisch stiehlt nichts.
  Für geteilten Bildschirm hält `pin_pad(Some(i))` eine `Input` auf Pad i. `device()` sagt, was zuletzt benutzt wurde (Tastatur
  und Maus oder Pad), für die Hinweise im Spiel.
- **Spielen ohne Pointer-Lock** (Vorschlag dieses Laufs, siehe Fragen an den Nutzer): Ein Pad braucht keinen Lock. Drückt man einen
  Pad-Knopf, während das Spiel nicht spielt, spielt es mit dem Pad (`pad_playing`); dieser Druck löst wie der Klick des Locks
  nichts aus, sein Loslassen auch nicht. Die Maus fragt mit ihrem ersten Druck weiter nach dem Lock (verschluckt); kommt der Lock,
  endet das Spielen mit dem Pad, sein Ende pausiert wie bisher. Tasten wirken beim Spielen mit dem Pad (Esc kommt dann beim Spiel
  an, weil kein Lock es nimmt). Geht das aktive Pad beim Spielen mit dem Pad weg, ist das die Pause. Nach einer Pause zählt ein
  gehaltener Pad-Knopf erst wieder, wenn er losgelassen wurde.
- **Bild und Takt**: Die Knöpfe zählen Drücken und Loslassen wie Tasten; ein Tippen zwischen zwei Bildern (der Schnappschuss hat
  es in `down` und `up`, aber nicht in `pressed`) ist ein Drücken und ein Loslassen im selben Bild; die Drehung des Sticks geht
  in die Bewegung des Bilds und des Takts.
- **Fokus**: `plat` meldet nichts gedrückt, solange kein Fenster der App aktiv ist; die Aktionen lassen dann los.

### Einheiten der rohen Bewegung und die Faktoren je Plattform

`ui.pointer_motion` und `plat::win_raw_motion_take` liefern, was die Plattform hat (G7a Teil 1, [GUIDE.md §39](GUIDE.md)). Damit
eine Empfindlichkeit überall ähnlich dreht (Entscheidung vom 18.11.2026), rechnet `Input` jede Bewegung in **Zählwerte einer Maus
mit 1000 dpi** um, mal einem Faktor je Plattform (`platform_motion_factor`, überschreibbar mit `MouseSettings::factor`):

| Plattform | Einheit von `pointer_motion` | Faktor | Warum |
| --- | --- | ---: | --- |
| Windows | Zählwerte der Maus (Raw Input); absolute Geräte (Remote-Desktop, Tablett, manche VMs) in Pixeln | 1,0 | die Bezugseinheit |
| Linux, X11 | rohe Werte des Geräts (`XI_RawMotion`), absolute Geräte in Pixeln | 1,0 | dieselben Zählwerte |
| Linux, Wayland | unbeschleunigt (`dx_unaccel`), libinput normiert auf 1000 dpi | 1,0 | genau die Bezugseinheit |
| macOS | Punkte nach der Beschleunigung des Systems (`deltaX`) | 2,5 | geschätzt: macOS nimmt eine Maus als 400 dpi und bewegt den Zeiger bei Verstärkung 1 um 96 Punkte je Zoll, bei mittlerer Geschwindigkeit etwa 1,7-fach: rund 0,4 Punkte je Zählwert einer 1000-dpi-Maus |
| Browser | `movementX/Y`: roh mit `unadjustedMovement` (Chrome unter Windows und macOS), sonst CSS-Pixel nach der Beschleunigung | 1,0 | roh: Zählwerte; CSS-Pixel bei mittlerer Geschwindigkeit etwa einer je Zählwert |
| Android, iOS | kein Lock (`Unsupported`), keine Bewegung | 1,0 | – |

Die Faktoren außer macOS folgen aus den Einheiten; ob sich derselbe Wert auf allen Plattformen gleich anfühlt, prüft der Nutzer
von Hand (G7b Teil 2). Was ein Faktor nicht ausgleichen kann: die dpi der eigenen Maus unter Windows und X11 (eine 1600-dpi-Maus
dreht 1,6-mal so schnell wie unter Wayland, das sie auf 1000 normiert, wie in jedem Spiel unter Windows), die Beschleunigung unter
macOS und im Browser ohne `unadjustedMovement` (schnelle Bewegungen drehen weiter), ein `devicePixelRatio` ≠ 1 im Browser ohne
`unadjustedMovement`.

**Empfindlichkeit**: Der Wert einer Motion-Aktion ist Zählwerte × Faktor × `sensitivity` × 0,022° (`DEGREES_PER_COUNT`, das
`m_yaw` von Quake und Source) in Radiant; Empfindlichkeiten lesen sich also wie in diesen Spielen (1 000 Zählwerte bei 1,0 sind
22°). `invert_x` und `invert_y` drehen das Vorzeichen der Mausachsen. Das Mausrad als Motion zählt Rasten, ohne Empfindlichkeit.

### Kameras

`FirstPerson` (Auge, Gier, Nicken, Nicken bis ±89°), `Follow` (eine Umlaufbahn um ein Ziel im Abstand 0,5 bis 50 m, Zoom 10 %
je Raste, `view_in` holt das Auge vor eine Wand: eine Kugel von `radius`, vom Ziel zum Auge durch eine `physics::World`
geschoben) und `FreeFly` (fliegt, wohin es blickt, Geschwindigkeit in m/s). Alles in `f64`, Sinus und Kosinus aus
`physics::math` (die portablen von `rt`): dieselben Bits auf jedem Ziel, wie es die Simulation eines Servers braucht. `walk_dir`
gibt eine Richtung auf dem Boden aus zwei Achsen, höchstens 1 lang (schräg ist nicht schneller).

### Die Brücke zu render3d

- **Was gezeichnet wird**: eine Entität mit `MeshRef { mesh, material }`, an ihrer `Pose` (ohne Pose am Ursprung). Die Ids
  sind die des Renderers; nach einem verlorenen Gerät baut die App den Renderer neu (ein frischer Renderer zählt seine Meshes
  wieder 0, 1, 2, …), `reset` vergisst die Instanzen, der nächste `sync` legt alle neu an.
- **Nur Geändertes**: `sync` fragt die Versionen der Spalten `MeshRef` und `Pose`. Neue `MeshRef` werden `Scene::add`,
  geänderte `set_mesh` und `set_material`; zählt die Spalte `MeshRef` neue Entfernungen, geht die Brücke einmal über ihre eigenen
  Einträge und nimmt, was weg ist (`Scene::remove`). Posen, die seit dem letzten `sync` geschrieben wurden oder im letzten Takt
  sich bewegten (neuer als `pose_mark`, also zwischen zwei Ständen), werden bei `alpha` geschrieben, aber nur, wenn sich die
  Transformation gegenüber der zuletzt geschriebenen ändert. Bewegte sich im letzten Takt etwas, kostet eine stehende Pose je
  Bild einen Vergleich ihrer Version; hat sich keine Spalte geändert, gibt es keinen Durchlauf.
- **Der Ursprung folgt der Kamera**: `follow` setzt `Scene::set_origin` auf das Auge, gerundet auf 512 m (`ORIGIN_STEP`, eine
  Zweierpotenz hält die Positionen exakt), sobald das Auge auf einer Achse mehr als einen Schritt vom Ursprung entfernt ist.
  `f32` hat bei 1 km einen Schritt von 0,06 mm; ein neuer Ursprung schickt alle Instanzen einmal (render3d).
- **Entfernen**: Instanzen gehen mit `Scene::remove`. Meshes und Materialien, mit denen das Spiel fertig ist (eine Karte
  verlassen), gibt es mit `retire_mesh` / `retire_material` frei; `collect` ruft die neuen `Renderer::remove_mesh` und
  `remove_material` (G7f), sobald keine Instanz der Brücke sie mehr nutzt, nach dem `sync` und vor dem nächsten `prepare`. Was
  render3d verweigert (eine andere Szene nutzt es, ein Mesh nimmt es als Detailstufe), bleibt vorgemerkt.
- **(G7i, Spiel 2) Figuren aus starren Teilen**: `Figure` hält je Teil einer Figur (ein Mesh an einem Knochen von `lib/anim`)
  eine Instanz; `update(&mut szene, &ort, &modell)` schreibt Ort · Knochen · Versatz, nur wo sich etwas geändert hat. Noch ohne
  Komponente für die Welt: Das Spiel hält seine Figuren selbst ([ANIM.md](ANIM.md#figuren-aus-starren-teilen)).

### Die Demo

`apps/gamedemo`: ein Boden, Kisten im Ring, eine Mauer, Stufen, vier drehende Würfel über den Köpfen; `ui.gpu_view` mit
`AF_GPU_3D` über das Fenster, darunter eine Statuszeile. Ein Klick in die Ansicht fängt den Zeiger (und schießt nicht), WASD nach
Lage (Umschalt links rennt), die Maus schaut, Esc pausiert: Die Simulation steht, die Uhr holt nichts nach. Der Läufer ist eine
Kapsel, die ein Cast durch `lib/physics` an den Kisten stoppt und entlanggleiten lässt (der richtige Character-Controller ist
G7c Teil 2). Die Welt lebt im Inhalt der Ansicht; das Bild der App speist die Eingabe und lässt die Takte laufen, `draw` des
Inhalts gleicht die Welt bei `alpha` in die Szene ab. Weitere Bilder holt ein Timer (`ui.timer(1, 1)`, `UIC_TIMER` →
`ui.invalidate()`): ein `invalidate` in jedem `frame` hält die UI nach acht Bildern an (`need_after_passes`).

Seit Teil 2 liegt eine HUD über der Ansicht (Fadenkreuz, ein Balken mit Zahl, ein Feld mit Takt und Bildern je Sekunde, von
`lib/ui` gezeichnet: Schleier), vier Leuchtfeuer sind ein glTF-Modell (`assets/beacon.gltf`, `app://`, seine Textur ein PNG darin),
das `Assets` im Hintergrund lädt und die Entitäten mit seinem `ModelRef` zeigen, sobald es auf der GPU ist, und ein drehender
Würfel brummt (ein `Emitter` mit einem erzeugten Ton), zu hören über `SpatialAudio` von der Kamera aus, solange das Spiel läuft
(nicht in Skripten; `PERMISSIONS`: `audio.output`). `gamedemo --bench view|own` misst das Spielfenster (unten).

### Spielfenster: zwei Wege gemessen

GAME.md verlangt zwei Wege, gemessen mit Eingabe bis Bild und Bildabstand: **(a)** eine `gpu_view` über das ganze Fenster, die
UI für HUD und Menüs darüber (der Weg von Spiel 1 und der Demo), **(b)** eine eigene Swapchain mit der UI als Textur über dem Bild.
Gebaut in der Demo: `gamedemo --bench view` ist (a), `gamedemo --bench own` ist (b) (ein Fenster von `plat`, ein Gerät auf Stufe
Voll auf dem schnellsten Adapter, die Swapchain mit zwei Bildern in Arbeit, render3d direkt in ihr Bild, die HUD als Textur mit
vormultipliziertem Alpha in einem Durchgang darüber). Beide zeichnen dieselbe Welt mit einer HUD derselben Lage (Fadenkreuz,
Balken, Feld), die Kamera dreht sich gleichmäßig wie ein Blick mit der Maus.

**Was die HUD in Weg (a) kostete — und warum.** Spiel 1 fand: Mit einer HUD über der Ansicht wird im Fenster jedes Bild
zurückgelesen. Der Grund lag in `lib/ui` (`gpu_out.rs`, „Views“): Die Ausgabe zeichnet eine Ansicht nur in den Zellen, in denen sie
oben liegt; jede Zelle, in der etwas der Grundebene über ihr liegt (Text, ein durchscheinendes Feld), zeichnete die CPU über dem
Bild der Ansicht, und dafür las deren `Draw` jedes neue Bild zurück (die ganze Textur, gewartet: 1,3 ms bei 1200 × 700), dann
wurden die Zellen neu gezeichnet und hochgeladen, obwohl sich in ihnen nur die Ansicht geändert hatte. Vermeidbar: **Schleier**
([GPU.md, „G7b: Schleier“](GPU.md#3d-ansicht-g5e1)). Die CPU zeichnet, was über der Ansicht liegt, einmal über Schwarz (K) und
einmal über Weiß; die Ausgabe zeichnet die Zelle als K + T · Ansicht mit T = Weiß − Schwarz, das „over“ der CPU auf eine Stufe
genau. Ein neues Bild der Ansicht kostet diese Zellen nichts mehr; in Ruhe bekommt der Framebuffer einmal die wahren Pixel.
`uigputest --test viewplain`: 30 Bilder Drehung mit etwas darüber, 0 Rücklesungen statt einer je Bild, die Zellen einmal zweifach
gezeichnet statt je Bild, der Bildschirm gegen das Bild der CPU höchstens eine Stufe anders. Spiel 1 bekommt das ohne Änderung.

**Wie gemessen** (`apps/gamedemo/src/probe.rs`): ein Thread schickt F9 an das Fenster (`WM_KEYDOWN`/`WM_KEYUP`, wie Windows eine
Taste schickt; 25–45 ms Abstand, zufällig), ein zweiter liest den Bildschirm an einem Punkt des Himmels (`BitBlt` vom DC des
Bildschirms: was DWM zuletzt zusammengesetzt hat; ein Lesen dauert einen Bildwechsel, 6,06 ms, misst also auf etwa einen
Bildwechsel genau und nicht bis zum Licht). Der Himmel trägt im Rot die Zahl der genommenen Drücke (mod 8) und im Blau die Nummer
des Bildes (mod 16): „Eingabe bis Bild“ ist Druck → Bildschirm, dazu Druck → App nimmt ihn und Druck → ein Bild mit ihm übergeben;
„Bildabstand“ ist der Abstand zweier Bilder auf dem Bildschirm (ein Wechsel der Nummer), dazu Bilder, die gezeichnet und nie
gezeigt wurden, und die Zeit vom Zeichnen bis zum Bildschirm. Je Lauf ein Fenster, darin die Varianten nacheinander (150 Drücke,
3 s Bildabstand); Release-Build, Ryzen 5 3600 mit RTX 2070 SUPER (Treiber 610.88), Monitor 1080p mit 165 Hz, Windows 11, Fenster
1280 × 800 an derselben Stelle, ohne Aktivierung. **Der Rechner war geteilt und laut**: Last 11–88 % durch andere Sitzungen, und
alle paar Sekunden stand der Bildschirm für 0,5–0,8 s still (in jeder Variante gleich, auch ohne Drücke; das Lesen selbst dauerte
dabei nicht länger). Drücke, die erst nach 150 ms erschienen, sind deshalb als „im Stillstand“ gezählt und nicht in den Werten
(Runde 3; in Runde 2 noch mitgezählt, was dort die Mediane um weniger als einen Bildwechsel hebt); die Mediane sind über die Läufe
stabil, die p95 der Bildabstände nicht. Gezeigt: Mediane aus zwei Läufen (Runde 2 / Runde 3; im Vollbild
Runde 1 / Runde 3; Runde 1 lag im Fenster zum Teil unter fremden Fenstern).

| Weg, Present-Modus, Begrenzer | HUD | Druck → Bildschirm | Druck → Bild übergeben | Bildabstand p50 / p95 auf dem Bildschirm | gezeichnet, nie gezeigt |
| --- | --- | ---: | ---: | --- | ---: |
| (a) MAILBOX (Vorgabe der UI) | keine | 9,6 / 9,6 ms | 3,2 / 3,4 ms | 6,06 / 6,47 · 6,08 / 11,3 ms | 13–15 % |
| (a) MAILBOX | Schleier | 11,4 / 8,9 ms | 3,4 / 2,9 ms | 6,08 / 10,6 · 6,06 / 6,38 ms | 14–17 % |
| (a) MAILBOX | zurückgelesen (vorher) | 9,8 / 9,9 ms | 3,0 / 3,3 ms | 6,12 / 15,3 · 6,12 / 23,8 ms | 14–15 % |
| (a) FIFO (`--present fifo`) | Schleier | 37,9 / 37,2 ms | 3,6 / 3,9 ms | 6,06 / 6,29 · 6,07 / 7,20 ms | < 1 % |
| (a) FIFO | zurückgelesen | 24,0 / 23,8 ms | 3,0 / 3,3 ms | 6,11 / 18,6 · 6,07 / 7,60 ms | 1 % |
| (a) IMMEDIATE | Schleier | 10,1 / 10,3 ms | 3,3 / 3,6 ms | 6,06 / 6,38 · 6,06 / 6,36 ms | 14 % |
| (a) IMMEDIATE | zurückgelesen | 11,5 / 11,2 ms | 3,5 / 4,4 ms | 6,08 / 6,52 · 6,10 / 15,0 ms | 13–16 % |
| (a) MAILBOX, Begrenzer 160 Hz | Schleier | 7,9 / 8,0 ms | 3,1 / 3,5 ms | 6,09 / 12,2 · 6,18 / 17,1 ms | 11–18 % |
| (b) FIFO | HUD | 36,0 / 37,0 ms | 7,8 / 9,3 ms | 6,06 / 6,42 · 6,07 / 7,90 ms | < 1 % |
| (b) MAILBOX | HUD | 20,5 / 19,5 ms | 3,4 / 3,6 ms | 6,07 / 6,50 · 6,06 / 6,36 ms | 50 % |
| (b) IMMEDIATE | HUD | 6,4 / 5,9 ms | 1,1 / 1,3 ms | 6,07 / 6,39 · 6,05 / 6,43 ms | 84–87 % (über 1000 Bilder/s) |
| (b) FIFO, Begrenzer 160 Hz | HUD | 11,5 / 20,2 ms | 4,3 / 5,2 ms | 6,08 / 12,2 · 6,10 / 15,1 ms | 3–12 % |
| (b) MAILBOX, Begrenzer 160 Hz | HUD | 5,7 / 8,5 ms | 4,0 / 5,8 ms | 6,10 / 12,0 · 6,74 / 53,9 ms | 13–23 % |
| (a) MAILBOX, Vollbild 1920 × 1080 | Schleier | 9,4 / 10,3 ms | 3,3 / 3,9 ms | 6,06 / 6,40 · 6,07 / 6,52 ms | 13 % |
| (a) MAILBOX, Vollbild | zurückgelesen | 9,2 / 9,7 ms | 3,5 / 3,4 ms | 6,10 / 9,06 · 6,10 / 8,07 ms | 13–15 % |
| (b) FIFO, Vollbild | HUD | 39,7 / 40,4 ms | 11,0 / 9,1 ms | 6,08 / 9,19 · 6,06 / 6,34 ms | 0–7 % |
| (b) MAILBOX, Vollbild | HUD | 3,4 / 3,4 ms | 0,9 / 0,7 ms | 6,12 / 17,3 · 6,08 / 6,61 ms | 78–88 % (über 1500 Bilder/s) |

Ohne HUD sind die Werte von (b) wie mit (die HUD ist dort eine Textur, die nur bei einer Änderung hochgeht). Die App nimmt einen
Druck in Weg (a) nach 0,07–0,14 ms (die Fensterschleife wartet auf Nachrichten), in Weg (b) erst, wenn die Schleife wieder Ereignisse
holt (1–5 ms, hinter `acquire`, beim Begrenzer nach dem Warten); in (a) mit Rücklesen im p95 2–21 ms (der UI-Thread wartet auf die
GPU).

**Was das heißt:**

- **Die Schleier sind nötig, nicht die Latenz.** Mit dem Rücklesen bleibt der Median von Druck → Bildschirm fast gleich (9,8 gegen
  8,9–11,4 ms), aber die Bilder kommen unregelmäßig: p95 des Bildabstands 15–24 ms statt 6,4 ms (MAILBOX, zwei Runden), im
  Vollbild 9,1 statt 6,4 ms, und die App nimmt Eingaben im p95 bis 21 ms später. Mit FIFO „hilft“ das Rücklesen scheinbar
  (24 statt 37 ms), weil das Warten auf die GPU die Schlange der Swapchain kurz hält. Mit Schleiern ist (a) mit HUD so gut wie
  ohne HUD.
- **FIFO ohne Begrenzer ist für Spiele falsch**, auf beiden Wegen: 36–38 ms, die Bilder stauen sich (vom Zeichnen bis zum Bildschirm
  27–34 ms). Die UI nimmt MAILBOX als Vorgabe; dabei bleibt es.
- **Weg (a) mit MAILBOX** liefert rund 9–11 ms von der Taste bis zum Bildschirm bei 165 Hz, die Bilder im Takt des Bildschirms
  (p50 6,06 ms; p95 6,4 ms in den ruhigen Läufen), ohne dass die App etwas einstellt. Ein Begrenzer auf den Takt (160 Hz) bringt
  rund 1,5 ms weniger.
- **Weg (b) ist nur mit Feinarbeit schneller**: IMMEDIATE ohne Begrenzer 6 ms (zerreißt, mehr als 1000 Bilder je Sekunde, GPU und
  CPU voll), MAILBOX mit Begrenzer 6–8,5 ms im Fenster (genau diese Variante lief unter Last am unruhigsten), MAILBOX im Vollbild
  3,4 ms, aber mit über 1500 Bildern je Sekunde, von denen 80–90 % nie gezeigt werden; MAILBOX ohne Begrenzer im Fenster ist mit
  20 ms schlechter als (a). **Woher der Abstand kommt**: vom Druck bis zum übergebenen Bild braucht (a) 3–4 ms, (b) mit vielen
  Bildern unter 1 ms; vom Zeichnen bis zum Bildschirm sind beide gleich (je 5–6 ms im Vollbild). (a) zeichnet die Ansicht in
  einem Abstand von rund 5 ms: Die Ausgabe der UI stellt höchstens alle 4 ms dar (`MIN_PRESENT_US`), und ein neues Bild der
  Ansicht wartet, bis das letzte des Fensters dargestellt ist (G5e3). Ein Druck wartet also im Mittel 2,5–3 ms auf das nächste
  Bild. Das ist eine Stellschraube von `lib/ui`, kein Grund für einen zweiten Weg.

**Vorschlag (die Entscheidung trifft der Nutzer, GAME.md „Offen“): Die Spiele nehmen Weg (a)**, eine `gpu_view` über das ganze
Fenster mit HUD und Menüs von `lib/ui` darüber, mit MAILBOX. Gründe: (1) dieselbe Klasse der Latenz (rund 10 ms bei 165 Hz) und
Bilder im Takt des Bildschirms, seit den Schleiern auch mit HUD; (2) HUD, Menüs, Einstellungen, Text, Eingabe, Skalierung und
Barrierefreiheit kommen aus `lib/ui`; Weg (b) bräuchte für seine UI als Textur ein `lib/ui`, das in eine Textur mit Alpha zeichnet
(sein Framebuffer ist deckend, sein Text subpixel-geglättet), oder ein zweites UI-Werkzeug für Spiele (die HUD von (b) hier ist
eigens mit gfx gezeichnet, ohne Text); (3) ein Weg auf allen Zielen: der Browser (Canvas, `requestAnimationFrame`, die UI im
Worker), Android und iOS haben die Ansicht schon. Was an Weg (a) für die letzten Millisekunden zu stellen
wäre (nicht gebaut, nicht gemessen; Frage an den Nutzer): für Apps mit `AF_GPU_3D` eine kürzere `MIN_PRESENT_US` (heute höchstens
250 Bilder/s) und das Bild der Ansicht ohne Warten auf das letzte des Fensters (G5e3), das brächte die 2,5–3 ms bis zum nächsten
Bild auf unter 1 ms; dazu ein Begrenzer auf den Takt des Bildschirms in `lib/game` (gemessen: rund 1,5 ms weniger, und weniger
Strom). Weg (b) bleibt als Messwerkzeug in der Demo.

**Browser**: `apps/gamedemo/tests/bench_web.mjs` (Chrome 157 über Playwright, ohne Kopf und einmal im echten Fenster;
RTX 2070 SUPER über Dawn, Bündel `simd`): die Demo läuft (Ansicht, HUD mit Schleiern, das Leuchtfeuer über `Loading::Frames`
bereit, keine Fehler der Seite), danach die Schritte von Weg (a) je 3 s. Eine Seite kann ihren Bildschirm nicht lesen; gemessen ist
der Abstand der Bilder, die die App zeichnet. **Die Ansicht zeichnet im Browser nur rund 30 Bilder je Sekunde** (Abstand p50
31–34 ms, p95 37–47 ms, mit und ohne HUD, ohne Kopf wie im Fenster), wie schon G5e2 maß (GPU.md, „Der Takt kommt im Browser von
den Runden des Workers“). Die Ursache ist gefunden: Die Seite gibt dem Worker eine Runde je `requestAnimationFrame` nur, solange er
„beschäftigt“ meldet (`web/worker.js`: `jfgui_frame_delay() === 0`), sonst alle 33 ms (`web/loader.js`, `setInterval`); ein Spiel,
das sein nächstes Bild mit einem Timer von 1 ms holt (die Demo, Spiel 1), meldet 1 und bekommt 30 Bilder/s. Gegenprobe, nur im
gebauten Bündel (nicht eingecheckt): mit `<= 4` statt `=== 0` zeichnet die Ansicht im Takt des Bildschirms, Abstand 6,06 / 6,17 ms
(p50 / p95, 165 Hz), mit HUD ebenso. Das ist eine Zeile im Host des Browsers und eine Frage an den Nutzer (Vorschlag: so ändern;
Spiele im Browser brauchen 60 Bilder/s und mehr). Im Browser liest die Ansicht asynchron zurück (kein Warten), dort kosteten Schleier
und Rücklesen gleich viel Zeit; die Schleier zeigen aber in den Zellen unter der HUD das aktuelle Bild statt des zuletzt
zurückgekommenen.

**Seit dem 24.11.2026 im Takt des Bildschirms** (vom Nutzer entschieden; Bedingung: Apps in Ruhe bleiben in Ruhe). Statt
„beschäftigt“ meldet der Worker nach jeder Runde die nächste Frist der App (`jfgui_frame_delay`, `delay` in `batch-complete`),
und die Seite (`due` in `web/loader.js`) gibt bei 0 die Runde mit dem nächsten `requestAnimationFrame` wie bisher, bei einem
Zeitgeber, der vor dem nächsten Leerlauf-Takt (33 ms) fällig ist, eine Runde zu seiner Zeit mit dem nächsten Bild der Seite,
an Stelle dieses Leerlauf-Takts. Ein Timer von 1 ms ist so ein Bild je Bild des Bildschirms; ein Cursor, der blinkt, oder eine
Uhr weckt die App so oft wie vorher (ein Takt wird durch einen ersetzt). Gemessen mit `tools/tests/web_pacing.mjs` (Chrome 158
und Firefox 153 ohne Kopf über Playwright, 165-Hz-Bildschirm, je 8 s, der alte Host aus git zum Vergleich; zwei bis drei Läufe,
die Spannen über die Läufe):

| Fall | Chrome vorher | Chrome nachher | Firefox vorher | Firefox nachher |
| --- | ---: | ---: | ---: | ---: |
| Demo, Ansicht über WebGPU (Schritt none / veil / readback), Bilder/s | 30,4 / 30,4 / 27–30 (Abstand p50 31 ms) | 156–161 / 147–159 / 124–136 (Abstand p50 6,1 ms) | kein WebGPU im Firefox von Playwright | – |
| Demo, Ansicht ohne WebGPU (`?gpu=0`, 640 × 400, Bilder der CPU), Bilder/s | 30,4 | 104,5 | 25,0 (Seite 104 Bilder/s) | 82,2 (Seite 113 Bilder/s) |
| Demo in Ruhe (pausiert), Runden/s | 29,4–30,4 | 30,2–30,4 | 20,1–29,9 | 11,3–29,6 |
| `screentest` in Ruhe, Runden/s | 30,3–30,4 | 30,0–30,3 | 21,4–22,1 | 18,0–23,7 |
| `screentest`, Cursor blinkt (530 ms), Runden/s | 30,2 | 30,0–30,3 | 22,1–28,7 | 12,6–22,2 |

Die Runden in Ruhe sind der Leerlauf-Takt der Seite (`setInterval` 33 ms), vorher wie nachher: Eine App in Ruhe bekommt rund
30 Runden je Sekunde, auch schon vor der Änderung (eine Ruhe ohne jeden Takt wäre eine eigene Änderung: Aufgaben, Wecken aus
anderen Threads und Ereignisse der Sockets verlassen sich auf ihn). Firefox ohne Kopf drosselt seine eigenen Bilder von Lauf zu
Lauf verschieden (die Seite 13 bis 165 Bilder/s), damit auch den Leerlauf-Takt; über 30 Runden kam keiner der Fälle in Ruhe.
Mit einer Ansicht von 1280 × 800 ohne WebGPU sind die Runden selbst die Grenze (Chrome 130, Firefox 28 Bilder/s).

**Nicht gemessen**: Iris Xe und HD 610 (Linux), der Mac (dort ist die GPU-Ausgabe der UI aus, `DEFAULT_ON_APPLE`: eine Ansicht wird
jedes Bild zurückgelesen, Schleier greifen erst mit `jfgui_GPU=1`), ein 60-Hz-Monitor, Linux (Wayland meldet über `wp_presentation`,
wann ein Bild auf dem Bildschirm war; der Weg dahin steht in `uigputest --bench latency`), Weg (b) unter Linux und im Browser.

### Assets

`game::assets` (Teil 2): Dateien über das VFS (`plat::read_file`: `app://`, `data://`, `mem://`, Pfade), im Hintergrund dekodiert,
hinter Handles.

- **Arten sind Typen**: `impl Asset for T` mit `decode(bytes, files)`; `files` liest Dateien neben der Datei über einen relativen
  Namen (die Puffer und Bilder einer `.gltf`; `sibling` verweigert `..`, absolute Pfade und Schemata). `lib/game` selbst hat nur
  `Bytes`; glTF-Modelle (`Model`, über `lib/gltf`) und Bilder (`Image`, PNG und JPEG über `img_png` und `img_jpeg`) liegen in
  `game_render3d`, weil `lib/game` keine Grafik kennt. Ein Server lädt mit derselben Maschinerie, was er braucht (`Bytes`).
- **Ein Speicher je Art**: `Assets<T>`. `load(path)` gibt für denselben Pfad dieselbe Eintragung (ein weiterer Handle), sonst eine
  neue im Zustand `Loading`. `update()` einmal je Bild: fertige Dekodierungen werden `Ready` oder `Failed`, Eintragungen ohne Handle
  werden entladen (der Wert geht, der Pfad wird vergessen, die `AssetId` findet nichts mehr); es gibt zurück, was geschah
  (`Change::Ready`, `Failed`, `Unloaded`), für alle, die je Asset etwas halten (die Kopien auf der GPU).
- **Im Hintergrund**: `Loading::Background` nimmt den Blocking-Pool von `plat::task` (`spawn_blocking`: Threads, wo es welche gibt;
  wo keine starten können, führt der Executor die Aufträge zwischen den Bildern aus, einen je Lauf, `lib/ui` tut das).
  `Loading::Frames { budget_us }` dekodiert in `update()`, eins nach dem anderen, bis das Budget verbraucht ist, mindestens eins:
  der Browser ohne Threads (`default_for_target` nimmt es dort) und Tests, die auf jedem Ziel dieselben Bilder brauchen (die
  Skripte der Demo). Ein Handle, der weggeht, solange sein Asset lädt, bricht den Auftrag ab (er startet nicht mehr) bzw. lässt ihn
  im Budget aus.
- **Referenzen**: Ein `Handle<T>` ist ein `Rc`; Clone zählt einen mehr, Drop einen weniger, `refs` sagt die Zahl. Ohne Handle wird
  ein Asset beim nächsten `update` entladen, mit `set_linger(n)` erst nach n weiteren; ein `load` desselben Pfads davor nimmt es
  zurück, ohne es neu zu lesen. `insert(name, value)` legt ein Asset aus Code ab (sofort `Ready`), `reload` liest neu (der alte Wert
  bleibt bis zum neuen).
- **Auf der GPU** (`game_render3d`): `Models::update(&assets, &changes, &mut renderer)` legt, was `Ready` wurde, auf den Renderer
  (Meshes, Texturen, Materialien wie `render3d::gltf::upload`, aber mit den Ids der Texturen, damit sie wieder gehen können) und
  nimmt herunter, was entladen wurde (`remove_mesh`, `remove_material`, `remove_texture`); der erste Aufruf auf einem Renderer (und
  der erste nach `reset`, einem verlorenen Gerät) legt alles hin, was `Ready` ist. `Textures` tut dasselbe für `Image`.
- **Entitäten bekommen ihre Meshes, sobald sie bereit sind**: Die Komponente `ModelRef { model: Handle<Model> }`; `Bridge::sync_models`
  gibt einer Entität je Teil der Szene des Modells eine Instanz, an ihrer `Pose` mit dem Ort des Teils verknüpft (Verschiebung,
  Drehung, Skala je Achse: genau für gleichmäßige Skalen). Solange das Modell lädt oder fehlschlug, zeigt sie nichts. Nur Geändertes
  wird geschrieben wie bei `sync`; ein neues Hochladen (`Models::serial`) baut ihre Instanzen neu.
- **Was nicht**: Lichter und Kameras eines Modells (dafür `render3d::gltf::upload` für eine ganze Szene), Detailstufen, Streaming
  (G7j), ein Cache auf der Platte, das Freigeben der CPU-Daten eines Modells, das auf der GPU ist (nach einem verlorenen Gerät wird
  es von dort neu hochgeladen).

### Raumklang

`game::audio` (Teil 2) über den gemeinsamen Mischer von `plat::audio`:

- **Hörer** ist die Kamera (`set_listener(&View)`); **Quellen** sind `Emitter`-Komponenten (an der `Pose` der Entität, interpoliert
  bei `alpha`) und Klänge an einem Punkt (`play_at`: ein Schuss, ein Treffer).
- **Lautstärke nach Entfernung** (`Attenuation { near, far, rolloff }`): bis `near` 1; `Rolloff::Linear` fällt bis `far` auf 0,
  `Rolloff::Inverse(r)` ist OpenALs inverse Entfernung mit Klemme: near / (near + r (d − near)), bis `far`, danach bleibt sie. Die
  Vorgabe ist near 1 m, far 50 m, invers mit 1 (die Hälfte bei 2 m, ein Fünfzigstel bei 50 m und weiter).
- **Panorama nach Richtung**: der Sinus des Winkels zur Rechten des Hörers, gleiche Leistung (links cos, rechts sin von
  (pan + 1) π/4: in der Mitte je −3 dB); vorn und hinten klingen gleich (Stereo). Näher als `PAN_RADIUS` (0,5 m) wandert eine Quelle
  zur Mitte, damit sie nicht durch den Kopf von links nach rechts springt.
- **Kein Doppler**: Der Mischer spielt eine Stimme mit ihrer Rate; eine Tonhöhe je Stimme hieße seinen Resampler steuern.
- **Der Mischer**: `plat::audio` hatte je Stimme nur eine Lautstärke. Neu sind `Voice::set_gains(left, right)` und `play_gains(&Sound,
  left, right)` (eine ferne Quelle beginnt leise, nicht einen Puffer lang in voller Lautstärke) und `MixTest`, derselbe Mischer
  ohne Gerät, Puffer für Puffer. Die Verstärkungen wechseln mit dem nächsten Puffer des Mischers (rund 20 ms), ohne Rampe.
  `Mixer` ist, wohin Stimmen gehen: `Speakers` (`play_gains`) oder `MixTest`.
- **Schleifen** starten neu, wenn der Mischer das Ende meldet (eine Lücke von einem Puffer); eine Entität, die geht, nimmt ihren
  Klang mit (`Drop` hält die Stimme an).
- **Dieselben Bits** auf jedem Ziel: nur `+ − × ÷` und die Mathematik von `lib/physics` (Wurzel, Sinus, Kosinus von `rt`).
- **Stimmen im Sprachchat** ([VOICECHAT.md](VOICECHAT.md)) gehen nicht durch `SpatialAudio`: `lib/voice` mischt sie selbst und nimmt je
  Sprecher, was `gains(&hörer, ort, 1.0, &dämpfung)` liefert (`chat.place(peer, g.left, g.right)`).

## Tests

`python build_rs.py test gametest` führt `apps/gametest/tests/*.uis` aus: `check.uis` (`--check`, die fünf Gruppen in der
Konsole), `input.uis` und `tick.uis` (das Fenster `probe.rs` ohne Fenster: der echte Weg der Eingabe durch `ui`). Die Referenzen
teilen keinen Code mit den Crates: die Welt gegen ein Modell aus einfachen Feldern (welche Entität mit welcher Generation lebt,
jede Spalte mit ihrer Reihenfolge nach der Regel anhängen / Lücke mit dem letzten füllen, ihren Versionen), der Takt gegen
⌊t · Rate / 10⁹⌋ in Ganzzahlen, die Eingabe Fall für Fall gegen die Regeln oben, die Kameras gegen `Quat::from_yaw_pitch` und
geschlossene Formen, die Brücke gegen eine render3d-Szene, die für jedes Bild neu aus der Welt gebaut wird (ohne Versionen, ohne
Abgleich).

| Gruppe | Prüft | Ergebnis |
| --- | --- | --- |
| `world` | Entitäten: die ersten Ids, LIFO der freien Plätze, die Generation zählt je Platz, eine alte Id wird überall verweigert (`insert`, `get`, `get_mut`, `remove`, `despawn`) und trifft nie die neue Entität, `to_bits`/`from_bits`, `Entity::NONE`, ein Platz 100 000-mal neu vergeben, `despawn` leert jede Spalte, `spawn_with`. Spalten: anhängen, Lücke mit dem letzten füllen, Versionen (Lesen durch `Mut` stempelt nicht, Schreiben schon, `iter_mut` stempelt nur Beschriebenes, `untracked`, `touch`, `clear`, `removals`), `pair_mut` in beiden Reihenfolgen, der Index in Seiten (eine Entität bei Index 999 999: unter 32 KB), `sort`. 200 000 Zufallsschritte (`spawn`, `despawn`, `insert` zweier Typen, `remove`, Schreiben durch `get_mut`, Nachschlagen; sieben von zehn auf einer der 256 neuesten Ids, sonst irgendeiner je vergebenen, oft toten) gegen das Modell: jede Antwort, alle 997 Schritte beide Spalten ganz (Entitäten, Werte, Versionen, Version, Entfernungen) und die lebenden Entitäten; dieselben Schritte in einer zweiten Welt iterieren gleich. 1 000 000 Entitäten mit `Pose`, ein Viertel mit einer zweiten Komponente: Summe, Verbund, ein Drittel weg, neu (Generation 1, die alten Ids bleiben tot). Zwei Geschichten, nach `sort_columns` dieselbe Reihenfolge | 649 Prüfungen, 0 falsch; am Ende 19 508 lebend auf 19 512 Plätzen, 8190 und 6406 Werte |
| `tick` | 625 Bilder zu 16 ms: 600 Takte, das Alpha nach jedem Bild der exakte Bruch; je 100 000 zufällige Bilder von 0 bis 50 ms bei 1, 24, 30, 60, 120 und 144 Hz: die Summe der Takte ⌊t · Rate / 10⁹⌋ und das Alpha exakt nach jedem Bild; eine Stunde in Schritten von 1 ms bei 60 und 10 000 Hz; die Kappe (1,008 s: 8 Takte, 866 666 666 ns verworfen, Alpha 0,48, danach weiter), der erste Aufruf, eine Uhr rückwärts, `reset`; Systeme in ihrer Reihenfolge (`add_before`, `remove`), `Game::frame`; 10 000 Posen, 10 davon bewegt: Interpolation in Achteln exakt, nur die 10 neuer als `pose_mark`, nach einem Takt ohne Bewegung `prev = now`, `teleport`, die Enden von `lerp`, `nlerp` halb zu 90° ist 45° (10⁻¹⁵), der kurze Weg für −q | 33 Prüfungen, 0 falsch |
| `input` | (G7a Teil 2, 84 Prüfungen dazu) Pad-Quellen: Namen hin und zurück, Bindungstexte, Beschriftungen je Stil, welche Art welche Quelle nimmt; die radiale tote Zone (innen Ruhe, beide Achsen zusammen, 0,575 → 0,5, Länge 1 an der Ecke, NaN), das Blicken (voller Ausschlag `TURN_RATE`, Kurve 1, 2, 3, Empfindlichkeit, Invertieren); Spielen mit dem Pad ohne Lock (der Druck, der beginnt, und sein Loslassen lösen nichts aus), Tippen zwischen zwei Bildern, hoch und wieder herunter, der Klick der Maus fragt beim Spielen mit dem Pad nach dem Lock, der Lock beendet es ohne Pause, ein gehaltener Knopf nach der Pause wartet aufs Loslassen, Tasten beim Spielen mit dem Pad, das Pad weg ist die Pause, Abfangen von Knopf und Stickrichtung; analoge Achsen mit Tasten zusammen, Trigger als Gas unter und über der Schwelle, Stickrichtung mit Hysterese, Blicken über zwei Bilder und im Takt, Maus und Stick in einer Aktion, `dt` begrenzt und NaN, ohne Spielen nichts; welches Pad (gedrückt, driftender Stick stiehlt nicht, Knopf übernimmt, zurück, angeheftet, weg); Pad-Einstellungen in der `Ini` (nur Abweichungen, durch den Text zurück, Grenzen, neben Bindungen und Maus). Dazu wie bisher: Namen aller Tasten aus plats Tabelle hin und zurück, Maus, Bewegung, unbekannte Namen; Bindungstexte mit Skalen; die Karte (was verweigert wird, `users`, `reset`); der Abschnitt einer `Ini` (nur Abweichungen, `none`, Unlesbares gezählt, durch den Text der Datei und zurück), Maus-Einstellungen (Grenzen, unlesbarer Faktor), dasselbe durch `base::Settings` in `mem://` und zurück; der Lock: Tasten vorher treiben nichts, der Klick, der fragt, löst nichts aus und sein Loslassen auch nicht, gehaltenes W zählt danach ohne „gedrückt“, ein Klick im Lock feuert, die Bewegung ist Zählwerte × Faktor × 0,022°, das Ende des Locks pausiert einmal und lässt alles los, in der Pause keine Bewegung und keine Aktion, `Pending` verschluckt weiter, `Refused`, `Unsupported` spielt ohne Lock, `set_require_lock(false)`; Bild gegen Takt (ein Tippen ergibt einen Takt mit gehalten, gedrückt und losgelassen, gehalten über drei Takte, Wiederholung ändert nichts, Bewegung zweier Bilder in einem Takt), Achsen (Gegenrichtungen, Skala 0,5, Grenze 1), eine Bindung, die im Halten geht, Empfindlichkeit 2 und Invertieren; Mausrad (eine Raste, zwei halbe, nach unten), die Masken von `UiInput`, das Abfangen für eine Einstellungsseite; `plat_event` (Tasten über den Scancode dieser Plattform, Knöpfe, Rad, Lock 1 und 0, Fokusverlust); der Faktor dieser Plattform, ein eigener, 1 000 Zählwerte = 22° | 190 Prüfungen, 0 falsch |
| `camera` | 20 000 zufällige Gier- und Nickwinkel: die Basis gegen `Quat::from_yaw_pitch` (höchstens 10⁻¹⁵), orthonormal, rechtshändig, die Winkel zurück; Grenzen, `wrap_angle`, `look_at`; `FirstPerson` (rechts dreht nach +X, unten blickt nach unten, ±89°, NaN wird übergangen), `walk_dir`; `Follow` über 2000 Drehungen (Abstand auf 10⁻¹², blickt aufs Ziel), Zoom und seine Grenzen, vor einer Wand (das Auge bei z 2,68 vor der Fläche bei 2,9 mit einer Kugel von 0,2, die Kugel berührt nichts), frei ohne Wand; `FreeFly` | 34 Prüfungen, 0 falsch |
| `bridge` | auf Voll und auf einem Gerät auf Basis begrenzt: der erste Abgleich (301 Instanzen, auch eine Entität ohne Pose), ein Abgleich ohne Änderung schreibt nichts und das Bild lädt 0 Instanzen hoch; ein Takt bewegt fünf (5 geschrieben, 5 hochgeladen), bei Alpha 0,25, dasselbe Alpha noch einmal (nichts geschrieben), der Takt danach (einmal `now`, dann nichts); entfernt (`despawn`, `MeshRef` weg; eine entfernte Pose lässt die Instanz stehen), Meshes und Materialien gewechselt, ein Platz zwischen zwei Abgleichen neu vergeben; `retire_mesh`/`collect` (bleibt, solange benutzt, geht danach: `mesh_info` leer, die Zahl der Meshes kleiner); `reset` mit einer neuen Szene, `clear`; der Ursprung (Schritte, Runden, eine Weite unter 1 verweigert) und dieselbe Welt bei 10⁷ gegen 0; 60 Zufallsbilder (Entitäten kommen, gehen, bewegen sich, wechseln das Material; nach jedem Abgleich jede Transformation gegen die interpolierte der Welt, alle 15 Bilder das Bild); 100 000 Entitäten für die Kosten | 0 Pixel anders in jedem Vergleich mit der neu gebauten Szene (je Gerät 8 und 4 in den Zufallsbildern), bei 10⁷ mit folgendem Ursprung 0 Pixel anders, ohne über 1000; Zufallsbilder: 3370 Posen, 1390 Transformationen geschrieben, 5096 Posen angesehen; 79 Prüfungen, 0 falsch |
| `assets` (Teil 2) | die Regeln von `sibling` (9 Fälle, auch `..`, absolute Pfade, Schemata); `Loading::Frames` Schritt für Schritt mit Budget 0: `Loading` vor dem ersten `update`, dann `Ready` mit den Bytes der Datei in `mem://`, derselbe Pfad dieselbe Eintragung (zwei Handles, kein zweites Lesen), je `update` genau eine Dekodierung in der Reihenfolge der Anfragen, eine fehlende Datei `Failed` mit ihrem Pfad, der letzte Handle weg: `Unloaded` beim nächsten `update`, die Id findet nichts mehr, neu geladen eine neue Eintragung; `set_linger(2)`: zwei `update` ohne Entladen, ein `load` holt es ohne Lesen zurück, danach beim dritten entladen; ein Handle, der beim Laden weggeht, wird nie dekodiert; `insert`; `reload` einer geänderten Datei; `stats`. `Loading::Background`: 60 Dateien auf Threads, alle `Ready`, jede Id einmal, die Bytes; während des Ladens fallen gelassene Assets gehen und kommen nie als `Ready` zurück. Die Arten: ein `.glb` aus `gltf::write_document` (zwei Würfel, zwei Knoten) zurückgelesen, eine `.gltf` mit ihrem Puffer daneben, ein abgeschnittenes `.glb` und eine `.gltf`, deren Puffer außerhalb ihres Ordners läge, `Failed`; ein PNG (7 × 5, `img_png`) Pixel für Pixel, Müll `Failed`. Auf der GPU (Hintergrund): vor dem Hochladen keine Instanz, danach drei Entitäten mit je zwei Teilen (6 Instanzen) und eine mit einem fehlenden Modell ohne; das Bild gegen eine Szene, deren Teile aus den Matrizen (Entität × Weltmatrix des Knotens, `gltf::decompose`) gebaut sind; ein Abgleich ohne Änderung schreibt nichts; eine Pose bewegt (2 Teile geschrieben), ein anderes Modell (2 weg, 1 dazu), `despawn` (2 weg); das Modell ohne Handle entladen: seine Meshes verlassen den Renderer; ein neuer Renderer (verlorenes Gerät) bekommt alles wieder; `clear`; ein Bild als Textur hoch und beim Entladen wieder weg | 75 Prüfungen, 0 falsch; alle Bilder höchstens eine Stufe anders (0 Pixel über 1) |
| `audio` (Teil 2) | die Dämpfung gegen geschlossene Formen (invers mit Rolloff 1 und 0,5, linear, Grenzen, NaN, monoton über 2000 Entfernungen); das Panorama: vorn, hinten, rechts, links, schräg (3, 0, −4: pan 0,6, cos und sin von 0,4 π), oben, nah am Kopf (gezogen zur Mitte), L² + R² = Verstärkung², umgedreht vertauscht, nur relativ zum Auge; durch den Mischer von `plat::audio` ohne Gerät (`MixTest`), Probe für Probe gegen Signal × Verstärkung: eine Rampe an einer Quelle, die Quelle auf die andere Seite (die nächsten 480 Proben mit den neuen Verstärkungen), der Hörer umgedreht, hinter `far` still, zwei Stimmen mit Master 0,5 (in der Reihenfolge des Mischers summiert), eine Entität geht (ihre Stimme auch), ein Stereo-Klang behält seine Kanäle, 24 kHz durch den Resampler (Pegel nach Goertzel); einmal gespielt und beendet, Schleife von vorn, `restart`, `stop`, `play_at` folgt dem Hörer und endet; derselbe Lauf zweimal dieselben Proben | 44 Prüfungen, 0 falsch |
| Skript `input.uis` | der Weg durch `ui`: vor dem Lock „Pause“, der Klick fängt den Zeiger und zählt nicht, Tasten einer französischen Tastatur nach Lage (Z Q S D), 1000 und −500 Zählwerte sind 22° und −11°, ein Klick im Lock zählt, die rechte Taste springt, Esc pausiert (Space losgelassen, die Taste kommt nicht an), in der Pause nichts, ein Klick spielt weiter und zählt nicht | alle Erwartungen erfüllt |
| Skript `tick.uis` | ein `FixedTick` auf `plat::task::now_us`, der virtuellen Uhr: 1000 ms sind 60 Takte, W 500 ms gehalten 30 Takte (96 nach weiteren 100 ms), ein Tippen von Space und ein Klick im selben Bild je ein Takt, in der Pause 1000 ms ohne Takt | 60, 96 / 30, 102, 102 |
| `gamedemo` `shot.uis` | Klick, W 500 ms (30 Takte, 4,5 m/s: von z 6 auf 3,75), 400 Zählwerte nach links und 120 nach unten (8,8° und −2,6°; auf macOS 22,0° und −6,6°), Esc, ein Bild; seit Teil 2 mit HUD und den Leuchtfeuern (im Skript `Loading::Frames`: im ersten Bild geladen) | erfüllt, das Bild zeigt die Szene, die HUD und die Leuchtfeuer („Modell bereit“) |

| Ziel | `--check` | Skripte | GPU der Brücke |
| --- | --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | 901 von 901 | `input`, `tick`, `shot` bestanden | RTX 2070 SUPER, Voll und Basis |
| Linux x86-64 (glibc) in WSL Ubuntu 24.04 | 901 von 901 | `input`, `tick`, `shot` bestanden (das Bild über llvmpipe) | llvmpipe (LLVM 20.1.2), Voll und Basis |
| macOS ARM64 (Mac mini M2, macOS 27.2), Rust 1.98.1 | 901 von 901 | `input`, `tick`, `shot` bestanden (das Bild über Metal) | Apple M2, Voll und Basis |

Die Zahlen sind die von G7b Teil 1. Seit G7a Teil 2 hat die Gruppe `input` 190 Prüfungen (84 für die Pads); sie bestehen auf
Windows (Rust 1.100), Linux in WSL, macOS (M2) und als WebAssembly in Node (`tests/web.mjs`), die Skripte `input.uis` und
`tick.uis` ebenso, die Prüfsumme ist überall unverändert.

Die Zahlen der Prüfungen zählen Fälle grob: eine Schleife über 200 000 Schritte ist eine Prüfung „0 Antworten anders“. Gemessen
im Entwicklungs-Build (Ryzen 5 3600 / M2): eine Million Entitäten mit Komponenten anlegen 211 / 54 ms, Summe und Verbund 11 /
10 ms, ein Drittel entfernen und neu anlegen 74 / 23 ms (in WSL 420, 21 und 85 ms; der Rechner wird von anderen Sitzungen
mitbenutzt). Die Brücke mit 100 000 Entitäten (Ryzen 5 3600 mit RTX 2070 SUPER, ruhigster von vier Läufen, die Läufe schwankten bis zum
Siebenfachen / M2): der erste Abgleich 26 / 5 ms (100 000 `Scene::add`), ein Bild nach einem Takt, in dem 1 % sich bewegte,
0,8 / 0,26 ms (1950 Transformationen: die neu bewegten und die im Takt davor bewegten, die jetzt stehen), dasselbe Alpha noch
einmal 0,5 / 0,22 ms (der Durchlauf über die Versionen der 100 000 Posen), ein Bild ohne jede Änderung unter 1 µs (die Versionen
der Spalten haben sich nicht bewegt: kein Durchlauf).

## Prüfsumme

`gametest --checksum` faltet die Bits eines festen Laufs in eine Zahl (FNV-1a über `f64::to_bits`): 900 Bilder mit 7 bis 25 ms,
400 und mehr Körper mit Schwerkraft und Boden, drehende, je Takt sterbende und neue Entitäten (die Reihenfolge der Spalten ändert
sich), eine `Input` mit denselben Ereignissen (Tasten, Klicks, Bewegung, Lock und sein Ende), drei Kameras (auch `view_in` gegen
eine Physik-Welt), ein Läufer mit Kapsel-Cast, interpolierte Posen. Die Maus mit dem Faktor 1, damit die Ziele vergleichbar sind.

| Ziel | Build | Prüfsumme |
| --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | Entwicklung | `8edfe993e4ffcb65` (303 378 Werte) |
| Linux x86-64 (glibc) in WSL Ubuntu 24.04 | Entwicklung | `8edfe993e4ffcb65` |
| macOS ARM64 (Mac mini M2), Rust 1.98.1 | Entwicklung | `8edfe993e4ffcb65` |

Im Browser (WebAssembly in Node 22.17, einfach, SIMD und Threads, `apps/gametest/tests/web.mjs`, seit G7e) ebenfalls
`8edfe993e4ffcb65`. Nicht gelaufen: Android, ARM64 unter Linux und Windows, iOS. Die Physik ist dort bitgleich gezeigt
([PHYSICS.md](PHYSICS.md#prüfsummen)), der Kern nimmt nur `+ − × ÷` und deren Mathematik dazu.

## Was nicht getestet ist

- **Echte Fenster und echte Eingabe**: Die Demo lief in Teil 2 in echten Fenstern unter Windows (die Messungen, eingespeiste
  Tasten über `WM_KEYDOWN`, keine echte Maus) und im Browser (Chrome ohne Kopf); ob sich Lock, Klick, Esc und die
  Empfindlichkeit von Hand richtig anfühlen, prüft der Nutzer auf Windows, Linux (Wayland, X11), macOS und im Browser.
- **Assets und Raumklang**: die Gruppen `assets` und `audio` liefen unter Windows und Linux (WSL); macOS, Android und der Browser
  nicht. Der Raumklang über echte Lautsprecher (`Speakers`) lief nur in der Demo von Hand nicht (Skripte spielen nichts); geprüft
  ist er Probe für Probe über den Mischer ohne Gerät. Ein Asset im Browser lädt mit `Loading::Frames` (die Demo dort: das
  Leuchtfeuer bereit), Threads im Browser-Bündel mit geteiltem Speicher nicht.
- **Gamepads**: `Input` nur mit Schnappschüssen aus den Tests; echte Pads auf Windows, Linux, macOS und im Browser prüft der Nutzer
  von Hand (`apps/inputtest`); `plat`s Wege dorthin sind mit eingespeisten Werten geprüft (`plattest --test pad`).
- **Die Faktoren**: nur gerechnet. Der Wert für macOS (2,5) ist geschätzt, der Browser ohne `unadjustedMovement` und ein
  `devicePixelRatio` ≠ 1 sind nicht ausgeglichen.
- **Browser und Android**: `lib/game` und `lib/game_render3d` bauen für `wasm32-unknown-unknown` und `aarch64-linux-android`
  (`cargo check -p jflib`), die Demo baut für den Browser; gelaufen ist dort nichts, auch die Prüfsumme nicht. iOS:
  `cargo check` der beiden Crates auf dem Mac, nicht gestartet.
- **Statisches Linux**: `cargo check -p jflib` ohne `std` deckt den Kern für das statische Ziel ab; ein Server-Programm, das ihn
  ohne glibc baut und laufen lässt, gibt es noch nicht (gametest braucht glibc für die GPU der Brücke).
- **Was die Tests nicht erreichen**: die 2³² − 1 Generationen eines Platzes (geprüft sind 100 000), `plat_event` mit
  `E_RAW_MOTION` (braucht einen echten Lock), `win_pointer_lock_state` eines echten Fensters, die Brücke auf anderen GPUs
  als RTX 2070 SUPER, llvmpipe und M2 (die Intel-GPUs, die HD 610), ein verlorenes Gerät mitten in der Demo (geprüft ist `reset`
  mit einer neuen Szene).
- **Mehrere Threads**: Die Welt ist nicht `Sync`-geprüft und für einen Thread gedacht; Systeme laufen nacheinander.

## Was nicht gebaut ist

- Ein Begrenzer der Bildrate in `lib/game` (die Demo begrenzt mit `--limit` selbst), die kürzere `MIN_PRESENT_US` für Spiele
  ([Spielfenster](#spielfenster-zwei-wege-gemessen)); Vollbild und Present-Modus gibt es schon (`ui.window_fullscreen`,
  `jfgui_GPU_PRESENT`).
- Ein Spiel mit eigenem Fenster bekommt `Input::plat_event`; ein Weg, die Ereignisse eines Fensters ohne `ui` zu holen, ist in
  `lib/game` nicht gebaut (Weg b in der Demo holt sie selbst aus `plat::evq_pop`).
- Assets: Streaming und Detailstufen (G7j), ein Cache auf der Platte, Abhängigkeiten zwischen Assets (ein Material, das eine
  Textur-Asset nennt), die CPU-Daten eines Modells nach dem Hochladen freigeben. Raumklang: Doppler, Hall, Verdeckung,
  HRTF, Rampen beim Wechsel der Verstärkung.
- Entitäten mit vorgegebener Id (`spawn` mit der Id des Servers): Der Netcode (G7e Teil 1, [NETCODE.md](NETCODE.md)) gibt
  jeder replizierten Entität eine eigene Netz-Id (u16 mit Generation); ein Client, der eine `World` aus Schnappschüssen baut,
  bildet sie auf eigene Entitäten ab.
- Abfragen über mehr als zwei Spalten in einem Aufruf, Ereignisse beim Entfernen von Komponenten, Hierarchien (Eltern und
  Kinder), Ressourcen in der Welt: was davon nötig ist, zeigt Spiel 1.
- Die Brücke nimmt keine Lichter, keine Detailstufen und keine Materialwechsel je Instanz außerhalb von `MeshRef`; eine Entität
  ohne `Pose` steht am Ursprung, eine entfernte `Pose` lässt die Instanz, wo sie war.
- Touch-Steuerung (später), Tastenkombinationen als Bindung (Umschalt+W), Rumpeln der Pads (G7a Teil 2: auf macOS nur über Core
  Haptics, nicht billig; offen), eine Belegung je Pad-Modell über die Standard-Belegung hinaus.

## Offen nach Teil 2

- **Der Weg des Spielfensters**: Vorschlag Weg (a) ([Spielfenster](#spielfenster-zwei-wege-gemessen)); die Entscheidung trifft der
  Nutzer. Danach gegebenenfalls die Stellschrauben von Weg (a) für Spiele (`MIN_PRESENT_US`, das Warten der Ansicht) und ein
  Begrenzer in `lib/game`, gemessen wie hier.
- **Die Faktoren** von Hand prüfen (Windows, Wayland, X11, macOS, Chrome, Firefox): dieselbe Empfindlichkeit, dieselbe
  Mausbewegung, derselbe Winkel? Besonders macOS (2,5 ist geschätzt) und der Browser ohne `unadjustedMovement`.
- **Die Demo auf allen Zielen laufen lassen**: In Teil 2 lief sie unter Windows im echten Fenster und im Browser (Chrome ohne
  Kopf); Linux und macOS im echten Fenster und die Messungen auf Iris Xe, HD 610 und dem Mac fehlen.
- **Bewegte Plattformen und der Controller** (G7c Teil 2) setzen auf `Pose` und `World::begin_tick` auf: der Controller als
  System, seine Kapsel aus der Pose.
- **Netcode**: gebaut in G7e Teil 1 als `game::net` ([NETCODE.md](NETCODE.md)). Er nimmt die Versionen der Spalten nicht: Ein
  Schnappschuss vergleicht die quantisierten Zustände mit dem, was der Client hat (je Client verschieden), das ist billig
  genug (rund 0,2 ms je Tick für 16 Spieler und 300 Requisiten). Die Eingabe eines Takts geht als `net::NetInput` (aus
  `TickInput` gebaut) über die Leitung.

## Spielsysteme (Spiel 2, Welle 3c)

Stand 08.12.2026. Was ein Spiel mit Geschichte braucht, allgemein in `lib/game` ([GAME2.md](GAME2.md), „Spielsysteme“):
Benutzen, Bedingungen und Wirkungen, Dialoge, Aufträge, Geld und Inventar, Speichern, Zeitleisten für Zwischensequenzen.
Alles ohne GPU und ohne Dateizugriff (zeichnen und schreiben tut die App), `#![no_std]`, ohne `unsafe`, deterministisch wie
der Rest des Kerns: geordnete Behälter (`BTreeMap`, `BTreeSet`, sortierte Listen), Geld und Mengen in ganzen Zahlen, Takte statt
Zeit, Gleitkomma nur über `+ − × ÷` und die Mathematik von `lib/physics`. Der Zustand ist einfache Daten in fester Reihenfolge,
damit ihn später auch der Netcode tragen kann (S5). Nichts darin kennt Spiel 2; die deutschen Beispiele stehen nur in den Tests.

| Teil | Wo |
| --- | --- |
| Benutzen: `Usable`, `Gaze`, `pick`, `UseTarget`, `UseEvent` | [`interact.rs`](../lib/game/src/interact.rs) |
| Geschichte: `Story`, `State`, `Facts`, `StoryEvent`, `Known` | [`story/mod.rs`](../lib/game/src/story/mod.rs) |
| Bedingungen, Wirkungen | [`story/cond.rs`](../lib/game/src/story/cond.rs), [`story/effect.rs`](../lib/game/src/story/effect.rs) |
| Dialoge und ihr Läufer | [`story/dialog.rs`](../lib/game/src/story/dialog.rs) |
| Aufträge | [`story/quest.rs`](../lib/game/src/story/quest.rs) |
| Geld, Inventar | [`story/money.rs`](../lib/game/src/story/money.rs), [`story/items.rs`](../lib/game/src/story/items.rs) |
| Zerleger der Textformate, Fehler, Texte | [`story/text.rs`](../lib/game/src/story/text.rs) |
| Zwischensequenzen | [`cutscene.rs`](../lib/game/src/cutscene.rs) |
| Speichern und Laden | [`save.rs`](../lib/game/src/save.rs) |
| Tests | [`use_t.rs`](../apps/gametest/src/use_t.rs), [`cond_t.rs`](../apps/gametest/src/cond_t.rs), [`dialog_t.rs`](../apps/gametest/src/dialog_t.rs), [`quest_t.rs`](../apps/gametest/src/quest_t.rs), [`save_t.rs`](../apps/gametest/src/save_t.rs), [`cutscene_t.rs`](../apps/gametest/src/cutscene_t.rs), [`story_t.rs`](../apps/gametest/src/story_t.rs) |

### Ein Beispiel

```rust
use jflib::game::story::{Dialog, DialogRunner, DialogStep, ItemDefs, QuestDefs, Story};
use jflib::game::interact::{Gaze, Usable, pick};
use jflib::game::{Pose, SaveBuilder, SaveId};
use jflib::physics::Filter;

let mut story = Story::new(ItemDefs::parse(&dinge)?, QuestDefs::parse(&auftraege)?);
let dialog = Dialog::parse(&kessler_txt)?;
let mut laeufer = DialogRunner::new();                             // ein Gespräch beginnt
welt.spawn_with((SaveId(1), Pose::at(kessler_ort), Usable::sphere(kopf, 0.3, "Mit Frau Kessler sprechen", "rede:kessler")));

// je Takt: was unter dem Blick liegt (der Hinweis), ein Druck auf „Benutzen“
if let Some(ziel) = pick(&welt, &Gaze::third_person(kamera.view(), figur_kopf), Some((&physik, &Filter::ALL))) {
    hinweis = Some((ziel.prompt().to_string(), ziel.anchor));      // die App zeichnet ihn
    if takt.pressed(benutzen) { aktion(ziel.press()); }            // UseEvent { entity, action }
}
match laeufer.next(&dialog, &mut story) {                          // je Takt oder je Klick
    DialogStep::Line { name, text, .. } => zeige(name, text.key()),
    DialogStep::Choose(antworten) => { /* die App zeigt sie, laeufer.choose(&dialog, &mut story, n) */ }
    DialogStep::End | DialogStep::Stuck => {}
}
story.update();                                                    // Bedingungen der Aufträge
for e in story.take_events() { /* Geld, Dinge, Aufträge, play: eine Zwischensequenz starten */ }

let mut s = SaveBuilder::new(*b"SPL2", 1);
s.section(jflib::game::story::STATE_TAG, jflib::game::story::STATE_VERSION, |w| story.write_state(w));
plat::write_file("data://spielstand.sav", &s.finish());           // die App schreibt, die Bibliothek macht die Bytes
```

### Benutzen

- **`Usable`** ist eine Komponente: eine Form im Rahmen der Entität (ihre `Pose`: Ort und Drehung, ohne Skala; ohne `Pose` im
  Rahmen der Welt), eine Kugel (`Usable::sphere`; ein Punkt ist eine kleine Kugel) oder ein Quader (`Usable::boxed`), dazu
  `reach` (Vorgabe 2 m), `prompt` (der Text des Hinweises, eine Text-Id), `action` (was ein Druck für die App bedeutet),
  `enabled`, `priority` und `body`, der eigene Körper in der Physik.
- **`Gaze`** ist der Strahl: vom Auge der Kamera entlang ihres Blicks bis `distance` (Vorgabe 50 m). Die Reichweite misst ab
  `from`: in der Ich-Sicht das Auge, in der dritten Person der Kopf der Figur (`Gaze::third_person`), denn die Kamera steht dort
  Meter hinter ihr; sonst wäre alles knapp außer Reichweite.
- **`pick`**: Jedes eingeschaltete `Usable`, in das der Strahl innerhalb seiner Weite und dessen Reichweite eintritt, ist ein
  Kandidat. Verdecken kann ein Körper der `physics::World` (die Schichten des Filters; den eigenen Körper der Figur nimmt
  `Filter::excluding` heraus), den der Strahl mehr als `SKIN` (1 mm) vor dem Eintritt trifft; der eigene Körper des Dings
  (`body`) verdeckt nie. Gewählt wird nach Priorität, dann nach dem kleineren Abstand entlang des Strahls, dann nach dem
  kleineren Index der Entität: auf jedem Ziel dieselbe Wahl. Eine Tür hinter einer Wand ist nicht zu benutzen; ein Ding mit
  höherer Priorität hinter einem anderen gewinnt, wenn nichts es verdeckt.
- **Der Hinweis**: `UseTarget` hat die Entität, ihr `Usable` (`prompt()`), den Eintrittspunkt, den Mittelpunkt der Form in der
  Welt (`anchor`, wo ein Hinweis hingehört) und die Abstände. Gezeichnet wird er von der App. **Der Druck**: `press()` gibt ein
  `UseEvent { entity, action }`; was es bewirkt (ein Gespräch, eine Tür, ein Ding aufheben), entscheidet die App, oft mit
  `Effects` (unten).
- Die Strahltests `ray_sphere` und `ray_box` (der Quader gedreht, Platten im eigenen Rahmen) sind öffentlich.

### Bedingungen und Wirkungen

Dialoge, Aufträge und Zeitleisten teilen eine kleine Sprache (eine Zeile, ein Zeichen `#` beginnt einen Kommentar):

```
cond   := or ;  or := and { ("or" | "||") and } ;  and := unary { ("and" | "&&") unary }
unary  := ("not" | "!") unary | cmp ;  cmp := sum [ ("==" | "!=" | "<" | "<=" | ">" | ">=") sum ]
sum    := prod { ("+" | "-") prod } ;  prod := neg { "*" neg } ;  neg := "-" neg | atom
atom   := ZAHL | true | false | money | "(" cond ")" | flag(F) | counter(Z) | items(D) | has(D)
        | active(A) | done(A) | failed(A) | started(A) | step(A) | at(A, SCHRITT)
```

`flag`, `has`, `active`, `done`, `failed`, `started` (alles außer „nicht begonnen“) und `at` (aktiv bei diesem Schritt) sind ja
oder nein; `counter` (0, solange nie gesetzt), `items`, `money` (in Pfennig) und `step` (die Nummer des aktuellen Schritts ab 1,
sonst 0) sind Zahlen (`i64`, die Rechnung sättigt). Die Typen prüft schon das Zerlegen: `money and flag(x)` ist ein Fehler mit
Zeile und Spalte, ebenso `money = 5` („schreib ==“), `1 < 2 < 3` und ein Wort ohne Klammern (`tür.offen` statt
`flag(tür.offen)`). Tiefer als 32 Klammern oder `not` wird abgewiesen. Namen beginnen mit einem Buchstaben oder `_` und enthalten
Buchstaben (auch Umlaute), Ziffern, `_` und `.`. Spalten zählen Zeichen, nicht Bytes. Ausgewertet wird gegen den Trait `Facts`
(`Story` beantwortet ihn; eine App kann eigene Fakten liefern).

Wirkungen sind eine Liste, mit `;` getrennt, und wirken **ganz oder gar nicht** (`Story::apply`: sie laufen auf einer Kopie des
Zustands; scheitert eine, bleibt alles, wie es war, und der Fehler sagt, welche und warum):

| Wirkung | Was |
| --- | --- |
| `set F`, `clear F` | eine Marke an, aus |
| `counter Z = N`, `+= N`, `-= N` | ein Zähler (sättigt) |
| `give D [N]`, `take D [N]` | Dinge ins Inventar (abgewiesen ohne Platz oder über dem Gewicht) und hinaus (abgewiesen bei zu wenigen) |
| `earn N`, `pay N`, `charge N` | Geld in Pfennig: dazu; ab, abgewiesen unter dem Kredit (Vorgabe 0: nie unter null); ab, auch in Schulden |
| `start A`, `advance A`, `finish A`, `fail A` | einen Auftrag beginnen (ein zweites Mal: nichts), den aktuellen Schritt erledigen, ihn ganz erledigen (mit Belohnung), scheitern lassen |
| `play Z`, `event E` | für die App: eine Zeitleiste starten, ein eigenes Ereignis |

Was geschah, meldet `Story::take_events()` in der Reihenfolge, in der es geschah (`StoryEvent`: Marke, Zähler, Geld von–bis,
Dinge von–bis, Auftrag begonnen, Schritt, erledigt, gescheitert, `Play`, `Event`; `Refused` für eine abgewiesene Liste eines
Dialogs oder einer Zeitleiste; `Blocked`, wenn die Wirkungen eines erledigten Schritts nicht passen). Marken und Zähler melden
nur Änderungen.

### Dialoge

Ein eigenes Textformat, eine Anweisung je Zeile, Einrücken frei (JFScript bleibt unverändert und `lib/game` hängt nicht an ihm):

```
dialog kessler
speaker kessler "Frau Kessler"
speaker du

node start
  kessler: "Guten Tag! Sind Sie der Großneffe vom alten Brenner?"
  if done(taschenuhr) -> danke
  if active(taschenuhr) -> wartet
  kessler: "Meine Taschenuhr steht still." @kessler.uhr
  -> frage

node frage
  answer "Ich sehe sie mir an." do start taschenuhr; give taschenuhr -> zusage
  answer "Was zahlen Sie?" if not flag(lohn.gefragt) do set lohn.gefragt -> lohn
  answer "Heute nicht." -> end
...
```

- **Anweisungen**: `SPRECHER: TEXT [if COND]` (eine Zeile, gesagt, wenn die Bedingung gilt), `answer TEXT [if COND] [do WIRKUNGEN]
  [-> ZIEL]` (eine Antwort, angeboten, wenn die Bedingung gilt), `do WIRKUNGEN`, `-> ZIEL` (ein Knoten oder `end`), `end` und
  dieselben mit `if COND` davor (`if COND -> ZIEL`, `if COND do …`, `if COND end`). `speaker` steht vor dem ersten Knoten.
- **Ablauf**: Der erste Knoten ist der Anfang. Aufeinander folgende Antworten bilden eine Wahl; wird keine angeboten, geht der
  Knoten danach weiter. Eine Antwort ohne Ziel geht nach ihren Antworten weiter. Das Ende eines Knotens beendet den Dialog (kein
  Hineinfallen in den nächsten). Eine Antwort mit Wirkungen, die abgewiesen werden (zu wenig Geld), wird nicht genommen: Die Wahl
  bleibt offen (`ChooseError::Refused`). Ein `do`, das abgewiesen wird, meldet `StoryEvent::Refused`, der Dialog geht weiter.
- **Texte: gewählt ist der deutsche Text in der Datei.** Sein Schlüssel für einen Katalog ist der Text selbst, wie es
  `ui::i18n::Catalog` schon macht (die Quellsprache ist der Schlüssel); `@schlüssel` gibt einen festen Schlüssel, wo derselbe
  deutsche Text zwei Übersetzungen braucht oder sich der Text ändern soll, ohne die Übersetzungen zu verlieren. `texts()` gibt
  alle Texte einer Datei für einen Katalog. Gegenweg: nur Ids in den Dateien und alle Texte in einer Tabelle; dann liest sich
  kein Dialog ohne die Tabelle, und das Schreiben auf Deutsch wird mühsam.
- **`DialogRunner`** (`node`, `pc`, die offene Wahl, beendet: einfache Daten, `write`/`read` für einen Spielstand mitten im
  Gespräch): `next(&dialog, &mut story)` gibt die nächste Zeile (`DialogStep::Line { speaker, name, text }`), die angebotenen
  Antworten (`Choose`), `End`, oder `Stuck`, wenn 10 000 Anweisungen ohne Zeile oder Wahl vergehen (Sprünge im Kreis).
  `choose(&dialog, &mut story, n)` nimmt die n-te angebotene Antwort. Wirkungen und Sprünge auf dem Weg laufen in `next`.
- **Prüfen**: `problems(&Known)` für die Tests des Inhalts: Sprünge zu unbekannten Knoten, Knoten, die kein Sprung erreicht,
  nicht erklärte Sprecher, Anweisungen nach einem unbedingten Sprung oder `end`, ein `@schlüssel` mit zwei Texten, unbekannte
  Dinge, Aufträge, Schritte und Zeitleisten (`Known::of(&story).with_timelines(&[...])`). Zerlegungsfehler nennen Zeile und Spalte.

### Aufträge

```
quest taschenuhr "Die Taschenuhr"
  step feder "Besorge eine Unruhfeder." when has(unruhfeder) and flag(feder.bezahlt)
  step reparieren "Repariere die Uhr." when flag(uhr.repariert) do take unruhfeder
  step zurueck "Bring die Uhr zurück."
  reward earn 800; set ruf.uhrmacher; play abschluss
  fail when flag(uhr.verloren)
  start when flag(brief.gefunden)
```

- Zustände: `NotStarted`, `Active(Schritt ab 0)`, `Done`, `Failed`. Ein Schritt ist erledigt, wenn seine `when`-Bedingung gilt
  (`Story::update`, einmal je Takt) oder durch `advance`; dann laufen seine `do`-Wirkungen, beim letzten die Belohnung. Ein Schritt
  ohne `when` wartet auf `advance`. `start when` beginnt einen Auftrag, `fail when` lässt einen aktiven scheitern.
- `update` geht die Aufträge in der Reihenfolge der Datei durch; einer kann mehrere Schritte in einem Aufruf nehmen, spätere sehen,
  was frühere änderten. Passt die Belohnung nicht (kein Platz), bleibt der Auftrag bei seinem Schritt, `StoryEvent::Blocked` kommt
  einmal, und der nächste `update` versucht es wieder. Aufträge, die einander tiefer als 16-mal beginnen oder erledigen, werden
  als Ganzes abgewiesen.
- `journal()` gibt die begonnenen Aufträge in der Reihenfolge ihres Beginns, mit Titel, Zustand, dem Text des aktuellen Schritts
  und den Texten der erledigten: was eine Seite „Aufträge“ zeigt.

### Geld und Inventar

- **Geld** ist eine ganze Zahl der kleinsten Einheit, nie ein Gleitkomma: 1 Mark = 100 Pfennig, 350 sind 3,50 Mark
  (`format_money(350, ',')` = „3,50“; die App hängt „M“ an). `Wallet { balance, credit }`: `pay` wird abgewiesen, wo der Stand
  unter `−credit` fiele (Vorgabe 0); `charge` nimmt auch in Schulden (eine geerbte Werkstatt samt Schulden). Stände sättigen bei
  ±10¹⁵.
- **Dinge** aus einer Datei, eines je Zeile: `item zahnrad "Zahnrad" stack 20 weight 2` (`stack`: wie viele einen Stapel bilden,
  1 = nicht stapelbar, die Vorgabe; `weight` in Gramm). **Das Inventar** hält Stapel in Plätzen, in der Reihenfolge, in der sie
  kamen, mit einer Grenze an Plätzen und an Gewicht (`Inventory::new(plätze, gramm)`). `add` füllt erst die Stapel des Dings in
  der Reihenfolge der Plätze, dann neue Plätze am Ende, und wird als Ganzes abgewiesen, wenn die Plätze oder das Gewicht nicht
  reichen; `take` leert die letzten Stapel zuerst, ein leerer Stapel gibt seinen Platz frei. So sind alle Stapel eines Dings voll
  bis auf den letzten.

### Speichern und Laden

`save` macht die Bytes, die App schreibt sie (`plat::write_file`, `data://`) und liest sie. Aufbau (Little Endian):

| Byte | Länge | Inhalt |
| ---: | ---: | --- |
| 0 | 4 | „JFSV“ |
| 4 | 2 | `FORMAT` (1): das Format des Behälters |
| 6 | 2 | 0 |
| 8 | 4 | das Kennzeichen der App (vier Bytes nach ihrer Wahl: der Spielstand eines anderen Spiels wird abgewiesen) |
| 12 | 4 | die Version der Daten der App (eine ältere hebt `migrate` Schritt für Schritt an) |
| 16 | 4 | die Zahl der Abschnitte |
| 20 | 4 | die Länge der ganzen Datei samt Prüfsumme |
| 24 | … | Abschnitte: Kennzeichen (4), Version (2), 0 (2), Länge (4), Bytes |
| Ende − 4 | 4 | CRC-32 (IEEE, wie zlib) über alles davor |

- **`SaveBuilder`** sammelt Abschnitte (`section(tag, version, |w| …)`), `finish()` gibt die Bytes; derselbe Zustand gibt dieselben
  Bytes (keine Uhrzeit, keine Adresse; Mengen und Karten sortiert). **`SaveFile::parse(bytes, app)`** prüft in dieser
  Reihenfolge: Länge, Kennung, Format, die Länge im Kopf gegen die wirkliche (abgeschnitten oder gewachsen), die Prüfsumme,
  die App, die Tabelle der Abschnitte; was nicht passt, wird mit einem `SaveError` abgewiesen, ohne Panik, was auch immer die
  Bytes sind. `migrate(aktuell, schritt)` ruft den Schritt der App, solange die Version älter ist (er muss sie anheben), und
  weist eine neuere ab (`TooNew`).
- **`Writer` und `Reader`** sind die Grundbausteine eines Abschnitts (`u8` bis `u64`, `i64`, `f64` als seine Bits, `bool`, Text mit
  Länge); ein `Reader` weist ab, was über sein Ende liefe, eine Anzahl, die die übrigen Bytes nicht halten können (keine riesigen
  Speicheranforderungen aus kaputten Daten), Text, der kein UTF-8 ist, und nicht endliche Zahlen (`finite`).
- **Die Geschichte**: `Story::write_state` / `read_state` (Abschnitt `STATE_TAG` „STRY“, Layout `STATE_VERSION` 1): Marken,
  Zähler (sortiert, streng aufsteigend, sonst abgewiesen), Geld, Inventar mit Grenzen, Aufträge, die Zahl der begonnenen. Ein
  abgewiesenes Lesen lässt die Geschichte, wie sie war. `DialogRunner` und `TimelinePlayer` haben `write`/`read`.
- **Die Welt**: Eine App wählt, welche Komponenten in den Spielstand gehen. `SaveId(u64)` ist eine Komponente, der Name einer
  Entität über Läufe hinweg (ihn gibt der Inhalt, nicht die `World`: Indizes und Generationen ändern sich). `write_ids` und
  `write_column::<T: Persist>` schreiben die Entitäten mit `SaveId` und ihre Komponenten in der Reihenfolge der Ids; `read_ids` und
  `read_column` lesen, ohne etwas zu ändern (die App prüft so alles, bevor sie anwendet); `apply_ids` macht die benannten
  Entitäten der Welt zu denen des Spielstands (eine, deren Id fehlt, geht: ein aufgehobenes Ding; eine fehlende wird
  erzeugt: ein fallen gelassenes), `apply_column` setzt die Werte und nimmt `T` dort weg, wo kein Wert steht. `Pose` und
  `Transform` sind `Persist` (geladen steht eine Pose still). Die App lädt so: erst die Welt aus dem Inhalt bauen, dann den
  Spielstand darüber legen.

### Zwischensequenzen

```
timeline abschluss
rate 60
figure kessler
camera 0 eye 0 0 0 target 0 0 -10 fov 60
camera 100 eye 10 0 0 target 0 0 -10 fov 40
camera 200 eye 10 0 10 target 0 0 -10 ease linear curve
bars 0 0
bars 30 1
text 40 120 "Sie läuft wieder!" speaker kessler
path kessler 60
  point 0 0 0 speed 1.25
  point 3 0 4 speed 2 wait 30
  point 3 0 10
at 90 do give zahnrad 3; event glocke
```

- Spuren nach Takten (`rate`, Vorgabe 60 wie `FixedTick`): **Kamera** (Auge, Ziel, Bildwinkel in Grad), zwischen zwei Schlüsseln
  auf der Geraden oder mit `curve` auf einer Catmull-Rom-Kurve durch die Schlüssel daneben (die Enden doppelt), beide nach dem
  „ease“ des Ziel-Schlüssels getaktet: `linear` u, `in` u², `out` u (2 − u), `inout` u² (3 − 2u), die Vorgabe der Kamera: sie
  fährt an jedem Schlüssel weich an und hält weich; `linear` lässt sie durchfahren. Der Bildwinkel folgt linear im getakteten Maß.
  **Wege der Figuren** (`path FIGUR TAKT`, dann `point X Y Z [speed M/S] [wait TAKTE]`): wo die Figur sein soll, ihre Richtung
  als Gierwinkel, ihre Geschwindigkeit, ob sie geht, wartet, angekommen ist oder noch nicht begonnen hat: Ziele für die Animation
  der App, keine Posen. **Texte** (Untertitel mit Dauer), **Balken** oben und unten (0 bis 1, linear oder mit `ease`), **Wirkungen**
  bei einem Takt (`at TAKT do …`, auch `play` und `event`).
- `sample(takt)` ist eine reine Funktion des Takts; `TimelinePlayer::tick(&tl, &mut story)` lässt die fälligen Wirkungen laufen
  und gibt den Takt zum Abtasten, `skip` lässt alle noch nicht gelaufenen laufen, jede genau einmal, und steht am Ende: derselbe
  Zustand wie bis zum Ende gespielt. Wirkungen hinter einer festen `length` laufen beim letzten Takt (die Prüfung meldet sie).
- `problems(&Known)`: Schlüssel außer der Reihe oder auf einem Takt (sie werden sortiert), was hinter einer festen Länge liegt,
  Wege nicht erklärter Figuren, Wege einer Figur, die sich überschneiden, unbekannte Dinge, Aufträge, Zeitleisten.

### Tests der Spielsysteme

`gametest --test use,cond,dialog,money,quest,save,cutscene,story` (in `--check` enthalten). Die Referenzen teilen keinen Code mit
`lib/game`:

| Gruppe | Prüft | Ergebnis |
| --- | --- | --- |
| `use` | eine Unruhfeder (Kugel) vor dem Auge: Abstand 1,8 m, Eintrittspunkt, Anker, Hinweis, der Druck; eine Tür hinter einer Wand (verdeckt; ohne Physik gewählt), ihr eigener Körper auf derselben Fläche verdeckt nicht, eine Scheibe 4 cm davor schon (und nicht mehr, wenn der Filter sie ausnimmt); außer Reichweite, aus der dritten Person (Kamera 3 m hinter der Figur, Reichweite ab dem Kopf), ausgeschaltet; eine gedrehte Entität (Quader im eigenen Rahmen); Gleichstand (der kleinere Index, in beiden Reihenfolgen des Erzeugens), Priorität vor Abstand, die Reihenfolge der Spalte geändert; je 10 000 Zufallsstrahlen gegen Kugeln und gedrehte Quader: ein Treffer liegt auf der Oberfläche (10⁻⁹) und 1 µm davor außen, ein Fehlschuss kommt der Kugel nie nah (geschlossene Form) bzw. hat keinen Punkt im Quader (alle 5 mm bis 20 m) | 17 Prüfungen, 0 falsch |
| `cond` | 50 Bedingungen von Hand gegen feste Fakten (Vorrang, Linksassoziativität, Sättigung an `i64::MAX` und `MIN`, Kommentare, `&&`/`!`); 24 Fehler mit Zeile, Spalte und Text (auch Spalten nach Umlauten, 32 Klammern gehen, 33 nicht); 20 000 Zufallsbedingungen bis Tiefe 5, mit so wenigen Klammern gedruckt, wie der Vorrang erlaubt, gegen einen Baumauswerter des Tests auf vier Zufallszuständen; 20 000 zufällige Zeilen aus Bruchstücken und jedes Präfix von 400 gültigen Bedingungen (eine Antwort, keine Panik, Fehler innerhalb des Texts); Wirkungen: 16 Wirkungen aller 14 Arten zerlegt, 8 Fehler | 12 Prüfungen, 0 falsch |
| `dialog` | das Gespräch mit Frau Kessler: drei Besuche als Mitschrift von Hand (Wahl, versteckte Antwort, Sprung zurück, Auftrag begonnen, Uhr gegeben und zurück); Antwort mit abgewiesener Zahlung (Wahl bleibt offen, nichts geändert), Antwort 5, Wahl auf einer Zeile, keine angebotene Antwort (weiter danach), abgewiesenes `do` (`Refused`), Zeilen mit Bedingung, Sprünge im Kreis (`Stuck`), Indizes hinter dem Dialog, ein leerer Dialog; ein Läufer mit offener Wahl gespeichert (14 Bytes) und gelesen; die Prüfung Zeile für Zeile (8 Funde, ohne `Known` 5, das Beispiel 0); 15 Zerlegungsfehler; 5000 veränderte Dateien (gelöschte, doppelte, ersetzte Zeichen, vertauschte Zeilen), die zerlegten mit zufälligen Antworten bis 50 Schritte | 25 Prüfungen, 0 falsch |
| `money` | Geldbeutel von Hand (Zahlung bis 0, abgewiesen, Kredit, Schulden, negative Beträge, Sättigung bei ±10¹⁵, `format_money`); die Datei der Dinge und 6 Fehler; ein Inventar mit 4 Plätzen und 1000 g Schritt für Schritt von Hand (Stapel füllen, neue Plätze, abgewiesen ohne Platz, zu schwer, unbekannt, die letzten Stapel zuerst); 20 000 Zufallsschritte gegen ein Modell des Tests und die geschlossene Form „alle Stapel voll bis auf den letzten“ (Plätze = Σ ⌈Menge / Stapel⌉), dazwischen neue Grenzen | 27 Prüfungen, 0 falsch |
| `quest` | die Datei der Aufträge und 8 Fehler; ein Auftrag Schritt für Schritt mit den Ereignissen von Hand (Beginn, zweiter Beginn ohne Wirkung, Bedingung erst mit Bezahlung, zwei Schritte in einem `update`, `advance` zum Ende mit Belohnung in Reihenfolge, Fehler für erledigte und unbekannte Aufträge), Tagebuch in der Reihenfolge des Beginns, `start when`, `fail when`; ganz oder gar nicht (eine Zahlung an fünfter Stelle lässt alles, wie es war); Belohnung ohne Platz (bleibt, `Blocked` einmal, danach erledigt); Schritte, die ihren Auftrag weiterschieben: tiefer als 16 abgewiesen | 27 Prüfungen, 0 falsch |
| `save` | CRC-32 gegen eine bitweise Rechnung (2000 Puffer) und den Prüfwert `cbf43926`; eine Datei Byte für Byte von Hand; die Grundbausteine; jede Kürzung eines Spielstands der Geschichte (kurz oder Länge) und jede einzelne Bitkippung (Kennung 32, Format 16, Länge 32, alle übrigen an der Prüfsumme: keine angenommen); andere App, Format 2, ein Byte mehr, ein zu langer Abschnitt, reservierte Bytes, ein Kennzeichen doppelt, Bytes nach dem letzten Abschnitt; 20 000 Beschädigungen hinter einer passenden Prüfsumme (Behälter oder Leser weisen ab oder lesen einen Zustand, der dieselben Bytes schreibt); derselbe Zustand in anderer Reihenfolge erreicht gibt dieselben Bytes, speichern–laden–speichern ebenso; eine Migration von 1 auf 2, `TooNew`, ein Schritt, der nicht anhebt; die Welt: aufgehoben, fallen gelassen, Türen offen, eine gedrehte Pose, geladen in eine anders erzeugte Welt, dieselben Bytes zurück; Ids außer der Reihe, eine Pose mit NaN | 37 Prüfungen, 0 falsch |
| `cutscene` | die Kurven bei ¼ (0,25, 0,0625, 0,4375, 0,15625); die Kamera an 8 Takten von Hand (die Catmull-Rom-Mitte (10,625, 0, 5)), je Kurve 41 Takte gegen den getakteten Bruchteil, der View; die Balken an 8 Takten (bei 590: 7/27), die Untertitel an ihren Grenzen; der Weg von Frau Kessler an 9 Takten (240 + 30 + 180 Takte, Richtung gegen den Sinus und Kosinus des Gierwinkels), zwei Wege einer Figur; Wirkungen als Zehnerpotenzen: gespielt 0 … 100, übersprungen nach jedem Takt 0 … 102 dieselbe Summe 11111 und derselbe Zustand, das Beispiel übersprungen nach 45 Takten wie gespielt; der Spieler als 9 Bytes; abgewiesene Wirkung zählt als gelaufen; die Prüfung (7 Funde, das Beispiel 0); 16 Zerlegungsfehler; 5000 veränderte Dateien, abgetastet, gespielt, übersprungen | 27 Prüfungen, 0 falsch |
| `story` | „Die Taschenuhr“: der Inhalt ohne Funde der Prüfungen; das Ende von Hand (950 Pfennig = 500 − 350 + 800, 3 Zahnräder aus der Zwischensequenz, Auftrag erledigt, die fünf Marken, die Feder aufgehoben, die Tür offen, das Tagebuch); gespeichert und geladen nach dem Bezahlen, mit offener Wahl bei Albrecht und im 100. Takt der Zwischensequenz: dieselbe Prüfsumme und derselbe Zustand; zweimal gespielt gleich; ein beschädigter Spielstand abgewiesen; laden und speichern gibt dieselben Bytes | 10 Prüfungen, 0 falsch |

**Prüfsumme** `gametest --storysum`: die Geschichte „Die Taschenuhr“ (Gruppe `story`) Takt für Takt: der Hinweis unter dem Blick,
die Zeilen und Wahlen der Dialoge, die Ereignisse der Geschichte, die Abtastungen der Zwischensequenz, am Ende die Bytes des
Spielstands. Gespeichert und geladen nach dem Bezahlen, mit offener Wahl und mitten in der Zwischensequenz (über eine Datei in
`mem://`) gibt sie dieselbe Zahl.

| Ziel | Build | `--storysum` |
| --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | Entwicklung | `cceb36ebd708b800` (14 325 Werte) |
| Linux x86-64 (glibc) in WSL Ubuntu 24.04 | Entwicklung | `cceb36ebd708b800` |
| Browser: WebAssembly in Node (`tests/web.mjs`), einfach, SIMD und Threads | Entwicklung | `cceb36ebd708b800` |

`--checksum` (`8edfe993e4ffcb65`) und `--netsum` (`4118995e45c0c067`) sind unverändert. Nicht gelaufen: macOS, Android, ARM64.

### Was nicht gebaut ist

- Eine Übersetzung: Die Texte haben Schlüssel, die Kataloge macht die App (`texts()` sammelt sie).
- Wege über einen Graphen, Verkehr, Tageszeit (andere Wellen); Animation, Hinweise und Balken zeichnen (die App).
- Ein Spielstand, der Teile einer Zelle aus dem Nachladen kennt (Welle 3a): Die App gibt dafür jeder Entität eines Inhalts eine
  `SaveId`, die Zellen bauen ihre Welt; `apply_ids` legt den Spielstand darüber.
- Kompression und Verschlüsselung des Spielstands; Speicherplätze und Vorschaubilder (die App).

## Zellen und Nachladen (Spiel 2, Welle 3a)

Die große Welt von Spiel 2 (S8, [GAME2.md](GAME2.md#was-die-engine-dafür-braucht), G7j) in quadratischen Zellen, die um den
Spieler geladen und hinter ihm wieder verworfen werden, mit einem Ursprung des Bildes, der der Kamera folgt, und komprimierten
Texturen. Gebaut in Welle 3a:

| Teil | Wo |
| --- | --- |
| Raster, Zellen, Ursprung, der Streamer, die Kollision der Zellen | [`lib/game/src/cells.rs`](../lib/game/src/cells.rs) |
| Die Dateien: eine je Zelle, das Paket der Welt | [`lib/game/src/cellfile.rs`](../lib/game/src/cellfile.rs) |
| Die Zellen in einer render3d-Szene, der Ursprung der Szene | [`lib/game_render3d/src/cells.rs`](../lib/game_render3d/src/cells.rs) |
| BC7-Felder, `add_texture_levels`, KTX2 | [`lib/render3d/texture.rs`](../lib/render3d/texture.rs), [`lib/render3d/ktx2.rs`](../lib/render3d/ktx2.rs) |
| Kanten über Stücke einer Fläche hinweg | `physics::active_edge_flags`, `TriMesh::with_edge_flags` ([`lib/physics/src/mesh.rs`](../lib/physics/src/mesh.rs)) |
| Der Bäcker (`modeltool SZENE.jfs --zellen ORDNER`), Bilder und Messungen | [`apps/modeltool/src/cellbake.rs`](../apps/modeltool/src/cellbake.rs), [`cellshow.rs`](../apps/modeltool/src/cellshow.rs) |
| Tests | [`apps/gametest/src/cells_t.rs`](../apps/gametest/src/cells_t.rs) (Gruppe `cells`), [`apps/render3dtest/celltest.rs`](../apps/render3dtest/celltest.rs) (`cells`, `compressed`), `modeltool --test zellen` |

### Ein Beispiel

```rust
use jflib::game::cells::{CellColliders, Origin, StreamParams, Streamer};
use jflib::game::{assets::Loading, cellfile::Pack};
use jflib::game_render3d::cells::{CellScene, follow};

let pack = Pack::decode(&plat::read_file("data://welt/world.pack")?)?;
let mut streamer = Streamer::new(&pack, "data://welt", StreamParams::default(), Loading::default_for_target());
let mut scene_cells = CellScene::new(&pack, "data://welt", Loading::default_for_target(), &renderer);
let mut colliders = CellColliders::new();
let mut origin = Origin::default();

// je Bild: um die Figur laden, was nah ist, verwerfen, was weit ist
for ev in streamer.update(&[figur]) {
    colliders.apply(&ev, &streamer, &mut physik);          // die Kollision der Zelle in die Welt und wieder heraus
    scene_cells.apply(&ev, &streamer, &mut renderer, &mut scene)?;
}
scene_cells.update(&streamer, &mut renderer, &mut scene)?; // Texturen hoch, fertige Zellen ins Bild
if !streamer.ready_around(figur, 8.0) { /* den Takt anhalten: Ladebildschirm */ }
origin.update(kamera);
follow(&origin, &mut scene);                                // was die GPU sieht, ist relativ zum Ursprung
```

### Entscheidungen

- **Zellen von 128 m** (einstellbar, `Grid::new`), wie im Plan. Die Stadt (etwa 700 × 600 m) sind rund 6 × 5 Zellen, die Welt von
  3 × 3 km 24 × 24. Eine Zelle ist die Einheit des Ladens und der Übergabe: Die Ecke der Stilprobe (40 × 30 m, 144 000 Dreiecke
  ohne die Figur) füllt eine ihrer Zellen mit 86 000 Dreiecken, 652 Instanzen und 6,4 MB; eine Zelle der Stadt in dieser Dichte
  wäre ein Vielfaches davon, bis die Detailstufen (Welle 4b) kommen. Kleinere Zellen (64 m) hießen viermal so viele Dateien,
  Übergaben und Grenzen bei gleichem Inhalt, größere (256 m) viermal so große Brocken je Übergabe (die Spitze im Bild wächst mit).
  Eine Zweierpotenz hält Ecken und Ursprung genau: Eine Zelle sitzt an (x · 128, 0, z · 128), der Ursprung auf Vielfachen von
  512 m, ihre Differenz ist in `f32` genau.
- **In `lib/game`, kein eigenes Crate**: Die Zellen bauen auf den Assets (Laden im Hintergrund, Referenzen) und auf `lib/physics`
  (die Kollision), beides gehört `lib/game`; ein Server ohne GPU braucht die Kollision der Zellen auch. Was gezeichnet wird, liegt
  wie bisher in `game_render3d`. Ein Crate `game_world` hätte nur `lib/game` neu exportiert.
- **Die Physik verschiebt nie ihren Ursprung**: Positionen bleiben `f64` im Rahmen der Welt (1e-12 m bei 3 km), ein Kollider sitzt
  an der Ecke seiner Zelle, seine Ecken in `f32` relativ zu ihr (überall in der Welt dieselbe Genauigkeit, rund 8 µm). Der Ursprung
  (`Origin`) betrifft nur, was die GPU bekommt. Darum kann ein Wechsel des Ursprungs eine Figur nicht bewegen, und eine Figur geht
  über Zellgrenzen bitgleich wie in einer Welt aus allen Zellen (Gruppe `cells`).
- **Der Ursprung** folgt der Regel von `Bridge::follow`: Ist das Auge auf einer Achse mehr als einen Schritt (512 m, wie
  `ORIGIN_STEP` der Brücke) vom Ursprung, springt er auf das Auge, gerundet auf den Schritt; `update` meldet das als `Rebase { from,
  to }` für alle, die selbst `f32` relativ zum Ursprung halten. render3d rechnet Instanzen und das Gelände der Welle 1c schon relativ
  zum Ursprung der Szene (`Scene::set_origin`); `follow` hält ihn bei dem des Spiels.
- **Die Kanten an den Grenzen**: Ein Dreiecksnetz je Zelle hätte an jeder Grenze offene Kanten (aktiv: der Character-Controller
  bliebe an flachem Boden hängen, „ghost collisions“). Der Bäcker rechnet die aktiven Kanten über die ganze Szene
  (`physics::active_edge_flags`) und gibt jeder Zelle ihren Teil (`TriMesh::with_edge_flags`, beides neu in `lib/physics`, nur
  Ergänzungen; die Rechnung ist die von `TriMesh::new`, ihre Bits hängen nicht von der Reihenfolge der Dreiecke ab, die Prüfsummen
  von `physicstest` sind unverändert). Eine Grenze ist für eine Figur damit wie eine Kante im Inneren eines Netzes.
- **Ein eigenes Format, nicht glTF**: Eine Zelle braucht Kollision mit Kantenbits, Zählungen für Budgets, Verweise auf ein Paket
  geteilter Materialien und Texturen und eine Prüfung jeder Zahl; glTF hat nichts davon und kostet einen JSON-Parser je Zelle.
  Beide Dateien: Kopf fester Länge (Magie, Version, Länge des Kopfs und des Körpers, ein 64-Bit-Hash über die ganze Datei), dann
  Abschnitte mit Kennung und Länge (unbekannte werden übersprungen), Little-Endian, jede Zahl und jeder Index vor dem Anlegen von
  Speicher geprüft. Die Dateien nennen keine Pfade: Zelle (x, z) ist `cells/X_Z.cell`, eine Textur `tex/NAME.ktx2` (NAME nur
  a-z 0-9 _ -).
- **Texturen außerhalb der Zellen**: Das Paket (`world.pack`) hält die Materialien (die von glTF, wie `render3d::gltf::upload` sie
  macht), die Texturen (Name, Farbraum) und die Liste der Zellen mit Zählungen und Grenzen; eine Zelle nennt Materialien des
  Pakets. Eine Textur wird geladen, wenn die erste Zelle sie braucht, und geht mit der letzten (gezählt in `CellScene`).
- **KTX2, nur was gebraucht wird**: BC7 und RGBA8, sRGB und linear, 2D, alle Stufen, ohne Superkompression (BC7 komprimiert
  schon; Zstandard bräuchte einen zweiten Decoder für ein Drittel der Bytes). Der Leser verlangt die Stufen dort, wo die
  Spezifikation sie hinlegt (die kleinste zuerst, ausgerichtet), und den Deskriptor, der zum Format passt; alles andere lehnt er ab,
  ohne Panik.
- **Normalenkarten in BC7, nicht BC5**: render3d hält je Größenklasse und Farbraum ein Feld eines Formats, der Shader liest
  Normalen als rgb. BC5 bräuchte eigene Felder (zehn Bindungen mehr, WebGPU erlaubt 16 Texturen je Stufe, der Fragment-Shader
  des Geländes nutzt schon 14) und eine Rekonstruktion von z im Shader, also neue Shader für alle Wege. BC7 lässt Felder,
  Bindungen und Shader, wie sie sind; der Fehler der Normalenkarten der Stilprobe liegt im Mittel unter einer Stufe.
- **BC7-Felder für den ganzen Renderer**: `RendererDesc::compressed_textures` (neues Feld, Vorgabe aus) macht auf einem Gerät mit
  BC alle Felder BC7. `add_texture_levels` nimmt fertige Stufen (die einer KTX2-Datei): BC7 geht in BC7-Felder, wie es ist, und
  wird für RGBA8-Felder auf der CPU dekodiert (Browser ohne BC, iOS, Android: dieselben Dateien); RGBA8 geht in RGBA8-Felder und
  wird für BC7-Felder kodiert. `add_texture` kodiert in BC7-Felder mit der schnellen Stufe (für die wenigen Texturen, die ein Spiel
  zur Laufzeit macht). Ohne das Feld ändert sich nichts.
- **Die Stufe des Kodierers: `normal`** (img_dds: die Modi 1, 3, 4, 5, 6, 7). Gemessen an 21 der 147 Texturen der Stilprobe
  (1024 Texel, mit Stufen; unter Last anderer Sitzungen): schnell 0,035 s je Textur, Fehler (RMS) im Mittel 0,54, die schlechteste
  1,27, größter Fehler 44 Stufen (Blöcke an harten Kanten); normal 0,50 s, 0,38 / 0,61 / 22; gründlich 3,77 s, 0,27 / 0,56 / 22.
  `normal` liegt nah an `gründlich` für ein Siebtel der Zeit; `schnell` macht an einigen Texturen sichtbare Blöcke. Die 145
  Texturen der Stilprobe kodiert der Bäcker so in 27 s (ruhigere Maschine) bis 80 s (unter Last).
- **Erzeugt, nicht eingecheckt**: Die gebackene Stilprobe sind 11 MB Zellen und 203 MB Texturen (BC7; RGBA8: 811 MB), weit über
  der Grenze von 1 MB für neue Binärdateien. Der Bäcker macht Byte für Byte dieselben Dateien (geprüft: zweimal backen, gleich;
  `zellen checksum=` in seiner Ausgabe); das Spiel (Welle 4a) backt sie beim Bauen, wie `tools/content.py` die Inhalte von Spiel 1.

### Der Streamer

`Streamer::new(&pack, ordner, StreamParams, Loading)` kennt die Zellen des Pakets und lädt sie über `Assets<Cell>` (im Hintergrund
dekodiert: die Datei, dann die Bäume der Kollisionsnetze, alles auf dem Thread des Laders). `update(&foci)` je Bild:

1. **Verwerfen**: Zellen, die weiter als `unload_radius` von jedem Fokuspunkt sind (horizontal bis zum Quadrat der Zelle), gehen;
   eine gezeigte meldet `CellEvent::Hide`.
2. **Laden**: gelistete Zellen innerhalb `load_radius` ohne Platz, die nächste zuerst (Abstand², dann die Id), höchstens
   `requests_per_update` je Aufruf.
3. **Fertig dekodierte** werden `Ready` (oder `Failed`, einmal gemeldet: `CellEvent::Failed`).
4. **Übergabe**: die bereiten, die nächste zuerst, höchstens `shows_per_update` Zellen und `show_triangles` Dreiecke (die erste
   immer) → `CellEvent::Show`; der Aufrufer legt Kollision und Instanzen an (`streamer.cell(id)`).

Zwischen den beiden Radien bleibt eine Zelle, wie sie ist (Hysterese: hin und her über eine Grenze lädt nichts doppelt). Die
Vorgaben: laden bis 320 m, verwerfen ab 448 m, 4 Ladeaufträge und 2 Zellen mit höchstens 600 000 Dreiecken je Bild.
`ready_around(p, r)` sagt, ob jede gelistete Zelle im Umkreis gezeigt ist: Solange nicht, hält ein Spiel seinen Takt an (mit
`Loading::Background` hängt der Zeitpunkt, an dem eine Zelle fertig wird, von der Maschine ab; mit `Loading::Frames` nicht).
`CellColliders` legt die Kollider einer gezeigten Zelle in eine `physics::World` oder eine `Simulation` (feste Körper,
`StaticBodies`) und nimmt sie bei `Hide` wieder heraus; der Benutzerwert eines Körpers ist der Schlüssel seiner Zelle
(`CellId::key`). `CellScene` (in `game_render3d`) lädt bei `Show` die Texturen der Zelle (geteilt, gezählt), legt die Zelle ins
Bild, sobald sie oben sind (Meshes, Materialien, Instanzen an der Ecke der Zelle), und nimmt bei `Hide` Instanzen, Meshes und
was keine andere Zelle braucht, wieder weg.

### Der Bäcker

`modeltool SZENE.jfs --zellen ORDNER [--zelle M] [--tex N] [--bc7 schnell|normal|gruendlich|aus]` führt das Skript einer Szene aus
(wie `strassenecke.jfs`: Modelle, in eine Szene gesetzt), schreibt ihr glTF im Speicher (`export_rich`) und schneidet es: jedes
Primitiv ganz in die Zelle der Mitte seiner Hülle (ein Haus wird nie zerschnitten), gehäutete ausgelassen (eine Figur ist eine
Entität des Spiels, nicht die Welt). Ein Mesh, das nur eine Instanz nutzt (in modeltools Szenen alle), steht im Rahmen seiner Zelle;
eines, das mehrere nutzen, einmal je Zelle in seinem eigenen Rahmen mit der Lage jeder Instanz. Die Kollision einer Zelle ist ein
verschweißtes Dreiecksnetz aus den Dreiecken ihrer Instanzen mit den Kanten der ganzen Szene. Texturen je Bild und Farbraum (gleiche
Bilder einmal), auf die Größe ihrer Klasse gebracht und gestuft wie `render3d::mip_chain` (was `add_texture` hochladen würde),
dann BC7 oder RGBA8 in KTX2. Nichts daran kennt die Stilprobe: jede Szene, deren glTF modeltool schreibt, geht so.
`modeltool --zellen ORDNER --gelaende [--region X0,Z0,X1,Z1]` backt die Kollision der Testlandschaft (Welle 1c, Saat 3) je Zelle;
ihr Bild sind die Clipmaps von render3d, keine Zellen. `--zeigen DIR` lädt eine gebackene Welt in render3d, misst und zeichnet
(cellshow.rs), `--bc7-messen N` misst die drei Stufen des Kodierers.

### Tests

| Gruppe | Prüft | Ergebnis |
| --- | --- | --- |
| `gametest --test cells` | Raster (`cell_of`, `origin`, `distance_sq`, `cells_within`) gegen ganzzahlige Rechnung und ein Abschreiten der Zellen, bei 128, 64, 1 und 1024 m, auch an Vielfachen und knapp darunter; `Origin::update` gegen die ausgeschriebene Regel über 20 000 Schritte je Weite, `relative`; Zell-Dateien und Pakete zufällig geschrieben und gleich zurückgelesen (auch eine Zelle über 65 536 Ecken), jede Kürzung und jedes einzelne gekippte Bit einer kleinen Datei abgelehnt, 3000 gefälschte Wörter mit richtigem Hash (Zählungen, Längen, Indizes) ohne großen Speicher abgelehnt oder als andere Zelle gelesen, 2000 zufällige Körper ohne Panik, Pfade in Namen abgelehnt; der Streamer über 1500 Bilder mit zwei Fokuspunkten gegen ein Modell seiner Regeln (rohe Kraft über alle Zellen): dieselben Ereignisse, nichts Gezeigtes jenseits des Radius, die Kollider gleich den gezeigten Zellen; in Ruhe genau die Zellen im Radius; Hysterese; mit Threads (`Background`) dieselbe Menge, eine kaputte Datei einmal `Failed`; eine Figur (der Character-Controller) 40 s rennend und springend über die Zellen von 64 m der Testlandschaft (512 m, Saat 5) mit 60 Kisten, während Zellen kommen und gehen und der Ursprung springt; Starrkörper, während ferne Zellen kommen und gehen | 382 841 Prüfungen, 0 falsch; die Figur über 9 Zellen (344 m, 27 gezeigt, 9 verworfen, 7 Ursprungswechsel) **in jedem Takt bitgleich** mit derselben Figur in einer Welt aus allen Zellen; gegen ein einziges Netz der ganzen Landschaft höchstens 2,9 · 10⁻¹³ m daneben; die Starrkörper bitgleich |
| `render3dtest --test cells` | 5 × 5 Zellen von 16 m (120 Kisten, Boden, zwei Texturen über das Paket als KTX2) um eine fliegende Kamera geladen, der Ursprung in Schritten von 16 m, gegen dieselben Kisten direkt in einer Szene; der Ursprung um 1, 3 und 48 Schritte versetzt; das Gelände der Welle 1c an drei Ursprüngen; alle Zellen verworfen | Voll und Basis: **0 Pixel anders** in allen 48 Bildern; der versetzte Ursprung 428 von 57 600 Pixeln um eine Stufe (die Fragmente werden bei anderen Beträgen interpoliert); das Gelände 0 Pixel; danach kein Mesh, keine Textur, kein Material, keine Instanz |
| `render3dtest --test compressed` | KTX2 geschrieben, gelesen, gekürzt, Bits gekippt, Felder gefälscht; 12 Texturen einer Klasse als BC7 auf einem Renderer mit komprimierten Texturen gegen dieselben Blöcke auf der CPU dekodiert; RGBA8-Stufen gegen `add_texture`; `texture_bytes`; Ablehnungen | **0 Pixel anders** zwischen BC7 auf der GPU und auf der CPU dekodiert (Voll und Basis, RTX 2070 SUPER), RGBA8-Stufen = `add_texture`, BC7 ein Viertel |
| `modeltool --test zellen` | die Stilprobe zweimal in Zellen von 16 m gebacken; ihre Zellen zurückgelesen; RGBA8 gegen BC7; die Landschaft | dieselben Bytes; jede Instanz und jedes Dreieck der Szene ohne die Figur, jede Mitte in ihrer Zelle; RGBA8 = `mip_chain`, BC7 innerhalb 6 Stufen (RMS); offene Kanten nur am Rand der Region; 2383 Prüfungen, 0 falsch |

Die Skripte: `apps/gametest/tests/check.uis` (alle Gruppen), `apps/render3dtest/tests/cells.uis`, `compressed.uis` (und unter der
Validierung in `validate.uis`), `apps/modeltool/tests/zellen.uis`.

Gelaufen unter Windows (RTX 2070 SUPER, auch unter der Validierungsschicht: 0 Fehler) und Linux (WSL Ubuntu 24.04, llvmpipe):
`gametest` 4 von 4 Skripten, die Gruppe `cells` ganz; `render3dtest --test cells,compressed` grün, auf llvmpipe weichen zwei Bilder
um eine Stufe ab (das Gelände an drei Ursprüngen 1 und 4 Pixel, BC7 auf llvmpipe gegen die Dekodierung auf der CPU 17 912 Pixel
um 1: llvmpipe rechnet das sRGB von BC7 anders gerundet; eine GPU gibt genau img_dds' Texel); `modeltool --test zellen` 2383 von
2383. **Prüfsumme** `gametest --cellsum` (der gestreamte Gang der Gruppe: Lage und Geschwindigkeit der Figur in jedem Takt, die
gezeigten und verworfenen Zellen, die Ursprungswechsel): `gametest cellsum=438b7aa7a1bfaeda values=14443`, gleich unter Windows und
Linux. Der Bäcker gibt auf beiden dieselben Bytes: die Stilprobe mit Texturen zu 128 Texeln `zellen checksum=f386c2acfc1750b5`
unter Windows und Linux (BC7 eingeschlossen). Unverändert: `gametest checksum=8edfe993e4ffcb65`, die fünf Zeilen von
`physicstest`, `modeltool checksum=ff9e060c8233c600` und `stilprobe checksum=a374e8c1599a5e30`, alle auf beiden Systemen.

### Messungen

Ryzen 5 3600 mit RTX 2070 SUPER, Entwicklungs-Build, unter der Last anderer Sitzungen (das Bauen der Stilprobe dauerte je nach
Last 63 bis 249 s); `modeltool --zellen OUT --zeigen DIR`.

**Je Zelle** (lesen, `CellData::decode`, die Kollision bauen: `Cell::build` mit den Bäumen der Netze, beides auf dem Thread des
Laders; der Speicher danach, `Cell::memory_bytes`: Meshes und Kollision; Ecken und Indizes auf der GPU):

| Welt | Datei | lesen | dekodieren | Kollision | Speicher | GPU | Dreiecke |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stilprobe, Zelle (−1, 0) (die Häuser) | 6,35 MB | 3–6 ms | 35–56 ms | 125–143 ms | 12,7 MB | 4,6 MB | 86 464 |
| Stilprobe, Mittel der 4 Zellen | 2,75 MB | 2 ms | 15–25 ms | 51–62 ms | 5,2 MB | 2,0 MB | 36 000 |
| Testlandschaft, 16 Zellen (128 m zu 1 m) | 0,63 MB | 1,4 ms | 1,8 ms | 33 ms (26–39) | 1,8 MB | – | 32 768 (Kollision) |

**Texturen**: Die 145 Texturen der Stilprobe (1024 Texel, alle Stufen) nehmen auf der GPU als BC7 268 MB (die Felder wachsen in
Verdopplungen: 64 Schichten sRGB, 128 linear), als RGBA8 1074 MB, genau das Vierfache (`texture_bytes`); als KTX2-Dateien 203
gegen 811 MB. Bauen und Kodieren im Bäcker: die Stufen 1,4 s, BC7 `normal` 27 s (in einem ruhigeren Moment; unter Last 80 s).

**Nachladen im Flug**: Die Kamera fliegt in 720 Bildern zwei Meter über der Straße von drei Zellen östlich der Ecke bis drei westlich
und zurück, laden bis 192 m, verwerfen ab 320 m, 2 Ladeaufträge und eine Zelle mit höchstens 400 000 Dreiecken je Bild, 1920 ×
1080 mit allem von `Quality` (Weg 3), jedes Bild bis die GPU fertig ist. Ohne Grenze für die Texturen gingen in einem Lauf 17
Texturen in einem Bild hoch (das schlechteste Bild 38,6 ms), in einem zweiten 33 Texturen und die Zelle von 86 000 Dreiecken in
einem: **1075 ms**, davon 958 ms im Nachladen (die Felder der Texturen wuchsen dabei, jedes Wachsen kopiert alle Schichten). Mit 4
Texturen je Bild (`TEXTURES_PER_UPDATE`, jetzt die Vorgabe von `CellScene`): Median 0,92 ms, 95 % 3,9 ms, **das schlechteste Bild
20,4 ms** (4 Texturen hoch), das Nachladen allein höchstens 13,4 ms (das Bild, in dem die Zelle der Häuser kam: 652 Meshes und
Instanzen). Ein Wechsel des Ursprungs lädt in der Stilprobe (1109 Instanzen) mit dem nächsten `prepare` in höchstens 0,14 ms hoch.

**Das Bild** (dieselben Ansichten wie die Stilprobe am Morgen, ohne die Figur: eine Figur ist eine Entität, keine Zelle; jedes
Bild mit frischer Belichtung):

| Ansicht | BC7-Zellen gegen das große Bild (RGBA8): Pixel > 8 anders, mittlere Abweichung | BC7 auf der GPU gegen BC7 auf der CPU dekodiert | RGBA8-Zellen gegen das große Bild |
| --- | ---: | ---: | ---: |
| `markt` | 3771 (0,18 %), 0,40 | 0 | 620 |
| `ecke` | 6309 (0,30 %), 0,46 | 0 | 1040 |
| `erker` | 2585 (0,12 %), 0,17 | 0 | 802 |
| `auto` | 5545 (0,27 %), 0,52 | 0 | 1750 |
| `nah_fenster` (0,8 m, 3 cm ≈ 50 Pixel) | 724 (0,03 %), 0,18 | 0 | 584 |
| `nah_balken` | 4435 (0,21 %), 0,35 | 0 | 3937 |

BC7 ändert im Mittel weniger als eine halbe Stufe; in den Ausschnitten (zweifach vergrößert) ist zwischen den beiden kein
Unterschied zu sehen. Die RGBA8-Zellen weichen vom großen Bild nur an Kanten ab (die Ecken einer Zelle sind relativ zu ihrer Ecke,
bis 4 µm anders als die Weltkoordinaten in `f32`) und an einer Stelle des Inhalts, wo zwei Flächen in einer Ebene liegen: In
`nah_balken` zeigt das große Bild neben einem Fensterpfosten des Eckhauses einen gelben Streifen Putz, die Zellen den Balken
(`nah_balken_unterschied.png`): Pfosten und Putz sind dort deckungsgleich, die Reihenfolge der Rundung entscheidet. Der Ursprung
einen Schritt weg (128, 256, 512 m) ändert in `ecke` 6321, 9898 und 10 714 Pixel um mehr als 8 (auch ohne jeden Teil des neuen
Bildes: 5873 bei 128 m): `f32` löst dort 8 bis 61 µm auf, eine Kante wandert um Tausendstel eines Pixels, ein Pixel an einer
Kante oder einer deckungsgleichen Fläche kippt, FXAA nimmt den Nachbarn mit. Bei einem Wechsel bewegt sich die Kamera ohnehin um
Zentimeter je Bild; ein Sprung ist es nicht (render3dtest: die Kisten auf einem Raster, das in beiden Rahmen genau ist, 428 von
57 600 Pixeln um eine Stufe).

**Bilder** (für den Nutzer, außerhalb des Repositorys; der Ordner steht in [GAME2.md](GAME2.md#welle-3a-zellen-und-nachladen-komprimierte-texturen)): je Ansicht `NAME_gross.png` (das große Bild, RGBA8),
`NAME_zellen.png` (die Zellen, BC7), `NAME_zellen_rgba.png` (die Zellen, RGBA8), `NAME_unterschied.png` (rot: über 8 anders);
das Nahpaar `nah_balken_ausschnitt_ohne_kompression.png` / `nah_balken_ausschnitt_bc7.png` und `nah_fenster_ausschnitt_*.png`
(zweifach vergrößert), `ecke_ursprung_unterschied.png` (der Ursprung 512 m weg).

### Was nicht gebaut ist, offen

- **Detailstufen, Impostoren, Vegetation, Verdeckung der Schatten** (Welle 4b); die Zellen tragen sie noch nicht.
- **Die CPU-Kopie der Meshes** einer gezeigten Zelle bleibt im Speicher (nach einem verlorenen Gerät lädt `CellScene` von dort neu);
  sie freizugeben spart den größten Teil des Speichers je Zelle.
- **Geteilte Meshes über Zellen** (ein Mesh des Pakets für tausend Laternen) und geteilte Kollisionsformen: Das Format kann Meshes
  je Zelle teilen, das Paket hat noch keine.
- **Das Gelände in Zellen**: Der Bäcker backt seine Kollision je Zelle; die Höhen fürs Bild kommen weiter aus einer
  `TerrainSource` über die ganze Landschaft (36 MB für 3 × 3 km), nicht aus den Zellen.
- **Texturen nach Bedarf in der Größe** (die kleinen Stufen zuerst), ASTC für Telefone (dort heute BC7 auf der CPU dekodiert,
  also RGBA8 im Speicher), Zstandard.
- **Die Felder der Texturen wachsen durch Kopieren** (eine Verdopplung kopiert alle Schichten): Ein Spiel, das weiß, wie viele
  Texturen sein Paket hat, könnte sie vorab anlegen; heute fängt die Grenze von 4 Texturen je Bild die Spitze ab.

## Kompakte Zellen (Spiel 2, Runde nach Welle 4)

Die Antwort S15 des Nutzers: Zellen dürfen 100–160 MB groß sein, die Modelle darin werden trotzdem kompakt gespeichert. Bis
Welle 4 standen Meshes als rohe `f32` in der Datei (Position, Normale, uv: 32 Byte je Ecke), Indizes als u16/u32, die Kollision
als zweite Kopie der Geometrie, deren Baum und Kanten beim Laden gebaut wurden (eine Zelle des Markts 125–580 ms auf dem Thread
des Laders); nur die Texturen waren komprimiert. Gebaut:

| Teil | Wo |
| --- | --- |
| Version 2 der Zelldatei (`CellData::encode_compact`, `decode`, `decode_with_trees`, `cell_version`, `CompactOptions`, `CellCodec`, `grid_exponent`) | [`lib/game/src/cellfile/compact.rs`](../lib/game/src/cellfile/compact.rs), [`cellfile.rs`](../lib/game/src/cellfile.rs) |
| Die Kollision aus ihrem gespeicherten Baum (`Cell::build_with_trees`; der Streamer nimmt ihn von selbst) | [`lib/game/src/cells.rs`](../lib/game/src/cells.rs) |
| Ein Netz aus dem Baum eines früheren Baus (`TriMesh::with_tree`, `tree_order`) | [`lib/physics/src/mesh.rs`](../lib/physics/src/mesh.rs) |
| Der Bäcker schreibt Version 2, hängt an eine Welt an; Messung und Vergleich zweier Welten | [`apps/modeltool/src/cellbake.rs`](../apps/modeltool/src/cellbake.rs), [`cellshow.rs`](../apps/modeltool/src/cellshow.rs) |
| Tests | [`apps/gametest/src/cells2_t.rs`](../apps/gametest/src/cells2_t.rs) (Gruppe `cells2`, `--cells2sum`), `modeltool --test zellen` |

### Das Format

Der Kopf ist der von Version 1 (128 Byte, dieselben Felder, die Version 2), dazu in den Bytes 120..128 die Länge der Abschnitte
ausgepackt (nie 0: ein Kopf, der 2 sagt und dort Nullen hat, ist einer der Version 1 mit anderer Zahl, eine unbekannte Version;
so bleibt auch der Test der Version 1 „eine andere Version wird abgelehnt“ wie er war). Der Körper: Abschnitte wie in Version 1,
jeder mit seinem Codec (1 LZ4, 2 Zstandard, die Kennungen von `lib/compress`) und seiner ausgepackten Länge vorn.

- **`QMSH`, die Meshes, verlustbehaftet.** Positionen in Schritten eines Rasters je Mesh (`position_grid`): in 16 Bit mit dem
  Schritt 2^k, k das kleinste, mit dem die größte Ausdehnung des Meshes in 65 534 Schritte passt und seine größte Koordinate in
  2^24 − 2^16; wäre dieser Schritt gröber als 2^-12 m (ein Viertelmillimeter, Meshes über 16 m), in 24 Bit mit dem Schritt
  2^-12 (oder dem, den Koordinate und Ausdehnung in 2^24 − 2 Schritten brauchen); der Ursprung ganzzahlig in Schritten. Dekodiert
  ist (q + o) · 2^k in `f32` **genau**, der Fehler je Achse **höchstens ein halber Schritt**: höchstens 0,12 mm bis 2 km von der
  Ecke der Zelle, bei kleinen Meshes weniger (ein Mesh von 2 m: 8 µm). Geprüft in `cells2` und `modeltool --test zellen`. Weil
  der Schritt eine Zweierpotenz ist, liegen gleiche Punkte zweier Meshes desselben Schritts wieder gleich (keine Risse zwischen
  ihnen). Zuerst nur 16 Bit: Der Boden einer Zelle (128 m) bekam Schritte von 2 mm, und an der Kante des Markts lag das Pflaster
  dann über der Oberkante der Bordsteine, die einen Millimeter darüber liegen (`kante_v1_v2.png`); mit 24 Bit für große Meshes
  bleibt sie oben, die Dateien wurden dafür um weniger als 1 % größer. Normalen oktaedrisch, 2 × 16 Bit (die nächste von vier Zellen;
  höchstens 0,0025 Grad gemessen) oder 2 × 8 Bit (0,63 Grad). uv je Achse in 16-Bit-Schritten wie die Positionen, wenn ein Schritt
  höchstens 2^-11 ist (ein Viertel Texel bei 1024 Texeln je Meter), sonst `f32` verlustfrei. Indizes als Zickzack-Differenz zum
  vorigen in LEB128; jeder Strom als Differenzen zur vorigen Ecke, in Byte-Ebenen.
- **`INST`, die Instanzen**, wie Version 1.
- **`QCOL`, die Kollision, verlustfrei**: Positionen als `f32`-Bits (Differenzen in Byte-Ebenen), Indizes wie oben, die Kanten,
  und der **Baum** des beim Backen gebauten Netzes: je Knoten erstes und Anzahl, die Reihenfolge der Dreiecke, die Nullen der
  Boxen, die −0 sind (die Boxen selbst nicht: sie sind die Boxen der Dreiecke in ihnen). `TriMesh::with_tree` prüft Reihenfolge,
  Baum (von Knoten 0, Kinder nach dem Vater, jeder Knoten einmal, nicht tiefer als der Stapel der Abfragen, die Blätter über jedes
  Dreieck einmal) und jede Box in linearer Zeit; dann ist es das gebaute Netz Bit für Bit.

`decode` wirft nie eine Panik: jede Zahl gegen das, was übrig ist, jede ausgepackte Länge genau, jeder Index im Bereich, der Baum
durch `with_tree` (Gruppe `cells2`: jede Kürzung, jedes gekippte Bit, Wörter in ausgepackten Abschnitten gefälscht und wieder
gepackt hinter richtigem Hash, gefälschte Bäume, die Versionen).

### Entscheidungen

- **Die Kollision verlustfrei und für sich**, nicht aus der gröbsten passenden Stufe des Bildes: Die Stufen weichen 1 bis 40 cm ab
  (Türen würden enger, Stufen verschwänden, Wände wanderten), und auch die volle Stufe ist quantisiert (bis 1 mm) und in einem
  anderen Rahmen (geteilte Meshes mit Platzierung, die Kollision geschweißt im Rahmen der Zelle). Verlustfrei sieht die Physik
  dieselben Bits wie mit Version 1: der gestreamte Lauf der Gruppe `cells` gibt über Version 2 dieselbe `cellsum`
  (`438b7aa7a1bfaeda`), und die Prüfsummen eines Spiels auf diesen Zellen ändern sich nicht.
- **Der Baum gespeichert statt gebaut**: ein Bau nach SAH kostet auf dem Thread des Laders das Zehnfache des Prüfens; die Boxen
  werden aus den Dreiecken neu gerechnet (sie kosten nichts in der Datei), nur das Vorzeichen einer Null, das der Bau von der
  Reihenfolge seiner Partitionen hat, steht in der Datei.
- **Zstandard Stufe 3** als Vorgabe (`CompactOptions::default`), LZ4 wählbar (`--lz4`): siehe Messung.
- **render3d bekommt weiter `f32`-Ecken** (dekodiert auf dem Thread des Laders). Ein quantisiertes Format auf der GPU (Positionen
  3 × 16 Bit und ein Füllwort mit Maßstab und Verschiebung je Mesh in der Instanz, die Normale 2 × 16 Bit oktaedrisch, uv
  2 × 16 Bit) hätte 16 statt 32 Byte je Ecke: auf dem Markt 8,0 statt 14,5 MB Ecken und Indizes je Zelle, in der dichten Zelle
  70 statt 128 MB; dafür brauchten die Shader von render3d eine zweite Eingabe der Ecken (ein späterer Schritt).
- **Mehrere Läufe in einer Welt**: `--anhaengen` liest das Paket der Welt, findet Texturen gleichen Farbraums mit denselben Bytes
  und Materialien, die nach der Abbildung der Texturen gleich sind, wieder; neue Texturen bekommen einen eigenen Namen, wenn der
  Name besetzt ist; eine Zelle derselben Kennung wird ersetzt. `--nur-zellen` schreibt nur den Block eines Laufs (die Stadt baut
  den Boden der Nachbarn 8 m weit mit, den deren eigene Läufe ganz bauen).

### Messungen

Ryzen 5 3600 mit RTX 2070 SUPER, Release, unter der Last der anderen Sitzungen (die Zeiten streuen stark: der ruhigste von
drei Läufen; im lautesten lud der Markt in Version 2 im Mittel 148 ms, die Zelle −4,−1 1 427 ms, in Version 1 396 und 3 355 ms);
`modeltool --zellen WELT --zeigen DIR [--gegen ANDERE]`. Gebacken wie das Spiel (`welt.py`: Texturen 1024, BC7 `normal`): die
vier Zellen des Markts (`markt.jfs`) und die dichteste Zelle der Stadt, −4,−1 (`stadt.jfs`, die Gassen westlich des Markts).
„Laden“ ist, was der Streamer auf dem Thread des Laders tut (dekodieren und die Kollision: in Version 1 gebaut, in Version 2
aus dem Baum geprüft), „Speicher“ `Cell::memory_bytes`, „GPU“ Ecken und Indizes (render3d: 32 Byte je Ecke), „GPU q“ dasselbe
in einem quantisierten Format von 16 Byte je Ecke (nicht gebaut).

| Welt | Datei | dekodieren | Kollision | Laden | Speicher | GPU | GPU q |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Markt, 4 Zellen, Version 1 | 76,9 MB | 16 ms | 314 ms | 334 ms | 29,1 MB | 14,5 MB | 8,0 MB |
| Markt, Version 2, Zstandard 3 | **9,87 MB** | 63 ms | 26 ms | **89 ms** | 28,8 MB | 14,5 MB | 8,0 MB |
| Markt, Version 2, LZ4 | 16,5 MB | 48 ms | 26 ms | 73 ms | 28,8 MB | 14,5 MB | 8,0 MB |
| Zelle −4,−1, Version 1 | 168,1 MB | 181 ms | 3 205 ms | 3 320 ms | 251 MB | 128,5 MB | 70,2 MB |
| Zelle −4,−1, Version 2, Zstandard 3 | **18,3 MB** | 567 ms | 286 ms | **854 ms** | 249 MB | 128,5 MB | 70,2 MB |
| Zelle −4,−1, Version 2, LZ4 | 31,8 MB | 836 ms | – | 759 ms | 249 MB | 128,5 MB | 70,2 MB |

(Je Zelle und Zeile Mittel über die Zellen der Welt; die Werte der Märkte sind Mittel je Zelle, die Dateien zusammen.) Die
Dateien werden 7,8- bis 9,2-mal kleiner, das Laden 3,8- bis 3,9-mal schneller: Der Baum der Kollision kostet zu prüfen ein
Zehntel seines Baus. Das Dekodieren selbst ist langsamer als in Version 1 (Auspacken, die Schritte, die oktaedrischen Normalen:
eine Wurzel je Ecke); LZ4 packt kaum schneller aus als Zstandard bei 1,7-mal größeren Dateien, darum Zstandard als Vorgabe.
Speicher und GPU bleiben, wie sie waren (dieselben `f32`-Ecken). Mit den vier Texturen je Bild des Streamers bleibt die Spitze
beim Nachladen, wenn eine dichte Zelle in einem Bild auf die GPU geht (Flug über die Welt aus drei Läufen: das schlechteste Bild
123 ms, davon 107 ms die Meshes der Zelle −4,−1; ihre Meshes auf mehrere Bilder zu verteilen ist weiter offen).

**Das Bild** (dieselben Ansichten aus Version 1 und Version 2, Morgen, 1920 × 1080, je mit frischer Belichtung; Pixel, die
überhaupt, um mehr als 8 und um mehr als 24 Stufen anders sind, die mittlere Abweichung):

| Ansicht | anders | > 8 | > 24 | Mittel |
| --- | ---: | ---: | ---: | ---: |
| `markt_hoch` | 6,4 % | 5 001 (0,24 %) | 2 789 | 0,09 |
| `markt_mittel` | 7,5 % | 9 007 (0,43 %) | 5 331 | 0,15 |
| `markt_auge` | 14,5 % | 16 772 (0,81 %) | 11 209 | 0,27 |
| `markt_nord` | 14,5 % | 2 985 (0,14 %) | 1 507 | 0,14 |
| `brunnen` | 20,3 % | 7 144 (0,34 %) | 771 | 0,20 |
| `haltestelle` | 19,2 % | 5 651 (0,27 %) | 1 477 | 0,19 |
| `apotheke` (Schaufenster aus 5 m) | 8,4 % | 9 265 (0,45 %) | 2 437 | 0,12 |
| `werkstatt` (die Tür aus 4 m) | 5,8 % | 7 736 (0,37 %) | 3 889 | 0,10 |
| Zelle −4,−1 `oben` | 0,8 % | 659 | 205 | 0,01 |
| Zelle −4,−1 `schraeg` | 2,3 % | 5 083 | 2 327 | 0,06 |
| Zelle −4,−1 `gasse` | 7,9 % | 2 776 | 996 | 0,05 |

Die vielen um eine oder zwei Stufen anderen Pixel sind Texturen, die um Bruchteile eines Texels wandern (uv auf 2^-12), und
Schattierung; um mehr als 8 anders sind Kanten dünner Dinge (der Fahrdraht, Sprossen), die um Bruchteile eines Pixels wandern,
Glas (die Spiegelung im Schaufenster der Apotheke wechselt aus der Ferne; aus 5 m sind beide Bilder gleich,
`apotheke_seite.png`) und Flächen, die fast in einer Ebene liegen: Am Rand des Markts liegen Pflaster und Oberkante der
Bordsteine fast gleich hoch; Version 1 zeigt die Oberkante zur Hälfte, Version 2 ganz (`kante_v1_v2.png`: Version 1, Version 2
mit nur 16 Bit, in der das Pflaster sie ganz deckte, Version 2). Ein Riss oder ein Loch ist in keinem der Bilder zu sehen.

**Normalen in 8 Bit** (`--normalen 8`, gegen 16 Bit, dieselben sechs Ansichten des Markts): 15 bis 56 % der Pixel um eine oder
zwei Stufen anders (Bänder auf glatten Flächen), um mehr als 8 nur 590 bis 1 799 (0,03 bis 0,09 %), höchstens 87, im Mittel
0,08 bis 0,34; die Dateien 4 % kleiner (9,46 statt 9,87 MB). Darum 16 Bit als Vorgabe.

**Eine Welt aus drei Läufen**: die vier Zellen von `markt.jfs` und die Zellen −4,−1 und −4,0 aus zwei Läufen von `stadt.jfs`
mit `--anhaengen --nur-zellen`: der erste Lauf fand 66 seiner 74 Materialien und 178 seiner 202 Texturen in der Welt wieder,
der zweite 76 von 77 und 205 von 208; die Welt hat 6 Zellen, 89 Materialien und 238 Texturen in einem `world.pack` (41,8 MB
Zellen). Ein Flug vom Markt nach Westen (`--flug -230,45,20:-480,45,-60`) streamt alle sechs (`flug_0.png` bis `flug_5.png`).

### Version 3: Detailstufen, Gruppen, genaue Werte (Engine-Welle L2)

Version 3 der Zelldatei ([`lib/game/src/cellfile/levels.rs`](../lib/game/src/cellfile/levels.rs), `LeveledCell`, `MeshLevel`,
`ModelGroup`, `LevelOptions`; [docs/ENGINE_LEISTUNG.md](ENGINE_LEISTUNG.md) „Umsetzung L2: Netze“) ist die Zelle der Version 2
mit drei Dingen dazu: den **Detailstufen eines Meshes als Dreiecke über seinen eigenen Ecken** (eine gröbere Stufe hat keine
Ecken für sich, nur Indizes), den **Gruppen eines Modells** (ein Name, je Teil ein Mesh und ein Material dessen, der die Datei
liest) und Meshes **wahlweise genau** (`f32`-Bits in Byte-Ebenen wie die Kollision; die Vorgabe) oder quantisiert wie
Version 2. Der Kopf ist der der Version 2 mit der Version 3; `CellData::decode` liest auch sie (die vollen Stufen).

- **`QMS3`**: je Mesh Ecken, Indizes der vollen Stufe, Art der Werte, Raster wie Version 2 und die gröberen Stufen (der Anteil
  der Bildhöhe, unter dem sie gilt, die Ecken, die sie erreicht, ihre Indizes), ohne die Ströme selbst.
- **`QLV0`, `QLV1`, ...: die Bänder**, eines je Rang einer Stufe, von der gröbsten an (die volle zuletzt). Die Ecken eines
  Meshes stehen so: die der gröbsten Stufe zuerst, dann die, die die nächste dazunimmt, dann der Rest der vollen Stufe. Jede
  Stufe liest also einen Anfang der Ecken, und Band 0 allein zeichnet jedes Mesh in seiner gröbsten Stufe: Ein späterer Leser
  (L3, Laden nach Wichtigkeit) muss nicht mehr auspacken. Die Reihenfolge der Dreiecke bleibt, nur die der Ecken ändert sich;
  das Bild ist dasselbe.
- **`GRUP`** die Gruppen, **`INST`** und **`QCOL`** wie Version 2, **`QCLU`** vorgemerkt für Cluster von etwa 64 Dreiecken
  (Z6, eine spätere Welle; dieser Leser überspringt ihn).

Geprüft in gametest `cellv3` (Rundreise genau Bit für Bit, quantisiert gleich den Werten der Version 2, jede Stufe ein Anfang
der Ecken; jede Kürzung, jedes gekippte Bit, gefälschte Abschnitte, fehlende und überzählige Bänder, die Versionen).

### Was nicht gebaut ist, offen

- **Ein quantisiertes Format auf der GPU** (oben): halbiert den Speicher der Ecken, braucht eine zweite Eingabe in den Shadern.
- **Das Dekodieren** ist langsamer als das der Version 1 (die Normalen über `f64` und eine Wurzel, Zwischenvektoren je Strom);
  in `f32` und in einem Durchgang schneller. Es läuft auf dem Thread des Laders, das Bild merkt es nicht.
- **Die Meshes einer dichten Zelle** gehen in einem Bild auf die GPU (107 ms für die Zelle −4,−1): verteilen.
- **Die ganze Stadt in einer Welt**: 66 Läufe von `stadt.jfs` mit `--anhaengen`; das Spiel backt heute nur den Markt.

## Die ganze Stadt als eine Welt (Spiel 2, vor Welle 5)

Die Antwort S22 des Nutzers: die ganze Stadt als eine Welt, als Option von `welt.py`, und das Hochladen einer dichten Zelle auf
mehrere Bilder verteilt (nach Welle 4 gingen die 160 MB Ecken und Indizes der Zelle −4,−1 in einem Bild hoch: 107 bis 110 ms).
Gebaut:

| Teil | Wo |
| --- | --- |
| Meshes je Bild nach einem Budget in Bytes (`CellScene::set_mesh_bytes_per_update`, `mesh_bytes`, `meshes_up`; `CellSceneStats::meshes_up`, `mesh_bytes_up`, `uploading`) | [`lib/game_render3d/src/cells.rs`](../lib/game_render3d/src/cells.rs) |
| Freigeben auf einem Arbeitsthread (`Assets::set_drop_off_thread`, `Streamer::set_drop_off_thread`, `CellScene::set_drop_off_thread`) | [`lib/game/src/assets.rs`](../lib/game/src/assets.rs), [`cells.rs`](../lib/game/src/cells.rs), [`lib/game_render3d/src/cells.rs`](../lib/game_render3d/src/cells.rs) |
| Platz in den Pools der Meshes vorab (`Renderer::reserve_meshes`, `CellScene::reserve_meshes`) | [`lib/render3d/lib.rs`](../lib/render3d/lib.rs), [`store.rs`](../lib/render3d/store.rs), [`lib/game_render3d/src/cells.rs`](../lib/game_render3d/src/cells.rs) |
| Eine Zelle je Lauf (`--eine-zelle`), die Umgebung für die Kanten (`--umgebung`), Texturen nach ihrer Quelle (`quellen.txt`) | [`apps/modeltool/src/cellbake.rs`](../apps/modeltool/src/cellbake.rs) |
| Die Zelle der Stadt und ihre Umgebung als Skripte; `welt.py --stadt` | [`apps/game2/content/welt`](../apps/game2/content/welt), [`apps/game2/tools/welt.py`](../apps/game2/tools/welt.py) |
| Messung: der Flug mit Budget, Freigeben, Reserve, Radien des Spiels (`--meshes-je-bild`, `--nebenher-freigeben`, `--meshes-reservieren`, `--laden`, `--bilder`); `game2 --bench --bench-teil stadt` | [`apps/modeltool/src/cellshow.rs`](../apps/modeltool/src/cellshow.rs), [`apps/game2/src/messung.rs`](../apps/game2/src/messung.rs) |
| Tests | [`apps/render3dtest/cellmeshtest.rs`](../apps/render3dtest/cellmeshtest.rs) (`cellmeshes`), [`apps/gametest/src/asset_t.rs`](../apps/gametest/src/asset_t.rs) (`assets`: `drop_off_thread`), `modeltool --test zellen` |

### Entscheidungen

- **Ein Budget in Bytes je Bild**, wie bei den Texturen (`set_bytes_per_update`), nicht in Meshes oder Dreiecken: Was ein Bild
  kostet, ist das Kopieren der Ecken (32 Byte) und Indizes in die Pools von render3d. Ein Mesh geht immer, wenn in diesem Bild
  noch keins ging (ein großes wartet nicht für immer). Ohne Budget (0, die Vorgabe) bleibt alles wie vorher.
- **Eine Zelle kommt ganz ins Bild**: Ihre Meshes gehen über mehrere Bilder hoch, ihre Materialien, Stufen und Instanzen erst mit
  dem letzten. Halbe Häuser am Horizont gibt es so nicht; die Zelle kommt ein paar Bilder später (bei 8 MB je Bild eine dichte
  Zelle in 20 Bildern, ein Drittel einer Sekunde, 260 m entfernt). Zellen, die schon halb oben sind, zuerst; danach in der
  Reihenfolge ihrer Kennung. Eine Zelle, die halb oben verworfen wird, nimmt ihre Meshes mit.
- **Eine Zelle je Lauf, was sie besitzt** (`--eine-zelle`): Die Stadt baut ein Haus in der Zelle der Mitte seiner Front, seinen
  Hof bis 25 m dahinter, einen Baum, ein Möbel, eine Brücke nach ihrem Punkt; jedes Ding baut genau ein Lauf. Nach den Mitten der
  Teile geschnitten (`--nur-zellen`, die Runde nach Welle 4) fehlten die Stücke, die in die nächste Zelle reichen. Darum kommt
  alles eines Laufs in seine Zelle; ihr Inhalt reicht dann über ihr Quadrat hinaus (der Streamer misst weiter bis zum Quadrat,
  das Paket nennt die wirklichen Grenzen).
- **Die Umgebung nur für die Kanten**: Der Boden der Nachbarn (ihre Läufe bauen ihn ganz) gehört nicht in die Zelle, aber in die
  Rechnung der aktiven Kanten. Gemessen ändert er wenig: Der Boden der Stadt sind Platten, deren Seitenflächen sich an der Grenze
  treffen; dort sind rund 80 % der Kanten aktiv, mit Umgebung wie im alten Weg (Nachbarboden im selben Lauf).
- **Texturen nach ihrer Quelle**: BC7 kostet je Lauf 40 s für 286 Texturen, die meisten hat die Welt schon. Der Schlüssel ist
  ein Hash der Stufen, wie sie hochgingen, mit dem Farbraum, dem Filter und der Stufe des Kodierers; der Kodierer ist
  deterministisch, also ist eine Textur mit demselben Schlüssel dieselbe Datei. `quellen.txt` ist kein Teil der Welt (das Spiel
  liest es nicht, die Prüfsumme der Zellen zählt es nicht).
- **Freigeben auf einem Arbeitsthread** (wählbar): Eine dichte Zelle hält rund 300 MB in Tausenden Vektoren; sie freizugeben
  kostete das Bild, das sie verwirft, 35 ms. `Assets::set_drop_off_thread` übergibt den Wert eines entladenen Eintrags einem Job
  von `plat::task` (dessen Abschluss niemand abwartet; auch ein abgebrochener Job gibt ihn auf seinem Thread frei). Mit `Frames`
  (Skripte, Tests) bleibt alles, wie es war.
- **Platz in den Pools vorab** (`reserve_meshes`): Die Pools der Ecken und Indizes wachsen durch Verdoppeln und Kopieren; bei 1 bis
  2 GB Meshes kostete eine Verdopplung im Flug ein Bild von 0,7 s. `CellScene::reserve_meshes(r, n)` macht Platz für die `n` größten
  Zellen des Pakets (ihre Ecken; ihre Indizes im 16-Bit-Pool, wo alle Meshes bis 65 536 Ecken hingehören); `game2` nimmt 28 (so
  viele Zellen hielt der Streamer der ganzen Stadt höchstens): 2,4 GB. Lehnt das Gerät das ab, wachsen die Pools wie vorher.

### Messungen

Ryzen 5 3600, RTX 2070 SUPER, Release, unter der Last zweier anderer Agenten (die Bildzeiten des Zeichnens streuen darum stark,
zwischen zwei Läufen um das Doppelte; verlässlich sind die Zeiten des Nachladens selbst, die die CPU misst).

**Das Backen** (`welt.py --stadt --release`): 72 Läufe von modeltool in 3 595 s (60 min), die 21 dichten Zellen (über eine Million
Dreiecke) je rund 120 s (höchstens 177 s); 45,5 Millionen Dreiecke in 225 824 Instanzen, 133 Materialien, 361 Texturen; Zellen
517,5 MB, Texturen 504,9 MB (BC7, 1024 Texel), zusammen 1,02 GB. Die Quelle der Texturen spart je Lauf das Kodieren von meist
200 bis 300 Texturen (BC7 einer dichten Zelle sonst 40 s); neu sind über alle Läufe 343.

**Je Zelle** (`--zeigen`, die Tabelle der Zellen; Mittel der 21 dichten): Datei 20,1 MB, dekodieren 454 ms, die Kollision aus ihrem
Baum 159 ms, Laden 613 ms, Speicher 211 MB, Ecken und Indizes auf der GPU 101 MB; am größten −4,−1 und −2,0 (2,6 Millionen
Dreiecke): Laden 920 bis 934 ms, Speicher 317 MB, GPU 160 MB. Die ganze Stadt auf einmal hielte 5,2 GB Speicher und 2,4 GB GPU;
der Streamer hält mit 260 / 380 m bis zu 31 Zellen: 4,3 GB Speicher, 2,1 GB Meshes und 355 Texturen (505 MB) auf der GPU.

**Der Flug** über die Stadt (`--flug -760,45,-20:480,45,-120 --laden 260,380 --bilder 5000`, 45 m hoch, 30 m/s, Texturen mit 1,5 MB je
Bild und vorab reserviert; ms):

| Lauf | Nachladen je Bild: 95 % | 99 % | höchstens | schlechtestes Bild | Bilder über 33 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| ohne Budget (wie vorher), 5 Läufe | 0,26 bis 0,33 | 29 bis 40 | 225 bis 771 | 237 bis 894 | 90 bis 144 |
| 8 MB je Bild, Freigeben im Update | | | 76,5 | 105 (Verwerfen: 53 ms im Streamer) | 196 |
| 8 MB, Freigeben nebenher, 2 Läufe | 3,8 | 8,5 | 15 bis 36 | 84 bis 108 | 349 bis 399 |
| 4 MB, Freigeben nebenher, 3 Läufe | 2,4 bis 4,7 | 5,4 bis 16 | 11 bis 686 | 85 bis 1 225 | 51 bis 2 627 |
| 2 MB, Freigeben nebenher, 2 Läufe | 1,7 bis 2,2 | 3,0 bis 5,2 | 12 bis 22 | 86 bis 157 | 328 bis 993 |
| **wie das Spiel**: 4 MB, nebenher, Pools für 28 Zellen, 2 Läufe | **2,3 bis 2,6** | **4,9 bis 6,9** | **9,9 bis 12,3** | 62 bis 68 | 55 bis 120 |

Ohne Budget gingen bis zu vier dichte Zellen (318 bis 388 MB) in einem Bild hoch; ein MB kostet 0,54 bis 0,76 ms. Mit Budget und
Freigeben nebenher sind Bilder mit verworfenen Zellen im Nachladen unter 2 ms (vorher 35 bis 53 ms im Streamer, das Freigeben der
Zelle, und 4 bis 9 ms in der Kollision). Die Spitzen von 686 ms (4 MB, ohne Reserve) waren Verdopplungen eines Pools; mit Reserve
blieben die Läufe darunter. Die schlechtesten Bilder des Spiels (62 bis 68 ms) sind Zeichnen unter fremder Last, ihr Nachladen
unter 2 ms. Ein Lauf mit 8 MB und Freigeben nebenher zeigte nur 32 statt 91 Zellen (die dichten kamen nicht; in sieben anderen
Läufen mit Freigeben nebenher kamen alle): Ursache nicht gefunden.

**Im Spiel** (`game2 --bench --bench-teil stadt --welt build/game2-stadt`, die Strecke der Straßenbahn vom Bahnhof über den Markt,
1920 × 1080, ms Median / 95. / 99. Perzentil / höchstens): gehen (135 m, 1,5 m/s) 15,9 / 18,0 / 20,1 / 49,9, die GPU 9,5 / 10,5;
fahren (1 117 m, 12 m/s) 14,5 / 18,4 / 38,7 / 83,2, GPU 8,6 / 10,8; fliegen (60 m hoch, 30 m/s) 13,8 / 36,6 / 55,7 / 145, GPU 7,1 /
8,8. In keinem Bild fehlte eine Zelle bis 40 m um den Fokus (das Fenster hält dann den Takt an): Das Dekodieren der Version 2
hält auch bei 30 m/s mit, ein schnelleres (`f32`, ohne Zwischenvektoren) ist darum nicht gebaut. Die langsamen Bilder sind das
Vorbereiten der Szene auf der CPU (Median 5,6 bis 5,9 ms, 99 % bis 46 ms, höchstens 128 ms): Rund 30 Zellen mit je 10 000 bis 20 000
Instanzen sind 300 000 bis 400 000 Instanzen, deren Listen render3d neu ordnet, wenn Zellen kommen und gehen. Das Marktviertel
allein lädt wie vorher (alles da nach 1,1 s, 315 Bilder).

### Was nicht gebaut ist, offen

- **Teile eines Materials zusammenfassen** in den Zellen der Stadt (wie `--szene` mit `gruppen.rs`: Quadrate von 16 m) und
  **Detailstufen** (`--zellen --stufen`): Die Instanzen (heute bis 20 000 je Zelle) bestimmen jetzt die Bildzeit auf der CPU, die
  Dreiecke (45 Millionen) die der GPU (7 bis 11 ms statt 4 bis 5 im Viertel). Dabei bleiben bewegliche Teile (die Flügel der Tür
  der Werkstatt, die das Spiel an ihren Instanzen findet) für sich.
- **Die CPU-Kopie der Meshes** einer gezeigten Zelle freigeben: von 4,3 GB Speicher rund die Hälfte.
- Ein quantisiertes Format auf der GPU (16 statt 32 Byte je Ecke) halbierte die 2,1 GB.
- Das Herausnehmen der Kollision einer verworfenen Zelle (`CellColliders`) gibt ihr Netz frei, wenn der Streamer es nicht mehr
  hält; mit Freigeben nebenher fiel es unter 0,1 ms.
- Der Boden der Stadt sind Platten mit Seitenflächen an den Zellgrenzen: Dort sind rund 80 % der Kanten der Kollision aktiv (auch
  im alten Weg); eine Fläche ohne Seiten an der Grenze machte sie flach.

## Die ganze Stadt flüssig (Spiel 2, vor Welle 5, S31)

Die Antwort S31 des Nutzers: eine eigene Runde vor Welle 5 macht die ganze Stadt flüssig und zur Welt des Spiels. Gebaut:

| Teil | Wo |
| --- | --- |
| Eine Zelle, die nicht lesbar war, wird wieder gelesen (`Streamer::set_retry_failed`) | [`lib/game/src/cells.rs`](../lib/game/src/cells.rs) |
| Die CPU-Kopie der Meshes einer gezeigten Zelle frei, auf dem Arbeitsthread des Streamers (`Streamer::release_meshes`, `Cell::release_meshes`, `take_meshes`, `meshes_released`, `Streamer::cell_mut`, `Assets::get_mut`) | [`lib/game/src/cells.rs`](../lib/game/src/cells.rs), [`assets.rs`](../lib/game/src/assets.rs) |
| Die Kopien der CPU gehen, sobald sie auf der GPU sind (`CellScene::set_free_uploaded`, `release_meshes`; eine Zelle ohne Meshes liest ihre Datei neu, wenn sie wieder gezeigt wird) | [`lib/game_render3d/src/cells.rs`](../lib/game_render3d/src/cells.rs) |
| Die Wahl der Detailstufen mit einem Faktor (`Scene::set_lod_bias`) | [`lib/render3d/scene.rs`](../lib/render3d/scene.rs) |
| Teile eines Materials je Quadrat zusammengefasst (`--zusammen`, `--einzeln`), Schwellen der Stufen für den nächsten Punkt, die Seitenflächen des Bodens an den Grenzen aus der Kollision (`--grenzen-offen`) | [`apps/modeltool/src/cellbake.rs`](../apps/modeltool/src/cellbake.rs) |
| Fehlgeschlagene Zellen und lange Ladezeiten im Flug (`--zeigen`, `--wiederholen`, `--freigeben`) | [`apps/modeltool/src/cellshow.rs`](../apps/modeltool/src/cellshow.rs) |
| Tests | `gametest --test cells3`, `render3dtest --test cellfree,lodbias`, `modeltool --test zellen` (`zusammen`), `game2 --test grenzen` |

### Entscheidungen

- **Zusammenfassen beim Backen, nicht zur Laufzeit**: Was in einer Zelle steht und sich nie bewegt, wird je Material und je
  Quadrat von 16 m zu einem Mesh (bis 65 536 Ecken, dann ein zweites: der 16-Bit-Pool), die Ecken in den Rahmen der Zelle
  gerechnet. Zusammengefasst werden nur Teile mit einem Mesh für sich (die schon in den Rahmen der Zelle gerechnet sind); ein
  Mesh, das mehrere Instanzen teilen, behält seine Instanzen. Was das Spiel an seinen Instanzen findet, bleibt für sich: die
  Flügel der Tür der Werkstatt (`--einzeln` mit ihrem Kasten aus `orte.jfs`, `welt.py` rechnet ihn aus). Das Format der Zelle
  bleibt Version 2.
- **16 m statt 32 m**: In vier dichten Zellen (−4,−1 bis −3,0, mit Stufen) 6 651 Instanzen bei 16 m, 3 659 bei 32 m (vorher
  68 000 Teile). Die CPU wird mit 32 m kaum schneller (Szene vorbereiten 1,0 statt 1,3 ms), die GPU aber langsamer (zwei Läufe:
  10,3 bis 11,3 statt 9,2 bis 10,8 ms): Ein größeres Quadrat ist eine größere Kugel, die seltener verdeckt ist, seltener außerhalb
  des Bilds liegt und später in eine gröbere Stufe kommt.
- **Die Schwellen für den nächsten Punkt** (`near_threshold`): gruppen.rs legt die Schwelle einer Stufe für einen Fehler von
  einem Pixel bei der Mitte des Meshes fest. Ein Quadrat von 16 m reicht aber bis 11 m näher an die Kamera; dort wären es mehrere
  Pixel. Die Schwelle wird darum auf den nächsten Punkt der Kugel gerechnet (`fy · b / (b + fy)`, fy der Linse des Spiels, 55°):
  ein Pixel Fehler auch dort. Kommt eine Stufe dabei zu nahe an die vorige, entfällt sie.
- **Freigeben nach dem Hochladen** (wählbar, das Spiel schaltet es ein): die Dateien der Texturen sofort, die Meshes einer Zelle,
  sobald sie in der Szene ist und das Spiel die Flügel der Tür darin gefunden hat. Die Kollision bleibt (sie braucht der Streamer).
  Eine Szene auf einem neuen Gerät liest die Datei einer solchen Zelle neu. Das Freigeben selbst geht auf den Arbeitsthread des
  Streamers: Eine dichte Zelle mit Stufen hat rund 200 MB Meshes; sie im Bild freizugeben kostete 90 bis 116 ms.
- **Wieder lesen statt aufgeben**: Eine Zelle, deren Datei nicht lesbar war, blieb bis zum Verwerfen `Failed`. Mit
  `set_retry_failed(n)` wird sie `n` Updates später neu angefordert, solange sie in Reichweite ist (das Spiel: 60, eine Sekunde).
- **Die Seiten des Bodens aus der Kollision, nicht aus dem Bild**: Die Platten des Bodens bleiben geschlossene Körper (die
  Passung verlangt das), ihre Ränder an den Zellgrenzen liegen jetzt auf denselben Punkten wie beim Nachbarn (`boden.jfs`:
  `einrasten` an `grenzpunkte`). `--grenzen-offen` lässt Dreiecke, die ganz in einer senkrechten Ebene des Rasters liegen, aus
  der Kollision und aus der Rechnung der aktiven Kanten (auch die der Umgebung). Eine offene Fläche im Modell (geom `open`)
  wurde verworfen: die Passung meldete jede Platte als nicht geschlossen.
- **Ein Faktor für die Stufen** (`set_lod_bias`) statt neuer Schwellen in der Datei: Eine Welt, für einen Pixel gebacken, lässt sich
  so gröber (0,5: zwei Pixel) oder feiner zeichnen, ohne neu zu backen. Gemessen bringt 0,5 in der Stadt nichts (die GPU 8,0 statt
  7,9 ms beim Gehen); das Spiel nimmt 1.

### Messungen

Ryzen 5 3600, RTX 2070 SUPER, Release, `game2 --bench --bench-teil stadt --welt build/game2-stadt` (die Strecke der
Straßenbahn, 1920 × 1080 offscreen: CPU und GPU addieren sich, im Fenster überlappen sie), die Kamera jetzt mit einem `up`
senkrecht zur Blickrichtung (vorher sah der Flug fast waagrecht). Vorher: die Welt von S22 (`build/game2-stadt-vorher`, ohne
Zusammenfassen und Stufen) mit dem Spiel dieses Stands und `--behalten`. Je ein Lauf auf der ruhigen Maschine (ein erster Lauf
vorher unter der Last anderer Agenten maß 23,9 / 23,0 / 22,8 ms im Median, die GPU 13,9 ms: Vergleiche nur bei gleicher Last), ms
Median / 99 % / höchstens (die GPU und das Vorbereiten im Median):

| Welt, Einstellung | gehen | fahren | fliegen | GPU gehen / fahren / fliegen | Szene vorbereiten (Median) | Bilder mit Zellen in die Szene, höchstens |
| --- | --- | --- | --- | --- | --- | --- |
| vorher (S22, ohne Zusammenfassen und Stufen) | 15,6 / 18,8 / 48,6 | 14,1 / 38,6 / 143,7 | 14,4 / 44,7 / 60,4 | 8,9 / 8,0 / 8,4 | 6,0 / 5,8 / 5,8 | 49 / 56 / 54 (verworfene: 59 und 60) |
| neu, Meshes im Bild freigegeben | 11,5 / 21,8 / 110,0 | 10,1 / 23,8 / 116,4 | 10,7 / 28,6 / 106,7 | 8,1 / 6,5 / 7,1 | 3,0 / 3,2 / 2,8 | 104 / 116 / 107 (das Freigeben: 90 bis 107 ms) |
| neu, Kopien behalten (`--behalten`) | 11,5 / 16,9 / 33,8 | 10,0 / 24,2 / 37,5 | 10,3 / 29,3 / 38,5 | 8,1 / 6,5 / 7,0 | 3,0 / 3,2 / 3,1 | 33 / 33 / 35 |
| **neu, wie das Spiel** (freigegeben auf dem Arbeitsthread, Stufen, Band 0,15) | **11,2 / 17,9 / 34,3** | **9,6 / 22,0 / 37,7** | **9,8 / 28,2 / 68,3** | 7,9 / 6,3 / 6,9 | 3,0 / 3,1 / 2,7 | 34 / 38 / 37 |
| neu, Faktor der Stufen 0,5 | 11,5 / 14,7 / 36,0 | 9,9 / 24,1 / 41,5 | 9,8 / 27,7 / 37,7 | 8,0 / 6,3 / 6,6 | 3,0 / 3,4 / 3,1 | 36 / 42 / 38 |
| neu, Stufen ohne Überblenden (`--stufen-band 0`) | 9,2 / 11,6 / 21,7 | 7,8 / 13,4 / 23,7 | 8,4 / 17,0 / 22,8 | 7,1 / 5,6 / 6,0 | 1,7 / 1,8 / 2,1 | 22 / 24 / 23 |
| neu, ohne Stufen (`--ohne-stufen`) | 8,1 / 12,1 / 68,8 | 6,9 / 12,1 / 36,8 | 7,5 / 12,9 / 16,2 | 6,8 / 5,6 / 5,9 | 0,8 / 0,8 / 1,0 | 15 / 17 / 16 |

Die einzelnen Spitzen über 60 ms ohne Zellen (fliegen wie das Spiel 68 ms, gehen ohne Stufen 69 ms) waren Warten auf das System
(„Aufzeichnen und Warten" 22 bis 68 ms bei einer GPU von unter 10 ms), in den anderen Läufen an derselben Stelle nicht. Die
Instanzen in der Szene beim Gehen im Median 19 962 statt 203 142 (höchstens 24 088 statt 228 826), sichtbar nach der Verdeckung
3 034 statt 8 234; die Dreiecke im Blick (geschätzt aus den Kugeln der Meshes, mit Stufen) 9,1 statt 11,8 Millionen.

**Speicher**: Der Speicher der Zellen (`Cell::memory_bytes`, höchstens beim Gehen / Fahren / Fliegen) 2 455 / 2 496 / 2 985 MB statt
4 525 MB; mit den Stufen, aber ohne Freigeben wären es 6 561 MB (die Stufen liegen in den Meshes jeder Zelle). Was bleibt, ist
vor allem die Kollision (die Bäume der Dreiecke). Der Prozess im Arbeitsspeicher 4 079 / 4 408 / 5 092 MB statt 6 830 / 6 965 /
6 941 MB; „privat" zählt unter Windows auch, was der Treiber für die GPU belegt (10,1 bis 11,4 GB vorher wie nachher). Auf der GPU
die Texturen 1 009 MB wie vorher, die Meshes 4 100 MB statt 2 226 MB (Platz in den Pools 4 479 statt 2 474 MB, `reserve_meshes`
für die 28 größten Zellen): die Stufen (1,73 Mal die Dreiecke; ohne sie geschätzt 2 380 MB).

**Die Stufen beim Gehen** (`--bench-teil stufen`, 2 700 Orte, jeder einmal mit und einmal ohne Stufen bei fester Belichtung):
Die Stufen ändern im Median 0,09 % der Pixel um mehr als 8 (von 255), höchstens 0,27 %; von einem Bild zum nächsten (5 cm) ändern
sie im Median 8 Pixel mehr als ohne, höchstens 1 245 (0,06 % des Bilds). Mit Überblenden (Band 0,15) 0,10 / 0,28 % und höchstens
1 455 Pixel: Das Überblenden verteilt den Wechsel über 15 % des Abstands, das Dithern ändert selbst Pixel. Mit dem Faktor 4
höchstens 0,037 % und 146 Pixel. Die drei schlimmsten Orte liegen alle bei 273 bis 279 m der Strecke: Der Sockel eines Hauses
(granitgrau) fehlt in der Stufe, die Wand reicht dort bis zum Boden. Die hier zuerst vermutete Ursache (gruppen.rs misst den
Fehler nur in einer Richtung) war es nicht: Sockel und Wand liegen in einer Ebene. Geklärt und behoben mit S32, siehe
[Die Detailstufen nachgebessert](#die-detailstufen-nachgebessert-s32).

**Der Flug** (modeltool `--zeigen`, die Welt von S22, 8 MB je Bild, Freigeben nebenher, je ein Lauf): ohne Störung alter und neuer
Flug 91 von 91 Zellen, 0 fehlgeschlagen. Mit Störung (die Dateien der Zellen −4,−1 bis −1,0 30 s nach dem Start des Flugs für eine
Weile weg): der alte Flug 88 von 91 (drei Zellen kamen nie), der neue mit `--wiederholen 60` 91 von 91, „Zellen fehlgeschlagen:
56 Mal, 3 Zellen (−2,−1 −2,0 −1,0)", Code 3.

**Das Backen** (`welt.py --stadt --release`): 72 Zellen in 4 230 s (vorher 3 582 s; die Stufen kosten eine dichte Zelle rund 80 s),
25 743 Instanzen statt 235 812 (je Zelle höchstens 1 959 statt 21 409), 46,8 Millionen Dreiecke wie vorher, mit den Stufen 1,73
Mal so viele Dreiecke in den Meshes (die erste Stufe allein 0,47); Zellen 714,5 MB statt 512,0 MB, Texturen 504,9 MB wie vorher.
`zellen checksum=5fde0ae801302260` (vorher `3c79ba8500108207`). Das Viertel (die Welt der Tests) zusammengefasst und mit offenen
Grenzen, aber ohne Stufen: Mit ihnen wuchsen seine Meshes über das, was das Gerät unter WSL als einen Storage-Puffer bindet (`game2
--check`, `bild`: „the mesh pool is full"); `welt.py --stufen` backt sie dazu. `zellen checksum=cc86fe801603c165` (vorher
`23a3fb6563d7e9d4`), 949 Instanzen statt 9 878.

**Die Kanten an den Zellgrenzen** (die Zählung des Bäckers: Kanten der Kollision, deren Ecken beide auf einer Grenzlinie liegen,
mit dem Boden der Nachbarn): vorher 10 474 von 13 090 aktiv (80,0 %), jetzt 2 832 von 5 780 (49,0 %); die des Bodens 224 von
1 262 (17,7 %). Was aktiv bleibt, sind Dächer, Gesimse und Mauern, die über eine Grenze reichen, und die schrägen Enden von
Bordstein und Rinne, wo sie eine Grenze schräg schneiden.

**Die Kanten an den Zellgrenzen** (die Zählung des Bäckers: Kanten der Kollision, deren Ecken beide auf einer Grenzlinie liegen,
mit dem Boden der Nachbarn als Umgebung): vorher 10 474 von 13 090 aktiv (80,0 %), jetzt 2 822 von 5 780 (48,8 %; die
Seitenflächen sind nicht mehr dabei), die Kanten des Bodens (Dreieck nach oben) 214 von 1 262 (17,0 %); 52 T-Stöße flach gemacht.
Was aktiv bleibt: echte Stufen (Bordsteine und Rinnen, die eine Grenze schräg schneiden, ihre senkrechten Enden), Dächer und
Gesimse über einer Grenze, die Kanten am äußeren Rand der Stadt. Im Viertel (ohne Nachbarn außen) sind auf den beiden inneren
Grenzlinien keine Kanten des Bodens mehr aktiv.

**Über die Grenzen** (`game2 --test grenzen`, im Viertel 8 Strecken für die Figur, 3 für den Wagen): Die Figur (Charakter-Controller)
und der Wagen (Räder als Strahlen) merkten schon in der alten Welt nichts von den aktiven Kanten (Füße 0,00 mm anders, Tempo 100 %,
Fahrgestell 0,00 mm und höchstens 0,005°). Eine Kiste (60 × 30 × 60 cm, ohne Reibung, 3 m/s) blieb in der alten Welt an allen 8
Grenzen hängen: 0,80 bis 0,88 m/s nach oben, 7,6 rad/s, das Tempo auf −15 bis +8 %. Jetzt an 4 Grenzen 0,0002 m/s, an den
anderen 4 ein Hüpfer von 0,042 bis 0,049 m/s und 0,44 bis 0,50 rad/s ohne Verlust an Tempo (wo zwei Körper der Zellen sich treffen;
vor dem Flachmachen der T-Stöße stieß sie an einer davon noch an, 0,81 m/s). Über die Ecke von vier Zellen, genau auf einer
Grenzlinie, springt sie noch (1,29 m/s); solche Strecken lässt die Gruppe aus.

### Die Detailstufen nachgebessert (S32)

Der Nutzer behielt die Stufen und wollte ihre zwei Schwächen behoben: den Sockel, der in einer Stufe verschwindet, und das
teure Überblenden.

**Warum der Sockel verschwand**: nicht, weil ihm die Stufe Fläche nahm. Seine Stufe und die der Wand sind genau (0 m in beiden
Richtungen). `haus.jfs` setzt den Sockel an Seiten mit einem Nachbarn bündig, also in die Ebene der Wand. Springt der Nachbar
zurück, ist die Seite zu sehen, und welche der beiden Flächen vorn ist, entscheidet das Runden der Ecken (f32, in der Datei 16
Bit in der Box des Meshes). Jede Stufe ist ein Mesh mit eigener Box und rundet anders. Auch ganz gezeichnet flimmerte der Sockel
(die hellen Streifen im Bild ohne Stufen). Das Haus steht 26 m vor der Kamera, nicht 50 bis 60. Solche Flächen gibt es überall:
in einer dichten Zelle rund 6 000 Paare mit zusammen 1 500 m², die man sehen kann, die meisten in den Laibungen der Fenster
(Gewände und Putz). Ob die Bretter in der Webergasse (S31) dazugehören, ist nicht nachgesehen.

**Was dagegen gebaut ist** (nur mit `--stufen`: das Viertel bleibt Byte für Byte, der Inhalt ist nicht angefasst):

- [`umgebung.rs`](../apps/modeltool/src/umgebung.rs), `trennen`: Vor den Stufen gehen sichtbare Flächen zweier Materialien in
  einer Ebene 2 mm auseinander, die kleinere nach vorn (der Sockel vor die Wand). Die Kollision bleibt, wie sie war.
- `kippt`: Eine Stufe wechselt nicht, was vorn ist. Ein Stück, dessen Flächen hinter eine nahe Fläche eines anderen Materials
  gerieten (oder vor eine), wird vorsichtiger vereinfacht, bis es weniger als 3 Pixel Fläche betrifft.
- [`gruppen.rs`](../apps/modeltool/src/gruppen.rs): Eine Stufe entsteht Stück für Stück. In ihren Fehler geht jetzt auch ein, was
  sie verliert, nicht nur, was sie bewegt. Wo das fehlte, waren es die Bäume: Die Zweige der Birnen endeten bis zu 20 cm zu früh,
  wo die Stufe 2,5 cm versprach (8 Pixel). `geom::simplify` hält die Grenze selbst ein (`max_distance`); so bleiben die Schwellen,
  wo sie waren, statt weiter hinaus zu wandern und Dreiecke zu kosten.
- Ein Stück, das nur wenige Pixel dick ist, verliert höchstens ein Achtel seiner Dicke: Ein ferner Mast von drei Pixeln behielt
  sonst einen.
- Die Stufen einer Zelle entstehen auf allen Kernen (dieselben Bytes, gleich wie viele).
- `modeltool --zellen WELT --stufen-messen` misst die Stufen einer gebackenen Welt in beiden Richtungen, `--stufen-neu` macht sie
  neu, ohne die Skripte; die Messung `stufen` des Spiels sucht Flecken: zusammenhängende Quadrate von 12 × 12 Pixeln, die sich
  zur Hälfte ändern (eine Fläche, die geht, im Unterschied zu Kanten, die sich bewegen).

**Das Überblenden**: `fit_lists` und `upload_lists` gingen über alle Listen, in der Stadt mit dem Überblenden 77 000 bis 94 000.
Seitdem rechnet die Szene nur, was sich geändert hat ([RENDER3D.md, Listen von Bild zu
Bild](RENDER3D.md#listen-von-bild-zu-bild-game2-s32)), und liest die Zähler der GPU in kleinen Stücken statt jedes Bild in einen
neuen Puffer von 10 MB. Die 42 Bilder des Spiels (`--bilder`, in derselben Welt) sind vorher und nachher Byte für Byte gleich.

**Was die Stufen im Bild ändern** (`--bench-teil stufen`, beim Gehen, 2 700 Orte, jeder mit und ohne Stufen, ohne Überblenden;
*vorher* die Welt von S31):

| | vorher | jetzt |
| --- | --- | --- |
| Orte mit einem Flecken (ein Quadrat von 12 × 12 Pixeln, mindestens zur Hälfte anders) | 458 | 2 |
| der größte Flecken | 15 Quadrate (der Sockel bei 274 m) | 1 Quadrat (ferne Masten, ein Pixel schmaler) |
| Pixel um mehr als 8 anders: Median / höchstens | 0,090 / 0,267 % | 0,055 / 0,151 % |
| von einem Bild zum nächsten mehr Pixel um mehr als 24 anders als ohne Stufen: 99 % / höchstens | 437 / 1 250 | 161 / 299 |

Die schlimmsten Orte und alle Flecken sind angesehen (vierfach vergrößert): Kanten und Masten, die sich um Bruchteile eines Pixels
bewegen, keine Fläche, die fehlt.

**Die Stufen**: alle 72 Zellen, Dreiecke je Stufe:

| Stufe | vorher | jetzt | |
| --- | --- | --- | --- |
| ganz | 48 537 428 | 48 537 428 | |
| 1 | 22 301 738 | 24 510 216 | +9,9 % |
| 2 | 9 513 676 | 9 597 984 | +0,9 % |
| 3 | 2 652 878 | 2 722 932 | +2,6 % |
| 4 | 460 596 | 430 412 | −6,6 % |
| 5 | 19 674 | 71 304 | (3,6 Mal) |
| alle | 83 485 990 | 85 870 276 | +2,9 % |

Zellen 721,1 MB statt 730,7 MB, Texturen 504,9 MB wie vorher; auf der GPU die Meshes höchstens 4 286 MB statt 4 221 MB (Platz in
den Pools 4 668 statt 4 598 MB), die Texturen 1 009 MB wie vorher. `zellen checksum=adce05264c86c7d2` (vorher `85804515257a7593`),
das Viertel `f912421de96106f3` wie vorher (ohne Stufen gebacken). Das Backen dauerte 6 911 s (auf acht logischen Kernen neben
anderer Arbeit, zweimal angehalten; die alte Welt am selben Tag, auch unter Last, 5 731 s); die Stufen einer dichten Zelle kosten rund 160 s CPU, verteilt auf die Kerne.

**Gemessen** (wie oben, `--bench-teil stadt`, RTX 2070 SUPER, Ryzen 5 3600; *vorher* das Spiel und die Welt von S31, *jetzt* das
neue Spiel in der neu gebackenen Welt; je ein Lauf, alle direkt nacheinander am 13.12.2026 kurz nach Mitternacht, daneben der
Schreibtisch des Nutzers und zeitweise andere Programme: die einzelnen Spitzen schwanken von Lauf zu Lauf um 10 ms), ms
Median / 99 % / höchstens:

| Einstellung | gehen | fahren | fliegen | GPU gehen / fahren / fliegen | Szene vorbereiten (Median) | Bilder mit Zellen in die Szene, höchstens (davon vorbereiten) |
| --- | --- | --- | --- | --- | --- | --- |
| vorher, wie das Spiel (Band 0,15) | 12,0 / 16,4 / 37,9 | 10,4 / 24,5 / 43,4 | 10,3 / 29,2 / 39,4 | 8,0 / 6,5 / 6,8 | 3,40 / 3,62 / 3,10 | 38 / 43 / 39 (26 / 29 / 30) |
| **jetzt, wie das Spiel** | **8,9 / 11,3 / 18,9** | **8,1 / 12,7 / 27,5** | **8,8 / 18,9 / 32,2** | 7,9 / 6,8 / 7,1 | **0,43 / 0,46 / 0,63** | 19 / 27 / 30 (7 / 11 / 20) |
| vorher, ohne Überblenden (`--stufen-band 0`) | 10,4 / 14,5 / 32,9 | 9,3 / 17,6 / 51,2 | 8,3 / 20,6 / 30,9 | 7,8 / 6,2 / 5,9 | 1,83 / 2,18 / 2,18 | 33 / 38 / 24 (21 / 28 / 15) |
| jetzt, ohne Überblenden | 7,9 / 10,2 / 28,8 | 6,8 / 12,1 / 35,6 | 7,4 / 12,6 / 24,4 | 7,0 / 5,8 / 6,0 | 0,31 / 0,33 / 0,39 | 29 / 36 / 24 (10 / 13 / 9) |
| jetzt, ohne Stufen (`--ohne-stufen`) | 8,1 / 10,8 / 16,4 | 6,7 / 12,0 / 20,9 | 7,2 / 12,5 / 21,9 | 7,3 / 5,9 / 5,9 | 0,24 / 0,27 / 0,31 | 16 / 21 / 22 (3 / 9 / 9) |

Das Überblenden kostet auf der CPU im Median 0,12 / 0,13 / 0,24 ms je Bild statt 1,57 / 1,44 / 0,92 ms. Auf der GPU kostet es
weiter rund 1 ms (zwei Stufen zugleich mit dem Punktmuster). Ein Bild, in dem eine Zelle in die Szene kommt, rechnet 7 bis 11 ms
vor (in einem Lauf beim Fliegen einmal 20) statt 26 bis 30: Was bleibt, ist vor allem das Hochladen aller Listen, wenn neue dazukommen
(beim Gehen rund 2,5 ms), und die Meshes und Instanzen der Zelle selbst. Das neue Spiel in der alten Welt, am Abend davor gemessen:
10,2 / 8,7 / 8,9 ms im Median, vorbereiten 0,46 / 0,51 / 0,56 ms.

### Was nicht gebaut ist, offen

- **Die Stufen auf schwächeren GPUs**: Sie bleiben an (S32). Auf der RTX 2070 SUPER bringen sie keine GPU-Zeit und kosten rund
  1,7 GB auf der GPU, 200 MB auf der Platte und 11 min Backen. Für schwächere GPUs (die Grafik eines Notebooks) fehlt die
  Messung; dort teilen sich GPU und CPU auch den Speicher.
- **Der Sockel im Inhalt**: `haus.jfs` setzt ihn an Seiten mit einem Nachbarn bündig mit der Wand. Beim Backen mit Stufen trennt
  modeltool die beiden Flächen; ohne Stufen (das Viertel, die Bilder von modeltool) flimmern sie weiter. Ein paar Millimeter vor
  der Wand auch dort, nur der eigentliche Anschluss an den Nachbarn bündig, behöbe es an der Quelle.
- **Der Speicher der GPU ist knapp**: Mit der ganzen Stadt und anderen Programmen (Browser, Discord: 2 GB) sind auf einer Karte
  mit 8 GB rund 7,5 GB belegt. `reserve_meshes` hält den Platz für die 28 größten Zellen frei; reicht er nicht, verdoppelt der Pool
  seinen Puffer, und das passt nicht mehr („out of GPU or host memory", gesehen in einer Probewelt nur aus den 30 Zellen um die
  Strecke, deren 28 größte gerade so viel sind, wie das Spiel braucht).
- **Die Kollision der fernen Zellen**: Was im Speicher der Zellen bleibt, ist vor allem die Kollision; die Figur braucht sie nur in
  der Nähe.
- Ein quantisiertes Format der Ecken auf der GPU (16 statt 32 Byte) halbierte die 4,1 GB.
- Die Ecke von vier Zellen für eine rutschende Kiste; der kleine Hüpfer, wo zwei Körper sich treffen.

## Eine frische Zelle im laufenden Spiel (Spiel 2, vor Welle 5, S33)

Die Antwort S33 des Nutzers: Vor Welle 5 geht das Backen der Stadt schneller, und das laufende Spiel nimmt eine neu gebackene
Zelle, ohne neu zu starten. Das Backen steht in [modeltools README, „Der Vorrat"](../apps/modeltool/README.md#der-vorrat-game-2-before-wave-5-s33)
und in [`apps/game2/tools/welt.py`](../apps/game2/tools/welt.py); hier steht, was die Bibliothek dazu bekam (alles Zusätze).

| Teil | Wo |
| --- | --- |
| Der Stand einer Welt: was jede ihrer Dateien ist, als kleine Textdatei; der Unterschied zweier Stände (`WorldState`, `CellStamp`, `WorldChange::between`, `stamp`) | [`lib/game/src/worldstate.rs`](../lib/game/src/worldstate.rs) |
| Die Materialnummern einer fertigen Zelldatei umschreiben, ohne ihren Inhalt zu kennen (`cellfile::renumber_materials`, Version 1 und 2) | [`lib/game/src/cellfile.rs`](../lib/game/src/cellfile.rs), [`cellfile/compact.rs`](../lib/game/src/cellfile/compact.rs) |
| Das Raster der Zellen für sich (`cellgrid.rs`: `CellId`, `Grid`; die Namen in `cells` bleiben) | [`lib/game/src/cellgrid.rs`](../lib/game/src/cellgrid.rs) |
| Eine Datei nur nehmen, wenn sie die erwartete ist; neu lesen, während die alte bleibt (`Asset::stamp`, `Assets::expect`, `expect_any`, `restart`, `reload_error`, `forget`) | [`lib/game/src/assets.rs`](../lib/game/src/assets.rs) |
| Der Streamer mit einer neuen Welt (`Streamer::set_state`, `replace_world`, `is_swapping`, `take_swapped`, `take_swap_failures`), die Kollision einer getauschten Zelle (`CellColliders::swap`) | [`lib/game/src/cells.rs`](../lib/game/src/cells.rs) |
| Das Bild dazu (`CellScene::set_state`, `replace_world`, `swap`, `swapping`, `held`) | [`lib/game_render3d/src/cells.rs`](../lib/game_render3d/src/cells.rs) |
| Das Spiel: `game2 --beobachten` | [`apps/game2/src/frisch.rs`](../apps/game2/src/frisch.rs), [`szene.rs`](../apps/game2/src/szene.rs) |
| Tests | `gametest --test swap`, `render3dtest --test cellswap`, `game2 --test tausch` |

### Wie ein Spiel es nutzt

```rust
// am Anfang: der Stand neben der Welt (stand.txt); von jetzt an nimmt niemand eine Datei einer anderen Welt
let stand = WorldState::decode(&text)?;
streamer.set_state(&stand);
zellen.set_state(&stand);

// später, wenn stand.txt anders ist und world.pack zu ihm gehört (stamp(&bytes) == neu.pack)
let c = WorldChange::between(&pack, &stand, &neues_pack, &neu)?;
streamer.replace_world(&c);
zellen.replace_world(&c, &mut renderer, &mut scene)?;

// in jedem Bild nach streamer.update: die Zellen, deren neue Daten da sind
for id in streamer.take_swapped() {
    kollision.swap(id, streamer.cell(id).unwrap(), &mut welt);              // zwischen zwei Takten
    zellen.swap(id, streamer.cell(id).unwrap(), &mut renderer, &mut scene)?; // zeigt die neue, sobald sie auf der GPU ist
}
```

### Entscheidungen

- **Ein Stand statt Zeitstempeln**: Der Bäcker schreibt neben die Welt eine Textdatei mit den Hashes des Pakets, jeder Zelle (Inhalt,
  Datei, Detailstufen) und jeder Textur, als Letztes und in einem Schritt (daneben geschrieben, dann umbenannt). Ein neuer Stand
  heißt: eine ganze neue Welt. Bis dahin werden die Dateien unter dem laufenden Spiel einzeln ausgetauscht, und das Spiel darf
  davon nichts nehmen: Der Streamer vergleicht den Hash im Kopf jeder Zelldatei mit seinem Stand, die Szene den der Texturen und
  Stufen. Passt er nicht, gilt die Datei als nicht lesbar und wird später wieder gelesen.
- **Der Inhalt einer Zelle hat einen eigenen Hash, ohne ihre Nummern**: Eine Zelle nennt ihre Materialien mit Nummern des Pakets. Bringt
  ein Haus in der ersten Zelle ein neues Material mit, verschieben sich die Nummern aller folgenden Zellen, und alle Dateien sind
  andere, obwohl nichts anders aussieht. `WorldChange` ordnet darum Materialien und Texturen nach dem, was sie sind (der Hash ihrer
  Datei, die Werte des Materials), nicht nach Nummer oder Namen: `replace_world` schreibt die Nummern der gehaltenen Zellen im Speicher
  um, und nur Zellen mit anderem Inhalt werden neu gelesen. Auf der GPU bleibt, was gleich ist; hochgeladen wird nur, was neu ist.
- **Die alte Zelle bleibt, bis die neue ganz da ist**: Die neuen Daten werden neben den alten gelesen und dekodiert (auf dem Thread des
  Laders). Dann wechselt die Kollision in einem Schritt zwischen zwei Takten: kein Takt ohne Boden unter der Figur oder dem Wagen. Das
  Bild wechselt, sobald Texturen und Meshes der neuen auf der GPU sind, wieder in einem Schritt: Nie fehlt die Zelle, nie stehen
  beide da. Beide Schritte liegen ein paar Bilder auseinander (das Budget der Uploads je Bild gilt auch hier).
- **Was beim Laden nicht auffällt, hält beim Tauschen das Bild an**: Die Zelle mit der Ladentür bekommt in game2 ihre Kollision ohne
  die Türflügel, aus ihrer Datei neu gebaut (2,2 Millionen Dreiecke). Beim Start verschwindet das hinter „Die Stadt wird geladen";
  beim ersten Tausch in der echten Stadt stand das Bild 4,8 s. Jetzt baut sie ein eigener Thread (`TuerBau` in `frisch.rs`), und
  die alte Zelle bleibt so lange: das langsamste Bild eines Tauschs dauert 53 ms, das mittlere 7,6 ms (offscreen mit dem Warten auf
  die GPU, 1920 × 1080, RTX 2070 SUPER; vom Bemerken bis zum fertigen Bild 8 s). Denselben Weg nimmt die Zelle, wenn man zu ihr
  zurückkommt, nachdem sie verworfen war, und wenn ein neues Spiel mit geladenen Zellen beginnt: Das Bild läuft weiter, und steht
  die Figur schon davor, wartet nur ihr Takt („Die Stadt wird geladen …").
- **Was noch niemand sieht, wird ohne das Alte gelesen**: Eine Zelle, die beim neuen Stand gelesen, aber noch nicht übergeben war,
  fängt wie eine ganz neue an. Ist ihre Datei gerade nicht lesbar, meldet sie das und wird wieder versucht. Stufen und Meshes, auf die eine
  wartende Zelle der Szene schon wartete, werden ebenfalls neu gelesen.
- **Eine kaputte Datei ändert nichts**: Die alte Zelle bleibt, `take_swap_failures` sagt warum, und mit `set_retry_failed` wird die
  Datei wieder gelesen, bis sie passt.
- **Kein eigener Weg im Takt**: Ohne `set_state` und `replace_world` läuft alles wie vorher, Bit für Bit; die Prüfsummen von gametest und
  game2 sind dieselben. Mit `Loading::Frames` ist auch der Tausch deterministisch.

### Was nicht gebaut ist, offen

- Die Anker und Möbel des Spiels (die Werkstatt, die Figur, der Wagen, `orte.jfs`) nimmt game2 nur am Anfang. Wächst die Welt um
  Zellen außerhalb des alten Rands, gilt ihr neuer Rand ab dem nächsten neuen Spiel (eine Zeile auf der Konsole sagt es).
- Steht die Figur dort, wo die neue Zelle eine Wand hat, steckt sie in ihr; der Charakter-Controller schiebt sie heraus, soweit er
  kann. Ein Suchen nach einem freien Platz gibt es nicht.

## Nah und fern (Spiel 2, Grundlagenrunde, S35)

Der Nutzer spielte die ganze Stadt und sagte: Speicher und Grafiklast sind für so eine einfache Grafik viel zu hoch, es wird viel zu
viel geladen, „das Laden der Welt muss noch einmal von Grund auf angegangen werden". Dieser Abschnitt ersetzt für Spiel 2, was in
„Die ganze Stadt als eine Welt", „Die ganze Stadt flüssig" und „Die Detailstufen nachgebessert" steht: Zellen von 128 m in vollem
Detail bis 260 m, Detailstufen mit Überblenden im Punktmuster, Platz für die 28 größten Zellen auf Vorrat. Die öffentlichen
Funktionen der Bibliothek bleiben; das Spiel benutzt sie nicht mehr.

### Was vorher war (gemessen am 16.12.2026, RTX 2070 SUPER, 1920 × 1080, Gang durch die Stadt)

| | |
| --- | --- |
| Speicher des Prozesses | 4,3 GB im Arbeitsspeicher, 10,7 GB privat |
| Grafikkarte | 4,3 GB Ecken und Indizes (4,7 GB Platz), 1,0 GB Texturen |
| GPU je Bild beim Gehen | 8,1 ms im Median, 9,5 ms am 95. Perzentil: Schatten 3,1, Hauptdurchgang 3,1, danach 1,5 ms; beim Fahren bis 14,3 ms |
| langsamste Bilder (CPU und GPU) | 66 ms beim Gehen, 214 ms beim Fahren |

Wo die 48,5 Millionen Dreiecke der 72 Zellen stecken (235 816 Teile):

- **Kopien**: 18 Millionen Dreiecke stehen mehr als einmal da, nur 30,6 Millionen (59 631 Formen) sind verschieden. Die 20 450
  Fensterrahmen haben 1 346 Formen und 6,5 Millionen Dreiecke, die Läden 2 566 Formen und 3,5 Millionen.
- **Kleiner als ein Pixel**: 19,7 Millionen (41 %) sind es schon in 30 m Entfernung.
- **Die Arten**: Bäume zusammen über 10 Millionen (jeder Baum ist ein eigener), Fensterrahmen 13,4 %, Läden 7,2 %, Maueranker 4,2 %,
  Türblätter 3,5 %, gemalte Schrift 3,3 %, Fachwerk und Gewände je 2,7 %, Rohrschellen 2,6 %, Firste und Dachziegel je 2,4 %.
- **Nie zu sehen**: Böden zwischen den Stockwerken, Rückwände am Nachbarhaus, das Innere der Dachräume. Von den Körpern, die die Form
  eines Blocks machen, ist es gut die Hälfte der Dreiecke.
- **Die Kollision** war jedes dieser Dreiecke, mit ihren Bäumen drei Viertel des Speichers einer Zelle.
- **Nichts begrenzte die Bilder je Sekunde**: Das Fenster zeichnete so viele, wie die Grafikkarte schaffte.

### Der Aufbau

Aus denselben Teilen werden drei Welten gebacken, jede ein gewöhnliches Paket mit Zellen (`world.pack`, `cells/`, `tex/`), jede mit
einem eigenen `Streamer`:

| Welt | Zellen | Was darin ist | Was davon im Speicher ist |
| --- | --- | --- | --- |
| `nah` | Stücke von 32 m | alles in vollem Detail, je Material in Quadraten von 16 m zusammengelegt, keine Kollision | bis 80 m um den Spieler, verworfen ab 100 m; ihre Texturen nur, solange ein Stück sie braucht |
| `fern` | Blöcke von 128 m | ein Stellvertreter: die Hülle der Häuser und des Bodens in einigen Tausend Dreiecken, dazu eine gebackene Farbtextur mit Fenstern, Läden, Fachwerk und Schildern; Bäume vereinfacht mit eigenem Material | alle 72, immer |
| `koll` | Blöcke von 128 m | worauf man geht und fährt und wogegen man stößt: dieselbe Hülle mit den Maßen eines Fußes | alle 72, immer |

- **Fern ist immer da.** Am Horizont fehlt nie etwas, nichts taucht dort auf, und nichts wird dort nachgeladen.
- **Ein nahes Stück und sein Stellvertreter tauschen in einem Bild den Platz.** Im Stellvertreter eines Blocks ist jedes nahe Stück
  eine eigene Instanz. Ist ein nahes Stück ganz auf der Grafikkarte, kommt es in dem Augenblick in die Szene, in dem es niemand
  sieht: sofort, wenn es nicht im Bild der Kamera ist, sonst erst, wenn es näher als 60 m ist (`game_render3d::horizon`). Kein
  Überblenden, kein Punktmuster, kein Ring, der mitläuft.
- **Warum man den Tausch kaum sieht**: In 60 m ist ein Pixel 6 cm breit. Was der Stellvertreter weglässt oder vereinfacht, ist kleiner
  oder in seiner Textur; über 60 m wirft in diesem Spiel nichts mehr Schatten, und das Licht ist dasselbe.
- **Die Kollision der ganzen Stadt** ist klein genug, um immer da zu sein. So kann kein Loch im Boden sein, auch nicht, während
  nachgeladen wird; Verkehr und Leute fahren und gehen überall auf demselben Boden, und das Spiel hängt nicht davon ab, was gerade
  geladen ist. Die Flügel der Ladentür lässt schon das Backen weg; das Spiel muss nichts mehr herausrechnen.
- **Schatten**: drei Kaskaden statt vier (0 bis 8, 19 und 60 m). In alle werfen die nahen Stücke selbst. Für die letzte könnte es der
  Stellvertreter tun (`Horizon::set_proxies`, `Renderer::set_mesh_views`: 0,27 ms je Bild); gebaut und geprüft, aber im Spiel nicht
  benutzt: Um die geschlossenen Fenster nicht zu verschatten, steht er 25 cm von der Sonne weg, und so viel fehlt dann am Schatten
  unter den Dächern.
- **Das Laden**: Kollision, Stellvertreter, dann die nahen Stücke um den Anfang, auf allen Kernen.
- **Bilder je Sekunde**: im Takt der Anzeige, höchstens 80 (`apps/game2/src/takt.rs`).

### Was die Bibliothek dazu bekam (alles Zusätze)

| Teil | Wo |
| --- | --- |
| Eine Zelle ist so weit weg wie ihr Inhalt, nicht wie ihr Quadrat (`Streamer::set_distance_by_content`, `distance_sq`); ein Umkreis um die ganze Welt kostet so viel, wie Zellen da sind | [`lib/game/src/cells.rs`](../lib/game/src/cells.rs) |
| Zellen, die fertig auf ihren Augenblick warten, und einzelne Instanzen aus der Szene und zurück (`CellScene::set_hold`, `complete`, `let_in`, `set_out`, `set_role`, `set_views`, `placing`) | [`lib/game_render3d/src/cells.rs`](../lib/game_render3d/src/cells.rs) |
| Wer wann an wessen Platz steht (`horizon::Horizon`) | [`lib/game_render3d/src/horizon.rs`](../lib/game_render3d/src/horizon.rs) |
| Ein Mesh nur in manchen Ansichten: nicht im Bild, nur in einzelnen Kaskaden (`Renderer::set_mesh_views`); was die Texturen belegen (`texture_classes`) | [`lib/render3d`](../lib/render3d/lib.rs) |
| Ein Modell ohne seine Bilder lesen, mit fertigen Texturen hochladen (`gltf::load_without_images`, `render3d::gltf::upload_with`) | [`lib/gltf`](../lib/gltf/lib.rs), [`lib/render3d/gltf.rs`](../lib/render3d/gltf.rs) |

```rust
// einmal: die nahen Zellen warten auf ihren Augenblick, der Horizont kennt beide Welten
nah.set_hold(true);
let mut horizont = Horizon::new(60.0);

// in jedem Bild, nach den Ereignissen beider Streamer:
fern.update(&streamer_fern, &mut renderer, &mut scene)?;
horizont.before(&mut nah, &streamer_nah, &fern, &streamer_fern, &auge, ladeschirm);
nah.update(&streamer_nah, &mut renderer, &mut scene)?;
horizont.after(&nah, &mut fern, &mut renderer, &mut scene)?;
```

### Entscheidungen

- **Drei Welten statt einer mit drei Stufen.** Jede ist ein Paket wie jedes andere; Streamer, Tausch im laufenden Spiel und Prüfungen
  gelten für alle drei ohne Sonderfall. Ihre Zellen dürfen verschieden groß sein: nah klein, damit wenig auf einmal kommt, fern
  groß, damit es wenige sind.
- **Der Stellvertreter wird aus dem gebacken, was man sieht**, nicht von Hand gebaut: Die Hülle kommt aus den Körpern der Skripte, ihre
  Textur aus Strahlen auf das volle Modell. Ein neues Haus hat seinen Stellvertreter von selbst.
- **Eine Farbtextur, kein Licht darin.** Nah und fern beleuchtet dieselbe Sonne; morgens und abends passen beide zusammen.
- **Was niemand sieht, ist auch nah nicht da**: Rückseiten von Balken, Unterseiten der Ziegel, das Innere der Kronen, in dichten Blöcken
  ein Viertel der Dreiecke.
- **Keine Detailstufen für die nahen Stücke.** Bis 80 m brächten sie wenig (mit 45 statt 80 m kostet ein Bild nur 0,4 ms weniger: Die
  meisten Dreiecke im Bild stehen nah), und jede Stufe ist ein weiterer Wechsel, den man sehen kann.
- **Der Streamer misst zum Inhalt.** Ein Teil gehört ganz dem Stück, in dem seine Mitte liegt; eine Straße von 100 m reicht weit aus ihm
  heraus.
- **Die Bäume**: In der alten Kollision war jeder Baum mit allen Blättern. Jetzt ist es sein Stamm bis 2,3 m Höhe.

### Messungen

Vorher und nachher, die Ziele und was verfehlt ist: [GAME2.md, „Grundlagenrunde: die Welt"](GAME2.md#grundlagenrunde-die-welt-stand-16122026). Was das Spiel
am Markt hält (`game2 --speicher`): 68 MB Kollision der ganzen Stadt, 945 MB Texturen auf der Grafikkarte (nah und Modelle 750, fern
196), 403 MB Netze (fern 120), 1,77 GB im Ganzen; ein Bild 4,6 ms (Schatten 0,9, Hauptdurchgang 2,5, danach 1,1).

### Tests

`render3dtest --test horizon` (nah und fern aus denselben Kisten: jedes Bild eines Gangs ist Pixel für Pixel das der fernen Welt allein,
jeder Platz genau einmal besetzt; `set_mesh_views`), `gametest --test cells3` (der Abstand zum Inhalt, ein Umkreis um alles),
`modeltool --test ferne` (Strahlen gegen jedes Dreieck, die Hülle, die Kollision, die Stücke, der Stellvertreter und was niemand sieht, an
einem kleinen Haus), `render3dtest --test gltf` (`upload_with`), `game2 --test boden,grenzen,tausch`. `game2 --bench --bench-teil
horizont` misst, was der Tausch von nah und fern im Bild ändert, `game2 --ansichten` vergleicht sechzehn Orte mit einem früheren Lauf.

### Was nicht gebaut ist, offen

- **Texturen nach Abstand.** In der Altstadt braucht jeder Ort fast alle 361 Texturen der nahen Welt; sie liegen alle in voller Größe
  auf der Grafikkarte (505 MB). Die größte Stufe sieht man nur bis etwa 8 m: Lädt man sie nur für die nächsten Stücke, blieben rund
  230 MB.
- **Ecken mit 16 statt 32 Byte** halbierten die Netze.
- **Anisotrope Filterung** fehlt; am meisten gewännen die Stellvertreter, deren Fassaden man entlang einer Straße schräg sieht. Ausprobiert
  (8fach, eine Zeile in `render3d/texture.rs`, nicht eingebaut): Fenster und Schilder der Ferne werden klarer, das Gehen kostet rund 0,1 ms
  mehr.
- **Fensterläden vor einem Gewände** sind am Stellvertreter zu schmal: Über der inneren Hälfte zeigt er das Gewände. Vermutlich steht es als
  eigener Körper in der Hülle (`huelle.rs`, `liegt_auf`).
- **Das Unsichtbare** wird an Punkten geprüft (alle 18 cm und 6 mm innerhalb des Randes jedes Dreiecks): Ein schmaler Streifen mitten in einem
  Dreieck, den man zwischen zwei anderen Teilen hindurch sieht, kann noch verlorengehen. Gesehen ist keiner.
- Das Innere hohler Häuser (Dachräume, Kirchenschiff) bleibt in den nahen Stücken: Was mehr als 1,2 m freien Blick hat, gilt als gesehen.
- `Scene`s Zahlen für die Bilder (`FrameStats::visible`) sind in einem Bild, in dem Listen dazukommen, vereinzelt falsch; gezeichnet
  wird richtig.
