#!/usr/bin/env python3
"""The microphone on Linux (lib/plat/linux_capture.rs) against a PulseAudio server made up here, never a real
one and never a real microphone: the server speaks the native protocol on a socket in a temporary folder and
"records" a 440 Hz tone.  audiotest --test capture-server does the app's side (it refuses any other server):
the stream's properties, the tone, cork and uncork, a source that moves, a stream that is killed and made
anew, one that is moved to a monitor (what the speakers play), the refusals (access, no source, only a monitor).
Then a server that hangs, its queue of connections full: audiotest --test stuck-server gives up soon.
  python build_rs.py app audiotest --target linux
  python3 apps/audiotest/tests/pulse_capture.py [build/linux/audiotest]
"""
import math
import os
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time

ERROR, REPLY, CREATE, DELETE, AUTH, NAME, CORK, KILLED, MOVED = 0, 2, 5, 6, 8, 9, 58, 65, 79
ACCESS, NOENTITY = 1, 5
CONTROL = 0xFFFFFFFF
failures = 0


def check(ok, name):
    global failures
    failures += not ok
    print(("PASS " if ok else "FAIL ") + name, flush=True)


def u32(v):
    return b"L" + struct.pack(">I", v)


def text(s):
    return b"t" + s.encode() + b"\0"


def read_args(b):
    """a tag struct -> its values (a property list: a dict)"""
    out, at = [], 0

    def zero(at):
        end = b.index(0, at)
        return b[at:end].decode(), end + 1

    while at < len(b):
        tag, at = b[at:at + 1], at + 1
        if tag == b"L":
            out.append(struct.unpack_from(">I", b, at)[0])
            at += 4
        elif tag == b"B":
            out.append(b[at])
            at += 1
        elif tag in b"10":
            out.append(tag == b"1")
        elif tag == b"N":
            out.append(None)
        elif tag == b"t":
            s, at = zero(at)
            out.append(s)
        elif tag == b"x":
            n = struct.unpack_from(">I", b, at)[0]
            out.append(b[at + 4:at + 4 + n])
            at += 4 + n
        elif tag == b"a":
            out.append(struct.unpack_from(">BBI", b, at))
            at += 6
        elif tag in b"mv":
            n = b[at] * (1 if tag == b"m" else 4)
            out.append(b[at + 1:at + 1 + n])
            at += 1 + n
        elif tag == b"P":
            props = {}
            while b[at:at + 1] == b"t":
                key, at = zero(at + 1)
                n = struct.unpack_from(">I", b, at + 1)[0]  # (its length, then the bytes with their own)
                props[key] = b[at + 10:at + 10 + n].rstrip(b"\0").decode()
                at += 10 + n
            out.append(props)
            at += 1
        else:
            raise ValueError(f"tag {tag} at {at}")
    return out


class Client:
    """a connection: at most one record stream"""

    def __init__(self, conn, number):
        self.conn, self.lock, self.number = conn, threading.Lock(), number
        self.corks, self.recording, self.over, self.n = [], False, False, 0

    def send(self, channel, payload):
        with self.lock:
            self.conn.sendall(struct.pack(">5I", len(payload), channel, 0, 0, 0) + payload)

    def command(self, cmd, tag, args=b""):
        self.send(CONTROL, u32(cmd) + u32(tag) + args)

    def get(self, n):
        b = b""
        while len(b) < n:
            part = self.conn.recv(n - len(b))
            if not part:
                raise EOFError
            b += part
        return b

    def serve(self):
        try:
            while True:
                size, channel = struct.unpack(">5I", self.get(20))[:2]
                cmd, tag, *args = read_args(self.get(size))
                if channel == CONTROL:
                    self.answer(cmd, tag, args)
        except (EOFError, OSError):
            self.over = True

    def answer(self, cmd, tag, args):
        if cmd == AUTH:
            self.command(REPLY, tag, u32(32))
        elif cmd == NAME:
            self.command(REPLY, tag, u32(self.number))
        elif cmd == CREATE:
            self.create(tag, args)
        elif cmd == CORK:
            self.corks.append(args[1])
            self.recording = not args[1]
            self.command(REPLY, tag)
            if self.corks == [True, False]:
                threading.Thread(target=self.trouble if self.number == 0 else self.monitor, daemon=True).start()
        elif cmd == DELETE:
            self.recording = False
            self.command(REPLY, tag)

    def create(self, tag, args):
        source = "fake-mic"
        if self.number == 0:
            spec, _, _, name, _, corked, frag = args[:7]
            props = next(a for a in args if isinstance(a, dict))
            check(spec == (5, 1, 16000) and name is None and not corked, f"server: float32, 16 kHz, mono from the default source ({spec})")
            check(frag == 1280, f"server: blocks of 20 ms ({frag} bytes)")
            check(props.get("media.role") == "phone" and props.get("filter.want") == "echo-cancel", "server: speech for a call: the echo canceller is asked for")
        elif self.number == 3:
            return self.command(ERROR, tag, u32(ACCESS))
        elif self.number == 4:
            return self.command(ERROR, tag, u32(NOENTITY))
        elif self.number == 5:
            source = "speakers.monitor"
        spec = b"a" + struct.pack(">BBI", 5, 1, 16000)
        self.command(REPLY, tag, u32(7) + u32(1) + u32(1 << 20) + u32(1280) + spec + b"m\x01\x00" + u32(0) + text(source) + b"0" + b"U" + struct.pack(">Q", 5000))
        self.recording = True
        threading.Thread(target=self.record, daemon=True).start()

    def record(self):
        """20 ms of the tone every 20 ms"""
        due = time.monotonic()
        try:
            while not self.over:
                if self.recording:
                    self.send(7, b"".join(struct.pack("<f", 0.25 * math.sin(2 * math.pi * 440 * (self.n + i) / 16000)) for i in range(320)))
                    self.n += 320
                due += 0.02
                time.sleep(max(0, due - time.monotonic()))
        except OSError:
            self.over = True

    def trouble(self):
        """the source moves, then the stream is killed"""
        time.sleep(0.4)
        self.command(MOVED, CONTROL, u32(7) + u32(1) + text("other-mic") + b"0" + u32(1 << 20) + u32(1280) + b"U" + struct.pack(">Q", 5000))
        time.sleep(0.4)
        self.recording = False
        self.command(KILLED, CONTROL, u32(7))

    def monitor(self):
        """the stream moves to a monitor, and what the speakers play follows at once"""
        time.sleep(0.3)
        self.recording = False
        moved = u32(MOVED) + u32(CONTROL) + u32(7) + u32(2) + text("speakers.monitor") + b"0" + u32(1 << 20) + u32(1280) + b"U" + struct.pack(">Q", 5000)
        loud = struct.pack("<320f", *([0.9] * 320))
        with self.lock:
            self.conn.sendall(b"".join(struct.pack(">5I", len(p), c, 0, 0, 0) + p for c, p in [(CONTROL, moved)] + [(7, loud)] * 8))


def main():
    program = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "build/linux/audiotest")
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "fake-pulse")
        listener = socket.socket(socket.AF_UNIX)
        listener.bind(path)
        listener.listen()
        clients = []

        def accept():
            while True:
                conn, _ = listener.accept()
                clients.append(Client(conn, len(clients)))
                threading.Thread(target=clients[-1].serve, daemon=True).start()

        threading.Thread(target=accept, daemon=True).start()
        env = {k: v for k, v in os.environ.items() if not k.startswith(("jfgui_AUDIO", "PULSE_"))}
        code = subprocess.run([program, "--test", "capture-server"], env={**env, "PULSE_SERVER": "unix:" + path}, timeout=60).returncode
        # a server that hangs: it listens, its queue is full, and nobody takes a connection
        path = os.path.join(folder, "stuck-pulse")
        hung = socket.socket(socket.AF_UNIX)
        hung.bind(path)
        hung.listen(0)
        waiting = []
        while len(waiting) < 100:
            waiting.append(socket.socket(socket.AF_UNIX))
            waiting[-1].setblocking(False)
            try:
                waiting[-1].connect(path)
            except BlockingIOError:
                break
        try:
            stuck = subprocess.run([program, "--test", "stuck-server"], env={**env, "PULSE_SERVER": "unix:" + path}, timeout=40).returncode
        except subprocess.TimeoutExpired:
            stuck = "no end after 40 s"
    check(code == 0, "the app's side")
    check(stuck == 0, f"a server that hangs holds the app up for a moment only ({stuck})")
    check(clients[0].corks == [True, False], f"server: pause corks the stream, start uncorks it ({clients[0].corks})")
    check(len(clients) == 6, f"server: {len(clients)} connections, one for each stream")
    print(f"pulse_capture: {failures} failure(s)")
    return failures


sys.exit(main())
