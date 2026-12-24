#!/usr/bin/env python3
"""gelaende.py -- the ground of Gerbersheim (docs/GAME2.md, the wave "Gelände", S38): apps/game2/content/stadt/gelaende_daten.jfs from the
approved heights (content/stadt/hoehenpunkte.jfs) and the town's plan (citymap.jfs).

  python apps/game2/tools/gelaende.py [--release] [--pruefen] [--bild DIR]

  --release     the release build of game2 (build/release/<t>): seconds instead of a minute
  --pruefen     nothing written: exit 1 when the file would come out different
  --bild DIR    maps of the heights in DIR: gelaende_tal.png (the valley), gelaende_stadt.png (the town; a contour every metre)

game2 --hoehenbau (src/hoehenbau.rs) does the work and measures what came of it: the grades of the tram and of every street, how level the
streets lie across, the flat places, how far the ground falls under the houses.  Exit 2 when the ground breaks what was approved (the tram at
most 5.8 %, the market exactly 0).  The same file from the same input on every system.  It has to run again when the points, the streets, the
river or the railway changed; after it the town has to be baked again (welt.py --stadt) and the ways laid again (wege.py)."""
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
STADT = ROOT / "apps" / "game2" / "content" / "stadt"
EXE = ".exe" if sys.platform == "win32" else ""
TARGET = "win" if sys.platform == "win32" else "linux"


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    for a in sys.argv[1:]:
        if a.startswith("-") and a not in ("--release", "--pruefen", "--bild"):
            print(__doc__)
            return 1
    ziel = STADT / "gelaende_daten.jfs"
    neu = ROOT / "build" / "game2-gelaende" / ziel.name
    neu.parent.mkdir(parents=True, exist_ok=True)
    cmd = [str(ROOT / "build" / ("release" if "--release" in sys.argv else "") / TARGET / f"game2{EXE}"), "--hoehenbau", str(neu),
           "--plan", str(STADT / "citymap.jfs"), "--punkte", str(STADT / "hoehenpunkte.jfs")]
    if "--bild" in sys.argv:
        dir_ = Path(sys.argv[sys.argv.index("--bild") + 1]).resolve()
        dir_.mkdir(parents=True, exist_ok=True)
        cmd += ["--bild", str(dir_)]
    # (the game is a window's program: its output comes only into a pipe)
    r = subprocess.run(cmd, capture_output=True, encoding="utf-8")
    print(r.stdout + r.stderr, end="")
    if r.returncode != 0:
        return r.returncode
    b = neu.read_bytes()
    gleich = ziel.exists() and ziel.read_bytes().replace(b"\r\n", b"\n") == b
    if "--pruefen" in sys.argv:
        print("gelaende_daten.jfs ist aktuell" if gleich else "gelaende_daten.jfs ist veraltet: python apps/game2/tools/gelaende.py")
        return 0 if gleich else 1
    if not gleich:
        ziel.write_bytes(b)
    print(f"{ziel.relative_to(ROOT)}: {'unverändert' if gleich else 'neu'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
