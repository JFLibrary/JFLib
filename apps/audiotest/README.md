# Audio-Test

The demo and test app of the library's sound output and input (`plat::audio`, `ui.beep`;
[GUIDE.md, section 33](../../docs/GUIDE.md)): a tone generator (sine or square, frequency,
volume) on a fill stream with its state, device, latency and underruns, the chime of the app's
assets as WAV and Ogg Vorbis (or a file the user opens), the system's sounds, a dialog that
plays the warning sound when it opens, and the microphone's level (what it hears is dropped). Made with `python build_rs.py new audiotest --title
"Audio-Test"` on 2026-10-22, then adapted.

## Build, run, test

```sh
cargo run -p audiotest                                # Windows, Linux, macOS
python build_rs.py test audiotest                     # tests/*.uis on Windows and Linux (WSL)
python build_rs.py test audiotest --target mac        # on a Mac: silent.uis (zeros only)
python build_rs.py app audiotest --target web         # then:
node apps/audiotest/tests/audio_web.mjs build --engines=chromium,firefox
node apps/audiotest/tests/audio_capture_web.mjs build --engines=chromium,firefox
python build_rs.py app audiotest --target android --android-abi x86_64   # then:
python apps/audiotest/tests/android_audio.py --serial emulator-5554 --apk build/android/audiotest-x86_64-debug.apk
```

| Test | What it checks |
|---|---|
| `tests/smoke.uis` | the UI headless; `expect sound` for the system sounds, the dialog's sound and the switch "Klänge an" |
| `tests/play.uis` (`--test play`) | push and fill streams with the real output: written as the ring takes it, `finish` -> Ended, latency, pause / start / stop, volume, a device change, `play` / `play_file`; Windows: WASAPI loopback hears the tones at their frequency |
| `tests/sounds.uis` (`--test sounds`) | the system sounds: dry run, every kind, Windows: what `PlaySound` played reaches the device |
| `tests/silent.uis` (`--test silent`) | the real output with zeros only and every volume 0, never heard (also on the Mac mini with its speaker, and in the iOS simulator): how often and how much the device pulls (timed against the stream's rate), latency, the device's name, a fill stream's end after which the device asks no more, a push stream, pause / start / stop, a device change, `play()`'s mixer closing after 2 s and opening again |
| `tests/capture.uis` (`--test capture`) | the microphone's side with fake inputs only (`jfgui_AUDIO_INPUT`): a tone at three rates, the app's WAV file, the ring when nobody reads, pause / start / clear, the meter, the states `Asking` and `Denied`, no microphone; Linux: the UI's headless runs hear silence by themselves; opens no device |
| `tests/pulse.uis` (`--test pulse`) | Linux: the PulseAudio server (WSLg's, pipewire-pulse) lists the stream, corks it while paused, reports its latency; a system sound from a scratch sound theme |
| `--test hear` | by hand, no script starts it: the real microphone hears the device's own loudspeaker (a stream, `play()`, a system sound, each at its frequency; the quiet after it; a stream that goes on while the microphone opens and closes; `voice`). Measures and drops what it hears. On an iPhone: `python tools/apple.py device build/ios/audiotest.app --test hear` |
| `--test listen --seconds 20` | by hand: only the microphone, the levels of the tones `--test play` plays on a machine beside this one |
| `tests/audio_web.mjs` | Chromium and Firefox: an AnalyserNode hears the 440 Hz tone through the SharedArrayBuffer ring and through posted buffers, the chime; `Blocked` until a click |
| `tests/audio_capture_web.mjs` | Chromium with its fake device (no real microphone), in a page with and without cross-origin isolation: the question granted, the level of the fake tone, the track closed at the end; the question refused: `Denied` (`--engines=firefox` is written but has not run yet) |
| `tests/pulse_capture.py` | (Linux) the microphone against a PulseAudio server the script makes up: the stream's properties, its tone, pause, a source that moves, a killed stream, the refusals; a server that hangs (`--test stuck-server`) |
| `tests/android_audio.py` | an emulator or device: audioserver plays the app's AAudio track; the self-test (`jfgui_SELFTEST=audio`, `src/selftest.rs`) passes |

Without an output device the device tests report `SKIP`, not a failure. The tones of `play`,
`sounds` and `pulse` are quiet (-26 dBFS) and short, but audible: those scripts run on Windows,
Linux, Android and in the browser only (`#!only`); `silent` is the one for macOS (and iOS).

## Files

| File | What it is |
|---|---|
| `src/main.rs` | the app: generator, sounds, dialog |
| `src/tone.rs` | the generator's fill (frequency and volume glide, no clicks) |
| `src/tests.rs` | `--test play / sounds / pulse / silent` |
| `src/capture.rs` | `--test capture`, `--test capture-server` |
| `src/room.rs` | `--test hear`, `--test listen` |
| `src/selftest.rs` | the self-test on UI timers (Android) |
| `assets/klang.wav`, `assets/klang.oga` | the chime (`app://`) |
| `android/` | the Android manifest and icon (the shared Java host of `android/`) |
