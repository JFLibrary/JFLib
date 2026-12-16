# Netz-Test

The tests, the fuzzing and the measurements of the transport for games
([TRANSPORT.md](../../docs/TRANSPORT.md)): netio's WebSocket, the browser's WebSocket in plat and
[lib/netchan](../../lib/netchan/README.md)'s channel over UDP and WebSocket. A console program
without a window; it builds for Windows, Linux, macOS and the browser. Every server it starts
listens on the loopback addresses only (its PERMISSIONS name `localhost`).

## Run

```sh
python build_rs.py test nettest                         # tests/check.uis: --check (all groups)
python build_rs.py run nettest -- --test sim            # one group: codec ws deflate sim reliable frag cc nat udp wschan fuzz;
                                                        # --quick: a tenth
python build_rs.py app nettest --release
build/release/win/nettest.exe --bench --n 2000          # the numbers of TRANSPORT.md
```

netio's WebSocket against other implementations (Linux; [EXTERNAL_SUITES.md](../../docs/EXTERNAL_SUITES.md)):

```sh
python build_rs.py app nettest --target linux
python tools/ws_check.py                                # Node's ws and Python's websockets, both ways
python tools/ws_check.py --autobahn                     # and the Autobahn|Testsuite (Docker)
```

The browser test: the page of the web build connects to `nettest --serve` (which serves the page,
an echo WebSocket on `/ws` and the channel on `/chan`, UDP on the same port number), echoes and
measures; then `nettest --client` reaches the same server over UDP and the WebSocket.

```sh
python build_rs.py app nettest
python build_rs.py app nettest --target web --web-mode scalar
node apps/nettest/tests/web.mjs build --engine=chromium,firefox
```

`tools/tests/playwright.mjs` loads Playwright (`PLAYWRIGHT_MODULE`, `PLAYWRIGHT_BROWSERS_PATH`).

Linux: `wsl.exe -d Ubuntu-24.04 -- build/linux/nettest --check` (static, no libc). On a Mac:
`python build_rs.py run nettest --target mac -- --check`.

## Groups

| Group | What |
| --- | --- |
| codec | netio's frame codec: lengths at their boundaries, masks at every offset, bytes one at a time, controls between fragments, every close code, the decoder's bound |
| ws | netio's WebSocket on loopback: echo (text, binary, empty, 1 MiB), fragments both ways, ping / pong, the close both ways, subprotocols, every malformed frame with its close code, the limits (frame, message, fragments, rates, idle, ping), handshake errors on both sides, server stop, 32 clients at once |
| deflate | permessage-deflate (RFC 7692): the negotiation strings both ways (offers taken and declined, answers taken and refused, 1152 pairs of settings agreeing), RFC 7692's examples, round trips in every window with and without context takeover, the limits on inflated bytes, RSV1 where it is a protocol error; on loopback netio against itself, a client by hand (bombs, rates, broken frames) and a server by hand (answers the client refuses) |
| sim | netchan's protocol on a simulated network with a virtual clock: loss, duplicates, reordering, delay, jitter; the ledger of what was sent, arrived and acknowledged; past the wrap of the sequence numbers; reliable streams; handshake under loss; caps, protocol id, rate limits, forged cookies and tokens, answers never larger than their request; the seal over UDP: no payload readable on the wire, every changed byte and forged packet dropped and counted, replays, keys without a shared secret, the static key, a server in the middle |
| reliable | netchan's reliable channel on the same simulated network: a ledger of the messages each side sent against what came out of the other, in order and exactly once, under loss, duplicates and reordering, past the wrap of the chunk numbers; the pace within the server's default limits; Size and Backlog; over a stream; peers that break the protocol |
| frag | netchan's unreliable messages over one payload (in pieces) on the same simulated network: a ledger of each message's numbers against what arrived and what the acks said, whole or not at all, one decision per message, the share of whole messages under loss against (1 - p)^pieces; the borders; a receiver with a smaller limit; over a stream; hostile peers (floods of first pieces, memory, pieces that never complete, malformed heads) |
| cc | netchan's congestion control (NewReno) on a simulated bottleneck (rate, drop-tail queue, delay, loss) against a TCP Reno of the textbook: the link full, a slow link against the fixed pace of before, fair shares beside TCP and between two netchan flows, a rate that changes, 1 % random loss, the server's limits on a wide link, a game's traffic, congestion() and congestion_limits_send |
| nat | netchan's NAT traversal in a simulated internet with NATs (RFC 4787: full cone, restricted, port-restricted, symmetric, hairpinning): WHOAMI, all 25 pairs of kinds meet directly or relayed as expected, one NAT's LAN, forged and replayed punches, someone in the middle, foreign relaying (also through a second server), floods, links again to one address and both ways between two hosts, a rendezvous of 600 bytes, intros that relay are kept, a guest without the host's key relays |
| udp | the channel over UDP on loopback (IPv4 and IPv6): echo, acks, reliable messages there and back, unreliable messages in pieces there and back, two Hosts meeting through a Server as rendezvous (directly and relayed), a Host's reading thread and flush() through core(), disconnect, server stop, timeouts, caps, the protocol id, the app's permissions |
| wschan | the channel over WebSocket on loopback (reliable messages there and back too), UDP and WebSocket clients on one server, netchan's WebSocket client against netio's echo server |
| fuzz | a fixed-seed random corpus (about 2.6 million cases): the frame decoder (half of it with permessage-deflate), the packet parser, the server's and the client's protocol, one connection's acks, pieces and congestion window, the rendezvous's control messages, a HostCore |

## Files

| File | Content |
| --- | --- |
| [src/main.rs](src/main.rs) | arguments, the groups, the counters |
| [src/codec.rs](src/codec.rs), [src/wstest.rs](src/wstest.rs), [src/raw.rs](src/raw.rs) | netio's WebSocket; raw.rs is a client by hand for malformed frames and requests |
| [src/pmd.rs](src/pmd.rs) | permessage-deflate's checks |
| [src/interop.rs](src/interop.rs) | `--ws-echo`, `--ws-peer`, `--autobahn`: netio's WebSocket against Node's ws, Python's websockets and the Autobahn\|Testsuite ([tools/ws_check.py](../../tools/ws_check.py)) |
| [src/sim.rs](src/sim.rs) | the simulated network and the channel's checks on it |
| [src/reltest.rs](src/reltest.rs) | the reliable channel's checks on the simulated network |
| [src/fragtest.rs](src/fragtest.rs) | the checks of unreliable messages in pieces on the simulated network |
| [src/cctest.rs](src/cctest.rs) | the bottleneck, the TCP Reno of the textbook and the congestion control's checks |
| [src/nattest.rs](src/nattest.rs) | the NATs, the simulated internet and the NAT traversal's checks |
| [src/chantest.rs](src/chantest.rs) | the channel on real loopback sockets |
| [src/fuzz.rs](src/fuzz.rs) | the fuzzing |
| [src/bench.rs](src/bench.rs) | round-trip time and throughput |
| [src/serve.rs](src/serve.rs), [src/browser.rs](src/browser.rs), [tests/web.mjs](tests/web.mjs) | the browser test: server, page, Playwright |
