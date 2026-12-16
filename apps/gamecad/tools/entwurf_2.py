#!/usr/bin/env python3
# entwurf_2.py -- made the second draft of game 2's town (apps/gamecad/plans/entwurf_2.citymap), once: a grown, winding
# old town instead of draft 1's grid.  What is drawn here are the things a planner draws: the river, the ways (centre
# lines, curved where they follow the river and the slope), the squares, the special buildings, the green, walls and
# points, and the parcel range of each quarter (as derived "district" blocks GC3 takes the values from).  The blocks
# and the parcels are GC3's (gamecad --derive); the second step only adjusts what a planner adjusts by hand (the
# market's shops named and kept, the inn, the clock workshop, the post).  From here on the plan is drawn on in
# GameCAD: the file is the truth, not this script.
#
#   python apps/gamecad/tools/entwurf_2.py all build/win/gamecad.exe apps/gamecad/plans/entwurf_2.citymap
#
# runs the steps (in a folder of its own beside OUT, removed at the end):
#   entwurf_2.py raw A.citymap                  the drawn plan
#   gamecad --resave A B, gamecad --derive B C  its one form, GC3's blocks and parcels
#   entwurf_2.py finish C D                     the hand adjustments
#   gamecad --resave D E, gamecad --derive E OUT, and once more: OUT derives to itself
#
# Metres, x east, y north (docs/GAMECAD.md).  The same valley as draft 1: the river Kalme from north to south, the
# old town on its west bank inside the ring road where its wall stood, the station quarter of about 1890 west of the
# ring, the castle on its hill east of the river.  Every name is invented.

import math
import sys

items = []
next_id = [1]


def add(kind, **kw):
    kw['kind'] = kind
    kw['id'] = next_id[0]
    next_id[0] += 1
    items.append(kw)
    return kw['id']


# ---------------------------------------------------------------- plane geometry

def lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def mid(a, b):
    return lerp(a, b, 0.5)


def dist(a, b):
    return math.hypot(b[0] - a[0], b[1] - a[1])


def closest_on_seg(p, a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    l2 = dx * dx + dy * dy
    t = 0.0 if l2 == 0 else max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2))
    q = (a[0] + dx * t, a[1] + dy * t)
    return dist(p, q), q, t


def closest(p, pts, closed=False):
    """(distance, point, segment index, t) of the nearest place on a polyline"""
    best = (1e18, pts[0], 0, 0.0)
    n = len(pts)
    for i in range(n if closed else n - 1):
        d, q, t = closest_on_seg(p, pts[i], pts[(i + 1) % n])
        if d < best[0]:
            best = (d, q, i, t)
    return best


def on(line, p, closed=False):
    """p moved onto a line (its nearest place)"""
    return closest(p, line, closed)[1]


def on_sq(ring_, p):
    """p moved onto a square's edge"""
    return closest(p, ring_, True)[1]


def chaikin(pts, n=3, closed=False):
    for _ in range(n):
        out = []
        m = len(pts)
        if closed:
            for i in range(m):
                a, b = pts[i], pts[(i + 1) % m]
                out += [lerp(a, b, 0.25), lerp(a, b, 0.75)]
        else:
            out.append(pts[0])
            for i in range(m - 1):
                a, b = pts[i], pts[i + 1]
                if i > 0:
                    out.append(lerp(a, b, 0.25))
                if i < m - 2:
                    out.append(lerp(a, b, 0.75))
            out.append(pts[-1])
        pts = out
    return pts


def simplify(pts, tol=0.08):
    """Douglas-Peucker, the ends kept"""
    if len(pts) < 3:
        return list(pts)
    keep = [False] * len(pts)
    keep[0] = keep[-1] = True
    stack = [(0, len(pts) - 1)]
    while stack:
        i, j = stack.pop()
        best, k = 0.0, -1
        for m in range(i + 1, j):
            d = closest_on_seg(pts[m], pts[i], pts[j])[0]
            if d > best:
                best, k = d, m
        if best > tol and k > 0:
            keep[k] = True
            stack += [(i, k), (k, j)]
    return [p for p, f in zip(pts, keep) if f]


def curve(ctrl, n=3):
    """a smooth line through (near) its control points, its ends where they are"""
    return simplify(chaikin(list(ctrl), n))


def length(pts):
    return sum(dist(pts[i], pts[i + 1]) for i in range(len(pts) - 1))


def at_length(pts, s):
    for i in range(len(pts) - 1):
        l = dist(pts[i], pts[i + 1])
        if s <= l or i == len(pts) - 2:
            t = 0.0 if l == 0 else max(0.0, min(1.0, s / l))
            return lerp(pts[i], pts[i + 1], t), (pts[i + 1][0] - pts[i][0]) / max(l, 1e-9), (pts[i + 1][1] - pts[i][1]) / max(l, 1e-9)
        s -= l
    return pts[-1], 1.0, 0.0


def offset(pts, d):
    """the polyline moved d to its left (mitred)"""
    out = []
    n = len(pts)
    for i in range(n):
        if i == 0:
            a, b = pts[0], pts[1]
            l = dist(a, b)
            nx, ny = -(b[1] - a[1]) / l, (b[0] - a[0]) / l
        elif i == n - 1:
            a, b = pts[-2], pts[-1]
            l = dist(a, b)
            nx, ny = -(b[1] - a[1]) / l, (b[0] - a[0]) / l
        else:
            a, b, c = pts[i - 1], pts[i], pts[i + 1]
            l1, l2 = dist(a, b), dist(b, c)
            n1 = (-(b[1] - a[1]) / l1, (b[0] - a[0]) / l1)
            n2 = (-(c[1] - b[1]) / l2, (c[0] - b[0]) / l2)
            sx, sy = n1[0] + n2[0], n1[1] + n2[1]
            sl = math.hypot(sx, sy)
            sx, sy = sx / sl, sy / sl
            cosh = sx * n1[0] + sy * n1[1]
            nx, ny = sx / cosh, sy / cosh
        out.append((pts[i][0] + nx * d, pts[i][1] + ny * d))
    return out


def split_at(pts, q):
    """a polyline cut at its nearest place to q: (before, after), q in both"""
    d, p, i, t = closest(q, pts)
    a = pts[:i + 1]
    b = pts[i + 1:]
    if dist(a[-1], p) < 0.05:
        a = a[:-1]
    if b and dist(b[0], p) < 0.05:
        b = b[1:]
    return a + [p], [p] + b


def ring_from(pts, q):
    """a closed polyline turned to start at its nearest place to q (q first and last)"""
    d, p, i, t = closest(q, pts, closed=True)
    n = len(pts)
    rest = [pts[(i + 1 + k) % n] for k in range(n)]
    if dist(rest[0], p) < 0.05:
        rest = rest[1:]
    if dist(rest[-1], p) < 0.05:
        rest = rest[:-1]
    return [p] + rest + [p]


def crossing(p, q):
    """the first place where polyline p crosses polyline q"""
    for i in range(len(p) - 1):
        for k in range(len(q) - 1):
            a, b, c, d = p[i], p[i + 1], q[k], q[k + 1]
            den = (b[0] - a[0]) * (d[1] - c[1]) - (b[1] - a[1]) * (d[0] - c[0])
            if abs(den) < 1e-12:
                continue
            t = ((c[0] - a[0]) * (d[1] - c[1]) - (c[1] - a[1]) * (d[0] - c[0])) / den
            u = ((c[0] - a[0]) * (b[1] - a[1]) - (c[1] - a[1]) * (b[0] - a[0])) / den
            if 0 <= t <= 1 and 0 <= u <= 1:
                return lerp(a, b, t)
    raise ValueError('no crossing')


def r2(p):
    return (round(p[0], 2), round(p[1], 2))


def rounded(pts):
    out = []
    for p in pts:
        p = r2(p)
        if not out or dist(out[-1], p) > 0.02:
            out.append(p)
    return out


def area2(r):
    return sum(r[i][0] * r[(i + 1) % len(r)][1] - r[(i + 1) % len(r)][0] * r[i][1] for i in range(len(r)))


def ccw(r):
    return list(r) if area2(r) > 0 else list(reversed(r))


def band_poly(line, w):
    """a closed ring around a line w wide (the mill race)"""
    return offset(line, 0.5 * w) + list(reversed(offset(line, -0.5 * w)))


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def quad_on(a, b, t0, t1, depth, gap=0.5):
    """a building whose front lies along the segment a-b (from t0 to t1), gap from it, depth to its right"""
    l = dist(a, b)
    ux, uy = (b[0] - a[0]) / l, (b[1] - a[1]) / l
    rx, ry = uy, -ux
    p0, p1 = lerp(a, b, t0), lerp(a, b, t1)
    f0 = (p0[0] + rx * gap, p0[1] + ry * gap)
    f1 = (p1[0] + rx * gap, p1[1] + ry * gap)
    return [f0, (f0[0] + rx * depth, f0[1] + ry * depth), (f1[0] + rx * depth, f1[1] + ry * depth), f1]


# ---------------------------------------------------------------- the river

RIVER = [(150, 1536, 28), (130, 1100, 28), (90, 700, 30), (55, 450, 32), (40, 250, 34), (30, 100, 34), (35, -50, 34),
         (60, -250, 36), (110, -500, 38), (200, -900, 40), (260, -1200, 40), (300, -1536, 40)]
river = add('river', name='Kalme', sub='river', at=[(x, y) for x, y, _ in RIVER], widths=[w for _, _, w in RIVER])


def street(name, pts, w, sw, cls='side', surface='cobble', open_=None, radius=4.0):
    return add('street', name=name, sub=cls, width=w, sidewalk=sw, surface=surface, at=rounded(pts), open=open_, radius=radius)


def lane(name, pts, w=4.0, open_=None, radius=2.0):
    return add('lane', name=name, width=w, surface='cobble', at=rounded(pts), open=open_, radius=radius)


def path(name, pts, kind, w=2.5, surface='gravel', open_=None, radius=1.0):
    return add('path', name=name, sub=kind, width=w, surface=surface, at=rounded(pts), open=open_, radius=radius)


def square(name, kind, pts, surface='cobble'):
    pts = rounded(ccw(pts))
    add('square', name=name, sub=kind, surface=surface, at=pts)
    return pts


def by_id(i):
    return next(it for it in items if it['id'] == i)


# ---------------------------------------------------------------- the old town: the ring where the wall stood

# an uneven oval, longer from north to south, its east side along the river; its corners where the wall turned
RING_CTRL = [(-456, -20), (-444, 85), (-380, 185), (-262, 240), (-140, 226), (-66, 160), (-46, 40), (-52, -80), (-108, -172), (-236, -222),
             (-392, -172), (-452, -96)]
RING = chaikin(RING_CTRL, 2, closed=True)

# the market: a long, uneven widening of the way from the west gate to the bridge
MARKET = [(-318, 0), (-300, -11), (-262, -19), (-224, -15), (-202, -5), (-190, 10), (-193, 32), (-214, 43), (-252, 47), (-290, 39), (-320, 22)]
M_W = mid(MARKET[10], MARKET[0])      # Hohe Straße
M_S = mid(MARKET[2], MARKET[3])       # Untertorstraße
M_SE = mid(MARKET[3], MARKET[4])      # Salzgasse
M_E = mid(MARKET[5], MARKET[6])       # Brückenstraße
M_NE = mid(MARKET[6], MARKET[7])      # Kirchgasse
M_N = mid(MARKET[8], MARKET[9])       # Obertorstraße
M_SW = mid(MARKET[0], MARKET[1])      # Hafnergasse

# the gates: where the old ways out of the town pass the ring
G_W = closest((-456, -8), RING, True)[1]
G_N = closest((-250, 240), RING, True)[1]
G_S = closest((-236, -222), RING, True)[1]

# the way from the market to the bridge, through the bridge gate; straight over the river
bs_in = curve([M_E, (-165, 28), (-128, 37), (-92, 43), (-60, 46), (-20, 46)])
G_E = None
for i in range(len(bs_in) - 1):
    # where it passes the ring
    for k in range(len(RING)):
        a, b = RING[k], RING[(k + 1) % len(RING)]
        p, q = bs_in[i], bs_in[i + 1]
        den = (q[0] - p[0]) * (b[1] - a[1]) - (q[1] - p[1]) * (b[0] - a[0])
        if abs(den) < 1e-12:
            continue
        t = ((a[0] - p[0]) * (b[1] - a[1]) - (a[1] - p[1]) * (b[0] - a[0])) / den
        u = ((a[0] - p[0]) * (q[1] - p[1]) - (a[1] - p[1]) * (q[0] - p[0])) / den
        if 0 <= t <= 1 and 0 <= u <= 1 and G_E is None:
            G_E = lerp(p, q, t)
G_W, G_N, G_S, G_E = r2(G_W), r2(G_N), r2(G_S), r2(G_E)

# the ring in four arcs between the gates (clockwise: west gate, north, bridge gate, south)
ring = ring_from(RING, G_W)
nw, rest = split_at(ring, G_N)
ne, rest = split_at(rest, G_E)
se, sw = split_at(rest, G_S)
nw[0], nw[-1], ne[0], ne[-1], se[0], se[-1], sw[0], sw[-1] = G_W, G_N, G_N, G_E, G_E, G_S, G_S, G_W
RING_ALL = rounded(ring)
# the ring's four streets by the side they lie on, each through its gate, from corner to corner (where the oval
# turns from one side to the next and no lane meets it): Westwall west, Nordwall north, Ostwall east along the
# river, Südwall south
C_SW = r2(closest((-414, -140), RING, True)[1])
C_NW = r2(closest((-386, 172), RING, True)[1])
C_NE = r2(closest((-120, 214), RING, True)[1])
C_SE = r2(closest((-100, -162), RING, True)[1])


def through(arc, q):
    """an arc simplified, with its gate q on it as a vertex, exactly"""
    a, b = split_at(arc, q)
    return simplify(a[:-1] + [q], 0.05) + simplify([q] + b[1:], 0.05)[1:]


loop = ring_from(RING, C_SW)
west_, rest = split_at(loop, C_NW)
north_, rest = split_at(rest, C_NE)
east_, south_ = split_at(rest, C_SE)
west_[0], west_[-1], north_[0], north_[-1], east_[0], east_[-1], south_[0], south_[-1] = C_SW, C_NW, C_NW, C_NE, C_NE, C_SE, C_SE, C_SW
westwall = street('Westwall', through(west_, G_W), 7.0, 2.0, radius=5.0)
nordwall = street('Nordwall', through(north_, G_N), 7.0, 2.0, radius=5.0)
ostwall = street('Ostwall', through(east_, G_E), 7.0, 2.0, radius=5.0)
suedwall = street('Südwall', through(south_, G_S), 7.0, 2.0, radius=5.0)


def dense(pts, step=2.0):
    """a polyline with a point every step metres or less"""
    out = [pts[0]]
    for a, b in zip(pts[:-1], pts[1:]):
        k = max(1, int(math.ceil(dist(a, b) / step)))
        out += [lerp(a, b, j / k) for j in range(1, k + 1)]
    return out


def ring_part(arc, keep):
    """the points of a ring arc that keep() accepts (a run)"""
    return [p for p in dense(arc) if keep(p)]


def outside(arc, near, far):
    """a strip outside the ring along an arc (the ring runs clockwise: its left is outside)"""
    a = offset(simplify(arc, 0.3), near)
    b = offset(simplify(arc, 0.3), far)
    return rounded(a + list(reversed(b)))


# ---------------------------------------------------------------- the old town's ways

market_pts = square('Marktplatz', 'market', MARKET)
hohe = curve([G_W, (-425, -3), (-390, 3), (-352, 9), M_W])
hohe_str = street('Hohe Straße', hohe, 9.0, 2.0, 'main', radius=4.0)
bruecke = curve([M_E, (-165, 28), (-128, 37), (-92, 43), (-60, 46), G_E]) + [(-10, 46), (0, 46), (6, 46), (58, 46), (100, 45)]
bruecke = rounded(bruecke)
brueckenstr = street('Brückenstraße', bruecke, 9.0, 2.0, 'main', radius=4.0)
obertor = curve([M_N, (-276, 75), (-281, 112), (-277, 152), (-266, 194), G_N])
street('Obertorstraße', obertor, 6.0, 1.5, radius=3.0)
untertor = curve([M_S, (-240, -55), (-231, -95), (-238, -138), (-236, -178), G_S])
street('Untertorstraße', untertor, 6.0, 1.5, radius=3.0)

# the church on its own square north-east of the market, the churchyard around it
KIRCHPLATZ = [(-228, 80), (-150, 77), (-140, 99.5), (-200.5, 99.5), (-200.5, 122.5), (-226, 120)]
kirchplatz = square('Kirchplatz', 'church', KIRCHPLATZ)
CHURCH = [(-200, 100), (-148, 100), (-148, 122), (-200, 122)]
KIRCHHOF = [(-140, 100), (-124, 106), (-121, 134), (-148, 147), (-206, 145), (-225, 121), (-200, 123), (-147.5, 122.5), (-147.5, 100)]

# the north-west: the weavers' lane inside the ring, the wood market where four lanes meet
HOLZMARKT = [(-366, 110), (-344, 104), (-330, 120), (-344, 136), (-364, 130)]
holz = square('Holzmarkt', 'square', HOLZMARKT, 'cobble')
weber = curve([on(hohe, (-404, 1)), (-405, 30), (-398, 62), (-384, 92), on_sq(holz, (-366, 118))])
lane('Webergasse', weber, 4.0)
# (with a kink where it once went round a yard)
kraemer = simplify(chaikin([on(hohe, (-346, 9)), (-343, 38), (-333, 52), (-341, 66), on_sq(holz, (-344, 104))], 1))
lane('Krämergasse', kraemer, 4.5)
schul = curve([on_sq(holz, (-334, 126)), (-316, 134), (-298, 140), on(obertor, (-281, 142))])
lane('Schulgasse', schul, 4.0)
mauer = curve([on_sq(holz, (-352, 134)), (-356, 158), (-352, 182), on(RING_ALL, (-350, 205))])
lane('Mauergasse', mauer, 3.5)
seiler = curve([on(RING_ALL, (-446, 72)), (-424, 66), on(weber, (-401, 62))])
lane('Seilergasse', seiler, 3.0)

# the north-east: lanes to the church square, the lane behind the churchyard and one up to the ring
kirch = curve([M_NE, (-200, 58), on_sq(kirchplatz, (-195, 79))])
lane('Kirchgasse', kirch, 5.0)
kuester = curve([on_sq(kirchplatz, (-227, 100)), (-245, 103), (-262, 104), on(obertor, (-281, 107))])
lane('Küstergasse', kuester, 3.5)
schmied = curve([on_sq(kirchplatz, (-145, 88)), (-120, 93), (-92, 101), (-70, 104), on(RING_ALL, (-50, 106))])
lane('Schmiedgasse', schmied, 4.0)
baecker = curve([on(bruecke, (-126, 37)), (-122, 62), on(schmied, (-117, 93))])
lane('Bäckergasse', baecker, 3.5)
# the brewers' lane goes on north a few metres further east, not straight on from the bakers' lane
kirchhof_g = curve([on(obertor, (-274, 176)), (-240, 166), (-200, 158), (-160, 158), (-126, 164), (-100, 176), on(RING_ALL, (-82, 186))])
lane('Kirchhofgasse', kirchhof_g, 4.0)
brauer = curve([on(schmied, (-100, 99)), (-101, 130), on(kirchhof_g, (-104, 170))])
lane('Brauergasse', brauer, 3.0)
hirten = curve([on(kirchhof_g, (-190, 158)), (-186, 190), on(RING_ALL, (-180, 232))])
lane('Hirtengasse', hirten, 3.0)

# the south-east: the dyers' lane from the south gate's street to the bridge street, the salt square
faerber = curve([on(untertor, (-237, -112)), (-200, -110), (-160, -98), (-126, -76), (-104, -42), (-94, 0), on(bruecke, (-90, 44))])
lane('Färbergasse', faerber, 4.0)
# across the Untertorstraße a little further south a dead end into a yard (not the dyers' lane going on)
lane('Gerberhof', curve([on(untertor, (-237, -124)), (-252, -125), (-266, -121)]), 3.0, open_='end')
SALZPLATZ = [(-178, -54), (-160, -60), (-150, -46), (-162, -32), (-178, -38)]
salzpl = square('Salzplatz', 'square', SALZPLATZ, 'cobble')
salz = curve([M_SE, (-196, -22), (-186, -34), on_sq(salzpl, (-178, -46))])
lane('Salzgasse', salz, 4.0)
salz2 = curve([on_sq(salzpl, (-158, -58)), (-152, -72), on(faerber, (-150, -94))])
lane('Lohgasse', salz2, 3.5)
salz3 = curve([on_sq(salzpl, (-155, -39)), (-130, -30), on(faerber, (-98, -30))])
lane('Kesslergasse', salz3, 3.0)
muehl = curve([on(faerber, (-176, -106)), (-174, -130), (-168, -160), on(RING_ALL, (-166, -196))])
lane('Mühlgasse', muehl, 3.5)

# the south-west: the tanners' lane from the west gate's street down to the well square, the potters' lane
BRUNNENPLATZ = [(-362, -118), (-342, -126), (-328, -114), (-338, -98), (-356, -100)]
brunnenpl = square('Brunnenplatz', 'square', BRUNNENPLATZ, 'cobble')
gerber = curve([on(hohe, (-386, 3)), (-390, -34), (-384, -72), on_sq(brunnenpl, (-360, -108))])
lane('Gerbergasse', gerber, 4.0)
kuersch = curve([on_sq(brunnenpl, (-334, -120)), (-300, -140), (-268, -146), on(untertor, (-237, -150))])
lane('Kürschnergasse', kuersch, 4.0)
hafner = curve([M_SW, (-312, -30), (-320, -66), on_sq(brunnenpl, (-333, -106))])
lane('Hafnergasse', hafner, 4.0)
spital = curve([on_sq(brunnenpl, (-352, -122)), (-366, -142), on(RING_ALL, (-376, -170))])
lane('Spitalgasse', spital, 3.5)
brunnen = curve([on(hafner, (-317, -55)), (-290, -62), (-262, -72), on(untertor, (-239, -76))])
lane('Brunnengasse', brunnen, 3.0)

# ---------------------------------------------------------------- outside the ring: the river front, the mill

# the bank path along the Kalme, the mill race beside it, the lane to the mill
ufer = rounded(curve([(14, 215), (8, 150), (2, 100), (0, 46)], 2) + curve([(0, 46), (4, -10), (12, -60), (18, -120), (22, -180), (32, -240), (39, -275)], 2)[1:])
uferweg = path('Uferweg', ufer, 'bank', 3.0, open_='both')
lohe = curve([on(RING_ALL, (-55, 140)), (-30, 146), on(ufer, (8, 150))])
lane('Gerberstraße', lohe, 4.5)
RACE = curve([(30, -2), (14, -22), (0, -40), (-10, -62), (-14, -95), (-14, -130), (-10, -165), (5, -195), (25, -213), (48, -224)], 2)
race = add('water', name='Mühlgraben', sub='millrace', at=rounded(ccw(band_poly(RACE, 6.0))))
muehlweg = curve([on(RING_ALL, (-70, -112)), (-40, -114), (-14, -116), on(ufer, (18, -118))])
lane('Mühlweg', muehlweg, 4.5)

# ---------------------------------------------------------------- the station quarter of about 1890

add('railway', name='Bahnlinie', tracks=2, width=10.0, at=[(-900, 1536), (-830, 800), (-805, 400), (-795, 0), (-805, -300), (-850, -800), (-950, -1536)])
# the station stands at its tracks: between building and rails the platform (a strip of the station square, 6 m),
# the square around the building's north side to its forecourt in the east
STATION = rect(-784, -40, -764, 25)
BAHNHOFSPLATZ = [(-790.5, -55), (-784.5, -55), (-784.5, 25.5), (-763.5, 25.5), (-763.5, -50), (-700, -50), (-700, 35), (-790.5, 35)]
square('Bahnhofsplatz', 'station', BAHNHOFSPLATZ, 'paving')
bahnhofstr = street('Bahnhofstraße', [(-700, -7.5), G_W], 10.0, 3.0, 'main', radius=5.0)
BHF = [(-700, -7.5), G_W]


def bhf_y(x):
    t = (x - BHF[0][0]) / (BHF[1][0] - BHF[0][0])
    return BHF[0][1] + (BHF[1][1] - BHF[0][1]) * t


street('Am Bahnhof', [(-732.5, 35), (-732.5, 135)], 7.0, 2.0, radius=5.0)
street('Am Bahnhof', [(-732.5, -50), (-732.5, -110)], 7.0, 2.0, radius=5.0)


def ring_west(y):
    """where the ring's west side crosses the line at y"""
    for i in range(len(RING_ALL) - 1):
        a, b = RING_ALL[i], RING_ALL[i + 1]
        if (a[1] - y) * (b[1] - y) <= 0 and a[1] != b[1] and min(a[0], b[0]) < -300:
            t = (y - a[1]) / (b[1] - a[1])
            return r2(lerp(a, b, t))
    raise ValueError(y)


street('Gartenstraße', [(-732.5, 135), ring_west(135)], 7.0, 2.5, radius=5.0)
street('Rosenstraße', [(-732.5, 65), ring_west(65)], 7.0, 2.5, radius=5.0)
street('Lindenstraße', [(-732.5, -110), ring_west(-110)], 7.0, 2.5, radius=5.0)
for name, x in (('Poststraße', -650), ('Ulmenstraße', -568), ('Akazienstraße', -495)):
    street(name, [(x, -110), (x, 135)], 7.0, 2.5, radius=5.0)

# ---------------------------------------------------------------- beyond the river and the country

schloss_pts = rounded(chaikin([(100, 45), (150, 58), (195, 86), (222, 126), (206, 166), (222, 204), (272, 226), (322, 246), (360, 268)], 3))
street('Schloßstraße', schloss_pts, 8.0, 1.5, 'main', surface='paving', radius=4.0)
street('Landstraße nach Erlenried', [(100, 45), (140, -150), (200, -400), (330, -650), (480, -800)], 6.0, 0.0, 'country', 'gravel', radius=6.0)
street('Dorfstraße', [(480, -800), (760, -800)], 6.0, 1.0, surface='gravel', open_='end', radius=4.0)
tal = rounded(chaikin([G_N, (-256, 250), (-232, 320), (-172, 420), (-92, 560), (-46, 700), (-15, 1000), (40, 1536)], 2))
street('Talstraße', tal, 6.0, 0.0, 'country', 'gravel', open_='end', radius=6.0)
linden = rounded(chaikin([(-732.5, 135), (-745, 260), (-772, 410), (-815, 565), (-840, 670)], 2))
street('Landstraße nach Lindenhof', linden, 6.0, 0.0, 'country', 'gravel', radius=6.0)
fest = rounded(chaikin([G_S, (-236, -245), (-226, -282)], 2))
path('Festplatzweg', fest, 'footpath', 3.0, open_='end')
path('Friedhofsweg', [on(RING_ALL, (-350, 195)), (-350, 262)], 'footpath', 2.5, open_='end')
path('Feldweg am Lindenhof', [(-900, 700), (-1000, 760), (-1200, 800)], 'field', 3.0, 'earth', open_='end')
path('Waldweg zum Schloßberg', [(420, 280), (520, 300), (700, 420), (900, 520)], 'forest', 3.0, 'earth', open_='end')
path('Feldweg nach Erlenried', [(760, -800), (900, -760), (1100, -820)], 'field', 3.0, 'earth', open_='both')

# the bridge
add('bridge', name='Alte Brücke', sub='stone', width=13.0, way=brueckenstr, water=river, at=[(6, 46), (58, 46)])

# the other squares
add('square', name='Schloßhof', sub='court', surface='gravel', at=[(360, 255), (420, 255), (420, 305), (360, 305)])
add('square', name='Dorfplatz', sub='square', surface='gravel', at=[(580, -796), (640, -796), (640, -746), (580, -746)])
add('square', name='Gutshof Lindenhof', sub='court', surface='gravel', at=[(-900, 640), (-840, 640), (-840, 700), (-900, 700)])

# ---------------------------------------------------------------- special buildings and the parcels' ranges

add('special', name='Stadtkirche St. Martin', sub='church', at=CHURCH)
add('green', name='Kirchhof', sub='garden', at=KIRCHHOF)
# the town hall on the market's north side, between the Obertorstraße and the Kirchgasse
add('special', name='Rathaus', sub='town_hall', at=[r2(p) for p in quad_on(MARKET[7], MARKET[8], 0.18, 0.82, 20.0)])
add('special', name='Bahnhof', sub='station', at=STATION)
add('special', name='Post', sub='post', at=[(-637.5, 1.0), (-611.5, 1.0), (-611.5, 24.0), (-643.5, 24.0), (-643.5, 7.0)])
# the Latin school north of the lane on the church square's west side
add('special', name='Lateinschule', sub='school', at=[r2(p) for p in quad_on(KIRCHPLATZ[5], KIRCHPLATZ[0], 0.03, 0.4, 17.0)])
add('special', name='Schloß Hohenkalm', sub='castle', at=[(370, 305.5), (450, 305.5), (455, 385), (372, 388)])
# the mill at the mill race, its front on the mill lane
# the mill on its race: its east wall (the wheel's side) along the race's west bank, its south side on the mill lane
mw_n = offset(muehlweg, 2.25 + 0.5)
bank = offset(RACE, -3.0 - 0.4)
mill_b = crossing(mw_n, bank)
s_b = closest(mill_b, bank)
s_b = length(bank[:s_b[2] + 1]) + dist(bank[s_b[2]], mill_b)
mill_c = at_length(bank, s_b - 20.0)[0]
s_a = closest(mill_b, mw_n)
s_a = length(mw_n[:s_a[2] + 1]) + dist(mw_n[s_a[2]], mill_b)
mill_a = at_length(mw_n, s_a - 22.0)[0]
mill_d = (mill_a[0] + mill_c[0] - mill_b[0], mill_a[1] + mill_c[1] - mill_b[1])
add('special', name='Kalmemühle', sub='mill', at=[r2(mill_a), r2(mill_b), r2(mill_c), r2(mill_d)])

# the parcels' ranges, as derived blocks GC3 takes them from (by the place of each new block): the old town narrow
# and deep behind, the river front a little wider, the station quarter's plots wide
add('block', name='', at=rounded(RING_CTRL), derived=True, pwidths=(5.0, 10.0), pdepth=32.0)
add('block', name='', at=[(-30, 230), (60, 230), (60, -240), (-30, -240)], derived=True, pwidths=(6.0, 12.0), pdepth=40.0)
add('block', name='', at=rect(-790, -160, -455, 160), derived=True, pwidths=(12.0, 20.0), pdepth=40.0)

# the village Erlenried: farms along its street, the chapel on its square (drawn by hand, as in draft 1)
seed = [12345]


def rnd():
    seed[0] = (seed[0] * 1103515245 + 12345) % 2147483648
    return seed[0] / 2147483648.0


def cuts(total, lo, hi):
    out = []
    left = total
    while left > hi + lo:
        w = round(lo + (hi - lo) * rnd(), 1)
        out.append(w)
        left -= w
    if left > hi:
        out.append(round(left / 2, 2))
        out.append(round(left - round(left / 2, 2), 2))
    else:
        out.append(round(left, 2))
    return out


def farm(ring_, use='yard', name=''):
    add('parcel', name=name, sub=use, floors=(1, 1) if use == 'yard' else (1, 2), build=[('timber', 50), ('plaster', 50)], roof='half_hip', at=ring_)


for (x0, x1) in ((490, 580), (640, 760)):
    xs = [x0]
    for w in cuts(x1 - x0, 18.0, 26.0):
        xs.append(round(xs[-1] + w, 2))
    xs[-1] = x1
    for k, (a, b) in enumerate(zip(xs[:-1], xs[1:])):
        farm([(a, -796), (b, -796), (b, -756), (a, -756)], 'yard' if k % 3 else 'residential')
xs = [490]
for w in cuts(270, 18.0, 26.0):
    xs.append(round(xs[-1] + w, 2))
xs[-1] = 760
for k, (a, b) in enumerate(zip(xs[:-1], xs[1:])):
    farm([(a, -844), (b, -844), (b, -804), (a, -804)], 'yard' if k % 3 != 1 else 'residential')
add('special', name='Kapelle Erlenried', sub='chapel', at=rect(595, -746, 625, -724))
add('special', name='Gut Lindenhof', sub='estate', at=rect(-895, 700.5, -845, 742))
farm(rect(-950, 645, -900.5, 695), 'yard', 'Scheune')
farm(rect(-895, 590, -850, 639.5), 'yard', 'Stall')

# ---------------------------------------------------------------- green and land


def green(kind, name, pts):
    add('green', name=name, sub=kind, at=pts)


green('meadow', 'Festwiese', rect(-240, -430, -30, -282))
green('cemetery', 'Friedhof', rect(-400, 262, -300, 340))
green('park', 'Schloßpark', [(300, 240), (560, 220), (600, 480), (320, 520)])
add('water', name='Schloßteich', sub='pond', at=[(450, 410), (520, 400), (532, 450), (462, 466)])
green('forest', 'Hohenkalmer Wald', [(650, -300), (1536, -300), (1536, 1536), (400, 1536), (380, 700), (620, 560), (650, 300)])
green('forest', 'Lindenhofer Holz', [(-1536, 900), (-1100, 900), (-1000, 1536), (-1536, 1536)])
green('forest', 'Südholz', [(-1536, -1536), (-900, -1536), (-1000, -1100), (-1536, -900)])
green('field', 'Oberfeld', rect(-1050, 450, -960, 620))
green('field', 'Lindenäcker', rect(-1300, 480, -1100, 760))
green('meadow', 'Lindenwiese', rect(-1000, 740, -860, 860))
green('field', 'Westfeld', rect(-1300, -600, -860, -200))
green('field', 'Mittelfeld', rect(-1300, -150, -850, 300))
green('meadow', 'Kalmewiesen', [(120, -1100), (230, -1100), (300, -1500), (180, -1500)])
green('field', 'Erlenrieder Feld', rect(480, -1000, 800, -860))
green('field', 'Nordfeld', rect(480, -700, 800, -560))
green('meadow', 'Bachwiese', [(140, 300), (260, 330), (280, 480), (160, 560)])
green('garden', 'Gärten am Ostwall', outside(ring_part(ne, lambda p: p[1] > 158 and p[0] > -165), 13.0, 40.0))
green('garden', 'Gärten vor dem Untertor', outside(ring_part(sw, lambda p: -385 < p[0] < -262), 13.0, 45.0))
green('meadow', 'Mühlwiese', outside(ring_part(se, lambda p: p[1] < -125 and p[0] > -205), 13.0, 48.0))
green('field', 'Nordacker', rect(-560, 420, -250, 780))
green('meadow', 'Obere Kalmewiesen', [(-5, 420), (40, 420), (60, 900), (10, 900)])
green('field', 'Langer Acker', rect(-560, 840, -100, 1250))
green('garden', 'Obstwiese am Nordwall', outside(ring_part(ne, lambda p: -228 < p[0] < -168), 13.0, 75.0))
green('field', 'Südacker', rect(-560, -500, -280, -900))
green('meadow', 'Schützenwiese', rect(-260, -480, -60, -900))
green('field', 'Kalmeacker', [(220, -120), (560, -150), (600, -520), (330, -560)])
green('meadow', 'Erlenwiese', rect(820, -900, 1100, -620))
green('forest', 'Erlenholz', [(900, -1536), (1536, -1536), (1536, -980), (1150, -1050)])
green('forest', 'Feldgehölz', [(-1480, 120), (-1340, 90), (-1320, 220), (-1460, 260)])
green('field', 'Gutsacker', rect(-1300, 330, -1100, 460))
green('park', 'Anlage am Westwall', outside(ring_part(nw, lambda p: p[1] > 150 and p[0] < -366), 13.0, 50.0))

# walls: what is left of the town wall outside the ring, the park's wall, the cemetery's fence
add('wall', name='Stadtmauer', sub='town_wall', height=6.0, at=rounded(offset(simplify(ring_part(nw, lambda p: -340 < p[0] < -268), 0.3), 9.5)))
add('wall', name='Stadtmauer', sub='town_wall', height=6.0, at=rounded(offset(simplify(ring_part(sw, lambda p: -385 < p[0] < -262), 0.3), 9.5)))
add('wall', name='Parkmauer', sub='park_wall', height=2.5, at=[(330, 512), (595, 474), (575, 300)])
add('wall', name='', sub='fence', height=1.5, closed=True, at=rect(-398, 264, -302, 338))

# ---------------------------------------------------------------- points


def point(kind, name, p, angle=0.0, line=0):
    return add('point', name=name, sub=kind, at=[r2(p)], angle=angle, line=line)


def heading(pts, p):
    d, q, i, t = closest(p, pts)
    a, b = pts[i], pts[i + 1]
    return round(math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])) % 360.0, 2)


point('fountain', 'Marktbrunnen', (-262, 30))
point('monument', 'Stadtgründerdenkmal', (-222, 4))
point('column', '', (-205, 3))
point('column', '', (-560, 3))
point('gate', 'Obertor', G_N, angle=heading(obertor, G_N))
point('gate', 'Untertor', G_S, angle=heading(untertor, G_S))
point('gate', 'Brückentor', G_E, angle=0.0)
for x in (-292, -280):
    point('bench', '', (x, -2), angle=0.0)
for p in ((-215, 88), (-170, 87), (-212, 110)):
    point('tree', '', p)
point('fountain', 'Holzmarktbrunnen', (-348, 120))
point('tree', '', (-165, -46))
# lamps: gas along the old town's main streets and the ring, electric in the station quarter


def lamps(pts, step, side, kind):
    total = length(pts)
    s = step * 0.5
    while s < total - step * 0.4:
        q, ux, uy = at_length(pts, s)
        point(kind, '', (q[0] - uy * side, q[1] + ux * side))
        s += step


lamps(hohe, 30.0, 5.5, 'lamp')
lamps(bruecke[:len(bruecke) - 4], 30.0, 5.5, 'lamp')
lamps(BHF, 30.0, 7.0, 'lamp_electric')
for x in (-650, -568, -495):
    lamps([(x, -105), (x, 130)], 35.0, 5.0, 'lamp_electric')
# trees: along the bank path, on the station square, in the park, in the village, along the Rosenstraße
ufer_trees = ufer[:]
lamps(ufer_trees, 25.0, -3.5, 'tree')
for p in ((-760, -45), (-760, 30), (-705, -45), (-705, 30)):
    point('tree', '', p)
for p in ((330, 300), (350, 400), (420, 450), (500, 330), (540, 380), (340, 470), (560, 260), (480, 260)):
    point('tree', '', p)
for x in range(500, 760, 40):
    point('tree', '', (x, -770))
lamps([(-725, 65), (-452, 65)], 20.0, 5.0, 'tree')

# the tram along the main streets, its stops, the start point
tram_pts = rounded(BHF[:1] + [G_W] + hohe[1:] + [M_E] + bruecke[1:] + schloss_pts[1:])
tram = add('tram', name='Linie 1 Bahnhof – Schloß', at=tram_pts)


def stop(name, p):
    q = closest(p, tram_pts)[1]
    point('stop', name, q, line=tram)


stop('Bahnhof', (-697, -7.5))
stop('Ulmenstraße', (-575, bhf_y(-575)))
stop('Westtor', (-470, bhf_y(-470)))
stop('Markt', (-255, 16))
stop('Brückentor', (-70, 46))
stop('Kalmeufer', (100, 45))
stop('Schloßberg', (222, 126))
stop('Schloß', (358, 267))
point('start', '', (-720, 10), angle=90.0)


# ---------------------------------------------------------------- the file

def num(x):
    c = int(round(x * 100)) if x >= 0 else -int(round(-x * 100))
    a = abs(c)
    return ('-' if c < 0 else '') + '%d.%02d' % (a // 100, a % 100)


def q(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'


ORDER = ['street', 'lane', 'path', 'tram', 'railway', 'river', 'water', 'square', 'block', 'parcel', 'special', 'green', 'wall', 'point', 'bridge']
SUBKEY = {'street': 'class', 'path': 'kind', 'river': 'kind', 'water': 'kind', 'square': 'kind', 'parcel': 'use', 'special': 'kind', 'green': 'kind',
          'wall': 'kind', 'point': 'kind', 'bridge': 'kind'}


def write(path_):
    out = ['citymap 1', 'name "Entwurf 2"', 'world -1536.00 -1536.00 1536.00 1536.00', 'next %d' % next_id[0]]
    for it in sorted(items, key=lambda i: (ORDER.index(i['kind']), i['id'])):
        k = it['kind']
        out.append('')
        out.append('%s %d' % (k, it['id']))
        if it.get('name'):
            out.append('  name ' + q(it['name']))
        if k in SUBKEY:
            out.append('  %s %s' % (SUBKEY[k], it['sub']))
        if k == 'street':
            out += ['  width ' + num(it['width']), '  sidewalk ' + num(it['sidewalk']), '  surface ' + it['surface']]
        elif k in ('lane', 'path'):
            out += ['  width ' + num(it['width']), '  surface ' + it['surface']]
        elif k == 'railway':
            out += ['  tracks %d' % it['tracks'], '  width ' + num(it['width'])]
        elif k == 'square':
            out.append('  surface ' + it['surface'])
        elif k == 'parcel':
            out.append('  floors %d %d' % it['floors'])
            out.append('  build ' + ' '.join('%s %d' % b for b in it['build']))
            out.append('  roof ' + it['roof'])
        elif k == 'block':
            if it.get('pwidths'):
                out.append('  parcels %s %s %s' % (num(it['pwidths'][0]), num(it['pwidths'][1]), num(it['pdepth'])))
        elif k == 'wall':
            out.append('  height ' + num(it['height']))
            if it.get('closed'):
                out.append('  closed')
        elif k == 'point':
            if it.get('angle'):
                out.append('  angle ' + num(it['angle']))
            if it.get('line'):
                out.append('  line %d' % it['line'])
        elif k == 'bridge':
            out += ['  width ' + num(it['width']), '  way %d' % it['way'], '  water %d' % it['water']]
        if k in ('street', 'lane', 'path'):
            if it.get('radius'):
                out.append('  radius ' + num(it['radius']))
            if it.get('open'):
                out.append('  open ' + it['open'])
        if it.get('derived'):
            out.append('  derived')
        for n, p in enumerate(it['at']):
            if k == 'river':
                out.append('  at %s %s %s' % (num(p[0]), num(p[1]), num(it['widths'][n])))
            else:
                out.append('  at %s %s' % (num(p[0]), num(p[1])))
    with open(path_, 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(out) + '\n')


# ---------------------------------------------------------------- the second step: what a planner adjusts by hand

def read_plan(path_):
    """a .citymap as (header lines, [item dict: kind, id, props [(key, rest)]])"""
    with open(path_, encoding='utf-8') as f:
        lines = f.read().split('\n')
    head, objs, cur = [], [], None
    for ln in lines:
        if not ln.strip():
            cur = None
            continue
        if ln.startswith('  '):
            k, _, rest = ln.strip().partition(' ')
            cur['props'].append((k, rest))
        elif cur is None and ' ' in ln and ln.split(' ')[0] in ORDER:
            kind, ident = ln.split(' ')
            cur = {'kind': kind, 'id': int(ident), 'props': []}
            objs.append(cur)
        else:
            head.append(ln)
    return head, objs


def write_plan(path_, head, objs):
    out = list(head)
    for o in objs:
        out.append('')
        out.append('%s %d' % (o['kind'], o['id']))
        out += ['  %s %s' % (k, r) if r else '  ' + k for k, r in o['props']]
    with open(path_, 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(out) + '\n')


def pts_of(o):
    return [tuple(float(v) for v in r.split()[:2]) for k, r in o['props'] if k == 'at']


def prop(o, key):
    return next((r for k, r in o['props'] if k == key), None)


def set_prop(o, key, value):
    for i, (k, r) in enumerate(o['props']):
        if k == key:
            o['props'][i] = (key, value)
            return
    o['props'].insert(0, (key, value))


def drop(o, *keys):
    o['props'] = [(k, r) for k, r in o['props'] if k not in keys]


def front_on(o, ring_, tol=0.6, least=3.0):
    """the length of a parcel's edges along a ring (its front on a square)"""
    pts = pts_of(o)
    total = 0.0
    for i in range(len(pts)):
        a, b = pts[i], pts[(i + 1) % len(pts)]
        if dist(a, b) < least:
            continue
        if closest(a, ring_, True)[0] <= tol and closest(b, ring_, True)[0] <= tol:
            total += dist(a, b)
    return total


def centroid(pts):
    return (sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts))


SHOPS = ['Bäckerei Kranz', 'Kolonialwaren Seidel', 'Eisenwaren Lindner', 'Tuchhandlung Brandt', 'Apotheke am Markt', 'Metzgerei Vogt',
         'Hutmacher Engel', 'Buchhandlung Röder', 'Schuhmacher Haas', 'Uhren und Schmuck Pohl', 'Drogerie Wendt', 'Konditorei Lämmle']


def finish(inp, outp):
    head, objs = read_plan(inp)
    parcels = [o for o in objs if o['kind'] == 'parcel' and prop(o, 'derived') is not None]
    mc = centroid(MARKET)
    on_market = [o for o in parcels if front_on(o, MARKET) >= 3.0]
    # around the market from the west gate's side, clockwise
    on_market.sort(key=lambda o: -math.atan2(centroid(pts_of(o))[1] - mc[1], centroid(pts_of(o))[0] - mc[0]) % (2 * math.pi))

    def nearest(cands, p):
        return min(cands, key=lambda o: dist(centroid(pts_of(o)), p))

    def keep(o, use=None, name=None):
        drop(o, 'derived')
        if use:
            set_prop(o, 'use', use)
        if name:
            set_prop(o, 'name', '"%s"' % name)

    def special(o, kind, name):
        o['kind'] = 'special'
        drop(o, 'derived', 'use', 'floors', 'build', 'roof', 'front')
        set_prop(o, 'kind', kind)
        set_prop(o, 'name', '"%s"' % name)

    # the clock workshop of the great-uncle on the market's south side, the inn on its north-west
    clock = nearest(on_market, (-282, -26))
    special(clock, 'clock_workshop', 'Uhrmacherei Haberland')
    inn = nearest([o for o in on_market if o is not clock], (-305, 40))
    keep(inn, 'inn', 'Gasthaus Zum Goldenen Hirsch')
    set_prop(inn, 'floors', '3 3')
    set_prop(inn, 'roof', 'half_hip')
    rest = [o for o in on_market if o is not clock and o is not inn]
    step = max(1, len(rest) // len(SHOPS))
    for k, o in enumerate(rest[::step][:len(SHOPS)]):
        keep(o, 'shop', SHOPS[k])
    # an inn at the bridge gate, the school by the church, the post and a hotel in the station quarter
    ins = [o for o in parcels if prop(o, 'derived') is not None]
    keep(nearest(ins, (-55, 60)), 'inn', 'Gasthaus zur Brücke')
    keep(nearest(ins, (-690, 45)), 'inn', 'Hotel Bahnhof')
    write_plan(outp, head, objs)


def run_all(exe, outp):
    import os
    import shutil
    import subprocess
    work = outp + '.steps'
    os.makedirs(work, exist_ok=True)
    f = lambda n: os.path.join(work, n)

    def g(*args):
        r = subprocess.run([os.path.abspath(exe)] + list(args), capture_output=True, text=True, encoding='utf-8')
        print(r.stdout.splitlines()[0] if r.stdout else '')
        if r.returncode != 0:
            raise SystemExit(r.stdout + r.stderr)
    write(f('a.citymap'))
    g('--resave', f('a.citymap'), f('b.citymap'))
    g('--derive', f('b.citymap'), f('c.citymap'))
    finish(f('c.citymap'), f('d.citymap'))
    g('--resave', f('d.citymap'), f('e.citymap'))
    g('--derive', f('e.citymap'), outp)
    g('--derive', outp, f('again.citymap'))
    same = open(outp, 'rb').read() == open(f('again.citymap'), 'rb').read()
    shutil.rmtree(work)
    if not same:
        raise SystemExit('derived again: not the same bytes')
    print('%s: derived again, the same bytes' % outp)


if __name__ == '__main__':
    if len(sys.argv) >= 4 and sys.argv[1] == 'all':
        run_all(sys.argv[2], sys.argv[3])
    elif len(sys.argv) >= 3 and sys.argv[1] == 'raw':
        write(sys.argv[2])
        print('%d objects' % len(items))
    elif len(sys.argv) >= 4 and sys.argv[1] == 'finish':
        finish(sys.argv[2], sys.argv[3])
    else:
        print('Aufruf: entwurf_2.py all GAMECAD OUT.citymap | raw OUT.citymap | finish IN.citymap OUT.citymap')
        sys.exit(2)
