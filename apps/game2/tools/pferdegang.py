#!/usr/bin/env python3
"""pferdegang.py -- the gaits of the horse in front of the cabs and carts of game 2 (docs/GAME2.md, "Welle 5: Straßenbahn und
Verkehr"): standing, walking and trotting as key poses, computed from where each hoof has to be (content/fahrzeuge/pferd_gang.jfs,
data the game reads itself: game2_core gang.rs, the same format as the figure's gang.jfs, the trot under "laufen").

  python apps/game2/tools/pferdegang.py              write the file
  python apps/game2/tools/pferdegang.py --pruefen    compare it with what this script gives (exit 1 when it differs)

A leg's hoof stands flat on the ground and goes back under the body as fast as the body goes ahead (so it does not slide), rolls over
its toe, swings forward lifted and folded, and stands again.  The upper bone (shoulder, thigh) swings with it by a rule, the two long
bones below reach the fetlock by the law of cosines, the pastern gives way under load.  Walk: four beats, left hind, left fore, right
hind, right fore, a hoof on the ground 62 % of the time.  Trot: the diagonal pairs together, 38 %, a moment in the air between.
Everything in the plane of the leg (a turn about x; pferd_bau.jfs: y up, z ahead).  content/fahrzeuge/pferd_gang_probe.jfs puts every
key through modeltool's motion and fit checks."""
import math
import sys
from pathlib import Path

ZIEL = Path(__file__).resolve().parents[1] / "content" / "fahrzeuge" / "pferd_gang.jfs"

# the joints at rest [y, z], as pferd_bau.jfs has them (VORN, HINTEN)
VORN = {"oben": (1.30, 0.50), "ell": (0.93, 0.44), "knie": (0.50, 0.455), "fessel": (0.185, 0.45), "krone": (0.085, 0.495), "huf": (0.0, 0.53)}
HINTEN = {"oben": (1.20, -0.46), "ell": (0.97, -0.32), "knie": (0.56, -0.655), "fessel": (0.19, -0.60), "krone": (0.085, -0.555), "huf": (0.0, -0.52)}
NAMEN = {"v": ("schulter", "unterarm", "roehre", "fessel", "toe"), "h": ("keule", "schenkel", "hroehre", "hfessel", "foot")}

KEYS = 16
GANG = {
    # duration of a round, metres per round, the share a hoof stands, when each leg lands, the lift (fore, hind), how far the body
    # is lowered, its rise and fall, how much the shoulder and thigh swing (degrees at the end of the step)
    "gehen": {"schritt": 1.32, "tempo": 1.45, "steht": 0.62, "phase": {"hl": 0.0, "vl": 0.25, "hr": 0.5, "vr": 0.75}, "hoch": (0.12, 0.09), "tief": 0.040, "wippen": 0.006, "oben": (13, 17), "kopf": 4.0},
    "laufen": {"schritt": 2.30, "tempo": 3.30, "steht": 0.38, "phase": {"hl": 0.0, "vr": 0.0, "hr": 0.5, "vl": 0.5}, "hoch": (0.20, 0.13), "tief": 0.055, "wippen": 0.022, "oben": (17, 20), "kopf": 1.2},
}


def dreh(p, grad):
    """(y, z) turned by grad about x (y towards z)"""
    c, s = math.cos(math.radians(grad)), math.sin(math.radians(grad))
    return (p[0] * c - p[1] * s, p[0] * s + p[1] * c)


def winkel(a, b):
    """the turn about x that takes direction a to b (degrees)"""
    return math.degrees(math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]))


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1])


def add(a, b):
    return (a[0] + b[0], a[1] + b[1])


def glatt(u):
    u = max(0.0, min(1.0, u))
    return u * u * (3 - 2 * u)


def bein(g, vorn, u, boden):
    """the five turns (world, about x) of a leg at its phase u (0: the hoof lands); boden: the ground in the body's frame"""
    b = VORN if vorn else HINTEN
    steht = g["steht"]
    weg = g["schritt"] * steht
    hoch = g["hoch"][0 if vorn else 1]
    # the hoof's middle under the pivot of the leg: the fore leg reaches a little more back than ahead, the hind one the other way
    mitte = -0.02 if vorn else 0.06
    if u < steht:
        k = u / steht
        z = mitte + weg * (0.5 - k)
        y = boden
        # it lands flat and rolls over the toe at the end
        kipp = 34.0 * glatt((k - 0.80) / 0.20)
        fessel = 19.0 * math.sin(math.pi * min(1.0, k / 0.9)) if k < 0.9 else 0.0
        fessel = -fessel        # (it gives way: the pastern lies flatter)
    else:
        k = (u - steht) / (1 - steht)
        z = mitte + weg * (glatt(k) * 0.96 + 0.04 * k - 0.5)
        y = boden + hoch * math.sin(math.pi * k) ** 1.0 * (1.0 - 0.25 * k)
        # folded back in the first half, stretched out before it lands
        kipp = (34.0 + 24.0 * math.sin(math.pi * min(1.0, k / 0.55)) * (1 if k < 0.55 else 0)) * (1 - glatt((k - 0.35) / 0.50)) - 6.0 * glatt((k - 0.6) / 0.25) * (1 - glatt((k - 0.85) / 0.15))
        fessel = 0.6 * max(kipp, 0.0)
    # the toe's tip stands where the hoof does; the coronet above it by the hoof's tilt
    spitze = (y, b["huf"][1] + z)
    krone = add(spitze, dreh(sub(b["krone"], b["huf"]), kipp))
    gelenk = add(krone, dreh(sub(b["fessel"], b["krone"]), kipp * 0.55 + fessel))
    # the upper bone swings with the hoof
    oben = -g["oben"][0 if vorn else 1] * (z - mitte) / (0.5 * weg)
    if u >= steht:
        k = (u - steht) / (1 - steht)
        oben -= (7.0 if vorn else 9.0) * math.sin(math.pi * k)
    l1, l2 = math.dist(b["ell"], b["knie"]), math.dist(b["knie"], b["fessel"])
    if vorn and u < steht:
        # a fore leg that carries is straight: the shoulder gives as much as it takes (at both ends of the step it takes nothing)
        def lang(w):
            return math.dist(gelenk, add(b["oben"], dreh(sub(b["ell"], b["oben"]), w)))
        wahl = [oben + 0.25 * i * s for i in range(0, 105) for s in (1, -1)]
        gut = [w for w in wahl if lang(w) >= 0.9985 * (l1 + l2)]
        ziel = gut[0] if gut else max(wahl, key=lang)
        oben += (ziel - oben) * glatt(min(u / steht, 1 - u / steht) / 0.18)
    ell = add(b["oben"], dreh(sub(b["ell"], b["oben"]), oben))
    d = sub(gelenk, ell)
    l = math.hypot(*d)
    fehlt = max(0.0, l - 0.9992 * (l1 + l2))
    l = min(l, 0.9992 * (l1 + l2))
    n = (d[0] / math.hypot(*d), d[1] / math.hypot(*d))
    x = (l * l + l1 * l1 - l2 * l2) / (2 * l)
    h = math.sqrt(max(0.0, l1 * l1 - x * x))
    # the knee bends forward, the hock backward
    quer = (n[1], -n[0]) if (n[1] * 0 + -n[0] * 1 > 0) == vorn else (-n[1], n[0])
    knie = (ell[0] + n[0] * x + quer[0] * h, ell[1] + n[1] * x + quer[1] * h)
    unter = winkel(sub(b["knie"], b["ell"]), sub(knie, ell))
    fuss = (ell[0] + n[0] * l, ell[1] + n[1] * l)
    roehre = winkel(sub(b["fessel"], b["knie"]), sub(fuss, knie))
    return [oben, unter, roehre, kipp * 0.55 + fessel, kipp], fehlt


def clip(name):
    g = GANG[name]
    dauer = g["schritt"] / g["tempo"]
    keys, boeden, fehlt = [], [], 0.0
    for k in range(KEYS):
        p = k / KEYS
        # the body rises and falls twice a round (trot: highest in the air between the pairs)
        wippe = g["wippen"] * math.cos(4 * math.pi * (p - (g["steht"] + 0.5) / 2))
        boden = g["tief"] - wippe
        pose = {}
        nick = g["kopf"] * math.sin(4 * math.pi * p + 0.6)
        pose["hals_01"] = (nick * 0.8, 0, 0)
        pose["kopf"] = (-nick * 0.7, 0, 0)
        roll = (1.2 if name == "gehen" else 0.6) * math.sin(2 * math.pi * p)
        pose["rumpf"] = (0, 0, roll)
        pose["schweif_01"] = (-3.0 if name == "gehen" else 14.0, 0, 3.0 * math.sin(2 * math.pi * p))
        pose["schweif_02"] = ((-2.0 if name == "gehen" else 6.0) + 2.0 * math.sin(4 * math.pi * p), 0, 4.0 * math.sin(2 * math.pi * p - 0.7))
        for bn, ab in g["phase"].items():
            w, f = bein(g, bn[0] == "v", (p - ab) % 1.0, boden)
            fehlt = max(fehlt, f)
            vor = 0.0
            for n, a in zip(NAMEN[bn[0]], w):
                pose[f"{n}_{bn[1]}"] = (a - vor, 0, 0)
                vor = a
        keys.append((p * dauer, pose))
        boeden.append(boden)
    return {"dauer": dauer, "schritt": g["schritt"], "keys": keys, "boden": boeden, "fehlt": fehlt}


def z(v):
    t = f"{v:.3f}".rstrip("0").rstrip(".")
    return "0" if t in ("", "-0") else t


def text():
    o = ["// Die Gänge des Wagenpferds (Spiel 2, Welle 5): Stehen, Schritt („gehen“) und Trab („laufen“) als Schlüsselposen, gerechnet von",
         "// apps/game2/tools/pferdegang.py: nicht von Hand ändern.  Format wie ../spiel/gang.jfs (das Spiel liest es mit game2_core gang.rs): je",
         "// Knochen von pferd_bau.jfs Euler-Winkel [x, y, z] in Grad relativ zum Elternknochen.  boden: so hoch liegt der Boden im Bezug des",
         "// Pferds bei jedem Schlüssel (der Rumpf sinkt um so viel).", "let clips = {"]
    o.append("  stehen: {dauer: 5, keys: [")
    o.append("    {t: 0, pose: {hals_01: [5, 0, 0], kopf: [4, 0, 0], schweif_01: [0, 0, 1], schweif_02: [0, 0, 2]}},")
    o.append("    {t: 1.6, pose: {hals_01: [7, 1, 0], hals_02: [1, 1, 0], kopf: [3, 1, 0], schweif_01: [0, 0, -2], schweif_02: [0, 0, -5]}},")
    o.append("    {t: 3.4, pose: {hals_01: [4, 0, 0], kopf: [6, -1, 0], schweif_01: [0, 0, 2], schweif_02: [0, 0, 5]}},")
    o.append("  ]},")
    info = []
    for n in ("gehen", "laufen"):
        c = clip(n)
        o.append(f"  {n}: {{dauer: {z(c['dauer'])}, schritt: {z(c['schritt'])}, boden: [{', '.join(z(b) for b in c['boden'])}], keys: [")
        for t, p in c["keys"]:
            o.append(f"    {{t: {z(t)}, pose: {{" + ", ".join(f"{b}: [{z(e[0])}, {z(e[1])}, {z(e[2])}]" for b, e in p.items()) + "}},")
        o.append("  ]},")
        info.append(f"{n}: {c['dauer']:.2f} s, {c['schritt']} m, ein Huf erreicht sein Ziel bis auf {c['fehlt'] * 1000:.1f} mm")
    o += ["}", "// so schnell spielt jeder Gang für sich (m/s)", f"let tempo = {{stehen: 0, gehen: {GANG['gehen']['tempo']}, laufen: {GANG['laufen']['tempo']}}}",
          "// die Spitzen der Hufe (vorn an toe_*, hinten an foot_*)", "let sohle = {spitze_l: [0.165, 0, 0.53], spitze_r: [-0.165, 0, 0.53], hinten_l: [0.16, 0, -0.52], hinten_r: [-0.16, 0, -0.52]}", ""]
    return "\n".join(o), info


def main():
    t, info = text()
    for i in info:
        print(i)
    if "--pruefen" in sys.argv:
        gleich = ZIEL.is_file() and ZIEL.read_text(encoding="utf-8") == t
        if not gleich:
            print("pferd_gang.jfs passt nicht zu pferdegang.py")
        return 0 if gleich else 1
    ZIEL.write_text(t, encoding="utf-8", newline="\n")
    print(f"{ZIEL}: {len(t) / 1000:.0f} KB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
