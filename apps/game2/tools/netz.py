#!/usr/bin/env python3
"""netz.py -- what the traffic and the tram of game 2 drive on (docs/GAME2.md, "Welle 5: Straßenbahn und Verkehr"), derived from
the town's plan (content/stadt/citymap.jfs, GameCAD's export, never edited here) into two data files the game reads itself
(game2_core/daten.rs):

  content/fahrzeuge/linie.jfs    the tram's line: the middle of the rails the town has (its corners rounded by at most 1.5 cm), the
                                 speed the curves and the market allow, the stops with their places along it, the side of the sign
  content/fahrzeuge/netz.jfs     the roads: the lanes (right-hand traffic) between the junctions, the ways through each junction with
                                 their right of way and which of them cross, where a way crosses the rails, the edges of the built
                                 town where vehicles come and go

  python apps/game2/tools/netz.py             write both
  python apps/game2/tools/netz.py --pruefen   compare them with what the plan gives now (exit 1 when one differs)
  python apps/game2/tools/netz.py --bild F    (with either) a picture of the net as an SVG into F

Ground coordinates [x, z] in metres, x east, z south, as in the plan.  Only the standard library; every number rounded to a
millimetre, so the files are the same on every system.

The rules (all numbers below, META): a lane runs beside the middle of its street at a quarter of the width, in a street with the
tram far enough out that a cart and a tram pass each other.  At a junction a lane ends where the corridor of the widest other street
begins, plus the radius of the kerb; the ways between two lanes are curves (a quarter turn to the right about 5 to 7 m of radius).  The
market, the station square and the castle's court have no lanes in the plan: their ways go through points given here by hand
(PLAETZE) and are checked like the others against everything that stands there (the plan's points, the signs and poles of the tram, the
people of orte.jfs) and against the ground (road or square under all four wheels).  Streets of 4 m and less carry no traffic (the
plan's "lanes").  Outside the built cells a country road goes on for RAUS metres: there vehicles come and go."""
import json
import math
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CONTENT = ROOT / "apps" / "game2" / "content"
ZIEL = CONTENT / "fahrzeuge"

# the tram
RUNDEN = 0.015        # a corner of the rails' middle rounded: the curve at most this far from the corner
RADSTAND = 2.2        # the car's wheel base (bahn_masse.jfs: radstand)
V_STADT = 25 / 3.6    # in the streets
V_MARKT = 15 / 3.6    # over the market, among people
QUER = 0.75           # sideways acceleration in a curve (m/s2)
BAHN_HALB = 1.02      # half the car's width
ENDE = 5.2            # the middle of the car this far from the ends of the rails
# the roads
BREIT = 0.85          # half the widest vehicle
LANG = 2.2            # half the longest vehicle's wheel base and overhang (the check of the ground under it)
PUFFER = 4.32         # half the tram car's length (bahn_masse.jfs)
VORN, HINTEN = 2.10, 2.15  # a motor vehicle from its middle to its ends (verkehr.rs)
LUFT_BAHN = 0.30      # over a junction: nearer than this to the tram's car a vehicle waits (in the lanes LUFT has to do)
LUFT = 0.20           # between a vehicle and what stands beside it
RAUS = 260.0          # a country road goes on this far beyond the built cells
SCHRITT = 1.0         # the points of a way are at most so far apart in curves


# ---- the plan (the subset of JFScript that holds data)
def lesen(pfad):
    src = pfad.read_text(encoding="utf-8")
    tok = re.compile(r'\s+|//[^\n]*|(?P<n>-?\d+(?:\.\d+)?)|(?P<s>"(?:[^"\\]|\\.)*")|(?P<i>[A-Za-z_]\w*)|(?P<p>[\[\]{}:,=])')
    out, pos = [], 0
    while pos < len(src):
        m = tok.match(src, pos)
        if not m:
            raise SystemExit(f"{pfad.name}: unerwartet: {src[pos:pos + 40]!r}")
        pos = m.end()
        if m.lastgroup:
            out.append((m.lastgroup, m.group()))

    def wert(i):
        k, t = out[i]
        if k == "n":
            return float(t), i + 1
        if k == "s":
            return json.loads(t), i + 1
        if k == "i":
            return {"true": True, "false": False, "nil": None}[t], i + 1
        if t == "[":
            a, i = [], i + 1
            while out[i][1] != "]":
                v, i = wert(i)
                a.append(v)
                i += out[i][1] == ","
            return a, i + 1
        d, i = {}, i + 1
        while out[i][1] != "}":
            key = json.loads(out[i][1]) if out[i][0] == "s" else out[i][1]
            v, i = wert(i + 2)
            d[key] = v
            i += out[i][1] == ","
        return d, i + 1

    res, i = {}, 0
    while i < len(out):
        v, j = wert(i + 3)
        res[out[i + 1][1]] = v
        i = j
    return res


# ---- geometry on lists of [x, z]
def laenge(p):
    return sum(math.dist(a, b) for a, b in zip(p, p[1:]))


def bogen(p):
    s = [0.0]
    for a, b in zip(p, p[1:]):
        s.append(s[-1] + math.dist(a, b))
    return s


def bei(p, S, s):
    """the point and the direction at arc length s (beyond the ends straight on)"""
    k = 0
    if s > 0:
        lo, hi = 0, len(S) - 1
        while hi - lo > 1:
            m = (lo + hi) // 2
            if S[m] <= s:
                lo = m
            else:
                hi = m
        k = lo
    a, b = p[k], p[k + 1]
    l = S[k + 1] - S[k]
    d = ((b[0] - a[0]) / l, (b[1] - a[1]) / l)
    t = s - S[k]
    return [a[0] + d[0] * t, a[1] + d[1] * t], d


def kasten(p, S, s, achse, hinten, vorn, halb):
    """a vehicle whose middle is at s of a way, its axles `achse` before and behind it on the way: (middle, direction, ends, half width)"""
    a, b = bei(p, S, s - achse)[0], bei(p, S, s + achse)[0]
    l = math.dist(a, b)
    return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], ((b[0] - a[0]) / l, (b[1] - a[1]) / l), hinten, vorn, halb


def kasten_abstand(a, b):
    """how near two of them are (0: they touch): points round the one to the other, and the other way round"""
    best = 1e9
    for (m, d, h, v, w), (n, e, h1, v1, w1) in ((a, b), (b, a)):
        for k in range(7):
            l = h + (v - h) * k / 6
            for q in (-w, w):
                x, z = m[0] + d[0] * l - d[1] * q - n[0], m[1] + d[1] * l + d[0] * q - n[1]
                u, t = x * e[0] + z * e[1], abs(-x * e[1] + z * e[0]) - w1
                u = max(h1 - u, u - v1)
                best = min(best, math.hypot(max(u, 0.0), max(t, 0.0)))
    return best


def naechster(p, S, q):
    """(distance, arc length, side: > 0 left of the direction) of q from the line"""
    best = (1e18, 0.0, 0.0)
    for k, (a, b) in enumerate(zip(p, p[1:])):
        dx, dz = b[0] - a[0], b[1] - a[1]
        l = math.hypot(dx, dz)
        if l < 1e-9:
            continue
        t = max(0.0, min(1.0, ((q[0] - a[0]) * dx + (q[1] - a[1]) * dz) / (l * l)))
        d = math.hypot(q[0] - a[0] - dx * t, q[1] - a[1] - dz * t)
        if d < best[0] - 1e-12:
            best = (d, S[k] + l * t, ((q[0] - a[0]) * dz - (q[1] - a[1]) * dx) / l)
    return best


def ausschnitt(p, s0, s1):
    """the line from s0 to s1"""
    S = bogen(p)
    out = [bei(p, S, s0)[0]]
    out += [q for q, s in zip(p, S) if s0 + 1e-6 < s < s1 - 1e-6]
    out.append(bei(p, S, s1)[0])
    return out


def runden(p, r, r_max=None):
    """every corner replaced by an arc of radius r (shorter where the pieces are short); r a number, or a function of the corner's
    half angle (what keeps the arc within a distance of the corner)"""
    out = [p[0]]
    n = len(p)
    for i in range(1, n - 1):
        a, b, c = p[i - 1], p[i], p[i + 1]
        l0, l1 = math.dist(a, b), math.dist(b, c)
        u = ((b[0] - a[0]) / l0, (b[1] - a[1]) / l0)
        v = ((c[0] - b[0]) / l1, (c[1] - b[1]) / l1)
        kreuz, skalar = u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]
        w = math.atan2(kreuz, skalar)
        if abs(w) < 1e-4:
            out.append(b)
            continue
        t2 = math.tan(abs(w) / 2)
        rr = r(abs(w) / 2) if callable(r) else r
        if r_max:
            rr = min(rr, r_max)
        t = min(rr * t2, 0.49 * l0, 0.49 * l1)
        rr = t / t2
        m = max(4, math.ceil(abs(w) / 0.12), math.ceil(abs(w) * rr / 2.5))
        sg = 1.0 if w > 0 else -1.0
        p0 = (b[0] - u[0] * t, b[1] - u[1] * t)
        # the centre on the side it turns to: the normal of u turned by 90 degrees towards v
        nx, nz = -u[1] * sg, u[0] * sg
        cx, cz = p0[0] + nx * rr, p0[1] + nz * rr
        for k in range(m + 1):
            g = abs(w) * k / m
            # from the centre to the start: -n; turned by g towards v
            ex = -nx * math.cos(g) + u[0] * math.sin(g)
            ez = -nz * math.cos(g) + u[1] * math.sin(g)
            out.append([cx + ex * rr, cz + ez * rr])
    out.append(p[-1])
    return out


def versetzt(p, off):
    """the line moved by off to the right of its direction (right of (dx, dz) is (-dz, dx): x east, z south)"""
    n = len(p)
    out = []
    for i in range(n):
        nx = nz = 0.0
        for j in (i - 1, i):
            if 0 <= j < n - 1:
                dx, dz = p[j + 1][0] - p[j][0], p[j + 1][1] - p[j][1]
                l = math.hypot(dx, dz)
                nx += -dz / l
                nz += dx / l
        l = math.hypot(nx, nz)
        nx, nz = nx / l, nz / l
        j = min(i, n - 2)
        dx, dz = p[j + 1][0] - p[j][0], p[j + 1][1] - p[j][1]
        l = math.hypot(dx, dz)
        c = nx * -dz / l + nz * dx / l
        out.append([p[i][0] + nx * off / c, p[i][1] + nz * off / c])
    return out


def saeubern(p, eps=0.006):
    """points that a straight line between their neighbours passes within eps go (Douglas and Peucker), doubled ones too"""
    q = [p[0]]
    for a in p[1:]:
        if math.dist(a, q[-1]) > 0.02:
            q.append(a)
    if len(q) > 1 and math.dist(q[-1], p[-1]) > 0:
        q[-1] = p[-1]
    behalten = [False] * len(q)
    behalten[0] = behalten[-1] = True
    stapel = [(0, len(q) - 1)]
    while stapel:
        i, j = stapel.pop()
        a, b = q[i], q[j]
        l = math.dist(a, b)
        best, kb = -1.0, -1
        for k in range(i + 1, j):
            if l < 1e-9:
                d = math.dist(a, q[k])
            else:
                d = abs((q[k][0] - a[0]) * (b[1] - a[1]) - (q[k][1] - a[1]) * (b[0] - a[0])) / l
            if d > best:
                best, kb = d, k
        if best > eps:
            behalten[kb] = True
            stapel += [(i, kb), (kb, j)]
    return [a for a, w in zip(q, behalten) if w]


def im_ring(r, x, z):
    innen = False
    for a, b in zip(r, r[1:] + r[:1]):
        if (a[1] > z) != (b[1] > z) and a[0] + (z - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) > x:
            innen = not innen
    return innen


# ---- the tram's line
def bahn_linie(plan):
    t = plan["trams"][0]
    roh = t["points"]
    # a corner of half angle h rounded with radius r leaves it by r (1 / cos h - 1)
    linie = saeubern(runden(roh, lambda h: RUNDEN / (1 / math.cos(h) - 1) if h > 1e-3 else 1e6, 60.0), 0.002)
    S = bogen(linie)
    L = S[-1]
    Sroh = bogen(roh)
    weit = max(naechster(roh, Sroh, q)[0] for q in linie)
    assert weit <= 0.02, f"die Linie liegt {weit * 100:.1f} cm neben den Schienen"
    # the car's heading is the chord between its axles: how fast it turns along the way is its curve
    ds = 0.25
    n = int(L / ds)
    hb = RADSTAND / 2

    def kurs(s):
        a, b = bei(linie, S, s - hb)[0], bei(linie, S, s + hb)[0]
        return math.atan2(b[1] - a[1], b[0] - a[0])
    kr = []
    for k in range(n + 1):
        s = k * ds
        d = kurs(s + 0.6) - kurs(s - 0.6)
        d = (d + math.pi) % (2 * math.pi) - math.pi
        kr.append(abs(d) / 1.2)
    markt = next(s for s in plan["squares"] if s["kind"] == "market")["ring"]
    v = []
    for k in range(n + 1):
        s = k * ds
        g = V_MARKT if im_ring(markt, *bei(linie, S, s)[0]) else V_STADT
        # (the slowest of 4 m around: the car is long, and the driver knows the line)
        eng = max(kr[max(0, k - 16):k + 17])
        if eng > 1e-4:
            g = min(g, math.sqrt(QUER / eng))
        v.append(max(1.6, g))
    # as steps: [from, speed], a new one when it changes by more than 0.2 m/s; the lower one counts
    tempo = []
    i = 0
    while i <= n:
        j = i
        lo = hi = v[i]
        while j + 1 <= n and max(hi, v[j + 1]) - min(lo, v[j + 1]) <= 0.35:
            j += 1
            lo, hi = min(lo, v[j]), max(hi, v[j])
        tempo.append([round(i * ds, 2), round(lo, 2)])
        i = j + 1
    halte = []
    for h in t["stops"]:
        s = naechster(linie, S, h["at"])[1]
        s = min(max(s, ENDE), L - ENDE)
        seite = naechster(linie, S, h["sign"])[2]
        halte.append({"name": h["name"], "s": round(s, 2), "schild": h["sign"], "seite": 1 if seite > 0 else -1})
    return {"linie": linie, "S": S, "laenge": L, "tempo": tempo, "halte": halte, "weit": weit, "kruemmung": max(kr), "roh": roh}


# ---- the roads
class Knoten:
    def __init__(self, x, z):
        self.ort = [x, z]
        self.enden = []      # (street edge, at its start?)
        self.art = "kreuzung"


# the squares without lanes in the plan: which ends of streets meet there (the street's name, a point near its end), and the ways
# through them by hand: from end a to end b through these points (the lanes' ends are added); every other pair a curve of its own
PLAETZE = [
    {"name": "Marktplatz", "mitte": [-255.0, -10.0], "enden": [["Hohe Straße", [-319.0, -11.0]], ["Brückenstraße", [-191.5, -21.0]], ["Obertorstraße", [-271.0, -43.0]], ["Untertorstraße", [-243.0, 17.0]]],
     "wege": {
         # eastwards south of the rails and the poles, westwards between the stop, where people wait, and the fountain
         (0, 1): [[-306.0, -5.6], [-255.0, -10.0], [-212.0, -13.2]],
         (1, 0): [[-207.0, -24.0], [-236.0, -23.6], [-262.0, -23.2], [-303.0, -17.6]],
         (0, 2): [[-306.0, -5.8], [-292.0, -6.5], [-277.5, -16.0], [-271.2, -32.0]],
         (0, 3): [[-306.0, -5.6], [-262.0, -9.4], [-247.0, -2.0]],
         (1, 2): [[-207.0, -24.0], [-240.0, -23.6], [-262.0, -22.9], [-268.4, -32.0]],
         (1, 3): [[-207.0, -22.5], [-232.0, -14.0], [-243.0, 0.0]],
         (2, 0): [[-272.6, -35.0], [-279.0, -21.0], [-303.0, -17.0]],
         (2, 1): [[-272.4, -34.0], [-273.0, -20.0], [-258.0, -9.8], [-212.0, -13.2]],
         (2, 3): [[-272.4, -34.0], [-273.0, -20.0], [-258.0, -8.0], [-246.6, 2.0]],
         (3, 0): [[-240.5, 4.0], [-243.4, -14.0], [-246.4, -23.4], [-266.0, -22.8], [-303.0, -17.4]],
         (3, 1): [[-239.8, 4.0], [-232.0, -10.6], [-212.0, -13.2]],
         (3, 2): [[-240.5, 4.0], [-243.4, -14.0], [-246.4, -23.4], [-263.0, -22.9], [-268.6, -32.0]],
     }},
    {"name": "Bahnhofsplatz", "mitte": [-728.0, 7.5], "enden": [["Bahnhofstraße", [-700.0, 7.5]], ["Am Bahnhof", [-732.5, -35.0]], ["Am Bahnhof", [-732.5, 50.0]]],
     "wege": {
         (0, 1): [[-710.0, 1.5], [-724.0, -8.0], [-730.6, -24.0]],
         (0, 2): [[-710.0, 2.0], [-725.0, 8.0], [-733.8, 24.0], [-734.4, 38.0]],
         (1, 0): [[-734.4, -24.0], [-731.0, -4.0], [-718.0, 10.4], [-706.0, 13.0]],
         (1, 2): [[-734.4, -24.0], [-736.5, 8.0], [-734.4, 38.0]],
         (2, 0): [[-730.6, 38.0], [-726.0, 24.0], [-714.0, 14.4], [-706.0, 13.6]],
         (2, 1): [[-730.6, 38.0], [-728.0, 8.0], [-730.6, -24.0]],
     }},
]
# the player begins at the stop "Markt" (content/spiel/orte.jfs)
START = [-254.0, -20.0]
# an end of a street where vehicles turn round: the middle of the turn, its radius, the side
WENDEN = {"Schloßstraße": {"ort": [360.0, -268.0], "punkte": [[368.0, -269.6], [379.0, -271.0], [386.0, -277.0], [382.0, -284.5], [374.5, -283.5], [368.0, -276.5], [364.4, -271.0], [361.8, -270.0]]}}
TEMPO = {"main": 5.6, "side": 4.7, "country": 7.5}


def netz(plan, bahn):
    cells = plan["town"]["cells"]
    Z = plan["town"]["cell"]
    gebaut = [cells["i0"] * Z, cells["k0"] * Z, (cells["i1"] + 1) * Z, (cells["k1"] + 1) * Z]

    def innen(q, rand=0.0):
        return gebaut[0] - rand <= q[0] <= gebaut[2] + rand and gebaut[1] - rand <= q[1] <= gebaut[3] + rand
    # the streets within the built town (the country roads RAUS beyond it), as lines with their crossings
    str_ = []
    for w in plan["streets"]:
        p = [list(q) for q in w["points"]]
        if not any(innen(q) for q in p):
            continue
        # cut where it leaves the built cells for good
        S = bogen(p)
        raus = None
        s = 0.0
        drin = False
        while s <= S[-1]:
            q = bei(p, S, s)[0]
            if innen(q):
                drin, raus = True, None
            elif drin and raus is None:
                raus = s
            s += 0.5
        if raus is not None:
            p = ausschnitt(p, 0.0, min(S[-1], raus + RAUS))
        str_.append({"w": w, "p": p, "rand": raus})
    namen = [x["w"]["name"] for x in str_]
    plaetze = []
    for pl in PLAETZE:
        e = []
        for name, ort in pl["enden"]:
            treffer = [(k, anf) for k, x in enumerate(str_) if x["w"]["name"] == name for anf in (True, False) if math.dist(x["p"][0 if anf else -1], ort) < 0.6]
            assert len(treffer) == 1, (name, ort, treffer)
            e.append(treffer[0])
        plaetze.append(e)
    # where streets meet: an end of one on another, or a crossing of two
    schnitte = [[] for _ in str_]      # per street (arc length, point)
    for i, a in enumerate(str_):
        for j, b in enumerate(str_):
            if j <= i:
                continue
            Sa, Sb = bogen(a["p"]), bogen(b["p"])
            gefunden = []
            for x, Sx, y, Sy, tausch in ((a, Sa, b, Sb, False), (b, Sb, a, Sa, True)):
                for q, s in ((x["p"][0], 0.0), (x["p"][-1], Sx[-1])):
                    d, t, _ = naechster(y["p"], Sy, q)
                    if d < 0.8:
                        gefunden.append((t, s) if tausch else (s, t))
            for ka in range(len(a["p"]) - 1):
                for kb in range(len(b["p"]) - 1):
                    p0, p1, q0, q1 = a["p"][ka], a["p"][ka + 1], b["p"][kb], b["p"][kb + 1]
                    d = (p1[0] - p0[0]) * (q1[1] - q0[1]) - (p1[1] - p0[1]) * (q1[0] - q0[0])
                    if abs(d) < 1e-9:
                        continue
                    t = ((q0[0] - p0[0]) * (q1[1] - q0[1]) - (q0[1] - p0[1]) * (q1[0] - q0[0])) / d
                    u = ((q0[0] - p0[0]) * (p1[1] - p0[1]) - (q0[1] - p0[1]) * (p1[0] - p0[0])) / d
                    if 0 <= t <= 1 and 0 <= u <= 1:
                        gefunden.append((Sa[ka] + t * math.dist(p0, p1), Sb[kb] + u * math.dist(q0, q1)))
            einzeln = []
            for g in gefunden:
                if all(abs(g[0] - h[0]) > 2.0 for h in einzeln):
                    einzeln.append(g)
            for sa, sb in einzeln:
                schnitte[i].append((sa, sb, j))
                schnitte[j].append((sb, sa, i))
    knoten = []

    def finde(q, r=1.5):
        for k, n in enumerate(knoten):
            if math.dist(n.ort, q) < r:
                return k
        knoten.append(Knoten(*q))
        return len(knoten) - 1
    # the edges: each street cut at its crossings
    kanten = []
    for i, a in enumerate(str_):
        S = bogen(a["p"])
        ss = sorted({0.0, S[-1]} | {round(s, 3) for s, _, _ in schnitte[i]})
        eng = [ss[0]]
        for s in ss[1:]:
            if s - eng[-1] > 2.0:
                eng.append(s)
        if S[-1] - eng[-1] < 2.0:
            eng[-1] = S[-1]
        eng[0] = 0.0
        for s0, s1 in zip(eng, eng[1:]):
            kanten.append({"str": i, "s0": s0, "s1": s1, "p": ausschnitt(a["p"], s0, s1)})
    for e, k in enumerate(kanten):
        for anf in (True, False):
            q = k["p"][0 if anf else -1]
            # an end in one of the squares: the square's node
            platz = None
            for pi, pe in enumerate(plaetze):
                for ei, (sk, sa) in enumerate(pe):
                    if sk == k["str"] and sa == anf and math.dist(str_[sk]["p"][0 if sa else -1], q) < 0.01:
                        platz = (pi, ei)
            if platz:
                name = PLAETZE[platz[0]]["name"]
                n = next((x for x, kn in enumerate(knoten) if kn.art == name), None)
                if n is None:
                    knoten.append(Knoten(*PLAETZE[platz[0]]["mitte"]))
                    n = len(knoten) - 1
                    knoten[n].art = name
                    knoten[n].platz = platz[0]
                    knoten[n].plaetze = {}
                knoten[n].plaetze[(e, anf)] = platz[1]
            else:
                n = finde(q)
            knoten[n].enden.append((e, anf))
            k["von" if anf else "nach"] = n
    # the corridor of a street at a junction: where the lanes of each edge end
    halb = lambda e: str_[kanten[e]["str"]]["w"]["width"] / 2
    for n, kn in enumerate(knoten):
        if len(kn.enden) == 1 and kn.art == "kreuzung":
            e, anf = kn.enden[0]
            a = str_[kanten[e]["str"]]
            kn.art = "rand" if a["rand"] is not None and not innen(kn.ort, -1.0) else "ende"
    for e, k in enumerate(kanten):
        w = str_[k["str"]]["w"]
        for anf in (True, False):
            n = k["von" if anf else "nach"]
            kn = knoten[n]
            trim = 0.0
            if kn.art == "kreuzung":
                # walk away from the junction until the lane's corridor is free of every other street by its kerb's radius
                S = bogen(k["p"])
                radius = max([w["radius"]] + [str_[kanten[f]["str"]]["w"]["radius"] for f, _ in kn.enden])
                s = 0.0
                while s < 0.45 * S[-1]:
                    q, d = bei(k["p"], S, s if anf else S[-1] - s)
                    frei = True
                    for f, fa in kn.enden:
                        if f == e and fa == anf:
                            continue
                        # (the street's straight continuation beyond the junction is no obstacle)
                        fp = kanten[f]["p"]
                        fS = bogen(fp)
                        g = bei(fp, fS, 0.0 if fa else fS[-1])[1]
                        g = g if fa else (-g[0], -g[1])
                        weg = d if anf else (-d[0], -d[1])
                        if g[0] * weg[0] + g[1] * weg[1] < -0.8:
                            continue
                        dist = naechster(fp, fS, q)[0]
                        if dist < halb(f) + radius + 0.8:
                            frei = False
                    if frei:
                        break
                    s += 0.25
                trim = max(s, 3.0)
            k["trim_a" if anf else "trim_e"] = trim
    # the lanes: two per edge
    spuren = []
    hindernisse = []
    for q in plan["points"]:
        r = {"fountain": 2.6, "monument": 2.2, "column": 0.75, "bench": 1.0, "lamp": 0.25, "lamp_electric": 0.2, "tree": 0.5}.get(q["kind"])
        if r:
            hindernisse.append((q["at"], r, q["kind"]))
    for q in plan["trees"]:
        hindernisse.append((q["at"], 0.4, "Baum"))
    for m in plan["tram_poles"]:
        hindernisse.append((m["at"], 0.3, "Mast"))
    for h in plan["trams"][0]["stops"]:
        hindernisse.append((h["sign"], 0.1, "Haltestelle"))
    orte = (CONTENT / "spiel" / "orte.jfs").read_text(encoding="utf-8")
    # (where people stand and wait, and where the player begins: room beside them, 0.65 m as the people keep it)
    hindernisse.append((START, 0.85, "der Anfang des Spiels"))
    for x in range(-259, -250):
        hindernisse.append(([x, -18.8], 0.55, "wer an der Haltestelle Markt wartet"))
    for m in re.finditer(r'\{name: "(\w+)", ort: \[([-\d.]+), [-\d.]+, ([-\d.]+)\]', orte):
        hindernisse.append(([float(m.group(2)), float(m.group(3))], 0.6, m.group(1)))
    flaechen = [(g["kind"], g["rings"], (min(q[0] for r in g["rings"] for q in r), min(q[1] for r in g["rings"] for q in r),
                                         max(q[0] for r in g["rings"] for q in r), max(q[1] for r in g["rings"] for q in r))) for g in plan["ground"]]

    def art_bei(q):
        for br in plan["bridges"]:
            a, b = br["a"], br["b"]
            if br["way"] and naechster([a, b], [0.0, math.dist(a, b)], q)[0] < br["width"] / 2 - 2.0:
                return "road"
        for kind, rings, b in flaechen:
            if b[0] <= q[0] <= b[2] and b[1] <= q[1] <= b[3] and sum(im_ring(r, *q) for r in rings) % 2 == 1:
                return kind
        return None
    klagen = []

    def pruefen(p, wo, streng=True):
        """the corridor of a way: nothing stands in it, road or square under both sides"""
        S = bogen(p)
        for q, r, was in hindernisse:
            d = naechster(p, S, q)[0]
            if d < r + BREIT + LUFT:
                klagen.append(f"{wo}: {was} bei {q}: {d - r - BREIT:.2f} m Luft")
        s = 0.0
        schlecht = {}
        while s <= S[-1]:
            q, d = bei(p, S, s)
            if innen(q, -1.0):
                for sg in (-1, 1):
                    a = art_bei([q[0] - d[1] * sg * BREIT, q[1] + d[0] * sg * BREIT])
                    if a not in ("road", "plaza", "square"):
                        schlecht.setdefault(a, []).append(round(s, 1))
            s += 1.0
        for a, ss in schlecht.items():
            if streng:
                klagen.append(f"{wo}: {a} unter einem Rad, {len(ss)} m ab {ss[0]} bei {bei(p, S, ss[0])[0]}")

    for e, k in enumerate(kanten):
        a = str_[k["str"]]
        w = a["w"]
        S = bogen(k["p"])
        mitte = ausschnitt(k["p"], k["trim_a"], S[-1] - k["trim_e"])
        mitte = saeubern(runden(mitte, 22.0), 0.004)
        b = w["width"]
        off = b / 4
        if w["tram"]:
            off = max(off, min(b / 2 - 1.30, BAHN_HALB + 0.45 + BREIT + 0.35))
        for hin in (True, False):
            p = versetzt(mitte, off) if hin else versetzt(mitte[::-1], off)
            p = saeubern(p, 0.004)
            spuren.append({"strasse": w["name"], "klasse": w["class"], "kante": e, "hin": hin, "von": k["von"] if hin else k["nach"],
                           "nach": k["nach"] if hin else k["von"], "p": p, "off": off, "breite": b, "tram": w["tram"]})
            pruefen(p, f"Spur {w['name']} {'hin' if hin else 'zurück'} ({len(spuren) - 1})")

    # the ways through the junctions
    def kurve(a, ra, b, rb):
        """from a with direction ra to b with rb: straight, then an arc, then straight, where the two lines meet ahead; else a
        cubic curve"""
        d = ra[0] * rb[1] - ra[1] * rb[0]
        if abs(d) > 0.17:
            t = ((b[0] - a[0]) * rb[1] - (b[1] - a[1]) * rb[0]) / d
            u = ((b[0] - a[0]) * ra[1] - (b[1] - a[1]) * ra[0]) / d
            if t > 0.5 and -u > 0.5:
                ecke = [a[0] + ra[0] * t, a[1] + ra[1] * t]
                return saeubern(runden([a, ecke, b], 60.0), 0.004)
        l = math.dist(a, b)
        c0 = [a[0] + ra[0] * l * 0.38, a[1] + ra[1] * l * 0.38]
        c1 = [b[0] - rb[0] * l * 0.38, b[1] - rb[1] * l * 0.38]
        out = []
        for k in range(25):
            t = k / 24
            f = ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3)
            out.append([sum(f[i] * q[j] for i, q in enumerate((a, c0, c1, b))) for j in (0, 1)])
        return saeubern(out, 0.004)

    wege = []
    for n, kn in enumerate(knoten):
        rein = [i for i, s in enumerate(spuren) if s["nach"] == n]
        ab = [i for i, s in enumerate(spuren) if s["von"] == n]
        for i in rein:
            si = spuren[i]
            a, ra = si["p"][-1], bei(si["p"], bogen(si["p"]), laenge(si["p"]) - 1e-6)[1]
            for j in ab:
                sj = spuren[j]
                b, rb = sj["p"][0], bei(sj["p"], bogen(sj["p"]), 1e-6)[1]
                if si["kante"] == sj["kante"]:
                    if kn.art != "ende":
                        continue
                    wende = WENDEN.get(si["strasse"])
                    if not wende:
                        continue
                    p = saeubern(runden([a] + [list(q) for q in wende["punkte"]] + [b], 5.0), 0.01)
                    art = "wende"
                elif hasattr(kn, "plaetze"):
                    ea, eb = kn.plaetze[(si["kante"], not si["hin"])], kn.plaetze[(sj["kante"], sj["hin"])]
                    pts = PLAETZE[kn.platz]["wege"][(ea, eb)]
                    p = saeubern(runden([a] + [list(q) for q in pts] + [b], 14.0), 0.01)
                    w = math.atan2(ra[0] * rb[1] - ra[1] * rb[0], ra[0] * rb[0] + ra[1] * rb[1])
                    art = "gerade" if abs(w) < 0.6 else ("rechts" if w > 0 else "links")
                else:
                    p = kurve(a, ra, b, rb)
                    w = math.atan2(ra[0] * rb[1] - ra[1] * rb[0], ra[0] * rb[0] + ra[1] * rb[1])
                    art = "gerade" if abs(w) < 0.6 else ("rechts" if w > 0 else "links")
                # the right of way: the rank of the street it comes from (a street that goes through a junction of three before one
                # that ends there), a turn to the left behind the others
                rang = {"main": 4, "country": 2, "side": 2}[si["klasse"]]
                if len(kn.enden) == 3 and not hasattr(kn, "plaetze"):
                    durch = any(kanten[f]["str"] == kanten[si["kante"]]["str"] for f, _ in kn.enden if f != si["kante"])
                    rang += 1 if durch else 0
                rang = rang * 2 - (1 if art == "links" else 0)
                wege.append({"knoten": n, "von": i, "nach": j, "art": art, "p": p, "rang": rang})
                pruefen(p, f"Weg {len(wege) - 1} {si['strasse']} ({i}) -> {sj['strasse']} ({j}) {art}")
    # which ways of a junction cross or join: their corridors come within a vehicle's width of each other
    for w in wege:
        w["kreuzt"] = []
    nach_knoten = {}
    for i, w in enumerate(wege):
        nach_knoten.setdefault(w["knoten"], []).append(i)

    def dicht(p, schritt=0.5):
        S = bogen(p)
        m = max(1, math.ceil(S[-1] / schritt))
        return [bei(p, S, S[-1] * k / m)[0] for k in range(m + 1)]
    for ws in nach_knoten.values():
        d = {i: dicht(wege[i]["p"]) for i in ws}
        for x, i in enumerate(ws):
            for j in ws[x + 1:]:
                # (two ways from one lane: the vehicles come one after the other, the distance between them does)
                if wege[i]["von"] == wege[j]["von"]:
                    continue
                if min((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 for a in d[i] for b in d[j]) < (2 * BREIT + 0.35) ** 2:
                    wege[i]["kreuzt"].append(j)
                    wege[j]["kreuzt"].append(i)
    # where a way crosses the rails: [from, to] along the way, [from, to] along the line
    # (the two as rectangles, the car's ends swing out in its bends: where they come nearer than LUFT_BAHN to each other.  The way's
    # piece is from where the front of the longest motor vehicle comes to where its rear leaves, the line's without half the car)
    linie, SL = bahn["linie"], bahn["S"]
    wagen = [kasten(linie, SL, ENDE + k * 0.5, RADSTAND / 2, -PUFFER, PUFFER, BAHN_HALB) for k in range(int((SL[-1] - 2 * ENDE) / 0.5) + 1)]
    for x, luft in [(s, LUFT) for s in spuren] + [(w, LUFT_BAHN) for w in wege]:
        p = x["p"]
        S = bogen(p)
        x["bahn"] = []
        # (a way's end lies on the next lane, and the vehicle with it)
        rand = 1.0 if luft == LUFT_BAHN else 0.0
        s, cur = -rand, None
        while s <= S[-1] + rand:
            q = bei(p, S, s)[0]
            d, t, _ = naechster(linie, SL, q)
            stellen = []
            if d < BAHN_HALB + HINTEN + 1.0:
                f = kasten(p, S, s, 1.3, -HINTEN, VORN, 0.89)
                k = int((t - ENDE) / 0.5)
                stellen = [j for j in range(max(0, k - 18), min(len(wagen), k + 19)) if kasten_abstand(f, wagen[j]) < luft]
            if stellen:
                a, e = ENDE + stellen[0] * 0.5, ENDE + stellen[-1] * 0.5
                cur = [s, s, a, e] if cur is None else [cur[0], s, min(cur[2], a), max(cur[3], e)]
            elif cur is not None and s - cur[1] > 1.0:
                x["bahn"].append(cur)
                cur = None
            s += 0.25
        if cur is not None:
            x["bahn"].append(cur)
        x["bahn"] = [[max(0.0, g[0] + VORN - 0.25), max(g[1] - HINTEN + 0.25, g[0] + VORN), g[2] + PUFFER, max(g[3] - PUFFER, g[2] + PUFFER + 0.1)] for g in x["bahn"]]
    for i, s in enumerate(spuren):
        if s["bahn"]:
            klagen.append(f"Spur {i} {s['strasse']}: streift die Bahn {s['bahn']}")
    return {"knoten": knoten, "spuren": spuren, "wege": wege, "klagen": klagen, "kanten": kanten, "gebaut": gebaut, "namen": namen}


# ---- writing
def z3(v):
    t = f"{v:.3f}".rstrip("0").rstrip(".")
    return "0" if t in ("-0", "") else t


def pts(p):
    return "[" + ", ".join(f"[{z3(q[0])}, {z3(q[1])}]" for q in p) + "]"


def linie_text(b):
    o = ["// Die Linie 1 der Straßenbahn (Spiel 2, Welle 5), aus dem Plan der Stadt (../stadt/citymap.jfs) abgeleitet von",
         "// apps/game2/tools/netz.py: nicht von Hand ändern.  Die Mitte der Schienen [x, z] (die Ecken der gebauten Schienen um höchstens",
         f"// {RUNDEN * 100:.1f} cm gerundet), vom Bahnhof zum Schloß; ein Gleis, keine Ausweiche: also ein Wagen.",
         "let version = 1",
         f"let laenge = {z3(b['laenge'])}",
         "// die Oberkante der Schienen (bahn.jfs: FAHRBAHN + 3 mm) [Meter entlang der Linie, Höhe]; die Stadt ist flach, bis das Gelände kommt",
         f"let hoehe = [[0, -0.147], [{z3(b['laenge'])}, -0.147]]",
         "// so schnell darf der Wagen ab hier [Meter, m/s]: 25 km/h in den Straßen, 15 über den Markt, in Bögen langsamer",
         "let tempo = [" + ", ".join(f"[{z3(a)}, {z3(v)}]" for a, v in b["tempo"]) + "]",
         "// die Haltestellen: die Mitte des Wagens, ihr Schild und auf welcher Seite der Linie es steht (1: links auf dem Weg zum Schloß)",
         "let halte = ["]
    for h in b["halte"]:
        o.append(f'  {{name: "{h["name"]}", s: {z3(h["s"])}, schild: [{z3(h["schild"][0])}, {z3(h["schild"][1])}], seite: {h["seite"]}}},')
    o += ["]", f"let punkte = {pts(b['linie'])}", ""]
    return "\n".join(o)


def netz_text(n):
    o = ["// Die Fahrspuren der Stadt (Spiel 2, Welle 5), aus dem Plan (../stadt/citymap.jfs) abgeleitet von apps/game2/tools/netz.py: nicht von",
         "// Hand ändern.  Rechtsverkehr; Gassen bis 4 m sind nicht dabei.",
         "let version = 1",
         "// die gebauten Zellen [x0, z0, x1, z1]",
         "let gebaut = [" + ", ".join(z3(v) for v in n["gebaut"]) + "]",
         "// die Kreuzungen und Enden; art: kreuzung, rand (hier kommen und gehen Wagen), ende (eine Sackgasse) oder der Name eines Platzes",
         "let knoten = ["]
    for k in n["knoten"]:
        o.append(f'  {{ort: [{z3(k.ort[0])}, {z3(k.ort[1])}], art: "{k.art}"}},')
    o += ["]", "// die Spuren: von einem Knoten zum nächsten, tempo in m/s, quer: so weit rechts der Mitte, breite: der ganzen Fahrbahn", "let spuren = ["]
    for s in n["spuren"]:
        o.append(f'  {{strasse: "{s["strasse"]}", von: {s["von"]}, nach: {s["nach"]}, tempo: {TEMPO[s["klasse"]]}, klasse: "{s["klasse"]}", quer: {z3(s["off"])}, breite: {z3(s["breite"])}, '
                 f'bahn: {"true" if s["tram"] else "false"}, punkte: {pts(s["p"])}}},')
    o += ["]", "// die Wege über die Kreuzungen: von einer Spur auf eine, rang: wer höher steht, hat Vorfahrt, kreuzt: die Wege, die ihn kreuzen oder in",
          "// dieselbe Spur führen, gleis: wo er über die Schienen führt [von, bis auf dem Weg, von, bis auf der Linie]", "let wege = ["]
    for w in n["wege"]:
        g = "[" + ", ".join("[" + ", ".join(z3(v) for v in b) + "]" for b in w["bahn"]) + "]"
        o.append(f'  {{von: {w["von"]}, nach: {w["nach"]}, art: "{w["art"]}", rang: {w["rang"]}, kreuzt: [{", ".join(str(k) for k in w["kreuzt"])}], gleis: {g}, punkte: {pts(w["p"])}}},')
    o += ["]", ""]
    return "\n".join(o)


def bild(plan, b, n, pfad):
    x0, z0, x1, z1 = n["gebaut"]
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x0 - 20} {z0 - 20} {x1 - x0 + 40} {z1 - z0 + 40}" width="{(x1 - x0) * 3:.0f}">',
         f'<rect x="{x0 - 20}" y="{z0 - 20}" width="{x1 - x0 + 40}" height="{z1 - z0 + 40}" fill="#f4f1ea"/>']
    farbe = {"road": "#c9c4ba", "plaza": "#d8cfb8", "walk": "#e6dfd0", "square": "#ddd2bb", "lane": "#d9d2c4"}
    for g in plan["ground"]:
        f = farbe.get(g["kind"])
        if f:
            d = " ".join("M" + " L".join(f"{q[0]} {q[1]}" for q in r) + "Z" for r in g["rings"])
            o.append(f'<path d="{d}" fill="{f}" fill-rule="evenodd"/>')

    def zug(p, c, w):
        o.append('<polyline points="' + " ".join(f"{q[0]:.2f},{q[1]:.2f}" for q in p) + f'" fill="none" stroke="{c}" stroke-width="{w}"/>')
    zug(b["linie"], "#333", 1.0)
    for s in n["spuren"]:
        zug(s["p"], "#2a6fb0", 0.35)
    for w in n["wege"]:
        zug(w["p"], {"gerade": "#3a9a4a", "rechts": "#c07a20", "links": "#b03a3a", "wende": "#8030a0"}[w["art"]], 0.3)
    for i, k in enumerate(n["knoten"]):
        o.append(f'<text x="{k.ort[0]}" y="{k.ort[1]}" font-size="5" fill="#000">{i}</text>')
    o.append("</svg>")
    Path(pfad).write_text("\n".join(o), encoding="utf-8")


def main():
    plan = lesen(CONTENT / "stadt" / "citymap.jfs")
    b = bahn_linie(plan)
    n = netz(plan, b)
    print(f"Linie: {b['laenge']:.1f} m, {len(b['linie'])} Punkte, höchstens {b['weit'] * 1000:.0f} mm neben den Schienen, engster Bogen {1 / b['kruemmung']:.1f} m, {len(b['halte'])} Haltestellen")
    print(f"Netz: {len(n['knoten'])} Knoten, {len(n['spuren'])} Spuren ({sum(laenge(s['p']) for s in n['spuren']) / 1000:.2f} km), {len(n['wege'])} Wege")
    for k in n["klagen"]:
        print("  !", k)
    if "--bild" in sys.argv:
        bild(plan, b, n, sys.argv[sys.argv.index("--bild") + 1])
    texte = {"linie.jfs": linie_text(b), "netz.jfs": netz_text(n)}
    if "--pruefen" in sys.argv:
        falsch = [f for f, t in texte.items() if not (ZIEL / f).is_file() or (ZIEL / f).read_text(encoding="utf-8") != t]
        for f in falsch:
            print(f"{f} passt nicht zum Plan: python apps/game2/tools/netz.py")
        return 1 if falsch or n["klagen"] else 0
    ZIEL.mkdir(exist_ok=True)
    for f, t in texte.items():
        (ZIEL / f).write_text(t, encoding="utf-8", newline="\n")
        print(f"  {ZIEL / f}: {len(t.encode()) / 1000:.0f} KB")
    return 1 if n["klagen"] else 0


if __name__ == "__main__":
    sys.exit(main())
