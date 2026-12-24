#!/usr/bin/env python3
"""welt.py -- bake game 2's world (docs/GAME2.md, wave 4a): everything the game reads from disk, made by modeltool from the
content's JFScript; generated, not checked in (decided in wave 3a: the baked market alone is about 400 MB).

  python apps/game2/tools/welt.py                 the market quarter (the tests' world) into build/game2-welt
  python apps/game2/tools/welt.py --stadt         the whole town and the hamlet as one world, into build/game2-stadt: the game's
                                                  world in its window (S31; the tests keep the quarter)
  --release            modeltool's release build (build/release/<t>/modeltool; about 3 times faster)
  --out DIR            another folder (the game: game2 --welt DIR)
  --gleichzeitig N     so many runs of modeltool side by side (default: from the cores and the free memory), at a low priority;
                       --zuegig: at the usual one (other work keeps all cores busy and the bake would starve)
  --nur "I,K;I,K"      (with --stadt) only these cells, a trial: into build/game2-auswahl unless --out says otherwise
  --modelle NAME,..    only these models of content/modelle.txt, into a bake that is there (with or without --stadt)
  --neu                everything baked again, whatever the cache has
  --pruefen [N | alle | "I,K;I,K"]   cells of the town (N of them, 3) baked again without the cache and compared with it, nothing
                       written: exit 1 when one differs
  --uebernehmen        the cache of another modeltool taken over although its sources changed, after three cells of it came out
                       the same from this one (a change that cannot change a result: your word for it, the check only helps)
  --vorrat DIR         the cache (build/game2-vorrat); --vorrat-grenze GB what it may take (20)
  --ohne-bau           modeltool as it is (else build_rs.py brings it up to date first); --modeltool EXE another one
  --link               only the link build/<target>/game2-welt (with --stadt game2-stadt) to the bake (python3 in WSL for the Linux
                       build's: build/linux/game2-welt); --ohne-link bakes without it
  --tex 512            smaller textures (default 1024), --bc7 schnell|normal|aus (default normal)
  --zusammen B         the near pieces' static parts merged by material in squares of B metres (16; 0: not at all)
  --fern-texel W,D,B   metres a texel of the far stand-ins: walls, roofs, ground (0.09,0.11,0.2)

What it makes (the game finds game2-welt in its own folder, apps/game2/src/welt.rs: the tool links build/win/game2-welt,
or build/linux/game2-welt under Linux, to the bake in build/game2-welt; a junction on Windows, a symbolic link elsewhere):

  welt/          (foundation round, S35) three worlds of the same parts, each world.pack, cells/X_Z.cell, tex/NAME.ktx2 ((L2) packed with
                 Zstandard), quellen.txt:
                   nah/    everything in full detail, in pieces of 32 m: what the game draws around the player
                   fern/   each block of 128 m as its far stand-in (modeltool --fernteil): what it draws everywhere else
                   koll/   each block's collision (modeltool --kollteil)
                 The quarter is apps/game2/content/stadt/markt.jfs (the market of GameCAD's plan with its houses, the town hall,
                 the style sample at its corner, the ground of the four blocks it touches); the town the 72 blocks of
                 content/stadt/stadt_zellen.py's list, rows from north to south, west to east
  werkstatt/     the workshop's furniture (apps/game2/content/spiel/werkstatt.jfs) as model.glb with its textures, and (S35) these as
                 bilder/N_farbe.ktx2, N_daten.ktx2 (modeltool --glb-bilder): what the game puts on the GPU; so with every model.
                 (L2) The textures lie in texturen/ once each by their content, packed with Zstandard, bilder/liste.txt names them
                 there; the model.glb keeps one texel of each picture (tools/teilen.py)
  figur/         the style sample's figure in its rest pose with its skin (figur.jfs --param pose=ruhe)
  auto/          the style sample's car (auto.jfs)
  modelle/NAME/  (wave 5) every further model of the game, one line each in apps/game2/content/modelle.txt: vehicles, people,
                 the devices on the workshop's bench
  welt.txt       what was baked: the cells' checksum, the size and SHA-256 of each glb, the town's anchors as lage.jfs
                 printed them ("anker NAME x y z gier G": game2 --check welt compares them with orte.jfs), the stamp of
                 the inputs
  stand.txt      what each file of welt/ is, for a running game that watches the world (game2 --beobachten): the hashes of
                 stand_nah.txt, stand_fern.txt, stand_koll.txt, which name the files; written last

apps/game2/content/spiel/lage.jfs runs with every bake: the style sample and the town hall built as the town builds them, their
anchors unrounded, the workshop's frame from the shop door's anchor, checked against content/spiel/orte.jfs; it stops with the
lines that belong into orte.jfs when the town has moved.

(Before wave 5, S33) The bake goes in stages, and each result is kept in the cache under what it depends on (vorrat.py, and
modeltool's README, "Der Vorrat"); so only what can have changed is made again:

  Aufträge   content/welt/planen.jfs reads the plan (citymap.jfs) once for all cells and says per cell what to build (a JSON
             of up to a few 100 KB: its houses with what their neighbours cover, its ground, trees, furniture ...).  The only
             script that reads the plan
  Skript     content/welt/zelle.jfs builds one cell from its order (modeltool --lauf), umgebung.jfs the ground around it from
             another.  They import no plan, so a cell whose order did not change is not built again: a changed house is its own
             cell and the ones it covers a wall of
  Texturen   each generated texture once (modeltool --texturen)
  Zelle      what the script built into a piece of the near world (modeltool --zellteil), Fern and Koll of the two others
  Welt       the pieces put together in the list's order (modeltool --zellen --fuegen): the same bytes as one appending run per
             cell gave before, and nothing in it that no piece has

The bake is deterministic (modeltool runs JFScript with software floats; the cells' bytes are the same on every run and system:
"zellen checksum=" in welt.txt, for the town BLAKE2b (64 bits) over every file of welt/, paths sorted)."""
import hashlib
import json
import math
import os
import random
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

from teilen import ZSTD, teilen

ROOT = Path(__file__).resolve().parents[3]
CONTENT = ROOT / "apps" / "game2" / "content"
EXE = ".exe" if sys.platform == "win32" else ""
TARGET = "win" if sys.platform == "win32" else "linux"
sys.path.insert(0, str(Path(__file__).resolve().parent))
from vorrat import Abbruch, Laeufe, Vorrat, kerne, kurz, nebeneinander, speicher, umbenennen, zahlen, zeilen  # noqa: E402 (beside this file)

# (S35) the worlds of a bake, the side of a near piece (metres)
WELTEN = ("nah", "fern", "koll")
# the blocks of the quarter (content/stadt/markt.jfs)
MARKT = ((-3, -1), (-2, -1), (-3, 0), (-2, 0))
STUECK = 32

# what a run of modeltool takes at most (bytes), by stage, until this machine's own numbers are known (zeiten.txt in the cache)
BRAUCHT = {"skript": 2.0e9, "zelle": 2.5e9, "fern": 1.5e9, "koll": 1.5e9, "textur": 0.5e9, "glb": 1.0e9, "lage": 1.0e9, "auftraege": 0.5e9}


def arg(name, default=None):
    if name in sys.argv:
        i = sys.argv.index(name)
        if i + 1 < len(sys.argv):
            return sys.argv[i + 1]
    return default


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


# ---------------------------------------------------------------- the stages

def druck(out):
    """what a run printed, as lines of an entry of the cache"""
    return "".join(f"druck {l}\n" for l in out.splitlines())


STUFEN = ("skript", "textur", "zelle", "fern", "koll", "bilder", "glb")


def kennungen(exe):
    """the marks of the program's stages (modeltool's build.rs): what their results depend on in its sources"""
    r = subprocess.run([str(exe), "--stufen-kennung"], capture_output=True, text=True, encoding="utf-8")
    z = dict(l.split(" ", 1) for l in r.stdout.splitlines() if " " in l)
    if r.returncode != 0 or not set(STUFEN) <= set(z):
        raise SystemExit(f"{exe}: nennt nicht alle Kennungen seiner Stufen (--stufen-kennung): ein modeltool von vor S35?")
    return {k: z[k] for k in STUFEN}


class Backen:
    """the stages of a bake: each looks into the cache first and runs modeltool when nothing there fits"""

    def __init__(self, modeltool, vorrat, laeufe, tex, bc7, neu, kennung):
        self.exe = modeltool
        self.v = vorrat
        self.l = laeufe
        self.tex = tex
        self.bc7 = bc7
        self.neu = neu
        self.kennung = kennung
        self.zeiten = {}
        self.schloss = threading.Lock()
        self.texturen = {}
        self.gelaufen = {}
        self.gefunden = {}
        # (--uebernehmen) look only, make nothing
        self.nur_finden = False

    # ---- the numbers of earlier bakes: CPU seconds and memory per run, to start the long ones first
    def zeiten_lesen(self):
        f = self.v.ordner / "zeiten.txt"
        if f.exists():
            for l in f.read_text(encoding="utf-8").splitlines():
                n, s, m = l.rsplit(" ", 2)
                self.zeiten[n] = (float(s), float(m))

    def zeiten_schreiben(self):
        t = "".join(f"{n} {s:.2f} {m:.0f}\n" for n, (s, m) in sorted(self.zeiten.items()))
        (self.v.ordner / "zeiten.txt").write_text(t, encoding="utf-8", newline="\n")

    def stufe(self, stufe, lauf, name, machen, rang=None):
        """a stage's result from the cache, or made: machen(folder) -> (the arguments of modeltool, f(output) -> (the entry's
        lines, its files)) -> (its lines, its path without an ending)"""
        if not self.neu:
            z = self.v.finden(stufe, lauf)
            if z is not None:
                with self.schloss:
                    self.gefunden[stufe] = self.gefunden.get(stufe, 0) + 1
                return z
        if self.nur_finden:
            raise Abbruch(f"{name}: nicht im Vorrat")
        d = self.v.arbeit()
        args, fertig = machen(d)
        s, m = self.zeiten.get(name, (0.0, 0.0))
        braucht = m * 1.1 if m else BRAUCHT.get(stufe, 1e9)
        out, sek, cpu, hoch = self.l.lauf([self.exe] + args, rang=s if rang is None else rang, braucht=int(braucht), art=stufe)
        with self.schloss:
            self.gelaufen.setdefault(stufe, []).append((name, sek, cpu))
            # (the CPU's time where the system says it: it does not depend on what else ran)
            self.zeiten[name] = (cpu or sek, hoch or m)
        text, dateien = fertig(out)
        r = self.v.ablegen(stufe, lauf, text, dateien)
        shutil.rmtree(d, ignore_errors=True)
        return r

    def module(self, d):
        """the lines of --gelesen with the files named from the repository"""
        out = []
        for l in (d / "gelesen").read_text(encoding="utf-8").splitlines():
            if l.startswith("modul "):
                p, s = l[6:].rsplit(" ", 1)
                l = f"modul {self.v.rel(p)} {s}"
            out.append(l)
        return "\n".join(out) + "\n"

    def auftraege(self):
        """what each cell builds, from the plan (content/welt/planen.jfs): {name: (its file, its SHA-256)}"""
        script = CONTENT / "welt" / "planen.jfs"
        lauf = kurz("auftraege", self.kennung["skript"], self.v.rel(script))

        def machen(d):
            (d / "daten").mkdir()
            return ([script, "--lauf", "--daten-nach", d / "daten", "--gelesen", d / "gelesen"],
                    lambda out: (self.module(d) + druck(out), {".daten": d / "daten"}))
        _, ort = self.stufe("auftraege", lauf, "auftraege", machen, rang=1e9)
        return {f.stem: (f, hashlib.sha256(f.read_bytes()).hexdigest()) for f in Path(f"{ort}.daten").glob("*.json")}

    def skript(self, script, name, params=(), daten=None, rang=None):
        """a script run on its own -> its lines (geo SHA, textur KEY ..., druck ...) and its path: PATH.geo.  daten: (name, file,
        SHA-256)"""
        lauf = kurz("skript", self.kennung["skript"], self.v.rel(script), *params, *((daten[0], daten[2]) if daten else ()))

        def machen(d):
            a = [script, "--lauf", "--geo", d / "geo", "--gelesen", d / "gelesen"]
            for p in params:
                a += ["--param", p]
            if daten:
                a += ["--daten", f"{daten[0]}={daten[1]}"]
            return a, lambda out: (self.module(d) + druck(out), {".geo": d / "geo"})
        return self.stufe("skript", lauf, name, machen, rang)

    def textur(self, spec):
        """a generated texture, made once whoever asks first -> (its path without an ending, its lines)"""
        with self.schloss:
            f = self.texturen.get(spec)
            erster = f is None
            if erster:
                f = self.texturen[spec] = [threading.Event(), None]
        if not erster:
            f[0].wait()
            if f[1] is None:
                raise Abbruch(self.l.halt or "eine Textur fehlt")
            return f[1]
        try:
            lauf = kurz("textur", self.kennung["textur"], spec, self.tex, self.bc7)

            def machen(d):
                a = ["--texturen", "--tex", self.tex, "--bc7", self.bc7, "--textur", f"{d / 't'}={spec}"]
                return a, lambda out: ((d / "t.txt").read_text(encoding="utf-8"), {f".{k}.ktx2": d / f"t.{k}.ktx2" for k in ("farbe", "normale", "orm")})
            z, ort = self.stufe("textur", lauf, f"textur {spec.split(' ')[1]}", machen, rang=1e6)
            f[1] = (ort, z)
        finally:
            f[0].set()
        return f[1]

    def teil(self, welt, name, geo, umgebung, opt, rang=None, grund=None):
        """what a script built as a piece of one of the worlds (WELTEN) -> its folder, and its textures (paths without an ending).  grund:
        the text of modeltool's --grund (grund_von), the heights of the ground under it"""
        stufe, befehl, maps = {"nah": ("zelle", "--zellteil", ("ausschnitt", "farbe", "normale", "orm")), "fern": ("fern", "--fernteil", ("ausschnitt", "farbe")), "koll": ("koll", "--kollteil", ())}[welt]
        z, ort = geo
        texturen = [(s, self.textur(s)) for s in z.get("textur", [])] if maps else []
        # (a texture counts by its texels and its files, not by how it was made)
        karten = [l for _, (_, t) in texturen for k in maps for l in t[k]]
        lauf = kurz(stufe, self.kennung[stufe], z["geo"][0], umgebung[0]["geo"][0] if umgebung else "-", *opt, *([hashlib.sha256(grund.encode()).hexdigest()] if grund else []), *[s for s, _ in texturen], *karten)

        def machen(d):
            a = [befehl, d / "teil", "--geo", f"{ort}.geo"] + opt
            if maps:
                (d / "texturen").write_text("".join(f"{o}\t{s}\n" for s, (o, _) in texturen), encoding="utf-8", newline="\n")
                a += ["--texturliste", d / "texturen"]
            if umgebung:
                a += ["--geo-umgebung", f"{umgebung[1]}.geo"]
            if grund:
                (d / "grund").write_text(grund, encoding="utf-8", newline="\n")
                a += ["--grund", d / "grund"]
            return a, lambda out: ("teil 1\n", {".teil": d / "teil"})
        _, teil = self.stufe(stufe, lauf, name, machen, rang)
        return Path(f"{teil}.teil"), [t for _, t in texturen]

    def glb(self, name, script, params=()):
        """a script's model as a .glb with its report and textures -> its folder"""
        lauf = kurz("glb", self.kennung["glb"], self.v.rel(script), self.tex, *params)

        def machen(d):
            a = [script, "--out", d / "glb", "--no-images", "--force", "--tex", self.tex, "--gelesen", d / "gelesen"]
            for p in params:
                a += ["--param", p]
            return a, lambda out: (self.module(d), {".glb": d / "glb"})
        d = Path(f"{self.stufe('glb', lauf, f'glb {name}', machen)[1]}.glb")
        # ((S35) its pictures as textures that go onto the GPU as they are)
        glb = d / "model.glb"
        lauf = kurz("bilder", self.kennung["bilder"], hashlib.sha256(glb.read_bytes()).hexdigest(), self.bc7)
        b = self.stufe("bilder", lauf, f"bilder {name}", lambda a: (["--glb-bilder", a / "bilder", "--glb", glb, "--bc7", self.bc7], lambda out: ("bilder 1\n", {".bilder": a / "bilder"})))[1]
        return d, Path(f"{b}.bilder")

    def lage(self):
        """content/spiel/lage.jfs: orte.jfs must have the workshop's frame in the town (it stops with the lines that belong
        there) -> what it printed"""
        script = CONTENT / "spiel" / "lage.jfs"
        lauf = kurz("lage", self.kennung["glb"], self.v.rel(script))

        def machen(d):
            return [script, "--no-images", "--force", "--out", d / "lage", "--gelesen", d / "gelesen"], lambda out: (self.module(d) + druck(out), {})
        return self.stufe("lage", lauf, "lage", machen, rang=1e8)[0]["druck"]


def optionen(zusammen, texel=None):
    """what the bake of a block is told besides the block: {world: options}"""
    tuer = ["--einzeln", door_box()]
    return {"nah": ["--stueck", str(STUECK), "--ohne-kollision"] + (["--zusammen", str(zusammen)] + tuer if zusammen else []),
            "fern": ["--stueck", str(STUECK)] + (["--fern-texel", texel] if texel else []),
            # (the leaves of the shop door are the game's: they are not in its collision)
            "koll": ["--grenzen-offen", "--zusammen", "16"] + tuer}


def grund_von(auftrag):
    """the ground of a cell's order (stadt_planen.jfs: hoehen, and of its special buildings boeden and fein) as modeltool's --grund wants
    it (apps/modeltool/src/grund.rs); None: the order lies on the flat town"""
    a = json.loads(Path(auftrag).read_text(encoding="utf-8"))
    h = a.get("hoehen")
    if not h:
        return None
    z = ["grund 1", "feld " + " ".join(str(h[k]) for k in ("x0", "z0", "step", "nx", "nz", "unit"))]
    z += ["h " + " ".join(map(str, r)) for r in h["rows"]]
    for s in a.get("sonderbauten") or []:
        z += [f"boden {y}" for y in s.get("boeden") or []]
        z += ["fein " + " ".join(map(str, q)) for q in s.get("fein") or []]
    return "\n".join(z) + "\n"


def zelle_backen(b, auftraege, i, k, opt, melden=None):
    """one block of the town through its stages -> {world: (its piece, its textures)}"""
    n, ort = f"{i}_{k}", f"{i},{k}"
    # the long ones first: by their last time, unknown ones by the size of their order
    groesse = auftraege[f"zelle_{n}"][0].stat().st_size / 1e4
    rang = sum(b.zeiten[f"{s} {ort}"][0] if f"{s} {ort}" in b.zeiten else groesse for s in ("skript", "nah", "fern", "koll"))
    w = CONTENT / "welt"
    geo = b.skript(w / "zelle.jfs", f"skript {ort}", (f"i={i}", f"k={k}"), ("zelle",) + auftraege[f"zelle_{n}"], rang + 1000)
    um = b.skript(w / "umgebung.jfs", f"umgebung {ort}", (f"i={i}", f"k={k}"), ("umgebung",) + auftraege[f"umgebung_{n}"], rang + 1000)
    for m in geo[0]["modul"] + um[0]["modul"]:
        # (what makes a cell's key whole: the plan is read by planen.jfs alone)
        if m.rsplit(" ", 1)[0].endswith(("/citymap.jfs", "/stadtplan.jfs", "/stadt_planen.jfs")):
            raise Abbruch(f"{m}: eine Zelle liest den Plan selbst; was sie braucht, gehört in ihren Auftrag (content/stadt/stadt_planen.jfs)")
    grund = grund_von(auftraege[f"zelle_{n}"][0])
    # (the far stand-in first: it takes longest)
    teile = {w: b.teil(w, f"{w} {ort}", geo, um if w == "koll" else None, ["--eine-zelle", ort] + opt[w], rang, None if w == "nah" else grund) for w in ("fern", "koll", "nah")}
    if melden:
        melden(teile)
    return teile


def fuegen(b, teile, welt, stand, summe=False):
    """the pieces into the folder welt (modeltool --fuegen) -> what it said"""
    d = b.v.arbeit()
    liste = []
    for n, (teil, texturen) in enumerate(teile):
        # the piece's list of textures with the files where they lie now (when the piece was baked they may have lain elsewhere)
        wo = {t[karte][0].split(" ")[1]: f"{o}.{karte}.ktx2" for o, t in texturen for karte in ("farbe", "normale", "orm")}
        z = [l.split("\t") for l in (teil / "texturen.txt").read_text(encoding="utf-8").splitlines()]
        # (a stand-in's own textures lie in its piece)
        (d / f"{n}.txt").write_text("".join("\t".join(w[:6] + [str(teil / w[6]) if w[6].startswith("tex/") else wo[w[2]]]) + "\n" for w in z), encoding="utf-8", newline="\n")
        liste.append(f"{teil}\t{d / f'{n}.txt'}\n")
    (d / "liste").write_text("".join(liste), encoding="utf-8", newline="\n")
    # ((L2) the textures packed with Zstandard, as teilen.py packs the models')
    out = b.l.lauf([b.exe, "--zellen", welt, "--fuegen", d / "liste", "--stand", stand, "--ktx2-zstd", ZSTD] + (["--summe"] if summe else []), rang=1e9, art="welt")[0]
    shutil.rmtree(d, ignore_errors=True)
    return out


def bericht(teile, name, i, k):
    """a block's numbers from what its bakes said: (name, i, k, near pieces, instances, triangles, MB, far triangles, its textures' MB,
    the collision's triangles)"""
    nah, fern, koll = ((teile[w][0] / "bericht.txt").read_text(encoding="utf-8") for w in WELTEN)
    # (a floor higher than the one that is seen: kollision.rs)
    for z in koll.splitlines():
        if "ACHTUNG" in z:
            print(f"  Zelle {i},{k}: {z.strip()}")
    z = re.findall(r"Zelle +-?\d+ +-?\d+: +(\d+) Instanzen, +(\d+) Dreiecke, Kollision +\d+, +([\d.]+) MB", nah)
    f = re.search(r"Ferne -?\d+ -?\d+: (\d+) Dreiecke", fern)
    t = re.search(r"Texturen ([\d.]+) MB", fern)
    c = re.search(r"Kollision -?\d+ -?\d+: (\d+) Dreiecke", koll)
    return (name, i, k, len(z), sum(int(x[0]) for x in z), sum(int(x[1]) for x in z), sum(float(x[2]) for x in z), int(f.group(1)) if f else 0, float(t.group(1)) if t else 0.0, int(c.group(1)) if c else 0)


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


# ---------------------------------------------------------------- the cache looked at

def zellen_wahl(zellen, was):
    """the cells --pruefen names: "alle", "I,K;I,K", or that many by chance"""
    if was == "alle":
        return zellen
    if "," in was:
        ks = [tuple(int(x) for x in z.split(",")) for z in was.split(";") if z]
        return [c for c in zellen if (c[1], c[2]) in ks]
    return random.sample(zellen, min(int(was), len(zellen)))


def gleich(alt, neu):
    """whether two pieces are the same: every file but the report, the textures' list without where they lie"""
    dateien = lambda d: {p.relative_to(d).as_posix(): p for p in d.rglob("*") if p.is_file() and p.name not in ("texturen.txt", "bericht.txt")}
    liste = lambda d: [l.split("\t")[:6] for l in (d / "texturen.txt").read_text(encoding="utf-8").splitlines()]
    x, y = dateien(alt), dateien(neu)
    return x.keys() == y.keys() and all(x[n].read_bytes() == y[n].read_bytes() for n in x) and liste(alt) == liste(neu)


def pruefen(b, auftraege, wahl, opt):
    """cells baked again with nothing of the cache and compared with the cache's -> how many differ.  (The cache's come from it, or
    are baked into it first.)"""
    ordner = b.v.ordner / "pruefung"
    shutil.rmtree(ordner, ignore_errors=True)
    v = Vorrat(ordner, ROOT)
    v.oeffnen()
    f = Backen(b.exe, v, b.l, b.tex, b.bc7, True, b.kennung)
    f.zeiten = b.zeiten
    try:
        neue = f.auftraege()

        def eine(c):
            def lauf():
                x, y = zelle_backen(b, auftraege, c[1], c[2], opt), zelle_backen(f, neue, c[1], c[2], opt)
                g = all(gleich(x[w][0], y[w][0]) for w in WELTEN)
                print(f"  {c[0]} {c[1]},{c[2]}: {'wie frisch gebacken' if g else 'VERSCHIEDEN'}", flush=True)
                return g
            return lauf
        return sum(1 for g in nebeneinander(b.l, [eine(c) for c in wahl]) if not g)
    finally:
        v.schliessen()
        shutil.rmtree(ordner, ignore_errors=True)


def uebernehmen(b, opt):
    """--uebernehmen: from now on the marks this cache was made with stand for the program's own, when up to three cells of the
    cache come out of this program, baked from nothing, as they lie there"""
    f = b.v.ordner / "kennung.txt"
    alt = dict(l.split(" ", 1) for l in f.read_text(encoding="utf-8").splitlines()) if f.exists() else {}
    neu = b.kennung
    if not alt or alt == neu:
        print("--uebernehmen: der Vorrat ist schon von diesem modeltool" if alt else "--uebernehmen: hier gibt es noch keinen Vorrat")
        return
    # (the cache's side of the comparison may only find, not bake: it would put this program's results under the old one's marks)
    b.kennung, b.nur_finden = alt, True
    try:
        auftraege = b.auftraege()
        da = []
        for c in town_cells():
            try:
                zelle_backen(b, auftraege, c[1], c[2], opt)
                da.append(c)
            except Abbruch:
                b.texturen.clear()
        if not da:
            raise Abbruch("--uebernehmen: im Vorrat liegt keine ganze Zelle des alten Programms")
        n = pruefen(b, auftraege, random.sample(da, min(3, len(da))), opt)
    finally:
        b.kennung, b.nur_finden = neu, False
        b.texturen.clear()
    if n:
        raise Abbruch(f"--uebernehmen: {n} Zellen kommen anders heraus: der Vorrat bleibt der des alten Programms")
    with open(b.v.ordner / "gleich.txt", "a", encoding="utf-8", newline="\n") as g:
        g.write("".join(f"{k} {neu[k]} {alt[k]}\n" for k in neu if neu[k] != alt[k]))
    print("--uebernehmen: die geprüften Zellen sind gleich, der Vorrat gilt für dieses modeltool")


def kennung_im_vorrat(v, kennung):
    """the program's marks as the cache knows them: gleich.txt says which older ones stand for them (--uebernehmen)"""
    f = v.ordner / "gleich.txt"
    k = dict(kennung)
    if f.exists():
        for l in f.read_text(encoding="utf-8").splitlines():
            s, neu, alt = l.split(" ")
            if k.get(s) == neu:
                k[s] = alt
    return k


# ---------------------------------------------------------------- the bake

def main():
    if not sys.stdout.isatty():
        # (into a file or a pipe: as every other text here, not the system's old code page)
        sys.stdout.reconfigure(encoding="utf-8")
    stadt = "--stadt" in sys.argv
    only = [tuple(int(x) for x in z.split(",")) for z in arg("--nur").split(";") if z] if stadt and arg("--nur") else None
    name = "game2-stadt" if stadt else "game2-welt"
    out = Path(arg("--out", ROOT / "build" / ("game2-auswahl" if only else name))).resolve()
    if "--link" in sys.argv:
        link(out, name)
        return 0
    t0 = time.time()
    release = "--release" in sys.argv
    modeltool = (ROOT / "build" / "release" / TARGET if release else ROOT / "build" / TARGET) / ("modeltool" + EXE)
    # ((before wave 5) --modeltool EXE: another program, e.g. a copy, so that modeltool can be built while the town bakes)
    if arg("--modeltool"):
        modeltool = Path(arg("--modeltool")).resolve()
    elif "--ohne-bau" not in sys.argv or not modeltool.exists():
        # ((S33) always: Cargo knows in seconds whether there is anything to do, and a program older than its sources would bake
        # what they say no more)
        cmd = [sys.executable, "-u", "build_rs.py", "app", "modeltool", "--target", TARGET] + (["--release"] if release else [])
        r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
        if r.returncode != 0:
            raise SystemExit(r.stdout + r.stderr + "\nmodeltool ließ sich nicht bauen (--ohne-bau nimmt das, das da ist)")
    tex, bc7 = arg("--tex", "1024"), arg("--bc7", "normal")
    zusammen = int(arg("--zusammen", "16"))
    texel = arg("--fern-texel")
    namen = [f"tex={tex}", f"bc7={bc7}", f"stueck={STUECK}"] + ([f"zusammen={zusammen}"] if zusammen else []) + ([f"fern={texel}"] if texel else []) + (["stadt"] if stadt else []) + ([f"nur={arg('--nur')}"] if only else [])
    v = Vorrat(arg("--vorrat", ROOT / "build" / "game2-vorrat"), ROOT)
    v.oeffnen()
    # how many side by side: as many as cores, fewer when the memory is short (Laeufe also counts what each takes)
    n = int(arg("--gleichzeitig") or max(1, min(kerne()[0], int(speicher()[0] / 1.5e9))))
    l = Laeufe(max(1, n), ROOT)
    l.leise = "--zuegig" not in sys.argv
    eigene = kennungen(modeltool)
    b = Backen(modeltool, v, l, tex, bc7, "--neu" in sys.argv, kennung_im_vorrat(v, eigene))
    b.zeiten_lesen()
    opt = optionen(zusammen, texel)
    zellen = [c for c in town_cells() if only is None or (c[1], c[2]) in only] if stadt else []
    print(f"die Welt von Spiel 2 nach {out} (modeltool: {v.rel(modeltool)}; bis {l.zugleich} Läufe nebeneinander, {l.platz / 1e9:.0f} GB)", flush=True)
    try:
        if "--uebernehmen" in sys.argv:
            b.kennung = eigene
            uebernehmen(b, optionen(16))
            b.kennung = kennung_im_vorrat(v, eigene)
        (v.ordner / "kennung.txt").write_text("".join(f"{k} {x}\n" for k, x in b.kennung.items()), encoding="utf-8", newline="\n")
        if "--pruefen" in sys.argv:
            was = arg("--pruefen", "3")
            k = pruefen(b, b.auftraege(), zellen_wahl(town_cells(), was if re.fullmatch(r"\d+|alle|-?\d+,-?\d+(;-?\d+,-?\d+)*;?", was) else "3"), optionen(16))
            print(f"der Vorrat: {k} Zellen anders als frisch gebacken" if k else f"der Vorrat: die geprüften Zellen wie frisch gebacken ({time.time() - t0:.0f} s)")
            return 1 if k else 0
        if arg("--modelle"):
            nur_modelle(b, out, [n for n in arg("--modelle").split(",") if n], t0)
            return 0
        geaendert = backen(b, out, stadt, zellen, opt, namen, t0)
    except Abbruch as e:
        print(e)
        return 1
    finally:
        b.zeiten_schreiben()
        (v.ordner / "letzter_lauf.log").write_text("\n".join(l.protokoll), encoding="utf-8")
    # ((S31) the whole town is the window's world when it is linked as game2-stadt; the tests keep the quarter; a choice of cells
    # is no world for the game's folder)
    if "--ohne-link" not in sys.argv and only is None:
        link(out, name)
    return 0 if geaendert is not None else 1


def modelle():
    """(wave 5) content/modelle.txt: "NAME SCRIPT [PARAM=VALUE ...]" a line, # a comment -> [(name, script, params)]"""
    out = []
    for nr, z in enumerate((CONTENT / "modelle.txt").read_text(encoding="utf-8").splitlines(), 1):
        w = z.split("#", 1)[0].split()
        if not w:
            continue
        if len(w) < 2 or not re.fullmatch(r"[a-z0-9_]+", w[0]) or any("=" not in p for p in w[2:]):
            raise Abbruch(f"modelle.txt:{nr}: NAME SKRIPT [PARAM=WERT ...] erwartet")
        if not (CONTENT / w[1]).is_file():
            raise Abbruch(f"modelle.txt:{nr}: {w[1]} fehlt")
        if any(w[0] == n for n, _, _ in out):
            raise Abbruch(f"modelle.txt:{nr}: {w[0]} steht zweimal da")
        out.append((w[0], CONTENT / w[1], tuple(w[2:])))
    return out


def modell_hin(out, n, g, bilder):
    """a baked glTF model into the world -> (its model.glb, whether it is another one than lay there)"""
    data = (g / "model.glb").read_bytes()
    # ((L2) the world's copy lies there without the glb's pictures and with its textures in texturen/ (teilen.py): what it was made
    # of is its stamp, quelle.txt; the PNGs the bake leaves in tex/ are not the game's)
    q = hashlib.sha256(data + b"".join(p.name.encode() + p.read_bytes() for p in sorted(bilder.iterdir()))).hexdigest()
    if (out / n / "model.glb").exists() and (out / n / "quelle.txt").exists() and (out / n / "quelle.txt").read_text(encoding="utf-8").strip() == q:
        return data, False
    shutil.rmtree(out / n, ignore_errors=True)
    shutil.copytree(g, out / n, ignore=shutil.ignore_patterns("tex"))
    shutil.copytree(bilder, out / n / "bilder")
    (out / n / "quelle.txt").write_text(q + "\n", encoding="utf-8", newline="\n")
    return data, True


def nur_modelle(b, out, namen, t0):
    """--modelle: some models of modelle.txt into a bake that is there, everything else of it as it is (welt.txt keeps the
    stamp of the whole bake: the next one compares every file)"""
    alle = {n: (f"modelle/{n}", skript, params) for n, skript, params in modelle()}
    fehlt = [n for n in namen if n not in alle]
    if fehlt or not (out / "welt.txt").exists():
        raise Abbruch(f"--modelle: {', '.join(fehlt)} steht nicht in modelle.txt" if fehlt else f"--modelle: {out} ist keine gebackene Welt")
    glb = [alle[n] for n in namen]
    neu = [n for (n, _, _), (g, bilder) in zip(glb, nebeneinander(b.l, [lambda a=a: b.glb(*a) for a in glb])) if modell_hin(out, n, g, bilder)[1]]
    if neu:
        teilen(out, b.exe)
    print(f"{out}: {', '.join(neu) or 'nichts'} neu in {time.time() - t0:.0f} s")


def backen(b, out, stadt, zellen, opt, namen, t0):
    """the whole bake into out -> whether the world changed"""
    v, l = b.v, b.l
    fertig = []

    def melden(c):
        def f(teil):
            with b.schloss:
                fertig.append(c)
                r = bericht(teil, *c)
                lief = [f"{w} {sek:.0f} s" for s, w in (("skript", "skript"), ("fern", "fern"), ("koll", "koll"), ("zelle", "nah")) for n, sek, _ in b.gelaufen.get(s, []) if n == f"{w} {c[1]},{c[2]}"]
                print(f"  {len(fertig)}/{len(zellen)} {c[0]} {c[1]},{c[2]}: nah {r[4]} Instanzen, {r[5]} Dreiecke, {r[6]:.2f} MB, fern {r[7]} Dreiecke, {r[8]:.1f} MB Textur, Kollision {r[9]}; {', '.join(lief) or 'aus dem Vorrat'}", flush=True)
        return f
    # the glTF models: the folder in the world, the script, its parameters
    glb = [("werkstatt", CONTENT / "spiel" / "werkstatt.jfs", ()), ("figur", CONTENT / "stilprobe" / "figur.jfs", ("pose=ruhe",)), ("auto", CONTENT / "stilprobe" / "auto.jfs", ())]
    glb += [(f"modelle/{n}", skript, params) for n, skript, params in modelle()]
    aufgaben = [b.lage] + [lambda a=a: b.glb(*a) for a in glb]
    if stadt:
        auftraege = nebeneinander(l, [b.auftraege])[0]
        fehlt = [f"{i},{k}" for _, i, k in zellen if f"zelle_{i}_{k}" not in auftraege or f"umgebung_{i}_{k}" not in auftraege]
        if fehlt:
            raise Abbruch(f"content/welt/planen.jfs gab keinen Auftrag für {'; '.join(fehlt)}")
        aufgaben += [lambda c=c: zelle_backen(b, auftraege, c[1], c[2], opt, melden(c)) for c in zellen]
    else:
        # (the quarter is one run: its near pieces at once, its blocks' stand-ins and collision each)
        markt = lambda: b.skript(CONTENT / "stadt" / "markt.jfs", "skript markt")
        aufgaben.append(lambda: {"nah": b.teil("nah", "nah markt", markt(), None, opt["nah"])})
        aufgaben += [lambda i=i, k=k, w=w: {w: b.teil(w, f"{w} markt {i},{k}", markt(), None, ["--eine-zelle", f"{i},{k}", "--ausschnitt"] + opt[w])} for i, k in MARKT for w in ("fern", "koll")]
    ergebnis = nebeneinander(l, aufgaben)
    lage, glbs, teile = ergebnis[0], ergebnis[1:1 + len(glb)], ergebnis[1 + len(glb):]
    for z in lage:
        if "werkstatt ursprung" in z or "passt" in z:
            print("  " + z.strip())
    # the anchors of the town as lage.jfs printed them ("Anker NAME: x y z Gier g", unrounded)
    anker = [f"anker {m.group(1)} {m.group(2)} {m.group(3)} {m.group(4)} gier {m.group(5)}" for m in (re.match(r"\s*Anker ([a-z0-9_]+): (\S+) (\S+) (\S+) Gier (\S+)", z) for z in lage) if m]
    if not anker:
        raise Abbruch("lage.jfs nannte keine Anker (Anker NAME: x y z Gier g)")
    # ---- the world (a welt.txt says that the rest is whole: gone before anything changes, written last).  Always put together, also
    # when the pieces are the ones of last time (the stamp): every file there is compared with what it should be, so one that was
    # changed, lost or left behind since is put right
    stempel = kurz("welt 2", *namen, *[v.rel(t[w][0]) for t in teile for w in WELTEN if w in t], *[v.rel(p) for g in glbs for p in g], *anker)
    manifest = out / "welt.txt"
    dieselbe = manifest.exists() and f"stempel {stempel}" in manifest.read_text(encoding="utf-8").splitlines()
    out.mkdir(parents=True, exist_ok=True)
    manifest.unlink(missing_ok=True)
    # (a world of before S35 in the same folder: its one pack, its cells and textures go)
    for p in [x for x in (out / "welt").glob("*") if x.name not in WELTEN] if (out / "welt").is_dir() else []:
        shutil.rmtree(p) if p.is_dir() else p.unlink()
    staende = []
    for w in WELTEN:
        s = fuegen(b, [t[w] for t in teile if w in t], out / "welt" / w, out / f"stand_{w}.txt")
        print(f"  {w}: " + s.splitlines()[0])
        dieselbe = dieselbe and zahlen(r"(\d+) Dateien geschrieben, \d+ unverändert, (\d+) gelöscht", s) == [0, 0]
        staende.append(f"{w} {hashlib.sha256((out / f'stand_{w}.txt').read_bytes()).hexdigest()}\n")
    neu = out / "stand.txt.neu"
    neu.write_text("welten 1\n" + "".join(staende), encoding="utf-8", newline="\n")
    umbenennen(neu, out / "stand.txt")
    h, files, size = hash_dir(out / "welt")
    summe = f"zellen checksum={h}"
    mb = {f"{w} {d}": sum(p.stat().st_size for p in (out / "welt" / w / d).glob("*")) / 1e6 for w in WELTEN for d in ("cells", "tex")}
    print(f"  {files} Dateien, {size / 1e6:.1f} MB: " + ", ".join(f"{k} {x:.1f}" for k, x in mb.items() if x))
    if stadt:
        rows = [bericht(t, *c) for t, c in zip(teile, zellen)]
        sek = {}
        for st in ("skript", "fern", "koll", "zelle"):
            for n, x, _ in b.gelaufen.get(st, []):
                sek[n.split(" ", 1)[1]] = sek.get(n.split(" ", 1)[1], 0.0) + x
        print(f"  die Stadt: {len(rows)} Blöcke; nah {sum(r[3] for r in rows)} Stücke, {sum(r[4] for r in rows)} Instanzen, {sum(r[5] for r in rows)} Dreiecke; fern {sum(r[7] for r in rows)} Dreiecke; Kollision {sum(r[9] for r in rows)} Dreiecke", flush=True)
        (out / "stadt_zellen.txt").write_text("Block\tStücke\tInstanzen\tDreiecke\tMB\tDreiecke fern\tMB Textur fern\tDreiecke Kollision\tSekunden\n" + "".join(
            f"{r[0]} {r[1]},{r[2]}\t" + "\t".join(f"{x:.2f}" if isinstance(x, float) else str(x) for x in r[3:]) + f"\t{sek.get(f'{r[1]},{r[2]}', 0.0):.0f}\n" for r in rows), encoding="utf-8", newline="\n")
    zeile = []
    for p in (out / "modelle").glob("*"):
        if f"modelle/{p.name}" not in [n for n, _, _ in glb]:
            dieselbe = False
            shutil.rmtree(p)
    if (out / "modelle").is_dir() and not any((out / "modelle").iterdir()):
        (out / "modelle").rmdir()
    for (n, _, _), (g, bilder) in zip(glb, glbs):
        data, neu = modell_hin(out, n, g, bilder)
        dieselbe = dieselbe and not neu
        zeile.append(f"{n}/model.glb {len(data)} {hashlib.sha256(data).hexdigest()}")
    # ((L2) every texture of the models once in texturen/, packed with Zstandard, the glb files without their pictures)
    teilen(out, b.exe)
    lines = [f"# die Welt von Spiel 2, gebacken von apps/game2/tools/welt.py ({' '.join(namen)})", summe] + zeile + anker + [f"stempel {stempel}"]
    neu = out / "welt.txt.neu"
    neu.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    umbenennen(neu, manifest)
    (out / "welt.log").write_text("\n".join(l.protokoll), encoding="utf-8")
    print("\n".join(lines[1:]))
    if dieselbe:
        print(f"{out}: nichts geändert")
    frei = v.aufraeumen(int(float(arg("--vorrat-grenze", "20")) * 1e9))
    was = []
    for st in ("auftraege", "skript", "textur", "fern", "koll", "zelle", "glb", "bilder", "lage"):
        g = b.gelaufen.get(st, [])
        if g or b.gefunden.get(st):
            was.append(f"{st} {len(g)} gelaufen ({sum(x[1] for x in g):.0f} s, CPU {sum(x[2] for x in g):.0f} s), {b.gefunden.get(st, 0)} aus dem Vorrat")
    print(f"gebacken in {time.time() - t0:.0f} s (CPU {l.cpu:.0f} s): {'; '.join(was)}; der Vorrat {v.groesse() / 1e9:.1f} GB" + (f", {frei / 1e9:.1f} GB Altes gelöscht" if frei else ""))
    return not dieselbe


if __name__ == "__main__":
    sys.exit(main())
