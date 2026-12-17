#!/usr/bin/env python3
# site_common.py -- (JD47) shared helpers of the outdoor stencils (make_site.py and its modules
# site_*.py).  Not a generator itself.
#
# The look is the P2 furniture's and JD46's (fu_common.py): top views in real size, one outline per
# surface with straight edges, arcs only where the thing is round (crowns of trees, wheels, ponds),
# surfaces side by side with a joint of 1 mm on paper (User.J), fill, line and text from the design.
# Outdoors the master pages are at 1:100 (SCALE; large sports grounds 1:200, LARGE): within Visio's
# range of eight a site plan of 1:12.5 to 1:800 (1:25 to 1:1600) takes them in real size.
#
# Colours (stencils/README.md, JD26 rule "Mehrere Farben"): no fixed colours; what is green, water,
# asphalt, brick or wood takes one of the design's seven variant colours (QuickStyleFillColor and
# QuickStyleLineColor 100 to 106), in NetLab variant 1 olive, Signalblau, slate, brick and ochre.
#
# Four kinds of masters:
#
# - Real (fu_common.Piece at 1:100): things in top view in real size (cars, trees, benches, play
#   equipment); a size one chooses is shape data (Prop.Width/Prop.Depth, Prop.Diameter, for areas
#   Prop.Length/Prop.Width) set both ways with SETATREF (JD46), outdoors in metres (US feet).
# - strip(): ways, roads, hedges, fences and garden walls are 1-D shapes on their axis like JD31's walls
#   and JD44's ducts: Height = User.JFD_WallThickness = the width from the shape data, the axis a hidden
#   Geometry section (User.JFD_WallAxis), User.JFD_DockKind the kind (KIND_FENCE, KIND_WAY, KIND_HEDGE, KIND_MARK, KIND_WATER):
#   ends of the same kind join end to end (diagram_core::plan::join), gates dock into fences and
#   zebra crossings into roads as doors into walls (plan::dock).
# - opening(): a gate or a crossing, 1-D along its strip, User.JFD_Opening and the strip's kind.
# - make_pid symbols (irrigation): paper-size symbols and pipes of JD38/JD44 (site_irrigation.py).

import math

import plans_common as pc
from plans_common import Master, q, n, moveto, lineto, arcto, earcto, ellipse, W, H, LANGS, poly, rect, seg  # noqa: F401
import fu_common as fu

pc.TAG = "JD47"
GEN = "make_site.py"

SCALE = "1:100"
LARGE = "1:200"

# the kinds of strips (User.JFD_DockKind; 0 building walls, 1 air ducts)
KIND_FENCE = 2   # fences and garden walls; gates dock into them
KIND_WAY = 3     # ways, driveways and roads; crossings dock into them
KIND_HEDGE = 4   # hedges
KIND_MARK = 5    # road markings (site_exterior): they join end to end, nothing docks into them
KIND_WATER = 6   # streams (site_public): they join only each other, nothing docks into them

# the variant colours (100 + n): what they are in NetLab variant 1
PLANT = 105      # olive
WATER = 100      # Signalblau
ASPHALT = 106    # slate
BRICK = 103      # brick
WOOD = 102       # ochre
STONE = 106      # slate
OBJECT = None    # the shape's own (variant colour 1)


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


# the fill of a 2-D surface is a style of the design's shape list (QuickStyleFillMatrix) in the shape's variant
# colour: LIGHT_FILL the light tint (NetLab: 85 % lighter), MID_FILL a stronger one (NetLab: 60 % lighter, Contour
# and Contrast: solid) for asphalt and courts.  A 1-D strip takes its fill from the connector list whatever its
# matrix (a neutral grey there): strips tint the variant colour by a formula of their own, as JD44's ducts
# (STRIP_TINT: per cent towards white).
LIGHT_FILL = "3"
MID_FILL = "4"
STRIP_TINT = {LIGHT_FILL: 75, MID_FILL: 50}


def tint(k):
    """a fill of the shape's variant colour, k % towards white (MSOTINT): the fill of a 1-D strip"""
    return f"THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),{k}))"


LIGHT = 'THEMEGUARD(THEMEVAL("Light"))'
DARK = 'THEMEGUARD(THEMEVAL("Dark"))'

S_ROW = ("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit der Seite (Papiermaße)")


def paper(m):
    """a length on paper (m mm, US m/25.4 in) as a formula in drawing units (needs User.S)"""
    return (f"{n(m)} mm*User.S", f"{n(m / 25.4)} in*User.S")


def length(name, v):
    """a cell with a length of v mm (metric, US in inches)"""
    return {name: (pc.mm(v), pc.inch(v / 25.4))}


def metres(v):
    """a length of v mm as the shape data of outdoor things show it: metres (US feet, to a tenth)"""
    return (f"{n(v / 1000)} m", f"{n(round(v / 304.8, 1))} ft")


def sized(prop):
    """Width or Height from a length in the shape data, set back through it (JD46: "+0 m" keeps the unit
    of what Visio writes back)"""
    return (f"SETATREF(Prop.{prop},SETATREFEVAL(SETATREFEXPR()+0 m))", f"SETATREF(Prop.{prop},SETATREFEVAL(SETATREFEXPR()+0 ft))")


def length_row(name, label, prompt, v):
    """a length in the shape data, in metres (US feet)"""
    m, u = metres(v)
    return {"name": name, "label": label, "prompt": prompt, "type": 2, "format": q("0.## u"), "format_us": q("0.# u"), "value": m,
            "value_us": u}


# sizes of areas and things one lays out (Length along x, Width along y)
SIZE = dict(fu.SIZE)
SIZE.update({
    "Length": {"label": T("Länge", "Length", "Longitud", "Lunghezza", "Longueur"),
               "prompt": T("Länge (waagrecht im Shape)", "Length (horizontal in the shape)", "Longitud (horizontal en la forma)",
                           "Lunghezza (orizzontale nella forma)", "Longueur (horizontale dans la forme)")},
    "AreaWidth": {"label": T("Breite", "Width", "Anchura", "Larghezza", "Largeur"),
                  "prompt": T("Breite (senkrecht im Shape)", "Width (vertical in the shape)", "Anchura (vertical en la forma)",
                              "Larghezza (verticale nella forma)", "Largeur (verticale dans la forme)")},
    "Diameter": {"label": T("Durchmesser", "Diameter", "Diámetro", "Diametro", "Diamètre"),
                 "prompt": T("Durchmesser (bei Bäumen und Sträuchern der Krone)", "Diameter (of the crown for trees and shrubs)",
                             "Diámetro (de la copa en árboles y arbustos)", "Diametro (della chioma per alberi e arbusti)",
                             "Diamètre (de la couronne pour les arbres et arbustes)")},
})
PROP_OF = {"AreaWidth": "Width"}


class Real(fu.Piece):
    """an outdoor master: real size on a master page of 1:100 (scale=LARGE for sports grounds), geometry
    in mm on the nominal size (w x h); size: None (fixed), "Diameter", or a pair of SIZE keys for x and
    y ("Width", "Depth" for things one stands before, "Length", "AreaWidth" for areas); color: a variant
    colour 100..106 for fill and line; paper=True adds User.S for lengths on paper"""

    def __init__(self, file, name_u, names, prompts, keywords, comment, w, h, size=None, text=None, cap=0.08, scale=SCALE,
                 color=OBJECT, paper=False):
        super().__init__(file, name_u, names, prompts, keywords, comment, w, h, size=None, text=text, cap=cap)
        self.scale = scale
        if size == "Diameter":
            self.cells(Width=sized("Diameter"), Height=sized("Diameter"))
            self.size_prop("Diameter", w)
        elif size is not None:
            a, b = size
            self.cells(Width=sized(PROP_OF.get(a, a)), Height=sized(PROP_OF.get(b, b)))
            self.size_prop(a, w)
            self.size_prop(b, h)
        if color is not None:
            self.cells(QuickStyleFillColor=str(color), QuickStyleLineColor=str(color))
        if paper:
            self.user_rows.append(S_ROW)

    def size_prop(self, name, v):
        p = SIZE[name]
        self.prop_rows.append(length_row(PROP_OF.get(name, name), p["label"], p["prompt"], v))

    # ---- more figures
    def lobes(self, cx, cy, r, k, bow, phase=0.0, rr=None):
        """a round outline of k arcs bulging outwards (a crown, a bush): the points on a circle of radius r mm
        around (cx, cy) (rr: a second radius every other point), each arc's bow `bow` times its chord"""
        pts = []
        for i in range(k):
            a = phase + 2 * math.pi * i / k
            rad = r if (rr is None or i % 2 == 0) else rr
            pts.append((cx + rad * math.cos(a), cy + rad * math.sin(a)))
        rows = [moveto(*self.P(*pts[0]))]
        for i in range(k):
            x0, y0 = pts[i]
            x1, y1 = pts[(i + 1) % k]
            chord = math.hypot(x1 - x0, y1 - y0)
            # the bow as a share of the box (round shapes: Width and Height alike)
            rows.append(arcto(*self.P(x1, y1), f"Width*{n(chord * bow / self.w)}"))
        return rows

    def star(self, cx, cy, r0, r1, k, phase=0.0):
        """a star of k points between radii r0 (outer) and r1 (inner), mm"""
        pts = []
        for i in range(2 * k):
            a = phase + math.pi * i / k
            rad = r0 if i % 2 == 0 else r1
            pts.append((cx + rad * math.cos(a), cy + rad * math.sin(a)))
        return self.poly(pts)

    def octagon(self, x0, y0, x1, y1, c, c2=None):
        """a rectangle with its corners cut by c mm (c2: the corners at x1, the front of a vehicle); a side may
        be (mm, joints) as everywhere"""
        c2 = c if c2 is None else c2

        def add(v, d):
            return (v[0] + d, v[1]) if isinstance(v, tuple) else v + d
        return self.poly([(add(x0, c), y0), (add(x1, -c2), y0), (x1, add(y0, c2)), (x1, add(y1, -c2)), (add(x1, -c2), y1), (add(x0, c), y1),
                          (x0, add(y1, -c)), (x0, add(y0, c))])


# ------------------------------------------------------------------------------- strips (1-D on their axis)

WIDTH_L = T("Breite", "Width", "Anchura", "Larghezza", "Largeur")


def strip(file, name_u, names, prompts, keywords, comment, width, length_mm, kind, color, scale=SCALE, wlabel=WIDTH_L,
          wprompt=None, text=None, fill=LIGHT_FILL):
    """a 1-D shape on its axis: Height = the width (Prop.Width, User.JFD_WallThickness), the axis Geometry1
    (hidden, User.JFD_WallAxis 1), User.JFD_DockKind kind; connection points at the axis' ends (strips of
    the same kind join there).  The caller adds the drawing (Geometry2 ...) in the box x 0 .. Width
    along, y 0 .. Height across, the axis on Height*0.5"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, scale=scale, line_style="Connector", fill_style="Normal",
               text_style="Normal", text=text)
    x0 = width * 0.75
    y0 = width * 1.25
    m.cells(BeginX=(pc.mm(x0), pc.inch(x0 / 25.4)), BeginY=(pc.mm(y0), pc.inch(y0 / 25.4)),
            EndX=(pc.mm(x0 + length_mm), pc.inch((x0 + length_mm) / 25.4)), EndY=(pc.mm(y0), pc.inch(y0 / 25.4)))
    m.cell("Height", "User.JFD_WallThickness")
    c = "100" if color is None else str(color)
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor=c, QuickStyleFillMatrix="1", QuickStyleFillColor=c,
            QuickStyleFontMatrix="1", BeginArrow="0", EndArrow="0", ShdwPattern="0")
    m.cells(FillForegnd=tint(STRIP_TINT[fill]), FillBkgnd="FillForegnd")
    m.cells(TxtWidth="Width", TxtHeight="Height", TxtPinX="Width*0.5", TxtPinY="Height*0.5", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)")
    m.width = width
    m.kind = kind
    m.wlabel = wlabel
    m.wprompt = wprompt or T("Breite des Streifens", "Width of the strip", "Anchura de la franja", "Larghezza della striscia",
                             "Largeur de la bande")
    m.strip_user = [("JFD_WallThickness", "Prop.Width", None, "die Breite (diagram_core::plan: was andockt, nimmt sie an)"),
                    ("JFD_WallAxis", "1", None, "Geometry1 ist die Achse"),
                    ("JFD_DockKind", str(kind), None, "Art (2 Zäune und Mauern, 3 Wege und Straßen, 4 Hecken): gleiche Arten verbinden sich"),
                    S_ROW]
    m.strip_props = [length_row("Width", wlabel, m.wprompt, width)]
    return m


def finish_strip(m, user=(), props=(), actions=None):
    """the strip's sections in order: User, Property, Actions, Connection, the axis; then the caller's drawing"""
    m.user(m.strip_user + list(user))
    m.props(m.strip_props + list(props))
    if actions:
        m.actions(actions)
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5"), nofill=True, noshow=True, comment="die Achse")
    return m


def opening(file, name_u, names, prompts, keywords, comment, width, kind, okind, depth, color, scale=SCALE, text=None):
    """a gate or a crossing: 1-D along the strip it docks into (User.JFD_Opening okind, User.JFD_DockKind
    kind), Height the strip's width once docked (depth mm before); drawn by the caller in the box x 0 ..
    Width along, y 0 .. Height across"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, scale=scale, line_style="Connector", fill_style="Normal",
               text_style="Normal", text=text)
    x0 = depth * 0.5 + 100
    y0 = max(depth, width) * 1.2
    m.cells(BeginX=(pc.mm(x0), pc.inch(x0 / 25.4)), BeginY=(pc.mm(y0), pc.inch(y0 / 25.4)),
            EndX=(pc.mm(x0 + width), pc.inch((x0 + width) / 25.4)), EndY=(pc.mm(y0), pc.inch(y0 / 25.4)))
    m.cell("Height", pc.mm(depth), pc.inch(depth / 25.4))
    c = "100" if color is None else str(color)
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor=c, QuickStyleFillMatrix="1", QuickStyleFillColor=c,
            QuickStyleFontMatrix="1", BeginArrow="0", EndArrow="0", ShdwPattern="0")
    m.open_user = [("JFD_Opening", str(okind), None, "sitzt in dem Streifen, auf den es fällt (diagram_core::plan)"),
                   ("JFD_DockKind", str(kind), None, "nur Streifen dieser Art"), S_ROW]
    return m
