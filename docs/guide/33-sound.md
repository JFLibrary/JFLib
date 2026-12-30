# 33. Sound: streams, short sounds, the system's sounds, the microphone

An app can play a click or a chime, produce music or a tone of its own, and listen to the microphone. One module
does all of this on Windows, Linux, macOS, iOS, Android and in the browser:
[`plat::audio`](../../lib/plat/audio.rs). You need this chapter as soon as your app should make a sound or hear one.

| You want to | Read |
|---|---|
| play a sound file or a short effect | [Play a short sound](#play-a-short-sound) |
| play the sound the system has for a warning or a question | [Play the system's sound for an event](#play-the-systems-sound-for-an-event) |
| produce sound yourself: a synthesizer, a decoder, music | [Play a stream](#play-a-stream) |
| allow or silence the sounds of an app | [Permissions](#permissions), [Turn sounds off](#turn-sounds-off) |
| test an app that plays sound | [Test sound](#test-sound) |
| record speech or show a level meter | [The microphone](#the-microphone) |
| let several people talk to each other | [Voice chat](#voice-chat) |

## Play a short sound

One call plays a WAV or Ogg Vorbis file once. The path goes through the VFS, JFLib's virtual file system, so a file
packed into the app works too:

```rust
use plat::audio::{self, Config, Stream};

audio::play_file("app://klick.wav")?;             // WAV or Ogg Vorbis through the VFS
```

`play_file` decodes the file at every call. For a sound that you play often, load it once and keep it:

```rust
let chime = audio::Sound::load("app://glocke.oga")?;   // keep it, play it often
let v = audio::play(&chime)?;                     // v.stop(), v.playing(), v.set_volume(0.3)
```

`play` returns a `Voice`, the handle of this one playback. With it you end the sound, ask whether it still plays, or
set its volume from 0 to 1. You may drop the `Voice` at once: the sound then plays on to its end.

Several sounds can play at the same time, `play` [mixes them](#the-mixer-behind-play).

### Where a `Sound` comes from

| Call | Result |
|---|---|
| `Sound::load(path)` | a file through the VFS, WAV or Ogg Vorbis |
| `Sound::decode(bytes)` | a file in memory. Its first bytes tell which of the two formats it is. |
| `Sound::wav(bytes)` | a RIFF WAVE file in memory |
| `Sound::ogg(bytes)` | an Ogg Vorbis file in memory |
| `Sound::tone(freq, ms)` | a sine of this frequency and length |

`to_wav()` does the opposite and writes a `Sound` as a WAV file with 16-bit PCM.

| Format | What can be read |
|---|---|
| WAV | PCM with 8, 16, 24 or 32 bits and float with 32 or 64 bits, also in the extensible form |
| Ogg Vorbis | floor 1, residues 0, 1 and 2, coupling. The result matches libvorbis to 5e-5. |

> **Note:** A `Sound` holds everything decoded in memory, 10 minutes at most. An Ogg Vorbis file may have no more
> samples than 10 minutes of 48 kHz stereo, which is about 3 minutes of 5.1. Music belongs in a
> [stream](#play-a-stream).

## Play the system's sound for an event

The user has chosen sounds for warnings and questions in the system's sound scheme or theme. `ui.beep` plays the
sound for an event, and `ui.dialog_sound` does it for a dialog. Both are in
[`ui/sound.rs`](../../lib/ui/sound.rs).

```rust
ui.beep(audio::SOUND_WARNING);
if ui.dialog_begin(ID_ASK, "Datei überschreiben?", &open) {
    ui.dialog_sound(audio::SOUND_QUESTION);       // once, as it opens
    // ...
}
```

You may call `dialog_sound` in every pass: it plays once, when the dialog has opened. It also plays only
where the system's own message dialogs make a sound. That is the case on Windows and on Linux desktops, not on
macOS, iOS and Android and not in the browser. `audio::dialog_sounds()` gives you the answer for the current system.

Without a `Ui` you call `plat::audio::sound(kind)`. The kinds and the names behind them are:

| Kind | Windows sound scheme | freedesktop sound theme (Linux) |
|---|---|---|
| `SOUND_DEFAULT` | `.Default` | `bell` |
| `SOUND_INFO` | `SystemAsterisk` | `dialog-information` |
| `SOUND_WARNING` | `SystemExclamation` | `dialog-warning` |
| `SOUND_ERROR` | `SystemHand` | `dialog-error` |
| `SOUND_QUESTION` | `SystemQuestion` | `dialog-question` |
| `SOUND_NOTIFY` | `Notification.Default` | `message-new-instant` |

[System sounds on each system](#system-sounds-on-each-system) has the rest, also for the systems without such names.

## Play a stream

A stream plays samples that your app produces while it runs. Samples are `f32` from -1 to 1. They are interleaved:
one value per channel, then the next frame. There are two ways to fill a stream:

| Open it with | How it works | Good for |
|---|---|---|
| `Stream::open_fill` | the stream calls your closure when it needs samples | a synthesizer, a tone generator, a short delay |
| `Stream::open` | your app writes samples when it has some | a decoder, a timer in the UI |

### A stream that asks for its samples

This example plays a sine of 440 Hz:

```rust
let cfg = Config { rate: 48_000, channels: 2, latency_ms: 30, name: "Ton" };
let mut phase = 0.0f64;
let tone = Stream::open_fill(&cfg, move |buf: &mut [f32]| {
    for frame in buf.chunks_exact_mut(2) {
        let s = (0.2 * rt::x87::sin(phase)) as f32;  // (a table is cheaper)
        frame[0] = s;
        frame[1] = s;
        phase += core::f64::consts::TAU * 440.0 / 48_000.0;
    }
    true                                          // false: this was the last buffer
})?;
```

The fields of `Config`:

| Field | Meaning | `Config::new(rate, channels)` sets |
|---|---|---|
| `rate` | frames per second, 8000 to 192000 | your value |
| `channels` | 1 to 8, in the order of WAVE files | your value |
| `latency_ms` | the delay you aim for, 10 to 1000 ms, see [Latency](#latency) | 40 |
| `name` | the stream's name in the system's mixer | `""`, the app's name |

One channel is mono, two are left and right, six are 5.1 as FL FR FC LFE BL BR.

> **Warning:** The closure must not block: no locks, no files, no waiting. On Windows, Linux, macOS, iOS and Android it
> runs on the audio thread. In the browser it runs in the worker's pump, every 10 ms.

### A stream you write into

```rust
let mut s = Stream::open(&Config::new(44_100, 2))?;   // 40 ms, the app's name

// from a timer, until everything is written (pos starts at 0)
let n = s.write(&samples[pos..]);                 // whole frames taken; s.writable() before
pos += n * 2;                                     // two channels: two samples per frame
if pos == samples.len() { s.finish(); }           // State::Ended once the ring is played
```

The stream has a ring, a buffer that your app fills and the audio thread empties.

`write` never blocks. It takes as many whole frames as fit and returns their number, so keep the rest
for the next time. `writable()` tells beforehand how many that are. `write_i16` does the same with 16-bit samples and
converts them.

A stream that runs dry plays silence and counts an underrun, see `underruns()`. After `finish()` an empty ring is
no underrun.

### Volume, pause and stop

These calls work for both kinds of stream:

```rust
tone.set_volume(0.5);                             // ramped over one buffer, no click
tone.pause(); tone.start();                       // the queued frames stay while paused
drop(tone);                                       // closes the device stream
```

`stop()` empties the ring and the device's buffer, and `start()` plays again.

### Latency

Latency is the time between writing a sample and hearing it. You set it with `Config::latency_ms`, and it is
split between two places:

| Kind of stream | The device's buffer | The ring |
|---|---|---|
| `Stream::open` | half, within 10 to 100 ms | the rest |
| `Stream::open_fill` | all of it, 200 ms at most | there is none |

Which value is right depends on who fills the stream:

* An app that writes from UI timers, in frames of 16 ms, wants 50 ms or more.
* A fill stream reaches 20 ms.
* In the browser, give an app with long busy frames more. A busy frame delays the pump.

`latency_ms()` measures it: what is queued now plus the device's own latency. That is WASAPI's stream latency,
PulseAudio's sink latency, Core Audio's device latency and safety offset, or the base and output latency of the
browser's AudioContext. `played()` counts the frames heard so far.

### States of a stream

`state()` tells what a stream does right now:

| State | Meaning |
|---|---|
| `Starting` | the device is being opened. In the browser the host has not answered yet. |
| `Playing` | it plays |
| `Paused` | after `pause()` |
| `Stopped` | after `stop()`: the ring and the device's buffer are empty |
| `Ended` | after `finish()`, or after a fill that returned `false`. The device stream stops. `start()` or another `write` plays again. |
| `Blocked` | the browser waits for a user gesture, see [Sound in the browser](#sound-in-the-browser) |
| `Lost` | the device went away and there is no other. The stream plays again when one appears. |

### When there is no sound

Without a device or a sound service `Stream::open` gives `AudioError::Unavailable`. `audio::available()` asks
beforehand. Without the app's permission the error is `AudioError::Denied`, see the next section.

## Permissions

An app with a `PERMISSIONS` manifest needs the line `audio.output` for any sound
([PERMISSIONS.md](../PERMISSIONS.md)). List it only when your app plays sound. Without the line this happens:

| Call | Result without `audio.output` |
|---|---|
| `Stream::open`, `open_fill`, `play`, `play_file` | `AudioError::Denied` |
| `sound()`, `ui.beep` | `false`. A script sees `expect sound none`. |
| `ui.dialog_sound` | stays silent, without a question and without a record. Under `ask audio.output` too, until the line is allowed. |
| `available()` | `false` |
| stderr | shows `PERMDENY audio.output` once |

What a package needs so that sound works:

| Package | What it needs |
|---|---|
| Flatpak | `--socket=pulseaudio`, one socket for playing and recording. `tools/package.py` adds it only with `audio.output` or `audio.input`. |
| MSIX, the setup, .deb, .rpm, AppImage, Android | nothing for playing sound |

## Turn sounds off

These switches silence `ui.beep` and `ui.dialog_sound`:

| Switch | Who sets it |
|---|---|
| `ui.set_sounds(false)` | your app, for example from a setting |
| `jfgui_SOUNDS=0` | an environment variable, for one run |
| the scheme "No sounds" | the user, on Windows |
| `event-sounds` | the user, on Linux. It also applies to `plat::audio::sound`. |
| the system volume | the user, on Android |
| the alert volume | the user, on macOS. It also applies to `plat::audio::sound`. |
| the silent switch | the user, on an iPhone. It also applies to streams and `play`, except while a microphone is open. |

On Linux two variables override what the desktop says:

| Variable | Meaning |
|---|---|
| `jfgui_SOUND_THEME` | the name of the sound theme |
| `jfgui_EVENT_SOUNDS=0`, `jfgui_EVENT_SOUNDS=1` | event sounds off or on |

## Test sound

In a run without a window `ui.beep` and `ui.dialog_sound` play nothing. A script checks instead which sound the app
asked for:

```syntax
expect sound KIND|none
```

`KIND` is the last sound that one of the two asked for since the last check. The names are in
[chapter 12](12-testing.md).

`jfgui_AUDIO_DRYRUN=1` or `audio::set_dry_run` has the same effect for `plat::audio::sound`. The app prints
`sound: NAME` instead of playing, and a capture hears silence instead of the microphone.

> **Note:** Streams, `play` and `play_file` use the real output in a script too. Such a script needs the line
> `#!lock audio`.

### The library's own tests

`apps/audiotest` is the demo: a tone generator, the chime as WAV and Ogg Vorbis, the system sounds, and a
dialog with its sound. It also holds the tests with a real output:

| Test | What it checks |
|---|---|
| `--test play` | push and fill streams, pause and stop, volume, a device change, the mixer. On Windows WASAPI loopback must hear the tones at their frequency. |
| `--test sounds` | the system sounds |
| `--test pulse` | Linux: the server lists the stream, corks it and reports its latency. Also with WSLg's server. |
| `--test silent` | the real device with silence only, see below |
| `--test hear` | by hand: the real microphone hears the device's own tones, `play` and a system sound at their frequency. A stream goes on while the microphone opens and closes. |
| `--test listen` | by hand: the microphone shows the levels of the tones that `--test play` plays on another machine beside it |
| `tests/audio_web.mjs` | Chromium and Firefox: an AnalyserNode hears the tone through the ring and through posted buffers, and the state is `Blocked` until a click |
| `tests/android_audio.py` | an emulator: audioserver plays the app's AAudio track, and the self-test passes |

`--test silent` sends zeros only and sets every volume to 0. So it runs on machines with a speaker in the room.
It works on Windows, Linux, macOS, an iPhone and the iOS simulator, and checks:

* how often and how much the device pulls, with the times
* the end, after which the device asks for no more
* pause, start, stop and a device change
* the mixer, which closes after 2 s and opens again

`plattest --test audio` needs no device. It covers WAV formats and damaged files, the ring, the resampler, Ogg Vorbis
files against their sines, the PulseAudio wire format and the sound theme.

## Differences between the platforms

### How a stream plays on each system

| System | Interface | Details |
|---|---|---|
| Windows | WASAPI in shared mode, event-driven | a thread per stream in the MMCSS class "Audio", f32 with `AUTOCONVERTPCM` |
| Linux | the native protocol of PulseAudio over its Unix socket | a connection and a thread per stream, the cookie for authentication |
| Browser | WebAudio, an AudioWorklet per stream | [`web/audio.js`](../../web/audio.js), see [Sound in the browser](#sound-in-the-browser) |
| Android | AAudio, shared, low latency | through the host in [`android/audio.c`](../../android/audio.c). Its callback renders. |
| macOS | Core Audio's output unit (AUHAL) on the default output device | [`apple_audio.rs`](../../lib/plat/apple_audio.rs), see [Core Audio on macOS and iOS](#core-audio-on-macos-and-ios) |
| iOS | the same unit as RemoteIO | the same file |

On Linux the socket is `$PULSE_SERVER` or `$XDG_RUNTIME_DIR/pulse/native`. Behind it is pipewire-pulse on current
desktops, else PulseAudio, or WSLg's server.

### When the output device changes

A stream follows the system's default device. `device()` gives its name, and `device_changes()` counts the changes.

| System | What happens |
|---|---|
| Windows | `IMMNotificationClient` reports a new default device or an unplugged one. The stream is opened again there. `device()` is the friendly name. |
| Linux | the server moves the stream to the new default sink itself. `device()` is the sink's name. When the server is lost, the state is `Lost`, and the stream connects again every second. A server that hangs counts as none: `open` gives up after about a second. |
| Browser | the browser follows the system's output itself |
| Android | when the device is disconnected, the stream is opened again on the new default device |
| macOS | a listener on the default output device opens every stream again on the new one. `device()` is its name, such as "Mac mini-Lautsprecher". With no device the state is `Lost`, tried again every second. |
| iOS | the system routes the output itself. `device()` is the name of the route, such as "Speaker". |

### System sounds on each system

| System | Where the sound comes from |
|---|---|
| Windows | `PlaySound` with the names of the sound scheme |
| Linux | the freedesktop sound theme as `.oga`, `.ogg` or `.wav`. `Inherits=` and `.disabled` are respected. Without a file: a generated tone. |
| Browser | generated tones |
| Android | the notification sound for `SOUND_NOTIFY`, else beeps of `ToneGenerator` on the system stream |
| macOS | the alert sound that the user chose, for every kind: macOS has no other event sounds. At alert volume 0 `sound()` gives `false`. |
| iOS | generated tones, because iOS offers an app no event sounds. The silent switch silences them. |

On Linux the name of the theme and the switch for event sounds come from `org.gnome.desktop.sound`, through the
settings portal.

### Sound in the browser

A browser keeps an AudioContext suspended until the user has clicked or typed on the page. A stream opened
before that shows `State::Blocked`. The host listens for pointer and key events, and the first one resumes the sound.

The worklet gets its samples from a ring in a SharedArrayBuffer on pages that are cross-origin isolated. On other
pages it gets posted buffers.

Background tabs throttle the worker's timers less than the page's. A test finds the context and the nodes in
`window.jfguiAudio`, which is read-only.

### Core Audio on macOS and iOS

* The unit takes f32 at the stream's rate and channels and converts them to the device's.
* Its render callback renders the samples. The IO buffer has the length of the device's part of the latency.
* On macOS a thread per stream starts, pauses and stops the unit.
* On iOS the app's audio session has the category Ambient. It mixes with the sound of other apps and follows the
  silent switch. It becomes active when a stream opens.
* On iOS a unit that stopped calling back is started again after 1.5 s.

## How it works inside

### One model: the ring

A stream has a ring that the app writes into and that the platform's audio thread drains. `open_fill` is the same
stream without a ring. Its closure is called on that thread, on Apple's systems Core Audio's real-time IO thread.

There are two reasons for this model:

* The browser's sound runs in an AudioWorklet. It cannot call into the app's WASM instance, so a buffer has to
  feed it anyway.
* The ring keeps the app's code away from the real-time thread: its memory allocation, its locks and the pace of
  the UI.

### Rate and channels

The device side always gets f32 at the stream's rate and channels. The system converts both where needed. In the
browser JFLib converts to the rate of the context itself, with a windowed sinc filter.

### The mixer behind `play`

`play` mixes all sounds into one stream of 48 kHz stereo. Each sound is converted to 48 kHz while it plays. The
stream opens with the first sound and ends after 2 s of silence, because an idle open stream would keep the
computer from sleeping.

### Not there yet

* Interruptions of the audio session on iOS, beyond starting the unit again.
* Output without a sound server on Linux (raw ALSA).
* The choice of an output device.
* The stream's name in Windows' volume mixer. It shows the name of the program.
* Video.

## The microphone

`Capture` records from the system's default microphone. It is a stream turned round: the platform's audio thread
fills a ring, and your app reads from it when it likes. The code is in
[`audio_capture.rs`](../../lib/plat/audio_capture.rs).

```rust
use plat::audio::{Capture, CaptureConfig, CaptureState};

// the default microphone, 16 kHz mono, as speech for a call
let mut mic = Capture::open(&CaptureConfig { voice: true, ..CaptureConfig::new(16_000, 1) })?;
// each frame or timer:
if mic.state() == CaptureState::Denied {
    // the user said no: show how to allow it
}
let mut buf = [0.0f32; 1600];
let n = mic.read(&mut buf);                       // whole frames, 0: nothing yet; never blocks
show_level(mic.level());                          // a meter: 0 ..= 1
mic.pause(); mic.start();                         // the device stands still meanwhile
drop(mic);                                        // closes it
```

> **Note:** The microphone is open only while a `Capture` records. `pause()` and dropping it stop the device, and the
> system's own sign for a microphone in use goes out. Nothing opens the microphone before your app calls `open`.

The ring holds at least half a second. What comes while it is full is lost, and `overruns()` counts it. An app that
was busy calls `clear()` rather than hear the past.

### Record speech for a call

`voice: true` asks the system to treat the sound as speech for a call. Where the system can, it removes the echo of the
loudspeakers, reduces noise and evens out the level. Without it the sound comes as the device gives it. JFLib has
no echo canceller of its own. [The table below](#the-microphone-on-each-system) says what each system does.

### Get the permission

There are two hurdles before you hear anything:

1. **The manifest.** An app with a `PERMISSIONS` manifest needs the line `audio.input`
   ([PERMISSIONS.md](../PERMISSIONS.md)). Without it `open` gives `AudioError::Denied`, and stderr shows
   `PERMDENY audio.input`.
2. **The user.** The browser, Android, macOS and iOS ask at the first capture. Windows asks nothing, but has the
   switch "Microphone access" in its settings.

While the system asks, `state()` is `Asking`. After a no it is `Denied`. A new `Capture` tries again, but the system
may remember the answer and not ask twice.

> **Warning:** A no can come in two places, and your app has to look at both: as an error of `open`, and later in
> `state()`.

| System | `open` gives `AudioError::Denied` | `open` gives `Ok`, later `state()` is `Denied` |
|---|---|---|
| Browser | never | always, also for a remembered no and on a page without https |
| Android | when the app has no activity | while the app has an activity |
| macOS, iOS | when the user had refused before | after the question |
| Windows, Linux | always | on Windows, when the user switches it off during a recording |

### States of a capture

| State | Meaning |
|---|---|
| `Starting` | the device is being opened |
| `Asking` | the system asks the user |
| `Running` | it records |
| `Paused` | after `pause()` |
| `Denied` | the user or the system refused |
| `Lost` | there is no microphone right now. The capture goes on when one appears. |

If there is no microphone or no service when it opens, `open` gives `AudioError::Unavailable`.
`capture_available()` asks beforehand. It opens nothing and asks the user nothing.

### The microphone on each system

| System | How it records | With another default microphone |
|---|---|---|
| Windows | WASAPI in shared mode, event-driven | the capture moves to it |
| Linux | a record stream of the PulseAudio server, also with pipewire-pulse | the server moves the stream |
| Browser | `getUserMedia` and an AudioWorklet. Needs a secure page: https or localhost. | the capture moves to it |
| Android | AAudio, with the runtime permission `RECORD_AUDIO` | opened again on the new one |
| macOS | Core Audio's input unit (AUHAL). The bundle needs `NSMicrophoneUsageDescription`, which the packagers write from `audio.input`. | the capture moves to it |
| iOS | RemoteIO. The audio session has the category PlayAndRecord while a capture is open. | the system routes it |

What `voice: true` means:

| System | What the system does |
|---|---|
| Windows | the communications category on the default communications device. The driver decides what it offers: often an echo canceller, not always. |
| Linux | the role `phone` and the wish `filter.want=echo-cancel`. PulseAudio has the module for it, PipeWire only when its own is set up. |
| Browser | its echo canceller, noise suppression and gain control |
| Android | the preset `VoiceCommunication` |
| macOS, iOS | Apple's voice-processing unit |

You cannot choose a microphone in the app yet. On Linux `$PULSE_SOURCE` names a source. The monitor of an output is
never taken by itself.

### Test without a microphone

Tests should never open a microphone. So a capture hears silence in every headless run, with
`jfgui_AUDIO_DRYRUN=1`, and in every script that `build_rs.py test` or `cargo jflib test` starts. The variable
`jfgui_AUDIO_INPUT` decides what it hears instead of a device. Set it yourself when you start a program's own test by
hand that starts no UI: that is no headless run.

| Value | What the capture hears |
|---|---|
| `silence` | nothing |
| `tone`, `tone:HZ` | a tone with a quarter of full scale |
| a path | this WAV file, repeated. `app://...` works too. |
| `none` | there is no microphone |
| `asking` | the system is still asking the user |
| `denied` | the user said no |
| `device` | the microphone after all, also in a headless run: for an app that an agent runs with `--agent-mcp`, for example |

The library's own tests:

| Test | What it checks |
|---|---|
| `audiotest --test capture` | with fake inputs: the tone at three rates, the ring, pause, the meter, the states. On Linux also that headless runs hear silence. |
| `tests/audio_capture_web.mjs` | Chromium's fake device through the real host: the question granted and refused, the tone, the closed track. `--engines=firefox` is written but has not run yet. |
| `tests/audio_input_pieces.mjs` | the page's side of the samples, without a browser |
| `plattest --test policy`, `plattest --test permask` | the permission refused and asked for |
| `tests/pulse_capture.py` | Linux: the record stream against a PulseAudio server that the script makes up. It covers the tone, cork, a moving source (also to a monitor), a killed stream, the refusals, and a server that hangs. |

> **Warning:** Only an iPhone's capture has been heard with a real microphone so far. On Windows, Android and macOS it
> has only been built, on Linux it ran against the script's server.

## Voice chat

When several people talk to each other, [`lib/voice`](../../lib/voice/README.md) does the work between the
microphone, the connection and the loudspeakers. Each client has a `voice::Chat`, the server has a `voice::Relay`.
Neither has I/O or a clock: samples and messages go in and out of plain functions. So any connection can carry them.

### In the client

```rust
use voice::{Chat, ChatConfig, Everyone, Relay, RelayConfig, Talk};

let mut chat = Chat::new(ChatConfig { talk: Talk::Voice, ..ChatConfig::DEFAULT }); // or Push, Open
chat.connect(true);                              // connected; true: the connection is encrypted
// each step: the server's messages, the microphone, what to send, the loudspeakers
let own = !chat.message(&data, now_ns);          // not the voice chat's: the app's own message
chat.record(&microphone);                        // 16 kHz, mono (Capture at voice::RATE)
while let Some(m) = chat.take_out() {
    // m.reliable: send_reliable(&m.data), else send(&m.data)
}
chat.play(&mut loudspeakers);                    // 16 kHz, left and right (Stream at voice::RATE)
while chat.poll(now_ns).is_some() {}             // who began or ended to speak: use or drop the events
for s in chat.speakers() {
    // s.peer, s.speaking, s.level: the list in the window
}
```

`Talk` decides when the microphone's sound goes out: while a key is held (`Push`), while somebody speaks (`Voice`) or
always (`Open`). `wants_microphone()` says when the microphone is needed at all.

For each speaker there are `set_volume`, `mute`, `set_filter` and `place(peer, left, right)`. `place` takes the two
gains that `game::audio::gains` computes for a figure in a game's world.

### In the server

The relay knows who is in which room. Who hears whom is a trait that you can implement. `Everyone` means all of the
room.

```rust
let mut relay = Relay::new(RelayConfig::DEFAULT);
relay.join(conn, peer, room, true);
relay.message(conn, &data, now_ns, &mut Everyone);
while let Some(m) = relay.take_out() {
    // send m.data to m.conn
}
```

### What to keep in mind

* **One connection is enough.** It carries the voices beside your app's own messages and beside the netcode of
  `lib/game` (`game::net::link::serve_with`, `NetLink::pump_with`). A voice message begins with `V`.
* **Use a thread of its own** when people should hear each other while the window is minimized.
  [`apps/voicechat`](../../apps/voicechat/README.md) does that, with the whole room in one file
  ([`room.rs`](../../apps/voicechat/src/room.rs)).
* **Speech goes only over an encrypted connection.** Netchan seals what goes over UDP, a WebSocket needs `wss://`.
  Without encryption neither side sends speech, unless both set `allow_plain`.
* **It is not encrypted end to end.** The server passes speech on without decoding or keeping it.

[VOICECHAT.md](../VOICECHAT.md) (in German) has the model, the codec, the wire format, the limits and the
measurements. The tests are in `apps/voicetest` and use computed speech.
