# 36. Sensors and location: `plat::sensors`

Phones and tablets know how they are held, where north is and where on earth they are. `plat::sensors` gives your app
these values, for a spirit level, a compass or a map. It works on Android, on iOS and in the browser. On Windows, Linux
and macOS every sensor is `Unavailable`.

## Read the motion sensors

This page starts two sensors and shows how the device is held:

```rust
use plat::sensors::{self, SENSOR_GRAVITY, SENSOR_MAGNET, SENSOR_ROTATION};

// on opening the page (dropping the guard stops them)
self.watch = Some(sensors::watch(SENSOR_GRAVITY | SENSOR_MAGNET | SENSOR_ROTATION));

// App::frame: the latest values
if let Some(a) = sensors::attitude() {
    let heading = match a.heading {
        Some(h) if a.absolute => format!("{h:.0}"),       // from north
        _ => String::from("Kein Kompass"),
    };
    ui.text(TS_BODY, &format!("{:.1} {:.1} {heading}", a.pitch, a.roll));
} else {
    ui.text(TS_BODY, "Keine Lage");                       // no sensor, or no reading yet
}

// App::command: UIC_SENSOR with the SENSOR_* bits, UIC_LOCATION with the state: a new frame
fn command(&mut self, ui: &mut Ui, id: u32, _arg: u32) -> bool {
    if id == UIC_SENSOR || id == UIC_LOCATION {
        ui.invalidate();
        return true;
    }
    false
}
```

1. `watch` starts the sensors that the page needs. They run as long as you keep the returned guard.
2. `state` tells whether the device has a sensor and whether it runs. A missing sensor is no error.
3. `attitude` turns the readings into angles. The heading comes from `SENSOR_ROTATION`, or else from gravity and
   `SENSOR_MAGNET`. The browser has no magnetic sensor, so ask for both.
4. A new reading wakes the UI thread and arrives as `UIC_SENSOR`. You never have to poll.

Nothing runs without a guard. Several guards for the same sensor are counted, and the last one stops it.

### Choose the sensors

| Constant | What it measures | Unit |
|---|---|---|
| `SENSOR_ACCEL` | acceleration, gravity included | m/s² |
| `SENSOR_GRAVITY` | gravity alone | m/s² |
| `SENSOR_GYRO` | how fast the device turns | rad/s |
| `SENSOR_MAGNET` | the magnetic field | microtesla |
| `SENSOR_ROTATION` | how the device is turned in the room | a unit quaternion from the device's axes to east, north, up |

The axes are those of the device: x points to the right of the screen, y to its top, z out of it. When the device
lies flat with the screen up, gravity is z = +9.81.

### Get angles: `sensors::attitude()`

| Field | Meaning |
|---|---|
| `pitch`, `roll`, `side` | the tilt in degrees |
| `heading` | 0 to 360 degrees, clockwise from north, or from where the device pointed at the start when `absolute` is false. It is where the top points when the device lies flat, and where the back points when it is upright. |
| `absolute` | whether the heading really starts at north |
| `up` | the direction away from the earth, in the device's axes |

The function uses what runs:

| Value | Source, in this order |
|---|---|
| gravity | the gravity sensor, the rotation estimate, the accelerometer |
| heading | the rotation estimate, otherwise gravity and the magnetic field |

`sensors::attitude_of` computes the same from values you give it.

### Get the raw reading: `sensors::read(bit)`

| Field | Meaning |
|---|---|
| `v` | x, y, z. For the rotation a quaternion. |
| `accuracy` | 0 to 3, from unreliable to high |
| `absolute` | for the rotation: its zero is north |

### Check the state: `sensors::state(bit)`

| State | Meaning |
|---|---|
| `Off` | nobody asked for the sensor |
| `Waiting` | started, no reading yet |
| `Running` | readings arrive |
| `Paused` | the app is in the background |
| `Denied` | the `PERMISSIONS` file or Safari's question refused it |
| `Unavailable` | the device has no such sensor |

## Find out where the device is

The location works the same way, with a guard of its own:

```rust
// from the user's click: the first start may ask for the permission
self.place = Some(sensors::location_watch());

// App::frame
if let Some(fix) = sensors::location_fix() {
    ui.text(TS_BODY, &format!("{:.5} {:.5}", fix.latitude, fix.longitude));
}
```

A new position or a new state arrives as `UIC_LOCATION`.

> **Note:** Call `location_watch` from a user action, because the system may ask the user at the first start.

| Field of `Fix` | Meaning |
|---|---|
| `latitude`, `longitude` | the position in degrees |
| `accuracy`, `altitude`, `speed`, `bearing` | only when the provider gave them |
| `source` | where the position comes from |
| `age_ms()` | how old it is |

`sensors::location_state()` tells you why there is no position:

| State | Meaning |
|---|---|
| `Off` | nobody asked for it |
| `Searching` | started, no position yet |
| `Fix` | there is a position |
| `Paused` | the app is in the background |
| `Denied` | the `PERMISSIONS` file or the user refused, also when the user takes the permission back later |
| `Disabled` | location is switched off in the system |
| `Unavailable` | there is no location service |

## Ask for the permissions

`watch` needs the line `sensors` in the app's `PERMISSIONS`, `location_watch` needs `location`. With `ask` in front the user
decides, as for the other rights ([PERMISSIONS.md](../PERMISSIONS.md)). Without the line the state is `Denied`, and stderr
shows `PERMDENY sensors` or `PERMDENY location`.

After the user answered an `ask` line (`UIC_PERMISSION`), start the guard again.

## What happens in the background

The library stops everything while the app is in the background, and starts it again when the app is back. That is
`UIC_SUSPEND` with 2: a hidden tab, or Android's `onStop`.

## Test pages with sensors

A script can feed readings with `sensor ...` and `location ...`, so you can test such a page on any computer
([chapter 12](12-testing.md)).

| Test | What it checks |
|---|---|
| `level.uis`, `attitude.uis`, `compass.uis`, `gps.uis` | the gallery's pages, with a script |
| `sensors_web.mjs` | the browser, through Playwright: geolocation, Chromium's virtual sensors, dispatched events |
| `android_sensors.py` | an emulator or a real phone |
| `android_back.py` | Back as a key and as a gesture, with the keyboard open, and the window in tablet sizes |
| `plattest --test sensors` | the arithmetic, without hardware |

All but the last row are in `apps/androidGallery/tests/`.

## Handle Android's back key

On Android `plat::back_trap(on)` turns the back key into an Esc for the app. A page can then go back on `UIC_ESCAPE`.
The back gesture from the edge of the screen does the same. Turn the trap on only while your app has something to go back to.
While it is off, the system handles Back itself and shows its preview of what lies behind your app.
`ui.quit()` ends the activity and its process there (`plat::app_finish`), and the next start is a new runtime.

An app with its own `android/AndroidManifest.xml` sets `android:enableOnBackInvokedCallback="true"` on `<application>`.
Android 13 to 15 then treat Back as Android 16 does. Without the line Back still works there, only the preview is missing.

The finger is described in [chapter 37](37-touch.md).

## Differences between the platforms

### Motion sensors

| System | How it is done |
|---|---|
| Android | `SensorManager` at about 30 Hz, all five sensors. Without a rotation vector the game rotation vector is used, which has no north. |
| Browser | `devicemotion` and `deviceorientation`, no magnetic field. The rotation is absolute with `deviceorientationabsolute` or Safari's `webkitCompassHeading`. |
| iOS | Core Motion at 30 Hz. With a magnetometer the rotation is absolute. |
| Windows, Linux, macOS | `Unavailable`. [ROADMAP_2026.md](../ROADMAP_2026.md) §1 says what a native version would use. |

In the browser:

* Safari's `requestPermission` is asked from the click that started the sensor. When Safari wants a gesture of its own,
  the next tap asks.
* A sensor that gave nothing after 1.5 s is `Unavailable` until an event says otherwise.
* iOS reports the acceleration with the opposite sign, and this is corrected. It has not run on an iPhone yet.

### Location

| System | How it is done |
|---|---|
| Android | `LocationManager` with the GPS and network providers, no Google Play services |
| Browser | `navigator.geolocation.watchPosition`. Needs a secure context, such as https. |
| iOS | Core Location, asked at the first start |
| Windows, Linux, macOS | `Unavailable` |

On Android the app's manifest needs `ACCESS_FINE_LOCATION` and `ACCESS_COARSE_LOCATION`. The user is asked at the first
start. With "approximate" only the network provider is used. A permission that was taken back shows as `Denied` when the
app is back.

In the browser the library follows the permission's change event. When the user takes it back you see `Denied`, and
when the user gives it again the location runs on.

The code is in [`android/GallerySensors.java`](../../android/GallerySensors.java) and
[`web/sensors.js`](../../web/sensors.js).
