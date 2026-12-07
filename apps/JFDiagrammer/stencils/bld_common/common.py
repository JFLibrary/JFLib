#!/usr/bin/env python3
# bld_common/common.py -- (JD45) shared helpers of the building, security and factory stencils (Weitere
# Shapes › Pläne und Grundrisse › Gebäude und Sicherheit, category `building`).  Not a generator itself:
# make_building.py writes the masters from the tables bld_common/sym_*.py, which use these helpers.
#
# Four kinds of masters (stencils/README.md, "Gebäude, Sicherheit und Fabrik (JD45)"):
#
# - real(...): things in top view in real size (stairs, lifts, sanitary objects, machines, racks,
#   vehicles, evidence): master pages at 1:50 (scale:), Width and Height in drawing millimetres (US: the
#   same length in inches), every part a proportion of the box so it stretches; fill, line and text from
#   the design (Normal) like the furniture of JD31.  Surfaces side by side with a joint of 1 mm on paper
#   (User.J), never on top of each other (Visio fills even-odd); a surface that must lie on another goes
#   into a part (part_fill).  Real-size things that draw paper-size marks (an arrow, a camera) use User.S.
# - paper(...): plan symbols in paper size (outlines are sections with NoFill, marks filled in the line colour) (security, access control, video, fire detection): the master
#   page 1:1, sizes in paper millimetres (US: mm / 25 inches); on a plan of 1:50 or 1:100 they keep their
#   size on paper (Visio's rule of eight, instance::place).  Line symbols as the installation symbols of
#   JD31 (SH-E03): line style Connector, QuickStyleType 3, line matrix 2, line colour 100, so they show in
#   every design; the wall (or the ceiling) is at the bottom of the box: connection point 1 ("Wand") in
#   the middle of the bottom edge, point 2 in the middle.
# - fire(...): the fire detection symbols (SH-163) as paper symbols in safety red (fixed: plans of
#   the fire brigade after DIN 14095 show the fire protection in red, DIN 14034-6), white ground.
# - pin(...): the pins of the points of interest (SH-189): a square tile on a pointer whose tip is the
#   location (LocPin), the tile in the variant colour of the design (safety tiles in the safety colours
#   of ISO 3864-1), an own pictogram in the part Pictogram (the user's decision of JD31 and JD34: own
#   pictograms, no tracing of ISO 7001/7010).

import math
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import plans_common as PC  # noqa: E402
from plans_common import (Master, LANGS, q, n, moveto, lineto, arcto, earcto, ellipse, circle, rect, poly, seg, W, H,  # noqa: E402,F401
                          DARK, LIGHT, SLATE)

PC.TAG = "JD45"
GEN = "make_building.py"

GREEN, RED, BLACK, WHITE, YELLOW = "#237F52", "#C1121C", "#1E1E1E", "#FFFFFF", "#F9A800"

S_CELL = ("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit (Marken in Papiergröße)")
J_CELL = ("J", "1 mm*User.S", "0.04 in*User.S", "Fuge zwischen Flächen, 1 mm auf dem Papier")


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def more(a, b):
    """two keyword lists joined"""
    return {l: a[l] + ", " + b[l] for l in LANGS}


def PL(mm_, us=None):
    """a length on paper (metric, US) with US = mm / 25 inches unless given"""
    if us is None:
        us = mm_ / 25.0
    return (f"{n(mm_)} mm", f"{n(us)} in")


def RL(mm_):
    """a real length (metric, US) with US = mm / 25.4 inches"""
    return (f"{n(mm_)} mm", f"{n(mm_ / 25.4)} in")


def pS(mm_, us=None):
    """a paper length inside a real-size shape: k mm*User.S (metric, US)"""
    if us is None:
        us = mm_ / 25.0
    return (f"{n(mm_)} mm*User.S", f"{n(us)} in*User.S")


def F(x, y):
    """a point in fractions of the box"""
    return (W(x), H(y))


def P(pts, holes=()):
    """a filled figure in fractions of the box (rows), with holes"""
    rows = poly([F(x, y) for x, y in pts])
    for h in holes:
        rows += poly([F(x, y) for x, y in h])
    return rows


def box(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def R(x0, y0, x1, y1, holes=()):
    return P(box(x0, y0, x1, y1), holes)


def C(cx, cy, r):
    """a disc; both radii from the width, so it stays round on a square box"""
    return [ellipse(W(cx), H(cy), W(r), W(r))]


def E(cx, cy, rx, ry):
    """an ellipse in fractions of width and height"""
    return [ellipse(W(cx), H(cy), W(rx), H(ry))]


def path(pts):
    """an open line through points in fractions of the box"""
    return [moveto(*F(*pts[0]))] + [lineto(*F(x, y)) for x, y in pts[1:]]


def arc_pts(cx, cy, rx, ry, a0, a1, k=12):
    """points on an elliptical arc (fractions), a0..a1 in degrees"""
    return [(cx + rx * math.cos(math.radians(a0 + (a1 - a0) * i / k)), cy + ry * math.sin(math.radians(a0 + (a1 - a0) * i / k)))
            for i in range(k + 1)]


def rotated(pts, deg, c=(0.5, 0.5)):
    a = math.radians(deg)
    ca, sa = math.cos(a), math.sin(a)
    return [(c[0] + (x - c[0]) * ca - (y - c[1]) * sa, c[1] + (x - c[0]) * sa + (y - c[1]) * ca) for x, y in pts]


def mirrored(right):
    """a figure symmetric to x = 0.5 from its right half (from the top down to the axis)"""
    return right + [(1 - x, y) for x, y in reversed(right) if x != 0.5]


# ------------------------------------------------------------------------------- master factories

def real(file, name_u, names, prompts, keywords, comment, w, h, text=None, scale="1:50", joint=True, users=()):
    """a thing in top view in real size (w x h drawing mm at 1:50): fill, line and text from the design"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, scale=scale, text=text)
    m.kind = "real"
    m.cells(Width=RL(w), Height=RL(h))
    rows = [S_CELL] + ([J_CELL] if joint else []) + list(users)
    m.user(rows)
    return m


def paper(file, name_u, names, prompts, keywords, comment, w=8, h=8, text=None, points=None, users=()):
    """a plan symbol in paper size, a line symbol as the installation symbols of JD31 (see the head)"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text,
               line_style="Connector", fill_style="Normal", text_style="Normal")
    m.kind = "paper"
    m.cells(Width=PL(w), Height=PL(h), QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100",
            QuickStyleFillMatrix="100", QuickStyleFontMatrix="1", FillForegnd="LineColor", FillBkgnd="LineColor", ShdwPattern="0")
    m.connections(points or [("Width*0.5", "0", "0", "1"), ("Width*0.5", "Height*0.5")])
    if users:
        m.user(list(users))
    return m


def fire(file, name_u, names, prompts, keywords, comment, w=8, h=8, text=None, points=None, users=()):
    """a fire detection symbol in paper size: red line, white ground, red marks (fixed, see the head)"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text)
    m.kind = "fire"
    m.cells(Width=PL(w), Height=PL(h), LineColor=RED, LineWeight="0.5 pt", LinePattern="1", FillForegnd=WHITE, FillBkgnd=WHITE,
            FillPattern="1", ShdwPattern="0", DisplayMode="1", SelectMode="0")
    m.connections(points or [("Width*0.5", "0", "0", "1"), ("Width*0.5", "Height*0.5")])
    m.user([S_CELL] + list(users))
    return m


def symbol_text_below(m, width=24, size="6 pt", color=None):
    """the shape's text under the symbol (paper size, centred)"""
    m.cells(TxtPinX="Width*0.5", TxtPinY=("-0.5 mm", "-0.02 in"), TxtWidth=PL(width), TxtHeight=PL(4),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight", VerticalAlign="0", TxtAngle="IF(BITXOR(FlipX,FlipY),1,-1)*Angle")
    m.chars([{"Size": size, "Color": color} if color else {"Size": size}])


# ------------------------------------------------------------------------------- parts

PART_HEAD = "\n[Shape]\n"


def part_cells(fill=None, line=None, transform=None, extra=None):
    """the [Shape] head of a part: fill colour (a formula or #RRGGBB, or None: from the design), no line
    unless `line`; transform: dict of PinX/PinY/Width/Height/LocPinX/LocPinY formulas"""
    s = PART_HEAD
    for k, v in (transform or {}).items():
        s += f"{k} = {v}\n"
    if fill is not None:
        s += f"FillForegnd = {fill}\nFillBkgnd = {fill}\nFillPattern = 1\n"
    if line is None:
        s += "LinePattern = 0\n"
    elif line is not True:
        s += f"LineColor = {line}\n"
    for k, v in (extra or {}).items():
        s += f"{k} = {v}\n"
    return s


def split_holes(rows):
    """a figure with more than one hole as one Geometry section per sub-path (JD31's Visio check: Visio
    fills a section's sub-paths as one path whose jumps are edges)"""
    subs = []
    for r in rows:
        if r.startswith("MoveTo") or not subs:
            subs.append([r])
        else:
            subs[-1].append(r)
    return subs if len(subs) > 2 else [rows]


def pieces_text(pieces, nofill=False):
    """[Geometry] sections of filled pieces (rows, comment) without line"""
    s = ""
    for rows, com in pieces:
        for k, sub in enumerate(split_holes(rows)):
            note = com if k == 0 else None
            s += (f"\n# {note}\n" if note else "\n") + "[Geometry]\n" + ("NoFill = TRUE\n" if nofill else "NoLine = TRUE\n") + "".join(sub)
    return s


def part_fill(m, name, color, pieces, transform=None):
    """a part of filled pieces in one colour, no line"""
    m.part(name, part_cells(fill=color, transform=transform) + pieces_text(pieces))


# ------------------------------------------------------------------------------- shape data and actions

def prop(name, typ, label, prompt, value=None, value_us=None, fmt=None, fmt_us=None, invisible=False):
    """a [Property] row of the master shape (label, prompt and a list in five languages)"""
    pad = " " * (len(name) + 2)
    s = f"{name}: Type = {typ}\n"
    for l in LANGS:
        s += f"{pad}Label.{l} = {q(label[l])}\n"
    for l in LANGS:
        s += f"{pad}Prompt.{l} = {q(prompt[l])}\n"
    if isinstance(fmt, dict):
        for l in LANGS:
            s += f"{pad}Format.{l} = {q(fmt[l])}\n"
    elif fmt is not None:
        s += f"{pad}Format = {fmt}\n"
    if fmt_us is not None:
        s += f"{pad}Format.us = {fmt_us}\n"
    if isinstance(value, dict):
        for l in LANGS:
            s += f"{pad}Value.{l} = {q(value[l])}\n"
    elif value is not None:
        s += f"{pad}Value = {value}\n"
    if value_us is not None:
        s += f"{pad}Value.us = {value_us}\n"
    if invisible:
        s += f"{pad}Invisible = TRUE\n"
    return s


def props(m, rows):
    m.raw("[Property]\n" + "".join(rows))


def list_prop_actions(m, name, label, items, user):
    """a list in the shape data (Prop.<name>, items in five languages) and the same list as a submenu of
    the context menu; `user` the User cell with the chosen index (0 ...)"""
    acts = [{"name": name, "menu": label}]
    count = len(items["de"].split(";"))
    for i in range(count):
        acts.append({"name": f"{name}{i}", "action": f'SETF(GETREF(Prop.{name}),"INDEX({i},Prop.{name}.Format)")',
                     "checked": f"User.{user}={i}", "flyout": True, "menu": {l: items[l].split(";")[i] for l in LANGS}})
    return acts


def toggle_action(name, menu, prop_name):
    return {"name": name, "action": f"SETF(GETREF(Prop.{prop_name}),NOT(Prop.{prop_name}))", "checked": f"Prop.{prop_name}", "menu": menu}


def add_user(m, rows):
    """more rows into the master's [User] section (one is made if there is none); rows as for Master.user"""
    for i, s in enumerate(m.sections):
        if s.startswith("[User]"):
            extra = ""
            for r in rows:
                name, value = r[0], r[1]
                us = r[2] if len(r) > 2 else None
                com = r[3] if len(r) > 3 else None
                if com:
                    extra += f"# {com}\n"
                extra += f"{name}: Value = {value}\n"
                if us is not None:
                    extra += f"{' ' * (len(name) + 2)}Value.us = {us}\n"
            m.sections[i] = s.rstrip("\n") + "\n" + extra
            return m
    return m.user(rows)


def copy_of(m, note, file=None, name_u=None, names=None):
    """a master of another generator taken into a JD45 stencil (same drawing, a note in the head)"""
    m.comment = (m.comment.rstrip("\n") + "\n" + note).strip("\n")
    if file:
        m.file = file
    if name_u:
        m.name_u = name_u
    if names:
        m.names = names
    return m


def line_only(m):
    """a shape of lines only (a body outline): its line from the connector list of the design, so it shows in
    designs without shape lines (Kontrast), like the pure line shapes of JD26 (stencils/README.md, Stilregeln)"""
    m.line_style, m.fill_style, m.text_style = "Connector", "Normal", "Normal"
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", QuickStyleFontMatrix="1")
    return m


def number_fields(m, rows):
    """a [Field] section whose rows are plain numbers: rows (value, value_us or None, format).  A length is shown as
    a number of cm (US: inches), formula / (10 mm) or / (1 in), not as a field with a unit: Visio 16 shows such a field
    in the drawing's unit (mm) once the formula recalculates (Visio counter-check JD45: "17,5/350" after the risers
    changed)"""
    out = "[Field]\n"
    for value, value_us, fmt in rows:
        out += f"Row  Value = {value}; Format = {fmt}; Type = 2\n"
        if value_us is not None:
            out += f"     Value.us = {value_us}\n"
    m.raw(out)


def cm(formula):
    """a length formula as a number of cm (metric) and of inches (US)"""
    return (f"({formula})/(10 mm)", f"({formula})/(1 in)")


# ------------------------------------------------------------------------------- compact real-size objects

REAL_TAIL = kw("in echter Größe", "in real size", "a tamaño real", "in scala reale", "en taille réelle")


def obj(file, name_u, names, what, keywords, comment, w, h, filled=(), lines=(), text=None, points=None, extra=None):
    """a thing in top view in real size from its pieces: `filled` (rows, comment) are surfaces side by side
    (fill and line from the design), `lines` (rows, comment) open lines; the prompt is "<what>, in real size"
    and the connection points are the middles of the sides unless given"""
    prompts = {l: f"{what[l]}, {REAL_TAIL[l]}." for l in LANGS}
    m = real(file, name_u, names, prompts, keywords, comment, w, h, text=text)
    m.connections(points or [("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    if extra:
        extra(m)
    for rows, com in filled:
        for k, sub in enumerate(split_holes(rows)):
            m.geom(sub, comment=com if k == 0 else None)
    for rows, com in lines:
        m.geom(rows, nofill=True, comment=com)
    return m
