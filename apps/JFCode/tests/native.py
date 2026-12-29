"""native.py -- JFCode's debugger for native programs and its language server client with the real programs

    python apps/JFCode/tests/native.py [PROGRAM]      PROGRAM: build/linux/JFCode (build/win/JFCode.exe,
                                                      build/mac/JFCode)

Copies tests/projekt into a temporary folder as a Cargo package and runs test scripts on it: once with every debug
adapter that is installed (lldb-dap, gdb 14 or later) -- F5 builds the package, stops at a breakpoint, steps, goes on to
the end -- and once with rust-analyzer -- the completion after a dot.  What is not installed is skipped and said so.
With git: a commit a hook refuses keeps its message.  With typescript-language-server: a .ts file is TypeScript.
A server of its own (FAKE, not on Windows) answers late: a rename after the text changed is not applied, formatting goes
into the file only when it was asked for by saving.
Not part of build_rs.py test: it needs cargo, a debugger and real time (about 15 s, the parts run beside each other).
Exit code 1 when a part fails.
"""
import os
import re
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

# F11 builds too, and stops at the start (gdb: in main)
ENTRY = """size 1360 860
wait 100
key f11
wait real 9000
expect button:"Angehalten: Haltepunkt" exists
key f10
wait real 1500
expect button:"Angehalten: Schritt" exists
# 93: Neu starten, with the build again
cmd 93
wait real 5000
expect button:"Angehalten: Haltepunkt" exists
"""
# a commit that a hook refuses keeps its message; the second try goes through and empties the box
HOOK = "#!/bin/sh\ntest -f .git/ja || { touch .git/ja; echo nein >&2; exit 1; }\n"
GIT = """size 1360 860
key ctrl+shift+g
wait real 800
click #{box}
type "eins"
click button:"Commit (4 bereitgestellt)"
wait real 800
expect text:"nein" exists
expect #{box} text "eins"
click button:"Commit (4 bereitgestellt)"
wait real 800
expect #{box} text ""
expect button:"Commit (4 bereitgestellt)" missing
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
        send({"id": m["id"], "result": {"capabilities": {"renameProvider": True, "documentFormattingProvider": True}}})
    elif k == "textDocument/didOpen":
        uri, text = p["textDocument"]["uri"], p["textDocument"]["text"]
    elif k == "textDocument/didChange":
        text = p["contentChanges"][0]["text"]
    elif k == "textDocument/rename":
        line = next(i for i, l in enumerate(text.split("\\n")) if l.startswith("fn main"))
        time.sleep(1)
        r = {"start": {"line": line, "character": 3}, "end": {"line": line, "character": 7}}
        send({"id": m["id"], "result": {"changes": {uri: [{"range": r, "newText": p["newName"]}]}}})
    elif k == "textDocument/formatting":
        time.sleep(1)
        r = {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 3}}
        send({"id": m["id"], "result": [{"range": r, "newText": "long"}] if text.startswith("int") else []})
"""
# formatting by a server ("int" becomes "long", a second late): by the command only the text changes, while saving the
# file too
FORMAT = """size 1360 860
wait real 1500
cmd 61
wait 100
click switch:"Beim Speichern formatieren"
click tab:"a.c"
wait 100
key shift+alt+f
wait real 1600
expect text:"Formatieren: 1 Stellen" exists
key ctrl+w
wait 200
expect dialog:"Änderungen speichern?" exists
click button:"Abbrechen"
wait 200
key ctrl+z
key end
type "b;"
key esc
key ctrl+s
wait real 1600
key ctrl+w
wait 200
expect tab:"a.c" missing
print fertig
"""
# TypeScript is not JavaScript: one error, not one per type
TYPES = """size 1360 860
wait real 12000
expect button:"typescript-language-server" exists
expect button:"1" exists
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


def git(work):
    """the folder as a repository of its own: everything staged, an author, the hook"""
    for a in [["init", "-q"], ["config", "user.name", "a"], ["config", "user.email", "a@example.org"], ["config", "commit.gpgsign", "false"],
              ["config", "core.hooksPath", ".git/hooks"], ["add", "-A"]]:
        subprocess.run(["git", *a], cwd=work, check=True, capture_output=True)
    (work / ".git/hooks").mkdir(exist_ok=True)
    (work / ".git/hooks/pre-commit").write_bytes(HOOK.encode())
    (work / ".git/hooks/pre-commit").chmod(0o755)
    n = len(subprocess.run(["git", "status", "--porcelain"], cwd=work, capture_output=True, text=True).stdout.splitlines())
    script = GIT.format(box=440).replace("(4 ", f"({n} ")
    # (Windows starts git and the hook's shell slowly)
    return script.replace("wait real 800", "wait real 3000") if WIN else script


def run(exe, name, script, env, fake=None, file=None):
    """file: (its name, its text, the text it has to have in the end)"""
    # (Windows: what the debugger started may hold the folder a moment longer)
    with tempfile.TemporaryDirectory(prefix="jfcode-", ignore_cleanup_errors=True) as tmp:
        work = Path(tmp) / "projekt"
        shutil.copytree(ROOT / "apps/JFCode/tests/projekt", work)
        (work / "Cargo.toml.muster").rename(work / "Cargo.toml")
        if fake:
            (Path(tmp) / "bin").mkdir()
            (Path(tmp) / "bin" / fake).write_text(FAKE)
            (Path(tmp) / "bin" / fake).chmod(0o755)
            env = {**env, "PATH": str(Path(tmp) / "bin") + os.pathsep + os.environ["PATH"]}
        if name == "git":
            script = git(work)
        if file:
            (work / file[0]).write_bytes(file[1].encode())
        uis = Path(tmp) / "t.uis"
        uis.write_bytes(script.encode())
        try:
            r = subprocess.run([str(exe), "--script", str(uis), str(work), str(work / (file[0] if file else "src/main.rs"))], cwd=work, env={**os.environ, **env},
                               capture_output=True, text=True, encoding="utf-8", timeout=90)
        except subprocess.TimeoutExpired as e:
            return name, 1, f"no end after {e.timeout:.0f} s"
        out = (r.stdout + r.stderr).strip()
        if file and (now := (work / file[0]).read_bytes().decode()) != file[2]:
            return name, 1, f"{out}\n{file[0]} is {now!r}, expected {file[2]!r}"
        return name, r.returncode, out


def gdb():
    """gdb with its DAP interpreter: 14 or later"""
    if not shutil.which("gdb"):
        return None
    m = re.search(r"(\d+)\.\d+", subprocess.run(["gdb", "--version"], capture_output=True, text=True).stdout.split("\n")[0].split(")")[-1])
    return "gdb" if m and int(m[1]) >= 14 else None


def there(program):
    """is it installed and does it start?  rustup leaves a rust-analyzer that only says it is missing, LLVM's lldb-dap for
    Windows needs the Python it was built with"""
    if not program or not shutil.which(program):
        return None
    try:
        return program if subprocess.run([program, "--help"], capture_output=True, timeout=30).returncode == 0 else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def main():
    exe = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / ("build/win/JFCode.exe" if WIN else "build/mac/JFCode" if MAC else "build/linux/JFCode")
    parts = []
    lldb = next((a for a in ["lldb-dap", *(f"lldb-dap-{v}" for v in range(24, 17, -1))] if there(a)), None)
    server, types = there("rust-analyzer"), there("typescript-language-server")
    if MAC and not lldb:  # (Apple's tools are not in the PATH)
        lldb = subprocess.run(["xcrun", "-f", "lldb-dap"], capture_output=True, text=True).stdout.strip() or None
    for a in [lldb, gdb()]:
        if a:
            parts.append((a, DEBUG, {"JFCODE_ADAPTER": a}))
    if gdb():
        parts.append(("F11 with a build", ENTRY, {"JFCODE_ADAPTER": "gdb"}))
    if shutil.which("git"):
        parts.append(("git", GIT, {}))
    if server:
        parts.append(("rust-analyzer", SERVER, {"JFCODE_SERVERS": "1"}))
    if types:
        ts = "let n: number = 1;\nlet m: number = 'x';\n"
        parts.append(("typescript-language-server", TYPES, {"JFCODE_SERVERS": "1"}, None, ("a.ts", ts, ts)))
    if not WIN:
        parts.append(("formatting by a server", FORMAT, {"JFCODE_SERVERS": "1"}, "clangd", ("a.c", "int a;\n", "long a;b;\n")))
        for name, typed, status in [("a late answer", "", "1 Stellen"), ("a late answer to an old text", 'type "x"', "Der Text hat sich inzwischen geändert, nichts wurde übernommen")]:
            parts.append((name, LATE.format(typed=typed, status=status), {"JFCODE_SERVERS": "1"}, "rust-analyzer"))
    for name, found in [("lldb-dap", lldb), ("gdb 14 or later", gdb()), ("rust-analyzer", server), ("git", shutil.which("git")), ("typescript-language-server", types)]:
        if not found:
            print(f"{name}: not installed or does not start, skipped")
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
