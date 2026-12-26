"""models made elsewhere (glTF files with their pictures beside them) made into models of the training area: content/vorlagen_munster.txt says
which of modelle_munster.txt's names takes which file, at what size and under which names of materials.  munster.py asks it first for every
model; without the folder of those files (--vorlagen DIR, else the environment's JF_VORLAGEN, else content/vorlagen) a model comes from its own
script as before, so the training area bakes without them too.

    python apps/game2/tools/vorlagen.py NAME ZIEL.glb [--vorlagen DIR] [--modeltool EXE]        one model, to look at (modeltool --szene, a viewer)
    python apps/game2/tools/vorlagen.py --liste [--vorlagen DIR] [--modeltool EXE]              every line: triangles, size, what is missing
    python apps/game2/tools/vorlagen.py --sammeln [--vorlagen DIR] [--modeltool EXE]     content/vorlagen: only what the two lists take of DIR

A line of vorlagen_munster.txt: NAME FILE[,FILE ..] KEY=VALUE ..

    hoch=M          how high it stands over the ground (m): the whole of it scaled evenly
    breit=K         times as wide as that makes it (its trunk and its crown)
    tief=M          moved down by that (its foot into the ground, which is not level)
    dreh=GRAD       turned about y
    stoff:ALT=NEU   a material's name in the game (ALT: the beginning of its name there, * for any); its textures' size and that its cards are
                    not joined go by that name (fuhrpark.rs)
    ton:NEU=R,G,B   times its colour (linear)
    rau:NEU=X       its roughness
    weich:NEU=X     how far its normals point away from the middle of all of that material (0 .. 1): a crown lit as one body, not card by card
    einfach=1       of two triangles in the same place, one for each side, only one, seen from both: what grows on the ground is drawn so
                    (render3d's plants), and the two would fight
    viertel=1       of a picture that holds four things only the quarter its coordinates lie in: as sharp, a fourth of the memory
    kreis=M         only its loose pieces within that many metres of its middle (a clump of a bed)
    dicht=F         only this share of its loose pieces (cards, tufts), each larger by as much: a coarser level of what grows on the ground
    samen=N         which of them stay
    weg=NAME,..     parts left out (the beginning of a part's name)

content/vorlagen_stoffe.txt does the same for the soldiers' cloth and the trees' leaves: their outlines stay their script's, the materials it names take tiles quilted
out of those folders' pictures of uniforms (modeltool --kachel; the lines are explained there).  The tiles are kept in build/vorlagen-kacheln; --sammeln puts them
into content/vorlagen/kacheln, and a folder without the pictures themselves gives those.

What is read is data: nothing of those folders is run, their files are never written to.
"""
import hashlib
import json
import math
import os
import random
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
LISTE = ROOT / "apps/game2/content/vorlagen_munster.txt"
STOFFE = ROOT / "apps/game2/content/vorlagen_stoffe.txt"
KACHELN = ROOT / "build/vorlagen-kacheln"
HIER = ROOT / "apps/game2/content/vorlagen"
BILDER = ("farbe", "normal", "orm")
FORM = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}
TEILE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def ordner():
    a = sys.argv
    d = a[a.index("--vorlagen") + 1] if "--vorlagen" in a else os.environ.get("JF_VORLAGEN")
    return Path(d) if d else HIER


def zeilen():
    """{name: (files, {key: value})}"""
    out = {}
    if not LISTE.exists():
        return out
    for z in LISTE.read_text(encoding="utf-8").splitlines():
        w = z.split()
        if len(w) < 2 or w[0].startswith("#"):
            continue
        out[w[0]] = (w[1].split(","), dict(p.split("=", 1) for p in w[2:]))
    return out


def lesen(p):
    """a .glb -> (its JSON, its binary chunk)"""
    b = p.read_bytes()
    if b[:4] != b"glTF":
        raise SystemExit(f"{p}: no glTF file")
    n = struct.unpack("<I", b[12:16])[0]
    rest = b[20 + n:]
    return json.loads(b[20:20 + n]), rest[8:8 + struct.unpack("<I", rest[:4])[0]] if len(rest) >= 8 else b""


def werte(j, binaer, nr):
    a = j["accessors"][nr]
    v = j["bufferViews"][a["bufferView"]]
    f, g = FORM[a["componentType"]]
    n = TEILE[a["type"]]
    schritt = v.get("byteStride", n * g)
    an = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    if schritt == n * g:
        flach = struct.unpack_from(f"<{a['count'] * n}{f}", binaer, an)
        return list(flach) if n == 1 else [flach[i:i + n] for i in range(0, len(flach), n)]
    return [struct.unpack_from(f"<{n}{f}", binaer, an + i * schritt) for i in range(a["count"])]


def drehen(q, v):
    x, y, z, w = q
    tx, ty, tz = 2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0])
    return (v[0] + w * tx + y * tz - z * ty, v[1] + w * ty + z * tx - x * tz, v[2] + w * tz + x * ty - y * tx)


def normiert(v):
    l = math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    return (v[0] / l, v[1] / l, v[2] / l) if l > 1e-12 else (0.0, 1.0, 0.0)


def teile(p):
    """the parts of a file in the model's frame: [{name, stoff (its JSON), bilder {place: path}, p, n, uv, ix}]"""
    j, binaer = lesen(p)
    out = []

    def pfad(t):
        i = j["images"][j["textures"][t["index"]]["source"]]
        if "uri" not in i or i["uri"].startswith("data:"):
            raise SystemExit(f"{p}: a picture inside the file")
        return (p.parent / i["uri"]).resolve()

    def gehen(k, oben):
        k = j["nodes"][k]
        if "matrix" in k:
            raise SystemExit(f"{p}: {k.get('name')}: a matrix (only translation, rotation, scale)")
        t, q, s = k.get("translation", [0, 0, 0]), k.get("rotation", [0, 0, 0, 1]), k.get("scale", [1, 1, 1])
        kette = [(t, q, s)] + oben
        if "mesh" in k:
            for pr in j["meshes"][k["mesh"]]["primitives"]:
                a = pr["attributes"]
                pos, nor, uv = werte(j, binaer, a["POSITION"]), werte(j, binaer, a["NORMAL"]), werte(j, binaer, a["TEXCOORD_0"])
                ix = werte(j, binaer, pr["indices"]) if "indices" in pr else list(range(len(pos)))
                for t, q, s in kette:
                    pos = [tuple(c + d for c, d in zip(drehen(q, (v[0] * s[0], v[1] * s[1], v[2] * s[2])), t)) for v in pos]
                    nor = [normiert(drehen(q, (v[0] / s[0], v[1] / s[1], v[2] / s[2]))) for v in nor]
                m = j["materials"][pr["material"]]
                b = m.get("pbrMetallicRoughness", {})
                bilder = {n: pfad(t) for n, t in (("farbe", b.get("baseColorTexture")), ("normal", m.get("normalTexture")), ("orm", b.get("metallicRoughnessTexture"))) if t}
                out.append({"name": k.get("name", "teil"), "stoff": m, "bilder": bilder, "ao": "occlusionTexture" in m, "p": pos, "n": nor, "uv": uv, "ix": ix})
        for c in k.get("children", []):
            gehen(c, kette)

    for k in j["scenes"][j.get("scene", 0)]["nodes"]:
        gehen(k, [])
    return out


def stuecke(t):
    """a part's loose pieces: lists of its triangles' numbers (triangles that share a point hang together)"""
    ort, von = {}, []
    nr = [ort.setdefault(tuple(round(c, 5) for c in p), len(ort)) for p in t["p"]]
    von = list(range(len(ort)))

    def oben(a):
        while von[a] != a:
            von[a] = von[von[a]]
            a = von[a]
        return a

    d = [t["ix"][i:i + 3] for i in range(0, len(t["ix"]), 3)]
    for a, b, c in d:
        x = oben(nr[a])
        von[oben(nr[b])] = x
        von[oben(nr[c])] = x
    g = {}
    for k, (a, _, _) in enumerate(d):
        g.setdefault(oben(nr[a]), []).append(k)
    return list(g.values())


def duenner(t, anteil, samen):
    """only a share of a part's loose pieces, each larger about its foot by what its neighbours covered"""
    alle = stuecke(t)
    w = random.Random(samen)
    w.shuffle(alle)
    bleibt = alle[:max(1, round(len(alle) * anteil))]
    gross = math.sqrt(len(alle) / len(bleibt))
    q = {k: [] for k in ("p", "n", "uv", "ix")}
    for s in bleibt:
        ecken = sorted({t["ix"][3 * k + i] for k in s for i in range(3)})
        neu = {e: len(q["p"]) + i for i, e in enumerate(ecken)}
        pts = [t["p"][e] for e in ecken]
        fx, fz = sum(p[0] for p in pts) / len(pts), sum(p[2] for p in pts) / len(pts)
        for e, p in zip(ecken, pts):
            q["p"].append((fx + (p[0] - fx) * gross, p[1], fz + (p[2] - fz) * gross))
            q["n"].append(t["n"][e])
            q["uv"].append(t["uv"][e])
        for k in s:
            q["ix"].extend(neu[t["ix"][3 * k + i]] for i in range(3))
    return {**t, **q}


def einfach(t):
    """a part without the second of two triangles in the same place"""
    da, ix = set(), []
    for i in range(0, len(t["ix"]), 3):
        k = frozenset(tuple(round(c, 5) for c in t["p"][e]) for e in t["ix"][i:i + 3])
        if k not in da:
            da.add(k)
            ix += t["ix"][i:i + 3]
    return ohne_lose({**t, "ix": ix})


def mitte(t, kreis):
    """only a part's loose pieces that stand within `kreis` metres of the middle"""
    bleibt = []
    for s in stuecke(t):
        pts = [t["p"][t["ix"][3 * k + i]] for k in s for i in range(3)]
        if math.hypot(sum(p[0] for p in pts), sum(p[2] for p in pts)) <= kreis * len(pts):
            bleibt += s
    return {**t, "ix": [t["ix"][3 * k + i] for k in sorted(bleibt) for i in range(3)]}


def ohne_lose(t):
    """a part without the points none of its triangles has"""
    nr = {e: i for i, e in enumerate(sorted(set(t["ix"])))}
    return {**t, **{k: [t[k][e] for e in nr] for k in ("p", "n", "uv")}, "ix": [nr[e] for e in t["ix"]]}


def zahlen(s):
    return [float(x) for x in s.split(",")]


def viertel(name, alle, dort, exe):
    """each material's picture made the quarter its coordinates lie in, and these to match (modeltool --kachel --ausschnitt)"""
    for n in {t["stoff"]["name"] for t in alle}:
        teil = [t for t in alle if t["stoff"]["name"] == n]
        eck = {tuple(int(c >= 0.5) for c in u) for t in teil for u in t["uv"] if all(0 <= c <= 1 for c in u)}
        if len(eck) != 1 or any(not 0 <= c <= 1 for t in teil for u in t["uv"] for c in u) or set(teil[0]["bilder"]) != {"farbe"}:
            raise SystemExit(f"{name}: viertel: {n} takes more than a quarter of its picture, or not its colour alone")
        (x, y), p = eck.pop(), teil[0]["bilder"]["farbe"]
        w = {"farbe": p.relative_to(dort.resolve()).as_posix()}
        if p.exists():
            b, h = struct.unpack(">II", p.read_bytes()[16:24])
            w["ausschnitt"] = f"{x * b // 2},{y * h // 2},{b // 2},{h // 2}"
        bild = kachel(f"{p.stem}_{x}{y}", w, dort, exe)
        if bild is None:
            raise SystemExit(f"{name}: {p} is missing")
        for t in teil:
            t["bilder"], t["uv"] = bild, [(2 * u[0] - x, 2 * u[1] - y) for u in t["uv"]]


def bauen(name, eintrag, dort, exe):
    """-> (parts, materials) of a line: in metres, y up, its foot at y = 0"""
    dateien, w = eintrag
    alle = [t for d in dateien for t in teile(dort / d)]
    if "weg" in w:
        alle = [t for t in alle if not t["name"].startswith(tuple(w["weg"].split(",")))]
    if "viertel" in w:
        viertel(name, alle, dort, exe)
    if "einfach" in w:
        alle = [einfach(t) for t in alle]
    if "kreis" in w:
        alle = [ohne_lose(mitte(t, float(w["kreis"]))) for t in alle]
    if "dicht" in w:
        alle = [duenner(t, float(w["dicht"]), int(w.get("samen", 1))) for t in alle]
    oben = max(p[1] for t in alle for p in t["p"])
    k = float(w["hoch"]) / oben if "hoch" in w else 1.0
    b = k * float(w.get("breit", 1.0))
    a = math.radians(float(w.get("dreh", 0.0)))
    c, s, tief = math.cos(a), math.sin(a), float(w.get("tief", 0.0))
    stoffe = {}
    for t in alle:
        t["p"] = [(b * (p[0] * c + p[2] * s), k * p[1] - tief, b * (p[2] * c - p[0] * s)) for p in t["p"]]
        t["n"] = [normiert(((n[0] * c + n[2] * s) / b, n[1] / k, (n[2] * c - n[0] * s) / b)) for n in t["n"]]
        alt = t["stoff"]["name"]
        treffer = sorted((x for x in w if x.startswith("stoff:") and (alt.startswith(x[6:]) or x[6:] == "*")), key=len)
        t["neu"] = w[treffer[-1]] if treffer else alt
        m = json.loads(json.dumps(t["stoff"]))
        q = m.setdefault("pbrMetallicRoughness", {})
        if f"ton:{t['neu']}" in w:
            f = q.get("baseColorFactor", [1, 1, 1, 1])
            q["baseColorFactor"] = [min(1.0, x * y) for x, y in zip(f, zahlen(w[f"ton:{t['neu']}"]))] + [f[3]]
        if f"rau:{t['neu']}" in w:
            q["roughnessFactor"] = float(w[f"rau:{t['neu']}"])
        if f"weich:{t['neu']}" in w:
            f = float(w[f"weich:{t['neu']}"])
            lo, hi = ([g(p[i] for u in alle if u["stoff"]["name"] == alt for p in u["p"]) for i in range(3)] for g in (min, max))
            mi, r = [(a + b) / 2 for a, b in zip(lo, hi)], [max(b - a, 1e-6) / 2 for a, b in zip(lo, hi)]
            # (the middle a third of its height lower: what is on top is lit from above)
            mi[1] -= 0.33 * r[1]
            t["n"] = [normiert([(1 - f) * n[i] + f * d[i] for i in range(3)]) for n, d in ((n, normiert([(p[i] - mi[i]) / r[i] for i in range(3)])) for n, p in zip(t["n"], t["p"]))]
        m["name"] = t["neu"]
        if "einfach" in w:
            m["doubleSided"] = True
        stoffe.setdefault(t["neu"], (m, t["bilder"]))
    return alle, stoffe


def schreiben(ziel, name, alle, stoffe):
    """the model as one .glb with its pictures in it, as modeltool writes them (a part: a node, a mesh)"""
    j = {"asset": {"version": "2.0", "generator": "vorlagen.py"}, "scene": 0, "scenes": [{"name": name, "nodes": []}], "nodes": [], "meshes": [], "materials": [], "textures": [], "images": [],
         "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}], "accessors": [], "bufferViews": []}
    daten = bytearray()

    def sicht(b, **rest):
        daten.extend(bytes(-len(daten) % 16))
        j["bufferViews"].append({"buffer": 0, "byteOffset": len(daten), "byteLength": len(b), **rest})
        daten.extend(b)
        return len(j["bufferViews"]) - 1

    def reihe(v, art, form, **rest):
        n = TEILE[art]
        flach = v if n == 1 else [c for x in v for c in x]
        j["accessors"].append({"bufferView": sicht(struct.pack(f"<{len(flach)}{FORM[form][0]}", *flach)), "componentType": form, "count": len(v), "type": art, **rest})
        return len(j["accessors"]) - 1

    bild, nummer = {}, {}
    for n, (m, bilder) in stoffe.items():
        def tex(ort):
            p = bilder[ort]
            if p not in bild:
                j["images"].append({"name": p.stem, "mimeType": "image/png", "bufferView": sicht(p.read_bytes())})
                j["textures"].append({"sampler": 0, "source": len(j["images"]) - 1})
                bild[p] = len(j["textures"]) - 1
            return {"index": bild[p]}
        q = m["pbrMetallicRoughness"]
        for wo, ort in ((q, "baseColorTexture"), (q, "metallicRoughnessTexture"), (m, "normalTexture"), (m, "occlusionTexture")):
            if ort in wo:
                wo[ort] = {**{k: v for k, v in wo[ort].items() if k != "index"}, **tex({"baseColorTexture": "farbe", "normalTexture": "normal"}.get(ort, "orm"))}
        nummer[n] = len(j["materials"])
        j["materials"].append(m)
    for t in alle:
        lo, hi = [min(p[i] for p in t["p"]) for i in range(3)], [max(p[i] for p in t["p"]) for i in range(3)]
        lo, hi = ([struct.unpack("<f", struct.pack("<f", x))[0] for x in v] for v in (lo, hi))
        pr = {"attributes": {"POSITION": reihe(t["p"], "VEC3", 5126, min=lo, max=hi), "NORMAL": reihe(t["n"], "VEC3", 5126), "TEXCOORD_0": reihe(t["uv"], "VEC2", 5126)},
              "indices": reihe(t["ix"], "SCALAR", 5125), "material": nummer[t["neu"]]}
        j["meshes"].append({"name": t["name"], "primitives": [pr]})
        j["nodes"].append({"name": t["name"], "mesh": len(j["meshes"]) - 1})
        j["scenes"][0]["nodes"].append(len(j["nodes"]) - 1)
    packen(ziel, j, daten)


def packen(ziel, j, daten):
    j["buffers"] = [{"byteLength": len(daten)}]
    text = json.dumps(j, separators=(",", ":"), ensure_ascii=False).encode()
    text += b" " * (-len(text) % 4)
    daten += bytes(-len(daten) % 4)
    ziel.parent.mkdir(parents=True, exist_ok=True)
    ziel.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(daten)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(daten), b"BIN\0") + daten)


def stoffzeilen(name):
    """the tiles ({tile: {key: value}}) and what NAME's materials take of them ({material: (tile, factor)})"""
    kacheln, nimmt = {}, {}
    if STOFFE.exists():
        for z in STOFFE.read_text(encoding="utf-8").splitlines():
            w = z.split()
            if len(w) > 2 and w[0] in ("kachel", "ausschnitt"):
                kacheln[w[1]] = dict(p.split("=", 1) for p in w[2:])
            elif len(w) > 2 and w[0] == "stoff" and name.startswith(w[1]):
                for p in w[2:]:
                    m, k = p.split("=", 1)
                    k, _, f = k.partition("*")
                    f = zahlen(f or "1")
                    nimmt[m] = (k, f if len(f) == 3 else 3 * f)
    return kacheln, nimmt


def fertige(k, w, dort):
    """a tile's pictures where a folder has them made (--sammeln) -> {place: path}, or None"""
    da = {b: dort / "kacheln" / f"{k}_{b}.png" for b in BILDER if b in w}
    return da if all(p.exists() for p in da.values()) else None


def gibt_es(k, w, dort):
    """whether a folder has what a tile is made of, or the tile"""
    return all((dort / w[b]).exists() for b in BILDER if b in w) or fertige(k, w, dort) is not None


def kachel(k, w, dort, exe):
    """a tile's pictures (made once: their name says out of what) -> {place: path}"""
    orte = {b: dort / w[b] for b in BILDER if b in w}
    if not all(p.exists() for p in orte.values()):
        return fertige(k, w, dort)
    # (the first one: raised when --kachel makes something else of the same arguments)
    von = ["2"] + [f"{p.name} {p.stat().st_size} {p.stat().st_mtime_ns}" for p in orte.values()]
    wie = [x for a in ("felder", "ausschnitt", "n", "teile", "ueber", "ton", "samen") if a in w for x in (f"--{a}", w[a])] + [f"--{a}" for a in ("drehen", "kopf") if a in w]
    ziel = KACHELN / f"{k}-{hashlib.sha256(chr(10).join(von + wie).encode()).hexdigest()[:12]}"
    out = {b: Path(f"{ziel}_{b}.png") for b in orte}
    if not all(p.exists() for p in out.values()):
        KACHELN.mkdir(parents=True, exist_ok=True)
        subprocess.run([exe, "--kachel", ziel, *(x for b, p in orte.items() for x in (f"--{b}", p)), *wie], check=True, stdout=subprocess.DEVNULL)
    return out


def einkleiden(name, glb, exe):
    """the soldier `glb` its script has made (report.json beside it) in the cloth of vorlagen_stoffe.txt -> how many of its materials"""
    kacheln, nimmt = stoffzeilen(name)
    dort = ordner()
    nimmt = {m: k for m, k in nimmt.items() if gibt_es(k[0], kacheln[k[0]], dort)}
    if not nimmt:
        return 0
    j, alt = lesen(glb)
    alt = bytearray(alt)
    war = {m["name"]: m.get("tile", [1.0, 1.0]) if "texture" in m else [1.0, 1.0] for m in json.loads((glb.parent / "report.json").read_text(encoding="utf-8"))["materials"]}
    bilder, textur = [], {}

    def tex(p):
        if p not in textur:
            j["textures"].append({"sampler": 0, "source": len(j["images"]) + len(bilder)})
            bilder.append(p)
            textur[p] = len(j["textures"]) - 1
        return {"index": textur[p]}

    for k in ("textures", "images"):
        j.setdefault(k, [])
    j.setdefault("samplers", []) or j["samplers"].append({"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497})
    neu = {}
    for i, m in enumerate(j["materials"]):
        if m["name"] in nimmt:
            k, f = nimmt[m["name"]]
            w, b = kacheln[k], kachel(k, kacheln[k], dort, exe)
            q = m["pbrMetallicRoughness"] = {"baseColorFactor": [*f, 1], "metallicFactor": 0, "roughnessFactor": 1 if "orm" in b else float(w.get("rau", 0.9)), "baseColorTexture": tex(b["farbe"])}
            for o in ("normalTexture", "occlusionTexture"):
                m.pop(o, None)
            if "normal" in b:
                m["normalTexture"] = tex(b["normal"])
            if "orm" in b:
                q["metallicRoughnessTexture"], m["occlusionTexture"] = tex(b["orm"]), tex(b["orm"])
            # (a card takes its picture whole, as it did: only a tile has a size)
            neu[i] = [t * float(w["dichte"]) / float(w["n"]) for t in war[m["name"]]] if "dichte" in w else [1.0, 1.0]
    # ---- the coordinates: they count tiles, and the tile has another size now
    fertig = set()
    for pr in (pr for m in j["meshes"] for pr in m["primitives"] if pr.get("material") in neu):
        nr = pr["attributes"]["TEXCOORD_0"]
        a = j["accessors"][nr]
        v = j["bufferViews"][a["bufferView"]]
        if nr in fertig or a["componentType"] != 5126 or v.get("byteStride", 8) != 8:
            raise SystemExit(f"{name}: coordinates two materials share, or no floats")
        fertig.add(nr)
        an, zahl = v.get("byteOffset", 0) + a.get("byteOffset", 0), 2 * a["count"]
        f = neu[pr["material"]]
        struct.pack_into(f"<{zahl}f", alt, an, *(x * f[i % 2] for i, x in enumerate(struct.unpack_from(f"<{zahl}f", alt, an))))
    # ---- the pictures nothing takes any more go
    for p in bilder:
        j["images"].append({"name": p.stem, "mimeType": "image/png"})
    orte = [(o, t) for m in j["materials"] for o, t in ((m.get("pbrMetallicRoughness", {}), "baseColorTexture"), (m.get("pbrMetallicRoughness", {}), "metallicRoughnessTexture"), (m, "normalTexture"), (m, "occlusionTexture"), (m, "emissiveTexture")) if t in o]
    texe = sorted({o[t]["index"] for o, t in orte})
    bild = sorted({j["textures"][t]["source"] for t in texe})
    erste = len(j["images"]) - len(bilder)
    rohe = {b: bilder[b - erste].read_bytes() if b >= erste else None for b in bild}
    daten, sichten, wohin = bytearray(), [], {}
    bildsicht = {b["bufferView"] for b in j["images"] if "bufferView" in b}

    def sicht(b, rest):
        daten.extend(bytes(-len(daten) % 16))
        sichten.append({**rest, "buffer": 0, "byteOffset": len(daten), "byteLength": len(b)})
        daten.extend(b)
        return len(sichten) - 1

    def alte(i):
        v = j["bufferViews"][i]
        return sicht(alt[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]], v)

    for i in range(len(j["bufferViews"])):
        if i not in bildsicht:
            wohin[i] = alte(i)
    for a in j["accessors"]:
        a["bufferView"] = wohin[a["bufferView"]]
    j["images"] = [{**j["images"][b], "bufferView": sicht(rohe[b], {}) if rohe[b] else alte(j["images"][b]["bufferView"])} for b in bild]
    j["textures"] = [{**j["textures"][t], "source": bild.index(j["textures"][t]["source"])} for t in texe]
    for o, t in orte:
        o[t] = {**o[t], "index": texe.index(o[t]["index"])}
    j["bufferViews"] = sichten
    packen(glb, j, daten)
    return len(neu)


def machen(name, ziel, exe):
    """NAME's model.glb into `ziel` if a line names it and its files are there -> whether"""
    e = zeilen().get(name)
    dort = ordner()
    if e is None or not all((dort / d).exists() for d in e[0]):
        return False
    schreiben(ziel, name, *bauen(name, e, dort, exe))
    return True


def sammeln(exe):
    """content/vorlagen anew: the models vorlagen_munster.txt names with their pictures, the tiles of vorlagen_stoffe.txt"""
    dort = ordner()
    if dort.resolve() == HIER.resolve():
        raise SystemExit("--sammeln: --vorlagen DIR or JF_VORLAGEN names the folder it takes from")
    will = {}
    for name, e in zeilen().items():
        will.update({d: dort / d for d in e[0]})
        for _, bilder in bauen(name, e, dort, exe)[1].values():
            for p in bilder.values():
                eigen = p.parent == KACHELN
                will[f"kacheln/{p.name.rsplit('-', 1)[0]}_{p.stem.rsplit('_', 1)[1]}.png" if eigen else p.relative_to(dort.resolve()).as_posix()] = p
    for k, w in stoffzeilen("")[0].items():
        for b, p in kachel(k, w, dort, exe).items():
            will[f"kacheln/{k}_{b}.png"] = p
    HIER.mkdir(exist_ok=True)
    for p in [p for p in HIER.rglob("*") if p.is_file()]:
        if p.suffix in (".png", ".glb") and p.relative_to(HIER).as_posix() not in will:
            p.unlink()
    for n, p in will.items():
        (HIER / n).parent.mkdir(parents=True, exist_ok=True)
        (HIER / n).write_bytes(p.read_bytes())
    print(f"{HIER}: {len(will)} files, {sum((HIER / n).stat().st_size for n in will) / 1e6:.1f} MB")


def main():
    a = sys.argv
    exe = Path(a[a.index("--modeltool") + 1]).resolve() if "--modeltool" in a else ROOT / "build/release/win/modeltool.exe"
    if "--sammeln" in a:
        return sammeln(exe)
    if "--liste" in sys.argv:
        dort = ordner()
        for n, e in zeilen().items():
            fehlt = [d for d in e[0] if not (dort / d).exists()]
            if fehlt:
                print(f"{n}: fehlt {', '.join(fehlt)}")
                continue
            alle, stoffe = bauen(n, e, dort, exe)
            lo, hi = [min(p[i] for t in alle for p in t["p"]) for i in range(3)], [max(p[i] for t in alle for p in t["p"]) for i in range(3)]
            print(f"{n}: {sum(len(t['ix']) for t in alle) // 3} Dreiecke, x {lo[0]:.2f} .. {hi[0]:.2f}, y {lo[1]:.2f} .. {hi[1]:.2f}, z {lo[2]:.2f} .. {hi[2]:.2f}, {', '.join(stoffe)}")
        return
    a = [x for k, x in enumerate(sys.argv[1:]) if not x.startswith("--") and not sys.argv[k].startswith("--")]
    if len(a) != 2 or not machen(a[0], Path(a[1]), exe):
        raise SystemExit(__doc__ if len(a) != 2 else f"{a[0]}: no line, or its files are not in {ordner()}")


if __name__ == "__main__":
    main()
