#!/usr/bin/env python3
"""schloss_welt.py -- (game 2, wave 5 part 2) bake castle Hohenkalm and the estate Lindenhof beside the town: worlds of their own like
the town's (tools/welt.py), at their places in the town's frame, each on its stand-in hill, until the town has its terrain.  Generated,
not checked in, and no cell of the town changes.

  python apps/game2/tools/schloss_welt.py                      the castle into build/game2-schloss
  python apps/game2/tools/schloss_welt.py --ort gut            the estate into build/game2-gut
  --release, --out DIR, --neu, --vorrat DIR, --gleichzeitig N, --tex N, --bc7 LEVEL   as in welt.py (the same cache)
  --stadt DIR          the baked town whose models (workshop, figures, car) this world uses (default build/game2-stadt, else
                       build/game2-welt): linked, not copied

The game plays in it as in any other world: game2 --test schloss --schloss build/game2-schloss (src/t_schloss.rs), --bilder and --bench
with --welt.  The scene is content/stadt/schloss_szene.jfs (gut_szene.jfs) with --param ort=stadt; one run of it, cut into the blocks of
128 m it touches (--ausschnitt, as the market quarter's)."""
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import welt as w  # noqa: E402 (beside this file)
from vorrat import Abbruch, Laeufe, Vorrat, kerne, kurz, nebeneinander, speicher  # noqa: E402

# what moves there, a model of its own (as content/modelle.txt's: NAME, script)
MODELLE = {"schloss": [("schloss_teile", "schloss_teile.jfs")], "gut": []}
# the scene of each place, the blocks (i, k) of 128 m it touches with its hill
ORTE = {
    "schloss": ("schloss_szene.jfs", [(i, k) for k in (-4, -3, -2) for i in (2, 3, 4)]),
    "gut": ("gut_szene.jfs", [(i, k) for k in (-7, -6, -5) for i in (-8, -7, -6)]),
}
# the heights one walks on there, the ground outside first (modeltool --kollteil --boden)
BODEN = {"schloss": "20,40.03", "gut": "23"}


def junction(dst, src):
    """the folder dst is src's (a junction on Windows, a symbolic link elsewhere)"""
    if dst.exists() or dst.is_symlink():
        if dst.resolve() == src.resolve():
            return
        raise SystemExit(f"{dst} gibt es schon und zeigt woanders hin")
    if sys.platform == "win32":
        subprocess.run(["cmd", "/c", "mklink", "/J", str(dst), str(src.resolve())], check=True, capture_output=True)
    else:
        dst.symlink_to(src.resolve(), target_is_directory=True)


def teile_backen(b, ort, opt):
    """the pieces of a place, as the market quarter's (welt.py): the near ones of the whole scene at once, each block's stand-in and
    collision -> [{world: (its piece, its textures)}]"""
    skript, bloecke = ORTE[ort]
    pfad = w.CONTENT / "stadt" / skript
    geo = lambda: b.skript(pfad, f"skript {ort}", ("ort=stadt",))
    nebeneinander(b.l, [geo])
    eine = lambda i, k, welt: b.teil(welt, f"{welt} {ort} {i},{k}", geo(), None, ["--eine-zelle", f"{i},{k}", "--ausschnitt"] + opt[welt])
    return nebeneinander(b.l, [lambda: {"nah": b.teil("nah", f"nah {ort}", geo(), None, opt["nah"])}] + [lambda i=i, k=k, x=x: {x: eine(i, k, x)} for i, k in bloecke for x in ("fern", "koll")])


def main():
    if not sys.stdout.isatty():
        sys.stdout.reconfigure(encoding="utf-8")
    ort = w.arg("--ort", "schloss")
    if ort not in ORTE:
        raise SystemExit(f"--ort {ort}: {', '.join(ORTE)}")
    t0 = time.time()
    out = Path(w.arg("--out", w.ROOT / "build" / f"game2-{ort}")).resolve()
    release = "--release" in sys.argv
    exe = (w.ROOT / "build" / "release" / w.TARGET if release else w.ROOT / "build" / w.TARGET) / ("modeltool" + w.EXE)
    if not exe.exists():
        raise SystemExit(f"{exe} fehlt (python -u build_rs.py app modeltool{' --release' if release else ''})")
    stadt = [Path(p) for p in ([w.arg("--stadt")] if w.arg("--stadt") else [w.ROOT / "build" / "game2-stadt", w.ROOT / "build" / "game2-welt"])]
    stadt = next((p.resolve() for p in stadt if (p / "werkstatt" / "model.glb").exists()), None)
    if stadt is None:
        raise SystemExit("keine gebackene Stadt (python apps/game2/tools/welt.py): von ihr kommen Werkstatt, Figuren und Wagen")
    v = Vorrat(w.arg("--vorrat", w.ROOT / "build" / "game2-vorrat"), w.ROOT)
    v.oeffnen()
    l = Laeufe(int(w.arg("--gleichzeitig") or max(1, min(kerne()[0], int(speicher()[0] / 1.5e9)))), w.ROOT)
    l.leise = True
    b = w.Backen(exe, v, l, w.arg("--tex", "1024"), w.arg("--bc7", "normal"), "--neu" in sys.argv, w.kennung_im_vorrat(v, w.kennungen(exe)))
    b.zeiten_lesen()
    try:
        opt = w.optionen(16)
        opt["koll"] += ["--boden", BODEN[ort]]
        teile = teile_backen(b, ort, opt)
        out.mkdir(parents=True, exist_ok=True)
        (out / "welt.txt").unlink(missing_ok=True)
        for x in w.WELTEN:
            s = w.fuegen(b, [t[x] for t in teile if x in t], out / "welt" / x, out / f"stand_{x}.txt")
            print(f"  {x}: " + s.splitlines()[0])
        # what the near pieces, the stand-ins and the collision hold
        summe = {x: 0 for x in w.WELTEN}
        muster = {"nah": r"Zelle +-?\d+ +-?\d+: +\d+ Instanzen, +(\d+) Dreiecke", "fern": r"Ferne -?\d+ -?\d+: (\d+) Dreiecke", "koll": r"Kollision -?\d+ -?\d+: (\d+) Dreiecke"}
        for t in teile:
            for x, (teil, _) in t.items():
                text = (teil / "bericht.txt").read_text(encoding="utf-8")
                summe[x] += sum(int(n) for n in re.findall(muster[x], text))
                for z in text.splitlines():
                    if "ACHTUNG" in z:
                        print("  " + z.strip())
        print("  Dreiecke: " + ", ".join(f"{x} {n}" for x, n in summe.items()))
        for n in ("werkstatt", "figur", "auto", "texturen"):
            if (stadt / n).is_dir():
                junction(out / n, stadt / n)
        # the town's models beside the place's own
        if (out / "modelle").is_symlink() or (out / "modelle").exists() and (out / "modelle").resolve() == (stadt / "modelle").resolve():
            (out / "modelle").rmdir() if sys.platform == "win32" else (out / "modelle").unlink()
        (out / "modelle").mkdir(exist_ok=True)
        for p in sorted((stadt / "modelle").iterdir()):
            junction(out / "modelle" / p.name, p)
        for n, skript in MODELLE[ort]:
            g, _ = b.glb(f"modelle/{n}", w.CONTENT / "stadt" / skript)
            (out / "modelle" / n).mkdir(exist_ok=True)
            shutil.copyfile(g / "model.glb", out / "modelle" / n / "model.glb")
        h, files, size = w.hash_dir(out / "welt")
        # (the anchors of the town: where the story's places of the town are does not change here)
        rest = [z for z in (stadt / "welt.txt").read_text(encoding="utf-8").splitlines() if not re.match(r"#|zellen |stempel ", z)]
        (out / "welt.txt").write_text("\n".join([f"# {ort}: gebacken von apps/game2/tools/schloss_welt.py", f"zellen checksum={h}"] + rest + [f"stempel {kurz('schloss', ort, h)}"]) + "\n", encoding="utf-8", newline="\n")
        print(f"zellen checksum={h}: {files} Dateien, {size / 1e6:.1f} MB nach {out} in {time.time() - t0:.0f} s")
    except Abbruch as e:
        print(e)
        return 1
    finally:
        b.zeiten_schreiben()
        (v.ordner / "letzter_lauf.log").write_text("\n".join(l.protokoll), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
