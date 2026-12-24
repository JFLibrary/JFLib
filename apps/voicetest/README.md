# Sprach-Test

The tests and the measurements of the voice chat ([VOICECHAT.md](../../docs/VOICECHAT.md),
[lib/voice](../../lib/voice/README.md)). A console program without a window for Windows, Linux and
macOS. It opens no microphone and no loudspeaker (its PERMISSIONS name neither): the speech is
computed (`src/say.rs`, a small formant synthesiser), what comes out is compared with what went in
(`src/measure.rs`).

## Run

```sh
python build_rs.py test voicetest                       # tests/check.uis: --check (all groups)
python build_rs.py run voicetest -- --test relay        # one group: codec front jitter relay chat net;
                                                        # --quick: a tenth of the long loops
python build_rs.py app voicetest --release
build/release/win/voicetest.exe --bench                 # the times of VOICECHAT.md
build/release/win/voicetest.exe --wav DIR               # the test voices as files, for ears
```

| Group | What it tests |
| --- | --- |
| `codec` | packets of a constant size; what is left of four voices at 16, 24 and 32 kbit/s and with 5, 10 and 20 % of the packets lost; the tables' checksum; damaged and made-up packets |
| `front` | speech is told from noise, loud and quiet voices come out alike, rumble goes |
| `jitter` | packets in order, lost, late, in bursts, out of order; pauses; nonsense |
| `relay` | rooms, channels, mutes, the app's rules, the limits of speakers and listeners, malformed messages |
| `chat` | clients and a relay on a simulated network: what was said is heard; the modes, volume, place and filter of a speaker, the server's mute, no encryption |
| `net` | `game::net`, the app's own messages and the voices on one netchan connection, over UDP and a WebSocket on localhost (in real time, about 8 s) |
