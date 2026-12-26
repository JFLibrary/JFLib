"""(military wave 3) the soldier's hands on his field glasses: content/militaer/glashaltung.jfs.  Standing, kneeling and lying, before the
chest (brust) and at the eyes (augen): the upper body as Euler degrees per bone, and where the glasses sit in the right hand (the same in
every pose), as waffenhaltung.jfs has it for a weapon.  The body, the arms' reach, the joints' ranges and the search are soldat_posen.py's.

Both hands hold the glasses from outside, a mirror image of each other: the palm against the barrel, the fingers over its top.  What the
search looks for: the eyepieces before the eyes, the arms reaching without a joint beyond its range, the glasses clear of face and body,
the elbows close to the body, lying on the ground.

    python apps/game2/tools/glas_posen.py [--modeltool PATH] [--runden N]      writes the file (a few minutes)
    python apps/game2/tools/glas_posen.py --pruefen                            only modeltool's checks: 0 findings
"""
import json
import pickle
import subprocess
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import soldat_posen as S
from soldat_posen import np, rot

ZIEL = S.ROOT / "apps/game2/content/militaer/glashaltung.jfs"
SKRIPT = "apps/game2/content/militaer/soldat.jfs"
# the glasses' own frame (content/geraet/fernglas.jfs): +z ahead, the lowest point at y 0; the axes of the eyepieces, their rubber's end
ACHSE = 0.0284
OKULAR = -0.080
# where a palm lies: outside against the barrel (the left one; the right one is its mirror image)
PALME = np.array([0.0835, 0.022, -0.008])
AUGEN = S.AUGE_R * np.array([0.0, 1.0, 1.0])
SPIEGEL = np.array([-1.0, 1.0, 1.0])
# the fingers: a fist's, opened so far that they lie round a barrel of 7 cm
OFFEN = 0.74
FINGER = {b: [x * OFFEN for x in v] for b, v in S.FAUST.items()}
GLAS = {}


def glas():
    """the glasses' surface, and the soldier's into soldat_posen's place (kept in build/soldat_posen/glas.pkl until a file is newer)"""
    if "form" not in GLAS:
        c = S.ROOT / "apps/game2/content"
        merk = S.ROOT / "build/soldat_posen/glas.pkl"
        quellen = [c / "geraet/fernglas.jfs", c / "geraet/geraet_bau.jfs", c / "militaer/soldat_koerper.jfs", c / "militaer/soldat_masse.jfs", *(c / "vorlagen/soldaten").glob("*.haut"), Path(S.__file__)]
        if merk.exists() and merk.stat().st_mtime > max(q.stat().st_mtime for q in quellen):
            GLAS["form"], koerper = pickle.loads(merk.read_bytes())
            S.KOERPER.append(koerper)
            return GLAS["form"]
        w = S.Waffe.__new__(S.Waffe)
        d = S.ROOT / "apps/game2/content/geraet"
        teile = S.glb_teile(S.gebaut("apps/game2/content/geraet/fernglas.jfs", "fernglas", [d / "fernglas.jfs", d / "geraet_bau.jfs"]))
        p = np.vstack([S.abtasten(pos, tri, None, 0.008)[0] for _, pos, tri, _ in teile])
        w.punkte = p[S.duenn(p, 0.006)]
        w.tiefen = S.Tiefen([(n, pos, tri, None, 0.0) for n, pos, tri, _ in teile if S.geschlossen(tri)], 0.002)
        GLAS["form"] = w
        S.KOERPER.append(S.Koerper())
        merk.write_bytes(pickle.dumps((w, S.KOERPER[0])))
    return GLAS["form"]


# the parameters: name, start, lowest, highest, what a degree (or a metre) of it costs
def parameter(haltung, augen):
    liegt = haltung == "liegen"
    p = [("beugen", 9.0 if liegt else 2.0, 0.0, 18.0 if liegt else 8.0, 0.004), ("ellbogen", 0.0, -70.0, 70.0, 0.0004)]
    if augen:
        p += [("nick", 22.0 if liegt else 2.0, 8.0 if liegt else -6.0, 34.0 if liegt else 8.0, 0.0), ("vor", 0.010, 0.002, 0.030, 0.0), ("hoch", 0.0, -0.004, 0.003, 0.0)]
        if liegt:
            # (the neck forward, the head bent back in it: the eyes come down to where the elbows on the ground can hold the glasses)
            p += [("hals", 8.0, 0.0, 22.0, 0.002)]
    elif liegt:
        p += [("nick", 22.0, 10.0, 34.0, 0.004), ("hoch", -0.13, -0.22, -0.09, 0.0), ("vor", 0.12, 0.04, 0.24, 0.0), ("senken", 10.0, -10.0, 40.0, 0.001)]
    else:
        p += [("nick", 4.0, -2.0, 10.0, 0.004), ("hoch", 1.29, 1.20, 1.38, 0.0), ("vor", 0.27, 0.20, 0.34, 0.0), ("senken", 25.0, 0.0, 50.0, 0.0005)]
    return p


def versuch(haltung, augen, griff, x):
    """the upper body with the glasses for the parameters x and the hands' turn `griff` -> (cost, pose, what it is made of)"""
    basis, dreh = S.BASIS[haltung]
    liegt = haltung == "liegen"
    pose = {b: list(v) for b, v in basis.items() if not b.startswith(("upperarm", "forearm", "hand", "neck", "head", "clavicle"))}
    if not liegt:
        # (the body straight ahead: both arms alike)
        pose["pelvis"] = [0, 0, 0]
        for b in ("spine_01", "spine_02", "spine_03"):
            e = pose.get(b, [0, 0, 0])
            pose[b] = [e[0], 0, e[2]]
    for b in ("spine_01", "spine_02", "spine_03"):
        e = pose.get(b, [0, 0, 0])
        pose[b] = [e[0] + (-1 if liegt else 1) * x["beugen"] / 3.0, e[1], e[2]]
    S.kopf_setzen(pose, dreh, x["nick"], 0.0, 0.0, x.get("hals", 0.0), liegt)
    w, k = S.welt_lage(pose, dreh)
    if augen:
        # (level ahead, whatever the head does; the eyepieces' rubber before the eyes)
        r_w = np.eye(3)
        mitte = k["head"] + w["head"] @ (AUGEN - S.KOPF["head"])
        o = mitte - np.array([0.0, ACHSE - x["hoch"], OKULAR - x["vor"]])
    elif liegt:
        r_w = rot([1, 0, 0], x["senken"])
        o = k["head"] + np.array([0.0, x["hoch"], x["vor"] + 0.08])
    else:
        r_w = rot([1, 0, 0], x["senken"])
        o = k["spine_03"] + w["spine_03"] @ (np.array([0.0, x["hoch"], x["vor"]]) - S.KOPF["spine_03"])
    kosten, teile = 0.0, {}
    for s in (1, -1):
        m = np.array([s, 1.0, 1.0])
        hand = S.hand_ziel(s, r_w @ (griff["u"] * m), r_w @ (griff["n"] * m)) @ S.hand_rahmen(s).T
        punkt = S.hand_rahmen(s) @ np.array([0.062, 0.0, -0.024])
        fehl, aussen, beuge = S.arm_ik(pose, dreh, s, hand, punkt, o + r_w @ (PALME * m), s * x["ellbogen"])
        kosten += 1.0e6 * fehl ** 2 + 8.0 * aussen ** 2 + 2.0 * max(0.0, beuge - S.ELLBOGEN) ** 2
        teile[f"fehl{s}"], teile[f"aussen{s}"], teile[f"beuge{s}"] = fehl, aussen, beuge
    w, k = S.welt_lage(pose, dreh)
    form = glas()
    welt = form.punkte @ r_w.T + o
    rein = S.KOERPER[0].tiefe(welt, w, k)
    haut, frei = S.KOERPER[0].gestellt(w, k, welt.min(axis=0), welt.max(axis=0))
    nah = np.maximum(form.tiefen((haut - o) @ r_w) - np.minimum(frei, 0.002), 0.0)
    boden_an = {b: min((k[b] + w[b] @ (np.array(p) - S.KOPF[b]))[1] for p in pts) for b, pts in S.AUFLAGE.items()}
    boden = min(boden_an.values())
    if haltung != "stehen":
        rein = np.maximum(rein, np.maximum(boden + 0.01 - welt[:, 1], 0.0))
    kosten += 5.0e4 * float(np.sum(rein ** 2)) + 3.0e5 * float(rein.max()) ** 2
    kosten += 5.0e4 * float(np.sum(nah ** 2)) + 3.0e5 * float(nah.max(initial=0.0)) ** 2
    teile["rein"], teile["haut"] = float(rein.max()), float(nah.max(initial=0.0))
    # (lying: the elbows carry him, the belly or the thighs lie too)
    if liegt:
        arme = min(v for b, v in boden_an.items() if b.startswith(("upperarm", "forearm", "hand")))
        leib = min(v for b, v in boden_an.items() if not b.startswith(("upperarm", "forearm", "hand")))
        kosten += 2.0e4 * (arme - leib) ** 2
        teile["ellbogen_boden"] = arme - leib
    # the arms clear of the head, the elbows near the body
    arm_kopf = 0.0
    for n_ in ("_l", "_r"):
        for b in ("upperarm", "forearm"):
            a, e = k[b + n_], k[b + n_] + w[b + n_] @ (S.ENDE[b + n_] - S.KOPF[b + n_])
            arm_kopf = max(arm_kopf, float(np.max(S.am_kopf(a + np.linspace(0.0, 1.0, 9)[:, None] * (e - a), w, k, 0.05))))
    kosten += 3.0e4 * arm_kopf ** 2 + 12.0 * max(0.0, abs(k["forearm_l"][0]) - 0.34)
    if not liegt:
        # (the elbows hang: a raised arm tires)
        tief = max(k["forearm" + n_][1] - k["upperarm" + n_][1] for n_ in ("_l", "_r"))
        kosten += 150.0 * max(0.0, tief + (0.16 if augen else 0.20)) ** 2
        teile["ellbogen_hoch"] = tief
    teile["arm_kopf"] = arm_kopf
    ps = parameter(haltung, augen)
    kosten += sum(preis * (x[n] - start) ** 2 for n, start, _, _, preis in ps)
    pose.update(FINGER)
    teile["glas"] = (w["hand_r"], k["hand_r"], o, r_w)
    return kosten, pose, teile


def suchen(haltung, augen, griff, runden, mit_griff=False):
    """the parameters with the least cost (soldat_posen.py: evolution); `mit_griff`: the hands' turn is searched too"""
    ps = parameter(haltung, augen)
    if mit_griff:
        ps = ps + [("steil", 0.0, -35.0, 35.0, 0.0002), ("um", 8.0, -4.0, 30.0, 0.0), ("schraeg", 0.0, -35.0, 35.0, 0.0002)]
    lo, weit = np.array([p[2] for p in ps]), np.array([p[3] - p[2] for p in ps])

    def als(v):
        return {p[0]: float(c) for p, c in zip(ps, lo + np.clip(v, 0.0, 1.0) * weit)}

    def g_von(x):
        if not mit_griff:
            return griff
        r = rot([0, 0, 1], x["um"]) @ rot([1, 0, 0], x["steil"]) @ rot([0, 1, 0], x["schraeg"])
        return {"u": r @ griff["u"], "n": r @ griff["n"]}

    def wert(v):
        x = als(v)
        k = versuch(haltung, augen, g_von(x), x)[0] + 100.0 * float(np.sum((v - np.clip(v, 0.0, 1.0)) ** 2))
        return k + (sum(p[4] * x[p[0]] ** 2 for p in ps[-3:]) if mit_griff else 0.0)

    beste = None
    for nr in range(2):
        wuerfel = np.random.default_rng(zlib.crc32(f"glas {haltung} {augen} {nr}".encode()))
        m = (np.array([p[1] for p in ps]) - lo) / weit
        v, k = S.evolution(wert, np.clip(m + 0.15 * nr, 0.05, 0.95), 0.2, runden, wuerfel)
        if beste is None or k < beste[0]:
            beste = (k, als(v))
    x = beste[1]
    return versuch(haltung, augen, g_von(x), x), x, g_von(x)


def aufgabe(a):
    haltung, augen, griff, runden = a
    griff = {k: np.array(v) for k, v in griff.items()}
    (_, pose, t), x, _ = suchen(haltung, augen, griff, runden)
    oben = {b: v for b, v in S.eulers(pose).items() if not b.startswith(("thigh", "calf", "foot", "toe", "root"))}
    zeile = f"    {'augen' if augen else 'brust'}: {{" + ", ".join(f"{b}: [{', '.join(S.zahl(v) for v in e)}]" for b, e in oben.items()) + "},"
    hw, hk, o, r_w = t["glas"]
    # (the hand's frame at rest is the model's: soldat.jfs puts the glasses there, soldat.rs too)
    platz = f"let griff = {{ort: [{', '.join(f'{v:.4f}' for v in hw.T @ (o - hk))}], dreh: [{', '.join(S.zahl(v) for v in S.euler_von(hw.T @ r_w))}]}}"
    bericht = f"{haltung} {'augen' if augen else 'brust'}: " + " ".join(f"{k}={v:.4g}" for k, v in t.items() if k != "glas") + "  " + " ".join(f"{k}={v:.3g}" for k, v in x.items())
    return zeile, platz, bericht


def pruefen():
    out = S.ROOT / "build/soldat_posen/pruefung/glas"
    texte = []
    subprocess.run([str(S.modeltool()), SKRIPT, "--param", "glas=1", "--bewegung", "--no-images", "--out", str(out)], cwd=S.ROOT, capture_output=True)
    texte += [f["text"] for f in json.loads((out / "report.json").read_text(encoding="utf-8"))["motion"]["findings"]]
    for h in S.BASIS:
        for art in ("brust", "augen"):
            subprocess.run([str(S.modeltool()), SKRIPT, "--param", f"pose=glas_{h}_{art}", "--pruefen", "--no-images", "--out", str(out / f"{h}_{art}")], cwd=S.ROOT, capture_output=True)
            texte += [f"{h} {art}: {f['text']}" for f in json.loads((out / f"{h}_{art}/report.json").read_text(encoding="utf-8"))["fit"]["findings"]]
    print("\n".join(texte + [f"{len(texte)} Befunde"]))
    return len(texte)


def main():
    if "--pruefen" in sys.argv:
        sys.exit(1 if pruefen() else 0)
    runden = int(S.argument("--runden", "60"))
    glas()
    # (the left hand: up along the barrel's outside, a little ahead and in; its back outside)
    start = {"u": np.array([-0.38, 0.78, 0.50]), "n": np.array([0.90, 0.42, 0.05])}
    _, x, griff = suchen("stehen", True, start, runden, True)
    print("Griff", {k: np.round(v, 3).tolist() for k, v in griff.items()}, {k: round(v, 2) for k, v in x.items()}, flush=True)
    griff = {k: v.tolist() for k, v in griff.items()}
    if "--griff" in sys.argv:
        print(versuch("stehen", True, {k: np.array(v) for k, v in griff.items()}, x)[2])
        return
    auftraege = [(h, a, griff, runden) for h in S.BASIS for a in (False, True)]
    with ProcessPoolExecutor(max_workers=int(S.argument("--jobs", "3"))) as ex:
        fertig = dict(zip([(a[0], a[1]) for a in auftraege], ex.map(aufgabe, auftraege)))
    for f in fertig.values():
        print(f[2], f[1], flush=True)
    z = ["// (Militär-Welle 3) Das Fernglas in den Händen des Soldaten: stehend, kniend, liegend vor der Brust und an den Augen der Oberkörper (Euler-Grad",
         "// je Knochen relativ zum Elternknochen wie waffenhaltung.jfs; Beine und Wurzel nimmt das Spiel aus der Haltung), und wo es in der rechten Hand",
         "// liegt (griff: sein Ursprung und seine Drehung im Bezug des Knochens hand_r, in jeder Pose derselbe).  Nur Daten: geschrieben von",
         "// apps/game2/tools/glas_posen.py, gelesen von game2_core soldat.rs (GLAS), geprüft von soldat.jfs --param glas=1 und game2 --test fernglas.", "",
         fertig[("stehen", True)][1], "", "let posen = {"]
    for h in S.BASIS:
        z += [f"  {h}: {{", fertig[(h, False)][0], fertig[(h, True)][0], "  },"]
    ZIEL.write_text("\n".join(z + ["}"]) + "\n", encoding="utf-8", newline="\n")
    print(ZIEL)


if __name__ == "__main__":
    main()
