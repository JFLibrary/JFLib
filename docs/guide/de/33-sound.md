# 33. Ton: Streams, kurze Töne, Systemtöne, Mikrofon

Eine App kann einen Klick oder einen Gong abspielen, selbst Musik oder einen Ton erzeugen und das Mikrofon hören. Das
alles macht ein Modul, unter Windows, Linux, macOS, iOS, Android und im Browser:
[`plat::audio`](../../../lib/plat/audio.rs). Du brauchst dieses Kapitel, sobald deine App einen Ton ausgeben oder
aufnehmen soll.

| Du möchtest | Lies |
|---|---|
| eine Tondatei oder einen kurzen Effekt abspielen | [Einen kurzen Ton abspielen](#einen-kurzen-ton-abspielen) |
| den Ton des Systems für eine Warnung oder Frage abspielen | [Den Systemton zu einem Ereignis abspielen](#den-systemton-zu-einem-ereignis-abspielen) |
| selbst Ton erzeugen: Synthesizer, Decoder, Musik | [Einen Stream abspielen](#einen-stream-abspielen) |
| die Töne einer App erlauben oder abschalten | [Berechtigungen](#berechtigungen), [Töne ausschalten](#töne-ausschalten) |
| eine App mit Ton testen | [Ton testen](#ton-testen) |
| Sprache aufnehmen oder einen Pegel anzeigen | [Das Mikrofon](#das-mikrofon) |
| mehrere Leute miteinander reden lassen | [Sprachchat](#sprachchat) |

## Einen kurzen Ton abspielen

Ein Aufruf spielt eine Datei in WAV oder Ogg Vorbis einmal ab. Der Pfad geht durch das VFS, das virtuelle Dateisystem
von JFLib. Deshalb klappt es auch mit einer Datei, die in der App steckt:

```rust
use plat::audio::{self, Config, Stream};

audio::play_file("app://klick.wav")?;             // WAV oder Ogg Vorbis durch das VFS
```

`play_file` dekodiert die Datei bei jedem Aufruf. Einen Ton, den du oft spielst, lädst du einmal und behältst ihn:

```rust
let chime = audio::Sound::load("app://glocke.oga")?;   // behalten und oft spielen
let v = audio::play(&chime)?;                     // v.stop(), v.playing(), v.set_volume(0.3)
```

`play` gibt eine `Voice` zurück. Sie steht für diese eine Wiedergabe: Du beendest den Ton damit, fragst, ob er noch
läuft, oder stellst seine Lautstärke von 0 bis 1 ein. Du darfst die `Voice` sofort verwerfen, der Ton läuft dann
trotzdem bis zum Ende.

Mehrere Töne können gleichzeitig laufen, `play` [mischt sie](#der-mischer-hinter-play).

### Woher ein `Sound` kommt

| Aufruf | Ergebnis |
|---|---|
| `Sound::load(path)` | eine Datei durch das VFS, WAV oder Ogg Vorbis |
| `Sound::decode(bytes)` | eine Datei im Speicher. Welches der beiden Formate es ist, zeigen ihre ersten Bytes. |
| `Sound::wav(bytes)` | eine RIFF-WAVE-Datei im Speicher |
| `Sound::ogg(bytes)` | eine Ogg-Vorbis-Datei im Speicher |
| `Sound::tone(freq, ms)` | ein Sinus mit dieser Frequenz und Länge |

`to_wav()` macht das Umgekehrte und schreibt einen `Sound` als WAV-Datei mit 16-Bit-PCM.

| Format | Was gelesen wird |
|---|---|
| WAV | PCM mit 8, 16, 24 oder 32 Bit und Float mit 32 oder 64 Bit, auch in der erweiterten Form (extensible) |
| Ogg Vorbis | Floor 1, Residues 0, 1 und 2, Coupling. Das Ergebnis stimmt mit libvorbis auf 5e-5 überein. |

> **Hinweis:** Ein `Sound` hält alles dekodiert im Speicher, höchstens 10 Minuten. Eine Ogg-Vorbis-Datei darf nicht mehr
> Samples haben als 10 Minuten Stereo mit 48 kHz, bei 5.1 sind das etwa 3 Minuten. Musik gehört in einen
> [Stream](#einen-stream-abspielen).

## Den Systemton zu einem Ereignis abspielen

Für Warnungen und Fragen hat der Benutzer Töne im Soundschema oder Sound-Theme des Systems gewählt. `ui.beep`
spielt den Ton zu einem Ereignis, `ui.dialog_sound` den zu einem Dialog. Beide stehen in
[`ui/sound.rs`](../../../lib/ui/sound.rs).

```rust
ui.beep(audio::SOUND_WARNING);
if ui.dialog_begin(ID_ASK, "Datei überschreiben?", &open) {
    ui.dialog_sound(audio::SOUND_QUESTION);       // einmal, beim Öffnen
    // ...
}
```

Du darfst `dialog_sound` in jedem Durchlauf aufrufen: Der Ton kommt einmal, wenn der Dialog aufgegangen ist. Er
kommt außerdem nur dort, wo auch die Meldungsfenster des Systems einen Ton haben. Das ist unter Windows und auf
Linux-Desktops so, nicht unter macOS, iOS und Android und nicht im Browser. `audio::dialog_sounds()` sagt dir, was für das
aktuelle System gilt.

Ohne `Ui` rufst du `plat::audio::sound(kind)` auf. Das sind die Arten und die Namen dahinter:

| Art | Soundschema von Windows | freedesktop-Sound-Theme (Linux) |
|---|---|---|
| `SOUND_DEFAULT` | `.Default` | `bell` |
| `SOUND_INFO` | `SystemAsterisk` | `dialog-information` |
| `SOUND_WARNING` | `SystemExclamation` | `dialog-warning` |
| `SOUND_ERROR` | `SystemHand` | `dialog-error` |
| `SOUND_QUESTION` | `SystemQuestion` | `dialog-question` |
| `SOUND_NOTIFY` | `Notification.Default` | `message-new-instant` |

Den Rest findest du unter [Systemtöne auf jedem System](#systemtöne-auf-jedem-system), auch für die Systeme ohne solche
Namen.

## Einen Stream abspielen

Ein Stream spielt Samples, die deine App erzeugt, während er läuft. Samples sind `f32` von -1 bis 1. Sie liegen
verschränkt: ein Wert pro Kanal, dann der nächste Frame. Es gibt zwei Arten, einen Stream zu füllen:

| So öffnest du ihn | So arbeitet er | Gut für |
|---|---|---|
| `Stream::open_fill` | der Stream ruft deine Closure auf, wenn er Samples braucht | Synthesizer, Tongenerator, kurze Verzögerung |
| `Stream::open` | deine App schreibt Samples, wenn sie welche hat | Decoder, Timer in der Oberfläche |

### Ein Stream, der seine Samples abholt

Dieses Beispiel spielt einen Sinus mit 440 Hz:

```rust
let cfg = Config { rate: 48_000, channels: 2, latency_ms: 30, name: "Ton" };
let mut phase = 0.0f64;
let tone = Stream::open_fill(&cfg, move |buf: &mut [f32]| {
    for frame in buf.chunks_exact_mut(2) {
        let s = (0.2 * rt::x87::sin(phase)) as f32;  // (eine Tabelle ist billiger)
        frame[0] = s;
        frame[1] = s;
        phase += core::f64::consts::TAU * 440.0 / 48_000.0;
    }
    true                                          // false: das war der letzte Puffer
})?;
```

Die Felder von `Config`:

| Feld | Bedeutung | `Config::new(rate, channels)` setzt |
|---|---|---|
| `rate` | Frames pro Sekunde, 8000 bis 192000 | deinen Wert |
| `channels` | 1 bis 8, in der Reihenfolge von WAVE-Dateien | deinen Wert |
| `latency_ms` | die angestrebte Verzögerung, 10 bis 1000 ms, siehe [Latenz](#latenz) | 40 |
| `name` | der Name des Streams im Mischpult des Systems | `""`, den Namen der App |

Ein Kanal ist mono, zwei sind links und rechts, sechs sind 5.1 als FL FR FC LFE BL BR.

> **Achtung:** Die Closure darf nicht blockieren: keine Locks, keine Dateien, kein Warten. Unter Windows, Linux, macOS,
> iOS und Android läuft sie auf dem Audio-Thread, im Browser in der Pumpe des Workers, alle 10 ms.

### Ein Stream, in den du schreibst

```rust
let mut s = Stream::open(&Config::new(44_100, 2))?;   // 40 ms, der Name der App

// von einem Timer aus, bis alles geschrieben ist (pos beginnt bei 0)
let n = s.write(&samples[pos..]);                 // so viele ganze Frames; vorher s.writable()
pos += n * 2;                                     // zwei Kanäle: zwei Samples pro Frame
if pos == samples.len() { s.finish(); }           // State::Ended, sobald der Ring gespielt ist
```

Der Stream hat einen Ring. Das ist ein Puffer, den deine App füllt und den der Audio-Thread leert.

`write` blockiert nie. Es nimmt so viele ganze Frames, wie hineinpassen, und gibt ihre Zahl zurück. Den Rest
hebst du für das nächste Mal auf. Mit `writable()` erfährst du vorher, wie viele das sind. `write_i16` macht dasselbe mit
16-Bit-Samples und rechnet sie um.

Ein Stream, dem die Samples ausgehen, spielt Stille und zählt einen Aussetzer, siehe `underruns()`. Nach
`finish()` gilt ein leerer Ring nicht als Aussetzer.

### Lautstärke, Pause und Stopp

Diese Aufrufe gelten für beide Arten von Streams:

```rust
tone.set_volume(0.5);                             // gleitet über einen Puffer, kein Knacken
tone.pause(); tone.start();                       // die wartenden Frames bleiben in der Pause erhalten
drop(tone);                                       // schließt den Stream des Geräts
```

`stop()` leert den Ring und den Puffer des Geräts, `start()` spielt danach wieder.

### Latenz

Die Latenz ist die Zeit zwischen dem Schreiben eines Samples und dem Moment, in dem man es hört. Du stellst sie
mit `Config::latency_ms` ein. Sie verteilt sich auf zwei Stellen:

| Art des Streams | Puffer des Geräts | Ring |
|---|---|---|
| `Stream::open` | die Hälfte, zwischen 10 und 100 ms | der Rest |
| `Stream::open_fill` | alles, höchstens 200 ms | gibt es nicht |

Welcher Wert passt, hängt davon ab, wer den Stream füllt:

* Eine App, die aus Timern der Oberfläche schreibt, also in Frames von 16 ms, braucht 50 ms oder mehr.
* Ein Stream mit Closure kommt auf 20 ms herunter.
* Gib im Browser einer App mehr, deren Frames lange rechnen. So ein Frame hält die Pumpe auf.

`latency_ms()` misst sie: was gerade wartet, plus die eigene Latenz des Geräts. Die ist bei WASAPI die
Stream-Latenz und bei PulseAudio die Sink-Latenz. Bei Core Audio sind es die Geräte-Latenz und der Safety Offset, im
Browser die Basis- und die Ausgabe-Latenz des AudioContext. `played()` zählt die Frames, die bisher zu hören waren.

### Zustände eines Streams

`state()` sagt, was ein Stream gerade tut:

| Zustand | Bedeutung |
|---|---|
| `Starting` | das Gerät wird geöffnet. Im Browser hat der Host noch nicht geantwortet. |
| `Playing` | er spielt |
| `Paused` | nach `pause()` |
| `Stopped` | nach `stop()`: Der Ring und der Puffer des Geräts sind leer. |
| `Ended` | nach `finish()` oder nach einer Closure, die `false` gab. Der Stream des Geräts hält an. `start()` oder ein weiteres `write` spielt wieder. |
| `Blocked` | der Browser wartet auf eine Aktion des Benutzers, siehe [Ton im Browser](#ton-im-browser) |
| `Lost` | das Gerät ist weg und es gibt kein anderes. Der Stream spielt weiter, sobald eins auftaucht. |

### Wenn es keinen Ton gibt

Ohne Gerät oder Sound-Dienst gibt `Stream::open` den Fehler `AudioError::Unavailable`. Mit `audio::available()` fragst
du vorher. Fehlt der App die Berechtigung, ist der Fehler `AudioError::Denied`. Davon handelt der nächste Abschnitt.

## Berechtigungen

Eine App mit einem `PERMISSIONS`-Manifest braucht für jeden Ton die Zeile `audio.output`
([PERMISSIONS.md](../../PERMISSIONS.md)). Trag sie nur ein, wenn deine App Töne abspielt. Ohne die Zeile passiert das:

| Aufruf | Ergebnis ohne `audio.output` |
|---|---|
| `Stream::open`, `open_fill`, `play`, `play_file` | `AudioError::Denied` |
| `sound()`, `ui.beep` | `false`. Ein Skript sieht `expect sound none`. |
| `ui.dialog_sound` | bleibt still, ohne Frage und ohne Vermerk. Das gilt auch bei `ask audio.output`, bis die Zeile erlaubt ist. |
| `available()` | `false` |
| stderr | zeigt einmal `PERMDENY audio.output` |

Das braucht ein Paket, damit der Ton klappt:

| Paket | Was es braucht |
|---|---|
| Flatpak | `--socket=pulseaudio`, ein Socket für Wiedergabe und Aufnahme. `tools/package.py` trägt ihn nur mit `audio.output` oder `audio.input` ein. |
| MSIX, das Setup, .deb, .rpm, AppImage, Android | nichts, um Töne abzuspielen |

## Töne ausschalten

Diese Schalter machen `ui.beep` und `ui.dialog_sound` stumm:

| Schalter | Wer ihn setzt |
|---|---|
| `ui.set_sounds(false)` | deine App, zum Beispiel über eine Einstellung |
| `jfgui_SOUNDS=0` | eine Umgebungsvariable, für einen Lauf |
| das Schema „Keine Sounds“ | der Benutzer, unter Windows |
| `event-sounds` | der Benutzer, unter Linux. Gilt auch für `plat::audio::sound`. |
| die Lautstärke des Systems | der Benutzer, unter Android |
| die Warnton-Lautstärke | der Benutzer, unter macOS. Gilt auch für `plat::audio::sound`. |
| der Stummschalter | der Benutzer, auf einem iPhone. Gilt auch für Streams und `play`, außer solange ein Mikrofon offen ist. |

Unter Linux haben zwei Variablen Vorrang vor dem, was der Desktop sagt:

| Variable | Bedeutung |
|---|---|
| `jfgui_SOUND_THEME` | der Name des Sound-Themes |
| `jfgui_EVENT_SOUNDS=0`, `jfgui_EVENT_SOUNDS=1` | Ereignistöne aus oder an |

## Ton testen

In einem Lauf ohne Fenster spielen `ui.beep` und `ui.dialog_sound` nichts ab. Stattdessen prüft ein Skript, welchen
Ton die App verlangt hat:

```syntax
expect sound KIND|none
```

`KIND` ist der letzte Ton, den einer der beiden Aufrufe seit der letzten Prüfung verlangt hat. Die Namen stehen in
[Kapitel 12](12-testing.md).

`jfgui_AUDIO_DRYRUN=1` oder `audio::set_dry_run` wirkt genauso auf `plat::audio::sound`. Die App gibt dann
`sound: NAME` aus, statt zu spielen, und eine Aufnahme hört Stille statt des Mikrofons.

> **Hinweis:** Streams, `play` und `play_file` benutzen auch in einem Skript die echte Ausgabe. So ein Skript braucht
> die Zeile `#!lock audio`.

### Die Tests der Bibliothek

`apps/audiotest` ist die Demo: ein Tongenerator, der Gong als WAV und Ogg Vorbis, die Systemtöne und ein Dialog
mit seinem Ton. Dort liegen auch die Tests mit echter Ausgabe:

| Test | Was er prüft |
|---|---|
| `--test play` | Streams beider Arten, Pause und Stopp, Lautstärke, ein Gerätewechsel, der Mischer. Unter Windows muss das WASAPI-Loopback die Töne mit ihrer Frequenz hören. |
| `--test sounds` | die Systemtöne |
| `--test pulse` | Linux: Der Server führt den Stream auf, hält ihn an (cork) und meldet seine Latenz. Auch mit dem Server von WSLg. |
| `--test silent` | das echte Gerät nur mit Stille, siehe unten |
| `--test hear` | von Hand: Das echte Mikrofon hört die eigenen Töne des Geräts, `play` und einen Systemton mit ihrer Frequenz. Ein Stream läuft weiter, während das Mikrofon aufgeht und schließt. |
| `--test listen` | von Hand: Das Mikrofon zeigt die Pegel der Töne, die `--test play` auf einem anderen Rechner daneben spielt |
| `tests/audio_web.mjs` | Chromium und Firefox: Ein AnalyserNode hört den Ton durch den Ring und durch gesendete Puffer, und der Zustand ist `Blocked` bis zum ersten Klick |
| `tests/android_audio.py` | ein Emulator: audioserver spielt den AAudio-Track der App, und der Selbsttest läuft durch |

`--test silent` schickt nur Nullen und stellt jede Lautstärke auf 0. So läuft er auch auf Rechnern, in deren Raum
ein Lautsprecher steht. Er arbeitet unter Windows, Linux, macOS, auf einem iPhone und im iOS-Simulator und
prüft:

* wie oft und wie viel das Gerät abholt, mit den Zeiten
* das Ende, nach dem das Gerät nichts mehr verlangt
* Pause, Start, Stopp und einen Gerätewechsel
* den Mischer, der nach 2 s schließt und wieder aufgeht

`plattest --test audio` braucht kein Gerät. Er deckt WAV-Formate und kaputte Dateien ab, den Ring, den Resampler,
Ogg-Vorbis-Dateien im Vergleich mit ihrem Sinus, das Protokoll von PulseAudio und das Sound-Theme.

## Unterschiede zwischen den Plattformen

### Wie ein Stream auf jedem System spielt

| System | Schnittstelle | Einzelheiten |
|---|---|---|
| Windows | WASAPI im Shared Mode, ereignisgesteuert | ein Thread pro Stream in der MMCSS-Klasse „Audio“, f32 mit `AUTOCONVERTPCM` |
| Linux | das native Protokoll von PulseAudio über dessen Unix-Socket | eine Verbindung und ein Thread pro Stream, das Cookie zur Anmeldung |
| Browser | WebAudio, ein AudioWorklet pro Stream | [`web/audio.js`](../../../web/audio.js), siehe [Ton im Browser](#ton-im-browser) |
| Android | AAudio, shared, mit niedriger Latenz | durch den Host in [`android/audio.c`](../../../android/audio.c). Dessen Callback rendert. |
| macOS | die Output Unit von Core Audio (AUHAL) auf dem Standard-Ausgabegerät | [`apple_audio.rs`](../../../lib/plat/apple_audio.rs), siehe [Core Audio unter macOS und iOS](#core-audio-unter-macos-und-ios) |
| iOS | dieselbe Unit als RemoteIO | dieselbe Datei |

Der Socket unter Linux ist `$PULSE_SERVER` oder `$XDG_RUNTIME_DIR/pulse/native`. Dahinter steckt auf aktuellen
Desktops pipewire-pulse, sonst PulseAudio oder der Server von WSLg.

### Wenn das Ausgabegerät wechselt

Ein Stream folgt dem Standardgerät des Systems. `device()` gibt dessen Namen, `device_changes()` zählt die Wechsel.

| System | Was passiert |
|---|---|
| Windows | `IMMNotificationClient` meldet ein neues Standardgerät oder ein abgezogenes. Der Stream wird dort neu geöffnet. `device()` ist der Anzeigename. |
| Linux | der Server zieht den Stream selbst auf den neuen Standard-Sink um. `device()` ist der Name des Sinks. Ist der Server weg, ist der Zustand `Lost`, und der Stream verbindet sich jede Sekunde neu. Ein Server, der hängt, zählt als keiner: `open` gibt nach etwa einer Sekunde auf. |
| Browser | der Browser folgt selbst der Ausgabe des Systems |
| Android | wird das Gerät getrennt, öffnet sich der Stream auf dem neuen Standardgerät neu |
| macOS | ein Listener auf dem Standard-Ausgabegerät öffnet jeden Stream auf dem neuen Gerät. `device()` ist dessen Name, etwa „Mac mini-Lautsprecher“. Ohne Gerät ist der Zustand `Lost`, jede Sekunde kommt ein neuer Versuch. |
| iOS | das System leitet die Ausgabe selbst. `device()` ist der Name des Wegs, etwa „Speaker“. |

### Systemtöne auf jedem System

| System | Woher der Ton kommt |
|---|---|
| Windows | `PlaySound` mit den Namen des Soundschemas |
| Linux | das freedesktop-Sound-Theme als `.oga`, `.ogg` oder `.wav`. `Inherits=` und `.disabled` werden beachtet. Ohne Datei: ein erzeugter Ton. |
| Browser | erzeugte Töne |
| Android | der Benachrichtigungston für `SOUND_NOTIFY`, sonst Pieptöne von `ToneGenerator` auf dem System-Stream |
| macOS | der Warnton, den der Benutzer gewählt hat, für jede Art: Andere Ereignistöne hat macOS nicht. Bei Warnton-Lautstärke 0 gibt `sound()` `false`. |
| iOS | erzeugte Töne, denn iOS bietet einer App keine Ereignistöne an. Der Stummschalter schaltet sie aus. |

Unter Linux kommen der Name des Themes und der Schalter für Ereignistöne aus `org.gnome.desktop.sound`, durch das
Einstellungsportal.

### Ton im Browser

Ein Browser hält einen AudioContext an, bis der Benutzer auf der Seite geklickt oder getippt hat. Ein Stream, den du
vorher öffnest, zeigt `State::Blocked`. Der Host wartet auf Zeiger- und Tastenereignisse, und das erste setzt den
Ton in Gang.

Das Worklet bekommt seine Samples aus einem Ring in einem SharedArrayBuffer, wenn die Seite cross-origin isolated ist.
Auf anderen Seiten bekommt es gesendete Puffer.

Tabs im Hintergrund bremsen die Timer des Workers weniger als die der Seite. Ein Test findet den Context und die
Nodes in `window.jfguiAudio`, das sich nur lesen lässt.

### Core Audio unter macOS und iOS

* Die Unit nimmt f32 mit Rate und Kanälen des Streams und rechnet sie auf die des Geräts um.
* Ihr Render-Callback rendert die Samples. Der IO-Puffer ist so lang wie der Anteil des Geräts an der Latenz.
* Unter macOS startet, pausiert und stoppt ein Thread pro Stream die Unit.
* Unter iOS hat die Audio-Session der App die Kategorie Ambient. Sie mischt sich mit dem Ton anderer Apps und folgt
  dem Stummschalter. Aktiv wird sie, wenn ein Stream aufgeht.
* Unter iOS wird eine Unit, die ihren Callback nicht mehr aufruft, nach 1,5 s neu gestartet.

## Wie es innen arbeitet

### Ein Modell: der Ring

Ein Stream hat einen Ring, in den die App schreibt und den der Audio-Thread der Plattform leert. `open_fill` ist
derselbe Stream ohne Ring. Seine Closure läuft auf diesem Thread, auf Apples Systemen ist das der Echtzeit-IO-Thread
von Core Audio.

Für dieses Modell gibt es zwei Gründe:

* Der Ton im Browser läuft in einem AudioWorklet. Es kann die WASM-Instanz der App nicht aufrufen und muss darum
  ohnehin aus einem Puffer gespeist werden.
* Der Ring hält den Code der App vom Echtzeit-Thread fern: ihre Speicheranforderungen, ihre Locks und den Takt der
  Oberfläche.

### Rate und Kanäle

Die Geräteseite bekommt immer f32 mit Rate und Kanälen des Streams. Wo nötig, rechnet das System beides um. Im
Browser rechnet JFLib selbst auf die Rate des Context um, mit einem gefensterten Sinc-Filter.

### Der Mischer hinter `play`

`play` mischt alle Töne in einen Stream mit 48 kHz Stereo. Jeder Ton wird beim Abspielen auf 48 kHz umgerechnet. Der
Stream öffnet sich mit dem ersten Ton und endet nach 2 s Stille, denn ein offener Stream ohne Ton würde den Computer
wach halten.

### Was noch fehlt

* Unterbrechungen der Audio-Session unter iOS, über den Neustart der Unit hinaus.
* Ausgabe ohne Sound-Server unter Linux (direkt mit ALSA).
* Die Wahl eines Ausgabegeräts.
* Der Name des Streams im Lautstärkemixer von Windows. Dort steht der Name des Programms.
* Video.

## Das Mikrofon

`Capture` nimmt vom Standardmikrofon des Systems auf. Es ist ein umgedrehter Stream: Der Audio-Thread der Plattform
füllt einen Ring, und deine App liest daraus, wann sie will. Der Code steht in
[`audio_capture.rs`](../../../lib/plat/audio_capture.rs).

```rust
use plat::audio::{Capture, CaptureConfig, CaptureState};

// das Standardmikrofon, 16 kHz mono, als Sprache für ein Gespräch
let mut mic = Capture::open(&CaptureConfig { voice: true, ..CaptureConfig::new(16_000, 1) })?;
// in jedem Frame oder Timer:
if mic.state() == CaptureState::Denied {
    // der Benutzer hat abgelehnt: zeigen, wie man es erlaubt
}
let mut buf = [0.0f32; 1600];
let n = mic.read(&mut buf);                       // ganze Frames, 0: noch nichts; blockiert nie
show_level(mic.level());                          // eine Pegelanzeige: 0 ..= 1
mic.pause(); mic.start();                         // das Gerät steht dazwischen still
drop(mic);                                        // schließt es
```

> **Hinweis:** Das Mikrofon ist nur offen, solange ein `Capture` aufnimmt. `pause()` und das Verwerfen halten das Gerät
> an, und das Zeichen des Systems für ein benutztes Mikrofon geht aus. Nichts öffnet das Mikrofon, bevor deine App
> `open` aufruft.

Der Ring fasst mindestens eine halbe Sekunde. Was kommt, während er voll ist, geht verloren, und `overruns()` zählt es.
Eine App, die beschäftigt war, ruft `clear()` auf, damit sie nicht die Vergangenheit hört.

### Sprache für ein Gespräch aufnehmen

`voice: true` bittet das System, den Ton als Sprache für ein Gespräch zu behandeln. Wo das System es kann, entfernt es
das Echo der Lautsprecher, dämpft Geräusche und gleicht den Pegel aus. Ohne diese Angabe kommt der Ton so, wie das
Gerät ihn liefert. JFLib hat keinen eigenen Echo-Canceller. Was jedes System macht, steht in
[der Tabelle weiter unten](#das-mikrofon-auf-jedem-system).

### Die Berechtigung bekommen

Bevor du etwas hörst, gibt es zwei Hürden:

1. **Das Manifest.** Eine App mit einem `PERMISSIONS`-Manifest braucht die Zeile `audio.input`
   ([PERMISSIONS.md](../../PERMISSIONS.md)). Ohne sie gibt `open` den Fehler `AudioError::Denied`, und stderr zeigt
   `PERMDENY audio.input`.
2. **Der Benutzer.** Der Browser, Android, macOS und iOS fragen bei der ersten Aufnahme. Windows fragt nicht, hat
   aber in den Einstellungen den Schalter „Mikrofonzugriff“.

Während das System fragt, ist `state()` gleich `Asking`, nach einem Nein `Denied`. Ein neues `Capture` versucht es
noch einmal. Das System kann sich die Antwort aber merken und nicht zweimal fragen.

> **Achtung:** Ein Nein kann an zwei Stellen kommen, und deine App muss beide ansehen: als Fehler von `open` und
> später in `state()`.

| System | `open` gibt `AudioError::Denied` | `open` gibt `Ok`, später ist `state()` gleich `Denied` |
|---|---|---|
| Browser | nie | immer, auch bei einem gemerkten Nein und auf einer Seite ohne https |
| Android | wenn die App keine Activity hat | solange die App eine Activity hat |
| macOS, iOS | wenn der Benutzer früher abgelehnt hatte | nach der Frage |
| Windows, Linux | immer | unter Windows, wenn der Benutzer während einer Aufnahme abschaltet |

### Zustände einer Aufnahme

| Zustand | Bedeutung |
|---|---|
| `Starting` | das Gerät wird geöffnet |
| `Asking` | das System fragt den Benutzer |
| `Running` | die Aufnahme läuft |
| `Paused` | nach `pause()` |
| `Denied` | der Benutzer oder das System hat abgelehnt |
| `Lost` | gerade gibt es kein Mikrofon. Die Aufnahme geht weiter, sobald eins auftaucht. |

Gibt es beim Öffnen kein Mikrofon oder keinen Dienst, liefert `open` den Fehler `AudioError::Unavailable`. Mit
`capture_available()` fragst du vorher. Das öffnet nichts und fragt auch den Benutzer nicht.

### Das Mikrofon auf jedem System

| System | So wird aufgenommen | Bei einem anderen Standardmikrofon |
|---|---|---|
| Windows | WASAPI im Shared Mode, ereignisgesteuert | die Aufnahme zieht dorthin um |
| Linux | ein Aufnahme-Stream des PulseAudio-Servers, auch mit pipewire-pulse | der Server zieht den Stream um |
| Browser | `getUserMedia` und ein AudioWorklet. Braucht eine sichere Seite: https oder localhost. | die Aufnahme zieht dorthin um |
| Android | AAudio, mit der Laufzeit-Berechtigung `RECORD_AUDIO` | sie wird auf dem neuen neu geöffnet |
| macOS | die Input Unit von Core Audio (AUHAL). Das Bundle braucht `NSMicrophoneUsageDescription`, das die Paketierer aus `audio.input` schreiben. | die Aufnahme zieht dorthin um |
| iOS | RemoteIO. Die Audio-Session hat die Kategorie PlayAndRecord, solange eine Aufnahme offen ist. | das System leitet sie um |

Das bedeutet `voice: true`:

| System | Was das System macht |
|---|---|
| Windows | die Kategorie „communications“ auf dem Standard-Kommunikationsgerät. Der Treiber bestimmt, was es gibt: oft einen Echo-Canceller, nicht immer. |
| Linux | die Rolle `phone` und der Wunsch `filter.want=echo-cancel`. PulseAudio hat das Modul dafür, PipeWire nur, wenn sein eigenes eingerichtet ist. |
| Browser | sein Echo-Canceller, seine Geräuschunterdrückung und seine Pegelregelung |
| Android | das Preset `VoiceCommunication` |
| macOS, iOS | Apples Voice-Processing-Unit |

In der App lässt sich noch kein Mikrofon auswählen. Unter Linux nennt `$PULSE_SOURCE` eine Quelle. Der Monitor eines
Ausgangs wird nie von selbst genommen.

### Ohne Mikrofon testen

Tests sollen nie ein Mikrofon öffnen. Darum hört eine Aufnahme Stille: in jedem Lauf ohne Fenster, mit
`jfgui_AUDIO_DRYRUN=1` und in jedem Skript, das `build_rs.py test` oder `cargo jflib test` startet. Die Variable
`jfgui_AUDIO_INPUT` bestimmt, was sie statt eines Geräts hört. Setz sie selbst, wenn du den eigenen Test eines
Programms von Hand startest und er keine Oberfläche startet: Das ist kein solcher Lauf.

| Wert | Was die Aufnahme hört |
|---|---|
| `silence` | nichts |
| `tone`, `tone:HZ` | einen Ton mit einem Viertel des Vollausschlags |
| ein Pfad | diese WAV-Datei, immer wieder. `app://...` geht auch. |
| `none` | es gibt kein Mikrofon |
| `asking` | das System fragt den Benutzer noch |
| `denied` | der Benutzer hat abgelehnt |
| `device` | doch das Mikrofon, auch in einem Lauf ohne Fenster: zum Beispiel für eine App, die ein Agent mit `--agent-mcp` startet |

Die Tests der Bibliothek:

| Test | Was er prüft |
|---|---|
| `audiotest --test capture` | mit unechten Eingängen: den Ton bei drei Raten, den Ring, die Pause, den Pegel, die Zustände. Unter Linux auch, dass Läufe ohne Fenster Stille hören. |
| `tests/audio_capture_web.mjs` | das unechte Gerät von Chromium durch den echten Host: die Frage bejaht und abgelehnt, den Ton, den geschlossenen Track. `--engines=firefox` ist geschrieben, lief aber noch nie. |
| `tests/audio_input_pieces.mjs` | den Teil der Seite an den Samples, ohne Browser |
| `plattest --test policy`, `plattest --test permask` | die Berechtigung abgelehnt und erfragt |
| `tests/pulse_capture.py` | Linux: den Aufnahme-Stream an einem PulseAudio-Server, den das Skript selbst spielt. Dabei sind der Ton, cork, eine Quelle, die umzieht (auch auf einen Monitor), ein abgebrochener Stream, die Ablehnungen und ein Server, der hängt. |

> **Achtung:** Mit einem echten Mikrofon gehört wurde die Aufnahme bisher nur auf einem iPhone. Für Windows, Android und
> macOS wurde sie nur gebaut, unter Linux lief sie gegen den Server des Skripts.

## Sprachchat

Wenn mehrere Leute miteinander reden, erledigt [`lib/voice`](../../../lib/voice/README.md) die Arbeit zwischen Mikrofon,
Verbindung und Lautsprechern. Jeder Client hat einen `voice::Chat`, der Server hat ein `voice::Relay`. Beide haben
weder I/O noch eine Uhr: Samples und Nachrichten gehen durch gewöhnliche Funktionen hinein und hinaus. Darum kann jede
Verbindung sie transportieren.

### Im Client

```rust
use voice::{Chat, ChatConfig, Everyone, Relay, RelayConfig, Talk};

let mut chat = Chat::new(ChatConfig { talk: Talk::Voice, ..ChatConfig::DEFAULT }); // oder Push, Open
chat.connect(true);                              // verbunden; true: die Verbindung ist verschlüsselt
// jeder Schritt: Nachrichten des Servers, Mikrofon, was zu senden ist, Lautsprecher
let own = !chat.message(&data, now_ns);          // nicht vom Sprachchat: eine Nachricht der App selbst
chat.record(&microphone);                        // 16 kHz, mono (Capture mit voice::RATE)
while let Some(m) = chat.take_out() {
    // m.reliable: send_reliable(&m.data), sonst send(&m.data)
}
chat.play(&mut loudspeakers);                    // 16 kHz, links und rechts (Stream mit voice::RATE)
while chat.poll(now_ns).is_some() {}             // wer zu reden begann oder aufhörte: benutzen oder verwerfen
for s in chat.speakers() {
    // s.peer, s.speaking, s.level: die Liste im Fenster
}
```

`Talk` bestimmt, wann der Ton des Mikrofons hinausgeht: solange eine Taste gedrückt ist (`Push`), solange jemand
spricht (`Voice`) oder immer (`Open`). `wants_microphone()` sagt, wann das Mikrofon überhaupt gebraucht wird.

Für jeden Sprecher gibt es `set_volume`, `mute`, `set_filter` und `place(peer, left, right)`. `place` nimmt die zwei
Verstärkungen, die `game::audio::gains` für eine Figur in der Welt eines Spiels berechnet.

### Im Server

Das Relay weiß, wer in welchem Raum ist. Wer wen hört, ist ein Trait, den du implementieren kannst. `Everyone` heißt:
alle im Raum.

```rust
let mut relay = Relay::new(RelayConfig::DEFAULT);
relay.join(conn, peer, room, true);
relay.message(conn, &data, now_ns, &mut Everyone);
while let Some(m) = relay.take_out() {
    // m.data an m.conn senden
}
```

### Was du beachten solltest

* **Eine Verbindung reicht.** Sie trägt die Stimmen neben den eigenen Nachrichten deiner App und neben dem Netcode von
  `lib/game` (`game::net::link::serve_with`, `NetLink::pump_with`). Eine Sprachnachricht beginnt mit `V`.
* **Nimm einen eigenen Thread**, wenn man sich auch hören soll, während das Fenster minimiert ist.
  [`apps/voicechat`](../../../apps/voicechat/README.md) macht das, mit dem ganzen Raum in einer Datei
  ([`room.rs`](../../../apps/voicechat/src/room.rs)).
* **Sprache geht nur über eine verschlüsselte Verbindung.** Netchan versiegelt, was über UDP geht, ein WebSocket
  braucht `wss://`. Ohne Verschlüsselung sendet keine Seite Sprache, außer beide setzen `allow_plain`.
* **Es gibt keine Ende-zu-Ende-Verschlüsselung.** Der Server reicht die Sprache weiter, ohne sie zu dekodieren oder
  zu behalten.

[VOICECHAT.md](../../VOICECHAT.md) beschreibt das Modell, den Codec, das Format der Nachrichten, die Grenzen und die
Messungen. Die Tests liegen in `apps/voicetest` und benutzen berechnete Sprache.
