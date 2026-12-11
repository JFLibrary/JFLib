#!/usr/bin/env python3
"""welt.py -- bake game 2's world (docs/GAME2.md, wave 4a): everything the game reads from disk, made by modeltool from the
content's JFScript; generated, not checked in (decided in wave 3a: the baked market alone is about 400 MB).

  python apps/game2/tools/welt.py                 build modeltool if it is missing, bake into build/game2-welt
  python apps/game2/tools/welt.py --out DIR       another folder (the game: game2 --welt DIR)
  python apps/game2/tools/welt.py --tex 512       smaller textures (default 1024), --bc7 schnell|normal|aus (default normal)
  python apps/game2/tools/welt.py --release       modeltool's release build (build/release/<t>/modeltool; about 3 times faster)
  python apps/game2/tools/welt.py --neu           bake again even when nothing changed
  python apps/game2/tools/welt.py --link          only the link build/<target>/game2-welt to the bake (python3 in WSL
                                                  for the Linux build's: build/linux/game2-welt)
  python apps/game2/tools/welt.py --stadt         (before wave 5, S22) the whole town and the hamlet as one world instead of
                                                  the market quarter, into build/game2-stadt, linked as build/<target>/
                                                  game2-stadt: the game's world in its window (S31; the tests keep the
                                                  quarter); --nur "I,K;I,K" only these cells.  (S31) The town's cells are
                                                  baked with their static parts merged by material in squares of 16 m
                                                  (modeltool --zusammen 16; the shop door's leaves, which the game turns,
                                                  kept: --einzeln with their box from content/spiel/orte.jfs) and with
                                                  levels of detail (modeltool --stufen), the side faces of the ground
                                                  where cells meet out of the collision (--grenzen-offen); the quarter
                                                  merged and with open borders too, but without levels unless --stufen
                                                  (with them its meshes outgrow what WSL's device binds as one storage
                                                  buffer: game2 --check failed in bild there); --zusammen B another
                                                  square, --zusammen 0 and --ohne-stufen the parts and meshes as before
                                                  S31
  python apps/game2/tools/welt.py --modeltool EXE another modeltool (a copy: the town bakes for hours)

First it runs apps/game2/content/spiel/lage.jfs: the style sample and the town hall built as the town builds them
(content/stadt/stadt_bau.jfs on GameCAD's plan, content/stadt/citymap.jfs), their anchors unrounded, the workshop's frame
from the shop door's anchor, checked against content/spiel/orte.jfs; it stops with the lines that belong into orte.jfs
when the town has moved.  (The cells' bake prints no script output, so the anchors come from this run.)

What it makes (the game finds game2-welt in its own folder, apps/game2/src/welt.rs: the tool links build/win/game2-welt,
or build/linux/game2-welt under Linux, to the bake in build/game2-welt; a junction on Windows, a symbolic link elsewhere):

  welt/          the market quarter of town 2 (apps/game2/content/stadt/markt.jfs: the market of GameCAD's plan with its
                 houses, the town hall, the style sample at its corner, the ground of the four cells it touches) in cells
                 of 128 m: world.pack, cells/X_Z.cell, tex/NAME.ktx2 (modeltool --zellen; BC7 at img_dds' level normal)
  werkstatt/     the workshop's furniture (apps/game2/content/spiel/werkstatt.jfs) as model.glb with its textures
  figur/         the style sample's figure in its rest pose with its skin (figur.jfs --param pose=ruhe)
  auto/          the style sample's car (auto.jfs)
  welt.txt       what was baked: the cells' checksum, the size and SHA-256 of each glb, the town's anchors as lage.jfs
                 printed them ("anker NAME x y z gier G": game2 --check welt compares them with orte.jfs), the stamp of
                 the inputs

The bake is deterministic (modeltool runs JFScript with software floats; the cells' bytes are the same on every run and
system: "zellen checksum=" in welt.txt).  It takes about 5 minutes with a development build of modeltool (the market's
script 3 of them, the textures' BC7 1), 2 with a release build (town 2's market, 09.12.2026: 6 minutes with a release build).  Nothing changed since the last bake (the content's files,
modeltool's program, the options): it says so and stops.

--stadt (before wave 5, S22): welt/ holds every cell of the town and of the hamlet Erlenried (the 72 cells of
content/stadt/stadt_zellen.py's list, rows from north to south, west to east), one run of modeltool per cell into one
world.pack: content/welt/zelle.jfs builds what the cell owns as stadt.jfs builds it (a house by the middle of its front,
its ground, its courtyards, trees, furniture, rails), --eine-zelle puts all of it into that cell (cut by the parts' centres,
the courtyards and rear walls that reach into the next cell were lost: no other run builds them), --umgebung
content/welt/umgebung.jfs gives the neighbours' ground for the collision's edges at the borders, --anhaengen adds the cell
to the world (materials and textures found by their content; a texture the world has by its source is not encoded again:
quellen.txt).  "zellen checksum=" is then BLAKE2b (64 bits) over every file of welt/ (paths sorted).  The workshop, the figure, the car
and the anchors (lage.jfs) are the quarter's.  The market's four cells are the town's then (all of their houses, not only
those on the market)."""
import hashlib
import re
import shutil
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


def run(args, log, quiet=False):
    t0 = time.time()
    r = subprocess.run([str(a) for a in args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
    out = r.stdout + (r.stderr if r.returncode != 0 else "")
    log.append(f"$ {' '.join(str(a) for a in args)}\n{out}")
    if r.returncode != 0:
        sys.stdout.write(out)
        raise SystemExit(f"failed ({r.returncode}): {' '.join(str(a) for a in args)}")
    if not quiet:
        print(f"  {Path(str(args[1])).name}: {time.time() - t0:.0f} s", flush=True)
    return out


def town_cells():
    """the cells of the town and its hamlets as content/stadt/stadt_zellen.py lists them: (name, i, k), rows from north to
    south, west to east"""
    sys.path.insert(0, str(CONTENT / "stadt"))
    import stadt_zellen  # noqa: E402 (the town's own list)
    cells = []
    for name, (i0, k0, i1, k1) in stadt_zellen.blocks():
        for k in range(k0, k1 + 1):
            for i in range(i0, i1 + 1):
                cells.append((name, i, k))
    return cells


def hash_dir(folder):
    """BLAKE2b (64 bits) over every file of a folder: its path (relative, '/', with its length) and bytes, paths sorted ->
    (hex, files, bytes)"""
    h = hashlib.blake2b(digest_size=8)
    n = size = 0
    for f in sorted(p.relative_to(folder).as_posix() for p in folder.rglob("*") if p.is_file()):
        b = (folder / f).read_bytes()
        h.update(len(f).to_bytes(4, "little") + f.encode() + len(b).to_bytes(8, "little"))
        h.update(b)
        n += 1
        size += len(b)
    return h.hexdigest(), n, size


def door_box():
    """(S31) the box of the shop door's leaves in the town [x0, y0, z0, x1, y1, z1], grown by 1 cm: the game finds the leaves'
    parts in it and turns them (src/szene.rs), so a merge keeps their instances (modeltool --einzeln).  From
    content/spiel/orte.jfs: the workshop's ursprung and dreh and its door's box in the house's frame, turned as game2_core's
    orte.rs does (town = ursprung + the house turned dreh degrees about +y)"""
    import math
    text = (CONTENT / "spiel" / "orte.jfs").read_text(encoding="utf-8")
    w = text[text.index("let werkstatt = {"):]
    nums = lambda m: [float(x) for x in m.group(1).split(",")]
    u = nums(re.search(r"ursprung:\s*\[([^\]]*)\]", w))
    d = float(re.search(r"dreh:\s*(-?[\d.]+)", w).group(1))
    t = w[w.index("tuer: {"):]
    b = nums(re.search(r"box:\s*\[([^\]]*)\]", t))
    c, s = math.cos(math.radians(d)), math.sin(math.radians(d))
    pts = []
    for i in range(8):
        x, y, z = b[3] if i & 1 else b[0], b[4] if i & 2 else b[1], b[5] if i & 4 else b[2]
        pts.append((u[0] + c * x + s * z, u[1] + y, u[2] - s * x + c * z))
    lo = [min(p[k] for p in pts) - 0.01 for k in range(3)]
    hi = [max(p[k] for p in pts) + 0.01 for k in range(3)]
    return ",".join(f"{v:.4f}" for v in lo + hi)


def bake_town(modeltool, out, tex, bc7, log, only=None, stufen=False, zusammen=0):
    """the whole town into out/welt, a run of modeltool per cell (see the module's text) -> the "zellen checksum=" line"""
    welt = out / "welt"
    cells = [c for c in town_cells() if only is None or (c[1], c[2]) in only]
    t_all = time.time()
    rows = []
    for n, (name, i, k) in enumerate(cells):
        t0 = time.time()
        args = [modeltool, CONTENT / "welt" / "zelle.jfs", "--param", f"i={i}", "--param", f"k={k}", "--zellen", welt, "--anhaengen",
                "--eine-zelle", f"{i},{k}", "--umgebung", CONTENT / "welt" / "umgebung.jfs", "--tex", tex, "--bc7", bc7, "--grenzen-offen"] + (["--stufen"] if stufen else []) + \
               (["--zusammen", str(zusammen), "--einzeln", door_box()] if zusammen else [])
        o = run(args, log, quiet=True)
        m = re.search(rf"Zelle +{i} +{k}: +(\d+) Instanzen, +(\d+) Dreiecke, Kollision +\d+, +([\d.]+) MB", o)
        # ((S31) the merged parts, the levels' triangles, the collision's edges on the cell's border)
        zs = re.search(r"zusammengefasst: (\d+) Teile", o)
        st = re.search(r"Stufen der Zelle +-?\d+ +-?\d+: ([\d, ]+) Dreiecke je Stufe", o)
        ka = re.search(r"Kanten der Kollision auf den Grenzen der Zellen: (\d+) aktiv von (\d+)(?:; Kanten des Bodens darunter: (\d+) aktiv von (\d+))?", o)
        a = re.search(r"angehängt: .*?Texturen \((\d+) gleich, (\d+) neu\)", o)
        kn = re.search(r"(\d+) Texturen hatte die Welt schon", o)
        row = (name, i, k, int(m.group(1)) if m else 0, int(m.group(2)) if m else 0, float(m.group(3)) if m else 0.0,
               int(a.group(2)) if a else -1, int(kn.group(1)) if kn else 0, time.time() - t0,
               int(zs.group(1)) if zs else 0, st.group(1).replace(" ", "") if st else "-",
               tuple(int(g) if g else 0 for g in ka.groups()) if ka else (0, 0, 0, 0))
        rows.append(row)
        print(f"  {n + 1}/{len(cells)} {name} {i},{k}: {row[3]} Instanzen, {row[4]} Dreiecke, {row[5]:.2f} MB, Texturen neu {row[6]}, "
              f"nach der Quelle {row[7]}; {row[8]:.0f} s" + (f"; {row[9]} Teile zusammengefasst" if row[9] else "") +
              (f"; Stufen {row[10]}" if st else "") + f"; Kanten an der Grenze {row[11][0]} aktiv von {row[11][1]}, des Bodens {row[11][2]} von {row[11][3]}",
              flush=True)
    summe, files, size = hash_dir(welt)
    tex_mb = sum(p.stat().st_size for p in (welt / "tex").glob("*.ktx2")) / 1e6
    cell_mb = sum(p.stat().st_size for p in (welt / "cells").glob("*")) / 1e6
    ka, kn = sum(r[11][0] for r in rows), sum(r[11][1] for r in rows)
    ba, bn = sum(r[11][2] for r in rows), sum(r[11][3] for r in rows)
    print(f"  die Stadt: {len(rows)} Zellen, {sum(r[3] for r in rows)} Instanzen, {sum(r[4] for r in rows)} Dreiecke; Zellen {cell_mb:.1f} MB, "
          f"Texturen {tex_mb:.1f} MB ({len(list((welt / 'tex').glob('*.ktx2')))}), {files} Dateien, {size / 1e6:.1f} MB; {time.time() - t_all:.0f} s; "
          f"Kanten der Kollision an den Grenzen der Zellen {ka} aktiv von {kn} ({100.0 * ka / max(kn, 1):.1f} %), "
          f"des Bodens {ba} von {bn} ({100.0 * ba / max(bn, 1):.1f} %)", flush=True)
    (out / "stadt_zellen.txt").write_text("Zelle\tInstanzen\tDreiecke\tMB\tTexturen neu\tnach der Quelle\tSekunden\tzusammengefasst\tStufen\tKanten aktiv\tKanten\t"
                                          "Boden aktiv\tBoden\n" +
                                          "".join(f"{r[0]} {r[1]},{r[2]}\t{r[3]}\t{r[4]}\t{r[5]:.2f}\t{r[6]}\t{r[7]}\t{r[8]:.0f}\t{r[9]}\t{r[10]}\t{r[11][0]}\t{r[11][1]}\t{r[11][2]}\t{r[11][3]}\n"
                                                  for r in rows),
                                          encoding="utf-8")
    return f"zellen checksum={summe}"


def stamp(modeltool, options):
    """the inputs of the bake: the town's and the style sample's scripts, the workshop with the places it reads, the
    folder's imports (not the gait, the story, the motion check's script, the driver's probe or the driver's pose
    (fahrer.jfs, the game reads it): the bake does not read them)"""
    h = hashlib.sha256()
    spiel = CONTENT / "spiel"
    for f in sorted(CONTENT.rglob("*")):
        if f.parent == spiel / "geschichte" or f.name in ("gang.jfs", "figur_gang.jfs", "fahrer_probe.jfs", "fahrer.jfs"):
            continue
        if f.is_file() and f.suffix in (".jfs", ".txt"):
            h.update(f.relative_to(ROOT).as_posix().encode())
            h.update(f.read_bytes().replace(b"\r\n", b"\n"))
    st = modeltool.stat()
    h.update(f"{st.st_size} {st.st_mtime_ns}".encode())
    h.update(" ".join(options).encode())
    return h.hexdigest()


def link(out, name="game2-welt"):
    """build/<target>/game2-welt -> the bake (the program's folder is always readable, docs/PERMISSIONS.md); (S31) the whole
    town as build/<target>/game2-stadt (the game's world in its window when it is there)"""
    for t in ([TARGET, "release/" + TARGET]):
        folder = ROOT / "build" / t
        if not folder.exists():
            continue
        dst = folder / name
        if dst.is_symlink() or dst.exists():
            try:
                if dst.resolve() == out.resolve():
                    continue
            except OSError:
                pass
            if dst.is_dir() and not dst.is_symlink():
                subprocess.run(["cmd", "/c", "rmdir", str(dst)], check=False) if sys.platform == "win32" else None
            else:
                dst.unlink()
        if sys.platform == "win32":
            subprocess.run(["cmd", "/c", "mklink", "/J", str(dst), str(out.resolve())], check=True, capture_output=True)
        else:
            dst.symlink_to(out.resolve(), target_is_directory=True)
        print(f"  {dst.relative_to(ROOT)} -> {out}")


def main():
    if "--link" in sys.argv:
        stadt = "--stadt" in sys.argv
        link(Path(arg("--out", ROOT / "build" / ("game2-stadt" if stadt else "game2-welt"))), "game2-stadt" if stadt else "game2-welt")
        return
    release = "--release" in sys.argv
    modeltool = (ROOT / "build" / "release" / TARGET if release else ROOT / "build" / TARGET) / ("modeltool" + EXE)
    # ((before wave 5) --modeltool EXE: another program, e.g. a copy, so that modeltool can be built while the town bakes)
    if arg("--modeltool"):
        modeltool = Path(arg("--modeltool")).resolve()
    if not modeltool.exists():
        cmd = [sys.executable, "-u", "build_rs.py", "app", "modeltool", "--target", TARGET] + (["--release"] if release else [])
        subprocess.run(cmd, cwd=ROOT, check=True)
    stadt = "--stadt" in sys.argv
    out = Path(arg("--out", ROOT / "build" / ("game2-stadt" if stadt else "game2-welt")))
    tex = arg("--tex", "1024")
    bc7 = arg("--bc7", "normal")
    options = [f"tex={tex}", f"bc7={bc7}"]
    only = None
    # ((S31) merged parts, the town's and the quarter's (the tests play in the quarter as the game in the town), and the
    # town's levels of detail; the quarter's only with --stufen: with them its meshes outgrew the mesh pool WSL's device binds
    # (game2 --check, bild).  --zusammen 0 and --ohne-stufen bake as before S31)
    zusammen = int(arg("--zusammen", "16"))
    stufen = ("--ohne-stufen" not in sys.argv) if stadt else ("--stufen" in sys.argv)
    if zusammen:
        options += [f"zusammen={zusammen}"]
    if stufen:
        options += ["stufen"]
    if stadt:
        # (before wave 5) the whole town; --nur "I,K;I,K": only these cells (a trial)
        if arg("--nur"):
            only = [tuple(int(x) for x in z.split(",")) for z in arg("--nur").split(";") if z]
        options += ["stadt"] + ([f"nur={arg('--nur')}"] if only else [])
    st = stamp(modeltool, options)
    manifest = out / "welt.txt"
    if manifest.exists() and "--neu" not in sys.argv:
        for line in manifest.read_text(encoding="utf-8").splitlines():
            if line == f"stempel {st}":
                print(f"{out}: nichts geändert (python apps/game2/tools/welt.py --neu backt neu)")
                link(out, "game2-stadt" if stadt else "game2-welt")
                return
    out.mkdir(parents=True, exist_ok=True)
    log = []
    print(f"die Welt von Spiel 2 nach {out} (modeltool: {modeltool})", flush=True)
    # the workshop's frame in the town: orte.jfs must have it (lage.jfs stops with the lines that belong there)
    lage = run([modeltool, CONTENT / "spiel" / "lage.jfs", "--no-images", "--force", "--out", ROOT / "build" / "game2-lage"], log)
    for l in lage.splitlines():
        if "werkstatt ursprung" in l or "passt" in l:
            print("  " + l.strip())
    # (the cells of an earlier bake go: a moved town has other cells)
    if (out / "welt").exists():
        shutil.rmtree(out / "welt")
    if stadt:
        summe = bake_town(modeltool, out, tex, bc7, log, only, stufen, zusammen)
    else:
        zellen = run([modeltool, CONTENT / "stadt" / "markt.jfs", "--zellen", out / "welt", "--tex", tex, "--bc7", bc7, "--grenzen-offen"] + (["--stufen"] if stufen else []) +
                     (["--zusammen", str(zusammen), "--einzeln", door_box()] if zusammen else []), log)
        summe = next((l.strip() for l in zellen.splitlines() if "zellen checksum=" in l), "zellen checksum=?")
    # the anchors of the town as lage.jfs printed them ("Anker NAME: x y z Gier g", unrounded)
    anker = []
    for l in lage.splitlines():
        m = re.match(r"\s*Anker ([a-z0-9_]+): (\S+) (\S+) (\S+) Gier (\S+)", l)
        if m:
            anker.append(f"anker {m.group(1)} {m.group(2)} {m.group(3)} {m.group(4)} gier {m.group(5)}")
    if not anker:
        raise SystemExit("lage.jfs nannte keine Anker (Anker NAME: x y z Gier g)")
    glbs = []
    for name, script, extra in (("werkstatt", CONTENT / "spiel" / "werkstatt.jfs", []),
                                ("figur", CONTENT / "stilprobe" / "figur.jfs", ["--param", "pose=ruhe"]),
                                ("auto", CONTENT / "stilprobe" / "auto.jfs", [])):
        run([modeltool, script, "--out", out / name, "--no-images", "--force", "--tex", tex] + extra, log)
        glb = out / name / "model.glb"
        data = glb.read_bytes()
        glbs.append(f"{name}/model.glb {len(data)} {hashlib.sha256(data).hexdigest()}")
    lines = [f"# die Welt von Spiel 2, gebacken von apps/game2/tools/welt.py ({' '.join(options)})", summe] + glbs + anker + [f"stempel {st}"]
    manifest.write_text("\n".join(lines) + "\n", encoding="utf-8")
    (out / "welt.log").write_text("\n".join(log), encoding="utf-8")
    print("\n".join(lines[1:]))
    # ((S31) the whole town is the window's world when it is linked as game2-stadt; the tests keep the quarter)
    link(out, "game2-stadt" if stadt else "game2-welt")


if __name__ == "__main__":
    main()
