# 39. Spiele: Mauszeiger festhalten, rohe Mausbewegung, Tastenpositionen, Gamepads

Ein Spiel braucht mehr Eingaben als andere Apps. Die Maus dreht die Kamera und darf nie an den Rand des Bildschirms
stoßen. Die Tasten zum Laufen müssen auf jeder Tastatur an derselben Stelle liegen. Und es gibt Gamepads. JFLib gibt
dir alle drei über `ui`, auf jedem System, das sie hat, auf dieselbe Weise.

| Du möchtest | Lies |
|---|---|
| eine Kamera mit der Maus drehen | [Den Mauszeiger festhalten](#den-mauszeiger-festhalten) |
| auf jeder Tastatur mit WASD laufen | [Tasten nach ihrem Platz lesen](#tasten-nach-ihrem-platz-lesen) |
| ein Gamepad benutzen | [Ein Gamepad lesen](#ein-gamepad-lesen) |
| dasselbe ohne `ui`, in einem eigenen Fenster | [Ohne `ui`](#ohne-ui) |
| all das ohne Maus und Gamepad testen | [Die Eingaben testen](#die-eingaben-testen) |

## Den Mauszeiger festhalten

Ein festgehaltener Mauszeiger ist unsichtbar und bleibt, wo er ist. Dein Spiel bekommt nur seine Bewegung. Sie kommt roh
an, also ohne die Beschleunigung des Systems, wo die Plattform das kann.

Dieses Beispiel hält den Mauszeiger nach einem Klick fest und dreht dann die Kamera:

```rust
if ui.pointer_lock_state() == PointerLock::Locked {
    let (dx, dy) = ui.pointer_motion();
    self.yaw += dx * self.sens;
    self.pitch = (self.pitch + dy * self.sens).clamp(-89.0, 89.0);
} else if inp.pressed & (1 << BTN_LEFT) != 0 {
    ui.pointer_lock(true); // „Klicken zum Spielen“: Im Browser darf nur ein Druck das verlangen
}
```

| Aufruf | Was er tut |
|---|---|
| `ui.pointer_lock(true)` | verlangt die Sperre für das Fenster, das gerade gezeichnet wird, und gibt den Zustand zurück |
| `ui.pointer_lock(false)` | lässt den Mauszeiger los und gibt den Zustand zurück |
| `ui.pointer_lock_state()` | der Zustand, jederzeit |
| `ui.pointer_motion()` | die Bewegung seit dem letzten Durchlauf des Fensters, `(dx, dy)` als `f64`. Rechts und unten sind positiv. |

Multipliziere die Bewegung in jedem Frame mit der Empfindlichkeit deines Spiels.

### Die Zustände der Sperre

Der Zustand ist ein `ui::PointerLock`, derselbe Typ wie `plat::PointerLock`. Jede Änderung löst einen Durchlauf aus.

| Zustand | Bedeutung |
|---|---|
| `Off` | nicht gesperrt: nie verlangt oder wieder losgelassen |
| `Pending` | verlangt, aber noch nicht gewährt. Das Fenster hat noch keinen Fokus, der Browser wartet auf den nächsten Druck in der Seite, oder der Wayland-Compositor hat es noch nicht bestätigt. |
| `Locked` | gesperrt: Es gibt keinen Mauszeiger, und `ui.pointer_motion()` hat die Bewegung |
| `Unsupported` | die Plattform kann es nicht, siehe [unten](#wo-die-sperre-nicht-geht) |
| `Refused` | das System hat abgelehnt: `pointerlockerror` im Browser, oder ein anderes X11-Programm hält einen Grab |

### Wann die Sperre endet

Der Benutzer bekommt den Mauszeiger immer zurück. Die Sperre endet, wenn:

* der Benutzer Esc drückt. Dieses Esc kommt bei deiner App nicht als Taste an. Im Browser gehört Esc dem Browser.
* das Fenster den Fokus verliert, minimiert oder geschlossen wird
* deine App `ui.pointer_lock(false)` aufruft

Von selbst kommt die Sperre nie zurück. Deine App verlangt sie neu, am besten nach einem Druck („Klicken zum Spielen“).
Hat das Fenster keinen Fokus, wartet die Bitte und wirkt, sobald es ihn bekommt. Nur ein Fenster hat die Sperre
gleichzeitig.

### Im Browser

Eine Seite darf den Mauszeiger nur nach einem Druck des Benutzers festhalten. Der Host fragt sofort, solange der Druck, der
deine App dazu brachte, noch frisch ist (`navigator.userActivation`). Sonst fragt er beim nächsten Druck im Canvas, und
bis dahin ist der Zustand `Pending`.

## Tasten nach ihrem Platz lesen

Ein Spiel will die Tasten rund um das W, egal, was das Tastaturlayout darauf druckt: W A S D auf einer deutschen Tastatur,
Z Q S D auf einer französischen. Darum hat eine Taste einen Code für ihren Platz, auf jeder Plattform denselben:

```rust
if ui.key_code_down(plat::KC_W) {
    // vorwärts, auch mit Z auf einer französischen Tastatur
}
```

`ui.key_code_down` sagt, ob die Taste an diesem Platz gedrückt ist. `ui.key_down(vk)` macht dasselbe für einen Tastencode
des Layouts.

Ein Canvas mit `HB_KEYS` holt sich jedes Drücken und Loslassen mit `ui.key_event_take()`, siehe
[Kapitel 5](05-widgets.md). Das Ereignis beschreibt die Taste auf mehrere Arten:

| Feld von `KeyEvent` | Bedeutung |
|---|---|
| `code` | der Platz der Taste als USB-HID-Usage: `plat::KC_W` und so weiter |
| `scancode` | der eigene Code der Plattform. Windows hat seinen Scancode, Linux und Android ihren evdev-Code. macOS, iOS und der Browser haben die Usage selbst. |
| `vk`, `ch` | was das Layout aus der Taste macht |

### Die Tasten in den Einstellungen anzeigen

| Aufruf | Ergebnis |
|---|---|
| `plat::key_label(code)` | was das aktuelle Layout auf die Taste druckt, etwa „Z“ für `KC_W` auf einer französischen Tastatur. Windows, Linux, macOS und Android mit einer Hardware-Tastatur. `None` im Browser und unter iOS. |
| `plat::key_code_name(code)` | der Name aus `KeyboardEvent.code` des Browsers, etwa „KeyW“ |
| `plat::key_code_from_name` | der Rückweg vom Namen zum Code |

> **Hinweis:** Unter Android haben die Tasten einer Hardware-Tastatur einen Platz. Eine Taste der Bildschirmtastatur hat keinen, ihr `code` ist 0.

## Ein Gamepad lesen

`ui.gamepads()` nennt die Gamepads, die gerade verbunden sind:

```rust
for p in ui.gamepads() {
    if p.went_down(plat::PAD_A) {
        self.jump();
    }
    let [x, y] = p.stick(0); // der linke Stick, roh: eine Totzone anwenden (lib/game macht das radial)
    self.walk(x, y);
}
```

Der erste Aufruf beginnt die Beobachtung, die Gamepads erscheinen in späteren Frames. Jede Änderung löst einen Durchlauf
aus.

Jedes ist ein `plat::Gamepad`. Die Belegung ist auf jeder Plattform dieselbe, das „standard“-Mapping der Gamepad-API des
W3C:

| Feld | Bedeutung |
|---|---|
| `buttons[PAD_A ..= PAD_HOME]` | die Werte der Tasten, 0 bis 1. Die Trigger `PAD_LT` und `PAD_RT` sind analog. |
| `pressed` | ein Bit pro gedrückter Taste. Ein Trigger zählt oberhalb von `PAD_TRIGGER_PRESS`. |
| `down`, `up` | die Tasten, die seit dem letzten Schub von Ereignissen gedrückt und losgelassen wurden. Ein kurzer Druck zwischen zwei Frames steht in beiden. |
| `axes[PAD_LX, PAD_LY, PAD_RX, PAD_RY]` | die Sticks, -1 bis 1. Rechts und unten sind positiv. Eine Totzone gibt es nicht. |
| `index` | die Nummer des Gamepads, gleich, solange es verbunden bleibt |
| `name` | sein Name |
| `style` | wessen Beschriftung die Tasten tragen: Xbox, PlayStation, Nintendo |
| `mapped` | `false` bei einem Gamepad im Browser ohne das „standard“-Mapping |

> **Tipp:** Ein Stick in Ruhe zittert ein wenig. Wende eine Totzone an oder nimm die Eingabeaktionen von `lib/game`. Sie
> nehmen Gamepads als Quellen, mit einer radialen Totzone und einer Kurve für das Umsehen. Gamepads gehen dort auch
> ohne festgehaltenen Mauszeiger. Siehe [GAMECORE.md](../../GAMECORE.md).

### Gamepads, die kommen und gehen

Kommt oder geht ein Gamepad, bekommt deine App `App::command(UIC_GAMEPAD, index | PADEV_CONNECT << 8)` oder dasselbe mit
`PADEV_DISCONNECT`.

Gamepads sprechen nur mit der App, die den Fokus hat, wie die Tastatur. Solange keins ihrer Fenster aktiv ist, meldet
jedes Gamepad, dass nichts gedrückt ist.

### Berechtigung

Eine App mit einer `PERMISSIONS`-Datei braucht die Zeile `gamepad` ([PERMISSIONS.md](../../PERMISSIONS.md)). Ohne sie bleibt
`ui.gamepads` leer, und stderr zeigt `PERMDENY gamepad`. Mit `ask gamepad` wird der Benutzer beim ersten Aufruf gefragt,
und die Beobachtung beginnt im Frame nach einem Ja. Die Gamepads eines Testskripts brauchen keine Berechtigung.

## Ohne `ui`

Ein Spiel, das sein Fenster selbst betreibt, mit eigener Swapchain, findet dasselbe auf der Ebene der Plattform:

| Aufruf oder Ereignis | Bedeutung |
|---|---|
| `plat::win_pointer_lock(w, on)` | verlangt die Sperre oder lässt los |
| `plat::win_pointer_lock_state(w)` | der Zustand der Sperre |
| `plat::win_raw_motion_take(w)` | holt die Bewegung ab, die wartet |
| `E_POINTER_LOCK` | der Zustand hat sich geändert. Der Datenwert 1 heißt gesperrt. |
| `E_RAW_MOTION` | Bewegung wartet. Es gibt ein Ereignis, bis du sie abholst. |
| `plat::pad_watch(true)` | beginnt, Gamepads zu beobachten |
| `plat::pads()` | die Gamepads. Ruf es einmal pro Frame auf, denn es holt das Drücken und Loslassen ab. |
| `E_GAMEPAD` | ein Gamepad hat sich geändert, kam oder ging |

## Die Eingaben testen

In einem Lauf ohne Fenster spielt das Skript die Geräte. `ui.pointer_lock(true)` sperrt dort sofort.

```uis
# bewegt den festgehaltenen Mauszeiger
motion 30 -10

# lässt ihn los
key esc

# Z am Platz des W (KC_W ist Usage 26), wie auf einer französischen Tastatur
keydown z code 26
keyup z code 26
pad connect 0 xbox Testpad
pad press 0 a
pad axis 0 lx 0.5
pad disconnect 0
```

`code N` nennt die Lage der Taste als USB-HID-Usage, auf jedem System dieselbe Zahl. Der eigene Scancode der Plattform wäre
`scan N`. [Kapitel 12](12-testing.md) beschreibt die Befehle.

`apps/inputtest` zeigt die Sperre, die aufsummierte Bewegung, die Tasten nach ihrem Platz und die Gamepads. Die
`README.md` dort hat eine Checkliste, um es auf jeder Plattform von Hand auszuprobieren.

`plattest --test input` und `plattest --test pad` brauchen keine echten Eingaben. Sie prüfen die Tabellen, das Dekodieren
der rohen Daten und das Gamepad-Backend jeder Plattform.

## Unterschiede zwischen den Plattformen

### Sperre des Mauszeigers

| System | Wie der Mauszeiger festgehalten wird |
|---|---|
| Windows | Raw Input (`WM_INPUT`). Der Mauszeiger ist unsichtbar und auf die Mitte des Fensters begrenzt (`ClipCursor`). |
| Linux, Wayland | `zwp_pointer_constraints_v1.lock_pointer` und `zwp_relative_pointer_v1` |
| Linux, X11 | `XI_RawMotion` (XInput 2) und ein Grab des Mauszeigers, auf das Fenster begrenzt und ohne Mauszeiger |
| macOS | `CGAssociateMouseAndMouseCursorPosition(false)`, der Mauszeiger unsichtbar |
| Android | das Einfangen des Mauszeigers (`View.requestPointerCapture`), mit angeschlossener Maus oder Touchpad |
| Browser | `requestPointerLock` auf dem Canvas |

Unter Windows und X11 steht der Mauszeiger danach wieder an seiner alten Stelle.

### Worin die Bewegung gemessen wird

| System | Einheit von `pointer_motion` |
|---|---|
| Windows | die Schritte der Maus. Ein absolutes Gerät (Remotedesktop, Tablett, manche virtuelle Maschine) liefert Pixel. |
| Linux, Wayland | Bewegung ohne Beschleunigung, `dx_unaccel`. libinput liefert die Schritte einer Maus mit 1000 dpi. |
| Linux, X11 | die rohen Werte des Geräts. Ein absolutes Gerät liefert Pixel. |
| macOS | `deltaX` und `deltaY` der Ereignisse: Punkte, nach der Beschleunigung des Systems |
| Android | die Schritte der Maus, ohne Beschleunigung. Der Finger auf einem Touchpad zählt wie eine Maus mit 800 dpi. |
| Browser | `movementX` und `movementY`. Roh mit `unadjustedMovement`, das Chrome unter Windows und macOS hat. Sonst CSS-Pixel nach der Beschleunigung. |

### Wo die Sperre nicht geht

Der Zustand ist `Unsupported` bei:

* iOS
* Android, solange weder Maus noch Touchpad angeschlossen ist
* einem Wayland-Compositor ohne `zwp_pointer_constraints_v1` oder `zwp_relative_pointer_manager_v1`
* einem X-Server ohne XInput 2

### Gamepads

| System | Welche Gamepads gehen |
|---|---|
| Windows | Xbox-kompatible, höchstens vier. `index` ist der Slot von XInput. |
| Linux | Xbox (xpad), PlayStation (hid-playstation, hid-sony), Nintendo, einfache HID-Gamepads |
| macOS, iOS | Xbox, PlayStation, Switch Pro und MFi-Gamepads |
| Android | jedes, für das das System eine Tastenbelegung hat (Xbox, PlayStation, Nintendo und viele mehr), andere nach Androids allgemeiner Belegung. Ein Joystick mit nummerierten Tasten kommt mit `mapped` false. |
| Browser | die mit dem „standard“-Mapping. Andere kommen mit `mapped` false und ihren Tasten so, wie der Browser sie zählt. |

| System | Wie die Gamepads gelesen werden |
|---|---|
| Windows | XInput aus `xinput1_4.dll`, sonst `xinput9_1_0.dll`. Die Guide-Taste kommt durch `XInputGetStateEx`. Ein verbundenes Gamepad wird alle 4 ms abgefragt, ein leerer Slot alle 250 ms. |
| Linux | evdev: die Knoten `/dev/input/event*`, die die Tasten eines Gamepads haben und die der Benutzer lesen darf. inotify findet neue. |
| macOS, iOS | GameController: das `extendedGamepad` von `GCController`, mit dessen Benachrichtigungen für Verbinden und Trennen. Unter iOS kommt jede Änderung eines Werts als Ereignis. |
| Android | die Tasten- und Bewegungsereignisse der Ansicht, dazu `InputManager` für Gamepads, die kommen und gehen. Solange die App Gamepads beobachtet, ist keine ihrer Tasten eine Taste der App, und B geht nicht zurück. |
| Browser | die Gamepad-API, von der Seite in jedem Animationsframe abgefragt. Ein Gamepad erscheint erst, nachdem eine seiner Tasten in der Seite gedrückt wurde. |

In einem Flatpak brauchen Gamepads `--device=input`, das aus `gamepad` im Manifest kommt. Vibration ist nicht eingebaut.
