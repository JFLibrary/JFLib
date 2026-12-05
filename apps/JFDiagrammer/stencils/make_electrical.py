#!/usr/bin/env python3
# make_electrical.py -- (JD30) writes the masters of the electrical stencils "Grundlegende Elemente
# (Elektro)" (stencils/elec_basic, SH-061) and "Halbleiter" (stencils/elec_semi, SH-063) from the
# symbol tables in elec_common/*.py.  Deterministic; run it after a change there and commit what
# it writes:
#
#     python apps/JFDiagrammer/stencils/make_electrical.py
#
# Do not edit the .master files of elec_basic/ and elec_semi/ by hand (their first line says so);
# stencil.txt is written here as well.
#
# The symbols follow IEC 60617 in its DIN EN form (FEATURES.md F14), drawn anew; nothing of Visio's
# stencils is taken over.  What every master is (stencils/README.md, "Elektrotechnik"):
#
# - Drawn on a 5 mm grid: boxes are multiples of 10 mm (US: 0.4 in), the terminals lie on the box
#   edge at multiples of 5 mm from its corners, so a shape snapped by its corner or by its centre
#   puts every terminal on the grid.  A connection point sits on each terminal, its direction into
#   the shape; wires (the master "Wire", a dynamic connector without line ends) glue there.
# - Look from the design: lines from the connector list, style 2 (1 pt in the variant's colour,
#   QuickStyleLineColor 100), so they stay visible in designs without shape lines; closed bodies
#   (resistor, triangle of a diode, envelope) are filled with a light tint of the variant's colour
#   (MSOTINT 85 %); marks that the norm draws solid (arrowheads, the short plate of a cell, the
#   dot of a junction) are a part "Ink" filled in the line colour.  No fixed colours.
# - The geometry is in shares of the box: the symbol scales with the shape.
# - Text (the designation, R1, 10 kOhm) sits beside the symbol and stays upright when the shape
#   turns (TxtAngle as Visio's own electrical shapes have it); a yellow control point moves it.
# - Variants that Visio's counterparts offer in their context menu (fixed or adjustable resistor,
#   NPN or PNP, the envelope ...) are shape data (a list or a yes/no) and context menu rows, as
#   in the BPMN shapes (make_process.py): Prop.<Name>, rows with FlyoutChild below a row with the
#   list's name, Checked on the current one; the rows write INDEX(k,Prop.<Name>.Format), so the
#   choice survives a change of language; User cells read it back; the geometry follows with
#   NoShow.

import importlib
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "elec_common"))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_electrical.py (JD30) -- nicht von Hand ändern.\n"
US = 0.04  # inches per mm in the US measure: 25 mm to the inch, so the 5 mm grid is 0.2 in


# ------------------------------------------------------------------------------- numbers, formulas

def n(x):
    """a number as the master files write it"""
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def mm(x):
    return f"{n(x)} mm"


def inch(x):
    return f"{n(x * US)} in"


def tr5(key, table):
    """`key.<lang>: text` lines"""
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def cells5(name, table, indent="        "):
    """`Name.de = "..."` ... as continuation lines of a row"""
    out = []
    for l in LANGS:
        v = table[l].replace('"', '""')
        out.append(f'{indent}{name}.{l} = "{v}"\n')
    return "".join(out)


def T(de, en, es, it, fr):
    """a text in the five languages"""
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


# ------------------------------------------------------------------------------- drawing items
# Coordinates in mm inside the symbol's box (x right, y up, origin bottom left).  `show` is a
# condition in the master's cells (User.X=1 ...): the item is drawn only while it holds; items of
# one kind and condition next to each other share a geometry section.

class Path:
    """an open or closed figure: segments ("M", x, y), ("L", x, y), ("A", x, y, mx, my) (an arc
    to x, y through mx, my), and closed=True for a body"""

    def __init__(self, segs, closed=False):
        self.segs = segs
        self.closed = closed


class Item:
    def __init__(self, kind, fig, show=None):
        self.kind = kind  # "line" (no fill), "body" (tinted fill and outline), "ink" (solid, line colour)
        self.fig = fig    # Path or ("circle", cx, cy, r)
        self.show = show


def line(*pts, show=None):
    """a polyline through pts"""
    segs = [("M",) + tuple(pts[0])] + [("L",) + tuple(p) for p in pts[1:]]
    return Item("line", Path(segs), show)


def path(segs, show=None, kind="line"):
    return Item(kind, Path(segs, closed=(kind != "line")), show)


def body(*pts, show=None):
    """a closed polygon filled with the tint"""
    segs = [("M",) + tuple(pts[0])] + [("L",) + tuple(p) for p in pts[1:]]
    return Item("body", Path(segs, closed=True), show)


def rect(x0, y0, x1, y1, kind="body", show=None):
    segs = [("M", x0, y0), ("L", x1, y0), ("L", x1, y1), ("L", x0, y1)]
    return Item(kind, Path(segs, closed=True), show)


def circle(cx, cy, r, kind="body", show=None):
    return Item(kind, ("circle", cx, cy, r), show)


def ink(*pts, show=None):
    """a solid polygon in the line colour"""
    segs = [("M",) + tuple(pts[0])] + [("L",) + tuple(p) for p in pts[1:]]
    return Item("ink", Path(segs, closed=True), show)


def arrowhead(tip, frm, length=2.0, width=1.4, show=None):
    """a solid arrowhead with its tip at `tip`, pointing away from `frm`"""
    dx, dy = tip[0] - frm[0], tip[1] - frm[1]
    d = math.hypot(dx, dy)
    ux, uy = dx / d, dy / d
    bx, by = tip[0] - ux * length, tip[1] - uy * length
    h = width / 2
    return ink(tip, (bx - uy * h, by + ux * h), (bx + uy * h, by - ux * h), show=show)


def arrow(frm, tip, length=2.0, width=1.4, show=None):
    """a line from `frm` to the base of a solid arrowhead at `tip`"""
    dx, dy = tip[0] - frm[0], tip[1] - frm[1]
    d = math.hypot(dx, dy)
    base = (tip[0] - dx / d * length * 0.9, tip[1] - dy / d * length * 0.9)
    return [line(frm, base, show=show), arrowhead(tip, frm, length, width, show=show)]


def plus(cx, cy, a=1.0, show=None):
    return [line((cx - a, cy), (cx + a, cy), show=show), line((cx, cy - a), (cx, cy + a), show=show)]


def minus(cx, cy, a=1.0, show=None):
    return [line((cx - a, cy), (cx + a, cy), show=show)]


def arc(x0, y0, x1, y1, mx, my, show=None):
    """an open arc from (x0, y0) to (x1, y1) through (mx, my)"""
    return Item("line", Path([("M", x0, y0), ("A", x1, y1, mx, my)]), show)


def humps(x0, x1, y, count, up=True, show=None):
    """`count` half circles side by side from x0 to x1 on the line y (a winding)"""
    w = (x1 - x0) / count
    r = w / 2
    segs = [("M", x0, y)]
    for k in range(count):
        a = x0 + k * w
        segs.append(("A", a + w, y, a + r, y + (r if up else -r)))
    return Item("line", Path(segs), show)


def flat(items):
    out = []
    for i in items:
        if isinstance(i, list):
            out.extend(flat(i))
        else:
            out.append(i)
    return out


# ------------------------------------------------------------------------------- variants

class Choice:
    """a variant: shape data Prop.<name> (a list of `options`, or yes/no when options is None),
    a User cell <name> with its index (0, 1 ...) or 0/1, and context menu rows"""

    def __init__(self, name, label, prompt, options=None, default=0, menu=None):
        self.name = name
        self.label = label        # T(...)
        self.prompt = prompt      # T(...)
        self.options = options    # list of T(...) or None for yes/no
        self.default = default
        self.menu = menu or label  # the menu row's title (a list) or the toggle's text


ENVELOPE = Choice(
    "Envelope",
    T("Gehäuse", "Envelope", "Envolvente", "Involucro", "Enveloppe"),
    T("Der Kreis um das Bauelement (IEC 60617: darf entfallen)", "The circle around the device (IEC 60617: may be left out)",
      "El círculo alrededor del dispositivo (IEC 60617: puede omitirse)", "Il cerchio intorno al dispositivo (IEC 60617: può essere omesso)",
      "Le cercle autour du composant (CEI 60617 : peut être omis)"),
    None, 1,
    T("Gehäuse anzeigen", "Show envelope", "Mostrar envolvente", "Mostra involucro", "Afficher l'enveloppe"),
)


def envelope(default):
    c = Choice(ENVELOPE.name, ENVELOPE.label, ENVELOPE.prompt, None, default, ENVELOPE.menu)
    return c


# ------------------------------------------------------------------------------- the symbol

class Sym:
    def __init__(self, nameu, file, w, h, names, desc, keywords, pins, draw, text="top", choices=(), comment="", ref="", objtype=1, kind="symbol", extra_user=(), categories="Electrical", height=None, extra_shape=(), unit=None):
        self.nameu = nameu
        self.file = file
        self.w, self.h = w, h
        self.names = names
        self.desc = desc          # T(...): one sentence, what it is
        self.keywords = keywords  # T(...): comma separated
        self.pins = pins          # [(x, y, "L"|"R"|"U"|"D")]: the side the wire comes from
        self.draw = flat(draw)
        self.text = text          # "top", "bottom", "left", "right" or (x, y) mm
        self.choices = list(choices)
        self.comment = comment
        self.ref = ref            # the IEC 60617 reference in the comment
        self.objtype = objtype
        self.kind = kind          # "symbol", "wire", "junction"
        self.extra_user = list(extra_user)
        self.categories = categories
        # (JD35) a formula for Height (the box grows with a choice, e.g. the inputs of a gate); the
        # coordinates are then formulas too (blocks.py: yt, yb), and LockHeight is set
        self.height = height
        self.extra_shape = list(extra_shape)  # more `Cell = formula` lines for [Shape]
        # (JD35) the length formula coordinates count in: "Width" (2D, s.w mm) or, for a straight
        # 1D line (kind "line1d"), "Height" (its thickness, s.h mm)
        self.unit = unit or ("Height" if kind == "line1d" else "Width")


MENU_HINT = T(" Varianten im Kontextmenü.", " Variants in the context menu.", " Variantes en el menú contextual.",
              " Varianti nel menu contestuale.", " Variantes dans le menu contextuel.")
TEXT_TIP = T("Beschriftung verschieben", "Move the label", "Mover la etiqueta", "Sposta l'etichetta", "Déplacer l'étiquette")


def share(v, of):
    """v/of as the master files write it: a decimal when four places are exact, else the fraction
    (JD35: 25 mm of a 30 mm box is 25/30, so a terminal stays exactly on the grid)"""
    f = v / of
    if abs(round(f, 4) - f) < 1e-12:
        return n(f)
    return f"({n(v)}/{n(of)})"


def fx(s, x):
    if isinstance(x, str):
        return x  # (JD35) a formula, as it stands
    f = x / s.w
    if abs(f) < 1e-9:
        return "0"
    if abs(f - 1) < 1e-9:
        return "Width"
    return f"Width*{share(x, s.w)}"


def fy(s, y):
    if isinstance(y, str):
        return y
    f = y / s.h
    if abs(f) < 1e-9:
        return "0"
    if abs(f - 1) < 1e-9:
        return "Height"
    return f"Height*{share(y, s.h)}"


def rlen(s, r):
    """(JD35) a length in mm as a formula of the shape's unit cell (Width, or Height of a 1D line)"""
    ref = s.w if s.unit == "Width" else s.h
    return f"{s.unit}*{n(r / ref)}"


def fig_rows(s, fig):
    out = []
    if isinstance(fig, tuple) and fig[0] == "circle":
        _, cx, cy, r = fig
        if isinstance(cx, str) or isinstance(cy, str):
            # (JD35) a circle at a formula place: the radius in the unit cell
            out.append(f"Ellipse  X = {fx(s, cx)}; Y = {fy(s, cy)}; A = {fx(s, cx)}+{rlen(s, r)}; B = {fy(s, cy)}; C = {fx(s, cx)}; D = {fy(s, cy)}+{rlen(s, r)}\n")
            return out
        out.append(f"Ellipse  X = {fx(s, cx)}; Y = {fy(s, cy)}; A = {fx(s, cx + r)}; B = {fy(s, cy)}; C = {fx(s, cx)}; D = {fy(s, cy + r)}\n")
        return out
    first = None
    for seg in fig.segs:
        if seg[0] == "M":
            first = (seg[1], seg[2])
            out.append(f"MoveTo  X = {fx(s, seg[1])}; Y = {fy(s, seg[2])}\n")
        elif seg[0] == "L":
            out.append(f"LineTo  X = {fx(s, seg[1])}; Y = {fy(s, seg[2])}\n")
        elif seg[0] == "A":
            # a circular arc in mm: the axis ratio follows the box (D = Width/Height * h/w)
            if any(isinstance(v, str) for v in seg[1:]) or s.height or s.kind == "line1d":
                ratio = "1"  # (JD35) formula coordinates are lengths: the arc stays a circle
            else:
                ratio = "Width/Height" if abs(s.w - s.h) < 1e-9 else f"Width/Height*{n(s.h / s.w)}"
            out.append(f"EllipticalArcTo  X = {fx(s, seg[1])}; Y = {fy(s, seg[2])}; A = {fx(s, seg[3])}; B = {fy(s, seg[4])}; C = 0 deg; D = {ratio}\n")
    if fig.closed and first is not None:
        out.append(f"LineTo  X = {fx(s, first[0])}; Y = {fy(s, first[1])}\n")
    return out


def sections(s, items, part):
    """geometry sections of the items of one shape: lines share a section while their condition
    stays the same; every body and every ink figure is a section of its own (Visio fills the
    figures of one section as one)"""
    out = []
    prev = None
    for it in items:
        noshow = None if it.show is None else (f"NOT({it.show})" if part == 1 else f"NOT({it.show.replace('User.', 'Sheet.1!User.')})")
        if it.kind == "line" and prev is not None and prev[0] == "line" and prev[1] == it.show:
            out[-1] += "".join(fig_rows(s, it.fig))
            continue
        head = "[Geometry]\n"
        if noshow:
            head += f"NoShow = {noshow}\n"
        if it.kind == "line":
            head += "NoFill = TRUE\n"
        out.append(head + "".join(fig_rows(s, it.fig)))
        prev = (it.kind, it.show)
    return out


def text_control(s):
    """Controls.Row_1: where the text sits; beside the box by half the turned text block"""
    across = "0.5*(ABS(SIN(Angle))*TxtWidth+ABS(COS(Angle))*TxtHeight)"
    along = "0.5*(ABS(SIN(Angle))*TxtHeight+ABS(COS(Angle))*TxtWidth)"
    gap = "1 mm"
    t = s.text
    if t == "top":
        x, y = "Width*0.5", f"Height+{gap}+{across}"
    elif t == "bottom":
        x, y = "Width*0.5", f"-{gap}-{across}"
    elif t == "right":
        x, y = f"Width+{gap}+{along}", "Height*0.5"
    elif t == "left":
        x, y = f"-{gap}-{along}", "Height*0.5"
    elif t == "right_up":
        # (JD35) right and raised above the middle: clear of a wire through the middle (terminals)
        x, y = f"Width+{gap}+{along}", f"Height*0.5+0.6 mm+{across}"
    else:
        x, y = fx(s, t[0]), fy(s, t[1])
    rows = f"Row_1:  X = {x}; Y = {y}\n"
    rows += "        XDyn = Controls.Row_1; YDyn = Controls.Row_1.Y\n"
    rows += ("        XCon = (Controls.Row_1>Width/2)*2+2+IF(OR(HideText,STRSAME(SHAPETEXT(TheText),\"\")),5,0)\n"
             "        YCon = (Controls.Row_1.Y>Height/2)*2+2; CanGlue = FALSE\n")
    rows += cells5("Tip", TEXT_TIP)
    return rows


def write_master(folder, s):
    has_ink = any(i.kind == "ink" for i in s.draw)
    o = [GEN]
    for line_ in s.comment.strip().splitlines():
        o.append(f"# {line_}\n" if line_ else "#\n")
    o.append(f"master: {s.nameu}\n")
    o.append(tr5("name", s.names))
    prompts = {l: s.desc[l] + (MENU_HINT[l] if s.choices else "") for l in LANGS}
    o.append(tr5("prompt", prompts))
    o.append(tr5("keywords", s.keywords))
    if s.kind == "wire":
        o.append("style: Connector\n")
    else:
        o.append("line_style: Connector\nfill_style: Normal\ntext_style: Normal\n")
    o.append("\n[Shape]\n")
    if s.kind == "wire":
        o.append(WIRE_SHAPE)
    elif s.kind == "line1d":
        # (JD35) a straight line between its ends (no routing): the box lies on the line, its
        # height the room for the marks across it (strokes, the screen's ellipse)
        o.append("# eine gerade Leitung (1D) zwischen den Enden, kein Verbinder: die Kennzeichen sitzen in ihrer Mitte\n")
        o.append(f"BeginX = 0 mm\nBeginY = {mm(s.h / 2)}\nBeginY.us = {inch(s.h / 2)}\nEndX = {mm(s.w)}\nEndX.us = {inch(s.w)}\n"
                 f"EndY = {mm(s.h / 2)}\nEndY.us = {inch(s.h / 2)}\nHeight = {mm(s.h)}\nHeight.us = {inch(s.h)}\n")
    elif s.height:
        # (JD35) the height follows a choice (the inputs of a gate): a formula, the box locked
        o.append(f"Width = {mm(s.w)}\nWidth.us = {inch(s.w)}\nHeight = {s.height}\nLockHeight = 1\n")
    else:
        o.append(f"Width = {mm(s.w)}\nWidth.us = {inch(s.w)}\nHeight = {mm(s.h)}\nHeight.us = {inch(s.h)}\n")
    if s.kind != "wire":
        o.append("# Linie aus der Verbinder-Liste (Stil 2, Variantenfarbe), ohne Linienenden; die Fläche aus\n"
                 "# einer hellen Tönung der Variantenfarbe; die Schrift dunkel (Verbinder-Schrift 1)\n")
        o.append("QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 100\nQuickStyleFillMatrix = 1\n"
                 "QuickStyleFillColor = 100\nQuickStyleFontMatrix = 1\nBeginArrow = 0\nEndArrow = 0\n")
        if s.kind == "junction":
            o.append("FillForegnd = LineColor\nFillBkgnd = LineColor\nFillPattern = 1\n")
        else:
            o.append("FillForegnd = THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),85))\nFillBkgnd = FillForegnd\n")
        if s.objtype:
            o.append(f"ObjType = {s.objtype}\n")
        if has_ink:
            o.append("# Gruppe mit dem Teil Ink: ein Klick nimmt das ganze Symbol, die eigene Geometrie liegt hinter Ink\n"
                     "SelectMode = 0\nDisplayMode = 1\n")
        o.append("# die Beschriftung neben dem Symbol, aufrecht wie bei Visios Elektro-Shapes; die Breite mit\n"
                 "# Spielraum für die fette Schrift mancher Designs\n"
                 "TxtWidth = MAX(TEXTWIDTH(TheText)*1.15+1 mm,4 mm)\nTxtHeight = TEXTHEIGHT(TheText,TxtWidth)\n"
                 "TxtPinX = Controls.Row_1\nTxtPinY = Controls.Row_1.Y\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"
                 "TxtAngle = IF(BITXOR(FlipX,FlipY),1,-1)*Angle\n")
        for c in s.extra_shape:
            o.append(c + "\n")
    o.append("\n[User]\n")
    o.append(f'msvShapeCategories:  Value = "{s.categories}"\n')
    for ch in s.choices:
        if ch.options is None:
            o.append(f"{ch.name}:  Value = IF(Prop.{ch.name},1,0)\n")
        else:
            o.append(f"{ch.name}:  Value = MAX(0,LOOKUP(Prop.{ch.name},Prop.{ch.name}.Format))\n")
    for u in s.extra_user:
        o.append(u + "\n")
    if s.choices:
        o.append("\n[Property]\n")
        for ch in s.choices:
            if ch.options is None:
                o.append(f"{ch.name}:  Type = 3\n")
                o.append(cells5("Label", ch.label))
                o.append(cells5("Prompt", ch.prompt))
                o.append(f"        Value = {'TRUE' if ch.default else 'FALSE'}\n")
            else:
                o.append(f"{ch.name}:  Type = 1\n")
                o.append(cells5("Label", ch.label))
                o.append(cells5("Prompt", ch.prompt))
                o.append(cells5("Format", {l: ";".join(opt[l] for opt in ch.options) for l in LANGS}))
                o.append(f"        Value = INDEX({ch.default},Prop.{ch.name}.Format)\n")
        o.append("\n[Actions]\n")
        for ch in s.choices:
            if ch.options is None:
                o.append(f"{ch.name}:  Action = SETF(GETREF(Prop.{ch.name}),NOT(Prop.{ch.name}))\n")
                o.append(f"        Checked = User.{ch.name}=1\n")
                o.append(cells5("Menu", ch.menu))
            else:
                o.append(f"{ch.name}:  Action = 0\n")
                o.append(cells5("Menu", ch.menu))
                for k, opt in enumerate(ch.options):
                    o.append(f"{ch.name}{k}:  Action = SETF(GETREF(Prop.{ch.name}),\"INDEX({k},Prop.{ch.name}.Format)\")\n")
                    o.append(f"        Checked = User.{ch.name}={k}; FlyoutChild = TRUE\n")
                    o.append(cells5("Menu", opt))
    if s.kind != "wire":
        o.append("\n[Controls]\n")
        o.append(text_control(s))
    if s.pins:
        o.append("\n[Connection]\n")
        dirs = {"L": (1, 0), "R": (-1, 0), "U": (0, -1), "D": (0, 1), "C": (0, 0)}
        for p in s.pins:
            if p[0] == "raw":
                # a point whose place follows a variant: formulas for X, Y, DirX, DirY
                o.append(f"Row  X = {p[1]}; Y = {p[2]}; DirX = {p[3]}; DirY = {p[4]}\n")
                continue
            x, y, side = p[0], p[1], p[2]
            dx, dy = dirs[side]
            xs = fx(s, x) if not isinstance(x, str) else x
            ys = fy(s, y) if not isinstance(y, str) else y
            o.append(f"Row  X = {xs}; Y = {ys}; DirX = {dx}; DirY = {dy}\n")
    own = [i for i in s.draw if i.kind != "ink"]
    # bodies first, lines on top of them
    own = [i for i in own if i.kind == "body"] + [i for i in own if i.kind == "line"]
    for sec in sections(s, own, 1):
        o.append("\n" + sec)
    if has_ink:
        o.append("\n[Part Ink]\n\n[Shape]\n")
        o.append("# fest in der Linienfarbe des Symbols (Pfeilspitzen, kurze Platte, Punkte)\n"
                 "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight\nLinePattern = 1\n"
                 "FillForegnd = Sheet.1!LineColor\nFillBkgnd = Sheet.1!LineColor\nFillPattern = 1\nFillForegndTrans = 0%\n"
                 "ShdwPattern = 0\nLockTextEdit = 1\n")
        for sec in sections(s, [i for i in s.draw if i.kind == "ink"], 2):
            o.append("\n" + sec)
    text = "".join(o)
    os.makedirs(os.path.join(HERE, folder), exist_ok=True)
    with open(os.path.join(HERE, folder, s.file + ".master"), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


WIRE_SHAPE = """BeginX = 0 mm
BeginY = 0 mm
EndX = 20 mm
EndX.us = 0.8 in
EndY = 10 mm
EndY.us = 0.4 in
Width = GUARD(EndX-BeginX)
Height = GUARD(EndY-BeginY)
Angle = GUARD(0DA)
ObjType = 2
GlueType = 2
ShapeRouteStyle = 0
ConLineRouteExt = 1
ConFixedCode = 0
NoAlignBox = TRUE
DynFeedback = 2
# wie die Symbole: Linie 2 der Verbinder-Liste in der Variantenfarbe, keine Linienenden
QuickStyleType = 3
QuickStyleLineMatrix = 2
QuickStyleLineColor = 100
QuickStyleFontMatrix = 1
BeginArrow = 0
EndArrow = 0
TxtWidth = 20 mm
TxtWidth.us = 0.8 in
TxtHeight = 6 mm
TxtHeight.us = 0.24 in
TxtPinX = Controls.TextPosition
TxtPinY = Controls.TextPosition.Y
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
"""

WIRE_TAIL = """
[Geometry]
NoFill = TRUE
RelMoveTo  X = 0; Y = 0
RelLineTo  X = 0.5; Y = 0
RelLineTo  X = 0.5; Y = 1
RelLineTo  X = 1; Y = 1

[Controls]
TextPosition:  X = Width*0.5; Y = Height*0.5
        XDyn = Controls.TextPosition; YDyn = Controls.TextPosition.Y
        XCon = IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0); YCon = 0; CanGlue = FALSE
""" + cells5("Tip", T("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo", "Déplacer le texte"))


def write_wire(folder, s):
    write_master(folder, s)
    p = os.path.join(HERE, folder, s.file + ".master")
    with open(p, encoding="utf-8") as f:
        text = f.read()
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write(text + WIRE_TAIL)


# ------------------------------------------------------------------------------- the stencils

STENCILS = [
    {
        "folder": "elec_basic",
        "stencil": "Basic Electrical Elements",
        "names": T("Grundlegende Elemente (Elektro)", "Basic Elements (Electrical)", "Elementos básicos (eléctricos)",
                   "Elementi di base (elettrici)", "Éléments de base (électriques)"),
        "modules": ["sym_basic", "sym_basic2", "sym_basic3"],
        "quick": 6,
        "category": "electrical",
        "comment": "Grundlegende Elemente (SH-061, JD30): Grundbauteile für Stromlaufpläne nach IEC 60617 in der\n"
                   "DIN-EN-Fassung (F14), neu gezeichnet; dazu Leitung und Verbindungsstelle.  Geschrieben von\n"
                   "make_electrical.py aus elec_common/sym_basic*.py.",
    },
    {
        "folder": "elec_semi",
        "stencil": "Semiconductors",
        # (JD35) with the electron tubes of Visio's older form (SH-064): "Halbleiter und Röhren"
        "names": T("Halbleiter und Röhren", "Semiconductors and Tubes", "Semiconductores y válvulas", "Semiconduttori e valvole",
                   "Semi-conducteurs et tubes"),
        "modules": ["sym_semi", "sym_semi2", "sym_tubes"],
        "quick": 6,
        "category": "electrical",
        "comment": "Halbleiter und Röhren (SH-063, JD30; SH-064, JD35): Dioden, Transistoren und Thyristoren nach\n"
                   "IEC 60617-5 in der DIN-EN-Fassung (F14), neu gezeichnet, dazu die Elektronenröhren aus Visios\n"
                   "älterer Fassung (SH-064).  Geschrieben von make_electrical.py aus elec_common/sym_semi*.py und\n"
                   "sym_tubes.py.",
    },
]

# (JD35) the P3 stencils of FEATURES 4.6 (Konstruktion › Elektrotechnik): (folder, NameU, names,
# modules, quick, the SH id and a line about the content); the probe sheet's tables come first
# (sym_<x>.py), the rest follows in sym_<x>2.py
P3 = [
    ("elec_logic", "Analog and Digital Logic",
     T("Analoge und digitale Logik", "Analog and Digital Logic", "Lógica analógica y digital", "Logica analogica e digitale",
       "Logique analogique et numérique"),
     ["sym_logic", "sym_logic2"], 6, "SH-057",
     "Verknüpfungsglieder, Kippglieder und analoge Rechenglieder nach IEC 60617-12 und -13"),
    ("elec_assemblies", "Assemblies",
     T("Baugruppen (Elektro)", "Assemblies (Electrical)", "Conjuntos (eléctricos)", "Gruppi funzionali (elettrici)",
       "Ensembles fonctionnels (électriques)"),
     ["sym_assy", "sym_assy2"], 6, "SH-058",
     "Funktionsblöcke der Nachrichten- und Messtechnik (Verstärker, Gleichrichter, Umformer) nach IEC 60617"),
    ("elec_qualifying", "Qualifying Symbols",
     T("Kennzeichen und Schaltgruppen", "Qualifying Symbols", "Símbolos distintivos", "Simboli distintivi",
       "Symboles distinctifs"),
     ["sym_qual", "sym_qual2"], 6, "SH-059",
     "Kennzeichen für Schaltungen von Wicklungen, Phasen und Polarität nach IEC 60617-2 und -6"),
    ("elec_ic", "Integrated Circuits",
     T("Integrierte Schaltkreise", "Integrated Circuits", "Circuitos integrados", "Circuiti integrati", "Circuits intégrés"),
     ["sym_ic", "sym_ic2"], 6, "SH-065",
     "Bausteine und digitale Funktionsblöcke nach IEC 60617-12"),
    ("elec_maps", "Electrical Site Maps",
     T("Kraftwerke und Stationen", "Power Stations and Sites", "Centrales y estaciones", "Centrali e stazioni",
       "Centrales et postes"),
     ["sym_maps", "sym_maps2"], 6, "SH-066",
     "Kraftwerke, Umspann- und Funkstellen für Lage- und Netzpläne nach IEC 60617-11"),
    ("elec_rotating", "Rotating Machines and Mechanical Functions",
     T("Maschinen und mechanische Funktionen", "Machines and Mechanical Functions", "Máquinas y funciones mecánicas",
       "Macchine e funzioni meccaniche", "Machines et fonctions mécaniques"),
     ["sym_rot", "sym_rot2"], 6, "SH-067",
     "Drehende Maschinen, Kupplungen, Betätigungen und Wirkverbindungen nach IEC 60617-2 und -6"),
    ("elec_switches", "Switches and Relays",
     T("Schalter und Relais", "Switches and Relays", "Interruptores y relés", "Interruttori e relè", "Interrupteurs et relais"),
     ["sym_switch", "sym_switch2"], 6, "SH-068",
     "Kontakte, Schalter, Taster, Relais und Schutzgeräte nach IEC 60617-7"),
    ("elec_connectors", "Terminals and Connectors",
     T("Stecker und Klemmen", "Terminals and Connectors", "Terminales y conectores", "Morsetti e connettori",
       "Bornes et connecteurs"),
     ["sym_conn", "sym_conn2"], 6, "SH-070",
     "Klemmen, Steckverbinder, Buchsen und Steckdosen nach IEC 60617-3 und -11"),
    ("elec_telecom", "Switching and Peripheral Equipment",
     T("Vermittlung und Peripherie", "Switching and Peripheral Equipment", "Conmutación y periféricos",
       "Commutazione e periferiche", "Commutation et périphériques"),
     ["sym_tele", "sym_tele2"], 6, "SH-071",
     "Bausteine der Vermittlungs- und Speichertechnik nach IEC 60617-9 und -10"),
    ("elec_transformers", "Transformers and Windings",
     T("Transformatoren und Wicklungen", "Transformers and Windings", "Transformadores y devanados",
       "Trasformatori e avvolgimenti", "Transformateurs et enroulements"),
     ["sym_trafo", "sym_trafo2"], 6, "SH-072",
     "Transformatoren, Wandler, Drosseln und Wicklungen nach IEC 60617-6"),
    ("elec_rf", "RF and Waveguides",
     T("Hochfrequenz und Wellenleiter", "RF and Waveguides", "Alta frecuencia y guías de onda",
       "Alta frequenza e guide d'onda", "Haute fréquence et guides d'ondes"),
     ["sym_rf", "sym_rf2"], 6, "SH-073",
     "Stoßstellen, Koppler, Zirkulatoren und Resonatoren der Hochfrequenztechnik (VHF-UHF-SHF) nach IEC 60617-10"),
    ("elec_maintenance", "Maintenance Symbols",
     T("Wartungssymbole", "Maintenance Symbols", "Símbolos de mantenimiento", "Simboli di manutenzione",
       "Symboles de maintenance"),
     ["sym_maint", "sym_maint2"], 4, "SH-074",
     "Blöcke und Signalpfeile für Wartungs- und Funktionspläne, IEC-60617-Entsprechungen statt IEEE 315"),
    ("elec_paths", "Transmission Paths",
     T("Leitungen und Übertragungswege", "Transmission Paths", "Líneas y vías de transmisión", "Linee e vie di trasmissione",
       "Lignes et voies de transmission"),
     ["sym_paths", "sym_paths2"], 6, "SH-075",
     "Leiterarten als gerade Leitungen (Leitergruppe, geschirmt, verdrillt, Kabel, koaxial) nach IEC 60617-3"),
]

for folder, nameu, names, modules, quick, sh, what in P3:
    STENCILS.append({
        "folder": folder,
        "stencil": nameu,
        "names": names,
        "modules": modules,
        "quick": quick,
        "category": "electrical",
        "comment": f"{names['de']} ({sh}, JD35): {what},\nin der DIN-EN-Fassung (F14), neu gezeichnet.  Geschrieben von make_electrical.py aus\n"
                   f"elec_common/{', '.join(m + '.py' for m in modules)}.",
    })


BROKEN = []  # (JD35) modules that did not load: main() ends with exit code 1


def symbols_of(st):
    """the symbols of a stencil's modules in order, wire and junction last; (mod, sym) pairs.  A
    module that is missing or does not load is left out with a message (while several people
    draw, one broken table stops nobody)"""
    out = []
    ok = True
    for mod in st["modules"]:
        if not os.path.exists(os.path.join(HERE, "elec_common", mod + ".py")):
            print(f"{st['folder']}: Modul {mod} fehlt, uebersprungen")
            ok = False
            continue
        try:
            m = importlib.import_module(mod)
        except Exception as e:  # noqa: BLE001 -- report and go on
            print(f"FEHLER {st['folder']}: Modul {mod} laedt nicht: {e!r}")
            ok = False
            BROKEN.append(mod)
            continue
        out.extend((mod, x) for x in m.SYMBOLS)
    out.sort(key=lambda p: p[1].kind in ("wire", "junction"))
    return out, ok


def main():
    # python make_electrical.py [MODULE ...]: with modules, only their masters are written (and
    # stencil.txt); without, all of them, and masters no table names any more go
    only = set(sys.argv[1:])
    for st in STENCILS:
        folder = st["folder"]
        d = os.path.join(HERE, folder)
        pairs, complete = symbols_of(st)
        syms = [x for _, x in pairs]
        if not syms:
            # (JD35) no table yet: no folder (a stencil without masters does not build)
            print(f"{folder}: noch keine Symbole, keine Schablone")
            continue
        if only and not only & set(st["modules"]):
            # (JD35) only the stencils of the modules named: several people draw at once, a run for
            # one table must not rewrite another stencil while its table is half done
            continue
        os.makedirs(d, exist_ok=True)
        seen = set()
        for s in syms:
            if s.file in seen or s.nameu in seen:
                raise SystemExit(f"{folder}: doppelt {s.file} / {s.nameu}")
            seen.add(s.file)
            seen.add(s.nameu)
        if not only and complete:
            for f in os.listdir(d):
                if f.endswith(".master") and f[:-7] not in seen:
                    os.remove(os.path.join(d, f))
        for mod, s in pairs:
            if only and mod not in only:
                continue
            if s.kind == "wire":
                write_wire(folder, s)
            else:
                write_master(folder, s)
        head = GEN + "".join(f"# {l}\n" for l in st["comment"].splitlines())
        head += f"stencil: {st['stencil']}\nfile: {folder}\n" + tr5("name", st["names"])
        head += f"category: {st.get('category', 'engineering')}\n"
        head += "masters: " + ", ".join(s.file for s in syms) + "\n"
        head += f"quick: {min(st['quick'], len(syms))}\n"
        with open(os.path.join(d, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.write(head)
        print(f"{folder}: {len(syms)} masters")


if __name__ == "__main__":
    main()
    if BROKEN:
        print(f"FEHLER: {len(BROKEN)} Modul(e) laden nicht: {', '.join(BROKEN)}")
        sys.exit(1)
