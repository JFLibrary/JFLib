"""native.py -- JFCode's debugger for native programs and its language server client with the real programs

    python apps/JFCode/tests/native.py [PROGRAM]      PROGRAM: build/linux/JFCode (build/win/JFCode.exe,
                                                      build/mac/JFCode)

Copies tests/projekt into a temporary folder as a Cargo package and runs test scripts on it: once with every debug
adapter that is installed (lldb-dap, gdb 14 or later) -- F5 builds the package, stops at a breakpoint, steps, goes on to
the end -- and once with rust-analyzer -- the completion after a dot.  What is not installed is skipped and said so.
A server of its own (FAKE, not on Windows) answers a rename late: once the text changed meanwhile, nothing is applied.
Not part of build_rs.py test: it needs cargo, a debugger and real time (about 15 s, the parts run beside each other).
Exit code 1 when a part fails.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
WIN = os.name == "nt"
MAC = sys.platform == "darwin"

DEBUG = """size 1360 860
wait 100
key ctrl+g
type "24"
key enter
key f9
key f5
wait real 9000
expect button:"Angehalten: Haltepunkt" exists
expect treeitem:"d" exists
key f10
wait real 1500
expect button:"Angehalten: Schritt" exists
cmd 100
key f5
wait real 2000
expect text:"Summe 13" exists
expect text:"Das Programm ist fertig" exists
"""
SERVER = """size 1360 860
wait real 12000
expect button:"rust-analyzer" exists
key ctrl+g
type "33"
key enter
key end
key enter
type "let q = punkte[0].abst"
wait real 1500
expect listitem:"abstand \u2013 fn(&self, &Punkt) -> i32" exists
"""

# a language server that knows one answer, a second late: fn main becomes fn anders
FAKE = """#!/usr/bin/env python3
import json, sys, time
def send(m):
    b = json.dumps(dict(m, jsonrpc="2.0")).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\\r\\n\\r\\n" % len(b) + b)
    sys.stdout.buffer.flush()
uri, text = "", ""
while True:
    n = 0
    while True:
        l = sys.stdin.buffer.readline()
        if not l:
            sys.exit(0)
        if l == b"\\r\\n":
            break
        n = int(l.split(b":")[1])
    m = json.loads(sys.stdin.buffer.read(n))
    k, p = m.get("method"), m.get("params") or {}
    if k == "initialize":
        send({"id": m["id"], "result": {"capabilities": {"renameProvider": True}}})
    elif k == "textDocument/didOpen":
        uri, text = p["textDocument"]["uri"], p["textDocument"]["text"]
    elif k == "textDocument/didChange":
        text = p["contentChanges"][0]["text"]
    elif k == "textDocument/rename":
        line = next(i for i, l in enumerate(text.split("\\n")) if l.startswith("fn main"))
        time.sleep(1)
        r = {"start": {"line": line, "character": 3}, "end": {"line": line, "character": 7}}
        send({"id": m["id"], "result": {"changes": {uri: [{"range": r, "newText": p["newName"]}]}}})
"""
LATE = """size 1360 860
wait real 1500
key ctrl+g
type "29"
key enter
key right right right right
key f2
wait 200
type "anders"
key enter
wait real 200
{typed}
wait real 1600
expect text:"Umbenennen: {status}" exists
"""


def run(exe, name, script, env, fake=None):
    with tempfile.TemporaryDirectory(prefix="jfcode-") as tmp:
        work = Path(tmp) / "projekt"
        shutil.copytree(ROOT / "apps/JFCode/tests/projekt", work)
        (work / "Cargo.toml.muster").rename(work / "Cargo.toml")
        if fake:
            (Path(tmp) / "bin").mkdir()
            (Path(tmp) / "bin" / fake).write_text(FAKE)
            (Path(tmp) / "bin" / fake).chmod(0o755)
            env = {**env, "PATH": str(Path(tmp) / "bin") + os.pathsep + os.environ["PATH"]}
        uis = Path(tmp) / "t.uis"
        uis.write_bytes(script.encode())
        r = subprocess.run([str(exe), "--script", str(uis), str(work), str(work / "src/main.rs")], cwd=work, env={**os.environ, **env},
                           capture_output=True, text=True, encoding="utf-8", timeout=90)
        return name, r.returncode, (r.stdout + r.stderr).strip()


def main():
    exe = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / ("build/win/JFCode.exe" if WIN else "build/mac/JFCode" if MAC else "build/linux/JFCode")
    parts = []
    lldb = next((a for a in ["lldb-dap", *(f"lldb-dap-{v}" for v in range(24, 17, -1))] if shutil.which(a)), None)
    if MAC and not lldb:  # (Apple's tools are not in the PATH)
        lldb = subprocess.run(["xcrun", "-f", "lldb-dap"], capture_output=True, text=True).stdout.strip() or None
    for a in [lldb, "gdb" if shutil.which("gdb") else None]:
        if a:
            parts.append((a, DEBUG, {"JFCODE_ADAPTER": a}))
    if shutil.which("rust-analyzer"):
        parts.append(("rust-analyzer", SERVER, {"JFCODE_SERVERS": "1"}))
    if not WIN:
        for name, typed, status in [("a late answer", "", "1 Stellen"), ("a late answer to an old text", 'type "x"', "Der Text hat sich inzwischen geändert, nichts wurde übernommen")]:
            parts.append((name, LATE.format(typed=typed, status=status), {"JFCODE_SERVERS": "1"}, "rust-analyzer"))
    for name, there in [("lldb-dap", lldb), ("gdb", shutil.which("gdb")), ("rust-analyzer", shutil.which("rust-analyzer"))]:
        if not there:
            print(f"{name}: not installed, skipped")
    bad = 0
    with ThreadPoolExecutor(len(parts) or 1) as pool:
        for name, code, out in pool.map(lambda p: run(exe, *p), parts):
            print(f"{name}: {'ok' if code == 0 else 'FAILED'}")
            if code != 0:
                bad = 1
                print(out)
    return bad


if __name__ == "__main__":
    sys.exit(main())
