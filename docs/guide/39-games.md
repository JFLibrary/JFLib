# 39. Games: pointer lock, raw mouse motion, key positions, game pads

A game needs more input than other apps. The mouse turns the camera and must never hit the edge of the screen. The
keys for walking must lie in the same place on every keyboard. And there are game pads. JFLib gives you all three
through `ui`, the same way on every system that has them.

| You want to | Read |
|---|---|
| turn a camera with the mouse | [Lock the pointer](#lock-the-pointer) |
| move with WASD on every keyboard | [Read keys by their place](#read-keys-by-their-place) |
| use a game pad | [Read a game pad](#read-a-game-pad) |
| do the same without `ui`, in a window of your own | [Without `ui`](#without-ui) |
| test all this without a mouse or a pad | [Test the input](#test-the-input) |

## Lock the pointer

A locked pointer is hidden and stays where it is. Your game gets only its motion. The motion is raw, so without
the system's acceleration, where the platform has that.

This example locks the pointer with a click and then turns the camera:

```rust
if ui.pointer_lock_state() == PointerLock::Locked {
    let (dx, dy) = ui.pointer_motion();
    self.yaw += dx * self.sens;
    self.pitch = (self.pitch + dy * self.sens).clamp(-89.0, 89.0);
} else if inp.pressed & (1 << BTN_LEFT) != 0 {
    ui.pointer_lock(true); // "click to play": in the browser only a press may ask
}
```

| Call | What it does |
|---|---|
| `ui.pointer_lock(true)` | asks for the lock for the window that is being drawn, and returns the state |
| `ui.pointer_lock(false)` | lets the pointer go, and returns the state |
| `ui.pointer_lock_state()` | the state at any time |
| `ui.pointer_motion()` | the motion since the window's last pass, `(dx, dy)` as `f64`. Right and down are positive. |

Multiply the motion by your game's sensitivity in every frame.

### The states of the lock

The state is a `ui::PointerLock`, the same type as `plat::PointerLock`. Every change gives a pass.

| State | Meaning |
|---|---|
| `Off` | not locked: never asked for, or let go |
| `Pending` | asked for, but not granted yet. The window has no focus yet, the browser waits for the next press in the page, or the Wayland compositor has not confirmed it. |
| `Locked` | locked: there is no cursor, and `ui.pointer_motion()` has the motion |
| `Unsupported` | the platform cannot do it, see [below](#where-the-lock-is-not-possible) |
| `Refused` | the system said no: the browser's `pointerlockerror`, or another X11 program holds a grab |

### When the lock ends

The user can always get the pointer back. The lock ends when:

* the user presses Esc. This Esc does not reach your app as a key. In the browser Esc belongs to the browser.
* the window loses the focus, is minimized or is closed
* your app calls `ui.pointer_lock(false)`

The lock never comes back by itself. Your app asks again, best after a press ("click to play"). A request while the
window has no focus waits and takes effect when it gets the focus. Only one window holds the lock at a time.

### In the browser

A page may lock the pointer only after a press of the user. The host asks at once while the press that made your app
ask is still recent (`navigator.userActivation`). Else it asks with the next press in the canvas, and the state is
`Pending` until then.

## Read keys by their place

A game wants the keys around W, whatever the keyboard layout prints on them: W A S D on a German keyboard,
Z Q S D on a French one. So a key has a code for its place, the same on every platform:

```rust
if ui.key_code_down(plat::KC_W) {
    // forward, also with Z on a French keyboard
}
```

`ui.key_code_down` tells whether the key at this place is held. `ui.key_down(vk)` does the same for a key code of the
layout.

A canvas with `HB_KEYS` gets each down and up with `ui.key_event_take()`, see [chapter 5](05-widgets.md). The event
describes the key in several ways:

| Field of `KeyEvent` | Meaning |
|---|---|
| `code` | the place of the key as a USB HID usage: `plat::KC_W` and so on |
| `scancode` | the platform's own code. Windows has its scan code, Linux and Android their evdev code. macOS, iOS and the browser have the usage itself. |
| `vk`, `ch` | what the layout makes of the key |

### Show the keys in the settings

| Call | Result |
|---|---|
| `plat::key_label(code)` | what the current layout prints on the key, such as "Z" for `KC_W` on a French keyboard. Windows, Linux, macOS, and Android with a hardware keyboard. `None` in the browser and on iOS. |
| `plat::key_code_name(code)` | the name of the browser's `KeyboardEvent.code`, such as "KeyW" |
| `plat::key_code_from_name` | the way back from the name to the code |

> **Note:** On Android the keys of a hardware keyboard have a place. A key of the on-screen keyboard has none, its `code` is 0.

## Read a game pad

`ui.gamepads()` lists the pads that are connected now:

```rust
for p in ui.gamepads() {
    if p.went_down(plat::PAD_A) {
        self.jump();
    }
    let [x, y] = p.stick(0); // the left stick, raw: apply a dead zone (lib/game does it radially)
    self.walk(x, y);
}
```

The first call starts watching, and the pads appear in later frames. Every change gives a pass.

Each pad is a `plat::Gamepad`. The layout is the same on every platform, the "standard" mapping of the W3C Gamepad API:

| Field | Meaning |
|---|---|
| `buttons[PAD_A ..= PAD_HOME]` | the values of the buttons, 0 to 1. The triggers `PAD_LT` and `PAD_RT` are analog. |
| `pressed` | one bit per held button. A trigger counts above `PAD_TRIGGER_PRESS`. |
| `down`, `up` | the buttons that went down and up since the last batch of events. A tap between two frames is in both. |
| `axes[PAD_LX, PAD_LY, PAD_RX, PAD_RY]` | the sticks, -1 to 1. Right and down are positive. There is no dead zone. |
| `index` | the number of the pad, the same while it stays connected |
| `name` | its name |
| `style` | whose labels the buttons carry: Xbox, PlayStation, Nintendo |
| `mapped` | `false` for a browser pad without the "standard" mapping |

> **Tip:** A stick at rest jitters a little. Apply a dead zone, or use the input actions of `lib/game`. They
> take pads as sources, with a radial dead zone and a curve for looking around. Pads work there without the
> pointer lock. See [GAMECORE.md](../GAMECORE.md).

### Pads that come and go

When a pad comes or goes, your app gets `App::command(UIC_GAMEPAD, index | PADEV_CONNECT << 8)`, or the same with
`PADEV_DISCONNECT`.

Pads speak only to the app that has the focus, as the keyboard does. While none of its windows is active, every pad
reports nothing held.

### Permission

An app with a `PERMISSIONS` file needs the line `gamepad` ([PERMISSIONS.md](../PERMISSIONS.md)). Without it `ui.gamepads`
stays empty, and stderr shows `PERMDENY gamepad`. With `ask gamepad` the user is asked at the first call, and watching
starts in the frame after a yes. The pads of a test script need no permission.

## Without `ui`

A game that drives its own window, with its own swapchain, finds the same at the level of the platform:

| Call or event | Meaning |
|---|---|
| `plat::win_pointer_lock(w, on)` | asks for the lock or lets it go |
| `plat::win_pointer_lock_state(w)` | the state of the lock |
| `plat::win_raw_motion_take(w)` | takes the motion that waits |
| `E_POINTER_LOCK` | the state changed. Data 1 means locked. |
| `E_RAW_MOTION` | motion waits. There is one event until you take it. |
| `plat::pad_watch(true)` | starts watching for pads |
| `plat::pads()` | the pads. Call it once a frame, because it takes the downs and ups. |
| `E_GAMEPAD` | a pad changed, came or went |

## Test the input

In a run without a window the script plays the devices. `ui.pointer_lock(true)` locks at once.

```uis
# moves the locked pointer
motion 30 -10

# lets it go
key esc

# Z at the place of W (KC_W is usage 26), as on a French keyboard
keydown z code 26
keyup z code 26
pad connect 0 xbox Testpad
pad press 0 a
pad axis 0 lx 0.5
pad disconnect 0
```

`code N` names the place of the key as a USB HID usage, the same number on every system. The platform's own scan code would be
`scan N`. [Chapter 12](12-testing.md) describes the commands.

`apps/inputtest` shows the lock, the summed motion, the keys by place and the pads. Its `README.md` has a check list for
trying it by hand on each platform.

`plattest --test input` and `plattest --test pad` need no real input. They check the tables, the decoding of the raw
records and the pad backend of each platform.

## Differences between the platforms

### Pointer lock

| System | How the pointer is locked |
|---|---|
| Windows | Raw Input (`WM_INPUT`). The cursor is hidden and clipped to the middle of the window (`ClipCursor`). |
| Linux, Wayland | `zwp_pointer_constraints_v1.lock_pointer` and `zwp_relative_pointer_v1` |
| Linux, X11 | `XI_RawMotion` (XInput 2) and a pointer grab, confined to the window and without a cursor |
| macOS | `CGAssociateMouseAndMouseCursorPosition(false)`, the cursor hidden |
| Android | pointer capture (`View.requestPointerCapture`), with a mouse or a touchpad connected |
| Browser | `requestPointerLock` on the canvas |

On Windows and X11 the cursor is back at its old place afterwards.

### What the motion is measured in

| System | Units of `pointer_motion` |
|---|---|
| Windows | the counts of the mouse. An absolute device (remote desktop, tablet, some virtual machines) gives pixels. |
| Linux, Wayland | motion without acceleration, `dx_unaccel`. libinput gives the counts of a mouse with 1000 dpi. |
| Linux, X11 | the raw values of the device. An absolute device gives pixels. |
| macOS | `deltaX` and `deltaY` of the events: points, after the system's acceleration |
| Android | the counts of the mouse, without acceleration. A touchpad's finger counts as a mouse with 800 dpi. |
| Browser | `movementX` and `movementY`. Raw with `unadjustedMovement`, which Chrome has on Windows and macOS. Else CSS pixels after acceleration. |

### Where the lock is not possible

The state is `Unsupported` on:

* iOS
* Android while neither a mouse nor a touchpad is connected
* a Wayland compositor without `zwp_pointer_constraints_v1` or `zwp_relative_pointer_manager_v1`
* an X server without XInput 2

### Game pads

| System | Which pads work |
|---|---|
| Windows | Xbox-compatible pads, at most four. `index` is XInput's slot. |
| Linux | Xbox (xpad), PlayStation (hid-playstation, hid-sony), Nintendo, simple HID pads |
| macOS, iOS | Xbox, PlayStation, Switch Pro and MFi pads |
| Android | every pad the system has a key layout for (Xbox, PlayStation, Nintendo and many more), and other pads by Android's general layout. A joystick with numbered buttons comes with `mapped` false. |
| Browser | pads with the "standard" mapping. Others come with `mapped` false, and their buttons as the browser numbers them. |

| System | How the pads are read |
|---|---|
| Windows | XInput from `xinput1_4.dll`, else `xinput9_1_0.dll`. The guide button comes through `XInputGetStateEx`. A connected pad is polled every 4 ms, an empty slot every 250 ms. |
| Linux | evdev: the nodes `/dev/input/event*` that have the buttons of a game pad and that the user may read. inotify finds new ones. |
| macOS, iOS | GameController: the `extendedGamepad` of `GCController`, with its notifications for connect and disconnect. On iOS every change of a value comes as an event. |
| Android | the key and motion events of the view, and `InputManager` for pads that come and go. No button of a pad is a key of the app while pads are watched, and B does not go back. |
| Browser | the Gamepad API, polled by the page in every animation frame. A pad appears only after one of its buttons was pressed in the page. |

Inside a Flatpak the pads need `--device=input`, which comes from the manifest's `gamepad`. Rumble is not built.
