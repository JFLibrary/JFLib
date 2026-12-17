"""(experiment) bakes the Tiger alone into a world that is already there: python apps/game2/tools/tiger.py [--welt build/game2-stadt] [--tex 1024]
    [--modeltool build/release/win/modeltool.exe]

welt.py would bake it with everything else (content/modelle.txt lists it); a copy of the baked town needs only this one model:
its glTF (modeltool, teile=1) and its pictures as textures that go onto the GPU as they are, in WELT/modelle/tiger.
"""
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def arg(name, default):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def main():
    welt = ROOT / arg("--welt", "build/game2-stadt")
    tex = arg("--tex", "1024")
    exe = ROOT / arg("--modeltool", "build/release/win/modeltool.exe")
    if not (welt / "welt.txt").exists():
        raise SystemExit(f"{welt}: keine gebackene Welt")
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as t:
        d = Path(t)
        script = ROOT / "apps/game2/content/fahrzeuge/tiger.jfs"
        subprocess.run([exe, script, "--out", d / "tiger", "--no-images", "--force", "--tex", tex, "--param", "teile=1"], check=True)
        subprocess.run([exe, "--glb-bilder", d / "tiger" / "bilder", "--glb", d / "tiger" / "model.glb", "--bc7", "normal"], check=True)
        ziel = welt / "modelle" / "tiger"
        if ziel.exists():
            shutil.rmtree(ziel)
        shutil.copytree(d / "tiger", ziel)
    print(f"{ziel}: {sum(p.stat().st_size for p in ziel.rglob('*') if p.is_file()) / 1e6:.1f} MB")


main()
