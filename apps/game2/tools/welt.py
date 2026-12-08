#!/usr/bin/env python3
"""welt.py -- bake game 2's world (docs/GAME2.md, wave 4a): everything the game reads from disk, made by modeltool from the
content's JFScript; generated, not checked in (decided in wave 3a: the baked market alone is about 400 MB).

  python apps/game2/tools/welt.py                 build modeltool if it is missing, bake into build/game2-welt
  python apps/game2/tools/welt.py --out DIR       another folder (the game: game2 --welt DIR)
  python apps/game2/tools/welt.py --tex 512       smaller textures (default 1024), --bc7 schnell|normal|aus (default normal)
  python apps/game2/tools/welt.py --release       modeltool's release build (build/release/<t>/modeltool; about 3 times faster)
  python apps/game2/tools/welt.py --neu           bake again even when nothing changed

What it makes (the game finds build/game2-welt beside its own folder, apps/game2/src/welt.rs):

  welt/          the market quarter (apps/game2/content/stadt/markt.jfs) in cells of 128 m: world.pack, cells/X_Z.cell,
                 tex/NAME.ktx2 (modeltool --zellen; BC7 at img_dds' level normal)
  werkstatt/     the workshop's furniture (apps/game2/content/spiel/werkstatt.jfs) as model.glb with its textures
  figur/         the style sample's figure in its rest pose with its skin (figur.jfs --param pose=ruhe)
  auto/          the style sample's car (auto.jfs)
  welt.txt       what was baked: the cells' checksum, the size and SHA-256 of each glb, the stamp of the inputs

The bake is deterministic (modeltool runs JFScript with software floats; the cells' bytes are the same on every run and
system: "zellen checksum=" in welt.txt).  It takes about 5 minutes with a development build of modeltool (the market's
script 3 of them, the textures' BC7 1), 2 with a release build.  Nothing changed since the last bake (the content's files,
modeltool's program, the options): it says so and stops."""
import hashlib
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CONTENT = ROOT / "apps" / "game2" / "content"
EXE = ".exe" if sys.platform == "win32" else ""
TARGET = "win" if sys.platform == "win32" else "linux"


def arg(name, default=None):
    if name in sys.argv:
        i = sys.argv.index(name)
        if i + 1 < len(sys.argv):
            return sys.argv[i + 1]
    return default


def run(args, log):
    t0 = time.time()
    r = subprocess.run([str(a) for a in args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
    out = r.stdout + (r.stderr if r.returncode != 0 else "")
    log.append(f"$ {' '.join(str(a) for a in args)}\n{out}")
    if r.returncode != 0:
        sys.stdout.write(out)
        raise SystemExit(f"failed ({r.returncode}): {' '.join(str(a) for a in args)}")
    print(f"  {Path(str(args[1])).name}: {time.time() - t0:.0f} s")
    return out


def stamp(modeltool, options):
    h = hashlib.sha256()
    for f in sorted(CONTENT.rglob("*")):
        if f.is_file() and f.suffix in (".jfs", ".txt"):
            h.update(f.relative_to(ROOT).as_posix().encode())
            h.update(f.read_bytes().replace(b"\r\n", b"\n"))
    st = modeltool.stat()
    h.update(f"{st.st_size} {st.st_mtime_ns}".encode())
    h.update(" ".join(options).encode())
    return h.hexdigest()


def main():
    release = "--release" in sys.argv
    modeltool = (ROOT / "build" / "release" / TARGET if release else ROOT / "build" / TARGET) / ("modeltool" + EXE)
    if not modeltool.exists():
        cmd = [sys.executable, "-u", "build_rs.py", "app", "modeltool", "--target", TARGET] + (["--release"] if release else [])
        subprocess.run(cmd, cwd=ROOT, check=True)
    out = Path(arg("--out", ROOT / "build" / "game2-welt"))
    tex = arg("--tex", "1024")
    bc7 = arg("--bc7", "normal")
    options = [f"tex={tex}", f"bc7={bc7}"]
    st = stamp(modeltool, options)
    manifest = out / "welt.txt"
    if manifest.exists() and "--neu" not in sys.argv:
        for line in manifest.read_text(encoding="utf-8").splitlines():
            if line == f"stempel {st}":
                print(f"{out}: nichts geändert (python apps/game2/tools/welt.py --neu backt neu)")
                return
    out.mkdir(parents=True, exist_ok=True)
    log = []
    print(f"die Welt von Spiel 2 nach {out} (modeltool: {modeltool.relative_to(ROOT)})")
    zellen = run([modeltool, CONTENT / "stadt" / "markt.jfs", "--zellen", out / "welt", "--tex", tex, "--bc7", bc7], log)
    summe = next((l.strip() for l in zellen.splitlines() if "zellen checksum=" in l), "zellen checksum=?")
    glbs = []
    for name, script, extra in (("werkstatt", CONTENT / "spiel" / "werkstatt.jfs", []),
                                ("figur", CONTENT / "stilprobe" / "figur.jfs", ["--param", "pose=ruhe"]),
                                ("auto", CONTENT / "stilprobe" / "auto.jfs", [])):
        run([modeltool, script, "--out", out / name, "--no-images", "--force", "--tex", tex] + extra, log)
        glb = out / name / "model.glb"
        data = glb.read_bytes()
        glbs.append(f"{name}/model.glb {len(data)} {hashlib.sha256(data).hexdigest()}")
    lines = [f"# die Welt von Spiel 2, gebacken von apps/game2/tools/welt.py ({' '.join(options)})", summe] + glbs + [f"stempel {st}"]
    manifest.write_text("\n".join(lines) + "\n", encoding="utf-8")
    (out / "welt.log").write_text("\n".join(log), encoding="utf-8")
    print("\n".join(lines[1:]))


if __name__ == "__main__":
    main()
