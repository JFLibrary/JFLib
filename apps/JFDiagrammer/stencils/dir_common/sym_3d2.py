# sym_3d2.py -- (JD48) SH-221 Wegbeschreibung 3D, the rest after the probe sheet (sym_3d.py): roads, a ramp and the
# elevated road, the river and its bridge, vehicles, trains, buildings and the airport.
#
# The view and the rules of sym_3d.py (dir_common/iso.py): a cell a diamond 20 x 10 mm, a master of cols x rows
# cells, its pin the middle of its ground; ground pieces without an outline (tiles flow into each other), bodies with
# the outline (ink); one quick-style variant colour per master, its five tones (icon3d_common/tones.inc).  Road tiles
# keep the cross-section of the first part at every edge a road leaves: pavement 0 .. A0, carriageway A0 .. A1,
# pavement A1 .. 1, the dashes of sidewalk_road_u.  Iso tiles cannot be turned (the light and the heights would be
# wrong) but flipped horizontally, which swaps u and v: the masters lie so that a flip gives the missing direction,
# and their QuickInfo says where a road leads.  Flat tiles (no height) may also be turned by 180 degrees.
#
# - The elevated road: the deck at ZE (a storey and a half), a slab SLAB thick on one pier; its road surface has the
#   cross-section of a road, the front of the slab has lines only along it (slabs side by side flow); the ramp rises
#   over two cells from the ground to ZE.
# - The river along v: water DEPTH below the banks between B0 and B1, the far bank wall visible; the water reaches a
#   DEPTH beyond the cell's lower edge, the strip the next tile leaves open.  The bridge has the same water under a
#   deck between D0 and D1; its water and wall are drawn in colours of their own that [SvgColors] makes tones of the
#   nature colour (variant colour 2, the river's), so bridge and river meet in one colour (a road master otherwise).
# - Height of the drawing: measured from the points the body uses (the tallest point over the back corner), so the
#   frame is as small as the drawing.

import math

import iso as I
from draw3d import ROLES, fmt
from dcommon import kw
from sym_3d import iso_master, A0, A1, ROAD_C, NATURE_C, HOUSE_C, PUBLIC_C, SHOP_C, CAR_C, TRAIN_C

ZE, SLAB = 0.6, 0.1          # the deck of the elevated road over the ground, the slab's thickness (cells)
B0, B1, DEPTH = 0.2, 0.8, 0.1  # the water across a river tile, its surface below the banks
D0, D1 = 0.12, 0.88          # the deck of the bridge across the road

# the bridge's water and bank wall: colours of their own, tones of the nature colour by [SvgColors] (see the head)
WATER = {"wscreen": "#E3EFEE", "wfront": "#A3C5C2", "wside": "#63928E"}
NATURE_VAL = "THEMEVAL(101,RGB(62,138,134))"
WATER_TONES = ("[SvgColors]\n# Wasser und Ufermauer in Tönen der Naturfarbe (Schnellformat-Variantenfarbe 101) wie die Flusskachel,\n"
               "# gleich welche Farbe der Master selbst hat\n"
               + "".join(f"Row  Color = {WATER[r]}; Value = GUARD(HSL(HUE({NATURE_VAL}),MIN(SAT({NATURE_VAL}),80),{lum}))\n"
                         for r, lum in (("wscreen", 226), ("wfront", 180), ("wside", 134))))
COLOURS = dict(ROLES, **WATER)

HALF_PI = math.pi * 0.5


# ------------------------------------------------------------------------------- drawing helpers

def pg(points, role, stroke=True, width=None):
    s = "" if stroke else ' stroke="none"'
    w = f' stroke-width="{fmt(width)}"' if width and stroke else ""
    return f'  <polygon class="{role}" points="{I.pts(points)}" fill="{COLOURS[role]}"{s}{w}/>\n'


def face(view, pts3, role, stroke=True, width=None):
    """a polygon of world points (u, v, z)"""
    return pg([view.P(u, v, z) for u, v, z in pts3], role, stroke, width)


def gnd(view, uv, role, z=0.0):
    """a ground piece (no outline) at height z"""
    return pg([view.P(u, v, z) for u, v in uv], role, stroke=False)


def line(view, pts3, role="ink", width=None):
    w = f' stroke-width="{fmt(width)}"' if width else ""
    pts = I.pts([view.P(u, v, z) for u, v, z in pts3])
    col = "" if role == "ink" else f' stroke="{COLOURS[role]}"'
    return f'  <polyline class="{role}" points="{pts}"{col}{w}/>\n'


def arc(view, cu, cv, r, t0, t1, z=0.0):
    """the SVG arc from the point at angle t0 to the point at t1 of the circle (cu, cv, r) on the ground: an ellipse
    sqrt(2) r U wide and half as high on the screen, the angles as on the ground"""
    x, y = view.P(cu + r * math.cos(t1), cv + r * math.sin(t1), z)
    rx = math.sqrt(2.0) * r * I.U
    large = 1 if abs(t1 - t0) > math.pi + 1e-9 else 0
    sweep = 1 if t1 > t0 else 0
    return f"A{fmt(rx)} {fmt(rx * 0.5)} 0 {large} {sweep} {fmt(x)} {fmt(y)}"


def gpath(view, segs, role, z=0.0):
    """a ground piece with arcs: segs ("M", u, v), ("L", u, v), ("A", cu, cv, r, t0, t1) (from the point at t0)"""
    d = []
    for s in segs:
        if s[0] == "A":
            d.append(arc(view, *s[1:], z=z))
        else:
            x, y = view.P(s[1], s[2], z)
            d.append(f"{s[0]}{fmt(x)} {fmt(y)}")
    return f'  <path class="{role}" d="{" ".join(d)} Z" fill="{COLOURS[role]}" stroke="none"/>\n'


def on_circle(cu, cv, r, t):
    return cu + r * math.cos(t), cv + r * math.sin(t)


def road(view, a0, a1, along="u", zf=None, dashes=True, back=0.0, front=1.0):
    """a road from a0 to a1 along u or v with the cross-section of sidewalk_road_u: pavements (top), carriageway
    (side), the dashes (screen) of every cell; zf(a): the height along the road (a ramp), default the ground"""
    zf = zf or (lambda a: 0.0)

    def g(pts, role):
        return pg([view.P(a, c, zf(a)) if along == "u" else view.P(c, a, zf(a)) for a, c in pts], role, stroke=False)
    out = g([(a0, back), (a1, back), (a1, A0), (a0, A0)], "top")
    out += g([(a0, A1), (a1, A1), (a1, front), (a0, front)], "top")
    out += g([(a0, A0), (a1, A0), (a1, A1), (a0, A1)], "side")
    if dashes:
        for k in range(int(round(a0)), int(round(a1))):
            for d0, d1 in ((0.1, 0.4), (0.6, 0.9)):
                out += g([(k + d0, 0.48), (k + d1, 0.48), (k + d1, 0.52), (k + d0, 0.52)], "screen")
    return out


def railing(view, a0, a1, c, zf, along="u", posts=None, h=0.08):
    """a railing along u or v at c: posts from the surface (height zf(a)) and the rail h above it"""
    def P(a, z):
        return (a, c, z) if along == "u" else (c, a, z)
    out = line(view, [P(a0, zf(a0) + h), P(a1, zf(a1) + h)], width=0.4)
    for a in posts or ():
        out += line(view, [P(a, zf(a)), P(a, zf(a) + h)], width=0.4)
    return out


def box(view, u0, v0, u1, v1, z0, z1, top="top", front="front", side="side", width=None):
    """iso.box, or with a thinner outline (small parts)"""
    if not width:
        return I.box(view, u0, v0, u1, v1, z0, z1, top=top, front=front, side=side)
    out = face(view, [(u0, v1, z0), (u1, v1, z0), (u1, v1, z1), (u0, v1, z1)], front, width=width)
    out += face(view, [(u1, v0, z0), (u1, v1, z0), (u1, v1, z1), (u1, v0, z1)], side, width=width)
    return out + face(view, [(u0, v0, z1), (u1, v0, z1), (u1, v1, z1), (u0, v1, z1)], top, width=width)


def wall_u(view, u0, u1, v, z0, z1, role):
    """a rectangle in the plane v (a face towards the lower left), no outline"""
    return face(view, [(u0, v, z0), (u1, v, z0), (u1, v, z1), (u0, v, z1)], role, stroke=False)


def wall_v(view, v0, v1, u, z0, z1, role):
    """a rectangle in the plane u (a face towards the lower right), no outline"""
    return face(view, [(u, v0, z0), (u, v1, z0), (u, v1, z1), (u, v0, z1)], role, stroke=False)


def ring(view, cu, cv, r, role, z=0.0):
    """a disc on the ground (an ellipse on the screen)"""
    x, y = on_circle(cu, cv, r, 0.0)
    return gpath(view, [("M", x, y), ("A", cu, cv, r, 0.0, math.pi), ("A", cu, cv, r, math.pi, 2.0 * math.pi)], role, z)


# ------------------------------------------------------------------------------- the frame: height measured

class _Probe(I.View):
    """a view that records the points a body uses"""

    def __init__(self):
        super().__init__(0.0, 0.0)
        self.seen = []

    def P(self, u, v, z=0.0):
        self.seen.append((u, v, z))
        return super().P(u, v, z)


def iso(file, name_u, names, what, keywords, comment, body, cols, rows, colour, tones=None):
    """iso_master with the height of the frame from the drawing: the tallest point over the back corner, plus a
    margin for the outline; a point outside the frame (left, right, below) stops the run"""
    probe = _Probe()
    body(probe)
    need = max([0.0] + [z - (u + v) * 0.5 for u, v, z in probe.seen])
    height = math.ceil((need + 0.04) * 20.0 - 1e-9) / 20.0 if need > 1e-9 else 0.0
    for u, v, z in probe.seen:
        x = u - v
        if x < -rows - 1e-6 or x > cols + 1e-6 or (u + v) * 0.5 - z > (cols + rows) * 0.5 + 1e-6:
            raise SystemExit(f"{file}: Punkt {(u, v, z)} außerhalb des Rahmens")
    m = iso_master(file, name_u, names, what, keywords, comment, body, cols, rows, height, colour)
    m.iso_cols, m.iso_rows = cols, rows       # for the scratch tools that lay tiles side by side
    if tones:
        m.raw(tones)
    return m


def road_kw(de, en, es, it, fr):
    return kw(de + ", Straße, Kachel", en + ", road, tile", es + ", carretera", it + ", strada", fr + ", route")


# ------------------------------------------------------------------------------- roads

def road_1():
    def body(view):
        t_a, t_b = HALF_PI, math.pi            # the u = 1 edge ... the v = 0 edge, around the right corner (1, 0)
        out = gpath(view, [("M", 1, A1), ("L", 1, 1), ("L", 0, 1), ("L", 0, 0), ("L", A0, 0), ("A", 1, 0, A1, t_b, t_a)], "top")
        out += gpath(view, [("M", 1, 0), ("L", 1, A0), ("A", 1, 0, A0, t_a, t_b)], "top")
        out += gpath(view, [("M", 1, A0), ("L", 1, A1), ("A", 1, 0, A1, t_a, t_b), ("L", A1, 0), ("A", 1, 0, A0, t_b, t_a)], "side")
        for s0, s1 in ((0.1, 0.34), (0.445, 0.685)):     # dashes along the middle (radius 0.5), length on the axis
            ta, tb = t_a + s0 / 0.5, t_a + s1 / 0.5
            out += gpath(view, [("M", *on_circle(1, 0, 0.52, ta)), ("A", 1, 0, 0.52, ta, tb), ("L", *on_circle(1, 0, 0.48, tb)),
                                ("A", 1, 0, 0.48, tb, ta)], "screen")
        return out
    return iso("iso_road_1", "3-D road 1",
               kw("Straße 1", "Road 1", "Carretera 1", "Strada 1", "Route 1"),
               kw("Kurve im Viertelkreis zwischen den Rändern rechts unten und rechts oben; gespiegelt: links unten und links oben",
                  "a quarter-circle curve between the lower right and the upper right edge; flipped: lower left and upper left",
                  "curva en cuarto de círculo entre el borde inferior derecho y el superior derecho; reflejada: inferior izquierdo y "
                  "superior izquierdo",
                  "curva a quarto di cerchio tra il bordo in basso a destra e quello in alto a destra; riflessa: in basso a sinistra e in "
                  "alto a sinistra",
                  "virage en quart de cercle entre le bord en bas à droite et celui en haut à droite ; retourné : en bas à gauche et en haut "
                  "à gauche"),
               road_kw("Kurve, Bogen", "curve, bend", "curva", "curva", "virage, courbe"),
               "Straße 1 (SH-221, JD48; Visio: Straße 1): Kurve im Viertelkreis um die rechte Ecke der Zelle (Lage wie Ecke 2),\n"
               "Gehwege außen und innen, Fahrbahn und Mittellinie wie die gerade Straße (eigene Zeichnung).", body, 1, 1, ROAD_C)


def road_2():
    return iso("iso_road_2", "3-D road 2",
               kw("Straße 2", "Road 2", "Carretera 2", "Strada 2", "Route 2"),
               kw("lange gerade Straße über zwei Zellen nach rechts unten; gespiegelt: nach links unten",
                  "a long straight road over two cells to the lower right; flipped: to the lower left",
                  "carretera recta larga sobre dos celdas hacia abajo a la derecha; reflejada: hacia abajo a la izquierda",
                  "strada diritta lunga su due celle verso il basso a destra; riflessa: verso il basso a sinistra",
                  "longue route droite sur deux cellules vers le bas à droite ; retournée : vers le bas à gauche"),
               road_kw("gerade, lang", "straight, long", "recta, larga", "diritta, lunga", "droite, longue"),
               "Straße 2 (SH-221, JD48; Visio: Straße 2): gerade Straße über zwei Zellen längs u, Gehwege, Fahrbahn und je Zelle\n"
               "zwei Striche der Mittellinie (eigene Zeichnung).", lambda view: road(view, 0, 2), 2, 1, ROAD_C)


def road_3():
    cu, cv, r = 0.56, 0.5, 0.36                       # the turning circle
    dx = math.sqrt(r * r - (cv - A0) ** 2)
    t0 = math.atan2(A0 - cv, -dx)                    # where the kerbs of the lane meet the circle
    ux = cu - dx

    def body(view):
        out = gpath(view, [("M", 0, 0), ("L", 1, 0), ("L", 1, 1), ("L", 0, 1), ("L", 0, A1), ("L", ux, A1), ("A", cu, cv, r, -t0, t0),
                           ("L", 0, A0)], "top")
        out += gpath(view, [("M", 0, A0), ("L", ux, A0), ("A", cu, cv, r, t0, -t0), ("L", 0, A1)], "side")
        out += ring(view, cu, cv, 0.12, "top")
        out += gnd(view, [(0.1, 0.48), (0.3, 0.48), (0.3, 0.52), (0.1, 0.52)], "screen")
        return out
    return iso("iso_road_3", "3-D road 3",
               kw("Straße 3", "Road 3", "Carretera 3", "Strada 3", "Route 3"),
               kw("Sackgasse mit Wendeplatz, Zufahrt vom Rand links oben; gespiegelt: rechts oben; um 180° gedreht: rechts unten",
                  "a dead end with a turning circle, entered from the upper left edge; flipped: upper right; turned by 180°: lower right",
                  "calle sin salida con glorieta de giro, entrada por el borde superior izquierdo; reflejada: superior derecho; girada 180°: "
                  "inferior derecho",
                  "strada senza uscita con piazzola di inversione, accesso dal bordo in alto a sinistra; riflessa: in alto a destra; ruotata "
                  "di 180°: in basso a destra",
                  "impasse avec aire de retournement, accès par le bord en haut à gauche ; retournée : en haut à droite ; tournée de 180° : "
                  "en bas à droite"),
               road_kw("Sackgasse, Wendeplatz, Wendehammer", "dead end, cul-de-sac, turning circle", "calle sin salida, fondo de saco",
                       "vicolo cieco, piazzola di inversione", "impasse, cul-de-sac"),
               "Straße 3 (SH-221, JD48; Visio: Straße 3): Sackgasse, die Fahrbahn vom Rand bei u = 0 in einen Wendekreis mit\n"
               "Insel, Gehweg ringsum (eigene Zeichnung).", body, 1, 1, ROAD_C)


def ramp_z(u):
    return ZE * u * 0.5


def road_4():
    def body(view):
        out = face(view, [(2, 0, 0), (2, 1, 0), (2, 1, ZE), (2, 0, ZE)], "side", stroke=False)
        out += face(view, [(0, 1, 0), (2, 1, 0), (2, 1, ZE)], "front", stroke=False)
        out += line(view, [(0, 1, 0), (2, 1, 0), (2, 0, 0)])
        out += line(view, [(2, 0, 0), (2, 0, ZE)]) + line(view, [(2, 1, 0), (2, 1, ZE)])
        out += road(view, 0, 2, zf=ramp_z)
        out += line(view, [(0, 1, 0), (2, 1, ZE)])
        out += railing(view, 0, 2, 0.03, ramp_z, posts=(0.75, 1.25, 1.75))
        out += railing(view, 0, 2, 0.97, ramp_z, posts=(0.75, 1.25, 1.75))
        return out
    return iso("iso_road_4", "3-D road 4",
               kw("Straße 4", "Road 4", "Carretera 4", "Strada 4", "Route 4"),
               kw("Rampe über zwei Zellen, steigt nach rechts unten auf die Höhe der Hochstraße 1; gespiegelt: nach links unten, "
                  "Hochstraße 2",
                  "a ramp over two cells rising to the lower right to the deck of elevated road 1; flipped: to the lower left, elevated "
                  "road 2",
                  "rampa sobre dos celdas que sube hacia abajo a la derecha hasta la carretera elevada 1; reflejada: hacia abajo a la "
                  "izquierda, carretera elevada 2",
                  "rampa su due celle che sale verso il basso a destra fino alla strada sopraelevata 1; riflessa: verso il basso a sinistra, "
                  "sopraelevata 2",
                  "rampe sur deux cellules montant vers le bas à droite jusqu'à la route surélevée 1 ; retournée : vers le bas à gauche, "
                  "route surélevée 2"),
               road_kw("Rampe, Auffahrt, Steigung", "ramp, slip road, slope", "rampa, acceso", "rampa, svincolo", "rampe, bretelle"),
               "Straße 4 (SH-221, JD48; Visio: Straße 4): Rampe über zwei Zellen längs u vom Boden auf die Höhe der Hochstraße,\n"
               "Stützmauer vorn und am Ende, Geländer (eigene Zeichnung).", body, 2, 1, ROAD_C)


def elevated(along):
    zf = (lambda a: ZE)

    def body(view):
        if along == "u":
            out = box(view, 0.42, 0.36, 0.58, 0.64, 0, ZE - SLAB)
            out += wall_u(view, 0, 1, 1, ZE - SLAB, ZE, "front")
            out += line(view, [(0, 1, ZE - SLAB), (1, 1, ZE - SLAB)])
        else:
            out = box(view, 0.36, 0.42, 0.64, 0.58, 0, ZE - SLAB)
            out += wall_v(view, 0, 1, 1, ZE - SLAB, ZE, "side")
            out += line(view, [(1, 0, ZE - SLAB), (1, 1, ZE - SLAB)])
        out += road(view, 0, 1, along=along, zf=zf)
        out += line(view, [(0, 1, ZE), (1, 1, ZE)] if along == "u" else [(1, 0, ZE), (1, 1, ZE)])
        out += railing(view, 0, 1, 0.03, zf, along=along, posts=(0.25, 0.75))
        out += railing(view, 0, 1, 0.97, zf, along=along, posts=(0.25, 0.75))
        return out
    return body


def elevated_1():
    return iso("iso_elevated_road_1", "3-D elevated road 1",
               kw("Hochstraße 1", "Elevated road 1", "Carretera elevada 1", "Strada sopraelevata 1", "Route surélevée 1"),
               kw("Hochstraße auf einer Stütze, Fahrbahn nach rechts unten", "an elevated road on a pier, the carriageway to the lower right",
                  "carretera elevada sobre un pilar, calzada hacia abajo a la derecha",
                  "strada sopraelevata su un pilone, carreggiata verso il basso a destra",
                  "route surélevée sur une pile, chaussée vers le bas à droite"),
               road_kw("Hochstraße, Brücke, Viadukt", "elevated road, flyover, viaduct", "carretera elevada, viaducto",
                       "sopraelevata, viadotto", "route surélevée, viaduc"),
               "Hochstraße 1 (SH-221, JD48; Visio: Hochstraße 1): Fahrbahnplatte längs u in anderthalb Geschossen Höhe auf einer\n"
               "Stütze, Straßenquerschnitt und Geländer; nebeneinander fließen die Platten ineinander (eigene Zeichnung).",
               elevated("u"), 1, 1, ROAD_C)


def elevated_2():
    return iso("iso_elevated_road_2", "3-D elevated road 2",
               kw("Hochstraße 2", "Elevated road 2", "Carretera elevada 2", "Strada sopraelevata 2", "Route surélevée 2"),
               kw("Hochstraße auf einer Stütze, Fahrbahn nach links unten", "an elevated road on a pier, the carriageway to the lower left",
                  "carretera elevada sobre un pilar, calzada hacia abajo a la izquierda",
                  "strada sopraelevata su un pilone, carreggiata verso il basso a sinistra",
                  "route surélevée sur une pile, chaussée vers le bas à gauche"),
               road_kw("Hochstraße, Brücke, Viadukt", "elevated road, flyover, viaduct", "carretera elevada, viaducto",
                       "sopraelevata, viadotto", "route surélevée, viaduc"),
               "Hochstraße 2 (SH-221, JD48; Visio: Hochstraße 2): wie Hochstraße 1 längs v (eigene Zeichnung).",
               elevated("v"), 1, 1, ROAD_C)


def corner_2():
    def body(view):
        out = gnd(view, [(0, 0), (A0, 0), (A0, A1), (1, A1), (1, 1), (0, 1)], "top")
        out += gnd(view, [(A1, 0), (1, 0), (1, A0), (A1, A0)], "top")
        out += gnd(view, [(A0, 0), (A1, 0), (A1, A0), (1, A0), (1, A1), (A0, A1)], "side")
        return out
    return iso("iso_corner_2", "3-D corner 2",
               kw("Ecke 2", "Corner 2", "Esquina 2", "Angolo 2", "Angle 2"),
               kw("Straße um die Ecke zwischen den Rändern rechts unten und rechts oben; gespiegelt: links unten und links oben",
                  "a road turning a corner between the lower right and the upper right edge; flipped: lower left and upper left",
                  "carretera en esquina entre el borde inferior derecho y el superior derecho; reflejada: inferior izquierdo y superior "
                  "izquierdo",
                  "strada ad angolo tra il bordo in basso a destra e quello in alto a destra; riflessa: in basso a sinistra e in alto a "
                  "sinistra",
                  "route en angle entre le bord en bas à droite et celui en haut à droite ; retournée : en bas à gauche et en haut à gauche"),
               kw("Ecke, Kurve, Abbiegen, Kachel", "corner, turn, tile", "esquina, giro", "angolo, svolta", "angle, virage"),
               "Ecke 2 (SH-221, JD48; Visio: Ecke 2): Fahrbahn von rechts unten (+u) nach rechts oben (-v) um die rechte Ecke,\n"
               "ein Umriss; gespiegelt die linke Ecke (eigene Zeichnung).", body, 1, 1, ROAD_C)


def crosswalks():
    def body(view):
        out = ""
        for u0, v0 in ((0, 0), (A1, 0), (0, A1), (A1, A1)):
            out += gnd(view, [(u0, v0), (u0 + A0, v0), (u0 + A0, v0 + A0), (u0, v0 + A0)], "top")
        out += gnd(view, [(A0, 0), (A1, 0), (A1, A0), (1, A0), (1, A1), (A1, A1), (A1, 1), (A0, 1), (A0, A1), (0, A1), (0, A0),
                          (A0, A0)], "side")
        for k in range(6):                              # six bars across each arm, along the road
            c0 = 0.25 + k * 0.09
            for a0, a1 in ((0.03, 0.19), (0.81, 0.97)):
                out += gnd(view, [(a0, c0), (a1, c0), (a1, c0 + 0.05), (a0, c0 + 0.05)], "screen")
                out += gnd(view, [(c0, a0), (c0 + 0.05, a0), (c0 + 0.05, a1), (c0, a1)], "screen")
        return out
    return iso("iso_crosswalks", "3-D crosswalks",
               kw("Überwege", "Crosswalks", "Pasos de peatones", "Strisce pedonali", "Passages piétons"),
               kw("Kreuzung mit Zebrastreifen auf allen vier Armen", "a crossroads with zebra crossings on all four arms",
                  "cruce con pasos de cebra en los cuatro brazos", "incrocio con strisce pedonali su tutti e quattro i rami",
                  "carrefour avec passages piétons sur les quatre branches"),
               kw("Zebrastreifen, Fußgängerüberweg, Kreuzung, Kachel", "zebra crossing, crosswalk, crossroads, tile",
                  "paso de cebra, paso de peatones, cruce", "strisce pedonali, attraversamento, incrocio",
                  "passage piéton, passage clouté, carrefour"),
               "Überwege (SH-221, JD48; Visio: Überwege): die Kreuzung des ersten Teils mit je sechs Balken eines Zebrastreifens\n"
               "auf den vier Armen (eigene Zeichnung).", body, 1, 1, ROAD_C)


def one_way():
    def body(view):
        out = road(view, 0, 1, dashes=False)
        out += gnd(view, [(0.14, 0.46), (0.56, 0.46), (0.56, 0.36), (0.86, 0.5), (0.56, 0.64), (0.56, 0.54), (0.14, 0.54)], "screen")
        return out
    return iso("iso_one_way_arrow", "3-D one-way arrow",
               kw("Einbahnstraße", "One-way street", "Calle de sentido único", "Strada a senso unico", "Rue à sens unique"),
               kw("Straßenkachel mit Pfeil, Einbahnstraße nach rechts unten; gespiegelt: links unten; um 180° gedreht: Gegenrichtung",
                  "a road tile with an arrow, one way to the lower right; flipped: lower left; turned by 180°: the opposite way",
                  "baldosa con flecha, sentido único hacia abajo a la derecha; reflejada: abajo a la izquierda; girada 180°: sentido "
                  "contrario",
                  "tessera con freccia, senso unico verso il basso a destra; riflessa: in basso a sinistra; ruotata di 180°: senso opposto",
                  "dalle avec flèche, sens unique vers le bas à droite ; retournée : en bas à gauche ; tournée de 180° : sens inverse"),
               road_kw("Einbahnstraße, Pfeil, Fahrtrichtung", "one-way, arrow, direction", "sentido único, flecha", "senso unico, freccia",
                       "sens unique, flèche"),
               "Einbahnstraße (SH-221, JD48; Visio: Einbahnstraße): gerade Straße längs u, statt der Mittellinie ein Pfeil nach\n"
               "+u auf der Fahrbahn (eigene Zeichnung).", body, 1, 1, ROAD_C)


# ------------------------------------------------------------------------------- the river and its bridge

def water(view, r, ripples):
    """the river along v: the water surface DEPTH down, ripples (a zigzag band of two waves across the flow from
    (u, v)), the far bank wall (r: the roles water, ripple, wall)"""
    out = face(view, [(B0, 0, -DEPTH), (B1, 0, -DEPTH), (B1, 1, -DEPTH), (B0, 1, -DEPTH)], r[0], stroke=False)
    for u, v in ripples:
        up = [(u + k * 0.045, v + (0.03 if k % 2 else 0.0), -DEPTH) for k in range(5)]
        out += face(view, up + [(a, c + 0.025, z) for a, c, z in reversed(up)], r[1], stroke=False)
    out += face(view, [(B0, 0, 0), (B0, 1, 0), (B0, 1, -DEPTH), (B0, 0, -DEPTH)], r[2], stroke=False)
    return out


def river():
    def body(view):
        out = water(view, ("front", "screen", "side"), ((0.36, 0.16), (0.52, 0.48), (0.3, 0.76)))
        out += gnd(view, [(0, 0), (B0, 0), (B0, 1), (0, 1)], "top")
        out += gnd(view, [(B1, 0), (1, 0), (1, 1), (B1, 1)], "top")
        return out
    return iso("iso_river", "3-D river",
               kw("Fluss", "River", "Río", "Fiume", "Rivière"),
               kw("Wasserkachel, Fluss zwischen zwei Ufern nach links unten, passt an die Brücke; gespiegelt: nach rechts unten",
                  "a water tile, a river between two banks to the lower left, fits the bridge; flipped: to the lower right",
                  "baldosa de agua, río entre dos orillas hacia abajo a la izquierda, encaja con el puente; reflejada: hacia abajo a la "
                  "derecha",
                  "tessera d'acqua, fiume tra due sponde verso il basso a sinistra, combacia con il ponte; riflessa: verso il basso a "
                  "destra",
                  "dalle d'eau, rivière entre deux berges vers le bas à gauche, s'accorde avec le pont ; retournée : vers le bas à droite"),
               kw("Fluss, Wasser, Ufer, Kanal, Kachel", "river, water, bank, canal, tile", "río, agua, orilla, canal", "fiume, acqua, sponda, canale",
                  "rivière, eau, berge, canal"),
               "Fluss (SH-221, JD48; Visio: Fluss): Wasser längs v eine Zehntelzelle unter den Ufern, Wellen, die hintere\n"
               "Ufermauer; das Wasser reicht so weit über den unteren Rand, wie die nächste Kachel offen lässt (eigene Zeichnung).",
               body, 1, 1, NATURE_C)


def bridge():
    def body(view):
        out = water(view, ("wfront", "wscreen", "wside"), ((0.3, 0.02), (0.5, 0.92)))
        out += gnd(view, [(0, 0), (B0, 0), (B0, D0), (B1, D0), (B1, 0), (1, 0), (1, A0), (0, A0)], "top")
        out += gnd(view, [(0, A1), (1, A1), (1, 1), (B1, 1), (B1, D1), (B0, D1), (B0, 1), (0, 1)], "top")
        out += gnd(view, [(0, A0), (1, A0), (1, A1), (0, A1)], "side")
        for d0, d1 in ((0.1, 0.4), (0.6, 0.9)):
            out += gnd(view, [(d0, 0.48), (d1, 0.48), (d1, 0.52), (d0, 0.52)], "screen")
        out += railing(view, B0, B1, D0 + 0.015, lambda a: 0.0, posts=(B0, 0.5, B1), h=0.1)   # see-through: the water shows
        out += face(view, [(B0, D1, -0.05), (B1, D1, -0.05), (B1, D1, 0), (B0, D1, 0)], "front", width=0.4)
        out += railing(view, B0, B1, D1 - 0.015, lambda a: 0.0, posts=(B0, 0.5, B1), h=0.1)
        return out
    return iso("iso_bridge", "3-D bridge",
               kw("Brücke", "Bridge", "Puente", "Ponte", "Pont"),
               kw("Straße nach rechts unten auf einer Brücke über den Fluss, passt an die Flusskachel; gespiegelt: nach links unten",
                  "a road to the lower right on a bridge over the river, fits the river tile; flipped: to the lower left",
                  "carretera hacia abajo a la derecha sobre un puente que cruza el río, encaja con la baldosa de río; reflejada: hacia "
                  "abajo a la izquierda",
                  "strada verso il basso a destra su un ponte sul fiume, combacia con la tessera del fiume; riflessa: verso il basso a "
                  "sinistra",
                  "route vers le bas à droite sur un pont au-dessus de la rivière, s'accorde avec la dalle de rivière ; retournée : vers le "
                  "bas à gauche"),
               road_kw("Brücke, Fluss, Überführung", "bridge, river, crossing", "puente, río", "ponte, fiume", "pont, rivière"),
               "Brücke (SH-221, JD48; Visio: Brücke): Straße längs u über den Fluss der Flusskachel (Wasser und Ufermauer in\n"
               "Tönen der Naturfarbe, [SvgColors]); über dem Wasser eine schmalere Platte mit Geländern (eigene Zeichnung).",
               body, 1, 1, ROAD_C, tones=WATER_TONES)


# ------------------------------------------------------------------------------- vehicles and trains

VEH_KW = kw("Fahrzeug, Verkehr", "vehicle, traffic", "vehículo, tráfico", "veicolo, traffico", "véhicule, circulation")


def veh_kw(de, en, es, it, fr):
    return {l: x + ", " + VEH_KW[l] for l, x in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


def wheels(view, us, v, h=0.11):
    """dark wheels on the face at v (towards the lower left)"""
    return "".join(wall_u(view, a, b, v, 0.0, h, "deep") for a, b in us)


def car_2():
    def body(view):
        out = box(view, 0.38, 0.25, 0.62, 0.75, 0.04, 0.2)
        out += box(view, 0.4, 0.38, 0.6, 0.66, 0.2, 0.32, top="top", front="screen", side="screen")
        return out
    return iso("iso_car_2", "3-D car 2",
               kw("Auto 2", "Car 2", "Coche 2", "Auto 2", "Voiture 2"),
               kw("Auto längs der v-Achse", "a car along the v axis", "un coche a lo largo del eje v", "un'auto lungo l'asse v",
                  "une voiture le long de l'axe v"),
               veh_kw("Auto, Pkw", "car", "coche", "auto", "voiture"),
               "Auto 2 (SH-221, JD48; Visio: Auto 2): wie Auto 1 längs v, Karosserie und Kabine mit Scheiben (eigene Zeichnung).",
               body, 1, 1, CAR_C)


def car_3():
    def body(view):
        out = box(view, 0.2, 0.37, 0.7, 0.63, 0.06, 0.4)
        out += box(view, 0.7, 0.37, 0.8, 0.63, 0.06, 0.2)
        out += wall_v(view, 0.39, 0.61, 0.7, 0.24, 0.36, "screen")
        out += wall_u(view, 0.56, 0.67, 0.63, 0.24, 0.36, "screen")
        out += wheels(view, ((0.27, 0.36), (0.62, 0.71)), 0.63)
        return out
    return iso("iso_car_3", "3-D car 3",
               kw("Auto 3", "Car 3", "Coche 3", "Auto 3", "Voiture 3"),
               kw("Lieferwagen, Fahrt nach rechts unten", "a delivery van heading to the lower right",
                  "furgoneta de reparto hacia abajo a la derecha", "furgone per consegne verso il basso a destra",
                  "camionnette de livraison vers le bas à droite"),
               veh_kw("Lieferwagen, Transporter, Kastenwagen", "delivery van, van", "furgoneta, furgón", "furgone, furgoncino",
                      "camionnette, fourgonnette"),
               "Auto 3 (SH-221, JD48; Visio: Auto 3): Lieferwagen längs u, hoher Kasten mit kurzer Haube vorn (+u),\n"
               "Frontscheibe, Seitenfenster und Räder (eigene Zeichnung).", body, 1, 1, CAR_C)


def car_4():
    def body(view):
        out = box(view, 0.22, 0.34, 1.78, 0.66, 0.06, 0.46)
        out += I.windows(view, "front", 0.3, 1.46, 0.34, 0.66, 0.24, 0.4, 6, 1, role="screen", inset=0.1)
        out += wall_u(view, 1.52, 1.66, 0.66, 0.1, 0.38, "deep")
        out += wheels(view, ((0.42, 0.58), (1.3, 1.46)), 0.66)
        out += wall_v(view, 0.37, 0.63, 1.78, 0.22, 0.42, "screen")
        return out
    return iso("iso_car_4", "3-D car 4",
               kw("Auto 4", "Car 4", "Coche 4", "Auto 4", "Voiture 4"),
               kw("Linienbus über zwei Zellen, Fahrt nach rechts unten", "a bus over two cells heading to the lower right",
                  "autobús sobre dos celdas hacia abajo a la derecha", "autobus su due celle verso il basso a destra",
                  "autobus sur deux cellules vers le bas à droite"),
               veh_kw("Bus, Linienbus, Omnibus, ÖPNV", "bus, coach, public transport", "autobús, transporte público", "autobus, trasporto pubblico",
                      "autobus, bus, transports en commun"),
               "Auto 4 (SH-221, JD48; Visio: Auto 4): Linienbus über zwei Zellen längs u, Fensterband, Tür, Frontscheibe vorn\n"
               "(+u) und Räder (eigene Zeichnung).", body, 2, 1, CAR_C)


def car_5():
    def body(view):
        out = box(view, 0.16, 0.32, 1.36, 0.68, 0.1, 0.62)
        out += wheels(view, ((0.3, 0.45), (0.5, 0.65)), 0.68)
        out += box(view, 1.42, 0.34, 1.8, 0.66, 0.08, 0.5)
        out += wall_v(view, 0.37, 0.63, 1.8, 0.3, 0.45, "screen")
        out += wall_u(view, 1.5, 1.7, 0.66, 0.3, 0.45, "screen")
        out += wheels(view, ((1.52, 1.67),), 0.66)
        return out
    return iso("iso_car_5", "3-D car 5",
               kw("Auto 5", "Car 5", "Coche 5", "Auto 5", "Voiture 5"),
               kw("Lkw mit Kofferaufbau über zwei Zellen, Fahrt nach rechts unten", "a box truck over two cells heading to the lower right",
                  "camión de caja sobre dos celdas hacia abajo a la derecha", "camion furgonato su due celle verso il basso a destra",
                  "camion fourgon sur deux cellules vers le bas à droite"),
               veh_kw("Lkw, Lastwagen, Laster", "truck, lorry", "camión", "camion", "camion, poids lourd"),
               "Auto 5 (SH-221, JD48; Visio: Auto 5): Lkw über zwei Zellen längs u, hoher Koffer und Fahrerhaus vorn (+u) mit\n"
               "Scheiben, Räder (eigene Zeichnung).", body, 2, 1, CAR_C)


def train(along):
    """a railcar on its track over two cells, its nose towards +along"""
    def body(view):
        def W(a, c, z):
            return (a, c, z) if along == "u" else (c, a, z)
        out = face(view, [W(0, 0.3, 0), W(2, 0.3, 0), W(2, 0.7, 0), W(0, 0.7, 0)], "front", stroke=False)
        for k in range(16):
            a = k * 0.125 + 0.03
            out += face(view, [W(a, 0.34, 0), W(a + 0.05, 0.34, 0), W(a + 0.05, 0.66, 0), W(a, 0.66, 0)], "side", stroke=False)
        out += line(view, [W(0, 0.42, 0.02), W(2, 0.42, 0.02)], role="deep", width=0.5)
        out += line(view, [W(0, 0.58, 0.02), W(2, 0.58, 0.02)], role="deep", width=0.5)
        a0, a1, an, c0, c1, z0, zn, z1 = 0.08, 1.86, 1.75, 0.35, 0.65, 0.1, 0.4, 0.52
        long_role, nose_role = ("front", "side") if along == "u" else ("side", "front")
        out += face(view, [W(a0, c1, z0), W(a1, c1, z0), W(a1, c1, zn), W(an, c1, z1), W(a0, c1, z1)], long_role)
        out += face(view, [W(a1, c0, z0), W(a1, c1, z0), W(a1, c1, zn), W(a1, c0, zn)], nose_role)
        out += face(view, [W(a1, c0, zn), W(a1, c1, zn), W(an, c1, z1), W(an, c0, z1)], "screen")
        out += face(view, [W(a0, c0, z1), W(an, c0, z1), W(an, c1, z1), W(a0, c1, z1)], "top")
        for k in range(7):
            b0 = 0.2 + k * 0.2
            out += face(view, [W(b0, c1, 0.27), W(b0 + 0.13, c1, 0.27), W(b0 + 0.13, c1, 0.42), W(b0, c1, 0.27 + 0.15)], "screen", stroke=False)
        out += face(view, [W(a0, c1, z0), W(a1, c1, z0), W(a1, c1, 0.16), W(a0, c1, 0.16)], "deep", stroke=False)
        return out
    return body


def train_1():
    return iso("iso_train_1", "3-D train 1",
               kw("Zug 1", "Train 1", "Tren 1", "Treno 1", "Train 1"),
               kw("Triebwagen auf dem Gleis über zwei Zellen, Fahrt nach rechts unten",
                  "a railcar on its track over two cells heading to the lower right",
                  "automotor sobre la vía en dos celdas hacia abajo a la derecha",
                  "automotrice sul binario su due celle verso il basso a destra",
                  "autorail sur sa voie sur deux cellules vers le bas à droite"),
               kw("Zug, Bahn, Gleis, Triebwagen, Eisenbahn", "train, railway, track, railcar", "tren, vía, ferrocarril", "treno, binario, ferrovia",
                  "train, voie, chemin de fer"),
               "Zug 1 (SH-221, JD48; Visio: Zug 1): Triebwagen über zwei Zellen längs u auf Schotterbett, Schwellen und\n"
               "Schienen; Fensterband, Schürze, schräge Frontscheibe vorn (+u) (eigene Zeichnung).", train("u"), 2, 1, TRAIN_C)


def train_2():
    return iso("iso_train_2", "3-D train 2",
               kw("Zug 2", "Train 2", "Tren 2", "Treno 2", "Train 2"),
               kw("Triebwagen auf dem Gleis über zwei Zellen, Fahrt nach links unten",
                  "a railcar on its track over two cells heading to the lower left",
                  "automotor sobre la vía en dos celdas hacia abajo a la izquierda",
                  "automotrice sul binario su due celle verso il basso a sinistra",
                  "autorail sur sa voie sur deux cellules vers le bas à gauche"),
               kw("Zug, Bahn, Gleis, Triebwagen, Eisenbahn", "train, railway, track, railcar", "tren, vía, ferrocarril", "treno, binario, ferrovia",
                  "train, voie, chemin de fer"),
               "Zug 2 (SH-221, JD48; Visio: Zug 2): wie Zug 1 längs v (eigene Zeichnung).", train("v"), 1, 2, TRAIN_C)


def stairs(view, a_top, a_foot, c0, c1, z_top, n):
    """a solid flight of n steps on the ground from a_top (height z_top) down to a_foot > a_top along u, c0 .. c1 across:
    from the top tread down, tread (top) and riser (side, towards +u) in turn, then the stepped face at c1 (front)"""
    run, rise = (a_foot - a_top) / n, z_top / n
    out = ""
    for i in range(n, 0, -1):
        a0, a1, z = a_foot - i * run, a_foot - (i - 1) * run, i * rise
        out += face(view, [(a0, c0, z), (a1, c0, z), (a1, c1, z), (a0, c1, z)], "top", width=0.4)
        out += face(view, [(a1, c0, z - rise), (a1, c1, z - rise), (a1, c1, z), (a1, c0, z)], "side", width=0.4)
    prof = [(a_top, 0), (a_foot, 0)]
    for i in range(1, n + 1):
        prof += [(a_foot - (i - 1) * run, i * rise), (a_foot - i * run, i * rise)]
    return out + face(view, [(a, c1, z) for a, z in prof], "front", width=0.4)


def pedestrian_bridge():
    zf = (lambda a: 0.58)

    def body(view):
        out = road(view, 0, 1)
        out += box(view, 0.42, 0.04, 0.58, 0.96, 0.5, 0.58)
        out += railing(view, 0.04, 0.96, 0.43, zf, along="v", posts=(0.25, 0.5, 0.75))
        out += railing(view, 0.04, 0.96, 0.57, zf, along="v", posts=(0.25, 0.5, 0.75))
        out += stairs(view, 0.58, 0.94, 0.05, 0.17, 0.58, 5)
        out += stairs(view, 0.58, 0.94, 0.83, 0.95, 0.58, 5)
        return out
    return iso("iso_pedestrian_bridge", "3-D pedestrian bridge",
               kw("Fußgängerbrücke", "Pedestrian bridge", "Pasarela peatonal", "Passerella pedonale", "Passerelle piétonne"),
               kw("Fußgängerbrücke mit Treppen auf beiden Gehwegen über eine Straße nach rechts unten; gespiegelt: nach links unten",
                  "a footbridge with stairs on both pavements over a road to the lower right; flipped: to the lower left",
                  "pasarela con escaleras en ambas aceras sobre una carretera hacia abajo a la derecha; reflejada: hacia abajo a la "
                  "izquierda",
                  "passerella con scale su entrambi i marciapiedi sopra una strada verso il basso a destra; riflessa: verso il basso a "
                  "sinistra",
                  "passerelle avec escaliers sur les deux trottoirs au-dessus d'une route vers le bas à droite ; retournée : vers le bas à "
                  "gauche"),
               road_kw("Fußgängerbrücke, Steg, Überführung, Treppe", "footbridge, pedestrian bridge, overpass, stairs", "pasarela, paso elevado",
                       "passerella, cavalcavia pedonale", "passerelle, pont piéton"),
               "Fußgängerbrücke (SH-221, JD48; Visio: Fußgängerbrücke): gerade Straße längs u, darüber quer ein Steg mit\n"
               "Geländern, auf beiden Gehwegen eine Treppe mit fünf Stufen nach +u hinab (eigene Zeichnung).", body, 1, 1, ROAD_C)


# ------------------------------------------------------------------------------- buildings

BLD_KW = kw("Gebäude, Haus", "building, house", "edificio, casa", "edificio, casa", "bâtiment, maison")


def bld_kw(de, en, es, it, fr):
    return {l: x + ", " + BLD_KW[l] for l, x in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


def block_name(k):
    return kw(f"Block {k}", f"Block {k}", f"Bloque {k}", f"Blocco {k}", f"Bloc {k}")


def block_2():
    def body(view):
        out = box(view, 0.18, 0.18, 0.82, 0.82, 0, 3.0)
        out += I.windows(view, "front", 0.18, 0.82, 0.18, 0.82, 0.15, 2.9, 3, 7)
        out += I.windows(view, "side", 0.18, 0.82, 0.18, 0.82, 0.15, 2.9, 3, 7, role="deep")
        out += box(view, 0.34, 0.34, 0.62, 0.62, 3.0, 3.16)
        return out
    return iso("iso_block_2", "3-D block 2", block_name(2),
               kw("Hochhaus mit sieben Geschossen", "a high-rise with seven storeys", "rascacielos de siete plantas",
                  "grattacielo di sette piani", "tour de sept étages"),
               bld_kw("Hochhaus, Turm, Wolkenkratzer", "high-rise, tower, skyscraper", "rascacielos, torre", "grattacielo, torre",
                      "tour, gratte-ciel"),
               "Block 2 (SH-221, JD48; Visio: Block 2): Hochhaus auf einer Zelle, sieben Geschosse mit Fenstern, Aufbau auf\n"
               "dem Dach (eigene Zeichnung).", body, 1, 1, HOUSE_C)


def block_3():
    h = 1.3

    def body(view):
        out = face(view, [(0.9, 0.9, 0), (1.9, 0.9, 0), (1.9, 0.9, h), (0.9, 0.9, h)], "front")
        out += face(view, [(1.9, 0.1, 0), (1.9, 0.9, 0), (1.9, 0.9, h), (1.9, 0.1, h)], "side")
        out += face(view, [(0.1, 1.9, 0), (0.9, 1.9, 0), (0.9, 1.9, h), (0.1, 1.9, h)], "front")
        out += face(view, [(0.9, 0.9, 0), (0.9, 1.9, 0), (0.9, 1.9, h), (0.9, 0.9, h)], "side")
        out += face(view, [(0.1, 0.1, h), (1.9, 0.1, h), (1.9, 0.9, h), (0.9, 0.9, h), (0.9, 1.9, h), (0.1, 1.9, h)], "top")
        out += I.windows(view, "front", 0.9, 1.9, 0, 0.9, 0.15, 1.15, 4, 3)
        out += I.windows(view, "front", 0.1, 0.9, 0, 1.9, 0.15, 1.15, 3, 3)
        out += I.windows(view, "side", 0, 1.9, 0.1, 0.9, 0.15, 1.15, 3, 3, role="deep")
        out += I.windows(view, "side", 0, 0.9, 0.9, 1.9, 0.15, 1.15, 4, 3, role="deep")
        return out
    return iso("iso_block_3", "3-D block 3", block_name(3),
               kw("Gebäude in L-Form über 2 × 2 Zellen", "an L-shaped building over 2 × 2 cells", "edificio en forma de L sobre 2 × 2 celdas",
                  "edificio a L su 2 × 2 celle", "bâtiment en L sur 2 × 2 cellules"),
               bld_kw("L-Form, Winkelbau, Wohnblock", "L-shape, wing, apartment block", "forma de L, bloque de viviendas",
                      "forma a L, condominio", "en L, immeuble"),
               "Block 3 (SH-221, JD48; Visio: Block 3): Winkelbau über 2 × 2 Zellen, zwei Flügel mit drei Geschossen, ein\n"
               "Dach in L-Form (eigene Zeichnung).", body, 2, 2, HOUSE_C)


def gable_house_v(view, u0, u1, v0, v1, h, ridge):
    """a house with its gable towards +v: the front with the gable, the roof slopes (-u light, +u dark), the side"""
    um = (u0 + u1) * 0.5
    out = face(view, [(u0, v1, 0), (u1, v1, 0), (u1, v1, h), (um, v1, h + ridge), (u0, v1, h)], "front")
    out += face(view, [(u0, v0, h), (u0, v1, h), (um, v1, h + ridge), (um, v0, h + ridge)], "side")
    out += face(view, [(u1, v0, h), (u1, v1, h), (um, v1, h + ridge), (um, v0, h + ridge)], "deep")
    out += face(view, [(u1, v0, 0), (u1, v1, 0), (u1, v1, h), (u1, v0, h)], "side")
    return out


def block_4():
    def body(view):
        out = ""
        for k in range(4):
            u0 = 0.1 + k * 0.45
            u1 = u0 + 0.45
            h = 0.62 if k % 2 == 0 else 0.68
            out += gable_house_v(view, u0, u1, 0.22, 0.78, h, 0.24)
            out += wall_u(view, u0 + 0.06, u0 + 0.15, 0.78, 0, 0.3, "deep")
            out += wall_u(view, u0 + 0.22, u0 + 0.38, 0.78, 0.13, 0.3, "screen")
            out += wall_u(view, u0 + 0.16, u0 + 0.29, 0.78, h - 0.2, h + 0.04, "screen")
        return out
    return iso("iso_block_4", "3-D block 4", block_name(4),
               kw("Reihenhäuser mit Giebeln über zwei Zellen", "terraced houses with gables over two cells",
                  "casas adosadas con hastiales sobre dos celdas", "case a schiera con frontoni su due celle",
                  "maisons en bande à pignons sur deux cellules"),
               bld_kw("Reihenhaus, Reihenhäuser, Wohnhaus", "terraced house, row house, townhouse", "casa adosada, vivienda",
                      "casa a schiera, abitazione", "maison en bande, maison de ville"),
               "Block 4 (SH-221, JD48; Visio: Block 4): vier Reihenhäuser längs u über zwei Zellen, je mit Giebel nach vorn,\n"
               "Tür und Fenstern, abwechselnd hoch (eigene Zeichnung).", body, 2, 1, HOUSE_C)


def block_5():
    u0, u1, v0, v1, h, ridge = 0.22, 0.78, 0.2, 0.8, 0.55, 0.24
    vm = (v0 + v1) * 0.5

    def slope(v):                                       # the back slope's height
        return h + ridge * (v - v0) / (vm - v0)

    def body(view):
        out = face(view, [(u0, v0, h), (u1, v0, h), (u1, vm, h + ridge), (u0, vm, h + ridge)], "side")
        cu0, cu1, cv0, cv1, top = 0.58, 0.66, 0.3, 0.38, 0.92
        out += face(view, [(cu0, cv1, slope(cv1)), (cu1, cv1, slope(cv1)), (cu1, cv1, top), (cu0, cv1, top)], "front")
        out += face(view, [(cu1, cv0, slope(cv0)), (cu1, cv1, slope(cv1)), (cu1, cv1, top), (cu1, cv0, top)], "side")
        out += face(view, [(cu0, cv0, top), (cu1, cv0, top), (cu1, cv1, top), (cu0, cv1, top)], "deep")
        out += face(view, [(u0, v1, 0), (u1, v1, 0), (u1, v1, h), (u0, v1, h)], "front")
        out += face(view, [(u1, v0, 0), (u1, v1, 0), (u1, v1, h), (u1, vm, h + ridge), (u1, v0, h)], "side")
        out += face(view, [(u0, v1, h), (u1, v1, h), (u1, vm, h + ridge), (u0, vm, h + ridge)], "deep")
        out += wall_u(view, 0.3, 0.4, v1, 0, 0.32, "deep")
        out += wall_u(view, 0.48, 0.7, v1, 0.14, 0.34, "screen")
        out += wall_v(view, 0.3, 0.44, u1, 0.14, 0.34, "deep")
        out += wall_v(view, 0.56, 0.7, u1, 0.14, 0.34, "deep")
        out += wall_v(view, 0.44, 0.56, u1, 0.5, 0.66, "deep")
        return out
    return iso("iso_block_5", "3-D block 5", block_name(5),
               kw("Haus mit Satteldach und Schornstein", "a house with a gable roof and a chimney", "casa con tejado a dos aguas y chimenea",
                  "casa con tetto a due falde e camino", "maison avec toit à deux pans et cheminée"),
               bld_kw("Einfamilienhaus, Satteldach, Wohnhaus", "detached house, gable roof, home", "casa unifamiliar, tejado a dos aguas",
                      "casa unifamiliare, tetto a due falde", "maison individuelle, toit à deux pans"),
               "Block 5 (SH-221, JD48; Visio: Block 5): Einfamilienhaus, First längs u, Giebel nach rechts unten (+u),\n"
               "Schornstein, Tür und Fenster (eigene Zeichnung).", body, 1, 1, HOUSE_C)


def block_6():
    def body(view):
        out = box(view, 0.1, 0.15, 1.9, 0.85, 0, 0.9)
        for z0, z1 in ((0.12, 0.34), (0.56, 0.78)):
            out += wall_u(view, 0.18, 1.82, 0.85, z0, z1, "screen") if z0 > 0.5 else (
                wall_u(view, 0.18, 0.86, 0.85, z0, z1, "screen") + wall_u(view, 1.14, 1.82, 0.85, z0, z1, "screen"))
        out += wall_u(view, 0.92, 1.08, 0.85, 0, 0.34, "deep")
        for z0, z1 in ((0.12, 0.34), (0.56, 0.78)):
            out += wall_v(view, 0.22, 0.78, 1.9, z0, z1, "deep")
        out += box(view, 1.3, 0.35, 1.6, 0.6, 0.9, 1.02)
        return out
    return iso("iso_block_6", "3-D block 6", block_name(6),
               kw("flaches Bürohaus mit Fensterbändern über zwei Zellen", "a low office building with ribbon windows over two cells",
                  "edificio de oficinas bajo con ventanas corridas sobre dos celdas",
                  "edificio per uffici basso con finestre a nastro su due celle",
                  "immeuble de bureaux bas à fenêtres en bandeau sur deux cellules"),
               bld_kw("Bürohaus, Bürogebäude, Firma", "office building, offices, company", "oficinas, empresa", "uffici, azienda",
                      "bureaux, entreprise"),
               "Block 6 (SH-221, JD48; Visio: Block 6): flaches Bürohaus über zwei Zellen längs u, zwei Geschosse mit\n"
               "Fensterbändern, Eingang, Technikaufbau auf dem Dach (eigene Zeichnung).", body, 2, 1, HOUSE_C)


def block_7():
    def body(view):
        out = box(view, 0.15, 0.15, 0.85, 0.85, 0, 0.7)
        out += I.windows(view, "front", 0.15, 0.85, 0.15, 0.85, 0.06, 0.66, 4, 4, inset=0.14)
        out += I.windows(view, "side", 0.15, 0.85, 0.15, 0.85, 0.06, 0.66, 4, 4, role="deep", inset=0.14)
        return out
    return iso("iso_block_7", "3-D block 7", block_name(7),
               kw("würfelförmiges Gebäude", "a cube-shaped building", "edificio en forma de cubo", "edificio a forma di cubo",
                  "bâtiment en forme de cube"),
               bld_kw("Würfel, Kubus, Quader", "cube, cubic, block", "cubo, bloque", "cubo, blocco", "cube, bloc"),
               "Block 7 (SH-221, JD48; Visio: Block 7): Würfel auf einer Zelle, so hoch wie breit, dichtes Fensterraster\n"
               "(eigene Zeichnung).", body, 1, 1, HOUSE_C)


def factory():
    u0, u1, v0, v1, h, rise, n_teeth = 0.1, 1.9, 0.5, 1.9, 0.55, 0.24, 5
    w = (u1 - u0) / n_teeth

    def body(view):
        out = box(view, 0.25, 0.12, 0.42, 0.29, 0, 1.85)
        out += face(view, [(0.29, 0.16, 1.85), (0.38, 0.16, 1.85), (0.38, 0.25, 1.85), (0.29, 0.25, 1.85)], "deep")
        out += wall_u(view, 0.25, 0.42, 0.29, 1.55, 1.65, "screen")
        prof = [(u1, h + rise)]                         # the front wall: the sawtooth on top
        for k in range(n_teeth - 1, -1, -1):
            a = u0 + k * w
            prof += [(a, h)] if k == 0 else [(a, h), (a, h + rise)]
        out += face(view, [(u0, v1, 0), (u1, v1, 0)] + [(a, v1, z) for a, z in prof], "front")
        out += face(view, [(u1, v0, 0), (u1, v1, 0), (u1, v1, h), (u1, v0, h)], "side")
        for k in range(n_teeth):
            a = u0 + k * w
            out += face(view, [(a, v0, h), (a + w, v0, h + rise), (a + w, v1, h + rise), (a, v1, h)], "top")
            out += face(view, [(a + w, v0, h), (a + w, v1, h), (a + w, v1, h + rise), (a + w, v0, h + rise)], "screen")
        out += wall_u(view, 0.3, 0.62, v1, 0, 0.38, "deep")
        out += I.windows(view, "front", 0.72, 1.84, v0, v1, 0.16, 0.42, 5, 1)
        out += I.windows(view, "side", u0, u1, 0.56, 1.84, 0.16, 0.42, 5, 1, role="deep")
        return out
    return iso("iso_factory", "3-D factory",
               kw("Fabrik", "Factory", "Fábrica", "Fabbrica", "Usine"),
               kw("Fabrikhalle mit Sheddach und Schornstein über 2 × 2 Zellen",
                  "a factory hall with a sawtooth roof and a chimney over 2 × 2 cells",
                  "nave industrial con cubierta en diente de sierra y chimenea sobre 2 × 2 celdas",
                  "capannone con copertura a shed e ciminiera su 2 × 2 celle",
                  "usine à toit en sheds et cheminée sur 2 × 2 cellules"),
               bld_kw("Fabrik, Werk, Industrie, Halle, Sheddach", "factory, plant, industry, hall, sawtooth roof",
                      "fábrica, industria, nave", "fabbrica, industria, capannone", "usine, industrie, atelier, sheds"),
               "Fabrik (SH-221, JD48; Visio: Fabrik): Halle über 2 × 2 Zellen mit fünf Sheds (Glasflächen nach +u), Tor und\n"
               "Fenstern, dahinter ein Schornstein (eigene Zeichnung).", body, 2, 2, HOUSE_C)


def petrol_station_2():
    def body(view):
        out = box(view, 0.15, 0.12, 0.85, 0.75, 0, 0.5)
        out += wall_v(view, 0.2, 0.52, 0.85, 0.06, 0.38, "screen")
        out += wall_v(view, 0.58, 0.68, 0.85, 0, 0.38, "deep")
        out += wall_u(view, 0.2, 0.8, 0.75, 0.42, 0.48, "screen")
        out += wall_v(view, 0.16, 0.71, 0.85, 0.42, 0.48, "screen")
        out += box(view, 0.46, 1.16, 0.54, 1.24, 0, 0.62)
        for c in (1.4, 1.6):
            out += box(view, 0.44, c - 0.05, 0.56, c + 0.05, 0, 0.28)
            out += wall_u(view, 0.46, 0.54, c + 0.05, 0.14, 0.24, "screen")
        out += box(view, 0.46, 1.76, 0.54, 1.84, 0, 0.62)
        out += box(view, 0.12, 1.04, 0.88, 1.96, 0.62, 0.74)
        out += wall_u(view, 0.2, 0.8, 1.96, 0.64, 0.72, "screen")
        return out
    return iso("iso_petrol_station_2", "3-D petrol station 2",
               kw("Tankstelle 2", "Petrol station 2", "Gasolinera 2", "Distributore 2", "Station-service 2"),
               kw("Tankstelle mit Shop und Dach über zwei Zapfsäulen, längs nach links unten über zwei Zellen",
                  "a filling station with a shop and a canopy over two pumps, lengthwise to the lower left over two cells",
                  "gasolinera con tienda y marquesina sobre dos surtidores, a lo largo hacia abajo a la izquierda sobre dos celdas",
                  "distributore con negozio e pensilina su due colonnine, in lungo verso il basso a sinistra su due celle",
                  "station-service avec boutique et auvent sur deux pompes, en long vers le bas à gauche sur deux cellules"),
               kw("Tankstelle, Tanken, Zapfsäule, Shop", "petrol station, gas station, pump, shop", "gasolinera, surtidor, tienda",
                  "distributore, colonnina, negozio", "station-service, pompe, boutique"),
               "Tankstelle 2 (SH-221, JD48; Visio: Tankstelle 2): zwei Zellen längs v, hinten der Shop mit Schaufenster und\n"
               "Tür nach +u, vorn das Dach auf zwei Stützen über zwei Zapfsäulen (eigene Zeichnung).", body, 1, 2, SHOP_C)


def store_1():
    def body(view):
        v1 = 0.78
        out = box(view, 0.15, 0.15, 0.85, v1, 0, 0.92)
        out += wall_u(view, 0.2, 0.43, v1, 0.04, 0.38, "screen") + wall_u(view, 0.57, 0.8, v1, 0.04, 0.38, "screen")
        out += wall_u(view, 0.45, 0.55, v1, 0, 0.38, "deep")
        out += I.windows(view, "front", 0.15, 0.85, 0.15, v1, 0.6, 0.88, 3, 1)
        out += I.windows(view, "side", 0.15, 0.85, 0.15, v1, 0.1, 0.86, 2, 2, role="deep")
        n_s = 6
        for k in range(n_s):                            # the striped awning: slope and valance
            a, b = 0.18 + k * 0.64 / n_s, 0.18 + (k + 1) * 0.64 / n_s
            role = "screen" if k % 2 == 0 else "front"
            out += face(view, [(a, v1, 0.56), (b, v1, 0.56), (b, 0.9, 0.48), (a, 0.9, 0.48)], role)
            out += face(view, [(a, 0.9, 0.42), (b, 0.9, 0.42), (b, 0.9, 0.48), (a, 0.9, 0.48)], role)
        return out
    return iso("iso_store_1", "3-D store 1",
               kw("Geschäft 1", "Store 1", "Tienda 1", "Negozio 1", "Magasin 1"),
               kw("Laden mit Schaufenster und gestreifter Markise", "a shop with a display window and a striped awning",
                  "tienda con escaparate y toldo a rayas", "negozio con vetrina e tenda a righe", "boutique avec vitrine et store rayé"),
               bld_kw("Laden, Geschäft, Schaufenster, Markise", "shop, store, display window, awning", "tienda, comercio, escaparate",
                      "negozio, vetrina, tenda", "boutique, commerce, vitrine"),
               "Geschäft 1 (SH-221, JD48; Visio: Geschäft 1): zweigeschossiges Haus, unten Schaufenster und Tür nach vorn (+v)\n"
               "unter einer gestreiften Markise (eigene Zeichnung).", body, 1, 1, SHOP_C)


def store_2():
    def body(view):
        v1 = 0.85
        out = box(view, 0.08, 0.2, 1.92, v1, 0, 0.55)
        out += wall_u(view, 0.16, 1.84, v1, 0.42, 0.51, "screen")
        out += wall_u(view, 0.78, 1.22, v1, 0, 0.34, "screen")
        out += I.windows(view, "front", 0.16, 0.7, 0.2, v1, 0.08, 0.34, 3, 1, role="screen")
        out += I.windows(view, "front", 1.3, 1.84, 0.2, v1, 0.08, 0.34, 3, 1, role="screen")
        out += wall_v(view, 0.36, 0.66, 1.92, 0, 0.32, "deep")
        out += box(view, 0.72, v1, 1.28, 1.0, 0.34, 0.4)
        out += box(view, 0.4, 0.35, 0.62, 0.55, 0.55, 0.65)
        out += box(view, 1.3, 0.35, 1.52, 0.55, 0.55, 0.65)
        return out
    return iso("iso_store_2", "3-D store 2",
               kw("Geschäft 2", "Store 2", "Tienda 2", "Negozio 2", "Magasin 2"),
               kw("Supermarkt, flach und breit über zwei Zellen", "a supermarket, low and wide over two cells",
                  "supermercado bajo y ancho sobre dos celdas", "supermercato basso e largo su due celle",
                  "supermarché bas et large sur deux cellules"),
               bld_kw("Supermarkt, Markt, Einkaufen, Discounter", "supermarket, market, shopping, grocery", "supermercado, compras",
                      "supermercato, spesa", "supermarché, courses"),
               "Geschäft 2 (SH-221, JD48; Visio: Geschäft 2): Supermarkt über zwei Zellen längs u, Glaseingang mit Vordach,\n"
               "Schaufenster, Leuchtband, Ladetor nach +u, Technik auf dem Dach (eigene Zeichnung).", body, 2, 1, SHOP_C)


def roof_1():
    u0, u1, v0, v1, z0, ridge = 0.12, 0.88, 0.08, 0.92, 1.3, 0.3
    vm = (v0 + v1) * 0.5

    def body(view):
        out = face(view, [(u0, v0, z0), (u1, v0, z0), (u1, vm, z0 + ridge), (u0, vm, z0 + ridge)], "side")
        out += face(view, [(u0, v1, z0), (u1, v1, z0), (u1, vm, z0 + ridge), (u0, vm, z0 + ridge)], "deep")
        out += face(view, [(u1, v0, z0), (u1, v1, z0), (u1, vm, z0 + ridge)], "side")      # the gable: the tone of the wall below
        return out
    return iso("iso_roof_1", "3-D roof 1",
               kw("Dach 1", "Roof 1", "Tejado 1", "Tetto 1", "Toit 1"),
               kw("Satteldach zum Aufsetzen: an derselben Stelle wie Block 1 abgelegt sitzt es auf dem Block",
                  "a gable roof to put on top: dropped at the same place as block 1 it sits on the block",
                  "tejado a dos aguas para colocar encima: en el mismo lugar que el bloque 1 queda sobre él",
                  "tetto a due falde da sovrapporre: nello stesso punto del blocco 1 si posa sul blocco",
                  "toit à deux pans à poser : au même endroit que le bloc 1, il se pose sur le bloc"),
               bld_kw("Dach, Satteldach, Giebel", "roof, gable roof, gable", "tejado, tejado a dos aguas", "tetto, tetto a due falde",
                      "toit, toit à deux pans, pignon"),
               "Dach 1 (SH-221, JD48; Visio: Dach 1): Satteldach längs u in der Höhe von Block 1 (1,3 Zellen), Traufen über die\n"
               "Wände hinaus, Giebel nach +u (eigene Zeichnung).", body, 1, 1, HOUSE_C)


def airport():
    def body(view):
        out = box(view, 0.15, 0.15, 2.0, 0.85, 0, 0.5)
        out += I.windows(view, "front", 0.2, 1.95, 0.15, 0.85, 0.1, 0.4, 9, 1, inset=0.08)
        out += I.windows(view, "side", 0.15, 2.0, 0.2, 0.8, 0.1, 0.4, 3, 1, role="deep", inset=0.08)
        out += box(view, 1.66, 1.26, 1.74, 1.32, 0, 0.24)
        out += box(view, 1.62, 0.85, 1.78, 1.38, 0.24, 0.36)
        out += box(view, 2.38, 0.38, 2.62, 0.62, 0, 1.45)
        out += box(view, 2.26, 0.26, 2.74, 0.74, 1.45, 1.72, top="top", front="screen", side="screen")
        out += box(view, 2.3, 0.3, 2.7, 0.7, 1.72, 1.8)
        out += line(view, [(2.5, 0.5, 1.8), (2.5, 0.5, 2.0)])
        z = 0.17                                        # the aircraft: nose to +u, wings low
        out += face(view, [(1.2, 1.44, z), (1.5, 1.44, z), (1.32, 1.0, z), (1.2, 1.0, z)], "front")
        out += face(view, [(0.62, 1.44, 0.3), (0.78, 1.44, 0.3), (0.7, 1.26, 0.3), (0.62, 1.26, 0.3)], "front")
        f0, f1, c0, c1, zb, zt = 0.6, 2.05, 1.44, 1.56, 0.1, 0.26
        out += face(view, [(f0, c1, zb), (f1, c1, zb), (f1 + 0.12, c1 - 0.02, zb + 0.06), (f1 + 0.12, c1 - 0.02, zt - 0.06),
                           (f1, c1, zt), (f0, c1, zt)], "top")
        out += face(view, [(f1, c0, zt), (f1 + 0.12, c0 + 0.02, zt - 0.06), (f1 + 0.12, c1 - 0.02, zt - 0.06), (f1, c1, zt)], "screen")
        out += face(view, [(f1 + 0.12, c0 + 0.02, zb + 0.06), (f1 + 0.12, c1 - 0.02, zb + 0.06), (f1 + 0.12, c1 - 0.02, zt - 0.06),
                           (f1 + 0.12, c0 + 0.02, zt - 0.06)], "deep")
        out += face(view, [(f0, c0, zt), (f1, c0, zt), (f1, c1, zt), (f0, c1, zt)], "screen")
        out += face(view, [(f0, 1.5, zt), (0.82, 1.5, zt), (0.7, 1.5, 0.58), (f0, 1.5, 0.58)], "top")
        for k in range(8):
            a = 0.9 + k * 0.12
            out += face(view, [(a, c1, 0.18), (a + 0.05, c1, 0.18), (a + 0.05, c1, 0.22), (a, c1, 0.22)], "deep", stroke=False)
        out += face(view, [(1.2, c1, z), (1.5, c1, z), (1.32, 1.98, z), (1.2, 1.98, z)], "front")
        out += face(view, [(0.62, c1, 0.3), (0.78, c1, 0.3), (0.7, 1.74, 0.3), (0.62, 1.74, 0.3)], "front")
        return out
    return iso("iso_airport", "3-D airport",
               kw("Flughafen", "Airport", "Aeropuerto", "Aeroporto", "Aéroport"),
               kw("Flughafen mit Terminal, Tower und Flugzeug über 3 × 2 Zellen",
                  "an airport with a terminal, a control tower and an aircraft over 3 × 2 cells",
                  "aeropuerto con terminal, torre de control y avión sobre 3 × 2 celdas",
                  "aeroporto con terminal, torre di controllo e aereo su 3 × 2 celle",
                  "aéroport avec aérogare, tour de contrôle et avion sur 3 × 2 cellules"),
               kw("Flughafen, Flugzeug, Terminal, Tower, Luftverkehr", "airport, aircraft, terminal, control tower, air travel",
                  "aeropuerto, avión, terminal, torre de control", "aeroporto, aereo, terminal, torre di controllo",
                  "aéroport, avion, aérogare, tour de contrôle"),
               "Flughafen (SH-221, JD48; Visio: Flughafen): über 3 × 2 Zellen hinten das Terminal mit Glasband und\n"
               "Fluggastbrücke, rechts der Tower mit Kanzel, vorn ein Flugzeug mit Tiefdecker-Flügeln, Bug nach +u\n"
               "(eigene Zeichnung).", body, 3, 2, PUBLIC_C)


SYMBOLS = [road_1(), road_2(), road_3(), road_4(), elevated_1(), elevated_2(), corner_2(), crosswalks(), bridge(), river(),
           car_2(), car_3(), car_4(), car_5(), train_1(), train_2(), pedestrian_bridge(), one_way(),
           block_2(), block_3(), block_4(), block_5(), block_6(), block_7(), factory(), petrol_station_2(), store_1(), store_2(),
           roof_1(), airport()]
