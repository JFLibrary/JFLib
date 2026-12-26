"""content/vorlagen/soldaten made anew out of the folder of J4FF's uniforms (soldat_NATION_ROLLE.glb, koepfe_NATION.glb, texturen/): the soldiers' parts,
bent onto our soldier's bones and made simpler, small (modeltool --vorlage: NAME.cell and its weights NAME.haut; --vorlage-bild: bilder/*.jxl).  What the
repository holds is what content/militaer/soldat_koerper.jfs builds with; this runs only when something here or in that folder changes.

    python apps/game2/tools/soldat_vorlagen.py --aus DIR [--modeltool EXE] [--ohne-bilder] [NAME ..]        all files, or these

The figure lies halfway between the town's man and J4FF's (the user's choice of 2026-12-25): the bones are content/militaer/soldat_masse.jfs', the limbs'
thickness BREIT, head and hands a little larger than his.  What is cloth (tuch) takes its nation's tile (content/vorlagen_stoffe.txt): coordinates in metres,
each triangle's from the side it looks to; the rest keeps his pictures, of which only what is worn stays (no flags, no badges).  All nations share the
shapes; what differs is where a part lies on its nation's picture (ausr_NATION) and the heads (haut_NATION).  Nothing of the folder is run, its files are
never written to.
"""
import heapq
import json
import re
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
CONTENT = ROOT / "apps/game2/content"
HIER = CONTENT / "vorlagen/soldaten"
MASSE = CONTENT / "militaer/soldat_masse.jfs"
NATIONEN = ("de", "ru", "us", "ua", "gb", "fr")
# (whose picture lies as whose: us and ua wear their gear where de has it)
LIEGT_WIE = {"us": "de", "ua": "de"}
ROLLEN = ("fuehrer", "mg", "pionier", "praezision", "sanitaeter", "panzer", "pilot")
OST = ("ru", "ua")
# (what a picture may lose, as the weapons': tools/waffen_vorlagen.py)
GUETE = {"farbe": 65, "normal": 50, "orm": 50}

# ---- the pieces of cloth: the source's file and part -> our name, triangles at the most, which of its islands (None: all; a function of an island's
# lowest and highest corner in the source's frame)
TUCH = [
    ("soldat_de_schuetze", "uniform", "jacke", 4400, lambda lo, hi: hi[1] > 1.0),
    ("soldat_de_schuetze", "uniform", "hose", 3800, lambda lo, hi: hi[1] <= 1.0),
    ("soldat_de_panzer", "uniform", "kombi", 8200, None),
    ("soldat_de_schuetze", "weste", "weste", 3600, None),
    ("soldat_de_schuetze", "platten", "platten", 1239, None),
    ("soldat_de_schuetze", "seitenplatten", "seitenplatten", 758, None),
    ("soldat_de_schuetze", "nackenschutz", "nackenschutz", 700, None),
    ("soldat_de_schuetze", "taschen_gurt", "taschen_gurt", 2600, None),
    ("soldat_de_schuetze", "taschen_magazin", "taschen_magazin", 1500, None),
]
AUSR = [("helm", "helm", lambda lo, hi: lo[1] > 1.64), ("helm", "kinnriemen", lambda lo, hi: lo[1] <= 1.64), ("handschuhe", "handschuhe", None), ("stiefel", "stiefel", None),
        ("schienbeinschutz", "knieschoner", None), ("sprechhaube", "sprechhaube", None), ("brille", "brille", None)]
# ---- the roles' own things: role, nation, part, our name, which islands
SATZ = [
    # (the long antenna stays at home: it stands through every roof)
    ("fuehrer", "de", "fuehrer_satz", "fuehrer", lambda lo, hi: hi[1] < 1.9),
    ("fuehrer", "de", "rucksack", "rucksack_fuehrer", None),
    ("mg", "de", "mg_satz", "mg", None),
    ("mg", "de", "rucksack", "rucksack_mg", None),
    ("pionier", "de", "pionier_satz", "pionier", None),
    ("pionier", "de", "rucksack", "rucksack_pionier", None),
    ("praezision", "de", "praezision_satz", "praezision", None),
    ("sanitaeter", "de", "sanitaeter_satz", "sanitaeter", lambda lo, hi: hi[1] - lo[1] > 0.02),
    ("sanitaeter", "de", "rucksack", "rucksack_sanitaeter", None),
    ("panzer", "de", "panzer_satz", "panzer", None),
    ("panzer", "ru", "panzer_satz", "panzer_ost", None),
    ("panzer", "de", "sprechhaube", "haube", None),
    ("panzer", "ru", "sprechhaube", "haube_ost", None),
    ("panzer", "de", "brille", "schutzbrille", None),
    ("panzer", "ru", "brille", "schutzbrille_ost", None),
    ("pilot", "de", "pilot_satz", "pilot", None),
    ("pilot", "de", "helm", "flughelm", None),
    ("pilot", "de", "maske", "maske", None),
]
# (triangles at the most, the surface off by the same everywhere in a file: modeltool --vorlage --dreiecke)
DREIECKE = {"ausr": 13000, "haut": 15000, "satz_fuehrer": 5000, "satz_mg": 6000, "satz_pionier": 5000, "satz_praezision": 5500, "satz_sanitaeter": 4800, "satz_panzer": 9000, "satz_pilot": 7500}
# ---- the red crosses on white of the medic's picture, at 2048 texels: they become white ones on green (the user's choice of 2026-12-22)
KREUZE = "470,204,206,206;90,310,160,160;1408,810,196,196;262,950,184,182;1700,1286,152,172;802,1527,144,144;762,1732,110,110;246,1660,144,150;" \
         "1488,1624,146,150;1346,1572,96,156;1956,1572,92,166;700,0,90,44;1328,0,86,32"

# ---- his bones by our names, how much of his thickness a limb keeps (across, in depth): halfway to the town man's
KIND = {"spine_01": "spine_02", "spine_02": "spine_03", "spine_03": "neck", "neck": "head", "pelvis": "spine_01"}
for _s in ("_l", "_r"):
    KIND |= {"clavicle" + _s: "upperarm" + _s, "upperarm" + _s: "forearm" + _s, "forearm" + _s: "hand" + _s, "thigh" + _s: "calf" + _s, "calf" + _s: "foot" + _s, "foot" + _s: "toe" + _s}
BREIT = {"pelvis": (0.964, 0.979), "spine_01": (0.989, 1.041), "spine_03": (1.08, 0.963), "neck": (0.92, 0.92), "upperarm": (0.972, 0.972), "forearm": (0.92, 0.92),
         "thigh": (0.922, 0.922), "calf": (0.963, 0.963)}
KOPF, HAND = 1.07, 1.03
FINGER = ("pinky", "ring", "middle", "index", "thumb")


def unser_name(n):
    n = n[:-2] + "_" + n[-1] if n[-2:] in (" l", " r") else n
    n = n.replace("upper arm", "upperarm").replace("lower arm", "forearm").replace("upper leg", "thigh").replace("lower leg", "calf")
    for f in FINGER:
        if n.startswith(f):
            n = f"{f}_0{n.split()[1][0]}{n[-2:]}"
    return {"torso": "spine_01", "chest": "spine_03"}.get(n, n)


def knochen():
    """content/militaer/soldat_masse.jfs' skeleton: {name: (parent, head, tail)}"""
    out = {}
    for m in re.finditer(r'^  \["(\w+)", (?:"(\w+)"|nil), \[([^\]]*)\], \[([^\]]*)\]\],', MASSE.read_text(encoding="utf-8"), re.M):
        out[m[1]] = (m[2], *(np.array([float(x) for x in v.split(",")]) for v in (m[3], m[4])))
    return out


# ---------------------------------------------------------------- reading his files

TYP = {5120: "i1", 5121: "u1", 5122: "i2", 5123: "u2", 5125: "u4", 5126: "f4"}
ZAHL = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def lesen(p, teil):
    """a part of a file: {p, n, uv, j, w, ix}, its bones' names and places by our names (a loose head hangs as that of the nation's rifleman)"""
    b = Path(p).read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    g, d = json.loads(b[20:20 + n]), b[28 + n:]

    def acc(k):
        a = g["accessors"][k]
        v = g["bufferViews"][a["bufferView"]]
        t, c = np.dtype("<" + TYP[a["componentType"]]), ZAHL[a["type"]]
        x = np.ndarray((a["count"], c), t, d, v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", t.itemsize * c), t.itemsize)).copy()
        return x.astype(float) / np.iinfo(t).max if a.get("normalized") else x

    if "skins" not in g:
        m = next(m for m in g["meshes"] if m["name"] == teil)
        a = m["primitives"][0]["attributes"]
        wie, namen, orte = lesen(p.with_name(p.name.replace("koepfe_", "soldat_").replace(".glb", "_schuetze.glb")), "kopf_1")
        o = acc(a["POSITION"]).astype(float)
        nah = np.concatenate([np.argmin(((c[:, None] - wie["p"][None]) ** 2).sum(2), 1) for c in np.array_split(o, 20)])
        return dict(p=o, n=acc(a["NORMAL"]).astype(float), uv=acc(a["TEXCOORD_0"]).astype(float), j=wie["j"][nah], w=wie["w"][nah], ix=acc(m["primitives"][0]["indices"]).astype(int).reshape(-1, 3)), namen, orte
    s = g["skins"][0]
    ort = np.linalg.inv(acc(s["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float))[:, :3, 3]
    namen = [unser_name(g["nodes"][k]["name"]) for k in s["joints"]]
    # (a tank crew has two pairs of glasses: the goggles are of the role's own things)
    m = max((m for m in g["meshes"] if m["name"] == teil), key=lambda m: g["materials"][m["primitives"][0]["material"]]["name"].startswith("satz_"))
    a = m["primitives"][0]["attributes"]
    w = acc(a["WEIGHTS_0"]).astype(float)
    x = dict(p=acc(a["POSITION"]).astype(float), n=acc(a["NORMAL"]).astype(float), uv=acc(a["TEXCOORD_0"]).astype(float), j=acc(a["JOINTS_0"]).astype(int),
             w=w / w.sum(1, keepdims=True), ix=acc(m["primitives"][0]["indices"]).astype(int).reshape(-1, 3))
    orte = dict(zip(namen, ort))
    # (his trunk has two bones where ours has three)
    lang = orte["neck"][1] - orte["spine_01"][1]
    for k, f in (("spine_02", 1 / 3), ("spine_03", 0.641)):
        orte[k] = np.array([0.0, orte["spine_01"][1] + f * lang, 0.0])
    return x, namen, orte


def nur_ecken(x, tri):
    """a part with only these triangles"""
    nutz, ix = np.unique(tri, return_inverse=True)
    return {**{k: x[k][nutz] for k in ("p", "n", "uv", "j", "w")}, "ix": ix.reshape(-1, 3)}


def koerper(x):
    """the corners of each loose body"""
    wer = koerper_der_dreiecke(x)
    return [np.unique(x["ix"][wer == i]) for i in np.unique(wer)]


def koerper_der_dreiecke(x):
    _, um = np.unique(x["p"].round(5), axis=0, return_inverse=True)
    t = um.reshape(-1)[x["ix"]]
    el = list(range(t.max() + 1))

    def von(k):
        while el[k] != k:
            el[k] = el[el[k]]
            k = el[k]
        return k

    for a, b, c in t:
        r = von(a)
        el[von(b)] = r
        el[von(c)] = von(r)
    return np.array([von(a) for a in t[:, 0]])


def inseln(x, will):
    """only the loose bodies `will` takes (their lowest and highest corner)"""
    wer = koerper_der_dreiecke(x)
    gut = np.zeros(len(wer), bool)
    for i in np.unique(wer):
        p = x["p"][x["ix"][wer == i]].reshape(-1, 3)
        gut[wer == i] = will(p.min(0), p.max(0))
    return nur_ecken(x, x["ix"][gut])


# ---------------------------------------------------------------- his figure on our bones

def drehung(a, b):
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    v, c = np.cross(a, b), a @ b
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


def biegen(x, namen, von, nach):
    """a part from his bones to ours: each bone's piece turned, as long as ours, BREIT times as thick; head and hands evenly larger"""
    b, t = [], []
    for n in namen:
        kind, seite = KIND.get(n), n[-2:]
        if n in ("head", "jaw", "eye_l", "eye_r"):
            m, ort = np.eye(3) * KOPF, "head"
        elif n.startswith(("hand",) + FINGER):
            ort = "hand" + seite
            m = drehung(von[ort] - von["forearm" + seite], nach[ort] - nach["forearm" + seite]) * HAND
        elif n.startswith(("foot", "toe")) or not kind:
            m, ort = np.eye(3), n
        else:
            ort = n
            a, z = von[kind] - von[n], nach[kind] - nach[n]
            lang = np.linalg.norm(z) / np.linalg.norm(a)
            f = BREIT.get(n) or BREIT.get(n[:-2]) or (1.0, 1.0)
            if n.startswith(("spine", "pelvis", "neck")):
                m = np.diag([f[0], lang, f[1]])
            else:
                e = a / np.linalg.norm(a)
                m = drehung(a, z) @ (lang * np.outer(e, e) + f[0] * (np.eye(3) - np.outer(e, e)))
        b.append(m)
        t.append(nach[ort] - m @ von[ort])
    b, t = np.array(b), np.array(t)
    mv = np.einsum("vk,vkab->vab", x["w"], b[x["j"]])
    x["p"] = np.einsum("vab,vb->va", mv, x["p"]) + np.einsum("vk,vka->va", x["w"], t[x["j"]])
    n = np.einsum("vba,vb->va", np.linalg.inv(mv), x["n"])
    x["n"] = n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    return x


def knieschoner(x):
    """his pads for knee and shin as knee pads: what is below the knee pushed together (his frame)"""
    y = x["p"][:, 1]
    x["p"][:, 1] = y = np.where(y < 0.42, 0.42 - (0.42 - y) * 0.32, y)
    x["p"][:, 2] -= 0.008 * np.clip((0.45 - y) / 0.09, 0, 1)
    return x


def schlanker(x, wir, kn):
    """what something else lies over a little narrower there, so it does not show: the boots' shafts in the trousers, the gloves in the sleeves; the pouches at
    the vest's sides flatter, the arms hang beside them; the suit's legs a little wider about the boots; a pack closer to the back, what hung a finger's breadth beside pack or vest (the sapper's bolt cutters, the
    machine gunner's launcher, the medic's shears) against it"""
    p = x["p"]
    for k in koerper(x) if wir in ("mg", "pionier", "sanitaeter") else ():
        m = (p[k].min(0) + p[k].max(0)) / 2
        if wir == "pionier" and m[0] < -0.17 and m[2] < -0.1:
            p[k, 0] += 0.016
        elif wir == "mg" and m[0] > 0.2 and m[2] < -0.1:
            p[k, 0] -= 0.012
        elif wir == "sanitaeter" and m[2] > 0.15 and np.ptp(p[k, 2]) < 0.012:
            p[k, 2] -= 0.009
    if wir.startswith("rucksack") or wir in ("fuehrer", "mg", "pionier", "sanitaeter"):
        for k in koerper(x):
            if p[k, 2].max() < -0.1:
                p[k, 2] += 0.02
    if wir == "seitenplatten":
        p[:, 0] = np.sign(p[:, 0]) * np.where(abs(p[:, 0]) > 0.195, 0.195 + (abs(p[:, 0]) - 0.195) * 0.5, abs(p[:, 0]))
    for s, n in ((1, "_l"), (-1, "_r")):
        m = p[:, 0] * s > 0
        if wir == "stiefel":
            q = p[m] - np.array([s * 0.1075, 0, -0.018])
            f = 0.16 * weich((p[m, 1] - 0.17) / 0.05)
            p[m] -= q * np.array([1, 0, 1]) * f[:, None]
        elif wir == "kombi":
            p[m] += (p[m] - np.array([s * 0.1075, 0, -0.018])) * np.array([1, 0, 1]) * (0.07 * weich((0.24 - p[m, 1]) / 0.06))[:, None]
        elif wir == "handschuhe":
            a, z = kn["forearm" + n][1], kn["hand" + n][1]
            r = (z - a) / np.linalg.norm(z - a)
            l = (z - p[m]) @ r
            p[m] -= (p[m] - z + l[:, None] * r) * (0.16 * weich((l + 0.012) / 0.03))[:, None]
    return x


# ---------------------------------------------------------------- what hangs on which bone
# His clothes hang on the bones as a tool of his spread them: the sleeve pulls the side of the jacket along when an arm goes up, the vest turns about the
# chest alone.  Here jacket, trousers and suit hang by where they are, and all that sits on the trunk by the same rule, so nothing comes through.

def weich(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def rumpf(p, kn, huefte=True, knie=0.055, kragen=True, schultern=True, saum=False):
    """{bone: weights} of places on trunk and legs: from joint to joint by height, the shoulder's part to the collar bone, the collar's to the neck, the
    legs' by side, the crotch the pelvis'; saum: the hem of a jacket, which goes from one leg to the other without a crotch"""
    y = lambda n: kn[n][1][1]
    ax, seite = abs(p[:, 0]), np.where(p[:, 0] >= 0, "_l", "_r")
    stufen, out, rest = [("spine_01", y("spine_01"), 0.05), ("spine_02", y("spine_02"), 0.06), ("spine_03", y("spine_03"), 0.06), ("neck", 1.5, 0.025)], {}, np.ones(len(p))
    for n, h, w in reversed(stufen):
        a = weich((p[:, 1] - h + w) / (2 * w)) * (weich((0.115 - ax) / 0.03) * kragen if n == "neck" else 1)
        out[n], rest = rest * a, rest * (1 - a)
    schulter = weich((ax - 0.06) / 0.11) * weich((p[:, 1] - 1.36) / 0.09) * out["spine_03"] * schultern
    out["spine_03"] = out["spine_03"] - schulter
    bein = rest * weich((0.925 - p[:, 1] + 0.07) / 0.14) * (weich(ax / 0.11) if saum else np.maximum(weich(ax / 0.045), weich((0.8 - p[:, 1]) / 0.05))) * huefte
    out["pelvis"] = rest - bein
    knie = weich((y("calf_l") - p[:, 1] + knie) / (2 * knie))
    for s in ("_l", "_r"):
        out["clavicle" + s], out["thigh" + s], out["calf" + s] = schulter * (seite == s), bein * (1 - knie) * (seite == s), bein * knie * (seite == s)
    return out


def arme(x, kn):
    """how far each corner of a jacket belongs to the arms (0 the trunk's, 1 the sleeve's), and how far to the forearm: the trunk or the sleeve is whichever it lies
    on, looking away from it; between them it changes over 5 cm of cloth to each side.  His sleeves begin low, a hand's breadth beneath the armpit: an arm that goes
    up would pull the jacket's side along like a wing, so the seam's lower end moves up into the armpit first (x's places too)"""
    _, erst, um = np.unique(x["p"].round(5), axis=0, return_index=True, return_inverse=True)
    um = um.reshape(-1)
    p, dr = x["p"][erst], um[x["ix"]]
    a, b, c = (kn[k][1] for k in ("upperarm_l", "forearm_l", "hand_l"))
    seite = np.where(p[:, 0] >= 0, 1.0, -1.0)
    n = np.zeros_like(p)
    fn = np.cross(p[dr[:, 1]] - p[dr[:, 0]], p[dr[:, 2]] - p[dr[:, 0]])
    for k in range(3):
        np.add.at(n, dr[:, k], fn)
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
    s = seite[:, None] * np.array([[1.0, 0, 0]]) + np.array([[0, 1.0, 1.0]])
    q, m = p * s, n * s
    nah = []
    for u, v in ((a, b), (b, c)):
        t = np.clip((q - u) @ (v - u) / ((v - u) @ (v - u)), 0, 1)
        nah.append(u + t[:, None] * (v - u))
    ab = [q - z for z in nah]
    weg = np.where((np.linalg.norm(ab[0], axis=1) < np.linalg.norm(ab[1], axis=1))[:, None], ab[0], ab[1])
    lang = np.linalg.norm(weg, axis=1)
    d_arm = lang - 0.065 - 0.04 * (weg * m).sum(1) / np.maximum(lang, 1e-6)
    e = np.stack([q[:, 0], np.zeros(len(q)), q[:, 2]], 1)
    el = np.linalg.norm(e, axis=1)
    d_leib = (np.hypot(q[:, 0] / 0.19, q[:, 2] / 0.13) - 1) * 0.16 - 0.04 * (e * m).sum(1) / np.maximum(el, 1e-6)
    arm = (d_arm < d_leib) & (q[:, 0] > 0.12)
    # (the loose bodies: the largest is the jacket, a pocket takes what is beneath it)
    an = [dict() for _ in p]
    for t in dr:
        for u, v in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            an[u][v] = an[v][u] = float(np.linalg.norm(p[u] - p[v]))

    def gebiete(gleich):
        wer, viele = np.full(len(p), -1), []
        for i in range(len(p)):
            if wer[i] < 0:
                wer[i], stapel, z = len(viele), [i], 0
                while stapel:
                    k = stapel.pop()
                    z += 1
                    for v in an[k]:
                        if wer[v] < 0 and gleich(k, v):
                            wer[v] = len(viele)
                            stapel.append(v)
                viele.append(z)
        return wer, np.array(viele)

    lose, z = gebiete(lambda u, v: True)
    haupt = lose == np.argmax(z)
    # (spots of the one within the other)
    stueck, z = gebiete(lambda u, v: arm[u] == arm[v])
    arm = np.where(haupt & (z[stueck] < 60), ~arm, arm)

    def wege(von):
        weit = np.full(len(p), 1e9)
        heap = []
        for u in np.flatnonzero(haupt):
            for v, l in an[u].items():
                if arm[u] != arm[v] and von[u] and l / 2 < weit[u]:
                    weit[u] = l / 2
                    heap.append((l / 2, int(u)))
        heapq.heapify(heap)
        while heap:
            d, u = heapq.heappop(heap)
            if d > weit[u]:
                continue
            for v, l in an[u].items():
                if arm[v] == arm[u] and d + l < weit[v]:
                    weit[v] = d + l
                    heapq.heappush(heap, (d + l, int(v)))
        return weit

    # ---- the seam's lower end up into the armpit: the trunk's side straight up, the sleeve's under side along the arm, close to it
    naht = haupt & np.array([any(arm[v] != arm[u] for v in an[u]) for u in range(len(p))])
    tief = naht & (q[:, 1] < q[naht, 1].min() + 0.05)
    f = weich(1 - wege(tief) / 0.2)[:, None]
    hoch = 1.365 - q[naht, 1].min()
    r = (b - a) / np.linalg.norm(b - a)
    q = q + f * np.where(arm[:, None], -r * hoch / -r[1], np.array([0, hoch, 0]))
    t = (q - a) @ r
    quer = q - a - t[:, None] * r
    dick = np.linalg.norm(quer, axis=1)
    soll = np.minimum(dick, 0.074 + 0.02 * np.clip(t / 0.2, 0, 1))
    q = np.where((arm & (f[:, 0] > 0))[:, None], q + quer * (f[:, 0] * (soll / np.maximum(dick, 1e-6) - 1))[:, None], q)
    weg = q * s - p
    lose, fest = np.flatnonzero(~haupt), np.flatnonzero(haupt)
    for i in lose:
        weg[i] = weg[fest[np.argmin(((p[fest] - p[i]) ** 2).sum(1))]]
    p = p + weg
    q = p * s
    x["p"] = p[um]
    for u in range(len(p)):
        for v in an[u]:
            an[u][v] = float(np.linalg.norm(p[u] - p[v]))
    weit = wege(np.ones(len(p), bool))
    g = weich((np.where(arm, 1, -1) * weit + 0.05) / 0.1)
    for _ in range(3):
        g = np.array([0.5 * g[i] + 0.5 * np.mean([g[v] for v in an[i]]) if an[i] else g[i] for i in range(len(p))])
    for i in lose:
        g[i] = g[fest[np.argmin(((p[fest] - p[i]) ** 2).sum(1))]]
    r = (b - a) / np.linalg.norm(b - a) + (c - b) / np.linalg.norm(c - b)
    unter = weich(((q - b) @ (r / np.linalg.norm(r)) + 0.045) / 0.09)
    return g[um], unter[um]


def ganze(x, hoechstens=0.21):
    """each corner's place, those of a loose body not larger than that its middle"""
    p = x["p"].copy()
    for k in koerper(x):
        lo, hi = p[k].min(0), p[k].max(0)
        if (hi - lo).max() < hoechstens:
            p[k] = (lo + hi) / 2
    return p


def halsloch(x):
    """the opening at the collar closed about the neck by a funnel of the same cloth (his shirt): from above one looked in, and through the back of the jacket, whose
    inside nobody modelled"""
    p, um = np.unique(x["p"].round(5), axis=0, return_inverse=True)
    um = um.reshape(-1)
    ecke, naechste, gegen = {}, {}, set()
    for t in x["ix"]:
        for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            gegen.add((um[a], um[b]))
            ecke[um[a]], ecke[um[b]] = a, b
    for a, b in gegen:
        if (b, a) not in gegen and min(p[a, 1], p[b, 1]) > 1.4:
            naechste[b] = a
    ringe = []
    while naechste:
        ring = [next(iter(naechste))]
        while ring[-1] in naechste:
            ring.append(naechste.pop(ring[-1]))
        ringe.append(ring[:-1] if ring[0] == ring[-1] else ring)
    ring = max(ringe, key=len)
    alt, mitte = [ecke[k] for k in ring], p[ring].mean(0) - [0, 0.12, 0]
    n = len(x["p"])
    neu = {k: np.concatenate([x[k], x[k][alt], x[k][alt[:1]]]) for k in x if k != "ix"}
    neu["p"][-1] = mitte
    neu["n"][n:] = [0, 1, 0]
    m = len(alt)
    ix = np.array([[n + i, n + (i + 1) % m, n + m] for i in range(m)])
    return neu | dict(ix=np.concatenate([x["ix"], ix]))


def binde(p, jacke, kn):
    """the places of an armband round the sleeve, clear of the armpit: his begins in it and runs a hand deep into the trunk, a raised arm tore it.  7.5 cm further
    down the arm, 6 mm off the cloth; what ran into the trunk closes it on the arm's inner side"""
    s = np.array([np.sign(p[:, 0].mean()), 1, 1])
    a, b = kn["upperarm_l"][1], kn["forearm_l"][1]
    r = (b - a) / np.linalg.norm(b - a)
    vorn = np.array([0, 0, 1.0]) - r * r[2]
    vorn /= np.linalg.norm(vorn)
    innen = np.cross(r, vorn)

    def zylinder(q):
        d = q * s - a
        return d @ r, d @ vorn, d @ innen
    t, f, c = zylinder(p)
    w = np.where(c <= 0, np.arctan2(f, -c), np.sign(f) * np.pi / 2 * (1 + c / c.max()))
    t = t + 0.075
    tj, fj, cj = zylinder(jacke["p"])
    rj, wj = np.hypot(fj, cj), np.arctan2(fj, -cj)
    da = (jacke["p"][:, 0] * s[0] > 0) & (tj > 0.08) & (tj < 0.27) & (rj < 0.12)
    aus = np.zeros_like(p)
    for i in range(len(p)):
        dw = (wj[da] - w[i] + np.pi) % (2 * np.pi) - np.pi
        d = np.hypot(tj[da] - t[i], 0.06 * dw)
        n = np.argsort(d)[:8]
        g = 1 / (d[n] + 0.004) ** 2
        aus[i] = (a + r * t[i] + (vorn * np.sin(w[i]) - innen * np.cos(w[i])) * (g @ rj[da][n] / g.sum() + 0.006)) * s
    return aus


def am_aermel(x, jacke, kn, baender=False):
    """what lies on a sleeve (the medic's armbands: baender; strips of the ghillie suit), as the cloth beneath it: moved with it, on its bones -> (which corners,
    their share of the arms and of the forearm)"""
    da = np.zeros(len(x["p"]), bool)
    for k in koerper(x):
        m = (x["p"][k].min(0) + x["p"][k].max(0)) / 2
        da[k] = abs(m[0]) > 0.2 and m[1] > 1.25 and m[2] > -0.15
    if not da.any():
        return da, None, None
    vor = jacke["p"].copy()
    g, unter = arme(jacke, kn)
    if baender:
        for k in koerper(x):
            if da[k].any():
                x["p"][k] = binde(x["p"][k], jacke, kn)
        # (on the arm alone, however near the jacket's side is)
        vor, g = np.where(g[:, None] > 0.5, jacke["p"], 9.0), np.ones(len(g))
    p, werte = x["p"][da], np.concatenate([np.zeros_like(vor) if baender else jacke["p"] - vor, g[:, None], unter[:, None]], 1)
    aus = []
    for v in p:
        d = np.linalg.norm(vor - v, axis=1)
        i = np.argsort(d)[:12]
        w = 1 / (d[i] + 0.004) ** 2
        aus.append(w @ werte[i] / w.sum())
    aus = np.array(aus)
    # (a strip goes as a whole)
    for k in koerper(x):
        if da[k].any() and np.ptp(x["p"][k], axis=0).max() < 0.1:
            i = np.isin(np.flatnonzero(da), k)
            aus[i] = aus[i].mean(0)
    x["p"][da] = p + aus[:, :3]
    return da, aus[:, 3], aus[:, 4]


def haengen(x, wir, art, kn, jacke=None):
    """the bones of a part anew (its j are our bones already): cloth by where it is, what sat on his trunk by the trunk's rule"""
    namen = list(kn)
    alt = np.zeros((len(x["p"]), len(namen)))
    np.add.at(alt, (np.arange(len(alt))[:, None], x["j"]), x["w"])
    w = {}
    if wir in ("jacke", "hose", "kombi"):
        g, unter = arme(x, kn) if wir != "hose" else (np.zeros(len(alt)), np.zeros(len(alt)))
        w = {n: v * (1 - g) for n, v in rumpf(x["p"], kn, saum=wir == "jacke").items()}
        for s in ("_l", "_r"):
            da = g * ((x["p"][:, 0] >= 0) == (s == "_l"))
            w["upperarm" + s], w["forearm" + s] = da * (1 - unter), da * unter
        neu = np.zeros_like(alt)
    elif wir == "stiefel":
        # (the shaft with the shin, bent above the ankle; the toes behind the ball)
        fuss, zehen = weich((0.2 - x["p"][:, 1]) / 0.13), weich((x["p"][:, 2] - kn["toe_l"][1][2] + 0.02) / 0.04)
        for s in ("_l", "_r"):
            da = (x["p"][:, 0] >= 0) == (s == "_l")
            w["calf" + s], w["foot" + s], w["toe" + s] = da * (1 - fuss), da * fuss * (1 - zehen), da * fuss * zehen
        neu = np.zeros_like(alt)
    elif wir == "knieschoner":
        # (a cup over the knee: it bends a little with it)
        w, neu = rumpf(x["p"], kn, knie=0.08), np.zeros_like(alt)
    elif art in ("tuch", "satz"):
        # (a belt over the suit turns with the suit: the pelvis' share by the same rule)
        leib = [namen.index(n) for n in ("spine_01", "spine_02", "spine_03", "clavicle_l", "clavicle_r", *(("pelvis",) if art == "satz" else ()))]
        # (what he hung on the neck stays there about the neck only: not a pack behind it, nor a cloth over the shoulder)
        weg = (abs(x["p"][:, 0]) > 0.13) | (x["p"][:, 2] < -0.14) | (x["p"][:, 1] < 1.45)
        alt[weg, leib[2]] += alt[weg, namen.index("neck")]
        alt[weg, namen.index("neck")] = 0
        teil = alt[:, leib].sum(1)
        # (a pouch turns as a whole, straps and vest bend)
        w = {n: v * teil for n, v in rumpf(ganze(x), kn, False, kragen=wir == "nackenschutz", schultern=x["p"][:, 2] > -0.17).items()}
        neu = alt.copy()
        neu[:, leib] = 0
        da, g, unter = am_aermel(x, jacke, kn, wir == "sanitaeter") if art == "satz" else (np.zeros(len(alt), bool), None, None)
        if da.any():
            neu[da] = 0
            for v in w.values():
                v[da] = 0
            for n, v in rumpf(ganze(x, 0.1)[da], kn).items():
                neu[np.flatnonzero(da), namen.index(n)] += v * (1 - g)
            for s in ("_l", "_r"):
                seite = (x["p"][da][:, 0] >= 0) == (s == "_l")
                neu[np.flatnonzero(da), namen.index("upperarm" + s)] += seite * g * (1 - unter)
                neu[np.flatnonzero(da), namen.index("forearm" + s)] += seite * g * unter
    else:
        return x
    for n, v in w.items():
        neu[:, namen.index(n)] += v
    j = np.argsort(-neu, axis=1, kind="stable")[:, :4]
    g = np.take_along_axis(neu, j, 1)
    return x | dict(j=j, w=g / g.sum(1, keepdims=True))


# ---------------------------------------------------------------- the cloth: fewer triangles, coordinates in metres

def einfacher(x, ziel):
    """fewer triangles (edge collapse by the planes' squared distances, the corners welded, the bones of the nearer end kept)"""
    _, erst, um = np.unique(x["p"].round(5), axis=0, return_index=True, return_inverse=True)
    um = um.reshape(-1)
    p, j, w = [q.copy() for q in x["p"][erst]], x["j"][erst], x["w"][erst]
    dr = [list(t) for t in {tuple(sorted(t)): t for t in map(tuple, um[x["ix"]]) if len(set(t)) == 3}.values()]
    an, q, kante = [set() for _ in p], np.zeros((len(p), 4, 4)), {}
    for i, t in enumerate(dr):
        a, b, c = (p[k] for k in t)
        n = np.cross(b - a, c - a)
        lang = np.linalg.norm(n)
        for k in t:
            an[k].add(i)
        for u, v in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            kante[(min(u, v), max(u, v))] = kante.get((min(u, v), max(u, v)), 0) + 1
        if lang > 1e-14:
            e = np.append(n / lang, -n @ a / lang)
            for k in t:
                q[k] += np.outer(e, e) * lang
    rand = {k for e, z in kante.items() if z == 1 for k in e}

    def kosten(u, v):
        m, beste = q[u] + q[v], None
        for o in ((p[u],) if u in rand else (p[v],) if v in rand else (p[u], p[v], (p[u] + p[v]) / 2)):
            h = np.append(o, 1)
            c = h @ m @ h + 1e-9 * np.sum((p[u] - p[v]) ** 2)
            if beste is None or c < beste[0]:
                beste = (c, o)
        return beste

    heap, stand, lebt, da, zahl = [], [0] * len(p), [True] * len(p), [True] * len(dr), len(dr)
    for u, v in kante:
        if not (u in rand and v in rand):
            c, o = kosten(u, v)
            heap.append((c, u, v, 0, 0, tuple(o)))
    heapq.heapify(heap)

    def kippt(u, v, o):
        for k, sonst in ((u, v), (v, u)):
            for i in an[k]:
                t = dr[i]
                if sonst in t:
                    continue
                e = [p[m] for m in t]
                n0 = np.cross(e[1] - e[0], e[2] - e[0])
                e = [o if m == k else p[m] for m in t]
                n1 = np.cross(e[1] - e[0], e[2] - e[0])
                if n0 @ n1 < 0.2 * np.linalg.norm(n0) * np.linalg.norm(n1):
                    return True
        return False

    while zahl > ziel and heap:
        _, u, v, a, b, o = heapq.heappop(heap)
        o = np.array(o)
        if not (lebt[u] and lebt[v]) or stand[u] != a or stand[v] != b or kippt(u, v, o):
            continue
        nah = u if np.sum((p[u] - o) ** 2) <= np.sum((p[v] - o) ** 2) else v
        j[u], w[u], p[u], lebt[v] = j[nah].copy(), w[nah].copy(), o, False
        q[u] += q[v]
        stand[u] += 1
        if v in rand:
            rand.add(u)
        for i in list(an[v]):
            if u in dr[i]:
                da[i] = False
                zahl -= 1
                for m in dr[i]:
                    an[m].discard(i)
            else:
                dr[i][dr[i].index(v)] = u
                an[u].add(i)
        for m in {m for i in an[u] for m in dr[i]} - {u}:
            if not (u in rand and m in rand):
                c, o = kosten(u, m)
                heapq.heappush(heap, (c, u, m, stand[u], stand[m], tuple(o)))
    ix = np.array([t for t, d in zip(dr, da) if d])
    return nur_ecken(dict(p=np.array(p), n=np.zeros((len(p), 3)), uv=np.zeros((len(p), 2)), j=j, w=w), ix)


def glatt(x, grad, uv=None):
    """the normals anew, smooth over edges below `grad` degrees, the larger triangles more (his glasses' lean to their rims); uv: other coordinates, a
    function of the triangles' corners and normals"""
    _, um = np.unique(x["p"].round(5), axis=0, return_inverse=True)
    um = um.reshape(-1)
    p = x["p"][x["ix"]]
    fn = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    fl = np.linalg.norm(fn, axis=1)
    gut = fl > 1e-12
    ix, p, fn, e = x["ix"][gut], p[gut], fn[gut], fn[gut] / fl[gut][:, None]
    ort, um_ort = um[ix], {}
    for i, t in enumerate(ort):
        for k in t:
            um_ort.setdefault(k, []).append(i)
    n = np.zeros((len(ix), 3, 3))
    for k, fs in um_ort.items():
        fs = np.array(fs)
        m = (e[fs] @ e[fs].T > np.cos(np.radians(grad))) @ fn[fs]
        m /= np.maximum(np.linalg.norm(m, axis=1, keepdims=True), 1e-12)
        for a, i in enumerate(fs):
            n[i, list(ort[i]).index(k)] = m[a]
    alle = np.concatenate([p, n, uv(p, e) if uv else x["uv"][ix], ix[:, :, None].astype(float)], -1).reshape(-1, 9)
    _, erst, um = np.unique(alle.round(6), axis=0, return_index=True, return_inverse=True)
    a = alle[erst]
    v = a[:, 8].astype(int)
    return dict(p=a[:, :3], n=a[:, 3:6], uv=a[:, 6:8], j=x["j"][v], w=x["w"][v], ix=um.reshape(-1, 3))


def kasten(p, e):
    """every triangle's coordinates from the side it looks to, in metres"""
    achse = np.argmax(abs(e) * np.array([1, 0.8, 1]), axis=1)
    vor, uv = np.sign(e[np.arange(len(e)), achse]), np.zeros((len(p), 3, 2))
    for a, (u, v) in enumerate(((2, 1), (0, 2), (0, 1))):
        m = achse == a
        uv[m] = np.stack([p[m][:, :, u] * (vor[m] * (-1 if a == 0 else 1))[:, None], -p[m][:, :, v]], -1)
    return uv


# ---------------------------------------------------------------- writing

def glb(ziel, teile, kn):
    """parts [(name, x)] on our skeleton as a glTF for modeltool --vorlage"""
    unsere = list(kn)
    g = dict(asset=dict(version="2.0", generator="soldat_vorlagen.py"), scene=0, nodes=[], meshes=[], materials=[dict(name="soldat_a")], accessors=[], bufferViews=[])
    d = bytearray()

    def acc(a, art, c, **r):
        roh = a.astype({5126: "<f4", 5125: "<u4", 5123: "<u2"}[c]).tobytes()
        d.extend(bytes(-len(d) % 16))
        g["bufferViews"].append(dict(buffer=0, byteOffset=len(d), byteLength=len(roh)))
        d.extend(roh)
        g["accessors"].append(dict(bufferView=len(g["bufferViews"]) - 1, componentType=c, count=len(a), type=art, **r))
        return len(g["accessors"]) - 1

    for n, (e, k, _) in kn.items():
        q = dict(name=n, translation=[float(v) for v in (k - (kn[e][1] if e else 0))])
        kinder = [unsere.index(c) for c in unsere if kn[c][0] == n]
        g["nodes"].append(q | (dict(children=kinder) if kinder else {}))
    ib = np.tile(np.eye(4), (len(kn), 1, 1))
    ib[:, 3, :3] = -np.array([k for _, k, _ in kn.values()])
    g["skins"] = [dict(joints=list(range(len(kn))), skeleton=0, inverseBindMatrices=acc(ib.reshape(-1, 16), "MAT4", 5126))]
    for name, x in teile:
        p = x["p"].astype("f4")
        a = dict(POSITION=acc(p, "VEC3", 5126, min=p.min(0).tolist(), max=p.max(0).tolist()), NORMAL=acc(x["n"], "VEC3", 5126), TEXCOORD_0=acc(x["uv"], "VEC2", 5126),
                 JOINTS_0=acc(x["j"] * (x["w"] > 0), "VEC4", 5123), WEIGHTS_0=acc(x["w"], "VEC4", 5126))
        g["meshes"].append(dict(name=name, primitives=[dict(attributes=a, indices=acc(x["ix"].reshape(-1), "SCALAR", 5125), material=0)]))
        g["nodes"].append(dict(name=name, mesh=len(g["meshes"]) - 1, skin=0))
    g["scenes"] = [dict(nodes=[0, *range(len(kn), len(g["nodes"]))])]
    g["buffers"] = [dict(byteLength=len(d))]
    t = json.dumps(g, separators=(",", ":")).encode()
    t += b" " * (-len(t) % 4)
    d.extend(bytes(-len(d) % 4))
    ziel.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(d)) + struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(d), b"BIN\0") + d)


def dateien():
    """{NAME.cell: [(his file, his part, ours, triangles (cloth only), islands)]}"""
    out = {"tuch": TUCH}
    for n in NATIONEN:
        if n not in LIEGT_WIE:
            out[f"ausr_{n}"] = [(f"soldat_{n}_schuetze", teil, wir, None, will) for teil, wir, will in AUSR]
        out[f"haut_{n}"] = [(f"koepfe_{n}", f"kopf_{k}", f"kopf_{k}", None, None) for k in (1, 2, 3, 4)] + [(f"soldat_{n}_schuetze", "koerper", "finger", None, None)]
    for r in ROLLEN:
        out[f"satz_{r}"] = [(f"soldat_{n}_{r}", teil, wir, None, will) for rolle, n, teil, wir, will in SATZ if rolle == r and n == "de"]
    out["satz_panzer_ost"] = [(f"soldat_{n}_{r}", teil, wir.removesuffix("_ost"), None, will) for r, n, teil, wir, will in SATZ if n == "ru"]
    return out


def farbe_von(name, aus):
    """the picture a file's triangles may be simplified by"""
    art, _, wer = name.partition("_")
    t = {"ausr": f"ausruestung_{wer}", "haut": f"haut_{wer}", "satz": f"satz_{wer.removesuffix('_ost')}_{'ru' if wer.endswith('_ost') else 'de'}"}.get(art)
    return t and aus / f"texturen/{t}_farbe.png"


def lauf(exe, *a):
    r = subprocess.run([exe, *map(str, a)], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(r.stderr or r.stdout)
    return r.stdout


def machen(auftrag):
    name, aus, exe = auftrag
    kn = knochen()
    nach = {n: k for n, (_, k, _) in kn.items()}
    teile = []

    def gebogen(datei, teil, wir, dreiecke, will):
        x, namen, von = lesen(aus / f"{datei}.glb", teil)
        if will:
            x = inseln(x, will)
        if wir == "knieschoner":
            x = knieschoner(x)
        x = biegen(x, namen, von, nach)
        x["j"] = np.array([list(kn).index(n) for n in namen])[x["j"]]
        return schlanker(halsloch(x) if wir in ("jacke", "kombi") else x, wir, kn)
    for stueck in dateien()[name]:
        _, _, wir, dreiecke, _ = stueck
        x = haengen(gebogen(*stueck), wir, name.split("_")[0], kn, gebogen(*TUCH[0]) if name.startswith("satz") else None)
        if dreiecke:
            x = glatt(einfacher(x, dreiecke), 50, kasten)
        elif "brille" in wir:
            x = glatt(x, 40)
        teile.append((wir, x))
    farbe, soll = farbe_von(name, aus), DREIECKE.get(name.removesuffix("_ost"), DREIECKE.get(name.split("_")[0]))
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as t:
        q = Path(t) / f"{name}.glb"
        glb(q, teile, kn)
        out = lauf(exe, "--vorlage", q, "--out", HIER / f"{name}.cell", *(("--dreiecke", soll, "--farben", farbe) if farbe else ()))
    gross = sum((HIER / f"{name}{e}").stat().st_size for e in (".cell", ".haut"))
    return name, re.search(r"Summe (\w+)", out)[1], f"{name}: {gross / 1e3:.0f} KB\n" + out.split("\n", 1)[1].rstrip()


def bild(auftrag):
    exe, quelle, ziel, art, n, mehr = auftrag
    lauf(exe, "--vorlage-bild", quelle, "--out", ziel, "--art", art, "--n", n, "--guete", GUETE[art], *mehr)
    return f"{ziel.name}: {ziel.stat().st_size / 1e3:.0f} KB"


def bilder(aus, exe):
    """the pictures: per nation skin and gear, per role and nation the colours of its own things, their relief once"""
    t, z, out = aus / "texturen", HIER / "bilder", []
    dazu = lambda quelle, ziel, art, zellen, mehr=(): out.append((exe, t / f"{quelle}_{art}.png", z / f"{ziel}_{art}.jxl", art, 512 if art == "orm" else 1024, ("--nur", ",".join(str(HIER / f"{c}.cell") for c in zellen), *mehr)))
    for n in NATIONEN:
        wie = LIEGT_WIE.get(n, n)
        for art in ("farbe", "normal", "orm"):
            dazu(f"haut_{n}", f"haut_{n}", art, [f"haut_{n}"])
            if art == "farbe" or n == wie:
                dazu(f"ausruestung_{n}", f"ausr_{n}", art, [f"ausr_{wie}"])
        for r in ROLLEN:
            ost = r == "panzer" and n in OST
            dazu(f"satz_{r}_{n}", f"satz_{r}_{n}", "farbe", [f"satz_{r}{'_ost' * ost}"], ("--gruen", KREUZE) if r == "sanitaeter" else ())
    for r in ROLLEN:
        for art in ("normal", "orm"):
            dazu(f"satz_{r}_de", f"satz_{r}", art, [f"satz_{r}"])
    for art in ("normal", "orm"):
        dazu("satz_panzer_ru", "satz_panzer_ost", art, ["satz_panzer_ost"])
    return out


def main():
    a = sys.argv[1:]
    wert = lambda n: a[a.index(n) + 1] if n in a else None
    fremd = [x for x in a if x.startswith("--") and x not in ("--aus", "--modeltool", "--ohne-bilder")]
    if fremd or not wert("--aus"):
        raise SystemExit(__doc__)
    exe, aus = Path(wert("--modeltool") or ROOT / "build/release/win/modeltool.exe").resolve(), Path(wert("--aus"))
    nur = [x for k, x in enumerate(a) if not x.startswith("--") and (k == 0 or a[k - 1] not in ("--aus", "--modeltool"))]
    alle = dateien()
    (HIER / "bilder").mkdir(parents=True, exist_ok=True)
    m = MASSE.read_text(encoding="utf-8")
    summen = dict(re.findall(r'(\w+): "([0-9a-f]{16})"', m))
    with ProcessPoolExecutor(4) as p:
        for name, summe, text in p.map(machen, [(n, aus, exe) for n in nur or alle]):
            summen[name] = summe
            print(text, flush=True)
        if "--ohne-bilder" not in a:
            for z in p.map(bild, bilder(aus, exe)):
                print(z, flush=True)
    MASSE.write_text(re.sub(r"let SUMMEN = \{[^}]*\}", "let SUMMEN = {\n" + "".join(f'  {n}: "{summen[n]}",\n' for n in alle if n in summen) + "}", m), encoding="utf-8")
    print(f"{sum(q.stat().st_size for q in HIER.rglob('*') if q.is_file()) / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
