"""the training area Munster (its vehicles, their wrecks, the things of its map), apart from the town: bakes content/modelle_munster.txt into
build/game2-munster and links that beside the program (build/win/game2-munster), where the game looks for it (src/welt.rs: munster()); without
it the start menu has no training area.  The town's world (tools/welt.py) knows nothing of it.

    python apps/game2/tools/munster.py [NAME ..] [--aus build/game2-munster] [--tex 1024] [--modeltool build/release/win/modeltool.exe]
    [--spiel build/release/win/game2.exe] [--vorlagen DIR] [--gemeinsam] [--jobs N] [--liste FILE] [--neu] [--nur-kleiner] [--netze] [--link]
    [--skripte [NAME ..] [--welt build/game2-stadt]]

Each model: its glTF (modeltool) and its pictures as textures that go onto the GPU as they are, in AUS/NAME (tex=N on a model's line: its own size).  NAME: the beginning of the
names in modelle_munster.txt (none: all of them; --neu: those that are not baked yet).  Some are made from files of somebody else's instead of
their script, where these are there (tools/vorlagen.py).  A vehicle is then made small and quick to read: the
game works its groups and their levels out once (game2 --modell-fertig -> fertig.cell: (L2) version 3 of the cell file, a tenth of the
fertig.bin of bakes before), of the glTF only the materials stay, and the textures
lose the sizes the game does not take (--nur-kleiner: only this, for models that are there).  A tree of the heath gets its far pictures worked
out (fern.bin).  (L2) Last, every texture goes once by its content into AUS/texturen, cut to the size the game takes and packed with
Zstandard, the glTF files lose the pictures they carried besides (tools/teilen.py, modeltool --bilder-teilen).  All of it takes about an
hour; --link: only the link.  (L3, B1) --gemeinsam: the models take their normals and their roughness from a few pictures all of them share
(modeltool --gemeinsam); a world can hold both kinds.  (L3, B14) --jobs N: so many models beside each other (1); --liste FILE: exactly the models
whose names are in it.  (L2) --netze: only the vehicles' fertig.bin of a bake from before made into fertig.cell (a minute).

--skripte: the window scripts of tests/munster against what is baked (they need it and a baked town or quarter, so the suite does not run them).
"""
import json
import shutil
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import vorlagen
from teilen import LEER, teilen

ROOT = Path(__file__).resolve().parents[3]


def arg(name, default):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def glb(p):
    b = p.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20:20 + n])


def kleiner(ziel):
    """of a vehicle's model what the game reads"""
    j = glb(ziel / "model.glb")
    if "meshes" not in j or not ((ziel / "fertig.cell").exists() or (ziel / "fertig.bin").exists()):
        return
    # ((L2) the textures lose the sizes the game does not take with all the others' at the end: teilen.py)
    neu = {k: j[k] for k in ("asset", "materials", "textures", "samplers", "extensionsUsed") if k in j}
    neu["images"] = [{"bufferView": 0, "mimeType": "image/png", "name": i.get("name", "")} for i in j["images"]]
    neu["bufferViews"] = [{"buffer": 0, "byteOffset": 0, "byteLength": len(LEER)}]
    neu["buffers"] = [{"byteLength": len(LEER)}]
    t = json.dumps(neu, separators=(",", ":")).encode()
    t += b" " * (-len(t) % 4)
    b = LEER + bytes(-len(LEER) % 4)
    (ziel / "model.glb").write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(b)) + struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(b), b"BIN\0") + b)
    if (ziel / "tex").exists():
        shutil.rmtree(ziel / "tex")


def link(aus):
    for t in (("win", "release/win") if sys.platform == "win32" else ("linux", "release/linux")):
        ziel = ROOT / "build" / t
        if not ziel.exists():
            continue
        n = ziel / "game2-munster"
        if n.exists() or n.is_symlink():
            continue
        if sys.platform == "win32":
            subprocess.run(["cmd", "/c", "mklink", "/J", str(n), str(aus.resolve())], check=True, capture_output=True)
        else:
            n.symlink_to(aus.resolve(), target_is_directory=True)
        print(f"  {n.relative_to(ROOT)} -> {aus}")


def skripte(nur, aus, spiel):
    """the window scripts of tests/munster -> how many failed"""
    welt = ROOT / arg("--welt", "build/game2-stadt")
    schlecht = 0
    for s in sorted((ROOT / "apps/game2/tests/munster").glob("*.uis")):
        if nur and s.stem not in nur:
            continue
        r = subprocess.run([spiel, "--script", s, "--welt", welt, "--munster", aus], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
        fehler = [z for z in (r.stdout + r.stderr).splitlines() if "FAIL" in z]
        schlecht += bool(r.returncode or fehler)
        print(f"{s.stem}: {'ok' if not r.returncode and not fehler else 'FAILED'}", *fehler, sep="\n  ", flush=True)
    return schlecht


def netze(zeilen, nur, aus, spiel, namen):
    """(L2) the vehicles' fertig.bin of a bake from before made into fertig.cell (game2 --modell-fertig reads the fertig.bin when
    the glTF has no meshes any more)"""
    vorher = nachher = 0
    for zeile in zeilen:
        w = zeile.split()
        if len(w) < 2 or w[0].startswith("#") or nur and not w[0].startswith(tuple(nur)):
            continue
        ziel = aus / w[0]
        alt = ziel / "fertig.bin"
        if f"{w[0].removesuffix('_wrack1').removesuffix('_wrack2')}_wrack1" not in namen or not alt.exists():
            continue
        vorher += alt.stat().st_size
        r = subprocess.run([spiel, "--modell-fertig", w[0], "--munster", aus], check=True, capture_output=True, text=True, encoding="utf-8", errors="replace")
        for z in r.stdout.splitlines():
            if "nicht in der vollen Stufe" in z:
                print(" ", z)
        alt.unlink()
        nachher += (ziel / "fertig.cell").stat().st_size
        print(f"{w[0]}: {(ziel / 'fertig.cell').stat().st_size / 1e6:.1f} MB", flush=True)
    print(f"fertig.bin {vorher / 1e6:.1f} MB -> fertig.cell {nachher / 1e6:.1f} MB", flush=True)


def main():
    aus = ROOT / arg("--aus", "build/game2-munster")
    tex = arg("--tex", "1024")
    exe = ROOT / arg("--modeltool", "build/release/win/modeltool.exe")
    spiel = ROOT / arg("--spiel", "build/release/win/game2.exe")
    schalter = ("--gemeinsam", "--neu", "--nur-kleiner", "--netze", "--link", "--skripte")
    # (a switch it does not know, --help too, bakes nothing)
    fremd = [a for a in sys.argv[1:] if a.startswith("--") and a not in (*schalter, "--aus", "--tex", "--modeltool", "--spiel", "--welt", "--vorlagen", "--jobs", "--liste")]
    if fremd:
        raise SystemExit(__doc__ if fremd[0] == "--help" else f"unknown switch: {' '.join(fremd)} (--help)")
    nur = [a for k, a in enumerate(sys.argv[1:]) if not a.startswith("--") and not (sys.argv[k].startswith("--") and sys.argv[k] not in schalter)]
    if "--skripte" in sys.argv:
        raise SystemExit(skripte(nur, aus, spiel))
    aus.mkdir(parents=True, exist_ok=True)
    if "--link" in sys.argv:
        return link(aus)
    zeilen = (ROOT / "apps/game2/content/modelle_munster.txt").read_text(encoding="utf-8").splitlines()
    namen = {z.split()[0] for z in zeilen if len(z.split()) > 1}
    # (the ground first: game2 --modell-fertig finds the training area by it, and a bake into an empty folder stopped at the first vehicle)
    zeilen.sort(key=lambda z: not z.startswith("munster_boden "))
    if "--netze" in sys.argv:
        return netze(zeilen, nur, aus, spiel, namen)

    def eins(w):
        fahrzeug = f"{w[0].removesuffix('_wrack1').removesuffix('_wrack2')}_wrack1" in namen
        # (tex=N on its line: the size of this model's textures instead of --tex; the player's weapons take small ones)
        eigen = [p.removeprefix("tex=") for p in w[2:] if p.startswith("tex=")]
        name, script, parameter = w[0], ROOT / "apps/game2/content" / w[1], [x for p in w[2:] if not p.startswith("tex=") for x in ("--param", p)]
        ziel = aus / name
        if "--neu" in sys.argv and (ziel / "model.glb").exists():
            return
        if "--nur-kleiner" not in sys.argv:
            with tempfile.TemporaryDirectory(dir=ROOT / "build") as t:
                d = Path(t) / name
                # (a model made elsewhere where content/vorlagen_munster.txt names one and its files are there, else its script)
                if not vorlagen.machen(name, d / "model.glb", exe):
                    if w[1] == "-":
                        print(f"{name}: ausgelassen (seine Vorlage fehlt)", flush=True)
                        return
                    subprocess.run([exe, script, "--out", d, "--no-images", "--no-tex", "--force", "--tex", eigen[0] if eigen else tex, *(["--gemeinsam"] if "--gemeinsam" in sys.argv else []), *parameter], check=True, stdout=subprocess.DEVNULL)
                    vorlagen.einkleiden(name, d / "model.glb", exe)
                subprocess.run([exe, "--glb-bilder", d / "bilder", "--glb", d / "model.glb", "--bc7", "normal"], check=True, stdout=subprocess.DEVNULL)
                if ziel.exists():
                    shutil.rmtree(ziel)
                shutil.copytree(d, ziel)
        # (and a weapon made of J4FF's model: content/waffen/vorlage.jfs)
        vorlage = name.startswith("munster_waffe_") and any(m["name"].startswith("vorlage_") for m in glb(ziel / "model.glb")["materials"])
        if (fahrzeug or vorlage) and "meshes" in glb(ziel / "model.glb"):
            subprocess.run([spiel, "--modell-fertig", name, "--munster", aus], check=True, stdout=subprocess.DEVNULL)
            (ziel / "fertig.bin").unlink(missing_ok=True)
            kleiner(ziel)
        # (its far pictures from the glTF's own pictures: not once these are gone, teilen.py)
        if name.startswith(("munster_kiefer", "munster_birke", "munster_wacholder")) and not ((ziel / "fern.bin").exists() and "--nur-kleiner" in sys.argv):
            subprocess.run([spiel, "--modell-fertig", name, "--munster", aus], check=True, stdout=subprocess.DEVNULL)
        # (the pictures lie in the glTF and as textures besides)
        if (ziel / "tex").exists():
            shutil.rmtree(ziel / "tex")
        print(f"{name}: {sum(p.stat().st_size for p in ziel.rglob('*') if p.is_file()) / 1e6:.1f} MB", flush=True)

    genau = set(Path(arg("--liste", "")).read_text(encoding="utf-8").split()) if "--liste" in sys.argv else None
    auftraege = [w for w in (z.split() for z in zeilen) if len(w) > 1 and not w[0].startswith("#") and (not nur or w[0].startswith(tuple(nur))) and (genau is None or w[0] in genau)]
    # ((L3, B14) the ground alone before all others, then --jobs models beside each other: each has a folder of its own)
    n = 1 if auftraege and auftraege[0][0] == "munster_boden" else 0
    for w in auftraege[:n]:
        eins(w)
    with ThreadPoolExecutor(max(1, int(arg("--jobs", "1")))) as gruppe:
        for _ in gruppe.map(eins, auftraege[n:]):
            pass
    teilen(aus, exe, munster=True)
    print(f"{aus}: {sum(p.stat().st_size for p in aus.rglob('*') if p.is_file()) / 1e9:.2f} GB", flush=True)
    link(aus)


main()
