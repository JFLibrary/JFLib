"""(2026-12-29) the player's own hands on his weapons and his field glasses in first person: content/militaer/armhaltung.jfs, read by the game (src/bild_arme.rs).

The arms before the camera are the soldier's, and they hold each weapon as he does aiming it standing (content/militaer/waffenhaltung.jfs, written by
soldat_posen.py).  Seen from outside that is close enough; from a hand's breadth one sees where a palm stands off the handguard and where a finger
goes through the grip.  So here, from that pose on, for each weapon:

  griff, halt   the right hand at the grip, the left one where it holds: moved and turned a little until the palm lies on the surface, then each finger
                bent so that the most of it lies on the surface and nothing goes through it (the glove gives way by NACHGEBEN)
  abzug         the forefinger's bend on the trigger; at rest it lies stretched beside it
  the places a hand goes to while he reloads (Schuetze::gelenke moves the parts): magazin, hebel, deckel, gurt, rohr, kammer (where a grenade
                goes in), klappe (a shotgun's gate).  Each hand hangs on the part's joint

    python apps/game2/tools/arm_posen.py [--jobs 6] [--nur g95,mg5] [--netze DIR]     writes the file (a few minutes)

--netze DIR: the glTFs of an earlier run of soldat_posen.py (build/soldat_posen: NAME/model.glb, soldat/model.glb), as long as the weapons are the
same; else modeltool builds them.  --nur: the other weapons stay as the file has them.
"""
import json
import re
import struct
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import soldat_posen as S
from soldat_posen import ALLE_KOEPFE, kreuz, np, rot

ZIEL = S.ROOT / "apps/game2/content/militaer/armhaltung.jfs"
FINGER = ("thumb", "index", "middle", "ring", "pinky")
GELENKE = [f"{f}_0{k}" for f in FINGER for k in (1, 2, 3)]
# the grid about a hand: its cell, how far it reaches from the palm (m), how far a distance is measured in it
H, WEIT, FERN = 0.0025, 0.135, 0.03
# so far the glove and what it holds give way (m)
NACHGEBEN = 0.0015
# no hand comes nearer to a sight's line from below (m; game2 --test arme wants 10 mm)
SICHT = 0.013
# the opening of a sight (a tube, a window, a ring) as the eye sees it: a cell of its picture (the tangent of the angle), how many to each side of the
# sight's line, how far a hand stays below its rim (m); game2 --test arme wants the whole of it free
ZELLE, ZELLEN, RAND = 0.0015, 200, 0.004
# the bends of a finger that are tried (degrees): the thumb's three joints, a finger's three; a hand that holds nothing is at LOCKER
WEGE = {"thumb": (range(-24, 49, 8), range(-10, 41, 10), range(0, 51, 10)), "finger": (range(-8, 85, 8), range(4, 97, 8), range(4, 65, 12))}
LOCKER = np.array([8.0, 10.0, 12.0] + [22.0, 30.0, 18.0] * 4)
# the forefinger beside the trigger
GESTRECKT = (range(-4, 25, 4), range(4, 25, 5), range(4, 13, 4))


def achse_von(e):
    """the axis of a turn given as Euler degrees"""
    r = S.euler(e)
    a = np.array([r[2][1] - r[1][2], r[0][2] - r[2][0], r[1][0] - r[0][1]])
    return a / np.linalg.norm(a)


def achsen():
    """the axis each joint of the left hand's fingers bends about: the driver's fist's (soldat_posen.FAUST); the little finger's middle joint, straight
    there, as its first one; the thumb's first joint about the hand's length (it comes before the palm)"""
    out = []
    for g in GELENKE:
        e = S.FAUST[g + "_l"]
        out.append(achse_von(e if max(map(abs, e)) > 1.0 else S.FAUST[g[:-1] + "1_l"]))
    out[0] = S.hand_rahmen(1)[:, 0]
    return np.array(out)


ACHSEN = achsen()


class Hand:
    """one hand's gloves and fingertips: points in the hand's bone's frame at rest, their weights on the hand and its fifteen joints"""

    def __init__(self, teile, seite):
        n_ = "_l" if seite > 0 else "_r"
        self.s = seite
        namen = ["hand" + n_] + [g + n_ for g in GELENKE]
        ps, gs, ns, ts, zahl = [], [], [], [], 0
        for name, pos, tri, gew, knochen in teile:
            if name not in ("s0 ausr handschuhe", "s0 haut finger"):
                continue
            w = np.stack([gew[:, knochen.index(b)] if b in knochen else np.zeros(len(pos)) for b in namen], axis=1)
            # (the cuff hangs on the forearm: it goes with the hand here)
            w[:, 0] += gew[:, knochen.index("forearm" + n_)]
            da = np.flatnonzero(w.sum(axis=1) > 0.5)
            nn = np.zeros_like(pos)
            f = np.cross(pos[tri[:, 1]] - pos[tri[:, 0]], pos[tri[:, 2]] - pos[tri[:, 0]])
            for k in range(3):
                np.add.at(nn, tri[:, k], f)
            nn /= np.linalg.norm(nn, axis=1)[:, None] + 1e-12
            ps.append(pos[da])
            gs.append(w[da] / w[da].sum(axis=1)[:, None])
            ns.append(nn[da])
            neu = np.full(len(pos), -1)
            neu[da] = np.arange(len(da)) + zahl
            ts.append(neu[tri][(neu[tri] >= 0).all(axis=1)])
            zahl += len(da)
        self.tri = np.vstack(ts)
        self.ort = ALLE_KOEPFE["hand" + n_]
        self.p, self.g, self.n = np.vstack(ps) - self.ort, np.vstack(gs), np.vstack(ns)
        self.kopf = np.array([ALLE_KOEPFE[g + n_] for g in GELENKE]) - self.ort
        # (the mirror image of a turn: its axis mirrored, turned the other way)
        spiegel = np.array([1.0, 1.0, 1.0]) if seite > 0 else np.array([1.0, -1.0, -1.0])
        self.achsen = ACHSEN * spiegel
        # along the hand, to its back (soldat_posen.hand_rahmen); the palm: what hangs on the hand and looks away from its back
        r = S.hand_rahmen(seite)
        self.laengs, self.ruecken = r[:, 0], r[:, 2]
        self.ballen = np.flatnonzero((self.g[:, 0] > 0.6) & (self.n @ self.ruecken < -0.35) & (self.p @ self.laengs > 0.02))
        self.flaeche = r @ np.array([0.055, 0.0, -0.022])
        self.teil = [np.flatnonzero(self.g[:, 1 + 3 * f:4 + 3 * f].sum(axis=1) > 0.5) for f in range(5)]
        # (which of a finger's points look to the palm's side: they shall lie on what it holds)
        self.innen = [np.ones(len(t), bool) if f == 0 else self.n[t] @ self.ruecken < -0.1 for f, t in enumerate(self.teil)]
        # the tip's pad of each finger: the middle of what of the last joint looks to the palm's side
        self.kuppe = []
        for f in range(5):
            i = np.flatnonzero(self.g[:, 3 + 3 * f] > 0.7)
            q = self.p[i] @ self.laengs
            innen = self.n[i] @ self.ruecken < 0.0
            self.kuppe.append(i[innen & (q > np.median(q))] if np.any(innen & (q > np.median(q))) else i)

        # each joint's turn is I + sin a K + (1 - cos a) K K
        k = np.zeros((15, 3, 3))
        x, y, z = (self.achsen / np.linalg.norm(self.achsen, axis=1)[:, None]).T
        k[:, 0, 1], k[:, 0, 2], k[:, 1, 0], k[:, 1, 2], k[:, 2, 0], k[:, 2, 1] = -z, y, z, -x, -y, x
        self.kreuz = k, k @ k
        # per bone its points, them less the bone's head at rest, their weights
        ruhe = np.vstack([np.zeros(3), self.kopf])
        self.je = [(n, self.p[n] - ruhe[b], self.g[n, b, None]) for b in range(16) for n in [np.flatnonzero(self.g[:, b] > 0.0)]]

    def stellen(self, krumm):
        """the points with the fingers bent by `krumm` (degrees), in the hand's frame"""
        a = np.radians(krumm)[:, None, None]
        dreh = np.eye(3) + np.sin(a) * self.kreuz[0] + (1.0 - np.cos(a)) * self.kreuz[1]
        r, o = [np.eye(3)], [np.zeros(3)]
        for k in range(15):
            el = 0 if k % 3 == 0 else k
            o.append(o[el] + r[el] @ (self.kopf[k] - (self.kopf[k - 1] if k % 3 else 0.0)))
            r.append(r[el] @ dreh[k])
        aus = np.zeros((len(self.p), 3))
        for b, (n, p, g) in enumerate(self.je):
            aus[n] += g * (p @ r[b].T + o[b])
        return aus

    def finger(self, f, winkel, welche):
        """the points `welche` of the finger f for many bends of its three joints at once (degrees, one row each) -> [row, point, 3]"""
        a = np.radians(np.asarray(winkel, float))[:, :, None, None]
        j = slice(3 * f, 3 * f + 3)
        dreh = np.eye(3) + np.sin(a) * self.kreuz[0][j] + (1.0 - np.cos(a)) * self.kreuz[1][j]
        p, g, kopf = self.p[welche], self.g[welche], self.kopf[j]
        aus = np.broadcast_to((1.0 - g[:, 1 + 3 * f:4 + 3 * f].sum(axis=1))[:, None] * p, (len(a), *p.shape)).copy()
        r, o = np.broadcast_to(np.eye(3), (len(a), 3, 3)), np.zeros((len(a), 3))
        for k in range(3):
            o = o + r @ (kopf[k] - (kopf[k - 1] if k else 0.0))
            r = r @ dreh[:, k]
            aus += g[:, 1 + 3 * f + k, None] * ((p - kopf[k]) @ r.transpose(0, 2, 1) + o[:, None])
        return aus


def lesen(pfad):
    """a glTF's meshes with all the bones of its skin: (name, points, triangles, weights, the bones' names)"""
    b = Path(pfad).read_bytes()
    j = json.loads(b[20:20 + struct.unpack_from("<I", b, 12)[0]])
    alle = [j["nodes"][i]["name"] for i in j["skins"][0]["joints"]]
    merk = S.KNOCHEN_NR.copy()
    S.KNOCHEN_NR.clear()
    S.KNOCHEN_NR.update({n: i for i, n in enumerate(alle)})
    knochen, S.KNOCHEN = S.KNOCHEN, [(n,) for n in alle]
    try:
        return [t + (alle,) for t in S.glb_teile(Path(pfad))]
    finally:
        S.KNOCHEN = knochen
        S.KNOCHEN_NR.clear()
        S.KNOCHEN_NR.update(merk)


def netz(name):
    d = S.argument("--netze", None)
    if d:
        return Path(d) / name / "model.glb"
    if name == "soldat":
        c = S.ROOT / "apps/game2/content"
        return S.gebaut("apps/game2/content/militaer/soldat.jfs", "soldat", [c / "militaer/soldat.jfs", c / "militaer/soldat_koerper.jfs", c / "militaer/soldat_masse.jfs", *(c / "vorlagen/soldaten").glob("*.haut")])
    return S.Waffe.netz(name)


HAENDE = {}


def haende():
    if not HAENDE:
        t = lesen(netz("soldat"))
        HAENDE.update({1: Hand(t, 1), -1: Hand(t, -1)})
    return HAENDE


def rastern(p, tri):
    """the cells of an eye's picture whose middle one of the triangles covers (the points in its frame: it looks along +z)"""
    n = 2 * ZELLEN + 1
    voll = np.zeros((n, n), bool)
    t = p[tri]
    # (one that reaches behind the eye is cut into small ones, and those left away)
    quer = (t[:, :, 2].min(axis=1) < 0.02) & (t[:, :, 2].max(axis=1) > 0.02)
    klein = t[quer]
    for _ in range(5):
        m = 0.5 * (klein + np.roll(klein, -1, axis=1))
        klein = np.concatenate([np.stack([klein[:, k], m[:, k], m[:, k - 1]], axis=1) for k in range(3)] + [m])
        klein = klein[klein[:, :, 2].max(axis=1) > 0.02]
    t = np.concatenate([t[~quer], klein])
    t = t[t[:, :, 2].min(axis=1) >= 0.02]
    q = t[:, :, :2] / t[:, :, 2:] / ZELLE + ZELLEN
    lo = np.clip(np.ceil(q.min(axis=1)), 0, n).astype(int)
    hi = np.clip(np.floor(q.max(axis=1)) + 1, 0, n).astype(int)
    for d, a, b in zip(q, lo, hi):
        if (a >= b).any():
            continue
        x, y = np.meshgrid(np.arange(a[0], b[0]), np.arange(a[1], b[1]), indexing="ij")
        k = [(d[(i + 1) % 3, 0] - d[i, 0]) * (y - d[i, 1]) - (d[(i + 1) % 3, 1] - d[i, 1]) * (x - d[i, 0]) for i in range(3)]
        voll[a[0]:b[0], a[1]:b[1]] |= np.all([v >= 0 for v in k], axis=0) | np.all([v <= 0 for v in k], axis=0)
    return voll


class Oeffnung:
    """what a weapon leaves free about a sight's line and closes in all round, as the eye sees it (t_arme.rs reckons it the same way)"""

    def __init__(self, auge, ziel, netze):
        z = (ziel - auge) / np.linalg.norm(ziel - auge)
        x = np.cross([0.0, 1.0, 0.0], z)
        x /= np.linalg.norm(x)
        self.auge, self.r = auge, np.stack([x, np.cross(z, x), z])
        voll = np.zeros((2 * ZELLEN + 1,) * 2, bool)
        for p, tri in netze:
            voll |= rastern((p - auge) @ self.r.T, tri)
        frei = np.argwhere(~voll)
        ab = ((frei - ZELLEN) ** 2).sum(axis=1)
        offen = np.zeros_like(voll)
        if len(frei) and ab.min() <= 100:
            offen[tuple(frei[np.argmin(ab)])] = True
        zahl = 0
        while offen.sum() != zahl:
            zahl = offen.sum()
            for a in range(2):
                x, f = np.moveaxis(offen, a, 0), np.moveaxis(~voll, a, 0)
                for k in range(1, len(x)):
                    x[k] |= x[k - 1] & f[k]
                for k in range(len(x) - 2, -1, -1):
                    x[k] |= x[k + 1] & f[k]
        # (open at the top, a notch: none)
        self.da = zahl > 0 and not (offen[[0, -1]].any() or offen[:, [0, -1]].any())
        # how far inside its rim each cell lies (negative: outside)
        self.innen = (weg(offen, 0.09, ZELLE) - weg(~offen, 0.09, ZELLE)) if self.da else None

    def tief(self, p, rand=RAND):
        """how far points reach into it, or nearer to its rim than `rand` (m where they are)"""
        q = (p - self.auge) @ self.r.T
        z = np.maximum(q[:, 2], 0.02)
        k = np.clip(q[:, :2] / z[:, None] / ZELLE + ZELLEN, 0.0, 2 * ZELLEN - 0.001)
        i = k.astype(int)
        f = k - i
        d = sum(np.abs(1 - a - f[:, 0]) * np.abs(1 - b - f[:, 1]) * self.innen[i[:, 0] + a, i[:, 1] + b] for a in (0, 1) for b in (0, 1))
        # (where the distance ends, five degrees beside it, nothing is near its rim: the right hand below the eye)
        return np.where((q[:, 2] > 0.02) & (d > -0.088), np.maximum(d * z + rand, 0.0), 0.0)


def weg(innen, weit, zelle):
    """each cell's distance to the next one that is not `innen` less half a cell, as far as `weit`"""
    r = int(weit / zelle)
    d = np.where(innen, 1e6, 0.0).astype(np.float32)
    for a in range(d.ndim):
        q = np.moveaxis(d, a, 0)
        best = q.copy()
        for k in range(1, r + 1):
            np.minimum(best[k:], q[:-k] + k * k, out=best[k:])
            np.minimum(best[:-k], q[k:] + k * k, out=best[:-k])
        d = np.moveaxis(best, 0, a)
    return np.maximum(np.sqrt(np.minimum(d, r * r)) - 0.5, 0.0) * zelle


class Raum:
    """the distance to a weapon's surface about a point: negative inside.  The surface is laid into a grid, what the air reaches from the grid's border
    is outside (J4FF's parts are open here and there: no crossing is counted).  gefuellt: what has surface to its left and right, above and below
    is inside too, whatever air reaches it: a handguard is hollow and full of holes, and a thumb went through its rail; or to its left and right,
    behind and before it: a belt's box is open at the top"""

    def __init__(self, netze, mitte, visiere=(), oeffnungen=(), gefuellt=False):
        self.visiere, self.oeffnungen = visiere, oeffnungen
        n = int(np.ceil(2 * WEIT / H)) + 1
        self.lo = mitte - WEIT
        voll = np.zeros((n, n, n), dtype=bool)
        hi = self.lo + (n - 1) * H
        for p, tri in netze:
            t = p[tri]
            nah = np.all((t.max(axis=1) > self.lo) & (t.min(axis=1) < hi), axis=1)
            if not nah.any():
                continue
            q, _ = S.abtasten(p, tri[nah], None, 0.8 * H)
            i = np.round((q - self.lo) / H).astype(int)
            i = i[np.all((i >= 0) & (i < n), axis=1)]
            voll[i[:, 0], i[:, 1], i[:, 2]] = True
        if gefuellt:
            um = [np.logical_or.accumulate(voll, axis=a) & np.flip(np.logical_or.accumulate(np.flip(voll, a), axis=a), a) for a in range(3)]
            voll |= um[0] & (um[1] | um[2] if gefuellt == "kasten" else um[1])
        luft = np.zeros_like(voll)
        for a in range(3):
            for k in (0, -1):
                s = [slice(None)] * 3
                s[a] = k
                luft[tuple(s)] = ~voll[tuple(s)]
        frei = ~voll
        zahl = -1
        while luft.sum() != zahl:
            zahl = luft.sum()
            for a in range(3):
                x, f = np.moveaxis(luft, a, 0), np.moveaxis(frei, a, 0)
                for k in range(1, n):
                    x[k] |= x[k - 1] & f[k]
                for k in range(n - 2, -1, -1):
                    x[k] |= x[k + 1] & f[k]
        self.d = (weg(luft, FERN, H) - weg(~luft, FERN, H)).astype(np.float32)
        self.n = n
        self.fest = np.argwhere(~luft) * H + self.lo

    def tief(self, p, d):
        """how much too deep points are that are `d` away from the surface: in it, or before one of the sights' lines (visiere: eye, target): the
        block round a line, 4.5 cm to each side and from SICHT below it up, holds no hand, nor does what the eye sees through a sight's opening"""
        t = np.maximum(-d - NACHGEBEN, 0.0)
        for auge, ziel in self.visiere:
            n = (ziel - auge) / np.linalg.norm(ziel - auge)
            q = p - auge
            q = q - (q @ n)[:, None] * n
            t = np.maximum(t, np.minimum(0.045 - np.abs(q[:, 0]), q[:, 1] + SICHT))
        for o in self.oeffnungen:
            t = np.maximum(t, o.tief(p))
        return t

    def naechster(self, p):
        """the weapon's point nearest to p"""
        return self.fest[np.argmin(((self.fest - p) ** 2).sum(axis=1))] if len(self.fest) else p

    def __call__(self, p):
        q = np.clip((p - self.lo) / H, 0.0, self.n - 1.001)
        i = q.astype(int)
        f = q - i
        out = np.zeros(len(p))
        for a in (0, 1):
            for b in (0, 1):
                for c in (0, 1):
                    g = np.abs(1 - a - f[:, 0]) * np.abs(1 - b - f[:, 1]) * np.abs(1 - c - f[:, 2])
                    out += g * self.d[i[:, 0] + a, i[:, 1] + b, i[:, 2] + c]
        return out


def drehung(v):
    """a small turn from its vector (degrees)"""
    w = np.linalg.norm(v)
    return rot(v, w) if w > 1e-9 else np.eye(3)


def anlegen(raum, hand, r0, o0, wie_weit, name, grad=14.0, haken=False):
    """the hand (its bone's frame r0, o0 in the weapon's) onto the surface: moved by up to `wie_weit` (m) and turned by up to `grad` degrees (twice
    that where the palm lies on nothing else) -> its frame.  haken: only its fingers are at something, the palm lies nowhere"""
    p, b = hand.stellen(np.zeros(15)), hand.ballen
    fest = np.flatnonzero(hand.g[:, 0] > 0.35)
    m = hand.flaeche
    # (a hand that begins off the weapon: first to what is nearest)
    weg = raum.naechster(o0 + r0 @ m) - (o0 + r0 @ m)
    if np.linalg.norm(weg) > 0.012 and not haken:
        o0 = o0 + weg

    def lage(v):
        r = drehung(grad * v[3:]) @ r0
        # (turned about the palm's middle)
        return r, o0 + r0 @ m + wie_weit * v[:3] - r @ m

    def kosten(v):
        r, o = lage(v)
        q = p[fest] @ r.T + o
        tief = raum.tief(q, raum(q))
        ab = 0.0 if haken else np.clip(raum(p[b] @ r.T + o), 0.0, FERN)
        return 6.0e5 * float(np.mean(tief ** 2)) + 4.0e4 * float(tief.max(initial=0.0) ** 2) + 9.0e3 * float(np.mean(ab ** 2)) + 0.25 * float(v @ v) + 50.0 * float(np.sum(np.maximum(np.abs(v) - 1.0, 0.0) ** 2))

    # (from three beginnings: as it is, off the weapon, into it; the search stays where it finds the palm on something)
    zufall = np.random.default_rng(zlib.crc32(name.encode()))
    aus = r0 @ hand.ruecken
    v = min((S.evolution(kosten, np.concatenate([k * aus, np.zeros(3)]), 0.3, 90, zufall)[0] for k in (0.0, 0.6, -0.6)), key=kosten)
    r, o = lage(v)
    q = raum(p[fest] @ r.T + o)
    ab = float(np.median(np.clip(raum(p[b] @ r.T + o), 0.0, FERN)))
    if ab > 0.01 and grad < 20.0 and not haken:
        return anlegen(raum, hand, r0, o0, wie_weit, name, 2.0 * grad)
    return r, o, float(-q.min()), ab


def quader(lo, hi):
    """a block as (points, triangles)"""
    p = np.array([[(lo, hi)[k >> a & 1][a] for a in range(3)] for k in range(8)], float)
    return p, np.array([[0, 1, 3], [0, 3, 2], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 3, 7], [1, 7, 5]])


def umfassen(raum, hand, r0, o0, name, abzug):
    """the hand round a pistol grip: its place and the bends of the thumb and of the three lower fingers searched together, for the palm alone would
    lie on the grip's side and the fingers reach past it; so that the forefinger's pad can come to the trigger (`abzug`, or None) -> its frame, as
    anlegen"""
    kuppe = hand.finger(1, [(a, b, 0.55 * b) for a in range(5, 66, 10) for b in range(5, 86, 10)], hand.kuppe[1]).mean(axis=1)
    # (the left hand has no trigger: its forefinger goes with the others)
    ab_f = 2 if hand.s < 0 else 1
    m, f3 = hand.flaeche, np.concatenate(hand.teil[ab_f:])
    i3 = f3[np.concatenate(hand.innen[ab_f:])]
    fest = np.flatnonzero((hand.g[:, 0] > 0.35) | (hand.g[:, 4:7].sum(axis=1) < 0.5) | (hand.s > 0))
    lo = np.array([WEGE["thumb"][k][0] for k in range(3)] + [WEGE["finger"][k][0] for k in range(3)], float)
    hi = np.array([WEGE["thumb"][k][-1] for k in range(3)] + [WEGE["finger"][k][-1] for k in range(3)], float)
    mitte, weite = np.array([12.0, 15.0, 20.0, 55.0, 55.0, 30.0]), np.array([20.0, 16.0, 18.0, 25.0, 30.0, 20.0])

    def lage(v):
        r = drehung(25.0 * v[3:6]) @ r0
        return r, o0 + r0 @ m + 0.03 * v[:3] - r @ m

    def kosten(v):
        r, o = lage(v)
        k = LOCKER.copy()
        b = np.clip(mitte + weite * v[6:], lo, hi)
        k[:3], k[3:6], k[6:] = b[:3], (8.0, 10.0, 8.0) if hand.s < 0 else b[3:], np.tile(b[3:], 3)
        q = hand.stellen(k) @ r.T + o
        d = raum(q)
        tief = raum.tief(q[fest], d[fest])
        ab = np.clip(d, 0.0, FERN) ** 2
        fern = 0.0 if abzug is None else float(((kuppe - (abzug - o) @ r) ** 2).sum(axis=1).min())
        return (3.0e3 * fern + 6.0e5 * float(np.mean(tief ** 2)) + 2.0e4 * float(tief.max() ** 2) + 9.0e3 * float(np.mean(ab[hand.ballen])) + 9.0e3 * float(np.mean(ab[i3]))
                + 4.0e3 * float(np.mean(ab[hand.kuppe[0]])) + 0.15 * float(v @ v) + 50.0 * float(np.sum(np.maximum(np.abs(v[:6]) - 1.0, 0.0) ** 2)))

    zufall = np.random.default_rng(zlib.crc32(name.encode()))
    # (as he holds it seen from outside; further back; back and the thumb over the grip)
    anfang = [np.zeros(12) for _ in range(3)]
    anfang[1][2] = -0.8
    anfang[2][[0, 2, 6]] = 0.3, -0.8, 1.0
    v = min((S.evolution(kosten, a, 0.3, 130, zufall)[0] for a in anfang), key=kosten)
    r, o = lage(v)
    p = hand.stellen(np.zeros(15))
    ab = float(np.median(np.clip(raum(p[hand.ballen] @ r.T + o), 0.0, FERN)))
    return r, o, float(-raum(p[hand.g[:, 0] > 0.35] @ r.T + o).min()), ab


def schliessen(raum, hand, r, o, wege=None):
    """each finger round what is there -> its joints' bends (degrees), which fingers touch.  Tried are the bends of WEGE, then finer round the best:
    what looks to the palm's side near the surface, nothing deeper in it than NACHGEBEN, the last joint bent with the middle one"""
    krumm = LOCKER.copy()
    liegt = []
    for f, name in enumerate(FINGER):
        i, innen, j = hand.teil[f], hand.innen[f], slice(3 * f, 3 * f + 3)

        def beste_von(v):
            """of many bends the best -> its value, its nearest point's distance, the bends"""
            a, b, c = v.T
            q = (hand.finger(f, v, i) @ r.T + o).reshape(-1, 3)
            d = raum(q)
            tief, d = raum.tief(q, d).reshape(len(v), -1), d.reshape(len(v), -1)
            ab = np.clip(d[:, innen], 0.0, 0.02)
            w = ab.mean(axis=1) + 1.5 * tief.max(axis=1) + 40.0 * (tief ** 2).mean(axis=1) / 0.002
            w += 2.0e-5 * np.abs(c - (0.6 * b if f else b)) + 1.0e-5 * np.maximum(0.0, -a) + 1.0e-5 * np.abs(a - (0.7 * b if f else 0.0))
            n = int(np.argmin(w))
            return float(w[n]), float(d[n].min()), v[n]
        w = (wege or {}).get(name) or WEGE["finger" if f else "thumb"]
        beste = beste_von(np.array([(a, b, c) for a in w[0] for b in w[1] for c in w[2]], float))
        lo, hi = np.array([x[0] for x in w], float), np.array([x[-1] for x in w], float)
        for schritt in (4.0, 2.0, 1.0):
            beste = beste_von(np.clip(beste[2] + schritt * (np.array(list(np.ndindex(3, 3, 3))) - 1.0), lo, hi))
        beruehrt = beste[1] < 0.004
        liegt.append(beruehrt)
        # (one that finds nothing hangs loose, unless it would stand in something so or before a sight)
        q = hand.finger(f, [krumm[j]], i)[0] @ r.T + o
        if beruehrt or raum.tief(q, raum(q)).max() > 0.001:
            krumm[j] = beste[2]
    return krumm, liegt


def an_den_abzug(raum, hand, r, o, ziel):
    """the forefinger's pad to the trigger -> its bends, how far it stays off"""
    v = np.array([(a, b, c) for a in range(0, 71, 5) for b in range(0, 96, 5) for c in range(0, 61, 10)], float)
    ab = np.linalg.norm(hand.finger(1, v, hand.kuppe[1]).mean(axis=1) @ r.T + o - ziel, axis=1)
    # (the surface only for those that come near)
    nah = ab < ab.min() + 0.015
    v, ab = v[nah], ab[nah]
    d = raum((hand.finger(1, v, hand.teil[1]) @ r.T + o).reshape(-1, 3)).reshape(len(v), -1)
    w = ab + 0.7 * np.maximum(0.0, -d.min(axis=1) - 0.004) + 2e-5 * np.abs(v[:, 0] - 30.0) + 1e-5 * np.abs(v[:, 2] - 0.6 * v[:, 1])
    n = int(np.argmin(w))
    return v[n], float(ab[n])


# ---------------------------------------------------------------- the weapons

# the field glasses go with the weapons here
GLAS = "fernglas"


def gelenke(name):
    """the joints of a weapon's file: name -> (what it hangs on, its place in the weapon's frame at rest, its axis, how far it goes, its kind)"""
    if name == GLAS:
        return {}
    t = (S.ROOT / f"apps/game2/content/waffen/{name}_masse.jfs").read_text(encoding="utf-8")
    out = {}
    for m in re.finditer(r'\{name: "(\w+)", an: "(\w+)", ort: \[([^\]]*)\], achse: \[([^\]]*)\], art: "(\w+)", von: ([-\d.]+), bis: ([-\d.]+)', t):
        z = lambda s: np.array([float(x) for x in s.split(",")])
        ort = z(m[3]) + (out[m[2]][1] if m[2] in out else 0.0)
        out[m[1]] = (m[2], ort, z(m[4]), float(m[7]), m[5])
    return out


def teile_von(name, gel):
    """the weapon's meshes by the joint they go with: name -> (points, triangles); "waffe" the rest"""
    out = {}
    for t in S.glb_teile(netz(name)):
        g = t[0].split(" ")[0]
        out.setdefault(g if g in gel else "waffe", []).append((t[1], t[2]))
    return out


def pose_von(name):
    """the soldier's hands to the weapon as he aims it standing: the frames (turn, place) of the right one and the left one in the weapon's; to the
    field glasses (glas_posen.py), the left one the right one's mirror image"""
    if name == GLAS:
        t = (S.ROOT / "apps/game2/content/militaer/glashaltung.jfs").read_text(encoding="utf-8")
        ort, dreh = (np.array([float(x) for x in s.split(",")]) for s in re.search(r"let griff = \{ort: \[([^\]]*)\], dreh: \[([^\]]*)\]\}", t).groups())
        r, m = S.euler(dreh).T, np.diag([-1.0, 1.0, 1.0])
        return {-1: (r, -r @ ort), 1: (m @ r @ m, m @ (-r @ ort))}
    if not POSEN:
        t = (S.ROOT / "apps/game2/content/militaer/waffenhaltung.jfs").read_text(encoding="utf-8")
        g = {m[1]: ([float(x) for x in m[2].split(",")], [float(x) for x in m[3].split(",")]) for m in re.finditer(r'^  "?(\w+)"?: \{ort: \[([^\]]*)\], dreh: \[([^\]]*)\]\}', t, re.M)}
        for m in re.finditer(r'^  "?(\w+)"?: \{\n    stehen: \{\n[^\n]*\n      zielen: \{(.*)\},\n', t, re.M):
            POSEN[m[1]] = (g[m[1]], {b: [float(x) for x in v.split(",")] for b, v in re.findall(r"(\w+): \[([^\]]*)\]", m[2])})
    (ort, dreh), pose = POSEN[name]
    w, k = S.lage({b: v for b, v in pose.items() if b in S.KNOCHEN_NR})
    rw = w["hand_r"] @ S.euler(dreh)
    ow = k["hand_r"] + w["hand_r"] @ np.array(ort)
    return {s: (rw.T @ w["hand" + n], rw.T @ (k["hand" + n] - ow)) for s, n in ((-1, "_r"), (1, "_l"))}


POSEN = {}


def hand_lage(s, u, n, flaeche):
    """a hand's bone's frame from what one sees: along the hand, to its back, where its palm's middle lies"""
    r = S.hand_ziel(s, np.array(u, float), np.array(n, float)) @ S.hand_rahmen(s).T
    return r, np.array(flaeche, float) - r @ (S.hand_rahmen(s) @ np.array([0.055, 0.0, -0.022]))


def orte(name, gel, teile, zug):
    """the places a hand goes to while the weapon is reloaded: [name, joint, side, turn, place, how far it may be moved, the fingers close round it]"""
    out = []
    punkte = lambda g: np.vstack([p for p, _ in teile[g]])
    if "magazin" in gel and "magazin" in teile:
        _, ort, achse, _, _ = gel["magazin"]
        q = punkte("magazin")
        s = (q - ort) @ achse
        # (the grip's own magazine: only its foot looks out)
        kurz = name in S.PISTOLEN or name in ("mp7a2", "mp7sd", "pp_2000")
        if "deckel" in gel:
            # (a belt's box: from below)
            mitte = 0.5 * (q.min(axis=0) + q.max(axis=0))
            out.append(["magazin", "magazin", 1, *hand_lage(1, [-0.45, 0.05, 0.9], [0.25, -0.97, 0.0], [mitte[0], q[:, 1].min(), mitte[2]]), 0.03, True])
        elif kurz:
            fuss = q[s > s.max() - 0.012].mean(axis=0)
            out.append(["magazin", "magazin", 1, *hand_lage(1, [-0.55, 0.0, 0.83], [0.25, -0.96, 0.1], fuss), 0.03, True])
        else:
            unten = q[(s > s.max() - 0.075) & (s < s.max() - 0.02)]
            mitte = np.array([unten[:, 0].max(), unten[:, 1].mean(), 0.5 * (unten[:, 2].min() + unten[:, 2].max())])
            out.append(["magazin", "magazin", 1, *hand_lage(1, [-0.35, -0.15, 0.92], [0.92, -0.15, 0.33], mitte), 0.035, True])
    if "ladehebel" in gel and "ladehebel" in teile:
        q = punkte("ladehebel")
        rechts = q[:, 0].min() < -0.018 and q[:, 0].max() < 0.018 or gel["ladehebel"][1][0] < -0.008
        if rechts:
            # (the handle at the right side: hooked with the right hand's fingers, its back up and out)
            p = q[q[:, 0] < q[:, 0].min() + 0.012].mean(axis=0)
            out.append(["hebel", "ladehebel", -1, *hand_lage(-1, [0.75, -0.15, 0.62], [-0.35, 0.85, -0.35], p + np.array([-0.045, 0.012, -0.035])), 0.012, False])
        else:
            links = q[:, 0].max() > 0.018
            p = q[q[:, 0] > q[:, 0].max() - 0.012].mean(axis=0) if links else q[q[:, 2] < q[:, 2].min() + 0.02].mean(axis=0)
            out.append(["hebel", "ladehebel", 1, *hand_lage(1, [-0.85, 0.2, 0.45], [0.2, 0.75, -0.6], p + np.array([0.06, -0.005, -0.03])), 0.012, False])
    if "deckel" in gel and "deckel" in teile:
        q = punkte("deckel")
        # (its middle: at its end the arm would be a hand's breadth before the eye)
        z = q[:, 2].min() + 0.55 * np.ptp(q[:, 2])
        oben = np.array([0.012, q[np.abs(q[:, 2] - z) < 0.035][:, 1].max(), z])
        out.append(["deckel", "deckel", 1, *hand_lage(1, [-0.8, -0.1, 0.6], [0.3, 0.95, 0.05], oben), 0.03, True])
    if "gurt" in gel and "gurt" in teile and "magazin" not in gel:
        q = punkte("gurt")
        aussen = q[q[:, 0] > q[:, 0].max() - 0.05].mean(axis=0)
        out.append(["gurt", "gurt", 1, *hand_lage(1, [-0.5, 0.3, 0.81], [0.75, -0.6, 0.27], aussen), 0.03, True])
    if "rohr" in gel:
        q = punkte("rohr")
        z = max(zug[2], 0.12)
        um = q[np.abs(q[:, 2] - z) < 0.05]
        out.append(["rohr", "rohr", 1, *hand_lage(1, [-0.4, 0.1, 0.9], [0.8, -0.6, 0.0], [0.5 * (um[:, 0].min() + um[:, 0].max()) + 0.02, um[:, 1].min(), z]), 0.04, True])
    elif "geschoss" in gel and "geschoss" in teile and "lauf" not in gel:
        # (a round from ahead: under a rifle's launcher, into the RPG-7)
        q = punkte("geschoss")
        vorn = q[q[:, 2] > q[:, 2].max() - 0.03].mean(axis=0)
        if name == "rpg_7w":
            um = q[np.abs(q[:, 2] - (q[:, 2].min() + 0.6 * np.ptp(q[:, 2]))) < 0.03]
            out.append(["kammer", "geschoss", 1, *hand_lage(1, [-0.4, 0.1, 0.9], [0.8, -0.6, 0.0], [0.02, um[:, 1].min(), um[:, 2].mean()]), 0.04, True])
        else:
            out.append(["kammer", "waffe", 1, *hand_lage(1, [-0.75, 0.35, -0.2], [0.25, -0.35, 0.9], vorn + np.array([0.012, -0.012, 0.012])), 0.03, True])
    elif "lauf" in gel and "deckel" not in gel:
        # (a grenade into the tipped barrel from behind)
        q = punkte("lauf")
        hinten = np.array([0.0, gel["lauf"][1][1], q[:, 2].min()])
        if "geschoss" in teile:
            g = punkte("geschoss")
            hinten = np.array([g[:, 0].mean(), g[:, 1].mean(), g[:, 2].min()])
        out.append(["kammer", "lauf", 1, *hand_lage(1, [-0.65, 0.35, 0.67], [0.55, -0.3, -0.75], hinten + np.array([0.02, -0.02, -0.03])), 0.03, False])
    if "ladeklappe" in gel:
        p = gel["ladeklappe"][1]
        out.append(["klappe", "waffe", 1, *hand_lage(1, [-0.35, 0.2, 0.92], [0.3, -0.95, 0.0], p + np.array([0.0, -0.03, -0.01])), 0.03, False])
    return out


def woran(name, gel, teile, r, o):
    """the joint whose part the left hand holds: whose surface is nearest to its palm (the weapon, unless another is clearly nearer).  A joint that
    only moves for its folded state (a grip) or with a shot does not count"""
    hand = haende()[1]
    q = hand.p[hand.ballen] @ r.T + o
    ab = {}
    for g, netze in teile.items():
        if g in ("abzug", "sicherung", "visier", "zweibein", "schaft", "verschluss", "fang", "gurt", "geschoss", "rakete", "zielfernrohr", "batterie", "vordergriff", "schlagstueck"):
            continue
        p = np.vstack([S.abtasten(p, t, None, 0.012)[0] for p, t in netze])
        p = p[np.all(np.abs(p - q.mean(axis=0)) < 0.12, axis=1)]
        if len(p):
            ab[g] = float(np.mean(np.sqrt(((q[:, None] - p[None]) ** 2).sum(axis=2)).min(axis=1)))
    beste = min(ab, key=ab.get, default="waffe")
    return beste if ab.get(beste, 9.0) < ab.get("waffe", 9.0) - 0.004 else "waffe"


# the launchers under a rifle: the rifle, its joints
ALLE = [*S.WAFFEN, GLAS]
UNTER = {n: (g, gelenke(g)) for n, g in (("gp_34", "ak_12"), ("gp_25", "ak_74m"))}


def linsen(p):
    """the field glasses' points -> a block before each lens: no finger there"""
    out = []
    for s in (1, -1):
        for z, bis in ((p[:, 2].min(), -0.05), (p[:, 2].max(), 0.05)):
            q = p[(np.abs(p[:, 2] - z) < 0.004) & (s * p[:, 0] > 0.008)]
            m = 0.5 * (q.min(axis=0) + q.max(axis=0))
            r = 0.4 * np.ptp(q[:, 0])
            out.append(quader([m[0] - r, m[1] - r, min(z, z + bis)], [m[0] + r, m[1] + r, max(z, z + bis)]))
    return out


def oeffnungen(name, gel):
    """the openings of a weapon's sights that do not magnify (a magnifying one's picture covers all); its panes are not drawn before the eye"""
    if name == GLAS:
        return []
    netze = []
    for t in S.glb_teile(netz(name)):
        if t[0].endswith((" fenster", " linsen")):
            continue
        p, g = t[1], t[0].split(" ")[0]
        if name == "hk69a1" and g == "visier":
            # (its leaf is up at the eye)
            _, ort, achse, bis, _ = gel[g]
            p = (p - ort) @ rot(achse, bis).T + ort
        netze.append((p, t[2]))
    text = (S.ROOT / f"apps/game2/content/waffen/{name}_masse.jfs").read_text(encoding="utf-8")
    v = lambda s: np.array([float(x) for x in s.split(",")])
    alle = [Oeffnung(v(m[1]), v(m[2]), netze) for m in re.finditer(r"auge: \[([^\]]*)\], ziel: \[([^\]]*)\], vergroesserung: ([\d.]+)", text) if float(m[3]) <= 1.0]
    return [o for o in alle if o.da]


def eine(name):
    """a weapon's holds -> (its lines in the file, what was reached)"""
    h = haende()
    gel = gelenke(name)
    teile = teile_von(name, gel)
    durchsicht = oeffnungen(name, gel)
    alles = [t for g in teile.values() for t in g]
    pose = pose_von(name)
    text = "" if name == GLAS else (S.ROOT / f"apps/game2/content/waffen/{name}_masse.jfs").read_text(encoding="utf-8")
    if name == GLAS:
        alles += linsen(np.vstack([p for p, _ in alles]))
    visiere = [tuple(np.array([float(x) for x in v.split(",")]) for v in m) for m in re.findall(r"auge: \[([^\]]*)\], ziel: \[([^\]]*)\]", text)]
    bericht, zeilen = [], []
    z3 = lambda v: "[" + ", ".join(f"{x:.4f}".rstrip("0").rstrip(".") if abs(x) >= 5e-5 else "0" for x in v) + "]"
    grad = lambda v: "[" + ", ".join(S.zahl(x) for x in v) + "]"

    def stelle(wort, gelenk, s, r, o, k):
        ort = o - (gel[gelenk][1] if gelenk in gel else 0.0)
        zeilen.append(f'      {wort}: {{an: "{gelenk}", hand: "{"l" if s > 0 else "r"}", ort: {z3(ort)}, dreh: {grad(S.euler_von(r))}, krumm: {grad(np.round(k))}}},')

    # ---- the right hand at the grip, its forefinger
    r, o = pose[-1]
    # (the trigger's blade; a launcher under a rifle: that rifle's, whose guard is where the lower fingers do not belong)
    blatt = None
    q = [p for p, _ in teile_von(*UNTER[name])["abzug"]] if name in UNTER else [p for p, _ in teile.get("abzug", [])]
    if q:
        q, hoch = np.vstack(q), (UNTER[name][1] if name in UNTER else gel)["abzug"][1][1]
        q = q[q[:, 1] < hoch - 0.004] if np.count_nonzero(q[:, 1] < hoch - 0.004) > 8 else q
        blatt = np.array([0.5 * (q[:, 0].min() + q[:, 0].max()), 0.5 * (q[:, 1].min() + q[:, 1].max()), q[:, 2].max()])
        buegel = [quader(blatt + (-0.008, q[:, 1].min() - blatt[1] - 0.008, q[:, 2].min() - blatt[2]), blatt + (0.008, q[:, 1].max() - blatt[1], 0.03))]
    wo = o + r @ h[-1].flaeche
    raum = Raum(alles + (buegel if blatt is not None else []), wo, visiere, durchsicht)
    r, o, tief, ab = umfassen(raum, h[-1], r, o, name + " griff", blatt)
    k, liegt = schliessen(raum, h[-1], r, o, None if name == GLAS else {"index": GESTRECKT})
    stelle("griff", "waffe", -1, r, o, k)
    rechts = k
    bericht.append(f"griff {tief * 1000:.1f}/{ab * 1000:.1f} mm {''.join('x' if x else '-' for x in liegt)}")
    if blatt is not None:
        raum = Raum(alles, wo, visiere, durchsicht)
        zug, ab = an_den_abzug(raum, h[-1], r, o, blatt)
        bericht.append(f"abzug {ab * 1000:.0f} mm")
    if blatt is None or ab > 0.035 or name in UNTER:
        # (no trigger, or a launcher under the rifle: it is not the rifle that is fired)
        zug = np.minimum(schliessen(raum, h[-1], r, o)[0][3:6], [40.0, 45.0, 20.0])
    # ---- the left hand where it holds
    # (on a pistol it lies round the right one's fingers)
    beide = [*alles, (h[-1].stellen(np.concatenate([k[:3], zug, k[6:]])) @ r.T + o, h[-1].tri)]
    if name in S.PISTOLEN:
        # (a pistol is hollow and open: a finger goes round it, not through its frame or its guard)
        beide.append(quader([-0.008, q[:, 1].min() - 0.01, -0.05], [0.008, visiere[0][0][1] - 0.02, q[:, 2].max() + 0.08]))
    r, o = pose[1]
    zu = r @ h[1].flaeche + o
    raum = Raum(beide, zu, visiere, durchsicht)
    rund = name == GLAS or name in S.PISTOLEN

    def legen(raum):
        r, o, tief, ab = umfassen(raum, h[1], *pose[1], name + " halt", None) if rund else anlegen(raum, h[1], *pose[1], 0.028, name + " halt")
        k, liegt = schliessen(raum, h[1], r, o)
        q = h[1].stellen(k) @ r.T + o
        return r, o, tief, ab, k, liegt, raum.tief(q, raum(q)).max(), q
    r, o, tief, ab, k, liegt, durch, q = legen(raum)
    genug, eng = 0.004, False
    kasten = "gurt" in teile and "magazin" not in gel
    if kasten or any(x.tief(q, 0.012).max() > 0.0 for x in durchsicht):
        # (squeezed between a sight's opening and the handguard the thumb would go through its rail: there the handguard is solid; so is a belt's
        # box that hangs on the weapon)
        raum, genug, eng = Raum(beide, zu, visiere, durchsicht, gefuellt="kasten" if kasten else True), 0.002, True
        r, o, tief, ab, k, liegt, durch, q = legen(raum)

    def eng_wert(q):
        # (and there every finger counts, not the deepest alone, and the thumb shall lie on it, not stand up beside it)
        if not eng:
            return 0.0
        tief = raum.tief(q, raum(q))
        return float(np.mean([tief[i].max() for i in h[1].teil]) + 0.25 * np.mean(np.clip(raum(q[h[1].kuppe[0]]), 0.0, FERN)))
    auf = eng_wert(q)
    for versuch in range(3):
        if durch <= genug and auf <= 0.004:
            break
        # (a finger, mostly the thumb, finds no place: the whole hand looks for one, more than once if need be)
        r2, o2, tief2, ab2 = umfassen(raum, h[1], *pose[1], f"{name} halt {versuch}", None)
        k2, liegt2 = schliessen(raum, h[1], r2, o2)
        q = h[1].stellen(k2) @ r2.T + o2
        durch2 = raum.tief(q, raum(q)).max()
        # (less of it in something, but not with the palm off what it holds)
        auf2 = eng_wert(q)
        if durch2 + max(ab2 - 0.006, 0.0) + auf2 < durch + max(ab - 0.006, 0.0) + auf:
            r, o, tief, ab, k, liegt, durch, auf = r2, o2, tief2, ab2, k2, liegt2, durch2, auf2
    stelle("halt", woran(name, gel, teile, r, o), 1, r, o, k)
    bericht.append(f"halt {tief * 1000:.1f}/{ab * 1000:.1f} mm {''.join('x' if x else '-' for x in liegt)} {durch * 1000:.0f}")
    # ---- the places of a reload
    for wort, gelenk, s, r, o, frei, zu_ in [] if name == GLAS else orte(name, gel, teile, zu):
        raum = Raum(alles, r @ h[s].flaeche + o)
        r, o, tief, ab = anlegen(raum, h[s], r, o, frei, f"{name} {wort}", haken=wort == "hebel")
        k, liegt = schliessen(raum, h[s], r, o)
        if not zu_:
            # (it hooks a handle, it pushes something in: the fingers half closed)
            k = np.minimum(np.maximum(k, LOCKER), 1.8 * LOCKER)
        stelle(wort, gelenk, s, r, o, k)
        bericht.append(f"{wort} {tief * 1000:.1f}/{ab * 1000:.1f} mm {''.join('x' if x else '-' for x in liegt)}")
    kopf = [f"  {S.feld(name)}: {{rechts: {grad(np.round(rechts))}, abzug: {grad(np.round(zug))}, stellen: {{"]
    return kopf + zeilen + ["  }},"], f"{name}: " + ", ".join(bericht)


def alt():
    """each weapon's lines as the file has them"""
    if not ZIEL.exists():
        return {}
    out, jetzt = {}, None
    for z in ZIEL.read_text(encoding="utf-8").splitlines():
        m = re.match(r'^  "?(\w+)"?: \{rechts:', z)
        if m:
            jetzt = out.setdefault(m[1], [])
        if jetzt is not None:
            jetzt.append(z)
        if z == "  }},":
            jetzt = None
    return out


def schreiben(da):
    kopf = ["// (2026-12-29) Die Hände des Spielers an seinen Waffen und am Fernglas, wie er sie selbst sieht: je Waffe die Finger der rechten Hand am Griff (rechts), der",
            "// Zeigefinger am Abzug (abzug) und die Stellen, an die eine Hand geht (stellen): griff und halt, wo er die Waffe hält, dazu die beim Nachladen.",
            "// an: das Gelenk, mit dem die Hand mitgeht (../waffen/NAME_masse.jfs), hand: l oder r, ort und dreh: der Knochen hand_l oder hand_r im Bezug des",
            "// Gelenks (Meter, Euler-Grad wie waffenhaltung.jfs), krumm: wie weit jedes Fingergelenk gebeugt ist (Grad; Daumen, Zeige-, Mittel-, Ring-,",
            "// kleiner Finger, je drei von der Hand zur Kuppe) um seine Achse in achsen (die der linken Hand; rechts ihr Spiegelbild).  Nur Daten:",
            "// geschrieben von apps/game2/tools/arm_posen.py, gelesen von src/bild_arme.rs, geprüft von game2 --test arme.", "",
            "let achsen = [" + ", ".join("[" + ", ".join(f"{x:.4f}" for x in a) + "]" for a in ACHSEN) + "]", "", "let waffen = {"]
    ZIEL.write_text("\n".join(kopf + [z for n in ALLE if n in da for z in da[n]] + ["}"]) + "\n", encoding="utf-8", newline="\n")


def main():
    nur = S.argument("--nur", "").split(",") if "--nur" in sys.argv else ALLE
    da = alt()
    with ProcessPoolExecutor(int(S.argument("--jobs", "6"))) as ex:
        for n, (zeilen, bericht) in zip(nur, ex.map(eine, nur)):
            da[n] = zeilen
            print(bericht, flush=True)
            # (each weapon at once: a run that is stopped keeps what it has)
            schreiben(da)
    fehlt = [n for n in ALLE if n not in da]
    if fehlt:
        print("noch ohne Griffe:", ", ".join(fehlt))
    print(ZIEL)


if __name__ == "__main__":
    main()
