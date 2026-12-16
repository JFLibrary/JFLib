#!/usr/bin/env python3
"""shaders.py -- game 1's own shader (src/upscale.wgsl, the picture drawn smaller over the whole target) as SPIR-V words
for Vulkan and Metal: src/upscale_spv.rs (the browser takes the WGSL itself).

  python apps/game1/tools/shaders.py            build wgsltest if it is missing, compile, write src/upscale_spv.rs
  python apps/game1/tools/shaders.py --check    compile and compare with the checked-in file (exit code 1 if it differs)

The compiler is lib/wgsl (`wgsltest --spv`: level Basis, SPIR-V 1.3, checked by shader::val)."""
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SRC = ROOT / "apps" / "game1" / "src"
OUT = ROOT / "build" / "game1-shaders"
EXE = ".exe" if sys.platform == "win32" else ""
TARGET = "win" if sys.platform == "win32" else "linux"


def words(name):
    b = (OUT / f"upscale.{name}.13.spv").read_bytes()
    return struct.unpack(f"<{len(b) // 4}I", b)


def main():
    tool = ROOT / "build" / TARGET / ("wgsltest" + EXE)
    if not tool.exists():
        subprocess.run([sys.executable, "-u", "build_rs.py", "app", "wgsltest", "--target", TARGET], cwd=ROOT, check=True)
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(tool), "--spv", "apps/game1/src/upscale.wgsl", "--out", "build/game1-shaders"], cwd=ROOT, check=True)
    s = "// written by apps/game1/tools/shaders.py from upscale.wgsl (level Basis); do not edit\n"
    for const, name in (("VS_UP", "vs_up"), ("FS_UP", "fs_up")):
        w = words(name)
        s += f"pub const {const}: &[u32] = &[\n"
        for i in range(0, len(w), 10):
            s += "    " + ", ".join(hex(x) for x in w[i:i + 10]) + ",\n"
        s += "];\n"
    path = SRC / "upscale_spv.rs"
    if "--check" in sys.argv:
        same = path.read_bytes().replace(b"\r\n", b"\n") == s.encode()
        print("upscale_spv.rs:", "the same" if same else "differs (run apps/game1/tools/shaders.py)")
        return 0 if same else 1
    path.write_bytes(s.encode())
    print("upscale_spv.rs written")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
