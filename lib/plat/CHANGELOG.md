# Changelog of jflib-plat

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

### Added

- The system's sounds on macOS and iOS: `audio::sound` and `ui.beep` play the alert sound the user chose on macOS (false at alert volume 0) and a generated tone on iOS; message dialogs open without a sound there, as the system's own do
- Android: the keys of a hardware keyboard as on Windows and Linux: every key (F keys, Page Up and Down, the number block, Ctrl with digits and signs), pressed, repeated and let go each on its own, with its place (`KeyEvent::code`), the character of the layout, AltGr and dead keys; `plat::key_label` asks the keyboard used last. `Event::x` is the evdev code, 0 for the on-screen keyboard. The mapping is `android_key_event`, `key_code_android`, `key_android` (android_keys.rs, built on every target)
- Android: the mouse, the pen and the touchpad as on Windows and the iPad: every button of a mouse on its own (the side buttons are `BTN_X1` and `BTN_X2`), the wheel sideways and in fine steps, `E_LEAVE`, the pointer's shapes; a pen with pressure, tilt, hovering, barrel buttons and eraser end; two fingers on a touchpad scroll by pixels with a fling, a pinch is Ctrl and the wheel (Android 14). `pen_devices` counts them. The mapping is `AndroidPointer`, `android_pen_data` (android_pointer.rs, built on every target)
- Android and iOS: game pads (`pad_watch`, `pads`, `E_GAMEPAD`) in the layout of the other platforms. Android: the key and motion events of the pads the system knows, others by its general layout, a joystick with `mapped` false; the mapping is `AndroidPad` (android_pad.rs, built on every target). iOS: GameController, as on macOS
- Android: `win_pointer_lock` captures a mouse or a touchpad: `win_raw_motion_take` has its counts, without acceleration; `Unsupported` while neither is connected

### Changed

- Android: a pen no longer counts as a finger: it draws and drags like a mouse, as on Windows and the iPad, and scrolls through the scroll bar

### Fixed

- Android: the first key after a start by touch reaches the app (its view had no focus yet); two fingers on a touchpad no longer fling back or many times too far when their reports come in bunches
- (Windows, Linux) A finger's sample that waited longer than 5 s for the app keeps its age (`finger_event`; it counted as new, so a tap during a long stall looked like a long press). From `PD_AGE_MASK` (8191 ms) on the age says: that old or older
- `audio::Capture::device` names the microphone on iOS (it gave the loudspeaker's name)
- Sound and the microphone on Linux with a sound server that hangs: opening one gives up after a second (`AudioError::Unavailable`) and a stream whose server takes nothing is lost after some seconds; both waited forever, and the app with them
- Android: a mouse move no longer forgets a held Ctrl, Shift or Alt; a key of a hardware keyboard while the on-screen one composes writes the word first
- `audio::Stream::played` gives every frame the moment the stream is `State::Ended`; on Windows it was up to one device period (10 ms) short for a moment, on macOS and iOS it could stay a buffer short
- Browser: a second mouse button pressed beside the first reaches the app, and the first one comes up again (it stayed down); the eraser end of a pen stays an eraser while it moves; the window of the press keeps the pointer until the last button is up

## [0.2.3] - 2026-12-30

### Added

- `net::interfaces()` -> `Interface { index, name, up, loopback, multicast, addrs: [(ip, prefix)] }` (Windows GetAdaptersAddresses with OnLinkPrefixLength, Linux and Android SIOCGIFCONF / SIOCGIFNETMASK / SIOCGIFFLAGS, IPv6 from /proc/net/if_inet6 (Linux) and Bionic's getifaddrs (Android), Apple getifaddrs), `Interface::on_link(ip, scope)`, `ipv4()`, `net::in_prefix(ip, net, len)`; `UdpSocket::bind_shared(addr)` (SO_REUSEADDR, on Apple SO_REUSEPORT too: a port other programs hold as well; Windows' plain SO_REUSEADDR, not the SO_EXCLUSIVEADDRUSE of `bind`), `join_multicast` / `leave_multicast(group, &Interface)`, `set_multicast_interface`, `set_multicast_hops`, `set_multicast_loop`; `MDNS_PORT`, `MDNS_V4`, `MDNS_V6`, `is_mdns_group`
- the permission `net.mdns query|announce` (`policy::net_mdns_allowed(MDNS_QUERY)` / `net_mdns_allowed(MDNS_ANNOUNCE)`; both bits ask for announce, docs/PERMISSIONS.md "mDNS"): `UdpSocket::send_to` lets a datagram to an mDNS group go with `query` when its QR bit is clear and `announce` when set (a response from port 5353 to an address the socket heard from too), `bind_shared` on port 5353 needs `query` (or net.listen); a socket net.mdns alone allows answers its senders with mDNS responses only (no other UDP answers without net.listen), and only senders it heard from (a socket of a process without a manifest has no such proof: its datagrams go by net.connect, also in a plugin's scope later); 224.0.0.251 as an IPv4-mapped address counts as the mDNS group; announce grants query. The manifest checks (build_rs.py, jflib-build), the permission page ("Geräte und Dienste im lokalen Netz finden oder anbieten") and the packages: Flatpak --share=network, MSIX privateNetworkClientServer, macOS App Sandbox network.client and network.server, NSLocalNetworkUsageDescription on macOS and iOS, Android INTERNET
- `UdpSocket::set_recv_interface(on)` and `recv_from_on(buf, ms)` -> `(bytes, from, Option<interface index>)`: the interface a datagram came in by (IP_PKTINFO and IPV6_RECVPKTINFO with recvmsg on Linux, Android and Apple, WSARecvMsg through WSAIoctl on Windows); None where the system does not say; the sender is kept for answers as `recv_from` keeps it
- Windows: `set_frame_dark(dark)` asks DWM to draw the frames of the app's windows (the system's caption, Windows 11's border) in dark or light colours (`DWMWA_USE_IMMERSIVE_DARK_MODE`; 19 before Windows 10 20H1), at once for every window and for the windows made later before they are shown. How they look stays DWM's: the border's colour is the system's (an accent colour the user chose for title bars and borders wins), Windows 10 repaints a visible system caption only at the next activation change, and where DWM refuses both attributes (before Windows 10 1809) the frames stay as they are. Nothing on the other systems. `win_test(WT_DARK, w, ..)` reads the attribute back from DWM (not the colour on the screen), `win_test(WT_OS_BUILD, ..)` gives the build of Windows (plattest `--test frame`: hidden windows, then the theme of a `ui` window).
- `cursor_screen()`: the pointer on the screen (px, as `win_get_rect` gives a client origin), asked at any time, also while a window holds the capture: Windows; None on the other systems
- `boot_time_us()`: microseconds since boot with the time the machine slept counted (CLOCK_BOOTTIME on Linux and Android, where `time_us`'s CLOCK_MONOTONIC stands still asleep -- on an Android kernel without CLOCK_BOOTTIME `time_us`, the sleep not counted then; CLOCK_MONOTONIC on Apple, which goes on; GetTickCount64 on Windows; in the browser the page's performance clock, counted from the page's time origin rather than boot and with no promise about sleep). cas's remote lock measures its lease with it
- `TcpStream::write_now(buf)`: as much as the send buffer takes at once, perhaps nothing (0); it never waits; `TcpStream::write_all_by(buf, by)`: write_all with a deadline of its own
- `TcpStream::set_write_deadline(by)`: when every write has ended (`time_us`), beside the write timeout, which bounds each wait for room alone: `write_all` to a peer that keeps reading slowly ends there with TimedOut, and past it no write that keeps to it (`write`, `write_all`, `write_now`) begins -- `write_all_by` has its own in its place, `None` none; `write_deadline()` reads it
- Sound output on macOS and iOS through Core Audio's output unit (AUHAL on the default output device, following a new default device; RemoteIO with the app's audio session in category Ambient); before, these platforms returned `AudioError::Unavailable`. The system's own sounds on Apple stay unavailable (`sound()` false)
- (tests) `audio::Stream::renders()` (how often the platform asked a stream for frames) and `audio::mixer_state()` (the state of play()'s mixer stream)
- `screen::test_monitor()` and `screen::test_place(dx, dy)` (test aids): the monitor `jfgui_TEST_MONITOR` names (a monitor's name; on Windows also N for `\\.\DISPLAYN`) and a test window's place on it; on Windows a top-level `win_create` without a place opens on that monitor, and the colour pick's overlay covers only that monitor without taking the foreground
- (game 2 wave 5) `frameclock`: `refresh_clock() -> Option<RefreshClock>` (when the display takes its pictures: the compositor's period and the moment of a refresh on `time_us`'s clock; Windows, None elsewhere) and `precise_wait(on)` (the window loop's waits end within about half a millisecond of their deadline, through a high-resolution timer, without changing the system's clock; off by default)
- The microphone: `audio::Capture` (`open(&CaptureConfig { rate, channels, latency_ms, voice, name })`, `read`, `readable`, `clear`, `start`, `pause`, `state`, `level`, `latency_ms`, `captured`, `overruns`, `device`, `device_changes`) and `audio::capture_available()`: what the default microphone hears, converted to the rate and channels asked for, from a ring the app reads when it likes; `voice` asks the system for its echo canceller and what belongs to it. Windows WASAPI (the communications category), Linux a record stream of the PulseAudio server, the browser getUserMedia and an AudioWorklet, Android AAudio with the runtime permission RECORD_AUDIO, macOS and iOS Core Audio with NSMicrophoneUsageDescription. `CaptureState::Asking` and `Denied` are the user's part. Not heard with a real microphone yet: tested with fake inputs, with Chromium's fake device and (Linux) against a PulseAudio server made up for the test; Windows, Android, macOS and iOS are built, no more
- The permission `audio.input` (also after `ask`; `policy::audio_input_allowed()`, `audio_input_granted()`): without the line `audio::Capture::open` gives `AudioError::Denied` ("PERMDENY audio.input"); `audio.output` does not include it
- `jfgui_AUDIO_INPUT` names what a capture hears instead of the microphone (`silence`, `tone[:HZ]`, a WAV file, `none`, `asking`, `denied`); in a dry run (`jfgui_AUDIO_DRYRUN=1`, `audio::set_dry_run`, headless scripts) it hears silence
- `CAP_PRINT_PAGES`: this system prints jobs of several pages (`PrintDoc`); `CAP_PRINT` is `plat::print`, one page. On Windows, Linux and Android both, on macOS only the second, on iOS and in the browser none
- `jfgui_AUDIO_INPUT=device`: a `Capture` opens the microphone also in a headless run or a dry run, where it hears silence otherwise
- `plat::process::Command::spawn_pty(cols, rows)` -> `Pty`: a program in a terminal of its own (Linux and macOS a pseudo terminal, Windows ConPTY from version 10 1809; Android ENOTSUP): `read`, `write`, `resize`, `ended`, `foreground` (what a shell runs), `id`; a thread of its own waits for output and calls `plat::wake`, unread output is bounded, dropping it hangs up. Tested on Linux, Windows 11 and macOS 27

### Changed

- `net::UdpSocket::bind`: a client's IPv6 socket (the unspecified address, port 0) is dual-stack on every target (IPV6_V6ONLY off), as Linux and Apple make it by default; on Windows such a socket reaches IPv4 addresses now (QUIC's move to a server's IPv4 preferred address from an IPv6 socket); a socket that cannot be made dual-stack is an error
- Android: apps target API 36 (Android 16), as Google Play asks. Back reaches an app that wants it (`plat::back_trap`) through an `OnBackInvokedCallback` from Android 13 on, as a key and as a gesture; while the app does not want it, the system shows its preview of what lies behind the app. The manifests set `android:enableOnBackInvokedCallback`; an app with a manifest of its own should add it

### Fixed

- macOS and iOS: `fs::read_dir` and `fs::Dir::read_dir` return None when `readdir` fails; they took the failure for the end of the folder and returned a list that could lack entries (datastore removes the files of 0.2.2 by such a listing).
- Android: `read_file` reads files whose size it cannot ask for. It took the length from `lseek(SEEK_END)` first, which the files of /proc refuse (their seq_file allows SEEK_SET and SEEK_CUR only), so `read_file("/proc/self/status")` gave None. It now reads until the end, the buffer doubled while full, as on Linux (U25, found by review: fuzzkit's memory bound read nothing there and passed)
- `net`: a wait with a timeout (accept, connect, read, write, wait_readable) that a signal interrupts goes on with what is left of it; on Linux, Android and Apple it began again with the whole time
- `net::TcpStream::write` and `write_all` with a write timeout (`set_write_timeout`) no longer block past it. After the wait for room the send was a blocking one: when it held more than the free room of the send buffer, it waited until the peer had taken all of it, however long, so a peer that stopped reading (a stalled server during an HTTP upload, a TLS or WebSocket write) held the call forever. A write with a timeout now sends only what the socket takes at once and returns that count (Linux and Android `MSG_DONTWAIT`; Windows and macOS / iOS non-blocking for the time of the send: Winsock has no `MSG_DONTWAIT`, and XNU ignores it while it waits for room); when nothing went it waits again within the same timeout. The timeout still bounds each wait for room, not the whole write: a slow peer that keeps reading gets everything. On Windows such a send takes at most 256 KiB at a time: Winsock takes a non-blocking send whole whenever the socket has room, however large, so after a write of 24 MiB the next one waited until the peer had read nearly all of it, past its timeout although the peer kept reading. There the mode is the socket's, so a stream's sends take turns while one of them holds it (another send would find it non-blocking or turn it back under the timed one); a write with a timeout waits for its turn only until its end (past it TimedOut, also when the turn came as it woke). `read` waits out the would-block that a recv beginning during such a send meets on Windows and Apple. Without a write timeout the send blocks as before
- Android: a field the app draws itself (`ui.richtext`, `ui.code_editor`, a canvas with `ime_inline`) gets the on-screen keyboard as on iOS: with no text box published the host (`GalleryInputConnection`) hands the composition over as the field's preedit (`jfgui_preedit`) and the committed text as typed text; deleting past the composition and Enter are keys. Before, every edit of the keyboard was dropped there
- `capabilities()` on macOS and iOS reported every service of Windows and Linux: it no longer reports `CAP_NATIVE_PLUGINS` there (nothing loads them), and on iOS none of `CAP_PRINT`, `CAP_SHELL_INTEGRATION` and `CAP_LOCAL_IPC` (a socket's path in the app's folder is too long there)
- Windows: a stack overflow under the crash guard of plugins could end the program with an access violation instead of `GK_STACK`, and an unguarded one without a crash report, on processors with a large register state (AVX-512, AMX): Windows had no room left on the stack to call a handler. Every thread keeps 32 KB for it now (`SetThreadStackGuarantee`)
- Android: `plat::delete` of a link to a folder failed, and that of a link to nothing; it deletes the link now, as on the other systems
- Android: `net::interfaces()` and `net::local_addrs()` know the IPv6 addresses in an app too (Bionic's `getifaddrs`; an app may not read `/proc/net/if_inet6`)
- `write_stdout` is a function of this crate (it was a re-export of `rt::os::write_stdout`; path and signature are the same) and writes to standard error while a protocol has standard output: during `agent_io::serve_stdio`, and in an app started with `--agent-json` or `--agent-mcp` until the process ends

## [0.2.2] - 2026-12-02

### Added

- (G7d) `plat::net` on every target: the addresses (`IpAddr`, `SocketAddr`, `ip_scope_parse`, `if_index`), `NetError`, `NetErrorKind`, `NetResult` and `host_port` also in the browser and on Android; sockets, names and interfaces stay Windows', Linux's and Apple's.
- (G7d) The browser's WebSocket: `plat::net::WebSocket` (`connect` / `connect_with(url, WsLimits)`, `state`, `send_text`, `send_binary`, `recv` without blocking, `close`, `close_info`, `protocol`, `pending`), `WsState`, `WsMessage`, `WsLimits` (a message and the bytes queued for the app; more close the socket, 1009 in `close_info`), `WS_MAX_SOCKETS`. ws:// and wss:// URLs, and "/path" for the page's own server (`jfgui_PAGE_ORIGIN`, which the worker sets). The page's own server needs no `net.connect` rule (`is_page_server`, `page_origin`: the origin the worker reported at the start; the app's `setenv` does not move it). The worker holds the browser's WebSocket objects (request `REQUEST_WEBSOCKET` 32 with the socket's id, the host's events through `jfgui_ws`), so frames never pass the page; a burst of them wakes the app once (`plat::wake`, E_WAKE).
- (G7d) `policy::net_host_allowed(host, port)`: a connection to a host as written, name or address, against the `net.connect` rules (the browser's WebSocket asks it before it connects; a refusal is `NetErrorKind::Denied`). IPv6 rules now parse in the browser and on Android too.

- `fs::fd_path(&File)`: a path that leads a program this one starts (QEMU given a disk file made
  through a `Dir`) to the open file itself, whatever its name has become or was put in its
  place. Linux `/proc/<pid>/fd/<n>`, valid while the file stays open; None on Windows and macOS.
- `SysSettings::wheel_lines` and `wheel_chars`: what a notch of the wheel scrolls (Windows
  `SPI_GETWHEELSCROLLLINES`, `WHEEL_PAGE` for a page, and `SPI_GETWHEELSCROLLCHARS`; KDE's
  `[KDE] WheelScrollLines` of kdeglobals; 3 elsewhere), `wheel_amount`, the overrides
  `jfgui_WHEEL_LINES=N|page` and `jfgui_WHEEL_CHARS=N`; Windows reports a change of them as
  `E_SETTINGS` with `SET_OTHER`.
- `E_WHEEL`'s `btn`: `WHEEL_FINE` -- the 120 a notch in fine steps (Windows: a delta that is no
  multiple of 120 or one from a touchpad by `GetCurrentInputMessageSource`, over popups too;
  Wayland: `axis_value120` that is no multiple of 120) -- and `WHEEL_PIXELS` -- data in physical
  pixels (Wayland's continuous axes, the fraction kept for the next frame; macOS' precise
  deltas).
- (E2) The keyboard layout's character of a key event in `Event::y` of `E_KEY_DOWN` /
  `E_KEY_UP`, above the location: `key_y`, `key_location`, `key_char`, `key_dead`, `KEY_DEAD`.
  It is what the key gives with Shift, Caps Lock and AltGr but without Ctrl, Alt and the
  Windows / Super key: Windows through `ToUnicodeEx` without touching the keyboard state (10 1607
  and later), Linux from the keymap (`xkb_key_y`, X11 and Wayland), macOS
  `charactersIgnoringModifiers`. `key_char_test` and `key_layouts_test` (Windows) for plattest.
- Whether a process runs: `plat::process_alive(pid)` on every target (Windows `OpenProcess` and a
  wait of 0 ms, Linux, Apple and Android `kill(pid, 0)`; a process of another user counts, the
  browser has none), `plat::process_id()` for apps without std and `process::Child::id()`.
  docs/GUIDE.md section 17.
- (G7a) The pointer lock and raw relative motion of a window: `win_pointer_lock(w, on)`, `win_pointer_lock_state(w)`, `win_raw_motion_take(w)`, `PointerLock` (Off, Pending, Locked, Unsupported, Refused), the events `E_POINTER_LOCK` and `E_RAW_MOTION` (one until the motion is taken). Windows: Raw Input (`WM_INPUT`, absolute devices as pixels), the cursor clipped to the window's middle and hidden, back where it was afterwards; Wayland: `zwp_pointer_constraints_v1` and the unaccelerated motion of `zwp_relative_pointer_v1` (Unsupported without one of them); X11: XInput 2 `XI_RawMotion` and a confined grab with no cursor; macOS: `CGAssociateMouseAndMouseCursorPosition` and the events' deltas; the browser: `requestPointerLock` on the canvas (`unadjustedMovement` where there is one) from the user's press; Android and iOS: Unsupported. Esc (then no key of the app), the focus going elsewhere, minimizing and closing always let it go. Decoders and test aids for plattest: `raw_mouse_decode`, `raw_abs_delta`, `xi_raw_decode`, `wl_fixed`, `pointer_lock_test`, `raw_motion_test`, `pointer_lock_key_test`, `wl_test_lock`, `x11t::lock_setup`. docs/GUIDE.md section 39
- (G7a) Where a key sits, the same on every platform: the USB HID usages of the keyboard page as `KC_*`, `key_code(scancode)` / `key_scancode(code)` for this platform's `Event::x` of a key event, the tables `key_code_set1` (Windows' scan codes), `key_code_evdev` (Linux) and `key_code_mac` (macOS' key codes, the ISO keyboard's swapped pair handled), `key_code_name` / `key_code_from_name` (the browser's `KeyboardEvent.code`), `key_label(code)`: what the current layout prints on the key (Windows, Linux, macOS). `Event::x` of a key event now carries the usage on macOS, iOS and in the browser (it was 0 there); macOS' modifier keys carry their side (`KL_LEFT` / `KL_RIGHT`). build_rs.py check compares the browser host's code table with lib/plat/keycode.rs
- Android has real threads (docs/ANDROID.md, AN1): `thread_spawn`, `Thread::join` and `Sem` over Bionic's pthreads and futexes, `plat::sync` with Linux's futex code, the pool of Windows, Linux and Apple (`parallel_for`, `Job`, `thr_count()` = `cpu_count()`, `render_par` in bands), task's blocking pool and `aio` on threads instead of between frames on the UI thread, their workers below the UI thread (nice 10, Android's `THREAD_PRIORITY_BACKGROUND`); `cpu_count()` (sysconf), `mem_total()` (/proc/meminfo), `thread_yield()`, a `sleep_ms()` that sleeps, `cpu_brand()` from /proc/cpuinfo; `capabilities()` reports `CAP_THREADS`. `wake()` from any thread writes an eventfd that the UI thread's looper watches (android/bridge.c, `ALooper_addFd`): a frame comes at once instead of with the idle host's next tick (up to 250 ms)
- (AP9) The iPad (docs/APPLE.md AP9): the app's menus in the menu bar of iPadOS through `UIMenuBuilder` (`plat::sysmenu` on an iPad under UIKit: the app delegate builds the main menu, the app's menus between the application menu and Window, the system's File, Edit, Format and View menus gone; rows with a key as `UIKeyCommand`, also in the overview while Command is held; separators as inline groups); `sysmenu_window_row()`: whether the window keeps its own menu row as well (true on the iPad, whose bar hides until revealed; false on macOS); an empty `sysmenu_set` takes the menus out again
- (AP9) The iPad's pointer: a trackpad's or mouse's pointer without a button moves the mouse (`UIHoverGestureRecognizer`; the Apple Pencil's hover a pen without pressure), two fingers on the trackpad and a mouse wheel are `E_WHEEL` in physical pixels (`WHEEL_PIXELS`), a trackpad's pinch is Ctrl + wheel as on the Mac; none of the recognizers takes or delays a finger. Info.plist names `UIApplicationSupportsIndirectInputEvents` (tools/apple.py), so clicks of a trackpad or mouse arrive as the mouse, no longer as a finger
- (AP9) The iPad's window sizes: the canvas follows Split View, Slide Over, Stage Manager and the keyboard as before, an iPad's screen now at its full 2 px per point (up to 2752 px on the longer side instead of 2048, which made every iPad's picture soft); no "Done" bar above an iPad's keyboard (it has its own key); `jfgui_IOS_WINDOW=WxH` puts the window at that size inside its scene (a look at those sizes without dragging); test aids `ios_pad_view`, `ios_pad_window`, `ios_pad_keyboard`, `ios_pad_rotate`, `ios_pad_menu_build` (the main menu built with a stand-in for UIKit's builder: iPadOS builds its own only when the menu is needed), `ios_pad_menus`, `ios_pad_menu_choose`, `ios_pad_pointer`
- (G7a part 2) Game pads in one layout on every platform, the W3C Gamepad API's standard mapping: `pad_watch(on)`, `pad_watching()`, `pads()` (the connected pads with the buttons that went down and up since the last call), `pad(i)`, `Gamepad` (index, name, `PadStyle`, 17 buttons with analog values, `pressed`, `down`, `up`, two sticks in -1..=1 right and down positive), `PadState`, `PAD_A` .. `PAD_HOME`, `PAD_LX` .. `PAD_RY`, `PAD_TRIGGER_PRESS`, the event `E_GAMEPAD` (`PADEV_STATE`: one until `pads()` is called, `PADEV_CONNECT`, `PADEV_DISCONNECT`). Windows: XInput (xinput1_4.dll, else xinput9_1_0.dll, the guide button through XInputGetStateEx), Xbox-compatible pads; Linux: evdev, the nodes of game controllers the user may read, Xbox, PlayStation, Nintendo and simple HID pads mapped, inotify for new ones (a Flatpak needs `--device=input`); macOS: GameController's extendedGamepad with its connect and disconnect notifications; the browser: the Gamepad API polled by the page every animation frame (service 33, `jfgui_pad`); Android and iOS: none (`pad_watch` says false). The native backends are polled from the window loop's wait (every 4 ms while a pad is connected); pads report nothing held while no window of the app is active. Decoders and test aids for plattest: `xinput_map`, `xinput_decode`, `EvdevPad`, `AbsInfo`, `evdev_is_pad`, `web_pad_decode`, `pad_style`, `pad_vendor_of_id`, `pad_button_name`, `pad_test_connect` / `_state` / `_disconnect` / `_reset` / `_focus`, `pad_poll_test`, Windows `xinput_test_feed` / `xinput_test_end`, Linux `evdev_test_attach` / `EvdevTestNode`, macOS `gc_test_pad` / `gc_test_disconnect`. docs/GUIDE.md section 39
- (G7b) `audio::Voice::set_gains(left, right)` and `play_gains(&Sound, left, right)`: the gains of the left and the right channel of a voice of the shared mixer (lib/game's spatial audio pans with them; a far sound starts quiet); `set_volume` sets both as before. `MixTest` (hidden, for tests): the same mixer without a device, buffer by buffer
- plat::inst for a setup for all users: Root (User = HKCU, Machine = HKLM) and reg_create_in, reg_delete_in, reg_delete_tree_in (the same names allowed as reg_delete_tree), reg_delete_value_in; known_folder 2, 3 and 4: the desktop and the Start menu's programs of all users, C:\Program Files; run_cmdline_wait (start and wait, the exit code). run_cmdline takes the whole command line (CreateProcessW's 32767 characters, it was cut at 520) and starts the program outside a job of the setup when the job lets it go
- `plat::share(&Share)`: the system's share sheet hands a title, a text, a link and files to another app (Windows DataTransferManager, macOS NSSharingServicePicker, iOS UIActivityViewController with an iPad popover at `Share::anchor`, Android a chooser for ACTION_SEND through GalleryFiles, the browser `navigator.share`; Linux none); `share_poll()` answers once SHARE_DONE / SHARE_CANCELLED / SHARE_FAILED, `CAP_SHARE` says where it exists; `Share::files` takes paths or names with a scheme (`data://`), the system's sheets get the path behind them
- iOS: `plat::inhibit(INHIBIT_IDLE)` keeps the screen on (UIApplication's idle timer off while a guard lives; INHIBIT_SUSPEND alone stays None), the system's text size (Dynamic Type) is `SysSettings::text_scale`, and files and folders chosen in the system's picker open again after a new start (bookmarks kept in the app's container)
- UDP answers without net.connect: with a PERMISSIONS file a UdpSocket whose address net.listen allows (a fixed port through the check, port 0 when a rule covers it, looked at quietly) may send to the addresses it received a datagram from in the last 60 s; every other datagram still needs net.connect. net::AnswerSet keeps at most 1024 senders per socket (two generations of 512), so forged source addresses cannot grow it; only a datagram renews an address. UdpSocket::answers_to, answer_peers, policy::net_listen_granted. Without a manifest nothing changes. apps/game1-server/PERMISSIONS drops net.connect *:* (keeps localhost for --check)
- New permission key gamepad: with a PERMISSIONS file plat::pad_watch (and ui.gamepads) reads game pads only when the manifest lists gamepad; otherwise pad_watch says false and opens nothing, PERMDENY gamepad (once: ui.gamepads asks once). ask gamepad asks at the first call, ui.gamepads starts watching in the frame after a yes (policy::gamepad_allowed, gamepad_granted). Without a manifest pads work as before; a test script's pads need nothing. The packages map it: Flatpak finish-args --device=input only with gamepad (Flatpak 1.15.6 and newer; tools/package.py writes only the manifest when the local Flatpak is older, which refuses the option), MSIX and the macOS sandbox add nothing. inputtest lists it
- certs: `verify_tls_server_roots(chain, host, roots, time)`, the system's checks with only these CAs as trust anchors, nothing fetched, no revocation (Windows: a chain engine with an exclusive root store that takes CA certificates as anchors too; macOS and iOS: `SecTrustSetAnchorCertificatesOnly`); an empty host checks no name. On Linux `root_bundle` takes the file `SSL_CERT_FILE` names instead of the distribution's bundle and adds the files in the folders of `SSL_CERT_DIR`, as OpenSSL does
- certs: `verify_tls_server_chain(chain, host, ocsp, extra, time) -> Option<Result<Vec<Vec<u8>>, Refused>>`: `verify_tls_server`, and on a yes the chain the system built (DER, leaf first, up to the root or extra CA it trusts, a root the server left out included): Windows the first simple chain of CryptoAPI's chain context, macOS and iOS `SecTrustCopyCertificateChain`; None on Linux and Android
- `screen::pick_start` and `screen::capture_start` on macOS: the pick through the system's loupe (NSColorSampler, no right needed; the colour in sRGB, Esc is `Cancelled`), pictures through ScreenCaptureKit (macOS 15.2 and later, before `CGWindowListCreateImage`) in sRGB -- they need the user's screen recording right for the program (else `Denied`, and the system's dialog once); `pick_test_point` answers from a picture there too; `mac_screen_access()` (tests) says whether the program has the right
- Android (docs/ANDROID.md AN2): `plat::net` with sockets (TCP, UDP, IPv4, IPv6, timeouts: the Linux calls with rt::kernel's numbers), names through Bionic's `getaddrinfo` (netd: private DNS, VPNs, the app's network), the interfaces without netlink and MAC addresses, `hostname`; `NetError::no_internet()`: an app whose manifest lacks `android.permission.INTERNET` gets `NetErrorKind::Denied` with the code `socket()` gave (EACCES, or EPERM from netd's eBPF program on Android 15) and a message that names the manifest, a failed lookup too. `plat::certs` on Android: `root_bundle()` from the system's CA folder (`ANDROID_CA_DIRS`: Conscrypt's APEX, else the system image's; `android_ca_dir()`), only the system's CAs; `net.connect` / `net.listen` are enforced there. Unix sockets wait for `plat::fs` (AN3)
- `plat::scan`: the system's scan dialog -- `scan_start(title)` opens it, `scan_poll()` answers once with `Scanned { name, data }` (the file as the scanner wrote it, PNG by default) or `ScanError::Cancelled` / `Failed`, `scan_open()`, `scan_available()`; macOS through ImageKit's device browser and scanner view over ImageCaptureCore (local and network scanners), Windows and Linux `Unavailable` until WIA and SANE follow
- Android has `plat::fs` and `plat::watch` (docs/ANDROID.md, AN3): Linux's code (the kernel's calls through `rt::os`) on the names of android_files.rs -- `/config`, `/data`, `/cache`, `/tmp`, `/documents`, `/imports` and the rest of `/` are the app's storage, `/system`, `/product`, `/proc` and the system's other folders their real paths, also for `read_file`, `dir_list` and the other file functions; `\` separates as in those names. `Dir` opens component by component and never tries `openat2` there (the app's seccomp filter ends the process with SIGSYS on x86-64); an absolute link target is kept as its real path and read back as its name; `local_zone_id` from the property `persist.sys.timezone`; `watch` with inotify; `File::create_new` (`O_EXCL`). `fs::hard_link` is false on Android: SELinux refuses apps every hard link
- Android prints (docs/ANDROID.md, AN4): `plat::print` and `PrintDoc` hand the job's PDF to the system's `PrintManager` (android/GalleryPrint.java, a `PrintDocumentAdapter` that passes the PDF on as it is); its dialog -- a printer or "Save as PDF", paper, copies, pages, a preview -- comes after the call returned (0: the dialog has the job; the UI thread must not wait). `PrintDoc` there takes the pages into one PDF (`pdf_native`) and opens the dialog at `end`; a program without the Java host answers `ERR_UNSUPPORTED`; the test variant `jfgui_PRINT_TO` as elsewhere. `capabilities()` reports `CAP_PRINT` and `CAP_SYSTEM_FONTS` on Android
- Android's system fonts (docs/ANDROID.md, AN4): `policy::font_dirs()` is `/system/fonts`, `/product/fonts` there, and an app with a manifest may read `/system/etc/fonts.xml`; `process` and `service` are modules on Android too and answer "not supported" (every start `process::ENOTSUP`, the service manager an error text, a service `NotInstalled`), so apps build for every target without a cfg of their own
- inst::reg_exists_in, reg_get_sz_in (reading the registry) and secure_dir (a folder for all users: the administrators as owner, a DACL of its own)

### Changed

- (E2) `Event::y` of key events carries the key's character above its location: code that
  compared it with a `KL_*` takes `key_location(y)`.
- Wayland's touchpad (its continuous axes) and macOS' trackpad deliver `E_WHEEL` in physical
  pixels with `WHEEL_PIXELS` instead of 120ths (Wayland: 12 a pixel, macOS: 3 a point).
- The browser: `win_state(0)` reports `WST_MAXIMIZED` instead of `WST_CSD`, as on Android and
  iOS: the main window fills the page's canvas and needs no title bar. On every canvas host (the
  browser, Android, iOS) window 0's place and size follow the host alone: `win_set_rect(0, ..)`,
  `WCMD_MAXIMIZE` and `WCMD_RESTORE` leave it.
- The PDF streams of `print` are compressed with `compress::zlib` without any hook (the same bytes as with the hook that ui set until now); before, a program without ui wrote uncompressed streams. The hook goes through a lock instead of an `unsafe` transmute.
- The readers of other programs' data that only Windows used, CF_UNICODETEXT and the DROPFILES block of a drop, are portable code (clipdrop.rs) and run through the fuzz checks on every OS; Windows' clipboard and drops read the same as before. plat::fuzz (hidden, no API) reaches these readers, the D-Bus decoder and the Wayland event decoder with any bytes
- Windows: plat::assoc::browser_request finds a web browser registered for all users (RegisteredApplications below HKLM) as well as one of the user's
- `net::resolve` answers a name under .localhost (app.localhost) with the loopback addresses, as "localhost" itself and as netio::dns does on Linux (RFC 6761 6.3): on Windows such a name went to the system resolver and needed a net.connect rule of its name, so the same app resolved it differently by system (and since netio::dns asks plat on macOS and iOS, there too); written absolute (app.localhost.) as well, and a net.connect rule of the name (app.localhost:8080) covers the loopback addresses of the answer
- certs: `verify_tls_server(chain, host, ocsp, extra, time)` answers `Option<Result<(), certs::Refused>>`, the reason (`certs::Reason`: `UnknownCa`, `Expired`, `Name`, `Revoked`, `Usage`, `Other`) and the system's own words with its code, instead of a text alone; it checks the extra CAs (a company CA) under the system's policy (Windows: once more with them as CryptoAPI's only roots where its own give no path; macOS and iOS: `SecTrustSetAnchorCertificates` beside the system's), hands the system the stapled OCSP response and the time to check at (Windows: `CERT_OCSP_RESPONSE_PROP_ID` on the leaf, its revocation from the staple and what Windows has cached, nothing fetched for it, revocation not known is no refusal; macOS and iOS: `SecTrustSetOCSPResponse`, `SecTrustSetVerifyDate`), takes a name with the trailing dot or an IPv6 address in brackets, and speaks English

### Deprecated

- `set_print_deflate`: compress::zlib is the default; the hook still replaces it.

### Fixed

- `parallel_for` with the feature `unwind`: a panic in an item of the calling thread cancels the job and waits for the workers before it unwinds. Caught with `catch_unwind`, they went on using the freed job.
- Windows: the open dialog's result is split into a folder and names only when it is such a list. One file chosen with multiple selection on came back with the rest of a longer suggested name as a second file.
- Linux: reading the clipboard or a drop from another program ends after 30 s in all (Wayland, X11 with INCR). The 3 s deadline started anew with every piece, so a program sending slowly froze the app for as long as it liked.
- macOS: a GUI app catches SIGTERM with a handler that does nothing instead of ignoring it (the dispatch source reports it as before). Its child processes inherited the ignored signal and could not be ended with a plain kill.
- Android and macOS with std: `read` / `write` (Android) and `free` (macOS) declared with `void *`
  buffers as libc and std declare them (the clashing declarations warned); the workspace no longer
  lists the apps' style crates it never uses (`unused workspace dependency` on every target); iOS no
  longer warns of the unused `objc_msg_super`.
- Windows: a service whose `run` ends with an error code is started again, as systemd
  (`Restart=on-failure`) and launchd (`KeepAlive` with `SuccessfulExit` false) do it.
  `service::install` set the failure actions but not `SERVICE_FAILURE_ACTIONS_FLAG`, without
  which they only follow a process that ends without reporting `SERVICE_STOPPED`, and
  `run_service` does report the stop (with error 1066), so the service stayed stopped. A stop
  that was asked for is reported without an error whatever `run` returned, so it is never
  answered with a restart. Services installed before keep their setting until they are installed
  again.
- `a11y::Node::offset_at` walks the text once; char_rect for every offset counted from the start each time (quadratic: a screen reader's hit test on a long text box hung).
- Windows: the backup of a file association's registry keys walks them with a list instead of recursion (keys nest up to 512 deep, each level held a 32 KB buffer on the stack).
- `plat::date()` and `plat::unix_time_ns()` on Android: the system's clock (Bionic's CLOCK_REALTIME, UTC as on Linux) instead of the browser's host calendar, which no Android host sets -- every Android app saw 1970-01-01 00:00 UTC (found by plattest in AN0, docs/ANDROID.md)
- Windows on ARM64: function pointers that plat looks up once (GetProcAddress: the drop functions of shell32, the pointer and touch functions of user32, Shell_NotifyIconW, GetDpiForMonitor) are published with Release and read with Acquire; with Relaxed another thread on a weakly ordered CPU could see the last of the three pointers of WM_DROPFILES before the first (docs/ARM64.md, ARM7). The cooperative Job of the browser and of Android hands its items' results to a thread that polls done() or items_done() (Release / Acquire)
- Linux D-Bus: a message over 1 MiB, a big-endian one or one this reader cannot read is skipped; it closed the connection for good, so any client of the bus could cut off sleep, settings, IME and tray messages with a message of 2 MiB.
- Linux: the agent control socket lives in $XDG_RUNTIME_DIR/jfgui-agent when that is set (another user could make /tmp/jfgui-agent-<uid> first and so block it); tools/jfgui-agent.py looks in both.
- Linux: `spawn_self` / `restart_self` fork twice, so no zombie stays behind while the app runs on, and a failed exec comes back as -1 (it was invisible).
- Linux portal: the receive buffer grows for a long Response (a multiple selection of up to 4096 files; over 64 KiB it was lost), and a print connection still open is closed before another portal call instead of losing its descriptor.
- X11: the end of a clipboard transfer whose requestor was the root window no longer clears our event mask on it (work area and Xft.dpi changes stopped arriving). Wayland: a finger or pen on a popup no longer marks the popup as the pointer's (later mouse positions were off), and a transfer to a client that reads nothing gives up after 30 s instead of holding its slot.
- Windows tray: the symbol's window is a hidden top-level one, so TaskbarCreated arrives and the symbol comes back after Explorer restarts (a message-only window gets no broadcast); a notification's balloon or that message arriving while Shell_NotifyIconW runs on the same thread is handled afterwards instead of spinning on the tray's lock for good.
- Windows: the colour pick ends as cancelled when its overlay is closed from outside (Alt+F4); it stayed open for good and every later `screen::pick_start` was refused.
- Windows clipboard: another program's block (up to 1 GiB) is copied with an allocation that may fail (no room: nothing read) instead of ending the process.
- `ime_commit_text` takes text of any length (up to 16 MiB): what the queue of 16 commits cannot hold yet waits and follows as the app takes them; a paste or dictation over 64 KiB was cut there without a word (iOS, macOS while composing, Linux IBus, the browser).
- `AtomicFile` on a folder mount (Linux, macOS) keeps the file's permission bits (a 0600 file became 0644); a systemd unit's Description has every control character as a space (a \r let it add directives).
- Android: a text longer than 256 KiB goes to the keyboard as a window of 192 KiB around the caret, and its edits are put back into the whole text: such a text gave the keyboard no copy, and its next key replaced the text by an old one.
- Windows: files and folders made by `fs::write_file_private` and `fs::mkdir_private` grant the user the process runs as by name, besides SYSTEM, the administrators and the owner. Made by a process run as administrator, their owner is the administrators' group, and the same user without administrator rights could no longer open them.
- iOS: a text box of no width or height no longer panics when UIKit asks for the position at a point (VoiceOver, the space bar's trackpad): clamp got a minimum above its maximum.
- Wayland: an event for an object that is already gone closed only the first 8 of its file descriptors, the rest stayed open; every one is closed now. The event arguments are decoded by a pure function (decode_args), which the fuzz checks reach; a message that does not hold what its signature says ends the connection as before (ROADMAP section 13, U6)
- `net::resolve` on Windows, macOS and iOS keeps the zone of a link-local IPv6 address the system resolver returns (sin6_scope_id; a name under .local often has one): the addresses came back without it, and a connection to them failed
- iOS: a change of dark mode, contrast, motion or text size while the app ran never reached it (no E_SETTINGS): the host now marks the app as started when UIKit takes over
- `win_test_composed(w)` (test aid): window w's client area as the system composes it, PrintWindow with `PW_RENDERFULLCONTENT` on Windows (the GPU child's swapchain too, nothing of what lies on top: other windows, overlays that take no clicks, shadows; None on the other systems). With it ui's `gpu expect screen` no longer fails where an overlay such as Discord's or the GPU driver's draws over a script's window, which hit tests (`WT_FROM_POINT`) pass through. docs/GPU.md
- policy on Android: the thread id of the asking thread (`plat_tid`) and other threads waiting for an answer, as on the other systems; with threads since AN1 every thread had id 0 there, so a plugin's scope could have covered other threads
- Android: `plat::mkdir` over an existing file reported success (docs/ANDROID.md, AN0 finding 2)
- Linux gamepads: a pad that goes makes the next poll look at /dev/input again (one plugged in again between two polls under the same eventN was not opened until another node came); without inotify every look tries the skipped nodes again (one refused before udev gave the seat its rights stayed ignored). share(): Windows before 10 2004 (no ShareCanceled) answers SHARE_DONE once the sheet has its items, macOS refuses a window not on screen and iOS a controller that does not present (SHARE_NONE): a sheet that never answered held every later share() at SHARE_NONE. Windows: the system's TLS check keeps the leaf's revocation check (cache and staple) on the extra CAs' path too. Windows before 10 1607: win_key_label takes the key's name instead of ToUnicodeEx, which put a dead key into the keyboard state there. Android IME: a long text's window comes back only when the text did not change since its snapshot (a change of the same length was overwritten) and its ends are character starts.

### Security

- Windows `fs::Dir` opens every entry relative to its folder's handle (`NtCreateFile` with `OBJECT_ATTRIBUTES.RootDirectory` and `FILE_OPEN_REPARSE_POINT`, one name at a time; a junction, symbolic link or other name surrogate on the way is refused, an entry that is no folder where one is expected too), renames to a name relative to the target folder's handle, removes through the entry's own handle and makes a link by setting its reparse data on the new entry (the same data `CreateSymbolicLinkW` writes; the privilege enabled for the thread alone when it is held but not enabled). What lies below an open folder is found through the handles, never through a path, and folders are no longer held open without `FILE_SHARE_DELETE`. A folder another program already held open with delete access could be renamed and replaced by a junction after the Dir opened it, and its entries were then named by a path through that junction.
- Linux tray: `Activate`, `SecondaryActivate`, `ProvideXdgActivationToken` and the menu's clicks (dbusmenu `Event` / `EventGroup`) count only from the unique name that owns `org.kde.StatusNotifierWatcher` or an `org.kde.StatusNotifierHost-*` / `org.freedesktop.StatusNotifierHost-*` name (KDE: plasmashell; GNOME's AppIndicator extension: gnome-shell); a new sender waits until the bus said who owns those names (`ListNames`, `GetNameOwner`), and the bus's answers and `NameOwnerChanged` count only from `org.freedesktop.DBus`. Any client of the session bus could run the app's tray commands. A program of the same user that claims a host name still can (the session bus lets anyone own a free name); reading the item and its menu stays open.
- Windows: dwmapi, crypt32, winmm, iphlpapi, bcrypt and avrt are loaded from System32 when first used instead of being imported by the program. A DLL of such a name beside the program (a setup in the download folder) was loaded in their place.
- `screen::pick_test_point`, the colour picker's test aid, obeys `screen.capture` like the picker. It read screen pixels without the permission.
- Linux `secret`: the plain copies of a secret in the messages it builds and reads are overwritten (the D-Bus connection overwrites every encoded message once written and the bytes it has read), and sealing no longer grows a copy of the value.
- Linux sandbox (seccomp): io_uring, the new mount API (open_tree, move_mount, fsopen, fsconfig, fsmount, fspick, mount_setattr) and pidfd_getfd are denied; clone with a flag for a new namespace is denied, clone3 answered ENOSYS (its flags sit behind a pointer; libc then uses clone); process_vm_readv is allowed on this process only, so the crash handler gets its backtrace again.
- Linux: `process::run_elevated` looks for a bare program name in the system's folders only (/usr/local/sbin ... /bin) and hands pkexec the full path. pkexec searched the caller's PATH, so a program the user's PATH put first ran as root.
- Linux session bus: the portal's Response of autostart and the power inhibit, the GlobalShortcuts Activated, the Flatpak update monitor's signals and the Secret Service prompt's Completed count only from the service's own unique name (any client may send a signal of that name on the predictable path).
- `dnd::drag_start` hands the system only files the manifest lets the app read, and offers a move (the target deletes the original) only when it may write them all; the browser's `download` / `persist` and Android's `persist` check the manifest (read / write) like a file access; Android reads a streaming provider's document to at most 256 MiB, with allocations that may fail.

## [0.2.1] - 2026-11-16

### Added

- `watch::Watcher::watching()`: whether every root (Linux: every folder below them) is watched now
- Intel Macs (`x86_64-apple-darwin`): libSystem's functions with 64-bit inodes (`stat$INODE64`, `readdir$INODE64`, `statfs$INODE64` ...), Objective-C messages that return structures over 16 bytes (`NSRect`) through `objc_msgSend_stret`, a BOOL read as a byte, crash reports from the x86-64 context (registers, the chain over rbp), `cpu_features` with AVX2 where the processor has it; checked under Rosetta 2 ([INTEL_MAC.md](https://github.com/JFLibrary/JFLib/blob/main/docs/INTEL_MAC.md))

### Changed

- 0 as the effects a source allows means it does not say, so every effect (`DE_ALL`), the same
  everywhere: `DragData::allowed()` of a drag with `effects` 0, the `allowed` of `drag_query`,
  `drag_query_all` and `drag_decide`. Before, these took 0 as copy and move, while the effects of
  a drop (`drop_allowed`) took it as every effect. A drag out that names no effects offers
  linking too; files are still never moved.
- `watch::Watcher::take` reports `overflow` after each wait while a root or folder is not watched (`watching()` false), so a caller that rescans on `overflow` polls until the watcher sees everything again; before, a lost root reported one overflow and then nothing
- Linux: the build script picks plat's build against glibc (`--cfg jfgui_glibc`: pthreads, the dynamic linker) also without std, unless `-C target-feature=+crt-static` asks for one static file; so a JFLib app builds on Linux with plain `cargo run`, no flags and no `--target`.

### Fixed

- Windows: `fs::read_dir` returned what it had listed so far as the whole folder when `FindNextFileW` failed with another error than the end of the listing (a backup then missed the rest without a word); `None` now
- Windows: `fs::write_file_private` took a file that already had its sibling's name (`NAME.tmpN`) over -- emptied it and kept its access rights, so whoever could read that file could read the private data. The sibling is always a new file now (`CREATE_NEW`, the next number when a name is taken), and a failed write removes it
- Linux and macOS: `fs::join` and `fs::parent` took `\` for a separator: a folder whose name ends with `\` got no `/` before the child, a name with `\` was cut there (listings, the watcher and backups addressed other files, `mkdir_private` made extra folders). `\` separates on Windows and in vfs names only
- Linux trash: an entry of a mount's `.Trash-$uid` (or `.Trash/$uid`) could be trashed into that trash again -- its new info file pointed into the trash, the old one was left without its file -- and the home trash was not recognised when `$XDG_DATA_HOME` had `.` or `//` in it. Both are refused now
- Windows: `Watcher::new` returned before the roots were read, so a change right after it could be missed, and a root whose read failed (deleted, its drive gone) was given up for good after one overflow. `new` now waits until every root's first read is pending (a root that cannot be read fails it); a lost root is opened again every second
- Linux: the watcher left the folders of a folder whose listing failed (no descriptors left) unwatched for good, and a root moved away kept its watches -- its changes came under the old path -- while a folder made at its path was never watched (also after a deleted root). Such folders and roots are tried again every second
- `fs::write_file_private` reports true when a rule of the manifest allows the file but not its folder. The folder's fsync after the rename was checked as well and made it report false although the file had been replaced.
- Windows: `rename`, `write_file` and the other writers that replace a file no longer fail while another program holds the old file open for a moment, as a virus scanner or the search indexer does with a file just written. They rename with POSIX semantics (FileRenameInfoEx), which replaces a file held with FILE_SHARE_DELETE, and wait up to about a quarter second for a holder that does not share deletion; elsewhere MoveFileEx as before.
- Windows: the buttons of a system title bar work (a main window without AF_CUSTOM_TITLEBAR, windows with PWF_SYSFRAME): the window procedure made the non-client messages of every caption button (WM_NCMOUSEMOVE, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP on HTCLOSE, HTMAXBUTTON, HTMINBUTTON) presses in the UI, so the X, maximize and minimize of such a window did nothing; only the library frame's buttons, which the UI draws, take that way now

### Security

- `fs::symlink` and `fs::hard_link` want write access to the target as well; a relative symlink target counts from the link's folder. Without a manifest every target may be written; under one a target with `..` is refused (the system resolves it after links). The rules check a path as it is written, so a link at a writable path led to files the app could only read or not reach at all.
- `assoc_unregister` plays back only record lines for the places a registration writes (Windows: Software\Classes, Software\Clients, RegisteredApplications; Linux: the .desktop and MIME files, the user's mimeapps.list). A changed config://assoc.list could set any HKCU value or delete and rename any file of the user.
- `process::Command::spawn` with a relative program path and a `cwd` checks the file it starts on Linux and macOS (cwd/program), not the same name below this process's folder.
- `watch::Watcher::new` checks its folders against the manifest on Windows too.
- The answers of the permission tests (`jfgui_PERM_ANSWER`, `jfgui_PERM_TIMEOUT`, `jfgui_PERM_STORE`) are read when the program starts, so a value the app sets later answers none of its questions.
- Windows: `process::Command::spawn` and `process::launch` refuse a `.bat` or `.cmd` program (87) when it or an argument holds `"`, `%`, `!`, `^`, `&`, `|`, `<`, `>` or a line break. cmd.exe reads its command line by its own rules, and the quoted arguments could run further commands (the class of CVE-2024-24576).
- `open_folder` shows a file or a package selected in the Finder (`open -R`) instead of opening it, which started apps and .command scripts (macOS); on Windows it starts the Windows folder's explorer.exe.
- Linux: a portal's `Response` counts only when it comes from the portal itself, the sender of its reply to the request. Another client on the session bus could answer a file dialog with files of its choice.
- plat::net::resolve on Windows and Apple refuses host names with NUL or other control characters, so the system resolver can no longer look up a shorter name than the one the net.connect rules allowed; plat::clr_run checks the plugins rules for the managed program and every DLL of the runtime's and the program's folders, not only coreclr.dll; with fs.user the values of the library's options (plat::VALUE_OPTS, e.g. --theme /) are no longer granted as user files (--theme-file, --shot and --script still are)
- plat::trash on Linux opens and checks a mount's trash folder by folder through descriptors (no links; .Trash must be owned by root or the user, files/ and info/ by the user), so another local user can no longer redirect a trashed item by swapping a folder
- The stored permission answers (config://permission-decisions.txt) stay protected from the app's writes while another store or memory is chosen (--script, perm store, jfgui_PERM_STORE), as does every store chosen in the run, and they can no longer be written through another name of the same file (a Windows 8.3 name, another case on macOS, a hard or symbolic link); Android content:// documents opened on behalf of a plugin need the plugin's own fs.user as well
- Linux: the single-instance socket refuses same-user peers from another mount or process namespace (sandboxed apps) and checks the peer pid was not reused; IBus input-context signals, logind PrepareForSleep and notification signals are accepted only from the bus name that owns the service; the X11 client sends its MIT-MAGIC-COOKIE-1 over the abstract socket only to a peer running as the user or root
- fs::mkdir_private refuses an existing folder that is a link, belongs to another user or that others may write to (Windows: whose DACL grants anyone but SYSTEM, the administrators or the owner access), and makes an own folder that others may only read owner-only; Windows: service::install copies a program outside Program Files to %ProgramFiles%\<name> and registers that copy, so a LocalSystem service no longer runs a program its user can replace (new service::program_path)
- Windows: URL schemes are registered as `"<exe>" -- "%1"` and plat::args keeps the URL after -- as one argument, so a quote in a link cannot add options; ui stops reading options at --. Apps registered before keep the old command until they are registered again
- New plat::fs::Dir works below an open folder without ever following a link (Linux openat2 with a step-by-step O_NOFOLLOW fallback, macOS openat walk, Windows folders held open without share-delete), with set_file_times / set_file_mode through a file's own handle; TcpStream::peer_uid returns the user id of the other end of a Unix socket (SO_PEERCRED, getpeereid)

## [0.2.0] - 2026-11-14

### Added

#### macOS and iOS

- macOS and iOS (`aarch64-apple-darwin`, `aarch64-apple-ios`, `aarch64-apple-ios-sim`): plat runs
  on libSystem. The start, arguments and environment, time, files, threads, semaphores and the
  wake-up; processes through `posix_spawn`, `plat::sync`, sockets, `plat::fs`, random numbers,
  the system's trusted certificates (the Security framework), local control sockets and the
  single instance, the keychain as the secret store, crash reports through signals with the call
  chain, the system font folders; `system_languages` and `system_locale` ask CoreFoundation
  (`LANGUAGE` and `LC_*` set by hand still win, `LANG` alone does not). With the feature `std`,
  `plat::std_start` starts a program there too.
- macOS: folder watching through FSEvents, services through launchd (`plat::service`;
  `plat::service::plist_text` gives the property list an install writes).
- macOS: windows through AppKit. The library's own event loop, windows with a layer-backed view of
  their own (Retina scale, the library's frame or the system's title bar), mouse, keys (Command
  acts as Ctrl), text and input methods, the trackpad (fine scrolling, the pinch as Ctrl + wheel),
  custom cursors, popup and owned windows, `win_enable`, the pasteboard (text, HTML, RTF, PNG and
  images; a TIFF arrives as PNG), the Open and Save panels (`FD_FOLDER` chooses a folder), drag
  and drop both ways, the monitors, and the appearance, accent colour and accessibility settings
  with `E_SETTINGS` when they change.
- macOS: the app in the system. The app and Window menus (Cmd+Q asks the main window through
  `E_CLOSE`), the Dock icon brings the main window back, `E_POWER` and `E_SESSION_END`, tool
  windows that take the keyboard only for a text field, `inhibit` through IOKit power assertions,
  the Finder's trash, the recent documents, the system's spell checker, and the print dialog (the
  job printed as a PDF through PDFKit; without a window of the app, as in headless runs,
  `ERR_UNSUPPORTED`).
- macOS: the tray as a status item in the menu bar with its menu, notifications through
  UNUserNotificationCenter (in an app bundle), the Dock tile (badge, progress, the tasks as the
  Dock menu), files and URLs the system opens with the app (they reach it as a later start's
  arguments through `plat::instance`, `UIC_OPEN` in the UI), global shortcuts, and autostart as a
  LaunchAgent.
- macOS: the app's menus in the system's menu bar: `plat::sysmenu` (`sysmenu_supported`,
  `sysmenu_set`, `sysmenu_take`, `SysMenuItem`).
- macOS: `plat::pkg::app_bundle_follows(old, new)`, whether an app bundle's signature satisfies
  the installed bundle's designated requirement, and `plat::pkg::app_bundle_swap(a, b)`, which
  exchanges two folders in one step, for `jflib-update`'s updates of app bundles.
- macOS: VoiceOver. Every node of the accessibility tree is an NSAccessibility element under its
  window (roles and subroles, names, values, states, frames, the focus, the hit test), with press,
  increment and decrement, values, focus and selection, the text attributes of text boxes
  (characters, lines, the insertion point, the selection, the rectangle of a range) and
  notifications of the tree's changes; dialog windows are AXDialog. The first question of an
  assistive technology turns the tree on.
- iOS through UIKit, driven by a host in Rust: one scene with a view inside the safe area and above
  the keyboard, fingers with their coalesced samples, the Apple Pencil as a pen, an iPad's pointer
  as a mouse, the on-screen keyboard (with a bar with Done above it) and a hardware keyboard,
  rotation, a display link that rests while the app is idle, the app's states as `E_FOCUS_*`,
  `E_POWER` and `E_SESSION_END`, and the appearance, reduced motion and darker colours as system
  settings. The clipboard, Open, Save as and folders through the document picker (answering later,
  as on Android), opening URLs, spell checking, notifications (asked the first time; refused:
  `NoteClosed`), the motion sensors and the location (Core Motion, Core Location).
- iOS: VoiceOver. The nodes are UIAccessibility elements of the host's view; lists, tab strips,
  dialogs and menus are containers, with traits, values, double tap, swipes on sliders and the
  Escape gesture. Text boxes and the view are UITextInput, so VoiceOver moves through the text and
  the keyboard sees the text around the caret. The tree follows VoiceOver's and Switch Control's
  switches.
- macOS and iOS: a window's GPU layer (a CAMetalLayer above the CPU's picture) for the Metal
  backend of `jflib-gpu` and the UI's GPU output (`win_native`, `win_gpu_child`,
  `win_gpu_child_show`).

#### ARM64

- Linux on ARM64 (`aarch64-unknown-linux-gnu`): plat as on x86-64. Static programs start and run,
  programs against glibc too; crash reports with x0 .. x15, pc, the kind of access and the call
  chain from the CFI; the page size read at run time (kernels with 4, 16 and 64 KB pages) and
  64 KB guard pages for threads; the seccomp filter of the `sandbox` line; `cpu_brand`.
- Linux on ARM64: plugins and loadable modules, with the crash guard, the ELF loader for AArch64
  and the module host.
- Windows on ARM64 (`aarch64-pc-windows-msvc`): the crash guard, crash reports with x0 .. x15, pc
  and the call chain from the unwind data, `cpu_brand`; the CoreCLR host refuses an x64 runtime
  with a message of its own.
- `plat::LIBE_ARCH`: `lib_open` refuses a plugin or module built for the other processor (x86-64
  on ARM64, ARM64 on x86-64) with this code instead of `LIBE_FORMAT`, on Windows too.

#### Everywhere

- A web page's accessibility tree in `plat::a11y`: `Sub`, a finer role (`Node::role` stays the
  nearest basic role, so a bridge that does not know `Sub` falls back to it); the node fields
  `desc`, `url`, `set`, `item_level`, `cell`, `grid` and `live`; the states `S_REQUIRED` ..
  `S_SELECTABLE`; the actions `A_EXPAND`, `A_STEP`, `A_SCROLL` and `A_SELECT` with `Op`,
  `OpRequest`, `request_op` and `take_ops`; `announce` (`Change::Announce`) and live regions
  (`Change::Live`); `SUB_TEXTS`, `sub_name`, `Node::role_text`; on `WinTree` `grid_size`,
  `cell_at`, `headers`, `headers_of`, `live_root` and `subtree_end`; `check_due()` and `epoch()`.
  The bridges pass it on: UI Automation with control types, landmarks, ARIA roles and properties,
  descriptions, form states, the place in a set and the level, live settings, the Grid, GridItem,
  Table, TableItem, ScrollItem and Selection patterns and notifications; AT-SPI2 with roles,
  attributes, states, Table, TableCell, Hyperlink, Selection, the expand, collapse, increment and
  decrement actions, ScrollTo and announcements; the browser with ARIA roles and attributes and
  live regions (`a11y_wire::VERSION2`, `Mirror::set_version`).
- Web browsers (`browser=1` in the app's `PACKAGE`): `plat::default_browser_status()`
  (`BrowserStatus`: `Default`, `NotDefault`, `Unknown`) and `plat::default_browser_request()`.
  Windows reads the user's choice of `http` and `https` and opens Settings at the app's page of
  the default apps; Linux reads the defaults of `mimeapps.list`, else KDE's `kdeglobals`, and
  writes the app as the default as `xdg-settings` does; macOS asks Launch Services (and macOS asks
  the user). Registering without a setup (`plat::assoc::assoc_register`, which `--register`
  runs) writes, on Windows, the ProgID `<app>URL`, `Software\Clients\StartMenuInternet\<app>`
  with its capabilities and `RegisteredApplications` in `HKCU` instead of keys of `http` and
  `https`, and unregistering removes them; on Linux the `.desktop` file names
  `Network;WebBrowser;`. `plat::assoc`: `package_entries`, `browser_status`, `browser_request`,
  `AssocError::NotRegistered`.
- Print jobs of several pages: `plat::PrintDoc::begin(&job, pages)` shows the system's print
  dialog with a page range, `page()`, `copies()` and `wants(n)` tell what was chosen,
  `add_image(&src)` adds a page, `add_pdf(bytes)` prints the app's own PDF as it is where
  `pdf_native()`, then `end()` or `abort()`. Windows prints page by page through GDI, Linux sends
  one PDF through the portal; macOS, iOS, Android and the browser answer `ERR_UNSUPPORTED`.
- `plat::file_dialog_paths()`: every file a system file dialog with `FD_MULTI` chose. Windows'
  dialog and Linux's portal choose several, the other systems' pickers one.
- More mouse cursors, `CUR_X0` .. `CUR_X_END`: `CUR_NOT_ALLOWED`, `CUR_NO_DROP`, `CUR_GRAB`,
  `CUR_GRABBING`, `CUR_HELP`, `CUR_PROGRESS`, `CUR_ZOOM_IN`, `CUR_ZOOM_OUT`, `CUR_CELL`,
  `CUR_VTEXT`, `CUR_ALIAS`, `CUR_COPY`, `CUR_CONTEXT_MENU`, `CUR_ALL_SCROLL`, `CUR_COL_RESIZE`,
  `CUR_ROW_RESIZE` and the eight `CUR_SIZE_*` edges, on Windows, X11, Wayland, macOS and in the
  browser; `plat::cursor_fallback` gives the nearest shape elsewhere. Shapes a system lacks are
  drawn by plat: on Windows at the system's cursor size for the window's dpi, on X11 at the
  desktop's cursor size (made again when its dpi changes), the same images on Wayland without
  cursor-shape, zoom and cell on macOS; `plat::cursor_probe` for tests.
- Raw key events: `E_KEY_DOWN` and `E_KEY_UP` carry the scancode and the key's location
  (`Event::x`, `Event::y`: `KL_STANDARD`, `KL_LEFT`, `KL_RIGHT`, `KL_NUMPAD`) on Windows, X11 and
  Wayland; `plat::evdev_location`.
- An input method for fields an app draws itself: `plat::ime_purpose` with `IP_TEXT`, `IP_URL`,
  `IP_EMAIL`, `IP_NUMBER`, `IP_PHONE`, `IP_PASSWORD`, `IP_SEARCH` (Windows: no input context for
  passwords, applied again when a window gets the keyboard; Wayland: the content purpose, sent
  again when it changes; X11: the keys of a password field stay away from IBus, as in GTK), and
  `plat::ime_inline`: Windows hides the input method's composition window while the app draws the
  composition itself.
- Drop effects per target: `plat::drag_query_all` (the effect and every effect taken) and
  `plat::drag_decide`. The platform answers a drag over the window with an effect the target
  takes, so the system's pointer shows copy, move, link or no (Windows' `DragOver` and `Drop`, X11's
  `XdndStatus`, Wayland's `wl_data_offer.set_actions`, macOS through `drag_query`).
- `plat::sandbox::denied_syscalls` (Linux): the system calls the seccomp filter refuses with
  `EPERM`.
- The feature `unwind` (with `std`, for a program built with `panic = "unwind"`): a panic that
  leaves plat's threads (the pool, `spawn_blocking`) or the start of the program uncaught still
  ends it with JFLib's crash report and exit code 3, while panics the app catches leave it
  running.
- `vfs::Provider::create_new` (a new file where nothing is, the check and the creation in one step; the default uses the OS exclusive create of `os_path`) and `vfs::Stream::deferred` (bytes reach the provider only by sync or drop)
- `fill_random`, `random_bytes` and `random_u64` on Android (bionic's `arc4random_buf`); the browser has none, which the docs now say (a web page takes `crypto.getRandomValues`)
- `drop_hold(on)`, `drop_waiting()` and `drop_finish(serial, effect)`: a drop's answer to its
  source waits after `E_DROP` until the program gives it, where the platform allows a later
  answer: X11 (`XdndFinished`), Wayland (`wl_data_offer.finish`) and Windows for a source whose
  data object offers `IDataObjectAsyncCapability` in async mode (`EndOperation`).
- Windows: the data object of the app's drags offers `IDataObjectAsyncCapability` (async mode
  off); `dnd_test_drop_async` and `dnd_test_async_end` test the late answer without a user.
- `drop_allowed()` and `drop_set_allowed(effects)`: the effects the source of a drop allows, as
  the platform gives them with the drop (Windows `IDropTarget::Drop`, X11 the `XdndActionList`
  with the last `XdndPosition`'s action, Wayland `source_actions`, macOS the operation mask); 0
  in the browser and on Android.

### Changed

- `plat::dl_sym` and `plat::dl_close` (Linux with glibc, Android) are `unsafe fn`: the dynamic
  linker reads a wrong handle's structures before it could tell.
- `plat::inst::reg_delete_tree` deletes only keys below `Software\Classes` (a ProgID, a URL
  scheme) and below `Software\Clients\StartMenuInternet` (a web browser's key) and returns `false`
  for any other name. It took every name, and an empty one meant all of `HKEY_CURRENT_USER`.
- The calling convention of loadable modules (`plat::modabi`, `ItemFn`) is `rt::plugin_abi!`:
  `extern "win64"` on x86-64 as before, `extern "C"` on ARM64.
- `win_create` with `PW_NOOWNER` after the main window gives a second top-level window on X11 and
  Wayland too, as on Windows (the UI's independent app windows): no `WM_TRANSIENT_FOR`, of type
  normal and not hidden with the main window, or an `xdg_toplevel` without a parent. Before, it
  was refused there and the UI fell back to an owned window.
- Windows: `plat::a11y::active()` turns false again 10 s after the last question of a UI
  Automation client unless a screen reader (Narrator, NVDA, JAWS) or Magnifier runs and listens,
  and is true again with the next question. Before, any client kept it on for the whole run, and
  the tools that always listen on Windows 11 (the touch keyboard's host, vendors' tools) kept the
  tree on in every app.
- Android: the accessibility tree reaches TalkBack in the rich format: tables and trees as
  collections with their cells, headers and places, the place in a set, descriptions, a link's
  address, invalid fields, meters, live regions, announcements, and the further actions (show on
  screen, expand and collapse, increment and decrement, select).
- Presenting a frame copies large dirty rectangles in row bands on the worker pool (from 1 MB on)
  and from 12 MB on with streaming stores, into Windows' DIB section, X11's shared-memory images
  and Wayland's `wl_shm` buffers: a 4K frame takes 2.0 to 2.5 ms instead of 3.6 to 4.0 ms.
  Copies below 1 MB stay on the UI thread.
- Wayland: `wl_data_offer.set_actions` names the effects the drop target under the drag takes
  instead of every effect the source allows.
- Windows: the CoreCLR host's AppDomain is called `JFLib.ClrHost` (was `PaintCraft.PdnHost`).
- `File::create_new` on a mount whose provider has neither `Provider::create_new` nor `os_path` returns None (it was exclusive only against other `create_new` calls of the process; `write_file` or `File::open` of another writer in between was emptied). `log_file` returns false for a file of such a provider (its lines reached the provider only when the log stopped, a crash line never)
- X11: the effects another program's drag allows come from the source's `XdndActionList` and the
  action it asks for (`E_DRAG`, the `XdndStatus` answer); without a list every effect, as before.
- `net::UnixListener::bind` removes only a socket file nobody listens on any more; a file, a folder or a socket that is listened on stays and `bind` fails (AddrInUse; a folder on Windows: Other). It removed whatever was at the path first: a file with its bytes, an empty folder, another listener's socket
- `base::Ini::load_checked` gives None when it cannot tell that the name is free (refused, an I/O error, a folder there) or cannot learn the file's size; only a missing name gives an empty Ini. `file_exists_checked` on a folder mount answers for its OS file (it gave the mount's kind: 0 for an error too)

### Fixed

- The UI thread's state of plat (windows, the clipboard, the file and print dialogs, pen and
  touch, Linux's X11 connection and portals, the objects of AppKit and UIKit) belongs to the first
  thread that uses it: a call on another thread now panics before it touches anything. Before, it
  raced on unsynchronized cells, undefined behaviour from safe code.
- Deadlocks around values dropped under a lock: a channel's `Receiver` drops the queued values
  after releasing the channel's lock (a queued value holding a `Sender` of the same channel hung);
  the `cancelled()` future of a `CancelToken`, `Sleep`, spawned tasks and `spawn_blocking` drop a
  replaced or removed waker outside their lock. `Executor::ui().block_on` takes the wake-ups of
  other threads itself, so a future woken from a worker thread completes instead of waiting
  forever.
- `Job::start` called on two threads at once starts the job once.
- `thr_shutdown` called on several threads at once: one takes the pool down and the others wait
  for it (they could join the same workers and drop semaphores a worker still waited on).
- `plat::sync::RwLock`: a reader count that would wrap (2^32 guards passed to `mem::forget`)
  panics instead of letting a writer in beside a reader; the guard of `plat::sync::Mutex` is
  `Sync` only when the value is.
- Linux: the folder watcher watches the whole tree again after the kernel's event queue
  overflowed, then reports the overflow (new subfolders stayed unwatched).
- Linux with glibc: a thread that joins itself keeps its stack (`Thread::join` unmapped it under
  the running thread).
- Android: host calls on several threads at once no longer share one answer buffer (a call on
  another thread, the audio thread too, could free it while the bridge copied into it).
- X11: a finger that drags a window no longer ends the program with "nested reply wait".
- X11: a drop takes the effect of the last `XdndStatus`; it took copy whatever the source asked
  for.
- UI Automation: the ExpandCollapse pattern had a wrong interface id, so no client got it
  (drop-downs and menus too). AT-SPI2: a read-only text box was reported as editable.
- `plat::a11y::set_active` wakes the UI thread when the flag goes off too: an idle app never
  noticed that a client left.
- Android: the status bar and the navigation bar take the colours at the app's edges with
  matching icons and no system scrim, instead of a fixed light grey around a dark app.
- `plat::audio::ring_check`: when the reader's time ran out, the writer thread waited at the full
  ring and `join()` never returned; the writer stops now and the check fails
  (`ring_check_within` takes a limit of its own).
- The crash pre-hook (the last log lines, the crash line in the log file) neither allocates nor
  waits, so the app's crash hook and exit code 3 follow. It no longer rotates a log file that the
  crash line takes over its size (this hung when the crash happened while the mount table was
  held, and with `keep` 0 it deleted the crash line), it writes the crash line to files of the
  operating system only, and on Linux it gives up a non-blocking stderr that takes nothing for half
  a second instead of waiting for it.
- Ogg Vorbis floor 1 keeps its values in 15 bits as libvorbis does. A codebook entry up to 2^24 overflowed i32 in the next point's interpolation; valid streams decode as before.
- Overflows that only a build with overflow checks saw (a debug build of an app without JFLib's profile aborted): X11's work area with huge edges (Linux), a file time from 2^63 on (Windows).
- `File::create_new` and `AtomicFile`'s sibling on mounts check and create in one step (`Provider::create_new`: `MemFs`, `Overlay`, `Sub`, content://; folder mounts the OS exclusive create): another writer's file made between the check and the open was emptied by `create_new` and taken over by `AtomicFile`, which then removed it on drop or renamed it at commit (also on `DirFs` mounts)
- content:// (`ContentFs`): a folder move to another folder is refused before the file in its way is deleted (it was deleted, then the move refused); an open for writing or a rename the provider refuses keeps the pending journal copy for `recover` (it was dropped before asking); writes of one document with a journal run one after the other (also `recover` and the removal of a copy), so a write that succeeded no longer removed the copy of a later one that failed
- Linux trash on a file system without `RENAME_NOREPLACE`: the fallback looked whether the name in `Trash/files` was free and then renamed, replacing an entry another program made in between; now a file goes by a hard link and the removal of its old name, a folder replaces an empty folder made for it (steps that fail on a taken name); a file system without hard links refuses files
- Windows secrets: two writes of one large entry at once (or a small and a large one) could leave the credential pointing at a DPAPI file the other write had swept; set, get and delete of an entry hold `data://secrets/<hash>.lock` (an exclusive handle, across processes) from the file to the sweep
- Windows logout and shutdown: `WM_QUERYENDSESSION` ended the app already (`UIC_SESSION_END`, then `UIC_EXIT`), also when another app cancelled the logout; and the app saved only after `WM_ENDSESSION` had returned, when Windows may end the process. Now only a confirmed `WM_ENDSESSION` sends it, and the UI takes it while the message is handled (when it comes during the wait for events; elsewhere it waits in the queue)
- An OS path with a NUL character reached the system cut at the NUL: `delete`, `File::open` for writing, `rename`, `fs::write_file_private` and the rest changed the file named by the part before it. `policy::fs_allowed` refuses such a path, also without a manifest, so every file call fails; `fs::symlink` refuses such a target
- Windows: `File::write_at` at offset u64::MAX appended to the file (the OVERLAPPED value for "at the end") and reported success; an offset whose end passes i64::MAX is refused before anything is written, for `read_at` too
- The log file counted a short write as the whole line: the rest was lost, the next line started past the end (a gap of NUL bytes), the rotation came early. Only the bytes written count now, and the rest of the line follows
- content:// (`ContentFs`): a new document the provider named `name (1)` (the name taken meanwhile) took the bytes of `write_file` or a writing `File::open`, which reported success; now that document goes again and the one under the name asked for is written (`mkdir` takes the folder made meanwhile instead of failing and leaving `name (1)`). The chosen folder could be deleted by its document form (`tree/ID/document/ID`)
- `vfs::Sub`: opening its root for writing emptied or created a file of the folder's name in the inner provider and was refused only then; refused first now (`create_new` too)
- `aio::Writer`: a write whose future was dropped while its job ran could overwrite a later write at the same offset, and the commit succeeded. Such a writer is spoilt now: later writes give `Err(Write)`, the commit `Err(Commit)`, nothing is put in place

### Security

- `plat::open_url` and `plat::policy::url_allowed` take only absolute URLs (a scheme of two or more
  characters), with or without a manifest. A path (`C:\x.exe`, `\\server\share\x`, `x.exe`)
  went to ShellExecuteW or Launch Services, which start it as a program.
- In the browser and on Android the `PERMISSIONS` policy treats `\` as a folder separator, as
  their file stores do: a path with `\..\` could pass the rule of one file and open another.
- Ogg Vorbis: `Sound::ogg` refuses streams that decode to more samples than 10 minutes of 48 kHz
  stereo, whatever rate and channels the header names (10 minutes at 384 kHz and 8 channels were
  7 GB, from 110 KB of silent packets), and reserves the samples fallibly (`AudioError::Format`
  instead of an abort). Silent channels skip their residue and a residue's classification buffer
  is only as long as its partitions, so a costly setup no longer makes silence decode 30 times
  slower.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0
