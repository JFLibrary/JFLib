#!/usr/bin/env python3
"""wege.py -- the ways of the town's people (docs/GAME2.md, "Welle 5: die Leute"): apps/game2/content/leute/wege.bin from the
plan and the baked town.

  python apps/game2/tools/wege.py [--release] [--welt build/game2-stadt] [--raster DIR] [--pruefen]

  --release     the release builds of modeltool and game2 (build/release/<t>)
  --welt DIR    the baked whole town (welt.py --stadt)
  --raster DIR  a picture of the raster with the ways, the nodes and the places in DIR
  --pruefen     nothing written: exit 1 when the file would come out different

Two steps: content/leute/tueren.jfs (modeltool --lauf) prints where the houses have their doors and shop windows, by the town's
own grammar; game2 --wegebau (src/wegebau.rs) lays the ways over the plan's ground, free of everything the baked collision has,
and puts the places beside them.  The same file from the same plan and bake, on every system.  It has to run again when the
plan or the houses changed: game2 --test passanten checks the file against the baked collision."""
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CONTENT = ROOT / "apps" / "game2" / "content"
EXE = ".exe" if sys.platform == "win32" else ""
TARGET = "win" if sys.platform == "win32" else "linux"


def arg(name, default=None):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    bin_dir = ROOT / "build" / ("release" if "--release" in sys.argv else "") / TARGET
    ziel = CONTENT / "leute" / "wege.bin"
    arbeit = ROOT / "build" / "game2-wege"
    arbeit.mkdir(parents=True, exist_ok=True)
    r = subprocess.run([str(bin_dir / f"modeltool{EXE}"), str(CONTENT / "leute" / "tueren.jfs"), "--lauf"], capture_output=True, encoding="utf-8")
    zeilen = [z.strip() for z in r.stdout.splitlines() if z.strip().startswith(("tuer ", "anker "))]
    if r.returncode != 0 or not zeilen:
        print(r.stdout[-2000:], r.stderr[-2000:])
        return 1
    (arbeit / "orte.txt").write_text("\n".join(zeilen) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(zeilen)} Türen, Schaufenster und Portale")
    neu = arbeit / "wege.bin"
    cmd = [str(bin_dir / f"game2{EXE}"), "--wegebau", str(neu), "--plan", str(CONTENT / "stadt" / "citymap.jfs"), "--orte", str(arbeit / "orte.txt"),
           "--welt", arg("--welt", str(ROOT / "build" / "game2-stadt"))]
    if arg("--raster"):
        cmd += ["--raster", arg("--raster")]
    # (the game is a window's program: its output comes only into a pipe)
    r = subprocess.run(cmd, capture_output=True, encoding="utf-8")
    print(r.stdout + r.stderr, end="")
    if r.returncode != 0:
        return 1
    b = neu.read_bytes()
    gleich = ziel.exists() and ziel.read_bytes() == b
    if "--pruefen" in sys.argv:
        print("wege.bin ist aktuell" if gleich else "wege.bin ist veraltet: python apps/game2/tools/wege.py")
        return 0 if gleich else 1
    if not gleich:
        ziel.write_bytes(b)
    print(f"{ziel.relative_to(ROOT)}: {len(b)} Bytes, {'unverändert' if gleich else 'neu'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
