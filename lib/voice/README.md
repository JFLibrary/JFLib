# jflib-voice

Voice chat for several people, part of [JFLib](https://jflib.org): everything between the
microphone's samples and the connection, and between the connection and the loudspeakers' samples.
It is plain Rust, without the standard library and without a line of `unsafe` code, and without
I/O and a clock of its own: samples and messages go in and come out of plain functions.

- **`Chat`**, a client: push to talk, voice activation or an open microphone, 64 channels (it talks
  into one and listens to any), who speaks, and for each speaker mute, volume, a place in stereo and a
  filter of the app's own.
- **`Relay`**, the server: passes speech on to those who may hear it. The app's rules are a trait
  (`Hearing`: who may speak where, who hears whom and how loud), so a team's channel, a distance in a
  game's world or a raised hand are a few lines. It never decodes speech and never keeps it, it trusts
  no client, and it has limits for every speaker and every listener.
- **`codec`**: speech at 16 kHz in packets of 20 ms with a constant size, 8 to 32 kbit/s, and a
  decoder that covers packets that were lost. The same packets give the same samples on every
  platform.
- **`front`**: level control and "is somebody speaking?" for a microphone; **`jitter`**: packets that
  arrive when they like, played every 20 ms; **`mix`**: voices into stereo.

## How it is used

The client, with [`jflib-plat`](https://crates.io/crates/jflib-plat)'s microphone and sound output
(both run at `voice::RATE`) and any connection that carries messages, for example
[`jflib-netchan`](https://crates.io/crates/jflib-netchan)'s:

```rust
use jflib::voice::{Chat, ChatConfig, Event};

let mut chat = Chat::new(ChatConfig::DEFAULT); // push to talk, 24 kbit/s
chat.connect(true);                            // connected; true: the connection is encrypted

// every frame
chat.talk(key_is_down);
chat.record(&microphone);                      // mono, any number of samples
if !chat.message(&data, now_ns) { /* one of the app's own messages */ }
while let Some(m) = chat.take_out() {
    if m.reliable { client.send_reliable(&m.data)?; } else { client.send(&m.data)?; }
}
while let Some(e) = chat.poll(now_ns) {        // fetch them all, also those the app has no use for
    if let Event::Speaking { peer, on, .. } = e { /* show it */ }
}
chat.play(&mut loudspeakers);                  // left and right, any number of frames
```

The server:

```rust
use jflib::voice::{Everyone, Relay, RelayConfig};

let mut relay = Relay::new(RelayConfig::DEFAULT);
relay.join(conn, player, room, true);          // who takes part, in which room
relay.message(conn, &data, now_ns, &mut Everyone);
while let Some(m) = relay.take_out() { /* send m.data to m.conn */ }
```

## Privacy

`Chat::wants_microphone` says when the microphone is needed; an app that opens its capture only then
has it closed while nobody holds the key. Over a connection that is not encrypted neither side sends
speech unless the app allows it. The relay can hear nothing, because it does not decode, but speech is
not end-to-end encrypted: whoever runs the server could.

## Platforms

All of JFLib's. The microphone, the loudspeakers and the connection are the app's: see
[`jflib-plat`](https://crates.io/crates/jflib-plat) and
[`jflib-netchan`](https://crates.io/crates/jflib-netchan) for what each platform has.

## How to get it

Like all of JFLib, the crate comes through the one dependency
[`jflib`](https://crates.io/crates/jflib), as `jflib::voice`. All of JFLib's crates share one version
and are released together.

## What's new in 0.2.3

This crate is new: voice chat for games and apps. `Chat` is a client with push to talk or voice
activation, volume and place for each speaker, `Relay` the server that decides who hears whom;
speech takes 8 to 32 kbit/s, and lost packets are covered. Everything is in the
[changelog](https://docs.rs/crate/jflib-voice/latest/source/CHANGELOG.md).

## Documentation

- [Voice chat](https://github.com/JFLibrary/JFLib/blob/main/docs/VOICECHAT.md) (German): the model,
  the codec, the wire format, the limits, the tests and the measurements
- [API reference](https://github.com/JFLibrary/JFLib/blob/main/docs/API.md#voice): every public item
  of `voice`, also on [docs.rs](https://docs.rs/jflib-voice)

## License

MIT or Apache-2.0, at your choice.
