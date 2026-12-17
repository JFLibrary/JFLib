#!/usr/bin/env python3
# make_pid.py -- (JD38) writes the masters of the process engineering stencils (Weitere Shapes ›
# Konstruktion › Verfahrenstechnik, FEATURES.md 4.6, SH-085 to SH-092) from the symbol tables in
# pid_common/sym_*.py.  Deterministic; run it after a change there and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_pid.py [MODULE ...]
#
# Do not edit the .master files of the pid_* folders by hand (their first line says so); stencil.txt
# is written here as well.  With module names only their masters (and stencil.txt) are written.
#
# The symbols follow ISO 10628-2 (equipment, valves, pipes) and ISA 5.1 / IEC 62424 (instruments),
# drawn anew; nothing of Visio's stencils is taken over (FEATURES.md F2).  What every master is
# (stencils/README.md, "Verfahrenstechnik (JD38)"):
#
# - Drawn on a 5 mm grid: boxes are multiples of 10 mm (US: 0.4 in, 25 mm to the inch), the
#   connection points (nozzles, the ends of a valve) lie on the box edge at multiples of 5 mm from
#   its corners, so a shape snapped by its corner or its centre puts every nozzle on the grid.
#   A connection point's direction points into the shape; pipes glue there.
# - Look from the design, as the electrical symbols (make_electrical.py): lines from the
#   connector list (style 2, 1 pt in the variant's colour), closed bodies filled with a light tint
#   of that colour (MSOTINT 85 %), what the norm draws solid in the part "Ink" in the line colour.
#   No fixed colours.  Dashed lines inside a symbol are geometry (short strokes), so they stay
#   dashed in every design.
# - The geometry is in shares of the box: the symbol scales with the shape.
# - Text (the item's tag, B 101, P 101) sits beside the symbol and stays upright when the shape
#   turns; a yellow control point moves it.  Instruments show their identification letters and
#   loop number from shape data in text fields.
# - Pipes are dynamic connectors that a dropped valve splits (ShapeSplittable); valves, fittings
#   and inline instruments split the pipe they are dropped on (ShapeSplit, Visio's own mechanism,
#   diagram_core::autoconn) and sit in it (User.JFD_InLine).
# - Variants that Visio's counterparts offer ("wählbar") are shape data and context menu rows as
#   in the BPMN and electrical shapes: Prop.<Name>, rows with FlyoutChild below a row with the
#   list's name, Checked on the current one; the rows write INDEX(k,Prop.<Name>.Format), so the
#   choice survives a change of language; User cells read it back; the geometry follows with
#   NoShow.

import importlib
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "pid_common"))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_pid.py (JD38) -- nicht von Hand ändern.\n"
US = 0.04  # inches per mm in the US measure: 25 mm to the inch, so the 5 mm grid is 0.2 in


# ------------------------------------------------------------------------------- numbers, texts

def n(x):
    """a number as the master files write it (a share that four places do not hold exactly is
    written as a fraction)"""
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    if s in ("-0", ""):
        return "0"
    if abs(float(s) - x) > 1e-9:
        for d in (3, 6, 7, 9, 11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 23, 24, 26, 27, 28, 29, 30, 32, 35, 36, 40, 45, 48, 60, 64, 70, 80, 90, 120):
            k = round(x * d)
            if abs(k / d - x) < 1e-9:
                return f"({k}/{d})"
    return s


def mm(x):
    return f"{n(x)} mm"


def inch(x):
    return f"{n(x * US)} in"


def T(de, en, es, it, fr):
    """a text in the five languages"""
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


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


# ------------------------------------------------------------------------------- drawing items
# Coordinates in mm inside the symbol's box (x right, y up, origin bottom left).  `show` is a
# condition in the master's cells (User.X=1 ...): the item is drawn only while it holds; lines of
# one condition next to each other share a geometry section.

class Path:
    """an open or closed figure: segments ("M", x, y), ("L", x, y), ("A", x, y, mx, my) (a
    circular arc to x, y through mx, my), ("E", x, y, mx, my, ratio) (an elliptical arc, its
    axes along x and y, `ratio` = width / height of the ellipse); closed=True for a body"""

    def __init__(self, segs, closed=False):
        self.segs = segs
        self.closed = closed


class Item:
    def __init__(self, kind, fig, show=None):
        # "line" (no fill), "body" (tinted fill and outline), "ink" (solid, line colour: part Ink, on
        # top), "cover" (tinted and outlined like a body, but in the part Cover above the shape's own
        # geometry: a body that overlaps others -- Visio fills all sections of one shape together by
        # the even-odd rule, so overlapping bodies of one shape would cut holes)
        self.kind = kind
        self.fig = fig    # Path, ("circle", cx, cy, r) or ("ellipse", cx, cy, rx, ry)
        self.show = show


def flat(items):
    out = []
    for i in items:
        if isinstance(i, (list, tuple)) and not isinstance(i, Item):
            out.extend(flat(i))
        elif i is not None:
            out.append(i)
    return out


def _poly(pts):
    return [("M",) + tuple(pts[0])] + [("L",) + tuple(p) for p in pts[1:]]


def line(*pts, show=None):
    """a polyline through pts"""
    return Item("line", Path(_poly(pts)), show)


def body(*pts, show=None):
    """a closed polygon filled with the tint"""
    return Item("body", Path(_poly(pts), closed=True), show)


def ink(*pts, show=None):
    """a solid polygon in the line colour"""
    return Item("ink", Path(_poly(pts), closed=True), show)


def path(segs, kind="line", show=None):
    return Item(kind, Path(segs, closed=(kind != "line")), show)


def rect(x0, y0, x1, y1, kind="body", show=None):
    return Item(kind, Path(_poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), closed=(kind != "line")), show)


def circle(cx, cy, r, kind="body", show=None):
    return Item(kind, ("circle", cx, cy, r), show)


def ellipse(cx, cy, rx, ry, kind="body", show=None):
    return Item(kind, ("ellipse", cx, cy, rx, ry), show)


def arc(x0, y0, x1, y1, mx, my, show=None):
    """an open circular arc from (x0, y0) to (x1, y1) through (mx, my)"""
    return Item("line", Path([("M", x0, y0), ("A", x1, y1, mx, my)]), show)


def dashed(p0, p1, dash=1.5, gap=1.0, show=None):
    """a dashed straight line as strokes (one line item, a MoveTo per stroke): dashed in every
    design, whatever its line pattern"""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    d = math.hypot(dx, dy)
    if d < 1e-9:
        return None
    ux, uy = dx / d, dy / d
    # strokes of `dash` with gaps, both ends a stroke; the gaps stretch to fit
    k = max(1, int((d + gap) // (dash + gap)))
    g = (d - k * dash) / (k - 1) if k > 1 else 0.0
    segs = []
    t = 0.0
    for _ in range(k):
        a = (p0[0] + ux * t, p0[1] + uy * t)
        b = (p0[0] + ux * (t + dash), p0[1] + uy * (t + dash))
        segs += [("M", round(a[0], 4), round(a[1], 4)), ("L", round(b[0], 4), round(b[1], 4))]
        t += dash + g
    return Item("line", Path(segs), show)


def arrowhead(tip, frm, length=2.0, width=1.4, show=None):
    """a solid arrowhead with its tip at `tip`, pointing away from `frm`"""
    dx, dy = tip[0] - frm[0], tip[1] - frm[1]
    d = math.hypot(dx, dy)
    ux, uy = dx / d, dy / d
    bx, by = tip[0] - ux * length, tip[1] - uy * length
    h = width / 2
    return ink(tip, (round(bx - uy * h, 4), round(by + ux * h, 4)), (round(bx + uy * h, 4), round(by - ux * h, 4)), show=show)


def arrow(frm, tip, length=2.0, width=1.4, show=None):
    """a line from `frm` to the base of a solid arrowhead at `tip`"""
    dx, dy = tip[0] - frm[0], tip[1] - frm[1]
    d = math.hypot(dx, dy)
    base = (round(tip[0] - dx / d * length * 0.9, 4), round(tip[1] - dy / d * length * 0.9, 4))
    return [line(frm, base, show=show), arrowhead(tip, frm, length, width, show=show)]


def zigzag(x0, x1, y, count, amp, show=None):
    """a zigzag line from (x0, y) to (x1, y) with `count` peaks of height `amp`"""
    pts = [(x0, y)]
    w = (x1 - x0) / (2 * count)
    for k in range(2 * count):
        pts.append((round(x0 + w * (k + 0.5), 4), y + (amp if k % 2 == 0 else -amp)))
    pts.append((x1, y))
    return line(*pts, show=show)


# stroke letters for marks inside symbols (M motor, S solenoid ...): polylines in a cell of
# width 1 x height 1.4, origin bottom left
_LETTERS = {
    "M": [[(0, 0), (0, 1.4), (0.5, 0.6), (1, 1.4), (1, 0)]],
    "S": [[(1, 1.25), (0.8, 1.4), (0.2, 1.4), (0, 1.2), (0, 0.9), (0.2, 0.7), (0.8, 0.7), (1, 0.5), (1, 0.2), (0.8, 0), (0.2, 0), (0, 0.15)]],
    "E": [[(1, 1.4), (0, 1.4), (0, 0), (1, 0)], [(0, 0.7), (0.8, 0.7)]],
    "H": [[(0, 0), (0, 1.4)], [(1, 0), (1, 1.4)], [(0, 0.7), (1, 0.7)]],
    "P": [[(0, 0), (0, 1.4), (0.8, 1.4), (1, 1.2), (1, 0.9), (0.8, 0.7), (0, 0.7)]],
    "T": [[(0, 1.4), (1, 1.4)], [(0.5, 1.4), (0.5, 0)]],
    "L": [[(0, 1.4), (0, 0), (1, 0)]],
    "F": [[(1, 1.4), (0, 1.4), (0, 0)], [(0, 0.7), (0.8, 0.7)]],
    "W": [[(0, 1.4), (0.25, 0), (0.5, 0.8), (0.75, 0), (1, 1.4)]],
    "X": [[(0, 0), (1, 1.4)], [(0, 1.4), (1, 0)]],
    "I": [[(0.5, 0), (0.5, 1.4)]],
    "A": [[(0, 0), (0.5, 1.4), (1, 0)], [(0.2, 0.55), (0.8, 0.55)]],
    "D": [[(0, 0), (0, 1.4), (0.6, 1.4), (1, 1.0), (1, 0.4), (0.6, 0), (0, 0)]],
    "C": [[(1, 1.2), (0.8, 1.4), (0.2, 1.4), (0, 1.2), (0, 0.2), (0.2, 0), (0.8, 0), (1, 0.2)]],
}


def letters(text, x, y, h, align="c", show=None):
    """stroke letters `text`, `h` mm high, x the middle ("c") or the left edge ("l"), y the base"""
    w = h / 1.4
    gap = w * 0.35
    total = len(text) * w + (len(text) - 1) * gap
    x0 = x - total / 2 if align == "c" else x
    out = []
    for i, ch in enumerate(text):
        for stroke in _LETTERS[ch]:
            pts = [(round(x0 + i * (w + gap) + px * w, 4), round(y + py * w, 4)) for px, py in stroke]
            out.append(line(*pts, show=show))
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


class Data:
    """a shape data row that is no variant (an instrument's letters, a pipe's nominal size): its
    type (0 text, 2 number), label and prompt, the value"""

    def __init__(self, name, label, prompt, value='""', typ=0, fmt=None):
        self.name = name
        self.label = label
        self.prompt = prompt
        self.value = value
        self.typ = typ
        self.fmt = fmt


# ------------------------------------------------------------------------------- the symbol

class Sym:
    """one master.  kind: "symbol" (equipment), "inline" (a valve or fitting that sits in a pipe:
    ShapeSplit), "instrument" (an ISA bubble with its letters in fields), "pipe" (a dynamic
    connector), "note" (a text shape)"""

    def __init__(self, nameu, file, w, h, names, desc, keywords, pins, draw, text="right", choices=(), comment="",
                 objtype=1, kind="symbol", extra_user=(), extra_shape=(), data=(), fields=None, categories="Process",
                 font=None, controls=None, raw="", halign=1):
        self.nameu = nameu
        self.controls = controls  # rows of [Controls] instead of the label's control point (a callout's pointer)
        self.raw = raw            # text appended to the master as it is (a part with its own text)
        self.halign = halign      # HorzAlign of the text with `font` (0 left, 1 centred)
        self.file = file
        self.w, self.h = w, h
        self.names = names
        self.desc = desc          # T(...): one sentence, what it is
        self.keywords = keywords  # T(...): comma separated
        self.pins = pins          # [(x, y, "L"|"R"|"U"|"D")]: the side the pipe comes from
        self.draw = flat(draw)
        self.text = text          # "top", "bottom", "left", "right", "inside" or (x, y) mm
        self.choices = list(choices)
        self.comment = comment
        self.objtype = objtype
        self.kind = kind
        self.extra_user = list(extra_user)
        self.extra_shape = list(extra_shape)
        self.data = list(data)
        self.fields = fields      # (text with {fld N}, [field rows]) for instruments
        self.categories = categories
        self.font = font          # a font size in pt for text inside the symbol


MENU_HINT = T(" Varianten im Kontextmenü.", " Variants in the context menu.", " Variantes en el menú contextual.",
              " Varianti nel menu contestuale.", " Variantes dans le menu contextuel.")
TEXT_TIP = T("Beschriftung verschieben", "Move the label", "Mover la etiqueta", "Sposta l'etichetta", "Déplacer l'étiquette")


def fx(s, x):
    if isinstance(x, str):
        return x
    f = x / s.w
    if abs(f) < 1e-9:
        return "0"
    if abs(f - 1) < 1e-9:
        return "Width"
    return f"Width*{n(f)}"


def fy(s, y):
    if isinstance(y, str):
        return y
    f = y / s.h
    if abs(f) < 1e-9:
        return "0"
    if abs(f - 1) < 1e-9:
        return "Height"
    return f"Height*{n(f)}"


def _ratio(s, r):
    """D of an EllipticalArcTo: the ellipse's width / height (Visio's ratio in the shape's own
    scale): r in mm, the box's aspect taken out"""
    k = r * s.h / s.w
    if abs(k - 1) < 1e-9:
        return "Width/Height"
    return f"Width/Height*{n(k)}"


def fig_rows(s, fig):
    out = []
    if isinstance(fig, tuple) and fig[0] == "circle":
        _, cx, cy, r = fig
        if any(isinstance(v, str) for v in (cx, cy, r)):
            # centre and radius as formulas (a callout's dot at its pointer)
            a_, d_ = f"{fx(s, cx)}+{r if isinstance(r, str) else mm(r)}", f"{fy(s, cy)}+{r if isinstance(r, str) else mm(r)}"
            out.append(f"Ellipse  X = {fx(s, cx)}; Y = {fy(s, cy)}; A = {a_}; B = {fy(s, cy)}; C = {fx(s, cx)}; D = {d_}\n")
            return out
        out.append(f"Ellipse  X = {fx(s, cx)}; Y = {fy(s, cy)}; A = {fx(s, cx + r)}; B = {fy(s, cy)}; C = {fx(s, cx)}; D = {fy(s, cy + r)}\n")
        return out
    if isinstance(fig, tuple) and fig[0] == "ellipse":
        _, cx, cy, rx, ry = fig
        out.append(f"Ellipse  X = {fx(s, cx)}; Y = {fy(s, cy)}; A = {fx(s, cx + rx)}; B = {fy(s, cy)}; C = {fx(s, cx)}; D = {fy(s, cy + ry)}\n")
        return out
    first = None
    for seg in fig.segs:
        if seg[0] == "M":
            first = (seg[1], seg[2])
            out.append(f"MoveTo  X = {fx(s, seg[1])}; Y = {fy(s, seg[2])}\n")
        elif seg[0] == "L":
            out.append(f"LineTo  X = {fx(s, seg[1])}; Y = {fy(s, seg[2])}\n")
        elif seg[0] == "A":
            out.append(f"EllipticalArcTo  X = {fx(s, seg[1])}; Y = {fy(s, seg[2])}; A = {fx(s, seg[3])}; B = {fy(s, seg[4])}; C = 0 deg; D = {_ratio(s, 1.0)}\n")
        elif seg[0] == "E":
            out.append(f"EllipticalArcTo  X = {fx(s, seg[1])}; Y = {fy(s, seg[2])}; A = {fx(s, seg[3])}; B = {fy(s, seg[4])}; C = 0 deg; D = {_ratio(s, seg[5])}\n")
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
    else:
        x, y = fx(s, t[0]), fy(s, t[1])
    rows = f"Row_1:  X = {x}; Y = {y}\n"
    rows += "        XDyn = Controls.Row_1; YDyn = Controls.Row_1.Y\n"
    rows += ("        XCon = (Controls.Row_1>Width/2)*2+2+IF(OR(HideText,STRSAME(SHAPETEXT(TheText),\"\")),5,0)\n"
             "        YCon = (Controls.Row_1.Y>Height/2)*2+2; CanGlue = FALSE\n")
    rows += cells5("Tip", TEXT_TIP)
    return rows


LOOK = ("# Linie aus der Verbinder-Liste (Stil 2, Variantenfarbe), ohne Linienenden; die Fläche aus\n"
        "# einer hellen Tönung der Variantenfarbe; die Schrift dunkel (Verbinder-Schrift 1)\n"
        "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 100\nQuickStyleFillMatrix = 1\n"
        "QuickStyleFillColor = 100\nQuickStyleFontMatrix = 1\nBeginArrow = 0\nEndArrow = 0\n")


def write_master(folder, s):
    if s.kind in ("pipe", "signal"):
        return write_pipe(folder, s)
    if s.kind == "pattern":
        return write_pattern(folder, s)
    has_ink = any(i.kind == "ink" for i in s.draw)
    has_cover = any(i.kind == "cover" for i in s.draw)
    o = [GEN]
    for line_ in s.comment.strip().splitlines():
        o.append(f"# {line_}\n" if line_ else "#\n")
    o.append(f"master: {s.nameu}\n")
    o.append(tr5("name", s.names))
    prompts = {l: s.desc[l] + (MENU_HINT[l] if s.choices else "") for l in LANGS}
    o.append(tr5("prompt", prompts))
    o.append(tr5("keywords", s.keywords))
    if s.fields:
        # the text: the same in every language, or one per language (a dict)
        o.append(tr5("text", s.fields[0] if isinstance(s.fields[0], dict) else {l: s.fields[0] for l in LANGS}))
    o.append("line_style: Connector\nfill_style: Normal\ntext_style: Normal\n")
    o.append("\n[Shape]\n")
    o.append(f"Width = {mm(s.w)}\nWidth.us = {inch(s.w)}\nHeight = {mm(s.h)}\nHeight.us = {inch(s.h)}\n")
    o.append(LOOK)
    o.append("FillForegnd = THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),85))\nFillBkgnd = FillForegnd\n")
    if s.objtype:
        o.append(f"ObjType = {s.objtype}\n")
    if s.kind == "inline":
        o.append("# setzt sich in die Rohrleitung, auf die es fällt (Visios Verbinder teilen; diagram_core::autoconn)\n"
                 "ShapeSplit = 1\n")
    for c in s.extra_shape:
        o.append(c + "\n")
    if has_ink or has_cover:
        o.append("# Gruppe mit den Teilen Cover/Ink: ein Klick nimmt das ganze Symbol, die eigene Geometrie liegt dahinter\n"
                 "SelectMode = 0\nDisplayMode = 1\n")
    if s.text == "inside":
        # the text in the symbol, upright; cells that extra_shape sets itself are left out
        own = {c.split("=")[0].strip() for c in s.extra_shape if "=" in c and not c.startswith("#")}
        cells = [("TxtWidth", "Width*0.9"), ("TxtHeight", "Height*0.8"), ("TxtPinX", "Width*0.5"), ("TxtPinY", "Height*0.5"),
                 ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5"), ("TxtAngle", "IF(BITXOR(FlipX,FlipY),1,-1)*Angle"),
                 ("LeftMargin", "0 pt"), ("RightMargin", "0 pt"), ("TopMargin", "0 pt"), ("BottomMargin", "0 pt"), ("VerticalAlign", "1")]
        o.append("# der Text im Symbol, aufrecht\n" + "".join(f"{k} = {v}\n" for k, v in cells if k not in own))
    else:
        o.append("# die Beschriftung neben dem Symbol, aufrecht; die Breite mit Spielraum für die fette Schrift\n"
                 "# mancher Designs\n"
                 "TxtWidth = MAX(TEXTWIDTH(TheText)*1.15+1 mm,4 mm)\nTxtHeight = TEXTHEIGHT(TheText,TxtWidth)\n"
                 "TxtPinX = Controls.Row_1\nTxtPinY = Controls.Row_1.Y\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"
                 "TxtAngle = IF(BITXOR(FlipX,FlipY),1,-1)*Angle\n")
    o.append("\n[User]\n")
    o.append(f'msvShapeCategories:  Value = "{s.categories}"\n')
    if s.kind == "inline":
        o.append("JFD_InLine:  Value = TRUE\n")
    for ch in s.choices:
        if ch.options is None:
            o.append(f"{ch.name}:  Value = IF(Prop.{ch.name},1,0)\n")
        else:
            o.append(f"{ch.name}:  Value = MAX(0,LOOKUP(Prop.{ch.name},Prop.{ch.name}.Format))\n")
    for u in s.extra_user:
        o.append(u + "\n")
    if s.choices or s.data:
        o.append("\n[Property]\n")
        for d in s.data:
            o.append(f"{d.name}:  Type = {d.typ}\n")
            o.append(cells5("Label", d.label))
            o.append(cells5("Prompt", d.prompt))
            if d.fmt:
                o.append(f"        Format = {d.fmt}\n")
            o.append(f"        Value = {d.value}\n")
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
    if s.choices:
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
    if s.fields and s.fields[1]:
        o.append("\n[Field]\n")
        for f in s.fields[1]:
            o.append(f"Row  {f}\n")
    if s.font:
        o.append("\n[Character]\n")
        # a size in pt, or a formula (a size chosen in the shape data)
        o.append(f"Row  Size = {s.font}\n" if isinstance(s.font, str) else f"Row  Size = {s.font} pt\n")
        o.append(f"\n[Paragraph]\nRow  HorzAlign = {s.halign}\n")
    if s.controls:
        o.append("\n[Controls]\n")
        o.append(s.controls)
    elif s.text != "inside":
        o.append("\n[Controls]\n")
        o.append(text_control(s))
    if s.pins:
        o.append("\n[Connection]\n")
        dirs = {"L": (1, 0), "R": (-1, 0), "U": (0, -1), "D": (0, 1), "C": (0, 0)}
        for p in s.pins:
            if p[0] == "raw":
                o.append(f"Row  X = {p[1]}; Y = {p[2]}; DirX = {p[3]}; DirY = {p[4]}\n")
                continue
            x, y, side = p[0], p[1], p[2]
            dx, dy = dirs[side]
            o.append(f"Row  X = {fx(s, x)}; Y = {fy(s, y)}; DirX = {dx}; DirY = {dy}\n")
    own = [i for i in s.draw if i.kind in ("body", "line")]
    # bodies first, lines on top of them
    own = [i for i in own if i.kind == "body"] + [i for i in own if i.kind == "line"]
    for sec in sections(s, own, 1):
        o.append("\n" + sec)
    if has_cover:
        o.append("\n[Part Cover]\n\n[Shape]\n")
        o.append("# getönt und umrandet wie das Symbol, über dessen eigener Geometrie (Flächen, die andere überdecken)\n"
                 "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight\nLinePattern = Sheet.1!LinePattern\n"
                 "FillForegnd = Sheet.1!FillForegnd\nFillBkgnd = Sheet.1!FillForegnd\nFillPattern = Sheet.1!FillPattern\n"
                 "ShdwPattern = 0\nLockTextEdit = 1\n")
        for sec in sections(s, [i for i in s.draw if i.kind == "cover"], 2):
            o.append("\n" + sec.replace("[Geometry]\n", "[Geometry]\n", 1))
    if has_ink:
        o.append("\n[Part Ink]\n\n[Shape]\n")
        o.append("# fest in der Linienfarbe des Symbols (Pfeilspitzen, Punkte, volle Flächen der Norm)\n"
                 "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight\nLinePattern = 1\n"
                 "FillForegnd = Sheet.1!LineColor\nFillBkgnd = Sheet.1!LineColor\nFillPattern = 1\nFillForegndTrans = 0%\n"
                 "ShdwPattern = 0\nLockTextEdit = 1\n")
        for sec in sections(s, [i for i in s.draw if i.kind == "ink"], 2):
            o.append("\n" + sec)
    if s.raw:
        o.append("\n" + s.raw)
    _write(folder, s.file, "".join(o))


def _write(folder, file, text):
    os.makedirs(os.path.join(HERE, folder), exist_ok=True)
    with open(os.path.join(HERE, folder, file + ".master"), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


# ------------------------------------------------------------------------------- pipes

FLOW = None  # filled below (needs T)


def write_pipe(folder, s):
    """a pipe or signal line: a dynamic connector (ObjType 2) in the symbols' line, splittable by
    valves (ShapeSplittable); the flow arrow a line end chosen in the context menu (Prop.Flow:
    none, at the end, at the start); `extra_shape` adds its own cells (LineWeight of a main line,
    LinePattern of a signal line)"""
    o = [GEN]
    for line_ in s.comment.strip().splitlines():
        o.append(f"# {line_}\n" if line_ else "#\n")
    o.append(f"master: {s.nameu}\n")
    o.append(tr5("name", s.names))
    prompts = {l: s.desc[l] + (MENU_HINT[l] if s.choices else "") for l in LANGS}
    o.append(tr5("prompt", prompts))
    o.append(tr5("keywords", s.keywords))
    if s.fields:
        # (JD44) a text from fields (the medium's code and the nominal size of a building's pipe)
        o.append(tr5("text", s.fields[0] if isinstance(s.fields[0], dict) else {l: s.fields[0] for l in LANGS}))
    o.append("style: Connector\n")
    o.append("\n[Shape]\n")
    o.append(PIPE_SHAPE)
    if s.kind == "pipe":
        o.append("# Ventile und Armaturen teilen die Leitung, auf die sie fallen\nShapeSplittable = 1\n")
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
    if s.choices or s.data:
        o.append("\n[Property]\n")
        for d in s.data:
            o.append(f"{d.name}:  Type = {d.typ}\n")
            o.append(cells5("Label", d.label))
            o.append(cells5("Prompt", d.prompt))
            if d.fmt:
                o.append(f"        Format = {d.fmt}\n")
            o.append(f"        Value = {d.value}\n")
        for ch in s.choices:
            o.append(f"{ch.name}:  Type = 1\n")
            o.append(cells5("Label", ch.label))
            o.append(cells5("Prompt", ch.prompt))
            o.append(cells5("Format", {l: ";".join(opt[l] for opt in ch.options) for l in LANGS}))
            o.append(f"        Value = INDEX({ch.default},Prop.{ch.name}.Format)\n")
        o.append("\n[Actions]\n")
        for ch in s.choices:
            o.append(f"{ch.name}:  Action = 0\n")
            o.append(cells5("Menu", ch.menu))
            for k, opt in enumerate(ch.options):
                o.append(f"{ch.name}{k}:  Action = SETF(GETREF(Prop.{ch.name}),\"INDEX({k},Prop.{ch.name}.Format)\")\n")
                o.append(f"        Checked = User.{ch.name}={k}; FlyoutChild = TRUE\n")
                o.append(cells5("Menu", opt))
    if s.fields and s.fields[1]:
        o.append("\n[Field]\n")
        for f in s.fields[1]:
            o.append(f"Row  {f}\n")
    o.append(PIPE_TAIL)
    _write(folder, s.file, "".join(o))


PIPE_SHAPE = """BeginX = 0 mm
BeginY = 0 mm
EndX = 40 mm
EndX.us = 1.6 in
EndY = 20 mm
EndY.us = 0.8 in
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
# wie die Symbole: Linie 2 der Verbinder-Liste in der Variantenfarbe; die Fließrichtung als
# Linienende (gefülltes Dreieck, ISO 10628) aus den Shape-Daten
QuickStyleType = 3
QuickStyleLineMatrix = 2
QuickStyleLineColor = 100
QuickStyleFontMatrix = 1
TxtWidth = 30 mm
TxtWidth.us = 1.2 in
TxtHeight = 6 mm
TxtHeight.us = 0.24 in
TxtPinX = Controls.TextPosition
TxtPinY = Controls.TextPosition.Y
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
"""

PIPE_TAIL = """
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


# ------------------------------------------------------------------------------- line patterns

def write_pattern(folder, s):
    """a hidden line pattern master (`line_pattern: tile`, PatternFlags 81: Visio lays the tiles at
    their size; 113 would draw the line itself under them, 49 squeezes them -- Visio check JD38): one tile of the pattern, x along the
    line from 0 to Width, the line on half the height; black, so that Visio draws it in the line's
    colour (as it does with a line end, JD29); a signal line names it with LinePattern = USE("NameU")"""
    o = [GEN]
    for line_ in s.comment.strip().splitlines():
        o.append(f"# {line_}\n" if line_ else "#\n")
    o.append(f"master: {s.nameu}\n")
    o.append(tr5("name", s.names))
    o.append(tr5("prompt", s.desc))
    o.append("hidden: true\nline_pattern: tile\n")
    o.append("\n[Shape]\n")
    o.append(f"Width = {mm(s.w)}\nWidth.us = {inch(s.w)}\nHeight = {mm(s.h)}\nHeight.us = {inch(s.h)}\n")
    o.append("# schwarz: Visio setzt die Linienfarbe ein\n"
             "LineColor = RGB(0,0,0)\nFillForegnd = RGB(0,0,0)\nFillBkgnd = RGB(0,0,0)\nFillPattern = 1\nLinePattern = 1\n")
    for c in s.extra_shape:
        o.append(c + "\n")
    for sec in sections(s, [i for i in s.draw if i.kind != "line"] + [i for i in s.draw if i.kind == "line"], 1):
        o.append("\n" + sec)
    _write(folder, s.file, "".join(o))


# ------------------------------------------------------------------------------- the stencils

STENCILS = [
    {
        "folder": "pid_vessels",
        "stencil": "Equipment - Vessels",
        "names": T("Geräte – Behälter", "Equipment – Vessels", "Equipos – Recipientes", "Apparecchiature – Recipienti",
                   "Équipements – Réservoirs"),
        "modules": ["sym_vessels", "sym_vessels2"],
        "quick": 4,
        "comment": "Geräte – Behälter (SH-085, JD38): Behälter, Tanks und Kolonnen nach ISO 10628-2, neu gezeichnet.\n"
                   "Geschrieben von make_pid.py aus pid_common/sym_vessels*.py.",
    },
    {
        "folder": "pid_pumps",
        "stencil": "Equipment - Pumps",
        "names": T("Geräte – Pumpen und Verdichter", "Equipment – Pumps and Compressors", "Equipos – Bombas y compresores",
                   "Apparecchiature – Pompe e compressori", "Équipements – Pompes et compresseurs"),
        "modules": ["sym_pumps", "sym_pumps2"],
        "quick": 4,
        "comment": "Geräte – Pumpen (SH-086, JD38): Pumpen, Verdichter, Ventilatoren und Turbinen nach ISO 10628-2,\n"
                   "neu gezeichnet.  Geschrieben von make_pid.py aus pid_common/sym_pumps*.py.",
    },
    {
        "folder": "pid_heat",
        "stencil": "Equipment - Heat Exchangers",
        "names": T("Geräte – Wärmeübertrager", "Equipment – Heat Exchangers", "Equipos – Intercambiadores de calor",
                   "Apparecchiature – Scambiatori di calore", "Équipements – Échangeurs de chaleur"),
        "modules": ["sym_heat", "sym_heat2"],
        "quick": 4,
        "comment": "Geräte – Wärmeübertrager (SH-087, JD38): Wärmeübertrager, Kessel, Kühltürme und Verdampfer nach\n"
                   "ISO 10628-2, neu gezeichnet.  Geschrieben von make_pid.py aus pid_common/sym_heat*.py.",
    },
    {
        "folder": "pid_instruments",
        "stencil": "Instruments",
        "names": T("Instrumente (EMSR)", "Instruments", "Instrumentos", "Strumenti", "Instruments"),
        "modules": ["sym_instruments", "sym_instruments2"],
        "quick": 4,
        "comment": "Instrumente (SH-088, JD38): Messstellen und Wirkungslinien nach ISA 5.1 und IEC 62424, neu\n"
                   "gezeichnet; Kennbuchstaben und Nummer aus den Shape-Daten.  Geschrieben von make_pid.py aus\n"
                   "pid_common/sym_instruments*.py.",
    },
    {
        "folder": "pid_annotations",
        "stencil": "Process Annotations",
        "names": T("Prozessanmerkungen", "Process Annotations", "Anotaciones de proceso", "Annotazioni di processo",
                   "Annotations de procédé"),
        "modules": ["sym_annotations", "sym_annotations2"],
        "quick": 4,
        "comment": "Prozessanmerkungen (SH-089, JD38): Übergabestellen, Beschriftungen und Listen für Fließbilder.\n"
                   "Geschrieben von make_pid.py aus pid_common/sym_annotations*.py.",
    },
    {
        "folder": "pid_pipes",
        "stencil": "Pipelines",
        "names": T("Rohrleitungen", "Pipelines", "Tuberías", "Tubazioni", "Tuyauteries"),
        "modules": ["sym_pipes"],
        "quick": 2,
        "comment": "Rohrleitungen (SH-090, JD38): Haupt- und Nebenleitungen als Verbinder nach ISO 10628-2, die\n"
                   "Fließrichtung als Linienende.  Geschrieben von make_pid.py aus pid_common/sym_pipes.py.",
    },
    {
        "folder": "pid_valves",
        "stencil": "Valves and Fittings",
        "names": T("Armaturen und Rohrleitungsteile", "Valves and Fittings", "Válvulas y accesorios", "Valvole e raccordi",
                   "Robinetterie et accessoires"),
        "modules": ["sym_valves", "sym_valves2", "sym_valves3"],
        "quick": 6,
        "comment": "Ventile und Armaturen (SH-091, JD38): Armaturen, Rohrverbindungen und Rohrleitungsteile nach\n"
                   "ISO 10628-2 und ISA 5.1, neu gezeichnet; sie setzen sich in die Leitung, auf die sie fallen.\n"
                   "Geschrieben von make_pid.py aus pid_common/sym_valves*.py.",
    },
    {
        "folder": "pid_equipment",
        "stencil": "Equipment - General",
        "names": T("Geräte – Maschinen und Fördertechnik", "Equipment – Machines and Conveyors", "Equipos – Máquinas y transportadores",
                   "Apparecchiature – Macchine e trasportatori", "Équipements – Machines et convoyeurs"),
        "modules": ["sym_equipment", "sym_equipment2"],
        "quick": 4,
        "comment": "Zubehör – Allgemein (SH-092, JD38): Maschinen und Fördertechnik nach ISO 10628-2, neu gezeichnet.\n"
                   "Geschrieben von make_pid.py aus pid_common/sym_equipment*.py.",
    },
]


def symbols_of(st):
    """the symbols of a stencil's modules in order (mod, sym) pairs.  A module that is missing or
    does not load stops the run with a message (exit 1)"""
    out = []
    ok = True
    for mod in st["modules"]:
        if not os.path.exists(os.path.join(HERE, "pid_common", mod + ".py")):
            print(f"{st['folder']}: Modul {mod} fehlt")
            ok = False
            continue
        try:
            m = importlib.import_module(mod)
        except Exception as e:  # noqa: BLE001 -- report and stop at the end
            print(f"{st['folder']}: Modul {mod} laedt nicht: {e!r}")
            ok = False
            continue
        out.extend((mod, x) for x in m.SYMBOLS)
    return out, ok


def main():
    only = set(sys.argv[1:])
    bad = False
    for st in STENCILS:
        if only and not (only & set(st["modules"])):
            continue
        folder = st["folder"]
        d = os.path.join(HERE, folder)
        pairs, complete = symbols_of(st)
        bad |= not complete
        syms = [x for _, x in pairs]
        if not syms:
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
            write_master(folder, s)
        head = GEN + "".join(f"# {l}\n" for l in st["comment"].splitlines())
        head += f"stencil: {st['stencil']}\nfile: {folder}\n" + tr5("name", st["names"])
        head += "category: process\n"
        head += "masters: " + ", ".join(s.file for s in syms) + "\n"
        head += f"quick: {min(st['quick'], len(syms))}\n"
        with open(os.path.join(d, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.write(head)
        print(f"{folder}: {len(syms)} masters")
    if bad:
        sys.exit(1)


if __name__ == "__main__":
    main()
