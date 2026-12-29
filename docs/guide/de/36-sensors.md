# 36. Sensoren und Standort: `plat::sensors`

Smartphones und Tablets wissen, wie sie gehalten werden, wo Norden ist und wo auf der Erde sie sind. `plat::sensors`
gibt deiner App diese Werte, für eine Wasserwaage, einen Kompass oder eine Karte. Das funktioniert unter Android, unter
iOS und im Browser. Unter Windows, Linux und macOS ist jeder Sensor `Unavailable`.

## Die Bewegungssensoren lesen

Diese Seite startet drei Sensoren und zeigt, wie das Gerät gehalten wird:

```rust
use plat::sensors::{self, SENSOR_GRAVITY, SENSOR_MAGNET, SENSOR_ROTATION};

// beim Öffnen der Seite (wird der Guard freigegeben, stoppen sie)
self.watch = Some(sensors::watch(SENSOR_GRAVITY | SENSOR_MAGNET | SENSOR_ROTATION));

// App::frame: die neuesten Werte
if let Some(a) = sensors::attitude() {
    let heading = match a.heading {
        Some(h) if a.absolute => format!("{h:.0}"),       // ab Norden
        _ => String::from("Kein Kompass"),
    };
    ui.text(TS_BODY, &format!("{:.1} {:.1} {heading}", a.pitch, a.roll));
} else {
    ui.text(TS_BODY, "Keine Lage");                       // kein Sensor oder noch kein Messwert
}

// App::command: UIC_SENSOR mit den Bits SENSOR_*, UIC_LOCATION mit dem Zustand: ein neuer Frame
fn command(&mut self, ui: &mut Ui, id: u32, _arg: u32) -> bool {
    if id == UIC_SENSOR || id == UIC_LOCATION {
        ui.invalidate();
        return true;
    }
    false
}
```

1. `watch` startet die Sensoren, die die Seite braucht. Sie laufen, solange du den zurückgegebenen Guard behältst.
2. `state` sagt, ob das Gerät einen Sensor hat und ob er läuft. Ein fehlender Sensor ist kein Fehler.
3. `attitude` macht aus den Messwerten Winkel. Die Himmelsrichtung kommt aus `SENSOR_ROTATION`, sonst aus der Schwerkraft und
   `SENSOR_MAGNET`. Der Browser hat keinen Magnetsensor, fordere deshalb beide an.
4. Ein neuer Messwert weckt den UI-Thread und kommt als `UIC_SENSOR` an. Du musst nie selbst nachfragen.

Ohne Guard läuft nichts. Mehrere Guards für denselben Sensor werden gezählt, und der letzte stoppt ihn.

### Die Sensoren auswählen

| Konstante | Was gemessen wird | Einheit |
|---|---|---|
| `SENSOR_ACCEL` | die Beschleunigung mit der Schwerkraft | m/s² |
| `SENSOR_GRAVITY` | nur die Schwerkraft | m/s² |
| `SENSOR_GYRO` | wie schnell sich das Gerät dreht | rad/s |
| `SENSOR_MAGNET` | das Magnetfeld | Mikrotesla |
| `SENSOR_ROTATION` | wie das Gerät im Raum gedreht ist | ein Einheitsquaternion von den Achsen des Geräts nach Osten, Norden, oben |

Die Achsen sind die des Geräts: x zeigt nach rechts über den Bildschirm, y zu seiner Oberkante, z aus ihm heraus. Liegt
das Gerät flach mit dem Bildschirm nach oben, ist die Schwerkraft z = +9,81.

### Winkel bekommen: `sensors::attitude()`

| Feld | Bedeutung |
|---|---|
| `pitch`, `roll`, `side` | die Neigung in Grad |
| `heading` | 0 bis 360 Grad, im Uhrzeigersinn ab Norden, oder ab der Richtung beim Start, wenn `absolute` falsch ist. Liegt das Gerät flach, zeigt die Oberkante dorthin, steht es aufrecht, die Rückseite. |
| `absolute` | ob die Richtung wirklich bei Norden beginnt |
| `up` | die Richtung weg von der Erde, in den Achsen des Geräts |

Die Funktion nimmt, was gerade läuft:

| Wert | Quelle, in dieser Reihenfolge |
|---|---|
| Schwerkraft | der Schwerkraftsensor, die geschätzte Drehung, der Beschleunigungssensor |
| Himmelsrichtung | die geschätzte Drehung, sonst Schwerkraft und Magnetfeld |

`sensors::attitude_of` berechnet dasselbe aus Werten, die du übergibst.

### Den rohen Messwert bekommen: `sensors::read(bit)`

| Feld | Bedeutung |
|---|---|
| `v` | x, y, z. Bei der Drehung ein Quaternion. |
| `accuracy` | 0 bis 3, von unzuverlässig bis hoch |
| `absolute` | bei der Drehung: Ihr Nullpunkt ist Norden. |

### Den Zustand prüfen: `sensors::state(bit)`

| Zustand | Bedeutung |
|---|---|
| `Off` | niemand hat den Sensor angefordert |
| `Waiting` | gestartet, noch kein Messwert |
| `Running` | Messwerte kommen an |
| `Paused` | die App ist im Hintergrund |
| `Denied` | die Datei `PERMISSIONS` oder die Frage von Safari hat ihn abgelehnt |
| `Unavailable` | das Gerät hat keinen solchen Sensor |

## Herausfinden, wo das Gerät ist

Der Standort funktioniert genauso, mit einem eigenen Guard:

```rust
// beim Klick des Benutzers: der erste Start fragt vielleicht nach der Berechtigung
self.place = Some(sensors::location_watch());

// App::frame
if let Some(fix) = sensors::location_fix() {
    ui.text(TS_BODY, &format!("{:.5} {:.5}", fix.latitude, fix.longitude));
}
```

Eine neue Position oder ein neuer Zustand kommt als `UIC_LOCATION` an.

> **Hinweis:** Rufe `location_watch` bei einer Aktion des Benutzers auf, denn beim ersten Start fragt das System
> vielleicht nach.

| Feld von `Fix` | Bedeutung |
|---|---|
| `latitude`, `longitude` | die Position in Grad |
| `accuracy`, `altitude`, `speed`, `bearing` | nur, wenn der Anbieter sie geliefert hat |
| `source` | woher die Position kommt |
| `age_ms()` | wie alt sie ist |

`sensors::location_state()` sagt dir, warum es keine Position gibt:

| Zustand | Bedeutung |
|---|---|
| `Off` | niemand hat ihn angefordert |
| `Searching` | gestartet, noch keine Position |
| `Fix` | es gibt eine Position |
| `Paused` | die App ist im Hintergrund |
| `Denied` | die Datei `PERMISSIONS` oder der Benutzer hat abgelehnt, auch wenn er die Berechtigung später zurücknimmt |
| `Disabled` | der Standort ist im System ausgeschaltet |
| `Unavailable` | es gibt keinen Standortdienst |

## Um die Berechtigungen bitten

`watch` braucht in den `PERMISSIONS` der App die Zeile `sensors`, `location_watch` braucht `location`. Mit `ask` davor entscheidet
der Benutzer, wie bei den anderen Rechten ([PERMISSIONS.md](../../PERMISSIONS.md)). Ohne die Zeile ist der Zustand `Denied`, und
auf stderr steht `PERMDENY sensors` oder `PERMDENY location`.

Hat der Benutzer eine `ask`-Zeile beantwortet (`UIC_PERMISSION`), dann starte den Guard neu.

## Was im Hintergrund passiert

Die Bibliothek stoppt alles, solange die App im Hintergrund ist, und startet es wieder, wenn sie zurück ist. Das ist
`UIC_SUSPEND` mit 2: ein verborgener Tab oder `onStop` unter Android.

## Seiten mit Sensoren testen

Ein Skript kann mit `sensor ...` und `location ...` Messwerte liefern. So testest du eine solche Seite auf jedem Computer
([Kapitel 12](12-testing.md)).

| Test | Was er prüft |
|---|---|
| `level.uis`, `attitude.uis`, `compass.uis`, `gps.uis` | die Seiten der Galerie, mit einem Skript |
| `sensors_web.mjs` | den Browser, über Playwright: Geolokalisierung, die virtuellen Sensoren von Chromium, ausgelöste Ereignisse |
| `android_sensors.py` | einen Emulator oder ein echtes Smartphone |
| `android_back.py` | Zurück als Taste und als Geste, auch mit offener Tastatur, und das Fenster in Tabletgrößen |
| `plattest --test sensors` | die Berechnungen, ohne Hardware |

Alle außer der letzten Zeile liegen in `apps/androidGallery/tests/`.

## Die Zurück-Taste von Android behandeln

Unter Android macht `plat::back_trap(on)` aus der Zurück-Taste ein Esc für die App. Eine Seite kann dann bei `UIC_ESCAPE`
zurückgehen. Die Zurück-Geste vom Bildschirmrand macht dasselbe. Schalte das nur ein, solange deine App etwas hat, zu dem
sie zurückgehen kann. Ist es aus, behandelt das System Zurück selbst und zeigt seine Vorschau auf das, was hinter deiner App
liegt. `ui.quit()` beendet dort die Activity und ihren Prozess (`plat::app_finish`), und der nächste Start ist eine
neue Laufzeit.

Eine App mit eigenem `android/AndroidManifest.xml` setzt `android:enableOnBackInvokedCallback="true"` an `<application>`.
Android 13 bis 15 behandeln Zurück dann wie Android 16. Ohne die Zeile geht Zurück dort weiterhin, nur die Vorschau fehlt.

Den Finger beschreibt [Kapitel 37](37-touch.md).

## Unterschiede zwischen den Plattformen

### Bewegungssensoren

| System | Wie es gemacht wird |
|---|---|
| Android | `SensorManager` mit etwa 30 Hz, alle fünf Sensoren. Fehlt der Rotationsvektor, kommt der Game-Rotationsvektor zum Einsatz, der kein Norden kennt. |
| Browser | `devicemotion` und `deviceorientation`, kein Magnetfeld. Die Drehung ist absolut mit `deviceorientationabsolute` oder `webkitCompassHeading` von Safari. |
| iOS | Core Motion mit 30 Hz. Mit einem Magnetometer ist die Drehung absolut. |
| Windows, Linux, macOS | `Unavailable`. [ROADMAP_2026.md](../../ROADMAP_2026.md) §1 sagt, was eine native Version nutzen würde. |

Im Browser gilt:

* `requestPermission` von Safari wird bei dem Klick gefragt, der den Sensor gestartet hat. Verlangt Safari eine eigene
  Geste, fragt das nächste Antippen.
* Ein Sensor, der nach 1,5 s nichts geliefert hat, ist `Unavailable`, bis ein Ereignis etwas anderes sagt.
* iOS meldet die Beschleunigung mit umgekehrtem Vorzeichen, und das wird korrigiert. Auf einem iPhone ist das noch nicht
  gelaufen.

### Standort

| System | Wie es gemacht wird |
|---|---|
| Android | `LocationManager` mit den Anbietern GPS und Netzwerk, ohne Google Play-Dienste |
| Browser | `navigator.geolocation.watchPosition`. Braucht einen sicheren Kontext wie https. |
| iOS | Core Location, beim ersten Start wird gefragt |
| Windows, Linux, macOS | `Unavailable` |

Unter Android braucht das Manifest der App `ACCESS_FINE_LOCATION` und `ACCESS_COARSE_LOCATION`. Beim ersten Start wird der
Benutzer gefragt. Bei „ungefähr“ wird nur der Anbieter Netzwerk benutzt. Eine zurückgenommene Berechtigung zeigt sich als
`Denied`, wenn die App wieder da ist.

Im Browser folgt die Bibliothek dem Änderungsereignis der Berechtigung. Nimmt der Benutzer sie zurück, siehst du
`Denied`. Gibt er sie wieder, läuft der Standort weiter.

Der Code steht in [`android/GallerySensors.java`](../../../android/GallerySensors.java) und
[`web/sensors.js`](../../../web/sensors.js).
