"""ws_check.py -- netio's WebSocket (RFC 6455, permessage-deflate RFC 7692) against Node's ws,
Python's websockets and the Autobahn|Testsuite.

    python tools/ws_check.py [--target linux] [--only python|node|autobahn] [--autobahn]

Needs build/<target>/nettest (python build_rs.py app nettest --target linux), node with the ws
module (NODE_PATH=/usr/share/nodejs: ws 8.19) and Python's websockets (15.0.1).  --autobahn
(or --only autobahn) also runs the Autobahn|Testsuite in Docker (the image AUTOBAHN below,
AutobahnTestSuite 25.10.1, pulled on the first run: 390 MB); without Docker that part is skipped.
Right after joining the docker group: sg docker -c "python3 tools/ws_check.py --only autobahn".

  python-server  websockets' echo server with several deflate settings, netio's client
                 (nettest --ws-peer) with several of its own: every message back (websockets
                 inflates with the agreed window and context, so a match netio reached too far
                 back fails the message), and both ends saw the same agreement
  python-client  netio's echo server (nettest --ws-echo) with several settings, websockets'
                 client with several: the same checks the other way round
  node-server, node-client   the same with ws (Node)
  autobahn       its fuzzing client against nettest --ws-echo (cases 1 to 13: framing, pings,
                 reserved bits, opcodes, fragments, UTF-8, close codes, limits, 12 and 13:
                 permessage-deflate with every parameter), its fuzzing server against nettest
                 --autobahn; every case's verdict from its reports (build/autobahn/)

The agreement: nettest prints what netio agreed on ("agreed window=W nct=0|1 peer_window=P
peer_nct=0|1"), the peers what the server answered in Sec-WebSocket-Extensions; the two must say
the same, and stay within what each side asked for.
"""
import base64
import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NODE_PATH = "/usr/share/nodejs"
# the Autobahn|Testsuite's image (crossbario/autobahn-testsuite, AutobahnTestSuite 25.10.1 of
# 2025-10-07), pinned by its digest
AUTOBAHN = "crossbario/autobahn-testsuite@sha256:519915fb568b04c9383f70a1c405ae3ff44ab9e35835b085239c258b6fac3074"
# the ids of its cases (517: 1.1.1 to 13.7.18), as the image's own case set names them; every
# report must hold exactly these
AUTOBAHN_IDS = """
import autobahntestsuite.case as c
from autobahntestsuite.caseset import CaseSet
s = CaseSet(c.CaseSetname, c.CaseBasename, c.Cases, c.CaseCategories, c.CaseSubCategories)
print(' '.join(s.caseClasstoId(k) for k in c.Cases))
"""
# the verdicts that fail a case (behavior or behaviorClose, as autobahntestsuite's case.py has
# them); NON-STRICT, WRONG CODE, INFORMATIONAL and UNIMPLEMENTED do not, but UNIMPLEMENTED in
# 12 and 13 (permessage-deflate, on in these runs) does
AUTOBAHN_BAD = ("FAILED", "UNCLEAN", "FAILED BY CLIENT")


class Tally:
    def __init__(self):
        self.ok, self.bad, self.skipped = 0, [], []

    def check(self, label, cond, detail=""):
        if cond:
            self.ok += 1
            print(f"  ok   {label}")
        else:
            self.bad.append(label)
            print(f"  FAIL {label}" + (f": {detail}" if detail else ""))

    def skip(self, label, why):
        self.skipped.append(label)
        print(f"  --   {label}: {why}")


# ---------------------------------------------------------------- the agreement

def parse_answer(value):
    """a server's Sec-WebSocket-Extensions answer -> {param: value or True} of its
    permessage-deflate (None: no extension)"""
    if not value or not value.strip():
        return None
    parts = [p.strip() for p in value.split(";")]
    if parts[0].lower() != "permessage-deflate":
        return {"?": value}
    out = {}
    for p in parts[1:]:
        k, _, v = p.partition("=")
        out[k.strip().lower()] = v.strip().strip('"') if v else True
    return out


def agreed(lines):
    """nettest's "agreed ..." line -> None or (window, nct, peer_window, peer_nct)"""
    for ln in lines:
        if ln.startswith("agreed "):
            if ln.strip() == "agreed none":
                return None
            f = dict(kv.split("=") for kv in ln.split()[1:])
            return (int(f["window"]), f["nct"] == "1", int(f["peer_window"]), f["peer_nct"] == "1")
    return "no line"


def expect(answer, netio_is_server, spec):
    """what netio must have agreed given the server's answer (and netio's own settings when it is
    the client: a window it offered with a value stays without an answer)"""
    a = parse_answer(answer)
    if a is None:
        return None
    s_win = int(a.get("server_max_window_bits", 15))
    c_win = int(a["client_max_window_bits"]) if "client_max_window_bits" in a else None
    snct, cnct = "server_no_context_takeover" in a, "client_no_context_takeover" in a
    if netio_is_server:
        return (s_win, snct, c_win or 15, cnct)
    own = spec_dict(spec)
    return (c_win or own.get("window", 15), cnct or "nct" in own, s_win, snct)


def spec_dict(spec):
    out = {}
    for p in (spec or "").split(","):
        k, _, v = p.partition("=")
        if k:
            out[k] = int(v) if v else True
    return out


def within(got, spec, netio_is_server):
    """netio's agreement keeps to its own settings: its window at most what it allows itself, the
    peer's at most what it asked for, its no_context_takeover when it set it"""
    if got is None or not isinstance(got, tuple):
        return True
    own = spec_dict(spec)
    win, nct, pwin, pnct = got
    ok = win <= own.get("window", 15) and (not own.get("nct") or nct)
    if not netio_is_server:  # (a server answers client_max_window_bits only to an offer with it)
        ok = ok and pwin <= own.get("peer_window", 15) and (not own.get("peer_nct") or pnct)
    return ok


# ---------------------------------------------------------------- the messages

def shapes():
    """(name, binary, bytes, fragment size or 0) as nettest --ws-peer sends them, roughly"""
    rng = random.Random(7)
    noise = rng.randbytes(3000)
    far = noise + b"\x2a" * 20000 + noise
    v = [("Hello", False, b"Hello", 0), ("empty text", False, b"", 0), ("empty binary", True, b"", 0),
         ("text with umlauts", False, ("Grüße aus dem Würfelspiel – ✓ " * 300).encode(), 0),
         ("noise 1000", True, rng.randbytes(1000), 0),
         ("noise 300 KB", True, rng.randbytes(300_000), 0),
         ("a match 23 KB back", True, far, 0),
         ("a match 23 KB back in frames of 1000", True, far, 1000),
         ("zeros 1 MiB", True, bytes(1 << 20), 0),
         ("text in frames of 7", False, ("Würfel ✓ " * 200).encode(), 7)]
    # noise again in the next message, 3000, 600 and 200 bytes back (zlib keeps only the agreed
    # window across messages: a reference farther back fails the peer)
    for n in (3000, 600, 200):
        b = rng.randbytes(n)
        v += [("noise", True, b, 0), ("the same noise in the next message", True, b, 0)]
    for i in range(50):
        v.append(("a stream of similar messages", False, json.dumps({"zug": i, "spieler": "Anna", "würfel": [i % 6 + 1, i * 5 % 6 + 1]}).encode(), 0))
    v.append(("Hello again", False, b"Hello", 0))
    return v


def utf8_pieces(b, n):
    """b (UTF-8) in pieces of about n bytes, cut between characters"""
    s, out, cur = b.decode(), [], ""
    for ch in s:
        if len((cur + ch).encode()) > n and cur:
            out.append(cur)
            cur = ""
        cur += ch
    return out + ([cur] if cur else [])


# ---------------------------------------------------------------- nettest

class Echo:
    """nettest --ws-echo PORT --deflate SPEC: its port and its "agreed" lines"""

    def __init__(self, exe, spec):
        args = [str(exe), "--ws-echo", "0"] + (["--deflate", spec] if spec else [])
        self.p = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        first = self.p.stdout.readline().split()
        self.port = int(first[2]) if len(first) == 3 and first[1] == "ws-echo" else None
        self.lines = []
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for ln in self.p.stdout:
            self.lines.append(ln.strip())

    def next_agreed(self, before, timeout=5.0):
        end = time.time() + timeout
        while time.time() < end:
            new = [ln for ln in self.lines[before:] if ln.startswith("agreed ")]
            if new:
                return agreed(new[:1])
            time.sleep(0.02)
        return "no line"

    def stop(self):
        self.p.kill()
        self.p.wait()


def peer(exe, url, spec):
    """nettest --ws-peer URL --deflate SPEC -> (exit status, lines)"""
    args = [str(exe), "--ws-peer", url] + (["--deflate", spec] if spec else [])
    r = subprocess.run(args, capture_output=True, text=True, timeout=120)
    return r.returncode, (r.stdout + r.stderr).strip().splitlines()


# ---------------------------------------------------------------- Python's websockets

def py_factory(server, **kw):
    from websockets.extensions.permessage_deflate import ClientPerMessageDeflateFactory, ServerPerMessageDeflateFactory
    return (ServerPerMessageDeflateFactory if server else ClientPerMessageDeflateFactory)(**kw)


class PyServer:
    """websockets' echo server with one deflate factory (None: no extension); the answers it sent"""

    def __init__(self, factory):
        from websockets.sync.server import serve
        self.answers = []

        def handler(ws):
            self.answers.append(ws.response.headers.get("Sec-WebSocket-Extensions"))
            try:
                for m in ws:
                    ws.send(m)
            except Exception:
                pass

        exts = [factory] if factory else None
        self.srv = serve(handler, "127.0.0.1", 0, extensions=exts, compression=None, max_size=None, ping_interval=None)
        self.port = self.srv.socket.getsockname()[1]
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def stop(self):
        self.srv.shutdown()


def py_client(port, factory):
    """websockets' client against netio's echo server -> (answer, failure or None)"""
    from websockets.sync.client import connect
    exts = [factory] if factory else None
    try:
        with connect(f"ws://127.0.0.1:{port}/", extensions=exts, compression=None, max_size=None, ping_interval=None, open_timeout=10) as ws:
            answer = ws.response.headers.get("Sec-WebSocket-Extensions")
            for name, binary, b, frag in shapes():
                m = b if binary else b.decode()
                if frag:
                    ws.send([b[i:i + frag] for i in range(0, len(b), frag)] if binary else utf8_pieces(b, frag))
                else:
                    ws.send(m)
                back = ws.recv(timeout=10)
                if back != m:
                    return answer, f"{name}: came back different ({len(back)} bytes)"
            return answer, None
    except Exception as e:
        return None, f"{type(e).__name__}: {e}"


# ---------------------------------------------------------------- Node's ws

NODE_SERVER = r"""
const { WebSocketServer } = require(process.env.WS_MODULE);
const opts = JSON.parse(process.argv[2]);
const wss = new WebSocketServer({ host: '127.0.0.1', port: 0, perMessageDeflate: opts, maxPayload: 1 << 30 });
wss.on('listening', () => console.log('port ' + wss.address().port));
// the answer as it goes out (its header lines)
wss.on('headers', (headers) => {
  const h = headers.find((l) => l.toLowerCase().startsWith('sec-websocket-extensions:'));
  console.log('answer ' + JSON.stringify(h ? h.slice(25).trim() : ''));
});
wss.on('connection', (ws) => {
  ws.on('message', (data, isBinary) => ws.send(data, { binary: isBinary }));
  ws.on('error', (e) => console.log('error ' + e.message));
});
"""

NODE_CLIENT = r"""
const WebSocket = require(process.env.WS_MODULE);
const fs = require('fs');
const [url, optsJson, file] = process.argv.slice(2);
const opts = JSON.parse(optsJson);
const msgs = JSON.parse(fs.readFileSync(file, 'utf8'));
const ws = new WebSocket(url, { perMessageDeflate: opts === false ? false : opts, maxPayload: 1 << 30 });
let i = 0;
function next() {
  if (i === msgs.length) { console.log('ok ' + i); ws.close(1000); return; }
  const m = msgs[i];
  const b = Buffer.from(m.d, 'base64');
  const data = m.b ? b : b.toString('utf8');
  if (m.f > 0) {
    for (let k = 0; k < b.length; k += m.f) {
      const piece = b.subarray(k, k + m.f);
      ws.send(piece, { binary: m.b, fin: k + m.f >= b.length });
    }
  } else {
    ws.send(data, { binary: m.b });
  }
}
// the server's answer as it came
ws.on('upgrade', (res) => console.log('answer ' + JSON.stringify(res.headers['sec-websocket-extensions'] || '')));
ws.on('open', () => next());
ws.on('message', (data, isBinary) => {
  const m = msgs[i];
  const want = Buffer.from(m.d, 'base64');
  if (isBinary !== m.b || !Buffer.from(data).equals(want)) {
    console.log('FAIL message ' + i + ' (' + m.n + '): ' + data.length + ' bytes came back different');
    process.exit(1);
  }
  i++;
  next();
});
ws.on('close', (code) => {
  if (i < msgs.length) { console.log('FAIL closed ' + code + ' at message ' + i); process.exit(1); }
  process.exit(0);
});
ws.on('error', (e) => { console.log('FAIL ' + e.message); process.exit(1); });
setTimeout(() => { console.log('FAIL timeout at message ' + i); process.exit(1); }, 60000).unref();
"""


class NodeServer:
    def __init__(self, script, opts, ws_module):
        env = dict(os.environ, NODE_PATH=NODE_PATH, WS_MODULE=ws_module)
        self.p = subprocess.Popen(["node", str(script), json.dumps(opts)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=env)
        first = self.p.stdout.readline().split()
        self.port = int(first[1]) if len(first) == 2 and first[0] == "port" else None
        self.lines = []
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for ln in self.p.stdout:
            self.lines.append(ln.strip())

    def answer(self, before, timeout=5.0):
        end = time.time() + timeout
        while time.time() < end:
            new = [ln for ln in self.lines[before:] if ln.startswith("answer ")]
            if new:
                return json.loads(new[0][7:])
            time.sleep(0.02)
        return "no answer"

    def stop(self):
        self.p.kill()
        self.p.wait()


def node_client(script, msgfile, port, opts, ws_module):
    env = dict(os.environ, NODE_PATH=NODE_PATH, WS_MODULE=ws_module)
    r = subprocess.run(["node", str(script), f"ws://127.0.0.1:{port}/", json.dumps(opts), str(msgfile)], capture_output=True, text=True, timeout=120, env=env)
    lines = (r.stdout + r.stderr).strip().splitlines()
    answer = next((json.loads(ln[7:]) for ln in lines if ln.startswith("answer ")), None)
    fail = None if r.returncode == 0 and any(ln.startswith("ok ") for ln in lines) else " | ".join(lines[-3:])
    return answer, fail


# ---------------------------------------------------------------- the runs

# netio's client against a peer's server: (the peer's settings, netio's settings)
PY_SERVER_CASES = [
    ("defaults (websockets: windows of 12, memLevel 5)", dict(server_max_window_bits=12, client_max_window_bits=12, compress_settings={"memLevel": 5}), "on"),
    ("both no_context_takeover", dict(server_no_context_takeover=True, client_no_context_takeover=True), "on"),
    ("the server asks the client for a window of 9", dict(server_max_window_bits=10, client_max_window_bits=9), "on"),
    ("netio offers a window of 8", dict(), "on,window=8"),
    ("netio asks for a window of 10 and no context", dict(), "on,peer_window=10,peer_nct,nct,level=9"),
    ("netio asks for a window of 9", dict(), "on,peer_window=9"),
    ("stored blocks", dict(), "on,level=0"),
    ("threshold 100", dict(), "on,threshold=100,level=1"),
    ("websockets without deflate", None, "on"),
    ("netio without deflate", dict(), ""),
]
# a peer's client against netio's server: (the peer's settings, netio's settings)
PY_CLIENT_CASES = [
    ("defaults", dict(), "on"),
    ("websockets asks for windows of 10 and 12", dict(server_max_window_bits=10, client_max_window_bits=12), "on"),
    ("websockets asks for no context both ways", dict(server_no_context_takeover=True, client_no_context_takeover=True), "on"),
    ("websockets asks for a server window of 8", dict(server_max_window_bits=8), "on"),
    ("netio: windows of 9 and 11, no context, level 1", dict(), "on,window=9,peer_window=11,nct,peer_nct,level=1"),
    ("netio: level 9, threshold 50", dict(), "on,level=9,threshold=50"),
    ("websockets without deflate", None, "on"),
    ("netio without deflate", dict(), ""),
]
NODE_SERVER_CASES = [
    ("defaults", {}, "on"),
    ("both no_context_takeover", {"serverNoContextTakeover": True, "clientNoContextTakeover": True}, "on"),
    ("ws asks the client for a window of 9, its own 10", {"serverMaxWindowBits": 10, "clientMaxWindowBits": 9}, "on"),
    ("netio offers a window of 8", {}, "on,window=8"),
    ("netio asks for a window of 10 and no context", {}, "on,peer_window=10,peer_nct,nct,level=9"),
    ("netio asks for a window of 9", {}, "on,peer_window=9"),
    ("stored blocks, threshold 100", {}, "on,level=0,threshold=100"),
    ("ws without deflate", False, "on"),
    ("netio without deflate", {}, ""),
]
NODE_CLIENT_CASES = [
    ("defaults", {"threshold": 0}, "on"),
    ("ws asks for windows of 10 and 12", {"threshold": 0, "serverMaxWindowBits": 10, "clientMaxWindowBits": 12}, "on"),
    ("ws asks for no context both ways", {"threshold": 0, "serverNoContextTakeover": True, "clientNoContextTakeover": True}, "on"),
    ("ws asks for a server window of 8", {"threshold": 0, "serverMaxWindowBits": 8}, "on"),
    ("netio: windows of 9 and 11, no context, level 1", {"threshold": 0}, "on,window=9,peer_window=11,nct,peer_nct,level=1"),
    ("ws without deflate", False, "on"),
    ("netio without deflate", {"threshold": 0}, ""),
]


def check_case(t, label, got, answer, spec, netio_is_server, fail, peer_on):
    """one pair: the messages back, the same agreement on both ends, within what each asked
    for, and the extension agreed exactly when both sides have it on"""
    t.check(f"{label}: every message back", fail is None, fail or "")
    want = expect(answer, netio_is_server, spec)
    both = peer_on and bool(spec)
    agreed_one = isinstance(got, tuple) and isinstance(want, tuple)
    t.check(f"{label}: the same agreement ({answer!r})", got == want and within(got, spec, netio_is_server) and agreed_one == both,
            f"netio {got}, the answer means {want}, " + ("both sides have it on" if both else "one side has it off"))


def run_python(t, exe):
    try:
        import websockets  # noqa: F401
    except ImportError:
        t.skip("python", "websockets is missing (sudo apt install python3-websockets)")
        return
    print("python-server: websockets' server, netio's client")
    for label, kw, spec in PY_SERVER_CASES:
        s = PyServer(py_factory(True, **kw) if kw is not None else None)
        try:
            code, lines = peer(exe, f"ws://127.0.0.1:{s.port}/", spec)
            time.sleep(0.05)
            fail = None if code == 0 and any(ln.startswith("ok ") for ln in lines) else " | ".join(lines[-3:])
            check_case(t, label, agreed(lines), s.answers[0] if s.answers else None, spec, False, fail, kw is not None)
        finally:
            s.stop()
    print("python-client: netio's server, websockets' client")
    for label, kw, spec in PY_CLIENT_CASES:
        e = Echo(exe, spec)
        try:
            before = len(e.lines)
            answer, fail = py_client(e.port, py_factory(False, **kw) if kw is not None else None)
            check_case(t, label, e.next_agreed(before), answer, spec, True, fail, kw is not None)
        finally:
            e.stop()


def run_node(t, exe, tmp):
    # the ws module the scripts load: resolved once, here, and handed to them by its path (they
    # run from a temporary folder, where a module beside the repository would not be found)
    env = dict(os.environ, NODE_PATH=NODE_PATH)
    r = subprocess.run(["node", "-e", "console.log(require.resolve('ws')); console.log(require(require.resolve('ws/package.json')).version)"],
                       env=env, capture_output=True, text=True) if shutil.which("node") else None
    if r is None or r.returncode != 0:
        t.skip("node", "node or its ws module is missing (sudo apt install nodejs node-ws)")
        return
    ws_module, ver = r.stdout.split()[:2]
    srv, cli, msgs = tmp / "server.js", tmp / "client.js", tmp / "msgs.json"
    srv.write_text(NODE_SERVER)
    cli.write_text(NODE_CLIENT)
    msgs.write_text(json.dumps([{"n": n, "b": b, "d": base64.b64encode(d).decode(), "f": f} for n, b, d, f in shapes()]))
    print(f"node-server: ws {ver}'s server, netio's client")
    for label, opts, spec in NODE_SERVER_CASES:
        o = dict(opts, threshold=0) if opts is not False else False
        s = NodeServer(srv, o, ws_module)
        try:
            code, lines = peer(exe, f"ws://127.0.0.1:{s.port}/", spec)
            fail = None if code == 0 and any(ln.startswith("ok ") for ln in lines) else " | ".join(lines[-3:])
            answer = s.answer(0)
            check_case(t, label, agreed(lines), answer if isinstance(answer, str) else None, spec, False, fail, opts is not False)
        finally:
            s.stop()
    print(f"node-client: netio's server, ws {ver}'s client")
    for label, opts, spec in NODE_CLIENT_CASES:
        e = Echo(exe, spec)
        try:
            before = len(e.lines)
            answer, fail = node_client(cli, msgs, e.port, opts, ws_module)
            check_case(t, label, e.next_agreed(before), answer, spec, True, fail, opts is not False)
        finally:
            e.stop()


# ---------------------------------------------------------------- Autobahn|Testsuite

def docker_ok():
    if not shutil.which("docker"):
        return "docker is missing (sudo apt install docker.io; sudo usermod -aG docker $USER)"
    r = subprocess.run(["docker", "info"], capture_output=True, text=True)
    if r.returncode != 0:
        return "docker does not answer (the docker group, or the daemon): " + (r.stderr.strip().splitlines() or [""])[-1]
    return None


def autobahn_ids():
    """the ids of the pinned suite's cases, from its image -> a set, or None when it does not say"""
    r = subprocess.run(["docker", "run", "--rm", AUTOBAHN, "pypy", "-c", AUTOBAHN_IDS], capture_output=True, text=True, timeout=600)
    ids = r.stdout.split()
    return set(ids) if r.returncode == 0 and ids and len(ids) == len(set(ids)) else None


def tally_reports(t, index, agent, label, expected):
    """the verdicts of an Autobahn report index; every failed case checked, and the report must
    hold exactly the expected case ids (the index lists only the cases that were recorded)"""
    data = json.loads(index.read_text()) if index.exists() else {}
    cases = data.get(agent, {})
    counts, bad = {}, []
    for case, r in sorted(cases.items(), key=lambda kv: [int(x) for x in kv[0].split(".")]):
        b = (r.get("behavior"), r.get("behaviorClose"))
        counts[b[0]] = counts.get(b[0], 0) + 1
        # (12 and 13 are permessage-deflate's, which these runs turn on: UNIMPLEMENTED there means
        # it was not agreed and the case did not run)
        deflate_case = case.split(".")[0] in ("12", "13")
        if b[0] in AUTOBAHN_BAD or b[1] in AUTOBAHN_BAD or (deflate_case and "UNIMPLEMENTED" in b):
            bad.append(case)
            t.check(f"{label} case {case}", False, f"behavior {b[0]}, close {b[1]}, remote close {r.get('remoteCloseCode')}")
    print(f"  {label}: {len(cases)} cases: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    ids = set(cases)
    t.check(f"{label}: the suite's {len(expected)} cases in the report, no other", ids == expected,
            f"missing {sorted(expected - ids)[:10]}, not in the suite {sorted(ids - expected)[:10]}")
    t.check(f"{label}: no case failed ({len(cases)} cases)", len(cases) > 0 and not bad, ", ".join(bad))


def run_autobahn(t, exe):
    why = docker_ok()
    if why:
        t.skip("autobahn", why)
        return
    out = ROOT / "build" / "autobahn"
    cfg = out / "config"
    shutil.rmtree(out / "servers", ignore_errors=True)
    shutil.rmtree(out / "clients", ignore_errors=True)
    cfg.mkdir(parents=True, exist_ok=True)
    (out / "servers").mkdir(parents=True, exist_ok=True)
    (out / "clients").mkdir(parents=True, exist_ok=True)
    user = f"{os.getuid()}:{os.getgid()}"
    base = ["docker", "run", "--rm", "--network", "host", "-u", user, "-v", f"{cfg}:/config", "-v", f"{out}:/reports"]
    expected = autobahn_ids()
    if not expected:
        t.check("the suite's case ids from its image", False, "docker run ... pypy -c AUTOBAHN_IDS gave none")
        return

    print("autobahn: the fuzzing client against netio's server (nettest --ws-echo --deflate on)")
    e = Echo(exe, "on")
    try:
        (cfg / "fuzzingclient.json").write_text(json.dumps({
            "outdir": "/reports/servers",
            "servers": [{"agent": "netio", "url": f"ws://127.0.0.1:{e.port}"}],
            "cases": ["*"], "exclude-cases": [], "exclude-agent-cases": {}}))
        t0 = time.time()
        r = subprocess.run(base + [AUTOBAHN, "wstest", "-m", "fuzzingclient", "-s", "/config/fuzzingclient.json"],
                           capture_output=True, text=True, timeout=7200)
        print(f"  ({time.time() - t0:.0f} s)")
        if r.returncode != 0:
            t.check("autobahn fuzzingclient ran", False, (r.stdout + r.stderr).strip()[-500:])
        else:
            tally_reports(t, out / "servers" / "index.json", "netio", "netio's server", expected)
    finally:
        e.stop()

    print("autobahn: the fuzzing server against netio's client (nettest --autobahn --deflate on)")
    (cfg / "fuzzingserver.json").write_text(json.dumps({
        "url": "ws://127.0.0.1:9001", "outdir": "/reports/clients",
        "cases": ["*"], "exclude-cases": [], "exclude-agent-cases": {}}))
    name = f"jf-autobahn-{os.getpid()}"
    # (its output, a line or more per case, into a file: a pipe nobody reads would fill and stop it)
    log = open(out / "fuzzingserver.log", "w")
    srv = subprocess.Popen(base[:3] + ["--name", name] + base[3:] + [AUTOBAHN, "wstest", "-m", "fuzzingserver", "-s", "/config/fuzzingserver.json"],
                           stdout=log, stderr=subprocess.STDOUT)
    try:
        import socket
        end = time.time() + 60
        while time.time() < end:
            try:
                socket.create_connection(("127.0.0.1", 9001), timeout=1).close()
                break
            except OSError:
                time.sleep(0.5)
        t0 = time.time()
        r = subprocess.run([str(exe), "--autobahn", "ws://127.0.0.1:9001", "--agent", "netio", "--deflate", "on"],
                           capture_output=True, text=True, timeout=7200)
        print(f"  ({time.time() - t0:.0f} s)")
        t.check("nettest --autobahn ran all cases", r.returncode == 0, (r.stdout + r.stderr).strip()[-500:])
        if r.returncode == 0:
            tally_reports(t, out / "clients" / "index.json", "netio", "netio's client", expected)
    finally:
        subprocess.run(["docker", "stop", name], capture_output=True)
        srv.kill()
        srv.wait()
        log.close()
    print(f"  the reports: {out / 'servers' / 'index.html'}, {out / 'clients' / 'index.html'}")


def main():
    target = sys.argv[sys.argv.index("--target") + 1] if "--target" in sys.argv else "linux"
    only = sys.argv[sys.argv.index("--only") + 1] if "--only" in sys.argv[:-1] else None
    if ("--only" in sys.argv and only is None) or only not in (None, "python", "node", "autobahn"):
        print("--only python|node|autobahn")
        return 2
    exe = ROOT / "build" / target / ("nettest.exe" if target == "win" else "nettest")
    if not exe.exists():
        print(f"{exe} is missing: python build_rs.py app nettest --target {target}")
        return 2
    t = Tally()
    with tempfile.TemporaryDirectory() as d:
        if only in (None, "python"):
            run_python(t, exe)
        if only in (None, "node"):
            run_node(t, exe, Path(d))
        if only == "autobahn" or (only is None and "--autobahn" in sys.argv):
            run_autobahn(t, exe)
    print(f"\nws_check: {t.ok} ok, {len(t.bad)} failed, {len(t.skipped)} skipped")
    for b in t.bad:
        print(f"  FAIL {b}")
    return 1 if t.bad else 0


if __name__ == "__main__":
    sys.exit(main())
