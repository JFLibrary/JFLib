"""(Munster) the soldier carrying a small drone's box before him: content/militaer/kistenhaltung.jfs.  Standing and kneeling, each of the eight
boxes (content/geraet/drohnenkiste_masse.jfs): the upper body as Euler degrees per bone, where the box is before him, and how it lies in the
right hand (the same in both stances), as waffenhaltung.jfs has it for a weapon.  The body, the arms' reach, the joints' ranges and the search
are soldat_posen.py's.

The two small boxes hang by the handles at their sides, the fists round them; the long ones, whose handles are further apart than his arms
reach, lie on both palms.  Both hands are a mirror image of each other.  What the search looks for: the arms reaching without a joint beyond
its range, the box clear of body, head and knee, as low and as close as that goes.

    python apps/game2/tools/kisten_posen.py [--modeltool PATH] [--runden N] [--jobs N] [--nur NAME]     writes the file (a minute or two)
    python apps/game2/tools/kisten_posen.py --pruefen                                                   only modeltool's checks: 0 findings
"""
import json
import pickle
import re
import subprocess
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

import soldat_posen as S
from soldat_posen import np, rot

ZIEL = S.ROOT / "apps/game2/content/militaer/kistenhaltung.jfs"
SKRIPT = "apps/game2/content/militaer/soldat.jfs"
MASSE = S.ROOT / "apps/game2/content/geraet/drohnenkiste_masse.jfs"
# (a handle further out than this is out of his arms' reach)
AM_GRIFF = 0.30
# where the palms lie under a long box: so far to the side, so far in from its edge towards him; its underside over its feet
UNTEN = (0.225, 0.070, 0.012)
HALTUNGEN = ("stehen", "hocken")
# the fingers round a handle of 2 cm: the fist's; under the bottom nearly straight
FINGER = {True: {b: list(v) for b, v in S.FAUST.items()}, False: {b: [x * 0.22 for x in v] for b, v in S.FAUST.items()}}


def kisten():
    """the boxes of the data: name -> length, width, height, a handle's middle"""
    out = {}
    for art, l, b, h, x, y in re.findall(r'\{art: "(\w+)".*?laenge: ([\d.]+), breite: ([\d.]+), hoehe: ([\d.]+),\s*griffe: \[\[([\d.]+), ([\d.]+)', MASSE.read_text(encoding="utf-8")):
        out[art] = tuple(float(v) for v in (l, b, h, x, y))
    return out


KISTEN = kisten()


def koerper():
    """the soldier's body into soldat_posen's place (kept in build/soldat_posen/kisten.pkl until a file is newer)"""
    if S.KOERPER:
        return S.KOERPER[0]
    c = S.ROOT / "apps/game2/content"
    merk = S.ROOT / "build/soldat_posen/kisten.pkl"
    quellen = [c / "militaer/soldat_koerper.jfs", c / "militaer/soldat_masse.jfs", *(c / "vorlagen/soldaten").glob("*.haut"), Path(S.__file__)]
    if merk.exists() and merk.stat().st_mtime > max(q.stat().st_mtime for q in quellen):
        S.KOERPER.append(pickle.loads(merk.read_bytes()))
    else:
        S.KOERPER.append(S.Koerper())
        merk.parent.mkdir(parents=True, exist_ok=True)
        merk.write_bytes(pickle.dumps(S.KOERPER[0]))
    return S.KOERPER[0]


def flaeche(art):
    """points on the box' sides, 3 cm apart (its frame: the middle of its bottom, +z away from him)"""
    l, b, h, gx, _ = KISTEN[art]
    # (without the handles, which stand out at both ends)
    hx, hz = (gx - 0.012, 0.5 * b)
    x, y, z = (np.linspace(a, e, max(2, int((e - a) / 0.03))) for a, e in ((-hx, hx), (UNTEN[2], h), (-hz, hz)))
    # (its feet too: they stand on y 0)
    y = np.concatenate([[0.0], y])
    p = [np.stack(np.meshgrid(x, y, [s * hz], indexing="ij"), -1).reshape(-1, 3) for s in (-1, 1)]
    p += [np.stack(np.meshgrid(x, [v], z, indexing="ij"), -1).reshape(-1, 3) for v in (UNTEN[2], h)]
    p += [np.stack(np.meshgrid([s * hx], y, z, indexing="ij"), -1).reshape(-1, 3) for s in (-1, 1)]
    return np.vstack(p), np.array([hx, 0.5 * (h - UNTEN[2]), hz]), np.array([0.0, 0.5 * (h + UNTEN[2]), 0.0])


# the parameters: name, start, lowest, highest, what a degree (or a metre) of it costs
def parameter(art, haltung):
    l, b, h, gx, gy = KISTEN[art]
    griff = gx < AM_GRIFF
    kniet = haltung == "hocken"
    tief = (0.62 if griff else 0.60) if kniet else (0.98 if griff else 0.96)
    # (kneeling a small box' feet stay over the kneepad, which the search's body lacks)
    return [("hoch", tief, tief - (0.16 if not kniet else 0.015 if griff else 0.10), tief + 0.24, 0.0), ("vor", 0.24, 0.18, 0.40, 0.0), ("beugen", 0.0, -9.0, 8.0, 0.004),
            ("ellbogen", 0.0, -60.0, 60.0, 0.0004), ("nick", 12.0, 4.0, 24.0, 0.002)]


def hand_von(art, griff):
    """where a hand (the left one) lies at the box: the point of the box, the hand's own point there, its turn"""
    l, b, h, gx, gy = KISTEN[art]
    if gx < AM_GRIFF:
        # (the palm to the box, the fingers from outside down round the bar)
        u = rot([1, 0, 0], griff["kipp"]) @ np.array([0.0, -1.0, 0.0])
        n = rot([1, 0, 0], griff["kipp"]) @ rot([0, 1, 0], griff["dreh"]) @ np.array([1.0, 0.0, 0.0])
        return np.array([gx, gy, 0.0]), np.array([0.076, 0.0, -0.036]), u, n
    # (the palm up under the bottom, the fingers ahead and a little in)
    r = rot([0, 1, 0], -griff["dreh"])
    u = r @ rot([1, 0, 0], -griff["kipp"]) @ np.array([0.0, 0.0, 1.0])
    n = r @ rot([1, 0, 0], -griff["kipp"]) @ np.array([0.0, -1.0, 0.0])
    return np.array([UNTEN[0], UNTEN[2], -0.5 * b + UNTEN[1]]), np.array([0.066, 0.0, -0.027]), u, n


def griff_parameter(art):
    if KISTEN[art][3] < AM_GRIFF:
        return [("kipp", -35.0, -75.0, 5.0, 0.0001), ("dreh", 0.0, -25.0, 25.0, 0.0004)]
    return [("kipp", 4.0, -4.0, 14.0, 0.001), ("dreh", 8.0, -20.0, 40.0, 0.0002)]


def versuch(art, haltung, griff, x):
    """the upper body with the box for the parameters x and the hands' turn `griff` -> (cost, pose, what it is made of)"""
    basis, dreh = S.BASIS[haltung]
    pose = {b: list(v) for b, v in basis.items() if not b.startswith(("upperarm", "forearm", "hand", "neck", "head", "clavicle"))}
    # (the body straight ahead: both arms alike)
    pose["pelvis"] = [0, 0, 0]
    for b in ("spine_01", "spine_02", "spine_03"):
        e = pose.get(b, [0, 0, 0])
        pose[b] = [e[0] + x["beugen"] / 3.0, 0, e[2]]
    S.kopf_setzen(pose, dreh, x["nick"], 0.0, 0.0, 0.0, False)
    l, b, h, gx, gy = KISTEN[art]
    # (the pelvis is over the figure's place: where the game puts it)
    w, k = S.welt_lage(pose, dreh)
    becken = np.array([k["pelvis"][0], 0.0, k["pelvis"][2]])
    boden = min((k[b_] + w[b_] @ (np.array(p) - S.KOPF[b_]))[1] for b_, pts in S.AUFLAGE.items() for p in pts)
    o = becken + np.array([0.0, boden + x["hoch"], x["vor"] + 0.5 * b])
    kosten, teile = 0.0, {}
    ort, punkt, u, n = hand_von(art, griff)
    for s in (1, -1):
        m = np.array([s, 1.0, 1.0])
        hand = S.hand_ziel(s, u * m, n * m) @ S.hand_rahmen(s).T
        fehl, aussen, beuge = S.arm_ik(pose, dreh, s, hand, S.hand_rahmen(s) @ punkt, o + ort * m, s * x["ellbogen"])
        kosten += 1.0e6 * fehl ** 2 + 8.0 * aussen ** 2 + 2.0 * max(0.0, beuge - S.ELLBOGEN) ** 2
        teile[f"fehl{s}"], teile[f"aussen{s}"], teile[f"beuge{s}"] = fehl, aussen, beuge
    w, k = S.welt_lage(pose, dreh)
    p, halb, mitte = flaeche(art)
    rein = np.maximum(koerper().tiefe(p + o, w, k) - 0.002, 0.0)
    haut, frei = koerper().gestellt(w, k, o + mitte - halb, o + mitte + halb)
    innen = np.min(halb - np.abs(haut - o - mitte), axis=1) if len(haut) else np.zeros(1)
    nah = np.maximum(innen - (np.minimum(frei, 0.002) if len(haut) else 0.0), 0.0)
    kosten += 2.0e4 * float(np.sum(rein ** 2)) + 3.0e5 * float(rein.max()) ** 2
    kosten += 5.0e3 * float(np.sum(nah ** 2)) + 3.0e5 * float(nah.max(initial=0.0)) ** 2
    teile["rein"], teile["haut"] = float(rein.max()), float(nah.max(initial=0.0))
    # (as low and as close as it goes; the upper arms hang, the elbows beside the body)
    kosten += 80.0 * max(0.0, x["hoch"] - parameter(art, haltung)[0][2]) + 9.0 * (x["vor"] - 0.18)
    kosten += 12.0 * max(0.0, abs(k["forearm_l"][0]) - 0.36) + 6.0 * max(0.0, k["forearm_l"][2] - k["upperarm_l"][2])
    kosten += sum(preis * (x[n_] - start) ** 2 for n_, start, _, _, preis in parameter(art, haltung))
    pose.update(FINGER[gx < AM_GRIFF])
    teile["kiste"] = (w["hand_r"], k["hand_r"], o)
    teile["ort"] = (o - becken - np.array([0.0, boden, 0.0]))
    return kosten, pose, teile


def suchen(art, haltung, griff, runden):
    """the parameters with the least cost (soldat_posen.py: evolution); without `griff` the hands' turn is searched too"""
    ps = parameter(art, haltung)
    alle = ps + (griff_parameter(art) if griff is None else [])
    lo, weit = np.array([p[2] for p in alle]), np.array([p[3] - p[2] for p in alle])

    def als(v):
        return {p[0]: float(c) for p, c in zip(alle, lo + np.clip(v, 0.0, 1.0) * weit)}

    def wert(v):
        x = als(v)
        k = versuch(art, haltung, griff or x, x)[0] + 100.0 * float(np.sum((v - np.clip(v, 0.0, 1.0)) ** 2))
        return k + sum(p[4] * (x[p[0]] - p[1]) ** 2 for p in alle[len(ps):])

    beste = None
    for nr in range(2):
        wuerfel = np.random.default_rng(zlib.crc32(f"kiste {art} {haltung} {nr}".encode()))
        m = (np.array([p[1] for p in alle]) - lo) / weit
        v, k = S.evolution(wert, np.clip(m + 0.15 * nr, 0.05, 0.95), 0.2, runden, wuerfel)
        if beste is None or k < beste[0]:
            beste = (k, als(v))
    x = beste[1]
    g = griff or {p[0]: x[p[0]] for p in alle[len(ps):]}
    return versuch(art, haltung, g, x), x, g


def aufgabe(a):
    """a box' two poses -> its lines of the file, what the search reached"""
    art, runden = a
    griff, z, bericht = None, [f"  {art}: {{"], []
    for h in HALTUNGEN:
        (_, pose, t), x, griff = suchen(art, h, griff, runden)
        oben = {b: v for b, v in S.eulers(pose).items() if not b.startswith(("thigh", "calf", "foot", "toe", "root"))}
        hw, hk, o = t["kiste"]
        if h == "stehen":
            z.append(f"    griff: {{ort: [{', '.join(f'{v:.4f}' for v in hw.T @ (o - hk))}], dreh: [{', '.join(S.zahl(v) for v in S.euler_von(hw.T))}]}},")
        z.append(f"    {h}: {{ort: [{t['ort'][1]:.4f}, {t['ort'][2]:.4f}], pose: {{" + ", ".join(f"{b}: [{', '.join(S.zahl(v) for v in e)}]" for b, e in oben.items()) + "}},")
        bericht.append(f"{art} {h}: " + " ".join(f"{k}={v:.3g}" for k, v in t.items() if k not in ("kiste", "ort")) + "  " + " ".join(f"{k}={v:.3g}" for k, v in x.items()))
    return art, z + ["  },"], bericht


def pruefen(nur):
    """modeltool's checks: the motion into and out of every pose, the fit of each pose with its box -> how many findings"""
    aus = S.ROOT / "build/soldat_posen/pruefung"

    def bericht(param, was, teil):
        out = aus / f"kiste_{param.replace('=', '_')}"
        subprocess.run([str(S.modeltool()), SKRIPT, "--param", param, was, "--no-images", "--out", str(out)], cwd=S.ROOT, capture_output=True)
        return [f"{param}: {f['text']}" for f in json.loads((out / "report.json").read_text(encoding="utf-8"))[teil]["findings"]]

    auftraege = [(f"kiste={a}", "--bewegung", "motion") for a in nur] + [(f"pose=kiste_{a}_{h}", "--pruefen", "fit") for a in nur for h in HALTUNGEN]
    with ThreadPoolExecutor(int(S.argument("--jobs", "4"))) as ex:
        texte = [t for l in ex.map(lambda a: bericht(*a), auftraege) for t in l]
    print("\n".join(texte + [f"{len(texte)} Befunde"]))
    return len(texte)


def main():
    nur = [S.argument("--nur", "")] if "--nur" in sys.argv else list(KISTEN)
    if "--pruefen" in sys.argv:
        sys.exit(1 if pruefen(nur) else 0)
    koerper()
    with ProcessPoolExecutor(max_workers=int(S.argument("--jobs", "4"))) as ex:
        fertig = {}
        for art, z, bericht in ex.map(aufgabe, [(a, int(S.argument("--runden", "50"))) for a in nur]):
            fertig[art] = z
            print("\n".join(bericht), flush=True)
    # (with --nur the others stay as they are)
    alt = dict(re.findall(r"^  (\w+): \{\n(.*?)^  \},\n", ZIEL.read_text(encoding="utf-8"), re.S | re.M)) if ZIEL.exists() else {}
    z = ["// (Munster) Die Kisten der kleinen Drohnen (../geraet/drohnenkiste_masse.jfs) in den Händen des Soldaten, stehend und kniend: der Oberkörper (Euler-Grad je",
         "// Knochen relativ zum Elternknochen wie waffenhaltung.jfs; Beine und Wurzel nimmt das Spiel aus der Haltung); ort: wie hoch der Boden der Kiste über",
         "// seinen Füßen ist und wie weit ihre Mitte vor ihm; griff: ihr Ursprung und ihre Drehung im Bezug des Knochens hand_r, die linke Hand liegt",
         "// spiegelgleich.  Nur Daten: geschrieben von apps/game2/tools/kisten_posen.py, gelesen von game2_core soldat.rs (KISTE), geprüft von",
         "// soldat.jfs --param kiste=NAME und game2 --test drohnenkisten.", "", "let kisten = {"]
    for a in KISTEN:
        z += fertig[a] if a in fertig else ([f"  {a}: {{"] + alt[a].splitlines() + ["  },"] if a in alt else [])
    ZIEL.write_text("\n".join(z + ["}"]) + "\n", encoding="utf-8", newline="\n")
    print(ZIEL)


if __name__ == "__main__":
    main()
