"""security_smoke.py -- security regressions of bc-server and bcctl with the real programs and
hand-made tapes (standard library only).

    python apps/BackupCraft/tests/security_smoke.py --bin <folder with bc-server and bcctl> [--keep]

Checked: tapes with a link followed by a file below it and unsafe set ids (bcctl extract, the
server's rescan, erase), bcctl's saved token only for its own server, a pairing code used once by
16 enrollments at once, the immutability asked for at create and attach reaching the
repository, a nested source whose folder on the way became a link, the admission limit of
long operations (the 33rd refused before it makes a session, a cancelled queued one ends its
session).  All servers listen on loopback, credentials and files are disposable.  Linux: run it
on a native file system (modes, links).
"""
import argparse
import concurrent.futures
import http.server
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import threading
import time

from agent_smoke import Api, free_port, wait_for

PW = "isolated security test password"
PUBLIC_KEY = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"

# ---- BLAKE3 of at most one chunk (1024 bytes): the check of a tape block (bc_tape: the first
# four bytes of BLAKE3(header bytes 0..12 + payload))
IV = [0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19]
PERM = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8]
M32 = 0xFFFFFFFF


def _g(v, a, b, c, d, x, y):
    def rot(w, n):
        return ((w >> n) | (w << (32 - n))) & M32
    v[a] = (v[a] + v[b] + x) & M32
    v[d] = rot(v[d] ^ v[a], 16)
    v[c] = (v[c] + v[d]) & M32
    v[b] = rot(v[b] ^ v[c], 12)
    v[a] = (v[a] + v[b] + y) & M32
    v[d] = rot(v[d] ^ v[a], 8)
    v[c] = (v[c] + v[d]) & M32
    v[b] = rot(v[b] ^ v[c], 7)


def _compress(cv, block, length, flags):
    m = [int.from_bytes(block[i:i + 4], "little") for i in range(0, 64, 4)]
    v = cv[:] + IV[:4] + [0, 0, length, flags]
    for r in range(7):
        for a, b, c, d, i in ((0, 4, 8, 12, 0), (1, 5, 9, 13, 2), (2, 6, 10, 14, 4), (3, 7, 11, 15, 6),
                              (0, 5, 10, 15, 8), (1, 6, 11, 12, 10), (2, 7, 8, 13, 12), (3, 4, 9, 14, 14)):
            _g(v, a, b, c, d, m[i], m[i + 1])
        if r < 6:
            m = [m[k] for k in PERM]
    return [v[i] ^ v[i + 8] for i in range(8)]


def blake3(data):
    assert len(data) <= 1024, "one chunk only"
    blocks = [data[i:i + 64] for i in range(0, len(data), 64)] or [b""]
    cv = IV[:]
    for k, b in enumerate(blocks):
        flags = (1 if k == 0 else 0) | (2 | 8 if k == len(blocks) - 1 else 0)  # CHUNK_START, CHUNK_END | ROOT
        cv = _compress(cv, b.ljust(64, b"\0"), len(b), flags)
    return b"".join(w.to_bytes(4, "little") for w in cv)


def block(kind, record):
    payload = json.dumps(record, separators=(",", ":")).encode()
    head = b"BCTB" + bytes([kind, 0, 0, 0]) + len(payload).to_bytes(4, "little")
    return head + blake3(head + payload)[:4] + payload


def make_tapes(folder, outside):
    """tapes as bc_tape writes them: a normal set, one whose link leads a later file out, and
    sets whose ids are paths or device names"""
    folder.mkdir()
    for barcode, set_id, attack in [("NORMAL", "normal-set", False), ("ESCAPE", "escape-set", True),
                                    ("BADID", "../sentinel", False), ("BACKSLASH", "..\\sentinel", False),
                                    ("DRIVE", "C:sentinel", False), ("DEVICE", "NUL", False), ("NULBYTE", "bad\0id", False)]:
        tape = block(1, {"format": "BCT1", "barcode": barcode, "capacity": 1 << 20})
        tape += block(2, {"set_id": set_id, "part": 1, "roots": ["root"]})
        if attack:
            entries = [{"i": 1, "k": "link", "p": "jump", "link": str(outside), "attrs": 0x10},
                       {"i": 2, "k": "file", "p": "jump/deeper/payload", "mode": 0o6755}]
        else:
            entries = [{"i": 1, "k": "file", "p": "payload", "mode": 0o6755}]
        for e in entries:
            tape += block(3, e)
            if e["k"] == "file":
                tape += block(5, {"i": e["i"], "hash": blake3(b"").hex()})
        tape += block(6, {"last": True})
        (folder / (barcode + ".bctape")).write_bytes(tape)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True)
    parser.add_argument("--keep", action="store_true")
    args = parser.parse_args()
    binaries = Path(args.bin).resolve()
    suffix = ".exe" if os.name == "nt" else ""
    tmp = Path(tempfile.mkdtemp(prefix="bc-security-"))
    data = tmp / "server"
    procs, listeners = [], []
    checks = 0

    def check(ok, text):
        nonlocal checks
        if not ok:
            raise AssertionError(text)
        checks += 1
        print("PASS", text, flush=True)

    def run(name, *argv, **kw):
        return subprocess.run([str(binaries / (name + suffix)), *map(str, argv)],
                              capture_output=True, text=True, encoding="utf-8", timeout=120, **kw)

    def op(api, path, body=None, success=True):
        return api.wait_op(api.ok("POST", path, body or {}, 202)["operation_id"], success)

    def start(port, log):
        p = subprocess.Popen([str(binaries / ("bc-server" + suffix)), "--data", str(data),
                              "--listen", f"127.0.0.1:{port}", "--tls"], stdout=log, stderr=log)
        procs.append(p)
        ca = data / "pki" / "ca.pem"
        wait_for(lambda: ca.exists(), "server CA")
        api = Api(f"https://127.0.0.1:{port}", ca)

        def up():
            try:
                return api.call("GET", "/health")[0] == 200
            except OSError:
                return False
        wait_for(up, "server health")
        return p, api

    try:
        check(blake3(b"").hex() == "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
              and blake3(b"abc").hex() == "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
              "the test's BLAKE3 (the reference values of \"\" and \"abc\")")
        fixtures = tmp / "tapes"
        outside = tmp / "outside"
        make_tapes(fixtures, outside)
        (outside / "deeper").mkdir(parents=True)
        result = run("bcctl", "tape", "extract", fixtures / "NORMAL.bctape", "--to", tmp / "normal")
        check(result.returncode == 0 and (tmp / "normal" / "root" / "payload").is_file(), "ordinary tape extraction")
        if os.name != "nt":
            check((tmp / "normal" / "root" / "payload").stat().st_mode & 0o7777 == 0o755,
                  "tape extraction removes setuid/setgid and preserves execution")
        result = run("bcctl", "tape", "extract", fixtures / "ESCAPE.bctape", "--to", tmp / "escape")
        check(result.returncode != 0 and not (outside / "deeper" / "payload").exists(),
              "tape symlink followed by an existing deep directory cannot escape")

        # Capture the actual Authorization header, including the CLI's health request.
        received = []

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                received.append(self.headers.get("Authorization"))
                body = b'{}'
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *_):
                pass

        capture = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        listeners.append(capture)
        threading.Thread(target=capture.serve_forever, daemon=True).start()
        url = f"http://localhost:{capture.server_port}"
        cfg = tmp / "config" / "BackupCraft"
        cfg.mkdir(parents=True)
        env = dict(os.environ)
        for name in ("BC_SERVER", "BC_TOKEN", "BC_CA"):
            env.pop(name, None)
        env["APPDATA" if os.name == "nt" else "XDG_CONFIG_HOME"] = str(cfg.parent)
        for saved, override, explicit, expected in [
            (url.upper(), "flag", None, "Bearer saved-secret"),
            (f"http://localhost:{free_port()}", "flag", None, None),
            (f"http://localhost:{free_port()}", "env", None, None),
            (url.replace("http:", "https:"), "flag", None, None),
            ("not-a-url", "flag", None, None),
            ("", "flag", None, None),
            ("http://elsewhere.invalid:1", "flag", "explicit-secret", "Bearer explicit-secret"),
        ]:
            (cfg / "bcctl.ini").write_text(f"[bcctl]\nserver={saved}\ntoken=saved-secret\n", encoding="utf-8")
            request_env = dict(env)
            argv = ["status"]
            if override == "flag":
                argv = ["--server", url, *argv]
            else:
                request_env["BC_SERVER"] = url
            if explicit:
                request_env["BC_TOKEN"] = explicit
            received.clear()
            run("bcctl", *argv, env=request_env)
            check(bool(received) and all(x == expected for x in received),
                  f"CLI credential origin ({saved!r}, {override}, explicit={bool(explicit)})")

        port = free_port()
        with open(tmp / "server.log", "w+") as log:
            server, api = start(port, log)
            api.ok("POST", "/api/setup", {"token": (data / "setup.token").read_text().strip(),
                                          "username": "admin", "password": PW}, 201)
            api.token = api.ok("POST", "/api/auth/login", {"username": "admin", "password": PW})["token"]

            def enroll(code, name="race", address="127.0.0.1:1"):
                return api.call("POST", "/api/agent/enroll", {"code": code, "public_key": PUBLIC_KEY,
                    "name": name, "address": address, "os": "windows" if os.name == "nt" else "linux",
                    "platform": "test", "version": "test", "roots": [str(tmp)]})

            code = api.ok("POST", "/api/hosts/pairing", {}, 201)["code"]
            barrier = threading.Barrier(16)

            def contender(i):
                barrier.wait(timeout=20)
                return enroll(" " + code.lower() + " ", f"race-{i}")[0]
            with concurrent.futures.ThreadPoolExecutor(max_workers=16) as pool:
                statuses = list(pool.map(contender, range(16)))
            check(statuses.count(201) == 1 and statuses.count(403) == 15,
                  f"pairing code consumed once across 16 concurrent enrollments: {statuses}")
            check(enroll(code)[0] == 403, "consumed pairing code remains unusable")

            src = tmp / "share" / "nested"
            src.mkdir(parents=True)
            payload = src / "payload"
            payload.write_bytes(b"legitimate backup")
            if os.name != "nt":
                payload.chmod(0o6755)
            host = next(h for h in api.ok("GET", "/api/hosts") if h["kind"] == "server")
            api.ok("PUT", "/api/hosts/" + host["id"], {"name": "", "roots": [str(src.parent)], "restore_roots": [str(tmp / "restore")]})
            repo = api.ok("POST", "/api/repositories", {"name": "Protected", "path": str(tmp / "repo"), "create": True, "immutable_days": 7}, 201)
            job = api.ok("POST", "/api/jobs", {"name": "security control", "kind": "file", "enabled": True,
                "host_id": host["id"], "sources": [str(src)], "repository_id": repo["id"],
                "schedule": {"cron": "", "tz": "UTC", "enabled": False}, "retention": {"points": 1},
                "encrypted": False, "compression": "lz4"}, 201)
            for _ in range(2):
                op(api, f"/api/jobs/{job['id']}/run")
            points = api.ok("GET", f"/api/jobs/{job['id']}/points")
            check(len(points) == 2 and all(p["immutable_until"] > time.time() + 6 * 86400 for p in points),
                  "create-time policy protects snapshots against one-point retention")
            api.ok("PUT", "/api/repositories/" + repo["id"], {"immutable_days": 7})
            check(json.loads((tmp / "repo" / "repo.json").read_text())["immutable_days"] == 7,
                  "equal-value policy update keeps storage protection")
            point = points[0]["id"]
            op(api, f"/api/points/{point}/restore", {"items": [], "original": False,
                "target": str(tmp / "restore" / "control"), "conflict": "skip"})
            restored = next((tmp / "restore" / "control").rglob("payload"))
            check(restored.read_bytes() == payload.read_bytes(), "ordinary backup and restore preserve bytes")
            if os.name != "nt":
                check(restored.stat().st_mode & 0o7777 == 0o755, "server restore cannot create setuid/setgid files")

            # A nested source must remain rooted in the configured share, even when its
            # intermediate component has been replaced since job creation.
            outside = tmp / "outside"
            (outside / "deep").mkdir(parents=True)
            (outside / "deep" / "secret").write_text("outside-secret")
            intermediate = src.parent / "intermediate"
            (intermediate / "deep").mkdir(parents=True)
            nested_job = api.ok("POST", "/api/jobs", dict(job, id="", name="nested source",
                sources=[str(intermediate / "deep")]), 201)
            shutil.rmtree(intermediate)
            try:
                intermediate.symlink_to(outside, target_is_directory=True)
            except OSError:
                print("SKIP nested source symlink: symlink privilege unavailable", flush=True)
            else:
                result = op(api, f"/api/jobs/{nested_job['id']}/run", success=False)
                check(result["status"] == "failed" and not api.ok("GET", f"/api/jobs/{nested_job['id']}/points"),
                      "nested configured source cannot cross a replaced intermediate directory")

            # Imported set IDs must neither overwrite nor later delete a catalog neighbor.
            vtl = data / "vtl"
            vtl.mkdir(exist_ok=True)
            for tape in fixtures.glob("*.bctape"):
                shutil.copyfile(tape, vtl / tape.name)
            sentinel = data / "sentinel.cat"
            sentinel.write_bytes(b"catalog-neighbor")
            op(api, "/api/tape/rescan")
            sets = api.ok("GET", "/api/tape/sets")
            check(any(s["id"] == "normal-set" for s in sets) and all(s["id"] != "../sentinel" for s in sets)
                  and sentinel.read_bytes() == b"catalog-neighbor", "unsafe imported catalog ID rejected; normal set imported")
            check({s["id"] for s in sets} == {"normal-set", "escape-set"}, "catalog rejects backslash, drive, device, and NUL encodings")
            op(api, "/api/tape/tapes/BADID/erase")
            check(sentinel.read_bytes() == b"catalog-neighbor", "erase after rejected import preserves neighboring file")

            # Block one fake agent's TLS handshake. Eight operations execute, 24 wait;
            # admission must reject the 33rd before creating another session or stack.
            blocker = socket.socket()
            blocker.bind(("127.0.0.1", 0))
            blocker.listen(32)
            blocker.settimeout(0.1)
            sockets, stopping = [], threading.Event()

            def accept():
                while not stopping.is_set():
                    try:
                        peer, _ = blocker.accept()
                        sockets.append(peer)
                    except (TimeoutError, OSError):
                        pass
            accepting = threading.Thread(target=accept, daemon=True)
            accepting.start()
            try:
                code = api.ok("POST", "/api/hosts/pairing", {}, 201)["code"]
                status, enrolled = enroll(code, "blocked-agent", f"127.0.0.1:{blocker.getsockname()[1]}")
                check(status == 201, "fresh pairing still works")
                body = {"items": [], "original": True, "host_id": enrolled["host_id"], "conflict": "skip"}
                operations = [api.ok("POST", f"/api/points/{point}/restore", body, 202)["operation_id"] for _ in range(32)]
                before = len(api.ok("GET", "/api/sessions?limit=1000"))
                status, _ = api.call("POST", f"/api/points/{point}/restore", body)
                after = len(api.ok("GET", "/api/sessions?limit=1000"))
                check(status == 429 and before == after, "operation saturation rejects before allocating a session")
                queued = api.ok("GET", "/api/operations/" + operations[-1])
                check(queued["status"] == "queued", "execution remains limited to eight workers")
                api.ok("POST", f"/api/operations/{operations[-1]}/cancel", {})
                cancelled = api.wait_op(operations[-1], success=False)
                session = api.ok("GET", "/api/sessions/" + cancelled["session_id"])
                check(cancelled["status"] == "cancelled" and session["status"] == "cancelled",
                      "queued cancellation releases capacity and finalizes its session")
                replacement = api.ok("POST", f"/api/points/{point}/restore", body, 202)["operation_id"]
                check(bool(replacement), "cancelled queue capacity reusable")
                for ident in operations[:-1] + [replacement]:
                    api.call("POST", f"/api/operations/{ident}/cancel", {})
            finally:
                stopping.set()
                blocker.close()
                accepting.join(timeout=2)
                for peer in sockets:
                    peer.close()
            for ident in operations[:-1] + [replacement]:
                api.wait_op(ident, success=False)
            op(api, f"/api/points/{point}/restore", {"items": [], "original": False,
                "target": str(tmp / "restore" / "after-load"), "conflict": "skip"})
            check(True, "ordinary restoration works after saturation and cancellation")

            # Attach a zero-day repository with a stronger requested policy, after a restart.
            detached = api.ok("POST", "/api/repositories", {"name": "To attach", "path": str(tmp / "attach"), "create": True}, 201)
            api.ok("DELETE", "/api/repositories/" + detached["id"], expect=204)
            server.terminate()
            server.wait(10)
            _, api = start(port, log)
            api.token = api.ok("POST", "/api/auth/login", {"username": "admin", "password": PW})["token"]
            attached = api.ok("POST", "/api/repositories", {"name": "Attached", "path": str(tmp / "attach"), "create": False, "immutable_days": 9}, 201)
            check(attached["immutable_days"] == 9 and json.loads((tmp / "attach" / "repo.json").read_text())["immutable_days"] == 9,
                  "attach-time policy reaches storage before success")
            op(api, f"/api/jobs/{job['id']}/run")
            check(all(p["immutable_until"] > time.time() for p in api.ok("GET", f"/api/jobs/{job['id']}/points")),
                  "immutability survives server restart")
        print(f"security_smoke: {checks} checks passed", flush=True)
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
                p.wait(10)
        for listener in listeners:
            listener.shutdown()
            listener.server_close()
        if args.keep:
            print("Kept:", tmp)
        else:
            shutil.rmtree(tmp)


if __name__ == "__main__":
    main()
