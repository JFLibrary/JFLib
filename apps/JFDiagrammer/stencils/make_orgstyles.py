#!/usr/bin/env python3
# make_orgstyles.py -- (JD49) writes the ten other organization chart styles of Geschäft ›
# Organigramm (SH-045 Augenzahl ... SH-055 Tafel; SH-049 Karten is make_orgchart.py's) from the
# tables below.  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_orgstyles.py
#
# Do not edit the .master files of the org_* folders by hand (their first line says so); their
# stencil.txt is written here as well.
#
# One logic, eleven looks: every card of every style is make_orgchart's card -- the same kind
# (User.JFD_OrgKind), shape data, text fields, character rows, connection points and photo slot
# cells (PL, PB, PS: diagram_core::orgchart puts a photo there) -- drawn another way.  What a
# style adds is User.JFD_OrgDesign (its key, the English word in its NameU: "Executive Coin JFD"),
# its own cells for its drawing, the text block (TL, TR, TT, TB: the free space left, right, at
# the top and the bottom) and its geometry and parts.  Organigramm › Shapes swaps the masters of
# the cards for those of another style of the same kind (orgchart::set_design), so data, photos,
# lines and the layout stay; every style keeps SH-049's size (50 x 20 mm, Mitarbeitende 50 x 30 mm),
# so nothing moves.  The lines and the team frame are make_orgchart's with the style's name; the
# markers (Drei Positionen, Mehrere Shapes) are small cards of the style, the titles carry its emblem
# (the same drawing functions as the cards, in parts with boxes of their own).  NameU are unique over
# all stencils (a drawing may hold masters of several).
#
# Colours as SH-049: the card neutral (variant colour 7), its style's mark in the kind's variant
# colour (THEMEVAL(QuickStyleFillColor), 100-106), tints and shades of it with MSOTINT / SHADE,
# so a design or variant recolours every style; the text stays on the neutral card (or, Formenspiel,
# on the design's light fill of the kind's colour).  Own drawings after the style's name; nothing of
# Visio's stencils.

import os

import make_orgchart as oc
from make_orgchart import LANGS, T, tr, data_sections, placeholder, photo_part

HERE = os.path.dirname(os.path.abspath(__file__))
GEN = "# Erzeugt von stencils/make_orgstyles.py (JD49) -- nicht von Hand ändern.\n"
CATEGORY = "orgstyles"


def length(name, metric, us, comment=None):
    """a User row holding a length (metric value, US value)"""
    out = f"# {comment}\n" if comment else ""
    pad = " " * (len(name) + 3)
    return out + f"{name}:  Value = {metric}\n{pad}Value.us = {us}\n"


def cell(name, formula, comment=None):
    out = f"# {comment}\n" if comment else ""
    return out + f"{name}:  Value = {formula}\n"


def g(f, part):
    """a formula of the group's cells (User.X) as the group (part False) or a part sees it"""
    return f.replace("U.", "Sheet.1!User." if part else "User.")


def poly(points, extra="", comment=None):
    """a closed polygon"""
    out = [f"# {comment}\n" if comment else "", f"[Geometry]\n{extra}", f"MoveTo  X = {points[0][0]}; Y = {points[0][1]}\n"]
    for x, y in points[1:] + points[:1]:
        out.append(f"LineTo  X = {x}; Y = {y}\n")
    return "".join(out) + "\n"


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def ellipse_row(cx, cy, r):
    """an Ellipse row: a circle around (cx, cy) with radius r (formulas)"""
    return f"Ellipse  X = {cx}; Y = {cy}; A = {cx}+{r}; B = {cy}; C = {cx}; D = {cy}+{r}\n"


def kind_colour(name, k, fill="THEMEGUARD(THEMEVAL(QuickStyleFillColor))", extra=""):
    """the head of a part filled in kind k's variant colour (or `fill`, a tint or shade of it)"""
    return (f"[Part {name}]\n\n[Shape]\n"
            f"QuickStyleFillColor = {k['color']}\n"
            f"QuickStyleLineColor = {k['color']}\n"
            f"FillForegnd = {fill}\n"
            "FillBkgnd = FillForegnd\n"
            "FillPattern = 1\n"
            f"{extra}\n")


TINT = "THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),{}))"
SHADE = "THEMEGUARD(SHADE(THEMEVAL(QuickStyleFillColor),{}))"


def light_placeholder(name, pl, pb, ps):
    """a part with the photo's placeholder in the card's own (light) fill, for a slot on a mark in
    the kind's colour: no frame, the mark is the frame"""
    return (f"\n[Part {name}]\n\n[Shape]\n"
            "# in der Fläche der Karte (hell auf der Farbe der Art, in jedem Design)\n"
            "FillForegnd = Sheet.1!FillForegnd\n"
            "FillBkgnd = FillForegnd\n"
            "FillPattern = 1\n"
            + placeholder(pl, pb, ps))


# ------------------------------------------------------------------------------- the motifs
# The drawings of the styles, as formulas of a box (the card, or a part with a box of its own):
# the cards, the titles' emblems and the markers' small cards draw with the same functions.

def plus(a, b):
    """the formula a+b (b alone when a is 0)"""
    return b if a == "0" else f"{a}+{b}"


def loops(comment, *rings, extra="NoLine = TRUE\n"):
    """one geometry of several closed polygons: the inner ones are holes"""
    out = [f"# {comment}\n[Geometry]\n{extra}"]
    for pts in rings:
        out.append(f"MoveTo  X = {pts[0][0]}; Y = {pts[0][1]}\n")
        for px, py in pts[1:] + pts[:1]:
            out.append(f"LineTo  X = {px}; Y = {py}\n")
    return "".join(out)


def die_geo(x, y, d, pips):
    """a die face of side d at (x, y), the pips (fractions of d) holes"""
    out = [loops("der Würfel, die Augen als Löcher", rect(x, y, plus(x, d), plus(y, d)))]
    for fx, fy in pips:
        out.append(ellipse_row(plus(x, f"{d}*{fx:g}"), plus(y, f"{d}*{fy:g}"), f"{d}*0.09"))
    return "".join(out) + "\n"


def petal_geo(x, y, s):
    """a petal from (x, y) to (x+s, y+s): two quarter circles"""
    return ("# das Blütenblatt: zwei Viertelkreise von unten links nach oben rechts\n[Geometry]\nNoLine = TRUE\n"
            f"MoveTo  X = {x}; Y = {y}\n"
            f"EllipticalArcTo  X = {plus(x, s)}; Y = {plus(y, s)}; A = {plus(x, s + '*0.29289')}; B = {plus(y, s + '*0.70711')}; C = 0 deg; D = 1\n"
            f"EllipticalArcTo  X = {x}; Y = {y}; A = {plus(x, s + '*0.70711')}; B = {plus(y, s + '*0.29289')}; C = 0 deg; D = 1\n\n")


def leaf_geo(r):
    """a card as a leaf: the corners top left and bottom right round (radius r)"""
    return ("# die Karte: ein Blatt, oben links und unten rechts rund\n[Geometry]\n"
            "MoveTo  X = 0; Y = 0\n"
            f"LineTo  X = Width-{r}; Y = 0\n"
            f"EllipticalArcTo  X = Width; Y = {r}; A = Width-{r}*0.29289; B = {r}*0.29289; C = 0 deg; D = 1\n"
            "LineTo  X = Width; Y = Height\n"
            f"LineTo  X = {r}; Y = Height\n"
            f"EllipticalArcTo  X = 0; Y = Height-{r}; A = {r}*0.29289; B = Height-{r}*0.29289; C = 0 deg; D = 1\n"
            "LineTo  X = 0; Y = 0\n\n")


def binding_geo(bs, bg, bt, c):
    """a book's binding: the spine (bs), a joint (bg), a narrow strip (bt), corners (side c) right"""
    return (poly(rect("0", "0", bs, "Height"), "NoLine = TRUE\n", "der Rücken")
            + poly(rect(f"{bs}+{bg}", "0", f"{bs}+{bg}+{bt}", "Height"), "NoLine = TRUE\n", "der schmale Streifen hinter der Fuge")
            + poly([(f"Width-{c}", "Height"), ("Width", "Height"), ("Width", f"Height-{c}")], "NoLine = TRUE\n", "die Eckenschoner rechts oben und unten")
            + poly([("Width", "0"), ("Width", c), (f"Width-{c}", "0")], "NoLine = TRUE\n"))


def belt_geo(by, bh, bx, bw, bo):
    """a belt across the box (bottom by, height bh) and its buckle (left bx, width bw, standing out bo)"""
    band = poly(rect("0", by, "Width", f"{by}+{bh}"), "NoLine = TRUE\n", "der Gürtel")
    o = rect(bx, f"{by}-{bo}", f"{bx}+{bw}", f"{by}+{bh}+{bo}")
    i = rect(f"{bx}+{bo}*1.4", f"{by}+{bo}*0.8", f"{bx}+{bw}-{bo}*1.4", f"{by}+{bh}-{bo}*0.8")
    return band, loops("die Schnalle: ein Rahmen (das innere Rechteck ist ein Loch)", o, i) + "\n"


def notch_geo(n):
    """a card with a notch (side n) top left"""
    return ("# die Karte mit der Kerbe oben links\n"
            + poly([("0", "0"), ("Width", "0"), ("Width", "Height"), (n, "Height"), (n, f"Height-{n}"), ("0", f"Height-{n}")]))


def tab_geo(n, ng):
    """the tab in the notch, a gap ng around it"""
    return poly(rect("0", f"Height-{n}+{ng}", f"{n}-{ng}", "Height"), "NoLine = TRUE\n", "das Plättchen in der Kerbe")


def coin_geo(cx, cy, d):
    """a coin of diameter d around (cx, cy) and its rim (a ring: the inner circle a hole)"""
    return ("# die Münze\n[Geometry]\n" + ellipse_row(cx, cy, f"{d}*0.5") + "\n",
            "# der Rand: ein heller Ring (der innere Kreis ist ein Loch)\n[Geometry]\nNoLine = TRUE\n"
            + ellipse_row(cx, cy, f"{d}*0.42") + ellipse_row(cx, cy, f"{d}*0.37") + "\n")


def block_geo(d):
    """a block seen from the front, depth d to the top right: front, top, right side"""
    return ("# die Vorderseite\n" + poly(rect("0", "0", f"Width-{d}", f"Height-{d}")),
            poly([("0", f"Height-{d}"), (f"Width-{d}", f"Height-{d}"), ("Width", "Height"), (d, "Height")], comment="die Oberseite"),
            poly([(f"Width-{d}", "0"), ("Width", d), ("Width", "Height"), (f"Width-{d}", f"Height-{d}")], comment="die rechte Seite"))


def slate_geo(f):
    """a slate's frame (width f, at the bottom twice: the ledge); the inner rectangle a hole"""
    return loops("der Rahmen (das innere Rechteck ist ein Loch)", rect("0", "0", "Width", "Height"),
                 rect(f, f"{f}*2", f"Width-{f}", f"Height-{f}")) + "\n"


# a pebble and a smaller stone (fractions of their boxes: smooth where the arcs meet)
PEBBLE = ("RelMoveTo  X = 0; Y = 0.48\n"
          "RelCubBezTo  X = 0.45; Y = 1; A = 0; B = 0.86; C = 0.14; D = 1\n"
          "RelCubBezTo  X = 1; Y = 0.55; A = 0.8; B = 1; C = 1; D = 0.9\n"
          "RelCubBezTo  X = 0.55; Y = 0; A = 1; B = 0.16; C = 0.86; D = 0\n"
          "RelCubBezTo  X = 0; Y = 0.48; A = 0.2; B = 0; C = 0; D = 0.12\n\n")
STONE = ("RelMoveTo  X = 0; Y = 0.55\n"
         "RelCubBezTo  X = 0.5; Y = 1; A = 0; B = 0.9; C = 0.2; D = 1\n"
         "RelCubBezTo  X = 1; Y = 0.42; A = 0.85; B = 1; C = 1; D = 0.78\n"
         "RelCubBezTo  X = 0.45; Y = 0; A = 1; B = 0.1; C = 0.78; D = 0\n"
         "RelCubBezTo  X = 0; Y = 0.55; A = 0.15; B = 0; C = 0; D = 0.2\n\n")


# ------------------------------------------------------------------------------- boxes of their own
# A title's emblem and a marker's small cards are parts with boxes of their own (PinX ... Height
# GUARD formulas of the group, so Width and Height in their geometry are the box's).  A layer is
# (name, colour cells, geometry) and, for a smaller box inside, a function (x, y, w, h) -> its box.

BODY = "QuickStyleFillColor = 106\nQuickStyleLineColor = 106\n"


def full(col, fill="THEMEGUARD(THEMEVAL(QuickStyleFillColor))"):
    """the colour cells of a mark in variant colour col (fill: a tint or shade of it)"""
    return (f"QuickStyleFillColor = {col}\nQuickStyleLineColor = {col}\n"
            f"FillForegnd = {fill}\nFillBkgnd = FillForegnd\nFillPattern = 1\n")


def light(col):
    """the colour cells of a shape in the design's own fill and line of variant colour col (Formenspiel)"""
    return f"QuickStyleFillColor = {col}\nQuickStyleLineColor = {col}\n"


def boxed(layers, box, prefix):
    """the parts of layers in box (left, bottom, width, height: formulas of the group)"""
    out = []
    for layer in layers:
        name, colours, geom = layer[:3]
        x, y, w, h = layer[3](*box) if len(layer) > 3 else box
        out.append(f"[Part {prefix}{name}]\n\n[Shape]\n"
                   f"PinX = GUARD({plus(x, f'({w})*0.5')})\nPinY = GUARD({plus(y, f'({h})*0.5')})\nWidth = GUARD({w})\nHeight = GUARD({h})\n"
                   f"LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n{colours}\n{geom}")
    return "".join(out)


CARD = "# die Karte\n" + poly(rect("0", "0", "Width", "Height"))


# ------------------------------------------------------------------------------- the styles
# Each style: key (NameU, User.JFD_OrgDesign), folder, SH number, names, its words for the search,
# a sentence for the head comment, whether the photo's placeholder shows on a new card (the styles
# whose mark is the photo's place), and functions for its cells, text block, geometry and parts.
# In the formulas "U." is a User cell of the card (User. in the group, Sheet.1!User. in a part).

class Style:
    key = ""
    folder = ""
    sh = ""
    names = None
    words = None
    motif = ""
    show = False
    # whether Visio's own organization chart masters carry the style's word ("Executive Coin"):
    # then the cards' NameU end in " JFD" (README: in Visio's drawings its masters have
    # MatchByName=1, a drop of a master of the same NameU becomes Visio's card)
    visio = True

    def cells(self, k):
        """the style's own User rows"""
        return ""

    # the photo slot (left, bottom, side) and the free space around the text
    pl = "U.Pad"
    # the slot at the top (Mitarbeitende: beside the heading), at most a third of the width;
    # pb_staff: Mitarbeitende's when the style centres it on the other cards
    pb = "Height-U.PS-U.Pad"
    pb_staff = None
    ps = "MAX(MIN(Height-U.Pad*2,Width*0.32),0.04 in)"
    tl = "U.PL+IF(U.JFD_ShowPhoto,U.PS+U.Pad,0)"
    tr = "U.Pad"
    tt = "U.Pad*0.5"
    tb = "U.Pad*0.5"

    def body(self, k):
        """the group's own geometry: the card"""
        return CARD

    def parts(self, k):
        """the parts that draw the style's mark"""
        return ""

    def mini(self, k):
        """the layers of a small card of kind k in a marker (a box of its own)"""
        return [("", BODY, CARD)]

    def emblem(self):
        """the layers of the emblem beside a title (a square box), in variant colour 1"""
        return [("", BODY, CARD)]

    def photo(self, k):
        """the part with the photo's frame and placeholder"""
        return photo_part("Sheet.1!User.PL", "Sheet.1!User.PB", "Sheet.1!User.PS")

    def quick_colour(self, k):
        """the card's QuickStyleFillColor / LineColor"""
        return 106


# the pips of a die face (in units of its side), by kind
PIPS = {"Executive": [(0.25, 0.75), (0.5, 0.5), (0.75, 0.25)],
        "Manager": [(0.25, 0.75), (0.75, 0.25)],
        "Position": [(0.5, 0.5)],
        "Assistant": [(0.5, 0.5)],
        "Consultant": [(0.5, 0.5)],
        "Vacancy": [],
        "Staff": [(0.25, 0.75), (0.25, 0.5), (0.25, 0.25), (0.75, 0.75), (0.75, 0.5), (0.75, 0.25)]}


class Pips(Style):
    key, folder, sh = "Pips", "org_pips", "SH-045"
    names = T("Augenzahl", "Pips", "Puntos", "Punti", "Points")
    words = T("Augenzahl, Würfel, Punkte", "pips, die, dots", "puntos, dado", "punti, dado", "points, dé")
    motif = ("rechts ein Würfel in der Farbe der Art, seine Augen zeigen die Art (Führung drei, Leitung zwei,\n"
             "# Positionen eins, Mitarbeitende sechs, die freie Stelle keins)")
    tr = "U.DS+IF(U.JFD_ShowPhoto,U.Pad*0.75,U.Pad*1.5)"
    ps = "MAX(MIN(Height-U.Pad*2,Width*0.26),0.04 in)"
    tl = "U.PL+IF(U.JFD_ShowPhoto,U.PS+U.Pad*0.75,0)"
    pb = "(Height-U.PS)*0.5"
    pb_staff = "Height-U.PS-U.Pad"

    def cells(self, k):
        return (cell("DS", "MIN(Height,Width*0.4)*IF(User.JFD_ShowPhoto,0.2,0.45)",
                     "die Seite des Würfels (kleiner neben einem Foto), sein linker und unterer Rand")
                + cell("DX", "Width-User.Pad-User.DS") + cell("DY", "(Height-User.DS)*0.5"))

    def parts(self, k):
        return kind_colour("Die", k) + die_geo("Sheet.1!User.DX", "Sheet.1!User.DY", "Sheet.1!User.DS", PIPS[k["kind"]])

    def mini(self, k):
        return [("", BODY, CARD), ("Die", full(k["color"]), die_geo("Width-Height*0.75", "Height*0.225", "Height*0.55", PIPS[k["kind"]]))]

    def emblem(self):
        # five: the number no kind has
        return [("Die", full(100), die_geo("0", "0", "Width", [(0.25, 0.75), (0.75, 0.75), (0.5, 0.5), (0.25, 0.25), (0.75, 0.25)]))]


class Petals(Style):
    key, folder, sh = "Petals", "org_petals", "SH-046"
    names = T("Blütenblätter", "Petals", "Pétalos", "Petali", "Pétales")
    words = T("Blütenblätter, Blatt, Blüte", "petals, leaf, blossom", "pétalos, hoja, flor", "petali, foglia, fiore",
              "pétales, feuille, fleur")
    motif = ("die Karte ein Blatt (zwei Ecken rund), links ein Blütenblatt in der Farbe der Art mit dem Platz des\n"
             "# Fotos")
    show = True
    ps = "MAX(MIN(Height,Width*0.4)*0.7,0.04 in)"
    pb = "(Height-U.PS)*0.5"
    tl = "U.PL+U.PS+U.Pad"
    tr = "U.Pad+U.R*0.1"

    def cells(self, k):
        return cell("R", "MIN(Height,Width)*0.4", "der Radius der runden Ecken (oben links, unten rechts)")

    def body(self, k):
        return leaf_geo("User.R")

    def parts(self, k):
        return kind_colour("Petal", k) + petal_geo("Sheet.1!User.PL", "Sheet.1!User.PB", "Sheet.1!User.PS")

    def mini(self, k):
        return [("", BODY, leaf_geo("MIN(Height,Width)*0.4")), ("Petal", full(k["color"]), petal_geo("Height*0.15", "Height*0.15", "Height*0.7"))]

    def emblem(self):
        # two petals crossed: a lighter one from top left to bottom right behind the card's
        across = ("# das helle Blütenblatt: von oben links nach unten rechts\n[Geometry]\nNoLine = TRUE\n"
                  "MoveTo  X = 0; Y = Height\n"
                  "EllipticalArcTo  X = Width; Y = 0; A = Width*0.70711; B = Height*0.70711; C = 0 deg; D = 1\n"
                  "EllipticalArcTo  X = 0; Y = Height; A = Width*0.29289; B = Height*0.29289; C = 0 deg; D = 1\n\n")
        return [("Petal2", full(100, TINT.format(50)), across), ("Petal", full(100), petal_geo("0", "0", "Width"))]

    def photo(self, k):
        x, y, s = "Sheet.1!User.PL", "Sheet.1!User.PB", "Sheet.1!User.PS"
        return light_placeholder("Photo", f"({x}+{s}*0.25)", f"({y}+{s}*0.25)", f"{s}*0.5")


class Bound(Style):
    key, folder, sh = "Bound", "org_bound", "SH-047"
    names = T("Eingebunden", "Bound", "Encuadernado", "Rilegato", "Relié")
    words = T("eingebunden, Buch, Einband, Rücken", "bound, book, binding, spine", "encuadernado, libro, lomo",
              "rilegato, libro, dorso", "relié, livre, reliure, dos")
    motif = "ein gebundenes Buch: links der Rücken mit einer Fuge, rechts zwei Eckenschoner in der Farbe der Art"
    pl = "U.BS+U.BG+U.BT+U.Pad*0.75"
    ps = "MAX(MIN(Height-U.Pad*2,Width*0.22),0.04 in)"
    tl = "U.PL+IF(U.JFD_ShowPhoto,U.PS+U.Pad*0.75,0)"
    pb = "(Height-U.PS)*0.5"
    pb_staff = "Height-U.PS-U.Pad"
    tr = "U.Pad*0.5+U.C*0.35"

    def cells(self, k):
        return (length("BS", "3 mm", "0.12 in", "der Rücken, die Fuge, der schmale Streifen, die Seite der Eckenschoner")
                + length("BG", "0.8 mm", "0.03 in") + length("BT", "0.8 mm", "0.03 in")
                + cell("C", "MIN(Height*0.3,Width*0.12)"))

    def parts(self, k):
        s = "Sheet.1!User."
        return kind_colour("Binding", k) + binding_geo(f"{s}BS", f"{s}BG", f"{s}BT", f"{s}C")

    def mini(self, k):
        return [("", BODY, CARD), ("Binding", full(k["color"]), binding_geo("Width*0.06", "Width*0.016", "Width*0.016", "MIN(Height*0.3,Width*0.12)"))]

    def emblem(self):
        return [("", BODY, CARD), ("Binding", full(100), binding_geo("Width*0.18", "Width*0.07", "Width*0.07", "Width*0.32"))]


class Belt(Style):
    key, folder, sh = "Belt", "org_belt", "SH-048"
    names = T("Gürtel", "Belt", "Cinturón", "Cintura", "Ceinture")
    words = T("Gürtel, Band, Schnalle", "belt, band, buckle", "cinturón, banda, hebilla", "cintura, fascia, fibbia",
              "ceinture, bande, boucle")
    motif = "unten ein Gürtel in der Farbe der Art um die Karte, mit einer Schnalle in einem dunkleren Ton"
    pb = "Height-U.PS-U.Pad*0.5"
    ps = "MAX(MIN(Height-U.BY-U.BH-U.BO-U.Pad,Width*0.32),0.04 in)"
    tb = "U.BY+U.BH+U.BO+U.Pad*0.25"

    def cells(self, k):
        return (cell("BH", "Height*0.2", "der Gürtel (Höhe, Abstand vom Rand), die Schnalle (links, Breite, Überstand)")
                + cell("BY", "Height*0.12") + cell("BX", "Width*0.7") + cell("BW", "User.BH*1.4") + cell("BO", "User.BH*0.25"))

    def parts(self, k):
        s = "Sheet.1!User."
        band, buckle = belt_geo(f"{s}BY", f"{s}BH", f"{s}BX", f"{s}BW", f"{s}BO")
        return kind_colour("Belt", k) + band + kind_colour("Buckle", k, SHADE.format(35)) + buckle

    @staticmethod
    def layers(col, band_buckle):
        band, buckle = band_buckle
        return [("", BODY, CARD), ("Belt", full(col), band), ("Buckle", full(col, SHADE.format(35)), buckle)]

    def mini(self, k):
        return self.layers(k["color"], belt_geo("Height*0.12", "Height*0.2", "Width*0.7", "Height*0.28", "Height*0.05"))

    def emblem(self):
        return self.layers(100, belt_geo("Height*0.12", "Height*0.26", "Width*0.4", "Width*0.36", "Height*0.065"))


class Notch(Style):
    key, folder, sh = "Notch", "org_notch", "SH-050"
    names = T("Kerbe", "Notch", "Muesca", "Tacca", "Encoche")
    words = T("Kerbe, Ecke, Ausschnitt", "notch, corner, cut-out", "muesca, esquina, recorte", "tacca, angolo, ritaglio",
              "encoche, coin, découpe")
    motif = "oben links eine Kerbe in der Karte, darin ein Plättchen in der Farbe der Art mit einer Fuge"
    pl = "U.N+U.Pad*0.25"
    ps = "MAX(MIN(Height-U.Pad*2,Width*0.24),0.04 in)"
    pb = "(Height-U.PS)*0.5"
    pb_staff = "Height-U.PS-U.Pad"
    tl = "U.PL+IF(U.JFD_ShowPhoto,U.PS+U.Pad*0.75,0)"

    def cells(self, k):
        return (cell("N", "MIN(Height*0.4,Width*0.16)*IF(User.JFD_ShowPhoto,0.75,1)",
                     "die Kerbe (Seite, neben einem Foto kleiner) und die Fuge um das Plättchen")
                + length("NG", "1 mm", "0.04 in"))

    def body(self, k):
        return notch_geo("User.N")

    def parts(self, k):
        return kind_colour("Tab", k) + tab_geo("Sheet.1!User.N", "Sheet.1!User.NG")

    def mini(self, k):
        n = "MIN(Height*0.4,Width*0.16)"
        return [("", BODY, notch_geo(n)), ("Tab", full(k["color"]), tab_geo(n, f"{n}*0.15"))]

    def emblem(self):
        return [("", BODY, notch_geo("Width*0.45")), ("Tab", full(100), tab_geo("Width*0.45", "Width*0.07"))]


class Coin(Style):
    key, folder, sh = "Coin", "org_coin", "SH-051"
    names = T("Münze", "Coin", "Moneda", "Moneta", "Pièce")
    words = T("Münze, Medaille, rund, Kreis", "coin, medal, round, circle", "moneda, medalla, redondo, círculo",
              "moneta, medaglia, rotondo, cerchio", "pièce, médaille, rond, cercle")
    motif = ("links eine Münze in der Farbe der Art (Rand als heller Ring) mit dem Platz des Fotos, rechts das\n"
             "# Schild mit dem Text")
    show = True
    ps = "U.CD*0.52"
    pl = "U.CX-U.PS*0.5"
    pb = "U.CY-U.PS*0.5"
    tl = "U.CD+U.Pad*0.75"
    tr = "U.Pad*0.75"

    def cells(self, k):
        return (cell("CD", "MIN(Height,Width*0.4)*0.85", "die Münze: Durchmesser, Mitte")
                + cell("CX", "User.CD*0.5") + cell("CY", "Height*0.5"))

    def body(self, k):
        return "# das Schild ab der Mitte der Münze\n" + poly(rect("User.CX", "0", "Width", "Height"))

    def parts(self, k):
        s = "Sheet.1!User."
        disc, rim = coin_geo(f"{s}CX", f"{s}CY", f"{s}CD")
        return kind_colour("Coin", k) + disc + kind_colour("Rim", k, TINT.format(55)) + rim

    def mini(self, k):
        d = "MIN(Height,Width*0.4)*0.85"
        disc, rim = coin_geo(f"{d}*0.5", "Height*0.5", d)
        return [("", BODY, "# das Schild ab der Mitte der Münze\n" + poly(rect(f"{d}*0.5", "0", "Width", "Height"))),
                ("Coin", full(k["color"]), disc), ("Rim", full(k["color"], TINT.format(55)), rim)]

    def emblem(self):
        disc, rim = coin_geo("Width*0.5", "Height*0.5", "Width")
        return [("Coin", full(100), disc), ("Rim", full(100, TINT.format(55)), rim)]

    def photo(self, k):
        return light_placeholder("Photo", "Sheet.1!User.PL", "Sheet.1!User.PB", "Sheet.1!User.PS")


class Perspective(Style):
    key, folder, sh = "Perspective", "org_perspective", "SH-052"
    names = T("Perspektive", "Perspective", "Perspectiva", "Prospettiva", "Perspective")
    words = T("Perspektive, 3D, räumlich, Kante", "perspective, 3-D, depth, edge", "perspectiva, 3D, profundidad",
              "prospettiva, 3D, profondità", "perspective, 3D, profondeur")
    motif = ("die Karte schräg von vorn wie die 3D-Blöcke (JD37): oben ein heller, rechts ein voller Ton der Farbe\n"
             "# der Art, Licht von links oben")
    ps = "MAX(MIN(Height-U.DP-U.Pad*2,Width*0.32),0.04 in)"
    pb = "Height-U.DP-U.PS-U.Pad"
    tr = "U.DP+U.Pad"
    tt = "U.DP+U.Pad*0.5"

    def cells(self, k):
        return cell("DP", "MIN(Height*0.15,Width*0.06)", "die Tiefe nach rechts oben (45°)")

    def body(self, k):
        return block_geo("User.DP")[0]

    def parts(self, k):
        _, top, side = block_geo("Sheet.1!User.DP")
        return kind_colour("Top", k, TINT.format(45)) + top + kind_colour("Side", k) + side

    @staticmethod
    def layers(col, d):
        front, top, side = block_geo(d)
        return [("", BODY, front), ("Top", full(col, TINT.format(45)), top), ("Side", full(col), side)]

    def mini(self, k):
        return self.layers(k["color"], "MIN(Height*0.15,Width*0.06)")

    def emblem(self):
        return self.layers(100, "Width*0.25")


# Formenspiel: each kind its outline (C: the depth of points and corners, O: the card behind)
SHAPES = {
    "Executive": ("ein Sechseck, links und rechts spitz",
                  [("U.C", "0"), ("Width-U.C", "0"), ("Width", "Height*0.5"), ("Width-U.C", "Height"), ("U.C", "Height"), ("0", "Height*0.5")],
                  "U.C*0.6+U.Pad*0.5", "U.C*0.5+U.Pad*0.25"),
    "Manager": ("ein Achteck (abgeschrägte Ecken)",
                [("U.C*0.6", "0"), ("Width-U.C*0.6", "0"), ("Width", "U.C*0.6"), ("Width", "Height-U.C*0.6"), ("Width-U.C*0.6", "Height"),
                 ("U.C*0.6", "Height"), ("0", "Height-U.C*0.6"), ("0", "U.C*0.6")],
                "U.Pad", "U.Pad"),
    "Position": ("ein Rechteck", rect("0", "0", "Width", "Height"), "U.Pad", "U.Pad"),
    "Assistant": ("ein Schild, links spitz",
                  [("U.C", "0"), ("Width", "0"), ("Width", "Height"), ("U.C", "Height"), ("0", "Height*0.5")],
                  "U.C*0.6+U.Pad*0.5", "U.Pad"),
    "Consultant": ("ein Schild, rechts spitz",
                   [("0", "0"), ("Width-U.C", "0"), ("Width", "Height*0.5"), ("Width-U.C", "Height"), ("0", "Height")],
                   "U.Pad", "U.C*0.5+U.Pad*0.25"),
    "Vacancy": ("ein Rechteck, gestrichelt", rect("0", "0", "Width", "Height"), "U.Pad", "U.Pad"),
}


class ShapeMix(Style):
    key, folder, sh = "Shape mix", "org_shapes", "SH-053"
    names = T("Formenspiel", "Shape mix", "Juego de formas", "Gioco di forme", "Jeu de formes")
    visio = False
    words = T("Formenspiel, Formen, Shapetakulär, Sechseck", "shape mix, shapes, shapetacular, hexagon",
              "juego de formas, formas, hexágono", "gioco di forme, forme, esagono", "jeu de formes, formes, hexagone")
    motif = ("jede Art in eigener Form (Führung Sechseck, Leitung Achteck, Assistenz und Beratung Schilde,\n"
             "# Mitarbeitende zwei Karten), ganz in der hellen Füllung der Farbe der Art")

    ps = "MAX(MIN(Height-U.Pad*2,Width*0.24),0.04 in)"
    pb = "(Height-U.PS)*0.5"
    # Mitarbeitende: on the front card, below the one behind
    pb_staff = "Height-U.O-U.PS-U.Pad*0.5"

    def quick_colour(self, k):
        return k["color"]

    def cells(self, k):
        return (cell("C", "MIN(Height*0.3,Width*0.12)", "wie tief Spitzen und Ecken gehen; der Versatz der hinteren Karte")
                + cell("O", "Height*0.12") + length("OG", "0.8 mm", "0.03 in"))

    def card_shape(self, k):
        return SHAPES.get(k["kind"])

    def body(self, k):
        if k["kind"] == "Staff":
            o, gp = "User.O", "User.OG"
            back = [(o, f"Height-{o}+{gp}"), (f"Width-{o}+{gp}", f"Height-{o}+{gp}"), (f"Width-{o}+{gp}", o), ("Width", o),
                    ("Width", "Height"), (o, "Height")]
            return (poly(back, comment="die hintere Karte: was die vordere übrig lässt, mit einer Fuge")
                    + poly(rect("0", "0", f"Width-{o}", f"Height-{o}"), comment="die vordere Karte"))
        what, pts, _, _ = SHAPES[k["kind"]]
        return f"# die Karte: {what}\n" + poly([(g(x, False), g(y, False)) for x, y in pts])

    @staticmethod
    def outline(kind, c):
        """the outline of kind's card with the depth c written out"""
        what, pts, _, _ = SHAPES[kind]
        return f"# die Karte: {what}\n" + poly([(x.replace("U.C", c), y.replace("U.C", c)) for x, y in pts])

    def mini(self, k):
        return [("", light(k["color"]), self.outline(k["kind"], "(MIN(Height*0.3,Width*0.12))"))]

    def emblem(self):
        # the hexagon of the executive's card
        return [("", light(100), self.outline("Executive", "(Width*0.25)"))]

    @property
    def pl(self):
        return self._pl

    @property
    def tr(self):
        return self._tr

    @property
    def tt(self):
        return self._tt


class Stone(Style):
    key, folder, sh = "Stone", "org_stone", "SH-054"
    names = T("Stein", "Stone", "Piedra", "Pietra", "Pierre")
    words = T("Stein, Kiesel, rund, Natur", "stone, pebble, round, nature", "piedra, guijarro, redondo",
              "pietra, ciottolo, rotondo", "pierre, galet, rond")
    motif = ("die Karte ein flacher Kiesel, links ein kleinerer Stein in der Farbe der Art davor mit dem Platz\n"
             "# des Fotos")
    show = True
    ps = "U.SH*0.62"
    pl = "U.SX-U.PS*0.5"
    pb = "U.SY-U.PS*0.5+U.SH*0.04"
    tl = "U.SX+U.SW*0.5+U.Pad"
    tr = "Width*0.07"
    tt = "Height*0.14"
    tb = "Height*0.14"

    def cells(self, k):
        return (cell("SW", "MIN(Height,Width*0.4)*0.8", "der kleine Stein: Breite, Höhe, Mitte")
                + cell("SH", "MIN(Height,Width*0.4)*0.72") + cell("SX", "User.SW*0.5+Width*0.01") + cell("SY", "Height*0.5"))

    BODY_GEO = "# die Karte: ein Kiesel aus vier Bögen (Anteile des Kastens), glatt an den Übergängen\n[Geometry]\n" + PEBBLE
    STONE_GEO = "# der kleine Stein (Anteile seines Kastens)\n[Geometry]\n" + STONE

    def body(self, k):
        return self.BODY_GEO

    def parts(self, k):
        s = "Sheet.1!User."
        return (f"[Part Pebble]\n\n[Shape]\n"
                f"PinX = GUARD({s}SX)\nPinY = GUARD({s}SY)\nWidth = GUARD({s}SW)\nHeight = GUARD({s}SH)\n"
                "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
                f"QuickStyleFillColor = {k['color']}\nQuickStyleLineColor = {k['color']}\n"
                "FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\nFillBkgnd = FillForegnd\nFillPattern = 1\n\n"
                + self.STONE_GEO)

    def mini(self, k):
        # the small stone in a box of its own inside the card's (as SW, SH, SX of the card)
        def inner(x, y, w, h):
            m = f"MIN({h},({w})*0.4)"
            return f"{x}+({w})*0.01", f"{y}+({h})*0.5-{m}*0.36", f"{m}*0.8", f"{m}*0.72"
        return [("", BODY, self.BODY_GEO), ("Pebble", full(k["color"]), self.STONE_GEO, inner)]

    def emblem(self):
        return [("Pebble", full(100), self.STONE_GEO, lambda x, y, w, h: (x, f"{y}+({h})*0.06", w, f"({h})*0.88"))]

    def photo(self, k):
        return light_placeholder("Photo", "Sheet.1!User.PL", "Sheet.1!User.PB", "Sheet.1!User.PS")


class Slate(Style):
    key, folder, sh = "Slate", "org_slate", "SH-055"
    names = T("Tafel", "Slate", "Pizarra", "Lavagna", "Ardoise")
    visio = False
    words = T("Tafel, Rahmen, Bild, Foto", "slate, board, frame, picture", "pizarra, marco, foto", "lavagna, cornice, foto",
              "ardoise, cadre, photo")
    motif = ("eine Tafel im Rahmen in der Farbe der Art (unten die Ablage breiter), links ein großer Platz für das\n"
             "# Foto auf einem hellen Ton der Farbe")
    show = True
    pl = "U.F+U.Pad*0.5"
    pb = "U.F*2+U.Pad*0.5"
    ps = "MAX(MIN(Height-U.F*3-U.Pad,Width*0.32),0.04 in)"
    tr = "U.F+U.Pad"
    tt = "U.F+U.Pad*0.5"
    tb = "U.F*2+U.Pad*0.5"

    def cells(self, k):
        return cell("F", "MIN(Height*0.09,Width*0.036)", "die Breite des Rahmens (unten doppelt: die Ablage)")

    def parts(self, k):
        return kind_colour("Frame", k) + slate_geo("Sheet.1!User.F")

    def mini(self, k):
        return [("", BODY, CARD), ("Frame", full(k["color"]), slate_geo("MIN(Height*0.09,Width*0.036)"))]

    def emblem(self):
        return [("", BODY, CARD), ("Frame", full(100), slate_geo("Width*0.12"))]

    def photo(self, k):
        x, y, s = "Sheet.1!User.PL", "Sheet.1!User.PB", "Sheet.1!User.PS"
        return (kind_colour("Photo", k, TINT.format(75))
                + poly(rect(x, y, f"{x}+{s}", f"{y}+{s}"), "NoShow = NOT(Sheet.1!User.JFD_ShowPhoto)\nNoLine = TRUE\n", "der Platz des Fotos")
                + f"[Part PhotoPerson]\n\n[Shape]\nQuickStyleFillColor = {k['color']}\nQuickStyleLineColor = {k['color']}\n"
                + f"FillForegnd = {TINT.format(35)}\nFillBkgnd = FillForegnd\nFillPattern = 1\n"
                + placeholder(x, y, s))


STYLES = [Pips(), Petals(), Bound(), Belt(), Notch(), Coin(), Perspective(), ShapeMix(), Stone(), Slate()]


# ------------------------------------------------------------------------------- the cards

def card_nameu(st, k):
    """a card's NameU: SH-049's with the style's key, and " JFD" where Visio names its own so"""
    return f"{k['nameu']} {st.key}" + (" JFD" if st.visio else "")


def staff_tt(st):
    return st.tt


def card(st, k):
    staff = k.get("staff", False)
    if isinstance(st, ShapeMix):
        shape = SHAPES.get(k["kind"])
        st._pl = shape[2] if shape else "U.Pad"
        st._tr = shape[3] if shape else "U.Pad"
        st._tt = "U.O+U.Pad*0.5" if staff else "U.Pad*0.5"
    prompt = {l: k["prompt"][l] + ("" if k["kind"] == "Vacancy" else oc.PROMPT_DROP[l]) for l in LANGS}
    out = [GEN]
    out.append(f"# {k['name']['de']} {st.names['de']} ({st.sh} {st.names['de']}, JD49): eine Karte im Organigramm, Art {k['kind']},\n"
               f"# Variantenfarbe {k['color'] - 99}; Stil {st.names['de']}: {st.motif}.\n")
    if staff:
        out.append("# Mehrere Personen: die Überschrift (Prop.Title) fett, darunter eine Zeile je Person (Text).\n")
    out.append(f"master: {card_nameu(st, k)}\n")
    out.append(tr({l: f"{k['name'][l]} {st.names[l]}" for l in LANGS}, "name"))
    out.append(tr(prompt, "prompt"))
    out.append(tr({l: f"{plain_words(k['keywords'][l], l)}, {st.words[l]}" for l in LANGS}, "keywords"))
    if staff:
        text = {l: "{fld 0}\\n{cp 1}" + "\\n".join([oc.NAME[l]] * 3) for l in LANGS}
    else:
        text = {l: "{fld 0}\\n{cp 1}{fld 1}" for l in LANGS}
    out.append(tr(text, "text"))
    h_mm, h_in = ("30 mm", "1.2 in") if staff else ("20 mm", "0.8 in")
    qc = st.quick_colour(k)
    out.append(f"""
[Shape]
Width = 50 mm
Width.us = 2 in
Height = {h_mm}
Height.us = {h_in}
DisplayMode = 1
ObjType = 1
QuickStyleFillColor = {qc}
QuickStyleLineColor = {qc}
TxtWidth = MAX(Width-User.TL-User.TR,0.04 in)
TxtHeight = MAX(Height-User.TT-User.TB,0.04 in)
TxtPinX = User.TL+TxtWidth*0.5
TxtPinY = User.TB+TxtHeight*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
VerticalAlign = {0 if staff else 1}
""")
    if k.get("dashed"):
        out.append("# die freie Stelle: gestrichelter Rahmen (begründete Ausnahme: das Muster ist ihre Bedeutung)\n"
                   "LinePattern = 2\n")
    shown = "TRUE" if st.show else "FALSE"
    out.append(f"""
[User]
JFD_OrgKind:  Value = "{k['kind']}"
# der Stil (Organigramm › Shapes tauscht die Master gegen die eines anderen Stils derselben Art)
JFD_OrgDesign:  Value = "{st.key}"
# das Foto (Organigramm › Bild): Platzhalter{' (auf dem Zeichen des Stils: anfangs sichtbar)' if st.show else ''}
JFD_ShowPhoto:  Value = {shown}
# ob die Karte ein Foto hält (Bild einfügen / löschen): dann kein Platzhalter hinter dem Foto
JFD_OrgHasPhoto:  Value = FALSE
# der Abstand
Pad:  Value = 2 mm
      Value.us = 0.08 in
""")
    out.append(st.cells(k))
    out.append("# der Platz des Fotos (Seite, linker und unterer Rand), der freie Rand um den Text\n")
    for name, f in (("PS", st.ps), ("PL", st.pl), ("PB", st.pb_staff if staff and st.pb_staff else st.pb), ("TL", st.tl), ("TR", st.tr), ("TT", st.tt), ("TB", st.tb)):
        out.append(f"{name}:  Value = {g(f, False)}\n")
    out.append(data_sections(k))
    out.append("\n")
    out.append(st.body(k))
    parts = st.parts(k)
    if parts:
        out.append(parts)
    out.append(st.photo(k))
    return "".join(out).rstrip("\n") + "\n"


# ------------------------------------------------------------------------------- the helper shapes

# the word for "organization chart" in the keywords: SH-049's masters have it, the styles' do not (a
# search for it finds SH-049's cards first, not eleven of each; the styles are in Geschäft ›
# Organigramm and found by their own words)
CHART_WORD = T("Organigramm", "organization chart", "organigrama", "organigramma", "organigramme")


def plain_words(words, lang):
    """the keywords `words` (comma separated) without the word for organization chart"""
    return ", ".join(w.strip() for w in words.split(",") if w.strip().lower() != CHART_WORD[lang].lower())


def renamed(text, nameu, st):
    """a master text of make_orgchart's with the style's NameU and names and this script's head line"""
    lines = text.split("\n")
    out = []
    for ln in lines:
        if ln.startswith("# Erzeugt von stencils/make_orgchart.py"):
            out.append(GEN.rstrip("\n"))
        elif ln.startswith("master: "):
            out.append(f"master: {ln[8:]} {st.key}")
        elif ln.startswith("name.") and ln[5:7] in LANGS and ln[7:9] == ": ":
            out.append(f"{ln} {st.names[ln[5:7]]}")
        elif ln.startswith("keywords.") and ln[9:11] in LANGS and ln[11:13] == ": ":
            out.append(f"{ln[:13]}{plain_words(ln[13:], ln[9:11])}, {st.words[ln[9:11]]}")
        else:
            out.append(ln)
    return "\n".join(out)


def head_of(st, nameu, name, prompt, keywords, text=None, style=None):
    """the head lines of a helper shape drawn in style st: NameU and names with the style's"""
    return oc.head(f"{nameu} {st.key}", {l: f"{name[l]} {st.names[l]}" for l in LANGS}, prompt,
                   {l: f"{plain_words(keywords[l], l)}, {st.words[l]}" for l in LANGS}, text, style)


TITLE_PROMPT = T("Überschrift des Organigramms, links das Zeichen des Stils.",
                 "The heading of the organization chart with the style's emblem on its left.",
                 "El título del organigrama con el emblema del estilo a la izquierda.",
                 "Il titolo dell'organigramma con l'emblema dello stile a sinistra.",
                 "Le titre de l'organigramme avec l'emblème du style à gauche.")
TITLE_DATE_PROMPT = T("Überschrift des Organigramms, links das Zeichen des Stils, darunter das heutige Datum.",
                      "The heading of the organization chart with the style's emblem on its left, today's date below it.",
                      "El título del organigrama con el emblema del estilo a la izquierda y la fecha de hoy debajo.",
                      "Il titolo dell'organigramma con l'emblema dello stile a sinistra e la data di oggi sotto.",
                      "Le titre de l'organigramme avec l'emblème du style à gauche, la date du jour en dessous.")


def title(st, k):
    """make_orgchart's title with the style's emblem instead of the cards' edge"""
    date = k["date"]
    what = (f"# {k['name']['de']} {st.names['de']} ({st.sh}, JD49): die Überschrift eines Organigramms, Text ohne Rahmen\n"
            "# (Text Only), links mittig das Zeichen des Stils in Variantenfarbe 1 (Teile mit eigenem Kasten, Seite M).")
    master = head_of(st, k["nameu"], k["name"], TITLE_DATE_PROMPT if date else TITLE_PROMPT, k["keywords"],
                     oc.title_text(date), "Text Only")
    user = ("\n[User]\n# die Seite des Zeichens, der Abstand des Texts zu ihm, der linke Rand des Texts\n"
            f"M:  Value = Height*{0.5 if date else 0.75:g}\n"
            "Pad:  Value = 3 mm\n      Value.us = 0.12 in\n"
            "TL:  Value = User.M+User.Pad\n")
    box = ("0", "(Sheet.1!Height-Sheet.1!User.M)*0.5", "Sheet.1!User.M", "Sheet.1!User.M")
    return oc.title(k, what, master, user, "# das Zeichen des Stils\n" + boxed(st.emblem(), box, "Emblem"))


KIND = {k["kind"]: k for k in oc.KINDS}
# Mehrere Shapes: three cards from top left to bottom right, apart (left, bottom, right, top as
# parts of the box)
MULTIPLE_CARDS = [(0.0, 0.7, 0.7, 1.0), (0.15, 0.35, 0.85, 0.65), (0.3, 0.0, 1.0, 0.3)]


def marker(st, k):
    """make_orgchart's marker drawn with small cards of the style"""
    three = k["expand"] == "Three"
    out = [GEN, f"# {k['name']['de']} {st.names['de']} ({st.sh}, JD49): eine Marke, die die App beim Ablegen ersetzt "
                f"(User.JFD_OrgExpand \"{k['expand']}\")"]
    if three:
        out.append(":\n# eine Leitung und drei Positionen darunter mit Berichtslinien.  Gezeichnet als kleines Organigramm\n"
                   f"# aus Karten im Stil {st.names['de']} (jede aus Teilen mit eigenem Kasten).\n")
        cards = [(KIND["Manager"], oc.THREE_CARDS[0])] + [(KIND["Position"], c) for c in oc.THREE_CARDS[1:]]
    else:
        out.append(":\n# mehrere Positionen (Art und Anzahl wählt die App).  Gezeichnet als drei kleine Karten im Stil\n"
                   f"# {st.names['de']}, treppab versetzt ohne Überlappung (in Designs ohne Linien bleiben sie getrennt).\n")
        cards = [(KIND["Position"], c) for c in MULTIPLE_CARDS]
    out.append("# Keine Karte (kein JFD_OrgKind); ein Klick nimmt das ganze Shape (SelectMode 0).\n")
    out.append(head_of(st, k["nameu"], k["name"], k["prompt"], k["keywords"]))
    out.append(oc.marker_shape(k))
    if three:
        out.append(oc.three_lines())

    def part(base, f):
        return "0" if f == 0 else f"{base}*{f:g}"
    for i, (kind, (x0, y0, x1, y1)) in enumerate(cards, 1):
        box = (part("Sheet.1!Width", x0), part("Sheet.1!Height", y0), part("Sheet.1!Width", x1 - x0), part("Sheet.1!Height", y1 - y0))
        out.append(f"# die {i}. Karte ({kind['name']['de']})\n" + boxed(st.mini(kind), box, f"Card{i}"))
    return "".join(out).rstrip("\n") + "\n"


STENCIL = T("Organigramm-Shapes", "Organization Chart Shapes", "Formas de organigrama", "Forme per organigrammi",
            "Formes d'organigramme")


# ------------------------------------------------------------------------------- the starters
# The template Organigramm (VL-30) offers the styles Visio's starters offer (Gürtel, Münze, Kerbe,
# Shapetakulär: BELTORGCHART, CIRCULARORGCHART / HIERARCHICALORGCHART, DEPTORGCHART,
# SHAPETACULARORGCHART): the starter Beispiel (templates/orgchart/sample.starter, by hand) with the
# masters of the style, opening the style's stencil.  Written here: templates/orgchart/<name>.starter.

STARTERS = ["Belt", "Coin", "Notch", "Shape mix"]
SAMPLE = T("Beispiel", "Sample", "Ejemplo", "Esempio", "Exemple")
COLON = T(": ", ": ", ": ", ": ", " : ")
ABOUT = T("Das kleine Beispiel-Organigramm im Stil {}, zum Abwandeln.",
          "The small sample organization chart in the {} style, to adapt.",
          "El pequeño organigrama de ejemplo en el estilo {}, para adaptar.",
          "Il piccolo organigramma di esempio nello stile {}, da adattare.",
          "Le petit organigramme d'exemple dans le style {}, à adapter.")
TEMPLATE_DIR = os.path.join(HERE, "..", "templates", "orgchart")
STARTER_GEN = "# Erzeugt von stencils/make_orgstyles.py (JD49) aus sample.starter -- nicht von Hand ändern.\n"


def starter_name(st):
    """the starter's universal name: the style's folder without org_"""
    return st.folder[len("org_"):]


def starter(st, sample):
    """sample.starter with the masters of style st (its [Shapes] as they are, the cards and lines
    of orgchart now st's) and a head of its own"""
    shapes = sample[sample.index("[Shapes]"):]
    old = 'Stencil = "orgchart"; Master = "'
    out = []
    for ln in shapes.split("\n"):
        if old in ln:
            a = ln.index(old) + len(old)
            b = ln.index('"', a)
            card = next((k for k in oc.KINDS if k["nameu"] == ln[a:b]), None)
            nu = card_nameu(st, card) if card else f"{ln[a:b]} {st.key}"
            ln = f'{ln[:ln.index(old)]}Stencil = "{st.folder}"; Master = "{nu}"{ln[b + 1:]}'
        out.append(ln)
    name = starter_name(st)
    head = [STARTER_GEN,
            f"# Startdiagramm „{SAMPLE['de']}{COLON['de']}{st.names['de']}“ (VL-30, JD49): das Beispiel (sample.starter) mit den\n"
            f"# Karten und Linien im Stil {st.names['de']} ({st.sh}); die neue Zeichnung öffnet dessen Schablone.\n",
            f"starter: {name}\n", "layout: orgchart\n",
            tr({l: f"{SAMPLE[l]}{COLON[l]}{st.names[l]}" for l in LANGS}, "name"),
            tr({l: ABOUT[l].format(st.names[l]) for l in LANGS}, "description"),
            f"stencils: {st.folder}, callouts\n\n"]
    return "".join(head) + "\n".join(out)


def main():
    for st in STYLES:
        folder = os.path.join(HERE, st.folder)
        os.makedirs(folder, exist_ok=True)
        files = []

        def put(name, text):
            files.append(name)
            with open(os.path.join(folder, name + ".master"), "w", encoding="utf-8", newline="\n") as f:
                f.write(text)

        for k in oc.KINDS:
            put(k["file"], card(st, k))
        for k in oc.LINES:
            put(k["file"], renamed(oc.line(k), k["nameu"], st))
        put("team_frame", renamed(oc.team_frame(), "Team frame", st))
        for k in oc.MARKERS:
            put(k["file"], marker(st, k))
        for k in oc.TITLES:
            put(k["file"], title(st, k))
        with open(os.path.join(folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.write(GEN)
            f.write(f"# Organigramm im Stil {st.names['de']} ({st.sh}, JD49): dieselben Karten, Linien und Hilfs-Shapes wie\n"
                    "# Karten (SH-049, make_orgchart.py), anders gezeichnet.  Ablegen auf einer Karte ordnet unter; Organigramm ›\n"
                    "# Shapes wechselt den Stil.  Schnell-Shapes: die ersten sechs Karten.\n")
            f.write(f"stencil: {st.key} Organization Chart Shapes\n")
            f.write(f"file: {st.folder}\n")
            f.write(tr({l: f"{st.names[l]} – {STENCIL[l]}" for l in LANGS}, "name"))
            f.write(f"category: {CATEGORY}\n")
            f.write("masters: " + ", ".join(files) + "\n")
            f.write("quick: 6\n")
    with open(os.path.join(TEMPLATE_DIR, "sample.starter"), encoding="utf-8") as f:
        sample = f.read().replace("\r\n", "\n")
    for st in STYLES:
        if st.key in STARTERS:
            with open(os.path.join(TEMPLATE_DIR, starter_name(st) + ".starter"), "w", encoding="utf-8", newline="\n") as f:
                f.write(starter(st, sample))


if __name__ == "__main__":
    main()
