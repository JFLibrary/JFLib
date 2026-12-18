# Sprachchat

A voice chat room in a window, the example of [lib/voice](../../lib/voice/README.md)
([VOICECHAT.md](../../docs/VOICECHAT.md)): one opens a room, the others join it at its address. For
Windows, Linux and macOS.

- **Push to talk** (hold V), **voice activation** or an **open microphone**; the meter shows what the
  microphone hears. It is opened when somebody talks for the first time and stands still whenever
  nothing would go out.
- **Everybody in the room** with a dot while he speaks, and for each of the others a level, a volume (0 to
  200 %) and a mute.

`src/room.rs` is everything an app needs around `lib/voice`: the connection (netchan over UDP, encrypted), the
microphone (`plat::audio::Capture`), the loudspeakers (`Stream`), the list of names as the app's own messages on
the same connection, and the server of the one who opened the room, on a thread of its own. `src/main.rs` is
the window.

## Run

```sh
python build_rs.py run voicechat                        # open a room; start it again and join
python build_rs.py test voicechat                       # the window in a script, two people in one room
```

The address `127.0.0.1:7337` opens the room for this computer only, `0.0.0.0:7337` for the whole network: the
others then join at this computer's address, and its firewall has to let UDP on that port through. The connection is
encrypted, but whoever answers at the address is taken for the room's host: in a network you do not trust, somebody on the
way could be. An app that knows its host's key binds the connection to it (netchan's `ClientConfig::server_key`,
docs/VOICECHAT.md "Nur verschlüsselt"); this example does not. Wear
headphones, or the others hear themselves wherever the system has no echo canceller.

In scripts and with `jfgui_AUDIO_DRYRUN=1` the microphone hears silence (`jfgui_AUDIO_INPUT` names something
else: a tone, a WAV file), and scripts open no loudspeakers.
