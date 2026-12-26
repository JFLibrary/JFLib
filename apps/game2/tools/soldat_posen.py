"""(military wave 2) the soldier's poses as the game reads them: content/militaer/haltungen.jfs (kneeling, walking crouched, lying,
crawling, lying down and getting up).  The game reads literals only (game2_core soldat.rs, as gang.jfs and fahrer.jfs), so the poses are
worked out here from what one can see in them -- a thigh forward, an upper arm towards a point, an elbow bent about its hinge -- on the
soldier's skeleton (content/militaer/soldat_masse.jfs) and written as Euler
degrees per bone relative to its parent (x, then y, then z: gang.rs euler()).  Each key gets the root's shift (wurzel) that puts its pelvis
over the figure's place and its lowest point of contact (auflage) on the ground: the game does the same every frame, modeltool's checks
(content/militaer/soldat.jfs: fit and motion of every key) take it from here.

The weapons in his hands (content/militaer/waffenhaltung.jfs) are searched pose by pose (below: "holding a weapon"), with the weapons'
surfaces and the soldier's from modeltool, and checked by modeltool's motion and fit checks; a pose they find something in is searched
again, tamer or further from the body.

    python apps/game2/tools/soldat_posen.py [--jobs 6] [--modeltool build/win/modeltool.exe]   write both files (about an hour and a half)
    python apps/game2/tools/soldat_posen.py --nur mg5,g28     only these weapons' poses, the others as the last run left them (--weiter: go on where it broke off)
    python apps/game2/tools/soldat_posen.py --von build/soldat_posen/stand.json   after a change of the body: begin at the poses of an earlier run
    python apps/game2/tools/soldat_posen.py .. --fort  go on with a run that was broken off
    python apps/game2/tools/soldat_posen.py --pruefen  only modeltool's checks of the poses as they are written: 0 findings
    python apps/game2/tools/soldat_posen.py --zeigen   only print each key's contacts (what touches the ground) and the searches
"""
import os
import sys
from pathlib import Path

# (the searches run side by side: one thread each)
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
ZIEL = ROOT / "apps/game2/content/militaer/haltungen.jfs"

# ---- the skeleton at rest (figure frame: +z forward, +x the figure's left): content/militaer/soldat_masse.jfs, without the face and the fingers
def _skelett():
    import re
    t = (ROOT / "apps/game2/content/militaer/soldat_masse.jfs").read_text(encoding="utf-8")
    alle = [(m[1], m[2], *([float(x) for x in v.split(",")] for v in (m[3], m[4]))) for m in re.finditer(r'^  \["(\w+)", (?:"(\w+)"|nil), \[([^\]]*)\], \[([^\]]*)\]\],', t, re.M)]
    return [k for k in alle if not k[0].startswith(("jaw", "eye", "pinky", "ring", "middle", "index", "thumb"))], {k[0]: np.array(k[2]) for k in alle}


KNOCHEN, ALLE_KOEPFE = _skelett()
EL = {k[0]: k[1] for k in KNOCHEN}
KOPF = {k[0]: np.array(k[2], float) for k in KNOCHEN}
ENDE = {k[0]: np.array(k[3], float) for k in KNOCHEN}
KNOCHEN_NR = {k[0]: i for i, k in enumerate(KNOCHEN)}
RUHE = np.array([k[2] for k in KNOCHEN], float)

# ---- what can touch the ground (bone, point at rest): soles (gang.jfs), knee pads, the front of boots, thighs, belt and pouches, belly, chest, the
# elbows, the forearms and the hands (measured on content/vorlagen/soldaten: tools/soldat_vorlagen.py)
AUFLAGE = {}
for s, n in ((1, "_l"), (-1, "_r")):
    AUFLAGE["foot" + n] = [[s * 0.112, 0.0, -0.085], [s * 0.112, 0.0, 0.11], [s * 0.125, 0.085, 0.1]]
    AUFLAGE["toe" + n] = [[s * 0.113, 0.0, 0.162], [s * 0.113, 0.03, 0.174]]
    # (the knee pad bends with the knee: under a bent one its cup lies nearer to the bone than at rest)
    AUFLAGE["calf" + n] = [[s * 0.106, 0.51, 0.085], [s * 0.115, 0.3, 0.058]]
    AUFLAGE["thigh" + n] = [[s * 0.106, 0.72, 0.088], [s * 0.081, 0.834, 0.117]]
    AUFLAGE["upperarm" + n] = [[s * 0.352, 1.185, -0.082]]
    AUFLAGE["forearm" + n] = [[s * 0.344, 1.158, -0.082], [s * 0.382, 1.105, -0.064], [s * 0.495, 0.992, -0.033], [s * 0.517, 1.005, -0.005]]
    AUFLAGE["hand" + n] = [[s * 0.551, 0.914, 0.028], [s * 0.499, 0.957, -0.029], [s * 0.5, 0.926, -0.025]]
AUFLAGE["pelvis"] = [[0.0, 0.9, 0.125], [0.0, 1.0, 0.138]]
AUFLAGE["spine_01"] = [[0.0, 1.08, 0.125], [0.032, 1.11, 0.203]]
AUFLAGE["spine_02"] = [[0.0, 1.18, 0.203]]
AUFLAGE["spine_03"] = [[0.0, 1.38, 0.162]]
AUFLAGE["head"] = [[0.0, 1.6, 0.122]]


def kreuz(a, b):
    """np.cross for two vectors (a tenth of its time: the arms' search asks for tens of thousands)"""
    (ax, ay, az), (bx, by, bz) = a, b
    return np.array([ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx])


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
    return np.column_stack([d, h, kreuz(d, h)])


def arm(pose, n, d_ober, d_unter, w_hand=None):
    """an arm by its two directions (figure frame): the elbow a hinge as at rest (figur_bau.jfs, _scharnier)"""
    du0 = ENDE["upperarm" + n] - KOPF["upperarm" + n]
    df0 = ENDE["forearm" + n] - KOPF["forearm" + n]
    h0 = kreuz(df0, [0, 0, 1])
    h0 = h0 / np.linalg.norm(h0)
    du, df = np.asarray(d_ober, float), np.asarray(d_unter, float)
    h = kreuz(du, df)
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
    # (the fingers are not in KNOCHEN: their turns are relative to the hand already)
    for name, v in pose.items():
        if name not in out and not isinstance(v, tuple):
            out[name] = v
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
         "thigh_l": [-89, 2, 7], "calf_l": [94, 0, 0], "foot_l": [-3, 0, -3],
         "thigh_r": [8, -2, -6], "calf_r": [100.5, 0, 0], "foot_r": [-22, 0, 0], "toe_r": [-56, 0, 0]}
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
    # (the elbows ahead of the shoulders and wide beside them, so that chest and belly are down on the ground too: steep below the shoulders they
    # held the whole body 12 cm above it; the forearms forward and in, the hands before the head)
    arm(p, "_l", [0.5, 0.62, 0.6], [-0.55, 0.83, 0.08])
    arm(p, "_r", [-0.5, 0.62, 0.6], [0.55, 0.83, 0.08])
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
        arm(p, l, [0.42 * s, 0.74, 0.52], [-0.42 * s, 0.9, 0.08])
        arm(p, r, [-0.6 * s, 0.55, 0.58], [0.62 * s, 0.78, 0.05])
    else:
        p["thigh_l"], p["calf_l"], p["foot_l"] = [-16, 26, 14], [24, 0, 0], [30, 0, 0]
        p["thigh_r"], p["calf_r"], p["foot_r"] = [-16, -26, -14], [24, 0, 0], [30, 0, 0]
        arm(p, "_l", [0.5, 0.62, 0.6], [-0.55, 0.83, 0.08])
        arm(p, "_r", [-0.5, 0.62, 0.6], [0.55, 0.83, 0.08])
    return p


def kniend_beide():
    """on both knees, the body upright, the hands going down (lying down, the first key)"""
    p = {"spine_01": [10, 0, 0], "spine_02": [8, 0, 0], "spine_03": [6, 0, 0], "neck": [-6, 0, 0], "head": [-6, 0, 0],
         "thigh_l": [-12, 0, 5], "calf_l": [112.5, 0, 0], "foot_l": [-30, 0, 0], "toe_l": [-50, 0, 0],
         "thigh_r": [-12, 0, -5], "calf_r": [112.5, 0, 0], "foot_r": [-30, 0, 0], "toe_r": [-50, 0, 0]}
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
# Per weapon, stance and way of holding it the upper body, found by a search over what one sees in a shooter: the spine turned to the
# right (the left shoulder forward; lying, the chest and the body turned about the vertical) and bent forward (lying: the chest raised),
# the head aiming with the right eye on the sight's line (content/waffen/WAFFE.md: auge to ziel, along the view), holding looking ahead,
# the weapon where that puts it, both arms reaching it (two bones, the elbow where the wrist bends least).  Aiming, the stock lies in the
# right shoulder's pocket (a tube on the shoulder); holding, a rifle points ahead and down from the pocket, a tube rests on the shoulder,
# the muzzle a little up.  The search keeps out what the motion check (soldat.jfs --bewegung) and the fit check of the soldier with the
# weapon in his hand (soldat.jfs --param waffe=NAME) would find: the joints' ranges as modeltool measures them (motion.rs default_range,
# split_turn), the weapon clear of head, body, arms and legs (the soldier's own surface, skinned into the pose, against the weapon's; the
# stock may press into the pocket, the cheek lie on the stock), the arms clear of the head, the weapon above the ground.  The right hand is turned
# exactly as the grip asks: so the weapon's place in the right hand's frame is the same in every pose (griffe), and the game puts the
# weapon there (soldat.rs: waffe_iso).  The weapons' surfaces come from modeltool (their glTF, joints at rest).

def faust():
    """the fingers round a bar as the driver's round the steering wheel's rim (content/spiel/fahrer.jfs, checked by fahrer_probe.jfs)"""
    import re
    t = (ROOT / "apps/game2/content/spiel/fahrer.jfs").read_text(encoding="utf-8")
    zeile = next(z for z in t.splitlines() if "{lenkung: 0," in z)
    return {b: [float(x) for x in v.split(",")] for b, v in re.findall(r"((?:index|middle|ring|pinky|thumb)_0[123]_[lr]): \[([^\]]*)\]", zeile)}


FAUST = faust()
WAFFEN = ["g95", "g36", "m4a1", "mp7a2", "mg5", "g28", "hk69a1", "panzerfaust_3", "fim_92_stinger",
          # (the model list)
          "ak_12", "pkp_petscheneg", "m870", "m1014", "g95sd", "mp7sd", "p8", "rgw_90", "rpg_29", "9k338_igla_s",
          "hk416_f", "ak_74m", "l85a3", "hk416_f_sd", "m4a1_sd", "ak_12_sd", "l85a3_sd", "maljuk_sd",
          "mk_18_cqbr", "pp_2000", "aks_74u", "l22a2", "hk416_f_c", "m240b", "pkm", "l7a2_gpmg", "mag_58",
          "m110a1", "swdm", "uar_10", "l129a1", "scar_h_pr", "saiga_12k", "m17", "mp_443_gratsch", "fort_17", "l131a1", "glock_17_fr",
          "m320_glm", "l123a3", "hk269_f", "gp_34", "gp_25", "at4_cs", "fgm_148_javelin", "rpg_7w", "nlaw", "piorun", "starstreak_hvm"]
# a weapon held like another one: its search begins at that one's poses (one start, near it) instead of the general starts; where all the
# points of the hold are the same (a suppressor before the same rifle), it takes that one's poses as they are.  The checks are the same for
# all, and a pose they find something in is searched from the general starts
WIE = {"hk416_f": "m4a1", "ak_74m": "ak_12", "hk416_f_sd": "hk416_f", "m4a1_sd": "m4a1", "ak_12_sd": "ak_12", "l85a3_sd": "l85a3", "maljuk_sd": "l85a3",
       "mk_18_cqbr": "m4a1", "pp_2000": "mp7a2", "aks_74u": "ak_74m", "hk416_f_c": "hk416_f", "pkm": "pkp_petscheneg", "l7a2_gpmg": "pkp_petscheneg",
       "mag_58": "l7a2_gpmg", "m110a1": "g28", "swdm": "g28", "uar_10": "g28", "l129a1": "g28", "scar_h_pr": "g28", "saiga_12k": "ak_74m",
       "m17": "p8", "mp_443_gratsch": "p8", "fort_17": "p8", "l131a1": "p8", "glock_17_fr": "l131a1",
       "m320_glm": "hk69a1", "l123a3": "hk69a1", "hk269_f": "m320_glm", "gp_34": "ak_12", "gp_25": "ak_74m", "at4_cs": "rgw_90",
       "fgm_148_javelin": "panzerfaust_3", "rpg_7w": "panzerfaust_3", "nlaw": "at4_cs", "piorun": "9k338_igla_s", "starstreak_hvm": "9k338_igla_s"}
ZIEL_W = ROOT / "apps/game2/content/militaer/waffenhaltung.jfs"
AUGE_R = ALLE_KOEPFE["eye_r"]
ROHRE = ("panzerfaust_3", "fim_92_stinger", "rgw_90", "rpg_29", "9k338_igla_s", "at4_cs", "fgm_148_javelin", "rpg_7w", "nlaw", "piorun", "starstreak_hvm")
# (the left hand round a grip that stands down from the weapon, not under a handguard)
SENKRECHT = ("mp7a2", "mp7sd", "panzerfaust_3", "rgw_90", "rpg_7w", "pp_2000", "l22a2", "m320_glm", "l123a3", "hk269_f", "gp_34", "gp_25", "fgm_148_javelin")
# (no stock: before the eye with the arms stretched, both hands round the grip; not aimed before the belly, the muzzle down)
PISTOLEN = ("p8", "m17", "mp_443_gratsch", "fort_17", "l131a1", "glock_17_fr")
VORM_BAUCH = np.array([-0.01, 1.22, 0.312])
# aiming the stock's pad lies here, on the vest before the right shoulder's joint; a tube's support on top of the shoulder (spine_03)
TASCHE = np.array([-0.115, 1.45, 0.114])
SCHULTER_OBEN = np.array([-0.165, 1.507, -0.005])


def masse(name):
    """the points of a weapon's file (literals: one line each)"""
    import re
    t = (ROOT / f"apps/game2/content/waffen/{name}_masse.jfs").read_text(encoding="utf-8")
    v = lambda k: np.array([float(x) for x in re.search(rf"^let {k} = \[([^\]]*)\]", t, re.M).group(1).split(",")])
    vis = re.search(r"name: \"([^\"]*)\", auge: \[([^\]]*)\], ziel: \[([^\]]*)\]", t)
    auge, ziel = (np.array([float(x) for x in vis.group(k).split(",")]) for k in (2, 3))
    neig = float(re.search(r"^let GRIFF_NEIGUNG = ([-0-9.]+)", t, re.M).group(1))
    return {"hand_l": v("HAND_L"), "schulter": v("SCHULTER"), "auge": auge, "ziel": ziel, "neig": neig, "fernrohr": vis.group(1) == "Zielfernrohr"}


def glb_teile(pfad):
    """the meshes of a glTF file modeltool wrote (the model's frame, joints at rest): (name, points, triangles, weights per bone or None),
    points at the same place welded"""
    import json
    import struct
    b = pfad.read_bytes()
    n = struct.unpack_from("<I", b, 12)[0]
    j = json.loads(b[20:20 + n])
    daten = b[28 + n:]
    typ = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
    breite = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}

    def lesen(i):
        a = j["accessors"][i]
        bv = j["bufferViews"][a["bufferView"]]
        d, k = np.dtype(typ[a["componentType"]]), breite[a["type"]]
        schritt = bv.get("byteStride", d.itemsize * k)
        ab = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        roh = np.ndarray((a["count"], k), dtype=d, buffer=daten, offset=ab, strides=(schritt, d.itemsize)).copy()
        return roh / np.iinfo(d).max if a.get("normalized") else roh

    namen = [KNOCHEN_NR.get(j["nodes"][i]["name"], -1) for i in j["skins"][0]["joints"]] if j.get("skins") else []
    # (the fingers go with the hand: the parts measured here do not hang on them)
    namen = [k if k >= 0 else 0 for k in namen]
    out = []
    for m in j["meshes"]:
        pr = m["primitives"][0]
        pos = lesen(pr["attributes"]["POSITION"]).astype(float)
        tri = lesen(pr["indices"]).astype(int).reshape(-1, 3)
        _, erst, nach = np.unique(np.round(pos, 6), axis=0, return_index=True, return_inverse=True)
        gew = None
        if "JOINTS_0" in pr["attributes"]:
            jo, we = lesen(pr["attributes"]["JOINTS_0"]).astype(int), lesen(pr["attributes"]["WEIGHTS_0"]).astype(float)
            gew = np.zeros((len(pos), len(KNOCHEN)))
            for k in range(4):
                np.add.at(gew, (np.arange(len(pos)), np.array(namen)[jo[:, k]]), we[:, k])
            gew = gew[erst] / gew[erst].sum(axis=1, keepdims=True)
        out.append((m["name"], pos[erst], nach.reshape(-1)[tri], gew))
    return out


def gebaut(script, out, dateien):
    """modeltool's glTF of a script, built again when one of the files is newer"""
    import subprocess
    glb = ROOT / "build/soldat_posen" / out / "model.glb"
    if not glb.exists() or glb.stat().st_mtime < max(p.stat().st_mtime for p in dateien):
        subprocess.run([str(modeltool()), script, "--no-images", "--out", str(glb.parent)], cwd=ROOT, check=True, capture_output=True)
    return glb


def abtasten(pos, tri, gew, weit):
    """points over the triangles, no further apart than `weit`: the corners and a grid inside each -> (points, weights)"""
    lang = np.max([np.linalg.norm(pos[tri[:, a]] - pos[tri[:, b]], axis=1) for a, b in ((0, 1), (1, 2), (2, 0))], axis=0)
    ps, gs = [pos], [gew]
    for n in np.unique(np.ceil(lang / weit).astype(int)):
        t = tri[np.ceil(lang / weit).astype(int) == n]
        for a in range(n + 1):
            for b in range(n + 1 - a):
                if max(a, b, n - a - b) == n:
                    continue
                u = np.array([a, b, n - a - b]) / n
                ps.append(np.einsum("k,tkc->tc", u, pos[t]))
                if gew is not None:
                    gs.append(np.einsum("k,tkc->tc", u, gew[t]))
    return np.vstack(ps), None if gew is None else np.vstack(gs)


def duenn(p, weit):
    """which of the points to keep: one in every cube of `weit`"""
    return np.sort(np.unique(np.round(p / weit).astype(int), axis=0, return_index=True)[1])


class Tiefen:
    """how deep a point lies in closed parts, on a grid in their rest frame: per cell the depth below a part's surface less what the part
    allows, the most of all parts (0 outside)"""

    def __init__(self, teile, h):
        self.h = h
        self.lo = np.min([p.min(axis=0) for _, p, _, _, _ in teile], axis=0) - 2 * h
        hi = np.max([p.max(axis=0) for _, p, _, _, _ in teile], axis=0) + 2 * h
        self.n = np.ceil((hi - self.lo) / h).astype(int) + 1
        self.t = np.zeros(self.n, dtype=np.float32)
        for _, p, tri, _, frei in teile:
            a = np.maximum(np.floor((p.min(axis=0) - self.lo) / h).astype(int) - 1, 0)
            e = np.minimum(np.ceil((p.max(axis=0) - self.lo) / h).astype(int) + 2, self.n)
            innen = self._innen(p, tri, a, e)
            d = np.maximum(self._abstand(innen) - frei, 0.0)
            s = tuple(slice(x, y) for x, y in zip(a, e))
            self.t[s] = np.maximum(self.t[s], d)

    def _innen(self, p, tri, a, e):
        """the cells of a box inside the closed part: along each line in z the crossings of its triangles, in
        less out (a part may be several bodies stuck into each other: J4FF's weapons)"""
        h, (nx, ny, nz) = self.h, e - a
        wechsel = np.zeros((nx, ny, nz + 1), dtype=np.int32)
        # (the lines a hair beside the cells' middles: no line through an edge)
        q = (p - self.lo) / h - a - np.array([0.00137, 0.00211, 0.0])
        for t in q[tri]:
            x0, y0 = np.maximum(np.ceil(t[:, :2].min(axis=0)).astype(int), 0)
            x1, y1 = np.minimum(np.floor(t[:, :2].max(axis=0)).astype(int) + 1, [nx, ny])
            if x0 >= x1 or y0 >= y1:
                continue
            gx, gy = np.meshgrid(np.arange(x0, x1), np.arange(y0, y1), indexing="ij")
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
            f = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
            if abs(f) < 1e-12:
                continue
            u = ((gx - ax) * (cy - ay) - (cx - ax) * (gy - ay)) / f
            v = ((bx - ax) * (gy - ay) - (gx - ax) * (by - ay)) / f
            drin = (u >= 0) & (v >= 0) & (u + v <= 1)
            z = np.clip(np.ceil(az + u * (bz - az) + v * (cz - az)), 0, nz).astype(int)
            np.add.at(wechsel, (gx[drin], gy[drin], z[drin]), -1 if f > 0 else 1)
        return np.cumsum(wechsel, axis=2)[:, :, :nz] != 0

    def _abstand(self, innen):
        """each inner cell's distance to the next outer one less half a cell (the exact distance transform, axis by axis, up to 8 cm)"""
        r = int(0.08 / self.h)
        d = np.where(innen, 1e6, 0.0).astype(np.float32)
        for achse in range(3):
            best = d.copy()
            for k in range(1, min(r, innen.shape[achse] - 1) + 1):
                vor = [slice(None)] * 3
                nach = [slice(None)] * 3
                vor[achse], nach[achse] = slice(k, None), slice(None, -k)
                np.minimum(best[tuple(vor)], d[tuple(nach)] + k * k, out=best[tuple(vor)])
                np.minimum(best[tuple(nach)], d[tuple(vor)] + k * k, out=best[tuple(nach)])
            d = best
        return np.maximum(np.sqrt(np.minimum(d, r * r)) - 0.5, 0.0) * self.h * innen

    def __call__(self, punkte):
        """the depths at points of the rest frame, linear between the cells"""
        q = (punkte - self.lo) / self.h
        out = np.zeros(len(punkte))
        drin = np.flatnonzero(np.all((q >= 0) & (q < self.n - 1), axis=1))
        q = q[drin]
        i = q.astype(int)
        f = q - i
        w = np.zeros(len(q))
        for a in (0, 1):
            for b in (0, 1):
                for c in (0, 1):
                    g = np.abs(1 - a - f[:, 0]) * np.abs(1 - b - f[:, 1]) * np.abs(1 - c - f[:, 2])
                    w += g * self.t[i[:, 0] + a, i[:, 1] + b, i[:, 2] + c]
        out[drin] = w
        return out


# ---- the soldier's surface as the fit check sees it: how deep the weapon may lie in each part (soldat.jfs declares a little more: 5 mm of
# the cheek, 12 mm of the chin strap and the headset on it, 20 mm of the clothes at the shoulder; the rest nothing, the check's own tolerance is 3 mm); the gloves are
# the hands' matter
FREI = {"s0 haut kopf": 0.002, "s0 ausr kinnriemen": 0.006, "s0 ausr sprechhaube": 0.006, "s0 weste weste": 0.014, "s0 weste platten": 0.014, "s0 weste seitenplatten": 0.014,
        "s0 weste nackenschutz": 0.014, "s0 tarn jacke": 0.014, "s0 tasche taschen_magazin": 0.006, "s0 tasche taschen_gurt": 0.006}


def erlaubt(name):
    return FREI.get(name, 0.0)


def zugedeckt(pos, tri):
    """the triangles with every hole closed by a fan (his jacket is open at neck and cuffs, a pouch where it lies on the vest): only to know what is
    inside"""
    kanten = np.vstack([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
    gegen = {(b, a) for a, b in kanten.tolist()}
    offen = {}
    for a, b in kanten.tolist():
        if (a, b) not in gegen:
            offen.setdefault(b, []).append(a)
    neu = []
    while offen:
        a = next(iter(offen))
        ring = [a]
        while ring[-1] in offen:
            k = offen[ring[-1]]
            ring.append(k.pop())
            if not k:
                del offen[ring[-2]]
            if ring[-1] == ring[0]:
                break
        neu += [[ring[0], ring[i], ring[i + 1]] for i in range(1, len(ring) - 1) if ring[i + 1] != ring[0]]
    return np.vstack([tri, np.array(neu, int).reshape(-1, 3)])


class Koerper:
    """the soldier's parts (soldat.jfs): their surface as points with weights, the depths inside them at rest and there the weights"""

    def __init__(self):
        d = ROOT / "apps/game2/content"
        dateien = [d / "militaer/soldat.jfs", d / "militaer/soldat_koerper.jfs", d / "militaer/soldat_masse.jfs", *(d / "vorlagen/soldaten").glob("*.haut")]
        teile = [t for t in glb_teile(gebaut("apps/game2/content/militaer/soldat.jfs", "soldat", dateien)) if t[0] not in ("s0 ausr handschuhe", "s0 haut finger")]
        ps, gs, fs = [], [], []
        for name, pos, tri, gew in teile:
            p, g = abtasten(pos, tri, gew, 0.010)
            # (the small parts closer: an ear, the strap)
            i = duenn(p, 0.004 if np.ptp(pos, axis=0).max() < 0.2 else 0.009)
            p, g = p[i], g[i]
            ps.append(p)
            gs.append(g)
            fs.append(np.full(len(p), erlaubt(name)))
        self.punkte, self.gewicht, self.frei = np.vstack(ps), np.vstack(gs), np.concatenate(fs)
        self.tiefen = Tiefen([(n, p, zugedeckt(p, t), None, erlaubt(n)) for n, p, t, _ in teile], 0.004)
        # (blocks of points: cubes of 6 cm, their middle's weights; 9 cm more for how far one spreads)
        _, self.block = np.unique(np.round(self.punkte / 0.06).astype(int), axis=0, return_inverse=True)
        self.block = self.block.reshape(-1)
        zahl_ = np.bincount(self.block)[:, None]
        self.block_mitte = np.stack([np.bincount(self.block, self.punkte[:, a]) for a in range(3)], axis=1) / zahl_
        self.block_gewicht = np.stack([np.bincount(self.block, self.gewicht[:, b]) for b in range(len(KNOCHEN))], axis=1) / zahl_
        self.block_weit = 0.09
        # (each cell's weights: those of the next point of the surface, on a grid of 1.2 cm)
        self.h = 0.012
        self.lo = self.tiefen.lo
        self.n = np.ceil(self.tiefen.n * self.tiefen.h / self.h).astype(int) + 1
        zellen = np.stack(np.meshgrid(*[np.arange(k) for k in self.n], indexing="ij"), axis=-1).reshape(-1, 3)
        q = self.lo + zellen * self.h
        nah = np.flatnonzero(self.tiefen(q) > 0)
        # (a cell at the surface counts too)
        maske = np.zeros(self.n, dtype=bool)
        maske[tuple(zellen[nah].T)] = True
        i = np.round((self.punkte - self.lo) / self.h).astype(int)
        maske[tuple(i.T)] = True
        nah = np.flatnonzero(maske.reshape(-1))
        ober = np.vstack([t[1] for t in teile])
        gew = np.vstack([t[3] for t in teile])
        self.zelle = np.full(int(np.prod(self.n)), -1, dtype=int)
        naechste = np.concatenate([np.argmin(((q[c][:, None] - ober[None]) ** 2).sum(axis=2), axis=1) for c in np.array_split(nah, max(1, len(nah) // 200))])
        self.zelle[nah] = naechste
        self.zell_gewicht = np.vstack([gew, np.zeros(gew.shape[1])])
        self.knochen = [b for b in range(len(KNOCHEN)) if gew[:, b].max() > 0.05]
        # (per bone the cells it carries, and the box about them: most points are out at the first look)
        self.traegt = {b: np.append(gew[:, b] > 0.15, False)[self.zelle] for b in self.knochen}
        self.kasten = {}
        for b, da in self.traegt.items():
            z = np.stack(np.unravel_index(np.flatnonzero(da), self.n), axis=1)
            self.kasten[b] = (self.lo + (z.min(axis=0) - 0.5) * self.h, self.lo + (z.max(axis=0) + 0.5) * self.h) if len(z) else None

    def tiefe(self, punkte, w, k):
        """how much deeper than allowed points (the figure's frame) lie in the posed soldier: each point taken back to rest by each bone
        near it, then by the weights it finds there (the inverse of the skinning), counted where that comes back to it"""
        r = np.array([w[b[0]] for b in KNOCHEN])
        o = np.array([k[b[0]] for b in KNOCHEN])
        tief = np.zeros(len(punkte))
        lo, hi = punkte.min(axis=0), punkte.max(axis=0)
        m0, weit0 = (lo + hi) / 2, float(np.linalg.norm(hi - lo)) / 2
        for b in self.knochen:
            if self.kasten[b] is None:
                continue
            # (the ball about the points against the bone's box)
            a, e = self.kasten[b]
            m = (m0 - o[b]) @ r[b] + RUHE[b]
            if np.any(m < a - weit0) or np.any(m > e + weit0):
                continue
            q = (punkte - o[b]) @ r[b] + RUHE[b]
            i = np.flatnonzero(np.all((q > a) & (q < e), axis=1))
            q = q[i]
            for _ in range(3):
                z = self._zelle(q)
                da = (z >= 0) & self.traegt[b][z]
                i, q, z = i[da], q[da], z[da]
                if len(i) == 0:
                    break
                g = self.zell_gewicht[self.zelle[z]]
                m = np.einsum("pb,bij->pij", g, r)
                v = np.einsum("pb,bi->pi", g, o - np.einsum("bij,bj->bi", r, RUHE))
                q = np.linalg.solve(m, (punkte[i] - v)[:, :, None])[:, :, 0]
            if len(i):
                np.maximum.at(tief, i, self.tiefen(q))
        return tief

    def _zelle(self, q):
        """the cell each point of the rest frame lies in, -1 outside"""
        i = np.round((q - self.lo) / self.h).astype(int)
        drin = np.all((i >= 0) & (i < self.n), axis=1)
        return np.where(drin, (i[:, 0] * self.n[1] + i[:, 1]) * self.n[2] + i[:, 2], -1)

    def gestellt(self, w, k, lo, hi):
        """the surface's points in the pose, those in the box (lo, hi) -> (points, what each part allows)"""
        # (whole blocks first: one far from the box is left out)
        r = np.array([w[b[0]] for b in KNOCHEN])
        v = np.array([k[b[0]] for b in KNOCHEN]) - np.einsum("bij,bj->bi", r, RUHE)
        mitte = np.einsum("nb,nbi->ni", self.block_gewicht, np.einsum("bij,nj->nbi", r, self.block_mitte) + v)
        nah = np.all((mitte > lo - self.block_weit) & (mitte < hi + self.block_weit), axis=1)
        i = np.flatnonzero(nah[self.block])
        g = self.gewicht[i]
        out = np.zeros((len(i), 3))
        for b in self.knochen:
            n = np.flatnonzero(g[:, b] > 0)
            if len(n):
                out[n] += g[n, b, None] * (self.punkte[i[n]] @ r[b].T + v[b])
        return out, self.frei[i]


class Waffe:
    """a weapon's surface as points (joints at rest) and the depths inside its closed parts"""

    @staticmethod
    def netz(name):
        d = ROOT / "apps/game2/content/waffen"
        return gebaut(f"apps/game2/content/waffen/{name}.jfs", name, [*d.glob("*.jfs"), *d.parent.glob("vorlagen/waffen/*.cell")])

    def __init__(self, name):
        teile = glb_teile(self.netz(name))
        p = np.vstack([abtasten(pos, tri, None, 0.012)[0] for _, pos, tri, _ in teile])
        self.punkte = p[duenn(p, 0.009)]
        zu = [(n, pos, tri, None, 0.0) for n, pos, tri, _ in teile if geschlossen(tri)]
        self.tiefen = Tiefen(zu, 0.003)


def geschlossen(tri):
    """a closed surface: every edge has an even number of triangles (four where a bevel folds onto itself, as on the stocks)"""
    k = np.sort(np.vstack([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]]), axis=1)
    return bool(np.all(np.unique(k, axis=0, return_counts=True)[1] % 2 == 0))


# ---- the head and helmet as ellipsoids (bone, centre, half axes), for the arms' distance from them
KOERPER_E = [("head", [0.0, 1.675, 0.0], [0.09, 0.118, 0.108]), ("head", [0.0, 1.725, -0.012], [0.115, 0.092, 0.142])]


def am_kopf(punkte, w, k, extra):
    """how deep each point lies in head and helmet, both `extra` metres thicker"""
    tief = np.zeros(len(punkte))
    for b, c, r in KOERPER_E:
        lokal = (punkte - k[b]) @ w[b] + KOPF[b] - np.array(c)
        q = np.linalg.norm(lokal / (np.array(r) + extra), axis=1)
        tief = np.maximum(tief, (1.0 - q) * (min(r) + extra))
    return tief


# ---- the joints' ranges as modeltool's motion check measures them (motion.rs: default_range, split_turn; RANGE_SLACK 2 degrees)
def _richtung(b):
    d = ENDE[b] - KOPF[b]
    return d / np.linalg.norm(d)


def _handflaeche(n):
    """the palm's direction at rest (motion.rs Body::palm: along the hand across to the thumb's root)"""
    s = 1.0 if n == "_l" else -1.0
    u = _richtung("hand" + n)
    t = ALLE_KOEPFE["thumb_01" + n] - ALLE_KOEPFE["hand" + n]
    t = t - u * t.dot(u)
    p = kreuz(u, t) * s
    return p / np.linalg.norm(p)


# per bone: its rest direction, its front, the most it bends to the front, back, to the side, about itself
GRENZEN = {}
for _n in ("_l", "_r"):
    GRENZEN["hand" + _n] = (_richtung("hand" + _n), _handflaeche(_n), (80.0, 70.0, 35.0, 30.0))
    GRENZEN["forearm" + _n] = (_richtung("forearm" + _n), np.array([0.0, 0.0, 1.0]), (150.0, 10.0, 15.0, 90.0))
# what the search keeps clear of the ranges (degrees); a right elbow bent further than this loses the sleeve's cross-section (Linear Blend
# Skinning), modeltool calls it a collapse
RAND = 4.0
ELLBOGEN = 128.0


def hand_rahmen(s):
    """the hand's frame at rest (figur_bau.jfs _rahmen): along the forearm, to the thumb, to the back of the hand (columns)"""
    n_ = "_l" if s > 0 else "_r"
    u = ENDE["forearm" + n_] - KOPF["forearm" + n_]
    u = u / np.linalg.norm(u)
    n = kreuz([0, 0, 1], u)
    n = n / np.linalg.norm(n) * s
    w = kreuz(u, n) * s
    return np.column_stack([u, w, n])


def hand_ziel(s, u, n):
    """the hand's frame wanted: u along the hand, n to its back"""
    u = u / np.linalg.norm(u)
    n = n - u * n.dot(u)
    n = n / np.linalg.norm(n)
    return np.column_stack([u, kreuz(u, n) * s, n])


def welt_lage(pose, dreh):
    """bones' rotations and heads in the model (the root turned by dreh)"""
    w, k = lage(pose)
    r = euler(dreh)
    return {b: r @ w[b] for b in w}, {b: r @ k[b] for b in k}


def ueber_viele(name, r):
    """how far local turns (..., 3, 3) of a bone are beyond its range less RAND (degrees, 0 inside): each split into bend toward the front,
    sideways and twist about the bone's rest direction (motion.rs split_turn)"""
    u, vorn, (b, z, s, d) = GRENZEN[name]
    # (the turn's quaternion up to its length: the largest of the four ways to take it from the matrix)
    m = [[r[..., i, j] for j in range(3)] for i in range(3)]
    k = np.stack([1 + m[0][0] + m[1][1] + m[2][2], 1 + m[0][0] - m[1][1] - m[2][2], 1 - m[0][0] + m[1][1] - m[2][2], 1 - m[0][0] - m[1][1] + m[2][2]], axis=-1)
    wx, wy, wz = m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]
    xy, xz, yz = m[1][0] + m[0][1], m[0][2] + m[2][0], m[2][1] + m[1][2]
    q = np.stack([np.stack([k[..., 0], wx, wy, wz], -1), np.stack([wx, k[..., 1], xy, xz], -1), np.stack([wy, xy, k[..., 2], yz], -1), np.stack([wz, xz, yz, k[..., 3]], -1)], -2)
    q = np.take_along_axis(q, np.argmax(k, axis=-1)[..., None, None], axis=-2)[..., 0, :]
    p, w = q[..., 1:] @ u, q[..., 0]
    vz = np.where(w < 0, -1.0, 1.0)
    dreh = 2.0 * np.degrees(np.arctan2(p * vz, w * vz))
    oben = r @ u
    fp = vorn - u * vorn.dot(u)
    fp = fp / np.linalg.norm(fp)
    seite = np.degrees(np.arcsin(np.clip(oben @ kreuz(u, fp), -1, 1)))
    beuge = np.degrees(np.arctan2(oben @ fp, oben @ u))
    n = lambda v: np.maximum(0.0, v + RAND)
    return n(beuge - b) + n(-beuge - z) + n(np.abs(seite) - s) + n(np.abs(dreh) - d)


def rahmen_viele(d, df, du=None):
    """rahmen(d, hinge) for arrays, the hinge across the upper arm and the forearm"""
    h = np.cross(d, df) if du is None else np.cross(du, d)
    h = h / np.linalg.norm(h, axis=1)[:, None]
    return np.stack([d, h, np.cross(d, h)], axis=2)


def arm_ik(pose, dreh, s, hand_w, griff_hand, ziel, um=0.0):
    """the arm of side s so that the point griff_hand (in the hand's frame at rest, from the wrist) of a hand turned to hand_w (model)
    comes to ziel; the elbow round the line from shoulder to wrist where the wrist and the elbow stay furthest inside their ranges (and
    never above the shoulder; where that leaves it free, down, swung by `um` degrees), the forearm taking as much of the wrist's twist as keeps both inside -> (how far the hand stays off (m),
    how far beyond the ranges (degrees), the elbow's bend)"""
    n_ = "_l" if s > 0 else "_r"
    r0 = euler(dreh)
    w, k = welt_lage(pose, dreh)
    schulter = k["upperarm" + n_]
    l1 = np.linalg.norm(ENDE["upperarm" + n_] - KOPF["upperarm" + n_])
    l2 = np.linalg.norm(ENDE["forearm" + n_] - KOPF["forearm" + n_])
    d = ziel - hand_w @ griff_hand - schulter
    lang = np.linalg.norm(d)
    dn = d / lang
    reicht = min(max(lang, abs(l1 - l2) + 1e-4), l1 + l2 - 1e-4)
    a = (l1 * l1 - l2 * l2 + reicht * reicht) / (2 * reicht)
    h = np.sqrt(max(l1 * l1 - a * a, 0.0))
    e1 = kreuz(dn, [0.0, 1.0, 0.0] if abs(dn[1]) < 0.9 else [1.0, 0.0, 0.0])
    e1 = e1 / np.linalg.norm(e1)
    e2 = kreuz(dn, e1)
    hand = schulter + dn * reicht
    du0, df0 = _richtung("upperarm" + n_), _richtung("forearm" + n_)
    h0 = kreuz(df0, [0, 0, 1])
    h0 = h0 / np.linalg.norm(h0)
    oben = w["clavicle" + n_]
    # (where it is all the same: the elbow down, the left one under the weapon, the right one a little out)
    pol = np.array([0.1, -0.9, 0.2] if s > 0 else [-0.35, -0.9, -0.1])
    pol = rot(dn, um) @ (pol / np.linalg.norm(pol))
    # (36 elbows round the line, for each four shares of the wrist's twist: all at once)
    f = np.radians(10.0 * np.arange(36))
    e = schulter + dn * a + (e1 * np.cos(f)[:, None] + e2 * np.sin(f)[:, None]) * h
    du, df = (e - schulter) / l1, hand - e
    df = df / np.linalg.norm(df, axis=1)[:, None]
    ober = rahmen_viele(du, df) @ rahmen(du0, h0).T
    unter = rahmen_viele(df, None, du) @ rahmen(df0, h0).T
    # (the twist about the forearm: the forearm takes what keeps the wrist inside, as much as it can)
    lokal = np.swapaxes(unter, 1, 2) @ hand_w
    ref = -(DRALL_AN - df0 * df0.dot(DRALL_AN))
    s_ = lokal @ kreuz(df0, DRALL_AN)
    q = np.stack([df0[1] * s_[:, 2] - df0[2] * s_[:, 1], df0[2] * s_[:, 0] - df0[0] * s_[:, 2], df0[0] * s_[:, 1] - df0[1] * s_[:, 0]], axis=1)
    drall = np.arctan2(q @ kreuz(df0, ref), q @ ref)
    anteile = np.array([0.6, 0.75, 0.9, 1.0])
    w_ = (drall[:, None] * anteile)[:, :, None, None]
    x_ = np.array([[0.0, -df0[2], df0[1]], [df0[2], 0.0, -df0[0]], [-df0[1], df0[0], 0.0]])
    u2 = unter[:, None] @ (np.eye(3) + np.sin(w_) * x_ + (1.0 - np.cos(w_)) * (x_ @ x_))
    x = ueber_viele("hand" + n_, np.swapaxes(u2, 2, 3) @ hand_w) + ueber_viele("forearm" + n_, np.swapaxes(ober, 1, 2)[:, None] @ u2)
    # (a twist left to the wrist beyond 15 degrees wrings the glove's cuff)
    x = x + np.maximum(0.0, np.abs(np.degrees(drall))[:, None] * (1.0 - anteile) - 15.0)
    anteil = np.argmin(x, axis=1)
    kosten = x[np.arange(36), anteil]
    # (never above the shoulder; otherwise the elbow down and out)
    wert = kosten + 30.0 * np.maximum(0.0, (e - schulter)[:, 1]) / l1 - 2.0 * ((e - schulter) @ pol) / l1
    i = int(np.argmin(wert))
    ellbogen, anteil, aussen = e[i], anteile[anteil[i]], float(kosten[i])
    arm(pose, n_, r0.T @ (ellbogen - schulter), r0.T @ (hand - ellbogen))
    w, _ = welt_lage(pose, dreh)
    drall = drall_von(w["forearm" + n_].T @ hand_w, df0)
    pose["forearm" + n_] = ("welt", r0.T @ (w["forearm" + n_] @ rot(df0, drall * anteil)))
    pose["hand" + n_] = ("welt", r0.T @ hand_w)
    w, k = welt_lage(pose, dreh)
    fehl = float(np.linalg.norm(k["hand" + n_] + w["hand" + n_] @ griff_hand - ziel))
    beuge = float(np.degrees(np.arccos(np.clip(_richtung_w(w, k, "upperarm" + n_).dot(_richtung_w(w, k, "forearm" + n_)), -1, 1))))
    return fehl, aussen, beuge


def _richtung_w(w, k, b):
    return w[b] @ _richtung(b)


DRALL_AN = np.array([0.3, 0.7, 0.1])


def drall_von(r, achse):
    """the twist (degrees) of a rotation about an axis (the swing-twist split)"""
    ref = kreuz(achse, kreuz(achse, DRALL_AN))
    t = kreuz(achse, r @ kreuz(achse, DRALL_AN))
    return float(np.degrees(np.arctan2(np.dot(kreuz(ref, t), achse), np.dot(ref, t))))


def kopf_setzen(pose, dreh, nick, roll, gier, vor, liegt):
    """neck and head so that the head looks ahead along the model's +z, pitched down by nick, rolled to the right by roll and turned to the right by gier (degrees);
    the neck takes two fifths of the turn (lying, where the neck is bent back far, a half), and bends `vor` degrees further forward,
    which the head takes back: the head goes forward as it stays (a shooter's nose to the weapon)"""
    r0 = euler(dreh)
    w, _ = welt_lage(pose, dreh)
    ziel = rot([0, 1, 0], -gier) @ rot([1, 0, 0], nick) @ rot([0, 0, 1], roll)
    q = w["spine_03"].T @ ziel
    a = np.array([q[2][1] - q[1][2], q[0][2] - q[2][0], q[1][0] - q[0][1]])
    winkel = np.degrees(np.arccos(np.clip((np.trace(q) - 1) / 2, -1, 1)))
    hals = rot(a, winkel * (0.5 if liegt else 0.4)) if np.linalg.norm(a) > 1e-9 else np.eye(3)
    pose["neck"] = ("welt", r0.T @ rot([1, 0, 0], vor) @ w["spine_03"] @ hals)
    pose["head"] = ("welt", r0.T @ ziel)


# the upper body per stance: the base pose it starts from and its root's turn
LIEGT_W = None
BASIS = {"stehen": (dict(STEHEN), [0, 0, 0]), "hocken": (knien(0.0), [0, 0, 0]), "liegen": (liegen(0.0), LIEGT)}


def _liegt_drehsinn():
    """lying, the sign of a spine's turn about its z that brings the left shoulder forward (the model's +z)"""
    p = dict(BASIS["liegen"][0])
    p["spine_02"] = [p.get("spine_02", [0, 0, 0])[0], 0, 5.0]
    _, k = welt_lage(p, LIEGT)
    _, k0 = welt_lage(BASIS["liegen"][0], LIEGT)
    return 1.0 if k["upperarm_l"][2] > k0["upperarm_l"][2] else -1.0


LIEGT_W = _liegt_drehsinn()

# the search's parameters per stance and way: name, start, lowest, highest, how much a degree (or metre) of it costs
#   dreh    the spine turned to the right (the left shoulder forward), degrees; lying the chest about the vertical
#   becken  kneeling the pelvis too; lying the whole body about the vertical (the legs go along)
#   beugen  the spine bent forward; lying raised (the chest up)
#   nick    the head pitched down; roll  rolled to the right (onto the stock)
#   gier    aiming, the head turned to the right; ellbogen_r, ellbogen_l   the elbow round the line from shoulder to hand (degrees)
#   hinten  aiming: how far the eye is behind the sight's auge (m)
#   links   the left hand turned about the handguard (degrees)
#   senken, seitlich, tief, vorn   holding: the muzzle down and to the left (degrees), the pad below the pocket and before it (m: the
#           stock's toe comes back as the muzzle goes down)
#   seit, hoch   holding a tube: its support beside its place on the shoulder (to the left) and above it (m)
def parameter(name, haltung, zielt, zahm=0):
    rohr = name in ROHRE
    m = masse(name)
    # (the MG5's sight sits 30 cm before its pad: aiming, the body bends further over it, lying it turns further; its head and
    # the G28's turn further to the stock)
    weit_vorn = name in ("mg5", "rpg_29", "m240b", "l7a2_gpmg") and zielt
    # (tubes with their sight far out beside them, or close to the helmet: lying, the head leans away from it, the body turns further)
    # (the L7A2's butt plate stands above its line of sight: the eye closer to the sight, so that the ear is before the plate)
    dicht = (-0.05, -0.09, -0.03, 0.0) if name == "l7a2_gpmg" else (0.05, 0.0, 0.14, 0.0)
    seitlich = name in ("panzerfaust_3", "rgw_90", "rpg_29", "at4_cs", "fgm_148_javelin", "rpg_7w", "nlaw", "piorun", "starstreak_hvm") and haltung == "liegen"
    # (the Javelin's sight stands beside its tube, not above it: the head leans away from the tube standing too)
    seitlich = seitlich or name == "fgm_148_javelin" and zielt
    p = [("dreh", 15.0, 0.0, 45.0, 0.003), ("links", 0.0, -45.0, 45.0, 0.0005)]
    if name == "rpg_7w" and haltung != "liegen":
        # (the left hand at the grip behind the trigger: turned in from below, the bent sleeve does not fold through itself)
        p[1] = ("links", 25.0, 20.0, 45.0, 0.0005)
    p += [("ellbogen_r", 0.0, -60.0, 60.0, 0.0004), ("ellbogen_l", 0.0, -60.0, 60.0, 0.0004)]
    # (a tube beside the head, lying: the body turned far to the side, so that its end passes the shoulder; the head drawn back and turned to the sight.
    # The chest stays low: raised, the collar and the belly fold more than the motion check allows)
    rohr_liegt = rohr and haltung == "liegen" and zielt
    # (standing and kneeling with its sight close to the tube: the head leans and turns further, so that the tube stays off the shoulder and the strap)
    rohr_auf = name in ("fim_92_stinger", "piorun", "rpg_29") and zielt and not rohr_liegt
    if haltung == "liegen":
        # (lying, the chest does not turn about the vertical: the vest's cross-section between the spine's bones collapses (Linear Blend
        # Skinning, modeltool's motion check); the body turns as a whole instead)
        p[0] = ("dreh", 0.0, 0.0, 0.0, 0.0)
        p += [("becken", 15.0, 0.0, 65.0 if rohr else 50.0 if weit_vorn else 40.0, 0.003), ("beugen", 3.0, 0.0, 5.5, 0.004) if rohr_liegt else ("beugen", 9.0, 0.0, 18.0, 0.004)]
        nick0 = 22.0
    else:
        # (standing the pelvis turns too when the spine's 45 degrees do not let the left hand reach: the legs go along)
        p += [("beugen", 4.0, 0.0, 22.0 if weit_vorn else 15.0, 0.006), ("becken", 0.0, 0.0, 15.0, 0.004 if haltung == "hocken" else 0.012)]
        nick0 = 0.0
    if zielt:
        p += [("nick", nick0 + 8.0, nick0 - 10.0, nick0 + 24.0, 0.012), ("roll", 0.0, -30.0 if seitlich else -20.0, 20.0 if rohr_liegt or rohr_auf else 10.0, 0.004) if rohr else ("roll", 12.0, 0.0, 26.0, 0.004), ("gier", 0.0, -12.0, 28.0 if rohr_liegt or rohr_auf else 25.0 if name == "fgm_148_javelin" else 20.0 if name in ("mg5", "g28", "m240b", "l7a2_gpmg", "m110a1", "swdm", "uar_10", "l129a1", "scar_h_pr") else 12.0, 0.01), ("vor", *((0.0, -35.0 if name == "rpg_29" else -20.0) if rohr_liegt or name == "rpg_29" and zielt else (10.0, 0.0)), 20.0, 0.003),
              ("hinten", -0.07, -0.22 if haltung == "liegen" else -0.085, -0.06, 0.0) if name in PISTOLEN else ("hinten", 0.02, 0.0, 0.05, 0.0) if m["fernrohr"] else ("hinten", *dicht)]
    else:
        p += [("nick", nick0 + 4.0, nick0 - 5.0, nick0 + 12.0, 0.01), ("roll", -8.0, -25.0, 0.0, 0.004) if seitlich else ("roll", 0.0, 0.0, 0.0, 0.0)]
        if seitlich:
            p += [("gier", 6.0, 0.0, 25.0, 0.003)]
        if rohr:
            # (beside its place on the shoulder and a little above it: a sling, a sight close to the tube beside the head)
            p += [("seit", 0.0, -0.05, 0.03, 2000.0), ("hoch", 0.0, -0.005, 0.05, 1500.0)]
            # (the longest tube lying: its end behind stays off the back only if the muzzle may come down)
            p += [("senken", -10.0, -16.0, 5.0 if seitlich else -4.0, 0.0)]
        elif name in PISTOLEN:
            liegt = haltung == "liegen"
            p += [("senken", 5.0 if liegt else 40.0, -5.0 if liegt else 30.0, 12.0 if liegt else 50.0, 0.001), ("seitlich", 0.0, -8.0, 12.0, 0.001),
                  ("tief", -0.35 if liegt else 0.0, -0.55 if liegt else -0.06, 0.06, 0.0), ("vorn", -0.10 if liegt else 0.0, -0.30 if liegt else -0.06, 0.20 if liegt else 0.10, 0.0)]
        else:
            # (lying, the muzzle ahead or a little up: the magazine stays off the ground)
            liegt = haltung == "liegen"
            p += [("senken", 5.0 if liegt else 35.0, -10.0 if liegt else 28.0, 15.0 if liegt else 45.0, 0.001), ("seitlich", 10.0, -5.0, 30.0, 0.001),
                  ("tief", 0.0 if liegt else 0.04, -0.04 if liegt else 0.0, 0.14, 0.0), ("vorn", 0.03, 0.0, 0.1, 0.0)]
    # (tamed where the motion check found the skin collapsing: the spine's turn and bend, the neck's push and the head's bow less)
    f = (1.0, 0.6, 0.3, 0.0)[zahm]
    for i, (pn, start, lo, hi, preis) in enumerate(p):
        if pn == "vor" and lo < 0.0:
            lo, hi, start = lo * f, hi * f, start * f
        elif pn in ("dreh", "beugen", "vor"):
            hi = lo + (hi - lo) * f
        elif pn == "nick" and zielt:
            hi = nick0 + (hi - nick0) * (0.5 + 0.5 * f)
        p[i] = (pn, min(start, hi), lo, hi, preis)
    return p, nick0


def versuch(name, haltung, zielt, x, mehr=False, eng=0):
    """the upper body holding the weapon for the parameters x (a dict) -> (cost, pose, what it is made of)"""
    m = masse(name)
    rohr = name in ROHRE
    basis, dreh = BASIS[haltung]
    liegt = haltung == "liegen"
    pose = {b: list(v) for b, v in basis.items() if not b.startswith(("upperarm", "forearm", "hand", "neck", "head", "clavicle"))}
    sp = ("spine_01", "spine_02", "spine_03")
    for b in sp:
        e = pose.get(b, [0, 0, 0])
        if liegt:
            pose[b] = [e[0] - x["beugen"] / 3.0, e[1], e[2] + LIEGT_W * x["dreh"] / 3.0]
        else:
            pose[b] = [e[0] + x["beugen"] / 3.0, e[1] - x["dreh"] / 3.0, e[2]]
    if x.get("becken", 0.0) != 0.0:
        e = pose.get("pelvis", [0, 0, 0])
        pose["pelvis"] = [e[0], e[1], e[2] + LIEGT_W * x["becken"]] if liegt else [e[0], e[1] - x["becken"], e[2]]
    kopf_setzen(pose, dreh, x["nick"], x["roll"], x.get("gier", 0.0), x.get("vor", 0.0), liegt)
    w, k = welt_lage(pose, dreh)
    # the weapon: aiming, the sight's line through the right eye along the view; holding, a rifle from below the pocket ahead and down, a
    # tube on the shoulder
    d = m["ziel"] - m["auge"]
    hoch = np.degrees(np.arctan2(d[1], d[2]))
    auge = k["head"] + w["head"] @ (AUGE_R - KOPF["head"])
    if zielt:
        r_w = rot([1, 0, 0], hoch)
        o = auge - r_w @ m["auge"] + r_w @ np.array([0.0, 0.0, x["hinten"]])
    elif rohr:
        r_w = rot([1, 0, 0], x["senken"])
        o = k["spine_03"] + w["spine_03"] @ (SCHULTER_OBEN + np.array([x["seit"], x["hoch"], 0.0]) - KOPF["spine_03"]) - r_w @ m["schulter"]
    elif name in PISTOLEN:
        r_w = rot([0, 1, 0], x["seitlich"]) @ rot([1, 0, 0], x["senken"])
        o = k["spine_03"] + w["spine_03"] @ (VORM_BAUCH + np.array([0.0, -x["tief"], x["vorn"]]) - KOPF["spine_03"])
    else:
        r_w = rot([0, 1, 0], x["seitlich"]) @ rot([1, 0, 0], x["senken"])
        o = k["spine_03"] + w["spine_03"] @ (TASCHE + np.array([0.02, -x["tief"], x["vorn"] - 0.01]) - KOPF["spine_03"]) - r_w @ m["schulter"]
    kosten = 0.0
    teile = {}
    # (aiming: the pad against the pocket, or a tube's support on the shoulder, in the chest's frame: a little to the side or up, pressed
    # in or off by a centimetre is a matter of the clothes)
    if zielt and name not in PISTOLEN:
        polster = (o + r_w @ m["schulter"] - k["spine_03"]) @ w["spine_03"] + KOPF["spine_03"]
        soll = SCHULTER_OBEN if rohr else TASCHE
        dx, dy, dz = polster - soll
        ab = max(0.0, -dx - 0.02, dx - 0.04) ** 2 + max(0.0, -dy - (0.008 if rohr else 0.025), dy - 0.05) ** 2 + max(0.0, -dz - 0.012, dz - 0.015) ** 2
        kosten += 4000.0 * ab
        teile["polster"] = (dx, dy, dz)
    # the right hand: its web at the origin, round the grip leaning back; the back of the hand to the right
    g = np.radians(m["neig"])
    achse = r_w @ np.array([0, np.cos(g), np.sin(g)])
    rechts = hand_ziel(-1, r_w @ np.array([0.3, 0.15, 0.94]), r_w @ np.array([-1.0, -0.1, 0.0])) @ hand_rahmen(-1).T
    griff_r = hand_rahmen(-1) @ np.array([0.07, 0.0, -0.028])
    fehl_r, aussen_r, beuge_r = arm_ik(pose, dreh, -1, rechts, griff_r, o - achse * 0.035, x["ellbogen_r"])
    # the left hand: its palm at HAND_L; under a handguard from the left, the fingers round it to the right; round a grip that stands down,
    # the palm to the right; turned about the weapon's axis by `links`
    z = r_w @ np.array([0, 0, 1.0])
    if name in PISTOLEN:
        # (its palm on the right hand's fingers from the left, its own fingers round them)
        lu, ln = np.array([-0.45, -0.15, 0.88]), np.array([0.88, 0.0, 0.45])
    elif name in SENKRECHT:
        lu, ln = np.array([-0.45, -0.25, 0.85]), np.array([0.85, 0.0, 0.45])
    else:
        lu, ln = np.array([-0.4, 0.1, 0.9]), np.array([0.8, -0.6, 0.0])
    um = rot(z, -x["links"])
    links = hand_ziel(1, um @ r_w @ lu, um @ r_w @ ln) @ hand_rahmen(1).T
    griff_l = hand_rahmen(1) @ np.array([0.055, 0.0, -0.022])
    fehl_l, aussen_l, _ = arm_ik(pose, dreh, 1, links, griff_l, o + r_w @ m["hand_l"], x["ellbogen_l"])
    kosten += 1.0e6 * (fehl_r ** 2 + fehl_l ** 2) + 8.0 * (aussen_r ** 2 + aussen_l ** 2) + 2.0 * max(0.0, beuge_r - ELLBOGEN) ** 2
    teile.update(fehl_r=fehl_r, fehl_l=fehl_l, aussen=aussen_r + aussen_l, ellbogen=beuge_r)
    # the weapon clear of the body, as the fit check measures it: the weapon's points in the soldier's parts, his in the weapon's (each
    # part with what it allows, `eng` times 2 mm less; not the gloves)
    w, k = welt_lage(pose, dreh)
    wf = WAFFE_FORM[name]
    pk = wf.punkte
    welt = pk @ r_w.T + o
    rein = KOERPER[0].tiefe(welt, w, k)
    rein = np.where(rein > 0.0, rein + 0.002 * eng, 0.0)
    haut, frei = KOERPER[0].gestellt(w, k, welt.min(axis=0), welt.max(axis=0))
    nah = np.maximum(wf.tiefen((haut - o) @ r_w) - np.maximum(frei - 0.002 * eng, 0.0), 0.0)
    kosten += 5.0e4 * float(np.sum(nah ** 2)) + 3.0e5 * float(nah.max(initial=0.0)) ** 2
    teile["haut"] = float(nah.max(initial=0.0))
    # (lying and kneeling: above the ground, which the lowest point that can touch it gives)
    if haltung != "stehen":
        boden = min((k[b] + w[b] @ (np.array(p) - KOPF[b]))[1] for b, pts in AUFLAGE.items() for p in pts)
        rein = np.maximum(rein, np.maximum(boden + 0.01 - welt[:, 1], 0.0))
    kosten += 5.0e4 * float(np.sum(rein ** 2)) + 3.0e5 * float(rein.max()) ** 2
    teile["rein"] = float(rein.max())
    # the arms clear of the head (the left forearm before the face lying with a tube)
    arm_kopf = 0.0
    for n_ in ("_l", "_r"):
        for b in ("upperarm", "forearm"):
            a, e = k[b + n_], k[b + n_] + w[b + n_] @ (ENDE[b + n_] - KOPF[b + n_])
            pts = a + np.linspace(0.0, 1.0, 9)[:, None] * (e - a)
            arm_kopf = max(arm_kopf, float(np.max(am_kopf(pts, w, k, 0.05))))
    kosten += 3.0e4 * arm_kopf ** 2
    teile["arm_kopf"] = arm_kopf
    # what one sees: as little turn, bend and bow as does it
    ps, nick0 = PARAM[(name, haltung, zielt)]
    for pn, start, lo, hi, preis in ps:
        kosten += preis * (x[pn] - (nick0 if pn == "nick" else 0.0)) ** 2
    teile["auge"] = auge
    pose.update(FAUST)
    if not mehr:
        return kosten, None, teile
    w, k = welt_lage(pose, dreh)
    teile["waffe"] = (w["hand_r"], k["hand_r"], o, r_w)
    return kosten, pose, teile


PARAM = {}
WAFFE_FORM = {}
KOERPER = []


def suchen(name, haltung, zielt, zahm=0, eng=0, anfang=None):
    """the parameters with the least cost: an evolution strategy (CMA-ES: the spread of the tries follows what helped) from a few starts,
    its dice from the pose's name: the same poses on every run.  anfang: the parameters of a sister's pose to begin at"""
    import zlib
    if not KOERPER:
        KOERPER.append(Koerper())
    if name not in WAFFE_FORM:
        WAFFE_FORM[name] = Waffe(name)
    PARAM[(name, haltung, zielt)] = parameter(name, haltung, zielt, zahm)
    ps, _ = PARAM[(name, haltung, zielt)]
    # (the starts: a little and half turned; aiming with the body bent and the head bowed to match, lying the body turned less or more;
    # the eye near the sight or well behind it: the MG5's sits 30 cm before its pad)
    if haltung == "liegen":
        starts = [{"becken": 15.0, "beugen": 9.0, "hinten": 0.04}, {"becken": 30.0, "beugen": 15.0, "hinten": 0.13}]
        if zielt and name in ROHRE:
            starts = [{"becken": 48.0, "beugen": 4.0, "nick": 14.0, "vor": -15.0, "gier": 22.0, "roll": 5.0, "hinten": 0.01}, starts[0]]
    elif zielt:
        starts = [{"dreh": 20.0, "beugen": 8.0, "nick": 12.0, "hinten": 0.04}, {"dreh": 40.0, "beugen": 10.0, "nick": 10.0, "hinten": 0.13},
                  {"dreh": 35.0, "beugen": 12.0, "becken": 10.0, "nick": 17.0, "roll": 24.0, "gier": 10.0, "vor": 17.0, "hinten": 0.13},
                  {"dreh": 41.0, "beugen": 22.0, "becken": 6.0, "nick": 6.0, "roll": 25.0, "gier": 11.0, "vor": 18.0, "hinten": 0.13}]
    else:
        starts = [{"dreh": 10.0}, {"dreh": 35.0}]
    if name == "fgm_148_javelin" and zielt and haltung != "liegen":
        # (bowed and pushed forward over it: from the others it does not find there)
        starts.append({"dreh": 3.0, "links": 20.0, "beugen": 10.0, "nick": 20.0, "roll": -20.0, "gier": 12.0, "vor": 18.0, "hinten": 0.05})
    if anfang:
        starts = [anfang]
    los = [p for p in ps if p[3] > p[2]]
    lo, weit = np.array([p[2] for p in los]), np.array([p[3] - p[2] for p in los])
    fest = {p[0]: p[1] for p in ps}

    def als_x(v):
        return {**fest, **{p[0]: float(c) for p, c in zip(los, lo + np.clip(v, 0.0, 1.0) * weit)}}

    def wert(v):
        # (beyond the limits: the limit's cost and the way back to it)
        return versuch(name, haltung, zielt, als_x(v), eng=eng)[0] + 100.0 * float(np.sum((v - np.clip(v, 0.0, 1.0)) ** 2))

    beste = None
    for nr, s in enumerate(starts):
        wuerfel = np.random.default_rng(zlib.crc32(f"{name} {haltung} {zielt} {zahm} {eng} {nr}".encode()))
        mitte = (np.array([s.get(p[0], p[1]) for p in los]) - lo) / weit
        v, k = evolution(wert, np.clip(mitte, 0.02, 0.98) if anfang else np.clip(mitte, 0.05, 0.95), 0.08 if anfang else 0.2, 130, wuerfel)
        if beste is None or k < beste[0]:
            beste = (k, als_x(v))
    return versuch(name, haltung, zielt, beste[1], True, eng), beste[1]


def evolution(f, m, sigma, runden, wuerfel):
    """the least of f from m on (Hansen's CMA-ES, its usual constants) -> (where, the value)"""
    n = len(m)
    lam = 4 + int(3 * np.log(n)) + 3
    mu = lam // 2
    g = np.log(mu + 0.5) - np.log(np.arange(1, mu + 1))
    g /= g.sum()
    mueff = 1.0 / np.sum(g ** 2)
    cs, ds = (mueff + 2) / (n + mueff + 5), 1 + 2 * max(0.0, np.sqrt((mueff - 1) / (n + 1)) - 1) + (mueff + 2) / (n + mueff + 5)
    cc, c1 = (4 + mueff / n) / (n + 4 + 2 * mueff / n), 2 / ((n + 1.3) ** 2 + mueff)
    cmu = min(1 - c1, 2 * (mueff - 2 + 1 / mueff) / ((n + 2) ** 2 + mueff))
    chi = np.sqrt(n) * (1 - 1 / (4 * n) + 1 / (21 * n * n))
    c, pc, psig = np.eye(n), np.zeros(n), np.zeros(n)
    beste = (f(m), m)
    for r in range(1, runden + 1):
        d, b = np.linalg.eigh(c)
        d = np.sqrt(np.maximum(d, 1e-16))
        y = (wuerfel.standard_normal((lam, n)) * d) @ b.T
        x = m + sigma * y
        k = np.array([f(v) for v in x])
        i = np.argsort(k)
        if k[i[0]] < beste[0]:
            beste = (k[i[0]], x[i[0]])
        yw = g @ y[i[:mu]]
        m = m + sigma * yw
        psig = (1 - cs) * psig + np.sqrt(cs * (2 - cs) * mueff) * (b @ ((b.T @ yw) / d))
        ruhig = np.linalg.norm(psig) / np.sqrt(1 - (1 - cs) ** (2 * r)) < (1.4 + 2 / (n + 1)) * chi
        pc = (1 - cc) * pc + ruhig * np.sqrt(cc * (2 - cc) * mueff) * yw
        c = (1 - c1 - cmu) * c + c1 * (np.outer(pc, pc) + (1 - ruhig) * cc * (2 - cc) * c) + cmu * (y[i[:mu]].T * g) @ y[i[:mu]]
        sigma *= np.exp(cs / ds * (np.linalg.norm(psig) / chi - 1))
        if sigma * d.max() < 2e-4:
            break
    return beste[1], beste[0]


def feld(name):
    """a weapon's name as a field's: in quotes where it begins with a digit"""
    return f'"{name}"' if name[0].isdigit() else name


def aufgabe(a):
    """one pose of the file (a worker's task): (weapon, stance, way, how tame, how close to the check's limits, a sister's parameters) -> its
    lines and what the search reached"""
    name, haltung, art, zahm, eng, anfang = a
    (_, pose, t), x = suchen(name, haltung, art == "zielen", zahm, eng, anfang)
    oben = {b: v for b, v in eulers(pose).items() if not b.startswith(("thigh", "calf", "foot", "toe", "root"))}
    zeile = f"      {art}: {{" + ", ".join(f"{b}: [{', '.join(zahl(v) for v in e)}]" for b, e in oben.items()) + "},"
    hw, hk, o, r_w = t["waffe"]
    griff = f"  {feld(name)}: {{ort: [{', '.join(f'{v:.4f}' for v in hw.T @ (o - hk))}], dreh: [{', '.join(zahl(v) for v in euler_von(hw.T @ r_w))}]}},"
    bericht = (f"{name} {haltung} {art}: Hände {t['fehl_r'] * 1000:.0f} / {t['fehl_l'] * 1000:.0f} mm, Gelenke {t['aussen']:.1f}°, Ellbogen {t['ellbogen']:.0f}°, "
               f"Waffe im Körper {t['rein'] * 1000:.0f} / {t['haut'] * 1000:.0f} mm, Arm am Kopf {t['arm_kopf'] * 1000:.0f} mm"
               + (f", Polster {', '.join(f'{v * 100:.1f}' for v in t['polster'])} cm" if "polster" in t else "")
               + "  " + " ".join(f"{k}={v:.3g}" for k, v in x.items()))
    return zeile, griff, bericht, fuer(name)


def modeltool():
    return ROOT / argument("--modeltool", "build/win/modeltool.exe")


def alle_posen():
    return [(n, h, a) for n in WAFFEN for h in BASIS for a in ("halten", "zielen")]


def bericht_von(param, art, out):
    """modeltool's report of the soldier with a parameter and a check (its findings)"""
    import json
    import subprocess
    out = ROOT / "build/soldat_posen/pruefung" / out
    subprocess.run([str(modeltool()), "apps/game2/content/militaer/soldat.jfs", "--param", param, art, "--no-images", "--out", str(out)], cwd=ROOT, capture_output=True)
    return json.loads((out / "report.json").read_text(encoding="utf-8"))[{"--bewegung": "motion", "--pruefen": "fit"}[art]]["findings"]


def pruefen(posen, jobs):
    """modeltool's checks of the written poses: the motion of every pose (soldat.jfs --param waffen=1 --bewegung), the motion with each
    weapon in his hand (--param waffe=NAME) and the fit of each pose with its weapon (--param pose=waffe_... --pruefen) -> the poses with
    findings of the first kind, those of the others, all the findings' texts"""
    from concurrent.futures import ThreadPoolExecutor
    name = {"waffe_" + "_".join(a): a for a in alle_posen()}
    haut, tief, texte = set(), set(), []
    for f in bericht_von("waffen=1", "--bewegung", "bewegung"):
        if name.get(f["pose"]) in posen:
            haut.add(name[f["pose"]])
        texte.append(f["text"])
    with ThreadPoolExecutor(jobs) as ex:
        for f in (f for g in ex.map(lambda n: bericht_von(f"waffe={n}", "--bewegung", n), WAFFEN) for f in g):
            if name.get(f["pose"]) in posen:
                tief.add(name[f["pose"]])
            texte.append(f["text"])
        for a, g in zip(posen, ex.map(lambda a: bericht_von("pose=waffe_" + "_".join(a), "--pruefen", "_".join(a)), posen)):
            if g:
                tief.add(a)
            texte += [f"{' '.join(a)}: {f['text']}" for f in g]
    return haut, tief, texte


def gestalt(name):
    """the weapon's script as a number (FNV-1a of its lines without comments; of a weapon after a model made elsewhere the line that names it and
    its checksum too; game2 --test soldat works it out as well)"""
    h = 0xCBF29CE484222325
    text = lambda n: (ROOT / f"apps/game2/content/waffen/{n}.jfs").read_text(encoding="utf-8").splitlines()
    for z in text(name) + [z for z in text(name + "_masse") if z.startswith("let VORLAGE")]:
        z = z.split("//")[0].rstrip()
        for b in (z + "\n").encode() if z else b"":
            h = (h ^ b) * 0x100000001B3 % 2**64
    return f"{h:016x}"


def fuer(name):
    """what the poses of a weapon were searched with: the points of its file and its shape"""
    m = masse(name)
    v = lambda p: "[" + ", ".join(f"{x:g}" for x in p) + "]"
    return f"  {feld(name)}: {{hand_l: {v(m['hand_l'])}, schulter: {v(m['schulter'])}, auge: {v(m['auge'])}, ziel: {v(m['ziel'])}, neigung: {m['neig']:g}, gestalt: \"{gestalt(name)}\"}},"


def gleich(name):
    """the weapon whose poses are this one's as they are (WIE, the same points of the hold), or None"""
    s = WIE.get(name)
    return s if s and all(np.array_equal(a, b) for a, b in zip(masse(name).values(), masse(s).values())) else None


def abschrift(name, von, f):
    """a sister's pose under this weapon's name"""
    zeile, griff, bericht, _ = f
    return zeile, griff.replace(f"  {feld(von)}: ", f"  {feld(name)}: ", 1), bericht.replace(von, f"{name} wie {von}", 1), fuer(name)


def werte(bericht):
    """the parameters a search ended at, from its report"""
    import re
    return {k: float(v) for k, v in re.findall(r"(\w+)=(-?[\d.]+(?:e-?\d+)?)", bericht)}


def datei(fertig):
    z = ["// (military wave 2) Die Waffe in den Händen des Soldaten: je Waffe, Haltung und Art (halten: nicht gezielt, zielen) der Oberkörper",
         "// (Euler-Grad je Knochen relativ zum Elternknochen wie haltungen.jfs; Beine und Wurzel nimmt das Spiel aus der Haltung), und wo die Waffe",
         "// in der rechten Hand liegt (griffe: ihr Ursprung und ihre Drehung im Bezug des Knochens hand_r; in jeder Pose derselbe).  fuer: die Punkte",
         "// der Waffen und ihre Gestalt, für die gesucht wurde (ändert sich eine Waffe, gelten ihre Posen nicht mehr).  Nur Daten:",
         "// geschrieben von apps/game2/tools/soldat_posen.py aus den Punkten und der Gestalt der Waffen (../waffen/NAME_masse.jfs, NAME.jfs),",
         "// gelesen von game2_core soldat.rs, geprüft von soldat.jfs (die Bewegung jeder Pose, mit --param waffe=NAME die Waffe in der Hand) und",
         "// game2 --test soldat (die Hände an der Waffe, das Auge auf der Visierlinie).", "", "let fuer = {"]
    z += [fertig[(n, "stehen", "halten")][3] for n in WAFFEN]
    z += ["}", "", "let griffe = {"]
    z += [fertig[(n, "stehen", "halten")][1] for n in WAFFEN]
    z += ["}", "", "let posen = {"]
    for n in WAFFEN:
        z.append(f"  {feld(n)}: {{")
        for h in BASIS:
            z += [f"    {h}: {{", fertig[(n, h, "halten")][0], fertig[(n, h, "zielen")][0], "    },"]
        z.append("  },")
    z.append("}")
    return "\n".join(z) + "\n"


def argument(name, sonst):
    return next((sys.argv[i + 1] for i in range(len(sys.argv) - 1) if sys.argv[i] == name), sonst)


def schreiben_waffen(schreiben_ok):
    """the file of the weapons' poses: the searches side by side (--jobs N, default 6); then modeltool's checks, and the poses they find
    something in searched again, at most three times each: tamer where the skin suffers, further from the body where the weapon is in it;
    of a pose's tries the one with the least depth found stays.
    --nur NAME,NAME: only these weapons, the others as the last run left them (build/soldat_posen/stand.json)
    --weiter: of these, what the last run found for the same points and shape is not searched again, only checked
    --von FILE: begin each search where that run's (its stand.json) ended: after a change of the body, in a third of the time
    --fort: go on where a run that was broken off had come to (build/soldat_posen/teil.jsonl, a line for each pose of the first round)"""
    import json
    from concurrent.futures import ProcessPoolExecutor
    jobs = int(argument("--jobs", "6"))
    merk = ROOT / "build/soldat_posen/stand.json"
    nur = argument("--nur", "").split(",") if "--nur" in sys.argv else WAFFEN
    for name in WAFFEN:
        # (built once here, not in every worker)
        Waffe.netz(name)
    Koerper()
    alt = {tuple(k.split()): v for k, v in json.loads(merk.read_text(encoding="utf-8")).items()} if merk.exists() else {}
    von_datei = argument("--von", None)
    vorher = {tuple(k.split()): werte(v[2]) for k, v in json.loads(Path(von_datei).read_text(encoding="utf-8")).items()} if von_datei else {}
    aufgaben = [a for a in alle_posen() if a[0] in nur]
    assert all(a in alt or a in aufgaben for a in alle_posen()), "--nur braucht einen ganzen Lauf davor"
    fertig = {a: tuple(v) for a, v in alt.items() if a not in aufgaben}
    stufe = {a: (0, 0) for a in aufgaben}
    if "--weiter" in sys.argv:
        fertig.update({a: tuple(alt[a]) for a in aufgaben if a in alt and alt[a][3] == fuer(a[0])})
    teil = ROOT / "build/soldat_posen/teil.jsonl"
    if "--fort" in sys.argv and teil.exists():
        fertig.update({tuple(a): tuple(f) for a, f in map(json.loads, teil.read_text(encoding="utf-8").splitlines()) if tuple(a) in aufgaben})
        print(f"{len(fertig)} von {len(aufgaben)} schon gesucht", flush=True)
    elif schreiben_ok:
        teil.unlink(missing_ok=True)
    offen = [a for a in aufgaben if a not in fertig]
    erste = True

    def merken(a):
        if schreiben_ok and not any(stufe[a]):
            with teil.open("a", encoding="utf-8") as d:
                d.write(json.dumps([a, fertig[a]], ensure_ascii=False) + "\n")
    texte = []
    beste = {}

    def schwere(a):
        """what the checks find in a pose: the millimetres they name, one more for each finding"""
        import re
        meine = [t for t in texte if t.startswith(" ".join(a) + ":") or f"waffe_{'_'.join(a)}:" in t]
        return sum(1.0 + max([float(m) for m in re.findall(r"([\d.]+) mm", t)] or [5.0]) for t in meine)
    while offen or erste:
        erste = False
        with ProcessPoolExecutor(max_workers=jobs) as ex:
            rest = list(offen)
            while rest:
                # (a sister's poses first; in the first round only: what the checks find is searched for itself)
                jetzt = [a for a in rest if any(stufe[a]) or not any((WIE.get(a[0]),) + a[1:] == b for b in rest)]
                rest = [a for a in rest if a not in jetzt]
                such = []
                for a in jetzt:
                    von = gleich(a[0]) if not any(stufe[a]) else None
                    if von:
                        fertig[a] = abschrift(a[0], von, fertig[(von,) + a[1:]])
                        print(fertig[a][2], flush=True)
                        merken(a)
                    else:
                        s = (WIE.get(a[0]),) + a[1:]
                        such.append(a + stufe[a] + (None if any(stufe[a]) else vorher.get(a) or (werte(fertig[s][2]) if s in fertig else None),))
                for a, f in zip(such, ex.map(aufgabe, such)):
                    a = a[:3]
                    fertig[a] = f
                    merken(a)
                    print(f[2] + (f"  (zahm {stufe[a][0]}, eng {stufe[a][1]})" if any(stufe[a]) else ""), flush=True)
        if not schreiben_ok:
            break
        ZIEL_W.write_text(datei(fertig), encoding="utf-8", newline="\n")
        merk.write_text(json.dumps({" ".join(a): v for a, v in fertig.items()}, ensure_ascii=False), encoding="utf-8")
        haut, tief, texte = pruefen(aufgaben, jobs)
        print("\n".join(texte), flush=True)
        for a in aufgaben:
            if a not in beste or schwere(a) < beste[a][0]:
                beste[a] = (schwere(a), fertig[a])
        neu = {a: (stufe[a][0] + (a in haut), stufe[a][1] + (a in tief)) for a in aufgaben if a in haut or a in tief}
        offen = [a for a in aufgaben if a in neu and max(neu[a]) <= 3]
        for a in offen:
            stufe[a] = neu[a]
            print(f"die Prüfung findet etwas in {' '.join(a)}: noch einmal (zahm {stufe[a][0]}, eng {stufe[a][1]})", flush=True)
    if any(fertig[a] is not beste[a][1] for a in beste):
        fertig.update({a: b[1] for a, b in beste.items()})
        ZIEL_W.write_text(datei(fertig), encoding="utf-8", newline="\n")
        merk.write_text(json.dumps({" ".join(a): v for a, v in fertig.items()}, ensure_ascii=False), encoding="utf-8")
        texte = pruefen(aufgaben, jobs)[2]
        print("\n".join(texte), flush=True)
    print(f"{len(texte)} Befunde")


def main():
    if "--pruefen" in sys.argv:
        _, _, texte = pruefen(alle_posen(), int(argument("--jobs", "6")))
        print("\n".join(texte + [f"{len(texte)} Befunde in {len(alle_posen())} Posen"]))
        sys.exit(1 if texte else 0)
    for name, dauer, schritt, keys in CLIPS:
        for i, (t, pose, dreh) in enumerate(keys):
            schub, tief = auflage(pose, dreh)
            print(f"{name}_{i}: wurzel {np.round(schub, 3)}  am Boden: {tief}")
    if "--zeigen" not in sys.argv:
        ZIEL.write_text(schreiben(), encoding="utf-8", newline="\n")
    schreiben_waffen("--zeigen" not in sys.argv)
    if "--zeigen" not in sys.argv:
        print(ZIEL, ZIEL_W)


if __name__ == "__main__":
    main()
