"""(experiment) bakes the vehicles, their wrecks and the things of the Munster map into a world that is already there: python apps/game2/tools/panzer.py [NAME ..]
    [--welt build/game2-stadt] [--tex 1024] [--modeltool build/release/win/modeltool.exe]

welt.py would bake them with everything else (content/modelle.txt lists them); a copy of the baked town needs only these models: each
one's glTF (modeltool) and its pictures as textures that go onto the GPU as they are, in WELT/modelle/NAME.  NAME: the beginning of the
names in modelle.txt (none: every vehicle that has wrecks, every munster_ model; --neu: those that are not baked yet).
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
    zeilen = (ROOT / "apps/game2/content/modelle.txt").read_text(encoding="utf-8").splitlines()
    namen = {z.split()[0] for z in zeilen if len(z.split()) > 1}
    nur = [a for k, a in enumerate(sys.argv[1:]) if not a.startswith("--") and not sys.argv[k].startswith("--")]
    for zeile in zeilen:
        w = zeile.split()
        if len(w) < 2 or w[0].startswith("#"):
            continue
        stamm = w[0].removesuffix("_wrack1").removesuffix("_wrack2")
        if f"{stamm}_wrack1" not in namen and not w[0].startswith("munster_") or nur and not w[0].startswith(tuple(nur)):
            continue
        if "--neu" in sys.argv and (welt / "modelle" / w[0] / "model.glb").exists():
            continue
        name, script, parameter = w[0], ROOT / "apps/game2/content" / w[1], [x for p in w[2:] for x in ("--param", p)]
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as t:
            d = Path(t) / name
            subprocess.run([exe, script, "--out", d, "--no-images", "--force", "--tex", tex, *parameter], check=True, stdout=subprocess.DEVNULL)
            subprocess.run([exe, "--glb-bilder", d / "bilder", "--glb", d / "model.glb", "--bc7", "normal"], check=True, stdout=subprocess.DEVNULL)
            ziel = welt / "modelle" / name
            if ziel.exists():
                shutil.rmtree(ziel)
            shutil.copytree(d, ziel)
        print(f"{name}: {sum(p.stat().st_size for p in ziel.rglob('*') if p.is_file()) / 1e6:.1f} MB", flush=True)


main()
