"""content/vorlagen/waffen made anew out of the folder of the weapons made elsewhere (NAME.glb, texturen/NAME_{a,b}_{farbe,normal,orm}.png): only what
content/vorlagen_waffen.txt names, small (modeltool --vorlage, --vorlage-bild).  What the repository holds is what the bake reads; this runs only when a
line of the list or a file of that folder changes.

    python apps/game2/tools/waffen_vorlagen.py --aus DIR [--modeltool EXE] [NAME ..]        all of the list, or these

A line of vorlagen_waffen.txt: NAME KEY=VALUE ..

    von=DATEI        the file's name there where it is another
    ohne=TEIL,..     parts left out (the cartridge in the barrel, the second place of a part that has two)
    dreiecke=N       no more triangles than that, the surface off by the same everywhere
    n=TEXEL          its pictures' edge (1024; colour and normals, the surface's values half of it)
    putzen:BILD=X,Y,B,H;..    squares of a picture (its texels from the top left, BILD: a or b) that lose what is on them: names of makers, marks of
                     an army, a ladder sight's distances (the game's own are others).  Colour, normals and surface alike

Prints each file's size and the checksum a script names (VORLAGE.summe in content/waffen/NAME_masse.jfs) and puts it there.  Nothing of the folder is run,
its files are never written to.
"""
import re
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CONTENT = ROOT / "apps/game2/content"
LISTE = CONTENT / "vorlagen_waffen.txt"
HIER = CONTENT / "vorlagen/waffen"
ARTEN = ("farbe", "normal", "orm")
# (what a picture may lose: beside 80, 70, 70 no difference to see, a hand from the eye and three times enlarged, docs/GAME2.md)
GUETE = {"farbe": 65, "normal": 50, "orm": 50}


def zeilen():
    out = {}
    for z in LISTE.read_text(encoding="utf-8").splitlines():
        w = z.split()
        if w and not w[0].startswith("#"):
            out[w[0]] = dict(p.split("=", 1) for p in w[1:])
    return out


def lauf(exe, *a):
    r = subprocess.run([exe, *map(str, a)], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(r.stderr or r.stdout)
    return r.stdout


def machen(name, w, aus, exe):
    von = w.get("von", name)
    t = lauf(exe, "--vorlage", aus / f"{von}.glb", "--out", HIER / f"{name}.cell", *(("--ohne", w["ohne"]) if "ohne" in w else ()),
             *(("--dreiecke", w["dreiecke"], "--farben", ",".join(str(aus / f"texturen/{von}_{s}_farbe.png") for s in "ab" if (aus / f"texturen/{von}_{s}_farbe.png").exists()))
               if "dreiecke" in w else ()))
    summe = re.search(r"Summe (\w+)", t)[1]
    gross = (HIER / f"{name}.cell").stat().st_size
    n = int(w.get("n", 1024))
    for s in "ab":
        if not (aus / f"texturen/{von}_{s}_farbe.png").exists():
            continue
        for a in ARTEN:
            q = aus / f"texturen/{von}_{s}_{a}.png"
            z = HIER / f"bilder/{name}_{s}_{a}.jxl"
            putzen = w.get(f"putzen:{s}")
            kante = struct.unpack(">I", q.read_bytes()[16:20])[0]
            lauf(exe, "--vorlage-bild", q, "--out", z, "--art", a, "--n", min(kante, n // 2 if a == "orm" else n), "--guete", GUETE[a], *(("--putzen", putzen) if putzen else ()))
            gross += z.stat().st_size
    m = CONTENT / f"waffen/{name}_masse.jfs"
    if m.exists():
        b = m.read_bytes()
        neu = re.sub(rb'(VORLAGE = \{datei: "%s", summe: ")\w*' % name.encode(), rb"\g<1>" + summe.encode(), b)
        if neu != b:
            m.write_bytes(neu)
    return f"{name}: {gross / 1e6:.2f} MB, {t.split(': ', 1)[1].splitlines()[0]}", gross


def main():
    a = sys.argv[1:]
    wert = lambda n: a[a.index(n) + 1] if n in a else None
    if not wert("--aus"):
        raise SystemExit(__doc__)
    exe = Path(wert("--modeltool") or ROOT / "build/release/win/modeltool.exe").resolve()
    nur = [x for k, x in enumerate(a) if not x.startswith("--") and (k == 0 or not a[k - 1].startswith("--"))]
    alle = zeilen()
    (HIER / "bilder").mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(4) as p:
        erg = list(p.map(lambda n: machen(n, alle[n], Path(wert("--aus")), exe), nur or alle))
    for z, _ in erg:
        print(z)
    print(f"{sum(g for _, g in erg) / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
