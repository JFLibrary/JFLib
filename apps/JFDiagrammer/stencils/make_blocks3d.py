#!/usr/bin/env python3
# make_blocks3d.py -- (JD37) writes the masters and stencil.txt of the stencils blocks_3d (SH-001
# 3-D blocks) and blocks_perspective (SH-005 perspective blocks).  Deterministic; run it after a
# change here and commit what it writes (a folder name as argument: only that folder):
#
#     python apps/JFDiagrammer/stencils/make_blocks3d.py [blocks_3d|blocks_perspective]
#
# Both are bodies drawn from a front polygon, all geometry from formulas (README: "3D und
# Perspektive (JD37)").  The master shape is a group: one part per side face, then the front; the
# text belongs to the group.  Each side face is the quad between an edge of the front and the same
# edge moved back: in blocks_3d (oblique) by the depth vector (User.DX, User.DY) from the control
# handle Depth (depth and direction), in blocks_perspective toward the vanishing point
# (Controls.VanishingPoint, glues to the master "Vanishing point" so that one point steers many
# blocks) by the share Prop.Depth.  A face shows (NoShow) when the viewer sees it: its edge's
# outward normal points along the depth vector, or toward the vanishing point.  Faces are tones of
# the group's fill (GUARD(TINT/SHADE(Sheet.1!FillForegnd, n)), light from the upper left): a design
# or a fill of the group colours the whole body, the front keeps the design's text colour.

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_blocks3d.py (JD37) -- nicht von Hand ändern.\n"


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


# ---------------------------------------------------------------- front polygons
# fractions of the front box, y up, counter-clockwise; per polygon the order in which the side
# faces are drawn (later ones lie above earlier ones: shaft before head, tail last, inner edges of
# a frame before the outer ones) and the edges without a side face ("open" arrows)

def arrow_right():
    return [(0, .25), (.6, .25), (.6, 0), (1, .5), (.6, 1), (.6, .75), (0, .75)]


def turn(poly, k):
    """the polygon turned by k * 90 degrees counter-clockwise inside the unit box"""
    out = poly
    for _ in range(k % 4):
        out = [(1 - y, x) for x, y in out]
    return out


def double_h():
    return [(0, .5), (.3, 0), (.3, .25), (.7, .25), (.7, 0), (1, .5), (.7, 1), (.7, .75), (.3, .75), (.3, 1)]


def elbow():
    # an L: the long arm along the bottom, the other up the left side
    return [(0, 0), (1, 0), (1, .4), (.4, .4), (.4, 1), (0, 1)]


RECT = [(0, 0), (1, 0), (1, 1), (0, 1)]

# arrows: edges 0 .. 6 of arrow_right: 0 shaft bottom, 1 head back (bottom), 2 slant bottom,
# 3 slant top, 4 head back (top), 5 shaft top, 6 tail
ARROW_ORDER = [0, 5, 1, 4, 2, 3, 6]
DOUBLE_ORDER = [2, 7, 0, 1, 3, 4, 5, 6, 8, 9]


def frame():
    # outer rectangle and the opening (clockwise: a hole), side faces of the opening first
    return [(0, 0), (1, 0), (1, 1), (0, 1)], [(.25, .3), (.25, .7), (.75, .7), (.75, .3)]


# ---------------------------------------------------------------- lighting

def tone(nx, ny):
    """the face's tone for an outward normal (light from the upper left, 115 degrees)"""
    c = math.cos(math.atan2(ny, nx) - math.radians(115))
    if c > 0.7:
        return "TINT", 40
    if c > 0.2:
        return "TINT", 15
    if c > -0.2:
        return "SHADE", 12
    if c > -0.7:
        return "SHADE", 30
    return "SHADE", 45


def fill_formula(t):
    f, n = t
    return f"GUARD({f}(Sheet.1!FillForegnd,{n}))"


def num(x):
    r = round(x, 6)
    if r == int(r):
        return str(int(r))
    return ("%.6f" % r).rstrip("0").rstrip(".")


def signed(terms):
    """a sum of coefficient * term without "+-" or "*1": [(c, "x*{}*y")]"""
    out = ""
    for c, f in terms:
        if not c:
            continue
        body = f.replace("*{}", "") if abs(c) == 1 else f.format(num(abs(c)))
        out += ("-" if c < 0 else ("+" if out else "")) + body
    return out or "0"


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


# ---------------------------------------------------------------- the two kinds

class Oblique:
    """blocks_3d: the front lies in the box, moved by the depth vector inside it"""

    def px(self, fx):
        return "User.OX" if not fx else ("User.OX+User.FW" if fx == 1 else f"User.OX+User.FW*{num(fx)}")

    def py(self, fy):
        return "User.OY" if not fy else ("User.OY+User.FH" if fy == 1 else f"User.OY+User.FH*{num(fy)}")

    def back(self, i, axis):
        return f"Sheet.1!User.P{i}{axis}+Sheet.1!User.D{axis}"

    def visible(self, p, q):
        # the outward normal (dy, -dx) of the edge p -> q against the depth vector
        a, b = q[1] - p[1], q[0] - p[0]
        return signed([(a, "Sheet.1!User.DX*{}*Sheet.1!User.FH"), (-b, "Sheet.1!User.DY*{}*Sheet.1!User.FW")]) + "<=0"

    def user(self, metric):
        lim = "0.6"
        return (
            "# die Tiefe als Vektor (Richtung und Länge) aus dem Steuerpunkt in der Mitte der hinteren Fläche,\n"
            "# begrenzt auf 60 % der Breite und Höhe; der Rest des Kastens ist die Vorderseite (FW x FH ab OX, OY)\n"
            f"DX:  Value = MIN(MAX((Controls.Depth-Width*0.5)*2,-Width*{lim}),Width*{lim})\n"
            f"DY:  Value = MIN(MAX((Controls.Depth.Y-Height*0.5)*2,-Height*{lim}),Height*{lim})\n"
            "OX:  Value = MAX(0,-User.DX)\n"
            "OY:  Value = MAX(0,-User.DY)\n"
            "FW:  Value = Width-ABS(User.DX)\n"
            "FH:  Value = Height-ABS(User.DY)\n"
        )

    def controls(self):
        return (
            "[Controls]\n"
            "Depth:  X = Width*0.5+3 mm; Y = Height*0.5+3 mm\n"
            "        X.us = Width*0.5+0.125 in\n"
            "        Y.us = Height*0.5+0.125 in\n"
            "        XDyn = Width*0.5; YDyn = Height*0.5\n"
            "        XCon = 3; YCon = 3; CanGlue = FALSE\n"
            '        Tip.de = "Tiefe und Richtung ändern"\n'
            '        Tip.en = "Change the depth and its direction"\n'
            '        Tip.es = "Cambiar la profundidad y su dirección"\n'
            '        Tip.it = "Cambia la profondità e la sua direzione"\n'
            '        Tip.fr = "Modifier la profondeur et sa direction"\n'
        )


class Central:
    """blocks_perspective: the box is the front, the body recedes toward the vanishing point"""

    def px(self, fx):
        return "0" if not fx else ("Width" if fx == 1 else f"Width*{num(fx)}")

    def py(self, fy):
        return "0" if not fy else ("Height" if fy == 1 else f"Height*{num(fy)}")

    def back(self, i, axis):
        return f"Sheet.1!User.B{i}{axis}"

    def visible(self, p, q):
        # the vanishing point on the outer side of the edge p -> q
        a, b = q[1] - p[1], q[0] - p[0]
        pxs, pys = f"Sheet.1!User.P{p[2]}X", f"Sheet.1!User.P{p[2]}Y"
        return signed([(a, f"(Sheet.1!User.VX-{pxs})*{{}}*Sheet.1!Height"), (-b, f"(Sheet.1!User.VY-{pys})*{{}}*Sheet.1!Width")]) + "<=0"

    def user(self, metric):
        return (
            "# der Fluchtpunkt (Steuerpunkt, klebt an einem Fluchtpunkt-Shape) und die Tiefe als Anteil der Strecke\n"
            "# bis zu ihm (Prop.Depth in %); jeder hintere Punkt liegt auf der Linie zum Fluchtpunkt\n"
            "VX:  Value = Controls.VanishingPoint\n"
            "VY:  Value = Controls.VanishingPoint.Y\n"
            "K:   Value = MIN(MAX(Prop.Depth,2),95)/100\n"
            "S:   Value = 1-User.K\n"
        )

    def controls(self, vp=None):
        # the depth handle sits where the middle of the front ends up (the box's centre moved back);
        # dragging it writes the share through SETATREF: along the longer axis of the line, the other
        # axis keeps the value (a near-vertical line would divide by almost nothing)
        cx, cy = "Width*0.5", "Height*0.5"
        dx, dy = f"(User.VX-{cx})", f"(User.VY-{cy})"
        k = lambda e, c, d: f"MIN(MAX(ROUND((SETATREFEXPR()-{c})/{d}*100,0),2),95)"
        x = (f"{cx}+SETATREF(Prop.Depth,SETATREFEVAL(IF(AND(ABS{dx}>=ABS{dy},ABS{dx}>0.001),{k('x', cx, dx)},Prop.Depth)))/100*{dx}")
        y = (f"{cy}+SETATREF(Prop.Depth,SETATREFEVAL(IF(AND(ABS{dy}>ABS{dx},ABS{dy}>0.001),{k('y', cy, dy)},Prop.Depth)))/100*{dy}")
        return (
            "[Controls]\n"
            + (vp or "VanishingPoint:  X = Width*0.5+35 mm; Y = Height+45 mm\n"
                         "        X.us = Width*0.5+1.375 in\n"
                         "        Y.us = Height+1.75 in\n") +
            "        XDyn = Width*0.5; YDyn = Height*0.5\n"
            "        XCon = 2; YCon = 2; CanGlue = TRUE\n"
            '        Tip.de = "Fluchtpunkt verschieben; an ein Fluchtpunkt-Shape kleben, damit viele Blöcke ihm folgen"\n'
            '        Tip.en = "Move the vanishing point; glue it to a vanishing point shape so that many blocks follow it"\n'
            '        Tip.es = "Mover el punto de fuga; péguelo a una forma de punto de fuga para que muchos bloques lo sigan"\n'
            '        Tip.it = "Sposta il punto di fuga; incollalo a una forma punto di fuga perché molti blocchi lo seguano"\n'
            '        Tip.fr = "Déplacer le point de fuite ; collez-le à une forme point de fuite pour que de nombreux blocs le suivent"\n'
            f"Depth:  X = {x}\n"
            f"        Y = {y}\n"
            "        XDyn = Width*0.5; YDyn = Height*0.5\n"
            "        XCon = 0; YCon = 0; CanGlue = FALSE\n"
            '        Tip.de = "Tiefe ändern"\n'
            '        Tip.en = "Change the depth"\n'
            '        Tip.es = "Cambiar la profundidad"\n'
            '        Tip.it = "Cambia la profondità"\n'
            '        Tip.fr = "Modifier la profondeur"\n'
        )


def depth_prop(v=25):
    return DEPTH_PROP.replace("Value = 25", f"Value = {v}")


DEPTH_PROP = (
    "[Property]\n"
    'Depth:  Type = 2; Format = "0"; Value = 25\n'
    "        Label.de = Tiefe in %\n"
    "        Label.en = Depth in %\n"
    "        Label.es = Profundidad en %\n"
    "        Label.it = Profondità in %\n"
    "        Label.fr = Profondeur en %\n"
    "        Prompt.de = Anteil der Strecke bis zum Fluchtpunkt (2 bis 95)\n"
    "        Prompt.en = Share of the distance to the vanishing point (2 to 95)\n"
    "        Prompt.es = Parte de la distancia hasta el punto de fuga (2 a 95)\n"
    "        Prompt.it = Quota della distanza dal punto di fuga (da 2 a 95)\n"
    "        Prompt.fr = Part de la distance jusqu'au point de fuite (2 à 95)\n"
)


def size_lines(w_mm, h_mm, w_in, h_in):
    return f"Width = {num(w_mm)} mm\nWidth.us = {num(w_in)} in\nHeight = {num(h_mm)} mm\nHeight.us = {num(h_in)} in\n"


def points_user(kind, poly, start=0):
    out = ""
    for x, y, i in poly:
        out += f"P{i}X: Value = {kind.px(x)}\nP{i}Y: Value = {kind.py(y)}\n"
        if isinstance(kind, Central):
            out += f"B{i}X: Value = User.VX+User.S*(User.P{i}X-User.VX)\nB{i}Y: Value = User.VY+User.S*(User.P{i}Y-User.VY)\n"
    return out


def face_part(kind, name, p, q, look, order_note=""):
    """a side face: the quad between the edge p -> q and the same edge moved back"""
    i, j = p[2], q[2]
    return (
        f"[Part {name}]\n\n[Shape]\nFillForegnd = {fill_formula(look)}\nFillBkgnd = {fill_formula(look)}\nRounding = 0 mm\n\n"
        f"[Geometry]\nNoShow = {kind.visible(p, q)}\n"
        f"MoveTo  X = Sheet.1!User.P{i}X; Y = Sheet.1!User.P{i}Y\n"
        f"LineTo  X = Sheet.1!User.P{j}X; Y = Sheet.1!User.P{j}Y\n"
        f"LineTo  X = {kind.back(j, 'X')}; Y = {kind.back(j, 'Y')}\n"
        f"LineTo  X = {kind.back(i, 'X')}; Y = {kind.back(i, 'Y')}\n"
        f"LineTo  X = Sheet.1!User.P{i}X; Y = Sheet.1!User.P{i}Y\n\n"
    )


def front_part(rings):
    """the front: one section, the rings as sub-paths (a hole stays a hole)"""
    out = "[Part Front]\n\n[Shape]\nFillForegnd = Sheet.1!FillForegnd\nFillBkgnd = Sheet.1!FillBkgnd\nRounding = 0 mm\n\n[Geometry]\n"
    for ring in rings:
        first = ring[0][2]
        out += f"MoveTo  X = Sheet.1!User.P{first}X; Y = Sheet.1!User.P{first}Y\n"
        for p in ring[1:]:
            out += f"LineTo  X = Sheet.1!User.P{p[2]}X; Y = Sheet.1!User.P{p[2]}Y\n"
        out += f"LineTo  X = Sheet.1!User.P{first}X; Y = Sheet.1!User.P{first}Y\n"
    return out + "\n"


def edges(ring):
    return [(ring[k], ring[(k + 1) % len(ring)]) for k in range(len(ring))]


def normal(p, q, w, h):
    return ((q[1] - p[1]) * h, -(q[0] - p[0]) * w)


def body(kind, rings, order, open_edges, w, h):
    """the parts of a polygon body: side faces in `order` (indexes into the edges of all rings), front"""
    all_edges = [e for r in rings for e in edges(r)]
    out = ""
    for k in order:
        if k in open_edges:
            continue
        p, q = all_edges[k]
        out += face_part(kind, f"Face{k + 1}", p, q, tone(*normal(p, q, w, h)))
    return out + front_part(rings)


def numbered(rings):
    out, n = [], 0
    for r in rings:
        out.append([(x, y, n + i) for i, (x, y) in enumerate(r)])
        n += len(r)
    return out


# ---------------------------------------------------------------- the masters

def master_head(nameu, names, prompts, keywords, comment):
    return GEN + f"# {comment}\n" + f"master: {nameu}\n" + tr(names, "name") + tr(prompts, "prompt") + tr(keywords, "keywords")


def text_block(kind, rings):
    # the text on the front: its bounding box (the first ring)
    if isinstance(kind, Oblique):
        return ("TxtPinX = User.OX+User.FW*0.5\nTxtPinY = User.OY+User.FH*0.5\nTxtWidth = User.FW\nTxtHeight = User.FH\n"
                "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n")
    return "TxtPinX = Width*0.5\nTxtPinY = Height*0.5\nTxtWidth = Width\nTxtHeight = Height\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"


def connections(kind, pts):
    """connection points at fractions of the front box: (fx, fy, dirx, diry)"""
    out = "[Connection]\n"
    for fx, fy, dx, dy in pts:
        out += f"Row  X = {kind.px(fx)}; Y = {kind.py(fy)}; DirX = {dx}; DirY = {dy}\n"
    return out


BOX_POINTS = [(.5, 0, 0, 1), (1, .5, -1, 0), (.5, 1, 0, -1), (0, .5, 1, 0)]


def arrow_points(k):
    # tail and tip of an arrow turned by k * 90 degrees
    pts = [(0, .5, 1, 0), (1, .5, -1, 0)]
    out = []
    for x, y, dx, dy in pts:
        for _ in range(k % 4):
            x, y, dx, dy = 1 - y, x, -dy, dx
        out.append((x, y, dx, dy))
    return out


def polygon_master(kind, spec):
    nameu, names, prompts, keywords, comment, size, rings, order, open_edges, conn, extra = spec
    w, h = size[0], size[1]
    rings = numbered(rings)
    out = master_head(nameu, names, prompts, keywords, comment) + "\n[Shape]\n" + size_lines(*size) + text_block(kind, rings) + extra.get("shape", "")
    out += "\n[User]\n" + kind.user(True) + points_user(kind, [p for r in rings for p in r])
    if isinstance(kind, Central):
        out += "\n" + depth_prop(extra.get("depth", 20))
    out += "\n" + kind.controls() + "\n" + connections(kind, conn) + "\n"
    out += body(kind, rings, order, open_edges, w, h)
    return out


# ---------------------------------------------------------------- cylinders

def cylinder_master(kind, spec):
    """a disc or cylinder: the front ellipse, the back ellipse moved back, between them the hull
    (the two common tangents, computed on the circle the ellipses become when y is stretched by
    Width/Height; hidden when the back lies inside the front)"""
    nameu, names, prompts, keywords, comment, size = spec
    out = master_head(nameu, names, prompts, keywords, comment) + "\n[Shape]\n" + size_lines(*size) + text_block(kind, None)
    out += "\n[User]\n" + kind.user(True)
    if isinstance(kind, Oblique):
        out += (
            "# die Ellipse der Vorderseite (Mitte CX, CY, Halbachsen RX, RY), die hintere um den Tiefenvektor versetzt\n"
            "CX:  Value = User.OX+User.FW*0.5\nCY:  Value = User.OY+User.FH*0.5\n"
            "RX:  Value = User.FW*0.5\nRY:  Value = User.FH*0.5\n"
            "BX:  Value = User.CX+User.DX\nBY:  Value = User.CY+User.DY\nBR:  Value = User.RX\n"
        )
    else:
        out += (
            "# die Ellipse der Vorderseite (der Kasten), die hintere zum Fluchtpunkt hin verkleinert\n"
            "CX:  Value = Width*0.5\nCY:  Value = Height*0.5\nRX:  Value = Width*0.5\nRY:  Value = Height*0.5\n"
            "BX:  Value = User.VX+User.S*(User.CX-User.VX)\nBY:  Value = User.VY+User.S*(User.CY-User.VY)\nBR:  Value = User.RX*User.S\n"
        )
    out += (
        "# auf dem Kreis gerechnet (y mal RX/RY): Abstand und Richtung der Mitten, Winkel der Tangentenpunkte\n"
        "Q:   Value = User.RX/MAX(User.RY,0.0001)\n"
        "DU:  Value = User.BX-User.CX\nDV:  Value = (User.BY-User.CY)*User.Q\n"
        "DD:  Value = SQRT(User.DU^2+User.DV^2)\n"
        "TH:  Value = ATAN2(User.DV,User.DU)\n"
        "AL:  Value = ACOS(MIN(MAX((User.RX-User.BR)/MAX(User.DD,0.0001),-1),1))\n"
        "HIDE: Value = User.DD<=ABS(User.RX-User.BR)+0.0001\n"
        "T1X: Value = User.CX+User.RX*COS(User.TH+User.AL)\nT1Y: Value = User.CY+User.RX*SIN(User.TH+User.AL)/User.Q\n"
        "T2X: Value = User.CX+User.RX*COS(User.TH-User.AL)\nT2Y: Value = User.CY+User.RX*SIN(User.TH-User.AL)/User.Q\n"
        "U1X: Value = User.BX+User.BR*COS(User.TH+User.AL)\nU1Y: Value = User.BY+User.BR*SIN(User.TH+User.AL)/User.Q\n"
        "U2X: Value = User.BX+User.BR*COS(User.TH-User.AL)\nU2Y: Value = User.BY+User.BR*SIN(User.TH-User.AL)/User.Q\n"
    )
    if isinstance(kind, Central):
        out += "\n" + depth_prop(20)
    out += "\n" + kind.controls() + "\n" + connections(kind, BOX_POINTS) + "\n"
    side = fill_formula(("SHADE", 35))
    out += (
        f"[Part Side]\n\n[Shape]\nFillForegnd = {side}\nFillBkgnd = {side}\nRounding = 0 mm\n\n"
        "# die Hülle als eine Fläche: Tangente, der ferne Bogen der hinteren Ellipse, Tangente, zurück durch die\n"
        "# Vorderseite (die sie verdeckt); ein Abschnitt, weil Visio Abschnitte nach der Gerade-Ungerade-Regel füllt\n"
        "[Geometry]\nNoShow = Sheet.1!User.HIDE\n"
        "MoveTo  X = Sheet.1!User.T1X; Y = Sheet.1!User.T1Y\nLineTo  X = Sheet.1!User.U1X; Y = Sheet.1!User.U1Y\n"
        "EllipticalArcTo  X = Sheet.1!User.U2X; Y = Sheet.1!User.U2Y; A = Sheet.1!User.BX+Sheet.1!User.BR*COS(Sheet.1!User.TH);"
        " B = Sheet.1!User.BY+Sheet.1!User.BR*SIN(Sheet.1!User.TH)/Sheet.1!User.Q; C = 0 deg; D = Sheet.1!User.Q\n"
        "LineTo  X = Sheet.1!User.T2X; Y = Sheet.1!User.T2Y\n"
        "LineTo  X = Sheet.1!User.T1X; Y = Sheet.1!User.T1Y\n\n"
        "[Part Front]\n\n[Shape]\nFillForegnd = Sheet.1!FillForegnd\nFillBkgnd = Sheet.1!FillBkgnd\nRounding = 0 mm\n\n"
        "[Geometry]\nEllipse  X = Sheet.1!User.CX; Y = Sheet.1!User.CY; A = Sheet.1!User.CX+Sheet.1!User.RX; B = Sheet.1!User.CY;"
        " C = Sheet.1!User.CX; D = Sheet.1!User.CY+Sheet.1!User.RY\n"
    )
    return out


# ---------------------------------------------------------------- tables

def kw(de, en, es, it, fr):
    return T(de, en, es, it, fr)


ARROW_NAMES = {
    0: (T("Pfeil nach rechts", "Arrow right", "Flecha a la derecha", "Freccia a destra", "Flèche vers la droite"), "right",
        T("rechts", "right", "derecha", "destra", "droite")),
    1: (T("Pfeil nach oben", "Arrow up", "Flecha hacia arriba", "Freccia in alto", "Flèche vers le haut"), "up",
        T("oben", "up", "arriba", "alto", "haut")),
    2: (T("Pfeil nach links", "Arrow left", "Flecha a la izquierda", "Freccia a sinistra", "Flèche vers la gauche"), "left",
        T("links", "left", "izquierda", "sinistra", "gauche")),
    3: (T("Pfeil nach unten", "Arrow down", "Flecha hacia abajo", "Freccia in basso", "Flèche vers le bas"), "down",
        T("unten", "down", "abajo", "basso", "bas")),
}

OPEN = T(", offen", ", open", ", abierta", ", aperta", ", ouverte")


def three_d(names, kind_word=True):
    """the names with "3D-" (blocks_3d) or "perspektivisch" (blocks_perspective) are in the tables"""
    return names


def specs_3d():
    k = Oblique()
    S = []
    S.append(("square_block", ("Square block", T("Quadratischer Block", "Square block", "Bloque cuadrado", "Blocco quadrato", "Bloc carré"),
              T("Quadratischer Block mit Tiefe. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                "Square block with depth. Drag the yellow control handle to change the depth and its direction.",
                "Bloque cuadrado con profundidad. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                "Blocco quadrato con profondità. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                "Bloc carré avec profondeur. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
              kw("Block, Quader, Würfel, 3D, Tiefe, quadratisch", "block, cuboid, cube, 3-D, depth, square", "bloque, prisma, cubo, 3D, profundidad, cuadrado",
                 "blocco, parallelepipedo, cubo, 3D, profondità, quadrato", "bloc, pavé, cube, 3D, profondeur, carré"),
              "Quadratischer Block (SH-001, JD37): Quader mit Vorderseite und den Seiten, die der Tiefenvektor zeigt.",
              (30, 30, 1.25, 1.25), [RECT], [0, 1, 2, 3], set(), BOX_POINTS, {})))
    S.append(("horizontal_bar", ("Horizontal bar", T("Horizontaler Balken", "Horizontal bar", "Barra horizontal", "Barra orizzontale", "Barre horizontale"),
              T("Waagrechter Balken mit Tiefe. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                "Horizontal bar with depth. Drag the yellow control handle to change the depth and its direction.",
                "Barra horizontal con profundidad. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                "Barra orizzontale con profondità. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                "Barre horizontale avec profondeur. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
              kw("Balken, waagrecht, 3D, Tiefe, Leiste", "bar, horizontal, 3-D, depth, strip", "barra, horizontal, 3D, profundidad, franja",
                 "barra, orizzontale, 3D, profondità, striscia", "barre, horizontale, 3D, profondeur, bande"),
              "Horizontaler Balken (SH-001, JD37): flacher, langer Quader.",
              (60, 15, 2.5, 0.625), [RECT], [0, 1, 2, 3], set(), BOX_POINTS, {})))
    S.append(("vertical_bar", ("Vertical bar", T("Vertikaler Balken", "Vertical bar", "Barra vertical", "Barra verticale", "Barre verticale"),
              T("Senkrechter Balken mit Tiefe. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                "Vertical bar with depth. Drag the yellow control handle to change the depth and its direction.",
                "Barra vertical con profundidad. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                "Barra verticale con profondità. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                "Barre verticale avec profondeur. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
              kw("Balken, senkrecht, 3D, Tiefe, Säule", "bar, vertical, 3-D, depth, column", "barra, vertical, 3D, profundidad, columna",
                 "barra, verticale, 3D, profondità, colonna", "barre, verticale, 3D, profondeur, colonne"),
              "Vertikaler Balken (SH-001, JD37): schmaler, hoher Quader.",
              (15, 60, 0.625, 2.5), [RECT], [0, 1, 2, 3], set(), BOX_POINTS, {})))
    for o in (2, 0, 1, 3):
        n, word, dirw = ARROW_NAMES[o]
        poly = turn(arrow_right(), o)
        size = (40, 25, 1.5, 1) if o % 2 == 0 else (25, 40, 1, 1.5)
        S.append((f"arrow_{word}", (f"Arrow {word}", n,
                  T(f"Dicker 3D-Pfeil nach {dirw['de']}. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                    f"Thick 3-D arrow pointing {dirw['en']}. Drag the yellow control handle to change the depth and its direction.",
                    f"Flecha 3D gruesa hacia {dirw['es'].replace('derecha', 'la derecha').replace('izquierda', 'la izquierda')}. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                    f"Freccia 3D spessa verso {dirw['it'].replace('destra', 'destra').replace('alto', 'l’alto').replace('basso', 'il basso')}. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                    f"Flèche 3D épaisse vers {dirw['fr'].replace('droite', 'la droite').replace('gauche', 'la gauche').replace('haut', 'le haut').replace('bas', 'le bas')}. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
                  kw(f"Pfeil, 3D, {dirw['de']}, Richtung, Blockpfeil", f"arrow, 3-D, {dirw['en']}, direction, block arrow", f"flecha, 3D, {dirw['es']}, dirección",
                     f"freccia, 3D, {dirw['it']}, direzione", f"flèche, 3D, {dirw['fr']}, direction"),
                  f"{n['de']} (SH-001, JD37): Blockpfeil mit Tiefe; Schaft vor der Spitze, das Schaftende zuletzt gezeichnet.",
                  size, [poly], ARROW_ORDER, set(), arrow_points(o), {})))
    for o, word, nm in ((0, "left_right", T("Pfeil n. links/rechts", "Arrow left/right", "Flecha izquierda/derecha", "Freccia sinistra/destra", "Flèche gauche/droite")),
                        (1, "up_down", T("Pfeil n. oben/unten", "Arrow up/down", "Flecha arriba/abajo", "Freccia su/giù", "Flèche haut/bas"))):
        poly = turn(double_h(), o)
        size = (50, 25, 2, 1) if o == 0 else (25, 50, 1, 2)
        S.append((f"double_arrow_{word}", (f"Double arrow {word.replace('_', '/')}", nm,
                  T("3D-Doppelpfeil mit Tiefe. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                    "3-D double arrow with depth. Drag the yellow control handle to change the depth and its direction.",
                    "Flecha doble 3D con profundidad. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                    "Freccia doppia 3D con profondità. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                    "Double flèche 3D avec profondeur. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
                  kw("Doppelpfeil, 3D, beide Richtungen, Austausch", "double arrow, 3-D, both ways, exchange", "flecha doble, 3D, ambos sentidos, intercambio",
                     "freccia doppia, 3D, due direzioni, scambio", "double flèche, 3D, deux sens, échange"),
                  f"{nm['de']} (SH-001, JD37): Doppelpfeil mit Tiefe.",
                  size, [poly], DOUBLE_ORDER, set(), arrow_points(o) + [], {})))
    for o, word, nm in ((1, "up", T("Pfeil n. oben, offen", "Arrow up, open", "Flecha hacia arriba, abierta", "Freccia in alto, aperta", "Flèche vers le haut, ouverte")),
                        (3, "down", T("Pfeil n. unten, offen", "Arrow down, open", "Flecha hacia abajo, abierta", "Freccia in basso, aperta", "Flèche vers le bas, ouverte")),
                        (2, "left", T("Pfeil n. links, offen", "Arrow left, open", "Flecha a la izquierda, abierta", "Freccia a sinistra, aperta", "Flèche vers la gauche, ouverte")),
                        (0, "right", T("Pfeil n. rechts, offen", "Arrow right, open", "Flecha a la derecha, abierta", "Freccia a destra, aperta", "Flèche vers la droite, ouverte"))):
        poly = turn(arrow_right(), o)
        size = (40, 25, 1.5, 1) if o % 2 == 0 else (25, 40, 1, 1.5)
        S.append((f"arrow_{word}_open", (f"Arrow {word}, open", nm,
                  T("3D-Pfeil ohne Endfläche am Schaft, zum Aneinandersetzen an einen Block. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                    "3-D arrow without an end face at the shaft, to butt against a block. Drag the yellow control handle to change the depth and its direction.",
                    "Flecha 3D sin cara final en el cuerpo, para unirla a un bloque. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                    "Freccia 3D senza faccia finale sul corpo, da accostare a un blocco. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                    "Flèche 3D sans face d'extrémité au corps, à accoler à un bloc. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
                  kw("Pfeil, 3D, offen, anschließen, Verbindung", "arrow, 3-D, open, join, connection", "flecha, 3D, abierta, unir, conexión",
                     "freccia, 3D, aperta, unire, collegamento", "flèche, 3D, ouverte, joindre, liaison"),
                  f"{nm['de']} (SH-001, JD37): wie der Pfeil, aber ohne Fläche am Schaftende.",
                  size, [poly], ARROW_ORDER, {6}, arrow_points(o)[1:], {})))
    for o in range(4):
        nm = T(f"90-Grad {o + 1}", f"90 degree {o + 1}", f"90 grados {o + 1}", f"90 gradi {o + 1}", f"90 degrés {o + 1}")
        S.append((f"elbow_{o + 1}", (f"90 degree {o + 1}", nm,
                  T("Winkelstück mit Tiefe für Ecken in Blockgrafiken. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                    "Elbow with depth for corners in block graphics. Drag the yellow control handle to change the depth and its direction.",
                    "Codo con profundidad para esquinas en gráficos de bloques. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                    "Angolare con profondità per gli angoli nei grafici a blocchi. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                    "Coude avec profondeur pour les angles des graphiques en blocs. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
                  kw("Winkel, Ecke, 90 Grad, 3D, Knick", "elbow, corner, 90 degrees, 3-D, bend", "codo, esquina, 90 grados, 3D",
                     "angolare, angolo, 90 gradi, 3D", "coude, angle, 90 degrés, 3D"),
                  f"90-Grad {o + 1} (SH-001, JD37): L-förmiges Winkelstück, Ausrichtung {o + 1} von 4.",
                  (35, 35, 1.5, 1.5), [turn(elbow(), o)], [0, 1, 2, 3, 4, 5], set(), BOX_POINTS, {})))
    outer, inner = frame()
    S.append(("frame", ("Frame", T("Rahmen", "Frame", "Marco", "Cornice", "Cadre"),
              T("Rahmen mit Öffnung und Tiefe. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                "Frame with an opening and depth. Drag the yellow control handle to change the depth and its direction.",
                "Marco con abertura y profundidad. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                "Cornice con apertura e profondità. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                "Cadre avec ouverture et profondeur. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
              kw("Rahmen, Öffnung, 3D, Fenster, Tiefe", "frame, opening, 3-D, window, depth", "marco, abertura, 3D, ventana, profundidad",
                 "cornice, apertura, 3D, finestra, profondità", "cadre, ouverture, 3D, fenêtre, profondeur"),
              "Rahmen (SH-001, JD37): Quader mit Öffnung; die Innenflächen vor den Außenflächen gezeichnet.",
              (40, 30, 1.5, 1.25), [outer, inner], [4, 5, 6, 7, 0, 1, 2, 3], set(), BOX_POINTS, {})))
    return k, S


# ---------------------------------------------------------------- perspective: hole, wireframes, 1-D arrows, the point

def persp_head(kind, nameu, names, prompts, keywords, comment, size, rings, conn, one_d=None, depth=20, vp=None):
    out = master_head(nameu, names, prompts, keywords, comment) + "\n[Shape]\n"
    if one_d:
        out += one_d
    else:
        out += size_lines(*size) + text_block(kind, rings)
    out += "\n[User]\n" + kind.user(True) + points_user(kind, [p for r in rings for p in r])
    out += "\n" + depth_prop(depth) + "\n" + kind.controls(vp) + "\n"
    if conn:
        out += connections(kind, conn) + "\n"
    return out


def hole_master(kind, spec):
    """a hole: the opening is the box; inside it the walls on the far side and the bottom, clipped to
    the opening (a wall shows when the vanishing point lies on the inner side of its edge)"""
    nameu, names, prompts, keywords, comment, size = spec
    rings = numbered([RECT])
    r = rings[0]
    out = persp_head(kind, nameu, names, prompts, keywords, comment, size, rings, BOX_POINTS, depth=12)
    clip = lambda i, a: (f"MIN(MAX(Sheet.1!User.B{i}X,0),Sheet.1!Width)" if a == "X" else f"MIN(MAX(Sheet.1!User.B{i}Y,0),Sheet.1!Height)")
    bottom = fill_formula(("SHADE", 60))
    out += f"[Part Bottom]\n\n[Shape]\nFillForegnd = {bottom}\nFillBkgnd = {bottom}\nRounding = 0 mm\n\n[Geometry]\n"
    out += f"MoveTo  X = {clip(0, 'X')}; Y = {clip(0, 'Y')}\n"
    for p in r[1:] + r[:1]:
        out += f"LineTo  X = {clip(p[2], 'X')}; Y = {clip(p[2], 'Y')}\n"
    out += "\n"
    for k, (p, q) in enumerate(edges(r)):
        nx, ny = normal(p, q, size[0], size[1])
        look = fill_formula(tone(-nx, -ny))
        hide = kind.visible(p, q).replace("<=0", ">=0")
        i, j = p[2], q[2]
        out += (f"[Part Wall{k + 1}]\n\n[Shape]\nFillForegnd = {look}\nFillBkgnd = {look}\nRounding = 0 mm\n\n[Geometry]\nNoShow = {hide}\n"
                f"MoveTo  X = Sheet.1!User.P{i}X; Y = Sheet.1!User.P{i}Y\nLineTo  X = Sheet.1!User.P{j}X; Y = Sheet.1!User.P{j}Y\n"
                f"LineTo  X = {clip(j, 'X')}; Y = {clip(j, 'Y')}\nLineTo  X = {clip(i, 'X')}; Y = {clip(i, 'Y')}\n"
                f"LineTo  X = Sheet.1!User.P{i}X; Y = Sheet.1!User.P{i}Y\n\n")
    out += ("[Part Opening]\n\n[Shape]\nRounding = 0 mm\n\n[Geometry]\nNoFill = TRUE\n"
            "MoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = 0; Y = Height\nLineTo  X = 0; Y = 0\n")
    return out


LINE_PART = ("style: Connector\n\n[Shape]\nQuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 100\n"
             "BeginArrow = 0\nEndArrow = 0\nRounding = 0 mm\n")


def wireframe_master(kind, spec, dashed):
    """a block of edges only; `dashed`: the hidden edges dashed (a part of their own), else all drawn"""
    nameu, names, prompts, keywords, comment, size = spec
    rings = numbered([RECT])
    r = rings[0]
    out = persp_head(kind, nameu, names, prompts, keywords, comment, size, rings, BOX_POINTS)
    es = edges(r)
    hide = [kind.visible(p, q) for p, q in es]

    def seg(a, b, cond):
        return (f"[Geometry]\nNoFill = TRUE\n" + (f"NoShow = {cond}\n" if cond else "")
                + f"MoveTo  X = {a[0]}; Y = {a[1]}\nLineTo  X = {b[0]}; Y = {b[1]}\n\n")

    P = lambda i: (f"Sheet.1!User.P{i}X", f"Sheet.1!User.P{i}Y")
    B = lambda i: (f"Sheet.1!User.B{i}X", f"Sheet.1!User.B{i}Y")
    n = len(r)
    solid, broken = "", ""
    for k, (p, q) in enumerate(es):
        # the front edge, always drawn
        solid += seg(P(p[2]), P(q[2]), None)
    for k, (p, q) in enumerate(es):
        # the back edge of face k: drawn when the face shows
        solid += seg(B(p[2]), B(q[2]), hide[k] if dashed else None)
        if dashed:
            broken += seg(B(p[2]), B(q[2]), f"NOT({hide[k]})")
    for k in range(n):
        # the edge from front corner k back: drawn when a face next to it shows
        cond = f"AND({hide[k - 1]},{hide[k]})"
        solid += seg(P(r[k][2]), B(r[k][2]), cond if dashed else None)
        if dashed:
            broken += seg(P(r[k][2]), B(r[k][2]), f"NOT({cond})")
    out += "[Part Edges]\n" + LINE_PART + "\n" + solid
    if dashed:
        out += "[Part Hidden]\n" + LINE_PART + "LinePattern = 2\n\n" + broken
    return out


def arrow_1d_master(kind, spec, vertical):
    """a 1-D double arrow with depth toward the vanishing point: its ends glue between blocks"""
    nameu, names, prompts, keywords, comment = spec
    rings = numbered([double_h()])
    if vertical:
        ends = "BeginX = 5 mm\nBeginY = 0 mm\nEndX = 5 mm\nEndY = 50 mm\nBeginX.us = 0.2 in\nBeginY.us = 0 in\nEndX.us = 0.2 in\nEndY.us = 2 in\n"
    else:
        ends = "BeginX = 0 mm\nBeginY = 5 mm\nEndX = 50 mm\nEndY = 5 mm\nBeginX.us = 0 in\nBeginY.us = 0.2 in\nEndX.us = 2 in\nEndY.us = 0.2 in\n"
    # a 1-D shape draws with the connector lists unless QuickStyleType says otherwise (stencils/README)
    ends += "Height = 10 mm\nHeight.us = 0.4 in\nQuickStyleType = 2\n"
    # the vanishing point up and to the right on the page: the shape's frame turns with its line
    if vertical:
        vp = ("VanishingPoint:  X = Width*0.5+45 mm; Y = Height*0.5-35 mm\n        X.us = Width*0.5+1.75 in\n        Y.us = Height*0.5-1.375 in\n")
    else:
        vp = ("VanishingPoint:  X = Width*0.5+35 mm; Y = Height*0.5+45 mm\n        X.us = Width*0.5+1.375 in\n        Y.us = Height*0.5+1.75 in\n")
    out = persp_head(kind, nameu, names, prompts, keywords, comment, None, rings, None, one_d=ends, depth=10, vp=vp)
    return out + body(kind, rings, DOUBLE_ORDER, set(), 50, 10)


VP_MASTER = GEN + """# Fluchtpunkt (SH-005, JD37): der gemeinsame Punkt der perspektivischen Blöcke.  Ihr Steuerpunkt
# „Fluchtpunkt“ klebt an seinem Verbindungspunkt (LOC(PNT(…)) in Controls.VanishingPoint): wird er
# verschoben, folgen alle Blöcke, die an ihm kleben.  Nur Linien (Connector, Schnellformat 3), damit er
# auch in Designs ohne Shape-Linien sichtbar ist; er wird nicht gedruckt.
master: Vanishing point
name.de: Fluchtpunkt
name.en: Vanishing point
name.es: Punto de fuga
name.it: Punto di fuga
name.fr: Point de fuite
prompt.de: Gemeinsamer Fluchtpunkt der perspektivischen Blöcke. Kleben Sie ihren Fluchtpunkt-Steuerpunkt hierher; verschieben Sie ihn, ändert sich die Perspektive aller.
prompt.en: Common vanishing point of the perspective blocks. Glue their vanishing point handles here; moving it changes the perspective of all of them.
prompt.es: Punto de fuga común de los bloques en perspectiva. Pegue aquí sus controladores de punto de fuga; al moverlo cambia la perspectiva de todos.
prompt.it: Punto di fuga comune dei blocchi prospettici. Incolla qui le loro maniglie del punto di fuga; spostandolo cambia la prospettiva di tutti.
prompt.fr: Point de fuite commun des blocs en perspective. Collez-y leurs poignées de point de fuite ; le déplacer change la perspective de tous.
keywords.de: Fluchtpunkt, Perspektive, Zentralperspektive, Horizont, Blöcke
keywords.en: vanishing point, perspective, one-point perspective, horizon, blocks
keywords.es: punto de fuga, perspectiva, perspectiva central, horizonte, bloques
keywords.it: punto di fuga, prospettiva, prospettiva centrale, orizzonte, blocchi
keywords.fr: point de fuite, perspective, perspective centrale, horizon, blocs
style: Connector

[Shape]
Width = 10 mm
Width.us = 0.4 in
Height = 10 mm
Height.us = 0.4 in
QuickStyleType = 3
QuickStyleLineMatrix = 2
QuickStyleLineColor = 100
BeginArrow = 0
EndArrow = 0
NonPrinting = TRUE

[Connection]
Row  X = Width*0.5; Y = Height*0.5; DirX = 0; DirY = 0; Type = 0

[Geometry]
NoFill = TRUE
Ellipse  X = Width*0.5; Y = Height*0.5; A = Width*0.8; B = Height*0.5; C = Width*0.5; D = Height*0.8

[Geometry]
NoFill = TRUE
MoveTo  X = 0; Y = Height*0.5
LineTo  X = Width; Y = Height*0.5
MoveTo  X = Width*0.5; Y = 0
LineTo  X = Width*0.5; Y = Height
"""


def persp_prompt(what_de, what_en, what_es, what_it, what_fr):
    return T(f"{what_de} in Zentralperspektive. Den Fluchtpunkt und die Tiefe ändern Sie mit den gelben Steuerpunkten; an ein Fluchtpunkt-Shape geklebt, folgt er ihm.",
             f"{what_en} in one-point perspective. Drag the yellow control handles to change the vanishing point and the depth; glued to a vanishing point shape, it follows that shape.",
             f"{what_es} en perspectiva central. Arrastre los controladores amarillos para cambiar el punto de fuga y la profundidad; pegado a una forma de punto de fuga, la sigue.",
             f"{what_it} in prospettiva centrale. Trascina le maniglie gialle per cambiare il punto di fuga e la profondità; incollato a una forma punto di fuga, la segue.",
             f"{what_fr} en perspective centrale. Faites glisser les poignées jaunes pour modifier le point de fuite et la profondeur ; collé à une forme point de fuite, il la suit.")


PKW = kw("Perspektive, Fluchtpunkt, 3D, Tiefe", "perspective, vanishing point, 3-D, depth", "perspectiva, punto de fuga, 3D, profundidad",
         "prospettiva, punto di fuga, 3D, profondità", "perspective, point de fuite, 3D, profondeur")


def addkw(extra):
    return {l: f"{extra[l]}, {PKW[l]}" for l in LANGS}


def specs_persp():
    k = Central()
    S = []
    S.append(("block", ("Block", T("Block", "Block", "Bloque", "Blocco", "Bloc"), persp_prompt("Quader", "Block", "Bloque", "Blocco", "Bloc"),
              addkw(kw("Block, Quader", "block, cuboid", "bloque, prisma", "blocco, parallelepipedo", "bloc, pavé")),
              "Block (SH-005, JD37): Quader, die Tiefe zeigt zum Fluchtpunkt; sichtbar sind die Seiten, auf deren Außenseite er liegt.",
              (40, 25, 1.5, 1), [RECT], [0, 1, 2, 3], set(), BOX_POINTS, {})))
    S.append(("circle", ("cylinder", ("Circle", T("Kreis", "Circle", "Círculo", "Cerchio", "Cercle"), persp_prompt("Zylinder", "Cylinder", "Cilindro", "Cilindro", "Cylindre"),
                                      addkw(kw("Kreis, Zylinder, rund", "circle, cylinder, round", "círculo, cilindro, redondo", "cerchio, cilindro, rotondo", "cercle, cylindre, rond")),
                                      "Kreis (SH-005, JD37): Zylinder; die hintere Ellipse zum Fluchtpunkt hin verkleinert, dazwischen die Hülle.",
                                      (30, 30, 1.25, 1.25)))))
    for o in (2, 0, 1, 3):
        n, word, dirw = ARROW_NAMES[o]
        size = (40, 25, 1.5, 1) if o % 2 == 0 else (25, 40, 1, 1.5)
        S.append((f"arrow_{word}", (f"Arrow {word}", n, persp_prompt(f"Pfeil nach {dirw['de']}", f"Arrow pointing {dirw['en']}", "Flecha", "Freccia", "Flèche"),
                  addkw(kw(f"Pfeil, {dirw['de']}", f"arrow, {dirw['en']}", f"flecha, {dirw['es']}", f"freccia, {dirw['it']}", f"flèche, {dirw['fr']}")),
                  f"{n['de']} (SH-005, JD37): Blockpfeil in Zentralperspektive.", size, [turn(arrow_right(), o)], ARROW_ORDER, set(), arrow_points(o), {})))
    for o, word, nm in ((0, "left_right", T("Pfeil n. links/rechts", "Arrow left/right", "Flecha izquierda/derecha", "Freccia sinistra/destra", "Flèche gauche/droite")),
                        (1, "up_down", T("Pfeil n. oben/unten", "Arrow up/down", "Flecha arriba/abajo", "Freccia su/giù", "Flèche haut/bas"))):
        size = (50, 25, 2, 1) if o == 0 else (25, 50, 1, 2)
        S.append((f"double_arrow_{word}", (f"Double arrow {word.replace('_', '/')}", nm, persp_prompt("Doppelpfeil", "Double arrow", "Flecha doble", "Freccia doppia", "Double flèche"),
                  addkw(kw("Doppelpfeil, beide Richtungen", "double arrow, both ways", "flecha doble, ambos sentidos", "freccia doppia, due direzioni", "double flèche, deux sens")),
                  f"{nm['de']} (SH-005, JD37): Doppelpfeil in Zentralperspektive.", size, [turn(double_h(), o)], DOUBLE_ORDER, set(), arrow_points(o), {})))
    S.append(("hole", ("hole", ("Hole", T("Loch", "Hole", "Agujero", "Foro", "Trou"),
                                persp_prompt("Vertiefung (Loch)", "Recess (hole)", "Hueco (agujero)", "Incavo (foro)", "Creux (trou)"),
                                addkw(kw("Loch, Vertiefung, Öffnung, innen", "hole, recess, opening, inside", "agujero, hueco, abertura, interior", "foro, incavo, apertura, interno", "trou, creux, ouverture, intérieur")),
                                "Loch (SH-005, JD37): eine Öffnung, in der die fernen Innenwände und der Boden zum Fluchtpunkt hin liegen, auf die Öffnung beschnitten.",
                                (30, 20, 1.25, 0.75)))))
    S.append(("flat_block", ("Flat block", T("Flacher Block", "Flat block", "Bloque plano", "Blocco piatto", "Bloc plat"),
              persp_prompt("Flache Platte", "Flat plate", "Placa plana", "Lastra piatta", "Plaque plate"),
              addkw(kw("Platte, flach, Ebene, Boden", "plate, flat, layer, floor", "placa, plana, capa, suelo", "lastra, piatta, livello, pavimento", "plaque, plate, couche, sol")),
              "Flacher Block (SH-005, JD37): eine flache Platte; Tiefe 15 % (eine Ebene, auf der Blöcke stehen).",
              (50, 6, 2, 0.25), [RECT], [0, 1, 2, 3], set(), BOX_POINTS, {"depth": 15})))
    S.append(("arrow_1d_up_down", ("arrow1d", ("1-D arrow up/down", T("1D-Pfeil nach oben/unten", "1-D arrow up/down", "Flecha 1D arriba/abajo", "Freccia 1D su/giù", "Flèche 1D haut/bas"),
                                               persp_prompt("Verbindungspfeil zwischen Blöcken", "Connecting arrow between blocks", "Flecha de unión entre bloques", "Freccia di collegamento tra blocchi", "Flèche de liaison entre blocs"),
                                               addkw(kw("Verbindungspfeil, senkrecht, 1D", "connecting arrow, vertical, 1-D", "flecha de unión, vertical, 1D", "freccia di collegamento, verticale, 1D", "flèche de liaison, verticale, 1D")),
                                               "1D-Pfeil nach oben/unten (SH-005, JD37): Doppelpfeil als 1D-Shape, die Enden kleben zwischen Blöcken."), True)))
    S.append(("arrow_1d_left_right", ("arrow1d", ("1-D arrow left/right", T("1D-Pfeil links/rechts", "1-D arrow left/right", "Flecha 1D izquierda/derecha", "Freccia 1D sinistra/destra", "Flèche 1D gauche/droite"),
                                                  persp_prompt("Verbindungspfeil zwischen Blöcken", "Connecting arrow between blocks", "Flecha de unión entre bloques", "Freccia di collegamento tra blocchi", "Flèche de liaison entre blocs"),
                                                  addkw(kw("Verbindungspfeil, waagrecht, 1D", "connecting arrow, horizontal, 1-D", "flecha de unión, horizontal, 1D", "freccia di collegamento, orizzontale, 1D", "flèche de liaison, horizontale, 1D")),
                                                  "1D-Pfeil links/rechts (SH-005, JD37): Doppelpfeil als 1D-Shape, die Enden kleben zwischen Blöcken."), False)))
    for o in range(4):
        nm = T(f"90-Grad {o + 1}", f"90 degree {o + 1}", f"90 grados {o + 1}", f"90 gradi {o + 1}", f"90 degrés {o + 1}")
        S.append((f"elbow_{o + 1}", (f"90 degree {o + 1}", nm, persp_prompt("Winkelstück", "Elbow", "Codo", "Angolare", "Coude"),
                  addkw(kw("Winkel, Ecke, 90 Grad", "elbow, corner, 90 degrees", "codo, esquina, 90 grados", "angolare, angolo, 90 gradi", "coude, angle, 90 degrés")),
                  f"90-Grad {o + 1} (SH-005, JD37): L-förmiges Winkelstück in Zentralperspektive, Ausrichtung {o + 1} von 4.",
                  (35, 35, 1.5, 1.5), [turn(elbow(), o)], [0, 1, 2, 3, 4, 5], set(), BOX_POINTS, {})))
    for n, dashed in ((1, False), (2, True)):
        what = "alle Kanten durchgezogen" if not dashed else "verdeckte Kanten gestrichelt"
        S.append((f"wireframe_{n}", ("wire", ((f"Wireframe block {n}", T(f"Drahtmodell Block {n}", f"Wireframe block {n}", f"Bloque de alambre {n}", f"Blocco a fil di ferro {n}", f"Bloc filaire {n}"),
                                                persp_prompt("Quader nur aus Kanten", "Block of edges only", "Bloque solo de aristas", "Blocco di soli spigoli", "Bloc fait d'arêtes"),
                                                addkw(kw("Drahtmodell, Kanten, Gitter", "wireframe, edges, wire", "alambre, aristas, malla", "fil di ferro, spigoli, griglia", "filaire, arêtes, fil de fer")),
                                                f"Drahtmodell Block {n} (SH-005, JD37): Quader nur aus Kanten, {what}.", (40, 25, 1.5, 1)), dashed))))
    S.append(("vanishing_point", ("vp", None)))
    return k, S


def write_folder(folder, kind, specs, stencil):
    os.makedirs(os.path.join(HERE, folder), exist_ok=True)
    names = []
    for file, spec in specs:
        tag = spec[0]
        if tag == "cylinder":
            text = cylinder_master(kind, spec[1])
        elif tag == "hole":
            text = hole_master(kind, spec[1])
        elif tag == "arrow1d":
            text = arrow_1d_master(kind, spec[1], spec[2])
        elif tag == "wire":
            text = wireframe_master(kind, spec[1][0], spec[1][1])
        elif tag == "vp":
            text = VP_MASTER
        else:
            text = polygon_master(kind, spec)
        with open(os.path.join(HERE, folder, file + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        names.append(file)
    out = GEN + f"# {stencil['comment']}\n" + f"stencil: {stencil['nameu']}\nfile: {folder}\n" + tr(stencil["name"], "name")
    out += f"category: general\nmasters: {', '.join(names)}\nquick: {stencil['quick']}\n"
    with open(os.path.join(HERE, folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(out)
    for name in os.listdir(os.path.join(HERE, folder)):
        if name.endswith(".master") and name[:-7] not in names:
            os.remove(os.path.join(HERE, folder, name))
    print(f"{folder}: {len(names)}")


def main():
    k, specs = specs_3d()
    cyl = ("cylinder", ("Circle", T("Kreis", "Circle", "Círculo", "Cerchio", "Cercle"),
                        T("Runde Scheibe mit Tiefe. Tiefe und Richtung ändern Sie mit dem gelben Steuerpunkt.",
                          "Round disc with depth. Drag the yellow control handle to change the depth and its direction.",
                          "Disco redondo con profundidad. Arrastre el controlador amarillo para cambiar la profundidad y su dirección.",
                          "Disco rotondo con profondità. Trascina la maniglia gialla per cambiare la profondità e la sua direzione.",
                          "Disque rond avec profondeur. Faites glisser la poignée jaune pour modifier la profondeur et sa direction."),
                        kw("Kreis, Scheibe, Zylinder, 3D, Tiefe, rund", "circle, disc, cylinder, 3-D, depth, round", "círculo, disco, cilindro, 3D, profundidad",
                           "cerchio, disco, cilindro, 3D, profondità", "cercle, disque, cylindre, 3D, profondeur"),
                        "Kreis (SH-001, JD37): Zylinderscheibe; zwischen vorderer und hinterer Ellipse die Hülle aus den Tangenten.",
                        (30, 30, 1.25, 1.25)))
    specs.insert(1, ("circle", cyl))
    write_folder("blocks_3d", k, specs, dict(
        nameu="3-D Blocks", quick=4,
        name=T("3D-Blöcke", "3-D Blocks", "Bloques 3D", "Blocchi 3D", "Blocs 3D"),
        comment="3D-Blöcke (SH-001, JD37): Körper mit Tiefe, Tiefe und Richtung am gelben Steuerpunkt, Flächen in Tönen der Füllung."))
    k, specs = specs_persp()
    write_folder("blocks_perspective", k, specs, dict(
        nameu="Perspective Blocks", quick=4,
        name=T("Perspektivische Blöcke", "Perspective Blocks", "Bloques en perspectiva", "Blocchi prospettici", "Blocs en perspective"),
        comment="Perspektivische Blöcke (SH-005, JD37): Körper in Zentralperspektive; ihr Fluchtpunkt klebt am Fluchtpunkt-Shape, das alle steuert."))


if __name__ == "__main__":
    main()
