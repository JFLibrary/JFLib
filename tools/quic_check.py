"""quic_check.py -- netio's QUIC (netpkt::quic, netio::quic) and HTTP/3 against other
implementations (Linux).

    python tools/quic_check.py [--only aioquic|openssl|h3] [--no-python]

Needs build/linux/coretest (python build_rs.py app coretest --target linux).  aioquic comes from
PyPI into build/py-aioquic-... (pip install --target, wheels only, on the first run; the name goes on
with the versions, the platform and the Python) and runs with python -I; OpenSSL's s_client -quic is
the system's.  Nothing else is installed, no setting changes: the servers run as this user on free
ports of 127.0.0.1.

  aioquic   aioquic's client against netio's server (coretest --quic-serve, HTTP/0.9 of the interop
            runner, "hq-interop"): 5 MB down, 20 streams at once, a resumption, 0-RTT, a key
            update, new connection IDs, ChaCha20-Poly1305 only, through a Retry; aioquic's server
            against netio's client (coretest --quic-client): the same, and a migration of the
            client to a new port
  openssl   OpenSSL's s_client -quic against netio's server: the handshake with ALPN hq-interop
            and a request, its answer exactly to the stream's end (s_client's -trace, read
            through a pseudo-terminal, shows the FIN; an OpenSSL built without ssl-trace is
            reported as known)
  h3        aioquic's HTTP/3 client against netio's HTTP/3 server and aioquic's HTTP/3 server
            against netio's client.  aioquic 1.9.2 offers no dynamic table of its own (capacity
            0 in both roles), so these runs check QPACK's dynamic table one way only: aioquic's
            encoder names the table netio offers and netio's decoder acknowledges those
            sections; netio's encoder against a dynamic table is the qpack part's
  qpack     pylsqpack (aioquic's QPACK) and netpkt::qpack through each other, both ways, with a
            dynamic table of 4096 bytes and 16 blocked streams: 400 random header lists each way
            (repeats the table takes, long values that evict, blocked sections and their inserts
            in another order), every list read back as it went, and each way with sections
            that name the dynamic table (a Required Insert Count other than 0)

A process of a suite still running after its time is a failed check of that suite; the other
suites still run, and the run's status is 1.
"""
import argparse
import hashlib
import os
import pty
import random
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import termios
import threading
import time
from pathlib import Path

import pypi_dir

ROOT = Path(__file__).resolve().parent.parent
CORETEST = ROOT / "build" / "linux" / "coretest"
PY = ROOT / "build" / "py-aioquic"


class Tally:
    def __init__(self):
        self.ok, self.bad, self.known = 0, [], []

    def check(self, cond, what, detail=""):
        if cond:
            self.ok += 1
        else:
            self.bad.append(what)
            print(f"  FAIL {what}" + (f": {detail}" if detail else ""))
        return cond


def free_udp_port():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def pattern(n):
    return bytes(i % 251 for i in range(n))


def digest(n):
    return hashlib.sha256(pattern(n)).hexdigest()


def start(args, ready="ready", wait=20):
    """a server on a free UDP port (its first line says ready, within `wait` seconds) ->
    (process, port); its stderr goes to a file (a pipe nobody reads could fill and stop it)"""
    for _ in range(3):
        port = free_udp_port()
        err = tempfile.TemporaryFile(mode="w+")
        p = subprocess.Popen([str(port) if a == "PORT" else a for a in args], stdout=subprocess.PIPE, stderr=err, text=True)
        box = []
        # (this try's process and box bound now: a reader of an earlier try that runs late reads
        # its own process, never this one's line)
        reader = threading.Thread(target=lambda p=p, box=box: box.append(p.stdout.readline()), daemon=True)
        try:
            reader.start()
            reader.join(wait)
        except RuntimeError as e:
            # no thread to be had: the process is not to stay
            print(f"  (no thread to read the server's first line: {e})")
        line = (box[0] if box else "").strip()
        if line.startswith(ready):
            return p, port
        p.kill()
        p.wait()
        err.seek(0)
        print(f"  (server did not start: {line!r} {err.read()[-500:]!r})")
    return None, None


class Output:
    """p's stdout from now to its end, read by one thread (no line is lost between two readers)"""

    def __init__(self, p):
        self.p, self.got, self.more = p, [], threading.Condition()
        self.th = threading.Thread(target=self.read, daemon=True)
        self.th.start()

    def read(self):
        for line in iter(self.p.stdout.readline, ""):
            with self.more:
                self.got.append(line)
                self.more.notify_all()

    def text(self):
        with self.more:
            return "".join(self.got)

    def until(self, done, secs):
        """waits for done(all read so far), at most `secs` -> whether it came"""
        end = time.monotonic() + secs
        with self.more:
            while not done("".join(self.got)):
                left = end - time.monotonic()
                if left <= 0 or not self.more.wait(left):
                    return done("".join(self.got))
            return True

    def rest(self):
        """all of it once the process ended (stopped before this is called)"""
        self.th.join(10)
        return self.text()


def stop(p):
    if p:
        p.kill()
        p.wait()


# the aioquic side: a client and a server of HTTP/0.9 over QUIC ("hq-interop"), and of HTTP/3
SIDE = r'''
import asyncio, hashlib, sys
sys.path.insert(0, sys.argv[1])
from aioquic.asyncio import connect, serve
from aioquic.asyncio.protocol import QuicConnectionProtocol
from aioquic.quic.configuration import QuicConfiguration
from aioquic.quic.events import StreamDataReceived, ConnectionTerminated
from aioquic.tls import CipherSuite, Epoch
from aioquic.h3.connection import H3_ALPN, H3Connection
from aioquic.h3.events import HeadersReceived, DataReceived


def pattern(n):
    return bytes(i % 251 for i in range(n))


class Hq(QuicConnectionProtocol):
    def __init__(self, *a, **kw):
        super().__init__(*a, **kw)
        self.waiters, self.bufs = {}, {}

    async def get(self, path):
        sid = self._quic.get_next_available_stream_id()
        self.bufs[sid] = bytearray()
        fut = self._loop.create_future()
        self.waiters[sid] = fut
        self._quic.send_stream_data(sid, ("GET %s\r\n" % path).encode(), end_stream=True)
        self.transmit()
        return await asyncio.wait_for(fut, 60)

    def quic_event_received(self, ev):
        if isinstance(ev, StreamDataReceived):
            if ev.stream_id in self.waiters:
                self.bufs[ev.stream_id].extend(ev.data)
                if ev.end_stream:
                    self.waiters.pop(ev.stream_id).set_result(bytes(self.bufs.pop(ev.stream_id)))
            else:
                # a server: the request
                b = self.bufs.setdefault(ev.stream_id, bytearray())
                b.extend(ev.data)
                if ev.end_stream:
                    # a request whole: its buffer goes (a part of one stays until its end)
                    del self.bufs[ev.stream_id]
                    path = b.decode().split()[1]
                    # here before the client's Finished: it came in 0-RTT packets
                    if not self._quic._handshake_complete:
                        print("early", path, flush=True)
                    self._quic.send_stream_data(ev.stream_id, pattern(int(path.strip("/"))), end_stream=True)
                    self.transmit()


class DecCount:
    # pylsqpack's decoder, counting the decoder stream's bytes it makes (section acknowledgements
    # of sections that named the dynamic table, insert count increments)
    def __init__(self, d, qp):
        self.d, self.qp = d, qp

    def feed_header(self, sid, data):
        out, h = self.d.feed_header(sid, data)
        self.qp[0] += len(out)
        return out, h

    def resume_header(self, sid):
        out, h = self.d.resume_header(sid)
        self.qp[0] += len(out)
        return out, h

    def __getattr__(self, n):
        return getattr(self.d, n)


class EncCount:
    # pylsqpack's encoder, counting the Section Acknowledgments among the peer decoder's
    # instructions it takes: one comes for each field section that named the dynamic table
    # (RFC 9204 4.4.1) -- Insert Count Increments alone prove no reference
    def __init__(self, e, qp):
        self.e, self.qp, self.buf = e, qp, b""

    def feed_decoder(self, data):
        # pylsqpack first: an instruction it refuses (an acknowledgement of no open section, RFC
        # 9204 4.4.1) raises here and is not counted
        result = self.e.feed_decoder(data)
        self.buf += data
        while self.buf:
            b = self.buf[0]
            # Section Acknowledgment 1xxxxxxx (7-bit stream ID), Stream Cancellation 01xxxxxx,
            # Insert Count Increment 00xxxxxx (6-bit integers)
            n = 7 if b & 0x80 else 6
            i = 1
            if b & ((1 << n) - 1) == (1 << n) - 1:
                while i < len(self.buf) and self.buf[i] & 0x80:
                    i += 1
                if i >= len(self.buf):
                    break  # the integer's rest comes with the next bytes
                i += 1
            if b & 0x80:
                self.qp[1] += 1
                # said as it comes (the server's runner waits for it): an acknowledgement after
                # the last answer's line counts too
                print("qpack", self.qp[0], self.qp[1], flush=True)
            self.buf = self.buf[i:]
        return result

    def __getattr__(self, n):
        return getattr(self.e, n)


class H3(QuicConnectionProtocol):
    def __init__(self, *a, **kw):
        super().__init__(*a, **kw)
        self.h3 = H3Connection(self._quic)
        # [our decoder's bytes, the peer decoder's bytes]: the dynamic table in use each way
        self.qp = [0, 0]
        self.h3._decoder = DecCount(self.h3._decoder, self.qp)
        self.h3._encoder = EncCount(self.h3._encoder, self.qp)
        self.waiters, self.bodies, self.heads = {}, {}, {}

    async def get(self, authority, path):
        sid = self._quic.get_next_available_stream_id()
        self.h3.send_headers(sid, [(b":method", b"GET"), (b":scheme", b"https"), (b":authority", authority.encode()), (b":path", path.encode()), (b"user-agent", b"aioquic"), (b"x-long", b"v" * 300)], end_stream=True)
        fut = self._loop.create_future()
        self.waiters[sid] = fut
        self.bodies[sid] = bytearray()
        self.transmit()
        return await asyncio.wait_for(fut, 60)

    def quic_event_received(self, ev):
        for e in self.h3.handle_event(ev):
            if isinstance(e, HeadersReceived):
                if e.stream_id in self.waiters:
                    self.heads[e.stream_id] = dict(e.headers)
                    if e.stream_ended:
                        self.waiters.pop(e.stream_id).set_result((self.heads[e.stream_id], b""))
                else:
                    h = dict(e.headers)
                    path = h.get(b":path", b"/0").decode()
                    body = pattern(int(path.strip("/") or "0"))
                    self.h3.send_headers(e.stream_id, [(b":status", b"200"), (b"content-length", str(len(body)).encode()), (b"server", b"aioquic"), (b"x-long", b"w" * 300)])
                    self.h3.send_data(e.stream_id, body, end_stream=True)
                    self.transmit()
                    print("qpack", self.qp[0], self.qp[1], flush=True)
            elif isinstance(e, DataReceived) and e.stream_id in self.waiters:
                self.bodies[e.stream_id].extend(e.data)
                if e.stream_ended:
                    self.waiters.pop(e.stream_id).set_result((self.heads.get(e.stream_id, {}), bytes(self.bodies.pop(e.stream_id))))


def out(path, data, *status):
    print(path, len(data), hashlib.sha256(data).hexdigest(), *status, flush=True)


async def client(port, ca, mode, paths):
    alpn = H3_ALPN if mode == "h3" else ["hq-interop"]
    def cfg():
        c = QuicConfiguration(is_client=True, alpn_protocols=alpn)
        c.load_verify_locations(ca)
        c.server_name = "localhost"
        if mode == "chacha":
            c.cipher_suites = [CipherSuite.CHACHA20_POLY1305_SHA256]
        return c
    tickets = []
    first = paths[:1] if mode in ("resume", "early") else paths
    proto = H3 if mode == "h3" else Hq
    async with connect("127.0.0.1", port, configuration=cfg(), create_protocol=proto, session_ticket_handler=tickets.append) as c:
        if mode == "parallel":
            res = await asyncio.gather(*[c.get(p) for p in paths])
            for p, d in zip(paths, res):
                out(p, d)
        else:
            for i, p in enumerate(first):
                if mode == "keyupdate" and i == 1:
                    # the phase of the key packets go out under: it turns with the first one sealed
                    # under the new key, not with the request
                    phase = c._quic._cryptos[Epoch.ONE_RTT].send.key_phase
                    c._quic.request_key_update()
                if mode == "cid" and i == 1:
                    # aioquic changes nothing without a spare ID of the peer's: the ID in use
                    # before and after shows whether it moved
                    before = c._quic._peer_cid.cid
                    c.change_connection_id()
                    print("cid", "changed" if c._quic._peer_cid.cid != before else "same", flush=True)
                if mode == "h3":
                    h, d = await c.get("localhost", p)
                    out(p, d, h.get(b":status", b"-").decode())
                else:
                    out(p, await c.get(p))
        if mode == "keyupdate":
            print("keyphase", phase, c._quic._cryptos[Epoch.ONE_RTT].send.key_phase, flush=True)
        if mode == "h3":
            # our decoder's bytes, and the peer decoder's Section Acknowledgments (sections of
            # ours that named its table) -- the dynamic table in use, not only the static one
            print("qpack", c.qp[0], c.qp[1], flush=True)
        print("suite", c._quic.tls.key_schedule.cipher_suite.name if c._quic.tls.key_schedule else "?", flush=True)
        # the Retry packets it took (aioquic counts those with a valid integrity tag)
        print("retries", c._quic._retry_count, flush=True)
        # a resumption needs the ticket, which comes in a frame of its own: waited for (2 s)
        if mode in ("resume", "early"):
            for _ in range(40):
                if tickets:
                    break
                await asyncio.sleep(0.05)
    if mode in ("resume", "early") and not tickets:
        print("no session ticket came", flush=True)
        sys.exit(1)
    if mode in ("resume", "early") and tickets:
        c2 = cfg()
        c2.session_ticket = tickets[-1]
        async with connect("127.0.0.1", port, configuration=c2, create_protocol=Hq, wait_connected=(mode != "early")) as c:
            for p in paths[1:]:
                out(p, await c.get(p))
            print("resumed", c._quic.tls.session_resumed, "early", c._quic.tls.early_data_accepted, flush=True)


async def server(port, cert, key, mode):
    alpn = H3_ALPN if mode == "h3" else ["hq-interop"]
    c = QuicConfiguration(is_client=False, alpn_protocols=alpn, max_datagram_frame_size=None)
    c.load_cert_chain(cert, key)
    store = {}
    await serve("127.0.0.1", port, configuration=c, create_protocol=H3 if mode == "h3" else Hq,
                # (a ticket is good once: none for one that was used, the handshake is a full one then)
                session_ticket_fetcher=lambda t: store.pop(t, None), session_ticket_handler=lambda t: store.__setitem__(t.ticket, t),
                retry=(mode == "retry"))
    print("ready", flush=True)
    await asyncio.Future()


if __name__ == "__main__":
    if sys.argv[2] == "client":
        asyncio.run(client(int(sys.argv[3]), sys.argv[4], sys.argv[5], sys.argv[6:]))
    else:
        asyncio.run(server(int(sys.argv[3]), sys.argv[4], sys.argv[5], sys.argv[6]))
'''


def ensure_aioquic():
    """aioquic and pylsqpack to import from PY (the kept folder, or this run's own) -> why not, or """""
    global PY
    # the versions of the documented runs (docs/EXTERNAL_SUITES.md); delete build/py-aioquic-* for
    # them anew
    packages, why = pypi_dir.ensure(PY, ["aioquic", "pylsqpack"], ["--only-binary", ":all:", "aioquic==1.9.2", "pylsqpack==1.1.3"], 600)
    PY = packages or PY
    return why


def lines(text):
    return [l.split() for l in text.splitlines() if l.strip()]


def qpack_into_netio(text):
    """the last "qpack OURS PEERS" line of aioquic's side: netio's decoder acknowledged field
    sections of aioquic's that named its dynamic table (PEERS: Section Acknowledgments) -- aioquic's
    encoder uses the table netio offers in its SETTINGS.  The other way cannot show with aioquic
    1.9.2: it offers no table of its own (capacity 0, no blocked streams), so netio's encoder is
    checked against pylsqpack (the qpack part) and against netio (coretest)"""
    last = [l.split() for l in text.splitlines() if l.startswith("qpack ")]
    return bool(last) and len(last[-1]) == 3 and last[-1][2].isdigit() and int(last[-1][2]) > 0


def got_all(t, what, r, paths, status=None):
    """every path's length and digest (and its HTTP status, with `status`) in the output of the finished
    process r, exactly one line each (a wrong one before a right one is no success), and its exit
    status 0 (a client that printed them and failed after is no success either)"""
    rows = [l for l in lines(r.stdout) if l and l[0].startswith("/")]
    count = {}
    for l in rows:
        count[l[0]] = count.get(l[0], 0) + 1
    ls = {l[0]: l for l in rows}
    # the paths asked for and no others; path, length and digest each (a line short of them is
    # a failure, not an exception)
    ok = r.returncode == 0 and set(count) == set(paths) and all(count.get(p) == 1 and len(ls[p]) >= 3 and ls[p][1] == str(int(p[1:])) and ls[p][2] == digest(int(p[1:])) and (status is None or ls[p][3:] == [status]) for p in paths)
    return t.check(ok, what, f"status {r.returncode}: " + (r.stdout + r.stderr)[-400:])


def aioquic_side(t, tmp):
    side = tmp / "side.py"
    side.write_text(SIDE)
    py = lambda *a, timeout=180: subprocess.run([sys.executable, "-I", str(side), str(PY)] + [str(x) for x in a], capture_output=True, text=True, timeout=timeout)

    # aioquic's client against netio's server
    for retry in (False, True):
        tag = " (Retry)" if retry else ""
        args = [str(CORETEST), "--quic-serve", "PORT", "--tls", str(tmp)] + (["--retry"] if retry else [])
        srv, port = start(args)
        if not t.check(srv is not None, "netio's QUIC server starts" + tag):
            continue
        ca = tmp / "ca.pem"
        try:
            # (its reader's thread may not start: the server is stopped all the same)
            said = Output(srv)
            r = py("client", port, ca, "plain", "/5000000", "/1", "/100000")
            got_all(t, "aioquic client: 5 MB, 1 byte, 100 KB" + tag, r, ["/5000000", "/1", "/100000"])
            t.check(f"retries {int(retry)}\n" in r.stdout, f"aioquic client: {'a Retry came first' if retry else 'no Retry came'}" + tag, r.stdout[-300:])
            if retry:
                continue
            paths = ["/%d" % (1000 * (i + 1)) for i in range(20)]
            r = py("client", port, ca, "parallel", *paths)
            got_all(t, "aioquic client: 20 streams at once", r, paths)
            r = py("client", port, ca, "resume", "/2000", "/3000")
            got_all(t, "aioquic client: a resumption", r, ["/2000", "/3000"])
            t.check("resumed True" in r.stdout, "aioquic client: the session was resumed", r.stdout[-300:])
            r = py("client", port, ca, "early", "/2000", "/4000")
            got_all(t, "aioquic client: 0-RTT", r, ["/2000", "/4000"])
            t.check("early True" in r.stdout, "aioquic client: the 0-RTT data was taken", r.stdout[-300:] + r.stderr[-300:])
            # (the request itself: netio's server counts the stream bytes that came in 0-RTT packets)
            t.check(said.until(lambda s: "early /4000\n" in s, 5) and said.text().count("early ") == 1, "aioquic client: its request came to netio in 0-RTT", said.text()[-300:])
            r = py("client", port, ca, "keyupdate", "/100000", "/2000000", "/3000")
            got_all(t, "aioquic client: a key update after the first answer, 2 MB under the new keys", r, ["/100000", "/2000000", "/3000"])
            t.check("keyphase 0 1" in r.stdout, "aioquic client: packets went out under the next key phase", r.stdout[-300:])
            r = py("client", port, ca, "cid", "/1000", "/500000")
            got_all(t, "aioquic client: a new connection ID after the first answer, 500 KB on it", r, ["/1000", "/500000"])
            t.check("cid changed" in r.stdout, "aioquic client: the connection ID in use did change", r.stdout[-300:])
            r = py("client", port, ca, "chacha", "/1000", "/200000")
            got_all(t, "aioquic client: ChaCha20-Poly1305 only", r, ["/1000", "/200000"])
            t.check("CHACHA20" in r.stdout, "aioquic client: the suite was ChaCha20-Poly1305", r.stdout[-200:])
        finally:
            stop(srv)

    # aioquic's server against netio's client
    if subprocess.run([str(CORETEST), "--tls-pki", str(tmp / "pki")] if (tmp / "pki").mkdir() is None else [], capture_output=True, timeout=60).returncode != 0:
        t.check(False, "the PKI files")
        return
    for mode in ("plain", "retry"):
        srv, port = start([sys.executable, "-I", str(side), str(PY), "server", "PORT", str(tmp / "pki" / "server.pem"), str(tmp / "pki" / "server.key"), mode])
        if not t.check(srv is not None, f"aioquic's server starts ({mode})"):
            continue
        cli = lambda *a: subprocess.run([str(CORETEST), "--quic-client", f"https://localhost:{port}" + a[0]] + list(a[1:]) + ["--ca", str(tmp / "pki" / "ca.pem")], capture_output=True, text=True, timeout=120)
        try:
            # (its reader's thread may not start: the server is stopped all the same)
            said = Output(srv)
            if mode == "retry":
                r = cli("/100000", "/1000")
                got_all(t, "netio client: through aioquic's Retry", r, ["/100000", "/1000"])
                continue
            r = cli("/5000000", "/1", "/300000")
            got_all(t, "netio client: 5 MB, 1 byte, 300 KB from aioquic", r, ["/5000000", "/1", "/300000"])
            r = cli("/1000", "/2000", "--resume")
            got_all(t, "netio client: a resumption at aioquic", r, ["/1000", "/2000"])
            t.check("resumed true" in r.stdout, "netio client: resumed", r.stdout[-200:])
            r = cli("/1000", "/2000", "--early")
            got_all(t, "netio client: 0-RTT at aioquic", r, ["/1000", "/2000"])
            t.check("early Accepted" in r.stdout, "netio client: aioquic took the 0-RTT", r.stdout[-200:])
            # (the request itself, not the handshake's word for it alone)
            t.check(said.until(lambda s: "early /2000\n" in s, 5) and "early /1000\n" not in said.text(), "netio client: its request came to aioquic in 0-RTT", said.text()[-300:])
            r = cli("/100000", "/1000000", "/2000", "--keyupdate")
            got_all(t, "netio client: a key update at aioquic", r, ["/100000", "/1000000", "/2000"])
            # the update itself went (the core notes one asked for until it may go): netio's own
            # count of key updates (aioquic starts none), beside the answers under the new keys
            ku = [l for l in lines(r.stdout) if l[0] == "key_updates"]
            t.check(len(ku) == 1 and len(ku[0]) == 2 and ku[0][1].isdigit() and int(ku[0][1]) >= 1, "netio client: its key update went (key_updates >= 1)", r.stdout[-200:])
            r = cli("/100000", "/1000000", "/2000", "--migrate")
            got_all(t, "netio client: a migration to a new port at aioquic", r, ["/100000", "/1000000", "/2000"])
        finally:
            stop(srv)


def stream_end(trace):
    """the final size of stream 0's answer in s_client's -trace output (Offset + Len of the first
    STREAM frame with Fin received on it), None before one came"""
    m = re.search(r"Received Frame: Stream \([^)]*Fin[^)]*\)\r?\n\s+Stream id: 0\r?\n\s+Offset: (\d+)\r?\n\s+Len: (\d+)\r?\n", trace.decode(errors="replace"))
    return int(m[1]) + int(m[2]) if m else None


def after_info(out):
    """what s_client wrote to stdout after its session information (whose last line is "---"):
    the answer's bytes"""
    i = out.rfind(b"\n---\n")
    return out[i + 5:] if i >= 0 else b""


def drain(f, box):
    """everything f gives, into box (a thread of its own: no pipe fills while the script waits)"""
    while True:
        chunk = f.read1(65536)
        if not chunk:
            return
        box.append(chunk)


def openssl_side(t, tmp, asked):
    # an OpenSSL without s_client -quic -trace (not installed, or built without ssl-trace):
    # asked for alone (--only openssl), a run that checked nothing is a failure
    helped = subprocess.run(["openssl", "s_client", "-help"], capture_output=True, text=True, timeout=20) if shutil.which("openssl") else None
    if helped is None or "-quic" not in helped.stderr + helped.stdout or "-trace" not in helped.stderr + helped.stdout:
        why = "not installed" if helped is None else "no s_client -quic -trace"
        if asked:
            t.check(False, f"openssl with s_client -quic -trace (--only openssl): {why}")
        else:
            t.known.append(f"openssl: {why}")
        return
    srv, port = start([str(CORETEST), "--quic-serve", "PORT", "--tls", str(tmp)])
    if not t.check(srv is not None, "netio's QUIC server starts (openssl)"):
        return
    # s_client's -trace names each QUIC frame it takes; written to a terminal (this pty's other
    # side, without the terminal's output processing) it comes line by line, so the answer's end
    # (its STREAM frame with Fin) shows while the session runs
    master = slave = None
    trace, ended = [], threading.Event()
    p = None
    try:
        try:
            master, slave = pty.openpty()
        except OSError as e:
            t.check(False, "openssl s_client -quic: a pseudo-terminal for its trace", str(e))
            return
        attrs = termios.tcgetattr(slave)
        attrs[1] &= ~termios.OPOST
        termios.tcsetattr(slave, termios.TCSANOW, attrs)

        def read_trace():
            while True:
                try:
                    chunk = os.read(master, 65536)
                except OSError:
                    # EIO: the terminal's side closed
                    return
                if not chunk:
                    return
                trace.append(chunk)
                if stream_end(b"".join(trace)) is not None:
                    ended.set()

        threading.Thread(target=read_trace, daemon=True).start()
        # -adv: {fin} ends the request's stream and {quit} the session, both keeping stdin open
        # (its end of file would close the connection, maybe before the answer came)
        p = subprocess.Popen(["openssl", "s_client", "-quic", "-adv", "-trace", "-msgfile", os.ttyname(slave), "-alpn", "hq-interop", "-connect", f"127.0.0.1:{port}", "-servername", "localhost", "-CAfile", str(tmp / "ca.pem"), "-verify_return_error"],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        out, err = [], []
        readers = [threading.Thread(target=drain, args=(p.stdout, out), daemon=True), threading.Thread(target=drain, args=(p.stderr, err), daemon=True)]
        for th in readers:
            th.start()
        # a client that ended before it read everything (a broken pipe): its output and status
        # judged as any other, the other suites go on
        try:
            p.stdin.write(b"GET /1000\r\n")
            p.stdin.flush()
            time.sleep(0.5)
            p.stdin.write(b"{fin}\n")
            p.stdin.flush()
        except BrokenPipeError:
            pass
        # the answer's end seen (within 15 s), then its bytes up to that size on stdout (s_client
        # writes them after the frame's trace)
        deadline = time.monotonic() + 15
        ended.wait(15)
        size = stream_end(b"".join(trace))
        while size is not None and len(after_info(b"".join(out))) < size and p.poll() is None and time.monotonic() < deadline:
            time.sleep(0.05)
        # then the session's orderly end: {quit} closes the connection, s_client ends with 0
        try:
            p.stdin.write(b"{quit}\n")
            p.stdin.flush()
        except BrokenPipeError:
            pass
        killed = False
        try:
            p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
            killed = True
        for th in readers:
            th.join(5)
        stdout = b"".join(out)
        body = after_info(stdout)
        text = stdout.decode(errors="replace") + b"".join(err).decode(errors="replace")
        # one this script had to stop is no success, whatever it wrote before
        t.check(not killed and p.returncode == 0, "openssl s_client -quic: ended by {quit} without an error", f"status {p.returncode}" + (" (killed after 5 s)" if killed else "") + ": " + text[-300:])
        # the whole answer and nothing more: its bytes after the session information, and the
        # stream's final size in its FIN
        t.check(size == 1000 and body == pattern(1000), "openssl s_client -quic: GET /1000 answered with exactly its 1000 bytes, then the stream's end", f"{len(body)} bytes, stream end at {size}: " + text[-300:])
        t.check("Verify return code: 0" in text, "openssl s_client -quic: the handshake and the certificate", text[-600:])
        t.check("ALPN protocol: hq-interop" in text and "Protocol: QUICv1" in text, "openssl s_client -quic: QUICv1 with ALPN hq-interop", text[-300:])
    finally:
        if p is not None and p.poll() is None:
            p.kill()
            p.wait()
        # (only what was opened)
        for fd in (slave, master):
            if fd is not None:
                os.close(fd)
        stop(srv)


def h3_side(t, tmp):
    side = tmp / "side.py"
    side.write_text(SIDE)
    py = lambda *a: subprocess.run([sys.executable, "-I", str(side), str(PY)] + [str(x) for x in a], capture_output=True, text=True, timeout=180)
    srv, port = start([str(CORETEST), "--h3-serve", "PORT", "--tls", str(tmp)])
    if t.check(srv is not None, "netio's HTTP/3 server starts"):
        try:
            r = py("client", port, tmp / "ca.pem", "h3", "/3000000", "/0", "/100", "/50000")
            got_all(t, "aioquic's HTTP/3 client: 3 MB, an empty body, 100 B, 50 KB, each with status 200", r, ["/3000000", "/0", "/100", "/50000"], "200")
            t.check(qpack_into_netio(r.stdout), "aioquic's HTTP/3 client: its requests use the dynamic table netio's server offers (acknowledged)", r.stdout[-300:])
        finally:
            stop(srv)
    if not (tmp / "pki" / "server.pem").exists():
        (tmp / "pki").mkdir(exist_ok=True)
        made = subprocess.run([str(CORETEST), "--tls-pki", str(tmp / "pki")], capture_output=True, timeout=60)
        # the PKI's failure said as itself, not as a server that does not start later
        if not t.check(made.returncode == 0 and (tmp / "pki" / "server.pem").exists(), "the test PKI for aioquic's HTTP/3 server (--tls-pki)", f"status {made.returncode}"):
            return
    srv, port = start([sys.executable, "-I", str(side), str(PY), "server", "PORT", str(tmp / "pki" / "server.pem"), str(tmp / "pki" / "server.key"), "h3"])
    if t.check(srv is not None, "aioquic's HTTP/3 server starts"):
        try:
            # (its reader's thread may not start: the server is stopped all the same)
            output = Output(srv)
            r = subprocess.run([str(CORETEST), "--h3-client", f"https://localhost:{port}/2000000", "/0", "/777", "--ca", str(tmp / "pki" / "ca.pem")], capture_output=True, text=True, timeout=120)
            got_all(t, "netio's HTTP/3 client at aioquic: 2 MB, an empty body, 777 B, each with status 200", r, ["/2000000", "/0", "/777"], "200")
            # the server's lines (after each answer, and as acknowledgements come) until one shows
            # an acknowledgement of netio's, within 5 s, before it stops
            output.until(qpack_into_netio, 5)
        finally:
            stop(srv)
        said = output.rest()
        t.check(qpack_into_netio(said), "netio's HTTP/3 client at aioquic: the answers use the dynamic table netio's client offers (acknowledged)", said[-300:])


QPACK_SIDE = r'''
import random, subprocess, sys
sys.path.insert(0, sys.argv[1])
from pylsqpack import Decoder, Encoder, StreamBlocked

tool = subprocess.Popen([sys.argv[2], "--qpack-tool"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

def ask(line):
    tool.stdin.write(line + "\n")
    tool.stdin.flush()
    out = []
    while True:
        l = tool.stdout.readline()
        if not l:
            raise SystemExit("the tool ended")
        l = l.strip()
        if l == ".":
            return out
        out.append(l)

def show(h):
    return ";".join(n.hex() + "=" + v.hex() for n, v in h)

rnd = random.Random(int(sys.argv[3]))
names = [b":method", b":path", b":authority", b"user-agent", b"accept", b"cookie", b"x-trace", b"x-long", b"content-type", b"cache-control"]
def lst():
    h = [(b":method", rnd.choice([b"GET", b"POST", b"PUT"])), (b":path", b"/p/%d" % rnd.randrange(20))]
    for _ in range(rnd.randrange(1, 8)):
        n = rnd.choice(names[2:])
        v = rnd.choice([b"same", b"other", b"x" * rnd.randrange(1, 900), bytes(rnd.randrange(32, 127) for _ in range(rnd.randrange(0, 40)))])
        h.append((n, v))
    return h

bad = 0
# pylsqpack encodes, netpkt decodes; the sections go in a shuffled order behind their inserts
enc = Encoder()
cap = enc.apply_settings(4096, 16)
ask("enc %s" % cap.hex())
lists = {}
held = []
read = set()
# Section Acknowledgments (RFC 9204 4.4.1: 1xxxxxxx, a 7-bit stream ID) among the decoder instructions
# pylsqpack's encoder took: each says netpkt read a section that named the table
acks = 0

def section_acks(b):
    n = i = 0
    while i < len(b):
        bits = 7 if b[i] & 0x80 else 6
        n += b[i] >> 7
        more = b[i] & ((1 << bits) - 1) == (1 << bits) - 1
        i += 1
        while more and i < len(b):
            more = b[i] & 0x80
            i += 1
    return n

def answer(lines, what):
    # the tool's lines: a list read (right or not), decoder instructions, an error
    global bad, acks
    for l in lines:
        if l.startswith("fields"):
            _, s2, f = (l.split(" ", 2) + [""])[:3]
            if f == show(lists[int(s2)]) and int(s2) not in read:
                read.add(int(s2))
            else:
                bad += 1
        elif l.startswith("dinstr"):
            if len(l) > 7:
                # (one it refuses raises, and is not counted)
                b = bytes.fromhex(l[7:])
                enc.feed_decoder(b)
                acks += section_acks(b)
        elif l.startswith("error"):
            bad += 1
            print(what, l)

def deliver(held):
    rnd.shuffle(held)
    # every section first, then the encoder stream (blocked ones wait for it)
    for sid2, _, b in held:
        answer(ask("dec %d %s" % (sid2, b.hex())), "decode error")
    for _, es2, _ in sorted(held):
        if es2:
            answer(ask("enc %s" % es2.hex()), "encoder stream error")

dynamic1 = 0
for i in range(400):
    sid = i * 4
    h = lst()
    lists[sid] = h
    es, block = enc.encode(sid, h)
    if block and block[0] != 0:
        dynamic1 += 1
    held.append((sid, es, block))
    if len(held) >= rnd.randrange(1, 6):
        deliver(held)
        held = []
# what is still held goes too; then every list must have been read, each once and right
deliver(held)
bad += 400 - len(read)
# sections that name the dynamic table (a Required Insert Count other than 0, the prefix's first
# byte): the table netpkt offers is in use, not literals and static entries alone
if dynamic1 == 0:
    bad += 1
    print("pylsqpack's encoder named no dynamic entry in 400 sections")
# each of them acknowledged (RFC 9204 4.4.1), counted where the encoder took it
if acks != dynamic1:
    bad += 1
    print("netpkt's decoder acknowledged", acks, "of", dynamic1, "sections with dynamic entries")
print("pylsqpack->netpkt", 400, "lists", bad, "bad", dynamic1, "with dynamic entries", acks, "acknowledged")

# netpkt encodes, pylsqpack decodes
bad2 = 0
dec = Decoder(4096, 16)
r = ask("settings 4096 16")
cap = bytes.fromhex(r[0].split(" ", 1)[1]) if len(r[0]) > 6 else b""
if cap:
    dec.feed_encoder(cap)
pending = {}
# sections that name the dynamic table (a Required Insert Count other than 0, the prefix's first
# byte): the table pylsqpack offers is in use, not literals and static entries alone
dynamic = 0
for i in range(400):
    sid = i * 4
    h = lst()
    out = ask("encode %d %s" % (sid, show(h)))
    instr = bytes.fromhex(out[0].split(" ", 1)[1]) if len(out[0]) > 6 else b""
    block = bytes.fromhex(out[1].split(" ", 1)[1])
    if block and block[0] != 0:
        dynamic += 1
    # half the time the section comes before the inserts
    order = rnd.random() < 0.5
    def section():
        try:
            dinstr, got = dec.feed_header(sid, block)
            return dinstr, got
        except StreamBlocked:
            pending[sid] = h
            return b"", None
    if order:
        dinstr, got = section()
        unblocked = dec.feed_encoder(instr) if instr else []
    else:
        unblocked = dec.feed_encoder(instr) if instr else []
        dinstr, got = section()
    if got is not None and list(got) != h:
        bad2 += 1
    for s2 in unblocked:
        d2, got2 = dec.resume_header(s2)
        dinstr += d2
        if list(got2) != pending.pop(s2):
            bad2 += 1
    if dinstr:
        refused = [l for l in ask("decoder %s" % dinstr.hex()) if l.startswith("error")]
        if refused:
            bad2 += 1
            print("decoder instructions refused, seed", sys.argv[3], "stream", sid, refused)
bad2 += len(pending)
if dynamic == 0:
    bad2 += 1
    print("netpkt's encoder named no dynamic entry in 400 sections")
print("netpkt->pylsqpack", 400, "lists", bad2, "bad", dynamic, "with dynamic entries")
tool.stdin.close()
# the tool ended well too (its answers and then an error are no success)
try:
    rc = tool.wait(timeout=30)
except subprocess.TimeoutExpired:
    tool.kill()
    rc = -1
if rc != 0:
    print("qpack tool status", rc)
    sys.exit(1)
'''


def qpack_side(t, tmp):
    side = tmp / "qpack_side.py"
    side.write_text(QPACK_SIDE)
    for seed in (1, 2):
        # the driver in a session of its own: past its time the whole group goes (the driver
        # and the coretest --qpack-tool it started), not the driver alone
        p = subprocess.Popen([sys.executable, "-I", str(side), str(PY), str(CORETEST), str(seed)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, start_new_session=True)
        try:
            so, se = p.communicate(timeout=300)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            p.communicate()
            raise
        r = subprocess.CompletedProcess(p.args, p.returncode, so, se)
        out = r.stdout + r.stderr
        t.check(r.returncode == 0 and "pylsqpack->netpkt 400 lists 0 bad" in out.replace(",", ""), f"QPACK: pylsqpack encodes, netpkt decodes (seed {seed})", f"status {r.returncode}: " + out[-500:])
        t.check(r.returncode == 0 and "netpkt->pylsqpack 400 lists 0 bad" in out.replace(",", ""), f"QPACK: netpkt encodes, pylsqpack decodes (seed {seed})", f"status {r.returncode}: " + out[-500:])


def suite(t, name, fn, *args):
    """one suite: a process of it still running after its time (subprocess's TimeoutExpired, the
    process killed), one that does not start (OSError: found, but not to be run) or a thread that does
    not (RuntimeError) is a failed check of this suite, and the other suites still run"""
    print(name)
    try:
        fn(t, *args)
    except subprocess.TimeoutExpired as e:
        cmd = " ".join(str(x) for x in e.cmd) if isinstance(e.cmd, (list, tuple)) else str(e.cmd)
        t.check(False, f"{name}: every process ended in time", f"{cmd[:200]} still running after {e.timeout} s")
    except OSError as e:
        t.check(False, f"{name}: every process started", str(e))
    except RuntimeError as e:
        t.check(False, f"{name}: every thread started", str(e))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", choices=["aioquic", "openssl", "h3", "qpack"])
    ap.add_argument("--no-python", action="store_true")
    a = ap.parse_args()
    if a.no_python and a.only in ("aioquic", "h3", "qpack"):
        ap.error(f"--only {a.only} needs Python's packages (not with --no-python)")
    if not CORETEST.exists():
        sys.exit("build/linux/coretest is missing: python build_rs.py app coretest --target linux")
    t = Tally()
    with tempfile.TemporaryDirectory(prefix="quic_check") as d:
        tmp = Path(d)
        # without the packages the suites that need them are a failed check, OpenSSL's still runs
        python = not a.no_python
        if python and a.only in (None, "aioquic", "h3", "qpack"):
            why = ensure_aioquic()
            python = t.check(not why, "aioquic and pylsqpack from PyPI (600 s): the suites aioquic, h3 and qpack", why)
            # (the packages are no check of their own)
            t.ok -= bool(python)
        if a.only in (None, "aioquic") and python:
            suite(t, "aioquic", aioquic_side, tmp)
        if a.only in (None, "openssl"):
            suite(t, "openssl", openssl_side, tmp, a.only == "openssl")
        if a.only in (None, "h3") and python:
            suite(t, "h3", h3_side, tmp)
        if a.only in (None, "qpack") and python:
            suite(t, "qpack", qpack_side, tmp)
    print(f"{t.ok} passed, {len(t.bad)} failed" + (f", known: {'; '.join(t.known)}" if t.known else ""))
    # a run that checked nothing (no suite could run) is no success
    if t.ok == 0 and not t.bad:
        print("no check ran")
        sys.exit(1)
    sys.exit(1 if t.bad else 0)


if __name__ == "__main__":
    main()
