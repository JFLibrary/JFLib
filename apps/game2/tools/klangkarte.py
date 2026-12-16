#!/usr/bin/env python3
"""klangkarte.py -- what the town's sound needs of the plan (docs/GAME2.md, "Welle 5: Klang und Werkbank"), derived from GameCAD's
export (apps/game2/content/stadt/citymap.jfs, never edited) into two small files the game has built in:

  python apps/game2/tools/klangkarte.py            writes apps/game2/content/klang/boden.karte and orte.txt
  python apps/game2/tools/klangkarte.py --check    compares them with the plan (exit 1: run it without --check)

boden.karte   what lies under a foot, a hoof, a wheel, a square metre each: "GBK1", x0 z0 (i16), width height (u16), then row by
              row (north to south) runs of one byte: the kind in the upper three bits, the length - 1 in the lower five.
              Kinds: 0 grass and earth, 1 cobbles, 2 paving, 3 gravel, 4 wood, 5 water
orte.txt      the places that sound: one line each, KIND X Z [NAME] (see the file's head)"""
import json
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PLAN = ROOT / "apps/game2/content/stadt/citymap.jfs"
OUT = ROOT / "apps/game2/content/klang"
ART = {"meadow": 0, "garden": 0, "park": 0, "earth": 0, "field": 0, "cemetery": 0, "cobble": 1, "paving": 2, "gravel": 3, "wood": 4, "water": 5}


def plan():
    """the export's `let NAME = VALUE` as Python values"""
    t = PLAN.read_text(encoding="utf-8")
    out = {}
    for m in re.finditer(r"^let (\w+) = (.*?)(?=^let |\Z)", t, re.S | re.M):
        v = "\n".join(z.split("//")[0] if not '"' in z else z for z in m.group(2).splitlines())
        v = re.sub(r'([{,]\s*)([a-z_][a-z_0-9]*):', r'\1"\2":', v)
        v = re.sub(r"\bnil\b", "null", v)
        v = re.sub(r",(\s*[\]}])", r"\1", v)
        out[m.group(1)] = json.loads(v)
    return out


def fuellen(bild, b, h, x0, z0, ringe, art):
    """a region (its rings, even-odd) into the picture: each square metre by its centre"""
    for k in range(h):
        z = z0 + k + 0.5
        xs = []
        for r in ringe:
            for i in range(len(r)):
                (ax, az), (bx, bz) = r[i], r[(i + 1) % len(r)]
                if (az <= z) != (bz <= z):
                    xs.append(ax + (z - az) / (bz - az) * (bx - ax))
        xs.sort()
        for a, c in zip(xs[::2], xs[1::2]):
            i0, i1 = max(0, int(-(-(a - x0 - 0.5) // 1))), min(b, int(-(-(c - x0 - 0.5) // 1)))
            if i1 > i0:
                bild[k * b + i0:k * b + i1] = bytes([art]) * (i1 - i0)


def boden(p):
    i0, k0, i1, k1 = (p["town"]["cells"][n] for n in ("i0", "k0", "i1", "k1"))
    s = int(p["town"]["cell"])
    x0, z0, b, h = i0 * s, k0 * s, (i1 - i0 + 1) * s, (k1 - k0 + 1) * s
    bild = bytearray(b * h)
    for g in p["ground"]:
        zs = [q[1] for r in g["rings"] for q in r]
        if max(zs) <= z0 or min(zs) >= z0 + h:
            continue
        fuellen(bild, b, h, x0, z0, g["rings"], ART[g["surface"]])
    # the small bridges of wood
    for br in p["bridges"]:
        if br["kind"] == "wood":
            (ax, az), (bx, bz) = br["a"], br["b"]
            l = ((bx - ax) ** 2 + (bz - az) ** 2) ** 0.5
            nx, nz = -(bz - az) / l * br["width"] / 2, (bx - ax) / l * br["width"] / 2
            fuellen(bild, b, h, x0, z0, [[(ax + nx, az + nz), (bx + nx, bz + nz), (bx - nx, bz - nz), (ax - nx, az - nz)]], ART["wood"])
        else:
            (ax, az), (bx, bz) = br["a"], br["b"]
            l = ((bx - ax) ** 2 + (bz - az) ** 2) ** 0.5
            nx, nz = -(bz - az) / l * br["width"] / 2, (bx - ax) / l * br["width"] / 2
            fuellen(bild, b, h, x0, z0, [[(ax + nx, az + nz), (bx + nx, bz + nz), (bx - nx, bz - nz), (ax - nx, az - nz)]], ART["cobble"])
    out = bytearray(b"GBK1" + struct.pack("<hhHH", x0, z0, b, h))
    for k in range(h):
        z = bild[k * b:(k + 1) * b]
        i = 0
        while i < b:
            j = i
            while j < b and z[j] == z[i] and j - i < 32:
                j += 1
            out.append(z[i] << 5 | (j - i - 1))
            i = j
    return bytes(out), bild


def orte(p):
    mitte = lambda ring: (sum(q[0] for q in ring) / len(ring), sum(q[1] for q in ring) / len(ring))
    sonder = {s["kind"]: mitte(s["ring"]) for s in p["specials"]}
    z = ["# Was in der Stadt klingt (Spiel 2, Welle 5): erzeugt von apps/game2/tools/klangkarte.py aus dem Plan (citymap.jfs), nicht von",
         "# Hand ändern.  Eine Zeile je Ort: ART X Z [NAME], Meter im Bezug der Stadt."]
    def nenne(art, q, name=""):
        z.append(f"{art} {q[0]:.0f} {q[1]:.0f}{' ' + name if name else ''}")
    # the church's tower stands at the west end of its nave
    k = next(s for s in p["specials"] if s["kind"] == "church")
    nenne("kirche", (min(q[0] for q in k["ring"]) + 6, sonder["church"][1]), k["name"])
    g = next(s for s in p["lanes"] if s["name"] == "Schmiedgasse")
    q = g["points"][len(g["points"]) // 2]
    nenne("schmiede", (q[0], q[1] + 8), "in der Schmiedgasse")
    nenne("muehle", (-17, 102), "das Rad der Kalmemühle am Mühlgraben")
    nenne("schloss", sonder["castle"], "Schloss Hohenkalm")
    nenne("bahnhof", sonder["station"])
    for q in p["railways"][0]["points"]:
        nenne("gleis", q)
    for q in p["points"]:
        if q["kind"] == "fountain":
            nenne("brunnen", q["at"], q["name"])
    for q in p["parcels"]:
        if q["use"] == "inn":
            nenne("gasthaus", mitte(q["ring"]), q["name"])
    r = p["rivers"][0]
    for q, w in zip(r["points"], r["widths"]):
        z.append(f"fluss {q[0]:.0f} {q[1]:.0f} {w:.0f}")
    b = next(x for x in p["bridges"] if x["name"] == "Alte Brücke")
    nenne("bruecke", ((b["a"][0] + b["b"][0]) / 2, (b["a"][1] + b["b"][1]) / 2), b["name"])
    ring = p["waters"][0]["ring"]
    nenne("wehr", ring[0], "der Mühlgraben verlässt den Fluss")
    for s in p["squares"]:
        if s["kind"] == "market":
            nenne("markt", mitte(s["ring"]), s["name"])
    # the trees birds sit in, the edges of the woods
    gesehen = set()
    for t in p["trees"]:
        q = (round(t["at"][0]), round(t["at"][1]))
        if q not in gesehen:
            gesehen.add(q)
            nenne("baum", q)
    return "\n".join(z) + "\n"


def main():
    p = plan()
    b, bild = boden(p)
    o = orte(p)
    ziel = [(OUT / "boden.karte", b), (OUT / "orte.txt", o.encode())]
    if "--check" in sys.argv:
        falsch = [str(f) for f, d in ziel if not f.is_file() or f.read_bytes().replace(b"\r\n", b"\n") != d.replace(b"\r\n", b"\n")]
        if falsch:
            print("klangkarte: not as the plan says:", *falsch)
            return 1
        print("klangkarte: both files as the plan says")
        return 0
    OUT.mkdir(parents=True, exist_ok=True)
    for f, d in ziel:
        f.write_bytes(d)
        print(f"{f.relative_to(ROOT)}: {len(d)} bytes")
    print("square metres by kind:", {a: bild.count(n) for a, n in (("grass", 0), ("cobbles", 1), ("paving", 2), ("gravel", 3), ("wood", 4), ("water", 5))})
    return 0


if __name__ == "__main__":
    sys.exit(main())
