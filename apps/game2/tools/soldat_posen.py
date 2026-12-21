"""(military wave 2) the soldier's poses as the game reads them: content/militaer/haltungen.jfs (kneeling, walking crouched, lying,
crawling, lying down and getting up).  The game reads literals only (game2_core soldat.rs, as gang.jfs and fahrer.jfs), so the poses are
worked out here from what one can see in them -- a thigh forward, an upper arm towards a point, an elbow bent about its hinge -- on the
skeleton of the town's people (content/leute/mensch.jfs: the style sample's figure, the shoulders 3 mm narrower) and written as Euler
degrees per bone relative to its parent (x, then y, then z: gang.rs euler()).  Each key gets the root's shift (wurzel) that puts its pelvis
over the figure's place and its lowest point of contact (auflage) on the ground: the game does the same every frame, modeltool's checks
(content/militaer/soldat.jfs: fit and motion of every key) take it from here.

    python apps/game2/tools/soldat_posen.py            write the file
    python apps/game2/tools/soldat_posen.py --zeigen   only print each key's contacts (what touches the ground)
"""
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
ZIEL = ROOT / "apps/game2/content/militaer/haltungen.jfs"

# ---- the skeleton at rest (figure frame: +z forward, +x the figure's left), the man of mensch.jfs
SCH = np.array([0.212, 1.405, -0.01])
ELL = SCH + (np.array([0.363, 1.168, -0.03]) - np.array([0.215, 1.405, -0.01]))
HGL = SCH + (np.array([0.483, 0.958, 0.0]) - np.array([0.215, 1.405, -0.01]))
DK = 0.015
KNOCHEN = [
    ("root", None, [0, 0, 0], [0, 0.1, 0]),
    ("pelvis", "root", [0, 0.95, 0], [0, 1.06, 0]),
    ("spine_01", "pelvis", [0, 1.06, 0], [0, 1.19, 0]),
    ("spine_02", "spine_01", [0, 1.19, 0], [0, 1.31, 0.005]),
    ("spine_03", "spine_02", [0, 1.31, 0.005], [0, 1.45, 0]),
    ("neck", "spine_03", [0, 1.45, 0], [0, 1.57 - DK, 0.005]),
    ("head", "neck", [0, 1.57 - DK, 0.005], [0, 1.76 - DK, 0.01]),
]
for s, n in ((1, "_l"), (-1, "_r")):
    m = np.array([s, 1, 1])
    KNOCHEN += [
        ("clavicle" + n, "spine_03", m * [0.02, 1.43, 0.03], m * SCH),
        ("upperarm" + n, "clavicle" + n, m * SCH, m * ELL),
        ("forearm" + n, "upperarm" + n, m * ELL, m * HGL),
        ("hand" + n, "forearm" + n, m * HGL, m * (HGL + (HGL - ELL) / np.linalg.norm(HGL - ELL) * 0.072)),
        ("thigh" + n, "pelvis", m * [0.092, 0.94, 0], m * [0.1, 0.52, 0.015]),
        ("calf" + n, "thigh" + n, m * [0.1, 0.52, 0.015], m * [0.105, 0.085, -0.025]),
        ("foot" + n, "calf" + n, m * [0.105, 0.085, -0.025], m * [0.105, 0.03, 0.12]),
        ("toe" + n, "foot" + n, m * [0.105, 0.03, 0.12], m * [0.105, 0.025, 0.18]),
    ]
EL = {k[0]: k[1] for k in KNOCHEN}
KOPF = {k[0]: np.array(k[2], float) for k in KNOCHEN}
ENDE = {k[0]: np.array(k[3], float) for k in KNOCHEN}

# ---- what can touch the ground (bone, point at rest): soles (gang.jfs), knee pads, the front of boots, thighs, belly, chest, the elbows,
# the forearms and the hands (the soldier's clothes and vest: content/militaer/soldat_bau.jfs)
AUFLAGE = {}
for s, n in ((1, "_l"), (-1, "_r")):
    AUFLAGE["foot" + n] = [[s * 0.105, 0.0, -0.085], [s * 0.105, 0.0, 0.115], [s * 0.105, 0.075, 0.115]]
    AUFLAGE["toe" + n] = [[s * 0.105, 0.0, 0.2], [s * 0.105, 0.045, 0.19]]
    AUFLAGE["calf" + n] = [[s * 0.101, 0.515, 0.098], [s * 0.103, 0.3, 0.075]]
    AUFLAGE["thigh" + n] = [[s * 0.1, 0.72, 0.105]]
    AUFLAGE["upperarm" + n] = [[s * 0.365, 1.16, -0.075]]
    AUFLAGE["forearm" + n] = [[s * 0.4, 1.07, -0.055]]
    AUFLAGE["hand" + n] = [[s * 0.525, 0.9, 0.0]]
AUFLAGE["pelvis"] = [[0.0, 0.92, 0.15]]
AUFLAGE["spine_01"] = [[0.0, 1.08, 0.205]]
AUFLAGE["spine_03"] = [[0.0, 1.3, 0.185]]
AUFLAGE["head"] = [[0.0, 1.62, 0.115]]


def rot(achse, grad):
    a = np.asarray(achse, float)
    a = a / np.linalg.norm(a)
    c, s = np.cos(np.radians(grad)), np.sin(np.radians(grad))
    x, y, z = a
    t = 1 - c
    return np.array([[t * x * x + c, t * x * y - s * z, t * x * z + s * y], [t * x * y + s * z, t * y * y + c, t * y * z - s * x], [t * x * z - s * y, t * y * z + s * x, t * z * z + c]])


def euler(e):
    return rot([0, 0, 1], e[2]) @ rot([0, 1, 0], e[1]) @ rot([1, 0, 0], e[0])


def euler_von(r):
    b = np.degrees(np.arcsin(np.clip(-r[2][0], -1, 1)))
    a = np.degrees(np.arctan2(r[2][1], r[2][2]))
    c = np.degrees(np.arctan2(r[1][0], r[0][0]))
    return [a, b, c]


def rahmen(d, h):
    """an orthonormal frame (columns) from a direction and a second one across it"""
    d = d / np.linalg.norm(d)
    h = h - d * h.dot(d)
    h = h / np.linalg.norm(h)
    return np.column_stack([d, h, np.cross(d, h)])


def arm(pose, n, d_ober, d_unter, w_hand=None):
    """an arm by its two directions (figure frame): the elbow a hinge as at rest (figur_bau.jfs, _scharnier)"""
    du0 = ENDE["upperarm" + n] - KOPF["upperarm" + n]
    df0 = ENDE["forearm" + n] - KOPF["forearm" + n]
    h0 = np.cross(df0, [0, 0, 1])
    h0 = h0 / np.linalg.norm(h0)
    du, df = np.asarray(d_ober, float), np.asarray(d_unter, float)
    h = np.cross(du, df)
    if np.linalg.norm(h) < 1e-6:
        h = h0
    pose["upperarm" + n] = ("welt", rahmen(du, h) @ rahmen(du0, h0).T)
    pose["forearm" + n] = ("welt", rahmen(df, h) @ rahmen(df0, h0).T)
    if w_hand is not None:
        pose["hand" + n] = ("welt", w_hand)


def lage(pose):
    """each bone's rotation (figure frame) and head in the pose, the root at rest; pose: bone -> Euler or ("welt", R)"""
    w, k = {}, {}
    for name, el, _, _ in KNOCHEN:
        pr = np.eye(3) if el is None else w[el]
        e = pose.get(name)
        if e is None:
            r = pr
        elif isinstance(e, tuple):
            r = e[1]
        else:
            r = pr @ euler(e)
        w[name] = r
        k[name] = KOPF[name] if el is None else k[el] + w[el] @ (KOPF[name] - KOPF[el])
    return w, k


def eulers(pose):
    """the pose as Euler degrees relative to each parent"""
    w, _ = lage(pose)
    out = {}
    for name, el, _, _ in KNOCHEN:
        if name in pose:
            pr = np.eye(3) if el is None else w[el]
            out[name] = euler_von(pr.T @ w[name])
    return out


def auflage(pose, wurzel_dreh):
    """the root's shift: the pelvis over the place, the lowest contact on the ground -> (shift, [(y, bone)...])"""
    w, k = lage(pose)
    r = euler(wurzel_dreh)
    punkte = []
    for b, pts in AUFLAGE.items():
        for p in pts:
            punkte.append((r @ (k[b] + w[b] @ (np.array(p) - KOPF[b])), b))
    becken = r @ k["pelvis"]
    tief = min(p[0][1] for p in punkte)
    schub = np.array([-becken[0], -tief, -becken[2]])
    return schub, sorted((round(float(q[1] - tief), 3), b) for q, b in punkte)[:5]


# ---------------------------------------------------------------- the poses (figure frame; arms by their directions)

def knien(atem=0.0):
    """kneeling on the right knee, the left foot forward, the upper body a little forward; breathing: atem 0 .. 1"""
    p = {"pelvis": [0, -6, 0], "spine_01": [6 - atem, 4, 0], "spine_02": [5 - atem, 2, 0], "spine_03": [3, 0, 0], "neck": [-4, -2, 0], "head": [-3 + atem, 2 * atem, 0],
         "thigh_l": [-90, 2, 7], "calf_l": [95, 0, 0], "foot_l": [-3, 0, -3],
         "thigh_r": [8, -2, -6], "calf_r": [102, 0, 0], "foot_r": [-22, 0, 0], "toe_r": [-56, 0, 0]}
    # (the left forearm across the left knee, the right hand on the right thigh)
    arm(p, "_l", [0.15, -0.8, 0.58], [-0.35, -0.45, 0.82])
    arm(p, "_r", [-0.12, -0.95, 0.28], [0.15, -0.75, 0.64])
    return p


def hockgang(k):
    """walking crouched: a round of four keys as gang.jfs' walk, the knees bent, the body forward"""
    s = 1 if k < 2 else -1
    l, r = ("_l", "_r") if s > 0 else ("_r", "_l")
    p = {"spine_01": [20, 0, 0], "spine_02": [14, 0, 0], "spine_03": [6, 0, 0], "neck": [-16, 0, 0], "head": [-10, 0, 0]}
    if k % 2 == 0:
        # the front foot sets down, the back one pushes off
        p["pelvis"] = [0, -4 * s, 0]
        p["thigh" + l], p["calf" + l], p["foot" + l] = [-76, 0, 4 * s], [84, 0, 0], [-6, 0, 0]
        p["thigh" + r], p["calf" + r], p["foot" + r], p["toe" + r] = [-22, 0, -4 * s], [92, 0, 0], [-26, 0, 0], [-30, 0, 0]
        arm(p, l, [0.18 * s, -0.88, 0.42], [0.0, -0.55, 0.83])
        arm(p, r, [-0.2 * s, -0.95, 0.15], [-0.05 * s, -0.8, 0.6])
    else:
        # the front foot carries, the other swings by with its knee high
        p["thigh" + l], p["calf" + l], p["foot" + l] = [-56, 0, 4 * s], [92, 0, 0], [-36, 0, 0]
        p["thigh" + r], p["calf" + r], p["foot" + r] = [-66, 0, -4 * s], [110, 0, 0], [-24, 0, 0]
        arm(p, l, [0.18 * s, -0.92, 0.3], [0.0, -0.65, 0.76])
        arm(p, r, [-0.18 * s, -0.92, 0.3], [0.0, -0.65, 0.76])
    return p


def liegen(atem=0.0):
    """lying on the belly (the root pitched 90 degrees: the figure frame's up is forward along the ground, its forward is down): on the
    elbows, the head up, the legs apart, the boots turned out"""
    p = {"spine_01": [-2, 0, 0], "spine_02": [-2 - atem, 0, 0], "spine_03": [-3, 0, 0], "neck": [-34, 0, 0], "head": [-28 + atem, 0, 0],
         "thigh_l": [0, 26, 9], "calf_l": [4, 0, 0], "foot_l": [34, 0, 0], "thigh_r": [0, -26, -9], "calf_r": [4, 0, 0], "foot_r": [34, 0, 0]}
    # (the elbows ahead of the shoulders on the ground, the forearms forward and in, the hands before the head)
    arm(p, "_l", [0.2, 0.48, 0.86], [-0.42, 0.9, 0.12])
    arm(p, "_r", [-0.2, 0.48, 0.86], [0.42, 0.9, 0.12])
    return p


def kriechen(k):
    """crawling: the left elbow forward and the right knee drawn up, the body flat, then the other side"""
    s = 1 if k < 2 else -1
    l, r = ("_l", "_r") if s > 0 else ("_r", "_l")
    p = {"spine_01": [-2, 3 * s, 0], "spine_02": [-2, 2 * s, 0], "spine_03": [-3, 0, 0], "neck": [-32, 0, 0], "head": [-26, -3 * s, 0]}
    if k % 2 == 0:
        p["pelvis"] = [0, 0, 4 * s]
        p["thigh" + r], p["calf" + r], p["foot" + r] = [-12, -45 * s, -46 * s], [80, 0, 0], [24, 0, 0]
        p["thigh" + l], p["calf" + l], p["foot" + l] = [0, 24 * s, 7 * s], [5, 0, 0], [34, 0, 0]
        arm(p, l, [0.16 * s, 0.62, 0.77], [-0.32 * s, 0.94, 0.1])
        arm(p, r, [-0.22 * s, 0.36, 0.9], [0.45 * s, 0.88, 0.14])
    else:
        p["thigh_l"], p["calf_l"], p["foot_l"] = [-16, 26, 14], [24, 0, 0], [30, 0, 0]
        p["thigh_r"], p["calf_r"], p["foot_r"] = [-16, -26, -14], [24, 0, 0], [30, 0, 0]
        arm(p, "_l", [0.2, 0.45, 0.87], [-0.4, 0.9, 0.12])
        arm(p, "_r", [-0.2, 0.45, 0.87], [0.4, 0.9, 0.12])
    return p


def kniend_beide():
    """on both knees, the body upright, the hands going down (lying down, the first key)"""
    p = {"spine_01": [10, 0, 0], "spine_02": [8, 0, 0], "spine_03": [6, 0, 0], "neck": [-6, 0, 0], "head": [-6, 0, 0],
         "thigh_l": [-12, 0, 5], "calf_l": [114, 0, 0], "foot_l": [-30, 0, 0], "toe_l": [-50, 0, 0],
         "thigh_r": [-12, 0, -5], "calf_r": [114, 0, 0], "foot_r": [-30, 0, 0], "toe_r": [-50, 0, 0]}
    arm(p, "_l", [0.2, -0.75, 0.62], [0.05, -0.8, 0.6])
    arm(p, "_r", [-0.2, -0.75, 0.62], [-0.05, -0.8, 0.6])
    return p


def stuetz():
    """on the hands and the knees, the body forward (the root pitched 55 degrees), on the way down"""
    p = {"spine_01": [4, 0, 0], "spine_02": [0, 0, 0], "spine_03": [-3, 0, 0], "neck": [-26, 0, 0], "head": [-22, 0, 0],
         "thigh_l": [-70, 4, 6], "calf_l": [100, 0, 0], "foot_l": [10, 0, 0], "thigh_r": [-62, -4, -6], "calf_r": [96, 0, 0], "foot_r": [10, 0, 0]}
    arm(p, "_l", [0.12, -0.1, 0.99], [0.0, -0.08, 1.0])
    arm(p, "_r", [-0.12, -0.1, 0.99], [0.0, -0.08, 1.0])
    return p


STEHEN = {"upperarm_l": [-2, 0, -26], "upperarm_r": [-2, 0, 26], "forearm_l": [-8.7, -4.94, 0.38], "forearm_r": [-8.7, 4.94, -0.38]}

# the clips: name, length (s), metres a round (None: no round), keys (their time as a share of the length, pose, the root's turn)
LIEGT = [90, 0, 0]
CLIPS = [
    ("hocken", 3.0, None, [(0.0, knien(0.0), [0, 0, 0]), (0.5, knien(1.0), [0, 0, 0])]),
    ("hockgang", 1.0, 1.0, [(0.25 * k, hockgang(k), [0, 0, 0]) for k in range(4)]),
    ("liegen", 4.0, None, [(0.0, liegen(0.0), LIEGT), (0.5, liegen(1.0), LIEGT)]),
    ("kriechen", 2.0, 0.9, [(0.25 * k, kriechen(k), LIEGT) for k in range(4)]),
    # (lying down: from standing over both knees and the hands to lying; getting up the same backwards.  The last key is the lying one)
    ("hinlegen", 1.0, None, [(0.0, dict(STEHEN), [0, 0, 0]), (0.35, kniend_beide(), [0, 0, 0]), (0.68, stuetz(), [55, 0, 0]), (0.999, liegen(0.0), LIEGT)]),
    ("hocken_liegen", 1.0, None, [(0.0, knien(0.0), [0, 0, 0]), (0.5, stuetz(), [55, 0, 0]), (0.999, liegen(0.0), LIEGT)]),
]


def zahl(v):
    r = round(float(v), 2)
    return "0" if r == 0 else f"{r:g}"


def schreiben():
    z = ["// (military wave 2) Die Haltungen des Soldaten auf dem Übungsplatz: Knien, Gehen in der Hocke, Liegen, Kriechen und die Wege dazwischen,",
         "// als Schlüsselposen wie ../spiel/gang.jfs.  Nur Daten: das Spiel liest sie selbst (game2_core, soldat.rs), geschrieben von",
         "// apps/game2/tools/soldat_posen.py (dort, was jede Pose zeigt), geprüft von soldat.jfs (die Passung und die Bewegung jedes Schlüssels).",
         "// Je Schlüssel die Pose (Euler-Grad je Knochen relativ zum Elternknochen, erst x, dann y, dann z) und wurzel: die Verschiebung der",
         "// Wurzel, die das Becken über den Ort der Figur und den tiefsten Punkt der Auflage auf den Boden bringt (das Spiel rechnet sie in",
         "// jedem Bild aus der überblendeten Pose neu).  Liegend ist die Wurzel um 90 Grad nach vorn gekippt: das Oben der Figur liegt vorn.",
         "// Ein Clip mit schritt läuft im Kreis (eine Runde bringt die Figur schritt Meter weiter); hinlegen und hocken_liegen laufen einmal",
         "// von 0 bis 1 (Aufstehen rückwärts), ihr letzter Schlüssel ist der erste von liegen.",
         "", "let clips = {"]
    for name, dauer, schritt, keys in CLIPS:
        kopf = f"  {name}: {{dauer: {zahl(dauer)}" + (f", schritt: {zahl(schritt)}" if schritt else "") + ", keys: ["
        z.append(kopf)
        for t, pose, dreh in keys:
            e = eulers(pose)
            if dreh != [0, 0, 0]:
                e = {"root": dreh, **e}
            schub, _ = auflage(pose, dreh)
            teile = ", ".join(f"{b}: [{', '.join(zahl(x) for x in v)}]" for b, v in e.items())
            z.append(f"    {{t: {zahl(t * dauer) if t < 0.999 else f"{t * dauer:.3f}"}, wurzel: [{', '.join(zahl(x) for x in schub)}], pose: {{{teile}}}}},")
        z.append("  ]},")
    z.append("}")
    z.append("")
    z.append("// was den Boden berühren kann (Knochen: Punkte in der Ruhe): Sohlen, Knieschoner, Stiefelspitzen, Oberschenkel, Bauch, Brust, Ellbogen,")
    z.append("// Unterarme, Hände, das Kinn; der tiefste in einer Pose liegt auf dem Boden")
    z.append("let auflage = {")
    for b, pts in AUFLAGE.items():
        z.append(f"  {b}: [{', '.join('[' + ', '.join(zahl(x) if abs(x) >= 0.01 else f'{x:g}' for x in p) + ']' for p in pts)}],")
    z.append("}")
    return "\n".join(z) + "\n"


# ---------------------------------------------------------------- holding a weapon (content/militaer/waffenhaltung.jfs)
#
# Per weapon, stance and way of holding it the upper body: the weapon where its file says (content/waffen/WAFFE.md: aiming, the eye of
# its first sight at the right eye; not aiming, its origin at HALTEN from the eyes), its axes along the view (the figure's forward); the
# right hand round the grip with its web at the origin (the grip leaning back by GRIFF_NEIGUNG), the left palm at HAND_L; the arms reach
# them with the elbow a hinge (two bones, the law of cosines), the elbow where the wrist bends least; two thirds of the wrist's twist in
# the forearm.  The hand is turned
# exactly as the grip asks, also where an arm falls short: so the weapon's place in the right hand's frame is the same in every pose
# (griffe), and the game puts the weapon there (soldat.rs: waffe_iso).

WAFFEN = ["g95", "g36", "m4a1", "mp7a2", "mg5", "g28", "hk69a1", "panzerfaust_3", "fim_92_stinger"]
ZIEL_W = ROOT / "apps/game2/content/militaer/waffenhaltung.jfs"
# the hand of the style sample (figur_bau.jfs): the fingers' bases (along, across to the thumb), their spread, the thumb
FINGER = [("index", 0.086, 0.031, 3.5), ("middle", 0.088, 0.0105, 0.0), ("ring", 0.085, -0.0105, -3.0), ("pinky", 0.08, -0.03, -7.0)]
DAUMEN_D = np.array([0.8, 0.48, -0.36])
AUGE_R = np.array([-0.034, 1.664 - DK, 0.095])
AUGEN = np.array([0.0, 1.664 - DK, 0.095])


def masse(name):
    """the points of a weapon's file (literals: one line each)"""
    import re
    t = (ROOT / f"apps/game2/content/waffen/{name}_masse.jfs").read_text(encoding="utf-8")
    v = lambda k: np.array([float(x) for x in re.search(rf"^let {k} = \[([^\]]*)\]", t, re.M).group(1).split(",")])
    auge = np.array([float(x) for x in re.search(r"auge: \[([^\]]*)\]", t).group(1).split(",")])
    neig = float(re.search(r"^let GRIFF_NEIGUNG = ([-0-9.]+)", t, re.M).group(1))
    return {"hand_l": v("HAND_L"), "schulter": v("SCHULTER"), "halten": v("HALTEN"), "auge": auge, "neig": neig}


def hand_rahmen(s):
    """the hand's frame at rest (figur_bau.jfs _rahmen): along the forearm, to the thumb, to the back of the hand (columns)"""
    n_ = "_l" if s > 0 else "_r"
    u = ENDE["forearm" + n_] - KOPF["forearm" + n_]
    u = u / np.linalg.norm(u)
    n = np.cross([0, 0, 1], u)
    n = n / np.linalg.norm(n) * s
    w = np.cross(u, n) * s
    return np.column_stack([u, w, n])


def hand_ziel(s, u, n):
    """the hand's frame wanted: u along the hand, n to its back"""
    u = u / np.linalg.norm(u)
    n = n - u * n.dot(u)
    n = n / np.linalg.norm(n)
    return np.column_stack([u, np.cross(u, n) * s, n])


def finger(pose, s, winkel, daumen):
    """the fingers bent towards the palm (figur_bau.jfs beuge_finger: degrees per joint) and the thumb laid on (beuge_daumen)"""
    r = hand_rahmen(s)
    u, w, n = r[:, 0], r[:, 1], r[:, 2]
    sd = "_l" if s > 0 else "_r"
    for k, (name, _, _, sp) in enumerate(FINGER):
        d = u * np.cos(np.radians(sp)) + w * np.sin(np.radians(sp))
        g = winkel[k]
        pose[f"{name}_01{sd}"] = euler_von(rot(np.cross(n, d), g[0]))
        pose[f"{name}_02{sd}"] = euler_von(rot(np.cross(n, d), g[1]))
        pose[f"{name}_03{sd}"] = euler_von(rot(np.cross(n, d), g[2]))
    d = r @ DAUMEN_D
    d = d / np.linalg.norm(d)
    innen = n * -0.6 - w * 0.8
    innen = innen - d * innen.dot(d)
    innen = innen / np.linalg.norm(innen)
    zum = u - d * u.dot(d)
    zum = zum / np.linalg.norm(zum)
    an, ein, beuge = daumen
    pose[f"thumb_01{sd}"] = euler_von(rot(np.cross(d, innen), ein) @ rot(np.cross(d, zum), an))
    pose[f"thumb_02{sd}"] = euler_von(rot(np.cross(d, innen), beuge[0]))
    pose[f"thumb_03{sd}"] = euler_von(rot(np.cross(d, innen), beuge[1]))


def welt_lage(pose, dreh):
    """bones' rotations and heads in the model (the root turned by dreh)"""
    w, k = lage(pose)
    r = euler(dreh)
    return {b: r @ w[b] for b in w}, {b: r @ k[b] for b in k}


def drall_von(r, achse):
    """the twist (degrees) of a rotation about an axis (the swing-twist split)"""
    ref = np.cross(achse, np.cross(achse, [0.3, 0.7, 0.1]))
    t = np.cross(achse, r @ np.cross(achse, [0.3, 0.7, 0.1]))
    return float(np.degrees(np.arctan2(np.dot(np.cross(ref, t), achse), np.dot(ref, t))))


def arm_ik(pose, dreh, s, hand_w, griff_hand, ziel, pol):
    """the arm of side s so that the point griff_hand (in the hand's frame at rest, from the wrist) of a hand turned to hand_w (model)
    comes to ziel; the elbow towards pol -> how far it stays off (m)"""
    n_ = "_l" if s > 0 else "_r"
    r0 = euler(dreh)
    w, k = welt_lage(pose, dreh)
    schulter = k["upperarm" + n_]
    l1 = np.linalg.norm(ENDE["upperarm" + n_] - KOPF["upperarm" + n_])
    l2 = np.linalg.norm(ENDE["forearm" + n_] - KOPF["forearm" + n_])
    gelenk = ziel - hand_w @ griff_hand
    d = gelenk - schulter
    lang = np.linalg.norm(d)
    dn = d / lang
    reicht = min(max(lang, abs(l1 - l2) + 1e-4), l1 + l2 - 1e-4)
    a = (l1 * l1 - l2 * l2 + reicht * reicht) / (2 * reicht)
    h = np.sqrt(max(l1 * l1 - a * a, 0.0))
    # (the elbow round the line from shoulder to wrist where the forearm comes most in line with the hand: the wrist bends least; never
    # above the shoulder, and towards `pol` where it is all the same)
    e1 = np.cross(dn, [0.0, 1.0, 0.0] if abs(dn[1]) < 0.9 else [1.0, 0.0, 0.0])
    e1 = e1 / np.linalg.norm(e1)
    e2 = np.cross(dn, e1)
    u = hand_w @ (hand_rahmen(s)[:, 0])
    hand = schulter + dn * reicht
    pr = pol - schulter
    df0 = ENDE["forearm" + n_] - KOPF["forearm" + n_]
    df0 = df0 / np.linalg.norm(df0)
    h0 = np.cross(df0, [0, 0, 1])
    h0 = h0 / np.linalg.norm(h0)
    beste = None
    for i in range(48):
        f = np.radians(7.5 * i)
        e = schulter + dn * a + (e1 * np.cos(f) + e2 * np.sin(f)) * h
        df = (hand - e) / np.linalg.norm(hand - e)
        hg = np.cross(e - schulter, df)
        if np.linalg.norm(hg) < 1e-6:
            continue
        # (what the wrist has to bend and twist from there: the hand's turn against the forearm's)
        lokal = (rahmen(df, hg) @ rahmen(df0, h0).T).T @ hand_w
        # (to the side, towards the thumb or away, the wrist bends little; towards the palm or its back more)
        rw, rn = hand_w @ hand_rahmen(s)[:, 1], hand_w @ hand_rahmen(s)[:, 2]
        seite, beuge = abs(np.arctan2(df.dot(rw), df.dot(u))), abs(np.arctan2(df.dot(rn), df.dot(u)))
        kosten = 2.0 * max(0.0, seite - 0.4) + seite + 0.4 * max(0.0, beuge - 0.9) + 0.6 * abs(np.radians(drall_von(lokal, df0))) + 2.0 * max(0.0, (e - schulter)[1] / l1) - 0.05 * (e - schulter).dot(pr) / (l1 * np.linalg.norm(pr))
        if beste is None or kosten < beste[0]:
            beste = (kosten, e)
    ellbogen = beste[1]
    # (the directions in the figure frame before the root's turn: the pose is relative)
    arm(pose, n_, r0.T @ (ellbogen - schulter), r0.T @ (hand - ellbogen))
    # the hand: turned as wanted; half of the twist about the forearm in the forearm
    w, _ = welt_lage(pose, dreh)
    unter = w["forearm" + n_]
    lokal = unter.T @ hand_w
    achse = (ENDE["forearm" + n_] - KOPF["forearm" + n_])
    achse = achse / np.linalg.norm(achse)
    drall = drall_von(lokal, achse)
    pose["forearm" + n_] = ("welt", r0.T @ (w["forearm" + n_] @ rot(achse, drall * 0.65)))
    w, _ = welt_lage(pose, dreh)
    pose["hand" + n_] = ("welt", r0.T @ hand_w)
    w, k = welt_lage(pose, dreh)
    return float(np.linalg.norm(k["hand" + n_] + w["hand" + n_] @ griff_hand - ziel))


# the upper body per stance (figure frame, before the root's turn): the base pose it starts from and its root's turn; aiming, the spine a
# little to the right
BASIS = {"stehen": (dict(STEHEN), [0, 0, 0]), "hocken": (knien(0.0), [0, 0, 0]), "liegen": (liegen(0.0), LIEGT)}
DREH = {"stehen": {"spine_01": [0, -4, 0], "spine_02": [0, -4, 0], "spine_03": [2, -3, 0]}, "liegen": {"spine_01": [-2, -3, 0], "spine_02": [-2, -3, 0], "spine_03": [-3, -2, 0]}}
DREH["hocken"] = {**DREH["stehen"], "pelvis": [0, -6, 0]}
ROHRE = ("panzerfaust_3", "fim_92_stinger")


def kopf_auf(pose, dreh, ziel, frei=20.0):
    """neck and head turned (each by at most `frei` degrees from where they are) so that the right eye comes as near as it can to `ziel`"""
    werte = [pose.get("neck", [0, 0, 0])[:], pose.get("head", [0, 0, 0])[:]]
    start = [werte[0][:], werte[1][:]]

    def weit():
        pose["neck"], pose["head"] = werte[0][:], werte[1][:]
        w, k = welt_lage(pose, dreh)
        return float(np.linalg.norm(k["head"] + w["head"] @ (AUGE_R - KOPF["head"]) - ziel))
    best = weit()
    schritt = 8.0
    while schritt > 0.05:
        besser = False
        for b in range(2):
            for i in range(3):
                for d in (schritt, -schritt):
                    alt = werte[b][i]
                    werte[b][i] = float(np.clip(alt + d, start[b][i] - frei, start[b][i] + frei))
                    f = weit()
                    if f < best - 1e-7:
                        best, besser = f, True
                    else:
                        werte[b][i] = alt
        if not besser:
            schritt /= 2
    weit()
    return best


def oberkoerper(name, haltung, zielt):
    """the upper body holding the weapon: the spine turned to the right (the left shoulder forward) and the weapon nearer the
    middle and back, as little as lets the left hand reach the handguard -> as versuch()"""
    beste = None
    for rueck in (0.0, 0.05, 0.1, 0.15):
        for dreh_r in range(0, 45, 5):
            for mitte in ((0.0,) if name in ROHRE else (0.0, 0.04, 0.08, 0.12, 0.16, 0.2)):
                v = versuch(name, haltung, zielt, dreh_r, (mitte, rueck), False)
                if beste is None or v[2] < beste[0] - 1e-4:
                    beste = (v[2], dreh_r, (mitte, rueck))
                if v[2] < 0.01:
                    break
            if beste[0] < 0.01:
                break
        if beste[0] < 0.01:
            break
    # (the head down onto the stock last: it does not change what the arms reach)
    return versuch(name, haltung, zielt, beste[1], beste[2], True)


def versuch(name, haltung, zielt, dreh_r, mitte, kopf):
    """the upper body holding the weapon with the spine turned right by dreh_r degrees (and the left collarbone forward), the weapon
    (mitte, rueck) metres to the middle and back towards the body -> (pose of the upper body, how far each hand stays off, how far the eye from the sight, the weapon (its
    turn and origin in the model))"""
    m = masse(name)
    basis, dreh = BASIS[haltung]
    pose = {b: v for b, v in basis.items() if not b.startswith(("upperarm", "forearm", "hand"))}
    rohr = name in ROHRE
    if zielt or rohr:
        pose.update(DREH[haltung])
    for b in ("spine_01", "spine_02", "spine_03"):
        e = pose.get(b, [0, 0, 0])
        pose[b] = [e[0], e[1] - dreh_r / 3.0, e[2]]
    pose["clavicle_l"] = [0, dreh_r * 0.25, 0]
    pose["neck"] = [pose.get("neck", [0, 0, 0])[0], dreh_r * 0.5, 0]
    pose["head"] = [pose.get("head", [0, 0, 0])[0], dreh_r * 0.5, 0]
    w, k = welt_lage(pose, dreh)
    schulter = k["upperarm_r"] + np.array([mitte[0], 0.0, -mitte[1]])
    # the weapon: aiming, its stock in the right shoulder's pocket (a tube on top of the shoulder) along the view, the head down onto it;
    # not aiming, a rifle across the body, its muzzle down and to the left; a tube on the shoulder, its muzzle up
    if rohr:
        # (lying, the tube further out on the shoulder: the arms do not come before the face)
        r_w = rot([1, 0, 0], 0.0 if zielt else -10.0)
        o = schulter + (np.array([-0.03, 0.11, 0.0]) if haltung == "liegen" else np.array([0.035, 0.085, 0.0])) - r_w @ m["schulter"]
    elif zielt:
        r_w = np.eye(3)
        o = schulter + np.array([0.05, 0.015, 0.075]) - m["schulter"]
    else:
        r_w = rot([0, 1, 0], 14.0) @ rot([1, 0, 0], 28.0 if haltung != "liegen" else 8.0)
        o = schulter + np.array([0.13, -0.07, 0.06]) - r_w @ m["schulter"]
    # (lying, the neck is back as far as it goes already: the head turns little)
    auge = kopf_auf(pose, dreh, o + r_w @ m["auge"], 6.0 if haltung == "liegen" else 20.0) if zielt and kopf else 0.0
    w, k = welt_lage(pose, dreh)
    # the right hand: its web at the origin, round the grip; the back of the hand to the right
    g = np.radians(m["neig"])
    achse = r_w @ np.array([0, np.cos(g), np.sin(g)])
    # (the hand's axis a little up and to the left: the grip leans back so that the wrist stays straight with the forearm from below)
    u = r_w @ np.array([0.3, 0.15, 0.94])
    rechts = hand_ziel(-1, u, r_w @ np.array([-1.0, -0.1, 0.0])) @ hand_rahmen(-1).T
    griff_r = hand_rahmen(-1) @ np.array([0.07, 0.0, -0.028])
    fehl_r = arm_ik(pose, dreh, -1, rechts, griff_r, o - achse * 0.035, k["upperarm_r"] + np.array([-0.35, -0.6, -0.15]))
    # the left hand: its palm at HAND_L, from the left under the handguard, the fingers round it to the right
    links = hand_ziel(1, r_w @ np.array([-0.4, 0.1, 0.9]), r_w @ np.array([0.8, -0.6, 0.0])) @ hand_rahmen(1).T
    griff_l = hand_rahmen(1) @ np.array([0.055, 0.0, -0.022])
    fehl_l = arm_ik(pose, dreh, 1, links, griff_l, o + r_w @ m["hand_l"], k["upperarm_l"] + np.array([0.25, -0.7, 0.1]))
    finger(pose, -1, [[28, 22, 12], [78, 88, 50], [80, 90, 52], [82, 92, 52]], (28, 46, [18, 14]))
    finger(pose, 1, [[58, 62, 36], [62, 66, 38], [64, 66, 38], [66, 66, 38]], (20, 40, [14, 10]))
    w, k = welt_lage(pose, dreh)
    oben = {b: v for b, v in eulers(pose).items() if not b.startswith(("thigh", "calf", "foot", "toe", "root"))}
    return oben, fehl_r, fehl_l, auge, (w["hand_r"], k["hand_r"], o, r_w)


def griff(name):
    """the weapon's origin and turn in the right hand's frame (the same in every pose)"""
    _, _, _, _, (hw, hk, o, r_w) = oberkoerper(name, "stehen", False)
    return hw.T @ (o - hk), euler_von(hw.T @ r_w)


def schreiben_waffen():
    z = ["// (military wave 2) Die Waffe in den Händen des Soldaten: je Waffe, Haltung und Art (halten: nicht gezielt, zielen) der Oberkörper",
         "// (Euler-Grad je Knochen relativ zum Elternknochen wie haltungen.jfs; Beine und Wurzel nimmt das Spiel aus der Haltung), und wo die Waffe",
         "// in der rechten Hand liegt (griffe: ihr Ursprung und ihre Drehung im Bezug des Knochens hand_r; in jeder Pose derselbe).  Nur Daten:",
         "// geschrieben von apps/game2/tools/soldat_posen.py aus den Punkten der Waffen (../waffen/NAME_masse.jfs), gelesen von game2_core",
         "// soldat.rs, geprüft von soldat.jfs (die Bewegung jeder Pose) und game2 --test soldat (die Hände an der Waffe).", "", "let griffe = {"]
    for name in WAFFEN:
        ort, dreh = griff(name)
        z.append(f"  {name}: {{ort: [{', '.join(f'{x:.4f}' for x in ort)}], dreh: [{', '.join(zahl(x) for x in dreh)}]}},")
    z += ["}", "", "let posen = {"]
    for name in WAFFEN:
        z.append(f"  {name}: {{")
        for haltung in BASIS:
            teile = []
            for art, zielt in (("halten", False), ("zielen", True)):
                oben, fehl_r, fehl_l, auge, _ = oberkoerper(name, haltung, zielt)
                print(f"{name} {haltung} {art}: rechte Hand {fehl_r * 1000:.0f} mm, linke {fehl_l * 1000:.0f} mm, das Auge {auge * 1000:.0f} mm vom Visier")
                teile.append(f"      {art}: {{" + ", ".join(f"{b}: [{', '.join(zahl(x) for x in v)}]" for b, v in oben.items()) + "},")
            z.append(f"    {haltung}: {{")
            z += teile
            z.append("    },")
        z.append("  },")
    z.append("}")
    return "\n".join(z) + "\n"


def main():
    for name, dauer, schritt, keys in CLIPS:
        for i, (t, pose, dreh) in enumerate(keys):
            schub, tief = auflage(pose, dreh)
            print(f"{name}_{i}: wurzel {np.round(schub, 3)}  am Boden: {tief}")
    w = schreiben_waffen()
    if "--zeigen" not in sys.argv:
        ZIEL.write_text(schreiben(), encoding="utf-8", newline="\n")
        ZIEL_W.write_text(w, encoding="utf-8", newline="\n")
        print(ZIEL, ZIEL_W)


main()
