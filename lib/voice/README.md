# jflib-voice

Voice chat for several people, part of [JFLib](https://jflib.org): everything between the
microphone's samples and the connection, and between the connection and the loudspeakers' samples.
It is plain Rust, without the standard library and without a line of `unsafe` code, and without
I/O and a clock of its own: samples and messages go in and come out of plain functions.

- **`codec`**: speech at 16 kHz in packets of 20 ms with a constant size, 8 to 32 kbit/s, and a
  decoder that covers packets that were lost. The same packets give the same samples on every
  platform.
- **`front`**: level control and "is somebody speaking?" for a microphone; **`jitter`**: packets that
  arrive when they like, played every 20 ms; **`mix`**: voices into stereo.

## Platforms

All of JFLib's. The microphone, the loudspeakers and the connection are the app's: see
[`jflib-plat`](https://crates.io/crates/jflib-plat) and
[`jflib-netchan`](https://crates.io/crates/jflib-netchan) for what each platform has.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::voice`. All of JFLib's crates share one version
and are released together.

## What's new in 0.2.2

Nothing yet: the crate is new after 0.2.2 and comes with the next release. Everything is in the
[changelog](https://docs.rs/crate/jflib-voice/latest/source/CHANGELOG.md).

## Documentation

- [Voice chat](https://github.com/JFLibrary/JFLib/blob/main/docs/VOICECHAT.md) (German): the model,
  the codec, the wire format, the limits, the tests and the measurements
- [API reference](https://github.com/JFLibrary/JFLib/blob/main/docs/API.md#voice): every public item
  of `voice`, also on [docs.rs](https://docs.rs/jflib-voice)

## License

MIT or Apache-2.0, at your choice.
