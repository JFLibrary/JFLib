"""h2_check.py -- netio's HTTP/2 (netpkt::h2, netpkt::hpack) against other implementations (Linux).

    python tools/h2_check.py [--no-docker] [--no-python]

Needs build/linux/coretest (python build_rs.py app coretest --target linux), curl with HTTP/2
(nghttp2) and Node (its http2 module).  h2spec runs in Docker (summerwind/h2spec, pulled on the
first run; through `sg docker` while the user's docker group is not active in this session yet);
Python's hpack comes from PyPI into build/py-h2-... (pip install --target, on the first run; the name
goes on with the platform and the Python).  Nothing else is installed, no setting changes: the servers
run as this user on free ports of 127.0.0.1.

  curl     curl's HTTP/2 against netio's server (coretest --h2-serve): h2c with prior knowledge
           and TLS with ALPN h2 (2 MB down, 1.5 MB up and back, a streamed answer, HEAD), and
           HTTP/1.1 on the same ports
  node     Node's http2 client against netio's server, h2c and TLS (bodies both ways, 50 streamed
           answers at once, 204), and Node's http2 server against netio's client (coretest
           --h2-client: 3 MB down, 1 MB up and back), h2c and TLS
  hpack    300 random header lists (values of printable ASCII and bytes 0x80-0xff, long ones that evict, repeats the dynamic
           table takes): Python's hpack encodes them and netio decodes (coretest --hpack-tool),
           netio encodes them and Python's hpack decodes, each through one table
  h2spec   the conformance suite against netio's server: over TLS (with -P /big, so 6.9.2's
           negative window runs) every case must pass; h2c on the plain port too, but for 3.5's
           invalid preface (the plain port speaks HTTP/1.1 as well, to which it is an unfinished
           request: no GOAWAY before read_ms)

A process still running after its time is a failed check of its suite; the other suites still
run, and the run's status is 1.
"""
import argparse
import hashlib
import json
import os
import random
import shutil
import socket
import re
import subprocess
import threading
import sys
import tempfile
import time
from pathlib import Path

import pypi_dir

ROOT = Path(__file__).resolve().parent.parent
CORETEST = ROOT / "build" / "linux" / "coretest"
PY = ROOT / "build" / "py-h2"
# h2spec 2.6.0, pinned by digest (its 146 cases are what the checks expect)
H2SPEC = "summerwind/h2spec@sha256:5f4a65c30cae8569558ced048b4bfe0dcf01a221e36767ae504ccd8348a7aeb0"
H2SPEC_CASES = 146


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


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def ready(p, timeout=20):
    """the process's first line is "ready" within `timeout` seconds; otherwise (silent, ended, another
    line) it is killed and reaped -> whether it is ready"""
    box = []
    th = threading.Thread(target=lambda: box.append(p.stdout.readline()), daemon=True)
    try:
        th.start()
        th.join(timeout)
    except RuntimeError as e:
        # no thread to be had: the process is not to stay
        print(f"  (no thread to read the server's first line: {e})")
    if box and box[0].strip() == "ready":
        return True
    p.kill()
    p.wait()
    return False


def server(args):
    """coretest in a server mode on a free port; another port when that one was taken meanwhile
    (it says "ready" once it listens) -> (process, port) or (None, None)"""
    for _ in range(3):
        port = free_port()
        p = subprocess.Popen([str(CORETEST)] + [str(port) if a == "PORT" else a for a in args], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        if ready(p):
            return p, port
    return None, None


def run(args, data=None, timeout=60, text=False):
    """the process's result; one still running after `timeout` seconds is killed and comes back
    with status None and the timeout in its stderr: a failed check, and the other checks go on"""
    try:
        # (text as UTF-8 whatever the locale: h2spec marks its failures with a sign of its own; bytes that
        # are none stand as such in what is said)
        how = {"encoding": "utf-8", "errors": "replace"} if text else {}
        return subprocess.run(args, input=data, capture_output=True, timeout=timeout, **how)
    except subprocess.TimeoutExpired as e:
        # what it wrote before (bytes, text=True or not)
        raw = lambda x: x if isinstance(x, bytes) else (x or "").encode()
        out, err = raw(e.stdout), raw(e.stderr) + f" (killed after {timeout} s)".encode()
        if text:
            out, err = out.decode(errors="replace"), err.decode(errors="replace")
        return subprocess.CompletedProcess(args, None, out, err)


def pattern(n):
    return bytes(i % 251 for i in range(n))


# the bodies of coretest's /big (2 MB of 'x') and /stream (64 pieces of 16 KiB, piece n all n)
BIG = b"x" * 2_000_000
STREAM = b"".join(bytes([n]) * 16384 for n in range(64))


def sha(b):
    return hashlib.sha256(b).hexdigest()


def curl_side(t, plain, tls, ca):
    print("curl: curl's HTTP/2 against netio's server")
    # -q first: no .curlrc of the user; no proxy of the environment for the loopback transfers
    base = ["curl", "-q", "-s", "--noproxy", "*", "--max-time", "30"]
    for name, url, flags in (("h2c", f"http://127.0.0.1:{plain}", ["--http2-prior-knowledge"]), ("TLS", f"https://localhost:{tls}", ["--http2", "--cacert", str(ca)])):
        # every transfer also ended cleanly (curl's status 0): bytes that all came without the
        # stream's end would end in curl's error
        r = run(base + flags + ["-o", "/dev/null", "-w", "%{http_version}", url + "/proto"])
        t.check(r.returncode == 0 and r.stdout == b"2", f"curl {name}: HTTP/2", r.stdout[:80] + r.stderr[-200:])
        def fetch(extra, path):
            """status and version as curl saw them, and the body"""
            with tempfile.NamedTemporaryFile() as body:
                r = run(base + extra + ["-o", body.name, "-w", "%{http_code} %{http_version}", url + path])
                return r, Path(body.name).read_bytes()

        # the bodies themselves, not their lengths alone: wrong bytes of the right length fail
        r, got = fetch(flags, "/big")
        t.check(r.returncode == 0 and r.stdout == b"200 2" and got == BIG, f"curl {name}: 2 MB down", f"{len(got)} bytes, sha256 {sha(got)[:16]}, {r.stdout[:40]!r}, status {r.returncode} " + r.stderr[-200:].decode(errors="replace"))
        up = pattern(1_500_000)
        # the body back, with status 200 over HTTP/2 for this very transfer
        with tempfile.NamedTemporaryFile() as body:
            r = run(base + flags + ["--data-binary", "@-", "-H", "Content-Type: application/octet-stream", "-o", body.name, "-w", "%{http_code} %{http_version}", url + "/echo"], data=up)
            back = Path(body.name).read_bytes()
        t.check(r.returncode == 0 and r.stdout == b"200 2" and back == up, f"curl {name}: 1.5 MB up and back", f"{len(back)} bytes, {r.stdout[:40]!r}, status {r.returncode} " + r.stderr[-200:].decode(errors="replace"))
        r, got = fetch(flags, "/stream")
        t.check(r.returncode == 0 and r.stdout == b"200 2" and got == STREAM, f"curl {name}: a streamed answer", f"{len(got)} bytes, sha256 {sha(got)[:16]}, {r.stdout[:40]!r}, status {r.returncode} " + r.stderr[-200:].decode(errors="replace"))
        r = run(base + flags + ["-I", url + "/big"])
        t.check(r.returncode == 0 and b"HTTP/2 200" in r.stdout and re.findall(rb"(?mi)^content-length:[ \t]*([^\r\n]*?)[ \t]*\r?$", r.stdout) == [b"2000000"], f"curl {name}: HEAD", r.stdout[:200] + r.stderr[-200:])
        old = ["--http1.1"] + [f for f in flags if f not in ("--http2", "--http2-prior-knowledge")]
        r, got = fetch(old, "/big")
        t.check(r.returncode == 0 and r.stdout == b"200 1.1" and got == BIG, f"curl {name}: HTTP/1.1 on the same port", f"{len(got)} bytes, {r.stdout[:40]!r}, status {r.returncode} " + r.stderr[-200:].decode(errors="replace"))


NODE_CLIENT = r"""
const http2 = require('http2'); const fs = require('fs'); const crypto = require('crypto');
const [url, ca] = process.argv.slice(2);
const sha = b => crypto.createHash('sha256').update(b).digest('hex');
// coretest's /stream: 64 pieces of 16 KiB, piece n all n
const stream = Buffer.concat(Array.from({ length: 64 }, (_, n) => Buffer.alloc(16384, n)));
const s = http2.connect(url, ca ? { ca: fs.readFileSync(ca) } : {});
function req(path, method, body) {
  return new Promise((res, rej) => {
    const r = s.request({ ':path': path, ':method': method || 'GET' });
    const chunks = []; let status = 0;
    r.on('response', h => { status = h[':status']; });
    r.on('data', c => chunks.push(c));
    r.on('end', () => res({ status, body: Buffer.concat(chunks) }));
    r.on('error', rej);
    r.end(body || undefined);
  });
}
(async () => {
  const out = {};
  out.proto = (await req('/proto')).body.toString();
  const big = await req('/big');
  out.big = `${big.status} ${sha(big.body)}`;
  const up = Buffer.alloc(700000); for (let i = 0; i < up.length; i++) up[i] = i % 251;
  const echoed = await req('/echo', 'POST', up);
  out.echo = echoed.status === 200 && Buffer.compare(echoed.body, up) === 0;
  const many = await Promise.all(Array.from({ length: 50 }, () => req('/stream')));
  out.many = many.every(r => r.status === 200 && Buffer.compare(r.body, stream) === 0);
  out.empty = (await req('/empty')).status;
  console.log(JSON.stringify(out)); s.close();
})().catch(e => { console.log(JSON.stringify({ error: String(e) })); process.exit(1); });
"""

NODE_SERVER = r"""
const http2 = require('http2'); const fs = require('fs');
const [port, dir] = process.argv.slice(2);
const handler = (req, res) => {
  if (req.url === '/big') return res.end(Buffer.alloc(3000000, 0x61));
  if (req.url === '/echo') { const c = []; req.on('data', d => c.push(d)); req.on('end', () => res.end(Buffer.concat(c))); return; }
  res.end('node');
};
const srv = dir ? http2.createSecureServer({ key: fs.readFileSync(dir + '/server.key'), cert: fs.readFileSync(dir + '/server.pem') }, handler) : http2.createServer(handler);
srv.listen(Number(port), '127.0.0.1', () => console.log('ready'));
"""


def node_side(t, tmp, plain, tls, ca, pki):
    print("node: Node's http2 against netio, both ways")
    (tmp / "client.js").write_text(NODE_CLIENT)
    (tmp / "server.js").write_text(NODE_SERVER)
    for name, args in (("h2c", [f"http://127.0.0.1:{plain}"]), ("TLS", [f"https://localhost:{tls}", str(ca)])):
        # a client that hangs is killed after 120 s: this variant's check fails, the others run
        r = run(["node", str(tmp / "client.js")] + args, timeout=120)
        try:
            got = json.loads(r.stdout.decode().strip().splitlines()[-1])
        except (ValueError, IndexError):
            got = {"error": r.stderr.decode()[-300:]}
        want = {"proto": "h2", "big": f"200 {sha(BIG)}", "echo": True, "many": True, "empty": 204}
        # the process ended well too (output first and a failure after is no success)
        t.check(r.returncode == 0 and got == want, f"node client -> netio server ({name}): bodies both ways, 50 streams at once, 204", f"status {r.returncode}: " + json.dumps(got))
    for name, extra, scheme, host in (("h2c", [], "http", "127.0.0.1"), ("TLS", [str(pki)], "https", "localhost")):
        port = free_port()
        srv = subprocess.Popen(["node", str(tmp / "server.js"), str(port)] + extra, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            if not t.check(ready(srv), f"node server ({name}) up"):
                continue
            flags = ["--h2c"] if name == "h2c" else ["--ca", str(pki / "ca.pem")]
            r = run([str(CORETEST), "--h2-client", f"{scheme}://{host}:{port}/big"] + flags)
            want = f"200 3000000 {hashlib.sha256(b'a' * 3000000).hexdigest()} {'h2c' if name == 'h2c' else 'h2'}"
            t.check(r.returncode == 0 and r.stdout.decode().strip() == want, f"netio client -> node server ({name}): 3 MB down", f"status {r.returncode}: " + r.stdout.decode().strip())
            r = run([str(CORETEST), "--h2-client", f"{scheme}://{host}:{port}/echo", "--post", "1000000"] + flags)
            want = f"200 1000000 {hashlib.sha256(pattern(1000000)).hexdigest()} {'h2c' if name == 'h2c' else 'h2'}"
            t.check(r.returncode == 0 and r.stdout.decode().strip() == want, f"netio client -> node server ({name}): 1 MB up and back", f"status {r.returncode}: " + r.stdout.decode().strip())
        finally:
            srv.kill()
            srv.wait()


HPACK_SIDE = r"""
import random, sys
sys.path.insert(0, sys.argv[1])
import hpack
mode, n = sys.argv[2], int(sys.argv[3])
rng = random.Random(1759)
names = [b":method", b":path", b":authority", b"content-type", b"accept", b"cookie", b"user-agent", b"x-trace", b"x-a", b"x-b"]
def value():
    k = rng.random()
    if k < 0.3:
        return rng.choice([b"GET", b"/", b"text/html", b"gzip, deflate", b"same"])
    size = rng.choice([1, 5, 30, 200, 1500, 5000])
    return bytes(rng.choice([rng.randrange(0x20, 0x7f), rng.randrange(0x80, 0x100)]) for _ in range(size))
lists = [[(rng.choice(names), value()) for _ in range(rng.randrange(1, 12))] for _ in range(n)]
h = lambda b: b.hex()
if mode == "lists":
    for l in lists:
        print("e " + ",".join(f"{h(a)}:{h(b)}" for a, b in l))
elif mode == "blocks":
    e = hpack.Encoder()
    for l in lists:
        print("d " + e.encode(l, huffman=True).hex())
elif mode == "decode":
    d = hpack.Decoder()
    d.max_header_list_size = 1 << 20
    bad = read = 0
    for i, line in enumerate(open(sys.argv[4])):
        got = [(bytes(a) if isinstance(a, (bytes, bytearray)) else a.encode(), bytes(b) if isinstance(b, (bytes, bytearray)) else b.encode()) for a, b in d.decode(bytes.fromhex(line.strip()), raw=True)]
        bad += got != lists[i]
        read += 1
    print(read, bad)
elif mode == "expect":
    for l in lists:
        print("ok " + ",".join(f"{h(a)}:{h(b)}" for a, b in l))
"""


def hpack_side(t, tmp):
    print("hpack: Python's hpack against netpkt::hpack, both ways")
    # within its own time: past it (or failed) hpack's check fails, h2spec still runs
    packages, why = pypi_dir.ensure(PY, ["hpack"], ["h2"], 300)
    if packages is None:
        t.check(False, "hpack: Python's hpack installed from PyPI (300 s)", why)
        return
    side = tmp / "hpack_side.py"
    side.write_text(HPACK_SIDE)
    py = lambda *a: run([sys.executable, "-I", str(side), str(packages)] + list(a), timeout=120, text=True)
    n = "300"
    # Python encodes, netio decodes
    blocks = tmp / "blocks.txt"
    made = py("blocks", n)
    blocks.write_text(made.stdout)
    ours = run([str(CORETEST), "--hpack-tool", str(blocks)])
    expect = py("expect", n)
    got, want = ours.stdout.decode().splitlines(), expect.stdout.splitlines()
    same = sum(a == b for a, b in zip(got, want))
    # every process through (the producer of the input too), exactly 300 results, all the same
    t.check(made.returncode == 0 and ours.returncode == 0 and expect.returncode == 0 and len(want) == 300 and got == want, "hpack: Python encodes 300 lists, netio decodes them", f"status {made.returncode}/{ours.returncode}: {same} of {len(want)} the same, {len(got)} lines")
    # netio encodes, Python decodes
    lists = tmp / "lists.txt"
    made = py("lists", n)
    lists.write_text(made.stdout)
    out = tmp / "ours.txt"
    enc = run([str(CORETEST), "--hpack-tool", str(lists)])
    out.write_text(enc.stdout.decode())
    r = py("decode", n, str(out))
    # all 300 blocks read (none missing, the decoder through without an error), none different
    t.check(made.returncode == 0 and enc.returncode == 0 and r.returncode == 0 and r.stdout.split() == [n, "0"], "hpack: netio encodes 300 lists, Python decodes them", f"status {enc.returncode}: " + (r.stdout + r.stderr)[-300:])


def docker(args):
    """docker, directly or through sg docker while the group is not active in this session; a
    daemon that does not answer `docker info` within 20 s is an error of the setup (status 125),
    not a wait without end, and so is a missing docker or, without access to it, a missing sg"""
    if not shutil.which("docker"):
        return subprocess.CompletedProcess(["docker"] + args, 125, "", "docker is not installed")
    try:
        direct = subprocess.run(["docker", "info"], capture_output=True, timeout=20).returncode == 0
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(["docker"] + args, 125, "", "docker info: no answer within 20 s")
    if direct:
        return run(["docker"] + args, timeout=600, text=True)
    if not shutil.which("sg"):
        return subprocess.CompletedProcess(["docker"] + args, 125, "", "no access to docker in this session, and no sg to get it with")
    return run(["sg", "docker", "-c", " ".join(["docker"] + args)], timeout=600, text=True)


def h2spec_side(t, plain, tls):
    print("h2spec: the conformance suite against netio's server")
    there = docker(["image", "inspect", H2SPEC])
    # ("No such image" is the only answer a pull is for: no answer in time, or none from the daemon, is a
    # failure of the setup)
    if there.returncode != 0 and "no such image" not in there.stderr.lower():
        t.check(False, f"h2spec: docker says whether {H2SPEC} is there", f"status {there.returncode}: " + there.stderr[-300:])
        return
    if there.returncode != 0:
        print(f"  (h2spec: pulling {H2SPEC})")
        pull = docker(["pull", "-q", H2SPEC])
        if pull.returncode != 0:
            t.check(False, f"h2spec: its image {H2SPEC} pulled", f"status {pull.returncode}: " + pull.stderr[-300:])
            return
    for name, args, known in (("TLS", ["-t", "-k", "-p", str(tls), "-P", "/big"], []), ("h2c", ["-p", str(plain), "-P", "/big"], ["Sends invalid connection preface"])):
        # a name of its own: a run past its time is removed (killing the docker client leaves the
        # container running in the daemon, still sending to the server the next run checks)
        cname = f"h2check-{os.getpid()}-{name.lower()}"
        r = docker(["run", "--rm", "--name", cname, "--network", "host", H2SPEC, "-h", "127.0.0.1", "-o", "5"] + args)
        if r.returncode is None:
            # gone already ("No such container") is as good; a container still running would send
            # to the server while the next variant runs: said by its name
            rm = docker(["rm", "-f", cname])
            if not t.check(rm.returncode == 0 or "No such container" in rm.stderr, f"h2spec {name}: its container {cname} removed after the timeout (the variants after it are not run)", f"status {rm.returncode}: " + rm.stderr[-300:]):
                t.check(False, f"h2spec {name}: ended in time")
                return
        summary = next((l for l in r.stdout.splitlines() if " tests, " in l), "no summary")
        failed = sorted({l.split("×", 1)[1].split(":", 1)[-1].strip() for l in r.stdout.splitlines() if "×" in l})
        print(f"  h2spec {name}: {summary}")
        unknown = [f for f in failed if f not in known]
        t.known += [f"h2spec {name}: {f}" for f in failed if f in known]
        # a whole run: every case ran (none skipped), the failures counted are the ones named;
        # without known failures the suite's own status is success too
        m = re.search(r"(\d+) tests, (\d+) passed, (\d+) skipped, (\d+) failed", summary)
        total, passed, skipped, nfailed = (int(x) for x in m.groups()) if m else (0, 0, 0, -1)
        whole = total == H2SPEC_CASES and skipped == 0 and passed + nfailed == total and nfailed == len(failed)
        # no failure: the suite's own status 0; the known one alone: its status for failed
        # cases, 1 (another status is another error, after the summary or not)
        status_ok = r.returncode == 0 if nfailed == 0 else (r.returncode == 1 and set(failed) <= set(known))
        ok = whole and not unknown and status_ok
        t.check(ok, f"h2spec {name}: every case ran, all but the known ones passed", "; ".join(unknown) or f"status {r.returncode}: {summary}")


def suite(t, name, fn, *args):
    """one suite: a process of it still running after its time (subprocess's TimeoutExpired that
    run() did not catch: a server's, the installer's) or one that does not start (OSError) is a
    failed check of this suite, and the other suites still run"""
    try:
        fn(t, *args)
    except subprocess.TimeoutExpired as e:
        cmd = " ".join(str(x) for x in e.cmd) if isinstance(e.cmd, (list, tuple)) else str(e.cmd)
        t.check(False, f"{name}: every process ended in time", f"{cmd[:200]} still running after {e.timeout} s")
    except OSError as e:
        t.check(False, f"{name}: every process started", str(e))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--no-docker", action="store_true")
    ap.add_argument("--no-python", action="store_true")
    a = ap.parse_args()
    if not CORETEST.exists():
        print(f"{CORETEST} is missing: python build_rs.py app coretest --target linux")
        return 2
    for tool in ("curl", "node"):
        if not shutil.which(tool):
            print(f"{tool} is missing")
            return 2
    # (run: a tool that hangs, or ends in an error, is said as itself)
    curl, node = run(["curl", "-V"], timeout=20, text=True), run(["node", "--version"], timeout=20, text=True)
    for name, r in (("curl -V", curl), ("node --version", node)):
        if r.returncode != 0 or not r.stdout.strip():
            print(f"{name} failed: status {r.returncode} {r.stderr[-200:]}")
            return 2
    if "HTTP2" not in curl.stdout:
        print("this curl has no HTTP/2 (nghttp2)")
        return 2
    print(curl.stdout.splitlines()[0])
    print("node " + node.stdout.strip())
    t = Tally()
    tmp = Path(tempfile.mkdtemp(prefix="h2-check-"))
    plain_srv = tls_srv = None
    try:
        (tmp / "tls").mkdir()
        (tmp / "pki").mkdir()
        if run([str(CORETEST), "--tls-pki", str(tmp / "pki")]).returncode != 0:
            print("coretest --tls-pki failed")
            return 2
        plain_srv, plain = server(["--h2-serve", "PORT"])
        tls_srv, tls = server(["--h2-serve", "PORT", "--tls", str(tmp / "tls")])
        if not t.check(plain_srv is not None and tls_srv is not None, "netio's servers up"):
            return 1
        ca = tmp / "tls" / "ca.pem"
        suite(t, "curl", curl_side, plain, tls, ca)
        suite(t, "node", node_side, tmp, plain, tls, ca, tmp / "pki")
        if not a.no_python:
            suite(t, "hpack", hpack_side, tmp)
        if not a.no_docker:
            suite(t, "h2spec", h2spec_side, plain, tls)
    finally:
        for p in (plain_srv, tls_srv):
            if p:
                p.kill()
                p.wait()
        shutil.rmtree(tmp, ignore_errors=True)
    total = t.ok + len(t.bad)
    print(f"h2_check: {t.ok} of {total} the same" + (f"; known: {', '.join(t.known)}" if t.known else "") + (f"; different: {', '.join(t.bad)}" if t.bad else ""))
    return 1 if t.bad else 0


if __name__ == "__main__":
    sys.exit(main())
