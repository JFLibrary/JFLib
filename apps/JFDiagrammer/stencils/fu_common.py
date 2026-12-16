#!/usr/bin/env python3
# fu_common.py -- (JD46) shared helpers of the furnishing stencils (make_furnishing.py and its modules
# fu_*.py).  Not a generator itself.
#
# The look is the P2 furniture's (make_furniture.py, JD31): top views in real size on master pages at
# 1:50, one outline per surface with straight edges, arcs only where the thing is round, surfaces side
# by side with a joint of 1 mm on paper between them (User.J), fill, line and text from the design
# (Normal).  The front (where one stands or sits) points down (-y).
#
# Sizes as shape data (JD46): a piece whose size one chooses (cabinets, appliances, devices,
# workstations) has Prop.Width and Prop.Depth, lengths with a unit like the walls' Prop.Thickness
# (Format "0 u"), and Width = SETATREF(Prop.Width,SETATREFEVAL(SETATREFEXPR()+0 mm)), Height likewise from
# Prop.Depth (sized(): the "+0 mm" keeps the unit of what Visio writes back): typing a size into
# the shape data resizes the shape, dragging a handle writes the new size into the shape data.  Round
# things have Prop.Diameter for both.  A piece whose size is fixed by what it is (people, plants, a
# mouse) keeps constant Width and Height.
#
# Geometry is written in mm on the nominal size and turned into fractions of Width and Height, so a
# piece stretches with its box; a coordinate may be (mm, joints) to move it by joints (User.J), as in
# make_furniture.py.

import math

import plans_common as pc
from plans_common import Master, q, n, moveto, lineto, earcto, ellipse, W, H, LANGS
import make_furniture as fur
from make_furniture import kw

pc.TAG = "JD46"
GEN = "make_furnishing.py"

J = fur.J
J_US = fur.J_US

SIZE = {
    "Width": {"label": kw("Breite", "Width", "Anchura", "Larghezza", "Largeur"),
              "prompt": kw("Breite (quer zur Vorderseite)", "Width (along the front)", "Anchura (a lo largo del frente)",
                           "Larghezza (lungo il fronte)", "Largeur (le long de la façade)")},
    "Depth": {"label": kw("Tiefe", "Depth", "Profundidad", "Profondità", "Profondeur"),
              "prompt": kw("Tiefe (von vorn nach hinten)", "Depth (from front to back)", "Profundidad (de delante hacia atrás)",
                           "Profondità (dal fronte al retro)", "Profondeur (de l'avant vers l'arrière)")},
    "Length": {"label": kw("Länge", "Length", "Longitud", "Lunghezza", "Longueur"),
               "prompt": kw("Länge", "Length", "Longitud", "Lunghezza", "Longueur")},
    "Thickness": {"label": kw("Dicke", "Thickness", "Espesor", "Spessore", "Épaisseur"),
                  "prompt": kw("Dicke", "Thickness", "Espesor", "Spessore", "Épaisseur")},
    "Diameter": {"label": kw("Durchmesser", "Diameter", "Diámetro", "Diametro", "Diamètre"),
                 "prompt": kw("Durchmesser", "Diameter", "Diámetro", "Diametro", "Diamètre")},
}


def sized(prop):
    """Width or Height from a length in the shape data, set back through it: SETATREF with "+0 mm" (US
    "+0 in") so that the value Visio writes keeps its unit -- a plain SETATREF(Prop.X) gets a bare number
    of inches when a program sets the result (Visio counter-check JD46: ResultIU 900 mm wrote 35.4331)"""
    return (f"SETATREF(Prop.{prop},SETATREFEVAL(SETATREFEXPR()+0 mm))", f"SETATREF(Prop.{prop},SETATREFEVAL(SETATREFEXPR()+0 in))")


class Piece(Master):
    """a furnishing master: real size at 1:50, geometry in mm on the nominal size (w x h)"""

    def __init__(self, file, name_u, names, prompts, keywords, comment, w, h, size=("Width", "Depth"), text=None, cap=0.08):
        super().__init__(file, name_u, names, prompts, keywords, comment=comment, scale="1:50", text=text)
        self.w, self.h = float(w), float(h)
        self.prop_rows = []
        # (JD46) the joint of the P2 furniture, at most a share of the smaller side: small things (a mouse,
        # a person) keep their surfaces on coarse scales
        self.user_rows = [("J", f"MIN({J},MIN(Width,Height)*{n(cap)})", f"MIN({J_US},MIN(Width,Height)*{n(cap)})",
                           f"Fuge zwischen Flächen, 1 mm auf dem Papier, höchstens {n(cap * 100)} % der kleineren Seite")]
        if size is None:
            self.cells(Width=(pc.mm(w), pc.inch(w / 25.4)), Height=(pc.mm(h), pc.inch(h / 25.4)))
        elif size == "Diameter":
            self.cells(Width=sized("Diameter"), Height=sized("Diameter"))
            self.size_prop("Diameter", w)
        else:
            a, b = size
            self.cells(Width=sized(a), Height=sized(b))
            self.size_prop(a, w)
            self.size_prop(b, h)

    def size_prop(self, name, v):
        p = SIZE[name]
        self.prop_rows.append({"name": name, "label": p["label"], "prompt": p["prompt"], "type": 2, "format": q("0 u"),
                               "format_us": q("0.# u"), "value": pc.mm(v), "value_us": pc.inch(v / 25.4)})

    # ---- coordinates: mm on the nominal box, or (mm, joints)
    def X(self, v):
        if isinstance(v, tuple):
            return fur._jo(W(round(v[0] / self.w, 5)), v[1])
        return W(round(v / self.w, 5))

    def Y(self, v):
        if isinstance(v, tuple):
            return fur._jo(H(round(v[0] / self.h, 5)), v[1])
        return H(round(v / self.h, 5))

    def P(self, x, y):
        return self.X(x), self.Y(y)

    # ---- figures (lists of geometry rows)
    def rect(self, x0, y0, x1, y1):
        return pc.rect(self.X(x0), self.Y(y0), self.X(x1), self.Y(y1))

    def poly(self, pts, close=True):
        return pc.poly([self.P(x, y) for x, y in pts], close)

    def ell(self, cx, cy, rx, ry=None, j=0):
        """an ellipse around (cx, cy) mm with radii rx, ry mm, shrunk by j joints"""
        ry = rx if ry is None else ry
        sx = f"Width*{n(rx / self.w)}"
        sy = f"Height*{n(ry / self.h)}"
        if j:
            t = "User.J" if abs(j) == 1 else f"User.J*{n(abs(j))}"
            o = "-" if j > 0 else "+"
            sx, sy = f"{sx}{o}{t}", f"{sy}{o}{t}"
        return [ellipse(self.X(cx), self.Y(cy), sx, sy)]

    def lines(self, segs):
        """open polylines (lists of points), each with its MoveTo"""
        rows = []
        for pts in segs:
            rows += self.poly(pts, close=False)
        return rows

    # ---- sections
    def area(self, rows, comment=None, **kw):
        """a surface (one figure, or several figures that form holes).  Three and more figures of
        lines alone get a section each (README: eine gefüllte Fläche, ein MoveTo, ein Abschnitt):
        Visio fills them as one polygon through all their start points, the sinks showed a white
        triangle (JD52 Visio check); the sections of a shape are filled together, the holes stay"""
        starts = [i for i, r in enumerate(rows) if r.startswith("MoveTo")]
        if kw.get("nofill") or len(starts) < 3 or not all(r.startswith(("MoveTo", "LineTo")) for r in rows):
            return self.geom(rows, comment=comment, **kw)
        for a, b in zip(starts, starts[1:] + [len(rows)]):
            self.geom(rows[a:b], comment=comment if a == 0 else None, **kw)
        return self

    def box(self, x0, y0, x1, y1, comment=None, **kw):
        return self.geom(self.rect(x0, y0, x1, y1), comment=comment, **kw)

    def render(self, gen):
        if not getattr(self, "_done", False):
            self._done = True
            # [User] and [Property] before the geometry (the order the P2 masters write)
            body = self.sections
            self.sections = []
            self.user(self.user_rows)
            if self.prop_rows:
                self.props(self.prop_rows)
            self.sections += body
        return super().render(gen)


def fronts(m, x0, x1, y0, y1, k, comment=None, skip=()):
    """k fronts (doors, drawers) side by side between x0 and x1 (mm), the strip from y0 to y1, a joint
    between them"""
    first = True
    for i in range(k):
        if i in skip:
            continue
        a = x0 + (x1 - x0) * i / k
        b = x0 + (x1 - x0) * (i + 1) / k
        xa = (a, .5) if i > 0 else a
        xb = (b, -.5) if i < k - 1 else b
        m.box(xa, y0, xb, y1, comment=comment if first else None)
        first = False


def label_text(abbr):
    """a short label on the piece in the five languages (appliances)"""
    return {l: abbr[l] for l in LANGS}


def deg(a):
    return a * math.pi / 180.0
